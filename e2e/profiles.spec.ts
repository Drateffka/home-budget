import { copyFileSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { test, expect } from './fixtures';
import type { App } from './fixtures';
import {
  addTransaction,
  createAccount,
  goTo,
  lastProfile,
  openProfile,
  openProfileAfterRestart,
  pickerHeading,
  profileFolder,
  profileTile,
  readRegistry,
  startWithAccount,
} from './helpers';

function sidebar(page: Page) {
  return page.getByRole('navigation');
}

async function switchProfile(page: Page) {
  await sidebar(page).getByRole('button', { name: /^(Switch profile|Zmień profil)$/ }).click();
  await expect(pickerHeading(page)).toBeVisible();
}

async function addProfile(page: Page, profile: { name: string; avatar: string; language: 'English' | 'Polski' }) {
  await page.getByRole('button', { name: /^(Add profile|Dodaj profil)$/ }).click();
  const dialog = page.getByRole('form', { name: /^(New profile|Nowy profil)$/ });
  await expect(dialog).toBeVisible();
  await dialog.getByLabel(/^(Profile name|Nazwa profilu)$/).fill(profile.name);
  await dialog.getByRole('radio', { name: profile.avatar, exact: true }).click();
  await dialog.getByRole('radio', { name: profile.language, exact: true }).click();
  await dialog.getByRole('button', { name: /^(Create profile|Utwórz profil)$/ }).click();
  await expect(dialog).toBeHidden();
  await expect(page.getByRole('form', { name: profile.language === 'English' ? 'New account' : 'Nowe konto' })).toBeVisible();
}

function files(folder: string) {
  return existsSync(folder) ? readdirSync(folder) : [];
}

test('PRF-01 first start creates the first profile with name, avatar and language', async ({ app }) => {
  const page = app.page;
  const name = page.getByLabel('Nazwa profilu');
  await page.getByRole('radio', { name: 'Polski' }).click();
  await expect(name).toHaveValue('Mój budżet');
  await page.getByRole('radio', { name: 'English' }).click();
  await expect(page.getByLabel('Profile name')).toHaveValue('My budget');
  await expect(page.getByRole('radio', { name: 'Odi, sage' })).toHaveAttribute('aria-checked', 'true');
  await page.getByLabel('Profile name').fill('Anna');
  await page.getByRole('radio', { name: 'Odi, plum' }).click();
  await page.getByRole('button', { name: "Let's go" }).click();
  await expect(page.getByRole('form', { name: 'New account' })).toBeVisible();
  await expect(sidebar(page).getByText('Anna', { exact: true })).toBeVisible();
  await expect(sidebar(page).getByRole('button', { name: 'Switch profile' })).toBeVisible();
  const registry = readRegistry(app);
  expect(registry.profiles).toHaveLength(1);
  expect(registry.profiles[0]).toMatchObject({ name: 'Anna', avatar: 'odi-plum' });
  expect(registry.profiles[0].id).toMatch(/^anna-[0-9a-z]{8}$/);
  expect(registry.last_profile).toBe(registry.profiles[0].id);
  expect(existsSync(app.file('profiles', registry.profiles[0].id, 'budget.db'))).toBe(true);
  expect(existsSync(app.file('budget.db'))).toBe(false);
  await page.getByRole('form', { name: 'New account' }).getByRole('button', { name: 'Cancel' }).click();
  await goTo(page, 'Settings');
  await expect(page.locator('.cat .name', { hasText: /^Food$/ })).toBeVisible();
});

test('PRF-01b first start with an empty profile name is refused', async ({ page }) => {
  await page.getByRole('radio', { name: 'English' }).click();
  await page.getByLabel('Profile name').fill('   ');
  await page.getByRole('button', { name: "Let's go" }).click();
  await expect(page.getByRole('alert')).toHaveText('Enter a name.');
  await expect(sidebar(page)).toHaveCount(0);
});

test('PRF-02 after a restart the picker shows a tile per profile with avatar and name, and Add profile', async ({ app }) => {
  await startWithAccount(app.page);
  await app.restart();
  const page = app.page;
  await expect(pickerHeading(page)).toHaveText('Who is budgeting today?');
  await expect(sidebar(page)).toHaveCount(0);
  const tile = profileTile(page, 'My budget');
  await expect(tile).toBeVisible();
  const avatar = tile.locator('svg');
  await expect(avatar).toBeVisible();
  const box = (await avatar.boundingBox())!;
  expect(Math.round(box.width)).toBe(120);
  await expect(tile.locator('svg rect').first()).toHaveAttribute('fill', '#2F6B4F');
  await expect(page.getByRole('button', { name: 'Add profile', exact: true })).toBeVisible();
  await tile.focus();
  await expect(tile).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(sidebar(page)).toBeVisible();
  await expect(page).toHaveURL(/\/$/);
  await expect(sidebar(page).getByRole('link', { name: 'Dashboard' })).toHaveAttribute('aria-current', 'page');
});

test('PRF-03 add a second profile from the picker; Esc cancels; empty name is refused; picker follows the last profile language', async ({ app }) => {
  await startWithAccount(app.page);
  await app.restart();
  const page = app.page;
  await expect(pickerHeading(page)).toBeVisible();
  await page.getByRole('button', { name: 'Add profile', exact: true }).click();
  const dialog = page.getByRole('form', { name: 'New profile' });
  await expect(dialog).toBeVisible();
  await dialog.getByRole('button', { name: 'Create profile' }).click();
  await expect(dialog.getByRole('alert')).toHaveText('Enter a name.');
  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();
  expect(readRegistry(app).profiles).toHaveLength(1);
  await addProfile(page, { name: 'Kuba', avatar: 'Odi, blue', language: 'Polski' });
  await expect(sidebar(page).getByText('Kuba', { exact: true })).toBeVisible();
  const registry = readRegistry(app);
  expect(registry.profiles.map((p) => p.name)).toEqual(['My budget', 'Kuba']);
  const kuba = registry.profiles.find((p) => p.name === 'Kuba')!;
  expect(kuba.avatar).toBe('odi-blue');
  expect(registry.last_profile).toBe(kuba.id);
  expect(existsSync(app.file('profiles', kuba.id, 'budget.db'))).toBe(true);
  await page.getByRole('form', { name: 'Nowe konto' }).getByRole('button', { name: 'Anuluj' }).click();
  await goTo(page, 'Ustawienia');
  await expect(page.locator('.cat .name', { hasText: /^Jedzenie$/ })).toBeVisible();
  await app.restart();
  await expect(pickerHeading(app.page)).toHaveText('Kto dziś budżetuje?');
  await expect(profileTile(app.page, 'My budget')).toBeVisible();
  await expect(profileTile(app.page, 'Kuba')).toBeVisible();
  await expect(app.page.getByRole('button', { name: 'Dodaj profil', exact: true })).toBeVisible();
});

test('PRF-04 data, backups and exports are separate per profile; switching from the sidebar', async ({ app }) => {
  const page = app.page;
  await startWithAccount(page, { name: 'PKO', balance: '1000' });
  await addTransaction(page, { amount: '12', category: 'Food', description: 'Bread of A' });
  const first = lastProfile(app);
  await switchProfile(page);
  await expect(profileTile(page, 'My budget')).toBeVisible();
  await addProfile(page, { name: 'Second', avatar: 'Odi, mustard', language: 'English' });
  await createAccount(page, { name: 'mBank', balance: '50' });
  await expect(page.getByRole('form', { name: 'New account' })).toBeHidden();
  await expect(page.locator('.card.account')).toHaveCount(1);
  await expect(page.locator('.card.account', { hasText: 'mBank' })).toBeVisible();
  await expect(page.locator('.card.account', { hasText: 'PKO' })).toHaveCount(0);
  await goTo(page, 'Month');
  await expect(page.getByRole('button', { name: /Bread of A/ })).toHaveCount(0);
  const second = lastProfile(app);
  expect(second.id).not.toBe(first.id);

  await goTo(page, 'Settings');
  await page.getByRole('button', { name: 'Back up now' }).click();
  await expect(page.getByRole('status').filter({ hasText: /Backup saved/ })).toBeVisible();
  await expect(page.locator('.backup')).toHaveCount(1);
  await page.getByRole('button', { name: 'Export to CSV', exact: true }).click();
  await expect(page.getByRole('status').filter({ hasText: /File saved/ })).toBeVisible();
  expect(files(profileFolder(app, 'backups', second.id)).filter((f) => f.startsWith('backup-'))).toHaveLength(1);
  expect(files(profileFolder(app, 'export', second.id)).filter((f) => f.endsWith('.csv'))).toHaveLength(1);
  expect(files(profileFolder(app, 'backups', first.id))).toHaveLength(0);
  expect(files(profileFolder(app, 'export', first.id))).toHaveLength(0);
  expect(files(app.file('Bad Boy Budget', 'backups')).filter((f) => f.endsWith('.db'))).toHaveLength(0);

  await switchProfile(page);
  await openProfile(page, 'My budget');
  await expect(sidebar(page).getByText('My budget', { exact: true })).toBeVisible();
  expect(readRegistry(app).last_profile).toBe(first.id);
  await goTo(page, 'Month');
  await expect(page.getByRole('button', { name: /Bread of A/ })).toHaveCount(1);
  await goTo(page, 'Accounts & rates');
  await expect(page.locator('.card.account')).toHaveCount(1);
  await expect(page.locator('.card.account', { hasText: 'PKO' })).toBeVisible();
  await goTo(page, 'Settings');
  await expect(page.locator('.backup')).toHaveCount(1);
  expect(files(profileFolder(app, 'backups', first.id)).filter((f) => f.startsWith('backup-'))).toHaveLength(1);
  await page.getByRole('button', { name: 'Export to CSV', exact: true }).click();
  await expect(page.getByRole('status').filter({ hasText: /File saved/ })).toBeVisible();
  const csv = files(profileFolder(app, 'export', first.id)).filter((f) => f.endsWith('.csv'));
  expect(csv).toHaveLength(1);
  expect(files(profileFolder(app, 'export', second.id)).filter((f) => f.endsWith('.csv'))).toHaveLength(1);
});

test('PRF-05 opening a profile makes its daily backup in its own folder, once a day', async ({ app }) => {
  await startWithAccount(app.page);
  const profile = lastProfile(app);
  expect(files(profileFolder(app, 'backups', profile.id))).toHaveLength(0);
  await app.restart();
  await openProfileAfterRestart(app);
  await expect.poll(() => files(profileFolder(app, 'backups', profile.id)).filter((f) => f.startsWith('backup-')).length).toBe(1);
  await app.restart();
  await openProfileAfterRestart(app);
  await goTo(app.page, 'Settings');
  await expect(app.page.locator('.backup')).toHaveCount(1);
  expect(files(profileFolder(app, 'backups', profile.id)).filter((f) => f.startsWith('backup-'))).toHaveLength(1);
});

test('PRF-06 with "Show profile picker on start" off a restart opens the last profile directly', async ({ app }) => {
  await startWithAccount(app.page);
  await addTransaction(app.page, { amount: '5', category: 'Food', description: 'Kept coffee' });
  await goTo(app.page, 'Settings');
  const toggle = app.page.getByLabel(/Show profile picker on start/);
  await expect(toggle).toBeChecked();
  expect(readRegistry(app).show_picker ?? true).toBe(true);
  await toggle.uncheck();
  await expect.poll(() => readRegistry(app).show_picker).toBe(false);
  await app.restart();
  const page = app.page;
  await expect(sidebar(page)).toBeVisible();
  await expect(sidebar(page).getByText('My budget', { exact: true })).toBeVisible();
  await expect(pickerHeading(page)).toHaveCount(0);
  await goTo(page, 'Month');
  await expect(page.getByRole('button', { name: /Kept coffee/ })).toHaveCount(1);
  await goTo(page, 'Settings');
  await expect(page.getByLabel(/Show profile picker on start/)).not.toBeChecked();
  await page.getByLabel(/Show profile picker on start/).check();
  await expect.poll(() => readRegistry(app).show_picker).toBe(true);
  await app.restart();
  await expect(pickerHeading(app.page)).toBeVisible();
});

test('PRF-07 rename the profile and change its avatar in Settings', async ({ app }) => {
  await startWithAccount(app.page);
  const page = app.page;
  const before = lastProfile(app);
  await goTo(page, 'Settings');
  const form = page.getByRole('form', { name: 'Current profile' });
  const save = form.getByRole('button', { name: 'Save' });
  await expect(form.getByLabel('Profile name')).toHaveValue('My budget');
  await expect(form.getByRole('radio', { name: 'Odi, sage' })).toHaveAttribute('aria-checked', 'true');
  await expect(save).toBeDisabled();
  await form.getByLabel('Profile name').fill('Anna Nowak');
  await form.getByRole('radio', { name: 'Initials' }).click();
  await expect(save).toBeEnabled();
  await save.click();
  await expect(sidebar(page).getByText('Anna Nowak', { exact: true })).toBeVisible();
  await expect(sidebar(page).getByText('AN', { exact: true })).toBeVisible();
  await expect(save).toBeDisabled();
  await expect.poll(() => lastProfile(app).name).toBe('Anna Nowak');
  const after = lastProfile(app);
  expect(after).toMatchObject({ id: before.id, avatar: 'initials', created: before.created });
  await app.restart();
  const tile = profileTile(app.page, 'Anna Nowak');
  await expect(tile).toBeVisible();
  await expect(tile).toContainText('AN');
  await expect(profileTile(app.page, 'My budget')).toHaveCount(0);
  await openProfile(app.page, 'Anna Nowak');
  await goTo(app.page, 'Accounts & rates');
  await expect(app.page.locator('.card.account', { hasText: 'PKO' })).toBeVisible();
});

async function legacyDatabaseMigrates(app: App, language: 'English' | 'Polski', migratedName: string) {
  const page = app.page;
  await page.getByRole('radio', { name: language }).click();
  await page.getByLabel(language === 'English' ? 'Profile name' : 'Nazwa profilu').fill('Source');
  await page.getByRole('button', { name: language === 'English' ? "Let's go" : 'Zaczynamy' }).click();
  const accountForm = page.getByRole('form', { name: language === 'English' ? 'New account' : 'Nowe konto' });
  await expect(accountForm).toBeVisible();
  await accountForm.getByLabel(language === 'English' ? 'Name' : 'Nazwa', { exact: true }).fill('Legacy bank');
  await accountForm.getByLabel(language === 'English' ? 'Opening balance' : 'Saldo otwarcia').fill('321');
  await accountForm.getByRole('button', { name: language === 'English' ? 'Save' : 'Zapisz' }).click();
  await expect(accountForm).toBeHidden();
  const source = lastProfile(app);
  await app.close();

  const sourceDb = app.file('profiles', source.id, 'budget.db');
  for (const suffix of ['', '-wal', '-shm']) {
    if (existsSync(sourceDb + suffix)) copyFileSync(sourceDb + suffix, app.file(`budget.db${suffix}`));
  }
  rmSync(app.file('profiles.json'));
  rmSync(app.file('profiles'), { recursive: true, force: true });
  rmSync(app.file('Bad Boy Budget'), { recursive: true, force: true });

  await app.launch();
  const registry = readRegistry(app);
  expect(registry.profiles).toHaveLength(1);
  const migrated = registry.profiles[0];
  expect(migrated).toMatchObject({ name: migratedName, avatar: 'odi-sage' });
  expect(registry.last_profile).toBe(migrated.id);
  expect(existsSync(app.file('profiles', migrated.id, 'budget.db'))).toBe(true);
  expect(existsSync(app.file('budget.db'))).toBe(false);
  expect(existsSync(app.file('budget.db-wal'))).toBe(false);

  await expect(pickerHeading(app.page)).toHaveText(language === 'English' ? 'Who is budgeting today?' : 'Kto dziś budżetuje?');
  await openProfile(app.page, migratedName);
  await expect(sidebar(app.page).getByText(migratedName, { exact: true })).toBeVisible();
  await goTo(app.page, language === 'English' ? 'Accounts & rates' : 'Konta i kursy');
  await expect(app.page.locator('.card.account', { hasText: 'Legacy bank' })).toBeVisible();
  await expect(app.page.locator('.card.account', { hasText: 'Legacy bank' })).toContainText('321');
}

test('PRF-08 a legacy budget.db without profiles.json becomes the "My budget" profile with its data', async ({ app }) => {
  await legacyDatabaseMigrates(app, 'English', 'My budget');
});

test('PRF-08b a legacy Polish budget.db becomes the "Mój budżet" profile with its data', async ({ app }) => {
  await legacyDatabaseMigrates(app, 'Polski', 'Mój budżet');
});

test('PRF-09 a profile keeps its own language and theme', async ({ app }) => {
  const page = app.page;
  await startWithAccount(page);
  await goTo(page, 'Settings');
  await page.getByRole('radiogroup', { name: 'Theme' }).getByRole('radio', { name: 'Dark' }).click();
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark');
  await switchProfile(page);
  await addProfile(page, { name: 'Ola', avatar: 'Odi, terracotta', language: 'Polski' });
  await page.getByRole('form', { name: 'Nowe konto' }).getByRole('button', { name: 'Anuluj' }).click();
  await expect(sidebar(page).getByRole('link', { name: 'Ustawienia' })).toBeVisible();
  await goTo(page, 'Ustawienia');
  await page.getByRole('radiogroup', { name: 'Motyw' }).getByRole('radio', { name: 'Jasny' }).click();
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'light');
  await switchProfile(page);
  await openProfile(page, 'My budget');
  await expect(sidebar(page).getByRole('link', { name: 'Settings' })).toBeVisible();
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark');
  await switchProfile(page);
  await openProfile(page, 'Ola');
  await expect(sidebar(page).getByRole('link', { name: 'Ustawienia' })).toBeVisible();
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'light');
});

