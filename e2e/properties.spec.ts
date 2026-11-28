import { DatabaseSync } from 'node:sqlite';
import { test, expect, type App } from './fixtures';
import { goTo, isoDate, kpi, lastProfile, openProfileAfterRestart, startApp, startWithAccount } from './helpers';
import type { Locator, Page } from '@playwright/test';

type Language = 'pl' | 'en';

const texts = {
  pl: {
    nav: 'Nieruchomości',
    title: 'Nieruchomości',
    settings: 'Ustawienia',
    toggle: /^Nieruchomości/,
    add: 'Dodaj nieruchomość',
    editTitle: 'Edytuj nieruchomość',
    emptyTitle: 'Dodaj pierwszą nieruchomość',
    emptyText: 'Mieszkanie, dom, działka albo lokal.',
    moduleOff: 'Moduł Nieruchomości jest wyłączony. Włącz go w Ustawieniach, w sekcji Moduły.',
    openSettings: 'Przejdź do Ustawień',
    rental: 'Na wynajem',
    ownUse: 'Do własnego użytku',
    archivedGroup: 'Zarchiwizowane',
    realEstate: 'Nieruchomość',
    other: 'Inne',
    name: 'Nazwa',
    kind: 'Rodzaj',
    role: 'Przeznaczenie',
    date: 'Data zakupu',
    price: 'Cena zakupu',
    currency: 'Waluta',
    notes: 'Notatki',
    save: 'Zapisz',
    cancel: 'Anuluj',
    edit: (name: string) => `Edytuj: ${name}`,
    archive: (name: string) => `Archiwizuj: ${name}`,
    restore: (name: string) => `Przywróć: ${name}`,
    showArchived: (count: number) => `Pokaż zarchiwizowane (${count})`,
    hideArchived: 'Ukryj zarchiwizowane',
    saved: 'Zapisano nieruchomość.',
    archived: (name: string) => `Zarchiwizowano: ${name}.`,
    restored: (name: string) => `Przywrócono: ${name}.`,
    nameRequired: 'Podaj nazwę.',
    nameTaken: 'Nieruchomość o tej nazwie już istnieje (także wśród zarchiwizowanych).',
  },
  en: {
    nav: 'Properties',
    title: 'Properties',
    settings: 'Settings',
    toggle: /^Properties/,
    add: 'Add property',
    editTitle: 'Edit property',
    emptyTitle: 'Add your first property',
    emptyText: 'A flat, a house, a plot or commercial premises.',
    moduleOff: 'The Properties module is off. Turn it on in Settings, under Modules.',
    openSettings: 'Go to Settings',
    rental: 'Rental',
    ownUse: 'Own use',
    archivedGroup: 'Archived',
    realEstate: 'Real estate',
    other: 'Other',
    name: 'Name',
    kind: 'Kind',
    role: 'Use',
    date: 'Purchase date',
    price: 'Purchase price',
    currency: 'Currency',
    notes: 'Notes',
    save: 'Save',
    cancel: 'Cancel',
    edit: (name: string) => `Edit: ${name}`,
    archive: (name: string) => `Archive: ${name}`,
    restore: (name: string) => `Restore: ${name}`,
    showArchived: (count: number) => `Show archived (${count})`,
    hideArchived: 'Hide archived',
    saved: 'Property saved.',
    archived: (name: string) => `Archived: ${name}.`,
    restored: (name: string) => `Restored: ${name}.`,
    nameRequired: 'Enter a name.',
    nameTaken: 'A property with this name already exists (also among archived ones).',
  },
};

interface PropertyData {
  name: string;
  kind?: 'realEstate' | 'other';
  role?: 'rental' | 'ownUse';
  date?: string;
  price?: string;
  currency?: string;
  notes?: string;
}

const flat: PropertyData = { name: 'Mieszkanie Wrocław', kind: 'realEstate', role: 'rental', date: '2019-03-15', price: '450000', currency: 'PLN', notes: '52 m2, 3 pokoje' };
const garage: PropertyData = { name: 'Garaż', kind: 'other', role: 'rental' };
const house: PropertyData = { name: 'Dom nad jeziorem', kind: 'realEstate', role: 'ownUse', date: '2010-06-01', price: '250000,50', currency: 'EUR' };

async function startPolish(page: Page) {
  await startApp(page, 'Polski');
  await page.getByRole('form', { name: 'Nowe konto' }).getByRole('button', { name: 'Anuluj' }).click();
  await expect(page.getByRole('form', { name: 'Nowe konto' })).toBeHidden();
}

function navLink(page: Page, language: Language = 'pl') {
  return page.getByRole('navigation').getByRole('link', { name: texts[language].nav, exact: true });
}

function moduleToggle(page: Page, language: Language = 'pl') {
  return page.getByRole('checkbox', { name: texts[language].toggle });
}

