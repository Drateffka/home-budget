import { test, expect } from './fixtures';
import { mkdirSync, writeFileSync } from 'node:fs';
import { acceptConfirm, chooseBankFiles, createAccount, fillTransaction, goTo, isoDate, openBankImport, openFinanceSection, openFinanceSettings, quickAdd, startApp, startWithAccount } from './helpers';
import type { Locator, Page } from '@playwright/test';

type Invoke = { __TAURI_INTERNALS__: { invoke: (cmd: string, args: unknown) => Promise<unknown> } };

interface AccountRow {
  id: number;
  name: string;
  type: string;
  currency: string;
  opening_balance: number;
  opening_date: string;
  balance: number;
  paired: boolean;
  investment_name: string | null;
}

interface InvestmentRow {
  id: number;
  name: string;
  type_name: string | null;
  currency: string;
  value: number;
  value_date: string | null;
  paid_in: number;
  withdrawn: number;
  income: number;
  gain: number;
  return_rate: number | null;
  closed: boolean;
  closed_on: string | null;
}

interface InvestmentList {
  investments: InvestmentRow[];
  total_value: number;
  gain_rate: number | null;
}

interface Summary {
  net_worth: number;
  net_worth_change: number;
  funds: number;
  funds_change: number;
  [key: string]: unknown;
}

interface TransactionRow {
  id: number;
  kind: string;
  account_id: number;
  to_account_id: number | null;
  amount: number;
  amount_to: number | null;
}

const now = new Date();
const today = isoDate(now);
const thisMonth = today.slice(0, 7);

function day(offset: number) {
  return isoDate(new Date(now.getFullYear(), now.getMonth(), now.getDate() + offset));
}

function dateText(iso: string) {
  const [y, m, d] = iso.split('-');
  return `${d}/${m}/${y}`;
}

function normalise(text: string | null | undefined) {
  return (text ?? '').replace(/\s+/g, ' ').trim();
}

function escapeRegExp(text: string) {
  return text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
}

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

async function accounts(page: Page) {
  return invoke<AccountRow[]>(page, 'list_accounts', { month: thisMonth });
}

async function balances(page: Page) {
  return Object.fromEntries((await accounts(page)).filter((a) => !a.paired).map((a) => [a.name, a.balance]));
}

async function accountId(page: Page, name: string) {
  return (await accounts(page)).find((a) => a.name === name)!.id;
}

async function investments(page: Page) {
  return invoke<InvestmentList>(page, 'list_investments', { today });
}

async function investment(page: Page, name: string) {
  return (await investments(page)).investments.find((i) => i.name === name)!;
}

function figuresOf(item: InvestmentRow) {
  const { name, value, value_date, paid_in, withdrawn, income, gain, closed, closed_on } = item;
  return { name, value, value_date, paid_in, withdrawn, income, gain, closed, closed_on };
}

async function moneyState(page: Page) {
  const { net_worth, net_worth_change: _, funds: __, funds_change: ___, ...figures } = await invoke<Summary>(page, 'month_summary', { month: thisMonth });
  return { figures, netWorth: net_worth };
}

async function fundsNow(page: Page) {
  return (await invoke<Summary>(page, 'month_summary', { month: thisMonth })).funds;
}

async function renameAccount(page: Page, account: AccountRow, name: string) {
  await invoke(page, 'update_account', {
    id: account.id,
    input: { name, type: account.type, loan_direction: null, counterparty: null, due_date: null, currency: account.currency, opening_balance: account.opening_balance, opening_date: account.opening_date, notes: '', number: null },
  });
}

async function typeId(page: Page, name: string) {
  return (await invoke<{ id: number; name: string }[]>(page, 'list_investment_types')).find((t) => t.name === name)!.id;
}

async function enableInvestments(page: Page) {
  await goTo(page, 'Settings');
  const toggle = page.getByRole('checkbox', { name: /^Investments/ });
  await toggle.check();
  await expect(toggle).toBeChecked();
}

async function openInvestments(page: Page) {
  await goTo(page, 'Transactions');
  await goTo(page, 'Investments');
  await expect(page.getByRole('heading', { level: 1, name: 'Investments', exact: true })).toBeVisible();
}

async function openInvestment(page: Page, name: string) {
  await openInvestments(page);
  await page.getByRole('link', { name, exact: true }).click();
  await expect(page.getByRole('heading', { level: 1, name, exact: true })).toBeVisible();
}

function form(page: Page, name: string) {
  return page.getByRole('form', { name, exact: true });
}

function combo(scope: Locator, label: string) {
  return scope.getByRole('combobox', { name: new RegExp(`^${escapeRegExp(label)}`) });
}

function amountField(scope: Locator, label: string) {
  return scope.getByRole('textbox', { name: new RegExp(`^${escapeRegExp(label)}(\\s*[A-Z]{3})?$`) });
}

function toast(page: Page, text: string) {
  return page.getByRole('status').filter({ hasText: text }).last();
}

async function optionTexts(select: Locator) {
  return (await select.locator('option').allTextContents()).map(normalise);
}

