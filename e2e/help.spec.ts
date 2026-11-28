import { readFileSync } from 'node:fs';
import { DatabaseSync } from 'node:sqlite';
import type { Locator, Page } from '@playwright/test';
import { test, expect } from './fixtures';
import type { App } from './fixtures';
import { goTo, lastProfile, openProfile, openProfileAfterRestart, pickerHeading, quickAdd, skipOnboarding, startWithAccount } from './helpers';

type Language = 'English' | 'Polski';

const appVersion: string = JSON.parse(readFileSync('package.json', 'utf-8')).version;

const texts = {
  English: {
    help: 'Help',
    news: "What's new",
    tour: 'Tour',
    back: 'Back',
    next: 'Next',
    close: 'Close',
    hasNews: 'New in this version',
    settings: 'Settings',
    history: 'docs/version-history-en.txt',
  },
  Polski: {
    help: 'Pomoc',
    news: 'Co nowego',
    tour: 'Przewodnik',
    back: 'Wstecz',
    next: 'Dalej',
    close: 'Zamknij',
    hasNews: 'Nowości w tej wersji',
    settings: 'Ustawienia',
    history: 'docs/version-history.txt',
  },
};

const tourTitles = [/quick add/i, /month/i, /budget/i, /dashboard/i, /accounts (&|and) rates/i, /settings and backups/i];

function helpButton(page: Page, language: Language = 'English') {
  return page.getByRole('navigation').getByRole('button', { name: texts[language].help, exact: true });
}

function helpDialog(page: Page, language: Language = 'English') {
  return page.getByRole('dialog', { name: texts[language].help, exact: true });
}

function newsDot(page: Page, language: Language = 'English') {
  return helpButton(page, language).locator('.dot');
}

function tab(page: Page, name: string) {
  return page.getByRole('tab', { name, exact: true });
}

function headerClose(page: Page, language: Language = 'English') {
  return helpDialog(page, language).locator('.head').getByRole('button', { name: texts[language].close, exact: true });
}

function footerButton(page: Page, name: string, language: Language = 'English') {
  return helpDialog(page, language).locator('.foot').getByRole('button', { name, exact: true });
}

async function openHelp(page: Page, language: Language = 'English') {
  await helpButton(page, language).click();
  await expect(helpDialog(page, language)).toBeVisible();
}

async function switchLanguage(page: Page, language: Language) {
  await goTo(page, 'Settings');
  await page.getByRole('combobox', { name: /^Language/ }).selectOption({ label: language });
  await expect(page.getByRole('navigation').getByRole('link', { name: texts[language].settings, exact: true })).toBeVisible();
}

interface HistoryEntry {
  title: string;
  headings: string[];
  bullets: string[];
  nested: string[];
  otherTitles: string[];
}

function historyEntry(file: string, version: string): HistoryEntry {
  const lines = readFileSync(file, 'utf-8').replace(/\r/g, '').split('\n');
  const isRule = (line: string | undefined) => line !== undefined && /^-{3,}\s*$/.test(line);
  const versionPattern = new RegExp(`(^|\\s)${version.replace(/\./g, '\\.')}(\\s|$)`);
  const headers = lines.map((line, i) => (isRule(lines[i + 1]) ? i : -1)).filter((i) => i >= 0);
  const start = headers.find((i) => versionPattern.test(lines[i]));
  if (start === undefined) throw new Error(`${file} has no entry for version ${version}`);
  const end = headers.find((i) => i > start) ?? lines.length;
  const body = lines.slice(start + 2, end);
  return {
    title: lines[start].trim(),
    headings: body.filter((line) => line.trim() && !/^\s*- /.test(line)).map((line) => line.trim()),
    bullets: body.filter((line) => /^- /.test(line)).map((line) => line.slice(2).trim()),
    nested: body.filter((line) => /^\s+- /.test(line)).map((line) => line.trim().slice(2).trim()),
    otherTitles: headers.filter((i) => i !== start).map((i) => lines[i].trim()),
  };
}

