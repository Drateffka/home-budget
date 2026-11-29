import { test, expect } from './fixtures';
import type { Locator, Page } from '@playwright/test';
import { acceptConfirm, addTransaction, cancelConfirm, confirmation, createAccount, goTo, quickAdd, startApp, startWithAccount } from './helpers';

const deleteTransaction = { title: 'Delete the transaction?', message: 'Delete for sure? You can undo it for a few seconds.', button: 'Delete' };
const deleteSpare = { title: 'Delete the account?', message: 'Delete the account Spare? You can undo it for a few seconds.', button: 'Delete' };

function accountCard(page: Page, name: string) {
  return page.locator('.card.account').filter({ has: page.locator('strong', { hasText: new RegExp(`^${name}$`) }) });
}

function confirmButton(page: Page, name: string) {
  return confirmation(page).getByRole('button', { name, exact: true });
}

function cancelButton(page: Page, name = 'Cancel') {
  return confirmation(page).getByRole('button', { name, exact: true });
}

async function openDeleteFromQuickAdd(page: Page, description: string) {
  await goTo(page, 'Month');
  await page.getByRole('button', { name: new RegExp(description) }).click();
  await expect(quickAdd(page)).toBeVisible();
  const opener = quickAdd(page).getByRole('button', { name: 'Delete', exact: true });
  await opener.click();
  await expect(confirmation(page)).toBeVisible();
  return opener;
}

async function startWithSpare(page: Page) {
  await startWithAccount(page, { name: 'PKO', balance: '1000' });
  await createAccount(page, { name: 'Spare', balance: '10' });
  await expect(accountCard(page, 'Spare')).toBeVisible();
  return accountCard(page, 'Spare').getByRole('button', { name: 'Delete' });
}

async function expectUncoveredInViewport(page: Page, locator: Locator) {
  await expect(locator).toBeVisible();
  const viewport = await page.evaluate(() => ({ width: window.innerWidth, height: window.innerHeight }));
  const box = (await locator.boundingBox())!;
  expect(box.x).toBeGreaterThanOrEqual(0);
  expect(box.y).toBeGreaterThanOrEqual(0);
  expect(box.x + box.width).toBeLessThanOrEqual(viewport.width);
  expect(box.y + box.height).toBeLessThanOrEqual(viewport.height);
  const onTop = await locator.evaluate((element) => {
    const rect = element.getBoundingClientRect();
    const hit = document.elementFromPoint(rect.left + rect.width / 2, rect.top + rect.height / 2);
    return hit !== null && (hit === element || element.contains(hit));
  });
  expect(onTop).toBe(true);
}

test('CONF-01 the confirmation is an in-app modal alertdialog named by its title and described by its message, with Cancel and a named danger button (TST-026)', async ({ page }) => {
  await startWithAccount(page);
  await addTransaction(page, { amount: '100', category: 'Food', description: 'To delete' });
  await openDeleteFromQuickAdd(page, 'To delete');
  const dialog = confirmation(page);
  await expect(dialog).toHaveCount(1);
  await expect(dialog).toHaveAttribute('aria-modal', 'true');
  await expect(dialog).toHaveAccessibleName(deleteTransaction.title);
  await expect(dialog).toHaveAccessibleDescription(deleteTransaction.message);
  await expect(dialog.getByRole('heading', { name: deleteTransaction.title })).toBeVisible();
  await expect(dialog.getByRole('button')).toHaveText(['Cancel', 'Delete']);
  await expect(confirmButton(page, 'Delete')).toHaveClass(/\bdanger\b/);
  await expect(quickAdd(page)).toBeVisible();
  await cancelConfirm(page, deleteTransaction);
  await expect(quickAdd(page)).toBeVisible();
  await expect(page.getByRole('status').filter({ hasText: 'Transaction deleted.' })).toHaveCount(0);
});

