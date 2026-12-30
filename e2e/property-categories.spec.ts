import { readdirSync } from 'node:fs';
import { join } from 'node:path';
import { DatabaseSync } from 'node:sqlite';
import { test, expect, type App } from './fixtures';
import { addTransaction, enableBudget, fillTransaction, goTo, isoDate, kpi, lastProfile, openFinanceSection, openFinanceSettings, openProfileAfterRestart, profileFolder, quickAdd, startWithAccount } from './helpers';
import type { Locator, Page } from '@playwright/test';

const latestVersion = readdirSync('src-tauri/migrations').filter((file) => /^\d{4}_.+\.sql$/.test(file)).length;

type Invoke = { __TAURI_INTERNALS__: { invoke: (cmd: string, args: unknown) => Promise<unknown> } };

async function invoke<T>(page: Page, command: string, args: Record<string, unknown> = {}): Promise<T> {
  return page.evaluate(({ command, args }) => (window as unknown as Invoke).__TAURI_INTERNALS__.invoke(command, args), { command, args }) as Promise<T>;
}

const today = isoDate(new Date());

const generalExpenses = ['Housing', 'Bills', 'Food', 'Transport', 'Health', 'Entertainment', 'Clothes', 'Gifts', 'Irregular', 'Other'];
const propertyDefaults = ['Rent and service charge', 'Heating', 'Electricity', 'Gas', 'Water', 'Internet', 'Equipment', 'Repairs', 'Insurance', 'Property tax'];

function normalise(text: string | null | undefined) {
  return (text ?? '').replace(/\s+/g, ' ').trim();
}

async function setModule(page: Page, on: boolean) {
  await goTo(page, 'Settings');
  const toggle = page.getByRole('checkbox', { name: /^Properties/ });
  if (on) await toggle.check();
  else await toggle.uncheck();
  await expect(toggle).toBeChecked({ checked: on });
}

async function createProperty(page: Page, name: string) {
  return invoke<number>(page, 'create_asset', {
    input: { kind: 'real_estate', role: 'rental', name, purchase_date: null, purchase_price: null, currency: 'PLN', notes: '' },
  });
}

interface Category {
  id: number;
  name: string;
  kind: string;
  scope: string;
}

async function categoryId(page: Page, name: string, scope: string) {
  const categories = await invoke<Category[]>(page, 'list_categories');
  return categories.find((c) => c.name === name && c.kind === 'expense' && c.scope === scope)!.id;
}

async function accountId(page: Page, name: string) {
  const accounts = await invoke<{ id: number; name: string }[]>(page, 'list_accounts', { month: today.slice(0, 7) });
  return accounts.find((a) => a.name === name)!.id;
}

async function spend(page: Page, account: number, description: string, amount: number, category: number, asset: number | null) {
  return invoke<number>(page, 'create_transaction', {
    input: { kind: 'expense', date: today, description, account_id: account, to_account_id: null, amount, amount_to: null, lines: [{ amount, category_id: category, asset_id: asset }] },
  });
}

async function offered(dialog: Locator) {
  const chips = await dialog.locator('.chips .chip:not(.plus)').allTextContents();
  const more = dialog.getByLabel('Other categories', { exact: true });
  const others = (await more.count()) ? (await more.locator('option').allTextContents()).slice(1) : [];
  return [...chips, ...others].map(normalise).sort();
}

async function expenseRows(page: Page) {
  const table = page.locator('section.card.table').filter({ has: page.getByRole('heading', { level: 2, name: 'Expenses', exact: true }) });
  return table
    .locator('.grid:not(.head)')
    .evaluateAll((rows) => rows.map((row) => [row.querySelector('strong')?.textContent ?? '', row.querySelector('.usage .num')?.textContent ?? ''].map((text) => text.replace(/\s+/g, ' ').trim())));
}

function editorCard(page: Page, title: string) {
  return page.locator('section.card').filter({ has: page.getByRole('heading', { level: 2, name: title, exact: true }) });
}

function profileDb(app: App) {
  return app.file('profiles', lastProfile(app).id, 'budget.db');
}

const lineValuesV7 = `CREATE VIEW line_values AS
SELECT
    l.id AS line_id,
    t.id AS transaction_id,
    t.date,
    substr(t.date, 1, 7) AS month,
    t.kind,
    l.category_id,
    c.kind AS category_kind,
    COALESCE(c.expense_class, 'operating') AS expense_class,
    l.asset_id,
    l.increases_asset_value,
    l.amount,
    CAST(ROUND(l.amount * t.rate_to_base) AS INTEGER) AS base_amount
FROM transaction_lines l
JOIN transactions t ON t.id = l.transaction_id
LEFT JOIN categories c ON c.id = l.category_id
WHERE t.kind IN ('income', 'expense') AND l.to_account_id IS NULL;`;

