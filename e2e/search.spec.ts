import { test, expect } from './fixtures';
import type { Page } from '@playwright/test';
import { addTransaction, createAccount, firstOfMonth, goTo, quickAdd, startWithAccount } from './helpers';

function monthHeading(monthsAgo: number) {
  const now = new Date();
  return new Intl.DateTimeFormat('en-GB', { month: 'long', year: 'numeric' }).format(new Date(now.getFullYear(), now.getMonth() - monthsAgo, 1));
}

function scope(page: Page, name: 'This month' | 'All months') {
  return page.getByRole('group', { name: 'Search scope' }).getByRole('button', { name, exact: true });
}

function searchField(page: Page) {
  return page.getByRole('searchbox', { name: 'Search: description, category, amount…' });
}

function rows(page: Page) {
  return page.locator('section.list .row');
}

async function seedHistory(page: Page) {
  await startWithAccount(page, { name: 'PKO', balance: '1000' });
  await createAccount(page, { name: 'Łódź Savings', balance: '200' });
  await expect(page.getByRole('form', { name: 'New account' })).toBeHidden();
  await addTransaction(page, { amount: '12.50', category: 'Food', description: 'Bread' });
  await addTransaction(page, { kind: 'Income', amount: '5000', category: 'Salary', description: 'Monthly pay', date: firstOfMonth(1) });
  await addTransaction(page, { amount: '186.40', category: 'Food', description: 'ŻABKA Nowa', date: firstOfMonth(2) });
  await addTransaction(page, { amount: '40', category: 'Gifts', description: 'Birthday', date: firstOfMonth(3) });
  await page.getByRole('navigation').getByRole('button', { name: /Add/ }).click();
  const dialog = quickAdd(page);
  await dialog.getByLabel('Amount').fill('23');
  await dialog.getByRole('button', { name: 'Food', exact: true }).click();
  await dialog.getByLabel('From account').selectOption({ label: 'Łódź Savings · PLN' });
  await dialog.getByLabel('Date').fill(firstOfMonth(1));
  await dialog.getByLabel('Description').fill('Kiosk');
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog).toBeHidden();
  await goTo(page, 'Month');
}

async function search(page: Page, query: string) {
  await searchField(page).fill(query);
}

async function expectRows(page: Page, descriptions: string[]) {
  await expect(rows(page).locator('.what strong')).toHaveText(descriptions);
}

test('MON-09 MON-13 search scope defaults to This month, which stays month-only; All months with an empty query shows the hint (BBB-025)', async ({ page }) => {
  await seedHistory(page);
  await expect(scope(page, 'This month')).toHaveAttribute('aria-pressed', 'true');
  await expect(scope(page, 'All months')).toHaveAttribute('aria-pressed', 'false');
  await expectRows(page, ['Bread']);

  await search(page, 'bread');
  await expectRows(page, ['Bread']);
  await search(page, 'żabka');
  await expect(page.getByText('Nothing matches the search.')).toBeVisible();
  await expect(rows(page)).toHaveCount(0);
  await expect(page.locator('.month-head')).toHaveCount(0);

  await search(page, '');
  await scope(page, 'All months').click();
  await expect(scope(page, 'All months')).toHaveAttribute('aria-pressed', 'true');
  await expect(page.getByText('Type a description, category, account or amount to search all months.')).toBeVisible();
  await expect(rows(page)).toHaveCount(0);

  await search(page, 'żabka');
  await expectRows(page, ['ŻABKA Nowa']);
  await search(page, '   ');
  await expect(rows(page)).toHaveCount(0);

  await search(page, 'żabka');
  await scope(page, 'This month').click();
  await expect(page.getByText('Nothing matches the search.')).toBeVisible();
  await expect(rows(page)).toHaveCount(0);
  await search(page, '');
  await expectRows(page, ['Bread']);
});

