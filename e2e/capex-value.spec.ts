import { test, expect } from './fixtures';
import { acceptConfirm, fillTransaction, firstOfMonth, goTo, isoDate, kpi, quickAdd, startApp, startWithAccount } from './helpers';
import type { Locator, Page } from '@playwright/test';

type Language = 'en' | 'pl';

const texts = {
  en: {
    nav: 'Properties',
    month: 'Month',
    dashboard: 'Dashboard',
    settings: 'Settings',
    toggle: /^Properties/,
    add: /Add/,
    save: 'Save',
    property: /^Property/,
    lineProperty: (n: number) => `Line ${n} property`,
    lineCategory: (n: number) => `Line ${n} category`,
    lineAmount: (n: number) => `Line ${n} amount`,
    otherCategories: 'Other categories',
    amount: 'Amount',
    description: 'Description',
    split: 'Split into lines',
    unsplit: 'Single category',
    addLine: /Add line/,
    checkbox: 'Increases property value',
    lineCheckbox: (n: number) => `Line ${n} increases property value`,
    hint: 'The amount is added to the valuation from the transaction date.',
    missingAssetRate: "The property's currency has no exchange rate for the transaction date. Add one under Accounts & rates.",
    notAllowed: 'Only a capital outlay assigned to a rental property can increase its value.',
    netWorth: 'Net worth',
    expenses: 'Expenses',
    dialog: (name: string) => `Valuations: ${name}`,
    history: 'Valuation history',
    manual: 'Valuation',
    capitalised: 'Increases value',
    capex: 'Capital outlays',
    capexHint: 'An outlay marked “increases value” is added to the valuation.',
    badge: 'increases value',
    summary: 'Period summary',
    income: 'Income, 12 months',
    costs: 'Operating costs, 12 months',
    result: 'Result, 12 months',
    yield: 'Yield',
    next: 'Next month',
    edit: 'Edit transaction',
    newTx: 'New transaction',
  },
  pl: {
    nav: 'Nieruchomości',
    month: 'Miesiąc',
    dashboard: 'Panel',
    settings: 'Ustawienia',
    toggle: /^Nieruchomości/,
    add: /Dodaj/,
    save: 'Zapisz',
    property: /^Nieruchomość(?! pozycji)/,
    lineProperty: (n: number) => `Nieruchomość pozycji ${n}`,
    lineCategory: (n: number) => `Kategoria pozycji ${n}`,
    lineAmount: (n: number) => `Kwota pozycji ${n}`,
    otherCategories: 'Pozostałe kategorie',
    amount: 'Kwota',
    description: 'Opis',
    split: 'Podziel na pozycje',
    unsplit: 'Jedna kategoria',
    addLine: /Dodaj pozycję/,
    checkbox: 'Zwiększa wartość nieruchomości',
    lineCheckbox: (n: number) => `Pozycja ${n} zwiększa wartość nieruchomości`,
    hint: 'Kwota doliczy się do wyceny od dnia transakcji.',
    missingAssetRate: 'Brak kursu waluty nieruchomości z dnia transakcji. Dodaj go w Kontach i kursach.',
    notAllowed: 'Wartość nieruchomości może zwiększyć tylko nakład inwestycyjny przypisany do nieruchomości na wynajem.',
    netWorth: 'Majątek netto',
    expenses: 'Wydatki',
    dialog: (name: string) => `Wyceny: ${name}`,
    history: 'Historia wycen',
    manual: 'Wycena',
    capitalised: 'Zwiększa wartość',
    capex: 'Nakłady inwestycyjne',
    capexHint: 'Wydatek oznaczony „zwiększa wartość” dolicza się do wyceny.',
    badge: 'zwiększa wartość',
    summary: 'Podsumowanie okresu',
    income: 'Przychody, 12 mies.',
    costs: 'Koszty operacyjne, 12 mies.',
    result: 'Wynik, 12 mies.',
    yield: 'Rentowność',
    next: 'Następny miesiąc',
    edit: 'Edytuj transakcję',
    newTx: 'Nowa transakcja',
  },
};

type Invoke = { __TAURI_INTERNALS__: { invoke: (cmd: string, args: unknown) => Promise<unknown> } };

async function invoke<T>(page: Page, command: string, args: Record<string, unknown> = {}): Promise<T> {
  return page.evaluate(({ command, args }) => (window as unknown as Invoke).__TAURI_INTERNALS__.invoke(command, args), { command, args }) as Promise<T>;
}

async function invokeResult(page: Page, command: string, args: Record<string, unknown>) {
  return page.evaluate(
    async ({ command, args }) => {
      try {
        await (window as unknown as Invoke).__TAURI_INTERNALS__.invoke(command, args);
        return 'ok';
      } catch (error) {
        return typeof error === 'string' ? error : JSON.stringify(error);
      }
    },
    { command, args },
  );
}

const now = new Date();
const today = isoDate(now);

function day(monthOffset: number, dayOfMonth: number) {
  return isoDate(new Date(now.getFullYear(), now.getMonth() + monthOffset, dayOfMonth));
}

function dateText(iso: string, language: Language = 'en') {
  const [year, month, dayOfMonth] = iso.split('-');
  return language === 'en' ? `${dayOfMonth}/${month}/${year}` : `${dayOfMonth}.${month}.${year}`;
}

function normalise(text: string) {
  return text.replace(/\s+/g, ' ').trim();
}

function escapeRegExp(text: string) {
  return text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
}

type Role = 'rental' | 'own_use';

interface PropertyOptions {
  role?: Role;
  kind?: 'real_estate' | 'other' | 'vehicle';
  currency?: string;
}

function assetInput(name: string, options: PropertyOptions = {}) {
  const kind = options.kind ?? 'real_estate';
  return { kind, role: kind === 'vehicle' ? 'vehicle' : (options.role ?? 'rental'), name, purchase_date: null, purchase_price: null, currency: options.currency ?? 'PLN', notes: '' };
}

async function createProperty(page: Page, name: string, options: PropertyOptions = {}) {
  return invoke<number>(page, 'create_asset', { input: assetInput(name, options) });
}

async function setRole(page: Page, id: number, name: string, role: Role, currency = 'PLN') {
  await invoke(page, 'update_asset', { id, input: assetInput(name, { role, currency }) });
}

async function createCategory(page: Page, kind: 'income' | 'expense', name: string, expenseClass: 'operating' | 'capital' | null = null) {
  return invoke<number>(page, 'create_category', { kind, name, expenseClass });
}

async function createAccount(page: Page, name: string, currency = 'PLN') {
  return invoke<number>(page, 'create_account', {
    input: { name, type: 'current', loan_direction: null, counterparty: null, due_date: null, currency, opening_balance: 0, opening_date: day(-11, 1), notes: '' },
  });
}

async function saveValuation(page: Page, assetId: number, date: string, value: number) {
  await invoke(page, 'save_asset_valuation', { assetId, originalDate: null, date, value, today: isoDate(new Date()) });
}

interface Line {
  amount: number;
  category: number;
  asset: number | null;
  flag?: boolean;
}

