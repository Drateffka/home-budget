import { mkdirSync, readFileSync } from 'node:fs';
import { inflateRawSync } from 'node:zlib';
import type { Locator, Page } from '@playwright/test';
import { test, expect } from './fixtures';
import { acceptConfirm, activeFilters, closeFilters, enableBudget, firstOfMonth, goTo, isoDate, kpi, openFilters, openFinanceSection, openFinanceSettings, quickAdd, startApp, type FiltersTitle } from './helpers';

type Invoke = { __TAURI_INTERNALS__: { invoke: (cmd: string, args: unknown) => Promise<unknown> } };

interface TripCost {
  kind: 'linked' | 'outside';
  id: number;
  date: string;
  description: string;
  category_name: string | null;
  amount: number;
  currency: string;
  base_amount: number;
}

interface TripDetail {
  id: number;
  name: string;
  people: number;
  days: number | null;
  total: number;
  linked_total: number;
  outside_total: number;
  per_person: number;
  per_day: number | null;
  outside_count: number;
  costs: TripCost[];
}

interface TripRow {
  id: number;
  name: string;
  archived: boolean;
  total: number;
  per_person: number;
  per_person_day: number | null;
}

interface Category {
  id: number;
  name: string;
  kind: string;
  scope: string;
  archived: boolean;
  usage: number;
}

const now = new Date();
const today = isoDate(now);
const thisMonth = today.slice(0, 7);
const fitSizes = [
  { width: 1280, height: 650 },
  { width: 960, height: 640 },
];
const tripCategories = ['Transport', 'Accommodation', 'Food', 'Attractions', 'Insurance', 'Other'];

function inDays(days: number) {
  return isoDate(new Date(now.getFullYear(), now.getMonth(), now.getDate() + days));
}

function dateLabel(date: string) {
  return `${date.slice(8, 10)}/${date.slice(5, 7)}/${date.slice(0, 4)}`;
}

function invoke<T>(page: Page, command: string, args: Record<string, unknown> = {}): Promise<T> {
  return page.evaluate(({ command, args }) => (window as unknown as Invoke).__TAURI_INTERNALS__.invoke(command, args), { command, args }) as Promise<T>;
}

function tripsModule(page: Page) {
  return page.getByRole('checkbox', { name: /^Trips/ });
}

function tripsLink(page: Page) {
  return page.getByRole('navigation').getByRole('link', { name: /^Trips/ });
}

async function setTripsModule(page: Page, on: boolean) {
  await goTo(page, 'Settings');
  const toggle = tripsModule(page);
  if (on) await toggle.check();
  else await toggle.uncheck();
  await expect(toggle).toBeChecked({ checked: on });
}

function stat(page: Page, label: 'Total' | 'Per person' | 'Per day') {
  return page.locator('section.cards .stat').filter({ has: page.locator('span', { hasText: new RegExp(`^${label}$`) }) });
}

async function expectCards(page: Page, total: string, perPerson: string, perDay: string) {
  await expect(stat(page, 'Total').locator('strong')).toHaveText(total);
  await expect(stat(page, 'Per person').locator('strong')).toHaveText(perPerson);
  await expect(stat(page, 'Per day').locator('strong')).toHaveText(perDay);
  await expect(stat(page, 'Total').locator('.small')).toHaveCount(0);
}

function costRows(page: Page) {
  return page.locator('.card.costs tbody tr');
}

async function expectCostRow(row: Locator, date: string, name: string, category: string, amount: string, base?: string) {
  const cells = row.locator('td');
  await expect(cells.nth(0)).toHaveText(dateLabel(date));
  await expect(cells.nth(1).getByRole('button', { name: `Edit: ${name}`, exact: true })).toHaveText(name);
  await expect(cells.nth(1).locator('.small')).toHaveText(category);
  await expect(cells.nth(2)).toHaveText('Outside accounts');
  await expect(cells.nth(3)).toContainText(amount);
  if (base) await expect(cells.nth(3).locator('.small')).toHaveText(base);
  else await expect(cells.nth(3).locator('.small')).toHaveCount(0);
}

function costDialog(page: Page, title: string) {
  return page.getByRole('dialog', { name: title, exact: true });
}

function amountBox(dialog: Locator) {
  return dialog.getByRole('textbox', { name: 'Amount', exact: true });
}

function chip(dialog: Locator, name: string) {
  return dialog.getByRole('group', { name: 'Category', exact: true }).getByRole('button', { name, exact: true });
}

async function expectCostDialogFits(page: Page, dialog: Locator, withError = true) {
  for (const size of fitSizes) {
    await page.setViewportSize(size);
    await expect
      .poll(() => dialog.locator('.body').evaluate((body) => body.scrollHeight - body.clientHeight), { message: `the cost dialog scrolls at ${size.width}x${size.height}` })
      .toBeLessThanOrEqual(0);
    await expect(dialog).toBeInViewport({ ratio: 1 });
    await expect(dialog.getByRole('button', { name: 'Save', exact: true })).toBeInViewport({ ratio: 1 });
    if (withError) await expect(dialog.getByRole('alert')).toBeInViewport({ ratio: 1 });
  }
}

async function expectTripPageFits(page: Page) {
  for (const size of fitSizes) {
    await page.setViewportSize(size);
    await expect
      .poll(() => page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth), { message: `the trip page scrolls sideways at ${size.width}x${size.height}` })
      .toBeLessThanOrEqual(0);
    await expect
      .poll(() => page.locator('.card.costs').evaluate((card) => card.scrollWidth - card.clientWidth), { message: `the costs table scrolls sideways at ${size.width}x${size.height}` })
      .toBeLessThanOrEqual(0);
    const cards = await page.locator('section.cards .stat').evaluateAll((elements) => elements.map((element) => element.getBoundingClientRect().top));
    expect(cards).toHaveLength(3);
    expect(Math.max(...cards) - Math.min(...cards)).toBeLessThanOrEqual(1);
  }
}

async function getTrip(page: Page, id: number) {
  return invoke<TripDetail>(page, 'get_trip', { id });
}

async function tripId(page: Page) {
  await expect(page).toHaveURL(/\/trips\/\d+$/);
  return Number(page.url().match(/\/trips\/(\d+)$/)![1]);
}

async function createTripInDialog(page: Page, opener: Locator, trip: { name: string; destination: string; from: string; to: string; people: string; description: string }) {
  await opener.click();
  const dialog = page.getByRole('dialog', { name: 'New trip', exact: true });
  await expect(dialog).toBeVisible();
  await expect(dialog.getByLabel('Name', { exact: true })).toBeFocused();
  await expect(dialog.getByLabel('People', { exact: true })).toHaveValue('1');
  await dialog.getByLabel('Name', { exact: true }).fill(trip.name);
  await dialog.getByLabel('Destination', { exact: true }).fill(trip.destination);
  await dialog.getByLabel('From', { exact: true }).fill(trip.from);
  await dialog.getByLabel('To', { exact: true }).fill(trip.to);
  await dialog.getByLabel('People', { exact: true }).fill(trip.people);
  await dialog.getByLabel('Description', { exact: true }).fill(trip.description);
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.getByRole('heading', { level: 1, name: trip.name, exact: true })).toBeVisible();
  return tripId(page);
}

function listRow(page: Page, name: string) {
  return page.locator('tbody tr').filter({ has: page.getByRole('link', { name, exact: true }) });
}

function toast(page: Page, text: string) {
  return page.getByRole('status').filter({ hasText: text });
}

async function moneySnapshot(page: Page, months: string[]) {
  const summaries = [];
  for (const month of months) summaries.push(await invoke(page, 'month_summary', { month }));
  const parts = await invoke(page, 'net_worth_parts', { date: today });
  return { summaries, parts };
}

async function topBar(page: Page) {
  return {
    expenses: await kpi(page, 'Expenses').innerText(),
    netWorth: await kpi(page, 'Net worth').innerText(),
    cash: await kpi(page, 'Cash').innerText(),
  };
}

async function categories(page: Page) {
  return invoke<Category[]>(page, 'list_categories');
}