test('MON-10 MON-11 All months finds other months by description, category, account and amount, case-insensitive with Polish letters (BBB-025)', async ({ page }) => {
  await seedHistory(page);
  await scope(page, 'All months').click();

  await search(page, 'birthday');
  await expectRows(page, ['Birthday']);
  await expect(page.locator('.month-head')).toHaveText([monthHeading(3)]);

  await search(page, 'GIFTS');
  await expectRows(page, ['Birthday']);

  await search(page, 'żabka');
  await expectRows(page, ['ŻABKA Nowa']);
  await expect(page.locator('.month-head')).toHaveText([monthHeading(2)]);
  await search(page, 'ŻaBkA');
  await expectRows(page, ['ŻABKA Nowa']);

  await search(page, 'ŁÓDŹ');
  await expectRows(page, ['Kiosk']);
  await search(page, 'łódź savings');
  await expectRows(page, ['Kiosk']);

  for (const amount of ['186,40', '186.40', '186.4', '186']) {
    await search(page, amount);
    await expectRows(page, ['ŻABKA Nowa']);
  }

  await search(page, 'pko');
  await expectRows(page, ['Bread', 'Monthly pay', 'ŻABKA Nowa', 'Birthday']);
  await expect(page.locator('.month-head')).toHaveText([monthHeading(0), monthHeading(1), monthHeading(2), monthHeading(3)]);

  await search(page, 'no such thing');
  await expect(page.getByText('Nothing matches the search.')).toBeVisible();
});

test('MON-12 MON-14 kind filters apply to All months results; clicking a result opens its edit dialog (BBB-025)', async ({ page }) => {
  await seedHistory(page);
  await scope(page, 'All months').click();
  await search(page, 'pko');
  const filters = page.getByRole('group', { name: 'Kind filter' });
  await expect(filters.getByRole('button', { name: /^All · 4$/ })).toBeVisible();
  await expect(filters.getByRole('button', { name: /^Expenses · 3$/ })).toBeVisible();
  await expect(filters.getByRole('button', { name: /^Income · 1$/ })).toBeVisible();
  await expect(filters.getByRole('button', { name: /^Transfers · 0$/ })).toBeVisible();

  await filters.getByRole('button', { name: /^Income/ }).click();
  await expectRows(page, ['Monthly pay']);
  await expect(page.locator('.month-head')).toHaveText([monthHeading(1)]);
  await filters.getByRole('button', { name: /^Expenses/ }).click();
  await expectRows(page, ['Bread', 'ŻABKA Nowa', 'Birthday']);
  await filters.getByRole('button', { name: /^All/ }).click();

  await search(page, '186,40');
  await rows(page).filter({ hasText: 'ŻABKA Nowa' }).click();
  const dialog = page.getByRole('dialog', { name: 'Edit transaction' });
  await expect(dialog).toBeVisible();
  await expect(dialog.getByLabel('Description')).toHaveValue('ŻABKA Nowa');
  await expect(dialog.getByLabel('Amount')).toHaveValue('186.40');
  await expect(dialog.getByLabel('Date')).toHaveValue(firstOfMonth(2));
  await dialog.getByLabel('Description').fill('ŻABKA Stara');
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog).toBeHidden();
  await expect(scope(page, 'All months')).toHaveAttribute('aria-pressed', 'true');
  await expectRows(page, ['ŻABKA Stara']);
});

async function failCommand(page: Page, command: string) {
  await page.evaluate((name) => {
    const w = window as unknown as { __bbbFetch?: typeof fetch; __bbbFailures?: number };
    w.__bbbFetch ??= window.fetch;
    const original = w.__bbbFetch;
    window.fetch = (input: RequestInfo | URL, init?: RequestInit) => {
      const url = typeof input === 'string' ? input : input instanceof URL ? input.href : input.url;
      if (url.endsWith(`/${name}`)) {
        w.__bbbFailures = (w.__bbbFailures ?? 0) + 1;
        return Promise.resolve(new Response(JSON.stringify('no_profile'), { headers: { 'Tauri-Response': 'error', 'Content-Type': 'application/json' } }));
      }
      return original(input, init);
    };
  }, command);
}

function failedCalls(page: Page) {
  return page.evaluate(() => (window as unknown as { __bbbFailures?: number }).__bbbFailures ?? 0);
}

async function restoreFetch(page: Page) {
  await page.evaluate(() => {
    const w = window as unknown as { __bbbFetch?: typeof fetch };
    if (w.__bbbFetch) window.fetch = w.__bbbFetch;
  });
}

