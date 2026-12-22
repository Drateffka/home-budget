<script lang="ts">
  import { untrack } from 'svelte';
  import { closeOnBackdrop } from '$lib/backdrop';
  import { api, type Category, type TripCost } from '$lib/api';
  import { refresh } from '$lib/app.svelte';
  import { errorText, t } from '$lib/i18n/index.svelte';
  import { toast } from '$lib/toast.svelte';
  import Icon from './Icon.svelte';

  let { cost, onclose }: { cost: TripCost; onclose: () => void } = $props();

  const line = untrack(() => cost);
  const name = line.description || line.category_name || '';
  let categories = $state<Category[]>([]);
  let categoryId = $state<number | null>(null);
  let error = $state('');
  let saving = $state(false);
  let select: HTMLSelectElement | undefined = $state();

  $effect(() => {
    const kind = line.amount < 0 ? 'income' : 'expense';
    api.listCategories().then(
      (all) => {
        categories = all.filter((c) => c.scope === 'general' && c.kind === kind && !c.archived);
        categoryId = categories.find((c) => c.name === line.category_name)?.id ?? null;
      },
      (e) => (error = errorText(e)),
    );
    untrack(() => select?.focus());
  });

  async function save() {
    if (saving) return;
    if (categoryId === null) {
      error = t('error.category_required');
      return;
    }
    error = '';
    saving = true;
    try {
      await api.detachTripLine(line.id, categoryId);
      toast.success(t('trips.detached', { name }));
      refresh();
      onclose();
    } catch (e) {
      error = errorText(e);
    } finally {
      saving = false;
    }
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key === 'Escape') {
      event.preventDefault();
      onclose();
    }
  }
</script>

<svelte:window onkeydown={onKeydown} />

<div class="scrim" role="presentation" {...closeOnBackdrop(onclose)}>
  <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="trip-detach-title">
    <div class="head">
      <h2 id="trip-detach-title">{t('trips.detach_title', { name })}</h2>
      <button class="btn icon ghost" type="button" aria-label={t('common.close')} title="Esc" onclick={onclose}><Icon name="close" size={18} stroke={2} /></button>
    </div>
    <div class="body">
      <label class="field">
        {t('trips.detach_category')}
        <select class="input" bind:this={select} bind:value={categoryId}>
          <option value={null}>–</option>
          {#each categories as category (category.id)}<option value={category.id}>{category.name}</option>{/each}
        </select>
      </label>
      {#if error}<p class="error" role="alert">{error}</p>{/if}
    </div>
    <div class="foot" data-dialog-footer>
      <button class="btn" type="button" onclick={onclose}>{t('common.cancel')}</button>
      <button class="btn primary" type="button" onclick={save} disabled={saving}>{t('trips.detach')}</button>
    </div>
  </div>
</div>

<style>
  .scrim {
    position: fixed;
    inset: 0;
    background: var(--scrim);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 50;
    padding: 12px;
  }

  .dialog {
    width: 420px;
    max-width: 100%;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--radius);
    display: flex;
    flex-direction: column;
  }

  .head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 16px;
    padding: 8px 16px 4px 24px;
  }

  .head h2 {
    font-size: 18px;
    font-weight: 700;
    overflow-wrap: anywhere;
  }

  .body {
    padding: 4px 24px 12px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .error {
    margin: 0;
  }

  .foot {
    display: flex;
    justify-content: flex-end;
    gap: 10px;
    padding: 10px 24px;
    border-top: 1px solid var(--line);
  }
</style>
