import { test, expect } from './fixtures';
import { activeFilters, choosePeriod, closeFilters, goTo, isoDate, kpi, monthInText, openFilters, periodSelect, startApp } from './helpers';
import type { Locator, Page } from '@playwright/test';

type Invoke = { __TAURI_INTERNALS__: { invoke: (cmd: string, args: unknown) => Promise<unknown> } };

interface NetWorthPart {
  kind: string;
  account_type: string | null;
  amount: number;
  share: number | null;
  gain: number | null;
  types: { name: string; amount: number }[];
}

interface NetWorthParts {
  date: string;
  total: number;
  funds: number;
  missing_rate: boolean;
  parts: NetWorthPart[];
}

interface InvestmentRow {
  id: number;
  name: string;
  value: number;
  paid_in: number;
  withdrawn: number;
  gain: number;
  base_gain: number | null;
}

const now = new Date();
const today = isoDate(now);
const thisMonth = today.slice(0, 7);
const firstDay = `${thisMonth}-01`;
const monthEnd = isoDate(new Date(now.getFullYear(), now.getMonth() + 1, 0));
const windowStart = isoDate(new Date(now.getFullYear(), now.getMonth() - 11, 1)).slice(0, 7);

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

function spacedName(text: string) {
  return new RegExp(`^${text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&').replace(/ /g, '\\s')}$`);
}

async function invoke<T>(page: Page, command: string, args: Record<string, unknown> = {}): Promise<T> {
  return page.evaluate(({ command, args }) => (window as unknown as Invoke).__TAURI_INTERNALS__.invoke(command, args), { command, args }) as Promise<T>;
}

async function createAccount(page: Page, name: string, type: string, currency: string, openingBalance: number) {
  return invoke<number>(page, 'create_account', {
    input: { name, type, loan_direction: null, counterparty: null, due_date: null, currency, opening_balance: openingBalance, opening_date: day(-60), notes: '' },
  });
}

async function categoryId(page: Page, name: string, kind: 'income' | 'expense') {
  const categories = await invoke<{ id: number; name: string; kind: string }[]>(page, 'list_categories');
  return categories.find((c) => c.name === name && c.kind === kind)!.id;
}

async function typeId(page: Page, name: string) {
  return (await invoke<{ id: number; name: string }[]>(page, 'list_investment_types')).find((t) => t.name === name)!.id;
}

async function createInvestment(page: Page, name: string, type: string, account: number, date: string, amount: number) {
  return invoke<number>(page, 'create_investment', {
    input: { name, investment_type_id: await typeId(page, type), currency: 'PLN', notes: '', account_id: account, pair_account_id: null, date, amount, amount_to: null },
    today,
  });
}

async function record(page: Page, kind: 'income' | 'expense', account: number, date: string, description: string, amount: number, category: number, asset: number | null = null) {
  return invoke<number>(page, 'create_transaction', {
    input: {
      kind,
      date,
      description,
      account_id: account,
      to_account_id: null,
      amount,
      amount_to: null,
      lines: [{ amount, category_id: category, asset_id: asset, increases_asset_value: false }],
    },
  });
}

async function enableInvestments(page: Page) {
  await goTo(page, 'Settings');
  const toggle = page.getByRole('checkbox', { name: /^Investments/ });
  await toggle.check();
  await expect(toggle).toBeChecked();
}

