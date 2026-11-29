import { readFileSync } from 'node:fs';
import { DatabaseSync } from 'node:sqlite';
import type { Page } from '@playwright/test';
import { test, expect } from './fixtures';
import type { App } from './fixtures';
import { goTo, openFinanceSettings, lastProfile, openProfileAfterRestart, startApp, startWithAccount } from './helpers';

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
    otherTitles: headers.filter((i) => i !== start).map((i) => lines[i].trim()),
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
  for (const name of ['Dashboard', 'Transactions', 'Budget', 'Accounts & rates', 'Import', 'Settings']) {
    await expect(nav.getByRole('link', { name, exact: true })).toBeVisible();
  }
  await expect(nav.getByRole('link')).toHaveCount(6);
  await openFinanceSettings(page);
  for (const name of ['Housing', 'Bills', 'Food', 'Other']) await expect(page.locator('.cat .name', { hasText: new RegExp(`^${name}$`) })).toBeVisible();
  await page.getByRole('tab', { name: 'Income' }).click();
  for (const name of ['Salary', 'Interest', 'Refunds', 'Other income']) await expect(page.locator('.cat .name', { hasText: new RegExp(`^${name}$`) })).toBeVisible();
});

test('GEN-03 Polish start seeds Polish categories', async ({ page }) => {
  await startApp(page, 'Polski');
  await openFinanceSettings(page, 'Polski');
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
  await expect(panel.getByRole('heading', { name: entry.title, exact: true })).toBeVisible();
  await expect(panel.locator(':scope > ul > li')).toHaveCount(entry.bullets.length);
  await expect(panel.locator(':scope > ul > li').first()).toContainText(entry.bullets[0]);
  for (const other of entry.otherTitles) await expect(panel.getByText(other, { exact: true })).toHaveCount(0);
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
