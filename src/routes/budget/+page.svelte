<script lang="ts">
  import { goto } from '$app/navigation';
  import { api, type BudgetRow } from '$lib/api';
  import { app, refresh } from '$lib/app.svelte';
  import { amountInput, monthLabel, moneyShort, parseAmount, shiftMonth, signedMoney } from '$lib/format';
  import { errorText, t } from '$lib/i18n/index.svelte';
  import { amountMask } from '$lib/mask';
  import { toast } from '$lib/toast.svelte';
  import { ask } from '$lib/confirm.svelte';

  let rows = $state<BudgetRow[]>([]);
  const enabled = $derived(app.settings.module_budget === '1');

  $effect(() => {
    if (!enabled) goto('/', { replaceState: true });
  });

  $effect(() => {
    const month = app.month;
    void app.version;
    if (!enabled) return;
    let current = true;
    api.budget(month).then(
      (r) => {
        if (current) rows = r;
      },
      (e) => {
        if (!current) return;
        rows = [];
        toast.error(errorText(e));
      },
    );
    return () => {
      current = false;
    };
  });

  const expenses = $derived(rows.filter((r) => r.kind === 'expense'));
  const incomes = $derived(rows.filter((r) => r.kind === 'income'));
  const plannedIncome = $derived(incomes.reduce((a, r) => a + (r.planned ?? 0), 0));
  const plannedExpenses = $derived(expenses.reduce((a, r) => a + (r.planned ?? 0), 0));
  const left = $derived(plannedIncome - plannedExpenses);

  async function savePlan(row: BudgetRow, text: string) {
    const value = text.trim() === '' ? null : parseAmount(text);
    if (value === row.planned) return;
    try {
      await api.setBudget(app.month, row.category_id, value);
      refresh();
    } catch (e) {
      toast.error(errorText(e));
    }
  }

  const hasPlan = (list: BudgetRow[]) => list.some((r) => r.planned !== null);

  async function copyPrevious() {
    const previous = shiftMonth(app.month, -1);
    try {
      if (!hasPlan(await api.budget(previous))) {
        toast.info(errorText('nothing_to_copy'));
        return;
      }
      if (hasPlan(rows) && !(await ask({ title: t('confirm.overwrite_plan_title'), message: t('confirm.overwrite_plan_copy_message'), names: { month: monthLabel(app.month), previous: monthLabel(previous) }, confirmLabel: t('confirm.overwrite'), danger: true }))) return;
      await api.copyBudget(previous, app.month);
      toast.success(t('budget.copied', { previous: monthLabel(previous) }));
      refresh();
    } catch (e) {
      toast.error(errorText(e));
    }
  }

  async function useAverages() {
    if (hasPlan(rows) && !(await ask({ title: t('confirm.overwrite_plan_title'), message: t('confirm.overwrite_plan_average_message'), names: { month: monthLabel(app.month) }, confirmLabel: t('confirm.overwrite'), danger: true }))) return;
    try {
      for (const row of rows) {
        if (row.average > 0 && !row.archived) await api.setBudget(app.month, row.category_id, Math.round(row.average / 1000) * 1000);
      }
      refresh();
    } catch (e) {
      toast.error(errorText(e));
    }
  }
</script>

{#snippet table(list: BudgetRow[], title: string)}
  <section class="card table">
    <h2>{title}</h2>
    <div class="scroll">
      <div class="grid head">
        <span>{t('budget.col_category')}</span>
        <span class="right">{t('budget.col_average')}</span>
        <span class="right">{t('budget.col_previous')}</span>
        <span class="right">{t('budget.col_plan')}</span>
        <span>{t('budget.col_actual')}</span>
      </div>
      {#each list as row (row.category_id)}
        {@const share = row.planned ? row.actual / row.planned : null}
        <div class="grid">
          <strong>{row.archived ? t('filter.archived', { name: row.name }) : row.name}</strong>
          <span class="right muted num">{row.average ? moneyShort(row.average, app.baseCurrency) : '–'}</span>
          <span class="right muted num">{row.previous_actual ? moneyShort(row.previous_actual, app.baseCurrency) : '–'}</span>
          <input
            class="input num plan"
            aria-label={t('budget.plan_for', { category: row.name })}
            value={amountInput(row.planned)}
            onchange={(e) => savePlan(row, e.currentTarget.value)}
            inputmode="decimal"
            use:amountMask
          />
          <div class="usage">
            <div class="bar-track"><div class="bar-fill" class:over={share !== null && share > 1 && row.kind === 'expense'} style:width="{Math.min(100, Math.max(0, (share ?? 0) * 100))}%"></div></div>
            <span class="num">{moneyShort(row.actual, app.baseCurrency)}</span>
          </div>
        </div>
      {/each}
    </div>
  </section>
{/snippet}

{#if enabled}
<div class="page">
  <div class="page-head">
    <h1>{t('budget.title', { month: monthLabel(app.month) })}</h1>
    <div class="tools">
      <button class="btn" type="button" onclick={copyPrevious}>{t('budget.copy_prev')}</button>
      <button class="btn" type="button" onclick={useAverages}>{t('budget.use_average')}</button>
    </div>
  </div>

  <div class="cards">
    <div class="card stat">
      <span class="muted">{t('budget.planned_income')}</span>
      <strong class="num income">{moneyShort(plannedIncome, app.baseCurrency)}</strong>
    </div>
    <div class="card stat">
      <span class="muted">{t('budget.planned_expenses')}</span>
      <strong class="num expense">{moneyShort(plannedExpenses, app.baseCurrency)}</strong>
    </div>
    <div class="card stat" class:alert={left < 0}>
      <span class="muted">{t('budget.left_to_allocate')}</span>
      <strong class="num" class:expense={left < 0}>{signedMoney(left, app.baseCurrency)}</strong>
      {#if left < 0}<span class="expense small">{t('budget.over')}</span>{/if}
    </div>
  </div>

  {@render table(expenses, t('budget.expenses'))}
  {@render table(incomes, t('budget.incomes'))}
</div>
{/if}

<style>
  .tools {
    display: flex;
    gap: 12px;
    flex-wrap: wrap;
  }

  .cards {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 12px;
  }

  .stat {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .stat strong {
    font-size: 22px;
  }

  .stat.alert {
    border: 2px solid var(--expense);
  }

  .small {
    font-size: 12px;
  }

  .table {
    padding: 0;
    overflow: hidden;
  }

  .table h2 {
    padding: 16px 20px;
    border-bottom: 1px solid var(--line);
  }

  .scroll {
    overflow-x: auto;
  }

  .grid {
    min-width: 760px;
    display: grid;
    grid-template-columns: minmax(0, 1.4fr) repeat(2, minmax(0, 1fr)) 150px minmax(0, 1.4fr);
    gap: 16px;
    padding: 8px 20px;
    align-items: center;
    border-top: 1px solid var(--line);
  }

  .grid.head {
    background: var(--surface-2);
    font-size: 12px;
    font-weight: 600;
    color: var(--muted);
    border-top: 0;
  }

  .right {
    text-align: right;
  }

  .plan {
    text-align: right;
    font-weight: 600;
  }

  .usage {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .usage .bar-track {
    flex: 1;
  }

  .usage span {
    width: 90px;
    text-align: right;
    font-size: 13px;
  }

  .over {
    background: var(--expense);
  }
</style>
