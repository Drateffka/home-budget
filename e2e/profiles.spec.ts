import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { DatabaseSync } from 'node:sqlite';
import { deflateSync } from 'node:zlib';
import { join } from 'node:path';
import type { Locator, Page } from '@playwright/test';
import { test, expect } from './fixtures';
import type { App } from './fixtures';
import {
  addTransaction,
  createAccount,
  goTo,
  openFinanceSection, openFinanceSettings,
  lastProfile,
  openProfile,
  openProfileAfterRestart,
  pickerHeading,
  profileFolder,
  profileTile,
  readRegistry,
  skipOnboarding,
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
  await skipOnboarding(page, profile.language);
}

function files(folder: string) {
  return existsSync(folder) ? readdirSync(folder) : [];
}

const crcTable = Array.from({ length: 256 }, (_, n) => {
  let c = n;
  for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
  return c >>> 0;
});

function crc32(bytes: Buffer) {
  let crc = 0xffffffff;
  for (const byte of bytes) crc = crcTable[(crc ^ byte) & 0xff] ^ (crc >>> 8);
  return (crc ^ 0xffffffff) >>> 0;
}

function pngChunk(type: string, data: Buffer) {
  const length = Buffer.alloc(4);
  length.writeUInt32BE(data.length);
  const body = Buffer.concat([Buffer.from(type, 'latin1'), data]);
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(body));
  return Buffer.concat([length, body, crc]);
}

function makePng(width: number, height: number, totalBytes?: number) {
  const raw = Buffer.alloc((width * 3 + 1) * height);
  for (let y = 0; y < height; y++) {
    const row = y * (width * 3 + 1);
    for (let x = 0; x < width; x++) {
      const pixel = row + 1 + x * 3;
      raw[pixel] = Math.round((x / width) * 255);
      raw[pixel + 1] = Math.round((y / height) * 255);
      raw[pixel + 2] = x < width / 2 ? 40 : 200;
    }
  }
  const header = Buffer.alloc(13);
  header.writeUInt32BE(width, 0);
  header.writeUInt32BE(height, 4);
  header[8] = 8;
  header[9] = 2;
  const signature = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
  const head = Buffer.concat([signature, pngChunk('IHDR', header), pngChunk('IDAT', deflateSync(raw))]);
  const end = pngChunk('IEND', Buffer.alloc(0));
  if (totalBytes === undefined) return Buffer.concat([head, end]);
  const paddingData = totalBytes - head.length - end.length - 12;
  if (paddingData < 8) throw new Error('PNG is already larger than the requested size');
  const padding = pngChunk('tEXt', Buffer.concat([Buffer.from('Comment\0', 'latin1'), Buffer.alloc(paddingData - 8, 0x78)]));
  const png = Buffer.concat([head, padding, end]);
  expect(png.length).toBe(totalBytes);
  return png;
}

function pngFile(width = 400, height = 300, name = 'synthetic.png') {
  return { name, mimeType: 'image/png', buffer: makePng(width, height) };
}

function sidebarAvatar(page: Page) {
  return sidebar(page).locator('.profile');
}

function currentProfileForm(page: Page) {
  return page.getByRole('form', { name: 'Current profile' });
}

function cropDialog(page: Page) {
  return page.getByRole('dialog', { name: /^(Crop the photo|Przytnij zdjęcie)$/ });
}

function photoInput(scope: Page | Locator) {
  return scope.locator('input[type="file"]');
}

function ownPhoto(scope: Page | Locator) {
  return scope.getByRole('radio', { name: /^(Own photo|Własne zdjęcie)$/ });
}

async function openCrop(page: Page, scope: Page | Locator, file = pngFile()) {
  await photoInput(scope).setInputFiles(file);
  const dialog = cropDialog(page);
  await expect(dialog).toBeVisible();
  return dialog;
}

async function expectPhoto(container: Locator) {
  const image = container.locator('img');
  await expect(image).toHaveCount(1);
  await expect(image).toBeVisible();
  await expect(image).toHaveAttribute('src', /^data:image\/jpeg;base64,/);
  await expect.poll(() => image.evaluate((el: HTMLImageElement) => (el.complete ? `${el.naturalWidth}x${el.naturalHeight}` : ''))).toBe('256x256');
  expect(await image.evaluate((el) => getComputedStyle(el).borderRadius)).toBe('50%');
}

