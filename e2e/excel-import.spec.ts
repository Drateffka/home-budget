import { createHash } from 'node:crypto';
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { DatabaseSync } from 'node:sqlite';
import type { Locator, Page } from '@playwright/test';
import { test, expect, type App } from './fixtures';
import { goTo, lastProfile, openFinanceSection, openFinanceSettings, readRegistry, startApp } from './helpers';
import { workbook, type SheetData, type TableData, type Value } from './excel-workbook';

test.describe.configure({ timeout: 90_000 });
test.use({ actionTimeout: 8_000 });

const year = '2025';
const day = (date: string) => ({ date: `${year}-${date}` });
const profileName = 'Excel Test';
const excelButton = 'Import old Excel file';

interface MonthData {
  sheet: string;
  income?: Value[][];
  expenses?: Value[][];
  transfers?: Value[][];
  closing?: Value[][];
  incomePlans?: Value[][];
  expensePlans?: Value[][];
  transferHeaders?: string[];
}

function monthSheet(index: number, month: MonthData): SheetData {
  const tables: TableData[] = [
    { name: `przych_szcz_m${index}`, headers: ['Opis', 'Kategoria', 'Data', 'Dokąd', 'Kwota'], rows: month.income ?? [] },
    { name: `wydatki_szcz_m${index}`, headers: ['Opis', 'Kategoria', 'Data', 'Skąd', 'Kwota', 'Osoba'], rows: month.expenses ?? [] },
    {
      name: `transfery_m${index}`,
      headers: month.transferHeaders ?? ['Opis', 'Typ', 'Data', 'Skąd', 'Dokąd', 'Kwota', 'Kurs', 'Kwota - dokąd'],
      rows: month.transfers ?? [],
    },
    { name: `konta_m${index}`, headers: ['Nazwa', 'BO', 'BZ'], rows: month.closing ?? [] },
    { name: `przychody_m${index}_pods`, headers: ['Kategoria', 'Plan'], rows: month.incomePlans ?? [] },
    { name: `wydatki_m${index}_pods`, headers: ['Kategoria', 'Plan'], rows: month.expensePlans ?? [] },
  ];
  return { name: month.sheet, tables };
}

function budgetFile(options: { brokenTransfers?: boolean } = {}) {
  const lists: SheetData = {
    name: 'Meta',
    tables: [
      {
        name: 'financial_products',
        headers: ['Nazwa', 'Typ', 'Waluta', 'Uwagi'],
        rows: [
          ['Account A', 'Type A', 'PLN', 'Note A'],
          ['Account B', 'Type B', 'PLN', null],
          ['Account X', 'Type X', 'XTS', null],
        ],
      },
      { name: 'revenues', headers: ['Przychody'], rows: [['Income A']] },
      { name: 'expenses', headers: ['Wydatki'], rows: [['Expense A'], ['Expense B']] },
      { name: 'exchange_rates', headers: ['Waluta', 'Kurs'], rows: [['PLN', 1], ['XTS', 2.5]] },
    ],
  };
  const summary: SheetData = {
    name: 'Podsumowanie',
    tables: [{ name: 'Konta_podsumowanie', headers: ['Nazwa', 'BO'], rows: [['Account A', 1000], ['Account B', 500], ['Account X', 0]] }],
  };
  const months: MonthData[] = [
    {
      sheet: 'Styczeń',
      income: [['Salary', 'Income A', day('01-10'), 'Account A', 3000]],
      expenses: [['Shop A', 'Expense A', day('01-12'), 'Account A', 200, null], ['Shop B', 'Expense B', day('01-15'), 'Account B', 50, null]],
      transfers: [['Move X', null, day('01-20'), 'Account A', 'Account X', 250, null, 100]],
      closing: [['Account A', 1000, 3550], ['Account B', 500, 450], ['Account X', 0, 100]],
      incomePlans: [['Income A', 3000]],
      expensePlans: [['Expense A', 400], ['Suma', 400]],
    },
    {
      sheet: 'Styczen',
      expenses: [['Shop C', 'Expense A', day('01-25'), 'Account B', 30, null], ['Zero row', 'Expense A', day('01-26'), 'Account B', 0, null]],
      expensePlans: [['Expense B', 150]],
    },
    {
      sheet: 'Luty',
      expenses: [['Shop D', 'Expense A', day('02-05'), 'Account A', 100, null]],
      closing: [['Account A', 3550, 3450], ['Account B', 420, 420], ['Account X', 100, 100]],
      expensePlans: [['Expense A', 400]],
      transferHeaders: options.brokenTransfers ? ['Opis', 'Typ', 'Data', 'Skąd', 'Dokąd', 'Kwota', 'Kurs'] : undefined,
    },
  ];
  return workbook([{ name: 'Notes', tables: [] }, lists, summary, ...months.map((month, index) => monthSheet(index + 1, month))]);
}

