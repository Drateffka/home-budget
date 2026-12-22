<script lang="ts">
  import { tick } from 'svelte';
  import { api, type Category, type RecurringRule } from '$lib/api';
  import { app, openRuleEdit, refresh } from '$lib/app.svelte';
  import { billNames, money, today } from '$lib/format';
  import { errorText, t } from '$lib/i18n/index.svelte';
  import CategoryEditor from '$lib/components/CategoryEditor.svelte';
  import ExcelImport from '$lib/components/ExcelImport.svelte';
  import ExcelImportReport from '$lib/components/ExcelImportReport.svelte';
  import HelpTip from '$lib/components/HelpTip.svelte';
  import Icon from '$lib/components/Icon.svelte';
  import ImportRules from '$lib/components/ImportRules.svelte';
  import InvestmentTypes from '$lib/components/InvestmentTypes.svelte';
  import PropertyTypes from '$lib/components/PropertyTypes.svelte';
  import { toast } from '$lib/toast.svelte';
  import { ask } from '$lib/confirm.svelte';
  import { pluralKey } from '$lib/vehicles';
  import type { Snippet } from 'svelte';

  let recurring = $state<RecurringRule[]>([]);
  let recurringError = $state('');
  let categories = $state<Category[]>([]);
  let propertyTypes = $state<number | null>(null);
  let investmentTypes = $state<number | null>(null);
  let importRules = $state<number | null>(null);

  const startHash = typeof location === 'undefined' ? '' : location.hash;
  let opened = $state<string[]>(startHash === '#import-rules' || startHash === '#suggest-rules' ? ['import-rules'] : []);

  const properties = $derived(app.settings.module_properties === '1');
  const vehicles = $derived(app.settings.module_vehicles === '1');
  const investments = $derived(app.settings.module_investments === '1');
  const trips = $derived(app.settings.module_trips === '1');

  $effect(() => {
    const wanted = app.financeSection;
    if (wanted === null) return;
    app.financeSection = null;
    if (!opened.includes(wanted)) opened = [...opened, wanted];
  });

  $effect(() => {
    void app.version;
    const withProperties = properties;
    const withInvestments = investments;
    api.listCategories().then((c) => (categories = c), () => (categories = []));
    api.listImportRules().then((r) => (importRules = r.length), () => (importRules = null));
    if (withProperties) api.listPropertyTypes().then((r) => (propertyTypes = r.length), () => (propertyTypes = null));
    if (withInvestments) api.listInvestmentTypes().then((r) => (investmentTypes = r.length), () => (investmentTypes = null));
  });

  function counted(key: string, count: number): string {
    return t(pluralKey(key, count), { count });
  }

  function active(scope: string, kind: Category['kind'] = 'expense') {
    return categories.filter((c) => c.scope === scope && c.kind === kind && !c.archived);
  }

  const generalCount = $derived(`${counted('finance.count.expenses', active('general').length)} · ${counted('finance.count.incomes', active('general', 'income').length)}`);
  const propertyCount = $derived(counted('finance.count.categories', active('property').length));
  const fuel = $derived(active('vehicle').find((c) => c.fuel));
  const vehicleCount = $derived(
    [counted('finance.count.categories', active('vehicle').length), ...(fuel ? [t('finance.count.fuel', { name: fuel.name })] : [])].join(' · '),
  );
  const tripCount = $derived(counted('finance.count.categories', active('trip').length));
  const recurringCount = $derived(recurringError ? '' : counted('finance.count.active', recurring.filter((rule) => rule.next_date !== null).length));

  function toggle(id: string) {
    opened = opened.includes(id) ? opened.filter((other) => other !== id) : [...opened, id];
  }

  $effect(() => {
    void app.version;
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

  async function deleteRule(rule: RecurringRule) {
    const confirmed = await ask({ title: t('confirm.delete_recurring_title'), message: t('confirm.delete_recurring_message'), names: { name: ruleName(rule) }, confirmLabel: t('common.delete'), danger: true });
    if (confirmed) run(() => api.deleteRecurring(rule.id));
  }
</script>

{#snippet section(id: string, name: string, count: string, help: string, content: Snippet)}
  {@const open = opened.includes(id)}
  <section class="card panel" class:open>
    <div class="panel-head">
      <button class="toggle" type="button" aria-expanded={open} aria-controls="finance-{id}" aria-describedby={count ? `finance-${id}-count` : undefined} onclick={() => toggle(id)}>{name}</button>
      {#if help}<HelpTip text={help} />{/if}
      <button class="toggle rest" type="button" tabindex="-1" aria-hidden="true" onclick={() => toggle(id)}>
        {#if count}<span class="count muted" id="finance-{id}-count">{count}</span>{/if}
        <span class="chevron"><Icon name="chevron-down" size={18} /></span>
      </button>
    </div>
    {#if open}
      <div class="panel-body" id="finance-{id}">
        {@render content()}
      </div>
    {/if}
  </section>
{/snippet}

{#snippet general()}<CategoryEditor inSection />{/snippet}
{#snippet propertyCategories()}<CategoryEditor scope="property" inSection />{/snippet}
{#snippet vehicleCategories()}<CategoryEditor scope="vehicle" inSection />{/snippet}
{#snippet tripCategories()}<CategoryEditor scope="trip" inSection />{/snippet}
{#snippet propertyTypeList()}<PropertyTypes inSection />{/snippet}
{#snippet investmentTypeList()}<InvestmentTypes inSection />{/snippet}
{#snippet rules()}<ImportRules inSection />{/snippet}
{#snippet excel()}<ExcelImport inSection />{/snippet}
{#snippet recurringList()}
  <h2 class="visually-hidden" tabindex="-1" bind:this={recurringHeading}>{t('settings.recurring')}</h2>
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
{/snippet}

<div class="group">
  <h2 class="group-title">{t('finance.group.categories')}</h2>
  {@render section('general', t('finance.section.general'), generalCount, t('settings.categories_hint'), general)}
  {#if properties}{@render section('property', t('finance.section.property'), propertyCount, t('property_categories.hint'), propertyCategories)}{/if}
  {#if vehicles}{@render section('vehicle', t('finance.section.vehicle'), vehicleCount, '', vehicleCategories)}{/if}
  {#if trips}{@render section('trip', t('finance.section.trip'), tripCount, '', tripCategories)}{/if}
</div>

{#if properties || investments}
  <div class="group">
    <h2 class="group-title">{t('finance.group.types')}</h2>
    {#if properties}{@render section('property-types', t('property_types.title'), propertyTypes === null ? '' : counted('finance.count.types', propertyTypes), t('property_types.hint'), propertyTypeList)}{/if}
    {#if investments}{@render section('investment-types', t('investment_types.title'), investmentTypes === null ? '' : counted('finance.count.types', investmentTypes), '', investmentTypeList)}{/if}
  </div>
{/if}

<div class="group">
  <h2 class="group-title">{t('finance.group.transactions')}</h2>
  {@render section('recurring', t('settings.recurring'), recurringCount, '', recurringList)}
  {@render section('import-rules', t('import_rules.title'), importRules === null ? '' : counted('finance.count.rules', importRules), '', rules)}
  {@render section('excel', t('import.excel_section'), '', '', excel)}
</div>

<ExcelImportReport />

<style>
  .group {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .group-title {
    margin: 0 0 4px;
    font-size: 12px;
    font-weight: 600;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--muted);
  }

  .panel {
    padding: 0;
  }

  .panel-head {
    display: flex;
    align-items: center;
    gap: 6px;
    min-height: 52px;
    padding: 0 12px 0 0;
  }

  .toggle {
    align-self: stretch;
    padding: 0 0 0 18px;
    border: 0;
    background: transparent;
    color: var(--ink);
    font: inherit;
    font-size: 15px;
    font-weight: 700;
    text-align: left;
    cursor: pointer;
    border-radius: var(--radius) 0 0 var(--radius);
  }

  .toggle:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: -2px;
  }

  .toggle.rest {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 12px;
    min-width: 0;
    padding: 0;
    font-size: 13px;
    font-weight: 400;
  }

  .count {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .chevron {
    display: flex;
    color: var(--muted);
    transition: transform 0.15s;
  }

  .open .chevron {
    transform: rotate(180deg);
  }

  .panel-body {
    position: relative;
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 16px 18px 18px;
    border-top: 1px solid var(--line);
  }

  .hint {
    margin: 0;
    font-size: 13px;
    line-height: 1.5;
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
