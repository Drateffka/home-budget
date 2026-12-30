import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { inflateRawSync } from 'node:zlib';
import type { Locator, Page } from '@playwright/test';
import { test, expect } from './fixtures';
import { chooseBankFiles, choosePeriod, closeFilters, goTo, isoDate, monthInText, openBankImport, openFilters, openFinanceSection, openFinanceSettings, quickAdd, skipOnboarding, startApp, startWithAccount } from './helpers';

type Invoke = { __TAURI_INTERNALS__: { invoke: (cmd: string, args: unknown) => Promise<unknown> } };

interface StoredLine {
  amount: number;
  category_id: number | null;
  asset_id: number | null;
  fuel_litres?: number | null;
  odometer_km?: number | null;
  full_tank?: boolean;
}

interface StoredTransaction {
  kind: string;
  description: string;
  lines: StoredLine[];
}

interface LineSpec {
  amount: number;
  category: number;
  asset?: number | null;
  litres?: number;
  odometer?: number;
  full?: boolean;
}

const now = new Date();
const year = now.getFullYear();
const monthIndex = now.getMonth();
const today = isoDate(now);
const thisMonth = today.slice(0, 7);
const fitSizes = [
  { width: 1280, height: 650 },
  { width: 960, height: 640 },
];
const ersteNumber = '40109000000000000000000001';

function day(monthOffset: number, dayOfMonth: number) {
  return isoDate(new Date(year, monthIndex + monthOffset, dayOfMonth));
}

function inDays(days: number) {
  return isoDate(new Date(year, monthIndex, now.getDate() + days));
}

function dateLabel(date: string) {
  return `${date.slice(8, 10)}/${date.slice(5, 7)}/${date.slice(0, 4)}`;
}

function invoke<T>(page: Page, command: string, args: Record<string, unknown> = {}): Promise<T> {
  return page.evaluate(({ command, args }) => (window as unknown as Invoke).__TAURI_INTERNALS__.invoke(command, args), { command, args }) as Promise<T>;
}

async function setModule(page: Page, name: 'Vehicles' | 'Properties') {
  await goTo(page, 'Settings');
  const toggle = page.getByRole('checkbox', { name: new RegExp(`^${name}`) });
  await toggle.check();
  await expect(toggle).toBeChecked();
}

async function accountId(page: Page, name: string) {
  const accounts = await invoke<{ id: number; name: string }[]>(page, 'list_accounts', { month: thisMonth });
  return accounts.find((account) => account.name === name)!.id;
}

async function categoryId(page: Page, name: string, scope: 'general' | 'vehicle' = 'general', kind: 'expense' | 'income' = 'expense') {
  const categories = await invoke<{ id: number; name: string; kind: string; scope: string }[]>(page, 'list_categories');
  const found = categories.find((category) => category.name === name && category.kind === kind && category.scope === scope);
  if (!found) throw new Error(`No ${scope} ${kind} category ${name}`);
  return found.id;
}

async function propertyCategories(page: Page) {
  const categories = await invoke<{ id: number; kind: string; scope: string; expense_class: string | null }[]>(page, 'list_categories');
  return categories.filter((category) => category.scope === 'property' && category.kind === 'expense' && category.expense_class === 'operating').map((category) => category.id);
}

function createAsset(page: Page, name: string, kind: 'vehicle' | 'real_estate' = 'vehicle') {
  return invoke<number>(page, 'create_asset', {
    input: { kind, role: kind === 'vehicle' ? 'vehicle' : 'rental', name, purchase_date: null, purchase_price: null, currency: 'PLN', notes: '', property_type_id: null },
  });
}

function record(page: Page, kind: 'income' | 'expense', account: number, date: string, description: string, lines: LineSpec[]) {
  return invoke<number>(page, 'create_transaction', {
    input: {
      kind,
      date,
      description,
      account_id: account,
      to_account_id: null,
      amount: lines.reduce((sum, line) => sum + line.amount, 0),
      amount_to: null,
      lines: lines.map((line) => ({
        amount: line.amount,
        category_id: line.category,
        asset_id: line.asset ?? null,
        fuel_litres: line.litres ?? null,
        odometer_km: line.odometer ?? null,
        full_tank: line.full ?? false,
      })),
    },
  });
}

function saveReminder(page: Page, asset: number, kind: string, title: string, dueDate: string) {
  return invoke<number>(page, 'save_vehicle_reminder', {
    id: null,
    input: { asset_id: asset, kind, title, due_date: dueDate, due_odometer_km: null, repeat_months: null, repeat_km: null, notes: '' },
  });
}

function savedTransactions(page: Page, month = thisMonth) {
  return invoke<StoredTransaction[]>(page, 'list_transactions', { month });
}

function vehiclesLink(page: Page) {
  return page.getByRole('navigation').getByRole('link', { name: /^Vehicles/ });
}

async function expectNoPageSideways(page: Page, what: string) {
  for (const size of fitSizes) {
    await page.setViewportSize(size);
    await expect
      .poll(() => page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth), { message: `${what} scrolls sideways at ${size.width}x${size.height}` })
      .toBeLessThanOrEqual(0);
  }
}

