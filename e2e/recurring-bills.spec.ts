import { test, expect } from './fixtures';
import { goTo, isoDate, periodSelect, startWithAccount } from './helpers';
import type { Page } from '@playwright/test';

type Language = 'en' | 'pl';
type Status = 'paid' | 'late' | 'missing' | 'unusual' | 'pending' | 'skipped' | 'none';
type Frequency = 'monthly' | 'bimonthly' | 'quarterly' | 'yearly';

const texts = {
  en: {
    settings: 'Settings',
    dashboard: 'Summary',
    properties: 'Properties',
    month: 'Transactions',
    toggle: /^Properties/,
    navPattern: /^Properties( \(1 needs attention\)| \(\d+ need attention\))?$/,
    navName: (count: number) => (count === 0 ? 'Properties' : count === 1 ? 'Properties (1 needs attention)' : `Properties (${count} need attention)`),
    title: 'Properties',
    tabs: 'Property views',
    billsTab: 'Bills',
    table: 'Bills over the last 6 months',
    status: { paid: 'Paid', late: 'Paid late', missing: 'Missing', unusual: 'Unusual amount', pending: 'Not yet due', skipped: 'Not applicable', none: 'Not due this month' } as Record<Status, string>,
    details: 'Details',
    recurringTerm: 'Recurring payment',
    confirm: (date: string) => `Confirm the payment of ${date}`,
    confirmed: (bill: string, property: string, month: string) => `Payment added: ${bill} · ${property}, ${month}.`,
    paidBy: (names: string) => `Recurring payment: ${names}`,
    paysBill: (bills: string) => `Pays the bill: ${bills}`,
    willPay: (bills: string) => `Will pay the bill: ${bills}. Each confirmed payment marks it as paid.`,
    pageCard: 'Bills',
    periodPrefix: 'Period: ',
    add: 'Add',
    skip: 'Skip',
    nextDate: (date: string) => `Next: ${date}`,
    ended: 'ended',
    prev: 'Previous month',
    next: 'Next month',
    amount: 'Amount',
    date: 'Date',
    description: 'Description',
    repeat: 'Repeat',
    property: /^Property/,
    lineCategory: (n: number) => `Line ${n} category`,
    lineProperty: (n: number) => `Line ${n} property`,
    lineAmount: (n: number) => `Line ${n} amount`,
    split: 'Split into lines',
    others: 'Other categories',
    save: 'Save',
    dialog: /New transaction|Edit transaction/,
    months: ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December'],
  },
  pl: {
    settings: 'Ustawienia',
    dashboard: 'Podsumowanie',
    properties: 'Nieruchomości',
    month: 'Transakcje',
    toggle: /^Nieruchomości/,
    navPattern: /^Nieruchomości( \(do sprawdzenia: \d+\))?$/,
    navName: (count: number) => (count === 0 ? 'Nieruchomości' : `Nieruchomości (do sprawdzenia: ${count})`),
    title: 'Nieruchomości',
    tabs: 'Widoki nieruchomości',
    billsTab: 'Rachunki',
    table: 'Rachunki z ostatnich 6 miesięcy',
    status: { paid: 'Zapłacone', late: 'Zapłacone po terminie', missing: 'Brakuje', unusual: 'Nietypowa kwota', pending: 'Przed terminem', skipped: 'Nie dotyczy', none: 'Brak terminu w tym miesiącu' } as Record<Status, string>,
    details: 'Szczegóły',
    recurringTerm: 'Płatność cykliczna',
    confirm: (date: string) => `Potwierdź płatność z ${date}`,
    confirmed: (bill: string, property: string, month: string) => `Dodano płatność: ${bill} · ${property}, ${month}.`,
    paidBy: (names: string) => `Płatność cykliczna: ${names}`,
    paysBill: (bills: string) => `Opłaca rachunek: ${bills}`,
    willPay: (bills: string) => `Opłaci rachunek: ${bills}. Każda potwierdzona płatność oznaczy go jako zapłacony.`,
    pageCard: 'Rachunki',
    periodPrefix: 'Okres: ',
    add: 'Dodaj',
    skip: 'Pomiń',
    nextDate: (date: string) => `Następna: ${date}`,
    ended: 'zakończona',
    prev: 'Poprzedni miesiąc',
    next: 'Następny miesiąc',
    amount: 'Kwota',
    date: 'Data',
    description: 'Opis',
    repeat: 'Powtarzaj',
    property: /^Nieruchomość(?! pozycji)/,
    lineCategory: (n: number) => `Kategoria pozycji ${n}`,
    lineProperty: (n: number) => `Nieruchomość pozycji ${n}`,
    lineAmount: (n: number) => `Kwota pozycji ${n}`,
    split: 'Podziel na pozycje',
    others: 'Pozostałe kategorie',
    save: 'Zapisz',
    dialog: /Nowa transakcja|Edytuj transakcję/,
    months: ['Styczeń', 'Luty', 'Marzec', 'Kwiecień', 'Maj', 'Czerwiec', 'Lipiec', 'Sierpień', 'Wrzesień', 'Październik', 'Listopad', 'Grudzień'],
  },
};

