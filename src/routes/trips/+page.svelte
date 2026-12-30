<script lang="ts">
  import { goto } from '$app/navigation';
  import { api, type CategoryMonth, type TripRow } from '$lib/api';
  import { app } from '$lib/app.svelte';
  import { heatWindow, moduleCategories } from '$lib/components/HeatMap.svelte';
  import { toast } from '$lib/toast.svelte';
  import { money, today } from '$lib/format';
  import { errorText, t } from '$lib/i18n/index.svelte';
  import { daysUntil, tripDates } from '$lib/trips';
  import { pluralKey } from '$lib/vehicles';
  import Icon from '$lib/components/Icon.svelte';
  import TripCompareDialog from '$lib/components/TripCompareDialog.svelte';
  import TripDialog from '$lib/components/TripDialog.svelte';

  const enabled = $derived(app.settings.module_trips === '1');

  let categoryMonths = $state<CategoryMonth[]>([]);

  $effect(() => {
    void app.version;
    const { from, to } = heatWindow();
    if (!enabled) return;
    let current = true;
    api.categoryMonths(from, to, { scope: null, trip: 'any', categoryIds: [], accountIds: [], range: null }).then(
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

  let trips = $state<TripRow[] | null>(null);
  let loadError = $state('');
  let creating = $state(false);
  let comparing = $state(false);
  let opener: HTMLElement | null = null;

  $effect(() => {
    if (!enabled) goto('/', { replaceState: true });
  });

  $effect(() => {
    void app.version;
    if (!enabled) return;
    api.listTrips(true, today()).then(
      (result) => {
        trips = result;
        loadError = '';
      },
      (e) => (loadError = errorText(e)),
    );
  });

  const active = $derived(trips?.filter((trip) => !trip.archived) ?? []);
  const archived = $derived(trips?.filter((trip) => trip.archived) ?? []);

  function openNew() {
    opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    creating = true;
  }

  function openCompare() {
    opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    comparing = true;
  }

  function closeCompare() {
    comparing = false;
    opener?.focus();
    opener = null;
  }

  function closeNew() {
    creating = false;
    opener?.focus();
    opener = null;
  }

  function meta(trip: TripRow): string {
    return [trip.destination, tripDates(trip.start_date, trip.end_date)].filter((part) => part !== '').join(' · ');
  }

  function soon(trip: TripRow): string {
    if (!trip.start_date) return '';
    const days = daysUntil(trip.start_date, today());
    return days > 0 ? t(pluralKey('trips.in_days', days), { count: days }) : '';
  }
</script>

{#snippet rows(list: TripRow[])}
  {#each list as trip (trip.id)}
    {@const badge = soon(trip)}
    <tr>
      <th scope="row" class="name-cell">
        <span class="name-line">
          <a class="name" href="/trips/{trip.id}">{trip.name}</a>
          {#if badge}<span class="soon">{badge}</span>{/if}
        </span>
        {#if meta(trip)}<span class="muted small">{meta(trip)}</span>{/if}
      </th>
      <td class="r num">{trip.people}</td>
      <td class="r num">{money(trip.total, app.baseCurrency, 0)}</td>
      <td class="r num">{money(trip.per_person, app.baseCurrency, 0)}</td>
      <td class="r num">{trip.per_person_day === null ? '–' : money(trip.per_person_day, app.baseCurrency, 0)}</td>
    </tr>
  {/each}
{/snippet}

{#snippet head()}
  <thead>
    <tr>
      <th scope="col">{t('trips.col_trip')}</th>
      <th scope="col" class="r">{t('trips.people')}</th>
      <th scope="col" class="r">{t('trips.total')}</th>
      <th scope="col" class="r">{t('trips.per_person')}</th>
      <th scope="col" class="r">{t('trips.per_person_day')}</th>
    </tr>
  </thead>
{/snippet}

<div class="page">
  <div class="page-head">
    <h1>{t('trips.title')}</h1>
    <div class="head-actions">
      {#if (trips?.length ?? 0) >= 2}<button class="btn" type="button" onclick={openCompare}>{t('trips.compare')}</button>{/if}
      <button class="btn primary" type="button" onclick={openNew}><Icon name="plus" size={18} stroke={2} />{t('trips.new')}</button>
    </div>
  </div>

  {#if loadError}
    <p class="error" role="alert">{loadError}</p>
  {:else if trips && trips.length === 0}
    <div class="card empty-state">
      <Icon name="suitcase" size={32} />
      <p>{t('trips.empty')}</p>
      <button class="btn primary" type="button" onclick={openNew}><Icon name="plus" size={18} stroke={2} />{t('trips.new')}</button>
    </div>
  {:else if trips}
    {#if active.length > 0}
      <div class="card table-card">
        <table>
          {@render head()}
          <tbody>{@render rows(active)}</tbody>
        </table>
      </div>
    {/if}
    {#if archived.length > 0}
      <details class="archived" open={active.length === 0}>
        <summary>{t('trips.archived_list', { count: archived.length })}</summary>
        <div class="card table-card">
          <table>
            {@render head()}
            <tbody>{@render rows(archived)}</tbody>
          </table>
        </div>
      </details>
    {/if}
    {@render moduleCategories(categoryMonths, false)}
  {/if}
</div>

{#if comparing && trips}
  <TripCompareDialog trips={[...active, ...archived]} onclose={closeCompare} onpick={(ids) => goto(`/trips/compare?ids=${ids.join(',')}`)} />
{/if}

{#if creating}
  <TripDialog onclose={closeNew} onsaved={(id) => goto(`/trips/${id}`)} />
{/if}

<style>
  .head-actions {
    display: flex;
    gap: 8px;
  }

  .empty-state {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 12px;
    padding: 48px 20px;
    color: var(--muted);
  }

  .empty-state p {
    margin: 0;
    font-weight: 600;
    color: var(--ink);
  }

  .table-card {
    padding: 0;
    overflow-x: auto;
  }

  table {
    width: 100%;
    border-collapse: collapse;
  }

  th,
  td {
    padding: 10px 16px;
    text-align: left;
    border-top: 1px solid var(--line);
    vertical-align: middle;
  }

  thead th {
    border-top: none;
    font-size: 12px;
    font-weight: 600;
    color: var(--muted);
  }

  .r {
    text-align: right;
  }

  .name-cell {
    font-weight: 400;
  }

  .name-line {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px;
  }

  .name {
    font-weight: 600;
    color: var(--accent-ink);
    text-decoration: none;
  }

  .name:hover {
    text-decoration: underline;
  }

  .soon {
    padding: 2px 8px;
    border-radius: 999px;
    background: var(--accent-soft);
    color: var(--accent-ink);
    font-size: 12px;
    font-weight: 600;
  }

  .small {
    display: block;
    font-size: 12px;
  }

  .archived summary {
    cursor: pointer;
    font-weight: 600;
    font-size: 13px;
    color: var(--muted);
    padding: 4px 0;
  }

  .archived .table-card {
    margin-top: 8px;
  }
</style>
