import { test } from 'node:test';
import assert from 'node:assert/strict';
import { monthlyAverage, shownMonths, startedMonths } from '../src/lib/averages.ts';

const year = (y) => Array.from({ length: 12 }, (_, i) => `${y}-${String(i + 1).padStart(2, '0')}`);

test('a year in progress counts only the months that have started', () => {
  assert.equal(startedMonths(year(2026), '2026-05'), 5);
  assert.equal(monthlyAverage(100000, year(2026), '2026-05'), 20000);
});

test('a past year counts all twelve months, empty ones included', () => {
  assert.equal(startedMonths(year(2025), '2026-05'), 12);
  assert.equal(monthlyAverage(120000, year(2025), '2026-05'), 10000);
});

test('the last 12 months count all twelve months', () => {
  const last12 = [...year(2025).slice(6), ...year(2026).slice(0, 6)];
  assert.equal(last12.length, 12);
  assert.equal(startedMonths(last12, '2026-06'), 12);
  assert.equal(monthlyAverage(60000, last12, '2026-06'), 5000);
});

test('a future period has no average', () => {
  assert.equal(startedMonths(year(2027), '2026-05'), 0);
  assert.equal(monthlyAverage(50000, year(2027), '2026-05'), null);
});

test('the average is rounded to whole minor units', () => {
  assert.equal(monthlyAverage(100, ['2026-01', '2026-02', '2026-03'], '2026-03'), 33);
});

test('a vehicle bought mid-year counts from its purchase month', () => {
  assert.equal(startedMonths(year(2025), '2026-05', '2025-04', null), 9);
  assert.equal(monthlyAverage(90000, year(2025), '2026-05', '2025-04', null), 10000);
  assert.equal(startedMonths(year(2026), '2026-05', '2026-04', null), 2);
});

test('a vehicle sold mid-year counts up to its sale month', () => {
  assert.equal(startedMonths(year(2025), '2026-05', null, '2025-06'), 6);
  assert.equal(monthlyAverage(60000, year(2025), '2026-05', '2025-02', '2025-06'), 12000);
  assert.equal(monthlyAverage(60000, year(2026), '2026-05', '2025-02', '2025-06'), null);
});

test('a past year shows all twelve months even when its data ends earlier', () => {
  const data = new Set(year(2025).slice(0, 6));
  const months = shownMonths(year(2025), '2026-05', (month) => data.has(month));
  assert.equal(months.length, 12);
  assert.equal(startedMonths(months, '2026-05'), 12);
});

test('the current year shows months up to now and later months only up to the last amount', () => {
  assert.deepEqual(shownMonths(year(2026), '2026-05', () => false), year(2026).slice(0, 5));
  assert.deepEqual(shownMonths(year(2026), '2026-05', (month) => month === '2026-08'), year(2026).slice(0, 8));
  assert.equal(startedMonths(year(2026).slice(0, 8), '2026-05'), 5);
});
