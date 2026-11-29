import { test, expect } from './fixtures';
import { acceptConfirm, addTransaction, firstOfMonth, goTo, isoDate, openProfileAfterRestart, quickAdd, startApp, startWithAccount } from './helpers';
import type { Page } from '@playwright/test';

function pendingBox(page: import('@playwright/test').Page) {
  return page.locator('section.pending');
}

test('REC-02 a monthly rule started 3 months ago shows 3 pending items', async ({ page }) => {
  await startWithAccount(page);
  await addTransaction(page, { amount: '50', category: 'Bills', description: 'Rent', date: firstOfMonth(3), repeat: 'Every month' });
  await expect(page.getByRole('status').filter({ hasText: 'Earlier occurrences wait for confirmation in the Month view: 3.' })).toBeVisible();
  await goTo(page, 'Month');
  await expect(pendingBox(page).locator('.pending-row')).toHaveCount(3);
  await expect(pendingBox(page).locator('.pending-row').first()).toContainText(firstOfMonth(2));
});

test('REC-03 confirming the oldest pending item creates one transaction', async ({ page }) => {
  await startWithAccount(page);
  await addTransaction(page, { amount: '50', category: 'Bills', description: 'Rent', date: firstOfMonth(3), repeat: 'Every month' });
  await goTo(page, 'Month');
  await pendingBox(page).locator('.pending-row').first().getByRole('button', { name: 'Add' }).click();
  await expect(pendingBox(page).locator('.pending-row')).toHaveCount(2);
});

test('REC-04 skipping the newest pending item keeps the older ones (TST-003)', async ({ page }) => {
  await startWithAccount(page);
  await addTransaction(page, { amount: '50', category: 'Bills', description: 'Rent', date: firstOfMonth(3), repeat: 'Every month' });
  await goTo(page, 'Month');
  const rows = pendingBox(page).locator('.pending-row');
  await expect(rows).toHaveCount(3);
  await rows.last().getByRole('button', { name: 'Skip' }).click();
  await expect(rows).toHaveCount(2);
});

test('REC-06 automatic rule fills missed months once on start', async ({ app }) => {
  await startWithAccount(app.page);
  await addTransaction(app.page, { amount: '20', category: 'Bills', description: 'Phone', date: firstOfMonth(2), repeat: 'Every month', auto: true });
  await expect(app.page.getByRole('status').filter({ hasText: 'Earlier occurrences added too: 2.' })).toBeVisible();
  await app.restart();
  await openProfileAfterRestart(app);
  await goTo(app.page, 'Month');
  await expect(app.page.getByRole('button', { name: /Phone/ })).toHaveCount(1);
  await app.restart();
  await openProfileAfterRestart(app);
  await goTo(app.page, 'Month');
  await expect(app.page.getByRole('button', { name: /Phone/ })).toHaveCount(1);
  await goTo(app.page, 'Settings');
  await expect(app.page.locator('.rule', { hasText: 'Phone' })).toBeVisible();
});

async function gymRuleMovedToEntertainment(page: import('@playwright/test').Page) {
  await startWithAccount(page);
  await goTo(page, 'Settings');
  await page.getByLabel('Category name').fill('Gym');
  await page.getByRole('button', { name: 'New category' }).click();
  await expect(page.locator('.cat .name', { hasText: /^Gym$/ })).toBeVisible();
  await addTransaction(page, { amount: '99', category: 'Gym', description: 'Gym pass', date: firstOfMonth(1), repeat: 'Every month' });
  await goTo(page, 'Month');
  await page.getByRole('button', { name: 'Previous month' }).click();
  await page.getByRole('button', { name: /Gym pass/ }).click();
  await quickAdd(page).getByRole('button', { name: 'Entertainment', exact: true }).click();
  await quickAdd(page).getByRole('button', { name: 'Save', exact: true }).click();
  await expect(quickAdd(page)).toBeHidden();
  await goTo(page, 'Settings');
  await expect(page.locator('.cat', { has: page.locator('.name', { hasText: /^Gym$/ }) })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Delete: Gym', exact: true })).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Archive: Gym', exact: true })).toBeVisible();
  await expect(page.getByLabel('Merge into… Gym', { exact: true })).toBeVisible();
}

