<script lang="ts">
  import { onMount, tick, untrack } from 'svelte';
  import type { Account, Asset, Category, ImportRule, ImportRuleInput } from '$lib/api';
  import { categoriesForLine, fitsLine } from '$lib/categoryRules';
  import { errorText, t } from '$lib/i18n/index.svelte';

  let {
    rule,
    accounts,
    categories,
    properties,
    onsave,
    oncancel,
  }: {
    rule: ImportRule | null;
    accounts: Account[];
    categories: Category[];
    properties: Asset[];
    onsave: (input: ImportRuleInput) => Promise<void>;
    oncancel: () => void;
  } = $props();

  const original = untrack(() => rule);

  let pattern = $state(original?.pattern ?? '');
  let account = $state(String(original?.account_id ?? ''));
  let category = $state(String(original?.category_id ?? ''));
  let property = $state(String(original?.asset_id ?? ''));
  let error = $state('');
  let saving = $state(false);
  let patternInput = $state<HTMLInputElement>();
  let categorySelect = $state<HTMLSelectElement>();

  const assetId = $derived(property === '' ? null : Number(property));
  const expenses = $derived(categoriesForLine(categories, 'expense', assetId));
  const incomes = $derived(categoriesForLine(categories, 'income', assetId));
  const groups = $derived(
    [
      { label: assetId === null ? 'month.filter_expense_categories' : 'month.filter_property_categories', items: expenses },
      { label: 'month.filter_income_categories', items: incomes },
    ].filter(({ items }) => items.length > 0),
  );
  const oldAccount = $derived(original?.account_id != null && !accounts.some(({ id }) => id === original.account_id));
  const oldProperty = $derived(original?.asset_id != null && !properties.some(({ id }) => id === original.asset_id));
  const oldCategory = $derived(original !== null && ![...expenses, ...incomes].some(({ id }) => id === original.category_id));

  onMount(() => patternInput?.focus());

  async function changeProperty() {
    error = '';
    const chosen = categories.find(({ id }) => String(id) === category);
    if (!chosen || fitsLine(chosen, chosen.kind, assetId)) return;
    category = '';
    await tick();
    categorySelect?.focus();
  }

  async function save() {
    if (saving) return;
    if (category === '') {
      error = t('error.category_required');
      categorySelect?.focus();
      return;
    }
    saving = true;
    error = '';
    try {
      await onsave({ pattern, account_id: account === '' ? null : Number(account), category_id: Number(category), asset_id: assetId });
    } catch (e) {
      error = errorText(e);
      if (String(e).startsWith('import_rule_')) patternInput?.focus();
    } finally {
      saving = false;
    }
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key !== 'Escape' || saving) return;
    event.preventDefault();
    event.stopPropagation();
    oncancel();
  }
</script>

<form aria-label={t(original ? 'common.edit' : 'import_rules.add')} aria-busy={saving} onsubmit={(e) => { e.preventDefault(); save(); }}>
  <div class="fields">
    <label class="field">
      {t('import_rules.pattern')}
      <input class="input" bind:this={patternInput} bind:value={pattern} autocomplete="off" maxlength="200" onkeydown={onKeydown} />
    </label>
    <label class="field">
      {t('tx.account')}
      <select class="input" bind:value={account} onkeydown={onKeydown}>
        <option value="">{t('import_rules.any_account')}</option>
        {#if oldAccount}<option value={String(original?.account_id)}>{t('import_rules.unavailable', { name: original?.account_name ?? '' })}</option>{/if}
        {#each accounts as item (item.id)}<option value={String(item.id)}>{item.name}</option>{/each}
      </select>
    </label>
    {#if properties.length > 0 || oldProperty}
      <label class="field">
        {t('tx.asset')}
        <select class="input" bind:value={property} onchange={changeProperty} onkeydown={onKeydown}>
          <option value="">{t('tx.asset_none')}</option>
          {#if oldProperty}<option value={String(original?.asset_id)}>{t('import_rules.unavailable', { name: original?.asset_name ?? '' })}</option>{/if}
          {#each properties as item (item.id)}<option value={String(item.id)}>{item.name}</option>{/each}
        </select>
      </label>
    {/if}
    <label class="field">
      {t('tx.category')}
      <select class="input" bind:this={categorySelect} bind:value={category} onkeydown={onKeydown}>
        <option value="">{t('import_rules.choose_category')}</option>
        {#if oldCategory}<option value={String(original?.category_id)}>{t('import_rules.unavailable', { name: original?.category_name ?? '' })}</option>{/if}
        {#each groups as group (group.label)}
          <optgroup label={t(group.label)}>
            {#each group.items as item (item.id)}<option value={String(item.id)}>{item.name}</option>{/each}
          </optgroup>
        {/each}
      </select>
    </label>
  </div>
  <div class="actions">
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    <button class="btn" type="button" onclick={() => saving || oncancel()}>{t('common.cancel')}</button>
    <button class="btn primary" type="submit" aria-disabled={saving}>{t('common.save')}</button>
  </div>
</form>

<style>
  form {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 12px;
    border-radius: var(--radius-s);
    background: var(--surface-2);
  }

  .fields {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 12px;
  }

  .actions {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 8px;
  }

  .error {
    flex: 1;
    min-width: 0;
    margin: 0;
    overflow-wrap: anywhere;
  }

  .btn {
    flex: none;
  }
</style>
