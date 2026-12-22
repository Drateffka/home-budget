import { readdirSync, readFileSync } from 'node:fs';
import { test, expect } from './fixtures';
import type { Page } from '@playwright/test';
import { acceptConfirm, addTransaction, cancelConfirm, confirmation, enableBudget, firstOfMonth, goTo, openFinanceSection, openFinanceSettings, openProfileAfterRestart, profileFolder, quickAdd, startWithAccount } from './helpers';

async function setPlan(page: Page, category: string, value: string) {
  const field = page.getByLabel(`Plan: ${category}`, { exact: true });
  await field.fill(value);
  await field.press('Tab');
  await expect(field).toHaveValue(value === '' ? '' : `${value}.00`);
}

async function previousMonth(page: Page) {
  const title = await page.getByRole('heading', { level: 1 }).innerText();
  await page.getByRole('button', { name: 'Previous month', exact: true }).click();
  await expect(page.getByRole('heading', { level: 1 })).not.toHaveText(title);
}

async function nextMonth(page: Page) {
  const title = await page.getByRole('heading', { level: 1 }).innerText();
  await page.getByRole('button', { name: 'Next month', exact: true }).click();
  await expect(page.getByRole('heading', { level: 1 })).not.toHaveText(title);
}

const copyConfirm = { title: /^Overwrite the plan for .+\?$/, message: /^It will be replaced with the plan from .+\.$/, button: 'Overwrite' };
const averagesConfirm = { title: /^Overwrite the plan for .+\?$/, message: 'It will be replaced with values from the averages.', button: 'Overwrite' };
const restoreConfirm = { title: /^Restore the backup .+\?$/, message: 'Current data will be saved as a separate backup first.', button: 'Restore' };

test('CAT-07 merge moves transactions and archives the source; a category with only a plan offers archive and merge, not delete', async ({ page }) => {
  await startWithAccount(page);
  await enableBudget(page);
  await addTransaction(page, { amount: '10', category: 'Gifts', description: 'Flowers' });
  await goTo(page, 'Budget');
  await setPlan(page, 'Food', '100');
  await openFinanceSettings(page);
  await openFinanceSection(page, 'General categories');
  const food = page.locator('.cat', { has: page.locator('.name', { hasText: /^Food$/ }) });
  await expect(food.locator('.usage')).toHaveText('0 lines · plan');
  await expect(page.getByRole('button', { name: 'Delete: Food', exact: true })).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Archive: Food', exact: true })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Merge into…: Food', exact: true })).toBeVisible();

  await page.getByRole('button', { name: 'Merge into…: Gifts', exact: true }).click();
  await page.getByRole('combobox', { name: 'Merge into…: Gifts', exact: true }).selectOption({ label: 'Other' });
  await acceptConfirm(page, { title: 'Merge Gifts into Other?', message: 'Its transactions move to Other and Gifts is archived.', button: 'Merge' });
  await expect(page.locator('.cat.archived', { hasText: 'Gifts' })).toBeVisible();

  await page.getByRole('button', { name: 'Archive: Food', exact: true }).click();
  await expect(page.locator('.cat.archived', { hasText: 'Food' })).toBeVisible();
  await expect(page.getByRole('alert')).toHaveCount(0);
  await goTo(page, 'Transactions');
  await expect(page.getByRole('button', { name: /Flowers/ })).toContainText('Other');
});