async function useDialogPath(app: App, name = 'picked.bbb') {
  const path = app.file(name);
  app.env.BBB_E2E_DIALOG_PATH = path;
  await app.restart();
  return path;
}

function toast(page: Page, text: string | RegExp) {
  return page.getByRole('status').filter({ hasText: text });
}

function errorToast(page: Page, text: string) {
  return page.getByRole('alert').filter({ hasText: text });
}

function expectProfileFile(path: string) {
  expect(existsSync(path)).toBe(true);
  expect(existsSync(`${path}.part`)).toBe(false);
  const bytes = readFileSync(path);
  expect(bytes.subarray(0, 16).toString('latin1')).toBe('SQLite format 3\0');
  const raw = bytes.readUInt16BE(16);
  const pageSize = raw === 1 ? 65536 : raw;
  expect(bytes.length).toBeGreaterThanOrEqual(pageSize * 2);
  expect(bytes.length % pageSize).toBe(0);
}

async function openTileMenu(page: Page, name: string) {
  await page.getByRole('button', { name: `Profile options: ${name}`, exact: true }).click();
  const menu = page.getByRole('menu', { name: `Profile options: ${name}` });
  await expect(menu).toBeVisible();
  return menu;
}

function deleteDialog(page: Page) {
  return page.getByRole('form', { name: 'Delete profile' });
}

