import { existsSync } from 'node:fs';
import { DatabaseSync } from 'node:sqlite';
import { deflateSync } from 'node:zlib';
import type { Locator, Page } from '@playwright/test';
import { test, expect } from './fixtures';
import type { App } from './fixtures';
import {
  goTo,
  lastProfile,
  openProfile,
  openProfileAfterRestart,
  pickerHeading,
  profileTile,
  readRegistry,
  skipOnboarding,
  startWithAccount,
} from './helpers';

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

const fiveMegabytes = 5 * 1024 * 1024;

function pngFile(width = 400, height = 300, name = 'synthetic.png') {
  return { name, mimeType: 'image/png', buffer: makePng(width, height) };
}

function sidebar(page: Page) {
  return page.getByRole('navigation');
}

function sidebarAvatar(page: Page) {
  return sidebar(page).locator('.profile');
}

function currentProfileForm(page: Page) {
  return page.getByRole('form', { name: 'Current profile' });
}

function newProfileForm(page: Page) {
  return page.getByRole('form', { name: 'New profile' });
}

function importForm(page: Page) {
  return page.getByRole('form', { name: 'Import profile' });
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

async function switchProfile(page: Page) {
  await sidebar(page).getByRole('button', { name: /^(Switch profile|Zmień profil)$/ }).click();
  await expect(pickerHeading(page)).toBeVisible();
}

async function openCrop(page: Page, scope: Page | Locator, file = pngFile()) {
  await photoInput(scope).setInputFiles(file);
  const dialog = cropDialog(page);
  await expect(dialog).toBeVisible();
  return dialog;
}

async function addPhoto(page: Page, scope: Page | Locator, file = pngFile()) {
  const dialog = await openCrop(page, scope, file);
  await dialog.getByRole('button', { name: /^(Use photo|Użyj zdjęcia)$/ }).click();
  await expect(dialog).toBeHidden();
  await expect(ownPhoto(scope)).toHaveAttribute('aria-checked', 'true');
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

async function startWelcomeWithPhoto(page: Page, file = pngFile()) {
  await page.getByRole('radio', { name: 'English' }).click();
  await addPhoto(page, page, file);
  await page.getByRole('button', { name: "Let's go" }).click();
  await skipOnboarding(page);
  await expectPhoto(sidebarAvatar(page));
}

async function savePhotoInSettings(app: App) {
  const page = app.page;
  await goTo(page, 'Settings');
  const form = currentProfileForm(page);
  await addPhoto(page, form);
  await form.getByRole('button', { name: 'Save', exact: true }).click();
  await expect.poll(() => lastProfile(app).avatar).toBe('photo');
  await expectPhoto(sidebarAvatar(page));
  return form;
}

async function imageBox(dialog: Locator) {
  return (await dialog.getByRole('button', { name: 'Photo position' }).locator('img').boundingBox())!;
}

async function expectImageFillsFrame(dialog: Locator) {
  const frame = (await dialog.getByRole('button', { name: 'Photo position' }).boundingBox())!;
  const image = await imageBox(dialog);
  expect(image.x).toBeLessThanOrEqual(frame.x + 0.5);
  expect(image.y).toBeLessThanOrEqual(frame.y + 0.5);
  expect(image.x + image.width).toBeGreaterThanOrEqual(frame.x + frame.width - 0.5);
  expect(image.y + image.height).toBeGreaterThanOrEqual(frame.y + frame.height - 0.5);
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

async function expectReachable(page: Page, locator: Locator) {
  await locator.scrollIntoViewIfNeeded();
  await expectInViewport(page, locator);
  await expectUncovered(locator);
}

async function expectNoHorizontalScroll(page: Page) {
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);
}

async function expectCropDialogFits(page: Page) {
  const dialog = cropDialog(page);
  await expectInViewport(page, dialog);
  for (const control of [
    dialog.getByRole('heading', { name: 'Crop the photo' }),
    dialog.getByRole('button', { name: 'Photo position' }),
    dialog.getByRole('slider', { name: 'Zoom' }),
    dialog.getByRole('button', { name: 'Cancel', exact: true }),
    dialog.getByRole('button', { name: 'Use photo', exact: true }),
  ]) {
    await expectReachable(page, control);
  }
  await expectInViewport(page, dialog);
}

test('PHOTO-01 choose a photo in Settings, crop it with drag, keys and zoom, save; shown in the form, sidebar and picker, kept after a restart', async ({ app }) => {
  await startWithAccount(app.page);
  const page = app.page;
  await goTo(page, 'Settings');
  const form = currentProfileForm(page);
  const save = form.getByRole('button', { name: 'Save', exact: true });
  await expect(form.getByText('PNG, JPEG or WebP, up to 5 MB')).toBeVisible();
  await expect(form.getByRole('button', { name: 'Choose photo…' })).toBeVisible();
  await expect(form.getByRole('button', { name: 'Remove photo' })).toHaveCount(0);
  await expect(ownPhoto(form)).toHaveCount(0);

  let dialog = await openCrop(page, form);
  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();
  await expect(form).toBeVisible();
  await expect(ownPhoto(form)).toHaveCount(0);
  dialog = await openCrop(page, form);
  await dialog.getByRole('button', { name: 'Cancel', exact: true }).click();
  await expect(dialog).toBeHidden();
  await expect(ownPhoto(form)).toHaveCount(0);
  await expect(save).toBeDisabled();

  dialog = await openCrop(page, form);
  await expect(dialog.getByRole('heading', { name: 'Crop the photo' })).toBeVisible();
  const frame = dialog.getByRole('button', { name: 'Photo position' });
  const frameBox = (await frame.boundingBox())!;
  expect(Math.round(frameBox.width)).toBe(240);
  expect(Math.round(frameBox.height)).toBe(240);
  const zoom = dialog.getByRole('slider', { name: 'Zoom' });
  await expect(zoom).toHaveValue('1');
  await expect(zoom).toHaveAttribute('min', '1');
  await expect(zoom).toHaveAttribute('max', '4');
  await expectImageFillsFrame(dialog);

  await frame.focus();
  const start = await imageBox(dialog);
  await page.keyboard.press('ArrowRight');
  const right = await imageBox(dialog);
  expect(right.x).toBeGreaterThan(start.x);
  await expectImageFillsFrame(dialog);
  await page.keyboard.press('ArrowUp');
  expect((await imageBox(dialog)).y).toBeCloseTo(start.y, 1);
  await expectImageFillsFrame(dialog);

  await page.mouse.move(frameBox.x + 120, frameBox.y + 120);
  await page.mouse.down();
  await page.mouse.move(frameBox.x + 90, frameBox.y + 120, { steps: 3 });
  await page.mouse.up();
  const dragged = await imageBox(dialog);
  expect(dragged.x).toBeLessThan(right.x);
  await expectImageFillsFrame(dialog);

  await frame.focus();
  for (let i = 0; i < 20; i++) await page.keyboard.press('ArrowRight');
  await expectImageFillsFrame(dialog);
  for (let i = 0; i < 20; i++) await page.keyboard.press('ArrowLeft');
  await expectImageFillsFrame(dialog);

  const widthAtOne = (await imageBox(dialog)).width;
  await zoom.fill('2');
  await expect(zoom).toHaveValue('2');
  expect((await imageBox(dialog)).width).toBeCloseTo(widthAtOne * 2, 0);
  await expectImageFillsFrame(dialog);
  await frame.focus();
  const beforeUp = await imageBox(dialog);
  await page.keyboard.press('ArrowUp');
  expect((await imageBox(dialog)).y).toBeLessThan(beforeUp.y);
  await expectImageFillsFrame(dialog);
  await page.keyboard.type('+');
  await expect(zoom).toHaveValue('2.1');
  expect((await imageBox(dialog)).width).toBeCloseTo(widthAtOne * 2.1, 0);
  await page.keyboard.type('-');
  await page.keyboard.type('-');
  await expect(zoom).toHaveValue('1.9');
  await zoom.fill('4');
  await frame.focus();
  await page.keyboard.type('+');
  await expect(zoom).toHaveValue('4');
  await expectImageFillsFrame(dialog);
  await zoom.fill('1');
  await frame.focus();
  await page.keyboard.type('-');
  await expect(zoom).toHaveValue('1');
  await expectImageFillsFrame(dialog);
  await zoom.fill('1.5');

  await dialog.getByRole('button', { name: 'Use photo', exact: true }).click();
  await expect(dialog).toBeHidden();
  await expect(ownPhoto(form)).toHaveAttribute('aria-checked', 'true');
  await expectPhoto(ownPhoto(form));
  await expect(form.getByRole('button', { name: 'Change photo…' })).toBeVisible();
  await expect(form.getByRole('button', { name: 'Remove photo' })).toBeVisible();
  await expectOdi(sidebarAvatar(page));
  expect(lastProfile(app).avatar).toBe('odi-sage');
  await expect(save).toBeEnabled();
  await save.click();
  await expect.poll(() => lastProfile(app).avatar).toBe('photo');
  await expectPhoto(sidebarAvatar(page));
  await expect(save).toBeDisabled();

  await switchProfile(page);
  await expectPhoto(profileTile(page, 'My budget'));
  await openProfile(page, 'My budget');
  await expectPhoto(sidebarAvatar(page));

  await app.restart();
  await expectPhoto(profileTile(app.page, 'My budget'));
  await openProfileAfterRestart(app);
  await expectPhoto(sidebarAvatar(app.page));
  await goTo(app.page, 'Settings');
  const reopened = currentProfileForm(app.page);
  await expect(ownPhoto(reopened)).toHaveAttribute('aria-checked', 'true');
  await expectPhoto(ownPhoto(reopened));
  await expect(reopened.getByRole('button', { name: 'Save', exact: true })).toBeDisabled();
});

test('PHOTO-02 the welcome screen creates the first profile with a photo', async ({ app }) => {
  const page = app.page;
  await page.getByRole('radio', { name: 'English' }).click();
  await expect(page.getByText('PNG, JPEG or WebP, up to 5 MB')).toBeVisible();
  await addPhoto(page, page);
  await expectPhoto(ownPhoto(page));
  await page.getByLabel('Profile name').fill('Anna');
  await page.getByRole('button', { name: "Let's go" }).click();
  await skipOnboarding(page);
  await expectPhoto(sidebarAvatar(page));
  await expect(sidebar(page).getByText('Anna', { exact: true })).toBeVisible();
  const profile = lastProfile(app);
  expect(profile.avatar).toBe('photo');
  await app.close();
  expectStoredJpeg(readPhotoRows(profileDatabase(app, profile.id)));
});

test('PHOTO-03 Add profile with a photo; Esc closes only the crop dialog', async ({ app }) => {
  await startWithAccount(app.page);
  const page = app.page;
  await switchProfile(page);
  await page.getByRole('button', { name: 'Add profile', exact: true }).click();
  const form = newProfileForm(page);
  await expect(form).toBeVisible();
  await form.getByLabel('Profile name').fill('Ola');
  const dialog = await openCrop(page, form);
  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();
  await expect(form).toBeVisible();
  await expect(form.getByLabel('Profile name')).toHaveValue('Ola');
  await expect(ownPhoto(form)).toHaveCount(0);
  await addPhoto(page, form);
  await expectPhoto(ownPhoto(form));
  await form.getByRole('radio', { name: 'English', exact: true }).click();
  await form.getByRole('button', { name: 'Create profile' }).click();
  await expect(form).toBeHidden();
  await skipOnboarding(page);
  const accountForm = page.getByRole('form', { name: 'New account' });
  if (await accountForm.isVisible()) {
    await accountForm.getByRole('button', { name: 'Cancel', exact: true }).click();
    await expect(accountForm).toBeHidden();
  }
  await expect(sidebar(page).getByText('Ola', { exact: true })).toBeVisible();
  await expectPhoto(sidebarAvatar(page));
  const ola = readRegistry(app).profiles.find((p) => p.name === 'Ola')!;
  expect(ola.avatar).toBe('photo');
  await switchProfile(page);
  await expectPhoto(profileTile(page, 'Ola'));
  await expectOdi(profileTile(page, 'My budget'));
});

test('PHOTO-04 a wrong file type, a file over 5 MB and an unreadable image are refused and nothing is saved', async ({ app }) => {
  await startWithAccount(app.page);
  const page = app.page;
  const profile = lastProfile(app);
  await goTo(page, 'Settings');
  const form = currentProfileForm(page);
  const save = form.getByRole('button', { name: 'Save', exact: true });
  const refused = [
    { file: { name: 'odi.gif', mimeType: 'image/gif', buffer: Buffer.from('GIF89a\x01\x00\x01\x00\x80\x00\x00\x00\x00\x00\xff\xff\xff!\xf9\x04\x01\x00\x00\x00\x00,\x00\x00\x00\x00\x01\x00\x01\x00\x00\x02\x02D\x01\x00;', 'latin1') }, error: 'Choose a PNG, JPEG or WebP image.' },
    { file: { name: 'notes.txt', mimeType: 'text/plain', buffer: Buffer.from('not a picture') }, error: 'Choose a PNG, JPEG or WebP image.' },
    { file: { name: 'huge.png', mimeType: 'image/png', buffer: makePng(64, 64, fiveMegabytes + 1) }, error: 'The image is larger than 5 MB. Choose a smaller one.' },
    { file: { name: 'broken.png', mimeType: 'image/png', buffer: Buffer.from('this is not really a png file') }, error: 'This image cannot be read. Choose another file.' },
    { file: { name: 'cut.png', mimeType: 'image/png', buffer: makePng(64, 64).subarray(0, 40) }, error: 'This image cannot be read. Choose another file.' },
  ];
  for (const { file, error } of refused) {
    await photoInput(form).setInputFiles(file);
    await expect(form.getByRole('alert')).toHaveText(error);
    await expect(cropDialog(page)).toHaveCount(0);
    await expect(ownPhoto(form)).toHaveCount(0);
    await expect(form.getByRole('button', { name: 'Choose photo…' })).toBeVisible();
    await expect(save).toBeDisabled();
  }
  await expectOdi(sidebarAvatar(page));
  expect(lastProfile(app).avatar).toBe('odi-sage');

  const dialog = await openCrop(page, form, { name: 'exactly-5mb.png', mimeType: 'image/png', buffer: makePng(64, 64, fiveMegabytes) });
  await dialog.getByRole('button', { name: 'Cancel', exact: true }).click();
  await expect(dialog).toBeHidden();
  await expect(ownPhoto(form)).toHaveCount(0);

  await app.close();
  expect(readRegistry(app).profiles.find((p) => p.id === profile.id)!.avatar).toBe('odi-sage');
  expect(readPhotoRows(profileDatabase(app, profile.id))).toHaveLength(0);
});

test('PHOTO-04b in Polish the photo controls and the wrong type error are translated; the welcome screen saves the photo', async ({ app }) => {
  const page = app.page;
  await page.getByRole('radio', { name: 'Polski' }).click();
  await expect(page.getByText('PNG, JPEG lub WebP, do 5 MB')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Wybierz zdjęcie…' })).toBeVisible();
  await photoInput(page).setInputFiles({ name: 'notes.txt', mimeType: 'text/plain', buffer: Buffer.from('nie obraz') });
  await expect(page.getByRole('alert')).toHaveText('Wybierz obraz PNG, JPEG lub WebP.');
  await expect(cropDialog(page)).toHaveCount(0);
  await photoInput(page).setInputFiles({ name: 'huge.png', mimeType: 'image/png', buffer: makePng(64, 64, fiveMegabytes + 1) });
  await expect(page.getByRole('alert')).toHaveText('Obraz jest większy niż 5 MB. Wybierz mniejszy.');
  await photoInput(page).setInputFiles({ name: 'broken.png', mimeType: 'image/png', buffer: Buffer.from('to nie jest png') });
  await expect(page.getByRole('alert')).toHaveText('Nie można odczytać tego obrazu. Wybierz inny plik.');
  await expect(ownPhoto(page)).toHaveCount(0);

  const dialog = await openCrop(page, page);
  await expect(dialog.getByRole('heading', { name: 'Przytnij zdjęcie' })).toBeVisible();
  await expect(dialog.getByRole('button', { name: 'Położenie zdjęcia' })).toBeVisible();
  await expect(dialog.getByRole('slider', { name: 'Powiększenie' })).toBeVisible();
  await expect(dialog.getByRole('button', { name: 'Anuluj', exact: true })).toBeVisible();
  await dialog.getByRole('button', { name: 'Użyj zdjęcia', exact: true }).click();
  await expect(dialog).toBeHidden();
  await expect(page.getByRole('radio', { name: 'Własne zdjęcie' })).toHaveAttribute('aria-checked', 'true');
  await expect(page.getByRole('button', { name: 'Zmień zdjęcie…' })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Usuń zdjęcie' })).toBeVisible();
  await page.getByRole('button', { name: 'Zaczynamy' }).click();
  await skipOnboarding(page, 'Polski');
  await expectPhoto(sidebarAvatar(page));
  expect(lastProfile(app).avatar).toBe('photo');
});

test('PHOTO-05 Remove photo returns to Odi; saving deletes the stored photo', async ({ app }) => {
  await startWithAccount(app.page);
  const page = app.page;
  const profile = lastProfile(app);
  const form = await savePhotoInSettings(app);
  await form.getByRole('button', { name: 'Remove photo' }).click();
  await expect(ownPhoto(form)).toHaveCount(0);
  await expect(form.getByRole('radio', { name: 'Odi, sage' })).toHaveAttribute('aria-checked', 'true');
  await expect(form.getByRole('button', { name: 'Choose photo…' })).toBeVisible();
  await expect(form.getByRole('button', { name: 'Remove photo' })).toHaveCount(0);
  await expectPhoto(sidebarAvatar(page));
  await form.getByRole('button', { name: 'Save', exact: true }).click();
  await expect.poll(() => lastProfile(app).avatar).toBe('odi-sage');
  await expectOdi(sidebarAvatar(page));
  await app.close();
  expect(readPhotoRows(profileDatabase(app, profile.id))).toHaveLength(0);
  await app.launch();
  await expectOdi(profileTile(app.page, 'My budget'));
});

test('PHOTO-06 choosing an Odi avatar keeps the photo as a choice until Save, then deletes the stored photo', async ({ app }) => {
  await startWithAccount(app.page);
  const profile = lastProfile(app);
  await savePhotoInSettings(app);
  await app.close();
  expectStoredJpeg(readPhotoRows(profileDatabase(app, profile.id)));
  await app.launch();
  await openProfileAfterRestart(app);
  await goTo(app.page, 'Settings');
  const reopened = currentProfileForm(app.page);
  await reopened.getByRole('radio', { name: 'Odi, blue' }).click();
  await expect(ownPhoto(reopened)).toHaveAttribute('aria-checked', 'false');
  await expectPhoto(ownPhoto(reopened));
  await ownPhoto(reopened).click();
  await expect(ownPhoto(reopened)).toHaveAttribute('aria-checked', 'true');
  await reopened.getByRole('radio', { name: 'Odi, blue' }).click();
  await reopened.getByRole('button', { name: 'Save', exact: true }).click();
  await expect.poll(() => lastProfile(app).avatar).toBe('odi-blue');
  await expectOdi(sidebarAvatar(app.page));
  await expect(ownPhoto(reopened)).toHaveCount(0);
  await app.close();
  expect(readPhotoRows(profileDatabase(app, profile.id))).toHaveLength(0);
  await app.launch();
  await expectOdi(profileTile(app.page, 'My budget'));
});

test('PHOTO-07 export to .bbb and import as a new profile keeps the photo', async ({ app }) => {
  await startWithAccount(app.page);
  await savePhotoInSettings(app);
  const source = lastProfile(app);
  const path = app.file('photo-profile.bbb');
  app.env.BBB_E2E_DIALOG_PATH = path;
  await app.restart();
  const page = app.page;
  await page.getByRole('button', { name: 'Profile options: My budget', exact: true }).click();
  await page.getByRole('menu', { name: 'Profile options: My budget' }).getByRole('menuitem', { name: 'Export profile' }).click();
  await expect(page.getByRole('status').filter({ hasText: `Profile exported to ${path}` })).toBeVisible();
  expect(existsSync(path)).toBe(true);
  expectStoredJpeg(readPhotoRows(path));

  await page.getByRole('button', { name: 'Import profile', exact: true }).click();
  const dialog = importForm(page);
  await expect(dialog).toBeVisible();
  await expect(ownPhoto(dialog)).toHaveAttribute('aria-checked', 'true');
  await expectPhoto(ownPhoto(dialog));
  await dialog.getByLabel('Profile name').fill('Photo copy');
  await dialog.getByRole('button', { name: 'Import', exact: true }).click();
  await expect(dialog).toBeHidden();
  await expect(page.getByRole('status').filter({ hasText: 'Profile "Photo copy" imported' })).toBeVisible();
  await expectPhoto(profileTile(page, 'Photo copy'));
  await expectPhoto(profileTile(page, 'My budget'));
  const copy = readRegistry(app).profiles.find((p) => p.name === 'Photo copy')!;
  expect(copy.avatar).toBe('photo');
  expect(copy.id).not.toBe(source.id);
  await openProfile(page, 'Photo copy');
  await expectPhoto(sidebarAvatar(page));
  await app.close();
  expectStoredJpeg(readPhotoRows(profileDatabase(app, copy.id)));
  expectStoredJpeg(readPhotoRows(profileDatabase(app, source.id)));
});

test('PHOTO-08 a large source image is stored as a small 256x256 JPEG in the profile database', async ({ app }) => {
  await startWelcomeWithPhoto(app.page, pngFile(2400, 1800, 'large.png'));
  const profile = lastProfile(app);
  await app.close();
  const rows = readPhotoRows(profileDatabase(app, profile.id));
  expectStoredJpeg(rows);
  expect(rows[0].data.length).toBeLessThan(512 * 1024);
});

test('PHOTO-09 at 960x640 the welcome screen, Add profile with the photo row and the crop dialog fit with their buttons reachable', async ({ app }) => {
  const page = app.page;
  await page.setViewportSize({ width: 960, height: 640 });
  await page.getByRole('radio', { name: 'English' }).click();
  await openCrop(page, page);
  await expectCropDialogFits(page);
  await cropDialog(page).getByRole('button', { name: 'Use photo', exact: true }).click();
  await expect(cropDialog(page)).toBeHidden();
  for (const control of [
    page.getByLabel('Profile name'),
    ownPhoto(page),
    page.getByRole('button', { name: 'Change photo…' }),
    page.getByRole('button', { name: 'Remove photo' }),
    page.getByText('PNG, JPEG or WebP, up to 5 MB'),
    page.getByRole('button', { name: "Let's go" }),
    page.getByRole('button', { name: 'Import profile', exact: true }),
  ]) {
    await expectReachable(page, control);
  }
  await expectNoHorizontalScroll(page);
  await page.getByRole('button', { name: "Let's go" }).click();
  await skipOnboarding(page);
  await page.getByRole('form', { name: 'New account' }).getByRole('button', { name: 'Cancel' }).click();
  await switchProfile(page);

  await page.getByRole('button', { name: 'Add profile', exact: true }).click();
  const form = newProfileForm(page);
  await expect(form).toBeVisible();
  await openCrop(page, form);
  await expectCropDialogFits(page);
  await cropDialog(page).getByRole('button', { name: 'Use photo', exact: true }).click();
  await expect(cropDialog(page)).toBeHidden();
  for (const control of [
    form.getByRole('heading', { name: 'New profile' }),
    form.getByLabel('Profile name'),
    ownPhoto(form),
    form.getByRole('button', { name: 'Change photo…' }),
    form.getByRole('button', { name: 'Remove photo' }),
    form.getByRole('radio', { name: 'English', exact: true }),
    form.getByRole('button', { name: 'Cancel', exact: true }),
    form.getByRole('button', { name: 'Create profile' }),
  ]) {
    await expectReachable(page, control);
  }
  const formBox = (await form.boundingBox())!;
  expect(formBox.x).toBeGreaterThanOrEqual(0);
  expect(formBox.x + formBox.width).toBeLessThanOrEqual(960);
  await expectNoHorizontalScroll(page);
});

test('PHOTO-10 the backend refuses photo data that is not PNG, JPEG or WebP or is over 512 KB', async ({ app }) => {
  await startWithAccount(app.page);
  const page = app.page;
  const profile = lastProfile(app);
  const rename = (photo: number[] | null, avatar = 'photo') =>
    page.evaluate(
      async ({ id, avatar, photo }) => {
        try {
          await (window as unknown as { __TAURI_INTERNALS__: { invoke: (cmd: string, args: unknown) => Promise<unknown> } }).__TAURI_INTERNALS__.invoke('rename_profile', { id, name: 'My budget', avatar, photo });
          return 'ok';
        } catch (error) {
          return typeof error === 'string' ? error : JSON.stringify(error);
        }
      },
      { id: profile.id, avatar, photo },
    );
  const jpegLike = (length: number) => [0xff, 0xd8, 0xff, ...new Array(length - 3).fill(0)];
  expect(await rename(Array.from(Buffer.from('plain text, not an image')))).toContain('photo_invalid');
  expect(await rename(Array.from(Buffer.from('GIF89a......', 'latin1')))).toContain('photo_invalid');
  expect(await rename(jpegLike(512 * 1024 + 1))).toContain('photo_too_large');
  expect(await rename(null)).not.toBe('ok');
  expect(lastProfile(app).avatar).toBe('odi-sage');
  expect(await rename(jpegLike(512_000))).toBe('ok');
  expect(lastProfile(app).avatar).toBe('photo');
  await app.close();
  const rows = readPhotoRows(profileDatabase(app, profile.id));
  expect(rows).toHaveLength(1);
  expect(rows[0].mime).toBe('image/jpeg');
  expect(rows[0].data.length).toBe(512_000);
});

test('PHOTO-11 a registry saying photo without a stored photo shows the initials', async ({ app }) => {
  await startWithAccount(app.page);
  const page = app.page;
  await goTo(page, 'Settings');
  const form = currentProfileForm(page);
  await form.getByLabel('Profile name').fill('Anna Nowak');
  await addPhoto(page, form);
  await form.getByRole('button', { name: 'Save', exact: true }).click();
  await expect.poll(() => lastProfile(app).avatar).toBe('photo');
  const profile = lastProfile(app);
  await app.close();
  const db = new DatabaseSync(profileDatabase(app, profile.id));
  try {
    db.prepare('DELETE FROM profile_photo').run();
  } finally {
    db.close();
  }
  await app.launch();
  const tile = profileTile(app.page, 'Anna Nowak');
  await expect(tile).toBeVisible();
  await expect(tile.locator('img')).toHaveCount(0);
  await expect(tile).toContainText('AN');
  await openProfile(app.page, 'Anna Nowak');
  await expect(sidebarAvatar(app.page).locator('img')).toHaveCount(0);
  await expect(sidebarAvatar(app.page).getByText('AN', { exact: true })).toBeVisible();
});
