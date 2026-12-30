<script lang="ts">
  import { closeOnBackdrop } from '$lib/backdrop';
  import SaveButton from './SaveButton.svelte';
  import { enterSave } from '$lib/enterSave';
  import { untrack } from 'svelte';
  import { api, type Account, type Investment } from '$lib/api';
  import { refresh } from '$lib/app.svelte';
  import { amountInput, money, parseAmount, today } from '$lib/format';
  import { errorText, t } from '$lib/i18n/index.svelte';
  import { amountMask } from '$lib/mask';
  import { toast } from '$lib/toast.svelte';

  let {
    mode,
    investment,
    accounts,
    onclose,
  }: { mode: 'buy' | 'sell' | 'value'; investment: Investment; accounts: Account[]; onclose: () => void } = $props();

  const selling = untrack(() => mode === 'sell');
  const valuing = untrack(() => mode === 'value');
  const usable = $derived(accounts.filter((a) => a.type !== 'loan' && !a.archived && !a.paired));
  const remembered = Number(localStorage.getItem('last_account'));

  let all = $state(selling);
  let accountId = $state<number | null>(untrack(() => (usable.some((a) => a.id === remembered) ? remembered : (usable[0]?.id ?? null))));
  let date = $state(today());
  let amountText = $state(untrack(() => (selling || valuing ? amountInput(investment.value) : '')));
  let otherText = $state('');
  let error = $state('');
  let saving = $state(false);
  let firstInput: HTMLElement | undefined = $state();

  const account = $derived(usable.find((a) => a.id === accountId) ?? null);
  const otherCurrency = $derived(!valuing && !!account && account.currency !== investment.currency);
  const title = $derived(valuing ? t('investments.update_value') : selling ? t('investments.sell') : t('investments.buy'));
  const figure = $derived(
    valuing
      ? t('investments.currently', { amount: money(investment.value, investment.currency) })
      : selling
        ? t('investments.value_now', { amount: money(investment.value, investment.currency) })
        : investment.currency,
  );

  $effect(() => {
    firstInput?.focus();
  });

  function toggleAll(checked: boolean) {
    all = checked;
    if (checked) amountText = amountInput(investment.value);
  }

  async function save() {
    error = '';
    const amount = parseAmount(amountText.trim());
    if (amount === null || amount < 0 || (amount === 0 && !(selling && all) && !valuing)) {
      error = t(valuing ? 'error.invalid_valuation_value' : 'error.amount_invalid');
      return;
    }
    saving = true;
    try {
      if (valuing) {
        await api.saveAssetValuation(investment.id, null, date, amount, today());
        toast.success(t('investments.valuation_saved'));
      } else {
        if (accountId === null) {
          error = t('error.account_required');
          return;
        }
        const input = { account_id: accountId, date, amount, amount_to: otherCurrency ? parseAmount(otherText.trim()) : null, all: selling && all };
        if (selling) await api.sellInvestment(investment.id, input, today());
        else await api.buyInvestment(investment.id, input, today());
        localStorage.setItem('last_account', String(accountId));
        toast.success(t(selling ? 'investments.sold' : 'investments.bought'));
      }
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
  <form class="dialog" aria-labelledby="investment-trade-title" use:enterSave onsubmit={(e) => { e.preventDefault(); save(); }}>
    <h2 id="investment-trade-title">{title} · {investment.name}</h2>
    <p class="muted">{figure}</p>
    {#if valuing}
      <div class="two">
        <label class="field">{t('tx.date')}<input class="input" type="date" bind:this={firstInput} bind:value={date} max={today()} required /></label>
        <label class="field">{t('investments.value')}
          <span class="unit-input"><input class="input num" bind:value={amountText} use:amountMask inputmode="decimal" required /><span class="unit" aria-hidden="true">{investment.currency}</span></span>
        </label>
      </div>
    {:else}
      {#if selling}
        <label class="check"><input type="checkbox" checked={all} onchange={(e) => toggleAll(e.currentTarget.checked)} /><span>{t('investments.all')}</span></label>
      {/if}
      <div class="two">
        <label class="field">{selling ? t('investments.to_account') : t('investments.from_account')}
          <select class="input" bind:this={firstInput} bind:value={accountId}>
            {#each usable as option (option.id)}<option value={option.id}>{option.name} · {option.currency}</option>{/each}
          </select>
        </label>
        <label class="field">{t('tx.date')}<input class="input" type="date" bind:value={date} max={today()} required /></label>
      </div>
      <div class="two">
        <label class="field">
          {otherCurrency ? (selling ? t('investments.amount_in', { currency: investment.currency }) : t('investments.amount_from')) : t('investments.amount')}
          <span class="unit-input"><input class="input num" bind:value={amountText} use:amountMask inputmode="decimal" required /><span class="unit" aria-hidden="true">{selling || !account ? investment.currency : account.currency}</span></span>
        </label>
        {#if otherCurrency && account}
          <label class="field">
            {selling ? t('investments.amount_to_account') : t('investments.amount_in', { currency: investment.currency })}
            <span class="unit-input"><input class="input num" bind:value={otherText} use:amountMask inputmode="decimal" required /><span class="unit" aria-hidden="true">{selling ? account.currency : investment.currency}</span></span>
          </label>
        {/if}
      </div>
    {/if}
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    <div class="dialog-actions" data-dialog-footer>
      <button class="btn" type="button" onclick={onclose}>{t('common.cancel')}</button>
      <SaveButton label={selling ? t('investments.sell') : undefined} disabled={saving} />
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

  .check {
    display: inline-flex;
    align-items: center;
    gap: 8px;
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
    color: var(--muted);
    font-size: 12px;
    pointer-events: none;
  }

  .dialog-actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
</style>
