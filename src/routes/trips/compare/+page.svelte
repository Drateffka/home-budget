<script lang="ts">
  import { goto } from '$app/navigation';
  import { page } from '$app/state';
  import { api, type ComparedTrip, type TripComparison, type TripRow } from '$lib/api';
  import { app } from '$lib/app.svelte';
  import { money, today } from '$lib/format';
  import { errorText, t } from '$lib/i18n/index.svelte';
  import { daysUntil, tripDates } from '$lib/trips';
  import { pluralKey } from '$lib/vehicles';
  import Icon from '$lib/components/Icon.svelte';
  import TripCompareDialog from '$lib/components/TripCompareDialog.svelte';

  const MAX = 5;
  const enabled = $derived(app.settings.module_trips === '1');
  const ids = $derived(
    (page.url.searchParams.get('ids') ?? '')
      .split(',')
      .map(Number)
      .filter((id) => Number.isInteger(id) && id > 0),
  );

  let comparison = $state<TripComparison | null>(null);
  let loadError = $state('');
  let allTrips = $state<TripRow[]>([]);
  let picking = $state(false);
  let opener: HTMLElement | null = null;

  $effect(() => {
    if (!enabled) goto('/', { replaceState: true });
  });

  $effect(() => {
    void app.version;
    const chosen = ids;
    if (!enabled) return;
    let current = true;
    api.compareTrips(chosen, today()).then(
      (result) => {
        if (!current) return;
        comparison = result;
        loadError = '';
      },
      (e) => {
        if (!current) return;
        comparison = null;
        loadError = errorText(e);
      },
    );
    api.listTrips(true, today()).then(
      (list) => {
        if (current) allTrips = list;
      },
      () => {
        if (current) allTrips = [];
      },
    );
    return () => {
      current = false;
    };
  });

  function show(list: number[]) {
    goto(`/trips/compare?ids=${list.join(',')}`, { replaceState: true, keepFocus: true });
  }

  function remove(id: number) {
    show(ids.filter((other) => other !== id));
  }

  function openPicker() {
    opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    picking = true;
  }

  function closePicker() {
    picking = false;
    if (opener?.isConnected) opener.focus();
    opener = null;
  }

  function sub(trip: ComparedTrip): string {
    const parts = [tripDates(trip.start_date, trip.end_date)];
    if (trip.start_date) {
      const days = daysUntil(trip.start_date, today());
      if (days > 0) parts.push(t(pluralKey('trips.starts_in', days), { count: days }));
    }
    return parts.filter((part) => part !== '').join(' · ');
  }

  const amount = (value: number | null) => (value === null || value === 0 ? '–' : money(value, app.baseCurrency, 0));
</script>