function sha256(path: string) {
  return createHash('sha256').update(readFileSync(path)).digest('hex');
}

async function startWithDialogPath(app: App, path: string) {
  app.env.BBB_E2E_DIALOG_PATH = path;
  await app.restart();
  await startApp(app.page);
}

function prepareFiles(app: App, options: { brokenTransfers?: boolean } = {}) {
  mkdirSync(app.file('excel'));
  const original = app.file('excel', 'budget.xlsx');
  const copy = app.file('excel', 'budget-copy.xlsx');
  writeFileSync(original, budgetFile(options));
  copyFileSync(original, copy);
  return { original, copy, originalHash: sha256(original) };
}

function summaryDialog(page: Page) {
  return page.getByRole('dialog', { name: 'Old Excel file import', exact: true });
}

function reportDialog(page: Page) {
  return page.getByRole('dialog', { name: 'Import report', exact: true });
}

function excelCard(page: Page) {
  return page.getByRole('region', { name: 'Old Excel file import', exact: true });
}

async function openExcelImport(page: Page) {
  await goTo(page, 'Settings');
  await expect(excelCard(page)).toHaveCount(0);
  await expect(page.getByRole('button', { name: excelButton, exact: true })).toHaveCount(0);
  await openFinanceSettings(page);
  await openFinanceSection(page, 'Old Excel file import');
  await expect(page.getByText('Last import report', { exact: true })).toHaveCount(0);
  const button = excelCard(page).getByRole('button', { name: excelButton, exact: true });
  await expect(button).toBeEnabled();
  await expect(excelCard(page).getByText("The import always creates a new profile. The current profile doesn't change.", { exact: true })).toBeVisible();
  await button.click();
}

async function expectExcelCardFits(page: Page) {
  const button = excelCard(page).getByRole('button', { name: excelButton, exact: true });
  await button.scrollIntoViewIfNeeded();
  await expect(button).toBeInViewport({ ratio: 1 });
  const layout = await excelCard(page).evaluate((card) => {
    const button = card.querySelector('button')!.getBoundingClientRect();
    const box = card.getBoundingClientRect();
    return {
      gapRight: box.right - parseFloat(getComputedStyle(card).paddingRight) - button.right,
      cardSideways: card.scrollWidth - card.clientWidth,
      pageSideways: document.documentElement.scrollWidth - window.innerWidth,
    };
  });
  expect(Math.abs(layout.gapRight)).toBeLessThanOrEqual(1);
  expect(layout.cardSideways).toBeLessThanOrEqual(0);
  expect(layout.pageSideways).toBeLessThanOrEqual(0);
}

async function summaryCounts(dialog: Locator) {
  return dialog.locator('dl.counts dt').evaluateAll((labels) => Object.fromEntries(labels.map((label) => [label.textContent!.trim(), label.nextElementSibling!.textContent!.trim()])));
}

async function expectBalances(page: Page, expected: Record<string, string>) {
  await goTo(page, 'Accounts & rates');
  const shown = () =>
    page
      .locator('.card.account')
      .evaluateAll((cards) =>
        Object.fromEntries(cards.map((card) => [card.querySelector('.top strong')!.textContent!.trim(), card.querySelector('.balance')!.textContent!.replace(/\s+/g, ' ').trim()])),
      );
  await expect.poll(shown).toEqual(expected);
}