test('MON-15 an All months search that fails shows the error, keeps the previous results and the next search works (TST-015)', async ({ page }) => {
  await seedHistory(page);
  await scope(page, 'All months').click();
  await search(page, 'birthday');
  await expectRows(page, ['Birthday']);

  await failCommand(page, 'search_transactions');
  await search(page, 'żabka');
  const error = page.getByRole('alert').filter({ hasText: 'No profile is open. Choose a profile first.' });
  await expect(error).toBeVisible();
  await expectRows(page, ['Birthday']);
  await expect(page.getByText('Nothing matches the search.')).toHaveCount(0);

  await restoreFetch(page);
  await search(page, 'kiosk');
  await expectRows(page, ['Kiosk']);
  await search(page, 'żabka');
  await expectRows(page, ['ŻABKA Nowa']);
});

test('MON-15b a failed All months search with no previous results shows the error and the list is usable again (TST-015)', async ({ page }) => {
  await seedHistory(page);
  await scope(page, 'All months').click();
  await failCommand(page, 'search_transactions');
  await search(page, 'birthday');
  await expect(page.getByRole('alert').filter({ hasText: 'No profile is open. Choose a profile first.' })).toBeVisible();
  await restoreFetch(page);
  await search(page, 'gifts');
  await expectRows(page, ['Birthday']);
});

test('MON-16 a failed month load shows an error toast, keeps the loaded data and the next load works (TST-015)', async ({ page }) => {
  await seedHistory(page);
  await expectRows(page, ['Bread']);
  await failCommand(page, 'list_transactions');
  await page.getByRole('button', { name: 'Previous month', exact: true }).click();
  await expect(page.getByRole('alert').filter({ hasText: 'No profile is open. Choose a profile first.' })).toBeVisible();
  await expectRows(page, ['Bread']);
  await expect(page.getByRole('heading', { level: 1 })).toHaveText(monthHeading(0));

  await restoreFetch(page);
  await page.getByRole('button', { name: 'Previous month', exact: true }).click();
  await expect(page.getByRole('heading', { level: 1 })).toHaveText(monthHeading(1));
  await expectLastMonthRows(page);
  await page.getByRole('button', { name: 'Previous month', exact: true }).click();
  await expect(page.getByRole('heading', { level: 1 })).toHaveText(monthHeading(2));
  await expectRows(page, ['ŻABKA Nowa']);
});

function kpiMonthLabel(page: Page) {
  return page.locator('header .month .label');
}

async function expectShownMonth(page: Page, monthsAgo: number) {
  await expect(page.getByRole('heading', { level: 1 })).toHaveText(monthHeading(monthsAgo));
  await expect(kpiMonthLabel(page)).toHaveText(monthHeading(monthsAgo));
}

async function expectLastMonthRows(page: Page) {
  await expect(rows(page)).toHaveCount(2);
  expect((await rows(page).locator('.what strong').allInnerTexts()).sort()).toEqual(['Kiosk', 'Monthly pay']);
}

test('MON-17 after a failed month load the heading and the KPI month stay on the shown rows and Previous and Next move one month (TST-016)', async ({ page }) => {
  await seedHistory(page);
  await expectRows(page, ['Bread']);
  await expectShownMonth(page, 0);
  const error = page.getByRole('alert').filter({ hasText: 'No profile is open. Choose a profile first.' });

  await failCommand(page, 'list_transactions');
  await page.getByRole('button', { name: 'Next month', exact: true }).click();
  await expect(error.first()).toBeVisible();
  await expectShownMonth(page, 0);
  await expectRows(page, ['Bread']);

  const failuresAfterNext = await failedCalls(page);
  await page.getByRole('button', { name: 'Previous month', exact: true }).click();
  await expect.poll(() => failedCalls(page)).toBeGreaterThan(failuresAfterNext);
  await expect(error.first()).toBeVisible();
  await expectShownMonth(page, 0);
  await expectRows(page, ['Bread']);

  await restoreFetch(page);
  await page.getByRole('button', { name: 'Previous month', exact: true }).click();
  await expectShownMonth(page, 1);
  await expectLastMonthRows(page);

  await page.getByRole('button', { name: 'Next month', exact: true }).click();
  await expectShownMonth(page, 0);
  await expectRows(page, ['Bread']);

  await page.getByRole('button', { name: 'Previous month', exact: true }).click();
  await page.getByRole('button', { name: 'Previous month', exact: true }).click();
  await expectShownMonth(page, 2);
  await expectRows(page, ['ŻABKA Nowa']);
});
