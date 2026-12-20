import { readdirSync, rmSync, writeFileSync } from 'node:fs';
import { test, expect } from './fixtures';
import type { App } from './fixtures';
import type { Locator, Page } from '@playwright/test';
import { acceptConfirm, addTransaction, cancelConfirm, confirmation, createAccount, goTo, openFinanceSection, openFinanceSettings, kpi, profileFolder, quickAdd, startWithAccount } from './helpers';

const deleteTransactionConfirm = { title: 'Delete this transaction?', button: 'Delete' };
const deleteSpareConfirm = { title: 'Delete the account Spare?', button: 'Delete' };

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
  await goTo(page, 'Transactions');
  await page.getByRole('button', { name: new RegExp(description) }).click();
  await quickAdd(page).getByRole('button', { name: 'Delete' }).click();
  await acceptConfirm(page, deleteTransactionConfirm);
  await expect(quickAdd(page)).toBeHidden();
}

async function openDeleteFromQuickAdd(page: Page, description: string) {
  await goTo(page, 'Transactions');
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
  await goTo(page, 'Transactions');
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

async function measureToasts(page: Page) {
  return page.evaluate(() => {
    const box = (element: Element) => {
      const { x, y, width, height } = element.getBoundingClientRect();
      return { x, y, width, height };
    };
    const buttons = (selector: string) =>
      [...document.querySelectorAll(selector)].map((button) => {
        const { x, y, width, height } = box(button);
        const hit = document.elementFromPoint(x + width / 2, y + height / 2);
        return { box: { x, y, width, height }, onTop: hit !== null && button.contains(hit) };
      });
    return {
      pageWidth: document.documentElement.clientWidth,
      toasts: [...document.querySelectorAll('.toasts .toast')].map(box),
      quickAdd: box(document.querySelector('[role="dialog"]')!),
      quickAddButtons: buttons('[role="dialog"] .head button, [role="dialog"] .foot button'),
      confirmButtons: buttons('[role="alertdialog"] button'),
    };
  });
}

function overlaps(a: { x: number; y: number; width: number; height: number }, b: { x: number; y: number; width: number; height: number }) {
  return a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height;
}

async function listBackupWithoutItsFile(app: App, name: string) {
  const folder = profileFolder(app, 'backups');
  await expect(app.page.locator('.backup')).toHaveText([new RegExp(`^${name}`)]);
  rmSync(`${folder}/${name}`);
}

function addBackupFileForNextRefresh(app: App, name: string) {
  writeFileSync(`${profileFolder(app, 'backups')}/${name}`, '');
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
  await openFinanceSection(page, 'General categories');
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
  await openFinanceSection(page, 'General categories');
  await page.getByLabel('Category name').fill('Cinema');
  await page.getByRole('button', { name: 'New category' }).click();
  await expect(categoryRow(page, 'Cinema')).toBeVisible();
  await addTransaction(page, { amount: '30', category: 'Cinema', description: 'Movie night' });

  await deleteTransaction(page, 'Movie night');
  const txToast = statusToast(page, 'Transaction deleted.');
  await expect(txToast).toBeVisible();
  await openFinanceSettings(page);
  await openFinanceSection(page, 'General categories');
  await page.getByRole('button', { name: 'Delete: Cinema', exact: true }).click();
  const catToast = statusToast(page, 'Category Cinema deleted.');
  await expect(catToast).toBeVisible();
  await expect(categoryRow(page, 'Cinema')).toHaveCount(0);

  await txToast.getByRole('button', { name: 'Undo', exact: true }).click();
  const blocked = page.getByRole('alert').filter({ hasText: 'Restore the deleted transaction, category or account first, then try again.' });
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
  await goTo(page, 'Transactions');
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
  await expect(dialog).toHaveAccessibleDescription('');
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

  await goTo(page, 'Transactions');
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
  await openFinanceSection(page, 'Recurring transactions');
  const rule = page.locator('.rule', { hasText: 'Rent' });
  await expect(rule).toBeVisible();
  const expected = { title: 'Delete the recurring transaction Rent?', message: 'Transactions already added stay; no new ones are created. This cannot be undone.', button: 'Delete' };
  await page.getByRole('button', { name: 'Delete: Rent', exact: true }).click();
  await cancelConfirm(page, expected);
  await expect(rule).toBeVisible();
  await page.getByRole('button', { name: 'Delete: Rent', exact: true }).click();
  await acceptConfirm(page, expected);
  await expect(rule).toHaveCount(0);
  await goTo(page, 'Transactions');
  await expect(page.getByRole('button', { name: /Rent/ })).toHaveCount(1);
});

