<script lang="ts">
  import { tick } from 'svelte';
  import { api, type Category } from '$lib/api';
  import { app, refresh, toastDeleted } from '$lib/app.svelte';
  import { errorText, t } from '$lib/i18n/index.svelte';
  import { toast } from '$lib/toast.svelte';
  import { ask } from '$lib/confirm.svelte';
  import HelpTip from './HelpTip.svelte';
  import Icon from './Icon.svelte';

  let { scope = 'general', headingLevel = 2, inSection = false }: { scope?: 'general' | 'property' | 'vehicle' | 'trip'; headingLevel?: 2 | 3; inSection?: boolean } = $props();

  let categories = $state<Category[]>([]);
  let kind = $state<'expense' | 'income'>('expense');
  let newName = $state('');
  let renaming = $state<{ id: number; name: string } | null>(null);
  let mergingId = $state<number | null>(null);
  const mergeButtons: Record<number, HTMLButtonElement> = {};
  const renameButtons: Record<number, HTMLButtonElement> = {};
  let heading: HTMLHeadingElement | undefined = $state();

  $effect(() => {
    void app.version;
    api.listCategories().then((c) => (categories = c));
  });

  const shownKind = $derived(scope === 'general' ? kind : 'expense');
  const inScope = $derived(categories.filter((c) => c.scope === scope && c.kind === shownKind));
  const activeList = $derived(inScope.filter((c) => !c.archived));
  const archivedList = $derived(inScope.filter((c) => c.archived));
  const group = $derived(scope === 'general' || scope === 'trip' ? undefined : categories.find((c) => c.scope === `${scope}_group`));
  const title = $derived(scope === 'general' ? t('settings.categories') : t(`${scope}_categories.title`));
  const fuelCategory = $derived(scope === 'vehicle' ? activeList.find((c) => c.fuel) : undefined);

  function chooseFuel(select: HTMLSelectElement) {
    const id = Number(select.value);
    run(() => api.setFuelCategory(id), t('settings.saved')).then((done) => {
      if (!done) select.value = String(fuelCategory?.id ?? '');
    });
  }

  async function run(action: () => Promise<unknown>, success = '') {
    try {
      await action();
      if (success) toast.success(success);
      refresh();
      return true;
    } catch (e) {
      toast.error(errorText(e));
      return false;
    }
  }

  function addCategory() {
    const name = newName.trim();
    if (!name) return;
    run(async () => {
      await api.createCategory(shownKind, name, shownKind === 'expense' ? 'operating' : null, scope);
      newName = '';
    });
  }

  async function saveRename() {
    if (!renaming) return;
    const target = categories.find((c) => c.id === renaming!.id);
    const { id, name } = renaming;
    renaming = null;
    await run(() => api.updateCategory(id, name, target?.expense_class ?? null), t('settings.saved'));
    await tick();
    renameButtons[id]?.focus();
  }

  async function cancelRename(id: number) {
    renaming = null;
    await tick();
    renameButtons[id]?.focus();
  }

  async function merge(from: Category, intoId: number) {
    const into = categories.find((c) => c.id === intoId);
    mergingId = null;
    if (!into) return;
    const confirmed = await ask({ title: t('confirm.merge_title'), message: t('confirm.merge_message'), names: { from: from.name, into: into.name }, confirmLabel: t('confirm.merge'), danger: true });
    const merged = confirmed && (await run(() => api.mergeCategory(from.id, into.id)));
    await tick();
    if (!merged) return mergeButtons[from.id]?.focus();
    const next = activeList.slice(activeList.findIndex((c) => c.id === from.id) + 1).find((c) => isUsed(c) && mergeButtons[c.id]);
    (next ? mergeButtons[next.id] : heading)?.focus();
  }

  function isUsed(category: Category) {
    return category.usage > 0 || category.plans > 0 || category.rules > 0 || category.bills > 0 || category.import_rules > 0;
  }

  async function closeMerge(id: number) {
    mergingId = null;
    await tick();
    mergeButtons[id]?.focus();
  }

  function openPicker(select: HTMLSelectElement) {
    select.focus();
    try {
      select.showPicker();
    } catch {
      return;
    }
  }

  function onEscape(event: KeyboardEvent, close: () => void) {
    if (event.key !== 'Escape') return;
    event.preventDefault();
    event.stopPropagation();
    close();
  }

  function usageLabel(category: Category) {
    let label = t('settings.usage', { count: category.usage });
    if (category.usage === 0 && category.plans > 0) label += ` · ${t('settings.usage_plan')}`;
    if (category.usage === 0 && category.rules > 0) label += ` · ${t('settings.usage_recurring')}`;
    if (category.usage === 0 && category.bills > 0) label += ` · ${t('settings.usage_bill')}`;
    if (category.usage === 0 && category.import_rules > 0) label += ` · ${t('settings.usage_import_rule')}`;
    return label;
  }
