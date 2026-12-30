import { test, expect } from './fixtures';
import type { Page } from '@playwright/test';
import {
  activeFilters,
  chooseFilterProperty,
  choosePeriod,
  stepBackToMonth,
  closeFilters,
  filterNote,
  filtersButton,
  goTo,
  lastProfile,
  openFilters,
  openProfile,
  startWithAccount,
  type FiltersTitle,
} from './helpers';

type Invoke = { __TAURI_INTERNALS__: { invoke: (cmd: string, args: unknown) => Promise<unknown> } };

async function invoke<T>(page: Page, command: string, args: Record<string, unknown> = {}): Promise<T> {
  return page.evaluate(({ command, args }) => (window as unknown as Invoke).__TAURI_INTERNALS__.invoke(command, args), { command, args }) as Promise<T>;
}

const year = new Date().getFullYear() - 1;
const eurRate = 4.3;

type Line = [amount: number, category: number, asset: number | null];

async function record(page: Page, kind: 'income' | 'expense', account: number, date: string, description: string, lines: Line[]) {
  await invoke(page, 'create_transaction', {
    input: {
      kind,
      date: `${year}-${date}`,
      description,
      account_id: account,
      to_account_id: null,
      amount: lines.reduce((sum, [amount]) => sum + amount, 0),
      amount_to: null,
      lines: lines.map(([amount, category, asset]) => ({ amount, category_id: category, asset_id: asset })),
    },
  });
}

async function seedYear(page: Page) {
  await startWithAccount(page);
  await goTo(page, 'Settings');
  const toggle = page.getByRole('checkbox', { name: /^Properties/ });
  await toggle.check();
  await expect(toggle).toBeChecked();

  await invoke(page, 'set_rate', { currency: 'EUR', date: `${year - 1}-01-01`, rate: eurRate });
  const pko = (await invoke<{ id: number; name: string }[]>(page, 'list_accounts', { month: `${year}-12` })).find((a) => a.name === 'PKO')!.id;
  const revolut = await invoke<number>(page, 'create_account', {
    input: { name: 'Revolut', type: 'current', loan_direction: null, counterparty: null, due_date: null, currency: 'EUR', opening_balance: 0, opening_date: `${year - 1}-01-01`, notes: '' },
  });
  const property = (name: string) =>
    invoke<number>(page, 'create_asset', { input: { kind: 'real_estate', role: 'rental', name, purchase_date: null, purchase_price: null, currency: 'PLN', notes: '' } });
  const flatA = await property('Flat A');
  const flatB = await property('Flat B');
  const rent = await invoke<number>(page, 'create_category', { kind: 'income', name: 'Rent', expenseClass: null, scope: 'general' });
  const categories = await invoke<{ id: number; name: string }[]>(page, 'list_categories');
  const category = (name: string) => categories.find((c) => c.name === name)!.id;
  const [water, heating, gas, food, salary] = ['Water', 'Heating', 'Gas', 'Food', 'Salary'].map(category);

  await record(page, 'income', pko, '02-03', 'Pay', [[500_000, salary, null]]);
  await record(page, 'expense', revolut, '02-28', 'February water', [[2_001, water, flatA]]);
  await record(page, 'expense', revolut, '03-01', 'Mixed bills', [
    [10_601, water, flatA],
    [5_271, heating, flatA],
    [1_001, gas, flatA],
    [2_001, food, null],
    [4_001, water, flatB],
  ]);
  await record(page, 'expense', pko, '03-12', 'Water from PKO', [[30_000, water, flatA]]);
  await record(page, 'income', revolut, '05-31', 'Rent in euro', [[50_001, rent, flatA]]);
  await record(page, 'expense', pko, '06-05', 'Groceries', [[12_000, food, null]]);
  await record(page, 'income', pko, '06-15', 'Rent of Flat B', [[150_000, rent, flatB]]);
  await record(page, 'expense', revolut, '06-20', 'June heating', [[3_001, heating, flatA]]);
  await invoke(page, 'create_transaction', {
    input: { kind: 'transfer', date: `${year}-03-20`, description: 'To Revolut', account_id: pko, to_account_id: revolut, amount: 43_000, amount_to: 10_000, lines: [] },
  });

  await goTo(page, 'Transactions');
  await stepBackToMonth(page, `${year}-12`);
  await choosePeriod(page, String(year));
  await expect(page.getByRole('heading', { level: 1, name: `Year ${year}` })).toBeVisible();
}

