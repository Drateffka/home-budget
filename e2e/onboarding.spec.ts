import type { Locator, Page } from '@playwright/test';
import { test, expect } from './fixtures';
import { goTo, kpi, lastProfile, openProfile, pickerHeading, profileTile, readRegistry, skipOnboarding, wizard } from './helpers';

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

async function expectInViewport(page: Page, locator: Locator) {
  const viewport = await page.evaluate(() => ({ width: window.innerWidth, height: window.innerHeight }));
  const box = (await locator.boundingBox())!;
  expect(box.x).toBeGreaterThanOrEqual(0);
  expect(box.y).toBeGreaterThanOrEqual(0);
  expect(box.x + box.width).toBeLessThanOrEqual(viewport.width);
  expect(box.y + box.height).toBeLessThanOrEqual(viewport.height);
}

async function openWizardProfile(page: Page, name: string) {
  await expect(pickerHeading(page)).toBeVisible();
  await profileTile(page, name).click();
  await expectStep(page, 2);
}

test('ONB-01 step 2 shows "Step 2 of 4", PLN preselected and only Next; step 3 adds Back and Skip; Back returns', async ({ page }) => {
  await createFirstProfile(page);
  await expect(wizard(page).getByRole('heading', { level: 1 })).toHaveText('Base currency');
  for (const code of ['PLN', 'EUR', 'USD', 'GBP', 'CHF']) await expect(currency(page, code)).toBeVisible();
  await expect(currency(page, 'PLN')).toBeChecked();
  await expect(button(page, 'Next')).toBeVisible();
  await expect(button(page, 'Back')).toHaveCount(0);
  await expect(button(page, 'Skip for now')).toHaveCount(0);
  await expect(sidebar(page)).toHaveCount(0);
  await toAccountsStep(page);
  await expect(wizard(page).getByRole('heading', { level: 1 })).toHaveText('Your accounts');
  await expect(button(page, 'Back')).toBeVisible();
  await expect(button(page, 'Skip for now')).toBeVisible();
  await button(page, 'Back').click();
  await expectStep(page, 2);
  await expect(currency(page, 'PLN')).toBeChecked();
});

test('ONB-01b the wizard is in Polish after a Polish first start', async ({ page }) => {
  await createFirstProfile(page, 'Polski');
  await expect(wizard(page).getByRole('heading', { level: 1 })).toHaveText('Waluta bazowa');
  await expect(button(page, 'Wstecz')).toHaveCount(0);
  await expect(button(page, 'Pomiń na razie')).toHaveCount(0);
  await button(page, 'Dalej').click();
  await expectStep(page, 3, 'Polski');
  await expect(wizard(page).getByRole('heading', { level: 1 })).toHaveText('Twoje konta');
  await expect(button(page, 'Wstecz')).toBeVisible();
  await expect(button(page, 'Pomiń na razie')).toBeVisible();
  await button(page, 'Dalej').click();
  await expect(wizard(page).getByRole('alert')).toHaveText('Dodaj co najmniej jedno konto.');
  await wizard(page).getByRole('group', { name: 'Konto 1', exact: true }).getByLabel('Nazwa', { exact: true }).fill('Konto PKO');
  await button(page, 'Dalej').click();
  await expectStep(page, 4, 'Polski');
  await expect(button(page, 'Zakończ')).toBeVisible();
  await button(page, 'Zakończ').click();
  await expect(sidebar(page).getByRole('link', { name: 'Panel' })).toHaveAttribute('aria-current', 'page');
});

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

test('ONB-03 step 3 needs at least one account, a name on every filled row and unique names', async ({ page }) => {
  await createFirstProfile(page);
  await toAccountsStep(page);
  await button(page, 'Next').click();
  await expect(wizard(page).getByRole('alert')).toHaveText('Add at least one account.');
  await expectStep(page, 3);
  await accountRow(page, 1).getByLabel('Opening balance').fill('100');
  await button(page, 'Next').click();
  await expect(wizard(page).getByRole('alert')).toHaveText('Enter a name.');
  await expectStep(page, 3);
  await accountRow(page, 1).getByLabel('Name', { exact: true }).fill('PKO');
  await button(page, 'Add another account').click();
  await fillAccount(page, 2, { name: 'pko' });
  await button(page, 'Next').click();
  await expect(wizard(page).getByRole('alert')).toHaveText('An account with this name already exists.');
  await expectStep(page, 3);
  await accountRow(page, 2).getByLabel('Name', { exact: true }).fill('');
  await button(page, 'Next').click();
  await expectStep(page, 4);
  await expect(wizard(page).getByRole('alert')).toHaveCount(0);
});