test('CAT-09 a category used only by a recurring template cannot be deleted; archiving keeps the rule working (TST-004)', async ({ page }) => {
  await gymRuleMovedToEntertainment(page);
  await page.getByRole('button', { name: 'Archive: Gym', exact: true }).click();
  await expect(page.locator('.cat.archived', { hasText: 'Gym' })).toBeVisible();
  await expect(page.locator('.rule', { hasText: 'Gym pass' })).toBeVisible();
  await expect(page.getByRole('alert')).toHaveCount(0);
  await goTo(page, 'Month');
  const row = pendingBox(page).locator('.pending-row', { hasText: 'Gym pass' });
  await expect(row).toHaveCount(1);
  await expect(row).toContainText(firstOfMonth(0));
  await expect(page.getByRole('alert')).toHaveCount(0);
});

test('CAT-09 merging a category used only by a recurring template moves the rule to the target (TST-004)', async ({ page }) => {
  await gymRuleMovedToEntertainment(page);
  await page.getByLabel('Merge into… Gym', { exact: true }).selectOption({ label: 'Other' });
  await acceptConfirm(page, { title: 'Merge the categories?', message: 'Move all transactions from "Gym" to "Other" and archive "Gym"?', button: 'Merge' });
  await expect(page.locator('.cat.archived', { hasText: 'Gym' })).toBeVisible();
  await expect(page.locator('.rule', { hasText: 'Gym pass' })).toBeVisible();
  await expect(page.getByRole('alert')).toHaveCount(0);
  await goTo(page, 'Month');
  const row = pendingBox(page).locator('.pending-row', { hasText: 'Gym pass' });
  await expect(row).toHaveCount(1);
  await expect(row).toContainText(firstOfMonth(0));
  await expect(row).toContainText('Other');
  await expect(page.getByRole('alert')).toHaveCount(0);
});

type Invoke = { __TAURI_INTERNALS__: { invoke: (cmd: string, args: unknown) => Promise<unknown> } };

async function invoke<T>(page: Page, command: string, args: Record<string, unknown> = {}): Promise<T> {
  return page.evaluate(({ command, args }) => (window as unknown as Invoke).__TAURI_INTERNALS__.invoke(command, args), { command, args }) as Promise<T>;
}

const now = new Date();
const today = isoDate(now);

function daysFromToday(offset: number) {
  return isoDate(new Date(now.getFullYear(), now.getMonth(), now.getDate() + offset));
}

function monthOf(iso: string) {
  return iso.slice(0, 7);
}

function monthsAround(dates: string[]) {
  return [...new Set([...dates.map(monthOf), monthOf(today), monthOf(daysFromToday(-40))])].sort();
}

async function datesOf(page: Page, description: string, months: string[]) {
  const found: string[] = [];
  for (const month of months) {
    const rows = await invoke<{ date: string; description: string; recurring_id: number | null }[]>(page, 'list_transactions', { month, assetId: null });
    for (const row of rows.filter((r) => r.description === description)) {
      expect(monthOf(row.date)).toBe(month);
      expect(row.recurring_id).not.toBeNull();
      found.push(row.date);
    }
  }
  return found.sort();
}

function earlierToast(page: Page, text: RegExp | string = /Earlier occurrences/) {
  return page.getByRole('status').filter({ hasText: text });
}

function settingsRule(page: Page, description: string) {
  return page.locator('.rule', { hasText: description });
}

async function expectRowsPerMonth(page: Page, description: string, dates: string[]) {
  await goTo(page, 'Month');
  await expect(page.locator('section.card.list')).toBeVisible();
  await expect.poll(() => page.evaluate(() => location.pathname)).toMatch(/^\/month/);
  const rows = page.getByRole('button', { name: new RegExp(description) });
  await expect(rows).toHaveCount(dates.filter((d) => monthOf(d) === monthOf(today)).length);
  const previous = monthOf(firstOfMonth(1));
  const heading = page.getByRole('heading', { level: 1 });
  const current = (await heading.textContent()) ?? '';
  await page.getByRole('button', { name: 'Previous month', exact: true }).click();
  await expect(heading).not.toHaveText(current);
  await expect(rows).toHaveCount(dates.filter((d) => monthOf(d) === previous).length);
  await page.getByRole('button', { name: 'Next month', exact: true }).click();
  await expect(heading).toHaveText(current);
}