async function statCards(page: Page, name: string) {
  return page
    .getByRole('region', { name, exact: true })
    .locator('.card.stat')
    .evaluateAll((cards) => cards.map((card) => [...card.children].map((child) => (child.textContent ?? '').replace(/\s+/g, ' ').trim())));
}

async function historyRows(page: Page) {
  return page
    .getByRole('region', { name: 'History', exact: true })
    .locator('tbody tr')
    .evaluateAll((rows) => rows.map((row) => [...row.querySelectorAll('td')].slice(0, 4).map((cell) => (cell.textContent ?? '').replace(/\s+/g, ' ').trim())));
}

async function tableRows(table: Locator) {
  return table.locator('tbody tr').evaluateAll((rows) => rows.map((row) => [...row.querySelectorAll('th, td')].map((cell) => (cell.textContent ?? '').replace(/\s+/g, ' ').trim())));
}

async function typeRows(page: Page) {
  return page
    .getByRole('list', { name: 'Investment types', exact: true })
    .locator('li')
    .evaluateAll((items) => items.map((item) => `${item.querySelector('.name')?.textContent?.trim()} | ${item.querySelector('.usage')?.textContent?.trim()}`));
}

async function newInvestment(page: Page, data: { name: string; type?: string; currency?: string; from?: string; date?: string; amount: string; amountIn?: string }) {
  const head = page.locator('.page-head').getByRole('button', { name: 'New investment', exact: true });
  if (await head.count()) await head.click();
  else await page.getByRole('button', { name: 'New investment', exact: true }).click();
  const dialog = form(page, 'New investment');
  await expect(dialog).toBeVisible();
  await dialog.getByRole('textbox', { name: /^Name$/ }).fill(data.name);
  if (data.type) await combo(dialog, 'Type').selectOption({ label: data.type });
  if (data.currency) await combo(dialog, 'Currency').selectOption(data.currency);
  if (data.from) await combo(dialog, 'From account').selectOption({ label: data.from });
  if (data.date) await dialog.getByLabel('Date', { exact: true }).fill(data.date);
  if (data.amountIn) {
    await amountField(dialog, 'Amount from the account').fill(data.amount);
    await amountField(dialog, `Amount in ${data.currency}`).fill(data.amountIn);
  } else {
    await amountField(dialog, 'Amount').fill(data.amount);
  }
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog).toBeHidden();
  await expect(toast(page, 'Investment saved.')).toBeVisible();
  await expect(page.getByRole('heading', { level: 1, name: data.name, exact: true })).toBeVisible();
}

async function trade(page: Page, kind: 'Buy more' | 'Sell' | 'Update value', data: { account?: string; date?: string; amount?: string; other?: string; all?: boolean }) {
  await page.locator('.page-head').getByRole('button', { name: kind, exact: true }).click();
  const dialog = page.getByRole('form', { name: new RegExp(`^${kind} · .+$`) });
  await expect(dialog).toBeVisible();
  if (kind === 'Sell' && data.all === false) await dialog.getByRole('checkbox', { name: 'All of it' }).uncheck();
  if (data.account) await combo(dialog, kind === 'Sell' ? 'To account' : 'From account').selectOption({ label: data.account });
  if (data.date) await dialog.getByLabel('Date', { exact: true }).fill(data.date);
  return dialog;
}

