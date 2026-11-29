import { readFileSync } from 'node:fs';
import type { DatabaseSync } from 'node:sqlite';
import { expect, type Page } from '@playwright/test';
import type { App } from './fixtures';

export function isoDate(date: Date): string {
  return `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, '0')}-${String(date.getDate()).padStart(2, '0')}`;
}

export function firstOfMonth(monthsAgo: number): string {
  const now = new Date();
  return isoDate(new Date(now.getFullYear(), now.getMonth() - monthsAgo, 1));
}

export async function startApp(page: Page, language: 'English' | 'Polski' = 'English') {
  await page.getByRole('radio', { name: language }).click();
  await page.getByRole('button', { name: language === 'English' ? "Let's go" : 'Zaczynamy' }).click();
  await skipOnboarding(page, language);
}

export function wizard(page: Page) {
  return page.locator('form.wizard');
}

export async function skipOnboarding(page: Page, language: 'English' | 'Polski' = 'English') {
  const english = language === 'English';
  await expect(wizard(page).getByText(english ? 'Step 2 of 4' : 'Krok 2 z 4')).toBeVisible();
  await wizard(page).getByRole('button', { name: english ? 'Next' : 'Dalej' }).click();
  await expect(wizard(page).getByText(english ? 'Step 3 of 4' : 'Krok 3 z 4')).toBeVisible();
  await wizard(page).getByRole('button', { name: english ? 'Skip for now' : 'Pomiń na razie' }).click();
  await expect(page.getByRole('heading', { level: 1, name: english ? 'Accounts & rates' : 'Konta i kursy' })).toBeVisible();
  await expect(page.getByRole('form', { name: english ? 'New account' : 'Nowe konto' })).toHaveCount(0);
}

export async function goTo(page: Page, name: string) {
  await page.getByRole('navigation').getByRole('link', { name, exact: true }).click();
}

export interface AccountData {
  name: string;
  currency?: string;
  balance?: string;
  type?: string;
}

export async function createAccount(page: Page, account: AccountData) {
  const form = page.getByRole('form', { name: 'New account' });
  if (!(await form.isVisible())) await page.getByRole('button', { name: 'New account' }).click();
  await form.getByLabel('Name').fill(account.name);
  if (account.type) await form.getByLabel('Type').selectOption({ label: account.type });
  if (account.currency) await form.getByLabel('Currency').selectOption(account.currency);
  if (account.balance) await form.getByLabel('Opening balance').fill(account.balance);
  await form.getByRole('button', { name: 'Save' }).click();
}

export async function startWithAccount(page: Page, account: AccountData = { name: 'PKO', balance: '1000' }) {
  await startApp(page);
  await createAccount(page, account);
  await expect(page.getByRole('form', { name: 'New account' })).toBeHidden();
}

export interface TransactionData {
  kind?: 'Expense' | 'Income' | 'Transfer';
  amount: string;
  category?: string;
  date?: string;
  description?: string;
  repeat?: string;
  auto?: boolean;
}

export function quickAdd(page: Page) {
  return page.getByRole('dialog', { name: /New transaction|Edit transaction/ });
}

export async function addTransaction(page: Page, tx: TransactionData) {
  await page.getByRole('navigation').getByRole('button', { name: /Add/ }).click();
  const dialog = quickAdd(page);
  await fillTransaction(page, tx);
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog).toBeHidden();
}

export async function fillTransaction(page: Page, tx: TransactionData) {
  const dialog = quickAdd(page);
  if (tx.kind) await dialog.getByRole('tab', { name: tx.kind }).click();
  await dialog.getByLabel('Amount').fill(tx.amount);
  if (tx.category) {
    const chip = dialog.getByRole('button', { name: tx.category, exact: true });
    const option = dialog.getByLabel('Other categories').locator('option').filter({ hasText: new RegExp(`^${escapeRegExp(tx.category)}$`) });
    await expect(chip.or(option).first()).toBeAttached();
    if (await chip.count()) await chip.click();
    else await dialog.getByLabel('Other categories').selectOption({ label: tx.category });
  }
  if (tx.date) await dialog.getByLabel('Date').fill(tx.date);
  if (tx.description) await dialog.getByLabel('Description').fill(tx.description);
  if (tx.repeat) await dialog.getByLabel('Repeat').selectOption({ label: tx.repeat });
  if (tx.auto) await dialog.getByRole('checkbox').check();
}