test('TRIP-01 the Trips module switch shows and hides the menu item and the finance section; empty list, new trip dialog, trip page cards, list order, archive and delete; turning the module off keeps the data (BBB-136, BBB-139)', async ({ page }) => {
  await startApp(page);
  await goTo(page, 'Settings');
  await expect(tripsModule(page)).not.toBeChecked();
  await expect(tripsLink(page)).toHaveCount(0);
  await openFinanceSettings(page);
  await expect(page.locator('.panel-head').getByRole('button', { name: 'General categories', exact: true })).toBeVisible();
  await expect(page.locator('.panel-head').getByRole('button', { name: 'Trip categories', exact: true })).toHaveCount(0);

  await setTripsModule(page, true);
  await expect(tripsLink(page)).toBeVisible();
  await openFinanceSettings(page);
  await expect(page.locator('#finance-trip-count')).toHaveText('6 categories');
  await openFinanceSection(page, 'Trip categories');
  const tripPanel = page.locator('#finance-trip');
  await expect(tripPanel.locator('.cats').first().locator('.cat .name')).toHaveText(tripCategories);
  await expect(tripPanel.locator('.class-select')).toHaveCount(0);
  for (const name of tripCategories) await expect(tripPanel.getByRole('button', { name: `Delete: ${name}`, exact: true })).toBeVisible();

  await goTo(page, 'Trips');
  await expect(page.getByRole('heading', { level: 1, name: 'Trips', exact: true })).toBeVisible();
  const emptyState = page.locator('.empty-state');
  await expect(emptyState).toContainText('No trips');
  await expect(page.getByRole('button', { name: 'New trip', exact: true })).toHaveCount(2);
  await expect(page.locator('table')).toHaveCount(0);

  const lisbon = await createTripInDialog(page, emptyState.getByRole('button', { name: 'New trip', exact: true }), {
    name: 'Lisbon Spring',
    destination: 'Lisbon',
    from: inDays(-10),
    to: inDays(-5),
    people: '3',
    description: 'Walking tour with Friend and Neighbour',
  });
  const meta = page.locator('.page-head .meta');
  await expect(meta).toContainText('Lisbon');
  await expect(meta).toContainText('6 days');
  await expect(meta).toContainText('3 people');
  await expect(meta.locator('.pill')).toHaveCount(0);
  await expectCards(page, 'PLN 0', 'PLN 0', 'PLN 0');
  await expect(page.locator('.empty-costs')).toContainText('No costs');
  await expect(page.getByRole('button', { name: 'Add cost', exact: true })).toHaveCount(2);
  expect(await getTrip(page, lisbon)).toMatchObject({ name: 'Lisbon Spring', people: 3, days: 6, total: 0, per_person: 0, per_day: 0, costs: [] });

  await invoke(page, 'create_trip', { input: { name: 'Krakow Weekend', destination: 'Krakow', description: '', start_date: inDays(20), end_date: inDays(22), people: 2 } });
  await page.getByRole('link', { name: 'Back to trips', exact: true }).click();
  await expect(page.getByRole('heading', { level: 1, name: 'Trips', exact: true })).toBeVisible();
  const activeTable = page.locator('.page > .table-card');
  await expect(activeTable.getByRole('link')).toHaveText(['Krakow Weekend', 'Lisbon Spring']);
  await expect(listRow(page, 'Krakow Weekend').locator('.soon')).toHaveText('In 20 days');
  await expect(listRow(page, 'Lisbon Spring').locator('.soon')).toHaveCount(0);
  await expect(listRow(page, 'Lisbon Spring').locator('td')).toHaveText(['3', 'PLN 0', 'PLN 0', 'PLN 0']);
  await expect(page.locator('details.archived')).toHaveCount(0);

  await listRow(page, 'Lisbon Spring').getByRole('link', { name: 'Lisbon Spring', exact: true }).click();
  await page.getByRole('button', { name: 'Archive: Lisbon Spring', exact: true }).click();
  await expect(toast(page, 'Archived the trip Lisbon Spring.')).toBeVisible();
  await expect(meta.locator('.pill')).toHaveText('Archived');
  await expect(page.getByRole('button', { name: 'Restore: Lisbon Spring', exact: true })).toBeVisible();
  await page.getByRole('link', { name: 'Back to trips', exact: true }).click();
  await expect(activeTable.getByRole('link')).toHaveText(['Krakow Weekend']);
  const archivedList = page.locator('details.archived');
  await expect(archivedList.locator('summary')).toHaveText('Archived (1)');
  expect(await archivedList.evaluate((element) => (element as HTMLDetailsElement).open)).toBe(false);
  await archivedList.locator('summary').click();
  await expect(archivedList.getByRole('link')).toHaveText(['Lisbon Spring']);
  expect((await invoke<TripRow[]>(page, 'list_trips', { includeArchived: true, today })).map(({ name, archived }) => [name, archived])).toEqual([
    ['Krakow Weekend', false],
    ['Lisbon Spring', true],
  ]);

  await archivedList.getByRole('link', { name: 'Lisbon Spring', exact: true }).click();
  await page.getByRole('button', { name: 'Delete: Lisbon Spring', exact: true }).click();
  await acceptConfirm(page, { title: 'Delete the trip Lisbon Spring?', button: 'Delete' });
  await expect(page).toHaveURL(/\/trips$/);
  await expect(toast(page, 'Deleted the trip Lisbon Spring.')).toBeVisible();
  await expect(activeTable.getByRole('link')).toHaveText(['Krakow Weekend']);
  await expect(page.locator('details.archived')).toHaveCount(0);
  expect((await invoke<TripRow[]>(page, 'list_trips', { includeArchived: true, today })).map(({ name }) => name)).toEqual(['Krakow Weekend']);

  await setTripsModule(page, false);
  await expect(tripsLink(page)).toHaveCount(0);
  await openFinanceSettings(page);
  await expect(page.locator('.panel-head').getByRole('button', { name: 'Trip categories', exact: true })).toHaveCount(0);
  expect((await invoke<TripRow[]>(page, 'list_trips', { includeArchived: true, today })).map(({ name }) => name)).toEqual(['Krakow Weekend']);
  expect((await categories(page)).filter((category) => category.scope === 'trip').map(({ name }) => name)).toEqual(tripCategories);

  await setTripsModule(page, true);
  await goTo(page, 'Trips');
  await expect(activeTable.getByRole('link')).toHaveText(['Krakow Weekend']);
});