function transactionInput(kind: 'income' | 'expense' | 'transfer', account: number, date: string, description: string, lines: Line[], toAccount: number | null = null) {
  return {
    kind,
    date,
    description,
    account_id: account,
    to_account_id: toAccount,
    amount: lines.reduce((sum, l) => sum + l.amount, 0),
    amount_to: null,
    lines: lines.map((l) => ({ amount: l.amount, category_id: l.category, asset_id: l.asset, increases_asset_value: l.flag ?? false })),
  };
}

async function record(page: Page, kind: 'income' | 'expense', account: number, date: string, description: string, lines: Line[]) {
  return invoke<number>(page, 'create_transaction', { input: transactionInput(kind, account, date, description, lines) });
}

interface Valuation {
  date: string;
  value: number;
  source: string;
  description: string | null;
}

async function valuations(page: Page, assetId: number) {
  return invoke<Valuation[]>(page, 'list_asset_valuations', { assetId });
}

async function capitalised(page: Page, assetId: number) {
  return (await valuations(page, assetId)).filter((v) => v.source === 'capitalised').map((v) => [v.date, v.value]);
}

interface StoredLine {
  amount: number;
  increases_asset_value?: boolean;
}

async function storedFlags(page: Page, month: string, description: string) {
  const list = await invoke<{ description: string; lines: StoredLine[] }[]>(page, 'list_transactions', { month });
  return list.filter((t) => t.description === description).map((t) => t.lines.map((l) => [l.amount, !!l.increases_asset_value]));
}

async function setModule(page: Page, on: boolean, language: Language = 'en') {
  await goTo(page, texts[language].settings);
  const toggle = page.getByRole('checkbox', { name: texts[language].toggle });
  if (on) await toggle.check();
  else await toggle.uncheck();
  await expect(toggle).toBeChecked({ checked: on });
}

interface Setup {
  account: number;
  bills: number;
  renovation: number;
  flat: number;
  home: number;
}

async function categoryId(page: Page, name: string, kind = 'expense') {
  const categories = await invoke<{ id: number; name: string; kind: string }[]>(page, 'list_categories');
  return categories.find((c) => c.name === name && c.kind === kind)!.id;
}

async function accountId(page: Page, name: string) {
  const accounts = await invoke<{ id: number; name: string }[]>(page, 'list_accounts', { month: today.slice(0, 7) });
  return accounts.find((a) => a.name === name)!.id;
}

async function startEnglish(page: Page, flatName = 'Flat A'): Promise<Setup> {
  await startWithAccount(page);
  await setModule(page, true);
  const renovation = await createCategory(page, 'expense', 'Renovation', 'capital');
  const flat = await createProperty(page, flatName);
  const home = await createProperty(page, 'Home', { role: 'own_use' });
  await saveValuation(page, flat, '2024-01-01', 50_000_000);
  return { account: await accountId(page, 'PKO'), bills: await categoryId(page, 'Bills'), renovation, flat, home };
}

async function startPolish(page: Page) {
  await startApp(page, 'Polski');
  const account = await createAccount(page, 'Konto');
  await setModule(page, true, 'pl');
  const renovation = await createCategory(page, 'expense', 'Remont', 'capital');
  const flat = await createProperty(page, 'Mieszkanie');
  const home = await createProperty(page, 'Dom', { role: 'own_use' });
  await saveValuation(page, flat, '2024-01-01', 50_000_000);
  return { account, renovation, flat, home };
}

async function openQuickAdd(page: Page, language: Language = 'en') {
  await page.getByRole('navigation').getByRole('button', { name: texts[language].add }).click();
  const dialog = page.getByRole('dialog', { name: texts[language].newTx, exact: true });
  await expect(dialog).toBeVisible();
  return dialog;
}

async function pickCategory(dialog: Locator, name: string, language: Language = 'en') {
  const chip = dialog.getByRole('button', { name, exact: true });
  const select = dialog.getByLabel(texts[language].otherCategories);
  const option = select.locator('option').filter({ hasText: new RegExp(`^${escapeRegExp(name)}$`) });
  await expect(chip.or(option).first()).toBeAttached();
  if (await chip.count()) await chip.click();
  else await select.selectOption({ label: name });
}

function amountField(dialog: Locator, language: Language = 'en') {
  return dialog.getByRole('textbox', { name: new RegExp(`^${texts[language].amount}`) });
}

function propertySelect(dialog: Locator, language: Language = 'en') {
  return dialog.getByRole('combobox', { name: texts[language].property });
}

function lineProperty(dialog: Locator, n: number, language: Language = 'en') {
  return dialog.getByRole('combobox', { name: texts[language].lineProperty(n), exact: true });
}

function valueCheckbox(dialog: Locator, language: Language = 'en') {
  return dialog.getByRole('checkbox', { name: texts[language].checkbox, exact: true });
}

function lineCheckbox(dialog: Locator, n: number, language: Language = 'en') {
  return dialog.getByRole('checkbox', { name: texts[language].lineCheckbox(n), exact: true });
}

async function saveAndClose(dialog: Locator, language: Language = 'en') {
  await dialog.getByRole('button', { name: texts[language].save, exact: true }).click();
  await expect(dialog).toBeHidden();
}

function monthRow(page: Page, description: string) {
  return page.locator('button.row').filter({ has: page.locator('.what strong', { hasText: new RegExp(`^${escapeRegExp(description)}$`) }) });
}

async function openEdit(page: Page, description: string, language: Language = 'en') {
  await goTo(page, texts[language].dashboard);
  await goTo(page, texts[language].month);
  await monthRow(page, description).click();
  const dialog = page.getByRole('dialog', { name: texts[language].edit, exact: true });
  await expect(dialog).toBeVisible();
  return dialog;
}

async function netWorth(page: Page) {
  await page.getByRole('button', { name: 'Previous month', exact: true }).click();
  await page.getByRole('button', { name: texts.en.next, exact: true }).click();
  return normalise(await kpi(page, texts.en.netWorth).innerText());
}

async function openProperties(page: Page, language: Language = 'en') {
  await goTo(page, texts[language].dashboard);
  await goTo(page, texts[language].nav);
  await expect(page.getByRole('heading', { level: 1, name: texts[language].nav, exact: true })).toBeVisible();
}

function valueButton(page: Page, name: string, language: Language = 'en') {
  return page.getByRole('button', { name: new RegExp(`^${escapeRegExp(texts[language].dialog(name))}`) });
}

async function shownValue(page: Page, name: string, language: Language = 'en') {
  const button = valueButton(page, name, language);
  return { value: normalise(await button.locator('.value').innerText()), asOf: normalise(await button.locator('.sub').innerText()) };
}

async function listValue(page: Page, name: string, language: Language = 'en') {
  await openProperties(page, language);
  return shownValue(page, name, language);
}

async function openValuations(page: Page, name: string, language: Language = 'en') {
  await openProperties(page, language);
  await valueButton(page, name, language).click();
  const dialog = page.getByRole('dialog', { name: texts[language].dialog(name), exact: true });
  await expect(dialog).toBeVisible();
  return dialog;
}

function historyBody(dialog: Locator, language: Language = 'en') {
  return dialog.getByRole('region', { name: texts[language].history, exact: true }).locator('tbody tr');
}

