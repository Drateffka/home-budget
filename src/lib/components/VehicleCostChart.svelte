<script lang="ts">
  import { moneyShort, monthLabel, monthShort } from '$lib/format';
  import { t } from '$lib/i18n/index.svelte';
  import { hollow, marker, niceTicks, seriesStyle } from '$lib/lineChart';

  type Row = { category_id: number; name: string; values: number[] };

  let { months, rows, totals, currency }: { months: string[]; rows: Row[]; totals: number[]; currency: string } = $props();

  const height = 240;
  const pad = { top: 12, right: 16, bottom: 40, left: 72 };

  let width = $state(640);
  let hover = $state<number | null>(null);

  const lines = $derived(rows.map((row, rank) => ({ ...row, ...seriesStyle(rank) })));
  const plotWidth = $derived(Math.max(width - pad.left - pad.right, 80));
  const plotHeight = height - pad.top - pad.bottom;
  const ticks = $derived(niceTicks(rows.flatMap((row) => row.values)));
  const bottom = $derived(ticks[0]);
  const top = $derived(ticks[ticks.length - 1]);
  const tooltipWidth = 220;
  const tooltipLeft = $derived(hover === null ? 0 : Math.min(Math.max(x(hover) + 12, 0), Math.max(width - tooltipWidth, 0)));

  function x(index: number) {
    return pad.left + (months.length > 1 ? (index * plotWidth) / (months.length - 1) : plotWidth / 2);
  }

  function y(value: number) {
    return pad.top + plotHeight - ((value - bottom) / (top - bottom)) * plotHeight;
  }

  function path(values: number[]) {
    return values.map((value, index) => `${index === 0 ? 'M' : 'L'} ${x(index).toFixed(1)} ${y(value).toFixed(1)}`).join(' ');
  }

  function showLabel(index: number) {
    return months.length <= 12 || index % 2 === (months.length - 1) % 2;
  }

  function showYear(index: number) {
    if (!showLabel(index)) return false;
    const previous = index - (months.length <= 12 ? 1 : 2);
    return previous < 0 || months[previous].slice(0, 4) !== months[index].slice(0, 4);
  }

  function amount(minor: number) {
    return minor === 0 ? '–' : moneyShort(minor, currency);
  }

  function track(event: PointerEvent) {
    if (months.length === 0) return;
    const box = (event.currentTarget as SVGSVGElement).getBoundingClientRect();
    const position = event.clientX - box.left - pad.left;
    const index = months.length > 1 ? Math.round((position / plotWidth) * (months.length - 1)) : 0;
    hover = Math.min(Math.max(index, 0), months.length - 1);
  }
</script>

<section class="card chart-card" aria-labelledby="vehicle-chart-title">
  <h2 id="vehicle-chart-title">{t('vehicle.chart_title')}</h2>
  <ul class="legend" aria-label={t('vehicle.chart_legend')}>
    {#each lines as line (line.category_id)}
      <li>
        <svg width="34" height="14" aria-hidden="true">
          <line x1="2" y1="7" x2="32" y2="7" stroke={line.color} stroke-width="2" stroke-dasharray={line.dash} />
          <path d={marker(line.shape, 17, 7)} fill={hollow(line.shape) ? 'var(--surface)' : line.color} stroke={line.color} stroke-width="2" />
        </svg>
        {line.name}
      </li>
    {/each}
  </ul>
  <div class="chart" bind:clientWidth={width}>
    <svg {width} {height} role="img" aria-labelledby="vehicle-chart-svg-title" aria-describedby="vehicle-chart-svg-desc" onpointermove={track} onpointerleave={() => (hover = null)}>
      <title id="vehicle-chart-svg-title">{t('vehicle.chart_title')}</title>
      <desc id="vehicle-chart-svg-desc">
        {months.length ? t('vehicle.chart_desc', { from: monthLabel(months[0]), to: monthLabel(months[months.length - 1]), currency, categories: rows.map((row) => row.name).join(', ') }) : ''}
      </desc>
      {#each ticks as tick (tick)}
        <line class="grid" class:base-line={tick === 0} x1={pad.left} x2={pad.left + plotWidth} y1={y(tick)} y2={y(tick)} />
        <text class="axis" x={pad.left - 8} y={y(tick) + 4} text-anchor="end">{moneyShort(tick, currency)}</text>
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
      {#each lines as line (line.category_id)}
        <path d={path(line.values)} fill="none" stroke={line.color} stroke-width="2" stroke-dasharray={line.dash} stroke-linejoin="round" />
        {#each line.values as value, i (months[i])}
          {#if value !== 0}
            <path class="marker" d={marker(line.shape, x(i), y(value))} fill={hollow(line.shape) ? 'var(--surface)' : line.color} stroke={line.color} stroke-width="2" />
          {/if}
        {/each}
      {/each}
    </svg>
    {#if hover !== null}
      <div class="tooltip" style:left="{tooltipLeft}px" style:width="{tooltipWidth}px" aria-hidden="true">
        <strong>{monthLabel(months[hover])}</strong>
        {#each lines as line (line.category_id)}
          <span class="tip-row">
            <svg width="12" height="12"><path d={marker(line.shape, 6, 6)} fill={hollow(line.shape) ? 'var(--surface)' : line.color} stroke={line.color} stroke-width="2" /></svg>
            <span class="tip-name">{line.name}</span><span class="num tip-value">{amount(line.values[hover])}</span>
          </span>
        {/each}
        <span class="tip-row sum">{t('property.total')}<span class="num tip-value">{amount(totals[hover])}</span></span>
      </div>
    {/if}
  </div>
</section>

<style>
  .chart-card {
    display: flex;
    flex-direction: column;
    gap: 12px;
    min-width: 0;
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

  .tip-name {
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .tip-value {
    margin-left: auto;
    padding-left: 8px;
    font-weight: 600;
    white-space: nowrap;
  }

  .sum {
    border-top: 1px solid var(--line);
    padding-top: 4px;
    font-weight: 600;
  }
</style>