test('TRIP-02 outside costs in PLN and EUR at an invented rate: trip cards, list totals and the costs table; the top bar, summaries and net worth stay unchanged; "+" adds a trip category, merge moves the cost; edit and delete of a cost; delete of the trip with its costs; the cost dialog and the trip page fit at 1280x650 and 960x640 (BBB-136, BBB-138, BBB-139)', async ({ page }) => {
  await startApp(page);
  await invoke(page, 'set_rate', { currency: 'EUR', date: inDays(-60), rate: 4.25 });
  const pko = await invoke<number>(page, 'create_account', {
    input: { name: 'PKO', type: 'current', loan_direction: null, counterparty: null, due_date: null, currency: 'PLN', opening_balance: 500_000, opening_date: inDays(-60), notes: '' },
  });
  const food = (await categories(page)).find((category) => category.name === 'Food' && category.kind === 'expense' && category.scope === 'general')!.id;
  await invoke(page, 'create_transaction', {
    input: { kind: 'expense', date: today, description: 'Groceries', account_id: pko, to_account_id: null, amount: 5_000, amount_to: null, lines: [{ amount: 5_000, category_id: food, asset_id: null }] },
  });
  await setTripsModule(page, true);
  await goTo(page, 'Trips');
  const tripId = await createTripInDialog(page, page.locator('.page-head').getByRole('button', { name: 'New trip', exact: true }), {
    name: 'Lisbon Spring',
    destination: 'Lisbon',
    from: inDays(-10),
    to: inDays(-5),
    people: '3',
    description: '',
  });
  const months = [...new Set([inDays(-10).slice(0, 7), inDays(-9).slice(0, 7), thisMonth])];
  const moneyBefore = await moneySnapshot(page, months);
  await expect(kpi(page, 'Expenses')).toContainText('PLN 50');
  await expect(kpi(page, 'Net worth')).toContainText('PLN 4,950');
  await expect(kpi(page, 'Cash')).toContainText('PLN 4,950');
  const barBefore = await topBar(page);

  await page.locator('.empty-costs').getByRole('button', { name: 'Add cost', exact: true }).click();
  const newCost = costDialog(page, 'New cost · Lisbon Spring');
  await expect(newCost).toBeVisible();
  await expect(newCost.getByLabel('Description', { exact: true })).toBeFocused();
  const fromAccount = newCost.getByRole('switch', { name: 'From an account' });
  await expect(fromAccount).toBeEnabled();
  await expect(fromAccount).toHaveAttribute('aria-checked', 'true');
  await expect(newCost.getByRole('combobox', { name: /^From account/ }).locator('option:checked')).toHaveText('PKO · PLN');
  await expect(newCost.getByRole('combobox', { name: 'Currency', exact: true })).toHaveCount(0);
  await fromAccount.click();
  await expect(fromAccount).toHaveAttribute('aria-checked', 'false');
  await expect(newCost.getByRole('combobox', { name: /^From account/ })).toHaveCount(0);
  await expect(newCost.getByLabel('Date', { exact: true })).toHaveValue(today);
  await expect(newCost.getByRole('combobox', { name: 'Currency', exact: true })).toHaveValue('PLN');
  await expect(newCost.getByRole('combobox', { name: /^Paid by/ })).toHaveCount(0);
  await expect(newCost.getByRole('button', { name: /^Split between/ })).toHaveCount(0);
  await expect(newCost.getByRole('group', { name: 'Category', exact: true }).getByRole('button')).toHaveText([...tripCategories, '']);
  await expect(newCost.locator('.chip[aria-pressed="true"]')).toHaveCount(0);

  await newCost.getByLabel('Description', { exact: true }).fill('Train to airport');
  await chip(newCost, 'New category').click();
  const newCategory = newCost.getByRole('textbox', { name: 'New category', exact: true });
  await expect(newCategory).toBeFocused();
  await newCategory.fill('Rail passes');
  await newCategory.press('Enter');
  await expect(newCost).toBeVisible();
  await expect(newCategory).toHaveCount(0);
  await expect(chip(newCost, 'Rail passes')).toHaveAttribute('aria-pressed', 'true');
  await expect(chip(newCost, 'Rail passes')).toBeFocused();
  await expect(chip(newCost, 'New category')).toBeVisible();
  const railPasses = (await categories(page)).find((category) => category.name === 'Rail passes')!;
  expect(railPasses).toMatchObject({ kind: 'expense', scope: 'trip', archived: false, usage: 0 });
  expect(await getTrip(page, tripId)).toMatchObject({ costs: [] });

  await newCost.getByLabel('Date', { exact: true }).fill(inDays(-10));
  await amountBox(newCost).fill('300');
  await newCost.getByRole('button', { name: /^Add another/ }).click();
  await expect(toast(page, 'Cost added.')).toBeVisible();
  await expect(newCost).toBeVisible();
  await expect(newCost.getByLabel('Description', { exact: true })).toHaveValue('');
  await expect(newCost.getByLabel('Description', { exact: true })).toBeFocused();
  await expect(amountBox(newCost)).toHaveValue('');
  await expect(newCost.locator('.chip[aria-pressed="true"]')).toHaveCount(0);
  await expect(newCost.getByLabel('Date', { exact: true })).toHaveValue(inDays(-10));
  await expect(newCost.getByRole('combobox', { name: 'Currency', exact: true })).toHaveValue('PLN');
  await expect(fromAccount).toHaveAttribute('aria-checked', 'false');

  await newCost.getByLabel('Description', { exact: true }).fill('Hotel Alfama');
  await newCost.getByLabel('Date', { exact: true }).fill(inDays(-9));
  await amountBox(newCost).fill('500');
  await chip(newCost, 'Accommodation').click();
  await newCost.getByRole('combobox', { name: 'Currency', exact: true }).selectOption('USD');
  await newCost.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(newCost.getByRole('alert')).toHaveText('No exchange rate for USD. Add one under Accounts and rates.');
  await expectCostDialogFits(page, newCost);
  await newCost.getByRole('combobox', { name: 'Currency', exact: true }).selectOption('EUR');
  await expect(newCost.locator('.under')).toContainText('≈ PLN 2,125');
  await newCost.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(newCost).toHaveCount(0);

  const detail = await getTrip(page, tripId);
  expect(detail).toMatchObject({ total: 242_500, linked_total: 0, outside_total: 242_500, per_person: 80_833, per_day: 40_417, outside_count: 2 });
  expect(detail.costs.map(({ kind, date, description, category_name, amount, currency, base_amount }) => ({ kind, date, description, category_name, amount, currency, base_amount }))).toEqual([
    { kind: 'outside', date: inDays(-10), description: 'Train to airport', category_name: 'Rail passes', amount: 30_000, currency: 'PLN', base_amount: 30_000 },
    { kind: 'outside', date: inDays(-9), description: 'Hotel Alfama', category_name: 'Accommodation', amount: 50_000, currency: 'EUR', base_amount: 212_500 },
  ]);
  await expectCards(page, 'PLN 2,425', 'PLN 808', 'PLN 404');
  await expect(page.locator('.empty-costs')).toHaveCount(0);
  await expect(costRows(page)).toHaveCount(2);
  await expectCostRow(costRows(page).nth(0), inDays(-10), 'Train to airport', 'Rail passes', 'PLN 300.00');
  await expectCostRow(costRows(page).nth(1), inDays(-9), 'Hotel Alfama', 'Accommodation', '€500.00', 'PLN 2,125');
  await expectTripPageFits(page);

  expect(await moneySnapshot(page, months)).toEqual(moneyBefore);
  expect(await topBar(page)).toEqual(barBefore);

  const openPlans = await invoke<number>(page, 'create_trip', { input: { name: 'Open Plans', destination: 'Somewhere', description: '', start_date: null, end_date: null, people: 2 } });
  await page.getByRole('link', { name: 'Back to trips', exact: true }).click();
  await expect(listRow(page, 'Lisbon Spring').locator('td')).toHaveText(['3', 'PLN 2,425', 'PLN 808', 'PLN 135']);
  await expect(listRow(page, 'Open Plans').locator('td')).toHaveText(['2', 'PLN 0', 'PLN 0', '–']);
  const listed = await invoke<TripRow[]>(page, 'list_trips', { includeArchived: false, today });
  const lisbonId = listed.find((trip) => trip.name === 'Lisbon Spring')!.id;
  expect(listed.find((trip) => trip.name === 'Lisbon Spring')!.per_person_day).toBe(13_472);
  expect(listed.find((trip) => trip.name === 'Open Plans')!.per_person_day).toBeNull();
  const compared = await invoke<Comparison>(page, 'compare_trips', { ids: [lisbonId, openPlans], today });
  expect(compared.trips.map((trip) => [trip.name, trip.per_person_day])).toEqual(expect.arrayContaining([['Lisbon Spring', 13_472], ['Open Plans', null]]));
  await invoke(page, 'delete_trip', { id: openPlans });
  await goTo(page, 'Summary');
  await goTo(page, 'Trips');
  await expect(listRow(page, 'Open Plans')).toHaveCount(0);
  expect(await topBar(page)).toEqual(barBefore);

  await openFinanceSettings(page);
  await expect(page.locator('#finance-trip-count')).toHaveText('7 categories');
  await openFinanceSection(page, 'Trip categories');
  const tripPanel = page.locator('#finance-trip');
  await expect(tripPanel.getByRole('button', { name: 'Delete: Rail passes', exact: true })).toHaveCount(0);
  await expect(tripPanel.getByRole('button', { name: 'Delete: Accommodation', exact: true })).toHaveCount(0);
  await expect(tripPanel.getByRole('button', { name: 'Delete: Transport', exact: true })).toBeVisible();
  await tripPanel.getByRole('button', { name: 'Merge into…: Rail passes', exact: true }).click();
  const mergeTarget = tripPanel.getByRole('combobox', { name: 'Merge into…: Rail passes', exact: true });
  await expect(mergeTarget.locator('option')).toHaveText(['Merge into…', ...tripCategories]);
  await mergeTarget.selectOption({ label: 'Transport' });
  await acceptConfirm(page, { title: 'Merge Rail passes into Transport?', button: 'Merge' });
  await expect(page.locator('#finance-trip-count')).toHaveText('6 categories');
  await expect(tripPanel.getByRole('button', { name: 'Delete: Transport', exact: true })).toHaveCount(0);
  expect((await categories(page)).find((category) => category.id === railPasses.id)).toMatchObject({ archived: true, usage: 0 });
  const merged = await getTrip(page, tripId);
  expect(merged).toMatchObject({ total: 242_500, per_person: 80_833, per_day: 40_417 });
  expect(merged.costs.map(({ description, category_name }) => [description, category_name])).toEqual([
    ['Train to airport', 'Transport'],
    ['Hotel Alfama', 'Accommodation'],
  ]);

  await goTo(page, 'Trips');
  await listRow(page, 'Lisbon Spring').getByRole('link', { name: 'Lisbon Spring', exact: true }).click();
  await expectCostRow(costRows(page).nth(0), inDays(-10), 'Train to airport', 'Transport', 'PLN 300.00');

  await page.getByRole('button', { name: 'Edit: Hotel Alfama', exact: true }).click();
  const editCost = costDialog(page, 'Edit cost · Lisbon Spring');
  await expect(editCost).toBeVisible();
  await expect(editCost.getByLabel('Description', { exact: true })).toHaveValue('Hotel Alfama');
  await expect(editCost.getByRole('switch', { name: 'From an account' })).toBeDisabled();
  await expect(editCost.getByRole('switch', { name: 'From an account' })).toHaveAttribute('aria-checked', 'false');
  await expect(editCost.getByLabel('Date', { exact: true })).toHaveValue(inDays(-9));
  await expect(editCost.getByRole('combobox', { name: 'Currency', exact: true })).toHaveValue('EUR');
  await expect(amountBox(editCost)).toHaveValue(/^500[.,]00$/);
  await expect(chip(editCost, 'Accommodation')).toHaveAttribute('aria-pressed', 'true');
  await expect(editCost.getByRole('button', { name: /^Add another/ })).toHaveCount(0);
  await amountBox(editCost).fill('400');
  await editCost.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(editCost).toHaveCount(0);
  await expectCards(page, 'PLN 2,000', 'PLN 667', 'PLN 333');
  await expectCostRow(costRows(page).nth(1), inDays(-9), 'Hotel Alfama', 'Accommodation', '€400.00', 'PLN 1,700');
  expect(await getTrip(page, tripId)).toMatchObject({ total: 200_000, outside_total: 200_000, per_person: 66_667, per_day: 33_333 });

  await page.getByRole('button', { name: 'Edit: Train to airport', exact: true }).click();
  await expect(editCost).toBeVisible();
  await editCost.getByRole('button', { name: 'Delete', exact: true }).click();
  await acceptConfirm(page, { title: 'Delete the cost Train to airport?', button: 'Delete' });
  await expect(editCost).toHaveCount(0);
  await expect(toast(page, 'Cost deleted.')).toBeVisible();
  await expect(costRows(page)).toHaveCount(1);
  await expectCostRow(costRows(page).nth(0), inDays(-9), 'Hotel Alfama', 'Accommodation', '€400.00', 'PLN 1,700');
  await expectCards(page, 'PLN 1,700', 'PLN 567', 'PLN 283');
  const afterDelete = await getTrip(page, tripId);
  expect(afterDelete).toMatchObject({ total: 170_000, per_person: 56_667, per_day: 28_333, outside_count: 1 });
  expect(afterDelete.costs.map(({ description, amount, currency, base_amount }) => [description, amount, currency, base_amount])).toEqual([['Hotel Alfama', 40_000, 'EUR', 170_000]]);
  expect(await moneySnapshot(page, months)).toEqual(moneyBefore);
  expect(await topBar(page)).toEqual(barBefore);

  await page.getByRole('button', { name: 'Delete: Lisbon Spring', exact: true }).click();
  await acceptConfirm(page, { title: 'Delete the trip Lisbon Spring?', message: '1 cost outside the accounts will be deleted.', button: 'Delete' });
  await expect(page).toHaveURL(/\/trips$/);
  await expect(toast(page, 'Deleted the trip Lisbon Spring.')).toBeVisible();
  await expect(page.locator('.empty-state')).toContainText('No trips');
  expect(await invoke<TripRow[]>(page, 'list_trips', { includeArchived: true, today })).toEqual([]);
  expect((await categories(page)).find((category) => category.name === 'Accommodation' && category.scope === 'trip')).toMatchObject({ usage: 0 });
  expect(await moneySnapshot(page, months)).toEqual(moneyBefore);
  expect(await topBar(page)).toEqual(barBefore);
});

interface StoredLine {
  amount: number;
  category_id: number | null;
  asset_id: number | null;
  trip_id: number | null;
}

interface StoredTransaction {
  description: string;
  lines: StoredLine[];
}

interface CategoryMonth {
  category_id: number;
  name: string;
  kind: string;
  month: string;
  total: number;
}

interface BudgetRow {
  name: string;
  scope: string;
  actual: number;
}

function categoryOf(list: Category[], name: string, scope: 'general' | 'trip') {
  const found = list.find((category) => category.name === name && category.kind === 'expense' && category.scope === scope);
  if (!found) throw new Error(`No ${scope} category ${name}`);
  return found.id;
}

async function expenses(page: Page) {
  const summary = await invoke<{ operating_expenses: number; capital_expenses: number }>(page, 'month_summary', { month: thisMonth });
  return summary.operating_expenses + summary.capital_expenses;
}

async function storedLine(page: Page, description: string) {
  const transactions = await invoke<StoredTransaction[]>(page, 'list_transactions', { month: thisMonth });
  const found = transactions.filter((transaction) => transaction.description === description);
  expect(found).toHaveLength(1);
  expect(found[0].lines).toHaveLength(1);
  const { amount, category_id, trip_id } = found[0].lines[0];
  return { amount, category_id, trip_id };
}

async function categoryTotals(page: Page, tripId: number | null) {
  const rows = await invoke<CategoryMonth[]>(page, 'category_months', {
    fromMonth: thisMonth,
    toMonth: thisMonth,
    filter: { asset_id: null, trip_id: tripId, category_ids: [], account_ids: [], from: null, to: null },
  });
  return rows
    .filter((row) => row.kind === 'expense' && row.month === thisMonth && row.total !== 0)
    .map((row) => [row.name, row.total])
    .sort((a, b) => String(a[0]).localeCompare(String(b[0])));
}