async function expectQuickAddFits(dialog: Locator, page: Page) {
  for (const size of fitSizes) {
    await page.setViewportSize(size);
    await expect
      .poll(() => dialog.locator('.body').evaluate((body) => body.scrollHeight - body.clientHeight), { message: `Quick add scrolls at ${size.width}x${size.height}` })
      .toBeLessThanOrEqual(0);
    await expect(dialog.getByRole('button', { name: 'Save', exact: true })).toBeInViewport({ ratio: 1 });
  }
}

function offered(dialog: Locator, name: string) {
  const exactName = new RegExp(`^${name}$`);
  return dialog.locator('.chips .chip').filter({ hasText: exactName }).or(dialog.getByLabel('Other categories').locator('option').filter({ hasText: exactName }));
}

async function pickCategory(dialog: Locator, name: string) {
  const chip = dialog.locator('.chips .chip').filter({ hasText: new RegExp(`^${name}$`) });
  if (await chip.count()) await chip.click();
  else await dialog.getByLabel('Other categories').selectOption({ label: name });
}

function chosenCategory(dialog: Locator) {
  return dialog.locator('.chips').evaluate((chips) => {
    const chip = chips.querySelector('.chip[aria-pressed="true"]');
    if (chip) return chip.textContent!.trim();
    const select = chips.querySelector<HTMLSelectElement>('select.more');
    return select && select.value ? select.selectedOptions[0].textContent!.trim() : '';
  });
}

function rows(page: Page) {
  return page.locator('section.list .row');
}

function monthRow(page: Page, description: string) {
  return rows(page).filter({ has: page.locator('.what strong', { hasText: new RegExp(`^${description}$`) }) });
}

function texts(locator: Locator) {
  return locator.evaluateAll((elements) => elements.map((element) => [...element.children].map((child) => (child.textContent ?? '').replace(/\s+/g, ' ').trim())));
}

async function dashboardExpenses(page: Page) {
  const period = (await page.locator('.kpis .flows .period').innerText()).trim();
  const expenses = await page.locator('.kpis .flows .flow').nth(1).evaluate((flow) => [...flow.children].map((child) => (child as HTMLElement).innerText.replace(/\s+/g, ' ').trim()));
  return [period, ...expenses.slice(0, 2)];
}

async function chooseAsset(page: Page, title: 'Transaction filters' | 'Summary filters', label: string) {
  const panel = await openFilters(page, title);
  await panel.getByRole('group', { name: 'Asset', exact: true }).getByRole('radio', { name: label, exact: true }).check();
  await closeFilters(page);
}

test('VEH-01 with the Vehicles module on, a vehicle added on the Vehicles page gets a fuel expense from Quick add with litres, odometer and full tank; the vehicle categories show only with a vehicle, choosing or clearing the vehicle clears the category, and Quick add does not scroll at 1280x650 and 960x640 (BBB-043, BBB-044, BBB-117)', async ({ page }) => {
  await startWithAccount(page, { name: 'PKO', balance: '1000' });
  await setModule(page, 'Vehicles');
  await goTo(page, 'Vehicles');
  await expect(page.getByRole('heading', { level: 2, name: 'Add your first vehicle', exact: true })).toBeVisible();
  await page.getByRole('button', { name: 'Add vehicle', exact: true }).first().click();
  const editor = page.getByRole('dialog', { name: 'New vehicle', exact: true });
  await editor.getByLabel('Name', { exact: true }).fill('Car A');
  await editor.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(editor).toHaveCount(0);
  await expect(page.getByRole('link', { name: 'Car A', exact: true })).toBeVisible();
  await expectNoPageSideways(page, 'the vehicle list');

  await page.getByRole('navigation').getByRole('button', { name: /Add/ }).click();
  const dialog = quickAdd(page);
  const vehicle = dialog.getByRole('combobox', { name: /^Vehicle/ });
  const litres = dialog.getByRole('textbox', { name: 'Litres', exact: true });
  const odometer = dialog.getByRole('textbox', { name: 'Odometer', exact: true });
  const fullTank = dialog.getByRole('checkbox', { name: 'Full tank', exact: true });
  await expect(vehicle.locator('option:checked')).toHaveText('No vehicle');
  await expect(offered(dialog, 'Food')).not.toHaveCount(0);
  await expect(offered(dialog, 'Fuel')).toHaveCount(0);
  await expect(odometer).toHaveCount(0);

  await pickCategory(dialog, 'Food');
  await expect.poll(() => chosenCategory(dialog)).toBe('Food');
  await vehicle.selectOption({ label: 'Car A' });
  await expect.poll(() => chosenCategory(dialog)).toBe('');
  await expect(offered(dialog, 'Food')).toHaveCount(0);
  await expect(offered(dialog, 'Fuel')).toHaveCount(1);
  await expect(offered(dialog, 'Insurance')).toHaveCount(1);

  await pickCategory(dialog, 'Insurance');
  await expect(odometer).toBeVisible();
  await expect(litres).toHaveCount(0);
  await expect(fullTank).toHaveCount(0);
  await pickCategory(dialog, 'Fuel');
  await expect(litres).toBeVisible();
  await expect(fullTank).toBeVisible();
  await vehicle.selectOption({ label: 'No vehicle' });
  await expect.poll(() => chosenCategory(dialog)).toBe('');
  await expect(offered(dialog, 'Fuel')).toHaveCount(0);
  await expect(odometer).toHaveCount(0);

  await vehicle.selectOption({ label: 'Car A' });
  await pickCategory(dialog, 'Fuel');
  await dialog.getByLabel('Amount').fill('206');
  await litres.fill('41.20');
  await odometer.fill('86420');
  await fullTank.check();
  await dialog.getByLabel('Description').fill('Fuel station');
  await dialog.getByLabel('From account').selectOption({ label: 'PKO · PLN' });
  await expect(dialog.getByText('Price per litre: PLN 5.00', { exact: true })).toBeVisible();
  await expectQuickAddFits(dialog, page);
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog).toBeHidden();

  await goTo(page, 'Transactions');
  await expect(monthRow(page, 'Fuel station').locator('.what small.fuel')).toHaveText('41.20 l · 86,420 km · full tank');
  const car = (await invoke<{ id: number; name: string }[]>(page, 'list_assets', { includeArchived: true })).find((asset) => asset.name === 'Car A')!.id;
  const fuel = await categoryId(page, 'Fuel', 'vehicle');
  const saved = (await savedTransactions(page)).find((transaction) => transaction.description === 'Fuel station')!;
  expect(saved.lines).toEqual([expect.objectContaining({ amount: 20_600, category_id: fuel, asset_id: car, fuel_litres: 41.2, odometer_km: 86_420, full_tank: true })]);

  await monthRow(page, 'Fuel station').click();
  await expect(quickAdd(page)).toHaveAccessibleName(/Edit transaction/);
  await expect(litres).toHaveValue(/^41[.,]20$/);
  await expect(odometer).toHaveValue('86420');
  await expect(fullTank).toBeChecked();
  await expect(vehicle.locator('option:checked')).toHaveText('Car A');
  await expect.poll(() => chosenCategory(quickAdd(page))).toBe('Fuel');
  await quickAdd(page).getByRole('button', { name: 'Close', exact: true }).click();
  await expect(quickAdd(page)).toBeHidden();
});