async function openDashboard(page: Page) {
  await goTo(page, 'Summary');
  await expect(page.getByRole('heading', { level: 1, name: 'Summary', exact: true })).toBeVisible();
}

async function openWholeYear(page: Page) {
  await goTo(page, 'Transactions');
  await expect(page.getByRole('heading', { level: 1, name: `Year ${year}` })).toBeVisible();
}

async function toggleFilters(page: Page, title: FiltersTitle, names: string[]) {
  const panel = await openFilters(page, title);
  for (const name of names) await panel.getByRole('checkbox', { name, exact: true }).click();
  await closeFilters(page);
}

async function chooseDates(page: Page, title: FiltersTitle) {
  const dayIndex = (month: number, day: number) => String(Math.round((Date.UTC(year, month - 1, day) - Date.UTC(year, 0, 1)) / 86_400_000));
  const panel = await openFilters(page, title);
  const from = panel.getByRole('slider', { name: 'Date from' });
  const to = panel.getByRole('slider', { name: 'Date to' });
  await from.fill(dayIndex(3, 1));
  await to.fill(dayIndex(5, 31));
  await expect(from).toHaveAttribute('aria-valuetext', `01/03/${year}`);
  await expect(to).toHaveAttribute('aria-valuetext', `31/05/${year}`);
  await closeFilters(page);
}

function cards(page: Page) {
  return page.locator('.kpis > .kpi');
}

function flows(page: Page) {
  return page.locator('.kpis .flows .flow');
}

async function expectCards(page: Page, income: string, expenses: string, balance: string, rate: string) {
  await expect(flows(page)).toHaveCount(3);
  await expect(flows(page).locator('.label')).toHaveText(['Income', 'Expenses', 'Balance']);
  await expect(flows(page).nth(0).locator('.big')).toHaveText(income);
  await expect(flows(page).nth(1).locator('.big')).toHaveText(expenses);
  await expect(flows(page).nth(2).locator('.big')).toHaveText(balance);
  await expect(flows(page).nth(2)).toContainText(rate);
}

async function expectChips(page: Page, names: string[]) {
  const buttons = activeFilters(page).getByRole('button', { name: /^Remove filter: / });
  await expect(buttons).toHaveCount(names.length);
  for (const name of names) await expect(activeFilters(page).getByRole('button', { name: `Remove filter: ${name}`, exact: true })).toBeVisible();
}

async function expectShown(page: Page, income: string, expenses: string) {
  const totals = page.locator('section.list .totals');
  await expect(totals).toHaveText(`Shown: income +PLN ${income}, expenses −PLN ${expenses}`);
  const text = (await totals.textContent())!;
  return [...text.matchAll(/PLN\s([\d,]+\.\d\d)/g)].map((match) => `PLN ${Math.round(Number(match[1].replace(/,/g, ''))).toLocaleString('en-GB')}`);
}

async function expectNetWorth(page: Page, shown: boolean) {
  await expect(cards(page)).toHaveCount(shown ? 2 : 1);
  await expect(cards(page).filter({ hasText: 'Net worth' })).toHaveCount(shown ? 1 : 0);
  await expect(page.getByRole('heading', { name: 'Net worth', exact: true })).toHaveCount(shown ? 1 : 0);
  await expect(page.getByRole('heading', { name: 'Net worth history', exact: true })).toHaveCount(shown ? 1 : 0);
}

