import { test, expect } from './fixtures';
import { acceptConfirm, cancelConfirm, chooseFilterProperty, goTo, isoDate, kpi, monthInText, periodSelect, quickAdd, startWithAccount } from './helpers';
import type { Locator, Page } from '@playwright/test';

type Language = 'en' | 'pl';
type Disposal = 'sold' | 'handed_over';

const texts = {
  en: {
    settings: 'Settings',
    toggle: /^Properties/,
    properties: 'Properties',
    month: 'Transactions',
    dashboard: 'Summary',
    rental: 'Rental',
    ownUse: 'Own use',
    disposedGroup: 'Sold and handed over',
    disposedHeaders: ['Name', 'Status', /Actions/],
    edit: (name: string) => `Edit: ${name}`,
    undoSale: (name: string) => `Undo sale: ${name}`,
    undoHandOver: (name: string) => `Undo hand-over: ${name}`,
    sellTitle: 'Sell property',
    handOverTitle: 'Hand over property',
    sellDialog: 'Sale',
    handOverDialog: 'Hand-over',
    saleDate: 'Sale date',
    handOverDate: 'Hand-over date',
    price: (currency: string) => `Sale price (${currency})`,
    account: 'To account',
    note: 'Note (optional)',
    sellSubmit: 'Sell',
    handOverSubmit: 'Hand over',
    cancel: 'Cancel',
    sold: (name: string) => `Sold: ${name}.`,
    handedOver: (name: string) => `Handed over: ${name}.`,
    undone: (name: string) => `Undone: ${name}. The property is back on the list.`,
    undoSaleConfirm: (name: string) => `Undo the sale of ${name}?`,
    undoSaleConfirmMessage: 'The sale transaction will be deleted.',
    undoLabel: 'Undo',
    soldStatus: (date: string, price: string) => `sold on ${date} for ${price}`,
    handedOverStatus: (date: string) => `handed over on ${date}`,
    detailSold: (date: string, price: string) => `Sold on ${date} for ${price}`,
    detailHandedOver: (date: string) => `Handed over on ${date}`,
    result: 'result',
    costs: 'costs',
    saleDescription: (name: string) => `Sale: ${name}`,
    saleLine: 'Property sale',
    saleHint: 'Open the property. The sale can be undone in the list of properties.',
    soldSuffix: (name: string) => `${name} (sold)`,
    handedOverSuffix: (name: string) => `${name} (handed over)`,
    missingRate: "This account's currency has no exchange rate. Add one under Accounts & rates.",
    assetArchived: 'This property was sold or handed over. Choose another one, or undo the sale or hand-over in Properties.',
    anyProperty: 'Any',
    onlyProperties: 'Properties only',
    noProperty: 'No property',
    summary: 'Month summary',
  },
  pl: {
    settings: 'Ustawienia',
    toggle: /^Nieruchomości/,
    properties: 'Nieruchomości',
    month: 'Transakcje',
    dashboard: 'Podsumowanie',
    rental: 'Na wynajem',
    ownUse: 'Do własnego użytku',
    disposedGroup: 'Sprzedane i przekazane',
    disposedHeaders: ['Nazwa', 'Stan', /Akcje/],
    edit: (name: string) => `Edytuj: ${name}`,
    undoSale: (name: string) => `Cofnij sprzedaż: ${name}`,
    undoHandOver: (name: string) => `Cofnij przekazanie: ${name}`,
    sellTitle: 'Sprzedaj nieruchomość',
    handOverTitle: 'Przekaż nieruchomość',
    sellDialog: 'Sprzedaż',
    handOverDialog: 'Przekazanie',
    saleDate: 'Data sprzedaży',
    handOverDate: 'Data przekazania',
    price: (currency: string) => `Cena sprzedaży (${currency})`,
    account: 'Na konto',
    note: 'Notatka (opcjonalnie)',
    sellSubmit: 'Sprzedaj',
    handOverSubmit: 'Przekaż',
    cancel: 'Anuluj',
    sold: (name: string) => `Sprzedano: ${name}.`,
    handedOver: (name: string) => `Przekazano: ${name}.`,
    undone: (name: string) => `Cofnięto: ${name}. Nieruchomość wróciła na listę.`,
    undoSaleConfirm: (name: string) => `Czy na pewno chcesz cofnąć sprzedaż nieruchomości ${name}?`,
    undoSaleConfirmMessage: 'Transakcja sprzedaży zostanie usunięta.',
    undoLabel: 'Cofnij',
    soldStatus: (date: string, price: string) => `sprzedana ${date} za ${price}`,
    handedOverStatus: (date: string) => `przekazana ${date}`,
    detailSold: (date: string, price: string) => `Sprzedana ${date} za ${price}`,
    detailHandedOver: (date: string) => `Przekazana ${date}`,
    result: 'wynik',
    costs: 'koszty',
    saleDescription: (name: string) => `Sprzedaż: ${name}`,
    saleLine: 'Sprzedaż nieruchomości',
    saleHint: 'Otwórz nieruchomość. Sprzedaż można cofnąć na liście nieruchomości.',
    soldSuffix: (name: string) => `${name} (sprzedana)`,
    handedOverSuffix: (name: string) => `${name} (przekazana)`,
    missingRate: 'Brak kursu dla waluty tego konta. Dodaj kurs w zakładce Konta i kursy.',
    assetArchived: 'Ta nieruchomość została sprzedana lub przekazana. Wybierz inną albo cofnij sprzedaż lub przekazanie w Nieruchomościach.',
    anyProperty: 'Dowolna',
    onlyProperties: 'Tylko nieruchomości',
    noProperty: 'Bez nieruchomości',
    summary: 'Podsumowanie miesiąca',
  },
};

const en = texts.en;
type Invoke = { __TAURI_INTERNALS__: { invoke: (cmd: string, args: unknown) => Promise<unknown> } };

async function invoke<T>(page: Page, command: string, args: Record<string, unknown> = {}): Promise<T> {
  return page.evaluate(({ command, args }) => (window as unknown as Invoke).__TAURI_INTERNALS__.invoke(command, args), { command, args }) as Promise<T>;
}