test('CONF-02 focus starts on the confirm button, Tab and Shift+Tab stay on the two buttons, Enter on Cancel cancels and focus returns to the opener (TST-026)', async ({ page }) => {
  await startWithAccount(page);
  await addTransaction(page, { amount: '100', category: 'Food', description: 'To delete' });
  const opener = await openDeleteFromQuickAdd(page, 'To delete');
  await expect(confirmButton(page, 'Delete')).toBeFocused();
  await page.keyboard.press('Tab');
  await expect(cancelButton(page)).toBeFocused();
  await page.keyboard.press('Tab');
  await expect(confirmButton(page, 'Delete')).toBeFocused();
  await page.keyboard.press('Tab');
  await page.keyboard.press('Tab');
  await expect(confirmButton(page, 'Delete')).toBeFocused();
  await page.keyboard.press('Shift+Tab');
  await expect(cancelButton(page)).toBeFocused();
  await page.keyboard.press('Shift+Tab');
  await expect(confirmButton(page, 'Delete')).toBeFocused();
  await page.keyboard.press('Shift+Tab');
  await page.keyboard.press('Enter');
  await expect(confirmation(page)).toHaveCount(0);
  await expect(quickAdd(page)).toBeVisible();
  await expect(opener).toBeFocused();
  await expect(page.getByRole('status').filter({ hasText: 'Transaction deleted.' })).toHaveCount(0);
});

test('CONF-03 Enter confirms: the transaction is deleted once, Quick add closes and does not save (TST-026)', async ({ page }) => {
  await startWithAccount(page);
  await addTransaction(page, { amount: '100', category: 'Food', description: 'To delete' });
  await openDeleteFromQuickAdd(page, 'To delete');
  await quickAdd(page).getByLabel('Description').evaluate((input: HTMLInputElement) => {
    input.value = 'Changed meanwhile';
    input.dispatchEvent(new Event('input', { bubbles: true }));
  });
  await page.keyboard.press('Enter');
  await expect(confirmation(page)).toHaveCount(0);
  await expect(quickAdd(page)).toBeHidden();
  await expect(page.getByRole('status').filter({ hasText: 'Transaction deleted.' })).toHaveCount(1);
  await expect(page.getByText(/No transactions this month/)).toBeVisible();
  await expect(page.getByRole('button', { name: /Changed meanwhile|To delete/ })).toHaveCount(0);
  await expect(page.getByRole('alert')).toHaveCount(0);
});

test('CONF-04 Esc in the confirmation over Quick add closes only the confirmation; Ctrl+Enter there does not save Quick add (TST-026)', async ({ page }) => {
  await startWithAccount(page);
  await addTransaction(page, { amount: '100', category: 'Food', description: 'To delete' });
  const opener = await openDeleteFromQuickAdd(page, 'To delete');
  await quickAdd(page).getByLabel('Description').evaluate((input: HTMLInputElement) => {
    input.value = 'Not saved';
    input.dispatchEvent(new Event('input', { bubbles: true }));
  });
  await page.keyboard.press('Escape');
  await expect(confirmation(page)).toHaveCount(0);
  await expect(quickAdd(page)).toBeVisible();
  await expect(opener).toBeFocused();

  await opener.click();
  await expect(confirmation(page)).toBeVisible();
  await cancelButton(page).focus();
  await page.keyboard.press('Control+Enter');
  await expect(confirmation(page)).toHaveCount(0);
  await expect(quickAdd(page)).toBeVisible();
  await expect(quickAdd(page)).toHaveAccessibleName('Edit transaction');
  await expect(page.getByRole('status').filter({ hasText: /saved|deleted/i })).toHaveCount(0);

  await page.keyboard.press('Escape');
  await expect(quickAdd(page)).toBeHidden();
  await expect(page.getByRole('button', { name: /To delete/ })).toHaveCount(1);
  await expect(page.getByRole('button', { name: /Not saved/ })).toHaveCount(0);
});

test('CONF-05 while the confirmation is open the N shortcut does nothing; Esc cancels and focus returns to the opener on the page (TST-026)', async ({ page }) => {
  const opener = await startWithSpare(page);
  await opener.click();
  await expect(confirmation(page)).toHaveAccessibleName(deleteSpare.title);
  await page.keyboard.press('n');
  await page.keyboard.press('N');
  await expect(quickAdd(page)).toHaveCount(0);
  await expect(confirmation(page)).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(confirmation(page)).toHaveCount(0);
  await expect(accountCard(page, 'Spare')).toBeVisible();
  await expect(opener).toBeFocused();
  await expect(page.getByRole('status').filter({ hasText: 'Account Spare deleted.' })).toHaveCount(0);
  await page.keyboard.press('n');
  await expect(quickAdd(page)).toBeVisible();
});

