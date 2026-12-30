<script lang="ts">
  import { tick } from 'svelte';
  import type { BankImportMatch, BankImportRow } from '$lib/api';
  import type { BankImportReview } from '$lib/bankImport.svelte';
  import { dateLabel, shortNumber, signedMoney } from '$lib/format';
  import { t } from '$lib/i18n/index.svelte';
  import { hasQuestion, rowMode } from '$lib/importLinks';
  import { addedAsNew, assetScopeOf, categoryGroups, draftOf, missingAsset, needsOtherAmount, ruleOf, transferBlock, undecided, withCategory, withProperty, type Draft } from '$lib/importReview';
  import { amountMask } from '$lib/mask';
  import { targetName, transferGroups } from '$lib/transferTargets';
  import Icon from './Icon.svelte';

  let {
    review,
    row,
    name,
    onrefund,
    onchoice,
  }: { review: BankImportReview; row: BankImportRow; name: string; onrefund: () => void; onchoice: () => void } = $props();

  let openList = $state<'decision' | 'property' | null>(null);
  let decisionSelect = $state<HTMLSelectElement>();

  const hidden = $derived(review.hiddenById.get(row.id));
  const draft = $derived(draftOf(review.drafts, row.id));
  const mode = $derived(rowMode(row, draft));
  const isBusy = $derived(review.busyRows.has(row.id));
  const assetScope = $derived(assetScopeOf(row, draft, review.lists));
  const assetMissing = $derived(missingAsset(row, draft, review.lists) !== null);
  const assets = $derived(assetScope === 'vehicle' ? review.vehicles : review.properties);
  const assetTitle = $derived(assetMissing ? t(assetScope === 'vehicle' ? 'error.vehicle_required' : 'error.property_required') : undefined);
  const chosenAsset = $derived(draft.kind === 'category' && draft.assetId !== null ? (review.lists.properties.get(draft.assetId) ?? review.lists.vehicles.get(draft.assetId)) : undefined);
  const groups = $derived(categoryGroups(row, draft.kind === 'category' ? draft : undecided, review.lists));
  const decision = $derived(decisionValue(draft));
  const rule = $derived(ruleOf(draft));
  const otherCurrency = $derived(draft.kind === 'transfer' && needsOtherAmount(row, draft, review.lists) ? review.lists.accounts.get(draft.accountId)?.currency : undefined);
  const refundLabel = $derived(draft.kind === 'refund' ? refundText(draft) : '');
  const note = $derived(noteText());
  const waitingNumber = $derived(row.problem === 'number_required' ? (review.view.numbers.find(({ id }) => id === row.number_id) ?? null) : undefined);
  const waitsForAccount = $derived(row.problem === 'account_required' && row.account_choices.length > 0);
  const emptyChoice = $derived(t(row.overlap || row.matches.length > 0 ? 'import.row.choose_as_new' : 'import.accounts.choose'));
  const summary = $derived(mode === 'normal' ? null : linkSummary());
  const hasExtra = $derived(row.problem === 'other_currency' || assetScope !== null || (!!otherCurrency && draft.kind === 'transfer') || draft.kind === 'refund');
  const groupLabels = $derived<Record<string, string>>({
    general: row.category_kind === 'income' ? 'month.filter_income_categories' : 'month.filter_expense_categories',
    property: 'month.filter_property_categories',
    vehicle: 'month.filter_vehicle_categories',
  });

  function accountName(id: number | null): string {
    const account = review.lists.accounts.get(id ?? 0);
    return account ? targetName(account) : '';
  }

  function noteText(): string {
    if (row.problem === 'before_opening') return t('import.row.before_opening');
    if (row.problem === 'account_required') return t('import.row.no_account');
    return row.problem === 'other_currency' && row.restored ? t('import.row.other_currency_restored') : '';
  }

  function matchText(match: BankImportMatch): string {
    return `${dateLabel(match.date)} ${match.description}`;
  }

  function linkSummary(): { title: string; detail: string; side: string } {
    if (mode === 'overlap') return { title: '', detail: t('import.row.overlap'), side: '' };
    if (mode === 'second') return { title: t('import.row.second_title'), detail: t('import.row.second_detail'), side: '' };
    if (draft.kind === 'same') {
      const { match } = draft;
      const side = match.difference === 0 ? '' : t('import.choice.difference', { amount: signedMoney(match.difference, match.currency, 2) });
      return { title: t(match.automatic ? 'import.row.linked_transfer' : 'import.choice.same'), detail: matchText(match), side };
    }
    if (draft.kind === 'pair') {
      const other = review.rows.find(({ id }) => id === draft.otherId);
      const detail = other ? `${dateLabel(other.transaction_date)} ${other.description}` : '';
      return { title: transferText(other?.account_id ?? 0), detail, side: other ? signedMoney(other.amount, other.currency, 2) : '' };
    }
    if (row.matches.length === 1) return { title: '', detail: matchText(row.matches[0]), side: '' };
    if (row.matches.length > 1) return { title: '', detail: t('import.row.matches', { count: row.matches.length }), side: '' };
    const detail = row.pairs.length > 0 ? t('import.row.matches', { count: row.pairs.length }) : t(`import.row.${row.notice}`);
    return { title: '', detail, side: '' };
  }

  function decisionValue(current: Draft): string {
    if (current.kind === 'category') return current.categoryId === null ? '' : `category.${current.categoryId}`;
    return current.kind === 'transfer' ? `transfer.${current.accountId}` : current.kind;
  }

  function transferText(id: number): string {
    return t(row.amount < 0 ? 'import.row.transfer_to' : 'import.row.transfer_from', { name: accountName(id) });
  }

  function decisionText(current: Draft): string {
    if (current.kind === 'category') return review.lists.categories.get(current.categoryId ?? 0)?.name ?? emptyChoice;
    if (current.kind === 'transfer') return transferText(current.accountId);
    return t(current.kind === 'refund' ? 'refund.title' : 'month.skip');
  }

  function refundText(refund: Draft & { kind: 'refund' }): string {
    if (refund.purchase) return `${dateLabel(refund.purchase.date)} ${refund.purchase.description}`;
    return t(refund.purchaseChanged ? 'import.row.purchase_changed' : 'import.row.choose_purchase');
  }

  function chooseDecision(value: string) {
    const [kind, id] = value.split('.');
    const category = draft.kind === 'category' ? draft : hasQuestion(row) ? addedAsNew : undecided;
    if (kind === '') review.choose(row, withCategory(row, category, null, review.lists));
    else if (kind === 'category') review.choose(row, withCategory(row, category, Number(id), review.lists));
    else if (kind === 'transfer') review.choose(row, { kind, accountId: Number(id), hasAmount: false });
    else if (kind === 'refund') review.choose(row, { kind, purchase: null, purchaseChanged: false });
    else review.choose(row, { kind: 'skip' });
  }

  async function chooseProperty(value: string) {
    if (draft.kind !== 'category') return;
    const next = withProperty(row, draft, value === '' ? null : Number(value), review.lists);
    const categoryCleared = draft.categoryId !== null && next.categoryId === null;
    review.choose(row, next);
    if (!categoryCleared) return;
    await tick();
    decisionSelect?.focus();
  }

  function focusAccount(event: MouseEvent) {
    (event.currentTarget as HTMLElement).closest('[data-row]')?.querySelector<HTMLElement>('[data-account]')?.focus();
  }

  function waitingText(): string {
    return waitingNumber ? `${t('import.numbers.choose')} ${shortNumber(waitingNumber.last_four)}` : t('import.numbers.choose');
  }

  function closeList(closed: typeof openList) {
    if (openList === closed) openList = null;
  }

  function transferOption(block: ReturnType<typeof transferBlock>, account: { id: number; name: string; opening_date: string; investment_name: string | null }): string {
    if (block === 'already_included') return t('import.row.already_included', { name: targetName(account) });
    return block ? t('import.row.opens_later', { name: targetName(account), date: dateLabel(account.opening_date) }) : transferText(account.id);
  }
