<script lang="ts">
  import { closeOnBackdrop } from '$lib/backdrop';
  import SaveButton from './SaveButton.svelte';
  import { enterSave } from '$lib/enterSave';
  import { tick } from 'svelte';
  import { api, type VehicleReminder } from '$lib/api';
  import { app, refresh, transactionDialogOpen } from '$lib/app.svelte';
  import { numberText, parseAmount, today } from '$lib/format';
  import { errorText, t } from '$lib/i18n/index.svelte';
  import { amountMask } from '$lib/mask';
  import { nextText, reminderDetails } from '$lib/reminders.svelte';
  import { toast } from '$lib/toast.svelte';
  import Icon from './Icon.svelte';
  import ReminderEditor from './ReminderEditor.svelte';
  import ReminderPill from './ReminderPill.svelte';

  let { assetId, vehicleName, archived, empty = $bindable(false) }: { assetId: number; vehicleName: string; archived: boolean; empty?: boolean } = $props();

  let list = $state<{ assetId: number; latest: number | null; reminders: VehicleReminder[] } | null>(null);
  let editor = $state<{ reminder: VehicleReminder | null } | null>(null);
  let completing = $state<{ reminder: VehicleReminder; date: string; odometerText: string } | null>(null);
  let completeError = $state('');
  let doneOpen = $state(false);
  let opener: HTMLElement | null = null;
  let completeDateInput: HTMLInputElement | undefined = $state();

  $effect(() => {
    void app.version;
    const id = assetId;
    api.listVehicleReminders(id, today()).then((result) => {
      if (id === assetId) list = { assetId: id, latest: result.latest_odometer_km, reminders: result.reminders };
    });
  });

  const current = $derived(list?.assetId === assetId ? list : null);
  const open = $derived(current?.reminders.filter((r) => !r.done_at) ?? []);
  const done = $derived(current?.reminders.filter((r) => r.done_at) ?? []);

  $effect(() => {
    empty = current !== null && current.reminders.length === 0;
  });

  function rememberOpener() {
    opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
  }

  function returnFocus() {
    opener?.focus();
    opener = null;
  }

  function openEditor(reminder: VehicleReminder | null) {
    rememberOpener();
    editor = { reminder };
  }

  function closeEditor() {
    editor = null;
    returnFocus();
  }

  async function openComplete(reminder: VehicleReminder) {
    rememberOpener();
    completeError = '';
    const latest = current?.latest ?? null;
    completing = { reminder, date: today(), odometerText: latest === null ? '' : numberText(latest) };
    await tick();
    completeDateInput?.focus();
  }

  function closeComplete() {
    completing = null;
    returnFocus();
  }

  async function complete() {
    if (!completing) return;
    const { reminder } = completing;
    const parsed = parseAmount(completing.odometerText);
    if (parsed !== null && parsed % 100 !== 0) {
      completeError = t('error.odometer_invalid');
      return;
    }
    try {
      const nextId = await api.completeVehicleReminder(reminder.id, completing.date || null, parsed === null ? null : parsed / 100, today());
      closeComplete();
      const next = nextId === null ? undefined : (await api.listVehicleReminders(reminder.asset_id, today())).reminders.find((r) => r.id === nextId);
      const text = [t('reminder.done_toast', { title: reminder.title, vehicle: vehicleName }), nextText(next)].filter(Boolean).join(' ');
      toast.success(text, { action: { label: t('common.undo'), run: () => undoDone(reminder.id) } });
      refresh();
    } catch (e) {
      completeError = errorText(e);
    }
  }

  async function undoDone(id: number) {
    try {
      await api.undoVehicleReminderDone(id);
      toast.success(t('common.undo_done'));
      refresh();
    } catch (e) {
      toast.error(errorText(e));
    }
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key !== 'Escape' || transactionDialogOpen() || !completing) return;
    event.preventDefault();
    closeComplete();
  }
</script>

<svelte:window onkeydown={onKeydown} />