async function historyRows(dialog: Locator, language: Language = 'en') {
  const rows = await historyBody(dialog, language).evaluateAll((trs) => trs.map((tr) => [...tr.children].slice(0, 3).map((cell) => (cell as HTMLElement).innerText)));
  return rows.map((cellTexts) => cellTexts.map(normalise).join(' | '));
}

async function historyOf(page: Page, name: string, language: Language = 'en') {
  const dialog = await openValuations(page, name, language);
  const rows = await historyRows(dialog, language);
  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();
  return rows;
}

async function openDetail(page: Page, name: string, language: Language = 'en') {
  await openProperties(page, language);
  await page.getByRole('link', { name, exact: true }).click();
  await expect(page.getByRole('heading', { level: 1, name, exact: true })).toBeVisible();
}

async function cards(page: Page, language: Language = 'en'): Promise<Record<string, string[]>> {
  const region = page.getByRole('region', { name: texts[language].summary, exact: true });
  const entries = await region.locator(':scope > *').evaluateAll((items) => items.map((item) => [...item.children].map((child) => (child as HTMLElement).innerText)));
  return Object.fromEntries(entries.map((parts) => [normalise(parts[0] ?? ''), parts.slice(1).map(normalise)]));
}

async function capexRows(page: Page, language: Language = 'en') {
  const table = page.getByRole('table', { name: texts[language].capex, exact: true });
  return table.evaluate((element) =>
    [...element.querySelectorAll('tbody tr')].map((tr) =>
      [...tr.children].map((cell) =>
        (cell as HTMLElement).innerText
          .split('\n')
          .map((part) => part.replace(/\s+/g, ' ').trim())
          .filter((part) => part !== '')
          .join(' '),
      ),
    ),
  );
}

function statusToast(page: Page, text: string) {
  return page.getByRole('status').filter({ hasText: text });
}

async function expectInViewport(page: Page, locator: Locator) {
  const viewport = await page.evaluate(() => ({ width: window.innerWidth, height: window.innerHeight }));
  const box = (await locator.boundingBox())!;
  expect(box.x).toBeGreaterThanOrEqual(0);
  expect(box.y).toBeGreaterThanOrEqual(0);
  expect(box.x + box.width).toBeLessThanOrEqual(viewport.width);
  expect(box.y + box.height).toBeLessThanOrEqual(viewport.height);
}

async function expectUncovered(locator: Locator) {
  const onTop = await locator.evaluate((element) => {
    const box = element.getBoundingClientRect();
    const hit = document.elementFromPoint(box.left + box.width / 2, box.top + box.height / 2);
    return hit !== null && (hit === element || element.contains(hit));
  });
  expect(onTop).toBe(true);
}

async function expectInsideHorizontally(container: Locator, locator: Locator) {
  const outer = (await container.boundingBox())!;
  const inner = (await locator.boundingBox())!;
  expect(inner.x).toBeGreaterThanOrEqual(outer.x - 0.5);
  expect(inner.x + inner.width).toBeLessThanOrEqual(outer.x + outer.width + 0.5);
}

async function expectHeaderAndSaveVisible(page: Page, dialog: Locator) {
  const title = dialog.getByRole('heading', { name: texts.en.newTx });
  const save = dialog.getByRole('button', { name: texts.en.save, exact: true });
  await expectInViewport(page, dialog);
  await expectInViewport(page, title);
  await expectInViewport(page, save);
  await expectUncovered(title);
  await expectUncovered(save);
  expect(await dialog.evaluate((element) => element.scrollHeight > element.clientHeight + 1)).toBe(false);
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);
}

test('CAPX-01 the checkbox shows only for a capital expense on a rental property and is cleared when the line stops qualifying', async ({ page }) => {
  await startEnglish(page);
  await createCategory(page, 'income', 'Rent');

  let dialog = await openQuickAdd(page);
  await amountField(dialog).fill('300');
  await pickCategory(dialog, 'Renovation');
  await expect(valueCheckbox(dialog)).toHaveCount(0);
  await propertySelect(dialog).selectOption({ label: 'Flat A' });
  await expect(valueCheckbox(dialog)).toBeVisible();
  await expect(valueCheckbox(dialog)).not.toBeChecked();
  await expect(valueCheckbox(dialog)).toHaveAccessibleDescription(texts.en.hint);
  await expect(dialog.getByText(texts.en.hint, { exact: true })).toBeVisible();

  await propertySelect(dialog).selectOption({ label: 'Home' });
  await expect(valueCheckbox(dialog)).toHaveCount(0);
  await propertySelect(dialog).selectOption({ label: 'Flat A' });
  await expect(valueCheckbox(dialog)).not.toBeChecked();
  await valueCheckbox(dialog).check();
  await propertySelect(dialog).selectOption({ label: 'Home' });
  await propertySelect(dialog).selectOption({ label: 'Flat A' });
  await expect(valueCheckbox(dialog)).not.toBeChecked();

  await valueCheckbox(dialog).check();
  await pickCategory(dialog, 'Bills');
  await expect(valueCheckbox(dialog)).toHaveCount(0);
  await pickCategory(dialog, 'Renovation');
  await expect(valueCheckbox(dialog)).not.toBeChecked();

  await valueCheckbox(dialog).check();
  await propertySelect(dialog).selectOption({ label: 'No property' });
  await expect(valueCheckbox(dialog)).toHaveCount(0);
  await propertySelect(dialog).selectOption({ label: 'Flat A' });
  await expect(valueCheckbox(dialog)).not.toBeChecked();

  await dialog.getByRole('tab', { name: 'Income' }).click();
  await pickCategory(dialog, 'Rent');
  await propertySelect(dialog).selectOption({ label: 'Flat A' });
  await expect(valueCheckbox(dialog)).toHaveCount(0);
  await dialog.getByRole('tab', { name: 'Transfer' }).click();
  await expect(dialog.getByRole('checkbox', { name: /increases property value/i })).toHaveCount(0);
  await dialog.getByRole('button', { name: 'Close' }).click();
  await expect(dialog).toBeHidden();

  dialog = await openQuickAdd(page);
  await amountField(dialog).fill('300');
  await pickCategory(dialog, 'Renovation');
  await propertySelect(dialog).selectOption({ label: 'Flat A' });
  await valueCheckbox(dialog).check();
  await dialog.getByRole('button', { name: texts.en.split }).click();
  await expect(valueCheckbox(dialog)).toHaveCount(0);
  await expect(lineCheckbox(dialog, 1)).toBeChecked();
  await expect(lineCheckbox(dialog, 2)).toHaveCount(0);
  await dialog.getByLabel(texts.en.lineCategory(2)).selectOption({ label: 'Renovation' });
  await expect(lineCheckbox(dialog, 2)).toHaveCount(0);
  await lineProperty(dialog, 2).selectOption({ label: 'Flat A' });
  await expect(lineCheckbox(dialog, 2)).toBeVisible();
  await expect(lineCheckbox(dialog, 2)).not.toBeChecked();
  await lineCheckbox(dialog, 2).check();
  await lineProperty(dialog, 2).selectOption({ label: 'Home' });
  await expect(lineCheckbox(dialog, 2)).toHaveCount(0);
  await lineProperty(dialog, 2).selectOption({ label: 'Flat A' });
  await expect(lineCheckbox(dialog, 2)).not.toBeChecked();

  await dialog.getByLabel(texts.en.lineCategory(1)).selectOption({ label: 'Bills' });
  await expect(lineCheckbox(dialog, 1)).toHaveCount(0);
  await dialog.getByLabel(texts.en.lineCategory(1)).selectOption({ label: 'Renovation' });
  await expect(lineCheckbox(dialog, 1)).not.toBeChecked();
  await lineCheckbox(dialog, 1).check();
  await dialog.getByRole('button', { name: texts.en.unsplit }).click();
  await expect(lineCheckbox(dialog, 1)).toHaveCount(0);
  await expect(valueCheckbox(dialog)).toBeChecked();
});

