<script lang="ts">
  import { onMount } from 'svelte';
  import { api, type BankImportRow, type BankRefundOption } from '$lib/api';
  import { app } from '$lib/app.svelte';
  import { isImportExpired, type BankImportReview } from '$lib/bankImport.svelte';
  import { dateLabel, money, today } from '$lib/format';
  import { errorText, t } from '$lib/i18n/index.svelte';
  import { byId, draftOf, isPurchase, leftAfterOtherRefunds, refundPurchases, samePurchase, type RefundPurchase } from '$lib/importReview';
  import BankImportDialog from './BankImportDialog.svelte';
  import Icon from './Icon.svelte';

  let { review, row, onclose }: { review: BankImportReview; row: BankImportRow; onclose: () => void } = $props();

  type RefundLine = BankRefundOption['lines'][number];

  const limit = 50;
  const typingDelay = 200;

  let query = $state('');
  let options = $state.raw<BankRefundOption[] | null>(null);
  let error = $state('');
  let attempt = $state(0);
  let searchField = $state<HTMLInputElement>();

  const rows = $derived(byId(review.rows));
  const draft = $derived(draftOf(review.drafts, row.id));
  const chosen = $derived(draft.kind === 'refund' ? draft.purchase : null);
  const purchaseChanged = $derived(draft.kind === 'refund' && draft.purchaseChanged);
  const propertiesOn = $derived(app.settings.module_properties === '1');

  onMount(() => searchField?.focus());

  $effect(() => {
    const text = query;
    const [token, rowId] = [review.token, row.id];
    void attempt;
    void app.version;
    let current = true;
    const search = async () => {
      try {
        const found = await api.importRefundOptions(token, rowId, text, today(), limit);
        if (!current) return;
        options = found;
        error = '';
      } catch (e) {
        if (!current) return;
        if (isImportExpired(e)) {
          onclose();
          review.fail(e);
          return;
        }
        options = null;
        error = errorText(e);
      }
    };
    const timer = setTimeout(search, text ? typingDelay : 0);
    return () => {
      current = false;
      clearTimeout(timer);
    };
  });

  function descriptionOf(option: BankRefundOption): string {
    const purchase = rows.get(option.row_id ?? -1);
    return purchase ? review.description(purchase) : option.description;
  }

  function isSplit(option: BankRefundOption): boolean {
    return option.row_id === null && (option.lines.length > 1 || option.lines[0]?.amount !== option.amount);
  }

  function lineText(line: RefundLine): string {
    return line.category_name + (propertiesOn && line.asset_name ? ` (${line.asset_name})` : '');
  }

  function blockedReason(purchase: RefundPurchase): string {
    if (purchase.rowId !== null && !isPurchase(rows.get(purchase.rowId), review.drafts, review.lists)) {
      const isLinked = ['same', 'pair'].includes(draftOf(review.drafts, purchase.rowId).kind);
      return t(isLinked ? 'import.refund.linked' : 'import.refund.needs_category');
    }
    const left = leftAfterOtherRefunds(row.id, purchase, review.rows, review.drafts);
    return left < row.amount ? t('import.refund.left_too_low', { amount: money(left, row.currency) }) : '';
  }

  function choose(option: BankRefundOption, purchase: RefundPurchase) {
    review.choose(row, { kind: 'refund', purchase: { ...purchase, description: descriptionOf(option) }, purchaseChanged: false });
    onclose();
  }
</script>

{#snippet choice(option: BankRefundOption, purchase: RefundPurchase, line: RefundLine | null)}
  {@const reason = blockedReason(purchase)}
  <button class="choice" class:line={isSplit(option)} type="button" disabled={reason !== ''} aria-pressed={chosen !== null && samePurchase(chosen, purchase)} onclick={() => choose(option, purchase)}>
    {#if line && isSplit(option)}
      <span class="what">{lineText(line)}</span>
      <span class="num">{t('import.refund.left', { amount: money(line.left, option.currency) })}</span>
    {:else}
      {@render purchaseText(option)}
    {/if}
    {#if reason}<span class="reason">{reason}</span>{/if}
  </button>
{/snippet}

{#snippet purchaseText(option: BankRefundOption)}
  <span class="num">{dateLabel(option.date)}</span>
  <span class="what">
    <strong>{descriptionOf(option) || option.lines[0]?.category_name}</strong>
    <small class="muted">{option.account_name}</small>
    {#if option.suggested}<small class="suggested"><Icon name="check" size={12} stroke={2.2} />{t('import.refund.suggested')}</small>{/if}
  </span>
  <strong class="num">{money(option.amount, option.currency)}</strong>
{/snippet}

<BankImportDialog title={t('refund.title')} {row} {onclose}>
  {#if purchaseChanged}<p class="warning">{t('import.refund.purchase_changed')}</p>{/if}
  <label class="search">
    <Icon name="search" size={18} stroke={2} />
    <input type="search" bind:this={searchField} bind:value={query} placeholder={t('import.refund.search')} aria-label={t('import.refund.search')} autocomplete="off" />
  </label>
  <div class="body" data-scrolls tabindex="-1" role="group" aria-label={t('import.refund.purchases')}>
    {#if error}
      <p class="error" role="alert">{error}</p>
      <button class="btn" type="button" onclick={() => (attempt += 1)}>{t('common.retry')}</button>
    {:else if options}
      <p class="muted" aria-live="polite">
        {#if options.length === 0}{t('import.refund.none')}{:else if options.length === limit}{t('import.refund.limit', { count: limit })}{/if}
      </p>
      <ul>
        {#each options as option (`${option.transaction_id}.${option.row_id}`)}
          <li>
            {#if isSplit(option)}<div class="purchase">{@render purchaseText(option)}</div>{/if}
            {#each refundPurchases(option) as { purchase, line } (purchase.lineId)}
              {@render choice(option, purchase, line)}
            {/each}
          </li>
        {/each}
      </ul>
    {/if}
  </div>
</BankImportDialog>

<style>
  p {
    margin: 0;
  }

  p:empty {
    display: none;
  }

  .warning {
    margin: 0 24px;
    padding: 8px 12px;
    border-radius: var(--radius-s);
    background: var(--warn-bg);
    color: var(--warn-fg);
    font-size: 13px;
  }

  .search {
    flex: none;
    display: flex;
    align-items: center;
    gap: 8px;
    height: 40px;
    margin: 0 24px;
    padding: 0 12px;
    border: 1px solid var(--line);
    border-radius: var(--radius-s);
    color: var(--muted);
  }

  .search:focus-within {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }

  .search input {
    flex: 1;
    min-width: 0;
    border: 0;
    outline: 0;
    background: transparent;
    color: var(--ink);
  }

  .purchase {
    display: grid;
    grid-template-columns: 76px minmax(0, 1fr) auto;
    align-items: center;
    gap: 2px 12px;
    width: 100%;
    padding: 8px;
  }

  button.line {
    grid-template-columns: minmax(0, 1fr) auto;
    padding-left: 96px;
  }

  button.line .reason {
    grid-column: 1 / -1;
  }

  .suggested {
    display: flex;
    align-items: center;
    gap: 4px;
    color: var(--accent-ink);
    font-weight: 600;
  }
</style>
