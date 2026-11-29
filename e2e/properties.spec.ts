import { DatabaseSync } from 'node:sqlite';
import { test, expect, type App } from './fixtures';
import { firstOfMonth, goTo, isoDate, kpi, lastProfile, openProfileAfterRestart, startApp, startWithAccount } from './helpers';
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
    disposedGroup: 'Sprzedane i przekazane',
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
    sell: (name: string) => `Sprzedaj: ${name}`,
    handOver: (name: string) => `Przekaż: ${name}`,
    undoSale: (name: string) => `Cofnij sprzedaż: ${name}`,
    undoHandOver: (name: string) => `Cofnij przekazanie: ${name}`,
    handOverTitle: 'Przekaż nieruchomość',
    handOverDate: 'Data przekazania',
    handOverSubmit: 'Przekaż',
    handedOverStatus: (date: string) => `przekazana ${date}`,
    undoHandOverConfirm: (name: string) => `Cofnąć przekazanie „${name}”? Nieruchomość wróci na listę.`,
    saved: 'Zapisano nieruchomość.',
    handedOver: (name: string) => `Przekazano: ${name}.`,
    undone: (name: string) => `Cofnięto: ${name}. Nieruchomość wróciła na listę.`,
    nameRequired: 'Podaj nazwę.',
    nameTaken: 'Nieruchomość o tej nazwie już istnieje (także wśród sprzedanych i przekazanych).',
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
    disposedGroup: 'Sold and handed over',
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
    sell: (name: string) => `Sell: ${name}`,
    handOver: (name: string) => `Hand over: ${name}`,
    undoSale: (name: string) => `Undo sale: ${name}`,
    undoHandOver: (name: string) => `Undo hand-over: ${name}`,
    handOverTitle: 'Hand over property',
    handOverDate: 'Hand-over date',
    handOverSubmit: 'Hand over',
    handedOverStatus: (date: string) => `handed over on ${date}`,
    undoHandOverConfirm: (name: string) => `Undo the hand-over of "${name}"? The property returns to the list.`,
    saved: 'Property saved.',
    handedOver: (name: string) => `Handed over: ${name}.`,
    undone: (name: string) => `Undone: ${name}. The property is back on the list.`,
    nameRequired: 'Enter a name.',
    nameTaken: 'A property with this name already exists (also among sold and handed-over ones).',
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
  return { value: rowLocator.getByRole('cell').nth(0), purchase: rowLocator.getByRole('rowheader').locator('.purchase') };
}

const rentalHeaders = { pl: ['Nazwa', 'Wartość', 'Przychody', 'Koszty', 'Wynik', /Akcje/], en: ['Name', 'Value', 'Income', 'Costs', 'Result', /Actions/] };
const ownUseHeaders = { pl: ['Nazwa', 'Wartość', 'Koszt utrzymania', /Akcje/], en: ['Name', 'Value', 'Cost of living', /Actions/] };
const disposedHeaders = { pl: ['Nazwa', 'Wartość', 'Stan', 'W tym miesiącu', /Akcje/], en: ['Name', 'Value', 'Status', 'This month', /Actions/] };

async function handOver(page: Page, name: string, language: Language = 'pl', date?: string) {
  const t = texts[language];
  await page.getByRole('button', { name: t.handOver(name), exact: true }).click();
  const dialog = page.getByRole('dialog', { name: t.handOverTitle, exact: true });
  await expect(dialog).toBeVisible();
  if (date) await dialog.getByLabel(t.handOverDate, { exact: true }).fill(date);
  await dialog.getByRole('button', { name: t.handOverSubmit, exact: true }).click();
  await expect(dialog).toBeHidden();
  await expect(toast(page, t.handedOver(name))).toBeVisible();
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
  ) as Promise<{ id: number; name: string; archived: boolean; disposal: string | null }[]>;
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

test('MOD-03 Settings > Modules: Properties has no in-progress suffix and opens its page; Vehicles and Goals are still in progress', async ({ page }) => {
  await startPolish(page);
  await goTo(page, texts.pl.settings);
  const hint = (name: string) => page.locator('label.toggle').filter({ has: page.getByText(name, { exact: true }) }).locator('small');
  const soon = 'Moduł w przygotowaniu';

  await expect(hint('Nieruchomości')).toHaveText('Koszty i przychody osobno dla każdego mieszkania i domu.');
  await expect(hint('Nieruchomości')).not.toContainText('w przygotowaniu');
  await expect(hint('Pożyczki i leasing')).toHaveText('Pożyczki w obie strony oraz umowy leasingu.');
  await expect(hint('Pojazdy')).toHaveText(`Koszty aut, tankowania, spalanie i przypomnienia. · ${soon}`);
  await expect(hint('Cele')).toHaveText(`Odkładanie na konkretne cele, np. wakacje. · ${soon}`);

  await moduleToggle(page).check();
  await expect(moduleToggle(page)).toBeChecked();
  await expect(navLink(page)).toBeVisible();
  await openProperties(page);
  await expect(page.getByText(texts.pl.moduleOff)).toHaveCount(0);
  await expect(page.getByRole('heading', { name: texts.pl.emptyTitle })).toBeVisible();
});

test('PROP-02 the empty state and the add dialog defaults', async ({ page }) => {
  await startWithModule(page);
  const empty = page.getByRole('region', { name: texts.pl.emptyTitle });
  await expect(empty.getByRole('heading', { level: 2, name: texts.pl.emptyTitle })).toBeVisible();
  await expect(empty).toContainText(texts.pl.emptyText);
  await expect(empty.getByRole('button', { name: texts.pl.add, exact: true })).toBeVisible();
  await expect(page.locator('section.group')).toHaveCount(0);
  await expect(group(page, texts.pl.disposedGroup)).toHaveCount(0);
  await expect(page.getByRole('button', { name: /zarchiwizowane/i })).toHaveCount(0);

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
  await addProperty(page, { name: 'Altana', kind: 'other', role: 'ownUse', date: '2020-05-01' });
  await addProperty(page, { name: 'Działka', kind: 'other', role: 'ownUse', price: '80000' });

  expect(await groupNames(page)).toEqual(['Na wynajem', 'Do własnego użytku']);
  const rental = group(page, 'Na wynajem');
  const ownUse = group(page, 'Do własnego użytku');
  expect(await rowNames(rental)).toEqual(['Garaż', 'Mieszkanie Wrocław']);
  expect(await rowNames(ownUse)).toEqual(['Altana', 'Dom nad jeziorem', 'Działka']);
  await expect(rental.getByRole('columnheader')).toHaveText(rentalHeaders.pl);
  await expect(ownUse.getByRole('columnheader')).toHaveText(ownUseHeaders.pl);

  const flatRow = row(rental, flat.name);
  await expect(flatRow.getByRole('rowheader')).toContainText(flat.name);
  await expect(flatRow.getByRole('rowheader')).toContainText('Nieruchomość · 52 m2, 3 pokoje');
  await expect(cells(flatRow).purchase).toHaveText(/^Zakup: 15\.03\.2019 · 450\s000\szł$/);
  await expect(valueButton(cells(flatRow).value, flat.name)).toContainText(valuationTexts.pl.addValuation);
  await expect(flatRow.getByRole('button', { name: 'Sprzedaj: Mieszkanie Wrocław', exact: true })).toBeVisible();
  await expect(flatRow.getByRole('button', { name: 'Przekaż: Mieszkanie Wrocław', exact: true })).toBeVisible();
  await expect(page.getByRole('button', { name: /^Archiwizuj/ })).toHaveCount(0);

  const garageRow = row(rental, garage.name);
  await expect(garageRow.getByRole('rowheader')).toHaveText(/^\s*Garaż\s*Inne\s*$/);
  await expect(cells(garageRow).purchase).toHaveCount(0);
  await expect(garageRow.getByRole('rowheader')).not.toContainText('Zakup');

  const houseRow = row(ownUse, house.name);
  await expect(houseRow.getByRole('rowheader')).toHaveText(/^\s*Dom nad jeziorem\s*Nieruchomość\s*Zakup: 01\.06\.2010 · 250\s000,50\s€\s*$/);
  await expect(cells(houseRow).purchase).toHaveText(/^Zakup: 01\.06\.2010 · 250\s000,50\s€$/);
  await expect(cells(row(ownUse, 'Altana')).purchase).toHaveText('Zakup: 01.05.2020');
  await expect(cells(row(ownUse, 'Działka')).purchase).toHaveText(/^Zakup: 80\s000\szł$/);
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
  await expect(cells(moved).purchase).toHaveText(/^Zakup: 10\.01\.2021 · 30\s000\szł$/);
  await expect(page.getByRole('button', { name: 'Edytuj: Garaż', exact: true })).toHaveCount(0);
  const flatRow = row(group(page, 'Na wynajem'), flat.name);
  await expect(cells(flatRow).purchase).toHaveText(/^Zakup: 15\.03\.2019 · 450\s000\szł$/);
});

