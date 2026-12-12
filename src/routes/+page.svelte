<script lang="ts">
  import { api, type BillsBoard, type CategoryMonth, type DateRange, type LineFilter, type YearMonth } from '$lib/api';
  import { app, matchesProperty, propertyFilter, scopeKind } from '$lib/app.svelte';
  import BillStatus from '$lib/components/BillStatus.svelte';
  import ExcelExportDialog from '$lib/components/ExcelExportDialog.svelte';
  import FiltersPanel from '$lib/components/FiltersPanel.svelte';
  import ReminderPill from '$lib/components/ReminderPill.svelte';
  import { dueText, vehicleAlerts } from '$lib/reminders.svelte';
  import { dateLabel, monthInText, moneyShort, monthLabel, monthShort, percent, signedMoney, today } from '$lib/format';
  import { errorText, intlLocale, t } from '$lib/i18n/index.svelte';
  import { toast } from '$lib/toast.svelte';

  let summaries = $state<YearMonth[]>([]);
  let categoryMonths = $state<CategoryMonth[]>([]);
  let bills = $state<BillsBoard | null>(null);
  let filtered = $state(false);
  let loadError = $state('');
  let attempt = $state(0);
  let filtersPanel = $state<ReturnType<typeof FiltersPanel>>();
  let exportRange = $state<DateRange | null>(null);
  const rangeDelay = 150;
  let requestedRange: DateRange | null = null;

  const year = $derived(Number(app.month.slice(0, 4)));
  const assetId = $derived(propertyFilter());
  let dateRange = $derived.by<DateRange | null>(() => {
    void year;
    return null;
  });
  const rangeMonth = $derived.by<string | null>(() => {
    if (!dateRange) return null;
    const month = dateRange.from.slice(0, 7);
    const [y, m] = month.split('-').map(Number);
    const lastDay = new Date(Date.UTC(y, m, 0)).toISOString().slice(0, 10);
    return dateRange.from === `${month}-01` && dateRange.to === lastDay ? month : null;
  });
  const periodLabel = $derived(rangeMonth ? monthInText(rangeMonth) : null);
  const lineFilter = $derived<LineFilter>({ scope: assetId, categoryIds: app.categoryFilter, accountIds: app.accountFilter, range: dateRange });

  $effect(() => {
    const y = year;
    const filter = lineFilter;
    const filterOn = filter.scope !== null || filter.categoryIds.length > 0 || filter.accountIds.length > 0 || filter.range !== null;
    void app.version;
    void attempt;
    const delay = filter.range && filter.range !== requestedRange ? rangeDelay : 0;
    requestedRange = filter.range;
    let current = true;

    function load() {
      Promise.all([api.yearSummary(y, filter), api.categoryMonths(`${y}-01`, `${y}-12`, filter)]).then(
        ([s, c]) => {
          if (!current) return;
          summaries = s;
          categoryMonths = c;
          filtered = filterOn;
          loadError = '';
        },
        (e) => {
          if (current) loadError = errorText(e);
        },
      );
    }

    const timer = setTimeout(load, delay);
    return () => {
      current = false;
      clearTimeout(timer);
    };
  });

  $effect(() => {
    void app.version;
    const month = app.month;
    if (app.settings.module_properties !== '1') {
      bills = null;
      return;
    }
    let current = true;
    api.billsBoard(month, 1, today()).then(
      (board) => {
        if (current) bills = board;
      },
      (e) => {
        if (!current) return;
        bills = null;
        toast.error(errorText(e));
      },
    );
    return () => {
      current = false;
    };
  });

  const reminderAlerts = $derived(
    app.settings.module_vehicles === '1' ? vehicleAlerts.reminders.filter((r) => assetId === null || assetId === 'vehicles' || assetId === r.asset_id) : [],
  );
  const reminderCounts = $derived([
    { key: 'dashboard.reminders_overdue', count: reminderAlerts.filter((r) => r.status === 'overdue').length },
    { key: 'dashboard.reminders_upcoming', count: reminderAlerts.filter((r) => r.status === 'upcoming').length },
  ].filter((item) => item.count > 0).map((item) => t(item.key, { count: item.count })).join(', '));

  const vehicleScope = $derived(scopeKind(assetId) === 'vehicle' || scopeKind(assetId) === 'vehicles');
  const billAlerts = $derived(
    (vehicleScope ? [] : (bills?.rows ?? []))
      .filter((row) => matchesProperty(assetId, row.asset_id) && (app.categoryFilter.length === 0 || app.categoryFilter.includes(row.category_id)))
      .flatMap((row) => row.cells.filter((cell) => (cell.status === 'missing' || cell.status === 'unusual') && !cell.acknowledged).map((cell) => ({ row, cell })))
      .sort((a, b) => Number(b.cell.status === 'missing') - Number(a.cell.status === 'missing')),
  );

  const lastIndex = $derived.by(() => {
    let last = -1;
    summaries.forEach((s, i) => {
      if (s.income > 0 || s.operating_expenses + s.capital_expenses > 0) last = i;
    });
    return last;
  });
  const active = $derived(summaries.slice(0, lastIndex + 1).filter((s) => s.income > 0 || s.operating_expenses + s.capital_expenses > 0));
  const totals = $derived.by(() => {
    const income = active.reduce((a, s) => a + s.income, 0);
    const operating = active.reduce((a, s) => a + s.operating_expenses, 0);
    const capital = active.reduce((a, s) => a + s.capital_expenses, 0);
    const n = Math.max(active.length, 1);
    return { income, operating, capital, expenses: operating + capital, result: income - operating - capital, avgIncome: income / n, avgExpenses: (operating + capital) / n };
  });
  const savingsRate = $derived(totals.income > 0 ? totals.result / totals.income : null);
  const shownIndex = $derived(Math.max(lastIndex, 0));
  const worthIndex = $derived.by(() => {
    const index = summaries.findIndex((s) => s.month === app.month);
    if (index >= 0) return index;
    return app.month > `${year}-12` ? summaries.length - 1 : 0;
  });
  const netWorth = $derived(summaries[worthIndex]?.net_worth ?? 0);
  const yearStartWorth = $derived((summaries[0]?.net_worth ?? 0) - (summaries[0]?.net_worth_change ?? 0));

  const barMax = $derived(Math.max(1, ...summaries.map((s) => Math.max(s.income, s.operating_expenses + s.capital_expenses))));
  const bars = $derived(
    summaries.map((s) => ({
      label: monthShort(s.month),
      income: Math.max(0, (s.income / barMax) * 100),
      expenses: Math.max(0, ((s.operating_expenses + s.capital_expenses) / barMax) * 100),
      title: `${moneyShort(s.income, app.baseCurrency)} / ${moneyShort(s.operating_expenses + s.capital_expenses, app.baseCurrency)}`,
    })),
  );

  const worthPoints = $derived(summaries.slice(0, worthIndex + 1).map((s) => s.net_worth ?? 0));
  const worthPath = $derived.by(() => {
    if (worthPoints.length === 0) return { line: '', area: '' };
    const min = Math.min(...worthPoints);
    const max = Math.max(...worthPoints);
    const span = max - min || 1;
    const step = worthPoints.length > 1 ? 300 / (worthPoints.length - 1) : 0;
    const points = worthPoints.map((v, i) => `${(i * step).toFixed(1)} ${(160 - ((v - min) / span) * 140).toFixed(1)}`);
    const line = `M ${points.join(' L ')}`;
    const lastX = ((worthPoints.length - 1) * step).toFixed(1);
    return { line, area: `${line} L ${lastX} 170 L 0 170 Z` };
  });

  type CategoryTotals = { id: number; name: string; total: number; months: Map<string, number> };

  function categoryTotals(kind: CategoryMonth['kind']): CategoryTotals[] {
    const map = new Map<number, CategoryTotals>();
    for (const row of categoryMonths.filter((c) => c.kind === kind)) {
      const entry = map.get(row.category_id) ?? { id: row.category_id, name: row.name, total: 0, months: new Map() };
      entry.total += row.total;
      entry.months.set(row.month, row.total);
      map.set(row.category_id, entry);
    }
    return [...map.values()].filter((entry) => entry.total > 0).sort((a, b) => b.total - a.total);
  }

  const expenseCategories = $derived(categoryTotals('expense'));
  const incomeCategories = $derived(categoryTotals('income'));
  const categoryMax = $derived(Math.max(1, ...expenseCategories.map((c) => c.total)));
  const heatMonths = $derived(summaries.slice(0, shownIndex + 1).map((s) => s.month));

  function emptyText(): string {
    if (!filtered) return t('dashboard.empty');
    if (assetId === null || app.categoryFilter.length > 0 || app.accountFilter.length > 0 || dateRange) return t(dateRange ? 'dashboard.empty_filters_period' : 'dashboard.empty_filters', { year });
    return t(`dashboard.empty_${scopeKind(assetId)}`, { year });
  }
