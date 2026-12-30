import { mkdirSync, writeFileSync } from 'node:fs';
import { delimiter } from 'node:path';
import { test, expect, type App } from './fixtures';
import type { Page } from '@playwright/test';
import { acceptConfirm, firstOfMonth, goTo, isoDate, openBankImport, openFinanceSection, openFinanceSettings, startApp } from './helpers';

type Invoke = { __TAURI_INTERNALS__: { invoke: (cmd: string, args: unknown) => Promise<unknown> } };

const month = firstOfMonth(1).slice(0, 7);
const earlierMonth = firstOfMonth(2).slice(0, 7);
const today = isoDate(new Date());
const ownIban = 'CH2800999000000000011T';
const otherIban = 'CH32009990000000000025';
const cardAccount = '0000 0000 0001';
const shotDir = 'e2e/results/ubs';
const sizes = [
  { width: 1280, height: 650 },
  { width: 960, height: 640 },
];

function spacedIban(iban: string) {
  return iban.match(/.{1,4}/g)!.join(' ');
}

function isoDay(day: number) {
  return `${month}-${String(day).padStart(2, '0')}`;
}

function cardDay(day: number) {
  return `${String(day).padStart(2, '0')}.${month.slice(5)}.${month.slice(0, 4)}`;
}

interface AccountLine {
  trade: string;
  booked: string;
  debit?: string;
  credit?: string;
  number: string;
  name: string;
  kind: string;
  details: string;
}

function accountLine(line: AccountLine) {
  return [line.trade, '', line.booked, line.booked, 'CHF', line.debit ?? '', line.credit ?? '', '', '', line.number, line.name, line.kind, line.details, '', ''].join(';');
}

function orderPayment(amount: string, number: string, name: string) {
  return ['', '', '', '', '', '', '', amount, '', number, name, 'e-banking payment', `"Account no. IBAN: ${spacedIban(otherIban)}; Transaction no. ${number}"`, '', ''].join(';');
}

function accountCsv(opening: string, closing: string, rows: string[]) {
  const header = [
    'Account number:;0999 00000001.01M;',
    `IBAN:;${spacedIban(ownIban)};`,
    `From:;${isoDay(1)};`,
    `Until:;${isoDay(28)};`,
    `Opening balance:;${opening};`,
    `Closing balance:;${closing};`,
    'Valued in:;CHF;',
    `Numbers of transactions in this period:;${rows.length};`,
    '',
    'Trade date;Trade time;Booking date;Value date;Currency;Debit;Credit;Individual amount;Balance;Transaction no.;Description1;Description2;Description3;Footnotes;',
  ];
  return [...header, ...rows, ''].join('\n');
}

function shopText(name: string, place: string, country: string) {
  return `${name.padEnd(25)}${place.padEnd(13)}${country}`;
}

function cardLine(purchase: number, text: string, sector: string, debit: string, credit: string, booked: number) {
  return [cardAccount, '0000 00XX XXXX 0002', 'SAM EXAMPLE', cardDay(purchase), text, sector, debit || credit, 'CHF', '', 'CHF', debit, credit, cardDay(booked)].join(';');
}

function cardCsv(rows: string[]) {
  return [
    'sep=;',
    'Account number;Card number;Account/Cardholder;Purchase date;Booking text;Sector;Amount;Original currency;Rate;Currency;Debit;Credit;Booked',
    ...rows,
    '',
    ';;;;Total per currency;;;;;CHF;0.00;;',
    ';;;;Total card bookings;;;;;;0.00;;',
    '',
  ].join('\n');
}

async function invoke<T>(page: Page, command: string, args: Record<string, unknown> = {}): Promise<T> {
  return page.evaluate(({ command, args }) => (window as unknown as Invoke).__TAURI_INTERNALS__.invoke(command, args), { command, args }) as Promise<T>;
}

async function startWithBankFiles(app: App, ...names: string[]) {
  mkdirSync(app.file('bank-files'));
  const paths = names.map((name) => app.file('bank-files', name));
  app.env.BBB_E2E_DIALOG_PATH = paths.join(delimiter);
  await app.restart();
  await startApp(app.page);
  await invoke(app.page, 'set_rate', { currency: 'CHF', date: `${earlierMonth}-01`, rate: 4.5 });
  return paths;
}

