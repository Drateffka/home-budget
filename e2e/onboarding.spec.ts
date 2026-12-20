import type { Page } from '@playwright/test';
import { test, expect } from './fixtures';
import { goTo, openFinanceSection, openFinanceSettings, kpi, openProfile, wizard } from './helpers';

async function createFirstProfile(page: Page, language: 'English' | 'Polski' = 'English') {
  await page.getByRole('radio', { name: language }).click();
  await page.getByRole('button', { name: language === 'English' ? "Let's go" : 'Zaczynamy' }).click();
  await expectStep(page, 2, language);
}

async function expectStep(page: Page, step: number, language: 'English' | 'Polski' = 'English') {
  await expect(wizard(page).getByText(language === 'English' ? `Step ${step} of 4` : `Krok ${step} z 4`, { exact: true })).toBeVisible();
}

function button(page: Page, name: string) {
  return wizard(page).getByRole('button', { name, exact: true });
}

function currency(page: Page, code: string) {
  return wizard(page).getByRole('radio', { name: new RegExp(`^${code}\\b`) });
}

function accountRow(page: Page, n: number) {
  return wizard(page).getByRole('group', { name: `Account ${n}`, exact: true });
}

async function fillAccount(page: Page, n: number, account: { name: string; balance?: string; type?: string }) {
  const row = accountRow(page, n);
  await row.getByLabel('Name', { exact: true }).fill(account.name);
  if (account.type) await row.getByLabel('Type').selectOption({ label: account.type });
  if (account.balance) await row.getByLabel('Opening balance').fill(account.balance);
}

async function toAccountsStep(page: Page) {
  await button(page, 'Next').click();
  await expectStep(page, 3);
}

function sidebar(page: Page) {
  return page.getByRole('navigation');
}

function accountCard(page: Page, name: string) {
  return page.locator('.card.account', { hasText: name });
}

test('ONB-02 choosing EUR as the base currency makes EUR the base on Accounts and the default for new account rows', async ({ page }) => {
  await createFirstProfile(page);
  await currency(page, 'EUR').check();
  await toAccountsStep(page);
  await expect(accountRow(page, 1).getByLabel('Currency')).toHaveValue('EUR');
  await fillAccount(page, 1, { name: 'Revolut', balance: '50' });
  await button(page, 'Next').click();
  await expectStep(page, 4);
  await button(page, 'Finish').click();
  await expect(sidebar(page)).toBeVisible();
  await goTo(page, 'Accounts & rates');
  await expect(page.getByText('Base currency: EUR', { exact: true })).toBeVisible();
  await expect(accountCard(page, 'Revolut')).toContainText('50.00');
  await expect(accountCard(page, 'Revolut')).not.toContainText('≈');
});

test('ONB-07 the wizard creates all accounts and the edited categories, Finish lands on the Dashboard and a restart skips the wizard', async ({ app }) => {
  let page = app.page;
  await createFirstProfile(page);
  await toAccountsStep(page);
  await fillAccount(page, 1, { name: 'PKO', balance: '1000' });
  await button(page, 'Add another account').click();
  await fillAccount(page, 2, { name: 'Wallet', type: 'Cash', balance: '200,50' });
  await button(page, 'Add another account').click();
  await accountRow(page, 2).getByLabel('Name', { exact: true }).press('Enter');
  await expectStep(page, 4);
  await expect(wizard(page).getByRole('heading', { level: 1 })).toHaveText('Categories');
  const expenses = wizard(page).getByRole('region', { name: 'Expense categories' });
  const incomes = wizard(page).getByRole('region', { name: 'Income categories' });
  await expect(expenses.getByRole('listitem')).toHaveText(['Housing', 'Bills', 'Food', 'Transport', 'Health', 'Entertainment', 'Clothes', 'Gifts', 'Irregular', 'Other']);
  await expect(incomes.getByRole('listitem')).toHaveText(['Salary', 'Interest', 'Dividends', 'Refunds', 'Other income']);

  await button(page, 'Remove category Gifts').click();
  await expect(expenses.getByText('Gifts', { exact: true })).toHaveCount(0);
  await button(page, 'Remove category Refunds').click();
  await expect(incomes.getByText('Refunds', { exact: true })).toHaveCount(0);

  const input = wizard(page).getByRole('textbox', { name: 'New category' });
  await input.fill('Pets');
  await button(page, 'Add').click();
  await expect(expenses.getByText('Pets', { exact: true })).toBeVisible();
  await expect(input).toHaveValue('');
  await wizard(page).getByRole('radiogroup', { name: 'Category kind' }).getByRole('radio', { name: 'Income' }).click();
  await input.fill('Side gig');
  await input.press('Enter');
  await expect(incomes.getByText('Side gig', { exact: true })).toBeVisible();
  await expectStep(page, 4);

  await button(page, 'Add').click();
  await expect(wizard(page).getByRole('alert')).toHaveText('Enter a name.');

  await button(page, 'Finish').click();
  await expect(wizard(page)).toHaveCount(0);
  await expect(sidebar(page)).toBeVisible();
  await expect(page).toHaveURL(/\/$/);
  await expect(sidebar(page).getByRole('link', { name: 'Summary' })).toHaveAttribute('aria-current', 'page');
  await expect(kpi(page, 'Net worth')).toContainText('1,201');
  await goTo(page, 'Accounts & rates');
  await expect(page.locator('.card.account')).toHaveCount(2);
  await expect(accountCard(page, 'PKO')).toContainText('1,000.00');
  await expect(accountCard(page, 'Wallet')).toContainText('200.50');
  await expect(page.getByRole('form', { name: 'New account' })).toHaveCount(0);
  await openFinanceSettings(page);
  await openFinanceSection(page, 'General categories');
  const names = page.locator('.cat .name');
  await page.getByRole('tab', { name: 'Expenses' }).click();
  await expect(names.filter({ hasText: /^Pets$/ })).toBeVisible();
  await expect(names.filter({ hasText: /^Food$/ })).toBeVisible();
  await expect(names.filter({ hasText: /^Gifts$/ })).toHaveCount(0);
  await page.getByRole('tab', { name: 'Income' }).click();
  await expect(names.filter({ hasText: /^Side gig$/ })).toBeVisible();
  await expect(names.filter({ hasText: /^Salary$/ })).toBeVisible();
  await expect(names.filter({ hasText: /^Refunds$/ })).toHaveCount(0);
  await app.restart();
  await openProfile(app.page, 'My budget');
  page = app.page;
  await expect(wizard(page)).toHaveCount(0);
  await expect(sidebar(page).getByRole('link', { name: 'Summary' })).toHaveAttribute('aria-current', 'page');
});

test('ONB-08 Skip for now on step 4 keeps the step-3 accounts and lands on Accounts', async ({ page }) => {
  await createFirstProfile(page);
  await toAccountsStep(page);
  await fillAccount(page, 1, { name: 'PKO', balance: '300' });
  await button(page, 'Next').click();
  await expectStep(page, 4);
  await button(page, 'Skip for now').click();
  await expect(wizard(page)).toHaveCount(0);
  await expect(page).toHaveURL(/\/accounts\/?$/);
  await expect(sidebar(page).getByRole('link', { name: 'Accounts & rates' })).toHaveAttribute('aria-current', 'page');
  await expect(page.locator('.card.account')).toHaveCount(1);
  await expect(accountCard(page, 'PKO')).toContainText('300.00');
  await expect(page.getByRole('form', { name: 'New account' })).toHaveCount(0);
});