async function expectFits(page: Page, dialog: Locator, buttons: Locator[], scrolling: 'none' | 'report') {
  const layout = await dialog.evaluate((element) => {
    const body = element.querySelector('.body');
    const warnings = element.querySelector('.warnings ul');
    return {
      warningsOverflow: warnings ? warnings.scrollHeight - warnings.clientHeight : 0,
      pageSideways: document.documentElement.scrollWidth - window.innerWidth,
      dialogSideways: element.scrollWidth - element.clientWidth,
      bodyOverflow: body ? body.scrollHeight - body.clientHeight : 0,
    };
  });
  expect(layout.pageSideways).toBeLessThanOrEqual(0);
  expect(layout.dialogSideways).toBeLessThanOrEqual(0);
  if (scrolling === 'none') expect.soft(layout.warningsOverflow, `warnings list scrolls at ${page.viewportSize()!.width}x${page.viewportSize()!.height}`).toBeLessThanOrEqual(1);
  if (scrolling === 'none') expect.soft(layout.bodyOverflow, `summary text scrolls at ${page.viewportSize()!.width}x${page.viewportSize()!.height}`).toBeLessThanOrEqual(1);
  const viewport = page.viewportSize()!;
  for (const button of buttons) {
    await expect(button).toBeVisible();
    const box = (await button.boundingBox())!;
    expect(box.x).toBeGreaterThanOrEqual(0);
    expect(box.y).toBeGreaterThanOrEqual(0);
    expect(box.x + box.width).toBeLessThanOrEqual(viewport.width);
    expect(box.y + box.height).toBeLessThanOrEqual(viewport.height);
  }
}

function storedData(app: App) {
  const db = new DatabaseSync(app.file('profiles', lastProfile(app).id, 'budget.db'), { readOnly: true });
  try {
    const all = (sql: string) => db.prepare(sql).all().map((row) => Object.values(row));
    return {
      accounts: all(
        `SELECT a.name, a.currency, a.opening_date, a.opening_balance + COALESCE((SELECT SUM(m.delta) FROM account_movements m WHERE m.account_id = a.id), 0), a.archived_at
         FROM accounts a ORDER BY a.name`,
      ),
      currencies: all("SELECT code, is_base FROM currencies WHERE is_base = 1 OR code = 'XTS' ORDER BY code"),
      rates: all("SELECT currency, date, rate, source FROM exchange_rates WHERE currency = 'XTS'"),
      transfers: all(
        `SELECT t.date, a.name AS from_account, b.name AS to_account, t.amount, t.amount_to, t.rate_to_base FROM transactions t
         JOIN accounts a ON a.id = t.account_id JOIN accounts b ON b.id = t.to_account_id WHERE t.kind = 'transfer'`,
      ),
      counts: all("SELECT kind, COUNT(*) FROM transactions GROUP BY kind ORDER BY kind"),
      plans: all('SELECT b.month, c.kind, c.name, b.planned FROM budgets b JOIN categories c ON c.id = b.category_id ORDER BY b.month, c.kind, c.name'),
      categories: all("SELECT kind, name FROM categories WHERE archived_at IS NULL AND name IN ('Income A', 'Expense A', 'Expense B') ORDER BY kind, name"),
    };
  } finally {
    db.close();
  }
}

const expectedCounts = { Accounts: '3', Categories: '3', Currencies: '2', Months: '3', Income: '1', Expenses: '5', Transfers: '1', 'Budget plans': '4' };
const repeatedMonthWarning = 'Several sheets are for the same month (01/2025): "Styczeń", "Styczen". The import includes all of them, so a copied sheet counts twice.';
const yearWarning = 'The year of the months in the sheet names was taken from the row dates: 2025';

