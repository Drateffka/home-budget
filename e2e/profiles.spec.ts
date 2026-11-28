import { copyFileSync, existsSync, readdirSync, rmSync } from 'node:fs';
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
