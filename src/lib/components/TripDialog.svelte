<script lang="ts">
  import { untrack } from 'svelte';
  import { closeOnBackdrop } from '$lib/backdrop';
  import SaveButton from './SaveButton.svelte';
  import { enterSave } from '$lib/enterSave';
  import { api, type TripDetail } from '$lib/api';
  import { refresh } from '$lib/app.svelte';
  import { errorText, t } from '$lib/i18n/index.svelte';
  import Icon from './Icon.svelte';

  let { trip = null, onclose, onsaved }: { trip?: TripDetail | null; onclose: () => void; onsaved?: (id: number) => void } = $props();

  const initial = untrack(() => trip);
  let name = $state(initial?.name ?? '');
  let destination = $state(initial?.destination ?? '');
  let startDate = $state(initial?.start_date ?? '');
  let endDate = $state(initial?.end_date ?? '');
  let people = $state(String(initial?.people ?? 1));
  let description = $state(initial?.description ?? '');
  let others = $state((initial?.participants ?? []).filter((person) => !person.is_me).map((person) => ({ id: person.id as number | null, name: person.name })));
  const me = initial?.participants.find((person) => person.is_me) ?? null;
  let newName = $state('');
  const named = $derived(others.length > 0);
  let error = $state('');
  let saving = $state(false);
  let nameInput: HTMLInputElement | undefined = $state();

  $effect(() => {
    nameInput?.focus();
  });

  function addName() {
    const name = newName.trim();
    if (name === '') return;
    others = [...others, { id: null, name }];
    newName = '';
  }

  function onNameKey(event: KeyboardEvent) {
    if (event.key !== 'Enter') return;
    event.preventDefault();
    addName();
  }

  async function save() {
    addName();
    const count = named ? others.length + 1 : Number(people);
    if (!Number.isInteger(count) || count < 1) {
      error = errorText('trip_people_invalid');
      return;
    }
    saving = true;
    try {
      const participants = named ? [{ id: me?.id ?? null, name: me?.name ?? t('trips.me'), is_me: true }, ...others.map((person) => ({ ...person, is_me: false }))] : [];
      const input = { name, destination, description, start_date: startDate || null, end_date: endDate || null, people: count, participants };
      const id = initial ? initial.id : await api.createTrip(input);
      if (initial) await api.updateTrip(initial.id, input);
      refresh();
      onsaved?.(id);
      onclose();
    } catch (e) {
      error = errorText(e);
    } finally {
      saving = false;
    }
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key === 'Escape') onclose();
  }
</script>

<svelte:window onkeydown={onKeydown} />

<div class="scrim" role="presentation" {...closeOnBackdrop(onclose)}>
  <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="trip-dialog-title">
    <form use:enterSave onsubmit={(e) => { e.preventDefault(); save(); }}>
      <div class="head">
        <h2 id="trip-dialog-title">{initial ? t('trips.edit') : t('trips.new')}</h2>
        <button class="btn icon ghost" type="button" aria-label={t('common.close')} title={t('common.close')} onclick={onclose}><Icon name="close" size={18} stroke={2} /></button>
      </div>
      <label class="field">{t('trips.name')}<input class="input" bind:this={nameInput} bind:value={name} required maxlength="80" /></label>
      <label class="field">{t('trips.destination')}<input class="input" bind:value={destination} maxlength="80" /></label>
      <div class="dates">
        <label class="field">{t('trips.from')}<input class="input" type="date" bind:value={startDate} max={endDate || undefined} /></label>
        <label class="field">{t('trips.to')}<input class="input" type="date" bind:value={endDate} min={startDate || undefined} /></label>
        <label class="field">{t('trips.people')}
          {#if named}<input class="input num" type="number" value={others.length + 1} disabled />{:else}<input class="input num" type="number" min="1" max="999" step="1" bind:value={people} required />{/if}
        </label>
      </div>
      <div class="field">
        <span id="trip-names-label">{t('trips.names')}</span>
        <div class="names" role="group" aria-labelledby="trip-names-label">
          {#if named}<span class="chip me">{me?.name ?? t('trips.me')}</span>{/if}
          {#each others as person, index (index)}
            <span class="chip">{person.name}<button type="button" class="chip-x" aria-label="{t('common.delete')}: {person.name}" title={t('common.delete')} onclick={() => (others = others.filter((_, i) => i !== index))}><Icon name="close" size={12} stroke={2} /></button></span>
          {/each}
          <input class="input name-input" bind:value={newName} onkeydown={onNameKey} maxlength="40" aria-label={t('trips.name_add')} placeholder={t('trips.name_add')} />
          <button class="btn" type="button" onclick={addName} disabled={newName.trim() === ''}>{t('trips.name_add_button')}</button>
        </div>
      </div>
      <label class="field">{t('trips.description')}<input class="input" bind:value={description} maxlength="200" /></label>
      {#if error}<p class="error" role="alert">{error}</p>{/if}
      <div class="dialog-actions" data-dialog-footer>
        <button class="btn" type="button" onclick={onclose}>{t('common.cancel')}</button>
        <SaveButton disabled={saving} />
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
    width: 560px;
    max-width: 100%;
    max-height: 100%;
    overflow-y: auto;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--radius);
    padding: 22px 24px;
  }

  form {
    display: flex;
    flex-direction: column;
    gap: 12px;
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

  .error {
    margin: 0;
  }

  .dates {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr) 110px;
    gap: 12px;
  }

  .names {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
  }

  .chip {
    display: inline-flex;
    align-items: center;
    gap: 2px;
    height: 28px;
    padding: 0 6px 0 10px;
    border-radius: 999px;
    background: var(--surface-2);
    font-size: 12px;
    font-weight: 600;
  }

  .chip.me {
    padding-right: 10px;
  }

  .chip-x {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 20px;
    height: 20px;
    padding: 0;
    border: 0;
    border-radius: 999px;
    background: none;
    color: var(--muted);
    cursor: pointer;
  }

  .chip-x:hover {
    color: var(--ink);
  }

  .name-input {
    flex: 1 1 140px;
    min-width: 120px;
    height: 32px;
  }

  .names .btn {
    height: 32px;
  }

  .dialog-actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
</style>
