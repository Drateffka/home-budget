<script lang="ts">
  import { closeOnBackdrop } from '$lib/backdrop';
  import SaveButton from './SaveButton.svelte';
  import { enterSave } from '$lib/enterSave';
  import { untrack } from 'svelte';
  import { api, type Account, type LoanDirection } from '$lib/api';
  import { app, refresh } from '$lib/app.svelte';
  import { parseAmount, today } from '$lib/format';
  import { errorText, t } from '$lib/i18n/index.svelte';
  import { amountMask } from '$lib/mask';
  import { toast } from '$lib/toast.svelte';

  let { accounts, onclose }: { accounts: Account[]; onclose: () => void } = $props();

  const directions: LoanDirection[] = ['lent', 'borrowed'];
  const usable = $derived(accounts.filter((a) => a.type !== 'loan' && !a.archived && !a.paired));

  let direction = $state<LoanDirection>('lent');
  let counterparty = $state('');
  let amountText = $state('');
  let date = $state(today());
  let accountId = $state<number | null>(untrack(() => usable[0]?.id ?? null));
  let dueDate = $state('');
  let error = $state('');
  let saving = $state(false);
  let nameInput: HTMLInputElement | undefined = $state();

  const currency = $derived(usable.find((a) => a.id === accountId)?.currency ?? app.baseCurrency);

  $effect(() => {
    nameInput?.focus();
  });

  async function save() {
    const amount = parseAmount(amountText.trim());
    if (amount === null || amount <= 0) {
      error = t('error.amount_invalid');
      return;
    }
    saving = true;
    try {
      await api.createLoan({ direction, counterparty, amount, date, account_id: accountId, due_date: dueDate || null }, today());
      toast.success(t('loans.saved'));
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
  <form class="dialog" aria-labelledby="loan-dialog-title" use:enterSave onsubmit={(e) => { e.preventDefault(); save(); }}>
    <h2 id="loan-dialog-title">{t('loans.new')}</h2>
    <div class="segmented" role="radiogroup" aria-label={t('accounts.loan_direction')}>
      {#each directions as option (option)}
        <button type="button" role="radio" aria-checked={direction === option} onclick={() => (direction = option)}>{t(`loans.direction.${option}`)}</button>
      {/each}
    </div>
    <label class="field">{t('loans.who')}<input class="input" bind:this={nameInput} bind:value={counterparty} required maxlength="80" /></label>
    <div class="two">
      <label class="field">{t('loans.amount', { currency })}<input class="input num" bind:value={amountText} use:amountMask inputmode="decimal" required /></label>
      <label class="field">{t('tx.date')}<input class="input" type="date" bind:value={date} required /></label>
    </div>
    <div class="two">
      <label class="field">{t(direction === 'lent' ? 'loans.from_account' : 'loans.to_account')}
        <select class="input" bind:value={accountId}>
          <option value={null}>{t('loans.no_transfer')}</option>
          {#each usable as account (account.id)}<option value={account.id}>{account.name} · {account.currency}</option>{/each}
        </select>
      </label>
      <label class="field">{t('loans.due_date_optional')}<input class="input" type="date" bind:value={dueDate} /></label>
    </div>
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    <div class="dialog-actions" data-dialog-footer>
      <button class="btn" type="button" onclick={onclose}>{t('common.cancel')}</button>
      <SaveButton disabled={saving} />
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
    width: 520px;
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