async function createChfAccount(page: Page, name: string, openingDate: string) {
  return invoke<number>(page, 'create_account', {
    input: { name, type: 'current', loan_direction: null, counterparty: null, due_date: null, currency: 'CHF', opening_balance: 0, opening_date: openingDate, notes: '' },
  });
}

interface AccountState {
  name: string;
  opening_balance: number;
  opening_date: string;
  current_balance: number;
}

async function accountStates(page: Page) {
  const accounts = await invoke<AccountState[]>(page, 'list_accounts', { month: today.slice(0, 7) });
  return Object.fromEntries(accounts.map((a) => [a.name, { opening_balance: a.opening_balance, opening_date: a.opening_date, current_balance: a.current_balance }]));
}

interface SavedTransaction {
  kind: string;
  amount: number;
  account_name: string;
  to_account_name: string | null;
}

async function savedTransactions(page: Page) {
  return invoke<SavedTransaction[]>(page, 'list_transactions', { month });
}

async function chooseUbsFiles(page: Page) {
  await openBankImport(page);
  await page.getByRole('radiogroup', { name: 'Bank', exact: true }).getByRole('radio', { name: 'UBS', exact: true }).click();
  await page.getByRole('button', { name: 'Choose files', exact: true }).click();
}

function numbersPanel(page: Page) {
  return page.getByRole('region', { name: 'Accounts in the files', exact: true });
}

function numberAccount(page: Page, lastFour: string) {
  return numbersPanel(page).getByRole('combobox', { name: new RegExp(`^••${lastFour} \\(\\d+\\)$`) });
}

async function chooseAccount(page: Page, lastFour: string, account: string) {
  const list = numberAccount(page, lastFour);
  await list.selectOption({ label: account });
  await expect(list.locator('option:checked')).toHaveText(account);
}

function tab(page: Page, name: 'Accounts in the files' | 'Bank categories') {
  return numbersPanel(page).getByRole('tab', { name: new RegExp(`^${name}`) });
}

function bankCategory(page: Page, name: string) {
  return numbersPanel(page).getByRole('combobox', { name, exact: true });
}

async function chooseBankCategory(page: Page, name: string, choice: string, shown = choice) {
  const list = bankCategory(page, name);
  await list.selectOption({ label: choice });
  await expect(list.locator('option:checked')).toHaveText(shown);
}

function transactionsRegion(page: Page) {
  return page.getByRole('region', { name: 'Transactions', exact: true });
}

function reviewRow(page: Page, text: string) {
  return transactionsRegion(page).getByRole('listitem', { name: text });
}

async function decide(page: Page, text: string, choice: string) {
  const list = reviewRow(page, text).getByRole('combobox', { name: /^Decision:/ });
  await list.focus();
  await list.selectOption({ label: choice });
  await expect(list.locator('option:checked')).toHaveText(choice);
}

function importButton(page: Page) {
  return page.getByRole('button', { name: 'Import', exact: true });
}

function summaryRegion(page: Page) {
  return page.getByRole('region', { name: 'Import finished', exact: true });
}

async function summaryCounts(page: Page) {
  return summaryRegion(page)
    .locator('dt')
    .evaluateAll((labels) => Object.fromEntries(labels.map((label) => [label.textContent!, label.nextElementSibling!.textContent!])));
}

async function expectNoSidewaysScroll(page: Page) {
  expect(await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth)).toBeLessThanOrEqual(0);
}

async function shoot(page: Page, name: string) {
  for (const size of sizes) {
    await page.setViewportSize(size);
    await expectNoSidewaysScroll(page);
    await page.screenshot({ path: `${shotDir}/${name}-${size.width}x${size.height}.png` });
  }
  await page.setViewportSize(sizes[0]);
}

function undoButton(page: Page) {
  return page.getByRole('button', { name: /^Undo the import from / });
}