test('INV-01 the Investments module: toggle, sidebar, empty list, the Investment types card (add, reorder, delete with undo, in-use type kept) and the redirect when it is turned off (BBB-122)', async ({ page }) => {
  await startWithAccount(page, { name: 'PKO', balance: '20000' });
  const nav = page.getByRole('navigation');
  const link = nav.getByRole('link', { name: 'Investments', exact: true });
  await expect(link).toHaveCount(0);
  await openFinanceSettings(page);
  await expect(page.getByRole('heading', { name: 'Investment types', exact: true })).toHaveCount(0);

  await goTo(page, 'Settings');
  const toggle = page.getByRole('checkbox', { name: /^Investments/ });
  await expect(toggle).not.toBeChecked();
  await page.getByRole('checkbox', { name: /^Vehicles/ }).check();
  await enableInvestments(page);
  await expect(link).toBeVisible();
  const names = (await nav.getByRole('link').allInnerTexts()).map(normalise);
  expect(names.indexOf('Investments')).toBe(names.indexOf('Vehicles') + 1);

  await openInvestments(page);
  await expect(page.locator('.page-head').getByRole('button')).toHaveCount(0);
  await expect(page.getByText('No investments', { exact: true })).toBeVisible();
  await expect(page.getByRole('button', { name: 'New investment', exact: true })).toHaveCount(1);
  await expect(page.getByRole('region', { name: 'All active investments', exact: true })).toHaveCount(0);

  await openFinanceSettings(page);
  await openFinanceSection(page, 'Investment types');
  await expect(page.getByRole('heading', { level: 2, name: 'Investment types', exact: true })).toBeVisible();
  expect(await typeRows(page)).toEqual(['Bonds | 0 items', 'Shares | 0 items', 'ETF | 0 items', 'Funds | 0 items', 'Other | 0 items']);
  await expect(page.getByRole('button', { name: 'Move up: Bonds', exact: true })).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Move down: Other', exact: true })).toHaveCount(0);
  await page.getByRole('textbox', { name: 'Type name', exact: true }).fill('Crypto');
  await page.getByRole('button', { name: 'New type', exact: true }).click();
  await expect.poll(() => typeRows(page)).toEqual(['Bonds | 0 items', 'Shares | 0 items', 'ETF | 0 items', 'Funds | 0 items', 'Other | 0 items', 'Crypto | 0 items']);
  await page.getByRole('button', { name: 'Move up: Crypto', exact: true }).click();
  await expect.poll(() => typeRows(page)).toEqual(['Bonds | 0 items', 'Shares | 0 items', 'ETF | 0 items', 'Funds | 0 items', 'Crypto | 0 items', 'Other | 0 items']);
  await page.getByRole('button', { name: 'Delete: Crypto', exact: true }).click();
  const deleted = toast(page, 'Deleted the type Crypto.');
  await expect(deleted).toBeVisible();
  await expect.poll(() => typeRows(page)).toEqual(['Bonds | 0 items', 'Shares | 0 items', 'ETF | 0 items', 'Funds | 0 items', 'Other | 0 items']);
  await deleted.getByRole('button', { name: 'Undo', exact: true }).click();
  await expect.poll(() => typeRows(page)).toEqual(['Bonds | 0 items', 'Shares | 0 items', 'ETF | 0 items', 'Funds | 0 items', 'Crypto | 0 items', 'Other | 0 items']);

  const shares = await typeId(page, 'Shares');
  await invoke(page, 'create_investment', {
    input: { name: 'Fund Alpha', investment_type_id: shares, currency: 'PLN', notes: '', account_id: null, pair_account_id: null, date: day(-3), amount: 100_000, amount_to: null },
    today,
  });
  await goTo(page, 'Transactions');
  await openFinanceSettings(page);
  await openFinanceSection(page, 'Investment types');
  await expect.poll(() => typeRows(page)).toContain('Shares | 1 items');
  await expect(page.getByRole('button', { name: 'Delete: Shares', exact: true })).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Rename: Shares', exact: true })).toBeVisible();
  expect(await invokeError(page, 'delete_investment_type', { id: shares })).toBe('investment_type_in_use');

  await openInvestment(page, 'Fund Alpha');
  await goTo(page, 'Settings');
  await toggle.uncheck();
  await expect(link).toHaveCount(0);
  await page.goBack();
  await expect(page).not.toHaveURL(/\/investments/);
  await expect(page.getByRole('heading', { level: 1, name: 'Summary', exact: true })).toBeVisible();
});