test('CONF-06 a click on the scrim cancels; a click inside the dialog does not (TST-026)', async ({ page }) => {
  const opener = await startWithSpare(page);
  await opener.click();
  await expect(confirmation(page)).toBeVisible();
  await confirmation(page).getByRole('heading').click();
  await expect(confirmation(page)).toBeVisible();
  await page.mouse.click(4, 4);
  await expect(confirmation(page)).toHaveCount(0);
  await expect(accountCard(page, 'Spare')).toBeVisible();
  await expect(page.getByRole('status').filter({ hasText: 'Account Spare deleted.' })).toHaveCount(0);
  await opener.click();
  await acceptConfirm(page, deleteSpare);
  await expect(accountCard(page, 'Spare')).toHaveCount(0);
});

test('CONF-07 a cancelled merge changes nothing and resets the select to "Merge into…" (TST-026)', async ({ page }) => {
  await startWithAccount(page);
  await addTransaction(page, { amount: '10', category: 'Gifts', description: 'Flowers' });
  await goTo(page, 'Settings');
  const select = page.getByLabel('Merge into… Gifts', { exact: true });
  await select.selectOption({ label: 'Other' });
  await expect(confirmButton(page, 'Merge')).toHaveClass(/\bdanger\b/);
  await cancelConfirm(page, { title: 'Merge the categories?', message: 'Move all transactions from "Gifts" to "Other" and archive "Gifts"?', button: 'Merge' });
  await expect(select).toHaveValue('');
  await expect(select.locator('option:checked')).toHaveText('Merge into…');
  await expect(page.locator('.cat.archived', { hasText: 'Gifts' })).toHaveCount(0);
  await goTo(page, 'Month');
  await expect(page.getByRole('button', { name: /Flowers/ })).toContainText('Gifts');
});

test('CONF-08 archive with a balance uses the primary button, not the danger style (TST-026)', async ({ page }) => {
  await startWithAccount(page, { name: 'PKO', balance: '1000' });
  await addTransaction(page, { amount: '100', category: 'Food', description: 'Groceries' });
  await accountCard(page, 'PKO').getByRole('button', { name: 'Archive' }).click();
  await expect(confirmation(page)).toHaveAccessibleName('Archive the account?');
  await expect(confirmButton(page, 'Archive')).toHaveClass(/\bprimary\b/);
  await expect(confirmButton(page, 'Archive')).not.toHaveClass(/\bdanger\b/);
  await cancelConfirm(page, { button: 'Archive' });
  await expect(accountCard(page, 'PKO')).toBeVisible();
});

test('CONF-09 deleting a recurring transaction asks with its own message; Cancel keeps the rule, Delete removes it and keeps the added transaction (TST-026)', async ({ page }) => {
  await startWithAccount(page);
  await addTransaction(page, { amount: '50', category: 'Bills', description: 'Rent', repeat: 'Every month' });
  await goTo(page, 'Settings');
  const rule = page.locator('.rule', { hasText: 'Rent' });
  await expect(rule).toBeVisible();
  const expected = { title: 'Delete the recurring transaction?', message: 'Transactions already added stay; no new ones are created. This cannot be undone.', button: 'Delete' };
  await page.getByRole('button', { name: 'Delete: Rent', exact: true }).click();
  await expect(confirmButton(page, 'Delete')).toHaveClass(/\bdanger\b/);
  await cancelConfirm(page, expected);
  await expect(rule).toBeVisible();
  await page.getByRole('button', { name: 'Delete: Rent', exact: true }).click();
  await acceptConfirm(page, expected);
  await expect(rule).toHaveCount(0);
  await goTo(page, 'Month');
  await expect(page.getByRole('button', { name: /Rent/ })).toHaveCount(1);
});

