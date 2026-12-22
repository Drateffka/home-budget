import { tick } from 'svelte';
import { goto } from '$app/navigation';
import { api, photoAvatar, type AccountInput, type Asset, type DailyBackup, type Kind, type Profile, type PropertyScope, type RecurringRule, type Transaction, type TripScope } from './api';
import { currentMonth, shiftMonth, today } from './format';
import { photoBytes } from './photo';
import { errorText, setLocale, t, type Locale } from './i18n/index.svelte';
import { confirmEndImport, endImport } from './importSession.svelte';
import { confirmLeaving, isLeavingGuarded } from './leaving';
import { clearToasts, toast } from './toast.svelte';
import { version as appVersion } from '../../package.json';

export type Phase = 'loading' | 'welcome' | 'picker' | 'onboarding' | 'main';

export type RefundView =
  | { kind: 'form'; purchaseId: number }
  | { kind: 'details'; purchaseId: number; refundId: number | null; fromPurchase: boolean };

export const billsBadge = $state({ schedules: 0, attention: 0 });

export const app = $state({
  phase: 'loading' as Phase,
  profiles: [] as Profile[],
  profile: null as Profile | null,
  photos: {} as Record<string, string>,
  showPicker: true,
  initialized: false,
  settings: {} as Record<string, string>,
  baseCurrency: 'PLN',
  onboarding: false,
  month: currentMonth(),
  wholeYear: false,
  last12: false,
  assetFilter: null as PropertyScope,
  tripFilter: null as TripScope,
  assetGroups: { properties: [] as number[], vehicles: [] as number[], investments: [] as number[] },
  categoryFilter: [] as number[],
  accountFilter: [] as number[],
  accountHistory: null as number | null,
  version: 0,
  quickAdd: { open: false, editing: null as Transaction | null, rule: null as RecurringRule | null, preset: null as QuickAddPreset | null },
  financeSection: null as string | null,
  refund: null as RefundView | null,
  helpOpen: false,
  startupError: '',
  pickerError: '',
});

export type ScopeKind = 'property' | 'properties' | 'vehicle' | 'vehicles' | 'investment' | 'investments';

export function scopeKind(scope: PropertyScope): ScopeKind | null {
  if (scope === null) return null;
  if (scope === 'any') return 'properties';
  if (scope === 'vehicles') return 'vehicles';
  if (scope === 'investments') return 'investments';
  if (app.assetGroups.investments.includes(scope)) return 'investment';
  return app.assetGroups.vehicles.includes(scope) ? 'vehicle' : 'property';
}

export function propertyFilter(): PropertyScope {
  const kind = scopeKind(app.assetFilter);
  if (kind === 'property' || kind === 'properties') return app.settings.module_properties === '1' ? app.assetFilter : null;
  if (kind === 'vehicle' || kind === 'vehicles') return app.settings.module_vehicles === '1' ? app.assetFilter : null;
  if (kind === 'investment' || kind === 'investments') return app.settings.module_investments === '1' ? app.assetFilter : null;
  return null;
}

export function activeTripFilter(): TripScope {
  return app.settings.module_trips === '1' ? app.tripFilter : null;
}

export function matchesTrip(scope: TripScope, tripId: number | null | undefined): boolean {
  if (scope === null) return true;
  if (tripId == null) return false;
  return scope === 'any' || scope === tripId;
}

export function billsFilter(): PropertyScope {
  const scope = propertyFilter();
  const kind = scopeKind(scope);
  return kind === 'property' || kind === 'properties' ? scope : null;
}

export function matchesProperty(scope: PropertyScope, assetId: number | null): boolean {
  if (scope === null) return true;
  if (assetId === null) return false;
  if (scope === 'any') return app.assetGroups.properties.includes(assetId);
  if (scope === 'vehicles') return app.assetGroups.vehicles.includes(assetId);
  if (scope === 'investments') return app.assetGroups.investments.includes(assetId);
  return assetId === scope;
}

export function resetSharedFilters() {
  app.assetFilter = null;
  app.tripFilter = null;
  app.categoryFilter = [];
  app.accountFilter = [];
  app.accountHistory = null;
}

export function showAccountTransactions(accountId: number) {
  resetSharedFilters();
  app.accountFilter = [accountId];
  app.accountHistory = accountId;
  void goto('/month');
}

export function rememberAssetGroups(properties: Asset[], vehicles: Asset[], investments?: Asset[]) {
  app.assetGroups = {
    properties: properties.map((a) => a.id),
    vehicles: vehicles.map((a) => a.id),
    investments: investments ? investments.map((a) => a.id) : app.assetGroups.investments,
  };
}

export function dropMissingAsset(properties: Asset[], vehicles: Asset[], investments: Asset[] = []) {
  const scope = app.assetFilter;
  if (scope === null) return;
  const known =
    scope === 'any'
      ? properties.length > 0
      : scope === 'vehicles'
        ? vehicles.length > 0
        : scope === 'investments'
          ? investments.length > 0
          : [...properties, ...vehicles, ...investments].some((asset) => asset.id === scope);
  if (!known) app.assetFilter = null;
}

