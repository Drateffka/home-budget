<script lang="ts">
  import { api, type Category } from '$lib/api';
  import { app, refresh, updateSetting } from '$lib/app.svelte';
  import { errorText, getLocale, locales, t } from '$lib/i18n/index.svelte';
  import Icon from '$lib/components/Icon.svelte';

  let categories = $state<Category[]>([]);
  let kind = $state<'expense' | 'income'>('expense');
  let newName = $state('');
  let renaming = $state<{ id: number; name: string } | null>(null);
  let error = $state('');

  $effect(() => {
    void app.version;
    api.listCategories().then((c) => (categories = c));
  });

  const activeList = $derived(categories.filter((c) => c.kind === kind && !c.archived));
  const archivedList = $derived(categories.filter((c) => c.kind === kind && c.archived));

  const modules = ['properties', 'vehicles', 'loans', 'goals'];

  async function run(action: () => Promise<unknown>) {
    error = '';
    try {
      await action();
      refresh();
    } catch (e) {
      error = errorText(e);
    }
  }

  function addCategory() {
    const name = newName.trim();
    if (!name) return;
    run(async () => {
      await api.createCategory(kind, name, kind === 'expense' ? 'operating' : null);
      newName = '';
    });
  }

  function saveRename() {
    if (!renaming) return;
    const target = categories.find((c) => c.id === renaming!.id);
    const { id, name } = renaming;
    renaming = null;
    run(() => api.updateCategory(id, name, target?.expense_class ?? null));
  }

  function merge(from: Category, intoId: string) {
    const into = categories.find((c) => c.id === Number(intoId));
    if (!into) return;
    if (confirm(t('settings.merge_confirm', { from: from.name, into: into.name }))) run(() => api.mergeCategory(from.id, into.id));
  }
</script>

