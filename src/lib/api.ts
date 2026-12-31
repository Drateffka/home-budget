import { invoke } from '@tauri-apps/api/core';
import { today } from './format';

export type Kind = 'income' | 'expense' | 'transfer';
export type AccountType = 'current' | 'credit_card' | 'savings' | 'cash' | 'investment' | 'loan';
export type PropertyScope = number | 'any' | 'vehicles' | 'investments' | null;

export type TripScope = number | 'any' | null;

const anyPropertyId = 0;
const anyVehicleId = -1;
const anyInvestmentId = -2;

function scopeParam(scope: PropertyScope): number | null {
  if (scope === 'any') return anyPropertyId;
  if (scope === 'investments') return anyInvestmentId;
  return scope === 'vehicles' ? anyVehicleId : scope;
}

export type DateRange = { from: string; to: string };
export type AmountRange = { from: number; to: number };

export interface TripInput {
  name: string;
  destination: string;
  description: string;
  start_date: string | null;
  end_date: string | null;
  people: number;
  participants: TripParticipantInput[];
}

export interface TripParticipantInput {
  id: number | null;
  name: string;
  is_me: boolean;
}

export interface TripRow {
  id: number;
  name: string;
  destination: string;
  start_date: string | null;
  end_date: string | null;
  people: number;
  total: number;
  per_person: number;
  per_person_day: number | null;
  archived: boolean;
  ended: boolean;
}

export interface TripDetail {
  id: number;
  name: string;
  destination: string;
  description: string;
  note: string;
  start_date: string | null;
  end_date: string | null;
  people: number;
  archived: boolean;
  days: number | null;
  total: number;
  linked_total: number;
  outside_total: number;
  per_person: number;
  per_day: number | null;
  linked_count: number;
  outside_count: number;
  participants: TripParticipant[];
  costs: TripCost[];
  categories: TripCategoryTotal[];
  settlement: TripSettlement | null;
}

export interface TripCategoryTotal {
  category_id: number | null;
  name: string | null;
  amount: number;
}

export interface TripSettlement {
  balances: { participant_id: number; paid: number; share: number; balance: number }[];
  transfers: { from: number; to: number; amount: number }[];
  repayments: TripRepayment[];
}

export interface TripRepayment {
  id: number;
  from_participant: number;
  to_participant: number;
  date: string;
  amount: number;
  currency: string;
  base_amount: number;
  account_id: number | null;
  account_name: string | null;
}

export interface ComparedTrip {
  id: number;
  name: string;
  start_date: string | null;
  end_date: string | null;
  days: number | null;
  people: number;
  total: number;
  per_person: number;
  per_day: number | null;
  per_person_day: number | null;
  outside_total: number;
  ended: boolean;
}

export interface TripComparison {
  trips: ComparedTrip[];
  categories: { name: string; amounts: (number | null)[] }[];
  lowest_per_person: number | null;
  lowest_per_person_day: number | null;
}

export interface TripRepaymentInput {
  trip_id: number;
  from_participant: number;
  to_participant: number;
  date: string;
  amount: number;
  currency: string;
  account_id: number | null;
}

export interface TripParticipant {
  id: number;
  name: string;
  is_me: boolean;
}

export interface TripShare {
  participant_id: number;
  amount: number | null;
}

export interface TripCost {
  kind: 'linked' | 'outside';
  id: number;
  transaction_id: number | null;
  date: string;
  description: string;
  category_id: number | null;
  category_name: string | null;
  amount: number;
  currency: string;
  base_amount: number;
  paid_by: number | null;
  shares: TripShare[];
  lines: TripCostLine[];
}

export interface TripCostLine {
  category_id: number;
  category_name: string;
  amount: number;
  base_amount: number;
}

export interface TripCandidate {
  line_id: number;
  transaction_id: number;
  date: string;
  description: string;
  account_name: string;
  amount: number;
  currency: string;
  category_id: number | null;
  category_name: string | null;
}

export interface TripAttachLine {
  line_id: number;
  category_id: number | null;
}

export interface TripCostInput {
  trip_id: number;
  date: string;
  description: string;
  category_id: number | null;
  amount: number;
  currency: string;
  paid_by: number | null;
  split: TripShare[] | null;
  lines: { category_id: number | null; amount: number }[];
}

export interface LineFilter {
  scope: PropertyScope;
  trip: TripScope;
  categoryIds: number[];
  accountIds: number[];
  range: DateRange | null;
}