test('CAPX-02 a flagged single line raises the value from its date in the list, the history, net worth and the detail yield; an unflagged outlay does not', async ({ page }) => {
  const { account, renovation, flat } = await startEnglish(page);
  const rent = await createCategory(page, 'income', 'Rent');
  await record(page, 'income', account, today, 'Rent', [{ amount: 5_200_000, category: rent, asset: flat }]);
  await record(page, 'expense', account, today, 'Paint', [{ amount: 100_000, category: renovation, asset: flat }]);
  await goTo(page, texts.en.dashboard);
  await expect.poll(() => netWorth(page)).toBe('PLN 552,000');
  expect(await listValue(page, 'Flat A')).toEqual({ value: 'PLN 500,000', asOf: 'as of 01/01/2024' });

  const dialog = await openQuickAdd(page);
  await fillTransaction(page, { amount: '20000', category: 'Renovation', description: 'New kitchen' });
  await propertySelect(dialog).selectOption({ label: 'Flat A' });
  await valueCheckbox(dialog).check();
  await saveAndClose(dialog);

  await expect.poll(() => netWorth(page)).toBe('PLN 552,000');
  await expect(kpi(page, texts.en.expenses)).toContainText('21,000');
  expect(await listValue(page, 'Flat A')).toEqual({ value: 'PLN 520,000', asOf: `as of ${dateText(today)}` });
  expect(await storedFlags(page, today.slice(0, 7), 'New kitchen')).toEqual([[[2_000_000, true]]]);

  const history = await openValuations(page, 'Flat A');
  expect(await historyRows(history)).toEqual([`${dateText(today)} | ${texts.en.capitalised} New kitchen | +PLN 20,000`, `01/01/2024 | ${texts.en.manual} | PLN 500,000`]);
  await expect(historyBody(history).nth(0).getByRole('button')).toHaveCount(0);
  await expect(historyBody(history).nth(0).getByText(texts.en.capitalised, { exact: true })).toBeVisible();
  await expect(historyBody(history).nth(1).getByRole('button')).toHaveCount(2);
  await page.keyboard.press('Escape');

  await openDetail(page, 'Flat A');
  await expect.poll(() => cards(page)).toEqual({
    [texts.en.income]: ['PLN 52,000', 'on average PLN 4,333 a month'],
    [texts.en.costs]: ['PLN 0', 'excluding capital outlays'],
    [texts.en.result]: ['+PLN 52,000', 'income − costs'],
    [texts.en.yield]: ['10.0%', `12-month result / value PLN 520,000 as of ${dateText(today)}`],
  });
  await expect(page.getByText(texts.en.capexHint, { exact: true })).toBeVisible();
  expect((await capexRows(page)).sort()).toEqual(
    [
      [dateText(today), `New kitchen Renovation ${texts.en.badge}`, 'PLN 20,000'],
      [dateText(today), 'Paint Renovation', 'PLN 1,000'],
    ].sort(),
  );

  await openDetail(page, 'Home');
  await expect(page.getByRole('heading', { level: 2, name: texts.en.capex, exact: true })).toBeVisible();
  await expect(page.getByText(texts.en.capexHint, { exact: true })).toHaveCount(0);
});

test('CAPX-03 split mode: only the flagged lines count, each as its own history row; editing loads and adds flags', async ({ page }) => {
  const { flat } = await startEnglish(page);

  let dialog = await openQuickAdd(page);
  await fillTransaction(page, { amount: '16000', category: 'Renovation', description: 'Works' });
  await propertySelect(dialog).selectOption({ label: 'Flat A' });
  await valueCheckbox(dialog).check();
  await dialog.getByRole('button', { name: texts.en.split }).click();
  await dialog.getByLabel(texts.en.lineAmount(1)).fill('10000');
  await dialog.getByLabel(texts.en.lineCategory(2)).selectOption({ label: 'Renovation' });
  await lineProperty(dialog, 2).selectOption({ label: 'Flat A' });
  await dialog.getByLabel(texts.en.lineAmount(2)).fill('5000');
  await dialog.getByRole('button', { name: texts.en.addLine }).click();
  await dialog.getByLabel(texts.en.lineAmount(3)).fill('1000');
  await dialog.getByLabel(texts.en.lineCategory(3)).selectOption({ label: 'Bills' });
  await lineProperty(dialog, 3).selectOption({ label: 'Flat A' });
  await expect(lineCheckbox(dialog, 1)).toBeChecked();
  await expect(lineCheckbox(dialog, 2)).not.toBeChecked();
  await expect(lineCheckbox(dialog, 3)).toHaveCount(0);
  await saveAndClose(dialog);

  expect(await storedFlags(page, today.slice(0, 7), 'Works')).toEqual([
    [
      [1_000_000, true],
      [500_000, false],
      [100_000, false],
    ],
  ]);
  await goTo(page, texts.en.dashboard);
  await expect.poll(() => netWorth(page)).toBe('PLN 495,000');
  expect(await listValue(page, 'Flat A')).toEqual({ value: 'PLN 510,000', asOf: `as of ${dateText(today)}` });
  expect(await historyOf(page, 'Flat A')).toEqual([`${dateText(today)} | ${texts.en.capitalised} Works | +PLN 10,000`, `01/01/2024 | ${texts.en.manual} | PLN 500,000`]);

  await openDetail(page, 'Flat A');
  await expect.poll(() => cards(page).then((c) => c[texts.en.costs]?.[0])).toBe('PLN 1,000');
  expect((await capexRows(page)).sort()).toEqual(
    [
      [dateText(today), `Works Renovation ${texts.en.badge}`, 'PLN 10,000'],
      [dateText(today), 'Works Renovation', 'PLN 5,000'],
    ].sort(),
  );

  dialog = await openEdit(page, 'Works');
  await expect(lineCheckbox(dialog, 1)).toBeChecked();
  await expect(lineCheckbox(dialog, 2)).not.toBeChecked();
  await lineCheckbox(dialog, 2).check();
  await saveAndClose(dialog);
  expect(await capitalised(page, flat)).toEqual([
    [today, 500_000],
    [today, 1_000_000],
  ]);
  expect(await historyOf(page, 'Flat A')).toEqual([
    `${dateText(today)} | ${texts.en.capitalised} Works | +PLN 5,000`,
    `${dateText(today)} | ${texts.en.capitalised} Works | +PLN 10,000`,
    `01/01/2024 | ${texts.en.manual} | PLN 500,000`,
  ]);
  expect(await shownValue(page, 'Flat A')).toEqual({ value: 'PLN 515,000', asOf: `as of ${dateText(today)}` });
});