async function setModule(page: Page, on: boolean, language: Language = 'pl') {
  await goTo(page, texts[language].settings);
  const toggle = moduleToggle(page, language);
  if (on) await toggle.check();
  else await toggle.uncheck();
  await expect(toggle).toBeChecked({ checked: on });
}

async function openProperties(page: Page, language: Language = 'pl') {
  await navLink(page, language).click();
  await expect(page.getByRole('heading', { level: 1, name: texts[language].title, exact: true })).toBeVisible();
}

async function startWithModule(page: Page) {
  await startPolish(page);
  await setModule(page, true);
  await openProperties(page);
}

function headerAddButton(page: Page, language: Language = 'pl') {
  return page.locator('.page-head').getByRole('button', { name: texts[language].add, exact: true });
}

function propertyDialog(page: Page, language: Language = 'pl') {
  return page.getByRole('dialog', { name: new RegExp(`^(${texts[language].add}|${texts[language].editTitle})$`) });
}

function combo(dialog: Locator, label: string) {
  return dialog.getByRole('combobox', { name: new RegExp(`^${label}`) });
}

function group(page: Page, name: string) {
  return page.getByRole('region', { name, exact: true });
}

function row(scope: Page | Locator, name: string, language: Language = 'pl') {
  const page = 'goto' in scope ? scope : scope.page();
  return scope.getByRole('row').filter({ has: page.getByRole('button', { name: texts[language].edit(name), exact: true }) });
}

function toast(page: Page, text: string) {
  return page.getByRole('status').filter({ hasText: text }).last();
}

async function fillProperty(page: Page, data: PropertyData, language: Language = 'pl') {
  const t = texts[language];
  const dialog = propertyDialog(page, language);
  await dialog.getByLabel(t.name, { exact: true }).fill(data.name);
  if (data.kind) await combo(dialog, t.kind).selectOption({ label: t[data.kind] });
  if (data.role) await combo(dialog, t.role).selectOption({ label: t[data.role] });
  if (data.date !== undefined) await dialog.getByLabel(t.date, { exact: true }).fill(data.date);
  if (data.price !== undefined) await dialog.getByLabel(t.price, { exact: true }).fill(data.price);
  if (data.currency) await combo(dialog, t.currency).selectOption(data.currency);
  if (data.notes !== undefined) await dialog.getByLabel(t.notes, { exact: true }).fill(data.notes);
}

async function addProperty(page: Page, data: PropertyData, language: Language = 'pl') {
  const t = texts[language];
  await headerAddButton(page, language).click();
  const dialog = propertyDialog(page, language);
  await expect(dialog).toBeVisible();
  await fillProperty(page, data, language);
  await dialog.getByRole('button', { name: t.save, exact: true }).click();
  await expect(dialog).toBeHidden();
  await expect(toast(page, t.saved)).toBeVisible();
}

function answerDialogs(page: Page) {
  const state = { accept: true, messages: [] as string[] };
  page.on('dialog', (dialog) => {
    state.messages.push(dialog.message());
    void (state.accept ? dialog.accept() : dialog.dismiss());
  });
  return state;
}

async function groupNames(page: Page) {
  return (await page.locator('section.group > h2').allInnerTexts()).map((text) => text.trim());
}

async function rowNames(scope: Locator) {
  return (await scope.getByRole('rowheader').locator('.name').allInnerTexts()).map((text) => text.trim());
}

function cells(rowLocator: Locator) {
  return { date: rowLocator.getByRole('cell').nth(0), price: rowLocator.getByRole('cell').nth(1) };
}

async function invoke(page: Page, command: string, args: Record<string, unknown>) {
  return page.evaluate(
    async ({ command, args }) => {
      try {
        await (window as unknown as { __TAURI_INTERNALS__: { invoke: (cmd: string, args: unknown) => Promise<unknown> } }).__TAURI_INTERNALS__.invoke(command, args);
        return 'ok';
      } catch (error) {
        return typeof error === 'string' ? error : JSON.stringify(error);
      }
    },
    { command, args },
  );
}

async function listAssets(page: Page) {
  return page.evaluate(async () =>
    (window as unknown as { __TAURI_INTERNALS__: { invoke: (cmd: string, args: unknown) => Promise<unknown> } }).__TAURI_INTERNALS__.invoke('list_assets', { includeArchived: true }),
  ) as Promise<{ id: number; name: string; archived: boolean }[]>;
}

