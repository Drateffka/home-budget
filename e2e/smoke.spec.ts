import { readFileSync } from 'node:fs';
import { test, expect } from './fixtures';
import { goTo, openProfileAfterRestart, startApp } from './helpers';

const version = JSON.parse(readFileSync('package.json', 'utf-8')).version;

test('GEN-01 first start shows the welcome screen', async ({ page }) => {
  await expect(page.getByRole('radio', { name: 'Polski' })).toBeVisible();
  await expect(page.getByRole('radio', { name: 'English' })).toBeVisible();
});

test('GEN-02 English start seeds English categories and lands on Accounts without the account form (TST-024)', async ({ page }) => {
  await startApp(page);
  await expect(page).toHaveURL(/\/accounts\/?$/);
  await expect(page.getByRole('form', { name: 'New account' })).toHaveCount(0);
  await expect(page.getByText('You have no accounts yet.')).toBeVisible();
  await goTo(page, 'Settings');
  for (const name of ['Housing', 'Bills', 'Food', 'Other']) await expect(page.locator('.cat .name', { hasText: new RegExp(`^${name}$`) })).toBeVisible();
  await page.getByRole('tab', { name: 'Income' }).click();
  for (const name of ['Salary', 'Interest', 'Refunds', 'Other income']) await expect(page.locator('.cat .name', { hasText: new RegExp(`^${name}$`) })).toBeVisible();
});

test('GEN-03 Polish start seeds Polish categories', async ({ page }) => {
  await startApp(page, 'Polski');
  await goTo(page, 'Ustawienia');
  await expect(page.locator('.cat .name', { hasText: /^Jedzenie$/ })).toBeVisible();
});

test('GEN-05 language survives a restart', async ({ app }) => {
  await startApp(app.page);
  await app.restart();
  await openProfileAfterRestart(app);
  await expect(app.page.getByRole('navigation').getByRole('link', { name: 'Settings' })).toBeVisible();
});

test('GEN-07 version under the logo matches package.json', async ({ page }) => {
  await startApp(page);
  await expect(page.getByRole('navigation').getByText(`version ${version}`)).toBeVisible();
});

test('GEN-08 sidebar without modules', async ({ page }) => {
  await startApp(page);
  const nav = page.getByRole('navigation');
  for (const name of ['Dashboard', 'Month', 'Budget', 'Accounts & rates', 'Import', 'Settings']) {
    await expect(nav.getByRole('link', { name, exact: true })).toBeVisible();
  }
  await expect(nav.getByRole('link')).toHaveCount(6);
});