async function summaryCategories(page: Page) {
  const card = page.locator('section.card').filter({ has: page.getByRole('heading', { name: /^Expenses by category/ }) });
  await expect(card).toBeVisible();
  const rows = await card.locator('.cats .cat').evaluateAll((elements) =>
    elements.map((element) => [element.querySelector('span')!.textContent!.trim(), element.querySelector('.num.strong')!.textContent!.replace(/\s+/g, ' ').trim()]),
  );
  return rows.sort((a, b) => a[0].localeCompare(b[0]));
}

function summaryExpenses(page: Page) {
  return page.locator('.kpis .flows .flow').filter({ hasText: 'Expenses' }).locator('.big');
}

async function chooseAssignment(page: Page, title: FiltersTitle, label: string) {
  const panel = await openFilters(page, title);
  const group = panel.getByRole('group', { name: 'Assignment', exact: true });
  expect((await group.locator('label').allTextContents()).map((text) => text.trim()).sort()).toEqual(['Any', 'Car A', 'Krakow Weekend', 'Lisbon Spring', 'Only trips', 'Vehicles only']);
  await group.getByRole('radio', { name: label, exact: true }).check();
  await closeFilters(page);
}

async function monthRowTitles(page: Page) {
  return (await page.locator('section.list .row .what strong').allTextContents()).map((text) => text.trim()).sort();
}

async function offeredCategories(dialog: Locator) {
  const chips = await dialog.locator('.chips .chip').allTextContents();
  const more = dialog.getByLabel('Other categories', { exact: true });
  const others = (await more.count()) ? (await more.locator('option').allTextContents()).slice(1) : [];
  return [...chips, ...others].map((text) => text.trim()).filter((text) => text !== '').sort();
}

async function expectQuickAddFits(page: Page, dialog: Locator) {
  for (const size of fitSizes) {
    await page.setViewportSize(size);
    await expect
      .poll(() => dialog.locator('.body').evaluate((body) => body.scrollHeight - body.clientHeight), { message: `Quick add scrolls at ${size.width}x${size.height}` })
      .toBeLessThanOrEqual(0);
    await expect(dialog.getByRole('button', { name: 'Save', exact: true })).toBeInViewport({ ratio: 1 });
  }
}

function linkedRow(page: Page, name: string) {
  return costRows(page).filter({ has: page.getByRole('button', { name: `Edit: ${name}`, exact: true }) });
}

function unzip(buffer: Buffer) {
  const end = buffer.lastIndexOf(Buffer.from('PK\u0005\u0006', 'latin1'));
  const count = buffer.readUInt16LE(end + 10);
  let offset = buffer.readUInt32LE(end + 16);
  const files = new Map<string, string>();
  for (let index = 0; index < count; index++) {
    const method = buffer.readUInt16LE(offset + 10);
    const size = buffer.readUInt32LE(offset + 20);
    const nameLength = buffer.readUInt16LE(offset + 28);
    const extraLength = buffer.readUInt16LE(offset + 30);
    const commentLength = buffer.readUInt16LE(offset + 32);
    const local = buffer.readUInt32LE(offset + 42);
    const name = buffer.toString('utf-8', offset + 46, offset + 46 + nameLength);
    const start = local + 30 + buffer.readUInt16LE(local + 26) + buffer.readUInt16LE(local + 28);
    const data = buffer.subarray(start, start + size);
    files.set(name, (method === 8 ? inflateRawSync(data) : data).toString('utf-8'));
    offset += 46 + nameLength + extraLength + commentLength;
  }
  return files;
}

function sheetRows(xml: string) {
  return [...xml.matchAll(/<row r="\d+"[^>]*>(.*?)<\/row>/g)].map((row) => {
    const cells: Record<string, string> = {};
    for (const cell of row[1].matchAll(/<c r="([A-Z]+)\d+"[^>]*?(?:\/>|>(.*?)<\/c>)/g)) {
      const inner = cell[2] ?? '';
      const value = inner.match(/<v>(.*?)<\/v>/)?.[1] ?? inner.match(/<t[^>]*>(.*?)<\/t>/)?.[1] ?? '';
      cells[cell[1]] = value.replace(/&amp;/g, '&');
    }
    return cells;
  });
}

