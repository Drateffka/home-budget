import { test, expect } from './fixtures';
import type { Page } from '@playwright/test';
import { acceptConfirm, addTransaction, cancelConfirm, confirmation, createAccount, fillTransaction, goTo, kpi, openProfileAfterRestart, quickAdd, startApp, startWithAccount } from './helpers';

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
  await quickAdd(page).getByRole('button', { name: 'Delete' }).click();
  await acceptConfirm(page, { title: 'Delete the transaction?', message: 'Delete for sure? You can undo it for a few seconds.', button: 'Delete' });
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

function accountCard(page: Page, name: string) {
  return page.locator('.card.account').filter({ has: page.locator('strong', { hasText: new RegExp(`^${name}$`) }) });
}

const deleteSpareConfirm = { title: 'Delete the account?', message: 'Delete the account Spare? You can undo it for a few seconds.', button: 'Delete' };
const archivePkoConfirm = { title: 'Archive the account?', message: /^PKO has a balance of .*900\.00.*\. Archive anyway\? Archived accounts still count in history but are hidden from lists\.$/, button: 'Archive' };

test('ACC-22 a new unused account shows Delete instead of Archive and is deleted after the confirmation (BBB-028)', async ({ page }) => {
  await startWithAccount(page, { name: 'PKO', balance: '1000' });
  await createAccount(page, { name: 'Spare', balance: '10' });
  const card = accountCard(page, 'Spare');
  await expect(card.getByRole('button', { name: 'Delete' })).toBeVisible();
  await expect(card.getByRole('button', { name: 'Archive' })).toHaveCount(0);
  await card.getByRole('button', { name: 'Delete' }).click();
  await cancelConfirm(page, deleteSpareConfirm);
  await expect(card).toBeVisible();
  await card.getByRole('button', { name: 'Delete' }).click();
  await acceptConfirm(page, deleteSpareConfirm);
  await expect(page.getByRole('status').filter({ hasText: 'Account Spare deleted.' })).toBeVisible();
  await expect(card).toHaveCount(0);
  await expect(page.getByRole('button', { name: /^Show archived/ })).toHaveCount(0);
  await expect(kpi(page, 'Net worth')).toContainText('1,000');
  await page.getByRole('navigation').getByRole('button', { name: /Add/ }).click();
  await expect(quickAdd(page).getByLabel('From account').locator('option', { hasText: 'Spare' })).toHaveCount(0);
});

test('ACC-23 archiving an account with a non-zero balance asks first, naming the balance; Cancel keeps it, OK archives it (BBB-028)', async ({ page }) => {
  await startWithAccount(page, { name: 'PKO', balance: '1000' });
  await addTransaction(page, { amount: '100', category: 'Food', description: 'Groceries' });
  const card = accountCard(page, 'PKO');
  await expect(card.getByRole('button', { name: 'Archive' })).toBeVisible();
  await expect(card.getByRole('button', { name: 'Delete' })).toHaveCount(0);
  await card.getByRole('button', { name: 'Archive' }).click();
  await cancelConfirm(page, archivePkoConfirm);
  await expect(card).toBeVisible();
  await expect(card).not.toHaveClass(/archived/);
  await expect(page.getByRole('status').filter({ hasText: 'archived' })).toHaveCount(0);
  await expect(page.getByRole('button', { name: /^Show archived/ })).toHaveCount(0);
  await card.getByRole('button', { name: 'Archive' }).click();
  await acceptConfirm(page, archivePkoConfirm);
  await expect(page.getByRole('status').filter({ hasText: 'Account PKO archived.' })).toBeVisible();
  await expect(card).toHaveCount(0);
  await page.getByRole('button', { name: 'Show archived (1)' }).click();
  await expect(card).toHaveClass(/archived/);
  await card.getByRole('button', { name: 'Restore' }).click();
  await expect(page.getByRole('status').filter({ hasText: 'Account PKO restored.' })).toBeVisible();
  await expect(card).not.toHaveClass(/archived/);
  await expect(card.getByRole('button', { name: 'Archive' })).toBeVisible();
  await expect(confirmation(page)).toHaveCount(0);
});