function importDialog(page: Page) {
  return page.getByRole('form', { name: 'Import profile' });
}

async function confirmDelete(page: Page, name: string) {
  const dialog = deleteDialog(page);
  await expect(dialog).toBeVisible();
  await dialog.getByLabel(`Type the profile name "${name}" to confirm`).fill(name);
  await dialog.getByRole('button', { name: 'Delete', exact: true }).click();
  await expect(dialog).toBeHidden();
}

function beforeDeleteBackups(app: App, id: string) {
  return files(profileFolder(app, 'backups', id)).filter((f) => /^backup-\d{4}-\d{2}-\d{2}-\d{6}-before-delete\.db$/.test(f));
}

async function seedProfile(page: Page) {
  await startWithAccount(page, { name: 'PKO', balance: '1000' });
  await addTransaction(page, { amount: '12', category: 'Food', description: 'Bread of A' });
}

async function expectSourceData(page: Page) {
  await goTo(page, 'Accounts & rates');
  await expect(page.locator('.card.account')).toHaveCount(1);
  await expect(page.locator('.card.account', { hasText: 'PKO' })).toBeVisible();
  await goTo(page, 'Month');
  await expect(page.getByRole('button', { name: /Bread of A/ })).toHaveCount(1);
}

test('PRF-10 export a profile from the picker tile menu to a .bbb file; Esc and a click outside close the menu', async ({ app }) => {
  await seedProfile(app.page);
  const path = await useDialogPath(app);
  const page = app.page;
  await expect(pickerHeading(page)).toBeVisible();
  let menu = await openTileMenu(page, 'My budget');
  await expect(menu.getByRole('menuitem')).toHaveText(['Export profile', 'Delete profile']);
  await page.keyboard.press('Escape');
  await expect(menu).toBeHidden();
  menu = await openTileMenu(page, 'My budget');
  await pickerHeading(page).click();
  await expect(menu).toBeHidden();
  menu = await openTileMenu(page, 'My budget');
  await menu.getByRole('menuitem', { name: 'Export profile' }).click();
  await expect(toast(page, `Profile exported to ${path}`)).toBeVisible();
  await expect(menu).toBeHidden();
  expectProfileFile(path);
  await expect(pickerHeading(page)).toBeVisible();
  expect(readRegistry(app).profiles).toHaveLength(1);
});

