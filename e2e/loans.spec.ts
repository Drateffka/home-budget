import { test, expect } from './fixtures';
import { acceptConfirm, createAccount, goTo, isoDate, kpi, periodSelect, quickAdd, startWithAccount } from './helpers';
import type { Locator, Page } from '@playwright/test';

type Invoke = { __TAURI_INTERNALS__: { invoke: (cmd: string, args: unknown) => Promise<unknown> } };

interface AccountRow {
  id: number;
  name: string;
  type: string;
  balance: number;
  archived: boolean;
}

interface LoanRow {
  id: number;
  name: string;
  direction: string;
  counterparty: string | null;
  remaining: number;
  due_date: string | null;
  overdue: boolean;
  settled: boolean;
  settled_on: string | null;
  settled_by: string | null;
  last_repayment: { date: string; amount: number } | null;
}

interface TransactionRow {
  id: number;
  kind: string;
  date: string;
  description: string;
  account_id: number;
  to_account_id: number | null;
  amount: number;
  booking: string | null;
  booking_asset_id: number | null;
  lines: { amount: number; category_id: number }[];
}

interface Summary {
  income: number;
  operating_expenses: number;
  capital_expenses: number;
  result: number;
  cash_flow: number;
  savings_rate: number | null;
  net_worth: number;
  net_worth_change: number;
  funds: number;
  funds_change: number;
}

const now = new Date();
const today = isoDate(now);
const thisMonth = today.slice(0, 7);

function day(offset: number) {
  return isoDate(new Date(now.getFullYear(), now.getMonth(), now.getDate() + offset));
}

function dateText(iso: string) {
  const [y, m, d] = iso.split('-');
  return `${d}/${m}/${y}`;
}

function spaced(text: string) {
  return new RegExp(`^${text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&').replace(/ /g, '\\s')}$`);
}

function normalise(text: string | null | undefined) {
  return (text ?? '').replace(/\s+/g, ' ').trim();
}

async function invoke<T>(page: Page, command: string, args: Record<string, unknown> = {}): Promise<T> {
  return page.evaluate(({ command, args }) => (window as unknown as Invoke).__TAURI_INTERNALS__.invoke(command, args), { command, args }) as Promise<T>;
}

async function invokeError(page: Page, command: string, args: Record<string, unknown> = {}): Promise<string> {
  return page.evaluate(
    async ({ command, args }) => {
      try {
        await (window as unknown as Invoke).__TAURI_INTERNALS__.invoke(command, args);
        return 'ok';
      } catch (error) {
        return typeof error === 'string' ? error : JSON.stringify(error);
      }
    },
    { command, args },
  );
}

async function accounts(page: Page) {
  return invoke<AccountRow[]>(page, 'list_accounts', { month: thisMonth });
}

async function accountId(page: Page, name: string) {
  return (await accounts(page)).find((a) => a.name === name)!.id;
}

async function balances(page: Page) {
  return Object.fromEntries((await accounts(page)).map((a) => [a.name, a.balance]));
}

async function loans(page: Page) {
  return invoke<LoanRow[]>(page, 'list_loans', { today });
}

async function transactions(page: Page) {
  return invoke<TransactionRow[]>(page, 'list_transactions', { month: thisMonth, assetId: null });
}

async function moneyState(page: Page) {
  const { net_worth, net_worth_change: _, funds, funds_change: __, ...figures } = await invoke<Summary>(page, 'month_summary', { month: thisMonth });
  return { figures, netWorth: net_worth, funds, budget: await invoke(page, 'budget', { month: thisMonth }) };
}

async function createLoan(page: Page, direction: 'lent' | 'borrowed', counterparty: string, amount: number, account: number | null, dueDate: string | null = null) {
  return invoke<number>(page, 'create_loan', { input: { direction, counterparty, amount, date: today, account_id: account, due_date: dueDate }, today });
}

async function categoryId(page: Page, name: string, kind: 'income' | 'expense' = 'expense') {
  const categories = await invoke<{ id: number; name: string; kind: string }[]>(page, 'list_categories');
  return categories.find((c) => c.name === name && c.kind === kind)!.id;
}