const accountMovementsV7 = `CREATE VIEW account_movements AS
SELECT account_id, date, amount AS delta FROM transactions WHERE kind = 'income'
UNION ALL
SELECT account_id, date, -amount FROM transactions WHERE kind IN ('expense', 'transfer')
UNION ALL
SELECT to_account_id, date, amount_to FROM transactions WHERE kind = 'transfer'
UNION ALL
SELECT l.to_account_id, t.date, l.amount
FROM transaction_lines l JOIN transactions t ON t.id = l.transaction_id
WHERE l.to_account_id IS NOT NULL;`;

const accountColumns = 'id, name, type, loan_direction, counterparty, due_date, currency, opening_balance, opening_date, notes, sort_order, archived_at';

const undoVersion11 = `DROP VIEW account_movements;
DROP VIEW line_values;
DROP TABLE import_rows;
DROP TABLE import_batches;
DROP TABLE bank_accounts;
CREATE TABLE accounts_v7 (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    type TEXT NOT NULL CHECK (type IN ('current', 'savings', 'cash', 'investment', 'loan')),
    loan_direction TEXT CHECK (loan_direction IN ('lent', 'borrowed')),
    counterparty TEXT,
    due_date TEXT,
    currency TEXT NOT NULL REFERENCES currencies(code),
    opening_balance INTEGER NOT NULL DEFAULT 0,
    opening_date TEXT NOT NULL,
    notes TEXT NOT NULL DEFAULT '',
    sort_order INTEGER NOT NULL DEFAULT 0,
    archived_at TEXT
);
INSERT INTO accounts_v7 (${accountColumns}) SELECT ${accountColumns} FROM accounts ORDER BY id;
DROP TABLE accounts;
ALTER TABLE accounts_v7 RENAME TO accounts;
CREATE TABLE import_profiles (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    account_id INTEGER NOT NULL REFERENCES accounts(id),
    delimiter TEXT NOT NULL DEFAULT ';',
    encoding TEXT NOT NULL DEFAULT 'utf-8',
    date_format TEXT NOT NULL DEFAULT '%Y-%m-%d',
    column_map TEXT NOT NULL
);`;

const undoVersion20 = `DROP TABLE trip_cost_shares;
DROP TABLE trip_settlements;
DROP TABLE trip_costs;
DROP TABLE trip_participants;
DROP INDEX transaction_lines_trip;
ALTER TABLE transaction_lines DROP COLUMN trip_id;
ALTER TABLE refunds DROP COLUMN trip_settlement_id;
DROP TABLE trips;
DELETE FROM categories WHERE scope IN ('trip', 'trip_group');
DELETE FROM settings WHERE key = 'module_trips';`;

const undoVersion21 = `ALTER TABLE refunds DROP COLUMN excess_transaction_id;`;

const undoVersion22 = `DROP INDEX IF EXISTS idx_lines_to_account;
DROP INDEX IF EXISTS idx_refunds_excess;
DROP INDEX IF EXISTS idx_refunds_trip_settlement;
DROP INDEX IF EXISTS idx_trip_settlements_payment;
DROP INDEX IF EXISTS idx_trip_settlements_excess;`;

const undoVersion23BankCategories = `DROP TABLE bank_categories;`;

const importRowColumns = 'id, batch_id, bank, account_id, account_number, row_key, booking_date, transaction_date, amount, currency, counterparty, counterparty_number, title, raw, status, counted, transaction_id, refund_id';