const weeklyStart = daysFromToday(-24);
const weeklyDates = [-24, -17, -10, -3].map(daysFromToday);
const weeklyNext = daysFromToday(4);

test('REC-18 an automatic weekly rule started 3 weeks and 3 days ago adds every occurrence up to today right after Add (TST-025)', async ({ app }) => {
  const page = app.page;
  await startWithAccount(page);
  await addTransaction(page, { amount: '15', category: 'Bills', description: 'Weekly gym', date: weeklyStart, repeat: 'Every week', auto: true });
  await expect(earlierToast(page)).toHaveText('Earlier occurrences added too: 3.');
  expect(await datesOf(page, 'Weekly gym', monthsAround(weeklyDates))).toEqual(weeklyDates);
  await expectRowsPerMonth(page, 'Weekly gym', weeklyDates);
  await expect(pendingBox(page)).toHaveCount(0);
  await goTo(page, 'Settings');
  await expect(settingsRule(page, 'Weekly gym')).toContainText(`Next: ${weeklyNext}`);

  await app.restart();
  await openProfileAfterRestart(app);
  expect(await datesOf(app.page, 'Weekly gym', monthsAround(weeklyDates))).toEqual(weeklyDates);
  await expectRowsPerMonth(app.page, 'Weekly gym', weeklyDates);
  await expect(earlierToast(app.page)).toHaveCount(0);
  await goTo(app.page, 'Settings');
  await expect(settingsRule(app.page, 'Weekly gym')).toContainText(`Next: ${weeklyNext}`);
});

test('REC-19 a confirmed weekly rule with a past start lists each past occurrence with its date; Add and Skip each one (TST-025)', async ({ page }) => {
  await startWithAccount(page);
  await addTransaction(page, { amount: '15', category: 'Bills', description: 'Weekly gym', date: weeklyStart, repeat: 'Every week' });
  await expect(earlierToast(page)).toHaveText('Earlier occurrences wait for confirmation in the Month view: 3.');
  expect(await datesOf(page, 'Weekly gym', monthsAround(weeklyDates))).toEqual([weeklyStart]);
  await goTo(page, 'Month');
  const rows = pendingBox(page).locator('.pending-row');
  await expect(rows).toHaveCount(3);
  expect(await rows.locator('span.num').allTextContents()).toEqual(weeklyDates.slice(1));
  await goTo(page, 'Settings');
  await expect(settingsRule(page, 'Weekly gym')).toContainText(`Next: ${weeklyDates[1]}`);

  await goTo(page, 'Month');
  await rows.filter({ hasText: weeklyDates[1] }).getByRole('button', { name: 'Add', exact: true }).click();
  await expect(rows).toHaveCount(2);
  await rows.filter({ hasText: weeklyDates[2] }).getByRole('button', { name: 'Skip', exact: true }).click();
  await expect(rows).toHaveCount(1);
  await rows.filter({ hasText: weeklyDates[3] }).getByRole('button', { name: 'Add', exact: true }).click();
  await expect(pendingBox(page)).toHaveCount(0);
  const kept = [weeklyDates[0], weeklyDates[1], weeklyDates[3]];
  expect(await datesOf(page, 'Weekly gym', monthsAround(weeklyDates))).toEqual(kept);
  await expectRowsPerMonth(page, 'Weekly gym', kept);
  await goTo(page, 'Settings');
  await expect(settingsRule(page, 'Weekly gym')).toContainText(`Next: ${weeklyNext}`);
});

function lastDayOf(year: number, month: number) {
  return new Date(year, month + 1, 0).getDate();
}

function monthlyOn31st() {
  let back = 3;
  while (lastDayOf(now.getFullYear(), now.getMonth() - back) !== 31) back++;
  const dates: string[] = [];
  for (let i = 0; i <= back + 1; i++) {
    const year = now.getFullYear();
    const month = now.getMonth() - back + i;
    dates.push(isoDate(new Date(year, month, Math.min(31, lastDayOf(year, month)))));
  }
  return { added: dates.filter((d) => d <= today), next: dates.find((d) => d > today)! };
}