test('CAPX-04 a same-day valuation includes the outlay, one the day before does not, a later one supersedes it; a future outlay counts only from its date', async ({ page }) => {
  const { account, renovation, flat } = await startEnglish(page);
  const outlayDate = day(-2, 10);
  await record(page, 'expense', account, outlayDate, 'Kitchen', [{ amount: 2_000_000, category: renovation, asset: flat, flag: true }]);
  await goTo(page, texts.en.dashboard);
  await expect.poll(() => netWorth(page)).toBe('PLN 501,000');
  expect(await listValue(page, 'Flat A')).toEqual({ value: 'PLN 520,000', asOf: `as of ${dateText(outlayDate)}` });

  await saveValuation(page, flat, outlayDate, 60_000_000);
  expect(await listValue(page, 'Flat A')).toEqual({ value: 'PLN 600,000', asOf: `as of ${dateText(outlayDate)}` });
  await expect.poll(() => netWorth(page)).toBe('PLN 581,000');
  expect(await historyOf(page, 'Flat A')).toEqual([
    `${dateText(outlayDate)} | ${texts.en.manual} | PLN 600,000`,
    `${dateText(outlayDate)} | ${texts.en.capitalised} Kitchen | +PLN 20,000`,
    `01/01/2024 | ${texts.en.manual} | PLN 500,000`,
  ]);

  await invoke(page, 'delete_asset_valuation', { assetId: flat, date: outlayDate });
  await saveValuation(page, flat, day(-2, 9), 60_000_000);
  expect(await listValue(page, 'Flat A')).toEqual({ value: 'PLN 620,000', asOf: `as of ${dateText(outlayDate)}` });
  await expect.poll(() => netWorth(page)).toBe('PLN 601,000');

  await saveValuation(page, flat, day(-1, 1), 70_000_000);
  expect(await listValue(page, 'Flat A')).toEqual({ value: 'PLN 700,000', asOf: `as of ${dateText(day(-1, 1))}` });
  await expect.poll(() => netWorth(page)).toBe('PLN 681,000');

  const rent = await createCategory(page, 'income', 'Rent');
  await record(page, 'income', account, day(0, 1), 'Rent', [{ amount: 7_000_000, category: rent, asset: flat }]);
  await record(page, 'expense', account, day(1, 5), 'Windows', [{ amount: 3_000_000, category: renovation, asset: flat, flag: true }]);
  expect(await listValue(page, 'Flat A')).toEqual({ value: 'PLN 730,000', asOf: `as of ${dateText(day(1, 5))}` });
  await expect.poll(() => netWorth(page)).toBe('PLN 751,000');

  await openDetail(page, 'Flat A');
  await expect.poll(() => cards(page).then((c) => c[texts.en.yield])).toEqual(['10.0%', `12-month result / value PLN 700,000 as of ${dateText(day(-1, 1))}`]);
  await page.getByRole('button', { name: texts.en.next, exact: true }).click();
  await expect.poll(() => cards(page).then((c) => c[texts.en.yield])).toEqual(['9.6%', `12-month result / value PLN 730,000 as of ${dateText(day(1, 5))}`]);
  await expect.poll(() => netWorth(page)).toBe('PLN 751,000');
});

test('CAPX-05 several flagged lines on the same day all count, newest line first in the history', async ({ page }) => {
  const { account, renovation, flat, bills } = await startEnglish(page);
  const date = day(-1, 12);
  await record(page, 'expense', account, date, 'Floor', [{ amount: 1_000_000, category: renovation, asset: flat, flag: true }]);
  await record(page, 'expense', account, date, 'Doors', [{ amount: 500_000, category: renovation, asset: flat, flag: true }]);
  await record(page, 'expense', account, date, 'Works', [
    { amount: 300_000, category: renovation, asset: flat, flag: true },
    { amount: 200_000, category: renovation, asset: flat, flag: true },
    { amount: 50_000, category: bills, asset: flat },
  ]);
  await record(page, 'expense', account, date, '', [{ amount: 100_000, category: renovation, asset: flat, flag: true }]);

  expect(await listValue(page, 'Flat A')).toEqual({ value: 'PLN 521,000', asOf: `as of ${dateText(date)}` });
  await expect.poll(() => netWorth(page)).toBe('PLN 500,500');
  expect(await historyOf(page, 'Flat A')).toEqual([
    `${dateText(date)} | ${texts.en.capitalised} Renovation | +PLN 1,000`,
    `${dateText(date)} | ${texts.en.capitalised} Works | +PLN 2,000`,
    `${dateText(date)} | ${texts.en.capitalised} Works | +PLN 3,000`,
    `${dateText(date)} | ${texts.en.capitalised} Doors | +PLN 5,000`,
    `${dateText(date)} | ${texts.en.capitalised} Floor | +PLN 10,000`,
    `01/01/2024 | ${texts.en.manual} | PLN 500,000`,
  ]);
});

test('CAPX-06 editing the amount, unflagging, deleting and undoing the transaction update the value', async ({ page }) => {
  const { account, renovation, flat } = await startEnglish(page);
  await record(page, 'expense', account, today, 'Roof', [{ amount: 1_000_000, category: renovation, asset: flat, flag: true }]);

  let dialog = await openEdit(page, 'Roof');
  await expect(valueCheckbox(dialog)).toBeChecked();
  await amountField(dialog).fill('15000');
  await saveAndClose(dialog);
  expect(await listValue(page, 'Flat A')).toEqual({ value: 'PLN 515,000', asOf: `as of ${dateText(today)}` });
  await expect.poll(() => netWorth(page)).toBe('PLN 501,000');

  dialog = await openEdit(page, 'Roof');
  await valueCheckbox(dialog).uncheck();
  await saveAndClose(dialog);
  expect(await storedFlags(page, today.slice(0, 7), 'Roof')).toEqual([[[1_500_000, false]]]);
  expect(await listValue(page, 'Flat A')).toEqual({ value: 'PLN 500,000', asOf: 'as of 01/01/2024' });
  await expect.poll(() => netWorth(page)).toBe('PLN 486,000');

  dialog = await openEdit(page, 'Roof');
  await expect(valueCheckbox(dialog)).not.toBeChecked();
  await valueCheckbox(dialog).check();
  await saveAndClose(dialog);
  expect(await listValue(page, 'Flat A')).toEqual({ value: 'PLN 515,000', asOf: `as of ${dateText(today)}` });

  dialog = await openEdit(page, 'Roof');
  await dialog.getByRole('button', { name: 'Delete' }).click();
  await acceptConfirm(page, { title: 'Delete the transaction?', message: 'Delete for sure? You can undo it for a few seconds.', button: 'Delete' });
  await expect(dialog).toBeHidden();
  const toast = statusToast(page, 'Transaction deleted.');
  await expect(toast).toBeVisible();
  expect(await capitalised(page, flat)).toEqual([]);
  await expect.poll(() => netWorth(page)).toBe('PLN 501,000');
  await toast.getByRole('button', { name: 'Undo', exact: true }).click();
  await expect(statusToast(page, 'Restored.')).toBeVisible();
  expect(await capitalised(page, flat)).toEqual([[today, 1_500_000]]);
  expect(await listValue(page, 'Flat A')).toEqual({ value: 'PLN 515,000', asOf: `as of ${dateText(today)}` });
  expect(await historyOf(page, 'Flat A')).toEqual([`${dateText(today)} | ${texts.en.capitalised} Roof | +PLN 15,000`, `01/01/2024 | ${texts.en.manual} | PLN 500,000`]);
  await expect.poll(() => netWorth(page)).toBe('PLN 501,000');
});