test('INV-02 an investment from an account: buy more, a value update, a partial sale, the full sale and its undo, with exact balances, paid in, gain and net worth (BBB-122)', async ({ page }) => {
  await startWithAccount(page, { name: 'PKO', balance: '20000' });
  await createAccount(page, { name: 'Savings', balance: '5000' });
  await enableInvestments(page);
  const before = await moneyState(page);
  const fundsBefore = await fundsNow(page);
  await openInvestments(page);

  await page.getByRole('button', { name: 'New investment', exact: true }).click();
  const dialog = form(page, 'New investment');
  await expect(dialog).toBeVisible();
  await expect(dialog.getByRole('textbox', { name: /^Name$/ })).toBeFocused();
  await expect(combo(dialog, 'Type').locator('option')).toHaveText(['Bonds', 'Shares', 'ETF', 'Funds', 'Other']);
  await expect(combo(dialog, 'Currency')).toHaveValue('PLN');
  const sources = await optionTexts(combo(dialog, 'From account'));
  expect(sources.slice(0, 2).sort()).toEqual(['PKO · PLN', 'Savings · PLN']);
  expect(sources.slice(2)).toEqual(['No transfer']);
  await expect(dialog.getByLabel('Date', { exact: true })).toHaveValue(today);
  await expect(amountField(dialog, 'Amount from the account')).toHaveCount(0);
  await dialog.getByRole('button', { name: 'Cancel', exact: true }).click();
  await expect(dialog).toBeHidden();

  await newInvestment(page, { name: 'Fund Alpha', type: 'Shares', from: 'PKO · PLN', date: day(-20), amount: '10000' });
  await expect(page).toHaveURL(/\/investments\/\d+$/);
  await expect(page.locator('.page-head .meta')).toContainText('Shares · PLN');
  await expect(page.getByRole('link', { name: 'Back to investments', exact: true })).toBeVisible();
  for (const name of ['Buy more', 'Update value', 'Sell', 'Add income', 'Edit: Fund Alpha', 'Delete: Fund Alpha']) await expect(page.getByRole('button', { name, exact: true })).toBeVisible();
  await expect.poll(() => statCards(page, 'Fund Alpha')).toEqual([
    ['Value', 'PLN 10,000', `as of ${dateText(day(-20))}`],
    ['Paid in', 'PLN 10,000'],
    ['Gain/loss', 'PLN 0', '0.0% of the money paid in'],
  ]);
  await expect.poll(() => historyRows(page)).toEqual([[dateText(day(-20)), 'Buy', 'PLN 10,000.00', 'PKO']]);
  expect(figuresOf(await investment(page, 'Fund Alpha'))).toMatchObject({ value: 1_000_000, paid_in: 1_000_000, withdrawn: 0, gain: 0, closed: false });
  expect(await balances(page)).toEqual({ PKO: 1_000_000, Savings: 500_000 });
  expect((await accounts(page)).filter((a) => a.paired).map((a) => a.name)).toEqual(['Fund Alpha']);
  expect(await moneyState(page)).toEqual(before);
  expect((await fundsNow(page)) - fundsBefore).toBe(-1_000_000);

  const buy = await trade(page, 'Buy more', { account: 'PKO · PLN', date: day(-10) });
  await expect(buy).toHaveAccessibleName('Buy more · Fund Alpha');
  await expect(buy.locator('h2 + p')).toHaveText('PLN');
  await expect(buy.getByRole('button', { name: 'Save', exact: true })).toHaveText(/^Save\s*\(Enter\)$/);
  await amountField(buy, 'Amount').fill('2000');
  await buy.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(buy).toBeHidden();
  await expect(toast(page, 'Buy saved.')).toBeVisible();
  await expect.poll(() => statCards(page, 'Fund Alpha')).toEqual([
    ['Value', 'PLN 12,000', `as of ${dateText(day(-10))}`],
    ['Paid in', 'PLN 12,000'],
    ['Gain/loss', 'PLN 0', '0.0% of the money paid in'],
  ]);
  expect(await balances(page)).toEqual({ PKO: 800_000, Savings: 500_000 });
  expect(await moneyState(page)).toEqual(before);
  expect((await fundsNow(page)) - fundsBefore).toBe(-1_200_000);

  const value = await trade(page, 'Update value', { date: day(-5) });
  await expect(value).toHaveAccessibleName('Update value · Fund Alpha');
  await expect(value.locator('h2 + p')).toHaveText('currently PLN 12,000.00');
  await amountField(value, 'Value').fill('13000');
  await value.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(value).toBeHidden();
  await expect(toast(page, 'Value saved.')).toBeVisible();
  await expect.poll(() => statCards(page, 'Fund Alpha')).toEqual([
    ['Value', 'PLN 13,000', `as of ${dateText(day(-5))}`],
    ['Paid in', 'PLN 12,000'],
    ['Gain/loss', '+PLN 1,000', '8.3% of the money paid in'],
  ]);
  const valued = await moneyState(page);
  expect(valued.figures).toEqual(before.figures);
  expect(valued.netWorth - before.netWorth).toBe(100_000);

  const partial = await trade(page, 'Sell', {});
  await expect(partial).toHaveAccessibleName('Sell · Fund Alpha');
  await expect(partial.locator('h2 + p')).toHaveText('value PLN 13,000.00');
  await expect(partial.getByRole('button', { name: 'Sell', exact: true })).toHaveText(/^Sell\s*\(Enter\)$/);
  await expect(partial.getByRole('checkbox', { name: 'All of it' })).toBeChecked();
  await expect(amountField(partial, 'Amount')).toHaveValue('13000.00');
  await partial.getByRole('checkbox', { name: 'All of it' }).uncheck();
  await combo(partial, 'To account').selectOption({ label: 'Savings · PLN' });
  await amountField(partial, 'Amount').fill('3000');
  await partial.getByRole('button', { name: 'Sell', exact: true }).click();
  await expect(partial).toBeHidden();
  await expect(toast(page, 'Sale saved.')).toBeVisible();
  await expect.poll(() => statCards(page, 'Fund Alpha')).toEqual([
    ['Value', 'PLN 10,000', `as of ${dateText(today)}`],
    ['Paid in', 'PLN 12,000', 'withdrawn PLN 3,000 · income PLN 0'],
    ['Gain/loss', '+PLN 1,000', '8.3% of the money paid in'],
  ]);
  expect(await balances(page)).toEqual({ PKO: 800_000, Savings: 800_000 });
  expect((await moneyState(page)).netWorth).toBe(valued.netWorth);
  const open = figuresOf(await investment(page, 'Fund Alpha'));
  expect(open).toMatchObject({ value: 1_000_000, paid_in: 1_200_000, withdrawn: 300_000, gain: 100_000, closed: false, closed_on: null });

  const full = await trade(page, 'Sell', { account: 'Savings · PLN' });
  await expect(amountField(full, 'Amount')).toHaveValue('10000.00');
  await full.getByRole('button', { name: 'Sell', exact: true }).click();
  await expect(full).toBeHidden();
  await expect(toast(page, 'Sale saved.')).toBeVisible();
  await expect(page.locator('.page-head .pill')).toHaveText(`Sold on ${dateText(today)}`);
  for (const name of ['Buy more', 'Update value', 'Sell', 'Add income']) await expect(page.locator('.page-head').getByRole('button', { name, exact: true })).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Undo sale', exact: true })).toBeVisible();
  await expect.poll(() => statCards(page, 'Fund Alpha')).toEqual([
    ['Paid in', 'PLN 12,000'],
    ['Withdrawn', 'PLN 13,000'],
    ['Gain on sale', '+PLN 1,000', '8.3% of the money paid in'],
  ]);
  await expect.poll(() => historyRows(page)).toEqual([
    [dateText(today), 'Sale · all of it', 'PLN 10,000.00', 'Savings'],
    [dateText(today), 'Sale', 'PLN 3,000.00', 'Savings'],
    [dateText(day(-5)), 'Value update', 'PLN 13,000.00', ''],
    [dateText(day(-10)), 'Buy', 'PLN 2,000.00', 'PKO'],
    [dateText(day(-20)), 'Buy', 'PLN 10,000.00', 'PKO'],
  ]);
  expect(figuresOf(await investment(page, 'Fund Alpha'))).toMatchObject({ value: 0, paid_in: 1_200_000, withdrawn: 1_300_000, gain: 100_000, closed: true, closed_on: today });
  expect(await balances(page)).toEqual({ PKO: 800_000, Savings: 1_800_000 });
  const closed = await moneyState(page);
  expect(closed.figures).toEqual(before.figures);
  expect(closed.netWorth).toBe(valued.netWorth);

  await openInvestments(page);
  await expect(page.getByRole('region', { name: 'All active investments', exact: true })).toHaveCount(0);
  const closedList = page.locator('details.closed');
  await expect(closedList.locator('summary')).toHaveText('Closed (1)');
  await closedList.locator('summary').click();
  expect(await tableRows(closedList.getByRole('table'))).toEqual([[`Fund Alpha Shares · sold on ${dateText(today)}`, '+PLN 1,000 (+8.3%)']]);

  await closedList.getByRole('link', { name: 'Fund Alpha', exact: true }).click();
  await page.getByRole('button', { name: 'Undo sale', exact: true }).click();
  await acceptConfirm(page, { title: 'Undo the sale of Fund Alpha?', button: 'Undo sale' });
  await expect(toast(page, 'Sale undone.')).toBeVisible();
  await expect(page.locator('.page-head .pill')).toHaveCount(0);
  await expect.poll(async () => figuresOf(await investment(page, 'Fund Alpha'))).toEqual(open);
  expect(await balances(page)).toEqual({ PKO: 800_000, Savings: 800_000 });
  expect(await moneyState(page)).toEqual(valued);
  await expect.poll(() => historyRows(page)).toEqual([
    [dateText(today), 'Sale', 'PLN 3,000.00', 'Savings'],
    [dateText(day(-5)), 'Value update', 'PLN 13,000.00', ''],
    [dateText(day(-10)), 'Buy', 'PLN 2,000.00', 'PKO'],
    [dateText(day(-20)), 'Buy', 'PLN 10,000.00', 'PKO'],
  ]);
});

