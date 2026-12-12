import { money, numberText } from './format';
import { intlLocale, t } from './i18n/index.svelte';

export function costPerKmText(value: number | null | undefined, currency: string): string {
  return value == null ? '–' : money(Math.round(value), currency, 2);
}

export function consumptionText(value: number | null | undefined): string {
  return value == null ? '–' : t('vehicles.litres', { value: numberText(value, 1) });
}

export function kmText(value: number | null | undefined): string {
  return value == null ? '–' : t('vehicles.km', { value: numberText(value) });
}

export function litresText(value: number | null | undefined): string {
  return value == null ? '–' : t('vehicles.litres', { value: numberText(value, 2) });
}

export function pluralKey(key: string, count: number): string {
  const form = new Intl.PluralRules(intlLocale()).select(count);
  return `${key}_${form === 'one' || form === 'few' ? form : 'many'}`;
}

export function periodYears(year: number, startDate: string | null): number[] {
  const first = Math.min(startDate === null ? year : Number(startDate.slice(0, 4)), year);
  return Array.from({ length: year - first + 1 }, (_, i) => year - i);
}

export function earliestStart(dates: (string | null)[]): string | null {
  const known = dates.filter((date): date is string => date !== null).sort();
  return known[0] ?? null;
}
