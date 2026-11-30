<script lang="ts">
  import type { Transaction } from '$lib/api';
  import { app } from '$lib/app.svelte';
  import { dateLabel, money } from '$lib/format';
  import { t } from '$lib/i18n/index.svelte';
  import ReadOnlyField from './ReadOnlyField.svelte';

  let { purchase, left, total }: { purchase: Transaction; left: number | null; total: number } = $props();

  const name = $derived(purchase.description || [...new Set(purchase.lines.map((l) => l.category_name).filter(Boolean))].join(', '));
  const onlyLine = $derived(purchase.lines.length === 1 ? purchase.lines[0] : null);
  const property = $derived(app.settings.module_properties === '1' ? onlyLine?.asset_name : null);
</script>

<ReadOnlyField label={t('refund.name')} value={name} />
<div class="pair">
  <ReadOnlyField label={t('refund.purchase_date')} value={dateLabel(purchase.date)} />
  <ReadOnlyField label={t('refund.purchase_amount')} value={money(purchase.amount, purchase.currency)} amount />
</div>
{#if onlyLine}
  <div class:pair={property}>
    <ReadOnlyField label={t('tx.category')} value={onlyLine.category_name ?? ''} />
    {#if property}<ReadOnlyField label={t('tx.asset')} value={property} />{/if}
  </div>
{/if}
<div class="pair">
  <ReadOnlyField label={t('refund.left_to_refund')} value={left === null ? '–' : money(left, purchase.currency)} amount />
  <ReadOnlyField label={t('refund.total')} value={money(total, purchase.currency)} amount />
</div>