test('CONF-10 confirmations in Polish: titles, messages and buttons (TST-026)', async ({ page }) => {
  await startApp(page, 'Polski');
  for (const [name, balance] of [['PKO', '1000'], ['Zapas', '']]) {
    await page.getByRole('button', { name: 'Nowe konto' }).click();
    const form = page.getByRole('form', { name: 'Nowe konto' });
    await form.getByLabel('Nazwa').fill(name);
    if (balance) await form.getByLabel('Saldo otwarcia').fill(balance);
    await form.getByRole('button', { name: 'Zapisz' }).click();
    await expect(form).toBeHidden();
  }

  await accountCard(page, 'Zapas').getByRole('button', { name: 'Usuń' }).click();
  await expect(confirmation(page).getByRole('button')).toHaveText(['Anuluj', 'Usuń']);
  await acceptConfirm(page, { title: 'Usunąć konto?', message: 'Usunąć konto Zapas? Przez kilka sekund będzie można to cofnąć.', button: 'Usuń' });
  await expect(accountCard(page, 'Zapas')).toHaveCount(0);

  await page.getByRole('navigation').getByRole('button', { name: /Dodaj/ }).click();
  const dialog = page.getByRole('dialog', { name: 'Nowa transakcja', exact: true });
  await dialog.getByLabel('Kwota').fill('100');
  await dialog.getByRole('button', { name: 'Jedzenie', exact: true }).click();
  await dialog.getByLabel('Opis').fill('Czynsz');
  await dialog.getByLabel('Powtarzaj').selectOption({ label: 'Co miesiąc' });
  await dialog.getByRole('button', { name: 'Zapisz', exact: true }).click();
  await expect(dialog).toBeHidden();

  await goTo(page, 'Konta i kursy');
  await accountCard(page, 'PKO').getByRole('button', { name: 'Archiwizuj' }).click();
  await cancelConfirm(page, { title: 'Zarchiwizować konto?', message: /^PKO ma saldo .+/, button: 'Archiwizuj' });

  await goTo(page, 'Miesiąc');
  await page.getByRole('button', { name: /Czynsz/ }).click();
  const edit = page.getByRole('dialog', { name: 'Edytuj transakcję', exact: true });
  await edit.getByRole('button', { name: 'Usuń', exact: true }).click();
  await cancelConfirm(page, { title: 'Usunąć transakcję?', message: 'Na pewno usunąć? Przez kilka sekund będzie można to cofnąć.', button: 'Usuń' });
  await expect(edit).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(edit).toBeHidden();

  await goTo(page, 'Ustawienia');
  await page.getByRole('button', { name: 'Usuń: Czynsz', exact: true }).click();
  await acceptConfirm(page, { title: 'Usunąć transakcję cykliczną?', message: 'Transakcje już dodane zostaną, nowe nie będą tworzone. Tego nie można cofnąć.', button: 'Usuń' });
  await expect(page.locator('.rule', { hasText: 'Czynsz' })).toHaveCount(0);

  const select = page.getByLabel('Scal z… Jedzenie', { exact: true });
  await select.selectOption({ index: 1 });
  await cancelConfirm(page, { title: 'Scalić kategorie?', message: /^Przenieść .+/, button: 'Scal' });
  await expect(select).toHaveValue('');
});

test('CONF-11 at 960x640 the confirmation over Quick add fits and its buttons are not covered (TST-026)', async ({ page }) => {
  await startWithAccount(page, { name: 'PKO', balance: '1000' });
  await addTransaction(page, { amount: '100', category: 'Food', description: 'To delete' });
  await page.setViewportSize({ width: 960, height: 640 });
  await openDeleteFromQuickAdd(page, 'To delete');
  await expectUncoveredInViewport(page, confirmation(page));
  await expectUncoveredInViewport(page, cancelButton(page));
  await expectUncoveredInViewport(page, confirmButton(page, 'Delete'));
  const overflow = await confirmation(page).evaluate((element) => element.scrollWidth - element.clientWidth);
  expect(overflow).toBeLessThanOrEqual(0);
  await cancelConfirm(page);
  await page.keyboard.press('Escape');
  await expect(quickAdd(page)).toBeHidden();

  await goTo(page, 'Accounts & rates');
  await accountCard(page, 'PKO').getByRole('button', { name: 'Archive' }).click();
  await expectUncoveredInViewport(page, confirmation(page));
  await expectUncoveredInViewport(page, confirmButton(page, 'Archive'));
  await cancelConfirm(page);
});
