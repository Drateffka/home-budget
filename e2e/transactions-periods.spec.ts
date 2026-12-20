import { test, expect } from './fixtures';
import type { Page } from '@playwright/test';
import { activeFilters, addTransaction, choosePeriod, createAccount, enableBudget, fillTransaction, filtersButton, goTo, kpi, openFilters, periodSelect, quickAdd, startWithAccount } from './helpers';

type Invoke = { __TAURI_INTERNALS__: { invoke: (cmd: string, args: unknown) => Promise<unknown> } };

async function invoke<T>(page: Page, command: string, args: Record<string, unknown> = {}): Promise<T> {
  return page.evaluate(({ command, args }) => (window as unknown as Invoke).__TAURI_INTERNALS__.invoke(command, args), { command, args }) as Promise<T>;
}

async function categoryId(page: Page, name: string) {
  const categories = await invoke<{ id: number; name: string; kind: string }[]>(page, 'list_categories');
  return categories.find((c) => c.name === name && c.kind === 'expense')!.id;
}

const now = new Date();
const thisYear = now.getFullYear();
const lastYear = thisYear - 1;

function monthName(year: number, month: number) {
  return new Intl.DateTimeFormat('en-GB', { month: 'long', year: 'numeric' }).format(new Date(year, month - 1, 1));
}

function periodHeading(page: Page) {
  return page.getByRole('heading', { level: 1 });
}

function kpiLabel(page: Page) {
  return periodSelect(page).locator('option:checked');
}

function rows(page: Page) {
  return page.locator('section.list .row');
}

async function expectRows(page: Page, descriptions: string[]) {
  await expect(rows(page).locator('.what strong')).toHaveText(descriptions);
}

async function addWithAccount(page: Page, account: string, tx: Parameters<typeof fillTransaction>[1]) {
  await page.getByRole('navigation').getByRole('button', { name: /Add/ }).click();
  const dialog = quickAdd(page);
  await fillTransaction(page, tx);
  await dialog.getByLabel(tx.kind === 'Income' ? 'To account' : 'From account').selectOption({ label: `${account} · PLN` });
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog).toBeHidden();
}

test('PER-01 the Transactions heading is plain text naming the period; the top bar select and arrows are the only period control (BBB-096, owner decision 2026-12-13)', async ({ page }) => {
  await startWithAccount(page);
  await addTransaction(page, { amount: '10', category: 'Food', description: 'Today bread' });
  await addTransaction(page, { amount: '20', category: 'Food', description: 'Old cheese', date: `${lastYear}-03-10` });
  await addTransaction(page, { amount: '30', category: 'Food', description: 'April jam', date: `${lastYear}-04-10` });
  await goTo(page, 'Transactions');
  const current = monthName(thisYear, now.getMonth() + 1);
  await expect(periodHeading(page)).toHaveText(current);
  await expect(periodHeading(page).getByRole('button')).toHaveCount(0);
  await expect(page.getByRole('dialog', { name: 'Choose a month or the whole year' })).toHaveCount(0);
  await expectRows(page, ['Today bread']);

  await choosePeriod(page, `${lastYear}-03`);
  await expect(periodHeading(page)).toHaveText(monthName(lastYear, 3));
  await expect(kpiLabel(page)).toHaveText(monthName(lastYear, 3));
  await expectRows(page, ['Old cheese']);

  await page.locator('header').getByRole('button', { name: 'Next month', exact: true }).click();
  await expect(periodHeading(page)).toHaveText(monthName(lastYear, 4));
  await expect(kpiLabel(page)).toHaveText(monthName(lastYear, 4));
  await expectRows(page, ['April jam']);
  await page.locator('header').getByRole('button', { name: 'Previous month', exact: true }).click();
  await expect(periodHeading(page)).toHaveText(monthName(lastYear, 3));
  await expectRows(page, ['Old cheese']);

  await choosePeriod(page, String(lastYear));
  await expect(periodHeading(page)).toHaveText(`Year ${lastYear}`);
  await expect(periodHeading(page).getByRole('button')).toHaveCount(0);
  await expectRows(page, ['April jam', 'Old cheese']);
});

