import type { BankImportRow } from './api';
import { canJoin, choiceKey, firstRowId, isAsked, matchContent, matchKey, matchUsers, usableMatch } from './importLinks';
import {
  byId,
  fillFromRules,
  keepAllowed,
  isFilled,
  settleDrafts,
  splitDraft,
  transferBlock,
  undecided,
  type Draft,
  type Drafts,
  type DraftsChange,
  type ImportAccount,
  type ReviewLists,
} from './importReview';

export interface ShownReview {
  rows: BankImportRow[];
  accounts: Map<number, ImportAccount>;
}

function isSuggested(draft: Draft): boolean {
  return 'suggested' in draft && draft.suggested === true;
}

function isEmpty(draft: Draft): boolean {
  return draft.kind === 'category' && draft.categoryId === null;
}

function hasNewMatch(shown: BankImportRow, row: BankImportRow): boolean {
  if (row.matches.length === 0) return false;
  const known = new Set(shown.matches.map(matchContent));
  return row.matches.some((match) => !known.has(matchContent(match)));
}

function keepDraft(shown: BankImportRow, row: BankImportRow, draft: Draft, lists: ReviewLists): Draft {
  if (isAsked(row)) return undecided;
  if (hasNewMatch(shown, row) && draft.kind !== 'same' && draft.kind !== 'skip') return undecided;
  if (draft.kind === 'transfer' && row.pairs.some((id) => !shown.pairs.includes(id))) return undecided;
  return keepAllowed(row, draft, lists);
}

function suggestedDraft(
  row: BankImportRow,
  rowsById: Map<number, BankImportRow>,
  canBeSuggested: ReadonlySet<number>,
  lists: ReviewLists,
): Draft | null {
  const suggestion = row.suggestion;
  if (!suggestion) return null;
  if (suggestion.decision === 'transfer') {
    const accountId = suggestion.other_account_id;
    return transferBlock(row, lists.accounts.get(accountId)) === null ? { kind: 'transfer', accountId, hasAmount: false, suggested: true } : null;
  }
  if (suggestion.decision === 'pair') {
    const other = rowsById.get(suggestion.pair_row_id);
    if (!other || row.amount >= 0 || !canBeSuggested.has(other.id) || !canJoin(row, other)) return null;
    const isMutual = other.suggestion?.decision === 'pair' && other.suggestion.pair_row_id === row.id;
    return isMutual ? { kind: 'pair', otherId: other.id, suggested: true } : null;
  }
  const match = row.matches.find((found) => choiceKey(found) === choiceKey(suggestion));
  return match && usableMatch(row, match) ? { kind: 'same', match, suggested: true } : null;
}

export function draftsForView(
  shown: ShownReview,
  drafts: Drafts,
  rows: BankImportRow[],
  lists: ReviewLists,
  { isReload }: { isReload: boolean },
): DraftsChange {
  const shownRows = byId(shown.rows);
  const rowsById = byId(rows);
  const after = new Map<number, Draft>();
  const inPairs = new Set<number>();
  const untouched: BankImportRow[] = [];
  let cleared = 0;

  const sameAccount = (shownId: number | null, accountId: number | null) => {
    if (shownId === null || shownId !== accountId) return false;
    const currency = shown.accounts.get(shownId)?.currency;
    return currency !== undefined && currency === lists.accounts.get(shownId)?.currency;
  };
  const sameRow = (shownRow: BankImportRow, row: BankImportRow) =>
    sameAccount(shownRow.account_id, row.account_id) && shownRow.amount === row.amount && shownRow.currency === row.currency;
  const keepsPair = (rowId: number, otherId: number) => {
    const [outgoing, incoming] = [rowsById.get(rowId), rowsById.get(otherId)];
    if (!outgoing || !incoming || !canJoin(outgoing, incoming)) return false;
    return [outgoing, incoming].every((row) => {
      const shownRow = shownRows.get(row.id);
      return shownRow !== undefined && !hasNewMatch(shownRow, row) && (!isReload || sameRow(shownRow, row));
    });
  };

  for (const [rowId, draft] of drafts) {
    if (draft.kind !== 'pair' || isSuggested(draft)) continue;
    const isKept = keepsPair(rowId, draft.otherId);
    if (isKept) after.set(rowId, draft);
    else cleared += 1;
    for (const id of [rowId, draft.otherId]) {
      const row = rowsById.get(id);
      inPairs.add(id);
      if (!isKept && row && firstRowId(row) === null) after.set(id, isAsked(row) ? undecided : splitDraft(row));
    }
  }

  const used = matchUsers(after);
  for (const row of rows) {
    if (inPairs.has(row.id) || firstRowId(row) !== null) continue;
    const shownRow = shownRows.get(row.id);
    const draft = drafts.get(row.id);
    if (!draft || isSuggested(draft) || isFilled(draft)) {
      const isMoved = isReload && shownRow && (shownRow.account_id !== null || row.account_id !== null) && !sameRow(shownRow, row);
      if (isMoved) after.set(row.id, undecided);
      else untouched.push(row);
      continue;
    }
    const isSameRow = shownRow && (!isReload || sameRow(shownRow, row));
    const hasSameOther = draft.kind !== 'transfer' || !isReload || sameAccount(draft.accountId, draft.accountId);
    let kept = isSameRow && hasSameOther ? keepDraft(shownRow, row, draft, lists) : undecided;
    if (kept.kind === 'same') {
      const key = matchKey(kept.match);
      if (used.has(key)) kept = undecided;
      else used.set(key, row.id);
    }
    if (!isEmpty(draft) && isEmpty(kept)) cleared += 1;
    after.set(row.id, kept);
  }

  const canBeSuggested = new Set(untouched.filter((row) => !isAsked(row)).map((row) => row.id));
  for (const row of untouched) {
    const draft = canBeSuggested.has(row.id) ? suggestedDraft(row, rowsById, canBeSuggested, lists) : null;
    if (draft && (draft.kind !== 'same' || !used.has(matchKey(draft.match)))) after.set(row.id, draft);
  }
  fillFromRules(after, rows, lists);

  const settled = settleDrafts(drafts, after, rows, lists);
  return { ...settled, clearedOthers: settled.clearedOthers + cleared };
}