const undoVersion23ImportTables = `CREATE TABLE import_batches_v22 (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    bank TEXT NOT NULL CHECK (bank IN ('erste', 'alior', 'pekao', 'revolut')),
    files TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);
INSERT INTO import_batches_v22 (id, bank, files, created_at) SELECT id, bank, files, created_at FROM import_batches ORDER BY id;
DELETE FROM sqlite_sequence WHERE name = 'import_batches_v22';
INSERT INTO sqlite_sequence (name, seq) SELECT 'import_batches_v22', seq FROM sqlite_sequence WHERE name = 'import_batches';
CREATE TABLE import_rows_v22 (
    id INTEGER PRIMARY KEY,
    batch_id INTEGER NOT NULL REFERENCES import_batches(id),
    bank TEXT NOT NULL CHECK (bank IN ('erste', 'alior', 'pekao', 'revolut')),
    account_id INTEGER NOT NULL REFERENCES accounts(id),
    account_number TEXT NOT NULL,
    row_key TEXT NOT NULL,
    booking_date TEXT NOT NULL,
    transaction_date TEXT NOT NULL,
    amount INTEGER NOT NULL,
    currency TEXT NOT NULL,
    counterparty TEXT NOT NULL DEFAULT '',
    counterparty_number TEXT NOT NULL DEFAULT '',
    title TEXT NOT NULL DEFAULT '',
    raw TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('created', 'linked', 'refund', 'skipped')),
    counted INTEGER NOT NULL DEFAULT 1 CHECK (counted IN (0, 1)),
    transaction_id INTEGER REFERENCES transactions(id) ON DELETE SET NULL,
    refund_id INTEGER REFERENCES refunds(id) ON DELETE SET NULL
);
INSERT INTO import_rows_v22 (${importRowColumns}) SELECT ${importRowColumns} FROM import_rows ORDER BY id;
DROP TABLE import_rows;
DROP TABLE import_batches;
ALTER TABLE import_batches_v22 RENAME TO import_batches;
ALTER TABLE import_rows_v22 RENAME TO import_rows;
CREATE INDEX idx_import_rows_account ON import_rows(account_id);
CREATE INDEX idx_import_rows_key ON import_rows(account_number, row_key);
CREATE INDEX idx_import_rows_batch ON import_rows(batch_id);
CREATE INDEX idx_import_rows_transaction ON import_rows(transaction_id);
CREATE INDEX idx_import_rows_refund ON import_rows(refund_id);`;

const undoVersion23TripCostLines = `DROP INDEX trip_cost_lines_category;
DROP INDEX trip_cost_lines_cost;
DROP TABLE trip_cost_lines;`;

const tripCostColumns = 'id, trip_id, date, description, category_id, amount, currency, rate_to_base, paid_by';

const undoVersion23TripCosts = `CREATE TABLE trip_costs_v22 (
    id INTEGER PRIMARY KEY,
    trip_id INTEGER NOT NULL REFERENCES trips(id) ON DELETE CASCADE,
    date TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    category_id INTEGER NOT NULL REFERENCES categories(id),
    amount INTEGER NOT NULL CHECK (amount > 0),
    currency TEXT NOT NULL REFERENCES currencies(code),
    rate_to_base REAL NOT NULL,
    paid_by INTEGER REFERENCES trip_participants(id) ON DELETE SET NULL
);
INSERT INTO trip_costs_v22 (${tripCostColumns}) SELECT ${tripCostColumns} FROM trip_costs ORDER BY id;
DROP TABLE trip_costs;
ALTER TABLE trip_costs_v22 RENAME TO trip_costs;
CREATE INDEX trip_costs_trip ON trip_costs(trip_id);`;

const undoVersion23 = [undoVersion23BankCategories, undoVersion23ImportTables, undoVersion23TripCostLines, undoVersion23TripCosts].join('\n');

function downgradeToVersion7(path: string, asset: number, descriptions: string[]) {
  const db = new DatabaseSync(path);
  try {
    const placeholders = descriptions.map(() => '?').join(', ');
    db.prepare(`UPDATE transaction_lines SET asset_id = ? WHERE transaction_id IN (SELECT id FROM transactions WHERE description IN (${placeholders}))`).run(asset, ...descriptions);
    db.exec(`PRAGMA foreign_keys = OFF;
      ${undoVersion23}
      ${undoVersion22}
      ${undoVersion21}
      ${undoVersion11}
      ${undoVersion20}
      PRAGMA foreign_keys = ON;
      DROP INDEX idx_categories_fuel;
      ALTER TABLE categories DROP COLUMN fuel;
      ALTER TABLE vehicle_reminders DROP COLUMN acknowledged_status;
      DROP TABLE vehicle_readings;
      ALTER TABLE assets DROP COLUMN created_at;
      DROP INDEX idx_assets_account;
      ALTER TABLE assets DROP COLUMN account_id;
      ALTER TABLE assets DROP COLUMN investment_type_id;
      ALTER TABLE assets DROP COLUMN purchase_transaction_id;
      DROP TABLE investment_types;
      DROP TABLE refund_payouts;
      DROP TABLE refund_lines;
      DROP TABLE refunds;
      DROP TABLE bill_acknowledgements;
      DELETE FROM categories WHERE scope <> 'general';
      ALTER TABLE categories DROP COLUMN scope;
      ${accountMovementsV7}
      ${lineValuesV7}
      ALTER TABLE asset_valuations DROP COLUMN included_moves;
      DELETE FROM categories WHERE kind = 'income' AND name IN ('Dividends', 'Dywidendy');
      PRAGMA user_version = 7;`);
    expect(db.prepare('PRAGMA foreign_key_check').all()).toEqual([]);
  } finally {
    db.close();
  }
}

