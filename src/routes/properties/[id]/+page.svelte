<script lang="ts">
  import { page } from '$app/state';
  import { api, type Asset, type PropertyDetail } from '$lib/api';
  import { app, showPropertyTransactions } from '$lib/app.svelte';
  import { dateLabel, money, moneyShort, monthLabel, monthShort, signedMoney } from '$lib/format';
  import { intlLocale, t } from '$lib/i18n/index.svelte';
  import Icon from '$lib/components/Icon.svelte';

  const kinds = ['real_estate', 'other'];

  let asset = $state<Asset | null>(null);
  let detail = $state<PropertyDetail | null>(null);
  let loaded = $state(false);

  const enabled = $derived(app.settings.module_properties === '1');
  const assetId = $derived(Number(page.params.id));

  $effect(() => {
    void app.version;
    const id = assetId;
    if (!enabled) return;
    api.listAssets(true).then((assets) => {
      if (id !== assetId) return;
      asset = assets.find((a) => a.id === id && kinds.includes(a.kind) && a.role !== 'vehicle') ?? null;
      loaded = true;
    });
  });

  $effect(() => {
    void app.version;
    const id = assetId;
    const month = app.month;
    if (!enabled || !Number.isInteger(id)) return;
    api.propertyDetail(id, month).then(
      (result) => {
        if (result.asset_id === assetId && result.month === app.month) detail = result;
      },
      () => {
        if (id === assetId) detail = null;
      },
    );
  });

  const current = $derived(detail && asset && detail.asset_id === asset.id && detail.month === app.month ? detail : null);
  const rental = $derived(asset?.role === 'rental');
  const incomeRows = $derived(current ? current.rows.filter((r) => r.kind === 'income') : []);
  const costRows = $derived(current ? current.rows.filter((r) => r.kind === 'expense') : []);
  const shownRows = $derived(rental ? incomeRows.length + costRows.length : costRows.length);
  const lastIndex = $derived(current ? current.months.length - 1 : 0);
  const compareMax = $derived(Math.max(1, ...(current?.comparison ?? []).map((c) => c.average)));

  function base(minor: number) {
    return moneyShort(minor, app.baseCurrency);
  }

  function cell(minor: number) {
    if (minor === 0) return '–';
    const units = Math.round(Math.abs(minor) / 100).toLocaleString(intlLocale());
    return minor < 0 ? `−${units}` : units;
  }

  function signedCell(minor: number) {
    if (minor === 0) return '–';
    return minor > 0 ? `+${cell(minor)}` : cell(minor);
  }

  function amount(minor: number, currency: string) {
    return money(minor, currency, minor % 100 === 0 ? 0 : 2);
  }

  function yieldText(rate: number) {
    return new Intl.NumberFormat(intlLocale(), { style: 'percent', minimumFractionDigits: 1, maximumFractionDigits: 1 }).format(rate);
  }

  function yieldHint(d: PropertyDetail, a: Asset) {
    if (d.value === null || d.value_date === null || d.value_base === 0) return t('property.yield_none');
    if (d.value_base === null) return t('property.yield_no_rate', { currency: a.currency });
    return t('property.yield_hint', { value: amount(d.value, a.currency), date: dateLabel(d.value_date) });
  }

  function showYear(months: string[], index: number) {
    return index === 0 || months[index].endsWith('-01');
  }

  function showMonth(month: string) {
    if (asset) showPropertyTransactions(asset.id, month);
  }

  function purchase(a: Asset) {
    const parts = [a.purchase_date ? dateLabel(a.purchase_date) : null, a.purchase_price === null ? null : amount(a.purchase_price, a.currency)];
    const details = parts.filter((part) => part !== null).join(' · ');
    return details ? t('properties.purchased', { details }) : '';
  }
</script>

