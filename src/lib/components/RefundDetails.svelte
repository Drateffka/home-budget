<script lang="ts">
  import { onDestroy, onMount, tick } from 'svelte';
  import { api, type Refund, type Transaction } from '$lib/api';
  import { app, closeRefund, forgetOpener, openPurchaseFromRefund, refresh, toastDeleted } from '$lib/app.svelte';
  import { ask } from '$lib/confirm.svelte';
  import { amountInput, dateLabel, money } from '$lib/format';
  import { errorText, t } from '$lib/i18n/index.svelte';
  import BankDataButton from './BankDataButton.svelte';
  import Icon from './Icon.svelte';
  import ReadOnlyField from './ReadOnlyField.svelte';
  import RefundFrame from './RefundFrame.svelte';
  import RefundPurchase from './RefundPurchase.svelte';

  const view = app.refund!;
  const purchaseId = view.purchaseId;
  const firstId = view.kind === 'details' ? view.refundId : null;
  const fromPurchase = view.kind === 'details' && view.fromPurchase;

  let purchase = $state<Transaction | null>(null);
  let refunds = $state<Refund[]>([]);
  let shownId = $state<number | null>(firstId);
  let error = $state('');
  let loadFailed = $state(false);
  let busy = $state(false);
  let leaving = false;
  let destroyed = false;
  let latestLoad = 0;
  let shownVersion = app.version;
  let dialog = $state<HTMLDivElement>();

  const propertiesOn = $derived(app.settings.module_properties === '1');
  const index = $derived(refunds.findIndex((r) => r.id === shownId));
  const refund = $derived(refunds[index]);
  const lineIds = $derived(refund?.lines.map((l) => l.line_id) ?? []);
  const leftToRefund = $derived(purchase?.lines.filter((l) => l.id && lineIds.includes(l.id)).reduce((sum, l) => sum + l.amount - (l.refunded ?? 0), 0) ?? 0);
  const onlyLine = $derived(refund?.lines.length === 1 ? refund.lines[0] : null);
  const lineProperty = $derived(propertiesOn ? onlyLine?.asset_name : null);
  const anyForeign = $derived(refund?.payouts.some((p) => p.currency !== refund.currency));

  async function load() {
    const request = ++latestLoad;
    const isStale = () => destroyed || request !== latestLoad;
    try {
      const [foundPurchase, found] = await Promise.all([api.getTransaction(purchaseId), api.purchaseRefunds(purchaseId)]);
      if (isStale()) return;
      purchase = foundPurchase;
      refunds = found;
      if (shownId === null) shownId = found[0]?.id ?? null;
      loadFailed = !found.some((r) => r.id === shownId);
      if (loadFailed) error = errorText('not_found');
    } catch (e) {
      if (isStale()) return;
      loadFailed = true;
      error = errorText(e);
    }
  }

  $effect(() => {
    if (app.version === shownVersion) return;
    shownVersion = app.version;
    load();
  });

  function retry() {
    error = '';
    load();
  }

  onMount(() => {
    dialog?.focus();
    load();
  });

  onDestroy(() => {
    destroyed = true;
  });

  function show(next: number) {
    if (busy || !refunds[next]) return;
    error = '';
    shownId = refunds[next].id;
  }

  function openPurchase() {
    if (busy || leaving) return;
    leaving = true;
    openPurchaseFromRefund(purchaseId);
  }

  function close() {
    if (busy || leaving) return;
    if (fromPurchase) openPurchase();
    else closeRefund();
  }

  async function remove() {
    if (busy || leaving || !refund) return;
    const id = refund.id;
    const confirmed = await ask({
      title: t('confirm.delete_refund_title'),
      message: t('confirm.delete_refund_message'),
      names: { amount: money(refund.amount, refund.currency) },
      confirmLabel: t('refund.delete'),
      danger: true,
    });
    if (!confirmed || busy || destroyed) return;
    busy = true;
    error = '';
    try {
      const token = await api.deleteRefund(id);
      if (destroyed) return;
      forgetOpener();
      closeRefund();
      refresh();
      toastDeleted(t('refund.deleted'), token);
    } catch (e) {
      if (destroyed) return;
      error = errorText(e);
      refresh();
    } finally {
      busy = false;
    }
    await tick();
    if (dialog && !dialog.contains(document.activeElement)) dialog.focus();
  }
</script>

