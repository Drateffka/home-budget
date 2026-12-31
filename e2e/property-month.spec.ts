import { test, expect } from './fixtures';
import { fillTransaction, goTo, isoDate, periodSelect, quickAdd, startWithAccount, type TransactionData } from './helpers';
import type { Locator, Page } from '@playwright/test';

type Language = 'en' | 'pl';
type Role = 'rental' | 'own_use';

const texts = {
  en: {
    nav: 'Properties',
    dashboard: 'Summary',
    settings: 'Settings',
    toggle: /^Properties/,
    rental: 'Rental',
    ownUse: 'Own use',
    disposedGroup: 'Sold and handed over',
    summary: 'Month summary',
    rentalIncome: 'Rental income',
    rentalCosts: 'Rental costs',
    rentalResult: 'Rental result',
    costOfLiving: 'Cost of living',
    costsHint: 'excluding capital outlays',
    monthPrefix: 'Month: ',
    outlays: 'Outlays',
    total: 'Total',
    average: 'Average',
    actions: 'Actions',
    income: 'Income',
    costs: 'Costs',
    result: 'Result',
    note: /^Amounts for the selected month in the base currency.*capital outlays/,
    prev: 'Previous month',
    next: 'Next month',
    edit: (name: string) => `Edit: ${name}`,
    undoHandOver: (name: string) => `Undo hand-over: ${name}`,
    handOverTitle: 'Hand over property',
    handOverDate: 'Hand-over date',
    handOverSubmit: 'Hand over',
    handedOver: (name: string) => `Handed over: ${name}.`,
    undone: (name: string) => `Undone: ${name}. The property is back on the list.`,
    property: /^Property/,
    add: /Add/,
    save: 'Save',
    months: ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December'],
  },
  pl: {
    nav: 'Nieruchomości',
    dashboard: 'Podsumowanie',
    settings: 'Ustawienia',
    toggle: /^Nieruchomości/,
    rental: 'Na wynajem',
    ownUse: 'Do własnego użytku',
    disposedGroup: 'Sprzedane i przekazane',
    summary: 'Podsumowanie miesiąca',
    rentalIncome: 'Przychody z najmu',
    rentalCosts: 'Koszty najmu',
    rentalResult: 'Wynik najmu',
    costOfLiving: 'Koszt utrzymania',
    costsHint: 'bez nakładów inwestycyjnych',
    monthPrefix: 'Miesiąc: ',
    outlays: 'Nakłady',
    total: 'Razem',
    average: 'Średnio',
    actions: 'Akcje',
    income: 'Przychody',
    costs: 'Koszty',
    result: 'Wynik',
    note: /^Kwoty za wybrany miesiąc w walucie bazowej.*nakłady inwestycyjne/,
    prev: 'Poprzedni miesiąc',
    next: 'Następny miesiąc',
    edit: (name: string) => `Edytuj: ${name}`,
    undoHandOver: (name: string) => `Cofnij przekazanie: ${name}`,
    handOverTitle: 'Przekaż nieruchomość',
    handOverDate: 'Data przekazania',
    handOverSubmit: 'Przekaż',
    handedOver: (name: string) => `Przekazano: ${name}.`,
    undone: (name: string) => `Cofnięto: ${name}. Nieruchomość wróciła na listę.`,
    property: /^Nieruchomość(?! pozycji)/,
    add: /Dodaj/,
    save: 'Zapisz',
    months: ['Styczeń', 'Luty', 'Marzec', 'Kwiecień', 'Maj', 'Czerwiec', 'Lipiec', 'Sierpień', 'Wrzesień', 'Październik', 'Listopad', 'Grudzień'],
  },
};

type Invoke = { __TAURI_INTERNALS__: { invoke: (cmd: string, args: unknown) => Promise<unknown> } };

async function invoke<T>(page: Page, command: string, args: Record<string, unknown> = {}): Promise<T> {
  return page.evaluate(({ command, args }) => (window as unknown as Invoke).__TAURI_INTERNALS__.invoke(command, args), { command, args }) as Promise<T>;
}

const now = new Date();

function day(monthOffset: number, dayOfMonth: number) {
  return isoDate(new Date(now.getFullYear(), now.getMonth() + monthOffset, dayOfMonth));
}