function filterParam(filter: LineFilter) {
  return {
    asset_id: scopeParam(filter.scope),
    trip_id: filter.trip === 'any' ? 0 : filter.trip,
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
  manual_rate: boolean;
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
  paired: boolean;
  investment_name: string | null;
}

export type AccountInput = Omit<Account, 'id' | 'archived' | 'balance' | 'current_balance' | 'base_balance' | 'month_change' | 'in_use' | 'paired' | 'investment_name'> & { number?: string };

export type LoanDirection = 'lent' | 'borrowed';

export interface Loan {
  id: number;
  name: string;
  direction: LoanDirection;
  counterparty: string | null;
  currency: string;
  remaining: number;
  base_remaining: number | null;
  last_repayment: { date: string; amount: number } | null;
  due_date: string | null;
  overdue: boolean;
  settled: boolean;
  settled_on: string | null;
  settled_by: 'repayment' | 'forgiveness' | null;
}

export interface LoanInput {
  direction: LoanDirection;
  counterparty: string;
  amount: number;
  date: string;
  account_id: number | null;
  due_date: string | null;
}

export interface InvestmentType {
  id: number;
  name: string;
  sort_order: number;
  usage: number;
}

export interface Investment {
  id: number;
  name: string;
  type_id: number | null;
  type_name: string | null;
  currency: string;
  notes: string;
  account_id: number | null;
  value: number;
  value_date: string | null;
  paid_in: number;
  withdrawn: number;
  income: number;
  gain: number;
  return_rate: number | null;
  closed: boolean;
  closed_on: string | null;
  base_value: number | null;
  base_paid_in: number | null;
  base_gain: number | null;
  missing_rate: boolean;
}

export interface InvestmentList {
  investments: Investment[];
  total_value: number;
  gain_rate: number | null;
  missing_rate: boolean;
}

export type InvestmentHistoryKind = 'buy' | 'sale' | 'valuation' | 'income' | 'expense';

export interface InvestmentHistoryRow {
  date: string;
  kind: InvestmentHistoryKind;
  amount: number;
  account_id: number | null;
  account_name: string | null;
  transaction_id: number | null;
  category: string | null;
}

export type InvestmentDetail = Investment & { history: InvestmentHistoryRow[] };

export interface InvestmentInput {
  name: string;
  investment_type_id: number | null;
  currency: string;
  notes: string;
  account_id: number | null;
  pair_account_id: number | null;
  date: string;
  amount: number | null;
  amount_to: number | null;
}

export interface InvestmentUpdate {
  name: string;
  investment_type_id: number | null;
  notes: string;
}

export interface TradeInput {
  account_id: number;
  date: string;
  amount: number;
  amount_to: number | null;
  all: boolean;
}

export const banks = ['erste', 'alior', 'pekao', 'revolut', 'ubs'] as const;

export type Bank = (typeof banks)[number];

export interface BankImportNumber {
  id: number;
  last_four: string;
  files: string[];
  currencies: string[];
  rows: number;
  status: 'new' | 'linked' | 'skipped' | 'archived';
  account_id: number | null;
  account_name: string | null;
  saved: boolean;
  locked: boolean;
  pending: boolean;
  lost: boolean;
  first_date: string | null;
  before_opening: number;
}

export interface BankImportGroup {
  id: number;
  number_ids: number[];
  rows: number;
  account_id: number | null;
}

export type BankImportAllowed = 'category' | 'transfer' | 'refund' | 'same' | 'pair' | 'skip';

export type BankImportSame =
  | { decision: 'same_transaction'; transaction_id: number }
  | { decision: 'same_refund'; refund_id: number }
  | { decision: 'convert_expense'; transaction_id: number }
  | { decision: 'same_occurrence'; rule_id: number; occurrence_date: string };

export type BankImportSuggestion =
  | BankImportSame
  | { decision: 'pair'; pair_row_id: number }
  | { decision: 'transfer'; other_account_id: number; other_amount: null };

export type BankImportMatch = BankImportSame & {
  kind: 'expense' | 'income' | 'transfer' | 'refund';
  date: string;
  description: string;
  account_id: number;
  account_name: string;
  other_account_id: number | null;
  other_account_name: string | null;
  amount: number;
  currency: string;
  difference: number;
  has_bank_data: boolean;
  automatic: boolean;
  blocked: 'import_account_unavailable' | 'import_transfer_before_opening' | 'import_other_side_too_old' | null;
};

export type BankImportOverlapAnswer = { answer: 'same_transaction'; row_id: number } | { answer: 'add_as_new' };

export interface BankImportPossibleRow {
  row_id: number;
  can_be_same: boolean;
}

export type BankCategoryChoice = { choice: 'category'; category_id: number } | { choice: 'create' } | { choice: 'each' };

export interface BankImportCategory {
  name: string;
  name_key: string;
  rows: number;
  choice: BankCategoryChoice | null;
}

export interface BankCategoryLink {
  bank: Bank;
  name: string;
  name_key: string;
  category_id: number | null;
  category_name: string | null;
  usable: boolean;
}

export type BankImportFilled = { source: 'history' | 'bank'; needs_asset: boolean } & (
  | { decision: 'category'; category_id: number; asset_id: number | null }
  | { decision: 'transfer'; other_account_id: number; other_amount: null }
);

export interface BankImportRule {
  id: number;
  pattern: string;
  category_id: number;
  asset_id: number | null;
}

export interface BankImportRow {
  id: number;
  file: string;
  line: number;
  booking_date: string;
  transaction_date: string;
  amount: number;
  currency: string;
  counterparty: string;
  counterparty_number: string;
  title: string;
  description: string;
  reference: string | null;
  operation_amount: number | null;
  operation_currency: string | null;
  fields: string[];
  account_id: number | null;
  account_choices: number[];
  number_id: number | null;
  group_id: number | null;
  problem: 'number_required' | 'account_required' | 'before_opening' | 'other_currency' | null;
  category_kind: 'income' | 'expense';
  allowed: BankImportAllowed[];
  restored: boolean;
  suggested_fragment: string | null;
  bank_category: string;
  rule: BankImportRule | null;
  filled: BankImportFilled | null;
  state: 'new' | 'possible_duplicate' | 'possible_pair' | 'paired' | 'linked';
  matches: BankImportMatch[];
  pairs: number[];
  suggestion: BankImportSuggestion | null;
  notice: 'other_side_before_opening' | 'transfer_before_opening' | null;
  closed_transfer_accounts: number[];
  overlap: { rows: BankImportPossibleRow[]; answer: BankImportOverlapAnswer | null } | null;
  rules_allowed: boolean;
}

export interface BankImportHiddenRow {
  reason: 'skipped' | 'deleted';
  can_restore: boolean;
  row: BankImportRow;
}

export interface BankImportSummary {
  zero_amount: number;
  not_completed: number;
  repeated: number;
  not_imported: { number_ids: number[]; rows: number }[];
  before_opening: { account_id: number; account_name: string; rows: number }[];
}

export interface BankImportOpening {
  account_id: number;
  account_name: string;
  currency: string;
  balance: number | null;
  date: string | null;
  current_balance: number;
  current_date: string;
  chosen: boolean;
  problem: 'import_opening_conflict' | null;
  conflict_balances: number[];
}

export interface BankImportFileCheck {
  file: string;
  number_id: number;
  account_id: number | null;
  difference: number;
}

export interface BankBalanceCheck {
  account_id: number;
  account_name: string;
  currency: string;
  date: string;
  bank_balance: number;
  app_balance: number;
  difference: number;
}

export interface BankImport {
  token: number;
  bank: Bank;
  files: string[];
  accounts: { id: number; name: string; currency: string; opening_date: string; last_four: string | null; investment_name: string | null }[];
  numbers: BankImportNumber[];
  groups: BankImportGroup[];
  review: { rows: BankImportRow[]; hidden: number; summary: BankImportSummary; openings: BankImportOpening[]; file_checks: BankImportFileCheck[]; bank_categories: BankImportCategory[] };
}

export interface BankImportChoices {
  numbers: { number_id: number; account_id: number | null }[];
  groups: { group_id: number; account_id: number }[];
}

export interface BankRefundOption {
  transaction_id: number | null;
  row_id: number | null;
  date: string;
  description: string;
  account_id: number;
  account_name: string;
  amount: number;
  currency: string;
  lines: { line_id: number; category_name: string | null; asset_name: string | null; amount: number; left: number }[];
  suggested: boolean;
}

export type BankImportDecision = { row_id: number; description: string } & (
  | { decision: 'category'; category_id: number; asset_id: number | null }
  | { decision: 'transfer'; other_account_id: number; other_amount: number | null }
  | { decision: 'refund'; transaction_id: number; line_id: number }
  | { decision: 'refund_of_row'; purchase_row_id: number }
  | { decision: 'pair'; pair_row_id: number }
  | BankImportSame
  | { decision: 'skip' }
);

export interface SavedBankImport {
  batch_id: number | null;
  expenses: number;
  income: number;
  transfers: number;
  refunds: number;
  linked: number;
  skipped: number;
  numbers_linked: number;
  summary: BankImportSummary;
  balance_checks: BankBalanceCheck[];
}

export interface BankImportBatch {
  id: number;
  date: string;
  bank: Bank;
  files: string[];
  created: number;
  can_undo: boolean;
}

export interface BankData {
  bank: Bank;
  imported_on: string;
  account_name: string;
  booking_date: string;
  transaction_date: string;
  amount: number;
  currency: string;
  counterparty: string;
  counterparty_number: string;
  title: string;
  columns: { name: string | null; value: string }[];
}

export function bankImportErrorRow(error: unknown): number | null {
  const [name, row] = String(error).split('|');
  return name === 'import_row' ? Number(row) : null;
}

export function bankImportErrorNumber(error: unknown): number | null {
  const [name, number] = String(error).split('|');
  return name === 'import_number' ? Number(number) : null;
}

export interface ImportRuleInput {
  pattern: string;
  account_id: number | null;
  category_id: number;
  asset_id: number | null;
}

interface ImportRuleNames {
  account_name: string | null;
  category_name: string;
  asset_name: string | null;
}

export interface ImportRule extends ImportRuleInput, ImportRuleNames {
  id: number;
  problem:
    | 'regex'
    | 'too_short'
    | 'account_archived'
    | 'category_archived'
    | 'category_not_allowed'
    | 'properties_off'
    | 'property_archived'
    | 'not_a_property'
    | 'property_required'
    | 'property_category_required'
    | null;
}

export interface ImportRuleProposal extends ImportRuleInput, ImportRuleNames {
  lines: number;
  different: number;
  has_other_kind: boolean;
}

export function existingImportRule(error: unknown): { id: number; pattern: string; category: string } | null {
  const [name, ...details] = String(error).split('|');
  if (name !== 'import_rule_exists') return null;
  const [id, pattern, category] = JSON.parse(details.join('|'));
  return { id, pattern, category };
}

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
  purchase_account_id: number | null;
  purchase_amount: number | null;
}