async function openSummary(page: Page) {
  await goTo(page, 'Transactions');
  await goTo(page, 'Summary');
  await expect(page.getByRole('heading', { level: 1, name: 'Summary', exact: true })).toBeVisible();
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

function fundsLine(page: Page) {
  return page.locator('.kpis .kpi.accent .funds');
}

async function refreshKpi(page: Page) {
  await page.locator('header').getByRole('button', { name: 'Previous month', exact: true }).click();
  await page.locator('header').getByRole('button', { name: 'Next month', exact: true }).click();
  await expect(periodSelect(page)).toHaveValue(`month:${thisMonth}`);
}

async function cellRows(rows: Locator) {
  return rows.evaluateAll((items) => items.map((row) => [...row.querySelectorAll('th, td')].map((cell) => (cell.textContent ?? '').replace(/\s+/g, ' ').trim())));
}

function worthCard(page: Page) {
  return page.getByRole('region', { name: 'Net worth', exact: true });
}

function historyCard(page: Page) {
  return page.getByRole('region', { name: 'Net worth history', exact: true });
}

async function expectWorthCards(page: Page, shown: boolean) {
  await expect(page.getByRole('heading', { name: 'Net worth', exact: true })).toHaveCount(shown ? 1 : 0);
  await expect(page.getByRole('heading', { name: 'Net worth history', exact: true })).toHaveCount(shown ? 1 : 0);
}

async function monthShortInApp(page: Page, month: string) {
  return page.evaluate((month) => {
    const [year, mon] = month.split('-').map(Number);
    return new Intl.DateTimeFormat('en-GB', { month: 'short' }).format(new Date(year, mon - 1, 1)).replace('.', '');
  }, month);
}

async function chooseAsset(page: Page, label: string, title: 'Transaction filters' | 'Summary filters') {
  const panel = await openFilters(page, title);
  await panel.getByRole('group', { name: 'Investment', exact: true }).getByRole('radio', { name: label, exact: true }).check();
  await closeFilters(page);
}

async function monthRowTitles(page: Page) {
  return (await page.locator('section.list .row .what strong').allTextContents()).map(normalise).sort();
}

test('NW-01 the Net worth card splits net worth into parts with shares, gains and the investment type, equal to the KPI; Invested counts a buy and a partial sale; the history chart follows the period (BBB-051)', async ({ page }) => {
  await startApp(page);
  await enableInvestments(page);
  await invoke(page, 'set_rate', { currency: 'EUR', date: day(-60), rate: 4.25 });
  const pko = await createAccount(page, 'PKO', 'current', 'PLN', 5_000_000);
  await createAccount(page, 'Euro Savings', 'savings', 'EUR', 100_000);
  const flat = await invoke<number>(page, 'create_asset', {
    input: { kind: 'real_estate', role: 'rental', name: 'Flat Oak', purchase_date: day(-60), purchase_price: 30_000_000, currency: 'PLN', notes: '' },
  });
  await invoke(page, 'save_asset_valuation', { assetId: flat, originalDate: null, date: day(-30), value: 32_000_000, today });
  const fund = await createInvestment(page, 'Fund Oak', 'Bonds', pko, day(-40), 1_000_000);
  await invoke(page, 'save_asset_valuation', { assetId: fund, originalDate: null, date: day(-35), value: 1_200_000, today });
  await invoke(page, 'create_loan', { input: { direction: 'lent', counterparty: 'Friend', amount: 200_000, date: day(-40), account_id: pko, due_date: null }, today });
  await invoke(page, 'create_loan', { input: { direction: 'borrowed', counterparty: 'Colleague', amount: 500_000, date: day(-40), account_id: pko, due_date: null }, today });
  await invoke(page, 'buy_investment', { id: fund, input: { account_id: pko, date: firstDay, amount: 300_000, amount_to: null, all: false }, today });
  await invoke(page, 'sell_investment', { id: fund, input: { account_id: pko, date: today, amount: 100_000, amount_to: null, all: false }, today });
  await record(page, 'income', pko, firstDay, 'Salary payment', 600_000, await categoryId(page, 'Salary', 'income'));

  const investmentRow = (await invoke<{ investments: InvestmentRow[] }>(page, 'list_investments', { today })).investments.find((i) => i.id === fund)!;
  expect([investmentRow.value, investmentRow.paid_in, investmentRow.withdrawn, investmentRow.gain]).toEqual([1_400_000, 1_300_000, 100_000, 200_000]);
  expect(await invoke<number>(page, 'invested_in_period', { from: firstDay, to: monthEnd })).toBe(200_000);

  const parts = await invoke<NetWorthParts>(page, 'net_worth_parts', { date: today });
  expect(parts.date).toBe(today);
  expect(parts.parts.map(({ kind, account_type, amount, gain, types }) => ({ kind, account_type, amount, gain, types }))).toEqual([
    { kind: 'accounts', account_type: 'current', amount: 4_700_000, gain: null, types: [] },
    { kind: 'accounts', account_type: 'savings', amount: 425_000, gain: null, types: [] },
    { kind: 'lent', account_type: null, amount: 200_000, gain: null, types: [] },
    { kind: 'properties', account_type: null, amount: 32_000_000, gain: 2_000_000, types: [] },
    { kind: 'investments', account_type: null, amount: 1_400_000, gain: 200_000, types: [{ name: 'Bonds', amount: 1_400_000 }] },
    { kind: 'borrowed', account_type: null, amount: -500_000, gain: null, types: [] },
  ]);
  const positive = 38_725_000;
  for (const part of parts.parts) {
    if (part.amount > 0) expect(part.share).toBeCloseTo(part.amount / positive, 12);
    else expect(part.share).toBeNull();
  }
  expect(parts.total).toBe(38_225_000);
  expect(parts.missing_rate).toBe(false);
  expect((await invoke<{ net_worth: number }>(page, 'month_summary', { month: thisMonth })).net_worth).toBe(parts.total);

  await openSummary(page);
  const month = monthInText(thisMonth);
  await expect.poll(() => dashboardCards(page).then((cards) => cards.map((card) => card.slice(0, 3)))).toEqual([
    ['Income', 'PLN 6,000'],
    ['Expenses', 'PLN 0'],
    ['Balance', '+PLN 6,000', 'savings rate 100%'],
    ['Invested', '+PLN 2,000'],
    expect.arrayContaining(['Net worth', 'PLN 382,250']),
  ]);
  await expect(flowsPeriod(page)).toHaveText(month);
  await expect(page.locator('.kpis > .kpi')).toHaveCount(3);
  const boxes = await page.locator('.kpis > .kpi').evaluateAll((cards) => cards.map((card) => Math.round(card.getBoundingClientRect().top)));
  expect(new Set(boxes).size).toBe(1);
  expect(parts.funds).toBe(4_825_000);
  await expect(fundsLine(page)).toHaveText(/^Cash\sPLN\s48,250$/);

  const card = worthCard(page);
  await expect(card.getByRole('heading', { level: 2, name: 'Net worth', exact: true })).toBeVisible();
  await expect(card.locator('.section-head .muted')).toHaveText(`as of ${dateText(today)}`);
  expect(await cellRows(card.locator('thead tr'))).toEqual([['Part', 'Amount', 'Share', 'Gain/loss']]);
  await expect.poll(() => cellRows(card.locator('tbody tr'))).toEqual([
    ['Current accounts', 'PLN 47,000', '12%', ''],
    ['Savings', 'PLN 4,250', '1%', ''],
    ['Loans given', 'PLN 2,000', '1%', ''],
    ['Properties', 'PLN 320,000', '83%', '+PLN 20,000'],
    ['Investments', 'PLN 14,000', '4%', '+PLN 2,000'],
    ['Bonds', 'PLN 14,000', '', ''],
    ['Loans received', '−PLN 5,000', '', ''],
  ]);
  await expect(card.locator('tbody tr.sub th[scope="row"]')).toHaveText(['Bonds']);
  await expect(card.locator('tbody th[scope="row"]')).toHaveCount(7);
  expect(await cellRows(card.locator('tfoot tr'))).toEqual([['Net worth', 'PLN 382,250', '', '']]);

  const history = historyCard(page);
  const aside = `${await monthShortInApp(page, windowStart)} ${windowStart.slice(0, 4)} – ${await monthShortInApp(page, thisMonth)} ${thisMonth.slice(0, 4)}`;
  await expect(history.locator('.head .muted')).toHaveText(aside);
  const chart = history.getByRole('img');
  await expect(chart).toHaveAccessibleName(spacedName(`Net worth chart from ${monthInText(windowStart)} to ${month}, latest PLN 382,250`));
  const dots = chart.locator('circle title');
  await expect(dots).toHaveCount(12);
  expect(normalise(await dots.last().textContent())).toBe(`${dateText(monthEnd)}: PLN 382,250`);

  const year = thisMonth.slice(0, 4);
  await choosePeriod(page, year);
  await expect(history.locator('.head .muted')).toHaveText(year);
  await expect(chart).toHaveAccessibleName(spacedName(`Net worth chart from ${monthInText(`${year}-01`)} to ${month}, latest PLN 382,250`));
  await expect(dots).toHaveCount(now.getMonth() + 1);
  await expect(card.locator('.section-head .muted')).toHaveText(`as of ${dateText(today)}`);
  await expect(card.locator('tfoot td').first()).toHaveText(/^PLN\s382,250$/);

  await choosePeriod(page, 'last12');
  await expect(history.locator('.head .muted')).toHaveText('Last 12 months');
  await expect(chart).toHaveAccessibleName(spacedName(`Net worth chart from ${monthInText(windowStart)} to ${month}, latest PLN 382,250`));
  await expect(dots).toHaveCount(12);
});

test('NW-02 Investments in the Filters panel: "Investments only" keeps the income linked to investments on Summary and Transactions and hides the net worth cards and Invested; a closed investment comes last (BBB-051)', async ({ page }) => {
  await startApp(page);
  await enableInvestments(page);
  const pko = await createAccount(page, 'PKO', 'current', 'PLN', 2_000_000);
  await createAccount(page, 'Card', 'credit_card', 'PLN', -20_000);
  const fund = await createInvestment(page, 'Fund Oak', 'Shares', pko, day(-40), 500_000);
  const bond = await createInvestment(page, 'Bond Old', 'Bonds', pko, day(-40), 200_000);
  await invoke(page, 'sell_investment', { id: bond, input: { account_id: pko, date: today, amount: 200_000, amount_to: null, all: true }, today });
  await record(page, 'income', pko, firstDay, 'Dividend Oak', 30_000, await categoryId(page, 'Dividends', 'income'), fund);
  await record(page, 'income', pko, firstDay, 'Salary payment', 600_000, await categoryId(page, 'Salary', 'income'));
  await record(page, 'expense', pko, today, 'Groceries', 5_000, await categoryId(page, 'Food', 'expense'));
  expect(await invoke<number>(page, 'invested_in_period', { from: firstDay, to: monthEnd })).toBe(-200_000);
  expect((await invoke<NetWorthParts>(page, 'net_worth_parts', { date: today })).funds).toBe(2_105_000);
  expect((await invoke<{ funds: number }>(page, 'month_summary', { month: thisMonth })).funds).toBe(2_105_000);

  await openSummary(page);
  await refreshKpi(page);
  await expect(kpi(page, 'Cash')).toHaveText(/^PLN\s21,050$/);
  const month = monthInText(thisMonth);
  await expect.poll(() => dashboardCards(page).then((cards) => cards.map((card) => card.slice(0, 2)))).toEqual([
    ['Income', 'PLN 6,300'],
    ['Expenses', 'PLN 50'],
    ['Balance', '+PLN 6,250'],
    ['Invested', '−PLN 2,000'],
    expect.arrayContaining(['Net worth']),
  ]);
  await expect(fundsLine(page)).toHaveText(/^Cash\sPLN\s21,050$/);
  await expectWorthCards(page, true);

  const panel = await openFilters(page, 'Summary filters');
  const group = panel.getByRole('group', { name: 'Investment', exact: true });
  await expect(group.getByRole('radio')).toHaveCount(4);
  expect((await group.locator('label').allTextContents()).map(normalise)).toEqual(['Any', 'Investments only', 'Fund Oak', 'Bond Old (archived)']);
  await expect(group.locator('.group-title')).toHaveCount(0);
  await expect(group.getByRole('radio', { name: 'Any', exact: true })).toBeChecked();
  await closeFilters(page);

  await chooseAsset(page, 'Investments only', 'Summary filters');
  await expect(activeFilters(page).getByRole('button', { name: 'Remove filter: Investments only', exact: true })).toBeVisible();
  await expect.poll(() => dashboardCards(page)).toEqual([
    ['Income', 'PLN 300'],
    ['Expenses', 'PLN 0'],
    ['Balance', '+PLN 300', 'margin 100%'],
  ]);
  await expect(flowsPeriod(page)).toHaveText(month);
  await expect(page.locator('.kpis > .kpi')).toHaveCount(1);
  await expect(fundsLine(page)).toHaveCount(0);
  await expectWorthCards(page, false);
  await expect(page.locator('.kpis').getByText('Invested', { exact: true })).toHaveCount(0);

  await goTo(page, 'Transactions');
  await expect(activeFilters(page).getByRole('button', { name: 'Remove filter: Investments only', exact: true })).toBeVisible();
  await expect.poll(() => monthRowTitles(page)).toEqual(['Dividend Oak']);

  await chooseAsset(page, 'Bond Old (archived)', 'Transaction filters');
  await expect(page.getByText('No transactions for this investment this month.', { exact: true })).toBeVisible();
  await expect.poll(() => monthRowTitles(page)).toEqual([]);

  await chooseAsset(page, 'Any', 'Transaction filters');
  await expect.poll(() => monthRowTitles(page)).toEqual(expect.arrayContaining(['Dividend Oak', 'Groceries', 'Salary payment']));
  await goTo(page, 'Summary');
  await expect.poll(() => dashboardCards(page).then((cards) => cards.length)).toBe(5);
  await expectWorthCards(page, true);
});

test('NW-03 a past month converts a foreign account with the transaction rate of its time, not the later stored rate; a new transaction takes the stored rate on or before its date, otherwise the transaction rate of its time (BBB-166)', async ({ page }) => {
  await startApp(page);
  const monthDay = (offset: number, dayOfMonth: number) => isoDate(new Date(now.getFullYear(), now.getMonth() + offset, dayOfMonth));
  const opening = monthDay(-5, 1);
  const pln = await invoke<number>(page, 'create_account', {
    input: { name: 'Main PLN', type: 'current', loan_direction: null, counterparty: null, due_date: null, currency: 'PLN', opening_balance: 1_000_000, opening_date: opening, notes: '' },
  });
  const eur = await invoke<number>(page, 'create_account', {
    input: { name: 'Euro wallet', type: 'current', loan_direction: null, counterparty: null, due_date: null, currency: 'EUR', opening_balance: 0, opening_date: opening, notes: '' },
  });
  await invoke(page, 'create_transaction', {
    input: { kind: 'transfer', date: monthDay(-3, 10), description: 'Buy euro', account_id: pln, to_account_id: eur, amount: 430_000, amount_to: 100_000, lines: [] },
  });
  await invoke(page, 'set_rate', { currency: 'EUR', date: day(-5), rate: 4.6 });
  const worth = async (offset: number) => (await invoke<{ net_worth: number }>(page, 'month_summary', { month: monthDay(offset, 1).slice(0, 7) })).net_worth;

  expect(await worth(-3)).toBe(570_000 + 430_000);
  expect(await worth(-1)).toBe(570_000 + 430_000);
  expect(await worth(0)).toBe(570_000 + 460_000);

  const food = await categoryId(page, 'Food', 'expense');
  const earlier = await record(page, 'expense', eur, monthDay(-2, 15), 'Dinner abroad', 10_000, food);
  const recent = await record(page, 'expense', eur, today, 'Lunch abroad', 5_000, food);
  const base = async (month: string, id: number) =>
    (await invoke<{ id: number; base_amount: number }[]>(page, 'list_transactions', { month, assetId: null })).find((row) => row.id === id)!.base_amount;
  expect(await base(monthDay(-2, 1).slice(0, 7), earlier)).toBe(43_000);
  expect(await base(thisMonth, recent)).toBe(23_000);

  expect(await worth(-3)).toBe(570_000 + 430_000);
  expect(await worth(-1)).toBe(570_000 + 387_000);
  expect(await worth(0)).toBe(570_000 + 391_000);
});
