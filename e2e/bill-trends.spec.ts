import { test, expect } from './fixtures';
import { goTo, isoDate, startApp, startWithAccount } from './helpers';
import type { Locator, Page } from '@playwright/test';

type Language = 'en' | 'pl';

const texts = {
  en: {
    settings: 'Settings',
    toggle: /^Properties/,
    navPattern: /^Bills( \(1 needs attention\)| \(\d+ need attention\))?$/,
    title: 'Bills control',
    boardEmpty: 'No expected bills yet. Add them on a property page with “Expect this bill”.',
    boardEmptyPeriod: 'No expected bills in these months.',
    prev: 'Previous month',
    next: 'Next month',
    property: 'Property',
    allProperties: 'All properties',
    archived: (name: string) => `${name} (archived)`,
    card: 'Bill trends',
    period: 'Trend period',
    periods: ['12 months', '24 months'],
    bill: 'Bill',
    hint: 'The bill\'s payments in each calendar month, in PLN, for the properties that expect it. A month without a payment has no point.',
    legend: 'Trend legend',
    chartName: (bill: string) => `${bill}: monthly amounts by property`,
    chartDesc: (from: string, to: string, names: string) => `${from} – ${to}, amounts in PLN. Properties: ${names}. The same values are in the table.`,
    show: 'Show table',
    hide: 'Hide table',
    monthColumn: 'Month',
    empty: 'No expected bills in this period.',
    noPayments: 'No payments of this bill in this period.',
    months: ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December'],
  },
  pl: {
    settings: 'Ustawienia',
    toggle: /^Nieruchomości/,
    navPattern: /^Rachunki( \(do sprawdzenia: \d+\))?$/,
    title: 'Kontrola rachunków',
    boardEmpty: 'Nie ma jeszcze oczekiwanych rachunków. Dodaj je na stronie nieruchomości przyciskiem „Oczekuj tego rachunku”.',
    boardEmptyPeriod: 'Brak oczekiwanych rachunków w tych miesiącach.',
    prev: 'Poprzedni miesiąc',
    next: 'Następny miesiąc',
    property: 'Nieruchomość',
    allProperties: 'Wszystkie nieruchomości',
    archived: (name: string) => `${name} (zarchiwizowana)`,
    card: 'Trend rachunków',
    period: 'Okres trendu',
    periods: ['12 mies.', '24 mies.'],
    bill: 'Rachunek',
    hint: 'Suma płatności rachunku w każdym miesiącu kalendarzowym, w PLN, dla nieruchomości, które go oczekują. Miesiąc bez płatności nie ma punktu.',
    legend: 'Legenda trendu',
    chartName: (bill: string) => `${bill}: kwoty miesięczne według nieruchomości`,
    chartDesc: (from: string, to: string, names: string) => `${from} – ${to}, kwoty w PLN. Nieruchomości: ${names}. Te same wartości są w tabeli.`,
    show: 'Pokaż tabelę',
    hide: 'Ukryj tabelę',
    monthColumn: 'Miesiąc',
    empty: 'Brak oczekiwanych rachunków w tym okresie.',
    noPayments: 'Brak płatności tego rachunku w tym okresie.',
    months: ['Styczeń', 'Luty', 'Marzec', 'Kwiecień', 'Maj', 'Czerwiec', 'Lipiec', 'Sierpień', 'Wrzesień', 'Październik', 'Listopad', 'Grudzień'],
  },
};

const en = texts.en;
const pl = texts.pl;
const none = '–';

type Invoke = { __TAURI_INTERNALS__: { invoke: (cmd: string, args: unknown) => Promise<unknown> } };

async function invoke<T>(page: Page, command: string, args: Record<string, unknown> = {}): Promise<T> {
  return page.evaluate(({ command, args }) => (window as unknown as Invoke).__TAURI_INTERNALS__.invoke(command, args), { command, args }) as Promise<T>;
}

async function invokeError(page: Page, command: string, args: Record<string, unknown> = {}): Promise<string> {
  return page.evaluate(async ({ command, args }) => {
    try {
      await (window as unknown as Invoke).__TAURI_INTERNALS__.invoke(command, args);
      return 'no error';
    } catch (error) {
      return String(error);
    }
  }, { command, args });
}

const now = new Date();

function day(monthOffset: number, dayOfMonth: number) {
  return isoDate(new Date(now.getFullYear(), now.getMonth() + monthOffset, dayOfMonth));
}

function lastDay(monthOffset: number) {
  return day(monthOffset + 1, 0);
}

function monthKey(offset: number) {
  return day(offset, 1).slice(0, 7);
}

