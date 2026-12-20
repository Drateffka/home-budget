import { test, expect } from './fixtures';
import type { Page } from '@playwright/test';
import { addTransaction, fillTransaction, firstOfMonth, goTo, isoDate, kpi, openFinanceSection, openFinanceSettings, openProfileAfterRestart, quickAdd, startWithAccount } from './helpers';

function pendingBox(page: Page) {
  return page.locator('section.pending');
}

test('REC-02 a monthly rule started 3 months ago shows 3 pending items; Add confirms the oldest, Skip on the newest keeps the older ones', async ({ page }) => {
  await startWithAccount(page);
  await addTransaction(page, { amount: '50', category: 'Bills', description: 'Rent', date: firstOfMonth(3), repeat: 'Every month' });
  await expect(page.getByRole('status').filter({ hasText: 'Earlier occurrences wait for confirmation in the Transactions view: 3.' })).toBeVisible();
  await goTo(page, 'Transactions');
  const rows = pendingBox(page).locator('.pending-row');
  await expect(rows).toHaveCount(3);
  await expect(rows.first()).toContainText(firstOfMonth(2));
  await rows.first().getByRole('button', { name: 'Add' }).click();
  await expect(rows).toHaveCount(2);
  await expect(rows.first()).toContainText(firstOfMonth(1));
  await rows.last().getByRole('button', { name: 'Skip' }).click();
  await expect(rows).toHaveCount(1);
  await expect(rows.first()).toContainText(firstOfMonth(1));
  await expect(page.getByRole('button', { name: /Rent/ })).toHaveCount(0);
  await page.getByRole('button', { name: 'Previous month', exact: true }).click();
  await page.getByRole('button', { name: 'Previous month', exact: true }).click();
  await expect(page.getByRole('button', { name: /Rent/ })).toHaveCount(1);
});

test('REC-06 automatic rule fills missed months once on start', async ({ app }) => {
  await startWithAccount(app.page);
  await addTransaction(app.page, { amount: '20', category: 'Bills', description: 'Phone', date: firstOfMonth(2), repeat: 'Every month', auto: true });
  await expect(app.page.getByRole('status').filter({ hasText: 'Earlier occurrences added too: 2.' })).toBeVisible();
  await app.restart();
  await openProfileAfterRestart(app);
  await goTo(app.page, 'Transactions');
  await expect(app.page.getByRole('button', { name: /Phone/ })).toHaveCount(1);
  await app.restart();
  await openProfileAfterRestart(app);
  await goTo(app.page, 'Transactions');
  await expect(app.page.getByRole('button', { name: /Phone/ })).toHaveCount(1);
  await openFinanceSettings(app.page);
  await openFinanceSection(app.page, 'Recurring transactions');
  await expect(app.page.locator('.rule', { hasText: 'Phone' })).toBeVisible();
});

test('REC-25 a rule opened by its name gets a new amount that the next occurrences use; a last date in Quick add stops a rule', async ({ page }) => {
  await startWithAccount(page);
  await addTransaction(page, { amount: '50', category: 'Bills', description: 'Rent', date: firstOfMonth(2), repeat: 'Every month' });
  await expect(page.getByRole('status').filter({ hasText: 'Earlier occurrences wait for confirmation in the Transactions view: 2.' })).toBeVisible();

  await openFinanceSettings(page);
  await openFinanceSection(page, 'Recurring transactions');
  const ruleButton = page.getByRole('button', { name: 'Edit: Rent', exact: true });
  await ruleButton.click();
  const dialog = page.getByRole('dialog', { name: 'Edit recurring transaction' });
  await expect(dialog).toBeVisible();
  await expect(dialog.getByLabel('First date')).toHaveValue(firstOfMonth(2));
  await expect(dialog.getByLabel('Amount')).toHaveValue(/^50([.,]00)?$/);
  await expect(dialog.getByText('Changes apply to the next occurrences. Transactions already added stay as they are.')).toBeVisible();
  await dialog.getByLabel('Amount').fill('80');
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog).toBeHidden();
  await expect(ruleButton).toBeFocused();
  await expect(page.locator('.rule', { hasText: 'Rent' }).locator('strong.num')).toContainText('80.00');

  await goTo(page, 'Transactions');
  const rows = pendingBox(page).locator('.pending-row');
  await expect(rows).toHaveCount(2);
  await expect(rows.first()).toContainText(firstOfMonth(1));
  await expect(rows.first()).toContainText('80.00');
  await rows.first().getByRole('button', { name: 'Add' }).click();
  await expect(rows).toHaveCount(1);
  await rows.first().getByRole('button', { name: 'Add' }).click();
  await expect(rows).toHaveCount(0);
  await expect(kpi(page, 'Net worth')).toContainText('790');

  const now = new Date();
  const lastDate = isoDate(new Date(now.getFullYear(), now.getMonth() - 2, 15));
  await page.getByRole('navigation').getByRole('button', { name: /Add/ }).click();
  await fillTransaction(page, { amount: '20', category: 'Bills', description: 'Phone', date: firstOfMonth(3), repeat: 'Every month', auto: true });
  await quickAdd(page).getByLabel('Last date (optional)').fill(lastDate);
  await quickAdd(page).getByRole('button', { name: 'Save', exact: true }).click();
  await expect(quickAdd(page)).toBeHidden();
  await expect(page.getByRole('status').filter({ hasText: 'Earlier occurrences added too: 1.' })).toBeVisible();
  await expect(kpi(page, 'Net worth')).toContainText('750');
  await openFinanceSettings(page);
  await openFinanceSection(page, 'Recurring transactions');
  await expect(page.locator('.rule', { hasText: 'Phone' })).toContainText('ended');
});