</script>

{#snippet renameForm(id: number)}
  {#if renaming}
    <form class="rename" onsubmit={(e) => { e.preventDefault(); saveRename(); }}>
      <input class="input" bind:value={renaming.name} aria-label={t('common.rename')} onkeydown={(e) => onEscape(e, () => cancelRename(id))} />
      <button class="btn primary" type="submit">{t('common.save')}</button>
      <button class="btn" type="button" onclick={() => cancelRename(id)}>{t('common.cancel')}</button>
    </form>
  {/if}
{/snippet}

<div class="editor">
  <div class="cat-head">
    <div class="cat-title">
      <span class="with-help">
        <svelte:element this={`h${headingLevel}`} id={scope === 'general' ? 'categories' : `${scope}-categories`} class={inSection ? 'visually-hidden' : undefined} tabindex="-1" bind:this={heading}>{title}</svelte:element>
        {#if scope !== 'vehicle' && scope !== 'trip' && !inSection}<HelpTip text={scope === 'property' ? t('property_categories.hint') : t('settings.categories_hint')} />{/if}
      </span>
      {#if scope === 'general'}
        <div class="segmented" role="tablist" aria-label={t('settings.cat_kind')}>
          <button type="button" role="tab" aria-selected={kind === 'expense'} onclick={() => (kind = 'expense')}>{t('budget.expenses')}</button>
          <button type="button" role="tab" aria-selected={kind === 'income'} onclick={() => (kind = 'income')}>{t('budget.incomes')}</button>
        </div>
      {/if}
    </div>
    <form class="new" onsubmit={(e) => { e.preventDefault(); addCategory(); }}>
      <input class="input" bind:value={newName} placeholder={t('settings.category_name')} aria-label={t('settings.category_name')} />
      <button class="btn" type="submit"><Icon name="plus" size={16} stroke={2} />{t('settings.new_category')}</button>
    </form>
  </div>

  {#if scope === 'vehicle'}
    <label class="fuel">
      {t('vehicle_categories.fuel')}
      <select class="input" value={fuelCategory?.id ?? ''} onchange={(e) => chooseFuel(e.currentTarget)}>
        {#if !fuelCategory}<option value="">–</option>{/if}
        {#each activeList as category (category.id)}<option value={category.id}>{category.name}</option>{/each}
      </select>
    </label>
  {/if}

  {#if group}
    <div class="cat group">
      {#if renaming?.id === group.id}
        {@render renameForm(group.id)}
      {:else}
        <span class="name">{group.name}</span>
        <span class="muted small">{t('property_categories.group_note')}</span>
        <button class="btn icon ghost" type="button" bind:this={renameButtons[group.id]} aria-label="{t('common.rename')}: {group.name}" data-tooltip={t('common.rename')} onclick={() => (renaming = { id: group.id, name: group.name })}><Icon name="edit" size={16} /></button>
      {/if}
    </div>
  {/if}

  <div class="cats">
    {#each activeList as category (category.id)}
      <div class="cat">
        {#if renaming?.id === category.id}
          {@render renameForm(category.id)}
        {:else}
          <span class="name">{category.name}{#if category.fuel}<span class="fuel-mark">{t('vehicle_categories.fuel_mark')}</span>{/if}</span>
          {#if shownKind === 'expense' && scope !== 'trip'}
            <select class="input class-select" aria-label={category.name} value={category.expense_class ?? 'operating'} onchange={(e) => run(() => api.updateCategory(category.id, category.name, e.currentTarget.value), t('settings.saved'))}>
              <option value="operating">{t('settings.class_operating')}</option>
              <option value="capital">{t('settings.class_capital')}</option>
            </select>
          {/if}
          <span class="muted num usage">{usageLabel(category)}</span>
          <button class="btn icon ghost" type="button" bind:this={renameButtons[category.id]} aria-label="{t('common.rename')}: {category.name}" data-tooltip={t('common.rename')} onclick={() => (renaming = { id: category.id, name: category.name })}><Icon name="edit" size={16} /></button>
          {#if isUsed(category)}
            {#if mergingId === category.id}
              <select
                class="input merge"
                aria-label="{t('settings.merge')}: {category.name}"
                value=""
                use:openPicker
                onchange={(e) => merge(category, Number(e.currentTarget.value))}
                onkeydown={(e) => onEscape(e, () => closeMerge(category.id))}
                onblur={() => mergingId === category.id && (mergingId = null)}
              >
                <option value="">{t('settings.merge')}</option>
                {#each activeList.filter((c) => c.id !== category.id) as other (other.id)}<option value={other.id}>{other.name}</option>{/each}
              </select>
            {:else}
              <button class="btn icon ghost" type="button" bind:this={mergeButtons[category.id]} aria-label="{t('settings.merge')}: {category.name}" aria-haspopup="listbox" data-tooltip={t('settings.merge_tooltip')} onclick={() => (mergingId = category.id)}><Icon name="merge" size={16} /></button>
            {/if}
            {#if category.fuel}
              <span class="icon-gap" aria-hidden="true"></span>
            {:else}
              <button class="btn icon ghost" type="button" aria-label="{t('common.archive')}: {category.name}" data-tooltip={t('common.archive')} onclick={() => run(() => api.setCategoryArchived(category.id, true))}><Icon name="archive" size={16} /></button>
            {/if}
          {:else if category.fuel}
            <span class="icon-gap" aria-hidden="true"></span>
          {:else}
            <button class="btn icon ghost" type="button" aria-label="{t('common.delete')}: {category.name}" data-tooltip={t('common.delete')} onclick={() => run(async () => toastDeleted(t('settings.category_deleted', { name: category.name }), await api.deleteCategory(category.id)))}><Icon name="trash" size={16} /></button>
          {/if}
        {/if}
      </div>
    {/each}
  </div>

  {#if archivedList.length > 0}
    <h3 class="label-caps">{t('settings.archived')}</h3>
    <div class="cats">
      {#each archivedList as category (category.id)}
        <div class="cat archived">
          <span class="name">{category.name}</span>
          <span class="muted num usage">{usageLabel(category)}</span>
          <button class="btn ghost" type="button" onclick={() => run(() => api.setCategoryArchived(category.id, false))}>{t('common.restore')}</button>
        </div>
      {/each}
    </div>
  {/if}
</div>

<style>
  .editor {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .cat-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 16px;
    flex-wrap: wrap;
  }

  .cat-title {
    display: flex;
    align-items: center;
    gap: 16px;
  }

  .new {
    display: flex;
    gap: 8px;
  }

  .new .input {
    width: 240px;
  }

  .cats {
    display: flex;
    flex-direction: column;
  }

  .cat {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 0;
    border-top: 1px solid var(--line);
    min-height: 52px;
  }

  .cat.group {
    border-top: 0;
  }

  .cat.archived {
    opacity: 0.65;
  }

  .name {
    flex: 1;
    font-weight: 600;
  }

  .small {
    font-size: 12px;
  }

  .fuel {
    display: flex;
    align-items: center;
    gap: 12px;
    font-size: 13px;
    font-weight: 600;
  }

  .fuel .input {
    width: 220px;
  }

  .fuel-mark {
    margin-left: 8px;
    font-size: 12px;
    font-weight: 600;
    background: var(--accent-soft);
    color: var(--accent-ink);
  }

  .icon-gap {
    width: 36px;
    flex: none;
  }

  .class-select {
    width: 190px;
  }

  .merge {
    width: 150px;
  }

  .usage {
    min-width: 70px;
    text-align: right;
    font-size: 12px;
  }

  .rename {
    flex: 1;
    display: flex;
    gap: 8px;
  }

  h3 {
    margin: 8px 0 0;
  }
</style>
