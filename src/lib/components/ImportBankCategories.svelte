<script lang="ts">
  import { api, type BankCategoryLink, type Category } from '$lib/api';
  import { app, refresh } from '$lib/app.svelte';
  import { ask } from '$lib/confirm.svelte';
  import { errorText, t } from '$lib/i18n/index.svelte';
  import { toast } from '$lib/toast.svelte';
  import Icon from './Icon.svelte';

  let { categories }: { categories: Category[] } = $props();

  const each = 'each';

  let links = $state.raw<BankCategoryLink[]>([]);
  let error = $state('');
  let editing = $state<string | null>(null);
  let chosen = $state('');
  let request = 0;

  const choices = $derived(categories.filter((category) => category.kind === 'expense' && !category.archived && ['general', 'property', 'vehicle'].includes(category.scope)));

  $effect(() => {
    void app.version;
    void load();
  });

  function keyOf(link: BankCategoryLink): string {
    return `${link.bank}:${link.name_key}`;
  }

  async function load() {
    const current = ++request;
    try {
      const loaded = await api.listBankCategories();
      if (current !== request) return;
      links = loaded;
      error = '';
    } catch (e) {
      if (current === request) error = errorText(e);
    }
  }

  function edit(link: BankCategoryLink) {
    editing = keyOf(link);
    chosen = link.category_id === null ? each : link.usable ? String(link.category_id) : '';
  }

  async function save(link: BankCategoryLink) {
    try {
      await api.updateBankCategory(link.bank, link.name_key, chosen === each ? null : Number(chosen));
      editing = null;
      toast.success(t('bank_categories.saved'));
      refresh();
    } catch (e) {
      toast.error(errorText(e));
    }
  }

  async function remove(link: BankCategoryLink) {
    const confirmed = await ask({
      title: t('bank_categories.delete_title'),
      message: t('import_rules.delete_message'),
      names: { name: link.name },
      confirmLabel: t('common.delete'),
      danger: true,
    });
    if (!confirmed) return;
    try {
      await api.deleteBankCategory(link.bank, link.name_key);
      links = links.filter((other) => keyOf(other) !== keyOf(link));
      toast.success(t('bank_categories.deleted'));
    } catch (e) {
      toast.error(errorText(e));
    }
    refresh();
  }
</script>

{#if error}
  <div class="failed">
    <p class="error" role="alert">{error}</p>
    <button class="btn" type="button" onclick={load}>{t('common.retry')}</button>
  </div>
{/if}

{#if links.length > 0}
  <h3>{t('import.bank_categories.title')}</h3>
  <ul aria-label={t('import.bank_categories.title')}>
    <li class="row names" aria-hidden="true">
      <span>{t('bank_categories.name')}</span>
      <span>{t('tx.category')}</span>
    </li>
    {#each links as link (keyOf(link))}
      {@const target = link.category_id === null ? t('import.bank_categories.each') : (link.category_name ?? '')}
      <li class="row" class:editing={editing === keyOf(link)}>
        <strong title={link.name}>{link.name}</strong>
        {#if editing === keyOf(link)}
          <select class="input" aria-label="{t('tx.category')}: {link.name}" bind:value={chosen}>
            <option value="" disabled>{t('import.accounts.choose')}</option>
            {#each choices as option (option.id)}<option value={String(option.id)}>{option.name}</option>{/each}
            <option value={each}>{t('import.bank_categories.each')}</option>
          </select>
          <div class="actions">
            <button class="btn primary" type="button" disabled={chosen === ''} onclick={() => save(link)}>{t('common.save')}</button>
            <button class="btn" type="button" onclick={() => (editing = null)}>{t('common.cancel')}</button>
          </div>
        {:else}
          <span title={target}>{target}</span>
          <button class="btn icon ghost edit" type="button" aria-label="{t('common.edit')}: {link.name}" data-tooltip={t('common.edit')} onclick={() => edit(link)}><Icon name="edit" size={16} /></button>
          <button class="btn icon ghost delete" type="button" aria-label="{t('common.delete')}: {link.name}" data-tooltip={t('common.delete')} onclick={() => remove(link)}><Icon name="trash" size={16} /></button>
          {#if !link.usable}<small><Icon name="alert" size={12} stroke={2.2} />{t('import_rules.problem.category_archived')}</small>{/if}
        {/if}
      </li>
    {/each}
  </ul>
{/if}

<style>
  .failed {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .failed p {
    flex: 1;
    min-width: 0;
    margin: 0;
    font-size: 13px;
  }

  h3 {
    margin: 12px 0 0;
    font-size: 14px;
  }

  ul {
    margin: 0;
    padding: 0;
    list-style: none;
    font-size: 13px;
  }

  .row {
    display: grid;
    grid-template-columns: minmax(0, 1.4fr) minmax(0, 2fr) 40px 40px;
    align-items: center;
    gap: 0 10px;
    padding: 6px 0;
    border-top: 1px solid var(--line);
  }

  .names {
    border-top: 0;
    color: var(--muted);
    font-size: 12px;
    font-weight: 600;
  }

  .row > span,
  .row > strong {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .row .input {
    min-width: 0;
    height: 32px;
    font-size: 13px;
  }

  .row.editing {
    grid-template-columns: minmax(0, 1.4fr) minmax(0, 2fr) auto;
  }

  .actions {
    display: flex;
    gap: 6px;
  }

  .actions .btn {
    height: 32px;
    padding: 0 10px;
    font-size: 13px;
  }

  small {
    grid-column: 1 / -1;
    display: flex;
    align-items: center;
    gap: 4px;
    color: var(--warn-fg);
    font-size: 12px;
  }
</style>
