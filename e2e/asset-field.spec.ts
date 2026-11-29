import { DatabaseSync } from 'node:sqlite';
import { test, expect, type App } from './fixtures';
import { fillTransaction, goTo, isoDate, lastProfile, quickAdd, startApp, startWithAccount, type TransactionData } from './helpers';
import type { Locator, Page } from '@playwright/test';

type Language = 'en' | 'pl';

const texts = {
  en: {
    field: /^Property/,
    line: (n: number) => `Line ${n} property`,
    none: 'No property',
    archived: (name: string) => `${name} (handed over)`,
    settings: 'Settings',
    toggle: /^Properties/,
    month: 'Month',
    add: /Add/,
    save: 'Save',
    archivedError: 'This property was sold or handed over. Choose another one, or undo the sale or hand-over in Properties.',
  },
  pl: {
    field: /^Nieruchomość(?! pozycji)/,
    line: (n: number) => `Nieruchomość pozycji ${n}`,
    none: 'Bez nieruchomości',
    archived: (name: string) => `${name} (przekazana)`,
    settings: 'Ustawienia',
    toggle: /^Nieruchomości/,
    month: 'Miesiąc',
    add: /Dodaj/,
    save: 'Zapisz',
    archivedError: 'Ta nieruchomość została sprzedana lub przekazana. Wybierz inną albo cofnij sprzedaż lub przekazanie w Nieruchomościach.',
  },
};

type Invoke = { __TAURI_INTERNALS__: { invoke: (cmd: string, args: unknown) => Promise<unknown> } };

async function invoke<T>(page: Page, command: string, args: Record<string, unknown> = {}): Promise<T> {
  return page.evaluate(({ command, args }) => (window as unknown as Invoke).__TAURI_INTERNALS__.invoke(command, args), { command, args }) as Promise<T>;
}

