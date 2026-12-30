import type { Asset, BankImport, BankImportDecision, BankImportMatch, BankImportRow, BankImportRule, BankRefundOption, Category } from './api';
import { fitsLine } from './categoryRules';
import { dayBefore } from './format';
import { firstRowId, hasQuestion, isAsked, joinedRows, repeatedTransfers, sameFields, usableMatch } from './importLinks';

export type ImportAccount = BankImport['accounts'][number];

export interface ReviewLists {
  accounts: Map<number, ImportAccount>;
  categories: Map<number, Category>;
  properties: Map<number, Asset>;
  vehicles: Map<number, Asset>;
}

export interface RefundPurchase {
  rowId: number | null;
  transactionId: number | null;
  lineId: number | null;
  left: number;
  date: string;
  description: string;
}

export type FillSource = 'history' | 'bank';

export type CategoryDraft = { kind: 'category'; categoryId: number | null; assetId: number | null; asNew?: true; rule?: BankImportRule; filled?: FillSource };

export type Draft =
  | CategoryDraft
  | { kind: 'transfer'; accountId: number; hasAmount: boolean; suggested?: true; filled?: FillSource }
  | { kind: 'refund'; purchase: RefundPurchase | null; purchaseChanged: boolean }
  | { kind: 'same'; match: BankImportMatch; suggested?: true }
  | { kind: 'pair'; otherId: number; suggested?: true }
  | { kind: 'skip' };

export type Drafts = ReadonlyMap<number, Draft>;

export type DraftsChange = { drafts: Drafts; clearedRefunds: number; clearedOthers: number };

export type BulkChange = { kind: 'skip' } | { kind: 'category'; categoryId: number | null; assetId: number | null | undefined };

export const undecided: CategoryDraft = { kind: 'category', categoryId: null, assetId: null };

export const addedAsNew: CategoryDraft = { ...undecided, asNew: true };

const transferDays = 5;

export function draftOf(drafts: Drafts, rowId: number): Draft {
  return drafts.get(rowId) ?? undecided;
}

export function byId<T extends { id: number }>(items: T[]): Map<number, T> {
  return new Map(items.map((item) => [item.id, item]));
}

export function newestFirst(rows: BankImportRow[]): BankImportRow[] {
  const rowsById = byId(rows);
  const groupOf = (row: BankImportRow): number => {
    const earlier = row.overlap ? rowsById.get(row.overlap.rows[0]?.row_id) : undefined;
    return earlier ? groupOf(earlier) : row.id;
  };
  const groups = new Map(rows.map((row) => [row.id, groupOf(row)]));
  const group = (row: BankImportRow) => groups.get(row.id) ?? row.id;
  const inGroup = (a: BankImportRow, b: BankImportRow) => group(a) - group(b) || Number(a.overlap !== null) - Number(b.overlap !== null) || a.id - b.id;
  return [...rows].sort((a, b) =>
    a.transaction_date === b.transaction_date ? inGroup(a, b) : a.transaction_date < b.transaction_date ? 1 : -1,
  );
}

const groupScopes = ['property_group', 'vehicle_group', 'trip', 'trip_group'];

function vehicleIds(lists: ReviewLists): ReadonlySet<number> {
  return new Set(lists.vehicles.keys());
}

function knownAsset(assetId: number | null, lists: ReviewLists): boolean {
  return assetId === null || lists.properties.has(assetId) || lists.vehicles.has(assetId);
}

function usableCategory(row: BankImportRow, categoryId: number | null, lists: ReviewLists): Category | undefined {
  const category = categoryId === null ? undefined : lists.categories.get(categoryId);
  return category && !category.archived && category.kind === row.category_kind && !groupScopes.includes(category.scope) ? category : undefined;
}

export function isOnVehicle(draft: Draft, lists: ReviewLists): boolean {
  return draft.kind === 'category' && draft.assetId !== null && lists.vehicles.has(draft.assetId);
}

export type AssetScope = 'property' | 'vehicle';

export function categoryGroups(row: BankImportRow, draft: CategoryDraft, lists: ReviewLists): { scope: Category['scope']; items: Category[] }[] {
  const all = [...lists.categories.values()].filter((category) => category.kind === row.category_kind && !category.archived);
  const scopes: Category['scope'][] = ['general', ...(lists.properties.size > 0 ? ['property' as const] : []), ...(lists.vehicles.size > 0 ? ['vehicle' as const] : [])];
  const groups = scopes.map((scope) => ({ scope, items: all.filter((category) => category.scope === scope) })).filter(({ items }) => items.length > 0);
  const chosen = usableCategory(row, draft.categoryId, lists);
  return chosen && !groups.some(({ items }) => items.includes(chosen)) ? [{ scope: chosen.scope, items: [chosen] }, ...groups] : groups;
}