function monthLabel(offset: number, language: Language = 'en') {
  const date = new Date(now.getFullYear(), now.getMonth() + offset, 1);
  return `${texts[language].months[date.getMonth()]} ${date.getFullYear()}`;
}

function money(minor: number, language: Language = 'en') {
  const [whole, cents] = (minor / 100).toFixed(2).split('.');
  if (language === 'pl') return `${whole.length > 4 ? whole.replace(/\B(?=(\d{3})+(?!\d))/g, ' ') : whole},${cents} zł`;
  return `PLN ${whole.replace(/\B(?=(\d{3})+(?!\d))/g, ',')}.${cents}`;
}

function normalise(text: string | null | undefined) {
  return (text ?? '').replace(/\s+/g, ' ').trim();
}

async function accountId(page: Page, name: string) {
  const accounts = await invoke<{ id: number; name: string }[]>(page, 'list_accounts', { month: monthKey(0) });
  return accounts.find((a) => a.name === name)!.id;
}

async function createProperty(page: Page, name: string) {
  return invoke<number>(page, 'create_asset', {
    input: { kind: 'real_estate', role: 'rental', name, purchase_date: null, purchase_price: null, currency: 'PLN', notes: '' },
  });
}

async function archive(page: Page, id: number) {
  await invoke(page, 'set_asset_archived', { id, archived: true });
}

async function createCategory(page: Page, name: string) {
  return invoke<number>(page, 'create_category', { kind: 'expense', name, expenseClass: 'operating' });
}

async function createAccount(page: Page, name: string, currency = 'PLN') {
  return invoke<number>(page, 'create_account', {
    input: { name, type: 'current', loan_direction: null, counterparty: null, due_date: null, currency, opening_balance: 0, opening_date: day(-30, 1), notes: '' },
  });
}

type Line = [amount: number, category: number, asset: number | null];

async function spend(page: Page, account: number, date: string, description: string, lines: Line[]) {
  return invoke<number>(page, 'create_transaction', {
    input: {
      kind: 'expense',
      date,
      description,
      account_id: account,
      to_account_id: null,
      amount: lines.reduce((sum, [amount]) => sum + amount, 0),
      amount_to: null,
      lines: lines.map(([amount, category, asset]) => ({ amount, category_id: category, asset_id: asset })),
    },
  });
}

interface ScheduleInput {
  asset_id: number;
  category_id: number;
  frequency: 'monthly' | 'bimonthly' | 'quarterly' | 'yearly';
  due_day: number;
  expected_amount: number | null;
  grace_days: number;
  active_from: string;
}

async function schedule(page: Page, asset: number, category: number, options: Partial<ScheduleInput> = {}) {
  const input: ScheduleInput = { asset_id: asset, category_id: category, frequency: 'monthly', due_day: 31, expected_amount: null, grace_days: 0, active_from: monthKey(0), ...options };
  return invoke<number>(page, 'create_bill_schedule', { input });
}

interface Trend {
  months: string[];
  categories: { category_id: number; category_name: string }[];
  series: { category_id: number; asset_id: number; asset_name: string; values: (number | null)[] }[];
}

async function trend(page: Page, month = monthKey(0), months = 12) {
  return invoke<Trend>(page, 'bill_trend', { month, months });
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
  return accountId(page, 'PKO');
}

