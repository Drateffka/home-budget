import { copyFileSync, mkdirSync, readdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { test, expect } from './fixtures';
import type { App } from './fixtures';
import type { Page } from '@playwright/test';
import { addTransaction, createAccount, firstOfMonth, goTo, kpi, openProfileAfterRestart, profileFolder, quickAdd, startApp, startWithAccount } from './helpers';

async function setPlan(page: Page, category: string, value: string) {
  const field = page.getByLabel(`Plan: ${category}`, { exact: true });
  await field.fill(value);
  await field.press('Tab');
  await expect(field).toHaveValue(value === '' ? '' : `${value}.00`);
}

async function previousMonth(page: Page) {
  const title = await page.getByRole('heading', { level: 1 }).innerText();
  await page.getByRole('button', { name: 'Previous month', exact: true }).click();
  await expect(page.getByRole('heading', { level: 1 })).not.toHaveText(title);
}

async function nextMonth(page: Page) {
  const title = await page.getByRole('heading', { level: 1 }).innerText();
  await page.getByRole('button', { name: 'Next month', exact: true }).click();
  await expect(page.getByRole('heading', { level: 1 })).not.toHaveText(title);
}

function answerDialogs(page: Page) {
  const state = { accept: true, messages: [] as string[] };
  page.on('dialog', (dialog) => {
    state.messages.push(dialog.message());
    void (state.accept ? dialog.accept() : dialog.dismiss());
  });
  return state;
}


test('CAT-07 merge moves transactions and archives the source', async ({ page }) => {
  await startWithAccount(page);
  await addTransaction(page, { amount: '10', category: 'Gifts', description: 'Flowers' });
  await goTo(page, 'Settings');
  page.once('dialog', (d) => d.accept());
  await page.getByLabel('Merge into… Gifts').selectOption({ label: 'Other' });
  await expect(page.locator('.cat.archived', { hasText: 'Gifts' })).toBeVisible();
  await goTo(page, 'Month');
  await expect(page.getByRole('button', { name: /Flowers/ })).toContainText('Other');
});

test('CAT-06 a category with only a budget plan offers archive and merge, not delete (TST-006)', async ({ page }) => {
  await startWithAccount(page);
  await goTo(page, 'Budget');
  await setPlan(page, 'Gifts', '100');
  await goTo(page, 'Settings');
  const row = page.locator('.cat', { has: page.locator('.name', { hasText: /^Gifts$/ }) });
  await expect(row).toBeVisible();
  await expect(row.locator('.usage')).toHaveText('0 lines · plan');
  await expect(page.getByRole('button', { name: 'Delete: Gifts', exact: true })).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Archive: Gifts', exact: true })).toBeVisible();
  await expect(page.getByLabel('Merge into… Gifts', { exact: true })).toBeVisible();
  await page.getByRole('button', { name: 'Archive: Gifts', exact: true }).click();
  await expect(page.locator('.cat.archived', { hasText: 'Gifts' })).toBeVisible();
  await expect(page.getByRole('alert')).toHaveCount(0);
});

test('BUD-03 copy when the previous month has no plan keeps the current plan and says so (TST-008)', async ({ page }) => {
  await startWithAccount(page);
  await goTo(page, 'Budget');
  await setPlan(page, 'Food', '500');
  const dialogs = answerDialogs(page);
  await page.getByRole('button', { name: 'Copy plan from previous month' }).click();
  await expect(page.getByRole('status').filter({ hasText: 'Previous month has no plan' })).toBeVisible();
  await expect(page.getByLabel('Plan: Food', { exact: true })).toHaveValue('500.00');
  expect(dialogs.messages).toEqual([]);
});

test('BUD-03b copy asks before replacing an existing plan; Cancel keeps it, OK replaces it (TST-008)', async ({ page }) => {
  await startWithAccount(page);
  await goTo(page, 'Budget');
  await previousMonth(page);
  await setPlan(page, 'Food', '300');
  await nextMonth(page);
  const dialogs = answerDialogs(page);
  const copied = page.getByRole('status').filter({ hasText: /Plan copied from the previous month/ });
  await page.getByRole('button', { name: 'Copy plan from previous month' }).click();
  await expect(page.getByLabel('Plan: Food', { exact: true })).toHaveValue('300.00');
  await expect(copied).toBeVisible();
  expect(dialogs.messages).toEqual([]);
  await setPlan(page, 'Food', '500');
  dialogs.accept = false;
  await page.getByRole('button', { name: 'Copy plan from previous month' }).click();
  await expect.poll(() => dialogs.messages.length).toBe(1);
  await expect(page.getByLabel('Plan: Food', { exact: true })).toHaveValue('500.00');
  await expect(copied).toHaveCount(0);
  dialogs.accept = true;
  await page.getByRole('button', { name: 'Copy plan from previous month' }).click();
  await expect.poll(() => dialogs.messages.length).toBe(2);
  await expect(page.getByLabel('Plan: Food', { exact: true })).toHaveValue('300.00');
  await expect(copied).toBeVisible();
});

test('BUD-03c copy replaces the current plan, it does not merge (TST-008)', async ({ page }) => {
  await startWithAccount(page);
  await goTo(page, 'Budget');
  await previousMonth(page);
  await setPlan(page, 'Food', '300');
  await nextMonth(page);
  await setPlan(page, 'Food', '500');
  await setPlan(page, 'Gifts', '100');
  const dialogs = answerDialogs(page);
  await page.getByRole('button', { name: 'Copy plan from previous month' }).click();
  await expect(page.getByLabel('Plan: Food', { exact: true })).toHaveValue('300.00');
  await expect(page.getByLabel('Plan: Gifts', { exact: true })).toHaveValue('');
  expect(dialogs.messages).toHaveLength(1);
  expect(dialogs.messages[0]).toMatch(/^Replace the plan for .+ with the plan from .+\?$/);
  expect(dialogs.messages[0]).not.toMatch(/\badd\b/i);
});

test('BUD-04b set from averages asks only when the month already has a plan (TST-008)', async ({ page }) => {
  await startWithAccount(page);
  await addTransaction(page, { amount: '300', category: 'Food', description: 'Groceries', date: firstOfMonth(1) });
  await goTo(page, 'Budget');
  const food = page.getByLabel('Plan: Food', { exact: true });
  await expect(food).toHaveValue('');
  const dialogs = answerDialogs(page);
  await page.getByRole('button', { name: 'Set from averages' }).click();
  await expect(food).not.toHaveValue('');
  expect(dialogs.messages).toEqual([]);
  const average = await food.inputValue();
  await setPlan(page, 'Food', '999');
  dialogs.accept = false;
  await page.getByRole('button', { name: 'Set from averages' }).click();
  await expect.poll(() => dialogs.messages.length).toBe(1);
  await expect(food).toHaveValue('999.00');
  dialogs.accept = true;
  await page.getByRole('button', { name: 'Set from averages' }).click();
  await expect.poll(() => dialogs.messages.length).toBe(2);
  await expect(food).toHaveValue(average);
  expect(dialogs.messages[0]).toMatch(/^Replace the plan for .+ with values from the averages\?$/);
});

test('ACC-06 changing a rate does not change history', async ({ page }) => {
  await startApp(page);
  await createAccount(page, { name: 'Revolut', currency: 'EUR' });
  await page.getByLabel('EUR rate: PLN per 1 EUR').fill('4');
  await page.locator('.rate-row').getByRole('button', { name: 'Save' }).click();
  await addTransaction(page, { amount: '10', category: 'Food', description: 'Cafe' });
  await expect(kpi(page, 'Expenses')).toContainText('40');
  await page.getByLabel('EUR rate: PLN per 1 EUR').fill('5');
  await page.locator('.rate-row').getByRole('button', { name: 'Save' }).click();
  await goTo(page, 'Month');
  await expect(kpi(page, 'Expenses')).toContainText('40');
});

test('DAT-05 editing only the description keeps the stored rate (TST-005)', async ({ page }) => {
  await startApp(page);
  await createAccount(page, { name: 'Revolut', currency: 'EUR' });
  await page.getByLabel('EUR rate: PLN per 1 EUR').fill('4');
  await page.locator('.rate-row').getByRole('button', { name: 'Save' }).click();
  await addTransaction(page, { amount: '10', category: 'Food', description: 'Cafe' });
  await page.getByLabel('EUR rate: PLN per 1 EUR').fill('5');
  await page.locator('.rate-row').getByRole('button', { name: 'Save' }).click();
  await goTo(page, 'Month');
  await page.getByRole('button', { name: /Cafe/ }).click();
  await quickAdd(page).getByLabel('Description').fill('Cafe Nero');
  await quickAdd(page).getByRole('button', { name: 'Save', exact: true }).click();
  await expect(quickAdd(page)).toBeHidden();
  await expect(kpi(page, 'Expenses')).toContainText('40');
});

test('BAK-01 BAK-03 BAK-04 daily backup, manual backup and restore', async ({ app }) => {
  await startWithAccount(app.page);
  await app.restart();
  await openProfileAfterRestart(app);
  const page = app.page;
  await goTo(page, 'Settings');
  await expect(page.locator('.backup')).toHaveCount(1);
  await app.restart();
  await openProfileAfterRestart(app);
  await goTo(app.page, 'Settings');
  await expect(app.page.locator('.backup')).toHaveCount(1);
  await addTransaction(app.page, { amount: '77', category: 'Food', description: 'After backup' });
  app.page.once('dialog', (d) => d.accept());
  await app.page.locator('.backup').last().getByRole('button', { name: 'Restore' }).click();
  await expect(app.page.getByText(/restored/)).toBeVisible();
  await expect(app.page.locator('.backup', { hasText: 'before-restore' })).toHaveCount(1);
  await goTo(app.page, 'Month');
  await expect(app.page.getByRole('button', { name: /After backup/ })).toHaveCount(0);
  await goTo(app.page, 'Settings');
  await app.page.getByRole('button', { name: 'Back up now' }).click();
  await expect(app.page.getByText(/Backup saved/)).toBeVisible();
  await expect(app.page.locator('.backup')).toHaveCount(3);
});

test('EXP-01 EXP-04 EXP-06 CSV export in English', async ({ app }) => {
  await startWithAccount(app.page);
  const page = app.page;
  await page.getByRole('navigation').getByRole('button', { name: /Add/ }).click();
  const dialog = quickAdd(page);
  await dialog.getByLabel('Amount').fill('100');
  await dialog.getByRole('button', { name: 'Food', exact: true }).click();
  await dialog.getByLabel('Description').fill('Shop; "big"');
  await dialog.getByRole('button', { name: 'Split into lines' }).click();
  await dialog.getByLabel('Line 1 amount').fill('60');
  await dialog.getByLabel('Line 2 category').selectOption({ label: 'Bills' });
  await dialog.getByLabel('Line 2 amount').fill('40');
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog).toBeHidden();
  await addTransaction(page, { kind: 'Income', amount: '1000', category: 'Salary', description: 'Pay' });
  await goTo(page, 'Settings');
  await page.getByRole('button', { name: 'Export to CSV', exact: true }).click();
  await expect(page.getByText(/File saved/)).toBeVisible();
  const folder = profileFolder(app, 'export');
  const file = readdirSync(folder).find((name) => name.endsWith('.csv'))!;
  const text = readFileSync(`${folder}/${file}`, 'utf-8');
  expect(text.charCodeAt(0)).toBe(0xfeff);
  const lines = text.slice(1).trim().split('\r\n');
  expect(lines[0]).toBe('Date,Kind,Description,Account,Target account,Category,Amount,Currency,Target amount,Target currency,Amount in base currency');
  expect(lines.filter((l) => l.includes('"Shop; ""big"""'))).toHaveLength(2);
  expect(lines.some((l) => l.includes(',Food,-60.00,PLN,'))).toBe(true);
  expect(lines.some((l) => l.includes(',Bills,-40.00,PLN,'))).toBe(true);
  expect(lines.some((l) => l.includes(',Salary,1000.00,PLN,'))).toBe(true);
});