<div class="page">
  <div class="page-head">
    <h1>{t('settings.title')}</h1>
  </div>

  {#if error}<p class="error" role="alert">{error}</p>{/if}

  <div class="two">
    <section class="card block">
      <h2>{t('settings.general')}</h2>
      <label class="field">{t('settings.language')}
        <select class="input" value={getLocale()} onchange={(e) => updateSetting('locale', e.currentTarget.value)}>
          {#each locales as option (option.code)}<option value={option.code}>{option.label}</option>{/each}
        </select>
      </label>
      <div class="field">{t('settings.theme')}
        <div class="segmented" role="radiogroup" aria-label={t('settings.theme')}>
          {#each ['light', 'dark', 'system'] as theme (theme)}
            <button type="button" role="radio" aria-checked={(app.settings.theme ?? 'system') === theme} onclick={() => updateSetting('theme', theme)}>{t(`theme.${theme}`)}</button>
          {/each}
        </div>
      </div>
    </section>

    <section class="card block">
      <h2>{t('settings.modules')}</h2>
      <p class="muted hint">{t('settings.modules_hint')}</p>
      {#each modules as module (module)}
        <label class="toggle">
          <span>
            <strong>{t(`module.${module}`)}</strong>
            <small class="muted">{t(`module.${module}.hint`)}{module !== 'loans' ? ` · ${t('settings.module_soon')}` : ''}</small>
          </span>
          <input type="checkbox" checked={app.settings[`module_${module}`] === '1'} onchange={(e) => updateSetting(`module_${module}`, e.currentTarget.checked ? '1' : '0')} />
        </label>
      {/each}
    </section>
  </div>

  <section class="card block">
    <div class="cat-head">
      <div class="cat-title">
        <h2>{t('settings.categories')}</h2>
        <div class="segmented" role="tablist" aria-label={t('settings.cat_kind')}>
          <button type="button" role="tab" aria-selected={kind === 'expense'} onclick={() => (kind = 'expense')}>{t('budget.expenses')}</button>
          <button type="button" role="tab" aria-selected={kind === 'income'} onclick={() => (kind = 'income')}>{t('budget.incomes')}</button>
        </div>
      </div>
      <form class="new" onsubmit={(e) => { e.preventDefault(); addCategory(); }}>
        <input class="input" bind:value={newName} placeholder={t('settings.category_name')} aria-label={t('settings.category_name')} />
        <button class="btn" type="submit"><Icon name="plus" size={16} stroke={2} />{t('settings.new_category')}</button>
      </form>
    </div>

    <div class="cats">
      {#each activeList as category (category.id)}
        <div class="cat">
          {#if renaming?.id === category.id}
            <form class="rename" onsubmit={(e) => { e.preventDefault(); saveRename(); }}>
              <input class="input" bind:value={renaming.name} aria-label={t('common.rename')} />
              <button class="btn primary" type="submit">{t('common.save')}</button>
              <button class="btn" type="button" onclick={() => (renaming = null)}>{t('common.cancel')}</button>
            </form>
          {:else}
            <span class="name">{category.name}</span>
            {#if kind === 'expense'}
              <select class="input class-select" aria-label={category.name} value={category.expense_class ?? 'operating'} onchange={(e) => run(() => api.updateCategory(category.id, category.name, e.currentTarget.value))}>
                <option value="operating">{t('settings.class_operating')}</option>
                <option value="capital">{t('settings.class_capital')}</option>
              </select>
            {/if}
            <span class="muted num usage">{t('settings.usage', { count: category.usage })}</span>
            <button class="btn icon ghost" type="button" aria-label="{t('common.rename')}: {category.name}" data-tooltip={t('common.rename')} onclick={() => (renaming = { id: category.id, name: category.name })}><Icon name="edit" size={16} /></button>
            {#if category.usage > 0}
              <select class="input merge" aria-label="{t('settings.merge')} {category.name}" value="" onchange={(e) => merge(category, e.currentTarget.value)}>
                <option value="">{t('settings.merge')}</option>
                {#each activeList.filter((c) => c.id !== category.id) as other (other.id)}<option value={other.id}>{other.name}</option>{/each}
              </select>
              <button class="btn icon ghost" type="button" aria-label="{t('common.archive')}: {category.name}" data-tooltip={t('common.archive')} onclick={() => run(() => api.setCategoryArchived(category.id, true))}><Icon name="archive" size={16} /></button>
            {:else}
              <button class="btn icon ghost" type="button" aria-label="{t('common.delete')}: {category.name}" data-tooltip={t('common.delete')} onclick={() => run(() => api.deleteCategory(category.id))}><Icon name="trash" size={16} /></button>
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
            <span class="muted num usage">{t('settings.usage', { count: category.usage })}</span>
            <button class="btn ghost" type="button" onclick={() => run(() => api.setCategoryArchived(category.id, false))}>{t('common.restore')}</button>
          </div>
        {/each}
      </div>
    {/if}
    <p class="muted hint">{t('settings.categories_hint')}</p>
  </section>

  <section class="card block">
    <h2>{t('settings.data')}</h2>
    <div class="soon-row">
      {#each ['settings.backup_now', 'settings.export', 'settings.import_excel'] as key (key)}
        <span data-tooltip={t('common.coming_soon')}><button class="btn" type="button" disabled>{t(key)}</button></span>
      {/each}
    </div>
  </section>
</div>

<style>
  .two {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 16px;
  }

  .block {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .hint {
    margin: 0;
    font-size: 13px;
    line-height: 1.5;
  }

  .toggle {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 16px;
    padding: 8px 0;
    border-top: 1px solid var(--line);
  }

  .toggle span {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .toggle input {
    width: 20px;
    height: 20px;
    accent-color: var(--accent);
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

  .cat.archived {
    opacity: 0.65;
  }

  .name {
    flex: 1;
    font-weight: 600;
  }

  .class-select {
    width: 190px;
  }

  .merge {
    width: 150px;
  }

  .usage {
    width: 70px;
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

  .soon-row {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
  }
</style>
