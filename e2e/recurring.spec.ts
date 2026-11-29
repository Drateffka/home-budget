import { test, expect } from './fixtures';
import type { Page } from '@playwright/test';
import { addTransaction, firstOfMonth, goTo, openProfileAfterRestart, startWithAccount } from './helpers';

function pendingBox(page: Page) {
  return page.locator('section.pending');
}

test('REC-02 a monthly rule started 3 months ago shows 3 pending items; Add confirms the oldest, Skip on the newest keeps the older ones', async ({ page }) => {
  await startWithAccount(page);
  await addTransaction(page, { amount: '50', category: 'Bills', description: 'Rent', date: firstOfMonth(3), repeat: 'Every month' });
  await expect(page.getByRole('status').filter({ hasText: 'Earlier occurrences wait for confirmation in the Month view: 3.' })).toBeVisible();
  await goTo(page, 'Month');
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
  await goTo(app.page, 'Month');
  await expect(app.page.getByRole('button', { name: /Phone/ })).toHaveCount(1);
  await app.restart();
  await openProfileAfterRestart(app);
  await goTo(app.page, 'Month');
  await expect(app.page.getByRole('button', { name: /Phone/ })).toHaveCount(1);
  await goTo(app.page, 'Settings');
  await expect(app.page.locator('.rule', { hasText: 'Phone' })).toBeVisible();
});
