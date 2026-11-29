import { DatabaseSync } from 'node:sqlite';
import { test, expect, type App } from './fixtures';
import { fillTransaction, goTo, isoDate, lastProfile, openProfileAfterRestart, quickAdd, startApp, startWithAccount, type TransactionData } from './helpers';
import type { Locator, Page } from '@playwright/test';

type Language = 'en' | 'pl';
type Role = 'rental' | 'own_use';

const texts = {
  en: {
    nav: 'Properties',
    dashboard: 'Dashboard',
    settings: 'Settings',
    toggle: /^Properties/,
    back: 'Back to properties',
    notFound: 'This property does not exist.',
    moduleOff: 'The Properties module is off. Turn it on in Settings, under Modules.',
    openSettings: 'Go to Settings',
    periodPrefix: 'Period: ',
    periodHint: '12 months up to the month selected at the top',
    summary: 'Period summary',
    income: 'Income, 12 months',
    costs: 'Operating costs, 12 months',
    result: 'Result, 12 months',
    yield: 'Yield',
    monthCost: (month: string) => `Cost of living, ${month}`,
    average: 'Average per month',
    totalCosts: 'Total costs, 12 months',
    value: 'Value',
    matrixRental: 'Result month by month',
    matrixOwnUse: 'Cost of living month by month',
    category: 'Category',
    total: 'Total',
    incomeTotal: 'Total income',
    costsTotal: 'Total costs',
    resultRow: 'Result',
    costOfLivingRow: 'Cost of living',
    matrixEmpty: 'No income or costs assigned to this property in this period.',
    capex: 'Capital outlays',
    capexHint: 'Shown separately, not part of costs or the result.',
    capexEmpty: 'No capital outlays in this period.',
    capexHeaders: ['Date', 'Description', 'Amount'],
    compare: 'Cost comparison',
    compareHint: 'operating costs in the same period, active properties',
    compareHeaders: ['Property', 'Average / month', 'Total, 12 months'],
    thisOne: '(this property)',
    rental: 'Rental',
    ownUse: 'Own use',
    yieldNone: 'Add a valuation to calculate the yield.',
    prev: 'Previous month',
    next: 'Next month',
    edit: (name: string) => `Edit: ${name}`,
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
    back: 'Wróć do listy nieruchomości',
    notFound: 'Nie ma takiej nieruchomości.',
    moduleOff: 'Moduł Nieruchomości jest wyłączony. Włącz go w Ustawieniach, w sekcji Moduły.',
    openSettings: 'Przejdź do Ustawień',
    periodPrefix: 'Okres: ',
    periodHint: '12 miesięcy do miesiąca wybranego na górze',
    summary: 'Podsumowanie okresu',
    income: 'Przychody, 12 mies.',
    costs: 'Koszty operacyjne, 12 mies.',
    result: 'Wynik, 12 mies.',
    yield: 'Rentowność',
    monthCost: (month: string) => `Koszt utrzymania, ${month}`,
    average: 'Średnio za miesiąc',
    totalCosts: 'Koszty razem, 12 mies.',
    value: 'Wartość',
    matrixRental: 'Wynik miesiąc po miesiącu',
    matrixOwnUse: 'Koszty utrzymania miesiąc po miesiącu',
    category: 'Kategoria',
    total: 'Razem',
    incomeTotal: 'Przychody razem',
    costsTotal: 'Koszty razem',
    resultRow: 'Wynik',
    costOfLivingRow: 'Koszt utrzymania',
    matrixEmpty: 'Brak przychodów i kosztów przypisanych do tej nieruchomości w tym okresie.',
    capex: 'Nakłady inwestycyjne',
    capexHint: 'Pokazywane osobno, nie wchodzą do kosztów ani wyniku.',
    capexEmpty: 'Brak nakładów inwestycyjnych w tym okresie.',
    capexHeaders: ['Data', 'Opis', 'Kwota'],
    compare: 'Porównanie kosztów',
    compareHint: 'koszty operacyjne w tym samym okresie, aktywne nieruchomości',
    compareHeaders: ['Nieruchomość', 'Średnio / mies.', 'Razem, 12 mies.'],
    thisOne: '(ta nieruchomość)',
    rental: 'Na wynajem',
    ownUse: 'Do własnego użytku',
    yieldNone: 'Dodaj wycenę, aby policzyć rentowność.',
    prev: 'Poprzedni miesiąc',
    next: 'Następny miesiąc',
    edit: (name: string) => `Edytuj: ${name}`,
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

function monthLabel(offset: number, language: Language = 'en') {
  const date = new Date(now.getFullYear(), now.getMonth() + offset, 1);
  return `${texts[language].months[date.getMonth()]} ${date.getFullYear()}`;
}

function dateText(iso: string, language: Language = 'en') {
  const [year, month, dayOfMonth] = iso.split('-');
  return language === 'en' ? `${dayOfMonth}/${month}/${year}` : `${dayOfMonth}.${month}.${year}`;
}

function normalise(text: string) {
  return text.replace(/\s+/g, ' ').trim();
}

function parseEnglish(text: string) {
  const negative = text.startsWith('−') || text.startsWith('-');
  const digits = text.replace(/[^0-9.]/g, '');
  return (negative ? -1 : 1) * Number(digits);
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

interface PropertyOptions {
  role?: Role;
  kind?: 'real_estate' | 'other' | 'vehicle';
  currency?: string;
  notes?: string;
  purchaseDate?: string | null;
  purchasePrice?: number | null;
}

async function createProperty(page: Page, name: string, options: PropertyOptions = {}) {
  const kind = options.kind ?? 'real_estate';
  return invoke<number>(page, 'create_asset', {
    input: {
      kind,
      role: kind === 'vehicle' ? 'vehicle' : (options.role ?? 'rental'),
      name,
      purchase_date: options.purchaseDate ?? null,
      purchase_price: options.purchasePrice ?? null,
      currency: options.currency ?? 'PLN',
      notes: options.notes ?? '',
    },
  });
}

async function createCategory(page: Page, kind: 'income' | 'expense', name: string, expenseClass: 'operating' | 'capital' | null = null) {
  return invoke<number>(page, 'create_category', { kind, name, expenseClass });
}

async function createAccount(page: Page, name: string, currency = 'PLN', openingDate = day(-11, 1)) {
  return invoke<number>(page, 'create_account', {
    input: { name, type: 'current', loan_direction: null, counterparty: null, due_date: null, currency, opening_balance: 0, opening_date: openingDate, notes: '' },
  });
}

async function saveValuation(page: Page, assetId: number, date: string, value: number) {
  await invoke(page, 'save_asset_valuation', { assetId, originalDate: null, date, value, today: isoDate(new Date()) });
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

async function openProperties(page: Page, language: Language = 'en') {
  await goTo(page, texts[language].dashboard);
  await goTo(page, texts[language].nav);
  await expect(page.getByRole('heading', { level: 1, name: texts[language].nav, exact: true })).toBeVisible();
}

function heading(page: Page, name: string) {
  return page.getByRole('heading', { level: 1, name, exact: true });
}

function periodLabel(page: Page, language: Language = 'en') {
  return page.getByText(new RegExp(`^${texts[language].periodPrefix}`));
}

async function expectDetail(page: Page, name: string, language: Language = 'en') {
  await expect(heading(page, name)).toBeVisible();
  await expect(periodLabel(page, language)).toBeVisible();
}

async function openDetail(page: Page, name: string, language: Language = 'en') {
  await openProperties(page, language);
  await page.getByRole('link', { name, exact: true }).click();
  await expectDetail(page, name, language);
}

async function navigate(page: Page, path: string) {
  await page.evaluate((href) => {
    const host = document.querySelector('nav') ?? document.body;
    const link = document.createElement('a');
    link.href = href;
    link.textContent = 'test link';
    host.appendChild(link);
    link.click();
    link.remove();
  }, path);
}

function summary(page: Page, language: Language = 'en') {
  return page.getByRole('region', { name: texts[language].summary, exact: true });
}

async function cardEntries(page: Page, language: Language = 'en') {
  const region = summary(page, language);
  if ((await region.count()) === 0) return [];
  return region.locator(':scope > *').evaluateAll((items) => items.map((item) => [...item.children].map((child) => (child as HTMLElement).innerText)));
}

async function cards(page: Page, language: Language = 'en'): Promise<Record<string, string>> {
  const entries = await cardEntries(page, language);
  return Object.fromEntries(entries.map((parts) => [normalise(parts[0] ?? ''), normalise(parts[1] ?? '')]));
}

async function cardHints(page: Page, language: Language = 'en'): Promise<Record<string, string>> {
  const entries = await cardEntries(page, language);
  return Object.fromEntries(entries.map((parts) => [normalise(parts[0] ?? ''), normalise(parts.slice(2).join(' '))]));
}

interface Matrix {
  headers: string[];
  rows: string[][];
}

function matrixTable(page: Page, name: string) {
  return page.getByRole('table', { name, exact: true });
}

async function matrix(page: Page, name: string): Promise<Matrix | null> {
  const table = matrixTable(page, name);
  if ((await table.count()) === 0) return null;
  return table.evaluate((element) => {
    const text = (node: Element) => {
      const copy = node.cloneNode(true) as HTMLElement;
      copy.querySelectorAll('[aria-hidden="true"]').forEach((hidden) => hidden.remove());
      return (copy.textContent ?? '').replace(/\s+/g, ' ').trim();
    };
    return {
      headers: [...element.querySelectorAll('thead th')].map(text),
      rows: [...element.querySelectorAll('tbody tr')].map((tr) => [...tr.children].map(text)),
    };
  });
}

function monthHeaders(language: Language = 'en', end = 0) {
  return [texts[language].category, ...Array.from({ length: 12 }, (_, i) => monthLabel(end + i - 11, language)), texts[language].total];
}

function line(name: string, values: Record<number, string>, total: string, end = 0) {
  return [name, ...Array.from({ length: 12 }, (_, i) => values[end + i - 11] ?? '–'), total];
}

function rowOf(m: Matrix | null, name: string) {
  return m?.rows.find((r) => r[0] === name) ?? null;
}

async function tableRows(page: Page, name: string) {
  const table = page.getByRole('table', { name, exact: true });
  return table.evaluate((element) => {
    const text = (node: Element) => {
      const parts = (node as HTMLElement).innerText.split('\n').map((part) => part.replace(/\s+/g, ' ').trim());
      return parts.filter((part) => part !== '').join(' ');
    };
    return {
      headers: [...element.querySelectorAll('thead th')].map(text),
      rows: [...element.querySelectorAll('tbody tr')].map((tr) => [...tr.children].map(text)),
      footer: [...element.querySelectorAll('tfoot tr')].map((tr) => [...tr.children].map(text)),
    };
  });
}

function group(page: Page, name: string) {
  return page.getByRole('region', { name, exact: true });
}

function listRow(scope: Locator, name: string, language: Language = 'en') {
  return scope.getByRole('row').filter({ has: scope.page().getByRole('button', { name: texts[language].edit(name), exact: true }) });
}

async function listFigure(page: Page, groupName: string, name: string, column: string) {
  const scope = group(page, groupName);
  const headers = (await scope.getByRole('columnheader').allInnerTexts()).map(normalise);
  const values = await listRow(scope, name)
    .locator(':scope > th, :scope > td')
    .evaluateAll((cells) =>
      cells.map((cell) => {
        const copy = cell.cloneNode(true) as HTMLElement;
        copy.querySelector('.capex')?.remove();
        return copy.textContent ?? '';
      }),
    );
  return normalise(values[headers.indexOf(column)] ?? '');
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

function seed(app: App, statements: (db: DatabaseSync) => void) {
  const db = new DatabaseSync(app.file('profiles', lastProfile(app).id, 'budget.db'));
  try {
    statements(db);
  } finally {
    db.close();
  }
}

async function openQuickAdd(page: Page) {
  await page.getByRole('navigation').getByRole('button', { name: texts.en.add }).click();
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

async function expectInViewport(page: Page, locator: Locator) {
  const viewport = await page.evaluate(() => ({ width: window.innerWidth, height: window.innerHeight }));
  const box = (await locator.boundingBox())!;
  expect(box.x).toBeGreaterThanOrEqual(0);
  expect(box.y).toBeGreaterThanOrEqual(0);
  expect(box.x + box.width).toBeLessThanOrEqual(viewport.width);
  expect(box.y + box.height).toBeLessThanOrEqual(viewport.height);
}

test('PDET-01 the name in the list opens the detail page; English labels of an empty rental and own-use page; back to the list', async ({ page }) => {
  await startEnglish(page);
  await createProperty(page, 'Flat A', { notes: '52 m2', purchaseDate: '2019-03-15', purchasePrice: 45_000_000 });
  await createProperty(page, 'Home', { role: 'own_use' });

  await openProperties(page);
  await expect(page.getByRole('link', { name: 'Flat A', exact: true })).toBeVisible();
  await page.getByRole('link', { name: 'Flat A', exact: true }).click();
  await expectDetail(page, 'Flat A');
  await expect(page.getByText(/^Rental · Real estate/)).toHaveText('Rental · Real estate · 52 m2 · Purchased: 15/03/2019 · PLN 450,000');
  await expect(periodLabel(page)).toHaveText(`Period: ${monthLabel(-11)} – ${monthLabel(0)}`);
  await expect(page.getByText(texts.en.periodHint, { exact: true })).toBeVisible();

  await expect.poll(() => cards(page)).toEqual({ [texts.en.income]: 'PLN 0', [texts.en.costs]: 'PLN 0', [texts.en.result]: 'PLN 0', [texts.en.yield]: '–' });
  expect(await cardHints(page)).toEqual({
    [texts.en.income]: 'on average PLN 0 a month',
    [texts.en.costs]: 'excluding capital outlays',
    [texts.en.result]: 'income − costs',
    [texts.en.yield]: texts.en.yieldNone,
  });
  await expect(page.getByRole('heading', { level: 2, name: texts.en.matrixRental, exact: true })).toBeVisible();
  await expect(page.getByText('categories × months, amounts in PLN', { exact: true })).toBeVisible();
  await expect(page.getByText(texts.en.matrixEmpty, { exact: true })).toBeVisible();
  await expect(matrixTable(page, texts.en.matrixRental)).toHaveCount(0);
  await expect(page.getByRole('heading', { level: 2, name: texts.en.capex, exact: true })).toBeVisible();
  await expect(page.getByText(texts.en.capexHint, { exact: true })).toBeVisible();
  await expect(page.getByText(texts.en.capexEmpty, { exact: true })).toBeVisible();
  await expect(page.getByRole('heading', { level: 2, name: texts.en.compare, exact: true })).toBeVisible();
  await expect(page.getByText(texts.en.compareHint, { exact: true })).toBeVisible();
  const comparison = await tableRows(page, texts.en.compare);
  expect(comparison.headers).toEqual(texts.en.compareHeaders);
  expect(comparison.rows.map((r) => r[0]).sort()).toEqual(['Flat A (this property) Rental', 'Home Own use']);

  await page.getByRole('link', { name: texts.en.back, exact: true }).click();
  await expect(heading(page, texts.en.nav)).toBeVisible();
  await page.getByRole('link', { name: 'Home', exact: true }).click();
  await expectDetail(page, 'Home');
  await expect(page.getByText(/^Own use · Real estate/)).toHaveText('Own use · Real estate');
  await expect.poll(() => cards(page)).toEqual({ [texts.en.monthCost(monthLabel(0))]: 'PLN 0', [texts.en.average]: 'PLN 0', [texts.en.totalCosts]: 'PLN 0', [texts.en.value]: '–' });
  expect(await cardHints(page)).toEqual({
    [texts.en.monthCost(monthLabel(0))]: 'operating costs of the month',
    [texts.en.average]: '12-month costs / 12',
    [texts.en.totalCosts]: 'excluding capital outlays',
    [texts.en.value]: 'no valuation',
  });
  await expect(page.getByRole('heading', { level: 2, name: texts.en.matrixOwnUse, exact: true })).toBeVisible();
  await expect(page.getByText(texts.en.matrixEmpty, { exact: true })).toBeVisible();
  await page.getByRole('link', { name: texts.en.back, exact: true }).click();
  await expect(heading(page, texts.en.nav)).toBeVisible();
});

test('PDET-02 the period is the 12 months up to the KPI month, boundary days included; the KPI arrows move it', async ({ page }) => {
  const { account, category } = await startEnglish(page);
  const rent = await createCategory(page, 'income', 'Rent');
  const flat = await createProperty(page, 'Flat A');
  await record(page, 'income', account, day(-11, 1), 'First day', [{ amount: 100_000, category: rent, asset: flat }]);
  await record(page, 'income', account, day(1, 0), 'Last day', [{ amount: 20_000, category: rent, asset: flat }]);
  await record(page, 'expense', account, day(-11, 1), 'First day bill', [{ amount: 3_000, category: category('Bills'), asset: flat }]);
  await record(page, 'expense', account, day(1, 0), 'Last day bill', [{ amount: 4_000, category: category('Bills'), asset: flat }]);
  await record(page, 'income', account, day(-11, 0), 'Day before', [{ amount: 500_000, category: rent, asset: flat }]);
  await record(page, 'expense', account, day(-11, 0), 'Bill before', [{ amount: 60_000, category: category('Bills'), asset: flat }]);
  await record(page, 'income', account, day(1, 1), 'Day after', [{ amount: 700_000, category: rent, asset: flat }]);
  await record(page, 'expense', account, day(1, 1), 'Bill after', [{ amount: 80_000, category: category('Bills'), asset: flat }]);

  await openDetail(page, 'Flat A');
  await expect(periodLabel(page)).toHaveText(`Period: ${monthLabel(-11)} – ${monthLabel(0)}`);
  await expect.poll(() => cards(page).then((c) => [c[texts.en.income], c[texts.en.costs], c[texts.en.result]])).toEqual(['PLN 1,200', 'PLN 70', '+PLN 1,130']);
  expect(await matrix(page, texts.en.matrixRental)).toEqual({
    headers: monthHeaders(),
    rows: [
      line('Rent', { [-11]: '1,000', 0: '200' }, '1,200'),
      line(texts.en.incomeTotal, { [-11]: '1,000', 0: '200' }, '1,200'),
      line('Bills', { [-11]: '30', 0: '40' }, '70'),
      line(texts.en.costsTotal, { [-11]: '30', 0: '40' }, '70'),
      line(texts.en.resultRow, { [-11]: '+970', 0: '+160' }, '+1,130'),
    ],
  });

  await page.getByRole('button', { name: texts.en.prev, exact: true }).click();
  await expect(periodLabel(page)).toHaveText(`Period: ${monthLabel(-12)} – ${monthLabel(-1)}`);
  await expect.poll(() => cards(page).then((c) => [c[texts.en.income], c[texts.en.costs], c[texts.en.result]])).toEqual(['PLN 6,000', 'PLN 630', '+PLN 5,370']);
  expect(await matrix(page, texts.en.matrixRental)).toEqual({
    headers: monthHeaders('en', -1),
    rows: [
      line('Rent', { [-12]: '5,000', [-11]: '1,000' }, '6,000', -1),
      line(texts.en.incomeTotal, { [-12]: '5,000', [-11]: '1,000' }, '6,000', -1),
      line('Bills', { [-12]: '600', [-11]: '30' }, '630', -1),
      line(texts.en.costsTotal, { [-12]: '600', [-11]: '30' }, '630', -1),
      line(texts.en.resultRow, { [-12]: '+4,400', [-11]: '+970' }, '+5,370', -1),
    ],
  });

  await page.getByRole('button', { name: texts.en.next, exact: true }).click();
  await page.getByRole('button', { name: texts.en.next, exact: true }).click();
  await expect(periodLabel(page)).toHaveText(`Period: ${monthLabel(-10)} – ${monthLabel(1)}`);
  await expect.poll(() => cards(page).then((c) => [c[texts.en.income], c[texts.en.costs], c[texts.en.result]])).toEqual(['PLN 7,200', 'PLN 840', '+PLN 6,360']);
  expect((await matrix(page, texts.en.matrixRental))!.headers).toEqual(monthHeaders('en', 1));
  expect(rowOf(await matrix(page, texts.en.matrixRental), 'Rent')).toEqual(line('Rent', { 0: '200', 1: '7,000' }, '7,200', 1));
});

test('PDET-03 rental matrix: income and operating cost categories per month with totals and the signed result; cards match', async ({ page }) => {
  const { account, category } = await startEnglish(page);
  const rent = await createCategory(page, 'income', 'Rent');
  const parking = await createCategory(page, 'income', 'Parking');
  const flat = await createProperty(page, 'Flat A');
  const other = await createProperty(page, 'Flat B');
  await record(page, 'income', account, day(-11, 1), 'Rent 1', [{ amount: 200_000, category: rent, asset: flat }]);
  await record(page, 'income', account, day(-6, 10), 'Rent 2', [{ amount: 200_000, category: rent, asset: flat }]);
  await record(page, 'income', account, day(0, 5), 'Rent 3', [{ amount: 200_000, category: rent, asset: flat }]);
  await record(page, 'income', account, day(0, 6), 'Rent extra', [{ amount: 50_000, category: rent, asset: flat }]);
  await record(page, 'income', account, day(-6, 11), 'Parking', [{ amount: 15_000, category: parking, asset: flat }]);
  await record(page, 'expense', account, day(-11, 3), 'Water', [{ amount: 30_040, category: category('Bills'), asset: flat }]);
  await record(page, 'expense', account, day(-6, 3), 'Heating', [{ amount: 120_000, category: category('Bills'), asset: flat }]);
  await record(page, 'expense', account, day(-3, 3), 'Fees', [{ amount: 250_000, category: category('Housing'), asset: flat }]);
  await record(page, 'income', account, day(0, 5), 'Other flat rent', [{ amount: 999_900, category: rent, asset: other }]);
  await record(page, 'expense', account, day(-6, 3), 'Other flat bill', [{ amount: 77_700, category: category('Bills'), asset: other }]);
  await record(page, 'expense', account, day(-6, 3), 'No property', [{ amount: 55_500, category: category('Food'), asset: null }]);

  await openDetail(page, 'Flat A');
  await expect.poll(() => matrix(page, texts.en.matrixRental)).toEqual({
    headers: monthHeaders(),
    rows: [
      line('Parking', { [-6]: '150' }, '150'),
      line('Rent', { [-11]: '2,000', [-6]: '2,000', 0: '2,500' }, '6,500'),
      line(texts.en.incomeTotal, { [-11]: '2,000', [-6]: '2,150', 0: '2,500' }, '6,650'),
      line('Bills', { [-11]: '300', [-6]: '1,200' }, '1,500'),
      line('Housing', { [-3]: '2,500' }, '2,500'),
      line(texts.en.costsTotal, { [-11]: '300', [-6]: '1,200', [-3]: '2,500' }, '4,000'),
      line(texts.en.resultRow, { [-11]: '+1,700', [-6]: '+950', [-3]: '−2,500', 0: '+2,500' }, '+2,650'),
    ],
  });
  expect(await cards(page)).toEqual({ [texts.en.income]: 'PLN 6,650', [texts.en.costs]: 'PLN 4,000', [texts.en.result]: '+PLN 2,650', [texts.en.yield]: '–' });
  expect((await cardHints(page))[texts.en.income]).toBe('on average PLN 554 a month');
  const green = await tokenColor(page, '--income');
  const resultCard = summary(page).locator(':scope > *').filter({ hasText: texts.en.result }).locator('strong');
  expect(await resultCard.evaluate((element) => getComputedStyle(element).color)).toBe(green);

  await page.getByRole('link', { name: texts.en.back, exact: true }).click();
  await page.getByRole('link', { name: 'Flat B', exact: true }).click();
  await expectDetail(page, 'Flat B');
  await expect.poll(() => matrix(page, texts.en.matrixRental).then((m) => m?.rows.map((r) => r[0]))).toEqual(['Rent', texts.en.incomeTotal, 'Bills', texts.en.costsTotal, texts.en.resultRow]);
  expect(await cards(page)).toMatchObject({ [texts.en.income]: 'PLN 9,999', [texts.en.costs]: 'PLN 777', [texts.en.result]: '+PLN 9,222' });
});

test('PDET-04 own-use matrix: cost categories and the cost of living row, no income; cards with the month, the average and the value', async ({ page }) => {
  const { account, category } = await startEnglish(page);
  const renovation = await createCategory(page, 'expense', 'Renovation', 'capital');
  const home = await createProperty(page, 'Home', { role: 'own_use', currency: 'EUR' });
  await createProperty(page, 'Cottage', { role: 'own_use' });
  await saveValuation(page, home, '2024-01-01', 25_000_000);
  await record(page, 'expense', account, day(-11, 4), 'Gas', [{ amount: 20_000, category: category('Bills'), asset: home }]);
  await record(page, 'expense', account, day(0, 4), 'Gas now', [{ amount: 25_000, category: category('Bills'), asset: home }]);
  await record(page, 'expense', account, day(-5, 4), 'Service charge', [{ amount: 100_000, category: category('Housing'), asset: home }]);
  await record(page, 'income', account, day(0, 4), 'Sublet room', [{ amount: 100_000, category: category('Other income', 'income'), asset: home }]);
  await record(page, 'expense', account, day(-2, 4), 'Roof', [{ amount: 500_000, category: renovation, asset: home }]);

  await openDetail(page, 'Home');
  await expect.poll(() => matrix(page, texts.en.matrixOwnUse)).toEqual({
    headers: monthHeaders(),
    rows: [
      line('Bills', { [-11]: '200', 0: '250' }, '450'),
      line('Housing', { [-5]: '1,000' }, '1,000'),
      line(texts.en.costOfLivingRow, { [-11]: '200', [-5]: '1,000', 0: '250' }, '1,450'),
    ],
  });
  await expect(matrixTable(page, texts.en.matrixRental)).toHaveCount(0);
  expect(await cards(page)).toEqual({
    [texts.en.monthCost(monthLabel(0))]: 'PLN 250',
    [texts.en.average]: 'PLN 121',
    [texts.en.totalCosts]: 'PLN 1,450',
    [texts.en.value]: '€250,000',
  });
  expect((await cardHints(page))[texts.en.value]).toBe('valuation as of 01/01/2024');
  const capex = await tableRows(page, texts.en.capex);
  expect(capex.rows).toEqual([[dateText(day(-2, 4)), 'Roof Renovation', 'PLN 5,000']]);

  await page.getByRole('table', { name: texts.en.compare }).getByRole('link', { name: 'Cottage', exact: true }).click();
  await expectDetail(page, 'Cottage');
  await expect.poll(() => cards(page)).toEqual({ [texts.en.monthCost(monthLabel(0))]: 'PLN 0', [texts.en.average]: 'PLN 0', [texts.en.totalCosts]: 'PLN 0', [texts.en.value]: '–' });
  expect((await cardHints(page))[texts.en.value]).toBe('no valuation');
  await expect(page.getByText(texts.en.matrixEmpty, { exact: true })).toBeVisible();
  await page.getByRole('table', { name: texts.en.compare }).getByRole('link', { name: 'Home', exact: true }).click();
  await expectDetail(page, 'Home');
  await expect.poll(() => cards(page).then((c) => c[texts.en.totalCosts])).toBe('PLN 1,450');
});

test('PDET-05 split lines count only for their own property; lines without a property are not counted', async ({ page }) => {
  const { account, category } = await startEnglish(page);
  const rent = await createCategory(page, 'income', 'Rent');
  const flatA = await createProperty(page, 'Flat A');
  const flatB = await createProperty(page, 'Flat B');
  const home = await createProperty(page, 'Home', { role: 'own_use' });
  await record(page, 'expense', account, day(-1, 8), 'Shared bills', [
    { amount: 30_000, category: category('Bills'), asset: flatA },
    { amount: 20_000, category: category('Bills'), asset: home },
    { amount: 10_000, category: category('Food'), asset: null },
    { amount: 7_000, category: category('Housing'), asset: flatB },
  ]);
  await record(page, 'income', account, day(0, 8), 'Rents', [
    { amount: 100_000, category: rent, asset: flatA },
    { amount: 40_000, category: rent, asset: flatB },
    { amount: 25_000, category: rent, asset: null },
  ]);

  await openDetail(page, 'Flat A');
  await expect.poll(() => matrix(page, texts.en.matrixRental).then((m) => m?.rows)).toEqual([
    line('Rent', { 0: '1,000' }, '1,000'),
    line(texts.en.incomeTotal, { 0: '1,000' }, '1,000'),
    line('Bills', { [-1]: '300' }, '300'),
    line(texts.en.costsTotal, { [-1]: '300' }, '300'),
    line(texts.en.resultRow, { [-1]: '−300', 0: '+1,000' }, '+700'),
  ]);

  await openDetail(page, 'Flat B');
  await expect.poll(() => matrix(page, texts.en.matrixRental).then((m) => m?.rows)).toEqual([
    line('Rent', { 0: '400' }, '400'),
    line(texts.en.incomeTotal, { 0: '400' }, '400'),
    line('Housing', { [-1]: '70' }, '70'),
    line(texts.en.costsTotal, { [-1]: '70' }, '70'),
    line(texts.en.resultRow, { [-1]: '−70', 0: '+400' }, '+330'),
  ]);

  await openDetail(page, 'Home');
  await expect.poll(() => matrix(page, texts.en.matrixOwnUse).then((m) => m?.rows)).toEqual([
    line('Bills', { [-1]: '200' }, '200'),
    line(texts.en.costOfLivingRow, { [-1]: '200' }, '200'),
  ]);
});

test('PDET-06 EUR lines count in the base currency at the rate stored on the transaction', async ({ page }) => {
  const { account, category } = await startEnglish(page);
  const rent = await createCategory(page, 'income', 'Rent');
  const flat = await createProperty(page, 'Flat A');
  await invoke(page, 'set_rate', { currency: 'EUR', date: day(-11, 1), rate: 4.3 });
  const euro = await createAccount(page, 'Euro account', 'EUR');
  await record(page, 'income', euro, day(-1, 10), 'Rent in EUR', [{ amount: 100_000, category: rent, asset: flat }]);
  await record(page, 'expense', account, day(-1, 10), 'Water', [{ amount: 10_000, category: category('Bills'), asset: flat }]);

  await openDetail(page, 'Flat A');
  await expect.poll(() => matrix(page, texts.en.matrixRental).then((m) => rowOf(m, 'Rent'))).toEqual(line('Rent', { [-1]: '4,300' }, '4,300'));

  await invoke(page, 'set_rate', { currency: 'EUR', date: day(-11, 1), rate: 5 });
  await record(page, 'expense', euro, day(-1, 12), 'Repair in EUR', [{ amount: 10_000, category: category('Bills'), asset: flat }]);
  await openDetail(page, 'Flat A');
  await expect.poll(() => matrix(page, texts.en.matrixRental).then((m) => m?.rows)).toEqual([
    line('Rent', { [-1]: '4,300' }, '4,300'),
    line(texts.en.incomeTotal, { [-1]: '4,300' }, '4,300'),
    line('Bills', { [-1]: '600' }, '600'),
    line(texts.en.costsTotal, { [-1]: '600' }, '600'),
    line(texts.en.resultRow, { [-1]: '+3,700' }, '+3,700'),
  ]);
  expect(await cards(page)).toMatchObject({ [texts.en.income]: 'PLN 4,300', [texts.en.costs]: 'PLN 600', [texts.en.result]: '+PLN 3,700' });
});

test('PDET-07 transfers and transfer parts of a split never count', async ({ app }) => {
  let page = app.page;
  const { account, category } = await startEnglish(page);
  const flat = await createProperty(page, 'Flat A');
  const savings = await createAccount(page, 'Savings');
  const date = day(-4, 10);
  await record(page, 'expense', account, date, 'Water', [{ amount: 30_000, category: category('Bills'), asset: flat }]);
  await invoke(page, 'create_transaction', {
    input: { kind: 'transfer', date, description: 'To savings', account_id: account, to_account_id: savings, amount: 70_000, amount_to: null, lines: [{ amount: 70_000, category_id: category('Bills'), asset_id: flat }] },
  });

  await app.close();
  seed(app, (db) => {
    const transfer = db
      .prepare("INSERT INTO transactions (kind, date, description, account_id, to_account_id, amount, rate_to_base) VALUES ('transfer', ?, 'Seeded transfer', ?, ?, 90000, 1.0)")
      .run(date, account, savings).lastInsertRowid;
    db.prepare('INSERT INTO transaction_lines (transaction_id, amount, category_id, asset_id) VALUES (?, 90000, ?, ?)').run(transfer, category('Bills'), flat);
    const expense = db
      .prepare("INSERT INTO transactions (kind, date, description, account_id, amount, rate_to_base) VALUES ('expense', ?, 'Bills and saving', ?, 50000, 1.0)")
      .run(date, account).lastInsertRowid;
    db.prepare('INSERT INTO transaction_lines (transaction_id, amount, category_id, asset_id) VALUES (?, 30000, ?, ?)').run(expense, category('Bills'), flat);
    db.prepare('INSERT INTO transaction_lines (transaction_id, amount, category_id, asset_id, to_account_id) VALUES (?, 20000, ?, ?, ?)').run(expense, category('Bills'), flat, savings);
  });
  await app.launch();
  await openProfileAfterRestart(app);
  page = app.page;

  await openDetail(page, 'Flat A');
  await expect.poll(() => matrix(page, texts.en.matrixRental).then((m) => rowOf(m, 'Bills'))).toEqual(line('Bills', { [-4]: '600' }, '600'));
  const m = (await matrix(page, texts.en.matrixRental))!;
  expect(rowOf(m, texts.en.costsTotal)).toEqual(line(texts.en.costsTotal, { [-4]: '600' }, '600'));
  expect(rowOf(m, texts.en.resultRow)).toEqual(line(texts.en.resultRow, { [-4]: '−600' }, '−600'));
  expect(m.rows.map((r) => r[0]).filter((name) => ![texts.en.incomeTotal, texts.en.costsTotal, texts.en.resultRow].includes(name))).toEqual(['Bills']);
  expect(await cards(page)).toMatchObject({ [texts.en.income]: 'PLN 0', [texts.en.costs]: 'PLN 600', [texts.en.result]: '−PLN 600' });
});

test('PDET-08 capital outlays are listed separately, newest first, and are not in the matrix, the costs or the result', async ({ page }) => {
  const { account, category } = await startEnglish(page);
  const rent = await createCategory(page, 'income', 'Rent');
  const renovation = await createCategory(page, 'expense', 'Renovation', 'capital');
  const flat = await createProperty(page, 'Flat A');
  const other = await createProperty(page, 'Flat B');
  await record(page, 'income', account, day(0, 2), 'Rent', [{ amount: 200_000, category: rent, asset: flat }]);
  await record(page, 'expense', account, day(0, 2), 'Water', [{ amount: 30_000, category: category('Bills'), asset: flat }]);
  await record(page, 'expense', account, day(-2, 10), 'New kitchen', [{ amount: 500_000, category: renovation, asset: flat }]);
  await record(page, 'expense', account, day(-7, 3), '', [{ amount: 123_456, category: renovation, asset: flat }]);
  await record(page, 'expense', account, day(-11, 0), 'Old roof', [{ amount: 900_000, category: renovation, asset: flat }]);
  await record(page, 'expense', account, day(-1, 5), 'Windows', [
    { amount: 80_000, category: renovation, asset: flat },
    { amount: 4_000, category: category('Bills'), asset: flat },
  ]);
  await record(page, 'expense', account, day(-1, 5), 'Other flat floor', [{ amount: 330_000, category: renovation, asset: other }]);

  await openDetail(page, 'Flat A');
  await expect.poll(() => matrix(page, texts.en.matrixRental).then((m) => m?.rows)).toEqual([
    line('Rent', { 0: '2,000' }, '2,000'),
    line(texts.en.incomeTotal, { 0: '2,000' }, '2,000'),
    line('Bills', { [-1]: '40', 0: '300' }, '340'),
    line(texts.en.costsTotal, { [-1]: '40', 0: '300' }, '340'),
    line(texts.en.resultRow, { [-1]: '−40', 0: '+1,700' }, '+1,660'),
  ]);
  expect(await cards(page)).toMatchObject({ [texts.en.income]: 'PLN 2,000', [texts.en.costs]: 'PLN 340', [texts.en.result]: '+PLN 1,660' });
  const capex = await tableRows(page, texts.en.capex);
  expect(capex.headers).toEqual(texts.en.capexHeaders);
  expect(capex.rows).toEqual([
    [dateText(day(-1, 5)), 'Windows Renovation', 'PLN 800'],
    [dateText(day(-2, 10)), 'New kitchen Renovation', 'PLN 5,000'],
    [dateText(day(-7, 3)), 'Renovation', 'PLN 1,235'],
  ]);
  expect(capex.footer).toEqual([[texts.en.total, 'PLN 7,035']]);
  await expect(page.getByText(texts.en.capexHint, { exact: true })).toBeVisible();
  const comparison = await tableRows(page, texts.en.compare);
  expect(comparison.rows.find((r) => r[0].startsWith('Flat A'))!.slice(1)).toEqual(['PLN 28', 'PLN 340']);
  expect(comparison.rows.find((r) => r[0].startsWith('Flat B'))!.slice(1)).toEqual(['PLN 0', 'PLN 0']);
});

test('PDET-09 yield = 12-month result / value on the last day of the period; a valuation after the period end is not used', async ({ app }) => {
  let page = app.page;
  const { account, category } = await startEnglish(page);
  const rent = await createCategory(page, 'income', 'Rent');
  const renovation = await createCategory(page, 'expense', 'Renovation', 'capital');
  const flat = await createProperty(page, 'Flat A');
  await saveValuation(page, flat, '2024-01-01', 30_000_000);
  await saveValuation(page, flat, day(-11, 15), 40_000_000);
  await record(page, 'income', account, day(-10, 5), 'Rent 1', [{ amount: 1_500_000, category: rent, asset: flat }]);
  await record(page, 'income', account, day(0, 5), 'Rent 2', [{ amount: 1_500_000, category: rent, asset: flat }]);
  await record(page, 'expense', account, day(-5, 5), 'Bills', [{ amount: 680_000, category: category('Bills'), asset: flat }]);
  await record(page, 'expense', account, day(-1, 5), 'Kitchen', [{ amount: 5_000_000, category: renovation, asset: flat }]);
  await app.close();
  seed(app, (db) => {
    db.prepare("INSERT INTO asset_valuations (asset_id, date, value, source) VALUES (?, ?, 100000000, 'manual')").run(flat, day(1, 1));
  });
  await app.launch();
  await openProfileAfterRestart(app);
  page = app.page;

  await openDetail(page, 'Flat A');
  await expect.poll(() => cards(page)).toEqual({ [texts.en.income]: 'PLN 30,000', [texts.en.costs]: 'PLN 6,800', [texts.en.result]: '+PLN 23,200', [texts.en.yield]: '5.8%' });
  expect((await cardHints(page))[texts.en.yield]).toBe(`12-month result / value PLN 400,000 as of ${dateText(day(-11, 15))}`);

  await page.getByRole('button', { name: texts.en.next, exact: true }).click();
  await expect(periodLabel(page)).toHaveText(`Period: ${monthLabel(-10)} – ${monthLabel(1)}`);
  await expect.poll(() => cards(page).then((c) => c[texts.en.yield])).toBe('2.3%');
  expect((await cards(page))[texts.en.result]).toBe('+PLN 23,200');
  expect((await cardHints(page))[texts.en.yield]).toBe(`12-month result / value PLN 1,000,000 as of ${dateText(day(1, 1))}`);
});

test('PDET-10 yield without a valuation, with a value of 0 and without an exchange rate shows a dash and a hint', async ({ page }) => {
  const { account } = await startEnglish(page);
  const rent = await createCategory(page, 'income', 'Rent');
  const flat = await createProperty(page, 'Flat A');
  const euroFlat = await createProperty(page, 'Euro flat', { currency: 'EUR' });
  await record(page, 'income', account, day(0, 5), 'Rent', [{ amount: 2_000_000, category: rent, asset: flat }]);
  await record(page, 'income', account, day(0, 5), 'Rent euro flat', [{ amount: 2_000_000, category: rent, asset: euroFlat }]);

  await openDetail(page, 'Flat A');
  await expect.poll(() => cards(page).then((c) => c[texts.en.yield])).toBe('–');
  expect((await cardHints(page))[texts.en.yield]).toBe(texts.en.yieldNone);

  await saveValuation(page, flat, '2024-01-01', 0);
  await openDetail(page, 'Flat A');
  await expect.poll(() => cards(page).then((c) => c[texts.en.result])).toBe('+PLN 20,000');
  expect((await cards(page))[texts.en.yield]).toBe('–');
  expect((await cardHints(page))[texts.en.yield]).toBe(texts.en.yieldNone);

  await saveValuation(page, euroFlat, '2024-01-01', 10_000_000);
  await openDetail(page, 'Euro flat');
  await expect.poll(() => cards(page).then((c) => c[texts.en.yield])).toBe('–');
  expect((await cardHints(page))[texts.en.yield]).toBe('No EUR rate, the yield cannot be calculated.');

  await invoke(page, 'set_rate', { currency: 'EUR', date: day(-11, 1), rate: 4 });
  await invoke(page, 'set_rate', { currency: 'EUR', date: day(1, 1), rate: 9 });
  await openDetail(page, 'Euro flat');
  await expect.poll(() => cards(page).then((c) => c[texts.en.yield])).toBe('5.0%');
  expect((await cardHints(page))[texts.en.yield]).toBe('12-month result / value €100,000 as of 01/01/2024');
});

test('PDET-11 cost comparison: active properties by 12-month operating costs, averages, links; totals equal the list monthly costs', async ({ page }) => {
  const { account, category } = await startEnglish(page);
  const rent = await createCategory(page, 'income', 'Rent');
  const renovation = await createCategory(page, 'expense', 'Renovation', 'capital');
  const flatA = await createProperty(page, 'Flat A');
  const flatB = await createProperty(page, 'Flat B');
  const home = await createProperty(page, 'Home', { role: 'own_use' });
  await createProperty(page, 'Garage', { kind: 'other' });
  const old = await createProperty(page, 'Old flat');
  const car = await createProperty(page, 'Car', { kind: 'vehicle' });
  for (const offset of [-11, -5, 0]) await record(page, 'expense', account, day(offset, 7), `Bills ${offset}`, [{ amount: 30_000, category: category('Bills'), asset: flatA }]);
  await record(page, 'expense', account, day(-3, 7), 'Kitchen', [{ amount: 1_000_000, category: renovation, asset: flatA }]);
  await record(page, 'expense', account, day(-11, 0), 'Too early', [{ amount: 500_000, category: category('Bills'), asset: flatA }]);
  await record(page, 'income', account, day(0, 7), 'Rent', [{ amount: 300_000, category: rent, asset: flatA }]);
  await record(page, 'expense', account, day(-1, 7), 'Fees', [{ amount: 100_000, category: category('Housing'), asset: flatB }]);
  await record(page, 'expense', account, day(-6, 7), 'Heating', [{ amount: 180_000, category: category('Bills'), asset: home }]);
  await record(page, 'expense', account, day(-2, 7), 'Electricity', [{ amount: 120_000, category: category('Bills'), asset: home }]);
  await record(page, 'expense', account, day(-2, 7), 'Old flat bills', [{ amount: 700_000, category: category('Bills'), asset: old }]);
  await record(page, 'expense', account, day(-2, 7), 'Fuel', [{ amount: 900_000, category: category('Food'), asset: car }]).catch(() => undefined);
  await invoke(page, 'dispose_property', { id: old, input: { disposal: 'handed_over', date: today, price: null, account_id: null, note: '' }, today });

  await openDetail(page, 'Flat A');
  const table = page.getByRole('table', { name: texts.en.compare });
  await expect.poll(() => tableRows(page, texts.en.compare).then((t) => t.rows)).toEqual([
    ['Home Own use', 'PLN 250', 'PLN 3,000'],
    ['Flat B Rental', 'PLN 83', 'PLN 1,000'],
    [`Flat A ${texts.en.thisOne} Rental`, 'PLN 75', 'PLN 900'],
    ['Garage Rental', 'PLN 0', 'PLN 0'],
  ]);
  for (const name of ['Home', 'Flat B', 'Garage']) await expect(table.getByRole('link', { name, exact: true })).toBeVisible();
  await expect(table.getByRole('link', { name: 'Flat A', exact: true })).toHaveCount(0);

  await table.getByRole('link', { name: 'Home', exact: true }).click();
  await expectDetail(page, 'Home');
  await expect.poll(() => tableRows(page, texts.en.compare).then((t) => t.rows)).toEqual([
    [`Home ${texts.en.thisOne} Own use`, 'PLN 250', 'PLN 3,000'],
    ['Flat B Rental', 'PLN 83', 'PLN 1,000'],
    ['Flat A Rental', 'PLN 75', 'PLN 900'],
    ['Garage Rental', 'PLN 0', 'PLN 0'],
  ]);
  await expect(page.getByRole('table', { name: texts.en.compare }).getByRole('link', { name: 'Flat A', exact: true })).toBeVisible();

  await openProperties(page);
  const sums = { 'Flat A': 0, 'Flat B': 0, Home: 0, Garage: 0 };
  for (let step = 0; step < 12; step++) {
    await expect(page.getByText(/^Month: /)).toHaveText(`Month: ${monthLabel(-step)}`);
    sums['Flat A'] += parseEnglish(await listFigure(page, texts.en.rental, 'Flat A', 'Costs'));
    sums['Flat B'] += parseEnglish(await listFigure(page, texts.en.rental, 'Flat B', 'Costs'));
    sums.Garage += parseEnglish(await listFigure(page, texts.en.rental, 'Garage', 'Costs'));
    sums.Home += parseEnglish(await listFigure(page, texts.en.ownUse, 'Home', 'Cost of living'));
    await page.getByRole('button', { name: texts.en.prev, exact: true }).click();
  }
  expect(sums).toEqual({ 'Flat A': 900, 'Flat B': 1_000, Home: 3_000, Garage: 0 });
});

test('PDET-12 a sold property opens from the "Sold and handed over" group, shows its sale in the header, keeps its figures without the sale price and is shown in its own comparison only', async ({ page }) => {
  const { account, category } = await startEnglish(page);
  const flatA = await createProperty(page, 'Flat A');
  const old = await createProperty(page, 'Old flat');
  await record(page, 'expense', account, day(-2, 7), 'Old bills', [{ amount: 120_000, category: category('Bills'), asset: old }]);
  await record(page, 'expense', account, day(-2, 7), 'Flat bills', [{ amount: 24_000, category: category('Bills'), asset: flatA }]);
  await invoke(page, 'dispose_property', { id: old, input: { disposal: 'sold', date: today, price: 10_000_000, account_id: account, note: 'Sold to the tenant' }, today });

  await openProperties(page);
  await expect(page.getByRole('button', { name: /^Show archived/ })).toHaveCount(0);
  await group(page, 'Sold and handed over').getByRole('link', { name: 'Old flat', exact: true }).click();
  await expectDetail(page, 'Old flat');
  await expect(page.locator('.disposal-status strong')).toHaveText(new RegExp(`^Sold on ${dateText(today)} for PLN\\s100,000$`));
  await expect(page.locator('.disposal-status')).toContainText('Sold to the tenant');
  await expect(page.getByRole('button', { name: 'Expect this bill', exact: true })).toHaveCount(0);
  await expect.poll(() => matrix(page, texts.en.matrixRental).then((m) => rowOf(m, 'Bills'))).toEqual(line('Bills', { [-2]: '1,200' }, '1,200'));
  expect(await cards(page)).toMatchObject({ [texts.en.costs]: 'PLN 1,200', [texts.en.result]: '−PLN 1,200' });
  expect((await tableRows(page, texts.en.compare)).rows).toEqual([
    [`Old flat ${texts.en.thisOne} Rental`, 'PLN 100', 'PLN 1,200'],
    ['Flat A Rental', 'PLN 20', 'PLN 240'],
  ]);

  await page.getByRole('table', { name: texts.en.compare }).getByRole('link', { name: 'Flat A', exact: true }).click();
  await expectDetail(page, 'Flat A');
  await expect.poll(() => tableRows(page, texts.en.compare).then((t) => t.rows)).toEqual([[`Flat A ${texts.en.thisOne} Rental`, 'PLN 20', 'PLN 240']]);
});

test('PDET-13 an unknown id and a vehicle show "This property does not exist."', async ({ page }) => {
  await startEnglish(page);
  const flat = await createProperty(page, 'Flat A');
  const car = await createProperty(page, 'Car', { kind: 'vehicle' });

  await openProperties(page);
  await navigate(page, `/properties/${flat + car + 1000}`);
  await expect(page.getByText(texts.en.notFound, { exact: true })).toBeVisible();
  await expect(page.getByRole('navigation')).toBeVisible();
  await expect(summary(page)).toHaveCount(0);

  await navigate(page, `/properties/${car}`);
  await expect(page.getByText(texts.en.notFound, { exact: true })).toBeVisible();
  await expect(heading(page, 'Car')).toHaveCount(0);

  await page.getByRole('link', { name: texts.en.back, exact: true }).click();
  await expect(heading(page, texts.en.nav)).toBeVisible();
  await navigate(page, `/properties/${flat}`);
  await expectDetail(page, 'Flat A');
});

test('PDET-14 with the module off the detail page shows the same note as the list', async ({ page }) => {
  await startEnglish(page);
  const flat = await createProperty(page, 'Flat A');
  await openDetail(page, 'Flat A');

  await setModule(page, false);
  await navigate(page, `/properties/${flat}`);
  await expect(page.getByText(texts.en.moduleOff, { exact: true })).toBeVisible();
  await expect(heading(page, 'Flat A')).toHaveCount(0);
  await expect(summary(page)).toHaveCount(0);
  await page.getByRole('link', { name: texts.en.openSettings, exact: true }).click();
  await expect(heading(page, texts.en.settings)).toBeVisible();

  await setModule(page, true);
  await navigate(page, `/properties/${flat}`);
  await expectDetail(page, 'Flat A');
});

test('PDET-15 Quick add, from the sidebar and with the N key, refreshes the detail page without a reload', async ({ page }) => {
  await startEnglish(page);
  await createCategory(page, 'income', 'Rent');
  await createProperty(page, 'Flat A');
  await createProperty(page, 'Flat B');
  await openDetail(page, 'Flat A');
  await expect(page.getByText(texts.en.matrixEmpty, { exact: true })).toBeVisible();

  await heading(page, 'Flat A').click();
  await page.keyboard.press('n');
  let dialog = quickAdd(page);
  await expect(dialog).toBeVisible();
  await saveWithProperty(page, dialog, { kind: 'Expense', amount: '120', category: 'Bills', description: 'Water' }, 'Flat A');
  await expect.poll(() => matrix(page, texts.en.matrixRental).then((m) => rowOf(m, 'Bills'))).toEqual(line('Bills', { 0: '120' }, '120'));
  expect(await cards(page)).toMatchObject({ [texts.en.costs]: 'PLN 120', [texts.en.result]: '−PLN 120' });

  dialog = await openQuickAdd(page);
  await saveWithProperty(page, dialog, { kind: 'Income', amount: '800', category: 'Rent', description: 'Rent' }, 'Flat A');
  await expect.poll(() => cards(page).then((c) => c[texts.en.result])).toBe('+PLN 680');
  expect(rowOf(await matrix(page, texts.en.matrixRental), texts.en.resultRow)).toEqual(line(texts.en.resultRow, { 0: '+680' }, '+680'));

  dialog = await openQuickAdd(page);
  await saveWithProperty(page, dialog, { kind: 'Expense', amount: '55', category: 'Bills', description: 'Other flat' }, 'Flat B');
  await expect.poll(() => tableRows(page, texts.en.compare).then((t) => t.rows.find((r) => r[0].startsWith('Flat B'))?.[2])).toBe('PLN 55');
  expect((await cards(page))[texts.en.costs]).toBe('PLN 120');
});

test('PDET-16 detail page in Polish: labels, number formats, yield, capital outlays, comparison and the own-use page', async ({ page }) => {
  const { account, category } = await startPolish(page);
  const rent = await createCategory(page, 'income', 'Czynsz najmu');
  const renovation = await createCategory(page, 'expense', 'Remont', 'capital');
  const flat = await createProperty(page, 'Mieszkanie', { notes: '52 m2' });
  await createProperty(page, 'Dom', { role: 'own_use' });
  await saveValuation(page, flat, day(-11, 15), 40_000_000);
  await record(page, 'income', account, day(-10, 5), 'Czynsz 1', [{ amount: 1_500_000, category: rent, asset: flat }]);
  await record(page, 'income', account, day(0, 5), 'Czynsz 2', [{ amount: 1_500_000, category: rent, asset: flat }]);
  await record(page, 'expense', account, day(-5, 5), 'Ogrzewanie', [{ amount: 680_000, category: category('Rachunki'), asset: flat }]);
  await record(page, 'expense', account, day(-2, 10), 'Kuchnia', [{ amount: 500_000, category: renovation, asset: flat }]);

  await openProperties(page, 'pl');
  await page.getByRole('link', { name: 'Mieszkanie', exact: true }).click();
  await expectDetail(page, 'Mieszkanie', 'pl');
  await expect(page.getByText(/^Na wynajem · Nieruchomość/)).toHaveText('Na wynajem · Nieruchomość · 52 m2');
  await expect(periodLabel(page, 'pl')).toHaveText(`Okres: ${monthLabel(-11, 'pl')} – ${monthLabel(0, 'pl')}`);
  await expect(page.getByText(texts.pl.periodHint, { exact: true })).toBeVisible();
  await expect.poll(() => cards(page, 'pl')).toEqual({ [texts.pl.income]: '30 000 zł', [texts.pl.costs]: '6800 zł', [texts.pl.result]: '+23 200 zł', [texts.pl.yield]: '5,8%' });
  expect(await cardHints(page, 'pl')).toEqual({
    [texts.pl.income]: 'średnio 2500 zł miesięcznie',
    [texts.pl.costs]: 'bez nakładów inwestycyjnych',
    [texts.pl.result]: 'przychody − koszty',
    [texts.pl.yield]: `wynik 12 mies. / wartość 400 000 zł z ${dateText(day(-11, 15), 'pl')}`,
  });
  await expect(page.getByText('kategorie × miesiące, kwoty w PLN', { exact: true })).toBeVisible();
  expect(await matrix(page, texts.pl.matrixRental)).toEqual({
    headers: monthHeaders('pl'),
    rows: [
      line('Czynsz najmu', { [-10]: '15 000', 0: '15 000' }, '30 000'),
      line(texts.pl.incomeTotal, { [-10]: '15 000', 0: '15 000' }, '30 000'),
      line('Rachunki', { [-5]: '6800' }, '6800'),
      line(texts.pl.costsTotal, { [-5]: '6800' }, '6800'),
      line(texts.pl.resultRow, { [-10]: '+15 000', [-5]: '−6800', 0: '+15 000' }, '+23 200'),
    ],
  });
  await expect(page.getByText(texts.pl.capexHint, { exact: true })).toBeVisible();
  const capex = await tableRows(page, texts.pl.capex);
  expect(capex.headers).toEqual(texts.pl.capexHeaders);
  expect(capex.rows).toEqual([[dateText(day(-2, 10), 'pl'), 'Kuchnia Remont', '5000 zł']]);
  expect(capex.footer).toEqual([[texts.pl.total, '5000 zł']]);
  await expect(page.getByText(texts.pl.compareHint, { exact: true })).toBeVisible();
  const comparison = await tableRows(page, texts.pl.compare);
  expect(comparison.headers).toEqual(texts.pl.compareHeaders);
  expect(comparison.rows).toEqual([
    [`Mieszkanie ${texts.pl.thisOne} Na wynajem`, '567 zł', '6800 zł'],
    ['Dom Do własnego użytku', '0 zł', '0 zł'],
  ]);

  await page.getByRole('table', { name: texts.pl.compare }).getByRole('link', { name: 'Dom', exact: true }).click();
  await expectDetail(page, 'Dom', 'pl');
  await expect.poll(() => cards(page, 'pl')).toEqual({
    [texts.pl.monthCost(monthLabel(0, 'pl'))]: '0 zł',
    [texts.pl.average]: '0 zł',
    [texts.pl.totalCosts]: '0 zł',
    [texts.pl.value]: '–',
  });
  expect(await cardHints(page, 'pl')).toEqual({
    [texts.pl.monthCost(monthLabel(0, 'pl'))]: 'koszty operacyjne miesiąca',
    [texts.pl.average]: 'koszty 12 mies. / 12',
    [texts.pl.totalCosts]: 'bez nakładów inwestycyjnych',
    [texts.pl.value]: 'brak wyceny',
  });
  await expect(page.getByRole('heading', { level: 2, name: texts.pl.matrixOwnUse, exact: true })).toBeVisible();
  await expect(page.getByText(texts.pl.matrixEmpty, { exact: true })).toBeVisible();
  await expect(page.getByText(texts.pl.capexEmpty, { exact: true })).toBeVisible();

  await page.getByRole('button', { name: texts.pl.prev, exact: true }).click();
  await expect(periodLabel(page, 'pl')).toHaveText(`Okres: ${monthLabel(-12, 'pl')} – ${monthLabel(-1, 'pl')}`);
  await page.getByRole('link', { name: texts.pl.back, exact: true }).click();
  await expect(heading(page, texts.pl.nav)).toBeVisible();
});

test('PDET-17 at 960x640 the page has no horizontal scroll; the matrix scrolls inside its card with the category column fixed', async ({ page }) => {
  const { account, category } = await startPolish(page);
  await page.setViewportSize({ width: 960, height: 640 });
  const longName = 'Mieszkanie przy bardzo długiej ulicy Testowej numer sto dwadzieścia trzy';
  const otherName = 'Dom rodzinny pod lasem przy bardzo długiej ulicy Sosnowej numer czterdzieści';
  const longNotes = 'Lokal mieszkalny 74 m2 na trzecim piętrze, z balkonem, piwnicą i miejscem postojowym w garażu podziemnym';
  const rent = await createCategory(page, 'income', 'Czynsz najmu z umowy długoterminowej wraz z opłatami');
  const fees = await createCategory(page, 'expense', 'Opłaty administracyjne i fundusz remontowy wspólnoty');
  const renovation = await createCategory(page, 'expense', 'Remont', 'capital');
  const flat = await createProperty(page, longName, { notes: longNotes, purchaseDate: '2015-09-30', purchasePrice: 123_456_789 });
  const home = await createProperty(page, otherName, { role: 'own_use', notes: longNotes });
  await saveValuation(page, flat, '2025-06-30', 999_999_999);
  for (let offset = -11; offset <= 0; offset++) {
    await record(page, 'income', account, day(offset, 3), `Czynsz ${offset}`, [{ amount: 999_999_999, category: rent, asset: flat }]);
    await record(page, 'expense', account, day(offset, 3), `Opłaty ${offset}`, [{ amount: 888_888_888, category: fees, asset: flat }]);
    await record(page, 'expense', account, day(offset, 3), `Rachunki ${offset}`, [{ amount: 777_777_777, category: category('Rachunki'), asset: flat }]);
  }
  await record(page, 'expense', account, day(-1, 3), 'Wymiana wszystkich okien, drzwi balkonowych i parapetów w całym mieszkaniu', [{ amount: 987_654_321, category: renovation, asset: flat }]);
  await record(page, 'expense', account, day(-1, 3), 'Utrzymanie', [{ amount: 987_654_321, category: category('Rachunki'), asset: home }]);

  await openProperties(page, 'pl');
  await page.getByRole('link', { name: longName, exact: true }).click();
  await expectDetail(page, longName, 'pl');
  await expect.poll(() => matrix(page, texts.pl.matrixRental).then((m) => m?.rows.length)).toBe(6);
  await expect(page.getByRole('status')).toHaveCount(0, { timeout: 15_000 });

  const overflow = await page.evaluate((summaryName) => {
    const scroll = document.querySelector('.matrix-scroll') as HTMLElement;
    const ancestors: number[] = [];
    for (let element: HTMLElement | null = document.querySelector('h1'); element; element = element.parentElement) ancestors.push(element.scrollWidth - element.clientWidth);
    const sections = [...document.querySelectorAll('section')].filter((s) => !s.contains(scroll) || s === scroll.closest('section'));
    return {
      page: document.documentElement.scrollWidth - window.innerWidth,
      ancestors,
      sections: sections.map((s) => s.scrollWidth - s.clientWidth),
      cards: [...document.querySelectorAll(`section[aria-label="${summaryName}"] > *`)].map((element) => element.scrollWidth - element.clientWidth),
      listCells: [...document.querySelectorAll('table:not(.matrix) td, table:not(.matrix) th')].map((element) => element.scrollWidth - element.clientWidth),
      matrixScrolls: scroll.scrollWidth - scroll.clientWidth,
    };
  }, texts.pl.summary);
  test.info().annotations.push({ type: 'overflow', description: JSON.stringify(overflow) });
  expect.soft(overflow.page).toBeLessThanOrEqual(0);
  for (const value of [...overflow.ancestors, ...overflow.sections, ...overflow.cards, ...overflow.listCells]) expect.soft(value).toBeLessThanOrEqual(1);
  expect(overflow.cards.length).toBe(4);
  expect(overflow.matrixScrolls).toBeGreaterThan(0);

  await expectInViewport(page, page.getByRole('link', { name: texts.pl.back, exact: true }));
  await expectInViewport(page, periodLabel(page, 'pl'));
  for (const card of await summary(page, 'pl').locator(':scope > *').all()) {
    await card.scrollIntoViewIfNeeded();
    await expectInViewport(page, card);
  }

  const table = matrixTable(page, texts.pl.matrixRental);
  await table.scrollIntoViewIfNeeded();
  const sticky = await table.evaluate((element) => {
    const scroll = element.closest('.matrix-scroll') as HTMLElement;
    scroll.scrollLeft = scroll.scrollWidth;
    const box = scroll.getBoundingClientRect();
    const headers = [...element.querySelectorAll('tbody th')] as HTMLElement[];
    const total = element.querySelector('thead th:last-child') as HTMLElement;
    return {
      scrolled: scroll.scrollLeft,
      lefts: headers.map((th) => Math.round(th.getBoundingClientRect().left - box.left)),
      onTop: headers.map((th) => {
        const rect = th.getBoundingClientRect();
        const hit = document.elementFromPoint(rect.left + rect.width / 2, rect.top + rect.height / 2);
        return hit !== null && (hit === th || th.contains(hit));
      }),
      totalRight: Math.round(total.getBoundingClientRect().right - box.right),
    };
  });
  test.info().annotations.push({ type: 'sticky', description: JSON.stringify(sticky) });
  expect(sticky.scrolled).toBeGreaterThan(0);
  for (const left of sticky.lefts) expect(Math.abs(left)).toBeLessThanOrEqual(1);
  expect(sticky.onTop.every(Boolean)).toBe(true);
  expect(sticky.totalRight).toBeLessThanOrEqual(1);
  expect(await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth)).toBeLessThanOrEqual(0);

  const compare = page.getByRole('table', { name: texts.pl.compare });
  await compare.getByRole('link', { name: otherName, exact: true }).scrollIntoViewIfNeeded();
  await expectInViewport(page, compare.getByRole('link', { name: otherName, exact: true }));
});