test('TRIP-03 card payments on a trip: Quick add "Assign to" > Trips switches the chips to trip categories and fits at 960x640; the cost dialog books a payment from an account; attach changes the category and detach asks for a general one; each payment counts once in Expenses and once in the trip; Budget and Summary fold trip categories under "Trips"; the trip filter, its chip and the search; the "Trips" Excel sheet; deleting the trip moves its payments to general categories (BBB-137, BBB-142, BBB-143)', async ({ app, page }) => {
  await startApp(page);
  await enableBudget(page);
  await goTo(page, 'Settings');
  await page.getByRole('checkbox', { name: /^Vehicles/ }).check();
  await setTripsModule(page, true);
  await invoke(page, 'create_asset', { input: { kind: 'vehicle', role: 'vehicle', name: 'Car A', purchase_date: null, purchase_price: null, currency: 'PLN', notes: '', property_type_id: null } });
  const pko = await invoke<number>(page, 'create_account', {
    input: { name: 'PKO', type: 'current', loan_direction: null, counterparty: null, due_date: null, currency: 'PLN', opening_balance: 500_000, opening_date: inDays(-60), notes: '' },
  });
  const all = await categories(page);
  const general = { food: categoryOf(all, 'Food', 'general'), transport: categoryOf(all, 'Transport', 'general'), entertainment: categoryOf(all, 'Entertainment', 'general'), other: categoryOf(all, 'Other', 'general') };
  const trip = { food: categoryOf(all, 'Food', 'trip'), transport: categoryOf(all, 'Transport', 'trip'), attractions: categoryOf(all, 'Attractions', 'trip') };
  const lisbon = await invoke<number>(page, 'create_trip', { input: { name: 'Lisbon Spring', destination: 'Lisbon', description: '', start_date: inDays(-2), end_date: inDays(3), people: 2 } });
  const krakow = await invoke<number>(page, 'create_trip', { input: { name: 'Krakow Weekend', destination: 'Krakow', description: '', start_date: inDays(-1), end_date: inDays(1), people: 1 } });
  const record = (description: string, amount: number, category: number, tripId: number | null = null) =>
    invoke<number>(page, 'create_transaction', {
      input: { kind: 'expense', date: today, description, account_id: pko, to_account_id: null, amount, amount_to: null, lines: [{ amount, category_id: category, asset_id: null, trip_id: tripId }] },
    });
  await record('Groceries', 5_000, general.food);
  await record('Museum tickets', 6_000, general.entertainment);
  await record('Airport taxi', 9_000, general.transport);
  await record('Obwarzanek', 4_000, trip.food, krakow);
  expect(await expenses(page)).toBe(24_000);

  await page.getByRole('navigation').getByRole('button', { name: /Add/ }).click();
  const dialog = quickAdd(page);
  await expect(dialog).toBeVisible();
  const assign = dialog.getByRole('combobox', { name: /^Assign to/ });
  await expect(assign.locator('option:checked')).toHaveText('None');
  await expect(assign.locator('optgroup')).toHaveCount(2);
  await expect(assign.locator('optgroup[label="Vehicles"] option')).toHaveText(['Car A']);
  expect((await assign.locator('optgroup[label="Trips"] option').allTextContents()).sort()).toEqual(['Krakow Weekend', 'Lisbon Spring']);
  expect(await offeredCategories(dialog)).toContain('Entertainment');
  await assign.selectOption({ label: 'Lisbon Spring' });
  await expect.poll(() => offeredCategories(dialog)).toEqual([...tripCategories].sort());
  await dialog.getByLabel('Amount').fill('120');
  const foodChip = dialog.locator('.chips .chip').filter({ hasText: /^Food$/ });
  if (await foodChip.count()) await foodChip.click();
  else await dialog.getByLabel('Other categories', { exact: true }).selectOption({ label: 'Food' });
  await dialog.getByLabel('Description').fill('Pastel de nata');
  await expectQuickAddFits(page, dialog);
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog).toBeHidden();
  expect(await storedLine(page, 'Pastel de nata')).toEqual({ amount: 12_000, category_id: trip.food, trip_id: lisbon });
  expect(await expenses(page)).toBe(36_000);
  expect(await getTrip(page, lisbon)).toMatchObject({ total: 12_000, linked_total: 12_000, outside_total: 0 });

  await goTo(page, 'Trips');
  await listRow(page, 'Lisbon Spring').getByRole('link', { name: 'Lisbon Spring', exact: true }).click();
  await expect(page.getByRole('heading', { level: 1, name: 'Lisbon Spring', exact: true })).toBeVisible();
  await expect(linkedRow(page, 'Pastel de nata').locator('td').nth(2)).toContainText('From an account');
  await expect(linkedRow(page, 'Pastel de nata').getByRole('button', { name: 'Detach: Pastel de nata', exact: true })).toBeVisible();
  await expectCards(page, 'PLN 120', 'PLN 60', 'PLN 20');

  await page.locator('.page-head').getByRole('button', { name: 'Add cost', exact: true }).click();
  const newCost = costDialog(page, 'New cost · Lisbon Spring');
  const fromAccount = newCost.getByRole('switch', { name: 'From an account' });
  await expect(fromAccount).toHaveAttribute('aria-checked', 'true');
  await expect(newCost.getByRole('combobox', { name: /^From account/ }).locator('option:checked')).toHaveText('PKO · PLN');
  await expect(newCost.locator('.fixed-currency')).toHaveText('PLN');
  await newCost.getByLabel('Description', { exact: true }).fill('Tram day pass');
  await chip(newCost, 'Transport').click();
  await newCost.getByLabel('Date', { exact: true }).fill(today);
  await amountBox(newCost).fill('30');
  await newCost.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(newCost).toHaveCount(0);
  expect(await storedLine(page, 'Tram day pass')).toEqual({ amount: 3_000, category_id: trip.transport, trip_id: lisbon });
  expect(await expenses(page)).toBe(39_000);

  await page.locator('.page-head').getByRole('button', { name: 'Add cost', exact: true }).click();
  await expect(fromAccount).toHaveAttribute('aria-checked', 'true');
  await fromAccount.click();
  await newCost.getByLabel('Description', { exact: true }).fill('Dinner paid by Friend');
  await chip(newCost, 'Food').click();
  await newCost.getByLabel('Date', { exact: true }).fill(today);
  await amountBox(newCost).fill('200');
  await newCost.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(newCost).toHaveCount(0);
  expect(await expenses(page)).toBe(39_000);
  expect(await getTrip(page, lisbon)).toMatchObject({ total: 35_000, linked_total: 15_000, outside_total: 20_000, linked_count: 2, outside_count: 1 });
  await expect(stat(page, 'Total').locator('strong')).toHaveText('PLN 350');
  await expect(stat(page, 'Total').locator('.small')).toHaveText('from accounts PLN 150 · outside accounts PLN 200');
  await expect(linkedRow(page, 'Tram day pass').locator('td').nth(2)).toContainText('From an account');
  await expect(linkedRow(page, 'Dinner paid by Friend').locator('td').nth(2)).toHaveText('Outside accounts');

  await page.getByRole('button', { name: 'Attach from transactions', exact: true }).click();
  const attach = page.getByRole('dialog', { name: 'Attach from transactions · Lisbon Spring', exact: true });
  await expect(attach).toBeVisible();
  await expect(attach.locator('.note')).toHaveText('The category changes to a trip category.');
  await expect(attach.locator('.list .name')).toHaveCount(3);
  expect((await attach.locator('.list .name').allTextContents()).sort()).toEqual(['Airport taxi', 'Groceries', 'Museum tickets']);
  const saveAttach = attach.getByRole('button', { name: /^Save \(\d+\)$/ });
  await expect(saveAttach).toHaveText('Save (0)');
  await expect(saveAttach).toBeDisabled();
  const museumCategory = attach.getByRole('combobox', { name: 'Trip category: Museum tickets', exact: true });
  const taxiCategory = attach.getByRole('combobox', { name: 'Trip category: Airport taxi', exact: true });
  await expect(museumCategory).toBeDisabled();
  await attach.getByRole('checkbox', { name: /Museum tickets/ }).check();
  await attach.getByRole('checkbox', { name: /Airport taxi/ }).check();
  await expect(saveAttach).toHaveText('Save (2)');
  await expect(taxiCategory).toHaveValue(String(trip.transport));
  await expect(museumCategory).toHaveValue('');
  await saveAttach.click();
  await expect(attach.getByRole('alert')).toHaveText('Choose a trip category.');
  await expect(museumCategory).toHaveAttribute('aria-invalid', 'true');
  expect(await storedLine(page, 'Airport taxi')).toEqual({ amount: 9_000, category_id: general.transport, trip_id: null });
  await museumCategory.selectOption({ label: 'Attractions' });
  await saveAttach.click();
  await expect(attach).toHaveCount(0);
  await expect(toast(page, 'Lines attached: 2')).toBeVisible();
  expect(await storedLine(page, 'Museum tickets')).toEqual({ amount: 6_000, category_id: trip.attractions, trip_id: lisbon });
  expect(await storedLine(page, 'Airport taxi')).toEqual({ amount: 9_000, category_id: trip.transport, trip_id: lisbon });
  expect(await storedLine(page, 'Groceries')).toEqual({ amount: 5_000, category_id: general.food, trip_id: null });
  expect(await expenses(page)).toBe(39_000);
  expect(await getTrip(page, lisbon)).toMatchObject({ total: 50_000, linked_total: 30_000, outside_total: 20_000, per_person: 25_000, per_day: 8_333 });
  await expect(stat(page, 'Total').locator('strong')).toHaveText('PLN 500');
  await expect(stat(page, 'Total').locator('.small')).toHaveText('from accounts PLN 300 · outside accounts PLN 200');
  await expect(stat(page, 'Per person').locator('strong')).toHaveText('PLN 250');
  await expect(stat(page, 'Per day').locator('strong')).toHaveText('PLN 83');
  await expect(costRows(page)).toHaveCount(5);

  expect(await categoryTotals(page, null)).toEqual([
    ['Food', 5_000],
    ['Trips', 34_000],
  ]);
  const tripsBudget = (await invoke<BudgetRow[]>(page, 'budget', { month: thisMonth })).filter((row) => row.actual !== 0 && ['trip', 'trip_group'].includes(row.scope));
  expect(tripsBudget.map(({ name, scope, actual }) => [name, scope, actual])).toEqual([['Trips', 'trip_group', 34_000]]);
  await goTo(page, 'Budget');
  const budgetRow = page.locator('section.card.table .grid:not(.head)').filter({ has: page.locator('strong', { hasText: /^Trips$/ }) });
  await expect(budgetRow.locator('.usage .num')).toHaveText('PLN 340');

  await goTo(page, 'Summary');
  await expect(summaryExpenses(page)).toHaveText('PLN 390');
  expect(await summaryCategories(page)).toEqual([
    ['Food', 'PLN 50'],
    ['Trips', 'PLN 340'],
  ]);
  await chooseAssignment(page, 'Summary filters', 'Only trips');
  await expect(activeFilters(page).getByRole('button', { name: 'Remove filter: Only trips', exact: true })).toBeVisible();
  await expect(summaryExpenses(page)).toHaveText('PLN 340');
  await expect.poll(() => summaryCategories(page)).toEqual([
    ['Attractions', 'PLN 60'],
    ['Food', 'PLN 160'],
    ['Transport', 'PLN 120'],
  ]);
  expect(await categoryTotals(page, 0)).toEqual([
    ['Attractions', 6_000],
    ['Food', 16_000],
    ['Transport', 12_000],
  ]);
  await chooseAssignment(page, 'Summary filters', 'Lisbon Spring');
  await expect(activeFilters(page).getByRole('button', { name: 'Remove filter: Trip: Lisbon Spring', exact: true })).toBeVisible();
  await expect(summaryExpenses(page)).toHaveText('PLN 300');
  await expect.poll(() => summaryCategories(page)).toEqual([
    ['Attractions', 'PLN 60'],
    ['Food', 'PLN 120'],
    ['Transport', 'PLN 120'],
  ]);
  expect(await categoryTotals(page, lisbon)).toEqual([
    ['Attractions', 6_000],
    ['Food', 12_000],
    ['Transport', 12_000],
  ]);
  await activeFilters(page).getByRole('button', { name: 'Clear filters' }).click();
  await expect(activeFilters(page)).toHaveCount(0);

  await goTo(page, 'Transactions');
  await expect.poll(() => monthRowTitles(page)).toEqual(['Airport taxi', 'Groceries', 'Museum tickets', 'Obwarzanek', 'Pastel de nata', 'Tram day pass']);
  await expect(page.locator('section.list .row').filter({ hasText: 'Pastel de nata' }).locator('.meta small').first()).toHaveText('Food · Lisbon Spring');
  await chooseAssignment(page, 'Transaction filters', 'Lisbon Spring');
  await expect(activeFilters(page).getByRole('button', { name: 'Remove filter: Trip: Lisbon Spring', exact: true })).toBeVisible();
  await expect.poll(() => monthRowTitles(page)).toEqual(['Airport taxi', 'Museum tickets', 'Pastel de nata', 'Tram day pass']);
  await expect(page.locator('section.list .totals')).toContainText('expenses −PLN 300.00');
  await chooseAssignment(page, 'Transaction filters', 'Only trips');
  await expect(activeFilters(page).getByRole('button', { name: 'Remove filter: Only trips', exact: true })).toBeVisible();
  await expect.poll(() => monthRowTitles(page)).toEqual(['Airport taxi', 'Museum tickets', 'Obwarzanek', 'Pastel de nata', 'Tram day pass']);
  await expect(page.locator('section.list .totals')).toContainText('expenses −PLN 340.00');
  await activeFilters(page).getByRole('button', { name: 'Clear filters' }).click();
  await expect(activeFilters(page)).toHaveCount(0);
  const search = page.getByRole('searchbox');
  await search.fill('Krakow');
  await expect.poll(() => monthRowTitles(page)).toEqual(['Obwarzanek']);
  await search.fill('Lisbon');
  await expect.poll(() => monthRowTitles(page)).toEqual(['Airport taxi', 'Museum tickets', 'Pastel de nata', 'Tram day pass']);
  await search.fill('');

  await goTo(page, 'Trips');
  await listRow(page, 'Lisbon Spring').getByRole('link', { name: 'Lisbon Spring', exact: true }).click();
  await page.getByRole('button', { name: 'Detach: Airport taxi', exact: true }).click();
  const detach = page.getByRole('dialog', { name: 'Detach from the trip · Airport taxi', exact: true });
  await expect(detach).toBeVisible();
  const detachCategory = detach.getByRole('combobox', { name: /^Category/ });
  await expect(detachCategory).toHaveValue(String(general.transport));
  expect(await detachCategory.locator('option').allTextContents()).not.toContain('Salary');
  await detach.getByRole('button', { name: 'Detach', exact: true }).click();
  await expect(detach).toHaveCount(0);
  await expect(toast(page, 'Detached: Airport taxi')).toBeVisible();
  expect(await storedLine(page, 'Airport taxi')).toEqual({ amount: 9_000, category_id: general.transport, trip_id: null });
  expect(await expenses(page)).toBe(39_000);
  expect(await getTrip(page, lisbon)).toMatchObject({ total: 41_000, linked_total: 21_000, outside_total: 20_000, per_person: 20_500, per_day: 6_833 });
  await expect(stat(page, 'Total').locator('strong')).toHaveText('PLN 410');
  await expect(costRows(page)).toHaveCount(4);

  mkdirSync(app.file('export'), { recursive: true });
  const file = app.file('export', 'trips.xlsx');
  const year = now.getFullYear();
  await invoke(page, 'export_analysis', { from: `${year}-01-01`, to: `${year}-12-31`, path: file, today });
  const parts = unzip(readFileSync(file));
  expect([...parts.get('xl/workbook.xml')!.matchAll(/<sheet name="([^"]+)"/g)].map((match) => match[1])).toEqual(['Summary', 'Transactions', 'Trips']);
  const tripRows = sheetRows(parts.get('xl/worksheets/sheet3.xml')!);
  expect([tripRows[0].A, tripRows[0].E, tripRows[0].H, tripRows[0].I]).toEqual(['Trip', 'Source', 'Amount (PLN)', 'Counted in expenses']);
  const lisbonCosts = tripRows
    .filter((row) => row.A === 'Lisbon Spring')
    .map((row) => [row.C, row.E, Number(row.F), row.G, Number(row.H), row.I])
    .sort((a, b) => String(a[0]).localeCompare(String(b[0])));
  expect(lisbonCosts).toEqual([
    ['Dinner paid by Friend', 'Outside accounts', 200, 'PLN', 200, 'no'],
    ['Museum tickets', 'From an account', 60, 'PLN', 60, 'yes'],
    ['Pastel de nata', 'From an account', 120, 'PLN', 120, 'yes'],
    ['Tram day pass', 'From an account', 30, 'PLN', 30, 'yes'],
  ]);
  const lisbonTotal = tripRows.find((row) => row.A === 'Total: Lisbon Spring')!;
  expect(Math.round(Number(lisbonTotal.H) * 100)).toBe((await getTrip(page, lisbon)).total);
  const krakowTotal = tripRows.find((row) => row.A === 'Total: Krakow Weekend')!;
  expect(Math.round(Number(krakowTotal.H) * 100)).toBe((await getTrip(page, krakow)).total);
  const transactionsSheet = parts.get('xl/worksheets/sheet2.xml')!;
  expect(transactionsSheet).toMatch(/<t xml:space="preserve">Trip<\/t>/);
  const pastel = [...transactionsSheet.matchAll(/<row r="\d+"[^>]*>(.*?)<\/row>/g)].map((match) => match[1]).find((row) => row.includes('>Pastel de nata<'))!;
  expect(pastel).toContain('>Lisbon Spring<');

  await page.getByRole('button', { name: 'Delete: Lisbon Spring', exact: true }).click();
  await acceptConfirm(page, {
    title: 'Delete the trip Lisbon Spring?',
    message: '1 cost outside the accounts will be deleted. 3 payments from accounts stay in Transactions with a general category.',
    button: 'Delete',
  });
  await expect(page).toHaveURL(/\/trips$/);
  await expect(toast(page, 'Deleted the trip Lisbon Spring.')).toBeVisible();
  expect(await storedLine(page, 'Pastel de nata')).toEqual({ amount: 12_000, category_id: general.food, trip_id: null });
  expect(await storedLine(page, 'Tram day pass')).toEqual({ amount: 3_000, category_id: general.transport, trip_id: null });
  expect(await storedLine(page, 'Museum tickets')).toEqual({ amount: 6_000, category_id: general.other, trip_id: null });
  expect(await storedLine(page, 'Obwarzanek')).toEqual({ amount: 4_000, category_id: trip.food, trip_id: krakow });
  expect(await expenses(page)).toBe(39_000);
  await expect(kpi(page, 'Expenses')).toContainText('PLN 390');
});

