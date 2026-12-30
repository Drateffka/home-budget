<script lang="ts">
  import { onMount } from 'svelte';
  import { goto } from '$app/navigation';
  import type { BankImportMatch, BankImportRow } from '$lib/api';
  import type { BankImportReview } from '$lib/bankImport.svelte';
  import { dateLabel, signedMoney } from '$lib/format';
  import { t } from '$lib/i18n/index.svelte';
  import { hasQuestion, isAsked, matchKey, matchUsers, pairBlock } from '$lib/importLinks';
  import { byId, draftOf, openingDateHref } from '$lib/importReview';
  import { targetName } from '$lib/transferTargets';
  import BankImportDialog from './BankImportDialog.svelte';

  let { review, row, onclose }: { review: BankImportReview; row: BankImportRow; onclose: () => void } = $props();

  const pageSize = 20;

  let shownMatches = $state(pageSize);
  let shownPairs = $state(pageSize);
  let shownPossible = $state(pageSize);
  let body = $state<HTMLDivElement>();

  const rows = $derived(byId(review.rows));
  const draft = $derived(draftOf(review.drafts, row.id));
  const users = $derived(matchUsers(review.drafts));
  const answer = $derived(row.overlap?.answer ?? null);
  const firstId = $derived(answer?.answer === 'same_transaction' ? answer.row_id : null);
  const chosenMatch = $derived(draft.kind === 'same' ? matchKey(draft.match) : '');
  const chosenPair = $derived(draft.kind === 'pair' ? draft.otherId : null);
  const possible = $derived(chosenFirst(row.overlap?.rows ?? [], ({ row_id }) => row_id === firstId));
  const matches = $derived(chosenFirst(row.matches, (match) => matchKey(match) === chosenMatch));
  const pairs = $derived(chosenFirst(row.pairs, (id) => id === chosenPair));
  const somePossibleBlocked = $derived(possible.some(({ can_be_same }) => !can_be_same));
  const hasOtherChoices = $derived(hasQuestion(row) && !isAsked(row) && firstId === null && row.allowed.length > 0);
  const isSeparate = $derived(!['same', 'pair', 'skip'].includes(draft.kind) && (draft.kind !== 'category' || draft.categoryId !== null || draft.asNew === true));
  const isOverlap = $derived(row.overlap !== null && !hasOtherChoices);
  const title = $derived(isOverlap || row.matches.length > 0 ? 'import.choice.same_title' : 'import.choice.pair_title');

  onMount(() => {
    const first = body?.querySelector<HTMLElement>('[aria-pressed="true"]') ?? body?.querySelector<HTMLElement>('button:not(:disabled)');
    (first ?? body)?.focus();
  });

  function chosenFirst<T>(items: T[], isChosen: (item: T) => boolean): T[] {
    const chosen = items.find(isChosen);
    return chosen === undefined ? items : [chosen, ...items.filter((item) => item !== chosen)];
  }

  function accountName(id: number | null): string {
    const account = review.lists.accounts.get(id ?? 0);
    return account ? targetName(account) : '';
  }

  function accountNames(possibleRow: BankImportRow): string {
    const ids = possibleRow.account_choices.length > 0 ? possibleRow.account_choices : [possibleRow.account_id];
    return ids.map(accountName).filter((name) => name !== '').join(', ');
  }

  function matchAccounts(match: BankImportMatch): string {
    if (match.other_account_name === null) return match.account_name;
    const [from, to] = match.amount < 0 ? [match.account_name, match.other_account_name] : [match.other_account_name, match.account_name];
    return t('import.choice.between', { from, to });
  }

  function openedLater(match: BankImportMatch) {
    return match.blocked === 'import_transfer_before_opening' ? review.lists.accounts.get(match.other_account_id ?? 0) : undefined;
  }

  function matchReason(match: BankImportMatch): string {
    const later = openedLater(match);
    if (later) return t('import.choice.opened_later', { name: later.name, date: dateLabel(later.opening_date) });
    if (match.blocked) return t(`import.choice.${match.blocked}`);
    const user = users.get(matchKey(match));
    const other = user === undefined || user === row.id ? undefined : rows.get(user);
    return other ? t('import.choice.used', { date: dateLabel(other.transaction_date), description: review.description(other) }) : '';
  }

  function pairReason(other: BankImportRow): string {
    const block = pairBlock(row, other, review.drafts);
    return block ? t(`import.choice.${block}`) : '';
  }

  function replacedDecision(other: BankImportRow): boolean {
    const decision = draftOf(review.drafts, other.id);
    return other.id !== chosenPair && pairReason(other) === '' && (decision.kind !== 'category' || decision.categoryId !== null);
  }

  function finish(action: () => void) {
    action();
    onclose();
  }

  function keep(isChosen: boolean, action: () => void) {
    if (!isChosen) finish(action);
  }
