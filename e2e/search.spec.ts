import { test, expect } from './fixtures';
import type { Page } from '@playwright/test';
import { addTransaction, createAccount, goTo, isoDate, quickAdd, startWithAccount } from './helpers';

const now = new Date();
const thisYear = now.getFullYear();
const lastYear = thisYear - 1;
const zabkaDate = now.getMonth() === 0 ? `${thisYear}-02-05` : `${thisYear}-01-05`;

function monthName(date: string) {
  const [year, month] = date.split('-').map(Number);
  return new Intl.DateTimeFormat('en-GB', { month: 'long', year: 'numeric' }).format(new Date(year, month - 1, 1));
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
  await addTransaction(page, { kind: 'Income', amount: '5000', category: 'Salary', description: 'Monthly pay', date: `${lastYear}-09-01` });
  await addTransaction(page, { amount: '186.40', category: 'Food', description: 'ŻABKA Nowa', date: zabkaDate });
  await addTransaction(page, { amount: '40', category: 'Gifts', description: 'Birthday', date: `${lastYear}-06-15` });
  await page.getByRole('navigation').getByRole('button', { name: /Add/ }).click();
  const dialog = quickAdd(page);
  await dialog.getByLabel('Amount').fill('23');
  await dialog.getByRole('button', { name: 'Food', exact: true }).click();
  await dialog.getByLabel('From account').selectOption({ label: 'Łódź Savings · PLN' });
  await dialog.getByLabel('Date').fill(`${lastYear}-08-01`);
  await dialog.getByLabel('Description').fill('Kiosk');
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog).toBeHidden();
  await goTo(page, 'Transactions');
}

async function search(page: Page, query: string) {
  await searchField(page).fill(query);
}

async function expectRows(page: Page, descriptions: string[]) {
  await expect(rows(page).locator('.what strong')).toHaveText(descriptions);
}

function periodHeading(page: Page, name: string) {
  return page.getByRole('heading', { level: 1, name, exact: true });
}

function sidePanel(page: Page) {
  return page.locator('.layout aside');
}

test('MON-09 search fallback: month, whole year, all years with their messages; all years finds by description, category, account and amount, filters by kind, opens a result for editing and goes back to the year (BBB-025, BBB-096)', async ({ page }) => {
  await seedHistory(page);
  const today = isoDate(now);
  await expect(page.getByRole('group', { name: 'Search scope' })).toHaveCount(0);
  await expect(periodHeading(page, monthName(today))).toBeVisible();
  await expectRows(page, ['Bread']);

  await search(page, 'bread');
  await expectRows(page, ['Bread']);
  await search(page, 'żabka');
  await expect(page.getByText(`No such transactions in ${monthName(today)}.`)).toBeVisible();
  await expect(rows(page)).toHaveCount(0);
  await page.getByRole('button', { name: `Search the whole year ${thisYear}` }).click();
  await expect(periodHeading(page, `Year ${thisYear}`)).toBeVisible();
  await expect(searchField(page)).toHaveValue('żabka');
  await expectRows(page, ['ŻABKA Nowa']);
  await expect(page.locator('.month-head')).toHaveText([monthName(zabkaDate)]);

  await search(page, 'birthday');
  await expect(page.getByText(`No such transactions in ${thisYear}.`)).toBeVisible();
  await expect(rows(page)).toHaveCount(0);
  await expect(sidePanel(page)).toBeVisible();
  await page.getByRole('button', { name: 'Search all years' }).click();
  await expect(page.getByRole('heading', { name: 'Results from all years' })).toBeVisible();
  await expect(page.getByRole('button', { name: `Back to: ${thisYear}` })).toBeVisible();
  await expect(sidePanel(page)).toHaveCount(0);
  await expectRows(page, ['Birthday']);
  await expect(page.locator('.month-head')).toHaveText([monthName(`${lastYear}-06-15`)]);

  await search(page, 'GIFTS');
  await expectRows(page, ['Birthday']);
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

  const pko = [
    { description: 'Bread', date: today },
    { description: 'ŻABKA Nowa', date: zabkaDate },
    { description: 'Monthly pay', date: `${lastYear}-09-01` },
    { description: 'Birthday', date: `${lastYear}-06-15` },
  ].sort((a, b) => b.date.localeCompare(a.date));
  await search(page, 'pko');
  await expectRows(page, pko.map((r) => r.description));
  await expect(page.locator('.month-head')).toHaveText(pko.map((r) => monthName(r.date)));

  await search(page, 'no such thing');
  await expect(page.getByText('Nothing matches the search.')).toBeVisible();
  await expect(page.getByRole('heading', { name: 'Results from all years' })).toBeVisible();

  await search(page, 'pko');
  const filters = page.getByRole('group', { name: 'Kind filter' });
  await expect(filters.getByRole('button', { name: /^All · 4$/ })).toBeVisible();
  await expect(filters.getByRole('button', { name: /^Expenses · 3$/ })).toBeVisible();
  await expect(filters.getByRole('button', { name: /^Income · 1$/ })).toBeVisible();
  await expect(filters.getByRole('button', { name: /^Transfers · 0$/ })).toBeVisible();
  await filters.getByRole('button', { name: /^Income/ }).click();
  await expectRows(page, ['Monthly pay']);
  await filters.getByRole('button', { name: /^All/ }).click();

  await search(page, '186,40');
  await rows(page).filter({ hasText: 'ŻABKA Nowa' }).click();
  const dialog = page.getByRole('dialog', { name: 'Edit transaction' });
  await expect(dialog).toBeVisible();
  await expect(dialog.getByLabel('Description')).toHaveValue('ŻABKA Nowa');
  await expect(dialog.getByLabel('Amount')).toHaveValue('186.40');
  await expect(dialog.getByLabel('Date')).toHaveValue(zabkaDate);
  await dialog.getByLabel('Description').fill('ŻABKA Stara');
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog).toBeHidden();
  await expect(page.getByRole('heading', { name: 'Results from all years' })).toBeVisible();
  await expectRows(page, ['ŻABKA Stara']);

  await page.getByRole('button', { name: `Back to: ${thisYear}` }).click();
  await expect(searchField(page)).toHaveValue('');
  await expect(page.getByRole('heading', { name: 'Results from all years' })).toHaveCount(0);
  await expect(periodHeading(page, `Year ${thisYear}`)).toBeVisible();
  await expect(sidePanel(page)).toBeVisible();
  await expectRows(page, [{ description: 'Bread', date: today }, { description: 'ŻABKA Stara', date: zabkaDate }].sort((a, b) => b.date.localeCompare(a.date)).map((r) => r.description));
});