test('PER-02 whole year: lists the months, KPI and budget card show the year sums, hidden budget without plans, adding in year mode, other pages keep the month (BBB-096)', async ({ page }) => {
  await startWithAccount(page);
  await enableBudget(page);
  const food = await categoryId(page, 'Food');
  await invoke(page, 'set_budget', { month: `${lastYear}-03`, categoryId: food, planned: 30_000 });
  await invoke(page, 'set_budget', { month: `${lastYear}-07`, categoryId: food, planned: 20_000 });
  await addTransaction(page, { amount: '120', category: 'Food', description: 'March food', date: `${lastYear}-03-10` });
  await addTransaction(page, { amount: '80', category: 'Food', description: 'July food', date: `${lastYear}-07-20` });
  await addTransaction(page, { kind: 'Income', amount: '2000', category: 'Salary', description: 'July pay', date: `${lastYear}-07-05` });
  await addTransaction(page, { amount: '999', category: 'Food', description: 'This year food' });
  await goTo(page, 'Transactions');

  await choosePeriod(page, String(lastYear));
  await expect(page.getByRole('heading', { level: 1, name: `Year ${lastYear}` })).toBeVisible();
  await expect(kpiLabel(page)).toHaveText(`Year ${lastYear}`);
  await expectRows(page, ['July food', 'July pay', 'March food']);
  await expect(page.locator('.month-head')).toHaveText([monthName(lastYear, 7), monthName(lastYear, 3)]);

  await expect(kpi(page, 'Income')).toHaveText('PLN 2,000');
  await expect(kpi(page, 'Expenses')).toHaveText('PLN 200');
  await expect(kpi(page, 'Balance')).toHaveText('+PLN 1,800');
  await expect(kpi(page, 'Left in budget')).toContainText('PLN 300');
  await expect(kpi(page, 'Left in budget')).toContainText('of PLN 500');
  await expect(kpi(page, 'Savings rate')).toHaveText('90%');

  const budget = page.locator('section.side').filter({ has: page.getByRole('heading', { name: `Expense budget ${lastYear}` }) });
  await expect(budget).toBeVisible();
  await expect(budget.getByText('Plan for 2 of 12 months')).toBeVisible();
  await expect(budget.locator('.budget-row', { hasText: 'Food' })).toContainText('PLN 200 / PLN 500');
  await expect(page.getByRole('heading', { name: `Accounts in ${lastYear}` })).toBeVisible();

  await page.locator('header').getByRole('button', { name: 'Previous year' }).click();
  await expect(page.getByRole('heading', { level: 1, name: `Year ${lastYear - 1}` })).toBeVisible();
  await expect(page.getByText(`No transactions this year. Press N to add the first one.`)).toBeVisible();
  await expect(page.getByRole('heading', { name: /^Expense budget/ })).toHaveCount(0);
  await expect(page.getByRole('heading', { name: `Accounts in ${lastYear - 1}` })).toBeVisible();
  await page.locator('header').getByRole('button', { name: 'Next year' }).click();
  await expect(page.getByRole('heading', { level: 1, name: `Year ${lastYear}` })).toBeVisible();

  await addTransaction(page, { amount: '50', category: 'Food', description: 'May food', date: `${lastYear}-05-15` });
  await expectRows(page, ['July food', 'July pay', 'May food', 'March food']);
  await expect(page.locator('.month-head')).toHaveText([monthName(lastYear, 7), monthName(lastYear, 5), monthName(lastYear, 3)]);
  await expect(kpi(page, 'Expenses')).toHaveText('PLN 250');
  await expect(budget.locator('.budget-row', { hasText: 'Food' })).toContainText('PLN 250 / PLN 500');

  const keptMonth = monthName(lastYear, now.getMonth() + 1);
  await goTo(page, 'Budget');
  await expect(page.getByRole('heading', { level: 1, name: `Budget: ${keptMonth}` })).toBeVisible();
  await expect(kpiLabel(page)).toHaveText(`Year ${lastYear}`);
  await goTo(page, 'Transactions');
  await expect(page.getByRole('heading', { level: 1, name: `Year ${lastYear}` })).toBeVisible();
  await expect(kpiLabel(page)).toHaveText(`Year ${lastYear}`);
  await expectRows(page, ['July food', 'July pay', 'May food', 'March food']);

  await expect(periodSelect(page)).toHaveValue(`year:${lastYear}`);
  await expect(periodHeading(page).getByRole('button')).toHaveCount(0);
});

