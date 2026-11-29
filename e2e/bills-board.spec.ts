import { test, expect } from './fixtures';
import { goTo, isoDate, quickAdd, fillTransaction, startWithAccount } from './helpers';
import type { Locator, Page } from '@playwright/test';

type Language = 'en' | 'pl';
type Status = 'paid' | 'late' | 'missing' | 'unusual' | 'pending' | 'skipped' | 'none';
type Frequency = 'monthly' | 'bimonthly' | 'quarterly' | 'yearly';

const texts = {
  en: {
    settings: 'Settings',
    dashboard: 'Dashboard',
    properties: 'Properties',
    toggle: /^Properties/,
    nav: 'Bills',
    navName: (count: number) => (count === 0 ? 'Bills' : count === 1 ? 'Bills (1 needs attention)' : `Bills (${count} need attention)`),
    navPattern: /^Bills( \(1 needs attention\)| \(\d+ need attention\))?$/,
    title: 'Bills control',
    summary: (month: string, paid: number, missing: number, unusual: number, pending: number) =>
      `${month} – paid: ${paid}, missing: ${missing}, unusual amount: ${unusual}, not yet due: ${pending}`,
    filterGroup: 'Bill filter',
    filters: (all: number, missing: number, unusual: number) => [`All (${all})`, `Missing only (${missing})`, `Unusual only (${unusual})`],
    table: 'Bills over the last 6 months',
    hint: 'The last 6 months up to the month selected at the top, amounts in PLN. Point at a cell to see what its status means; choose it to see the details or to mark the period as not applicable.',
    columns: ['Property · bill', 'Expected'],
    status: { paid: 'Paid', late: 'Paid late', missing: 'Missing', unusual: 'Unusual amount', pending: 'Not yet due', skipped: 'Not applicable', none: 'Not due this month' } as Record<Status, string>,
    frequencies: { monthly: 'monthly', bimonthly: 'every 2 months', quarterly: 'quarterly', yearly: 'yearly' } as Record<Frequency, string>,
    rule: (frequency: Frequency, dueDay: number) => `${texts.en.frequencies[frequency]}, due day ${dueDay}`,
    shortLate: 'late',
    details: 'Details',
    detailsTitle: (bill: string, property: string, month: string) => `${bill} · ${property}, ${month}`,
    close: 'Close details',
    fields: { status: 'Status', due: 'Due date', deadline: 'Missing after', paid: 'Paid', expected: 'Expected' },
    averageNote: '12-month average before the period',
    averageNone: 'no average yet',
    skip: 'Not applicable this period',
    unskip: 'Count this period again',
    skipped: (bill: string, property: string, month: string) => `Marked not applicable: ${bill} · ${property}, ${month}.`,
    unskipped: (bill: string, property: string, month: string) => `Counted again: ${bill} · ${property}, ${month}.`,
    empty: 'No expected bills yet. Add them on a property page with “Expect this bill”.',
    goProperties: 'Go to properties',
    emptyPeriod: 'No expected bills in these months.',
    emptyFilter: 'No bill matches the filter.',
    moduleOff: 'The Properties module is off. Turn it on in Settings, under Modules.',
    filterNote: (name: string) => `Only ${name}. The badge in the sidebar counts all properties.`,
    property: 'Property',
    allProperties: 'All properties',
    widget: 'Missing bills this month',
    widgetHint: (month: string) => `${month}: missing and with an unusual amount`,
    widgetAll: 'All bills',
    due: (date: string) => `due ${date}`,
    pageColumns: (month: string) => ['Bill', 'Expected amount', `Status, ${month}`, 'Actions'],
    pageCard: 'Bills',
    periodPrefix: 'Period: ',
    add: 'Expect this bill',
    dueDay: 'Due day (day of month)',
    save: 'Save',
    saved: 'Bill saved.',
    removeBill: (name: string) => `Remove bill: ${name}`,
    removed: (name: string) => `Bill removed: ${name}.`,
    prev: 'Previous month',
    next: 'Next month',
    months: ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December'],
  },
  pl: {
    settings: 'Ustawienia',
    dashboard: 'Panel',
    properties: 'Nieruchomości',
    toggle: /^Nieruchomości/,
    nav: 'Rachunki',
    navName: (count: number) => (count === 0 ? 'Rachunki' : `Rachunki (do sprawdzenia: ${count})`),
    navPattern: /^Rachunki( \(do sprawdzenia: \d+\))?$/,
    title: 'Kontrola rachunków',
    summary: (month: string, paid: number, missing: number, unusual: number, pending: number) =>
      `${month} – zapłacone: ${paid}, brakujące: ${missing}, z nietypową kwotą: ${unusual}, przed terminem: ${pending}`,
    filterGroup: 'Filtr rachunków',
    filters: (all: number, missing: number, unusual: number) => [`Wszystkie (${all})`, `Tylko brakujące (${missing})`, `Tylko nietypowe (${unusual})`],
    table: 'Rachunki z ostatnich 6 miesięcy',
    hint: 'Ostatnie 6 miesięcy do miesiąca wybranego na górze, kwoty w PLN. Najedź na komórkę, aby zobaczyć opis stanu; wybierz ją, aby zobaczyć szczegóły albo oznaczyć okres jako „nie dotyczy”.',
    columns: ['Nieruchomość · rachunek', 'Oczekiwana'],
    status: { paid: 'Zapłacone', late: 'Zapłacone po terminie', missing: 'Brakuje', unusual: 'Nietypowa kwota', pending: 'Przed terminem', skipped: 'Nie dotyczy', none: 'Brak terminu w tym miesiącu' } as Record<Status, string>,
    frequencies: { monthly: 'co miesiąc', bimonthly: 'co 2 miesiące', quarterly: 'co kwartał', yearly: 'co rok' } as Record<Frequency, string>,
    rule: (frequency: Frequency, dueDay: number) => `${texts.pl.frequencies[frequency]}, do ${dueDay}.`,
    shortLate: 'późno',
    details: 'Szczegóły',
    detailsTitle: (bill: string, property: string, month: string) => `${bill} · ${property}, ${month}`,
    close: 'Zamknij szczegóły',
    fields: { status: 'Stan', due: 'Termin', deadline: 'Brakujący po', paid: 'Zapłacono', expected: 'Oczekiwano' },
    averageNote: 'średnia z 12 mies. przed okresem',
    averageNone: 'brak średniej',
    skip: 'Nie dotyczy w tym okresie',
    unskip: 'Przywróć ten okres',
    skipped: (bill: string, property: string, month: string) => `Oznaczono jako „nie dotyczy”: ${bill} · ${property}, ${month}.`,
    unskipped: (bill: string, property: string, month: string) => `Rachunek znów się liczy: ${bill} · ${property}, ${month}.`,
    empty: 'Nie ma jeszcze oczekiwanych rachunków. Dodaj je na stronie nieruchomości przyciskiem „Oczekuj tego rachunku”.',
    goProperties: 'Przejdź do nieruchomości',
    emptyPeriod: 'Brak oczekiwanych rachunków w tych miesiącach.',
    emptyFilter: 'Żaden rachunek nie pasuje do filtra.',
    moduleOff: 'Moduł Nieruchomości jest wyłączony. Włącz go w Ustawieniach, w sekcji Moduły.',
    filterNote: (name: string) => `Tylko: ${name}. Plakietka w panelu bocznym liczy wszystkie nieruchomości.`,
    property: 'Nieruchomość',
    allProperties: 'Wszystkie nieruchomości',
    widget: 'Brakujące rachunki w tym miesiącu',
    widgetHint: (month: string) => `${month}: brakujące i z nietypową kwotą`,
    widgetAll: 'Wszystkie rachunki',
    due: (date: string) => `termin ${date}`,
    pageColumns: (month: string) => ['Rachunek', 'Oczekiwana kwota', `Stan, ${month}`, 'Akcje'],
    pageCard: 'Rachunki',
    periodPrefix: 'Okres: ',
    add: 'Oczekuj tego rachunku',
    dueDay: 'Termin (dzień miesiąca)',
    save: 'Zapisz',
    saved: 'Zapisano rachunek.',
    removeBill: (name: string) => `Usuń rachunek: ${name}`,
    removed: (name: string) => `Usunięto rachunek: ${name}.`,
    prev: 'Poprzedni miesiąc',
    next: 'Następny miesiąc',
    months: ['Styczeń', 'Luty', 'Marzec', 'Kwiecień', 'Maj', 'Czerwiec', 'Lipiec', 'Sierpień', 'Wrzesień', 'Październik', 'Listopad', 'Grudzień'],
  },
};