test('ACC-24 an account with transactions and a zero balance archives without asking and can be restored (BBB-028)', async ({ page }) => {
  await startWithAccount(page, { name: 'PKO', balance: '1000' });
  await createAccount(page, { name: 'Wallet', balance: '50' });
  await expect(page.getByRole('form', { name: 'New account' })).toBeHidden();
  await page.getByRole('navigation').getByRole('button', { name: /Add/ }).click();
  const dialog = quickAdd(page);
  await fillTransaction(page, { amount: '50', category: 'Food', description: 'Lunch' });
  await dialog.getByLabel('From account').selectOption({ label: 'Wallet · PLN' });
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog).toBeHidden();
  const card = accountCard(page, 'Wallet');
  await expect(card).toContainText('0.00');
  await expect(card.getByRole('button', { name: 'Delete' })).toHaveCount(0);
  await card.getByRole('button', { name: 'Archive' }).click();
  await expect(page.getByRole('status').filter({ hasText: 'Account Wallet archived.' })).toBeVisible();
  await expect(confirmation(page)).toHaveCount(0);
  await expect(card).toHaveCount(0);
  await page.getByRole('button', { name: 'Show archived (1)' }).click();
  await card.getByRole('button', { name: 'Restore' }).click();
  await expect(page.getByRole('status').filter({ hasText: 'Account Wallet restored.' })).toBeVisible();
  await page.getByRole('navigation').getByRole('button', { name: /Add/ }).click();
  await expect(quickAdd(page).getByLabel('From account').locator('option', { hasText: 'Wallet' })).toHaveCount(1);
  await expect(confirmation(page)).toHaveCount(0);
});

function saveButton(page: Page) {
  return quickAdd(page).getByRole('button', { name: 'Save', exact: true });
}

async function pickDescriptionSuggestion(page: Page, typed: string, description: string) {
  const dialog = quickAdd(page);
  await dialog.getByLabel('Description').fill(typed);
  const suggestion = dialog.locator('.suggestions').getByRole('button', { name: description, exact: true });
  await expect(suggestion).toBeVisible();
  await suggestion.click();
  await expect(suggestion).toBeHidden();
  await expect(dialog.getByLabel('Description')).toHaveValue(description);
}

function focusedTag(page: Page) {
  return page.evaluate(() => document.activeElement?.tagName ?? null);
}

test('TX-30 Esc closes quick add after a description suggestion was picked; Ctrl+Enter still saves (TST-022)', async ({ page }) => {
  await startWithAccount(page);
  await addTransaction(page, { amount: '90', category: 'Bills', description: 'Water bill' });

  await page.getByRole('navigation').getByRole('button', { name: /Add/ }).click();
  const dialog = quickAdd(page);
  await expect(dialog).toBeVisible();
  await pickDescriptionSuggestion(page, 'Wat', 'Water bill');
  await expect(dialog.getByLabel('Description')).toBeFocused();
  await expect(dialog.getByLabel('Amount')).toHaveValue(/^90([.,]00)?$/);
  await page.keyboard.press('Control+Enter');
  await expect(dialog).toBeVisible();
  await expect(dialog.getByLabel('Amount')).toHaveValue('');
  await expect(dialog.getByLabel('Amount')).toBeFocused();

  await pickDescriptionSuggestion(page, 'Wat', 'Water bill');
  await expect(dialog.getByLabel('Description')).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();
  await expect(page.getByRole('dialog')).toHaveCount(0);

  await goTo(page, 'Month');
  await expect(page.getByRole('button', { name: /Water bill/ })).toHaveCount(2);
  await expect(kpi(page, 'Expenses')).toContainText('180');
});

