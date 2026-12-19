<script lang="ts">
  import { api, type MonthSummary } from '$lib/api';
  import { app, choosePeriod, periodBounds, periodValue } from '$lib/app.svelte';
  import { currentMonth, monthLabel, moneyShort, percent, shiftMonth, signedMoney } from '$lib/format';
  import { getLocale, t } from '$lib/i18n/index.svelte';
  import Icon from './Icon.svelte';

  let summary = $state<MonthSummary | null>(null);
  let values = $state<HTMLDivElement>();
  let firstMonth = $state<string | null>(null);

  const bounds = $derived(periodBounds());
  const step = $derived(app.wholeYear ? 12 : 1);

  $effect(() => {
    const { from, to } = bounds;
    void app.version;
    let current = true;
    (from === to ? api.monthSummary(from) : api.rangeTotal(from, to)).then((s) => {
      if (current) summary = s;
    });
    return () => {
      current = false;
    };
  });

  $effect(() => {
    void app.version;
    void app.profile;
    let current = true;
    api.firstMonth().then(
      (month) => {
        if (current) firstMonth = month;
      },
      () => {
        if (current) firstMonth = null;
      },
    );
    return () => {
      current = false;
    };
  });

  const monthGroups = $derived.by(() => {
    const now = currentMonth();
    const shown = app.month;
    const months: string[] = [];
    const oldest = [firstMonth ?? now, shown].sort()[0];
    for (let month = [now, shown].sort()[1]; month >= oldest; month = shiftMonth(month, -1)) months.push(month);
    const groups: { year: string; months: string[] }[] = [];
    for (const month of months) {
      const year = month.slice(0, 4);
      if (groups.at(-1)?.year !== year) groups.push({ year, months: [] });
      groups.at(-1)?.months.push(month);
    }
    return groups;
  });

  const usedShare = $derived(
    summary && summary.planned_expenses > 0
      ? Math.min(100, Math.max(0, Math.round(((summary.operating_expenses + summary.capital_expenses) / summary.planned_expenses) * 100)))
      : 0,
  );

  function wraps(row: HTMLElement) {
    const boxes = [...row.children].map((child) => (child as HTMLElement).getBoundingClientRect()).filter((box) => box.height > 0);
    const firstBottom = Math.min(...boxes.map((box) => box.bottom));
    return boxes.some((box) => box.top >= firstBottom - 1);
  }

  function fit() {
    if (!values) return;
    let gap = 26;
    let scale = 1;
    values.style.setProperty('--gap', `${gap}px`);
    values.style.setProperty('--fit', '1');
    while (gap > 8 && wraps(values)) {
      gap -= 2;
      values.style.setProperty('--gap', `${gap}px`);
    }
    while (scale > 0.7 && wraps(values)) {
      scale = Math.round((scale - 0.05) * 100) / 100;
      values.style.setProperty('--fit', String(scale));
    }
  }

  $effect(() => {
    void summary;
    void app.baseCurrency;
    void app.settings.module_budget;
    void getLocale();
    fit();
  });

  $effect(() => {
    if (!values) return;
    let width = 0;
    const observer = new ResizeObserver(([entry]) => {
      if (Math.abs(entry.contentRect.width - width) < 1) return;
      width = entry.contentRect.width;
      fit();
    });
    observer.observe(values);
    document.fonts.ready.then(fit);
    document.fonts.addEventListener('loadingdone', fit);
    return () => {
      observer.disconnect();
      document.fonts.removeEventListener('loadingdone', fit);
    };
  });
</script>

