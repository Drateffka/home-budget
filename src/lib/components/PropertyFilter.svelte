<script lang="ts">
  import { api, type Asset } from '$lib/api';
  import { app, billsFilter, rememberAssetGroups, scopeKind } from '$lib/app.svelte';
  import { errorText, t } from '$lib/i18n/index.svelte';
  import { filterInvestments, filterProperties, filterVehicles, propertyLabel } from '$lib/properties';
  import { toast } from '$lib/toast.svelte';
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
        properties = filterProperties(assets);
        rememberAssetGroups(properties, filterVehicles(assets), filterInvestments(assets));
        const kind = scopeKind(app.assetFilter);
        const known = app.assetFilter === 'any' ? properties.length > 0 : properties.some((p) => p.id === app.assetFilter);
        if ((kind === 'property' || kind === 'properties') && !known) app.assetFilter = null;
      },
      (e) => {
        if (current) toast.error(errorText(e));
      },
    );
    return () => {
      current = false;
    };
  });

  const scope = $derived(billsFilter());
  const anyProperty = $derived(enabled && scope === 'any');
  const selected = $derived(enabled ? (properties.find((p) => p.id === scope) ?? null) : null);
  const active = $derived(anyProperty || !!selected);
  const noteName = $derived(anyProperty ? t('filter.all_properties_name') : (selected?.name ?? ''));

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
        <select bind:this={select} bind:value={() => scope, (value) => (app.assetFilter = value)}>
          <option value={null}>{t('filter.any')}</option>
          <option value="any">{t('filter.all_properties')}</option>
          {#each properties as property (property.id)}
            <option value={property.id}>{propertyLabel(property)}</option>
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
