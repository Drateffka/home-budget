import { test, expect } from './fixtures';
import { confirmation, goTo, isoDate, kpi, openFinanceSection, openFinanceSettings, startApp } from './helpers';
import type { Locator, Page } from '@playwright/test';

type Language = 'pl' | 'en';

const texts = {
  pl: {
    nav: 'Nieruchomości',
    title: 'Nieruchomości',
    settings: 'Ustawienia',
    toggle: /^Nieruchomości/,
    add: 'Dodaj nieruchomość',
    newTitle: 'Nowa nieruchomość',
    editTitle: 'Edytuj nieruchomość',
    emptyTitle: 'Dodaj pierwszą nieruchomość',
    emptyText: 'Mieszkanie, dom, działka albo lokal.',
    moduleOff: 'Moduł Nieruchomości jest wyłączony. Włącz go w Ustawieniach, w sekcji Moduły.',
    openSettings: 'Przejdź do Ustawień',
    rental: 'Na wynajem',
    ownUse: 'Do własnego użytku',
    disposedGroup: 'Sprzedane i przekazane',
    name: 'Nazwa',
    type: 'Typ',
    role: 'Przeznaczenie',
    date: 'Data zakupu',
    price: 'Cena zakupu',
    currency: 'Waluta',
    notes: 'Notatki',
    save: 'Zapisz',
    cancel: 'Anuluj',
    edit: (name: string) => `Edytuj: ${name}`,
    undoSale: (name: string) => `Cofnij sprzedaż: ${name}`,
    undoHandOver: (name: string) => `Cofnij przekazanie: ${name}`,
    handOverTitle: 'Przekaż nieruchomość',
    handOverDate: 'Data przekazania',
    handOverSubmit: 'Przekaż',
    handedOverStatus: (date: string) => `przekazana ${date}`,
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
    newTitle: 'New property',
    editTitle: 'Edit property',
    emptyTitle: 'Add your first property',
    emptyText: 'A flat, a house, a plot or commercial premises.',
    moduleOff: 'The Properties module is off. Turn it on in Settings, under Modules.',
    openSettings: 'Go to Settings',
    rental: 'Rental',
    ownUse: 'Own use',
    disposedGroup: 'Sold and handed over',
    name: 'Name',
    type: 'Type',
    role: 'Use',
    date: 'Purchase date',
    price: 'Purchase price',
    currency: 'Currency',
    notes: 'Notes',
    save: 'Save',
    cancel: 'Cancel',
    edit: (name: string) => `Edit: ${name}`,
    undoSale: (name: string) => `Undo sale: ${name}`,
    undoHandOver: (name: string) => `Undo hand-over: ${name}`,
    handOverTitle: 'Hand over property',
    handOverDate: 'Hand-over date',
    handOverSubmit: 'Hand over',
    handedOverStatus: (date: string) => `handed over on ${date}`,
    saved: 'Property saved.',
    handedOver: (name: string) => `Handed over: ${name}.`,
    undone: (name: string) => `Undone: ${name}. The property is back on the list.`,
    nameRequired: 'Enter a name.',
    nameTaken: 'A property with this name already exists (also among sold and handed-over ones).',
  },
};

interface PropertyData {
  name: string;
  type?: string;
  role?: 'rental' | 'ownUse';
  date?: string;
  price?: string;
  currency?: string;
  notes?: string;
}

const flat: PropertyData = { name: 'Mieszkanie Wrocław', type: 'Mieszkanie', role: 'rental', date: '2019-03-15', price: '450000', currency: 'PLN', notes: '52 m2, 3 pokoje' };
const garage: PropertyData = { name: 'Garaż', type: 'Działka', role: 'rental' };
const house: PropertyData = { name: 'Dom nad jeziorem', type: 'Dom', role: 'ownUse', date: '2010-06-01', price: '250000,50', currency: 'EUR' };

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
  return page.getByRole('dialog', { name: new RegExp(`^(${texts[language].newTitle}|${texts[language].editTitle})$`) });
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
  if (data.type) await combo(dialog, t.type).selectOption({ label: data.type });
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

async function groupNames(page: Page) {
  return (await page.locator('section.group > h2').allInnerTexts()).map((text) => text.trim());
}

async function rowNames(scope: Locator) {
  return (await scope.getByRole('rowheader').locator('.name').allInnerTexts()).map((text) => text.trim());
}

