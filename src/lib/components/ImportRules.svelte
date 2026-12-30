<script lang="ts">
  import { tick } from 'svelte';
  import { afterNavigate } from '$app/navigation';
  import { api, type Account, type Asset, type Category, type ImportRule, type ImportRuleInput } from '$lib/api';
  import { app, refresh } from '$lib/app.svelte';
  import { isActiveProperty } from '$lib/categoryRules';
  import { ask } from '$lib/confirm.svelte';
  import { errorText, t } from '$lib/i18n/index.svelte';
  import { toast } from '$lib/toast.svelte';
  import Icon from './Icon.svelte';
  import ImportBankCategories from './ImportBankCategories.svelte';
  import ImportRuleForm from './ImportRuleForm.svelte';
  import ImportRuleProposals from './ImportRuleProposals.svelte';

  let { inSection = false }: { inSection?: boolean } = $props();

  const searchFrom = 10;

  let rules = $state.raw<ImportRule[] | null>(null);
  let accounts = $state.raw<Account[]>([]);
  let categories = $state.raw<Category[]>([]);
  let assets = $state.raw<Asset[]>([]);
  let error = $state('');
  let open = $state.raw<'proposals' | 'new' | number | null>(null);
  let query = $state('');
  let request = 0;
  let heading = $state<HTMLHeadingElement>();
  let jumpPending = false;
  let addButton = $state<HTMLButtonElement>();
  let suggestButton = $state<HTMLButtonElement>();
  const editButtons: Record<number, HTMLButtonElement> = {};

  const propertiesOn = $derived(app.settings.module_properties === '1');
  const properties = $derived(propertiesOn ? assets.filter(isActiveProperty) : []);
  const shown = $derived.by(() => {
    const text = query.trim().toLowerCase();
    const names = (rule: ImportRule) => [rule.pattern, rule.account_name ?? t('import_rules.any_account'), rule.category_name, rule.asset_name ?? ''];
    return (rules ?? []).filter((rule) => rule.id === open || names(rule).some((name) => name.toLowerCase().includes(text)));
  });

  $effect(() => {
    void app.version;
    void load();
  });

  afterNavigate(async ({ to }) => {
    if (to?.url.hash === '#suggest-rules') open = 'proposals';
    if (to?.url.hash === '#import-rules') {
      jumpPending = true;
      if (rules !== null) await jumpToHeading();
    }
  });

  async function jumpToHeading() {
    jumpPending = false;
    await tick();
    requestAnimationFrame(() => {
      heading?.scrollIntoView({ block: 'start' });
      heading?.focus({ preventScroll: true });
    });
  }

  async function load() {
    const current = ++request;
    try {
      const loaded = await Promise.all([api.listImportRules(), api.listAccounts(app.month), api.listCategories(), api.listAssets(true)]);
      if (current !== request) return;
      [rules, accounts, categories, assets] = [loaded[0], loaded[1].filter((account) => !account.archived && !account.paired), loaded[2], loaded[3]];
      error = '';
      if (jumpPending) await jumpToHeading();
    } catch (e) {
      if (current === request) error = errorText(e);
    }
  }

  async function close(next?: () => HTMLElement | undefined) {
    open = null;
    await tick();
    (next?.() ?? heading)?.focus();
  }

  async function save(id: number | null, input: ImportRuleInput) {
    await (id === null ? api.createImportRules([input]) : api.updateImportRule(id, input));
    toast.success(t('import_rules.saved'));
    refresh();
    if (open === (id ?? 'new')) await close(() => (id === null ? addButton : editButtons[id]));
  }

  async function remove(rule: ImportRule) {
    const confirmed = await ask({
      title: t('import_rules.delete_title'),
      message: t('import_rules.delete_message'),
      names: { pattern: rule.pattern },
      confirmLabel: t('common.delete'),
      danger: true,
    });
    if (!confirmed) return;
    try {
      await api.deleteImportRule(rule.id);
      rules = rules?.filter(({ id }) => id !== rule.id) ?? null;
      toast.success(t('import_rules.deleted'));
      heading?.focus();
    } catch (e) {
      toast.error(errorText(e));
    }
    refresh();
  }
</script>

