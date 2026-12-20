import { readFileSync } from 'node:fs';
import { DatabaseSync } from 'node:sqlite';
import type { Page } from '@playwright/test';
import { test, expect } from './fixtures';
import type { App } from './fixtures';
import { financeSectionToggle, goTo, openFinanceSection, openFinanceSettings, lastProfile, openProfileAfterRestart, startApp, startWithAccount } from './helpers';

const appVersion: string = JSON.parse(readFileSync('package.json', 'utf-8')).version;

function helpButton(page: Page) {
  return page.getByRole('navigation').getByRole('button', { name: 'Help', exact: true });
}

function helpDialog(page: Page) {
  return page.getByRole('dialog', { name: 'Help', exact: true });
}

function newsDot(page: Page) {
  return helpButton(page).locator('.dot');
}

function newsTab(page: Page) {
  return page.getByRole('tab', { name: "What's new", exact: true });
}

async function openHelp(page: Page) {
  await helpButton(page).click();
  await expect(helpDialog(page)).toBeVisible();
}

async function expectNoNews(page: Page) {
  await expect(helpButton(page)).toBeVisible();
  await expect(newsDot(page)).toHaveCount(0);
  await expect(helpButton(page)).toHaveAccessibleDescription('');
}

interface HistoryEntry {
  title: string;
  bullets: string[];
  otherTitles: string[];
}