test('UBS-01 an account file and a card file chosen together into empty accounts: the opening balance from the file is set, a collective order gives its payments, the card payoff is one transfer so expenses hold only the purchases, bank categories fill the card rows, the balance matches the bank, and Undo brings back the old opening balance (BBB-168, BBB-169, BBB-170, BBB-172)', async ({ app }) => {
  const [accountFile, cardFile] = await startWithBankFiles(app, 'ubs-account.csv', 'ubs-card.csv');
  const page = app.page;
  await createChfAccount(page, 'UBS Private', today);
  await createChfAccount(page, 'UBS Card', `${month}-01`);
  const before = await accountStates(page);
  expect(before).toEqual({
    'UBS Private': { opening_balance: 0, opening_date: today, current_balance: 0 },
    'UBS Card': { opening_balance: 0, opening_date: `${month}-01`, current_balance: 0 },
  });

  writeFileSync(
    accountFile,
    accountCsv('1000.00', '3080.60', [
      accountLine({ trade: isoDay(3), booked: isoDay(4), debit: '-45.20', number: '0000002TO0000101', name: 'Alpenblick Bakery', kind: 'Debit card payment', details: '"Transaction no. 0000002TO0000101"' }),
      accountLine({ trade: isoDay(5), booked: isoDay(5), debit: '-300.00', number: '0000002SO0000102', name: 'Collective order', kind: 'e-banking collective order', details: '' }),
      orderPayment('120.00', '0000002SO0000102', 'Studio Linden AG'),
      orderPayment('180.00', '0000002SO0000102', 'Garage Birke GmbH'),
      accountLine({ trade: isoDay(10), booked: isoDay(10), credit: '2500.00', number: '0000002GK0000103', name: '"Example Works AG;Werkweg 4; 9999 Musterdorf"', kind: 'Salary payment', details: '"Reason for payment: Salary; Transaction no. 0000002GK0000103"' }),
      accountLine({ trade: isoDay(20), booked: isoDay(20), debit: '-64.30', number: '0000002TO0000104', name: 'Card Services Example', kind: 'e-banking payment order', details: '"Transaction no. 0000002TO0000104"' }),
      accountLine({ trade: isoDay(27), booked: '', debit: '-9.90', number: '0000002TO0000105', name: 'Kiosk Seeweg', kind: 'Debit card payment', details: '"Transaction no. 0000002TO0000105"' }),
    ]),
  );
  writeFileSync(
    cardFile,
    cardCsv([
      cardLine(14, shopText('MARKT LINDENHOF', 'ZUERICH', 'CHE'), 'Grocery stores', '41.80', '', 15),
      cardLine(16, shopText('CAFE SEEBLICK', 'LUZERN', 'CHE'), 'Restaurants', '22.50', '', 17),
      cardLine(21, 'PAYMENT RECEIVED - THANK YOU', '', '', '64.30', 21),
    ]),
  );

  await chooseUbsFiles(page);
  await expect(numbersPanel(page)).toBeVisible();
  await chooseAccount(page, ownIban.slice(-4), 'UBS Private');
  await chooseAccount(page, cardAccount.slice(-4), 'UBS Card');
  const opening = numbersPanel(page).getByRole('checkbox', {
    name: new RegExp(`^UBS Private: Set the opening balance: CHF\\s1,000\\.00, 01/${month.slice(5)}/${month.slice(0, 4)} \\(from the file\\)$`),
  });
  await expect(opening).toBeChecked();
  await expect(numbersPanel(page).getByRole('checkbox')).toHaveCount(1);
  await expect(transactionsRegion(page).getByText('Skipped by the bank: 1', { exact: true })).toBeVisible();
  await expect(reviewRow(page, 'Kiosk Seeweg')).toHaveCount(0);
  await expect(reviewRow(page, 'Collective order')).toHaveCount(0);
  await expect(reviewRow(page, 'Studio Linden AG')).toContainText('120.00');
  await expect(reviewRow(page, 'Garage Birke GmbH')).toContainText('180.00');
  await expect(transactionsRegion(page).locator('.mark').filter({ hasText: 'One transfer' })).toHaveCount(1);
  await expect(tab(page, 'Accounts in the files').locator('.badge')).toHaveCount(0);
  await expect(tab(page, 'Bank categories').locator('.badge')).toHaveText('2');
  await shoot(page, 'review-accounts-tab');

  await tab(page, 'Bank categories').click();
  await expect(tab(page, 'Bank categories')).toHaveAttribute('aria-selected', 'true');
  await expect(opening).toBeVisible();
  await expect(bankCategory(page, 'Grocery stores')).toBeVisible();
  await expect(bankCategory(page, 'Restaurants')).toBeVisible();
  await shoot(page, 'review-bank-categories-tab');
  await chooseBankCategory(page, 'Grocery stores', 'Food');
  await chooseBankCategory(page, 'Restaurants', 'Create the category Restaurants', 'Restaurants');
  await expect(tab(page, 'Bank categories').locator('.badge')).toHaveCount(0);
  await expect(reviewRow(page, 'MARKT LINDENHOF').locator('.mark')).toHaveText('From bank');
  await expect(reviewRow(page, 'CAFE SEEBLICK').locator('.mark')).toHaveText('From bank');

  await decide(page, 'Alpenblick Bakery', 'Food');
  await decide(page, 'Studio Linden AG', 'Housing');
  await decide(page, 'Garage Birke GmbH', 'Transport');
  await decide(page, 'Example Works AG', 'Salary');
  await expect(importButton(page)).toBeEnabled();
  await importButton(page).click();
  await expect(summaryRegion(page)).toBeVisible();
  expect(await summaryCounts(page)).toMatchObject({ Expenses: '5', Income: '1', Transfers: '1', 'Not completed (reverted or pending)': '1' });
  await expect(summaryRegion(page).locator('.checks li')).toHaveText(['UBS Private: The balance matches the bank']);
  await shoot(page, 'summary-balance');
  await summaryRegion(page).getByRole('button', { name: 'Done', exact: true }).click();

  expect(await accountStates(page)).toEqual({
    'UBS Private': { opening_balance: 100_000, opening_date: `${month}-01`, current_balance: 100_000 - 4_520 - 30_000 + 250_000 - 6_430 },
    'UBS Card': { opening_balance: 0, opening_date: `${month}-01`, current_balance: 0 },
  });
  expect((await accountStates(page))['UBS Private'].current_balance).toBe(308_060 + 990);
  const saved = await savedTransactions(page);
  expect(saved.filter((t) => t.kind === 'expense').map((t) => [t.account_name, t.amount]).sort()).toEqual(
    [
      ['UBS Card', 2_250],
      ['UBS Card', 4_180],
      ['UBS Private', 12_000],
      ['UBS Private', 18_000],
      ['UBS Private', 4_520],
    ].sort(),
  );
  expect(saved.filter((t) => t.kind === 'transfer').map((t) => [t.account_name, t.to_account_name, t.amount])).toEqual([['UBS Private', 'UBS Card', 6_430]]);
  expect(saved.filter((t) => t.kind === 'income').map((t) => [t.account_name, t.amount])).toEqual([['UBS Private', 250_000]]);

  await openBankImport(page);
  await undoButton(page).click();
  await acceptConfirm(page, { title: /^Undo the import from .+\?$/, message: /^Edits to its transactions will be lost/, button: 'Undo' });
  await expect(undoButton(page)).toHaveCount(0);
  expect(await accountStates(page)).toEqual(before);
  expect(await savedTransactions(page)).toEqual([]);

  await openFinanceSettings(page);
  await openFinanceSection(page, 'Import rules');
  const links = page.getByRole('list', { name: 'Bank categories', exact: true }).getByRole('listitem');
  await expect(links.filter({ hasText: 'Grocery stores' })).toContainText('Food');
  await expect(links.filter({ hasText: 'Restaurants' })).toContainText('Restaurants');
});