const today = isoDate(now);
const firstDay = day(0, 1);
function monthLabel(offset: number, language: Language = 'en') {
  const date = new Date(now.getFullYear(), now.getMonth() + offset, 1);
  return `${texts[language].months[date.getMonth()]} ${date.getFullYear()}`;
}

function normalise(text: string) {
  return text.replace(/\s+/g, ' ').trim();
}

interface Ids {
  account: number;
  category: (name: string, kind?: 'expense' | 'income') => number;
}

async function ids(page: Page, accountName = 'PKO'): Promise<Ids> {
  const accounts = await invoke<{ id: number; name: string }[]>(page, 'list_accounts', { month: today.slice(0, 7) });
  const categories = await invoke<{ id: number; name: string; kind: string }[]>(page, 'list_categories');
  return {
    account: accounts.find((a) => a.name === accountName)!.id,
    category: (name, kind = 'expense') => categories.find((c) => c.name === name && c.kind === kind)!.id,
  };
}

async function createProperty(page: Page, name: string, role: Role = 'rental', kind: 'real_estate' | 'other' = 'real_estate') {
  return invoke<number>(page, 'create_asset', {
    input: { kind, role, name, purchase_date: null, purchase_price: null, currency: 'PLN', notes: '' },
  });
}

async function createCategory(page: Page, kind: 'income' | 'expense', name: string, expenseClass: 'operating' | 'capital' | null = null) {
  return invoke<number>(page, 'create_category', { kind, name, expenseClass, scope: kind === 'expense' ? 'property' : 'general' });
}

interface Line {
  amount: number;
  category: number;
  asset: number | null;
}

async function record(page: Page, kind: 'income' | 'expense', account: number, date: string, description: string, lines: Line[]) {
  return invoke<number>(page, 'create_transaction', {
    input: {
      kind,
      date,
      description,
      account_id: account,
      to_account_id: null,
      amount: lines.reduce((sum, l) => sum + l.amount, 0),
      amount_to: null,
      lines: lines.map((l) => ({ amount: l.amount, category_id: l.category, asset_id: l.asset })),
    },
  });
}

async function setModule(page: Page, on: boolean, language: Language = 'en') {
  await goTo(page, texts[language].settings);
  const toggle = page.getByRole('checkbox', { name: texts[language].toggle });
  if (on) await toggle.check();
  else await toggle.uncheck();
  await expect(toggle).toBeChecked({ checked: on });
}

async function openProperties(page: Page, language: Language = 'en') {
  await goTo(page, texts[language].dashboard);
  await goTo(page, texts[language].nav);
  await expect(page.getByRole('heading', { level: 1, name: texts[language].nav, exact: true })).toBeVisible();
}

async function startEnglish(page: Page) {
  await startWithAccount(page);
  await setModule(page, true);
  return ids(page);
}

function group(page: Page, name: string) {
  return page.getByRole('region', { name, exact: true });
}

function row(scope: Locator, name: string, language: Language = 'en') {
  return scope.getByRole('row').filter({ has: scope.page().getByRole('button', { name: texts[language].edit(name), exact: true }) });
}

interface GridLine {
  name: string;
  property: boolean;
  months: string[];
  picked: string | null;
  total: string;
  average: string;
  outlays: string;
}

async function gridLines(page: Page, groupName: string): Promise<GridLine[]> {
  return group(page, groupName).locator('table.grid').evaluate((table) => {
    const clean = (text: string | null) => (text ?? '').replace(/\s+/g, ' ').trim();
    const heads = [...table.querySelectorAll('thead th')];
    const pickedIndex = heads.findIndex((th) => th.getAttribute('aria-current') === 'date') - 1;
    return [...table.querySelectorAll('tbody tr, tfoot tr')].map((tr) => {
      const head = tr.querySelector('th')!;
      const cells = [...tr.querySelectorAll('td.num')].map((cell) => clean(cell.textContent));
      const months = cells.slice(0, cells.length - 3);
      return {
        name: clean((head.querySelector('a.name') ?? head).textContent),
        property: tr.classList.contains('property-row'),
        months,
        picked: pickedIndex >= 0 ? months[pickedIndex] : null,
        total: cells[cells.length - 3],
        average: cells[cells.length - 2],
        outlays: cells[cells.length - 1],
      };
    });
  });
}

