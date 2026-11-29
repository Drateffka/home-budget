import { DatabaseSync } from 'node:sqlite';
import { test, expect, type App } from './fixtures';
import { dropDisposalColumns, goTo, isoDate, lastProfile, openProfileAfterRestart, quickAdd, fillTransaction, startApp, startWithAccount } from './helpers';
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
    hint: 'The last 6 months up to the month selected at the top, amounts in PLN. Choose a cell to see the details or to mark the period as not applicable.',
    columns: ['Property · bill', 'Expected'],
    status: { paid: 'Paid', late: 'Paid late', missing: 'Missing', unusual: 'Unusual amount', pending: 'Not yet due', skipped: 'Not applicable', none: 'Not due this month' } as Record<Status, string>,
    frequencies: { monthly: 'monthly', bimonthly: 'every 2 months', quarterly: 'quarterly', yearly: 'yearly' } as Record<Frequency, string>,
    rule: (frequency: Frequency, dueDay: number) => `${texts.en.frequencies[frequency]}, due day ${dueDay}`,
    legend: 'Legend',
    legendLate: "Paid after the due day and grace days, but within the bill's period",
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
    hint: 'Ostatnie 6 miesięcy do miesiąca wybranego na górze, kwoty w PLN. Wybierz komórkę, aby zobaczyć szczegóły albo oznaczyć okres jako „nie dotyczy”.',
    columns: ['Nieruchomość · rachunek', 'Oczekiwana'],
    status: { paid: 'Zapłacone', late: 'Zapłacone po terminie', missing: 'Brakuje', unusual: 'Nietypowa kwota', pending: 'Przed terminem', skipped: 'Nie dotyczy', none: 'Brak terminu w tym miesiącu' } as Record<Status, string>,
    frequencies: { monthly: 'co miesiąc', bimonthly: 'co 2 miesiące', quarterly: 'co kwartał', yearly: 'co rok' } as Record<Frequency, string>,
    rule: (frequency: Frequency, dueDay: number) => `${texts.pl.frequencies[frequency]}, do ${dueDay}.`,
    legend: 'Legenda',
    legendLate: 'Zapłacone po terminie i dniach tolerancji, ale w okresie rachunku',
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
const pl = texts.pl;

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

function addDays(iso: string, days: number) {
  const [year, month, dayOfMonth] = iso.split('-').map(Number);
  return isoDate(new Date(year, month - 1, dayOfMonth + days));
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
  await invoke(page, 'dispose_property', { id, input: { disposal: 'handed_over', date: today, price: null, account_id: null, note: '' }, today });
}

async function createCategory(page: Page, name: string) {
  return invoke<number>(page, 'create_category', { kind: 'expense', name, expenseClass: 'operating' });
}