</script>

{#snippet rowText(shown: BankImportRow, accounts: string, file: string)}
  <span class="num">{dateLabel(shown.transaction_date)}</span>
  <span class="what">
    <strong>{review.description(shown) || t('import.choice.no_description')}</strong>
    <small class="muted">{accounts}</small>
    {#if file}<small class="muted">{file}</small>{/if}
  </span>
  <strong class="num">{signedMoney(shown.amount, shown.currency, 2)}</strong>
{/snippet}

{#snippet more(left: number, onclick: () => void)}
  {#if left > 0}<button class="btn" type="button" {onclick}>{t('import.review.show_more', { count: left })}</button>{/if}
{/snippet}

<BankImportDialog title={t(title)} {row} {onclose} fit>
  <div class="body" data-scrolls tabindex="-1" role="group" aria-label={t(title)} bind:this={body}>
    <div class="current">
      <strong>{review.description(row) || t('import.choice.no_description')}</strong>
      <span class="muted">{accountNames(row)}</span>
      {#if row.overlap}<span class="muted">{t('import.choice.file', { file: row.file, line: row.line })}</span>{/if}
    </div>

    {#if row.overlap}
      <section aria-labelledby="import-choice-overlap">
        <h3 id="import-choice-overlap">{t('import.choice.overlap')}</h3>
        <p>{t('import.choice.overlap_hint')}</p>
        {#if somePossibleBlocked}<p>{t('import.choice.skip_both')}</p>{/if}
        <ul>
          {#each possible.slice(0, shownPossible) as possibleRow (possibleRow.row_id)}
            {@const other = rows.get(possibleRow.row_id)}
            <li>
              {#if possibleRow.can_be_same && other}
                <button
                  class="choice"
                  type="button"
                  aria-pressed={possibleRow.row_id === firstId}
                  onclick={() => keep(possibleRow.row_id === firstId, () => review.answerOverlap(row, { answer: 'same_transaction', row_id: possibleRow.row_id }))}
                >
                  {@render rowText(other, accountNames(other), t('import.choice.file', { file: other.file, line: other.line }))}
                </button>
              {:else}
                <div class="choice unavailable">
                  {#if other}{@render rowText(other, accountNames(other), t('import.choice.file', { file: other.file, line: other.line }))}{/if}
                  <span class="reason">{t(other ? 'import.choice.no_common_account' : 'import.choice.row_gone')}</span>
                </div>
              {/if}
            </li>
          {/each}
        </ul>
        {@render more(possible.length - shownPossible, () => (shownPossible += pageSize))}
        <div class="answers">
          <button class="btn" type="button" aria-pressed={answer?.answer === 'add_as_new'} onclick={() => finish(() => review.answerOverlap(row, { answer: 'add_as_new' }))}>
            {t('import.choice.as_new')}
          </button>
          {#if row.allowed.includes('skip')}
            <button class="btn" type="button" aria-pressed={draft.kind === 'skip'} onclick={() => finish(() => review.skipOverlap(row))}>{t('import.choice.skip_this')}</button>
          {/if}
        </div>
      </section>
    {/if}

    {#if hasOtherChoices}
      {#if row.notice}<p class="notice">{t(`import.choice.${row.notice}`)}</p>{/if}
      {#if row.matches.length > 0}
        <section aria-labelledby="import-choice-matches">
          <h3 id="import-choice-matches">{t('import.choice.matches')}</h3>
          <p>{t('import.choice.duplicate_hint')}</p>
          <ul>
            {#each matches.slice(0, shownMatches) as match (matchKey(match))}
              {@const reason = matchReason(match)}
              {@const later = openedLater(match)}
              <li>
                <button class="choice" type="button" disabled={reason !== ''} aria-pressed={matchKey(match) === chosenMatch} onclick={() => keep(matchKey(match) === chosenMatch, () => review.linkMatch(row, match))}>
                  <span class="num">{dateLabel(match.date)}</span>
                  <span class="what">
                    <strong>{match.description || t('import.choice.no_description')}</strong>
                    <small class="muted">{t(`import.choice.kind_${match.kind}`)}</small>
                    <small class="muted">{matchAccounts(match)}</small>
                    {#if match.decision === 'same_occurrence'}<small>{t('import.choice.occurrence')}</small>{/if}
                    {#if match.decision === 'convert_expense'}<small>{t('import.choice.becomes_transfer')}</small>{/if}
                    {#if match.has_bank_data}<small>{t('import.choice.has_bank_data')}</small>{/if}
                    {#if match.difference !== 0}<small>{t('import.choice.difference', { amount: signedMoney(match.difference, match.currency, 2) })}</small>{/if}
                  </span>
                  <strong class="num">{signedMoney(match.amount, match.currency, 2)}</strong>
                  {#if reason}<span class="reason">{reason}</span>{/if}
                </button>
                {#if later}<button class="btn opening" type="button" onclick={() => goto(openingDateHref(later.id, row.transaction_date))}>{t('import.numbers.change_opening')}</button>{/if}
              </li>
            {/each}
          </ul>
          {@render more(matches.length - shownMatches, () => (shownMatches += pageSize))}
        </section>
      {/if}
      {#if row.pairs.length > 0}
        <section aria-labelledby="import-choice-pairs">
          <h3 id="import-choice-pairs">{t('import.choice.pairs')}</h3>
          <ul>
            {#each pairs.slice(0, shownPairs) as id (id)}
              {@const other = rows.get(id)}
              {#if other}
                {@const reason = pairReason(other)}
                <li>
                  <button class="choice" type="button" disabled={reason !== ''} aria-pressed={id === chosenPair} onclick={() => keep(id === chosenPair, () => review.joinRows(row, other))}>
                    {@render rowText(other, accountName(other.account_id), '')}
                    {#if reason}<span class="reason">{reason}</span>{:else if replacedDecision(other)}<span class="reason">{t('import.choice.replaces')}</span>{/if}
                  </button>
                </li>
              {/if}
            {/each}
          </ul>
          {@render more(pairs.length - shownPairs, () => (shownPairs += pageSize))}
        </section>
      {/if}
      <div class="answers">
        {#if draft.kind === 'pair'}
          <button class="btn" type="button" onclick={() => finish(() => review.splitRows(row))}>{t('import.choice.split')}</button>
        {/if}
        {#if row.matches.length > 0 || draft.kind !== 'pair'}
          <button class="btn" type="button" aria-pressed={isSeparate} onclick={() => finish(() => isSeparate || review.addAsNew(row))}>
            {t(row.matches.length > 0 ? 'import.choice.as_new' : 'import.choice.other')}
          </button>
        {/if}
        {#if row.overlap === null && draft.kind !== 'pair' && row.allowed.includes('skip')}
          <button class="btn" type="button" aria-pressed={draft.kind === 'skip'} onclick={() => finish(() => review.choose(row, { kind: 'skip' }))}>{t('month.skip')}</button>
        {/if}
      </div>
    {/if}
  </div>
</BankImportDialog>

<style>
  .current {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 8px 12px;
    border-radius: var(--radius-s);
    background: var(--surface-2);
    overflow-wrap: anywhere;
  }

  section {
    margin-top: 14px;
  }

  h3 {
    margin: 0 0 4px;
    font-size: 14px;
  }

  p {
    margin: 4px 0;
    line-height: 1.5;
  }

  .notice {
    margin-top: 14px;
    padding: 8px 12px;
    border-radius: var(--radius-s);
    background: var(--warn-bg);
    color: var(--warn-fg);
  }

  div.unavailable {
    color: var(--muted);
    cursor: default;
  }

  div.unavailable:hover {
    background: none;
  }

  .answers {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: 12px;
  }

  .btn[aria-pressed='true'] {
    border-color: var(--accent);
    background: var(--accent-soft);
    color: var(--accent-ink);
  }

  .opening {
    margin: 4px 0 8px;
  }

  ul + .btn {
    margin-top: 8px;
  }
</style>
