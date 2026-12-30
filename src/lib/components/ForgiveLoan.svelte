<script lang="ts">
  import { closeOnBackdrop } from '$lib/backdrop';
  import SaveButton from './SaveButton.svelte';
  import { enterSave } from '$lib/enterSave';
  import { untrack } from 'svelte';
  import { api, type Loan } from '$lib/api';
  import { refresh } from '$lib/app.svelte';
  import { amountInput, money, parseAmount, today } from '$lib/format';
  import { errorText, t } from '$lib/i18n/index.svelte';
  import { amountMask } from '$lib/mask';
  import { toast } from '$lib/toast.svelte';

  let { loan, onclose }: { loan: Loan; onclose: () => void } = $props();

  let amountText = $state(untrack(() => amountInput(loan.remaining)));
  let date = $state(today());
  let error = $state('');
  let saving = $state(false);
  let amountField: HTMLInputElement | undefined = $state();

  $effect(() => {
    amountField?.focus();
  });

  async function save() {
    const amount = parseAmount(amountText.trim());
    if (amount === null || amount <= 0 || amount > loan.remaining) {
      error = t('error.forgiveness_amount_invalid');
      return;
    }
    saving = true;
    try {
      await api.forgiveLoan(loan.id, amount, date, today());
      toast.success(t('loans.forgiven', { name: loan.name }));
      refresh();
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
  <form class="dialog" aria-labelledby="forgive-title" use:enterSave onsubmit={(e) => { e.preventDefault(); save(); }}>
    <h2 id="forgive-title">{t('loans.forgive_title')}</h2>
    <p><strong>{loan.name}</strong> <span class="muted num">· {t('loans.remaining_amount', { amount: money(loan.remaining, loan.currency) })}</span></p>
    <div class="two">
      <label class="field">{t('loans.amount', { currency: loan.currency })}<input class="input num" bind:this={amountField} bind:value={amountText} use:amountMask inputmode="decimal" required /></label>
      <label class="field">{t('tx.date')}<input class="input" type="date" bind:value={date} max={today()} required /></label>
    </div>
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    <div class="dialog-actions" data-dialog-footer>
      <button class="btn" type="button" onclick={onclose}>{t('common.cancel')}</button>
      <SaveButton label={t('loans.forgive_button')} disabled={saving} />
    </div>
  </form>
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
    width: 460px;
    max-width: 100%;
    max-height: 100%;
    overflow-y: auto;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--radius);
    padding: 24px;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .dialog h2 {
    font-size: 20px;
  }

  .dialog p {
    margin: 0;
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
</style>
