import { test, expect } from './fixtures';
import { acceptConfirm, cancelConfirm, confirmation, goTo, isoDate, openProfileAfterRestart, startApp, startWithAccount } from './helpers';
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
    columns: (month: string) => ['Bill', 'Expected amount', `Status, ${month}`, 'Actions'],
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
    averageHint: (from: string, to: string) => `The average is this property's expenses in this category over 12 months (${from} – ${to}), divided by the number of periods in a year.`,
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
    endConfirm: (name: string) => `End the bill “${name}”? It will no longer be expected from tomorrow; earlier periods stay in the history.`,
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
    columns: (month: string) => ['Rachunek', 'Oczekiwana kwota', `Stan, ${month}`, 'Akcje'],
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
    averageHint: (from: string, to: string) => `Średnia to wydatki tej nieruchomości w tej kategorii z 12 miesięcy (${from} – ${to}), podzielone przez liczbę okresów w roku.`,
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
    endConfirm: (name: string) => `Zakończyć rachunek „${name}”? Od jutra nie będzie już oczekiwany, wcześniejsze okresy zostaną w historii.`,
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

async function handOver(page: Page, id: number) {
  await invoke(page, 'dispose_property', { id, input: { disposal: 'handed_over', date: today, price: null, account_id: null, note: '' }, today });
}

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
  return invoke<number>(page, 'create_category', { kind, name, expenseClass });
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

