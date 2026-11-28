import { test, expect } from './fixtures';
import type { Page } from '@playwright/test';
import { addTransaction, createAccount, goTo, kpi, openProfile, pickerHeading, quickAdd, startWithAccount } from './helpers';

function answerDialogs(page: Page) {
  const state = { accept: true, messages: [] as string[] };
  page.on('dialog', (dialog) => {
    state.messages.push(dialog.message());
    void (state.accept ? dialog.accept() : dialog.dismiss());
  });
  return state;
}

function statusToast(page: Page, text: string) {
  return page.getByRole('status').filter({ hasText: text });
}

function accountCard(page: Page, name: string) {
  return page.locator('.card.account').filter({ has: page.locator('strong', { hasText: new RegExp(`^${name}$`) }) });
}

function categoryRow(page: Page, name: string) {
  return page.locator('.cat').filter({ has: page.locator('.name', { hasText: new RegExp(`^${name}$`) }) });
}

async function deleteTransaction(page: Page, description: string) {
  await goTo(page, 'Month');
  await page.getByRole('button', { name: new RegExp(description) }).click();
  await quickAdd(page).getByRole('button', { name: 'Delete' }).click();
  await expect(quickAdd(page)).toBeHidden();
}

async function startWithExpense(page: Page) {
  await startWithAccount(page, { name: 'PKO', balance: '1000' });
  await addTransaction(page, { amount: '100', category: 'Food', description: 'To delete' });
  await goTo(page, 'Month');
  await expect(page.getByRole('button', { name: /To delete/ })).toBeVisible();
  await expect(kpi(page, 'Net worth')).toContainText('900');
  await expect(kpi(page, 'Expenses')).toContainText('100');
}

test('TX-25 deleting a transaction offers Undo, which restores the row and the KPI values (BBB-026)', async ({ page }) => {
  await startWithExpense(page);
  const dialogs = answerDialogs(page);
  await deleteTransaction(page, 'To delete');
  expect(dialogs.messages).toEqual(['Delete for sure? You can undo it for a few seconds.']);

  const toast = statusToast(page, 'Transaction deleted.');
  await expect(toast).toBeVisible();
  await expect(page.getByText(/No transactions this month/)).toBeVisible();
  await expect(kpi(page, 'Net worth')).toContainText('1,000');
  await expect(kpi(page, 'Expenses')).not.toContainText('100');

  await toast.getByRole('button', { name: 'Undo', exact: true }).click();
  await expect(toast).toHaveCount(0);
  await expect(statusToast(page, 'Restored.')).toBeVisible();
  await expect(page.getByRole('button', { name: /To delete/ })).toContainText('100.00');
  await expect(kpi(page, 'Net worth')).toContainText('900');
  await expect(kpi(page, 'Expenses')).toContainText('100');
  await expect(page.getByRole('alert')).toHaveCount(0);
});

test('TX-25b cancelling the delete confirmation keeps the transaction and shows no undo toast (BBB-026)', async ({ page }) => {
  await startWithExpense(page);
  const dialogs = answerDialogs(page);
  dialogs.accept = false;
  await page.getByRole('button', { name: /To delete/ }).click();
  await quickAdd(page).getByRole('button', { name: 'Delete' }).click();
  await expect.poll(() => dialogs.messages.length).toBe(1);
  await quickAdd(page).getByRole('button', { name: 'Close', exact: true }).click();
  await expect(quickAdd(page)).toBeHidden();
  await expect(page.getByRole('button', { name: /To delete/ })).toBeVisible();
  await expect(statusToast(page, 'Transaction deleted.')).toHaveCount(0);
});

test('TX-26 the undo toast disappears after about 8 seconds and the transaction stays deleted (BBB-026)', async ({ page }) => {
  await startWithExpense(page);
  answerDialogs(page);
  await deleteTransaction(page, 'To delete');
  const toast = statusToast(page, 'Transaction deleted.');
  await expect(toast).toBeVisible();
  const shownAt = Date.now();
  await page.waitForTimeout(6000);
  await expect(toast).toBeVisible();
  await expect(toast.getByRole('button', { name: 'Undo', exact: true })).toBeVisible();
  await expect(toast).toHaveCount(0, { timeout: 11_000 - (Date.now() - shownAt) });
  await goTo(page, 'Dashboard');
  await goTo(page, 'Month');
  await expect(page.getByText(/No transactions this month/)).toBeVisible();
  await expect(kpi(page, 'Net worth')).toContainText('1,000');
});