async function startPolish(page: Page) {
  await startApp(page, 'Polski');
  await page.getByRole('form', { name: 'Nowe konto' }).getByRole('button', { name: 'Anuluj' }).click();
  await expect(page.getByRole('form', { name: 'Nowe konto' })).toBeHidden();
  const account = await createAccount(page, 'Konto');
  await setModule(page, true, 'pl');
  return account;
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

function monthHeader(page: Page) {
  return page.locator('header .month .label');
}

async function previousMonth(page: Page, expected: number, language: Language = 'en') {
  await page.getByRole('button', { name: texts[language].prev, exact: true }).click();
  await expect(monthHeader(page)).toHaveText(monthLabel(expected, language));
}

async function nextMonth(page: Page, expected: number, language: Language = 'en') {
  await page.getByRole('button', { name: texts[language].next, exact: true }).click();
  await expect(monthHeader(page)).toHaveText(monthLabel(expected, language));
}

async function refreshKpi(page: Page, language: Language = 'en') {
  await previousMonth(page, -1, language);
  await nextMonth(page, 0, language);
}

async function openBoard(page: Page, language: Language = 'en') {
  await page.getByRole('navigation').getByRole('link', { name: texts[language].navPattern }).click();
  await expect(page.getByRole('heading', { level: 1, name: texts[language].title, exact: true })).toBeVisible();
}

function propertySelect(page: Page, language: Language = 'en') {
  return page.getByRole('combobox', { name: texts[language].property, exact: true });
}

async function chooseProperty(page: Page, label: string, language: Language = 'en') {
  const select = propertySelect(page, language);
  await select.selectOption({ label });
  await expect.poll(() => selectedText(select)).toBe(label);
}

function selectedText(select: Locator) {
  return select.evaluate((element) => ((element as HTMLSelectElement).selectedOptions[0]?.textContent ?? '').trim());
}

function optionTexts(select: Locator) {
  return select.locator('option').evaluateAll((options) => options.map((o) => (o.textContent ?? '').trim()));
}

function card(page: Page, language: Language = 'en') {
  return page.getByRole('region', { name: texts[language].card, exact: true });
}

function periodButton(page: Page, months: 12 | 24, language: Language = 'en') {
  return card(page, language)
    .getByRole('group', { name: texts[language].period, exact: true })
    .getByRole('button', { name: texts[language].periods[months === 12 ? 0 : 1], exact: true });
}

async function expectPeriod(page: Page, months: 12 | 24, language: Language = 'en') {
  await expect(periodButton(page, 12, language)).toHaveAttribute('aria-pressed', String(months === 12));
  await expect(periodButton(page, 24, language)).toHaveAttribute('aria-pressed', String(months === 24));
}

function billSelect(page: Page, language: Language = 'en') {
  return card(page, language).getByRole('combobox', { name: new RegExp(`^${texts[language].bill}\\b`) });
}

async function chooseBill(page: Page, label: string, language: Language = 'en') {
  await billSelect(page, language).selectOption({ label });
  await expect.poll(() => selectedText(billSelect(page, language))).toBe(label);
}

function legend(page: Page, language: Language = 'en') {
  return card(page, language).getByRole('list', { name: texts[language].legend, exact: true });
}

function legendNames(page: Page, language: Language = 'en') {
  return legend(page, language)
    .getByRole('listitem')
    .evaluateAll((items) => items.map((item) => (item.textContent ?? '').replace(/\s+/g, ' ').trim()));
}

async function legendStyles(page: Page, language: Language = 'en') {
  return legend(page, language)
    .getByRole('listitem')
    .evaluateAll((items) =>
      items.map((item) => {
        const line = item.querySelector('line');
        const marker = item.querySelector('path');
        return {
          name: (item.textContent ?? '').replace(/\s+/g, ' ').trim(),
          colour: line?.getAttribute('stroke') ?? '',
          dash: line?.getAttribute('stroke-dasharray') ?? '',
          marker: `${marker?.getAttribute('d') ?? ''}|${marker?.getAttribute('fill') ?? ''}`,
        };
      }),
    );
}

function chart(page: Page, bill: string, language: Language = 'en') {
  return card(page, language).getByRole('img', { name: new RegExp(`^${escapeRegExp(texts[language].chartName(bill))}`) });
}

function chartDescription(page: Page, language: Language = 'en') {
  return card(page, language).locator('#bills-trend-chart-desc');
}

async function expectChartAccessibility(page: Page, bill: string, description: string, language: Language = 'en') {
  await expect.soft(chart(page, bill, language)).toHaveAccessibleName(texts[language].chartName(bill));
  await expect.soft(chart(page, bill, language)).toHaveAccessibleDescription(description);
}

function escapeRegExp(text: string) {
  return text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
}

function anyChart(page: Page, language: Language = 'en') {
  return card(page, language).getByRole('img');
}

function tableToggle(page: Page, language: Language = 'en') {
  return card(page, language).getByRole('button', { name: new RegExp(`^(${texts[language].show}|${texts[language].hide})$`) });
}

async function openTable(page: Page, language: Language = 'en') {
  const toggle = tableToggle(page, language);
  if ((await toggle.getAttribute('aria-expanded')) !== 'true') await toggle.click();
  await expect(toggle).toHaveAccessibleName(texts[language].hide);
  await expect(toggle).toHaveAttribute('aria-expanded', 'true');
}

function trendTable(page: Page, bill: string, language: Language = 'en') {
  return card(page, language).getByRole('table', { name: texts[language].chartName(bill), exact: true });
}

async function tableHeader(page: Page, bill: string, language: Language = 'en') {
  return trendTable(page, bill, language)
    .locator('thead th[scope="col"]')
    .evaluateAll((cells) => cells.map((cell) => (cell.textContent ?? '').replace(/\s+/g, ' ').trim()));
}

async function tableRows(page: Page, bill: string, language: Language = 'en') {
  return trendTable(page, bill, language)
    .locator('tbody tr')
    .evaluateAll((rows) =>
      rows.map((row) => {
        const head = row.querySelector('th[scope="row"]');
        const cells = [...row.querySelectorAll('td')].map((cell) => (cell.textContent ?? '').replace(/\s+/g, ' ').trim());
        return [(head?.textContent ?? '').replace(/\s+/g, ' ').trim(), ...cells];
      }),
    );
}

function expectedRows(from: number, to: number, columns: Record<number, string>[], language: Language = 'en') {
  const rows: string[][] = [];
  for (let offset = from; offset <= to; offset++) rows.push([monthLabel(offset, language), ...columns.map((values) => values[offset] ?? none)]);
  return rows;
}

async function expectNoPageOverflow(page: Page) {
  expect(await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth)).toBeLessThanOrEqual(0);
}