<div class="head">
  <h2 id="import-rules" class:visually-hidden={inSection} tabindex="-1" bind:this={heading}>{t('import_rules.title')}</h2>
  {#if open !== 'proposals'}
    <button class="btn" type="button" bind:this={suggestButton} onclick={() => (open = 'proposals')}>{t('import_rules.suggest')}</button>
    <button class="btn" type="button" bind:this={addButton} disabled={rules === null} onclick={() => (open = 'new')}><Icon name="plus" size={16} stroke={2} />{t('import_rules.add')}</button>
  {/if}
</div>
<p class="muted hint">{t('import_rules.hint')}</p>

{#if error}
  <div class="failed">
    <p class="error" role="alert">{error}</p>
    <button class="btn" type="button" onclick={load}>{t('common.retry')}</button>
  </div>
{/if}

{#if open === 'proposals'}
  <ImportRuleProposals onclose={() => close(() => suggestButton)} />
{:else if rules}
  {#if open === 'new'}
    <ImportRuleForm rule={null} {accounts} {categories} {properties} onsave={(input) => save(null, input)} oncancel={() => close(() => addButton)} />
  {/if}
  {#if rules.length === 0}
    <p class="muted hint">{t('import_rules.empty')}</p>
  {:else}
    {#if rules.length > searchFrom || query}
      <input class="input search" type="search" placeholder={t('import_rules.search')} aria-label={t('import_rules.search')} bind:value={query} />
    {/if}
    <ul aria-label={t('import_rules.title')} class:with-property={propertiesOn}>
      <li class="row names" aria-hidden="true">
        <span>{t('import_rules.pattern')}</span>
        <span>{t('tx.account')}</span>
        <span>{t('tx.category')}</span>
        {#if propertiesOn}<span>{t('tx.asset')}</span>{/if}
      </li>
      {#each shown as rule (rule.id)}
        {@const account = rule.account_name ?? t('import_rules.any_account')}
        <li class="row">
          {#if open === rule.id}
            <div class="form">
              <ImportRuleForm {rule} {accounts} {categories} {properties} onsave={(input) => save(rule.id, input)} oncancel={() => close(() => editButtons[rule.id])} />
            </div>
          {:else}
            <strong title={rule.pattern}>{rule.pattern}</strong>
            <span title={account}>{account}</span>
            <span title={rule.category_name}>{rule.category_name}</span>
            {#if propertiesOn}<span title={rule.asset_name ?? undefined}>{rule.asset_name ?? ''}</span>{/if}
            {#if rule.problem !== 'regex'}
              <button class="btn icon ghost edit" type="button" bind:this={editButtons[rule.id]} aria-label="{t('common.edit')}: {rule.pattern}" data-tooltip={t('common.edit')} onclick={() => (open = rule.id)}><Icon name="edit" size={16} /></button>
            {/if}
            <button class="btn icon ghost delete" type="button" aria-label="{t('common.delete')}: {rule.pattern}" data-tooltip={t('common.delete')} onclick={() => remove(rule)}><Icon name="trash" size={16} /></button>
            {#if rule.problem}<small><Icon name="alert" size={12} stroke={2.2} />{t(`import_rules.problem.${rule.problem}`)}</small>{/if}
          {/if}
        </li>
      {:else}
        <li class="none muted">{t('import_rules.none_found')}</li>
      {/each}
    </ul>
  {/if}
  <ImportBankCategories {categories} />
{/if}

<style>
  .head,
  .failed {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px;
  }

  h2 {
    flex: 1;
    min-width: 120px;
  }

  .hint,
  .failed p {
    margin: 0;
    font-size: 13px;
    line-height: 1.5;
  }

  .failed p {
    flex: 1;
    min-width: 0;
  }

  .search {
    max-width: 320px;
  }

  ul {
    margin: 0;
    padding: 0;
    list-style: none;
    font-size: 13px;
  }

  .row {
    display: grid;
    grid-template-columns: minmax(0, 1.4fr) minmax(0, 1fr) minmax(0, 1fr) 40px 40px;
    align-items: center;
    gap: 0 10px;
    padding: 6px 0;
    border-top: 1px solid var(--line);
  }

  .with-property .row {
    grid-template-columns: minmax(0, 1.4fr) minmax(0, 1fr) minmax(0, 1fr) minmax(0, 1fr) 40px 40px;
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

  .edit {
    grid-column: -3 / -2;
    grid-row: 1;
  }

  .delete {
    grid-column: -2 / -1;
    grid-row: 1;
  }

  .form,
  small {
    grid-column: 1 / -1;
  }

  small {
    display: flex;
    align-items: center;
    gap: 4px;
    color: var(--warn-fg);
    font-size: 12px;
  }

  .none {
    padding: 12px 0;
    border-top: 1px solid var(--line);
  }
</style>
