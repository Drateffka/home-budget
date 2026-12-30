<script lang="ts">
  import FigureColumns from '$lib/components/FigureColumns.svelte';
  import { page } from '$app/state';
  import { api, type Asset, type Category, type FuelFill, type FuelSegment, type VehicleDetail, type VehicleLine } from '$lib/api';
  import { app, openQuickAdd, rememberAssetGroups, showPropertyTransactions } from '$lib/app.svelte';
  import { filterInvestments, filterProperties, filterVehicles } from '$lib/properties';
  import { currentMonth, dateLabel, money, moneyShort, monthInText, monthLabel, monthShort, numberText, today } from '$lib/format';
  import { monthlyAverage } from '$lib/averages';
  import { errorText, intlLocale, t } from '$lib/i18n/index.svelte';
  import { toast } from '$lib/toast.svelte';
  import { isVehicle } from '$lib/categoryRules';
  import { costPerKmText, kmText, litresText, periodYears, pluralKey } from '$lib/vehicles';
  import FuelCharts from '$lib/components/FuelCharts.svelte';
  import Icon from '$lib/components/Icon.svelte';
  import VehicleCostChart from '$lib/components/VehicleCostChart.svelte';
  import VehicleEditor from '$lib/components/VehicleEditor.svelte';
  import VehicleReminders from '$lib/components/VehicleReminders.svelte';

  type Period = 'last' | number;

  let asset = $state<Asset | null>(null);
  let detail = $state<VehicleDetail | null>(null);
  let loaded = $state(false);
  let categories = $state<Category[]>([]);
  let period = $state<Period>('last');
  let editorOpen = $state(false);
  let editorOpener: HTMLElement | null = null;
  let remindersEmpty = $state(false);

  const enabled = $derived(app.settings.module_vehicles === '1');
  const assetId = $derived(Number(page.params.id));
  const year = $derived(Number(app.month.slice(0, 4)));
  const startDate = $derived(detail && detail.asset_id === assetId ? detail.start_date : null);
  const periods = $derived<Period[]>(['last', ...periodYears(year, startDate)]);

  $effect(() => {
    if (!periods.includes(period)) period = 'last';
  });
  const endMonth = $derived(period === 'last' ? app.month : `${period}-12`);

  $effect(() => {
    void app.version;
    const id = assetId;
    if (!enabled) return;
    let current = true;
    Promise.all([api.listAssets(true), api.listCategories()]).then(
      ([assets, items]) => {
        if (!current) return;
        rememberAssetGroups(filterProperties(assets), filterVehicles(assets), filterInvestments(assets));
        asset = assets.find((a) => a.id === id && isVehicle(a)) ?? null;
        categories = items;
        loaded = true;
      },
      (e) => {
        if (current) toast.error(errorText(e));
      },
    );
    return () => {
      current = false;
    };
  });

  $effect(() => {
    void app.version;
    const id = assetId;
    const month = endMonth;
    if (!enabled || !Number.isInteger(id)) return;
    let current = true;
    api.vehicleDetail(id, month, today()).then(
      (result) => {
        if (current) detail = result;
      },
      (e) => {
        if (!current) return;
        detail = null;
        toast.error(errorText(e));
      },
    );
    return () => {
      current = false;
    };
  });

  const current = $derived(detail && detail.asset_id === assetId && detail.month === endMonth ? detail : null);
  const lastIndex = $derived(current ? current.months.length - 1 : 0);
  const costRows = $derived(current ? current.rows.filter((row) => row.values.some((v) => v !== 0)) : []);
  const fuelCategory = $derived(categories.find((c) => c.fuel && !c.archived) ?? null);
  const segmentsByEnd = $derived(new Map((current?.fuel.segments ?? []).map((s) => [s.end_line_id, s])));
  const validSegments = $derived((current?.fuel.segments ?? []).filter((s) => s.skipped === null).length);
  const skippedSegments = $derived((current?.fuel.segments ?? []).filter((s) => s.skipped !== null).length);
  const fills = $derived([...(current?.fuel.fills ?? [])].reverse());
  const lastReading = $derived(current?.distance.end?.odometer_km ?? null);
  const otherLines = $derived(
    current
      ? [...current.capital_lines.map((line) => ({ line, income: false })), ...current.income_lines.map((line) => ({ line, income: true }))].sort((a, b) =>
          b.line.date.localeCompare(a.line.date),
        )
      : [],
  );

  function choosePeriod(value: string) {
    period = value === 'last' ? 'last' : Number(value);
  }

  function periodLabel(option: Period) {
    return option === 'last' ? t('vehicles.last_12') : String(option);
  }

  function base(minor: number) {
    return moneyShort(minor, app.baseCurrency);
  }

  function cell(minor: number) {
    if (minor === 0) return '–';
    const units = Math.round(Math.abs(minor) / 100).toLocaleString(intlLocale());
    return minor < 0 ? `−${units}` : units;
  }

  function averageOf(total: number, detail: VehicleDetail) {
    return monthlyAverage(total, detail.months, currentMonth(), detail.active_from, detail.active_to) ?? 0;
  }

  function showYear(months: string[], index: number) {
    return index === 0 || months[index].endsWith('-01');
  }

  function showMonth(month: string) {
    if (asset) showPropertyTransactions(asset.id, month);
  }

  function addExpense(categoryId: number | null) {
    if (asset) openQuickAdd(null, { assetId: asset.id, categoryId });
  }

  function openEditor() {
    editorOpener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    editorOpen = true;
  }

  function closeEditor() {
    editorOpen = false;
    editorOpener?.focus();
    editorOpener = null;
  }

  function segmentText(segment: FuelSegment | undefined) {
    if (!segment) return '–';
    if (segment.skipped) return t(`vehicle.skipped.${segment.skipped}`);
    return segment.consumption === null ? '–' : numberText(segment.consumption, 1);
  }

  function lineName(line: VehicleLine) {
    return line.description || line.category;
  }

  function fillPrice(fill: FuelFill) {
    return fill.price_per_litre === null ? '–' : money(Math.round(fill.price_per_litre), app.baseCurrency, 2);
  }
