<script lang="ts">
  import type { BankImportRow } from '$lib/api';
  import type { BankImportReview } from '$lib/bankImport.svelte';
  import { dateLabel, dayMonthLabel, shortNumber, signedMoney } from '$lib/format';
  import { t } from '$lib/i18n/index.svelte';
  import { rowMode } from '$lib/importLinks';
  import { canSelect, draftOf, filledOf, ruleOf } from '$lib/importReview';
  import BankImportDecision from './BankImportDecision.svelte';
  import { targetName } from '$lib/transferTargets';
  import Icon from './Icon.svelte';

  let { review, row, onrefund, onchoice }: { review: BankImportReview; row: BankImportRow; onrefund: () => void; onchoice: () => void } = $props();

  let expanded = $state(false);

  const hidden = $derived(review.hiddenById.get(row.id));
  const draft = $derived(draftOf(review.drafts, row.id));
  const mode = $derived(rowMode(row, draft));
  const isMissing = $derived(review.missing.has(row.id));
  const error = $derived(review.rowError?.rowId === row.id ? review.rowError.text : review.repeated.has(row.id) ? t('error.import_transfer_twice') : '');
  const requestedAccount = $derived(review.requestedAccounts.get(row.id));
  const accountId = $derived(requestedAccount ?? row.account_id);
  const amount = $derived(signedMoney(row.amount, row.currency, 2));
  const name = $derived(`${dateLabel(row.transaction_date)}, ${row.description}, ${amount}`);
  const rule = $derived(ruleOf(draft));
  const filled = $derived(filledOf(draft));
  const status = $derived(rowStatus());
  const statusHint = $derived(rule && status?.text === 'import.row.rule' ? t('import.row.rule_used', { pattern: rule.pattern }) : undefined);
  const isReadonly = $derived(
    hidden !== undefined || mode === 'second' || mode === 'same' || (!row.allowed.includes('category') && row.problem !== 'account_required'),
  );
  const color = $derived(hidden ? null : review.colorOf(row.number_id));
  const isWaiting = $derived(row.problem === 'number_required' || row.problem === 'account_required');
  const isNeeded = $derived(isMissing && !isWaiting && hidden === undefined);
  const number = $derived(review.view.numbers.find(({ id }) => id === row.number_id));
  const source = $derived(accountId === null && number ? shortNumber(number.last_four) : accountName(accountId));
  const label = $derived(isNeeded ? `${name}, ${t('import.review.needs_decision')}` : status ? `${name}, ${t(status.text)}` : name);
  const bankRows = $derived(expanded ? [row, ...review.rows.filter(({ id }) => draft.kind === 'pair' && id === draft.otherId)] : []);

  function accountName(id: number | null): string {
    const account = review.lists.accounts.get(id ?? 0);
    return account ? targetName(account) : '';
  }

  function rowStatus(): { icon: string; text: string; tone: 'duplicate' | 'needed' | 'ready' | 'muted' } | null {
    if (hidden) return { icon: 'archive', text: `import.hidden.${hidden.reason}`, tone: 'muted' };
    if (mode === 'second') return { icon: 'duplicate', text: 'import.row.second', tone: 'muted' };
    if (draft.kind === 'same' && draft.match.automatic && mode === 'same') return { icon: 'check', text: 'import.row.linked', tone: 'ready' };
    if (mode === 'overlap' || mode === 'same') return { icon: 'duplicate', text: 'import.row.duplicate', tone: 'duplicate' };
    if (mode === 'pair') return { icon: 'transfer', text: 'import.row.paired', tone: 'ready' };
    if (mode === 'question' && row.matches.length > 0) return { icon: 'duplicate', text: 'import.row.duplicate', tone: 'duplicate' };
    if (mode === 'question') return { icon: 'transfer', text: 'import.row.possible_pair', tone: 'needed' };
    if (rule) return { icon: 'settings', text: 'import.row.rule', tone: 'ready' };
    if (filled) return { icon: filled === 'history' ? 'pending' : 'accounts', text: `import.row.${filled}`, tone: 'ready' };
    if (draft.kind === 'transfer' && draft.suggested) return { icon: 'check', text: 'import.row.suggested', tone: 'ready' };
    if ((row.overlap || row.matches.length > 0) && draft.kind !== 'skip') return { icon: 'duplicate', text: 'import.row.as_new', tone: 'muted' };
    return row.restored ? { icon: 'refresh', text: 'import.row.restored', tone: 'muted' } : null;
  }