</script>

{#snippet heatMap(title: string, categories: CategoryTotals[], color: string)}
  <section class="card">
    <div class="section-head">
      <h2>{title}</h2>
      <span class="muted small">{t('dashboard.heatmap_hint')}</span>
    </div>
    <div class="heat-scroll">
      <table class="heat" aria-label={title}>
        <thead>
          <tr>
            <th></th>
            {#each heatMonths as month (month)}<th scope="col">{monthShort(month)}</th>{/each}
          </tr>
        </thead>
        <tbody>
          {#each categories as category (category.id)}
            {@const values = heatMonths.map((m) => category.months.get(m) ?? 0)}
            {@const max = Math.max(1, ...values)}
            <tr>
              <th scope="row">{category.name}</th>
              {#each values as value, i (heatMonths[i])}
                <td
                  class="num"
                  title={moneyShort(value, app.baseCurrency)}
                  style:background="color-mix(in srgb, {color} {value > 0 ? Math.round(8 + (value / max) * 40) : 0}%, var(--surface))"
                >{value ? Math.round(value / 100).toLocaleString(intlLocale()) : '–'}</td>
              {/each}
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  </section>
{/snippet}

<div class="page">
  <FiltersPanel bind:this={filtersPanel} title="dashboard.filters_dialog" period={String(year)} bind:range={dateRange} note="filter.dashboard_note">
    {#snippet bar(filtersButton)}
      <div class="page-head">
        <h1>{t('dashboard.title')}</h1>
        <div class="head-tools">
          {@render filtersButton()}
          <span class="muted">{t('dashboard.year', { year })}</span>
          <button class="btn" type="button" onclick={() => (exportRange = dateRange ?? { from: `${year}-01-01`, to: `${year}-12-31` })}>{t('dashboard.export')}</button>
        </div>
      </div>
    {/snippet}
  </FiltersPanel>

  {#if exportRange}
    <ExcelExportDialog range={exportRange} onclose={() => (exportRange = null)} />
  {/if}

  {#if loadError}
    <div class="card empty failed">
      <div role="alert">
        <p>{t('common.load_failed')}</p>
        <p class="error">{loadError}</p>
      </div>
      <button class="btn" type="button" onclick={() => (attempt += 1)}>{t('common.retry')}</button>
    </div>
  {:else if summaries.length > 0}
    <div class="kpis" class:filtered>
      <div class="card kpi">
        <span class="muted">{periodLabel ? t('dashboard.income_month', { month: periodLabel }) : dateRange ? t('dashboard.income_period') : t('dashboard.income_year', { year })}</span>
        <span class="big num income">{moneyShort(totals.income, app.baseCurrency)}</span>
        {#if !periodLabel}<span class="small muted">{t('dashboard.avg', { amount: moneyShort(totals.avgIncome, app.baseCurrency) })}</span>{/if}
      </div>
      <div class="card kpi">
        <span class="muted">{periodLabel ? t('dashboard.expenses_month', { month: periodLabel }) : dateRange ? t('dashboard.expenses_period') : t('dashboard.expenses_year', { year })}</span>
        <span class="big num expense">{moneyShort(totals.expenses, app.baseCurrency)}</span>
        <span class="small muted">
          {#if !periodLabel}{t('dashboard.avg', { amount: moneyShort(totals.avgExpenses, app.baseCurrency) })}{/if}
          {#if totals.capital > 0}{#if !periodLabel}<br />{/if}{t('dashboard.capex', { amount: moneyShort(totals.capital, app.baseCurrency) })}{/if}
        </span>
      </div>
      <div class="card kpi">
        <span class="muted">{periodLabel ? t('dashboard.result_month', { month: periodLabel }) : dateRange ? t('dashboard.result_period') : t('dashboard.result_year')}</span>
        <span class="big num">{signedMoney(totals.result, app.baseCurrency)}</span>
        <span class="small muted">{t(filtered ? 'dashboard.margin' : 'dashboard.savings_rate', { rate: percent(savingsRate) })}</span>
      </div>
      {#if !filtered}
        <div class="card kpi accent">
          <span>{t('kpi.net_worth')}</span>
          <span class="big num">{moneyShort(netWorth, app.baseCurrency)}</span>
          <span class="small">{t('dashboard.since_start', { amount: signedMoney(netWorth - yearStartWorth, app.baseCurrency) })}</span>
        </div>
      {/if}
    </div>
  {/if}

  {#if app.settings.module_properties === '1' && billAlerts.length > 0}
    <section class="card bills" aria-labelledby="dashboard-bills-title">
      <div class="section-head">
        <h2 id="dashboard-bills-title">{t('dashboard.bills_title')}</h2>
        <a href="/bills" class="small">{t('dashboard.bills_all')}</a>
      </div>
      <span class="muted small">{t('dashboard.bills_hint', { month: monthLabel(app.month) })}</span>
      <ul class="bill-list">
        {#each billAlerts as { row, cell } (row.schedule_id)}
          <li>
            <span class="status"><BillStatus status={cell.status} /></span>
            <span><a href="/properties/{row.asset_id}">{row.asset_name}</a> · <strong>{row.category_name}</strong></span>
            <span class="muted small due">{cell.due_date ? t('dashboard.bills_due', { date: dateLabel(cell.due_date) }) : ''}</span>
          </li>
        {/each}
      </ul>
    </section>
  {/if}

  {#if reminderAlerts.length > 0}
    <section class="card bills" aria-labelledby="dashboard-reminders-title">
      <div class="section-head">
        <h2 id="dashboard-reminders-title">{t('dashboard.reminders_title')}</h2>
        <span class="muted small">{reminderCounts}</span>
      </div>
      <ul class="bill-list reminder-list">
        {#each reminderAlerts as reminder (reminder.id)}
          <li>
            <span class="status"><ReminderPill {reminder} /></span>
            <span class="reminder-text">
              <strong>{reminder.title}</strong>
              <span class="muted small">{reminder.asset_name} · {dueText(reminder)}</span>
            </span>
            <a class="small" href="/vehicles/{reminder.asset_id}" aria-label="{t('dashboard.reminders_open')}: {reminder.asset_name}, {reminder.title}">{t('dashboard.reminders_open')}</a>
          </li>
        {/each}
      </ul>
    </section>
  {/if}

  {#if !loadError && summaries.length > 0 && active.length === 0}
    <div class="card empty failed">
      <p>{emptyText()}</p>
      {#if filtered}<button class="btn" type="button" onclick={() => filtersPanel?.clear()}>{t('month.filters_clear')}</button>{/if}
    </div>
  {:else if !loadError && summaries.length > 0}
    <div class="row-3">
      <section class="card" class:span-2={!filtered} class:span-3={filtered}>
        <div class="section-head">
          <h2>{t('dashboard.monthly')}</h2>
          <span class="legend">
            <span><i style:background="var(--income)"></i>{t('kpi.income')}</span>
            <span><i style:background="var(--expense)"></i>{t('kpi.expenses')}</span>
          </span>
        </div>
        <div class="bars">
          {#each bars as bar (bar.label)}
            <div class="bar-group" title={bar.title}>
              <div class="pair">
                <div class="bar" style:height="{bar.income}%" style:background="var(--income)"></div>
                <div class="bar" style:height="{bar.expenses}%" style:background="var(--expense)"></div>
              </div>
              <span>{bar.label}</span>
            </div>
          {/each}
        </div>
      </section>

      {#if !filtered}
        <section class="card">
          <h2>{t('dashboard.net_worth_trend')}</h2>
          <span class="big num">{moneyShort(netWorth, app.baseCurrency)}</span>
          <svg viewBox="0 0 300 170" preserveAspectRatio="none" class="worth" role="img" aria-label={t('dashboard.net_worth_trend')}>
            <path d={worthPath.area} fill="var(--accent-soft)" />
            <path d={worthPath.line} fill="none" stroke="var(--accent)" stroke-width="2.5" vector-effect="non-scaling-stroke" stroke-linejoin="round" />
          </svg>
        </section>
      {/if}
    </div>

    {#if expenseCategories.length > 0}
      <section class="card">
        <div class="section-head">
          <h2>{dateRange && !periodLabel ? t('dashboard.by_category_period') : t('dashboard.by_category', { year: periodLabel ?? year })}</h2>
          <span class="muted small">{t('dashboard.share')}</span>
        </div>
        <div class="cats">
          {#each expenseCategories as category (category.id)}
            <div class="cat">
              <span>{category.name}</span>
              <div class="bar-track"><div class="bar-fill" style:width="{(category.total / categoryMax) * 100}%" style:background="var(--expense)"></div></div>
              <span class="num strong">{moneyShort(category.total, app.baseCurrency)}</span>
              <span class="num muted">{percent(totals.expenses > 0 ? category.total / totals.expenses : null)}</span>
            </div>
          {/each}
        </div>
      </section>

      {@render heatMap(t('dashboard.heatmap'), expenseCategories.slice(0, 10), 'var(--expense)')}
    {/if}

    {#if incomeCategories.length > 0}
      {@render heatMap(t('dashboard.heatmap_income'), incomeCategories, 'var(--income)')}
    {/if}
  {/if}
</div>

<style>
  .kpis {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 16px;
  }

  .kpis.filtered {
    grid-template-columns: repeat(3, minmax(0, 1fr));
  }

  .bills {
    gap: 10px;
  }

  .bill-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
  }

  .bill-list li {
    display: grid;
    grid-template-columns: 150px minmax(0, 1fr) auto;
    align-items: center;
    gap: 12px;
    padding: 8px 0;
    border-top: 1px solid var(--line);
    font-size: 13px;
  }

  .status {
    justify-self: start;
  }

  .reminder-text {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .due {
    white-space: nowrap;
  }

  .head-tools {
    display: flex;
    align-items: center;
    gap: 16px;
    flex-wrap: wrap;
  }

  .failed {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
  }

  .failed p {
    margin: 0;
  }

  .kpi {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .kpi.accent {
    background: var(--accent);
    border-color: var(--accent);
    color: var(--on-accent);
  }

  .big {
    font-size: 24px;
    font-weight: 700;
  }

  @media (max-width: 1279px) {
    .kpis:not(.filtered) {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }

  @media (max-width: 1099px) {
    .kpis.filtered .big {
      font-size: 20px;
    }
  }

  .small {
    font-size: 12px;
  }

  .strong {
    font-weight: 600;
    text-align: right;
  }

  .row-3 {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 16px;
  }

  .span-2 {
    grid-column: span 2;
  }

  .span-3 {
    grid-column: span 3;
  }

  section {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .section-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 12px;
  }

  .legend {
    display: flex;
    gap: 14px;
    font-size: 12px;
    color: var(--muted);
  }

  .legend span {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .legend i {
    width: 10px;
    height: 10px;
    border-radius: 3px;
  }

  .bars {
    height: 240px;
    display: flex;
    gap: 6px;
    align-items: stretch;
  }

  .bar-group {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 6px;
    align-items: center;
    font-size: 11px;
    color: var(--muted);
  }

  .pair {
    flex: 1;
    width: 100%;
    display: flex;
    justify-content: center;
    align-items: flex-end;
    gap: 3px;
    border-bottom: 1px solid var(--line);
  }

  .bar {
    width: clamp(14px, 25%, 28px);
    border-radius: 4px 4px 0 0;
  }

  .worth {
    width: 100%;
    height: 170px;
  }

  .cats {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .cat {
    display: grid;
    grid-template-columns: 120px minmax(0, 1fr) 100px 44px;
    gap: 12px;
    align-items: center;
    font-size: 13px;
  }

  .cat .muted {
    text-align: right;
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
</style>