test('VEH-02 the vehicle page with two full-tank fills shows the invented costs, monthly average, cost per km, consumption and fills; "Show transactions" opens Transactions filtered to the vehicle; the vehicle pages and the comparison do not scroll sideways at 1280x650 and 960x640 (BBB-045, BBB-047, BBB-119)', async ({ page }) => {
  await startWithAccount(page, { name: 'PKO', balance: '1000' });
  await setModule(page, 'Vehicles');
  const pko = await accountId(page, 'PKO');
  const car = await createAsset(page, 'Car A');
  await createAsset(page, 'Car B');
  const fuel = await categoryId(page, 'Fuel', 'vehicle');
  const insurance = await categoryId(page, 'Insurance', 'vehicle');
  const parking = await categoryId(page, 'Parking', 'vehicle');
  const food = await categoryId(page, 'Food');
  await record(page, 'expense', pko, day(-2, 5), 'First fill', [{ amount: 20_000, category: fuel, asset: car, litres: 40, odometer: 10_000, full: true }]);
  await record(page, 'expense', pko, day(-1, 5), 'Partial fill', [{ amount: 10_000, category: fuel, asset: car, litres: 20 }]);
  await record(page, 'expense', pko, day(-1, 10), 'Policy', [{ amount: 60_000, category: insurance, asset: car, odometer: 10_500 }]);
  await record(page, 'expense', pko, day(-1, 20), 'Second fill', [{ amount: 18_000, category: fuel, asset: car, litres: 28, odometer: 10_800, full: true }]);
  await record(page, 'expense', pko, day(0, 1), 'Parking', [{ amount: 4_000, category: parking, asset: car }]);
  await record(page, 'expense', pko, day(0, 1), 'Groceries', [{ amount: 3_000, category: food }]);

  await goTo(page, 'Vehicles');
  await expect(page.getByRole('tab', { name: 'Comparison', exact: true })).toBeVisible();
  await expectNoPageSideways(page, 'the vehicle list');
  await page.getByRole('tab', { name: 'Comparison', exact: true }).click();
  await expect(page.getByRole('tab', { name: 'Comparison', exact: true })).toHaveAttribute('aria-selected', 'true');
  await expectNoPageSideways(page, 'the vehicle comparison');
  await page.getByRole('tab', { name: 'List', exact: true }).click();

  await page.getByRole('link', { name: 'Car A', exact: true }).click();
  await expect(page.getByRole('heading', { level: 1, name: 'Car A', exact: true })).toBeVisible();
  await expect(page.locator('.page-head .chips')).toContainText('last odometer 10,800 km');
  await expect
    .poll(() => texts(page.getByRole('region', { name: 'Vehicle summary', exact: true }).locator('.card.stat')))
    .toEqual([
      ['Running costs', 'PLN 1,120', '12 months'],
      ['Monthly average', 'PLN 373', 'average of 3 months'],
      ['Cost / km', 'PLN 1.40', '800 km in the period'],
      ['Average consumption', '6.0 l / 100 km', '1 stretch between full-tank fills'],
    ]);
  const matrix = await page
    .getByRole('table', { name: 'Costs by category', exact: true })
    .locator('tbody tr')
    .evaluateAll((trs) => trs.map((tr) => [tr.querySelector('th')!.textContent!.trim(), ...[...tr.querySelectorAll('td')].slice(-2).map((td) => td.textContent!.trim())]));
  expect(await page.getByRole('table', { name: 'Costs by category', exact: true }).locator('thead th').evaluateAll((ths) => ths.slice(-2).map((th) => th.textContent!.trim()))).toEqual(['Total', 'Average']);
  expect(matrix).toEqual([
    ['Insurance', '600', '200'],
    ['Fuel', '480', '160'],
    ['Parking', '40', '13'],
    ['Total', '1,120', '373'],
  ]);
  const chart = page.getByRole('region', { name: 'Costs by month', exact: true });
  await expect(chart).toBeVisible();
  expect((await chart.getByRole('list', { name: 'Chart legend', exact: true }).getByRole('listitem').allTextContents()).map((text) => text.trim()).sort()).toEqual(['Fuel', 'Insurance', 'Parking']);
  await expect(chart.getByRole('img', { name: 'Costs by month', exact: true })).toBeVisible();
  const chartTop = (await chart.boundingBox())!.y;
  expect(chartTop).toBeGreaterThan((await page.getByRole('region', { name: 'Vehicle summary', exact: true }).boundingBox())!.y);
  expect(chartTop).toBeLessThan((await page.getByRole('table', { name: 'Costs by category', exact: true }).boundingBox())!.y);
  expect(await texts(page.getByRole('table', { name: 'Fills', exact: true }).locator('tbody tr'))).toEqual([
    [dateLabel(day(-1, 20)), '28.00 l', 'PLN 6.43', 'PLN 180.00', '10,800 km', 'full tank', '6.0'],
    [dateLabel(day(-1, 5)), '20.00 l', 'PLN 5.00', 'PLN 100.00', '–', 'partial', '–'],
    [dateLabel(day(-2, 5)), '40.00 l', 'PLN 5.00', 'PLN 200.00', '10,000 km', 'full tank', '–'],
  ]);
  await expectNoPageSideways(page, 'the vehicle page');

  await page.getByRole('link', { name: 'Show transactions', exact: true }).click();
  await expect(page).toHaveURL(/\/month$/);
  await expect(page.getByRole('group', { name: 'Active filters' }).getByRole('button', { name: 'Remove filter: Car A', exact: true })).toBeVisible();
  await expect(rows(page).locator('.what strong')).toHaveText(['Parking']);

  await vehiclesLink(page).click();
  await page.getByRole('link', { name: 'Car B', exact: true }).click();
  await expect(page.getByRole('heading', { level: 1, name: 'Car B', exact: true })).toBeVisible();
  await expect(page.getByRole('region', { name: 'Vehicle summary', exact: true })).toBeVisible();
  await expect(page.getByRole('region', { name: 'Costs by month', exact: true })).toHaveCount(0);
});