test('PROP-05 the dialog refuses an empty name and duplicate names, also of handed-over properties', async ({ page }) => {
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

  await handOver(page, 'Garaż');
  expect(dialogs.messages).toHaveLength(0);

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

test('PROP-06 hand over: Cancel and Esc keep the property; handing over moves it to its own group; the last one brings back the empty state', async ({ page }) => {
  await startWithModule(page);
  await addProperty(page, flat);
  await addProperty(page, garage);
  const dialogs = answerDialogs(page);
  const today = isoDate(new Date());
  const opener = page.getByRole('button', { name: texts.pl.handOver('Garaż'), exact: true });
  const dialog = page.getByRole('dialog', { name: texts.pl.handOverTitle, exact: true });

  await opener.click();
  await expect(dialog).toBeVisible();
  await expect(dialog).toContainText('Garaż');
  await expect(dialog.getByLabel(texts.pl.handOverDate, { exact: true })).toBeFocused();
  await expect(dialog.getByLabel(texts.pl.handOverDate, { exact: true })).toHaveValue(today);
  await expect(dialog.getByLabel('Notatka (opcjonalnie)', { exact: true })).toHaveValue('');
  await expect(dialog.getByLabel(/^Cena sprzedaży/)).toHaveCount(0);
  await expect(dialog.getByRole('combobox')).toHaveCount(0);
  await dialog.getByRole('button', { name: 'Anuluj', exact: true }).click();
  await expect(dialog).toBeHidden();
  await expect(opener).toBeFocused();
  await opener.click();
  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();
  await expect(opener).toBeFocused();
  await opener.click();
  await page.mouse.click(5, 5);
  await expect(dialog).toBeHidden();
  await expect(row(page, 'Garaż')).toBeVisible();
  await expect(page.getByRole('status').filter({ hasText: 'Przekazano' })).toHaveCount(0);
  await expect(group(page, texts.pl.disposedGroup)).toHaveCount(0);

  await opener.click();
  await dialog.getByLabel('Notatka (opcjonalnie)', { exact: true }).fill('Darowizna dla syna');
  await dialog.getByRole('button', { name: texts.pl.handOverSubmit, exact: true }).click();
  await expect(dialog).toBeHidden();
  await expect(toast(page, texts.pl.handedOver('Garaż'))).toBeVisible();
  expect(dialogs.messages).toHaveLength(0);
  expect(await rowNames(group(page, 'Na wynajem'))).toEqual(['Mieszkanie Wrocław']);
  expect(await groupNames(page)).toEqual(['Na wynajem', texts.pl.disposedGroup]);
  const disposedRow = row(group(page, texts.pl.disposedGroup), 'Garaż');
  await expect(disposedRow.getByRole('cell').nth(1).locator('.status')).toHaveText(texts.pl.handedOverStatus(shownDate(today)));
  await expect(disposedRow.getByRole('cell').nth(1).locator('.sub')).toHaveText('Darowizna dla syna');
  await expect(page.getByRole('button', { name: /zarchiwizowane/i })).toHaveCount(0);

  await handOver(page, flat.name);
  await expect(page.getByRole('heading', { level: 2, name: texts.pl.emptyTitle })).toBeVisible();
  expect(await groupNames(page)).toEqual([texts.pl.disposedGroup]);
  expect(await rowNames(group(page, texts.pl.disposedGroup))).toEqual(['Garaż', 'Mieszkanie Wrocław']);
});

test('PROP-07 the "Sold and handed over" group lists disposed properties with their status; undo asks and brings a property back', async ({ page }) => {
  await startWithModule(page);
  const dialogs = answerDialogs(page);
  await addProperty(page, flat);
  await addProperty(page, garage);
  await addProperty(page, house);
  await handOver(page, flat.name, 'pl', '2025-06-30');

  expect(await groupNames(page)).toEqual(['Na wynajem', 'Do własnego użytku', texts.pl.disposedGroup]);
  const disposedGroup = group(page, texts.pl.disposedGroup);
  const disposedRow = row(disposedGroup, flat.name);
  await expect(disposedRow.getByRole('rowheader')).toContainText('Nieruchomość · Na wynajem · 52 m2, 3 pokoje');
  await expect(disposedGroup.getByRole('columnheader')).toHaveText(disposedHeaders.pl);
  await expect(cells(disposedRow).purchase).toHaveText(/^Zakup: 15\.03\.2019 · 450\s000\szł$/);
  await expect(disposedRow.getByRole('cell').nth(1)).toHaveText(texts.pl.handedOverStatus('30.06.2025'));
  await expect(disposedRow.getByRole('cell').nth(2)).toHaveText('–');
  await expect(disposedRow.getByRole('button', { name: texts.pl.undoHandOver(flat.name), exact: true })).toBeVisible();
  await expect(disposedRow.getByRole('button', { name: texts.pl.undoHandOver(flat.name), exact: true })).toHaveText('Cofnij');
  await expect(disposedRow.getByRole('button', { name: texts.pl.sell(flat.name), exact: true })).toHaveCount(0);
  await expect(disposedRow.getByRole('button', { name: texts.pl.handOver(flat.name), exact: true })).toHaveCount(0);
  await expect(disposedRow.getByRole('link', { name: flat.name, exact: true })).toBeVisible();
  await expect(page.getByRole('button', { name: /zarchiwizowane/i })).toHaveCount(0);

  dialogs.accept = false;
  await disposedRow.getByRole('button', { name: texts.pl.undoHandOver(flat.name), exact: true }).click();
  await expect.poll(() => dialogs.messages.length).toBe(1);
  expect(dialogs.messages[0]).toBe(texts.pl.undoHandOverConfirm(flat.name));
  await expect(disposedRow).toBeVisible();
  await expect(page.getByRole('status').filter({ hasText: 'Cofnięto' })).toHaveCount(0);

  dialogs.accept = true;
  await disposedRow.getByRole('button', { name: texts.pl.undoHandOver(flat.name), exact: true }).click();
  await expect(toast(page, texts.pl.undone(flat.name))).toBeVisible();
  expect(await groupNames(page)).toEqual(['Na wynajem', 'Do własnego użytku']);
  expect(await rowNames(group(page, 'Na wynajem'))).toEqual(['Garaż', 'Mieszkanie Wrocław']);
  await expect(cells(row(group(page, 'Na wynajem'), flat.name)).purchase).toHaveText(/^Zakup: 15\.03\.2019 · 450\s000\szł$/);
  await expect(page.getByRole('button', { name: texts.pl.sell(flat.name), exact: true })).toBeVisible();
  const stored = (await listAssets(page)).find((a) => a.name === flat.name)!;
  expect([stored.archived, stored.disposal]).toEqual([false, null]);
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

test('PROP-09 properties, handed-over ones and the module setting survive a restart', async ({ app }) => {
  const page = app.page;
  await startWithModule(page);
  answerDialogs(page);
  await addProperty(page, flat);
  await addProperty(page, garage);
  await addProperty(page, house);
  await handOver(page, 'Garaż', 'pl', '2025-02-01');

  await app.restart();
  await openProfileAfterRestart(app);
  const restarted = app.page;
  answerDialogs(restarted);
  await expect(navLink(restarted)).toBeVisible();
  await openProperties(restarted);
  expect(await groupNames(restarted)).toEqual(['Na wynajem', 'Do własnego użytku', texts.pl.disposedGroup]);
  const flatRow = row(group(restarted, 'Na wynajem'), flat.name);
  await expect(flatRow.getByRole('rowheader')).toContainText('Nieruchomość · 52 m2, 3 pokoje');
  await expect(cells(flatRow).purchase).toHaveText(/^Zakup: 15\.03\.2019 · 450\s000\szł$/);
  const houseRow = row(group(restarted, 'Do własnego użytku'), house.name);
  await expect(cells(houseRow).purchase).toHaveText(/^Zakup: 01\.06\.2010 · 250\s000,50\s€$/);
  expect(await rowNames(group(restarted, 'Na wynajem'))).toEqual(['Mieszkanie Wrocław']);
  const disposedRow = row(group(restarted, texts.pl.disposedGroup), 'Garaż');
  await expect(disposedRow.getByRole('cell').nth(1)).toHaveText(texts.pl.handedOverStatus('01.02.2025'));

  await restarted.getByRole('button', { name: texts.pl.undoHandOver('Garaż'), exact: true }).click();
  await expect(toast(restarted, texts.pl.undone('Garaż'))).toBeVisible();
  expect(await rowNames(group(restarted, 'Na wynajem'))).toEqual(['Garaż', 'Mieszkanie Wrocław']);
  expect(await groupNames(restarted)).toEqual(['Na wynajem', 'Do własnego użytku']);
});

test('PROP-10 a handed-over property leaves net worth and comes back when the hand-over is undone', async ({ app }) => {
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
  await handOver(page, 'Flat A', 'en');
  await expect(kpi(page, 'Net worth')).not.toContainText('501,000');
  await expect(kpi(page, 'Net worth')).toContainText('1,000');

  await page.getByRole('button', { name: texts.en.undoHandOver('Flat A'), exact: true }).click();
  await expect(toast(page, texts.en.undone('Flat A'))).toBeVisible();
  await expect(kpi(page, 'Net worth')).toContainText('501,000');
});

test('PROP-11 the Properties page in English', async ({ page }) => {
  await startApp(page);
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
  await expect(rental.getByRole('columnheader')).toHaveText(rentalHeaders.en);
  const flatRow = row(rental, 'City flat', 'en');
  await expect(flatRow.getByRole('rowheader')).toContainText('Real estate · 52 m2');
  await expect(cells(flatRow).purchase).toHaveText(/^Purchased: 15\/03\/2019 · PLN\s450,000$/);
  await expect(flatRow.getByRole('button', { name: t.sell('City flat'), exact: true })).toHaveText('Sell');
  await expect(flatRow.getByRole('button', { name: t.handOver('City flat'), exact: true })).toHaveText('Hand over');

  await headerAddButton(page, 'en').click();
  await fillProperty(page, { name: 'CITY FLAT' }, 'en');
  await dialog.getByRole('button', { name: t.save, exact: true }).click();
  await expect(dialog.getByRole('alert')).toHaveText(t.nameTaken);
  await dialog.getByRole('button', { name: t.cancel, exact: true }).click();

  const dialogs = answerDialogs(page);
  await page.getByRole('button', { name: t.handOver('City flat'), exact: true }).click();
  const handOverDialog = page.getByRole('dialog', { name: t.handOverTitle, exact: true });
  await expect(handOverDialog.getByLabel(t.handOverDate, { exact: true })).toBeVisible();
  await expect(handOverDialog.getByLabel('Note (optional)', { exact: true })).toBeVisible();
  await expect(handOverDialog.getByRole('button', { name: t.cancel, exact: true })).toBeVisible();
  await handOverDialog.getByLabel(t.handOverDate, { exact: true }).fill('2025-04-03');
  await handOverDialog.getByRole('button', { name: t.handOverSubmit, exact: true }).click();
  await expect(toast(page, t.handedOver('City flat'))).toBeVisible();
  expect(await groupNames(page)).toEqual([t.disposedGroup]);
  const disposed = group(page, t.disposedGroup);
  await expect(disposed.getByRole('columnheader')).toHaveText(disposedHeaders.en);
  const disposedRow = row(disposed, 'City flat', 'en');
  await expect(disposedRow.getByRole('rowheader')).toContainText('Real estate · Rental · 52 m2');
  await expect(disposedRow.getByRole('cell').nth(1)).toHaveText(t.handedOverStatus('03/04/2025'));
  await expect(disposedRow.getByRole('button', { name: t.undoHandOver('City flat'), exact: true })).toHaveText('Undo');
  await page.getByRole('button', { name: t.undoHandOver('City flat'), exact: true }).click();
  await expect.poll(() => dialogs.messages.length).toBe(1);
  expect(dialogs.messages[0]).toBe(t.undoHandOverConfirm('City flat'));
  await expect(toast(page, t.undone('City flat'))).toBeVisible();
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
    for (const button of [valueButton(page, name), page.getByRole('button', { name: `Edytuj: ${name}`, exact: true }), page.getByRole('button', { name: `Sprzedaj: ${name}`, exact: true }), page.getByRole('button', { name: `Przekaż: ${name}`, exact: true })]) {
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
  await expect(cells(row(page, longName)).purchase).toHaveText(/^Zakup: 30\.09\.2015 · 1\s234\s567,89\szł$/);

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

const valuationTexts = {
  pl: {
    dialog: (name: string) => `Wyceny: ${name}`,
    newForm: 'Nowa wycena',
    editForm: 'Edytuj wycenę',
    date: 'Data wyceny',
    value: (currency: string) => `Wartość (${currency})`,
    add: 'Dodaj',
    save: 'Zapisz',
    cancelEdit: 'Anuluj edycję',
    close: 'Zamknij',
    history: 'Historia wycen',
    manual: 'Wycena',
    capitalised: 'Zwiększa wartość',
    addValuation: 'Dodaj wycenę',
    edit: (date: string) => `Edytuj wycenę z ${date}`,
    remove: (date: string) => `Usuń wycenę z ${date}`,
    empty: 'Brak wycen. Bez wyceny nieruchomość nie liczy się do majątku netto.',
    hint: /^Wartość to ostatnia wycena\./,
    saved: 'Wycena zapisana.',
    deleted: (date: string) => `Usunięto wycenę z ${date}.`,
    undo: 'Cofnij',
    restored: 'Przywrócono.',
    undoExpired: 'Tego nie można już cofnąć.',
    dateTaken: 'Wycena z tą datą już istnieje. Zmień ją na liście poniżej.',
    inFuture: 'Wycena nie może mieć daty z przyszłości.',
    netWorth: 'Majątek netto',
    columnValue: 'Wartość',
  },
  en: {
    dialog: (name: string) => `Valuations: ${name}`,
    newForm: 'New valuation',
    editForm: 'Edit valuation',
    date: 'Valuation date',
    value: (currency: string) => `Value (${currency})`,
    add: 'Add',
    save: 'Save',
    cancelEdit: 'Cancel editing',
    close: 'Close',
    history: 'Valuation history',
    manual: 'Valuation',
    capitalised: 'Increases value',
    addValuation: 'Add valuation',
    edit: (date: string) => `Edit valuation of ${date}`,
    remove: (date: string) => `Delete valuation of ${date}`,
    empty: 'No valuations yet. Without one the property does not count towards net worth.',
    hint: /^The value is the latest valuation\./,
    saved: 'Valuation saved.',
    deleted: (date: string) => `Valuation of ${date} deleted.`,
    undo: 'Undo',
    restored: 'Restored.',
    undoExpired: 'This can no longer be undone.',
    dateTaken: 'A valuation with this date already exists. Change it in the list below.',
    inFuture: 'A valuation cannot be dated in the future.',
    netWorth: 'Net worth',
    columnValue: 'Value',
  },
};

function escapeRegExp(text: string) {
  return text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
}

function spaced(text: string) {
  return new RegExp(`^${escapeRegExp(text).replace(/ /g, '\\s')}$`);
}

function normalise(text: string) {
  return text.replace(/\s+/g, ' ').trim();
}

function localDay(offset = 0) {
  const now = new Date();
  return isoDate(new Date(now.getFullYear(), now.getMonth(), now.getDate() + offset));
}

function shownDate(iso: string, language: Language = 'pl') {
  const [year, month, day] = iso.split('-');
  return language === 'pl' ? `${day}.${month}.${year}` : `${day}/${month}/${year}`;
}

function valueButton(scope: Page | Locator, name: string, language: Language = 'pl') {
  return scope.getByRole('button', { name: new RegExp(`^${escapeRegExp(valuationTexts[language].dialog(name))}`) });
}

function valuationsDialog(page: Page, name: string, language: Language = 'pl') {
  return page.getByRole('dialog', { name: valuationTexts[language].dialog(name), exact: true });
}

function valuationForm(dialog: Locator, language: Language = 'pl', editing = false) {
  const t = valuationTexts[language];
  return dialog.getByRole('form', { name: editing ? t.editForm : t.newForm, exact: true });
}

function valuationDate(scope: Locator, language: Language = 'pl') {
  return scope.getByLabel(valuationTexts[language].date, { exact: true });
}

function valuationValue(scope: Locator, language: Language = 'pl') {
  const label = escapeRegExp(valuationTexts[language].value('XXX')).replace('XXX', '[A-Z]{3}');
  return scope.getByLabel(new RegExp(`^${label}$`));
}

function netWorth(page: Page, language: Language = 'pl') {
  return kpi(page, valuationTexts[language].netWorth);
}

async function shownValue(page: Page, name: string, language: Language = 'pl') {
  const button = valueButton(page, name, language);
  return {
    value: normalise(await button.locator('.value').innerText()),
    asOf: normalise(await button.locator('.sub').innerText()),
  };
}

function historyBody(dialog: Locator, language: Language = 'pl') {
  return dialog.getByRole('region', { name: valuationTexts[language].history, exact: true }).locator('tbody tr');
}

async function historyRows(dialog: Locator, language: Language = 'pl') {
  const rows = await historyBody(dialog, language).evaluateAll((trs) =>
    trs.map((tr) => [...tr.children].slice(0, 3).map((cell) => (cell as HTMLElement).innerText)),
  );
  return rows.map((cellTexts) => cellTexts.map(normalise).join(' | '));
}

async function openValuations(page: Page, name: string, language: Language = 'pl') {
  await valueButton(page, name, language).click();
  const dialog = valuationsDialog(page, name, language);
  await expect(dialog).toBeVisible();
  return dialog;
}

async function addValuation(page: Page, dialog: Locator, date: string, value: string, language: Language = 'pl') {
  const t = valuationTexts[language];
  const form = valuationForm(dialog, language);
  await valuationDate(form, language).fill(date);
  await valuationValue(form, language).fill(value);
  await form.getByRole('button', { name: t.add, exact: true }).click();
  await expect(dialog.getByRole('button', { name: t.edit(shownDate(date, language)), exact: true })).toBeVisible();
  await expect(valuationValue(form, language)).toHaveValue('');
}

async function startWithFlat(page: Page) {
  await startWithModule(page);
  await addProperty(page, flat);
}

async function assetId(page: Page, name: string) {
  return (await listAssets(page)).find((asset) => asset.name === name)!.id;
}

async function storedValuations(page: Page, name: string) {
  const id = await assetId(page, name);
  const rows = (await page.evaluate(
    async (assetId) =>
      (window as unknown as { __TAURI_INTERNALS__: { invoke: (cmd: string, args: unknown) => Promise<unknown> } }).__TAURI_INTERNALS__.invoke('list_asset_valuations', { assetId }),
    id,
  )) as { date: string; value: number; source: string }[];
  return rows.map(({ date, value, source }) => ({ date, value, source }));
}

function seed(app: App, statements: (db: DatabaseSync) => void) {
  const db = new DatabaseSync(profileDatabase(app));
  try {
    statements(db);
  } finally {
    db.close();
  }
}

function seededAssetId(db: DatabaseSync, name: string) {
  return (db.prepare('SELECT id FROM assets WHERE name = ?').get(name) as { id: number }).id;
}

test('VAL-01 the first valuation: empty history, the form prefilled from the purchase, nothing saved until Add', async ({ page }) => {
  await startWithFlat(page);
  await addProperty(page, garage);
  const t = valuationTexts.pl;
  const flatRow = row(group(page, 'Na wynajem'), flat.name);
  await expect(valueButton(cells(flatRow).value, flat.name)).toContainText(t.addValuation);
  await expect(netWorth(page)).toHaveText(spaced('0 zł'));

  const opener = valueButton(page, flat.name);
  let dialog = await openValuations(page, flat.name);
  await expect(dialog).toHaveAttribute('aria-modal', 'true');
  const form = valuationForm(dialog);
  await expect(form).toBeVisible();
  await expect(valuationDate(form)).toBeFocused();
  await expect(valuationDate(form)).toHaveValue('2019-03-15');
  await expect(valuationValue(form)).toHaveValue(/^450\s?000([,.]00)?$/);
  await expect(dialog.getByLabel('Wartość (PLN)', { exact: true })).toBeVisible();
  await expect(dialog.getByRole('heading', { name: t.history, exact: true })).toBeVisible();
  await expect(dialog.getByText(t.empty, { exact: true })).toBeVisible();
  await expect(dialog.getByRole('button', { name: t.cancelEdit })).toHaveCount(0);
  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();
  await expect(opener).toBeFocused();
  expect(await storedValuations(page, flat.name)).toEqual([]);
  await expect(opener).toContainText(t.addValuation);

  dialog = await openValuations(page, flat.name);
  await valuationForm(dialog).getByRole('button', { name: t.add, exact: true }).click();
  await expect(toast(page, t.saved)).toBeVisible();
  await expect.poll(() => historyRows(dialog)).toEqual(['15.03.2019 | Wycena | 450 000 zł']);
  await expect(dialog.getByText(t.empty, { exact: true })).toHaveCount(0);
  await expect(valuationForm(dialog)).toBeVisible();
  await expect(valuationDate(dialog)).toHaveValue(isoDate(new Date()));
  await expect(valuationValue(dialog)).toHaveValue('');
  expect(await storedValuations(page, flat.name)).toEqual([{ date: '2019-03-15', value: 45_000_000, source: 'manual' }]);
  await expect(netWorth(page)).toHaveText(spaced('450 000 zł'));
  await dialog.getByRole('button', { name: t.close, exact: true }).click();
  await expect(dialog).toBeHidden();
  expect(await shownValue(page, flat.name)).toEqual({ value: '450 000 zł', asOf: 'z 15.03.2019' });

  dialog = await openValuations(page, garage.name);
  await expect(valuationDate(dialog)).toHaveValue(isoDate(new Date()));
  await expect(valuationValue(dialog)).toHaveValue('');
  await expect(dialog.getByText(t.empty, { exact: true })).toBeVisible();
});

test('VAL-02 valuations are listed newest first; the latest one is the value in the list and in net worth', async ({ page }) => {
  await startWithFlat(page);
  const t = valuationTexts.pl;
  const dialog = await openValuations(page, flat.name);
  await addValuation(page, dialog, '2021-01-10', '500000');
  await addValuation(page, dialog, '2024-06-30', '620000');
  await addValuation(page, dialog, '2022-05-01', '540000,50');
  expect(await historyRows(dialog)).toEqual(['30.06.2024 | Wycena | 620 000 zł', '01.05.2022 | Wycena | 540 000,50 zł', '10.01.2021 | Wycena | 500 000 zł']);
  for (const date of ['30.06.2024', '01.05.2022', '10.01.2021']) {
    await expect(dialog.getByRole('button', { name: t.edit(date), exact: true })).toBeVisible();
    await expect(dialog.getByRole('button', { name: t.remove(date), exact: true })).toBeVisible();
  }
  await expect(netWorth(page)).toHaveText(spaced('620 000 zł'));
  await page.keyboard.press('Escape');
  expect(await shownValue(page, flat.name)).toEqual({ value: '620 000 zł', asOf: 'z 30.06.2024' });
  await expect(cells(row(page, flat.name)).purchase).toHaveText(/^Zakup: 15\.03\.2019 · 450\s000\szł$/);
});

test('VAL-03 editing a valuation changes its value and can move its date; Cancel editing changes nothing', async ({ page }) => {
  await startWithFlat(page);
  const t = valuationTexts.pl;
  const dialog = await openValuations(page, flat.name);
  await addValuation(page, dialog, '2021-01-10', '500000');
  await addValuation(page, dialog, '2024-06-30', '620000');

  await dialog.getByRole('button', { name: t.edit('30.06.2024'), exact: true }).click();
  const editForm = valuationForm(dialog, 'pl', true);
  await expect(editForm).toBeVisible();
  await expect(valuationForm(dialog)).toHaveCount(0);
  await expect(valuationDate(editForm)).toHaveValue('2024-06-30');
  await expect(valuationValue(editForm)).toHaveValue(/^620\s?000([,.]00)?$/);
  await expect(editForm.getByRole('button', { name: t.save, exact: true })).toBeVisible();
  await expect(editForm.getByRole('button', { name: t.add, exact: true })).toHaveCount(0);
  await valuationValue(editForm).fill('650000');
  await editForm.getByRole('button', { name: t.save, exact: true }).click();
  await expect(toast(page, t.saved)).toBeVisible();
  await expect.poll(() => historyRows(dialog)).toEqual(['30.06.2024 | Wycena | 650 000 zł', '10.01.2021 | Wycena | 500 000 zł']);
  await expect(valuationForm(dialog)).toBeVisible();
  await expect(netWorth(page)).toHaveText(spaced('650 000 zł'));

  await dialog.getByRole('button', { name: t.edit('30.06.2024'), exact: true }).click();
  await valuationDate(editForm).fill('2025-01-15');
  await editForm.getByRole('button', { name: t.save, exact: true }).click();
  await expect.poll(() => historyRows(dialog)).toEqual(['15.01.2025 | Wycena | 650 000 zł', '10.01.2021 | Wycena | 500 000 zł']);
  await expect(dialog.getByRole('button', { name: t.edit('30.06.2024'), exact: true })).toHaveCount(0);

  await dialog.getByRole('button', { name: t.edit('10.01.2021'), exact: true }).click();
  await valuationValue(editForm).fill('1');
  await valuationDate(editForm).fill('2020-02-02');
  await editForm.getByRole('button', { name: t.cancelEdit, exact: true }).click();
  await expect(valuationForm(dialog)).toBeVisible();
  await expect(valuationValue(dialog)).toHaveValue('');
  expect(await historyRows(dialog)).toEqual(['15.01.2025 | Wycena | 650 000 zł', '10.01.2021 | Wycena | 500 000 zł']);
  expect(await storedValuations(page, flat.name)).toEqual([
    { date: '2025-01-15', value: 65_000_000, source: 'manual' },
    { date: '2021-01-10', value: 50_000_000, source: 'manual' },
  ]);
  await page.keyboard.press('Escape');
  expect(await shownValue(page, flat.name)).toEqual({ value: '650 000 zł', asOf: 'z 15.01.2025' });
});

test('VAL-04 a taken date, an empty value and backend errors are refused; zero is a valid value', async ({ page }) => {
  await startWithFlat(page);
  const t = valuationTexts.pl;
  const dialog = await openValuations(page, flat.name);
  await addValuation(page, dialog, '2019-03-15', '450000');
  await addValuation(page, dialog, '2021-01-10', '500000');
  const before = ['10.01.2021 | Wycena | 500 000 zł', '15.03.2019 | Wycena | 450 000 zł'];

  const form = valuationForm(dialog);
  await valuationDate(form).fill('2019-03-15');
  await valuationValue(form).fill('999');
  await form.getByRole('button', { name: t.add, exact: true }).click();
  await expect(dialog.getByRole('alert')).toHaveText(t.dateTaken);
  expect(await historyRows(dialog)).toEqual(before);

  await dialog.getByRole('button', { name: t.edit('10.01.2021'), exact: true }).click();
  const editForm = valuationForm(dialog, 'pl', true);
  await expect(dialog.getByRole('alert')).toHaveCount(0);
  await valuationDate(editForm).fill('2019-03-15');
  await editForm.getByRole('button', { name: t.save, exact: true }).click();
  await expect(dialog.getByRole('alert')).toHaveText(t.dateTaken);
  await expect(editForm).toBeVisible();
  expect(await historyRows(dialog)).toEqual(before);
  await editForm.getByRole('button', { name: t.cancelEdit, exact: true }).click();

  await valuationDate(form).fill('2020-01-01');
  await valuationValue(form).fill('');
  await form.getByRole('button', { name: t.add, exact: true }).click();
  expect(await valuationValue(form).evaluate((input: HTMLInputElement) => input.validity.valueMissing)).toBe(true);
  expect(await historyRows(dialog)).toEqual(before);
  await valuationValue(form).pressSequentially('-5');
  await expect(valuationValue(form)).toHaveValue('5');
  await valuationValue(form).fill('0');
  await form.getByRole('button', { name: t.add, exact: true }).click();
  await expect.poll(() => historyRows(dialog)).toEqual([before[0], '01.01.2020 | Wycena | 0 zł', before[1]]);

  const id = await assetId(page, flat.name);
  const save = (args: Record<string, unknown>) => invoke(page, 'save_asset_valuation', { assetId: id, originalDate: null, date: '2023-01-01', value: 100, today: localDay(), ...args });
  expect(await save({ value: -100 })).toContain('invalid_valuation_value');
  expect(await save({ date: '2023-02-30' })).toContain('invalid_date');
  expect(await save({ date: '2023-1-5' })).toContain('invalid_date');
  expect(await save({ date: '2021-01-10' })).toContain('valuation_date_taken');
  expect(await save({ originalDate: '2021-01-10', date: '2019-03-15' })).toContain('valuation_date_taken');
  expect(await save({ originalDate: '2000-01-01', date: '2000-01-02' })).toContain('not_found');
  expect(await save({ assetId: 99_999 })).toContain('not_found');
  expect(await invoke(page, 'delete_asset_valuation', { assetId: id, date: '2000-01-01' })).toContain('not_found');
  expect(await save({ date: localDay(1) })).toContain('valuation_in_future');
  expect(await save({ date: firstOfMonth(-2) })).toContain('valuation_in_future');
  expect(await save({ originalDate: '2021-01-10', date: localDay(1) })).toContain('valuation_in_future');
  expect(await save({ date: '2023-01-01', today: '2022-12-31' })).toContain('valuation_in_future');
  expect(await save({ date: '2099-02-30' })).toContain('invalid_date');
  expect(await invoke(page, 'save_asset_valuation', { assetId: id, originalDate: null, date: '2023-01-01', value: 100 })).not.toBe('ok');
  expect((await storedValuations(page, flat.name)).map((v) => `${v.date}=${v.value}`)).toEqual(['2021-01-10=50000000', '2020-01-01=0', '2019-03-15=45000000']);
});

test('VAL-05 deleting a valuation needs no confirmation and can be undone; Undo fails once the date is taken again', async ({ page }) => {
  await startWithFlat(page);
  const t = valuationTexts.pl;
  const dialogs = answerDialogs(page);
  const dialog = await openValuations(page, flat.name);
  await addValuation(page, dialog, '2021-01-10', '500000');
  await addValuation(page, dialog, '2024-06-30', '620000');
  await expect(netWorth(page)).toHaveText(spaced('620 000 zł'));

  await dialog.getByRole('button', { name: t.remove('30.06.2024'), exact: true }).click();
  const deleted = toast(page, t.deleted('30.06.2024'));
  await expect(deleted).toBeVisible();
  expect(dialogs.messages).toEqual([]);
  await expect.poll(() => historyRows(dialog)).toEqual(['10.01.2021 | Wycena | 500 000 zł']);
  await expect(netWorth(page)).toHaveText(spaced('500 000 zł'));
  await expect(dialog).toBeVisible();

  await deleted.getByRole('button', { name: t.undo, exact: true }).click();
  await expect(toast(page, t.restored)).toBeVisible();
  await expect.poll(() => historyRows(dialog)).toEqual(['30.06.2024 | Wycena | 620 000 zł', '10.01.2021 | Wycena | 500 000 zł']);
  await expect(netWorth(page)).toHaveText(spaced('620 000 zł'));
  await page.keyboard.press('Escape');
  expect(await shownValue(page, flat.name)).toEqual({ value: '620 000 zł', asOf: 'z 30.06.2024' });

  await openValuations(page, flat.name);
  await dialog.getByRole('button', { name: t.remove('30.06.2024'), exact: true }).click();
  const again = toast(page, t.deleted('30.06.2024'));
  await expect(again).toBeVisible();
  await addValuation(page, dialog, '2024-06-30', '700000');
  await again.getByRole('button', { name: t.undo, exact: true }).click();
  await expect(page.getByRole('alert').filter({ hasText: t.undoExpired }).last()).toBeVisible();
  await expect.poll(() => historyRows(dialog)).toEqual(['30.06.2024 | Wycena | 700 000 zł', '10.01.2021 | Wycena | 500 000 zł']);

  await dialog.getByRole('button', { name: t.remove('30.06.2024'), exact: true }).click();
  await expect(dialog.getByRole('button', { name: t.remove('30.06.2024'), exact: true })).toHaveCount(0);
  await dialog.getByRole('button', { name: t.remove('10.01.2021'), exact: true }).click();
  await expect(dialog.getByText(t.empty, { exact: true })).toBeVisible();
  await expect(netWorth(page)).toHaveText(spaced('0 zł'));
  expect(dialogs.messages).toEqual([]);
  await page.keyboard.press('Escape');
  await expect(valueButton(page, flat.name)).toContainText(t.addValuation);
});

test('VAL-06 a valuation cannot be dated after today; an old future row stays listed, counts from its date and can be deleted or moved to today (TST-023)', async ({ app }) => {
  await startWithFlat(app.page);
  const t = valuationTexts.pl;
  const today = localDay();
  const tomorrow = localDay(1);
  let dialog = await openValuations(app.page, flat.name);
  await addValuation(app.page, dialog, '2024-01-01', '500000');
  const form = valuationForm(dialog);
  await expect(valuationDate(form)).toHaveAttribute('max', today);
  await valuationDate(form).fill(tomorrow);
  await valuationValue(form).fill('700000');
  await form.getByRole('button', { name: t.add, exact: true }).click();
  expect(await valuationDate(form).evaluate((input: HTMLInputElement) => input.validity.rangeOverflow)).toBe(true);
  await expect(toast(app.page, t.saved)).toHaveCount(0);
  expect(await historyRows(dialog)).toEqual(['01.01.2024 | Wycena | 500 000 zł']);

  await valuationDate(form).evaluate((input: HTMLInputElement) => input.removeAttribute('max'));
  await valuationDate(form).fill(tomorrow);
  await form.getByRole('button', { name: t.add, exact: true }).click();
  await expect(dialog.getByRole('alert')).toHaveText(t.inFuture);
  expect(await historyRows(dialog)).toEqual(['01.01.2024 | Wycena | 500 000 zł']);
  expect(await storedValuations(app.page, flat.name)).toEqual([{ date: '2024-01-01', value: 50_000_000, source: 'manual' }]);
  await app.page.keyboard.press('Escape');

  const future = firstOfMonth(-2);
  const later = firstOfMonth(-3);
  await app.close();
  seed(app, (db) => {
    const insert = db.prepare("INSERT INTO asset_valuations (asset_id, date, value, source) VALUES (?, ?, ?, 'manual')");
    insert.run(seededAssetId(db, flat.name), future, 70_000_000);
    insert.run(seededAssetId(db, flat.name), later, 80_000_000);
  });
  await app.launch();
  await openProfileAfterRestart(app);
  const page = app.page;
  await expect(netWorth(page)).toHaveText(spaced('500 000 zł'));
  await openProperties(page);
  expect(await shownValue(page, flat.name)).toEqual({ value: '800 000 zł', asOf: `z ${shownDate(later)}` });

  dialog = await openValuations(page, flat.name);
  expect(await historyRows(dialog)).toEqual([
    `${shownDate(later)} | Wycena | 800 000 zł`,
    `${shownDate(future)} | Wycena | 700 000 zł`,
    '01.01.2024 | Wycena | 500 000 zł',
  ]);
  await dialog.getByRole('button', { name: t.remove(shownDate(later)), exact: true }).click();
  await expect(toast(page, t.deleted(shownDate(later)))).toBeVisible();
  await expect.poll(() => historyRows(dialog)).toEqual([`${shownDate(future)} | Wycena | 700 000 zł`, '01.01.2024 | Wycena | 500 000 zł']);
  await expect(netWorth(page)).toHaveText(spaced('500 000 zł'));

  await dialog.getByRole('button', { name: t.edit(shownDate(future)), exact: true }).click();
  const editForm = valuationForm(dialog, 'pl', true);
  await expect(valuationDate(editForm)).toHaveValue(future);
  await expect(valuationDate(editForm)).toHaveAttribute('max', today);
  await valuationValue(editForm).fill('710000');
  await editForm.getByRole('button', { name: t.save, exact: true }).click();
  expect(await valuationDate(editForm).evaluate((input: HTMLInputElement) => input.validity.rangeOverflow)).toBe(true);
  expect(await storedValuations(page, flat.name)).toEqual([
    { date: future, value: 70_000_000, source: 'manual' },
    { date: '2024-01-01', value: 50_000_000, source: 'manual' },
  ]);
  await valuationDate(editForm).fill(today);
  await editForm.getByRole('button', { name: t.save, exact: true }).click();
  await expect(toast(page, t.saved)).toBeVisible();
  await expect.poll(() => historyRows(dialog)).toEqual([`${shownDate(today)} | Wycena | 710 000 zł`, '01.01.2024 | Wycena | 500 000 zł']);
  await expect(netWorth(page)).toHaveText(spaced('710 000 zł'));
  await page.keyboard.press('Escape');
  expect(await shownValue(page, flat.name)).toEqual({ value: '710 000 zł', asOf: `z ${shownDate(today)}` });
});

test('VAL-07 capitalised amounts are listed read-only with a badge and added to the latest valuation', async ({ app }) => {
  await startWithFlat(app.page);
  await addProperty(app.page, garage);
  const t = valuationTexts.pl;
  const future = firstOfMonth(-2);
  const first = await openValuations(app.page, flat.name);
  await addValuation(app.page, first, '2024-01-01', '500000');
  await app.page.keyboard.press('Escape');

  await app.close();
  seed(app, (db) => {
    const insert = db.prepare("INSERT INTO asset_valuations (asset_id, date, value, source) VALUES (?, ?, ?, 'capitalised')");
    const flatId = seededAssetId(db, flat.name);
    insert.run(flatId, '2023-06-01', 200_000);
    insert.run(flatId, '2024-01-01', 100_000);
    insert.run(flatId, '2024-06-01', 1_850_000);
    insert.run(flatId, future, 5_000_000);
    const garageId = seededAssetId(db, garage.name);
    insert.run(garageId, '2025-03-01', 300_000);
    insert.run(garageId, '2025-04-01', 200_050);
  });
  await app.launch();
  await openProfileAfterRestart(app);
  const page = app.page;
  await expect(netWorth(page)).toHaveText(/^523\s50[01]\szł$/);
  await openProperties(page);
  expect(await shownValue(page, garage.name)).toEqual({ value: '5000,50 zł', asOf: 'z 01.04.2025' });
  expect(await shownValue(page, flat.name)).toEqual({ value: '568 500 zł', asOf: `z ${shownDate(future)}` });

  const dialog = await openValuations(page, flat.name);
  expect(await historyRows(dialog)).toEqual([
    `${shownDate(future)} | ${t.capitalised} | +50 000 zł`,
    `01.06.2024 | ${t.capitalised} | +18 500 zł`,
    '01.01.2024 | Wycena | 500 000 zł',
    `01.01.2024 | ${t.capitalised} | +1000 zł`,
    `01.06.2023 | ${t.capitalised} | +2000 zł`,
  ]);
  const rows = historyBody(dialog);
  for (const index of [0, 1, 3, 4]) await expect(rows.nth(index).getByRole('button')).toHaveCount(0);
  await expect(rows.nth(1).getByText(t.capitalised, { exact: true })).toBeVisible();
  await expect(rows.nth(2).getByRole('button')).toHaveCount(2);
  await expect(dialog.getByRole('button', { name: /^(Edytuj|Usuń) wycenę z / })).toHaveCount(2);

  await dialog.getByRole('button', { name: t.edit('01.01.2024'), exact: true }).click();
  await valuationValue(valuationForm(dialog, 'pl', true)).fill('600000');
  await valuationForm(dialog, 'pl', true).getByRole('button', { name: t.save, exact: true }).click();
  await expect.poll(() => historyRows(dialog)).toContain('01.01.2024 | Wycena | 600 000 zł');
  await expect(netWorth(page)).toHaveText(/^623\s50[01]\szł$/);
  await page.keyboard.press('Escape');
  expect(await shownValue(page, flat.name)).toEqual({ value: '668 500 zł', asOf: `z ${shownDate(future)}` });
});

test('VAL-08 a EUR property counts towards net worth at the rate for the day', async ({ app }) => {
  await startWithAccount(app.page);
  await setModule(app.page, true, 'en');
  await openProperties(app.page, 'en');
  await addProperty(app.page, { name: 'Lake house', currency: 'EUR' }, 'en');
  const dialog = await openValuations(app.page, 'Lake house', 'en');
  await expect(dialog.getByLabel('Value (EUR)', { exact: true })).toBeVisible();
  await addValuation(app.page, dialog, '2024-01-01', '100000', 'en');
  await app.page.keyboard.press('Escape');

  await app.close();
  seed(app, (db) => {
    db.prepare("DELETE FROM exchange_rates WHERE currency = 'EUR'").run();
    const insert = db.prepare("INSERT INTO exchange_rates (currency, date, rate, source) VALUES ('EUR', ?, ?, 'manual')");
    insert.run('2024-01-01', 4.0);
    insert.run(isoDate(new Date()), 4.25);
    insert.run(firstOfMonth(-2), 9.0);
  });
  await app.launch();
  await openProfileAfterRestart(app);
  const page = app.page;
  await expect(netWorth(page, 'en')).toHaveText(spaced('PLN 426,000'));
  await openProperties(page, 'en');
  expect(await shownValue(page, 'Lake house', 'en')).toEqual({ value: '€100,000', asOf: 'as of 01/01/2024' });
});

test('VAL-09 a handed-over property keeps its valuation history and its value button works', async ({ page }) => {
  await startWithFlat(page);
  const t = valuationTexts.pl;
  answerDialogs(page);
  let dialog = await openValuations(page, flat.name);
  await addValuation(page, dialog, '2024-01-01', '500000');
  await page.keyboard.press('Escape');
  await expect(netWorth(page)).toHaveText(spaced('500 000 zł'));

  await handOver(page, flat.name);
  await expect(netWorth(page)).toHaveText(spaced('0 zł'));
  const archivedGroup = group(page, texts.pl.disposedGroup);
  const opener = valueButton(archivedGroup, flat.name);
  await expect(opener).toBeVisible();
  expect(await shownValue(page, flat.name)).toEqual({ value: '500 000 zł', asOf: 'z 01.01.2024' });

  await opener.click();
  dialog = valuationsDialog(page, flat.name);
  await expect(dialog).toBeVisible();
  expect(await historyRows(dialog)).toEqual(['01.01.2024 | Wycena | 500 000 zł']);
  await addValuation(page, dialog, '2025-01-01', '520000');
  await expect(toast(page, t.saved)).toBeVisible();
  await dialog.getByRole('button', { name: t.edit('01.01.2024'), exact: true }).click();
  await valuationValue(valuationForm(dialog, 'pl', true)).fill('510000');
  await valuationForm(dialog, 'pl', true).getByRole('button', { name: t.save, exact: true }).click();
  await expect.poll(() => historyRows(dialog)).toEqual(['01.01.2025 | Wycena | 520 000 zł', '01.01.2024 | Wycena | 510 000 zł']);
  await dialog.getByRole('button', { name: t.close, exact: true }).click();
  await expect(opener).toBeFocused();
  expect(await shownValue(page, flat.name)).toEqual({ value: '520 000 zł', asOf: 'z 01.01.2025' });
  await expect(netWorth(page)).toHaveText(spaced('0 zł'));

  await page.getByRole('button', { name: texts.pl.undoHandOver(flat.name), exact: true }).click();
  await expect(toast(page, texts.pl.undone(flat.name))).toBeVisible();
  await expect(netWorth(page)).toHaveText(spaced('520 000 zł'));
});

test('VAL-10 Esc, Close and the scrim close the valuations dialog without saving and focus returns to the value button', async ({ page }) => {
  await startWithModule(page);
  await addProperty(page, garage);
  const t = valuationTexts.pl;
  const opener = valueButton(page, garage.name);

  let dialog = await openValuations(page, garage.name);
  await expect(valuationDate(dialog)).toBeFocused();
  await expect(dialog.getByText(t.hint)).toBeVisible();
  await valuationValue(dialog).fill('12345');
  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();
  await expect(opener).toBeFocused();

  dialog = await openValuations(page, garage.name);
  await expect(valuationValue(dialog)).toHaveValue('');
  await valuationValue(dialog).fill('12345');
  await dialog.getByRole('heading', { name: t.history, exact: true }).click();
  await expect(dialog).toBeVisible();
  await page.mouse.click(5, 5);
  await expect(dialog).toBeHidden();
  await expect(opener).toBeFocused();

  dialog = await openValuations(page, garage.name);
  await dialog.getByRole('button', { name: t.close, exact: true }).click();
  await expect(dialog).toBeHidden();
  await expect(opener).toBeFocused();
  expect(await storedValuations(page, garage.name)).toEqual([]);
  await expect(opener).toContainText(t.addValuation);
  await expect(page.getByRole('dialog')).toHaveCount(0);
});

test('VAL-11 valuations survive a restart', async ({ app }) => {
  await startWithFlat(app.page);
  const t = valuationTexts.pl;
  const dialog = await openValuations(app.page, flat.name);
  await addValuation(app.page, dialog, '2021-01-10', '500000');
  await addValuation(app.page, dialog, '2024-06-30', '620000,25');
  await app.page.keyboard.press('Escape');

  await app.restart();
  await openProfileAfterRestart(app);
  const page = app.page;
  await expect(netWorth(page)).toHaveText(spaced('620 000 zł'));
  await openProperties(page);
  expect(await shownValue(page, flat.name)).toEqual({ value: '620 000,25 zł', asOf: 'z 30.06.2024' });
  const restarted = await openValuations(page, flat.name);
  expect(await historyRows(restarted)).toEqual(['30.06.2024 | Wycena | 620 000,25 zł', '10.01.2021 | Wycena | 500 000 zł']);
  await restarted.getByRole('button', { name: t.remove('10.01.2021'), exact: true }).click();
  await expect(toast(page, t.deleted('10.01.2021'))).toBeVisible();
  await expect.poll(() => historyRows(restarted)).toEqual(['30.06.2024 | Wycena | 620 000,25 zł']);
});

test('VAL-12 valuations in English', async ({ page }) => {
  await startApp(page);
  await setModule(page, true, 'en');
  await openProperties(page, 'en');
  const t = valuationTexts.en;
  await addProperty(page, { name: 'City flat', date: '2019-03-15', price: '450000' }, 'en');
  await expect(group(page, 'Rental').getByRole('columnheader').nth(1)).toHaveText(t.columnValue);
  await expect(valueButton(page, 'City flat', 'en')).toContainText(t.addValuation);

  const dialog = await openValuations(page, 'City flat', 'en');
  const form = valuationForm(dialog, 'en');
  await expect(form).toBeVisible();
  await expect(dialog.getByLabel(t.date, { exact: true })).toHaveValue('2019-03-15');
  await expect(dialog.getByLabel('Value (PLN)', { exact: true })).toHaveValue(/^450,?000(\.00)?$/);
  await expect(dialog.getByRole('heading', { name: t.history, exact: true })).toBeVisible();
  await expect(dialog.getByText(t.empty, { exact: true })).toBeVisible();
  await expect(dialog.getByText(t.hint)).toBeVisible();
  await form.getByRole('button', { name: t.add, exact: true }).click();
  await expect(toast(page, t.saved)).toBeVisible();
  await expect.poll(() => historyRows(dialog, 'en')).toEqual(['15/03/2019 | Valuation | PLN 450,000']);

  await valuationDate(form, 'en').fill('2019-03-15');
  await valuationValue(form, 'en').fill('1');
  await form.getByRole('button', { name: t.add, exact: true }).click();
  await expect(dialog.getByRole('alert')).toHaveText(t.dateTaken);
  await expect(valuationDate(form, 'en')).toHaveAttribute('max', localDay());
  await valuationDate(form, 'en').evaluate((input: HTMLInputElement) => input.removeAttribute('max'));
  await valuationDate(form, 'en').fill(localDay(1));
  await valuationValue(form, 'en').fill('1');
  await form.getByRole('button', { name: t.add, exact: true }).click();
  await expect(dialog.getByRole('alert')).toHaveText(t.inFuture);
  expect(await historyRows(dialog, 'en')).toEqual(['15/03/2019 | Valuation | PLN 450,000']);

  await dialog.getByRole('button', { name: t.edit('15/03/2019'), exact: true }).click();
  const editForm = valuationForm(dialog, 'en', true);
  await expect(editForm).toBeVisible();
  await expect(editForm.getByRole('button', { name: t.save, exact: true })).toBeVisible();
  await editForm.getByRole('button', { name: t.cancelEdit, exact: true }).click();
  await expect(form).toBeVisible();

  await dialog.getByRole('button', { name: t.remove('15/03/2019'), exact: true }).click();
  const deleted = toast(page, t.deleted('15/03/2019'));
  await expect(deleted).toBeVisible();
  await deleted.getByRole('button', { name: t.undo, exact: true }).click();
  await expect(toast(page, t.restored)).toBeVisible();
  await expect.poll(() => historyRows(dialog, 'en')).toEqual(['15/03/2019 | Valuation | PLN 450,000']);
  await dialog.getByRole('button', { name: t.close, exact: true }).click();
  expect(await shownValue(page, 'City flat', 'en')).toEqual({ value: 'PLN 450,000', asOf: 'as of 15/03/2019' });
  await expect(netWorth(page, 'en')).toHaveText(spaced('PLN 450,000'));
});

test('VAL-13 at 960x640 long values fit in the list and in the valuations dialog', async ({ page }) => {
  await startWithModule(page);
  await page.setViewportSize({ width: 960, height: 640 });
  const t = valuationTexts.pl;
  const longName = 'Mieszkanie przy bardzo długiej ulicy Testowej numer sto dwadzieścia trzy';
  const longNotes = 'Lokal mieszkalny 74 m2 na trzecim piętrze, z balkonem, piwnicą i miejscem postojowym w garażu podziemnym';
  await addProperty(page, { name: longName, date: '2015-09-30', price: '1234567,89', notes: longNotes });
  await addProperty(page, { name: 'Działka', role: 'ownUse', notes: longNotes });
  const dialog = await openValuations(page, longName);
  for (const [date, value] of [['2015-09-30', '1234567,89'], ['2020-02-29', '2345678,12'], ['2024-12-31', '8765432,98'], ['2025-06-30', '9999999,99']]) {
    await addValuation(page, dialog, date, value);
  }
  await expectInViewport(page, dialog);
  const overflow = await dialog.evaluate((element) => ({
    dialog: element.scrollWidth - element.clientWidth,
    tables: [...element.querySelectorAll('table')].map((table) => table.scrollWidth - (table.parentElement as HTMLElement).clientWidth),
  }));
  test.info().annotations.push({ type: 'dialog overflow', description: JSON.stringify(overflow) });
  expect.soft(overflow.dialog).toBeLessThanOrEqual(0);
  for (const table of overflow.tables) expect.soft(table).toBeLessThanOrEqual(1);
  for (const control of [
    dialog.getByRole('heading', { name: t.dialog(longName) }),
    valuationDate(dialog),
    valuationValue(dialog),
    dialog.getByRole('button', { name: t.add, exact: true }),
    dialog.getByRole('button', { name: t.edit('30.06.2025'), exact: true }),
    dialog.getByRole('button', { name: t.remove('30.09.2015'), exact: true }),
    dialog.getByRole('button', { name: t.close, exact: true }),
  ]) {
    await control.scrollIntoViewIfNeeded();
    await expectInViewport(page, control);
    await expectUncovered(control);
  }
  expect(await historyRows(dialog)).toContain('30.06.2025 | Wycena | 9 999 999,99 zł');
  await dialog.getByRole('button', { name: t.close, exact: true }).click();
  expect(await shownValue(page, longName)).toEqual({ value: '9 999 999,99 zł', asOf: 'z 30.06.2025' });
  await expectListFits(page, [longName, 'Działka']);
});

function polishQuickAdd(page: Page) {
  return page.getByRole('dialog', { name: 'Nowa transakcja', exact: true });
}

test('PROP-14 with Quick add opened over the property dialog, the first Esc closes only Quick add, the second the property dialog (TST-022)', async ({ page }) => {
  await startWithModule(page);
  const header = headerAddButton(page);
  await header.click();
  const dialog = propertyDialog(page);
  await expect(dialog).toBeVisible();
  await dialog.getByLabel('Nazwa', { exact: true }).fill('Nie zapisuj');
  await dialog.getByRole('button', { name: 'Anuluj', exact: true }).focus();
  await page.keyboard.press('n');
  const quick = polishQuickAdd(page);
  await expect(quick).toBeVisible();

  await page.keyboard.press('Escape');
  await expect(quick).toBeHidden();
  await expect(dialog).toBeVisible();
  await expect(dialog.getByLabel('Nazwa', { exact: true })).toHaveValue('Nie zapisuj');

  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();
  await expect(page.getByRole('dialog')).toHaveCount(0);
  expect(await listAssets(page)).toEqual([]);
});

test('VAL-15 with Quick add opened over the valuations dialog, the first Esc closes only Quick add, the second the valuations dialog (TST-022)', async ({ page }) => {
  await startWithModule(page);
  await addProperty(page, garage);
  const t = valuationTexts.pl;
  const dialog = await openValuations(page, garage.name);
  await valuationValue(dialog).fill('12345');
  await dialog.getByRole('button', { name: t.close, exact: true }).focus();
  await page.keyboard.press('n');
  const quick = polishQuickAdd(page);
  await expect(quick).toBeVisible();

  await page.keyboard.press('Escape');
  await expect(quick).toBeHidden();
  await expect(dialog).toBeVisible();
  await expect(valuationValue(dialog)).toHaveValue('12345');

  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();
  await expect(page.getByRole('dialog')).toHaveCount(0);
  expect(await storedValuations(page, garage.name)).toEqual([]);
});