test('EXI-01 an invented workbook imports into a new profile: summary with the repeated-month and year warnings and no NBP note, exact balances, plans and a two-currency transfer without NBP, a five-part report that is saved to a copy and shows again in the closed Last import report section of the Import view in the new profile; the import starts from Settings, and a normal profile has no Excel section on its Import page (BBB-062, BBB-108, BBB-111)', async ({ app }) => {
  const { original, copy, originalHash } = prepareFiles(app);
  await startWithDialogPath(app, copy);
  const page = app.page;
  await openExcelImport(page);

  const summary = summaryDialog(page);
  await expect(summary).toBeVisible();
  expect(await summaryCounts(summary)).toEqual(expectedCounts);
  await expect(summary.locator('.warnings li')).toHaveText([repeatedMonthWarning, yearWarning]);
  await expect(summary.getByText(/^Only currencies and dates are sent to NBP/)).toHaveCount(0);
  await expect(summary.getByRole('textbox', { name: 'Profile name' })).toHaveValue('budget-copy');
  await summary.getByRole('textbox', { name: 'Profile name' }).fill(profileName);
  await summary.getByRole('button', { name: 'Import', exact: true }).click();

  const report = reportDialog(page);
  await expect(report).toBeVisible();
  await expect(summary).toHaveCount(0);
  await expect(page.getByRole('status').filter({ hasText: `The file was imported into the new profile ${profileName}.` })).toBeVisible();
  const text = (await report.locator('pre').textContent())!;
  const sections = text.split('\n').filter((line) => /^\d\. /.test(line));
  expect(sections).toEqual(['1. Summary', '2. Not imported', '3. Warnings', '4. Balance check', '5. To check']);
  expect(text).toContain('- File: budget-copy.xlsx');
  expect(text.slice(text.indexOf('2. Not imported'), text.indexOf('3. Warnings'))).not.toContain('Zero row');
  expect(text).toContain(`- ${repeatedMonthWarning}`);
  expect(text).toContain('No differences larger than 0.01.');

  await report.getByRole('button', { name: 'Save as file…', exact: true }).click();
  await expect(page.getByRole('status').filter({ hasText: `Report saved: ${copy}` })).toBeVisible();
  expect(readFileSync(copy, 'utf-8')).toBe(text);
  expect(sha256(original)).toBe(originalHash);
  await report.getByRole('button', { name: 'Close', exact: true }).click();
  await expect(report).toHaveCount(0);

  const registry = readRegistry(app);
  expect(registry.profiles).toHaveLength(2);
  expect(lastProfile(app).name).toBe(profileName);
  await expectBalances(page, { 'Account A': 'PLN 3,450.00', 'Account B': 'PLN 420.00', 'Account X': 'XTS 100.00' });

  await openFinanceSettings(page);
  await openFinanceSection(page, 'Old Excel file import');
  const lastReport = page.locator('details').filter({ has: page.locator('summary', { hasText: 'Last import report' }) });
  await expect(excelCard(page).getByRole('heading', { level: 2 })).toHaveText('Old Excel file import');
  await expect(excelCard(page).getByRole('button', { name: excelButton, exact: true })).toBeVisible();
  await expect(lastReport).toHaveCount(1);
  await expect(lastReport).not.toHaveAttribute('open');
  await expect(lastReport.locator('pre')).toBeHidden();
  await lastReport.locator('summary').click();
  await expect(lastReport.locator('pre')).toBeVisible();
  expect(await lastReport.locator('pre').textContent()).toBe(text);
  await expect(lastReport.getByRole('button', { name: 'Copy', exact: true })).toBeVisible();
  await expect(lastReport.getByRole('button', { name: 'Save as file…', exact: true })).toBeVisible();
  await expect(reportDialog(page)).toHaveCount(0);

  await goTo(page, 'Settings');
  const settingsSections = page.getByRole('group', { name: 'Settings sections' });
  for (const [section, excelButtons] of [
    ['App', 0],
    ['Finances', 1],
  ] as const) {
    await settingsSections.getByRole('link', { name: section, exact: true }).click();
    await expect(settingsSections.getByRole('link', { name: section, exact: true })).toHaveAttribute('aria-current', 'page');
    if (excelButtons > 0) await openFinanceSection(page, 'Old Excel file import');
    await expect(page.getByRole('button', { name: excelButton, exact: true })).toHaveCount(excelButtons);
  }

  await app.close();
  expect(storedData(app)).toEqual({
    accounts: [
      ['Account A', 'PLN', '2025-01-01', 345_000, null],
      ['Account B', 'PLN', '2025-01-01', 42_000, null],
      ['Account X', 'XTS', '2025-01-01', 10_000, null],
    ],
    currencies: [
      ['PLN', 1],
      ['XTS', 0],
    ],
    rates: [['XTS', '2025-01-01', 2.5, 'manual']],
    transfers: [['2025-01-20', 'Account A', 'Account X', 25_000, 10_000, 1]],
    counts: [
      ['expense', 5],
      ['income', 1],
      ['transfer', 1],
    ],
    plans: [
      ['2025-01', 'expense', 'Expense A', 40_000],
      ['2025-01', 'expense', 'Expense B', 15_000],
      ['2025-01', 'income', 'Income A', 300_000],
      ['2025-02', 'expense', 'Expense A', 40_000],
    ],
    categories: [
      ['expense', 'Expense A'],
      ['expense', 'Expense B'],
      ['income', 'Income A'],
    ],
  });
  expect(sha256(original)).toBe(originalHash);
});