async function expectNewsEntry(page: Page, language: Language) {
  const entry = historyEntry(texts[language].history, appVersion);
  const dialog = helpDialog(page, language);
  await expect(tab(page, texts[language].news)).toHaveAttribute('aria-selected', 'true');
  const panel = dialog.getByRole('tabpanel', { name: texts[language].news });
  await expect(panel).toBeVisible();
  await expect(panel.getByRole('heading', { name: entry.title, exact: true })).toBeVisible();
  for (const heading of entry.headings) await expect(panel.getByText(heading, { exact: true })).toBeVisible();
  await expect(panel.locator(':scope > ul > li')).toHaveCount(entry.bullets.length);
  await expect(panel.locator('li li')).toHaveCount(entry.nested.length);
  await expect(panel.locator(':scope > ul > li').first()).toContainText(entry.bullets[0]);
  await expect(panel.locator(':scope > ul > li').last()).toContainText(entry.bullets.at(-1)!);
  for (const nested of entry.nested) await expect(panel.locator('li li', { hasText: nested })).toHaveCount(1);
  for (const other of entry.otherTitles) await expect(panel.getByText(other, { exact: true })).toHaveCount(0);
  return entry;
}

function profileDatabase(app: App) {
  return app.file('profiles', lastProfile(app).id, 'budget.db');
}

function readHelpSeen(app: App) {
  const db = new DatabaseSync(profileDatabase(app));
  try {
    const row = db.prepare("SELECT value FROM settings WHERE key = 'help_seen_version'").get() as { value: string } | undefined;
    return row?.value;
  } finally {
    db.close();
  }
}

async function simulateUpgrade(app: App, seen: string | null) {
  await app.close();
  expect(readHelpSeen(app)).toBe(appVersion);
  const db = new DatabaseSync(profileDatabase(app));
  try {
    if (seen === null) db.prepare("DELETE FROM settings WHERE key = 'help_seen_version'").run();
    else db.prepare("UPDATE settings SET value = ? WHERE key = 'help_seen_version'").run(seen);
  } finally {
    db.close();
  }
  expect(readHelpSeen(app)).toBe(seen ?? undefined);
  await app.launch();
  await openProfileAfterRestart(app);
}

async function addProfile(page: Page, name: string) {
  await page.getByRole('button', { name: 'Add profile', exact: true }).click();
  const form = page.getByRole('form', { name: 'New profile' });
  await form.getByLabel('Profile name').fill(name);
  await form.getByRole('radio', { name: 'English', exact: true }).click();
  await form.getByRole('button', { name: 'Create profile' }).click();
  await expect(form).toBeHidden();
  await skipOnboarding(page);
  const accountForm = page.getByRole('form', { name: 'New account' });
  if (await accountForm.isVisible()) {
    await accountForm.getByRole('button', { name: 'Cancel', exact: true }).click();
    await expect(accountForm).toBeHidden();
  }
}

async function switchProfile(page: Page) {
  await page.getByRole('navigation').getByRole('button', { name: 'Switch profile' }).click();
  await expect(pickerHeading(page)).toBeVisible();
}

async function expectNoNews(page: Page) {
  await expect(helpButton(page)).toBeVisible();
  await expect(newsDot(page)).toHaveCount(0);
  await expect(helpButton(page)).toHaveAccessibleDescription('');
}

async function expectInViewport(page: Page, locator: Locator) {
  const viewport = await page.evaluate(() => ({ width: window.innerWidth, height: window.innerHeight }));
  const box = (await locator.boundingBox())!;
  expect(box.x).toBeGreaterThanOrEqual(0);
  expect(box.y).toBeGreaterThanOrEqual(0);
  expect(box.x + box.width).toBeLessThanOrEqual(viewport.width);
  expect(box.y + box.height).toBeLessThanOrEqual(viewport.height);
}

async function expectInside(inner: Locator, outer: Locator) {
  const container = (await outer.elementHandle())!;
  const [a, b] = await inner.evaluate((element, other) => {
    const box = (rect: DOMRect) => ({ x: rect.left, y: rect.top, width: rect.width, height: rect.height });
    return [box(element.getBoundingClientRect()), box((other as Element).getBoundingClientRect())];
  }, container);
  await container.dispose();
  expect(a.x).toBeGreaterThanOrEqual(b.x - 0.5);
  expect(a.y).toBeGreaterThanOrEqual(b.y - 0.5);
  expect(a.x + a.width).toBeLessThanOrEqual(b.x + b.width + 0.5);
  expect(a.y + a.height).toBeLessThanOrEqual(b.y + b.height + 0.5);
}