async function expectInsideWidth(page: Page, locator: Locator) {
  const width = await page.evaluate(() => window.innerWidth);
  const box = await locator.boundingBox();
  expect(box, 'element is rendered').not.toBeNull();
  expect(box!.x).toBeGreaterThanOrEqual(0);
  expect(box!.x + box!.width).toBeLessThanOrEqual(width + 1);
}

interface Seeded {
  account: number;
  flat2: number;
  flat3: number;
  flat4: number;
  flat5: number;
  oldFlat: number;
  gas: number;
  water: number;
  heating: number;
}

const flat2Gas: Record<number, string> = { [-11]: money(12_000), [-4]: money(6_000), [-3]: money(8_600), [-2]: money(15_050), [-1]: money(15_000), [0]: money(17_000) };
const flat3Gas: Record<number, string> = { [-10]: money(20_000), [-8]: money(21_000), [-4]: money(4_000), [-2]: money(23_000) };
const flat5Gas: Record<number, string> = { [-9]: money(9_000) };

async function seedGas(page: Page): Promise<Seeded> {
  const account = await startEnglish(page);
  const flat2 = await createProperty(page, 'Flat 2');
  const flat3 = await createProperty(page, 'Flat 3');
  const flat4 = await createProperty(page, 'Flat 4');
  const flat5 = await createProperty(page, 'Flat 5');
  const oldFlat = await createProperty(page, 'Old flat');
  const gas = await createCategory(page, 'Gas');
  const water = await createCategory(page, 'Water');
  const heating = await createCategory(page, 'Heating');
  const groceries = await createCategory(page, 'Groceries');
  const savings = await createAccount(page, 'Savings');
  await invoke(page, 'set_rate', { currency: 'EUR', date: day(-30, 1), rate: 4.3 });
  const euro = await createAccount(page, 'Euro account', 'EUR');

  await schedule(page, flat2, gas, { due_day: 10, grace_days: 7, active_from: monthKey(-11) });
  await schedule(page, flat3, gas, { frequency: 'bimonthly', active_from: monthKey(-10) });
  const ended = await schedule(page, flat5, gas, { active_from: monthKey(-14) });
  await schedule(page, oldFlat, gas, { active_from: monthKey(-11) });
  await schedule(page, oldFlat, heating, { active_from: monthKey(-11) });
  await schedule(page, flat2, water, { active_from: monthKey(-6) });

  await spend(page, account, day(-11, 15), 'Gas Flat 2 M-11', [[12_000, gas, flat2]]);
  await spend(page, account, day(-4, 12), 'Split gas', [[6_000, gas, flat2], [4_000, gas, flat3], [2_500, groceries, null]]);
  await spend(page, euro, day(-3, 10), 'Gas Flat 2 in EUR', [[2_000, gas, flat2]]);
  await spend(page, account, day(-2, 1), 'Gas Flat 2 part 1', [[10_000, gas, flat2]]);
  await spend(page, account, day(-2, 15), 'Gas Flat 2 part 2', [[5_050, gas, flat2]]);
  await spend(page, account, day(-1, 3), 'Gas Flat 2 within grace', [[15_000, gas, flat2]]);
  await spend(page, account, day(0, 1), 'Gas Flat 2 M first', [[10_000, gas, flat2]]);
  await spend(page, account, lastDay(0), 'Gas Flat 2 M last', [[7_000, gas, flat2]]);
  await spend(page, account, day(-10, 20), 'Gas Flat 3 M-10', [[20_000, gas, flat3]]);
  await spend(page, account, day(-8, 20), 'Gas Flat 3 M-8', [[21_000, gas, flat3]]);
  await spend(page, account, day(-2, 20), 'Gas Flat 3 M-2', [[23_000, gas, flat3]]);
  await spend(page, account, day(-9, 5), 'Gas Flat 5 M-9', [[9_000, gas, flat5]]);
  await spend(page, account, day(-6, 8), 'Water Flat 2', [[7_700, water, flat2]]);

  await spend(page, account, lastDay(-12), 'Gas Flat 2 M-12', [[99_900, gas, flat2]]);
  await spend(page, account, day(1, 1), 'Gas Flat 2 M+1', [[88_800, gas, flat2]]);
  await spend(page, account, day(0, 2), 'Gas without a property', [[30_000, gas, null]]);
  await spend(page, account, day(0, 2), 'Gas Flat 4 without a bill', [[50_000, gas, flat4]]);
  await spend(page, account, day(-3, 2), 'Gas Old flat', [[40_000, gas, oldFlat]]);
  await spend(page, account, day(-3, 2), 'Heating Old flat', [[30_000, heating, oldFlat]]);
  await invoke(page, 'create_transaction', {
    input: { kind: 'transfer', date: day(-5, 5), description: 'Transfer with a gas line', account_id: account, to_account_id: savings, amount: 50_000, amount_to: null, lines: [{ amount: 50_000, category_id: gas, asset_id: flat2 }] },
  });

  const removed = await invoke<{ ended: string | null }>(page, 'remove_bill_schedule', { id: ended, today: day(-7, 15) });
  expect(removed.ended).toBe(day(-7, 15));
  await archive(page, oldFlat);
  await refreshKpi(page);
  await openBoard(page);
  await expect(card(page)).toBeVisible();
  return { account, flat2, flat3, flat4, flat5, oldFlat, gas, water, heating };
}

