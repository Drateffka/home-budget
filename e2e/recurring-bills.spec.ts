import { test, expect } from './fixtures';
import { goTo, isoDate, openProfileAfterRestart, startApp, startWithAccount } from './helpers';
import type { Locator, Page } from '@playwright/test';

type Language = 'en' | 'pl';
type Status = 'paid' | 'late' | 'missing' | 'unusual' | 'pending' | 'skipped' | 'none';
type Frequency = 'monthly' | 'bimonthly' | 'quarterly' | 'yearly';

const texts = {
  en: {
    settings: 'Settings',
    dashboard: 'Dashboard',
    properties: 'Properties',
    month: 'Month',
    toggle: /^Properties/,
    navPattern: /^Bills( \(1 needs attention\)| \(\d+ need attention\))?$/,
    navName: (count: number) => (count === 0 ? 'Bills' : count === 1 ? 'Bills (1 needs attention)' : `Bills (${count} need attention)`),
    title: 'Bills control',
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
    dashboard: 'Panel',
    properties: 'Nieruchomości',
    month: 'Miesiąc',
    toggle: /^Nieruchomości/,
    navPattern: /^Rachunki( \(do sprawdzenia: \d+\))?$/,
    navName: (count: number) => (count === 0 ? 'Rachunki' : `Rachunki (do sprawdzenia: ${count})`),
    title: 'Kontrola rachunków',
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
const pl = texts.pl;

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
  return invoke<number>(page, 'create_category', { kind: 'expense', name, expenseClass: 'operating' });
}

async function createAccount(page: Page, name: string) {
  return invoke<number>(page, 'create_account', {
    input: { name, type: 'current', loan_direction: null, counterparty: null, due_date: null, currency: 'PLN', opening_balance: 0, opening_date: day(-15, 1), notes: '' },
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

async function startPolish(page: Page) {
  await startApp(page, 'Polski');
  const account = await createAccount(page, 'Konto');
  await setModule(page, true, 'pl');
  return account;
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
  await expect(billsLink(page, language)).toHaveAccessibleName(texts[language].navName(count));
}

async function openBoard(page: Page, language: Language = 'en') {
  await billsLink(page, language).click();
  await expect(page.getByRole('heading', { level: 1, name: texts[language].title, exact: true })).toBeVisible();
}

async function openDetail(page: Page, name: string, language: Language = 'en') {
  await goTo(page, texts[language].dashboard);
  await goTo(page, texts[language].properties);
  await expect(page.getByRole('heading', { level: 1, name: texts[language].properties, exact: true })).toBeVisible();
  await page.getByRole('link', { name, exact: true }).click();
  await expect(page.getByRole('heading', { level: 1, name, exact: true })).toBeVisible();
  await expect(page.getByText(new RegExp(`^${texts[language].periodPrefix}`))).toBeVisible();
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

function pageBillRow(page: Page, bill: string, language: Language = 'en') {
  return page
    .getByRole('region', { name: texts[language].pageCard, exact: true })
    .getByRole('table')
    .locator('tbody tr')
    .filter({ has: page.locator('th .line-name', { hasText: new RegExp(`^${bill}$`) }) });
}

function pendingRows(page: Page) {
  return page.locator('section.pending .pending-row');
}

function pendingRow(page: Page, date: string) {
  return pendingRows(page).filter({ has: page.locator('span.num', { hasText: date }) });
}

function settingsRule(page: Page, description: string) {
  return page.locator('.rule').filter({ has: page.locator('.rule-name strong', { hasText: new RegExp(`^${description}$`) }) });
}

function dialogOf(page: Page, language: Language = 'en') {
  return page.getByRole('dialog', { name: texts[language].dialog });
}

async function openQuickAdd(page: Page, language: Language = 'en') {
  await page.getByRole('navigation').getByRole('button', { name: language === 'en' ? /Add/ : /Dodaj/ }).click();
  const dialog = dialogOf(page, language);
  await expect(dialog).toBeVisible();
  return dialog;
}

async function chooseCategory(dialog: Locator, name: string, language: Language = 'en') {
  const chip = dialog.getByRole('button', { name, exact: true });
  const others = dialog.getByLabel(texts[language].others);
  const option = others.locator('option').filter({ hasText: new RegExp(`^${name}$`) });
  await expect(chip.or(option).first()).toBeAttached();
  if (await chip.count()) await chip.click();
  else await others.selectOption({ label: name });
}

function hint(dialog: Locator, language: Language = 'en') {
  return dialog.getByRole('status').filter({ hasText: language === 'en' ? /^Will pay the bill/ : /^Opłaci rachunek/ });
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

test('RBILL-01 Quick add shows the bill hint only for a repeated expense whose property and category (or a split line) match an open bill', async ({ page }) => {
  await startEnglish(page);
  const flatA = await createProperty(page, 'Flat A');
  const flatB = await createProperty(page, 'Flat B');
  const electricity = await createCategory(page, 'Electricity');
  const gas = await createCategory(page, 'Gas');
  const water = await createCategory(page, 'Water');
  await schedule(page, flatA, electricity);
  await schedule(page, flatB, gas, { active_from: monthKey(1) });
  const ended = await schedule(page, flatA, water, { active_from: monthKey(-2) });
  await invoke(page, 'remove_bill_schedule', { id: ended, today });

  const dialog = await openQuickAdd(page);
  await dialog.getByLabel(en.amount).fill('120');
  await chooseCategory(dialog, 'Electricity');
  await dialog.getByRole('combobox', { name: en.property }).selectOption({ label: 'Flat A' });
  await expect(hint(dialog)).toHaveCount(0);

  await dialog.getByLabel(en.repeat).selectOption({ label: 'Every month' });
  await expect(hint(dialog)).toHaveText(en.willPay('Electricity · Flat A'));

  await dialog.getByRole('combobox', { name: en.property }).selectOption({ label: 'Flat B' });
  await expect(hint(dialog)).toHaveCount(0);
  await dialog.getByRole('combobox', { name: en.property }).selectOption({ label: 'No property' });
  await expect(hint(dialog)).toHaveCount(0);
  await dialog.getByRole('combobox', { name: en.property }).selectOption({ label: 'Flat A' });
  await expect(hint(dialog)).toHaveText(en.willPay('Electricity · Flat A'));

  await chooseCategory(dialog, 'Water');
  await expect(hint(dialog)).toHaveCount(0);
  await chooseCategory(dialog, 'Gas');
  await expect(hint(dialog)).toHaveCount(0);
  await dialog.getByRole('combobox', { name: en.property }).selectOption({ label: 'Flat B' });
  await expect(hint(dialog)).toHaveText(en.willPay('Gas · Flat B'));

  await dialog.getByLabel(en.repeat).selectOption({ label: 'Do not repeat' });
  await expect(hint(dialog)).toHaveCount(0);
  await dialog.getByLabel(en.repeat).selectOption({ label: 'Every quarter' });
  await expect(hint(dialog)).toHaveText(en.willPay('Gas · Flat B'));
  await dialog.getByRole('checkbox', { name: /Add automatically/ }).check();
  await expect(hint(dialog)).toHaveText(en.willPay('Gas · Flat B'));

  await dialog.getByRole('tab', { name: 'Income' }).click();
  await expect(hint(dialog)).toHaveCount(0);
  await dialog.getByRole('tab', { name: 'Expense' }).click();
  await chooseCategory(dialog, 'Electricity');
  await dialog.getByRole('combobox', { name: en.property }).selectOption({ label: 'Flat A' });
  await expect(hint(dialog)).toHaveText(en.willPay('Electricity · Flat A'));

  await dialog.getByRole('button', { name: en.split }).click();
  await expect(dialog.getByRole('combobox', { name: en.lineProperty(1), exact: true })).toBeVisible();
  await expect(hint(dialog)).toHaveText(en.willPay('Electricity · Flat A'));
  await dialog.getByLabel(en.lineCategory(1), { exact: true }).selectOption({ label: 'Water' });
  await expect(hint(dialog)).toHaveCount(0);
  await dialog.getByLabel(en.lineAmount(1), { exact: true }).fill('70');
  await dialog.getByLabel(en.lineCategory(2), { exact: true }).selectOption({ label: 'Electricity' });
  await dialog.getByRole('combobox', { name: en.lineProperty(2), exact: true }).selectOption({ label: 'Flat A' });
  await expect(hint(dialog)).toHaveText(en.willPay('Electricity · Flat A'));
  await dialog.getByRole('combobox', { name: en.lineProperty(2), exact: true }).selectOption({ label: 'Flat B' });
  await expect(hint(dialog)).toHaveCount(0);
  await dialog.getByLabel(en.lineCategory(2), { exact: true }).selectOption({ label: 'Gas' });
  await expect(hint(dialog)).toHaveText(en.willPay('Gas · Flat B'));
  await dialog.getByLabel(en.repeat).selectOption({ label: 'Do not repeat' });
  await expect(hint(dialog)).toHaveCount(0);
});

test('RBILL-02 a confirm-type rule created in Quick add is linked: property page, Month "To confirm" row and Settings list; other properties are not; module off hides the Month and Settings lines', async ({ page }) => {
  const account = await startEnglish(page);
  const flatA = await createProperty(page, 'Flat A');
  const flatB = await createProperty(page, 'Flat B');
  const electricity = await createCategory(page, 'Electricity');
  await schedule(page, flatA, electricity, { expected_amount: 12_000, active_from: monthKey(-1) });

  const dialog = await openQuickAdd(page);
  await dialog.getByLabel(en.amount).fill('120');
  await chooseCategory(dialog, 'Electricity');
  await dialog.getByLabel(en.date).fill(day(-1, 1));
  await dialog.getByLabel(en.description).fill('Power');
  await dialog.getByRole('combobox', { name: en.property }).selectOption({ label: 'Flat A' });
  await dialog.getByLabel(en.repeat).selectOption({ label: 'Every month' });
  await expect(hint(dialog)).toHaveText(en.willPay('Electricity · Flat A'));
  await dialog.getByRole('button', { name: en.save, exact: true }).click();
  await expect(dialog).toBeHidden();

  await recurring(page, account, day(-1, 1), 'Power B', [[5_000, electricity, flatB]]);
  await recurring(page, account, day(-1, 1), '', [[3_000, electricity, flatA]]);

  await openDetail(page, 'Flat A');
  await expect(pageBillRow(page, 'Electricity').locator('th')).toContainText(en.paidBy('Power, Electricity'));

  await openMonth(page);
  await expect(pendingRows(page)).toHaveCount(3);
  const power = pendingRows(page).filter({ has: page.locator('strong', { hasText: /^Power$/ }) });
  await expect(power).toContainText(day(0, 1));
  await expect(power).toContainText(en.paysBill('Electricity · Flat A'));
  const powerB = pendingRows(page).filter({ has: page.locator('strong', { hasText: /^Power B$/ }) });
  await expect(powerB).toBeVisible();
  await expect(powerB).not.toContainText(en.paysBill(''));
  await expect(pendingRows(page).filter({ has: page.locator('strong', { hasText: /^Electricity$/ }) })).toContainText(en.paysBill('Electricity · Flat A'));

  await goTo(page, en.settings);
  await expect(settingsRule(page, 'Power')).toContainText(en.paysBill('Electricity · Flat A'));
  await expect(settingsRule(page, 'Power')).toContainText(en.nextDate(day(0, 1)));
  await expect(settingsRule(page, 'Power B')).toBeVisible();
  await expect(settingsRule(page, 'Power B')).not.toContainText(en.paysBill(''));

  await setModule(page, false);
  await expect(settingsRule(page, 'Power')).toBeVisible();
  await expect(settingsRule(page, 'Power')).not.toContainText(en.paysBill(''));
  await openMonth(page);
  await expect(pendingRows(page)).toHaveCount(3);
  await expect(power).toBeVisible();
  await expect(power).not.toContainText(en.paysBill(''));
});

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

test('RBILL-05 skipping an occurrence adds nothing: the period stays missing or not yet due and no payment is offered', async ({ page }) => {
  const account = await startEnglish(page);
  const flatA = await createProperty(page, 'Flat A');
  const electricity = await createCategory(page, 'Electricity');
  await schedule(page, flatA, electricity, { expected_amount: 12_000, active_from: monthKey(-2) });
  await recurring(page, account, day(-2, 1), 'Power', [[12_000, electricity, flatA]]);

  await openMonth(page);
  await expect(pendingRows(page)).toHaveCount(2);
  await pendingRow(page, day(-1, 1)).getByRole('button', { name: en.skip, exact: true }).click();
  await expect(pendingRows(page)).toHaveCount(1);
  await pendingRow(page, day(0, 1)).getByRole('button', { name: en.skip, exact: true }).click();
  await expect(pendingRows(page)).toHaveCount(0);

  await refreshKpi(page);
  await openBoard(page);
  await cell(page, 'Electricity', 'Flat A', -1, 'missing').click();
  await expectNoRecurringOffer(page);
  await cell(page, 'Electricity', 'Flat A', 0, 'pending').click();
  await expectNoRecurringOffer(page);
  await previousMonth(page);
  await expectBadge(page, 1);
  expect((await transactionsOn(page, monthKey(-1))).filter((t) => t.description === 'Power')).toEqual([]);
  expect((await transactionsOn(page, monthKey(0))).filter((t) => t.description === 'Power')).toEqual([]);
});

test('RBILL-06 an automatic rule is not offered on the board; it pays the bill on its own when the app opens', async ({ app }) => {
  let page = app.page;
  const account = await startEnglish(page);
  const flatA = await createProperty(page, 'Flat A');
  const phone = await createCategory(page, 'Phone');
  await schedule(page, flatA, phone, { expected_amount: 4_000, active_from: monthKey(-2) });
  await recurring(page, account, day(-2, 1), 'Phone line', [[4_000, phone, flatA]], true);

  await openMonth(page);
  await expect(pendingRows(page)).toHaveCount(0);
  await refreshKpi(page);
  await openBoard(page);
  await cell(page, 'Phone', 'Flat A', -1, 'missing').click();
  await expectNoRecurringOffer(page);
  await cell(page, 'Phone', 'Flat A', 0, 'pending').click();
  await expectNoRecurringOffer(page);
  await openDetail(page, 'Flat A');
  await expect(pageBillRow(page, 'Phone').locator('th')).toContainText(en.paidBy('Phone line'));

  await app.restart();
  await openProfileAfterRestart(app);
  page = app.page;
  await openBoard(page);
  await expect(cell(page, 'Phone', 'Flat A', -1, 'paid')).toBeVisible();
  await expect(cell(page, 'Phone', 'Flat A', 0, 'paid')).toBeVisible();
  await previousMonth(page);
  await expectBadge(page, 0);
  const cells = await boardCellsOf(page, 'Phone');
  expect(cells.slice(3).map((c) => [c.status, c.paid])).toEqual([
    ['paid', 4_000],
    ['paid', 4_000],
    ['paid', 4_000],
  ]);
});

test('RBILL-07 an ended rule is not listed on the property page and offers no payment; Settings shows it as ended without "Pays the bill"', async ({ page }) => {
  const account = await startEnglish(page);
  const flatA = await createProperty(page, 'Flat A');
  const electricity = await createCategory(page, 'Electricity');
  await schedule(page, flatA, electricity, { expected_amount: 12_000, active_from: monthKey(-2) });
  const ended = await recurring(page, account, day(-2, 1), 'Old power', [[12_000, electricity, flatA]]);
  await recurring(page, account, day(-2, 1), 'Power', [[12_000, electricity, flatA]]);
  await invoke(page, 'update_recurring', { id: ended, autoConfirm: false, endDate: day(-2, 1) });

  await openDetail(page, 'Flat A');
  await expect(pageBillRow(page, 'Electricity').locator('th')).toContainText(en.paidBy('Power'));
  await expect(pageBillRow(page, 'Electricity').locator('th')).not.toContainText('Old power');

  await openMonth(page);
  await expect(pendingRows(page)).toHaveCount(2);
  await expect(pendingRows(page).filter({ hasText: 'Old power' })).toHaveCount(0);

  await goTo(page, en.settings);
  await expect(settingsRule(page, 'Old power')).toContainText(en.ended);
  await expect(settingsRule(page, 'Old power')).not.toContainText(en.paysBill(''));
  await expect(settingsRule(page, 'Power')).toContainText(en.paysBill('Electricity · Flat A'));

  const power = (await invoke<{ id: number; description: string }[]>(page, 'list_recurring')).find((r) => r.description === 'Power')!.id;
  await invoke(page, 'update_recurring', { id: power, autoConfirm: false, endDate: day(-2, 1) });
  await openDetail(page, 'Flat A');
  await expect(pageBillRow(page, 'Electricity')).toBeVisible();
  await expect(pageBillRow(page, 'Electricity').locator('th')).not.toContainText(en.paidBy(''));
  await goTo(page, en.settings);
  await expect(settingsRule(page, 'Power')).toContainText(en.ended);
  await expect(settingsRule(page, 'Power')).not.toContainText(en.paysBill(''));
  await expect(settingsRule(page, 'Old power')).not.toContainText(en.paysBill(''));

  await refreshKpi(page);
  await openBoard(page);
  await cell(page, 'Electricity', 'Flat A', -1, 'missing').click();
  await expectNoRecurringOffer(page);
  await cell(page, 'Electricity', 'Flat A', 0, 'pending').click();
  await expectNoRecurringOffer(page);
  await openMonth(page);
  await expect(pendingRows(page)).toHaveCount(0);
});

test('RBILL-08 an ended bill schedule is not linked: no Quick add hint, no "Pays the bill" line and no payment offered on its earlier periods', async ({ page }) => {
  const account = await startEnglish(page);
  const flatA = await createProperty(page, 'Flat A');
  const electricity = await createCategory(page, 'Electricity');
  const bill = await schedule(page, flatA, electricity, { expected_amount: 12_000, active_from: monthKey(-3) });
  await recurring(page, account, day(-3, 1), 'Power', [[12_000, electricity, flatA]]);
  const removed = await invoke<{ ended: string | null }>(page, 'remove_bill_schedule', { id: bill, today });
  expect(removed.ended).toBe(today);

  const dialog = await openQuickAdd(page);
  await dialog.getByLabel(en.amount).fill('120');
  await chooseCategory(dialog, 'Electricity');
  await dialog.getByRole('combobox', { name: en.property }).selectOption({ label: 'Flat A' });
  await dialog.getByLabel(en.repeat).selectOption({ label: 'Every month' });
  await expect(dialog.getByLabel(en.repeat)).toHaveValue('monthly.1');
  await expect(hint(dialog)).toHaveCount(0);
  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();

  await openMonth(page);
  await expect(pendingRows(page)).toHaveCount(3);
  for (const offset of [-2, -1, 0]) await expect(pendingRow(page, day(offset, 1))).not.toContainText(en.paysBill(''));
  await goTo(page, en.settings);
  await expect(settingsRule(page, 'Power')).toBeVisible();
  await expect(settingsRule(page, 'Power')).not.toContainText(en.paysBill(''));

  await refreshKpi(page);
  await openBoard(page);
  await cell(page, 'Electricity', 'Flat A', -2, 'missing').click();
  await expectNoRecurringOffer(page);
  const cells = await boardCellsOf(page, 'Electricity');
  expect(cells.map((c) => c.recurring)).toEqual([null, null, null, null, null, null]);

  await schedule(page, flatA, electricity, { expected_amount: 12_000, active_from: monthKey(1) });
  await goTo(page, en.dashboard);
  await goTo(page, en.settings);
  await expect(settingsRule(page, 'Power')).toContainText(en.paysBill('Electricity · Flat A'));
});

test('RBILL-09 an occurrence after the deadline is offered for its own month and pays it late; one inside the grace days of the next month counts for the previous period (TST-029)', async ({ page }) => {
  const account = await startEnglish(page);
  const flatA = await createProperty(page, 'Flat A');
  const gas = await createCategory(page, 'Gas');
  const heating = await createCategory(page, 'Heating');
  await schedule(page, flatA, gas, { due_day: 10, grace_days: 0, expected_amount: 8_000, active_from: monthKey(-3) });
  await schedule(page, flatA, heating, { due_day: 28, grace_days: 7, expected_amount: 5_000, active_from: monthKey(-3) });
  await recurring(page, account, day(-4, 20), 'Gas bill', [[8_000, gas, flatA]]);
  await recurring(page, account, day(-3, 3), 'Heating bill', [[5_000, heating, flatA]]);

  let cells = await boardCellsOf(page, 'Gas');
  expect(cells.slice(0, 5).map((c) => [c.status, c.paid, c.recurring?.date ?? null])).toEqual([
    ['none', null, null],
    ['none', null, null],
    ['missing', null, day(-3, 20)],
    ['missing', null, day(-2, 20)],
    ['missing', null, day(-1, 20)],
  ]);
  const heatingCells = await boardCellsOf(page, 'Heating');
  expect(heatingCells.slice(2, 4).map((c) => [c.status, c.paid, c.recurring?.date ?? null])).toEqual([
    ['missing', null, day(-2, 3)],
    ['missing', null, day(-1, 3)],
  ]);

  await refreshKpi(page);
  await openBoard(page);
  await cell(page, 'Gas', 'Flat A', -2, 'missing').click();
  await expect.poll(() => recurringField(page)).toBe(`Gas bill, ${dateText(day(-2, 20))}`);
  await confirmButton(page, day(-2, 20)).click();
  await expect(statusToast(page, en.confirmed('Gas', 'Flat A', monthLabel(-2)))).toBeVisible();
  await expect(cell(page, 'Gas', 'Flat A', -2, 'late')).toBeVisible();
  await expect(cell(page, 'Gas', 'Flat A', -3, 'missing')).toBeVisible();
  await expect(cell(page, 'Gas', 'Flat A', -1, 'missing')).toBeVisible();

  await openMonth(page);
  await pendingRow(page, day(-1, 20)).getByRole('button', { name: en.add, exact: true }).click();
  await expect(pendingRow(page, day(-1, 20))).toHaveCount(0);

  cells = await boardCellsOf(page, 'Gas');
  expect(cells.slice(2, 5).map((c) => [c.status, c.paid, c.recurring?.date ?? null])).toEqual([
    ['missing', null, day(-3, 20)],
    ['late', 8_000, null],
    ['late', 8_000, null],
  ]);
});

test('RBILL-10 Polish: Quick add hint, property page, Month row, Settings, board details, button and toast', async ({ page }) => {
  await startPolish(page);
  const home = await createProperty(page, 'Mieszkanie');
  const power = await createCategory(page, 'Prąd');
  await schedule(page, home, power, { expected_amount: 12_000, active_from: monthKey(-2) });

  const dialog = await openQuickAdd(page, 'pl');
  await dialog.getByLabel(pl.amount).fill('120');
  await chooseCategory(dialog, 'Prąd', 'pl');
  await dialog.getByLabel(pl.date).fill(day(-2, 1));
  await dialog.getByLabel(pl.description).fill('Prąd stały');
  await dialog.getByRole('combobox', { name: pl.property }).selectOption({ label: 'Mieszkanie' });
  await dialog.getByLabel(pl.repeat).selectOption({ label: 'Co miesiąc' });
  await expect(hint(dialog, 'pl')).toHaveText(pl.willPay('Prąd · Mieszkanie'));
  await dialog.getByRole('button', { name: pl.save, exact: true }).click();
  await expect(dialog).toBeHidden();

  await openDetail(page, 'Mieszkanie', 'pl');
  await expect(pageBillRow(page, 'Prąd', 'pl').locator('th')).toContainText(pl.paidBy('Prąd stały'));

  await openMonth(page, 'pl');
  await expect(pendingRow(page, day(-1, 1))).toContainText(pl.paysBill('Prąd · Mieszkanie'));
  await goTo(page, pl.settings);
  await expect(settingsRule(page, 'Prąd stały')).toContainText(pl.paysBill('Prąd · Mieszkanie'));

  await refreshKpi(page, 'pl');
  await openBoard(page, 'pl');
  await cell(page, 'Prąd', 'Mieszkanie', -1, 'missing', 'pl').click();
  await expect.poll(() => recurringField(page, 'pl')).toBe(`Prąd stały, ${dateText(day(-1, 1), 'pl')}`);
  await confirmButton(page, day(-1, 1), 'pl').click();
  await expect(statusToast(page, pl.confirmed('Prąd', 'Mieszkanie', monthLabel(-1, 'pl')))).toBeVisible();
  await expect(cell(page, 'Prąd', 'Mieszkanie', -1, 'paid', 'pl')).toBeVisible();
});

test('RBILL-11 at 960x640 the Quick add hint in split mode and the board details with the payment button fit without horizontal scroll', async ({ page }) => {
  const account = await startEnglish(page);
  const longProperty = 'Apartment building on the long riverside avenue number twelve';
  const longCategory = 'Electricity for the common areas and the lift';
  const flat = await createProperty(page, longProperty);
  const category = await createCategory(page, longCategory);
  await schedule(page, flat, category, { expected_amount: 999_999_999, active_from: monthKey(-2) });
  await recurring(page, account, day(-2, 1), 'Monthly electricity for the common areas of the building', [[999_999_999, category, flat]]);
  await page.setViewportSize({ width: 960, height: 640 });

  const dialog = await openQuickAdd(page);
  await dialog.getByLabel(en.amount).fill('100');
  await chooseCategory(dialog, 'Bills');
  await dialog.getByLabel(en.repeat).selectOption({ label: 'Every month' });
  await dialog.getByRole('button', { name: en.split }).click();
  await dialog.getByLabel(en.lineAmount(1), { exact: true }).fill('40');
  await dialog.getByLabel(en.lineCategory(2), { exact: true }).selectOption({ label: longCategory });
  await dialog.getByRole('combobox', { name: en.lineProperty(2), exact: true }).selectOption({ label: longProperty });
  await expect(hint(dialog)).toHaveText(en.willPay(`${longCategory} · ${longProperty}`));
  await hint(dialog).scrollIntoViewIfNeeded();
  await expectNoPageOverflow(page);
  expect(await dialog.evaluate((element) => element.scrollWidth - element.clientWidth)).toBeLessThanOrEqual(0);
  await expectInsideWidth(page, hint(dialog));
  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();

  await refreshKpi(page);
  await openBoard(page);
  const target = cell(page, longCategory, longProperty, -1, 'missing');
  await target.scrollIntoViewIfNeeded();
  await target.click();
  await expect.poll(() => recurringField(page)).toBe(`Monthly electricity for the common areas of the building, ${dateText(day(-1, 1))}`);
  await expectNoPageOverflow(page);
  expect(await details(page).evaluate((element) => element.scrollWidth - element.clientWidth)).toBeLessThanOrEqual(0);
  await confirmButton(page, day(-1, 1)).scrollIntoViewIfNeeded();
  await expectInsideWidth(page, confirmButton(page, day(-1, 1)));
  await expectInsideWidth(page, details(page).locator('dl > div').filter({ hasText: en.recurringTerm }));
});
