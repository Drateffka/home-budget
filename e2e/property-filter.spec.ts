import { test, expect } from './fixtures';
import type { Page } from '@playwright/test';
import { activeFilters, chooseFilterProperty, closeFilters, filterNote, filtersButton, goTo, isoDate, openFilters, periodSelect, startWithAccount, choosePeriod, enableBudget } from './helpers';

type Language = 'en' | 'pl';

type Invoke = { __TAURI_INTERNALS__: { invoke: (cmd: string, args: unknown) => Promise<unknown> } };

async function invoke<T>(page: Page, command: string, args: Record<string, unknown> = {}): Promise<T> {
  return page.evaluate(({ command, args }) => (window as unknown as Invoke).__TAURI_INTERNALS__.invoke(command, args), { command, args }) as Promise<T>;
}

const now = new Date();
const year = now.getFullYear();
const monthIndex = now.getMonth();
const thisMonth = isoDate(now).slice(0, 7);

function day(monthOffset: number, dayOfMonth: number) {
  return isoDate(new Date(year, monthIndex + monthOffset, dayOfMonth));
}

const polishMonths = ['Styczeń', 'Luty', 'Marzec', 'Kwiecień', 'Maj', 'Czerwiec', 'Lipiec', 'Sierpień', 'Wrzesień', 'Październik', 'Listopad', 'Grudzień'];

function monthName(offset: number, language: Language = 'en') {
  const date = new Date(year, monthIndex + offset, 1);
  if (language === 'pl') return `${polishMonths[date.getMonth()]} ${date.getFullYear()}`;
  return new Intl.DateTimeFormat('en-GB', { month: 'long', year: 'numeric' }).format(date);
}

function normalise(text: string | null | undefined) {
  return (text ?? '').replace(/\s+/g, ' ').trim();
}

function pln(minorUnits: number) {
  return `PLN ${Math.round(minorUnits / 100).toLocaleString('en-GB')}`;
}

async function accountId(page: Page, name: string) {
  const accounts = await invoke<{ id: number; name: string }[]>(page, 'list_accounts', { month: thisMonth });
  const found = accounts.find((a) => a.name === name);
  if (!found) throw new Error(`No account ${name}`);
  return found.id;
}

async function categoryId(page: Page, name: string, kind: 'expense' | 'income' = 'expense') {
  const categories = await invoke<{ id: number; name: string; kind: string }[]>(page, 'list_categories');
  const found = categories.find((c) => c.name === name && c.kind === kind);
  if (!found) throw new Error(`No ${kind} category ${name}`);
  return found.id;
}

async function createCategory(page: Page, kind: 'income' | 'expense', name: string, expenseClass: 'operating' | 'capital' | null = null) {
  return invoke<number>(page, 'create_category', { kind, name, expenseClass, scope: kind === 'expense' ? 'property' : 'general' });
}

async function createAccount(page: Page, name: string, currency = 'PLN') {
  return invoke<number>(page, 'create_account', {
    input: { name, type: 'current', loan_direction: null, counterparty: null, due_date: null, currency, opening_balance: 0, opening_date: `${year - 1}-01-01`, notes: '' },
  });
}

