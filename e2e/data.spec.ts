import { readdirSync, readFileSync } from 'node:fs';
import { test, expect } from './fixtures';
import { addTransaction, createAccount, goTo, kpi, quickAdd, startApp, startWithAccount } from './helpers';

test('CAT-07 merge moves transactions and archives the source', async ({ page }) => {
  await startWithAccount(page);
  await addTransaction(page, { amount: '10', category: 'Gifts', description: 'Flowers' });
  await goTo(page, 'Settings');
  page.once('dialog', (d) => d.accept());
  await page.getByLabel('Merge into… Gifts').selectOption({ label: 'Other' });
  await expect(page.locator('.cat.archived', { hasText: 'Gifts' })).toBeVisible();
  await goTo(page, 'Month');
  await expect(page.getByRole('button', { name: /Flowers/ })).toContainText('Other');
});

test('CAT-06 deleting a category with only a budget plan (TST-006)', async ({ page }) => {
  await startWithAccount(page);
  await goTo(page, 'Budget');
  await page.getByLabel('Plan: Gifts').fill('100');
  await page.getByLabel('Plan: Gifts').press('Tab');
  await goTo(page, 'Settings');
  await page.getByRole('button', { name: 'Delete: Gifts' }).click();
  await expect(page.getByRole('alert')).toHaveCount(0);
});

test('BUD-03 copy from previous month asks before overwriting (TST-008)', async ({ page }) => {
  await startWithAccount(page);
  await goTo(page, 'Budget');
  await page.getByLabel('Plan: Food').fill('500');
  await page.getByLabel('Plan: Food').press('Tab');
  let asked = false;
  page.once('dialog', (d) => {
    asked = true;
    d.dismiss();
  });
  await page.getByRole('button', { name: 'Copy plan from previous month' }).click();
  await expect(page.getByLabel('Plan: Food')).toHaveValue('500.00');
  expect(asked).toBe(true);
});

test('ACC-06 changing a rate does not change history', async ({ page }) => {
  await startApp(page);
  await createAccount(page, { name: 'Revolut', currency: 'EUR' });
  await page.getByLabel('EUR rate: PLN per 1 EUR').fill('4');
  await page.locator('.rate-row').getByRole('button', { name: 'Save' }).click();
  await addTransaction(page, { amount: '10', category: 'Food', description: 'Cafe' });
  await expect(kpi(page, 'Expenses')).toContainText('40');
  await page.getByLabel('EUR rate: PLN per 1 EUR').fill('5');
  await page.locator('.rate-row').getByRole('button', { name: 'Save' }).click();
  await goTo(page, 'Month');
  await expect(kpi(page, 'Expenses')).toContainText('40');
});

test('DAT-05 editing only the description keeps the stored rate (TST-005)', async ({ page }) => {
  await startApp(page);
  await createAccount(page, { name: 'Revolut', currency: 'EUR' });
  await page.getByLabel('EUR rate: PLN per 1 EUR').fill('4');
  await page.locator('.rate-row').getByRole('button', { name: 'Save' }).click();
  await addTransaction(page, { amount: '10', category: 'Food', description: 'Cafe' });
  await page.getByLabel('EUR rate: PLN per 1 EUR').fill('5');
  await page.locator('.rate-row').getByRole('button', { name: 'Save' }).click();
  await goTo(page, 'Month');
  await page.getByRole('button', { name: /Cafe/ }).click();
  await quickAdd(page).getByLabel('Description').fill('Cafe Nero');
  await quickAdd(page).getByRole('button', { name: 'Save', exact: true }).click();
  await expect(quickAdd(page)).toBeHidden();
  await expect(kpi(page, 'Expenses')).toContainText('40');
});

test('BAK-01 BAK-03 BAK-04 daily backup, manual backup and restore', async ({ app }) => {
  await startWithAccount(app.page);
  await app.restart();
  const page = app.page;
  await goTo(page, 'Settings');
  await expect(page.locator('.backup')).toHaveCount(1);
  await app.restart();
  await goTo(app.page, 'Settings');
  await expect(app.page.locator('.backup')).toHaveCount(1);
  await addTransaction(app.page, { amount: '77', category: 'Food', description: 'After backup' });
  app.page.once('dialog', (d) => d.accept());
  await app.page.locator('.backup').last().getByRole('button', { name: 'Restore' }).click();
  await expect(app.page.getByText(/restored/)).toBeVisible();
  await expect(app.page.locator('.backup', { hasText: 'before-restore' })).toHaveCount(1);
  await goTo(app.page, 'Month');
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
  const folder = app.file('Bad Boy Budget', 'export');
  const file = readdirSync(folder).find((name) => name.endsWith('.csv'))!;
  const text = readFileSync(`${folder}/${file}`, 'utf-8');
  expect(text.charCodeAt(0)).toBe(0xfeff);
  const lines = text.slice(1).trim().split('\r\n');
  expect(lines[0]).toBe('Date,Kind,Description,Account,Target account,Category,Amount,Currency,Target amount,Target currency,Amount in base currency');
  expect(lines.filter((l) => l.includes('"Shop; ""big"""'))).toHaveLength(2);
  expect(lines.some((l) => l.includes(',Food,-60.00,PLN,'))).toBe(true);
  expect(lines.some((l) => l.includes(',Bills,-40.00,PLN,'))).toBe(true);
  expect(lines.some((l) => l.includes(',Salary,1000.00,PLN,'))).toBe(true);
});