interface StoredLine {
  description: string;
  amount: number;
  category: string;
  scope: string;
}

function storedLines(path: string) {
  const db = new DatabaseSync(path, { readOnly: true });
  try {
    return db
      .prepare(
        `SELECT t.description AS description, l.amount AS amount, c.name AS category, c.scope AS scope
         FROM transaction_lines l JOIN transactions t ON t.id = l.transaction_id JOIN categories c ON c.id = l.category_id ORDER BY t.description`,
      )
      .all() as unknown as StoredLine[];
  } finally {
    db.close();
  }
}

function readVersion(path: string) {
  const db = new DatabaseSync(path, { readOnly: true });
  try {
    const version = (db.prepare('PRAGMA user_version').get() as { user_version: number }).user_version;
    const transactions = (db.prepare('SELECT COUNT(*) AS n FROM transactions').get() as { n: number }).n;
    return { version, transactions };
  } finally {
    db.close();
  }
}

test('PCAT-01 Quick add with a property offers only property categories; the amount lands in the budget "Properties" row and in the KPI expenses (BBB-086)', async ({ page }) => {
  await startWithAccount(page);
  await setModule(page, true);
  await enableBudget(page);
  const flat = await createProperty(page, 'Flat');
  await spend(page, await accountId(page, 'PKO'), 'Kitchen', 100_000, await categoryId(page, 'Repairs', 'property'), flat);

  await page.getByRole('navigation').getByRole('button', { name: /Add/ }).click();
  const dialog = quickAdd(page);
  await expect(dialog.getByRole('button', { name: 'Food', exact: true })).toBeVisible();
  await expect(dialog.getByText(/^Edit categories$/)).toHaveCount(0);
  expect(await offered(dialog)).toEqual([...generalExpenses].sort());
  await dialog.getByRole('combobox', { name: /^Property/ }).selectOption({ label: 'Flat' });
  await expect(dialog.getByRole('button', { name: 'Food', exact: true })).toHaveCount(0);
  expect(await offered(dialog)).toEqual([...propertyDefaults].sort());
  await fillTransaction(page, { amount: '250', category: 'Electricity', description: 'Power' });
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog).toBeHidden();
  await addTransaction(page, { amount: '40', category: 'Food', description: 'Bread' });
  await expect(kpi(page, 'Expenses')).toHaveText(/1,290/);

  await goTo(page, 'Budget');
  await expect.poll(() => expenseRows(page).then((rows) => rows[0])).toEqual(['Properties', expect.stringMatching(/1,250/)]);
  const rows = await expenseRows(page);
  expect(rows.map((r) => r[0])).toEqual(['Properties', ...generalExpenses]);
  expect(rows.find((r) => r[0] === 'Food')![1]).toMatch(/40/);
  const plan = page.getByLabel('Plan: Properties', { exact: true });
  await plan.fill('2000');
  await plan.press('Tab');
  await expect(plan).toHaveValue('2000.00');
  const stored = await invoke<{ name: string; scope: string; planned: number | null; actual: number }[]>(page, 'budget', { month: today.slice(0, 7) });
  expect(stored.filter((r) => r.scope !== 'general').map((r) => [r.name, r.scope, r.planned, r.actual])).toEqual([['Properties', 'property_group', 200_000, 125_000]]);
});