async function recordExpense(page: Page, account: number, description: string, amount: number, category: number) {
  return invoke<number>(page, 'create_transaction', {
    input: { kind: 'expense', date: today, description, account_id: account, to_account_id: null, amount, amount_to: null, lines: [{ amount, category_id: category, asset_id: null }] },
  });
}

async function openAccounts(page: Page) {
  await goTo(page, 'Transactions');
  await goTo(page, 'Accounts & rates');
  await expect(page.getByRole('heading', { level: 1, name: 'Accounts & rates', exact: true })).toBeVisible();
}

async function refreshKpi(page: Page) {
  const label = normalise(await periodSelect(page).locator('option:checked').innerText());
  await page.getByRole('button', { name: 'Previous month', exact: true }).click();
  await page.getByRole('button', { name: 'Next month', exact: true }).click();
  await expect(periodSelect(page).locator('option:checked')).toHaveText(label);
}

async function kpiTexts(page: Page) {
  const values: Record<string, string> = {};
  for (const name of ['Income', 'Expenses', 'Balance', 'Savings rate']) values[name] = normalise(await kpi(page, name).innerText());
  return values;
}

function loansSection(page: Page) {
  return page.getByRole('region', { name: 'Loans', exact: true });
}

function loanTable(page: Page, name: 'Loans given' | 'Loans received') {
  return page.getByRole('table', { name, exact: true });
}

function listTotal(page: Page, name: 'Loans given' | 'Loans received') {
  return page.locator('.list-head').filter({ has: page.getByRole('heading', { name, exact: true }) }).locator('span.num');
}

async function tableRows(table: Locator) {
  return table.locator('tbody tr').evaluateAll((rows) =>
    rows.map((row) => [...row.querySelectorAll('td')].map((cell) => (cell.textContent ?? '').replace(/\s+/g, ' ').trim()).filter((text) => text !== '')),
  );
}

function settledSummary(page: Page) {
  return loansSection(page).locator('details > summary');
}

async function settledRows(page: Page) {
  const details = loansSection(page).locator('details');
  if (!(await details.evaluate((element) => (element as HTMLDetailsElement).open))) await settledSummary(page).click();
  return tableRows(details.getByRole('table'));
}

function loanForm(page: Page) {
  return page.getByRole('form', { name: 'New loan', exact: true });
}

function forgiveForm(page: Page) {
  return page.getByRole('form', { name: 'Forgive loan', exact: true });
}

function accountEditor(page: Page) {
  return page.getByRole('form', { name: 'Edit account', exact: true });
}

function toast(page: Page, text: string) {
  return page.getByRole('status').filter({ hasText: text }).last();
}

function combo(scope: Locator, label: string) {
  return scope.getByRole('combobox', { name: new RegExp(`^${label}`) });
}

async function optionTexts(select: Locator) {
  return (await select.locator('option').allTextContents()).map(normalise);
}