async function invokeResult(page: Page, command: string, args: Record<string, unknown>) {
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

async function createProperty(page: Page, name: string, kind: 'real_estate' | 'other' | 'vehicle' = 'real_estate') {
  return invoke<number>(page, 'create_asset', {
    input: { kind, role: kind === 'vehicle' ? 'vehicle' : 'rental', name, purchase_date: null, purchase_price: null, currency: 'PLN', notes: '' },
  });
}

async function archiveProperty(page: Page, id: number) {
  const today = isoDate(new Date());
  await invoke(page, 'dispose_property', { id, input: { disposal: 'handed_over', date: today, price: null, account_id: null, note: '' }, today });
}

async function setModule(page: Page, on: boolean, language: Language = 'en') {
  await goTo(page, texts[language].settings);
  const toggle = page.getByRole('checkbox', { name: texts[language].toggle });
  if (on) await toggle.check();
  else await toggle.uncheck();
  await expect(toggle).toBeChecked({ checked: on });
}

function propertySelect(scope: Locator, language: Language = 'en') {
  return scope.getByRole('combobox', { name: texts[language].field });
}

function lineSelect(scope: Locator, n: number, language: Language = 'en') {
  return scope.getByRole('combobox', { name: texts[language].line(n), exact: true });
}

function selected(select: Locator) {
  return select.locator('option:checked');
}

async function openQuickAdd(page: Page, language: Language = 'en') {
  await page.getByRole('navigation').getByRole('button', { name: texts[language].add }).click();
  const dialog = quickAdd(page).or(page.getByRole('dialog', { name: /Nowa transakcja|Edytuj transakcję/ }));
  await expect(dialog).toBeVisible();
  return dialog;
}

async function openMonth(page: Page, language: Language = 'en') {
  await goTo(page, texts[language].month);
}

function monthRow(page: Page, description: string) {
  return page.locator('button.row').filter({ has: page.locator('.what strong', { hasText: new RegExp(`^${description}$`) }) });
}

function rowMeta(page: Page, description: string) {
  return monthRow(page, description).locator('.what small');
}

async function expectMeta(page: Page, description: string, text: string) {
  await expect(rowMeta(page, description)).toHaveText(text);
}

async function openEdit(page: Page, description: string) {
  await monthRow(page, description).click();
  const dialog = page.getByRole('dialog', { name: /Edit transaction|Edytuj transakcję/ });
  await expect(dialog).toBeVisible();
  return dialog;
}

async function closeDialog(page: Page) {
  const dialog = page.getByRole('dialog', { name: /^(New transaction|Edit transaction|Nowa transakcja|Edytuj transakcję)$/ });
  await dialog.getByRole('button', { name: /^(Close|Zamknij)$/ }).click();
  await expect(dialog).toBeHidden();
}

async function closeWithEscape(page: Page) {
  const dialog = page.getByRole('dialog', { name: /^(New transaction|Edit transaction|Nowa transakcja|Edytuj transakcję)$/ });
  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();
}

async function saveAndClose(dialog: Locator, language: Language = 'en') {
  await dialog.getByRole('button', { name: texts[language].save, exact: true }).click();
  await expect(dialog).toBeHidden();
}

async function addWithProperty(page: Page, tx: TransactionData, property?: string) {
  const dialog = await openQuickAdd(page);
  await fillTransaction(page, tx);
  if (property) await propertySelect(dialog).selectOption({ label: property });
  await saveAndClose(dialog);
}

async function pickSuggestion(dialog: Locator, typed: string, description: string) {
  await dialog.getByLabel('Description').fill(typed);
  const suggestion = dialog.locator('.suggestions').getByRole('button', { name: description, exact: true });
  await expect(suggestion).toBeVisible();
  await suggestion.click();
  await expect(dialog.getByLabel('Description')).toHaveValue(description);
}

async function startWithModule(page: Page) {
  await startWithAccount(page);
  await setModule(page, true);
}

function storedProperties(app: App, description: string) {
  const db = new DatabaseSync(app.file('profiles', lastProfile(app).id, 'budget.db'));
  try {
    const rows = db
      .prepare(
        `SELECT a.name AS name FROM transaction_lines l JOIN transactions t ON t.id = l.transaction_id
         LEFT JOIN assets a ON a.id = l.asset_id WHERE t.description = ? ORDER BY t.id, l.id`,
      )
      .all(description) as { name: string | null }[];
    return rows.map((r) => r.name);
  } finally {
    db.close();
  }
}

async function ids(page: Page) {
  const accounts = await invoke<{ id: number; name: string }[]>(page, 'list_accounts', { month: isoDate(new Date()).slice(0, 7) });
  const categories = await invoke<{ id: number; name: string; kind: string }[]>(page, 'list_categories');
  return {
    account: accounts.find((a) => a.name === 'PKO')!.id,
    bills: categories.find((c) => c.name === 'Bills' && c.kind === 'expense')!.id,
    food: categories.find((c) => c.name === 'Food' && c.kind === 'expense')!.id,
  };
}

function expenseInput(account: number, description: string, lines: { amount: number; category_id: number; asset_id: number | null }[]) {
  return {
    kind: 'expense',
    date: isoDate(new Date()),
    description,
    account_id: account,
    to_account_id: null,
    amount: lines.reduce((sum, l) => sum + l.amount, 0),
    amount_to: null,
    lines,
  };
}

async function expectInViewport(page: Page, locator: Locator) {
  const viewport = await page.evaluate(() => ({ width: window.innerWidth, height: window.innerHeight }));
  const box = (await locator.boundingBox())!;
  expect(box.x).toBeGreaterThanOrEqual(0);
  expect(box.y).toBeGreaterThanOrEqual(0);
  expect(box.x + box.width).toBeLessThanOrEqual(viewport.width);
  expect(box.y + box.height).toBeLessThanOrEqual(viewport.height);
}

async function expectUncovered(locator: Locator) {
  const onTop = await locator.evaluate((element) => {
    const box = element.getBoundingClientRect();
    const hit = document.elementFromPoint(box.left + box.width / 2, box.top + box.height / 2);
    return hit !== null && (hit === element || element.contains(hit));
  });
  expect(onTop).toBe(true);
}

async function expectHeaderAndSaveVisible(page: Page) {
  const dialog = quickAdd(page);
  const title = dialog.getByRole('heading', { name: 'New transaction' });
  const save = dialog.getByRole('button', { name: 'Save', exact: true });
  await expectInViewport(page, dialog);
  await expectInViewport(page, title);
  await expectInViewport(page, save);
  await expectUncovered(title);
  await expectUncovered(save);
  expect(await dialog.evaluate((element) => element.scrollHeight > element.clientHeight + 1)).toBe(false);
}

async function expectInsideHorizontally(container: Locator, locator: Locator) {
  const outer = (await container.boundingBox())!;
  const inner = (await locator.boundingBox())!;
  expect(inner.x).toBeGreaterThanOrEqual(outer.x - 0.5);
  expect(inner.x + inner.width).toBeLessThanOrEqual(outer.x + outer.width + 0.5);
}

test('PASSET-01 the property field is shown only with the module on and an active real estate or other property', async ({ page }) => {
  await startWithAccount(page);
  await createProperty(page, 'Flat');

  let dialog = await openQuickAdd(page);
  await expect(dialog.getByLabel('Amount')).toBeVisible();
  await expect(propertySelect(dialog)).toHaveCount(0);
  await dialog.getByRole('tab', { name: 'Income' }).click();
  await expect(propertySelect(dialog)).toHaveCount(0);
  await closeDialog(page);

  await setModule(page, true);
  const flat = (await invoke<{ id: number; name: string }[]>(page, 'list_assets', { includeArchived: true })).find((a) => a.name === 'Flat')!.id;
  await archiveProperty(page, flat);
  dialog = await openQuickAdd(page);
  await expect(dialog.getByLabel('Amount')).toBeVisible();
  await expect(dialog.getByRole('button', { name: 'Food', exact: true })).toBeVisible();
  await expect(propertySelect(dialog)).toHaveCount(0);
  await closeDialog(page);

  await createProperty(page, 'Car', 'vehicle');
  dialog = await openQuickAdd(page);
  await expect(dialog.getByRole('button', { name: 'Food', exact: true })).toBeVisible();
  await expect(propertySelect(dialog)).toHaveCount(0);
  await dialog.getByRole('tab', { name: 'Income' }).click();
  await expect(dialog.getByRole('button', { name: 'Salary', exact: true })).toBeVisible();
  await expect(propertySelect(dialog)).toHaveCount(0);
  await closeDialog(page);

  await createProperty(page, 'Plot', 'other');
  dialog = await openQuickAdd(page);
  const select = propertySelect(dialog);
  await expect(select).toBeVisible();
  await expect(selected(select)).toHaveText('No property');
  await expect(select.locator('option')).toHaveText(['No property', 'Plot']);
  const chips = (await dialog.locator('.chips').boundingBox())!;
  const field = (await select.boundingBox())!;
  const account = (await dialog.getByLabel('From account').boundingBox())!;
  expect(field.y).toBeGreaterThanOrEqual(chips.y + chips.height - 1);
  expect(field.y + field.height).toBeLessThanOrEqual(account.y + 1);
  await dialog.getByRole('tab', { name: 'Income' }).click();
  await expect(propertySelect(dialog)).toBeVisible();
  await expect(selected(propertySelect(dialog))).toHaveText('No property');
  await closeDialog(page);

  await createProperty(page, 'Apartment');
  await createProperty(page, 'House');
  dialog = await openQuickAdd(page);
  await expect(propertySelect(dialog).locator('option')).toHaveText(['No property', 'Apartment', 'House', 'Plot']);
  await closeDialog(page);

  await setModule(page, false);
  dialog = await openQuickAdd(page);
  await expect(dialog.getByRole('button', { name: 'Food', exact: true })).toBeVisible();
  await expect(propertySelect(dialog)).toHaveCount(0);
});

test('PASSET-02 transfers have no property field', async ({ page }) => {
  await startWithModule(page);
  await createProperty(page, 'Flat');
  const dialog = await openQuickAdd(page);
  await expect(propertySelect(dialog)).toBeVisible();
  await dialog.getByRole('tab', { name: 'Transfer' }).click();
  await expect(dialog.getByLabel('To account')).toBeVisible();
  await expect(propertySelect(dialog)).toHaveCount(0);
  await expect(dialog.getByRole('combobox', { name: /property/i })).toHaveCount(0);
  await dialog.getByRole('tab', { name: 'Expense' }).click();
  await expect(propertySelect(dialog)).toBeVisible();
});

test('PASSET-03 a saved property shows in the Month row and is stored', async ({ app }) => {
  const page = app.page;
  await startWithModule(page);
  await createProperty(page, 'Flat');
  await createProperty(page, 'House');
  await addWithProperty(page, { amount: '120', category: 'Bills', description: 'Electricity' }, 'Flat');
  await addWithProperty(page, { kind: 'Income', amount: '2500', category: 'Salary', description: 'Rent income' }, 'House');
  await addWithProperty(page, { amount: '15', category: 'Food', description: 'Bread' });

  await openMonth(page);
  await expectMeta(page, 'Electricity', 'Bills · Flat');
  await expectMeta(page, 'Rent income', 'Salary · House');
  await expectMeta(page, 'Bread', 'Food');

  await app.close();
  expect(storedProperties(app, 'Electricity')).toEqual(['Flat']);
  expect(storedProperties(app, 'Rent income')).toEqual(['House']);
  expect(storedProperties(app, 'Bread')).toEqual([null]);
});

test('PASSET-04 editing keeps the property and can change or clear it', async ({ page }) => {
  await startWithModule(page);
  await createProperty(page, 'Flat');
  await createProperty(page, 'House');
  await addWithProperty(page, { amount: '120', category: 'Bills', description: 'Electricity' }, 'Flat');
  await openMonth(page);

  let dialog = await openEdit(page, 'Electricity');
  await expect(selected(propertySelect(dialog))).toHaveText('Flat');
  await dialog.getByLabel('Description').fill('Electricity May');
  await saveAndClose(dialog);
  await expectMeta(page, 'Electricity May', 'Bills · Flat');

  dialog = await openEdit(page, 'Electricity May');
  await expect(selected(propertySelect(dialog))).toHaveText('Flat');
  await propertySelect(dialog).selectOption({ label: 'House' });
  await saveAndClose(dialog);
  await expectMeta(page, 'Electricity May', 'Bills · House');

  dialog = await openEdit(page, 'Electricity May');
  await expect(selected(propertySelect(dialog))).toHaveText('House');
  await propertySelect(dialog).selectOption({ label: 'No property' });
  await saveAndClose(dialog);
  await expectMeta(page, 'Electricity May', 'Bills');
});

test('PASSET-05 split lines have their own property; line 1 takes the single one and leaving split keeps it', async ({ page }) => {
  await startWithModule(page);
  await createProperty(page, 'Flat');
  await createProperty(page, 'House');

  let dialog = await openQuickAdd(page);
  await fillTransaction(page, { amount: '100', category: 'Bills', description: 'Insurance' });
  await propertySelect(dialog).selectOption({ label: 'Flat' });
  await dialog.getByRole('button', { name: 'Split into lines' }).click();
  await expect(propertySelect(dialog)).toHaveCount(0);
  await expect(selected(lineSelect(dialog, 1))).toHaveText('Flat');
  await expect(selected(lineSelect(dialog, 2))).toHaveText('No property');
  await expect(lineSelect(dialog, 2).locator('option')).toHaveText(['No property', 'Flat', 'House']);
  await dialog.getByLabel('Line 1 amount').fill('50');
  await dialog.getByLabel('Line 2 category').selectOption({ label: 'Bills' });
  await lineSelect(dialog, 2).selectOption({ label: 'House' });
  await dialog.getByLabel('Line 2 amount').fill('30');
  await dialog.getByRole('button', { name: /Add line/ }).click();
  await expect(selected(lineSelect(dialog, 3))).toHaveText('No property');
  await expect(dialog.getByLabel('Line 3 amount')).toHaveValue('20.00');
  await dialog.getByLabel('Line 3 category').selectOption({ label: 'Food' });
  await saveAndClose(dialog);

  await openMonth(page);
  await expectMeta(page, 'Insurance', '3 lines · Flat, House');

  dialog = await openEdit(page, 'Insurance');
  await expect(selected(lineSelect(dialog, 1))).toHaveText('Flat');
  await expect(selected(lineSelect(dialog, 2))).toHaveText('House');
  await expect(selected(lineSelect(dialog, 3))).toHaveText('No property');
  await dialog.getByRole('button', { name: 'Remove line 3' }).click();
  await dialog.getByLabel('Line 2 amount').fill('50');
  await lineSelect(dialog, 2).selectOption({ label: 'No property' });
  await saveAndClose(dialog);
  await expectMeta(page, 'Insurance', '2 lines · Flat');

  dialog = await openQuickAdd(page);
  await fillTransaction(page, { amount: '80', category: 'Bills' });
  await dialog.getByRole('button', { name: 'Split into lines' }).click();
  await expect(selected(lineSelect(dialog, 1))).toHaveText('No property');
  await lineSelect(dialog, 1).selectOption({ label: 'House' });
  await lineSelect(dialog, 2).selectOption({ label: 'Flat' });
  await dialog.getByRole('button', { name: 'Single category' }).click();
  await expect(lineSelect(dialog, 1)).toHaveCount(0);
  await expect(selected(propertySelect(dialog))).toHaveText('House');
});

test('PASSET-06 picking a description suggestion fills the property of the last transaction with that description', async ({ page }) => {
  await startWithModule(page);
  await createProperty(page, 'Flat');
  await createProperty(page, 'House');
  await addWithProperty(page, { amount: '90', category: 'Bills', description: 'Water bill' }, 'Flat');
  await addWithProperty(page, { amount: '95', category: 'Bills', description: 'Water bill' }, 'House');
  await addWithProperty(page, { amount: '60', category: 'Bills', description: 'Gas bill' }, 'Flat');
  await addWithProperty(page, { amount: '15', category: 'Food', description: 'Bread' });

  let dialog = await openQuickAdd(page);
  await dialog.getByLabel('Description').fill('Water bill');
  await page.waitForTimeout(500);
  await expect(dialog.locator('.suggestions')).toHaveCount(0);
  await expect(selected(propertySelect(dialog))).toHaveText('No property');
  await expect(dialog.getByRole('button', { name: 'Bills', exact: true })).toHaveAttribute('aria-pressed', 'false');
  await closeDialog(page);

  dialog = await openQuickAdd(page);
  await pickSuggestion(dialog, 'Wat', 'Water bill');
  await expect(dialog.getByRole('button', { name: 'Bills', exact: true })).toHaveAttribute('aria-pressed', 'true');
  await expect(selected(propertySelect(dialog))).toHaveText('House');

  await pickSuggestion(dialog, 'Ga', 'Gas bill');
  await expect(selected(propertySelect(dialog))).toHaveText('Flat');

  await pickSuggestion(dialog, 'Br', 'Bread');
  await expect(dialog.getByRole('button', { name: 'Food', exact: true })).toHaveAttribute('aria-pressed', 'true');
  await expect(selected(propertySelect(dialog))).toHaveText('No property');

  await pickSuggestion(dialog, 'Wat', 'Water bill');
  await expect(selected(propertySelect(dialog))).toHaveText('House');
  await saveAndClose(dialog);
  await openMonth(page);
  await expect(rowMeta(page, 'Water bill')).toHaveCount(3);
  await expect(rowMeta(page, 'Water bill').first()).toHaveText('Bills · House');
});

test('PASSET-07 a suggestion never overwrites the user choice or the property of an edited transaction', async ({ page }) => {
  await startWithModule(page);
  await createProperty(page, 'Flat');
  await createProperty(page, 'House');
  await addWithProperty(page, { amount: '90', category: 'Bills', description: 'Water bill' }, 'House');
  await addWithProperty(page, { amount: '40', category: 'Bills', description: 'Internet' }, 'Flat');
  await addWithProperty(page, { amount: '30', category: 'Food', description: 'Lunch' });

  let dialog = await openQuickAdd(page);
  await propertySelect(dialog).selectOption({ label: 'Flat' });
  await pickSuggestion(dialog, 'Wat', 'Water bill');
  await expect(dialog.getByRole('button', { name: 'Bills', exact: true })).toHaveAttribute('aria-pressed', 'true');
  await expect(selected(propertySelect(dialog))).toHaveText('Flat');
  await expect(dialog.getByLabel('Description')).toBeFocused();
  await closeWithEscape(page);

  dialog = await openQuickAdd(page);
  await propertySelect(dialog).selectOption({ label: 'House' });
  await propertySelect(dialog).selectOption({ label: 'No property' });
  await pickSuggestion(dialog, 'Wat', 'Water bill');
  await expect(selected(propertySelect(dialog))).toHaveText('No property');

  await dialog.getByLabel('Description').fill('Water other');
  await page.keyboard.press('Control+Enter');
  await expect(dialog.getByLabel('Amount')).toHaveValue('');
  await expect(selected(propertySelect(dialog))).toHaveText('No property');
  await pickSuggestion(dialog, 'Wat', 'Water bill');
  await expect(selected(propertySelect(dialog))).toHaveText('House');
  await closeDialog(page);

  await openMonth(page);
  dialog = await openEdit(page, 'Internet');
  await expect(selected(propertySelect(dialog))).toHaveText('Flat');
  await pickSuggestion(dialog, 'Wat', 'Water bill');
  await expect(selected(propertySelect(dialog))).toHaveText('Flat');
  await closeDialog(page);

  dialog = await openEdit(page, 'Lunch');
  await expect(selected(propertySelect(dialog))).toHaveText('No property');
  await pickSuggestion(dialog, 'Wat', 'Water bill');
  await expect(selected(propertySelect(dialog))).toHaveText('House');
});

test('PASSET-08 an archived property is kept on edit, shown with a suffix and not offered for new choices', async ({ page }) => {
  await startWithModule(page);
  const flat = await createProperty(page, 'Flat');
  await addWithProperty(page, { amount: '1000', category: 'Housing', description: 'Rent' }, 'Flat');
  await archiveProperty(page, flat);

  let dialog = await openQuickAdd(page);
  await expect(dialog.getByRole('button', { name: 'Food', exact: true })).toBeVisible();
  await expect(propertySelect(dialog)).toHaveCount(0);
  await closeDialog(page);

  await openMonth(page);
  await expectMeta(page, 'Rent', 'Housing · Flat');
  dialog = await openEdit(page, 'Rent');
  await expect(selected(propertySelect(dialog))).toHaveText('Flat (handed over)');
  await expect(propertySelect(dialog).locator('option')).toHaveText(['No property', 'Flat (handed over)']);
  await dialog.getByLabel('Amount').fill('1100');
  await saveAndClose(dialog);
  await expect(monthRow(page, 'Rent')).toContainText('1,100.00');
  await expectMeta(page, 'Rent', 'Housing · Flat');

  await createProperty(page, 'House');
  dialog = await openQuickAdd(page);
  await expect(propertySelect(dialog).locator('option')).toHaveText(['No property', 'House']);
  await pickSuggestion(dialog, 'Re', 'Rent');
  await expect(dialog.getByRole('button', { name: 'Housing', exact: true })).toHaveAttribute('aria-pressed', 'true');
  await expect(selected(propertySelect(dialog))).toHaveText('No property');
  await closeDialog(page);

  dialog = await openEdit(page, 'Rent');
  expect((await propertySelect(dialog).locator('option').allInnerTexts()).map((text) => text.trim()).sort()).toEqual(['Flat (handed over)', 'House', 'No property']);
  await expect(selected(propertySelect(dialog))).toHaveText('Flat (handed over)');
  await propertySelect(dialog).selectOption({ label: 'House' });
  await saveAndClose(dialog);
  await expectMeta(page, 'Rent', 'Housing · House');
  dialog = await openEdit(page, 'Rent');
  await expect(propertySelect(dialog).locator('option')).toHaveText(['No property', 'House']);
});

test('PASSET-09 an archived or unknown property is refused with a translated error and by the backend', async ({ app }) => {
  const page = app.page;
  await startWithModule(page);
  const flat = await createProperty(page, 'Flat');
  const house = await createProperty(page, 'House');
  const { account, bills, food } = await ids(page);
  expect(await invokeResult(page, 'create_transaction', { input: expenseInput(account, 'Kept', [{ amount: 1000, category_id: bills, asset_id: house }]) })).toBe('ok');
  expect(await invokeResult(page, 'create_transaction', { input: expenseInput(account, 'Plain', [{ amount: 500, category_id: food, asset_id: null }]) })).toBe('ok');

  const dialog = await openQuickAdd(page);
  await fillTransaction(page, { amount: '70', category: 'Bills', description: 'Archived meanwhile' });
  await archiveProperty(page, flat);
  await propertySelect(dialog).selectOption({ label: 'Flat' });
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog.getByRole('alert')).toHaveText(texts.en.archivedError);
  await expect(dialog).toBeVisible();
  await expect(dialog.getByRole('button', { name: 'Save', exact: true })).toBeFocused();
  await closeWithEscape(page);

  expect(await invokeResult(page, 'create_transaction', { input: expenseInput(account, 'Unknown', [{ amount: 1000, category_id: bills, asset_id: 9999 }]) })).toBe('unknown_asset');
  expect(await invokeResult(page, 'create_transaction', { input: expenseInput(account, 'Archived', [{ amount: 1000, category_id: bills, asset_id: flat }]) })).toBe('asset_archived');
  expect(
    await invokeResult(page, 'create_transaction', {
      input: expenseInput(account, 'Archived split', [
        { amount: 600, category_id: bills, asset_id: house },
        { amount: 400, category_id: food, asset_id: flat },
      ]),
    }),
  ).toBe('asset_archived');

  const rows = await invoke<{ id: number; description: string }[]>(page, 'list_transactions', { month: isoDate(new Date()).slice(0, 7) });
  const plain = rows.find((r) => r.description === 'Plain')!.id;
  const kept = rows.find((r) => r.description === 'Kept')!.id;
  expect(await invokeResult(page, 'update_transaction', { id: plain, input: expenseInput(account, 'Plain', [{ amount: 500, category_id: food, asset_id: flat }]) })).toBe('asset_archived');
  expect(await invokeResult(page, 'update_transaction', { id: plain, input: expenseInput(account, 'Plain', [{ amount: 500, category_id: food, asset_id: 9999 }]) })).toBe('unknown_asset');

  await archiveProperty(page, house);
  expect(await invokeResult(page, 'update_transaction', { id: kept, input: expenseInput(account, 'Kept', [{ amount: 1200, category_id: bills, asset_id: house }]) })).toBe('ok');
  expect(rows).toHaveLength(2);

  await app.close();
  expect(storedProperties(app, 'Archived meanwhile')).toEqual([]);
  expect(storedProperties(app, 'Unknown')).toEqual([]);
  expect(storedProperties(app, 'Archived')).toEqual([]);
  expect(storedProperties(app, 'Archived split')).toEqual([]);
  expect(storedProperties(app, 'Plain')).toEqual([null]);
  expect(storedProperties(app, 'Kept')).toEqual(['House']);
});

