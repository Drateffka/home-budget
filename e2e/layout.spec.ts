import { test, expect } from './fixtures';
import { createAccount, quickAdd, startWithAccount } from './helpers';
import type { Locator, Page } from '@playwright/test';

async function openExpense(page: Page) {
  await page.getByRole('navigation').getByRole('button', { name: /Add/ }).click();
  await expect(quickAdd(page)).toBeVisible();
}

async function openTransferBetweenCurrencies(page: Page) {
  await openExpense(page);
  const dialog = quickAdd(page);
  await dialog.getByRole('tab', { name: 'Transfer' }).click();
  await dialog.getByLabel('From account').selectOption({ label: 'PKO · PLN' });
  await dialog.getByLabel('To account').selectOption({ label: 'Revolut · EUR' });
  await dialog.getByLabel('Repeat').selectOption({ label: 'Every month' });
}

async function openThreeLineSplit(page: Page) {
  await openExpense(page);
  const dialog = quickAdd(page);
  await dialog.getByLabel('Amount').fill('100');
  await dialog.getByRole('button', { name: 'Food', exact: true }).click();
  await dialog.getByLabel('Repeat').selectOption({ label: 'Every month' });
  await dialog.getByRole('button', { name: 'Split into lines' }).click();
  await dialog.getByRole('button', { name: /Add line/ }).click();
  await expect(dialog.getByLabel('Line 3 amount')).toBeVisible();
}

async function expectInViewport(page: Page, locator: Locator) {
  const viewport = await page.evaluate(() => ({ width: window.innerWidth, height: window.innerHeight }));
  const box = (await locator.boundingBox())!;
  expect(box.x).toBeGreaterThanOrEqual(0);
  expect(box.y).toBeGreaterThanOrEqual(0);
  expect(box.x + box.width).toBeLessThanOrEqual(viewport.width);
  expect(box.y + box.height).toBeLessThanOrEqual(viewport.height);
}

async function expectUncovered(locator: Locator) {
  const onTop = await locator.evaluate((element) => {
    const box = element.getBoundingClientRect();
    const hit = document.elementFromPoint(box.left + box.width / 2, box.top + box.height / 2);
    return hit !== null && (hit === element || element.contains(hit));
  });
  expect(onTop).toBe(true);
}

async function scrolls(locator: Locator) {
  return locator.evaluate((element) => element.scrollHeight > element.clientHeight + 1);
}

async function expectHeaderAndSaveVisible(page: Page) {
  const dialog = quickAdd(page);
  const title = dialog.getByRole('heading', { name: 'New transaction' });
  const save = dialog.getByRole('button', { name: 'Save', exact: true });
  await expectInViewport(page, dialog);
  await expectInViewport(page, title);
  await expectInViewport(page, save);
  await expectUncovered(title);
  await expectUncovered(save);
  expect(await scrolls(dialog)).toBe(false);
}

async function expectFitsWithoutScrolling(page: Page) {
  await expectHeaderAndSaveVisible(page);
  expect(await scrolls(quickAdd(page).locator('.body'))).toBe(false);
}

async function setUp(page: Page, size: { width: number; height: number }) {
  await startWithAccount(page);
  await createAccount(page, { name: 'Revolut', currency: 'EUR' });
  await expect(page.getByRole('form', { name: 'New account' })).toBeHidden();
  await expect(page.getByRole('status')).toHaveCount(0);
  test.info().annotations.push({ type: 'native viewport', description: await page.evaluate(() => `${window.innerWidth}x${window.innerHeight}`) });
  await page.setViewportSize(size);
}

test('TX-23 quick-add dialog fits the default window 1360x880 without scrolling (TST-009)', async ({ page }) => {
  await setUp(page, { width: 1360, height: 880 });
  await openExpense(page);
  await expectFitsWithoutScrolling(page);
  await page.keyboard.press('Escape');
  await expect(quickAdd(page)).toBeHidden();
  await openTransferBetweenCurrencies(page);
  await expect(quickAdd(page).getByLabel('Amount on the target account (EUR)')).toBeVisible();
  await expectFitsWithoutScrolling(page);
});

test('TX-24 at the minimum window 960x640 the header and Save stay visible, only the middle scrolls (TST-009)', async ({ page }) => {
  await setUp(page, { width: 960, height: 640 });
  await openExpense(page);
  await expectHeaderAndSaveVisible(page);
  await page.keyboard.press('Escape');
  await expect(quickAdd(page)).toBeHidden();
  await openTransferBetweenCurrencies(page);
  await expect(quickAdd(page).getByLabel('Amount on the target account (EUR)')).toBeVisible();
  await expectHeaderAndSaveVisible(page);
  await page.keyboard.press('Escape');
  await expect(quickAdd(page)).toBeHidden();
  await openThreeLineSplit(page);
  await expectHeaderAndSaveVisible(page);
  const body = quickAdd(page).locator('.body');
  await body.evaluate((element) => element.scrollTo(0, element.scrollHeight));
  await expectHeaderAndSaveVisible(page);
});