async function newLoan(page: Page, data: { direction?: 'Given' | 'Received'; who: string; amount: string; account?: string; date?: string; due?: string }) {
  await page.locator('.page-head').getByRole('button', { name: 'New loan', exact: true }).click();
  const form = loanForm(page);
  await expect(form).toBeVisible();
  if (data.direction) await form.getByRole('radio', { name: data.direction, exact: true }).click();
  await form.getByLabel('With whom', { exact: true }).fill(data.who);
  await form.getByLabel(/^Amount \(/).fill(data.amount);
  if (data.date) await form.getByLabel('Date', { exact: true }).fill(data.date);
  if (data.account) await combo(form, data.direction === 'Received' ? 'To account' : 'From account').selectOption({ label: data.account });
  if (data.due) await form.getByLabel('Due date (optional)', { exact: true }).fill(data.due);
  await form.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(form).toBeHidden();
  await expect(toast(page, 'Loan saved.')).toBeVisible();
}

function quickAddAmount(page: Page) {
  return quickAdd(page).locator('label.amount input');
}

test('LOAN-01 New loan in both directions and without a transfer: the Loans section lists with totals, remaining, due date, overdue, settled loans, and net worth unchanged by lending (BBB-048)', async ({ page }) => {
  await startWithAccount(page);
  await createAccount(page, { name: 'Savings', balance: '500' });
  await openAccounts(page);
  await expect(page.locator('.page-head .tools button')).toHaveText(['New loan', 'New account']);
  await expect(loansSection(page)).toHaveCount(0);
  await expect(page.locator('.card.account')).toHaveCount(2);
  await refreshKpi(page);
  const worthText = normalise(await kpi(page, 'Net worth').innerText());
  const before = await moneyState(page);

  await page.locator('.page-head').getByRole('button', { name: 'New loan', exact: true }).click();
  const form = loanForm(page);
  await expect(form).toBeVisible();
  await expect(form.getByRole('heading', { name: 'New loan', exact: true })).toBeVisible();
  await expect(form.getByLabel('With whom', { exact: true })).toBeFocused();
  await expect(form.getByRole('radio', { name: 'Given', exact: true })).toHaveAttribute('aria-checked', 'true');
  await expect(form.getByRole('radio', { name: 'Received', exact: true })).toHaveAttribute('aria-checked', 'false');
  await expect(form.getByLabel('Amount (PLN)', { exact: true })).toHaveValue('');
  await expect(form.getByLabel('Date', { exact: true })).toHaveValue(today);
  const fromAccount = combo(form, 'From account');
  const options = await optionTexts(fromAccount);
  expect(options[0]).toBe('No transfer');
  expect(options.slice(1).sort()).toEqual(['PKO · PLN', 'Savings · PLN']);
  await expect(fromAccount.locator('option:checked')).toHaveText(options[1]);
  await expect(form.getByLabel('Due date (optional)', { exact: true })).toHaveValue('');
  await form.getByRole('radio', { name: 'Received', exact: true }).click();
  await expect(combo(form, 'To account')).toBeVisible();
  await expect(combo(form, 'From account')).toHaveCount(0);
  await form.getByRole('radio', { name: 'Given', exact: true }).click();
  await form.getByLabel('With whom', { exact: true }).fill('Friend');
  await form.getByLabel('Amount (PLN)', { exact: true }).fill('0');
  await form.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(form.getByRole('alert')).toHaveText('Enter an amount greater than zero.');
  expect(await loans(page)).toEqual([]);
  await form.getByRole('button', { name: 'Cancel', exact: true }).click();
  await expect(form).toBeHidden();

  await newLoan(page, { who: 'Friend', amount: '300', account: 'PKO · PLN', due: day(30) });
  await newLoan(page, { direction: 'Received', who: 'Colleague', amount: '200', account: 'Savings · PLN' });
  expect(await balances(page)).toEqual({ PKO: 70_000, Savings: 70_000, Friend: 30_000, Colleague: -20_000 });
  const lent = await moneyState(page);
  expect(lent).toEqual(before);
  await refreshKpi(page);
  await expect(kpi(page, 'Net worth')).toHaveText(spaced(worthText));

  await newLoan(page, { who: 'Neighbour', amount: '150', account: 'No transfer', date: day(-40), due: day(-1) });
  await newLoan(page, { direction: 'Received', who: 'Friend', amount: '50', account: 'No transfer' });
  expect(await balances(page)).toEqual({ PKO: 70_000, Savings: 70_000, Friend: 30_000, Colleague: -20_000, Neighbour: 15_000, 'Friend (2)': -5_000 });
  const opened = await moneyState(page);
  expect(opened.figures).toEqual(before.figures);
  expect(opened.netWorth - before.netWorth).toBe(15_000 - 5_000);
  expect(opened.funds - before.funds).toBe(15_000 - 5_000);

  await expect(page.locator('.card.account')).toHaveCount(2);
  await expect(loansSection(page).getByRole('heading', { level: 2 })).toHaveText('Loans');
  await expect(loanTable(page, 'Loans given').getByRole('columnheader')).toHaveText(['With whom', 'Remaining', 'Last repayment', 'Due date', 'Actions']);
  await expect.poll(async () => (await tableRows(loanTable(page, 'Loans given'))).sort()).toEqual([
    ['Friend', 'PLN 300', '–', dateText(day(30))],
    ['Neighbour', 'PLN 150', '–', expect.stringMatching(new RegExp(`^${dateText(day(-1))} ?Overdue$`))],
  ]);
  await expect.poll(async () => (await tableRows(loanTable(page, 'Loans received'))).sort()).toEqual([
    ['Colleague', 'PLN 200', '–', '–'],
    ['Friend (2)', 'PLN 50', '–', '–'],
  ]);
  await expect(listTotal(page, 'Loans given')).toHaveText(spaced('PLN 450'));
  await expect(listTotal(page, 'Loans received')).toHaveText(/^[-−]PLN\s250$/);
  await expect(loanTable(page, 'Loans given').locator('.pill')).toHaveText(['Overdue']);
  await expect(page.getByRole('button', { name: 'Edit: Friend', exact: true })).toHaveAttribute('title', 'Edit: Friend');
  await expect(settledSummary(page)).toHaveCount(0);

  const colleague = await accountId(page, 'Colleague');
  await invoke(page, 'create_transaction', {
    input: { kind: 'transfer', date: today, description: 'Back to Colleague', account_id: await accountId(page, 'Savings'), to_account_id: colleague, amount: 20_000, amount_to: null, lines: [] },
  });
  await openAccounts(page);
  await expect.poll(() => tableRows(loanTable(page, 'Loans received'))).toEqual([['Friend (2)', 'PLN 50', '–', '–']]);
  await expect(listTotal(page, 'Loans received')).toHaveText(/^[-−]PLN\s50$/);
  await expect(settledSummary(page)).toHaveText('Settled (1)');
  expect(await settledRows(page)).toEqual([['Colleague', 'Received', `Repaid ${dateText(today)}`]]);
  expect((await loans(page)).find((l) => l.id === colleague)).toMatchObject({ remaining: 0, settled: true, settled_on: today, settled_by: 'repayment' });
  expect((await moneyState(page)).netWorth).toBe(opened.netWorth);
  await loansSection(page).getByRole('link', { name: 'Colleague', exact: true }).click();
  await expect(page).toHaveURL(/\/month$/);
  await expect(page.locator('section.list .row').filter({ hasText: 'Back to Colleague' })).toHaveCount(1);

  const periodHeading = (await page.getByRole('heading', { level: 1 }).innerText()).trim();
  const savings = await accountId(page, 'Savings');
  const oldYear = now.getFullYear() - 1;
  await invoke(page, 'create_transaction', {
    input: { kind: 'expense', date: `${oldYear}-06-15`, description: 'Old savings fee', account_id: savings, to_account_id: null, amount: 1_000, amount_to: null, lines: [{ amount: 1_000, category_id: await categoryId(page, 'Food'), asset_id: null }] },
  });
  const touching = async (id: number) => {
    const years = [oldYear, now.getFullYear()];
    const lists = await Promise.all(years.map((year) => invoke<TransactionRow[]>(page, 'list_transactions', { month: String(year), assetId: null })));
    return lists.flat().filter((t) => t.account_id === id || t.to_account_id === id);
  };
  const activeChips = page.getByRole('group', { name: 'Active filters' }).getByRole('button', { name: /^Remove filter: / });
  const listRows = page.locator('section.list .row');
  const allYearsHead = page.locator('section.list .list-head');
  const savingsRows = await touching(savings);
  expect(savingsRows.map((t) => t.description)).toEqual(expect.arrayContaining(['Back to Colleague', 'Old savings fee']));

  await openAccounts(page);
  const savingsCard = page.locator('.card.account').filter({ has: page.locator('strong', { hasText: /^Savings$/ }) });
  await expect(savingsCard.locator('.actions').getByRole('button').first()).toHaveAccessibleName('Transactions');
  await savingsCard.getByRole('button', { name: 'Transactions', exact: true }).click();
  await expect(page).toHaveURL(/\/month$/);
  await expect(allYearsHead.getByRole('heading', { level: 2 })).toHaveText('Results from all years');
  await expect(allYearsHead.getByRole('button', { name: /^Back to: / })).toBeVisible();
  await expect(activeChips).toHaveCount(1);
  await expect(activeChips.first()).toHaveAccessibleName('Remove filter: Savings');
  await expect(listRows).toHaveCount(savingsRows.length);
  await expect(listRows.filter({ hasText: 'Back to Colleague' })).toHaveCount(1);
  await expect(listRows.filter({ hasText: 'Old savings fee' })).toHaveCount(1);
  await expect(listRows.last()).toContainText('Old savings fee');
  await activeChips.first().click();
  await expect(activeChips).toHaveCount(0);
  await expect(allYearsHead).toHaveCount(0);
  await expect(page.getByRole('heading', { level: 1 })).toHaveText(periodHeading);
  await expect(listRows.filter({ hasText: 'Old savings fee' })).toHaveCount(0);

  const friendRows = await touching(await accountId(page, 'Friend'));
  expect(friendRows.length).toBeGreaterThan(0);
  await openAccounts(page);
  const friendRow = loanTable(page, 'Loans given').locator('tbody tr').filter({ hasText: 'Friend' });
  await expect(friendRow.getByRole('button').first()).toHaveAccessibleName('Transactions: Friend');
  await friendRow.getByRole('button', { name: 'Transactions: Friend', exact: true }).click();
  await expect(page).toHaveURL(/\/month$/);
  await expect(allYearsHead.getByRole('heading', { level: 2 })).toHaveText('Results from all years');
  await expect(activeChips).toHaveCount(1);
  await expect(activeChips.first()).toHaveAccessibleName('Remove filter: Friend');
  await expect(listRows).toHaveCount(friendRows.length);
  await expect(listRows.filter({ hasText: 'Back to Colleague' })).toHaveCount(0);
  await allYearsHead.getByRole('button', { name: /^Back to: / }).click();
  await expect(allYearsHead).toHaveCount(0);
  await expect(page.getByRole('heading', { level: 1 })).toHaveText(periodHeading);
});

test('LOAN-02 Repayment and Interest open Quick add filled in for both directions; a full repayment settles the loan (BBB-049)', async ({ page }) => {
  await startWithAccount(page);
  const pko = await accountId(page, 'PKO');
  const friend = await createLoan(page, 'lent', 'Friend', 30_000, pko);
  const colleague = await createLoan(page, 'borrowed', 'Colleague', 20_000, pko);
  const before = await moneyState(page);
  await openAccounts(page);

  await page.getByRole('button', { name: 'Repayment: Friend', exact: true }).click();
  const dialog = quickAdd(page);
  await expect(dialog).toBeVisible();
  await expect(dialog.getByRole('tab', { name: 'Transfer', exact: true })).toHaveAttribute('aria-selected', 'true');
  await expect(dialog.getByLabel('Description', { exact: true })).toHaveValue('Repayment: Friend');
  await expect(combo(dialog, 'From account').locator('option:checked')).toHaveText('Friend · PLN');
  await expect(combo(dialog, 'To account').locator('option:checked')).toHaveText('PKO · PLN');
  await expect(quickAddAmount(page)).toHaveValue('300.00');
  await quickAddAmount(page).fill('100');
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog).toBeHidden();
  await expect.poll(() => tableRows(loanTable(page, 'Loans given'))).toEqual([['Friend', 'PLN 200', `${dateText(today)} · PLN 100`, '–']]);

  await page.getByRole('button', { name: 'Repayment: Colleague', exact: true }).click();
  await expect(dialog).toBeVisible();
  await expect(dialog.getByLabel('Description', { exact: true })).toHaveValue('Repayment: Colleague');
  await expect(combo(dialog, 'From account').locator('option:checked')).toHaveText('PKO · PLN');
  await expect(combo(dialog, 'To account').locator('option:checked')).toHaveText('Colleague · PLN');
  await expect(quickAddAmount(page)).toHaveValue('200.00');
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog).toBeHidden();
  await expect(loanTable(page, 'Loans received')).toHaveCount(0);
  await expect(settledSummary(page)).toHaveText('Settled (1)');
  expect(await settledRows(page)).toEqual([['Colleague', 'Received', `Repaid ${dateText(today)}`]]);

  const repayments = (await transactions(page)).filter((t) => t.description.startsWith('Repayment: '));
  expect(repayments.map((t) => [t.description, t.kind, t.account_id, t.to_account_id, t.amount]).sort()).toEqual([
    ['Repayment: Colleague', 'transfer', pko, colleague, 20_000],
    ['Repayment: Friend', 'transfer', friend, pko, 10_000],
  ]);
  expect(await balances(page)).toEqual({ PKO: 100_000 - 30_000 + 20_000 + 10_000 - 20_000, Friend: 20_000, Colleague: 0 });
  expect(await moneyState(page)).toEqual(before);

  await page.getByRole('button', { name: 'Interest: Friend', exact: true }).click();
  await expect(dialog).toBeVisible();
  await expect(dialog.getByRole('tab', { name: 'Income', exact: true })).toHaveAttribute('aria-selected', 'true');
  await expect(dialog.getByLabel('Description', { exact: true })).toHaveValue('Interest: Friend');
  await expect(combo(dialog, 'To account').locator('option:checked')).toHaveText('PKO · PLN');
  await expect(quickAddAmount(page)).toHaveValue('');
  await quickAddAmount(page).fill('15');
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog).toBeHidden();
  const paid = (await transactions(page)).find((t) => t.description === 'Interest: Friend')!;
  expect(paid).toMatchObject({ kind: 'income', account_id: pko, amount: 1_500, booking: null, lines: [expect.objectContaining({ amount: 1_500, category_name: 'Interest' })] });
  const after = await moneyState(page);
  expect(after.figures.income - before.figures.income).toBe(1_500);
  expect(after.netWorth - before.netWorth).toBe(1_500);
  expect(after.funds - before.funds).toBe(1_500);
  await expect.poll(() => tableRows(loanTable(page, 'Loans given'))).toEqual([['Friend', 'PLN 200', `${dateText(today)} · PLN 100`, '–']]);
});

