<script lang="ts">
  import { goto } from '$app/navigation';
  import { page } from '$app/state';
  import { api, type TripCost, type TripDetail } from '$lib/api';
  import { app, openQuickAdd, refresh } from '$lib/app.svelte';
  import { ask } from '$lib/confirm.svelte';
  import { dateLabel, money } from '$lib/format';
  import { errorText, t } from '$lib/i18n/index.svelte';
  import { toast } from '$lib/toast.svelte';
  import { tripDates } from '$lib/trips';
  import { pluralKey } from '$lib/vehicles';
  import Icon from '$lib/components/Icon.svelte';
  import TripAttachDialog from '$lib/components/TripAttachDialog.svelte';
  import TripCostDialog from '$lib/components/TripCostDialog.svelte';
  import TripDetachDialog from '$lib/components/TripDetachDialog.svelte';
  import TripDialog from '$lib/components/TripDialog.svelte';
  import TripNote from '$lib/components/TripNote.svelte';
  import TripSettlement from '$lib/components/TripSettlement.svelte';

  const enabled = $derived(app.settings.module_trips === '1');
  const id = $derived(Number(page.params.id));

  let trip = $state<TripDetail | null>(null);
  let loaded = $state(false);
  let loadError = $state('');
  let editing = $state(false);
  let costDialog = $state<{ cost: TripCost | null } | null>(null);
  let costOpener: HTMLElement | null = null;
  let attaching = $state(false);
  let detaching = $state<TripCost | null>(null);
  let heading: HTMLHeadingElement | undefined = $state();
  let opener: HTMLElement | null = null;

  $effect(() => {
    if (!enabled) goto('/', { replaceState: true });
  });

  $effect(() => {
    void app.version;
    const current = id;
    if (!enabled || !Number.isInteger(current)) return;
    api.getTrip(current).then(
      (result) => {
        if (current !== id) return;
        trip = result;
        loadError = '';
        loaded = true;
      },
      (e) => {
        if (current !== id) return;
        trip = null;
        loadError = String(e) === 'trip_not_found' ? '' : errorText(e);
        loaded = true;
      },
    );
  });

  const meta = $derived.by(() => {
    if (!trip) return '';
    const parts = [trip.destination, tripDates(trip.start_date, trip.end_date)];
    if (trip.days !== null) parts.push(t(pluralKey('trips.days', trip.days), { count: trip.days }));
    parts.push(t(pluralKey('trips.people_count', trip.people), { count: trip.people }));
    return parts.filter((part) => part !== '').join(' · ');
  });

  let windowWidth = $state(1280);
  const named = $derived((trip?.participants.length ?? 0) > 1 && windowWidth > 1180);
  const largestCategory = $derived(Math.max(1, ...(trip?.categories ?? []).map((category) => Math.abs(category.amount))));

  function payerName(cost: TripCost): string {
    if (!trip) return '';
    const me = trip.participants.find((person) => person.is_me);
    const payer = cost.kind === 'linked' || cost.paid_by === null ? me : trip.participants.find((person) => person.id === cost.paid_by);
    return payer?.name ?? me?.name ?? t('trips.me');
  }

  function splitText(cost: TripCost): string {
    if (!trip || cost.shares.length === 0) return '';
    if (cost.shares.some((share) => share.amount !== null)) return t('trips.split_amounts_short');
    return t('trips.split_of', { count: cost.shares.length, total: trip.participants.length });
  }

  function openEdit() {
    opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    editing = true;
  }

  function closeEdit() {
    editing = false;
    (opener?.isConnected ? opener : heading)?.focus();
    opener = null;
  }

  function openCost(cost: TripCost | null) {
    costOpener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    costDialog = { cost };
  }

  function closeCost() {
    costDialog = null;
    attaching = false;
    detaching = null;
    (costOpener?.isConnected ? costOpener : heading)?.focus();
    costOpener = null;
  }

  function rememberCostOpener() {
    costOpener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
  }

  function openAttach() {
    rememberCostOpener();
    attaching = true;
  }

  function openDetach(cost: TripCost) {
    rememberCostOpener();
    detaching = cost;
  }

  async function openLinked(cost: TripCost) {
    if (cost.transaction_id === null) return;
    try {
      openQuickAdd(await api.getTransaction(cost.transaction_id));
    } catch (e) {
      toast.error(errorText(e));
    }
  }

  async function toggleArchive() {
    if (!trip) return;
    const archived = !trip.archived;
    try {
      await api.setTripArchived(trip.id, archived);
      toast.success(t(archived ? 'trips.archived' : 'trips.restored', { name: trip.name }));
      refresh();
    } catch (e) {
      toast.error(errorText(e));
    }
  }

  async function remove() {
    if (!trip) return;
    const current = trip;
    const counts = [
      current.outside_count > 0 ? t(pluralKey('trips.delete_outside', current.outside_count), { count: current.outside_count }) : '',
      current.linked_count > 0 ? t(pluralKey('trips.delete_linked', current.linked_count), { count: current.linked_count }) : '',
    ].filter((part) => part !== '');
    const confirmed = await ask({
      title: t('trips.confirm_delete'),
      message: counts.length > 0 ? counts.join(' ') : undefined,
      names: { name: current.name },
      confirmLabel: t('common.delete'),
      danger: true,
    });
    if (!confirmed) return;
    try {
      await api.deleteTrip(current.id);
      toast.success(t('trips.deleted', { name: current.name }));
      refresh();
      await goto('/trips');
    } catch (e) {
      toast.error(errorText(e));
    }
  }