async function expectUncovered(locator: Locator) {
  const onTop = await locator.evaluate((element) => {
    const box = element.getBoundingClientRect();
    const hit = document.elementFromPoint(box.left + box.width / 2, box.top + box.height / 2);
    return hit !== null && (hit === element || element.contains(hit));
  });
  expect(onTop).toBe(true);
}

test('HELP-01 the Help button opens the help dialog only on demand; a new profile has no news dot', async ({ app }) => {
  const page = app.page;
  await startWithAccount(page);
  await expect(helpDialog(page)).toHaveCount(0);
  await expectNoNews(page);
  await app.restart();
  await openProfileAfterRestart(app);
  await expect(app.page.getByRole('navigation')).toBeVisible();
  await expect(app.page.getByRole('dialog')).toHaveCount(0);
  await expectNoNews(app.page);
  await openHelp(app.page);
  await expect(helpDialog(app.page)).toHaveAttribute('aria-modal', 'true');
  await expect(helpDialog(app.page).getByRole('heading', { name: 'Help', exact: true })).toBeVisible();
  await expect(tab(app.page, "What's new")).toHaveAttribute('aria-selected', 'true');
  await expect(tab(app.page, 'Tour')).toHaveAttribute('aria-selected', 'false');
  await expect(tab(app.page, "What's new")).toBeFocused();
});

test("HELP-02 What's new shows the current version's entry from the English version history", async ({ page }) => {
  await startWithAccount(page);
  await openHelp(page);
  const entry = await expectNewsEntry(page, 'English');
  expect(entry.title).toContain(appVersion);
  expect(entry.headings).toContain('New features:');
});

test("HELP-02b after switching to Polish What's new shows the Polish version history and the tour is in Polish", async ({ page }) => {
  await startWithAccount(page);
  await switchLanguage(page, 'Polski');
  await expect(helpButton(page, 'Polski')).toBeVisible();
  await openHelp(page, 'Polski');
  const entry = await expectNewsEntry(page, 'Polski');
  expect(entry.headings).toContain('Nowe funkcje:');
  const english = historyEntry(texts.English.history, appVersion);
  await expect(helpDialog(page, 'Polski').getByText(english.title, { exact: true })).toHaveCount(0);
  await tab(page, 'Przewodnik').click();
  await expect(helpDialog(page, 'Polski').getByText('1 / 6', { exact: true })).toBeVisible();
  await expect(footerButton(page, 'Wstecz', 'Polski')).toBeDisabled();
  await expect(helpDialog(page, 'Polski').getByRole('heading', { name: 'Szybkie dodawanie' })).toBeVisible();
  for (let i = 1; i < 6; i++) await footerButton(page, 'Dalej', 'Polski').click();
  await expect(helpDialog(page, 'Polski').getByText('6 / 6', { exact: true })).toBeVisible();
  await footerButton(page, 'Zamknij', 'Polski').click();
  await expect(helpDialog(page, 'Polski')).toHaveCount(0);
  await expect(helpButton(page, 'Polski')).toBeFocused();
});