test('VEH-03 reminders: a new upcoming reminder shows the sidebar badge until the module is opened; saves inside the module never bring it back; Done creates the next one and is undone from the toast and from Undo under Done; the dashboard card lists the upcoming reminders (BBB-046, BBB-118)', async ({ page }) => {
  await startWithAccount(page, { name: 'PKO', balance: '1000' });
  await setModule(page, 'Vehicles');
  const car = await createAsset(page, 'Car A');
  await goTo(page, 'Summary');
  await saveReminder(page, car, 'insurance', 'Insurance policy', inDays(10));
  await goTo(page, 'Transactions');
  await expect(vehiclesLink(page)).toHaveAccessibleName('Vehicles (1 new reminder)');
  await expect(vehiclesLink(page).locator('.badge')).toHaveText('1');

  await goTo(page, 'Summary');
  const card = page.getByRole('region', { name: 'Vehicle reminders', exact: true });
  await expect(card).toContainText('1 soon');
  await expect(card.getByRole('listitem')).toHaveCount(1);
  await expect(card.getByRole('listitem')).toContainText('Insurance policy');
  await expect(card.getByRole('listitem')).toContainText(`Car A · due ${dateLabel(inDays(10))}`);
  await expect(card.getByRole('listitem')).toContainText('Soon: in 10 days');

  await vehiclesLink(page).click();
  await expect(page.getByRole('heading', { level: 1, name: 'Vehicles', exact: true })).toBeVisible();
  await expect(vehiclesLink(page)).toHaveAccessibleName('Vehicles');
  await expect(vehiclesLink(page).locator('.badge')).toHaveCount(0);
  await expect(page.getByRole('region', { name: 'Reminders: 1', exact: true })).toContainText('Insurance policy · Car A');
  await page.evaluate(() => {
    const flags = window as unknown as { badgeSeen: boolean };
    flags.badgeSeen = false;
    const check = () => {
      if (document.querySelector('nav a[href="/vehicles"] .badge')) flags.badgeSeen = true;
    };
    new MutationObserver(check).observe(document.body, { childList: true, subtree: true, characterData: true });
    check();
  });
  const badgeSeen = () => page.evaluate(() => (window as unknown as { badgeSeen: boolean }).badgeSeen);

  await page.getByRole('link', { name: 'Car A', exact: true }).click();
  await expect(page.getByRole('heading', { level: 1, name: 'Car A', exact: true })).toBeVisible();
  const reminders = page.getByRole('region', { name: 'Reminders', exact: true });
  await reminders.getByRole('button', { name: 'Add reminder', exact: true }).click();
  const editor = page.getByRole('dialog', { name: 'New reminder', exact: true });
  await editor.getByRole('combobox', { name: /^Type/ }).selectOption({ label: 'Technical inspection' });
  await expect(editor.getByLabel('Name', { exact: true })).toHaveValue('Technical inspection');
  await editor.getByLabel('Date', { exact: true }).fill(inDays(5));
  await editor.getByRole('textbox', { name: 'Months', exact: true }).fill('12');
  await editor.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(editor).toHaveCount(0);
  const inspection = reminders.getByRole('listitem').filter({ hasText: 'Technical inspection' });
  await expect(inspection).toHaveCount(1);
  await expect(inspection).toContainText('Soon: in 5 days');
  await expect(inspection).toContainText(`due ${dateLabel(inDays(5))} · every 12 months from completion`);
  await expect(reminders.getByRole('listitem')).toHaveCount(2);

  const nextDue = isoDate(new Date(year + 1, monthIndex, now.getDate()));
  const markDone = async () => {
    await reminders.getByRole('button', { name: 'Done: Technical inspection', exact: true }).click();
    const complete = page.getByRole('dialog', { name: 'Mark as done', exact: true });
    await expect(complete.getByLabel('Date done', { exact: true })).toHaveValue(today);
    await complete.getByRole('button', { name: 'Done', exact: true }).click();
    await expect(complete).toHaveCount(0);
    const toast = page.getByRole('status').filter({ hasText: 'Done: Technical inspection (Car A).' });
    await expect(toast).toContainText(`Next ${dateLabel(nextDue)}.`);
    await expect(inspection).toHaveCount(1);
    await expect(inspection).toContainText(`due ${dateLabel(nextDue)}`);
    await expect(reminders.getByRole('button', { name: 'Done (1)', exact: true })).toBeVisible();
    return toast;
  };

  const toast = await markDone();
  await toast.getByRole('button', { name: 'Undo', exact: true }).click();
  await expect(page.getByRole('status').filter({ hasText: 'Restored.' })).toBeVisible();
  await expect(inspection).toHaveCount(1);
  await expect(inspection).toContainText(`due ${dateLabel(inDays(5))}`);
  await expect(reminders.getByRole('button', { name: /^Done \(\d+\)$/ })).toHaveCount(0);

  await markDone();
  await reminders.getByRole('button', { name: 'Done (1)', exact: true }).click();
  await reminders.getByRole('button', { name: 'Undo: Technical inspection', exact: true }).click();
  await expect(reminders.getByRole('button', { name: /^Done \(\d+\)$/ })).toHaveCount(0);
  await expect(inspection).toHaveCount(1);
  await expect(inspection).toContainText(`due ${dateLabel(inDays(5))}`);
  const stored = await invoke<{ reminders: { title: string; due_date: string; done_at: string | null }[] }>(page, 'list_vehicle_reminders', { assetId: car, today });
  expect(stored.reminders.map(({ title, due_date, done_at }) => [title, due_date, done_at]).sort()).toEqual([
    ['Insurance policy', inDays(10), null],
    ['Technical inspection', inDays(5), null],
  ]);

  await goTo(page, 'Summary');
  await expect(card).toContainText('2 soon');
  await expect(card.getByRole('listitem')).toHaveCount(2);
  await expect(vehiclesLink(page)).toHaveAccessibleName('Vehicles');
  expect(await badgeSeen()).toBe(false);
});

