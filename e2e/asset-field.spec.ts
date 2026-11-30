import { DatabaseSync } from 'node:sqlite';
import { test, expect, type App } from './fixtures';
import { fillTransaction, goTo, isoDate, lastProfile, quickAdd, startWithAccount, type TransactionData } from './helpers';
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
    month: 'Transactions',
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
    month: 'Transakcje',
    add: /Dodaj/,
    save: 'Zapisz',
    archivedError: 'Ta nieruchomość została sprzedana lub przekazana. Wybierz inną albo cofnij sprzedaż lub przekazanie w Nieruchomościach.',
  },
};

type Invoke = { __TAURI_INTERNALS__: { invoke: (cmd: string, args: unknown) => Promise<unknown> } };

async function invoke<T>(page: Page, command: string, args: Record<string, unknown> = {}): Promise<T> {
  return page.evaluate(({ command, args }) => (window as unknown as Invoke).__TAURI_INTERNALS__.invoke(command, args), { command, args }) as Promise<T>;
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
  if (property) await propertySelect(dialog).selectOption({ label: property });
  await fillTransaction(page, tx);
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

test('PASSET-01 the property field is shown only with the module on, an active real estate or other property and not for transfers', async ({ page }) => {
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
  const description = (await dialog.getByLabel('Description').boundingBox())!;
  const chips = (await dialog.locator('.chips').boundingBox())!;
  const field = (await select.boundingBox())!;
  expect(field.y).toBeGreaterThanOrEqual(description.y + description.height - 1);
  expect(field.y + field.height).toBeLessThanOrEqual(chips.y + 1);
  expect(field.x).toBeCloseTo(description.x, 0);
  expect(chips.x).toBeCloseTo(description.x, 0);
  await dialog.getByRole('tab', { name: 'Income' }).click();
  await expect(propertySelect(dialog)).toBeVisible();
  await expect(selected(propertySelect(dialog))).toHaveText('No property');
  await dialog.getByRole('tab', { name: 'Transfer' }).click();
  await expect(dialog.getByLabel('To account')).toBeVisible();
  await expect(propertySelect(dialog)).toHaveCount(0);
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

test('PASSET-03 a saved property shows in the Month row and is stored', async ({ app }) => {
  const page = app.page;
  await startWithModule(page);
  await createProperty(page, 'Flat');
  await createProperty(page, 'House');
  await addWithProperty(page, { amount: '120', category: 'Electricity', description: 'Electricity' }, 'Flat');
  await addWithProperty(page, { kind: 'Income', amount: '2500', category: 'Salary', description: 'Rent income' }, 'House');
  await addWithProperty(page, { amount: '15', category: 'Food', description: 'Bread' });

  await openMonth(page);
  await expectMeta(page, 'Electricity', 'Electricity · Flat');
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
  await addWithProperty(page, { amount: '120', category: 'Electricity', description: 'Electricity' }, 'Flat');
  await openMonth(page);

  let dialog = await openEdit(page, 'Electricity');
  await expect(selected(propertySelect(dialog))).toHaveText('Flat');
  await dialog.getByLabel('Description').fill('Electricity May');
  await saveAndClose(dialog);
  await expectMeta(page, 'Electricity May', 'Electricity · Flat');

  dialog = await openEdit(page, 'Electricity May');
  await expect(selected(propertySelect(dialog))).toHaveText('Flat');
  await propertySelect(dialog).selectOption({ label: 'House' });
  await saveAndClose(dialog);
  await expectMeta(page, 'Electricity May', 'Electricity · House');

  dialog = await openEdit(page, 'Electricity May');
  await expect(selected(propertySelect(dialog))).toHaveText('House');
  await propertySelect(dialog).selectOption({ label: 'No property' });
  await expect(dialog.locator('.chips .chip[aria-pressed="true"]')).toHaveCount(0);
  await expect(dialog.getByRole('button', { name: 'Electricity', exact: true })).toHaveCount(0);
  await dialog.getByRole('button', { name: 'Bills', exact: true }).click();
  await saveAndClose(dialog);
  await expectMeta(page, 'Electricity May', 'Bills');
});

test('PASSET-05 split lines have their own property; line 1 takes the single one and leaving split keeps it', async ({ page }) => {
  await startWithModule(page);
  await createProperty(page, 'Flat');
  await createProperty(page, 'House');

  let dialog = await openQuickAdd(page);
  await propertySelect(dialog).selectOption({ label: 'Flat' });
  await fillTransaction(page, { amount: '100', category: 'Insurance', description: 'Insurance' });
  await dialog.getByRole('button', { name: 'Split into lines' }).click();
  await expect(propertySelect(dialog)).toHaveCount(0);
  await expect(selected(lineSelect(dialog, 1))).toHaveText('Flat');
  await expect(selected(lineSelect(dialog, 2))).toHaveText('No property');
  await expect(lineSelect(dialog, 2).locator('option')).toHaveText(['No property', 'Flat', 'House']);
  await dialog.getByLabel('Line 1 amount').fill('50');
  await lineSelect(dialog, 2).selectOption({ label: 'House' });
  await dialog.getByLabel('Line 2 category').selectOption({ label: 'Insurance' });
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
  await expect(dialog.getByLabel('Line 2 category').locator('option', { hasText: 'Insurance' })).toHaveCount(0);
  await dialog.getByLabel('Line 2 category').selectOption({ label: 'Bills' });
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

test('PASSET-06 a description suggestion fills the category and the property of the last transaction with it, but never overwrites the user choice or the property of an edited transaction', async ({ page }) => {
  await startWithModule(page);
  await createProperty(page, 'Flat');
  await createProperty(page, 'House');
  await addWithProperty(page, { amount: '90', category: 'Water', description: 'Water bill' }, 'Flat');
  await addWithProperty(page, { amount: '95', category: 'Water', description: 'Water bill' }, 'House');
  await addWithProperty(page, { amount: '60', category: 'Gas', description: 'Gas bill' }, 'Flat');
  await addWithProperty(page, { amount: '15', category: 'Food', description: 'Bread' });

  await addWithProperty(page, { amount: '40', category: 'Internet', description: 'Internet' }, 'Flat');
  await addWithProperty(page, { amount: '30', category: 'Food', description: 'Lunch' });
  let dialog = await openQuickAdd(page);
  await dialog.getByLabel('Description').fill('Water bill');
  await page.waitForTimeout(500);
  await expect(dialog.locator('.suggestions')).toHaveCount(0);
  await expect(selected(propertySelect(dialog))).toHaveText('No property');
  await expect(dialog.locator('.chips .chip[aria-pressed="true"]')).toHaveCount(0);
  await closeDialog(page);

  dialog = await openQuickAdd(page);
  await pickSuggestion(dialog, 'Wat', 'Water bill');
  await expect(dialog.getByRole('button', { name: 'Water', exact: true })).toHaveAttribute('aria-pressed', 'true');
  await expect(selected(propertySelect(dialog))).toHaveText('House');

  await pickSuggestion(dialog, 'Ga', 'Gas bill');
  await expect(selected(propertySelect(dialog))).toHaveText('Flat');
  await expect(dialog.getByRole('button', { name: 'Gas', exact: true })).toHaveAttribute('aria-pressed', 'true');

  await pickSuggestion(dialog, 'Br', 'Bread');
  await expect(dialog.getByRole('button', { name: 'Food', exact: true })).toHaveAttribute('aria-pressed', 'true');
  await expect(selected(propertySelect(dialog))).toHaveText('No property');

  await pickSuggestion(dialog, 'Wat', 'Water bill');
  await expect(selected(propertySelect(dialog))).toHaveText('House');
  await saveAndClose(dialog);
  await openMonth(page);
  await expect(rowMeta(page, 'Water bill')).toHaveCount(3);
  await expect(rowMeta(page, 'Water bill').first()).toHaveText('Water · House');

  dialog = await openQuickAdd(page);
  await propertySelect(dialog).selectOption({ label: 'Flat' });
  await pickSuggestion(dialog, 'Wat', 'Water bill');
  await expect(dialog.getByRole('button', { name: 'Water', exact: true })).toHaveAttribute('aria-pressed', 'true');
  await expect(selected(propertySelect(dialog))).toHaveText('Flat');
  await expect(dialog.getByLabel('Description')).toBeFocused();
  await closeWithEscape(page);

  dialog = await openQuickAdd(page);
  await propertySelect(dialog).selectOption({ label: 'House' });
  await propertySelect(dialog).selectOption({ label: 'No property' });
  await pickSuggestion(dialog, 'Wat', 'Water bill');
  await expect(selected(propertySelect(dialog))).toHaveText('No property');
  await expect(dialog.locator('.chips .chip[aria-pressed="true"]')).toHaveCount(0);
  await dialog.getByRole('button', { name: 'Bills', exact: true }).click();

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
  await addWithProperty(page, { amount: '1000', category: 'Rent and service charge', description: 'Rent' }, 'Flat');
  await archiveProperty(page, flat);

  let dialog = await openQuickAdd(page);
  await expect(dialog.getByRole('button', { name: 'Food', exact: true })).toBeVisible();
  await expect(propertySelect(dialog)).toHaveCount(0);
  await closeDialog(page);

  await openMonth(page);
  await expectMeta(page, 'Rent', 'Rent and service charge · Flat');
  dialog = await openEdit(page, 'Rent');
  await expect(selected(propertySelect(dialog))).toHaveText('Flat (handed over)');
  await expect(propertySelect(dialog).locator('option')).toHaveText(['No property', 'Flat (handed over)']);
  await dialog.getByLabel('Amount').fill('1100');
  await saveAndClose(dialog);
  await expect(monthRow(page, 'Rent')).toContainText('1,100.00');
  await expectMeta(page, 'Rent', 'Rent and service charge · Flat');

  await createProperty(page, 'House');
  dialog = await openQuickAdd(page);
  await expect(propertySelect(dialog).locator('option')).toHaveText(['No property', 'House']);
  await pickSuggestion(dialog, 'Re', 'Rent');
  await expect(selected(propertySelect(dialog))).toHaveText('No property');
  await expect(dialog.locator('.chips .chip[aria-pressed="true"]')).toHaveCount(0);
  await expect(dialog.getByRole('button', { name: 'Rent and service charge', exact: true })).toHaveCount(0);
  await closeDialog(page);

  dialog = await openEdit(page, 'Rent');
  expect((await propertySelect(dialog).locator('option').allInnerTexts()).map((text) => text.trim()).sort()).toEqual(['Flat (handed over)', 'House', 'No property']);
  await expect(selected(propertySelect(dialog))).toHaveText('Flat (handed over)');
  await propertySelect(dialog).selectOption({ label: 'House' });
  await saveAndClose(dialog);
  await expectMeta(page, 'Rent', 'Rent and service charge · House');
  dialog = await openEdit(page, 'Rent');
  await expect(propertySelect(dialog).locator('option')).toHaveText(['No property', 'House']);
});

test('PASSET-10 with the module off the field is hidden, nothing is suggested and edits keep the stored properties', async ({ app }) => {
  const page = app.page;
  await startWithModule(page);
  await createProperty(page, 'Flat');
  await createProperty(page, 'House');
  await addWithProperty(page, { amount: '1000', category: 'Rent and service charge', description: 'Rent' }, 'Flat');
  let dialog = await openQuickAdd(page);
  await propertySelect(dialog).selectOption({ label: 'Flat' });
  await fillTransaction(page, { amount: '100', category: 'Insurance', description: 'Insurance' });
  await dialog.getByRole('button', { name: 'Split into lines' }).click();
  await dialog.getByLabel('Line 1 amount').fill('60');
  await lineSelect(dialog, 2).selectOption({ label: 'House' });
  await dialog.getByLabel('Line 2 category').selectOption({ label: 'Insurance' });
  await dialog.getByLabel('Line 2 amount').fill('40');
  await saveAndClose(dialog);

  await setModule(page, false);
  await openMonth(page);
  await expectMeta(page, 'Rent', 'Rent and service charge');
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
  await expect(dialog.locator('.chips .chip[aria-pressed="true"]')).toHaveCount(0);
  await expect(dialog.getByRole('button', { name: 'Rent and service charge', exact: true })).toHaveCount(0);
  await dialog.getByRole('button', { name: 'Bills', exact: true }).click();
  await dialog.getByLabel('Description').fill('Rent copy');
  await saveAndClose(dialog);

  await setModule(page, true);
  await openMonth(page);
  await expectMeta(page, 'Rent', 'Rent and service charge · Flat');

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