test('PASSET-10 with the module off the field is hidden, nothing is suggested and edits keep the stored properties', async ({ app }) => {
  const page = app.page;
  await startWithModule(page);
  await createProperty(page, 'Flat');
  await createProperty(page, 'House');
  await addWithProperty(page, { amount: '1000', category: 'Bills', description: 'Rent' }, 'Flat');
  let dialog = await openQuickAdd(page);
  await fillTransaction(page, { amount: '100', category: 'Bills', description: 'Insurance' });
  await propertySelect(dialog).selectOption({ label: 'Flat' });
  await dialog.getByRole('button', { name: 'Split into lines' }).click();
  await dialog.getByLabel('Line 1 amount').fill('60');
  await dialog.getByLabel('Line 2 category').selectOption({ label: 'Bills' });
  await lineSelect(dialog, 2).selectOption({ label: 'House' });
  await dialog.getByLabel('Line 2 amount').fill('40');
  await saveAndClose(dialog);

  await setModule(page, false);
  await openMonth(page);
  await expectMeta(page, 'Rent', 'Bills');
  await expectMeta(page, 'Insurance', '2 lines');

  dialog = await openEdit(page, 'Rent');
  await expect(dialog.getByLabel('Amount')).toHaveValue('1000.00');
  await expect(propertySelect(dialog)).toHaveCount(0);
  await dialog.getByLabel('Amount').fill('1050');
  await saveAndClose(dialog);
  await expect(monthRow(page, 'Rent')).toContainText('1,050.00');

  dialog = await openEdit(page, 'Insurance');
  await expect(dialog.getByLabel('Line 1 amount')).toHaveValue('60.00');
  await expect(lineSelect(dialog, 1)).toHaveCount(0);
  await expect(lineSelect(dialog, 2)).toHaveCount(0);
  await dialog.getByLabel('Line 1 amount').fill('70');
  await dialog.getByLabel('Line 2 amount').fill('30');
  await saveAndClose(dialog);

  dialog = await openQuickAdd(page);
  await pickSuggestion(dialog, 'Re', 'Rent');
  await expect(dialog.getByRole('button', { name: 'Bills', exact: true })).toHaveAttribute('aria-pressed', 'true');
  await dialog.getByLabel('Description').fill('Rent copy');
  await saveAndClose(dialog);

  await setModule(page, true);
  await openMonth(page);
  await expectMeta(page, 'Rent', 'Bills · Flat');
  await expectMeta(page, 'Insurance', '2 lines · Flat, House');
  await expectMeta(page, 'Rent copy', 'Bills');
  dialog = await openEdit(page, 'Rent');
  await expect(selected(propertySelect(dialog))).toHaveText('Flat');
  await closeDialog(page);

  await app.close();
  expect(storedProperties(app, 'Rent')).toEqual(['Flat']);
  expect(storedProperties(app, 'Insurance')).toEqual(['Flat', 'House']);
  expect(storedProperties(app, 'Rent copy')).toEqual([null]);
});

