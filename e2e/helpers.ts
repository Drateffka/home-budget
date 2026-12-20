import { readFileSync } from 'node:fs';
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
  await page.getByRole('navigation').getByRole('link', { name: new RegExp(`^${escapeRegExp(name)}( \\(.+\\))?$`) }).click();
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

export async function openBankImport(page: Page, language: 'English' | 'Polski' = 'English') {
  const english = language === 'English';
  await goTo(page, english ? 'Transactions' : 'Transakcje');
  await page.getByRole('link', { name: english ? 'Import from file' : 'Importuj z pliku', exact: true }).click();
  await expect(page.getByRole('heading', { level: 1, name: english ? 'Bank import' : 'Import z banku', exact: true })).toBeVisible();
}

export async function chooseBankFiles(page: Page, bank: string, language: 'English' | 'Polski' = 'English') {
  await page.getByRole('radiogroup', { name: 'Bank', exact: true }).getByRole('radio', { name: bank, exact: true }).click();
  await page.getByRole('button', { name: language === 'English' ? 'Choose files' : 'Wybierz pliki', exact: true }).click();
}

export function monthInText(month: string, language: 'English' | 'Polski' = 'English') {
  const [year, mon] = month.split('-').map(Number);
  return new Intl.DateTimeFormat(language === 'English' ? 'en-GB' : 'pl-PL', { month: 'long', year: 'numeric' }).format(new Date(year, mon - 1, 1));
}

export function periodSelect(page: Page) {
  return page.locator('header').getByRole('combobox', { name: /^(Period|Okres)$/ });
}

export async function stepBackToMonth(page: Page, month: string) {
  const target = `month:${month}`;
  for (let step = 0; step < 36 && (await periodSelect(page).inputValue()) !== target; step++) {
    await page.locator('header').getByRole('button', { name: /^(Previous month|Poprzedni miesiąc)$/ }).click();
  }
  await expect(periodSelect(page)).toHaveValue(target);
}

export async function choosePeriod(page: Page, period: string) {
  const value = period === 'last12' ? 'last12' : period.length === 4 ? `year:${period}` : `month:${period}`;
  await periodSelect(page).selectOption(value);
  await expect(periodSelect(page)).toHaveValue(value);
}

export async function enableBudget(page: Page, language: 'English' | 'Polski' = 'English') {
  await goTo(page, language === 'English' ? 'Settings' : 'Ustawienia');
  const toggle = page.getByRole('checkbox', { name: language === 'English' ? /^Budget/ : /^Budżet/ });
  await toggle.check();
  await expect(toggle).toBeChecked();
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

export async function openFinanceSettings(page: Page, language: 'English' | 'Polski' = 'English') {
  const english = language === 'English';
  await goTo(page, english ? 'Settings' : 'Ustawienia');
  const sections = page.getByRole('group', { name: english ? 'Settings sections' : 'Części ustawień' });
  await expect(sections.getByRole('link', { name: english ? 'App' : 'Aplikacja', exact: true })).toHaveAttribute('aria-current', 'page');
  const finances = sections.getByRole('link', { name: english ? 'Finances' : 'Finanse', exact: true });
  await finances.click();
  await expect(finances).toHaveAttribute('aria-current', 'page');
}

export function financeSectionToggle(page: Page, name: string) {
  return page.locator('.panel-head').getByRole('button', { name, exact: true });
}

export async function openFinanceSection(page: Page, name: string) {
  const toggle = financeSectionToggle(page, name);
  await expect(toggle).toBeVisible();
  if ((await toggle.getAttribute('aria-expanded')) !== 'true') await toggle.click();
  await expect(toggle).toHaveAttribute('aria-expanded', 'true');
}

export type FiltersTitle = 'Transaction filters' | 'Summary filters';

export function filtersButton(page: Page) {
  return page.getByRole('button', { name: /^Filters( · \d+)?$/ });
}

export function activeFilters(page: Page) {
  return page.getByRole('group', { name: 'Active filters' });
}

export function filterNote(page: Page) {
  return page.locator('p.note[aria-live="polite"]');
}

export async function openFilters(page: Page, title: FiltersTitle) {
  await filtersButton(page).click();
  const panel = page.getByRole('dialog', { name: title, exact: true });
  await expect(panel).toBeVisible();
  return panel;
}

export async function closeFilters(page: Page) {
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog', { name: /^(Transaction|Summary) filters$/ })).toHaveCount(0);
}

export async function chooseFilterProperty(page: Page, title: FiltersTitle, label: string) {
  const panel = await openFilters(page, title);
  await panel.getByRole('group', { name: 'Property', exact: true }).getByRole('radio', { name: label, exact: true }).check();
  await closeFilters(page);
}
