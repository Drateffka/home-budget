import { invoke } from '@tauri-apps/api/core';

export type Kind = 'income' | 'expense' | 'transfer';
export type AccountType = 'current' | 'savings' | 'cash' | 'investment' | 'loan';
export type PropertyScope = number | 'any' | null;

const anyPropertyId = 0;

function scopeParam(scope: PropertyScope): number | null {
  return scope === 'any' ? anyPropertyId : scope;
}

export type DateRange = { from: string; to: string };

export interface LineFilter {
  scope: PropertyScope;
  categoryIds: number[];
  accountIds: number[];
  range: DateRange | null;
}

function filterParam(filter: LineFilter) {
  return {
    asset_id: scopeParam(filter.scope),
    category_ids: filter.categoryIds,
    account_ids: filter.accountIds,
    from: filter.range?.from ?? null,
    to: filter.range?.to ?? null,
  };
}

export interface AppState {
  initialized: boolean;
  settings: Record<string, string>;
  base_currency: string;
  onboarding: boolean;
}

export const avatars = ['odi-sage', 'odi-blue', 'odi-plum', 'odi-terracotta', 'odi-graphite', 'odi-mustard', 'initials'] as const;

export const photoAvatar = 'photo';

export type Avatar = (typeof avatars)[number] | typeof photoAvatar;

export interface Profile {
  id: string;
  name: string;
  avatar: Avatar;
  created: string;
}

export interface ProfilesState {
  profiles: Profile[];
  last_profile: string | null;
  show_picker: boolean;
  active: string | null;
  last_locale: string | null;
  photos: Record<string, string>;
}

export interface ImportCandidate {
  path: string;
  name: string;
  avatar: Avatar;
  photo: string | null;
}

export interface Currency {
  code: string;
  name: string;
  is_base: boolean;
  rate: number | null;
  rate_date: string | null;
  nbp: boolean;
  in_use: boolean;
}

export interface Account {
  id: number;
  name: string;
  type: AccountType;
  loan_direction: 'lent' | 'borrowed' | null;
  counterparty: string | null;
  due_date: string | null;
  currency: string;
  opening_balance: number;
  opening_date: string;
  notes: string;
  archived: boolean;
  balance: number;
  current_balance: number;
  base_balance: number | null;
  month_change: number;
  in_use: boolean;
}

export type AccountInput = Omit<Account, 'id' | 'archived' | 'balance' | 'current_balance' | 'base_balance' | 'month_change' | 'in_use'>;

export type AssetKind = 'real_estate' | 'vehicle' | 'precious_metal' | 'securities' | 'other';
export type AssetRole = 'own_use' | 'rental' | 'vehicle';

export interface Asset {
  id: number;
  kind: AssetKind;
  role: AssetRole;
  name: string;
  purchase_date: string | null;
  purchase_price: number | null;
  currency: string;
  notes: string;
  archived: boolean;
  value: number | null;
  value_date: string | null;
  disposal: Disposal | null;
  disposed_on: string | null;
  sale_price: number | null;
  sale_account_id: number | null;
  sale_account_name: string | null;
  sale_currency: string | null;
  disposal_note: string;
  property_type_id: number | null;
  property_type_name: string | null;
}

export interface PropertyType {
  id: number;
  name: string;
  sort_order: number;
  usage: number;
}

export type Disposal = 'sold' | 'handed_over';

export type AssetInput = Pick<Asset, 'kind' | 'role' | 'name' | 'purchase_date' | 'purchase_price' | 'currency' | 'notes' | 'property_type_id'>;

export interface DisposalInput {
  disposal: Disposal;
  date: string;
  price: number | null;
  account_id: number | null;
  note: string;
}

export interface Valuation {
  date: string;
  value: number;
  source: 'manual' | 'purchase' | 'capitalised' | 'refund';
  line_id: number | null;
  transaction_id: number | null;
  description: string | null;
  category: string | null;
  refund_id: number | null;
}

export interface PropertyMonthRow {
  asset_id: number;
  role: AssetRole;
  income: number;
  costs: number;
  capex: number;
  result: number;
}

export interface PropertyMonth {
  month: string;
  rows: PropertyMonthRow[];
  totals: {
    rental_income: number;
    rental_costs: number;
    rental_capex: number;
    rental_result: number;
    own_use_costs: number;
    own_use_capex: number;
  };
}

export interface PropertyDetailRow {
  category_id: number;
  name: string;
  kind: 'income' | 'expense';
  values: number[];
  total: number;
}