test('VEH-04 with both modules, "Vehicles only" and one vehicle give the same expenses on the Dashboard and in Transactions, also for a line split across a property and a vehicle; the missing bills card is hidden and the reminders card follows the filter (BBB-119)', async ({ page }) => {
  await startWithAccount(page, { name: 'PKO', balance: '1000' });
  await setModule(page, 'Properties');
  await setModule(page, 'Vehicles');
  const pko = await accountId(page, 'PKO');
  const flat = await createAsset(page, 'Flat A', 'real_estate');
  const carA = await createAsset(page, 'Car A');
  const carB = await createAsset(page, 'Car B');
  const [upkeep, billCategory] = await propertyCategories(page);
  await record(page, 'expense', pko, day(0, 1), 'Split service', [
    { amount: 30_000, category: upkeep, asset: flat },
    { amount: 20_000, category: await categoryId(page, 'Fuel', 'vehicle'), asset: carA },
  ]);
  await record(page, 'expense', pko, day(0, 1), 'Car B insurance', [{ amount: 15_000, category: await categoryId(page, 'Insurance', 'vehicle'), asset: carB }]);
  await record(page, 'expense', pko, day(0, 1), 'Groceries', [{ amount: 8_000, category: await categoryId(page, 'Food') }]);
  await record(page, 'income', pko, day(0, 1), 'Pay', [{ amount: 100_000, category: await categoryId(page, 'Salary', 'general', 'income') }]);
  await invoke<number>(page, 'create_bill_schedule', {
    input: { asset_id: flat, category_id: billCategory, frequency: 'monthly', due_day: 1, expected_amount: null, grace_days: 0, active_from: day(-1, 1).slice(0, 7) },
  });
  await saveReminder(page, carB, 'inspection', 'Car B inspection', inDays(3));

  await goTo(page, 'Summary');
  const bills = page.getByRole('heading', { name: 'Missing bills this month', exact: true });
  const remindersCard = page.getByRole('region', { name: 'Vehicle reminders', exact: true });
  await expect(bills).toBeVisible();
  await expect(remindersCard).toBeVisible();
  await expect.poll(() => dashboardExpenses(page)).toEqual([monthInText(thisMonth), 'Expenses', 'PLN 730']);

  await chooseAsset(page, 'Summary filters', 'Vehicles only');
  await expect.poll(() => dashboardExpenses(page)).toEqual([monthInText(thisMonth), 'Expenses', 'PLN 350']);
  await expect(bills).toHaveCount(0);
  await expect(remindersCard).toBeVisible();
  await goTo(page, 'Transactions');
  await expect(page.getByRole('group', { name: 'Active filters' }).getByRole('button', { name: 'Remove filter: Vehicles only', exact: true })).toBeVisible();
  await expect(page.locator('section.list .totals')).toHaveText('Shown: income PLN 0.00, expenses −PLN 350.00');
  expect((await rows(page).locator('.what strong').allTextContents()).sort()).toEqual(['Car B insurance', 'Split service']);

  await goTo(page, 'Summary');
  await chooseAsset(page, 'Summary filters', 'Car A');
  await expect.poll(() => dashboardExpenses(page)).toEqual([monthInText(thisMonth), 'Expenses', 'PLN 200']);
  await expect(bills).toHaveCount(0);
  await expect(remindersCard).toHaveCount(0);
  await goTo(page, 'Transactions');
  await expect(page.locator('section.list .totals')).toHaveText('Shown: income PLN 0.00, expenses −PLN 200.00');
  await expect(rows(page).locator('.what strong')).toHaveText(['Split service']);
  await expect(monthRow(page, 'Split service').locator('.amt strong')).toHaveText('−PLN 200.00');
  await expect(monthRow(page, 'Split service').locator('.amt')).toContainText('part of PLN 500.00');

  await chooseAsset(page, 'Transaction filters', 'Flat A');
  await expect(page.locator('section.list .totals')).toHaveText('Shown: income PLN 0.00, expenses −PLN 300.00');
  await goTo(page, 'Summary');
  await expect.poll(() => dashboardExpenses(page)).toEqual([monthInText(thisMonth), 'Expenses', 'PLN 300']);
  await expect(bills).toBeVisible();
  await expect(remindersCard).toHaveCount(0);
  await expectNoPageSideways(page, 'the filtered dashboard');
});