test('FLT-01 filters: categories, account and date range combine, a split shows its matching part, chips remove one filter, Clear filters resets (BBB-095)', async ({ page }) => {
  await startWithAccount(page, { name: 'PKO', balance: '5000' });
  await createAccount(page, { name: 'mBank', balance: '1000' });
  await expect(page.getByRole('form', { name: 'New account' })).toBeHidden();
  const day = (d: number) => `${lastYear}-03-${String(d).padStart(2, '0')}`;
  await addWithAccount(page, 'PKO', { amount: '40', category: 'Food', description: 'Groceries early', date: day(5) });
  await addWithAccount(page, 'mBank', { amount: '80', category: 'Bills', description: 'Power', date: day(12) });
  await addWithAccount(page, 'PKO', { amount: '30', category: 'Food', description: 'Groceries late', date: day(20) });
  await addWithAccount(page, 'PKO', { kind: 'Income', amount: '3000', category: 'Salary', description: 'Pay', date: day(11) });
  await addWithAccount(page, 'PKO', { amount: '25', category: 'Food', description: 'Bakery', date: day(14) });
  await addWithAccount(page, 'mBank', { amount: '15', category: 'Food', description: 'Kiosk', date: day(13) });

  await page.getByRole('navigation').getByRole('button', { name: /Add/ }).click();
  let dialog = quickAdd(page);
  await fillTransaction(page, { amount: '100', category: 'Food', description: 'Market split', date: day(12) });
  await dialog.getByLabel('From account').selectOption({ label: 'PKO · PLN' });
  await dialog.getByRole('button', { name: 'Split into lines' }).click();
  await dialog.getByLabel('Line 1 amount').fill('60');
  await dialog.getByLabel('Line 2 category').selectOption({ label: 'Bills' });
  await dialog.getByLabel('Line 2 amount').fill('40');
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog).toBeHidden();

  await page.getByRole('navigation').getByRole('button', { name: /Add/ }).click();
  dialog = quickAdd(page);
  await dialog.getByRole('tab', { name: 'Transfer' }).click();
  await dialog.getByLabel('Amount').fill('200');
  await dialog.getByLabel('From account').selectOption({ label: 'PKO · PLN' });
  await dialog.getByLabel('To account').selectOption({ label: 'mBank · PLN' });
  await dialog.getByLabel('Date').fill(day(13));
  await dialog.getByLabel('Description').fill('To mBank');
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog).toBeHidden();

  await goTo(page, 'Transactions');
  await choosePeriod(page, `${lastYear}-03`);
  await expect(rows(page)).toHaveCount(8);
  await expect(page.locator('section.list .totals')).toHaveCount(0);

  const filtersButton = page.getByRole('button', { name: /^Filters( · \d+)?$/ });
  await filtersButton.click();
  const panel = page.getByRole('dialog', { name: 'Transaction filters' });
  await expect(panel).toBeVisible();
  const from = panel.getByRole('slider', { name: 'Date from' });
  const to = panel.getByRole('slider', { name: 'Date to' });
  await expect(from).toBeFocused();
  await expect(from).toHaveAttribute('aria-valuetext', `01/03/${lastYear}`);
  await expect(to).toHaveAttribute('aria-valuetext', `31/03/${lastYear}`);
  for (let i = 0; i < 9; i++) await from.press('ArrowRight');
  for (let i = 0; i < 16; i++) await to.press('ArrowLeft');
  await expect(from).toHaveAttribute('aria-valuetext', `10/03/${lastYear}`);
  await expect(to).toHaveAttribute('aria-valuetext', `15/03/${lastYear}`);
  await panel.getByRole('group', { name: 'Expense categories' }).getByRole('checkbox', { name: 'Food' }).check();
  await panel.getByRole('group', { name: 'Income categories' }).getByRole('checkbox', { name: 'Salary' }).check();
  await panel.getByRole('group', { name: 'Accounts' }).getByRole('checkbox', { name: 'PKO' }).check();
  await page.keyboard.press('Escape');
  await expect(panel).toBeHidden();
  await expect(filtersButton).toBeFocused();
  await expect(filtersButton).toHaveText(/Filters · 4/);

  await expectRows(page, ['Bakery', 'Market split', 'Pay']);
  const split = rows(page).filter({ hasText: 'Market split' });
  await expect(split.locator('.amt strong')).toContainText('60.00');
  await expect(split.locator('.amt')).toContainText('part of PLN 100.00');
  await expect(page.locator('section.list .totals')).toHaveText('Shown: income +PLN 3,000.00, expenses −PLN 85.00');
  const kinds = page.getByRole('group', { name: 'Kind filter' });
  await expect(kinds.getByRole('button', { name: /^All · 3$/ })).toBeVisible();
  await expect(kinds.getByRole('button', { name: /^Expenses · 2$/ })).toBeVisible();
  await expect(kinds.getByRole('button', { name: /^Income · 1$/ })).toBeVisible();
  await expect(kinds.getByRole('button', { name: /^Transfers · 0$/ })).toBeVisible();

  const active = page.getByRole('group', { name: 'Active filters' });
  await expect(active.getByRole('button', { name: /^Remove filter: / })).toHaveCount(4);
  await expect(active.getByRole('button', { name: `Remove filter: 10/03/${lastYear} – 15/03/${lastYear}` })).toBeVisible();
  await expect(active.getByRole('button', { name: 'Remove filter: Food' })).toBeVisible();
  await expect(active.getByRole('button', { name: 'Remove filter: Salary' })).toBeVisible();
  await active.getByRole('button', { name: 'Remove filter: PKO' }).click();
  await expect(filtersButton).toHaveText(/Filters · 3/);
  await expectRows(page, ['Bakery', 'Kiosk', 'Market split', 'Pay']);
  await expect(page.locator('section.list .totals')).toHaveText('Shown: income +PLN 3,000.00, expenses −PLN 100.00');

  await active.getByRole('button', { name: 'Clear filters' }).click();
  await expect(active).toHaveCount(0);
  await expect(filtersButton).toHaveText(/^\s*Filters\s*$/);
  await expect(rows(page)).toHaveCount(8);
  await expect(page.locator('section.list .totals')).toHaveCount(0);
  await expect(kinds.getByRole('button', { name: /^Transfers · 1$/ })).toBeVisible();
});