const en = texts.en;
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
const today = isoDate(now);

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

function dateText(iso: string, language: Language = 'en') {
  const [year, month, dayOfMonth] = iso.split('-');
  return language === 'en' ? `${dayOfMonth}/${month}/${year}` : `${dayOfMonth}.${month}.${year}`;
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

async function createCategory(page: Page, name: string) {
  return invoke<number>(page, 'create_category', { kind: 'expense', name, expenseClass: 'operating' });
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
  frequency: Frequency;
  due_day: number;
  expected_amount: number | null;
  grace_days: number;
  active_from: string;
}

async function schedule(page: Page, asset: number, category: number, options: Partial<ScheduleInput> = {}) {
  const input: ScheduleInput = { asset_id: asset, category_id: category, frequency: 'monthly', due_day: 31, expected_amount: null, grace_days: 0, active_from: monthKey(0), ...options };
  return invoke<number>(page, 'create_bill_schedule', { input });
}

interface BoardCell {
  month: string;
  status: Status;
  due_date: string | null;
  deadline: string | null;
  window_start: string | null;
  window_end: string | null;
  paid: number | null;
  expected: number;
}

interface Board {
  schedules: number;
  months: string[];
  rows: { schedule_id: number; asset_name: string; category_name: string; cells: BoardCell[] }[];
}

async function board(page: Page, month = monthKey(0), periods = 6) {
  return invoke<Board>(page, 'bills_board', { month, periods, today });
}

async function setSkip(page: Page, scheduleId: number, month: string, skipped: boolean) {
  return invokeError(page, 'set_bill_skip', { scheduleId, month, skipped });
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

function monthHeader(page: Page) {
  return page.locator('header .month .label');
}

async function previousMonth(page: Page, language: Language = 'en', expected = -1) {
  await page.getByRole('button', { name: texts[language].prev, exact: true }).click();
  await expect(monthHeader(page)).toHaveText(monthLabel(expected, language));
}

async function nextMonth(page: Page, language: Language = 'en', expected = 1) {
  await page.getByRole('button', { name: texts[language].next, exact: true }).click();
  await expect(monthHeader(page)).toHaveText(monthLabel(expected, language));
}

async function refreshKpi(page: Page, language: Language = 'en', selected = 0) {
  await previousMonth(page, language, selected - 1);
  await nextMonth(page, language, selected);
}

function billsLink(page: Page, language: Language = 'en') {
  return page.getByRole('navigation').getByRole('link', { name: texts[language].navPattern });
}

async function expectBadge(page: Page, count: number, language: Language = 'en') {
  const link = billsLink(page, language);
  await expect(link).toHaveAccessibleName(texts[language].navName(count));
  if (count > 0) await expect(link.getByText(String(count), { exact: true })).toBeVisible();
  else await expect(link.getByText(/^\d+$/)).toHaveCount(0);
}

async function openBoard(page: Page, language: Language = 'en') {
  await billsLink(page, language).click();
  await expect(page.getByRole('heading', { level: 1, name: texts[language].title, exact: true })).toBeVisible();
}

async function openDashboard(page: Page, language: Language = 'en') {
  await goTo(page, texts[language].dashboard);
  await expect(page.getByRole('heading', { level: 1, name: texts[language].dashboard, exact: true })).toBeVisible();
}

function boardTable(page: Page, language: Language = 'en') {
  return page.getByRole('table', { name: texts[language].table, exact: true });
}

function summary(page: Page, language: Language = 'en') {
  return page.getByText(new RegExp(`^.+ – ${language === 'en' ? 'paid' : 'zapłacone'}: `));
}

async function boardRows(page: Page, language: Language = 'en') {
  const table = boardTable(page, language);
  if ((await table.count()) === 0) return [];
  return table.locator('tbody tr').evaluateAll((rows) =>
    rows.map((tr) => {
      const parts = (element: Element | null) =>
        ((element as HTMLElement | null)?.innerText ?? '')
          .split('\n')
          .map((part) => part.replace(/\s+/g, ' ').trim())
          .filter((part) => part !== '');
      return [...parts(tr.querySelector('th')), ...parts(tr.querySelector('td'))];
    }),
  );
}

function cellName(bill: string, property: string, offset: number, status: Status, language: Language = 'en') {
  return `${bill}, ${property}, ${monthLabel(offset, language)}: ${texts[language].status[status]}`;
}

function cell(page: Page, bill: string, property: string, offset: number, status: Status, language: Language = 'en') {
  return boardTable(page, language).getByRole('button', { name: cellName(bill, property, offset, status, language), exact: true });
}

function filterGroup(page: Page, language: Language = 'en') {
  return page.getByRole('group', { name: texts[language].filterGroup, exact: true });
}

async function filterState(page: Page, language: Language = 'en') {
  return filterGroup(page, language)
    .getByRole('button')
    .evaluateAll((buttons) => buttons.map((button) => [(button as HTMLElement).innerText.trim(), button.getAttribute('aria-pressed')]));
}

function details(page: Page, language: Language = 'en') {
  return page.getByRole('region', { name: texts[language].details, exact: true });
}

async function detailFields(page: Page, language: Language = 'en') {
  return details(page, language)
    .locator('dl > div')
    .evaluateAll((items) =>
      items.map((item) => [
        ((item.querySelector('dt') as HTMLElement | null)?.innerText ?? '').replace(/\s+/g, ' ').trim(),
        ((item.querySelector('dd') as HTMLElement | null)?.innerText ?? '').replace(/\s+/g, ' ').trim(),
      ]),
    );
}

function widget(page: Page, language: Language = 'en') {
  return page.getByRole('region', { name: texts[language].widget, exact: true });
}

async function widgetRows(page: Page, language: Language = 'en') {
  return widget(page, language)
    .getByRole('listitem')
    .evaluateAll((items) =>
      items.map((item) =>
        (item as HTMLElement).innerText
          .split('\n')
          .map((part) => part.replace(/\s+/g, ' ').trim())
          .filter((part) => part !== ''),
      ),
    );
}

function propertySelect(page: Page, language: Language = 'en') {
  return page.getByRole('combobox', { name: texts[language].property, exact: true });
}

async function chooseProperty(page: Page, label: string, language: Language = 'en') {
  const select = propertySelect(page, language);
  await select.selectOption({ label });
  await expect.poll(() => select.evaluate((element) => ((element as HTMLSelectElement).selectedOptions[0]?.textContent ?? '').trim())).toBe(label);
}

function filterNote(page: Page) {
  return page.locator('.property-filter .note');
}

function statusToast(page: Page, text: string) {
  return page.getByRole('status').filter({ hasText: text });
}

async function expectNoPageOverflow(page: Page) {
  expect(await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth)).toBeLessThanOrEqual(0);
}

async function expectInsideWidth(page: Page, locator: Locator) {
  const width = await page.evaluate(() => window.innerWidth);
  const box = await locator.boundingBox();
  expect(box, 'element is rendered').not.toBeNull();
  expect(box!.x).toBeGreaterThanOrEqual(0);
  expect(box!.x + box!.width).toBeLessThanOrEqual(width + 0.5);
}

test('BOARD-02 the badge counts missing and unusual bills of all properties in the selected month and follows the month, the property filter does not apply and a new payment updates it', async ({ page }) => {
  const account = await startEnglish(page);
  const flatA = await createProperty(page, 'Flat A');
  const flatB = await createProperty(page, 'Flat B');
  const electricity = await createCategory(page, 'Electricity');
  const water = await createCategory(page, 'Water');
  const gas = await createCategory(page, 'Gas');
  const internet = await createCategory(page, 'Internet');
  await schedule(page, flatA, electricity, { active_from: monthKey(-1) });
  await schedule(page, flatA, water, { expected_amount: 10_000 });
  await schedule(page, flatA, gas, { expected_amount: 20_000 });
  await schedule(page, flatB, internet);
  await schedule(page, flatB, electricity, { expected_amount: 10_000 });
  await spend(page, account, day(0, 1), 'Water A', [[15_000, water, flatA]]);
  await spend(page, account, day(0, 1), 'Gas A', [[20_000, gas, flatA]]);
  await spend(page, account, day(0, 1), 'Power B', [[5_000, electricity, flatB]]);

  await refreshKpi(page);
  await expectBadge(page, 2);

  await openDashboard(page);
  await expect(widget(page)).toBeVisible();
  await expect.poll(() => widgetRows(page)).toEqual([
    [en.status.unusual, 'Flat A · Water', en.due(dateText(lastDay(0)))],
    [en.status.unusual, 'Flat B · Electricity', en.due(dateText(lastDay(0)))],
  ]);

  await previousMonth(page);
  await expectBadge(page, 1);
  await expect.poll(() => widgetRows(page)).toEqual([[en.status.missing, 'Flat A · Electricity', en.due(dateText(lastDay(-1)))]]);
  await nextMonth(page, 'en', 0);
  await expectBadge(page, 2);

  await chooseProperty(page, 'Flat B');
  await expectBadge(page, 2);
  await expect.poll(() => widgetRows(page)).toEqual([[en.status.unusual, 'Flat B · Electricity', en.due(dateText(lastDay(0)))]]);

  await page.getByRole('navigation').getByRole('button', { name: /Add/ }).click();
  const dialog = quickAdd(page);
  await fillTransaction(page, { amount: '50', category: 'Electricity', date: day(0, 1), description: 'Power B rest' });
  await dialog.getByRole('combobox', { name: /^Property/ }).selectOption({ label: 'Flat B' });
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog).toBeHidden();
  await expectBadge(page, 1);
  await expect(widget(page)).toBeHidden();

  await openBoard(page);
  await expect(filterNote(page)).toHaveText(en.filterNote('Flat B'));
  await expect(summary(page)).toHaveText(en.summary(monthLabel(0), 1, 0, 0, 1));
  await expectBadge(page, 1);
});

