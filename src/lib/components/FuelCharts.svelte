<script lang="ts">
  import type { FuelLog, FuelReading } from '$lib/api';
  import { dateLabel, money, monthLabel, monthShort, numberText } from '$lib/format';
  import { t } from '$lib/i18n/index.svelte';
  import { consumptionText, kmText } from '$lib/vehicles';

  let { fuel, months, currency, readings }: { fuel: FuelLog; months: string[]; currency: string; readings: FuelReading[] } = $props();

  const height = 170;
  const pad = { top: 14, right: 40, bottom: 26, left: 10 };

  let priceWidth = $state(420);
  let consumptionWidth = $state(420);
  let odometerWidth = $state(420);

  const prices = $derived(months.map((month) => fuel.months.find((m) => m.month === month)?.price_per_litre ?? null));
  const priceRange = $derived.by(() => {
    const values = prices.filter((v): v is number => v !== null);
    if (values.length === 0) return { low: 0, high: 1 };
    const low = Math.min(...values);
    const high = Math.max(...values);
    const margin = Math.max((high - low) * 0.15, 5);
    return { low: low - margin, high: high + margin };
  });
  const segments = $derived(fuel.segments.filter((s) => s.consumption !== null));
  const consumptionTop = $derived(Math.max(1, ...segments.map((s) => s.consumption ?? 0), fuel.consumption ?? 0) * 1.15);

  function plotY(value: number, low: number, high: number) {
    return pad.top + (height - pad.top - pad.bottom) * (1 - (value - low) / (high - low));
  }

  function priceX(index: number, width: number) {
    const plot = width - pad.left - pad.right;
    return pad.left + (months.length > 1 ? (index * plot) / (months.length - 1) : plot / 2);
  }

  const pricePoints = $derived(
    prices.flatMap((value, index) => (value === null ? [] : [{ index, value, x: priceX(index, priceWidth), y: plotY(value, priceRange.low, priceRange.high) }])),
  );
  const pricePath = $derived(pricePoints.map((p, i) => `${i === 0 ? 'M' : 'L'} ${p.x.toFixed(1)} ${p.y.toFixed(1)}`).join(' '));
  const priceTicks = $derived([priceRange.high, (priceRange.high + priceRange.low) / 2, priceRange.low]);

  const bars = $derived.by(() => {
    const plot = consumptionWidth - pad.left - pad.right;
    const slot = segments.length > 0 ? plot / segments.length : plot;
    const width = Math.max(4, Math.min(28, slot * 0.6));
    return segments.map((s, i) => {
      const value = s.consumption ?? 0;
      const top = plotY(value, 0, consumptionTop);
      return { key: s.end_line_id, x: pad.left + slot * i + (slot - width) / 2, y: top, width, h: height - pad.bottom - top, label: s.end_date, value, center: pad.left + slot * i + slot / 2 };
    });
  });
  const labelEvery = $derived(Math.max(1, Math.ceil(bars.length / 5)));
  const averageY = $derived(fuel.consumption === null ? null : plotY(fuel.consumption, 0, consumptionTop));

  function dayNumber(date: string) {
    const [y, m, d] = date.split('-').map(Number);
    return Date.UTC(y, m - 1, d) / 86400000;
  }

  const span = $derived.by(() => {
    const first = dayNumber(`${months[0]}-01`);
    const [y, m] = months[months.length - 1].split('-').map(Number);
    return { first, last: Date.UTC(y, m, 0) / 86400000 };
  });
  const odometerRange = $derived.by(() => {
    const values = readings.map((r) => r.odometer_km);
    if (values.length === 0) return { low: 0, high: 1 };
    const low = Math.min(...values);
    const high = Math.max(...values);
    const margin = Math.max((high - low) * 0.15, 100);
    return { low: Math.max(0, low - margin), high: high + margin };
  });

  function dateX(date: string, width: number) {
    const plot = width - pad.left - pad.right;
    return pad.left + (plot * (dayNumber(date) - span.first)) / Math.max(1, span.last - span.first);
  }

  const odometerPoints = $derived(
    readings.map((r, i) => ({ key: i, date: r.date, km: r.odometer_km, x: dateX(r.date, odometerWidth), y: plotY(r.odometer_km, odometerRange.low, odometerRange.high) })),
  );
  const odometerPath = $derived(odometerPoints.map((p, i) => `${i === 0 ? 'M' : 'L'} ${p.x.toFixed(1)} ${p.y.toFixed(1)}`).join(' '));
  const odometerTicks = $derived([odometerRange.high, (odometerRange.high + odometerRange.low) / 2, odometerRange.low]);

  function shortDate(date: string) {
    return dateLabel(date).slice(0, 5);
  }

  function priceText(value: number) {
    return money(Math.round(value), currency, 2);
  }
</script>

