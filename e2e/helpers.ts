import { expect, type Page } from '@playwright/test';

export function isoDate(date: Date): string {
  return `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, '0')}-${String(date.getDate()).padStart(2, '0')}`;
}

export function firstOfMonth(monthsAgo: number): string {
  const now = new Date();
  return isoDate(new Date(now.getFullYear(), now.getMonth() - monthsAgo, 1));
}

export async function startApp(page: Page, language: 'English' | 'Polski' = 'English') {
  await page.getByRole('radio', { name: language }).click();
  await page.getByRole('button', { name: language === 'English' ? "Let's go" : 'Zaczynamy' }).click();
  await expect(page.getByRole('form')).toBeVisible();
}

export async function goTo(page: Page, name: string) {
  await page.getByRole('navigation').getByRole('link', { name, exact: true }).click();
}

export interface AccountData {
  name: string;
  currency?: string;
  balance?: string;
  type?: string;
}

export async function createAccount(page: Page, account: AccountData) {
  const form = page.getByRole('form', { name: 'New account' });
  if (!(await form.isVisible())) await page.getByRole('button', { name: 'New account' }).click();
  await form.getByLabel('Name').fill(account.name);
  if (account.type) await form.getByLabel('Type').selectOption({ label: account.type });
  if (account.currency) await form.getByLabel('Currency').selectOption(account.currency);
  if (account.balance) await form.getByLabel('Opening balance').fill(account.balance);
  await form.getByRole('button', { name: 'Save' }).click();
}

export async function startWithAccount(page: Page, account: AccountData = { name: 'PKO', balance: '1000' }) {
  await startApp(page);
  await createAccount(page, account);
  await expect(page.getByRole('form', { name: 'New account' })).toBeHidden();
}

export interface TransactionData {
  kind?: 'Expense' | 'Income' | 'Transfer';
  amount: string;
  category?: string;
  date?: string;
  description?: string;
  repeat?: string;
  auto?: boolean;
}

export function quickAdd(page: Page) {
  return page.getByRole('dialog', { name: /New transaction|Edit transaction/ });
}

export async function addTransaction(page: Page, tx: TransactionData) {
  await page.getByRole('navigation').getByRole('button', { name: /Add/ }).click();
  const dialog = quickAdd(page);
  await fillTransaction(page, tx);
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog).toBeHidden();
}

export async function fillTransaction(page: Page, tx: TransactionData) {
  const dialog = quickAdd(page);
  if (tx.kind) await dialog.getByRole('tab', { name: tx.kind }).click();
  await dialog.getByLabel('Amount').fill(tx.amount);
  if (tx.category) {
    const chip = dialog.getByRole('button', { name: tx.category, exact: true });
    if (await chip.count()) await chip.click();
    else await dialog.getByLabel('Other categories').selectOption({ label: tx.category });
  }
  if (tx.date) await dialog.getByLabel('Date').fill(tx.date);
  if (tx.description) await dialog.getByLabel('Description').fill(tx.description);
  if (tx.repeat) await dialog.getByLabel('Repeat').selectOption({ label: tx.repeat });
  if (tx.auto) await dialog.getByRole('checkbox').check();
}

export function kpi(page: Page, name: string) {
  return page.locator('header .kpi').filter({ has: page.locator('.name', { hasText: name }) }).locator('.value');
}