async function invokeError(page: Page, command: string, args: Record<string, unknown> = {}): Promise<string> {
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
const year = now.getFullYear();

function day(monthOffset: number, dayOfMonth: number) {
  return isoDate(new Date(now.getFullYear(), now.getMonth() + monthOffset, dayOfMonth));
}

function monthKey(offset: number) {
  return day(offset, 1).slice(0, 7);
}

function dateText(iso: string, language: Language = 'en') {
  const [y, m, d] = iso.split('-');
  return language === 'en' ? `${d}/${m}/${y}` : `${d}.${m}.${y}`;
}

function normalise(text: string | null | undefined) {
  return (text ?? '').replace(/\s+/g, ' ').trim();
}

function spaced(text: string) {
  return new RegExp(`^${text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&').replace(/ /g, '\\s')}$`);
}

interface AccountRow {
  id: number;
  name: string;
  balance: number;
  current_balance: number;
}

interface AssetRow {
  id: number;
  name: string;
  archived: boolean;
  disposal: Disposal | null;
  disposed_on: string | null;
  sale_price: number | null;
  sale_account_id: number | null;
  sale_account_name: string | null;
  sale_currency: string | null;
  disposal_note: string;
}

interface TransactionRow {
  id: number;
  kind: string;
  date: string;
  description: string;
  account_id: number;
  amount: number;
  base_amount: number;
  sale_asset_id: number | null;
  booking: string | null;
  booking_asset_id: number | null;
  lines: unknown[];
}

interface YearMonth {
  month: string;
  income: number;
  operating_expenses: number;
  capital_expenses: number;
  net_worth: number | null;
  net_worth_change: number | null;
  funds?: number;
  funds_change?: number;
}

interface Summary {
  net_worth_change: number;
  income: number;
  operating_expenses: number;
  capital_expenses: number;
  result: number;
  cash_flow: number;
  savings_rate: number | null;
  net_worth: number;
  funds?: number;
  funds_change?: number;
}

async function accounts(page: Page, month = monthKey(0)) {
  return invoke<AccountRow[]>(page, 'list_accounts', { month });
}

async function accountId(page: Page, name: string) {
  return (await accounts(page)).find((a) => a.name === name)!.id;
}

async function balance(page: Page, name: string, month = monthKey(0)) {
  return (await accounts(page, month)).find((a) => a.name === name)!.balance;
}

async function createAccount(page: Page, name: string, options: { currency?: string; type?: string; opening?: number } = {}) {
  return invoke<number>(page, 'create_account', {
    input: {
      name,
      type: options.type ?? 'current',
      loan_direction: options.type === 'loan' ? 'borrowed' : null,
      counterparty: null,
      due_date: null,
      currency: options.currency ?? 'PLN',
      opening_balance: options.opening ?? 0,
      opening_date: day(-15, 1),
      notes: '',
    },
  });
}

async function createProperty(page: Page, name: string, role: 'rental' | 'own_use' | 'vehicle' = 'rental') {
  return invoke<number>(page, 'create_asset', {
    input: { kind: role === 'vehicle' ? 'vehicle' : 'real_estate', role, name, purchase_date: null, purchase_price: null, currency: 'PLN', notes: '' },
  });
}

async function valuation(page: Page, assetId: number, date: string, value: number) {
  await invoke(page, 'save_asset_valuation', { assetId, originalDate: null, date, value, today });
}

async function categoryId(page: Page, name: string, kind: 'income' | 'expense' = 'expense') {
  const categories = await invoke<{ id: number; name: string; kind: string }[]>(page, 'list_categories');
  return categories.find((c) => c.name === name && c.kind === kind)!.id;
}

async function createCategory(page: Page, kind: 'income' | 'expense', name: string) {
  return invoke<number>(page, 'create_category', { kind, name, expenseClass: kind === 'expense' ? 'operating' : null });
}

type Line = [amount: number, category: number, asset: number | null];

function transactionInput(kind: 'income' | 'expense', account: number, date: string, description: string, lines: Line[]) {
  return {
    kind,
    date,
    description,
    account_id: account,
    to_account_id: null,
    amount: lines.reduce((sum, [amount]) => sum + amount, 0),
    amount_to: null,
    lines: lines.map(([amount, category, asset]) => ({ amount, category_id: category, asset_id: asset })),
  };
}

async function record(page: Page, kind: 'income' | 'expense', account: number, date: string, description: string, lines: Line[]) {
  return invoke<number>(page, 'create_transaction', { input: transactionInput(kind, account, date, description, lines) });
}

function disposalInput(disposal: Disposal, date: string, price: number | null = null, account: number | null = null, note = '') {
  return { disposal, date, price, account_id: account, note };
}

async function dispose(page: Page, id: number, disposal: Disposal, date: string, price: number | null = null, account: number | null = null, note = '') {
  return invokeError(page, 'dispose_property', { id, input: disposalInput(disposal, date, price, account, note), today });
}

async function asset(page: Page, name: string) {
  return (await invoke<AssetRow[]>(page, 'list_assets', { includeArchived: true })).find((a) => a.name === name)!;
}

async function transactions(page: Page, month = monthKey(0), assetId: number | null = null) {
  return invoke<TransactionRow[]>(page, 'list_transactions', { month, assetId });
}

async function summary(page: Page, month = monthKey(0)) {
  return invoke<Summary>(page, 'month_summary', { month });
}

function figures(s: Summary | YearMonth) {
  const { net_worth: _, net_worth_change: __, funds: ___, funds_change: ____, ...rest } = s;
  return rest;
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
  await goTo(page, texts[language].properties);
  await expect(page.getByRole('heading', { level: 1, name: texts[language].properties, exact: true })).toBeVisible();
}

async function openMonth(page: Page, language: Language = 'en') {
  await goTo(page, texts[language].month);
  await expect(page.locator('section.list')).toBeVisible();
}

async function refreshKpi(page: Page, language: Language = 'en') {
  const label = normalise(await periodSelect(page).locator('option:checked').innerText());
  await page.getByRole('button', { name: language === 'en' ? 'Previous month' : 'Poprzedni miesiąc', exact: true }).click();
  await page.getByRole('button', { name: language === 'en' ? 'Next month' : 'Następny miesiąc', exact: true }).click();
  await expect(periodSelect(page).locator('option:checked')).toHaveText(label);
}

function group(page: Page, name: string) {
  return page.getByRole('region', { name, exact: true });
}

function row(scope: Page | Locator, name: string, language: Language = 'en') {
  const page = 'goto' in scope ? scope : scope.page();
  return scope.getByRole('row').filter({ has: page.getByRole('button', { name: texts[language].edit(name), exact: true }) });
}

function statusCell(rowLocator: Locator) {
  return rowLocator.getByRole('cell').nth(0);
}

function monthCells(rowLocator: Locator) {
  return rowLocator.locator('td.num.month-cell');
}

function pickedCell(rowLocator: Locator) {
  return rowLocator.locator('td.num.picked');
}

function dashes(count: number) {
  return Array.from({ length: count }, () => '–');
}

async function groupNames(page: Page) {
  return (await page.locator('section.group > h2').allInnerTexts()).map((text) => text.trim());
}

function toast(page: Page, text: string) {
  return page.getByRole('status').filter({ hasText: text }).last();
}

function undoSaleConfirm(name: string, language: Language = 'en') {
  return { title: texts[language].undoSaleConfirm(name), message: texts[language].undoSaleConfirmMessage, button: texts[language].undoLabel };
}

function sellDialog(page: Page, language: Language = 'en') {
  return page.getByRole('dialog', { name: new RegExp(`^${texts[language].sellDialog} · .+$`) });
}

function handOverDialog(page: Page, language: Language = 'en') {
  return page.getByRole('dialog', { name: new RegExp(`^${texts[language].handOverDialog} · .+$`) });
}

function accountSelect(dialog: Locator, language: Language = 'en') {
  return dialog.getByRole('combobox', { name: texts[language].account });
}

function priceField(dialog: Locator, currency: string, language: Language = 'en') {
  return dialog.getByLabel(texts[language].price(currency), { exact: true });
}

async function optionTexts(select: Locator) {
  return (await select.locator('option').allTextContents()).map(normalise);
}

async function chosen(select: Locator) {
  return normalise(await select.evaluate((element) => (element as HTMLSelectElement).selectedOptions[0]?.textContent ?? ''));
}

async function openDetail(page: Page, name: string, language: Language = 'en') {
  await openProperties(page, language);
  await page.getByRole('link', { name, exact: true }).first().click();
  await expect(page.getByRole('heading', { level: 1, name, exact: true })).toBeVisible();
}

function detailButton(page: Page, kind: 'sell' | 'handOver', language: Language = 'en') {
  return page.getByRole('button', { name: texts[language][kind === 'sell' ? 'sellTitle' : 'handOverTitle'], exact: true });
}

async function sellInUi(page: Page, name: string, price: string, options: { account?: string; date?: string; note?: string; currency?: string; language?: Language } = {}) {
  const language = options.language ?? 'en';
  const t = texts[language];
  await openDetail(page, name, language);
  await detailButton(page, 'sell', language).click();
  const dialog = sellDialog(page, language);
  await expect(dialog).toBeVisible();
  if (options.account) await accountSelect(dialog, language).selectOption({ label: options.account });
  if (options.date) await dialog.getByLabel(t.saleDate, { exact: true }).fill(options.date);
  await priceField(dialog, options.currency ?? 'PLN', language).fill(price);
  if (options.note !== undefined) await dialog.getByLabel(t.note, { exact: true }).fill(options.note);
  await dialog.getByRole('button', { name: t.sellSubmit, exact: true }).click();
  await expect(dialog).toBeHidden();
  await expect(toast(page, t.sold(name))).toBeVisible();
}

function saleRow(page: Page, description: string) {
  return page.locator('section.list a.row').filter({ has: page.locator('.what strong', { hasText: new RegExp(`^${description}$`) }) });
}

function buttonRow(page: Page, description: string) {
  return page.locator('section.list button.row').filter({ has: page.locator('.what strong', { hasText: new RegExp(`^${description}$`) }) });
}

async function monthRows(page: Page) {
  return page.locator('section.list .row').evaluateAll((rows) =>
    rows.map((element) => {
      const text = (node: Element | null) => (node?.textContent ?? '').replace(/\s+/g, ' ').trim();
      return [element.tagName.toLowerCase(), text(element.querySelector('.what strong')), text(element.querySelector('.what small')), text(element.querySelector('.amt strong'))].join(' | ');
    }),
  );
}

async function dayTotals(page: Page) {
  return page.locator('section.list .day').evaluateAll((days) => days.map((d) => (d.children[1]?.textContent ?? '').replace(/\s+/g, ' ').trim()));
}

async function dashboardCards(page: Page) {
  return page.locator('.kpis').evaluate((row) => {
    const text = (element: Element) => (element as HTMLElement).innerText.replace(/\s+/g, ' ').trim();
    return [...row.querySelectorAll(':scope > .kpi')].flatMap((card) =>
      card.classList.contains('flows') ? [...card.querySelectorAll('.flow')].map((flow) => [...flow.children].map(text)) : [[...card.children].map(text)],
    );
  });
}

function flowsPeriod(page: Page) {
  return page.locator('.kpis .flows .period');
}

async function kpiTexts(page: Page) {
  const values: Record<string, string> = {};
  for (const name of ['Income', 'Expenses', 'Balance', 'Savings rate']) values[name] = normalise(await kpi(page, name).innerText());
  return values;
}

async function seedFlat(page: Page, account: number) {
  const flat = await createProperty(page, 'Flat A');
  await valuation(page, flat, day(-6, 1), 50_000_000);
  const rent = await createCategory(page, 'income', 'Rent');
  const bills = await categoryId(page, 'Water');
  await record(page, 'income', account, today, 'Tenant rent', [[200_000, rent, flat]]);
  await record(page, 'expense', account, today, 'Water bill', [[30_000, bills, flat]]);
  return { flat, rent, bills };
}

test('DISP-01 selling a property from its detail page: the buttons only there, the dialog, the account list, the toast, the status line and the sold row with the undo icon', async ({ page }) => {
  const pko = await startEnglish(page);
  const { flat } = await seedFlat(page, pko);
  await createAccount(page, 'Savings');
  await createAccount(page, 'Mortgage', { type: 'loan' });
  const old = await createAccount(page, 'Old account');
  await invoke(page, 'set_account_archived', { id: old, archived: true });
  await createAccount(page, 'Euro', { currency: 'EUR' });
  await openProperties(page);
  await expect(page.getByRole('button', { name: /^(Sell|Hand over)/ })).toHaveCount(0);
  await openDetail(page, 'Flat A');
  await expect(page).toHaveURL(new RegExp(`/properties/${flat}$`));
  await refreshKpi(page);
  await expect(kpi(page, 'Net worth')).toHaveText(spaced('PLN 502,700'));
  const kpiBefore = await kpiTexts(page);

  const opener = detailButton(page, 'sell');
  await expect(opener).toHaveText('Sell property');
  await expect(detailButton(page, 'handOver')).toHaveText('Hand over property');
  await opener.click();
  const dialog = sellDialog(page);
  await expect(dialog).toBeVisible();
  await expect(dialog).toHaveAttribute('aria-modal', 'true');
  await expect(dialog).toHaveAccessibleName('Sale · Flat A');
  await expect(dialog.getByRole('button', { name: en.sellSubmit, exact: true })).toHaveText(/^Sell\s*\(Enter\)$/);
  await expect(dialog.getByText(/^The sale price goes to the chosen account/)).toHaveCount(0);
  const date = dialog.getByLabel(en.saleDate, { exact: true });
  await expect(date).toBeFocused();
  await expect(date).toHaveValue(today);
  await expect(date).toHaveAttribute('max', today);
  await expect(priceField(dialog, 'PLN')).toHaveValue('');
  const options = await optionTexts(accountSelect(dialog));
  expect([...options].sort()).toEqual(['Euro · EUR', 'PKO · PLN', 'Savings · PLN']);
  expect(await chosen(accountSelect(dialog))).toBe(options[0]);
  await expect(dialog.getByLabel(en.note, { exact: true })).toHaveValue('');
  await dialog.getByRole('button', { name: en.cancel, exact: true }).click();
  await expect(dialog).toBeHidden();
  await expect(opener).toBeFocused();
  await opener.click();
  await expect(dialog).toBeVisible();

  await accountSelect(dialog).selectOption({ label: 'Euro · EUR' });
  await expect(priceField(dialog, 'EUR')).toBeVisible();
  await accountSelect(dialog).selectOption({ label: 'Savings · PLN' });
  await expect(priceField(dialog, 'PLN')).toBeVisible();
  await priceField(dialog, 'PLN').fill('600000');
  await dialog.getByLabel(en.note, { exact: true }).fill('Buyer paid in full');
  await dialog.getByRole('button', { name: en.sellSubmit, exact: true }).click();
  await expect(dialog).toBeHidden();
  await expect(toast(page, en.sold('Flat A'))).toBeVisible();
  await expect(page.getByRole('heading', { level: 1, name: 'Flat A', exact: true })).toBeFocused();
  await expect(page.locator('.disposal-status strong')).toHaveText(spaced(en.detailSold(dateText(today), 'PLN 600,000')));
  await expect(page.locator('.disposal-status')).toContainText('Buyer paid in full');
  await expect(detailButton(page, 'sell')).toHaveCount(0);
  await expect(detailButton(page, 'handOver')).toHaveCount(0);
  await expect(kpi(page, 'Net worth')).toHaveText(spaced('PLN 602,700'));
  expect(await kpiTexts(page)).toEqual(kpiBefore);

  await openProperties(page);
  expect(await groupNames(page)).toEqual([en.rental, en.disposedGroup]);
  await expect(pickedCell(row(group(page, en.rental), 'Flat A'))).toHaveText('+1,700');
  const disposed = group(page, en.disposedGroup);
  await expect(disposed.getByRole('columnheader')).toHaveText(en.disposedHeaders);
  await expect(disposed.locator('td.num')).toHaveCount(0);
  await expect(disposed).not.toContainText('+1,700');
  await expect(disposed.getByRole('button', { name: /^Valuations · / })).toHaveCount(0);
  const soldRow = row(disposed, 'Flat A');
  await expect(soldRow.getByRole('rowheader')).toContainText('Apartment · Rental');
  await expect(statusCell(soldRow).locator('.status')).toHaveText(spaced(en.soldStatus(dateText(today), 'PLN 600,000')));
  await expect(statusCell(soldRow).locator('.sub')).toHaveText('Buyer paid in full');
  await expect(soldRow.getByRole('button')).toHaveCount(2);
  const undo = soldRow.getByRole('button', { name: en.undoSale('Flat A'), exact: true });
  await expect(undo).toHaveAttribute('title', 'Undo sale');
  await expect(undo).toHaveText('');

  await expect(kpi(page, 'Net worth')).toHaveText(spaced('PLN 602,700'));
  expect(await balance(page, 'Savings')).toBe(60_000_000);
  const stored = await asset(page, 'Flat A');
  expect(stored).toMatchObject({ archived: true, disposal: 'sold', disposed_on: today, sale_price: 60_000_000, sale_account_name: 'Savings', sale_currency: 'PLN', disposal_note: 'Buyer paid in full' });
});

test('DISP-02 the sale is booked on the account but is never income: KPI, dashboard, budget, property figures, month view, filter, suggestions and the lock', async ({ page }) => {
  const pko = await startEnglish(page);
  const { flat, bills } = await seedFlat(page, pko);
  const savings = await createAccount(page, 'Savings');
  const food = await categoryId(page, 'Food');
  await invoke(page, 'set_budget', { month: monthKey(0), categoryId: food, planned: 50_000 });
  await record(page, 'expense', pko, day(-1, 10), 'Sale fee', [[1_000, await categoryId(page, 'Bills'), null]]);
  await invoke(page, 'create_bill_schedule', {
    input: { asset_id: flat, category_id: bills, frequency: 'monthly', due_day: 28, expected_amount: null, grace_days: 0, active_from: monthKey(-2) },
  });

  await goTo(page, en.dashboard);
  await refreshKpi(page);
  await expect(flowsPeriod(page)).toHaveText(monthInText(monthKey(0)));
  const cardsBefore = (await dashboardCards(page)).slice(0, 3);
  const kpiBefore = await kpiTexts(page);
  const summaryBefore = await summary(page);
  const yearBefore = (await invoke<YearMonth[]>(page, 'range_months', { fromMonth: `${year}-01`, toMonth: `${year}-12`, filter: {} })).map(figures);
  const flatYearBefore = await invoke<YearMonth[]>(page, 'range_months', { fromMonth: `${year}-01`, toMonth: `${year}-12`, filter: { asset_id: flat } });
  const propertyMonthBefore = await invoke(page, 'property_month', { fromMonth: monthKey(0), toMonth: monthKey(0) });
  const budgetBefore = await invoke(page, 'budget', { month: monthKey(0) });
  const detailBefore = await invoke<{ totals: unknown }>(page, 'property_detail', { assetId: flat, month: monthKey(0) });
  const boardBefore = await invoke<{ rows: { cells: unknown[] }[] }>(page, 'bills_board', { month: monthKey(0), periods: 6, today });

  expect(await dispose(page, flat, 'sold', today, 60_000_000, savings)).toBe('ok');

  const summaryAfter = await summary(page);
  expect(figures(summaryAfter)).toEqual(figures(summaryBefore));
  expect(summaryAfter.net_worth - summaryBefore.net_worth).toBe(60_000_000 - 50_000_000);
  expect(summaryAfter.funds! - summaryBefore.funds!).toBe(60_000_000);
  expect((await invoke<YearMonth[]>(page, 'range_months', { fromMonth: `${year}-01`, toMonth: `${year}-12`, filter: {} })).map(figures)).toEqual(yearBefore);
  expect((await invoke<YearMonth[]>(page, 'range_months', { fromMonth: `${year}-01`, toMonth: `${year}-12`, filter: { asset_id: flat } })).map(figures)).toEqual(flatYearBefore.map(figures));
  expect(await invoke(page, 'property_month', { fromMonth: monthKey(0), toMonth: monthKey(0) })).toEqual(propertyMonthBefore);
  expect(await invoke(page, 'budget', { month: monthKey(0) })).toEqual(budgetBefore);
  expect((await invoke<{ totals: unknown }>(page, 'property_detail', { assetId: flat, month: monthKey(0) })).totals).toEqual(detailBefore.totals);
  const boardAfter = await invoke<{ rows: unknown[] }>(page, 'bills_board', { month: monthKey(0), periods: 6, today });
  expect(boardBefore.rows).toHaveLength(1);
  expect(boardAfter.rows).toEqual([]);
  const schedules = await invoke<{ active_to: string | null }[]>(page, 'list_bill_schedules', { assetId: flat, month: monthKey(0), today });
  expect(schedules.map((s) => s.active_to)).toEqual([null]);

  const listed = await transactions(page);
  const sale = listed.find((t) => t.sale_asset_id !== null)!;
  expect(sale).toMatchObject({ kind: 'income', date: today, description: en.saleDescription('Flat A'), account_id: savings, amount: 60_000_000, base_amount: 60_000_000, sale_asset_id: flat, booking: 'sale', booking_asset_id: flat, lines: [] });
  expect(listed.filter((t) => t.sale_asset_id !== null)).toHaveLength(1);
  expect((await transactions(page, monthKey(0), flat)).map((t) => t.description).sort()).toEqual(['Tenant rent', 'Water bill']);
  const found = await invoke<TransactionRow[]>(page, 'search_transactions', { query: 'Sale', limit: 50, assetId: null });
  expect(found.filter((t) => t.sale_asset_id === flat).map((t) => t.id)).toEqual([sale.id]);
  expect((await invoke<TransactionRow[]>(page, 'search_transactions', { query: 'Sale', limit: 50, assetId: flat })).map((t) => t.id)).toEqual([]);
  const suggestions = await invoke<{ description: string; kind: string }[]>(page, 'suggest', { prefix: 'Sale' });
  expect(suggestions.map((s) => [s.description, s.kind])).toEqual([['Sale fee', 'expense']]);

  expect(await invokeError(page, 'update_transaction', { id: sale.id, input: transactionInput('income', savings, today, 'Changed', [[100, await categoryId(page, 'Rent', 'income'), null]]) })).toBe('sale_transaction_locked');
  expect(await invokeError(page, 'delete_transaction', { id: sale.id })).toBe('sale_transaction_locked');
  expect((await transactions(page)).find((t) => t.id === sale.id)).toMatchObject({ amount: 60_000_000, description: en.saleDescription('Flat A') });

  await goTo(page, en.month);
  await refreshKpi(page);
  expect(await kpiTexts(page)).toEqual(kpiBefore);
  await expect(kpi(page, 'Net worth')).toHaveText(spaced('PLN 602,690'));
  await expect(page.getByRole('group', { name: 'Kind filter' }).getByRole('button')).toHaveText([/^All · 3$/, /^Expenses · 1$/, /^Income · 1$/, /^Transfers · 0$/]);
  await expect.poll(() => dayTotals(page)).toEqual(['+PLN 1,700.00']);
  const link = saleRow(page, en.saleDescription('Flat A'));
  await expect(link).toHaveCount(1);
  await expect(link.locator('.what small')).toHaveText(en.saleLine);
  await expect(link).toHaveAttribute('title', en.saleHint);
  await expect(link).toHaveAttribute('href', `/properties/${flat}`);
  await expect(link.locator('.amt strong')).toHaveText(spaced('PLN 600,000.00'));
  await expect(link.locator('.amt strong')).not.toHaveClass(/\b(income|expense)\b/);
  await page.getByRole('group', { name: 'Kind filter' }).getByRole('button', { name: /^Income/ }).click();
  await expect(link).toHaveCount(0);
  expect(await monthRows(page)).toEqual(['button | Tenant rent | Rent · Flat A | +PLN 2,000.00']);
  await page.getByRole('group', { name: 'Kind filter' }).getByRole('button', { name: /^All/ }).click();

  await chooseFilterProperty(page, 'Transaction filters', en.soldSuffix('Flat A'));
  await expect.poll(async () => (await monthRows(page)).map((r) => r.split(' | ')[1]).sort()).toEqual(['Tenant rent', 'Water bill']);
  await chooseFilterProperty(page, 'Transaction filters', en.onlyProperties);
  await expect.poll(async () => (await monthRows(page)).map((r) => r.split(' | ')[1]).sort()).toEqual(['Tenant rent', 'Water bill']);
  await expect(link).toHaveCount(0);
  await chooseFilterProperty(page, 'Transaction filters', en.anyProperty);
  await expect(link).toHaveCount(1);

  await link.click();
  await expect(page).toHaveURL(new RegExp(`/properties/${flat}$`));
  await expect(page.getByRole('heading', { level: 1, name: 'Flat A', exact: true })).toBeVisible();
  await expect(quickAdd(page)).toHaveCount(0);

  await goTo(page, en.dashboard);
  await expect.poll(async () => (await dashboardCards(page)).slice(0, 3)).toEqual(cardsBefore);
  expect((await dashboardCards(page))[3]?.[1]).toMatch(spaced('PLN 602,690'));
});

test('DISP-05 handing over from the detail page moves no money and shows the hand-over date on the detail page and the list', async ({ page }) => {
  const pko = await startEnglish(page);
  const { flat } = await seedFlat(page, pko);
  await createAccount(page, 'Savings');
  await openDetail(page, 'Flat A');
  const before = await transactions(page);
  const balancesBefore = (await accounts(page)).map((a) => [a.name, a.balance]);
  const worthBefore = (await summary(page)).net_worth;

  await detailButton(page, 'handOver').click();
  const dialog = handOverDialog(page);
  await expect(dialog).toHaveAccessibleName('Hand-over · Flat A');
  await expect(dialog.getByRole('button', { name: en.handOverSubmit, exact: true })).toHaveText(/^Hand over\s*\(Enter\)$/);
  await expect(dialog.getByText(/^For example a gift/)).toHaveCount(0);
  await expect(dialog.getByLabel(en.handOverDate, { exact: true })).toHaveValue(today);
  await expect(dialog.getByLabel(en.handOverDate, { exact: true })).toHaveAttribute('max', today);
  await expect(dialog.getByRole('combobox')).toHaveCount(0);
  await expect(dialog.getByLabel(/^Sale price/)).toHaveCount(0);
  await dialog.getByLabel(en.handOverDate, { exact: true }).fill(day(0, 1));
  await dialog.getByLabel(en.note, { exact: true }).fill('  Gift to my son  ');
  await dialog.getByRole('button', { name: en.handOverSubmit, exact: true }).click();
  await expect(toast(page, en.handedOver('Flat A'))).toBeVisible();
  await expect(page.locator('.disposal-status strong')).toHaveText(en.detailHandedOver(dateText(day(0, 1))));
  await expect(page.locator('.disposal-status')).toContainText('Gift to my son');
  await expect(detailButton(page, 'handOver')).toHaveCount(0);

  await openProperties(page);
  const handedRow = row(group(page, en.disposedGroup), 'Flat A');
  await expect(statusCell(handedRow).locator('.status')).toHaveText(en.handedOverStatus(dateText(day(0, 1))));
  await expect(statusCell(handedRow).locator('.sub')).toHaveText('Gift to my son');
  await expect(handedRow.getByRole('button', { name: en.undoHandOver('Flat A'), exact: true })).toBeVisible();
  expect((await transactions(page)).map((t) => t.id)).toEqual(before.map((t) => t.id));
  expect((await accounts(page)).map((a) => [a.name, a.balance])).toEqual(balancesBefore);
  expect((await summary(page)).net_worth).toBe(worthBefore - 50_000_000);
  expect(await asset(page, 'Flat A')).toMatchObject({ id: flat, disposal: 'handed_over', disposed_on: day(0, 1), sale_price: null, sale_account_id: null, sale_account_name: null, disposal_note: 'Gift to my son' });
});

test('DISP-07 undoing a sale deletes the sale transaction and brings the property back; it can be sold again', async ({ page }) => {
  const pko = await startEnglish(page);
  const { flat } = await seedFlat(page, pko);
  const savings = await createAccount(page, 'Savings');
  await openProperties(page);
  const worthBefore = (await summary(page)).net_worth;
  await sellInUi(page, 'Flat A', '600000', { account: 'Savings · PLN' });
  const sale = (await transactions(page)).find((t) => t.sale_asset_id === flat)!;
  expect(sale.account_id).toBe(savings);
  await openProperties(page);

  const undoButton = page.getByRole('button', { name: en.undoSale('Flat A'), exact: true });
  await undoButton.click();
  await cancelConfirm(page, undoSaleConfirm('Flat A'));
  await expect(undoButton).toBeVisible();
  expect((await transactions(page)).some((t) => t.id === sale.id)).toBe(true);
  await expect(page.getByRole('status').filter({ hasText: 'Undone' })).toHaveCount(0);

  await undoButton.click();
  await acceptConfirm(page, undoSaleConfirm('Flat A'));
  await expect(toast(page, en.undone('Flat A'))).toBeVisible();
  expect(await groupNames(page)).toEqual([en.rental]);
  await expect(page.getByRole('button', { name: /^(Sell|Hand over)/ })).toHaveCount(0);
  expect((await transactions(page)).some((t) => t.sale_asset_id !== null || t.id === sale.id)).toBe(false);
  expect(await balance(page, 'Savings')).toBe(0);
  expect((await summary(page)).net_worth).toBe(worthBefore);
  expect(await asset(page, 'Flat A')).toMatchObject({ archived: false, disposal: null, disposed_on: null, sale_price: null, sale_account_id: null, disposal_note: '' });
  await expect(kpi(page, 'Net worth')).toHaveText(spaced('PLN 502,700'));

  await sellInUi(page, 'Flat A', '550000', { account: 'PKO · PLN', date: day(0, 1) });
  const sales = (await transactions(page)).filter((t) => t.sale_asset_id === flat);
  expect(sales.map((t) => [t.account_id, t.amount, t.date])).toEqual([[pko, 55_000_000, day(0, 1)]]);
  await openProperties(page);
  await expect(statusCell(row(group(page, en.disposedGroup), 'Flat A')).locator('.status')).toHaveText(spaced(en.soldStatus(dateText(day(0, 1)), 'PLN 550,000')));
});

test('DISP-08 history: month figures up to the disposal month, the detail page, valuations (opened from the property page, BBB-180) and transactions stay', async ({ page }) => {
  const pko = await startEnglish(page);
  const flat = await createProperty(page, 'Flat A');
  const home = await createProperty(page, 'Home', 'own_use');
  await valuation(page, flat, day(-6, 1), 50_000_000);
  const rent = await createCategory(page, 'income', 'Rent');
  const bills = await categoryId(page, 'Water');
  await record(page, 'income', pko, day(-2, 5), 'Rent two months ago', [[200_000, rent, flat]]);

  await record(page, 'income', pko, day(-1, 5), 'Rent last month', [[210_000, rent, flat]]);
  await record(page, 'income', pko, day(0, 1), 'Rent this month', [[220_000, rent, flat]]);
  await record(page, 'expense', pko, day(-1, 6), 'Home bills', [[40_000, bills, home]]);
  expect(await dispose(page, flat, 'handed_over', day(-1, 15))).toBe('ok');
  expect(await dispose(page, home, 'handed_over', day(-1, 20))).toBe('ok');

  const rows = async (offset: number) =>
    (await invoke<{ rows: { asset_id: number; income: number; costs: number }[]; totals: { rental_income: number; own_use_costs: number } }>(page, 'property_month', { fromMonth: monthKey(offset), toMonth: monthKey(offset) }));
  const twoAgo = await rows(-2);
  expect(twoAgo.rows.map((r) => [r.asset_id, r.income, r.costs])).toEqual([[flat, 200_000, 0], [home, 0, 0]]);
  const last = await rows(-1);
  expect(last.rows.map((r) => [r.asset_id, r.income, r.costs])).toEqual([[flat, 210_000, 0], [home, 0, 40_000]]);
  expect([last.totals.rental_income, last.totals.own_use_costs]).toEqual([210_000, 40_000]);
  const current = await rows(0);
  expect(current.rows).toEqual([]);
  expect([current.totals.rental_income, current.totals.own_use_costs]).toEqual([0, 0]);

  await openProperties(page);
  await expect(page.getByRole('region', { name: en.summary })).toHaveCount(0);
  const disposed = group(page, en.disposedGroup);
  expect(await groupNames(page)).toEqual([en.rental, en.ownUse, en.disposedGroup]);
  await expect(disposed.locator('td.num')).toHaveCount(0);
  const flatRow = row(group(page, en.rental), 'Flat A');
  const homeRow = row(group(page, en.ownUse), 'Home');
  await expect(pickedCell(homeRow)).toHaveText('–');
  await page.getByRole('button', { name: 'Previous month', exact: true }).click();
  await expect(monthCells(flatRow)).toHaveText([...dashes(10), '+2,000', '+2,100']);
  await expect(pickedCell(flatRow)).toHaveText('+2,100');
  await expect(monthCells(homeRow)).toHaveText([...dashes(11), '400']);
  const cards = page.getByRole('region', { name: en.summary });
  await expect(cards).toBeVisible();
  await expect(cards).toContainText('Rental income');
  await expect(cards).toContainText('Cost of living');
  await page.getByRole('button', { name: 'Next month', exact: true }).click();
  await expect(page.getByRole('region', { name: en.summary })).toHaveCount(0);

  await expect(page.getByRole('button', { name: /^Valuations · / })).toHaveCount(0);

  const detail = await invoke<{ totals: { income: number } }>(page, 'property_detail', { assetId: flat, month: monthKey(0) });
  expect(detail.totals.income).toBe(630_000);
  await row(disposed, 'Flat A').getByRole('link', { name: 'Flat A', exact: true }).click();
  await expect(page.getByRole('heading', { level: 1, name: 'Flat A', exact: true })).toBeVisible();
  await expect(page.locator('.disposal-status strong')).toHaveText(en.detailHandedOver(dateText(day(-1, 15))));
  await expect(page.getByRole('button', { name: /^Undo/ })).toHaveCount(0);
  const update = page.getByRole('button', { name: 'Update value', exact: true });
  await update.click();
  const valuations = page.getByRole('dialog', { name: 'Valuations · Flat A', exact: true });
  await expect(valuations).toBeVisible();
  await expect(valuations.getByRole('row')).toHaveCount(2);
  await expect(valuations).toContainText('PLN 500,000');
  await page.keyboard.press('Escape');
  await expect(valuations).toHaveCount(0);
  await expect(update).toBeFocused();

  await openMonth(page);
  await expect(buttonRow(page, 'Rent this month').locator('.what small')).toHaveText('Rent · Flat A');
  expect((await transactions(page, monthKey(-1))).map((t) => t.description).sort()).toEqual(['Home bills', 'Rent last month']);
});

function propertyDialog(page: Page) {
  return page.getByRole('dialog', { name: /^(New property|Edit property)$/ });
}

function paidFrom(dialog: Locator) {
  return dialog.getByRole('combobox', { name: /^Paid from account/ });
}

function purchaseDate(dialog: Locator) {
  return dialog.getByLabel('Purchase date', { exact: true });
}

async function purchaseBookings(page: Page, month = monthKey(0)) {
  return (await transactions(page, month)).filter((t) => t.booking === 'purchase');
}

async function moneyState(page: Page) {
  const current = await summary(page);
  return { figures: figures(current), netWorth: current.net_worth, budget: await invoke(page, 'budget', { month: monthKey(0) }) };
}

test('PBUY-01 a property paid from an account: the picker, the required date, the neutral "Purchase" booking, its lock, and updating or removing it from the property dialog', async ({ page }) => {
  const pko = await startEnglish(page);
  const savings = await createAccount(page, 'Savings', { opening: 100_000_000 });
  await createAccount(page, 'Mortgage', { type: 'loan' });
  const old = await createAccount(page, 'Old account');
  await invoke(page, 'set_account_archived', { id: old, archived: true });
  await createAccount(page, 'Euro', { currency: 'EUR' });
  const food = await categoryId(page, 'Food');
  await invoke(page, 'set_budget', { month: monthKey(0), categoryId: food, planned: 50_000 });
  await record(page, 'expense', pko, today, 'Groceries', [[5_000, food, null]]);
  await openMonth(page);
  await refreshKpi(page);
  const kpiBefore = await kpiTexts(page);
  const worthText = normalise(await kpi(page, 'Net worth').innerText());
  const before = await moneyState(page);

  await openProperties(page);
  await page.locator('.page-head').getByRole('button', { name: 'Add property', exact: true }).click();
  const dialog = propertyDialog(page);
  await expect(dialog).toBeVisible();
  await expect(paidFrom(dialog).locator('option:checked')).toHaveText('–');
  const options = await optionTexts(paidFrom(dialog));
  expect(options[0]).toBe('–');
  expect(options.slice(1).sort()).toEqual(['Euro · EUR', 'PKO · PLN', 'Savings · PLN']);
  await expect(purchaseDate(dialog)).not.toHaveAttribute('required', /.*/);
  await dialog.getByLabel('Name', { exact: true }).fill('Flat C');
  await dialog.getByLabel('Purchase price', { exact: true }).fill('400000');
  await paidFrom(dialog).selectOption({ label: 'Savings · PLN' });
  await expect(purchaseDate(dialog)).toHaveAttribute('required', /.*/);
  await expect(dialog.getByLabel(/^Amount from account/)).toHaveCount(0);
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog).toBeVisible();
  expect(await purchaseDate(dialog).evaluate((input) => (input as HTMLInputElement).validity.valueMissing)).toBe(true);
  expect(await purchaseBookings(page)).toEqual([]);
  await purchaseDate(dialog).fill(today);
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog).toBeHidden();
  await expect(toast(page, 'Property saved.')).toBeVisible();

  const flat = (await asset(page, 'Flat C')).id;
  const [purchase] = await purchaseBookings(page);
  expect(purchase).toMatchObject({ kind: 'expense', date: today, description: 'Purchase: Flat C', account_id: savings, amount: 40_000_000, base_amount: 40_000_000, sale_asset_id: null, booking: 'purchase', booking_asset_id: flat, lines: [] });
  expect(await balance(page, 'Savings')).toBe(100_000_000 - 40_000_000);
  expect(await moneyState(page)).toEqual(before);

  await openMonth(page);
  await refreshKpi(page);
  expect(await kpiTexts(page)).toEqual(kpiBefore);
  await expect(kpi(page, 'Net worth')).toHaveText(spaced(worthText));
  await expect(page.getByRole('group', { name: 'Kind filter' }).getByRole('button')).toHaveText([/^All · 2$/, /^Expenses · 1$/, /^Income · 0$/, /^Transfers · 0$/]);
  await expect.poll(() => dayTotals(page)).toEqual(['−PLN 50.00']);
  const link = saleRow(page, 'Purchase: Flat C');
  await expect(link).toHaveCount(1);
  await expect(link.locator('.what small')).toHaveText('Property purchase');
  await expect(link).toHaveAttribute('title', 'Open the property. Change the purchase by editing the property.');
  await expect(link).toHaveAttribute('href', `/properties/${flat}`);
  await expect(link.locator('.amt strong')).toHaveText(spaced('PLN 400,000.00'));
  await expect(link.locator('.amt strong')).not.toHaveClass(/\b(income|expense)\b/);
  await page.getByRole('group', { name: 'Kind filter' }).getByRole('button', { name: /^Expenses/ }).click();
  await expect(link).toHaveCount(0);
  await expect(page.locator('section.list .row')).toHaveCount(1);
  expect(await monthRows(page)).toEqual(['button | Groceries | Food | −PLN 50.00']);
  await expect(page.locator('section.list .totals')).toHaveText(spaced('Shown: income PLN 0.00, expenses −PLN 50.00'));
  await page.getByRole('group', { name: 'Kind filter' }).getByRole('button', { name: /^All/ }).click();
  expect(await invokeError(page, 'update_transaction', { id: purchase.id, input: transactionInput('expense', savings, today, 'Changed', [[100, food, null]]) })).toBe('sale_transaction_locked');
  expect(await invokeError(page, 'delete_transaction', { id: purchase.id })).toBe('sale_transaction_locked');
  await link.click();
  await expect(page).toHaveURL(new RegExp(`/properties/${flat}$`));
  await expect(page.getByRole('heading', { level: 1, name: 'Flat C', exact: true })).toBeVisible();
  await expect(quickAdd(page)).toHaveCount(0);

  await openProperties(page);
  await page.getByRole('button', { name: en.edit('Flat C'), exact: true }).click();
  await expect(dialog).toBeVisible();
  await expect(paidFrom(dialog).locator('option:checked')).toHaveText('Savings · PLN');
  await expect(purchaseDate(dialog)).toHaveValue(today);
  await dialog.getByLabel('Name', { exact: true }).fill('Flat D');
  await dialog.getByLabel('Purchase price', { exact: true }).fill('410000');
  await purchaseDate(dialog).fill(day(0, 1));
  await paidFrom(dialog).selectOption({ label: 'PKO · PLN' });
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog).toBeHidden();
  const updated = await purchaseBookings(page);
  expect(updated.map((t) => ({ id: t.id, date: t.date, description: t.description, account_id: t.account_id, amount: t.amount }))).toEqual([
    { id: purchase.id, date: day(0, 1), description: 'Purchase: Flat D', account_id: pko, amount: 41_000_000 },
  ]);
  expect(await balance(page, 'Savings')).toBe(100_000_000);
  expect(await balance(page, 'PKO')).toBe(100_000 - 5_000 - 41_000_000);
  expect(await moneyState(page)).toEqual(before);

  await page.getByRole('button', { name: en.edit('Flat D'), exact: true }).click();
  await expect(dialog).toBeVisible();
  await expect(paidFrom(dialog).locator('option:checked')).toHaveText('PKO · PLN');
  await paidFrom(dialog).selectOption({ label: '–' });
  await expect(purchaseDate(dialog)).not.toHaveAttribute('required', /.*/);
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog).toBeHidden();
  expect(await purchaseBookings(page)).toEqual([]);
  expect((await transactions(page)).some((t) => t.id === purchase.id)).toBe(false);
  expect(await balance(page, 'PKO')).toBe(100_000 - 5_000);
  expect(await balance(page, 'Savings')).toBe(100_000_000);
  expect(await asset(page, 'Flat D')).toMatchObject({ id: flat });
  const after = await moneyState(page);
  expect(after.figures).toEqual(before.figures);
  expect(after.budget).toEqual(before.budget);
  expect(after.netWorth - before.netWorth).toBe(41_000_000);
});