export function showPropertyTransactions(assetId: number, month: string) {
  resetSharedFilters();
  app.assetFilter = assetId;
  app.month = month;
  app.wholeYear = false;
  app.last12 = false;
}

export function periodBounds(): { from: string; to: string } {
  if (app.last12) {
    const to = currentMonth();
    return { from: shiftMonth(to, -11), to };
  }
  if (app.wholeYear) {
    const year = app.month.slice(0, 4);
    return { from: `${year}-01`, to: `${year}-12` };
  }
  return { from: app.month, to: app.month };
}

export function periodValue(): string {
  if (app.last12) return 'last12';
  return app.wholeYear ? `year:${app.month.slice(0, 4)}` : `month:${app.month}`;
}

export function choosePeriod(value: string) {
  const [kind, choice] = value.split(':');
  app.last12 = kind === 'last12';
  app.wholeYear = kind === 'year';
  if (kind === 'last12') app.month = currentMonth();
  else if (kind === 'year') app.month = `${choice}-${app.month.slice(5)}`;
  else app.month = choice;
}

export function refresh() {
  app.version += 1;
}

export function toastDeleted(text: string, token: number) {
  toast.success(text, { action: undoAction(token) });
}

function undoAction(token: number) {
  return { label: t('common.undo'), run: () => undoDelete(token) };
}

async function undoDelete(token: number) {
  try {
    await api.undoDelete(token);
    refresh();
    toast.success(t('common.undo_done'));
  } catch (e) {
    toast.error(errorText(e), ['undo_blocked', 'refund_undo_conflict', 'account_number_undo_conflict'].includes(String(e)) ? { action: undoAction(token) } : undefined);
  }
}

export function applyTheme(theme: string) {
  const dark = theme === 'dark' || (theme === 'system' && window.matchMedia('(prefers-color-scheme: dark)').matches);
  document.documentElement.dataset.theme = dark ? 'dark' : 'light';
}

export async function loadProfiles() {
  const state = await api.listProfiles();
  app.profiles = state.profiles;
  app.photos = state.photos;
  app.showPicker = state.show_picker;
  app.profile = state.profiles.find((p) => p.id === state.active) ?? null;
  return state;
}

export async function startApp() {
  applyTheme('system');
  const state = await loadProfiles();
  setLocale(state.last_locale === 'en' ? 'en' : 'pl');
  if (state.profiles.length === 0) {
    app.phase = 'welcome';
    return;
  }
  if (!state.show_picker && state.last_profile) {
    try {
      await openProfile(state.last_profile);
      return;
    } catch (e) {
      app.pickerError = errorText(e);
      app.phase = 'picker';
      return;
    }
  }
  app.phase = 'picker';
}

export async function openProfile(id: string) {
  await showOpenedProfile(id, await api.openProfile(id));
}

export async function showOpenedProfile(id: string, backup: DailyBackup) {
  resetTransactionDialogs();
  closeHelp();
  clearToasts();
  app.startupError = '';
  app.pickerError = '';
  app.month = currentMonth();
  app.wholeYear = false;
  app.last12 = false;
  resetSharedFilters();
  app.profile = app.profiles.find((p) => p.id === id) ?? null;
  await loadAppState();
  app.phase = app.onboarding ? 'onboarding' : 'main';
  refresh();
  toastDailyBackup(backup);
}

function toastDailyBackup(backup: DailyBackup) {
  if (backup.status === 'moved') toast.warning(t('backup.moved', { custom: backup.custom, used: backup.used }));
  if (backup.status === 'error') toast.error(t('backup.daily_failed', { error: backup.code }));
}

function shownPhoto(avatar: Profile['avatar'], photo: string | null) {
  return avatar === photoAvatar ? photo : null;
}

function rememberPhoto(id: string, photo: string | null) {
  const others = Object.fromEntries(Object.entries(app.photos).filter(([key]) => key !== id));
  app.photos = photo ? { ...others, [id]: photo } : others;
}

export async function createAndOpenProfile(name: string, avatar: Profile['avatar'], locale: Locale, photo: string | null) {
  photo = shownPhoto(avatar, photo);
  const profile = await api.createProfile(name, avatar, locale, photoBytes(photo));
  app.profiles = [...app.profiles, profile];
  rememberPhoto(profile.id, photo);
  await openProfile(profile.id);
  await markHelpSeen();
}

export function helpHasNews() {
  return app.settings.help_seen_version !== appVersion;
}

export async function markHelpSeen() {
  if (helpHasNews()) await updateSetting('help_seen_version', appVersion);
}

export function openHelp() {
  app.helpOpen = true;
}

export function closeHelp() {
  app.helpOpen = false;
}

export async function switchProfile() {
  if (!(await confirmLeaving()) || !(await confirmEndImport())) return;
  resetTransactionDialogs();
  closeHelp();
  clearToasts();
  await api.closeProfile();
  resetSharedFilters();
  await loadProfiles();
  app.phase = 'picker';
}

export function showRestoreError(error: unknown) {
  if (!/^restore_(not_opened|profile_closed)\|/.test(String(error))) {
    toast.error(errorText(error));
    refresh();
    return;
  }
  showPickerWithError(error);
}

