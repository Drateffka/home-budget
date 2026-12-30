import {
  api,
  banks,
  bankImportErrorNumber,
  bankImportErrorRow,
  existingImportRule,
  type Asset,
  type BankImport,
  type Bank,
  type BankCategoryChoice,
  type BankImportChoices,
  type BankImportHiddenRow,
  type BankImportMatch,
  type BankImportOverlapAnswer,
  type BankImportRow,
  type BankImportRule,
  type Category,
  type SavedBankImport,
} from './api';
import { app, refresh, updateSetting } from './app.svelte';
import { isActiveProperty, isActiveVehicle } from './categoryRules';
import { ask } from './confirm.svelte';
import { parseAmount, today } from './format';
import { errorText, intlLocale, t } from './i18n/index.svelte';
import { firstRowId, isPossibleDuplicate, joinedRows, matchKey, matchUsers, pairBlock, repeatedTransfers, secondRows, usableMatch } from './importLinks';
import {
  addedAsNew,
  bulkChanges,
  byId,
  canSelect,
  changeDrafts,
  draftOf,
  keepAllowedDrafts,
  missingRows,
  needsDecision,
  newestFirst,
  sameRule,
  saveRequest,
  splitDraft,
  takesDecision,
  undecided,
  undecidedLike,
  workOutRules,
  type BulkChange,
  type CategoryDraft,
  type Draft,
  type Drafts,
  type DraftsChange,
} from './importReview';
import { draftsForView } from './importUpdate';
import { toast } from './toast.svelte';

const pageSize = 100;
const choiceDelay = 300;
const typingDelay = 200;

export interface ReviewEvents {
  onsaved: (saved: SavedBankImport) => void;
  onexpired: (message: string) => void;
}

interface SimilarPrompt {
  source: BankImportRow;
  chosen: CategoryDraft;
  text: string;
}

type SimilarMatches = { status: 'searching' | 'too_short' } | { status: 'found'; ids: ReadonlySet<number> };

function toggled(ids: ReadonlySet<number>, id: number, on: boolean): ReadonlySet<number> {
  const next = new Set(ids);
  if (on) next.delete(id);
  else next.add(id);
  return next;
}

export function lastImportBank(): Bank {
  const saved = app.settings.import_bank;
  return banks.find((bank) => bank === saved) ?? 'erste';
}

export function rememberImportBank(bank: Bank) {
  if (app.settings.import_bank !== bank) void updateSetting('import_bank', bank).catch(() => {});
}

export function isImportExpired(error: unknown): boolean {
  return ['import_expired', 'no_profile'].includes(String(error));
}

export class BankImportReview {
  readonly token: number;
  events: ReviewEvents;
  #closed = false;
  #listsRequest = 0;
  #similarRequest = 0;
  #similarTimer: ReturnType<typeof setTimeout> | undefined;
  #queue: Promise<void> = Promise.resolve();

  view = $state.raw<BankImport>()!;
  rows = $state.raw<BankImportRow[]>([]);
  categories = $state.raw<Category[]>([]);
  assets = $state.raw<Asset[]>([]);
  drafts = $state.raw<Drafts>(new Map());
  descriptions = $state<Record<number, string>>({});
  otherAmounts = $state<Record<number, string>>({});
  requestedAccounts = $state.raw<ReadonlyMap<number, number>>(new Map());
  requestedNumbers = $state.raw<ReadonlyMap<number, number | null>>(new Map());
  requestedGroups = $state.raw<ReadonlyMap<number, number>>(new Map());
  hiddenNumbers = $state.raw<ReadonlySet<number>>(new Set());
  hiddenGroups = $state.raw<ReadonlySet<number>>(new Set());
  busyRows = $state.raw<ReadonlySet<number>>(new Set());
  showHidden = $state(false);
  hidden = $state.raw<BankImportHiddenRow[]>([]);
  hiddenError = $state('');
  selected = $state.raw<ReadonlySet<number>>(new Set());
  filter = $state<'missing' | 'duplicates' | null>(null);
  filteredIds = $state.raw<ReadonlySet<number> | null>(null);
  shownCount = $state(pageSize);
  listStarts = $state(0);
  similar = $state.raw<SimilarPrompt | null>(null);
  similarMatches = $state.raw<SimilarMatches>({ status: 'searching' });
  savingRule = $state(false);
  ruleError = $state('');
  saving = $state(false);
  pendingCalls = $state(0);
  reloadFailed = $state(false);
  error = $state('');
  listsError = $state('');
  rowError = $state.raw<{ rowId: number; text: string } | null>(null);
  numberError = $state.raw<{ numberId: number; text: string } | null>(null);
  revealed = $state.raw<{ rowId: number } | null>(null);
  numberRequest = $state.raw<{ numberId: number } | null>(null);