test('LOAN-03 Forgive: amount checks, a partial and a full forgiveness, the neutral row in the month view and undoing it; net worth moves, KPIs and the budget do not (BBB-049)', async ({ page }) => {
  await startWithAccount(page);
  const pko = await accountId(page, 'PKO');
  const neighbour = await createLoan(page, 'lent', 'Neighbour', 50_000, pko);
  const food = await categoryId(page, 'Food');
  await invoke(page, 'set_budget', { month: thisMonth, categoryId: food, planned: 50_000 });
  await recordExpense(page, pko, 'Groceries', 5_000, food);
  await goTo(page, 'Transactions');
  await refreshKpi(page);
  const kpiBefore = await kpiTexts(page);
  const before = await moneyState(page);
  await openAccounts(page);

  await page.getByRole('button', { name: 'Forgive: Neighbour', exact: true }).click();
  const form = forgiveForm(page);
  await expect(form).toBeVisible();
  await expect(form.locator('p').first()).toHaveText(spaced('Neighbour · PLN 500.00 left'));
  const amount = form.getByLabel('Amount (PLN)', { exact: true });
  await expect(amount).toBeFocused();
  await expect(amount).toHaveValue('500.00');
  await expect(form.getByLabel('Date', { exact: true })).toHaveValue(today);
  await expect(form.getByLabel('Date', { exact: true })).toHaveAttribute('max', today);
  for (const wrong of ['0', '600']) {
    await amount.fill(wrong);
    await form.getByRole('button', { name: 'Forgive', exact: true }).click();
    await expect(form.getByRole('alert')).toHaveText('The amount must be above zero and not more than the loan balance.');
  }
  expect((await transactions(page)).filter((t) => t.booking === 'forgiveness')).toEqual([]);
  await amount.fill('200');
  await form.getByRole('button', { name: 'Forgive', exact: true }).click();
  await expect(form).toBeHidden();
  await expect(toast(page, 'Forgiven: Neighbour.')).toBeVisible();
  await expect.poll(() => tableRows(loanTable(page, 'Loans given'))).toEqual([['Neighbour', 'PLN 300', '–', '–']]);

  const [forgiveness] = (await transactions(page)).filter((t) => t.booking === 'forgiveness');
  expect(forgiveness).toMatchObject({ kind: 'expense', date: today, description: 'Forgiveness: Neighbour', account_id: neighbour, amount: 20_000, booking_asset_id: null, lines: [] });
  expect((await balances(page)).Neighbour).toBe(30_000);
  const partly = await moneyState(page);
  expect(partly.figures).toEqual(before.figures);
  expect(partly.budget).toEqual(before.budget);
  expect(partly.netWorth - before.netWorth).toBe(-20_000);
  expect(partly.funds - before.funds).toBe(-20_000);
  expect(await invokeError(page, 'update_transaction', { id: forgiveness.id, input: { kind: 'expense', date: today, description: 'Changed', account_id: neighbour, to_account_id: null, amount: 100, amount_to: null, lines: [{ amount: 100, category_id: food, asset_id: null }] } })).toBe('sale_transaction_locked');

  await goTo(page, 'Transactions');
  await refreshKpi(page);
  expect(await kpiTexts(page)).toEqual(kpiBefore);
  await expect.poll(() => page.locator('section.list .day').evaluateAll((days) => days.map((d) => (d.children[1]?.textContent ?? '').replace(/\s+/g, ' ').trim()))).toEqual(['−PLN 50.00']);
  const bookingRow = page.locator('section.list .booking-row').filter({ has: page.locator('.what strong', { hasText: /^Forgiveness: Neighbour$/ }) });
  await expect(bookingRow).toHaveCount(1);
  const link = bookingRow.locator('a.row');
  await expect(link.locator('.what small')).toHaveText('Loan forgiveness');
  await expect(link).toHaveAttribute('title', 'Open the loans in Accounts and rates.');
  await expect(link).toHaveAttribute('href', '/accounts');
  await expect(link.locator('.amt strong')).toHaveText(spaced('PLN 200.00'));
  await expect(link.locator('.amt strong')).not.toHaveClass(/\b(income|expense)\b/);
  await expect(page.getByRole('group', { name: 'Kind filter' }).getByRole('button')).toHaveText([/^All · 3$/, /^Expenses · 1$/, /^Income · 0$/, /^Transfers · 1$/]);
  await page.getByRole('group', { name: 'Kind filter' }).getByRole('button', { name: /^Expenses/ }).click();
  await expect(bookingRow).toHaveCount(0);
  await expect(page.locator('section.list .row')).toHaveCount(1);
  await expect(page.locator('section.list .row .what strong')).toHaveText(['Groceries']);
  await expect(page.locator('section.list .totals')).toHaveText(spaced('Shown: income PLN 0.00, expenses −PLN 50.00'));
  await page.getByRole('group', { name: 'Kind filter' }).getByRole('button', { name: /^All/ }).click();

  const undo = bookingRow.getByRole('button', { name: 'Undo forgiveness: Forgiveness: Neighbour', exact: true });
  await expect(undo).toHaveAttribute('title', 'Undo forgiveness: Forgiveness: Neighbour');
  await undo.click();
  await acceptConfirm(page, { title: 'Delete this transaction?' });
  await expect(toast(page, 'Transaction deleted.')).toBeVisible();
  await expect(bookingRow).toHaveCount(0);
  expect((await balances(page)).Neighbour).toBe(50_000);
  expect(await moneyState(page)).toEqual(before);

  await openAccounts(page);
  await page.getByRole('button', { name: 'Forgive: Neighbour', exact: true }).click();
  await expect(form).toBeVisible();
  await expect(amount).toHaveValue('500.00');
  await form.getByRole('button', { name: 'Forgive', exact: true }).click();
  await expect(form).toBeHidden();
  await expect(loanTable(page, 'Loans given')).toHaveCount(0);
  await expect(settledSummary(page)).toHaveText('Settled (1)');
  expect(await settledRows(page)).toEqual([['Neighbour', 'Given', `Forgiven ${dateText(today)}`]]);
  expect((await balances(page)).Neighbour).toBe(0);
  const full = await moneyState(page);
  expect(full.figures).toEqual(before.figures);
  expect(full.budget).toEqual(before.budget);
  expect(full.netWorth - before.netWorth).toBe(-50_000);
  expect(full.funds - before.funds).toBe(-50_000);
  expect(await invokeError(page, 'forgive_loan', { accountId: neighbour, amount: 100, date: today, today })).toBe('loan_settled');
});

