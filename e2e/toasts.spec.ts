import { readdirSync, rmSync } from 'node:fs';
import { test, expect } from './fixtures';
import { goTo, startWithAccount } from './helpers';
import type { Locator } from '@playwright/test';

async function expectDisappearsByItself(toast: Locator) {
  await expect(toast).toBeVisible();
  const shownAt = Date.now();
  await toast.page().waitForTimeout(1500);
  await expect(toast).toBeVisible();
  await expect(toast).toHaveCount(0, { timeout: 6000 - (Date.now() - shownAt) });
}

test('GEN-12 success toasts for backup, CSV export and settings close by themselves (BBB-071)', async ({ page }) => {
  await startWithAccount(page);
  await goTo(page, 'Settings');

  await page.getByRole('button', { name: 'Back up now' }).click();
  await expectDisappearsByItself(page.getByRole('status').filter({ hasText: /Backup saved: .+backup-.+\.db/ }));

  await page.getByRole('button', { name: 'Export to CSV', exact: true }).click();
  await expectDisappearsByItself(page.getByRole('status').filter({ hasText: /File saved: .+\.csv/ }));

  await page.getByRole('radiogroup', { name: 'Theme' }).getByRole('radio', { name: 'Dark' }).click();
  await expectDisappearsByItself(page.getByRole('status').filter({ hasText: 'Settings saved' }));
});

test('GEN-13 error toast stays until it is closed (BBB-071)', async ({ app }) => {
  const page = app.page;
  await startWithAccount(page);
  await goTo(page, 'Settings');
  await page.getByRole('button', { name: 'Back up now' }).click();
  await expect(page.locator('.backup')).toHaveCount(1);
  const folder = app.file('Bad Boy Budget', 'backups');
  for (const name of readdirSync(folder)) rmSync(`${folder}/${name}`);
  page.once('dialog', (d) => d.accept());
  await page.locator('.backup').first().getByRole('button', { name: 'Restore' }).click();
  const error = page.getByRole('alert').filter({ hasText: 'Not found.' });
  await expect(error).toBeVisible();
  await expect(error).not.toContainText('Something went wrong');
  await page.waitForTimeout(7000);
  await expect(error).toBeVisible();
  await error.getByRole('button', { name: 'Close' }).click();
  await expect(error).toHaveCount(0);
});