test('FLT-02 the amount filter: typed From and To keep the rows whose unsigned base amount is in range, income and expense alike; the chip counts and Clear filters resets it (BBB-132)', async ({ page }) => {
  await startWithAccount(page, { name: 'PKO', balance: '5000' });
  await addWithAccount(page, 'PKO', { amount: '100', category: 'Food', description: 'Shoes' });
  await addWithAccount(page, 'PKO', { kind: 'Income', amount: '110', category: 'Salary', description: 'Side job' });
  await addWithAccount(page, 'PKO', { amount: '5', category: 'Food', description: 'Coffee' });
  await addWithAccount(page, 'PKO', { kind: 'Income', amount: '3000', category: 'Salary', description: 'Pay' });
  await goTo(page, 'Transactions');
  const titles = async () => (await rows(page).locator('.what strong').allTextContents()).map((text) => text.trim()).sort();
  await expect.poll(titles).toEqual(['Coffee', 'Pay', 'Shoes', 'Side job']);

  const panel = await openFilters(page, 'Transaction filters');
  const amount = panel.getByRole('group', { name: 'Amount (PLN)', exact: true });
  await expect(amount.getByRole('slider')).toHaveCount(2);
  await amount.getByRole('textbox', { name: 'Type the amount from', exact: true }).fill('100');
  await amount.getByRole('textbox', { name: 'Type the amount from', exact: true }).press('Tab');
  await amount.getByRole('textbox', { name: 'Type the amount to', exact: true }).fill('150');
  await amount.getByRole('textbox', { name: 'Type the amount to', exact: true }).press('Tab');
  await page.keyboard.press('Escape');
  await expect(panel).toBeHidden();

  await expect.poll(titles).toEqual(['Shoes', 'Side job']);
  await expect(filtersButton(page)).toHaveText(/Filters · 1/);
  await expect(activeFilters(page).getByRole('button', { name: /^Remove filter: Amount: PLN\s100 – PLN\s150$/ })).toBeVisible();
  await expect(page.locator('section.list .totals')).toHaveText('Shown: income +PLN 110.00, expenses −PLN 100.00');

  await activeFilters(page).getByRole('button', { name: 'Clear filters' }).click();
  await expect(activeFilters(page)).toHaveCount(0);
  await expect(filtersButton(page)).toHaveText(/^\s*Filters\s*$/);
  await expect.poll(titles).toEqual(['Coffee', 'Pay', 'Shoes', 'Side job']);
});