  properties = $derived(
    app.settings.module_properties === '1' ? this.assets.filter(isActiveProperty).sort((a, b) => a.name.localeCompare(b.name, intlLocale())) : [],
  );
  vehicles = $derived(
    app.settings.module_vehicles === '1' ? this.assets.filter(isActiveVehicle).sort((a, b) => a.name.localeCompare(b.name, intlLocale())) : [],
  );
  assetsOn = $derived(this.properties.length > 0 || this.vehicles.length > 0);
  assetKeys = $derived(
    this.vehicles.length === 0
      ? { field: 'tx.asset', bulk: 'import.review.bulk_property' }
      : this.properties.length === 0
        ? { field: 'tx.vehicle', bulk: 'import.review.bulk_vehicle' }
        : { field: 'tx.asset_or_vehicle', bulk: 'import.review.bulk_asset' },
  );
  lists = $derived({
    accounts: byId(this.view.accounts),
    categories: byId(this.categories),
    properties: byId(this.properties),
    vehicles: byId(this.vehicles),
  });
  missing = $derived(missingRows(this.rows, this.drafts, this.lists));
  repeated = $derived(repeatedTransfers(this.rows, this.drafts));
  joined = $derived(joinedRows(this.drafts));
  seconds = $derived(secondRows(this.rows));
  hiddenById = $derived(new Map(this.hidden.map((hidden) => [hidden.row.id, hidden])));
  allRows = $derived(this.hidden.length > 0 ? newestFirst([...this.rows, ...this.hidden.map(({ row }) => row)]) : this.rows);
  listed = $derived.by(() => {
    const ids = this.filteredIds;
    const list: BankImportRow[] = [];
    for (const row of this.allRows) {
      if (this.joined.has(row.id) || firstRowId(row) !== null) continue;
      if (ids && !ids.has(row.id) && !this.hiddenById.has(row.id)) continue;
      if (this.isRowHidden(row)) continue;
      const draft = draftOf(this.drafts, row.id);
      list.push(row, ...(this.seconds.get(row.id) ?? []), ...(draft.kind === 'pair' ? (this.seconds.get(draft.otherId) ?? []) : []));
    }
    return list;
  });
  shown = $derived(this.listed.slice(0, this.shownCount));
  selectable = $derived(this.listed.filter((row) => canSelect(row) && !this.hiddenById.has(row.id)));
  unchosenNumbers = $derived(this.view.numbers.filter((number) => number.status === 'new').length);
  newLinks = $derived(this.view.numbers.filter((number) => number.pending).length);
  noRows = $derived(!this.rows.some(takesDecision));
  nothingToSave = $derived(this.noRows && this.newLinks === 0);
  hiddenCount = $derived(this.view.review?.hidden ?? 0);
  duplicates = $derived(new Set(this.rows.filter((row) => isPossibleDuplicate(row, draftOf(this.drafts, row.id))).map((row) => row.id)));
  filterOutdated = $derived.by(() => {
    if (this.filter !== 'missing') return false;
    const ids = this.filteredIds;
    return ids !== null && (ids.size !== this.missing.size || [...this.missing].some((id) => !ids.has(id)));
  });
  canSave = $derived(this.missing.size === 0 && this.unchosenNumbers === 0 && !this.saving && this.pendingCalls === 0 && !this.reloadFailed);
  similarIds = $derived.by(() => {
    if (!this.similar) return [];
    const { source, chosen } = this.similar;
    const matches = this.similarMatches;
    if (matches.status !== 'found') return [];
    const shown = new Set(this.rows.filter((row) => !this.isRowHidden(row)).map((row) => row.id));
    return undecidedLike(source, chosen, this.rows, this.drafts).filter((id) => matches.ids.has(id) && shown.has(id));
  });

