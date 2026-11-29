<script lang="ts">
  import { api, type Asset } from '$lib/api';
  import { app } from '$lib/app.svelte';
  import { t } from '$lib/i18n/index.svelte';
  import Icon from '$lib/components/Icon.svelte';

  let { note }: { note: string } = $props();

  let properties = $state<Asset[]>([]);

  const enabled = $derived(app.settings.module_properties === '1');

  $effect(() => {
    void app.version;
    if (!enabled) return;
    let current = true;
    api.listAssets(true).then(
      (assets) => {
        if (!current) return;
        properties = assets
          .filter((a) => ['real_estate', 'other'].includes(a.kind) && a.role !== 'vehicle')
          .sort((a, b) => Number(a.archived) - Number(b.archived) || a.name.localeCompare(b.name));
      },
      () => {
        if (current) properties = [];
      },
    );
    return () => {
      current = false;
    };
  });

  const anyProperty = $derived(enabled && app.assetFilter === 'any');
  const selected = $derived(enabled ? (properties.find((p) => p.id === app.assetFilter) ?? null) : null);
  const active = $derived(anyProperty || !!selected);
  const noteName = $derived(anyProperty ? t('filter.all_properties_name') : (selected?.name ?? ''));

  function label(property: Asset) {
    return property.archived ? t(property.disposal === 'sold' ? 'tx.asset_sold' : 'tx.asset_handed_over', { name: property.name }) : property.name;
  }

  let select = $state<HTMLSelectElement>();

  function clear() {
    app.assetFilter = null;
    select?.focus();
  }
</script>

{#if enabled && properties.length > 0}
  <div class="property-filter">
    <div class="controls">
      <label class="picker" class:active>
        <span>{t('filter.property')}</span>
        <select bind:this={select} bind:value={() => app.assetFilter, (value) => (app.assetFilter = value)}>
          <option value={null}>{t('filter.any')}</option>
          <option value="any">{t('filter.all_properties')}</option>
          {#each properties as property (property.id)}
            <option value={property.id}>{label(property)}</option>
          {/each}
        </select>
      </label>
      {#if active}
        <button class="clear" type="button" aria-label={t('filter.clear')} title={t('filter.clear')} onclick={clear}><Icon name="close" size={16} stroke={2} /></button>
      {/if}
    </div>
    <p class="note muted" aria-live="polite">{active ? t(note, { name: noteName }) : ''}</p>
  </div>
{/if}

<style>
  .property-filter {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .controls {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .picker {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 34px;
    padding: 0 6px 0 14px;
    border-radius: 999px;
    border: 1px solid var(--line);
    background: var(--surface);
    font-size: 13px;
    min-width: 0;
  }

  .picker.active {
    border-color: var(--accent);
    box-shadow: inset 0 0 0 1px var(--accent);
  }

  .picker span {
    color: var(--muted);
    white-space: nowrap;
  }

  .picker select {
    border: 0;
    background: transparent;
    color: var(--ink);
    font-weight: 600;
    max-width: 220px;
    min-width: 0;
    cursor: pointer;
  }

  .picker select option {
    background: var(--surface);
    color: var(--ink);
  }

  .clear {
    width: 34px;
    height: 34px;
    display: flex;
    align-items: center;
    justify-content: center;
    border-radius: 999px;
    border: 1px solid var(--line);
    background: var(--surface);
    color: var(--ink);
    cursor: pointer;
  }

  .clear:hover {
    background: var(--surface-2);
  }

  .note {
    margin: 0;
    max-width: 440px;
    font-size: 12px;
  }

  .note:not(:empty) {
    margin-top: 4px;
  }
</style>