function backupFolderGroup(page: Page) {
  return page.getByRole('group', { name: 'Backup folder' });
}

function appBackups(dir: string) {
  return readdirSync(dir).filter((name) => /^backup-\d{4}-\d{2}-\d{2}-\d{6}(-[a-z-]+)?\.db$/.test(name)).sort();
}

function sizes(dir: string) {
  return Object.fromEntries(readdirSync(dir).map((name) => [name, statSync(join(dir, name)).size]));
}

function escapeRegExp(text: string) {
  return text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
}

async function startWithBackupsAndDialogPath(app: App, dialogPath: string) {
  await startWithAccount(app.page);
  await goTo(app.page, 'Settings');
  await app.page.getByRole('button', { name: 'Back up now' }).click();
  await expect(app.page.locator('.backup')).toHaveCount(1);
  app.env.BBB_E2E_DIALOG_PATH = dialogPath;
  await app.restart();
  await openProfileAfterRestart(app);
  await goTo(app.page, 'Settings');
}

test('BAK-10 backup folder: default path, change with copy, back up and restore there, back to default (BBB-029)', async ({ app }) => {
  const custom = app.file('OneDrive', 'Budget backups');
  await startWithBackupsAndDialogPath(app, custom);
  const page = app.page;
  const defaultDir = profileFolder(app, 'backups');
  const group = backupFolderGroup(page);
  const shownPath = page.getByTestId('backup-folder-path');
  await expect(shownPath).toHaveText(defaultDir);
  await expect(group).toContainText('Backup folder (default)');
  await expect(group.getByRole('button', { name: 'Use default folder' })).toHaveCount(0);
  const copy = group.getByRole('checkbox', { name: 'Copy existing backups to the new folder' });
  await expect(copy).toBeChecked();
  const originals = appBackups(defaultDir);
  expect(originals.length).toBeGreaterThan(0);
  const originalSizes = sizes(defaultDir);
  await expect(page.locator('.backup')).toHaveCount(originals.length);

  await group.getByRole('button', { name: 'Change folder…' }).click();
  await expect(page.getByRole('status').filter({ hasText: `Backups will be saved in: ${custom}. Copied ${originals.length} existing backups.` })).toBeVisible();
  await expect(shownPath).toHaveText(custom);
  await expect(group).not.toContainText('(default)');
  await expect(group.getByRole('button', { name: 'Use default folder' })).toBeVisible();
  expect(appBackups(custom)).toEqual(originals);
  expect(sizes(defaultDir)).toEqual(originalSizes);
  await expect(page.locator('.backup')).toHaveCount(originals.length);

  await addTransaction(page, { amount: '77', category: 'Food', description: 'After backup' });
  await page.getByRole('button', { name: 'Back up now' }).click();
  await expect(page.getByRole('status').filter({ hasText: new RegExp(`Backup saved: ${escapeRegExp(custom)}\\\\backup-\\d{4}-\\d{2}-\\d{2}-\\d{6}\\.db`) })).toBeVisible();
  await expect(page.locator('.backup')).toHaveCount(originals.length + 1);
  expect(appBackups(custom)).toHaveLength(originals.length + 1);
  expect(sizes(defaultDir)).toEqual(originalSizes);

  await copy.uncheck();
  await group.getByRole('button', { name: 'Use default folder' }).click();
  const toDefault = page.getByRole('status').filter({ hasText: `Backups will be saved in: ${defaultDir}` });
  await expect(toDefault).toBeVisible();
  await expect(toDefault).not.toContainText('Copied');
  await expect(shownPath).toHaveText(defaultDir);
  await expect(group).toContainText('Backup folder (default)');
  await expect(group.getByRole('button', { name: 'Use default folder' })).toHaveCount(0);
  expect(sizes(defaultDir)).toEqual(originalSizes);
  expect(appBackups(custom)).toHaveLength(originals.length + 1);
  await expect(page.locator('.backup')).toHaveCount(originals.length);

  await group.getByRole('button', { name: 'Change folder…' }).click();
  await expect(shownPath).toHaveText(custom);
  await expect(page.locator('.backup')).toHaveCount(originals.length + 1);
  page.once('dialog', (d) => d.accept());
  await page.locator('.backup', { hasText: originals[originals.length - 1] }).getByRole('button', { name: 'Restore' }).click();
  await expect(page.getByRole('status').filter({ hasText: `Backup ${originals[originals.length - 1]} restored.` })).toBeVisible();
  expect(appBackups(custom).filter((name) => name.endsWith('-before-restore.db'))).toHaveLength(1);
  expect(sizes(defaultDir)).toEqual(originalSizes);
  await goTo(page, 'Month');
  await expect(page.getByRole('button', { name: /After backup/ })).toHaveCount(0);
});

