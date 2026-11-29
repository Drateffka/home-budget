import { test, expect } from './fixtures';
import { addTransaction, createAccount, goTo, kpi, quickAdd, startApp, startWithAccount } from './helpers';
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

test('GEN-14 the real window opens inside the screen work area with the KPI bar, Settings and quick-add Save visible (TST-010)', async ({ page }) => {
  const geometry = await page.evaluate(() => ({
    screenX: window.screenX,
    screenY: window.screenY,
    outerWidth: window.outerWidth,
    outerHeight: window.outerHeight,
    innerWidth: window.innerWidth,
    innerHeight: window.innerHeight,
    availLeft: (screen as Screen & { availLeft: number }).availLeft,
    availTop: (screen as Screen & { availTop: number }).availTop,
    availWidth: screen.availWidth,
    availHeight: screen.availHeight,
    devicePixelRatio: window.devicePixelRatio,
  }));
  test.info().annotations.push({ type: 'window', description: JSON.stringify(geometry) });
  expect(geometry.screenY + geometry.outerHeight).toBeLessThanOrEqual(geometry.availTop + geometry.availHeight + 1);
  expect(geometry.screenX).toBeGreaterThanOrEqual(geometry.availLeft - 1);
  expect(geometry.screenX + geometry.outerWidth).toBeLessThanOrEqual(geometry.availLeft + geometry.availWidth + 1);

  await startWithAccount(page);
  await expect(page.getByRole('status')).toHaveCount(0);
  const kpiBar = page.locator('header').filter({ has: page.locator('.kpi') });
  await expect(kpiBar).toBeVisible();
  await expectInViewport(page, kpiBar);
  const settings = page.getByRole('navigation').getByRole('link', { name: 'Settings', exact: true });
  await expect(settings).toBeVisible();
  await expectInViewport(page, settings);
  await expectUncovered(settings);

  await openExpense(page);
  const save = quickAdd(page).getByRole('button', { name: 'Save', exact: true });
  await expect(save).toBeVisible();
  await expectInViewport(page, save);
  await expectUncovered(save);
  expect(await page.evaluate(() => window.scrollY)).toBe(0);
});

const quickAddTexts = {
  English: {
    dialog: 'New transaction',
    add: /Add/,
    save: 'Save',
    next: 'Add another',
    close: 'Close',
    hints: ['Enter saves', 'adds another', 'Esc'],
  },
  Polski: {
    dialog: 'Nowa transakcja',
    add: /Dodaj/,
    save: 'Zapisz',
    next: 'Dodaj kolejną',
    close: 'Zamknij',
    hints: ['Enter zapisuje', 'dodaje kolejną', 'Esc'],
  },
};

async function startPolishWithAccount(page: Page) {
  await startApp(page, 'Polski');
  await page.getByRole('button', { name: 'Nowe konto' }).click();
  const form = page.getByRole('form', { name: 'Nowe konto' });
  await form.getByLabel('Nazwa').fill('PKO');
  await form.getByRole('button', { name: 'Zapisz' }).click();
  await expect(form).toBeHidden();
}

async function expectOneLine(locator: Locator) {
  const layout = await locator.evaluate((element) => {
    const range = document.createRange();
    range.selectNodeContents(element);
    const centers = [...range.getClientRects()].filter((rect) => rect.width > 0 && rect.height > 0).map((rect) => rect.top + rect.height / 2);
    return {
      boxes: centers.length,
      spread: Math.max(...centers) - Math.min(...centers),
      clippedX: element.scrollWidth - element.clientWidth,
      clippedY: element.scrollHeight - element.clientHeight,
    };
  });
  expect(layout.boxes).toBeGreaterThan(0);
  expect(layout.spread).toBeLessThanOrEqual(3);
  expect(layout.clippedX).toBeLessThanOrEqual(1);
  expect(layout.clippedY).toBeLessThanOrEqual(1);
}

