import { test, expect } from './fixtures';
import { acceptConfirm, cancelConfirm, goTo, isoDate, openProfileAfterRestart, startWithAccount } from './helpers';
import type { Locator, Page } from '@playwright/test';

type Language = 'en' | 'pl';
type Frequency = 'monthly' | 'bimonthly' | 'quarterly' | 'yearly';

const texts = {
  en: {
    nav: 'Properties',
    dashboard: 'Dashboard',
    settings: 'Settings',
    toggle: /^Properties/,
    periodPrefix: 'Period: ',
    title: 'Bills',
    hint: 'Bills you expect for this property, amounts in PLN.',
    empty: 'No expected bills yet. Add a bill that comes regularly, e.g. electricity every month.',
    add: 'Expect this bill',
    newTitle: 'Expect this bill',
    editTitle: 'Edit bill',
    columns: ['Bill', 'Expected amount', 'Status', 'Actions'],
    category: 'Category',
    grace: 'Grace days',
    graceHint: 'How many days after the due day to wait before the bill counts as missing.',
    frequency: 'How often',
    frequencies: { monthly: 'monthly', bimonthly: 'every 2 months', quarterly: 'quarterly', yearly: 'yearly' } as Record<Frequency, string>,
    dueDay: 'Due day (day of month)',
    start: 'First period',
    datesHint: 'In shorter months the bill is due on the last day of the month. Later periods count from the first one, e.g. every 2 months from January: January, March, May…',
    amountGroup: 'Expected amount',
    average: (amount: string) => `12-month average: ≈ ${amount}`,
    averageNone: '12-month average (no expenses in this period)',
    averageHint: (month: string) => `Average over the bill's periods in the 12 months before ${month}: this property's expenses in this category divided by the number of periods since the first period that have passed or been paid. A period marked not applicable with no payment does not count.`,
    fixed: 'Fixed amount',
    amount: 'Amount (PLN)',
    cancel: 'Cancel',
    save: 'Save',
    rule: (frequency: Frequency, dayOfMonth: number, month: string) => `${texts.en.frequencies[frequency]}, due day ${dayOfMonth} · first period: ${month}`,
    averageShort: '12-month average',
    edit: (name: string) => `Edit bill: ${name}`,
    remove: (name: string) => `Remove bill: ${name}`,
    saved: 'Bill saved.',
    deleted: (name: string) => `Bill removed: ${name}.`,
    ended: (name: string, date: string) => `Bill ended: ${name}, last day ${date}.`,
    endConfirm: (name: string) => `End the bill ${name}?`,
    endConfirmMessage: 'It will no longer be expected from tomorrow; earlier periods stay in the history.',
    undo: 'Undo',
    restored: 'Restored.',
    exists: 'This property already has a bill in this category for this period. Edit it or start in a later month.',
    mergeConflict: 'Cannot merge: both categories have an expected bill for the same property in the same period. End or remove one of them on the property page and try again.',
    prev: 'Previous month',
    next: 'Next month',
    months: ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December'],
  },
  pl: {
    nav: 'Nieruchomości',
    dashboard: 'Panel',
    settings: 'Ustawienia',
    toggle: /^Nieruchomości/,
    periodPrefix: 'Okres: ',
    title: 'Rachunki',
    hint: 'Rachunki, których spodziewasz się dla tej nieruchomości, kwoty w PLN.',
    empty: 'Nie ma jeszcze oczekiwanych rachunków. Dodaj rachunek, który przychodzi regularnie, np. prąd co miesiąc.',
    add: 'Oczekuj tego rachunku',
    newTitle: 'Oczekuj tego rachunku',
    editTitle: 'Zmień rachunek',
    columns: ['Rachunek', 'Oczekiwana kwota', 'Stan', 'Akcje'],
    category: 'Kategoria',
    grace: 'Dni tolerancji',
    graceHint: 'Ile dni po terminie poczekać, zanim rachunek zostanie uznany za brakujący.',
    frequency: 'Jak często',
    frequencies: { monthly: 'co miesiąc', bimonthly: 'co 2 miesiące', quarterly: 'co kwartał', yearly: 'co rok' } as Record<Frequency, string>,
    dueDay: 'Termin (dzień miesiąca)',
    start: 'Pierwszy okres',
    datesHint: 'W krótszych miesiącach termin wypada w ostatnim dniu miesiąca. Kolejne okresy liczą się od pierwszego, np. co 2 miesiące od stycznia: styczeń, marzec, maj…',
    amountGroup: 'Oczekiwana kwota',
    average: (amount: string) => `Średnia z 12 miesięcy: ≈ ${amount}`,
    averageNone: 'Średnia z 12 miesięcy (brak wydatków w tym okresie)',
    averageHint: (month: string) => `Średnia z okresów rachunku w 12 miesiącach przed okresem ${month}: wydatki tej nieruchomości w tej kategorii podzielone przez liczbę okresów od pierwszego okresu, które już minęły lub zostały opłacone. Okres „nie dotyczy” bez płatności się nie liczy.`,
    fixed: 'Stała kwota',
    amount: 'Kwota (PLN)',
    cancel: 'Anuluj',
    save: 'Zapisz',
    rule: (frequency: Frequency, dayOfMonth: number, month: string) => `${texts.pl.frequencies[frequency]}, do ${dayOfMonth}. · pierwszy okres: ${month}`,
    averageShort: 'średnia z 12 mies.',
    edit: (name: string) => `Zmień rachunek: ${name}`,
    remove: (name: string) => `Usuń rachunek: ${name}`,
    saved: 'Zapisano rachunek.',
    deleted: (name: string) => `Usunięto rachunek: ${name}.`,
    ended: (name: string, date: string) => `Zakończono rachunek: ${name}, ostatni dzień ${date}.`,
    endConfirm: (name: string) => `Czy na pewno chcesz zakończyć rachunek ${name}?`,
    endConfirmMessage: 'Od jutra nie będzie już oczekiwany, wcześniejsze okresy zostaną w historii.',
    undo: 'Cofnij',
    restored: 'Przywrócono.',
    exists: 'Ta nieruchomość ma już rachunek w tej kategorii w tym okresie. Zmień istniejący albo zacznij od późniejszego miesiąca.',
    mergeConflict: 'Nie można scalić: obie kategorie mają oczekiwany rachunek tej samej nieruchomości w tym samym okresie. Zakończ lub usuń jeden z nich na stronie nieruchomości i spróbuj ponownie.',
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

interface Category {
  id: number;
  name: string;
  kind: string;
}

async function categoryId(page: Page, name: string, kind: 'expense' | 'income' = 'expense') {
  const categories = await invoke<Category[]>(page, 'list_categories');
  return categories.find((c) => c.name === name && c.kind === kind)!.id;
}

async function accountId(page: Page, name: string) {
  const accounts = await invoke<{ id: number; name: string }[]>(page, 'list_accounts', { month: monthKey(0) });
  return accounts.find((a) => a.name === name)!.id;
}

async function createProperty(page: Page, name: string, kind: 'real_estate' | 'other' | 'vehicle' = 'real_estate', role: 'rental' | 'own_use' = 'rental') {
  return invoke<number>(page, 'create_asset', {
    input: { kind, role: kind === 'vehicle' ? 'vehicle' : role, name, purchase_date: null, purchase_price: null, currency: 'PLN', notes: '' },
  });
}

async function createCategory(page: Page, kind: 'income' | 'expense', name: string, expenseClass: 'operating' | 'capital' | null = null) {
  if (kind === 'expense') return propertyCategory(page, name, expenseClass ?? 'operating');
  return invoke<number>(page, 'create_category', { kind, name, expenseClass });
}

async function propertyCategory(page: Page, name: string, expenseClass: 'operating' | 'capital' = 'operating') {
  const categories = await invoke<{ id: number; name: string; scope: string; expense_class: string | null }[]>(page, 'list_categories');
  const seeded = categories.find((c) => c.scope === 'property' && c.name === name && c.expense_class === expenseClass);
  return seeded?.id ?? invoke<number>(page, 'create_category', { kind: 'expense', name, expenseClass, scope: 'property' });
}

async function createAccount(page: Page, name: string, currency = 'PLN') {
  return invoke<number>(page, 'create_account', {
    input: { name, type: 'current', loan_direction: null, counterparty: null, due_date: null, currency, opening_balance: 0, opening_date: day(-13, 1), notes: '' },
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

interface ScheduleInput {
  asset_id: number;
  category_id: number;
  frequency: string;
  due_day: number;
  expected_amount: number | null;
  grace_days: number;
  active_from: string;
}

interface Schedule extends ScheduleInput {
  id: number;
  asset_name: string;
  category_name: string;
  active_to: string | null;
  average: number;
  expected: number;
  in_use: boolean;
}

function scheduleInput(assetId: number, category: number, overrides: Partial<ScheduleInput> = {}): ScheduleInput {
  return { asset_id: assetId, category_id: category, frequency: 'monthly', due_day: 10, expected_amount: null, grace_days: 7, active_from: monthKey(0), ...overrides };
}

async function createSchedule(page: Page, input: ScheduleInput) {
  return invoke<number>(page, 'create_bill_schedule', { input });
}

async function schedules(page: Page, assetId: number | null = null, month = monthKey(0)) {
  return invoke<Schedule[]>(page, 'list_bill_schedules', { assetId, month, today });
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

async function openProperties(page: Page, language: Language = 'en') {
  await goTo(page, texts[language].dashboard);
  await goTo(page, texts[language].nav);
  await expect(page.getByRole('heading', { level: 1, name: texts[language].nav, exact: true })).toBeVisible();
}

async function openDetail(page: Page, name: string, language: Language = 'en') {
  await openProperties(page, language);
  await page.getByRole('link', { name, exact: true }).click();
  await expect(page.getByRole('heading', { level: 1, name, exact: true })).toBeVisible();
  await expect(page.getByText(new RegExp(`^${texts[language].periodPrefix}`))).toBeVisible();
}

function billsCard(page: Page, language: Language = 'en') {
  return page.getByRole('region', { name: texts[language].title, exact: true });
}

function addButton(page: Page, language: Language = 'en') {
  return billsCard(page, language).getByRole('button', { name: texts[language].add, exact: true });
}

function billDialog(page: Page, language: Language = 'en') {
  return page.getByRole('dialog', { name: new RegExp(`^(${texts[language].newTitle}|${texts[language].editTitle})$`) });
}

async function billRows(page: Page, language: Language = 'en') {
  const table = billsCard(page, language).getByRole('table', { name: texts[language].title, exact: true });
  if ((await table.count()) === 0) return [];
  return table.locator('tbody tr').evaluateAll((rows) =>
    rows.map((tr) =>
      [...tr.children].slice(0, 2).flatMap((cell) =>
        (cell as HTMLElement).innerText
          .split('\n')
          .map((part) => part.replace(/\s+/g, ' ').trim())
          .filter((part) => part !== ''),
      ),
    ),
  );
}

async function openNew(page: Page, language: Language = 'en') {
  await addButton(page, language).click();
  const dialog = billDialog(page, language);
  await expect(dialog).toHaveAccessibleName(texts[language].newTitle);
  return dialog;
}

async function openEdit(page: Page, name: string, language: Language = 'en') {
  await billsCard(page, language).getByRole('button', { name: texts[language].edit(name), exact: true }).click();
  const dialog = billDialog(page, language);
  await expect(dialog).toHaveAccessibleName(texts[language].editTitle);
  return dialog;
}

interface BillForm {
  category?: string;
  frequency?: Frequency;
  dueDay?: string;
  grace?: string;
  start?: string;
  fixed?: string | null;
}

async function fillBill(dialog: Locator, form: BillForm, language: Language = 'en') {
  const t = texts[language];
  if (form.category) await dialog.getByRole('combobox', { name: t.category, exact: true }).selectOption({ label: form.category });
  if (form.frequency) await dialog.getByRole('combobox', { name: t.frequency, exact: true }).selectOption({ label: t.frequencies[form.frequency] });
  if (form.dueDay !== undefined) await dialog.getByRole('spinbutton', { name: t.dueDay, exact: true }).fill(form.dueDay);
  if (form.grace !== undefined) await dialog.getByRole('spinbutton', { name: t.grace, exact: true }).fill(form.grace);
  if (form.start !== undefined) await dialog.getByLabel(t.start, { exact: true }).fill(form.start);
  if (form.fixed === null) await averageRadio(dialog, language).check();
  if (typeof form.fixed === 'string') {
    await dialog.getByRole('radio', { name: t.fixed, exact: true }).check();
    await dialog.getByRole('textbox', { name: t.amount, exact: true }).fill(form.fixed);
  }
}

function averageRadio(dialog: Locator, language: Language = 'en') {
  return dialog.getByRole('radio', { name: language === 'en' ? /^12-month average/ : /^Średnia z 12 miesięcy/ });
}

async function saveBill(page: Page, dialog: Locator, language: Language = 'en') {
  await dialog.getByRole('button', { name: texts[language].save, exact: true }).click();
  await expect(dialog).toBeHidden();
  await expect(page.getByRole('status').filter({ hasText: texts[language].saved }).last()).toBeVisible();
}

async function expectRefused(dialog: Locator, message: string) {
  await dialog.getByRole('button', { name: /^(Save|Zapisz)$/ }).click();
  await expect(dialog.getByRole('alert')).toHaveText(message);
  await expect(dialog).toBeVisible();
}

function statusToast(page: Page, text: string) {
  return page.getByRole('status').filter({ hasText: text });
}

async function selectedText(select: Locator) {
  return select.evaluate((element) => (element as HTMLSelectElement).selectedOptions[0]?.textContent?.trim() ?? '');
}

interface Seeded {
  account: number;
  flat: number;
  flatB: number;
  electricity: number;
  gas: number;
}

async function seedElectricity(page: Page): Promise<Seeded> {
  const account = await startEnglish(page);
  const flat = await createProperty(page, 'Flat A');
  const flatB = await createProperty(page, 'Flat B');
  const electricity = await createCategory(page, 'expense', 'Electricity', 'operating');
  const water = await createCategory(page, 'expense', 'Water', 'operating');
  const gas = await createCategory(page, 'expense', 'Gas', 'operating');
  const renovation = await createCategory(page, 'expense', 'Renovation', 'capital');
  const rent = await createCategory(page, 'income', 'Rent');
  const food = await categoryId(page, 'Food');
  const bills = await categoryId(page, 'Bills');
  const savings = await createAccount(page, 'Savings');
  await invoke(page, 'set_rate', { currency: 'EUR', date: day(-13, 1), rate: 4.3 });
  const euro = await createAccount(page, 'Euro account', 'EUR');

  await record(page, 'expense', account, day(0, 1), 'Power M', [{ amount: 30_000, category: electricity, asset: flat }]);
  await record(page, 'expense', account, day(-11, 1), 'Power M-11', [{ amount: 20_000, category: electricity, asset: flat }]);
  await record(page, 'expense', account, day(-3, 5), 'Split power', [
    { amount: 15_000, category: electricity, asset: flat },
    { amount: 7_000, category: electricity, asset: flatB },
    { amount: 3_000, category: food, asset: null },
  ]);
  await record(page, 'expense', euro, day(-5, 5), 'Power in EUR', [{ amount: 1_001, category: electricity, asset: flat }]);
  await record(page, 'expense', account, day(-11, 0), 'Power M-12', [{ amount: 99_900, category: electricity, asset: flat }]);
  await record(page, 'expense', account, day(1, 1), 'Power M+1', [{ amount: 88_800, category: electricity, asset: flat }]);
  await record(page, 'expense', account, day(0, 1), 'Power Flat B', [{ amount: 40_000, category: electricity, asset: flatB }]);
  await record(page, 'expense', account, day(0, 1), 'Power no property', [{ amount: 25_000, category: bills, asset: null }]);
  await invoke(page, 'create_transaction', {
    input: { kind: 'transfer', date: day(-2, 5), description: 'Transfer with a line', account_id: account, to_account_id: savings, amount: 50_000, amount_to: null, lines: [{ amount: 50_000, category_id: electricity, asset_id: flat }] },
  });
  await record(page, 'expense', account, day(-2, 5), 'Kitchen', [{ amount: 500_000, category: renovation, asset: flat }]);
  await record(page, 'income', account, day(-2, 5), 'Rent', [{ amount: 200_000, category: rent, asset: flat }]);
  await record(page, 'expense', account, day(-2, 5), 'Water bill', [{ amount: 10_000, category: water, asset: flat }]);
  return { account, flat, flatB, electricity, gas };
}

test('BILL-04 a fixed amount, due day 31 and a later first period; rows sorted by category; the first free category preselected; kept after a restart', async ({ app }) => {
  let page = app.page;
  await startEnglish(page);
  const flat = await createProperty(page, 'Flat A');
  await createCategory(page, 'expense', 'Water', 'operating');
  await openDetail(page, 'Flat A');

  const dialog = await openNew(page);
  await fillBill(dialog, { category: 'Water' });
  await expect(dialog.getByRole('textbox', { name: en.amount, exact: true })).toHaveCount(0);
  await dialog.getByRole('radio', { name: en.fixed, exact: true }).check();
  await expect(dialog.getByRole('textbox', { name: en.amount, exact: true })).toBeVisible();
  await fillBill(dialog, { fixed: '540', frequency: 'bimonthly', dueDay: '31', start: monthKey(1), grace: '0' });
  await saveBill(page, dialog);
  await expect.poll(() => billRows(page)).toEqual([['Water', en.rule('bimonthly', 31, monthLabel(1)), 'PLN 540']]);

  await openNew(page);
  const options = await dialog.getByRole('combobox', { name: en.category, exact: true }).locator('option').allTextContents();
  expect(options.map((o) => o.trim()).sort()).toEqual(['Electricity', 'Gas', 'Heating', 'Insurance', 'Internet', 'Property tax', 'Rent and service charge', 'Water']);
  expect(await selectedText(dialog.getByRole('combobox', { name: en.category, exact: true }))).toBe('Electricity');
  await saveBill(page, dialog);
  const rows = [
    ['Electricity', en.rule('monthly', 10, monthLabel(0)), '≈ PLN 0', en.averageShort],
    ['Water', en.rule('bimonthly', 31, monthLabel(1)), 'PLN 540'],
  ];
  await expect.poll(() => billRows(page)).toEqual(rows);
  const columns = await billsCard(page).getByRole('columnheader').allTextContents();
  expect(columns.map((c) => c.trim())).toEqual(en.columns);

  const stored = await schedules(page, flat);
  expect(stored.map((s) => [s.category_name, s.frequency, s.due_day, s.grace_days, s.expected_amount, s.active_from, s.active_to])).toEqual([
    ['Electricity', 'monthly', 10, 7, null, `${monthKey(0)}-01`, null],


    ['Water', 'bimonthly', 31, 0, 54_000, `${monthKey(1)}-01`, null],
  ]);

  await app.restart();
  await openProfileAfterRestart(app);
  page = app.page;
  await openDetail(page, 'Flat A');
  await expect.poll(() => billRows(page)).toEqual(rows);
});

test('BILL-05 editing loads the stored values and saves frequency, due day, first period, grace days and the amount mode', async ({ page }) => {
  const { flat, electricity } = await seedElectricity(page);
  const id = await createSchedule(page, scheduleInput(flat, electricity, { frequency: 'quarterly' }));
  await openDetail(page, 'Flat A');
  await expect.poll(() => billRows(page)).toEqual([['Electricity', en.rule('quarterly', 10, monthLabel(0)), '≈ PLN 0', en.averageShort]]);

  let dialog = await openEdit(page, 'Electricity');
  await expect(dialog).toHaveAccessibleDescription('Flat A');
  expect(await selectedText(dialog.getByRole('combobox', { name: en.category, exact: true }))).toBe('Electricity');
  expect(await selectedText(dialog.getByRole('combobox', { name: en.frequency, exact: true }))).toBe('quarterly');
  await expect(dialog.getByRole('spinbutton', { name: en.dueDay, exact: true })).toHaveValue('10');
  await expect(dialog.getByRole('spinbutton', { name: en.grace, exact: true })).toHaveValue('7');
  await expect(dialog.getByLabel(en.start, { exact: true })).toHaveValue(monthKey(0));
  await expect(averageRadio(dialog)).toBeChecked();
  await expect(averageRadio(dialog)).toHaveAccessibleName(en.averageNone);

  await fillBill(dialog, { frequency: 'bimonthly', dueDay: '20', start: monthKey(-10), grace: '3', fixed: '540.50' });
  await saveBill(page, dialog);
  await expect.poll(() => billRows(page)).toEqual([['Electricity', en.rule('bimonthly', 20, monthLabel(-10)), 'PLN 540.50']]);
  let stored = await schedules(page, flat);
  expect(stored).toHaveLength(1);
  expect(stored[0]).toMatchObject({ id, frequency: 'bimonthly', due_day: 20, grace_days: 3, expected_amount: 54_050, active_from: `${monthKey(-10)}-01`, active_to: null });

  dialog = await openEdit(page, 'Electricity');
  await expect(dialog.getByRole('radio', { name: en.fixed, exact: true })).toBeChecked();
  await expect(dialog.getByRole('textbox', { name: en.amount, exact: true })).toHaveValue('540.50');
  await fillBill(dialog, { fixed: null });
  await expect(averageRadio(dialog)).toHaveAccessibleName(en.average('PLN 79'));
  await saveBill(page, dialog);
  await expect.poll(() => billRows(page)).toEqual([['Electricity', en.rule('bimonthly', 20, monthLabel(-10)), '≈ PLN 79', en.averageShort]]);
  stored = await schedules(page, flat);
  expect(stored[0]).toMatchObject({ id, expected_amount: null, expected: 7_861, active_to: null });
});

test('BILL-08 a schedule with a due date before today is ended after a confirm and a new one can start in a later month', async ({ page }) => {
  await startEnglish(page);
  const flat = await createProperty(page, 'Flat A');
  const gas = await createCategory(page, 'expense', 'Gas', 'operating');
  const water = await createCategory(page, 'expense', 'Water', 'operating');
  const id = await createSchedule(page, scheduleInput(flat, gas, { active_from: monthKey(-1), due_day: 1 }));
  await openDetail(page, 'Flat A');
  await expect.poll(() => billRows(page).then((rows) => rows.map((r) => r[0]))).toEqual(['Gas']);
  expect((await schedules(page, flat))[0].in_use).toBe(true);

  await billsCard(page).getByRole('button', { name: en.remove('Gas'), exact: true }).click();
  await cancelConfirm(page, { title: en.endConfirm('Gas'), message: en.endConfirmMessage, button: 'End' });
  await expect.poll(() => billRows(page).then((rows) => rows.map((r) => r[0]))).toEqual(['Gas']);
  expect((await schedules(page, flat))[0].active_to).toBeNull();
  await expect(page.getByRole('status').filter({ hasText: /Bill ended|Bill removed/ })).toHaveCount(0);

  await billsCard(page).getByRole('button', { name: en.remove('Gas'), exact: true }).click();
  await acceptConfirm(page, { title: en.endConfirm('Gas'), message: en.endConfirmMessage, button: 'End' });
  const toast = statusToast(page, en.ended('Gas', dateText(today)));
  await expect(toast).toBeVisible();
  await expect(toast.getByRole('button', { name: en.undo, exact: true })).toHaveCount(0);
  await expect(billsCard(page).getByText(en.empty, { exact: true })).toBeVisible();
  expect((await schedules(page, flat)).map((s) => [s.id, s.active_to, s.in_use])).toEqual([[id, today, true]]);

  expect(await invoke(page, 'remove_bill_schedule', { id, today: day(0, now.getDate() + 5) })).toEqual({ token: null, ended: today });
  expect((await schedules(page, flat))[0].active_to).toBe(today);

  const dialog = await openNew(page);
  await fillBill(dialog, { category: 'Gas', start: monthKey(0) });
  await expectRefused(dialog, en.exists);
  await fillBill(dialog, { start: monthKey(1) });
  await saveBill(page, dialog);
  await expect.poll(() => billRows(page)).toEqual([['Gas', en.rule('monthly', 10, monthLabel(1)), '≈ PLN 0', en.averageShort]]);
  expect((await schedules(page, flat)).map((s) => [s.active_from, s.active_to])).toEqual([
    [`${monthKey(-1)}-01`, today],
    [`${monthKey(1)}-01`, null],
  ]);

  if (now.getDate() > 1) {
    await createSchedule(page, scheduleInput(flat, water, { due_day: now.getDate() - 1 }));
    expect((await schedules(page, flat)).find((s) => s.category_name === 'Water')!.in_use).toBe(true);
  }
});
