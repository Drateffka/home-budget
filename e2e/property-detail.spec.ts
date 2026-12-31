import { test, expect } from './fixtures';
import { fillTransaction, goTo, isoDate, periodSelect, quickAdd, startWithAccount, type TransactionData } from './helpers';
import type { Locator, Page } from '@playwright/test';

type Language = 'en' | 'pl';
type Role = 'rental' | 'own_use';

const texts = {
  en: {
    nav: 'Properties',
    dashboard: 'Summary',
    settings: 'Settings',
    toggle: /^Properties/,
    back: 'Back to properties',
    notFound: 'This property does not exist.',
    moduleOff: 'The Properties module is off. Turn it on in Settings, under Modules.',
    openSettings: 'Go to Settings',
    periodPrefix: 'Period: ',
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
    monthlyAverage: 'Average',
    incomeTotal: 'Total income',
    costsTotal: 'Total costs',
    resultRow: 'Result',
    costOfLivingRow: 'Cost of living',
    matrixEmpty: 'No income or costs assigned to this property in this period.',
    capex: 'Capital outlays',
    capexEmpty: 'No capital outlays in this period.',
    capexHeaders: ['Date', 'Description', 'Amount'],
    compare: 'Cost comparison',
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
    dashboard: 'Podsumowanie',
    settings: 'Ustawienia',
    toggle: /^Nieruchomości/,
    back: 'Wróć do listy nieruchomości',
    notFound: 'Nie ma takiej nieruchomości.',
    moduleOff: 'Moduł Nieruchomości jest wyłączony. Włącz go w Ustawieniach, w sekcji Moduły.',
    openSettings: 'Przejdź do Ustawień',
    periodPrefix: 'Okres: ',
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
    monthlyAverage: 'Średnio',
    incomeTotal: 'Przychody razem',
    costsTotal: 'Koszty razem',
    resultRow: 'Wynik',
    costOfLivingRow: 'Koszt utrzymania',
    matrixEmpty: 'Brak przychodów i kosztów przypisanych do tej nieruchomości w tym okresie.',
    capex: 'Nakłady inwestycyjne',
    capexEmpty: 'Brak nakładów inwestycyjnych w tym okresie.',
    capexHeaders: ['Data', 'Opis', 'Kwota'],
    compare: 'Porównanie kosztów',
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
  return [texts[language].category, ...Array.from({ length: 12 }, (_, i) => monthLabel(end + i - 11, language)), texts[language].total, texts[language].monthlyAverage];
}

function line(name: string, values: Record<number, string>, total: string, average: string, end = 0) {
  return [name, ...Array.from({ length: 12 }, (_, i) => values[end + i - 11] ?? '–'), total, average];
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

async function listLine(page: Page, groupName: string, name: string, line: string | null = null) {
  const cells = await group(page, groupName)
    .locator('table.grid')
    .evaluate(
      (table, { name, line }) => {
        const clean = (text: string | null) => (text ?? '').replace(/\s+/g, ' ').trim();
        const rows = [...table.querySelectorAll('tbody tr')];
        const start = rows.findIndex((tr) => tr.classList.contains('property-row') && clean(tr.querySelector('a.name')?.textContent ?? null) === name);
        if (start === -1) return null;
        let target: Element | undefined = rows[start];
        if (line !== null) {
          const rest = rows.slice(start + 1);
          const end = rest.findIndex((tr) => tr.classList.contains('property-row'));
          target = (end === -1 ? rest : rest.slice(0, end)).find((tr) => clean(tr.querySelector('th')?.textContent ?? null) === line);
        }
        return target ? [...target.querySelectorAll('td.num')].map((cell) => clean(cell.textContent)) : null;
      },
      { name, line },
    );
  if (!cells) return null;
  return { months: cells.slice(0, cells.length - 3).map(parseEnglish), total: parseEnglish(cells[cells.length - 3]), outlays: cells[cells.length - 1] };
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
      line('Parking', { [-6]: '150' }, '150', '13'),
      line('Rent', { [-11]: '2,000', [-6]: '2,000', 0: '2,500' }, '6,500', '542'),
      line(texts.en.incomeTotal, { [-11]: '2,000', [-6]: '2,150', 0: '2,500' }, '6,650', '554'),
      line('Electricity', { [-11]: '300', [-6]: '1,200' }, '1,500', '125'),
      line('Water', { [-3]: '2,500' }, '2,500', '208'),
      line(texts.en.costsTotal, { [-11]: '300', [-6]: '1,200', [-3]: '2,500' }, '4,000', '333'),
      line(texts.en.resultRow, { [-11]: '+1,700', [-6]: '+950', [-3]: '−2,500', 0: '+2,500' }, '+2,650', '+221'),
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
      line('Electricity', { [-11]: '200', 0: '250' }, '450', '38'),
      line('Water', { [-5]: '1,000' }, '1,000', '83'),
      line(texts.en.costOfLivingRow, { [-11]: '200', [-5]: '1,000', 0: '250' }, '1,450', '121'),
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
  const capexToggle = page.getByRole('heading', { level: 2, name: texts.en.capex, exact: true }).getByRole('button', { name: texts.en.capex, exact: true });
  await expect(capexToggle).toHaveAttribute('aria-expanded', 'false');
  await expect(capexToggle).toHaveAccessibleDescription(/^1 outlay · PLN\s5,000$/);
  await expect(page.getByRole('table', { name: texts.en.capex, exact: true })).toHaveCount(0);
  await capexToggle.click();
  await expect(capexToggle).toHaveAttribute('aria-expanded', 'true');
  const capex = await tableRows(page, texts.en.capex);
  expect(capex.rows).toEqual([[dateText(day(-2, 4)), 'Roof Renovation', 'PLN 5,000']]);

  await page.getByRole('table', { name: texts.en.compare }).getByRole('link', { name: 'Cottage', exact: true }).click();
  await expectDetail(page, 'Cottage');
  await expect.poll(() => cards(page)).toEqual({ [texts.en.monthCost(monthLabel(0))]: 'PLN 0', [texts.en.average]: 'PLN 0', [texts.en.totalCosts]: 'PLN 0', [texts.en.value]: '–' });
  expect((await cardHints(page))[texts.en.value]).toBe('no valuation');
  await expect(page.getByText(texts.en.matrixEmpty, { exact: true })).toBeVisible();
  await expect(capexToggle).toHaveAttribute('aria-expanded', 'false');
  await expect(capexToggle).toHaveAccessibleDescription(/^0 outlays$/);
  await capexToggle.click();
  await expect(page.getByText(texts.en.capexEmpty, { exact: true })).toBeVisible();
  await page.getByRole('table', { name: texts.en.compare }).getByRole('link', { name: 'Home', exact: true }).click();
  await expectDetail(page, 'Home');
  await expect.poll(() => cards(page).then((c) => c[texts.en.totalCosts])).toBe('PLN 1,450');
});

test('PDET-11 cost comparison: active properties by 12-month operating costs, averages, links; totals equal the costs in the list month table (BBB-180)', async ({ page }) => {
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
  await expect(periodSelect(page).locator('option:checked')).toHaveText(monthLabel(0));
  for (const name of ['Flat A', 'Flat B', 'Garage']) await page.getByRole('button', { name: `Expand ${name}`, exact: true }).click();
  const expectedCosts = (step: number) => ({
    'Flat A': [0, 5, 11].includes(step) ? 300 : 0,
    'Flat B': step === 1 ? 1_000 : 0,
    Home: step === 6 ? 1_800 : step === 2 ? 1_200 : 0,
    Garage: 0,
  });
  const window = (pick: (costs: ReturnType<typeof expectedCosts>) => number) => Array.from({ length: 12 }, (_, i) => pick(expectedCosts(11 - i)));
  const shownCosts = async () => ({
    'Flat A': await listLine(page, texts.en.rental, 'Flat A', 'Costs'),
    'Flat B': await listLine(page, texts.en.rental, 'Flat B', 'Costs'),
    Home: await listLine(page, texts.en.ownUse, 'Home'),
    Garage: await listLine(page, texts.en.rental, 'Garage', 'Costs'),
  });
  await expect.poll(shownCosts).toEqual({
    'Flat A': { months: window((c) => c['Flat A']), total: 900, outlays: '' },
    'Flat B': { months: window((c) => c['Flat B']), total: 1_000, outlays: '' },
    Home: { months: window((c) => c.Home), total: 3_000, outlays: '–' },
    Garage: { months: window((c) => c.Garage), total: 0, outlays: '' },
  });
  expect(await listLine(page, texts.en.rental, 'Flat A')).toMatchObject({ outlays: '10,000' });
  expect(await listLine(page, texts.en.rental, 'Flat A', 'Outlays')).toEqual({ months: window(() => 0).map((value, i) => (i === 8 ? 10_000 : value)), total: 10_000, outlays: '' });
  await expect(page.locator('table.grid thead th[aria-current="date"]').first()).toHaveText(await page.evaluate(() => new Intl.DateTimeFormat('en-GB', { month: 'short' }).format(new Date()).replace('.', '')));

  await page.getByRole('button', { name: texts.en.prev, exact: true }).click();
  await expect(periodSelect(page).locator('option:checked')).toHaveText(monthLabel(-1));
  await expect.poll(() => listLine(page, texts.en.rental, 'Flat A', 'Costs').then((line) => line?.months)).toEqual([5_000, 300, 0, 0, 0, 0, 0, 300, 0, 0, 0, 0]);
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
, { 0: '120' }, '120', '10'));
  expect(await cards(page)).toMatchObject({ [texts.en.costs]: 'PLN 120', [texts.en.result]: '−PLN 120' });

  dialog = await openQuickAdd(page);
  await saveWithProperty(page, dialog, { kind: 'Income', amount: '800', category: 'Rent', description: 'Rent' }, 'Flat A');
  await expect.poll(() => cards(page).then((c) => c[texts.en.result])).toBe('+PLN 680');
  expect(rowOf(await matrix(page, texts.en.matrixRental), texts.en.resultRow)).toEqual(line(texts.en.resultRow, { 0: '+680' }, '+680', '+57'));

  dialog = await openQuickAdd(page);
  await saveWithProperty(page, dialog, { kind: 'Expense', amount: '55', category: 'Electricity', description: 'Other flat' }, 'Flat B');
  await expect.poll(() => tableRows(page, texts.en.compare).then((t) => t.rows.find((r) => r[0].startsWith('Flat B'))?.[2])).toBe('PLN 55');
  expect((await cards(page))[texts.en.costs]).toBe('PLN 120');
});