test('BAK-11 an unwritable backup folder shows an error and keeps the current folder (BBB-029)', async ({ app }) => {
  const blocker = app.file('blocker');
  writeFileSync(blocker, 'not a folder');
  await startWithBackupsAndDialogPath(app, join(blocker, 'backups'));
  const page = app.page;
  const defaultDir = profileFolder(app, 'backups');
  const group = backupFolderGroup(page);
  await expect(page.getByTestId('backup-folder-path')).toHaveText(defaultDir);
  const before = appBackups(defaultDir);
  await group.getByRole('button', { name: 'Change folder…' }).click();
  const error = page.getByRole('alert').filter({ hasText: 'Cannot save files in this folder. Choose another one.' });
  await expect(error).toBeVisible();
  await expect(page.getByRole('status').filter({ hasText: 'Backups will be saved in' })).toHaveCount(0);
  await expect(page.getByTestId('backup-folder-path')).toHaveText(defaultDir);
  await expect(group).toContainText('Backup folder (default)');
  await expect(group.getByRole('button', { name: 'Use default folder' })).toHaveCount(0);
  await page.getByRole('button', { name: 'Back up now' }).click();
  await expect(page.locator('.backup')).toHaveCount(before.length + 1);
  expect(appBackups(defaultDir)).toHaveLength(before.length + 1);
  await app.restart();
  await openProfileAfterRestart(app);
  await goTo(app.page, 'Settings');
  await expect(app.page.getByTestId('backup-folder-path')).toHaveText(defaultDir);
});

