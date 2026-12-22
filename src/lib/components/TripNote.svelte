<script lang="ts">
  import { untrack } from 'svelte';
  import { api, type TripDetail } from '$lib/api';
  import { refresh } from '$lib/app.svelte';
  import { errorText, t } from '$lib/i18n/index.svelte';
  import { toast } from '$lib/toast.svelte';
  import { pluralKey } from '$lib/vehicles';
  import Icon from './Icon.svelte';

  let { trip }: { trip: TripDetail } = $props();

  let expanded = $state(false);
  let text = $state(untrack(() => trip.note));
  let saving = $state(false);

  const lines = $derived(trip.note === '' ? 0 : trip.note.split('\n').length);
  const changed = $derived(text.trimEnd() !== trip.note);

  function toggle() {
    expanded = !expanded;
    if (expanded) text = trip.note;
  }

  async function save() {
    saving = true;
    try {
      await api.setTripNote(trip.id, text);
      toast.success(t('trips.note_saved'));
      refresh();
    } catch (e) {
      toast.error(errorText(e));
    } finally {
      saving = false;
    }
  }
</script>

<section class="card section">
  <button class="section-head" type="button" aria-expanded={expanded} aria-controls="trip-note" onclick={toggle}>
    <Icon name="chevron-down" size={16} />
    <span>{t('trips.note')}</span>
    {#if lines > 0}<span class="count">{t(pluralKey('trips.note_lines', lines), { count: lines })}</span>{/if}
  </button>
  {#if expanded}
    <div class="section-body" id="trip-note">
      <textarea class="input note" bind:value={text} rows="4" maxlength="4000" aria-label={t('trips.note')}></textarea>
      <button class="btn" type="button" onclick={save} disabled={!changed || saving}>{t('common.save')}</button>
    </div>
  {/if}
</section>

<style>
  .section {
    padding: 0;
  }

  .section-head {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    padding: 12px 18px;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    font-weight: 700;
    text-align: left;
    cursor: pointer;
  }

  .section-head :global(svg) {
    color: var(--muted);
    transform: rotate(-90deg);
  }

  .section-head[aria-expanded='true'] :global(svg) {
    transform: none;
  }

  .count {
    margin-left: auto;
    color: var(--muted);
    font-size: 12px;
    font-weight: 600;
  }

  .section-body {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 0 18px 14px;
  }

  .note {
    height: auto;
    min-height: 96px;
    padding: 10px 12px;
    font-size: 13px;
    line-height: 1.5;
    resize: vertical;
  }

  .section-body .btn {
    align-self: flex-end;
  }
</style>