test('VEH-05 Settings > Finances: the fuel category of the vehicle categories cannot be archived until another one is chosen as the fuel category (BBB-117)', async ({ page }) => {
  await startWithAccount(page, { name: 'PKO', balance: '1000' });
  await setModule(page, 'Vehicles');
  const car = await createAsset(page, 'Car A');
  const fuel = await categoryId(page, 'Fuel', 'vehicle');
  await record(page, 'expense', await accountId(page, 'PKO'), day(0, 1), 'Fill', [{ amount: 10_000, category: fuel, asset: car, litres: 20 }]);

  await openFinanceSettings(page);
  await openFinanceSection(page, 'Vehicle categories');
  const card = page.locator('section.card').filter({ has: page.getByRole('heading', { name: 'Expense categories for vehicles', exact: true }) });
  const fuelChoice = card.getByRole('combobox', { name: /^Fuel category/ });
  await expect(fuelChoice.locator('option:checked')).toHaveText('Fuel');
  await expect(card.locator('.fuel-mark')).toHaveCount(1);
  await expect(card.locator('.cat').filter({ has: page.locator('.fuel-mark') }).locator('.name')).toHaveText(/^Fuel\s*fuel$/);
  await expect(card.getByRole('button', { name: 'Archive: Fuel', exact: true })).toHaveCount(0);
  await expect(card.getByRole('button', { name: 'Delete: Fuel', exact: true })).toHaveCount(0);
  await expect(card.getByRole('button', { name: 'Delete: Insurance', exact: true })).toBeVisible();

  await fuelChoice.selectOption({ label: 'Insurance' });
  await expect(fuelChoice.locator('option:checked')).toHaveText('Insurance');
  await expect(card.locator('.cat').filter({ has: page.locator('.fuel-mark') }).locator('.name')).toHaveText(/^Insurance\s*fuel$/);
  await expect(card.getByRole('button', { name: 'Delete: Insurance', exact: true })).toHaveCount(0);
  await card.getByRole('button', { name: 'Archive: Fuel', exact: true }).click();
  await expect(card.locator('.cat.archived').filter({ hasText: 'Fuel' })).toBeVisible();
  const categories = await invoke<{ name: string; scope: string; fuel: boolean; archived: boolean }[]>(page, 'list_categories');
  expect(categories.filter((category) => category.scope === 'vehicle' && ['Fuel', 'Insurance'].includes(category.name)).map(({ name, fuel, archived }) => [name, fuel, archived]).sort()).toEqual([
    ['Fuel', false, true],
    ['Insurance', true, false],
  ]);
});

function bankDate(dayOfMonth: number) {
  return [String(dayOfMonth).padStart(2, '0'), thisMonth.slice(5), thisMonth.slice(0, 4)].join('-');
}

function spaced(number: string) {
  return `${number.slice(0, 2)} ${number.slice(2).match(/.{4}/g)!.join(' ')}`;
}

function ersteCsv(rows: { title: string; amount: string }[]) {
  const header = `${thisMonth}-28,${bankDate(1)},'${spaced(ersteNumber)},JAN TESTOWY UL. PRZYKLADOWA 1,PLN,"0,00","0,00",${rows.length},`;
  const lines = rows.map((row, index) => [bankDate(1), bankDate(1), row.title, '', '', `"${row.amount}"`, '"0,00"', index + 1, ''].join(','));
  return [header, ...lines, ''].join('\n');
}