async function expectOdi(container: Locator) {
  await expect(container.locator('img')).toHaveCount(0);
  await expect(container.locator('svg').first()).toBeVisible();
}

interface PhotoRow {
  id: number;
  mime: string;
  data: Uint8Array;
}

function readPhotoRows(path: string): PhotoRow[] {
  const db = new DatabaseSync(path, { readOnly: true });
  try {
    return db.prepare('SELECT id, mime, data FROM profile_photo').all() as unknown as PhotoRow[];
  } finally {
    db.close();
  }
}

function profileDatabase(app: App, id: string) {
  return app.file('profiles', id, 'budget.db');
}

function jpegSize(bytes: Uint8Array) {
  let i = 2;
  while (i + 9 < bytes.length) {
    if (bytes[i] !== 0xff) throw new Error(`Not a JPEG marker at ${i}`);
    const marker = bytes[i + 1];
    const length = (bytes[i + 2] << 8) | bytes[i + 3];
    if (marker >= 0xc0 && marker <= 0xcf && ![0xc4, 0xc8, 0xcc].includes(marker)) {
      return { width: (bytes[i + 7] << 8) | bytes[i + 8], height: (bytes[i + 5] << 8) | bytes[i + 6] };
    }
    i += 2 + length;
  }
  throw new Error('No JPEG frame header found');
}

function expectStoredJpeg(rows: PhotoRow[]) {
  expect(rows).toHaveLength(1);
  expect(rows[0].id).toBe(1);
  expect(rows[0].mime).toBe('image/jpeg');
  const data = rows[0].data;
  expect([data[0], data[1], data[2]]).toEqual([0xff, 0xd8, 0xff]);
  expect(data.length).toBeLessThan(128 * 1024);
  expect(jpegSize(data)).toEqual({ width: 256, height: 256 });
}

async function useDialogPath(app: App, name = 'picked.bbb') {
  const path = app.file(name);
  app.env.BBB_E2E_DIALOG_PATH = path;
  await app.restart();
  return path;
}

function toast(page: Page, text: string | RegExp) {
  return page.getByRole('status').filter({ hasText: text });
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
  await goTo(page, 'Transactions');
  await expect(page.getByRole('button', { name: /Bread of A/ })).toHaveCount(1);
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
  await skipOnboarding(page);
  await expect(sidebar(page).getByText('Anna', { exact: true })).toBeVisible();
  await expect(sidebar(page).getByRole('button', { name: 'Switch profile' })).toBeVisible();
  const registry = readRegistry(app);
  expect(registry.profiles).toHaveLength(1);
  expect(registry.profiles[0]).toMatchObject({ name: 'Anna', avatar: 'odi-plum' });
  expect(registry.profiles[0].id).toMatch(/^anna-[0-9a-z]{8}$/);
  expect(registry.last_profile).toBe(registry.profiles[0].id);
  expect(existsSync(app.file('profiles', registry.profiles[0].id, 'budget.db'))).toBe(true);
  expect(existsSync(app.file('budget.db'))).toBe(false);
  await openFinanceSettings(page);
  await openFinanceSection(page, 'General categories');
  await expect(page.locator('.cat .name', { hasText: /^Food$/ })).toBeVisible();
});

