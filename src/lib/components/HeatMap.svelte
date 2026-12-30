<script module lang="ts">
  import type { CategoryMonth } from '$lib/api';
  import { monthlyAverage, shownMonths } from '$lib/averages';
  import { app, periodBounds } from '$lib/app.svelte';
  import { currentMonth, moneyShort, monthShort, shiftMonth } from '$lib/format';
  import { intlLocale, t } from '$lib/i18n/index.svelte';

  export type HeatCategory = { id: number; name: string; total: number; months: Map<string, number> };

  export function heatCategories(rows: CategoryMonth[], kind: CategoryMonth['kind']): HeatCategory[] {
    const map = new Map<number, HeatCategory>();
    for (const row of rows.filter((c) => c.kind === kind)) {
      const entry = map.get(row.category_id) ?? { id: row.category_id, name: row.name, total: 0, months: new Map() };
      entry.total += row.total;
      entry.months.set(row.month, row.total);
      map.set(row.category_id, entry);
    }
    return [...map.values()].sort((a, b) => b.total - a.total);
  }

  function heatNumber(minor: number | null): string {
    return minor ? Math.round(minor / 100).toLocaleString(intlLocale()) : '–';
  }

  export function heatWindow(): { from: string; to: string } {
    const { from, to } = periodBounds();
    return { from: from === to ? shiftMonth(to, -11) : from, to };
  }

  export function windowMonths(rows: CategoryMonth[]): string[] {
    const { from, to } = heatWindow();
    const period: string[] = [];
    for (let month = from; month <= to; month = shiftMonth(month, 1)) period.push(month);
    return shownMonths(period, currentMonth(), (month) => rows.some((row) => row.month === month && row.total !== 0));
  }

  function shownTotal(categories: HeatCategory[], months: string[]): number {
    return categories.reduce((sum, category) => sum + months.reduce((part, month) => part + (category.months.get(month) ?? 0), 0), 0);
  }

  function periodText(months: string[]): string {
    const first = months[0];
    const last = months[months.length - 1];
    const sameYear = first.slice(0, 4) === last.slice(0, 4);
    return `${monthShort(first)}${sameYear ? '' : ` ${first.slice(0, 4)}`} – ${monthShort(last)} ${last.slice(0, 4)}`;
  }

  export { heatMap, moduleCategories };
</script>

