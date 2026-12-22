<script lang="ts">
  import { tick } from 'svelte';
  import { api, type Category } from '$lib/api';
  import { app, refresh } from '$lib/app.svelte';
  import { errorText, t } from '$lib/i18n/index.svelte';
  import { toast } from '$lib/toast.svelte';
  import Icon from './Icon.svelte';

  let { value = $bindable(null), label }: { value?: number | null; label?: string } = $props();

  let categories = $state<Category[]>([]);
  let adding = $state(false);
  let newName = $state('');
  let saving = $state(false);
  let input: HTMLInputElement | undefined = $state();
  let plus: HTMLButtonElement | undefined = $state();
  let row: HTMLDivElement | undefined = $state();

  $effect(() => {
    void app.version;
    api.listCategories().then(
      (all) => (categories = all.filter((c) => c.scope === 'trip' && c.kind === 'expense' && (!c.archived || c.id === value))),
      () => (categories = []),
    );
  });

  async function open() {
    adding = true;
    await tick();
    input?.focus();
  }

  async function close() {
    adding = false;
    newName = '';
    await tick();
    plus?.focus();
  }

  async function add() {
    const name = newName.trim();
    if (!name || saving) return;
    saving = true;
    try {
      const id = await api.createCategory('expense', name, 'operating', 'trip');
      categories = [...categories, { id, kind: 'expense', expense_class: 'operating', name, parent_id: null, sort_order: categories.length, scope: 'trip', archived: false, fuel: false, usage: 0, plans: 0, rules: 0, bills: 0, import_rules: 0 }];
      value = id;
      adding = false;
      newName = '';
      refresh();
      await tick();
      row?.querySelector<HTMLButtonElement>('.chip[aria-pressed="true"]')?.focus();
    } catch (e) {
      toast.error(errorText(e));
    } finally {
      saving = false;
    }
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key === 'Enter') {
      event.preventDefault();
      event.stopPropagation();
      add();
    } else if (event.key === 'Escape') {
      event.preventDefault();
      event.stopPropagation();
      close();
    }
  }
</script>

<div class="chips" bind:this={row} role="group" aria-label={label ?? t('trip_categories.chips')}>
  {#each categories as category (category.id)}
    <button class="chip" type="button" aria-pressed={value === category.id} onclick={() => (value = category.id)}>{category.name}</button>
  {/each}
  {#if adding}
    <span class="new-category">
      <input class="input" bind:this={input} bind:value={newName} maxlength="60" placeholder={t('trip_categories.new')} aria-label={t('trip_categories.new')} onkeydown={onKeydown} />
      <button class="btn primary" type="button" disabled={saving || newName.trim() === ''} onclick={add}>{t('common.add')}</button>
    </span>
  {:else}
    <button class="chip plus" type="button" bind:this={plus} aria-label={t('trip_categories.new')} title={t('trip_categories.new')} onclick={open}><Icon name="plus" size={16} stroke={2} /></button>
  {/if}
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

  .plus {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    padding: 0 10px;
  }

  .new-category {
    display: inline-flex;
    gap: 6px;
    align-items: center;
  }

  .new-category .input {
    width: 150px;
    height: 32px;
  }

  .new-category .btn {
    height: 32px;
  }
</style>