</script>

<li
  class:needed={isNeeded}
  class:waiting={isWaiting && hidden === undefined}
  class:failed={error}
  class:hidden={hidden !== undefined}
  class:skipped={draft.kind === 'skip' && hidden === undefined}
  style:--row-bar={color === null ? null : `var(--number-${color})`}
  data-row={row.id}
  tabindex="-1"
  aria-label={label}
  aria-busy={requestedAccount !== undefined}
>
  <div class="cells">
    {#if hidden || !canSelect(row)}
      <span class="select"></span>
    {:else}
      <input class="select" type="checkbox" aria-label={t('import.row.select', { name })} checked={review.selected.has(row.id)} onchange={(e) => review.select([row.id], e.currentTarget.checked)} />
    {/if}
    <span class="num when"><span class="full">{dateLabel(row.transaction_date)}</span><span class="short">{dayMonthLabel(row.transaction_date)}</span></span>
    <div class="text">
      <input
        class="description"
        aria-label={t('import.row.description', { name })}
        title={review.description(row)}
        value={review.description(row)}
        readonly={isReadonly}
        autocomplete="off"
        oninput={(e) => (review.descriptions[row.id] = e.currentTarget.value)}
      />
      <span class="sub">
        {#if row.account_choices.length > 0 && !hidden}
          <select
            class="account"
            data-account
            aria-label={t('import.row.account', { name })}
            aria-invalid={accountId === null}
            title={accountName(accountId)}
            value={String(accountId ?? '')}
            onchange={(e) => review.changeAccount(row, Number(e.currentTarget.value))}
          >
            {#if accountId === null}<option value="" disabled>{t('import.accounts.choose')}</option>{/if}
            {#each row.account_choices as choice (choice)}<option value={String(choice)}>{accountName(choice)}</option>{/each}
          </select>
        {:else}
          <span class="source" title={source}>{source}</span>
        {/if}
        {#if status}<span class="mark {status.tone}" title={statusHint}><Icon name={status.icon} size={11} stroke={2.2} />{t(status.text)}</span>{/if}
      </span>
    </div>
    <strong class="num amount">{amount}</strong>
    <BankImportDecision {review} {row} {name} {onrefund} {onchoice} />
    <button class="btn icon ghost expand" class:expanded type="button" aria-expanded={expanded} aria-label={t('import.row.details', { name })} title={t('bank_data.title')} onclick={() => (expanded = !expanded)}>
      <Icon name="chevron-down" size={16} stroke={2} />
    </button>
  </div>
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  {#each bankRows as bankRow (bankRow.id)}
    <dl>
      {#if bankRows.length > 1}
        <dt>{t('tx.account')}</dt>
        <dd>{accountName(bankRow.account_id)}</dd>
      {/if}
      <dt>{t('bank_data.text')}</dt>
      <dd>{bankRow.title || '–'}</dd>
      <dt>{t('bank_data.counterparty')}</dt>
      <dd>{bankRow.counterparty || '–'}</dd>
      <dt>{t('bank_data.booking_date')}</dt>
      <dd class="num">{dateLabel(bankRow.booking_date)}</dd>
      {#if bankRow.bank_category}
        <dt>{t('bank_data.bank_category')}</dt>
        <dd>{bankRow.bank_category}</dd>
      {/if}
    </dl>
  {/each}
</li>

<style>
  li {
    position: relative;
    padding: 5px 8px 5px 10px;
    border-left: 4px solid var(--row-bar, transparent);
    border-bottom: 1px solid var(--line);
    font-size: 13px;
  }

  li.needed {
    background: var(--row-needed);
  }

  li.waiting,
  li.hidden {
    background: var(--row-waiting);
  }

  li.waiting .description,
  li.waiting .amount,
  li.waiting .when {
    color: var(--muted);
  }

  li:focus {
    outline: 0;
  }

  li:focus-visible {
    box-shadow: inset 0 0 0 2px var(--accent);
  }

  li.skipped .when,
  li.skipped .description,
  li.skipped .amount {
    color: var(--muted);
    text-decoration: line-through;
  }

  li.failed {
    box-shadow: inset 0 0 0 2px var(--expense);
  }

  .cells {
    display: grid;
    grid-template-columns: 18px 42px minmax(0, 1fr) 104px 236px 28px;
    grid-template-areas: 'select when text amount decision expand';
    align-items: center;
    gap: 8px;
  }

  .when .full {
    display: none;
  }

  @container (min-width: 900px) {
    .cells {
      grid-template-columns: 18px 84px minmax(0, 1fr) 128px 300px 28px;
      gap: 10px;
    }

    .when .full {
      display: inline;
    }

    .when .short {
      display: none;
    }
  }

  .select {
    grid-area: select;
    width: 18px;
    height: 18px;
    margin: 0;
    accent-color: var(--accent);
  }

  .when {
    grid-area: when;
    white-space: nowrap;
  }

  .text {
    grid-area: text;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }

  .description {
    width: 100%;
    min-width: 0;
    height: 20px;
    margin: 0 0 0 -4px;
    padding: 0 4px;
    border: 1px solid transparent;
    border-radius: 4px;
    background: transparent;
    color: var(--ink);
    font: inherit;
    font-weight: 600;
    text-overflow: ellipsis;
  }

  .description:not(:read-only):hover,
  .description:not(:read-only):focus {
    border-color: var(--line);
    background: var(--surface);
  }

  .description:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 0;
  }

  .sub {
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 6px;
    color: var(--muted);
    font-size: 11px;
    line-height: 16px;
    white-space: nowrap;
    overflow: hidden;
  }

  .source {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .account {
    min-width: 0;
    max-width: 60%;
    height: 18px;
    padding: 0 2px;
    border: 1px solid var(--line);
    border-radius: 4px;
    background: var(--surface);
    color: var(--ink);
    font: inherit;
    text-overflow: ellipsis;
  }

  .mark {
    flex: none;
    display: inline-flex;
    align-items: center;
    gap: 3px;
    font-weight: 600;
  }

  .mark::before {
    content: '·';
    margin-right: 3px;
    color: var(--muted);
  }

  .mark.duplicate {
    color: var(--duplicate-fg);
  }

  .mark.needed {
    color: var(--warn-fg);
  }

  .mark.ready {
    color: var(--accent-ink);
  }

  .amount {
    grid-area: amount;
    text-align: right;
    line-height: 1.2;
    overflow-wrap: anywhere;
  }

  .expand {
    grid-area: expand;
    width: 28px;
    height: 32px;
  }

  .expanded :global(svg) {
    transform: rotate(180deg);
  }

  li > .error {
    margin: 4px 0 0 26px;
    color: var(--warn-fg);
    font-weight: 600;
    overflow-wrap: anywhere;
  }

  dl {
    display: grid;
    grid-template-columns: 120px minmax(0, 1fr);
    gap: 4px 8px;
    margin: 6px 0 2px 26px;
  }

  dl + dl {
    padding-top: 6px;
    border-top: 1px solid var(--line);
  }

  dt {
    color: var(--muted);
  }

  dd {
    margin: 0;
    overflow-wrap: anywhere;
  }
</style>
