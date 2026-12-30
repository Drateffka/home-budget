import { test, expect } from './fixtures';
import type { Locator, Page } from '@playwright/test';
import { acceptConfirm, addTransaction, cancelConfirm, confirmation, createAccount, fillTransaction, goTo, kpi, quickAdd, startApp, startWithAccount } from './helpers';

test('ACC-01 account with opening balance counts into net worth', async ({ page }) => {
  await startWithAccount(page, { name: 'PKO', balance: '1000' });
  await expect(page.locator('.card.account', { hasText: 'PKO' })).toContainText('1,000.00');
  await expect(kpi(page, 'Net worth')).toContainText('1,000');
});

test('TX-01 expense updates balance and KPI', async ({ page }) => {
  await startWithAccount(page);
  await addTransaction(page, { amount: '12.50', category: 'Food', description: 'Bread' });
  await expect(kpi(page, 'Expenses')).toContainText('13');
  await expect(page.locator('.card.account', { hasText: 'PKO' })).toContainText('987.50');
  await goTo(page, 'Transactions');
  await expect(page.getByRole('button', { name: /Bread/ })).toContainText('12.50');
});

test('TX-03 transfer between own accounts is neutral', async ({ page }) => {
  await startWithAccount(page);
  await createAccount(page, { name: 'Savings', type: 'Savings' });
  await page.getByRole('navigation').getByRole('button', { name: /Add/ }).click();
  const dialog = quickAdd(page);
  await dialog.getByRole('tab', { name: 'Transfer' }).click();
  await dialog.getByLabel('Amount').fill('300');
  await dialog.getByLabel('From account').selectOption({ label: 'PKO · PLN' });
  await dialog.getByLabel('To account').selectOption({ label: 'Savings · PLN' });
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog).toBeHidden();
  await expect(page.locator('.card.account', { hasText: 'Savings' })).toContainText('300.00');
  await expect(kpi(page, 'Net worth')).toContainText('1,000');
  await expect(kpi(page, 'Income')).toContainText('0');
  await expect(kpi(page, 'Expenses')).toContainText('0');
});

test('TX-06 quick add validation: amount mask, missing category and split lines that do not add up', async ({ page }) => {
  await startWithAccount(page);
  await page.getByRole('navigation').getByRole('button', { name: /Add/ }).click();
  const dialog = quickAdd(page);
  const amount = dialog.getByLabel('Amount');
  await amount.pressSequentially('1a2,3.456');
  await expect(amount).toHaveValue('12,34');
  await fillTransaction(page, { amount: '100' });
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog.getByRole('alert')).toHaveText('Choose a category.');
  await fillTransaction(page, { amount: '100', category: 'Food' });
  await dialog.getByRole('button', { name: 'Split into lines' }).click();
  await dialog.getByLabel('Line 1 amount').fill('60');
  await dialog.getByLabel('Line 2 category').selectOption({ label: 'Bills' });
  await dialog.getByLabel('Line 2 amount').fill('30');
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog.getByRole('alert')).toHaveText('The lines do not add up to the amount.');
  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();
  await goTo(page, 'Transactions');
  await expect(page.getByText('No transactions this month')).toBeVisible();
});

