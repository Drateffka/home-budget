<script lang="ts">
  import { tick } from 'svelte';
  import { api, type Category, type RecurringRule } from '$lib/api';
  import { app, openRuleEdit, refresh, toastDeleted } from '$lib/app.svelte';
  import { billNames, money, today } from '$lib/format';
  import { errorText, t } from '$lib/i18n/index.svelte';
  import Icon from '$lib/components/Icon.svelte';
  import PropertyTypes from '$lib/components/PropertyTypes.svelte';
  import { toast } from '$lib/toast.svelte';
  import { ask } from '$lib/confirm.svelte';

  let categories = $state<Category[]>([]);
  let kind = $state<'expense' | 'income'>('expense');
  let newName = $state('');
  let renaming = $state<{ id: number; name: string } | null>(null);
  let mergingId = $state<number | null>(null);
  const mergeButtons: Record<number, HTMLButtonElement> = {};
  let categoriesHeading: HTMLHeadingElement | undefined = $state();

  let recurring = $state<RecurringRule[]>([]);
  let recurringError = $state('');

  $effect(() => {
    void app.version;
    api.listCategories().then((c) => (categories = c));
    api.listRecurring().then(
      (r) => {
        recurring = r;
        recurringError = '';
      },
      (e) => (recurringError = errorText(e)),
    );
  });

  function repeatLabel(rule: RecurringRule): string {
    const key = `repeat.${rule.frequency}.${rule.interval}`;
    const label = t(key);
    return label === key ? `${rule.interval} × ${t(`repeat.${rule.frequency}.1`)}` : label;
  }

  const activeList = $derived(categories.filter((c) => c.kind === kind && !c.archived));
  const archivedList = $derived(categories.filter((c) => c.kind === kind && c.archived));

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

  function setAutoConfirm(rule: RecurringRule, autoConfirm: boolean) {
    run(async () => {
      const caught = await api.updateRecurring(rule.id, autoConfirm, rule.end_date, today());
      if (caught.created > 0) toast.success(t('recurring.earlier_added', { count: caught.created }));
    });
  }

  let ruleOpener: HTMLElement | null = null;
  let recurringHeading: HTMLHeadingElement | undefined = $state();

  function ruleName(rule: RecurringRule) {
    return rule.description || rule.category_name || t(`kind.${rule.kind}`);
  }

  function editRule(rule: RecurringRule, opener: HTMLElement) {
    ruleOpener = opener;
    openRuleEdit(rule);
  }

  $effect(() => {
    if (app.quickAdd.open || !ruleOpener) return;
    const opener = ruleOpener;
    ruleOpener = null;
    tick().then(() => (opener.isConnected ? opener : recurringHeading)?.focus());
  });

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
    run(() => api.updateCategory(id, name, target?.expense_class ?? null), t('settings.saved'));
  }

  async function merge(from: Category, intoId: number) {
    const into = categories.find((c) => c.id === intoId);
    mergingId = null;
    if (!into) return;
    const confirmed = await ask({ title: t('confirm.merge_title'), message: t('settings.merge_confirm', { from: from.name, into: into.name }), confirmLabel: t('confirm.merge'), danger: true });
    const merged = confirmed && (await run(() => api.mergeCategory(from.id, into.id)));
    await tick();
    if (!merged) return mergeButtons[from.id]?.focus();
    const next = activeList.slice(activeList.findIndex((c) => c.id === from.id) + 1).find((c) => isUsed(c) && mergeButtons[c.id]);
    (next ? mergeButtons[next.id] : categoriesHeading)?.focus();
  }

  function isUsed(category: Category) {
    return category.usage > 0 || category.plans > 0 || category.rules > 0 || category.bills > 0;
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

  async function deleteRule(rule: RecurringRule) {
    const confirmed = await ask({ title: t('confirm.delete_recurring_title'), message: t('confirm.delete_recurring_message'), confirmLabel: t('common.delete'), danger: true });
    if (confirmed) run(() => api.deleteRecurring(rule.id));
  }

  function usageLabel(category: Category) {
    let label = t('settings.usage', { count: category.usage });
    if (category.usage === 0 && category.plans > 0) label += ` · ${t('settings.usage_plan')}`;
    if (category.usage === 0 && category.rules > 0) label += ` · ${t('settings.usage_recurring')}`;
    if (category.usage === 0 && category.bills > 0) label += ` · ${t('settings.usage_bill')}`;
    return label;
  }
</script>

<section class="card block">
  <div class="cat-head">
    <div class="cat-title">
      <h2 tabindex="-1" bind:this={categoriesHeading}>{t('settings.categories')}</h2>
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
            <select class="input class-select" aria-label={category.name} value={category.expense_class ?? 'operating'} onchange={(e) => run(() => api.updateCategory(category.id, category.name, e.currentTarget.value), t('settings.saved'))}>
              <option value="operating">{t('settings.class_operating')}</option>
              <option value="capital">{t('settings.class_capital')}</option>
            </select>
          {/if}
          <span class="muted num usage">{usageLabel(category)}</span>
          <button class="btn icon ghost" type="button" aria-label="{t('common.rename')}: {category.name}" data-tooltip={t('common.rename')} onclick={() => (renaming = { id: category.id, name: category.name })}><Icon name="edit" size={16} /></button>
          {#if isUsed(category)}
            {#if mergingId === category.id}
              <select
                class="input merge"
                aria-label="{t('settings.merge')}: {category.name}"
                value=""
                use:openPicker
                onchange={(e) => merge(category, Number(e.currentTarget.value))}
                onkeydown={(e) => e.key === 'Escape' && (e.preventDefault(), closeMerge(category.id))}
                onblur={() => mergingId === category.id && (mergingId = null)}
              >
                <option value="">{t('settings.merge')}</option>
                {#each activeList.filter((c) => c.id !== category.id) as other (other.id)}<option value={other.id}>{other.name}</option>{/each}
              </select>
            {:else}
              <button class="btn icon ghost" type="button" bind:this={mergeButtons[category.id]} aria-label="{t('settings.merge')}: {category.name}" aria-haspopup="listbox" data-tooltip={t('settings.merge_tooltip')} onclick={() => (mergingId = category.id)}><Icon name="merge" size={16} /></button>
            {/if}
            <button class="btn icon ghost" type="button" aria-label="{t('common.archive')}: {category.name}" data-tooltip={t('common.archive')} onclick={() => run(() => api.setCategoryArchived(category.id, true))}><Icon name="archive" size={16} /></button>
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
  <p class="muted hint">{t('settings.categories_hint')}</p>
</section>

<section class="card block">
  <h2 tabindex="-1" bind:this={recurringHeading}>{t('settings.recurring')}</h2>
  {#if recurringError}
    <p class="error" role="alert">{recurringError}</p>
  {:else if recurring.length === 0}
    <p class="muted hint">{t('settings.recurring_empty')}</p>
  {:else}
    <div class="recurring">
      {#each recurring as rule (rule.id)}
        <div class="rule">
          <span class="rule-name">
            <button class="rule-open" type="button" aria-label="{t('common.edit')}: {ruleName(rule)}" title={t('recurring.edit_title')} onclick={(e) => editRule(rule, e.currentTarget)}>{ruleName(rule)}</button>
            <small class="muted">{repeatLabel(rule)} · {rule.account_name ?? '?'} · {rule.next_date ? t('settings.next', { date: rule.next_date }) : t('settings.ended')}{rule.end_date && rule.next_date ? ` · ${t('settings.until', { date: rule.end_date })}` : ''}</small>
            {#if app.settings.module_properties === '1' && rule.bills.length > 0}<small class="pays-bill">{t('recurring.pays_bill', { bills: billNames(rule.bills) })}</small>{/if}
          </span>
          <strong class="num" class:income={rule.kind === 'income'} class:expense={rule.kind === 'expense'}>{money(rule.amount, rule.currency)}</strong>
          <label class="inline">
            <input type="checkbox" checked={rule.auto_confirm} onchange={(e) => setAutoConfirm(rule, e.currentTarget.checked)} />
            {t('settings.auto')}
          </label>
          <button class="btn icon ghost" type="button" aria-label="{t('common.delete')}: {rule.description}" data-tooltip={t('common.delete')} onclick={() => deleteRule(rule)}><Icon name="trash" size={16} /></button>
        </div>
      {/each}
    </div>
  {/if}
</section>

{#if app.settings.module_properties === '1'}
  <section class="card block">
    <PropertyTypes />
  </section>
{/if}

<style>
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

  .recurring {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding-top: 8px;
    border-top: 1px solid var(--line);
  }

  .rule {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 130px auto 40px;
    gap: 12px;
    align-items: center;
    padding: 8px 0;
    border-top: 1px solid var(--line);
  }

  .rule-name {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .rule-open {
    align-self: flex-start;
    max-width: 100%;
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--ink);
    font: inherit;
    font-weight: 700;
    text-align: left;
    cursor: pointer;
    text-decoration: underline;
    text-decoration-color: var(--line);
    text-underline-offset: 3px;
  }

  .rule-open:hover {
    color: var(--accent-ink);
    text-decoration-color: currentColor;
  }

  .rule-open:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
    border-radius: 4px;
  }

  .pays-bill {
    color: var(--accent-ink);
  }

  .rule .num {
    text-align: right;
  }

  .inline {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 13px;
  }

  .inline input {
    accent-color: var(--accent);
  }
</style>