export function showPickerWithError(error: unknown) {
  endImport();
  resetTransactionDialogs();
  closeHelp();
  clearToasts();
  resetSharedFilters();
  app.profile = null;
  app.pickerError = errorText(error);
  app.phase = 'picker';
}

export async function importProfile(path: string, name: string, avatar: Profile['avatar'], photo: string | null) {
  photo = shownPhoto(avatar, photo);
  const profile = await api.importProfile(path, name, avatar, photoBytes(photo));
  app.profiles = [...app.profiles, profile];
  rememberPhoto(profile.id, photo);
  app.phase = 'picker';
  return profile;
}

export async function deleteProfile(id: string) {
  const backup = await api.deleteProfile(id);
  const wasActive = app.profile?.id === id;
  if (wasActive) {
    endImport();
    resetTransactionDialogs();
    clearToasts();
  }
  await loadProfiles();
  if (app.profiles.length === 0) app.phase = 'welcome';
  else if (wasActive) app.phase = 'picker';
  return backup;
}

export async function updateProfile(name: string, avatar: Profile['avatar'], photo: string | null) {
  if (!app.profile) return;
  photo = shownPhoto(avatar, photo);
  const updated = await api.renameProfile(app.profile.id, name, avatar, photoBytes(photo));
  rememberPhoto(updated.id, photo);
  app.profile = updated;
  app.profiles = app.profiles.map((p) => (p.id === updated.id ? updated : p));
}

export async function updateShowPicker(show: boolean) {
  await api.setShowPicker(show);
  app.showPicker = show;
}

export async function loadAppState() {
  const state = await api.appState();
  app.initialized = state.initialized;
  app.settings = state.settings;
  app.baseCurrency = state.base_currency;
  app.onboarding = state.onboarding;
  setLocale((state.settings.locale as Locale) ?? 'pl');
  applyTheme(state.settings.theme ?? 'system');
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

export async function finishOnboarding(accounts: AccountInput[]) {
  await api.completeOnboarding(accounts);
  app.onboarding = false;
  app.phase = 'main';
  refresh();
}

let dialogOpener: HTMLElement | null = null;
let refundWasOpen = false;

export function transactionDialogOpen(): boolean {
  return app.quickAdd.open || app.refund !== null;
}

function rememberOpener() {
  if (transactionDialogOpen()) return;
  dialogOpener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
  refundWasOpen = false;
}

async function returnFocus() {
  await tick();
  if (!refundWasOpen || transactionDialogOpen()) return;
  refundWasOpen = false;
  if (dialogOpener?.isConnected) dialogOpener.focus();
  else document.querySelector<HTMLElement>('.page-head button')?.focus({ preventScroll: true });
}

export function forgetOpener() {
  dialogOpener = null;
}

function resetTransactionDialogs() {
  refundWasOpen = false;
  app.refund = null;
  closeQuickAdd();
}

export type QuickAddPreset = {
  assetId?: number;
  categoryId?: number | null;
  kind?: Kind;
  description?: string;
  amount?: number;
  loan?: { id: number; side: 'from' | 'to' | 'none' };
};

export function openQuickAdd(editing: Transaction | null = null, preset: QuickAddPreset | null = null) {
  if (editing && isLeavingGuarded()) return;
  rememberOpener();
  app.refund = null;
  app.quickAdd = { open: true, editing, rule: null, preset };
}

export function openRuleEdit(rule: RecurringRule) {
  rememberOpener();
  app.quickAdd = { open: true, editing: null, rule, preset: null };
}

export function closeQuickAdd() {
  app.quickAdd = { open: false, editing: null, rule: null, preset: null };
  returnFocus();
}

function showRefund(view: RefundView) {
  rememberOpener();
  refundWasOpen = true;
  app.refund = view;
  app.quickAdd = { open: false, editing: null, rule: null, preset: null };
}

export function openRefundForm(purchaseId: number) {
  showRefund({ kind: 'form', purchaseId });
}

export function openRefundDetails(purchaseId: number, refundId: number | null, fromPurchase: boolean) {
  showRefund({ kind: 'details', purchaseId, refundId, fromPurchase });
}

export function closeRefund() {
  app.refund = null;
  returnFocus();
}

export async function openPurchaseFromRefund(purchaseId: number) {
  const view = app.refund;
  try {
    const purchase = await api.getTransaction(purchaseId);
    if (view && app.refund === view) openQuickAdd(purchase);
  } catch (e) {
    if (!view || app.refund !== view) return;
    closeRefund();
    toast.error(errorText(e));
  }
}

export type CategoryScope = 'general' | 'property' | 'vehicle' | 'trip';

export async function openCategoryEditor(scope: CategoryScope) {
  if (!(await confirmLeaving())) return;
  const id = scope === 'general' ? 'categories' : `${scope}-categories`;
  refundWasOpen = false;
  closeQuickAdd();
  app.financeSection = scope;
  await goto('/settings/finance');
  setTimeout(() => {
    const heading = document.getElementById(id);
    heading?.focus({ preventScroll: true });
    heading?.scrollIntoView({ block: 'center' });
  });
}