test('PASSET-11 keyboard: the property comes after the category and before the account; Enter and Ctrl+Enter still save', async ({ page }) => {
  await startWithModule(page);
  await createProperty(page, 'Flat');
  await createProperty(page, 'House');
  await openMonth(page);
  await page.locator('h1').first().click();
  await page.keyboard.press('n');
  const dialog = quickAdd(page);
  await expect(dialog).toBeVisible();
  await expect(dialog.getByLabel('Amount')).toBeFocused();
  const others = dialog.getByLabel('Other categories');
  await others.focus();
  await page.keyboard.press('Tab');
  await expect(propertySelect(dialog)).toBeFocused();
  await page.keyboard.press('Tab');
  await expect(dialog.getByLabel('From account')).toBeFocused();
  await page.keyboard.press('Shift+Tab');
  await expect(propertySelect(dialog)).toBeFocused();
  await page.keyboard.press('Shift+Tab');
  await expect(others).toBeFocused();

  await dialog.getByLabel('Amount').focus();
  await page.keyboard.type('20');
  await dialog.getByRole('button', { name: 'Bills', exact: true }).click();
  await propertySelect(dialog).selectOption({ label: 'Flat' });
  await dialog.getByLabel('Description').fill('First');
  await page.keyboard.press('Control+Enter');
  await expect(dialog.getByLabel('Amount')).toHaveValue('');
  await expect(dialog.getByLabel('Amount')).toBeFocused();
  await expect(selected(propertySelect(dialog))).toHaveText('No property');
  await page.keyboard.type('30');
  await dialog.getByRole('button', { name: 'Bills', exact: true }).click();
  await propertySelect(dialog).selectOption({ label: 'House' });
  await dialog.getByLabel('Description').fill('Second');
  await page.keyboard.press('Enter');
  await expect(dialog).toBeHidden();

  await openMonth(page);
  await expectMeta(page, 'First', 'Bills · Flat');
  await expectMeta(page, 'Second', 'Bills · House');
});