{#snippet row(reminder: VehicleReminder)}
  <li>
    <ReminderPill {reminder} />
    <div class="text">
      <strong>{reminder.title}</strong>
      {#if reminderDetails(reminder)}<span class="muted small">{reminderDetails(reminder)}</span>{/if}
    </div>
    {#if !reminder.done_at}
      <div class="row-actions">
        <button class="btn small-btn" type="button" aria-label="{t('reminder.mark_done')}: {reminder.title}" onclick={() => openComplete(reminder)}>{t('reminder.mark_done')}</button>
        <button class="btn small-btn" type="button" aria-label="{t('common.edit')}: {reminder.title}" onclick={() => openEditor(reminder)}>{t('common.edit')}</button>
      </div>
    {:else if reminder.can_undo}
      <div class="row-actions">
        <button class="btn small-btn" type="button" aria-label="{t('common.undo')}: {reminder.title}" onclick={() => undoDone(reminder.id)}>{t('common.undo')}</button>
      </div>
    {/if}
  </li>
{/snippet}

{#if current && current.reminders.length === 0}
  <section class="card empty-card" aria-labelledby="reminders-empty-title">
    <h2 id="reminders-empty-title">{t('reminder.empty_title')}</h2>
    <p class="muted">{t('reminder.empty_text')}</p>
    {#if !archived}<button class="btn" type="button" onclick={() => openEditor(null)}>{t('reminder.add')}</button>{/if}
  </section>
{:else if current}
  <section class="card section" aria-labelledby="reminders-title">
    <div class="section-head">
      <h2 id="reminders-title">{t('reminder.title_list')}</h2>
      {#if !archived}
        <button class="btn small-btn" type="button" onclick={() => openEditor(null)}><Icon name="plus" size={14} stroke={2} />{t('reminder.add')}</button>
      {/if}
    </div>
    {#if open.length > 0}
      <ul class="reminders">
        {#each open as reminder (reminder.id)}{@render row(reminder)}{/each}
      </ul>
    {/if}
    {#if done.length > 0}
      <button class="done-toggle muted" type="button" aria-expanded={doneOpen} onclick={() => (doneOpen = !doneOpen)}>
        <span class="caret" class:open={doneOpen}><Icon name="right" size={12} stroke={2.5} /></span>{t('reminder.done_list', { count: done.length })}
      </button>
      {#if doneOpen}
        <ul class="reminders">
          {#each done as reminder (reminder.id)}{@render row(reminder)}{/each}
        </ul>
      {/if}
    {/if}
  </section>
{/if}

{#if editor}
  <ReminderEditor reminder={editor.reminder} {assetId} onclose={closeEditor} />
{/if}

{#if completing}
  <div class="scrim" role="presentation" {...closeOnBackdrop(closeComplete)}>
    <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="complete-dialog-title">
      <form use:enterSave onsubmit={(e) => { e.preventDefault(); complete(); }}>
        <h2 id="complete-dialog-title">{t('reminder.complete_title')}</h2>
        <p class="subject"><strong>{completing.reminder.title}</strong> <span class="muted">· {vehicleName}</span></p>
        <div class="two">
          <label class="field">{t('reminder.done_date')}<input class="input" type="date" bind:this={completeDateInput} bind:value={completing.date} max={today()} required /></label>
          <label class="field">{t('reminder.done_odometer')}
            <span class="unit-input">
              <input class="input num" bind:value={completing.odometerText} use:amountMask={{ decimals: 0 }} inputmode="numeric" autocomplete="off" />
              <span class="unit" aria-hidden="true">km</span>
            </span>
          </label>
        </div>
        {#if completeError}<p class="error" role="alert">{completeError}</p>{/if}
        <div class="dialog-actions" data-dialog-footer>
          <button class="btn" type="button" onclick={closeComplete}>{t('common.cancel')}</button>
          <SaveButton label={t('reminder.mark_done')} />
        </div>
      </form>
    </div>
  </div>
{/if}

<style>
  .section {
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-width: 0;
  }

  .section-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 12px;
    flex-wrap: wrap;
  }

  h2 {
    font-size: 16px;
  }

  .reminders {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
  }

  .reminders li {
    display: grid;
    grid-template-columns: 150px minmax(0, 1fr) auto;
    align-items: center;
    gap: 12px;
    padding: 8px 0;
    border-top: 1px solid var(--line);
    font-size: 13px;
  }

  .reminders li:first-child {
    border-top: 0;
  }

  .text {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .small {
    font-size: 12px;
  }

  .row-actions {
    display: flex;
    gap: 6px;
  }

  .small-btn {
    min-height: 30px;
    padding: 4px 10px;
    font-size: 12px;
  }

  .done-toggle {
    align-self: flex-start;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 4px 0;
    border: 0;
    background: none;
    font: inherit;
    font-size: 12px;
    cursor: pointer;
  }

  .caret {
    display: inline-flex;
    transition: transform 0.15s;
  }

  .caret.open {
    transform: rotate(90deg);
  }

  .empty-card {
    display: flex;
    flex-direction: column;
    align-items: center;
    text-align: center;
    gap: 8px;
  }

  .empty-card p {
    margin: 0;
    max-width: 420px;
    font-size: 13px;
    line-height: 1.5;
  }

  .scrim {
    position: fixed;
    inset: 0;
    background: var(--scrim);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 50;
    padding: 24px;
  }

  .dialog {
    width: 480px;
    max-width: 100%;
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

  .dialog h2 {
    font-size: 20px;
  }

  .subject {
    margin: 0;
    font-size: 14px;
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
    padding-right: 40px;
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
</style>
