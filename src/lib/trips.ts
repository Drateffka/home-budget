import { intlLocale } from './i18n/index.svelte';

function day(date: string): Date {
  const [year, month, dayOfMonth] = date.split('-').map(Number);
  return new Date(year, month - 1, dayOfMonth);
}

export function tripDates(start: string | null, end: string | null): string {
  const format = new Intl.DateTimeFormat(intlLocale(), { day: 'numeric', month: '2-digit', year: 'numeric' });
  if (start && end) return format.formatRange(day(start), day(end));
  const one = start ?? end;
  return one ? format.format(day(one)) : '';
}

export function daysUntil(date: string, today: string): number {
  return Math.round((day(date).getTime() - day(today).getTime()) / 86400000);
}
