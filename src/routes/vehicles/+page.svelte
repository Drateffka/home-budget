<script lang="ts">
  import { closeOnBackdrop } from '$lib/backdrop';
  import { tick } from 'svelte';
  import { api, type Asset, type CategoryMonth, type VehicleComparison, type VehicleReminder } from '$lib/api';
  import { app, refresh, transactionDialogOpen } from '$lib/app.svelte';
  import { heatWindow, moduleCategories } from '$lib/components/HeatMap.svelte';
  import { money, monthInText, monthLabel, monthNumberLabel, shiftMonth, today } from '$lib/format';
  import { errorText, intlLocale, t } from '$lib/i18n/index.svelte';
  import { isVehicle } from '$lib/categoryRules';
  import { consumptionText, costPerKmText, earliestStart, kmText, periodYears } from '$lib/vehicles';
  import Icon from '$lib/components/Icon.svelte';
  import CategoryEditor from '$lib/components/CategoryEditor.svelte';
  import VehicleEditor from '$lib/components/VehicleEditor.svelte';
  import ReminderPill from '$lib/components/ReminderPill.svelte';
  import { dueText, vehicleAlerts } from '$lib/reminders.svelte';
  import { toast } from '$lib/toast.svelte';

  type Period = 'last' | number;

  let assets = $state<Asset[]>([]);
  let listFigures = $state<VehicleComparison[]>([]);
  let compared = $state<{ key: string; rows: VehicleComparison[] } | null>(null);
  let loaded = $state(false);
  let showArchived = $state(false);
  let allReminders = $state(false);
  let view = $state<'list' | 'comparison'>('list');
  let period = $state<Period>('last');
  let editor = $state<{ vehicle: Asset | null } | null>(null);
  let opener: HTMLElement | null = null;
  let costCategoriesOpen = $state(false);
  let costCategoriesOpener: HTMLElement | null = null;
  let costCategoriesDialog: HTMLDivElement | undefined = $state();

  const enabled = $derived(app.settings.module_vehicles === '1');

  let categoryMonths = $state<CategoryMonth[]>([]);

  $effect(() => {
    void app.version;
    const { from, to } = heatWindow();
    if (!enabled) return;
    let current = true;
    api.categoryMonths(from, to, { scope: 'vehicles', trip: null, categoryIds: [], accountIds: [], range: null }).then(
      (rows) => {
        if (current) categoryMonths = rows;
      },
      (e) => {
        if (current) toast.error(errorText(e));
      },
    );
    return () => {
      current = false;
    };
  });
  const toMonth = $derived(app.month);
  const fromMonth = $derived(shiftMonth(app.month, -11));
  const year = $derived(Number(app.month.slice(0, 4)));
  const periods = $derived<Period[]>(['last', ...periodYears(year, earliestStart(listFigures.map((row) => row.start_date)))]);

  $effect(() => {
    if (!periods.includes(period)) period = 'last';
  });
  const range = $derived(period === 'last' ? { from: fromMonth, to: toMonth } : { from: `${period}-01`, to: `${period}-12` });

  $effect(() => {
    void app.version;
    const [from, to] = [fromMonth, toMonth];
    if (!enabled) return;
    let current = true;
    Promise.all([api.listAssets(true), api.vehicleComparison(from, to, today())]).then(
      ([a, v]) => {
        if (!current) return;
        assets = a;
        listFigures = v;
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
    const { from, to } = range;
    if (!enabled || view !== 'comparison') return;
    const key = `${from}|${to}`;
    let current = true;
    api.vehicleComparison(from, to, today()).then(
      (rows) => {
        if (current) compared = { key, rows };
      },
      (e) => {
        if (current) toast.error(errorText(e));
      },
    );
    return () => {
      current = false;
    };
  });

  const byName = (a: Asset, b: Asset) => a.name.localeCompare(b.name, intlLocale());
  const vehicles = $derived(assets.filter(isVehicle).sort(byName));
  const active = $derived(vehicles.filter((a) => !a.archived));
  const archived = $derived(vehicles.filter((a) => a.archived));
  const figures = $derived(new Map(listFigures.map((row) => [row.asset_id, row])));
  const listPeriod = $derived(t('vehicles.period', { from: monthInText(fromMonth), to: monthInText(toMonth) }));
  const canCompare = $derived(active.length >= 2);
  const shownView = $derived(canCompare ? view : 'list');
  const comparisonRows = $derived(compared?.key === `${range.from}|${range.to}` ? compared.rows : []);
  const totals = $derived.by(() => {
    const sum = (pick: (row: VehicleComparison) => number) => comparisonRows.reduce((total, row) => total + pick(row), 0);
    const km = sum((row) => row.km ?? 0);
    const costs = sum((row) => row.total_costs);
    const withKm = comparisonRows.filter((row) => row.km !== null && row.km > 0);
    const costsWithKm = withKm.reduce((total, row) => total + row.total_costs, 0);
    return {
      average: sum((row) => row.average_monthly_cost),
      costPerKm: km > 0 && withKm.length > 0 ? costsWithKm / km : null,
      km: withKm.length > 0 ? km : null,
      fuel: sum((row) => row.fuel_costs),
      costs,
    };
  });
  const shownReminders = $derived(allReminders ? vehicleAlerts.reminders : vehicleAlerts.reminders.slice(0, 4));
  const remindersByVehicle = $derived(
    vehicleAlerts.reminders.reduce((groups, reminder) => groups.set(reminder.asset_id, [...(groups.get(reminder.asset_id) ?? []), reminder]), new Map<number, VehicleReminder[]>()),
  );
  const highest = $derived(Math.max(1, ...comparisonRows.map((row) => row.average_monthly_cost)));

  function choosePeriod(value: string) {
    period = value === 'last' ? 'last' : Number(value);
  }

  function periodLabel(option: Period) {
    return option === 'last' ? t('vehicles.last_12') : String(option);
  }

  function purchase(asset: Asset) {
    return asset.purchase_date ? t('vehicles.purchased', { date: monthNumberLabel(asset.purchase_date) }) : '';
  }

  function base(minor: number) {
    return money(minor, app.baseCurrency, 0);
  }

  function openEditor(vehicle: Asset | null) {
    opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    editor = { vehicle };
  }

  function closeEditor() {
    editor = null;
    opener?.focus();
    opener = null;
  }

  async function restore(asset: Asset) {
    try {
      await api.setVehicleArchived(asset.id, false);
      toast.success(t('vehicles.restored_done', { name: asset.name }));
      refresh();
    } catch (e) {
      toast.error(errorText(e));
    }
  }

  async function openCostCategories() {
    costCategoriesOpener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    costCategoriesOpen = true;
    await tick();
    costCategoriesDialog?.focus();
  }

  function closeCostCategories() {
    costCategoriesOpen = false;
    costCategoriesOpener?.focus();
    costCategoriesOpener = null;
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key !== 'Escape' || transactionDialogOpen() || !costCategoriesOpen) return;
    event.preventDefault();
    closeCostCategories();
  }
</script>

<svelte:window onkeydown={onKeydown} />

{#snippet vehicleRow(asset: Asset)}
  {@const row = asset.archived ? undefined : figures.get(asset.id)}
  {@const reminders = remindersByVehicle.get(asset.id) ?? []}
  <tr class:archived={asset.archived}>
    <th scope="row" class="name-cell">
      <div class="name-stack">
        <a class="name" href="/vehicles/{asset.id}">{asset.archived ? t('tx.vehicle_archived', { name: asset.name }) : asset.name}</a>
        {#if purchase(asset)}<span class="sub muted">{purchase(asset)}</span>{/if}
      </div>
    </th>
    <td class="num num-col">{row ? base(row.average_monthly_cost) : '–'}</td>
    <td class="num num-col">{costPerKmText(row?.cost_per_km, app.baseCurrency)}</td>
    <td class="num num-col">{consumptionText(row?.consumption)}</td>
    <td class="num num-col">{kmText(row?.km)}</td>
    <td class="reminder-col">
      {#if reminders.length > 0}
        <span class="reminder-cell">
          <span class="flag {reminders[0].status}">{t(reminders[0].status === 'overdue' ? 'vehicles.reminder_overdue' : 'vehicles.reminder_upcoming', { title: reminders[0].title })}</span>
          {#if reminders.length > 1}<span class="more" title={reminders.slice(1).map((r) => r.title).join(', ')}>+{reminders.length - 1}</span>{/if}
        </span>
      {/if}
    </td>
    <td class="actions-col">
      <div class="actions">
        <button class="btn ghost icon-btn" type="button" aria-label={t('properties.edit_named', { name: asset.name })} title={t('common.edit')} onclick={() => openEditor(asset)}><Icon name="edit" size={16} /></button>
        {#if asset.archived}
          <button class="btn ghost icon-btn" type="button" aria-label="{t('common.restore')}: {asset.name}" title={t('common.restore')} onclick={() => restore(asset)}><Icon name="refresh" size={16} /></button>
        {/if}
      </div>
    </td>
  </tr>
{/snippet}

<div class="page">
  <div class="page-head">
    <h1>{t('vehicles.title')}</h1>
    {#if enabled && loaded}
      <div class="tools">
        <button class="btn" type="button" onclick={openCostCategories}>{t('vehicle_categories.open')}</button>
        {#if archived.length > 0}
          <button class="btn" type="button" aria-pressed={showArchived} onclick={() => (showArchived = !showArchived)}>
            {showArchived ? t('vehicles.hide_archived') : t('vehicles.show_archived', { count: archived.length })}
          </button>
        {/if}
        {#if active.length > 0}
          <button class="btn primary" type="button" onclick={() => openEditor(null)}><Icon name="plus" size={18} stroke={2} />{t('vehicles.new')}</button>
        {/if}
      </div>
    {/if}
  </div>

  {#if !enabled}
    <div class="card notice">
      <p>{t('vehicles.module_off')}</p>
      <a class="btn" href="/settings">{t('properties.open_settings')}</a>
    </div>
  {:else if loaded}
    {#if active.length === 0}
      <section class="card empty-state" aria-labelledby="vehicles-empty-title">
        <span class="empty-icon"><Icon name="vehicle" size={30} /></span>
        <h2 id="vehicles-empty-title">{t('vehicles.empty_title')}</h2>
        <p class="muted">{t('vehicles.empty_text')}</p>
        <button class="btn primary" type="button" onclick={() => openEditor(null)}>{t('vehicles.new')}</button>
      </section>
    {/if}

    {#if vehicleAlerts.reminders.length > 0}
      <section class="card alerts" aria-labelledby="vehicles-alerts-title">
        <h2 id="vehicles-alerts-title">{t('vehicles.alerts_title', { count: vehicleAlerts.reminders.length })}</h2>
        <ul>
          {#each shownReminders as reminder (reminder.id)}
            <li>
              <ReminderPill {reminder} short />
              <a href="/vehicles/{reminder.asset_id}">{reminder.title} · {reminder.asset_name} · {dueText(reminder)}</a>
            </li>
          {/each}
        </ul>
        {#if vehicleAlerts.reminders.length > 4}
          <button class="link-btn" type="button" aria-expanded={allReminders} onclick={() => (allReminders = !allReminders)}>
            {allReminders ? t('vehicles.alerts_collapse') : t('vehicles.alerts_all', { count: vehicleAlerts.reminders.length })}
          </button>
        {/if}
      </section>
    {/if}

    {#if active.length > 0 || (showArchived && archived.length > 0)}
      <div class="between">
        {#if canCompare}
          <div class="segmented" role="tablist" aria-label={t('vehicles.view')}>
            <button type="button" role="tab" aria-selected={shownView === 'list'} onclick={() => (view = 'list')}>{t('vehicles.view_list')}</button>
            <button type="button" role="tab" aria-selected={shownView === 'comparison'} onclick={() => (view = 'comparison')}>{t('vehicles.view_comparison')}</button>
          </div>
        {:else}
          <span></span>
        {/if}
        {#if shownView === 'list'}
          {#if active.length > 0}<span class="small muted">{listPeriod}</span>{/if}
        {:else}
          <select class="input period-select" aria-label={t('vehicles.period_choice')} value={String(period)} onchange={(e) => choosePeriod(e.currentTarget.value)}>
            {#each periods as option (option)}<option value={String(option)}>{periodLabel(option)}</option>{/each}
          </select>
        {/if}
      </div>

      {#if shownView === 'list'}
        <div class="card table-card">
          <table>
            <thead>
              <tr>
                <th scope="col">{t('vehicles.vehicle')}</th>
                <th scope="col" class="num-col">{t('vehicles.average')}</th>
                <th scope="col" class="num-col">{t('vehicles.cost_per_km')}</th>
                <th scope="col" class="num-col">{t('vehicles.consumption')}</th>
                <th scope="col" class="num-col">{t('vehicles.distance')}</th>
                <th scope="col" class="reminder-col">{t('vehicles.reminders')}</th>
                <th scope="col" class="actions-col"><span class="visually-hidden">{t('properties.actions')}</span></th>
              </tr>
            </thead>
            <tbody>
              {#each active as asset (asset.id)}{@render vehicleRow(asset)}{/each}
              {#if showArchived}
                {#each archived as asset (asset.id)}{@render vehicleRow(asset)}{/each}
              {/if}
            </tbody>
          </table>
        </div>
      {:else}
        <div class="card table-card">
          <table aria-label={t('vehicles.comparison_title', { from: monthLabel(range.from), to: monthInText(range.to) })}>
            <thead>
              <tr>
                <th scope="col">{t('vehicles.vehicle')}</th>
                <th scope="col" class="num-col">{t('vehicles.average')}</th>
                <th scope="col" class="num-col">{t('vehicles.cost_per_km')}</th>
                <th scope="col" class="num-col">{t('vehicles.consumption')}</th>
                <th scope="col" class="num-col">{t('vehicles.distance')}</th>
                <th scope="col" class="num-col">{t('vehicles.fuel')}</th>
                <th scope="col" class="num-col last-col">{t('vehicles.total_costs')}</th>
              </tr>
            </thead>
            <tbody>
              {#each comparisonRows as row (row.asset_id)}
                <tr>
                  <th scope="row" class="name-cell"><a class="name" href="/vehicles/{row.asset_id}">{row.name}</a></th>
                  <td class="num num-col">{base(row.average_monthly_cost)}</td>
                  <td class="num num-col">{costPerKmText(row.cost_per_km, app.baseCurrency)}</td>
                  <td class="num num-col">{consumptionText(row.consumption)}</td>
                  <td class="num num-col">{kmText(row.km)}</td>
                  <td class="num num-col">{base(row.fuel_costs)}</td>
                  <td class="num num-col last-col">{base(row.total_costs)}</td>
                </tr>
              {/each}
            </tbody>
            {#if comparisonRows.length > 0}
              <tfoot>
                <tr>
                  <th scope="row" class="name-cell">{t('vehicles.total')}</th>
                  <td class="num num-col">{base(totals.average)}</td>
                  <td class="num num-col">{costPerKmText(totals.costPerKm, app.baseCurrency)}</td>
                  <td class="num num-col">–</td>
                  <td class="num num-col">{kmText(totals.km)}</td>
                  <td class="num num-col">{base(totals.fuel)}</td>
                  <td class="num num-col last-col">{base(totals.costs)}</td>
                </tr>
              </tfoot>
            {/if}
          </table>
        </div>

        {#if comparisonRows.length > 0}
          <section class="card bars" aria-labelledby="vehicles-average-title">
            <h2 id="vehicles-average-title">{t('vehicles.average_chart')}</h2>
            {#each comparisonRows as row, i (row.asset_id)}
              <div class="bar-row">
                <span class="bar-name">{row.name}</span>
                <span class="bar-track" aria-hidden="true"><span class="bar" class:first={i === 0} style="width: {(row.average_monthly_cost / highest) * 100}%"></span></span>
                <span class="num">{base(row.average_monthly_cost)}</span>
              </div>
            {/each}
          </section>
        {/if}
      {/if}
    {/if}
    {#if shownView === 'list'}{@render moduleCategories(categoryMonths, false)}{/if}
  {/if}
</div>

{#if costCategoriesOpen}
  <div class="scrim" role="presentation" {...closeOnBackdrop(closeCostCategories)}>
    <div class="dialog wide" role="dialog" aria-modal="true" aria-label={t('vehicle_categories.title')} tabindex="-1" bind:this={costCategoriesDialog}>
      <CategoryEditor scope="vehicle" />
      <div class="types-actions" data-dialog-footer>
        <button class="btn" type="button" onclick={closeCostCategories}>{t('common.close')}</button>
      </div>
    </div>
  </div>
{/if}

{#if editor}
  <VehicleEditor vehicle={editor.vehicle} onclose={closeEditor} />
{/if}

<style>
  .period-select {
    width: auto;
  }

  .tools {
    display: flex;
    gap: 12px;
    flex-wrap: wrap;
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

  .empty-state {
    padding: 40px 32px;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 14px;
    text-align: center;
  }

  .empty-state h2 {
    font-size: 20px;
  }

  .empty-state p {
    margin: 0;
    max-width: 520px;
    font-size: 14px;
    line-height: 1.6;
  }

  .empty-icon {
    width: 56px;
    height: 56px;
    border-radius: 50%;
    background: var(--accent-soft);
    color: var(--accent-ink);
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .table-card {
    padding: 0;
    overflow-x: auto;
  }

  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 14px;
  }

  thead th {
    padding: 12px 8px;
    text-align: left;
    font-size: 12px;
    font-weight: 600;
    color: var(--muted);
  }

  thead th:first-child,
  .name-cell {
    padding-left: 18px;
  }

  tbody tr {
    border-top: 1px solid var(--line);
  }

  tbody td,
  tbody th {
    padding: 10px 8px;
    vertical-align: middle;
  }

  tr.archived .name,
  tr.archived td.num {
    opacity: 0.7;
  }

  .name-cell {
    text-align: left;
    font-weight: 400;
  }

  .name-stack {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .name {
    font-weight: 600;
    overflow-wrap: anywhere;
  }

  .sub {
    font-size: 12px;
    font-weight: 500;
  }

  .num {
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }

  .num-col {
    text-align: right;
  }

  .actions-col {
    width: 1%;
    padding-right: 12px;
  }

  .actions {
    display: flex;
    gap: 4px;
    justify-content: flex-end;
    white-space: nowrap;
  }

  .visually-hidden {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip: rect(0 0 0 0);
    white-space: nowrap;
  }

  .scrim {
    position: fixed;
    inset: 0;
    background: var(--scrim);
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
    z-index: 50;
    padding: 24px;
  }

  .types-actions {
    display: flex;
    justify-content: flex-end;
    margin-top: 16px;
  }

  .dialog {
    width: 500px;
    max-width: 100%;
    min-height: 0;
    overflow-y: auto;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--radius);
    padding: 24px;
  }

  .dialog.wide {
    width: 760px;
  }

  .icon-btn {
    width: 34px;
    height: 34px;
    padding: 0;
    justify-content: center;
  }

  .small {
    font-size: 12px;
  }

  .alerts {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .alerts h2 {
    font-size: 16px;
  }

  .alerts ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .alerts li {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 13px;
    min-width: 0;
  }

  .alerts a {
    color: var(--ink);
    text-decoration: none;
    overflow-wrap: anywhere;
  }

  .alerts a:hover {
    color: var(--accent-ink);
    text-decoration: underline;
  }

  .link-btn {
    align-self: flex-start;
    padding: 2px 0;
    border: 0;
    background: none;
    font: inherit;
    font-size: 13px;
    font-weight: 600;
    color: var(--accent-ink);
    cursor: pointer;
  }

  .reminder-col {
    padding-left: 20px;
  }

  .reminder-cell {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    flex-wrap: wrap;
  }

  .flag,
  .more {
    padding: 2px 8px;
    border-radius: 999px;
    font-size: 12px;
    font-weight: 600;
    white-space: nowrap;
    background: var(--warn-bg);
    color: var(--warn-fg);
  }

  .flag.overdue {
    background: color-mix(in srgb, var(--expense) 22%, var(--surface));
  }

  .more {
    background: var(--na-bg);
    color: var(--na-fg);
  }

  .between {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    flex-wrap: wrap;
  }

  a.name {
    color: var(--ink);
    text-decoration: underline;
    text-decoration-color: var(--line);
    text-underline-offset: 3px;
  }

  a.name:hover {
    color: var(--accent-ink);
    text-decoration-color: currentColor;
  }

  tfoot tr {
    border-top: 1px solid var(--line);
    background: var(--surface-2);
    font-weight: 700;
  }

  tfoot th,
  tfoot td {
    padding: 10px 8px;
  }

  .last-col {
    padding-right: 18px;
  }

  .bars {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .bars h2 {
    font-size: 16px;
  }

  .bar-row {
    display: grid;
    grid-template-columns: minmax(80px, 120px) minmax(0, 1fr) auto;
    align-items: center;
    gap: 16px;
    font-size: 13px;
  }

  .bar-track {
    height: 10px;
    border-radius: 999px;
    background: var(--surface-2);
    overflow: hidden;
  }

  .bar {
    display: block;
    height: 100%;
    border-radius: 999px;
    background: color-mix(in srgb, var(--accent) 45%, var(--surface));
  }

  .bar.first {
    background: var(--accent);
  }
</style>