<header>
  <div class="month">
    {#if !app.last12}
      <button class="btn icon" type="button" aria-label={t(app.wholeYear ? 'kpi.prev_year' : 'kpi.prev')} onclick={() => (app.month = shiftMonth(app.month, -step))}>
        <Icon name="left" size={18} stroke={2} />
      </button>
    {/if}
    <select class="input period" aria-label={t('kpi.period')} value={periodValue()} onchange={(e) => choosePeriod(e.currentTarget.value)}>
      <option value="last12">{t('kpi.last_12')}</option>
      {#each monthGroups as group (group.year)}
        <option value="year:{group.year}">{t('kpi.year', { year: group.year })}</option>
      {/each}
      {#each monthGroups as group (group.year)}
        <optgroup label={group.year}>
          {#each group.months as month (month)}<option value="month:{month}">{monthLabel(month)}</option>{/each}
        </optgroup>
      {/each}
    </select>
    {#if !app.last12}
      <button class="btn icon" type="button" aria-label={t(app.wholeYear ? 'kpi.next_year' : 'kpi.next')} onclick={() => (app.month = shiftMonth(app.month, step))}>
        <Icon name="right" size={18} stroke={2} />
      </button>
    {/if}
  </div>

  {#if summary}
    <div class="values" bind:this={values}>
      <div class="kpi">
        <span class="name">{t('kpi.net_worth')}</span>
        <span class="value num">{moneyShort(summary.net_worth, app.baseCurrency)}</span>
        <small class="change num" class:income={summary.net_worth_change >= 0} class:expense={summary.net_worth_change < 0}>
          {signedMoney(summary.net_worth_change, app.baseCurrency)}
        </small>
        {#if summary.missing_rate}
          <span class="warn">{t('kpi.missing_rate')}</span>
        {/if}
      </div>
      <div class="sep"></div>
      <div class="kpi">
        <span class="name">{t('kpi.income')}</span>
        <span class="value num income">{moneyShort(summary.income, app.baseCurrency)}</span>
      </div>
      <div class="kpi">
        <span class="name">{t('kpi.expenses')}</span>
        <span class="value num expense">{moneyShort(summary.operating_expenses + summary.capital_expenses, app.baseCurrency)}</span>
      </div>
      <div class="kpi">
        <span class="name">{t('kpi.result')}</span>
        <span class="value num">{signedMoney(summary.cash_flow, app.baseCurrency)}</span>
      </div>
      <div class="sep"></div>
      {#if app.settings.module_budget === '1'}
        <div class="kpi wide">
          <span class="name">{t('kpi.left')}</span>
          {#if summary.planned_expenses > 0}
            <span class="value num" class:expense={summary.left_in_budget < 0}>
              {moneyShort(summary.left_in_budget, app.baseCurrency)}
              <small class="muted">{t('kpi.of', { amount: moneyShort(summary.planned_expenses, app.baseCurrency) })}</small>
            </span>
            <div class="bar-track thin"><div class="bar-fill" class:over={summary.left_in_budget < 0} style:width="{usedShare}%"></div></div>
          {:else}
            <span class="value muted small">{t('kpi.no_plan')}</span>
          {/if}
        </div>
      {/if}
      <div class="kpi">
        <span class="name">{t('kpi.savings_rate')}</span>
        <span class="value num">{percent(summary.savings_rate)}</span>
      </div>
    </div>
  {/if}
</header>

<style>
  header {
    padding: 14px clamp(16px, 2.5vw, 32px);
    background: var(--surface);
    border-bottom: 1px solid var(--line);
    display: flex;
    align-items: center;
    gap: clamp(12px, 3vw - 16px, 28px);
    position: sticky;
    top: 0;
    z-index: 5;
  }

  .month {
    flex: none;
    display: flex;
    align-items: center;
    gap: 2px;
  }

  .month .btn {
    width: 30px;
  }

  .period {
    flex: none;
    width: auto;
    padding: 0 2px 0 8px;
    font-size: 14px;
    font-weight: 600;
  }

  .values {
    --fit: 1;
    --gap: 26px;
    display: flex;
    gap: 8px var(--gap);
    flex-wrap: wrap;
    align-items: center;
    flex: 1;
    min-width: 0;
    justify-content: flex-end;
  }

  .kpi {
    display: flex;
    flex-direction: column;
    gap: 2px;
    white-space: nowrap;
  }

  .kpi.wide {
    min-width: calc(120px * var(--fit));
  }

  .name {
    font-size: calc(12px * max(var(--fit), 0.85));
    color: var(--muted);
  }

  .value {
    font-size: calc(18px * var(--fit));
    font-weight: 700;
  }

  .value.small {
    font-size: 14px;
    font-weight: 500;
  }

  small {
    font-size: calc(12px * max(var(--fit), 0.85));
    font-weight: 600;
  }

  .warn {
    font-size: 11px;
    color: var(--expense);
    max-width: 200px;
    white-space: normal;
  }

  .sep {
    width: 1px;
    height: 36px;
    background: var(--line);
  }

  @media (max-width: 1279px) {
    .sep {
      display: none;
    }
  }

  .thin {
    height: 4px;
  }

  .over {
    background: var(--expense);
  }
</style>