<RefundFrame title={t('refund.details_title')} {error} loaded={!!purchase || loadFailed} onclose={close} bind:dialog>
  {#snippet tools()}
    {#if refund && refunds.length > 1}
      <div class="pager">
        <button class="btn icon ghost" type="button" aria-label={t('refund.previous')} title={t('refund.previous')} aria-disabled={index === 0} onclick={() => show(index - 1)}><Icon name="left" size={18} stroke={2} /></button>
        <span class="num" role="status">{t('refund.position', { current: index + 1, count: refunds.length })}</span>
        <button class="btn icon ghost" type="button" aria-label={t('refund.next')} title={t('refund.next')} aria-disabled={index === refunds.length - 1} onclick={() => show(index + 1)}><Icon name="right" size={18} stroke={2} /></button>
      </div>
    {/if}
  {/snippet}

  {#snippet left()}
    {#if refund && purchase}
      <RefundPurchase {purchase} left={leftToRefund} total={refund.amount} />
    {/if}
  {/snippet}

  {#snippet right()}
    {#if refund && purchase}
      {#if !onlyLine}
        <div class="lines-box">
          <h3>{t('refund.refunded_categories')}</h3>
          <ul class="lines">
            {#each refund.lines as line (line.line_id)}
              <li>
                <span class="what">
                  <strong>{line.category_name ?? ''}</strong>
                  {#if propertiesOn && line.asset_name}<small class="muted">{line.asset_name}</small>{/if}
                </span>
                <strong class="num">{money(line.amount, refund.currency)}</strong>
              </li>
            {/each}
          </ul>
        </div>
      {:else if purchase.lines.length > 1}
        <div class:pair={lineProperty}>
          <ReadOnlyField label={t('refund.refunded_category')} value={onlyLine.category_name ?? ''} />
          {#if lineProperty}<ReadOnlyField label={t('tx.asset')} value={lineProperty} />{/if}
        </div>
      {/if}
      <ReadOnlyField label={t('refund.date')} value={dateLabel(refund.date)} />
      <div class="payouts" class:foreign={anyForeign}>
        <div class="payout-row payout-heads muted" aria-hidden="true">
          <span>{t('tx.account')}</span>
          <span>{t('refund.amount_in', { currency: refund.currency })}</span>
          {#if anyForeign}<span>{t('refund.received')}</span>{/if}
        </div>
        {#each refund.payouts as payout, i (payout.account_id)}
          <div class="payout-row">
            <ReadOnlyField label={t('refund.account', { n: i + 1 })} value={payout.account_name} labelHidden />
            <ReadOnlyField label={t('refund.account_amount', { n: i + 1 })} value={amountInput(payout.amount)} labelHidden amount />
            {#if payout.currency !== refund.currency}
              <ReadOnlyField label={t('refund.account_received', { n: i + 1, currency: payout.currency })} value={money(payout.received, payout.currency)} labelHidden amount />
            {/if}
          </div>
        {/each}
      </div>
    {/if}
  {/snippet}

  {#snippet actions()}
    {#if refund}<BankDataButton load={api.refundBankData} id={refund.id} />{/if}
    {#if loadFailed}<button class="btn" type="button" onclick={retry} disabled={busy}>{t('common.retry')}</button>{/if}
    <button class="btn danger" type="button" onclick={remove} disabled={busy || !refund}><Icon name="trash" size={16} />{t('refund.delete')}</button>
    <button class="btn" type="button" onclick={openPurchase} disabled={busy}>{t('refund.open_purchase')}</button>
    <button class="btn primary" type="button" onclick={close} disabled={busy}>{t('common.close')}</button>
  {/snippet}
</RefundFrame>

<style>
  ul {
    min-height: 0;
    margin: 0;
    padding: 0 8px 0 0;
    overflow-y: auto;
    scrollbar-width: thin;
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  li {
    flex: none;
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 12px;
    padding-bottom: 6px;
    border-bottom: 1px solid var(--line);
    font-size: 13px;
  }

  li > strong {
    flex: none;
  }

  .pager {
    flex: none;
    display: flex;
    align-items: center;
    gap: 4px;
    font-size: 13px;
    font-weight: 600;
  }

  .pager .btn {
    width: 32px;
    height: 32px;
  }

  .pager .btn[aria-disabled='true'] {
    opacity: 0.4;
    cursor: default;
  }

  .lines-box {
    flex: 0 1 auto;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .lines-box h3 {
    flex: none;
    margin: 0;
    font-size: 12px;
    font-weight: 600;
    color: var(--muted);
  }

  .payout-row {
    grid-template-columns: minmax(0, 1fr) 108px;
  }

  .foreign .payout-row {
    grid-template-columns: minmax(0, 1fr) 108px 148px;
  }

  .what {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 1px;
    overflow-wrap: anywhere;
  }

  .what small {
    font-size: 12px;
  }
</style>
