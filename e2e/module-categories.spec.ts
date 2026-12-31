import { test, expect } from './fixtures';
import { choosePeriod, goTo, isoDate, startWithAccount } from './helpers';
import type { Page } from '@playwright/test';

type Invoke = { __TAURI_INTERNALS__: { invoke: (cmd: string, args: unknown) => Promise<unknown> } };

async function invoke<T>(page: Page, command: string, args: Record<string, unknown> = {}): Promise<T> {
  return page.evaluate(({ command, args }) => (window as unknown as Invoke).__TAURI_INTERNALS__.invoke(command, args), { command, args }) as Promise<T>;
}

const now = new Date();

function day(monthOffset: number, dayOfMonth: number) {
  return isoDate(new Date(now.getFullYear(), now.getMonth() + monthOffset, dayOfMonth));
}

function monthKey(offset: number) {
  return day(offset, 1).slice(0, 7);
}

async function createProperty(page: Page, name: string, role: 'rental' | 'own_use') {
  return invoke<number>(page, 'create_asset', {
    input: { kind: 'real_estate', role, name, purchase_date: null, purchase_price: null, currency: 'PLN', notes: '' },
  });
}

async function createCategory(page: Page, kind: 'income' | 'expense', name: string, expenseClass: 'operating' | 'capital' | null, scope: 'property' | 'general') {
  const categories = await invoke<{ id: number; name: string; kind: string; scope: string; expense_class: string | null }[]>(page, 'list_categories');
  const seeded = categories.find((c) => c.kind === kind && c.scope === scope && c.name === name && c.expense_class === expenseClass);
  return seeded?.id ?? invoke<number>(page, 'create_category', { kind, name, expenseClass, scope });
}

type Line = [amount: number, category: number, asset: number | null];