test('INV-03 "No transfer" start, a dividend through Add income, deleting a value update with undo, and the list summary over two investments (BBB-122)', async ({ page }) => {
  await startWithAccount(page, { name: 'PKO', balance: '20000' });
  await enableInvestments(page);
  const shares = await typeId(page, 'Shares');
  await invoke(page, 'create_investment', {
    input: { name: 'Fund Alpha', investment_type_id: shares, currency: 'PLN', notes: '', account_id: await accountId(page, 'PKO'), pair_account_id: null, date: day(-20), amount: 1_000_000, amount_to: null },
    today,
  });
  const before = await moneyState(page);
  await openInvestments(page);

  await newInvestment(page, { name: 'Bond Beta', type: 'Bonds', from: 'No transfer', date: day(-20), amount: '5000' });
  expect(figuresOf(await investment(page, 'Bond Beta'))).toMatchObject({ value: 500_000, value_date: day(-20), paid_in: 500_000, withdrawn: 0, gain: 0 });
  expect(await balances(page)).toEqual({ PKO: 1_000_000 });
  const started = await moneyState(page);
  expect(started.figures).toEqual(before.figures);
  expect(started.netWorth - before.netWorth).toBe(500_000);

  await openInvestment(page, 'Fund Alpha');
  await page.getByRole('button', { name: 'Add income', exact: true }).click();
  const dialog = quickAdd(page);
  await expect(dialog).toBeVisible();
  await expect(dialog.getByRole('tab', { name: 'Income', exact: true })).toHaveAttribute('aria-selected', 'true');
  const assetField = combo(dialog, 'Investment');
  await expect(assetField.locator('option:checked')).toHaveText('Fund Alpha');
  await expect(assetField.locator('option').first()).toHaveText('No investment');
  await expect(assetField.locator('optgroup')).toHaveCount(0);
  await fillTransaction(page, { amount: '250', category: 'Interest', description: 'Dividend' });
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog).toBeHidden();
  await expect.poll(() => historyRows(page)).toEqual([
    [dateText(today), 'Income · Interest', '+PLN 250.00', 'PKO'],
    [dateText(day(-20)), 'Buy', 'PLN 10,000.00', 'PKO'],
  ]);
  await expect.poll(() => statCards(page, 'Fund Alpha')).toEqual([
    ['Value', 'PLN 10,000', `as of ${dateText(day(-20))}`],
    ['Paid in', 'PLN 10,000', 'withdrawn PLN 0 · income PLN 250'],
    ['Gain/loss', '+PLN 250', '2.5% of the money paid in'],
  ]);
  const earned = await moneyState(page);
  expect((earned.figures.income as number) - (started.figures.income as number)).toBe(25_000);
  expect(earned.netWorth - started.netWorth).toBe(25_000);

  const value = await trade(page, 'Update value', { date: day(-5) });
  await amountField(value, 'Value').fill('11000');
  await value.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(value).toBeHidden();
  await expect.poll(() => statCards(page, 'Fund Alpha').then((cards) => cards[2])).toEqual(['Gain/loss', '+PLN 1,250', '12.5% of the money paid in']);
  const valued = figuresOf(await investment(page, 'Fund Alpha'));
  expect(valued).toMatchObject({ value: 1_100_000, value_date: day(-5), gain: 125_000, income: 25_000 });

  await page.getByRole('button', { name: `Delete the value update of ${dateText(day(-5))}`, exact: true }).click();
  const deleted = toast(page, `Deleted the value update of ${dateText(day(-5))}.`);
  await expect(deleted).toBeVisible();
  await expect.poll(async () => figuresOf(await investment(page, 'Fund Alpha'))).toMatchObject({ value: 1_000_000, gain: 25_000 });
  await expect.poll(() => statCards(page, 'Fund Alpha').then((cards) => cards[0][1])).toBe('PLN 10,000');
  await deleted.getByRole('button', { name: 'Undo', exact: true }).click();
  await expect.poll(async () => figuresOf(await investment(page, 'Fund Alpha'))).toEqual(valued);

  await openInvestments(page);
  const summary = page.getByRole('region', { name: 'All active investments', exact: true });
  await expect(summary.locator('span')).toHaveText(['PLN 16,000', '+8.3%']);
  const list = await investments(page);
  expect(list.total_value).toBe(1_600_000);
  expect(list.gain_rate).toBeCloseTo(125_000 / 1_500_000, 6);
  await expect(page.locator('.page-head').getByRole('button', { name: 'New investment', exact: true })).toBeVisible();
  await expect(page.getByRole('table').first().getByRole('columnheader')).toHaveText(['Investment', 'Value', 'Paid in', 'Gain/loss']);
  expect(await tableRows(page.getByRole('table').first())).toEqual([
    ['Bonds'],
    ['Bond Beta PLN', `PLN 5,000 as of ${dateText(day(-20))}`, 'PLN 5,000', 'PLN 0 (0.0%)'],
    ['Shares'],
    ['Fund Alpha PLN', `PLN 11,000 as of ${dateText(day(-5))}`, 'PLN 10,000', '+PLN 1,250 (+12.5%)'],
  ]);

  await page.getByRole('navigation').getByRole('button', { name: /Add/ }).click();
  await expect(quickAdd(page)).toBeVisible();
  await expect(quickAdd(page).getByRole('tab', { name: 'Expense', exact: true })).toHaveAttribute('aria-selected', 'true');
  await expect(quickAdd(page).locator('option', { hasText: 'Fund Alpha' })).toHaveCount(0);
  await quickAdd(page).getByRole('tab', { name: 'Income', exact: true }).click();
  await expect(combo(quickAdd(page), 'Investment').locator('option')).toHaveText(['No investment', 'Bond Beta', 'Fund Alpha']);
});