function gridHeaders(first: string) {
  return [first, ...Array.from({ length: 12 }, () => /^\p{L}{3,5}$/u), 'Razem', 'Średnio', 'Nakłady', /Akcje/];
}

function figureCells(rowLocator: Locator) {
  return rowLocator.locator('td.num');
}

function detailMeta(page: Page) {
  return page.locator('.page-head .meta');
}

async function openDetail(page: Page, name: string) {
  await openProperties(page);
  await page.getByRole('link', { name, exact: true }).click();
  await expect(page.getByRole('heading', { level: 1, name, exact: true })).toBeVisible();
}

async function listAssets(page: Page) {
  return page.evaluate(async () =>
    (window as unknown as { __TAURI_INTERNALS__: { invoke: (cmd: string, args: unknown) => Promise<unknown> } }).__TAURI_INTERNALS__.invoke('list_assets', { includeArchived: true }),
  ) as Promise<{ id: number; name: string; archived: boolean; disposal: string | null; value: number | null; value_date: string | null }[]>;
}

const valuationTexts = {
  pl: {
    dialog: (name: string) => `Wyceny · ${name}`,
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
    dialog: (name: string) => `Valuations · ${name}`,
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

function shownDate(iso: string, language: Language = 'pl') {
  const [year, month, day] = iso.split('-');
  return language === 'pl' ? `${day}.${month}.${year}` : `${day}/${month}/${year}`;
}

function updateButton(page: Page) {
  return page.getByRole('button', { name: 'Aktualizuj wartość', exact: true });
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

async function pageValue(page: Page) {
  const parts = await page
    .getByRole('region', { name: 'Wartość i zysk', exact: true })
    .locator('.card.stat')
    .first()
    .evaluate((card) => [...card.children].map((child) => (child as HTMLElement).innerText));
  return { label: normalise(parts[0] ?? ''), value: normalise(parts[1] ?? ''), asOf: normalise(parts[2] ?? '') };
}

async function storedValue(page: Page, name: string) {
  const asset = (await listAssets(page)).find((a) => a.name === name)!;
  return { value: asset.value, date: asset.value_date };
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
  await openDetail(page, name);
  await updateButton(page).click();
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

async function netWorthIn(page: Page, month: string) {
  const summary = (await page.evaluate(
    async (month) =>
      (window as unknown as { __TAURI_INTERNALS__: { invoke: (cmd: string, args: unknown) => Promise<unknown> } }).__TAURI_INTERNALS__.invoke('month_summary', { month }),
    month,
  )) as { net_worth: number };
  return summary.net_worth;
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

test('PROP-01 the Properties module shows its page without a restart; the empty state, the add dialog defaults, and rental and own-use properties grouped, sorted and formatted', async ({ page }) => {
  await startPolish(page);
  const nav = page.getByRole('navigation');
  await expect(navLink(page)).toHaveCount(0);
  await expect(nav.getByRole('link')).toHaveCount(4);

  await setModule(page, true);
  await expect(navLink(page)).toBeVisible();
  await expect(nav.getByRole('link')).toHaveCount(5);
  const names = (await nav.getByRole('link').allInnerTexts()).map((text) => text.trim());
  expect(names.indexOf('Nieruchomości')).toBe(names.indexOf('Konta i kursy') + 1);
  expect(names.indexOf('Ustawienia')).toBe(names.indexOf('Nieruchomości') + 1);
  await openProperties(page);
  await expect(page.getByText(texts.pl.moduleOff)).toHaveCount(0);

  await setModule(page, false);
  await expect(navLink(page)).toHaveCount(0);
  await expect(nav.getByRole('link')).toHaveCount(4);
  await page.goBack();
  await expect(page.getByRole('heading', { level: 1, name: texts.pl.title, exact: true })).toBeVisible();
  await expect(page.getByText(texts.pl.moduleOff)).toBeVisible();
  await expect(page.getByRole('button', { name: texts.pl.add })).toHaveCount(0);
  await expect(page.getByRole('heading', { name: texts.pl.emptyTitle })).toHaveCount(0);
  await page.getByRole('link', { name: texts.pl.openSettings, exact: true }).click();
  await expect(page.getByRole('heading', { level: 1, name: 'Ustawienia', exact: true })).toBeVisible();

  await moduleToggle(page).check();
  await expect(navLink(page)).toBeVisible();
  await openProperties(page);

  const empty = page.getByRole('region', { name: texts.pl.emptyTitle });
  await expect(empty.getByRole('heading', { level: 2, name: texts.pl.emptyTitle })).toBeVisible();
  await expect(empty).toContainText(texts.pl.emptyText);
  await expect(empty.getByRole('button', { name: texts.pl.add, exact: true })).toBeVisible();
  await expect(page.locator('section.group')).toHaveCount(0);
  await expect(group(page, texts.pl.disposedGroup)).toHaveCount(0);
  await expect(page.getByRole('button', { name: /zarchiwizowane/i })).toHaveCount(0);

  await headerAddButton(page).click();
  const dialog = page.getByRole('dialog', { name: texts.pl.newTitle, exact: true });
  await expect(dialog).toBeVisible();
  await expect(dialog).toHaveAttribute('aria-modal', 'true');
  await expect(dialog.getByLabel('Nazwa', { exact: true })).toBeFocused();
  await expect(dialog.getByLabel('Nazwa', { exact: true })).toHaveValue('');
  await expect(combo(dialog, 'Typ').locator('option:checked')).toHaveText('Mieszkanie');
  await expect(combo(dialog, 'Typ').locator('option')).toHaveText(['Mieszkanie', 'Dom', 'Bliźniak', 'Działka']);
  await expect(combo(dialog, 'Przeznaczenie').locator('option:checked')).toHaveText('Na wynajem');
  await expect(combo(dialog, 'Przeznaczenie').locator('option')).toHaveText(['Na wynajem', 'Do własnego użytku']);
  await expect(combo(dialog, 'Waluta')).toHaveValue('PLN');
  await expect(dialog.getByLabel('Data zakupu', { exact: true })).toHaveValue('');
  await expect(dialog.getByLabel('Cena zakupu', { exact: true })).toHaveValue('');
  await expect(dialog.getByLabel('Notatki', { exact: true })).toHaveValue('');
  await expect(combo(dialog, 'Zapłacono z konta').locator('option')).toHaveText(['–']);
  await expect(dialog.getByLabel('Data zakupu', { exact: true })).not.toHaveAttribute('required', /.*/);
  await expect(dialog.getByRole('button', { name: 'Anuluj', exact: true })).toBeVisible();
  await expect(dialog.getByRole('button', { name: 'Zapisz', exact: true })).toBeVisible();
  await dialog.getByRole('button', { name: 'Anuluj', exact: true }).click();
  await expect(dialog).toBeHidden();

  await addProperty(page, flat);
  await expect(page.getByRole('heading', { name: texts.pl.emptyTitle })).toHaveCount(0);
  await addProperty(page, garage);
  await addProperty(page, house);
  await addProperty(page, { name: 'Altana', type: 'Działka', role: 'ownUse', date: '2020-05-01' });
  await addProperty(page, { name: 'Działka', type: 'Działka', role: 'ownUse', price: '80000' });

  expect(await groupNames(page)).toEqual(['Na wynajem', 'Do własnego użytku']);
  const rental = group(page, 'Na wynajem');
  const ownUse = group(page, 'Do własnego użytku');
  expect(await rowNames(rental)).toEqual(['Garaż', 'Mieszkanie Wrocław']);
  expect(await rowNames(ownUse)).toEqual(['Altana', 'Dom nad jeziorem', 'Działka']);
  await expect(rental.getByRole('columnheader')).toHaveText(gridHeaders('Wynik'));
  await expect(ownUse.getByRole('columnheader')).toHaveText(gridHeaders('Koszty'));
  for (const table of [rental, ownUse]) {
    await expect(table.locator('thead th[aria-current="date"]')).toHaveCount(1);
    expect(await table.locator('thead th').evaluateAll((ths) => ths.findIndex((th) => th.getAttribute('aria-current') === 'date'))).toBe(12);
    await expect(table).not.toContainText('zł');
    await expect(table).not.toContainText('€');
  }
  await expect(page.getByRole('button', { name: /^(Wyceny · |Dodaj wycenę)/ })).toHaveCount(0);
  await expect(page.getByRole('columnheader', { name: /^(Wartość|Przychody)$/ })).toHaveCount(0);

  const flatRow = row(rental, flat.name);
  await expect(flatRow.getByRole('rowheader')).toHaveText(/^\s*Mieszkanie Wrocław\s*Mieszkanie\s*$/);
  await expect(figureCells(flatRow)).toHaveText(Array.from({ length: 15 }, () => '–'));
  await expect(flatRow.getByRole('button', { name: 'Rozwiń Mieszkanie Wrocław', exact: true })).toBeVisible();
  const editButton = flatRow.getByRole('button', { name: 'Edytuj: Mieszkanie Wrocław', exact: true });
  await expect(editButton).toHaveAttribute('title', 'Edytuj');
  await expect(editButton).toHaveText('');
  await expect(flatRow.getByRole('button')).toHaveCount(2);
  await expect(page.getByRole('button', { name: /^(Sprzedaj|Przekaż)/ })).toHaveCount(0);
  await expect(page.getByRole('button', { name: /^Archiwizuj/ })).toHaveCount(0);

  const garageRow = row(rental, garage.name);
  await expect(garageRow.getByRole('rowheader')).toHaveText(/^\s*Garaż\s*Działka\s*$/);

  const houseRow = row(ownUse, house.name);
  await expect(houseRow.getByRole('rowheader')).toHaveText(/^\s*Dom nad jeziorem\s*Dom\s*$/);
  await expect(row(ownUse, 'Altana').getByRole('rowheader')).toHaveText(/^\s*Altana\s*Działka\s*$/);

  await openDetail(page, flat.name);
  await expect(detailMeta(page)).toHaveText(/^\s*Na wynajem · Mieszkanie · 52 m2, 3 pokoje · Zakup: 15\.03\.2019 · 450\s000\szł\s*$/);
  await openDetail(page, house.name);
  await expect(detailMeta(page)).toHaveText(/^\s*Do własnego użytku · Dom · Zakup: 01\.06\.2010 · 250\s000,50\s€\s*$/);
  await openDetail(page, 'Altana');
  await expect(detailMeta(page)).toHaveText('Do własnego użytku · Działka · Zakup: 01.05.2020');
  await openDetail(page, 'Działka');
  await expect(detailMeta(page)).toHaveText(/^\s*Do własnego użytku · Działka · Zakup: 80\s000\szł\s*$/);
});

test('PROP-04 editing a property shows its values and moves it when the use changes; Enter in the notes adds a line, Enter in the name saves (BBB-179)', async ({ page }) => {
  await startWithModule(page);
  await addProperty(page, flat);
  await addProperty(page, garage);

  await page.getByRole('button', { name: 'Edytuj: Mieszkanie Wrocław', exact: true }).click();
  const dialog = page.getByRole('dialog', { name: texts.pl.editTitle, exact: true });
  await expect(dialog).toBeVisible();
  await expect(dialog.getByLabel('Nazwa', { exact: true })).toHaveValue('Mieszkanie Wrocław');
  await expect(combo(dialog, 'Typ').locator('option:checked')).toHaveText('Mieszkanie');
  await expect(combo(dialog, 'Przeznaczenie').locator('option:checked')).toHaveText('Na wynajem');
  await expect(dialog.getByLabel('Data zakupu', { exact: true })).toHaveValue('2019-03-15');
  await expect(dialog.getByLabel('Cena zakupu', { exact: true })).toHaveValue(/^450\s?000([,.]00)?$/);
  await expect(combo(dialog, 'Waluta')).toHaveValue('PLN');
  const notes = dialog.getByLabel('Notatki', { exact: true });
  await expect(notes).toHaveValue('52 m2, 3 pokoje');
  await notes.focus();
  await notes.press('End');
  await notes.press('Enter');
  await expect(dialog).toBeVisible();
  await expect(notes).toHaveValue('52 m2, 3 pokoje\n');
  await notes.fill('52 m2, 3 pokoje');
  await expect(dialog.getByRole('button', { name: 'Zapisz', exact: true })).toHaveText(/^Zapisz\s*\(Enter\)$/);
  await dialog.getByLabel('Nazwa', { exact: true }).press('Enter');
  await expect(dialog).toBeHidden();
  await expect(toast(page, texts.pl.saved)).toBeVisible();

  await page.getByRole('button', { name: 'Edytuj: Garaż', exact: true }).click();
  await expect(dialog).toBeVisible();
  await expect(combo(dialog, 'Typ').locator('option:checked')).toHaveText('Działka');
  await expect(dialog.getByLabel('Data zakupu', { exact: true })).toHaveValue('');
  await expect(dialog.getByLabel('Cena zakupu', { exact: true })).toHaveValue('');
  await fillProperty(page, { name: 'Garaż podziemny', role: 'ownUse', date: '2021-01-10', price: '30000', notes: 'miejsce 12' });
  await dialog.getByRole('button', { name: 'Zapisz', exact: true }).click();
  await expect(dialog).toBeHidden();
  await expect(toast(page, texts.pl.saved)).toBeVisible();

  expect(await groupNames(page)).toEqual(['Na wynajem', 'Do własnego użytku']);
  expect(await rowNames(group(page, 'Na wynajem'))).toEqual(['Mieszkanie Wrocław']);
  const moved = row(group(page, 'Do własnego użytku'), 'Garaż podziemny');
  await expect(moved.getByRole('rowheader')).toHaveText(/^\s*Garaż podziemny\s*Działka\s*$/);
  await expect(page.getByRole('button', { name: 'Edytuj: Garaż', exact: true })).toHaveCount(0);
  await openDetail(page, 'Garaż podziemny');
  await expect(detailMeta(page)).toHaveText(/^\s*Do własnego użytku · Działka · miejsce 12 · Zakup: 10\.01\.2021 · 30\s000\szł\s*$/);
  await openDetail(page, flat.name);
  await expect(detailMeta(page)).toHaveText(/^\s*Na wynajem · Mieszkanie · 52 m2, 3 pokoje · Zakup: 15\.03\.2019 · 450\s000\szł\s*$/);
});

test('PROP-15 a property type added in Settings is offered in the form; a type in use cannot be deleted until no property has it', async ({ page }) => {
  await startWithModule(page);
  await addProperty(page, garage);
  const garageRow = row(group(page, 'Na wynajem'), garage.name);
  await expect(garageRow.getByRole('rowheader')).toHaveText(/^\s*Garaż\s*Działka\s*$/);

  await page.locator('.page-head').getByRole('button', { name: 'Typy nieruchomości', exact: true }).click();
  const typesDialog = page.getByRole('dialog', { name: 'Typy nieruchomości', exact: true });
  await expect(typesDialog).toBeVisible();
  const typeList = typesDialog.getByRole('list', { name: 'Typy nieruchomości' });
  await expect(typeList.locator('.name')).toHaveText(['Mieszkanie', 'Dom', 'Bliźniak', 'Działka']);
  await expect(typeList.getByRole('listitem').filter({ hasText: 'Działka' })).toContainText('nieruchomości: 1');
  await expect(typesDialog.getByRole('button', { name: 'Usuń: Działka', exact: true })).toHaveCount(0);
  await expect(typesDialog.getByRole('button', { name: 'Usuń: Bliźniak', exact: true })).toBeVisible();
  await typesDialog.getByRole('button', { name: 'Zamknij', exact: true }).click();
  await expect(typesDialog).toBeHidden();

  await openFinanceSettings(page, 'Polski');
  await openFinanceSection(page, 'Typy nieruchomości');
  const settingsTypes = page.getByRole('list', { name: 'Typy nieruchomości' });
  await page.getByLabel('Nazwa typu', { exact: true }).fill('Garaż');
  await page.getByRole('button', { name: 'Dodaj typ', exact: true }).click();
  await expect(settingsTypes.locator('.name')).toHaveText(['Mieszkanie', 'Dom', 'Bliźniak', 'Działka', 'Garaż']);

  await openProperties(page);
  await page.getByRole('button', { name: 'Edytuj: Garaż', exact: true }).click();
  const dialog = propertyDialog(page);
  await expect(combo(dialog, 'Typ').locator('option:checked')).toHaveText('Działka');
  await fillProperty(page, { name: 'Garaż', type: 'Garaż' });
  await dialog.getByRole('button', { name: 'Zapisz', exact: true }).click();
  await expect(dialog).toBeHidden();
  await expect(garageRow.getByRole('rowheader')).toHaveText(/^\s*Garaż\s*Garaż\s*$/);

  await openFinanceSettings(page, 'Polski');
  await openFinanceSection(page, 'Typy nieruchomości');
  await expect(settingsTypes.getByRole('listitem').filter({ hasText: 'Działka' })).toContainText('nieruchomości: 0');
  await page.getByRole('button', { name: 'Usuń: Działka', exact: true }).click();
  await expect(toast(page, 'Usunięto typ Działka.')).toBeVisible();
  await expect(settingsTypes.locator('.name')).toHaveText(['Mieszkanie', 'Dom', 'Bliźniak', 'Garaż']);
  await expect(page.getByRole('button', { name: 'Usuń: Garaż', exact: true })).toHaveCount(0);

  await openProperties(page);
  await page.getByRole('button', { name: 'Edytuj: Garaż', exact: true }).click();
  await expect(combo(dialog, 'Typ').locator('option')).toHaveText(['Mieszkanie', 'Dom', 'Bliźniak', 'Garaż']);
});

test('VAL-01 the purchase price with its date is the first valuation: a read-only row, the value on the property page and net worth from the purchase date; the list has no value; a price without a date only prefills the form; valuations are listed newest first and the latest one is the value', async ({ page }) => {
  await startWithFlat(page);
  const plot: PropertyData = { name: 'Działka', type: 'Działka', role: 'ownUse', price: '80000' };
  await addProperty(page, plot);
  const t = valuationTexts.pl;
  const purchaseRow = '15.03.2019 | Cena zakupu zmień w „Edytuj” | 450 000 zł';
  await expect(page.getByRole('button', { name: /^(Wyceny · |Dodaj wycenę)/ })).toHaveCount(0);
  expect(await storedValue(page, flat.name)).toEqual({ value: 45_000_000, date: '2019-03-15' });
  expect(await storedValue(page, plot.name)).toEqual({ value: null, date: null });
  await expect(netWorth(page)).toHaveText(spaced('450 000 zł'));
  expect(await netWorthIn(page, '2019-02')).toBe(0);
  expect(await netWorthIn(page, '2019-03')).toBe(45_000_000);

  let dialog = await openValuations(page, flat.name);
  const opener = updateButton(page);
  await expect(dialog).toHaveAttribute('aria-modal', 'true');
  expect(await historyRows(dialog)).toEqual([purchaseRow]);
  await expect(historyBody(dialog).getByRole('button')).toHaveCount(0);
  await expect(dialog.getByText(t.empty, { exact: true })).toHaveCount(0);
  const form = valuationForm(dialog);
  await expect(valuationDate(form)).toBeFocused();
  await expect(valuationDate(form)).toHaveValue(isoDate(new Date()));
  await expect(valuationValue(form)).toHaveValue('');
  await expect(dialog.getByRole('button', { name: t.cancelEdit })).toHaveCount(0);
  const help = dialog.getByRole('button', { name: t.hint });
  await expect(help).toBeVisible();
  await help.focus();
  const tip = page.locator('.tip');
  await expect(tip).toBeVisible();
  await expect(tip).toHaveText(t.hint);
  const viewport = page.viewportSize() ?? (await page.evaluate(() => ({ width: window.innerWidth, height: window.innerHeight })));
  const tipBox = (await tip.boundingBox())!;
  expect(tipBox.x).toBeGreaterThanOrEqual(0);
  expect(tipBox.y).toBeGreaterThanOrEqual(0);
  expect(tipBox.x + tipBox.width).toBeLessThanOrEqual(viewport.width);
  expect(tipBox.y + tipBox.height).toBeLessThanOrEqual(viewport.height);
  await valuationDate(form).focus();
  await expect(tip).toHaveCount(0);
  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();
  await expect(opener).toBeFocused();
  await expect.poll(() => pageValue(page)).toEqual({ label: 'Wartość', value: '450 000 zł', asOf: 'z 15.03.2019' });
  expect(await storedValuations(page, flat.name)).toEqual([{ date: '2019-03-15', value: 45_000_000, source: 'purchase' }]);

  dialog = await openValuations(page, plot.name);
  await expect(valuationDate(dialog)).toHaveValue(isoDate(new Date()));
  await expect(valuationValue(dialog)).toHaveValue(/^80\s?000([,.]00)?$/);
  await expect(dialog.getByText(t.empty, { exact: true })).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();
  expect(await storedValuations(page, plot.name)).toEqual([]);
  await expect(netWorth(page)).toHaveText(spaced('450 000 zł'));

  dialog = await openValuations(page, flat.name);
  await addValuation(page, dialog, '2021-01-10', '500000');
  await addValuation(page, dialog, '2024-06-30', '620000');
  await addValuation(page, dialog, '2022-05-01', '540000,50');
  expect(await historyRows(dialog)).toEqual(['30.06.2024 | Wycena | 620 000 zł', '01.05.2022 | Wycena | 540 000,50 zł', '10.01.2021 | Wycena | 500 000 zł', purchaseRow]);
  for (const date of ['30.06.2024', '01.05.2022', '10.01.2021']) {
    await expect(dialog.getByRole('button', { name: t.edit(date), exact: true })).toBeVisible();
    await expect(dialog.getByRole('button', { name: t.remove(date), exact: true })).toBeVisible();
  }
  await expect(dialog.getByRole('button', { name: t.edit('15.03.2019'), exact: true })).toHaveCount(0);
  await expect(netWorth(page)).toHaveText(spaced('620 000 zł'));
  expect(await netWorthIn(page, '2021-01')).toBe(50_000_000);
  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();
  await expect.poll(() => pageValue(page)).toEqual({ label: 'Wartość', value: '620 000 zł', asOf: 'z 30.06.2024' });
  await expect(detailMeta(page)).toHaveText(/Zakup: 15\.03\.2019 · 450\s000\szł\s*$/);

  await openProperties(page);
  await page.getByRole('button', { name: texts.pl.edit(flat.name), exact: true }).click();
  await fillProperty(page, { name: flat.name, date: '2018-01-20', price: '400000' });
  await propertyDialog(page).getByRole('button', { name: texts.pl.save, exact: true }).click();
  await expect(toast(page, texts.pl.saved)).toBeVisible();
  expect(await netWorthIn(page, '2018-01')).toBe(40_000_000);
  expect(await netWorthIn(page, '2017-12')).toBe(0);
  expect((await storedValuations(page, flat.name)).filter((v) => v.source === 'purchase')).toEqual([{ date: '2018-01-20', value: 40_000_000, source: 'purchase' }]);
});

test('VAL-03 editing a valuation changes its value and can move its date; deleting needs no confirmation and can be undone until the date is taken again', async ({ page }) => {
  await startWithModule(page);
  await addProperty(page, { ...flat, date: undefined, price: undefined });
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
  await expect(dialog).toBeHidden();
  expect(await storedValue(page, flat.name)).toEqual({ value: 65_000_000, date: '2025-01-15' });

  await openValuations(page, flat.name);
  await expect(netWorth(page)).toHaveText(spaced('650 000 zł'));

  await dialog.getByRole('button', { name: t.remove('15.01.2025'), exact: true }).click();
  const deleted = toast(page, t.deleted('15.01.2025'));
  await expect(deleted).toBeVisible();
  await expect(confirmation(page)).toHaveCount(0);
  await expect.poll(() => historyRows(dialog)).toEqual(['10.01.2021 | Wycena | 500 000 zł']);
  await expect(netWorth(page)).toHaveText(spaced('500 000 zł'));
  await expect(dialog).toBeVisible();

  await deleted.getByRole('button', { name: t.undo, exact: true }).click();
  await expect(toast(page, t.restored)).toBeVisible();
  await expect.poll(() => historyRows(dialog)).toEqual(['15.01.2025 | Wycena | 650 000 zł', '10.01.2021 | Wycena | 500 000 zł']);
  await expect(netWorth(page)).toHaveText(spaced('650 000 zł'));
  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();
  expect(await storedValue(page, flat.name)).toEqual({ value: 65_000_000, date: '2025-01-15' });

  await openValuations(page, flat.name);
  await dialog.getByRole('button', { name: t.remove('15.01.2025'), exact: true }).click();
  const again = toast(page, t.deleted('15.01.2025'));
  await expect(again).toBeVisible();
  await addValuation(page, dialog, '2025-01-15', '700000');
  await again.getByRole('button', { name: t.undo, exact: true }).click();
  await expect(page.getByRole('alert').filter({ hasText: t.undoExpired }).last()).toBeVisible();
  await expect.poll(() => historyRows(dialog)).toEqual(['15.01.2025 | Wycena | 700 000 zł', '10.01.2021 | Wycena | 500 000 zł']);

  await dialog.getByRole('button', { name: t.remove('15.01.2025'), exact: true }).click();
  await expect(dialog.getByRole('button', { name: t.remove('15.01.2025'), exact: true })).toHaveCount(0);
  await dialog.getByRole('button', { name: t.remove('10.01.2021'), exact: true }).click();
  await expect(dialog.getByText(t.empty, { exact: true })).toBeVisible();
  await expect(netWorth(page)).toHaveText(spaced('0 zł'));
  await expect(confirmation(page)).toHaveCount(0);
  await page.keyboard.press('Escape');
  expect(await storedValue(page, flat.name)).toEqual({ value: null, date: null });
});
