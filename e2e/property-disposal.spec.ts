import { DatabaseSync } from 'node:sqlite';
import { test, expect, type App } from './fixtures';
import { acceptConfirm, cancelConfirm, dropDisposalColumns, goTo, isoDate, kpi, lastProfile, openProfileAfterRestart, quickAdd, startApp, startWithAccount } from './helpers';
import type { Locator, Page } from '@playwright/test';

type Language = 'en' | 'pl';
type Disposal = 'sold' | 'handed_over';

const texts = {
  en: {
    settings: 'Settings',
    toggle: /^Properties/,
    properties: 'Properties',
    month: 'Month',
    dashboard: 'Dashboard',
    rental: 'Rental',
    ownUse: 'Own use',
    disposedGroup: 'Sold and handed over',
    disposedHeaders: ['Name', 'Value', 'Status', 'This month', /Actions/],
    edit: (name: string) => `Edit: ${name}`,
    sell: (name: string) => `Sell: ${name}`,
    handOver: (name: string) => `Hand over: ${name}`,
    undoSale: (name: string) => `Undo sale: ${name}`,
    undoHandOver: (name: string) => `Undo hand-over: ${name}`,
    sellTitle: 'Sell property',
    handOverTitle: 'Hand over property',
    saleDate: 'Sale date',
    handOverDate: 'Hand-over date',
    price: (currency: string) => `Sale price (${currency})`,
    account: 'To account',
    note: 'Note (optional)',
    sellSubmit: 'Sell',
    handOverSubmit: 'Hand over',
    cancel: 'Cancel',
    sellHint: /^The sale price goes to the chosen account on the sale date\. It does not count as income or towards the result/,
    handOverHint: /^For example a gift\. No money reaches any account\./,
    sold: (name: string) => `Sold: ${name}.`,
    handedOver: (name: string) => `Handed over: ${name}.`,
    undone: (name: string) => `Undone: ${name}. The property is back on the list.`,
    undoSaleConfirm: (name: string) => `Undo the sale of "${name}"? The sale transaction is deleted and the property returns to the list.`,
    undoHandOverConfirm: (name: string) => `Undo the hand-over of "${name}"? The property returns to the list.`,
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
    filter: 'Property',
    allProperties: 'All properties',
    noProperty: 'No property',
    summary: 'Month summary',
  },
  pl: {
    settings: 'Ustawienia',
    toggle: /^Nieruchomości/,
    properties: 'Nieruchomości',
    month: 'Miesiąc',
    dashboard: 'Panel',
    rental: 'Na wynajem',
    ownUse: 'Do własnego użytku',
    disposedGroup: 'Sprzedane i przekazane',
    disposedHeaders: ['Nazwa', 'Wartość', 'Stan', 'W tym miesiącu', /Akcje/],
    edit: (name: string) => `Edytuj: ${name}`,
    sell: (name: string) => `Sprzedaj: ${name}`,
    handOver: (name: string) => `Przekaż: ${name}`,
    undoSale: (name: string) => `Cofnij sprzedaż: ${name}`,
    undoHandOver: (name: string) => `Cofnij przekazanie: ${name}`,
    sellTitle: 'Sprzedaj nieruchomość',
    handOverTitle: 'Przekaż nieruchomość',
    saleDate: 'Data sprzedaży',
    handOverDate: 'Data przekazania',
    price: (currency: string) => `Cena sprzedaży (${currency})`,
    account: 'Na konto',
    note: 'Notatka (opcjonalnie)',
    sellSubmit: 'Sprzedaj',
    handOverSubmit: 'Przekaż',
    cancel: 'Anuluj',
    sellHint: /^Kwota sprzedaży wpłynie na wybrane konto w dniu sprzedaży\. Nie liczy się do przychodów ani wyniku/,
    handOverHint: /^Na przykład darowizna\. Żadne pieniądze nie wpływają na konto\./,
    sold: (name: string) => `Sprzedano: ${name}.`,
    handedOver: (name: string) => `Przekazano: ${name}.`,
    undone: (name: string) => `Cofnięto: ${name}. Nieruchomość wróciła na listę.`,
    undoSaleConfirm: (name: string) => `Cofnąć sprzedaż „${name}”? Transakcja sprzedaży zostanie usunięta, a nieruchomość wróci na listę.`,
    undoHandOverConfirm: (name: string) => `Cofnąć przekazanie „${name}”? Nieruchomość wróci na listę.`,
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
    filter: 'Nieruchomość',
    allProperties: 'Wszystkie nieruchomości',
    noProperty: 'Bez nieruchomości',
    summary: 'Podsumowanie miesiąca',
  },
};

const en = texts.en;
const pl = texts.pl;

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