test('PASSET-12 Polish labels, split selects, Month row, archived suffix and error', async ({ page }) => {
  await startApp(page, 'Polski');
  await page.getByRole('button', { name: 'Nowe konto' }).click();
  const form = page.getByRole('form', { name: 'Nowe konto' });
  await form.getByLabel('Nazwa', { exact: true }).fill('PKO');
  await form.getByLabel('Saldo otwarcia').fill('1000');
  await form.getByRole('button', { name: 'Zapisz' }).click();
  await expect(form).toBeHidden();
  await setModule(page, true, 'pl');
  const flat = await createProperty(page, 'Mieszkanie');
  await createProperty(page, 'Dom');

  let dialog = await openQuickAdd(page, 'pl');
  const select = propertySelect(dialog, 'pl');
  await expect(select).toBeVisible();
  await expect(select.locator('option')).toHaveText(['Bez nieruchomości', 'Dom', 'Mieszkanie']);
  await expect(selected(select)).toHaveText('Bez nieruchomości');
  await dialog.getByLabel('Kwota').fill('500');
  await dialog.getByRole('button', { name: 'Rachunki', exact: true }).click();
  await select.selectOption({ label: 'Mieszkanie' });
  await dialog.getByLabel('Opis').fill('Czynsz');
  await saveAndClose(dialog, 'pl');

  dialog = await openQuickAdd(page, 'pl');
  await dialog.getByLabel('Kwota').fill('100');
  await dialog.getByRole('button', { name: 'Rachunki', exact: true }).click();
  await propertySelect(dialog, 'pl').selectOption({ label: 'Mieszkanie' });
  await dialog.getByLabel('Opis').fill('Ubezpieczenie');
  await dialog.getByRole('button', { name: 'Podziel na pozycje' }).click();
  await expect(selected(lineSelect(dialog, 1, 'pl'))).toHaveText('Mieszkanie');
  await expect(selected(lineSelect(dialog, 2, 'pl'))).toHaveText('Bez nieruchomości');
  await dialog.getByLabel('Kwota pozycji 1').fill('60');
  await dialog.getByLabel('Kategoria pozycji 2').selectOption({ label: 'Rachunki' });
  await lineSelect(dialog, 2, 'pl').selectOption({ label: 'Dom' });
  await dialog.getByLabel('Kwota pozycji 2').fill('40');
  await saveAndClose(dialog, 'pl');

  await openMonth(page, 'pl');
  await expectMeta(page, 'Czynsz', 'Rachunki · Mieszkanie');
  await expectMeta(page, 'Ubezpieczenie', '2 pozycje · Mieszkanie, Dom');

  dialog = await openQuickAdd(page, 'pl');
  await dialog.getByLabel('Kwota').fill('70');
  await dialog.getByRole('button', { name: 'Rachunki', exact: true }).click();
  await archiveProperty(page, flat);
  await propertySelect(dialog, 'pl').selectOption({ label: 'Mieszkanie' });
  await dialog.getByRole('button', { name: 'Zapisz', exact: true }).click();
  await expect(dialog.getByRole('alert')).toHaveText(texts.pl.archivedError);
  await expect(dialog.getByRole('button', { name: 'Zapisz', exact: true })).toBeFocused();
  await closeWithEscape(page);

  dialog = await openEdit(page, 'Czynsz');
  await expect(selected(propertySelect(dialog, 'pl'))).toHaveText('Mieszkanie (przekazana)');
  expect((await propertySelect(dialog, 'pl').locator('option').allInnerTexts()).map((text) => text.trim()).sort()).toEqual(['Bez nieruchomości', 'Dom', 'Mieszkanie (przekazana)']);
});