async function startPolish(page: Page) {
  await startApp(page, 'Polski');
  const account = await createAccount(page, 'Konto');
  await setModule(page, true, 'pl');
  return account;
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

async function addBill(page: Page, form: BillForm, language: Language = 'en') {
  const dialog = await openNew(page, language);
  await fillBill(dialog, form, language);
  await saveBill(page, dialog, language);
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

async function optionTexts(select: Locator) {
  return (await select.locator('option').allInnerTexts()).map((text) => text.trim());
}

async function expectInViewport(page: Page, locator: Locator) {
  const viewport = await page.evaluate(() => ({ width: window.innerWidth, height: window.innerHeight }));
  const box = (await locator.boundingBox())!;
  expect(box.x).toBeGreaterThanOrEqual(0);
  expect(box.y).toBeGreaterThanOrEqual(0);
  expect(box.x + box.width).toBeLessThanOrEqual(viewport.width);
  expect(box.y + box.height).toBeLessThanOrEqual(viewport.height);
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
  await record(page, 'expense', account, day(0, 1), 'Power no property', [{ amount: 25_000, category: electricity, asset: null }]);
  await invoke(page, 'create_transaction', {
    input: { kind: 'transfer', date: day(-2, 5), description: 'Transfer with a line', account_id: account, to_account_id: savings, amount: 50_000, amount_to: null, lines: [{ amount: 50_000, category_id: electricity, asset_id: flat }] },
  });
  await record(page, 'expense', account, day(-2, 5), 'Kitchen', [{ amount: 500_000, category: renovation, asset: flat }]);
  await record(page, 'income', account, day(-2, 5), 'Rent', [{ amount: 200_000, category: rent, asset: flat }]);
  await record(page, 'expense', account, day(-2, 5), 'Water bill', [{ amount: 10_000, category: water, asset: flat }]);
  return { account, flat, flatB, electricity, gas };
}

test('BILL-01 empty bills card, the "Expect this bill" dialog defaults, Esc, Cancel and an outside click return focus', async ({ page }) => {
  await startEnglish(page);
  const flat = await createProperty(page, 'Flat A');
  await openDetail(page, 'Flat A');

  const card = billsCard(page);
  await expect(card.getByRole('heading', { level: 2, name: en.title, exact: true })).toBeVisible();
  await expect(card.getByText(en.hint, { exact: true })).toBeVisible();
  await expect(card.getByText(en.empty, { exact: true })).toBeVisible();
  await expect(card.getByRole('table')).toHaveCount(0);

  const dialog = await openNew(page);
  await expect(dialog).toHaveAccessibleDescription('Flat A');
  const category = dialog.getByRole('combobox', { name: en.category, exact: true });
  await expect(category).toBeFocused();
  expect(await selectedText(category)).toBe('Bills');
  await expect(dialog.getByRole('spinbutton', { name: en.grace, exact: true })).toHaveValue('7');
  await expect(dialog.getByText(en.graceHint, { exact: true })).toBeVisible();
  const frequency = dialog.getByRole('combobox', { name: en.frequency, exact: true });
  expect(await optionTexts(frequency)).toEqual(['monthly', 'every 2 months', 'quarterly', 'yearly']);
  expect(await selectedText(frequency)).toBe('monthly');
  await expect(dialog.getByRole('spinbutton', { name: en.dueDay, exact: true })).toHaveValue('10');
  await expect(dialog.getByLabel(en.start, { exact: true })).toHaveValue(monthKey(0));
  await expect(dialog.getByText(en.datesHint, { exact: true })).toBeVisible();
  const amountGroup = dialog.getByRole('group', { name: en.amountGroup, exact: true });
  await expect(amountGroup).toBeVisible();
  await expect(averageRadio(dialog)).toHaveAccessibleName(en.averageNone);
  await expect(averageRadio(dialog)).toBeChecked();
  await expect(dialog.getByRole('radio', { name: en.fixed, exact: true })).not.toBeChecked();
  await expect(dialog.getByRole('textbox', { name: en.amount, exact: true })).toHaveCount(0);
  await expect(dialog.getByText(en.averageHint(monthLabel(-11), monthLabel(0)), { exact: true })).toBeVisible();
  await expect(dialog.getByRole('button', { name: en.cancel, exact: true })).toBeVisible();
  await expect(dialog.getByRole('button', { name: en.save, exact: true })).toBeVisible();

  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();
  await expect(addButton(page)).toBeFocused();

  await openNew(page);
  await dialog.getByRole('button', { name: en.cancel, exact: true }).click();
  await expect(dialog).toBeHidden();
  await expect(addButton(page)).toBeFocused();

  await openNew(page);
  await page.mouse.click(4, 4);
  await expect(dialog).toBeHidden();
  await expect(addButton(page)).toBeFocused();

  expect(await schedules(page, flat)).toEqual([]);
  await expect(card.getByText(en.empty, { exact: true })).toBeVisible();
});

test('BILL-02 the 12-month average counts only this property and category, operating expense lines in the base currency, divided by the periods per year', async ({ page }) => {
  const { flat, electricity, gas } = await seedElectricity(page);
  const expected: Record<Frequency, [number, string]> = {
    monthly: [5_775, 'PLN 58'],
    bimonthly: [11_551, 'PLN 116'],
    quarterly: [17_326, 'PLN 173'],
    yearly: [69_304, 'PLN 693'],
  };
  for (const [frequency, [minor]] of Object.entries(expected)) {
    expect(await invoke<number>(page, 'bill_average', { assetId: flat, categoryId: electricity, frequency, month: monthKey(0) }), frequency).toBe(minor);
  }
  expect(await invoke<number>(page, 'bill_average', { assetId: flat, categoryId: gas, frequency: 'monthly', month: monthKey(0) })).toBe(0);

  await openDetail(page, 'Flat A');
  const dialog = await openNew(page);
  await fillBill(dialog, { category: 'Gas' });
  await expect(averageRadio(dialog)).toHaveAccessibleName(en.averageNone);
  await fillBill(dialog, { category: 'Electricity' });
  for (const [frequency, [, text]] of Object.entries(expected) as [Frequency, [number, string]][]) {
    await fillBill(dialog, { frequency });
    await expect(averageRadio(dialog), frequency).toHaveAccessibleName(en.average(text));
  }
  await expect(dialog.getByText(en.averageHint(monthLabel(-11), monthLabel(0)), { exact: true })).toBeVisible();
  await fillBill(dialog, { frequency: 'quarterly' });
  await saveBill(page, dialog);

  await expect.poll(() => billRows(page)).toEqual([['Electricity', en.rule('quarterly', 10, monthLabel(0)), '≈ PLN 173', en.averageShort]]);
  const [stored] = await schedules(page, flat);
  expect(stored).toMatchObject({ category_id: electricity, frequency: 'quarterly', due_day: 10, grace_days: 7, expected_amount: null, active_from: `${monthKey(0)}-01`, active_to: null, average: 17_326, expected: 17_326 });
});

test('BILL-03 the KPI month arrows move the 12 months of the average on the card and in the dialog', async ({ page }) => {
  const { flat, electricity } = await seedElectricity(page);
  await createSchedule(page, scheduleInput(flat, electricity));
  await openDetail(page, 'Flat A');
  await expect.poll(() => billRows(page)).toEqual([['Electricity', en.rule('monthly', 10, monthLabel(0)), '≈ PLN 58', en.averageShort]]);

  await page.getByRole('button', { name: en.prev, exact: true }).click();
  await expect.poll(() => billRows(page)).toEqual([['Electricity', en.rule('monthly', 10, monthLabel(0)), '≈ PLN 116', en.averageShort]]);
  let dialog = await openEdit(page, 'Electricity');
  await expect(averageRadio(dialog)).toHaveAccessibleName(en.average('PLN 116'));
  await expect(dialog.getByText(en.averageHint(monthLabel(-12), monthLabel(-1)), { exact: true })).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();
  expect((await schedules(page, flat, monthKey(-1)))[0].average).toBe(11_600);

  await page.getByRole('button', { name: en.next, exact: true }).click();
  await expect.poll(() => billRows(page)).toEqual([['Electricity', en.rule('monthly', 10, monthLabel(0)), '≈ PLN 58', en.averageShort]]);
  await page.getByRole('button', { name: en.next, exact: true }).click();
  await expect.poll(() => billRows(page)).toEqual([['Electricity', en.rule('monthly', 10, monthLabel(0)), '≈ PLN 115', en.averageShort]]);
  dialog = await openEdit(page, 'Electricity');
  await expect(averageRadio(dialog)).toHaveAccessibleName(en.average('PLN 115'));
  await expect(dialog.getByText(en.averageHint(monthLabel(-10), monthLabel(1)), { exact: true })).toBeVisible();
  expect((await schedules(page, flat, monthKey(1)))[0].average).toBe(11_509);
});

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
  expect(await selectedText(dialog.getByRole('combobox', { name: en.category, exact: true }))).toBe('Bills');
  await saveBill(page, dialog);
  const rows = [
    ['Bills', en.rule('monthly', 10, monthLabel(0)), '≈ PLN 0', en.averageShort],
    ['Water', en.rule('bimonthly', 31, monthLabel(1)), 'PLN 540'],
  ];
  await expect.poll(() => billRows(page)).toEqual(rows);
  const columns = await billsCard(page).getByRole('columnheader').allTextContents();
  expect(columns.map((c) => c.trim())).toEqual(en.columns(monthLabel(0)));

  const stored = await schedules(page, flat);
  expect(stored.map((s) => [s.category_name, s.frequency, s.due_day, s.grace_days, s.expected_amount, s.active_from, s.active_to])).toEqual([
    ['Bills', 'monthly', 10, 7, null, `${monthKey(0)}-01`, null],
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
  await expect.poll(() => billRows(page)).toEqual([['Electricity', en.rule('quarterly', 10, monthLabel(0)), '≈ PLN 173', en.averageShort]]);

  let dialog = await openEdit(page, 'Electricity');
  await expect(dialog).toHaveAccessibleDescription('Flat A');
  expect(await selectedText(dialog.getByRole('combobox', { name: en.category, exact: true }))).toBe('Electricity');
  expect(await selectedText(dialog.getByRole('combobox', { name: en.frequency, exact: true }))).toBe('quarterly');
  await expect(dialog.getByRole('spinbutton', { name: en.dueDay, exact: true })).toHaveValue('10');
  await expect(dialog.getByRole('spinbutton', { name: en.grace, exact: true })).toHaveValue('7');
  await expect(dialog.getByLabel(en.start, { exact: true })).toHaveValue(monthKey(0));
  await expect(averageRadio(dialog)).toBeChecked();
  await expect(averageRadio(dialog)).toHaveAccessibleName(en.average('PLN 173'));

  await fillBill(dialog, { frequency: 'bimonthly', dueDay: '20', start: '2026-01', grace: '3', fixed: '540.50' });
  await saveBill(page, dialog);
  await expect.poll(() => billRows(page)).toEqual([['Electricity', en.rule('bimonthly', 20, 'January 2026'), 'PLN 540.50']]);
  let stored = await schedules(page, flat);
  expect(stored).toHaveLength(1);
  expect(stored[0]).toMatchObject({ id, frequency: 'bimonthly', due_day: 20, grace_days: 3, expected_amount: 54_050, active_from: '2026-01-01', active_to: null });

  dialog = await openEdit(page, 'Electricity');
  await expect(dialog.getByRole('radio', { name: en.fixed, exact: true })).toBeChecked();
  await expect(dialog.getByRole('textbox', { name: en.amount, exact: true })).toHaveValue('540.50');
  await fillBill(dialog, { fixed: null });
  await expect(averageRadio(dialog)).toHaveAccessibleName(en.average('PLN 116'));
  await saveBill(page, dialog);
  await expect.poll(() => billRows(page)).toEqual([['Electricity', en.rule('bimonthly', 20, 'January 2026'), '≈ PLN 116', en.averageShort]]);
  stored = await schedules(page, flat);
  expect(stored[0]).toMatchObject({ id, expected_amount: null, expected: 11_551, active_to: null });
});

test('BILL-06 one schedule per property and category: a duplicate is refused in the dialog, other properties and categories are fine', async ({ page }) => {
  await startEnglish(page);
  const flat = await createProperty(page, 'Flat A');
  const flatB = await createProperty(page, 'Flat B');
  const electricity = await createCategory(page, 'expense', 'Electricity', 'operating');
  await createCategory(page, 'expense', 'Water', 'operating');
  await createSchedule(page, scheduleInput(flat, electricity));
  await openDetail(page, 'Flat A');
  await expect.poll(() => billRows(page).then((rows) => rows.length)).toBe(1);

  let dialog = await openNew(page);
  await fillBill(dialog, { category: 'Electricity', start: monthKey(3) });
  await expectRefused(dialog, en.exists);
  await dialog.getByRole('button', { name: en.cancel, exact: true }).click();
  await expect(dialog).toBeHidden();
  expect(await schedules(page, flat)).toHaveLength(1);

  await addBill(page, { category: 'Water' });
  await expect.poll(() => billRows(page).then((rows) => rows.map((r) => r[0]))).toEqual(['Electricity', 'Water']);

  dialog = await openEdit(page, 'Water');
  await fillBill(dialog, { category: 'Electricity' });
  await expectRefused(dialog, en.exists);
  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();
  expect((await schedules(page, flat)).map((s) => s.category_name)).toEqual(['Electricity', 'Water']);

  await openDetail(page, 'Flat B');
  await addBill(page, { category: 'Electricity' });
  await expect.poll(() => billRows(page).then((rows) => rows.map((r) => r[0]))).toEqual(['Electricity']);
  expect((await schedules(page, flatB)).map((s) => s.category_name)).toEqual(['Electricity']);
});

test('BILL-07 a schedule without a due date before today is deleted at once with Undo', async ({ page }) => {
  await startEnglish(page);
  const flat = await createProperty(page, 'Flat A');
  await createCategory(page, 'expense', 'Water', 'operating');
  const gas = await createCategory(page, 'expense', 'Gas', 'operating');
  await openDetail(page, 'Flat A');
  await addBill(page, { category: 'Water', start: monthKey(1) });
  await expect.poll(() => billRows(page).then((rows) => rows.map((r) => r[0]))).toEqual(['Water']);
  const [water] = await schedules(page, flat);
  expect(water.in_use).toBe(false);

  await billsCard(page).getByRole('button', { name: en.remove('Water'), exact: true }).click();
  const toast = statusToast(page, en.deleted('Water'));
  await expect(toast).toBeVisible();
  await expect(billsCard(page).getByText(en.empty, { exact: true })).toBeVisible();
  await expect(confirmation(page)).toHaveCount(0);
  expect(await schedules(page, flat)).toEqual([]);

  await toast.getByRole('button', { name: en.undo, exact: true }).click();
  await expect(statusToast(page, en.restored)).toBeVisible();
  await expect.poll(() => billRows(page).then((rows) => rows.map((r) => r[0]))).toEqual(['Water']);
  expect((await schedules(page, flat)).map((s) => [s.id, s.category_name, s.active_to])).toEqual([[water.id, 'Water', null]]);

  await createSchedule(page, scheduleInput(flat, gas, { due_day: now.getDate() }));
  await openDetail(page, 'Flat A');
  await expect.poll(() => billRows(page).then((rows) => rows.map((r) => r[0]))).toEqual(['Gas', 'Water']);
  expect((await schedules(page, flat)).find((s) => s.category_name === 'Gas')!.in_use).toBe(false);
  await billsCard(page).getByRole('button', { name: en.remove('Gas'), exact: true }).click();
  await expect(statusToast(page, en.deleted('Gas'))).toBeVisible();
  await expect.poll(() => billRows(page).then((rows) => rows.map((r) => r[0]))).toEqual(['Water']);
  await expect(confirmation(page)).toHaveCount(0);
  expect((await schedules(page, flat)).map((s) => s.category_name)).toEqual(['Water']);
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
  await cancelConfirm(page, { title: 'End the bill?', message: en.endConfirm('Gas'), button: 'End' });
  await expect.poll(() => billRows(page).then((rows) => rows.map((r) => r[0]))).toEqual(['Gas']);
  expect((await schedules(page, flat))[0].active_to).toBeNull();
  await expect(page.getByRole('status').filter({ hasText: /Bill ended|Bill removed/ })).toHaveCount(0);

  await billsCard(page).getByRole('button', { name: en.remove('Gas'), exact: true }).click();
  await acceptConfirm(page, { title: 'End the bill?', message: en.endConfirm('Gas'), button: 'End' });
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

test('BILL-09 a handed-over property lists its bills without "Expect this bill"; the backend refuses a new one but updates an existing one', async ({ page }) => {
  await startEnglish(page);
  const flat = await createProperty(page, 'Flat A');
  const water = await createCategory(page, 'expense', 'Water', 'operating');
  const gas = await createCategory(page, 'expense', 'Gas', 'operating');
  const id = await createSchedule(page, scheduleInput(flat, water, { active_from: monthKey(1), expected_amount: 12_000 }));
  await openDetail(page, 'Flat A');
  await expect(addButton(page)).toBeVisible();
  await handOver(page, flat);

  await openProperties(page);
  await navigate(page, `/properties/${flat}`);
  await expect(page.getByRole('heading', { level: 1, name: 'Flat A', exact: true })).toBeVisible();
  await expect.poll(() => billRows(page)).toEqual([['Water', en.rule('monthly', 10, monthLabel(1)), 'PLN 120']]);
  await expect(page.getByRole('button', { name: en.add, exact: true })).toHaveCount(0);

  expect(await invokeError(page, 'create_bill_schedule', { input: scheduleInput(flat, gas) })).toBe('asset_archived');
  await invoke(page, 'update_bill_schedule', { id, input: scheduleInput(flat, water, { active_from: monthKey(1), expected_amount: 12_000, grace_days: 3 }) });
  expect((await schedules(page, flat)).map((s) => [s.category_name, s.grace_days])).toEqual([['Water', 3]]);
});

test('BILL-10 only active operating expense categories are offered; the schedule own archived category stays listed on edit', async ({ page }) => {
  await startEnglish(page);
  const flat = await createProperty(page, 'Flat A');
  await createCategory(page, 'income', 'Rent');
  await createCategory(page, 'expense', 'Renovation', 'capital');
  await createCategory(page, 'expense', 'Water', 'operating');
  const oldFees = await createCategory(page, 'expense', 'Old fees', 'operating');
  await createSchedule(page, scheduleInput(flat, oldFees, { active_from: monthKey(1) }));
  await invoke(page, 'set_category_archived', { id: oldFees, archived: true });
  await invoke(page, 'set_category_archived', { id: await categoryId(page, 'Gifts'), archived: true });

  await openDetail(page, 'Flat A');
  await expect.poll(() => billRows(page).then((rows) => rows.map((r) => r[0]))).toEqual(['Old fees']);
  let dialog = await openNew(page);
  const active = ['Bills', 'Clothes', 'Entertainment', 'Food', 'Health', 'Housing', 'Irregular', 'Other', 'Transport', 'Water'];
  expect(await optionTexts(dialog.getByRole('combobox', { name: en.category, exact: true }))).toEqual(active);
  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();

  dialog = await openEdit(page, 'Old fees');
  const category = dialog.getByRole('combobox', { name: en.category, exact: true });
  expect(await optionTexts(category)).toEqual(['Bills', 'Clothes', 'Entertainment', 'Food', 'Health', 'Housing', 'Irregular', 'Old fees', 'Other', 'Transport', 'Water']);
  expect(await selectedText(category)).toBe('Old fees');
  await fillBill(dialog, { dueDay: '15' });
  await saveBill(page, dialog);
  await expect.poll(() => billRows(page)).toEqual([['Old fees', en.rule('monthly', 15, monthLabel(1)), '≈ PLN 0', en.averageShort]]);
});

test('BILL-11 the backend refuses invalid schedules with their error codes and accepts the boundary values; the dialog does not save out-of-range values', async ({ page }) => {
  await startEnglish(page);
  const flat = await createProperty(page, 'Flat A');
  const flatB = await createProperty(page, 'Flat B');
  const garage = await createProperty(page, 'Garage', 'other', 'own_use');
  const car = await createProperty(page, 'Car', 'vehicle');
  const archivedFlat = await createProperty(page, 'Old flat');
  await handOver(page, archivedFlat);
  const bills = await categoryId(page, 'Bills');
  const salary = await categoryId(page, 'Salary', 'income');
  const renovation = await createCategory(page, 'expense', 'Renovation', 'capital');
  const oldFees = await createCategory(page, 'expense', 'Old fees', 'operating');
  await invoke(page, 'set_category_archived', { id: oldFees, archived: true });

  const refused: [Partial<ScheduleInput> & { asset_id?: number; category_id?: number }, string][] = [
    [{ asset_id: 999_999 }, 'not_found'],
    [{ asset_id: car }, 'bill_asset_invalid'],
    [{ asset_id: archivedFlat }, 'asset_archived'],
    [{ category_id: salary }, 'bill_category_invalid'],
    [{ category_id: renovation }, 'bill_category_invalid'],
    [{ category_id: oldFees }, 'bill_category_invalid'],
    [{ category_id: 999_999 }, 'bill_category_invalid'],
    [{ frequency: 'weekly' }, 'invalid_frequency'],
    [{ due_day: 0 }, 'invalid_due_day'],
    [{ due_day: 32 }, 'invalid_due_day'],
    [{ expected_amount: -1 }, 'invalid_expected_amount'],
    [{ grace_days: -1 }, 'invalid_grace_days'],
    [{ grace_days: 61 }, 'invalid_grace_days'],
    [{ active_from: '2026-13' }, 'invalid_date'],
  ];
  for (const [overrides, code] of refused) {
    expect(await invokeError(page, 'create_bill_schedule', { input: scheduleInput(flat, bills, overrides) }), JSON.stringify(overrides)).toBe(code);
  }
  expect(await schedules(page)).toEqual([]);

  const id = await createSchedule(page, scheduleInput(flat, bills));
  expect(await invokeError(page, 'create_bill_schedule', { input: scheduleInput(flat, bills, { active_from: monthKey(5) }) })).toBe('bill_schedule_exists');
  expect(await invokeError(page, 'update_bill_schedule', { id: 999_999, input: scheduleInput(flat, bills) })).toBe('not_found');
  expect(await invokeError(page, 'remove_bill_schedule', { id: 999_999, today })).toBe('not_found');
  expect(await invokeError(page, 'update_bill_schedule', { id, input: scheduleInput(flatB, bills) })).toBe('bill_asset_mismatch');
  expect(await invokeError(page, 'update_bill_schedule', { id: 999_999, input: scheduleInput(flatB, bills) })).toBe('not_found');
  expect((await schedules(page)).map((s) => [s.id, s.asset_name])).toEqual([[id, 'Flat A']]);
  expect(await invokeError(page, 'update_bill_schedule', { id, input: scheduleInput(flat, bills, { due_day: 32 }) })).toBe('invalid_due_day');
  expect(await invokeError(page, 'update_bill_schedule', { id, input: scheduleInput(flat, salary) })).toBe('bill_category_invalid');

  const accepted: [string, Partial<ScheduleInput>][] = [
    ['Food', { due_day: 1 }],
    ['Health', { due_day: 31 }],
    ['Housing', { grace_days: 0 }],
    ['Transport', { grace_days: 60 }],
    ['Other', { expected_amount: 0 }],
    ['Clothes', { active_from: '2026-02-15' }],
  ];
  for (const [name, overrides] of accepted) {
    expect(await invokeError(page, 'create_bill_schedule', { input: scheduleInput(flat, await categoryId(page, name), overrides) }), name).toBe('no error');
  }
  await createSchedule(page, scheduleInput(garage, bills));
  const stored = await schedules(page);
  expect(stored).toHaveLength(8);
  expect(stored.find((s) => s.category_name === 'Clothes')!.active_from).toBe('2026-02-01');
  expect(stored.find((s) => s.category_name === 'Other')).toMatchObject({ expected_amount: 0, expected: 0 });
  expect(stored.find((s) => s.asset_name === 'Garage')!.category_name).toBe('Bills');

  await openDetail(page, 'Flat B');
  const dialog = await openNew(page);
  await fillBill(dialog, { dueDay: '32' });
  await dialog.getByRole('button', { name: en.save, exact: true }).click();
  await expect(dialog).toBeVisible();
  await fillBill(dialog, { dueDay: '10', grace: '61' });
  await dialog.getByRole('button', { name: en.save, exact: true }).click();
  await expect(dialog).toBeVisible();
  expect(await schedules(page, flatB)).toEqual([]);
});

function categoryRow(page: Page, name: string) {
  return page.locator('.cat').filter({ has: page.locator('.name', { hasText: new RegExp(`^${name}$`) }) });
}

test('BILL-12 a category used only by a schedule counts as used: no Delete, archive and merge offered; merging moves the schedule', async ({ page }) => {
  await startEnglish(page);
  const flat = await createProperty(page, 'Flat A');
  const water = await createCategory(page, 'expense', 'Water', 'operating');
  const electricity = await createCategory(page, 'expense', 'Electricity', 'operating');
  const waterBill = await createSchedule(page, scheduleInput(flat, water, { active_from: monthKey(1) }));
  const electricityBill = await createSchedule(page, scheduleInput(flat, electricity, { active_from: monthKey(1) }));

  await goTo(page, en.dashboard);
  await goTo(page, en.settings);
  for (const name of ['Water', 'Electricity']) {
    await expect(categoryRow(page, name).locator('.usage')).toHaveText('0 lines · bill');
    await expect(page.getByRole('button', { name: `Delete: ${name}`, exact: true })).toHaveCount(0);
    await expect(page.getByRole('button', { name: `Archive: ${name}`, exact: true })).toBeVisible();
    await expect(page.getByLabel(`Merge into… ${name}`, { exact: true })).toBeVisible();
  }
  await expect(categoryRow(page, 'Gifts').locator('.usage')).toHaveText('0 lines');
  expect(await invokeError(page, 'delete_category', { id: water })).toBe('category_in_use');

  await page.getByRole('button', { name: 'Archive: Water', exact: true }).click();
  await expect(page.locator('.cat.archived', { hasText: 'Water' })).toBeVisible();

  await page.getByLabel('Merge into… Electricity', { exact: true }).selectOption({ label: 'Housing' });
  await acceptConfirm(page, { title: 'Merge the categories?', message: 'Move all transactions from "Electricity" to "Housing" and archive "Electricity"?', button: 'Merge' });
  await expect(page.locator('.cat.archived', { hasText: 'Electricity' })).toBeVisible();
  await expect(page.getByRole('alert')).toHaveCount(0);

  expect((await schedules(page, flat)).map((s) => [s.id, s.category_name])).toEqual([
    [electricityBill, 'Housing'],
    [waterBill, 'Water'],
  ]);
  await openDetail(page, 'Flat A');
  await expect.poll(() => billRows(page).then((rows) => rows.map((r) => r[0]))).toEqual(['Housing', 'Water']);
});

test('BILL-16 a merge that would leave two overlapping schedules for one property is refused; after ending one it goes through', async ({ page }) => {
  await startEnglish(page);
  const flat = await createProperty(page, 'Flat A');
  const flatB = await createProperty(page, 'Flat B');
  const gas = await createCategory(page, 'expense', 'Gas', 'operating');
  const heating = await createCategory(page, 'expense', 'Heating', 'operating');
  const gasBill = await createSchedule(page, scheduleInput(flat, gas, { active_from: monthKey(-2), due_day: 1 }));
  const heatingBill = await createSchedule(page, scheduleInput(flat, heating, { active_from: monthKey(1) }));
  const otherGas = await createSchedule(page, scheduleInput(flatB, gas, { active_from: monthKey(1) }));
  const before = await schedules(page);

  await goTo(page, en.dashboard);
  await goTo(page, en.settings);
  await page.getByLabel('Merge into… Gas', { exact: true }).selectOption({ label: 'Heating' });
  await acceptConfirm(page, { title: 'Merge the categories?', message: 'Move all transactions from "Gas" to "Heating" and archive "Gas"?', button: 'Merge' });
  await expect(page.getByRole('alert').filter({ hasText: en.mergeConflict })).toBeVisible();
  await expect(page.locator('.cat.archived', { hasText: 'Gas' })).toHaveCount(0);
  await expect(categoryRow(page, 'Gas')).toBeVisible();
  expect(await schedules(page)).toEqual(before);
  expect(await invokeError(page, 'merge_category', { fromId: heating, intoId: gas })).toBe('merge_bill_conflict');
  expect(await schedules(page)).toEqual(before);
  const listed = await invoke<{ id: number; archived: boolean }[]>(page, 'list_categories');
  expect([gas, heating].map((id) => listed.find((c) => c.id === id)!.archived)).toEqual([false, false]);

  expect(await invoke(page, 'remove_bill_schedule', { id: gasBill, today })).toEqual({ token: null, ended: today });
  await goTo(page, en.dashboard);
  await goTo(page, en.settings);
  await page.getByLabel('Merge into… Gas', { exact: true }).selectOption({ label: 'Heating' });
  await acceptConfirm(page, { title: 'Merge the categories?', message: 'Move all transactions from "Gas" to "Heating" and archive "Gas"?', button: 'Merge' });
  await expect(page.locator('.cat.archived', { hasText: 'Gas' })).toBeVisible();
  expect((await schedules(page)).map((s) => [s.id, s.asset_name, s.category_name, s.active_to])).toEqual([
    [gasBill, 'Flat A', 'Heating', today],
    [heatingBill, 'Flat A', 'Heating', null],
    [otherGas, 'Flat B', 'Heating', null],
  ]);
});

test('BILL-13 bills in Polish: card, dialog, rule lines, amounts, errors and toasts', async ({ page }) => {
  const account = await startPolish(page);
  const flat = await createProperty(page, 'Mieszkanie');
  const bills = await categoryId(page, 'Rachunki');
  await createCategory(page, 'expense', 'Prąd', 'operating');
  await createCategory(page, 'expense', 'Woda', 'operating');
  await record(page, 'expense', account, day(0, 1), 'Rachunek', [{ amount: 100_000, category: bills, asset: flat }]);
  await record(page, 'expense', account, day(-6, 1), 'Rachunek', [{ amount: 177_200, category: bills, asset: flat }]);
  const pl = texts.pl;

  await openDetail(page, 'Mieszkanie', 'pl');
  const card = billsCard(page, 'pl');
  await expect(card.getByRole('heading', { level: 2, name: pl.title, exact: true })).toBeVisible();
  await expect(card.getByText(pl.hint, { exact: true })).toBeVisible();
  await expect(card.getByText(pl.empty, { exact: true })).toBeVisible();

  let dialog = await openNew(page, 'pl');
  await expect(dialog).toHaveAccessibleDescription('Mieszkanie');
  await expect(dialog.getByRole('combobox', { name: pl.category, exact: true })).toBeFocused();
  await expect(dialog.getByRole('spinbutton', { name: pl.grace, exact: true })).toHaveValue('7');
  await expect(dialog.getByText(pl.graceHint, { exact: true })).toBeVisible();
  expect(await optionTexts(dialog.getByRole('combobox', { name: pl.frequency, exact: true }))).toEqual(['co miesiąc', 'co 2 miesiące', 'co kwartał', 'co rok']);
  await expect(dialog.getByRole('spinbutton', { name: pl.dueDay, exact: true })).toHaveValue('10');
  await expect(dialog.getByLabel(pl.start, { exact: true })).toHaveValue(monthKey(0));
  await expect(dialog.getByText(pl.datesHint, { exact: true })).toBeVisible();
  await expect(dialog.getByRole('group', { name: pl.amountGroup, exact: true })).toBeVisible();
  await fillBill(dialog, { category: 'Prąd' }, 'pl');
  await expect(averageRadio(dialog, 'pl')).toHaveAccessibleName(pl.averageNone);
  await fillBill(dialog, { category: 'Rachunki' }, 'pl');
  await expect(averageRadio(dialog, 'pl')).toHaveAccessibleName(pl.average('231 zł'));
  await expect(dialog.getByText(pl.averageHint(monthLabel(-11, 'pl'), monthLabel(0, 'pl')), { exact: true })).toBeVisible();
  await dialog.getByRole('radio', { name: pl.fixed, exact: true }).check();
  await expect(dialog.getByRole('textbox', { name: pl.amount, exact: true })).toBeVisible();
  await fillBill(dialog, { fixed: null }, 'pl');
  await expect(dialog.getByRole('button', { name: pl.cancel, exact: true })).toBeVisible();
  await saveBill(page, dialog, 'pl');

  await addBill(page, { category: 'Prąd', fixed: '540', frequency: 'bimonthly', dueDay: '20', start: '2026-01' }, 'pl');
  await expect.poll(() => billRows(page, 'pl')).toEqual([
    ['Prąd', pl.rule('bimonthly', 20, 'Styczeń 2026'), '540 zł'],
    ['Rachunki', pl.rule('monthly', 10, monthLabel(0, 'pl')), '≈ 231 zł', pl.averageShort],
  ]);
  expect((await card.getByRole('columnheader').allTextContents()).map((c) => c.trim())).toEqual(pl.columns(monthLabel(0, 'pl')));

  dialog = await openNew(page, 'pl');
  await fillBill(dialog, { category: 'Rachunki' }, 'pl');
  await expectRefused(dialog, pl.exists);
  await dialog.getByRole('button', { name: pl.cancel, exact: true }).click();
  await expect(dialog).toBeHidden();

  dialog = await openEdit(page, 'Prąd', 'pl');
  await expect(dialog.getByRole('heading', { name: pl.editTitle, exact: true })).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();

  await addBill(page, { category: 'Woda', start: monthKey(1) }, 'pl');
  await card.getByRole('button', { name: pl.remove('Woda'), exact: true }).click();
  const deleted = statusToast(page, pl.deleted('Woda'));
  await expect(deleted).toBeVisible();
  await expect(deleted.getByRole('button', { name: pl.undo, exact: true })).toBeVisible();

  await card.getByRole('button', { name: pl.remove('Prąd'), exact: true }).click();
  await acceptConfirm(page, { title: 'Zakończyć rachunek?', message: pl.endConfirm('Prąd'), button: 'Zakończ' });
  await expect(statusToast(page, pl.ended('Prąd', dateText(today, 'pl')))).toBeVisible();
  await expect.poll(() => billRows(page, 'pl').then((rows) => rows.map((r) => r[0]))).toEqual(['Rachunki']);
});

test('BILL-14 at 960x640 the bills card has no horizontal overflow and every dialog control is reachable', async ({ page }) => {
  await startPolish(page);
  await page.setViewportSize({ width: 960, height: 640 });
  const longName = 'Mieszkanie przy bardzo długiej ulicy Testowej numer sto dwadzieścia trzy';
  const flat = await createProperty(page, longName);
  const names = [
    'Opłaty administracyjne i fundusz remontowy wspólnoty mieszkaniowej',
    'Energia elektryczna wraz z opłatą mocową i dystrybucyjną',
    'Gaz ziemny wysokometanowy z rozliczeniem rocznym',
    'Woda zimna, ciepła i odprowadzanie ścieków komunalnych',
    'Internet światłowodowy i telewizja kablowa w pakiecie',
  ];
  for (const [index, name] of names.entries()) {
    const category = await createCategory(page, 'expense', name, 'operating');
    await createSchedule(page, scheduleInput(flat, category, { frequency: ['monthly', 'bimonthly', 'quarterly', 'yearly', 'monthly'][index], due_day: 31, expected_amount: index % 2 === 0 ? 999_999_999 : null, active_from: monthKey(1) }));
  }

  await openDetail(page, longName, 'pl');
  await expect.poll(() => billRows(page, 'pl').then((rows) => rows.length)).toBe(5);
  await expect(page.getByRole('status')).toHaveCount(0, { timeout: 15_000 });
  const card = billsCard(page, 'pl');
  await card.scrollIntoViewIfNeeded();
  const overflow = await card.evaluate((section) => ({
    page: document.documentElement.scrollWidth - window.innerWidth,
    card: section.scrollWidth - section.clientWidth,
    cells: [...section.querySelectorAll('th, td')].map((cell) => cell.scrollWidth - cell.clientWidth),
    right: section.getBoundingClientRect().right - window.innerWidth,
  }));
  test.info().annotations.push({ type: 'overflow', description: JSON.stringify(overflow) });
  expect.soft(overflow.page).toBeLessThanOrEqual(0);
  expect.soft(overflow.card).toBeLessThanOrEqual(1);
  for (const value of overflow.cells) expect.soft(value).toBeLessThanOrEqual(1);
  expect.soft(overflow.right).toBeLessThanOrEqual(0);

  for (const name of names) {
    for (const button of [card.getByRole('button', { name: texts.pl.edit(name), exact: true }), card.getByRole('button', { name: texts.pl.remove(name), exact: true })]) {
      await button.scrollIntoViewIfNeeded();
      await expectInViewport(page, button);
    }
  }
  await addButton(page, 'pl').scrollIntoViewIfNeeded();
  await expectInViewport(page, addButton(page, 'pl'));

  const dialog = await openNew(page, 'pl');
  await dialog.getByRole('radio', { name: texts.pl.fixed, exact: true }).check();
  const controls = [
    dialog.getByRole('heading', { name: texts.pl.newTitle, exact: true }),
    dialog.getByRole('combobox', { name: texts.pl.category, exact: true }),
    dialog.getByRole('spinbutton', { name: texts.pl.grace, exact: true }),
    dialog.getByRole('combobox', { name: texts.pl.frequency, exact: true }),
    dialog.getByRole('spinbutton', { name: texts.pl.dueDay, exact: true }),
    dialog.getByLabel(texts.pl.start, { exact: true }),
    averageRadio(dialog, 'pl'),
    dialog.getByRole('radio', { name: texts.pl.fixed, exact: true }),
    dialog.getByRole('textbox', { name: texts.pl.amount, exact: true }),
    dialog.getByRole('button', { name: texts.pl.cancel, exact: true }),
    dialog.getByRole('button', { name: texts.pl.save, exact: true }),
  ];
  for (const control of controls) {
    await control.scrollIntoViewIfNeeded();
    await expectInViewport(page, control);
  }
  const dialogOverflow = await dialog.evaluate((element) => ({
    dialog: element.scrollWidth - element.clientWidth,
    page: document.documentElement.scrollWidth - window.innerWidth,
  }));
  expect.soft(dialogOverflow.dialog).toBeLessThanOrEqual(1);
  expect.soft(dialogOverflow.page).toBeLessThanOrEqual(0);
});