test('PRF-10b export the open profile from Settings > Current profile', async ({ app }) => {
  await seedProfile(app.page);
  const path = await useDialogPath(app);
  await openProfileAfterRestart(app);
  const page = app.page;
  await addTransaction(page, { amount: '7', category: 'Food', description: 'Fresh tea' });
  await goTo(page, 'Settings');
  await page.getByRole('form', { name: 'Current profile' }).getByRole('button', { name: 'Export profile' }).click();
  await expect(toast(page, `Profile exported to ${path}`)).toBeVisible();
  expectProfileFile(path);
  await expect(sidebar(page)).toBeVisible();
});

test('PRF-11 import an exported profile as a new profile with an edited name; data copied, source unchanged', async ({ app }) => {
  await seedProfile(app.page);
  const path = await useDialogPath(app);
  await openProfileAfterRestart(app);
  const page = app.page;
  await goTo(page, 'Settings');
  const current = page.getByRole('form', { name: 'Current profile' });
  await current.getByRole('radio', { name: 'Odi, plum' }).click();
  await current.getByRole('button', { name: 'Save' }).click();
  await expect.poll(() => lastProfile(app).avatar).toBe('odi-plum');
  const source = lastProfile(app);
  await current.getByRole('button', { name: 'Export profile' }).click();
  await expect(toast(page, `Profile exported to ${path}`)).toBeVisible();
  await switchProfile(page);

  await page.getByRole('button', { name: 'Import profile', exact: true }).click();
  const dialog = importDialog(page);
  await expect(dialog).toBeVisible();
  await expect(dialog.getByLabel('Profile name')).toHaveValue('My budget');
  await expect(dialog.getByRole('radio', { name: 'Odi, plum' })).toHaveAttribute('aria-checked', 'true');
  await dialog.getByLabel('Profile name').fill('  ');
  await dialog.getByRole('button', { name: 'Import', exact: true }).click();
  await expect(dialog.getByRole('alert')).toHaveText('Enter a name.');
  expect(readRegistry(app).profiles).toHaveLength(1);
  await dialog.getByLabel('Profile name').fill('Copy of budget');
  await dialog.getByRole('button', { name: 'Import', exact: true }).click();
  await expect(dialog).toBeHidden();
  await expect(toast(page, 'Profile "Copy of budget" imported')).toBeVisible();
  await expect(pickerHeading(page)).toBeVisible();
  await expect(profileTile(page, 'Copy of budget')).toBeVisible();
  await expect(profileTile(page, 'My budget')).toBeVisible();

  const registry = readRegistry(app);
  expect(registry.profiles).toHaveLength(2);
  expect(registry.profiles.find((p) => p.id === source.id)).toEqual(source);
  const copy = registry.profiles.find((p) => p.name === 'Copy of budget')!;
  expect(copy.avatar).toBe('odi-plum');
  expect(copy.id).not.toBe(source.id);
  expect(existsSync(app.file('profiles', copy.id, 'budget.db'))).toBe(true);
  expect(existsSync(path)).toBe(true);

  await openProfile(page, 'Copy of budget');
  await expect(sidebar(page).getByText('Copy of budget', { exact: true })).toBeVisible();
  await expectSourceData(page);
  await addTransaction(page, { amount: '3', category: 'Food', description: 'Only in the copy' });
  await expect(page.getByRole('button', { name: /Only in the copy/ })).toHaveCount(1);

  await switchProfile(page);
  await openProfile(page, 'My budget');
  await expect(sidebar(page).getByText('My budget', { exact: true })).toBeVisible();
  await expectSourceData(page);
  await expect(page.getByRole('button', { name: /Only in the copy/ })).toHaveCount(0);
});