function figures(line: GridLine | undefined) {
  return line ? { picked: line.picked, total: line.total, average: line.average, outlays: line.outlays } : null;
}

async function propertyLines(page: Page, groupName: string, name: string) {
  const lines = await gridLines(page, groupName);
  const start = lines.findIndex((line) => line.property && line.name === name);
  const rest = lines.slice(start + 1);
  const end = rest.findIndex((line) => line.property || line.name === texts.en.total);
  return { row: lines[start], details: end === -1 ? rest : rest.slice(0, end) };
}

async function rowFigures(page: Page, groupName: string, name: string) {
  return figures((await propertyLines(page, groupName, name)).row);
}

async function detailFigures(page: Page, groupName: string, name: string) {
  const { details } = await propertyLines(page, groupName, name);
  return Object.fromEntries(details.map((line) => [line.name, figures(line)]));
}

async function totalFigures(page: Page, groupName: string) {
  return figures((await gridLines(page, groupName)).find((line) => !line.property && line.name === texts.en.total));
}

async function expand(page: Page, name: string) {
  await page.getByRole('button', { name: `Expand ${name}`, exact: true }).click();
  await expect(page.getByRole('button', { name: `Collapse ${name}`, exact: true })).toBeVisible();
}

async function shortMonths(page: Page, count: number) {
  return page.evaluate((count) => {
    const now = new Date();
    return Array.from({ length: count }, (_, i) => new Intl.DateTimeFormat('en-GB', { month: 'short' }).format(new Date(now.getFullYear(), now.getMonth() - count + 1 + i, 1)).replace('.', ''));
  }, count);
}

const dash = Array.from({ length: 12 }, () => '–');

function only(last: string) {
  return [...dash.slice(1), last];
}

function summary(page: Page, language: Language = 'en') {
  return page.getByRole('region', { name: texts[language].summary, exact: true });
}

async function cards(page: Page, language: Language = 'en'): Promise<Record<string, string>> {
  const region = summary(page, language);
  if ((await region.count()) === 0) return {};
  const entries = await region.locator(':scope > *').evaluateAll((items) =>
    items.map((item) => [...item.children].map((child) => (child as HTMLElement).innerText)),
  );
  return Object.fromEntries(entries.map((parts) => [normalise(parts[0] ?? ''), normalise(parts[1] ?? '')]));
}

async function cardHint(page: Page, label: string, language: Language = 'en') {
  const entries = await summary(page, language)
    .locator(':scope > *')
    .evaluateAll((items) => items.map((item) => [...item.children].map((child) => (child as HTMLElement).innerText)));
  const found = entries.find((parts) => normalise(parts[0] ?? '') === label);
  return found ? normalise(found.slice(2).join(' ')) : null;
}

function shownMonth(page: Page) {
  return periodSelect(page).locator('option:checked');
}

async function openQuickAdd(page: Page, language: Language = 'en') {
  await page.getByRole('navigation').getByRole('button', { name: texts[language].add }).click();
  const dialog = quickAdd(page);
  await expect(dialog).toBeVisible();
  return dialog;
}

async function saveWithProperty(page: Page, dialog: Locator, tx: TransactionData, property: string) {
  await dialog.getByRole('combobox', { name: texts.en.property }).selectOption({ label: property });
  await fillTransaction(page, tx);
  await dialog.getByRole('button', { name: texts.en.save, exact: true }).click();
  await expect(dialog).toBeHidden();
}