test('HELP-03 the tour has 6 steps with a drawing and a title; Back and Next browse it; the last step closes it; it restarts at step 1', async ({ page }) => {
  await startWithAccount(page);
  await openHelp(page);
  const dialog = helpDialog(page);
  await tab(page, 'Tour').click();
  await expect(tab(page, 'Tour')).toHaveAttribute('aria-selected', 'true');
  const panel = dialog.getByRole('tabpanel', { name: 'Tour' });
  const back = footerButton(page, 'Back');
  const next = footerButton(page, 'Next');
  const titles: string[] = [];
  for (let step = 1; step <= 6; step++) {
    await expect(dialog.getByText(`${step} / 6`, { exact: true })).toBeVisible();
    await expect(panel.locator('svg')).toHaveCount(1);
    await expect(panel.locator('svg')).toBeVisible();
    const title = panel.getByRole('heading');
    await expect(title).toHaveText(tourTitles[step - 1]);
    titles.push((await title.textContent())!.trim());
    await expect(panel.locator('p')).not.toHaveText('');
    if (step === 1) await expect(back).toBeDisabled();
    else await expect(back).toBeEnabled();
    if (step < 6) await next.click();
  }
  expect(new Set(titles).size).toBe(6);
  await expect(next).toHaveCount(0);
  const last = footerButton(page, 'Close');
  await expect(last).toBeVisible();
  await back.click();
  await expect(dialog.getByText('5 / 6', { exact: true })).toBeVisible();
  await expect(panel.getByRole('heading')).toHaveText(titles[4]);
  await back.click();
  await expect(dialog.getByText('4 / 6', { exact: true })).toBeVisible();
  await expect(panel.getByRole('heading')).toHaveText(titles[3]);
  await next.click();
  await next.click();
  await expect(dialog.getByText('6 / 6', { exact: true })).toBeVisible();
  await last.click();
  await expect(dialog).toHaveCount(0);
  await expect(helpButton(page)).toBeFocused();

  await openHelp(page);
  await expect(tab(page, "What's new")).toHaveAttribute('aria-selected', 'true');
  await tab(page, 'Tour').click();
  await next.click();
  await next.click();
  await expect(dialog.getByText('3 / 6', { exact: true })).toBeVisible();
  await headerClose(page).click();
  await openHelp(page);
  await tab(page, 'Tour').click();
  await expect(dialog.getByText('1 / 6', { exact: true })).toBeVisible();
  await expect(panel.getByRole('heading')).toHaveText(titles[0]);
  await expect(back).toBeDisabled();
});

test('HELP-04 Esc, the close button and a click on the scrim close the dialog and focus returns to the Help button', async ({ page }) => {
  await startWithAccount(page);
  const dialog = helpDialog(page);

  await openHelp(page);
  await page.keyboard.press('Escape');
  await expect(dialog).toHaveCount(0);
  await expect(helpButton(page)).toBeFocused();

  await openHelp(page);
  await tab(page, 'Tour').click();
  await footerButton(page, 'Next').click();
  await page.keyboard.press('Escape');
  await expect(dialog).toHaveCount(0);
  await expect(helpButton(page)).toBeFocused();

  await openHelp(page);
  await expect(headerClose(page)).toHaveAttribute('title', 'Esc');
  await headerClose(page).click();
  await expect(dialog).toHaveCount(0);
  await expect(helpButton(page)).toBeFocused();

  await openHelp(page);
  await dialog.getByRole('heading', { name: 'Help', exact: true }).click();
  await expect(dialog).toBeVisible();
  await page.mouse.click(5, 5);
  await expect(dialog).toHaveCount(0);
  await expect(helpButton(page)).toBeFocused();
});

test('HELP-05 Left and Right arrows switch between the What\'s new and Tour tabs', async ({ page }) => {
  await startWithAccount(page);
  await openHelp(page);
  await expect(tab(page, "What's new")).toBeFocused();
  await page.keyboard.press('ArrowRight');
  await expect(tab(page, 'Tour')).toHaveAttribute('aria-selected', 'true');
  await expect(tab(page, 'Tour')).toBeFocused();
  await expect(helpDialog(page).getByRole('tabpanel', { name: 'Tour' })).toBeVisible();
  await page.keyboard.press('ArrowLeft');
  await expect(tab(page, "What's new")).toHaveAttribute('aria-selected', 'true');
  await expect(tab(page, "What's new")).toBeFocused();
  await expect(helpDialog(page).getByRole('tabpanel', { name: "What's new" })).toBeVisible();
  await page.keyboard.press('ArrowLeft');
  await expect(tab(page, 'Tour')).toHaveAttribute('aria-selected', 'true');
});

test("HELP-06 a profile from 0.0.3 without help_seen_version shows the dot until What's new is opened, also after a restart and a profile switch", async ({ app }) => {
  test.slow();
  await startWithAccount(app.page);
  await expectNoNews(app.page);
  await simulateUpgrade(app, null);
  let page = app.page;
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expect(newsDot(page)).toBeVisible();
  await expect(helpButton(page)).toHaveAccessibleDescription('New in this version');
  await goTo(page, 'Month');
  await expect(newsDot(page)).toBeVisible();

  await openHelp(page);
  await expect(tab(page, "What's new")).toHaveAttribute('aria-selected', 'true');
  await expect(newsDot(page)).toHaveCount(0);
  await page.keyboard.press('Escape');
  await expectNoNews(page);

  await app.close();
  expect(readHelpSeen(app)).toBe(appVersion);
  await app.launch();
  await openProfileAfterRestart(app);
  page = app.page;
  await expectNoNews(page);

  await switchProfile(page);
  await addProfile(page, 'Second');
  await expectNoNews(page);
  await switchProfile(page);
  await openProfile(page, 'My budget');
  await expectNoNews(page);
});