</script>

{#snippet tools()}
  {#if mode === 'normal' && (row.overlap || hasQuestion(row))}
    <button class="btn icon tool" type="button" aria-haspopup="dialog" aria-label={t('import.row.change', { name })} title={t('import.row.change_short')} onclick={onchoice}>
      <Icon name={row.overlap || row.matches.length > 0 ? 'duplicate' : 'transfer'} size={16} stroke={2} />
    </button>
  {/if}
  {#if row.restored}
    <button class="btn icon tool" type="button" aria-busy={isBusy} aria-label={t('import.row.hide_again', { name })} title={t('import.row.hide_again_short')} onclick={() => review.restore(row.id, false)}>
      <Icon name="archive" size={16} stroke={2} />
    </button>
  {/if}
{/snippet}

<div class="cell">
  {#if hidden}
    {#if hidden.can_restore}
      <button class="btn restore" type="button" data-decision aria-busy={isBusy} aria-label={t('import.row.restore', { name })} onclick={() => review.restore(row.id, true)}>
        {t(isBusy ? 'import.bank.loading' : 'common.restore')}
      </button>
    {:else}
      <span class="note">{t(`import.hidden.${row.problem ?? 'account_required'}`)}</span>
    {/if}
  {:else if summary}
    <button
      class="btn link"
      type="button"
      data-decision
      aria-haspopup="dialog"
      aria-busy={isBusy}
      aria-label={t('import.row.choice', { choice: [summary.title, summary.detail, summary.side].filter(Boolean).join(', '), name })}
      title={[summary.title, summary.detail].filter(Boolean).join('\n')}
      onclick={() => isBusy || onchoice()}
    >
      <span class="lines">
        {#if summary.title}<span class="line">{summary.title}</span>{/if}
        <small class:only={!summary.title}><span>{isBusy ? t('import.bank.loading') : summary.detail}</span></small>
      </span>
      {#if summary.side}<span class="num side">{summary.side}</span>{/if}
    </button>
    {@render tools()}
  {:else if waitingNumber !== undefined}
    <button class="btn waiting" type="button" data-decision onclick={() => review.requestNumber(row.number_id ?? 0)}>
      <Icon name="up" size={14} stroke={2} /><span>{waitingText()}</span>
    </button>
  {:else if waitsForAccount}
    <button class="btn waiting" type="button" data-decision onclick={focusAccount}>
      <Icon name="up" size={14} stroke={2} /><span>{t('import.numbers.choose')}</span>
    </button>
  {:else if note}
    <span class="note">{note}</span>
    {@render tools()}
  {:else}
    <select
      class="input decision"
      data-decision
      bind:this={decisionSelect}
      aria-label={t('import.row.decision', { name })}
      aria-invalid={decision === ''}
      title={rule ? `${decisionText(draft)}\n${t('import.row.rule_used', { pattern: rule.pattern })}` : decisionText(draft)}
      value={decision}
      onpointerdown={() => (openList = 'decision')}
      onfocus={() => (openList = 'decision')}
      onblur={() => closeList('decision')}
      onchange={(e) => chooseDecision(e.currentTarget.value)}
    >
      {#if openList === 'decision'}
        <option value="">{emptyChoice}</option>
        {#if row.allowed.includes('skip')}<option value="skip">{t('month.skip')}</option>{/if}
        {#if row.allowed.includes('refund')}<option value="refund">{t('refund.title')}</option>{/if}
        {#if row.allowed.includes('category')}
          {#each groups as group (group.scope)}
            <optgroup label={t(groups.length === 1 ? 'tx.category' : (groupLabels[group.scope] ?? 'tx.category'))}>
              {#each group.items as category (category.id)}
                <option value="category.{category.id}">{category.name}</option>
              {/each}
            </optgroup>
          {/each}
        {/if}
        {#if row.allowed.includes('transfer')}
          {@const targets = transferGroups(review.view.accounts)}
          <optgroup label={t('kind.transfer')}>
            {#each targets.accounts as account (account.id)}
              {@const block = transferBlock(row, account)}
              {#if block !== 'unavailable'}
                <option value="transfer.{account.id}" disabled={block !== null}>{transferOption(block, account)}</option>
              {/if}
            {/each}
          </optgroup>
          {#if targets.investments.length > 0}
            <optgroup label={t('tx.group_investments')}>
              {#each targets.investments as account (account.id)}
                {@const block = transferBlock(row, account)}
                {#if block !== 'unavailable'}
                  <option value="transfer.{account.id}" disabled={block !== null}>{transferOption(block, account)}</option>
                {/if}
              {/each}
            </optgroup>
          {/if}
        {/if}
      {:else}
        <option value={decision}>{decisionText(draft)}</option>
      {/if}
    </select>
    {#if hasExtra}
      <div class="extra">
        {#if row.problem === 'other_currency'}
          <span class="note">{t('import.row.other_currency')}</span>
        {:else if assetScope !== null && draft.kind === 'category'}
          <select
            class="input"
            aria-label={t(assetScope === 'vehicle' ? 'import.row.vehicle' : 'import.row.property', { name })}
            aria-invalid={assetMissing}
            title={assetTitle}
            value={String(draft.assetId ?? '')}
            onpointerdown={() => (openList = 'property')}
            onfocus={() => (openList = 'property')}
            onblur={() => closeList('property')}
            onchange={(e) => chooseProperty(e.currentTarget.value)}
          >
            {#if openList === 'property'}
              <option value="" disabled>{t(assetScope === 'vehicle' ? 'tx.vehicle' : 'tx.asset')}</option>
              {#each assets as asset (asset.id)}<option value={String(asset.id)}>{asset.name}</option>{/each}
            {:else if draft.assetId === null}
              <option value="">{t(assetScope === 'vehicle' ? 'tx.vehicle' : 'tx.asset')}</option>
            {:else}
              <option value={String(draft.assetId)}>{chosenAsset?.name}</option>
            {/if}
          </select>
        {:else if otherCurrency && draft.kind === 'transfer'}
          <span class="other-amount">
            <input
              class="input num"
              aria-label={t('import.row.other_amount', { account: accountName(draft.accountId), currency: otherCurrency, name })}
              aria-invalid={!draft.hasAmount}
              title={t('import.row.other_amount_hint', { account: accountName(draft.accountId) })}
              placeholder={t('tx.amount')}
              value={review.otherAmounts[row.id] ?? ''}
              use:amountMask
              inputmode="decimal"
              autocomplete="off"
              oninput={(e) => review.setOtherAmount(row, e.currentTarget.value)}
            />
            <span class="muted" aria-hidden="true">{otherCurrency}</span>
          </span>
        {:else if draft.kind === 'refund'}
          <button class="btn purchase" type="button" aria-haspopup="dialog" aria-label={t('import.row.purchase', { purchase: refundLabel, name })} title={refundLabel} onclick={onrefund}><span>{refundLabel}</span></button>
        {/if}
      </div>
    {/if}
    {@render tools()}
  {/if}
</div>

<style>
  .cell {
    grid-area: decision;
    min-width: 0;
    height: 32px;
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .decision,
  .extra {
    flex: 1 1 0;
    min-width: 0;
  }

  .extra {
    height: 32px;
    display: flex;
    align-items: center;
  }

  .note {
    flex: 1;
    min-width: 0;
    color: var(--muted);
    font-size: 12px;
    line-height: 14px;
    overflow-wrap: anywhere;
  }

  .input {
    height: 32px;
    padding: 0 8px;
    font-size: 13px;
  }

  .extra .input {
    flex: 1;
    min-width: 0;
  }

  select.input {
    padding: 0 2px 0 6px;
    text-overflow: ellipsis;
  }

  .other-amount {
    position: relative;
    display: flex;
    flex: 1;
    min-width: 0;
  }

  .other-amount .input {
    padding-right: 38px;
    text-align: right;
  }

  .other-amount span {
    position: absolute;
    right: 8px;
    top: 50%;
    transform: translateY(-50%);
    font-size: 11px;
    font-weight: 600;
  }

  .purchase,
  .link,
  .waiting {
    flex: 1;
    min-width: 0;
    height: 32px;
    padding: 0 8px;
    font-size: 13px;
  }

  .link {
    text-align: left;
  }

  .waiting {
    justify-content: flex-start;
    gap: 6px;
    border: 1px dashed var(--muted);
    background: transparent;
    color: var(--ink);
    font-weight: 600;
  }

  .waiting span,
  .purchase span {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .lines {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    line-height: 14px;
  }

  .line {
    overflow: hidden;
    font-size: 12px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .lines small {
    display: flex;
    color: var(--muted);
    font-size: 11px;
    font-weight: 500;
  }

  .lines small.only {
    color: inherit;
    font-size: 12px;
  }

  .lines small span {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .side {
    flex: none;
    max-width: 50%;
    font-size: 12px;
    line-height: 14px;
    text-align: right;
    white-space: normal;
    overflow-wrap: anywhere;
  }

  .restore {
    height: 32px;
    padding: 0 12px;
    font-size: 13px;
  }

  .tool {
    flex: none;
    width: 28px;
    height: 32px;
  }

  .btn[aria-busy='true'] {
    opacity: 0.6;
  }
</style>
