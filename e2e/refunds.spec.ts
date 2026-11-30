import { test, expect } from './fixtures';
import type { Page } from '@playwright/test';
import { acceptConfirm, fillTransaction, firstOfMonth, goTo, isoDate, kpi, quickAdd, startApp } from './helpers';

type Invoke = { __TAURI_INTERNALS__: { invoke: (cmd: string, args: unknown) => Promise<unknown> } };

async function invoke<T>(page: Page, command: string, args: Record<string, unknown> = {}): Promise<T> {
  return page.evaluate(({ command, args }) => (window as unknown as Invoke).__TAURI_INTERNALS__.invoke(command, args), { command, args }) as Promise<T>;
}

const today = isoDate(new Date());
const purchaseDate = `${firstOfMonth(1).slice(0, 7)}-10`;

async function createAccount(page: Page, name: string, currency: string, openingBalance: number) {
  await invoke(page, 'create_account', {
    input: { name, type: 'current', loan_direction: null, counterparty: null, due_date: null, currency, opening_balance: openingBalance, opening_date: '2020-01-01', notes: '' },
  });
}

async function balances(page: Page) {
  const accounts = await invoke<{ name: string; balance: number }[]>(page, 'list_accounts', { month: today.slice(0, 7) });
  return Object.fromEntries(accounts.map((a) => [a.name, a.balance]));
}

async function savedLines(page: Page, id: number) {
  const { lines } = await invoke<{ lines: { id: number; amount: number; refunded: number }[] }>(page, 'get_transaction', { id });
  return lines.map(({ id, amount, refunded }) => ({ id, amount, refunded }));
}