  constructor(view: BankImport, events: ReviewEvents) {
    this.token = view.token;
    this.events = events;
    this.view = view;
    this.rows = newestFirst(view.review?.rows ?? []);
    this.drafts = draftsForView({ rows: [], accounts: new Map() }, new Map(), this.rows, this.lists, { isReload: false }).drafts;
  }

  close() {
    if (this.#closed) return;
    this.#closed = true;
    this.closeSimilar();
    void api.cancelBankImport(this.token);
  }

  async loadLists() {
    const request = ++this.#listsRequest;
    const isStale = () => this.#closed || request !== this.#listsRequest;
    try {
      const [categories, assets] = await Promise.all([api.listCategories(), api.listAssets(true)]);
      if (isStale()) return;
      this.categories = categories;
      this.assets = assets;
      this.listsError = '';
      this.#apply(keepAllowedDrafts(this.rows, this.drafts, this.lists));
    } catch (e) {
      if (!isStale()) this.listsError = errorText(e);
    }
  }

  description(row: BankImportRow): string {
    return this.descriptions[row.id] ?? row.description;
  }

  #apply({ drafts, clearedRefunds, clearedOthers }: DraftsChange) {
    const [before, joinedBefore] = [this.drafts, this.joined];
    this.drafts = drafts;
    for (const rowId of Object.keys(this.otherAmounts).map(Number)) {
      const [old, draft] = [draftOf(before, rowId), draftOf(drafts, rowId)];
      if (old.kind !== 'transfer' || draft.kind !== 'transfer' || old.accountId !== draft.accountId) delete this.otherAmounts[rowId];
    }
    this.#keepListed([...joinedBefore.keys()].filter((rowId) => !this.joined.has(rowId)));
    if (this.selected.size > 0) this.#keepSelected();
    if (clearedRefunds > 0) toast.warning(t('import.review.refunds_cleared', { count: clearedRefunds }));
    if (clearedOthers > 0) toast.warning(t('import.review.decisions_cleared', { count: clearedOthers }));
  }