test('BAK-12 a custom backup folder lists and prunes only the app backups, other files stay (BBB-029)', async ({ app }) => {
  const custom = app.file('Shared');
  mkdirSync(custom, { recursive: true });
  await startWithBackupsAndDialogPath(app, custom);
  const page = app.page;
  const defaultDir = profileFolder(app, 'backups');
  const sample = join(defaultDir, appBackups(defaultDir)[0]);
  const foreign = ['notes.txt', 'photo.db', 'backup-manual.db', 'backup-2020-01-01.db', 'old-backup-2020-01-01-000000.db'];
  for (const name of foreign) copyFileSync(sample, join(custom, name));
  writeFileSync(join(custom, 'notes.txt'), 'keep me');
  const fakes = Array.from({ length: 30 }, (_, i) => `backup-2020-01-01-0000${String(i).padStart(2, '0')}.db`);
  for (const name of fakes) copyFileSync(sample, join(custom, name));
  const foreignSizes = Object.fromEntries(foreign.map((name) => [name, statSync(join(custom, name)).size]));
  const copied = appBackups(defaultDir);

  await backupFolderGroup(page).getByRole('button', { name: 'Change folder…' }).click();
  await expect(page.getByTestId('backup-folder-path')).toHaveText(custom);
  await page.getByRole('button', { name: 'Back up now' }).click();
  await expect(page.getByRole('status').filter({ hasText: new RegExp(`Backup saved: ${escapeRegExp(custom)}\\\\backup-`) })).toBeVisible();

  const kept = appBackups(custom);
  expect(kept).toHaveLength(30);
  for (const name of copied) expect(kept).toContain(name);
  const removedFakes = fakes.filter((name) => !kept.includes(name));
  expect(removedFakes).toEqual(fakes.slice(0, removedFakes.length));
  expect(removedFakes.length).toBe(copied.length + 1);
  for (const name of foreign) expect(statSync(join(custom, name)).size).toBe(foreignSizes[name]);
  expect(readFileSync(join(custom, 'notes.txt'), 'utf-8')).toBe('keep me');

  const showAll = page.getByRole('button', { name: /^Show all/ });
  if (await showAll.count()) await showAll.click();
  await expect(page.locator('.backup')).toHaveCount(30);
  for (const name of foreign) await expect(page.locator('.backup', { hasText: name })).toHaveCount(0);
});
