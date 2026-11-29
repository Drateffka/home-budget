import { test, expect, type App } from './fixtures';
import type { Locator, Page } from '@playwright/test';
import { goTo, isoDate, openProfile, openProfileAfterRestart, startApp, startWithAccount } from './helpers';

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
  return invoke<number>(page, 'create_category', { kind, name, expenseClass });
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

async function archive(page: Page, id: number) {
  const date = isoDate(new Date());
  await invoke(page, 'dispose_property', { id, input: { disposal: 'handed_over', date, price: null, account_id: null, note: '' }, today: date });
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

function propertySelect(page: Page, language: Language = 'en') {
  return page.getByRole('combobox', { name: language === 'en' ? 'Property' : 'Nieruchomość', exact: true });
}

function clearButton(page: Page, language: Language = 'en') {
  return page.getByRole('button', { name: language === 'en' ? 'Clear property filter' : 'Wyczyść filtr nieruchomości', exact: true });
}

function filterNote(page: Page) {
  return page.locator('.property-filter .note');
}

async function optionTexts(select: Locator) {
  return (await select.locator('option').allTextContents()).map(normalise);
}

async function chosen(select: Locator) {
  return select.evaluate((element) => ((element as HTMLSelectElement).selectedOptions[0]?.textContent ?? '').trim());
}

async function choose(page: Page, label: string, language: Language = 'en') {
  await propertySelect(page, language).selectOption({ label });
  await expect.poll(() => chosen(propertySelect(page, language))).toBe(label);
}

async function openMonth(page: Page, language: Language = 'en', offset = 0) {
  await goTo(page, language === 'en' ? 'Month' : 'Miesiąc');
  await expect(page.getByRole('heading', { level: 1, name: monthName(offset, language), exact: true })).toBeVisible();
}

async function openDashboard(page: Page, language: Language = 'en') {
  await goTo(page, language === 'en' ? 'Dashboard' : 'Panel');
  await expect(page.getByRole('heading', { level: 1, name: language === 'en' ? 'Dashboard' : 'Panel', exact: true })).toBeVisible();
}

async function expectNoSelect(page: Page, language: Language = 'en') {
  await page.waitForTimeout(400);
  await expect(propertySelect(page, language)).toHaveCount(0);
}

async function refreshKpi(page: Page) {
  await page.getByRole('button', { name: 'Previous month', exact: true }).click();
  await page.getByRole('button', { name: 'Next month', exact: true }).click();
  await expect(page.locator('header .month .label')).toHaveText(monthName(0));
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

function searchField(page: Page) {
  return page.getByRole('searchbox', { name: 'Search: description, category, amount…' });
}

function scope(page: Page, name: 'This month' | 'All months') {
  return page.getByRole('group', { name: 'Search scope' }).getByRole('button', { name, exact: true });
}

async function dashboardCards(page: Page) {
  return page.locator('.kpis .kpi').evaluateAll((cards) => cards.map((card) => [...card.children].map((child) => (child as HTMLElement).innerText.replace(/\s+/g, ' ').trim())));
}

async function barTitles(page: Page) {
  return page.locator('.bars .bar-group').evaluateAll((groups) => groups.map((group) => (group.getAttribute('title') ?? '').replace(/\s+/g, ' ').trim()));
}

async function categoryList(page: Page) {
  return page.locator('.cats .cat').evaluateAll((rows) =>
    rows.map((row) => [...row.children].map((child) => (child.textContent ?? '').replace(/\s+/g, ' ').trim()).filter((text) => text !== '')),
  );
}

async function heatRows(page: Page) {
  return page.locator('table.heat tbody tr').evaluateAll((rows) => rows.map((row) => [...row.children].map((cell) => (cell.textContent ?? '').replace(/\s+/g, ' ').trim())));
}

async function seedMonth(page: Page, account: number) {
  const flatA = await createProperty(page, 'Flat A');
  const flatB = await createProperty(page, 'Flat B');
  const rent = await createCategory(page, 'income', 'Rent');
  const bills = await categoryId(page, 'Bills');
  const housing = await categoryId(page, 'Housing');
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

test('PFLT-01 the property select shows only with the module on and a property, sold and handed-over ones last (BBB-038, BBB-074)', async ({ page }) => {
  await startWithAccount(page);
  await openMonth(page);
  await expectNoSelect(page);
  await openDashboard(page);
  await expectNoSelect(page);

  await setModule(page, true);
  await openMonth(page);
  await expectNoSelect(page);
  await openDashboard(page);
  await expectNoSelect(page);

  await createProperty(page, 'Car', 'vehicle');
  await openMonth(page);
  await expectNoSelect(page);

  const old = await createProperty(page, 'Old flat');
  await archive(page, old);
  await openDashboard(page);
  await openMonth(page);
  await expect(propertySelect(page)).toBeVisible();
  expect(await optionTexts(propertySelect(page))).toEqual(['All properties', 'Old flat (handed over)']);
  expect(await chosen(propertySelect(page))).toBe('All properties');
  await expect(page.getByRole('group', { name: 'Kind filter' }).getByRole('combobox')).toHaveCount(0);
  await expect(clearButton(page)).toHaveCount(0);

  await createProperty(page, 'Zebra house', 'other');
  await createProperty(page, 'Barn');
  await openDashboard(page);
  await expect(propertySelect(page)).toBeVisible();
  expect(await optionTexts(propertySelect(page))).toEqual(['All properties', 'Barn', 'Zebra house', 'Old flat (handed over)']);
  expect(await chosen(propertySelect(page))).toBe('All properties');
  await openMonth(page);
  expect(await optionTexts(propertySelect(page))).toEqual(['All properties', 'Barn', 'Zebra house', 'Old flat (handed over)']);

  await setModule(page, false);
  await openMonth(page);
  await expectNoSelect(page);
  await openDashboard(page);
  await expectNoSelect(page);
});

test('PFLT-02 the month view shows only the property lines: split parts, day totals, chips and kind filters; KPI bar and side panel stay whole (BBB-038)', async ({ page }) => {
  const account = await startEnglish(page);
  await seedMonth(page, account);
  await openMonth(page);
  await refreshKpi(page);
  await expect.poll(() => rowTitles(page)).toEqual(['Groceries', 'Repairs', 'Tenant rent', 'To savings', 'Utilities', 'Water bill']);
  expect(await chips(page)).toEqual(['All · 6', 'Expenses · 4', 'Income · 1', 'Transfers · 1']);
  const kpiBefore = normalise(await page.locator('header').innerText());
  const sideBefore = normalise(await page.locator('aside').innerText());
  await expect(page.locator('aside .budget-row')).toHaveText([/^Food\s*PLN\s80\s*\/\sPLN\s100\s*$/]);
  await expect(filterNote(page)).toHaveText('');

  await choose(page, 'Flat A');
  await expect.poll(() => monthRows(page)).toEqual(
    sorted([
      { title: 'Tenant rent', line: 'Rent · Flat A', amount: '+PLN 2,000.00', notes: [] },
      { title: 'Utilities', line: '3 lines · Flat A, Flat B', amount: '−PLN 120.00', notes: ['part of PLN 230.00'] },
      { title: 'Repairs', line: '2 lines · Flat A', amount: '−PLN 150.00', notes: [] },
    ]),
  );
  expect(await dayTotals(page)).toEqual(['−PLN 270.00', '+PLN 2,000.00']);
  expect(await chips(page)).toEqual(['All · 3', 'Expenses · 2', 'Income · 1', 'Transfers · 0']);
  await expect(filterNote(page)).toHaveText('Only Flat A. The top bar and the side panel show the whole budget.');
  await expect(clearButton(page)).toBeVisible();
  expect(normalise(await page.locator('header').innerText())).toBe(kpiBefore);
  expect(normalise(await page.locator('aside').innerText())).toBe(sideBefore);

  await page.getByRole('group', { name: 'Kind filter' }).getByRole('button', { name: 'Expenses · 2' }).click();
  await expect.poll(() => rowTitles(page)).toEqual(['Repairs', 'Utilities']);

  await choose(page, 'Flat B');
  await expect.poll(() => monthRows(page)).toEqual(
    sorted([
      { title: 'Water bill', line: 'Bills · Flat B', amount: '−PLN 300.00', notes: [] },
      { title: 'Utilities', line: '3 lines · Flat A, Flat B', amount: '−PLN 80.00', notes: ['part of PLN 230.00'] },
    ]),
  );
  expect(await dayTotals(page)).toEqual(['−PLN 80.00', '−PLN 300.00']);
  expect(await chips(page)).toEqual(['All · 2', 'Expenses · 2', 'Income · 0', 'Transfers · 0']);
  await expect(filterNote(page)).toHaveText('Only Flat B. The top bar and the side panel show the whole budget.');
  expect(normalise(await page.locator('header').innerText())).toBe(kpiBefore);
  expect(normalise(await page.locator('aside').innerText())).toBe(sideBefore);
});

test('PFLT-03 a foreign-currency split shows the property part in its currency and in base at the stored rate (BBB-038)', async ({ page }) => {
  await startEnglish(page);
  const flatA = await createProperty(page, 'Flat A');
  await invoke(page, 'set_rate', { currency: 'EUR', date: day(-1, 1), rate: 4 });
  const revolut = await createAccount(page, 'Revolut', 'EUR');
  await record(page, 'expense', revolut, day(0, 1), 'Euro split', [[10_000, await categoryId(page, 'Bills'), flatA], [5_000, await categoryId(page, 'Food'), null]]);
  await openMonth(page);
  await expect.poll(() => rowTitles(page)).toEqual(['Euro split']);

  await choose(page, 'Flat A');
  await expect.poll(() => monthRows(page)).toEqual([{ title: 'Euro split', line: '2 lines · Flat A', amount: '−€100.00', notes: ['≈ PLN 400.00', 'part of €150.00'] }]);
  expect(await dayTotals(page)).toEqual(['−PLN 400.00']);
});

test('PFLT-04 both search scopes combine with the filter and match property names only with the module on (BBB-038)', async ({ page }) => {
  const account = await startEnglish(page);
  const flatA = await createProperty(page, 'Flat A');
  const flatB = await createProperty(page, 'Flat B');
  const rent = await createCategory(page, 'income', 'Rent');
  const bills = await categoryId(page, 'Bills');
  const food = await categoryId(page, 'Food');
  await record(page, 'income', account, day(0, 1), 'Tenant rent', [[200_000, rent, flatA]]);
  await record(page, 'expense', account, day(0, 1), 'Water bill', [[30_000, bills, flatB]]);
  await record(page, 'expense', account, day(0, 2), 'Utilities', [[12_000, bills, flatA], [8_000, bills, flatB]]);
  await record(page, 'expense', account, day(0, 2), 'Groceries', [[5_000, food, null]]);
  await record(page, 'income', account, day(-2, 5), 'Old rent', [[180_000, rent, flatA]]);
  await record(page, 'expense', account, day(-2, 6), 'Garage fee', [[6_000, bills, flatB]]);
  await openMonth(page);
  await expect.poll(() => rowTitles(page)).toEqual(['Groceries', 'Tenant rent', 'Utilities', 'Water bill']);

  await searchField(page).fill('flat b');
  await expect.poll(() => rowTitles(page)).toEqual(['Utilities', 'Water bill']);

  await searchField(page).fill('');
  await scope(page, 'All months').click();
  await expect(page.getByText('Type a description, category, account, property or amount to search all months.', { exact: true })).toBeVisible();
  await searchField(page).fill('flat a');
  await expect.poll(() => rowTitles(page)).toEqual(['Old rent', 'Tenant rent', 'Utilities']);
  await expect(page.locator('.month-head')).toHaveText([monthName(0), monthName(-2)]);

  await choose(page, 'Flat B');
  await expect.poll(() => monthRows(page)).toEqual([{ title: 'Utilities', line: '2 lines · Flat A, Flat B', amount: '−PLN 80.00', notes: ['part of PLN 200.00'] }]);
  await searchField(page).fill('rent');
  await expect(page.getByText('Nothing matches the search.', { exact: true })).toBeVisible();
  await expect(page.locator('section.list .row')).toHaveCount(0);
  await searchField(page).fill('fee');
  await expect.poll(() => rowTitles(page)).toEqual(['Garage fee']);
  await expect(page.locator('.month-head')).toHaveText([monthName(-2)]);

  await scope(page, 'This month').click();
  await searchField(page).fill('bills');
  await expect.poll(() => rowTitles(page)).toEqual(['Water bill']);

  await choose(page, 'Flat A');
  await scope(page, 'All months').click();
  await searchField(page).fill('rent');
  await expect.poll(() => rowTitles(page)).toEqual(['Old rent', 'Tenant rent']);
  expect(await chips(page)).toEqual(['All · 2', 'Expenses · 0', 'Income · 2', 'Transfers · 0']);

  await setModule(page, false);
  await openMonth(page);
  await expectNoSelect(page);
  await scope(page, 'This month').click();
  await searchField(page).fill('');
  await expect.poll(() => rowTitles(page)).toEqual(['Groceries', 'Tenant rent', 'Utilities', 'Water bill']);
  await searchField(page).fill('flat a');
  await expect(page.getByText('Nothing matches the search.', { exact: true })).toBeVisible();
  await searchField(page).fill('');
  await scope(page, 'All months').click();
  await expect(page.getByText('Type a description, category, account or amount to search all months.', { exact: true })).toBeVisible();
  await searchField(page).fill('flat a');
  await expect(page.getByText('Nothing matches the search.', { exact: true })).toBeVisible();
  await searchField(page).fill('rent');
  await expect.poll(() => rowTitles(page)).toEqual(['Old rent', 'Tenant rent']);
});

test('PFLT-05 one filter shared by the month view and the dashboard, kept across screens and months; clear returns focus to the select (BBB-038)', async ({ page }) => {
  const account = await startEnglish(page);
  const flatA = await createProperty(page, 'Flat A');
  const flatB = await createProperty(page, 'Flat B');
  const bills = await categoryId(page, 'Bills');
  await record(page, 'expense', account, day(0, 1), 'A this month', [[10_000, bills, flatA]]);
  await record(page, 'expense', account, day(0, 1), 'B this month', [[20_000, bills, flatB]]);
  await record(page, 'expense', account, day(-1, 1), 'A last month', [[30_000, bills, flatA]]);
  await record(page, 'expense', account, day(-1, 1), 'B last month', [[40_000, bills, flatB]]);
  await openMonth(page);
  await expect.poll(() => rowTitles(page)).toEqual(['A this month', 'B this month']);
  await expect(clearButton(page)).toHaveCount(0);
  await expect(filterNote(page)).toHaveAttribute('aria-live', 'polite');

  await choose(page, 'Flat A');
  await expect.poll(() => rowTitles(page)).toEqual(['A this month']);
  await expect(clearButton(page)).toBeVisible();

  await openDashboard(page);
  await expect.poll(() => chosen(propertySelect(page))).toBe('Flat A');
  await expect(filterNote(page)).toHaveText('Only Flat A. The top bar shows the whole budget; net worth is hidden because it cannot be split by property.');
  await expect(clearButton(page)).toBeVisible();

  await goTo(page, 'Budget');
  await openMonth(page);
  await expect.poll(() => chosen(propertySelect(page))).toBe('Flat A');
  await expect.poll(() => rowTitles(page)).toEqual(['A this month']);

  await page.getByRole('button', { name: 'Previous month', exact: true }).click();
  await expect(page.getByRole('heading', { level: 1, name: monthName(-1), exact: true })).toBeVisible();
  await expect.poll(() => rowTitles(page)).toEqual(['A last month']);
  expect(await chosen(propertySelect(page))).toBe('Flat A');
  await page.getByRole('button', { name: 'Next month', exact: true }).click();
  await expect.poll(() => rowTitles(page)).toEqual(['A this month']);

  await openDashboard(page);
  await choose(page, 'Flat B');
  await openMonth(page);
  await expect.poll(() => chosen(propertySelect(page))).toBe('Flat B');
  await expect.poll(() => rowTitles(page)).toEqual(['B this month']);
  await expect(filterNote(page)).toHaveText('Only Flat B. The top bar and the side panel show the whole budget.');

  await clearButton(page).click();
  await expect(propertySelect(page)).toBeFocused();
  expect(await chosen(propertySelect(page))).toBe('All properties');
  await expect(clearButton(page)).toHaveCount(0);
  await expect(filterNote(page)).toHaveText('');
  await expect.poll(() => rowTitles(page)).toEqual(['A this month', 'B this month']);

  await choose(page, 'Flat A');
  await openDashboard(page);
  await clearButton(page).click();
  await expect(propertySelect(page)).toBeFocused();
  expect(await chosen(propertySelect(page))).toBe('All properties');
  await expect(clearButton(page)).toHaveCount(0);
  await expect(filterNote(page)).toHaveText('');
  await openMonth(page);
  expect(await chosen(propertySelect(page))).toBe('All properties');
  await expect.poll(() => rowTitles(page)).toEqual(['A this month', 'B this month']);
});

test('PFLT-06 switching or reopening the profile and restarting the app clear the filter (BBB-038)', async ({ app }) => {
  let page = app.page;
  const account = await startEnglish(page);
  const flatA = await createProperty(page, 'Flat A');
  const bills = await categoryId(page, 'Bills');
  await record(page, 'expense', account, day(0, 1), 'On Flat A', [[10_000, bills, flatA]]);
  await record(page, 'expense', account, day(0, 1), 'No property', [[5_000, bills, null]]);
  await openMonth(page);
  await choose(page, 'Flat A');
  await expect.poll(() => rowTitles(page)).toEqual(['On Flat A']);

  await page.getByRole('navigation').getByRole('button', { name: 'Switch profile' }).click();
  await openProfile(page, 'My budget');
  await openMonth(page);
  await expect.poll(() => rowTitles(page)).toEqual(['No property', 'On Flat A']);
  expect(await chosen(propertySelect(page))).toBe('All properties');
  await expect(filterNote(page)).toHaveText('');

  await choose(page, 'Flat A');
  await expect.poll(() => rowTitles(page)).toEqual(['On Flat A']);
  await app.restart();
  await openProfileAfterRestart(app);
  page = app.page;
  await openMonth(page);
  await expect.poll(() => rowTitles(page)).toEqual(['No property', 'On Flat A']);
  expect(await chosen(propertySelect(page))).toBe('All properties');
  await openDashboard(page);
  expect(await chosen(propertySelect(page))).toBe('All properties');
  await expect(page.locator('.kpis .kpi')).toHaveCount(4);
});

test('PFLT-07 dashboard figures follow the filter, net worth is hidden and the balance shows the margin (BBB-038)', async ({ page }) => {
  const account = await startEnglish(page);
  const flatA = await createProperty(page, 'Flat A');
  const flatB = await createProperty(page, 'Flat B');
  const rent = await createCategory(page, 'income', 'Rent');
  const renovation = await createCategory(page, 'expense', 'Renovation', 'capital');
  const bills = await categoryId(page, 'Bills');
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
  const activeMonths = monthIndex === 0 ? 1 : 2;

  await openDashboard(page);
  await refreshKpi(page);
  await expect.poll(() => dashboardCards(page).then((cards) => cards.slice(0, 3))).toEqual([
    [`Income ${year}`, 'PLN 7,000', `${pln(700_000 / activeMonths)} / month on average`],
    [`Expenses ${year}`, 'PLN 2,200', `${pln(220_000 / activeMonths)} / month on average Including capital outlays: PLN 1,000`],
    ['Balance of the year', '+PLN 4,800', 'savings rate 69%'],
  ]);
  expect((await dashboardCards(page))[3]?.[0]).toBe('Net worth');
  await expect(page.getByRole('heading', { name: 'Net worth at month end', exact: true })).toBeVisible();
  const kpiBefore = normalise(await page.locator('header').innerText());

  await choose(page, 'Flat A');
  await expect.poll(() => dashboardCards(page)).toEqual([
    [`Income ${year}`, 'PLN 2,000', `${pln(200_000 / activeMonths)} / month on average`],
    [`Expenses ${year}`, 'PLN 1,420', `${pln(142_000 / activeMonths)} / month on average Including capital outlays: PLN 1,000`],
    ['Balance of the year', '+PLN 580', 'margin 29%'],
  ]);
  await expect(page.getByRole('heading', { name: 'Net worth at month end', exact: true })).toHaveCount(0);
  await expect(page.locator('.kpis').getByText('Net worth')).toHaveCount(0);
  await expect(filterNote(page)).toHaveText('Only Flat A. The top bar shows the whole budget; net worth is hidden because it cannot be split by property.');
  expect(normalise(await page.locator('header').innerText())).toBe(kpiBefore);

  const income = Array<number>(12).fill(0);
  const expenses = Array<number>(12).fill(0);
  income[0] += 200_000;
  expenses[0] += 30_000;
  expenses[monthIndex] += 112_000;
  expect(await barTitles(page)).toEqual(income.map((value, i) => `${pln(value)} / ${pln(expenses[i])}`));

  expect(await categoryList(page)).toEqual([
    ['Renovation', 'PLN 1,000', '70%'],
    ['Bills', 'PLN 420', '30%'],
  ]);
  const renovationMonths = Array<number>(monthIndex + 1).fill(0);
  const billsMonths = Array<number>(monthIndex + 1).fill(0);
  renovationMonths[monthIndex] += 1_000;
  billsMonths[0] += 300;
  billsMonths[monthIndex] += 120;
  const heat = (values: number[]) => values.map((value) => (value ? value.toLocaleString('en-GB') : '–'));
  expect(await heatRows(page)).toEqual([
    ['Renovation', ...heat(renovationMonths)],
    ['Bills', ...heat(billsMonths)],
  ]);

  const monthly = page.locator('section', { has: page.getByRole('heading', { name: 'Income and expenses by month', exact: true }) });
  const monthlyBox = (await monthly.boundingBox())!;
  const rowBox = (await page.locator('.row-3').boundingBox())!;
  expect(monthlyBox.width).toBeGreaterThan(rowBox.width - 4);

  await choose(page, 'Flat B');
  await expect.poll(() => dashboardCards(page)).toEqual([
    [`Income ${year}`, 'PLN 0', 'PLN 0 / month on average'],
    [`Expenses ${year}`, 'PLN 500', 'PLN 500 / month on average'],
    ['Balance of the year', '−PLN 500', 'margin –'],
  ]);
  expect(await categoryList(page)).toEqual([['Bills', 'PLN 500', '100%']]);

  await clearButton(page).click();
  await expect.poll(() => dashboardCards(page).then((cards) => cards.length)).toBe(4);
  await expect.poll(() => dashboardCards(page).then((cards) => cards[2])).toEqual(['Balance of the year', '+PLN 4,800', 'savings rate 69%']);
  await expect(page.getByRole('heading', { name: 'Net worth at month end', exact: true })).toBeVisible();
});

test('PFLT-08 a property without lines shows the empty states on the month view and the dashboard (BBB-038)', async ({ page }) => {
  const account = await startEnglish(page);
  const flatA = await createProperty(page, 'Flat A');
  await createProperty(page, 'Garage');
  await record(page, 'expense', account, day(0, 1), 'Flat A bill', [[10_000, await categoryId(page, 'Bills'), flatA]]);
  await openMonth(page);
  await expect.poll(() => rowTitles(page)).toEqual(['Flat A bill']);

  await choose(page, 'Garage');
  await expect(page.getByText('No transactions for this property this month.', { exact: true })).toBeVisible();
  await expect(page.locator('section.list .row')).toHaveCount(0);

  await openDashboard(page);
  await expect(page.getByText(`No transactions for this property in ${year}.`, { exact: true })).toBeVisible();
  await expect.poll(() => dashboardCards(page).then((cards) => cards.map((card) => card.slice(0, 2)))).toEqual([
    [`Income ${year}`, 'PLN 0'],
    [`Expenses ${year}`, 'PLN 0'],
    ['Balance of the year', 'PLN 0'],
  ]);
  await expect(page.getByText('Add your first transactions and charts will appear here.', { exact: true })).toHaveCount(0);
});

test('PFLT-09 the detail page links open the month view filtered to the property for the chosen month (BBB-038)', async ({ page }) => {
  const account = await startEnglish(page);
  const flatA = await createProperty(page, 'Flat A');
  const flatB = await createProperty(page, 'Flat B');
  const old = await createProperty(page, 'Old flat');
  const rent = await createCategory(page, 'income', 'Rent');
  const bills = await categoryId(page, 'Bills');
  await record(page, 'income', account, day(0, 1), 'Tenant rent', [[200_000, rent, flatA]]);
  await record(page, 'income', account, day(-2, 1), 'Old rent', [[180_000, rent, flatA]]);
  await record(page, 'expense', account, day(0, 1), 'Flat B bill', [[10_000, bills, flatB]]);
  await record(page, 'expense', account, day(-1, 1), 'Old flat bill', [[7_000, bills, old]]);
  await archive(page, old);

  await goTo(page, 'Properties');
  await page.getByRole('link', { name: 'Flat A', exact: true }).click();
  await expect(page.getByRole('heading', { level: 1, name: 'Flat A', exact: true })).toBeVisible();
  await page.getByRole('link', { name: 'Show transactions', exact: true }).click();
  await expect(page.getByRole('heading', { level: 1, name: monthName(0), exact: true })).toBeVisible();
  await expect.poll(() => chosen(propertySelect(page))).toBe('Flat A');
  await expect.poll(() => rowTitles(page)).toEqual(['Tenant rent']);
  await clearButton(page).click();
  await expect.poll(() => rowTitles(page)).toEqual(['Flat B bill', 'Tenant rent']);

  await goTo(page, 'Properties');
  await page.getByRole('link', { name: 'Flat A', exact: true }).click();
  await expect(page.getByRole('heading', { level: 1, name: 'Flat A', exact: true })).toBeVisible();
  await page.getByRole('link', { name: `Show transactions: ${monthName(-2)}`, exact: true }).click();
  await expect(page.getByRole('heading', { level: 1, name: monthName(-2), exact: true })).toBeVisible();
  await expect(page.locator('header .month .label')).toHaveText(monthName(-2));
  await expect.poll(() => chosen(propertySelect(page))).toBe('Flat A');
  await expect.poll(() => rowTitles(page)).toEqual(['Old rent']);

  await page.getByRole('button', { name: 'Next month', exact: true }).click();
  await goTo(page, 'Properties');
  await expect(page.getByRole('button', { name: /^Show archived/ })).toHaveCount(0);
  await page.getByRole('region', { name: 'Sold and handed over', exact: true }).getByRole('link', { name: 'Old flat', exact: true }).click();
  await expect(page.getByRole('heading', { level: 1, name: 'Old flat', exact: true })).toBeVisible();
  await page.getByRole('link', { name: 'Show transactions', exact: true }).click();
  await expect(page.getByRole('heading', { level: 1, name: monthName(-1), exact: true })).toBeVisible();
  await expect.poll(() => chosen(propertySelect(page))).toBe('Old flat (handed over)');
  await expect.poll(() => rowTitles(page)).toEqual(['Old flat bill']);
});

test('PFLT-10 Polish texts of the property filter on the month view, the dashboard and the detail page (BBB-038)', async ({ page }) => {
  await startApp(page, 'Polski');
  const account = await createAccount(page, 'Konto');
  await setModule(page, true, 'pl');
  const flat = await createProperty(page, 'Mieszkanie');
  await createProperty(page, 'Garaż');
  const oldOne = await createProperty(page, 'Stary lokal');
  await archive(page, oldOne);
  const rent = await createCategory(page, 'income', 'Czynsz najmu');
  const food = await categoryId(page, 'Jedzenie');
  await record(page, 'income', account, day(0, 1), 'Czynsz', [[200_000, rent, flat]]);
  await record(page, 'expense', account, day(0, 2), 'Zakupy', [[6_000, food, flat], [4_000, food, null]]);

  await openMonth(page, 'pl');
  const select = propertySelect(page, 'pl');
  await expect(select).toBeVisible();
  expect(await optionTexts(select)).toEqual(['Wszystkie nieruchomości', 'Garaż', 'Mieszkanie', 'Stary lokal (przekazana)']);
  await choose(page, 'Mieszkanie', 'pl');
  await expect(clearButton(page, 'pl')).toBeVisible();
  await expect(filterNote(page)).toHaveText('Tylko: Mieszkanie. Pasek u góry i panel boczny pokazują cały budżet.');
  await expect.poll(() => monthRows(page).then((rows) => rows.find((row) => row.title === 'Zakupy')?.notes)).toEqual(['część z 100,00 zł']);
  await page.getByRole('group', { name: 'Zakres wyszukiwania' }).getByRole('button', { name: 'Wszystkie miesiące', exact: true }).click();
  await expect(page.getByText('Wpisz opis, kategorię, konto, nieruchomość lub kwotę, aby przeszukać wszystkie miesiące.', { exact: true })).toBeVisible();
  await page.getByRole('group', { name: 'Zakres wyszukiwania' }).getByRole('button', { name: 'Ten miesiąc', exact: true }).click();
  await choose(page, 'Garaż', 'pl');
  await expect(page.getByText('Brak transakcji tej nieruchomości w tym miesiącu.', { exact: true })).toBeVisible();

  await openDashboard(page, 'pl');
  await expect(page.getByText(`Brak transakcji tej nieruchomości w ${year}.`, { exact: true })).toBeVisible();
  await choose(page, 'Mieszkanie', 'pl');
  await expect(filterNote(page)).toHaveText('Tylko: Mieszkanie. Pasek u góry pokazuje cały budżet; majątek netto jest ukryty, bo nie dzieli się na nieruchomości.');
  await expect.poll(() => dashboardCards(page).then((cards) => cards[2])).toEqual(['Bilans roku', '+1940 zł', 'marża 97%']);
  await clearButton(page, 'pl').click();
  await expect.poll(() => dashboardCards(page).then((cards) => cards[2])).toEqual(['Bilans roku', '+1900 zł', 'stopa oszczędności 95%']);

  await goTo(page, 'Nieruchomości');
  await page.getByRole('link', { name: 'Mieszkanie', exact: true }).click();
  await expect(page.getByRole('heading', { level: 1, name: 'Mieszkanie', exact: true })).toBeVisible();
  await expect(page.getByRole('link', { name: `Pokaż transakcje: ${monthName(0, 'pl')}`, exact: true })).toBeVisible();
  await page.getByRole('link', { name: 'Pokaż transakcje', exact: true }).click();
  await expect(page.getByRole('heading', { level: 1, name: monthName(0, 'pl'), exact: true })).toBeVisible();
  await expect.poll(() => chosen(propertySelect(page, 'pl'))).toBe('Mieszkanie');
  await expect.poll(() => rowTitles(page)).toEqual(['Czynsz', 'Zakupy']);
});

async function expectInsideWidth(page: Page, locator: Locator) {
  const width = await page.evaluate(() => window.innerWidth);
  const box = await locator.boundingBox();
  expect(box, 'element is rendered').not.toBeNull();
  expect(box!.x).toBeGreaterThanOrEqual(0);
  expect(box!.x + box!.width).toBeLessThanOrEqual(width + 0.5);
}

test('PFLT-11 at 960x640 a long property name fits the month header and the dashboard without horizontal overflow (BBB-038)', async ({ page }) => {
  const account = await startEnglish(page);
  const longName = 'Apartment building on the long riverside avenue number twelve';
  const property = await createProperty(page, longName);
  await record(page, 'expense', account, day(0, 1), 'Long bill', [[10_000, await categoryId(page, 'Bills'), property]]);
  await page.setViewportSize({ width: 960, height: 640 });
  await openMonth(page);
  await choose(page, longName);
  await expect(filterNote(page)).toHaveText(`Only ${longName}. The top bar and the side panel show the whole budget.`);
  expect(await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth)).toBeLessThanOrEqual(0);
  expect(await page.locator('.page-head').evaluate((element) => element.scrollWidth - element.clientWidth)).toBeLessThanOrEqual(0);
  for (const locator of [
    page.getByRole('heading', { level: 1 }),
    searchField(page),
    page.getByRole('group', { name: 'Search scope' }),
    page.getByRole('group', { name: 'Kind filter' }),
    propertySelect(page),
    clearButton(page),
    filterNote(page),
  ]) {
    await expectInsideWidth(page, locator);
  }

  await openDashboard(page);
  await expect(filterNote(page)).toHaveText(`Only ${longName}. The top bar shows the whole budget; net worth is hidden because it cannot be split by property.`);
  expect(await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth)).toBeLessThanOrEqual(0);
  expect(await page.locator('.page-head').evaluate((element) => element.scrollWidth - element.clientWidth)).toBeLessThanOrEqual(0);
  await expect(page.locator('.kpis .kpi')).toHaveCount(3);
  for (const locator of [propertySelect(page), clearButton(page), filterNote(page), ...(await page.locator('.kpis .kpi').all())]) {
    await expectInsideWidth(page, locator);
  }
});
