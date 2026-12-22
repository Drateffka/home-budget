<script lang="ts">
  import { untrack } from 'svelte';
  import { closeOnBackdrop } from '$lib/backdrop';
  import type { TripRow } from '$lib/api';
  import { t } from '$lib/i18n/index.svelte';
  import { tripDates } from '$lib/trips';
  import Icon from './Icon.svelte';

  let { trips, selected = [], onclose, onpick }: { trips: TripRow[]; selected?: number[]; onclose: () => void; onpick: (ids: number[]) => void } = $props();

  const MAX = 5;
  let chosen = $state<number[]>(untrack(() => [...selected]));
  let first: HTMLInputElement | undefined = $state();

  $effect(() => {
    untrack(() => first?.focus());
  });

  function toggle(id: number, on: boolean) {
    chosen = on ? [...chosen, id] : chosen.filter((other) => other !== id);
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key === 'Escape') onclose();
  }
</script>

<svelte:window onkeydown={onKeydown} />

<div class="scrim" role="presentation" {...closeOnBackdrop(onclose)}>
  <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="trip-compare-title">
    <form onsubmit={(e) => { e.preventDefault(); if (chosen.length >= 2) onpick(chosen); }}>
      <div class="head">
        <h2 id="trip-compare-title">{t('trips.compare')}</h2>
        <button class="btn icon ghost" type="button" aria-label={t('common.close')} title="Esc" onclick={onclose}><Icon name="close" size={18} stroke={2} /></button>
      </div>
      <ul class="list">
        {#each trips as trip, index (trip.id)}
          {@const on = chosen.includes(trip.id)}
          <li>
            <label class="row">
              {#if index === 0}
                <input type="checkbox" bind:this={first} checked={on} disabled={!on && chosen.length >= MAX} onchange={(e) => toggle(trip.id, e.currentTarget.checked)} />
              {:else}
                <input type="checkbox" checked={on} disabled={!on && chosen.length >= MAX} onchange={(e) => toggle(trip.id, e.currentTarget.checked)} />
              {/if}
              <span class="name">{trip.name}</span>
              <span class="muted small">{tripDates(trip.start_date, trip.end_date)}{trip.archived ? ` · ${t('trips.archived_badge')}` : ''}</span>
            </label>
          </li>
        {/each}
      </ul>
      <div class="dialog-actions" data-dialog-footer>
        <span class="muted small count">{t('trips.compare_count', { count: chosen.length, max: MAX })}</span>
        <button class="btn" type="button" onclick={onclose}>{t('common.cancel')}</button>
        <button class="btn primary" type="submit" disabled={chosen.length < 2}>{t('trips.compare')}</button>
      </div>
    </form>
  </div>
</div>

<style>
  .scrim {
    position: fixed;
    inset: 0;
    background: var(--scrim);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 50;
    padding: 12px;
  }

  .dialog {
    width: 480px;
    max-width: 100%;
    max-height: 100%;
    display: flex;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--radius);
    padding: 22px 24px;
  }

  form {
    display: flex;
    flex-direction: column;
    gap: 12px;
    min-height: 0;
    width: 100%;
  }

  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }

  h2 {
    font-size: 20px;
  }

  .list {
    margin: 0;
    padding: 0;
    list-style: none;
    overflow-y: auto;
    min-height: 0;
    max-height: 360px;
  }

  .row {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto;
    align-items: center;
    gap: 10px;
    padding: 8px 4px;
    border-top: 1px solid var(--line);
    cursor: pointer;
  }

  li:first-child .row {
    border-top: none;
  }

  .name {
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .small {
    font-size: 12px;
  }

  .dialog-actions {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 8px;
  }

  .count {
    margin-right: auto;
  }
</style>
