<script lang="ts">
  import { api, type BillTrend, type PropertyScope } from '$lib/api';
  import { app, matchesProperty } from '$lib/app.svelte';
  import { money, moneyShort, monthLabel, monthShort } from '$lib/format';
  import { t } from '$lib/i18n/index.svelte';

  let { assetId }: { assetId: PropertyScope } = $props();

  const periodOptions = [12, 24];
  const dashes = ['', '7 4', '2 3', '9 3 2 3', '', '7 4'];
  const shapes = ['circle', 'square', 'triangle', 'diamond', 'ring', 'box'];
  const height = 240;
  const pad = { top: 12, right: 16, bottom: 40, left: 72 };

  let trend = $state<BillTrend | null>(null);
  let period = $state(12);
  let chosen = $state<number | null>(null);
  let tableOpen = $state(false);
  let width = $state(640);
  let hover = $state<number | null>(null);

  $effect(() => {
    void app.version;
    const month = app.month;
    const count = period;
    let current = true;
    api.billTrend(month, count).then((result) => {
      if (current) trend = result;
    });
    return () => {
      current = false;
    };
  });

  const visible = $derived((trend?.series ?? []).filter((s) => matchesProperty(assetId, s.asset_id)));
  const categories = $derived((trend?.categories ?? []).filter((c) => visible.some((s) => s.category_id === c.category_id)));
  const categoryId = $derived(categories.some((c) => c.category_id === chosen) ? chosen : (categories[0]?.category_id ?? null));
  const categoryName = $derived(categories.find((c) => c.category_id === categoryId)?.category_name ?? '');
  const months = $derived(trend?.months ?? []);
  const styleSlots = $derived([...new Set((trend?.series ?? []).map((s) => s.asset_id))].sort((a, b) => a - b));
  const lines = $derived.by(() =>
    (trend?.series ?? [])
      .filter((s) => s.category_id === categoryId && matchesProperty(assetId, s.asset_id))
      .map((s) => {
        const rank = styleSlots.indexOf(s.asset_id);
        const slot = rank % 6;
        const variant = (slot + Math.floor(rank / 6)) % 6;
        return { ...s, color: `var(--series-${slot + 1})`, dash: dashes[variant], shape: shapes[variant] };
      }),
  );
  const hasPayments = $derived(lines.some((s) => s.values.some((v) => v !== null)));

  const plotWidth = $derived(Math.max(width - pad.left - pad.right, 80));
  const plotHeight = height - pad.top - pad.bottom;
  const scale = $derived.by(() => {
    const max = Math.max(0, ...lines.flatMap((s) => s.values.map((v) => v ?? 0)));
    const raw = Math.max(max, 100) / 4;
    const power = 10 ** Math.floor(Math.log10(raw));
    const fraction = raw / power;
    const step = (fraction <= 1 ? 1 : fraction <= 2 ? 2 : fraction <= 5 ? 5 : 10) * power;
    return { step, top: step * 4 };
  });
  const ticks = $derived([0, 1, 2, 3, 4].map((i) => i * scale.step));

  function x(index: number) {
    return pad.left + (months.length > 1 ? (index * plotWidth) / (months.length - 1) : plotWidth / 2);
  }

  function y(value: number) {
    return pad.top + plotHeight - (value / scale.top) * plotHeight;
  }

  function points(values: (number | null)[]) {
    return values.flatMap((value, index) => (value === null ? [] : [{ index, value, x: x(index), y: y(value) }]));
  }

  function path(values: (number | null)[]) {
    return points(values)
      .map((p, i) => `${i === 0 ? 'M' : 'L'} ${p.x.toFixed(1)} ${p.y.toFixed(1)}`)
      .join(' ');
  }

  function marker(shape: string, cx: number, cy: number) {
    const r = 4.5;
    if (shape === 'square' || shape === 'box') return `M ${cx - r} ${cy - r} h ${2 * r} v ${2 * r} h ${-2 * r} Z`;
    if (shape === 'triangle') return `M ${cx} ${cy - r - 1} L ${cx + r + 1} ${cy + r} L ${cx - r - 1} ${cy + r} Z`;
    if (shape === 'diamond') return `M ${cx} ${cy - r - 1} L ${cx + r + 1} ${cy} L ${cx} ${cy + r + 1} L ${cx - r - 1} ${cy} Z`;
    return `M ${cx - r} ${cy} a ${r} ${r} 0 1 0 ${2 * r} 0 a ${r} ${r} 0 1 0 ${-2 * r} 0`;
  }

  function hollow(shape: string) {
    return shape === 'ring' || shape === 'box';
  }

  function showLabel(index: number) {
    return months.length <= 12 || index % 2 === (months.length - 1) % 2;
  }

  function showYear(index: number) {
    if (!showLabel(index)) return false;
    const previous = index - (months.length <= 12 ? 1 : 2);
    return previous < 0 || months[previous].slice(0, 4) !== months[index].slice(0, 4);
  }

  function base(minor: number) {
    return moneyShort(minor, app.baseCurrency);
  }

  function exact(value: number | null) {
    return value === null ? '–' : money(value, app.baseCurrency);
  }

  function track(event: PointerEvent) {
    const box = (event.currentTarget as SVGSVGElement).getBoundingClientRect();
    const position = event.clientX - box.left - pad.left;
    if (months.length === 0) return;
    const index = months.length > 1 ? Math.round((position / plotWidth) * (months.length - 1)) : 0;
    hover = Math.min(Math.max(index, 0), months.length - 1);
  }

  const title = $derived(t('bills.trend_chart_title', { bill: categoryName }));
  const description = $derived(
    months.length
      ? t('bills.trend_chart_desc', {
          from: monthLabel(months[0]),
          to: monthLabel(months[months.length - 1]),
          currency: app.baseCurrency,
          properties: lines.map((s) => s.asset_name).join(', '),
        })
      : '',
  );
  const tooltipLeft = $derived(hover === null ? 0 : Math.min(Math.max(x(hover) + 12, 0), Math.max(width - 200, 0)));
