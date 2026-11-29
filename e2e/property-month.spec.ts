import { test, expect } from './fixtures';
import { fillTransaction, goTo, isoDate, quickAdd, startWithAccount, type TransactionData } from './helpers';
import type { Locator, Page } from '@playwright/test';

type Language = 'en' | 'pl';
type Role = 'rental' | 'own_use';

const texts = {
  en: {
    nav: 'Properties',
    dashboard: 'Dashboard',
    settings: 'Settings',
    toggle: /^Properties/,
    rental: 'Rental',
    ownUse: 'Own use',
    disposedGroup: 'Sold and handed over',
    summary: 'Month summary',
    rentalIncome: 'Rental income',
    rentalCosts: 'Rental costs',
    rentalResult: 'Rental result',
    costOfLiving: 'Cost of living',
    costsHint: 'excluding capital outlays',
    monthPrefix: 'Month: ',
    outlays: 'outlays',
    rentalHeaders: ['Name', 'Value', 'Income', 'Costs', 'Result', 'Actions'],
    ownUseHeaders: ['Name', 'Value', 'Cost of living', 'Actions'],
    disposedHeaders: ['Name', 'Value', 'Status', 'This month', 'Actions'],
    income: 'Income',
    costs: 'Costs',
    result: 'Result',
    note: /^Amounts for the selected month in the base currency.*capital outlays/,
    prev: 'Previous month',
    next: 'Next month',
    edit: (name: string) => `Edit: ${name}`,
    sell: (name: string) => `Sell: ${name}`,
    handOver: (name: string) => `Hand over: ${name}`,
    undoHandOver: (name: string) => `Undo hand-over: ${name}`,
    handOverTitle: 'Hand over property',
    handOverDate: 'Hand-over date',
    handOverSubmit: 'Hand over',
    handedOver: (name: string) => `Handed over: ${name}.`,
    undone: (name: string) => `Undone: ${name}. The property is back on the list.`,
    property: /^Property/,
    add: /Add/,
    save: 'Save',
    months: ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December'],
  },
  pl: {
    nav: 'Nieruchomości',
    dashboard: 'Panel',
    settings: 'Ustawienia',
    toggle: /^Nieruchomości/,
    rental: 'Na wynajem',
    ownUse: 'Do własnego użytku',
    disposedGroup: 'Sprzedane i przekazane',
    summary: 'Podsumowanie miesiąca',
    rentalIncome: 'Przychody z najmu',
    rentalCosts: 'Koszty najmu',
    rentalResult: 'Wynik najmu',
    costOfLiving: 'Koszt utrzymania',
    costsHint: 'bez nakładów inwestycyjnych',
    monthPrefix: 'Miesiąc: ',
    outlays: 'nakłady',
    rentalHeaders: ['Nazwa', 'Wartość', 'Przychody', 'Koszty', 'Wynik', 'Akcje'],
    ownUseHeaders: ['Nazwa', 'Wartość', 'Koszt utrzymania', 'Akcje'],
    disposedHeaders: ['Nazwa', 'Wartość', 'Stan', 'W tym miesiącu', 'Akcje'],
    income: 'Przychody',
    costs: 'Koszty',
    result: 'Wynik',
    note: /^Kwoty za wybrany miesiąc w walucie bazowej.*nakłady inwestycyjne/,
    prev: 'Poprzedni miesiąc',
    next: 'Następny miesiąc',
    edit: (name: string) => `Edytuj: ${name}`,
    sell: (name: string) => `Sprzedaj: ${name}`,
    handOver: (name: string) => `Przekaż: ${name}`,
    undoHandOver: (name: string) => `Cofnij przekazanie: ${name}`,
    handOverTitle: 'Przekaż nieruchomość',
    handOverDate: 'Data przekazania',
    handOverSubmit: 'Przekaż',
    handedOver: (name: string) => `Przekazano: ${name}.`,
    undone: (name: string) => `Cofnięto: ${name}. Nieruchomość wróciła na listę.`,
    property: /^Nieruchomość(?! pozycji)/,
    add: /Dodaj/,
    save: 'Zapisz',
    months: ['Styczeń', 'Luty', 'Marzec', 'Kwiecień', 'Maj', 'Czerwiec', 'Lipiec', 'Sierpień', 'Wrzesień', 'Październik', 'Listopad', 'Grudzień'],
  },
};

type Invoke = { __TAURI_INTERNALS__: { invoke: (cmd: string, args: unknown) => Promise<unknown> } };