test('PASSET-13 at 960x640 the quick add with the property field and four split lines keeps the header and Save visible', async ({ page }) => {
  await startWithModule(page);
  await createProperty(page, 'Flat with a rather long name on the main street');
  await createProperty(page, 'House');
  await goTo(page, 'Month');
  await expect(page.getByRole('status')).toHaveCount(0);
  await page.setViewportSize({ width: 960, height: 640 });

  let dialog = await openQuickAdd(page);
  await dialog.getByLabel('Amount').fill('100');
  await dialog.getByRole('button', { name: 'Food', exact: true }).click();
  await propertySelect(dialog).selectOption({ label: 'Flat with a rather long name on the main street' });
  await dialog.getByLabel('Repeat').selectOption({ label: 'Every month' });
  await expectHeaderAndSaveVisible(page);
  await expectInsideHorizontally(dialog, propertySelect(dialog));
  await closeDialog(page);

  dialog = await openQuickAdd(page);
  await dialog.getByLabel('Amount').fill('100');
  await dialog.getByRole('button', { name: 'Food', exact: true }).click();
  await propertySelect(dialog).selectOption({ label: 'Flat with a rather long name on the main street' });
  await dialog.getByLabel('Repeat').selectOption({ label: 'Every month' });
  await dialog.getByRole('button', { name: 'Split into lines' }).click();
  await dialog.getByRole('button', { name: /Add line/ }).click();
  await dialog.getByRole('button', { name: /Add line/ }).click();
  await expect(lineSelect(dialog, 4)).toBeVisible();
  await lineSelect(dialog, 4).selectOption({ label: 'House' });
  await expectHeaderAndSaveVisible(page);
  const body = dialog.locator('.body');
  expect(await body.evaluate((element) => element.scrollWidth <= element.clientWidth + 1)).toBe(true);
  for (let n = 1; n <= 4; n++) {
    for (const control of [dialog.getByLabel(`Line ${n} category`), lineSelect(dialog, n), dialog.getByLabel(`Line ${n} amount`), dialog.getByRole('button', { name: `Remove line ${n}` })]) {
      await expectInsideHorizontally(body, control);
    }
  }
  await body.evaluate((element) => element.scrollTo(0, element.scrollHeight));
  await expectHeaderAndSaveVisible(page);
  await lineSelect(dialog, 4).scrollIntoViewIfNeeded();
  await expectUncovered(lineSelect(dialog, 4));
  await expectHeaderAndSaveVisible(page);
});