test('GEN-12 success and error toasts all close by themselves after 4 s; the close button closes one earlier (BBB-071, TST-032)', async ({ app }) => {
  const page = app.page;
  await startWithAccount(page);
  await goTo(page, 'Settings');
  await page.getByRole('button', { name: 'Export to CSV', exact: true }).click();
  await expectDisappearsByItself(page.getByRole('status').filter({ hasText: /File saved: [^\\/]+\.csv\s*$/ }));
  await page.getByRole('radiogroup', { name: 'Theme' }).getByRole('radio', { name: 'Dark' }).click();
  await expectDisappearsByItself(page.getByRole('status').filter({ hasText: 'Settings saved' }));
  await page.getByRole('button', { name: 'Back up now' }).click();
  await expectDisappearsByItself(page.getByRole('status').filter({ hasText: /Backup saved: backup-[^\\/]+\.db\s*$/ }));

  const folder = profileFolder(app, 'backups');
  for (const name of readdirSync(folder)) rmSync(`${folder}/${name}`);
  const restore = page.locator('.backup').first().getByRole('button', { name: 'Restore' });
  const listedAfterRefresh = 'backup-2000-01-01-000000.db';
  addBackupFileForNextRefresh(app, listedAfterRefresh);
  await restore.click();
  await acceptConfirm(page, { title: /^Restore the backup .+\?$/, message: 'Current data will be saved as a separate backup first.', button: 'Restore' });
  const error = page.getByRole('alert').filter({ hasText: 'Not found.' });
  await expect(error).toBeVisible();
  await expect(error).not.toContainText('Something went wrong');
  await expectDisappearsByItself(error);

  await listBackupWithoutItsFile(app, listedAfterRefresh);
  await restore.click();
  await acceptConfirm(page, { button: 'Restore' });
  await error.getByRole('button', { name: 'Close' }).click();
  await expect(error).toHaveCount(0, { timeout: 1000 });
});

test('GEN-15 at 960x640 three toasts at the right edge stay clear of the Quick add buttons, do not move when a confirmation opens and closes, never resize Quick add and never cover its buttons or Close (BBB-071, TST-032)', async ({ app }) => {
  const page = app.page;
  await startWithAccount(page);
  await backupThenRemoveItsFile(app);
  await expect(page.locator('.toasts .toast')).toHaveCount(0);
  await page.setViewportSize({ width: 960, height: 640 });

  await page.getByRole('navigation').getByRole('button', { name: /Add/ }).click();
  const dialog = quickAdd(page);
  await expect(dialog).toBeVisible();
  await dialog.getByLabel('Amount').fill('12,50');
  await dialog.getByLabel('Description').fill('First under toasts');
  await dialog.getByRole('button', { name: 'Food', exact: true }).click();
  const before = await measureToasts(page);
  expect(before.toasts).toHaveLength(0);
  expect(before.quickAddButtons).toHaveLength(3);

  const errors = page.getByRole('alert').filter({ hasText: 'Not found.' });
  const restoreBehindDialog = () => page.locator('.backup button').first().evaluate((button: HTMLButtonElement) => button.click());
  for (let count = 1; count <= 3; count++) {
    const listedAfterRefresh = `backup-2000-01-0${count}-000000.db`;
    addBackupFileForNextRefresh(app, listedAfterRefresh);
    await restoreBehindDialog();
    await confirmButton(page, 'Restore').click();
    await expect(errors).toHaveCount(count);
    await listBackupWithoutItsFile(app, listedAfterRefresh);
  }
  await expect(confirmation(page)).toHaveCount(0);
  const shown = await measureToasts(page);
  await restoreBehindDialog();
  await expect(confirmation(page)).toBeVisible();
  const behindConfirmation = await measureToasts(page);
  await cancelButton(page).click();
  await expect(confirmation(page)).toHaveCount(0);
  const afterConfirmation = await measureToasts(page);
  await dialog.getByRole('button', { name: 'Add another', exact: true }).click();

  expect(shown.toasts).toHaveLength(3);
  const footerTop = shown.quickAddButtons.at(-1)!.box.y;
  const footerBottom = footerTop + shown.quickAddButtons.at(-1)!.box.height;
  const stackTop = Math.min(...shown.toasts.map((toast) => toast.y));
  const stackBottom = Math.max(...shown.toasts.map((toast) => toast.y + toast.height));
  const coversFooterInCorner = 640 - 12 - (stackBottom - stackTop) < footerBottom;
  expect(stackBottom).toBeCloseTo(coversFooterInCorner ? footerTop - 8 : 640 - 12, 0);
  for (const toast of shown.toasts) expect(toast.x + toast.width).toBeCloseTo(shown.pageWidth - 12, 0);
  expect(behindConfirmation.confirmButtons).toHaveLength(2);
  for (const state of [shown, behindConfirmation, afterConfirmation]) {
    expect(state.toasts).toEqual(shown.toasts);
    expect(state.quickAdd).toEqual(before.quickAdd);
    for (const button of [...state.quickAddButtons, ...state.confirmButtons]) {
      for (const toast of state.toasts) expect(overlaps(toast, button.box)).toBe(false);
    }
  }
  for (const button of [...shown.quickAddButtons, ...behindConfirmation.confirmButtons, ...afterConfirmation.quickAddButtons]) {
    expect(button.onTop).toBe(true);
    expect(button.box.y).toBeGreaterThanOrEqual(0);
    expect(button.box.x + button.box.width).toBeLessThanOrEqual(960);
    expect(button.box.y + button.box.height).toBeLessThanOrEqual(640);
  }

  await expect(dialog.getByLabel('Amount')).toHaveValue('');
  await dialog.getByLabel('Amount').fill('7');
  await dialog.getByLabel('Description').fill('Second under toasts');
  await dialog.getByRole('button', { name: 'Food', exact: true }).click();
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog).toBeHidden();

  await goTo(page, 'Transactions');
  await expect(page.getByRole('button', { name: /First under toasts/ })).toContainText('12.50');
  await expect(page.getByRole('button', { name: /Second under toasts/ })).toContainText('7.00');
});
