import { DatabaseSync } from 'node:sqlite';
import { test, expect, type App } from './fixtures';
import { acceptConfirm, fillTransaction, goTo, isoDate, lastProfile, openProfileAfterRestart, quickAdd, startApp, startWithAccount, type TransactionData } from './helpers';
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
const lastDay = day(1, 0);
const previousLastDay = day(0, 0);
const nextFirstDay = day(1, 1);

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

async function createAccount(page: Page, name: string, currency = 'PLN') {
  return invoke<number>(page, 'create_account', {
    input: { name, type: 'current', loan_direction: null, counterparty: null, due_date: null, currency, opening_balance: 0, opening_date: firstDay, notes: '' },
  });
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

async function handOver(page: Page, name: string, date?: string, language: Language = 'en') {
  const t = texts[language];
  await page.getByRole('button', { name: t.handOver(name), exact: true }).click();
  const dialog = page.getByRole('dialog', { name: t.handOverTitle, exact: true });
  await expect(dialog).toBeVisible();
  if (date) await dialog.getByLabel(t.handOverDate, { exact: true }).fill(date);
  await dialog.getByRole('button', { name: t.handOverSubmit, exact: true }).click();
  await expect(dialog).toBeHidden();
  await expect(toast(page, t.handedOver(name))).toBeVisible();
}

async function startEnglish(page: Page) {
  await startWithAccount(page);
  await setModule(page, true);
  return ids(page);
}

async function startPolish(page: Page) {
  await startApp(page, 'Polski');
  await createAccount(page, 'Konto');
  await setModule(page, true, 'pl');
  return ids(page, 'Konto');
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

async function figure(page: Page, groupName: string, name: string, column: string, language: Language = 'en') {
  return (await rowFigures(page, groupName, name, language)).cells[column];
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

function parseEnglish(text: string) {
  const negative = text.startsWith('−') || text.startsWith('-');
  const digits = text.replace(/[^0-9.]/g, '');
  return (negative ? -1 : 1) * Number(digits);
}

function toast(page: Page, text: string) {
  return page.getByRole('status').filter({ hasText: text }).last();
}

async function tokenColor(page: Page, token: string) {
  return page.evaluate((name) => {
    const probe = document.createElement('span');
    probe.style.color = `var(${name})`;
    document.body.appendChild(probe);
    const color = getComputedStyle(probe).color;
    probe.remove();
    return color;
  }, token);
}

async function textColor(locator: Locator) {
  return locator.evaluate((element) => getComputedStyle(element).color);
}

function resultCell(page: Page, groupName: string, name: string, language: Language = 'en') {
  return row(group(page, groupName), name, language).getByRole('cell').nth(3);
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

function seed(app: App, statements: (db: DatabaseSync) => void) {
  const db = new DatabaseSync(app.file('profiles', lastProfile(app).id, 'budget.db'));
  try {
    statements(db);
  } finally {
    db.close();
  }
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

test('PMON-02 an own-use home shows its cost of living; its income is ignored; a category without a class counts as operating', async ({ app }) => {
  let page = app.page;
  const { account, category } = await startEnglish(page);
  const garden = await createCategory(page, 'expense', 'Garden');
  const home = await createProperty(page, 'Family home', 'own_use');
  await record(page, 'expense', account, today, 'Electricity', [{ amount: 20_000, category: category('Bills'), asset: home }]);
  await record(page, 'expense', account, today, 'Cleaning', [{ amount: 10_000, category: category('Housing'), asset: home }]);
  await record(page, 'expense', account, today, 'Hedge', [{ amount: 5_000, category: garden, asset: home }]);
  await record(page, 'income', account, today, 'Sublet room', [{ amount: 100_000, category: category('Other income', 'income'), asset: home }]);

  await app.close();
  seed(app, (db) => db.prepare('UPDATE categories SET expense_class = NULL WHERE id = ?').run(garden));
  await app.launch();
  await openProfileAfterRestart(app);
  page = app.page;

  await openProperties(page);
  const ownUse = group(page, 'Own use');
  await expect(ownUse.getByRole('columnheader')).toHaveText(texts.en.ownUseHeaders);
  await expect(group(page, 'Rental')).toHaveCount(0);
  await expect.poll(() => rowFigures(page, 'Own use', 'Family home').then((f) => f.cells)).toMatchObject({ 'Cost of living': 'PLN 350' });
  const shown = await row(ownUse, 'Family home').innerText();
  expect(normalise(shown)).not.toContain('1,000');
  expect(await cards(page)).toEqual({ 'Cost of living': 'PLN 350' });
});

test('PMON-03 split lines count for their own property; lines without a property are not counted; the cards equal the row sums', async ({ page }) => {
  const { account, category } = await startEnglish(page);
  const rent = await createCategory(page, 'income', 'Rent');
  const flatA = await createProperty(page, 'Flat A');
  const flatB = await createProperty(page, 'Flat B');
  const home = await createProperty(page, 'Home', 'own_use');
  const cottage = await createProperty(page, 'Cottage', 'own_use');
  await record(page, 'expense', account, today, 'Shared bills', [
    { amount: 30_000, category: category('Bills'), asset: flatA },
    { amount: 20_000, category: category('Bills'), asset: home },
    { amount: 10_000, category: category('Food'), asset: null },
    { amount: 7_000, category: category('Housing'), asset: flatB },
  ]);
  await record(page, 'income', account, today, 'Rents', [
    { amount: 100_000, category: rent, asset: flatA },
    { amount: 40_000, category: rent, asset: flatB },
    { amount: 25_000, category: rent, asset: null },
  ]);
  await record(page, 'expense', account, today, 'Groceries', [{ amount: 33_300, category: category('Food'), asset: null }]);
  await record(page, 'expense', account, today, 'Cottage heating', [{ amount: 12_000, category: category('Bills'), asset: cottage }]);

  await openProperties(page);
  await expect.poll(() => rowFigures(page, 'Rental', 'Flat A').then((f) => f.cells)).toMatchObject({ Income: 'PLN 1,000', Costs: 'PLN 300', Result: '+PLN 700' });
  expect((await rowFigures(page, 'Rental', 'Flat B')).cells).toMatchObject({ Income: 'PLN 400', Costs: 'PLN 70', Result: '+PLN 330' });
  expect((await rowFigures(page, 'Own use', 'Home')).cells).toMatchObject({ 'Cost of living': 'PLN 200' });
  expect((await rowFigures(page, 'Own use', 'Cottage')).cells).toMatchObject({ 'Cost of living': 'PLN 120' });

  const summed = { income: 0, costs: 0, result: 0, living: 0 };
  for (const name of ['Flat A', 'Flat B']) {
    const cells = (await rowFigures(page, 'Rental', name)).cells;
    summed.income += parseEnglish(cells.Income);
    summed.costs += parseEnglish(cells.Costs);
    summed.result += parseEnglish(cells.Result);
  }
  for (const name of ['Home', 'Cottage']) summed.living += parseEnglish((await rowFigures(page, 'Own use', name)).cells['Cost of living']);
  const shown = await cards(page);
  expect(Object.keys(shown)).toEqual(['Rental income', 'Rental costs', 'Rental result', 'Cost of living']);
  expect(parseEnglish(shown['Rental income'])).toBe(summed.income);
  expect(parseEnglish(shown['Rental costs'])).toBe(summed.costs);
  expect(parseEnglish(shown['Rental result'])).toBe(summed.result);
  expect(parseEnglish(shown['Cost of living'])).toBe(summed.living);
  expect(shown).toEqual({ 'Rental income': 'PLN 1,400', 'Rental costs': 'PLN 370', 'Rental result': '+PLN 1,030', 'Cost of living': 'PLN 320' });
});

test('PMON-04 a EUR transaction counts in the base currency at the rate stored on it, not a later rate', async ({ page }) => {
  const { account, category } = await startEnglish(page);
  const rent = await createCategory(page, 'income', 'Rent');
  const flat = await createProperty(page, 'Flat A');
  await invoke(page, 'set_rate', { currency: 'EUR', date: firstDay, rate: 4.3 });
  const euro = await createAccount(page, 'Euro account', 'EUR');
  await record(page, 'income', euro, today, 'Rent in EUR', [{ amount: 100_000, category: rent, asset: flat }]);
  await record(page, 'expense', account, today, 'Water', [{ amount: 10_000, category: category('Bills'), asset: flat }]);

  await openProperties(page);
  await expect.poll(() => rowFigures(page, 'Rental', 'Flat A').then((f) => f.cells)).toMatchObject({ Income: 'PLN 4,300', Costs: 'PLN 100', Result: '+PLN 4,200' });

  await invoke(page, 'set_rate', { currency: 'EUR', date: firstDay, rate: 5 });
  await record(page, 'expense', euro, today, 'Repair in EUR', [{ amount: 10_000, category: category('Bills'), asset: flat }]);
  await openProperties(page);
  await expect.poll(() => rowFigures(page, 'Rental', 'Flat A').then((f) => f.cells)).toMatchObject({ Income: 'PLN 4,300', Costs: 'PLN 600', Result: '+PLN 3,700' });
  expect(await cards(page)).toEqual({ 'Rental income': 'PLN 4,300', 'Rental costs': 'PLN 600', 'Rental result': '+PLN 3,700' });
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

test('PMON-06 transfers and transfer parts of a split never count for a property', async ({ app }) => {
  let page = app.page;
  const { account, category } = await startEnglish(page);
  const flat = await createProperty(page, 'Flat A');
  const savings = await createAccount(page, 'Savings');
  await record(page, 'expense', account, today, 'Water', [{ amount: 30_000, category: category('Bills'), asset: flat }]);
  await invoke(page, 'create_transaction', {
    input: { kind: 'transfer', date: today, description: 'To savings', account_id: account, to_account_id: savings, amount: 70_000, amount_to: null, lines: [{ amount: 70_000, category_id: category('Bills'), asset_id: flat }] },
  });

  await app.close();
  seed(app, (db) => {
    const transfer = db
      .prepare("INSERT INTO transactions (kind, date, description, account_id, to_account_id, amount, rate_to_base) VALUES ('transfer', ?, 'Seeded transfer', ?, ?, 90000, 1.0)")
      .run(today, account, savings).lastInsertRowid;
    db.prepare('INSERT INTO transaction_lines (transaction_id, amount, category_id, asset_id) VALUES (?, 90000, ?, ?)').run(transfer, category('Bills'), flat);
    const expense = db
      .prepare("INSERT INTO transactions (kind, date, description, account_id, amount, rate_to_base) VALUES ('expense', ?, 'Bills and saving', ?, 50000, 1.0)")
      .run(today, account).lastInsertRowid;
    db.prepare('INSERT INTO transaction_lines (transaction_id, amount, category_id, asset_id) VALUES (?, 30000, ?, ?)').run(expense, category('Bills'), flat);
    db.prepare('INSERT INTO transaction_lines (transaction_id, amount, category_id, asset_id, to_account_id) VALUES (?, 20000, ?, ?, ?)').run(expense, category('Bills'), flat, savings);
  });
  await app.launch();
  await openProfileAfterRestart(app);
  page = app.page;

  await openProperties(page);
  await expect.poll(() => rowFigures(page, 'Rental', 'Flat A').then((f) => f.cells)).toMatchObject({ Income: 'PLN 0', Costs: 'PLN 600', Result: '−PLN 600' });
  expect(await cards(page)).toEqual({ 'Rental income': 'PLN 0', 'Rental costs': 'PLN 600', 'Rental result': '−PLN 600' });
});

test('PMON-07 the KPI bar arrows change the month of the figures, the cards and the label', async ({ page }) => {
  const { account, category } = await startEnglish(page);
  const rent = await createCategory(page, 'income', 'Rent');
  const flat = await createProperty(page, 'Flat A');
  const home = await createProperty(page, 'Home', 'own_use');
  await record(page, 'income', account, today, 'Rent now', [{ amount: 200_000, category: rent, asset: flat }]);
  await record(page, 'expense', account, today, 'Bills now', [{ amount: 20_000, category: category('Bills'), asset: home }]);
  await record(page, 'income', account, day(-1, 10), 'Rent before', [{ amount: 180_000, category: rent, asset: flat }]);
  await record(page, 'expense', account, day(-1, 12), 'Repair before', [{ amount: 230_000, category: category('Housing'), asset: flat }]);
  await record(page, 'expense', account, day(-1, 12), 'Bills before', [{ amount: 25_000, category: category('Bills'), asset: home }]);

  await openProperties(page);
  await expect(monthSubtitle(page)).toHaveText(`Month: ${monthLabel(0)}`);
  await expect.poll(() => rowFigures(page, 'Rental', 'Flat A').then((f) => f.cells)).toMatchObject({ Income: 'PLN 2,000', Costs: 'PLN 0', Result: '+PLN 2,000' });

  await page.getByRole('button', { name: texts.en.prev, exact: true }).click();
  await expect(monthSubtitle(page)).toHaveText(`Month: ${monthLabel(-1)}`);
  await expect.poll(() => rowFigures(page, 'Rental', 'Flat A').then((f) => f.cells)).toMatchObject({ Income: 'PLN 1,800', Costs: 'PLN 2,300', Result: '−PLN 500' });
  expect((await rowFigures(page, 'Own use', 'Home')).cells).toMatchObject({ 'Cost of living': 'PLN 250' });
  expect(await cards(page)).toEqual({ 'Rental income': 'PLN 1,800', 'Rental costs': 'PLN 2,300', 'Rental result': '−PLN 500', 'Cost of living': 'PLN 250' });

  await page.getByRole('button', { name: texts.en.next, exact: true }).click();
  await page.getByRole('button', { name: texts.en.next, exact: true }).click();
  await expect(monthSubtitle(page)).toHaveText(`Month: ${monthLabel(1)}`);
  await expect.poll(() => rowFigures(page, 'Rental', 'Flat A').then((f) => f.cells)).toMatchObject({ Income: 'PLN 0', Costs: 'PLN 0', Result: 'PLN 0' });
  expect(await cards(page)).toEqual({ 'Rental income': 'PLN 0', 'Rental costs': 'PLN 0', 'Rental result': 'PLN 0', 'Cost of living': 'PLN 0' });

  await page.getByRole('button', { name: texts.en.prev, exact: true }).click();
  await expect(monthSubtitle(page)).toHaveText(`Month: ${monthLabel(0)}`);
  await expect.poll(() => cards(page)).toEqual({ 'Rental income': 'PLN 2,000', 'Rental costs': 'PLN 0', 'Rental result': '+PLN 2,000', 'Cost of living': 'PLN 200' });
});

test('PMON-08 lines on the first and the last day of the month count, lines one day outside do not', async ({ page }) => {
  const { account, category } = await startEnglish(page);
  const rent = await createCategory(page, 'income', 'Rent');
  const flat = await createProperty(page, 'Flat A');
  await record(page, 'income', account, firstDay, 'First day', [{ amount: 100_000, category: rent, asset: flat }]);
  await record(page, 'income', account, lastDay, 'Last day', [{ amount: 20_000, category: rent, asset: flat }]);
  await record(page, 'expense', account, firstDay, 'First day bill', [{ amount: 3_000, category: category('Bills'), asset: flat }]);
  await record(page, 'expense', account, lastDay, 'Last day bill', [{ amount: 4_000, category: category('Bills'), asset: flat }]);
  await record(page, 'income', account, previousLastDay, 'Day before', [{ amount: 500_000, category: rent, asset: flat }]);
  await record(page, 'expense', account, previousLastDay, 'Bill before', [{ amount: 60_000, category: category('Bills'), asset: flat }]);
  await record(page, 'income', account, nextFirstDay, 'Day after', [{ amount: 700_000, category: rent, asset: flat }]);
  await record(page, 'expense', account, nextFirstDay, 'Bill after', [{ amount: 80_000, category: category('Bills'), asset: flat }]);

  await openProperties(page);
  await expect.poll(() => rowFigures(page, 'Rental', 'Flat A').then((f) => f.cells)).toMatchObject({ Income: 'PLN 1,200', Costs: 'PLN 70', Result: '+PLN 1,130' });
  await page.getByRole('button', { name: texts.en.prev, exact: true }).click();
  await expect.poll(() => rowFigures(page, 'Rental', 'Flat A').then((f) => f.cells)).toMatchObject({ Income: 'PLN 5,000', Costs: 'PLN 600', Result: '+PLN 4,400' });
  await page.getByRole('button', { name: texts.en.next, exact: true }).click();
  await page.getByRole('button', { name: texts.en.next, exact: true }).click();
  await expect.poll(() => rowFigures(page, 'Rental', 'Flat A').then((f) => f.cells)).toMatchObject({ Income: 'PLN 7,000', Costs: 'PLN 800', Result: '+PLN 6,200' });
});

test('PMON-09 a disposed property keeps its figures up to and including its disposal month and leaves the totals after it; undo brings it back', async ({ page }) => {
  const { account, category } = await startEnglish(page);
  const rent = await createCategory(page, 'income', 'Rent');
  const flatA = await createProperty(page, 'Flat A');
  const flatB = await createProperty(page, 'Flat B');
  const home = await createProperty(page, 'Home', 'own_use');
  await record(page, 'income', account, today, 'Rent A', [{ amount: 100_000, category: rent, asset: flatA }]);
  await record(page, 'income', account, today, 'Rent B', [{ amount: 60_000, category: rent, asset: flatB }]);
  await record(page, 'expense', account, today, 'Bills B', [{ amount: 10_000, category: category('Bills'), asset: flatB }]);
  await record(page, 'expense', account, today, 'Bills home', [{ amount: 15_000, category: category('Bills'), asset: home }]);
  await record(page, 'income', account, day(-1, 5), 'Rent B before', [{ amount: 50_000, category: rent, asset: flatB }]);
  const disposedGroup = texts.en.disposedGroup;

  await openProperties(page);
  await expect.poll(() => cards(page)).toEqual({ 'Rental income': 'PLN 1,600', 'Rental costs': 'PLN 100', 'Rental result': '+PLN 1,500', 'Cost of living': 'PLN 150' });

  await handOver(page, 'Flat B');
  await expect(row(group(page, 'Rental'), 'Flat B')).toHaveCount(0);
  await expect.poll(() => cards(page)).toEqual({ 'Rental income': 'PLN 1,600', 'Rental costs': 'PLN 100', 'Rental result': '+PLN 1,500', 'Cost of living': 'PLN 150' });
  const disposed = group(page, disposedGroup);
  await expect(disposed.getByRole('columnheader')).toHaveText(texts.en.disposedHeaders);
  const disposedRow = row(disposed, 'Flat B');
  await expect(disposedRow.getByRole('cell')).toHaveCount(4);
  await expect(disposedRow.getByRole('cell').nth(2)).toHaveText(/^\s*\+PLN\s500\s*result\s*$/);

  await page.getByRole('button', { name: texts.en.undoHandOver('Flat B'), exact: true }).click();
  await acceptConfirm(page, { title: 'Undo the hand-over?', message: 'Undo the hand-over of "Flat B"? The property returns to the list.', button: 'Undo' });
  await expect(toast(page, texts.en.undone('Flat B'))).toBeVisible();
  await handOver(page, 'Flat B', day(-1, 15));
  await expect.poll(() => cards(page)).toEqual({ 'Rental income': 'PLN 1,000', 'Rental costs': 'PLN 0', 'Rental result': '+PLN 1,000', 'Cost of living': 'PLN 150' });
  await expect(row(disposed, 'Flat B').getByRole('cell').nth(2)).toHaveText('–');
  expect(normalise(await row(disposed, 'Flat B').innerText())).not.toMatch(/PLN (600|100)\b/);
  await page.getByRole('button', { name: texts.en.prev, exact: true }).click();
  await expect(row(disposed, 'Flat B').getByRole('cell').nth(2)).toHaveText(/^\s*\+PLN\s500\s*result\s*$/);
  await expect.poll(() => cards(page)).toEqual({ 'Rental income': 'PLN 500', 'Rental costs': 'PLN 0', 'Rental result': '+PLN 500', 'Cost of living': 'PLN 0' });
  await page.getByRole('button', { name: texts.en.next, exact: true }).click();

  await handOver(page, 'Home', day(-1, 15));
  await expect(group(page, 'Own use')).toHaveCount(0);
  await expect.poll(() => cards(page)).toEqual({ 'Rental income': 'PLN 1,000', 'Rental costs': 'PLN 0', 'Rental result': '+PLN 1,000' });

  await page.getByRole('button', { name: texts.en.undoHandOver('Flat B'), exact: true }).click();
  await acceptConfirm(page, { title: 'Undo the hand-over?', message: 'Undo the hand-over of "Flat B"? The property returns to the list.', button: 'Undo' });
  await expect(toast(page, texts.en.undone('Flat B'))).toBeVisible();
  await expect.poll(() => rowFigures(page, 'Rental', 'Flat B').then((f) => f.cells)).toMatchObject({ Income: 'PLN 600', Costs: 'PLN 100', Result: '+PLN 500' });
  await expect.poll(() => cards(page)).toEqual({ 'Rental income': 'PLN 1,600', 'Rental costs': 'PLN 100', 'Rental result': '+PLN 1,500' });

  await handOver(page, 'Flat A', day(-1, 15));
  await handOver(page, 'Flat B', day(-1, 15));
  await expect(page.getByRole('heading', { level: 2, name: 'Add your first property' })).toBeVisible();
  await expect(summary(page)).toHaveCount(0);
});

test('PMON-10 summary cards only for the roles that have properties with figures in the month', async ({ page }) => {
  await startEnglish(page);
  await openProperties(page);
  await expect(page.getByRole('heading', { level: 2, name: 'Add your first property' })).toBeVisible();
  await expect(summary(page)).toHaveCount(0);

  await createProperty(page, 'Home', 'own_use');
  await openProperties(page);
  await expect.poll(() => cards(page)).toEqual({ 'Cost of living': 'PLN 0' });
  await expect(group(page, 'Rental')).toHaveCount(0);

  await createProperty(page, 'Flat A');
  await openProperties(page);
  await expect.poll(() => cards(page)).toEqual({ 'Rental income': 'PLN 0', 'Rental costs': 'PLN 0', 'Rental result': 'PLN 0', 'Cost of living': 'PLN 0' });
  expect(await cardHint(page, texts.en.rentalCosts)).toContain(texts.en.costsHint);

  const homeId = (await invoke<{ id: number; name: string }[]>(page, 'list_assets', { includeArchived: true })).find((a) => a.name === 'Home')!.id;
  await invoke(page, 'dispose_property', { id: homeId, input: { disposal: 'handed_over', date: today, price: null, account_id: null, note: '' }, today });
  await openProperties(page);
  await expect.poll(() => cards(page)).toEqual({ 'Rental income': 'PLN 0', 'Rental costs': 'PLN 0', 'Rental result': 'PLN 0', 'Cost of living': 'PLN 0' });

  await invoke(page, 'undo_property_disposal', { id: homeId });
  await invoke(page, 'dispose_property', { id: homeId, input: { disposal: 'handed_over', date: day(-1, 1), price: null, account_id: null, note: '' }, today });
  await openProperties(page);
  await expect.poll(() => cards(page)).toEqual({ 'Rental income': 'PLN 0', 'Rental costs': 'PLN 0', 'Rental result': 'PLN 0' });
});

test('PMON-11 a negative result is shown with a minus sign in orange, a positive one with a plus in green', async ({ page }) => {
  const { account, category } = await startEnglish(page);
  const rent = await createCategory(page, 'income', 'Rent');
  const loss = await createProperty(page, 'Flat loss');
  const gain = await createProperty(page, 'Flat gain');
  await record(page, 'income', account, today, 'Low rent', [{ amount: 50_000, category: rent, asset: loss }]);
  await record(page, 'expense', account, today, 'Big bill', [{ amount: 70_000, category: category('Bills'), asset: loss }]);
  await record(page, 'income', account, today, 'High rent', [{ amount: 90_000, category: rent, asset: gain }]);

  await openProperties(page);
  await expect.poll(() => figure(page, 'Rental', 'Flat loss', 'Result')).toBe('−PLN 200');
  expect(await figure(page, 'Rental', 'Flat gain', 'Result')).toBe('+PLN 900');
  const orange = await tokenColor(page, '--expense');
  const green = await tokenColor(page, '--income');
  expect(orange).not.toBe(green);
  expect(await textColor(resultCell(page, 'Rental', 'Flat loss'))).toBe(orange);
  expect(await textColor(resultCell(page, 'Rental', 'Flat gain'))).toBe(green);

  expect((await cards(page))['Rental result']).toBe('+PLN 700');
  await record(page, 'expense', account, today, 'Bigger bill', [{ amount: 100_000, category: category('Bills'), asset: gain }]);
  await openProperties(page);
  await expect.poll(() => cards(page).then((c) => c['Rental result'])).toBe('−PLN 300');
  const resultCard = summary(page).locator(':scope > *').filter({ hasText: texts.en.rentalResult }).locator('strong');
  expect(await textColor(resultCard)).toBe(orange);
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

test('PMON-13 month figures in Polish', async ({ page }) => {
  const { account, category } = await startPolish(page);
  const rent = await createCategory(page, 'income', 'Czynsz najmu');
  const renovation = await createCategory(page, 'expense', 'Remont', 'capital');
  const flat = await createProperty(page, 'Mieszkanie');
  const loss = await createProperty(page, 'Lokal');
  const home = await createProperty(page, 'Dom', 'own_use');
  await record(page, 'income', account, today, 'Czynsz', [{ amount: 250_000, category: rent, asset: flat }]);
  await record(page, 'expense', account, today, 'Woda', [{ amount: 45_040, category: category('Rachunki'), asset: flat }]);
  await record(page, 'expense', account, today, 'Kuchnia', [{ amount: 500_000, category: renovation, asset: flat }]);
  await record(page, 'expense', account, today, 'Prąd', [{ amount: 20_000, category: category('Rachunki'), asset: loss }]);
  await record(page, 'expense', account, today, 'Gaz', [{ amount: 1_200_000, category: category('Rachunki'), asset: home }]);

  await openProperties(page, 'pl');
  await expect(monthSubtitle(page, 'pl')).toHaveText(`Miesiąc: ${monthLabel(0, 'pl')}`);
  await expect(group(page, 'Na wynajem').getByRole('columnheader')).toHaveText(texts.pl.rentalHeaders);
  await expect(group(page, 'Do własnego użytku').getByRole('columnheader')).toHaveText(texts.pl.ownUseHeaders);
  await expect.poll(() => rowFigures(page, 'Na wynajem', 'Mieszkanie', 'pl').then((f) => f.cells)).toMatchObject({ Przychody: '2500 zł', Koszty: '450 zł', Wynik: '+2050 zł' });
  expect(await outlays(page, 'Na wynajem', 'Mieszkanie', 'Koszty', 'pl')).toBe('nakłady 5000 zł');
  expect((await rowFigures(page, 'Na wynajem', 'Lokal', 'pl')).cells).toMatchObject({ Przychody: '0 zł', Koszty: '200 zł', Wynik: '−200 zł' });
  expect((await rowFigures(page, 'Do własnego użytku', 'Dom', 'pl')).cells).toMatchObject({ 'Koszt utrzymania': '12 000 zł' });
  expect(await cards(page, 'pl')).toEqual({ 'Przychody z najmu': '2500 zł', 'Koszty najmu': '650 zł', 'Wynik najmu': '+1850 zł', 'Koszt utrzymania': '12 000 zł' });
  expect(await cardHint(page, texts.pl.rentalCosts, 'pl')).toContain(texts.pl.costsHint);
  await expect(page.getByText(texts.pl.note)).toBeVisible();

  await page.getByRole('button', { name: texts.pl.prev, exact: true }).click();
  await expect(monthSubtitle(page, 'pl')).toHaveText(`Miesiąc: ${monthLabel(-1, 'pl')}`);
  await expect.poll(() => cards(page, 'pl')).toEqual({ 'Przychody z najmu': '0 zł', 'Koszty najmu': '0 zł', 'Wynik najmu': '0 zł', 'Koszt utrzymania': '0 zł' });
});

test('PMON-14 month figures in English: label, columns, cards, outlays and the note', async ({ page }) => {
  const { account } = await startEnglish(page);
  const renovation = await createCategory(page, 'expense', 'Renovation', 'capital');
  const flat = await createProperty(page, 'City flat');
  await createProperty(page, 'Lake house', 'own_use');
  await record(page, 'expense', account, today, 'Windows', [{ amount: 123_456, category: renovation, asset: flat }]);

  await openProperties(page);
  await expect(monthSubtitle(page)).toHaveText(`Month: ${monthLabel(0)}`);
  await expect(group(page, 'Rental').getByRole('columnheader')).toHaveText(texts.en.rentalHeaders);
  await expect(group(page, 'Own use').getByRole('columnheader')).toHaveText(texts.en.ownUseHeaders);
  await expect.poll(() => outlays(page, 'Rental', 'City flat', 'Costs')).toBe('outlays PLN 1,235');
  expect((await rowFigures(page, 'Rental', 'City flat')).cells).toMatchObject({ Income: 'PLN 0', Costs: 'PLN 0', Result: 'PLN 0' });
  expect(await cards(page)).toEqual({ 'Rental income': 'PLN 0', 'Rental costs': 'PLN 0', 'Rental result': 'PLN 0', 'Cost of living': 'PLN 0' });
  expect(await cardHint(page, texts.en.rentalCosts)).toContain(texts.en.costsHint);
  await expect(page.getByText(texts.en.note)).toBeVisible();
});

test('PMON-15 at 960x640 long names and large amounts fit without horizontal scrolling', async ({ page }) => {
  const { account, category } = await startPolish(page);
  await page.setViewportSize({ width: 960, height: 640 });
  const rent = await createCategory(page, 'income', 'Czynsz najmu');
  const renovation = await createCategory(page, 'expense', 'Remont', 'capital');
  const longRental = 'Mieszkanie przy bardzo długiej ulicy Testowej numer sto dwadzieścia trzy';
  const longOwn = 'Dom rodzinny pod lasem przy bardzo długiej ulicy Sosnowej numer czterdzieści';
  const longNotes = 'Lokal mieszkalny 74 m2 na trzecim piętrze, z balkonem, piwnicą i miejscem postojowym w garażu podziemnym';
  const rental = await invoke<number>(page, 'create_asset', {
    input: { kind: 'real_estate', role: 'rental', name: longRental, purchase_date: '2015-09-30', purchase_price: 123_456_789, currency: 'PLN', notes: longNotes },
  });
  const loss = await createProperty(page, 'Lokal usługowy');
  const own = await invoke<number>(page, 'create_asset', {
    input: { kind: 'real_estate', role: 'own_use', name: longOwn, purchase_date: '2010-06-01', purchase_price: 98_765_432, currency: 'PLN', notes: longNotes },
  });
  await invoke(page, 'save_asset_valuation', { assetId: rental, originalDate: null, date: '2025-06-30', value: 999_999_999, today: isoDate(new Date()) });
  await record(page, 'income', account, today, 'Czynsz', [{ amount: 999_999_999, category: rent, asset: rental }]);
  await record(page, 'expense', account, today, 'Rachunek', [{ amount: 888_888_888, category: category('Rachunki'), asset: rental }]);
  await record(page, 'expense', account, today, 'Remont', [{ amount: 777_777_777, category: renovation, asset: rental }]);
  await record(page, 'expense', account, today, 'Strata', [{ amount: 999_999_999, category: category('Rachunki'), asset: loss }]);
  await record(page, 'expense', account, today, 'Utrzymanie', [{ amount: 987_654_321, category: category('Rachunki'), asset: own }]);
  await record(page, 'expense', account, today, 'Dach', [{ amount: 876_543_210, category: renovation, asset: own }]);

  await openProperties(page, 'pl');
  await expect.poll(() => outlays(page, 'Do własnego użytku', longOwn, 'Koszt utrzymania', 'pl')).toBe('nakłady 8 765 432 zł');
  expect((await rowFigures(page, 'Na wynajem', longRental, 'pl')).cells).toMatchObject({ Przychody: '10 000 000 zł', Koszty: '8 888 889 zł', Wynik: '+1 111 111 zł' });
  expect((await rowFigures(page, 'Na wynajem', 'Lokal usługowy', 'pl')).cells).toMatchObject({ Wynik: '−10 000 000 zł' });
  await expect(page.getByRole('status')).toHaveCount(0, { timeout: 15_000 });

  const overflow = await page.evaluate((summaryName) => ({
    page: document.documentElement.scrollWidth - window.innerWidth,
    tables: [...document.querySelectorAll('section.group .table-card')].map((element) => element.scrollWidth - element.clientWidth),
    cells: [...document.querySelectorAll('section.group td')].map((element) => element.scrollWidth - element.clientWidth),
    cards: [...document.querySelectorAll(`section[aria-label="${summaryName}"] > *`)].map((element) => element.scrollWidth - element.clientWidth),
  }), texts.pl.summary);
  test.info().annotations.push({ type: 'overflow', description: JSON.stringify(overflow) });
  expect.soft(overflow.page).toBeLessThanOrEqual(0);
  for (const value of [...overflow.tables, ...overflow.cells, ...overflow.cards]) expect.soft(value).toBeLessThanOrEqual(1);
  expect(overflow.cards.length).toBe(4);

  await expectInViewport(page, monthSubtitle(page, 'pl'));
  for (const card of await summary(page, 'pl').locator(':scope > *').all()) {
    await card.scrollIntoViewIfNeeded();
    await expectInViewport(page, card);
  }
  for (const name of [longRental, 'Lokal usługowy', longOwn]) {
    for (const button of [
      page.getByRole('button', { name: new RegExp(`^Wyceny: ${name}`) }),
      page.getByRole('button', { name: texts.pl.edit(name), exact: true }),
      page.getByRole('button', { name: texts.pl.sell(name), exact: true }),
      page.getByRole('button', { name: texts.pl.handOver(name), exact: true }),
    ]) {
      await button.scrollIntoViewIfNeeded();
      await expectInViewport(page, button);
      await expectUncovered(button);
    }
  }
  for (const [groupName, name, column] of [
    ['Na wynajem', longRental, 3],
    ['Na wynajem', 'Lokal usługowy', 3],
    ['Do własnego użytku', longOwn, 1],
  ] as const) {
    const cell = row(group(page, groupName), name, 'pl').getByRole('cell').nth(column);
    await cell.scrollIntoViewIfNeeded();
    await expectInViewport(page, cell);
  }
});
