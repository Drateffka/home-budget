import pl from './pl.json';
import en from './en.json';
import { dateLabel, money } from '../format';

const dictionaries: Record<string, Record<string, string>> = { pl, en };

export type Locale = 'pl' | 'en';

export const locales: { code: Locale; label: string }[] = [
  { code: 'pl', label: 'Polski' },
  { code: 'en', label: 'English' },
];

let current = $state<Locale>('pl');

export function getLocale(): Locale {
  return current;
}

export function setLocale(locale: Locale) {
  current = locale;
  document.documentElement.lang = locale;
}

export function intlLocale(): string {
  return current === 'pl' ? 'pl-PL' : 'en-GB';
}

export function t(key: string, params?: Record<string, string | number>): string {
  let text = dictionaries[current][key] ?? dictionaries.pl[key] ?? key;
  if (params) {
    for (const [name, value] of Object.entries(params)) {
      text = text.replaceAll(`{${name}}`, () => String(value));
    }
  }
  return text;
}

export function errorText(error: unknown): string {
  const code = String(error);
  if (code.startsWith('migration_failed|')) {
    const [, backup, detail] = code.split('|');
    return backup ? t('error.migration_failed', { backup, detail }) : t('error.migration_failed_no_backup', { detail });
  }
  if (code.startsWith('migration_backup_failed|')) return t('error.migration_backup_failed', { detail: code.slice('migration_backup_failed|'.length) });
  const [name, ...values] = code.split('|');
  if (['refunded_line_removed', 'amount_below_refund', 'refund_above_left'].includes(name)) {
    const [amount, currency, ...category] = values;
    return t(`error.${name}`, { amount: money(Number(amount), currency), category: category.join('|') });
  }
  if (name === 'date_after_refund') return t('error.date_after_refund', { date: dateLabel(values[0]) });
  if (name === 'refund_currency_locked') return t('error.refund_currency_locked', { currency: values[0] });
  const key = `error.${code}`;
  return dictionaries[current][key] ? t(key) : t('error.generic', { error: code });
}