test('UBS-02 a bank category linked in the first card import fills a new shop of that category "From bank" in the next one without asking, a shop decided by hand is filled "From history", the bank data keeps the bank name, and the link is shown and deleted in Settings (BBB-169, BBB-171)', async ({ app }) => {
  const [cardFile] = await startWithBankFiles(app, 'ubs-card.csv');
  const page = app.page;
  await createChfAccount(page, 'UBS Card', `${month}-01`);

  writeFileSync(
    cardFile,
    cardCsv([
      cardLine(3, shopText('MARKT LINDENHOF', 'ZUERICH', 'CHE'), 'Grocery stores', '30.40', '', 4),
      cardLine(5, shopText('CAFE SEEBLICK', 'LUZERN', 'CHE'), 'Restaurants', '12.00', '', 6),
    ]),
  );
  await chooseUbsFiles(page);
  await chooseAccount(page, cardAccount.slice(-4), 'UBS Card');
  await expect(tab(page, 'Bank categories').locator('.badge')).toHaveText('2');
  await tab(page, 'Bank categories').click();
  await chooseBankCategory(page, 'Grocery stores', 'Food');
  await expect(tab(page, 'Bank categories').locator('.badge')).toHaveText('1');
  await expect(reviewRow(page, 'MARKT LINDENHOF').locator('.mark')).toHaveText('From bank');
  await decide(page, 'CAFE SEEBLICK', 'Entertainment');
  await importButton(page).click();
  await expect(summaryRegion(page)).toBeVisible();
  await summaryRegion(page).getByRole('button', { name: 'Done', exact: true }).click();

  writeFileSync(
    cardFile,
    cardCsv([
      cardLine(3, shopText('MARKT LINDENHOF', 'ZUERICH', 'CHE'), 'Grocery stores', '30.40', '', 4),
      cardLine(5, shopText('CAFE SEEBLICK', 'LUZERN', 'CHE'), 'Restaurants', '12.00', '', 6),
      cardLine(12, shopText('BIOLADEN ROSENGARTEN', 'BERN', 'CHE'), 'Grocery stores', '55.65', '', 13),
      cardLine(14, shopText('CAFE SEEBLICK', 'LUZERN', 'CHE'), 'Restaurants', '8.70', '', 15),
    ]),
  );
  await chooseUbsFiles(page);
  await expect(tab(page, 'Bank categories')).toHaveAttribute('aria-selected', 'true');
  await expect(bankCategory(page, 'Grocery stores')).toHaveCount(0);
  await expect(bankCategory(page, 'Restaurants')).toBeVisible();
  await expect(transactionsRegion(page).getByRole('listitem')).toHaveCount(2);
  const market = reviewRow(page, 'BIOLADEN ROSENGARTEN');
  const cafe = reviewRow(page, 'CAFE SEEBLICK');
  await expect(market).toContainText('55.65');
  await expect(market.locator('.mark')).toHaveText('From bank');
  await expect(market.getByRole('combobox', { name: /^Decision:/ }).locator('option:checked')).toHaveText('Food');
  await expect(cafe).toContainText('8.70');
  await expect(cafe.locator('.mark')).toHaveText('From history');
  await expect(cafe.getByRole('combobox', { name: /^Decision:/ }).locator('option:checked')).toHaveText('Entertainment');
  await market.getByRole('button', { name: /^Bank data: / }).click();
  await expect(market.getByText('Grocery stores', { exact: true })).toBeVisible();
  await expect(importButton(page)).toBeEnabled();
  await importButton(page).click();
  await expect(summaryRegion(page)).toBeVisible();
  await summaryRegion(page).getByRole('button', { name: 'Done', exact: true }).click();

  const saved = await invoke<{ kind: string; amount: number; lines: { category_name: string }[] }[]>(page, 'list_transactions', { month });
  expect(saved.map((t) => [t.kind, t.amount, t.lines.map((l) => l.category_name).join()]).sort()).toEqual(
    [
      ['expense', 3_040, 'Food'],
      ['expense', 5_565, 'Food'],
      ['expense', 1_200, 'Entertainment'],
      ['expense', 870, 'Entertainment'],
    ].sort(),
  );
  expect((await accountStates(page))['UBS Card'].current_balance).toBe(-(3_040 + 1_200 + 5_565 + 870));

  await openFinanceSettings(page);
  await openFinanceSection(page, 'Import rules');
  const links = page.getByRole('list', { name: 'Bank categories', exact: true }).getByRole('listitem');
  await expect(links.filter({ hasText: 'Grocery stores' })).toContainText('Food');
  await expect(links.filter({ hasText: 'Restaurants' })).toHaveCount(0);
  await page.getByRole('button', { name: 'Delete: Grocery stores', exact: true }).click();
  await acceptConfirm(page, { title: /^Delete the link .*Grocery stores.*\?$/, button: 'Delete' });
  await expect(page.getByRole('list', { name: 'Bank categories', exact: true })).toHaveCount(0);
  await goTo(page, 'Transactions');
});