test('EXI-02 a workbook without one transfer header is refused with the sheet name; "Choose another file" and Close work and no profile is added (BBB-062)', async ({ app }) => {
  const { original } = prepareFiles(app, { brokenTransfers: true });
  await startWithDialogPath(app, original);
  const page = app.page;
  await openExcelImport(page);
  const refusal = page.getByRole('alertdialog', { name: 'Old Excel file import', exact: true });
  const message = 'The file\'s layout doesn\'t match the template: "transfery_m3.Kwota - dokąd" is missing or repeated (sheet "Luty").';
  await expect(refusal).toHaveAccessibleDescription(message);
  await expect(summaryDialog(page)).toHaveCount(0);
  await refusal.getByRole('button', { name: 'Choose another file', exact: true }).click();
  await expect(refusal).toHaveAccessibleDescription(message);
  await refusal.getByRole('button', { name: 'Close', exact: true }).click();
  await expect(refusal).toHaveCount(0);
  await expect(summaryDialog(page)).toHaveCount(0);
  expect(readRegistry(app).profiles).toHaveLength(1);
});

test('EXI-03 at 1280x650 and 960x640 the Excel card in Settings keeps its button in view and on the right, and the summary and the report fit without sideways scroll and keep their buttons visible; only the report text scrolls (BBB-062, BBB-111)', async ({ app }) => {
  const { original } = prepareFiles(app);
  await startWithDialogPath(app, original);
  const page = app.page;
  const sizes = [
    { width: 1280, height: 650 },
    { width: 960, height: 640 },
  ];
  await openFinanceSettings(page);
  await openFinanceSection(page, 'Old Excel file import');
  for (const size of sizes) {
    await page.setViewportSize(size);
    await expectExcelCardFits(page);
  }
  await openExcelImport(page);
  const summary = summaryDialog(page);
  await expect(summary).toBeVisible();
  await expect(summary.locator('.warnings li')).toHaveCount(2);
  const summaryButtons = [summary.getByRole('button', { name: 'Cancel', exact: true }), summary.getByRole('button', { name: 'Import', exact: true })];
  for (const size of sizes) {
    await page.setViewportSize(size);
    await expectFits(page, summary, summaryButtons, 'none');
  }
  await summaryButtons[1].click();
  const report = reportDialog(page);
  await expect(report).toBeVisible();
  const reportButtons = ['Copy', 'Save as file…', 'Close'].map((name) => report.getByRole('button', { name, exact: true }));
  for (const size of sizes) {
    await page.setViewportSize(size);
    await expectFits(page, report, reportButtons, 'report');
    const text = await report.locator('pre').evaluate((element) => ({ sideways: element.scrollWidth - element.clientWidth, visible: element.clientHeight }));
    expect(text.sideways).toBeLessThanOrEqual(0);
    expect(text.visible).toBeGreaterThan(0);
  }
  await reportButtons[2].click();
  await expect(report).toHaveCount(0);
});