function profileDatabase(app: App) {
  return app.file('profiles', lastProfile(app).id, 'budget.db');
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

test('PROP-01 the Properties item appears and disappears with the module, without a restart; with the module off the route shows a note', async ({ page }) => {
  await startPolish(page);
  const nav = page.getByRole('navigation');
  await expect(navLink(page)).toHaveCount(0);
  await expect(nav.getByRole('link')).toHaveCount(6);

  await setModule(page, true);
  await expect(navLink(page)).toBeVisible();
  await expect(nav.getByRole('link')).toHaveCount(7);
  const names = (await nav.getByRole('link').allInnerTexts()).map((text) => text.trim());
  expect(names.indexOf('Nieruchomości')).toBe(names.indexOf('Konta i kursy') + 1);
  expect(names.indexOf('Import')).toBe(names.indexOf('Nieruchomości') + 1);
  await openProperties(page);
  await expect(page.getByText(texts.pl.moduleOff)).toHaveCount(0);

  await setModule(page, false);
  await expect(navLink(page)).toHaveCount(0);
  await expect(nav.getByRole('link')).toHaveCount(6);
  await page.goBack();
  await expect(page.getByRole('heading', { level: 1, name: texts.pl.title, exact: true })).toBeVisible();
  await expect(page.getByText(texts.pl.moduleOff)).toBeVisible();
  await expect(page.getByRole('button', { name: texts.pl.add })).toHaveCount(0);
  await expect(page.getByRole('heading', { name: texts.pl.emptyTitle })).toHaveCount(0);
  await page.getByRole('link', { name: texts.pl.openSettings, exact: true }).click();
  await expect(page.getByRole('heading', { level: 1, name: 'Ustawienia', exact: true })).toBeVisible();

  await moduleToggle(page).check();
  await expect(navLink(page)).toBeVisible();
});

test('PROP-02 the empty state and the add dialog defaults', async ({ page }) => {
  await startWithModule(page);
  const empty = page.getByRole('region', { name: texts.pl.emptyTitle });
  await expect(empty.getByRole('heading', { level: 2, name: texts.pl.emptyTitle })).toBeVisible();
  await expect(empty).toContainText(texts.pl.emptyText);
  await expect(empty.getByRole('button', { name: texts.pl.add, exact: true })).toBeVisible();
  await expect(page.locator('section.group')).toHaveCount(0);
  await expect(page.getByRole('button', { name: /^Pokaż zarchiwizowane/ })).toHaveCount(0);

  await headerAddButton(page).click();
  const dialog = page.getByRole('dialog', { name: texts.pl.add, exact: true });
  await expect(dialog).toBeVisible();
  await expect(dialog).toHaveAttribute('aria-modal', 'true');
  await expect(dialog.getByLabel('Nazwa', { exact: true })).toBeFocused();
  await expect(dialog.getByLabel('Nazwa', { exact: true })).toHaveValue('');
  await expect(combo(dialog, 'Rodzaj').locator('option:checked')).toHaveText('Nieruchomość');
  await expect(combo(dialog, 'Rodzaj').locator('option')).toHaveText(['Nieruchomość', 'Inne']);
  await expect(combo(dialog, 'Przeznaczenie').locator('option:checked')).toHaveText('Na wynajem');
  await expect(combo(dialog, 'Przeznaczenie').locator('option')).toHaveText(['Na wynajem', 'Do własnego użytku']);
  await expect(combo(dialog, 'Waluta')).toHaveValue('PLN');
  await expect(dialog.getByLabel('Data zakupu', { exact: true })).toHaveValue('');
  await expect(dialog.getByLabel('Cena zakupu', { exact: true })).toHaveValue('');
  await expect(dialog.getByLabel('Notatki', { exact: true })).toHaveValue('');
  await expect(dialog.getByRole('button', { name: 'Anuluj', exact: true })).toBeVisible();
  await expect(dialog.getByRole('button', { name: 'Zapisz', exact: true })).toBeVisible();
});

test('PROP-03 rental and own-use properties are grouped, sorted and shown with formatted values', async ({ page }) => {
  await startWithModule(page);
  await addProperty(page, flat);
  await expect(page.getByRole('heading', { name: texts.pl.emptyTitle })).toHaveCount(0);
  await addProperty(page, garage);
  await addProperty(page, house);

  expect(await groupNames(page)).toEqual(['Na wynajem', 'Do własnego użytku']);
  const rental = group(page, 'Na wynajem');
  const ownUse = group(page, 'Do własnego użytku');
  expect(await rowNames(rental)).toEqual(['Garaż', 'Mieszkanie Wrocław']);
  expect(await rowNames(ownUse)).toEqual(['Dom nad jeziorem']);
  for (const scope of [rental, ownUse]) {
    await expect(scope.getByRole('columnheader')).toHaveText(['Nazwa', 'Data zakupu', 'Cena zakupu', /Akcje/]);
  }

  const flatRow = row(rental, flat.name);
  await expect(flatRow.getByRole('rowheader')).toContainText(flat.name);
  await expect(flatRow.getByRole('rowheader')).toContainText('Nieruchomość · 52 m2, 3 pokoje');
  await expect(cells(flatRow).date).toHaveText('15.03.2019');
  await expect(cells(flatRow).price).toHaveText(/^450\s000\szł$/);
  await expect(flatRow.getByRole('button', { name: 'Archiwizuj: Mieszkanie Wrocław', exact: true })).toBeVisible();

  const garageRow = row(rental, garage.name);
  await expect(garageRow.getByRole('rowheader')).toHaveText(/^\s*Garaż\s*Inne\s*$/);
  await expect(cells(garageRow).date).toHaveText('–');
  await expect(cells(garageRow).price).toHaveText('–');

  const houseRow = row(ownUse, house.name);
  await expect(houseRow.getByRole('rowheader')).toHaveText(/^\s*Dom nad jeziorem\s*Nieruchomość\s*$/);
  await expect(cells(houseRow).date).toHaveText('01.06.2010');
  await expect(cells(houseRow).price).toHaveText(/^250\s000,50\s€$/);
});

test('PROP-04 editing a property shows its values and moves it when the use changes', async ({ page }) => {
  await startWithModule(page);
  await addProperty(page, flat);
  await addProperty(page, garage);

  await page.getByRole('button', { name: 'Edytuj: Mieszkanie Wrocław', exact: true }).click();
  const dialog = page.getByRole('dialog', { name: texts.pl.editTitle, exact: true });
  await expect(dialog).toBeVisible();
  await expect(dialog.getByLabel('Nazwa', { exact: true })).toHaveValue('Mieszkanie Wrocław');
  await expect(combo(dialog, 'Rodzaj').locator('option:checked')).toHaveText('Nieruchomość');
  await expect(combo(dialog, 'Przeznaczenie').locator('option:checked')).toHaveText('Na wynajem');
  await expect(dialog.getByLabel('Data zakupu', { exact: true })).toHaveValue('2019-03-15');
  await expect(dialog.getByLabel('Cena zakupu', { exact: true })).toHaveValue(/^450\s?000([,.]00)?$/);
  await expect(combo(dialog, 'Waluta')).toHaveValue('PLN');
  await expect(dialog.getByLabel('Notatki', { exact: true })).toHaveValue('52 m2, 3 pokoje');
  await dialog.getByRole('button', { name: 'Zapisz', exact: true }).click();
  await expect(dialog).toBeHidden();
  await expect(toast(page, texts.pl.saved)).toBeVisible();

  await page.getByRole('button', { name: 'Edytuj: Garaż', exact: true }).click();
  await expect(dialog).toBeVisible();
  await expect(combo(dialog, 'Rodzaj').locator('option:checked')).toHaveText('Inne');
  await expect(dialog.getByLabel('Data zakupu', { exact: true })).toHaveValue('');
  await expect(dialog.getByLabel('Cena zakupu', { exact: true })).toHaveValue('');
  await fillProperty(page, { name: 'Garaż podziemny', role: 'ownUse', date: '2021-01-10', price: '30000', notes: 'miejsce 12' });
  await dialog.getByRole('button', { name: 'Zapisz', exact: true }).click();
  await expect(dialog).toBeHidden();
  await expect(toast(page, texts.pl.saved)).toBeVisible();

  expect(await groupNames(page)).toEqual(['Na wynajem', 'Do własnego użytku']);
  expect(await rowNames(group(page, 'Na wynajem'))).toEqual(['Mieszkanie Wrocław']);
  const moved = row(group(page, 'Do własnego użytku'), 'Garaż podziemny');
  await expect(moved.getByRole('rowheader')).toContainText('Inne · miejsce 12');
  await expect(cells(moved).date).toHaveText('10.01.2021');
  await expect(cells(moved).price).toHaveText(/^30\s000\szł$/);
  await expect(page.getByRole('button', { name: 'Edytuj: Garaż', exact: true })).toHaveCount(0);
  const flatRow = row(group(page, 'Na wynajem'), flat.name);
  await expect(cells(flatRow).date).toHaveText('15.03.2019');
  await expect(cells(flatRow).price).toHaveText(/^450\s000\szł$/);
});

test('PROP-05 the dialog refuses an empty name and duplicate names, also of archived properties', async ({ page }) => {
  await startWithModule(page);
  const dialogs = answerDialogs(page);
  await addProperty(page, flat);
  await addProperty(page, garage);

  await headerAddButton(page).click();
  const dialog = propertyDialog(page);
  const name = dialog.getByLabel('Nazwa', { exact: true });
  const save = dialog.getByRole('button', { name: 'Zapisz', exact: true });
  await save.click();
  await expect(dialog).toBeVisible();
  expect(await name.evaluate((input: HTMLInputElement) => input.validity.valueMissing)).toBe(true);

  await name.fill('   ');
  await save.click();
  await expect(dialog.getByRole('alert')).toHaveText(texts.pl.nameRequired);
  await expect(dialog).toBeVisible();

  await name.fill('MIESZKANIE wrocław');
  await save.click();
  await expect(dialog.getByRole('alert')).toHaveText(texts.pl.nameTaken);
  await expect(dialog).toBeVisible();

  await expect(name).toHaveAttribute('maxlength', '80');
  await name.fill('');
  await name.pressSequentially('x'.repeat(85));
  await expect(name).toHaveValue('x'.repeat(80));

  const price = dialog.getByLabel('Cena zakupu', { exact: true });
  await price.pressSequentially('-100');
  await expect(price).toHaveValue('100');
  await dialog.getByRole('button', { name: 'Anuluj', exact: true }).click();
  await expect(dialog).toBeHidden();

  await page.getByRole('button', { name: 'Archiwizuj: Garaż', exact: true }).click();
  await expect(toast(page, texts.pl.archived('Garaż'))).toBeVisible();
  expect(dialogs.messages).toHaveLength(1);

  await headerAddButton(page).click();
  await fillProperty(page, { name: 'garaż' });
  await save.click();
  await expect(dialog.getByRole('alert')).toHaveText(texts.pl.nameTaken);
  await dialog.getByRole('button', { name: 'Anuluj', exact: true }).click();

  await page.getByRole('button', { name: 'Edytuj: Mieszkanie Wrocław', exact: true }).click();
  await fillProperty(page, { name: ' GARAŻ ' });
  await save.click();
  await expect(dialog.getByRole('alert')).toHaveText(texts.pl.nameTaken);
  await dialog.getByRole('button', { name: 'Anuluj', exact: true }).click();

  const stored = await listAssets(page);
  expect(stored.map((a) => a.name).sort()).toEqual(['Garaż', 'Mieszkanie Wrocław']);
  expect(await rowNames(group(page, 'Na wynajem'))).toEqual(['Mieszkanie Wrocław']);
});

test('PROP-05b the backend refuses a negative price, invalid dates, an unknown currency, a wrong role, an empty or taken name', async ({ page }) => {
  await startWithModule(page);
  await addProperty(page, flat);
  await addProperty(page, garage);
  const valid = { kind: 'real_estate', role: 'rental', name: 'Działka', purchase_date: null, purchase_price: null, currency: 'PLN', notes: '' };
  expect(await invoke(page, 'create_asset', { input: { ...valid, purchase_price: -100 } })).toContain('invalid_purchase_price');
  expect(await invoke(page, 'create_asset', { input: { ...valid, purchase_date: '2023-02-30' } })).toContain('invalid_date');
  expect(await invoke(page, 'create_asset', { input: { ...valid, purchase_date: '2023-1-5' } })).toContain('invalid_date');
  expect(await invoke(page, 'create_asset', { input: { ...valid, currency: 'XYZ' } })).toContain('unknown_currency');
  expect(await invoke(page, 'create_asset', { input: { ...valid, kind: 'vehicle', role: 'rental' } })).toContain('invalid_asset_role');
  expect(await invoke(page, 'create_asset', { input: { ...valid, name: '  ' } })).toContain('name_required');
  const stored = await listAssets(page);
  expect(stored.map((a) => a.name).sort()).toEqual(['Garaż', 'Mieszkanie Wrocław']);
  const garageId = stored.find((a) => a.name === 'Garaż')!.id;
  expect(await invoke(page, 'update_asset', { id: garageId, input: { ...valid, kind: 'other', name: 'mieszkanie WROCŁAW' } })).toContain('asset_name_taken');
  expect((await listAssets(page)).map((a) => a.name).sort()).toEqual(['Garaż', 'Mieszkanie Wrocław']);
});

test('PROP-06 archiving asks for confirmation; dismiss keeps the property, accept moves it out of the list', async ({ page }) => {
  await startWithModule(page);
  await addProperty(page, flat);
  await addProperty(page, garage);
  const dialogs = answerDialogs(page);

  dialogs.accept = false;
  await page.getByRole('button', { name: 'Archiwizuj: Garaż', exact: true }).click();
  await expect.poll(() => dialogs.messages.length).toBe(1);
  expect(dialogs.messages[0]).toContain('Garaż');
  await expect(row(page, 'Garaż')).toBeVisible();
  await expect(page.getByRole('status').filter({ hasText: 'Zarchiwizowano' })).toHaveCount(0);
  await expect(page.getByRole('button', { name: /^Pokaż zarchiwizowane/ })).toHaveCount(0);

  dialogs.accept = true;
  await page.getByRole('button', { name: 'Archiwizuj: Garaż', exact: true }).click();
  await expect.poll(() => dialogs.messages.length).toBe(2);
  await expect(toast(page, texts.pl.archived('Garaż'))).toBeVisible();
  await expect(row(page, 'Garaż')).toHaveCount(0);
  expect(await rowNames(group(page, 'Na wynajem'))).toEqual(['Mieszkanie Wrocław']);
  const toggle = page.getByRole('button', { name: texts.pl.showArchived(1), exact: true });
  await expect(toggle).toBeVisible();
  await expect(toggle).toHaveAttribute('aria-pressed', 'false');

  await page.getByRole('button', { name: 'Archiwizuj: Mieszkanie Wrocław', exact: true }).click();
  await expect(toast(page, texts.pl.archived('Mieszkanie Wrocław'))).toBeVisible();
  await expect(page.getByRole('heading', { level: 2, name: texts.pl.emptyTitle })).toBeVisible();
  await expect(page.locator('section.group')).toHaveCount(0);
  await expect(page.getByRole('button', { name: texts.pl.showArchived(2), exact: true })).toBeVisible();
});

test('PROP-07 show archived lists them in their own group, restore brings a property back', async ({ page }) => {
  await startWithModule(page);
  answerDialogs(page);
  await addProperty(page, flat);
  await addProperty(page, garage);
  await addProperty(page, house);
  await page.getByRole('button', { name: 'Archiwizuj: Mieszkanie Wrocław', exact: true }).click();
  await expect(toast(page, texts.pl.archived('Mieszkanie Wrocław'))).toBeVisible();

  const show = page.getByRole('button', { name: texts.pl.showArchived(1), exact: true });
  await show.click();
  const hide = page.getByRole('button', { name: texts.pl.hideArchived, exact: true });
  await expect(hide).toHaveAttribute('aria-pressed', 'true');
  expect(await groupNames(page)).toEqual(['Na wynajem', 'Do własnego użytku', 'Zarchiwizowane']);
  const archivedGroup = group(page, 'Zarchiwizowane');
  const archivedRow = row(archivedGroup, flat.name);
  await expect(archivedRow.getByRole('rowheader')).toContainText('Nieruchomość · Na wynajem · 52 m2, 3 pokoje');
  await expect(cells(archivedRow).date).toHaveText('15.03.2019');
  await expect(cells(archivedRow).price).toHaveText(/^450\s000\szł$/);
  await expect(archivedRow.getByRole('button', { name: 'Przywróć: Mieszkanie Wrocław', exact: true })).toBeVisible();
  await expect(archivedRow.getByRole('button', { name: 'Archiwizuj: Mieszkanie Wrocław', exact: true })).toHaveCount(0);

  await hide.click();
  await expect(page.getByRole('button', { name: texts.pl.showArchived(1), exact: true })).toHaveAttribute('aria-pressed', 'false');
  expect(await groupNames(page)).toEqual(['Na wynajem', 'Do własnego użytku']);

  await page.getByRole('button', { name: texts.pl.showArchived(1), exact: true }).click();
  await page.getByRole('button', { name: 'Przywróć: Mieszkanie Wrocław', exact: true }).click();
  await expect(toast(page, texts.pl.restored('Mieszkanie Wrocław'))).toBeVisible();
  expect(await groupNames(page)).toEqual(['Na wynajem', 'Do własnego użytku']);
  expect(await rowNames(group(page, 'Na wynajem'))).toEqual(['Garaż', 'Mieszkanie Wrocław']);
  await expect(cells(row(group(page, 'Na wynajem'), flat.name)).price).toHaveText(/^450\s000\szł$/);
  await expect(page.getByRole('button', { name: /^(Pokaż|Ukryj) zarchiwizowane/ })).toHaveCount(0);
});

test('PROP-08 Esc, Cancel and the scrim close the dialog without saving and focus returns to the opener', async ({ page }) => {
  await startWithModule(page);
  const dialog = propertyDialog(page);

  const header = headerAddButton(page);
  await header.click();
  await dialog.getByLabel('Nazwa', { exact: true }).fill('Nie zapisuj');
  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();
  await expect(header).toBeFocused();

  const emptyButton = page.getByRole('region', { name: texts.pl.emptyTitle }).getByRole('button', { name: texts.pl.add, exact: true });
  await emptyButton.click();
  await dialog.getByLabel('Nazwa', { exact: true }).fill('Nie zapisuj');
  await dialog.getByRole('button', { name: 'Anuluj', exact: true }).click();
  await expect(dialog).toBeHidden();
  await expect(emptyButton).toBeFocused();
  await expect(page.getByRole('heading', { level: 2, name: texts.pl.emptyTitle })).toBeVisible();
  expect(await listAssets(page)).toEqual([]);

  await addProperty(page, garage);
  const edit = page.getByRole('button', { name: 'Edytuj: Garaż', exact: true });
  await edit.click();
  await expect(dialog).toBeVisible();
  await dialog.getByLabel('Nazwa', { exact: true }).fill('Garaż zmieniony');
  await dialog.getByRole('heading', { name: texts.pl.editTitle }).click();
  await expect(dialog).toBeVisible();
  await page.mouse.click(5, 5);
  await expect(dialog).toBeHidden();
  await expect(edit).toBeFocused();
  await expect(page.getByRole('button', { name: 'Edytuj: Garaż zmieniony', exact: true })).toHaveCount(0);
  expect((await listAssets(page)).map((a) => a.name)).toEqual(['Garaż']);
});

test('PROP-09 properties, archived ones and the module setting survive a restart', async ({ app }) => {
  const page = app.page;
  await startWithModule(page);
  answerDialogs(page);
  await addProperty(page, flat);
  await addProperty(page, garage);
  await addProperty(page, house);
  await page.getByRole('button', { name: 'Archiwizuj: Garaż', exact: true }).click();
  await expect(toast(page, texts.pl.archived('Garaż'))).toBeVisible();

  await app.restart();
  await openProfileAfterRestart(app);
  const restarted = app.page;
  answerDialogs(restarted);
  await expect(navLink(restarted)).toBeVisible();
  await openProperties(restarted);
  expect(await groupNames(restarted)).toEqual(['Na wynajem', 'Do własnego użytku']);
  const flatRow = row(group(restarted, 'Na wynajem'), flat.name);
  await expect(flatRow.getByRole('rowheader')).toContainText('Nieruchomość · 52 m2, 3 pokoje');
  await expect(cells(flatRow).date).toHaveText('15.03.2019');
  await expect(cells(flatRow).price).toHaveText(/^450\s000\szł$/);
  const houseRow = row(group(restarted, 'Do własnego użytku'), house.name);
  await expect(cells(houseRow).date).toHaveText('01.06.2010');
  await expect(cells(houseRow).price).toHaveText(/^250\s000,50\s€$/);
  await expect(row(restarted, 'Garaż')).toHaveCount(0);

  await restarted.getByRole('button', { name: texts.pl.showArchived(1), exact: true }).click();
  await restarted.getByRole('button', { name: 'Przywróć: Garaż', exact: true }).click();
  await expect(toast(restarted, texts.pl.restored('Garaż'))).toBeVisible();
  expect(await rowNames(group(restarted, 'Na wynajem'))).toEqual(['Garaż', 'Mieszkanie Wrocław']);
});

test('PROP-10 an archived property leaves net worth and comes back when restored', async ({ app }) => {
  await startWithAccount(app.page);
  await setModule(app.page, true, 'en');
  await openProperties(app.page, 'en');
  await addProperty(app.page, { name: 'Flat A', role: 'rental' }, 'en');
  await expect(kpi(app.page, 'Net worth')).toContainText('1,000');

  await app.close();
  const db = new DatabaseSync(profileDatabase(app));
  try {
    const asset = db.prepare("SELECT id FROM assets WHERE name = 'Flat A'").get() as { id: number };
    db.prepare("INSERT INTO asset_valuations (asset_id, date, value, source) VALUES (?, ?, ?, 'manual')").run(asset.id, isoDate(new Date()), 50_000_000);
  } finally {
    db.close();
  }
  await app.launch();
  await openProfileAfterRestart(app);
  const page = app.page;
  answerDialogs(page);
  await expect(kpi(page, 'Net worth')).toContainText('501,000');

  await openProperties(page, 'en');
  await page.getByRole('button', { name: 'Archive: Flat A', exact: true }).click();
  await expect(toast(page, texts.en.archived('Flat A'))).toBeVisible();
  await expect(kpi(page, 'Net worth')).not.toContainText('501,000');
  await expect(kpi(page, 'Net worth')).toContainText('1,000');

  await page.getByRole('button', { name: texts.en.showArchived(1), exact: true }).click();
  await page.getByRole('button', { name: 'Restore: Flat A', exact: true }).click();
  await expect(toast(page, texts.en.restored('Flat A'))).toBeVisible();
  await expect(kpi(page, 'Net worth')).toContainText('501,000');
});

test('PROP-11 the Properties page in English', async ({ page }) => {
  await startApp(page);
  await page.getByRole('form', { name: 'New account' }).getByRole('button', { name: 'Cancel' }).click();
  await expect(navLink(page, 'en')).toHaveCount(0);
  await setModule(page, true, 'en');
  await openProperties(page, 'en');
  const t = texts.en;
  await expect(page.getByRole('heading', { level: 2, name: t.emptyTitle })).toBeVisible();
  await expect(page.getByRole('region', { name: t.emptyTitle })).toContainText(t.emptyText);

  await headerAddButton(page, 'en').click();
  const dialog = page.getByRole('dialog', { name: t.add, exact: true });
  await expect(dialog).toBeVisible();
  for (const label of [t.name, t.date, t.price, t.notes]) await expect(dialog.getByLabel(label, { exact: true })).toBeVisible();
  for (const label of [t.kind, t.role, t.currency]) await expect(combo(dialog, label)).toBeVisible();
  await expect(combo(dialog, t.kind).locator('option')).toHaveText(['Real estate', 'Other']);
  await expect(combo(dialog, t.role).locator('option')).toHaveText(['Rental', 'Own use']);
  await expect(combo(dialog, t.role).locator('option:checked')).toHaveText('Rental');
  await fillProperty(page, { name: 'City flat', date: '2019-03-15', price: '450000', notes: '52 m2' }, 'en');
  await dialog.getByRole('button', { name: t.save, exact: true }).click();
  await expect(dialog).toBeHidden();
  await expect(toast(page, t.saved)).toBeVisible();

  expect(await groupNames(page)).toEqual(['Rental']);
  const rental = group(page, 'Rental');
  await expect(rental.getByRole('columnheader')).toHaveText(['Name', 'Purchase date', 'Purchase price', /Actions/]);
  const flatRow = row(rental, 'City flat', 'en');
  await expect(flatRow.getByRole('rowheader')).toContainText('Real estate · 52 m2');
  await expect(cells(flatRow).date).toHaveText('15/03/2019');
  await expect(cells(flatRow).price).toHaveText(/^PLN\s450,000$/);

  await headerAddButton(page, 'en').click();
  await fillProperty(page, { name: 'CITY FLAT' }, 'en');
  await dialog.getByRole('button', { name: t.save, exact: true }).click();
  await expect(dialog.getByRole('alert')).toHaveText(t.nameTaken);
  await dialog.getByRole('button', { name: t.cancel, exact: true }).click();

  const dialogs = answerDialogs(page);
  await page.getByRole('button', { name: t.archive('City flat'), exact: true }).click();
  await expect.poll(() => dialogs.messages.length).toBe(1);
  expect(dialogs.messages[0]).toContain('City flat');
  expect(dialogs.messages[0]).toMatch(/^Archive /);
  await expect(toast(page, t.archived('City flat'))).toBeVisible();
  await page.getByRole('button', { name: t.showArchived(1), exact: true }).click();
  await expect(page.getByRole('button', { name: t.hideArchived, exact: true })).toBeVisible();
  expect(await groupNames(page)).toEqual(['Archived']);
  await expect(row(group(page, 'Archived'), 'City flat', 'en').getByRole('rowheader')).toContainText('Real estate · Rental · 52 m2');
  await page.getByRole('button', { name: t.restore('City flat'), exact: true }).click();
  await expect(toast(page, t.restored('City flat'))).toBeVisible();
  expect(await groupNames(page)).toEqual(['Rental']);
});

async function expectListFits(page: Page, names: string[]) {
  await expect(page.getByRole('status')).toHaveCount(0, { timeout: 15_000 });
  const overflow = await page.evaluate(() => ({
    page: document.documentElement.scrollWidth - window.innerWidth,
    tables: [...document.querySelectorAll('section.group .table-card')].map((element) => element.scrollWidth - element.clientWidth),
  }));
  test.info().annotations.push({ type: `overflow with ${names.join(', ')}`, description: JSON.stringify(overflow) });
  expect.soft(overflow.page).toBeLessThanOrEqual(0);
  for (const table of overflow.tables) expect.soft(table).toBeLessThanOrEqual(1);
  for (const name of names) {
    for (const button of [page.getByRole('button', { name: `Edytuj: ${name}`, exact: true }), page.getByRole('button', { name: `Archiwizuj: ${name}`, exact: true })]) {
      await button.scrollIntoViewIfNeeded();
      await expectInViewport(page, button);
      await expectUncovered(button);
    }
  }
}

test('PROP-12 at 960x640 the list and the dialog do not overflow and their controls stay reachable', async ({ page }) => {
  await startWithModule(page);
  await page.setViewportSize({ width: 960, height: 640 });
  await addProperty(page, flat);
  await addProperty(page, house);
  await expectListFits(page, [flat.name, house.name]);

  const longName = 'Mieszkanie przy bardzo długiej ulicy Testowej numer sto dwadzieścia trzy';
  const longNotes = 'Lokal mieszkalny 74 m2 na trzecim piętrze, z balkonem, piwnicą i miejscem postojowym w garażu podziemnym';
  await addProperty(page, { name: longName, date: '2015-09-30', price: '1234567,89', notes: longNotes });
  await addProperty(page, { name: 'Działka', role: 'ownUse', notes: longNotes });
  await expectListFits(page, [longName, 'Działka']);
  await expect(cells(row(page, longName)).price).toHaveText(/^1\s234\s567,89\szł$/);

  await headerAddButton(page).click();
  const dialog = propertyDialog(page);
  await expect(dialog).toBeVisible();
  await expectInViewport(page, dialog);
  for (const control of [
    dialog.getByRole('heading', { name: texts.pl.add }),
    dialog.getByLabel('Nazwa', { exact: true }),
    dialog.getByRole('button', { name: 'Anuluj', exact: true }),
    dialog.getByRole('button', { name: 'Zapisz', exact: true }),
  ]) {
    await expectInViewport(page, control);
    await expectUncovered(control);
  }
  expect(await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth)).toBeLessThanOrEqual(0);
});