function historyEntry(file: string, version: string): HistoryEntry {
  const lines = readFileSync(file, 'utf-8').replace(/\r/g, '').split('\n');
  const isRule = (line: string | undefined) => line !== undefined && /^-{3,}\s*$/.test(line);
  const versionPattern = new RegExp(`(^|\\s)${version.replace(/\./g, '\\.')}(\\s|$)`);
  const headers = lines.map((_, i) => (isRule(lines[i + 1]) ? i : -1)).filter((i) => i >= 0);
  const start = headers.find((i) => versionPattern.test(lines[i]));
  if (start === undefined) throw new Error(`${file} has no entry for version ${version}`);
  const end = headers.find((i) => i > start) ?? lines.length;
  const body = lines.slice(start + 2, end);
  return {
    title: lines[start].trim(),
    bullets: body.filter((line) => /^- /.test(line)).map((line) => line.slice(2).trim()),
    otherTitles: headers.filter((i) => i !== start && lines[i].split(/\s+/).some((word) => /^\d+\.\d+\.\d+$/.test(word))).map((i) => lines[i].trim()),
  };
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

function removeHelpSeen(app: App) {
  const db = new DatabaseSync(profileDatabase(app));
  try {
    db.prepare("DELETE FROM settings WHERE key = 'help_seen_version'").run();
  } finally {
    db.close();
  }
}

test('GEN-02 English start seeds English categories, shows the version and the sidebar without modules, and lands on Accounts', async ({ page }) => {
  await startApp(page);
  await expect(page).toHaveURL(/\/accounts\/?$/);
  await expect(page.getByText('You have no accounts yet.')).toBeVisible();
  const nav = page.getByRole('navigation');
  await expect(nav.getByText(`version ${appVersion}`)).toBeVisible();
  for (const name of ['Summary', 'Transactions', 'Accounts & rates', 'Settings']) {
    await expect(nav.getByRole('link', { name, exact: true })).toBeVisible();
  }
  await expect(nav.getByRole('link')).toHaveCount(4);
  await openFinanceSettings(page);
  await expect(page.locator('.group-title')).toHaveText(['Categories', 'Transactions and import']);
  await expect
    .poll(() => page.locator('.panel-head button.toggle:not(.rest)').evaluateAll((buttons) => buttons.map((button) => [button.textContent?.trim(), button.getAttribute('aria-expanded')])))
    .toEqual([
      ['General categories', 'false'],
      ['Recurring transactions', 'false'],
      ['Import rules', 'false'],
      ['Old Excel file import', 'false'],
    ]);
  await expect(page.locator('.cat .name')).toHaveCount(0);
  await openFinanceSection(page, 'General categories');
  await expect(financeSectionToggle(page, 'Recurring transactions')).toHaveAttribute('aria-expanded', 'false');
  const generalCount = page.locator('#finance-general-count');
  await expect(generalCount).toHaveText(/^\d+ expenses · 5 income$/);
  await expect(financeSectionToggle(page, 'General categories')).toHaveAccessibleDescription((await generalCount.textContent()) ?? '');
  const expenseNames = await page.locator('#finance-general .cat .name').count();
  await expect(generalCount).toHaveText(`${expenseNames} expenses · 5 income`);
  for (const name of ['Housing', 'Bills', 'Food', 'Other']) await expect(page.locator('.cat .name', { hasText: new RegExp(`^${name}$`) })).toBeVisible();
  await page.getByRole('tab', { name: 'Income' }).click();
  for (const name of ['Salary', 'Interest', 'Dividends', 'Refunds', 'Other income']) await expect(page.locator('.cat .name', { hasText: new RegExp(`^${name}$`) })).toBeVisible();
});

test('GEN-03 Polish start seeds Polish categories', async ({ page }) => {
  await startApp(page, 'Polski');
  await openFinanceSettings(page, 'Polski');
  await openFinanceSection(page, 'Kategorie ogólne');
  await expect(page.locator('.cat .name', { hasText: /^Jedzenie$/ })).toBeVisible();
});

test("HELP-01 What's new shows the current version on demand; after an upgrade the news dot shows until it is opened", async ({ app }) => {
  let page = app.page;
  await startWithAccount(page);
  await expect(helpDialog(page)).toHaveCount(0);
  await expectNoNews(page);
  await openHelp(page);
  await expect(helpDialog(page)).toHaveAttribute('aria-modal', 'true');
  await expect(newsTab(page)).toHaveAttribute('aria-selected', 'true');
  await expect(newsTab(page)).toBeFocused();
  const entry = historyEntry('docs/version-history-en.txt', appVersion);
  expect(entry.title).toContain(appVersion);
  const panel = helpDialog(page).getByRole('tabpanel', { name: "What's new" });
  const sections = panel.locator(':scope > details');
  await expect(sections).toHaveCount(1 + entry.otherTitles.length);
  await expect(panel.locator(':scope > details[open]')).toHaveCount(1);
  const newest = panel.locator(':scope > details[open]');
  await expect(sections.first()).toHaveAttribute('open', '');
  await expect(newest.locator(':scope > summary').getByRole('heading', { level: 3, name: entry.title, exact: true })).toBeVisible();
  await expect(newest.locator(':scope > ul > li')).toHaveCount(entry.bullets.length);
  await expect(newest.locator(':scope > ul > li').first()).toContainText(entry.bullets[0]);
  expect(entry.otherTitles.length).toBeGreaterThan(0);
  for (const [i, other] of entry.otherTitles.entries()) {
    const older = sections.nth(i + 1);
    await expect(older.locator(':scope > summary').getByRole('heading', { level: 3, name: other, exact: true })).toBeVisible();
    await expect(older).not.toHaveAttribute('open');
    await expect(older.locator(':scope > ul > li').first()).toBeHidden();
  }
  const previous = sections.nth(1);
  await previous.locator(':scope > summary').focus();
  await page.keyboard.press('Enter');
  await expect(previous).toHaveAttribute('open', '');
  await expect(previous.locator(':scope > ul > li').first()).toBeVisible();
  await expect(panel.locator(':scope > details[open]')).toHaveCount(2);
  await page.setViewportSize({ width: 960, height: 640 });
  await expect
    .poll(async () => {
      const box = await helpDialog(page).boundingBox();
      return box !== null && box.x >= 0 && box.y >= 0 && box.x + box.width <= 960 && box.y + box.height <= 640;
    })
    .toBe(true);
  expect(await panel.evaluate((element) => element.scrollHeight > element.clientHeight)).toBe(true);
  await page.keyboard.press('Escape');
  await expect(helpDialog(page)).toHaveCount(0);

  await app.close();
  expect(readHelpSeen(app)).toBe(appVersion);
  removeHelpSeen(app);
  await app.launch();
  await openProfileAfterRestart(app);
  page = app.page;
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expect(newsDot(page)).toBeVisible();
  await expect(helpButton(page)).toHaveAccessibleDescription('New in this version');
  await openHelp(page);
  await expect(newsTab(page)).toHaveAttribute('aria-selected', 'true');
  await expect(newsDot(page)).toHaveCount(0);
  await page.keyboard.press('Escape');
  await expectNoNews(page);
  await app.close();
  expect(readHelpSeen(app)).toBe(appVersion);
});