export interface CapexLine {
  transaction_id: number;
  date: string;
  description: string;
  category: string;
  amount: number;
  increases_value: boolean;
}

export interface PropertyComparisonRow {
  asset_id: number;
  name: string;
  role: AssetRole;
  costs: number;
  average: number;
}

export interface PropertyDetail {
  asset_id: number;
  month: string;
  months: string[];
  rows: PropertyDetailRow[];
  income: number[];
  costs: number[];
  capex: number[];
  result: number[];
  totals: { income: number; costs: number; capex: number; result: number; average_costs: number };
  capex_lines: CapexLine[];
  value: number | null;
  value_date: string | null;
  value_base: number | null;
  yield_rate: number | null;
  comparison: PropertyComparisonRow[];
}

export type BillFrequency = 'monthly' | 'bimonthly' | 'quarterly' | 'yearly';

export interface BillSchedule {
  id: number;
  asset_id: number;
  asset_name: string;
  category_id: number;
  category_name: string;
  frequency: BillFrequency;
  due_day: number;
  expected_amount: number | null;
  grace_days: number;
  active_from: string;
  active_to: string | null;
  average: number;
  expected: number;
  in_use: boolean;
  recurring: { rule_id: number; description: string }[];
}

export interface BillScheduleInput {
  asset_id: number;
  category_id: number;
  frequency: BillFrequency;
  due_day: number;
  expected_amount: number | null;
  grace_days: number;
  active_from: string;
}

export type BillStatus = 'none' | 'paid' | 'late' | 'unusual' | 'missing' | 'pending' | 'skipped';

export interface BillCell {
  month: string;
  status: BillStatus;
  due_date: string | null;
  deadline: string | null;
  window_start: string | null;
  window_end: string | null;
  paid: number | null;
  expected: number;
  recurring: { rule_id: number; date: string; description: string } | null;
  payments: BillPayment[];
  move_to: string[];
  acknowledged: boolean;
}

export interface BillPayment {
  transaction_id: number;
  date: string;
  description: string;
  amount: number;
  manual: boolean;
}

export interface BillHistoryPayment {
  transaction_id: number;
  date: string;
  description: string;
  amount: number;
  period: string | null;
  manual: boolean;
}

export interface BillsBoardRow {
  schedule_id: number;
  asset_id: number;
  asset_name: string;
  category_id: number;
  category_name: string;
  frequency: BillFrequency;
  due_day: number;
  grace_days: number;
  expected_amount: number | null;
  active_to: string | null;
  cells: BillCell[];
}

export interface BillsBoard {
  schedules: number;
  months: string[];
  rows: BillsBoardRow[];
  problems: BillProblem[];
}

export interface BillProblem {
  schedule_id: number;
  asset_id: number;
  asset_name: string;
  category_name: string;
  month: string;
  status: 'missing' | 'unusual';
}

export interface BillTrendSeries {
  category_id: number;
  asset_id: number;
  asset_name: string;
  values: (number | null)[];
}

export interface BillTrend {
  months: string[];
  categories: { category_id: number; category_name: string }[];
  series: BillTrendSeries[];
}

export interface RemovedSchedule {
  token: number | null;
  ended: string | null;
}

export type CategoryScope = 'general' | 'property' | 'property_group';

export interface Category {
  id: number;
  kind: 'income' | 'expense';
  expense_class: 'operating' | 'capital' | null;
  name: string;
  parent_id: number | null;
  sort_order: number;
  scope: CategoryScope;
  archived: boolean;
  usage: number;
  plans: number;
  rules: number;
  bills: number;
}

export interface Line {
  id?: number;
  amount: number;
  category_id: number | null;
  category_name?: string | null;
  asset_id: number | null;
  asset_name?: string | null;
  increases_asset_value?: boolean;
  base_amount?: number;
  refunded?: number;
  net_base_amount?: number;
}

export interface Transaction {
  id: number;
  kind: Kind;
  date: string;
  description: string;
  account_id: number;
  account_name: string;
  currency: string;
  to_account_id: number | null;
  to_account_name: string | null;
  to_currency: string | null;
  amount: number;
  amount_to: number | null;
  base_amount: number;
  refunded: number;
  net_base_amount: number;
  recurring_id: number | null;
  sale_asset_id: number | null;
  lines: Line[];
}

export interface TransactionInput {
  kind: Kind;
  date: string;
  description: string;
  account_id: number;
  to_account_id: number | null;
  amount: number;
  amount_to: number | null;
  lines: Line[];
}