test('PRF-02 after a restart the picker shows a tile per profile and Add profile; a second profile is added with its own language; Enter on a tile opens it', async ({ app }) => {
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
  await openFinanceSettings(page, 'Polski');
  await openFinanceSection(page, 'Kategorie ogólne');
  await expect(page.locator('.cat .name', { hasText: /^Jedzenie$/ })).toBeVisible();
  await app.restart();
  await expect(pickerHeading(app.page)).toHaveText('Kto dziś budżetuje?');
  await expect(profileTile(app.page, 'My budget')).toBeVisible();
  await expect(profileTile(app.page, 'Kuba')).toBeVisible();
  await expect(app.page.getByRole('button', { name: 'Dodaj profil', exact: true })).toBeVisible();
  await profileTile(app.page, 'My budget').focus();
  await app.page.keyboard.press('Enter');
  await expect(sidebar(app.page)).toBeVisible();
  await expect(sidebar(app.page).getByRole('link', { name: 'Summary' })).toHaveAttribute('aria-current', 'page');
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
  await goTo(page, 'Transactions');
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
  await goTo(page, 'Transactions');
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

test('PRF-10 export a profile from the picker tile menu to a .bbb file and import it as a new profile with an edited name; data copied, source unchanged', async ({ app }) => {
  await seedProfile(app.page);
  const path = await useDialogPath(app);
  const page = app.page;
  const source = lastProfile(app);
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
  await page.getByRole('button', { name: 'Import profile', exact: true }).click();
  const dialog = importDialog(page);
  await expect(dialog).toBeVisible();
  await expect(dialog.getByLabel('Profile name')).toHaveValue('My budget');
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

test('PRF-13 delete a profile from the tile menu only after typing its exact name, and the open profile from Settings; a before-delete backup is kept', async ({ app }) => {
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
  let registry = readRegistry(app);
  expect(registry.profiles.map((p) => p.name)).toEqual(['My budget']);
  expect(registry.last_profile).not.toBe(kuba.id);

  await openProfile(page, 'My budget');
  await goTo(page, 'Accounts & rates');
  await expect(page.locator('.card.account', { hasText: 'PKO' })).toBeVisible();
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
  const secondBackup = join(profileFolder(app, 'backups', second.id), beforeDeleteBackups(app, second.id)[0]);
  await expect(toast(page, `Profile "Second" deleted. Last backup: ${secondBackup}`)).toBeVisible();
  await expect(sidebar(page)).toHaveCount(0);
  await expect(profileTile(page, 'Second')).toHaveCount(0);
  await expect(profileTile(page, 'My budget')).toBeVisible();
  expectProfileFile(secondBackup);
  expect(existsSync(app.file('profiles', second.id))).toBe(false);
  registry = readRegistry(app);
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

test('PHOTO-01 choose and crop a photo in Settings, save; shown in the sidebar and picker and stored as a 256x256 JPEG; Remove photo returns to Odi and deletes it', async ({ app }) => {
  await startWithAccount(app.page);
  let page = app.page;
  const profile = lastProfile(app);
  await goTo(page, 'Settings');
  let form = currentProfileForm(page);
  const save = form.getByRole('button', { name: 'Save', exact: true });
  await expect(ownPhoto(form)).toHaveCount(0);

  let dialog = await openCrop(page, form);
  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();
  await expect(ownPhoto(form)).toHaveCount(0);
  await expect(save).toBeDisabled();

  dialog = await openCrop(page, form);
  const frame = dialog.getByRole('button', { name: 'Photo position' });
  const zoom = dialog.getByRole('slider', { name: 'Zoom' });
  await expect(zoom).toHaveValue('1');
  await zoom.fill('2');
  await frame.focus();
  await page.keyboard.press('ArrowRight');
  await dialog.getByRole('button', { name: 'Use photo', exact: true }).click();
  await expect(dialog).toBeHidden();
  await expect(ownPhoto(form)).toHaveAttribute('aria-checked', 'true');
  await expectPhoto(ownPhoto(form));
  await expectOdi(sidebarAvatar(page));
  await save.click();
  await expect.poll(() => lastProfile(app).avatar).toBe('photo');
  await expectPhoto(sidebarAvatar(page));

  await switchProfile(page);
  await expectPhoto(profileTile(page, 'My budget'));
  await app.close();
  expectStoredJpeg(readPhotoRows(profileDatabase(app, profile.id)));
  await app.launch();
  await openProfileAfterRestart(app);
  page = app.page;
  await expectPhoto(sidebarAvatar(page));

  await goTo(page, 'Settings');
  form = currentProfileForm(page);
  await form.getByRole('button', { name: 'Remove photo' }).click();
  await expect(ownPhoto(form)).toHaveCount(0);
  await expect(form.getByRole('radio', { name: 'Odi, sage' })).toHaveAttribute('aria-checked', 'true');
  await form.getByRole('button', { name: 'Save', exact: true }).click();
  await expect.poll(() => lastProfile(app).avatar).toBe('odi-sage');
  await expectOdi(sidebarAvatar(page));
  await app.close();
  expect(readPhotoRows(profileDatabase(app, profile.id))).toHaveLength(0);
});