test('LOAN-04 the account editor of a loan offers Archive when it is in use and Delete when it is not; an archived loan is a card under Show archived (BBB-049)', async ({ page }) => {
  await startWithAccount(page);
  const pko = await accountId(page, 'PKO');
  await createLoan(page, 'lent', 'Friend', 30_000, pko);
  await createLoan(page, 'lent', 'Neighbour', 10_000, null);
  await openAccounts(page);
  const editor = accountEditor(page);

  await page.getByRole('button', { name: 'Edit: Friend', exact: true }).click();
  await expect(editor).toBeVisible();
  await expect(editor.getByRole('button', { name: 'Archive', exact: true })).toBeVisible();
  await expect(editor.getByRole('button', { name: 'Delete', exact: true })).toHaveCount(0);
  await editor.getByRole('button', { name: 'Cancel', exact: true }).click();
  await expect(editor).toBeHidden();

  await page.getByRole('button', { name: 'Edit: Neighbour', exact: true }).click();
  await expect(editor).toBeVisible();
  await expect(editor.getByRole('button', { name: 'Archive', exact: true })).toHaveCount(0);
  await editor.getByRole('button', { name: 'Delete', exact: true }).click();
  await acceptConfirm(page, { title: 'Delete the account Neighbour?' });
  await expect(editor).toBeHidden();
  await expect(toast(page, 'Account Neighbour deleted.')).toBeVisible();
  expect((await accounts(page)).map((a) => a.name).sort()).toEqual(['Friend', 'PKO']);
  await expect.poll(() => tableRows(loanTable(page, 'Loans given'))).toEqual([['Friend', 'PLN 300', '–', '–']]);

  await page.getByRole('button', { name: 'Edit: Friend', exact: true }).click();
  await expect(editor).toBeVisible();
  await editor.getByRole('button', { name: 'Archive', exact: true }).click();
  await acceptConfirm(page, { title: 'Archive the account Friend?' });
  await expect(editor).toBeHidden();
  await expect(toast(page, 'Account Friend archived.')).toBeVisible();
  await expect(loansSection(page)).toHaveCount(0);
  expect((await balances(page)).Friend).toBe(30_000);
  await expect(page.locator('.card.account')).toHaveCount(1);

  await page.getByRole('button', { name: 'Show archived (1)', exact: true }).click();
  const archivedGroup = page.locator('section.group').filter({ has: page.getByRole('heading', { level: 2, name: 'Loans', exact: true }) });
  await expect(archivedGroup.locator('.card.account .top strong')).toHaveText(['Friend']);
  await archivedGroup.getByRole('button', { name: 'Restore', exact: true }).click();
  await expect(toast(page, 'Account Friend restored.')).toBeVisible();
  await expect(archivedGroup).toHaveCount(0);
  await expect.poll(() => tableRows(loanTable(page, 'Loans given'))).toEqual([['Friend', 'PLN 300', '–', '–']]);
});
