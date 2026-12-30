<script lang="ts">
  import { closeOnBackdrop } from '$lib/backdrop';
  import SaveButton from './SaveButton.svelte';
  import { enterSave } from '$lib/enterSave';
  import { onMount, tick, untrack } from 'svelte';
  import { api, type Asset, type AssetInput, type Currency } from '$lib/api';
  import { app, refresh, transactionDialogOpen } from '$lib/app.svelte';
  import { amountInput, currencyName, numberText, parseAmount, today } from '$lib/format';
  import { errorText, t } from '$lib/i18n/index.svelte';
  import { amountMask } from '$lib/mask';
  import { toast } from '$lib/toast.svelte';

  let { vehicle, onclose }: { vehicle: Asset | null; onclose: () => void } = $props();

  const original = untrack(() => vehicle);
  let currencies = $state<Currency[]>([]);
  let form = $state<AssetInput>({
    kind: 'vehicle',
    role: 'vehicle',
    name: original?.name ?? '',
    purchase_date: original?.purchase_date ?? null,
    purchase_price: original?.purchase_price ?? null,
    currency: original?.currency ?? app.baseCurrency,
    notes: original?.notes ?? '',
    property_type_id: null,
  });
  let priceText = $state(original ? amountInput(original.purchase_price) : '');
  let dateText = $state(original?.purchase_date ?? '');
  let odometerText = $state('');
  let error = $state('');
  let nameInput: HTMLInputElement | undefined = $state();

  onMount(() => {
    api.listCurrencies().then((items) => (currencies = items));
    if (original) {
      api.vehicleOdometer(original.id, today()).then((km) => {
        if (km !== null && odometerText === '') odometerText = numberText(km);
      });
    }
    tick().then(() => nameInput?.focus());
  });

  async function save() {
    const trimmed = priceText.trim();
    const purchasePrice = parseAmount(trimmed);
    if (trimmed !== '' && purchasePrice === null) {
      error = t('error.invalid_purchase_price');
      return;
    }
    const odometer = parseAmount(odometerText.trim());
    if (odometerText.trim() !== '' && (odometer === null || odometer % 100 !== 0)) {
      error = t('error.odometer_invalid');
      return;
    }
    const odometerKm = odometer === null ? null : odometer / 100;
    const input: AssetInput = { ...form, purchase_price: purchasePrice, purchase_date: dateText || null };
    try {
      if (original === null) await api.createAsset(input, odometerKm, today());
      else await api.updateAsset(original.id, input, odometerKm, today());
      onclose();
      toast.success(t('vehicles.saved'));
      refresh();
    } catch (e) {
      error = errorText(e);
    }
  }

  async function archive() {
    if (!original) return;
    try {
      await api.setVehicleArchived(original.id, true);
      toast.success(t('vehicles.archived_done', { name: original.name }));
      onclose();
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
  <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="vehicle-dialog-title">
    <form use:enterSave onsubmit={(e) => { e.preventDefault(); save(); }}>
      <h2 id="vehicle-dialog-title">{original === null ? t('vehicles.new_title') : t('vehicles.edit')}</h2>
      <label class="field">{t('properties.name')}<input class="input" bind:this={nameInput} bind:value={form.name} placeholder={t('vehicles.name_placeholder')} required maxlength="80" /></label>
      <div class="two">
        <label class="field">
          <span>{t('properties.purchase_date')} <small class="muted">{t('vehicles.optional')}</small></span>
          <input class="input" type="date" bind:value={dateText} />
        </label>
        <label class="field">
          <span>{t('properties.purchase_price')} <small class="muted">{t('vehicles.optional')}</small></span>
          <input class="input num" bind:value={priceText} use:amountMask inputmode="decimal" />
        </label>
      </div>
      <div class="two">
        <label class="field">{t('properties.currency')}
          <select class="input" bind:value={form.currency}>
            {#each currencies as currency (currency.code)}<option value={currency.code}>{currency.code} · {currencyName(currency)}</option>{/each}
          </select>
        </label>
        <label class="field">
          <span>{t('vehicle.odometer')} <small class="muted">{t('vehicles.optional')}</small></span>
          <span class="unit-input">
            <input class="input num" bind:value={odometerText} use:amountMask={{ decimals: 0 }} inputmode="numeric" autocomplete="off" />
            <span class="unit" aria-hidden="true">km</span>
          </span>
        </label>
      </div>
      <label class="field">{t('properties.notes')}<textarea class="input notes" bind:value={form.notes} rows="2"></textarea></label>
      {#if error}<p class="error" role="alert">{error}</p>{/if}
      <div class="dialog-actions" data-dialog-footer>
        {#if original && !original.archived}
          <button class="btn danger-text archive" type="button" onclick={archive}>{t('common.archive')}</button>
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
    gap: 12px;
    z-index: 50;
    padding: 24px;
  }

  .dialog {
    width: 500px;
    max-width: 100%;
    min-height: 0;
    overflow-y: auto;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--radius);
    padding: 24px;
  }

  form {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  h2 {
    font-size: 20px;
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

  .two {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 12px;
  }

  .dialog-actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }

  .archive {
    margin-right: auto;
  }
</style>
