import { test, expect } from './fixtures';
import { addTransaction, firstOfMonth, goTo, openProfileAfterRestart, quickAdd, startWithAccount } from './helpers';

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

async function gymRuleMovedToEntertainment(page: import('@playwright/test').Page) {
  await startWithAccount(page);
  await goTo(page, 'Settings');
  await page.getByLabel('Category name').fill('Gym');
  await page.getByRole('button', { name: 'New category' }).click();
  await expect(page.locator('.cat .name', { hasText: /^Gym$/ })).toBeVisible();
  await addTransaction(page, { amount: '99', category: 'Gym', description: 'Gym pass', date: firstOfMonth(1), repeat: 'Every month' });
  await goTo(page, 'Month');
  await page.getByRole('button', { name: 'Previous month' }).click();
  await page.getByRole('button', { name: /Gym pass/ }).click();
  await quickAdd(page).getByRole('button', { name: 'Entertainment', exact: true }).click();
  await quickAdd(page).getByRole('button', { name: 'Save', exact: true }).click();
  await expect(quickAdd(page)).toBeHidden();
  await goTo(page, 'Settings');
  await expect(page.locator('.cat', { has: page.locator('.name', { hasText: /^Gym$/ }) })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Delete: Gym', exact: true })).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Archive: Gym', exact: true })).toBeVisible();
  await expect(page.getByLabel('Merge into… Gym', { exact: true })).toBeVisible();
}

test('CAT-09 a category used only by a recurring template cannot be deleted; archiving keeps the rule working (TST-004)', async ({ page }) => {
  await gymRuleMovedToEntertainment(page);
  await page.getByRole('button', { name: 'Archive: Gym', exact: true }).click();
  await expect(page.locator('.cat.archived', { hasText: 'Gym' })).toBeVisible();
  await expect(page.locator('.rule', { hasText: 'Gym pass' })).toBeVisible();
  await expect(page.getByRole('alert')).toHaveCount(0);
  await goTo(page, 'Month');
  const row = pendingBox(page).locator('.pending-row', { hasText: 'Gym pass' });
  await expect(row).toHaveCount(1);
  await expect(row).toContainText(firstOfMonth(0));
  await expect(page.getByRole('alert')).toHaveCount(0);
});

test('CAT-09 merging a category used only by a recurring template moves the rule to the target (TST-004)', async ({ page }) => {
  await gymRuleMovedToEntertainment(page);
  page.once('dialog', (d) => d.accept());
  await page.getByLabel('Merge into… Gym', { exact: true }).selectOption({ label: 'Other' });
  await expect(page.locator('.cat.archived', { hasText: 'Gym' })).toBeVisible();
  await expect(page.locator('.rule', { hasText: 'Gym pass' })).toBeVisible();
  await expect(page.getByRole('alert')).toHaveCount(0);
  await goTo(page, 'Month');
  const row = pendingBox(page).locator('.pending-row', { hasText: 'Gym pass' });
  await expect(row).toHaveCount(1);
  await expect(row).toContainText(firstOfMonth(0));
  await expect(row).toContainText('Other');
  await expect(page.getByRole('alert')).toHaveCount(0);
});
