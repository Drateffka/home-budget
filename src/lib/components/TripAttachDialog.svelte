<script lang="ts">
  import { untrack } from 'svelte';
  import { closeOnBackdrop } from '$lib/backdrop';
  import { api, type Category, type TripCandidate, type TripDetail } from '$lib/api';
  import { refresh } from '$lib/app.svelte';
  import { dateLabel, money } from '$lib/format';
  import { errorText, t } from '$lib/i18n/index.svelte';
  import { toast } from '$lib/toast.svelte';
  import Icon from './Icon.svelte';

  let { trip, onclose }: { trip: TripDetail; onclose: () => void } = $props();

  const tripId = untrack(() => trip.id);
  let candidates = $state<TripCandidate[]>([]);
  let categories = $state<Category[]>([]);
  let chosen = $state<Record<number, number | null>>({});
  let ticked = $state<number[]>([]);
  let loaded = $state(false);
  let error = $state('');
  let missing = $state<number[]>([]);
  let saving = $state(false);
  let dialog: HTMLDivElement | undefined = $state();

  $effect(() => {
    Promise.all([api.tripCandidates(tripId), api.listCategories()]).then(
      ([found, all]) => {
        categories = all.filter((c) => c.scope === 'trip' && c.kind === 'expense' && !c.archived);
        candidates = found;
        chosen = Object.fromEntries(found.map((c) => [c.line_id, categories.find((trip) => trip.name === c.category_name)?.id ?? null]));
        loaded = true;
      },
      (e) => {
        error = errorText(e);
        loaded = true;
      },
    );
    untrack(() => dialog?.focus());
  });

  function toggle(lineId: number, on: boolean) {
    ticked = on ? [...ticked, lineId] : ticked.filter((id) => id !== lineId);
    missing = missing.filter((id) => id !== lineId);
  }

  function choose(lineId: number, value: string) {
    chosen[lineId] = Number(value) || null;
    if (chosen[lineId] !== null) missing = missing.filter((id) => id !== lineId);
  }

  async function save() {
    if (saving || ticked.length === 0) return;
    missing = ticked.filter((id) => chosen[id] == null);
    if (missing.length > 0) {
      error = t('error.trip_category_required');
      return;
    }
    error = '';
    saving = true;
    try {
      const count = await api.attachTripLines(tripId, ticked.map((id) => ({ line_id: id, category_id: chosen[id] ?? null })));
      toast.success(t('trips.attached', { count }));
      refresh();
      onclose();
    } catch (e) {
      error = errorText(e);
    } finally {
      saving = false;
    }
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key === 'Escape') {
      event.preventDefault();
      onclose();
    }
  }
</script>

<svelte:window onkeydown={onKeydown} />

<div class="scrim" role="presentation" {...closeOnBackdrop(onclose)}>
  <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="trip-attach-title" tabindex="-1" bind:this={dialog}>
    <div class="head">
      <h2 id="trip-attach-title">{t('trips.attach_title', { name: trip.name })}</h2>
      <button class="btn icon ghost" type="button" aria-label={t('common.close')} title="Esc" onclick={onclose}><Icon name="close" size={18} stroke={2} /></button>
    </div>
    <div class="body">
      {#if loaded && candidates.length === 0 && !error}
        <p class="muted">{t('trips.attach_none')}</p>
      {:else if candidates.length > 0}
        <p class="note">{t('trips.attach_note')}</p>
        <ul class="list">
          {#each candidates as line (line.line_id)}
            {@const name = line.description || line.category_name || ''}
            <li class:on={ticked.includes(line.line_id)}>
              <label class="pick">
                <input type="checkbox" checked={ticked.includes(line.line_id)} onchange={(e) => toggle(line.line_id, e.currentTarget.checked)} />
                <span class="num date">{dateLabel(line.date)}</span>
                <span class="text">
                  <span class="name">{name}</span>
                  <span class="muted small">{[line.account_name, line.category_name].filter(Boolean).join(' · ')}</span>
                </span>
              </label>
              <select
                class="input"
                aria-label={t('trips.attach_category', { name })}
                aria-invalid={missing.includes(line.line_id)}
                value={chosen[line.line_id] ?? ''}
                disabled={!ticked.includes(line.line_id)}
                onchange={(e) => choose(line.line_id, e.currentTarget.value)}
              >
                <option value="">–</option>
                {#each categories as category (category.id)}<option value={category.id}>{category.name}</option>{/each}
              </select>
              <span class="num amount">{money(line.amount, line.currency)}</span>
            </li>
          {/each}
        </ul>
      {/if}
      {#if error}<p class="error" role="alert">{error}</p>{/if}
    </div>
    <div class="foot" data-dialog-footer>
      <button class="btn" type="button" onclick={onclose}>{t('common.cancel')}</button>
      <button class="btn primary" type="button" onclick={save} disabled={saving || ticked.length === 0}>{t('trips.attach_save', { count: ticked.length })}</button>
    </div>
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
    width: 820px;
    max-width: 100%;
    max-height: 100%;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--radius);
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  .head {
    flex: none;
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 16px;
    padding: 8px 16px 4px 24px;
  }

  .head h2 {
    font-size: 18px;
    font-weight: 700;
    overflow-wrap: anywhere;
  }

  .body {
    flex: 1 1 auto;
    min-height: 0;
    overflow-y: auto;
    padding: 4px 24px 12px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .note {
    margin: 0;
    font-size: 13px;
    font-weight: 600;
  }

  .list {
    list-style: none;
    margin: 0;
    padding: 0;
    border: 1px solid var(--line);
    border-radius: 12px;
  }

  .list li {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 180px 120px;
    align-items: center;
    gap: 12px;
    padding: 6px 12px;
  }

  .list li + li {
    border-top: 1px solid var(--line);
  }

  .list li.on {
    background: var(--accent-soft);
  }

  .pick {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
  }

  .date {
    flex: none;
    width: 84px;
    font-size: 13px;
  }

  .text {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .name,
  .text .small {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .small {
    font-size: 12px;
  }

  .amount {
    text-align: right;
    font-weight: 600;
  }

  .error {
    margin: 0;
  }

  .foot {
    flex: none;
    display: flex;
    justify-content: flex-end;
    align-items: center;
    gap: 10px;
    padding: 10px 24px;
    border-top: 1px solid var(--line);
  }
</style>