test('INV-04 another currency: create and partial sale with both amounts, the paired account hidden from the account lists and offered as a transfer target, delete with undo (BBB-122)', async ({ page }) => {
  await startWithAccount(page, { name: 'PKO', balance: '20000' });
  await enableInvestments(page);
  await invoke(page, 'set_rate', { currency: 'EUR', date: day(-60), rate: 4.3 });
  const pko = await accountId(page, 'PKO');
  const before = await moneyState(page);
  await openInvestments(page);

  await newInvestment(page, { name: 'Euro Fund', type: 'Funds', currency: 'EUR', from: 'PKO · PLN', date: day(-10), amount: '4300', amountIn: '1000' });
  const created = figuresOf(await investment(page, 'Euro Fund'));
  expect(created).toMatchObject({ value: 100_000, paid_in: 100_000, withdrawn: 0, gain: 0 });
  expect(await balances(page)).toEqual({ PKO: 2_000_000 - 430_000 });
  expect(await moneyState(page)).toEqual(before);
  const paired = (await accounts(page)).find((a) => a.paired)!;
  expect(paired).toMatchObject({ name: 'Euro Fund', balance: 100_000 });

  const sale = await trade(page, 'Sell', { all: false, account: 'PKO · PLN' });
  await amountField(sale, 'Amount in EUR').fill('400');
  await amountField(sale, 'Amount to the account').fill('1800');
  await sale.getByRole('button', { name: 'Sell', exact: true }).click();
  await expect(sale).toBeHidden();
  await expect(toast(page, 'Sale saved.')).toBeVisible();
  const sold = figuresOf(await investment(page, 'Euro Fund'));
  expect(sold).toMatchObject({ value: 60_000, paid_in: 100_000, withdrawn: 40_000, gain: 0, closed: false });
  expect(await balances(page)).toEqual({ PKO: 2_000_000 - 430_000 + 180_000 });
  const transfers = (await invoke<TransactionRow[]>(page, 'list_transactions', { month: thisMonth, assetId: null })).filter((t) => t.kind === 'transfer' && t.account_id === paired.id);
  expect(transfers.map((t) => [t.to_account_id, t.amount, t.amount_to])).toEqual([[pko, 40_000, 180_000]]);
  const afterSale = await moneyState(page);
  await renameAccount(page, paired, 'Broker EUR');
  expect((await accounts(page)).find((a) => a.id === paired.id)).toMatchObject({ name: 'Broker EUR', investment_name: 'Euro Fund', paired: true });

  await goTo(page, 'Accounts & rates');
  await expect(page.locator('.card.account .top strong')).toHaveText(['PKO']);
  await goTo(page, 'Transactions');
  const sidePanel = page.locator('section.card.side').filter({ has: page.getByRole('heading', { name: 'Accounts this month', exact: true }) });
  await expect(sidePanel).toContainText('PKO');
  await expect(sidePanel).not.toContainText('Euro Fund');
  await expect(sidePanel).not.toContainText('Broker EUR');
  await page.getByRole('navigation').getByRole('button', { name: /Add/ }).click();
  const dialog = quickAdd(page);
  await dialog.getByRole('tab', { name: 'Transfer', exact: true }).click();
  expect(await optionTexts(combo(dialog, 'From account'))).toEqual(['PKO · PLN']);
  await expect(combo(dialog, 'To account').locator('optgroup[label="Investments"] option')).toHaveText(['Euro Fund · EUR']);
  await expect(combo(dialog, 'To account').locator('optgroup[label="Accounts"] option')).toHaveCount(0);
  await expect(dialog.locator('option', { hasText: 'Broker EUR' })).toHaveCount(0);
  await dialog.getByRole('button', { name: 'Close', exact: true }).click();
  await expect(dialog).toBeHidden();
  await openInvestments(page);
  await page.locator('.page-head').getByRole('button', { name: 'New investment', exact: true }).click();
  expect(await optionTexts(combo(form(page, 'New investment'), 'From account'))).toEqual(['PKO · PLN', 'No transfer']);
  await form(page, 'New investment').getByRole('button', { name: 'Cancel', exact: true }).click();

  await openInvestment(page, 'Euro Fund');
  await page.getByRole('button', { name: 'Delete: Euro Fund', exact: true }).click();
  await acceptConfirm(page, { title: 'Delete the investment Euro Fund?', message: 'Its buys, sales and value updates go too.', button: 'Delete' });
  await expect(page).toHaveURL(/\/investments$/);
  const deleted = toast(page, 'Deleted the investment Euro Fund.');
  await expect(deleted).toBeVisible();
  await expect(page.getByText('No investments', { exact: true })).toBeVisible();
  expect((await investments(page)).investments).toEqual([]);
  expect((await accounts(page)).map((a) => a.name)).toEqual(['PKO']);
  expect(await balances(page)).toEqual({ PKO: 2_000_000 });
  expect(await moneyState(page)).toEqual(before);

  await deleted.getByRole('button', { name: 'Undo', exact: true }).click();
  await expect.poll(async () => (await investments(page)).investments.map(figuresOf)).toEqual([sold]);
  expect(await balances(page)).toEqual({ PKO: 2_000_000 - 430_000 + 180_000 });
  expect(await moneyState(page)).toEqual(afterSale);
  await expect(page.getByRole('link', { name: 'Euro Fund', exact: true })).toBeVisible();
});

