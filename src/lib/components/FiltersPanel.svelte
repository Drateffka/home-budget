<script lang="ts">
  import { tick, type Snippet } from 'svelte';
  import { api, type Account, type AmountRange, type Asset, type Category, type DateRange, type PropertyScope, type TripRow, type TripScope } from '$lib/api';
  import { activeTripFilter, app, dropMissingAsset, propertyFilter, rememberAssetGroups, resetSharedFilters } from '$lib/app.svelte';
  import { amountInput, currencySymbol, currentMonth, dateLabel, moneyShort, parseAmount, today } from '$lib/format';
  import { amountMask } from '$lib/mask';
  import { errorText, t } from '$lib/i18n/index.svelte';
  import { filterInvestments, filterProperties, filterVehicles, propertyLabel } from '$lib/properties';
  import { toast } from '$lib/toast.svelte';
  import Icon from '$lib/components/Icon.svelte';

  let {
    bar,
    title,
    period,
    range = $bindable(),
    amount = $bindable(null),
    amounts,
    allYears = false,
    usedCategories,
    usedAccounts,
    kindFilterOn = false,
    onclear,
    note,
  }: {
    bar: Snippet<[Snippet]>;
    title: string;
    period: string;
    range: DateRange | null;
    amount?: AmountRange | null;
    amounts?: number[];
    allYears?: boolean;
    usedCategories?: Set<number>;
    usedAccounts?: Set<number>;
    kindFilterOn?: boolean;
    onclear?: () => void;
    note?: string;
  } = $props();

  const panelWidth = 360;
  const minPanelHeight = 380;
  const windowMargin = 12;
  const buttonGap = 8;

  let categories = $state<Category[]>([]);
  let accounts = $state<Account[]>([]);
  let properties = $state<Asset[]>([]);
  let vehicles = $state<Asset[]>([]);
  let investments = $state<Asset[]>([]);
  let trips = $state<TripRow[]>([]);
  let loaded = $state(false);
  let loadError = $state('');
  let open = $state(false);
  let panelLeft = $state(0);
  let panelTop = $state(0);
  let button = $state<HTMLButtonElement>();
  let panel = $state<HTMLDivElement>();
  let chipList = $state<HTMLDivElement>();

  const propertiesOn = $derived(app.settings.module_properties === '1');
  const vehiclesOn = $derived(app.settings.module_vehicles === '1');
  const tripsOn = $derived(app.settings.module_trips === '1');
  const investmentsOn = $derived(app.settings.module_investments === '1');
  const assetGroupCount = $derived([properties, vehicles, investments, trips].filter((group) => group.length > 0).length);
  const assetChoices = $derived(assetGroupCount > 0);
  const bothModules = $derived(assetGroupCount > 1);
  const assetLegend = $derived(
    trips.length > 0
      ? bothModules
        ? 'filter.assignment'
        : 'filter.trip'
      : bothModules
        ? 'filter.asset'
        : properties.length > 0
          ? 'filter.property'
          : vehicles.length > 0
            ? 'filter.vehicle'
            : 'filter.investment',
  );
  const scope = $derived(propertyFilter());
  const tripScope = $derived(activeTripFilter());

  $effect(() => {
    void app.version;
    const withProperties = propertiesOn;
    const withVehicles = vehiclesOn;
    const withInvestments = investmentsOn;
    const withTrips = tripsOn;
    let current = true;
    Promise.all([
      api.listCategories(),
      api.listAccounts(currentMonth()),
      withProperties || withVehicles || withInvestments ? api.listAssets(true) : [],
      withTrips ? api.listTrips(true, today()) : [],
    ]).then(
      ([c, a, assets, tripList]) => {
        if (!current) return;
        categories = c.filter((category) => !['property_group', 'vehicle_group', 'trip_group'].includes(category.scope) && (!category.archived || category.usage > 0));
        accounts = a.filter((account) => !account.paired);
        rememberAssetGroups(filterProperties(assets), filterVehicles(assets), filterInvestments(assets));
        properties = withProperties ? filterProperties(assets) : [];
        vehicles = withVehicles ? filterVehicles(assets) : [];
        investments = withInvestments ? filterInvestments(assets) : [];
        trips = tripList;
        loaded = true;
        loadError = '';
        dropMissing();
      },
      (e) => {
        if (!current) return;
        loadError = errorText(e);
        toast.error(loadError);
      },
    );
    return () => {
      current = false;
    };
  });

  function existing(ids: number[], items: { id: number }[]): number[] {
    const kept = ids.filter((id) => items.some((item) => item.id === id));
    return kept.length === ids.length ? ids : kept;
  }

  function dropMissing() {
    app.categoryFilter = existing(app.categoryFilter, categories);
    app.accountFilter = existing(app.accountFilter, accounts);
    dropMissingAsset(properties, vehicles, investments);
    if (typeof app.tripFilter === 'number' && tripsOn && !trips.some((trip) => trip.id === app.tripFilter)) app.tripFilter = null;
  }

  const span = $derived(period.includes(':') ? period.split(':') : period.length === 4 ? [`${period}-01`, `${period}-12`] : [period, period]);
  const periodYear = $derived(Number(span[0].slice(0, 4)));
  const firstMonth = $derived(Number(span[0].slice(5, 7)) - 1);
  const lastDay = $derived(daysBetween(new Date(periodYear, firstMonth, 1), new Date(Number(span[1].slice(0, 4)), Number(span[1].slice(5, 7)), 0)));

  function daysBetween(from: Date, to: Date): number {
    return Math.round((to.getTime() - from.getTime()) / 86400000);
  }

  function dayDate(index: number): string {
    const date = new Date(periodYear, firstMonth, 1 + index);
    return `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, '0')}-${String(date.getDate()).padStart(2, '0')}`;
  }

  function dayIndex(date: string): number {
    const [y, m, d] = date.split('-').map(Number);
    return daysBetween(new Date(periodYear, firstMonth, 1), new Date(y, m - 1, d));
  }

  const rangeFrom = $derived(range ? dayIndex(range.from) : 0);
  const rangeTo = $derived(range ? dayIndex(range.to) : lastDay);

  function setRange(from: number, to: number) {
    range = from === 0 && to === lastDay ? null : { from: dayDate(from), to: dayDate(to) };
  }

  function typeDate(input: HTMLInputElement, end: 'from' | 'to') {
    const value = input.value;
    if (!/^\d{4}-\d{2}-\d{2}$/.test(value) || Number(value.slice(0, 4)) < 1900) return;
    const index = Math.min(Math.max(dayIndex(value), 0), lastDay);
    if (end === 'from') setRange(index, Math.max(index, rangeTo));
    else setRange(Math.min(index, rangeFrom), index);
    input.value = dayDate(end === 'from' ? rangeFrom : rangeTo);
  }

  const amountTop = $derived(amounts && amounts.length > 0 ? amounts[amounts.length - 1] : 0);
  const amountFrom = $derived(amount?.from ?? 0);
  const amountTo = $derived(amount?.to ?? amountTop);
  const amountFromStop = $derived(stopAtOrAbove(amountFrom));
  const amountToStop = $derived(stopAtOrBelow(amountTo));

  function stopAtOrAbove(value: number): number {
    const index = (amounts ?? []).findIndex((stop) => stop >= value);
    return index < 0 ? Math.max((amounts?.length ?? 1) - 1, 0) : index;
  }

  function stopAtOrBelow(value: number): number {
    const index = (amounts ?? []).findLastIndex((stop) => stop <= value);
    return Math.max(index, 0);
  }

  function setAmount(from: number, to: number) {
    amount = from <= 0 && to >= amountTop ? null : { from, to };
  }

  function typeAmount(input: HTMLInputElement, end: 'from' | 'to') {
    const value = parseAmount(input.value);
    if (end === 'from') {
      const from = Math.max(value ?? 0, 0);
      setAmount(from, Math.max(from, amountTo));
    } else {
      const to = value === null ? amountTop : Math.max(value, 0);
      setAmount(Math.min(amountFrom, to), to);
    }
    input.value = amountInput(end === 'from' ? amountFrom : amountTo);
  }

  const groups = $derived(
    [
      { key: 'month.filter_expense_categories', items: categories.filter((c) => c.kind === 'expense' && !ownGroup(c) && (c.scope !== 'trip' || c.usage > 0)) },
      { key: 'month.filter_property_categories', items: categories.filter((c) => c.kind === 'expense' && propertiesOn && c.scope === 'property') },
      { key: 'month.filter_vehicle_categories', items: categories.filter((c) => c.kind === 'expense' && vehiclesOn && c.scope === 'vehicle') },
      { key: 'month.filter_trip_categories', items: categories.filter((c) => c.kind === 'expense' && tripsOn && c.scope === 'trip') },
      { key: 'month.filter_income_categories', items: categories.filter((c) => c.kind === 'income') },
    ]
      .map((group) => ({ key: group.key, items: offered(group.items, usedCategories, app.categoryFilter) }))
      .filter((group) => group.items.length > 0),
  );
  const accountChoices = $derived(offered(accounts, usedAccounts, app.accountFilter));

  function ownGroup(category: Category) {
    return (propertiesOn && category.scope === 'property') || (vehiclesOn && category.scope === 'vehicle') || (tripsOn && category.scope === 'trip');
  }

  type Choice = { id: number; name: string; archived: boolean };

  function offered<T extends Choice>(items: T[], used: Set<number> | undefined, chosen: number[]): T[] {
    return items
      .filter((item) => !used || used.has(item.id) || chosen.includes(item.id))
      .sort((a, b) => (used ? 0 : Number(a.archived) - Number(b.archived)) || a.name.localeCompare(b.name));
  }

  function choiceLabel(item: Choice, used: Set<number> | undefined): string {
    return !used && item.archived ? t('filter.archived', { name: item.name }) : item.name;
  }

  function toggled(ids: number[], id: number, on: boolean): number[] {
    const others = ids.filter((other) => other !== id);
    return on ? [...others, id] : others;
  }

  type Chip = { key: string; name: string; remove: () => void };

  function nameOf(items: { id: number; name: string }[], id: number): string {
    return items.find((item) => item.id === id)?.name ?? '…';
  }

  function propertyName(chosen: PropertyScope): string {
    if (chosen === 'any') return t('filter.only_properties');
    if (chosen === 'vehicles') return t('filter.only_vehicles');
    if (chosen === 'investments') return t('filter.only_investments');
    const investment = investments.find((i) => i.id === chosen);
    if (investment) return vehicleLabel(investment);
    const property = properties.find((p) => p.id === chosen);
    if (property) return propertyLabel(property);
    const vehicle = vehicles.find((v) => v.id === chosen);
    return vehicle ? vehicleLabel(vehicle) : '…';
  }

  function tripName(chosen: TripScope): string {
    if (chosen === 'any') return t('filter.only_trips');
    const trip = trips.find((item) => item.id === chosen);
    return t('filter.trip_chip', { name: trip ? trip.name : '…' });
  }

  function tripLabel(trip: TripRow): string {
    return trip.archived ? t('filter.archived', { name: trip.name }) : trip.name;
  }

  function chooseAsset(value: PropertyScope) {
    app.assetFilter = value;
    app.tripFilter = null;
  }

  function chooseTrip(value: TripScope) {
    app.tripFilter = value;
    app.assetFilter = null;
  }

  function vehicleLabel(vehicle: Asset): string {
    return vehicle.archived ? t('filter.archived', { name: vehicle.name }) : vehicle.name;
  }

  const chips = $derived.by(() => {
    const list: Chip[] = [];
    if (scope !== null) list.push({ key: 'property', name: propertyName(scope), remove: () => (app.assetFilter = null) });
    if (tripScope !== null) list.push({ key: 'trip', name: tripName(tripScope), remove: () => (app.tripFilter = null) });
    if (range && !allYears) list.push({ key: 'dates', name: `${dateLabel(range.from)} – ${dateLabel(range.to)}`, remove: () => (range = null) });
    if (amount && amounts) {
      const name = t('month.filter_amount_chip', { from: moneyShort(amount.from, app.baseCurrency), to: moneyShort(amount.to, app.baseCurrency) });
      list.push({ key: 'amount', name, remove: () => (amount = null) });
    }
    for (const id of app.categoryFilter) {
      list.push({ key: `c${id}`, name: nameOf(categories, id), remove: () => (app.categoryFilter = toggled(app.categoryFilter, id, false)) });
    }
    for (const id of app.accountFilter) {
      list.push({ key: `a${id}`, name: nameOf(accounts, id), remove: () => (app.accountFilter = toggled(app.accountFilter, id, false)) });
    }
    return list;
  });
  const anyFilterOn = $derived(chips.length > 0 || kindFilterOn);

  async function removeChip(index: number) {
    chips[index].remove();
    await tick();
    const buttons = chipList?.querySelectorAll<HTMLButtonElement>('button.chip-remove') ?? [];
    (buttons[Math.min(index, buttons.length - 1)] ?? button)?.focus();
  }

  export async function clear() {
    resetSharedFilters();
    range = null;
    amount = null;
    onclear?.();
    if (open) return;
    await tick();
    button?.focus();
  }

  function place() {
    if (!button) return;
    const anchor = button.getBoundingClientRect();
    const { clientWidth, clientHeight } = document.documentElement;
    const below = anchor.bottom + buttonGap;
    const lowestTop = clientHeight - windowMargin - minPanelHeight;
    const left = below <= lowestTop ? anchor.left : anchor.left - buttonGap - panelWidth;
    panelLeft = Math.max(windowMargin, Math.min(left, clientWidth - windowMargin - panelWidth));
    panelTop = Math.max(windowMargin, Math.min(below, lowestTop));
  }

  $effect(() => {
    if (!open) return;
    let frame = requestAnimationFrame(function follow() {
      place();
      frame = requestAnimationFrame(follow);
    });
    return () => cancelAnimationFrame(frame);
  });

  async function openPanel() {
    place();
    open = true;
    await tick();
    panel?.querySelector<HTMLElement>('input[type="radio"]:checked, input[type="range"], input[type="checkbox"]')?.focus();
  }

  function closePanel() {
    open = false;
    button?.focus();
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key !== 'Escape') return;
    event.stopPropagation();
    closePanel();
  }

  function onWindowPointerdown(event: PointerEvent) {
    if (!open || !(event.target instanceof Node)) return;
    if (!panel?.contains(event.target) && !button?.contains(event.target)) open = false;
  }