async function createAccount(page: Page, name: string, currency = 'PLN') {
  return invoke<number>(page, 'create_account', {
    input: { name, type: 'current', loan_direction: null, counterparty: null, due_date: null, currency, opening_balance: 0, opening_date: day(-15, 1), notes: '' },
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

async function startPolish(page: Page) {
  await startApp(page, 'Polski');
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

async function navNames(page: Page) {
  return (await page.getByRole('navigation').getByRole('link').allInnerTexts()).map((text) => normalise(text.split('\n')[0]));
}

async function openBoard(page: Page, language: Language = 'en') {
  await billsLink(page, language).click();
  await expect(page.getByRole('heading', { level: 1, name: texts[language].title, exact: true })).toBeVisible();
}

async function openDashboard(page: Page, language: Language = 'en') {
  await goTo(page, texts[language].dashboard);
  await expect(page.getByRole('heading', { level: 1, name: texts[language].dashboard, exact: true })).toBeVisible();
}

async function openDetail(page: Page, name: string, language: Language = 'en') {
  await goTo(page, texts[language].dashboard);
  await goTo(page, texts[language].properties);
  await expect(page.getByRole('heading', { level: 1, name: texts[language].properties, exact: true })).toBeVisible();
  await page.getByRole('link', { name, exact: true }).click();
  await expect(page.getByRole('heading', { level: 1, name, exact: true })).toBeVisible();
  await expect(page.getByText(new RegExp(`^${texts[language].periodPrefix}`))).toBeVisible();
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

async function boardCells(page: Page, language: Language = 'en') {
  const table = boardTable(page, language);
  if ((await table.count()) === 0) return [];
  return table.locator('tbody tr').evaluateAll((rows) =>
    rows.map((tr) =>
      [...tr.querySelectorAll('td')].slice(1).map((td) => {
        const button = td.querySelector('button');
        return button ? (button.getAttribute('aria-label') ?? '') : `no button: ${(td.textContent ?? '').replace(/\s+/g, ' ').trim()}`;
      }),
    ),
  );
}

function cellName(bill: string, property: string, offset: number, status: Status, language: Language = 'en') {
  return `${bill}, ${property}, ${monthLabel(offset, language)}: ${texts[language].status[status]}`;
}

function row(bill: string, property: string, statuses: Status[], selected = 0, language: Language = 'en') {
  return statuses.map((status, index) => {
    const label = cellName(bill, property, selected - (statuses.length - 1 - index), status, language);
    return status === 'none' ? `no button: ${label}` : label;
  });
}

function cell(page: Page, bill: string, property: string, offset: number, status: Status, language: Language = 'en') {
  return boardTable(page, language).getByRole('button', { name: cellName(bill, property, offset, status, language), exact: true });
}

async function expectColumns(page: Page, selected = 0, language: Language = 'en') {
  const headers = boardTable(page, language).getByRole('columnheader');
  const names = [...texts[language].columns, ...[-5, -4, -3, -2, -1, 0].map((offset) => monthLabel(selected + offset, language))];
  await expect(headers).toHaveCount(names.length);
  for (const [index, name] of names.entries()) await expect(headers.nth(index)).toHaveAccessibleName(name);
}

function filterGroup(page: Page, language: Language = 'en') {
  return page.getByRole('group', { name: texts[language].filterGroup, exact: true });
}

async function filterState(page: Page, language: Language = 'en') {
  return filterGroup(page, language)
    .getByRole('button')
    .evaluateAll((buttons) => buttons.map((button) => [(button as HTMLElement).innerText.trim(), button.getAttribute('aria-pressed')]));
}

async function chooseFilter(page: Page, label: string, language: Language = 'en') {
  const button = filterGroup(page, language).getByRole('button', { name: label, exact: true });
  await button.click();
  await expect(button).toHaveAttribute('aria-pressed', 'true');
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

function pageBillsTable(page: Page, language: Language = 'en') {
  return page.getByRole('region', { name: texts[language].pageCard, exact: true }).getByRole('table');
}

async function pageStatusColumn(page: Page, language: Language = 'en') {
  return pageBillsTable(page, language)
    .locator('tbody tr')
    .evaluateAll((rows) =>
      rows.map((tr) => {
        const cells = [...tr.children] as HTMLElement[];
        const name = (cells[0]?.innerText ?? '').split('\n')[0].trim();
        const status = (cells[2]?.innerText ?? '')
          .split('\n')
          .map((part) => part.replace(/\s+/g, ' ').trim())
          .filter((part) => part !== '');
        return [name, ...status];
      }),
    );
}

function profileDatabase(app: App) {
  return app.file('profiles', lastProfile(app).id, 'budget.db');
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

test('BOARD-01 the Bills item shows with the module on and at least one schedule, between Properties and Import; empty state and module-off note on the board', async ({ page }) => {
  await startWithAccount(page);
  expect(await navNames(page)).not.toContain(en.nav);

  await setModule(page, true);
  await expect(billsLink(page)).toHaveCount(0);
  await navigate(page, '/bills');
  await expect(page.getByRole('heading', { level: 1, name: en.title, exact: true })).toBeVisible();
  await expect(page.getByText(en.empty, { exact: true })).toBeVisible();
  await expect(boardTable(page)).toHaveCount(0);
  await page.getByRole('link', { name: en.goProperties, exact: true }).click();
  await expect(page.getByRole('heading', { level: 1, name: en.properties, exact: true })).toBeVisible();

  const flat = await createProperty(page, 'Flat A');
  await openDetail(page, 'Flat A');
  await page.getByRole('button', { name: en.add, exact: true }).click();
  const dialog = page.getByRole('dialog', { name: en.add });
  await dialog.getByRole('spinbutton', { name: en.dueDay, exact: true }).fill('31');
  await dialog.getByRole('button', { name: en.save, exact: true }).click();
  await expect(dialog).toBeHidden();
  await expect(statusToast(page, en.saved).last()).toBeVisible();

  await expect(billsLink(page)).toBeVisible();
  await expectBadge(page, 0);
  const names = await navNames(page);
  expect(names.indexOf(en.nav)).toBe(names.indexOf(en.properties) + 1);
  expect(names.indexOf('Import')).toBe(names.indexOf(en.nav) + 1);

  await setModule(page, false);
  await expect(billsLink(page)).toHaveCount(0);
  await navigate(page, '/bills');
  await expect(page.getByRole('heading', { level: 1, name: en.title, exact: true })).toBeVisible();
  await expect(page.getByText(en.moduleOff, { exact: true })).toBeVisible();
  await expect(filterGroup(page)).toHaveCount(0);
  await setModule(page, true);
  await expect(billsLink(page)).toBeVisible();

  await openDetail(page, 'Flat A');
  await page.getByRole('button', { name: en.removeBill('Bills'), exact: true }).click();
  await expect(statusToast(page, en.removed('Bills'))).toBeVisible();
  await expect(billsLink(page)).toHaveCount(0);

  const water = await createCategory(page, 'Water');
  const ended = await schedule(page, flat, water, { active_from: monthKey(-2), due_day: 1 });
  await invoke(page, 'remove_bill_schedule', { id: ended, today });
  await refreshKpi(page);
  await expect(billsLink(page)).toBeVisible();

  await archive(page, flat);
  await refreshKpi(page);
  await expect(billsLink(page)).toBeVisible();
  await expectBadge(page, 0);
  await openBoard(page);
  await expect(page.getByText(en.emptyPeriod, { exact: true })).toBeVisible();
  await expect(boardTable(page)).toHaveCount(0);
});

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

test('BOARD-03 a bill counts as paid inside its window: grace into the next month, the deadline itself, a later payment for the next period; details panel; KPI arrows move the months', async ({ page }) => {
  const account = await startEnglish(page);
  const flatA = await createProperty(page, 'Flat A');
  const flatB = await createProperty(page, 'Flat B');
  const gas = await createCategory(page, 'Gas');
  await schedule(page, flatA, gas, { due_day: 28, grace_days: 7, expected_amount: 20_000, active_from: monthKey(-4) });
  const deadline = (offset: number) => addDays(day(offset, 28), 7);
  await spend(page, account, deadline(-5), 'Before the first window', [[99_900, gas, flatA]]);
  await spend(page, account, day(-3, 3), 'Gas paid within grace', [[20_000, gas, flatA]]);
  await spend(page, account, deadline(-3), 'Gas paid on the deadline', [[20_000, gas, flatA]]);
  await spend(page, account, day(-2, 10), 'Gas of Flat B', [[50_000, gas, flatB]]);
  await spend(page, account, day(-2, 10), 'Gas without a property', [[50_000, gas, null]]);
  await spend(page, account, addDays(deadline(-2), 1), 'Gas paid a day late', [[20_000, gas, flatA]]);

  await refreshKpi(page);
  await openBoard(page);
  await expect(summary(page)).toHaveText(en.summary(monthLabel(0), 0, 0, 0, 1));
  await expect(page.getByText(en.hint, { exact: true })).toBeVisible();
  await expectColumns(page);
  await expect.poll(() => boardRows(page)).toEqual([['Gas', `Flat A · ${en.rule('monthly', 28)}`, 'PLN 200']]);
  await expect.poll(() => boardCells(page)).toEqual([row('Gas', 'Flat A', ['none', 'paid', 'paid', 'missing', 'paid', 'pending'])]);
  await expect(boardTable(page).getByRole('link', { name: 'Flat A', exact: true })).toHaveAttribute('href', `/properties/${flatA}`);
  const legend = page.getByRole('list', { name: en.legend, exact: true });
  await expect(legend.getByRole('listitem')).toHaveCount(7);

  await expect(details(page)).toBeHidden();
  const first = cell(page, 'Gas', 'Flat A', -4, 'paid');
  await first.click();
  await expect(first).toHaveAttribute('aria-expanded', 'true');
  await expect(details(page)).toBeVisible();
  await expect(details(page).getByRole('heading', { name: en.detailsTitle('Gas', 'Flat A', monthLabel(-4)), exact: true })).toBeVisible();
  await expect.poll(() => detailFields(page)).toEqual([
    [en.fields.status, en.status.paid],
    [en.fields.due, dateText(day(-4, 28))],
    [en.fields.deadline, dateText(deadline(-4))],
    [en.fields.paid, 'PLN 200'],
    [en.fields.expected, 'PLN 200'],
  ]);
  await expect(details(page).getByRole('button', { name: en.skip, exact: true })).toHaveCount(0);
  await expect(details(page).getByRole('link', { name: 'Flat A' })).toHaveAttribute('href', `/properties/${flatA}`);

  await cell(page, 'Gas', 'Flat A', -3, 'paid').click();
  await expect(details(page).getByRole('heading', { name: en.detailsTitle('Gas', 'Flat A', monthLabel(-3)), exact: true })).toBeVisible();
  await expect.poll(() => detailFields(page)).toEqual([
    [en.fields.status, en.status.paid],
    [en.fields.due, dateText(day(-3, 28))],
    [en.fields.deadline, dateText(deadline(-3))],
    [en.fields.paid, 'PLN 200'],
    [en.fields.expected, 'PLN 200'],
  ]);

  await cell(page, 'Gas', 'Flat A', -2, 'missing').click();
  await expect.poll(() => detailFields(page)).toEqual([
    [en.fields.status, en.status.missing],
    [en.fields.due, dateText(day(-2, 28))],
    [en.fields.deadline, dateText(deadline(-2))],
    [en.fields.paid, '–'],
    [en.fields.expected, 'PLN 200'],
  ]);
  await expect(details(page).getByRole('button', { name: en.skip, exact: true })).toBeVisible();

  await cell(page, 'Gas', 'Flat A', 0, 'pending').click();
  await expect.poll(() => detailFields(page)).toEqual([
    [en.fields.status, en.status.pending],
    [en.fields.due, dateText(day(0, 28))],
    [en.fields.deadline, dateText(deadline(0))],
    [en.fields.paid, '–'],
    [en.fields.expected, 'PLN 200'],
  ]);
  await details(page).getByRole('button', { name: en.close, exact: true }).click();
  await expect(details(page)).toBeHidden();

  const stored = await board(page);
  expect(stored.rows[0].cells.map((c) => [c.month, c.status, c.paid])).toEqual([
    [monthKey(-5), 'none', null],
    [monthKey(-4), 'paid', 20_000],
    [monthKey(-3), 'paid', 20_000],
    [monthKey(-2), 'missing', null],
    [monthKey(-1), 'paid', 20_000],
    [monthKey(0), 'pending', null],
  ]);

  await previousMonth(page);
  await expectColumns(page, -1);
  await expect.poll(() => boardCells(page)).toEqual([row('Gas', 'Flat A', ['none', 'none', 'paid', 'paid', 'missing', 'paid'], -1)]);
  await expect(summary(page)).toHaveText(en.summary(monthLabel(-1), 1, 0, 0, 0));
  await nextMonth(page, 'en', 0);
  await nextMonth(page, 'en', 1);
  await expectColumns(page, 1);
  await expect.poll(() => boardCells(page)).toEqual([row('Gas', 'Flat A', ['paid', 'paid', 'missing', 'paid', 'pending', 'pending'], 1)]);
});

test('BOARD-04 every 2 months, quarterly and yearly bills: due months only, a window runs from the day after the previous window to the end of the due month, also before the first period (TST-029)', async ({ page }) => {
  const account = await startEnglish(page);
  const flatA = await createProperty(page, 'Flat A');
  const electricity = await createCategory(page, 'Electricity');
  const water = await createCategory(page, 'Water');
  const insurance = await createCategory(page, 'Insurance');
  const power = await schedule(page, flatA, electricity, { frequency: 'bimonthly', due_day: 10, grace_days: 5, expected_amount: 30_000, active_from: monthKey(-4) });
  await schedule(page, flatA, water, { frequency: 'quarterly', due_day: 5, grace_days: 0, expected_amount: 15_000, active_from: monthKey(-3) });
  const yearly = await schedule(page, flatA, insurance, { frequency: 'yearly', due_day: 15, grace_days: 10, expected_amount: 100_000, active_from: monthKey(-2) });
  await spend(page, account, day(-4, 15), 'Power on the deadline', [[30_000, electricity, flatA]]);
  await spend(page, account, day(-3, 20), 'Power in a month without a due date', [[30_000, electricity, flatA]]);
  await spend(page, account, day(-2, 16), 'Power after the deadline in the same window', [[30_000, electricity, flatA]]);
  await spend(page, account, day(-1, 1), 'Power early for the next due month', [[30_000, electricity, flatA]]);
  await spend(page, account, lastDay(-6), 'Water at the end of the virtual previous window', [[15_000, water, flatA]]);
  await spend(page, account, day(-3, 6), 'Water after the deadline', [[15_000, water, flatA]]);
  await spend(page, account, day(-1, 20), 'Water in a month without a due date', [[15_000, water, flatA]]);
  await spend(page, account, lastDay(-14), 'Insurance before the yearly window', [[100_000, insurance, flatA]]);

  await refreshKpi(page);
  await openBoard(page);
  await expect.poll(() => boardRows(page)).toEqual([
    ['Electricity', `Flat A · ${en.rule('bimonthly', 10)}`, 'PLN 300'],
    ['Insurance', `Flat A · ${en.rule('yearly', 15)}`, 'PLN 1,000'],
    ['Water', `Flat A · ${en.rule('quarterly', 5)}`, 'PLN 150'],
  ]);
  await expect.poll(() => boardCells(page)).toEqual([
    row('Electricity', 'Flat A', ['none', 'paid', 'none', 'unusual', 'none', 'paid']),
    row('Insurance', 'Flat A', ['none', 'none', 'none', 'missing', 'none', 'none']),
    row('Water', 'Flat A', ['none', 'none', 'late', 'none', 'none', 'paid']),
  ]);

  await cell(page, 'Water', 'Flat A', -3, 'late').click();
  await expect.poll(() => detailFields(page)).toEqual([
    [en.fields.status, en.status.late],
    [en.fields.due, dateText(day(-3, 5))],
    [en.fields.deadline, dateText(day(-3, 5))],
    [en.fields.paid, 'PLN 150'],
    [en.fields.expected, 'PLN 150'],
  ]);
  await expect(details(page).getByRole('button', { name: en.skip, exact: true })).toHaveCount(0);
  await cell(page, 'Insurance', 'Flat A', -2, 'missing').click();
  await expect.poll(() => detailFields(page)).toEqual([
    [en.fields.status, en.status.missing],
    [en.fields.due, dateText(day(-2, 15))],
    [en.fields.deadline, dateText(day(-2, 25))],
    [en.fields.paid, '–'],
    [en.fields.expected, 'PLN 1,000'],
  ]);
  await cell(page, 'Electricity', 'Flat A', -2, 'unusual').click();
  await expect.poll(() => detailFields(page).then((fields) => fields.slice(0, 4))).toEqual([
    [en.fields.status, en.status.unusual],
    [en.fields.due, dateText(day(-2, 10))],
    [en.fields.deadline, dateText(day(-2, 15))],
    [en.fields.paid, 'PLN 600'],
  ]);

  const stored = await board(page);
  const windows = (category: string) =>
    stored.rows.find((r) => r.category_name === category)!.cells.map((c) => [c.month, c.status, c.deadline, c.window_start, c.window_end]);
  expect(windows('Electricity').filter(([, status]) => status !== 'none')).toEqual([
    [monthKey(-4), 'paid', day(-4, 15), day(-5, 1), lastDay(-4)],
    [monthKey(-2), 'unusual', day(-2, 15), day(-3, 1), lastDay(-2)],
    [monthKey(0), 'paid', day(0, 15), day(-1, 1), lastDay(0)],
  ]);
  expect(stored.rows.flatMap((r) => r.cells.filter((c) => c.status === 'none').map((c) => [c.window_start, c.window_end]))).toEqual(Array(12).fill([null, null]));
  expect(windows('Water')[2]).toEqual([monthKey(-3), 'late', day(-3, 5), day(-5, 1), lastDay(-3)]);
  expect(windows('Water')[5]).toEqual([monthKey(0), 'paid', day(0, 5), day(-2, 1), lastDay(0)]);
  expect(windows('Insurance')[3]).toEqual([monthKey(-2), 'missing', day(-2, 25), day(-13, 1), lastDay(-2)]);

  expect(await setSkip(page, power, monthKey(-3), true)).toBe('bill_not_due');
  expect(await setSkip(page, power, monthKey(-6), true)).toBe('bill_not_due');
  expect(await setSkip(page, yearly, monthKey(0), true)).toBe('bill_not_due');
  expect(await setSkip(page, yearly, monthKey(10), true)).toBe('no error');
  expect(await setSkip(page, yearly, monthKey(10), false)).toBe('no error');
});

test('BOARD-05 unusual amount: more than 20% away from the fixed amount or from the 12-month average before the period; exactly 20% is fine; no history never unusual; base currency', async ({ page }) => {
  const account = await startEnglish(page);
  const flatA = await createProperty(page, 'Flat A');
  const water = await createCategory(page, 'Water');
  const heating = await createCategory(page, 'Heating');
  const internet = await createCategory(page, 'Internet');
  const cleaning = await createCategory(page, 'Cleaning');
  await invoke(page, 'set_rate', { currency: 'EUR', date: day(-13, 1), rate: 4.3 });
  const euro = await createAccount(page, 'Euro account', 'EUR');

  await schedule(page, flatA, water, { expected_amount: 10_000, active_from: monthKey(-5) });
  await spend(page, account, day(-5, 10), 'Water +20%', [[12_000, water, flatA]]);
  await spend(page, account, day(-4, 10), 'Water +20.01%', [[12_001, water, flatA]]);
  await spend(page, account, day(-3, 10), 'Water -20%', [[8_000, water, flatA]]);
  await spend(page, account, day(-2, 10), 'Water -20.01%', [[7_999, water, flatA]]);
  await spend(page, account, day(-1, 5), 'Water part 1', [[6_000, water, flatA]]);
  await spend(page, account, day(-1, 20), 'Water part 2', [[4_000, water, flatA]]);

  await schedule(page, flatA, heating, { active_from: monthKey(-2) });
  await spend(page, account, day(-8, 15), 'Heating history', [[120_000, heating, flatA]]);
  await spend(page, account, day(-2, 10), 'Heating at the average +20%', [[12_000, heating, flatA]]);
  await spend(page, account, day(-1, 10), 'Heating just above', [[13_201, heating, flatA]]);
  await spend(page, account, day(0, 1), 'Heating high', [[15_000, heating, flatA]]);

  await schedule(page, flatA, internet);
  await spend(page, account, day(0, 1), 'Internet without history', [[50_000, internet, flatA]]);

  await schedule(page, flatA, cleaning, { expected_amount: 4_300, active_from: monthKey(-1) });
  await spend(page, euro, day(-1, 10), 'Cleaning in EUR', [[1_000, cleaning, flatA]]);

  await refreshKpi(page);
  await expectBadge(page, 1);
  await openBoard(page);
  await expect.poll(() => boardRows(page)).toEqual([
    ['Cleaning', `Flat A · ${en.rule('monthly', 31)}`, 'PLN 43'],
    ['Heating', `Flat A · ${en.rule('monthly', 31)}`, '≈ PLN 121'],
    ['Internet', `Flat A · ${en.rule('monthly', 31)}`, en.averageNone],
    ['Water', `Flat A · ${en.rule('monthly', 31)}`, 'PLN 100'],
  ]);
  await expect.poll(() => boardCells(page)).toEqual([
    row('Cleaning', 'Flat A', ['none', 'none', 'none', 'none', 'paid', 'pending']),
    row('Heating', 'Flat A', ['none', 'none', 'none', 'paid', 'unusual', 'unusual']),
    row('Internet', 'Flat A', ['none', 'none', 'none', 'none', 'none', 'paid']),
    row('Water', 'Flat A', ['paid', 'unusual', 'paid', 'unusual', 'paid', 'pending']),
  ]);
  await expect(summary(page)).toHaveText(en.summary(monthLabel(0), 1, 0, 1, 2));
  expect(await filterState(page)).toEqual([
    [en.filters(4, 0, 2)[0], 'true'],
    [en.filters(4, 0, 2)[1], 'false'],
    [en.filters(4, 0, 2)[2], 'false'],
  ]);

  const stored = await board(page);
  const heatingRow = stored.rows.find((r) => r.category_name === 'Heating')!;
  expect(heatingRow.cells.slice(3).map((c) => [c.status, c.paid, c.expected])).toEqual([
    ['paid', 12_000, 10_000],
    ['unusual', 13_201, 11_000],
    ['unusual', 15_000, 12_100],
  ]);
  const waterRow = stored.rows.find((r) => r.category_name === 'Water')!;
  expect(waterRow.cells.map((c) => c.paid)).toEqual([12_000, 12_001, 8_000, 7_999, 10_000, null]);

  await cell(page, 'Heating', 'Flat A', 0, 'unusual').click();
  await expect.poll(() => detailFields(page)).toEqual([
    [en.fields.status, en.status.unusual],
    [en.fields.due, dateText(lastDay(0))],
    [en.fields.deadline, dateText(lastDay(0))],
    [en.fields.paid, 'PLN 150'],
    [en.fields.expected, `≈ PLN 121 ${en.averageNote}`],
  ]);
  await cell(page, 'Heating', 'Flat A', -2, 'paid').click();
  await expect.poll(() => detailFields(page)).toEqual([
    [en.fields.status, en.status.paid],
    [en.fields.due, dateText(lastDay(-2))],
    [en.fields.deadline, dateText(lastDay(-2))],
    [en.fields.paid, 'PLN 120'],
    [en.fields.expected, `≈ PLN 100 ${en.averageNote}`],
  ]);
  await cell(page, 'Cleaning', 'Flat A', -1, 'paid').click();
  await expect.poll(() => detailFields(page)).toEqual([
    [en.fields.status, en.status.paid],
    [en.fields.due, dateText(lastDay(-1))],
    [en.fields.deadline, dateText(lastDay(-1))],
    [en.fields.paid, 'PLN 43'],
    [en.fields.expected, 'PLN 43'],
  ]);
  await cell(page, 'Internet', 'Flat A', 0, 'paid').click();
  await expect.poll(() => detailFields(page)).toEqual([
    [en.fields.status, en.status.paid],
    [en.fields.due, dateText(lastDay(0))],
    [en.fields.deadline, dateText(lastDay(0))],
    [en.fields.paid, 'PLN 500'],
    [en.fields.expected, `${en.averageNone} ${en.averageNote}`],
  ]);

  await chooseFilter(page, en.filters(4, 0, 2)[2]);
  await expect.poll(() => boardRows(page).then((rows) => rows.map((r) => r[0]))).toEqual(['Heating', 'Water']);
  await chooseFilter(page, en.filters(4, 0, 2)[1]);
  await expect(page.getByText(en.emptyFilter, { exact: true })).toBeVisible();
  await expect(boardTable(page)).toHaveCount(0);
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

test('BOARD-07 filters list a bill when any of the six months has the status, with counts and pressed state; rows sorted by property and bill', async ({ page }) => {
  const account = await startEnglish(page);
  const attic = await createProperty(page, 'Attic');
  const flatB = await createProperty(page, 'Flat B');
  const electricity = await createCategory(page, 'Electricity');
  const water = await createCategory(page, 'Water');
  const gas = await createCategory(page, 'Gas');
  const internet = await createCategory(page, 'Internet');
  await schedule(page, flatB, internet, { expected_amount: 10_000, active_from: monthKey(-2) });
  await schedule(page, flatB, gas, { expected_amount: 10_000, active_from: monthKey(-5) });
  await schedule(page, attic, water, { expected_amount: 10_000, active_from: monthKey(-5) });
  await schedule(page, attic, electricity, { expected_amount: 10_000, active_from: monthKey(-5) });
  for (const offset of [-5, -4, -3, -2, -1]) {
    if (offset !== -3) await spend(page, account, day(offset, 10), 'Attic power', [[10_000, electricity, attic]]);
    await spend(page, account, day(offset, 10), 'Attic water', [[offset === -2 ? 20_000 : 10_000, water, attic]]);
    if (offset !== -4) await spend(page, account, day(offset, 10), 'Flat B gas', [[offset === -1 ? 30_000 : 10_000, gas, flatB]]);
    if (offset >= -2) await spend(page, account, day(offset, 10), 'Flat B internet', [[10_000, internet, flatB]]);
  }

  await refreshKpi(page);
  await openBoard(page);
  await expect.poll(() => boardCells(page)).toEqual([
    row('Electricity', 'Attic', ['paid', 'paid', 'missing', 'paid', 'paid', 'pending']),
    row('Water', 'Attic', ['paid', 'paid', 'paid', 'unusual', 'paid', 'pending']),
    row('Gas', 'Flat B', ['paid', 'missing', 'paid', 'paid', 'unusual', 'pending']),
    row('Internet', 'Flat B', ['none', 'none', 'none', 'paid', 'paid', 'pending']),
  ]);
  const labels = en.filters(4, 2, 2);
  expect(await filterState(page)).toEqual([
    [labels[0], 'true'],
    [labels[1], 'false'],
    [labels[2], 'false'],
  ]);

  await chooseFilter(page, labels[1]);
  expect(await filterState(page)).toEqual([
    [labels[0], 'false'],
    [labels[1], 'true'],
    [labels[2], 'false'],
  ]);
  await expect.poll(() => boardRows(page).then((rows) => rows.map((r) => `${r[0]} ${r[1]}`))).toEqual([
    `Electricity Attic · ${en.rule('monthly', 31)}`,
    `Gas Flat B · ${en.rule('monthly', 31)}`,
  ]);
  await chooseFilter(page, labels[2]);
  await expect.poll(() => boardRows(page).then((rows) => rows.map((r) => `${r[0]} ${r[1]}`))).toEqual([
    `Water Attic · ${en.rule('monthly', 31)}`,
    `Gas Flat B · ${en.rule('monthly', 31)}`,
  ]);
  await chooseFilter(page, labels[0]);
  await expect.poll(() => boardRows(page).then((rows) => rows.length)).toBe(4);

  await previousMonth(page);
  expect((await filterState(page)).map(([label]) => label)).toEqual(en.filters(4, 2, 2));
  await previousMonth(page, 'en', -2);
  expect((await filterState(page)).map(([label]) => label)).toEqual(en.filters(4, 2, 1));
  await previousMonth(page, 'en', -3);
  expect((await filterState(page)).map(([label]) => label)).toEqual(en.filters(3, 2, 0));
});

test('BOARD-08 ended schedules have statuses only up to their last day, older ones and archived properties are left out of the board, badge and dashboard', async ({ page }) => {
  const account = await startEnglish(page);
  const flatA = await createProperty(page, 'Flat A');
  const oldFlat = await createProperty(page, 'Old flat');
  const gas = await createCategory(page, 'Gas');
  const heating = await createCategory(page, 'Heating');
  const water = await createCategory(page, 'Water');
  const ended = await schedule(page, flatA, gas, { due_day: 10, expected_amount: 10_000, active_from: monthKey(-4) });
  for (const offset of [-4, -3, -2]) await spend(page, account, day(offset, 5), 'Gas', [[10_000, gas, flatA]]);
  const endResult = await invoke<{ ended: string | null }>(page, 'remove_bill_schedule', { id: ended, today: day(-2, 15) });
  expect(endResult.ended).toBe(day(-2, 15));
  const older = await schedule(page, flatA, heating, { due_day: 10, active_from: monthKey(-12) });
  await invoke(page, 'remove_bill_schedule', { id: older, today: day(-7, 1) });
  await schedule(page, oldFlat, water, { due_day: 1, active_from: monthKey(-3) });
  await archive(page, oldFlat);

  await refreshKpi(page);
  await expectBadge(page, 0);
  await openBoard(page);
  await expect.poll(() => boardRows(page)).toEqual([['Gas', `Flat A · ${en.rule('monthly', 10)}`, 'PLN 100']]);
  await expect.poll(() => boardCells(page)).toEqual([row('Gas', 'Flat A', ['none', 'paid', 'paid', 'paid', 'none', 'none'])]);
  await expect(summary(page)).toHaveText(en.summary(monthLabel(0), 0, 0, 0, 0));
  const stored = await board(page);
  expect(stored.schedules).toBe(3);
  expect(stored.rows.map((r) => r.category_name)).toEqual(['Gas']);

  expect(await setSkip(page, ended, monthKey(-1), true)).toBe('bill_not_due');
  expect(await setSkip(page, ended, monthKey(-2), true)).toBe('no error');
  await refreshKpi(page);
  await expect(cell(page, 'Gas', 'Flat A', -2, 'skipped')).toBeVisible();
  expect(await setSkip(page, ended, monthKey(-2), false)).toBe('no error');

  await openDashboard(page);
  await previousMonth(page);
  await previousMonth(page, 'en', -2);
  await previousMonth(page, 'en', -3);
  await expectBadge(page, 0);
  await expect(widget(page)).toBeHidden();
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

test('BOARD-10 the property filter narrows the board and the dashboard card, not the badge', async ({ page }) => {
  const account = await startEnglish(page);
  const flatA = await createProperty(page, 'Flat A');
  const flatB = await createProperty(page, 'Flat B');
  const flatC = await createProperty(page, 'Flat C');
  const shed = await createProperty(page, 'Shed');
  expect(shed).toBeGreaterThan(0);
  const electricity = await createCategory(page, 'Electricity');
  const water = await createCategory(page, 'Water');
  const gas = await createCategory(page, 'Gas');
  await schedule(page, flatA, gas, { due_day: 20, active_from: monthKey(-1) });
  await schedule(page, flatB, electricity, { due_day: 5, active_from: monthKey(-1) });
  await schedule(page, flatC, water, { expected_amount: 10_000, active_from: monthKey(-1) });
  await spend(page, account, day(-1, 3), 'Water', [[10_000, water, flatC]]);

  await openDashboard(page);
  await previousMonth(page);
  await expectBadge(page, 2);
  await expect.poll(() => widgetRows(page).then((rows) => rows.map((r) => r[1]))).toEqual(['Flat A · Gas', 'Flat B · Electricity']);
  await chooseProperty(page, 'Flat A');
  await expect.poll(() => widgetRows(page)).toEqual([[en.status.missing, 'Flat A · Gas', en.due(dateText(day(-1, 20)))]]);
  await expectBadge(page, 2);

  await openBoard(page);
  await expect.poll(() => propertySelect(page).evaluate((element) => ((element as HTMLSelectElement).selectedOptions[0]?.textContent ?? '').trim())).toBe('Flat A');
  await expect(filterNote(page)).toHaveText(en.filterNote('Flat A'));
  await expect.poll(() => boardCells(page)).toEqual([row('Gas', 'Flat A', ['none', 'none', 'none', 'none', 'none', 'missing'], -1)]);
  expect((await filterState(page)).map(([label]) => label)).toEqual(en.filters(1, 1, 0));
  await expect(summary(page)).toHaveText(en.summary(monthLabel(-1), 0, 1, 0, 0));
  await expectBadge(page, 2);

  await chooseProperty(page, 'Flat C');
  await expect.poll(() => boardRows(page).then((rows) => rows.map((r) => r[0]))).toEqual(['Water']);
  await chooseFilter(page, en.filters(1, 0, 0)[1]);
  await expect(page.getByText(en.emptyFilter, { exact: true })).toBeVisible();
  await chooseFilter(page, en.filters(1, 0, 0)[0]);
  await chooseProperty(page, 'Shed');
  await expect(page.getByText(en.emptyPeriod, { exact: true })).toBeVisible();
  await expect(boardTable(page)).toHaveCount(0);

  await chooseProperty(page, 'Flat C');
  await openDashboard(page);
  await expect(widget(page)).toBeHidden();
  await chooseProperty(page, en.allProperties);
  await expect.poll(() => widgetRows(page).then((rows) => rows.length)).toBe(2);
  await openBoard(page);
  await expect(filterNote(page)).toHaveText('');
  await expect.poll(() => boardRows(page).then((rows) => rows.map((r) => `${r[0]} ${r[1].split(' · ')[0]}`))).toEqual(['Gas Flat A', 'Electricity Flat B', 'Water Flat C']);
});

test('BOARD-11 the property page Bills card shows the status of the selected month with the due date', async ({ page }) => {
  const account = await startEnglish(page);
  const flatA = await createProperty(page, 'Flat A');
  const electricity = await createCategory(page, 'Electricity');
  const water = await createCategory(page, 'Water');
  const gas = await createCategory(page, 'Gas');
  const heating = await createCategory(page, 'Heating');
  await schedule(page, flatA, electricity, { frequency: 'bimonthly', due_day: 10, expected_amount: 30_000, active_from: monthKey(-1) });
  await schedule(page, flatA, water, { expected_amount: 10_000 });
  await schedule(page, flatA, gas, { expected_amount: 5_000 });
  await schedule(page, flatA, heating, { active_from: monthKey(1) });
  await spend(page, account, day(0, 1), 'Water', [[10_000, water, flatA]]);

  await openDetail(page, 'Flat A');
  const headers = pageBillsTable(page).getByRole('columnheader');
  const columns = en.pageColumns(monthLabel(0));
  await expect(headers).toHaveCount(columns.length);
  for (const [index, name] of columns.entries()) await expect(headers.nth(index)).toHaveAccessibleName(name);
  await expect.poll(() => pageStatusColumn(page)).toEqual([
    ['Electricity', en.status.none],
    ['Gas', en.status.pending, en.due(dateText(lastDay(0)))],
    ['Heating', en.status.none],
    ['Water', en.status.paid, en.due(dateText(lastDay(0)))],
  ]);

  await previousMonth(page);
  await expect(headers.nth(2)).toHaveAccessibleName(`Status, ${monthLabel(-1)}`);
  await expect.poll(() => pageStatusColumn(page)).toEqual([
    ['Electricity', en.status.missing, en.due(dateText(day(-1, 10)))],
    ['Gas', en.status.none],
    ['Heating', en.status.none],
    ['Water', en.status.none],
  ]);
  await expectBadge(page, 1);

  await archive(page, flatA);
  await openDashboard(page);
  await navigate(page, `/properties/${flatA}`);
  await expect(page.getByRole('heading', { level: 1, name: 'Flat A', exact: true })).toBeVisible();
  await expect(page.getByRole('button', { name: en.add, exact: true })).toHaveCount(0);
  await expect(headers.nth(2)).toHaveAccessibleName(`Status, ${monthLabel(-1)}`);
  await expect.poll(() => pageStatusColumn(page)).toEqual([
    ['Electricity', en.status.missing, en.due(dateText(day(-1, 10)))],
    ['Gas', en.status.none],
    ['Heating', en.status.none],
    ['Water', en.status.none],
  ]);
  await refreshKpi(page, 'en', -1);
  await expect.poll(() => pageStatusColumn(page).then((rows) => rows.length)).toBe(4);
  await expectBadge(page, 0);
  expect((await board(page, monthKey(-1))).rows).toEqual([]);
  await nextMonth(page, 'en', 0);
  await expect.poll(() => pageStatusColumn(page)).toEqual([
    ['Electricity', en.status.none],
    ['Gas', en.status.pending, en.due(dateText(lastDay(0)))],
    ['Heating', en.status.none],
    ['Water', en.status.paid, en.due(dateText(lastDay(0)))],
  ]);
});

test('BOARD-12 skips survive a restart; a 0.0.3 profile without bill_skips is upgraded on open', async ({ app }) => {
  let page = app.page;
  const account = await startEnglish(page);
  const flatA = await createProperty(page, 'Flat A');
  const electricity = await createCategory(page, 'Electricity');
  const water = await createCategory(page, 'Water');
  const power = await schedule(page, flatA, electricity, { active_from: monthKey(-2) });
  await schedule(page, flatA, water, { expected_amount: 10_000, active_from: monthKey(-2) });
  await spend(page, account, day(-2, 5), 'Water', [[10_000, water, flatA]]);
  await spend(page, account, day(0, 1), 'Water high', [[20_000, water, flatA]]);
  expect(await setSkip(page, power, monthKey(-2), true)).toBe('no error');

  await app.restart();
  await openProfileAfterRestart(app);
  page = app.page;
  await openBoard(page);
  await expect(cell(page, 'Electricity', 'Flat A', -2, 'skipped')).toBeVisible();
  await expect(cell(page, 'Electricity', 'Flat A', -1, 'missing')).toBeVisible();

  await app.close();
  let db = new DatabaseSync(profileDatabase(app));
  try {
    expect((db.prepare('PRAGMA user_version').get() as { user_version: number }).user_version).toBe(5);
    expect(db.prepare('SELECT schedule_id, period FROM bill_skips').all()).toEqual([{ schedule_id: power, period: monthKey(-2) }]);
    db.exec('DROP TABLE bill_skips');
    dropDisposalColumns(db);
    db.exec('PRAGMA user_version = 3');
  } finally {
    db.close();
  }

  await app.launch();
  await openProfileAfterRestart(app);
  page = app.page;
  await expectBadge(page, 1);
  await openBoard(page);
  await expect.poll(() => boardCells(page)).toEqual([
    row('Electricity', 'Flat A', ['none', 'none', 'none', 'missing', 'missing', 'pending']),
    row('Water', 'Flat A', ['none', 'none', 'none', 'paid', 'missing', 'unusual']),
  ]);
  await cell(page, 'Water', 'Flat A', -1, 'missing').click();
  await details(page).getByRole('button', { name: en.skip, exact: true }).click();
  await expect(statusToast(page, en.skipped('Water', 'Flat A', monthLabel(-1)))).toBeVisible();
  await expect(cell(page, 'Water', 'Flat A', -1, 'skipped')).toBeVisible();

  await app.close();
  db = new DatabaseSync(profileDatabase(app));
  try {
    expect((db.prepare('PRAGMA user_version').get() as { user_version: number }).user_version).toBe(5);
    expect((db.prepare('SELECT COUNT(*) AS n FROM bill_schedules').get() as { n: number }).n).toBe(2);
    expect(db.prepare('SELECT period FROM bill_skips').all()).toEqual([{ period: monthKey(-1) }]);
  } finally {
    db.close();
  }
});

test('BOARD-13 bills control in Polish: sidebar, dashboard card, board, statuses, legend, details, toasts, empty states and the property page column', async ({ page }) => {
  const account = await startPolish(page);
  await navigate(page, '/bills');
  await expect(page.getByRole('heading', { level: 1, name: pl.title, exact: true })).toBeVisible();
  await expect(page.getByText(pl.empty, { exact: true })).toBeVisible();
  await expect(page.getByRole('link', { name: pl.goProperties, exact: true })).toBeVisible();

  const flat = await createProperty(page, 'Mieszkanie');
  const power = await createCategory(page, 'Prąd');
  const water = await createCategory(page, 'Woda');
  const gas = await createCategory(page, 'Gaz');
  await schedule(page, flat, power, { due_day: 10, active_from: monthKey(-1) });
  await schedule(page, flat, water, { active_from: monthKey(-1) });
  await schedule(page, flat, gas, { expected_amount: 5_000, active_from: monthKey(-1) });
  await spend(page, account, day(-8, 15), 'Woda wcześniej', [[120_000, water, flat]]);
  await spend(page, account, day(-1, 3), 'Woda', [[20_000, water, flat]]);
  await spend(page, account, day(-1, 3), 'Gaz', [[5_000, gas, flat]]);

  await openDashboard(page, 'pl');
  await previousMonth(page, 'pl');
  await expectBadge(page, 2, 'pl');
  await expect(widget(page, 'pl').getByText(pl.widgetHint(monthLabel(-1, 'pl')), { exact: true })).toBeVisible();
  await expect(widget(page, 'pl').getByRole('link', { name: pl.widgetAll, exact: true })).toBeVisible();
  await expect.poll(() => widgetRows(page, 'pl')).toEqual([
    [pl.status.missing, 'Mieszkanie · Prąd', pl.due(dateText(day(-1, 10), 'pl'))],
    [pl.status.unusual, 'Mieszkanie · Woda', pl.due(dateText(lastDay(-1), 'pl'))],
  ]);

  await openBoard(page, 'pl');
  await expect(summary(page, 'pl')).toHaveText(pl.summary(monthLabel(-1, 'pl'), 1, 1, 1, 0));
  await expect(page.getByText(pl.hint, { exact: true })).toBeVisible();
  expect(await filterState(page, 'pl')).toEqual([
    [pl.filters(3, 1, 1)[0], 'true'],
    [pl.filters(3, 1, 1)[1], 'false'],
    [pl.filters(3, 1, 1)[2], 'false'],
  ]);
  await expectColumns(page, -1, 'pl');
  await expect.poll(() => boardRows(page, 'pl')).toEqual([
    ['Gaz', `Mieszkanie · ${pl.rule('monthly', 31)}`, '50 zł'],
    ['Prąd', `Mieszkanie · ${pl.rule('monthly', 10)}`, pl.averageNone],
    ['Woda', `Mieszkanie · ${pl.rule('monthly', 31)}`, '≈ 100 zł'],
  ]);
  await expect.poll(() => boardCells(page, 'pl')).toEqual([
    row('Gaz', 'Mieszkanie', ['none', 'none', 'none', 'none', 'none', 'paid'], -1, 'pl'),
    row('Prąd', 'Mieszkanie', ['none', 'none', 'none', 'none', 'none', 'missing'], -1, 'pl'),
    row('Woda', 'Mieszkanie', ['none', 'none', 'none', 'none', 'none', 'unusual'], -1, 'pl'),
  ]);
  await expect(page.getByRole('list', { name: pl.legend, exact: true }).getByRole('listitem')).toHaveCount(7);

  await chooseProperty(page, 'Mieszkanie', 'pl');
  await expect(filterNote(page)).toHaveText(pl.filterNote('Mieszkanie'));

  await cell(page, 'Woda', 'Mieszkanie', -1, 'unusual', 'pl').click();
  await expect(details(page, 'pl').getByRole('heading', { name: pl.detailsTitle('Woda', 'Mieszkanie', monthLabel(-1, 'pl')), exact: true })).toBeVisible();
  await expect.poll(() => detailFields(page, 'pl')).toEqual([
    [pl.fields.status, pl.status.unusual],
    [pl.fields.due, dateText(lastDay(-1), 'pl')],
    [pl.fields.deadline, dateText(lastDay(-1), 'pl')],
    [pl.fields.paid, '200 zł'],
    [pl.fields.expected, `≈ 100 zł ${pl.averageNote}`],
  ]);
  await cell(page, 'Prąd', 'Mieszkanie', -1, 'missing', 'pl').click();
  await details(page, 'pl').getByRole('button', { name: pl.skip, exact: true }).click();
  await expect(statusToast(page, pl.skipped('Prąd', 'Mieszkanie', monthLabel(-1, 'pl')))).toBeVisible();
  await expect(cell(page, 'Prąd', 'Mieszkanie', -1, 'skipped', 'pl')).toBeVisible();
  await expectBadge(page, 1, 'pl');
  await chooseFilter(page, pl.filters(3, 0, 1)[1], 'pl');
  await expect(page.getByText(pl.emptyFilter, { exact: true })).toBeVisible();
  await chooseFilter(page, pl.filters(3, 0, 1)[0], 'pl');
  await expect(cell(page, 'Prąd', 'Mieszkanie', -1, 'skipped', 'pl')).toHaveAttribute('aria-expanded', 'true');
  await details(page, 'pl').getByRole('button', { name: pl.unskip, exact: true }).click();
  await expect(statusToast(page, pl.unskipped('Prąd', 'Mieszkanie', monthLabel(-1, 'pl')))).toBeVisible();
  await expectBadge(page, 2, 'pl');
  await details(page, 'pl').getByRole('button', { name: pl.close, exact: true }).click();
  await expect(details(page, 'pl')).toBeHidden();

  await nextMonth(page, 'pl', 0);
  await expect(cell(page, 'Gaz', 'Mieszkanie', 0, 'pending', 'pl')).toBeVisible();
  await previousMonth(page, 'pl', -1);
  await previousMonth(page, 'pl', -2);
  await expect(page.getByText(pl.emptyPeriod, { exact: true })).toBeVisible();

  await nextMonth(page, 'pl', -1);
  await openDetail(page, 'Mieszkanie', 'pl');
  await expect(pageBillsTable(page, 'pl').getByRole('columnheader').nth(2)).toHaveAccessibleName(`Stan, ${monthLabel(-1, 'pl')}`);
  await expect.poll(() => pageStatusColumn(page, 'pl')).toEqual([
    ['Gaz', pl.status.paid, pl.due(dateText(lastDay(-1), 'pl'))],
    ['Prąd', pl.status.missing, pl.due(dateText(day(-1, 10), 'pl'))],
    ['Woda', pl.status.unusual, pl.due(dateText(lastDay(-1), 'pl'))],
  ]);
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

test('BOARD-16 a bill paid after the deadline but inside its window is paid late: boundaries, grace into the next month, not counted as an alert (TST-029)', async ({ page }) => {
  const account = await startEnglish(page);
  const flatA = await createProperty(page, 'Flat A');
  const gas = await createCategory(page, 'Gas');
  const water = await createCategory(page, 'Water');
  const heating = await createCategory(page, 'Heating');
  const electricity = await createCategory(page, 'Electricity');
  const internet = await createCategory(page, 'Internet');
  await schedule(page, flatA, gas, { due_day: 10, grace_days: 7, expected_amount: 10_000, active_from: monthKey(-3) });
  await schedule(page, flatA, water, { due_day: 10, grace_days: 0, expected_amount: 10_000, active_from: monthKey(-3) });
  await schedule(page, flatA, heating, { due_day: 28, grace_days: 7, expected_amount: 10_000, active_from: monthKey(-3) });
  await schedule(page, flatA, electricity, { due_day: 10, grace_days: 0, expected_amount: 10_000, active_from: monthKey(-1) });
  await schedule(page, flatA, internet, { expected_amount: 10_000, active_from: monthKey(-1) });
  const heatingDeadline = (offset: number) => addDays(day(offset, 28), 7);
  await spend(page, account, day(-3, 28), 'Gas paid late in its month', [[10_000, gas, flatA]]);
  await spend(page, account, day(-2, 17), 'Gas paid on the deadline', [[10_000, gas, flatA]]);
  await spend(page, account, day(-1, 18), 'Gas paid a day after the deadline', [[10_000, gas, flatA]]);
  await spend(page, account, lastDay(-3), 'Water paid on the last day of the window', [[10_000, water, flatA]]);
  await spend(page, account, day(-1, 1), 'Water paid on the 1st of the next month', [[10_000, water, flatA]]);
  await spend(page, account, day(-2, 3), 'Heating paid within grace in the next month', [[10_000, heating, flatA]]);
  await spend(page, account, heatingDeadline(-2), 'Heating paid on the deadline in the next month', [[10_000, heating, flatA]]);
  await spend(page, account, addDays(heatingDeadline(-2), 1), 'Heating paid a day after the deadline', [[10_000, heating, flatA]]);
  await spend(page, account, day(-1, 20), 'Electricity late and too high', [[20_000, electricity, flatA]]);

  await openDashboard(page);
  await previousMonth(page);
  await expectBadge(page, 2);
  await expect.poll(() => widgetRows(page)).toEqual([
    [en.status.missing, 'Flat A · Internet', en.due(dateText(lastDay(-1)))],
    [en.status.unusual, 'Flat A · Electricity', en.due(dateText(day(-1, 10)))],
  ]);

  await openBoard(page);
  await expect(summary(page)).toHaveText(en.summary(monthLabel(-1), 3, 1, 1, 0));
  await expect.poll(() => boardCells(page)).toEqual([
    row('Electricity', 'Flat A', ['none', 'none', 'none', 'none', 'none', 'unusual'], -1),
    row('Gas', 'Flat A', ['none', 'none', 'none', 'late', 'paid', 'late'], -1),
    row('Heating', 'Flat A', ['none', 'none', 'none', 'paid', 'paid', 'paid'], -1),
    row('Internet', 'Flat A', ['none', 'none', 'none', 'none', 'none', 'missing'], -1),
    row('Water', 'Flat A', ['none', 'none', 'none', 'late', 'missing', 'paid'], -1),
  ]);
  expect(await filterState(page)).toEqual([
    [en.filters(5, 2, 1)[0], 'true'],
    [en.filters(5, 2, 1)[1], 'false'],
    [en.filters(5, 2, 1)[2], 'false'],
  ]);
  const late = cell(page, 'Gas', 'Flat A', -3, 'late');
  await expect(late).toHaveText(en.shortLate);
  await expect(late).toHaveAttribute('title', en.legendLate);
  const legend = page.getByRole('list', { name: en.legend, exact: true });
  await expect(legend.getByRole('listitem')).toHaveCount(7);
  await expect(legend.getByRole('listitem').filter({ hasText: en.legendLate })).toContainText(en.shortLate);

  await late.click();
  await expect(details(page).getByRole('heading', { name: en.detailsTitle('Gas', 'Flat A', monthLabel(-3)), exact: true })).toBeVisible();
  await expect.poll(() => detailFields(page)).toEqual([
    [en.fields.status, en.status.late],
    [en.fields.due, dateText(day(-3, 10))],
    [en.fields.deadline, dateText(day(-3, 17))],
    [en.fields.paid, 'PLN 100'],
    [en.fields.expected, 'PLN 100'],
  ]);
  await expect(details(page).getByRole('button', { name: en.skip, exact: true })).toHaveCount(0);
  await expect(details(page).getByRole('button', { name: en.unskip, exact: true })).toHaveCount(0);

  await chooseFilter(page, en.filters(5, 2, 1)[1]);
  await expect.poll(() => boardRows(page).then((rows) => rows.map((r) => r[0]))).toEqual(['Internet', 'Water']);
  await chooseFilter(page, en.filters(5, 2, 1)[2]);
  await expect.poll(() => boardRows(page).then((rows) => rows.map((r) => r[0]))).toEqual(['Electricity']);
  await chooseFilter(page, en.filters(5, 2, 1)[0]);

  const stored = await board(page, monthKey(-1));
  const cellsOf = (category: string) => stored.rows.find((r) => r.category_name === category)!.cells;
  expect(cellsOf('Gas').slice(3).map((c) => [c.status, c.due_date, c.deadline, c.window_start, c.window_end, c.paid])).toEqual([
    ['late', day(-3, 10), day(-3, 17), day(-3, 1), lastDay(-3), 10_000],
    ['paid', day(-2, 10), day(-2, 17), day(-2, 1), lastDay(-2), 10_000],
    ['late', day(-1, 10), day(-1, 17), day(-1, 1), lastDay(-1), 10_000],
  ]);
  expect(cellsOf('Heating').slice(3).map((c) => [c.status, c.deadline, c.window_start, c.window_end])).toEqual([
    ['paid', heatingDeadline(-3), addDays(heatingDeadline(-4), 1), heatingDeadline(-3)],
    ['paid', heatingDeadline(-2), addDays(heatingDeadline(-3), 1), heatingDeadline(-2)],
    ['paid', heatingDeadline(-1), addDays(heatingDeadline(-2), 1), heatingDeadline(-1)],
  ]);
  expect(cellsOf('Water').slice(3).map((c) => [c.status, c.paid])).toEqual([
    ['late', 10_000],
    ['missing', null],
    ['paid', 10_000],
  ]);

  await openDetail(page, 'Flat A');
  await expect(pageBillsTable(page).getByRole('columnheader').nth(2)).toHaveAccessibleName(`Status, ${monthLabel(-1)}`);
  await expect.poll(() => pageStatusColumn(page).then((rows) => rows.find((r) => r[0] === 'Gas'))).toEqual(['Gas', en.status.late, en.due(dateText(day(-1, 10)))]);
});

test('BOARD-17 paid late in Polish: cell name, short text, tooltip, legend, details and the badge (TST-029)', async ({ page }) => {
  const account = await startPolish(page);
  const flat = await createProperty(page, 'Mieszkanie');
  const gas = await createCategory(page, 'Gaz');
  await schedule(page, flat, gas, { due_day: 10, grace_days: 0, expected_amount: 5_000, active_from: monthKey(-1) });
  await spend(page, account, day(-1, 20), 'Gaz po terminie', [[5_000, gas, flat]]);

  await openDashboard(page, 'pl');
  await previousMonth(page, 'pl');
  await expectBadge(page, 0, 'pl');
  await expect(widget(page, 'pl')).toBeHidden();
  await openBoard(page, 'pl');
  await expect(summary(page, 'pl')).toHaveText(pl.summary(monthLabel(-1, 'pl'), 1, 0, 0, 0));
  const late = cell(page, 'Gaz', 'Mieszkanie', -1, 'late', 'pl');
  await expect(late).toHaveAccessibleName(`Gaz, Mieszkanie, ${monthLabel(-1, 'pl')}: Zapłacone po terminie`);
  await expect(late).toHaveText(pl.shortLate);
  await expect(late).toHaveAttribute('title', pl.legendLate);
  const legend = page.getByRole('list', { name: pl.legend, exact: true });
  await expect(legend.getByRole('listitem')).toHaveCount(7);
  await expect(legend.getByRole('listitem').filter({ hasText: pl.legendLate })).toContainText(pl.shortLate);
  expect(await filterState(page, 'pl')).toEqual([
    [pl.filters(1, 0, 0)[0], 'true'],
    [pl.filters(1, 0, 0)[1], 'false'],
    [pl.filters(1, 0, 0)[2], 'false'],
  ]);
  await late.click();
  await expect.poll(() => detailFields(page, 'pl')).toEqual([
    [pl.fields.status, pl.status.late],
    [pl.fields.due, dateText(day(-1, 10), 'pl')],
    [pl.fields.deadline, dateText(day(-1, 10), 'pl')],
    [pl.fields.paid, '50 zł'],
    [pl.fields.expected, '50 zł'],
  ]);
  await expect(details(page, 'pl').getByRole('button', { name: pl.skip, exact: true })).toHaveCount(0);
});