async function createProperty(page: Page, name: string, kind: 'real_estate' | 'other' | 'vehicle' = 'real_estate') {
  return invoke<number>(page, 'create_asset', {
    input: { kind, role: kind === 'vehicle' ? 'vehicle' : 'rental', name, purchase_date: null, purchase_price: null, currency: 'PLN', notes: '' },
  });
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

async function transfer(page: Page, from: number, to: number, date: string, amount: number, description: string) {
  return invoke<number>(page, 'create_transaction', {
    input: { kind: 'transfer', date, description, account_id: from, to_account_id: to, amount, amount_to: null, lines: [] },
  });
}

async function setModule(page: Page, on: boolean, language: Language = 'en') {
  await goTo(page, language === 'en' ? 'Settings' : 'Ustawienia');
  const toggle = page.getByRole('checkbox', { name: language === 'en' ? /^Properties/ : /^Nieruchomości/ });
  if (on) await toggle.check();
  else await toggle.uncheck();
  await expect(toggle).toBeChecked({ checked: on });
}

async function startEnglish(page: Page) {
  await startWithAccount(page);
  await setModule(page, true);
  return accountId(page, 'PKO');
}

function chip(page: Page, name: string) {
  return activeFilters(page).getByRole('button', { name: `Remove filter: ${name}`, exact: true });
}

async function openMonth(page: Page, language: Language = 'en', offset = 0) {
  await goTo(page, language === 'en' ? 'Transactions' : 'Transakcje');
  await expect(page.getByRole('heading', { level: 1, name: monthName(offset, language), exact: true })).toBeVisible();
}

async function openDashboard(page: Page, language: Language = 'en') {
  await goTo(page, language === 'en' ? 'Summary' : 'Podsumowanie');
  await expect(page.getByRole('heading', { level: 1, name: language === 'en' ? 'Summary' : 'Podsumowanie', exact: true })).toBeVisible();
}

async function refreshKpi(page: Page) {
  await page.getByRole('button', { name: 'Previous month', exact: true }).click();
  await page.getByRole('button', { name: 'Next month', exact: true }).click();
  await expect(periodSelect(page).locator('option:checked')).toHaveText(monthName(0));
}

interface Row {
  title: string;
  line: string;
  amount: string;
  notes: string[];
}

async function monthRows(page: Page): Promise<Row[]> {
  const rows = await page.locator('section.list .row').evaluateAll((elements) =>
    elements.map((row) => {
      const text = (element: Element | null) => (element?.textContent ?? '').replace(/\s+/g, ' ').trim();
      return {
        title: text(row.querySelector('.what strong')),
        line: text(row.querySelector('.what small')),
        amount: text(row.querySelector('.amt strong')),
        notes: [...row.querySelectorAll('.amt small')].map(text),
      };
    }),
  );
  return rows.sort((a, b) => a.title.localeCompare(b.title));
}

async function rowTitles(page: Page) {
  return (await monthRows(page)).map((row) => row.title);
}

function sorted(rows: Row[]) {
  return [...rows].sort((a, b) => a.title.localeCompare(b.title));
}

async function dayTotals(page: Page) {
  return page.locator('section.list .day').evaluateAll((days) => days.map((d) => (d.children[1]?.textContent ?? '').replace(/\s+/g, ' ').trim()));
}

async function chips(page: Page) {
  return (await page.getByRole('group', { name: 'Kind filter' }).getByRole('button').allTextContents()).map(normalise);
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

async function barTitles(page: Page) {
  return page.locator('.bars .bar-group').evaluateAll((groups) => groups.map((group) => (group.getAttribute('title') ?? '').replace(/\s+/g, ' ').trim()));
}

async function categoryList(page: Page) {
  return page.locator('.cats .cat').evaluateAll((rows) =>
    rows.map((row) => [...row.children].map((child) => (child.textContent ?? '').replace(/\s+/g, ' ').trim()).filter((text) => text !== '')),
  );
}

function heatTotals(values: number[]) {
  const total = values.reduce((sum, value) => sum + value, 0);
  const average = Math.round(Math.round((total * 100) / values.length) / 100);
  return [total, average].map((value) => (value ? value.toLocaleString('en-GB') : '–'));
}

async function heatRows(page: Page, part: 'tbody' | 'tfoot' = 'tbody') {
  return page.getByRole('table', { name: 'Spending map: category × month', exact: true }).locator(`${part} tr`).evaluateAll((rows) => rows.map((row) => [...row.children].map((cell) => (cell.textContent ?? '').replace(/\s+/g, ' ').trim())));
}

async function seedMonth(page: Page, account: number) {
  const flatA = await createProperty(page, 'Flat A');
  const flatB = await createProperty(page, 'Flat B');
  const rent = await createCategory(page, 'income', 'Rent');
  const bills = await categoryId(page, 'Water');
  const housing = await categoryId(page, 'Heating');
  const food = await categoryId(page, 'Food');
  const savings = await createAccount(page, 'Savings');
  await record(page, 'income', account, day(0, 1), 'Tenant rent', [[200_000, rent, flatA]]);
  await record(page, 'expense', account, day(0, 1), 'Water bill', [[30_000, bills, flatB]]);
  await record(page, 'expense', account, day(0, 2), 'Groceries', [[5_000, food, null]]);
  await record(page, 'expense', account, day(0, 2), 'Utilities', [[12_000, bills, flatA], [8_000, bills, flatB], [3_000, food, null]]);
  await record(page, 'expense', account, day(0, 2), 'Repairs', [[10_000, bills, flatA], [5_000, housing, flatA]]);
  await transfer(page, account, savings, day(0, 3), 10_000, 'To savings');
  await invoke(page, 'set_budget', { month: thisMonth, categoryId: food, planned: 10_000 });
  return { flatA, flatB };
}

test('PFLT-02 the month view shows only the property lines: split parts, day totals, chips and kind filters; KPI bar and side panel stay whole (BBB-038)', async ({ page }) => {
  const account = await startEnglish(page);
  await enableBudget(page);
  await seedMonth(page, account);
  await openMonth(page);
  await refreshKpi(page);
  await expect.poll(() => rowTitles(page)).toEqual(['Groceries', 'Repairs', 'Tenant rent', 'To savings', 'Utilities', 'Water bill']);
  expect(await chips(page)).toEqual(['All · 6', 'Expenses · 4', 'Income · 1', 'Transfers · 1']);
  const kpiBefore = normalise(await page.locator('header').innerText());
  const sideBefore = normalise(await page.locator('aside').innerText());
  await expect(page.locator('aside .budget-row')).toHaveText([/^Food\s*PLN\s80\s*\/\sPLN\s100\s*$/]);
  await expect(filterNote(page)).toHaveText('');

  await chooseFilterProperty(page, 'Transaction filters', 'Flat A');
  await expect.poll(() => monthRows(page)).toEqual(
    sorted([
      { title: 'Tenant rent', line: 'Rent · Flat A', amount: '+PLN 2,000.00', notes: [] },
      { title: 'Utilities', line: '3 lines · Flat A, Flat B', amount: '−PLN 120.00', notes: ['part of PLN 230.00'] },
      { title: 'Repairs', line: '2 lines · Flat A', amount: '−PLN 150.00', notes: [] },
    ]),
  );
  expect(await dayTotals(page)).toEqual(['−PLN 270.00', '+PLN 2,000.00']);
  expect(await chips(page)).toEqual(['All · 3', 'Expenses · 2', 'Income · 1', 'Transfers · 0']);
  await expect(filterNote(page)).toHaveText('');
  await expect(filtersButton(page)).toHaveText(/Filters · 1/);
  await expect(chip(page, 'Flat A')).toBeVisible();
  expect(normalise(await page.locator('header').innerText())).toBe(kpiBefore);
  expect(normalise(await page.locator('aside').innerText())).toBe(sideBefore);

  await page.getByRole('group', { name: 'Kind filter' }).getByRole('button', { name: 'Expenses · 2' }).click();
  await expect.poll(() => rowTitles(page)).toEqual(['Repairs', 'Utilities']);

  await chooseFilterProperty(page, 'Transaction filters', 'Flat B');
  await expect.poll(() => monthRows(page)).toEqual(
    sorted([
      { title: 'Water bill', line: 'Water · Flat B', amount: '−PLN 300.00', notes: [] },
      { title: 'Utilities', line: '3 lines · Flat A, Flat B', amount: '−PLN 80.00', notes: ['part of PLN 230.00'] },
    ]),
  );
  expect(await dayTotals(page)).toEqual(['−PLN 80.00', '−PLN 300.00']);
  expect(await chips(page)).toEqual(['All · 2', 'Expenses · 2', 'Income · 0', 'Transfers · 0']);
  await expect(filterNote(page)).toHaveText('');
  await expect(chip(page, 'Flat B')).toBeVisible();
  await expect(chip(page, 'Flat A')).toHaveCount(0);
  expect(normalise(await page.locator('header').innerText())).toBe(kpiBefore);
  expect(normalise(await page.locator('aside').innerText())).toBe(sideBefore);
});

test('PFLT-07 dashboard figures follow the filter, net worth is hidden and the balance shows the margin (BBB-038)', async ({ page }) => {
  const account = await startEnglish(page);
  const flatA = await createProperty(page, 'Flat A');
  const flatB = await createProperty(page, 'Flat B');
  const rent = await createCategory(page, 'income', 'Rent');
  const renovation = await createCategory(page, 'expense', 'Renovation', 'capital');
  const bills = await categoryId(page, 'Water');
  const food = await categoryId(page, 'Food');
  const salary = await categoryId(page, 'Salary', 'income');
  const savings = await createAccount(page, 'Savings');
  const january = `${year}-01-10`;
  const firstOfMonth = day(0, 1);
  await record(page, 'income', account, january, 'Rent January', [[200_000, rent, flatA]]);
  await record(page, 'expense', account, january, 'Bills January', [[30_000, bills, flatA]]);
  await record(page, 'income', account, january, 'Pay', [[500_000, salary, null]]);
  await record(page, 'expense', account, january, 'Shopping', [[20_000, food, null]]);
  await record(page, 'expense', account, firstOfMonth, 'Utilities', [[12_000, bills, flatA], [8_000, food, null]]);
  await record(page, 'expense', account, firstOfMonth, 'Flat B bills', [[50_000, bills, flatB]]);
  await record(page, 'expense', account, firstOfMonth, 'Windows', [[100_000, renovation, flatA]]);
  await transfer(page, account, savings, firstOfMonth, 10_000, 'To savings');

  await openDashboard(page);
  await refreshKpi(page);
  await choosePeriod(page, String(year));
  await expect.poll(() => dashboardCards(page).then((cards) => cards.slice(0, 3))).toEqual([
    ['Income', 'PLN 7,000'],
    ['Expenses', 'PLN 2,200', 'Including capital outlays: PLN 1,000'],
    ['Balance', '+PLN 4,800', 'savings rate 69%'],
  ]);
  await expect(flowsPeriod(page)).toHaveText(String(year));
  expect((await dashboardCards(page))[3]?.[0]).toBe('Net worth');
  await expect(page.getByRole('heading', { name: 'Net worth', exact: true })).toBeVisible();
  await expect(page.getByRole('heading', { name: 'Net worth history', exact: true })).toBeVisible();
  const kpiBefore = normalise(await page.locator('header').innerText());
  expect(await categoryList(page)).toEqual([
    ['Properties', 'PLN 1,920', '87%'],
    ['Food', 'PLN 280', '13%'],
  ]);
  const propertiesMonths = Array<number>(monthIndex + 1).fill(0);
  const foodMonths = Array<number>(monthIndex + 1).fill(0);
  propertiesMonths[0] += 300;
  propertiesMonths[monthIndex] += 1_620;
  foodMonths[0] += 200;
  foodMonths[monthIndex] += 80;
  const wholeHeat = (values: number[]) => values.map((value) => (value ? value.toLocaleString('en-GB') : '–'));
  expect(await heatRows(page)).toEqual([
    ['Properties', ...wholeHeat(propertiesMonths), ...heatTotals(propertiesMonths)],
    ['Food', ...wholeHeat(foodMonths), ...heatTotals(foodMonths)],
  ]);
  const allMonths = propertiesMonths.map((value, i) => value + foodMonths[i]);
  expect(await heatRows(page, 'tfoot')).toEqual([['Total', ...wholeHeat(allMonths), ...heatTotals(allMonths)]]);
  expect(heatTotals(allMonths)[0]).toBe('2,200');

  await chooseFilterProperty(page, 'Summary filters', 'Flat A');
  await expect.poll(() => dashboardCards(page)).toEqual([
    ['Income', 'PLN 2,000'],
    ['Expenses', 'PLN 1,420', 'Including capital outlays: PLN 1,000'],
    ['Balance', '+PLN 580', 'margin 29%'],
  ]);
  await expect(flowsPeriod(page)).toHaveText(String(year));
  await expect(page.getByRole('heading', { name: 'Net worth', exact: true })).toHaveCount(0);
  await expect(page.getByRole('heading', { name: 'Net worth history', exact: true })).toHaveCount(0);
  await expect(page.locator('.kpis').getByText('Net worth')).toHaveCount(0);
  await expect(filterNote(page)).toHaveText('The top bar shows the whole budget; net worth is hidden because the filters cannot split it.');
  expect(normalise(await page.locator('header').innerText())).toBe(kpiBefore);

  const income = Array<number>(12).fill(0);
  const expenses = Array<number>(12).fill(0);
  income[0] += 200_000;
  expenses[0] += 30_000;
  expenses[monthIndex] += 112_000;
  expect(await barTitles(page)).toEqual(income.map((value, i) => `${pln(value)} / ${pln(expenses[i])}`));

  expect(await categoryList(page)).toEqual([
    ['Renovation', 'PLN 1,000', '70%'],
    ['Water', 'PLN 420', '30%'],
  ]);
  const renovationMonths = Array<number>(monthIndex + 1).fill(0);
  const billsMonths = Array<number>(monthIndex + 1).fill(0);
  renovationMonths[monthIndex] += 1_000;
  billsMonths[0] += 300;
  billsMonths[monthIndex] += 120;
  const heat = (values: number[]) => values.map((value) => (value ? value.toLocaleString('en-GB') : '–'));
  expect(await heatRows(page)).toEqual([
    ['Renovation', ...heat(renovationMonths), ...heatTotals(renovationMonths)],
    ['Water', ...heat(billsMonths), ...heatTotals(billsMonths)],
  ]);
  const flatMonths = renovationMonths.map((value, i) => value + billsMonths[i]);
  expect(await heatRows(page, 'tfoot')).toEqual([['Total', ...heat(flatMonths), ...heatTotals(flatMonths)]]);
  expect(heatTotals(flatMonths)[0]).toBe('1,420');

  const monthly = page.locator('section', { has: page.getByRole('heading', { name: 'Income and expenses by month', exact: true }) });
  const monthlyBox = (await monthly.boundingBox())!;
  const rowBox = (await page.locator('.kpis').boundingBox())!;
  expect(monthlyBox.width).toBeGreaterThan(rowBox.width - 4);

  await chooseFilterProperty(page, 'Summary filters', 'Flat B');
  await expect.poll(() => dashboardCards(page)).toEqual([
    ['Income', 'PLN 0'],
    ['Expenses', 'PLN 500'],
    ['Balance', '−PLN 500', 'margin –'],
  ]);
  expect(await categoryList(page)).toEqual([['Water', 'PLN 500', '100%']]);

  await chip(page, 'Flat B').click();
  await expect.poll(() => dashboardCards(page).then((cards) => cards.length)).toBe(4);
  await expect.poll(() => dashboardCards(page).then((cards) => cards[2])).toEqual(['Balance', '+PLN 4,800', 'savings rate 69%']);
  await expect(page.getByRole('heading', { name: 'Net worth', exact: true })).toBeVisible();
  await expect(page.getByRole('heading', { name: 'Net worth history', exact: true })).toBeVisible();
});

test('PFLT-13 "Property: Any" shows everything, "Properties only" only the property lines of every property; the dashboard shows their margin (BBB-094)', async ({ page }) => {
  const account = await startEnglish(page);
  const flatA = await createProperty(page, 'Flat A');
  const flatB = await createProperty(page, 'Flat B');
  const rent = await createCategory(page, 'income', 'Rent');
  const water = await categoryId(page, 'Water');
  const food = await categoryId(page, 'Food');
  await record(page, 'income', account, day(0, 1), 'Tenant rent', [[200_000, rent, flatA]]);
  await record(page, 'expense', account, day(0, 1), 'Groceries', [[5_000, food, null]]);
  await record(page, 'expense', account, day(0, 2), 'Water bill', [[50_000, water, flatB]]);
  await record(page, 'expense', account, day(0, 2), 'Utilities', [[30_000, water, flatA], [10_000, food, null]]);

  await openMonth(page);
  await expect.poll(() => rowTitles(page)).toEqual(['Groceries', 'Tenant rent', 'Utilities', 'Water bill']);
  await expect(filterNote(page)).toHaveText('');
  await expect(activeFilters(page)).toHaveCount(0);
  const panel = await openFilters(page, 'Transaction filters');
  await expect(panel.getByRole('radio', { name: 'Any', exact: true })).toBeChecked();
  await closeFilters(page);

  await chooseFilterProperty(page, 'Transaction filters', 'Properties only');
  await expect.poll(() => monthRows(page)).toEqual(
    sorted([
      { title: 'Tenant rent', line: 'Rent · Flat A', amount: '+PLN 2,000.00', notes: [] },
      { title: 'Water bill', line: 'Water · Flat B', amount: '−PLN 500.00', notes: [] },
      { title: 'Utilities', line: '2 lines · Flat A', amount: '−PLN 300.00', notes: ['part of PLN 400.00'] },
    ]),
  );
  expect(await dayTotals(page)).toEqual(['−PLN 800.00', '+PLN 2,000.00']);
  expect(await chips(page)).toEqual(['All · 3', 'Expenses · 2', 'Income · 1', 'Transfers · 0']);
  await expect(filterNote(page)).toHaveText('');
  await expect(chip(page, 'Properties only')).toBeVisible();

  await openDashboard(page);
  await expect(chip(page, 'Properties only')).toBeVisible();
  await expect.poll(() => dashboardCards(page)).toEqual([
    ['Income', 'PLN 2,000'],
    ['Expenses', 'PLN 800'],
    ['Balance', '+PLN 1,200', 'margin 60%'],
  ]);
  await expect(flowsPeriod(page)).toHaveText(monthName(0));
  await expect(page.getByRole('heading', { name: 'Net worth', exact: true })).toHaveCount(0);
  await expect(page.getByRole('heading', { name: 'Net worth history', exact: true })).toHaveCount(0);
  expect(await categoryList(page)).toEqual([['Water', 'PLN 800', '100%']]);
  await expect(filterNote(page)).toHaveText('The top bar shows the whole budget; net worth is hidden because the filters cannot split it.');

  await chooseFilterProperty(page, 'Summary filters', 'Any');
  await expect.poll(() => dashboardCards(page).then((cards) => cards.slice(0, 3))).toEqual([
    ['Income', 'PLN 2,000'],
    ['Expenses', 'PLN 950'],
    ['Balance', '+PLN 1,050', 'savings rate 53%'],
  ]);
  expect((await dashboardCards(page))[3]?.[0]).toBe('Net worth');
  await expect(filterNote(page)).toHaveText('');
});