test('TX-08 keyboard only: the dialog opens in the description, Tab runs down the left column (description, category), then the right one (account, date, repeat, amount) to the buttons; Ctrl+Enter keeps the dialog, Enter saves and closes (BBB-093, TST-042)', async ({ page }) => {
  await startWithAccount(page);
  await page.keyboard.press('n');
  const dialog = quickAdd(page);
  await expect(dialog).toBeVisible();
  const description = dialog.getByLabel('Description');
  await expect(description).toBeFocused();
  const food = dialog.getByRole('button', { name: 'Food', exact: true });
  await expect(food).toBeVisible();
  const left = [description, dialog.locator('.chips')];
  const account = dialog.getByLabel('From account');
  const date = dialog.getByLabel('Date', { exact: true });
  const repeat = dialog.getByLabel('Repeat');
  const amount = dialog.getByLabel('Amount');
  const boxes = (fields: Locator[]) => Promise.all(fields.map(async (field) => (await field.boundingBox())!));
  const [descriptionBox, chipsBox] = await boxes(left);
  const [accountBox, dateBox, repeatBox, amountBox] = await boxes([account, date, repeat, amount]);
  expect(chipsBox.y).toBeGreaterThanOrEqual(descriptionBox.y + descriptionBox.height);
  const leftEdge = Math.max(descriptionBox.x + descriptionBox.width, chipsBox.x + chipsBox.width);
  for (const box of [accountBox, dateBox, repeatBox, amountBox]) expect(box.x).toBeGreaterThanOrEqual(leftEdge);
  expect(dateBox.y).toBeCloseTo(accountBox.y, 0);
  expect(dateBox.x).toBeGreaterThanOrEqual(accountBox.x + accountBox.width);
  expect(repeatBox.y).toBeGreaterThanOrEqual(accountBox.y + accountBox.height);
  expect(amountBox.y).toBeGreaterThanOrEqual(repeatBox.y + repeatBox.height);

  const tabStops = [description, food, account, date, repeat, amount, dialog.getByRole('button', { name: 'Add another', exact: true }), dialog.getByRole('button', { name: 'Save', exact: true })];
  const visited: number[] = [];
  for (let step = 0; step < 40 && visited.at(-1) !== tabStops.length - 1; step++) {
    const focused = (await Promise.all(tabStops.map((field) => field.evaluate((element) => element === document.activeElement)))).indexOf(true);
    if (focused >= 0 && focused !== visited.at(-1)) visited.push(focused);
    await page.keyboard.press('Tab');
  }
  expect(visited).toEqual(tabStops.map((_, index) => index));
  await description.focus();
  await page.keyboard.type('First');
  await dialog.getByRole('button', { name: 'Food', exact: true }).click();
  await dialog.getByLabel('Amount').fill('20');
  await page.keyboard.press('Control+Enter');
  await expect(dialog.getByLabel('Amount')).toHaveValue('');
  await expect(description).toHaveValue('');
  await expect(description).toBeFocused();
  await page.keyboard.type('Second');
  await dialog.getByRole('button', { name: 'Food', exact: true }).click();
  await dialog.getByLabel('Amount').fill('30');
  await page.keyboard.press('Enter');
  await expect(dialog).toBeHidden();
  await goTo(page, 'Transactions');
  await expect(page.getByRole('button', { name: /First/ })).toBeVisible();
  await expect(page.getByRole('button', { name: /Second/ })).toBeVisible();
});

test('TX-16 delete a transaction restores the balance', async ({ page }) => {
  await startWithAccount(page);
  await addTransaction(page, { amount: '100', category: 'Food', description: 'To delete' });
  await goTo(page, 'Transactions');
  await page.getByRole('button', { name: /To delete/ }).click();
  await quickAdd(page).getByRole('button', { name: 'Delete' }).click();
  await acceptConfirm(page, { title: 'Delete this transaction?', button: 'Delete' });
  await expect(page.getByText('No transactions this month')).toBeVisible();
  await expect(kpi(page, 'Net worth')).toContainText('1,000');
});

test('TX-22 double click on Save creates one transaction', async ({ page }) => {
  await startWithAccount(page);
  await page.getByRole('navigation').getByRole('button', { name: /Add/ }).click();
  await fillTransaction(page, { amount: '5', category: 'Food', description: 'Once' });
  await quickAdd(page).getByRole('button', { name: 'Save', exact: true }).dblclick();
  await goTo(page, 'Transactions');
  await expect(page.getByRole('button', { name: /Once/ })).toHaveCount(1);
});