export interface RefundInput {
  transaction_id: number;
  date: string;
  lines: { line_id: number; amount: number }[];
  payouts: { account_id: number; amount: number; received: number | null }[];
}

export interface RefundLine {
  line_id: number;
  category_id: number | null;
  category_name: string | null;
  asset_id: number | null;
  asset_name: string | null;
  amount: number;
}

export interface RefundPayout {
  account_id: number;
  account_name: string;
  currency: string;
  amount: number;
  received: number;
}

export interface Refund {
  id: number;
  transaction_id: number;
  date: string;
  amount: number;
  currency: string;
  description: string;
  purchase_date: string;
  purchase_amount: number;
  purchase_refunded: number;
  lines: RefundLine[];
  payouts: RefundPayout[];
}

export interface Suggestion {
  description: string;
  kind: Kind;
  category_id: number | null;
  asset_id: number | null;
  account_id: number;
  amount: number;
}

export interface MonthSummary {
  month: string;
  income: number;
  operating_expenses: number;
  capital_expenses: number;
  result: number;
  cash_flow: number;
  savings_rate: number | null;
  net_worth: number;
  net_worth_change: number;
  missing_rate: boolean;
  planned_expenses: number;
  left_in_budget: number;
}

export interface YearMonth {
  month: string;
  income: number;
  operating_expenses: number;
  capital_expenses: number;
  net_worth: number | null;
  net_worth_change: number | null;
}

export interface CategoryMonth {
  category_id: number;
  name: string;
  kind: 'income' | 'expense';
  month: string;
  total: number;
}

export interface BudgetRow {
  category_id: number;
  name: string;
  kind: 'income' | 'expense';
  scope: CategoryScope;
  planned: number | null;
  actual: number;
  previous_actual: number;
  average: number;
}

export interface YearBudget {
  planned_months: number;
  rows: BudgetRow[];
}

export type Frequency = 'weekly' | 'monthly' | 'yearly';

export interface BillLink {
  schedule_id: number;
  asset_name: string;
  category_name: string;
}

export interface CatchUp {
  created: number;
  pending: number;
}

export interface RecurringRule {
  id: number;
  frequency: Frequency;
  interval: number;
  auto_confirm: boolean;
  start_date: string;
  end_date: string | null;
  next_date: string | null;
  template: TransactionInput;
  kind: Kind;
  description: string;
  amount: number;
  currency: string;
  account_name: string | null;
  category_name: string | null;
  bills: BillLink[];
}

export interface RuleInput {
  template: TransactionInput;
  frequency: Frequency;
  interval: number;
  end_date: string | null;
  auto_confirm: boolean;
}

export interface PendingOccurrence {
  rule_id: number;
  date: string;
  kind: Kind;
  description: string;
  amount: number;
  currency: string;
  account_name: string | null;
  category_name: string | null;
  bills: BillLink[];
}

export interface BackupFile {
  name: string;
  size: number;
}

export type DailyBackup = { status: 'ok' } | { status: 'moved'; custom: string; used: string } | { status: 'error'; code: string };