test('PRF-12 importing a file that is not a Bad Boy Budget profile is refused and creates nothing', async ({ app }) => {
  await startWithAccount(app.page);
  const path = await useDialogPath(app);
  const page = app.page;
  await expect(pickerHeading(page)).toBeVisible();
  for (const content of ['just some text, not a budget', '']) {
    writeFileSync(path, content);
    await page.getByRole('button', { name: 'Import profile', exact: true }).click();
    await expect(errorToast(page, 'This file is not a Bad Boy Budget profile.').first()).toBeVisible();
    await expect(importDialog(page)).toHaveCount(0);
  }
  expect(readRegistry(app).profiles).toHaveLength(1);
  expect(readdirSync(app.file('profiles'))).toHaveLength(1);
  await expect(page.getByRole('button', { name: /^Profile options: / })).toHaveCount(1);
});

test('PRF-12b importing a profile file from a newer app version is refused', async ({ app }) => {
  await startWithAccount(app.page);
  const path = await useDialogPath(app);
  const page = app.page;
  const menu = await openTileMenu(page, 'My budget');
  await menu.getByRole('menuitem', { name: 'Export profile' }).click();
  await expect(toast(page, `Profile exported to ${path}`)).toBeVisible();
  const bytes = readFileSync(path);
  bytes.writeUInt32BE(9999, 60);
  writeFileSync(path, bytes);
  await page.getByRole('button', { name: 'Import profile', exact: true }).click();
  await expect(errorToast(page, 'This profile comes from a newer version of the app. Update the app first.')).toBeVisible();
  await expect(importDialog(page)).toHaveCount(0);
  expect(readRegistry(app).profiles).toHaveLength(1);
  expect(readdirSync(app.file('profiles'))).toHaveLength(1);
});

