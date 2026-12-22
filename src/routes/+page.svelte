<script lang="ts">
  import { api, type BillsBoard, type CategoryMonth, type DateRange, type LineFilter, type NetWorthPart, type NetWorthParts, type YearMonth } from '$lib/api';
  import { activeTripFilter, app, matchesProperty, periodBounds, propertyFilter, scopeKind } from '$lib/app.svelte';
  import BillStatus from '$lib/components/BillStatus.svelte';
  import ExcelExportDialog from '$lib/components/ExcelExportDialog.svelte';
  import FiltersPanel from '$lib/components/FiltersPanel.svelte';
  import ReminderPill from '$lib/components/ReminderPill.svelte';
  import ValueChart from '$lib/components/ValueChart.svelte';
  import { dueText, vehicleAlerts } from '$lib/reminders.svelte';
  import { currentMonth, dateLabel, monthInText, moneyShort, monthLabel, monthShort, percent, shiftMonth, signedMoney, today } from '$lib/format';
  import { errorText, getLocale, intlLocale, t } from '$lib/i18n/index.svelte';
  import { toast } from '$lib/toast.svelte';

  let summaries = $state<YearMonth[]>([]);
  let categoryMonths = $state<CategoryMonth[]>([]);
  let bills = $state<BillsBoard | null>(null);
  let worthParts = $state<NetWorthParts | null>(null);
  let invested = $state<number | null>(null);
  let kpiRow = $state<HTMLDivElement>();
  let filtered = $state(false);
  let loadError = $state('');
  let attempt = $state(0);
  let filtersPanel = $state<ReturnType<typeof FiltersPanel>>();
  let exportRange = $state<DateRange | null>(null);
  const rangeDelay = 150;
  let requestedRange: DateRange | null = null;

  const year = $derived(Number(app.month.slice(0, 4)));
  const bounds = $derived(periodBounds());
  const oneMonth = $derived(bounds.from === bounds.to);
  const yearPeriod = $derived(!app.last12 && !oneMonth);
  const windowFrom = $derived(oneMonth ? shiftMonth(bounds.to, -11) : bounds.from);
  const assetId = $derived(propertyFilter());
  let dateRange = $derived.by<DateRange | null>(() => {
    void bounds.from;
    void bounds.to;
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
  const tripScope = $derived(activeTripFilter());
  const lineFilter = $derived<LineFilter>({ scope: assetId, trip: tripScope, categoryIds: app.categoryFilter, accountIds: app.accountFilter, range: dateRange });

  $effect(() => {
    const from = windowFrom;
    const to = bounds.to;
    const filter = lineFilter;
    const filterOn = filter.scope !== null || filter.trip !== null || filter.categoryIds.length > 0 || filter.accountIds.length > 0 || filter.range !== null;
    void app.version;
    void attempt;
    const delay = filter.range && filter.range !== requestedRange ? rangeDelay : 0;
    requestedRange = filter.range;
    let current = true;

    function load() {
      Promise.all([api.rangeMonths(from, to, filter), api.categoryMonths(from, to, filter)]).then(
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
    app.settings.module_vehicles === '1' && tripScope === null ? vehicleAlerts.reminders.filter((r) => assetId === null || assetId === 'vehicles' || assetId === r.asset_id) : [],
  );
  const reminderCounts = $derived([
    { key: 'dashboard.reminders_overdue', count: reminderAlerts.filter((r) => r.status === 'overdue').length },
    { key: 'dashboard.reminders_upcoming', count: reminderAlerts.filter((r) => r.status === 'upcoming').length },
  ].filter((item) => item.count > 0).map((item) => t(item.key, { count: item.count })).join(', '));

  const vehicleScope = $derived(scopeKind(assetId) === 'vehicle' || scopeKind(assetId) === 'vehicles');
  const billAlerts = $derived(
    (vehicleScope || tripScope !== null ? [] : (bills?.rows ?? []))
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
  const inPeriod = (month: string) => month >= bounds.from && month <= bounds.to;
  const periodRows = $derived(summaries.filter((s) => inPeriod(s.month)));
  const totals = $derived.by(() => {
    const income = periodRows.reduce((a, s) => a + s.income, 0);
    const operating = periodRows.reduce((a, s) => a + s.operating_expenses, 0);
    const capital = periodRows.reduce((a, s) => a + s.capital_expenses, 0);
    return { income, operating, capital, expenses: operating + capital, result: income - operating - capital };
  });
  const savingsRate = $derived(totals.income > 0 ? totals.result / totals.income : null);
  const shownIndex = $derived(Math.max(lastIndex, 0));
  const worthMonth = $derived(bounds.from <= currentMonth() && currentMonth() < bounds.to ? currentMonth() : bounds.to);
  const worthIndex = $derived(Math.max(summaries.findIndex((s) => s.month === worthMonth), 0));
  const periodStart = $derived(summaries.find((s) => s.month === bounds.from));
  const startWorth = $derived((periodStart?.net_worth ?? 0) - (periodStart?.net_worth_change ?? 0));

  const investmentsOn = $derived(app.settings.module_investments === '1');
  const worthDate = $derived([monthEnd(worthMonth), today()].sort()[0]);
  const netWorth = $derived(worthParts && worthParts.date === worthDate ? worthParts.total : (summaries[worthIndex]?.net_worth ?? 0));
  const periodDates = $derived(exportPeriod());

  $effect(() => {
    void app.version;
    const date = worthDate;
    let current = true;
    api.netWorthParts(date).then(
      (parts) => {
        if (current) worthParts = parts;
      },
      (e) => {
        if (!current) return;
        worthParts = null;
        toast.error(errorText(e));
      },
    );
    return () => {
      current = false;
    };
  });

  $effect(() => {
    void app.version;
    const { from, to } = periodDates;
    if (!investmentsOn) {
      invested = null;
      return;
    }
    let current = true;
    api.investedInPeriod(from, to).then(
      (amount) => {
        if (current) invested = amount;
      },
      (e) => {
        if (!current) return;
        invested = null;
        toast.error(errorText(e));
      },
    );
    return () => {
      current = false;
    };
  });

  const showInvested = $derived(!filtered && investmentsOn && invested !== null);

  function overflows(row: HTMLElement) {
    return [...row.querySelectorAll<HTMLElement>('.label, .big')].some((line) => line.scrollWidth > line.clientWidth + 0.5);
  }

  function fitCards() {
    const row = kpiRow;
    if (!row) return;
    let gap = 16;
    let scale = 1;
    row.style.setProperty('--gap', `${gap}px`);
    row.style.setProperty('--fit', '1');
    while (gap > 8 && overflows(row)) {
      gap -= 2;
      row.style.setProperty('--gap', `${gap}px`);
    }
    while (scale > 0.6 && overflows(row)) {
      scale = Math.round((scale - 0.05) * 100) / 100;
      row.style.setProperty('--fit', String(scale));
    }
  }

  $effect(() => {
    void totals;
    void invested;
    void netWorth;
    void showInvested;
    void filtered;
    void app.baseCurrency;
    void getLocale();
    fitCards();
  });

  $effect(() => {
    const row = kpiRow;
    if (!row) return;
    let width = 0;
    const observer = new ResizeObserver(([entry]) => {
      if (Math.abs(entry.contentRect.width - width) < 1) return;
      width = entry.contentRect.width;
      fitCards();
    });
    observer.observe(row);
    document.fonts.ready.then(fitCards);
    return () => observer.disconnect();
  });

  function partAmount(minor: number): string {
    return minor < 0 ? `−${moneyShort(-minor, app.baseCurrency)}` : moneyShort(minor, app.baseCurrency);
  }

  function partName(part: NetWorthPart): string {
    if (part.kind === 'accounts') return part.account_type === 'investment' ? t('net_worth.investment_accounts') : t(`accounts.group.${part.account_type}`);
    if (part.kind === 'lent') return t('loans.list.lent');
    if (part.kind === 'borrowed') return t('loans.list.borrowed');
    if (part.kind === 'properties') return t('nav.properties');
    if (part.kind === 'investments') return t('nav.investments');
    return t(`net_worth.${part.kind}`);
  }

  const worthHistory = $derived(
    summaries
      .slice(0, worthIndex + 1)
      .filter((s) => s.net_worth !== null)
      .map((s) => ({ date: monthEnd(s.month), value: s.net_worth ?? 0 })),
  );
  const historyLabel = $derived(app.last12 ? t('kpi.last_12') : oneMonth ? `${monthShort(windowFrom)} ${windowFrom.slice(0, 4)} – ${monthShort(bounds.to)} ${bounds.to.slice(0, 4)}` : String(year));

  const barMax = $derived(Math.max(1, ...summaries.map((s) => Math.max(s.income, s.operating_expenses + s.capital_expenses))));
  const bars = $derived(
    summaries.map((s) => ({
      label: monthShort(s.month),
      income: Math.max(0, (s.income / barMax) * 100),
      expenses: Math.max(0, ((s.operating_expenses + s.capital_expenses) / barMax) * 100),
      title: `${moneyShort(s.income, app.baseCurrency)} / ${moneyShort(s.operating_expenses + s.capital_expenses, app.baseCurrency)}`,
    })),
  );


  type CategoryTotals = { id: number; name: string; total: number; months: Map<string, number> };

  function categoryTotals(kind: CategoryMonth['kind'], onlyPeriod: boolean): CategoryTotals[] {
    const map = new Map<number, CategoryTotals>();
    for (const row of categoryMonths.filter((c) => c.kind === kind && (!onlyPeriod || inPeriod(c.month)))) {
      const entry = map.get(row.category_id) ?? { id: row.category_id, name: row.name, total: 0, months: new Map() };
      entry.total += row.total;
      entry.months.set(row.month, row.total);
      map.set(row.category_id, entry);
    }
    return [...map.values()].filter((entry) => entry.total > 0).sort((a, b) => b.total - a.total);
  }

  const expenseCategories = $derived(categoryTotals('expense', true));
  const expenseHeat = $derived(categoryTotals('expense', false));
  const incomeHeat = $derived(categoryTotals('income', false));
  const categoryMax = $derived(Math.max(1, ...expenseCategories.map((c) => c.total)));
  const heatMonths = $derived(summaries.slice(0, shownIndex + 1).map((s) => s.month));

  const periodTitle = $derived.by(() => {
    if (rangeMonth) return monthLabel(rangeMonth);
    if (dateRange) return `${dateLabel(dateRange.from)} – ${dateLabel(dateRange.to)}`;
    if (app.last12) return t('kpi.last_12');
    if (oneMonth) return monthLabel(bounds.from);
    return String(year);
  });

  function emptyText(): string {
    if (!filtered) return t('dashboard.empty');
    if (dateRange || !yearPeriod) return t('dashboard.empty_filters_period');
    if (assetId === null || tripScope !== null || app.categoryFilter.length > 0 || app.accountFilter.length > 0) return t('dashboard.empty_filters', { year });
    return t(`dashboard.empty_${scopeKind(assetId)}`, { year });
  }

  function monthEnd(month: string): string {
    const [y, m] = month.split('-').map(Number);
    return new Date(Date.UTC(y, m, 0)).toISOString().slice(0, 10);
  }

  function exportPeriod(): DateRange {
    return dateRange ?? { from: `${bounds.from}-01`, to: monthEnd(bounds.to) };
  }
</script>

{#snippet heatMap(title: string, categories: CategoryTotals[], color: string)}
  <section class="card">
    <div class="section-head">
      <h2>{title}</h2>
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
  <FiltersPanel bind:this={filtersPanel} title="dashboard.filters_dialog" period="{bounds.from}:{bounds.to}" bind:range={dateRange} note="filter.dashboard_note">
    {#snippet bar(filtersButton)}
      <div class="page-head">
        <h1>{t('dashboard.title')}</h1>
        <div class="head-tools">
          {@render filtersButton()}
          <button class="btn" type="button" onclick={() => (exportRange = exportPeriod())}>{t('dashboard.export')}</button>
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
    <div class="kpis" class:filtered class:with-invested={showInvested} bind:this={kpiRow}>
      <div class="card kpi flows">
        <span class="muted label period">{periodTitle}</span>
        <div class="flow-row">
          <div class="flow-pair">
            <div class="flow">
              <span class="muted label">{t('kpi.income')}</span>
              <span class="big num income">{moneyShort(totals.income, app.baseCurrency)}</span>
            </div>
            <div class="flow divided">
              <span class="muted label">{t('kpi.expenses')}</span>
              <span class="big num expense">{moneyShort(totals.expenses, app.baseCurrency)}</span>
              {#if totals.capital > 0}<span class="small muted">{t('dashboard.capex', { amount: moneyShort(totals.capital, app.baseCurrency) })}</span>{/if}
            </div>
          </div>
          <div class="flow">
            <span class="muted label">{t('kpi.result')}</span>
            <span class="big num">{signedMoney(totals.result, app.baseCurrency)}</span>
            <span class="small muted">{t(filtered ? 'dashboard.margin' : 'dashboard.savings_rate', { rate: percent(savingsRate) })}</span>
          </div>
        </div>
      </div>
      {#if showInvested}
        <div class="card kpi">
          <span class="muted label">{t('dashboard.invested')}</span>
          <span class="big num">{signedMoney(invested ?? 0, app.baseCurrency)}</span>
        </div>
      {/if}
      {#if !filtered}
        <div class="card kpi accent">
          <span class="label">{t('kpi.net_worth')}</span>
          <span class="big num">{moneyShort(netWorth, app.baseCurrency)}</span>
          <span class="small">{t(yearPeriod ? 'dashboard.since_start' : 'dashboard.change_period', { amount: signedMoney(netWorth - startWorth, app.baseCurrency) })}</span>
          {#if worthParts && worthParts.date === worthDate}
            <span class="funds">{t('kpi.funds')} <strong class="num">{moneyShort(worthParts.funds, app.baseCurrency)}</strong></span>
          {/if}
        </div>
      {/if}
    </div>
  {/if}

  {#if app.settings.module_properties === '1' && billAlerts.length > 0}
    <section class="card bills" aria-labelledby="dashboard-bills-title">
      <div class="section-head">
        <h2 id="dashboard-bills-title">{t('dashboard.bills_title')}</h2>
        <a href="/properties/bills" class="small">{t('dashboard.bills_all')}</a>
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

  {#if !loadError && summaries.length > 0}
    {#if !filtered && worthParts && worthParts.parts.length > 0 && worthHistory.length > 0}
      <div class="row-2">
        <section class="card" aria-labelledby="net-worth-title">
          <div class="section-head">
            <h2 id="net-worth-title">{t('kpi.net_worth')}</h2>
            <span class="muted small">{t('net_worth.as_of', { date: dateLabel(worthParts.date) })}</span>
          </div>
          <table class="parts">
            <thead>
              <tr>
                <th scope="col">{t('net_worth.part')}</th>
                <th scope="col" class="num">{t('net_worth.amount')}</th>
                <th scope="col" class="num">{t('net_worth.share')}</th>
                <th scope="col" class="num">{t('property.gain')}</th>
              </tr>
            </thead>
            <tbody>
              {#each worthParts.parts as part (`${part.kind}:${part.account_type ?? ''}`)}
                <tr>
                  <th scope="row">{partName(part)}</th>
                  <td class="num" class:expense={part.amount < 0}>{partAmount(part.amount)}</td>
                  <td class="num muted">{part.share === null ? '' : percent(part.share)}</td>
                  <td class="num" class:income={(part.gain ?? 0) > 0} class:expense={(part.gain ?? 0) < 0}>{part.gain === null ? '' : signedMoney(part.gain, app.baseCurrency)}</td>
                </tr>
                {#each part.types as type (type.name)}
                  <tr class="sub">
                    <th scope="row">{type.name || t('net_worth.no_type')}</th>
                    <td class="num muted">{partAmount(type.amount)}</td>
                    <td></td>
                    <td></td>
                  </tr>
                {/each}
              {/each}
            </tbody>
            <tfoot>
              <tr>
                <th scope="row">{t('kpi.net_worth')}</th>
                <td class="num">{partAmount(worthParts.total)}</td>
                <td></td>
                <td></td>
              </tr>
            </tfoot>
          </table>
        </section>
        <ValueChart
          points={worthHistory}
          currency={app.baseCurrency}
          title={t('net_worth.history')}
          aside={historyLabel}
          step={false}
          labelGap={30}
          axisLabel={(date) => monthShort(date.slice(0, 7))}
          label={t('net_worth.history_label', { from: monthLabel(worthHistory[0].date.slice(0, 7)), to: monthLabel(worthHistory[worthHistory.length - 1].date.slice(0, 7)), value: moneyShort(worthHistory[worthHistory.length - 1].value, app.baseCurrency) })}
        />
      </div>
    {/if}

    {#if lastIndex < 0}
      <div class="card empty failed">
        <p>{emptyText()}</p>
        {#if filtered}<button class="btn" type="button" onclick={() => filtersPanel?.clear()}>{t('month.filters_clear')}</button>{/if}
      </div>
    {:else}
      <section class="card">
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

      {#if expenseCategories.length > 0}
        <section class="card">
          <div class="section-head">
            <h2>{(dateRange && !periodLabel) || app.last12 ? t('dashboard.by_category_period') : t('dashboard.by_category', { year: periodLabel ?? (oneMonth ? monthInText(bounds.from) : year) })}</h2>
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

      {/if}

      {#if expenseHeat.length > 0}
        {@render heatMap(t('dashboard.heatmap'), expenseHeat.slice(0, 10), 'var(--expense)')}
      {/if}

      {#if incomeHeat.length > 0}
        {@render heatMap(t('dashboard.heatmap_income'), incomeHeat, 'var(--income)')}
      {/if}
    {/if}
  {/if}
</div>

<style>
  .kpis {
    --fit: 1;
    --gap: 16px;
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    align-items: stretch;
    gap: var(--gap);
  }

  .kpis.with-invested {
    grid-template-columns: repeat(3, minmax(0, 1fr));
  }

  .kpis.filtered {
    grid-template-columns: minmax(0, 1fr);
  }

  @media (max-width: 1099px) {
    .kpis:not(.filtered) {
      grid-template-columns: minmax(0, 1.5fr) minmax(0, 1fr);
    }

    .kpis.with-invested:not(.filtered) {
      grid-template-columns: minmax(0, 1.5fr) minmax(0, 1fr) minmax(0, 1fr);
    }
  }

  .flow-row {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: calc(16px * var(--fit));
  }

  .flow-pair {
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-width: 0;
  }

  .divided {
    padding-top: 8px;
    border-top: 1px solid var(--line);
  }

  .flow {
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-width: 0;
  }

  .period {
    font-weight: 600;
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
    min-width: 0;
    padding-inline: calc(20px * var(--fit));
  }

  .label {
    font-size: calc(14px * max(var(--fit), 0.8));
    white-space: nowrap;
  }

  .kpi.accent {
    background: var(--accent);
    border-color: var(--accent);
    color: var(--on-accent);
  }

  .funds {
    margin-top: 4px;
    padding-top: 8px;
    border-top: 1px solid color-mix(in srgb, var(--on-accent) 35%, transparent);
    font-size: calc(14px * max(var(--fit), 0.8));
  }

  .big {
    font-size: calc(24px * var(--fit));
    font-weight: 700;
    white-space: nowrap;
  }

  @media (max-width: 1099px) {
    .kpis.filtered .big {
      font-size: calc(20px * var(--fit));
    }
  }

  .small {
    font-size: 12px;
  }

  .strong {
    font-weight: 600;
    text-align: right;
  }

  .row-2 {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 16px;
    align-items: start;
  }

  @media (max-width: 1099px) {
    .row-2 {
      grid-template-columns: minmax(0, 1fr);
    }
  }

  .parts {
    width: 100%;
    border-collapse: collapse;
    font-size: 13px;
  }

  .parts th,
  .parts td {
    padding: 6px 4px;
    text-align: left;
    font-weight: 400;
  }

  .parts .num {
    text-align: right;
    white-space: nowrap;
  }

  .parts thead th {
    font-size: 12px;
    color: var(--muted);
    border-bottom: 1px solid var(--line);
  }

  .parts .sub th {
    padding-left: 18px;
    color: var(--muted);
  }

  .parts tfoot th,
  .parts tfoot td {
    font-weight: 700;
    border-top: 1px solid var(--line);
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