test('TREND-01 bill trend card: per calendar month base-currency sums per property in the table, gaps as "–", other lines left out, bill select switches the series', async ({ page }) => {
  const seeded = await seedGas(page);

  await expect(card(page).getByRole('heading', { level: 2, name: en.card, exact: true })).toBeVisible();
  await expectPeriod(page, 12);
  await expect.poll(() => optionTexts(billSelect(page))).toEqual(['Gas', 'Water']);
  expect(await selectedText(billSelect(page))).toBe('Gas');
  await expect(card(page).getByText(en.hint, { exact: true })).toBeVisible();
  await expect.poll(() => legendNames(page)).toEqual(['Flat 2', 'Flat 3', 'Flat 5']);
  await expect(chart(page, 'Gas')).toBeVisible();
  await expect(chartDescription(page)).toHaveText(en.chartDesc(monthLabel(-11), monthLabel(0), 'Flat 2, Flat 3, Flat 5'));
  await expectChartAccessibility(page, 'Gas', en.chartDesc(monthLabel(-11), monthLabel(0), 'Flat 2, Flat 3, Flat 5'));

  const toggle = tableToggle(page);
  await expect(toggle).toHaveAccessibleName(en.show);
  await expect(toggle).toHaveAttribute('aria-expanded', 'false');
  await expect(toggle).toHaveAttribute('aria-controls', 'bills-trend-table');
  await expect(card(page).getByRole('table')).toHaveCount(0);
  await openTable(page);
  await expect(trendTable(page, 'Gas')).toBeVisible();
  expect(await tableHeader(page, 'Gas')).toEqual([en.monthColumn, 'Flat 2', 'Flat 3', 'Flat 5']);
  expect(await tableRows(page, 'Gas')).toEqual(expectedRows(-11, 0, [flat2Gas, flat3Gas, flat5Gas]));

  const result = await trend(page);
  expect(result.months).toEqual(Array.from({ length: 12 }, (_, i) => monthKey(i - 11)));
  expect(result.categories.map((c) => c.category_name)).toEqual(['Gas', 'Water']);
  expect(result.series.map((s) => [s.category_id, s.asset_name])).toEqual([
    [seeded.gas, 'Flat 2'],
    [seeded.gas, 'Flat 3'],
    [seeded.gas, 'Flat 5'],
    [seeded.water, 'Flat 2'],
  ]);
  expect(result.series[0].values).toEqual([12_000, null, null, null, null, null, null, 6_000, 8_600, 15_050, 15_000, 17_000]);
  expect(result.series[1].values).toEqual([null, 20_000, null, 21_000, null, null, null, 4_000, null, 23_000, null, null]);
  expect(result.series[2].values).toEqual([null, null, 9_000, null, null, null, null, null, null, null, null, null]);
  expect(result.series[3].values).toEqual([null, null, null, null, null, 7_700, null, null, null, null, null, null]);

  await chooseBill(page, 'Water');
  await expect.poll(() => legendNames(page)).toEqual(['Flat 2']);
  await expect(chart(page, 'Water')).toBeVisible();
  await expect(chartDescription(page)).toHaveText(en.chartDesc(monthLabel(-11), monthLabel(0), 'Flat 2'));
  await openTable(page);
  expect(await tableHeader(page, 'Water')).toEqual([en.monthColumn, 'Flat 2']);
  expect(await tableRows(page, 'Water')).toEqual(expectedRows(-11, 0, [{ [-6]: money(7_700) }]));

  await chooseBill(page, 'Gas');
  await expect.poll(() => legendNames(page)).toEqual(['Flat 2', 'Flat 3', 'Flat 5']);
  await openTable(page);
  await tableToggle(page).click();
  await expect(tableToggle(page)).toHaveAccessibleName(en.show);
  await expect(tableToggle(page)).toHaveAttribute('aria-expanded', 'false');
  await expect(card(page).getByRole('table')).toHaveCount(0);
});

