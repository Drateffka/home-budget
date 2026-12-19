<script lang="ts">
  import type { BankImportRow } from '$lib/api';
  import type { BankImportReview } from '$lib/bankImport.svelte';
  import { dateLabel, signedMoney } from '$lib/format';
  import { t } from '$lib/i18n/index.svelte';
  import { rowMode } from '$lib/importLinks';
  import { canSelect, draftOf, ruleOf } from '$lib/importReview';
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
  const status = $derived(rowStatus());
  const statusHint = $derived(rule && status?.text === 'import.row.rule' ? t('import.row.rule_used', { pattern: rule.pattern }) : undefined);
  const isReadonly = $derived(
    hidden !== undefined || mode === 'second' || mode === 'same' || (!row.allowed.includes('category') && row.problem !== 'account_required'),
  );
  const color = $derived(hidden ? null : review.colorOf(row.number_id));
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
    if (isMissing) return { icon: 'alert', text: 'import.review.needs_decision', tone: 'needed' };
    if (rule) return { icon: 'settings', text: 'import.row.rule', tone: 'ready' };
    if (draft.kind === 'transfer' && draft.suggested) return { icon: 'check', text: 'import.row.suggested', tone: 'ready' };
    if ((row.overlap || row.matches.length > 0) && draft.kind !== 'skip') return { icon: 'duplicate', text: 'import.row.as_new', tone: 'muted' };
    return row.restored ? { icon: 'refresh', text: 'import.row.restored', tone: 'muted' } : null;
  }
</script>

<li
  class:missing={isMissing}
  class:duplicate={status?.tone === 'duplicate'}
  class:failed={error}
  class:hidden={hidden !== undefined}
  class:skipped={draft.kind === 'skip' && hidden === undefined}
  class:numbered={color !== null}
  style:--row-bar={color === null ? null : `var(--number-${color})`}
  style:--row-tint={color === null ? null : `var(--number-${color}-tint)`}
  data-row={row.id}
  tabindex="-1"
  aria-label={name}
  aria-busy={requestedAccount !== undefined}
>
  <div class="cells">
    {#if hidden || !canSelect(row)}
      <span class="select"></span>
    {:else}
      <input class="select" type="checkbox" aria-label={t('import.row.select', { name })} checked={review.selected.has(row.id)} onchange={(e) => review.select([row.id], e.currentTarget.checked)} />
    {/if}
    <div class="when">
      <span class="num">{dateLabel(row.transaction_date)}</span>
      {#if status}<span class="status {status.tone}" role={statusHint && 'img'} aria-label={statusHint} title={statusHint}><Icon name={status.icon} size={12} stroke={2.2} />{t(status.text)}</span>{/if}
    </div>
    <input
      class="input description"
      aria-label={t('import.row.description', { name })}
      title={review.description(row)}
      value={review.description(row)}
      readonly={isReadonly}
      autocomplete="off"
      oninput={(e) => (review.descriptions[row.id] = e.currentTarget.value)}
    />
    <strong class="num amount">{amount}</strong>
    {#if row.account_choices.length > 0 && !hidden}
      <select
        class="input account"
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
      <span class="account muted" title={accountName(accountId)}>{accountName(accountId)}</span>
    {/if}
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
    </dl>
  {/each}
</li>

<style>
  li {
    position: relative;
    padding: 6px 12px 6px 14px;
    border-left: 4px solid transparent;
    border-bottom: 1px solid var(--line);
    font-size: 13px;
  }

  li.numbered {
    border-left-color: var(--row-bar);
    background: var(--row-tint);
  }

  li.missing::before,
  li.duplicate::before {
    content: '';
    position: absolute;
    top: 0;
    bottom: 0;
    left: 0;
    width: 4px;
    background: var(--state-duplicate);
  }

  li.missing::before {
    background: var(--state-missing);
  }

  li:focus {
    outline: 0;
  }

  li:focus-visible {
    box-shadow: inset 0 0 0 2px var(--accent);
  }

  li.skipped .when .num,
  li.skipped .description,
  li.skipped .amount,
  li.skipped .account {
    color: var(--muted);
    text-decoration: line-through;
  }

  li.hidden {
    background: var(--surface-2);
  }

  li.failed {
    box-shadow: inset 0 0 0 2px var(--expense);
  }

  .cells {
    display: grid;
    grid-template-columns: 18px 120px minmax(0, 1.2fr) minmax(0, 1fr) 76px 28px;
    grid-template-areas:
      'select when description description amount amount'
      'account account decision extra extra expand';
    align-items: center;
    gap: 6px 8px;
  }

  @container (min-width: 900px) {
    .cells {
      grid-template-columns: 18px 120px minmax(0, 2.2fr) minmax(0, 0.8fr) 112px minmax(0, 1.2fr) auto 28px;
      grid-template-areas: 'select when description account amount decision extra expand';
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
    min-width: 0;
    height: 32px;
    display: flex;
    flex-direction: column;
    justify-content: center;
    gap: 1px;
    line-height: 15px;
  }

  .status {
    display: flex;
    align-items: center;
    gap: 3px;
    font-size: 11px;
    font-weight: 600;
    white-space: nowrap;
  }

  .status.duplicate {
    color: var(--duplicate-fg);
  }

  .status.needed {
    color: var(--warn-fg);
  }

  .status.ready {
    color: var(--accent-ink);
  }

  .status.muted {
    color: var(--muted);
  }

  .description {
    grid-area: description;
    text-overflow: ellipsis;
  }

  .description:read-only {
    border-color: transparent;
    background: transparent;
  }

  .amount {
    grid-area: amount;
    text-align: right;
    line-height: 1.2;
    overflow-wrap: anywhere;
  }

  .account {
    grid-area: account;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .input {
    height: 32px;
    padding: 0 8px;
    font-size: 13px;
  }

  select.input {
    padding: 0 2px 0 6px;
    text-overflow: ellipsis;
  }

  .input[aria-invalid='true'] {
    border-color: var(--expense);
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
