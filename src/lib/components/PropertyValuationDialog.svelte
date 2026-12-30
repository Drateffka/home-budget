<script lang="ts">
  import { closeOnBackdrop } from '$lib/backdrop';
  import SaveButton from './SaveButton.svelte';
  import { enterSave } from '$lib/enterSave';
  import { tick } from 'svelte';
  import { api, type Asset, type Valuation } from '$lib/api';
  import { app, refresh, toastDeleted, transactionDialogOpen } from '$lib/app.svelte';
  import { amountInput, dateLabel, money, parseAmount, signedMoney, today } from '$lib/format';
  import { errorText, t } from '$lib/i18n/index.svelte';
  import { amountMask } from '$lib/mask';
  import HelpTip from '$lib/components/HelpTip.svelte';
  import Icon from '$lib/components/Icon.svelte';
  import { toast } from '$lib/toast.svelte';

  let { asset, onclose }: { asset: Asset; onclose: () => void } = $props();

  let items = $state<Valuation[] | null>(null);
  let editing = $state<string | null>(null);
  let dateText = $state('');
  let valueText = $state('');
  let error = $state('');
  let dateInput: HTMLInputElement | undefined = $state();
  let valueInput: HTMLInputElement | undefined = $state();

  let opened = false;

  async function show(found: Valuation[]) {
    opened = true;
    const prefill = found.length === 0 && asset.purchase_price !== null;
    dateText = prefill ? (asset.purchase_date ?? today()) : today();
    valueText = prefill ? amountInput(asset.purchase_price) : '';
    items = found;
    await tick();
    dateInput?.focus();
  }

  $effect(() => {
    void app.version;
    let current = true;
    api.listAssetValuations(asset.id).then(
      (found) => {
        if (!current) return;
        if (opened) items = found;
        else void show(found);
      },
      (e) => {
        if (!current) return;
        toast.error(errorText(e));
        if (!opened) onclose();
      },
    );
    return () => {
      current = false;
    };
  });

  function amount(minor: number, currency: string) {
    return money(minor, currency, minor % 100 === 0 ? 0 : 2);
  }

  function valuationAmount(valuation: Valuation, currency: string) {
    if (valuation.source !== 'capitalised' && valuation.source !== 'refund') return amount(valuation.value, currency);
    return signedMoney(valuation.value, currency, valuation.value % 100 === 0 ? 0 : 2);
  }

  async function startNew() {
    editing = null;
    dateText = today();
    valueText = '';
    error = '';
    await tick();
    dateInput?.focus();
  }

  async function edit(valuation: Valuation) {
    editing = valuation.date;
    dateText = valuation.date;
    valueText = amountInput(valuation.value);
    error = '';
    await tick();
    valueInput?.focus();
  }

  async function save() {
    const value = parseAmount(valueText.trim());
    if (value === null || value < 0) {
      error = t('error.invalid_valuation_value');
      return;
    }
    if (!dateText) {
      error = t('error.invalid_date');
      return;
    }
    try {
      await api.saveAssetValuation(asset.id, editing, dateText, value, today());
      toast.success(t('properties.valuations.saved'));
      refresh();
      await startNew();
    } catch (e) {
      error = errorText(e);
    }
  }

  async function remove(valuation: Valuation) {
    try {
      const token = await api.deleteAssetValuation(asset.id, valuation.date);
      toastDeleted(t('properties.valuations.deleted', { date: dateLabel(valuation.date) }), token);
      refresh();
      if (editing === valuation.date) await startNew();
      else dateInput?.focus();
    } catch (e) {
      toast.error(errorText(e));
    }
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key !== 'Escape' || transactionDialogOpen()) return;
    event.preventDefault();
    onclose();
  }
</script>

<svelte:window onkeydown={onKeydown} />