test('BOARD-06 "Not applicable this period" removes the alert from the board, the badge and the dashboard; "Count this period again" brings it back', async ({ page }) => {
  const account = await startEnglish(page);
  const flatA = await createProperty(page, 'Flat A');
  const electricity = await createCategory(page, 'Electricity');
  const water = await createCategory(page, 'Water');
  const gas = await createCategory(page, 'Gas');
  const power = await schedule(page, flatA, electricity, { due_day: 10, active_from: monthKey(-1) });
  await schedule(page, flatA, water, { expected_amount: 10_000, active_from: monthKey(-1) });
  await schedule(page, flatA, gas, { expected_amount: 5_000, active_from: monthKey(-1) });
  await spend(page, account, day(-1, 5), 'Water high', [[20_000, water, flatA]]);
  await spend(page, account, day(-1, 5), 'Gas', [[5_000, gas, flatA]]);

  await openDashboard(page);
  await previousMonth(page);
  await expectBadge(page, 2);
  await expect.poll(() => widgetRows(page)).toEqual([
    [en.status.missing, 'Flat A · Electricity', en.due(dateText(day(-1, 10)))],
    [en.status.unusual, 'Flat A · Water', en.due(dateText(lastDay(-1)))],
  ]);

  await openBoard(page);
  await expect(summary(page)).toHaveText(en.summary(monthLabel(-1), 1, 1, 1, 0));
  await cell(page, 'Gas', 'Flat A', -1, 'paid').click();
  await expect(details(page).getByRole('button', { name: en.skip, exact: true })).toHaveCount(0);

  await cell(page, 'Electricity', 'Flat A', -1, 'missing').click();
  await details(page).getByRole('button', { name: en.skip, exact: true }).click();
  await expect(statusToast(page, en.skipped('Electricity', 'Flat A', monthLabel(-1)))).toBeVisible();
  await expect(cell(page, 'Electricity', 'Flat A', -1, 'skipped')).toBeVisible();
  await expect.poll(() => detailFields(page).then((fields) => fields[0])).toEqual([en.fields.status, en.status.skipped]);
  await expect(details(page).getByRole('button', { name: en.unskip, exact: true })).toBeVisible();
  await expect(summary(page)).toHaveText(en.summary(monthLabel(-1), 1, 0, 1, 0));
  expect((await filterState(page)).map(([label]) => label)).toEqual(en.filters(3, 0, 1));
  await expectBadge(page, 1);

  await openDashboard(page);
  await expect.poll(() => widgetRows(page)).toEqual([[en.status.unusual, 'Flat A · Water', en.due(dateText(lastDay(-1)))]]);

  await openBoard(page);
  await cell(page, 'Water', 'Flat A', -1, 'unusual').click();
  await details(page).getByRole('button', { name: en.skip, exact: true }).click();
  await expect(statusToast(page, en.skipped('Water', 'Flat A', monthLabel(-1)))).toBeVisible();
  await expect(cell(page, 'Water', 'Flat A', -1, 'skipped')).toBeVisible();
  await expectBadge(page, 0);
  await openDashboard(page);
  await expect(widget(page)).toBeHidden();

  await openBoard(page);
  await cell(page, 'Electricity', 'Flat A', -1, 'skipped').click();
  await details(page).getByRole('button', { name: en.unskip, exact: true }).click();
  await expect(statusToast(page, en.unskipped('Electricity', 'Flat A', monthLabel(-1)))).toBeVisible();
  await expect(cell(page, 'Electricity', 'Flat A', -1, 'missing')).toBeVisible();
  await expectBadge(page, 1);
  await openDashboard(page);
  await expect.poll(() => widgetRows(page)).toEqual([[en.status.missing, 'Flat A · Electricity', en.due(dateText(day(-1, 10)))]]);

  await openBoard(page);
  await nextMonth(page, 'en', 0);
  await cell(page, 'Water', 'Flat A', 0, 'pending').click();
  await details(page).getByRole('button', { name: en.skip, exact: true }).click();
  await expect(cell(page, 'Water', 'Flat A', 0, 'skipped')).toBeVisible();
  expect((await board(page)).rows.find((r) => r.category_name === 'Water')!.cells.slice(4).map((c) => c.status)).toEqual(['skipped', 'skipped']);

  expect(await setSkip(page, power, monthKey(-1), true)).toBe('no error');
  expect(await setSkip(page, power, monthKey(-1), true)).toBe('no error');
  expect(await setSkip(page, power, monthKey(-1), false)).toBe('no error');
  expect(await setSkip(page, power, monthKey(-1), false)).toBe('no error');
  expect(await setSkip(page, 999_999, monthKey(-1), true)).toBe('not_found');
  expect(await setSkip(page, power, '2026-13', true)).toBe('invalid_date');
  expect(await invokeError(page, 'bills_board', { month: '2026-13', periods: 6, today })).toBe('invalid_date');
  expect((await board(page, monthKey(0), 0)).months).toEqual([monthKey(0)]);
  expect((await board(page, monthKey(0), 99)).months).toHaveLength(24);
});