test('ACC-04 EUR account without a rate blocks transactions', async ({ page }) => {
  await startApp(page);
  await createAccount(page, { name: 'Revolut', currency: 'EUR' });
  await page.getByRole('navigation').getByRole('button', { name: /Add/ }).click();
  await fillTransaction(page, { amount: '10', category: 'Food' });
  await quickAdd(page).getByRole('button', { name: 'Save', exact: true }).click();
  await expect(quickAdd(page).getByRole('alert')).toContainText('no exchange rate');
});

test('ACC-26 a currency outside the NBP list gets a manual rate and works in an account and a transaction in the base currency (BBB-082)', async ({ page }) => {
  await startWithAccount(page);
  const rates = page.locator('aside.rates');
  await rates.getByRole('button', { name: 'Add a currency not on the NBP list', exact: true }).click();
  const form = page.getByRole('form', { name: 'Add a currency not on the NBP list' });
  await form.getByLabel('Currency code', { exact: true }).fill('bbc');
  await form.getByLabel('Currency name', { exact: true }).fill('Bad Boy Coin');
  await form.getByRole('button', { name: 'Add', exact: true }).click();
  await expect(page.getByRole('status').filter({ hasText: 'Currency BBC added. Enter its rate.' })).toBeVisible();
  await expect(rates).toContainText('Bad Boy Coin · no NBP rate, enter it yourself');
  await expect(rates.getByRole('button', { name: 'Delete currency BBC', exact: true })).toBeVisible();

  const rateRow = rates.locator('.rate-row').filter({ hasText: 'BBC' });
  await rateRow.getByLabel('BBC rate: PLN per 1 BBC').fill('2.5');
  await rateRow.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(rates).toContainText(/\d{4}-\d{2}-\d{2}: 2[.,]5/);

  await createAccount(page, { name: 'Coins', currency: 'BBC', balance: '100' });
  await expect(page.locator('.card.account', { hasText: 'Coins' })).toContainText('100.00');
  await expect(kpi(page, 'Net worth')).toContainText('1,250');
  await expect(rates.getByRole('button', { name: 'Delete currency BBC', exact: true })).toHaveCount(0);

  await page.getByRole('navigation').getByRole('button', { name: /Add/ }).click();
  await fillTransaction(page, { amount: '10', category: 'Food', description: 'Coin snack' });
  await quickAdd(page).getByLabel('From account').selectOption({ label: 'Coins · BBC' });
  await quickAdd(page).getByRole('button', { name: 'Save', exact: true }).click();
  await expect(quickAdd(page)).toBeHidden();
  await expect(page.locator('.card.account', { hasText: 'Coins' })).toContainText('90.00');
  await expect(kpi(page, 'Expenses')).toContainText('25');
  await expect(kpi(page, 'Net worth')).toContainText('1,225');
});

test('SPL-01 a split 60 + 40 is saved as two lines; editing keeps its lines and checks the sum', async ({ page }) => {
  await startWithAccount(page);
  await page.getByRole('navigation').getByRole('button', { name: /Add/ }).click();
  const dialog = quickAdd(page);
  await fillTransaction(page, { amount: '100', category: 'Food', description: 'Shop' });
  await dialog.getByRole('button', { name: 'Split into lines' }).click();
  await dialog.getByLabel('Line 1 amount').fill('60');
  await dialog.getByLabel('Line 2 category').selectOption({ label: 'Bills' });
  await dialog.getByLabel('Line 2 amount').fill('40');
  await expect(dialog.getByText(/Left to assign: 0/)).toBeVisible();
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog).toBeHidden();
  await goTo(page, 'Transactions');
  await expect(page.getByRole('button', { name: /Shop/ })).toContainText('2 lines');
  await page.getByRole('button', { name: /Shop/ }).click();
  await expect(dialog.getByLabel('Line 1 amount')).toHaveValue('60.00');
  await expect(dialog.getByLabel('Line 2 amount')).toHaveValue('40.00');
  await dialog.getByLabel('Line 2 amount').fill('30');
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog.getByRole('alert')).toHaveText('The lines do not add up to the amount.');
  await dialog.getByLabel('Line 1 amount').fill('70');
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog).toBeHidden();
  await expect(kpi(page, 'Expenses')).toContainText('100');
});

