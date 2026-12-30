import { test, expect } from './fixtures';
import { fillTransaction, goTo, isoDate, kpi, startWithAccount } from './helpers';
import type { Locator, Page } from '@playwright/test';

type Language = 'en' | 'pl';

const texts = {
  en: {
    nav: 'Properties',
    month: 'Transactions',
    dashboard: 'Summary',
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
    notAllowed: 'Only a capital outlay assigned to a property can increase its value.',
    netWorth: 'Net worth',
    expenses: 'Expenses',
    dialog: (name: string) => `Valuations · ${name}`,
    history: 'Valuation history',
    manual: 'Valuation',
    capitalised: 'Increases value',
    capex: 'Capital outlays',
    capexHelp: 'Capital outlays are shown separately and are not part of costs or the result. An outlay marked “increases value” is added to the valuation.',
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
    month: 'Transakcje',
    dashboard: 'Podsumowanie',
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
    notAllowed: 'Wartość nieruchomości może zwiększyć tylko nakład inwestycyjny przypisany do nieruchomości.',
    netWorth: 'Majątek netto',
    expenses: 'Wydatki',
    dialog: (name: string) => `Wyceny · ${name}`,
    history: 'Historia wycen',
    manual: 'Wycena',
    capitalised: 'Zwiększa wartość',
    capex: 'Nakłady inwestycyjne',
    capexHelp: 'Nakłady inwestycyjne pokazujemy osobno, nie wchodzą do kosztów ani wyniku. Wydatek oznaczony „zwiększa wartość” dolicza się do wyceny.',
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

const now = new Date();
const today = isoDate(now);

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
  insurance: number;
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
  return { account: await accountId(page, 'PKO'), insurance: await categoryId(page, 'Insurance'), renovation, flat, home };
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

function capexToggle(page: Page, language: Language = 'en') {
  return page.getByRole('heading', { level: 2, name: texts[language].capex, exact: true }).getByRole('button', { name: texts[language].capex, exact: true });
}

async function openCapex(page: Page, language: Language = 'en') {
  const toggle = capexToggle(page, language);
  await expect(toggle).toBeVisible();
  if ((await toggle.getAttribute('aria-expanded')) !== 'true') await toggle.click();
  await expect(toggle).toHaveAttribute('aria-expanded', 'true');
}

async function capexRows(page: Page, language: Language = 'en') {
  await openCapex(page, language);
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

test('CAPX-02 the value checkbox shows only for a capital expense on a property (rental or own use); a flagged line raises the value from its date in the list, the history, net worth and the detail yield; an unflagged outlay does not', async ({ page }) => {
  const { account, renovation, flat } = await startEnglish(page);
  const rent = await createCategory(page, 'income', 'Rent');

  let dialog = await openQuickAdd(page);
  await amountField(dialog).fill('300');
  await expect(dialog.getByRole('button', { name: 'Renovation', exact: true })).toHaveCount(0);
  await propertySelect(dialog).selectOption({ label: 'Flat A' });
  await expect(valueCheckbox(dialog)).toHaveCount(0);
  await pickCategory(dialog, 'Renovation');
  await expect(valueCheckbox(dialog)).toBeVisible();
  await expect(valueCheckbox(dialog)).not.toBeChecked();
  await expect(valueCheckbox(dialog)).toHaveAccessibleDescription(texts.en.hint);
  await expect(dialog.getByText(texts.en.hint, { exact: true })).toBeVisible();

  await propertySelect(dialog).selectOption({ label: 'Home' });
  await expect(valueCheckbox(dialog)).toBeVisible();
  await expect(valueCheckbox(dialog)).not.toBeChecked();
  await propertySelect(dialog).selectOption({ label: 'Flat A' });
  await expect(valueCheckbox(dialog)).toBeVisible();

  await valueCheckbox(dialog).check();
  await pickCategory(dialog, 'Insurance');
  await expect(valueCheckbox(dialog)).toHaveCount(0);
  await pickCategory(dialog, 'Renovation');
  await expect(valueCheckbox(dialog)).not.toBeChecked();

  await valueCheckbox(dialog).check();
  await propertySelect(dialog).selectOption({ label: 'No property' });
  await expect(valueCheckbox(dialog)).toHaveCount(0);
  await expect(dialog.getByRole('button', { name: 'Renovation', exact: true })).toHaveCount(0);
  await propertySelect(dialog).selectOption({ label: 'Flat A' });
  await expect(valueCheckbox(dialog)).toHaveCount(0);
  await pickCategory(dialog, 'Renovation');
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
  await propertySelect(dialog).selectOption({ label: 'Flat A' });
  await pickCategory(dialog, 'Renovation');
  await valueCheckbox(dialog).check();
  await dialog.getByRole('button', { name: texts.en.split }).click();
  await expect(valueCheckbox(dialog)).toHaveCount(0);
  await expect(lineCheckbox(dialog, 1)).toBeChecked();
  await expect(lineCheckbox(dialog, 2)).toHaveCount(0);
  await lineProperty(dialog, 2).selectOption({ label: 'Flat A' });
  await expect(lineCheckbox(dialog, 2)).toHaveCount(0);
  await dialog.getByLabel(texts.en.lineCategory(2)).selectOption({ label: 'Renovation' });
  await expect(lineCheckbox(dialog, 2)).toBeVisible();
  await expect(lineCheckbox(dialog, 2)).not.toBeChecked();
  await lineCheckbox(dialog, 2).check();
  await lineProperty(dialog, 2).selectOption({ label: 'Home' });
  await expect(lineCheckbox(dialog, 2)).toBeVisible();
  await lineProperty(dialog, 2).selectOption({ label: 'No property' });
  await expect(lineCheckbox(dialog, 2)).toHaveCount(0);

  await dialog.getByLabel(texts.en.lineCategory(1)).selectOption({ label: 'Insurance' });
  await expect(lineCheckbox(dialog, 1)).toHaveCount(0);
  await dialog.getByLabel(texts.en.lineCategory(1)).selectOption({ label: 'Renovation' });
  await expect(lineCheckbox(dialog, 1)).not.toBeChecked();
  await lineCheckbox(dialog, 1).check();
  await dialog.getByRole('button', { name: texts.en.unsplit }).click();
  await expect(lineCheckbox(dialog, 1)).toHaveCount(0);
  await expect(valueCheckbox(dialog)).toBeChecked();
  await dialog.getByRole('button', { name: 'Close' }).click();
  await expect(dialog).toBeHidden();

  await record(page, 'income', account, today, 'Rent', [{ amount: 5_200_000, category: rent, asset: flat }]);
  await record(page, 'expense', account, today, 'Paint', [{ amount: 100_000, category: renovation, asset: flat }]);
  await goTo(page, texts.en.dashboard);
  await expect.poll(() => netWorth(page)).toBe('PLN 552,000');
  expect(await listValue(page, 'Flat A')).toEqual({ value: 'PLN 500,000', asOf: 'as of 01/01/2024' });

  dialog = await openQuickAdd(page);
  await propertySelect(dialog).selectOption({ label: 'Flat A' });
  await fillTransaction(page, { amount: '20000', category: 'Renovation', description: 'New kitchen' });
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
    [texts.en.result]: ['+PLN 52,000'],
    [texts.en.yield]: ['10.0%', `12-month result / value PLN 520,000 as of ${dateText(today)}`],
  });
  await expect(page.getByRole('button', { name: texts.en.capexHelp, exact: true })).toBeVisible();
  await expect(capexToggle(page)).toHaveAttribute('aria-expanded', 'false');
  await expect(page.getByRole('table', { name: texts.en.capex, exact: true })).toHaveCount(0);
  await expect(capexToggle(page)).toHaveAccessibleDescription(/^2 outlays · PLN\s21,000$/);
  expect((await capexRows(page)).sort()).toEqual(
    [
      [dateText(today), `New kitchen Renovation ${texts.en.badge}`, 'PLN 20,000'],
      [dateText(today), 'Paint Renovation', 'PLN 1,000'],
    ].sort(),
  );

  await openDetail(page, 'Home');
  await expect(page.getByRole('heading', { level: 2, name: texts.en.capex, exact: true })).toBeVisible();
  await expect(page.getByRole('button', { name: texts.en.capexHelp, exact: true })).toBeVisible();
});

test('CAPX-03 split mode: only the flagged lines count, each as its own history row; editing loads and adds flags', async ({ page }) => {
  const { flat } = await startEnglish(page);

  let dialog = await openQuickAdd(page);
  await propertySelect(dialog).selectOption({ label: 'Flat A' });
  await fillTransaction(page, { amount: '16000', category: 'Renovation', description: 'Works' });
  await valueCheckbox(dialog).check();
  await dialog.getByRole('button', { name: texts.en.split }).click();
  await dialog.getByLabel(texts.en.lineAmount(1)).fill('10000');
  await lineProperty(dialog, 2).selectOption({ label: 'Flat A' });
  await dialog.getByLabel(texts.en.lineCategory(2)).selectOption({ label: 'Renovation' });
  await dialog.getByLabel(texts.en.lineAmount(2)).fill('5000');
  await dialog.getByRole('button', { name: texts.en.addLine }).click();
  await dialog.getByLabel(texts.en.lineAmount(3)).fill('1000');
  await lineProperty(dialog, 3).selectOption({ label: 'Flat A' });
  await dialog.getByLabel(texts.en.lineCategory(3)).selectOption({ label: 'Insurance' });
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

test('CAPX-10 with the Properties module off the checkbox is hidden and edits keep the stored flags', async ({ page }) => {
  const { account, renovation, flat, insurance } = await startEnglish(page);
  let dialog = await openQuickAdd(page);
  await propertySelect(dialog).selectOption({ label: 'Flat A' });
  await fillTransaction(page, { amount: '20000', category: 'Renovation', description: 'Kitchen' });
  await valueCheckbox(dialog).check();
  await saveAndClose(dialog);
  await record(page, 'expense', account, today, 'Works', [
    { amount: 300_000, category: renovation, asset: flat, flag: true },
    { amount: 100_000, category: insurance, asset: flat },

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
