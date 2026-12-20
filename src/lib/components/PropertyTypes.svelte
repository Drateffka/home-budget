<script lang="ts">
  import { tick } from 'svelte';
  import { api, type PropertyType } from '$lib/api';
  import { app, refresh, toastDeleted } from '$lib/app.svelte';
  import { errorText, t } from '$lib/i18n/index.svelte';
  import { toast } from '$lib/toast.svelte';
  import HelpTip from './HelpTip.svelte';
  import Icon from './Icon.svelte';

  let { headingLevel = 2, inSection = false }: { headingLevel?: 2 | 3; inSection?: boolean } = $props();

  let types = $state<PropertyType[]>([]);
  let newName = $state('');
  let renaming = $state<{ id: number; name: string } | null>(null);
  let heading: HTMLHeadingElement | undefined = $state();
  const renameButtons: Record<number, HTMLButtonElement> = {};

  $effect(() => {
    void app.version;
    api.listPropertyTypes().then((list) => (types = list));
  });

  async function run(action: () => Promise<unknown>) {
    try {
      await action();
      refresh();
      return true;
    } catch (e) {
      toast.error(errorText(e));
      return false;
    }
  }

  function add() {
    const name = newName.trim();
    if (!name) return;
    run(async () => {
      await api.createPropertyType(name);
      newName = '';
    });
  }

  async function saveRename() {
    if (!renaming) return;
    const { id, name } = renaming;
    if (await run(() => api.renamePropertyType(id, name))) {
      renaming = null;
      toast.success(t('settings.saved'));
      await tick();
      renameButtons[id]?.focus();
    }
  }

  async function cancelRename(id: number) {
    renaming = null;
    await tick();
    renameButtons[id]?.focus();
  }

  async function remove(type: PropertyType) {
    if (await run(async () => toastDeleted(t('property_types.deleted', { name: type.name }), await api.deletePropertyType(type.id)))) {
      await tick();
      heading?.focus();
    }
  }
</script>

<div class="types">
  <span class="with-help">
    <svelte:element this={`h${headingLevel}`} class={inSection ? 'visually-hidden' : undefined} tabindex="-1" bind:this={heading}>{t('property_types.title')}</svelte:element>
    {#if !inSection}<HelpTip text={t('property_types.hint')} />{/if}
  </span>
  <ul class="list" aria-label={t('property_types.title')}>
    {#each types as type (type.id)}
      <li class="row">
        {#if renaming?.id === type.id}
          <form class="rename" onsubmit={(e) => { e.preventDefault(); saveRename(); }}>
            <input class="input" bind:value={renaming.name} aria-label={t('common.rename')} maxlength="40" onkeydown={(e) => e.key === 'Escape' && (e.preventDefault(), e.stopPropagation(), cancelRename(type.id))} />
            <button class="btn primary" type="submit">{t('common.save')}</button>
            <button class="btn" type="button" onclick={() => cancelRename(type.id)}>{t('common.cancel')}</button>
          </form>
        {:else}
          <span class="name">{type.name}</span>
          <span class="muted usage num">{t('property_types.usage', { count: type.usage })}</span>
          <button class="btn icon ghost" type="button" bind:this={renameButtons[type.id]} aria-label="{t('common.rename')}: {type.name}" title={t('common.rename')} onclick={() => (renaming = { id: type.id, name: type.name })}><Icon name="edit" size={16} /></button>
          {#if type.usage === 0}
            <button class="btn icon ghost" type="button" aria-label="{t('common.delete')}: {type.name}" title={t('common.delete')} onclick={() => remove(type)}><Icon name="trash" size={16} /></button>
          {:else}
            <span class="icon-gap" aria-hidden="true"></span>
          {/if}
        {/if}
      </li>
    {/each}
  </ul>
  <form class="new" onsubmit={(e) => { e.preventDefault(); add(); }}>
    <input class="input" bind:value={newName} placeholder={t('property_types.name')} aria-label={t('property_types.name')} maxlength="40" />
    <button class="btn" type="submit"><Icon name="plus" size={16} stroke={2} />{t('property_types.add')}</button>
  </form>
</div>

<style>
  .types {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
  }

  .row {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 52px;
    padding: 6px 0;
    border-top: 1px solid var(--line);
  }

  .name {
    flex: 1;
    font-weight: 600;
  }

  .usage {
    font-size: 12px;
    text-align: right;
  }

  .icon-gap {
    width: 40px;
    flex: none;
  }

  .rename,
  .new {
    flex: 1;
    display: flex;
    gap: 8px;
  }

  .new .input {
    max-width: 260px;
  }
</style>