async function tableRows(page: Page, name: string, part: 'tbody' | 'tfoot' = 'tbody') {
  return page
    .getByRole('table', { name, exact: true })
    .locator(`${part} tr`)
    .evaluateAll((rows) => rows.map((row) => [...row.children].map((cell) => (cell.textContent ?? '').trim())));
}

function heatNumber(minor: number) {
  return minor ? Math.round(minor / 100).toLocaleString('en-GB') : '–';
}

function heatTotals(name: string, months: number[]) {
  const total = months.reduce((sum, value) => sum + value, 0);
  return [name, ...months.map(heatNumber), heatNumber(total), heatNumber(Math.round(total / months.length))];
}

async function yearFigures(page: Page, count: number) {
  const months = Array.from({ length: count }, (_, i) => `${year}-${String(i + 1).padStart(2, '0')}`);
  const summaries = await Promise.all(months.map((month) => invoke<{ income: number; operating_expenses: number; capital_expenses: number }>(page, 'month_summary', { month })));
  return { income: summaries.map((s) => s.income), expenses: summaries.map((s) => s.operating_expenses + s.capital_expenses) };
}

test('DSH-04 the dashboard and the whole-year Transactions view give the same totals under the shared filters; dates stay on their page and clearing works on both (BBB-099)', async ({ page }) => {
  await seedYear(page);
  await openDashboard(page);
  await expectCards(page, 'PLN 8,650', 'PLN 1,619', '+PLN 7,031', 'savings rate 81%');
  await expectNetWorth(page, true);
  await expect(filterNote(page)).toHaveText('');

  await chooseFilterProperty(page, 'Summary filters', 'Flat A');
  await toggleFilters(page, 'Summary filters', ['Water', 'Rent']);
  await expectCards(page, 'PLN 2,150', 'PLN 842', '+PLN 1,308', 'margin 61%');
  await expectNetWorth(page, false);
  await expect(filterNote(page)).toHaveText('The top bar shows the whole budget; net worth is hidden because the filters cannot split it.');

  await openWholeYear(page);
  await expectChips(page, ['Flat A', 'Water', 'Rent']);
  expect(await expectShown(page, '2,150.04', '841.88')).toEqual(['PLN 2,150', 'PLN 842']);

  await toggleFilters(page, 'Transaction filters', ['Heating', 'Revolut']);
  expect(await expectShown(page, '2,150.04', '897.57')).toEqual(['PLN 2,150', 'PLN 898']);
  await openDashboard(page);
  await expectChips(page, ['Flat A', 'Water', 'Rent', 'Heating', 'Revolut']);
  await expectCards(page, 'PLN 2,150', 'PLN 898', '+PLN 1,252', 'margin 58%');

  const dates = `01/03/${year} – 31/05/${year}`;
  await chooseDates(page, 'Summary filters');
  await expectChips(page, ['Flat A', dates, 'Water', 'Rent', 'Heating', 'Revolut']);
  await expectCards(page, 'PLN 2,150', 'PLN 682', '+PLN 1,468', 'margin 68%');

  await openWholeYear(page);
  await expectChips(page, ['Flat A', 'Water', 'Rent', 'Heating', 'Revolut']);
  await expectShown(page, '2,150.04', '897.57');
  await chooseDates(page, 'Transaction filters');
  await expectChips(page, ['Flat A', dates, 'Water', 'Rent', 'Heating', 'Revolut']);
  expect(await expectShown(page, '2,150.04', '682.49')).toEqual(['PLN 2,150', 'PLN 682']);

  await activeFilters(page).getByRole('button', { name: 'Clear filters' }).click();
  await expect(activeFilters(page)).toHaveCount(0);
  await openDashboard(page);
  await expect(activeFilters(page)).toHaveCount(0);
  await expectCards(page, 'PLN 8,650', 'PLN 1,619', '+PLN 7,031', 'savings rate 81%');
  await expectNetWorth(page, true);

  await toggleFilters(page, 'Summary filters', ['Food', 'PKO']);
  await expectCards(page, 'PLN 0', 'PLN 120', '−PLN 120', 'margin –');
  await expectNetWorth(page, false);
  await activeFilters(page).getByRole('button', { name: 'Clear filters' }).click();
  await expectCards(page, 'PLN 8,650', 'PLN 1,619', '+PLN 7,031', 'savings rate 81%');
  await expectNetWorth(page, true);
  await openWholeYear(page);
  await expect(page.locator('section.list .month-head').first()).toBeVisible();
  await expect(activeFilters(page)).toHaveCount(0);
});