const en = texts.en;
type Invoke = { __TAURI_INTERNALS__: { invoke: (cmd: string, args: unknown) => Promise<unknown> } };

async function invoke<T>(page: Page, command: string, args: Record<string, unknown> = {}): Promise<T> {
  return page.evaluate(({ command, args }) => (window as unknown as Invoke).__TAURI_INTERNALS__.invoke(command, args), { command, args }) as Promise<T>;
}

const now = new Date();
const today = isoDate(now);

function day(monthOffset: number, dayOfMonth: number) {
  return isoDate(new Date(now.getFullYear(), now.getMonth() + monthOffset, dayOfMonth));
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
  const categories = await invoke<{ id: number; name: string; scope: string; expense_class: string | null }[]>(page, 'list_categories');
  const seeded = categories.find((c) => c.scope === 'property' && c.name === name && c.expense_class === 'operating');
  return seeded?.id ?? invoke<number>(page, 'create_category', { kind: 'expense', name, expenseClass: 'operating', scope: 'property' });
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

async function recurring(page: Page, account: number, date: string, description: string, lines: Line[], autoConfirm = false) {
  const transactionId = await spend(page, account, date, description, lines);
  return invoke<number>(page, 'create_recurring', { transactionId, frequency: 'monthly', interval: 1, autoConfirm });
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
  paid: number | null;
  recurring: { rule_id: number; date: string; description: string } | null;
}

interface Board {
  rows: { schedule_id: number; asset_name: string; category_name: string; cells: BoardCell[] }[];
}

async function boardCellsOf(page: Page, category: string, month = monthKey(0)) {
  const result = await invoke<Board>(page, 'bills_board', { month, periods: 6, today });
  return result.rows.find((r) => r.category_name === category)!.cells;
}

interface Transaction {
  id: number;
  date: string;
  description: string;
  amount: number;
}

async function transactionsOn(page: Page, month: string) {
  return invoke<Transaction[]>(page, 'list_transactions', { month, assetId: null });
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
  return periodSelect(page).locator('option:checked');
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
  await expect(billsLink(page, language)).toHaveAccessibleName(texts[language].navName(count));
}

async function openBoard(page: Page, language: Language = 'en') {
  await billsLink(page, language).click();
  await page.getByRole('group', { name: texts[language].tabs, exact: true }).getByRole('link', { name: new RegExp(`^${texts[language].billsTab}\\b`) }).click();
  await expect(page).toHaveURL(/\/properties\/bills$/);
  await expect(page.getByRole('heading', { level: 1, name: texts[language].title, exact: true })).toBeVisible();
}

async function openMonth(page: Page, language: Language = 'en') {
  await goTo(page, texts[language].month);
  await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
}

function boardTable(page: Page, language: Language = 'en') {
  return page.getByRole('table', { name: texts[language].table, exact: true });
}

function cellName(bill: string, property: string, offset: number, status: Status, language: Language = 'en') {
  return `${bill}, ${property}, ${monthLabel(offset, language)}: ${texts[language].status[status]}`;
}

function cell(page: Page, bill: string, property: string, offset: number, status: Status, language: Language = 'en') {
  return boardTable(page, language).getByRole('button', { name: cellName(bill, property, offset, status, language), exact: true });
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

async function recurringField(page: Page, language: Language = 'en') {
  return (await detailFields(page, language)).find(([term]) => term === texts[language].recurringTerm)?.[1] ?? null;
}

function confirmButton(page: Page, date: string, language: Language = 'en') {
  return details(page, language).getByRole('button', { name: texts[language].confirm(dateText(date, language)), exact: true });
}

async function expectNoRecurringOffer(page: Page, language: Language = 'en') {
  await expect(details(page, language)).toBeVisible();
  await expect.poll(() => detailFields(page, language).then((fields) => fields.length)).toBeGreaterThan(0);
  expect(await recurringField(page, language)).toBeNull();
  await expect(details(page, language).getByRole('button', { name: new RegExp(`^${language === 'en' ? 'Confirm the payment of' : 'Potwierdź płatność z'}`) })).toHaveCount(0);
}

function statusToast(page: Page, text: string) {
  return page.getByRole('status').filter({ hasText: text });
}

function pendingRows(page: Page) {
  return page.locator('section.pending .pending-row');
}

function pendingRow(page: Page, date: string) {
  return pendingRows(page).filter({ has: page.locator('span.num', { hasText: date }) });
}

test('RBILL-03 confirming the occurrence in the Month view marks the period paid on the board and lowers the badge', async ({ page }) => {
  const account = await startEnglish(page);
  const flatA = await createProperty(page, 'Flat A');
  const electricity = await createCategory(page, 'Electricity');
  await schedule(page, flatA, electricity, { expected_amount: 12_000, active_from: monthKey(-2) });
  await recurring(page, account, day(-2, 1), 'Power', [[12_000, electricity, flatA]]);

  await refreshKpi(page);
  await previousMonth(page);
  await expectBadge(page, 1);
  await openBoard(page);
  await expect(cell(page, 'Electricity', 'Flat A', -2, 'paid')).toBeVisible();
  await expect(cell(page, 'Electricity', 'Flat A', -1, 'missing')).toBeVisible();

  await openMonth(page);
  await expect(pendingRows(page)).toHaveCount(2);
  await pendingRow(page, day(-1, 1)).getByRole('button', { name: en.add, exact: true }).click();
  await expect(pendingRows(page)).toHaveCount(1);
  await expectBadge(page, 0);

  await openBoard(page);
  await expect(cell(page, 'Electricity', 'Flat A', -1, 'paid')).toBeVisible();
  await nextMonth(page, 'en', 0);
  await expect(cell(page, 'Electricity', 'Flat A', -1, 'paid')).toBeVisible();
  await expect(cell(page, 'Electricity', 'Flat A', 0, 'pending')).toBeVisible();
  const cells = await boardCellsOf(page, 'Electricity');
  expect(cells[4]).toMatchObject({ status: 'paid', paid: 12_000, recurring: null });

  await openMonth(page);
  await pendingRow(page, day(0, 1)).getByRole('button', { name: en.add, exact: true }).click();
  await expect(pendingRows(page)).toHaveCount(0);
  await openBoard(page);
  await expect(cell(page, 'Electricity', 'Flat A', 0, 'paid')).toBeVisible();
});

test('RBILL-04 the board details offer "Confirm the payment of <date>" for a missing or not yet due period; it adds the payment, shows the toast and the period turns paid', async ({ page }) => {
  const account = await startEnglish(page);
  const flatA = await createProperty(page, 'Flat A');
  const electricity = await createCategory(page, 'Electricity');
  await schedule(page, flatA, electricity, { expected_amount: 12_000, active_from: monthKey(-3) });
  const rule = await recurring(page, account, day(-3, 1), 'Power', [[12_000, electricity, flatA]]);

  await refreshKpi(page);
  await openBoard(page);
  await cell(page, 'Electricity', 'Flat A', -3, 'paid').click();
  await expectNoRecurringOffer(page);

  await cell(page, 'Electricity', 'Flat A', -2, 'missing').click();
  await expect.poll(() => recurringField(page)).toBe(`Power, ${dateText(day(-2, 1))}`);
  await expect(confirmButton(page, day(-2, 1))).toBeVisible();
  await confirmButton(page, day(-2, 1)).click();
  await expect(statusToast(page, en.confirmed('Electricity', 'Flat A', monthLabel(-2)))).toBeVisible();
  await expect(cell(page, 'Electricity', 'Flat A', -2, 'paid')).toBeVisible();
  const created = (await transactionsOn(page, monthKey(-2))).filter((t) => t.description === 'Power');
  expect(created.map((t) => [t.date, t.amount])).toEqual([[day(-2, 1), 12_000]]);

  await cell(page, 'Electricity', 'Flat A', -1, 'missing').click();
  await expect.poll(() => recurringField(page)).toBe(`Power, ${dateText(day(-1, 1))}`);
  await cell(page, 'Electricity', 'Flat A', 0, 'pending').click();
  await expect.poll(() => recurringField(page)).toBe(`Power, ${dateText(day(0, 1))}`);
  await confirmButton(page, day(0, 1)).click();
  await expect(statusToast(page, en.confirmed('Electricity', 'Flat A', monthLabel(0)))).toBeVisible();
  await expect(cell(page, 'Electricity', 'Flat A', 0, 'paid')).toBeVisible();
  await expect(cell(page, 'Electricity', 'Flat A', -1, 'missing')).toBeVisible();

  const cells = await boardCellsOf(page, 'Electricity');
  expect(cells.slice(2).map((c) => c.status)).toEqual(['paid', 'paid', 'missing', 'paid']);
  expect(cells[4].recurring).toEqual({ rule_id: rule, date: day(-1, 1), description: 'Power' });

  await openMonth(page);
  await expect(pendingRows(page)).toHaveCount(1);
  await expect(pendingRow(page, day(-1, 1))).toBeVisible();
});