export function assetScopeOf(row: BankImportRow, draft: Draft, lists: ReviewLists): AssetScope | null {
  if (draft.kind !== 'category') return null;
  const scope = usableCategory(row, draft.categoryId, lists)?.scope;
  return scope === 'property' || scope === 'vehicle' ? scope : null;
}

export function missingAsset(row: BankImportRow, draft: Draft, lists: ReviewLists): AssetScope | null {
  return draft.kind === 'category' && draft.assetId === null ? assetScopeOf(row, draft, lists) : null;
}

export function withCategory(row: BankImportRow, draft: CategoryDraft, categoryId: number | null, lists: ReviewLists): CategoryDraft {
  const next = { ...draft, categoryId };
  const scope = assetScopeOf(row, next, lists);
  const assets = scope === 'property' ? lists.properties : scope === 'vehicle' ? lists.vehicles : null;
  return { ...next, assetId: draft.assetId !== null && assets?.has(draft.assetId) ? draft.assetId : null };
}

export function withProperty(row: BankImportRow, draft: CategoryDraft, assetId: number | null, lists: ReviewLists): CategoryDraft {
  const category = usableCategory(row, draft.categoryId, lists);
  return { ...draft, categoryId: category && fitsLine(category, row.category_kind, assetId, vehicleIds(lists)) ? category.id : null, assetId };
}

export function transferBlock(row: BankImportRow, account: ImportAccount | undefined): 'unavailable' | 'already_included' | 'opens_later' | null {
  if (!account || account.id === row.account_id) return 'unavailable';
  if (row.closed_transfer_accounts.includes(account.id)) return 'already_included';
  return row.transaction_date < account.opening_date ? 'opens_later' : null;
}

export function needsOtherAmount(row: BankImportRow, draft: Draft, lists: ReviewLists): boolean {
  return draft.kind === 'transfer' && lists.accounts.get(draft.accountId)?.currency !== row.currency;
}

function isComplete(row: BankImportRow, draft: Draft, lists: ReviewLists): boolean {
  if (isAsked(row) || !row.allowed.includes(draft.kind)) return false;
  if (draft.kind === 'category') {
    const category = usableCategory(row, draft.categoryId, lists);
    return !!category && knownAsset(draft.assetId, lists) && fitsLine(category, row.category_kind, draft.assetId, vehicleIds(lists));
  }
  if (draft.kind === 'transfer') {
    return transferBlock(row, lists.accounts.get(draft.accountId)) === null && (draft.hasAmount || !needsOtherAmount(row, draft, lists));
  }
  if (draft.kind === 'same') return usableMatch(row, draft.match);
  if (draft.kind === 'pair') return row.pairs.includes(draft.otherId);
  return draft.kind === 'skip' || draft.purchase !== null;
}

export function openingDateHref(accountId: number, firstDate: string): string {
  return `/accounts?edit=${accountId}&opening_date=${dayBefore(firstDate)}`;
}

export function takesDecision(row: BankImportRow): boolean {
  return row.problem !== 'before_opening' && firstRowId(row) === null;
}

export function canSelect(row: BankImportRow): boolean {
  return takesDecision(row) && row.problem !== 'number_required';
}

export function needsDecision(row: BankImportRow, draft: Draft, lists: ReviewLists): boolean {
  return takesDecision(row) && !isComplete(row, draft, lists);
}

export function missingRows(rows: BankImportRow[], drafts: Drafts, lists: ReviewLists): Set<number> {
  const joined = joinedRows(drafts);
  const missing = rows.filter((row) => !joined.has(row.id) && needsDecision(row, draftOf(drafts, row.id), lists)).map((row) => row.id);
  return new Set([...missing, ...repeatedTransfers(rows, drafts)]);
}

function sameDecision(a: Draft, b: Draft): boolean {
  return a === b || (a.kind === 'category' && b.kind === 'category' && a.categoryId === b.categoryId && a.assetId === b.assetId);
}

export function isPurchase(row: BankImportRow | undefined, drafts: Drafts, lists: ReviewLists): boolean {
  if (!row || row.amount >= 0) return false;
  const draft = draftOf(drafts, row.id);
  return draft.kind === 'category' && isComplete(row, draft, lists);
}