function accountCard(page: Page, name: string) {
  return page.locator('.card.account').filter({ has: page.locator('strong', { hasText: new RegExp(`^${name}$`) }) });
}

const deleteSpareConfirm = { title: 'Delete the account Spare?', button: 'Delete' };
const archivePkoConfirm = { title: 'Archive the account PKO?', message: /^Balance: .*900\.00.*\. The account stays in the history but is hidden from lists\.$/, button: 'Archive' };

test('ACC-22 account lifecycle: an unused account is deleted, a zero balance archives without asking, a balance asks first; archived accounts restore (BBB-028)', async ({ page }) => {
  await startWithAccount(page, { name: 'PKO', balance: '1000' });
  await createAccount(page, { name: 'Spare', balance: '10' });
  const spare = accountCard(page, 'Spare');
  await expect(spare.getByRole('button', { name: 'Delete' })).toBeVisible();
  await expect(spare.getByRole('button', { name: 'Archive' })).toHaveCount(0);
  await spare.getByRole('button', { name: 'Delete' }).click();
  await cancelConfirm(page, deleteSpareConfirm);
  await expect(spare).toBeVisible();
  await spare.getByRole('button', { name: 'Delete' }).click();
  await acceptConfirm(page, deleteSpareConfirm);
  await expect(page.getByRole('status').filter({ hasText: 'Account Spare deleted.' })).toBeVisible();
  await expect(spare).toHaveCount(0);
  await expect(page.getByRole('button', { name: /^Show archived/ })).toHaveCount(0);
  await expect(kpi(page, 'Net worth')).toContainText('1,000');

  await createAccount(page, { name: 'Wallet', balance: '50' });
  await expect(page.getByRole('form', { name: 'New account' })).toBeHidden();
  await page.getByRole('navigation').getByRole('button', { name: /Add/ }).click();
  const dialog = quickAdd(page);
  await expect(dialog.getByLabel('From account').locator('option', { hasText: 'Spare' })).toHaveCount(0);
  await fillTransaction(page, { amount: '50', category: 'Food', description: 'Lunch' });
  await dialog.getByLabel('From account').selectOption({ label: 'Wallet · PLN' });
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog).toBeHidden();
  const wallet = accountCard(page, 'Wallet');
  await expect(wallet).toContainText('0.00');
  await expect(wallet.getByRole('button', { name: 'Delete' })).toHaveCount(0);
  await wallet.getByRole('button', { name: 'Archive' }).click();
  await expect(page.getByRole('status').filter({ hasText: 'Account Wallet archived.' })).toBeVisible();
  await expect(confirmation(page)).toHaveCount(0);
  await expect(wallet).toHaveCount(0);
  await page.getByRole('button', { name: 'Show archived (1)' }).click();
  await wallet.getByRole('button', { name: 'Restore' }).click();
  await expect(page.getByRole('status').filter({ hasText: 'Account Wallet restored.' })).toBeVisible();

  await page.getByRole('navigation').getByRole('button', { name: /Add/ }).click();
  await fillTransaction(page, { amount: '100', category: 'Food', description: 'Groceries' });
  await dialog.getByLabel('From account').selectOption({ label: 'PKO · PLN' });
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog).toBeHidden();
  const pko = accountCard(page, 'PKO');
  await expect(pko.getByRole('button', { name: 'Delete' })).toHaveCount(0);
  await pko.getByRole('button', { name: 'Archive' }).click();
  await cancelConfirm(page, archivePkoConfirm);
  await expect(pko).toBeVisible();
  await expect(pko).not.toHaveClass(/archived/);
  await pko.getByRole('button', { name: 'Archive' }).click();
  await acceptConfirm(page, archivePkoConfirm);
  await expect(page.getByRole('status').filter({ hasText: 'Account PKO archived.' })).toBeVisible();
  await expect(pko).toHaveClass(/archived/);
  await page.getByRole('navigation').getByRole('button', { name: /Add/ }).click();
  await expect(dialog.getByLabel('From account').locator('option', { hasText: 'PKO' })).toHaveCount(0);
  await expect(dialog.getByLabel('From account').locator('option', { hasText: 'Wallet' })).toHaveCount(1);
  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();
  await pko.getByRole('button', { name: 'Restore' }).click();
  await expect(page.getByRole('status').filter({ hasText: 'Account PKO restored.' })).toBeVisible();
  await expect(pko).not.toHaveClass(/archived/);
});