test('REC-20 an automatic monthly rule on the 31st started at least 3 months ago fills every month with the clamped day (TST-025)', async ({ page }) => {
  const { added, next } = monthlyOn31st();
  expect(added.length).toBeGreaterThanOrEqual(3);
  expect(added.some((d) => !d.endsWith('-31'))).toBe(true);
  await startWithAccount(page);
  await addTransaction(page, { amount: '40', category: 'Bills', description: 'Internet', date: added[0], repeat: 'Every month', auto: true });
  await expect(earlierToast(page)).toHaveText(`Earlier occurrences added too: ${added.length - 1}.`);
  expect(await datesOf(page, 'Internet', monthsAround(added))).toEqual(added);
  await expectRowsPerMonth(page, 'Internet', added);
  await expect(pendingBox(page)).toHaveCount(0);
  await goTo(page, 'Settings');
  await expect(settingsRule(page, 'Internet')).toContainText(`Next: ${next}`);
});

test('REC-21 an end date before today stops the catch-up and the rule ends (TST-025)', async ({ app }) => {
  const page = app.page;
  await startWithAccount(page);
  await addTransaction(page, { amount: '15', category: 'Bills', description: 'Weekly gym', date: weeklyStart, repeat: 'Every week' });
  await expect(earlierToast(page)).toHaveText('Earlier occurrences wait for confirmation in the Month view: 3.');
  await goTo(page, 'Settings');
  const rule = settingsRule(page, 'Weekly gym');
  await rule.getByLabel('Until').fill(daysFromToday(-12));
  await expect(rule.getByLabel('Until')).toHaveValue(daysFromToday(-12));
  await expect(rule).toContainText(`Next: ${weeklyDates[1]}`);
  await expect(earlierToast(page)).toHaveCount(0);

  await goTo(page, 'Month');
  const rows = pendingBox(page).locator('.pending-row');
  await expect(rows).toHaveCount(1);
  await expect(rows.locator('span.num')).toHaveText(weeklyDates[1]);

  await goTo(page, 'Settings');
  await rule.getByRole('checkbox', { name: 'Automatic' }).check();
  await expect(earlierToast(page)).toHaveText('Earlier occurrences added too: 1.');
  await expect(rule).toContainText('ended');
  await expect(rule).not.toContainText('Next:');
  const ended = weeklyDates.slice(0, 2);
  expect(await datesOf(page, 'Weekly gym', monthsAround(weeklyDates))).toEqual(ended);
  await expectRowsPerMonth(page, 'Weekly gym', ended);
  await expect(pendingBox(page)).toHaveCount(0);

  await app.restart();
  await openProfileAfterRestart(app);
  expect(await datesOf(app.page, 'Weekly gym', monthsAround(weeklyDates))).toEqual(ended);
});

test('REC-22 switching a confirmed rule to automatic in Settings adds the waiting occurrences except the skipped one (TST-025)', async ({ app }) => {
  const page = app.page;
  await startWithAccount(page);
  await addTransaction(page, { amount: '15', category: 'Bills', description: 'Weekly gym', date: weeklyStart, repeat: 'Every week' });
  await goTo(page, 'Month');
  const rows = pendingBox(page).locator('.pending-row');
  await expect(rows).toHaveCount(3);
  await rows.filter({ hasText: weeklyDates[2] }).getByRole('button', { name: 'Skip', exact: true }).click();
  await expect(rows).toHaveCount(2);

  await goTo(page, 'Settings');
  const rule = settingsRule(page, 'Weekly gym');
  await expect(earlierToast(page)).toHaveCount(0, { timeout: 6000 });
  await rule.getByRole('checkbox', { name: 'Automatic' }).check();
  await expect(earlierToast(page)).toHaveText('Earlier occurrences added too: 2.');
  await expect(rule).toContainText(`Next: ${weeklyNext}`);
  const kept = [weeklyDates[0], weeklyDates[1], weeklyDates[3]];
  expect(await datesOf(page, 'Weekly gym', monthsAround(weeklyDates))).toEqual(kept);
  await expectRowsPerMonth(page, 'Weekly gym', kept);
  await expect(pendingBox(page)).toHaveCount(0);

  await app.restart();
  await openProfileAfterRestart(app);
  expect(await datesOf(app.page, 'Weekly gym', monthsAround(weeklyDates))).toEqual(kept);
  await goTo(app.page, 'Month');
  await expect(pendingBox(app.page)).toHaveCount(0);
});