<div class="page">
  <a class="back" href="/trips"><Icon name="left" size={16} />{t('trips.back')}</a>
  <div class="page-head">
    <h1>{t('trips.comparison')}</h1>
    {#if comparison}
      <div class="picks">
        {#each comparison.trips as trip (trip.id)}
          <span class="pick">
            {trip.name}
            <button class="pick-x" type="button" aria-label={t('trips.compare_remove', { name: trip.name })} title={t('common.delete')} disabled={comparison.trips.length <= 2} onclick={() => remove(trip.id)}><Icon name="close" size={14} stroke={2} /></button>
          </span>
        {/each}
        {#if comparison.trips.length < MAX && allTrips.length > comparison.trips.length}
          <button class="pick add" type="button" onclick={openPicker}>{t('trips.compare_add')}</button>
        {/if}
      </div>
    {/if}
  </div>

  {#if loadError}
    <p class="error" role="alert">{loadError}</p>
  {:else if comparison}
    {@const trips = comparison.trips}
    <div class="card table-card">
      <table class="cmp">
        <caption class="visually-hidden">{t('trips.comparison')}</caption>
        <colgroup><col class="label-col" />{#each trips as trip (trip.id)}<col />{/each}</colgroup>
        <thead>
          <tr>
            <td></td>
            {#each trips as trip (trip.id)}
              <th scope="col"><a href="/trips/{trip.id}">{trip.name}</a><small>{sub(trip)}</small></th>
            {/each}
          </tr>
        </thead>
        <tbody>
          <tr>
            <th scope="row">{t('trips.compare_days')}</th>
            {#each trips as trip (trip.id)}<td>{trip.days ?? '–'}</td>{/each}
          </tr>
          <tr>
            <th scope="row">{t('trips.people')}</th>
            {#each trips as trip (trip.id)}<td>{trip.people}</td>{/each}
          </tr>
          <tr class="key">
            <th scope="row">{t('trips.total')}</th>
            {#each trips as trip (trip.id)}<td>{money(trip.total, app.baseCurrency, 0)}</td>{/each}
          </tr>
          <tr class="key">
            <th scope="row">{t('trips.per_person')}</th>
            {#each trips as trip (trip.id)}
              <td class:best={comparison.lowest_per_person === trip.id}>{money(trip.per_person, app.baseCurrency, 0)}{#if comparison.lowest_per_person === trip.id}<span class="visually-hidden"> ({t('trips.compare_lowest')})</span>{/if}</td>
            {/each}
          </tr>
          <tr>
            <th scope="row">{t('trips.per_day')}</th>
            {#each trips as trip (trip.id)}<td>{trip.per_day === null ? '–' : money(trip.per_day, app.baseCurrency, 0)}</td>{/each}
          </tr>
          <tr class="key">
            <th scope="row">{t('trips.per_person_day')}</th>
            {#each trips as trip (trip.id)}
              <td class:best={comparison.lowest_per_person_day === trip.id}>{trip.per_person_day === null ? '–' : money(trip.per_person_day, app.baseCurrency, 0)}{#if comparison.lowest_per_person_day === trip.id}<span class="visually-hidden"> ({t('trips.compare_lowest')})</span>{/if}</td>
            {/each}
          </tr>
          {#if comparison.categories.length > 0}
            <tr class="group"><th scope="rowgroup" colspan={trips.length + 1}>{t('trips.categories')}</th></tr>
            {#each comparison.categories as category (category.name)}
              <tr>
                <th scope="row">{category.name}</th>
                {#each category.amounts as value, index (index)}<td>{amount(value)}</td>{/each}
              </tr>
            {/each}
          {/if}
          <tr>
            <th scope="row">{t('trips.compare_outside')}</th>
            {#each trips as trip (trip.id)}<td>{amount(trip.outside_total)}</td>{/each}
          </tr>
        </tbody>
      </table>
    </div>
  {/if}
</div>

{#if picking && comparison}
  <TripCompareDialog trips={allTrips} selected={ids} onclose={closePicker} onpick={(list) => { picking = false; opener = null; show(list); }} />
{/if}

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

  .picks {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
  }

  .pick {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 32px;
    padding: 0 6px 0 12px;
    border: 1px solid var(--line);
    border-radius: 999px;
    background: var(--surface);
    color: inherit;
    font: inherit;
    font-size: 13px;
    font-weight: 600;
  }

  .pick.add {
    padding: 0 12px;
    border-style: dashed;
    color: var(--accent-ink);
    cursor: pointer;
  }

  .pick-x {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 22px;
    height: 22px;
    padding: 0;
    border: 0;
    border-radius: 50%;
    background: none;
    color: var(--muted);
    cursor: pointer;
  }

  .pick-x:disabled {
    opacity: 0.4;
    cursor: default;
  }

  .table-card {
    padding: 0;
  }

  .cmp {
    width: 100%;
    border-collapse: collapse;
    table-layout: fixed;
    font-variant-numeric: tabular-nums;
  }

  .label-col {
    width: 17%;
  }

  .cmp th,
  .cmp td {
    padding: 9px 12px;
    border-top: 1px solid var(--line);
    text-align: right;
    font-size: 13px;
    overflow-wrap: anywhere;
  }

  .cmp thead th,
  .cmp thead td {
    border-top: 0;
    font-size: 14px;
    font-weight: 700;
    vertical-align: bottom;
  }

  .cmp thead a {
    color: var(--ink);
    text-decoration: none;
  }

  .cmp thead a:hover {
    text-decoration: underline;
  }

  .cmp thead small {
    display: block;
    color: var(--muted);
    font-size: 11px;
    font-weight: 600;
  }

  .cmp tbody th {
    text-align: left;
    color: var(--muted);
    font-size: 12px;
    font-weight: 600;
  }

  .cmp tr.key td {
    font-size: 14px;
    font-weight: 700;
  }

  .cmp tr.group th {
    padding: 6px 12px;
    background: var(--bg);
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.04em;
    text-transform: uppercase;
  }

  .cmp td.best {
    color: var(--accent-ink);
    font-weight: 800;
  }

  .cmp td.best::before {
    content: '';
    display: inline-block;
    width: 6px;
    height: 6px;
    margin-right: 6px;
    border-radius: 50%;
    background: var(--accent);
    vertical-align: middle;
  }
</style>