async function quickAddFooterShowsShortcutsOnButtons(page: Page, language: 'English' | 'Polski') {
  const texts = quickAddTexts[language];
  if (language === 'English') await startWithAccount(page);
  else await startPolishWithAccount(page);
  await expect(page.getByRole('status')).toHaveCount(0);

  for (const size of [{ width: 1280, height: 672 }, { width: 960, height: 640 }]) {
    await page.setViewportSize(size);
    await page.getByRole('navigation').getByRole('button', { name: texts.add }).click();
    const dialog = page.getByRole('dialog', { name: texts.dialog });
    await expect(dialog).toBeVisible();

    const save = dialog.getByRole('button', { name: texts.save, exact: true });
    const next = dialog.getByRole('button', { name: texts.next, exact: true });
    const close = dialog.getByRole('button', { name: texts.close, exact: true });
    await expect(save).toHaveText(`${texts.save} (Enter)`);
    await expect(next).toHaveText(`${texts.next} (Ctrl+Enter)`);
    await expect(save).toHaveAttribute('aria-keyshortcuts', 'Enter');
    await expect(next).toHaveAttribute('aria-keyshortcuts', 'Control+Enter');

    const foot = dialog.locator('.foot');
    expect(await foot.evaluate((element) => element.textContent!.replace(/\s+/g, ''))).toBe(`${texts.next}(Ctrl+Enter)${texts.save}(Enter)`.replace(/\s+/g, ''));
    await expect(foot.locator('.hint')).toHaveCount(0);
    for (const hint of texts.hints) await expect(dialog).not.toContainText(hint);

    const closeHeight = (await close.boundingBox())!.height;
    for (const button of [save, next]) {
      await expectOneLine(button);
      expect((await button.boundingBox())!.height).toBeLessThanOrEqual(closeHeight + 1);
      await expectInViewport(page, button);
      await expectUncovered(button);
    }
    const saveBox = (await save.boundingBox())!;
    const nextBox = (await next.boundingBox())!;
    expect(nextBox.x + nextBox.width).toBeLessThanOrEqual(saveBox.x + 0.5);

    await page.keyboard.press('Escape');
    await expect(dialog).toBeHidden();
  }
}

test('TX-29 quick add in English shows the shortcuts on the buttons, one line each, and no hint line at 1280x672 and 960x640 (TST-018)', async ({ page }) => {
  await quickAddFooterShowsShortcutsOnButtons(page, 'English');
});

test('TX-29b quick add in Polish shows the shortcuts on the buttons, one line each, and no hint line at 1280x672 and 960x640 (TST-018)', async ({ page }) => {
  await quickAddFooterShowsShortcutsOnButtons(page, 'Polski');
});

test('MOD-04 Settings shows Exchange rates with the NBP toggle in the Modules card, not in CSV export (TST-019)', async ({ page }) => {
  await startWithAccount(page);
  await goTo(page, 'Settings');
  const card = (heading: string) => page.locator('section').filter({ has: page.getByRole('heading', { level: 2, name: heading, exact: true }) });
  const modules = card('Modules');
  const csvExport = card('Export to CSV');
  await expect(modules).toHaveCount(1);
  await expect(csvExport).toHaveCount(1);

  const ratesHeading = modules.getByRole('heading', { name: 'Exchange rates', exact: true });
  const nbpToggle = modules.getByRole('checkbox', { name: /Fetch NBP rates automatically on start/ });
  await expect(ratesHeading).toBeVisible();
  await expect(nbpToggle).toBeVisible();
  const modulesHeadingBox = (await modules.getByRole('heading', { name: 'Modules', exact: true }).boundingBox())!;
  const ratesHeadingBox = (await ratesHeading.boundingBox())!;
  const nbpToggleBox = (await nbpToggle.boundingBox())!;
  expect(ratesHeadingBox.y).toBeGreaterThan(modulesHeadingBox.y);
  expect(nbpToggleBox.y).toBeGreaterThan(ratesHeadingBox.y);

  await expect(csvExport.getByRole('heading', { name: 'Exchange rates' })).toHaveCount(0);
  await expect(csvExport.getByRole('checkbox', { name: /NBP/ })).toHaveCount(0);
  await expect(page.getByRole('heading', { name: 'Exchange rates', exact: true })).toHaveCount(1);
  await expect(page.getByRole('checkbox', { name: /NBP/ })).toHaveCount(1);
});

function kpiBar(page: Page) {
  return page.locator('header').filter({ has: page.locator('.kpi') });
}