async function record(page: Page, kind: 'income' | 'expense', account: number, date: string, description: string, lines: Line[]) {
  return invoke<number>(page, 'create_transaction', {
    input: {
      kind,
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

async function setPropertiesModule(page: Page) {
  await goTo(page, 'Settings');
  const toggle = page.getByRole('checkbox', { name: /^Properties/ });
  await toggle.check();
  await expect(toggle).toBeChecked();
}

async function openProperties(page: Page) {
  await goTo(page, 'Properties');
  await expect(page.getByRole('heading', { level: 1, name: 'Properties', exact: true })).toBeVisible();
}

function heatNumber(minor: number) {
  return minor ? Math.round(minor / 100).toLocaleString('en-GB') : '–';
}

function shortPln(minor: number) {
  return `PLN ${Math.round(minor / 100).toLocaleString('en-GB')}`;
}

function heatLine(name: string, months: number[]) {
  const total = months.reduce((sum, value) => sum + value, 0);
  return [name, ...months.map(heatNumber), heatNumber(total), heatNumber(Math.round(total / months.length))];
}

async function tableRows(page: Page, name: string, part: 'tbody' | 'tfoot') {
  return categoriesCard(page)
    .getByRole('table', { name, exact: true })
    .locator(`${part} tr`)
    .evaluateAll((rows) => rows.map((row) => [...row.children].map((cell) => (cell.textContent ?? '').replace(/\s+/g, ' ').trim())));
}

function categoriesCard(page: Page) {
  return page.locator('details', { has: page.locator('summary', { hasText: 'Categories' }) });
}

const spending = 'Spending map: category × month';
const income = 'Income map: category × month';

test('MCAT-01 the Categories card on Properties is closed by default; its head totals equal the table totals, expenses equal property costs plus capital outlays and income the rental income of the same months (BBB-163, BBB-164)', async ({ page }) => {
  await startWithAccount(page);
  await setPropertiesModule(page);
  const account = (await invoke<{ id: number; name: string }[]>(page, 'list_accounts', { month: monthKey(0) })).find((a) => a.name === 'PKO')!.id;
  const flat = await createProperty(page, 'Flat A', 'rental');
  const home = await createProperty(page, 'Home', 'own_use');
  const rent = await createCategory(page, 'income', 'Rent', null, 'general');
  const gas = await createCategory(page, 'expense', 'Gas', 'operating', 'property');
  const electricity = await createCategory(page, 'expense', 'Electricity', 'operating', 'property');
  const renovation = await createCategory(page, 'expense', 'Renovation', 'capital', 'property');
  const categories = await invoke<{ id: number; name: string; scope: string }[]>(page, 'list_categories');
  const food = categories.find((c) => c.scope === 'general' && c.name === 'Food')!.id;
  const salary = categories.find((c) => c.scope === 'general' && c.name === 'Salary')!.id;
  await record(page, 'income', account, day(-2, 10), 'Rent', [[200_000, rent, flat]]);
  await record(page, 'income', account, day(0, 10), 'Rent', [[150_050, rent, flat]]);
  await record(page, 'income', account, day(0, 2), 'Pay', [[500_000, salary, null]]);
  await record(page, 'expense', account, day(-1, 5), 'Bills', [[12_345, gas, flat], [3_000, food, null]]);
  await record(page, 'expense', account, day(-1, 6), 'Windows', [[100_000, renovation, flat]]);
  await record(page, 'expense', account, day(0, 5), 'Home power', [[5_055, electricity, home]]);
  await record(page, 'expense', account, day(-13, 5), 'Old gas', [[9_999, gas, flat]]);

  const window = Array.from({ length: 12 }, (_, i) => monthKey(i - 11));
  const expenses: number[] = [];
  const incomes: number[] = [];
  for (const month of window) {
    const period = await invoke<{ rows: { income: number; costs: number; capex: number }[] }>(page, 'property_month', { fromMonth: month, toMonth: month });
    expenses.push(period.rows.reduce((sum, row) => sum + row.costs + row.capex, 0));
    incomes.push(period.rows.reduce((sum, row) => sum + row.income, 0));
  }
  const at = (offset: number, value: number) => window.map((_, i) => (i === offset + 11 ? value : 0));
  expect(expenses).toEqual(window.map((_, i) => at(-1, 112_345)[i] + at(0, 5_055)[i]));
  expect(incomes).toEqual(window.map((_, i) => at(-2, 200_000)[i] + at(0, 150_050)[i]));
  const expenseTotal = expenses.reduce((sum, value) => sum + value, 0);
  const incomeTotal = incomes.reduce((sum, value) => sum + value, 0);
  const period = await invoke<{ totals: { rental_income: number; rental_costs: number; rental_capex: number; own_use_costs: number; own_use_capex: number } }>(page, 'property_month', { fromMonth: window[0], toMonth: window[11] });
  expect(period.totals.rental_costs + period.totals.rental_capex + period.totals.own_use_costs + period.totals.own_use_capex).toBe(expenseTotal);

  await openProperties(page);
  const card = categoriesCard(page);
  await expect(card).toHaveCount(1);
  await expect(card).not.toHaveAttribute('open', /.*/);
  await expect(card.getByRole('table', { name: spending, exact: true })).toBeHidden();
  const shortMonths = await page.evaluate((months) => months.map((month) => {
    const [year, mon] = month.split('-').map(Number);
    return new Intl.DateTimeFormat('en-GB', { month: 'short' }).format(new Date(year, mon - 1, 1)).replace('.', '');
  }), [window[0], window[11]]);
  const sameYear = window[0].slice(0, 4) === window[11].slice(0, 4);
  const periodText = `${shortMonths[0]}${sameYear ? '' : ` ${window[0].slice(0, 4)}`} – ${shortMonths[1]} ${window[11].slice(0, 4)}`;
  const head = card.locator('summary');
  await expect(head).toHaveText(new RegExp(`^\\s*Categories\\s*${periodText.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')} · expenses PLN\\s1,174 · income PLN\\s3,501\\s*$`));
  expect(shortPln(expenseTotal)).toBe('PLN 1,174');
  expect(shortPln(incomeTotal)).toBe('PLN 3,501');

  await head.click();
  await expect(card).toHaveAttribute('open', /.*/);
  expect(await tableRows(page, spending, 'tbody')).toEqual([
    heatLine('Renovation', at(-1, 100_000)),
    heatLine('Gas', at(-1, 12_345)),
    heatLine('Electricity', at(0, 5_055)),
  ]);
  expect(await tableRows(page, spending, 'tfoot')).toEqual([heatLine('Total', expenses)]);
  expect(await tableRows(page, income, 'tbody')).toEqual([heatLine('Rent', incomes)]);
  expect(await tableRows(page, income, 'tfoot')).toEqual([heatLine('Total', incomes)]);
  expect((await tableRows(page, spending, 'tfoot'))[0][13]).toBe('1,174');
  expect((await tableRows(page, income, 'tfoot'))[0][13]).toBe('3,501');

  await goTo(page, 'Summary');
  await openProperties(page);
  await expect(categoriesCard(page)).not.toHaveAttribute('open', /.*/);
});

function gridSigned(minor: number) {
  const whole = Math.round(minor / 100);
  if (whole === 0) return '–';
  return `${whole > 0 ? '+' : '−'}${Math.abs(whole).toLocaleString('en-GB')}`;
}

function gridLine(name: string, months: number[], signed: boolean, outlays: number | null = null) {
  const total = months.reduce((sum, value) => sum + value, 0);
  const show = signed ? gridSigned : heatNumber;
  return [name, ...months.map(show), show(total), show(Math.round(total / months.length)), outlays === null ? '' : heatNumber(outlays)];
}

function outlaysLine(months: number[]) {
  return ['Outlays', ...months.map(heatNumber), heatNumber(months.reduce((sum, value) => sum + value, 0)), '', ''];
}

async function gridRows(page: Page, group: string) {
  return page
    .locator('section.group', { has: page.getByRole('heading', { level: 2, name: group, exact: true }) })
    .locator('table.grid tbody tr, table.grid tfoot tr')
    .evaluateAll((rows) =>
      rows.map((tr) => {
        const head = tr.querySelector('th')!;
        const name = (head.querySelector('a.name') ?? head).textContent ?? '';
        return [name, ...[...tr.querySelectorAll('td.num')].map((cell) => cell.textContent ?? '')].map((text) => text.replace(/\s+/g, ' ').trim());
      }),
    );
}

test('PYEAR-01 with the year chosen, each rental row holds the monthly results that add up to Year to date and equal the single-month figures; Costs open into categories that add up to Costs; Average divides by the started months; capital outlays stay out; the edit icon opens the edit dialog (BBB-167)', async ({ page }) => {
  await startWithAccount(page);
  await setPropertiesModule(page);
  const account = (await invoke<{ id: number; name: string }[]>(page, 'list_accounts', { month: monthKey(0) })).find((a) => a.name === 'PKO')!.id;
  const flatA = await createProperty(page, 'Flat A', 'rental');
  const flatB = await createProperty(page, 'Flat B', 'rental');
  const home = await createProperty(page, 'Home', 'own_use');
  const rent = await createCategory(page, 'income', 'Rent', null, 'general');
  const gas = await createCategory(page, 'expense', 'Gas', 'operating', 'property');
  const electricity = await createCategory(page, 'expense', 'Electricity', 'operating', 'property');
  const renovation = await createCategory(page, 'expense', 'Renovation', 'capital', 'property');
  const year = now.getFullYear();
  const current = now.getMonth();
  const inMonth = (month: number, dayOfMonth: number) => isoDate(new Date(year, month, dayOfMonth));
  await record(page, 'income', account, inMonth(0, 10), 'Rent January', [[200_000, rent, flatA]]);
  await record(page, 'expense', account, inMonth(0, 12), 'Gas January', [[12_345, gas, flatA], [5_055, electricity, home]]);
  await record(page, 'expense', account, inMonth(0, 20), 'Windows', [[100_000, renovation, flatA]]);
  await record(page, 'income', account, inMonth(current, 2), 'Rent now', [[150_050, rent, flatA], [100_000, rent, flatB]]);
  await record(page, 'expense', account, inMonth(current, 3), 'Power now', [[8_000, electricity, flatA]]);

  const months = Array.from({ length: current + 1 }, (_, i) => `${year}-${String(i + 1).padStart(2, '0')}`);
  const at = (values: Record<number, number>) => months.map((_, i) => values[i] ?? 0);
  const plus = (a: number[], b: number[]) => a.map((value, i) => value + b[i]);
  const aIncome = at({ 0: 200_000 });
  aIncome[current] += 150_050;
  const aGas = at({ 0: 12_345 });
  const aElectricity = at({ [current]: 8_000 });
  const aCosts = plus(aGas, aElectricity);
  const aResult = aIncome.map((value, i) => value - aCosts[i]);
  const bResult = at({ [current]: 100_000 });
  const homeCosts = at({ 0: 5_055 });

  const grid = await invoke<{ months: string[]; rows: { asset_id: number; income: number[]; costs: number[]; result: number[]; categories: { name: string; values: number[] }[] }[] }>(page, 'property_months', { fromMonth: `${year}-01`, toMonth: `${year}-12` });
  const rowOf = (id: number) => grid.rows.find((row) => row.asset_id === id)!;
  const shown = (values: number[]) => grid.months.map((month, i) => [month, values[i]] as const).filter(([month]) => months.includes(month)).map(([, value]) => value);
  expect(shown(rowOf(flatA).result)).toEqual(aResult);
  expect(shown(rowOf(flatA).costs)).toEqual(aCosts);
  for (const [i, month] of months.entries()) {
    const single = await invoke<{ rows: { asset_id: number; income: number; costs: number; capex: number; result: number }[] }>(page, 'property_month', { fromMonth: month, toMonth: month });
    const a = single.rows.find((row) => row.asset_id === flatA)!;
    expect([a.income, a.costs, a.result]).toEqual([aIncome[i], aCosts[i], aResult[i]]);
  }
  const whole = await invoke<{ rows: { asset_id: number; result: number; costs: number }[] }>(page, 'property_month', { fromMonth: months[0], toMonth: months[months.length - 1] });
  expect(whole.rows.find((row) => row.asset_id === flatA)!.result).toBe(aResult.reduce((sum, value) => sum + value, 0));
  expect(whole.rows.find((row) => row.asset_id === flatA)!.result).toBe(350_050 - 20_345);
  const categorySum = rowOf(flatA).categories.reduce((sum, category) => plus(sum, shown(category.values)), at({}));
  expect(categorySum).toEqual(aCosts);

  await openProperties(page);
  await choosePeriod(page, String(year));
  const rental = page.locator('section.group', { has: page.getByRole('heading', { level: 2, name: 'Rental', exact: true }) });
  const shortMonths = await page.evaluate((keys) => keys.map((key) => {
    const [y, m] = key.split('-').map(Number);
    return new Intl.DateTimeFormat('en-GB', { month: 'short' }).format(new Date(y, m - 1, 1)).replace('.', '');
  }), months);
  await expect(rental.locator('table.grid thead th')).toHaveText(['Result', ...shortMonths, 'Year to date', 'Average', 'Outlays', 'Actions']);
  await expect(rental.locator('table.grid thead th[aria-current]')).toHaveCount(0);
  await expect(page.getByRole('columnheader', { name: 'Value', exact: true })).toHaveCount(0);
  for (const header of ['Year to date', 'Average', 'Outlays']) await expect(rental.locator('table.grid thead th').filter({ hasText: new RegExp(`^${header}$`) })).toHaveClass(/\bsummary-cell\b/);
  await expect.poll(() => gridRows(page, 'Rental')).toEqual([
    gridLine('Flat A', aResult, true, 100_000),
    gridLine('Flat B', bResult, true, 0),
    gridLine('Total', plus(aResult, bResult), true, 100_000),
  ]);
  expect(gridLine('Flat A', aResult, true)[months.length + 1]).toBe('+3,297');
  expect(await gridRows(page, 'Own use')).toEqual([gridLine('Home', homeCosts, false, 0)]);

  await page.getByRole('button', { name: 'Expand Flat A', exact: true }).click();
  await page.getByRole('button', { name: 'Expand costs: Flat A', exact: true }).click();
  const expanded = await gridRows(page, 'Rental');
  expect(expanded.slice(0, 3)).toEqual([gridLine('Flat A', aResult, true, 100_000), gridLine('Income', aIncome, false), gridLine('Costs', aCosts, false)]);
  expect(expanded.slice(3, 5).sort()).toEqual([gridLine('Electricity', aElectricity, false), gridLine('Gas', aGas, false)].sort());
  expect(expanded[5]).toEqual(outlaysLine(at({ 0: 100_000 })));
  expect(expanded.slice(6)).toEqual([gridLine('Flat B', bResult, true, 0), gridLine('Total', plus(aResult, bResult), true, 100_000)]);
  await expect(rental.getByText('Renovation')).toHaveCount(0);

  await page.getByRole('button', { name: 'Edit: Flat B', exact: true }).click();
  const dialog = page.getByRole('dialog', { name: 'Edit property', exact: true });
  await expect(dialog).toBeVisible();
  await expect(dialog.getByLabel('Name', { exact: true })).toHaveValue('Flat B');
});