test('BOARD-09 dashboard card: missing first, then unusual, property link, due date, "All bills"; hidden when nothing needs attention and with the module off', async ({ page }) => {
  const account = await startEnglish(page);
  const flatA = await createProperty(page, 'Flat A');
  const flatB = await createProperty(page, 'Flat B');
  const electricity = await createCategory(page, 'Electricity');
  const water = await createCategory(page, 'Water');
  const gas = await createCategory(page, 'Gas');
  const internet = await createCategory(page, 'Internet');
  await openDashboard(page);
  await expect(widget(page)).toBeHidden();

  await schedule(page, flatA, water, { expected_amount: 10_000, active_from: monthKey(-1) });
  await schedule(page, flatB, electricity, { due_day: 5, grace_days: 3, active_from: monthKey(-1) });
  await schedule(page, flatA, gas, { due_day: 20, active_from: monthKey(-1) });
  await schedule(page, flatB, internet, { expected_amount: 5_000, active_from: monthKey(-1) });
  await spend(page, account, day(-1, 3), 'Water high', [[20_000, water, flatA]]);
  await spend(page, account, day(-1, 3), 'Internet', [[5_000, internet, flatB]]);

  await previousMonth(page);
  await expect(widget(page)).toBeVisible();
  await expect(widget(page).getByText(en.widgetHint(monthLabel(-1)), { exact: true })).toBeVisible();
  await expect.poll(() => widgetRows(page)).toEqual([
    [en.status.missing, 'Flat A · Gas', en.due(dateText(day(-1, 20)))],
    [en.status.missing, 'Flat B · Electricity', en.due(dateText(day(-1, 5)))],
    [en.status.unusual, 'Flat A · Water', en.due(dateText(lastDay(-1)))],
  ]);
  const kpis = await page.locator('.kpis').boundingBox();
  const card = await widget(page).boundingBox();
  expect(card!.y).toBeGreaterThanOrEqual(kpis!.y + kpis!.height);

  await widget(page).getByRole('link', { name: 'Flat B', exact: true }).click();
  await expect(page.getByRole('heading', { level: 1, name: 'Flat B', exact: true })).toBeVisible();
  await openDashboard(page);
  await widget(page).getByRole('link', { name: en.widgetAll, exact: true }).click();
  await expect(page.getByRole('heading', { level: 1, name: en.title, exact: true })).toBeVisible();
  await expect(summary(page)).toHaveText(en.summary(monthLabel(-1), 1, 2, 1, 0));

  await setModule(page, false);
  await openDashboard(page);
  await expect(widget(page)).toBeHidden();
  await setModule(page, true);
  await openDashboard(page);
  await expect(widget(page)).toBeVisible();

  await previousMonth(page, 'en', -2);
  await expect(widget(page)).toBeHidden();
});

