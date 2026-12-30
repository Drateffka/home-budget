<script lang="ts">
  import { closeOnBackdrop } from '$lib/backdrop';
  import SaveButton from './SaveButton.svelte';
  import { enterSave } from '$lib/enterSave';
  import { onMount, tick, untrack } from 'svelte';
  import { api, type ReminderInput, type ReminderKind, type VehicleReminder } from '$lib/api';
  import { refresh, toastDeleted, transactionDialogOpen } from '$lib/app.svelte';
  import { numberText, parseAmount } from '$lib/format';
  import { errorText, t } from '$lib/i18n/index.svelte';
  import { amountMask } from '$lib/mask';
  import { reminderKinds } from '$lib/reminders.svelte';
  import { toast } from '$lib/toast.svelte';

  let { reminder, assetId, onclose }: { reminder: VehicleReminder | null; assetId: number; onclose: () => void } = $props();

  const original = untrack(() => reminder);
  const vehicleId = untrack(() => assetId);
  const numberField = (value: number | null) => (value === null ? '' : numberText(value));

  let kind = $state<ReminderKind>(original?.kind ?? 'insurance');
  let title = $state(original?.title ?? t('reminder.default.insurance'));
  let dueDate = $state(original?.due_date ?? '');
  let dueKmText = $state(numberField(original?.due_odometer_km ?? null));
  let repeatMonthsText = $state(numberField(original?.repeat_months ?? null));
  let repeatKmText = $state(numberField(original?.repeat_km ?? null));
  let notes = $state(original?.notes ?? '');
  let error = $state('');
  let kindInput: HTMLSelectElement | undefined = $state();

  onMount(() => {
    tick().then(() => kindInput?.focus());
  });

  function defaultTitle(value: ReminderKind) {
    return value === 'other' ? '' : t(`reminder.default.${value}`);
  }

  function chooseKind(value: ReminderKind) {
    if (title.trim() === '' || title === defaultTitle(kind)) title = defaultTitle(value);
    kind = value;
  }

  function wholeNumber(text: string): number | null | undefined {
    const value = parseAmount(text);
    if (value === null) return null;
    return value % 100 === 0 ? value / 100 : undefined;
  }

  async function save() {
    const dueKm = wholeNumber(dueKmText);
    const repeatMonths = wholeNumber(repeatMonthsText);
    const repeatKm = wholeNumber(repeatKmText);
    if (dueKm === undefined) {
      error = t('error.odometer_invalid');
      return;
    }
    if (repeatMonths === undefined || repeatKm === undefined) {
      error = t('error.invalid_repeat');
      return;
    }
    const input: ReminderInput = {
      asset_id: original?.asset_id ?? vehicleId,
      kind,
      title,
      due_date: dueDate || null,
      due_odometer_km: dueKm,
      repeat_months: repeatMonths,
      repeat_km: repeatKm,
      notes,
    };
    try {
      await api.saveVehicleReminder(original?.id ?? null, input);
      onclose();
      toast.success(t('reminder.saved'));
      refresh();
    } catch (e) {
      error = errorText(e);
    }
  }

  async function remove() {
    if (!original) return;
    try {
      const token = await api.deleteVehicleReminder(original.id);
      onclose();
      toastDeleted(t('reminder.deleted', { title: original.title }), token);
      refresh();
    } catch (e) {
      error = errorText(e);
    }
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key !== 'Escape' || transactionDialogOpen()) return;
    event.preventDefault();
    onclose();
  }
</script>

<svelte:window onkeydown={onKeydown} />

<div class="scrim" role="presentation" {...closeOnBackdrop(onclose)}>
  <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="reminder-dialog-title">
    <form use:enterSave onsubmit={(e) => { e.preventDefault(); save(); }}>
      <h2 id="reminder-dialog-title">{original === null ? t('reminder.new') : t('reminder.edit')}</h2>
      <div class="two">
        <label class="field">{t('reminder.kind')}
          <select class="input" bind:this={kindInput} value={kind} onchange={(e) => chooseKind(e.currentTarget.value as ReminderKind)}>
            {#each reminderKinds as option (option)}<option value={option}>{t(`reminder.kind.${option}`)}</option>{/each}
          </select>
        </label>
        <label class="field">{t('reminder.title')}<input class="input" bind:value={title} required maxlength="80" /></label>
      </div>
      <fieldset>
        <legend class="muted">{t('reminder.due')}</legend>
        <div class="two">
          <label class="field">{t('reminder.date')}<input class="input" type="date" bind:value={dueDate} /></label>
          <label class="field">{t('reminder.at_odometer')}
            <span class="unit-input">
              <input class="input num" bind:value={dueKmText} use:amountMask={{ decimals: 0 }} inputmode="numeric" placeholder={t('reminder.optional')} autocomplete="off" />
              <span class="unit" aria-hidden="true">km</span>
            </span>
          </label>
        </div>
      </fieldset>
      <fieldset>
        <legend class="muted">{kind === 'insurance' ? t('reminder.repeat_from_due') : t('reminder.repeat_from_done')}</legend>
        <div class="two">
          <label class="field">{t('reminder.months')}
            <span class="unit-input">
              <input class="input num" bind:value={repeatMonthsText} use:amountMask={{ decimals: 0 }} inputmode="numeric" placeholder={t('reminder.optional')} autocomplete="off" />
              <span class="unit" aria-hidden="true">{t('reminder.months_unit')}</span>
            </span>
          </label>
          <label class="field">{t('reminder.km')}
            <span class="unit-input">
              <input class="input num" bind:value={repeatKmText} use:amountMask={{ decimals: 0 }} inputmode="numeric" placeholder={t('reminder.optional')} autocomplete="off" />
              <span class="unit" aria-hidden="true">km</span>
            </span>
          </label>
        </div>
      </fieldset>
      <label class="field">{t('properties.notes')}<input class="input" bind:value={notes} placeholder={t(`reminder.notes_placeholder.${kind}`)} maxlength="200" /></label>
      {#if error}<p class="error" role="alert">{error}</p>{/if}
      <div class="dialog-actions" data-dialog-footer>
        {#if original}
          <button class="btn danger-text delete" type="button" onclick={remove}>{t('common.delete')}</button>
        {/if}
        <button class="btn" type="button" onclick={onclose}>{t('common.cancel')}</button>
        <SaveButton />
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
    flex-direction: column;
    align-items: center;
    justify-content: center;
    z-index: 50;
    padding: 24px;
  }

  .dialog {
    width: 560px;
    max-width: 100%;
    min-height: 0;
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

  h2 {
    font-size: 20px;
  }

  fieldset {
    border: 0;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  legend {
    padding: 0;
    margin-bottom: 4px;
    font-size: 12px;
    font-weight: 600;
  }

  .two {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 12px;
  }

  .unit-input {
    position: relative;
    display: block;
  }

  .unit-input .input {
    width: 100%;
    padding-right: 48px;
  }

  .unit {
    position: absolute;
    right: 12px;
    top: 50%;
    transform: translateY(-50%);
    font-size: 13px;
    color: var(--muted);
    pointer-events: none;
  }

  .dialog-actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }

  .delete {
    margin-right: auto;
  }
</style>