</script>

<svelte:window onpointerdown={onWindowPointerdown} />

{#snippet propertyChoice(value: PropertyScope, label: string)}
  <label class="check"><input type="radio" name="filter-property" checked={scope === value && (value !== null || tripScope === null)} onchange={() => chooseAsset(value)} /><span>{label}</span></label>
{/snippet}

{#snippet tripChoice(value: TripScope, label: string)}
  <label class="check"><input type="radio" name="filter-property" checked={tripScope === value} onchange={() => chooseTrip(value)} /><span>{label}</span></label>
{/snippet}

{#snippet filtersButton()}
  <button class="chip filters-button" class:active={chips.length > 0} type="button" bind:this={button} aria-haspopup="dialog" aria-expanded={open} aria-controls="filters-panel" onclick={() => (open ? closePanel() : openPanel())}>
    {chips.length > 0 ? `${t('month.filters')} · ${chips.length}` : t('month.filters')}
    <Icon name="chevron-down" size={16} stroke={2} />
  </button>
  {#if open}
    <div
      class="filters-panel card"
      id="filters-panel"
      role="dialog"
      tabindex="-1"
      aria-label={t(title)}
      bind:this={panel}
      onkeydown={onKeydown}
      style:width="{panelWidth}px"
      style:left="{panelLeft}px"
      style:top="{panelTop}px"
      style:max-height="calc(100vh - {panelTop + windowMargin}px)"
    >
      <div class="panel-head">
        <h2>{t(title)}</h2>
        <button class="btn icon ghost" type="button" aria-label={t('month.filters_close')} title={t('month.filters_close')} onclick={closePanel}><Icon name="close" size={18} stroke={2} /></button>
      </div>
      <div class="panel-body">
        {#if loadError}<p class="error" role="alert">{loadError}</p>{/if}
        {#if assetChoices}
          <fieldset>
            <legend>{t(assetLegend)}</legend>
            {@render propertyChoice(null, t(trips.length > 0 && bothModules ? 'filter.any_assignment' : bothModules || (properties.length === 0 && investments.length === 0 && trips.length === 0) ? 'filter.any_asset' : 'filter.any'))}
            {#if properties.length > 0}{@render propertyChoice('any', t('filter.only_properties'))}{/if}
            {#if vehicles.length > 0}{@render propertyChoice('vehicles', t('filter.only_vehicles'))}{/if}
            {#if investments.length > 0}{@render propertyChoice('investments', t('filter.only_investments'))}{/if}
            {#if trips.length > 0}{@render tripChoice('any', t('filter.only_trips'))}{/if}
            {#if bothModules && properties.length > 0}<span class="group-title">{t('filter.group_properties')}</span>{/if}
            {#each properties as property (property.id)}
              {@render propertyChoice(property.id, propertyLabel(property))}
            {/each}
            {#if bothModules && vehicles.length > 0}<span class="group-title">{t('filter.group_vehicles')}</span>{/if}
            {#each vehicles as vehicle (vehicle.id)}
              {@render propertyChoice(vehicle.id, vehicleLabel(vehicle))}
            {/each}
            {#if bothModules && investments.length > 0}<span class="group-title">{t('filter.group_investments')}</span>{/if}
            {#each investments as investment (investment.id)}
              {@render propertyChoice(investment.id, vehicleLabel(investment))}
            {/each}
            {#if bothModules && trips.length > 0}<span class="group-title">{t('filter.group_trips')}</span>{/if}
            {#each trips as trip (trip.id)}
              {@render tripChoice(trip.id, tripLabel(trip))}
            {/each}
          </fieldset>
        {/if}
        {#if allYears}
          <p class="muted small">{t('month.filter_dates_all_years')}</p>
        {:else}
          <fieldset>
            <legend>{t('month.filter_dates')}</legend>
            <div class="range">
              <div class="range-head">
                <span>{t('month.filter_from')}:</span>
                <input class="input date" type="date" min={dayDate(0)} max={dayDate(lastDay)} value={dayDate(rangeFrom)} aria-label={t('month.filter_from_date')} oninput={(e) => typeDate(e.currentTarget, 'from')} onblur={(e) => (e.currentTarget.value = dayDate(rangeFrom))} />
              </div>
              <input type="range" min="0" max={lastDay} step="1" value={rangeFrom} aria-label={t('month.filter_from')} aria-valuetext={dateLabel(dayDate(rangeFrom))} oninput={(e) => {
                  setRange(Math.min(Number(e.currentTarget.value), rangeTo), rangeTo);
                  e.currentTarget.value = String(rangeFrom);
                }} />
            </div>
            <div class="range">
              <div class="range-head">
                <span>{t('month.filter_to')}:</span>
                <input class="input date" type="date" min={dayDate(0)} max={dayDate(lastDay)} value={dayDate(rangeTo)} aria-label={t('month.filter_to_date')} oninput={(e) => typeDate(e.currentTarget, 'to')} onblur={(e) => (e.currentTarget.value = dayDate(rangeTo))} />
              </div>
              <input type="range" min="0" max={lastDay} step="1" value={rangeTo} aria-label={t('month.filter_to')} aria-valuetext={dateLabel(dayDate(rangeTo))} oninput={(e) => {
                  setRange(rangeFrom, Math.max(Number(e.currentTarget.value), rangeFrom));
                  e.currentTarget.value = String(rangeTo);
                }} />
            </div>
          </fieldset>
        {/if}
        {#if amounts}
          <fieldset>
            <legend>{t('month.filter_amount', { symbol: currencySymbol(app.baseCurrency) })}</legend>
            <div class="range">
              <div class="range-head">
                <span>{t('month.filter_amount_from')}:</span>
                <input class="input num amount" inputmode="decimal" value={amountInput(amountFrom)} aria-label={t('month.filter_amount_min_input')} use:amountMask onchange={(e) => typeAmount(e.currentTarget, 'from')} />
              </div>
              <input type="range" min="0" max={Math.max(amounts.length - 1, 0)} step="1" value={amountFromStop} aria-label={t('month.filter_amount_min')} aria-valuetext={moneyShort(amounts[amountFromStop] ?? 0, app.baseCurrency)} oninput={(e) => {
                  setAmount(Math.min(amounts[Number(e.currentTarget.value)] ?? 0, amountTo), amountTo);
                  e.currentTarget.value = String(amountFromStop);
                }} />
            </div>
            <div class="range">
              <div class="range-head">
                <span>{t('month.filter_amount_to')}:</span>
                <input class="input num amount" inputmode="decimal" value={amountInput(amountTo)} aria-label={t('month.filter_amount_max_input')} use:amountMask onchange={(e) => typeAmount(e.currentTarget, 'to')} />
              </div>
              <input type="range" min="0" max={Math.max(amounts.length - 1, 0)} step="1" value={amountToStop} aria-label={t('month.filter_amount_max')} aria-valuetext={moneyShort(amounts[amountToStop] ?? 0, app.baseCurrency)} oninput={(e) => {
                  setAmount(amountFrom, Math.max(amounts[Number(e.currentTarget.value)] ?? 0, amountFrom));
                  e.currentTarget.value = String(amountToStop);
                }} />
            </div>
          </fieldset>
        {/if}
        {#each groups as group (group.key)}
          <fieldset>
            <legend>{t(group.key)}</legend>
            {#each group.items as item (item.id)}
              <label class="check"><input type="checkbox" checked={app.categoryFilter.includes(item.id)} onchange={(e) => (app.categoryFilter = toggled(app.categoryFilter, item.id, e.currentTarget.checked))} /><span>{choiceLabel(item, usedCategories)}</span></label>
            {/each}
          </fieldset>
        {/each}
        {#if accountChoices.length > 0}
          <fieldset>
            <legend>{t('month.filter_accounts')}</legend>
            {#each accountChoices as item (item.id)}
              <label class="check"><input type="checkbox" checked={app.accountFilter.includes(item.id)} onchange={(e) => (app.accountFilter = toggled(app.accountFilter, item.id, e.currentTarget.checked))} /><span>{choiceLabel(item, usedAccounts)}</span></label>
            {/each}
          </fieldset>
        {/if}
        {#if loaded && groups.length === 0 && accountChoices.length === 0}
          <p class="muted small">{t('month.filter_nothing')}</p>
        {/if}
      </div>
      <div class="panel-foot" data-dialog-footer>
        <button class="btn" type="button" onclick={clear}>{t('month.filters_clear')}</button>
      </div>
    </div>
  {/if}
{/snippet}

<div>
  {@render bar(filtersButton)}
  {#if anyFilterOn}
    <div class="active-filters" role="group" aria-label={t('month.active_filters')} bind:this={chipList}>
      {#each chips as chip, i (chip.key)}
        <span class="filter-chip">
          <span>{chip.name}</span>
          <button class="chip-remove" type="button" aria-label={t('month.filter_remove', { name: chip.name })} title={t('month.filter_remove', { name: chip.name })} onclick={() => removeChip(i)}><Icon name="close" size={14} stroke={2} /></button>
        </span>
      {/each}
      <button class="link" type="button" onclick={clear}>{t('month.filters_clear')}</button>
    </div>
  {/if}
  <p class="note muted" aria-live="polite">{anyFilterOn && note ? t(note) : ''}</p>
</div>

<style>
  .filters-button {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }

  .filters-button.active {
    border-color: var(--accent);
    box-shadow: inset 0 0 0 1px var(--accent);
    font-weight: 600;
  }

  .filters-panel {
    position: fixed;
    z-index: 10;
    padding: 0;
    display: flex;
    flex-direction: column;
    box-shadow: 0 8px 24px rgb(0 0 0 / 0.16);
  }

  .panel-head,
  .panel-foot {
    flex: none;
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 8px;
    padding: 10px 16px;
  }

  .panel-head {
    border-bottom: 1px solid var(--line);
  }

  .panel-head h2 {
    font-size: 15px;
  }

  .panel-foot {
    border-top: 1px solid var(--line);
    justify-content: flex-end;
  }

  .panel-body {
    min-height: 0;
    overflow-y: auto;
    padding: 12px 16px;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .panel-body p {
    margin: 0;
  }

  .small {
    font-size: 12px;
  }

  fieldset {
    margin: 0;
    padding: 0;
    border: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-width: 0;
  }

  .group-title {
    margin-top: 4px;
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--muted);
  }

  legend {
    padding: 0;
    margin-bottom: 6px;
    font-size: 12px;
    font-weight: 600;
    color: var(--muted);
  }

  .range {
    display: flex;
    flex-direction: column;
    gap: 4px;
    font-size: 13px;
  }

  .range input[type='range'] {
    width: 100%;
  }

  .range-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .range-head .date,
  .range-head .amount {
    width: 150px;
    height: 28px;
    padding: 0 8px;
    font-size: 13px;
  }

  .check {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    font-size: 13px;
    cursor: pointer;
  }

  .check input {
    flex: none;
  }

  .check span {
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .active-filters {
    margin-top: 12px;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 8px;
  }

  .filter-chip {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    min-width: 0;
    min-height: 28px;
    padding: 3px 4px 3px 12px;
    border-radius: 14px;
    background: var(--accent-soft);
    font-size: 12px;
  }

  .filter-chip > span {
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .chip-remove {
    width: 22px;
    height: 22px;
    flex: none;
    display: flex;
    align-items: center;
    justify-content: center;
    border: 0;
    border-radius: 999px;
    background: transparent;
    color: var(--ink);
    cursor: pointer;
  }

  .chip-remove:hover {
    background: var(--surface);
  }

  .chip-remove:focus-visible {
    outline: 2px solid var(--accent);
  }

  .link {
    padding: 0;
    border: 0;
    background: none;
    color: var(--accent-ink);
    font: inherit;
    font-size: 13px;
    text-decoration: underline;
    cursor: pointer;
  }

  .note {
    margin: 0;
    font-size: 12px;
  }

  .note:not(:empty) {
    margin-top: 8px;
  }
</style>