</script>

<div class="page">
  <a class="back" href="/vehicles"><Icon name="left" size={16} />{t('vehicle.back')}</a>

  {#if !enabled}
    <div class="card notice">
      <p>{t('vehicles.module_off')}</p>
      <a class="btn" href="/settings">{t('properties.open_settings')}</a>
    </div>
  {:else if loaded && !asset}
    <div class="card notice"><p>{t('vehicle.not_found')}</p></div>
  {:else if asset}
    <div class="page-head">
      <div class="title">
        <h1>{asset.archived ? t('tx.vehicle_archived', { name: asset.name }) : asset.name}</h1>
        <div class="chips">
          <span class="chip">{t('vehicles.vehicle')}</span>
          {#if asset.purchase_date}<span class="chip">{t('vehicle.bought', { date: dateLabel(asset.purchase_date) })}</span>{/if}
          <span class="chip">{lastReading === null ? t('vehicle.no_reading') : t('vehicle.last_reading', { value: kmText(lastReading) })}</span>
        </div>
      </div>
      <div class="tools">
        <button class="btn" type="button" onclick={openEditor}><Icon name="edit" size={16} />{t('common.edit')}</button>
        <a class="btn" href="/month" onclick={() => showMonth(endMonth)}><Icon name="month" size={18} stroke={2} />{t('property.show_transactions')}</a>
        {#if !asset.archived}
          <button class="btn primary" type="button" onclick={() => addExpense(null)}><Icon name="plus" size={18} stroke={2} />{t('vehicle.add_expense')}</button>
        {/if}
      </div>
    </div>

    <div class="between">
      <select class="input period-select" aria-label={t('vehicles.period_choice')} value={String(period)} onchange={(e) => choosePeriod(e.currentTarget.value)}>
        {#each periods as option (option)}<option value={String(option)}>{periodLabel(option)}</option>{/each}
      </select>
      {#if current}
        <span class="muted small">{t('vehicle.range', { from: monthLabel(current.months[0]), to: monthInText(current.months[lastIndex]) })}</span>
      {/if}
    </div>

    {#if current}
      <section class="cards" aria-label={t('vehicle.summary')}>
        <div class="card stat">
          <span class="muted">{t('vehicle.running_costs')}</span>
          <strong class="num">{base(current.total_costs)}</strong>
          <span class="muted small">{t(pluralKey('vehicle.months', current.months.length), { count: current.months.length })}</span>
        </div>
        <div class="card stat">
          <span class="muted">{t('vehicle.monthly_average')}</span>
          <strong class="num">{current.avg_months === 0 ? '–' : base(current.average_costs)}</strong>
          <span class="muted small">{t('vehicle.average_of', { count: current.avg_months })}</span>
        </div>
        <div class="card stat">
          <span class="muted">{t('vehicles.cost_per_km')}</span>
          <strong class="num">{costPerKmText(current.cost_per_km, app.baseCurrency)}</strong>
          <span class="muted small">{current.cost_per_km === null ? t('vehicle.needs_readings') : t('vehicle.km_in_period', { value: kmText(current.distance.km) })}</span>
        </div>
        <div class="card stat">
          <span class="muted">{t('vehicle.consumption')}</span>
          <strong class="num">{current.fuel.consumption === null ? '–' : t('vehicle.per_100', { value: numberText(current.fuel.consumption, 1) })}</strong>
          <span class="muted small">{current.fuel.consumption === null ? t('vehicle.needs_fills') : t(pluralKey('vehicle.segments', validSegments), { count: validSegments })}</span>
        </div>
      </section>

      {#if costRows.length > 0}
        <VehicleCostChart months={current.months} rows={costRows} totals={current.costs} currency={app.baseCurrency} />
        <section class="card section" aria-labelledby="vehicle-matrix-title">
          <div class="section-head">
            <h2 id="vehicle-matrix-title">{t('vehicle.matrix_title')}</h2>
          </div>
          <div class="matrix-scroll">
            <table class="matrix figures" aria-labelledby="vehicle-matrix-title">
              <FigureColumns months={current.months.length} />
              <thead>
                <tr>
                  <th scope="col" class="sticky">{t('property.category')}</th>
                  {#each current.months as month, i (month)}
                    <th scope="col" class="num-col">
                      <a class="month-link" href="/month" title={t('property.show_month', { month: monthLabel(month) })} aria-label={t('property.show_month', { month: monthLabel(month) })} onclick={() => showMonth(month)}>
                        <span aria-hidden="true">{monthShort(month)}{#if showYear(current.months, i)}<small>{month.slice(0, 4)}</small>{/if}</span>
                        <span class="visually-hidden">{monthLabel(month)}</span>
                      </a>
                    </th>
                  {/each}
                  <th scope="col" class="num-col total-col summary-cell">{t('property.total')}</th>
                  <th scope="col" class="num-col total-col summary-cell">{t('common.average')}</th>
                </tr>
              </thead>
              <tbody>
                {#each costRows as row (row.category_id)}
                  <tr>
                    <th scope="row" class="sticky">{row.name}</th>
                    {#each row.values as value, i (current.months[i])}<td class="num num-col">{cell(value)}</td>{/each}
                    <td class="num num-col total-col summary-cell">{cell(row.total)}</td>
                    <td class="num num-col total-col summary-cell">{cell(averageOf(row.total, current))}</td>
                  </tr>
                {/each}
                <tr class="subtotal final">
                  <th scope="row" class="sticky summary-cell">{t('property.total')}</th>
                  {#each current.costs as value, i (current.months[i])}<td class="num num-col summary-cell">{cell(value)}</td>{/each}
                  <td class="num num-col total-col summary-cell">{cell(current.total_costs)}</td>
                  <td class="num num-col total-col summary-cell">{cell(averageOf(current.total_costs, current))}</td>
                </tr>
              </tbody>
            </table>
          </div>
        </section>
      {/if}

      {#if current.fuel.fills.length === 0}
        <section class="card fuel-empty" aria-labelledby="vehicle-fuel-empty-title">
          <span class="empty-icon"><Icon name="vehicle" size={26} /></span>
          <div class="fuel-empty-text">
            <h2 id="vehicle-fuel-empty-title">{t('vehicle.fuel_empty_title')}</h2>
            <p class="muted">{t('vehicle.fuel_empty_text')}</p>
          </div>
          {#if !asset.archived}
            <button class="btn primary" type="button" onclick={() => addExpense(fuelCategory?.id ?? null)}>{t('vehicle.add_fill')}</button>
          {/if}
        </section>
      {:else}
        <FuelCharts fuel={current.fuel} months={current.months} currency={app.baseCurrency} readings={current.readings} />

        <section class="card section" aria-labelledby="vehicle-fills-title">
          <div class="section-head">
            <h2 id="vehicle-fills-title">{t('vehicle.fills_title')}</h2>
          </div>
          <div class="matrix-scroll">
            <table class="list" aria-labelledby="vehicle-fills-title">
              <thead>
                <tr>
                  <th scope="col">{t('property.date')}</th>
                  <th scope="col" class="num-col">{t('vehicle.litres')}</th>
                  <th scope="col" class="num-col">{t('vehicle.price')}</th>
                  <th scope="col" class="num-col">{t('property.amount')}</th>
                  <th scope="col" class="num-col">{t('vehicle.odometer')}</th>
                  <th scope="col">{t('vehicle.fill_kind')}</th>
                  <th scope="col" class="num-col">{t('vehicle.segment')}</th>
                </tr>
              </thead>
              <tbody>
                {#each fills as fill (fill.line_id)}
                  {@const segment = segmentsByEnd.get(fill.line_id)}
                  <tr>
                    <td class="num">{dateLabel(fill.date)}</td>
                    <td class="num num-col">{litresText(fill.litres)}</td>
                    <td class="num num-col">{fillPrice(fill)}</td>
                    <td class="num num-col">{fill.base_amount === null ? '–' : money(fill.base_amount, app.baseCurrency)}</td>
                    <td class="num num-col">
                      {kmText(fill.odometer_km)}
                      {#if fill.lower_reading}<span class="pill warn">{t('vehicle.lower_reading')}</span>{/if}
                    </td>
                    <td>{#if fill.full_tank}<span class="pill">{t('vehicle.full_tank')}</span>{:else}<span class="muted">{t('vehicle.partial')}</span>{/if}</td>
                    <td class="num num-col" class:muted={segment?.skipped}>{segmentText(segment)}</td>
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
          {#if skippedSegments > 0}
            <p class="muted small note">{t(pluralKey('vehicle.skipped_note', skippedSegments), { count: skippedSegments })}</p>
          {/if}
        </section>
      {/if}

      <div class="pair" class:two-up={costRows.length === 0 && remindersEmpty}>
        <VehicleReminders assetId={asset.id} vehicleName={asset.name} archived={asset.archived} bind:empty={remindersEmpty} />
        {#if costRows.length === 0}
          <section class="card empty-card" aria-labelledby="vehicle-no-costs-title">
            <h2 id="vehicle-no-costs-title">{t('vehicle.no_costs_title')}</h2>
            <p class="muted">{t('vehicle.no_costs_text')}</p>
          </section>
        {/if}
      </div>

      {#if otherLines.length > 0}
        <section class="card section" aria-labelledby="vehicle-other-title">
          <div class="section-head">
            <h2 id="vehicle-other-title">{t('vehicle.other_title')}</h2>
          </div>
          <table class="list" aria-labelledby="vehicle-other-title">
            <tbody>
              {#each otherLines as { line, income } (line.line_id)}
                <tr>
                  <th scope="row">
                    <span class="line-name">{lineName(line)}</span>
                    <span class="muted small block">{dateLabel(line.date)} · {income ? t('vehicle.income_line') : t('vehicle.capital_line')}</span>
                  </th>
                  <td class="num num-col" class:income>{income ? `+${base(line.amount)}` : base(line.amount)}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        </section>
      {/if}
    {/if}
  {/if}
</div>

{#if editorOpen && asset}
  <VehicleEditor vehicle={asset} onclose={closeEditor} />
{/if}

<style>
  .period-select {
    width: auto;
  }

  .visually-hidden {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip: rect(0 0 0 0);
    white-space: nowrap;
  }

  .back {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    align-self: flex-start;
    font-size: 13px;
    font-weight: 600;
    color: var(--accent-ink);
    text-decoration: none;
  }

  .back:hover {
    text-decoration: underline;
  }

  .tools {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }

  .tools a {
    text-decoration: none;
  }

  .title {
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-width: 0;
  }

  .title h1 {
    overflow-wrap: anywhere;
  }

  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }

  .chip,
  .pill {
    display: inline-flex;
    align-items: center;
    padding: 2px 8px;
    border-radius: 999px;
    font-size: 12px;
    background: var(--surface-2);
    color: var(--muted);
    white-space: nowrap;
  }

  .pill {
    font-size: 11px;
    font-weight: 600;
    background: var(--accent-soft);
    color: var(--accent-ink);
  }

  .pill.warn {
    margin-left: 6px;
    background: var(--warn-bg);
    color: var(--warn-fg);
  }

  .between {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    flex-wrap: wrap;
  }

  .month-link {
    color: inherit;
    text-decoration: none;
  }

  .month-link:hover {
    color: var(--accent-ink);
    text-decoration: underline;
  }

  .notice {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    flex-wrap: wrap;
  }

  .notice p {
    margin: 0;
  }

  .notice a {
    text-decoration: none;
  }

  .cards {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(150px, 1fr));
    gap: 12px;
  }

  .stat {
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
    container-type: inline-size;
  }

  .stat strong {
    font-size: clamp(16px, 13cqi, 22px);
    white-space: normal;
    overflow-wrap: anywhere;
  }

  .small {
    font-size: 12px;
  }

  .block {
    display: block;
  }

  .section {
    display: flex;
    flex-direction: column;
    gap: 10px;
    min-width: 0;
  }

  .section-head {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    gap: 12px;
    flex-wrap: wrap;
  }

  h2 {
    font-size: 16px;
  }

  .note {
    margin: 0;
    line-height: 1.5;
  }

  .fuel-empty,
  .empty-card {
    display: flex;
    flex-direction: column;
    align-items: center;
    text-align: center;
    gap: 10px;
  }

  .fuel-empty-text {
    display: flex;
    flex-direction: column;
    gap: 6px;
    max-width: 560px;
  }

  .fuel-empty-text p,
  .empty-card p {
    margin: 0;
    font-size: 13px;
    line-height: 1.5;
  }

  .pair {
    display: grid;
    gap: 16px;
  }

  .pair.two-up {
    grid-template-columns: repeat(auto-fit, minmax(300px, 1fr));
  }

  .empty-icon {
    display: grid;
    place-items: center;
    width: 48px;
    height: 48px;
    border-radius: 50%;
    background: var(--accent-soft);
    color: var(--accent-ink);
  }

  .matrix-scroll {
    position: relative;
    overflow-x: auto;
    margin: 0 -8px;
  }

  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 13px;
  }

  thead th {
    padding: 8px;
    text-align: left;
    font-size: 12px;
    font-weight: 600;
    color: var(--muted);
    vertical-align: bottom;
  }

  thead th small {
    display: block;
    font-size: 10px;
    font-weight: 500;
  }

  tbody tr {
    border-top: 1px solid var(--line);
  }

  tbody th,
  tbody td {
    padding: 8px;
    vertical-align: middle;
  }

  tbody th {
    text-align: left;
    font-weight: 500;
  }

  .matrix th.sticky {
    position: sticky;
    left: 0;
    z-index: 1;
    background: var(--surface);
    min-width: 130px;
    max-width: 180px;
    overflow-wrap: anywhere;
  }

  .matrix td {
    min-width: 52px;
  }

  .matrix .total-col {
    font-weight: 700;
    padding-left: 12px;
  }

  .final {
    border-top: 2px solid var(--line);
  }

  .num {
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }

  .num-col {
    text-align: right;
  }

  .line-name {
    font-weight: 600;
    overflow-wrap: anywhere;
  }
</style>