test('CAPX-07 currencies: same currency adds the line amount, another one the base amount at the property-currency rate; no rate is refused', async ({ page }) => {
  const { account, renovation, flat } = await startEnglish(page);
  await invoke(page, 'set_rate', { currency: 'EUR', date: day(-11, 1), rate: 4 });
  const euro = await createAccount(page, 'Euro', 'EUR');
  const berlin = await createProperty(page, 'Berlin flat', { currency: 'EUR' });
  await saveValuation(page, berlin, '2024-01-01', 10_000_000);
  const date = day(-1, 10);

  await record(page, 'expense', account, date, 'Berlin kitchen', [{ amount: 4_000_000, category: renovation, asset: berlin, flag: true }]);
  await record(page, 'expense', euro, date, 'Berlin floor', [{ amount: 200_000, category: renovation, asset: berlin, flag: true }]);
  await record(page, 'expense', euro, date, 'Flat windows', [{ amount: 100_000, category: renovation, asset: flat, flag: true }]);

  expect(await listValue(page, 'Berlin flat')).toEqual({ value: '€112,000', asOf: `as of ${dateText(date)}` });
  expect(await shownValue(page, 'Flat A')).toEqual({ value: 'PLN 504,000', asOf: `as of ${dateText(date)}` });
  expect(await historyOf(page, 'Berlin flat')).toEqual([
    `${dateText(date)} | ${texts.en.capitalised} Berlin floor | +€2,000`,
    `${dateText(date)} | ${texts.en.capitalised} Berlin kitchen | +€10,000`,
    `01/01/2024 | ${texts.en.manual} | €100,000`,
  ]);
  await expect.poll(() => netWorth(page)).toBe('PLN 901,000');

  await invoke(page, 'set_rate', { currency: 'EUR', date: day(-11, 1), rate: 5 });
  expect(await listValue(page, 'Flat A')).toEqual({ value: 'PLN 504,000', asOf: `as of ${dateText(date)}` });
  expect(await capitalised(page, flat)).toEqual([[date, 400_000]]);
  expect(await capitalised(page, berlin)).toEqual([
    [date, 200_000],
    [date, 800_000],
  ]);

  const ny = await createProperty(page, 'NY flat', { currency: 'USD' });
  expect(await invokeResult(page, 'create_transaction', { input: transactionInput('expense', account, date, 'NY roof', [{ amount: 100_000, category: renovation, asset: ny, flag: true }]) })).toBe('missing_asset_rate');
  expect(await invokeResult(page, 'create_transaction', { input: transactionInput('expense', account, date, 'NY paint', [{ amount: 100_000, category: renovation, asset: ny }]) })).toBe('ok');
  expect(await storedFlags(page, date.slice(0, 7), 'NY roof')).toEqual([]);

  const dialog = await openQuickAdd(page);
  await fillTransaction(page, { amount: '1000', category: 'Renovation', description: 'NY windows' });
  await propertySelect(dialog).selectOption({ label: 'NY flat' });
  await valueCheckbox(dialog).check();
  await dialog.getByRole('button', { name: texts.en.save, exact: true }).click();
  await expect(dialog.getByRole('alert')).toHaveText(texts.en.missingAssetRate);
  await expect(dialog).toBeVisible();
  expect(await storedFlags(page, today.slice(0, 7), 'NY windows')).toEqual([]);
  expect(await capitalised(page, ny)).toEqual([]);
});

test('CAPX-08 the backend refuses a flag on an own-use home, an operating category, no property, an income or a vehicle; transfers ignore it; the UI shows the translated error', async ({ page }) => {
  const { account, renovation, flat, home, bills } = await startEnglish(page);
  const rent = await createCategory(page, 'income', 'Rent');
  const car = await createProperty(page, 'Car', { kind: 'vehicle' });
  const savings = await createAccount(page, 'Savings');
  const create = (input: unknown) => invokeResult(page, 'create_transaction', { input });

  expect(await create(transactionInput('expense', account, today, 'Own use', [{ amount: 1_000, category: renovation, asset: home, flag: true }]))).toBe('value_increase_not_allowed');
  expect(await create(transactionInput('expense', account, today, 'Operating', [{ amount: 1_000, category: bills, asset: flat, flag: true }]))).toBe('value_increase_not_allowed');
  expect(await create(transactionInput('expense', account, today, 'No property', [{ amount: 1_000, category: renovation, asset: null, flag: true }]))).toBe('value_increase_not_allowed');
  expect(await create(transactionInput('income', account, today, 'Income', [{ amount: 1_000, category: rent, asset: flat, flag: true }]))).toBe('value_increase_not_allowed');
  expect(await create(transactionInput('expense', account, today, 'Vehicle', [{ amount: 1_000, category: renovation, asset: car, flag: true }]))).toBe('value_increase_not_allowed');
  expect(
    await create(
      transactionInput('expense', account, today, 'Mixed split', [
        { amount: 1_000, category: renovation, asset: flat, flag: true },
        { amount: 1_000, category: renovation, asset: home, flag: true },
      ]),
    ),
  ).toBe('value_increase_not_allowed');
  expect(await create(transactionInput('transfer', account, today, 'Transfer', [{ amount: 1_000, category: renovation, asset: flat, flag: true }], savings))).toBe('ok');

  const valid = await record(page, 'expense', account, today, 'Valid', [{ amount: 1_000, category: renovation, asset: flat, flag: true }]);
  expect(await invokeResult(page, 'update_transaction', { id: valid, input: transactionInput('expense', account, today, 'Valid', [{ amount: 1_000, category: renovation, asset: home, flag: true }]) })).toBe(
    'value_increase_not_allowed',
  );
  const list = await invoke<{ description: string }[]>(page, 'list_transactions', { month: today.slice(0, 7) });
  expect(list.map((t) => t.description).sort()).toEqual(['Transfer', 'Valid']);
  expect(await capitalised(page, flat)).toEqual([[today, 1_000]]);
  expect(await capitalised(page, home)).toEqual([]);

  const dialog = await openQuickAdd(page);
  await fillTransaction(page, { amount: '500', category: 'Renovation', description: 'Stale role' });
  await propertySelect(dialog).selectOption({ label: 'Flat A' });
  await valueCheckbox(dialog).check();
  await setRole(page, flat, 'Flat A', 'own_use');
  await dialog.getByRole('button', { name: texts.en.save, exact: true }).click();
  await expect(dialog.getByRole('alert')).toHaveText(texts.en.notAllowed);
  await expect(dialog).toBeVisible();
  expect(await storedFlags(page, today.slice(0, 7), 'Stale role')).toEqual([]);
});