test('REC-23 no earlier-occurrences toast when the start date is today, automatic or confirmed (TST-025)', async ({ page }) => {
  await startWithAccount(page);
  await addTransaction(page, { amount: '40', category: 'Bills', description: 'Internet', date: today, repeat: 'Every month', auto: true });
  await expect(earlierToast(page)).toHaveCount(0);
  await addTransaction(page, { amount: '15', category: 'Bills', description: 'Weekly gym', date: today, repeat: 'Every week' });
  await page.waitForTimeout(500);
  await expect(earlierToast(page)).toHaveCount(0);
  expect(await datesOf(page, 'Internet', monthsAround([today]))).toEqual([today]);
  expect(await datesOf(page, 'Weekly gym', monthsAround([today]))).toEqual([today]);
  await goTo(page, 'Month');
  await expect(pendingBox(page)).toHaveCount(0);
  await goTo(page, 'Settings');
  const rule = settingsRule(page, 'Weekly gym');
  await expect(rule).toContainText(`Next: ${daysFromToday(7)}`);
  await rule.getByRole('checkbox', { name: 'Automatic' }).check();
  await expect(rule.getByRole('checkbox', { name: 'Automatic' })).toBeChecked();
  await page.waitForTimeout(500);
  await expect(earlierToast(page)).toHaveCount(0);
  await expect(rule).toContainText(`Next: ${daysFromToday(7)}`);
});

async function addPolish(page: Page, description: string, auto: boolean) {
  await page.getByRole('navigation').getByRole('button', { name: /Dodaj/ }).click();
  const dialog = page.getByRole('dialog', { name: /Nowa transakcja|Edytuj transakcję/ });
  await dialog.getByLabel('Kwota').fill('15');
  await dialog.getByRole('button', { name: 'Rachunki', exact: true }).click();
  await dialog.getByLabel('Data').fill(weeklyStart);
  await dialog.getByLabel('Opis').fill(description);
  await dialog.getByLabel('Powtarzaj').selectOption({ label: 'Co tydzień' });
  if (auto) await dialog.getByRole('checkbox').check();
  await dialog.getByRole('button', { name: 'Zapisz', exact: true }).click();
  await expect(dialog).toBeHidden();
}

test('REC-24 Polish: the earlier-occurrences toasts in Quick add and Settings (TST-025)', async ({ page }) => {
  await startApp(page, 'Polski');
  await page.getByRole('button', { name: 'Nowe konto' }).click();
  const form = page.getByRole('form', { name: 'Nowe konto' });
  await form.getByLabel('Nazwa').fill('PKO');
  await form.getByRole('button', { name: 'Zapisz' }).click();
  await expect(form).toBeHidden();

  await addPolish(page, 'Siłownia', true);
  await expect(earlierToast(page, /Dodano też/)).toHaveText('Dodano też wcześniejsze wystąpienia: 3.');
  await addPolish(page, 'Basen', false);
  await expect(earlierToast(page, /Wcześniejsze wystąpienia/)).toHaveText('Wcześniejsze wystąpienia czekają na potwierdzenie w widoku Miesiąc: 3.');

  await goTo(page, 'Ustawienia');
  const rule = settingsRule(page, 'Basen');
  await expect(rule).toContainText(`Następna: ${weeklyDates[1]}`);
  await expect(earlierToast(page, /Dodano też/)).toHaveCount(0, { timeout: 6000 });
  await rule.getByRole('checkbox', { name: 'Automatycznie' }).check();
  await expect(earlierToast(page, /Dodano też/)).toHaveText('Dodano też wcześniejsze wystąpienia: 3.');
  await expect(rule).toContainText(`Następna: ${weeklyNext}`);
});
