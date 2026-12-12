import { api, type ReminderKind, type VehicleReminder } from './api';
import { dateLabel, numberText, today } from './format';
import { t } from './i18n/index.svelte';
import { kmText, pluralKey } from './vehicles';

export const reminderKinds: ReminderKind[] = ['insurance', 'inspection', 'oil_service', 'tyres', 'other'];

export const vehicleAlerts = $state({ unseen: 0, reminders: [] as VehicleReminder[] });

let request = 0;

export async function syncVehicleAlerts(insideModule: boolean) {
  const id = ++request;
  try {
    if (insideModule) await api.markVehicleRemindersSeen(today());
    const alerts = await api.reminderAlerts(today());
    if (id !== request) return;
    vehicleAlerts.unseen = alerts.unseen;
    vehicleAlerts.reminders = alerts.reminders;
  } catch {
    if (id !== request) return;
    vehicleAlerts.unseen = 0;
    vehicleAlerts.reminders = [];
  }
}

function daysBetween(from: string, to: string) {
  const day = (date: string) => {
    const [y, m, d] = date.split('-').map(Number);
    return Date.UTC(y, m - 1, d);
  };
  return Math.round((day(to) - day(from)) / 86_400_000);
}

function daysText(count: number) {
  return t(pluralKey('reminder.days', count), { count: numberText(count) });
}

type Trigger = { kind: 'date'; days: number } | { kind: 'km'; km: number } | null;

function deciding(reminder: VehicleReminder, now: string): Trigger {
  const byDate = reminder.due_date === null ? null : daysBetween(now, reminder.due_date);
  const byKm = reminder.due_odometer_km === null || reminder.latest_odometer_km === null ? null : reminder.due_odometer_km - reminder.latest_odometer_km;
  const dateRank = byDate === null ? -1 : byDate < 0 ? 2 : byDate <= 30 ? 1 : 0;
  const kmRank = byKm === null ? -1 : byKm <= 0 ? 2 : byKm <= 1000 ? 1 : 0;
  if (kmRank >= 0 && kmRank >= dateRank) return { kind: 'km', km: byKm ?? 0 };
  if (dateRank >= 0) return { kind: 'date', days: byDate ?? 0 };
  return null;
}

export function reminderPill(reminder: VehicleReminder, now = today()): string {
  if (reminder.done_at) return t('reminder.done_on', { date: dateLabel(reminder.done_at) });
  const trigger = deciding(reminder, now);
  if (trigger === null) return reminder.due_odometer_km === null ? '–' : t('reminder.at', { value: kmText(reminder.due_odometer_km) });
  const left = trigger.kind === 'date' ? daysText(Math.abs(trigger.days)) : kmText(Math.abs(trigger.km));
  if (reminder.status === 'overdue') return t('reminder.pill_overdue', { value: left });
  if (reminder.status === 'upcoming') return t('reminder.pill_upcoming', { value: left });
  return t('reminder.pill_in', { value: left });
}

export function statusShort(reminder: VehicleReminder): string {
  return reminder.status === 'overdue' ? t('reminder.overdue') : t('reminder.upcoming');
}

export function dueText(reminder: VehicleReminder): string {
  const date = reminder.due_date ? dateLabel(reminder.due_date) : null;
  const km = reminder.due_odometer_km === null ? null : kmText(reminder.due_odometer_km);
  if (date && km) return t('reminder.due_both', { km, date });
  if (km) return t('reminder.at', { value: km });
  return date ? t('reminder.due_date', { date }) : '';
}

export function repeatText(reminder: VehicleReminder): string {
  const months = reminder.repeat_months;
  const km = reminder.repeat_km === null ? null : kmText(reminder.repeat_km);
  if (months && km) return t('reminder.repeat_both', { km, months });
  if (km) return t('reminder.repeat_km', { km });
  if (months) return t(reminder.kind === 'insurance' ? 'reminder.repeat_months_due' : 'reminder.repeat_months_done', { months });
  return '';
}

export function reminderDetails(reminder: VehicleReminder): string {
  if (reminder.done_at) return reminder.done_odometer_km === null ? '' : t('reminder.at', { value: kmText(reminder.done_odometer_km) });
  return [dueText(reminder), repeatText(reminder)].filter(Boolean).join(' · ');
}

export function nextText(next: VehicleReminder | undefined): string {
  if (!next) return '';
  const date = next.due_date ? dateLabel(next.due_date) : null;
  const km = next.due_odometer_km === null ? null : kmText(next.due_odometer_km);
  if (date && km) return t('reminder.next_both', { date, km });
  if (date) return t('reminder.next_date', { date });
  return km ? t('reminder.next_km', { km }) : '';
}