test('BUD-03b set from averages and copy from the previous month ask before replacing a plan; copy replaces, it does not merge (BBB-014)', async ({ page }) => {
  await startWithAccount(page);
  await enableBudget(page);
  await addTransaction(page, { amount: '300', category: 'Food', description: 'Groceries', date: firstOfMonth(1) });
  await goTo(page, 'Budget');
  await previousMonth(page);
  await setPlan(page, 'Food', '300');
  await nextMonth(page);
  const food = page.getByLabel('Plan: Food', { exact: true });
  await expect(food).toHaveValue('');
  await page.getByRole('button', { name: 'Set from averages' }).click();
  await expect(food).not.toHaveValue('');
  await expect(confirmation(page)).toHaveCount(0);
  const average = await food.inputValue();
  await setPlan(page, 'Food', '999');
  await page.getByRole('button', { name: 'Set from averages' }).click();
  await cancelConfirm(page, averagesConfirm);
  await expect(food).toHaveValue('999.00');
  await page.getByRole('button', { name: 'Set from averages' }).click();
  await acceptConfirm(page, averagesConfirm);
  await expect(food).toHaveValue(average);

  await setPlan(page, 'Food', '500');
  await setPlan(page, 'Gifts', '100');
  const copied = page.getByRole('status').filter({ hasText: /Plan copied from the previous month/ });
  await page.getByRole('button', { name: 'Copy plan from previous month' }).click();
  await cancelConfirm(page, copyConfirm);
  await expect(food).toHaveValue('500.00');
  await expect(copied).toHaveCount(0);
  await page.getByRole('button', { name: 'Copy plan from previous month' }).click();
  await acceptConfirm(page, copyConfirm);
  await expect(food).toHaveValue('300.00');
  await expect(page.getByLabel('Plan: Gifts', { exact: true })).toHaveValue('');
  await expect(copied).toBeVisible();

  await nextMonth(page);
  await expect(food).toHaveValue('');
  await page.getByRole('button', { name: 'Copy plan from previous month' }).click();
  await expect(confirmation(page)).toHaveCount(0);
  await expect(food).toHaveValue('300.00');
});

test('BAK-01 BAK-03 BAK-04 daily backup, manual backup and restore', async ({ app }) => {
  await startWithAccount(app.page);
  await app.restart();
  await openProfileAfterRestart(app);
  const page = app.page;
  await goTo(page, 'Settings');
  await expect(page.locator('.backup')).toHaveCount(1);
  await app.restart();
  await openProfileAfterRestart(app);
  await goTo(app.page, 'Settings');
  await expect(app.page.locator('.backup')).toHaveCount(1);
  await addTransaction(app.page, { amount: '77', category: 'Food', description: 'After backup' });
  await app.page.locator('.backup').last().getByRole('button', { name: 'Restore' }).click();
  await acceptConfirm(app.page, restoreConfirm);
  await expect(app.page.getByText(/restored/)).toBeVisible();
  await expect(app.page.locator('.backup', { hasText: 'before-restore' })).toHaveCount(1);
  await goTo(app.page, 'Transactions');
  await expect(app.page.getByRole('button', { name: /After backup/ })).toHaveCount(0);
  await goTo(app.page, 'Settings');
  await app.page.getByRole('button', { name: 'Back up now' }).click();
  await expect(app.page.getByText(/Backup saved/)).toBeVisible();
  await expect(app.page.locator('.backup')).toHaveCount(3);
});

test('EXP-01 EXP-04 EXP-06 CSV export in English', async ({ app }) => {
  await startWithAccount(app.page);
  const page = app.page;
  await page.getByRole('navigation').getByRole('button', { name: /Add/ }).click();
  const dialog = quickAdd(page);
  await dialog.getByLabel('Amount').fill('100');
  await dialog.getByRole('button', { name: 'Food', exact: true }).click();
  await dialog.getByLabel('Description').fill('Shop; "big"');
  await dialog.getByRole('button', { name: 'Split into lines' }).click();
  await dialog.getByLabel('Line 1 amount').fill('60');
  await dialog.getByLabel('Line 2 category').selectOption({ label: 'Bills' });
  await dialog.getByLabel('Line 2 amount').fill('40');
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog).toBeHidden();
  await addTransaction(page, { kind: 'Income', amount: '1000', category: 'Salary', description: 'Pay' });
  await goTo(page, 'Settings');
  await page.getByRole('button', { name: 'Export to CSV', exact: true }).click();
  await expect(page.getByText(/File saved/)).toBeVisible();
  const folder = profileFolder(app, 'export');
  const file = readdirSync(folder).find((name) => name.endsWith('.csv'))!;
  const text = readFileSync(`${folder}/${file}`, 'utf-8');
  expect(text.charCodeAt(0)).toBe(0xfeff);
  const lines = text.slice(1).trim().split('\r\n');
  expect(lines[0]).toBe('Date,Kind,Description,Account,Target account,Category,Trip,Amount,Currency,Target amount,Target currency,Amount in base currency,Refunded,Amount after refunds in base currency');
  expect(lines.filter((l) => l.includes('"Shop; ""big"""'))).toHaveLength(2);
  expect(lines.some((l) => l.includes(',Food,,-60.00,PLN,'))).toBe(true);
  expect(lines.some((l) => l.includes(',Bills,,-40.00,PLN,'))).toBe(true);
  expect(lines.some((l) => l.includes(',Salary,,1000.00,PLN,'))).toBe(true);
});