test('ONB-04 suggestion chips fill the first empty row or add a row with name and type; rows can be removed', async ({ page }) => {
  await createFirstProfile(page);
  await toAccountsStep(page);
  const chips = wizard(page).getByRole('group', { name: 'Suggestions' });
  await expect(chips.getByRole('button')).toHaveText(['Personal account', 'Cash', 'Savings']);
  await expect(wizard(page).getByRole('button', { name: /^Remove account/ })).toHaveCount(0);

  await chips.getByRole('button', { name: 'Personal account' }).click();
  await expect(accountRow(page, 1).getByLabel('Name', { exact: true })).toHaveValue('Personal account');
  await expect(accountRow(page, 1).getByLabel('Type').locator('option:checked')).toHaveText('Current account');
  await expect(accountRow(page, 1).getByLabel('Opening balance')).toBeFocused();

  await chips.getByRole('button', { name: 'Cash' }).click();
  await expect(accountRow(page, 2).getByLabel('Name', { exact: true })).toHaveValue('Cash');
  await expect(accountRow(page, 2).getByLabel('Type').locator('option:checked')).toHaveText('Cash');
  await expect(accountRow(page, 2).getByLabel('Opening balance')).toBeFocused();

  await button(page, 'Add another account').click();
  await expect(accountRow(page, 3).getByLabel('Name', { exact: true })).toHaveValue('');
  await chips.getByRole('button', { name: 'Savings' }).click();
  await expect(accountRow(page, 3).getByLabel('Name', { exact: true })).toHaveValue('Savings');
  await expect(accountRow(page, 3).getByLabel('Type').locator('option:checked')).toHaveText('Savings');
  await expect(accountRow(page, 4)).toHaveCount(0);

  await button(page, 'Remove account 2').click();
  await expect(accountRow(page, 3)).toHaveCount(0);
  await expect(accountRow(page, 2).getByLabel('Name', { exact: true })).toHaveValue('Savings');
  await expect(accountRow(page, 1).getByLabel('Name', { exact: true })).toHaveValue('Personal account');
});

test('ONB-05 the opening balance mask accepts only digits and one separator with 2 decimals', async ({ page }) => {
  await createFirstProfile(page);
  await toAccountsStep(page);
  const balance = accountRow(page, 1).getByLabel('Opening balance');
  await balance.pressSequentially('1a2b,3.456x');
  await expect(balance).toHaveValue('12,34');
});

test('ONB-06 removing a default category and adding own ones in step 4 shows in Settings > Categories', async ({ page }) => {
  await createFirstProfile(page);
  await toAccountsStep(page);
  await fillAccount(page, 1, { name: 'PKO', balance: '1000' });
  await button(page, 'Next').click();
  await expectStep(page, 4);
  await expect(wizard(page).getByRole('heading', { level: 1 })).toHaveText('Categories');
  const expenses = wizard(page).getByRole('region', { name: 'Expense categories' });
  const incomes = wizard(page).getByRole('region', { name: 'Income categories' });
  await expect(expenses.getByRole('listitem')).toHaveText(['Housing', 'Bills', 'Food', 'Transport', 'Health', 'Entertainment', 'Clothes', 'Gifts', 'Irregular', 'Other']);
  await expect(incomes.getByRole('listitem')).toHaveText(['Salary', 'Interest', 'Refunds', 'Other income']);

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
  await expect(sidebar(page)).toBeVisible();
  await goTo(page, 'Settings');
  const names = page.locator('.cat .name');
  await page.getByRole('tab', { name: 'Expenses' }).click();
  await expect(names.filter({ hasText: /^Pets$/ })).toBeVisible();
  await expect(names.filter({ hasText: /^Food$/ })).toBeVisible();
  await expect(names.filter({ hasText: /^Gifts$/ })).toHaveCount(0);
  await page.getByRole('tab', { name: 'Income' }).click();
  await expect(names.filter({ hasText: /^Side gig$/ })).toBeVisible();
  await expect(names.filter({ hasText: /^Salary$/ })).toBeVisible();
  await expect(names.filter({ hasText: /^Refunds$/ })).toHaveCount(0);
});