test('TX-31 Esc closes quick add after a failed save; focus stays in the dialog and nothing is saved (TST-022)', async ({ page }) => {
  await startApp(page);
  await createAccount(page, { name: 'Revolut', currency: 'EUR' });
  await page.getByRole('navigation').getByRole('button', { name: /Add/ }).click();
  const dialog = quickAdd(page);
  await fillTransaction(page, { amount: '10', category: 'Food', description: 'No rate' });
  await saveButton(page).click();
  await expect(dialog.getByRole('alert')).toContainText('no exchange rate');
  await expect(saveButton(page)).toBeEnabled();
  await expect(saveButton(page)).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();

  await page.keyboard.press('n');
  await expect(dialog).toBeVisible();
  await fillTransaction(page, { amount: '20', category: 'Food', description: 'No rate again' });
  await dialog.getByLabel('Amount').focus();
  await page.keyboard.press('Enter');
  await expect(dialog.getByRole('alert')).toContainText('no exchange rate');
  await expect(dialog.getByLabel('Amount')).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();

  await goTo(page, 'Month');
  await expect(page.getByText('No transactions this month')).toBeVisible();
  await expect(page.getByRole('button', { name: /No rate/ })).toHaveCount(0);
});

test('TX-32 Esc closes the new and the edit dialog when focus has fallen back to the page body (TST-022)', async ({ page }) => {
  await startWithAccount(page);
  await page.keyboard.press('n');
  const dialog = quickAdd(page);
  await expect(dialog).toBeVisible();
  await page.keyboard.type('15');
  await dialog.getByLabel('Description').fill('Not saved');
  await page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur());
  expect(await focusedTag(page)).toBe('BODY');
  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();

  await addTransaction(page, { amount: '40', category: 'Food', description: 'Lunch' });
  await goTo(page, 'Month');
  await page.getByRole('button', { name: /Lunch/ }).click();
  const edit = page.getByRole('dialog', { name: 'Edit transaction' });
  await expect(edit).toBeVisible();
  await edit.getByLabel('Amount').fill('99');
  await page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur());
  expect(await focusedTag(page)).toBe('BODY');
  await page.keyboard.press('Escape');
  await expect(edit).toBeHidden();

  await expect(page.getByRole('button', { name: /Not saved/ })).toHaveCount(0);
  await expect(page.getByRole('button', { name: /Lunch/ })).toContainText('40.00');
  await expect(kpi(page, 'Net worth')).toContainText('960');
});

function rowMeta(page: Page, description: string) {
  return page.locator('button.row').filter({ has: page.locator('.what strong', { hasText: new RegExp(`^${description}$`) }) }).locator('.what small');
}

async function chosenCategory(dialog: ReturnType<typeof quickAdd>) {
  return dialog.evaluate((element) => {
    const chip = element.querySelector('.chips .chip[aria-pressed="true"]');
    if (chip) return (chip.textContent ?? '').trim();
    const select = element.querySelector<HTMLSelectElement>('.chips select');
    return select && select.value ? (select.selectedOptions[0]?.textContent ?? '').trim() : null;
  });
}

async function startSplit(page: Page, description: string) {
  await page.getByRole('navigation').getByRole('button', { name: /Add/ }).click();
  const dialog = quickAdd(page);
  await fillTransaction(page, { amount: '100', category: 'Food', description });
  await dialog.getByRole('button', { name: 'Split into lines' }).click();
  await dialog.getByLabel('Line 1 amount').fill('60');
  await dialog.getByLabel('Line 2 category').selectOption({ label: 'Bills' });
  await dialog.getByLabel('Line 2 amount').fill('40');
  return dialog;
}

test('SPL-11 removing line 2 of 2 leaves split mode with line 1, keeps the total, focuses the amount and Enter saves (TST-027)', async ({ page }) => {
  await startWithAccount(page);
  const dialog = await startSplit(page, 'Shop');
  await expect(dialog.getByRole('button', { name: 'Remove line 1' })).toBeEnabled();
  await expect(dialog.getByRole('button', { name: 'Remove line 2' })).toBeEnabled();
  await dialog.getByRole('button', { name: 'Remove line 2' }).click();
  await expect(dialog.getByLabel('Line 1 category')).toHaveCount(0);
  await expect(dialog.getByRole('button', { name: /^Remove line/ })).toHaveCount(0);
  await expect.poll(() => chosenCategory(dialog)).toBe('Food');
  await expect(dialog.getByLabel('Amount')).toHaveValue(/^100([.,]00)?$/);
  await expect(dialog.getByLabel('Amount')).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(dialog).toBeHidden();
  await goTo(page, 'Month');
  await expect(rowMeta(page, 'Shop')).toHaveText('Food');
  await expect(kpi(page, 'Expenses')).toContainText('100');
});