  #change(changes: Drafts) {
    if (this.saving) return;
    this.#apply(changeDrafts(this.rows, this.drafts, changes, this.lists));
    if (this.rowError && changes.has(this.rowError.rowId)) this.rowError = null;
  }

  choose(row: BankImportRow, draft: Draft) {
    if (this.saving) return;
    if (draft.kind === 'transfer') delete this.otherAmounts[row.id];
    this.#change(new Map([[row.id, draft]]));
    this.#offerSimilar(row);
  }

  setOtherAmount(row: BankImportRow, text: string) {
    const draft = draftOf(this.drafts, row.id);
    if (draft.kind !== 'transfer' || this.saving) return;
    this.otherAmounts[row.id] = text;
    const hasAmount = this.#otherAmount(row.id) !== null;
    if (hasAmount === draft.hasAmount && !draft.suggested) return;
    this.#change(new Map([[row.id, { kind: 'transfer', accountId: draft.accountId, hasAmount }]]));
  }

  linkMatch(row: BankImportRow, match: BankImportMatch) {
    const user = matchUsers(this.drafts).get(matchKey(match)) ?? row.id;
    if (usableMatch(row, match) && user === row.id) this.choose(row, { kind: 'same', match });
  }

  joinRows(row: BankImportRow, other: BankImportRow) {
    if (pairBlock(row, other, this.drafts) !== null) return;
    const [outgoing, incoming] = row.amount < 0 ? [row, other] : [other, row];
    this.choose(outgoing, { kind: 'pair', otherId: incoming.id });
    this.#keepListed([outgoing.id]);
  }

  splitRows(row: BankImportRow) {
    if (draftOf(this.drafts, row.id).kind === 'pair') this.choose(row, splitDraft(row));
  }

  addAsNew(row: BankImportRow) {
    this.choose(row, addedAsNew);
  }

  ownerId(rowId: number): number {
    const row = this.rows.find(({ id }) => id === rowId);
    const firstId = (row && firstRowId(row)) ?? rowId;
    return this.joined.get(firstId) ?? firstId;
  }

  #otherAmount(rowId: number): number | null {
    const amount = parseAmount(this.otherAmounts[rowId] ?? '');
    return amount !== null && amount > 0 ? amount : null;
  }

  setFilter(filter: 'missing' | 'duplicates' | null) {
    this.filter = filter;
    this.filteredIds = filter === 'missing' ? new Set(this.missing) : filter === 'duplicates' ? new Set(this.duplicates) : null;
    this.#startList();
    this.#keepSelected();
  }

  #startList() {
    this.shownCount = pageSize;
    this.listStarts += 1;
  }

  #keepListed(rowIds: number[]) {
    if (!this.filteredIds || rowIds.length === 0) return;
    this.filteredIds = new Set([...this.filteredIds, ...rowIds.map((rowId) => this.ownerId(rowId))]);
  }

  colorOf(numberId: number | null): number | null {
    const index = this.view.numbers.findIndex(({ id }) => id === numberId);
    return index < 0 ? null : (index % 6) + 1;
  }

  isRowHidden(row: BankImportRow): boolean {
    return (row.number_id !== null && this.hiddenNumbers.has(row.number_id)) || (row.group_id !== null && this.hiddenGroups.has(row.group_id));
  }

  showNumberRows(numberId: number, on: boolean) {
    this.hiddenNumbers = toggled(this.hiddenNumbers, numberId, on);
    this.#keepSelected();
  }

  showGroupRows(groupId: number, on: boolean) {
    this.hiddenGroups = toggled(this.hiddenGroups, groupId, on);
    this.#keepSelected();
  }

  setShowHidden(on: boolean) {
    if (this.saving) return;
    this.showHidden = on;
    this.hidden = [];
    this.hiddenError = '';
    this.#startList();
    if (on) this.loadHidden();
  }

  loadHidden() {
    this.#enqueue(async () => {
      this.hidden = await this.#hiddenRows(this.view);
    });
  }

  async #hiddenRows(view: BankImport): Promise<BankImportHiddenRow[]> {
    if (!this.showHidden) return [];
    try {
      const hidden = view.review && view.review.hidden > 0 ? await api.hiddenImportRows(this.token) : [];
      this.hiddenError = '';
      return this.showHidden ? hidden : [];
    } catch (e) {
      if (isImportExpired(e)) throw e;
      this.hiddenError = errorText(e);
      return [];
    }
  }

  showMore() {
    this.shownCount += pageSize;
  }

  #keepSelected() {
    this.selected = new Set(this.selectable.filter((row) => this.selected.has(row.id)).map((row) => row.id));
  }

  select(rowIds: number[], on: boolean) {
    const next = new Set(this.selected);
    for (const id of rowIds) {
      if (on) next.add(id);
      else next.delete(id);
    }
    this.selected = next;
    this.closeSimilar();
  }

  applyToSelected(change: BulkChange) {
    this.closeSimilar();
    const rows = this.rows.filter((row) => this.selected.has(row.id));
    const changes = bulkChanges(rows, this.drafts, change, this.lists);
    this.#change(changes);
    toast.info(t('import.review.bulk_done', { changed: changes.size, unchanged: rows.length - changes.size }));
  }

  closeSimilar() {
    clearTimeout(this.#similarTimer);
    this.#similarRequest += 1;
    this.similar = null;
    this.ruleError = '';
  }

  #offerSimilar(source: BankImportRow) {
    this.closeSimilar();
    const chosen = draftOf(this.drafts, source.id);
    if (this.selected.size > 0 || chosen.kind !== 'category' || needsDecision(source, chosen, this.lists)) return;
    const text = source.suggested_fragment ?? '';
    if (text === '' || undecidedLike(source, chosen, this.rows, this.drafts).length === 0) return;
    const prompt = { source, chosen, text };
    this.#searchSimilar(prompt, choiceDelay, () => {
      this.similar = prompt;
      if (this.similarIds.length === 0) this.similar = null;
    });
  }

  setSimilarText(text: string) {
    if (!this.similar || this.savingRule) return;
    this.ruleError = '';
    this.similar = { ...this.similar, text };
    this.similarMatches = { status: 'searching' };
    this.#searchSimilar(this.similar, typingDelay);
  }

  #searchSimilar({ source, text }: SimilarPrompt, delay: number, onfound?: () => void) {
    const request = ++this.#similarRequest;
    const isStale = () => this.#closed || request !== this.#similarRequest;
    clearTimeout(this.#similarTimer);
    this.#similarTimer = setTimeout(async () => {
      try {
        const ids = await api.similarImportRows(this.token, source.id, text);
        if (isStale()) return;
        this.similarMatches = ids ? { status: 'found', ids: new Set(ids) } : { status: 'too_short' };
        onfound?.();
      } catch (e) {
        if (isStale()) return;
        this.closeSimilar();
        this.fail(e);
      }
    }, delay);
  }

  applyToSimilar() {
    if (!this.similar || this.savingRule || this.similarIds.length === 0) return;
    const { chosen } = this.similar;
    const changes = new Map(this.similarIds.map((id) => [id, chosen]));
    this.closeSimilar();
    this.#change(changes);
    toast.success(t('import.review.similar_done', { count: changes.size }));
  }

  requestNumber(numberId: number) {
    this.numberRequest = { numberId };
  }

  async saveRule(): Promise<boolean> {
    const prompt = this.similar;
    if (!prompt || this.saving || this.savingRule || this.similarMatches.status !== 'found') return false;
    let failure = await this.#sendRule(prompt, null);
    const existing = this.similar === prompt ? existingImportRule(failure) : null;
    if (existing) {
      const confirmed = await ask({
        title: t('import.rule.change_title'),
        message: t('import.rule.change_message'),
        names: { pattern: existing.pattern, from: existing.category, into: this.#targetName(prompt.chosen) },
        confirmLabel: t('import.rule.change'),
        danger: true,
      });
      if (!confirmed || this.similar !== prompt || this.saving || this.savingRule) return false;
      failure = await this.#sendRule(prompt, existing.id);
    }
    if (failure === null) return true;
    const message = isImportExpired(failure) ? t('error.import_rule_not_saved') : errorText(failure);
    if (this.similar === prompt) this.ruleError = message;
    toast.error(message);
    return false;
  }

  #targetName({ categoryId, assetId }: CategoryDraft): string {
    const category = this.lists.categories.get(categoryId ?? 0)?.name ?? '';
    const property = (this.lists.properties.get(assetId ?? 0) ?? this.lists.vehicles.get(assetId ?? 0))?.name;
    return property ? `${category} (${property})` : category;
  }

  #sendRule(prompt: SimilarPrompt, id: number | null): Promise<unknown> {
    const { chosen, text } = prompt;
    const ids = this.similarIds;
    const rule = { pattern: text, account_id: null, category_id: chosen.categoryId ?? 0, asset_id: chosen.assetId };
    let failure: unknown = 'import_rule_not_saved';
    this.savingRule = true;
    this.ruleError = '';
    const send = async () => {
      try {
        this.#showSavedRule(prompt, ids, await api.saveRuleInImport(this.token, id, rule));
        failure = null;
      } catch (e) {
        failure = e;
        if (isImportExpired(e)) this.fail(e);
      }
    };
    return new Promise((resolve) => {
      this.#enqueue(send, () => {
        this.savingRule = false;
        resolve(failure);
      });
    });
  }

  #showSavedRule(prompt: SimilarPrompt, ids: number[], found: { row_id: number; rule: BankImportRule }[]) {
    toast.success(t('import.rule.saved', { pattern: prompt.text.trim() }));
    if (this.#closed) return;
    if (this.similar === prompt) {
      const { chosen } = prompt;
      const undecided = new Set(undecidedLike(prompt.source, chosen, this.rows, this.drafts));
      const changes = new Map(ids.filter((id) => undecided.has(id)).map((id) => [id, chosen]));
      this.closeSimilar();
      if (changes.size > 0) {
        this.#change(changes);
        toast.success(t('import.review.similar_done', { count: changes.size }));
      }
    }
    const rules = new Map(found.map(({ row_id, rule }) => [row_id, rule]));
    this.rows = this.rows.map((row) => {
      const rule = rules.get(row.id) ?? null;
      return sameRule(row.rule, rule) ? row : { ...row, rule };
    });
    this.#apply(workOutRules(this.rows, this.drafts, this.lists));
  }

  fail(error: unknown) {
    if (this.#closed) return;
    if (isImportExpired(error)) this.events.onexpired(errorText(error));
    else this.error = errorText(error);
  }

  #enqueue(task: () => Promise<unknown>, ondone = () => {}) {
    this.pendingCalls += 1;
    this.#queue = this.#queue.then(async () => {
      try {
        const isCurrent = !this.reloadFailed || (await this.#reload(this.error));
        if (isCurrent && !this.#closed) await task();
      } catch (e) {
        this.fail(e);
      } finally {
        ondone();
        this.pendingCalls -= 1;
      }
    });
  }

  async #changeSession(rowId: number, call: () => Promise<BankImport>): Promise<boolean> {
    try {
      const isShown = await this.#receive(await call(), false);
      if (isShown) this.#keepListed([rowId]);
      return isShown;
    } catch (e) {
      if (!this.#closed) await this.#reloadAfter(e, rowId);
      return false;
    }
  }

  async #receive(view: BankImport, isReload: boolean): Promise<boolean> {
    const hidden = this.#closed ? [] : await this.#hiddenRows(view);
    if (this.#closed) return false;
    this.reloadFailed = false;
    this.#showView(view, hidden, isReload);
    return true;
  }

  #showView(view: BankImport, hidden: BankImportHiddenRow[], isReload: boolean) {
    const shown = { rows: this.rows, accounts: this.lists.accounts };
    const lastShown = this.shown.at(-1)?.id;
    this.view = view;
    this.rows = newestFirst(view.review?.rows ?? []);
    this.hidden = hidden;
    this.closeSimilar();
    this.#apply(draftsForView(shown, this.drafts, this.rows, this.lists, { isReload }));
    if (isReload && this.filter) this.setFilter(this.filter);
    else this.#keepSelected();
    this.shownCount = Math.max(this.shownCount, this.listed.findIndex((row) => row.id === lastShown) + 1);
  }

  #callForRow(rowId: number, task: () => Promise<unknown>) {
    if (this.saving || this.busyRows.has(rowId)) return;
    if (this.rowError?.rowId === rowId) this.rowError = null;
    this.busyRows = new Set([...this.busyRows, rowId]);
    this.closeSimilar();
    this.#enqueue(task, () => {
      this.busyRows = new Set([...this.busyRows].filter((id) => id !== rowId));
    });
  }

  restore(rowId: number, restored: boolean) {
    this.#callForRow(rowId, () => this.#changeSession(rowId, () => api.restoreImportRow(this.token, rowId, restored)));
  }

  answerOverlap(row: BankImportRow, answer: BankImportOverlapAnswer) {
    if (JSON.stringify(row.overlap?.answer) !== JSON.stringify(answer)) this.#answerOverlap(row, answer);
  }

  skipOverlap(row: BankImportRow) {
    if (this.saving || this.busyRows.has(row.id)) return;
    if (row.overlap?.answer?.answer === 'add_as_new') {
      this.choose(row, { kind: 'skip' });
      return;
    }
    this.#change(new Map([[row.id, undecided]]));
    this.#answerOverlap(row, { answer: 'add_as_new' }, () => {
      const current = this.rows.find(({ id }) => id === row.id);
      const isOpen = current?.overlap?.answer?.answer === 'add_as_new' && current.allowed.includes('skip');
      if (isOpen) this.#change(new Map([[row.id, { kind: 'skip' }]]));
    });
  }

  #answerOverlap(row: BankImportRow, answer: BankImportOverlapAnswer, onanswered = () => {}) {
    const asked = row.overlap?.rows ?? [];
    this.#callForRow(row.id, async () => {
      const current = this.rows.find(({ id }) => id === row.id)?.overlap;
      const wasAsked = current?.rows.every((possible) => asked.some((old) => old.row_id === possible.row_id && old.can_be_same === possible.can_be_same));
      if (!wasAsked) return;
      if (await this.#changeSession(row.id, () => api.answerImportOverlap(this.token, row.id, answer))) onanswered();
    });
  }

  changeAccount(row: BankImportRow, accountId: number) {
    if (this.saving) return;
    if (this.rowError?.rowId === row.id) this.rowError = null;
    this.requestedAccounts = new Map(this.requestedAccounts).set(row.id, accountId);
    this.closeSimilar();
    const request = () => this.#changeSession(row.id, () => api.changeImportRowAccount(this.token, row.id, accountId));
    this.#enqueue(request, () => {
      if (this.requestedAccounts.get(row.id) !== accountId) return;
      const others = new Map(this.requestedAccounts);
      others.delete(row.id);
      this.requestedAccounts = others;
    });
  }

  chooseNumber(numberId: number, accountId: number | null) {
    if (this.saving) return;
    this.requestedNumbers = new Map(this.requestedNumbers).set(numberId, accountId);
    this.#changeAccounts(numberId, { numbers: [{ number_id: numberId, account_id: accountId }], groups: [] }, () => {
      if (this.requestedNumbers.get(numberId) !== accountId) return;
      const others = new Map(this.requestedNumbers);
      others.delete(numberId);
      this.requestedNumbers = others;
    });
  }

  chooseGroup(groupId: number, accountId: number) {
    if (this.saving) return;
    this.requestedGroups = new Map(this.requestedGroups).set(groupId, accountId);
    this.#changeAccounts(null, { numbers: [], groups: [{ group_id: groupId, account_id: accountId }] }, () => {
      if (this.requestedGroups.get(groupId) !== accountId) return;
      const others = new Map(this.requestedGroups);
      others.delete(groupId);
      this.requestedGroups = others;
    });
  }

  chooseOpening(accountId: number, chosen: boolean) {
    this.#changeImport(() => api.chooseImportOpening(this.token, accountId, chosen));
  }

  chooseBankCategory(nameKey: string, choice: BankCategoryChoice) {
    this.#changeImport(() => api.chooseImportBankCategory(this.token, nameKey, choice), choice.choice === 'create');
  }

  #changeImport(call: () => Promise<BankImport>, listsChanged = false) {
    if (this.saving) return;
    this.closeSimilar();
    this.#enqueue(async () => {
      try {
        await this.#receive(await call(), false);
        if (listsChanged) await this.loadLists();
      } catch (e) {
        if (isImportExpired(e)) throw e;
        if (await this.#reload(errorText(e))) this.error = errorText(e);
      }
    });
  }

  #changeAccounts(numberId: number | null, choices: BankImportChoices, ondone: () => void) {
    this.numberError = null;
    this.closeSimilar();
    this.#enqueue(async () => {
      try {
        await this.#receive(await api.saveImportAccounts(this.token, choices), false);
      } catch (e) {
        if (isImportExpired(e)) throw e;
        if (!(await this.#reload(errorText(e)))) return;
        if (numberId === null) this.error = errorText(e);
        else this.numberError = { numberId, text: errorText(e) };
      }
    }, ondone);
  }

  async save() {
    if (!this.canSave) return;
    const request = saveRequest(this.rows, this.drafts, this.lists, (row) => this.description(row), (rowId) => this.#otherAmount(rowId));
    if (!request) return;
    const profile = app.profile?.name ?? '';
    this.saving = true;
    this.error = '';
    this.rowError = null;
    this.numberError = null;
    this.closeSimilar();
    try {
      const saved = await api.saveBankImport(this.token, request, today());
      const isSaved = saved.batch_id !== null;
      if (isSaved) refresh();
      if (!this.#closed) this.events.onsaved(saved);
      else if (isSaved) toast.success(t('import.leave.saved', { profile }));
      else toast.info(t('import.leave.not_saved', { profile }));
    } catch (e) {
      if (this.#closed) toast.warning(t('import.leave.not_saved', { profile }));
      else await this.#reloadAfter(e, bankImportErrorRow(e));
    } finally {
      this.saving = false;
    }
  }

  async #reloadAfter(failure: unknown, rowId: number | null) {
    if (isImportExpired(failure)) {
      this.fail(failure);
      return;
    }
    const message = errorText(failure);
    if (!(await this.#reload(message))) return;
    const numberId = bankImportErrorNumber(failure);
    if (numberId !== null) {
      this.numberError = { numberId, text: message };
      return;
    }
    const shownId = rowId === null ? null : (this.joined.get(rowId) ?? rowId);
    if (shownId === null || !this.allRows.some((row) => row.id === shownId)) {
      this.error = message;
      return;
    }
    this.rowError = { rowId: shownId, text: message };
    this.reveal(shownId);
  }

  async #reload(message: string): Promise<boolean> {
    try {
      if (!(await this.#receive(await api.bankImport(this.token), true))) return false;
      this.error = '';
      void this.loadLists();
      return true;
    } catch (e) {
      if (isImportExpired(e)) {
        this.fail(e);
      } else if (!this.#closed) {
        this.reloadFailed = true;
        this.error = message;
      }
      return false;
    }
  }

  retryReload() {
    if (!this.saving) this.#enqueue(async () => {});
  }

  reloadOnReturn() {
    if (!this.saving) this.#enqueue(() => this.#reload(t('import.review.reload_failed')));
  }

  show(view: BankImport) {
    this.reloadFailed = false;
    this.error = '';
    this.#showView(view, [], true);
    void this.loadLists();
    if (this.showHidden) this.loadHidden();
  }

  reveal(rowId: number) {
    const row = this.allRows.find(({ id }) => id === rowId);
    if (row?.number_id != null) this.showNumberRows(row.number_id, true);
    if (row?.group_id != null) this.showGroupRows(row.group_id, true);
    this.#keepListed([rowId]);
    const index = this.listed.findIndex((row) => row.id === rowId);
    if (index < 0) return;
    this.shownCount = Math.max(this.shownCount, index + 1);
    this.revealed = { rowId };
  }
}
