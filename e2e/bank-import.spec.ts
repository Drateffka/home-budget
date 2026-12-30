import { mkdirSync, writeFileSync } from 'node:fs';
import { delimiter } from 'node:path';
import { DatabaseSync } from 'node:sqlite';
import { crc32, deflateRawSync } from 'node:zlib';
import { test, expect, type App } from './fixtures';
import type { Locator, Page } from '@playwright/test';
import { acceptConfirm, cancelConfirm, fillTransaction, firstOfMonth, goTo, lastProfile, openBankImport, openProfile, quickAdd, skipOnboarding, startApp } from './helpers';

type Invoke = { __TAURI_INTERNALS__: { invoke: (cmd: string, args: unknown) => Promise<unknown> } };

const month = firstOfMonth(1).slice(0, 7);
const earlierMonth = firstOfMonth(2).slice(0, 7);
const ersteMain = '40109000000000000000000001';
const ersteCard = '13109000000000000000000002';
const ersteThird = '83109000000000000000000003';
const aliorMain = '96249000000000000000000001';
const pekaoMain = '46124000000000000000000001';
const outside = '42114000000000000000000001';
const numbers = [ersteMain, ersteCard, ersteThird, aliorMain, pekaoMain, outside];

function bankDate(day: number, separator = '-', inMonth = month) {
  return [String(day).padStart(2, '0'), inMonth.slice(5), inMonth.slice(0, 4)].join(separator);
}

function spaced(number: string) {
  return `${number.slice(0, 2)} ${number.slice(2).match(/.{4}/g)!.join(' ')}`;
}

interface ErsteRow {
  day: number;
  booked?: number;
  month?: string;
  title: string;
  counterparty?: string;
  number?: string;
  amount: string;
}

function ersteCsv(number: string, rows: ErsteRow[]) {
  const header = `${month}-28,${bankDate(1)},'${spaced(number)},JAN TESTOWY UL. PRZYKLADOWA 1,PLN,"0,00","0,00",${rows.length},`;
  const lines = rows.map((row, index) =>
    [bankDate(row.booked ?? row.day, '-', row.month), bankDate(row.day, '-', row.month), row.title, row.counterparty ?? '', row.number ? spaced(row.number) : '', `"${row.amount}"`, '"0,00"', index + 1, ''].join(','),
  );
  return [header, ...lines, ''].join('\n');
}

function aliorCsv(rows: string[]) {
  return [
    `Kryteria transakcji: Okres: ${bankDate(1)} - ${bankDate(28)};Typ transakcji: Uznania/Obciążenia;Produkty: ${aliorMain}, 111111******3333`,
    'Data transakcji;Data księgowania;Nazwa nadawcy;Nazwa odbiorcy;Szczegóły transakcji;Kwota operacji;Waluta operacji;Kwota w walucie rachunku;Waluta rachunku;Numer rachunku nadawcy;Numer rachunku odbiorcy',
    ...rows,
    '',
  ].join('\n');
}

function pekaoCsv(rows: string[]) {
  return [
    'Data księgowania;Data waluty;Nadawca / Odbiorca;Adres nadawcy / odbiorcy;Rachunek źródłowy;Rachunek docelowy;Tytułem;Kwota operacji;Waluta;Numer referencyjny;Typ operacji',
    ...rows,
    '',
  ].join('\n');
}

function zipWithFiles(files: [name: string, text: string][]) {
  const locals: Buffer[] = [];
  const entries: Buffer[] = [];
  let offset = 0;
  for (const [name, text] of files) {
    const fileName = Buffer.from(name);
    const data = Buffer.from(text);
    const packed = deflateRawSync(data);
    const entry = Buffer.alloc(26);
    entry.writeUInt16LE(20, 0);
    entry.writeUInt16LE(8, 4);
    entry.writeUInt16LE(0x21, 8);
    entry.writeUInt32LE(crc32(data), 10);
    entry.writeUInt32LE(packed.length, 14);
    entry.writeUInt32LE(data.length, 18);
    entry.writeUInt16LE(fileName.length, 22);
    const local = Buffer.concat([Buffer.from('PK\x03\x04'), entry, fileName, packed]);
    const place = Buffer.alloc(14);
    place.writeUInt32LE(offset, 10);
    entries.push(Buffer.concat([Buffer.from('PK\x01\x02\x14\x00'), entry, place, fileName]));
    locals.push(local);
    offset += local.length;
  }
  const directory = Buffer.concat(entries);
  const end = Buffer.alloc(22);
  end.write('PK\x05\x06');
  end.writeUInt16LE(files.length, 8);
  end.writeUInt16LE(files.length, 10);
  end.writeUInt32LE(directory.length, 12);
  end.writeUInt32LE(offset, 16);
  return Buffer.concat([...locals, directory, end]);
}

function zipWithOneFile(name: string, text: string) {
  return zipWithFiles([[name, text]]);
}

const revolutEnglishHeader = 'Type,Product,Started Date,Completed Date,Description,Amount,Fee,Currency,State,Balance';
const revolutPolishHeader = 'Rodzaj,Produkt,Data rozpoczęcia,Data zrealizowania,Opis,Kwota,Opłata,Waluta,State,Saldo';

function revolutCsv(header: string, rows: string[]) {
  return [header, ...rows].map((line) => `${line}\n`).join('');
}

function revolutTime(day: number, time: string) {
  return `${month}-${String(day).padStart(2, '0')} ${time}`;
}

async function startWithBankFiles(app: App, ...names: string[]) {
  mkdirSync(app.file('bank-files'));
  const paths = names.map((name) => app.file('bank-files', name));
  app.env.BBB_E2E_DIALOG_PATH = paths.join(delimiter);
  await app.restart();
  await startApp(app.page);
  return paths;
}