test('PMON-01 a single month shows the 12 months ending with it, the chosen month last and framed; a rental property shows its result, income and operating costs in whole units without a symbol (BBB-180)', async ({ page }) => {
  const { account, category } = await startEnglish(page);
  const rent = await createCategory(page, 'income', 'Rent');
  const flat = await createProperty(page, 'Flat A');
  await createProperty(page, 'Garage', 'rental', 'other');
  await record(page, 'income', account, today, 'Rent January', [{ amount: 200_000, category: rent, asset: flat }]);
  await record(page, 'income', account, firstDay, 'Parking', [{ amount: 50_000, category: rent, asset: flat }]);
  await record(page, 'expense', account, today, 'Water', [{ amount: 30_000, category: category('Water'), asset: flat }]);
  await record(page, 'expense', account, today, 'Fees', [{ amount: 15_040, category: category('Heating'), asset: flat }]);

  await openProperties(page);
  await expect(page.getByText(new RegExp(`^${texts.en.monthPrefix}`))).toHaveCount(0);
  await expect(shownMonth(page)).toHaveText(monthLabel(0));
  const rental = group(page, 'Rental');
  const months = await shortMonths(page, 12);
  await expect(rental.locator('table.grid thead th')).toHaveText(['Result', ...months, 'Total', 'Average', 'Outlays', 'Actions']);
  const picked = rental.locator('table.grid thead th[aria-current="date"]');
  await expect(picked).toHaveCount(1);
  await expect(picked).toHaveText(months[11]);
  await expect(picked).toHaveClass(/\bpicked\b/);
  await expect(page.getByRole('columnheader', { name: /^(Value|Income|Status)$/ })).toHaveCount(0);
  await expect(rental).not.toContainText('PLN');
  await expect.poll(() => rowFigures(page, 'Rental', 'Flat A')).toEqual({ picked: '+2,050', total: '+2,050', average: '+171', outlays: '–' });
  expect((await propertyLines(page, 'Rental', 'Flat A')).row.months).toEqual(only('+2,050'));
  expect(await rowFigures(page, 'Rental', 'Garage')).toEqual({ picked: '–', total: '–', average: '–', outlays: '–' });
  expect(await totalFigures(page, 'Rental')).toEqual({ picked: '+2,050', total: '+2,050', average: '+171', outlays: '–' });
  await expand(page, 'Flat A');
  expect(await detailFigures(page, 'Rental', 'Flat A')).toEqual({
    Income: { picked: '2,500', total: '2,500', average: '208', outlays: '' },
    Costs: { picked: '450', total: '450', average: '38', outlays: '' },
  });
  expect(await cards(page)).toEqual({ 'Rental income': 'PLN 2,500', 'Rental costs': 'PLN 450', 'Rental result': '+PLN 2,050' });
  expect(await cardHint(page, texts.en.rentalCosts)).toContain(texts.en.costsHint);
});

test('PMON-05 capital outlays have their own column and a last expanded row without an average, and never enter costs, result, cost of living or averages (BBB-180)', async ({ page }) => {
  const { account, category } = await startEnglish(page);
  const rent = await createCategory(page, 'income', 'Rent');
  const renovation = await createCategory(page, 'expense', 'Renovation', 'capital');
  const flat = await createProperty(page, 'Flat A');
  const flatB = await createProperty(page, 'Flat B');
  const home = await createProperty(page, 'Home', 'own_use');
  await record(page, 'income', account, today, 'Rent', [{ amount: 250_000, category: rent, asset: flat }]);
  await record(page, 'expense', account, today, 'Water', [{ amount: 30_000, category: category('Water'), asset: flat }]);
  await record(page, 'expense', account, today, 'New kitchen', [
    { amount: 500_000, category: renovation, asset: flat },
    { amount: 4_000, category: category('Water'), asset: flatB },
  ]);
  await record(page, 'expense', account, today, 'New roof', [{ amount: 120_000, category: renovation, asset: home }]);

  await openProperties(page);
  await expect(group(page, 'Own use').locator('table.grid thead th')).toHaveText(['Costs', ...(await shortMonths(page, 12)), 'Total', 'Average', 'Outlays', 'Actions']);
  await expect.poll(() => rowFigures(page, 'Rental', 'Flat A')).toEqual({ picked: '+2,200', total: '+2,200', average: '+183', outlays: '5,000' });
  expect(await rowFigures(page, 'Rental', 'Flat B')).toEqual({ picked: '−40', total: '−40', average: '−3', outlays: '–' });
  expect(await totalFigures(page, 'Rental')).toEqual({ picked: '+2,160', total: '+2,160', average: '+180', outlays: '5,000' });
  expect(await rowFigures(page, 'Own use', 'Home')).toEqual({ picked: '–', total: '–', average: '–', outlays: '1,200' });

  await expand(page, 'Flat A');
  expect(await detailFigures(page, 'Rental', 'Flat A')).toEqual({
    Income: { picked: '2,500', total: '2,500', average: '208', outlays: '' },
    Costs: { picked: '300', total: '300', average: '25', outlays: '' },
    Outlays: { picked: '5,000', total: '5,000', average: '', outlays: '' },
  });
  expect((await propertyLines(page, 'Rental', 'Flat A')).details.find((line) => line.name === 'Outlays')!.months).toEqual(only('5,000'));
  await page.getByRole('button', { name: 'Expand costs: Flat A', exact: true }).click();
  await expect.poll(async () => (await propertyLines(page, 'Rental', 'Flat A')).details.map((line) => line.name)).toEqual(['Income', 'Costs', 'Water', 'Outlays']);
  await expect(group(page, 'Rental').getByText('Renovation')).toHaveCount(0);
  await expand(page, 'Flat B');
  expect(Object.keys(await detailFigures(page, 'Rental', 'Flat B'))).toEqual(['Income', 'Costs']);
  await expand(page, 'Home');
  expect(await detailFigures(page, 'Own use', 'Home')).toEqual({ Outlays: { picked: '1,200', total: '1,200', average: '', outlays: '' } });
  expect(await cards(page)).toEqual({ 'Rental income': 'PLN 2,500', 'Rental costs': 'PLN 340', 'Rental result': '+PLN 2,160', 'Cost of living': 'PLN 0' });
  await expect(page.getByText(texts.en.note)).toHaveCount(0);
});

