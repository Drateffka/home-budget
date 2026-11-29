import { readdirSync, rmSync } from 'node:fs';
import { test, expect } from './fixtures';
import type { App } from './fixtures';
import type { Locator, Page } from '@playwright/test';
import { acceptConfirm, addTransaction, cancelConfirm, confirmation, createAccount, goTo, openFinanceSettings, kpi, profileFolder, quickAdd, startWithAccount } from './helpers';

const deleteTransactionConfirm = { title: 'Delete the transaction?', message: 'Delete for sure? You can undo it for a few seconds.', button: 'Delete' };
const deleteSpareConfirm = { title: 'Delete the account?', message: 'Delete the account Spare? You can undo it for a few seconds.', button: 'Delete' };

function statusToast(page: Page, text: string) {
  return page.getByRole('status').filter({ hasText: text });
}

function accountCard(page: Page, name: string) {
  return page.locator('.card.account').filter({ has: page.locator('strong', { hasText: new RegExp(`^${name}$`) }) });
}

function categoryRow(page: Page, name: string) {
  return page.locator('.cat').filter({ has: page.locator('.name', { hasText: new RegExp(`^${name}$`) }) });
}

function confirmButton(page: Page, name: string) {
  return confirmation(page).getByRole('button', { name, exact: true });
}

function cancelButton(page: Page) {
  return confirmation(page).getByRole('button', { name: 'Cancel', exact: true });
}

async function deleteTransaction(page: Page, description: string) {
  await goTo(page, 'Month');
  await page.getByRole('button', { name: new RegExp(description) }).click();
  await quickAdd(page).getByRole('button', { name: 'Delete' }).click();
  await acceptConfirm(page, deleteTransactionConfirm);
  await expect(quickAdd(page)).toBeHidden();
}

async function openDeleteFromQuickAdd(page: Page, description: string) {
  await goTo(page, 'Month');
  await page.getByRole('button', { name: new RegExp(description) }).click();
  await expect(quickAdd(page)).toBeVisible();
  const opener = quickAdd(page).getByRole('button', { name: 'Delete', exact: true });
  await opener.click();
  await expect(confirmation(page)).toBeVisible();
  return opener;
}

async function startWithExpense(page: Page) {
  await startWithAccount(page, { name: 'PKO', balance: '1000' });
  await addTransaction(page, { amount: '100', category: 'Food', description: 'To delete' });
  await goTo(page, 'Month');
  await expect(page.getByRole('button', { name: /To delete/ })).toBeVisible();
  await expect(kpi(page, 'Net worth')).toContainText('900');
  await expect(kpi(page, 'Expenses')).toContainText('100');
}

async function expectDisappearsByItself(toast: Locator) {
  await expect(toast).toBeVisible();
  const shownAt = Date.now();
  await toast.page().waitForTimeout(1500);
  await expect(toast).toBeVisible();
  await expect(toast).toHaveCount(0, { timeout: 6000 - (Date.now() - shownAt) });
}

async function expectUncoveredAndInViewport(page: Page, locator: Locator) {
  await expect(locator).toBeVisible();
  const viewport = await page.evaluate(() => ({ width: window.innerWidth, height: window.innerHeight }));
  const box = (await locator.boundingBox())!;
  expect(box.x).toBeGreaterThanOrEqual(0);
  expect(box.y).toBeGreaterThanOrEqual(0);
  expect(box.x + box.width).toBeLessThanOrEqual(viewport.width);
  expect(box.y + box.height).toBeLessThanOrEqual(viewport.height);
  const onTop = await locator.evaluate((element) => {
    const rect = element.getBoundingClientRect();
    const hit = document.elementFromPoint(rect.left + rect.width / 2, rect.top + rect.height / 2);
    return hit !== null && (hit === element || element.contains(hit));
  });
  expect(onTop).toBe(true);
}

function overlaps(a: { x: number; y: number; width: number; height: number }, b: { x: number; y: number; width: number; height: number }) {
  return a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height;
}

async function backupThenRemoveItsFile(app: App) {
  const page = app.page;
  await goTo(page, 'Settings');
  await page.getByRole('button', { name: 'Back up now' }).click();
  await expect(page.locator('.backup')).toHaveCount(1);
  const folder = profileFolder(app, 'backups');
  for (const name of readdirSync(folder)) rmSync(`${folder}/${name}`);
}

