import { api, type Transaction } from './api';
import { currentMonth, today } from './format';
import { errorText, setLocale, type Locale } from './i18n/index.svelte';

export const app = $state({
  ready: false,
  initialized: false,
  settings: {} as Record<string, string>,
  baseCurrency: 'PLN',
  month: currentMonth(),
  version: 0,
  quickAdd: { open: false, editing: null as Transaction | null },
  startupError: '',
});

export function refresh() {
  app.version += 1;
}

export function applyTheme(theme: string) {
  const dark = theme === 'dark' || (theme === 'system' && window.matchMedia('(prefers-color-scheme: dark)').matches);
  document.documentElement.dataset.theme = dark ? 'dark' : 'light';
}

export async function loadAppState() {
  const state = await api.appState();
  app.initialized = state.initialized;
  app.settings = state.settings;
  app.baseCurrency = state.base_currency;
  setLocale((state.settings.locale as Locale) ?? 'pl');
  applyTheme(state.settings.theme ?? 'system');
  app.ready = true;
  if (state.initialized) runStartupTasks(state.settings);
}

async function runStartupTasks(settings: Record<string, string>) {
  const day = today();
  const created = await api.runAutoRecurring(day).catch((e) => {
    app.startupError = errorText(e);
    return 0;
  });
  const fetchRates = settings.nbp_enabled === '1' && settings.nbp_last_fetch !== day;
  if (fetchRates) await api.fetchNbpRates().catch(() => null);
  if (created > 0 || fetchRates) refresh();
}

export async function updateSetting(key: string, value: string) {
  await api.setSetting(key, value);
  app.settings = { ...app.settings, [key]: value };
  if (key === 'locale') setLocale(value as Locale);
  if (key === 'theme') applyTheme(value);
}

export function openQuickAdd(editing: Transaction | null = null) {
  app.quickAdd = { open: true, editing };
}

export function closeQuickAdd() {
  app.quickAdd = { open: false, editing: null };
}