test('DSH-05 heat maps follow the filters and hide without rows; "Show transactions" and a profile switch clear leftover filters (BBB-098, BBB-100)', async ({ app, page }) => {
  await seedYear(page);
  await openDashboard(page);
  const spending = 'Spending map: category × month';
  const income = 'Income map: category × month';
  const spendingCards = page.getByRole('heading', { name: `Expenses by category · ${year}`, exact: true }).or(page.getByRole('heading', { name: spending, exact: true }));
  const incomeCard = page.getByRole('heading', { name: income, exact: true });
  await expect(spendingCards).toHaveCount(2);
  await expect(incomeCard).toBeVisible();
  expect(await tableRows(page, income)).toEqual([
    ['Salary', '–', '5,000', '–', '–', '–', '–', '–', '–', '–', '–', '–', '–', '5,000', '417'],
    ['Rent', '–', '–', '–', '–', '2,150', '1,500', '–', '–', '–', '–', '–', '–', '3,650', '304'],
  ]);
  const figures = await yearFigures(page, 12);
  expect(figures.income).toEqual([0, 500_000, 0, 0, 215_004, 150_000, 0, 0, 0, 0, 0, 0]);
  expect(await tableRows(page, income, 'tfoot')).toEqual([heatTotals('Total', figures.income)]);
  expect(await tableRows(page, income, 'tfoot')).toEqual([['Total', '–', '5,000', '–', '–', '2,150', '1,500', '–', '–', '–', '–', '–', '–', '8,650', '721']]);
  expect(await tableRows(page, spending, 'tfoot')).toEqual([heatTotals('Total', figures.expenses)]);

  await toggleFilters(page, 'Summary filters', ['Salary']);
  await expect(spendingCards).toHaveCount(0);
  await expect(incomeCard).toBeVisible();
  expect(await tableRows(page, income)).toEqual([['Salary', '–', '5,000', '–', '–', '–', '–', '–', '–', '–', '–', '–', '–', '5,000', '417']]);
  expect(await tableRows(page, income, 'tfoot')).toEqual([['Total', '–', '5,000', '–', '–', '–', '–', '–', '–', '–', '–', '–', '–', '5,000', '417']]);

  await toggleFilters(page, 'Summary filters', ['Salary', 'Food']);
  await expectChips(page, ['Food']);
  await expect(incomeCard).toHaveCount(0);
  await expect(spendingCards).toHaveCount(2);
  expect(await tableRows(page, spending)).toEqual([['Food', '–', '–', '86', '–', '–', '120', '–', '–', '–', '–', '–', '–', '206', '17']]);
  expect(await tableRows(page, spending, 'tfoot')).toEqual([['Total', '–', '–', '86', '–', '–', '120', '–', '–', '–', '–', '–', '–', '206', '17']]);

  await toggleFilters(page, 'Summary filters', ['PKO']);
  await expectChips(page, ['Food', 'PKO']);
  await goTo(page, 'Properties');
  await page.getByRole('link', { name: 'Flat A', exact: true }).click();
  await page.getByRole('link', { name: 'Show transactions', exact: true }).click();
  await expectChips(page, ['Flat A']);

  await page.getByRole('navigation').getByRole('button', { name: 'Switch profile' }).click();
  await openProfile(page, lastProfile(app).name);
  await goTo(page, 'Transactions');
  await expect(filtersButton(page)).toHaveText(/^\s*Filters\s*$/);
  await expect(activeFilters(page)).toHaveCount(0);
});