async function invoke<T>(page: Page, command: string, args: Record<string, unknown> = {}): Promise<T> {
  return page.evaluate(({ command, args }) => (window as unknown as Invoke).__TAURI_INTERNALS__.invoke(command, args), { command, args }) as Promise<T>;
}

const now = new Date();

function day(monthOffset: number, dayOfMonth: number) {
  return isoDate(new Date(now.getFullYear(), now.getMonth() + monthOffset, dayOfMonth));
}

const today = isoDate(now);
const firstDay = day(0, 1);
function monthLabel(offset: number, language: Language = 'en') {
  const date = new Date(now.getFullYear(), now.getMonth() + offset, 1);
  return `${texts[language].months[date.getMonth()]} ${date.getFullYear()}`;
}

function normalise(text: string) {
  return text.replace(/\s+/g, ' ').trim();
}

interface Ids {
  account: number;
  category: (name: string, kind?: 'expense' | 'income') => number;
}

async function ids(page: Page, accountName = 'PKO'): Promise<Ids> {
  const accounts = await invoke<{ id: number; name: string }[]>(page, 'list_accounts', { month: today.slice(0, 7) });
  const categories = await invoke<{ id: number; name: string; kind: string }[]>(page, 'list_categories');
  return {
    account: accounts.find((a) => a.name === accountName)!.id,
    category: (name, kind = 'expense') => categories.find((c) => c.name === name && c.kind === kind)!.id,
  };
}

async function createProperty(page: Page, name: string, role: Role = 'rental', kind: 'real_estate' | 'other' = 'real_estate') {
  return invoke<number>(page, 'create_asset', {
    input: { kind, role, name, purchase_date: null, purchase_price: null, currency: 'PLN', notes: '' },
  });
}

async function createCategory(page: Page, kind: 'income' | 'expense', name: string, expenseClass: 'operating' | 'capital' | null = null) {
  return invoke<number>(page, 'create_category', { kind, name, expenseClass });
}

interface Line {
  amount: number;
  category: number;
  asset: number | null;
}

async function record(page: Page, kind: 'income' | 'expense', account: number, date: string, description: string, lines: Line[]) {
  return invoke<number>(page, 'create_transaction', {
    input: {
      kind,
      date,
      description,
      account_id: account,
      to_account_id: null,
      amount: lines.reduce((sum, l) => sum + l.amount, 0),
      amount_to: null,
      lines: lines.map((l) => ({ amount: l.amount, category_id: l.category, asset_id: l.asset })),
    },
  });
}

async function setModule(page: Page, on: boolean, language: Language = 'en') {
  await goTo(page, texts[language].settings);
  const toggle = page.getByRole('checkbox', { name: texts[language].toggle });
  if (on) await toggle.check();
  else await toggle.uncheck();
  await expect(toggle).toBeChecked({ checked: on });
}

async function openProperties(page: Page, language: Language = 'en') {
  await goTo(page, texts[language].dashboard);
  await goTo(page, texts[language].nav);
  await expect(page.getByRole('heading', { level: 1, name: texts[language].nav, exact: true })).toBeVisible();
}

async function startEnglish(page: Page) {
  await startWithAccount(page);
  await setModule(page, true);
  return ids(page);
}

function group(page: Page, name: string) {
  return page.getByRole('region', { name, exact: true });
}

function row(scope: Locator, name: string, language: Language = 'en') {
  return scope.getByRole('row').filter({ has: scope.page().getByRole('button', { name: texts[language].edit(name), exact: true }) });
}

interface RowFigures {
  cells: Record<string, string>;
  outlays: Record<string, string>;
}

async function rowFigures(page: Page, groupName: string, name: string, language: Language = 'en'): Promise<RowFigures> {
  const scope = group(page, groupName);
  const headers = (await scope.getByRole('columnheader').allInnerTexts()).map(normalise);
  const values = await row(scope, name, language)
    .locator(':scope > th, :scope > td')
    .evaluateAll((cells) =>
      cells.map((cell) => {
        const outlays = cell.querySelector('.capex');
        const copy = cell.cloneNode(true) as HTMLElement;
        copy.querySelector('.capex')?.remove();
        return { main: copy.textContent ?? '', outlays: outlays ? (outlays as HTMLElement).innerText : null };
      }),
    );
  const result: RowFigures = { cells: {}, outlays: {} };
  headers.forEach((header, index) => {
    const value = values[index];
    if (!value) return;
    result.cells[header] = normalise(value.main);
    if (value.outlays !== null) result.outlays[header] = normalise(value.outlays);
  });
  return result;
}