test('BOARD-14 at 960x640 the board, the details and the dashboard card fit without horizontal page scroll; the table scrolls inside its card with the first column fixed', async ({ page }) => {
  const account = await startEnglish(page);
  const longName = 'Apartment building on the long riverside avenue number twelve';
  const flat = await createProperty(page, longName);
  const names = ['Electricity for the common areas and the lift', 'Water and sewage for all the tenants', 'Gas for heating and hot water', 'Internet and cable television', 'Waste collection and cleaning', 'Building insurance and security'];
  for (const name of names) {
    const category = await createCategory(page, name);
    await schedule(page, flat, category, { due_day: 10, expected_amount: 999_999_999, active_from: monthKey(-6) });
  }
  await page.setViewportSize({ width: 960, height: 640 });
  await openDashboard(page);
  await previousMonth(page);
  await expect.poll(() => widgetRows(page).then((rows) => rows.length)).toBe(6);
  await expectNoPageOverflow(page);
  expect(await widget(page).evaluate((element) => element.scrollWidth - element.clientWidth)).toBeLessThanOrEqual(0);
  await expectInsideWidth(page, widget(page).getByRole('link', { name: en.widgetAll, exact: true }));

  await openBoard(page);
  await expect.poll(() => boardRows(page).then((rows) => rows.length)).toBe(6);
  await expectNoPageOverflow(page);
  const card = page.getByRole('region', { name: en.table, exact: true });
  expect(await card.evaluate((element) => element.scrollWidth - element.clientWidth)).toBeLessThanOrEqual(0);
  for (const locator of [page.getByRole('heading', { level: 1 }), summary(page), filterGroup(page), propertySelect(page), card]) await expectInsideWidth(page, locator);

  const scroller = boardTable(page).locator('..');
  const scrollable = await scroller.evaluate((element) => element.scrollWidth > element.clientWidth);
  if (scrollable) {
    await scroller.evaluate((element) => {
      element.scrollLeft = element.scrollWidth;
    });
    const container = (await scroller.boundingBox())!;
    const header = (await boardTable(page).getByRole('rowheader').first().boundingBox())!;
    expect(header.x).toBeGreaterThanOrEqual(container.x - 1);
    await expectNoPageOverflow(page);
  }

  const target = cell(page, names[0], longName, -1, 'missing');
  await target.scrollIntoViewIfNeeded();
  await target.click();
  await expect(details(page)).toBeVisible();
  await expectNoPageOverflow(page);
  expect(await details(page).evaluate((element) => element.scrollWidth - element.clientWidth)).toBeLessThanOrEqual(0);
  for (const locator of [
    details(page).getByRole('heading'),
    details(page).getByRole('button', { name: en.close, exact: true }),
    details(page).getByRole('button', { name: en.skip, exact: true }),
    details(page).getByRole('link', { name: longName }),
  ]) {
    await expectInsideWidth(page, locator);
  }
});

