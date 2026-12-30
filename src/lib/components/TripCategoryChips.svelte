<script lang="ts">
  import { tick } from 'svelte';
  import { api, type Category } from '$lib/api';
  import { app } from '$lib/app.svelte';
  import { t } from '$lib/i18n/index.svelte';
  import NewCategory from './NewCategory.svelte';

  let { value = $bindable(null), label }: { value?: number | null; label?: string } = $props();

  let categories = $state<Category[]>([]);
  let row: HTMLDivElement | undefined = $state();

  $effect(() => {
    void app.version;
    api.listCategories().then(
      (all) => (categories = all.filter((c) => c.scope === 'trip' && c.kind === 'expense' && (!c.archived || c.id === value))),
      () => (categories = []),
    );
  });

  async function created(category: Category) {
    categories = [...categories, { ...category, sort_order: categories.length }];
    value = category.id;
    await tick();
    row?.querySelector<HTMLButtonElement>('.chip[aria-pressed="true"]')?.focus();
  }
</script>

<div class="chips" bind:this={row} role="group" aria-label={label ?? t('trip_categories.chips')}>
  {#each categories as category (category.id)}
    <button class="chip" type="button" aria-pressed={value === category.id} onclick={() => (value = category.id)}>{category.name}</button>
  {/each}
  <NewCategory kind="expense" scope="trip" oncreated={created} />
</div>

<style>
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }

  .chip {
    height: auto;
    min-height: 32px;
    padding: 1px 12px;
    line-height: 1.2;
    overflow-wrap: anywhere;
  }
</style>