function clearUnclearTransfers(after: Map<number, Draft>, rows: BankImportRow[]): number {
  const joined = joinedRows(after);
  const isLinked = (row: BankImportRow) => joined.has(row.id) || ['same', 'pair'].includes(draftOf(after, row.id).kind);
  const unclear = new Map<number, { amount: number; time: number }[]>();
  for (const row of rows) {
    if (row.account_id === null || row.suggestion === null || row.suggestion.decision === 'transfer' || isLinked(row)) continue;
    const onAccount = unclear.get(row.account_id) ?? [];
    onAccount.push({ amount: row.amount, time: Date.parse(row.transaction_date) });
    unclear.set(row.account_id, onAccount);
  }
  let cleared = 0;
  for (const row of unclear.size > 0 ? rows : []) {
    const draft = after.get(row.id);
    if (draft?.kind !== 'transfer' || !draft.suggested) continue;
    const time = Date.parse(row.transaction_date);
    const mayBelong = (other: { amount: number; time: number }) =>
      Math.sign(other.amount) === -Math.sign(row.amount) && Math.abs(other.time - time) <= transferDays * 86_400_000;
    if (!unclear.get(draft.accountId)?.some(mayBelong)) continue;
    after.set(row.id, undecided);
    cleared += 1;
  }
  return cleared;
}

function clearBrokenRefunds(before: Drafts, after: Map<number, Draft>, rows: BankImportRow[], lists: ReviewLists): number {
  const rowsById = byId(rows);
  let clearedRefunds = 0;
  for (const [rowId, draft] of after) {
    const purchaseId = draft.kind === 'refund' ? (draft.purchase?.rowId ?? null) : null;
    if (purchaseId === null) continue;
    const sameAsBefore = sameDecision(draftOf(before, purchaseId), draftOf(after, purchaseId));
    if (sameAsBefore && isPurchase(rowsById.get(purchaseId), after, lists)) continue;
    after.set(rowId, { kind: 'refund', purchase: null, purchaseChanged: true });
    clearedRefunds += 1;
  }
  return clearedRefunds;
}

export function settleDrafts(before: Drafts, after: Map<number, Draft>, rows: BankImportRow[], lists: ReviewLists): DraftsChange {
  const clearedOthers = clearUnclearTransfers(after, rows);
  return { drafts: after, clearedRefunds: clearBrokenRefunds(before, after, rows, lists), clearedOthers };
}

export function ruleOf(draft: Draft | undefined): BankImportRule | null {
  return (draft?.kind === 'category' && draft.rule) || null;
}

export function sameRule(a: BankImportRule | null, b: BankImportRule | null): boolean {
  return a === b || (!!a && !!b && a.id === b.id && a.pattern === b.pattern && a.category_id === b.category_id && a.asset_id === b.asset_id);
}

export function filledOf(draft: Draft | undefined): FillSource | null {
  return (draft && (draft.kind === 'category' || draft.kind === 'transfer') && draft.filled) || null;
}

export function isFilled(draft: Draft | undefined): boolean {
  return ruleOf(draft) !== null || filledOf(draft) !== null;
}

function canBeFilled(row: BankImportRow): boolean {
  return row.rules_allowed && row.overlap === null && !hasQuestion(row);
}

function ruleDraft(row: BankImportRow, lists: ReviewLists): CategoryDraft | null {
  const { rule } = row;
  if (!rule || !canBeFilled(row)) return null;
  const draft: CategoryDraft = { kind: 'category', categoryId: rule.category_id, assetId: rule.asset_id, rule };
  return isComplete(row, draft, lists) ? draft : null;
}

function filledDraft(row: BankImportRow, lists: ReviewLists): Draft | null {
  const { filled } = row;
  if (!filled || !canBeFilled(row)) return null;
  if (filled.decision === 'transfer') {
    const draft: Draft = { kind: 'transfer', accountId: filled.other_account_id, hasAmount: false, filled: filled.source };
    return isComplete(row, draft, lists) ? draft : null;
  }
  const draft: CategoryDraft = { kind: 'category', categoryId: filled.category_id, assetId: filled.asset_id, filled: filled.source };
  return isComplete(row, draft, lists) || missingAsset(row, draft, lists) !== null ? draft : null;
}

function sameFill(a: Draft | undefined, b: Draft): boolean {
  if (!a || a.kind !== b.kind || filledOf(a) !== filledOf(b) || !sameRule(ruleOf(a), ruleOf(b))) return false;
  if (a.kind === 'transfer' && b.kind === 'transfer') return a.accountId === b.accountId;
  return a.kind === 'category' && b.kind === 'category' && a.categoryId === b.categoryId && a.assetId === b.assetId;
}