{#if items}
  <div class="scrim" role="presentation" {...closeOnBackdrop(onclose)}>
    <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="valuations-dialog-title">
      <div class="history">
        <div class="with-help">
          <h2 id="valuations-dialog-title">{t('properties.valuations_named', { name: asset.name })}</h2>
          <HelpTip text={t('properties.valuations.hint')} />
        </div>
        <form
          class="valuation-form"
          use:enterSave
          aria-label={editing ? t('properties.valuations.edit') : t('properties.valuations.new')}
          onsubmit={(e) => { e.preventDefault(); save(); }}
        >
          <div class="valuation-fields">
            <label class="field">{t('properties.valuations.date')}<input class="input" type="date" bind:this={dateInput} bind:value={dateText} max={today()} required /></label>
            <label class="field">{t('properties.valuations.value', { currency: asset.currency })}<input class="input num" bind:this={valueInput} bind:value={valueText} use:amountMask inputmode="decimal" required /></label>
          </div>
          {#if error}<p class="error" role="alert">{error}</p>{/if}
          <div class="valuation-buttons">
            {#if editing}<button class="btn" type="button" onclick={startNew}>{t('properties.valuations.cancel_edit')}</button>{/if}
            <SaveButton label={editing ? undefined : t('common.add')} />
          </div>
        </form>
        <section class="history-list" aria-labelledby="valuations-history-title">
          <h3 id="valuations-history-title">{t('properties.valuations.history')}</h3>
          {#if items.length === 0}
            <p class="muted empty-history">{t('properties.valuations.empty')}</p>
          {:else}
            <table>
              <thead>
                <tr>
                  <th scope="col">{t('properties.valuations.date')}</th>
                  <th scope="col"><span class="visually-hidden">{t('properties.kind')}</span></th>
                  <th scope="col" class="num-col">{t('properties.value')}</th>
                  <th scope="col" class="actions-col"><span class="visually-hidden">{t('properties.actions')}</span></th>
                </tr>
              </thead>
              <tbody>
                {#each items as valuation (`${valuation.date}-${valuation.source}-${valuation.line_id ?? ''}-${valuation.refund_id ?? ''}`)}
                  <tr class:editing={valuation.source === 'manual' && editing === valuation.date}>
                    <th scope="row" class="num date-cell">{dateLabel(valuation.date)}</th>
                    <td>
                      {#if valuation.source === 'capitalised' || valuation.source === 'refund'}
                        <span class="badge">{t(`properties.valuations.source.${valuation.source}`)}</span>
                        {#if valuation.description || valuation.category}
                          <span class="muted capitalised-from">{valuation.description || valuation.category}</span>
                        {/if}
                      {:else if valuation.source === 'purchase'}
                        <span class="muted">{t('properties.valuations.source.purchase')}</span>
                        <span class="muted capitalised-from">{t('properties.valuations.purchase_note')}</span>
                      {:else}
                        <span class="muted">{t('properties.valuations.source.manual')}</span>
                      {/if}
                    </td>
                    <td class="num num-col strong">{valuationAmount(valuation, asset.currency)}</td>
                    <td class="actions-col">
                      {#if valuation.source === 'manual'}
                        <div class="actions">
                          <button class="btn ghost icon-btn" type="button" aria-label={t('properties.valuations.edit_named', { date: dateLabel(valuation.date) })} title={t('common.edit')} onclick={() => edit(valuation)}><Icon name="edit" size={16} /></button>
                          <button class="btn ghost icon-btn" type="button" aria-label={t('properties.valuations.delete_named', { date: dateLabel(valuation.date) })} title={t('common.delete')} onclick={() => remove(valuation)}><Icon name="trash" size={16} /></button>
                        </div>
                      {/if}
                    </td>
                  </tr>
                {/each}
              </tbody>
            </table>
          {/if}
        </section>
        <div class="dialog-actions" data-dialog-footer>
          <button class="btn" type="button" onclick={onclose}>{t('common.close')}</button>
        </div>
      </div>
    </div>
  </div>
{/if}

<style>
  .scrim {
    position: fixed;
    inset: 0;
    background: var(--scrim);
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
    z-index: 50;
    padding: 24px;
  }

  .dialog {
    width: 560px;
    max-width: 100%;
    min-height: 0;
    overflow-y: auto;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--radius);
    padding: 24px;
  }

  .dialog h2 {
    font-size: 20px;
  }

  form {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .history {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .history h3 {
    margin: 0;
    font-size: 15px;
  }

  .valuation-form {
    gap: 10px;
  }

  .valuation-fields {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 12px;
  }

  .valuation-buttons {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }

  .history-list {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .empty-history {
    margin: 0;
    font-size: 14px;
    line-height: 1.5;
  }

  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 14px;
  }

  thead th {
    padding: 12px 8px;
    text-align: left;
    font-size: 12px;
    font-weight: 600;
    color: var(--muted);
  }

  tbody tr {
    border-top: 1px solid var(--line);
  }

  tbody td,
  tbody th {
    padding: 10px 8px;
    vertical-align: middle;
  }

  thead th:first-child,
  .date-cell {
    padding-left: 0;
  }

  .date-cell {
    text-align: left;
    font-weight: 400;
  }

  .num {
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }

  .num-col {
    text-align: right;
  }

  .actions-col {
    width: 1%;
    padding-right: 0;
  }

  .actions {
    display: flex;
    gap: 4px;
    justify-content: flex-end;
    white-space: nowrap;
  }

  .strong {
    font-weight: 700;
  }

  tr.editing {
    background: var(--accent-soft);
  }

  .capitalised-from {
    display: block;
    margin-top: 4px;
    font-size: 12px;
    overflow-wrap: anywhere;
  }

  .badge {
    display: inline-flex;
    padding: 3px 8px;
    border-radius: 999px;
    font-size: 11px;
    font-weight: 700;
    background: var(--accent-soft);
    color: var(--accent-ink);
    white-space: nowrap;
  }

  .icon-btn {
    width: 34px;
    height: 34px;
    padding: 0;
    justify-content: center;
  }

  .dialog-actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
</style>