async function gainCards(page: Page) {
  return page
    .getByRole('region', { name: 'Value and gain', exact: true })
    .locator('.card.stat')
    .evaluateAll((cards) => cards.map((card) => [...card.children].map((child) => (child.textContent ?? '').replace(/\s+/g, ' ').trim())));
}

function chartName(text: string) {
  return new RegExp(`^${text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&').replace(/ /g, '\\s')}$`);
}

function valueChart(page: Page) {
  return page.getByRole('region', { name: 'Value', exact: true }).getByRole('img');
}

async function chartDots(page: Page) {
  return (await valueChart(page).locator('circle title').allTextContents()).map((text) => text.replace(/\s+/g, ' ').trim());
}

test('PDET-19 value and gain of a property with a purchase price, a valuation and an outlay that increases the value; the value chart; after a sale the sale price, the gain on sale and the chart ending at 0 (BBB-070)', async ({ page }) => {
  const { account } = await startEnglish(page);
  const renovation = await createCategory(page, 'expense', 'Renovation', 'capital');
  const flat = await createProperty(page, 'Flat V', { purchaseDate: '2024-03-15', purchasePrice: 40_000_000 });
  await saveValuation(page, flat, '2025-06-30', 45_000_000);
  await invoke(page, 'create_transaction', {
    input: {
      kind: 'expense',
      date: '2025-09-10',
      description: 'New windows',
      account_id: account,
      to_account_id: null,
      amount: 2_000_000,
      amount_to: null,
      lines: [{ amount: 2_000_000, category_id: renovation, asset_id: flat, increases_asset_value: true }],
    },
  });

  await openDetail(page, 'Flat V');
  const region = page.getByRole('region', { name: 'Value and gain', exact: true });
  await expect(region).toBeVisible();
  await expect.poll(() => gainCards(page)).toEqual([
    ['Value', 'PLN 470,000', 'as of 10/09/2025'],
    ['Purchase price and outlays', 'PLN 420,000', 'PLN 400,000 + outlays PLN 20,000'],
    ['Gain/loss', '+PLN 50,000', '11.9% of price and outlays'],
  ]);
  await expect(region.locator('.card.stat strong').last()).toHaveClass(/\bincome\b/);
  expect(Object.keys(await cards(page))).not.toContain(texts.en.value);
  const regionBox = (await region.boundingBox())!;
  const summaryBox = (await summary(page).boundingBox())!;
  expect(regionBox.y).toBeLessThan(summaryBox.y);

  const chart = valueChart(page);
  await expect(page.getByRole('heading', { level: 2, name: 'Value', exact: true })).toBeVisible();
  await expect(chart).toHaveAccessibleName(chartName(`Value chart from 15/03/2024 to ${dateText(today)}, latest PLN 470,000`));
  await expect.poll(() => chartDots(page)).toEqual(['15/03/2024: PLN 400,000', '30/06/2025: PLN 450,000', '10/09/2025: PLN 470,000', `${dateText(today)}: PLN 470,000`]);
  expect(await invoke(page, 'asset_value_series', { assetId: flat, today })).toEqual([
    { date: '2024-03-15', value: 40_000_000 },
    { date: '2025-06-30', value: 45_000_000 },
    { date: '2025-09-10', value: 47_000_000 },
    { date: today, value: 47_000_000 },
  ]);

  const saleDay = isoDate(new Date(now.getFullYear(), now.getMonth(), now.getDate() - 1));
  await invoke(page, 'dispose_property', { id: flat, input: { disposal: 'sold', date: saleDay, price: 50_000_000, account_id: account, note: '' }, today });
  await goTo(page, texts.en.dashboard);
  await expect(heading(page, texts.en.dashboard)).toBeVisible();
  await page.goBack();
  await expectDetail(page, 'Flat V');
  await expect.poll(() => gainCards(page)).toEqual([
    ['Sale price', 'PLN 500,000'],
    ['Purchase price and outlays', 'PLN 420,000', 'PLN 400,000 + outlays PLN 20,000'],
    ['Gain on sale', '+PLN 80,000', '19.0% of price and outlays'],
  ]);
  await expect(page.getByRole('button', { name: 'Update value', exact: true })).toBeVisible();
  await expect(chart).toHaveAccessibleName(chartName(`Value chart from 15/03/2024 to ${dateText(saleDay)}, latest PLN 0`));
  await expect.poll(() => chartDots(page)).toEqual(['15/03/2024: PLN 400,000', '30/06/2025: PLN 450,000', '10/09/2025: PLN 470,000', `${dateText(saleDay)}: PLN 0`]);
});