test('PCAT-03 a fresh profile has the Properties group row and the ten property defaults next to the unchanged general list; the same editor opens from the Properties page (BBB-086)', async ({ page }) => {
  await startWithAccount(page);
  await openFinanceSettings(page);
  await openFinanceSection(page, 'General categories');
  await expect(editorCard(page, 'Categories').locator('.cats .cat .name')).toHaveText(generalExpenses);
  await expect(editorCard(page, 'Expense categories for properties')).toHaveCount(0);

  await setModule(page, true);
  await openFinanceSettings(page);
  await openFinanceSection(page, 'General categories');
  await openFinanceSection(page, 'Property categories');
  await expect(editorCard(page, 'Categories').locator('.cats .cat .name')).toHaveText(generalExpenses);
  const card = editorCard(page, 'Expense categories for properties');
  const group = card.locator('.cat.group');
  await expect(group.locator('.name')).toHaveText('Properties');
  await expect(group.getByRole('button')).toHaveCount(1);
  await expect(group.getByRole('button', { name: 'Rename: Properties', exact: true })).toBeVisible();
  await expect(group.getByRole('combobox')).toHaveCount(0);
  await expect(card.locator('.cats .cat .name')).toHaveText(propertyDefaults);
  for (const name of propertyDefaults) {
    await expect(card.getByRole('combobox', { name, exact: true })).toHaveValue(name === 'Equipment' || name === 'Repairs' ? 'capital' : 'operating');
  }

  await goTo(page, 'Properties');
  await page.getByRole('button', { name: 'Expense categories for properties', exact: true }).click();
  const dialog = page.getByRole('dialog', { name: 'Expense categories for properties', exact: true });
  await expect(dialog).toBeVisible();
  await expect(dialog.locator('.cat.group .name')).toHaveText('Properties');
  await expect(dialog.locator('.cats .cat .name')).toHaveText(propertyDefaults);
});

test('PCAT-04 an existing version 7 profile opens after the update: a before-0008 backup is written and a property line on a general category moves to the property category of the same name, money unchanged (BBB-086)', async ({ app }) => {
  let page = app.page;
  await startWithAccount(page);
  await setModule(page, true);
  await enableBudget(page);
  const flat = await createProperty(page, 'Flat');
  const account = await accountId(page, 'PKO');
  const generalElectricity = await invoke<number>(page, 'create_category', { kind: 'expense', name: 'Electricity', expenseClass: 'operating' });
  await spend(page, account, 'Power', 12_345, generalElectricity, null);
  await spend(page, account, 'Fees', 5_000, await categoryId(page, 'Bills', 'general'), null);
  await addTransaction(page, { amount: '40', category: 'Food', description: 'Bread' });
  const expensesBefore = normalise(await kpi(page, 'Expenses').innerText());
  expect(expensesBefore).toMatch(/213/);
  await app.close();

  const path = profileDb(app);
  downgradeToVersion7(path, flat, ['Power', 'Fees']);
  expect(readVersion(path)).toEqual({ version: 7, transactions: 3 });
  const backups = profileFolder(app, 'backups');
  const before = (() => {
    try {
      return readdirSync(backups);
    } catch {
      return [];
    }
  })();
  expect(before.filter((f) => f.includes('before-0008'))).toEqual([]);

  await app.launch();
  await openProfileAfterRestart(app);
  page = app.page;
  await expect(page.getByRole('alert')).toHaveCount(0);
  await expect(kpi(page, 'Expenses')).toHaveText(expensesBefore);
  await goTo(page, 'Transactions');
  const meta = (description: string) => page.locator('button.row').filter({ has: page.locator('.what strong', { hasText: new RegExp(`^${description}$`) }) }).locator('.what small');
  await expect(meta('Power')).toHaveText('Electricity · Flat');
  await expect(meta('Fees')).toHaveText('Bills · Flat');
  await expect(meta('Bread')).toHaveText('Food');
  await goTo(page, 'Budget');
  await expect.poll(() => expenseRows(page).then((rows) => rows[0])).toEqual(['Properties', expect.stringMatching(/173/)]);
  await app.close();

  const created = readdirSync(backups).filter((f) => /^backup-.+-before-0008\.db$/.test(f));
  expect(created).toHaveLength(1);
  expect(readVersion(join(backups, created[0]))).toEqual({ version: 7, transactions: 3 });
  expect(readVersion(path)).toEqual({ version: latestVersion, transactions: 3 });
  expect(storedLines(path)).toEqual([
    { description: 'Bread', amount: 4_000, category: 'Food', scope: 'general' },
    { description: 'Fees', amount: 5_000, category: 'Bills', scope: 'property' },
    { description: 'Power', amount: 12_345, category: 'Electricity', scope: 'property' },
  ]);
  const db = new DatabaseSync(path, { readOnly: true });
  try {
    const electricity = db.prepare("SELECT scope, (SELECT COUNT(*) FROM transaction_lines l WHERE l.category_id = c.id) AS lines FROM categories c WHERE name = 'Electricity' ORDER BY scope").all();
    expect(electricity).toEqual([
      { scope: 'general', lines: 0 },
      { scope: 'property', lines: 1 },
    ]);
  } finally {
    db.close();
  }
});