</script>

<section class="card trend" aria-labelledby="bills-trend-title">
  <div class="section-head">
    <h2 id="bills-trend-title">{t('bills.trend_title')}</h2>
    <div class="segmented" role="group" aria-label={t('bills.trend_period')}>
      {#each periodOptions as option (option)}
        <button type="button" aria-pressed={period === option} onclick={() => (period = option)}>{t('bills.trend_months', { count: option })}</button>
      {/each}
    </div>
  </div>

  {#if trend}
    {#if categories.length === 0}
      <p class="muted note">{t('bills.trend_empty')}</p>
    {:else}
      <div class="controls">
        <label class="field">
          <span>{t('bills.trend_category')}</span>
          <select class="input" value={categoryId} onchange={(e) => (chosen = Number(e.currentTarget.value))}>
            {#each categories as category (category.category_id)}
              <option value={category.category_id}>{category.category_name}</option>
            {/each}
          </select>
        </label>
        <p class="muted small note">{t('bills.trend_hint', { currency: app.baseCurrency })}</p>
      </div>

      <ul class="legend" aria-label={t('bills.trend_legend')}>
        {#each lines as line (line.asset_id)}
          <li>
            <svg width="34" height="14" aria-hidden="true">
              <line x1="2" y1="7" x2="32" y2="7" stroke={line.color} stroke-width="2" stroke-dasharray={line.dash} />
              <path d={marker(line.shape, 17, 7)} fill={hollow(line.shape) ? 'var(--surface)' : line.color} stroke={line.color} stroke-width="2" />
            </svg>
            {line.asset_name}
          </li>
        {/each}
      </ul>

      {#if !hasPayments}
        <p class="muted note">{t('bills.trend_no_payments')}</p>
      {:else}
        <div class="chart" bind:clientWidth={width}>
          <svg {width} {height} role="img" aria-labelledby="bills-trend-chart-title" aria-describedby="bills-trend-chart-desc" onpointermove={track} onpointerleave={() => (hover = null)}>
            <title id="bills-trend-chart-title">{title}</title>
            <desc id="bills-trend-chart-desc">{description}</desc>
            {#each ticks as tick (tick)}
              <line class="grid" class:base-line={tick === 0} x1={pad.left} x2={pad.left + plotWidth} y1={y(tick)} y2={y(tick)} />
              <text class="axis" x={pad.left - 8} y={y(tick) + 4} text-anchor="end">{base(tick)}</text>
            {/each}
            {#each months as month, i (month)}
              {#if showLabel(i)}
                <text class="axis" x={x(i)} y={pad.top + plotHeight + 18} text-anchor="middle">{monthShort(month)}</text>
              {/if}
              {#if showYear(i)}
                <text class="axis" x={x(i)} y={pad.top + plotHeight + 32} text-anchor="middle">{month.slice(0, 4)}</text>
              {/if}
            {/each}
            {#if hover !== null}
              <line class="crosshair" x1={x(hover)} x2={x(hover)} y1={pad.top} y2={pad.top + plotHeight} />
            {/if}
            {#each lines as line (line.asset_id)}
              <path d={path(line.values)} fill="none" stroke={line.color} stroke-width="2" stroke-dasharray={line.dash} stroke-linejoin="round" />
              {#each points(line.values) as point (point.index)}
                <path d={marker(line.shape, point.x, point.y)} fill={hollow(line.shape) ? 'var(--surface)' : line.color} stroke={line.color} stroke-width="2" class="marker" />
              {/each}
            {/each}
          </svg>
          {#if hover !== null}
            <div class="tooltip" style:left="{tooltipLeft}px" aria-hidden="true">
              <strong>{monthLabel(months[hover])}</strong>
              {#each lines as line (line.asset_id)}
                <span class="tip-row">
                  <svg width="12" height="12"><path d={marker(line.shape, 6, 6)} fill={hollow(line.shape) ? 'var(--surface)' : line.color} stroke={line.color} stroke-width="2" /></svg>
                  {line.asset_name}<span class="num tip-value">{line.values[hover] === null ? '–' : base(line.values[hover] ?? 0)}</span>
                </span>
              {/each}
            </div>
          {/if}
        </div>
      {/if}

      <div>
        <button class="btn ghost" type="button" aria-expanded={tableOpen} aria-controls="bills-trend-table" onclick={() => (tableOpen = !tableOpen)}>
          {tableOpen ? t('bills.trend_hide_table') : t('bills.trend_show_table')}
        </button>
      </div>
      <div id="bills-trend-table" class="table-scroll" hidden={!tableOpen}>
        {#if tableOpen}
          <table>
            <caption>{title}</caption>
            <thead>
              <tr>
                <th scope="col">{t('bills.trend_col_month')}</th>
                {#each lines as line (line.asset_id)}<th scope="col" class="num-col">{line.asset_name}</th>{/each}
              </tr>
            </thead>
            <tbody>
              {#each months as month, i (month)}
                <tr>
                  <th scope="row">{monthLabel(month)}</th>
                  {#each lines as line (line.asset_id)}<td class="num num-col">{exact(line.values[i])}</td>{/each}
                </tr>
              {/each}
            </tbody>
          </table>
        {/if}
      </div>
    {/if}
  {/if}
</section>

<style>
  .trend {
    display: flex;
    flex-direction: column;
    gap: 12px;
    min-width: 0;
  }

  .section-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 12px;
    flex-wrap: wrap;
  }

  .segmented button {
    white-space: nowrap;
  }

  .controls {
    display: flex;
    align-items: flex-end;
    gap: 16px;
    flex-wrap: wrap;
  }

  .controls .field {
    min-width: 200px;
  }

  .note {
    margin: 0;
    line-height: 1.5;
    flex: 1;
    min-width: 220px;
  }

  .small {
    font-size: 12px;
  }

  .legend {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-wrap: wrap;
    gap: 6px 18px;
    font-size: 13px;
  }

  .legend li {
    display: inline-flex;
    align-items: center;
    gap: 8px;
  }

  .chart {
    position: relative;
    width: 100%;
    min-width: 0;
  }

  .chart svg {
    display: block;
  }

  .grid {
    stroke: var(--line);
    stroke-width: 1;
  }

  .grid.base-line {
    stroke: var(--muted);
  }

  .crosshair {
    stroke: var(--muted);
    stroke-width: 1;
    stroke-dasharray: 3 3;
  }

  .axis {
    fill: var(--muted);
    font-size: 11px;
  }

  .marker {
    paint-order: stroke;
  }

  .tooltip {
    position: absolute;
    top: 0;
    width: 200px;
    padding: 8px 10px;
    border: 1px solid var(--line);
    border-radius: var(--radius-s);
    background: var(--surface);
    color: var(--ink);
    font-size: 12px;
    display: flex;
    flex-direction: column;
    gap: 4px;
    pointer-events: none;
    box-shadow: 0 4px 12px rgba(0, 0, 0, 0.12);
  }

  .tip-row {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .tip-row svg {
    flex-shrink: 0;
  }

  .tip-value {
    margin-left: auto;
    font-weight: 600;
  }

  .table-scroll {
    overflow-x: auto;
  }

  .table-scroll[hidden] {
    display: none;
  }

  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 13px;
  }

  caption {
    text-align: left;
    font-weight: 600;
    padding-bottom: 8px;
  }

  th,
  td {
    padding: 6px 8px;
    text-align: left;
  }

  thead th {
    font-size: 12px;
    color: var(--muted);
    font-weight: 600;
  }

  tbody tr {
    border-top: 1px solid var(--line);
  }

  tbody th {
    font-weight: 500;
  }

  .num-col {
    text-align: right;
    white-space: nowrap;
  }
</style>
