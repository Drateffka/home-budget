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
  return invoke<number>(page, 'create_category', { kind, name, expenseClass, scope: kind === 'expense' ? 'property' : 'general' });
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

async function openQuickAdd(page: Page) {
  await page.getByRole('navigation').getByRole('button', { name: texts.en.add }).click();
  const dialog = quickAdd(page);
  await expect(dialog).toBeVisible();
  return dialog;
}

async function saveWithProperty(page: Page, dialog: Locator, tx: TransactionData, property: string) {
  await dialog.getByRole('combobox', { name: texts.en.property }).selectOption({ label: property });
  await fillTransaction(page, tx);
  await dialog.getByRole('button', { name: texts.en.save, exact: true }).click();
  await expect(dialog).toBeHidden();
}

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
  await record(page, 'expense', account, day(-11, 3), 'Water', [{ amount: 30_040, category: category('Electricity'), asset: flat }]);
  await record(page, 'expense', account, day(-6, 3), 'Heating', [{ amount: 120_000, category: category('Electricity'), asset: flat }]);
  await record(page, 'expense', account, day(-3, 3), 'Fees', [{ amount: 250_000, category: category('Water'), asset: flat }]);
  await record(page, 'income', account, day(0, 5), 'Other flat rent', [{ amount: 999_900, category: rent, asset: other }]);
  await record(page, 'expense', account, day(-6, 3), 'Other flat bill', [{ amount: 77_700, category: category('Electricity'), asset: other }]);
  await record(page, 'expense', account, day(-6, 3), 'No property', [{ amount: 55_500, category: category('Food'), asset: null }]);

  await openDetail(page, 'Flat A');
  await expect.poll(() => matrix(page, texts.en.matrixRental)).toEqual({
    headers: monthHeaders(),
    rows: [
      line('Parking', { [-6]: '150' }, '150'),
      line('Rent', { [-11]: '2,000', [-6]: '2,000', 0: '2,500' }, '6,500'),
      line(texts.en.incomeTotal, { [-11]: '2,000', [-6]: '2,150', 0: '2,500' }, '6,650'),
      line('Electricity', { [-11]: '300', [-6]: '1,200' }, '1,500'),
      line('Water', { [-3]: '2,500' }, '2,500'),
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
  await expect.poll(() => matrix(page, texts.en.matrixRental).then((m) => m?.rows.map((r) => r[0]))).toEqual(['Rent', texts.en.incomeTotal, 'Electricity', texts.en.costsTotal, texts.en.resultRow]);
  expect(await cards(page)).toMatchObject({ [texts.en.income]: 'PLN 9,999', [texts.en.costs]: 'PLN 777', [texts.en.result]: '+PLN 9,222' });
});

test('PDET-04 own-use matrix: cost categories and the cost of living row, no income; cards with the month, the average and the value', async ({ page }) => {
  const { account, category } = await startEnglish(page);
  const renovation = await createCategory(page, 'expense', 'Renovation', 'capital');
  const home = await createProperty(page, 'Home', { role: 'own_use', currency: 'EUR' });
  await createProperty(page, 'Cottage', { role: 'own_use' });
  await saveValuation(page, home, '2024-01-01', 25_000_000);
  await record(page, 'expense', account, day(-11, 4), 'Gas', [{ amount: 20_000, category: category('Electricity'), asset: home }]);
  await record(page, 'expense', account, day(0, 4), 'Gas now', [{ amount: 25_000, category: category('Electricity'), asset: home }]);
  await record(page, 'expense', account, day(-5, 4), 'Service charge', [{ amount: 100_000, category: category('Water'), asset: home }]);
  await record(page, 'income', account, day(0, 4), 'Sublet room', [{ amount: 100_000, category: category('Other income', 'income'), asset: home }]);
  await record(page, 'expense', account, day(-2, 4), 'Roof', [{ amount: 500_000, category: renovation, asset: home }]);

  await openDetail(page, 'Home');
  await expect.poll(() => matrix(page, texts.en.matrixOwnUse)).toEqual({
    headers: monthHeaders(),
    rows: [
      line('Electricity', { [-11]: '200', 0: '250' }, '450'),
      line('Water', { [-5]: '1,000' }, '1,000'),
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
  for (const offset of [-11, -5, 0]) await record(page, 'expense', account, day(offset, 7), `Bills ${offset}`, [{ amount: 30_000, category: category('Electricity'), asset: flatA }]);
  await record(page, 'expense', account, day(-3, 7), 'Kitchen', [{ amount: 1_000_000, category: renovation, asset: flatA }]);
  await record(page, 'expense', account, day(-11, 0), 'Too early', [{ amount: 500_000, category: category('Electricity'), asset: flatA }]);
  await record(page, 'income', account, day(0, 7), 'Rent', [{ amount: 300_000, category: rent, asset: flatA }]);
  await record(page, 'expense', account, day(-1, 7), 'Fees', [{ amount: 100_000, category: category('Water'), asset: flatB }]);
  await record(page, 'expense', account, day(-6, 7), 'Heating', [{ amount: 180_000, category: category('Electricity'), asset: home }]);
  await record(page, 'expense', account, day(-2, 7), 'Electricity', [{ amount: 120_000, category: category('Electricity'), asset: home }]);
  await record(page, 'expense', account, day(-2, 7), 'Old flat bills', [{ amount: 700_000, category: category('Electricity'), asset: old }]);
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
  await saveWithProperty(page, dialog, { kind: 'Expense', amount: '120', category: 'Electricity', description: 'Water' }, 'Flat A');
  await expect.poll(() => matrix(page, texts.en.matrixRental).then((m) => rowOf(m, 'Electricity'))).toEqual(line('Electricity'
, { 0: '120' }, '120'));
  expect(await cards(page)).toMatchObject({ [texts.en.costs]: 'PLN 120', [texts.en.result]: '−PLN 120' });

  dialog = await openQuickAdd(page);
  await saveWithProperty(page, dialog, { kind: 'Income', amount: '800', category: 'Rent', description: 'Rent' }, 'Flat A');
  await expect.poll(() => cards(page).then((c) => c[texts.en.result])).toBe('+PLN 680');
  expect(rowOf(await matrix(page, texts.en.matrixRental), texts.en.resultRow)).toEqual(line(texts.en.resultRow, { 0: '+680' }, '+680'));

  dialog = await openQuickAdd(page);
  await saveWithProperty(page, dialog, { kind: 'Expense', amount: '55', category: 'Electricity', description: 'Other flat' }, 'Flat B');
  await expect.poll(() => tableRows(page, texts.en.compare).then((t) => t.rows.find((r) => r[0].startsWith('Flat B'))?.[2])).toBe('PLN 55');
  expect((await cards(page))[texts.en.costs]).toBe('PLN 120');
});