</script>

<svelte:window bind:innerWidth={windowWidth} />

<div class="page">
  <a class="back" href="/trips"><Icon name="left" size={16} />{t('trips.back')}</a>

  {#if loadError}
    <p class="error" role="alert">{loadError}</p>
  {:else if loaded && !trip}
    <div class="card"><p class="plain">{t('trips.not_found')}</p></div>
  {:else if trip}
    <div class="page-head">
      <div class="title">
        <h1 tabindex="-1" bind:this={heading}>{trip.name}</h1>
        <div class="meta">
          {#if meta}<span class="muted">{meta}</span>{/if}
          {#if trip.archived}<span class="pill">{t('trips.archived_badge')}</span>{/if}
        </div>
      </div>
      <div class="actions">
        <button class="btn" type="button" onclick={openEdit}><Icon name="edit" size={16} />{t('common.edit')}</button>
        <button class="btn" type="button" onclick={openAttach}>{t('trips.attach')}</button>
        <button class="btn primary" type="button" onclick={() => openCost(null)}><Icon name="plus" size={16} stroke={2} />{t('trips.cost_add')}</button>
        <button class="btn icon ghost" type="button" aria-label="{t(trip.archived ? 'common.restore' : 'common.archive')}: {trip.name}" title={t(trip.archived ? 'common.restore' : 'common.archive')} onclick={toggleArchive}><Icon name="archive" size={16} /></button>
        <button class="btn icon ghost" type="button" aria-label="{t('common.delete')}: {trip.name}" title={t('common.delete')} onclick={remove}><Icon name="trash" size={16} /></button>
      </div>
    </div>

    <section class="cards" aria-label={trip.name}>
      <div class="card stat">
        <span class="muted">{t('trips.total')}</span>
        <strong class="num">{money(trip.total, app.baseCurrency, 0)}</strong>
        {#if trip.linked_total !== 0 && trip.outside_total !== 0}
          <span class="muted small num">{t('trips.total_parts', { linked: money(trip.linked_total, app.baseCurrency, 0), outside: money(trip.outside_total, app.baseCurrency, 0) })}</span>
        {/if}
      </div>
      <div class="card stat">
        <span class="muted">{t('trips.per_person')}</span>
        <strong class="num">{money(trip.per_person, app.baseCurrency, 0)}</strong>
      </div>
      <div class="card stat">
        <span class="muted">{t('trips.per_day')}</span>
        <strong class="num">{trip.per_day === null ? '–' : money(trip.per_day, app.baseCurrency, 0)}</strong>
      </div>
    </section>

    {#if trip.costs.length === 0}
      <div class="card empty-costs">
        <p>{t('trips.no_costs')}</p>
        <button class="btn primary" type="button" onclick={() => openCost(null)}><Icon name="plus" size={16} stroke={2} />{t('trips.cost_add')}</button>
      </div>
    {:else}
      <div class="costs-row" class:stacked={named}>
      <div class="card costs">
        <table>
          <caption class="visually-hidden">{t('trips.costs')}</caption>
          <colgroup><col class="date-col" /><col /><col class="tag-col" />{#if named}<col class="payer-col" />{/if}<col class="amount-col" /></colgroup>
          <thead>
            <tr>
              <th scope="col">{t('trips.cost_date')}</th>
              <th scope="col">{t('trips.cost_name')}</th>
              <th scope="col"><span class="visually-hidden">{t('trips.cost_where')}</span></th>
              {#if named}<th scope="col" class="payer">{t('trips.payer_column')}</th>{/if}
              <th scope="col" class="r">{t('trips.cost_amount')}</th>
            </tr>
          </thead>
          <tbody>
            {#each trip.costs as cost (`${cost.kind}-${cost.id}`)}
              {@const categoryText = cost.lines.length > 0 ? t('tx.split', { count: cost.lines.length }) : cost.category_name}
              {@const name = cost.description || categoryText || ''}
              <tr>
                <td class="num">{dateLabel(cost.date)}</td>
                <td class="name">
                  {#if cost.kind === 'outside'}
                    <button class="cost-open" type="button" aria-label="{t('common.edit')}: {name}" onclick={() => openCost(cost)}>{name}</button>
                  {:else}
                    <button class="cost-open" type="button" aria-label="{t('common.edit')}: {name}" onclick={() => openLinked(cost)}>{name}</button>
                  {/if}
                  {#if cost.description && categoryText}<span class="muted small" title={cost.lines.map((line) => line.category_name).join(', ') || undefined}>{categoryText}</span>{/if}
                </td>
                <td>
                  <span class="where">
                    <span class="tag" class:outside={cost.kind === 'outside'}>{t(cost.kind === 'outside' ? 'trips.cost_outside' : 'trips.cost_linked')}</span>
                    {#if cost.kind === 'linked'}
                      <button class="btn icon ghost detach" type="button" aria-label="{t('trips.detach')}: {name}" title={t('trips.detach')} onclick={() => openDetach(cost)}><Icon name="close" size={14} /></button>
                    {/if}
                  </span>
                </td>
                {#if named}
                  <td class="payer">{payerName(cost)}{#if splitText(cost)}<span class="muted small">{splitText(cost)}</span>{/if}</td>
                {/if}
                <td class="r num">
                  {money(cost.amount, cost.currency)}
                  {#if cost.currency !== app.baseCurrency}<span class="muted small">{money(cost.base_amount, app.baseCurrency, 0)}</span>{/if}
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
      {#if trip.categories.length > 0}
        <section class="card bars">
          <h2>{t('trips.categories')}</h2>
          {#each trip.categories as category (category.category_id)}
            <div class="bar-row">
              <span class="bar-name">{category.name ?? ''}</span>
              <span class="track"><span style="width: {Math.round((Math.abs(category.amount) / largestCategory) * 100)}%"></span></span>
              <span class="num bar-value">{money(category.amount, app.baseCurrency, 0)}</span>
            </div>
          {/each}
        </section>
      {/if}
      </div>
    {/if}
    {#if trip.settlement}
      <TripSettlement {trip} settlement={trip.settlement} />
    {/if}
    {#key trip.id}
      <TripNote {trip} />
    {/key}
  {/if}
</div>

{#if editing && trip}
  <TripDialog {trip} onclose={closeEdit} />
{/if}

{#if costDialog && trip}
  <TripCostDialog {trip} cost={costDialog.cost} onclose={closeCost} />
{/if}

{#if attaching && trip}
  <TripAttachDialog {trip} onclose={closeCost} />
{/if}

{#if detaching}
  <TripDetachDialog cost={detaching} onclose={closeCost} />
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

  .plain {
    margin: 0;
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
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
    font-size: 13px;
  }

  .pill {
    padding: 2px 10px;
    border-radius: 999px;
    background: var(--line);
    font-size: 12px;
    font-weight: 600;
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    align-items: center;
  }

  .cards {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 12px;
  }

  .stat {
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
  }

  .stat strong {
    font-size: 22px;
    overflow-wrap: anywhere;
  }

  .small {
    font-size: 12px;
  }

  .empty-costs {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 12px;
    padding: 36px 20px;
  }

  .costs {
    padding: 0;
    overflow-x: auto;
  }

  table {
    width: 100%;
    border-collapse: collapse;
    table-layout: fixed;
  }

  .date-col {
    width: 112px;
  }

  .tag-col {
    width: 120px;
  }

  .amount-col {
    width: 150px;
  }

  .payer-col {
    width: 130px;
  }

  .costs-row {
    display: grid;
    grid-template-columns: minmax(0, 1.7fr) minmax(0, 1fr);
    gap: 16px;
    align-items: start;
  }

  .costs-row.stacked {
    grid-template-columns: minmax(0, 1fr);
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
    grid-template-columns: 132px minmax(0, 1fr) 84px;
    gap: 10px;
    align-items: center;
    font-size: 13px;
  }

  .bar-name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .track {
    height: 8px;
    border-radius: 999px;
    background: var(--surface-2);
    overflow: hidden;
  }

  .track span {
    display: block;
    height: 100%;
    border-radius: 999px;
    background: var(--accent);
  }

  .bar-value {
    text-align: right;
    font-weight: 600;
  }

  @media (max-width: 1180px) {
    .costs-row {
      grid-template-columns: minmax(0, 1fr);
    }
  }

  th,
  td {
    padding: 10px 12px;
    text-align: left;
    border-top: 1px solid var(--line);
    vertical-align: top;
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

  td.name,
  td.r {
    overflow-wrap: anywhere;
  }

  td .small {
    display: block;
  }

  .cost-open {
    padding: 0;
    border: 0;
    background: none;
    color: var(--accent-ink);
    font: inherit;
    font-weight: 600;
    text-align: left;
    cursor: pointer;
  }

  .cost-open:hover {
    text-decoration: underline;
  }

  .tag {
    display: inline-flex;
    align-items: center;
    height: 22px;
    padding: 0 8px;
    border-radius: 999px;
    background: var(--accent-soft);
    color: var(--accent-ink);
    font-size: 11px;
    font-weight: 700;
    white-space: nowrap;
  }

  .where {
    display: inline-flex;
    align-items: center;
    gap: 2px;
  }

  .detach {
    width: 26px;
    height: 26px;
    min-height: 0;
    padding: 0;
  }

  .tag.outside {
    background: var(--surface-2);
    color: var(--muted);
  }

  .empty-costs p {
    margin: 0;
    font-weight: 600;
  }
</style>