test('TX-27 a deletion cannot be undone after switching the profile (BBB-026)', async ({ page }) => {
  await startWithExpense(page);
  answerDialogs(page);
  await deleteTransaction(page, 'To delete');
  await expect(statusToast(page, 'Transaction deleted.')).toBeVisible();
  await page.getByRole('navigation').getByRole('button', { name: 'Switch profile' }).click();
  await expect(pickerHeading(page)).toBeVisible();
  await openProfile(page, 'My budget');
  const undo = statusToast(page, 'Transaction deleted.').getByRole('button', { name: 'Undo', exact: true });
  if (await undo.count()) {
    await undo.click();
    await expect(page.getByRole('alert').filter({ hasText: 'This can no longer be undone.' })).toBeVisible();
  }
  await goTo(page, 'Month');
  await expect(page.getByText(/No transactions this month/)).toBeVisible();
  await expect(kpi(page, 'Net worth')).toContainText('1,000');
});

test('ACC-20 deleting an unused account offers Undo, which brings the account back (BBB-026)', async ({ page }) => {
  await startWithAccount(page, { name: 'PKO', balance: '1000' });
  await createAccount(page, { name: 'Spare', balance: '50' });
  await expect(accountCard(page, 'Spare')).toBeVisible();
  await expect(kpi(page, 'Net worth')).toContainText('1,050');
  const dialogs = answerDialogs(page);
  await accountCard(page, 'Spare').getByRole('button', { name: 'Delete' }).click();
  expect(dialogs.messages).toEqual(['Delete the account Spare? You can undo it for a few seconds.']);
  const toast = statusToast(page, 'Account Spare deleted.');
  await expect(toast).toBeVisible();
  await expect(accountCard(page, 'Spare')).toHaveCount(0);
  await expect(kpi(page, 'Net worth')).toContainText('1,000');
  await toast.getByRole('button', { name: 'Undo', exact: true }).click();
  await expect(statusToast(page, 'Restored.')).toBeVisible();
  await expect(accountCard(page, 'Spare')).toContainText('50.00');
  await expect(kpi(page, 'Net worth')).toContainText('1,050');
});

test('ACC-21 Undo after an account with the same name was created again says it can no longer be undone (BBB-026)', async ({ page }) => {
  await startWithAccount(page, { name: 'PKO', balance: '1000' });
  await createAccount(page, { name: 'Spare' });
  await expect(accountCard(page, 'Spare')).toBeVisible();
  answerDialogs(page);
  await accountCard(page, 'Spare').getByRole('button', { name: 'Delete' }).click();
  const toast = statusToast(page, 'Account Spare deleted.');
  await expect(toast).toBeVisible();
  await createAccount(page, { name: 'Spare' });
  await expect(page.getByRole('form', { name: 'New account' })).toBeHidden();
  await expect(accountCard(page, 'Spare')).toHaveCount(1);
  await toast.getByRole('button', { name: 'Undo', exact: true }).click();
  const error = page.getByRole('alert').filter({ hasText: 'This can no longer be undone.' });
  await expect(error).toBeVisible();
  await expect(statusToast(page, 'Restored.')).toHaveCount(0);
  await expect(accountCard(page, 'Spare')).toHaveCount(1);
  await page.waitForTimeout(5000);
  await expect(error).toBeVisible();
});

test('CAT-11 deleting a category in Settings offers Undo, which brings the category back (BBB-026)', async ({ page }) => {
  await startWithAccount(page);
  await goTo(page, 'Settings');
  answerDialogs(page);
  await expect(categoryRow(page, 'Gifts')).toBeVisible();
  await page.getByRole('button', { name: 'Delete: Gifts', exact: true }).click();
  const toast = statusToast(page, 'Category Gifts deleted.');
  await expect(toast).toBeVisible();
  await expect(categoryRow(page, 'Gifts')).toHaveCount(0);
  await toast.getByRole('button', { name: 'Undo', exact: true }).click();
  await expect(statusToast(page, 'Restored.')).toBeVisible();
  await expect(categoryRow(page, 'Gifts')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Delete: Gifts', exact: true })).toBeVisible();
  await page.getByRole('navigation').getByRole('button', { name: /Add/ }).click();
  const gifts = quickAdd(page).getByRole('button', { name: 'Gifts', exact: true }).or(quickAdd(page).getByLabel('Other categories').locator('option', { hasText: /^Gifts$/ }));
  await expect(gifts.first()).toBeAttached();
});