{#snippet heatMap(title: string, categories: HeatCategory[], months: string[], color: string)}
  {@const rows = categories.map((category) => ({ category, values: months.map((m) => category.months.get(m) ?? 0) })).filter((row) => row.values.some((v) => v !== 0))}
  {@const monthTotals = months.map((_, i) => rows.reduce((sum, row) => sum + row.values[i], 0))}
  {@const grand = monthTotals.reduce((sum, v) => sum + v, 0)}
  {@const now = currentMonth()}
  {@const grandAverage = monthlyAverage(grand, months, now)}
  <section class="card heat-card">
    <h2>{title}</h2>
    <div class="heat-scroll">
      <table class="heat" aria-label={title}>
        <thead>
          <tr>
            <th></th>
            {#each months as month (month)}<th scope="col">{monthShort(month)}</th>{/each}
            <th scope="col" class="summary-cell">{t('common.total')}</th>
            <th scope="col" class="summary-cell">{t('common.average')}</th>
          </tr>
        </thead>
        <tbody>
          {#each rows as { category, values } (category.id)}
            {@const max = Math.max(1, ...values)}
            {@const total = values.reduce((sum, v) => sum + v, 0)}
            {@const average = monthlyAverage(total, months, now)}
            <tr>
              <th scope="row">{category.name}</th>
              {#each values as value, i (months[i])}
                <td
                  class="num"
                  title={moneyShort(value, app.baseCurrency)}
                  style:background="color-mix(in srgb, {color} {value > 0 ? Math.round(8 + (value / max) * 40) : 0}%, var(--surface))"
                >{heatNumber(value)}</td>
              {/each}
              <td class="num total summary-cell" title={moneyShort(total, app.baseCurrency)}>{heatNumber(total)}</td>
              <td class="num total summary-cell" title={average === null ? undefined : moneyShort(average, app.baseCurrency)}>{heatNumber(average)}</td>
            </tr>
          {/each}
        </tbody>
        <tfoot>
          <tr>
            <th scope="row" class="summary-cell">{t('common.total')}</th>
            {#each monthTotals as value, i (months[i])}<td class="num total summary-cell" title={moneyShort(value, app.baseCurrency)}>{heatNumber(value)}</td>{/each}
            <td class="num total summary-cell" title={moneyShort(grand, app.baseCurrency)}>{heatNumber(grand)}</td>
            <td class="num total summary-cell" title={grandAverage === null ? undefined : moneyShort(grandAverage, app.baseCurrency)}>{heatNumber(grandAverage)}</td>
          </tr>
        </tfoot>
      </table>
    </div>
  </section>
{/snippet}

{#snippet moduleCategories(rows: CategoryMonth[], withIncome: boolean)}
  {@const months = windowMonths(rows)}
  {@const expenses = heatCategories(rows, 'expense')}
  {@const income = withIncome ? heatCategories(rows, 'income') : []}
  {@const expenseTotal = shownTotal(expenses, months)}
  {@const incomeTotal = shownTotal(income, months)}
  {#if months.length > 0 && rows.some((row) => months.includes(row.month) && row.total !== 0 && (withIncome || row.kind === 'expense'))}
    <details class="card categories">
      <summary>
        <span class="chevron" aria-hidden="true"></span>
        <span>{t('module_categories.title')}</span>
        <span class="muted summary-figures">
          {periodText(months)} · {t('module_categories.expenses', { amount: moneyShort(expenseTotal, app.baseCurrency) })}{#if withIncome}{' · '}{t('module_categories.income', { amount: moneyShort(incomeTotal, app.baseCurrency) })}{/if}
        </span>
      </summary>
      <div class="categories-body">
        {@render heatMap(t('dashboard.heatmap'), expenses, months, 'var(--expense)')}
        {#if income.length > 0}{@render heatMap(t('dashboard.heatmap_income'), income, months, 'var(--income)')}{/if}
      </div>
    </details>
  {/if}
{/snippet}

<style>
  .categories {
    padding: 0;
  }

  .categories summary {
    list-style: none;
    cursor: pointer;
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 6px 10px;
    padding: 14px 18px;
    font-weight: 600;
    font-size: 16px;
  }

  .categories summary::-webkit-details-marker {
    display: none;
  }

  .chevron {
    width: 8px;
    height: 8px;
    border-right: 2px solid var(--muted);
    border-bottom: 2px solid var(--muted);
    transform: rotate(-45deg);
    transition: transform 0.15s;
  }

  .categories[open] .chevron {
    transform: rotate(45deg);
  }

  .summary-figures {
    margin-left: auto;
    font-weight: 500;
    font-size: 13px;
  }

  .categories-body {
    display: flex;
    flex-direction: column;
    gap: 16px;
    padding: 0 18px 18px;
  }

  .categories-body .heat-card {
    padding: 0;
    border: 0;
    box-shadow: none;
  }

  .heat-card {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .heat-scroll {
    overflow-x: auto;
  }

  .heat {
    width: 100%;
    border-collapse: separate;
    border-spacing: 3px;
    font-size: 11px;
  }

  .heat th {
    font-weight: 500;
    color: var(--muted);
    text-align: center;
  }

  .heat th[scope='row'] {
    text-align: left;
    color: var(--ink);
    font-size: 12px;
    overflow-wrap: anywhere;
  }

  .heat tr > :first-child {
    position: sticky;
    left: 0;
    z-index: 1;
    width: 160px;
    min-width: 120px;
    padding-right: 8px;
    background: var(--surface);
  }

  .heat td {
    height: 30px;
    min-width: 40px;
    border-radius: 6px;
    color: var(--ink);
    text-align: center;
  }

  .heat th.summary-cell {
    border-radius: 6px;
  }

  .heat th[scope='row'].summary-cell {
    padding-left: 8px;
  }

  .heat .total {
    font-weight: 600;
    white-space: nowrap;
    padding: 0 4px;
  }
</style>
