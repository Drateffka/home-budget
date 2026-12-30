import type { BankImportMatch, BankImportRow, BankImportSame } from './api';
import type { Draft, Drafts } from './importReview';

export type RowMode = 'overlap' | 'second' | 'same' | 'pair' | 'question' | 'normal';

export function sameFields(choice: BankImportSame): BankImportSame {
  if (choice.decision === 'same_transaction' || choice.decision === 'convert_expense') return { decision: choice.decision, transaction_id: choice.transaction_id };
  if (choice.decision === 'same_refund') return { decision: choice.decision, refund_id: choice.refund_id };
  return { decision: choice.decision, rule_id: choice.rule_id, occurrence_date: choice.occurrence_date };
}

export function choiceKey(choice: BankImportSame): string {
  return Object.values(sameFields(choice)).join('.');
}

export function matchKey(match: BankImportMatch): string {
  return `${choiceKey(match)}.${match.account_id}`;
}

export function matchContent(match: BankImportMatch): string {
  return JSON.stringify([matchKey(match), match.kind, match.date, match.description, match.amount, match.currency, match.other_account_id, match.has_bank_data]);
}

export function usableMatch(row: BankImportRow, match: BankImportMatch): boolean {
  const content = matchContent(match);
  return row.matches.some((found) => found.blocked === null && matchContent(found) === content);
}

export function matchUsers(drafts: Drafts): Map<string, number> {
  const users = new Map<string, number>();
  for (const [rowId, draft] of drafts) {
    if (draft.kind === 'same') users.set(matchKey(draft.match), rowId);
  }
  return users;
}

export function isAsked(row: BankImportRow): boolean {
  return row.overlap !== null && row.overlap.answer === null;
}

export function firstRowId(row: BankImportRow): number | null {
  return row.overlap?.answer?.answer === 'same_transaction' ? row.overlap.answer.row_id : null;
}

export function secondRows(rows: BankImportRow[]): Map<number, BankImportRow[]> {
  const seconds = new Map<number, BankImportRow[]>();
  for (const row of rows) {
    const first = firstRowId(row);
    if (first !== null) seconds.set(first, [...(seconds.get(first) ?? []), row]);
  }
  return seconds;
}

export function joinedRows(drafts: Drafts): Map<number, number> {
  const joined = new Map<number, number>();
  for (const [rowId, draft] of drafts) {
    if (draft.kind === 'pair') joined.set(draft.otherId, rowId);
  }
  return joined;
}

export function canJoin(a: BankImportRow, b: BankImportRow): boolean {
  const isFree = (row: BankImportRow) => row.allowed.includes('pair') && !isAsked(row) && firstRowId(row) === null;
  return isFree(a) && isFree(b) && a.pairs.includes(b.id) && b.pairs.includes(a.id);
}

export function pairBlock(row: BankImportRow, other: BankImportRow, drafts: Drafts): 'question_first' | 'joined' | null {
  if (!canJoin(row, other)) return 'question_first';
  const draft = drafts.get(other.id);
  const partner = draft?.kind === 'pair' ? draft.otherId : joinedRows(drafts).get(other.id);
  return partner === undefined || partner === row.id ? null : 'joined';
}

export function hasQuestion(row: BankImportRow): boolean {
  return row.matches.length > 0 || row.pairs.length > 0 || row.notice !== null;
}

export function isUnanswered(row: BankImportRow, draft: Draft): boolean {
  return hasQuestion(row) && draft.kind === 'category' && draft.categoryId === null && !draft.asNew;
}

export function isPossibleDuplicate(row: BankImportRow, draft: Draft): boolean {
  const mode = rowMode(row, draft);
  if (mode === 'overlap') return true;
  if (mode === 'same') return !(draft.kind === 'same' && draft.match.automatic);
  return mode === 'question' && row.matches.length > 0;
}

export function rowMode(row: BankImportRow, draft: Draft): RowMode {
  if (isAsked(row)) return 'overlap';
  if (firstRowId(row) !== null) return 'second';
  if (draft.kind === 'same' || draft.kind === 'pair') return draft.kind;
  return row.allowed.length > 0 && isUnanswered(row, draft) ? 'question' : 'normal';
}

export function repeatedTransfers(rows: BankImportRow[], drafts: Drafts): Set<number> {
  const rowsById = new Map(rows.map((row) => [row.id, row]));
  const goesTo = (from: BankImportRow, to: BankImportRow) => {
    const draft = drafts.get(from.id);
    return draft?.kind === 'transfer' && draft.accountId === to.account_id;
  };
  const isRepeated = (row: BankImportRow) =>
    row.pairs.some((id) => {
      const other = rowsById.get(id);
      return other !== undefined && goesTo(row, other) && goesTo(other, row);
    });
  return new Set(rows.filter(isRepeated).map((row) => row.id));
}

export function countTwoRowTransfers(drafts: Drafts): number {
  const occurrences = new Set<string>();
  let count = 0;
  for (const draft of drafts.values()) {
    if (draft.kind === 'pair') count += 1;
    if (draft.kind !== 'same' || draft.match.decision !== 'same_occurrence') continue;
    if (occurrences.has(choiceKey(draft.match))) count += 1;
    occurrences.add(choiceKey(draft.match));
  }
  return count;
}
