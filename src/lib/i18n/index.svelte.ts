import pl from './pl.json';
import en from './en.json';
import { existingImportRule } from '../api';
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

function restoreReason([name, ...values]: string[]): string {
  const key = `restore_reason.${name}`;
  if (!dictionaries[current][key]) return t('error.generic', { error: [name, ...values].join('|') });
  return t(key, { detail: (name === 'migration_failed' ? values.slice(1) : values).join('|') });
}

function excelErrorText(name: string, values: string[]): string {
  if (name === 'excel_layout') {
    const [what = '', ...sheet] = values;
    const sheetName = sheet.join('|');
    return sheetName ? t('error.excel_layout', { what, sheet: sheetName }) : t('error.excel_layout_no_sheet', { what });
  }
  const text = t(`error.${name}`);
  const rowCount = name === 'excel_repeated_account' ? 2 : 1;
  if (values.length <= rowCount) return text;
  const [first, second] = values;
  const sheet = values.slice(rowCount).join('|');
  const place = rowCount === 2 ? t('excel_import.place_rows', { sheet, first, second }) : t('excel_import.place_row', { sheet, row: first });
  return `${text} ${place}`;
}

export function errorText(error: unknown): string {
  const code = String(error);
  if (code.startsWith('migration_failed|')) {
    const [, backup, detail] = code.split('|');
    return backup ? t('error.migration_failed', { backup, detail }) : t('error.migration_failed_no_backup', { detail });
  }
  if (code.startsWith('migration_backup_failed|')) return t('error.migration_backup_failed', { detail: code.slice('migration_backup_failed|'.length) });
  const [name, ...values] = code.split('|');
  if (name.startsWith('excel_') && dictionaries[current][`error.${name}`]) return excelErrorText(name, values);
  if (name === 'restore_failed') return t('error.restore_failed', { reason: restoreReason(values) });
  if (['restore_not_opened', 'restore_profile_closed'].includes(name)) return t(`error.${name}`, { backup: values[0], detail: values.slice(1).join('|') });
  if (name === 'import_row' || name === 'import_number') return errorText(values.slice(1).join('|'));
  if (name === 'import_missing_rate') return t('error.import_missing_rate', { currency: values[0] });
  if (name === 'import_undo_refund') return t('error.import_undo_refund', { date: dateLabel(values[0]), name: values.slice(1).join('|') });
  if (['refunded_line_removed', 'amount_below_refund', 'refund_above_left'].includes(name)) {
    const [amount, currency, ...category] = values;
    return t(`error.${name}`, { amount: money(Number(amount), currency), category: category.join('|') });
  }
  if (name === 'export_write_failed') return t('error.export_write_failed', { detail: values.join('|') });
  if (name === 'date_after_refund') return t('error.date_after_refund', { date: dateLabel(values[0]) });
  if (name === 'refund_currency_locked') return t('error.refund_currency_locked', { currency: values[0] });
  if (['account_number_taken', 'account_has_number', 'import_account_currency', 'import_opening_not_empty'].includes(name)) return t(`error.${name}`, { name: values.join('|') });
  const rule = existingImportRule(error);
  if (rule) return t('error.import_rule_exists', { pattern: rule.pattern, category: rule.category });
  if (['account_used_by_rules', 'category_used_by_rules'].includes(name)) {
    const { names, others }: { names: string[]; others: number } = JSON.parse(values.join('|'));
    const named = names.map((pattern) => t('import_rules.quoted', { pattern })).join(', ');
    return t(`error.${name}`, { names: others > 0 ? `${named} (+${others})` : named });
  }
  if (name.startsWith('bank_row_')) return t(`error.${name}`, { line: values[0], file: values.slice(1).join('|') });
  if (name === 'bank_file_other_bank') return t('error.bank_file_other_bank', { bank: t(`bank.${values[0]}`), file: values.slice(1).join('|') });
  if (name.startsWith('bank_file_') || name.startsWith('bank_zip_')) return t(`error.${name}`, { file: values.join('|') });
  const key = `error.${code}`;
  return dictionaries[current][key] ? t(key) : t('error.generic', { error: code });
}