test('SPL-12 removing line 1 of 2 keeps line 2 as the single category and the total even when the lines did not add up (TST-027)', async ({ page }) => {
  await startWithAccount(page);
  const dialog = await startSplit(page, 'Shop');
  await dialog.getByLabel('Line 2 amount').fill('30');
  await dialog.getByRole('button', { name: 'Remove line 1' }).click();
  await expect(dialog.getByLabel('Line 1 category')).toHaveCount(0);
  await expect.poll(() => chosenCategory(dialog)).toBe('Bills');
  await expect(dialog.getByLabel('Amount')).toHaveValue(/^100([.,]00)?$/);
  await expect(dialog.getByLabel('Amount')).toBeFocused();
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog).toBeHidden();
  await goTo(page, 'Month');
  await expect(rowMeta(page, 'Shop')).toHaveText('Bills');
  await expect(kpi(page, 'Expenses')).toContainText('100');
});

test('SPL-13 with three or more lines a removed line goes away and focus moves to the category of the line now in its place, or of the last line (TST-027)', async ({ page }) => {
  await startWithAccount(page);
  const dialog = await startSplit(page, 'Shop');
  await dialog.getByLabel('Line 1 amount').fill('50');
  await dialog.getByLabel('Line 2 amount').fill('30');
  await dialog.getByRole('button', { name: /Add line/ }).click();
  await expect(dialog.getByLabel('Line 3 amount')).toHaveValue('20.00');
  await dialog.getByLabel('Line 3 category').selectOption({ label: 'Transport' });
  await dialog.getByRole('button', { name: /Add line/ }).click();
  await dialog.getByLabel('Line 4 category').selectOption({ label: 'Health' });

  await dialog.getByRole('button', { name: 'Remove line 2' }).click();
  await expect(dialog.getByLabel('Line 4 category')).toHaveCount(0);
  await expect(dialog.getByLabel('Line 2 category')).toBeFocused();
  await expect(dialog.getByLabel('Line 2 category').locator('option:checked')).toHaveText('Transport');
  await expect(dialog.getByLabel('Line 2 amount')).toHaveValue('20.00');
  await expect(dialog.getByLabel('Line 3 category').locator('option:checked')).toHaveText('Health');

  await dialog.getByRole('button', { name: 'Remove line 3' }).click();
  await expect(dialog.getByLabel('Line 3 category')).toHaveCount(0);
  await expect(dialog.getByLabel('Line 2 category')).toBeFocused();
  await expect(dialog.getByLabel('Line 1 category').locator('option:checked')).toHaveText('Food');
  await expect(dialog.getByRole('button', { name: 'Remove line 1' })).toBeEnabled();

  await dialog.getByRole('button', { name: 'Remove line 1' }).click();
  await expect(dialog.getByLabel('Line 1 category')).toHaveCount(0);
  await expect.poll(() => chosenCategory(dialog)).toBe('Transport');
  await expect(dialog.getByLabel('Amount')).toHaveValue(/^100([.,]00)?$/);
  await expect(dialog.getByLabel('Amount')).toBeFocused();
});

test('SPL-14 editing a saved two-line split: removing a line saves one category with the total (TST-027)', async ({ page }) => {
  await startWithAccount(page);
  const dialog = await startSplit(page, 'Shop');
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog).toBeHidden();
  await goTo(page, 'Month');
  await expect(rowMeta(page, 'Shop')).toHaveText('2 lines');

  await page.getByRole('button', { name: /Shop/ }).click();
  await expect(dialog.getByLabel('Line 2 amount')).toHaveValue('40.00');
  await dialog.getByRole('button', { name: 'Remove line 2' }).click();
  await expect(dialog.getByLabel('Line 1 category')).toHaveCount(0);
  await expect.poll(() => chosenCategory(dialog)).toBe('Food');
  await expect(dialog.getByLabel('Amount')).toHaveValue(/^100([.,]00)?$/);
  await expect(dialog.getByLabel('Amount')).toBeFocused();
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog).toBeHidden();
  await expect(rowMeta(page, 'Shop')).toHaveText('Food');
  await expect(kpi(page, 'Expenses')).toContainText('100');

  await page.getByRole('button', { name: /Shop/ }).click();
  await expect(dialog.getByLabel('Line 1 category')).toHaveCount(0);
  await expect.poll(() => chosenCategory(dialog)).toBe('Food');
  await expect(dialog.getByLabel('Amount')).toHaveValue(/^100([.,]00)?$/);
});