test('TREND-02 period 12 or 24 months ends with the month selected at the top; the KPI arrows move it and the choice is kept', async ({ page }) => {
  await seedGas(page);

  await openTable(page);
  await expect.poll(() => tableRows(page, 'Gas').then((rows) => rows.length)).toBe(12);

  await previousMonth(page, -1);
  await expect(chartDescription(page)).toHaveText(en.chartDesc(monthLabel(-12), monthLabel(-1), 'Flat 2, Flat 3, Flat 5'));
  await openTable(page);
  await expect.poll(() => tableRows(page, 'Gas')).toEqual(expectedRows(-12, -1, [{ ...flat2Gas, [-12]: money(99_900) }, flat3Gas, flat5Gas]));
  await expectPeriod(page, 12);

  await periodButton(page, 24).click();
  await expectPeriod(page, 24);
  await expect(chartDescription(page)).toHaveText(en.chartDesc(monthLabel(-24), monthLabel(-1), 'Flat 2, Flat 3, Flat 5'));
  await openTable(page);
  await expect.poll(() => tableRows(page, 'Gas')).toEqual(expectedRows(-24, -1, [{ ...flat2Gas, [-12]: money(99_900) }, flat3Gas, flat5Gas]));

  await nextMonth(page, 0);
  await nextMonth(page, 1);
  await expectPeriod(page, 24);
  await expect(chartDescription(page)).toHaveText(en.chartDesc(monthLabel(-22), monthLabel(1), 'Flat 2, Flat 3, Flat 5'));
  await openTable(page);
  await expect.poll(() => tableRows(page, 'Gas')).toEqual(
    expectedRows(-22, 1, [{ ...flat2Gas, [-12]: money(99_900), [1]: money(88_800) }, flat3Gas, flat5Gas]),
  );

  await periodButton(page, 12).click();
  await expectPeriod(page, 12);
  await expect(chartDescription(page)).toHaveText(en.chartDesc(monthLabel(-10), monthLabel(1), 'Flat 2, Flat 3, Flat 5'));
  await openTable(page);
  await expect.poll(() => tableRows(page, 'Gas')).toEqual(expectedRows(-10, 1, [{ ...flat2Gas, [1]: money(88_800) }, flat3Gas, flat5Gas]));
});

test('TREND-03 series: only non-archived properties with a schedule of the bill overlapping the period, ended schedules included; backend months clamp and bad month', async ({ page }) => {
  const seeded = await seedGas(page);

  await expect.poll(() => optionTexts(billSelect(page))).toEqual(['Gas', 'Water']);
  await expect.poll(() => legendNames(page)).toEqual(['Flat 2', 'Flat 3', 'Flat 5']);
  await openTable(page);
  expect(await tableHeader(page, 'Gas')).toEqual([en.monthColumn, 'Flat 2', 'Flat 3', 'Flat 5']);

  const later = await trend(page, monthKey(6), 12);
  expect(later.series.filter((s) => s.category_id === seeded.gas).map((s) => s.asset_name)).toEqual(['Flat 2', 'Flat 3']);
  const reaching = await trend(page, monthKey(18), 24);
  expect(reaching.series.filter((s) => s.category_id === seeded.gas).map((s) => s.asset_name)).toEqual(['Flat 2', 'Flat 3']);
  const touching = await trend(page, monthKey(4), 12);
  expect(touching.series.filter((s) => s.category_id === seeded.gas).map((s) => s.asset_name)).toEqual(['Flat 2', 'Flat 3', 'Flat 5']);
  expect(touching.months[0]).toBe(monthKey(-7));

  expect((await trend(page, monthKey(0), 0)).months).toEqual([monthKey(0)]);
  expect((await trend(page, monthKey(0), 30)).months).toHaveLength(24);
  expect(await invokeError(page, 'bill_trend', { month: '2026-13', months: 12 })).toContain('invalid_date');
});