const ersteNumber = '40109000000000000000000001';

function bankDate(dayOfMonth: number) {
  return [String(dayOfMonth).padStart(2, '0'), thisMonth.slice(5), thisMonth.slice(0, 4)].join('-');
}

function spacedNumber(number: string) {
  return `${number.slice(0, 2)} ${number.slice(2).match(/.{4}/g)!.join(' ')}`;
}

function ersteCsv(rows: { title: string; amount: string }[]) {
  const header = `${thisMonth}-28,${bankDate(1)},'${spacedNumber(ersteNumber)},JAN TESTOWY UL. PRZYKLADOWA 1,PLN,"0,00","0,00",${rows.length},`;
  const lines = rows.map((row, index) => [bankDate(1), bankDate(1), row.title, '', '', `"${row.amount}"`, '"0,00"', index + 1, ''].join(','));
  return [header, ...lines, ''].join('\n');
}

test('INV-05 bank import review: an outgoing row offers the investment by its own name in the group "Investments", and choosing it books a transfer into the paired account (BBB-122, tester decision 5)', async ({ app }) => {
  mkdirSync(app.file('bank-files'));
  const file = app.file('bank-files', 'erste.csv');
  writeFileSync(file, ersteCsv([{ title: 'BROKER TOP UP', amount: '-500,00' }]));
  app.env.BBB_E2E_DIALOG_PATH = file;
  await app.restart();
  await startApp(app.page);
  const page = app.page;
  await enableInvestments(page);
  const main = await invoke<number>(page, 'create_account', {
    input: { name: 'Main', type: 'current', loan_direction: null, counterparty: null, due_date: null, currency: 'PLN', opening_balance: 2_000_000, opening_date: day(-90), notes: '', number: ersteNumber },
  });
  const bonds = await typeId(page, 'Bonds');
  await invoke(page, 'create_investment', {
    input: { name: 'Bond Gamma', investment_type_id: bonds, currency: 'PLN', notes: '', account_id: main, pair_account_id: null, date: day(-60), amount: 100_000, amount_to: null },
    today,
  });
  const paired = (await accounts(page)).find((a) => a.paired)!;
  await renameAccount(page, paired, 'Broker cash');
  const before = figuresOf(await investment(page, 'Bond Gamma'));

  await openBankImport(page);
  await chooseBankFiles(page, 'Erste');
  const row = page.getByRole('region', { name: 'Transactions', exact: true }).getByRole('listitem', { name: 'BROKER TOP UP' });
  await expect(row).toHaveCount(1);
  const decision = row.getByRole('combobox', { name: /^Decision:/ });
  await decision.focus();
  const group = decision.locator('optgroup[label="Investments"]');
  await expect(group.locator('option')).toHaveCount(1);
  const option = group.locator(`option[value="transfer.${paired.id}"]`);
  await expect(option).toHaveText('To: Bond Gamma');
  await expect(decision.locator('option', { hasText: 'Broker cash' })).toHaveCount(0);
  await decision.selectOption(`transfer.${paired.id}`);
  await expect(decision).toHaveValue(`transfer.${paired.id}`);
  const similar = page.getByRole('group', { name: /similar/i });
  if (await similar.isVisible()) await similar.getByRole('button', { name: 'Not now', exact: true }).click();
  await page.getByRole('button', { name: 'Import', exact: true }).click();
  const summary = page.getByRole('region', { name: 'Import finished', exact: true });
  await expect(summary).toBeVisible();
  await summary.getByRole('button', { name: 'Done', exact: true }).click();

  const booked = (await invoke<TransactionRow[]>(page, 'list_transactions', { month: thisMonth, assetId: null })).filter((t) => t.kind === 'transfer' && t.to_account_id === paired.id && t.account_id === main);
  expect(booked.map((t) => t.amount)).toContain(50_000);
  const after = figuresOf(await investment(page, 'Bond Gamma'));
  expect(after.paid_in - before.paid_in).toBe(50_000);
  expect(after.value - before.value).toBe(50_000);
  expect((await accounts(page)).find((a) => a.id === main)!.balance).toBe(2_000_000 - 100_000 - 50_000);
});

