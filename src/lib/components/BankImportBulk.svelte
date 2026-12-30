<script lang="ts">
  import type { BankImportReview } from '$lib/bankImport.svelte';
  import { t } from '$lib/i18n/index.svelte';

  let { review }: { review: BankImportReview } = $props();

  const groups = $derived(
    [
      { label: 'month.filter_expense_categories', items: review.categories.filter((c) => c.kind === 'expense' && c.scope === 'general') },
      { label: 'month.filter_property_categories', items: review.properties.length > 0 ? review.categories.filter((c) => c.scope === 'property') : [] },
      { label: 'month.filter_vehicle_categories', items: review.vehicles.length > 0 ? review.categories.filter((c) => c.scope === 'vehicle') : [] },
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
    if (value !== '') review.applyToSelected({ kind: 'category', categoryId: null, assetId: Number(value) });
  }
</script>

<div class="bulk" role="group" aria-label={t('import.review.selected', { count: review.selected.size })}>
  <span class="num">{t('import.review.selected', { count: review.selected.size })}</span>
  <select class="input" aria-label={t('import.review.bulk_category')} value="" onchange={(e) => applyCategory(e.currentTarget)}>
    <option value="">{t('tx.category')}</option>
    {#each groups as group (group.label)}
      <optgroup label={t(group.label)}>
        {#each group.items as item (item.id)}<option value={String(item.id)}>{item.name}</option>{/each}
      </optgroup>
    {/each}
  </select>
  {#if review.assetsOn}
    <select class="input" aria-label={t(review.assetKeys.bulk)} value="" onchange={(e) => applyProperty(e.currentTarget)}>
      <option value="">{t(review.assetKeys.field)}</option>
      {#if review.properties.length > 0 && review.vehicles.length > 0}
        <optgroup label={t('tx.group_properties')}>
          {#each review.properties as asset (asset.id)}<option value={String(asset.id)}>{asset.name}</option>{/each}
        </optgroup>
        <optgroup label={t('tx.group_vehicles')}>
          {#each review.vehicles as asset (asset.id)}<option value={String(asset.id)}>{asset.name}</option>{/each}
        </optgroup>
      {:else}
        {#each [...review.properties, ...review.vehicles] as asset (asset.id)}<option value={String(asset.id)}>{asset.name}</option>{/each}
      {/if}
    </select>
  {/if}
  <button class="btn" type="button" onclick={() => review.applyToSelected({ kind: 'skip' })}>{t('month.skip')}</button>
</div>

<style>
  .bulk {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .num {
    margin-right: 8px;
    font-weight: 600;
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