function lastDay(monthOffset: number) {
  return day(monthOffset + 1, 0);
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

function profileDatabase(app: App) {
  return app.file('profiles', lastProfile(app).id, 'budget.db');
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
  lines: unknown[];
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

async function undo(page: Page, id: number) {
  return invokeError(page, 'undo_property_disposal', { id });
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

function figures(s: Summary) {
  const { net_worth: _, net_worth_change: __, ...rest } = s;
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

async function startPolish(page: Page) {
  await startApp(page, 'Polski');
  await setModule(page, true, 'pl');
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
  const label = normalise(await page.locator('header .month .label').innerText());
  await page.getByRole('button', { name: language === 'en' ? 'Previous month' : 'Poprzedni miesiąc', exact: true }).click();
  await page.getByRole('button', { name: language === 'en' ? 'Next month' : 'Następny miesiąc', exact: true }).click();
  await expect(page.locator('header .month .label')).toHaveText(label);
}

function group(page: Page, name: string) {
  return page.getByRole('region', { name, exact: true });
}

function row(scope: Page | Locator, name: string, language: Language = 'en') {
  const page = 'goto' in scope ? scope : scope.page();
  return scope.getByRole('row').filter({ has: page.getByRole('button', { name: texts[language].edit(name), exact: true }) });
}

function statusCell(rowLocator: Locator) {
  return rowLocator.getByRole('cell').nth(1);
}

function monthCell(rowLocator: Locator) {
  return rowLocator.getByRole('cell').nth(2);
}

async function groupNames(page: Page) {
  return (await page.locator('section.group > h2').allInnerTexts()).map((text) => text.trim());
}

function toast(page: Page, text: string) {
  return page.getByRole('status').filter({ hasText: text }).last();
}

function undoSaleConfirm(name: string, language: Language = 'en') {
  return { title: language === 'pl' ? 'Cofnąć sprzedaż?' : 'Undo the sale?', message: texts[language].undoSaleConfirm(name), button: language === 'pl' ? 'Cofnij' : 'Undo' };
}

function undoHandOverConfirm(name: string, language: Language = 'en') {
  return { title: language === 'pl' ? 'Cofnąć przekazanie?' : 'Undo the hand-over?', message: texts[language].undoHandOverConfirm(name), button: language === 'pl' ? 'Cofnij' : 'Undo' };
}

function sellDialog(page: Page, language: Language = 'en') {
  return page.getByRole('dialog', { name: texts[language].sellTitle, exact: true });
}

function handOverDialog(page: Page, language: Language = 'en') {
  return page.getByRole('dialog', { name: texts[language].handOverTitle, exact: true });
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

async function sellInUi(page: Page, name: string, price: string, options: { account?: string; date?: string; note?: string; currency?: string; language?: Language } = {}) {
  const language = options.language ?? 'en';
  const t = texts[language];
  await page.getByRole('button', { name: t.sell(name), exact: true }).click();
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

async function handOverInUi(page: Page, name: string, options: { date?: string; note?: string; language?: Language } = {}) {
  const language = options.language ?? 'en';
  const t = texts[language];
  await page.getByRole('button', { name: t.handOver(name), exact: true }).click();
  const dialog = handOverDialog(page, language);
  await expect(dialog).toBeVisible();
  if (options.date) await dialog.getByLabel(t.handOverDate, { exact: true }).fill(options.date);
  if (options.note !== undefined) await dialog.getByLabel(t.note, { exact: true }).fill(options.note);
  await dialog.getByRole('button', { name: t.handOverSubmit, exact: true }).click();
  await expect(dialog).toBeHidden();
  await expect(toast(page, t.handedOver(name))).toBeVisible();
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
  return page.locator('.kpis .kpi').evaluateAll((cards) => cards.map((card) => [...card.children].map((child) => (child as HTMLElement).innerText.replace(/\s+/g, ' ').trim())));
}

async function kpiTexts(page: Page) {
  const values: Record<string, string> = {};
  for (const name of ['Income', 'Expenses', 'Balance', 'Savings rate']) values[name] = normalise(await kpi(page, name).innerText());
  return values;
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

async function seedFlat(page: Page, account: number) {
  const flat = await createProperty(page, 'Flat A');
  await valuation(page, flat, day(-6, 1), 50_000_000);
  const rent = await createCategory(page, 'income', 'Rent');
  const bills = await categoryId(page, 'Bills');
  await record(page, 'income', account, today, 'Tenant rent', [[200_000, rent, flat]]);
  await record(page, 'expense', account, today, 'Water bill', [[30_000, bills, flat]]);
  return { flat, rent, bills };
}

test('DISP-01 selling a property in the UI: the dialog, the account list, the toast, the sold row and the detail header', async ({ page }) => {
  const pko = await startEnglish(page);
  const { flat } = await seedFlat(page, pko);
  await createAccount(page, 'Savings');
  await createAccount(page, 'Mortgage', { type: 'loan' });
  const old = await createAccount(page, 'Old account');
  await invoke(page, 'set_account_archived', { id: old, archived: true });
  await createAccount(page, 'Euro', { currency: 'EUR' });
  await openProperties(page);
  await refreshKpi(page);
  await expect(kpi(page, 'Net worth')).toHaveText(spaced('PLN 502,700'));
  const kpiBefore = await kpiTexts(page);

  const opener = page.getByRole('button', { name: en.sell('Flat A'), exact: true });
  await expect(opener).toHaveText('Sell');
  await opener.click();
  const dialog = sellDialog(page);
  await expect(dialog).toBeVisible();
  await expect(dialog).toHaveAttribute('aria-modal', 'true');
  await expect(dialog.locator('.dialog-head')).toContainText('Flat A');
  await expect(dialog.getByText(en.sellHint)).toBeVisible();
  const date = dialog.getByLabel(en.saleDate, { exact: true });
  await expect(date).toBeFocused();
  await expect(date).toHaveValue(today);
  await expect(date).toHaveAttribute('max', today);
  await expect(priceField(dialog, 'PLN')).toHaveValue('');
  const options = await optionTexts(accountSelect(dialog));
  expect([...options].sort()).toEqual(['Euro · EUR', 'PKO · PLN', 'Savings · PLN']);
  expect(await chosen(accountSelect(dialog))).toBe(options[0]);
  await expect(dialog.getByLabel(en.note, { exact: true })).toHaveValue('');
  await expect(dialog.getByRole('button', { name: en.cancel, exact: true })).toBeVisible();

  await accountSelect(dialog).selectOption({ label: 'Euro · EUR' });
  await expect(priceField(dialog, 'EUR')).toBeVisible();
  await accountSelect(dialog).selectOption({ label: 'Savings · PLN' });
  await expect(priceField(dialog, 'PLN')).toBeVisible();
  await priceField(dialog, 'PLN').fill('600000');
  await dialog.getByLabel(en.note, { exact: true }).fill('Buyer paid in full');
  await dialog.getByRole('button', { name: en.sellSubmit, exact: true }).click();
  await expect(dialog).toBeHidden();
  await expect(toast(page, en.sold('Flat A'))).toBeVisible();

  expect(await groupNames(page)).toEqual([en.disposedGroup]);
  const disposed = group(page, en.disposedGroup);
  await expect(disposed.getByRole('columnheader')).toHaveText(en.disposedHeaders);
  const soldRow = row(disposed, 'Flat A');
  await expect(soldRow.getByRole('rowheader')).toContainText('Real estate · Rental');
  await expect(statusCell(soldRow).locator('.status')).toHaveText(spaced(en.soldStatus(dateText(today), 'PLN 600,000')));
  await expect(statusCell(soldRow).locator('.sub')).toHaveText('Buyer paid in full');
  await expect(monthCell(soldRow).locator('.num')).toHaveText(spaced('+PLN 1,700'));
  await expect(monthCell(soldRow).locator('.sub')).toHaveText(en.result);
  await expect(soldRow.getByRole('button', { name: en.undoSale('Flat A'), exact: true })).toHaveText('Undo');
  await expect(soldRow.getByRole('button', { name: en.sell('Flat A'), exact: true })).toHaveCount(0);
  await expect(soldRow.getByRole('button', { name: en.handOver('Flat A'), exact: true })).toHaveCount(0);

  await expect(kpi(page, 'Net worth')).toHaveText(spaced('PLN 602,700'));
  expect(await kpiTexts(page)).toEqual(kpiBefore);
  expect(await balance(page, 'Savings')).toBe(60_000_000);
  const stored = await asset(page, 'Flat A');
  expect(stored).toMatchObject({ archived: true, disposal: 'sold', disposed_on: today, sale_price: 60_000_000, sale_account_name: 'Savings', sale_currency: 'PLN', disposal_note: 'Buyer paid in full' });

  await soldRow.getByRole('link', { name: 'Flat A', exact: true }).click();
  await expect(page).toHaveURL(new RegExp(`/properties/${flat}$`));
  await expect(page.getByRole('heading', { level: 1, name: 'Flat A', exact: true })).toBeVisible();
  await expect(page.locator('.disposal-status strong')).toHaveText(spaced(en.detailSold(dateText(today), 'PLN 600,000')));
  await expect(page.locator('.disposal-status')).toContainText('Buyer paid in full');
});

test('DISP-02 the sale is booked on the account but is never income: KPI, dashboard, budget, property figures, month view, filter, suggestions and the lock', async ({ page }) => {
  const pko = await startEnglish(page);
  const { flat, bills } = await seedFlat(page, pko);
  const savings = await createAccount(page, 'Savings');
  const food = await categoryId(page, 'Food');
  await invoke(page, 'set_budget', { month: monthKey(0), categoryId: food, planned: 50_000 });
  await record(page, 'expense', pko, day(-1, 10), 'Sale fee', [[1_000, bills, null]]);
  await invoke(page, 'create_bill_schedule', {
    input: { asset_id: flat, category_id: bills, frequency: 'monthly', due_day: 28, expected_amount: null, grace_days: 0, active_from: monthKey(-2) },
  });

  await goTo(page, en.dashboard);
  await refreshKpi(page);
  await expect(page.locator('.kpis .kpi').first()).toContainText(`Income ${year}`);
  const cardsBefore = (await dashboardCards(page)).slice(0, 3);
  const kpiBefore = await kpiTexts(page);
  const summaryBefore = await summary(page);
  const yearBefore = (await invoke<Summary[]>(page, 'year_summary', { year, assetId: null })).map(figures);
  const flatYearBefore = await invoke<Summary[]>(page, 'year_summary', { year, assetId: flat });
  const propertyMonthBefore = await invoke(page, 'property_month', { month: monthKey(0) });
  const budgetBefore = await invoke(page, 'budget', { month: monthKey(0) });
  const detailBefore = await invoke<{ totals: unknown }>(page, 'property_detail', { assetId: flat, month: monthKey(0) });
  const boardBefore = await invoke<{ rows: { cells: unknown[] }[] }>(page, 'bills_board', { month: monthKey(0), periods: 6, today });

  expect(await dispose(page, flat, 'sold', today, 60_000_000, savings)).toBe('ok');

  const summaryAfter = await summary(page);
  expect(figures(summaryAfter)).toEqual(figures(summaryBefore));
  expect(summaryAfter.net_worth - summaryBefore.net_worth).toBe(60_000_000 - 50_000_000);
  expect((await invoke<Summary[]>(page, 'year_summary', { year, assetId: null })).map(figures)).toEqual(yearBefore);
  expect((await invoke<Summary[]>(page, 'year_summary', { year, assetId: flat })).map(figures)).toEqual(flatYearBefore.map(figures));
  expect(await invoke(page, 'property_month', { month: monthKey(0) })).toEqual(propertyMonthBefore);
  expect(await invoke(page, 'budget', { month: monthKey(0) })).toEqual(budgetBefore);
  expect((await invoke<{ totals: unknown }>(page, 'property_detail', { assetId: flat, month: monthKey(0) })).totals).toEqual(detailBefore.totals);
  const boardAfter = await invoke<{ rows: unknown[] }>(page, 'bills_board', { month: monthKey(0), periods: 6, today });
  expect(boardBefore.rows).toHaveLength(1);
  expect(boardAfter.rows).toEqual([]);
  const schedules = await invoke<{ active_to: string | null }[]>(page, 'list_bill_schedules', { assetId: flat, month: monthKey(0), today });
  expect(schedules.map((s) => s.active_to)).toEqual([null]);

  const listed = await transactions(page);
  const sale = listed.find((t) => t.sale_asset_id !== null)!;
  expect(sale).toMatchObject({ kind: 'income', date: today, description: en.saleDescription('Flat A'), account_id: savings, amount: 60_000_000, base_amount: 60_000_000, sale_asset_id: flat, lines: [] });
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
  await expect(page.getByRole('group', { name: 'Kind filter' }).getByRole('button')).toHaveText([/^All · 3$/, /^Expenses · 1$/, /^Income · 2$/, /^Transfers · 0$/]);
  await expect.poll(() => dayTotals(page)).toEqual(['+PLN 1,700.00']);
  const link = saleRow(page, en.saleDescription('Flat A'));
  await expect(link).toHaveCount(1);
  await expect(link.locator('.what small')).toHaveText(en.saleLine);
  await expect(link).toHaveAttribute('title', en.saleHint);
  await expect(link).toHaveAttribute('href', `/properties/${flat}`);
  await expect(link.locator('.amt strong')).toHaveText(/600,000\.00/);
  await page.getByRole('group', { name: 'Kind filter' }).getByRole('button', { name: /^Income/ }).click();
  expect((await monthRows(page)).sort()).toEqual([`a | ${en.saleDescription('Flat A')} | ${en.saleLine} | +PLN 600,000.00`, 'button | Tenant rent | Rent · Flat A | +PLN 2,000.00'].sort());
  await page.getByRole('group', { name: 'Kind filter' }).getByRole('button', { name: /^All/ }).click();

  await page.getByRole('combobox', { name: en.filter, exact: true }).selectOption({ label: en.soldSuffix('Flat A') });
  await expect.poll(async () => (await monthRows(page)).map((r) => r.split(' | ')[1]).sort()).toEqual(['Tenant rent', 'Water bill']);
  await page.getByRole('combobox', { name: en.filter, exact: true }).selectOption({ label: en.allProperties });
  await expect(link).toHaveCount(1);

  await link.click();
  await expect(page).toHaveURL(new RegExp(`/properties/${flat}$`));
  await expect(page.getByRole('heading', { level: 1, name: 'Flat A', exact: true })).toBeVisible();
  await expect(quickAdd(page)).toHaveCount(0);

  await goTo(page, en.dashboard);
  await expect.poll(async () => (await dashboardCards(page)).slice(0, 3)).toEqual(cardsBefore);
  expect((await dashboardCards(page))[3]?.[1]).toMatch(spaced('PLN 602,690'));
});

test('DISP-03 net worth: the property counts up to the day before the disposal date, the sale money from the sale date', async ({ page }) => {
  await startEnglish(page);
  const flat = await createProperty(page, 'Flat A');
  await valuation(page, flat, day(-6, 1), 50_000_000);
  const cash = await createAccount(page, 'Cash');
  const base = [await summary(page, monthKey(-2)), await summary(page, monthKey(-1)), await summary(page, monthKey(0))].map((s) => s.net_worth);
  const worth = async () => [await summary(page, monthKey(-2)), await summary(page, monthKey(-1)), await summary(page, monthKey(0))].map((s) => s.net_worth);
  const delta = async () => (await worth()).map((value, i) => value - base[i]);

  expect(await dispose(page, flat, 'sold', lastDay(-1), 60_000_000, cash)).toBe('ok');
  expect(await delta()).toEqual([0, 10_000_000, 10_000_000]);
  expect([await balance(page, 'Cash', monthKey(-2)), await balance(page, 'Cash', monthKey(-1)), await balance(page, 'Cash', monthKey(0))]).toEqual([0, 60_000_000, 60_000_000]);

  expect(await undo(page, flat)).toBe('ok');
  expect(await delta()).toEqual([0, 0, 0]);
  expect(await balance(page, 'Cash', monthKey(0))).toBe(0);

  expect(await dispose(page, flat, 'sold', day(0, 1), 60_000_000, cash)).toBe('ok');
  expect(await delta()).toEqual([0, 0, 10_000_000]);
  expect([await balance(page, 'Cash', monthKey(-1)), await balance(page, 'Cash', monthKey(0))]).toEqual([0, 60_000_000]);
  expect(await undo(page, flat)).toBe('ok');

  expect(await dispose(page, flat, 'handed_over', day(0, 1))).toBe('ok');
  expect(await delta()).toEqual([0, 0, -50_000_000]);
  expect(await undo(page, flat)).toBe('ok');
  expect(await dispose(page, flat, 'handed_over', lastDay(-1))).toBe('ok');
  expect(await delta()).toEqual([0, -50_000_000, -50_000_000]);
  expect(await balance(page, 'Cash', monthKey(0))).toBe(0);
});

test('DISP-04 a sale price of 0 records the sale without a transaction', async ({ page }) => {
  const pko = await startEnglish(page);
  await seedFlat(page, pko);
  await openProperties(page);
  const before = await transactions(page);
  const pkoBefore = await balance(page, 'PKO');
  const worthBefore = (await summary(page)).net_worth;

  await sellInUi(page, 'Flat A', '0');
  const soldRow = row(group(page, en.disposedGroup), 'Flat A');
  await expect(statusCell(soldRow).locator('.status')).toHaveText(spaced(en.soldStatus(dateText(today), 'PLN 0')));
  await expect(statusCell(soldRow).locator('.sub')).toHaveCount(0);
  expect((await transactions(page)).map((t) => t.id)).toEqual(before.map((t) => t.id));
  expect(await balance(page, 'PKO')).toBe(pkoBefore);
  expect((await summary(page)).net_worth).toBe(worthBefore - 50_000_000);
  expect(await asset(page, 'Flat A')).toMatchObject({ disposal: 'sold', sale_price: 0, sale_account_id: pko, disposed_on: today });

  await soldRow.getByRole('button', { name: en.undoSale('Flat A'), exact: true }).click();
  await acceptConfirm(page, undoSaleConfirm('Flat A'));
  await expect(toast(page, en.undone('Flat A'))).toBeVisible();
  expect((await summary(page)).net_worth).toBe(worthBefore);
  expect((await transactions(page)).map((t) => t.id)).toEqual(before.map((t) => t.id));
});

test('DISP-05 handing over moves no money and shows the hand-over date on the list and the detail page', async ({ page }) => {
  const pko = await startEnglish(page);
  const { flat } = await seedFlat(page, pko);
  await createAccount(page, 'Savings');
  await openProperties(page);
  const before = await transactions(page);
  const balancesBefore = (await accounts(page)).map((a) => [a.name, a.balance]);
  const worthBefore = (await summary(page)).net_worth;

  await page.getByRole('button', { name: en.handOver('Flat A'), exact: true }).click();
  const dialog = handOverDialog(page);
  await expect(dialog.locator('.dialog-head')).toContainText('Flat A');
  await expect(dialog.getByText(en.handOverHint)).toBeVisible();
  await expect(dialog.getByLabel(en.handOverDate, { exact: true })).toHaveValue(today);
  await expect(dialog.getByLabel(en.handOverDate, { exact: true })).toHaveAttribute('max', today);
  await expect(dialog.getByRole('combobox')).toHaveCount(0);
  await expect(dialog.getByLabel(/^Sale price/)).toHaveCount(0);
  await dialog.getByLabel(en.handOverDate, { exact: true }).fill(day(0, 1));
  await dialog.getByLabel(en.note, { exact: true }).fill('  Gift to my son  ');
  await dialog.getByRole('button', { name: en.handOverSubmit, exact: true }).click();
  await expect(toast(page, en.handedOver('Flat A'))).toBeVisible();

  const handedRow = row(group(page, en.disposedGroup), 'Flat A');
  await expect(statusCell(handedRow).locator('.status')).toHaveText(en.handedOverStatus(dateText(day(0, 1))));
  await expect(statusCell(handedRow).locator('.sub')).toHaveText('Gift to my son');
  await expect(handedRow.getByRole('button', { name: en.undoHandOver('Flat A'), exact: true })).toBeVisible();
  expect((await transactions(page)).map((t) => t.id)).toEqual(before.map((t) => t.id));
  expect((await accounts(page)).map((a) => [a.name, a.balance])).toEqual(balancesBefore);
  expect((await summary(page)).net_worth).toBe(worthBefore - 50_000_000);
  expect(await asset(page, 'Flat A')).toMatchObject({ disposal: 'handed_over', disposed_on: day(0, 1), sale_price: null, sale_account_id: null, sale_account_name: null, disposal_note: 'Gift to my son' });

  await handedRow.getByRole('link', { name: 'Flat A', exact: true }).click();
  await expect(page).toHaveURL(new RegExp(`/properties/${flat}$`));
  await expect(page.locator('.disposal-status strong')).toHaveText(en.detailHandedOver(dateText(day(0, 1))));
  await expect(page.locator('.disposal-status')).toContainText('Gift to my son');
});

test('DISP-06 validation: future date, empty or negative price, missing rate, accounts, wrong kind, already disposed and backend errors', async ({ page }) => {
  const pko = await startEnglish(page);
  const { flat } = await seedFlat(page, pko);
  const euro = await createAccount(page, 'Euro', { currency: 'EUR' });
  const old = await createAccount(page, 'Old account');
  await invoke(page, 'set_account_archived', { id: old, archived: true });
  const car = await createProperty(page, 'Car', 'vehicle');
  const transactionsBefore = (await transactions(page)).length;
  await openProperties(page);

  await page.getByRole('button', { name: en.sell('Flat A'), exact: true }).click();
  const dialog = sellDialog(page);
  const date = dialog.getByLabel(en.saleDate, { exact: true });
  const price = priceField(dialog, 'PLN');
  const submit = dialog.getByRole('button', { name: en.sellSubmit, exact: true });
  await submit.click();
  await expect(dialog).toBeVisible();
  expect(await price.evaluate((input: HTMLInputElement) => input.validity.valueMissing)).toBe(true);
  await price.pressSequentially('-5');
  await expect(price).toHaveValue('5');
  await date.fill(day(0, 40));
  await submit.click();
  await expect(dialog).toBeVisible();
  expect(await date.evaluate((input: HTMLInputElement) => input.validity.rangeOverflow)).toBe(true);
  await date.fill(today);
  await accountSelect(dialog).selectOption({ label: 'Euro · EUR' });
  await priceField(dialog, 'EUR').fill('1000');
  await submit.click();
  await expect(dialog.getByRole('alert')).toHaveText(en.missingRate);
  await expect(dialog).toBeVisible();
  expect((await asset(page, 'Flat A')).disposal).toBeNull();
  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();
  await expect(page.getByRole('button', { name: en.sell('Flat A'), exact: true })).toBeFocused();

  expect(await dispose(page, flat, 'sold', day(0, 1), 100, pko).then(() => undo(page, flat))).toBe('ok');
  const tomorrow = isoDate(new Date(now.getFullYear(), now.getMonth(), now.getDate() + 1));
  expect(await dispose(page, flat, 'sold', tomorrow, 100, pko)).toBe('disposal_in_future');
  expect(await dispose(page, flat, 'handed_over', tomorrow)).toBe('disposal_in_future');
  expect(await dispose(page, flat, 'handed_over', '2025-02-30')).toBe('invalid_date');
  expect(await dispose(page, flat, 'handed_over', '')).toBe('invalid_date');
  expect(await dispose(page, flat, 'gift' as Disposal, today)).toBe('invalid_disposal');
  expect(await dispose(page, flat, 'sold', today, null, pko)).toBe('invalid_sale_price');
  expect(await dispose(page, flat, 'sold', today, -1, pko)).toBe('invalid_sale_price');
  expect(await dispose(page, flat, 'sold', today, 100, null)).toBe('account_required');
  expect(await dispose(page, flat, 'sold', today, 100, 9999)).toBe('account_required');
  expect(await dispose(page, flat, 'sold', today, 100, old)).toBe('account_archived');
  expect(await dispose(page, flat, 'sold', today, 100, euro)).toBe('missing_rate');
  expect(await dispose(page, car, 'handed_over', today)).toBe('invalid_asset_kind');
  expect(await dispose(page, 9999, 'handed_over', today)).toBe('not_found');
  expect(await undo(page, flat)).toBe('asset_not_disposed');
  expect(await undo(page, 9999)).toBe('not_found');
  expect((await asset(page, 'Flat A')).disposal).toBeNull();
  expect((await transactions(page)).length).toBe(transactionsBefore);

  await invoke(page, 'set_rate', { currency: 'EUR', date: day(-1, 1), rate: 4.3 });
  expect(await dispose(page, flat, 'sold', today, 100_000, euro)).toBe('ok');
  expect(await dispose(page, flat, 'handed_over', today)).toBe('asset_disposed');
  expect(await dispose(page, flat, 'sold', today, 100, pko)).toBe('asset_disposed');
  const sale = (await transactions(page)).find((t) => t.sale_asset_id === flat)!;
  expect(sale).toMatchObject({ account_id: euro, amount: 100_000, base_amount: 430_000 });
  await goTo(page, en.month);
  await goTo(page, en.properties);
  await expect(statusCell(row(group(page, en.disposedGroup), 'Flat A')).locator('.status')).toHaveText(spaced(en.soldStatus(dateText(today), '€1,000')));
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
  await expect(page.getByRole('button', { name: en.sell('Flat A'), exact: true })).toBeVisible();
  expect((await transactions(page)).some((t) => t.sale_asset_id !== null || t.id === sale.id)).toBe(false);
  expect(await balance(page, 'Savings')).toBe(0);
  expect((await summary(page)).net_worth).toBe(worthBefore);
  expect(await asset(page, 'Flat A')).toMatchObject({ archived: false, disposal: null, disposed_on: null, sale_price: null, sale_account_id: null, disposal_note: '' });
  await expect(kpi(page, 'Net worth')).toHaveText(spaced('PLN 502,700'));

  await sellInUi(page, 'Flat A', '550000', { account: 'PKO · PLN', date: day(0, 1) });
  const sales = (await transactions(page)).filter((t) => t.sale_asset_id === flat);
  expect(sales.map((t) => [t.account_id, t.amount, t.date])).toEqual([[pko, 55_000_000, day(0, 1)]]);
  await expect(statusCell(row(group(page, en.disposedGroup), 'Flat A')).locator('.status')).toHaveText(spaced(en.soldStatus(dateText(day(0, 1)), 'PLN 550,000')));
});

test('DISP-08 history: month figures up to the disposal month, the detail page, valuations and transactions stay', async ({ page }) => {
  const pko = await startEnglish(page);
  const flat = await createProperty(page, 'Flat A');
  const home = await createProperty(page, 'Home', 'own_use');
  await valuation(page, flat, day(-6, 1), 50_000_000);
  const rent = await createCategory(page, 'income', 'Rent');
  const bills = await categoryId(page, 'Bills');
  await record(page, 'income', pko, day(-2, 5), 'Rent two months ago', [[200_000, rent, flat]]);
  await record(page, 'income', pko, day(-1, 5), 'Rent last month', [[210_000, rent, flat]]);
  await record(page, 'income', pko, day(0, 1), 'Rent this month', [[220_000, rent, flat]]);
  await record(page, 'expense', pko, day(-1, 6), 'Home bills', [[40_000, bills, home]]);
  expect(await dispose(page, flat, 'handed_over', day(-1, 15))).toBe('ok');
  expect(await dispose(page, home, 'handed_over', day(-1, 20))).toBe('ok');

  const rows = async (offset: number) =>
    (await invoke<{ rows: { asset_id: number; income: number; costs: number }[]; totals: { rental_income: number; own_use_costs: number } }>(page, 'property_month', { month: monthKey(offset) }));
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
  await expect(monthCell(row(disposed, 'Flat A'))).toHaveText('–');
  await expect(monthCell(row(disposed, 'Home'))).toHaveText('–');
  await page.getByRole('button', { name: 'Previous month', exact: true }).click();
  await expect(monthCell(row(disposed, 'Flat A')).locator('.num')).toHaveText(spaced('+PLN 2,100'));
  await expect(monthCell(row(disposed, 'Flat A')).locator('.sub')).toHaveText(en.result);
  await expect(monthCell(row(disposed, 'Home')).locator('.num')).toHaveText(spaced('PLN 400'));
  await expect(monthCell(row(disposed, 'Home')).locator('.sub')).toHaveText(en.costs);
  const cards = page.getByRole('region', { name: en.summary });
  await expect(cards).toBeVisible();
  await expect(cards).toContainText('Rental income');
  await expect(cards).toContainText('Cost of living');
  await page.getByRole('button', { name: 'Next month', exact: true }).click();
  await expect(page.getByRole('region', { name: en.summary })).toHaveCount(0);

  await page.getByRole('button', { name: /^Valuations: Flat A/ }).click();
  const valuations = page.getByRole('dialog', { name: 'Valuations: Flat A', exact: true });
  await expect(valuations.getByRole('row')).toHaveCount(2);
  await expect(valuations).toContainText('PLN 500,000');
  await page.keyboard.press('Escape');

  const detail = await invoke<{ totals: { income: number } }>(page, 'property_detail', { assetId: flat, month: monthKey(0) });
  expect(detail.totals.income).toBe(630_000);
  await row(disposed, 'Flat A').getByRole('link', { name: 'Flat A', exact: true }).click();
  await expect(page.getByRole('heading', { level: 1, name: 'Flat A', exact: true })).toBeVisible();
  await expect(page.locator('.disposal-status strong')).toHaveText(en.detailHandedOver(dateText(day(-1, 15))));

  await openMonth(page);
  await expect(buttonRow(page, 'Rent this month').locator('.what small')).toHaveText('Rent · Flat A');
  expect((await transactions(page, monthKey(-1))).map((t) => t.description).sort()).toEqual(['Home bills', 'Rent last month']);
});

test('DISP-09 a property archived before BBB-074 is migrated to handed over on its archive date; other archived assets are untouched', async ({ app }) => {
  let page = app.page;
  await startEnglish(page);
  const flat = await createProperty(page, 'Old flat');
  await createProperty(page, 'Flat B');
  const car = await createProperty(page, 'Car', 'vehicle');
  await valuation(page, flat, '2024-01-01', 30_000_000);
  await app.close();

  let db = new DatabaseSync(profileDatabase(app));
  try {
    expect((db.prepare('PRAGMA user_version').get() as { user_version: number }).user_version).toBe(5);
    const columns = dropDisposalColumns(db);
    db.prepare("UPDATE assets SET archived_at = '2025-03-10 14:22:05' WHERE id = ?").run(flat);
    db.prepare("UPDATE assets SET archived_at = '2025-01-02 08:00:00' WHERE id = ?").run(car);
    db.exec('PRAGMA user_version = 4');
    expect((db.prepare('PRAGMA table_info(assets)').all() as { name: string }[]).map((c) => c.name)).toEqual(columns);
  } finally {
    db.close();
  }

  await app.launch();
  await openProfileAfterRestart(app);
  page = app.page;
  const migrated = await asset(page, 'Old flat');
  expect(migrated).toMatchObject({ archived: true, disposal: 'handed_over', disposed_on: '2025-03-10', sale_price: null, sale_account_id: null, disposal_note: '' });
  expect(await asset(page, 'Car')).toMatchObject({ archived: true, disposal: null });
  expect((await asset(page, 'Flat B')).disposal).toBeNull();

  await openProperties(page);
  expect(await groupNames(page)).toEqual([en.rental, en.disposedGroup]);
  const oldRow = row(group(page, en.disposedGroup), 'Old flat');
  await expect(statusCell(oldRow).locator('.status')).toHaveText(en.handedOverStatus('10/03/2025'));
  await expect(oldRow.getByRole('button', { name: en.undoHandOver('Old flat'), exact: true })).toBeVisible();
  await expect(page.getByRole('button', { name: /^Restore/ })).toHaveCount(0);
  await expect(page.getByText('Car', { exact: true })).toHaveCount(0);
  const marchWorth = await invoke<Summary[]>(page, 'year_summary', { year: 2025, assetId: null });
  expect(marchWorth[1].net_worth - marchWorth[2].net_worth).toBe(30_000_000);

  await oldRow.getByRole('button', { name: en.undoHandOver('Old flat'), exact: true }).click();
  await acceptConfirm(page, undoHandOverConfirm('Old flat'));
  await expect(toast(page, en.undone('Old flat'))).toBeVisible();
  expect(await groupNames(page)).toEqual([en.rental]);
  await sellInUi(page, 'Old flat', '320000', { account: 'PKO · PLN', date: '2025-03-10' });

  await app.close();
  db = new DatabaseSync(profileDatabase(app));
  try {
    expect((db.prepare('PRAGMA user_version').get() as { user_version: number }).user_version).toBe(5);
    expect(db.prepare('SELECT name, archived_at, disposal FROM assets ORDER BY id').all()).toEqual([
      { name: 'Old flat', archived_at: '2025-03-10', disposal: 'sold' },
      { name: 'Flat B', archived_at: null, disposal: null },
      { name: 'Car', archived_at: '2025-01-02 08:00:00', disposal: null },
    ]);
  } finally {
    db.close();
  }
});

test('DISP-10 sold and handed-over properties get their own suffix in the property filter and in Quick add, and are not offered for new lines', async ({ page }) => {
  const pko = await startEnglish(page);
  const active = await createProperty(page, 'Flat A');
  const sold = await createProperty(page, 'Flat S');
  const handed = await createProperty(page, 'Flat H');
  const bills = await categoryId(page, 'Bills');
  await record(page, 'expense', pko, today, 'Bill S', [[10_000, bills, sold]]);
  await record(page, 'expense', pko, today, 'Bill H', [[20_000, bills, handed]]);
  expect(await dispose(page, sold, 'sold', today, 0, pko)).toBe('ok');
  expect(await dispose(page, handed, 'handed_over', today)).toBe('ok');

  await openMonth(page);
  const filter = page.getByRole('combobox', { name: en.filter, exact: true });
  expect(await optionTexts(filter)).toEqual([en.allProperties, 'Flat A', en.handedOverSuffix('Flat H'), en.soldSuffix('Flat S')]);
  await filter.selectOption({ label: en.soldSuffix('Flat S') });
  await expect.poll(async () => (await monthRows(page)).map((r) => r.split(' | ')[1])).toEqual(['Bill S']);
  await filter.selectOption({ label: en.allProperties });

  await page.getByRole('navigation').getByRole('button', { name: /Add/ }).click();
  let dialog = quickAdd(page);
  await dialog.getByRole('button', { name: 'Bills', exact: true }).click();
  await expect(dialog.getByRole('combobox', { name: /^Property/ }).locator('option')).toHaveText([en.noProperty, 'Flat A']);
  await dialog.getByRole('button', { name: 'Close', exact: true }).click();

  await buttonRow(page, 'Bill S').click();
  dialog = page.getByRole('dialog', { name: 'Edit transaction' });
  await expect(dialog.getByRole('combobox', { name: /^Property/ }).locator('option:checked')).toHaveText(en.soldSuffix('Flat S'));
  await dialog.getByRole('button', { name: 'Close', exact: true }).click();
  await buttonRow(page, 'Bill H').click();
  await expect(dialog.getByRole('combobox', { name: /^Property/ }).locator('option:checked')).toHaveText(en.handedOverSuffix('Flat H'));
  await dialog.getByRole('button', { name: 'Close', exact: true }).click();

  expect(await invokeError(page, 'create_transaction', { input: transactionInput('expense', pko, today, 'New on sold', [[100, bills, sold]]) })).toBe('asset_archived');
  await page.getByRole('navigation').getByRole('button', { name: /Add/ }).click();
  dialog = quickAdd(page);
  await dialog.getByLabel('Amount').fill('70');
  await dialog.getByRole('button', { name: 'Bills', exact: true }).click();
  await dialog.getByRole('combobox', { name: /^Property/ }).selectOption({ label: 'Flat A' });
  expect(await dispose(page, active, 'sold', today, 0, pko)).toBe('ok');
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog.getByRole('alert')).toHaveText(en.assetArchived);
});

test('DISP-11 selling and handing over in Polish: dialogs, toasts, statuses, month view row, detail header and suffixes', async ({ page }) => {
  await startPolish(page);
  const konto = await createAccount(page, 'Konto główne');
  const flat = await createProperty(page, 'Mieszkanie');
  await createProperty(page, 'Działka', 'own_use');
  await valuation(page, flat, day(-6, 1), 40_000_000);
  await openProperties(page, 'pl');

  await page.getByRole('button', { name: pl.sell('Mieszkanie'), exact: true }).click();
  const dialog = sellDialog(page, 'pl');
  await expect(dialog.getByText(pl.sellHint)).toBeVisible();
  await expect(dialog.getByLabel(pl.saleDate, { exact: true })).toHaveValue(today);
  await expect(priceField(dialog, 'PLN', 'pl')).toBeVisible();
  expect(await optionTexts(accountSelect(dialog, 'pl'))).toEqual(['Konto główne · PLN']);
  await expect(dialog.getByLabel(pl.note, { exact: true })).toBeVisible();
  await expect(dialog.getByRole('button', { name: pl.cancel, exact: true })).toBeVisible();
  await priceField(dialog, 'PLN', 'pl').fill('450000,50');
  await dialog.getByRole('button', { name: pl.sellSubmit, exact: true }).click();
  await expect(toast(page, pl.sold('Mieszkanie'))).toBeVisible();

  await page.getByRole('button', { name: pl.handOver('Działka'), exact: true }).click();
  await expect(handOverDialog(page, 'pl').getByText(pl.handOverHint)).toBeVisible();
  await handOverDialog(page, 'pl').getByRole('button', { name: pl.handOverSubmit, exact: true }).click();
  await expect(toast(page, pl.handedOver('Działka'))).toBeVisible();

  expect(await groupNames(page)).toEqual([pl.disposedGroup]);
  const disposed = group(page, pl.disposedGroup);
  await expect(disposed.getByRole('columnheader')).toHaveText(pl.disposedHeaders);
  await expect(statusCell(row(disposed, 'Mieszkanie', 'pl')).locator('.status')).toHaveText(spaced(pl.soldStatus(dateText(today, 'pl'), '450 000,50 zł')));
  await expect(statusCell(row(disposed, 'Działka', 'pl')).locator('.status')).toHaveText(pl.handedOverStatus(dateText(today, 'pl')));
  await expect(monthCell(row(disposed, 'Mieszkanie', 'pl')).locator('.sub')).toHaveText(pl.result);
  await expect(monthCell(row(disposed, 'Działka', 'pl')).locator('.sub')).toHaveText(pl.costs);
  expect((await transactions(page)).map((t) => [t.description, t.account_id, t.amount])).toEqual([[pl.saleDescription('Mieszkanie'), konto, 45_000_050]]);

  await row(disposed, 'Mieszkanie', 'pl').getByRole('link', { name: 'Mieszkanie', exact: true }).click();
  await expect(page.locator('.disposal-status strong')).toHaveText(spaced(pl.detailSold(dateText(today, 'pl'), '450 000,50 zł')));

  await openMonth(page, 'pl');
  const link = saleRow(page, pl.saleDescription('Mieszkanie'));
  await expect(link.locator('.what small')).toHaveText(pl.saleLine);
  await expect(link).toHaveAttribute('title', pl.saleHint);
  await expect(page.getByRole('group', { name: 'Filtr rodzaju' }).getByRole('button', { name: /^Przychody · 1$/ })).toBeVisible();
  const filter = page.getByRole('combobox', { name: pl.filter, exact: true });
  expect(await optionTexts(filter)).toEqual([pl.allProperties, pl.handedOverSuffix('Działka'), pl.soldSuffix('Mieszkanie')]);

  await openProperties(page, 'pl');
  await page.getByRole('button', { name: pl.undoSale('Mieszkanie'), exact: true }).click();
  await acceptConfirm(page, undoSaleConfirm('Mieszkanie', 'pl'));
  await expect(toast(page, pl.undone('Mieszkanie'))).toBeVisible();
  await page.getByRole('button', { name: pl.undoHandOver('Działka'), exact: true }).click();
  await acceptConfirm(page, undoHandOverConfirm('Działka', 'pl'));
  await expect(toast(page, pl.undone('Działka'))).toBeVisible();
  expect(await groupNames(page)).toEqual([pl.rental, pl.ownUse]);
  expect(await transactions(page)).toEqual([]);
});

test('DISP-12 at 960x640 rows with Edit, Sell and Hand over, the disposed row and the sell dialog fit', async ({ page }) => {
  await startPolish(page);
  await createAccount(page, 'Konto z bardzo długą nazwą do sprawdzenia układu');
  const longName = 'Mieszkanie przy bardzo długiej ulicy Testowej numer sto dwadzieścia trzy';
  await createProperty(page, longName);
  await createProperty(page, 'Dom', 'own_use');
  const sold = await createProperty(page, 'Lokal sprzedany przy ulicy o bardzo długiej nazwie numer czterdzieści');
  const accountsList = await accounts(page);
  expect(await dispose(page, sold, 'sold', today, 999_999_999, accountsList[0].id, 'Notatka o sprzedaży, która jest dość długa i powinna się zawinąć')).toBe('ok');
  await page.setViewportSize({ width: 960, height: 640 });
  await openProperties(page, 'pl');
  await expect(page.getByRole('status')).toHaveCount(0, { timeout: 15_000 });

  const overflow = await page.evaluate(() => ({
    page: document.documentElement.scrollWidth - window.innerWidth,
    tables: [...document.querySelectorAll('section.group .table-card')].map((element) => element.scrollWidth - element.clientWidth),
  }));
  test.info().annotations.push({ type: 'overflow', description: JSON.stringify(overflow) });
  expect.soft(overflow.page).toBeLessThanOrEqual(0);
  for (const table of overflow.tables) expect.soft(table).toBeLessThanOrEqual(1);
  for (const name of [longName, 'Dom']) {
    for (const button of [pl.edit(name), pl.sell(name), pl.handOver(name)].map((label) => page.getByRole('button', { name: label, exact: true }))) {
      await button.scrollIntoViewIfNeeded();
      await expectInViewport(page, button);
      await expectUncovered(button);
    }
  }
  const soldName = 'Lokal sprzedany przy ulicy o bardzo długiej nazwie numer czterdzieści';
  for (const button of [pl.edit(soldName), pl.undoSale(soldName)].map((label) => page.getByRole('button', { name: label, exact: true }))) {
    await button.scrollIntoViewIfNeeded();
    await expectInViewport(page, button);
    await expectUncovered(button);
  }
  await expect(statusCell(row(group(page, pl.disposedGroup), soldName, 'pl')).locator('.status')).toHaveText(spaced(pl.soldStatus(dateText(today, 'pl'), '9 999 999,99 zł')));

  await page.getByRole('button', { name: pl.sell(longName), exact: true }).click();
  const dialog = sellDialog(page, 'pl');
  await expectInViewport(page, dialog);
  for (const control of [
    dialog.getByLabel(pl.saleDate, { exact: true }),
    priceField(dialog, 'PLN', 'pl'),
    accountSelect(dialog, 'pl'),
    dialog.getByLabel(pl.note, { exact: true }),
    dialog.getByRole('button', { name: pl.cancel, exact: true }),
    dialog.getByRole('button', { name: pl.sellSubmit, exact: true }),
  ]) {
    await expectInViewport(page, control);
    await expectUncovered(control);
  }
  expect(await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth)).toBeLessThanOrEqual(0);
});

test('DISP-13 a sale does not hide the suggestion of an ordinary transaction with the same description', async ({ page }) => {
  const pko = await startEnglish(page);
  const flat = await createProperty(page, 'Flat A');
  const bills = await categoryId(page, 'Bills');
  await record(page, 'expense', pko, day(-1, 10), en.saleDescription('Flat A'), [[1_000, bills, null]]);
  const before = await invoke<{ description: string; kind: string }[]>(page, 'suggest', { prefix: 'Sale' });
  expect(before.map((s) => [s.description, s.kind])).toEqual([[en.saleDescription('Flat A'), 'expense']]);
  expect(await dispose(page, flat, 'sold', today, 60_000_000, pko)).toBe('ok');
  const after = await invoke<{ description: string; kind: string }[]>(page, 'suggest', { prefix: 'Sale' });
  expect(after.map((s) => [s.description, s.kind])).toEqual([[en.saleDescription('Flat A'), 'expense']]);
});