<div class="charts">
  <section class="card chart" aria-labelledby="fuel-price-title">
    <h2 id="fuel-price-title">{t('vehicle.price_chart')}</h2>
    <div class="plot" bind:clientWidth={priceWidth}>
      {#if pricePoints.length === 0}
        <p class="muted empty">{t('vehicle.price_missing')}</p>
      {:else}
        <svg width={priceWidth} {height} role="img" aria-label={t('vehicle.price_chart_label', { value: fuel.price_per_litre === null ? '–' : priceText(fuel.price_per_litre) })}>
          {#each priceTicks as tick, i (i)}
            <line class="grid" x1={pad.left} x2={priceWidth - pad.right + 4} y1={plotY(tick, priceRange.low, priceRange.high)} y2={plotY(tick, priceRange.low, priceRange.high)} />
            <text class="axis" x={priceWidth - pad.right + 8} y={plotY(tick, priceRange.low, priceRange.high) + 3}>{numberText(tick / 100, 2)}</text>
          {/each}
          <path class="line" d={pricePath} />
          {#each pricePoints as point (point.index)}
            <circle class="dot" cx={point.x} cy={point.y} r="3.5"><title>{monthLabel(months[point.index])}: {priceText(point.value)}</title></circle>
          {/each}
          {#each months as month, i (month)}
            <text class="axis" x={priceX(i, priceWidth)} y={height - 6} text-anchor="middle">{monthShort(month)}</text>
          {/each}
        </svg>
      {/if}
    </div>
  </section>

  <section class="card chart" aria-labelledby="fuel-consumption-title">
    <h2 id="fuel-consumption-title">{t('vehicle.consumption_chart')}</h2>
    <div class="plot" bind:clientWidth={consumptionWidth}>
      {#if bars.length === 0}
        <p class="muted empty">{t('vehicle.consumption_missing')}</p>
      {:else}
        <svg width={consumptionWidth} {height} role="img" aria-label={t('vehicle.consumption_chart_label', { value: consumptionText(fuel.consumption) })}>
          <line class="grid" x1={pad.left} x2={consumptionWidth - pad.right + 4} y1={height - pad.bottom} y2={height - pad.bottom} />
          {#each bars as bar, i (bar.key)}
            <rect class="bar" x={bar.x} y={bar.y} width={bar.width} height={bar.h} rx="2"><title>{dateLabel(bar.label)}: {consumptionText(bar.value)}</title></rect>
            {#if i % labelEvery === 0}<text class="axis" x={bar.center} y={height - 8} text-anchor="middle">{shortDate(bar.label)}</text>{/if}
          {/each}
          {#if averageY !== null && fuel.consumption !== null}
            <line class="average" x1={pad.left} x2={consumptionWidth - pad.right + 4} y1={averageY} y2={averageY} />
            <text class="axis" x={consumptionWidth - pad.right + 8} y={averageY + 3}>{numberText(fuel.consumption, 1)}</text>
          {/if}
        </svg>
      {/if}
    </div>
  </section>

  {#if odometerPoints.length > 0}
    <section class="card chart" aria-labelledby="odometer-title">
      <h2 id="odometer-title">{t('vehicle.odometer')}</h2>
      <div class="plot" bind:clientWidth={odometerWidth}>
        <svg width={odometerWidth} {height} role="img" aria-label={t('vehicle.odometer_chart_label', { value: kmText(odometerPoints[odometerPoints.length - 1].km) })}>
          {#each odometerTicks as tick, i (i)}
            <line class="grid" x1={pad.left} x2={odometerWidth - pad.right + 4} y1={plotY(tick, odometerRange.low, odometerRange.high)} y2={plotY(tick, odometerRange.low, odometerRange.high)} />
            <text class="axis" x={odometerWidth - pad.right + 8} y={plotY(tick, odometerRange.low, odometerRange.high) + 3}>{numberText(Math.round(tick))}</text>
          {/each}
          <path class="line" d={odometerPath} />
          {#each odometerPoints as point (point.key)}
            <circle class="dot" cx={point.x} cy={point.y} r="3.5"><title>{dateLabel(point.date)}: {kmText(point.km)}</title></circle>
          {/each}
          {#each months as month (month)}
            <text class="axis" x={dateX(`${month}-15`, odometerWidth)} y={height - 6} text-anchor="middle">{monthShort(month)}</text>
          {/each}
        </svg>
      </div>
    </section>
  {/if}
</div>

<style>
  .charts {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(300px, 1fr));
    gap: 16px;
  }

  .chart {
    display: flex;
    flex-direction: column;
    gap: 10px;
    min-width: 0;
  }

  h2 {
    font-size: 16px;
  }

  .plot {
    min-width: 0;
    min-height: 60px;
  }

  svg {
    display: block;
    overflow: visible;
  }

  .grid {
    stroke: var(--line);
    stroke-width: 1;
  }

  .axis {
    font-size: 10px;
    fill: var(--muted);
  }

  .line {
    fill: none;
    stroke: var(--accent);
    stroke-width: 2;
  }

  .dot {
    fill: var(--accent);
  }

  .bar {
    fill: color-mix(in srgb, var(--accent) 45%, var(--surface));
  }

  .average {
    stroke: var(--expense);
    stroke-width: 1.5;
    stroke-dasharray: 4 3;
  }

  .empty {
    margin: 0;
    font-size: 14px;
  }
</style>