test('TREND-04 the property filter narrows the series and the bill list and keeps the colours; a property without a bill and an archived one have no trend; series differ by colour, dash and marker', async ({ page }) => {
  await seedGas(page);

  const unfiltered = await legendStyles(page);
  expect(unfiltered.map((s) => s.name)).toEqual(['Flat 2', 'Flat 3', 'Flat 5']);
  expect(new Set(unfiltered.map((s) => s.colour)).size).toBe(3);
  expect(new Set(unfiltered.map((s) => s.dash)).size).toBe(3);
  expect(new Set(unfiltered.map((s) => s.marker)).size).toBe(3);
  for (const style of unfiltered) expect(style.colour).not.toBe('');

  await chooseProperty(page, 'Flat 3');
  await expect.poll(() => optionTexts(billSelect(page))).toEqual(['Gas']);
  await expect.poll(() => legendNames(page)).toEqual(['Flat 3']);
  expect((await legendStyles(page))[0]).toEqual(unfiltered[1]);
  await expect(chartDescription(page)).toHaveText(en.chartDesc(monthLabel(-11), monthLabel(0), 'Flat 3'));
  await openTable(page);
  expect(await tableHeader(page, 'Gas')).toEqual([en.monthColumn, 'Flat 3']);
  expect(await tableRows(page, 'Gas')).toEqual(expectedRows(-11, 0, [flat3Gas]));

  await chooseProperty(page, 'Flat 5');
  await expect.poll(() => legendNames(page)).toEqual(['Flat 5']);
  expect((await legendStyles(page))[0]).toEqual(unfiltered[2]);

  await chooseProperty(page, 'Flat 2');
  await expect.poll(() => optionTexts(billSelect(page))).toEqual(['Gas', 'Water']);
  await expect.poll(() => legendNames(page)).toEqual(['Flat 2']);
  expect((await legendStyles(page))[0]).toEqual(unfiltered[0]);

  for (const label of ['Flat 4', en.archived('Old flat')]) {
    await chooseProperty(page, label);
    await expect(card(page).getByText(en.empty, { exact: true })).toBeVisible();
    await expect(billSelect(page)).toHaveCount(0);
    await expect(legend(page)).toHaveCount(0);
    await expect(anyChart(page)).toHaveCount(0);
    await expect(tableToggle(page)).toHaveCount(0);
  }

  await chooseProperty(page, en.allProperties);
  await expect.poll(() => legendNames(page)).toEqual(['Flat 2', 'Flat 3', 'Flat 5']);
  expect(await legendStyles(page)).toEqual(unfiltered);
});

test('TREND-05 empty states: no card without schedules, "No expected bills in this period." before the first one, "No payments of this bill in this period." with the legend and the table', async ({ page }) => {
  await startEnglish(page);
  await navigate(page, '/bills');
  await expect(page.getByRole('heading', { level: 1, name: en.title, exact: true })).toBeVisible();
  await expect(page.getByText(en.boardEmpty, { exact: true })).toBeVisible();
  await expect(card(page)).toHaveCount(0);

  const flat3 = await createProperty(page, 'Flat 3');
  const internet = await createCategory(page, 'Internet');
  await schedule(page, flat3, internet, { active_from: monthKey(1) });
  await refreshKpi(page);
  await openBoard(page);
  await expect(page.getByText(en.boardEmptyPeriod, { exact: true })).toBeVisible();
  await expect(card(page)).toBeVisible();
  await expect(card(page).getByText(en.empty, { exact: true })).toBeVisible();
  await expectPeriod(page, 12);
  await expect(billSelect(page)).toHaveCount(0);
  await expect(tableToggle(page)).toHaveCount(0);

  await nextMonth(page, 1);
  await expect(card(page).getByText(en.noPayments, { exact: true })).toBeVisible();
  await expect.poll(() => optionTexts(billSelect(page))).toEqual(['Internet']);
  await expect.poll(() => legendNames(page)).toEqual(['Flat 3']);
  await expect(anyChart(page)).toHaveCount(0);
  await expect(card(page).getByText(en.empty, { exact: true })).toHaveCount(0);
  await openTable(page);
  expect(await tableHeader(page, 'Internet')).toEqual([en.monthColumn, 'Flat 3']);
  expect(await tableRows(page, 'Internet')).toEqual(expectedRows(-10, 1, [{}]));
});