test('PRF-13 delete a profile from the tile menu only after typing its exact name; a before-delete backup is kept', async ({ app }) => {
  const page = app.page;
  await startWithAccount(page);
  await switchProfile(page);
  await addProfile(page, { name: 'Kuba', avatar: 'Odi, blue', language: 'English' });
  await createAccount(page, { name: 'Kuba bank', balance: '50' });
  await expect(page.getByRole('form', { name: 'New account' })).toBeHidden();
  const kuba = lastProfile(app);
  await switchProfile(page);

  let menu = await openTileMenu(page, 'Kuba');
  await menu.getByRole('menuitem', { name: 'Delete profile' }).click();
  const dialog = deleteDialog(page);
  await expect(dialog).toBeVisible();
  await expect(dialog).toContainText('Kuba');
  const field = dialog.getByLabel('Type the profile name "Kuba" to confirm');
  const remove = dialog.getByRole('button', { name: 'Delete', exact: true });
  await expect(remove).toBeDisabled();
  for (const typed of ['kuba', 'KUBA', 'Kub', 'Kuba ', ' Kuba']) {
    await field.fill(typed);
    await expect(remove).toBeDisabled();
  }
  await field.press('Enter');
  await expect(dialog).toBeVisible();
  await dialog.getByRole('button', { name: 'Cancel' }).click();
  await expect(dialog).toBeHidden();
  await expect(profileTile(page, 'Kuba')).toBeVisible();
  expect(existsSync(app.file('profiles', kuba.id))).toBe(true);
  expect(beforeDeleteBackups(app, kuba.id)).toHaveLength(0);

  menu = await openTileMenu(page, 'Kuba');
  await menu.getByRole('menuitem', { name: 'Delete profile' }).click();
  await expect(field).toHaveValue('');
  await field.fill('Kuba');
  await expect(remove).toBeEnabled();
  await remove.click();
  await expect(dialog).toBeHidden();

  await expect.poll(() => beforeDeleteBackups(app, kuba.id)).toHaveLength(1);
  const backup = join(profileFolder(app, 'backups', kuba.id), beforeDeleteBackups(app, kuba.id)[0]);
  expectProfileFile(backup);
  await expect(toast(page, `Profile "Kuba" deleted. Last backup: ${backup}`)).toBeVisible();
  await expect(profileTile(page, 'Kuba')).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Profile options: Kuba' })).toHaveCount(0);
  await expect(profileTile(page, 'My budget')).toBeVisible();
  expect(existsSync(app.file('profiles', kuba.id))).toBe(false);
  const registry = readRegistry(app);
  expect(registry.profiles.map((p) => p.name)).toEqual(['My budget']);
  expect(registry.last_profile).not.toBe(kuba.id);

  await openProfile(page, 'My budget');
  await goTo(page, 'Accounts & rates');
  await expect(page.locator('.card.account', { hasText: 'PKO' })).toBeVisible();
  await app.restart();
  await expect(profileTile(app.page, 'Kuba')).toHaveCount(0);
  await expect(profileTile(app.page, 'My budget')).toBeVisible();
});

