import { readdirSync, rmSync } from 'node:fs';
import { test, expect } from './fixtures';
import { acceptConfirm, confirmation, goTo, profileFolder, quickAdd, startWithAccount } from './helpers';
import type { App } from './fixtures';
import type { Locator, Page } from '@playwright/test';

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

async function toastsOverOpenQuickAdd(app: App, size?: { width: number; height: number }) {
  const page = app.page;
  await startWithAccount(page);
  await goTo(page, 'Settings');
  await page.getByRole('button', { name: 'Back up now' }).click();
  await expect(page.locator('.backup')).toHaveCount(1);
  await expect(page.getByRole('status')).toHaveCount(0);
  const folder = profileFolder(app, 'backups');
  for (const name of readdirSync(folder)) rmSync(`${folder}/${name}`);
  if (size) await page.setViewportSize(size);

  await page.getByRole('navigation').getByRole('button', { name: /Add/ }).click();
  const dialog = quickAdd(page);
  await expect(dialog).toBeVisible();

  const errors = page.getByRole('alert').filter({ hasText: 'Not found.' });
  for (let count = 1; count <= 3; count++) {
    await page.locator('.backup button').first().evaluate((button: HTMLButtonElement) => button.click());
    await expect(confirmation(page)).toBeVisible();
    await expect(errors).toHaveCount(count - 1);
    await expect(page.locator('.toasts')).toHaveCount(count > 1 ? 1 : 0);
    await acceptConfirm(page, { title: 'Restore the backup?', button: 'Restore' });
    await expect(errors).toHaveCount(count);
    await expect(dialog).toBeVisible();
  }
  await expect(dialog).toBeVisible();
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
  for (const button of buttons) await expectUncoveredAndInViewport(page, button);

  await dialog.getByLabel('Amount').fill('7');
  await dialog.getByLabel('Description').fill('Second under toasts');
  await dialog.getByRole('button', { name: 'Food', exact: true }).click();
  await buttons[2].click();
  await expect(dialog).toBeHidden();
  await expect(errors).toHaveCount(3);

  await page.getByRole('navigation').getByRole('button', { name: /Add/ }).click();
  await expect(dialog).toBeVisible();
  await expectUncoveredAndInViewport(page, buttons[0]);
  await buttons[0].click();
  await expect(dialog).toBeHidden();

  await goTo(page, 'Month');
  await expect(page.getByRole('button', { name: /First under toasts/ })).toContainText('12.50');
  await expect(page.getByRole('button', { name: /Second under toasts/ })).toContainText('7.00');
}

test('GEN-15 toasts raised while the quick-add dialog is open never cover its Save, Add another or Close (BBB-071)', async ({ app }) => {
  await toastsOverOpenQuickAdd(app);
});

test('GEN-16 at 960x640 toasts raised while the quick-add dialog is open never cover its buttons (BBB-071)', async ({ app }) => {
  await toastsOverOpenQuickAdd(app, { width: 960, height: 640 });
});