type Invoke = { __TAURI_INTERNALS__: { invoke: (cmd: string, args: unknown) => Promise<unknown> } };

async function savedLines(page: Page, description: string) {
  const now = new Date();
  const month = `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, '0')}`;
  const rows = (await page.evaluate((month) => (window as unknown as Invoke).__TAURI_INTERNALS__.invoke('list_transactions', { month }), month)) as {
    description: string;
    amount: number;
    lines: { amount: number; category_name: string | null }[];
  }[];
  const row = rows.find((r) => r.description === description)!;
  return { amount: row.amount, lines: row.lines.map((line) => [line.category_name, line.amount]) };
}

test('TX-33 a new category made in Quick add: "+", a name and Enter create and select it with the dialog still open, and the next Enter saves the expense with it; in a split the line "+" makes a category for that line (BBB-176)', async ({ page }) => {
  await startWithAccount(page);
  await page.keyboard.press('n');
  const dialog = quickAdd(page);
  await expect(dialog).toBeVisible();
  await dialog.getByLabel('Description').fill('Bike service');
  await dialog.getByLabel('Amount').fill('149');
  await dialog.getByRole('button', { name: 'New category', exact: true }).click();
  const name = dialog.getByRole('textbox', { name: 'New category', exact: true });
  await expect(name).toBeFocused();
  await name.fill('Bicycle');
  await page.keyboard.press('Enter');
  await expect(dialog).toBeVisible();
  await expect(name).toHaveCount(0);
  await expect(dialog.getByRole('button', { name: 'Bicycle', exact: true })).toHaveAttribute('aria-pressed', 'true');
  await expect(dialog.getByRole('button', { name: 'Bicycle', exact: true })).toBeFocused();
  await expect(dialog.getByLabel('Amount')).toHaveValue(/^149([.,]00)?$/);
  await page.keyboard.press('Enter');
  await expect(dialog).toBeHidden();
  expect(await savedLines(page, 'Bike service')).toEqual({ amount: 14_900, lines: [['Bicycle', 14_900]] });

  await page.keyboard.press('n');
  await expect(dialog).toBeVisible();
  await fillTransaction(page, { amount: '100', category: 'Food', description: 'Hardware store' });
  await dialog.getByRole('button', { name: 'Split into lines' }).click();
  await dialog.getByLabel('Line 1 amount').fill('60');
  await dialog.getByRole('button', { name: 'New category', exact: true }).nth(1).click();
  const lineName = dialog.getByRole('textbox', { name: 'New category', exact: true });
  await expect(lineName).toBeFocused();
  await lineName.fill('Tools');
  await page.keyboard.press('Enter');
  await expect(lineName).toHaveCount(0);
  await expect(dialog.getByLabel('Line 2 category')).toBeFocused();
  await expect(dialog.getByLabel('Line 2 category').locator('option:checked')).toHaveText('Tools');
  await expect(dialog.getByLabel('Line 1 category').locator('option:checked')).toHaveText('Food');
  await dialog.getByLabel('Line 2 amount').fill('40');
  await expect(dialog.getByText(/Left to assign: 0/)).toBeVisible();
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog).toBeHidden();
  expect(await savedLines(page, 'Hardware store')).toEqual({ amount: 10_000, lines: [['Food', 6_000], ['Tools', 4_000]] });
});