test('TX-25 deleting a transaction offers Undo, which restores the row and the KPI values (BBB-026)', async ({ page }) => {
  await startWithExpense(page);
  await deleteTransaction(page, 'To delete');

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

test('ACC-20 deleting an unused account or category offers Undo, which brings it back (BBB-026)', async ({ page }) => {
  await startWithAccount(page, { name: 'PKO', balance: '1000' });
  await createAccount(page, { name: 'Spare', balance: '50' });
  await expect(accountCard(page, 'Spare')).toBeVisible();
  await expect(kpi(page, 'Net worth')).toContainText('1,050');
  await accountCard(page, 'Spare').getByRole('button', { name: 'Delete' }).click();
  await acceptConfirm(page, deleteSpareConfirm);
  const accountToast = statusToast(page, 'Account Spare deleted.');
  await expect(accountToast).toBeVisible();
  await expect(accountCard(page, 'Spare')).toHaveCount(0);
  await expect(kpi(page, 'Net worth')).toContainText('1,000');
  await accountToast.getByRole('button', { name: 'Undo', exact: true }).click();
  await expect(statusToast(page, 'Restored.')).toBeVisible();
  await expect(accountCard(page, 'Spare')).toContainText('50.00');
  await expect(kpi(page, 'Net worth')).toContainText('1,050');

  await openFinanceSettings(page);
  await expect(categoryRow(page, 'Gifts')).toBeVisible();
  await page.getByRole('button', { name: 'Delete: Gifts', exact: true }).click();
  await expect(confirmation(page)).toHaveCount(0);
  const categoryToast = statusToast(page, 'Category Gifts deleted.');
  await expect(categoryToast).toBeVisible();
  await expect(categoryRow(page, 'Gifts')).toHaveCount(0);
  await categoryToast.getByRole('button', { name: 'Undo', exact: true }).click();
  await expect(categoryRow(page, 'Gifts')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Delete: Gifts', exact: true })).toBeVisible();
  await page.getByRole('navigation').getByRole('button', { name: /Add/ }).click();
  const gifts = quickAdd(page).getByRole('button', { name: 'Gifts', exact: true }).or(quickAdd(page).getByLabel('Other categories').locator('option', { hasText: /^Gifts$/ }));
  await expect(gifts.first()).toBeAttached();
});

test('TX-28 Undo of a transaction whose category was deleted after it is blocked, kept, and works after the category is restored', async ({ page }) => {
  await startWithAccount(page, { name: 'PKO', balance: '1000' });
  await openFinanceSettings(page);
  await page.getByLabel('Category name').fill('Cinema');
  await page.getByRole('button', { name: 'New category' }).click();
  await expect(categoryRow(page, 'Cinema')).toBeVisible();
  await addTransaction(page, { amount: '30', category: 'Cinema', description: 'Movie night' });

  await deleteTransaction(page, 'Movie night');
  const txToast = statusToast(page, 'Transaction deleted.');
  await expect(txToast).toBeVisible();
  await openFinanceSettings(page);
  await page.getByRole('button', { name: 'Delete: Cinema', exact: true }).click();
  const catToast = statusToast(page, 'Category Cinema deleted.');
  await expect(catToast).toBeVisible();
  await expect(categoryRow(page, 'Cinema')).toHaveCount(0);

  await txToast.getByRole('button', { name: 'Undo', exact: true }).click();
  const blocked = page.getByRole('alert').filter({ hasText: 'Restore the deleted category or account first, then try again.' });
  await expect(blocked).toBeVisible();
  await expect(blocked.getByRole('button', { name: 'Undo', exact: true })).toBeVisible();
  await expect(statusToast(page, 'Restored.')).toHaveCount(0);

  await catToast.getByRole('button', { name: 'Undo', exact: true }).click();
  await expect(statusToast(page, 'Restored.')).toBeVisible();
  await expect(categoryRow(page, 'Cinema')).toBeVisible();

  await blocked.getByRole('button', { name: 'Undo', exact: true }).click();
  await expect(blocked).toHaveCount(0);
  await expect(statusToast(page, 'Restored.').first()).toBeVisible();
  await expect(page.getByRole('alert')).toHaveCount(0);
  await goTo(page, 'Month');
  await expect(page.getByRole('button', { name: /Movie night/ })).toContainText('Cinema');
  await expect(page.getByRole('button', { name: /Movie night/ })).toContainText('30.00');
  await expect(kpi(page, 'Net worth')).toContainText('970');
});

test('CONF-01 the confirmation is an in-app modal alertdialog: named, focus kept on its two buttons, N ignored, Esc, Cancel and the scrim cancel', async ({ page }) => {
  await startWithAccount(page);
  await addTransaction(page, { amount: '100', category: 'Food', description: 'To delete' });
  const opener = await openDeleteFromQuickAdd(page, 'To delete');
  const dialog = confirmation(page);
  await expect(dialog).toHaveCount(1);
  await expect(dialog).toHaveAttribute('aria-modal', 'true');
  await expect(dialog).toHaveAccessibleName(deleteTransactionConfirm.title);
  await expect(dialog).toHaveAccessibleDescription(deleteTransactionConfirm.message);
  await expect(dialog.getByRole('button')).toHaveText(['Cancel', 'Delete']);
  await expect(confirmButton(page, 'Delete')).toHaveClass(/\bdanger\b/);

  await expect(confirmButton(page, 'Delete')).toBeFocused();
  await page.keyboard.press('Tab');
  await expect(cancelButton(page)).toBeFocused();
  await page.keyboard.press('Tab');
  await expect(confirmButton(page, 'Delete')).toBeFocused();
  await page.keyboard.press('Shift+Tab');
  await expect(cancelButton(page)).toBeFocused();
  await page.keyboard.press('Shift+Tab');
  await expect(confirmButton(page, 'Delete')).toBeFocused();
  await page.keyboard.press('Shift+Tab');
  await page.keyboard.press('Enter');
  await expect(dialog).toHaveCount(0);
  await expect(quickAdd(page)).toBeVisible();
  await expect(opener).toBeFocused();

  await opener.click();
  await expect(dialog).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(dialog).toHaveCount(0);
  await expect(quickAdd(page)).toBeVisible();
  await expect(opener).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(quickAdd(page)).toBeHidden();

  await goTo(page, 'Accounts & rates');
  await createAccount(page, { name: 'Spare', balance: '10' });
  const spareDelete = accountCard(page, 'Spare').getByRole('button', { name: 'Delete' });
  await spareDelete.click();
  await expect(dialog).toHaveAccessibleName(deleteSpareConfirm.title);
  await page.keyboard.press('n');
  await page.keyboard.press('N');
  await expect(quickAdd(page)).toHaveCount(0);
  await dialog.getByRole('heading').click();
  await expect(dialog).toBeVisible();
  await page.mouse.click(4, 4);
  await expect(dialog).toHaveCount(0);
  await expect(accountCard(page, 'Spare')).toBeVisible();

  await goTo(page, 'Month');
  await expect(page.getByRole('button', { name: /To delete/ })).toHaveCount(1);
  await expect(page.getByRole('status').filter({ hasText: /deleted/ })).toHaveCount(0);
});

test('CONF-03 over Quick add Esc and Ctrl+Enter in the confirmation do not save Quick add; Enter confirms and deletes once', async ({ page }) => {
  await startWithAccount(page);
  await addTransaction(page, { amount: '100', category: 'Food', description: 'To delete' });
  const opener = await openDeleteFromQuickAdd(page, 'To delete');
  await quickAdd(page).getByLabel('Description').evaluate((input: HTMLInputElement) => {
    input.value = 'Changed meanwhile';
    input.dispatchEvent(new Event('input', { bubbles: true }));
  });
  await page.keyboard.press('Escape');
  await expect(confirmation(page)).toHaveCount(0);
  await expect(quickAdd(page)).toBeVisible();

  await opener.click();
  await expect(confirmation(page)).toBeVisible();
  await cancelButton(page).focus();
  await page.keyboard.press('Control+Enter');
  await expect(confirmation(page)).toHaveCount(0);
  await expect(quickAdd(page)).toBeVisible();
  await expect(quickAdd(page)).toHaveAccessibleName('Edit transaction');
  await expect(page.getByRole('status').filter({ hasText: /saved|deleted/i })).toHaveCount(0);

  await opener.click();
  await expect(confirmation(page)).toBeVisible();
  await page.keyboard.press('Enter');
  await expect(confirmation(page)).toHaveCount(0);
  await expect(quickAdd(page)).toBeHidden();
  await expect(page.getByRole('status').filter({ hasText: 'Transaction deleted.' })).toHaveCount(1);
  await expect(page.getByText(/No transactions this month/)).toBeVisible();
  await expect(page.getByRole('button', { name: /Changed meanwhile|To delete/ })).toHaveCount(0);
  await expect(page.getByRole('alert')).toHaveCount(0);
});

test('CONF-09 deleting a recurring transaction asks with its own message; Cancel keeps the rule, Delete removes it and keeps the added transaction', async ({ page }) => {
  await startWithAccount(page);
  await addTransaction(page, { amount: '50', category: 'Bills', description: 'Rent', repeat: 'Every month' });
  await openFinanceSettings(page);
  const rule = page.locator('.rule', { hasText: 'Rent' });
  await expect(rule).toBeVisible();
  const expected = { title: 'Delete the recurring transaction?', message: 'Transactions already added stay; no new ones are created. This cannot be undone.', button: 'Delete' };
  await page.getByRole('button', { name: 'Delete: Rent', exact: true }).click();
  await cancelConfirm(page, expected);
  await expect(rule).toBeVisible();
  await page.getByRole('button', { name: 'Delete: Rent', exact: true }).click();
  await acceptConfirm(page, expected);
  await expect(rule).toHaveCount(0);
  await goTo(page, 'Month');
  await expect(page.getByRole('button', { name: /Rent/ })).toHaveCount(1);
});

test('GEN-12 success toasts close by themselves; an error toast stays until it is closed (BBB-071)', async ({ app }) => {
  const page = app.page;
  await startWithAccount(page);
  await goTo(page, 'Settings');
  await page.getByRole('button', { name: 'Export to CSV', exact: true }).click();
  await expectDisappearsByItself(page.getByRole('status').filter({ hasText: /File saved: .+\.csv/ }));
  await page.getByRole('radiogroup', { name: 'Theme' }).getByRole('radio', { name: 'Dark' }).click();
  await expectDisappearsByItself(page.getByRole('status').filter({ hasText: 'Settings saved' }));
  await page.getByRole('button', { name: 'Back up now' }).click();
  await expectDisappearsByItself(page.getByRole('status').filter({ hasText: /Backup saved: .+backup-.+\.db/ }));

  const folder = profileFolder(app, 'backups');
  for (const name of readdirSync(folder)) rmSync(`${folder}/${name}`);
  await page.locator('.backup').first().getByRole('button', { name: 'Restore' }).click();
  await acceptConfirm(page, { title: 'Restore the backup?', message: /^Restore backup .+\? Current data will be saved as a separate backup first\.$/, button: 'Restore' });
  const error = page.getByRole('alert').filter({ hasText: 'Not found.' });
  await expect(error).toBeVisible();
  await expect(error).not.toContainText('Something went wrong');
  await page.waitForTimeout(7000);
  await expect(error).toBeVisible();
  await error.getByRole('button', { name: 'Close' }).click();
  await expect(error).toHaveCount(0);
});

test('GEN-15 toasts raised while the quick-add dialog is open never cover its Save, Add another or Close (BBB-071)', async ({ app }) => {
  const page = app.page;
  await startWithAccount(page);
  await backupThenRemoveItsFile(app);
  await expect(page.getByRole('status')).toHaveCount(0);

  await page.getByRole('navigation').getByRole('button', { name: /Add/ }).click();
  const dialog = quickAdd(page);
  await expect(dialog).toBeVisible();

  const errors = page.getByRole('alert').filter({ hasText: 'Not found.' });
  for (let count = 1; count <= 3; count++) {
    await page.locator('.backup button').first().evaluate((button: HTMLButtonElement) => button.click());
    await expect(confirmation(page)).toBeVisible();
    await acceptConfirm(page, { title: 'Restore the backup?', button: 'Restore' });
    await expect(errors).toHaveCount(count);
    await expect(dialog).toBeVisible();
  }
  const dialogBox = (await dialog.boundingBox())!;
  for (let i = 0; i < 3; i++) {
    const toastBox = (await errors.nth(i).boundingBox())!;
    expect(toastBox.y + toastBox.height).toBeLessThanOrEqual(dialogBox.y + 0.5);
  }

  const buttons = [
    dialog.getByRole('button', { name: 'Close', exact: true }),
    dialog.getByRole('button', { name: 'Add another', exact: true }),
    dialog.getByRole('button', { name: 'Save', exact: true }),
  ];
  for (const button of buttons) {
    await expectUncoveredAndInViewport(page, button);
    const buttonBox = (await button.boundingBox())!;
    for (let i = 0; i < 3; i++) expect(overlaps((await errors.nth(i).boundingBox())!, buttonBox)).toBe(false);
  }

  await dialog.getByLabel('Amount').fill('12,50');
  await dialog.getByLabel('Description').fill('First under toasts');
  await dialog.getByRole('button', { name: 'Food', exact: true }).click();
  await buttons[1].click();
  await expect(dialog).toBeVisible();
  await expect(errors).toHaveCount(3);

  await dialog.getByLabel('Amount').fill('7');
  await dialog.getByLabel('Description').fill('Second under toasts');
  await dialog.getByRole('button', { name: 'Food', exact: true }).click();
  await buttons[2].click();
  await expect(dialog).toBeHidden();

  await goTo(page, 'Month');
  await expect(page.getByRole('button', { name: /First under toasts/ })).toContainText('12.50');
  await expect(page.getByRole('button', { name: /Second under toasts/ })).toContainText('7.00');
});