test('PASSET-15 removing one of the last two split lines keeps the remaining line\'s category and property, also when editing a saved split (TST-027)', async ({ page }) => {
  await startWithModule(page);
  await createProperty(page, 'Flat');
  await createProperty(page, 'House');

  let dialog = await openQuickAdd(page);
  await fillTransaction(page, { amount: '100', category: 'Food', description: 'Mixed' });
  await propertySelect(dialog).selectOption({ label: 'Flat' });
  await dialog.getByRole('button', { name: 'Split into lines' }).click();
  await dialog.getByLabel('Line 1 amount').fill('60');
  await dialog.getByLabel('Line 2 category').selectOption({ label: 'Bills' });
  await lineSelect(dialog, 2).selectOption({ label: 'House' });
  await dialog.getByLabel('Line 2 amount').fill('40');
  await dialog.getByRole('button', { name: 'Remove line 1' }).click();
  await expect(lineSelect(dialog, 1)).toHaveCount(0);
  await expect(selected(propertySelect(dialog))).toHaveText('House');
  await expect(dialog.getByRole('button', { name: 'Bills', exact: true })).toHaveAttribute('aria-pressed', 'true');
  await saveAndClose(dialog);

  dialog = await openQuickAdd(page);
  await fillTransaction(page, { amount: '100', category: 'Food', description: 'Split rent' });
  await propertySelect(dialog).selectOption({ label: 'Flat' });
  await dialog.getByRole('button', { name: 'Split into lines' }).click();
  await dialog.getByLabel('Line 1 amount').fill('60');
  await dialog.getByLabel('Line 2 category').selectOption({ label: 'Bills' });
  await lineSelect(dialog, 2).selectOption({ label: 'House' });
  await dialog.getByLabel('Line 2 amount').fill('40');
  await saveAndClose(dialog);

  await openMonth(page);
  await expectMeta(page, 'Mixed', 'Bills · House');
  await expectMeta(page, 'Split rent', '2 lines · Flat, House');

  dialog = await openEdit(page, 'Split rent');
  await dialog.getByRole('button', { name: 'Remove line 2' }).click();
  await expect(lineSelect(dialog, 1)).toHaveCount(0);
  await expect(selected(propertySelect(dialog))).toHaveText('Flat');
  await expect(dialog.getByRole('button', { name: 'Food', exact: true })).toHaveAttribute('aria-pressed', 'true');
  await saveAndClose(dialog);
  await expectMeta(page, 'Split rent', 'Food · Flat');
});
