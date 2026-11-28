import { api, type Transaction } from './api';
import { currentMonth } from './format';
import { setLocale, type Locale } from './i18n/index.svelte';

export const app = $state({
  ready: false,
  initialized: false,
  settings: {} as Record<string, string>,
  baseCurrency: 'PLN',
  month: currentMonth(),
  version: 0,
  quickAdd: { open: false, editing: null as Transaction | null },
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