test('PDET-20 "Update value" on the property page opens the valuation dialog; a new valuation updates the value and the gain on the page, and focus returns to the button (BBB-175)', async ({ page }) => {
  await startEnglish(page);
  const flat = await createProperty(page, 'Flat U', { purchaseDate: '2024-03-15', purchasePrice: 40_000_000 });
  await openDetail(page, 'Flat U');
  await expect.poll(() => gainCards(page).then((cards) => cards[0]?.slice(0, 2))).toEqual(['Value', 'PLN 400,000']);

  const update = page.getByRole('button', { name: 'Update value', exact: true });
  const showTransactions = page.getByRole('link', { name: 'Show transactions', exact: true });
  await expect(update).toBeVisible();
  expect((await update.boundingBox())!.x).toBeLessThan((await showTransactions.boundingBox())!.x);
  await update.click();
  const dialog = page.getByRole('dialog', { name: 'Valuations · Flat U', exact: true });
  await expect(dialog).toBeVisible();
  const form = dialog.getByRole('form', { name: 'New valuation', exact: true });
  await expect(form.getByLabel('Valuation date', { exact: true })).toHaveValue(today);
  await form.getByLabel(/^Value \([A-Z]{3}\)$/).fill('455000');
  await expect(form.getByRole('button', { name: 'Add', exact: true })).toHaveText(/^Add\s*\(Enter\)$/);
  await form.getByRole('button', { name: 'Add', exact: true }).click();
  await expect(page.getByRole('status').filter({ hasText: 'Valuation saved.' })).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(dialog).toHaveCount(0);
  await expect(update).toBeFocused();

  await expect.poll(() => gainCards(page).then((cards) => [cards[0], cards[2]?.slice(0, 2)])).toEqual([
    ['Value', 'PLN 455,000', `as of ${dateText(today)}`],
    ['Gain/loss', '+PLN 55,000'],
  ]);
  expect(await invoke(page, 'asset_value_series', { assetId: flat, today })).toEqual(
    expect.arrayContaining([{ date: today, value: 45_500_000 }]),
  );

  await openProperties(page);
  await expect(page.getByRole('button', { name: /^(Valuations · |Add valuation)/ })).toHaveCount(0);
});
