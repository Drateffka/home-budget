import { test, expect } from './fixtures';
import { addTransaction, firstOfMonth, goTo, quickAdd, startWithAccount } from './helpers';

function pendingBox(page: import('@playwright/test').Page) {
  return page.locator('section.pending');
}

test('REC-02 a monthly rule started 3 months ago shows 3 pending items', async ({ page }) => {
  await startWithAccount(page);
  await addTransaction(page, { amount: '50', category: 'Bills', description: 'Rent', date: firstOfMonth(3), repeat: 'Every month' });
  await goTo(page, 'Month');
  await expect(pendingBox(page).locator('.pending-row')).toHaveCount(3);
  await expect(pendingBox(page).locator('.pending-row').first()).toContainText(firstOfMonth(2));
});

test('REC-03 confirming the oldest pending item creates one transaction', async ({ page }) => {
  await startWithAccount(page);
  await addTransaction(page, { amount: '50', category: 'Bills', description: 'Rent', date: firstOfMonth(3), repeat: 'Every month' });
  await goTo(page, 'Month');
  await pendingBox(page).locator('.pending-row').first().getByRole('button', { name: 'Add' }).click();
  await expect(pendingBox(page).locator('.pending-row')).toHaveCount(2);
});

test('REC-04 skipping the newest pending item keeps the older ones (TST-003)', async ({ page }) => {
  await startWithAccount(page);
  await addTransaction(page, { amount: '50', category: 'Bills', description: 'Rent', date: firstOfMonth(3), repeat: 'Every month' });
  await goTo(page, 'Month');
  const rows = pendingBox(page).locator('.pending-row');
  await expect(rows).toHaveCount(3);
  await rows.last().getByRole('button', { name: 'Skip' }).click();
  await expect(rows).toHaveCount(2);
});

test('REC-06 automatic rule fills missed months once on start', async ({ app }) => {
  await startWithAccount(app.page);
  await addTransaction(app.page, { amount: '20', category: 'Bills', description: 'Phone', date: firstOfMonth(2), repeat: 'Every month', auto: true });
  await app.restart();
  await goTo(app.page, 'Month');
  await expect(app.page.getByRole('button', { name: /Phone/ })).toHaveCount(1);
  await app.restart();
  await goTo(app.page, 'Month');
  await expect(app.page.getByRole('button', { name: /Phone/ })).toHaveCount(1);
  await goTo(app.page, 'Settings');
  await expect(app.page.locator('.rule', { hasText: 'Phone' })).toBeVisible();
});

test('CAT-09 deleting a category used only by a recurring template keeps the rule list working (TST-004)', async ({ page }) => {
  await startWithAccount(page);
  await goTo(page, 'Settings');
  await page.getByLabel('Category name').fill('Gym');
  await page.getByRole('button', { name: 'New category' }).click();
  await expect(page.locator('.cat .name', { hasText: /^Gym$/ })).toBeVisible();
  await addTransaction(page, { amount: '99', category: 'Gym', description: 'Gym pass', repeat: 'Every month' });
  await goTo(page, 'Month');
  await page.getByRole('button', { name: /Gym pass/ }).click();
  await quickAdd(page).getByRole('button', { name: 'Entertainment', exact: true }).click();
  await quickAdd(page).getByRole('button', { name: 'Save', exact: true }).click();
  await expect(quickAdd(page)).toBeHidden();
  await goTo(page, 'Settings');
  await page.getByRole('button', { name: 'Delete: Gym', exact: true }).click();
  await expect(page.locator('.cat .name', { hasText: /^Gym$/ })).toBeHidden();
  await goTo(page, 'Month');
  await goTo(page, 'Settings');
  await expect(page.locator('.rule', { hasText: 'Gym pass' })).toBeVisible();
});
