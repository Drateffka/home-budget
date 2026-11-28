import { test, expect } from './fixtures';
import { addTransaction, createAccount, fillTransaction, goTo, kpi, openProfileAfterRestart, quickAdd, startApp, startWithAccount } from './helpers';

test('ACC-01 account with opening balance counts into net worth', async ({ page }) => {
  await startWithAccount(page, { name: 'PKO', balance: '1000' });
  await expect(page.locator('.card.account', { hasText: 'PKO' })).toContainText('1,000.00');
  await expect(kpi(page, 'Net worth')).toContainText('1,000');
});

test('ACC-03 duplicate account name gives a translated error (TST-007)', async ({ page }) => {
  await startWithAccount(page, { name: 'PKO' });
  const form = page.getByRole('form', { name: 'New account' });
  for (const name of ['PKO', ' pko ']) {
    await createAccount(page, { name });
    await expect(form.getByRole('alert')).toHaveText('An account with this name already exists.');
    await form.getByRole('button', { name: 'Cancel' }).click();
    await expect(form).toBeHidden();
  }
  await expect(page.locator('.card.account')).toHaveCount(1);
});

test('ACC-03b renaming an account to its own name still saves (TST-007)', async ({ page }) => {
  await startWithAccount(page, { name: 'PKO' });
  const form = page.getByRole('form', { name: 'Edit account' });
  for (const name of ['PKO', 'Pko']) {
    await page.locator('.card.account').getByRole('button', { name: 'Edit' }).click();
    await form.getByLabel('Name').fill(name);
    await form.getByRole('button', { name: 'Save' }).click();
    await expect(form).toBeHidden();
    await expect(page.locator('.card.account strong')).toHaveText(name);
  }
});

