<script lang="ts">
  import { tick, untrack } from 'svelte';
  import { app, transactionDialogOpen } from '$lib/app.svelte';
  import type { BankImportReview } from '$lib/bankImport.svelte';
  import { intlLocale, t } from '$lib/i18n/index.svelte';
  import { firstRowId, hasQuestion } from '$lib/importLinks';
  import { draftOf } from '$lib/importReview';
  import BankImportBulk from './BankImportBulk.svelte';
  import BankImportChoice from './BankImportChoice.svelte';
  import BankImportNumbers from './BankImportNumbers.svelte';
  import BankImportRefund from './BankImportRefund.svelte';
  import BankImportRow from './BankImportRow.svelte';
  import BankImportSimilar from './BankImportSimilar.svelte';
  import Icon from './Icon.svelte';

  let { review, oncancel, heading = $bindable() }: { review: BankImportReview; oncancel: () => void; heading?: HTMLHeadingElement } = $props();

  let scroller = $state<HTMLDivElement>();
  let dialog = $state.raw<{ kind: 'refund' | 'choice'; rowId: number } | null>(null);
  let listStart = 0;
  let places: ReturnType<typeof visibleRows> | null = null;

  const dialogRow = $derived.by(() => {
    const row = dialog && !review.joined.has(dialog.rowId) ? review.rows.find(({ id }) => id === dialog?.rowId) : undefined;
    if (!row || !dialog) return null;
    const isOpen = dialog.kind === 'refund' ? firstRowId(row) === null && draftOf(review.drafts, row.id).kind === 'refund' : hasQuestion(row) || row.overlap;
    return isOpen ? { kind: dialog.kind, row } : null;
  });

  const left = $derived(review.missing.size);
  const similarAnnouncement = $derived.by(() => {
    if (!review.similar) return '';
    const isFound = review.similarMatches.status === 'found';
    return isFound && review.similarIds.length === 0 ? t('import.similar.announcement_rule') : t('import.similar.announcement', { count: review.similarIds.length });
  });
  const nothingText = $derived.by(() => {
    const { summary } = review.view.review;
    const total = (items: { rows: number }[]) => items.reduce((sum, item) => sum + item.rows, 0);
    const reasons = [
      { key: 'import.review.reason_before_opening', count: total(summary.before_opening) },
      { key: 'import.review.reason_not_imported', count: total(summary.not_imported) },
      { key: 'import.review.reason_repeated', count: summary.repeated },
      { key: 'import.review.reason_not_completed', count: summary.not_completed },
    ].filter(({ count }) => count > 0);
    if (reasons.length === 0) return t('import.review.empty');
    return t('import.review.nothing_reasons', { reasons: reasons.map(({ key, count }) => t(key, { count })).join('; ') });
  });
  const leftOut = $derived.by(() => {
    const { repeated, not_completed } = review.view.review.summary;
    const sentences = [
      { key: 'import.review.left_out', count: repeated },
      { key: 'import.review.bank_skipped', count: not_completed },
    ].filter(({ count }) => count > 0);
    return sentences.map(({ key, count }) => t(`${key}_${pluralForm(count)}`, { count })).join(' ');
  });

  function pluralForm(count: number): string {
    const form = new Intl.PluralRules(intlLocale()).select(count);
    return form === 'one' || form === 'few' ? form : 'many';
  }
  const similarInList = $derived(!!review.similar && review.shown.some(({ id }) => id === review.similar?.source.id));
  const allSelected = $derived(review.selectable.length > 0 && review.selectable.every((row) => review.selected.has(row.id)));

  $effect(() => {
    void app.version;
    void review.loadLists();
  });

  $effect(() => {
    if (review.revealed && !review.saving) void focusRow(review.revealed.rowId);
  });

  $effect(() => {
    void review.listStarts;
    scroller?.scrollTo(0, 0);
  });

  $effect.pre(() => {
    void review.shown;
    void review.hiddenById;
    const start = review.listStarts;
    untrack(() => {
      if (start !== listStart) {
        listStart = start;
        places = null;
      } else if (!places) {
        places = visibleRows();
        void tick().then(keepPlace);
      }
    });
  });

  $effect(() => {
    if (dialog && !dialogRow) void closeDialog();
  });

  function rowId(element: Element | null | undefined): number | null {
    const id = element?.closest<HTMLElement>('[data-row]')?.dataset.row;
    return id === undefined ? null : Number(id);
  }

  function rowElement(id: number | null): HTMLElement | null {
    return id === null ? null : (scroller?.querySelector<HTMLElement>(`[data-row="${id}"]`) ?? null);
  }

  function visibleRows() {
    const rows: { id: number; top: number }[] = [];
    if (!scroller) return { focused: null, rows };
    const box = scroller.getBoundingClientRect();
    const focused = dialog?.rowId ?? (scroller.contains(document.activeElement) ? rowId(document.activeElement) : null);
    const focusedRow = rowElement(focused);
    if (focused !== null && focusedRow) rows.push({ id: focused, top: focusedRow.getBoundingClientRect().top });
    if (scroller.scrollTop === 0) return { focused, rows };
    const items = scroller.querySelectorAll('[data-row]');
    let [first, end] = [0, items.length];
    while (first < end) {
      const middle = Math.floor((first + end) / 2);
      if (items[middle].getBoundingClientRect().bottom > box.top) end = middle;
      else first = middle + 1;
    }
    for (const item of [...items].slice(first)) {
      const [id, { top }] = [rowId(item), item.getBoundingClientRect()];
      if (top >= box.bottom) break;
      if (id !== null && id !== focused) rows.push({ id, top });
    }
    return { focused, rows };
  }

  function keepPlace() {
    if (!places) return;
    const { focused, rows } = places;
    places = null;
    const kept = rows.find(({ id }) => rowElement(id));
    if (kept && scroller) scroller.scrollTop += (rowElement(kept.id)?.getBoundingClientRect().top ?? kept.top) - kept.top;
    if (focused !== null) returnToRow(focused);
  }

  function hasFocus(): boolean {
    return document.activeElement !== null && document.activeElement !== document.body;
  }

  async function closeDialog() {
    const id = dialog?.rowId;
    dialog = null;
    await tick();
    if (id !== undefined) returnToRow(id);
  }

  async function focusRow(id: number) {
    review.revealed = null;
    await tick();
    const row = rowElement(id);
    row?.scrollIntoView({ block: 'center' });
    row?.focus({ preventScroll: true });
  }

  function returnToRow(id: number) {
    if (!hasFocus()) focusDecision(id);
  }

  async function afterRuleSaved(id: number) {
    await tick();
    returnToRow(id);
  }

  function focusDecision(id: number) {
    const row = rowElement(id) ?? rowElement(review.ownerId(id));
    (row?.querySelector<HTMLElement>('[data-decision]') ?? row ?? heading)?.focus({ preventScroll: true });
    row?.scrollIntoView({ block: 'nearest' });
  }

  function onWindowKeydown(event: KeyboardEvent) {
    if (!event.altKey || event.ctrlKey || event.metaKey || event.code !== 'KeyP') return;
    if (!review.similar || transactionDialogOpen() || app.helpOpen) return;
    event.preventDefault();
    document.getElementById('import-similar-text')?.focus();
  }