interface Settlement {
  balances: { participant_id: number; paid: number; share: number; balance: number }[];
  transfers: { from: number; to: number; amount: number }[];
  repayments: { from_participant: number; to_participant: number; date: string; amount: number; currency: string; account_name: string | null }[];
}

interface TripWithSettlement {
  total: number;
  per_person: number;
  participants: { id: number; name: string; is_me: boolean }[];
  settlement: Settlement | null;
}

interface Comparison {
  trips: { id: number; name: string; per_person: number; per_person_day: number | null; ended: boolean }[];
  lowest_per_person: number | null;
  lowest_per_person_day: number | null;
}

async function settlementOf(page: Page, id: number) {
  const trip = await invoke<TripWithSettlement>(page, 'get_trip', { id });
  const name = (participant: number) => trip.participants.find((person) => person.id === participant)!.name;
  const settlement = trip.settlement!;
  return {
    total: trip.total,
    perPerson: trip.per_person,
    balances: settlement.balances.map((row) => [name(row.participant_id), row.paid, row.share, row.balance]).sort((a, b) => String(a[0]).localeCompare(String(b[0]))),
    transfers: settlement.transfers.map((row) => [name(row.from), name(row.to), row.amount]),
    repayments: settlement.repayments.map((row) => [name(row.from_participant), name(row.to_participant), row.date, row.amount, row.currency, row.account_name]),
  };
}

async function balanceCards(page: Page) {
  const cards = await page.locator('#trip-settlement .balance').evaluateAll((elements) =>
    elements.map((element) => [...element.children].map((child) => child.textContent!.replace(/\s+/g, ' ').trim())),
  );
  return cards.sort((a, b) => a[0].localeCompare(b[0]));
}

async function monthFigures(page: Page, month: string) {
  const summary = await invoke<{ income: number; operating_expenses: number; capital_expenses: number; funds: number }>(page, 'month_summary', { month });
  const tripsRow = (await invoke<BudgetRow[]>(page, 'budget', { month })).find((row) => row.scope === 'trip_group');
  return { income: summary.income, expenses: summary.operating_expenses + summary.capital_expenses, trips: tripsRow?.actual ?? 0, funds: summary.funds };
}

test('TRIP-04 settlement for three named people with an outside cost split by amounts: balances, shares and the transfers to pay back; a partial repayment booked to an account lowers Expenses and the "Trips" budget row in the purchase month, keeps Income, the trip total and the per person cost, and leaves the rest open; the repayment and the split cost dialog fit at 960x640 (BBB-140)', async ({ page }) => {
  await startApp(page);
  await setTripsModule(page, true);
  const pko = await invoke<number>(page, 'create_account', {
    input: { name: 'PKO', type: 'current', loan_direction: null, counterparty: null, due_date: null, currency: 'PLN', opening_balance: 1_000_000, opening_date: inDays(-90), notes: '' },
  });
  const all = await categories(page);
  const accommodation = categoryOf(all, 'Accommodation', 'trip');
  const food = categoryOf(all, 'Food', 'trip');
  const start = firstOfMonth(1);
  const purchaseMonth = start.slice(0, 7);
  const end = `${purchaseMonth}-05`;

  await goTo(page, 'Trips');
  await page.locator('.page-head').getByRole('button', { name: 'New trip', exact: true }).click();
  const tripDialog = page.getByRole('dialog', { name: 'New trip', exact: true });
  await tripDialog.getByLabel('Name', { exact: true }).fill('Porto Days');
  await tripDialog.getByLabel('From', { exact: true }).fill(start);
  await tripDialog.getByLabel('To', { exact: true }).fill(end);
  const names = tripDialog.getByRole('group', { name: 'Names', exact: true });
  const nameField = names.getByRole('textbox', { name: "Person's name", exact: true });
  await nameField.fill('Alex');
  await nameField.press('Enter');
  await nameField.fill('Sam');
  await names.getByRole('button', { name: 'Add', exact: true }).click();
  await expect(names.locator('.chip')).toHaveText(['Me', 'Alex', 'Sam']);
  await expect(tripDialog.getByLabel('People', { exact: true })).toBeDisabled();
  await expect(tripDialog.getByLabel('People', { exact: true })).toHaveValue('3');
  await tripDialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(tripDialog).toHaveCount(0);
  const porto = await tripId(page);
  const people = (await invoke<TripWithSettlement>(page, 'get_trip', { id: porto })).participants;
  expect(people.map(({ name, is_me }) => [name, is_me])).toEqual([
    ['Me', true],
    ['Alex', false],
    ['Sam', false],
  ]);
  const person = (name: string) => people.find((row) => row.name === name)!.id;

  await invoke(page, 'create_transaction', {
    input: { kind: 'expense', date: start, description: 'Hotel Ribeira', account_id: pko, to_account_id: null, amount: 90_000, amount_to: null, lines: [{ amount: 90_000, category_id: accommodation, asset_id: null, trip_id: porto }] },
  });
  await invoke(page, 'create_trip_cost', {
    input: { trip_id: porto, date: start, description: 'Dinner by the river', category_id: food, amount: 15_000, currency: 'PLN', paid_by: person('Sam'), split: null },
  });

  await page.getByRole('link', { name: 'Back to trips', exact: true }).click();
  await listRow(page, 'Porto Days').getByRole('link', { name: 'Porto Days', exact: true }).click();
  await expect(page.getByRole('heading', { level: 1, name: 'Porto Days', exact: true })).toBeVisible();
  await expect(costRows(page)).toHaveCount(2);
  await page.locator('.page-head').getByRole('button', { name: 'Add cost', exact: true }).click();
  const newCost = costDialog(page, 'New cost · Porto Days');
  await newCost.getByRole('switch', { name: 'From an account' }).click();
  await expect(newCost.getByRole('switch', { name: 'From an account' })).toHaveAttribute('aria-checked', 'false');
  const payer = newCost.getByRole('combobox', { name: /^Paid by/ });
  await expect(payer.locator('option')).toHaveText(['Me', 'Alex', 'Sam']);
  await payer.selectOption({ label: 'Alex' });
  await newCost.getByLabel('Description', { exact: true }).fill('Boat tour');
  await chip(newCost, 'Attractions').click();
  await newCost.getByLabel('Date', { exact: true }).fill(start);
  await amountBox(newCost).fill('300');
  const splitToggle = newCost.getByRole('button', { name: /^Split between/ });
  await expect(splitToggle).toHaveText(/^Split between: everyone \(3\)/);
  await expect(splitToggle).toHaveAttribute('aria-expanded', 'false');
  await splitToggle.click();
  await newCost.getByRole('group', { name: 'Split', exact: true }).getByRole('button', { name: 'Amounts', exact: true }).click();
  await newCost.getByRole('textbox', { name: 'Amount: Me', exact: true }).fill('100');
  await newCost.getByRole('textbox', { name: 'Amount: Alex', exact: true }).fill('50');
  await newCost.getByRole('textbox', { name: 'Amount: Sam', exact: true }).fill('150');
  await expect(newCost.locator('.split .sum')).toHaveText(/^Total 300[.,]00 of 300[.,]00 PLN$/);
  await expect(splitToggle).toHaveText(/^Split between: 3 people/);
  await expectCostDialogFits(page, newCost, false);
  await newCost.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(newCost).toHaveCount(0);

  const opening = await settlementOf(page, porto);
  expect(opening).toEqual({
    total: 135_000,
    perPerson: 45_000,
    balances: [
      ['Alex', 30_000, 40_000, -10_000],
      ['Me', 90_000, 45_000, 45_000],
      ['Sam', 15_000, 50_000, -35_000],
    ],
    transfers: [
      ['Sam', 'Me', 35_000],
      ['Alex', 'Me', 10_000],
    ],
    repayments: [],
  });
  await page.setViewportSize({ width: 1280, height: 650 });
  await expect(linkedRow(page, 'Boat tour')).toContainText('Alex');
  await expect(linkedRow(page, 'Boat tour')).toContainText('amounts');

  const settlementToggle = page.getByRole('button', { name: /^Settlement/ });
  await expect(settlementToggle).toHaveAttribute('aria-expanded', 'false');
  await expect(settlementToggle).toContainText('3 people');
  await settlementToggle.click();
  await expect.poll(() => balanceCards(page)).toEqual([
    ['Alex', '−PLN 100', 'share PLN 400 · paid PLN 300'],
    ['Me', '+PLN 450', 'share PLN 450 · paid PLN 900'],
    ['Sam', '−PLN 350', 'share PLN 500 · paid PLN 150'],
  ]);
  const settlement = page.locator('#trip-settlement');
  await expect(settlement.getByRole('heading', { name: 'To pay back', exact: true })).toBeVisible();
  const transfers = settlement.locator('ul.list').first().locator('li');
  await expect(transfers).toHaveCount(2);
  await expect(transfers.nth(0)).toContainText('Sam → Me');
  await expect(transfers.nth(0)).toContainText('PLN 350');
  await expect(transfers.nth(1)).toContainText('Alex → Me');
  await expect(transfers.nth(1)).toContainText('PLN 100');

  const before = { purchase: await monthFigures(page, purchaseMonth), current: await monthFigures(page, thisMonth) };
  expect(before.purchase.trips).toBe(90_000);

  await settlement.getByRole('button', { name: 'Record repayment: Sam → Me', exact: true }).click();
  const repayment = page.getByRole('dialog', { name: 'Repayment · Porto Days', exact: true });
  await expect(repayment).toBeVisible();
  await expect(repayment.getByRole('combobox', { name: /^Paid back by/ }).locator('option:checked')).toHaveText('Sam');
  await expect(repayment.getByRole('combobox', { name: /^To/ }).locator('option:checked')).toHaveText('Me');
  await expect(repayment.getByLabel('Date', { exact: true })).toHaveValue(today);
  const repaid = repayment.getByRole('textbox', { name: 'Amount', exact: true });
  await expect(repaid).toBeFocused();
  await expect(repaid).toHaveValue(/^350[.,]00$/);
  await expect(repayment.getByRole('combobox', { name: 'Currency', exact: true })).toHaveValue('PLN');
  await expect(repayment.locator('.of')).toHaveText('of PLN 350.00');
  const toAccount = repayment.getByRole('switch', { name: 'To an account' });
  await expect(toAccount).toHaveAttribute('aria-checked', 'false');
  await toAccount.click();
  await expect(toAccount).toHaveAttribute('aria-checked', 'true');
  await expect(repayment.getByRole('combobox', { name: /^Account/ }).locator('option:checked')).toHaveText('PKO · PLN');
  await repaid.fill('200');
  for (const size of fitSizes) {
    await page.setViewportSize(size);
    await expect
      .poll(() => repayment.evaluate((element) => element.scrollHeight - element.clientHeight), { message: `the repayment dialog scrolls at ${size.width}x${size.height}` })
      .toBeLessThanOrEqual(0);
    await expect(repayment).toBeInViewport({ ratio: 1 });
    await expect(repayment.getByRole('button', { name: 'Save', exact: true })).toBeInViewport({ ratio: 1 });
  }
  await repayment.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(repayment).toHaveCount(0);
  await expect(toast(page, 'Repayment saved.')).toBeVisible();

  expect(await settlementOf(page, porto)).toEqual({
    total: 135_000,
    perPerson: 45_000,
    balances: [
      ['Alex', 30_000, 40_000, -10_000],
      ['Me', 90_000, 45_000, 25_000],
      ['Sam', 15_000, 50_000, -15_000],
    ],
    transfers: [
      ['Sam', 'Me', 15_000],
      ['Alex', 'Me', 10_000],
    ],
    repayments: [['Sam', 'Me', today, 20_000, 'PLN', 'PKO']],
  });
  await expect(stat(page, 'Total').locator('strong')).toHaveText('PLN 1,350');
  await expect(stat(page, 'Per person').locator('strong')).toHaveText('PLN 450');
  await expect.poll(() => balanceCards(page)).toEqual([
    ['Alex', '−PLN 100', 'share PLN 400 · paid PLN 300'],
    ['Me', '+PLN 250', 'share PLN 450 · paid PLN 900'],
    ['Sam', '−PLN 150', 'share PLN 500 · paid PLN 150'],
  ]);
  await expect(transfers.nth(0)).toContainText('Sam → Me');
  await expect(transfers.nth(0)).toContainText('PLN 150');
  await expect(settlement.getByRole('heading', { name: 'Repayments', exact: true })).toBeVisible();
  const recorded = settlement.locator('ul.list').nth(1).locator('li');
  await expect(recorded).toHaveCount(1);
  await expect(recorded).toContainText(`${dateLabel(today)} · Sam → Me`);
  await expect(recorded.locator('.tag')).toHaveText('PKO');
  await expect(recorded).toContainText('PLN 200.00');

  const after = { purchase: await monthFigures(page, purchaseMonth), current: await monthFigures(page, thisMonth) };
  expect(after.purchase).toEqual({ ...before.purchase, expenses: before.purchase.expenses - 20_000, trips: 70_000 });
  expect(after.current).toEqual({ ...before.current, funds: before.current.funds + 20_000 });
});

