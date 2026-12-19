<script lang="ts">
  import type { ValuePoint } from '$lib/api';
  import { dateLabel, money, monthNumberLabel, numberText } from '$lib/format';
  import { t } from '$lib/i18n/index.svelte';

  let {
    points,
    currency,
    title = t('value_chart.title'),
    aside = '',
    step = true,
    labelGap = 64,
    axisLabel,
    label,
  }: {
    points: ValuePoint[];
    currency: string;
    title?: string;
    aside?: string;
    step?: boolean;
    labelGap?: number;
    axisLabel?: (date: string) => string;
    label?: string;
  } = $props();

  const headingId = $props.id();

  const height = 190;
  const pad = { top: 14, right: 64, bottom: 28, left: 10 };

  let width = $state(640);

  function dayNumber(date: string) {
    const [y, m, d] = date.split('-').map(Number);
    return Date.UTC(y, m - 1, d) / 86400000;
  }

  function niceStep(raw: number) {
    const power = 10 ** Math.floor(Math.log10(raw));
    const fraction = raw / power;
    return (fraction <= 1 ? 1 : fraction <= 2 ? 2 : fraction <= 2.5 ? 2.5 : fraction <= 5 ? 5 : 10) * power;
  }

  const range = $derived.by(() => {
    const values = points.map((p) => p.value);
    const low = Math.min(...values);
    const high = Math.max(...values);
    const step = niceStep(Math.max((high - low) / 2, high * 0.02, 100));
    const bottom = Math.floor(low / step) * step;
    const steps = Math.max(2, Math.ceil((high - bottom) / step));
    return { low: bottom, high: bottom + (steps + (steps % 2)) * step };
  });
  const ticks = $derived([range.high, (range.high + range.low) / 2, range.low]);
  const first = $derived(dayNumber(points[0].date));
  const last = $derived(dayNumber(points[points.length - 1].date));
  const plotWidth = $derived(Math.max(width - pad.left - pad.right, 80));
  const oneYear = $derived(points[0].date.slice(0, 4) === points[points.length - 1].date.slice(0, 4));

  function x(date: string) {
    return pad.left + (plotWidth * (dayNumber(date) - first)) / Math.max(1, last - first);
  }

  function y(value: number) {
    return pad.top + (height - pad.top - pad.bottom) * (1 - (value - range.low) / Math.max(1, range.high - range.low));
  }

  const dots = $derived(points.map((p) => ({ ...p, x: x(p.date), y: y(p.value) })));
  const path = $derived(
    dots.map((p, i) => (i === 0 ? `M ${p.x.toFixed(1)} ${p.y.toFixed(1)}` : step ? `H ${p.x.toFixed(1)} V ${p.y.toFixed(1)}` : `L ${p.x.toFixed(1)} ${p.y.toFixed(1)}`)).join(' '),
  );
  const labels = $derived.by(() => {
    const shown: typeof dots = [];
    for (const dot of dots) {
      const isLast = dot === dots[dots.length - 1];
      if (shown.length > 0 && dot.x - shown[shown.length - 1].x < labelGap) {
        if (isLast && shown.length > 1) shown[shown.length - 1] = dot;
        continue;
      }
      shown.push(dot);
    }
    return shown;
  });

  function axisDate(date: string) {
    if (axisLabel) return axisLabel(date);
    return oneYear ? dateLabel(date).slice(0, 5) : monthNumberLabel(date);
  }

  function axisValue(value: number) {
    return numberText(Math.round(value / 100));
  }
</script>

<section class="card chart" aria-labelledby={headingId}>
  <div class="head">
    <h2 id={headingId}>{title}</h2>
    {#if aside}<span class="muted small">{aside}</span>{/if}
  </div>
  <div class="plot" bind:clientWidth={width}>
    <svg
      {width}
      {height}
      role="img"
      aria-label={label ?? t('value_chart.label', { from: dateLabel(points[0].date), to: dateLabel(points[points.length - 1].date), value: money(points[points.length - 1].value, currency, 0) })}
    >
      {#each ticks as tick, i (i)}
        <line class="grid" x1={pad.left} x2={width - pad.right + 4} y1={y(tick)} y2={y(tick)} />
        <text class="axis" x={width - pad.right + 8} y={y(tick) + 3}>{axisValue(tick)}</text>
      {/each}
      <path class="line" d={path} />
      {#each dots as dot (dot.date)}
        <circle class="dot" cx={dot.x} cy={dot.y} r="3.5"><title>{dateLabel(dot.date)}: {money(dot.value, currency, 0)}</title></circle>
      {/each}
      {#each labels as label (label.date)}
        <text class="axis" x={label.x} y={height - 8} text-anchor="middle">{axisDate(label.date)}</text>
      {/each}
    </svg>
  </div>
</section>

<style>
  .chart {
    display: flex;
    flex-direction: column;
    gap: 10px;
    min-width: 0;
  }

  h2 {
    font-size: 16px;
  }

  .head {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    gap: 12px;
  }

  .small {
    font-size: 12px;
  }

  .plot {
    min-width: 0;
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
</style>