test('INV-06 the investment page shows the value chart between the cards and the history: buy, value update and today (BBB-070)', async ({ page }) => {
  await startWithAccount(page, { name: 'PKO', balance: '20000' });
  await enableInvestments(page);
  const shares = await typeId(page, 'Shares');
  const id = await invoke<number>(page, 'create_investment', {
    input: { name: 'Fund Delta', investment_type_id: shares, currency: 'PLN', notes: '', account_id: await accountId(page, 'PKO'), pair_account_id: null, date: day(-20), amount: 1_000_000, amount_to: null },
    today,
  });
  await invoke(page, 'save_asset_valuation', { assetId: id, originalDate: null, date: day(-5), value: 1_100_000, today });
  await openInvestment(page, 'Fund Delta');

  const card = page.getByRole('region', { name: 'Value', exact: true });
  await expect(card.getByRole('heading', { level: 2, name: 'Value', exact: true })).toBeVisible();
  const chart = card.getByRole('img');
  const name = `Value chart from ${dateText(day(-20))} to ${dateText(today)}, latest PLN 11,000`;
  await expect(chart).toHaveAccessibleName(new RegExp(`^${escapeRegExp(name).replace(/ /g, '\\s')}$`));
  await expect
    .poll(async () => (await chart.locator('circle title').allTextContents()).map(normalise))
    .toEqual([`${dateText(day(-20))}: PLN 10,000`, `${dateText(day(-5))}: PLN 11,000`, `${dateText(today)}: PLN 11,000`]);
  expect(await invoke(page, 'asset_value_series', { assetId: id, today })).toEqual([
    { date: day(-20), value: 1_000_000 },
    { date: day(-5), value: 1_100_000 },
    { date: today, value: 1_100_000 },
  ]);
  const cardsBox = (await page.getByRole('region', { name: 'Fund Delta', exact: true }).boundingBox())!;
  const chartBox = (await card.boundingBox())!;
  const historyBox = (await page.getByRole('region', { name: 'History', exact: true }).boundingBox())!;
  expect(chartBox.y).toBeGreaterThan(cardsBox.y);
  expect(historyBox.y).toBeGreaterThan(chartBox.y);
});