test('SPL-15 "Single category" leaves split mode with line 1 and focuses the amount; Ctrl+Enter then saves and adds another (TST-027)', async ({ page }) => {
  await startWithAccount(page);
  const dialog = await startSplit(page, 'Shop');
  await dialog.getByLabel('Line 1 category').selectOption({ label: 'Transport' });
  await dialog.getByRole('button', { name: 'Single category' }).click();
  await expect(dialog.getByLabel('Line 1 category')).toHaveCount(0);
  await expect.poll(() => chosenCategory(dialog)).toBe('Transport');
  await expect(dialog.getByLabel('Amount')).toHaveValue(/^100([.,]00)?$/);
  await expect(dialog.getByLabel('Amount')).toBeFocused();
  await page.keyboard.press('Control+Enter');
  await expect(dialog.getByLabel('Line 1 category')).toHaveCount(0);
  await expect(dialog.getByLabel('Amount')).toHaveValue('');
  await expect(dialog).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();
  await goTo(page, 'Month');
  await expect(rowMeta(page, 'Shop')).toHaveText('Transport');
});

test('SPL-16 Polish: remove buttons, line category focus and leaving split mode (TST-027)', async ({ page }) => {
  await startApp(page, 'Polski');
  await page.getByRole('button', { name: 'Nowe konto' }).click();
  const form = page.getByRole('form', { name: 'Nowe konto' });
  await form.getByLabel('Nazwa', { exact: true }).fill('PKO');
  await form.getByLabel('Saldo otwarcia').fill('1000');
  await form.getByRole('button', { name: 'Zapisz' }).click();
  await expect(form).toBeHidden();

  await page.getByRole('navigation').getByRole('button', { name: /Dodaj/ }).click();
  const dialog = page.getByRole('dialog', { name: 'Nowa transakcja' });
  await expect(dialog).toBeVisible();
  await dialog.getByLabel('Kwota').fill('100');
  await dialog.getByRole('button', { name: 'Rachunki', exact: true }).click();
  await dialog.getByLabel('Opis').fill('Zakupy');
  await dialog.getByRole('button', { name: 'Podziel na pozycje' }).click();
  await expect(dialog.getByRole('button', { name: 'Jedna kategoria' })).toBeVisible();
  await expect(dialog.getByRole('button', { name: 'Usuń pozycję 1' })).toBeEnabled();
  await expect(dialog.getByRole('button', { name: 'Usuń pozycję 2' })).toBeEnabled();
  await dialog.getByLabel('Kwota pozycji 1').fill('60');
  await dialog.getByLabel('Kategoria pozycji 2').selectOption({ label: 'Jedzenie' });
  await dialog.getByLabel('Kwota pozycji 2').fill('30');
  await dialog.getByRole('button', { name: /Dodaj pozycję/ }).click();
  await dialog.getByRole('button', { name: 'Usuń pozycję 3' }).click();
  await expect(dialog.getByLabel('Kategoria pozycji 2')).toBeFocused();
  await dialog.getByRole('button', { name: 'Usuń pozycję 1' }).click();
  await expect(dialog.getByLabel('Kategoria pozycji 1')).toHaveCount(0);
  await expect.poll(() => chosenCategory(dialog)).toBe('Jedzenie');
  await expect(dialog.getByLabel('Kwota')).toHaveValue(/^100([.,]00)?$/);
  await expect(dialog.getByLabel('Kwota')).toBeFocused();
  await dialog.getByRole('button', { name: 'Zapisz', exact: true }).click();
  await expect(dialog).toBeHidden();
  await goTo(page, 'Miesiąc');
  await expect(rowMeta(page, 'Zakupy')).toHaveText('Jedzenie');
});
