<script lang="ts">
  import type { BankImportReview } from '$lib/bankImport.svelte';
  import { t } from '$lib/i18n/index.svelte';

  let { review }: { review: BankImportReview } = $props();

  const nothingSelected = $derived(review.selected.size === 0);
  const groups = $derived(
    [
      { label: 'month.filter_expense_categories', items: review.categories.filter((c) => c.kind === 'expense' && c.scope === 'general') },
      { label: 'month.filter_property_categories', items: review.properties.length > 0 ? review.categories.filter((c) => c.scope === 'property') : [] },
      { label: 'month.filter_income_categories', items: review.categories.filter((c) => c.kind === 'income') },
    ]
      .map(({ label, items }) => ({ label, items: items.filter((c) => !c.archived) }))
      .filter(({ items }) => items.length > 0),
  );

  function applyCategory(select: HTMLSelectElement) {
    const categoryId = Number(select.value);
    select.value = '';
    if (categoryId > 0) review.applyToSelected({ kind: 'category', categoryId, assetId: undefined });
  }

  function applyProperty(select: HTMLSelectElement) {
    const value = select.value;
    select.value = '';
    if (value !== '') review.applyToSelected({ kind: 'category', categoryId: null, assetId: value === 'none' ? null : Number(value) });
  }
</script>

<div class="bulk" role="group" aria-label={t('import.review.selected', { count: review.selected.size })}>
  <span class="num">{t('import.review.selected', { count: review.selected.size })}</span>
  <select class="input" aria-label={t('import.review.bulk_category')} disabled={nothingSelected} value="" onchange={(e) => applyCategory(e.currentTarget)}>
    <option value="">{t('tx.category')}</option>
    {#each groups as group (group.label)}
      <optgroup label={t(group.label)}>
        {#each group.items as item (item.id)}<option value={String(item.id)}>{item.name}</option>{/each}
      </optgroup>
    {/each}
  </select>
  {#if review.properties.length > 0}
    <select class="input" aria-label={t('import.review.bulk_property')} disabled={nothingSelected} value="" onchange={(e) => applyProperty(e.currentTarget)}>
      <option value="">{t('tx.asset')}</option>
      <option value="none">{t('tx.asset_none')}</option>
      {#each review.properties as asset (asset.id)}<option value={String(asset.id)}>{asset.name}</option>{/each}
    </select>
  {/if}
  <button class="btn" type="button" disabled={nothingSelected} onclick={() => review.applyToSelected({ kind: 'skip' })}>{t('month.skip')}</button>
</div>

<style>
  .bulk {
    flex: none;
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 8px;
    height: 48px;
    padding: 0 12px;
    border-bottom: 1px solid var(--line);
    font-size: 13px;
  }

  .num {
    margin-right: auto;
    white-space: nowrap;
  }

  .input,
  .btn {
    flex: none;
    height: 30px;
    font-size: 13px;
  }

  .input {
    width: auto;
    min-width: 0;
    max-width: 220px;
    padding: 0 2px 0 8px;
    text-overflow: ellipsis;
  }

  .btn {
    padding: 0 10px;
  }
</style>