async function addAccount(page: Page, account: { name: string; balance: string; type?: string; number?: string; currency?: string }) {
  const form = page.getByRole('form', { name: 'New account' });
  await page.getByRole('button', { name: 'New account' }).first().click();
  await form.getByLabel('Name').fill(account.name);
  if (account.type) await form.getByLabel('Type').selectOption({ label: account.type });
  if (account.currency) await form.getByLabel('Currency').selectOption(account.currency);
  await form.getByLabel('Opening balance').fill(account.balance);
  await form.getByLabel('Opening date').fill(`${month}-01`);
  if (account.number) await form.getByLabel('Account number').fill(account.number);
  await form.getByRole('button', { name: 'Save' }).click();
  await expect(form).toBeHidden();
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

async function expectNoFullNumbers(page: Page) {
  const shown = await page.evaluate(() => {
    const attributes = [...document.querySelectorAll('[title], [aria-label]')].flatMap((element) => [element.getAttribute('title'), element.getAttribute('aria-label')]);
    const values = [...document.querySelectorAll('input')].map((input) => input.value);
    return [document.body.innerText, ...attributes, ...values].join('|').replace(/[\s'\-_./]/g, '');
  });
  for (const number of numbers) expect(shown).not.toContain(number.slice(2));
}

function bankList(page: Page) {
  return page.getByRole('radiogroup', { name: 'Bank', exact: true });
}

function chosenBank(page: Page) {
  return bankList(page).getByRole('radio', { checked: true });
}

function chooseFilesButton(page: Page) {
  return page.getByRole('button', { name: 'Choose files', exact: true });
}

async function chooseFiles(page: Page, bank: 'Erste' | 'Alior' | 'Pekao' | 'Revolut') {
  await openBankImport(page);
  await bankList(page).getByRole('radio', { name: bank, exact: true }).click();
  await chooseFilesButton(page).click();
}

const removedHints = [/periods don't overlap/, /Export the last 30 days/];

async function expectStartBank(page: Page, bank: 'Erste' | 'Alior' | 'Pekao') {
  await openBankImport(page);
  await expect(chosenBank(page)).toHaveText(bank);
  for (const hint of removedHints) await expect(page.getByText(hint)).toHaveCount(0);
}

async function switchToNewProfile(page: Page, name: string) {
  await page.getByRole('navigation').getByRole('button', { name: 'Switch profile', exact: true }).click();
  await page.getByRole('button', { name: 'Add profile', exact: true }).click();
  const dialog = page.getByRole('form', { name: 'New profile' });
  await dialog.getByLabel('Profile name').fill(name);
  await dialog.getByRole('radio', { name: 'Odi, mustard', exact: true }).click();
  await dialog.getByRole('radio', { name: 'English', exact: true }).click();
  await dialog.getByRole('button', { name: 'Create profile', exact: true }).click();
  await expect(dialog).toBeHidden();
  await skipOnboarding(page);
}

async function switchBackTo(page: Page, name: string) {
  await page.getByRole('navigation').getByRole('button', { name: 'Switch profile', exact: true }).click();
  await openProfile(page, name);
}

async function setTheme(page: Page, theme: 'Light' | 'Dark') {
  await goTo(page, 'Settings');
  await page.getByRole('radiogroup', { name: 'Theme' }).getByRole('radio', { name: theme, exact: true }).click();
  await expect(page.locator('html')).toHaveAttribute('data-theme', theme.toLowerCase());
}

const fitSizes = [
  { width: 1280, height: 650 },
  { width: 960, height: 640 },
];

async function expectNoSidewaysScroll(page: Page) {
  expect(await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth)).toBeLessThanOrEqual(0);
}

async function expectStartFits(page: Page) {
  for (const element of [page.getByRole('heading', { level: 1, name: 'Bank import', exact: true }), bankList(page), chooseFilesButton(page)]) {
    await expect(element).toBeInViewport({ ratio: 1 });
  }
  await expectNoSidewaysScroll(page);
}

function filterButton(page: Page, name: 'All' | 'Needs a decision' | 'Only duplicates') {
  return page.getByRole('region', { name: 'Transactions', exact: true }).getByRole('button', { name: new RegExp(`^${name} \\d+$`) });
}

function allFilter(page: Page) {
  return filterButton(page, 'All');
}

function missingSwitch(page: Page) {
  return filterButton(page, 'Needs a decision');
}

function duplicatesSwitch(page: Page) {
  return filterButton(page, 'Only duplicates');
}

function panelToggle(page: Page) {
  return numbersPanel(page).getByRole('button', { name: /^(Collapse|Expand)$/ });
}

async function expandNumbers(page: Page) {
  await expect(panelToggle(page)).toHaveAttribute('aria-expanded', 'false');
  await panelToggle(page).click();
  await expect(panelToggle(page)).toHaveAttribute('aria-expanded', 'true');
}

function chip(page: Page, number: string, count: number) {
  return numbersPanel(page).getByRole('button', { name: `Show rows of ••${number.slice(-4)} (${count})`, exact: true });
}

function numbersPanel(page: Page) {
  return page.getByRole('region', { name: 'Accounts in the files', exact: true });
}

function numberAccount(page: Page, number: string) {
  return numbersPanel(page).getByRole('combobox', { name: new RegExp(`^••${number.slice(-4)} \\(\\d+\\)$`) });
}

async function expectNumbersPanel(page: Page) {
  await expect(numbersPanel(page)).toBeVisible();
  await expect(page.getByRole('button', { name: 'Next', exact: true })).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Choose files', exact: true })).toHaveCount(0);
  await expectNoFullNumbers(page);
}

async function chooseAccount(page: Page, number: string, account: string) {
  const list = numberAccount(page, number);
  await list.selectOption({ label: account });
  await expect(list.locator('option:checked')).toHaveText(account);
}

function chooseAccountButton(page: Page, text: string, number: string) {
  return reviewRow(page, text).getByRole('button', { name: `Choose an account ${/^[A-Z]{3}$/.test(number) ? number : `••${number.slice(-4)}`}`, exact: true });
}

async function expectAccountFirst(page: Page, text: string, number: string) {
  await expect(chooseAccountButton(page, text, number)).toBeVisible();
  await expect(reviewRow(page, text)).toHaveClass(/\bwaiting\b/);
  await expect(decision(page, text)).toHaveCount(0);
}

async function expectReviewFits(page: Page, button: Locator) {
  await expect(page.getByRole('heading', { level: 1, name: 'Bank import', exact: true })).toBeInViewport({ ratio: 1 });
  await expect(button).toBeInViewport({ ratio: 1 });
  await expectNoSidewaysScroll(page);
}

async function expectToolsFit(page: Page) {
  await expect(missingSwitch(page)).toBeInViewport({ ratio: 1 });
  await expect(duplicatesSwitch(page)).toBeInViewport({ ratio: 1 });
  const layout = await page
    .getByRole('region', { name: 'Transactions', exact: true })
    .locator('.tools')
    .evaluate((tools) => {
      const box = tools.getBoundingClientRect();
      const outside = [...tools.querySelectorAll('*')].filter((inner) => {
        const rect = inner.getBoundingClientRect();
        return rect.width > 0 && (rect.left < box.left - 1 || rect.right > box.right + 1 || rect.top < box.top - 1 || rect.bottom > box.bottom + 1);
      });
      return { sideways: tools.scrollWidth - tools.clientWidth, outside: outside.map((inner) => `${inner.tagName} ${inner.textContent?.trim().slice(0, 40)}`) };
    });
  expect(layout.sideways).toBeLessThanOrEqual(0);
  expect(layout.outside).toEqual([]);
}

function importLink(page: Page, open: boolean) {
  return page.getByRole('navigation').getByRole('link', { name: open ? 'Transactions (import in progress)' : 'Transactions', exact: true });
}

async function reopenReview(page: Page) {
  await importLink(page, true).click();
  await page.getByRole('link', { name: 'Import from file', exact: true }).click();
}

function reviewRows(page: Page) {
  return page.getByRole('region', { name: 'Transactions', exact: true }).getByRole('listitem');
}

function reviewRow(page: Page, text: string) {
  return page.getByRole('region', { name: 'Transactions', exact: true }).getByRole('listitem', { name: text });
}

function decision(page: Page, text: string) {
  return reviewRow(page, text).getByRole('combobox', { name: /^Decision:/ });
}

async function decide(page: Page, text: string, choice: string) {
  const list = decision(page, text);
  await list.focus();
  await list.selectOption({ label: choice });
  await expect(list.locator('option:checked')).toHaveText(choice);
}

function importButton(page: Page) {
  return page.getByRole('button', { name: 'Import', exact: true });
}

function remaining(page: Page) {
  return page.locator('.page-head .remaining');
}

async function expectImportBlocked(page: Page, left: number) {
  await expect(importButton(page)).toBeDisabled();
  await expect(remaining(page)).toHaveText(`${left} left`);
}

async function expectImportReady(page: Page) {
  await expect(importButton(page)).toBeEnabled();
  await expect(remaining(page)).toHaveCount(0);
}

async function closeSummary(page: Page, title: string, expected: Record<string, string>) {
  const summary = page.getByRole('region', { name: title, exact: true });
  await expect(summary).toBeVisible();
  const counts = await summary.locator('dt').evaluateAll((labels) => Object.fromEntries(labels.map((label) => [label.textContent!, label.nextElementSibling!.textContent!])));
  expect(counts).toEqual(expected);
  await summary.getByRole('button', { name: 'Done', exact: true }).click();
  await expect(summary).toHaveCount(0);
}

async function saveImport(page: Page, expected: Record<string, string>) {
  await importButton(page).click();
  await closeSummary(page, 'Import finished', expected);
}

function savedImports(page: Page) {
  return page.getByRole('region', { name: 'Imported files', exact: true }).getByRole('listitem');
}

function undoButton(page: Page) {
  return page.getByRole('button', { name: /^Undo the import from / });
}

const undoConfirm = { title: /^Undo the import from .+\?$/, message: /^Edits to its transactions will be lost/, button: 'Undo' };

async function undoLatestImport(page: Page, importsLeft: number) {
  await undoButton(page).click();
  await acceptConfirm(page, undoConfirm);
  await expect(savedImports(page)).toHaveCount(importsLeft);
}

function transactionRow(page: Page, description: string | RegExp) {
  return page.locator('button.row').filter({ has: page.locator('.what strong').getByText(description, { exact: true }) });
}

async function expectTransactions(page: Page, expected: { description: string | RegExp; details: string; amount: string }[]) {
  await goTo(page, 'Transactions');
  await page.getByRole('button', { name: 'Previous month', exact: true }).click();
  await expect(page.locator('button.row')).toHaveCount(expected.length);
  for (const { description, details, amount } of expected) {
    const row = transactionRow(page, description);
    await expect(row.locator('.what small')).toHaveText(details);
    await expect(row.locator('.amt strong')).toContainText(amount);
    await expect(row.getByRole('img', { name: 'Imported from bank', exact: true })).toBeVisible();
  }
}

async function showCurrentMonth(page: Page) {
  await page.getByRole('button', { name: 'Next month', exact: true }).click();
}

function savedTransactions(page: Page) {
  return page.evaluate(
    (month) => (window as unknown as Invoke).__TAURI_INTERNALS__.invoke('list_transactions', { month }) as Promise<Record<string, unknown>[]>,
    month,
  );
}

function storedRows(app: App) {
  const db = new DatabaseSync(app.file('profiles', lastProfile(app).id, 'budget.db'), { readOnly: true });
  try {
    return db
      .prepare(
        `SELECT a.name AS account, r.amount, r.status, t.kind, t.amount AS saved, c.name AS category
         FROM import_rows r JOIN accounts a ON a.id = r.account_id
         LEFT JOIN transactions t ON t.id = r.transaction_id
         LEFT JOIN transaction_lines l ON l.transaction_id = t.id
         LEFT JOIN categories c ON c.id = l.category_id
         ORDER BY r.amount`,
      )
      .all()
      .map((row) => Object.values(row));
  } finally {
    db.close();
  }
}

test('IMP-01 two Erste accounts (ZIP and CSV, one a credit card), started from Import from file on Transactions: accounts chosen in the numbers panel make their rows decidable, red rows block the import, the decisions stay after leaving the view, give exact balances, and a saved rule fills in the next import, where its category can be changed, and a number chip hides its rows; the import view and the review with 3 numbers and both list switches fit at 1280x650 and 960x640 in both themes (BBB-060, BBB-061, BBB-088, BBB-102, BBB-106, BBB-107, BBB-108, BBB-110)', async ({ app }) => {
  const cardPayment = (amount: string, shop: string) => `DOP. MC 111111******2222 PŁATNOŚĆ KARTĄ ${amount} PLN ${shop} MIASTO PL`;
  const firstPurchase = cardPayment('20.10', 'SKLEP TEST 123');
  const secondPurchase = cardPayment('33.15', 'SKLEP TEST 456');
  const [zip, csv] = await startWithBankFiles(app, 'erste.zip', `karta-${ersteCard}.csv`);
  const page = app.page;
  await addAccount(page, { name: 'Main', balance: '1000' });
  await addAccount(page, { name: 'Card', balance: '-100.50', type: 'Credit card' });
  await addAccount(page, { name: 'Wallet', balance: '50', type: 'Cash' });
  await expectBalances(page, { Main: 'PLN 1,000.00', Card: '-PLN 100.50', Wallet: 'PLN 50.00' });

  writeFileSync(
    zip,
    zipWithOneFile(
      `konto-${ersteMain}.csv`,
      ersteCsv(ersteMain, [
        { day: 14, booked: 16, title: firstPurchase, amount: '-20,10' },
        { day: 13, title: `Wynagrodzenie z ${spaced(outside)}`, counterparty: 'FIRMA TESTOWA', number: outside, amount: '2345,67' },
        { day: 12, title: 'WYPLATA Z BANKOMATU', amount: '-200,00' },
        { day: 11, title: 'OPLATA TESTOWA', amount: '-9,99' },
      ]),
    ),
  );
  writeFileSync(csv, ersteCsv(ersteCard, [{ day: 10, title: secondPurchase, amount: '-33,15' }]));

  await openBankImport(page);
  await expect(chosenBank(page)).toHaveText('Erste');
  await expect(page.getByText(/^Open files from/)).toHaveCount(0);
  await chooseFiles(page, 'Erste');
  await expectNumbersPanel(page);
  await expect(reviewRows(page)).toHaveCount(5);
  await expectImportBlocked(page, 5);
  await expectAccountFirst(page, 'SKLEP TEST 123', ersteMain);
  await expectAccountFirst(page, 'SKLEP TEST 456', ersteCard);
  await chooseAccountButton(page, 'SKLEP TEST 123', ersteMain).click();
  await expect(numberAccount(page, ersteMain)).toBeFocused();
  await chooseAccount(page, ersteMain, 'Main');
  await expect(decision(page, 'SKLEP TEST 123')).toBeVisible();
  await expect(decision(page, 'Wynagrodzenie')).toBeVisible();
  await expectAccountFirst(page, 'SKLEP TEST 456', ersteCard);
  await expectImportBlocked(page, 5);
  await chooseAccount(page, ersteCard, 'Card');
  await expect(decision(page, 'SKLEP TEST 456')).toBeVisible();
  await expect(reviewRows(page)).toHaveCount(5);
  for (const row of await reviewRows(page).all()) {
    await expect(row).toHaveAccessibleName(/, Needs a decision$/);
    await expect(row).toHaveClass(/\bneeded\b/);
    await expect(row.getByText('Needs a decision', { exact: true })).toHaveCount(0);
  }
  await expect(allFilter(page)).toHaveText(/^All\s*5$/);
  await expect(missingSwitch(page)).toHaveText(/^Needs a decision\s*5$/);
  const selectFee = reviewRow(page, 'OPLATA TESTOWA').getByRole('checkbox');
  await selectFee.check();
  const bulk = page.getByRole('group', { name: 'Selected: 1', exact: true });
  await expect(bulk.getByRole('combobox', { name: 'Category for the selected transactions', exact: true })).toBeVisible();
  await expect(bulk.getByRole('button', { name: 'Skip', exact: true })).toBeVisible();
  await expect(missingSwitch(page)).toHaveCount(0);
  await selectFee.uncheck();
  await expect(bulk).toHaveCount(0);
  await expect(missingSwitch(page)).toBeVisible();
  await expectImportBlocked(page, 5);
  await reviewRow(page, 'Wynagrodzenie').getByRole('button', { name: /^Bank data:/ }).click();
  await expect(reviewRow(page, 'Wynagrodzenie').locator('dl')).toContainText('FIRMA TESTOWA');
  await expectNoFullNumbers(page);

  await decide(page, 'SKLEP TEST 123', 'Food');
  const prompt = page.getByRole('group', { name: /^Set the category Food for similar transactions/ });
  await expect(prompt.getByRole('textbox')).toHaveValue(/^sklep test$/i);
  await expect(prompt.getByText('Similar: 1', { exact: true })).toBeVisible();
  await prompt.getByRole('checkbox', { name: 'Save as a rule', exact: true }).check();
  await prompt.getByRole('button', { name: 'Apply to similar rows', exact: true }).click();
  await expect(page.getByRole('status').filter({ hasText: /Rule “sklep test” saved\./i })).toBeVisible();
  await expect(prompt).toHaveCount(0);
  await expect(decision(page, 'SKLEP TEST 456').locator('option:checked')).toHaveText('Food');
  await expectImportBlocked(page, 3);
  await decide(page, 'Wynagrodzenie', 'Salary');
  await decide(page, 'WYPLATA Z BANKOMATU', 'To: Wallet');
  const withdrawalDescription = reviewRow(page, 'WYPLATA Z BANKOMATU').getByRole('textbox', { name: /^Description:/ });
  await withdrawalDescription.fill('Cash withdrawal');
  await expectImportBlocked(page, 1);

  await goTo(page, 'Accounts & rates');
  await expect(page.getByRole('heading', { level: 1, name: 'Accounts & rates' })).toBeVisible();
  await expect(importLink(page, true).locator('.session')).toBeVisible();
  await reopenReview(page);
  await expect(reviewRows(page)).toHaveCount(5);
  await expectImportBlocked(page, 1);
  for (const [text, choice] of [
    ['SKLEP TEST 123', 'Food'],
    ['SKLEP TEST 456', 'Food'],
    ['Wynagrodzenie', 'Salary'],
    ['WYPLATA Z BANKOMATU', 'To: Wallet'],
  ]) {
    await expect(decision(page, text).locator('option:checked')).toHaveText(choice);
  }
  await expect(withdrawalDescription).toHaveValue('Cash withdrawal');
  await expect(numberAccount(page, ersteMain).locator('option:checked')).toHaveText('Main');
  await expect(numberAccount(page, ersteCard).locator('option:checked')).toHaveText('Card');

  await decide(page, 'OPLATA TESTOWA', 'Skip');
  await expectImportReady(page);
  await saveImport(page, { Expenses: '2', Income: '1', Transfers: '1', 'Linked account numbers': '2', Skipped: '1' });
  await expect(importLink(page, false)).toBeVisible();
  await expect(importLink(page, false).locator('.session')).toHaveCount(0);
  await openBankImport(page);
  await expect(savedImports(page)).toHaveCount(1);
  await expect(savedImports(page)).toContainText('Transactions: 4');
  await expectNoFullNumbers(page);

  await expectBalances(page, { Main: 'PLN 3,125.57', Card: '-PLN 133.65', Wallet: 'PLN 250.00' });
  const salary = /^FIRMA TESTOWA - Wynagrodzenie z \D*0001$/;
  await expectTransactions(page, [
    { description: firstPurchase, details: 'Food', amount: 'PLN 20.10' },
    { description: salary, details: 'Salary', amount: 'PLN 2,345.67' },
    { description: 'Cash withdrawal', details: 'Transfer', amount: 'PLN 200.00' },
    { description: secondPurchase, details: 'Food', amount: 'PLN 33.15' },
  ]);

  await transactionRow(page, salary).click();
  const bankDataButton = quickAdd(page).getByRole('button', { name: 'Bank data', exact: true });
  await bankDataButton.click();
  const bankData = page.getByRole('dialog', { name: 'Bank data', exact: true });
  await expect(bankData.locator('dt:text-is("Bank") + dd')).toHaveText('Erste');
  await expect(bankData.locator('dt:text-is("Sender or recipient") + dd')).toHaveText('FIRMA TESTOWA');
  await expect(bankData.locator('dt').filter({ hasText: /account number$/ }).locator('+ dd')).toHaveText(/^\D*0001$/);
  await expectNoFullNumbers(page);
  await page.keyboard.press('Escape');
  await expect(bankData).toHaveCount(0);
  await expect(quickAdd(page)).toBeVisible();
  await expect(bankDataButton).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(quickAdd(page)).toBeHidden();
  await showCurrentMonth(page);

  writeFileSync(zip, zipWithOneFile(`konto-${ersteMain}.csv`, ersteCsv(ersteMain, [{ day: 16, title: cardPayment('12.34', 'SKLEP TEST 987'), amount: '-12,34' }])));
  writeFileSync(csv, ersteCsv(ersteCard, [{ day: 15, title: cardPayment('7.05', 'SKLEP TEST 321'), amount: '-7,05' }]));
  await chooseFiles(page, 'Erste');
  await expect(reviewRows(page)).toHaveCount(2);
  const cardChip = chip(page, ersteCard, 1);
  await expect(chip(page, ersteMain, 1)).toHaveAttribute('aria-pressed', 'true');
  await expect(cardChip).toHaveAttribute('aria-pressed', 'true');
  await cardChip.click();
  await expect(cardChip).toHaveAttribute('aria-pressed', 'false');
  await expect(reviewRows(page)).toHaveCount(1);
  await expect(reviewRow(page, 'SKLEP TEST 321')).toHaveCount(0);
  await cardChip.click();
  await expect(cardChip).toHaveAttribute('aria-pressed', 'true');
  await expect(reviewRows(page)).toHaveCount(2);
  await expandNumbers(page);
  for (const [number, account] of [
    [ersteMain, 'Main'],
    [ersteCard, 'Card'],
  ]) {
    await expect(numberAccount(page, number)).toBeDisabled();
    await expect(numberAccount(page, number).locator('option:checked')).toHaveText(account);
  }
  for (const shop of ['SKLEP TEST 987', 'SKLEP TEST 321']) {
    await expect(decision(page, shop).locator('option:checked')).toHaveText('Food');
    await expect(reviewRow(page, shop).locator('.mark')).toHaveText('Rule');
    await expect(reviewRow(page, shop).locator('.mark')).toHaveAttribute('title', /^Rule: sklep test$/i);
    await expect(reviewRow(page, shop)).not.toHaveClass(/\bneeded\b/);
  }
  await expectImportReady(page);
  await decide(page, 'SKLEP TEST 987', 'Health');
  await expect(reviewRow(page, 'SKLEP TEST 987').locator('.mark[title^="Rule:"]')).toHaveCount(0);
  await expect(reviewRow(page, 'SKLEP TEST 321').locator('.mark[title^="Rule:"]')).toHaveCount(1);
  await saveImport(page, { Expenses: '2' });
  await expectBalances(page, { Main: 'PLN 3,113.23', Card: '-PLN 140.70', Wallet: 'PLN 250.00' });

  writeFileSync(
    zip,
    zipWithFiles([
      [`konto-${ersteMain}.csv`, ersteCsv(ersteMain, [{ day: 18, title: cardPayment('5.55', 'SKLEP TEST 555'), amount: '-5,55' }])],
      [`konto-${ersteThird}.csv`, ersteCsv(ersteThird, [{ day: 17, title: 'OPLATA TESTOWA 2', amount: '-1,11' }])],
    ]),
  );
  writeFileSync(csv, ersteCsv(ersteCard, [{ day: 19, title: cardPayment('6.66', 'SKLEP TEST 666'), amount: '-6,66' }]));
  await page.getByRole('navigation').getByRole('button', { name: /Add/ }).click();
  await fillTransaction(page, { amount: '5.55', category: 'Food', date: `${month}-18`, description: 'Sklep recznie' });
  await quickAdd(page).getByLabel('From account').selectOption({ label: 'Main · PLN' });
  await quickAdd(page).getByRole('button', { name: 'Save', exact: true }).click();
  await expect(quickAdd(page)).toBeHidden();
  for (const theme of ['Light', 'Dark'] as const) {
    await setTheme(page, theme);
    await openBankImport(page);
    for (const size of fitSizes) {
      await page.setViewportSize(size);
      await expectStartFits(page);
    }
  }
  await chooseFiles(page, 'Erste');
  await expect(numbersPanel(page).getByRole('listitem')).toHaveCount(3);
  await expect(panelToggle(page)).toHaveAttribute('aria-expanded', 'true');
  await expect(reviewRows(page)).toHaveCount(3);
  await expectAccountFirst(page, 'OPLATA TESTOWA 2', ersteThird);
  await expect(reviewRow(page, 'SKLEP TEST 555').locator('.mark')).toHaveText('Possible duplicate');
  await expectNoFullNumbers(page);
  for (const theme of ['Dark', 'Light'] as const) {
    if (theme === 'Light') {
      await setTheme(page, theme);
      await reopenReview(page);
      await expect(numbersPanel(page).getByRole('listitem')).toHaveCount(3);
    }
    for (const size of fitSizes) {
      await page.setViewportSize(size);
      await expectReviewFits(page, importButton(page));
      await expect(remaining(page)).toBeInViewport({ ratio: 1 });
      await expectToolsFit(page);
    }
  }
  await page.getByRole('button', { name: 'Cancel', exact: true }).click();
  await acceptConfirm(page, { title: 'Leave this import?', button: 'Leave' });
  await expect(page).toHaveURL(/\/month$/);
  await openBankImport(page);
  await expect(chooseFilesButton(page)).toBeVisible();
  await expect(savedImports(page)).toHaveCount(2);

  await app.close();
  expect(storedRows(app)).toEqual([
    ['Main', -20_000, 'created', 'transfer', 20_000, null],
    ['Card', -3_315, 'created', 'expense', 3_315, 'Food'],
    ['Main', -2_010, 'created', 'expense', 2_010, 'Food'],
    ['Main', -1_234, 'created', 'expense', 1_234, 'Health'],
    ['Main', -999, 'skipped', null, null, null],
    ['Card', -705, 'created', 'expense', 705, 'Food'],
    ['Main', 234_567, 'created', 'income', 234_567, 'Salary'],
  ]);
});

test('IMP-02 importing an Alior file again adds nothing, also after an edit; one more identical row adds exactly one; each Undo brings back the state before that import, and the files can be imported again; the import view keeps Alior as the bank of this profile only (BBB-060, BBB-102, BBB-103, BBB-106, BBB-107, BBB-108, BBB-109)', async ({ app }) => {
  const [file] = await startWithBankFiles(app, 'alior.csv');
  const page = app.page;
  await addAccount(page, { name: 'Alior', balance: '500' });
  const cardRow = `${bankDate(10)};${bankDate(12)};;;KAWIARNIA TEST 123 MIASTO PL;-15,30;PLN;-15,30;PLN;;`;
  const rows = [
    `${bankDate(14)};${bankDate(14)};Jan Testowy;Sklep Test;Płatność BLIK w internecie;-25,40;PLN;-25,40;PLN;${spaced(aliorMain)};`,
    `${bankDate(12)};${bankDate(12)};Firma Testowa;Jan Testowy;Wynagrodzenie;500,05;PLN;500,05;PLN;${spaced(outside)};${spaced(aliorMain)}`,
    cardRow,
  ];
  const blik = { description: 'Sklep Test - Płatność BLIK w internecie', details: 'Entertainment', amount: 'PLN 25.40' };
  const salary = { description: 'Firma Testowa - Wynagrodzenie', details: 'Salary', amount: 'PLN 500.05' };
  const coffee = { description: 'KAWIARNIA TEST 123 MIASTO PL', details: 'Food', amount: 'PLN 15.30' };
  const editedCoffee = { description: 'Edited coffee', details: 'Health', amount: 'PLN 15.30' };

  async function chooseFirstFile() {
    writeFileSync(file, aliorCsv(rows));
    await chooseFiles(page, 'Alior');
  }

  async function decideAndSaveFirstFile(summary: Record<string, string>) {
    await expect(reviewRows(page)).toHaveCount(3);
    for (const { description, details } of [blik, salary, coffee]) await decide(page, description, details);
    await saveImport(page, summary);
    await expectBalances(page, { Alior: 'PLN 959.35' });
  }

  async function importOneMoreIdenticalRow(fromHistory: string) {
    writeFileSync(file, aliorCsv([...rows, cardRow]));
    await chooseFiles(page, 'Alior');
    await expect(reviewRows(page)).toHaveCount(1);
    await expect(reviewRow(page, coffee.description).locator('.mark')).toHaveText('From history');
    await expect(decision(page, coffee.description).locator('option:checked')).toHaveText(fromHistory);
    await expectImportReady(page);
    await decide(page, coffee.description, coffee.details);
    await saveImport(page, { Expenses: '1', Repeated: '3' });
    await expectBalances(page, { Alior: 'PLN 944.05' });
  }

  await chooseFirstFile();
  await expectNumbersPanel(page);
  await expect(reviewRows(page)).toHaveCount(3);
  await expectAccountFirst(page, blik.description, aliorMain);
  await expectAccountFirst(page, salary.description, aliorMain);
  await expectImportBlocked(page, 3);
  await chooseAccount(page, aliorMain, 'Alior');
  await expect(numbersPanel(page).getByRole('listitem')).toHaveCount(1);
  await expect(decision(page, coffee.description)).toBeVisible();
  await decideAndSaveFirstFile({ Expenses: '2', Income: '1', 'Linked account numbers': '1' });
  await expectStartBank(page, 'Alior');
  await expect(page.getByRole('heading', { level: 1, name: 'Bank import', exact: true })).toBeVisible();
  const bankSection = page.getByRole('region', { name: 'Import from bank', exact: true });
  await expect(bankSection.getByRole('heading', { level: 2, name: 'Import from bank', exact: true })).toBeVisible();
  await expect(bankSection.getByRole('radiogroup', { name: 'Bank', exact: true })).toBeVisible();
  await expect(page.getByRole('region', { name: 'Imported files', exact: true }).getByRole('heading', { level: 3, name: 'Imported files', exact: true })).toBeVisible();
  await expect(page.getByRole('region', { name: 'Old Excel file import', exact: true })).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Import old Excel file', exact: true })).toHaveCount(0);
  await expectTransactions(page, [blik, salary, coffee]);

  await transactionRow(page, coffee.description).click();
  await fillTransaction(page, { amount: '15.30', category: editedCoffee.details, description: editedCoffee.description });
  await quickAdd(page).getByRole('button', { name: 'Save', exact: true }).click();
  await expect(quickAdd(page)).toBeHidden();
  await expect(transactionRow(page, editedCoffee.description).locator('.what small')).toHaveText(editedCoffee.details);
  await showCurrentMonth(page);
  const beforeSecondImport = await savedTransactions(page);
  expect(beforeSecondImport).toHaveLength(3);

  await chooseFirstFile();
  const transactions = page.getByRole('region', { name: 'Transactions', exact: true });
  await expect(transactions.getByText('Nothing to import. Repeated: 3', { exact: true })).toBeVisible();
  await expect(transactions.getByText('3 rows were left out because they are already in the app.', { exact: true })).toBeVisible();
  await expect(transactions.getByText('No new transactions.', { exact: true })).toHaveCount(0);
  await expect(reviewRows(page)).toHaveCount(0);
  await page.getByRole('button', { name: 'Finish', exact: true }).click();
  await closeSummary(page, 'Nothing was saved', { Repeated: '3' });
  await openBankImport(page);
  await expect(savedImports(page)).toHaveCount(1);
  await expectBalances(page, { Alior: 'PLN 959.35' });
  expect(await savedTransactions(page)).toEqual(beforeSecondImport);

  await importOneMoreIdenticalRow(editedCoffee.details);
  await expectTransactions(page, [blik, salary, coffee, editedCoffee]);
  await showCurrentMonth(page);

  await openBankImport(page);
  await expect(savedImports(page)).toHaveCount(2);
  await expect(undoButton(page)).toHaveCount(1);
  await expect(savedImports(page).filter({ hasText: 'Transactions: 1' }).getByRole('button')).toHaveText('Undo');
  await expect(savedImports(page).filter({ hasText: 'Transactions: 3' }).getByRole('button')).toHaveCount(0);
  await undoButton(page).click();
  await cancelConfirm(page, undoConfirm);
  await expect(savedImports(page)).toHaveCount(2);
  await undoLatestImport(page, 1);
  expect(await savedTransactions(page)).toEqual(beforeSecondImport);
  await expectBalances(page, { Alior: 'PLN 959.35' });

  await openBankImport(page);
  await expect(savedImports(page)).toContainText('Transactions: 3');
  await undoLatestImport(page, 0);
  expect(await savedTransactions(page)).toEqual([]);
  await expectBalances(page, { Alior: 'PLN 500.00' });

  await chooseFirstFile();
  await expandNumbers(page);
  await expect(numberAccount(page, aliorMain)).toBeDisabled();
  await decideAndSaveFirstFile({ Expenses: '2', Income: '1' });
  await importOneMoreIdenticalRow(coffee.details);

  await expectStartBank(page, 'Alior');
  await switchToNewProfile(page, 'Second');
  await openBankImport(page);
  const noAccount = page.getByRole('region', { name: 'Import from bank', exact: true });
  await expect(noAccount.getByText('First add the account that the transactions should go to:')).toBeVisible();
  await expect(bankList(page)).toHaveCount(0);
  await expect(chooseFilesButton(page)).toBeDisabled();
  await noAccount.getByRole('link', { name: 'Accounts & rates', exact: true }).click();
  await expect(page).toHaveURL(/\/accounts\/?$/);
  await addAccount(page, { name: 'Second account', balance: '100' });
  await expectStartBank(page, 'Erste');
  await switchBackTo(page, 'My budget');
  await expectStartBank(page, 'Alior');

  await app.close();
  expect(storedRows(app)).toEqual([
    ['Alior', -2_540, 'created', 'expense', 2_540, 'Entertainment'],
    ['Alior', -1_530, 'created', 'expense', 1_530, 'Food'],
    ['Alior', -1_530, 'created', 'expense', 1_530, 'Food'],
    ['Alior', 50_005, 'created', 'income', 50_005, 'Salary'],
  ]);
});

test('IMP-03 a file with only rows before the opening date says why there is nothing to import, survives a trip to Edit the account and saves nothing; a Pekao purchase already entered by hand is confirmed as a duplicate under Only duplicates; a transfer saved from a Pekao file gets its other side from a later Erste file: one transaction, exact balances after each import and after Undo (BBB-060, BBB-102, BBB-103, BBB-106, BBB-107, BBB-110)', async ({ app }) => {
  const [file] = await startWithBankFiles(app, 'bank.csv');
  const page = app.page;
  await addAccount(page, { name: 'Pekao', balance: '800' });
  await addAccount(page, { name: 'Savings', balance: '300', type: 'Savings', number: spaced(ersteMain) });
  await expectBalances(page, { Pekao: 'PLN 800.00', Savings: 'PLN 300.00' });

  writeFileSync(
    file,
    ersteCsv(ersteMain, [
      { day: 20, month: earlierMonth, title: 'Wplata testowa', amount: '100,00' },
      { day: 18, month: earlierMonth, title: 'Oplata testowa', amount: '-5,00' },
    ]),
  );
  await chooseFiles(page, 'Erste');
  await expectNumbersPanel(page);
  await expandNumbers(page);
  const savings = numberAccount(page, ersteMain);
  await expect(savings).toBeDisabled();
  await expect(savings.locator('option:checked')).toHaveText('Savings');
  const savingsEntry = numbersPanel(page).getByRole('listitem', { name: `••${ersteMain.slice(-4)} (2)`, exact: true });
  await expect(savingsEntry).toContainText(/Before the account was opened \(.+\): 2\. First transaction in the file: .+\./);
  await expect(savingsEntry.getByRole('button', { name: 'Change the opening date', exact: true })).toBeVisible();
  const transactions = page.getByRole('region', { name: 'Transactions', exact: true });
  await expect(transactions.getByText("Nothing to import. Before the account's opening date: 2", { exact: true })).toBeVisible();
  await expect(transactions.getByText('No new transactions.', { exact: true })).toHaveCount(0);
  await expect(reviewRows(page)).toHaveCount(0);
  await savingsEntry.getByRole('button', { name: 'Edit the account', exact: true }).click();
  const accountForm = page.getByRole('form', { name: 'Edit account' });
  await expect(page).toHaveURL(/\/accounts\?edit=\d+$/);
  await expect(accountForm.getByLabel('Name')).toHaveValue('Savings');
  await expect(importLink(page, true)).toBeVisible();
  await accountForm.getByRole('button', { name: 'Save' }).click();
  await expect(page).toHaveURL(/\/month\/import$/);
  await expect(page.getByRole('heading', { level: 1, name: 'Bank import', exact: true })).toBeVisible();
  await expect(transactions.getByText("Nothing to import. Before the account's opening date: 2", { exact: true })).toBeVisible();
  await expect(panelToggle(page)).toHaveAttribute('aria-expanded', 'false');
  await page.getByRole('button', { name: 'Finish', exact: true }).click();
  await closeSummary(page, 'Nothing was saved', { 'Before Savings was opened': '2' });
  await openBankImport(page);
  await expect(savedImports(page)).toHaveCount(0);
  await expectBalances(page, { Pekao: 'PLN 800.00', Savings: 'PLN 300.00' });

  writeFileSync(
    file,
    pekaoCsv([
      `${bankDate(13, '.')};${bankDate(13, '.')};Sklep Test;;'${pekaoMain};'${outside};Zakupy testowe;-12,35;PLN;'TEST0000000002;PRZELEW INTERNET`,
      `${bankDate(12, '.')};${bankDate(11, '.')};Jan Testowy;;'${pekaoMain};'${ersteMain};Przelew testowy;-150,25;PLN;'TEST0000000001;PRZELEW INTERNET`,
    ]),
  );
  await page.getByRole('navigation').getByRole('button', { name: /Add/ }).click();
  await fillTransaction(page, { amount: '12.35', category: 'Food', date: `${month}-13`, description: 'Zakupy recznie' });
  await quickAdd(page).getByLabel('From account').selectOption({ label: 'Pekao · PLN' });
  await quickAdd(page).getByRole('button', { name: 'Save', exact: true }).click();
  await expect(quickAdd(page)).toBeHidden();
  await expectBalances(page, { Pekao: 'PLN 787.65', Savings: 'PLN 300.00' });

  await chooseFiles(page, 'Pekao');
  await expectNumbersPanel(page);
  await expect(reviewRows(page)).toHaveCount(2);
  await expectAccountFirst(page, 'Przelew testowy', pekaoMain);
  await chooseAccount(page, pekaoMain, 'Pekao');
  await expect(reviewRow(page, 'Przelew testowy').locator('.mark')).toHaveText('Suggested');
  await expect(decision(page, 'Przelew testowy').locator('option:checked')).toHaveText('To: Savings');
  const purchase = reviewRow(page, 'Zakupy testowe');
  await expect(purchase.locator('.mark')).toHaveText('Possible duplicate');
  const confirmed = purchase.getByRole('button', { name: /^Confirm duplicate, .*Zakupy recznie\. Change the choice: .*Zakupy testowe/ });
  await expect(confirmed).toBeVisible();
  await expectImportReady(page);
  await duplicatesSwitch(page).click();
  await expect(duplicatesSwitch(page)).toHaveAttribute('aria-pressed', 'true');
  await expect(missingSwitch(page)).toHaveAttribute('aria-pressed', 'false');
  await expect(allFilter(page)).toHaveAttribute('aria-pressed', 'false');
  await expect(reviewRows(page)).toHaveCount(1);
  await expect(reviewRow(page, 'Przelew testowy')).toHaveCount(0);
  await confirmed.click();
  const choice = page.getByRole('dialog', { name: 'Is this the same transaction?', exact: true });
  const inApp = choice.getByRole('region', { name: 'Confirm duplicate: the same transaction is already in the app', exact: true });
  await expect(inApp.getByText("Choose the matching transaction if it is the same one. It is not added a second time, and you don't need to skip it.", { exact: true })).toBeVisible();
  await choice.getByRole('button', { name: 'Add as new', exact: true }).click();
  await expect(choice).toHaveCount(0);
  await expectImportBlocked(page, 1);
  await expect(purchase.locator('.mark')).not.toHaveText('Possible duplicate');
  await expect(reviewRows(page)).toHaveCount(1);
  await purchase.getByRole('button', { name: /^Change the choice: .*Zakupy testowe/ }).click();
  await inApp.getByRole('button', { name: /Zakupy recznie/ }).click();
  await expect(choice).toHaveCount(0);
  await expect(confirmed).toBeVisible();
  await expectImportReady(page);
  await expect(reviewRows(page)).toHaveCount(1);
  await expect(reviewRow(page, 'Zakupy testowe')).toHaveCount(1);
  await missingSwitch(page).click();
  await expect(missingSwitch(page)).toHaveAttribute('aria-pressed', 'true');
  await expect(duplicatesSwitch(page)).toHaveAttribute('aria-pressed', 'false');
  await allFilter(page).click();
  await expect(allFilter(page)).toHaveAttribute('aria-pressed', 'true');
  await expect(reviewRows(page)).toHaveCount(2);
  await saveImport(page, { Transfers: '1', 'Confirmed duplicates': '1', 'Linked account numbers': '1' });
  await expectBalances(page, { Pekao: 'PLN 637.40', Savings: 'PLN 450.25' });
  const beforeSecondImport = await savedTransactions(page);
  const savedTransfer = beforeSecondImport.filter((transaction) => transaction.kind === 'transfer');
  expect(beforeSecondImport).toHaveLength(2);
  expect(savedTransfer).toEqual([expect.objectContaining({ date: `${month}-11`, account_name: 'Pekao', to_account_name: 'Savings', amount: 15_025, amount_to: 15_025 })]);

  writeFileSync(
    file,
    ersteCsv(ersteMain, [
      { day: 14, title: 'Kawiarnia testowa', amount: '-20,30' },
      { day: 13, booked: 14, title: 'Przelew testowy', counterparty: 'JAN TESTOWY', number: pekaoMain, amount: '150,25' },
    ]),
  );
  await chooseFiles(page, 'Erste');
  await expect(reviewRows(page)).toHaveCount(2);
  const incoming = reviewRow(page, 'Przelew testowy');
  await expect(incoming.locator('.mark')).toHaveText('Linked');
  await expect(incoming.getByRole('button', { name: /^Transfer from an earlier import, .*Przelew testowy/ })).toBeVisible();
  await expectImportBlocked(page, 1);
  await expect(missingSwitch(page)).toBeVisible();
  await expect(duplicatesSwitch(page)).toHaveCount(0);
  await decide(page, 'Kawiarnia testowa', 'Food');
  await expectNoFullNumbers(page);
  await saveImport(page, { Expenses: '1', 'Confirmed duplicates': '1' });
  await expectBalances(page, { Pekao: 'PLN 637.40', Savings: 'PLN 429.95' });
  const afterSecondImport = await savedTransactions(page);
  expect(afterSecondImport).toHaveLength(3);
  expect(afterSecondImport.filter((transaction) => transaction.kind === 'transfer')).toEqual(savedTransfer);
  expect(storedRows(app)).toEqual([
    ['Pekao', -15_025, 'created', 'transfer', 15_025, null],
    ['Savings', -2_030, 'created', 'expense', 2_030, 'Food'],
    ['Pekao', -1_235, 'linked', 'expense', 1_235, 'Food'],
    ['Savings', 15_025, 'linked', 'transfer', 15_025, null],
  ]);

  await openBankImport(page);
  await undoLatestImport(page, 1);
  await expectBalances(page, { Pekao: 'PLN 637.40', Savings: 'PLN 450.25' });
  expect(await savedTransactions(page)).toEqual(beforeSecondImport);
  await app.close();
  expect(storedRows(app)).toEqual([
    ['Pekao', -15_025, 'created', 'transfer', 15_025, null],
    ['Pekao', -1_235, 'linked', 'expense', 1_235, 'Food'],
  ]);
});

test('IMP-04 one Revolut file with PLN and EUR: each currency is linked to an account in that currency, only completed rows are imported and the reverted one is counted, the fee is part of the amount, the exchange pair is saved as one transfer with both amounts and exact balances; the same PLN rows from a Polish export are all repeated and add nothing (BBB-112)', async ({ app }) => {
  const [file] = await startWithBankFiles(app, 'revolut.csv');
  const page = app.page;
  await addAccount(page, { name: 'Revolut PLN', balance: '600' });
  await addAccount(page, { name: 'Revolut EUR', balance: '0', currency: 'EUR' });
  await expectBalances(page, { 'Revolut PLN': 'PLN 600.00', 'Revolut EUR': '€0.00' });

  writeFileSync(
    file,
    revolutCsv(revolutEnglishHeader, [
      `Card Payment,Current,${revolutTime(3, '10:00:00')},${revolutTime(4, '09:00:00')},Sklep Testowy,-10.00,0.50,PLN,COMPLETED,589.50`,
      `Exchange,Current,${revolutTime(5, '12:00:00')},${revolutTime(5, '12:00:01')},Exchanged to EUR,-45.00,0.00,PLN,COMPLETED,544.50`,
      `Exchange,Current,${revolutTime(5, '12:00:00')},${revolutTime(5, '12:00:01')},Exchanged from PLN,10.00,0.00,EUR,COMPLETED,10.00`,
      `Card Payment,Current,${revolutTime(6, '08:00:00')},,"Kawiarnia, Testowa",-3.00,0.00,EUR,REVERTED,`,
      `Topup,Current,${revolutTime(7, '08:00:00')},${revolutTime(7, '08:00:00')},Zasilenie testowe,20.00,0.00,PLN,COMPLETED,564.50`,
    ]),
  );
  await chooseFiles(page, 'Revolut');
  await expectNumbersPanel(page);
  const plnChip = numbersPanel(page).getByRole('button', { name: 'Show rows of PLN (3)', exact: true });
  const eurChip = numbersPanel(page).getByRole('button', { name: 'Show rows of EUR (1)', exact: true });
  await expect(plnChip).toBeVisible();
  await expect(eurChip).toBeVisible();
  const plnAccount = numbersPanel(page).getByRole('combobox', { name: 'PLN (3)', exact: true });
  const eurAccount = numbersPanel(page).getByRole('combobox', { name: 'EUR (1)', exact: true });
  await expect(plnAccount.getByRole('option', { name: 'Revolut EUR (other currency)', exact: true })).toBeDisabled();
  await expect(eurAccount.getByRole('option', { name: 'Revolut PLN (other currency)', exact: true })).toBeDisabled();
  const transactions = page.getByRole('region', { name: 'Transactions', exact: true });
  await expect(transactions.getByText('Skipped by the bank: 1', { exact: true })).toBeVisible();
  await expect(transactions.getByText(/pending or reverted/)).toHaveCount(0);
  await expect(reviewRows(page)).toHaveCount(4);
  await expect(reviewRow(page, 'Kawiarnia')).toHaveCount(0);
  await expectAccountFirst(page, 'Sklep Testowy', 'PLN');
  await expectAccountFirst(page, 'Exchanged from PLN', 'EUR');

  await plnAccount.selectOption({ label: 'Revolut PLN' });
  await expect(plnAccount.locator('option:checked')).toHaveText('Revolut PLN');
  await eurAccount.selectOption({ label: 'Revolut EUR' });
  await expect(eurAccount.locator('option:checked')).toHaveText('Revolut EUR');
  await expect(reviewRows(page)).toHaveCount(3);
  await expect(reviewRow(page, 'Exchanged to EUR').locator('.mark')).toHaveText('One transfer');
  await expect(reviewRow(page, 'Exchanged from PLN')).toHaveCount(0);
  await expect(reviewRow(page, 'Sklep Testowy')).toContainText('10.50');
  await expectImportBlocked(page, 2);
  await decide(page, 'Sklep Testowy', 'Food');
  await decide(page, 'Zasilenie testowe', 'Salary');
  await expectImportReady(page);
  await importButton(page).click();
  await expect(
    page.getByRole('region', { name: 'Import finished', exact: true }).getByText('Transfers joined from two transactions in the files: 1. Each is counted once.', { exact: true }),
  ).toBeVisible();
  await closeSummary(page, 'Import finished', {
    Expenses: '1',
    Income: '1',
    Transfers: '1',
    'Linked account numbers': '2',
    'Not completed (reverted or pending)': '1',
  });
  await openBankImport(page);
  await expect(savedImports(page)).toHaveCount(1);
  await expectBalances(page, { 'Revolut PLN': 'PLN 564.50', 'Revolut EUR': '€10.00' });
  const afterImport = await savedTransactions(page);
  expect(afterImport).toHaveLength(3);
  expect(afterImport.filter((transaction) => transaction.kind === 'transfer')).toEqual([
    expect.objectContaining({ date: `${month}-05`, account_name: 'Revolut PLN', to_account_name: 'Revolut EUR', amount: 4_500, amount_to: 1_000 }),
  ]);
  expect(afterImport.filter((transaction) => transaction.kind === 'expense')).toEqual([expect.objectContaining({ date: `${month}-03`, amount: 1_050 })]);

  writeFileSync(
    file,
    revolutCsv(revolutPolishHeader, [
      `Płatność kartą,Bieżące,${revolutTime(3, '10:00:00')},${revolutTime(4, '09:00:00')},Sklep Testowy,-10.00,0.50,PLN,ZAKOŃCZONO,589.50`,
      `Wymiana,Bieżące,${revolutTime(5, '12:00:00')},${revolutTime(5, '12:00:01')},Wymieniono na EUR,-45.00,0.00,PLN,ZAKOŃCZONO,544.50`,
      `Zasilenie,Bieżące,${revolutTime(7, '08:00:00')},${revolutTime(7, '08:00:00')},Zasilenie kartą,20.00,0.00,PLN,ZAKOŃCZONO,564.50`,
      `Płatność kartą,Bieżące,${revolutTime(9, '08:00:00')},,Kiosk testowy,-2.00,0.00,PLN,COFNIĘTO,`,
    ]),
  );
  await chooseFiles(page, 'Revolut');
  await expect(numbersPanel(page).getByRole('button', { name: /^Show rows of PLN \(\d+\)$/ })).toBeVisible();
  await expect(numbersPanel(page).getByRole('button', { name: /^Show rows of EUR/ })).toHaveCount(0);
  await expect(transactions.getByText('Nothing to import. Repeated: 3; Not completed: 1', { exact: true })).toBeVisible();
  await expect(
    transactions.getByText('3 rows were left out because they are already in the app. Skipped by the bank: 1', { exact: true }),
  ).toBeVisible();
  await expect(reviewRows(page)).toHaveCount(0);
  await page.getByRole('button', { name: 'Finish', exact: true }).click();
  await closeSummary(page, 'Nothing was saved', { Repeated: '3', 'Not completed (reverted or pending)': '1' });
  await openBankImport(page);
  await expect(savedImports(page)).toHaveCount(1);
  await expectBalances(page, { 'Revolut PLN': 'PLN 564.50', 'Revolut EUR': '€10.00' });
  expect(await savedTransactions(page)).toEqual(afterImport);
  await app.close();
  expect(storedRows(app)).toEqual([
    ['Revolut PLN', -4_500, 'created', 'transfer', 4_500, null],
    ['Revolut PLN', -1_050, 'created', 'expense', 1_050, 'Food'],
    ['Revolut EUR', 1_000, 'created', 'transfer', 4_500, null],
    ['Revolut PLN', 2_000, 'created', 'income', 2_000, 'Salary'],
  ]);
});