<div class="page">
  <a class="back" href="/properties"><Icon name="left" size={16} />{t('property.back')}</a>

  {#if !enabled}
    <div class="card notice">
      <p>{t('properties.module_off')}</p>
      <a class="btn" href="/settings">{t('properties.open_settings')}</a>
    </div>
  {:else if loaded && !asset}
    <div class="card notice"><p>{t('property.not_found')}</p></div>
  {:else if asset}
    <div class="page-head">
      <div class="title">
        <h1>{asset.name}</h1>
        <span class="muted meta">
          {t(`properties.role.${asset.role}`)} · {t(`properties.kind.${asset.kind}`)}{asset.notes ? ` · ${asset.notes}` : ''}{purchase(asset) ? ` · ${purchase(asset)}` : ''}
        </span>
        {#if current}
          <p class="period">
            <strong>{t('property.period', { from: monthLabel(current.months[0]), to: monthLabel(current.months[lastIndex]) })}</strong>
            <span class="muted small">{t('property.period_hint')}</span>
          </p>
        {/if}
      </div>
      <a class="btn" href="/month" onclick={() => showMonth(app.month)}><Icon name="month" size={18} stroke={2} />{t('property.show_transactions')}</a>
    </div>

    {#if current}
      <section class="cards" aria-label={t('property.summary')}>
        {#if rental}
          <div class="card stat">
            <span class="muted">{t('property.income')}</span>
            <strong class="num income">{base(current.totals.income)}</strong>
            <span class="muted small">{t('property.income_hint', { amount: base(Math.round(current.totals.income / 12)) })}</span>
          </div>
          <div class="card stat">
            <span class="muted">{t('property.costs')}</span>
            <strong class="num expense">{base(current.totals.costs)}</strong>
            <span class="muted small">{t('property.costs_hint')}</span>
          </div>
          <div class="card stat">
            <span class="muted">{t('property.result')}</span>
            <strong class="num" class:income={current.totals.result > 0} class:expense={current.totals.result < 0}>{signedMoney(current.totals.result, app.baseCurrency)}</strong>
            <span class="muted small">{t('property.result_hint')}</span>
          </div>
          <div class="card stat">
            <span class="muted">{t('property.yield')}</span>
            <strong class="num">{current.yield_rate === null ? '–' : yieldText(current.yield_rate)}</strong>
            <span class="muted small">{yieldHint(current, asset)}</span>
          </div>
        {:else}
          <div class="card stat">
            <span class="muted">{t('property.month_cost', { month: monthLabel(current.months[lastIndex]) })}</span>
            <strong class="num expense">{base(current.costs[lastIndex])}</strong>
            <span class="muted small">{t('property.month_cost_hint')}</span>
          </div>
          <div class="card stat">
            <span class="muted">{t('property.average')}</span>
            <strong class="num">{base(current.totals.average_costs)}</strong>
            <span class="muted small">{t('property.average_hint')}</span>
          </div>
          <div class="card stat">
            <span class="muted">{t('property.total_costs')}</span>
            <strong class="num">{base(current.totals.costs)}</strong>
            <span class="muted small">{t('property.costs_hint')}</span>
          </div>
          <div class="card stat">
            <span class="muted">{t('property.value')}</span>
            <strong class="num">{current.value === null ? '–' : amount(current.value, asset.currency)}</strong>
            <span class="muted small">{current.value_date ? t('property.value_hint', { date: dateLabel(current.value_date) }) : t('property.value_none')}</span>
          </div>
        {/if}
      </section>

      <section class="card section" aria-labelledby="property-matrix-title">
        <div class="section-head">
          <h2 id="property-matrix-title">{rental ? t('property.matrix_rental') : t('property.matrix_own_use')}</h2>
          <span class="muted small">{t('property.matrix_hint', { currency: app.baseCurrency })}</span>
        </div>
        {#if shownRows === 0}
          <p class="muted empty-note">{t('property.matrix_empty')}</p>
        {:else}
          <div class="matrix-scroll">
            <table class="matrix" aria-labelledby="property-matrix-title">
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
                  <th scope="col" class="num-col total-col">{t('property.total')}</th>
                </tr>
              </thead>
              <tbody>
                {#if rental}
                  {#each incomeRows as row (row.category_id)}
                    <tr>
                      <th scope="row" class="sticky">{row.name}</th>
                      {#each row.values as value, i (current.months[i])}<td class="num num-col income">{cell(value)}</td>{/each}
                      <td class="num num-col total-col income">{cell(row.total)}</td>
                    </tr>
                  {/each}
                  {#if incomeRows.length > 0}
                    <tr class="subtotal">
                      <th scope="row" class="sticky">{t('property.income_total')}</th>
                      {#each current.income as value, i (current.months[i])}<td class="num num-col">{cell(value)}</td>{/each}
                      <td class="num num-col total-col">{cell(current.totals.income)}</td>
                    </tr>
                  {/if}
                {/if}
                {#each costRows as row (row.category_id)}
                  <tr>
                    <th scope="row" class="sticky">{row.name}</th>
                    {#each row.values as value, i (current.months[i])}<td class="num num-col">{cell(value)}</td>{/each}
                    <td class="num num-col total-col">{cell(row.total)}</td>
                  </tr>
                {/each}
                <tr class="subtotal" class:final={!rental}>
                  <th scope="row" class="sticky">{rental ? t('property.costs_total') : t('property.cost_of_living_row')}</th>
                  {#each current.costs as value, i (current.months[i])}<td class="num num-col expense">{cell(value)}</td>{/each}
                  <td class="num num-col total-col expense">{cell(current.totals.costs)}</td>
                </tr>
                {#if rental}
                  <tr class="subtotal final">
                    <th scope="row" class="sticky">{t('property.result_row')}</th>
                    {#each current.result as value, i (current.months[i])}
                      <td class="num num-col" class:income={value > 0} class:expense={value < 0}>{signedCell(value)}</td>
                    {/each}
                    <td class="num num-col total-col" class:income={current.totals.result > 0} class:expense={current.totals.result < 0}>{signedCell(current.totals.result)}</td>
                  </tr>
                {/if}
              </tbody>
            </table>
          </div>
        {/if}
      </section>

      <div class="columns">
        <section class="card section" aria-labelledby="property-capex-title">
          <div class="section-head">
            <h2 id="property-capex-title">{t('property.capex_title')}</h2>
          </div>
          <p class="muted small hint">{t('property.capex_hint')}</p>
          {#if rental}<p class="muted small hint">{t('property.capex_hint_increases')}</p>{/if}
          {#if current.capex_lines.length === 0}
            <p class="muted empty-note">{t('property.capex_empty')}</p>
          {:else}
            <table class="list" aria-labelledby="property-capex-title">
              <thead>
                <tr>
                  <th scope="col">{t('property.date')}</th>
                  <th scope="col">{t('property.description')}</th>
                  <th scope="col" class="num-col">{t('property.amount')}</th>
                </tr>
              </thead>
              <tbody>
                {#each current.capex_lines as line, i (`${line.transaction_id}-${i}`)}
                  <tr>
                    <td class="num">{dateLabel(line.date)}</td>
                    <th scope="row">
                      <span class="line-name">{line.description || line.category}</span>
                      {#if line.description}<span class="muted small block">{line.category}</span>{/if}
                      {#if line.increases_value}<span class="badge"><Icon name="up" size={12} stroke={2.5} />{t('property.increases_value')}</span>{/if}
                    </th>
                    <td class="num num-col">{base(line.amount)}</td>
                  </tr>
                {/each}
              </tbody>
              <tfoot>
                <tr>
                  <th scope="row" colspan="2">{t('property.total')}</th>
                  <td class="num num-col strong">{base(current.totals.capex)}</td>
                </tr>
              </tfoot>
            </table>
          {/if}
        </section>

        <section class="card section" aria-labelledby="property-compare-title">
          <div class="section-head">
            <h2 id="property-compare-title">{t('property.compare_title')}</h2>
          </div>
          <p class="muted small hint">{t('property.compare_hint')}</p>
          <table class="list" aria-labelledby="property-compare-title">
            <thead>
              <tr>
                <th scope="col">{t('property.compare_property')}</th>
                <th scope="col" class="num-col">{t('property.compare_average')}</th>
                <th scope="col" class="num-col">{t('property.compare_total')}</th>
              </tr>
            </thead>
            <tbody>
              {#each current.comparison as row (row.asset_id)}
                {@const self = row.asset_id === current.asset_id}
                <tr class:self>
                  <th scope="row">
                    {#if self}
                      <span class="line-name">{row.name}</span><span class="visually-hidden"> {t('property.this_one')}</span>
                    {:else}
                      <a class="line-name" href="/properties/{row.asset_id}">{row.name}</a>
                    {/if}
                    <span class="muted small block">{t(`properties.role.${row.role}`)}</span>
                    <span class="bar" aria-hidden="true"><span style:width="{Math.round((row.average / compareMax) * 100)}%"></span></span>
                  </th>
                  <td class="num num-col">{base(row.average)}</td>
                  <td class="num num-col">{base(row.costs)}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        </section>
      </div>
    {/if}
  {/if}
</div>

<style>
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

  .page-head > .btn {
    text-decoration: none;
  }

  .month-link {
    color: inherit;
    text-decoration: none;
  }

  .month-link:hover {
    color: var(--accent-ink);
    text-decoration: underline;
  }

  .title {
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
  }

  .title h1 {
    overflow-wrap: anywhere;
  }

  .meta {
    font-size: 13px;
    overflow-wrap: anywhere;
  }

  .period {
    margin: 6px 0 0;
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    column-gap: 10px;
    font-size: 14px;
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

  .section-head h2 {
    font-size: 16px;
  }

  .hint,
  .empty-note {
    margin: 0;
    line-height: 1.5;
  }

  .empty-note {
    font-size: 14px;
  }

  .matrix-scroll {
    position: relative;
    overflow-x: auto;
    margin: 0 -8px;
  }

  .matrix-scroll:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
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

  tbody tr,
  tfoot tr {
    border-top: 1px solid var(--line);
  }

  tbody th,
  tbody td,
  tfoot th,
  tfoot td {
    padding: 8px;
    vertical-align: middle;
  }

  tbody th,
  tfoot th {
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

  .subtotal th,
  .subtotal td {
    font-weight: 700;
  }

  .subtotal th.sticky,
  .subtotal {
    background: var(--surface-2);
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

  .badge {
    display: flex;
    width: fit-content;
    align-items: center;
    gap: 4px;
    padding: 3px 8px;
    border-radius: 999px;
    font-size: 11px;
    font-weight: 700;
    background: var(--accent-soft);
    color: var(--accent-ink);
    white-space: nowrap;
    margin-top: 4px;
  }

  .strong {
    font-weight: 700;
  }

  .columns {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(300px, 1fr));
    gap: 16px;
  }

  .list thead th:first-child,
  .list tbody > tr > :first-child,
  .list tfoot th {
    padding-left: 0;
  }

  .list .num-col:last-child {
    padding-right: 0;
  }

  .line-name {
    font-weight: 600;
    overflow-wrap: anywhere;
  }

  a.line-name {
    color: var(--ink);
    text-decoration: underline;
    text-decoration-color: var(--line);
    text-underline-offset: 3px;
  }

  a.line-name:hover {
    color: var(--accent-ink);
  }

  .self .line-name {
    color: var(--accent-ink);
  }

  .bar {
    display: block;
    height: 6px;
    margin-top: 6px;
    border-radius: 3px;
    background: var(--surface-2);
    overflow: hidden;
  }

  .bar span {
    display: block;
    height: 100%;
    border-radius: 3px;
    background: color-mix(in srgb, var(--accent) 45%, var(--surface));
  }

  .self .bar span {
    background: var(--accent);
  }

  .visually-hidden {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip: rect(0 0 0 0);
    white-space: nowrap;
  }
</style>