async function outlays(page: Page, groupName: string, name: string, column: string, language: Language = 'en') {
  return (await rowFigures(page, groupName, name, language)).outlays[column] ?? null;
}

function summary(page: Page, language: Language = 'en') {
  return page.getByRole('region', { name: texts[language].summary, exact: true });
}

async function cards(page: Page, language: Language = 'en'): Promise<Record<string, string>> {
  const region = summary(page, language);
  if ((await region.count()) === 0) return {};
  const entries = await region.locator(':scope > *').evaluateAll((items) =>
    items.map((item) => [...item.children].map((child) => (child as HTMLElement).innerText)),
  );
  return Object.fromEntries(entries.map((parts) => [normalise(parts[0] ?? ''), normalise(parts[1] ?? '')]));
}

async function cardHint(page: Page, label: string, language: Language = 'en') {
  const entries = await summary(page, language)
    .locator(':scope > *')
    .evaluateAll((items) => items.map((item) => [...item.children].map((child) => (child as HTMLElement).innerText)));
  const found = entries.find((parts) => normalise(parts[0] ?? '') === label);
  return found ? normalise(found.slice(2).join(' ')) : null;
}

function monthSubtitle(page: Page, language: Language = 'en') {
  return page.getByText(new RegExp(`^${texts[language].monthPrefix}`));
}

async function openQuickAdd(page: Page, language: Language = 'en') {
  await page.getByRole('navigation').getByRole('button', { name: texts[language].add }).click();
  const dialog = quickAdd(page);
  await expect(dialog).toBeVisible();
  return dialog;
}

async function saveWithProperty(page: Page, dialog: Locator, tx: TransactionData, property: string) {
  await fillTransaction(page, tx);
  await dialog.getByRole('combobox', { name: texts.en.property }).selectOption({ label: property });
  await dialog.getByRole('button', { name: texts.en.save, exact: true }).click();
  await expect(dialog).toBeHidden();
}

test('PMON-01 a rental property shows the month income, operating costs and the result, rounded to whole units', async ({ page }) => {
  const { account, category } = await startEnglish(page);
  const rent = await createCategory(page, 'income', 'Rent');
  const flat = await createProperty(page, 'Flat A');
  await createProperty(page, 'Garage', 'rental', 'other');
  await record(page, 'income', account, today, 'Rent January', [{ amount: 200_000, category: rent, asset: flat }]);
  await record(page, 'income', account, firstDay, 'Parking', [{ amount: 50_000, category: rent, asset: flat }]);
  await record(page, 'expense', account, today, 'Water', [{ amount: 30_000, category: category('Bills'), asset: flat }]);
  await record(page, 'expense', account, today, 'Fees', [{ amount: 15_040, category: category('Housing'), asset: flat }]);

  await openProperties(page);
  await expect(monthSubtitle(page)).toHaveText(`Month: ${monthLabel(0)}`);
  await expect(group(page, 'Rental').getByRole('columnheader')).toHaveText(texts.en.rentalHeaders);
  await expect.poll(() => rowFigures(page, 'Rental', 'Flat A').then((f) => f.cells)).toMatchObject({ Income: 'PLN 2,500', Costs: 'PLN 450', Result: '+PLN 2,050' });
  expect((await rowFigures(page, 'Rental', 'Flat A')).outlays).toEqual({});
  expect((await rowFigures(page, 'Rental', 'Garage')).cells).toMatchObject({ Income: 'PLN 0', Costs: 'PLN 0', Result: 'PLN 0' });
  expect(await cards(page)).toEqual({ 'Rental income': 'PLN 2,500', 'Rental costs': 'PLN 450', 'Rental result': '+PLN 2,050' });
  expect(await cardHint(page, texts.en.rentalCosts)).toContain(texts.en.costsHint);
});