test('ONB-07 Finish creates all accounts and lands on the Dashboard; Enter submits a step', async ({ page }) => {
  await createFirstProfile(page);
  await toAccountsStep(page);
  await fillAccount(page, 1, { name: 'PKO', balance: '1000' });
  await button(page, 'Add another account').click();
  await fillAccount(page, 2, { name: 'Wallet', type: 'Cash', balance: '200,50' });
  await button(page, 'Add another account').click();
  await accountRow(page, 2).getByLabel('Name', { exact: true }).press('Enter');
  await expectStep(page, 4);
  await button(page, 'Finish').click();
  await expect(wizard(page)).toHaveCount(0);
  await expect(sidebar(page)).toBeVisible();
  await expect(page).toHaveURL(/\/$/);
  await expect(sidebar(page).getByRole('link', { name: 'Dashboard' })).toHaveAttribute('aria-current', 'page');
  await expect(kpi(page, 'Net worth')).toContainText('1,201');
  await goTo(page, 'Accounts & rates');
  await expect(page.locator('.card.account')).toHaveCount(2);
  await expect(accountCard(page, 'PKO')).toContainText('1,000.00');
  await expect(accountCard(page, 'Wallet')).toContainText('200.50');
  await expect(page.getByRole('form', { name: 'New account' })).toHaveCount(0);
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

test('ONB-08b Skip for now on step 3 saves no accounts and lands on Accounts with no dialog; New account opens the form (TST-024)', async ({ page }) => {
  await createFirstProfile(page);
  await toAccountsStep(page);
  await fillAccount(page, 1, { name: 'Not saved', balance: '10' });
  await button(page, 'Skip for now').click();
  await expect(wizard(page)).toHaveCount(0);
  await expect(page).toHaveURL(/\/accounts\/?$/);
  await expect(page.getByRole('heading', { level: 1, name: 'Accounts & rates' })).toBeVisible();
  await expect(sidebar(page).getByRole('link', { name: 'Accounts & rates' })).toHaveAttribute('aria-current', 'page');
  await expect(page.getByText('You have no accounts yet. Add the first one, e.g. your current account or cash.')).toBeVisible();
  await expect(page.getByRole('form', { name: 'New account' })).toHaveCount(0);
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expect(page.locator('.card.account')).toHaveCount(0);
  await page.getByRole('button', { name: 'New account' }).click();
  const form = page.getByRole('form', { name: 'New account' });
  await expect(form).toBeVisible();
  await form.getByRole('button', { name: 'Cancel' }).click();
  await expect(form).toHaveCount(0);
  await expect(page.locator('.card.account')).toHaveCount(0);
});

test('ONB-08c Polish: Pomiń na razie on step 3 lands on Konta i kursy with no dialog, also after leaving and coming back (TST-024)', async ({ page }) => {
  await createFirstProfile(page, 'Polski');
  await wizard(page).getByRole('button', { name: 'Dalej', exact: true }).click();
  await expectStep(page, 3, 'Polski');
  await wizard(page).getByRole('button', { name: 'Pomiń na razie', exact: true }).click();
  await expect(wizard(page)).toHaveCount(0);
  await expect(page.getByRole('heading', { level: 1, name: 'Konta i kursy' })).toBeVisible();
  await expect(page.getByText('Nie masz jeszcze żadnego konta. Dodaj pierwsze, np. konto osobiste albo gotówkę.')).toBeVisible();
  await expect(page.getByRole('form', { name: 'Nowe konto' })).toHaveCount(0);
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await goTo(page, 'Ustawienia');
  await goTo(page, 'Konta i kursy');
  await expect(page.getByRole('heading', { level: 1, name: 'Konta i kursy' })).toBeVisible();
  await expect(page.getByRole('form', { name: 'Nowe konto' })).toHaveCount(0);
  await page.getByRole('button', { name: 'Nowe konto' }).click();
  const form = page.getByRole('form', { name: 'Nowe konto' });
  await form.getByLabel('Nazwa', { exact: true }).fill('PKO');
  await form.getByRole('button', { name: 'Zapisz' }).click();
  await expect(form).toHaveCount(0);
  await expect(page.locator('.card.account', { hasText: 'PKO' })).toBeVisible();
});

test('ONB-09 closing the app mid-wizard resumes at step 2 with the saved base currency', async ({ app }) => {
  await createFirstProfile(app.page);
  await currency(app.page, 'EUR').check();
  await toAccountsStep(app.page);
  await fillAccount(app.page, 1, { name: 'Draft only', balance: '5' });
  await app.restart();
  const page = app.page;
  await openWizardProfile(page, 'My budget');
  await expect(sidebar(page)).toHaveCount(0);
  await expect(currency(page, 'EUR')).toBeChecked();
  await expect(button(page, 'Back')).toHaveCount(0);
  await toAccountsStep(page);
  await expect(accountRow(page, 1).getByLabel('Name', { exact: true })).toHaveValue('');
  await expect(accountRow(page, 1).getByLabel('Currency')).toHaveValue('EUR');
});

test('ONB-10 after Finish a restart opens the profile without the wizard', async ({ app }) => {
  await createFirstProfile(app.page);
  await toAccountsStep(app.page);
  await fillAccount(app.page, 1, { name: 'PKO', balance: '1000' });
  await button(app.page, 'Next').click();
  await expectStep(app.page, 4);
  await button(app.page, 'Finish').click();
  await expect(sidebar(app.page)).toBeVisible();
  await app.restart();
  await openProfile(app.page, 'My budget');
  await expect(wizard(app.page)).toHaveCount(0);
  await expect(sidebar(app.page).getByRole('link', { name: 'Dashboard' })).toHaveAttribute('aria-current', 'page');
});

test('ONB-10b after Skip on step 3 (no accounts) a restart opens the profile without the wizard', async ({ app }) => {
  await createFirstProfile(app.page);
  await skipOnboarding(app.page);
  await app.restart();
  await openProfile(app.page, 'My budget');
  await expect(wizard(app.page)).toHaveCount(0);
});

test('ONB-11 a second profile from Add profile gets the wizard; an imported profile never does', async ({ app }) => {
  await createFirstProfile(app.page);
  const path = app.file('mid-wizard.bbb');
  app.env.BBB_E2E_DIALOG_PATH = path;
  await app.restart();
  const page = app.page;
  await expect(pickerHeading(page)).toBeVisible();
  await page.getByRole('button', { name: 'Profile options: My budget', exact: true }).click();
  await page.getByRole('menu', { name: 'Profile options: My budget' }).getByRole('menuitem', { name: 'Export profile' }).click();
  await expect(page.getByRole('status').filter({ hasText: `Profile exported to ${path}` })).toBeVisible();

  await page.getByRole('button', { name: 'Import profile', exact: true }).click();
  const dialog = page.getByRole('form', { name: 'Import profile' });
  await dialog.getByLabel('Profile name').fill('Imported');
  await dialog.getByRole('button', { name: 'Import', exact: true }).click();
  await expect(dialog).toBeHidden();
  await openProfile(page, 'Imported');
  await expect(wizard(page)).toHaveCount(0);
  await expect(sidebar(page).getByText('Imported', { exact: true })).toBeVisible();

  await sidebar(page).getByRole('button', { name: 'Switch profile' }).click();
  await openWizardProfile(page, 'My budget');

  await app.restart();
  await expect(pickerHeading(app.page)).toBeVisible();
  await app.page.getByRole('button', { name: 'Add profile', exact: true }).click();
  const add = app.page.getByRole('form', { name: 'New profile' });
  await expect(add.getByText('Step 1 of 4', { exact: true })).toBeVisible();
  await add.getByLabel('Profile name').fill('Second');
  await add.getByRole('button', { name: 'Create profile' }).click();
  await expectStep(app.page, 2);
  expect(lastProfile(app).name).toBe('Second');
  expect(readRegistry(app).profiles).toHaveLength(3);
});

test('ONB-12 at the minimum window 960x640 the wizard card fits and its footer buttons stay visible', async ({ page }) => {
  await createFirstProfile(page);
  await page.setViewportSize({ width: 960, height: 640 });
  const card = wizard(page);
  await expectInViewport(page, card);
  await expectInViewport(page, button(page, 'Next'));
  await toAccountsStep(page);
  for (let i = 0; i < 4; i++) await button(page, 'Add another account').click();
  await expect(accountRow(page, 5)).toBeAttached();
  await expectInViewport(page, card);
  expect(await card.locator('.body').evaluate((el) => el.scrollHeight > el.clientHeight)).toBe(true);
  for (const name of ['Back', 'Skip for now', 'Next']) await expectInViewport(page, button(page, name));
  await expectInViewport(page, wizard(page).getByRole('heading', { level: 1 }));
  await fillAccount(page, 1, { name: 'PKO', balance: '100' });
  await button(page, 'Next').click();
  await expectStep(page, 4);
  await expectInViewport(page, card);
  for (const name of ['Back', 'Skip for now', 'Finish']) await expectInViewport(page, button(page, name));
});