export function fillFromRules(after: Map<number, Draft>, rows: BankImportRow[], lists: ReviewLists) {
  const joined = joinedRows(after);
  for (const row of rows) {
    const draft = after.get(row.id);
    if ((draft && !isFilled(draft)) || joined.has(row.id)) continue;
    const filled = ruleDraft(row, lists) ?? filledDraft(row, lists);
    if (!filled) after.delete(row.id);
    else if (!sameFill(draft, filled)) after.set(row.id, filled);
  }
}

export function workOutRules(rows: BankImportRow[], drafts: Drafts, lists: ReviewLists): DraftsChange {
  const after = new Map(drafts);
  fillFromRules(after, rows, lists);
  return settleDrafts(drafts, after, rows, lists);
}

function chosenByUser(draft: Draft): Draft {
  if (!isFilled(draft)) return draft;
  if (draft.kind === 'category') {
    const { rule, filled, ...chosen } = draft;
    return chosen;
  }
  if (draft.kind !== 'transfer') return draft;
  const { filled, ...chosen } = draft;
  return chosen;
}

export function splitDraft(row: BankImportRow | undefined): CategoryDraft {
  return row && row.matches.length > 0 ? undecided : addedAsNew;
}

function withChanges(rows: BankImportRow[], drafts: Drafts, changes: Drafts): Map<number, Draft> {
  const rowsById = byId(rows);
  const after = new Map(drafts);
  const partners = new Map<number, number>();
  for (const [incoming, outgoing] of joinedRows(drafts)) partners.set(incoming, outgoing).set(outgoing, incoming);
  const split = (rowId: number) => {
    const other = partners.get(rowId);
    if (other === undefined) return;
    for (const id of [rowId, other]) {
      partners.delete(id);
      after.set(id, splitDraft(rowsById.get(id)));
    }
  };
  for (const [rowId, draft] of changes) {
    split(rowId);
    if (draft.kind === 'pair') {
      split(draft.otherId);
      after.delete(draft.otherId);
      partners.set(rowId, draft.otherId).set(draft.otherId, rowId);
    }
    after.set(rowId, chosenByUser(draft));
  }
  return after;
}

export function changeDrafts(rows: BankImportRow[], drafts: Drafts, changes: Drafts, lists: ReviewLists): DraftsChange {
  return settleDrafts(drafts, withChanges(rows, drafts, changes), rows, lists);
}

export function keepAllowed(row: BankImportRow, draft: Draft, lists: ReviewLists): Draft {
  if (draft.kind === 'pair') return draft;
  if (row.problem === 'account_required' && (draft.kind === 'category' || draft.kind === 'skip')) return draft;
  if (!row.allowed.includes(draft.kind)) return undecided;
  if (draft.kind === 'same') return usableMatch(row, draft.match) ? draft : undecided;
  if (draft.kind === 'transfer') return transferBlock(row, lists.accounts.get(draft.accountId)) === null ? draft : undecided;
  if (draft.kind !== 'category') return draft;
  if (!knownAsset(draft.assetId, lists)) return withProperty(row, draft, null, lists);
  return draft.categoryId === null || usableCategory(row, draft.categoryId, lists) ? draft : { ...draft, categoryId: null };
}

export function keepAllowedDrafts(rows: BankImportRow[], drafts: Drafts, lists: ReviewLists): DraftsChange {
  const changes = new Map<number, Draft>();
  for (const row of rows) {
    const draft = drafts.get(row.id);
    const kept = draft && !isFilled(draft) && keepAllowed(row, draft, lists);
    if (kept && kept !== draft) changes.set(row.id, kept);
  }
  const after = withChanges(rows, drafts, changes);
  fillFromRules(after, rows, lists);
  return settleDrafts(drafts, after, rows, lists);
}

function allowsBulkChange(row: BankImportRow, draft: Draft): boolean {
  if (isAsked(row) || !row.allowed.length) return false;
  if (draft.kind === 'category') return !hasQuestion(row) || draft.categoryId !== null || draft.asNew === true;
  return draft.kind === 'skip' && !hasQuestion(row);
}