test('CAPX-09 a line stops counting when the property becomes own use and counts again as rental; a sold rental keeps the flag on edit', async ({ page }) => {
  const { account, renovation, flat } = await startEnglish(page);
  await record(page, 'expense', account, today, 'Kitchen', [{ amount: 2_000_000, category: renovation, asset: flat, flag: true }]);
  expect(await listValue(page, 'Flat A')).toEqual({ value: 'PLN 520,000', asOf: `as of ${dateText(today)}` });

  await setRole(page, flat, 'Flat A', 'own_use');
  expect(await listValue(page, 'Flat A')).toEqual({ value: 'PLN 500,000', asOf: 'as of 01/01/2024' });
  expect(await capitalised(page, flat)).toEqual([]);
  await setRole(page, flat, 'Flat A', 'rental');
  expect(await listValue(page, 'Flat A')).toEqual({ value: 'PLN 520,000', asOf: `as of ${dateText(today)}` });

  await invoke(page, 'dispose_property', { id: flat, input: { disposal: 'sold', date: today, price: 0, account_id: account, note: '' }, today });
  const dialog = await openEdit(page, 'Kitchen');
  await expect(propertySelect(dialog).locator('option:checked')).toHaveText('Flat A (sold)');
  await expect(valueCheckbox(dialog)).toBeChecked();
  await amountField(dialog).fill('25000');
  await saveAndClose(dialog);
  await expect(page.getByRole('alert')).toHaveCount(0);
  expect(await storedFlags(page, today.slice(0, 7), 'Kitchen')).toEqual([[[2_500_000, true]]]);
  expect(await capitalised(page, flat)).toEqual([[today, 2_500_000]]);
});

test('CAPX-10 with the Properties module off the checkbox is hidden and edits keep the stored flags', async ({ page }) => {
  const { account, renovation, flat, bills } = await startEnglish(page);
  let dialog = await openQuickAdd(page);
  await fillTransaction(page, { amount: '20000', category: 'Renovation', description: 'Kitchen' });
  await propertySelect(dialog).selectOption({ label: 'Flat A' });
  await valueCheckbox(dialog).check();
  await saveAndClose(dialog);
  await record(page, 'expense', account, today, 'Works', [
    { amount: 300_000, category: renovation, asset: flat, flag: true },
    { amount: 100_000, category: bills, asset: flat },
  ]);

  await setModule(page, false);
  dialog = await openEdit(page, 'Kitchen');
  await expect(dialog.getByRole('checkbox', { name: /increases property value/i })).toHaveCount(0);
  await expect(propertySelect(dialog)).toHaveCount(0);
  await amountField(dialog).fill('25000');
  await saveAndClose(dialog);
  dialog = await openEdit(page, 'Works');
  await expect(dialog.getByRole('checkbox', { name: /increases property value/i })).toHaveCount(0);
  await dialog.getByLabel(texts.en.description).fill('Works 2');
  await saveAndClose(dialog);

  const month = today.slice(0, 7);
  expect(await storedFlags(page, month, 'Kitchen')).toEqual([[[2_500_000, true]]]);
  expect(await storedFlags(page, month, 'Works 2')).toEqual([
    [
      [300_000, true],
      [100_000, false],
    ],
  ]);
  expect(await capitalised(page, flat)).toEqual([
    [today, 300_000],
    [today, 2_500_000],
  ]);

  await setModule(page, true);
  dialog = await openEdit(page, 'Kitchen');
  await expect(valueCheckbox(dialog)).toBeChecked();
  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();
  expect(await listValue(page, 'Flat A')).toEqual({ value: 'PLN 528,000', asOf: `as of ${dateText(today)}` });
});

test('CAPX-11 a recurring template copies the flag to every confirmed occurrence', async ({ page }) => {
  const { flat } = await startEnglish(page);
  const start = firstOfMonth(2);
  const dialog = await openQuickAdd(page);
  await fillTransaction(page, { amount: '1000', category: 'Renovation', description: 'Insulation', date: start, repeat: 'Every month' });
  await propertySelect(dialog).selectOption({ label: 'Flat A' });
  await valueCheckbox(dialog).check();
  await saveAndClose(dialog);
  await expect(page.getByRole('status').filter({ hasText: 'Earlier occurrences wait for confirmation in the Month view: 2.' })).toBeVisible();

  await goTo(page, texts.en.month);
  const pending = page.locator('section.pending .pending-row');
  await expect(pending).toHaveCount(2);
  await pending.first().getByRole('button', { name: 'Add', exact: true }).click();
  await expect(pending).toHaveCount(1);
  await pending.first().getByRole('button', { name: 'Add', exact: true }).click();
  await expect(pending).toHaveCount(0);

  expect(await capitalised(page, flat)).toEqual([
    [firstOfMonth(0), 100_000],
    [firstOfMonth(1), 100_000],
    [start, 100_000],
  ]);
  expect(await storedFlags(page, firstOfMonth(0).slice(0, 7), 'Insulation')).toEqual([[[100_000, true]]]);
  expect(await listValue(page, 'Flat A')).toEqual({ value: 'PLN 503,000', asOf: `as of ${dateText(firstOfMonth(0))}` });
});

test('CAPX-12 Polish labels: checkbox, hint, split line, history badge, detail badge and hint, error', async ({ page }) => {
  const { flat } = await startPolish(page);
  const t = texts.pl;

  let dialog = await openQuickAdd(page, 'pl');
  await amountField(dialog, 'pl').fill('20000');
  await pickCategory(dialog, 'Remont', 'pl');
  await dialog.getByLabel(t.description).fill('Nowa kuchnia');
  await propertySelect(dialog, 'pl').selectOption({ label: 'Mieszkanie' });
  await expect(valueCheckbox(dialog, 'pl')).toBeVisible();
  await expect(valueCheckbox(dialog, 'pl')).toHaveAccessibleDescription(t.hint);
  await expect(dialog.getByText(t.hint, { exact: true })).toBeVisible();
  await valueCheckbox(dialog, 'pl').check();
  await dialog.getByRole('button', { name: t.split }).click();
  await expect(lineCheckbox(dialog, 1, 'pl')).toBeChecked();
  await dialog.getByLabel(t.lineCategory(2)).selectOption({ label: 'Remont' });
  await lineProperty(dialog, 2, 'pl').selectOption({ label: 'Mieszkanie' });
  await expect(lineCheckbox(dialog, 2, 'pl')).toBeVisible();
  await dialog.getByRole('button', { name: t.unsplit }).click();
  await expect(valueCheckbox(dialog, 'pl')).toBeChecked();
  await saveAndClose(dialog, 'pl');

  expect(await historyOf(page, 'Mieszkanie', 'pl')).toEqual([`${dateText(today, 'pl')} | ${t.capitalised} Nowa kuchnia | +20 000 zł`, `01.01.2024 | ${t.manual} | 500 000 zł`]);
  expect(await shownValue(page, 'Mieszkanie', 'pl')).toEqual({ value: '520 000 zł', asOf: `z ${dateText(today, 'pl')}` });

  await openDetail(page, 'Mieszkanie', 'pl');
  await expect(page.getByText(t.capexHint, { exact: true })).toBeVisible();
  expect(await capexRows(page, 'pl')).toEqual([[dateText(today, 'pl'), `Nowa kuchnia Remont ${t.badge}`, '20 000 zł']]);
  await expect.poll(() => cards(page, 'pl').then((c) => c[t.yield])).toEqual(['0,0%', `wynik 12 mies. / wartość 520 000 zł z ${dateText(today, 'pl')}`]);
  await openDetail(page, 'Dom', 'pl');
  await expect(page.getByText(t.capexHint, { exact: true })).toHaveCount(0);

  dialog = await openQuickAdd(page, 'pl');
  await amountField(dialog, 'pl').fill('100');
  await pickCategory(dialog, 'Remont', 'pl');
  await propertySelect(dialog, 'pl').selectOption({ label: 'Mieszkanie' });
  await valueCheckbox(dialog, 'pl').check();
  await setRole(page, flat, 'Mieszkanie', 'own_use');
  await dialog.getByRole('button', { name: t.save, exact: true }).click();
  await expect(dialog.getByRole('alert')).toHaveText(t.notAllowed);
  await dialog.getByRole('button', { name: 'Zamknij', exact: true }).click();
  await expect(dialog).toBeHidden();

  await createProperty(page, 'Nowy Jork', { currency: 'USD' });
  dialog = await openQuickAdd(page, 'pl');
  await amountField(dialog, 'pl').fill('100');
  await pickCategory(dialog, 'Remont', 'pl');
  await propertySelect(dialog, 'pl').selectOption({ label: 'Nowy Jork' });
  await valueCheckbox(dialog, 'pl').check();
  await dialog.getByRole('button', { name: t.save, exact: true }).click();
  await expect(dialog.getByRole('alert')).toHaveText(t.missingAssetRate);
  await expect(dialog).toBeVisible();
});