test('PMON-12 Quick add, also opened with N, and editing a property update the figures without a reload', async ({ page }) => {
  await startEnglish(page);
  await createCategory(page, 'income', 'Rent');
  await createProperty(page, 'Flat A');
  await createProperty(page, 'Flat B');
  await openProperties(page);
  await expect.poll(() => cards(page)).toEqual({ 'Rental income': 'PLN 0', 'Rental costs': 'PLN 0', 'Rental result': 'PLN 0' });

  let dialog = await openQuickAdd(page);
  await saveWithProperty(page, dialog, { kind: 'Expense', amount: '120', category: 'Water', description: 'Water A' }
, 'Flat A');
  await expect.poll(() => rowFigures(page, 'Rental', 'Flat A').then((f) => f?.picked)).toBe('−120');
  await expect.poll(() => cards(page)).toEqual({ 'Rental income': 'PLN 0', 'Rental costs': 'PLN 120', 'Rental result': '−PLN 120' });

  await page.getByRole('heading', { level: 1, name: texts.en.nav }).click();
  await page.keyboard.press('n');
  dialog = quickAdd(page);
  await expect(dialog).toBeVisible();
  await saveWithProperty(page, dialog, { kind: 'Income', amount: '800', category: 'Rent', description: 'Rent B' }, 'Flat B');
  await expect.poll(() => rowFigures(page, 'Rental', 'Flat B').then((f) => f?.picked)).toBe('+800');
  expect(await totalFigures(page, 'Rental')).toMatchObject({ picked: '+680', total: '+680' });
  await expect.poll(() => cards(page)).toEqual({ 'Rental income': 'PLN 800', 'Rental costs': 'PLN 120', 'Rental result': '+PLN 680' });

  dialog = await openQuickAdd(page);
  await fillTransaction(page, { kind: 'Expense', amount: '55', category: 'Food', description: 'No property' });
  await dialog.getByRole('button', { name: texts.en.save, exact: true }).click();
  await expect(dialog).toBeHidden();
  await expect.poll(() => cards(page)).toEqual({ 'Rental income': 'PLN 800', 'Rental costs': 'PLN 120', 'Rental result': '+PLN 680' });

  await page.getByRole('button', { name: texts.en.edit('Flat A'), exact: true }).click();
  const editor = page.getByRole('dialog', { name: 'Edit property', exact: true });
  await expect(editor).toBeVisible();
  await editor.getByRole('combobox', { name: /^Use/ }).selectOption({ label: 'Own use' });
  await editor.getByRole('button', { name: texts.en.save, exact: true }).click();
  await expect(editor).toBeHidden();
  await expect.poll(() => rowFigures(page, 'Own use', 'Flat A').then((f) => f?.picked)).toBe('120');
  expect(await totalFigures(page, 'Rental')).toBeNull();
  await expect.poll(() => cards(page)).toEqual({ 'Rental income': 'PLN 800', 'Rental costs': 'PLN 0', 'Rental result': '+PLN 800', 'Cost of living': 'PLN 120' });
});