function bulkDraft(row: BankImportRow, draft: Draft, change: BulkChange, lists: ReviewLists): Draft | null {
  if (!allowsBulkChange(row, draft) || !row.allowed.includes(change.kind)) return null;
  if (change.kind === 'skip') return change;
  if (draft.kind === 'skip' && change.categoryId === null) return null;
  const current = draft.kind === 'category' ? draft : undecided;
  const assetId = change.assetId === undefined ? current.assetId : change.assetId;
  const categoryId = change.categoryId ?? current.categoryId;
  const category = usableCategory(row, categoryId, lists);
  if (categoryId !== null && !category) return null;
  const assetComesLater = (category?.scope === 'property' || category?.scope === 'vehicle') && assetId === null && change.categoryId !== null && change.assetId === undefined;
  return assetComesLater || fitsLine(category, row.category_kind, assetId, vehicleIds(lists)) ? { ...current, categoryId, assetId } : null;
}

export function bulkChanges(rows: BankImportRow[], drafts: Drafts, change: BulkChange, lists: ReviewLists): Drafts {
  const changes = new Map<number, Draft>();
  for (const row of rows) {
    const draft = bulkDraft(row, draftOf(drafts, row.id), change, lists);
    if (draft) changes.set(row.id, draft);
  }
  return changes;
}

export function undecidedLike(source: BankImportRow, chosen: CategoryDraft, rows: BankImportRow[], drafts: Drafts): number[] {
  const isSimilar = (row: BankImportRow) => {
    const draft = draftOf(drafts, row.id);
    const isUndecided = draft.kind === 'category' && draft.categoryId === null && [null, chosen.assetId].includes(draft.assetId);
    return isUndecided && row.id !== source.id && row.category_kind === source.category_kind && row.allowed.includes('category') && row.rules_allowed;
  };
  return rows.filter(isSimilar).map((row) => row.id);
}

export function refundPurchases(option: BankRefundOption): { purchase: RefundPurchase; line: BankRefundOption['lines'][number] | null }[] {
  const common = { transactionId: option.transaction_id, rowId: option.row_id, date: option.date, description: option.description };
  if (option.row_id !== null) return [{ purchase: { ...common, lineId: null, left: option.amount }, line: null }];
  return option.lines.map((line) => ({ purchase: { ...common, lineId: line.line_id, left: line.left }, line }));
}

export function samePurchase(a: RefundPurchase, b: RefundPurchase): boolean {
  return a.rowId === b.rowId && a.transactionId === b.transactionId && a.lineId === b.lineId;
}

export function leftAfterOtherRefunds(refundRowId: number, purchase: RefundPurchase, rows: BankImportRow[], drafts: Drafts): number {
  let left = purchase.left;
  for (const row of rows) {
    const draft = drafts.get(row.id);
    if (row.id !== refundRowId && draft?.kind === 'refund' && draft.purchase && samePurchase(draft.purchase, purchase)) left -= row.amount;
  }
  return left;
}

function decisionFields(draft: Draft, otherAmount: number | null) {
  if (draft.kind === 'skip') return { decision: 'skip' as const };
  if (draft.kind === 'same') return sameFields(draft.match);
  if (draft.kind === 'pair') return { decision: 'pair' as const, pair_row_id: draft.otherId };
  if (draft.kind === 'transfer') return { decision: 'transfer' as const, other_account_id: draft.accountId, other_amount: otherAmount };
  if (draft.kind === 'category') {
    return draft.categoryId === null ? null : { decision: 'category' as const, category_id: draft.categoryId, asset_id: draft.assetId };
  }
  const { rowId = null, transactionId = null, lineId = null } = draft.purchase ?? {};
  if (rowId !== null) return { decision: 'refund_of_row' as const, purchase_row_id: rowId };
  return transactionId === null || lineId === null ? null : { decision: 'refund' as const, transaction_id: transactionId, line_id: lineId };
}

export function saveRequest(
  rows: BankImportRow[],
  drafts: Drafts,
  lists: ReviewLists,
  description: (row: BankImportRow) => string,
  otherAmount: (rowId: number) => number | null,
): BankImportDecision[] | null {
  if (missingRows(rows, drafts, lists).size > 0) return null;
  const request: BankImportDecision[] = [];
  const joined = joinedRows(drafts);
  for (const row of rows) {
    if (!takesDecision(row) || joined.has(row.id)) continue;
    const draft = draftOf(drafts, row.id);
    const fields = decisionFields(draft, needsOtherAmount(row, draft, lists) ? otherAmount(row.id) : null);
    if (!fields) return null;
    request.push({ row_id: row.id, description: description(row), ...fields });
  }
  return request;
}