test('CAPX-13 at 960x640 Quick add with the checkbox and four flagged split lines fits without horizontal overflow and keeps Save reachable', async ({ page }) => {
  const longName = 'Flat with a rather long name on the main street';
  await startEnglish(page, longName);
  await goTo(page, texts.en.month);
  await expect(page.getByRole('status')).toHaveCount(0);
  await page.setViewportSize({ width: 960, height: 640 });

  let dialog = await openQuickAdd(page);
  await amountField(dialog).fill('400');
  await pickCategory(dialog, 'Renovation');
  await propertySelect(dialog).selectOption({ label: longName });
  await dialog.getByLabel('Repeat').selectOption({ label: 'Every month' });
  await valueCheckbox(dialog).check();
  await expectHeaderAndSaveVisible(page, dialog);
  await expectInsideHorizontally(dialog, valueCheckbox(dialog));
  await expectInsideHorizontally(dialog, dialog.getByText(texts.en.hint, { exact: true }));
  await dialog.getByRole('button', { name: 'Close' }).click();
  await expect(dialog).toBeHidden();

  dialog = await openQuickAdd(page);
  await amountField(dialog).fill('400');
  await pickCategory(dialog, 'Renovation');
  await propertySelect(dialog).selectOption({ label: longName });
  await valueCheckbox(dialog).check();
  await dialog.getByLabel('Repeat').selectOption({ label: 'Every month' });
  await dialog.getByRole('button', { name: texts.en.split }).click();
  await dialog.getByLabel(texts.en.lineAmount(1)).fill('100');
  await dialog.getByRole('button', { name: texts.en.addLine }).click();
  await dialog.getByRole('button', { name: texts.en.addLine }).click();
  for (let n = 2; n <= 4; n++) {
    await dialog.getByLabel(texts.en.lineCategory(n)).selectOption({ label: 'Renovation' });
    await lineProperty(dialog, n).selectOption({ label: longName });
    await lineCheckbox(dialog, n).check();
  }
  await expectHeaderAndSaveVisible(page, dialog);
  const body = dialog.locator('.body');
  expect(await body.evaluate((element) => element.scrollWidth <= element.clientWidth + 1)).toBe(true);
  for (let n = 1; n <= 4; n++) {
    await expect(lineCheckbox(dialog, n)).toBeChecked();
    for (const control of [dialog.getByLabel(texts.en.lineCategory(n)), lineProperty(dialog, n), dialog.getByLabel(texts.en.lineAmount(n)), lineCheckbox(dialog, n)]) {
      await expectInsideHorizontally(body, control);
    }
  }
  await body.evaluate((element) => element.scrollTo(0, element.scrollHeight));
  await expectHeaderAndSaveVisible(page, dialog);
  await lineCheckbox(dialog, 4).scrollIntoViewIfNeeded();
  await expectUncovered(lineCheckbox(dialog, 4));
  await expectHeaderAndSaveVisible(page, dialog);
  await dialog.getByRole('button', { name: 'Close' }).click();
  await expect(dialog).toBeHidden();
});

test('CAPX-15 removing one of the last two split lines keeps the remaining line\'s "Increases property value" tick, also when editing a saved split (TST-027)', async ({ page }) => {
  const { account, bills, renovation, flat, home } = await startEnglish(page);

  let dialog = await openQuickAdd(page);
  await fillTransaction(page, { amount: '300', category: 'Bills', description: 'Kitchen' });
  await propertySelect(dialog).selectOption({ label: 'Home' });
  await dialog.getByRole('button', { name: texts.en.split }).click();
  await dialog.getByLabel(texts.en.lineAmount(1)).fill('100');
  await dialog.getByLabel(texts.en.lineCategory(2)).selectOption({ label: 'Renovation' });
  await lineProperty(dialog, 2).selectOption({ label: 'Flat A' });
  await dialog.getByLabel(texts.en.lineAmount(2)).fill('200');
  await lineCheckbox(dialog, 2).check();
  await dialog.getByRole('button', { name: 'Remove line 1' }).click();
  await expect(lineCheckbox(dialog, 1)).toHaveCount(0);
  await expect(propertySelect(dialog).locator('option:checked')).toHaveText('Flat A');
  await expect(valueCheckbox(dialog)).toBeChecked();
  await saveAndClose(dialog);
  expect(await storedFlags(page, today.slice(0, 7), 'Kitchen')).toEqual([[[30_000, true]]]);

  await record(page, 'expense', account, today, 'Roof', [
    { amount: 50_000, category: renovation, asset: flat, flag: true },
    { amount: 10_000, category: bills, asset: home },
  ]);
  dialog = await openEdit(page, 'Roof');
  await expect(lineCheckbox(dialog, 1)).toBeChecked();
  await dialog.getByRole('button', { name: 'Remove line 2' }).click();
  await expect(lineCheckbox(dialog, 1)).toHaveCount(0);
  await expect(propertySelect(dialog).locator('option:checked')).toHaveText('Flat A');
  await expect(valueCheckbox(dialog)).toBeChecked();
  await saveAndClose(dialog);
  expect(await storedFlags(page, today.slice(0, 7), 'Roof')).toEqual([[[60_000, true]]]);
  const values = await capitalised(page, flat);
  expect(values).toHaveLength(2);
  expect(values).toEqual(expect.arrayContaining([[today, 30_000], [today, 60_000]]));
});