async function measureKpiBar(page: Page) {
  await expect(kpiBar(page)).toBeVisible();
  return kpiBar(page).evaluate((header) => {
    const headerBox = header.getBoundingClientRect();
    const items = [...header.querySelectorAll('.month, .kpi')].map((element) => element.getBoundingClientRect());
    const centers = items.map((box) => box.top + box.height / 2);
    const values = [...header.querySelectorAll('.kpi .value')];
    const label = header.querySelector('.month .label')!;
    const range = document.createRange();
    range.selectNodeContents(label);
    const labelLines = new Set([...range.getClientRects()].filter((rect) => rect.width > 0).map((rect) => Math.round(rect.top)));
    return {
      height: headerBox.height,
      items: items.length,
      centerSpread: Math.max(...centers) - Math.min(...centers),
      outsideHeader: items.filter((box) => box.left < headerBox.left - 0.5 || box.right > headerBox.right + 0.5 || box.top < headerBox.top - 0.5 || box.bottom > headerBox.bottom + 0.5).length,
      outsideViewport: items.filter((box) => box.left < 0 || box.right > window.innerWidth + 0.5).length,
      clippedValues: values.filter((element) => element.scrollWidth > element.clientWidth + 1).length,
      headerOverflow: header.scrollWidth - header.clientWidth,
      pageOverflow: document.documentElement.scrollWidth - window.innerWidth,
      labelLines: labelLines.size,
    };
  });
}

async function addLongKpiValues(page: Page) {
  await createAccount(page, { name: 'Big', balance: '123456789' });
  await expect(page.getByRole('form', { name: 'New account' })).toBeHidden();
  await addTransaction(page, { kind: 'Income', amount: '9876543.21', category: 'Salary', description: 'Big income' });
  await addTransaction(page, { amount: '1234567.89', category: 'Food', description: 'Big expense' });
  await expect(kpi(page, 'Net worth')).toContainText('132,099,764');
  await expect(kpi(page, 'Income')).toContainText('9,876,543');
  await expect(kpi(page, 'Expenses')).toContainText('1,234,568');
  await expect(page.locator('header .kpi .name', { hasText: 'Net worth' }).locator('small')).not.toHaveText(/^\D*0\D*$/);
}

test('KPI-06 at 1280x672 the KPI bar stays one row with a 9-digit net worth (TST-020)', async ({ page }) => {
  await startWithAccount(page);
  await expect(page.getByRole('status')).toHaveCount(0);
  await page.setViewportSize({ width: 1280, height: 672 });
  const short = await measureKpiBar(page);
  test.info().annotations.push({ type: 'short values', description: JSON.stringify(short) });
  expect(short.items).toBeGreaterThan(1);
  expect(short.centerSpread).toBeLessThanOrEqual(4);

  await addLongKpiValues(page);
  const long = await measureKpiBar(page);
  test.info().annotations.push({ type: 'long values', description: JSON.stringify(long) });
  expect(long.items).toBe(short.items);
  expect(long.centerSpread).toBeLessThanOrEqual(4);
  expect(long.height).toBeLessThanOrEqual(short.height + 2);
  expect(long.outsideHeader).toBe(0);
  expect(long.clippedValues).toBe(0);
  expect(long.headerOverflow).toBeLessThanOrEqual(1);
  expect(long.pageOverflow).toBeLessThanOrEqual(0);
  expect(long.labelLines).toBe(1);
});

test('KPI-07 at 960x640 the KPI bar with a 9-digit net worth does not overflow or cut anything off (TST-020)', async ({ page }) => {
  await startWithAccount(page);
  await addLongKpiValues(page);
  await page.setViewportSize({ width: 960, height: 640 });
  const long = await measureKpiBar(page);
  test.info().annotations.push({ type: 'long values', description: JSON.stringify(long) });
  expect(long.items).toBeGreaterThan(1);
  expect(long.pageOverflow).toBeLessThanOrEqual(0);
  expect(long.headerOverflow).toBeLessThanOrEqual(1);
  expect(long.outsideHeader).toBe(0);
  expect(long.outsideViewport).toBe(0);
  expect(long.clippedValues).toBe(0);
  expect(long.labelLines).toBe(1);
});