test('PRF-14 deleting the open profile from Settings closes it and returns to the picker', async ({ app }) => {
  const page = app.page;
  await startWithAccount(page);
  await switchProfile(page);
  await addProfile(page, { name: 'Second', avatar: 'Odi, mustard', language: 'English' });
  await createAccount(page, { name: 'mBank', balance: '50' });
  await expect(page.getByRole('form', { name: 'New account' })).toBeHidden();
  const second = lastProfile(app);
  await goTo(page, 'Settings');
  await page.getByRole('form', { name: 'Current profile' }).getByRole('button', { name: 'Delete profile' }).click();
  await expect(deleteDialog(page).getByRole('button', { name: 'Delete', exact: true })).toBeDisabled();
  await confirmDelete(page, 'Second');

  await expect(pickerHeading(page)).toBeVisible();
  expect(beforeDeleteBackups(app, second.id)).toHaveLength(1);
  const backup = join(profileFolder(app, 'backups', second.id), beforeDeleteBackups(app, second.id)[0]);
  await expect(toast(page, `Profile "Second" deleted. Last backup: ${backup}`)).toBeVisible();
  await expect(sidebar(page)).toHaveCount(0);
  await expect(profileTile(page, 'Second')).toHaveCount(0);
  await expect(profileTile(page, 'My budget')).toBeVisible();
  expectProfileFile(backup);
  expect(existsSync(app.file('profiles', second.id))).toBe(false);
  const registry = readRegistry(app);
  expect(registry.profiles.map((p) => p.name)).toEqual(['My budget']);
  expect(registry.last_profile).not.toBe(second.id);
  await openProfile(page, 'My budget');
  await goTo(page, 'Accounts & rates');
  await expect(page.locator('.card.account', { hasText: 'PKO' })).toBeVisible();
});