test('PBUY-02 paying from an account in another currency asks for the amount taken from the account; a missing price is refused', async ({ page }) => {
  await startEnglish(page);
  const euro = await createAccount(page, 'Euro', { currency: 'EUR', opening: 5_000_000 });
  await invoke(page, 'set_rate', { currency: 'EUR', date: day(-20, 1), rate: 4.3 });
  const before = await moneyState(page);

  await openProperties(page);
  await page.locator('.page-head').getByRole('button', { name: 'Add property', exact: true }).click();
  const dialog = propertyDialog(page);
  await expect(dialog).toBeVisible();
  await dialog.getByLabel('Name', { exact: true }).fill('Plot E');
  await paidFrom(dialog).selectOption({ label: 'Euro · EUR' });
  const fromAccount = dialog.getByLabel('Amount from account (EUR)', { exact: true });
  await expect(fromAccount).toBeVisible();
  await expect(fromAccount).toHaveAttribute('required', /.*/);
  await purchaseDate(dialog).fill(today);
  await fromAccount.fill('10000');
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog.getByRole('alert')).toHaveText('Enter the purchase price.');
  await expect(dialog).toBeVisible();
  expect(await purchaseBookings(page)).toEqual([]);

  await dialog.getByLabel('Purchase price', { exact: true }).fill('43000');
  await fromAccount.fill('');
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog).toBeVisible();
  expect(await fromAccount.evaluate((input) => (input as HTMLInputElement).validity.valueMissing)).toBe(true);
  await fromAccount.fill('10000');
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog).toBeHidden();
  await expect(toast(page, 'Property saved.')).toBeVisible();

  const plot = (await asset(page, 'Plot E')).id;
  expect(await purchaseBookings(page)).toEqual([
    expect.objectContaining({ kind: 'expense', date: today, description: 'Purchase: Plot E', account_id: euro, amount: 1_000_000, base_amount: 4_300_000, booking: 'purchase', booking_asset_id: plot, lines: [] }),
  ]);
  expect(await balance(page, 'Euro')).toBe(5_000_000 - 1_000_000);
  expect(await moneyState(page)).toEqual(before);

  await page.getByRole('button', { name: en.edit('Plot E'), exact: true }).click();
  await expect(dialog).toBeVisible();
  await expect(fromAccount).toHaveValue(/^10,?000([.,]00)?$/);
  await expect(dialog.getByLabel('Purchase price', { exact: true })).toHaveValue(/^43,?000([.,]00)?$/);
});
