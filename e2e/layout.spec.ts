import { test, expect } from './fixtures';
import { addTransaction, createAccount, enableBudget, goTo, isoDate, kpi, periodSelect, quickAdd, startApp, startWithAccount } from './helpers';
import type { Locator, Page } from '@playwright/test';

async function openExpense(page: Page) {
  await page.getByRole('navigation').getByRole('button', { name: /Add/ }).click();
  await expect(quickAdd(page)).toBeVisible();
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

type Invoke = { __TAURI_INTERNALS__: { invoke: (cmd: string, args: unknown) => Promise<unknown> } };

async function invoke<T>(page: Page, command: string, args: Record<string, unknown> = {}): Promise<T> {
  return page.evaluate(({ command, args }) => (window as unknown as Invoke).__TAURI_INTERNALS__.invoke(command, args), { command, args }) as Promise<T>;
}

const propertyName = 'Mieszkanie przy długiej ulicy Nadrzecznej 12 m. 34';
const billCategories = ['Czynsz', 'Ogrzewanie', 'Prąd', 'Gaz', 'Woda', 'Internet', 'Ubezpieczenie', 'Podatek od nieruchomości'];
const splitLineCount = 10;
const threeLineSplitName = 'Remont w trzech pozycjach';
const refundPurchaseName = 'Remont kuchni i łazienki przed wynajmem, faktura od wykonawcy';
const refundLineAmount = 99_999_999;
const refundCurrencies = ['EUR', 'USD', 'GBP', 'CHF'];
const openedAccount = { type: 'current', loan_direction: null, counterparty: null, due_date: null, opening_balance: 0, opening_date: '2020-01-01', notes: '' };

interface QuickAddState {
  title?: 'Nowa transakcja' | 'Edytuj transakcję';
  error?: string | RegExp;
  fields?: Locator[];
}

function polishDialog(page: Page) {
  return page.getByRole('dialog', { name: /^(Nowa transakcja|Edytuj transakcję)$/ });
}

function amountField(dialog: Locator) {
  return dialog.getByRole('textbox', { name: /^Kwota\s*(PLN|EUR)$/ });
}

async function measureDialog(dialog: Locator) {
  return dialog.evaluate((element) => {
    const overflows = (inner: Element) => inner.scrollHeight > inner.clientHeight + 1 || inner.scrollWidth > inner.clientWidth + 1;
    const body = element.querySelector('.body')!;
    const list = element.querySelector('.split-lines');
    const bodyBottom = body.getBoundingClientRect().bottom;
    const spilled: string[] = [];
    for (const column of element.querySelectorAll('.column')) {
      const box = column.getBoundingClientRect();
      for (const inner of column.querySelectorAll('*')) {
        const rect = inner.getBoundingClientRect();
        if (rect.width <= 1 || rect.height <= 1 || (inner !== list && list?.contains(inner))) continue;
        if (rect.left < box.left - 4 || rect.right > box.right + 4 || rect.bottom > Math.min(box.bottom, bodyBottom) + 1) {
          spilled.push(`${inner.tagName} ${inner.className} ${inner.textContent?.trim().slice(0, 40)}`);
        }
      }
    }
    return { contentHeight: body.scrollHeight, visibleHeight: body.clientHeight, dialogOverflows: overflows(element), headOverflows: overflows(element.querySelector('.head')!), spilled };
  });
}

async function expectDialogFits(page: Page, dialog: Locator, fields: Locator[], error?: string | RegExp) {
  if (error) await expect(dialog.getByRole('alert')).toHaveText(error);
  else await expect(dialog.getByRole('alert')).toHaveCount(0);
  const layout = await measureDialog(dialog);
  expect(layout.contentHeight).toBeLessThanOrEqual(layout.visibleHeight);
  expect(layout).toMatchObject({ dialogOverflows: false, headOverflows: false, spilled: [] });
  await expectInViewport(page, dialog);
  const visible = [dialog.getByRole('heading', { level: 2 }), dialog.locator('.head').getByRole('button', { name: 'Zamknij', exact: true }), ...fields];
  if (error) visible.push(dialog.getByRole('alert'));
  for (const locator of visible) {
    await expectInViewport(page, locator);
    await expectUncovered(locator);
  }
}

async function expectQuickAddFits(page: Page, { title = 'Nowa transakcja', error, fields = [] }: QuickAddState = {}) {
  const dialog = polishDialog(page);
  await expect(dialog).toHaveAccessibleName(title);
  const always = [
    dialog.getByRole('button', { name: title === 'Nowa transakcja' ? 'Dodaj kolejną' : 'Usuń', exact: true }),
    dialog.getByRole('button', { name: 'Zapisz', exact: true }),
    dialog.getByLabel('Data', { exact: true }),
    amountField(dialog),
  ];
  await expectDialogFits(page, dialog, [...always, ...fields], error);
}

async function expectTwoLinesVisible(list: Locator) {
  const lines = await list.evaluate((element) => ({
    content: element.scrollHeight,
    visible: element.clientHeight,
    sideways: element.scrollWidth - element.clientWidth,
    twoLines: element.children[1].getBoundingClientRect().bottom - element.children[0].getBoundingClientRect().top,
  }));
  expect(lines.sideways).toBeLessThanOrEqual(0);
  expect(lines.visible).toBeGreaterThanOrEqual(lines.twoLines);
  return lines;
}

async function expectOnlyLinesScroll(list: Locator) {
  const lines = await expectTwoLinesVisible(list);
  expect(lines.content).toBeGreaterThan(lines.visible);
}

async function openPolishQuickAdd(page: Page) {
  await page.getByRole('navigation').getByRole('button', { name: /Dodaj/ }).click();
  await expect(polishDialog(page)).toBeVisible();
}

async function closePolishQuickAdd(page: Page) {
  await page.keyboard.press('Escape');
  await expect(polishDialog(page)).toBeHidden();
}

function repeatFields(dialog: Locator) {
  return [dialog.getByLabel('Powtarzaj'), dialog.getByLabel('Ostatnia data (opcjonalnie)'), dialog.getByRole('checkbox', { name: /^Dodawaj automatycznie/ })];
}

async function chooseRepeat(dialog: Locator) {
  const [repeat, until, auto] = repeatFields(dialog);
  await repeat.selectOption({ label: 'Co miesiąc' });
  await until.fill('2099-12-31');
  await auto.check();
  await expect(dialog.getByText('Bez tej opcji aplikacja poprosi o potwierdzenie w widoku Transakcje.')).toBeVisible();
}

async function setUpPolishProperty(page: Page) {
  await startApp(page, 'Polski');
  await goTo(page, 'Ustawienia');
  const toggle = page.getByRole('checkbox', { name: /^Nieruchomości/ });
  await toggle.check();
  await expect(toggle).toBeChecked();
  const pko = await invoke<number>(page, 'create_account', { input: { ...openedAccount, name: 'PKO', currency: 'PLN' } });
  await invoke(page, 'create_account', { input: { ...openedAccount, name: 'Revolut', currency: 'EUR' } });
  const asset = await invoke<number>(page, 'create_asset', {
    input: { kind: 'real_estate', role: 'rental', name: propertyName, purchase_date: null, purchase_price: null, currency: 'PLN', notes: '' },
  });
  const categories = await invoke<{ id: number; name: string; scope: string }[]>(page, 'list_categories');
  const categoryId = (name: string) => categories.find((c) => c.name === name && c.scope === 'property')!.id;
  const today = isoDate(new Date());
  for (const name of billCategories) {
    await invoke(page, 'create_bill_schedule', {
      input: { asset_id: asset, category_id: categoryId(name), frequency: 'monthly', due_day: 31, expected_amount: null, grace_days: 0, active_from: today.slice(0, 7) },
    });
  }
  await invoke(page, 'create_transaction', {
    input: {
      kind: 'expense',
      date: today,
      description: 'Nowa kuchnia',
      account_id: pko,
      to_account_id: null,
      amount: 100_000,
      amount_to: null,
      lines: [{ amount: 100_000, category_id: categoryId('Remonty'), asset_id: asset, increases_asset_value: true }],
    },
  });
  await invoke(page, 'create_transaction', {
    input: {
      kind: 'expense',
      date: today,
      description: threeLineSplitName,
      account_id: pko,
      to_account_id: null,
      amount: 30_000,
      amount_to: null,
      lines: Array.from({ length: 3 }, () => ({ amount: 10_000, category_id: categoryId('Remonty'), asset_id: asset, increases_asset_value: true })),
    },
  });
  return { pko, asset, categoryId };
}

type PolishProperty = Awaited<ReturnType<typeof setUpPolishProperty>>;

async function addRefundPurchase(page: Page, { pko, asset, categoryId }: PolishProperty) {
  const today = isoDate(new Date());
  const accounts: number[] = [];
  for (const currency of refundCurrencies) {
    accounts.push(await invoke<number>(page, 'create_account', { input: { ...openedAccount, name: `Rachunek walutowy na wyjazdy ${currency}`, currency } }));
  }
  const names = ['Remonty', 'Remonty', ...billCategories];
  const total = refundLineAmount * names.length;
  const id = await invoke<number>(page, 'create_transaction', {
    input: {
      kind: 'expense',
      date: today,
      description: refundPurchaseName,
      account_id: pko,
      to_account_id: null,
      amount: total,
      amount_to: null,
      lines: names.map((name) => ({ amount: refundLineAmount, category_id: categoryId(name), asset_id: asset, increases_asset_value: name === 'Remonty' })),
    },
  });
  const { lines } = await invoke<{ lines: { id: number }[] }>(page, 'get_transaction', { id });
  return async (lineAmount: number) => {
    const share = Math.floor(lineAmount / accounts.length);
    const first = lineAmount - share * (accounts.length - 1);
    for (const line of lines) {
      await invoke(page, 'create_refund', {
        input: {
          transaction_id: id,
          line_id: line.id,
          date: today,
          payouts: accounts.map((account_id, i) => ({ account_id, amount: i === 0 ? first : share, received: share })),
        },
        today,
      });
    }
  };
}

function purchaseFields(dialog: Locator) {
  return ['Nazwa', 'Data zakupu', 'Kwota zakupu', 'Zostało do zwrotu', 'Suma zwrotu'].map((label) => dialog.getByLabel(label, { exact: true }));
}

async function refundFormNeverScrolls(page: Page) {
  await polishDialog(page).getByRole('button', { name: 'Zwrot', exact: true }).click();
  const form = page.getByRole('dialog', { name: 'Zwrot zakupu' });
  const category = form.getByLabel('Kategoria do zwrotu', { exact: true });
  const left = form.getByLabel('Zostało do zwrotu', { exact: true });
  const total = form.getByLabel('Suma zwrotu', { exact: true });
  const addAccount = form.getByRole('button', { name: /Dodaj konto/ });
  const save = form.getByRole('button', { name: 'Zapisz', exact: true });
  const fields = [
    ...purchaseFields(form),
    category,
    form.getByLabel('Data zwrotu', { exact: true }),
    form.getByRole('button', { name: 'Anuluj', exact: true }),
    save,
  ];
  await expect(category.locator('option')).toHaveCount(splitLineCount + 1);
  await expect(left).toHaveValue('–');
  await category.selectOption({ index: 1 });
  await expect(left).toHaveValue(/^499\s999,99\szł$/);
  await expect(form.getByLabel('Kwota na konto 1', { exact: true })).toHaveValue('499999,99');
  for (const [i, currency] of refundCurrencies.entries()) {
    if (i > 0) await addAccount.click();
    const payout = form.getByLabel(`Kwota na konto ${i + 1}`, { exact: true });
    if (i > 0) await expect(payout).toHaveValue('');
    await payout.fill('9999999.99');
    const select = form.getByLabel(`Konto ${i + 1}`, { exact: true });
    const received = form.getByLabel(`Otrzymano na konto ${i + 1} (${currency})`);
    await select.selectOption({ label: `Rachunek walutowy na wyjazdy ${currency} · ${currency}` });
    await received.fill('9999999.99');
    fields.push(select, payout, received, form.getByRole('button', { name: `Usuń konto ${i + 1} z tego zwrotu` }));
  }
  await expect(addAccount).toHaveCount(0);
  await expect(total).toHaveValue(/^39\s999\s999,96\szł$/);
  await save.click();
  await expectDialogFits(page, form, fields, /^Z kategorii „Remonty” można zwrócić najwyżej 499\s999,99\szł\.$/);
  await page.keyboard.press('Escape');
  await expect(form).toHaveCount(0);
}

async function refundDetailsNeverScroll(page: Page) {
  await polishDialog(page).getByRole('button', { name: /^Zwrócono/ }).click();
  const details = page.getByRole('dialog', { name: 'Szczegóły zwrotu' });
  const accountFields = refundCurrencies.flatMap((currency, i) =>
    [`Konto ${i + 1}`, `Kwota na konto ${i + 1}`, `Otrzymano na konto ${i + 1} (${currency})`].map((label) => details.getByLabel(label, { exact: true })),
  );
  const refundCount = 2 * splitLineCount;
  const next = details.getByRole('button', { name: 'Następny zwrot' });
  const foot = details.locator('.foot');
  for (const [i, position] of [`1 z ${refundCount}`, `2 z ${refundCount}`].entries()) {
    if (i > 0) await next.click();
    await expect(details.getByRole('status')).toHaveText(position);
    await expect(details.getByLabel('Zwrócona kategoria', { exact: true })).toHaveValue(billCategories.at(-1 - i)!);
    await expect(details.getByLabel(/^Kwota na konto \d$/)).toHaveCount(refundCurrencies.length);
    await expectDialogFits(page, details, [
      next,
      details.getByRole('button', { name: 'Poprzedni zwrot' }),
      ...purchaseFields(details),
      details.getByLabel('Zwrócona kategoria', { exact: true }),
      details.getByLabel('Data zwrotu', { exact: true }),
      ...accountFields,
      foot.getByRole('button', { name: 'Usuń zwrot', exact: true }),
      foot.getByRole('button', { name: 'Otwórz zakup', exact: true }),
      foot.getByRole('button', { name: 'Zamknij', exact: true }),
    ]);
  }
  await page.keyboard.press('Escape');
  await expect(details).toHaveCount(0);
}

async function refundDialogsNeverScroll(page: Page, property: PolishProperty) {
  const addRefund = await addRefundPurchase(page, property);
  const dialog = polishDialog(page);
  const list = dialog.locator('.split-lines');
  const refund = dialog.getByRole('button', { name: 'Zwrot', exact: true });
  const refunded = dialog.getByRole('button', { name: /^Zwrócono/ });
  const partly = 50_000_000;
  for (const amount of [0, partly, refundLineAmount - partly]) {
    if (amount > 0) await addRefund(amount);
    await goTo(page, 'Konta i kursy');
    await goTo(page, 'Transakcje');
    await page.locator('button.row:not(.refund)', { hasText: refundPurchaseName }).click();
    await expect(refunded).toHaveCount(amount > 0 ? 1 : 0);
    if (amount === partly) await refundFormNeverScrolls(page);
    if (amount === refundLineAmount - partly) {
      await expect(refund).toBeDisabled();
      await refundDetailsNeverScroll(page);
    }
    await chooseRepeat(dialog);
    await dialog.getByLabel('Kwota pozycji 1', { exact: true }).fill('1');
    if (amount > 0) await amountField(dialog).fill(((refundLineAmount * (splitLineCount - 1) + 100) / 100).toFixed(2));
    await dialog.getByRole('button', { name: 'Zapisz', exact: true }).click();
    const fields = [refund, list, dialog.getByRole('button', { name: /Dodaj pozycję/ }), dialog.getByText(/^Do przypisania:/), ...repeatFields(dialog), dialog.locator('.pays-bill')];
    if (amount > 0) fields.push(refunded, dialog.getByText('Pozycji ze zwrotem nie można usunąć.', { exact: true }));
    await expectQuickAddFits(page, {
      title: 'Edytuj transakcję',
      error: amount > 0 ? /^Kwota pozycji „Remonty” nie może być niższa niż zwrócona kwota: \d{3}\s\d{3},\d{2}\szł\.$/ : 'Suma pozycji nie zgadza się z kwotą.',
      fields,
    });
    await expectOnlyLinesScroll(list);
    await closePolishQuickAdd(page);
  }
}

async function quickAddNeverScrolls(page: Page, size: { width: number; height: number }) {
  const property = await setUpPolishProperty(page);
  await page.setViewportSize(size);
  const dialog = polishDialog(page);
  const save = dialog.getByRole('button', { name: 'Zapisz', exact: true });
  const amount = amountField(dialog);
  const valueCheckbox = dialog.getByRole('checkbox', { name: /^Zwiększa wartość nieruchomości/ });
  const amountError = 'Podaj kwotę.';

  await openPolishQuickAdd(page);
  await dialog.getByRole('combobox', { name: /^Nieruchomość/ }).selectOption({ label: propertyName });
  await dialog.getByRole('button', { name: 'Remonty', exact: true }).click();
  await expect(dialog.locator('.chips .chip:not(.plus)')).toHaveCount(8);
  await expect(dialog.getByLabel('Pozostałe kategorie')).toBeVisible();
  await valueCheckbox.check();
  await expectQuickAddFits(page, { fields: [valueCheckbox] });
  await chooseRepeat(dialog);
  await expectQuickAddFits(page, { fields: [valueCheckbox, ...repeatFields(dialog)] });
  await save.click();
  await expectQuickAddFits(page, { error: amountError, fields: [valueCheckbox, ...repeatFields(dialog)] });

  await amount.fill('1000');
  await dialog.getByRole('button', { name: 'Podziel na pozycje' }).click();
  for (let n = 2; n <= splitLineCount; n++) {
    if (n > 2) await dialog.getByRole('button', { name: /Dodaj pozycję/ }).click();
    await dialog.getByLabel(`Nieruchomość pozycji ${n}`, { exact: true }).selectOption({ label: propertyName });
    await dialog.getByLabel(`Kategoria pozycji ${n}`, { exact: true }).selectOption({ label: billCategories[n - 2] ?? 'Remonty' });
    await dialog.getByLabel(`Kwota pozycji ${n}`, { exact: true }).fill('10');
  }
  await save.click();
  const list = dialog.locator('.split-lines');
  const paysBill = dialog.locator('.pays-bill');
  await expect(paysBill).toContainText('(+5)');
  await expectQuickAddFits(page, {
    error: 'Suma pozycji nie zgadza się z kwotą.',
    fields: [list, dialog.getByRole('button', { name: /Dodaj pozycję/ }), dialog.getByText(/^Do przypisania:/), dialog.getByLabel('Z konta'), ...repeatFields(dialog), paysBill],
  });
  await expectOnlyLinesScroll(list);
  await closePolishQuickAdd(page);

  await openPolishQuickAdd(page);
  await dialog.getByRole('tab', { name: 'Transfer' }).click();
  await dialog.getByLabel('Z konta').selectOption({ label: 'Revolut · EUR' });
  await dialog.getByLabel('Na konto').selectOption({ label: 'PKO · PLN' });
  await chooseRepeat(dialog);
  const amountTo = dialog.getByLabel(/^Kwota na koncie docelowym \(PLN\)/);
  await amount.fill('100');
  await amountTo.fill('430');
  await expect(dialog.getByText(/^Kurs wymiany: /)).toBeVisible();
  await save.click();
  await expectQuickAddFits(page, {
    error: 'Brak kursu dla waluty tego konta. Dodaj kurs w zakładce Konta i kursy.',
    fields: [dialog.getByLabel('Z konta'), dialog.getByLabel('Na konto'), ...repeatFields(dialog), amountTo],
  });
  await closePolishQuickAdd(page);

  await goTo(page, 'Transakcje');
  await page.getByRole('button', { name: /Nowa kuchnia/ }).click();
  await expect(valueCheckbox).toBeChecked();
  await chooseRepeat(dialog);
  await amount.fill('');
  await save.click();
  await expectQuickAddFits(page, {
    title: 'Edytuj transakcję',
    error: amountError,
    fields: [dialog.getByRole('button', { name: 'Zwrot', exact: true }), valueCheckbox, ...repeatFields(dialog)],
  });
  await closePolishQuickAdd(page);

  await page.getByRole('button', { name: new RegExp(threeLineSplitName) }).click();
  await chooseRepeat(dialog);
  await expectQuickAddFits(page, {
    title: 'Edytuj transakcję',
    fields: [
      dialog.getByRole('button', { name: 'Zwrot', exact: true }),
      list,
      dialog.getByRole('button', { name: /Dodaj pozycję/ }),
      dialog.getByText(/^Do przypisania:/),
      ...repeatFields(dialog),
    ],
  });
  await expectTwoLinesVisible(list);
  await closePolishQuickAdd(page);

  await refundDialogsNeverScroll(page, property);
}

test('TX-23 at 1280x650 Quick add, the edit dialog and the refund dialogs never scroll, only a long list of lines does (TST-042, BBB-101)', async ({ page }) => {
  await quickAddNeverScrolls(page, { width: 1280, height: 650 });
});

test('TX-24 at the minimum window 960x640 Quick add, the edit dialog and the refund dialogs never scroll, only a long list of lines does (TST-042, BBB-101)', async ({ page }) => {
  await quickAddNeverScrolls(page, { width: 960, height: 640 });
});

test('GEN-14 the real window opens inside the screen work area with the KPI bar, Settings and quick-add Save visible (TST-010)', async ({ page }) => {
  const geometry = await page.evaluate(() => ({
    screenX: window.screenX,
    screenY: window.screenY,
    outerWidth: window.outerWidth,
    outerHeight: window.outerHeight,
    innerWidth: window.innerWidth,
    innerHeight: window.innerHeight,
    availLeft: (screen as Screen & { availLeft: number }).availLeft,
    availTop: (screen as Screen & { availTop: number }).availTop,
    availWidth: screen.availWidth,
    availHeight: screen.availHeight,
    devicePixelRatio: window.devicePixelRatio,
  }));
  test.info().annotations.push({ type: 'window', description: JSON.stringify(geometry) });
  expect(geometry.screenY + geometry.outerHeight).toBeLessThanOrEqual(geometry.availTop + geometry.availHeight + 1);
  expect(geometry.screenX).toBeGreaterThanOrEqual(geometry.availLeft - 1);
  expect(geometry.screenX + geometry.outerWidth).toBeLessThanOrEqual(geometry.availLeft + geometry.availWidth + 1);

  await startWithAccount(page);
  await expect(page.getByRole('status')).toHaveCount(0);
  const kpiBar = page.locator('header').filter({ has: page.locator('.kpi') });
  await expect(kpiBar).toBeVisible();
  await expectInViewport(page, kpiBar);
  const settings = page.getByRole('navigation').getByRole('link', { name: 'Settings', exact: true });
  await expect(settings).toBeVisible();
  await expectInViewport(page, settings);
  await expectUncovered(settings);

  await openExpense(page);
  const save = quickAdd(page).getByRole('button', { name: 'Save', exact: true });
  await expect(save).toBeVisible();
  await expectInViewport(page, save);
  await expectUncovered(save);
  expect(await page.evaluate(() => window.scrollY)).toBe(0);
});

const quickAddTexts = {
  English: {
    dialog: 'New transaction',
    add: /Add/,
    save: 'Save',
    next: 'Add another',
    close: 'Close',
    hints: ['Enter saves', 'adds another', 'Esc'],
  },
  Polski: {
    dialog: 'Nowa transakcja',
    add: /Dodaj/,
    save: 'Zapisz',
    next: 'Dodaj kolejną',
    close: 'Zamknij',
    hints: ['Enter zapisuje', 'dodaje kolejną', 'Esc'],
  },
};

async function startPolishWithAccount(page: Page) {
  await startApp(page, 'Polski');
  await page.getByRole('button', { name: 'Nowe konto' }).click();
  const form = page.getByRole('form', { name: 'Nowe konto' });
  await form.getByLabel('Nazwa').fill('PKO');
  await form.getByRole('button', { name: 'Zapisz' }).click();
  await expect(form).toBeHidden();
}

async function expectOneLine(locator: Locator) {
  const layout = await locator.evaluate((element) => {
    const range = document.createRange();
    range.selectNodeContents(element);
    const centers = [...range.getClientRects()].filter((rect) => rect.width > 0 && rect.height > 0).map((rect) => rect.top + rect.height / 2);
    return {
      boxes: centers.length,
      spread: Math.max(...centers) - Math.min(...centers),
      clippedX: element.scrollWidth - element.clientWidth,
      clippedY: element.scrollHeight - element.clientHeight,
    };
  });
  expect(layout.boxes).toBeGreaterThan(0);
  expect(layout.spread).toBeLessThanOrEqual(3);
  expect(layout.clippedX).toBeLessThanOrEqual(1);
  expect(layout.clippedY).toBeLessThanOrEqual(1);
}

async function quickAddFooterShowsShortcutsOnButtons(page: Page, language: 'English' | 'Polski') {
  const texts = quickAddTexts[language];
  if (language === 'English') await startWithAccount(page);
  else await startPolishWithAccount(page);
  await expect(page.getByRole('status')).toHaveCount(0);

  for (const size of [{ width: 1280, height: 672 }, { width: 960, height: 640 }]) {
    await page.setViewportSize(size);
    await page.getByRole('navigation').getByRole('button', { name: texts.add }).click();
    const dialog = page.getByRole('dialog', { name: texts.dialog });
    await expect(dialog).toBeVisible();

    const save = dialog.getByRole('button', { name: texts.save, exact: true });
    const next = dialog.getByRole('button', { name: texts.next, exact: true });
    const close = dialog.getByRole('button', { name: texts.close, exact: true });
    await expect(save).toHaveText(`${texts.save} (Enter)`);
    await expect(next).toHaveText(`${texts.next} (Ctrl+Enter)`);
    await expect(save).toHaveAttribute('aria-keyshortcuts', 'Enter');
    await expect(next).toHaveAttribute('aria-keyshortcuts', 'Control+Enter');

    const foot = dialog.locator('.foot');
    expect(await foot.evaluate((element) => element.textContent!.replace(/\s+/g, ''))).toBe(`${texts.next}(Ctrl+Enter)${texts.save}(Enter)`.replace(/\s+/g, ''));
    await expect(foot.locator('.hint')).toHaveCount(0);
    for (const hint of texts.hints) await expect(dialog).not.toContainText(hint);

    const closeHeight = (await close.boundingBox())!.height;
    for (const button of [save, next]) {
      await expectOneLine(button);
      expect((await button.boundingBox())!.height).toBeLessThanOrEqual(closeHeight + 1);
      await expectInViewport(page, button);
      await expectUncovered(button);
    }
    const saveBox = (await save.boundingBox())!;
    const nextBox = (await next.boundingBox())!;
    expect(nextBox.x + nextBox.width).toBeLessThanOrEqual(saveBox.x + 0.5);

    await page.keyboard.press('Escape');
    await expect(dialog).toBeHidden();
  }
}

test('TX-29 quick add in English shows the shortcuts on the buttons, one line each, and no hint line at 1280x672 and 960x640 (TST-018)', async ({ page }) => {
  await quickAddFooterShowsShortcutsOnButtons(page, 'English');
});

test('TX-29b quick add in Polish shows the shortcuts on the buttons, one line each, and no hint line at 1280x672 and 960x640 (TST-018)', async ({ page }) => {
  await quickAddFooterShowsShortcutsOnButtons(page, 'Polski');
});

test('MOD-04 Settings shows Exchange rates with the NBP toggle in the Modules card, not in CSV export (TST-019)', async ({ page }) => {
  await startWithAccount(page);
  await goTo(page, 'Settings');
  const card = (heading: string) => page.locator('section').filter({ has: page.getByRole('heading', { level: 2, name: heading, exact: true }) });
  const modules = card('Modules');
  const csvExport = card('Export to CSV');
  await expect(modules).toHaveCount(1);
  await expect(csvExport).toHaveCount(1);

  const ratesHeading = modules.getByRole('heading', { name: 'Exchange rates', exact: true });
  const nbpToggle = modules.getByRole('checkbox', { name: /Fetch NBP rates automatically on start/ });
  await expect(ratesHeading).toBeVisible();
  await expect(nbpToggle).toBeVisible();
  const modulesHeadingBox = (await modules.getByRole('heading', { name: 'Modules', exact: true }).boundingBox())!;
  const ratesHeadingBox = (await ratesHeading.boundingBox())!;
  const nbpToggleBox = (await nbpToggle.boundingBox())!;
  expect(ratesHeadingBox.y).toBeGreaterThan(modulesHeadingBox.y);
  expect(nbpToggleBox.y).toBeGreaterThan(ratesHeadingBox.y);

  await expect(csvExport.getByRole('heading', { name: 'Exchange rates' })).toHaveCount(0);
  await expect(csvExport.getByRole('checkbox', { name: /NBP/ })).toHaveCount(0);
  await expect(page.getByRole('heading', { name: 'Exchange rates', exact: true })).toHaveCount(1);
  await expect(page.getByRole('checkbox', { name: /NBP/ })).toHaveCount(1);
});

function kpiBar(page: Page) {
  return page.locator('header').filter({ has: page.locator('.kpi') });
}

async function measureKpiBar(page: Page) {
  await expect(kpiBar(page)).toBeVisible();
  return kpiBar(page).evaluate((header) => {
    const headerBox = header.getBoundingClientRect();
    const items = [...header.querySelectorAll('.month, .kpi')].map((element) => element.getBoundingClientRect());
    const centers = items.map((box) => box.top + box.height / 2);
    const values = [...header.querySelectorAll('.kpi .value')];
    return {
      height: headerBox.height,
      items: items.length,
      centerSpread: Math.max(...centers) - Math.min(...centers),
      outsideHeader: items.filter((box) => box.left < headerBox.left - 0.5 || box.right > headerBox.right + 0.5 || box.top < headerBox.top - 0.5 || box.bottom > headerBox.bottom + 0.5).length,
      outsideViewport: items.filter((box) => box.left < 0 || box.right > window.innerWidth + 0.5).length,
      clippedValues: values.filter((element) => element.scrollWidth > element.clientWidth + 1).length,
      headerOverflow: header.scrollWidth - header.clientWidth,
      pageOverflow: document.documentElement.scrollWidth - window.innerWidth,
    };
  });
}

async function addLongKpiValues(page: Page) {
  await createAccount(page, { name: 'Big', balance: '123456789' });
  await expect(page.getByRole('form', { name: 'New account' })).toBeHidden();
  await addTransaction(page, { kind: 'Income', amount: '9876543.21', category: 'Salary', description: 'Big income' });
  await addTransaction(page, { amount: '1234567.89', category: 'Food', description: 'Big expense' });
  await expect(kpi(page, 'Net worth')).toContainText('132,099,764');
  await expect(kpi(page, 'Income')).toContainText('9,876,543');
  await expect(kpi(page, 'Expenses')).toContainText('1,234,568');
  const kpiChange = (name: string) => page.locator('header .kpi').filter({ has: page.locator('.name', { hasText: new RegExp(`^${name}$`) }) }).locator('small.change');
  await expect(kpiChange('Net worth')).not.toHaveText(/^\D*0\D*$/);
  await expect(kpi(page, 'Cash')).toContainText('132,099,764');
  await expect(kpiChange('Cash')).not.toHaveText(/^\D*0\D*$/);
}

test('KPI-06 at 1280x672 the KPI bar stays one row with a 9-digit net worth, and at 960x640 with the Budget module and a long month name too (TST-020, TST-079)', async ({ page }) => {
  await startWithAccount(page);
  await expect(page.getByRole('status')).toHaveCount(0);
  await page.setViewportSize({ width: 1280, height: 672 });
  const short = await measureKpiBar(page);
  test.info().annotations.push({ type: 'short values', description: JSON.stringify(short) });
  expect(short.items).toBeGreaterThan(1);
  expect(short.centerSpread).toBeLessThanOrEqual(4);

  await addLongKpiValues(page);
  const long = await measureKpiBar(page);
  test.info().annotations.push({ type: 'long values', description: JSON.stringify(long) });
  expect(long.items).toBe(short.items);
  expect(long.centerSpread).toBeLessThanOrEqual(4);
  expect(long.height).toBeLessThanOrEqual(short.height + 2);
  expect(long.outsideHeader).toBe(0);
  expect(long.clippedValues).toBe(0);
  expect(long.headerOverflow).toBeLessThanOrEqual(1);
  expect(long.pageOverflow).toBeLessThanOrEqual(0);

  await enableBudget(page);
  await goTo(page, 'Summary');
  await expect(page.locator('header .kpi .name', { hasText: 'Left in budget' })).toHaveCount(1);
  const budget = await measureKpiBar(page);
  await page.setViewportSize({ width: 960, height: 640 });
  const steps = (new Date().getMonth() - 8 + 12) % 12;
  for (let step = 0; step < steps; step++) await page.getByRole('button', { name: 'Previous month', exact: true }).click();
  await expect(periodSelect(page).locator('option:checked')).toHaveText(/^September \d{4}$/);
  const narrow = await measureKpiBar(page);
  test.info().annotations.push({ type: '960x640 with Budget and September', description: JSON.stringify({ budget, narrow }) });
  expect(narrow.items).toBe(budget.items);
  expect(narrow.items).toBe(short.items + 1);
  expect(narrow.centerSpread).toBeLessThanOrEqual(4);
  expect(narrow.height).toBeLessThanOrEqual(short.height + 2);
  expect(narrow.outsideHeader).toBe(0);
  expect(narrow.outsideViewport).toBe(0);
  expect(narrow.clippedValues).toBe(0);
  expect(narrow.headerOverflow).toBeLessThanOrEqual(1);
  expect(narrow.pageOverflow).toBeLessThanOrEqual(0);
});

test('KPI-07 at 960x640 the KPI bar with a 9-digit net worth does not overflow or cut anything off (TST-020)', async ({ page }) => {
  await startWithAccount(page);
  await addLongKpiValues(page);
  await page.setViewportSize({ width: 960, height: 640 });
  const long = await measureKpiBar(page);
  test.info().annotations.push({ type: 'long values', description: JSON.stringify(long) });
  expect(long.items).toBeGreaterThan(1);
  expect(long.pageOverflow).toBeLessThanOrEqual(0);
  expect(long.headerOverflow).toBeLessThanOrEqual(1);
  expect(long.outsideHeader).toBe(0);
  expect(long.outsideViewport).toBe(0);
  expect(long.clippedValues).toBe(0);

  await goTo(page, 'Summary');
  await expect(page.locator('.kpis .flows .period')).toBeVisible();
  const summaryBar = await measureKpiBar(page);
  expect(summaryBar.centerSpread).toBeLessThanOrEqual(4);
  expect(summaryBar.outsideHeader).toBe(0);
  expect(summaryBar.outsideViewport).toBe(0);
  expect(summaryBar.clippedValues).toBe(0);
  const blocks = page.locator('.kpis > .kpi');
  await expect(blocks).toHaveCount(2);
  const layout = await page.locator('.kpis').evaluate((row) => {
    const box = (element: Element) => element.getBoundingClientRect();
    const rows = (elements: Element[]) => elements.map(box).map(({ left, right, top, bottom, height }) => ({ left, right, top, bottom, height }));
    return {
      blocks: rows([...row.querySelectorAll(':scope > .kpi')]),
      flows: rows([...row.querySelectorAll('.flows .flow')]),
      clipped: [...row.querySelectorAll<HTMLElement>('.label, .big')].filter((element) => element.scrollWidth > element.clientWidth + 1).length,
    };
  });
  test.info().annotations.push({ type: 'Summary at 960x640', description: JSON.stringify({ summaryBar, layout }) });
  for (let i = 1; i < layout.blocks.length; i++) {
    expect(Math.abs(layout.blocks[i].top - layout.blocks[0].top)).toBeLessThanOrEqual(1);
    expect(Math.abs(layout.blocks[i].height - layout.blocks[0].height)).toBeLessThanOrEqual(1);
    expect(layout.blocks[i].left).toBeGreaterThanOrEqual(layout.blocks[i - 1].right);
  }
  expect(layout.flows).toHaveLength(3);
  const [income, expenses, balance] = layout.flows;
  expect(expenses.top).toBeGreaterThanOrEqual(income.bottom);
  expect(Math.abs(expenses.left - income.left)).toBeLessThanOrEqual(1);
  expect(balance.left).toBeGreaterThanOrEqual(Math.max(income.right, expenses.right));
  expect(Math.abs(balance.top - income.top)).toBeLessThanOrEqual(1);
  expect(layout.blocks[layout.blocks.length - 1].right).toBeLessThanOrEqual(960);
  expect(layout.clipped).toBe(0);
});