export function kpi(page: Page, name: string) {
  return page.locator('header .kpi').filter({ has: page.locator('.name', { hasText: name }) }).locator('.value');
}

function escapeRegExp(text: string) {
  return text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
}

export interface ProfileEntry {
  id: string;
  name: string;
  avatar: string;
  created: string;
}

export interface Registry {
  profiles: ProfileEntry[];
  last_profile: string | null;
  show_picker?: boolean;
}

export function readRegistry(app: App): Registry {
  return JSON.parse(readFileSync(app.file('profiles.json'), 'utf-8'));
}

export function lastProfile(app: App): ProfileEntry {
  const registry = readRegistry(app);
  const profile = registry.profiles.find((p) => p.id === registry.last_profile);
  if (!profile) throw new Error('profiles.json has no last_profile');
  return profile;
}

export function profileFolder(app: App, name: 'backups' | 'export', id: string = lastProfile(app).id) {
  return app.file('Bad Boy Budget', name, id);
}

export function pickerHeading(page: Page) {
  return page.getByRole('heading', { level: 1, name: /^(Who is budgeting today\?|Kto dziś budżetuje\?)$/ });
}

export function profileTile(page: Page, name: string) {
  return page.getByRole('button', { name, exact: true });
}

export async function openProfile(page: Page, name: string) {
  await expect(pickerHeading(page)).toBeVisible();
  await profileTile(page, name).click();
  await expect(page.getByRole('navigation')).toBeVisible();
  await expect(pickerHeading(page)).toHaveCount(0);
}

export async function openProfileAfterRestart(app: App, name: string = lastProfile(app).name) {
  await openProfile(app.page, name);
}

const disposalColumns = ['disposal', 'sale_price', 'sale_account_id', 'sale_transaction_id', 'disposal_note'];

export function dropDisposalColumns(db: DatabaseSync) {
  const { sql } = db.prepare("SELECT sql FROM sqlite_master WHERE type = 'table' AND name = 'assets'").get() as { sql: string };
  const cut = sql.search(/,\s*disposal\s+TEXT/);
  if (cut < 0) throw new Error(`assets has no disposal columns: ${sql}`);
  const columns = (db.prepare('PRAGMA table_info(assets)').all() as { name: string }[]).map((c) => c.name).filter((name) => !disposalColumns.includes(name));
  db.exec('PRAGMA foreign_keys = OFF');
  db.exec('PRAGMA legacy_alter_table = ON');
  db.exec(`${sql.slice(0, cut).replace(/^CREATE TABLE "?assets"?/, 'CREATE TABLE assets_v4')})`);
  db.exec(`INSERT INTO assets_v4 (${columns.join(', ')}) SELECT ${columns.join(', ')} FROM assets`);
  db.exec('DROP TABLE assets');
  db.exec('ALTER TABLE assets_v4 RENAME TO assets');
  db.exec('PRAGMA legacy_alter_table = OFF');
  db.exec('PRAGMA foreign_keys = ON');
  return columns;
}

export function confirmation(page: Page) {
  return page.getByRole('alertdialog');
}

export interface ConfirmExpectation {
  title?: string | RegExp;
  message?: string | RegExp;
  button?: string;
}

const cancelName = /^(Cancel|Anuluj)$/;

export async function answerConfirm(page: Page, accept: boolean, expected: ConfirmExpectation = {}) {
  const dialog = confirmation(page);
  await expect(dialog).toBeVisible();
  if (expected.title) await expect(dialog).toHaveAccessibleName(expected.title);
  if (expected.message) await expect(dialog).toHaveAccessibleDescription(expected.message);
  await expect(dialog.getByRole('button')).toHaveCount(2);
  const confirmButton = expected.button ? dialog.getByRole('button', { name: expected.button, exact: true }) : dialog.getByRole('button').last();
  await expect(confirmButton).toBeVisible();
  await (accept ? confirmButton : dialog.getByRole('button', { name: cancelName })).click();
  await expect(dialog).toHaveCount(0);
}

export function acceptConfirm(page: Page, expected: ConfirmExpectation = {}) {
  return answerConfirm(page, true, expected);
}

export function cancelConfirm(page: Page, expected: ConfirmExpectation = {}) {
  return answerConfirm(page, false, expected);
}