test('PRF-15 deleting the last profile shows the first-start screen with Import profile; the export can be imported there', async ({ app }) => {
  await seedProfile(app.page);
  const path = await useDialogPath(app);
  await openProfileAfterRestart(app);
  const page = app.page;
  const profile = lastProfile(app);
  await goTo(page, 'Settings');
  const current = page.getByRole('form', { name: 'Current profile' });
  await current.getByRole('button', { name: 'Export profile' }).click();
  await expect(toast(page, `Profile exported to ${path}`)).toBeVisible();
  await current.getByRole('button', { name: 'Delete profile' }).click();
  await confirmDelete(page, 'My budget');

  await expect(page.getByRole('button', { name: /^(Let's go|Zaczynamy)$/ })).toBeVisible();
  expect(beforeDeleteBackups(app, profile.id)).toHaveLength(1);
  const backup = join(profileFolder(app, 'backups', profile.id), beforeDeleteBackups(app, profile.id)[0]);
  await expect(toast(page, `Profile "My budget" deleted. Last backup: ${backup}`)).toBeVisible();
  await expect(page.getByRole('radio', { name: 'English' })).toBeVisible();
  await expect(page.getByRole('radio', { name: 'Polski' })).toBeVisible();
  await expect(sidebar(page)).toHaveCount(0);
  await expect(pickerHeading(page)).toHaveCount(0);
  const importButton = page.getByRole('button', { name: /^(Import profile|Importuj profil)$/ });
  await expect(importButton).toBeVisible();
  expect(readRegistry(app).profiles).toHaveLength(0);
  expect(existsSync(app.file('profiles', profile.id))).toBe(false);
  expect(beforeDeleteBackups(app, profile.id)).toHaveLength(1);

  await importButton.click();
  const dialog = page.getByRole('form', { name: /^(Import profile|Import profilu)$/ });
  await expect(dialog).toBeVisible();
  await expect(dialog.getByLabel(/^(Profile name|Nazwa profilu)$/)).toHaveValue('My budget');
  await dialog.getByRole('button', { name: /^(Import|Importuj)$/ }).click();
  await expect(dialog).toBeHidden();
  await expect(pickerHeading(page)).toBeVisible();
  await expect(profileTile(page, 'My budget')).toBeVisible();
  const registry = readRegistry(app);
  expect(registry.profiles).toHaveLength(1);
  expect(registry.profiles[0].id).not.toBe(profile.id);
  await openProfile(page, 'My budget');
  await expectSourceData(page);
});

test('PRF-16 legacy migration moves pre-profile backups into the migrated profile backups folder', async ({ app }) => {
  await startWithAccount(app.page, { name: 'Legacy bank', balance: '321' });
  const source = lastProfile(app);
  await app.close();

  const sourceDb = app.file('profiles', source.id, 'budget.db');
  for (const suffix of ['', '-wal', '-shm']) {
    if (existsSync(sourceDb + suffix)) copyFileSync(sourceDb + suffix, app.file(`budget.db${suffix}`));
  }
  rmSync(app.file('profiles.json'));
  rmSync(app.file('Bad Boy Budget'), { recursive: true, force: true });
  const legacy = app.file('Bad Boy Budget', 'backups');
  mkdirSync(join(legacy, 'older'), { recursive: true });
  const moved = ['backup-2026-01-01-120000.db', 'backup-2026-02-01-120000.db', 'manual-copy.db'];
  for (const name of moved) copyFileSync(sourceDb, join(legacy, name));
  writeFileSync(join(legacy, 'notes.txt'), 'keep me');
  copyFileSync(sourceDb, join(legacy, 'older', 'backup-2025-12-01-120000.db'));
  const size = statSync(sourceDb).size;
  rmSync(app.file('profiles'), { recursive: true, force: true });

  await app.launch();
  const registry = readRegistry(app);
  expect(registry.profiles).toHaveLength(1);
  const migrated = registry.profiles[0];
  const target = profileFolder(app, 'backups', migrated.id);
  expect(files(target).sort()).toEqual([...moved].sort());
  for (const name of moved) expect(statSync(join(target, name)).size).toBe(size);
  expect(files(legacy).sort()).toEqual([migrated.id, 'notes.txt', 'older'].sort());
  expect(files(join(legacy, 'older'))).toEqual(['backup-2025-12-01-120000.db']);
  expect(existsSync(app.file('budget.db'))).toBe(false);

  await openProfile(app.page, 'My budget');
  await goTo(app.page, 'Accounts & rates');
  await expect(app.page.locator('.card.account', { hasText: 'Legacy bank' })).toBeVisible();
  await expect.poll(() => files(target).filter((f) => f.startsWith('backup-')).length).toBe(3);
  await goTo(app.page, 'Settings');
  await expect(app.page.locator('.backup')).toHaveCount(3);
});