test('BOARD-18 (temporary, TST-029) a payment made while its own period is already paid pays the next period; a late payment can be assigned to the earlier period by hand and back to automatic', async ({ page }) => {
  test.slow();
  const account = await startEnglish(page);
  const flatA = await createProperty(page, 'Flat A');
  const water = await createCategory(page, 'Water');
  const scheduleId = await schedule(page, flatA, water, { expected_amount: 10_000, active_from: monthKey(-2) });
  const late = await spend(page, account, day(-1, 5), 'Water late', [[10_000, water, flatA]]);
  await spend(page, account, day(-1, 25), 'Water ahead', [[10_000, water, flatA]]);
  const cells = async () => (await board(page)).rows[0].cells.slice(3).map((c) => [c.status, c.paid]);
  const automatic = [['missing', null], ['paid', 10_000], ['paid', 10_000]];
  const moved = [['late', 10_000], ['paid', 10_000], ['pending', null]];
  expect(await cells()).toEqual(automatic);

  await refreshKpi(page);
  await expectBadge(page, 0);
  await openBoard(page);
  await cell(page, 'Water', 'Flat A', 0, 'paid').click();
  const panel = details(page);
  const payments = panel.getByRole('listitem');
  await expect(panel.getByRole('heading', { name: en.detailsTitle('Water', 'Flat A', monthLabel(0)), exact: true })).toBeVisible();
  await expect(payments).toHaveCount(1);
  await expect(payments).toContainText(dateText(day(-1, 25)));
  await expect(payments).toContainText('Water ahead');
  await expect(payments).not.toContainText('assigned by hand');
  await expect(panel.getByRole('button', { name: /^Back to automatic/ })).toHaveCount(0);
  const moveAhead = panel.getByRole('combobox', { name: new RegExp(`^Assign the payment of ${dateText(day(-1, 25))} \\(.+\\) to another period$`) });
  await expect(moveAhead.locator('option')).toHaveText(['Assign to period…', monthLabel(-2), monthLabel(-1), monthLabel(1), monthLabel(2)]);

  await cell(page, 'Water', 'Flat A', -1, 'paid').click();
  await expect(panel.getByRole('heading', { name: en.detailsTitle('Water', 'Flat A', monthLabel(-1)), exact: true })).toBeVisible();
  await expect(payments).toHaveCount(1);
  await expect(payments).toContainText('Water late');
  await panel.getByRole('combobox', { name: new RegExp(`^Assign the payment of ${dateText(day(-1, 5))} `) }).selectOption({ label: monthLabel(-2) });
  await expect(statusToast(page, `Payment of ${dateText(day(-1, 5))} assigned to ${monthLabel(-2)}.`)).toBeVisible();
  await expect(panel.getByRole('heading', { level: 2 })).toBeFocused();
  await expect(cell(page, 'Water', 'Flat A', -2, 'late')).toBeVisible();
  await expect(cell(page, 'Water', 'Flat A', -1, 'paid')).toBeVisible();
  await expect(cell(page, 'Water', 'Flat A', 0, 'pending')).toBeVisible();
  expect(await cells()).toEqual(moved);
  await expect(payments).toHaveCount(1);
  await expect(payments).toContainText('Water ahead');
  await previousMonth(page, 'en', -1);
  await previousMonth(page, 'en', -2);
  await expectBadge(page, 0);
  await nextMonth(page, 'en', -1);
  await nextMonth(page, 'en', 0);

  await cell(page, 'Water', 'Flat A', -2, 'late').click();
  const byHand = payments.filter({ hasText: 'Water late' });
  await expect(byHand).toContainText('assigned by hand');
  await byHand.getByRole('button', { name: new RegExp(`^Back to automatic for the payment of ${dateText(day(-1, 5))} \\(.+\\)$`) }).click();
  await expect(statusToast(page, `Payment of ${dateText(day(-1, 5))} is assigned automatically again.`)).toBeVisible();
  await expect(cell(page, 'Water', 'Flat A', -2, 'missing')).toBeVisible();
  await expect(cell(page, 'Water', 'Flat A', 0, 'paid')).toBeVisible();
  expect(await cells()).toEqual(automatic);

  expect(await invokeError(page, 'set_bill_payment_period', { scheduleId, transactionId: late, period: monthKey(-2) })).toBe('no error');
  expect(await cells()).toEqual(moved);
  await invoke(page, 'delete_transaction', { id: late });
  expect(await cells()).toEqual([['missing', null], ['paid', 10_000], ['pending', null]]);
});
