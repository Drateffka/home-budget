<script lang="ts">
  import { api, type BillsBoard, type CategoryMonth, type MonthSummary } from '$lib/api';
  import { app, matchesProperty, propertyFilter } from '$lib/app.svelte';
  import BillStatus from '$lib/components/BillStatus.svelte';
  import PropertyFilter from '$lib/components/PropertyFilter.svelte';
  import { dateLabel, moneyShort, monthLabel, monthShort, percent, signedMoney, today } from '$lib/format';
  import { intlLocale, t } from '$lib/i18n/index.svelte';

  let summaries = $state<MonthSummary[]>([]);
  let categoryMonths = $state<CategoryMonth[]>([]);
  let bills = $state<BillsBoard | null>(null);

  const year = $derived(Number(app.month.slice(0, 4)));
  const assetId = $derived(propertyFilter());
  const filtered = $derived(assetId !== null);

  $effect(() => {
    const y = year;
    const asset = assetId;
    void app.version;
    let current = true;
    Promise.all([api.yearSummary(y, asset), api.categoryMonths(`${y}-01`, `${y}-12`, asset)]).then(([s, c]) => {
      if (!current) return;
      summaries = s;
      categoryMonths = c;
    });
    return () => {
      current = false;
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
    api.billsBoard(month, 1, today()).then((board) => {
      if (current) bills = board;
    });
    return () => {
      current = false;
    };
  });

  const billAlerts = $derived(
    (bills?.rows ?? [])
      .filter((row) => matchesProperty(assetId, row.asset_id))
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
  const netWorth = $derived(summaries[shownIndex]?.net_worth ?? 0);
  const yearStartWorth = $derived(summaries.length ? summaries[0].net_worth - summaries[0].net_worth_change : 0);

  const barMax = $derived(Math.max(1, ...summaries.map((s) => Math.max(s.income, s.operating_expenses + s.capital_expenses))));
  const bars = $derived(
    summaries.map((s) => ({
      label: monthShort(s.month),
      income: (s.income / barMax) * 100,
      expenses: ((s.operating_expenses + s.capital_expenses) / barMax) * 100,
      title: `${moneyShort(s.income, app.baseCurrency)} / ${moneyShort(s.operating_expenses + s.capital_expenses, app.baseCurrency)}`,
    })),
  );

  const worthPoints = $derived(summaries.slice(0, shownIndex + 1).map((s) => s.net_worth));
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

  const expenseCategories = $derived.by(() => {
    const map = new Map<number, { name: string; total: number; months: Map<string, number> }>();
    for (const row of categoryMonths.filter((c) => c.kind === 'expense')) {
      const entry = map.get(row.category_id) ?? { name: row.name, total: 0, months: new Map() };
      entry.total += row.total;
      entry.months.set(row.month, row.total);
      map.set(row.category_id, entry);
    }
    return [...map.values()].sort((a, b) => b.total - a.total);
  });
  const categoryMax = $derived(Math.max(1, ...expenseCategories.map((c) => c.total)));
  const heatMonths = $derived(summaries.slice(0, shownIndex + 1).map((s) => s.month));
</script>

<div class="page">
  <div class="page-head">
    <h1>{t('dashboard.title')}</h1>
    <div class="head-tools">
      <PropertyFilter note="filter.dashboard_note" anyPropertyLabel="filter.only_properties" />
      <span class="muted">{t('dashboard.year', { year })}</span>
    </div>
  </div>

  <div class="kpis" class:filtered>
    <div class="card kpi">
      <span class="muted">{t('dashboard.income_year', { year })}</span>
      <span class="big num income">{moneyShort(totals.income, app.baseCurrency)}</span>
      <span class="small muted">{t('dashboard.avg', { amount: moneyShort(totals.avgIncome, app.baseCurrency) })}</span>
    </div>
    <div class="card kpi">
      <span class="muted">{t('dashboard.expenses_year', { year })}</span>
      <span class="big num expense">{moneyShort(totals.expenses, app.baseCurrency)}</span>
      <span class="small muted">
        {t('dashboard.avg', { amount: moneyShort(totals.avgExpenses, app.baseCurrency) })}
        {#if totals.capital > 0}<br />{t('dashboard.capex', { amount: moneyShort(totals.capital, app.baseCurrency) })}{/if}
      </span>
    </div>
    <div class="card kpi">
      <span class="muted">{t('dashboard.result_year')}</span>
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

  {#if active.length === 0}
    <div class="card empty">{filtered ? t(assetId === 'any' ? 'dashboard.empty_properties' : 'dashboard.empty_property', { year }) : t('dashboard.empty')}</div>
  {:else}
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

    <div class="row-2">
      <section class="card">
        <div class="section-head">
          <h2>{t('dashboard.by_category', { year })}</h2>
          <span class="muted small">{t('dashboard.share')}</span>
        </div>
        <div class="cats">
          {#each expenseCategories as category (category.name)}
            <div class="cat">
              <span>{category.name}</span>
              <div class="bar-track"><div class="bar-fill" style:width="{(category.total / categoryMax) * 100}%" style:background="var(--expense)"></div></div>
              <span class="num strong">{moneyShort(category.total, app.baseCurrency)}</span>
              <span class="num muted">{percent(totals.expenses ? category.total / totals.expenses : null)}</span>
            </div>
          {/each}
        </div>
      </section>

      <section class="card">
        <div class="section-head">
          <h2>{t('dashboard.heatmap')}</h2>
          <span class="muted small">{t('dashboard.heatmap_hint')}</span>
        </div>
        <div class="heat-scroll">
          <table class="heat">
            <thead>
              <tr>
                <th></th>
                {#each heatMonths as month (month)}<th>{monthShort(month)}</th>{/each}
              </tr>
            </thead>
            <tbody>
              {#each expenseCategories.slice(0, 10) as category (category.name)}
                {@const values = heatMonths.map((m) => category.months.get(m) ?? 0)}
                {@const max = Math.max(1, ...values)}
                <tr>
                  <th scope="row">{category.name}</th>
                  {#each values as value, i (heatMonths[i])}
                    {@const share = Math.round(8 + (value / max) * 80)}
                    <td
                      class="num"
                      title={moneyShort(value, app.baseCurrency)}
                      style:background="color-mix(in srgb, var(--expense) {value ? share : 0}%, var(--surface))"
                      style:color={share > 50 ? 'var(--surface)' : 'var(--ink)'}
                    >{value ? Math.round(value / 100).toLocaleString(intlLocale()) : '–'}</td>
                  {/each}
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
      </section>
    </div>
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

  .due {
    white-space: nowrap;
  }

  .head-tools {
    display: flex;
    align-items: flex-start;
    gap: 16px;
    flex-wrap: wrap;
  }

  .head-tools > .muted {
    line-height: 34px;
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

  .row-2 {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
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
    white-space: nowrap;
    padding-right: 8px;
  }

  .heat td {
    height: 30px;
    min-width: 40px;
    border-radius: 6px;
    text-align: center;
  }
</style>
