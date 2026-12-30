import { intlLocale } from './i18n/index.svelte';
import type { Currency } from './api';

export function currencyName(currency: Currency): string {
  if (!currency.nbp) return currency.name;
  try {
    const name = new Intl.DisplayNames([intlLocale()], { type: 'currency' }).of(currency.code);
    return name && name !== currency.code ? name : currency.name;
  } catch {
    return currency.name;
  }
}

export function money(minor: number, currency = 'PLN', decimals = 2): string {
  return new Intl.NumberFormat(intlLocale(), {
    style: 'currency',
    currency,
    minimumFractionDigits: decimals,
    maximumFractionDigits: decimals,
  }).format(minor / 100);
}

export function currencySymbol(currency: string): string {
  const parts = new Intl.NumberFormat(intlLocale(), { style: 'currency', currency }).formatToParts(0);
  return parts.find((part) => part.type === 'currency')?.value ?? currency;
}

export function moneyShort(minor: number, currency = 'PLN'): string {
  return money(minor, currency, 0);
}

export function moneyCompact(minor: number, currency = 'PLN'): string {
  return new Intl.NumberFormat(intlLocale(), { style: 'currency', currency, notation: 'compact', maximumFractionDigits: 1 }).format(minor / 100);
}

export function signedMoney(minor: number, currency = 'PLN', decimals = 0): string {
  const text = money(Math.abs(minor), currency, decimals);
  if (minor > 0) return `+${text}`;
  if (minor < 0) return `−${text}`;
  return text;
}

export function shortNumber(lastFour: string): string {
  return /^[A-Z]{3}$/.test(lastFour) ? lastFour : `••${lastFour}`;
}

export function accountNumberText(number: string): string {
  const prefix = /^\d/.test(number) ? number.slice(0, 2) : '';
  const groups = number.slice(prefix.length).match(/.{1,4}/g) ?? [];
  return [prefix, ...groups].filter(Boolean).join(' ');
}

export function percent(value: number | null | undefined): string {
  if (value === null || value === undefined || !Number.isFinite(value)) return '–';
  return new Intl.NumberFormat(intlLocale(), { style: 'percent', maximumFractionDigits: 0 }).format(value);
}

export function signedPercent(value: number): string {
  const text = plainPercent(Math.abs(value));
  if (value > 0) return `+${text}`;
  if (value < 0) return `−${text}`;
  return text;
}

export function plainPercent(value: number): string {
  return new Intl.NumberFormat(intlLocale(), { style: 'percent', minimumFractionDigits: 1, maximumFractionDigits: 1 }).format(value);
}

export function amountInput(minor: number | null | undefined): string {
  if (minor === null || minor === undefined) return '';
  return new Intl.NumberFormat(intlLocale(), { minimumFractionDigits: 2, maximumFractionDigits: 2, useGrouping: false }).format(minor / 100);
}

export function parseAmount(text: string): number | null {
  const cleaned = text.replace(/[\s ]/g, '').replace(',', '.').replace('−', '-');
  if (cleaned === '') return null;
  const value = Number(cleaned);
  if (!Number.isFinite(value)) return null;
  return Math.round(value * 100);
}

export function today(): string {
  const now = new Date();
  return `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, '0')}-${String(now.getDate()).padStart(2, '0')}`;
}

export function currentMonth(): string {
  return today().slice(0, 7);
}

export function shiftMonth(month: string, delta: number): string {
  const [year, mon] = month.split('-').map(Number);
  const index = year * 12 + (mon - 1) + delta;
  return `${Math.floor(index / 12)}-${String((index % 12) + 1).padStart(2, '0')}`;
}

export function dayBefore(date: string): string {
  const [year, month, day] = date.split('-').map(Number);
  return new Date(Date.UTC(year, month - 1, day - 1)).toISOString().slice(0, 10);
}

function capitalize(text: string): string {
  return text.charAt(0).toUpperCase() + text.slice(1);
}

export function monthInText(month: string): string {
  const [year, mon] = month.split('-').map(Number);
  return new Intl.DateTimeFormat(intlLocale(), { month: 'long', year: 'numeric' }).format(new Date(year, mon - 1, 1));
}

export function monthLabel(month: string): string {
  return capitalize(monthInText(month));
}

export function monthShort(month: string): string {
  const [year, mon] = month.split('-').map(Number);
  return new Intl.DateTimeFormat(intlLocale(), { month: 'short' }).format(new Date(year, mon - 1, 1)).replace('.', '');
}

export function dayLabel(date: string): string {
  const [year, mon, day] = date.split('-').map(Number);
  return capitalize(new Intl.DateTimeFormat(intlLocale(), { weekday: 'long', day: 'numeric', month: 'long' }).format(new Date(year, mon - 1, day)));
}

export function dateLabel(date: string): string {
  const [year, mon, day] = date.split('-').map(Number);
  return new Intl.DateTimeFormat(intlLocale(), { day: '2-digit', month: '2-digit', year: 'numeric' }).format(new Date(year, mon - 1, day));
}

export function dayMonthLabel(date: string): string {
  const [year, mon, day] = date.split('-').map(Number);
  return new Intl.DateTimeFormat(intlLocale(), { day: '2-digit', month: '2-digit' }).format(new Date(year, mon - 1, day));
}

export function numberText(value: number, decimals = 0): string {
  return new Intl.NumberFormat(intlLocale(), { minimumFractionDigits: decimals, maximumFractionDigits: decimals }).format(value);
}

export function monthNumberLabel(date: string): string {
  const [year, mon] = date.split('-').map(Number);
  return new Intl.DateTimeFormat(intlLocale(), { month: '2-digit', year: 'numeric' }).format(new Date(year, mon - 1, 1));
}

export function billNames(bills: { category_name: string; asset_name: string }[]): string {
  return bills.map((b) => `${b.category_name} · ${b.asset_name}`).join(', ');
}