function reviewRow(page: Page, text: string) {
  return page.getByRole('region', { name: 'Transactions', exact: true }).getByRole('listitem', { name: text });
}

async function choose(select: Locator, label: string) {
  await select.focus();
  await select.selectOption({ label });
  await expect(select.locator('option:checked')).toHaveText(label);
}

test('VEH-06 bank import review: the vehicle field shows only after a vehicle category and keeps the row red until a vehicle is chosen, a general category clears the vehicle; Apply to similar rows copies the vehicle and its category, with no Save as a rule; the saved lines keep the vehicle (BBB-120, BBB-177)', async ({ app }) => {
  mkdirSync(app.file('bank-files'));
  const file = app.file('bank-files', 'erste.csv');
  writeFileSync(
    file,
    ersteCsv([
      { title: 'ORLEN STACJA 101', amount: '-50,00' },
      { title: 'ORLEN STACJA 202', amount: '-60,00' },
      { title: 'SKLEP TEST', amount: '-10,00' },
    ]),
  );
  app.env.BBB_E2E_DIALOG_PATH = file;
  await app.restart();
  await startApp(app.page);
  const page = app.page;
  await setModule(page, 'Vehicles');
  const car = await createAsset(page, 'Car A');
  await invoke<number>(page, 'create_account', {
    input: { name: 'Main', type: 'current', loan_direction: null, counterparty: null, due_date: null, currency: 'PLN', opening_balance: 100_000, opening_date: `${year - 1}-01-01`, notes: '', number: ersteNumber },
  });

  await openBankImport(page);
  await chooseBankFiles(page, 'Erste');
  await expect(page.getByRole('region', { name: 'Transactions', exact: true }).getByRole('listitem')).toHaveCount(3);
  const first = reviewRow(page, 'ORLEN STACJA 101');
  const second = reviewRow(page, 'ORLEN STACJA 202');
  const decisionOf = (row: Locator) => row.getByRole('combobox', { name: /^Decision:/ });
  const vehicleOf = (row: Locator) => row.getByRole('combobox', { name: /^Vehicle:/ });

  await choose(decisionOf(first), 'Food');
  const foodPrompt = page.getByRole('group', { name: /^Set the category Food for similar transactions/ });
  if (await foodPrompt.isVisible()) await foodPrompt.getByRole('button', { name: 'Not now', exact: true }).click();
  await expect(foodPrompt).toHaveCount(0);
  await expect(first).not.toHaveClass(/\bneeded\b/);
  await expect(vehicleOf(first)).toHaveCount(0);

  await decisionOf(first).focus();
  await expect(decisionOf(first).locator('optgroup[label="Expense categories for vehicles"] option', { hasText: /^Fuel$/ })).toHaveCount(1);
  await choose(decisionOf(first), 'Fuel');
  await expect(first).toHaveClass(/\bneeded\b/);
  await expect(first).toHaveAccessibleName(/, Needs a decision$/);
  await expect(vehicleOf(first)).toHaveAttribute('aria-invalid', 'true');
  await expect(vehicleOf(first).locator('option:checked')).toHaveText('Vehicle');
  await choose(decisionOf(first), 'Food');
  await expect(vehicleOf(first)).toHaveCount(0);
  await choose(decisionOf(first), 'Fuel');
  await expect(vehicleOf(first).locator('option:checked')).toHaveText('Vehicle');
  await expect(first).toHaveClass(/\bneeded\b/);
  await choose(vehicleOf(first), 'Car A');
  await expect(first).not.toHaveClass(/\bneeded\b/);
  await expect(decisionOf(first).locator('option:checked')).toHaveText('Fuel');
  const prompt = page.getByRole('group', { name: /^Set the category Fuel for similar transactions/ });
  await expect(prompt).toBeVisible();
  await expect(prompt.getByText('Similar: 1', { exact: true })).toBeVisible();
  await expect(prompt.getByRole('checkbox')).toHaveCount(0);
  await expect(prompt.getByText('Save as a rule')).toHaveCount(0);
  await prompt.getByRole('button', { name: 'Apply to similar rows', exact: true }).click();
  await expect(prompt).toHaveCount(0);
  await expect(decisionOf(second).locator('option:checked')).toHaveText('Fuel');
  await expect(vehicleOf(second).locator('option:checked')).toHaveText('Car A');
  await expect(second).not.toHaveClass(/\bneeded\b/);

  await choose(decisionOf(reviewRow(page, 'SKLEP TEST')), 'Food');
  await page.getByRole('button', { name: 'Import', exact: true }).click();
  const summary = page.getByRole('region', { name: 'Import finished', exact: true });
  await expect(summary.locator('dt', { hasText: /^Expenses$/ }).locator('+ dd')).toHaveText('3');
  await summary.getByRole('button', { name: 'Done', exact: true }).click();

  const fuel = await categoryId(page, 'Fuel', 'vehicle');
  const food = await categoryId(page, 'Food');
  const lines = (await savedTransactions(page)).flatMap((transaction) => transaction.lines.map((line) => [line.amount, line.category_id, line.asset_id]));
  expect(lines.sort((a, b) => Number(a[0]) - Number(b[0]))).toEqual([
    [1_000, food, null],
    [5_000, fuel, car],
    [6_000, fuel, car],
  ]);
});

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