</script>

<svelte:window onkeydown={onWindowKeydown} />

<div class="page review" aria-busy={review.saving}>
  <a class="back" href="/month"><Icon name="left" size={16} />{t('import.back')}</a>
  <div class="page-head">
    <h1 tabindex="-1" bind:this={heading}>{t('import.title')}</h1>
    <div class="actions">
      {#if left > 0}<span class="remaining">{t('import.review.remaining', { count: left })}</span>{/if}
      <button class="btn" type="button" onclick={oncancel}>{t('common.cancel')}</button>
      <button class="btn primary" type="button" disabled={!review.canSave} onclick={() => review.save()}>
        {#if review.saving}{t('import.review.saving')}{:else if review.pendingCalls > 0}{t('import.bank.loading')}{:else if left > 0}{t('import.review.save')}{:else if review.nothingToSave}{t('import.review.finish')}{:else if review.noRows}{t(review.newLinks === 1 ? 'import.review.save_link' : 'import.review.save_links')}{:else}{t('import.review.save')}{/if}
      </button>
    </div>
  </div>
  <p class="sr" aria-live="polite">{left > 0 ? t('import.review.left', { count: left }) : (review.noRows ? nothingText : t('import.review.all_decided'))}</p>
  <p class="sr" aria-live="polite">{similarAnnouncement}</p>

  {#if review.view.numbers.length > 0 || review.view.groups.length > 0}<BankImportNumbers {review} />{/if}

  {#if review.error}
    <div class="message">
      <p class="error" role="alert">{review.error}</p>
      {#if review.reloadFailed}<button class="btn" type="button" disabled={review.pendingCalls > 0} onclick={() => review.retryReload()}>{t('common.retry')}</button>{/if}
    </div>
  {/if}
  {#if review.listsError}
    <div class="message">
      <p class="error" role="alert">{review.listsError}</p>
      <button class="btn" type="button" onclick={() => review.loadLists()}>{t('common.retry')}</button>
    </div>
  {/if}
  {#if review.hiddenError}
    <div class="message">
      <p class="error" role="alert">{review.hiddenError}</p>
      <button class="btn" type="button" disabled={review.saving} onclick={() => review.loadHidden()}>{t('common.retry')}</button>
    </div>
  {/if}

  <section class="card rows" aria-label={t('nav.month')} inert={review.saving}>
    <div class="tools">
      <input
        class="all"
        type="checkbox"
        aria-label={t('import.review.select_all', { count: review.selectable.length })}
        title={t('import.review.select_all', { count: review.selectable.length })}
        checked={allSelected}
        indeterminate={!allSelected && review.selected.size > 0}
        disabled={review.selectable.length === 0}
        onchange={(e) => review.select(review.selectable.map((row) => row.id), e.currentTarget.checked)}
      />
      {#if review.selected.size > 0}
        <BankImportBulk {review} />
      {:else}
        <div class="filter" role="group">
          <button type="button" aria-pressed={review.filter === null} onclick={() => review.setFilter(null)}>{t('month.all')} <span class="num">{review.rows.length}</span></button>
          <button type="button" aria-pressed={review.filter === 'missing'} onclick={() => review.setFilter('missing')}>{t('import.review.needs_decision')} <span class="num">{left}</span></button>
          {#if review.duplicates.size > 0 || review.filter === 'duplicates'}
            <button type="button" aria-pressed={review.filter === 'duplicates'} onclick={() => review.setFilter('duplicates')}>{t('import.review.only_duplicates')} <span class="num">{review.duplicates.size}</span></button>
          {/if}
        </div>
        {#if review.hiddenCount > 0 || review.showHidden}
          <label class="check">
            <input type="checkbox" checked={review.showHidden} onchange={(e) => review.setShowHidden(e.currentTarget.checked)} />
            {t('import.review.show_hidden', { count: review.hiddenCount })}
          </label>
        {/if}
        <span class="end">
          {#if review.filterOutdated}<button class="link" type="button" onclick={() => review.setFilter('missing')}>{t('import.review.refresh')}</button>{/if}
          {#if leftOut}<span class="left-out muted" title={leftOut}>{leftOut}</span>{/if}
        </span>
      {/if}
    </div>
    {#if review.noRows}
      <p class="nothing">{nothingText}</p>
    {:else if review.similar && !similarInList}
      <ul class="loose"><BankImportSimilar {review} prompt={review.similar} ondone={focusDecision} onsaved={afterRuleSaved} /></ul>
    {/if}

    {#if review.listed.length === 0}
      {#if !review.noRows}<p class="empty">{t('import.review.all_decided')}</p>{/if}
    {:else}
      <div class="scroller" bind:this={scroller}>
        {#if review.hidden.length > 0}<p class="hint muted">{t('import.hidden.hint')}</p>{/if}
        <ul>
          {#each review.shown as row (row.id)}
            <BankImportRow
              {review}
              {row}
              onrefund={() => (dialog = { kind: 'refund', rowId: row.id })}
              onchoice={() => (dialog = { kind: 'choice', rowId: row.id })}
            />
            {#if review.similar && review.similar.source.id === row.id}
              <BankImportSimilar {review} prompt={review.similar} ondone={focusDecision} onsaved={afterRuleSaved} />
            {/if}
          {/each}
        </ul>
        {#if review.shown.length < review.listed.length}
          <button class="btn more" type="button" onclick={() => review.showMore()}>{t('import.review.show_more', { count: review.listed.length - review.shown.length })}</button>
        {/if}
      </div>
    {/if}
  </section>
</div>

{#if dialogRow?.kind === 'refund'}
  <BankImportRefund {review} row={dialogRow.row} onclose={closeDialog} />
{:else if dialogRow}
  <BankImportChoice {review} row={dialogRow.row} onclose={closeDialog} />
{/if}

<style>
  .review {
    flex: 1 0 auto;
    height: 0;
    min-height: 440px;
    padding: 12px clamp(16px, 2.5vw, 32px);
    gap: 12px;
  }

  .review > * {
    flex: none;
  }

  .page-head {
    flex-wrap: nowrap;
  }

  .back {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    align-self: flex-start;
    font-size: 13px;
    font-weight: 600;
    color: var(--accent-ink);
    text-decoration: none;
  }

  .back:hover {
    text-decoration: underline;
  }

  h1 {
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  h1:focus {
    outline: 0;
  }

  .actions {
    flex: none;
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .remaining {
    margin-right: 8px;
    color: var(--warn-fg);
    font-size: 13px;
    font-weight: 700;
    white-space: nowrap;
  }

  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    margin: 0;
    overflow: hidden;
    clip: rect(0 0 0 0);
  }

  .message {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }

  .message p {
    margin: 0;
    overflow-wrap: anywhere;
  }

  .review > .rows {
    flex: 1 1 0;
    min-height: 160px;
    padding: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  .rows[inert] {
    opacity: 0.6;
  }

  .tools {
    flex: none;
    display: flex;
    align-items: center;
    gap: 16px;
    height: 44px;
    padding: 0 12px 0 18px;
    border-bottom: 1px solid var(--line);
    font-size: 13px;
  }

  .all {
    flex: none;
    width: 18px;
    height: 18px;
    margin: 0;
    accent-color: var(--accent);
  }

  .filter {
    flex: none;
    display: flex;
    gap: 2px;
    padding: 2px;
    border-radius: 8px;
    background: var(--surface-2);
  }

  .filter button {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 28px;
    padding: 0 10px;
    border: 0;
    border-radius: 6px;
    background: none;
    color: var(--muted);
    font: inherit;
    white-space: nowrap;
    cursor: pointer;
  }

  .filter button[aria-pressed='true'] {
    background: var(--surface);
    color: var(--ink);
    font-weight: 600;
  }

  .filter button:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }

  .filter .num {
    font-weight: 600;
  }

  .check {
    display: flex;
    align-items: center;
    gap: 8px;
    white-space: nowrap;
  }

  .check input {
    width: 18px;
    height: 18px;
    margin: 0;
    accent-color: var(--accent);
  }

  .end {
    min-width: 0;
    margin-left: auto;
    display: flex;
    align-items: center;
    gap: 16px;
  }

  .left-out {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .link {
    padding: 0;
    border: 0;
    background: none;
    color: var(--accent-ink);
    font-size: 13px;
    white-space: nowrap;
    text-decoration: underline;
    cursor: pointer;
  }

  .empty,
  .hint {
    margin: 0;
  }

  .hint {
    padding: 8px 12px;
    border-bottom: 1px solid var(--line);
    font-size: 12px;
  }

  .nothing {
    flex: none;
    display: flex;
    align-items: center;
    min-height: 48px;
    margin: 0;
    padding: 0 12px;
    border-bottom: 1px solid var(--line);
    font-weight: 600;
  }

  .scroller {
    flex: 1 1 0;
    min-height: 0;
    overflow-x: hidden;
    overflow-y: scroll;
    scrollbar-width: thin;
    container-type: inline-size;
  }

  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .more {
    display: flex;
    margin: 12px auto;
  }
</style>