async function createEndedTrip(page: Page, name: string, from: number, days: number, people: number, cost: number, category: number) {
  const id = await invoke<number>(page, 'create_trip', { input: { name, destination: '', description: '', start_date: inDays(from), end_date: inDays(from + days - 1), people } });
  await invoke(page, 'create_trip_cost', { input: { trip_id: id, date: inDays(from), description: `${name} costs`, category_id: category, amount: cost, currency: 'PLN', paid_by: null, split: null } });
  return id;
}

async function markedTrips(page: Page, row: 'Per person' | 'Per person per day') {
  return page.locator('table.cmp').evaluate((table, label) => {
    const names = [...table.querySelectorAll('thead th a')].map((link) => link.textContent!.trim());
    const line = [...table.querySelectorAll('tbody tr')].find((tr) => tr.querySelector('th')?.textContent?.trim() === label)!;
    return [...line.querySelectorAll('td')].flatMap((cell, index) => (cell.classList.contains('best') ? [names[index]] : []));
  }, row);
}

async function compareRow(page: Page, label: string) {
  return page.locator('table.cmp').evaluate((table, text) => {
    const line = [...table.querySelectorAll('tbody tr')].find((tr) => tr.querySelector('th')?.textContent?.trim() === text)!;
    return [...line.querySelectorAll('td')].map((cell) => {
      const copy = cell.cloneNode(true) as HTMLElement;
      copy.querySelectorAll('.visually-hidden').forEach((hidden) => hidden.remove());
      return copy.textContent!.replace(/\s+/g, ' ').trim();
    });
  }, label);
}

async function pickTrips(page: Page, names: string[], expected: number) {
  const picker = page.getByRole('dialog', { name: 'Compare', exact: true });
  await expect(picker).toBeVisible();
  for (const name of names) await picker.getByRole('checkbox', { name: new RegExp(`^${name}`) }).check();
  await expect(picker.locator('.count')).toHaveText(`Selected: ${expected} of 5`);
  await picker.getByRole('button', { name: 'Compare', exact: true }).click();
  await expect(picker).toHaveCount(0);
}

test('TRIP-05 comparison of 2 and 5 trips: the picker, the columns and rows, the lowest per person and per person per day marked only among ended trips and never on a future trip, no sideways scroll at 960x640 (BBB-141)', async ({ page }) => {
  await startApp(page);
  await setTripsModule(page, true);
  const food = categoryOf(await categories(page), 'Food', 'trip');
  const gdansk = await createEndedTrip(page, 'Gdansk Weekend', -60, 3, 2, 60_000, food);
  const rome = await createEndedTrip(page, 'Rome Autumn', -40, 4, 2, 120_000, food);
  const vienna = await createEndedTrip(page, 'Vienna Week', -30, 5, 1, 45_000, food);
  const riga = await createEndedTrip(page, 'Riga Spring', -20, 2, 3, 150_000, food);
  const oslo = await invoke<number>(page, 'create_trip', { input: { name: 'Oslo Future', destination: '', description: '', start_date: inDays(10), end_date: inDays(12), people: 4 } });
  await invoke(page, 'create_trip_cost', { input: { trip_id: oslo, date: today, description: 'Oslo deposit', category_id: food, amount: 10_000, currency: 'PLN', paid_by: null, split: null } });

  await page.setViewportSize({ width: 960, height: 640 });
  await goTo(page, 'Trips');
  await page.locator('.page-head').getByRole('button', { name: 'Compare', exact: true }).click();
  const picker = page.getByRole('dialog', { name: 'Compare', exact: true });
  await expect(picker.locator('.count')).toHaveText('Selected: 0 of 5');
  await expect(picker.getByRole('button', { name: 'Compare', exact: true })).toBeDisabled();
  await pickTrips(page, ['Gdansk Weekend', 'Oslo Future'], 2);
  await expect(page).toHaveURL(/\/trips\/compare\?ids=[\d,]+$/);
  await expect(page.getByRole('heading', { level: 1, name: 'Comparison', exact: true })).toBeVisible();
  expect((await page.locator('table.cmp thead th a').allTextContents()).sort()).toEqual(['Gdansk Weekend', 'Oslo Future']);
  await expect(page.locator('table.cmp thead th').filter({ hasText: 'Oslo Future' })).toContainText('in 10 days');
  await expect(page.locator('table.cmp thead th').filter({ hasText: 'Gdansk Weekend' })).not.toContainText('days');
  expect(await markedTrips(page, 'Per person')).toEqual([]);
  expect(await markedTrips(page, 'Per person per day')).toEqual([]);
  await expect(page.getByRole('button', { name: 'Remove from comparison: Oslo Future', exact: true })).toBeDisabled();

  await page.getByRole('button', { name: '+ Add trip', exact: true }).click();
  await pickTrips(page, ['Rome Autumn', 'Vienna Week', 'Riga Spring'], 5);
  await expect(page.locator('table.cmp thead th a')).toHaveCount(5);
  await expect(page.getByRole('button', { name: '+ Add trip', exact: true })).toHaveCount(0);
  const order = await page.locator('table.cmp thead th a').allTextContents();
  const column = (row: string[]) => Object.fromEntries(order.map((name, index) => [name.trim(), row[index]]));
  expect(column(await compareRow(page, 'Days'))).toEqual({ 'Gdansk Weekend': '3', 'Oslo Future': '3', 'Rome Autumn': '4', 'Vienna Week': '5', 'Riga Spring': '2' });
  expect(column(await compareRow(page, 'Per person'))).toEqual({
    'Gdansk Weekend': 'PLN 300',
    'Oslo Future': 'PLN 25',
    'Rome Autumn': 'PLN 600',
    'Vienna Week': 'PLN 450',
    'Riga Spring': 'PLN 500',
  });
  expect(column(await compareRow(page, 'Per person per day'))).toEqual({
    'Gdansk Weekend': 'PLN 100',
    'Oslo Future': 'PLN 8',
    'Rome Autumn': 'PLN 150',
    'Vienna Week': 'PLN 90',
    'Riga Spring': 'PLN 250',
  });
  expect(await markedTrips(page, 'Per person')).toEqual(['Gdansk Weekend']);
  expect(await markedTrips(page, 'Per person per day')).toEqual(['Vienna Week']);
  await expect(page.locator('table.cmp td.best .visually-hidden')).toHaveText(['(lowest)', '(lowest)']);
  const comparison = await invoke<Comparison>(page, 'compare_trips', { ids: [gdansk, oslo, rome, vienna, riga], today });
  expect([comparison.lowest_per_person, comparison.lowest_per_person_day]).toEqual([gdansk, vienna]);
  expect(comparison.trips.find((trip) => trip.id === oslo)).toMatchObject({ ended: false, per_person: 2_500 });
  await expect
    .poll(() => page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth), { message: 'the comparison scrolls sideways at 960x640' })
    .toBeLessThanOrEqual(0);
  await expect
    .poll(() => page.locator('.table-card').evaluate((card) => card.scrollWidth - card.clientWidth), { message: 'the comparison table scrolls sideways at 960x640' })
    .toBeLessThanOrEqual(0);
});