function excelDay(date: string) {
  return Math.round((Date.UTC(+date.slice(0, 4), +date.slice(5, 7) - 1, +date.slice(8, 10)) - Date.UTC(1899, 11, 30)) / 86_400_000);
}

test('VEH-07 the Dashboard "Export to Excel" dialog has only From and To, defaults to the filter dates or the shown year, refuses To before From in the dialog, and writes an .xlsx with the Summary and Transactions sheets: profile name title, numeric amounts and dates, one row per line (BBB-115, BBB-121)', async ({ app }) => {
  mkdirSync(app.file('export'));
  const file = app.file('export', 'analysis.xlsx');
  app.env.BBB_E2E_DIALOG_PATH = file;
  await app.restart();
  const page = app.page;
  const profileName = 'Budget: E2E';
  await page.getByRole('radio', { name: 'English' }).click();
  await page.getByLabel('Profile name').fill(profileName);
  await page.getByRole('button', { name: "Let's go" }).click();
  await skipOnboarding(page);
  const pko = await invoke<number>(page, 'create_account', {
    input: { name: 'PKO', type: 'current', loan_direction: null, counterparty: null, due_date: null, currency: 'PLN', opening_balance: 100_000, opening_date: `${year - 1}-01-01`, notes: '' },
  });
  const food = await categoryId(page, 'Food');
  const date = day(0, 1);
  await record(page, 'expense', pko, date, 'Market', [
    { amount: 10_000, category: food },
    { amount: 2_345, category: await categoryId(page, 'Bills') },
  ]);
  await record(page, 'expense', pko, date, 'Bread', [{ amount: 1_234, category: food }]);
  await record(page, 'income', pko, date, 'Pay', [{ amount: 200_000, category: await categoryId(page, 'Salary', 'general', 'income') }]);

  await goTo(page, 'Summary');
  await choosePeriod(page, String(year));
  const exportButton = page.getByRole('button', { name: 'Export to Excel', exact: true });
  const dialog = page.getByRole('dialog', { name: 'Export to Excel', exact: true });
  const from = dialog.getByLabel('From', { exact: true });
  const to = dialog.getByLabel('To', { exact: true });
  const rangeFrom = `${thisMonth}-01`;
  const rangeTo = `${thisMonth}-02`;
  const panel = await openFilters(page, 'Summary filters');
  await panel.getByLabel('Type the from date', { exact: true }).fill(rangeFrom);
  await panel.getByLabel('Type the to date', { exact: true }).fill(rangeTo);
  await closeFilters(page);
  await exportButton.click();
  await expect(dialog).toBeVisible();
  await expect(from).toHaveValue(rangeFrom);
  await expect(to).toHaveValue(rangeTo);
  await expect(dialog.locator('input')).toHaveCount(2);
  await expect(dialog.getByRole('button')).toHaveText(['', 'Cancel', 'Export']);
  await expect(dialog.locator('p')).toHaveCount(0);
  await dialog.getByRole('button', { name: 'Cancel', exact: true }).click();
  await expect(dialog).toHaveCount(0);

  await page.getByRole('group', { name: 'Active filters' }).getByRole('button', { name: 'Clear filters' }).click();
  await exportButton.click();
  await expect(from).toHaveValue(`${year}-01-01`);
  await expect(to).toHaveValue(`${year}-12-31`);
  await to.fill(`${year - 1}-12-31`);
  await dialog.getByRole('button', { name: 'Export', exact: true }).click();
  await expect(dialog.getByRole('alert')).toHaveText('The “To” date cannot be before the “From” date.');
  await expect(dialog).toBeVisible();
  expect(existsSync(file)).toBe(false);
  await to.fill(`${year}-12-31`);
  await dialog.getByRole('button', { name: 'Export', exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.getByRole('status').filter({ hasText: 'File saved: analysis.xlsx' })).toBeVisible();
  expect(existsSync(file)).toBe(true);

  const parts = unzip(readFileSync(file));
  expect([...parts.get('xl/workbook.xml')!.matchAll(/<sheet name="([^"]+)"/g)].map((match) => match[1])).toEqual(['Summary', 'Transactions']);
  const summary = parts.get('xl/worksheets/sheet1.xml')!;
  expect(summary).toMatch(new RegExp(`<c r="A1" s="\\d+" t="inlineStr"><is><t xml:space="preserve">${profileName}</t></is></c>`));
  expect(summary).toMatch(/<c r="B7" s="\d+" t="n"><v>135\.79<\/v><\/c>/);
  const transactions = parts.get('xl/worksheets/sheet2.xml')!;
  expect(transactions.match(/<row r="/g)).toHaveLength(5);
  const rowsXml = [...transactions.matchAll(/<row r="(\d+)">(.*?)<\/row>/g)].map((match) => match[2]);
  const bread = rowsXml.find((row) => row.includes('>Bread<'))!;
  expect(bread).toMatch(/<c r="F\d+" s="\d+" t="n"><v>-12\.34<\/v><\/c>/);
  expect(bread).toMatch(new RegExp(`<c r="A\\d+" s="\\d+" t="n"><v>${excelDay(date)}</v></c>`));
  expect(rowsXml.filter((row) => row.includes('>Market<'))).toHaveLength(2);
});
