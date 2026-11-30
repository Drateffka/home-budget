<script lang="ts">
  import { onDestroy, onMount, tick } from 'svelte';
  import { api, type Refund } from '$lib/api';
  import { app, closeRefund, forgetOpener, openPurchaseFromRefund, refresh, toastDeleted } from '$lib/app.svelte';
  import { ask } from '$lib/confirm.svelte';
  import { dateLabel, money } from '$lib/format';
  import { errorText, t } from '$lib/i18n/index.svelte';
  import Icon from './Icon.svelte';
  import RefundFrame from './RefundFrame.svelte';
  import RefundPurchase from './RefundPurchase.svelte';

  const view = app.refund!;
  const purchaseId = view.purchaseId;
  const firstId = view.kind === 'details' ? view.refundId : null;
  const fromPurchase = view.kind === 'details' && view.fromPurchase;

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
  const name = $derived(refund ? refund.description || [...new Set(refund.lines.map((l) => l.category_name).filter(Boolean))].join(', ') : '');

  async function load() {
    const request = ++latestLoad;
    const isStale = () => destroyed || request !== latestLoad;
    try {
      const found = await api.purchaseRefunds(purchaseId);
      if (isStale()) return;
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

<RefundFrame title={t('refund.details_title')} {error} onclose={close} bind:dialog>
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
    {#if refund}
      <RefundPurchase {name} date={refund.purchase_date} amount={refund.purchase_amount} refunded={refund.purchase_refunded} currency={refund.currency} />
      <div class="box lines-box">
        <h3>{t('refund.lines')}</h3>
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
    {/if}
  {/snippet}

  {#snippet right()}
    {#if refund}
      <div class="box">
        <h3>{t('refund.date')}</h3>
        <strong class="num date">{dateLabel(refund.date)}</strong>
      </div>
      <div class="box">
        <h3>{t('refund.accounts')}</h3>
        <ul class="accounts">
          {#each refund.payouts as payout (payout.account_id)}
            <li>
              <span class="what"><strong>{payout.account_name}</strong></span>
              <span class="amounts num">
                <strong>{money(payout.amount, refund.currency)}</strong>
                {#if payout.currency !== refund.currency}<small class="muted">{t('refund.received')}: {money(payout.received, payout.currency)}</small>{/if}
              </span>
            </li>
          {/each}
        </ul>
      </div>
      <p class="total"><span class="muted">{t('refund.total')}</span><strong class="num">{money(refund.amount, refund.currency)}</strong></p>
    {/if}
  {/snippet}

  {#snippet actions()}
    {#if loadFailed}<button class="btn" type="button" onclick={retry} disabled={busy}>{t('common.retry')}</button>{/if}
    <button class="btn danger" type="button" onclick={remove} disabled={busy || !refund}><Icon name="trash" size={16} />{t('refund.delete')}</button>
    <button class="btn" type="button" onclick={openPurchase} disabled={busy}>{t('refund.open_purchase')}</button>
    <button class="btn primary" type="button" onclick={close} disabled={busy}>{t('common.close')}</button>
  {/snippet}
</RefundFrame>

<style>
  h3 {
    flex: none;
    margin: 0;
    font-size: 12px;
    font-weight: 600;
    color: var(--muted);
  }

  ul {
    margin: 0;
    padding: 0;
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  li {
    flex: none;
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 12px;
    padding-bottom: 8px;
    border-bottom: 1px solid var(--line);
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

  .box {
    flex: none;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .lines-box {
    flex: 0 1 auto;
    min-height: 0;
  }

  .lines {
    min-height: 0;
    padding-right: 8px;
    overflow-y: auto;
    scrollbar-width: thin;
  }

  .what {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 1px;
    font-size: 13px;
    overflow-wrap: anywhere;
  }

  .what small,
  .amounts small {
    font-size: 12px;
  }

  .amounts {
    flex: none;
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 1px;
  }

  .date {
    font-size: 16px;
  }

  .total {
    flex: none;
    margin: 0;
    display: flex;
    justify-content: space-between;
    align-items: baseline;
  }

  .total strong {
    font-size: 24px;
  }
</style>