function costLine(dialog: Locator, index: number) {
  return dialog.locator('.cost-line').nth(index);
}

async function fillCostLine(dialog: Locator, index: number, category: string, amount?: string) {
  const select = dialog.getByRole('combobox', { name: `Line ${index + 1} category`, exact: true });
  await select.selectOption({ label: category });
  await expect(select.locator('option:checked')).toHaveText(category);
  if (amount !== undefined) await dialog.getByRole('textbox', { name: `Line ${index + 1} amount`, exact: true }).fill(amount);
}

test('TRIP-06 a trip cost split into lines: an outside cost in 3 lines, one with a category from the line "+", is one row "3 lines" with the right category totals and settlement; a cost from an account in 2 lines with shares by amounts is one transaction with 2 lines, the account balance and the per person totals are right (BBB-178)', async ({ page }) => {
  await startApp(page);
  await setTripsModule(page, true);
  const pko = await invoke<number>(page, 'create_account', {
    input: { name: 'PKO', type: 'current', loan_direction: null, counterparty: null, due_date: null, currency: 'PLN', opening_balance: 1_000_000, opening_date: inDays(-90), notes: '' },
  });

  await goTo(page, 'Trips');
  await page.locator('.page-head').getByRole('button', { name: 'New trip', exact: true }).click();
  const tripDialog = page.getByRole('dialog', { name: 'New trip', exact: true });
  await tripDialog.getByLabel('Name', { exact: true }).fill('Lisbon Week');
  await tripDialog.getByLabel('From', { exact: true }).fill(today);
  await tripDialog.getByLabel('To', { exact: true }).fill(inDays(4));
  const names = tripDialog.getByRole('group', { name: 'Names', exact: true });
  const nameField = names.getByRole('textbox', { name: "Person's name", exact: true });
  await nameField.fill('Alex');
  await names.getByRole('button', { name: 'Add', exact: true }).click();
  await nameField.fill('Sam');
  await names.getByRole('button', { name: 'Add', exact: true }).click();
  await expect(names.locator('.chip')).toHaveText(['Me', 'Alex', 'Sam']);
  await tripDialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(tripDialog).toHaveCount(0);
  const lisbon = await tripId(page);

  await page.locator('.page-head').getByRole('button', { name: 'Add cost', exact: true }).click();
  const outside = costDialog(page, 'New cost · Lisbon Week');
  await outside.getByRole('switch', { name: 'From an account' }).click();
  await expect(outside.getByRole('switch', { name: 'From an account' })).toHaveAttribute('aria-checked', 'false');
  await outside.getByRole('combobox', { name: /^Paid by/ }).selectOption({ label: 'Alex' });
  await outside.getByLabel('Description', { exact: true }).fill('Guesthouse and meals');
  await outside.getByLabel('Date', { exact: true }).fill(today);
  await amountBox(outside).fill('600');
  await outside.getByRole('button', { name: 'Split into lines', exact: true }).click();
  await expect(outside.getByRole('textbox', { name: 'Line 1 amount', exact: true })).toHaveValue('600.00');
  await fillCostLine(outside, 0, 'Accommodation', '300');
  await fillCostLine(outside, 1, 'Food', '180');
  await expect(outside.getByText(/^Left to assign: 120\.00$/)).toBeVisible();
  await outside.getByRole('button', { name: '+ Add line', exact: true }).click();
  await expect(outside.getByRole('textbox', { name: 'Line 3 amount', exact: true })).toHaveValue('120.00');
  await costLine(outside, 2).getByRole('button', { name: 'New category', exact: true }).click();
  await costLine(outside, 2).getByRole('textbox', { name: 'New category', exact: true }).fill('Souvenirs');
  await costLine(outside, 2).getByRole('button', { name: 'Add', exact: true }).click();
  await expect(outside.getByRole('combobox', { name: 'Line 3 category', exact: true }).locator('option:checked')).toHaveText('Souvenirs');
  await expect(outside.getByText(/^Left to assign: 0\.00$/)).toBeVisible();
  await outside.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(outside).toHaveCount(0);

  await expect(costRows(page)).toHaveCount(1);
  const outsideRow = costRows(page).nth(0);
  await expect(outsideRow.getByRole('button', { name: 'Edit: Guesthouse and meals', exact: true })).toBeVisible();
  await expect(outsideRow.locator('td').nth(1).locator('.small')).toHaveText('3 lines');
  await expect(outsideRow.locator('td').nth(1).locator('.small')).toHaveAttribute('title', 'Accommodation, Food, Souvenirs');
  await expect(outsideRow.locator('td').nth(2)).toHaveText('Outside accounts');
  const afterOutside = await invoke<{ total: number; per_person: number; categories: { name: string | null; amount: number }[] }>(page, 'get_trip', { id: lisbon });
  expect(afterOutside.total).toBe(60_000);
  expect(afterOutside.per_person).toBe(20_000);
  expect(afterOutside.categories.map(({ name, amount }) => [name, amount]).sort()).toEqual([
    ['Accommodation', 30_000],
    ['Food', 18_000],
    ['Souvenirs', 12_000],
  ]);
  const firstSettlement = await settlementOf(page, lisbon);
  expect(firstSettlement.balances).toEqual([
    ['Alex', 60_000, 20_000, 40_000],
    ['Me', 0, 20_000, -20_000],
    ['Sam', 0, 20_000, -20_000],
  ]);
  expect(firstSettlement.transfers.map(([from, to, amount]) => `${from}>${to}:${amount}`).sort()).toEqual(['Me>Alex:20000', 'Sam>Alex:20000']);

  await page.locator('.page-head').getByRole('button', { name: 'Add cost', exact: true }).click();
  const fromAccount = costDialog(page, 'New cost · Lisbon Week');
  await expect(fromAccount.getByRole('switch', { name: 'From an account' })).toHaveAttribute('aria-checked', 'true');
  await fromAccount.getByLabel('Description', { exact: true }).fill('Car rental and fuel');
  await fromAccount.getByLabel('Date', { exact: true }).fill(today);
  await amountBox(fromAccount).fill('250');
  await fromAccount.getByRole('button', { name: 'Split into lines', exact: true }).click();
  await fillCostLine(fromAccount, 0, 'Transport', '200');
  await fillCostLine(fromAccount, 1, 'Other', '50');
  await expect(fromAccount.getByText(/^Left to assign: 0\.00$/)).toBeVisible();
  await fromAccount.getByRole('button', { name: /^Split between/ }).click();
  await fromAccount.getByRole('group', { name: 'Split', exact: true }).getByRole('button', { name: 'Amounts', exact: true }).click();
  await fromAccount.getByRole('textbox', { name: 'Amount: Me', exact: true }).fill('150');
  await fromAccount.getByRole('textbox', { name: 'Amount: Alex', exact: true }).fill('50');
  await fromAccount.getByRole('textbox', { name: 'Amount: Sam', exact: true }).fill('50');
  await fromAccount.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(fromAccount).toHaveCount(0);

  await expect(costRows(page)).toHaveCount(3);
  const transactions = (await invoke<(StoredTransaction & { amount: number })[]>(page, 'list_transactions', { month: thisMonth })).filter((t) => t.description === 'Car rental and fuel');
  expect(transactions).toHaveLength(1);
  expect(transactions[0].amount).toBe(25_000);
  const all = await categories(page);
  expect(transactions[0].lines.map(({ amount, category_id, trip_id }) => [amount, category_id, trip_id]).sort()).toEqual(
    [
      [20_000, categoryOf(all, 'Transport', 'trip'), lisbon],
      [5_000, categoryOf(all, 'Other', 'trip'), lisbon],
    ].sort(),
  );
  const accounts = await invoke<{ id: number; current_balance: number }[]>(page, 'list_accounts', { month: thisMonth });
  expect(accounts.find((account) => account.id === pko)!.current_balance).toBe(1_000_000 - 25_000);
  const afterAccount = await invoke<{ total: number; categories: { name: string | null; amount: number }[] }>(page, 'get_trip', { id: lisbon });
  expect(afterAccount.total).toBe(85_000);
  expect(afterAccount.categories.map(({ name, amount }) => [name, amount]).sort()).toEqual([
    ['Accommodation', 30_000],
    ['Food', 18_000],
    ['Other', 5_000],
    ['Souvenirs', 12_000],
    ['Transport', 20_000],
  ]);
  expect((await settlementOf(page, lisbon)).balances).toEqual([
    ['Alex', 60_000, 25_000, 35_000],
    ['Me', 25_000, 35_000, -10_000],
    ['Sam', 0, 25_000, -25_000],
  ]);
});