test('RFD-01 part of a split is refunded to a EUR account in a later month; line ids, editing, deleting the refund and Undo (BBB-101)', async ({ page }) => {
  const dialog = quickAdd(page);
  const save = dialog.getByRole('button', { name: 'Save', exact: true });
  const amount = dialog.getByRole('textbox', { name: /^Amount\s*PLN$/ });
  const period = page.getByRole('heading', { level: 1 }).getByRole('button');
  const purchase = page.locator('button.row:not(.refund)');
  const mark = purchase.locator('.refunded');
  const refundRow = page.locator('button.row.refund');
  const previousMonth = page.getByRole('button', { name: 'Previous month', exact: true });
  const nextMonth = page.getByRole('button', { name: 'Next month', exact: true });

  await startApp(page);
  await createAccount(page, 'PKO', 'PLN', 100_000);
  await createAccount(page, 'Revolut', 'EUR', 5_000);
  await invoke(page, 'set_rate', { currency: 'EUR', date: '2020-01-01', rate: 4.3 });
  await goTo(page, 'Transactions');
  await page.getByRole('navigation').getByRole('button', { name: /Add/ }).click();
  await fillTransaction(page, { amount: '100', category: 'Food', date: purchaseDate, description: 'Market' });
  await dialog.getByLabel('From account').selectOption({ label: 'PKO · PLN' });
  await dialog.getByRole('button', { name: 'Split into lines' }).click();
  await dialog.getByLabel('Line 1 amount').fill('60');
  await dialog.getByLabel('Line 2 category').selectOption({ label: 'Health' });
  await dialog.getByLabel('Line 2 amount').fill('40');
  await save.click();
  await expect(dialog).toBeHidden();
  await expect(kpi(page, 'Net worth')).toHaveText('PLN 1,115');

  await previousMonth.click();
  await expect(kpi(page, 'Expenses')).toHaveText('PLN 100');
  const purchaseMonth = (await period.textContent())!.trim();
  const [{ id }] = await invoke<{ id: number }[]>(page, 'list_transactions', { month: purchaseDate.slice(0, 7) });
  const [food, health] = await savedLines(page, id);
  expect([food.amount, health.amount]).toEqual([6_000, 4_000]);
  await purchase.click();
  await expect(dialog.getByRole('button', { name: 'Refund', exact: true })).toBeVisible();
  await expect(dialog.getByRole('button', { name: /^Refunded/ })).toHaveCount(0);
  await dialog.getByRole('button', { name: 'Refund', exact: true }).click();
  const form = page.getByRole('dialog', { name: 'Refund a purchase' });
  await expect(form.getByLabel('Refund date')).toHaveValue(today);
  const category = form.getByLabel('Category to refund', { exact: true });
  const account = form.getByLabel('Account 1', { exact: true });
  const refundAmount = form.getByLabel('Amount for account 1', { exact: true });
  const left = form.getByLabel('Left to refund', { exact: true });
  await expect(account.locator('option:checked')).toHaveText('PKO · PLN');
  await expect(refundAmount).toHaveValue('');
  await expect(left).toHaveValue('–');
  await expect(category.locator('option')).toHaveText(['Choose a category', /^Food · /, /^Health · /]);
  await category.selectOption({ index: 2 });
  await expect(refundAmount).toHaveValue('40.00');
  await expect(left).toHaveValue(/^PLN\s40\.00$/);
  await refundAmount.fill('25');
  await expect(form.getByLabel('Refund total', { exact: true })).toHaveValue(/^PLN\s25\.00$/);
  await account.selectOption({ label: 'Revolut · EUR' });
  await form.getByLabel('Received on account 1 (EUR)').fill('6');
  await form.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(page.getByRole('status').filter({ hasText: 'Refund saved.' })).toBeVisible();
  await expect(form).toHaveCount(0);
  await expect(dialog).toHaveCount(0);
  await expect(period).toHaveText(purchaseMonth);
  await expect(kpi(page, 'Expenses')).toHaveText('PLN 75');
  await expect(purchase.locator('.amt')).toContainText('PLN 100.00');
  await expect(mark).toHaveText('Refunded PLN 25.00 of PLN 100.00');

  await nextMonth.click();
  await expect(refundRow.locator('.what strong')).toHaveText('Refund: Market');
  await expect(refundRow.locator('.amt strong')).toHaveText('PLN 25.00');
  await expect(refundRow.locator('.amt small')).toHaveText('→ €6.00');
  await expect(purchase).toHaveCount(0);
  await expect(kpi(page, 'Income')).toHaveText('PLN 0');
  await expect(kpi(page, 'Expenses')).toHaveText('PLN 0');
  await expect(kpi(page, 'Net worth')).toHaveText('PLN 1,141');
  expect(await balances(page)).toEqual({ PKO: 90_000, Revolut: 5_600 });

  await previousMonth.click();
  await purchase.click();
  await dialog.getByLabel('Description').fill('Market hall');
  await dialog.getByLabel('Line 2 amount').fill('45');
  await amount.fill('105');
  await save.click();
  await expect(dialog).toBeHidden();
  await expect(kpi(page, 'Expenses')).toHaveText('PLN 80');
  await expect(mark).toHaveText('Refunded PLN 25.00 of PLN 105.00');
  const edited = [food, { id: health.id, amount: 4_500, refunded: 2_500 }];
  expect(await savedLines(page, id)).toEqual(edited);

  await purchase.click();
  await dialog.getByLabel('Line 2 amount').fill('20');
  await amount.fill('80');
  await save.click();
  await expect(dialog.getByRole('alert')).toHaveText("The amount of the line “Health” can't be lower than the refunded amount: PLN 25.00.");
  expect(await savedLines(page, id)).toEqual(edited);
  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();

  await purchase.click();
  await expect(dialog.getByLabel('Line 2 amount')).toHaveValue('45.00');
  await expect(dialog.getByRole('button', { name: 'Remove line 2', exact: true })).toBeDisabled();
  await dialog.getByRole('button', { name: 'Remove line 1', exact: true }).click();
  await amount.fill('45');
  await save.click();
  await expect(dialog).toBeHidden();
  await expect(kpi(page, 'Expenses')).toHaveText('PLN 20');
  await expect(purchase.locator('.what')).toContainText('Health');
  await expect(mark).toHaveText('Refunded PLN 25.00 of PLN 45.00');
  const kept = [{ id: health.id, amount: 4_500, refunded: 2_500 }];
  expect(await savedLines(page, id)).toEqual(kept);

  await nextMonth.click();
  await expect(kpi(page, 'Net worth')).toHaveText('PLN 1,196');
  await refundRow.click();
  const details = page.getByRole('dialog', { name: 'Refund details' });
  await expect(details.getByLabel('Refund total', { exact: true })).toHaveValue(/^PLN\s25\.00$/);
  await details.getByRole('button', { name: 'Delete refund' }).click();
  await acceptConfirm(page, { title: 'Delete this refund?', message: /^The expense goes back up by PLN\s25\.00 /, button: 'Delete refund' });
  const deleted = page.getByRole('status').filter({ hasText: 'Refund deleted.' });
  await expect(refundRow).toHaveCount(0);
  await expect(kpi(page, 'Net worth')).toHaveText('PLN 1,170');
  expect(await balances(page)).toEqual({ PKO: 95_500, Revolut: 5_000 });
  await previousMonth.click();
  await expect(kpi(page, 'Expenses')).toHaveText('PLN 45');
  await expect(mark).toHaveCount(0);

  await deleted.getByRole('button', { name: 'Undo', exact: true }).click();
  await expect(kpi(page, 'Expenses')).toHaveText('PLN 20');
  await expect(mark).toHaveText('Refunded PLN 25.00 of PLN 45.00');
  expect(await savedLines(page, id)).toEqual(kept);
  await nextMonth.click();
  await expect(refundRow.locator('.what strong')).toHaveText('Refund: Market hall');
  await expect(kpi(page, 'Income')).toHaveText('PLN 0');
  await expect(kpi(page, 'Net worth')).toHaveText('PLN 1,196');
  expect(await balances(page)).toEqual({ PKO: 95_500, Revolut: 5_600 });
});
