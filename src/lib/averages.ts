export function startedMonths(months: string[], current: string, first: string | null = null, last: string | null = null): number {
  return months.filter((month) => month <= current && (first === null || month >= first) && (last === null || month <= last)).length;
}

export function monthlyAverage(total: number, months: string[], current: string, first: string | null = null, last: string | null = null): number | null {
  const count = startedMonths(months, current, first, last);
  return count === 0 ? null : Math.round(total / count);
}

export function shownMonths(period: string[], current: string, hasAmount: (month: string) => boolean): string[] {
  const lastWithAmount = period.reduce<string | null>((last, month) => (hasAmount(month) ? month : last), null);
  return period.filter((month) => month <= current || (lastWithAmount !== null && month <= lastWithAmount));
}