test('HELP-06b a profile whose help_seen_version is an older version shows the dot until What\'s new is opened', async ({ app }) => {
  await startWithAccount(app.page);
  await simulateUpgrade(app, '0.0.2');
  const page = app.page;
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expect(newsDot(page)).toBeVisible();
  await expect(helpButton(page)).toHaveAccessibleDescription('New in this version');
  await openHelp(page);
  await expect(newsDot(page)).toHaveCount(0);
  await headerClose(page).click();
  await expectNoNews(page);
  await app.restart();
  await openProfileAfterRestart(app);
  await expectNoNews(app.page);
});

test('HELP-07 the N shortcut does not open quick add while help is open', async ({ page }) => {
  await startWithAccount(page);
  await openHelp(page);
  await page.keyboard.press('n');
  await page.keyboard.press('N');
  await expect(quickAdd(page)).toHaveCount(0);
  await expect(helpDialog(page)).toBeVisible();
  await tab(page, 'Tour').click();
  await footerButton(page, 'Next').focus();
  await page.keyboard.press('n');
  await expect(quickAdd(page)).toHaveCount(0);
  await expect(helpDialog(page).getByText('1 / 6', { exact: true })).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(helpDialog(page)).toHaveCount(0);
  await page.keyboard.press('n');
  await expect(quickAdd(page)).toBeVisible();
});

async function helpFitsSmallWindow(page: Page, language: Language) {
  await startWithAccount(page);
  if (language === 'Polski') await switchLanguage(page, 'Polski');
  const t = texts[language];
  await page.setViewportSize({ width: 960, height: 640 });
  const nav = page.getByRole('navigation');
  const settings = nav.getByRole('link', { name: t.settings, exact: true });
  for (const locator of [helpButton(page, language), settings]) {
    await expect(locator).toBeVisible();
    await expectInside(locator, nav);
    await expectInViewport(page, locator);
    await expectUncovered(locator);
  }

  await openHelp(page, language);
  const dialog = helpDialog(page, language);
  await expectInViewport(page, dialog);
  for (const locator of [dialog.getByRole('heading', { name: t.help, exact: true }), headerClose(page, language), tab(page, t.news), tab(page, t.tour)]) {
    await expectInViewport(page, locator);
    await expectInside(locator, dialog);
    await expectUncovered(locator);
  }
  const lastItem = dialog.getByRole('tabpanel', { name: t.news }).locator(':scope > ul > li').last();
  await lastItem.scrollIntoViewIfNeeded();
  await expect(lastItem).toBeInViewport();
  await expectInViewport(page, dialog);
  await expectInViewport(page, headerClose(page, language));

  await tab(page, t.tour).click();
  const panel = dialog.getByRole('tabpanel', { name: t.tour });
  for (let step = 1; step <= 6; step++) {
    await expect(dialog.getByText(`${step} / 6`, { exact: true })).toBeVisible();
    const action = footerButton(page, step < 6 ? t.next : t.close, language);
    for (const locator of [footerButton(page, t.back, language), action, dialog.getByText(`${step} / 6`, { exact: true }), headerClose(page, language)]) {
      await expectInViewport(page, locator);
      await expectInside(locator, dialog);
      await expectUncovered(locator);
    }
    await expect(panel.locator('svg')).toBeVisible();
    await panel.getByRole('heading').scrollIntoViewIfNeeded();
    await expect(panel.getByRole('heading')).toBeInViewport();
    await expectInViewport(page, dialog);
    if (step < 6) await action.click();
  }
  await footerButton(page, t.close, language).click();
  await expect(dialog).toHaveCount(0);
}

test('HELP-08 at 960x640 the Help button and Settings fit in the sidebar and the help dialog fits with its controls reachable', async ({ page }) => {
  await helpFitsSmallWindow(page, 'English');
});

test('HELP-08b in Polish at 960x640 the Help button and Settings fit in the sidebar and the help dialog fits with its controls reachable', async ({ page }) => {
  await helpFitsSmallWindow(page, 'Polski');
});
