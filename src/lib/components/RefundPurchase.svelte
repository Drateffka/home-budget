<script lang="ts">
  import { dateLabel, money } from '$lib/format';
  import { t } from '$lib/i18n/index.svelte';

  let { name, date, amount, refunded, currency }: { name: string; date: string; amount: number; refunded: number; currency: string } = $props();
</script>

<div class="purchase">
  <span class="label">{t('refund.purchase')}</span>
  <strong class="name">{name}</strong>
  <span class="num">{dateLabel(date)} · {money(amount, currency)}</span>
  {#if refunded > 0}<span class="num refunded">{t('refund.done_of', { refunded: money(refunded, currency), amount: money(amount, currency) })}</span>{/if}
</div>

<style>
  .purchase {
    flex: none;
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 8px 12px;
    border-radius: var(--radius-s);
    background: var(--surface-2);
    font-size: 13px;
  }

  .label {
    font-size: 12px;
    font-weight: 600;
    color: var(--muted);
  }

  .name {
    font-size: 14px;
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    overflow: hidden;
    overflow-wrap: anywhere;
  }

  .refunded {
    color: var(--accent-ink);
    font-weight: 600;
  }
</style>