test('UBS-03 a card bill saved as an expense from an account file becomes the transfer to the card when the card file comes later: preselected, expenses keep only the purchases, and Undo brings the expense back with its category (BBB-170)', async ({ app }) => {
  const [file] = await startWithBankFiles(app, 'ubs.csv');
  const page = app.page;
  await createChfAccount(page, 'UBS Private', today);
  await createChfAccount(page, 'UBS Card', `${month}-01`);

  writeFileSync(
    file,
    accountCsv('500.00', '435.70', [
      accountLine({ trade: isoDay(20), booked: isoDay(20), debit: '-64.30', number: '0000003TO0000201', name: 'Card Services Example', kind: 'e-banking payment order', details: '"Transaction no. 0000003TO0000201"' }),
    ]),
  );
  await chooseUbsFiles(page);
  await chooseAccount(page, ownIban.slice(-4), 'UBS Private');
  await decide(page, 'Card Services Example', 'Bills');
  await importButton(page).click();
  await expect(summaryRegion(page)).toBeVisible();
  await summaryRegion(page).getByRole('button', { name: 'Done', exact: true }).click();
  const firstSaved = await invoke<{ id: number; kind: string; amount: number; account_name: string; lines: { category_name: string | null }[] }[]>(page, 'list_transactions', { month });
  expect(firstSaved.map((t) => [t.kind, t.account_name, t.amount, t.lines.map((l) => l.category_name).join()])).toEqual([['expense', 'UBS Private', 6_430, 'Bills']]);
  const billId = firstSaved[0].id;
  expect((await accountStates(page))['UBS Private']).toEqual({ opening_balance: 50_000, opening_date: `${month}-01`, current_balance: 43_570 });

  writeFileSync(
    file,
    cardCsv([
      cardLine(14, shopText('MARKT LINDENHOF', 'ZUERICH', 'CHE'), '', '41.80', '', 15),
      cardLine(16, shopText('CAFE SEEBLICK', 'LUZERN', 'CHE'), '', '22.50', '', 17),
      cardLine(22, 'PAYMENT RECEIVED - THANK YOU', '', '', '64.30', 22),
    ]),
  );
  await chooseUbsFiles(page);
  await chooseAccount(page, cardAccount.slice(-4), 'UBS Card');
  const payment = reviewRow(page, 'PAYMENT RECEIVED');
  await expect(payment).toBeVisible();
  await payment.getByRole('button', { name: /Change the choice:/ }).click();
  const choice = page.getByRole('dialog');
  const converted = choice.getByRole('button', { name: /Becomes a transfer to the card/ });
  await expect(converted).toHaveCount(1);
  await expect(converted).toHaveAttribute('aria-pressed', 'true');
  await expect(converted).toContainText('Card Services Example');
  await expect(converted).toContainText('64.30');
  await choice.getByRole('button', { name: 'Close', exact: true }).click();
  await expect(choice).toHaveCount(0);
  await decide(page, 'MARKT LINDENHOF', 'Food');
  await decide(page, 'CAFE SEEBLICK', 'Entertainment');
  await expect(importButton(page)).toBeEnabled();
  await importButton(page).click();
  await expect(summaryRegion(page)).toBeVisible();
  await summaryRegion(page).getByRole('button', { name: 'Done', exact: true }).click();

  const saved = await invoke<{ id: number; kind: string; amount: number; account_name: string; to_account_name: string | null }[]>(page, 'list_transactions', { month });
  expect(saved.filter((t) => t.kind === 'expense').map((t) => [t.account_name, t.amount]).sort()).toEqual([
    ['UBS Card', 2_250],
    ['UBS Card', 4_180],
  ]);
  expect(saved.filter((t) => t.kind === 'transfer').map((t) => [t.id, t.account_name, t.to_account_name, t.amount])).toEqual([[billId, 'UBS Private', 'UBS Card', 6_430]]);
  expect(saved.filter((t) => t.kind === 'income')).toEqual([]);
  const afterConversion = await accountStates(page);
  expect(afterConversion['UBS Private'].current_balance).toBe(43_570);
  expect(afterConversion['UBS Card'].current_balance).toBe(0);

  await openBankImport(page);
  await undoButton(page).click();
  await acceptConfirm(page, { title: /^Undo the import from .+\?$/, button: 'Undo' });
  const restored = await invoke<{ id: number; kind: string; amount: number; account_name: string; lines: { category_name: string | null }[] }[]>(page, 'list_transactions', { month });
  expect(restored).toEqual(firstSaved);
  expect(restored.map((t) => [t.id, t.kind, t.account_name, t.amount, t.lines.map((l) => l.category_name).join()])).toEqual([[billId, 'expense', 'UBS Private', 6_430, 'Bills']]);
  const afterUndo = await accountStates(page);
  expect(afterUndo['UBS Private'].current_balance).toBe(43_570);
  expect(afterUndo['UBS Card'].current_balance).toBe(0);
});