export interface PropertyType {
  id: number;
  name: string;
  sort_order: number;
  usage: number;
}

export type Disposal = 'sold' | 'handed_over';

export type AssetInput = Pick<Asset, 'kind' | 'role' | 'name' | 'purchase_date' | 'purchase_price' | 'currency' | 'notes' | 'property_type_id'> &
  Partial<Pick<Asset, 'purchase_account_id' | 'purchase_amount'>>;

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
  from: string;
  to: string;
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

export interface PropertyMonthsRow {
  asset_id: number;
  role: AssetRole;
  last_month: string | null;
  income: number[];
  costs: number[];
  capex: number[];
  result: number[];
  categories: { category_id: number; name: string; values: number[] }[];
}

export interface PropertyMonths {
  from: string;
  to: string;
  months: string[];
  rows: PropertyMonthsRow[];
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

export interface NetWorthPart {
  kind: 'accounts' | 'lent' | 'properties' | 'investments' | 'other_assets' | 'borrowed' | 'leasing';
  account_type: string | null;
  amount: number;
  share: number | null;
  gain: number | null;
  types: { name: string; amount: number }[];
}

export interface NetWorthParts {
  date: string;
  total: number;
  funds: number;
  missing_rate: boolean;
  parts: NetWorthPart[];
}

export interface PropertyGain {
  purchase_price: number;
  outlays: number;
  cost_basis: number;
  value: number;
  gain: number;
  gain_rate: number | null;
  realised: boolean;
}

export interface ValuePoint {
  date: string;
  value: number;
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
  totals: { income: number; costs: number; capex: number; result: number };
  capex_lines: CapexLine[];
  value: number | null;
  value_date: string | null;
  value_base: number | null;
  yield_rate: number | null;
  comparison: PropertyComparisonRow[];
  gain: PropertyGain | null;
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
  amounts: number[];
}

export interface BillsPaidRow {
  asset_id: number;
  asset_name: string;
  category_id: number;
  category_name: string;
  amounts: number[];
}

export interface BillsBadge {
  schedules: number;
  attention: number;
  property_costs: boolean;
}

export interface BillsBoard {
  schedules: number;
  months: string[];
  rows: BillsBoardRow[];
  paid: BillsPaidRow[];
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

export type CategoryScope = 'general' | 'property' | 'property_group' | 'vehicle' | 'vehicle_group' | 'trip' | 'trip_group';

export interface Category {
  id: number;
  kind: 'income' | 'expense';
  expense_class: 'operating' | 'capital' | null;
  name: string;
  parent_id: number | null;
  sort_order: number;
  scope: CategoryScope;
  archived: boolean;
  fuel: boolean;
  usage: number;
  plans: number;
  rules: number;
  bills: number;
  import_rules: number;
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
  fuel_litres?: number | null;
  odometer_km?: number | null;
  full_tank?: boolean;
  trip_id?: number | null;
  trip_name?: string | null;
  trip_shares?: TripShare[] | null;
}

export interface FuelFill {
  line_id: number;
  transaction_id: number;
  date: string;
  litres: number | null;
  odometer_km: number | null;
  full_tank: boolean;
  base_amount: number | null;
  price_per_litre: number | null;
  lower_reading: boolean;
}

export interface FuelSegment {
  start_line_id: number;
  end_line_id: number;
  start_date: string;
  end_date: string;
  litres: number;
  km: number;
  consumption: number | null;
  skipped: 'lower_reading' | 'missing_litres' | 'no_distance' | null;
}

export interface FuelLog {
  fills: FuelFill[];
  segments: FuelSegment[];
  litres: number;
  km: number;
  consumption: number | null;
  price_per_litre: number | null;
  months: { month: string; litres: number; base_amount: number; price_per_litre: number }[];
  lower_readings: FuelReading[];
}

export interface FuelReading {
  date: string;
  odometer_km: number;
  line_id: number | null;
  reminder_id: number | null;
  reading_id: number | null;
}

export interface VehicleLine {
  transaction_id: number;
  line_id: number;
  date: string;
  description: string;
  category: string;
  amount: number;
}

export interface VehicleDetail {
  asset_id: number;
  month: string;
  months: string[];
  rows: { category_id: number; name: string; values: number[]; total: number }[];
  costs: number[];
  total_costs: number;
  average_costs: number;
  avg_months: number;
  active_from: string | null;
  active_to: string | null;
  capital_lines: VehicleLine[];
  total_capital: number;
  income_lines: VehicleLine[];
  income: number[];
  total_income: number;
  distance: { start: FuelReading | null; end: FuelReading | null; km: number | null };
  cost_per_km: number | null;
  fuel: FuelLog;
  readings: FuelReading[];
  start_date: string | null;
}

export type ReminderKind = 'insurance' | 'inspection' | 'oil_service' | 'tyres' | 'other';

export interface ReminderInput {
  asset_id: number;
  kind: ReminderKind;
  title: string;
  due_date: string | null;
  due_odometer_km: number | null;
  repeat_months: number | null;
  repeat_km: number | null;
  notes: string;
}

export interface VehicleReminder extends ReminderInput {
  id: number;
  asset_name: string;
  done_at: string | null;
  done_odometer_km: number | null;
  previous_id: number | null;
  status: 'overdue' | 'upcoming' | 'scheduled' | null;
  latest_odometer_km: number | null;
  can_undo: boolean;
  seen: boolean;
}

export interface ReminderAlerts {
  unseen: number;
  reminders: VehicleReminder[];
}

export interface VehicleComparison {
  asset_id: number;
  name: string;
  total_costs: number;
  fuel_costs: number;
  average_monthly_cost: number;
  avg_months: number;
  km: number | null;
  cost_per_km: number | null;
  litres: number;
  consumption: number | null;
  start_date: string | null;
}

export type Booking = 'sale' | 'purchase' | 'forgiveness';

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
  booking: Booking | null;
  booking_asset_id: number | null;
  repayment_booking: boolean;
  imported: boolean;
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
  line_id: number;
  date: string;
  payouts: { account_id: number; amount: number; received: number | null }[];
}

export interface RefundLine {
  line_id: number;
  trip_id?: number | null;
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
  rate_to_base: number;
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
  funds: number;
  funds_change: number;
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
  archived: boolean;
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
  listLoans: (today: string) => invoke<Loan[]>('list_loans', { today }),
  createLoan: (input: LoanInput, today: string) => invoke<number>('create_loan', { input, today }),
  forgiveLoan: (accountId: number, amount: number, date: string, today: string) => invoke<number>('forgive_loan', { accountId, amount, date, today }),
  listInvestmentTypes: () => invoke<InvestmentType[]>('list_investment_types'),
  saveInvestmentType: (id: number | null, name: string) => invoke<number>('save_investment_type', { id, name }),
  deleteInvestmentType: (id: number) => invoke<number>('delete_investment_type', { id }),
  reorderInvestmentTypes: (ids: number[]) => invoke<void>('reorder_investment_types', { ids }),
  listInvestments: (today: string) => invoke<InvestmentList>('list_investments', { today }),
  investmentDetail: (id: number, today: string) => invoke<InvestmentDetail>('investment_detail', { id, today }),
  createInvestment: (input: InvestmentInput, today: string) => invoke<number>('create_investment', { input, today }),
  updateInvestment: (id: number, input: InvestmentUpdate) => invoke<void>('update_investment', { id, input }),
  buyInvestment: (id: number, input: TradeInput, today: string) => invoke<void>('buy_investment', { id, input, today }),
  sellInvestment: (id: number, input: TradeInput, today: string) => invoke<void>('sell_investment', { id, input, today }),
  undoInvestmentClose: (id: number) => invoke<void>('undo_investment_close', { id }),
  deleteInvestment: (id: number) => invoke<number>('delete_investment', { id }),
  investedInPeriod: (from: string, to: string) => invoke<number>('invested_in_period', { from, to }),
  netWorthParts: (date: string) => invoke<NetWorthParts>('net_worth_parts', { date }),
  createAccount: (input: AccountInput) => invoke<number>('create_account', { input }),
  updateAccount: (id: number, input: AccountInput) => invoke<void>('update_account', { id, input }),
  setAccountArchived: (id: number, archived: boolean) => invoke<void>('set_account_archived', { id, archived }),
  deleteAccount: (id: number) => invoke<number>('delete_account', { id }),
  accountNumber: (id: number) => invoke<string | null>('account_number', { id }),
  startBankImport: (bank: Bank) => invoke<BankImport | null>('start_bank_import', { bank, today: today() }),
  bankImport: (token: number) => invoke<BankImport>('bank_import', { token, today: today() }),
  saveImportAccounts: (token: number, choices: BankImportChoices) => invoke<BankImport>('save_import_accounts', { token, choices, today: today() }),
  changeImportRowAccount: (token: number, rowId: number, accountId: number) =>
    invoke<BankImport>('change_import_row_account', { token, rowId, accountId, today: today() }),
  hiddenImportRows: (token: number) => invoke<BankImportHiddenRow[]>('hidden_import_rows', { token }),
  restoreImportRow: (token: number, rowId: number, restored: boolean) =>
    invoke<BankImport>('restore_import_row', { token, rowId, restored, today: today() }),
  chooseImportBankCategory: (token: number, nameKey: string, choice: BankCategoryChoice) =>
    invoke<BankImport>('choose_import_bank_category', { token, nameKey, choice, today: today() }),
  listBankCategories: () => invoke<BankCategoryLink[]>('list_bank_categories'),
  updateBankCategory: (bank: Bank, nameKey: string, categoryId: number | null) =>
    invoke<void>('update_bank_category', { bank, nameKey, categoryId }),
  deleteBankCategory: (bank: Bank, nameKey: string) => invoke<void>('delete_bank_category', { bank, nameKey }),
  chooseImportOpening: (token: number, accountId: number, chosen: boolean) =>
    invoke<BankImport>('choose_import_opening', { token, accountId, chosen, today: today() }),
  answerImportOverlap: (token: number, rowId: number, answer: BankImportOverlapAnswer | null) =>
    invoke<BankImport>('answer_import_overlap', { token, rowId, answer, today: today() }),
  importRefundOptions: (token: number, rowId: number, query: string, today: string, limit: number) =>
    invoke<BankRefundOption[]>('import_refund_options', { token, rowId, query, today, limit }),
  similarImportRows: (token: number, rowId: number, text: string) =>
    invoke<number[] | null>('similar_import_rows', { token, rowId, text }),
  saveRuleInImport: (token: number, id: number | null, rule: ImportRuleInput) =>
    invoke<{ row_id: number; rule: BankImportRule }[]>('save_rule_in_import', { token, id, rule }),
  saveBankImport: (token: number, decisions: BankImportDecision[], today: string) =>
    invoke<SavedBankImport>('save_bank_import', { token, decisions, today }),
  cancelBankImport: (token: number) => invoke<void>('cancel_bank_import', { token }),
  listBankImports: () => invoke<BankImportBatch[]>('list_bank_imports'),
  undoBankImport: (id: number) => invoke<{ opening_kept: number[] }>('undo_bank_import', { id }),
  transactionBankData: (transactionId: number) => invoke<BankData[]>('transaction_bank_data', { transactionId }),
  refundBankData: (refundId: number) => invoke<BankData[]>('refund_bank_data', { refundId }),
  listImportRules: () => invoke<ImportRule[]>('list_import_rules'),
  createImportRules: (rules: ImportRuleInput[]) => invoke<void>('create_import_rules', { rules }),
  updateImportRule: (id: number, rule: ImportRuleInput) => invoke<void>('update_import_rule', { id, rule }),
  deleteImportRule: (id: number) => invoke<void>('delete_import_rule', { id }),
  suggestImportRules: () => invoke<{ proposals: ImportRuleProposal[]; unclear_kinds: number }>('suggest_import_rules'),
  listAssets: (includeArchived: boolean) => invoke<Asset[]>('list_assets', { includeArchived }),
  createAsset: (input: AssetInput, odometerKm: number | null = null, today: string | null = null) => invoke<number>('create_asset', { input, odometerKm, today }),
  listPropertyTypes: () => invoke<PropertyType[]>('list_property_types'),
  createPropertyType: (name: string) => invoke<number>('create_property_type', { name }),
  renamePropertyType: (id: number, name: string) => invoke<void>('rename_property_type', { id, name }),
  deletePropertyType: (id: number) => invoke<number>('delete_property_type', { id }),
  updateAsset: (id: number, input: AssetInput, odometerKm: number | null = null, today: string | null = null) =>
    invoke<void>('update_asset', { id, input, odometerKm, today }),
  vehicleOdometer: (assetId: number, today: string) => invoke<number | null>('vehicle_odometer', { assetId, today }),
  disposeProperty: (id: number, input: DisposalInput, today: string) => invoke<void>('dispose_property', { id, input, today }),
  undoPropertyDisposal: (id: number) => invoke<void>('undo_property_disposal', { id }),
  listAssetValuations: (assetId: number) => invoke<Valuation[]>('list_asset_valuations', { assetId }),
  saveAssetValuation: (assetId: number, originalDate: string | null, date: string, value: number, today: string) =>
    invoke<void>('save_asset_valuation', { assetId, originalDate, date, value, today }),
  deleteAssetValuation: (assetId: number, date: string) => invoke<number>('delete_asset_valuation', { assetId, date }),
  propertyMonth: (fromMonth: string, toMonth: string) => invoke<PropertyMonth>('property_month', { fromMonth, toMonth }),
  propertyMonths: (fromMonth: string, toMonth: string) => invoke<PropertyMonths>('property_months', { fromMonth, toMonth }),
  propertyDetail: (assetId: number, month: string) => invoke<PropertyDetail>('property_detail', { assetId, month }),
  assetValueSeries: (assetId: number, today: string) => invoke<ValuePoint[]>('asset_value_series', { assetId, today }),
  listBillSchedules: (assetId: number | null, month: string, today: string) =>
    invoke<BillSchedule[]>('list_bill_schedules', { assetId, month, today }),
  billAverage: (scheduleId: number | null, input: BillScheduleInput, month: string, today: string) =>
    invoke<number>('bill_average', { scheduleId, input, month, today }),
  createBillSchedule: (input: BillScheduleInput) => invoke<number>('create_bill_schedule', { input }),
  updateBillSchedule: (id: number, input: BillScheduleInput) => invoke<void>('update_bill_schedule', { id, input }),
  removeBillSchedule: (id: number, today: string) => invoke<RemovedSchedule>('remove_bill_schedule', { id, today }),
  billsBoard: (month: string, periods: number, today: string, assetId: number | null = null) =>
    invoke<BillsBoard>('bills_board', { month, periods, today, assetId }),
  billsBadge: (month: string, today: string) => invoke<BillsBadge>('bills_badge', { month, today }),
  acknowledgeBillProblems: (problems: { schedule_id: number; month: string; status: string }[]) =>
    invoke<void>('acknowledge_bill_problems', { problems }),
  setBillSkip: (scheduleId: number, month: string, skipped: boolean) => invoke<void>('set_bill_skip', { scheduleId, month, skipped }),
  setBillPaymentPeriod: (scheduleId: number, transactionId: number, period: string | null) =>
    invoke<void>('set_bill_payment_period', { scheduleId, transactionId, period }),
  billTrend: (month: string, months: number) => invoke<BillTrend>('bill_trend', { month, months }),
  billHistory: (assetId: number, categoryId: number, today: string) =>
    invoke<BillHistoryPayment[]>('bill_history', { assetId, categoryId, today }),
  listCategories: () => invoke<Category[]>('list_categories'),
  createCategory: (kind: string, name: string, expenseClass: string | null, scope: 'general' | 'property' | 'vehicle' | 'trip' = 'general') =>
    invoke<number>('create_category', { kind, name, expenseClass, scope }),
  updateCategory: (id: number, name: string, expenseClass: string | null) =>
    invoke<void>('update_category', { id, name, expenseClass }),
  setCategoryArchived: (id: number, archived: boolean) => invoke<void>('set_category_archived', { id, archived }),
  deleteCategory: (id: number) => invoke<number>('delete_category', { id }),
  mergeCategory: (fromId: number, intoId: number) => invoke<void>('merge_category', { fromId, intoId }),
  setFuelCategory: (categoryId: number) => invoke<void>('set_fuel_category', { categoryId }),
  setVehicleArchived: (id: number, archived: boolean) => invoke<void>('set_vehicle_archived', { id, archived }),
  vehicleDetail: (assetId: number, month: string, today: string) => invoke<VehicleDetail>('vehicle_detail', { assetId, month, today }),
  listVehicleReminders: (assetId: number, today: string) =>
    invoke<{ latest_odometer_km: number | null; reminders: VehicleReminder[] }>('list_vehicle_reminders', { assetId, today }),
  saveVehicleReminder: (id: number | null, input: ReminderInput) => invoke<number>('save_vehicle_reminder', { id, input }),
  deleteVehicleReminder: (id: number) => invoke<number>('delete_vehicle_reminder', { id }),
  completeVehicleReminder: (id: number, date: string | null, odometerKm: number | null, today: string) =>
    invoke<number | null>('complete_vehicle_reminder', { id, date, odometerKm, today }),
  undoVehicleReminderDone: (id: number) => invoke<void>('undo_vehicle_reminder_done', { id }),
  reminderAlerts: (today: string) => invoke<ReminderAlerts>('reminder_alerts', { today }),
  markVehicleRemindersSeen: (today: string) => invoke<void>('mark_vehicle_reminders_seen', { today }),
  vehicleComparison: (fromMonth: string, toMonth: string, today: string) => invoke<VehicleComparison[]>('vehicle_comparison', { fromMonth, toMonth, today }),
  fuelLog: (assetId: number, fromMonth: string, toMonth: string) => invoke<FuelLog>('fuel_log', { assetId, fromMonth, toMonth }),
  listTransactions: (period: string, scope: PropertyScope = null) => invoke<Transaction[]>('list_transactions', { month: period, assetId: scopeParam(scope) }),
  searchTransactions: (query: string, limit: number, scope: PropertyScope = null) =>
    invoke<Transaction[]>('search_transactions', { query, limit, assetId: scopeParam(scope) }),
  accountHistory: (accountId: number, scope: PropertyScope = null) =>
    invoke<{ transactions: Transaction[]; refunds: Refund[] }>('account_history', { accountId, assetId: scopeParam(scope) }),
  listTrips: (includeArchived: boolean, today: string) => invoke<TripRow[]>('list_trips', { includeArchived, today }),
  getTrip: (id: number) => invoke<TripDetail>('get_trip', { id }),
  createTrip: (input: TripInput) => invoke<number>('create_trip', { input }),
  updateTrip: (id: number, input: TripInput) => invoke<void>('update_trip', { id, input }),
  setTripArchived: (id: number, archived: boolean) => invoke<void>('set_trip_archived', { id, archived }),
  setTripNote: (id: number, note: string) => invoke<void>('set_trip_note', { id, note }),
  compareTrips: (ids: number[], today: string) => invoke<TripComparison>('compare_trips', { ids, today }),
  createTripRepayment: (input: TripRepaymentInput, today: string) => invoke<number>('create_trip_repayment', { input, today }),
  updateTripRepayment: (id: number, input: TripRepaymentInput, today: string) => invoke<void>('update_trip_repayment', { id, input, today }),
  deleteTripRepayment: (id: number) => invoke<void>('delete_trip_repayment', { id }),
  deleteTrip: (id: number) => invoke<void>('delete_trip', { id }),
  createTripCost: (input: TripCostInput) => invoke<number>('create_trip_cost', { input }),
  updateTripCost: (id: number, input: TripCostInput) => invoke<void>('update_trip_cost', { id, input }),
  deleteTripCost: (id: number) => invoke<void>('delete_trip_cost', { id }),
  createTripTransaction: (input: TransactionInput, split: TripShare[] | null) => invoke<number>('create_trip_transaction', { input, split }),
  tripCandidates: (tripId: number) => invoke<TripCandidate[]>('trip_candidates', { tripId }),
  attachTripLines: (tripId: number, lines: TripAttachLine[]) => invoke<number>('attach_trip_lines', { tripId, lines }),
  detachTripLine: (lineId: number, categoryId: number | null) => invoke<void>('detach_trip_line', { lineId, categoryId }),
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
  rangeTotal: (fromMonth: string, toMonth: string) => invoke<MonthSummary>('range_total', { fromMonth, toMonth }),
  rangeMonths: (fromMonth: string, toMonth: string, filter: LineFilter) =>
    invoke<YearMonth[]>('range_months', { fromMonth, toMonth, filter: filterParam(filter) }),
  firstMonth: () => invoke<string | null>('first_month'),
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
  pickAnalysisPath: (from: string, to: string) => invoke<string | null>('pick_analysis_path', { from, to }),
  exportAnalysis: (from: string, to: string, path: string, today: string) => invoke<string>('export_analysis', { from, to, path, today }),
  fetchNbpRates: () => invoke<string>('fetch_nbp_rates'),
  updatesAllowed: () => invoke<boolean>('updates_allowed'),
  restartApp: () => invoke<void>('restart_app'),
};