test('TREND-06 bill trends in Polish: card, period, select, hint, legend, chart name and description, table, amounts and empty states', async ({ page }) => {
  const account = await startPolish(page);
  const flat2 = await createProperty(page, 'Mieszkanie 2');
  const flat3 = await createProperty(page, 'Mieszkanie 3');
  await createProperty(page, 'Mieszkanie 4');
  const gas = await createCategory(page, 'Gaz');
  const water = await createCategory(page, 'Woda');
  await schedule(page, flat2, gas, { active_from: monthKey(-11) });
  await schedule(page, flat3, gas, { active_from: monthKey(-11) });
  await schedule(page, flat3, water, { active_from: monthKey(-1) });
  await spend(page, account, day(0, 1), 'Gaz M2', [[17_000, gas, flat2]]);
  await spend(page, account, day(-1, 1), 'Gaz M3', [[8_550, gas, flat3]]);
  await spend(page, account, day(-5, 1), 'Gaz M2 drogi', [[123_456, gas, flat2]]);
  await refreshKpi(page, 'pl');
  await openBoard(page, 'pl');

  await expect(card(page, 'pl').getByRole('heading', { level: 2, name: pl.card, exact: true })).toBeVisible();
  await expectPeriod(page, 12, 'pl');
  await expect.poll(() => optionTexts(billSelect(page, 'pl'))).toEqual(['Gaz', 'Woda']);
  await expect(card(page, 'pl').getByText(pl.hint, { exact: true })).toBeVisible();
  await expect.poll(() => legendNames(page, 'pl')).toEqual(['Mieszkanie 2', 'Mieszkanie 3']);
  await expect(chart(page, 'Gaz', 'pl')).toBeVisible();
  await expect(chartDescription(page, 'pl')).toHaveText(pl.chartDesc(monthLabel(-11, 'pl'), monthLabel(0, 'pl'), 'Mieszkanie 2, Mieszkanie 3'));
  await expectChartAccessibility(page, 'Gaz', pl.chartDesc(monthLabel(-11, 'pl'), monthLabel(0, 'pl'), 'Mieszkanie 2, Mieszkanie 3'), 'pl');
  await expect(tableToggle(page, 'pl')).toHaveAccessibleName(pl.show);
  await openTable(page, 'pl');
  expect(await tableHeader(page, 'Gaz', 'pl')).toEqual([pl.monthColumn, 'Mieszkanie 2', 'Mieszkanie 3']);
  expect(await tableRows(page, 'Gaz', 'pl')).toEqual(
    expectedRows(-11, 0, [{ [0]: money(17_000, 'pl'), [-5]: money(123_456, 'pl') }, { [-1]: money(8_550, 'pl') }], 'pl'),
  );

  await chooseBill(page, 'Woda', 'pl');
  await expect(card(page, 'pl').getByText(pl.noPayments, { exact: true })).toBeVisible();
  await expect.poll(() => legendNames(page, 'pl')).toEqual(['Mieszkanie 3']);

  await periodButton(page, 24, 'pl').click();
  await expectPeriod(page, 24, 'pl');
  await chooseProperty(page, 'Mieszkanie 4', 'pl');
  await expect(card(page, 'pl').getByText(pl.empty, { exact: true })).toBeVisible();
});

test('TREND-07 at 960x640 the trend card with 24 months, six long property names and large amounts fits without horizontal page scroll', async ({ page }) => {
  const account = await startEnglish(page);
  const gas = await createCategory(page, 'Gas for heating and hot water in the whole building');
  const names: string[] = [];
  for (let i = 1; i <= 6; i++) {
    const name = `Apartment ${i} in the building on the long riverside avenue twelve`;
    names.push(name);
    const flat = await createProperty(page, name);
    await schedule(page, flat, gas, { active_from: monthKey(-23) });
    for (const offset of [-23, -12, -6, 0]) await spend(page, account, day(offset, 5), `Gas ${i}`, [[999_999_999 - i, gas, flat]]);
  }
  await page.setViewportSize({ width: 960, height: 640 });
  await refreshKpi(page);
  await openBoard(page);
  await periodButton(page, 24).click();
  await expectPeriod(page, 24);
  await expect.poll(() => legendNames(page)).toEqual(names);
  await expect(chart(page, 'Gas for heating and hot water in the whole building')).toBeVisible();
  await openTable(page);
  await expect.poll(() => tableRows(page, 'Gas for heating and hot water in the whole building').then((rows) => rows.length)).toBe(24);

  await expectNoPageOverflow(page);
  expect(await card(page).evaluate((element) => element.scrollWidth - element.clientWidth)).toBeLessThanOrEqual(0);
  for (const locator of [
    card(page).getByRole('heading', { level: 2 }),
    periodButton(page, 12),
    periodButton(page, 24),
    billSelect(page),
    legend(page),
    chart(page, 'Gas for heating and hot water in the whole building'),
    tableToggle(page),
  ]) {
    await locator.scrollIntoViewIfNeeded();
    await expectInsideWidth(page, locator);
  }
  await expectNoPageOverflow(page);
});