export const api = {
  appState: () => invoke<AppState>('app_state'),
  listProfiles: () => invoke<ProfilesState>('list_profiles'),
  createProfile: (name: string, avatar: Avatar, locale: string, photo: number[] | null) => invoke<Profile>('create_profile', { name, avatar, locale, photo }),
  openProfile: (id: string) => invoke<DailyBackup>('open_profile', { id }),
  renameProfile: (id: string, name: string, avatar: Avatar, photo: number[] | null) => invoke<Profile>('rename_profile', { id, name, avatar, photo }),
  setShowPicker: (show: boolean) => invoke<void>('set_show_picker', { show }),
  exportProfile: (id: string) => invoke<string | null>('export_profile', { id }),
  pickImportFile: () => invoke<ImportCandidate | null>('pick_import_file'),
  importProfile: (path: string, name: string, avatar: Avatar, photo: number[] | null) => invoke<Profile>('import_profile', { path, name, avatar, photo }),
  deleteProfile: (id: string) => invoke<string | null>('delete_profile', { id }),
  closeProfile: () => invoke<void>('close_profile'),
  setSetting: (key: string, value: string) => invoke<void>('set_setting', { key, value }),
  listCurrencies: () => invoke<Currency[]>('list_currencies'),
  addCurrency: (code: string, name: string) => invoke<string>('add_currency', { code, name }),
  deleteCurrency: (code: string) => invoke<void>('delete_currency', { code }),
  setBaseCurrency: (code: string) => invoke<void>('set_base_currency', { code }),
  completeOnboarding: (accounts: AccountInput[]) => invoke<void>('complete_onboarding', { accounts }),
  setRate: (currency: string, date: string, rate: number) => invoke<void>('set_rate', { currency, date, rate }),
  listAccounts: (month: string, fromMonth: string | null = null) => invoke<Account[]>('list_accounts', { month, fromMonth }),
  createAccount: (input: AccountInput) => invoke<number>('create_account', { input }),
  updateAccount: (id: number, input: AccountInput) => invoke<void>('update_account', { id, input }),
  setAccountArchived: (id: number, archived: boolean) => invoke<void>('set_account_archived', { id, archived }),
  deleteAccount: (id: number) => invoke<number>('delete_account', { id }),
  listAssets: (includeArchived: boolean) => invoke<Asset[]>('list_assets', { includeArchived }),
  createAsset: (input: AssetInput) => invoke<number>('create_asset', { input }),
  listPropertyTypes: () => invoke<PropertyType[]>('list_property_types'),
  createPropertyType: (name: string) => invoke<number>('create_property_type', { name }),
  renamePropertyType: (id: number, name: string) => invoke<void>('rename_property_type', { id, name }),
  deletePropertyType: (id: number) => invoke<number>('delete_property_type', { id }),
  updateAsset: (id: number, input: AssetInput) => invoke<void>('update_asset', { id, input }),
  disposeProperty: (id: number, input: DisposalInput, today: string) => invoke<void>('dispose_property', { id, input, today }),
  undoPropertyDisposal: (id: number) => invoke<void>('undo_property_disposal', { id }),
  listAssetValuations: (assetId: number) => invoke<Valuation[]>('list_asset_valuations', { assetId }),
  saveAssetValuation: (assetId: number, originalDate: string | null, date: string, value: number, today: string) =>
    invoke<void>('save_asset_valuation', { assetId, originalDate, date, value, today }),
  deleteAssetValuation: (assetId: number, date: string) => invoke<number>('delete_asset_valuation', { assetId, date }),
  propertyMonth: (month: string) => invoke<PropertyMonth>('property_month', { month }),
  propertyDetail: (assetId: number, month: string) => invoke<PropertyDetail>('property_detail', { assetId, month }),
  listBillSchedules: (assetId: number | null, month: string, today: string) =>
    invoke<BillSchedule[]>('list_bill_schedules', { assetId, month, today }),
  billAverage: (scheduleId: number | null, input: BillScheduleInput, month: string, today: string) =>
    invoke<number>('bill_average', { scheduleId, input, month, today }),
  createBillSchedule: (input: BillScheduleInput) => invoke<number>('create_bill_schedule', { input }),
  updateBillSchedule: (id: number, input: BillScheduleInput) => invoke<void>('update_bill_schedule', { id, input }),
  removeBillSchedule: (id: number, today: string) => invoke<RemovedSchedule>('remove_bill_schedule', { id, today }),
  billsBoard: (month: string, periods: number, today: string, assetId: number | null = null) =>
    invoke<BillsBoard>('bills_board', { month, periods, today, assetId }),
  acknowledgeBillProblems: (problems: { schedule_id: number; month: string; status: string }[]) =>
    invoke<void>('acknowledge_bill_problems', { problems }),
  setBillSkip: (scheduleId: number, month: string, skipped: boolean) => invoke<void>('set_bill_skip', { scheduleId, month, skipped }),
  setBillPaymentPeriod: (scheduleId: number, transactionId: number, period: string | null) =>
    invoke<void>('set_bill_payment_period', { scheduleId, transactionId, period }),
  billTrend: (month: string, months: number) => invoke<BillTrend>('bill_trend', { month, months }),
  billHistory: (assetId: number, categoryId: number, today: string) =>
    invoke<BillHistoryPayment[]>('bill_history', { assetId, categoryId, today }),
  listCategories: () => invoke<Category[]>('list_categories'),
  createCategory: (kind: string, name: string, expenseClass: string | null, scope: 'general' | 'property' = 'general') =>
    invoke<number>('create_category', { kind, name, expenseClass, scope }),
  updateCategory: (id: number, name: string, expenseClass: string | null) =>
    invoke<void>('update_category', { id, name, expenseClass }),
  setCategoryArchived: (id: number, archived: boolean) => invoke<void>('set_category_archived', { id, archived }),
  deleteCategory: (id: number) => invoke<number>('delete_category', { id }),
  mergeCategory: (fromId: number, intoId: number) => invoke<void>('merge_category', { fromId, intoId }),
  listTransactions: (period: string, scope: PropertyScope = null) => invoke<Transaction[]>('list_transactions', { month: period, assetId: scopeParam(scope) }),
  searchTransactions: (query: string, limit: number, scope: PropertyScope = null) =>
    invoke<Transaction[]>('search_transactions', { query, limit, assetId: scopeParam(scope) }),
  getTransaction: (id: number) => invoke<Transaction>('get_transaction', { id }),
  createTransaction: (input: TransactionInput) => invoke<number>('create_transaction', { input }),
  updateTransaction: (id: number, input: TransactionInput) => invoke<number>('update_transaction', { id, input }),
  deleteTransaction: (id: number) => invoke<number>('delete_transaction', { id }),
  undoDelete: (token: number) => invoke<string>('undo_delete', { token }),
  createRefund: (input: RefundInput, today: string) => invoke<number>('create_refund', { input, today }),
  deleteRefund: (id: number) => invoke<number>('delete_refund', { id }),
  listRefunds: (period: string | null, query: string | null, scope: PropertyScope = null, limit: number | null = null) =>
    invoke<Refund[]>('list_refunds', { period, query, assetId: scopeParam(scope), limit }),
  purchaseRefunds: (transactionId: number) => invoke<Refund[]>('purchase_refunds', { transactionId }),
  suggest: (prefix: string) => invoke<Suggestion[]>('suggest', { prefix }),
  monthSummary: (month: string) => invoke<MonthSummary>('month_summary', { month }),
  yearTotal: (year: number) => invoke<MonthSummary>('year_total', { year }),
  yearSummary: (year: number, filter: LineFilter) => invoke<YearMonth[]>('year_summary', { year, filter: filterParam(filter) }),
  categoryMonths: (fromMonth: string, toMonth: string, filter: LineFilter) =>
    invoke<CategoryMonth[]>('category_months', { fromMonth, toMonth, filter: filterParam(filter) }),
  budget: (month: string) => invoke<BudgetRow[]>('budget', { month }),
  yearBudget: (year: number) => invoke<YearBudget>('year_budget', { year }),
  setBudget: (month: string, categoryId: number, planned: number | null) =>
    invoke<void>('set_budget', { month, categoryId, planned }),
  copyBudget: (fromMonth: string, toMonth: string) => invoke<void>('copy_budget', { fromMonth, toMonth }),
  listRecurring: () => invoke<RecurringRule[]>('list_recurring'),
  pendingRecurring: (today: string) => invoke<PendingOccurrence[]>('pending_recurring', { today }),
  runAutoRecurring: (today: string) => invoke<number>('run_auto_recurring', { today }),
  confirmRecurring: (ruleId: number, date: string) => invoke<number>('confirm_recurring', { ruleId, date }),
  skipRecurring: (ruleId: number, date: string) => invoke<void>('skip_recurring', { ruleId, date }),
  createRecurring: (transactionId: number, frequency: Frequency, interval: number, autoConfirm: boolean, endDate: string | null) =>
    invoke<number>('create_recurring', { transactionId, frequency, interval, autoConfirm, endDate }),
  catchUpRecurring: (id: number, today: string) => invoke<CatchUp>('catch_up_recurring', { id, today }),
  updateRecurring: (id: number, autoConfirm: boolean, endDate: string | null, today: string) =>
    invoke<CatchUp>('update_recurring', { id, autoConfirm, endDate, today }),
  updateRecurringRule: (id: number, input: RuleInput, today: string) => invoke<CatchUp>('update_recurring_rule', { id, input, today }),
  deleteRecurring: (id: number) => invoke<void>('delete_recurring', { id }),
  backupNow: () => invoke<string>('backup_now'),
  listBackups: () => invoke<BackupFile[]>('list_backups'),
  restoreBackup: (name: string) => invoke<void>('restore_backup', { name }),
  openFolder: (name: 'backups' | 'export') => invoke<void>('open_folder', { name }),
  backupFolder: () => invoke<string>('backup_folder'),
  exportCsv: (year: number | null) => invoke<string>('export_csv', { year }),
  fetchNbpRates: () => invoke<string>('fetch_nbp_rates'),
};