test('PMON-05 capital outlays are shown separately and never in costs, result or cost of living', async ({ page }) => {
  const { account, category } = await startEnglish(page);
  const rent = await createCategory(page, 'income', 'Rent');
  const renovation = await createCategory(page, 'expense', 'Renovation', 'capital');
  const flat = await createProperty(page, 'Flat A');
  const flatB = await createProperty(page, 'Flat B');
  const home = await createProperty(page, 'Home', 'own_use');
  await record(page, 'income', account, today, 'Rent', [{ amount: 250_000, category: rent, asset: flat }]);
  await record(page, 'expense', account, today, 'Water', [{ amount: 30_000, category: category('Bills'), asset: flat }]);
  await record(page, 'expense', account, today, 'New kitchen', [
    { amount: 500_000, category: renovation, asset: flat },
    { amount: 4_000, category: category('Bills'), asset: flatB },
  ]);
  await record(page, 'expense', account, today, 'New roof', [{ amount: 120_000, category: renovation, asset: home }]);

  await openProperties(page);
  await expect.poll(() => rowFigures(page, 'Rental', 'Flat A').then((f) => f.cells)).toMatchObject({ Income: 'PLN 2,500', Costs: 'PLN 300', Result: '+PLN 2,200' });
  expect(await outlays(page, 'Rental', 'Flat A', 'Costs')).toBe('outlays PLN 5,000');
  expect(await outlays(page, 'Rental', 'Flat A', 'Result')).toBeNull();
  expect((await rowFigures(page, 'Rental', 'Flat B')).cells).toMatchObject({ Costs: 'PLN 40', Result: '−PLN 40' });
  expect((await rowFigures(page, 'Rental', 'Flat B')).outlays).toEqual({});
  expect((await rowFigures(page, 'Own use', 'Home')).cells).toMatchObject({ 'Cost of living': 'PLN 0' });
  expect(await outlays(page, 'Own use', 'Home', 'Cost of living')).toBe('outlays PLN 1,200');
  expect(await cards(page)).toEqual({ 'Rental income': 'PLN 2,500', 'Rental costs': 'PLN 340', 'Rental result': '+PLN 2,160', 'Cost of living': 'PLN 0' });
  await expect(page.getByText(texts.en.note)).toBeVisible();
});

test('PMON-12 Quick add, also opened with N, and editing a property update the figures without a reload', async ({ page }) => {
  await startEnglish(page);
  await createCategory(page, 'income', 'Rent');
  await createProperty(page, 'Flat A');
  await createProperty(page, 'Flat B');
  await openProperties(page);
  await expect.poll(() => cards(page)).toEqual({ 'Rental income': 'PLN 0', 'Rental costs': 'PLN 0', 'Rental result': 'PLN 0' });

  let dialog = await openQuickAdd(page);
  await saveWithProperty(page, dialog, { kind: 'Expense', amount: '120', category: 'Bills', description: 'Water A' }, 'Flat A');
  await expect.poll(() => rowFigures(page, 'Rental', 'Flat A').then((f) => f.cells)).toMatchObject({ Income: 'PLN 0', Costs: 'PLN 120', Result: '−PLN 120' });
  await expect.poll(() => cards(page)).toEqual({ 'Rental income': 'PLN 0', 'Rental costs': 'PLN 120', 'Rental result': '−PLN 120' });

  await page.getByRole('heading', { level: 1, name: texts.en.nav }).click();
  await page.keyboard.press('n');
  dialog = quickAdd(page);
  await expect(dialog).toBeVisible();
  await saveWithProperty(page, dialog, { kind: 'Income', amount: '800', category: 'Rent', description: 'Rent B' }, 'Flat B');
  await expect.poll(() => rowFigures(page, 'Rental', 'Flat B').then((f) => f.cells)).toMatchObject({ Income: 'PLN 800', Costs: 'PLN 0', Result: '+PLN 800' });
  await expect.poll(() => cards(page)).toEqual({ 'Rental income': 'PLN 800', 'Rental costs': 'PLN 120', 'Rental result': '+PLN 680' });

  dialog = await openQuickAdd(page);
  await fillTransaction(page, { kind: 'Expense', amount: '55', category: 'Food', description: 'No property' });
  await dialog.getByRole('button', { name: texts.en.save, exact: true }).click();
  await expect(dialog).toBeHidden();
  await expect.poll(() => cards(page)).toEqual({ 'Rental income': 'PLN 800', 'Rental costs': 'PLN 120', 'Rental result': '+PLN 680' });

  await page.getByRole('button', { name: texts.en.edit('Flat A'), exact: true }).click();
  const editor = page.getByRole('dialog', { name: 'Edit property', exact: true });
  await expect(editor).toBeVisible();
  await editor.getByRole('combobox', { name: /^Use/ }).selectOption({ label: 'Own use' });
  await editor.getByRole('button', { name: texts.en.save, exact: true }).click();
  await expect(editor).toBeHidden();
  await expect.poll(() => rowFigures(page, 'Own use', 'Flat A').then((f) => f.cells)).toMatchObject({ 'Cost of living': 'PLN 120' });
  await expect.poll(() => cards(page)).toEqual({ 'Rental income': 'PLN 800', 'Rental costs': 'PLN 0', 'Rental result': '+PLN 800', 'Cost of living': 'PLN 120' });
});
