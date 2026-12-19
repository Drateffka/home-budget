<script lang="ts">
  import { tick } from 'svelte';
  import { api, type RecurringRule } from '$lib/api';
  import { app, openRuleEdit, refresh } from '$lib/app.svelte';
  import { billNames, money, today } from '$lib/format';
  import { errorText, t } from '$lib/i18n/index.svelte';
  import CategoryEditor from '$lib/components/CategoryEditor.svelte';
  import ExcelImport from '$lib/components/ExcelImport.svelte';
  import ExcelImportReport from '$lib/components/ExcelImportReport.svelte';
  import Icon from '$lib/components/Icon.svelte';
  import ImportRules from '$lib/components/ImportRules.svelte';
  import InvestmentTypes from '$lib/components/InvestmentTypes.svelte';
  import PropertyTypes from '$lib/components/PropertyTypes.svelte';
  import { toast } from '$lib/toast.svelte';
  import { ask } from '$lib/confirm.svelte';

  let recurring = $state<RecurringRule[]>([]);
  let recurringError = $state('');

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

<section class="card block">
  <CategoryEditor />
</section>

{#if app.settings.module_properties === '1'}
  <section class="card block">
    <CategoryEditor scope="property" />
  </section>
{/if}

{#if app.settings.module_vehicles === '1'}
  <section class="card block">
    <CategoryEditor scope="vehicle" />
  </section>
{/if}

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

{#if app.settings.module_investments === '1'}
  <section class="card block">
    <InvestmentTypes />
  </section>
{/if}
<section class="card block">
  <ImportRules />
</section>

<ExcelImport />
<ExcelImportReport />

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