test('TX-01 expense updates balance and KPI', async ({ page }) => {
  await startWithAccount(page);
  await addTransaction(page, { amount: '12.50', category: 'Food', description: 'Bread' });
  await expect(kpi(page, 'Expenses')).toContainText('13');
  await expect(page.locator('.card.account', { hasText: 'PKO' })).toContainText('987.50');
  await goTo(page, 'Month');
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

test('TX-06 amount mask accepts only digits and one separator with 2 decimals', async ({ page }) => {
  await startWithAccount(page);
  await page.getByRole('navigation').getByRole('button', { name: /Add/ }).click();
  const amount = quickAdd(page).getByLabel('Amount');
  await amount.pressSequentially('1a2,3.456');
  await expect(amount).toHaveValue('12,34');
});

test('TX-07 expense without category is rejected', async ({ page }) => {
  await startWithAccount(page);
  await page.getByRole('navigation').getByRole('button', { name: /Add/ }).click();
  await fillTransaction(page, { amount: '10' });
  await quickAdd(page).getByRole('button', { name: 'Save', exact: true }).click();
  await expect(quickAdd(page).getByRole('alert')).toHaveText('Choose a category.');
});

test('TX-08 keyboard only: Ctrl+Enter keeps the dialog, Enter saves and closes', async ({ page }) => {
  await startWithAccount(page);
  await page.keyboard.press('n');
  const dialog = quickAdd(page);
  await expect(dialog).toBeVisible();
  await page.keyboard.type('20');
  await dialog.getByRole('button', { name: 'Food', exact: true }).click();
  await dialog.getByLabel('Description').fill('First');
  await page.keyboard.press('Control+Enter');
  await expect(dialog.getByLabel('Amount')).toHaveValue('');
  await expect(dialog.getByLabel('Amount')).toBeFocused();
  await page.keyboard.type('30');
  await dialog.getByRole('button', { name: 'Food', exact: true }).click();
  await dialog.getByLabel('Description').fill('Second');
  await page.keyboard.press('Enter');
  await expect(dialog).toBeHidden();
  await goTo(page, 'Month');
  await expect(page.getByRole('button', { name: /First/ })).toBeVisible();
  await expect(page.getByRole('button', { name: /Second/ })).toBeVisible();
});

test('TX-16 delete a transaction restores the balance', async ({ page }) => {
  await startWithAccount(page);
  await addTransaction(page, { amount: '100', category: 'Food', description: 'To delete' });
  await goTo(page, 'Month');
  await page.getByRole('button', { name: /To delete/ }).click();
  page.once('dialog', (d) => d.accept());
  await quickAdd(page).getByRole('button', { name: 'Delete' }).click();
  await expect(page.getByText('No transactions this month')).toBeVisible();
  await expect(kpi(page, 'Net worth')).toContainText('1,000');
});

test('TX-22 double click on Save creates one transaction', async ({ page }) => {
  await startWithAccount(page);
  await page.getByRole('navigation').getByRole('button', { name: /Add/ }).click();
  await fillTransaction(page, { amount: '5', category: 'Food', description: 'Once' });
  await quickAdd(page).getByRole('button', { name: 'Save', exact: true }).dblclick();
  await goTo(page, 'Month');
  await expect(page.getByRole('button', { name: /Once/ })).toHaveCount(1);
});

test('SPL-01 split 60 + 40 is saved as two lines', async ({ page }) => {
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
  await goTo(page, 'Month');
  await expect(page.getByRole('button', { name: /Shop/ })).toContainText('2 lines');
});

test('SPL-02 lines that do not sum up block the save', async ({ page }) => {
  await startWithAccount(page);
  await page.getByRole('navigation').getByRole('button', { name: /Add/ }).click();
  const dialog = quickAdd(page);
  await fillTransaction(page, { amount: '100', category: 'Food' });
  await dialog.getByRole('button', { name: 'Split into lines' }).click();
  await dialog.getByLabel('Line 1 amount').fill('60');
  await dialog.getByLabel('Line 2 category').selectOption({ label: 'Bills' });
  await dialog.getByLabel('Line 2 amount').fill('30');
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog.getByRole('alert')).toHaveText('The lines do not add up to the amount.');
});

test('ACC-04 EUR account without a rate blocks transactions', async ({ page }) => {
  await startApp(page);
  await createAccount(page, { name: 'Revolut', currency: 'EUR' });
  await page.getByRole('navigation').getByRole('button', { name: /Add/ }).click();
  await fillTransaction(page, { amount: '10', category: 'Food' });
  await quickAdd(page).getByRole('button', { name: 'Save', exact: true }).click();
  await expect(quickAdd(page).getByRole('alert')).toContainText('no exchange rate');
});

test('SPL-07 editing a split transaction keeps its lines', async ({ page }) => {
  await startWithAccount(page);
  await page.getByRole('navigation').getByRole('button', { name: /Add/ }).click();
  const dialog = quickAdd(page);
  await fillTransaction(page, { amount: '100', category: 'Food', description: 'Shop' });
  await dialog.getByRole('button', { name: 'Split into lines' }).click();
  await dialog.getByLabel('Line 1 amount').fill('60');
  await dialog.getByLabel('Line 2 category').selectOption({ label: 'Bills' });
  await dialog.getByLabel('Line 2 amount').fill('40');
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await goTo(page, 'Month');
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

test('ACC-15 fetch NBP rates (needs internet)', async ({ page }) => {
  await startApp(page);
  await createAccount(page, { name: 'Revolut', currency: 'EUR' });
  await page.getByRole('button', { name: 'Fetch from NBP' }).click();
  await expect(page.getByText(/NBP rates from \d{4}-\d{2}-\d{2} fetched/)).toBeVisible();
  await expect(page.locator('.rates')).toContainText(/\d{4}-\d{2}-\d{2}: 4\.\d+/);
});

test('ACC-17 automatic NBP fetch on start (needs internet)', async ({ app }) => {
  await startApp(app.page);
  await createAccount(app.page, { name: 'Revolut', currency: 'EUR' });
  await goTo(app.page, 'Settings');
  await app.page.getByLabel(/Fetch NBP rates automatically/).check();
  await app.restart();
  await openProfileAfterRestart(app);
  await goTo(app.page, 'Accounts & rates');
  await expect(app.page.locator('.rates')).toContainText(/\d{4}-\d{2}-\d{2}: 4\.\d+/);
});
