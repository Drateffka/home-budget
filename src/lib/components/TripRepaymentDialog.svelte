<script lang="ts">
  import { untrack } from 'svelte';
  import { closeOnBackdrop } from '$lib/backdrop';
  import SaveButton from './SaveButton.svelte';
  import { enterSave } from '$lib/enterSave';
  import { api, type Account, type Currency, type TripDetail, type TripRepayment } from '$lib/api';
  import { app, refresh } from '$lib/app.svelte';
  import { amountInput, money, parseAmount, today } from '$lib/format';
  import { errorText, t } from '$lib/i18n/index.svelte';
  import { amountMask } from '$lib/mask';
  import { toast } from '$lib/toast.svelte';
  import { targetName } from '$lib/transferTargets';
  import Icon from './Icon.svelte';

  let {
    trip,
    repayment = null,
    open = null,
    onclose,
  }: { trip: TripDetail; repayment?: TripRepayment | null; open?: { from: number; to: number; amount: number } | null; onclose: () => void } = $props();

  const editing = untrack(() => repayment);
  const suggested = untrack(() => open);
  const people = untrack(() => trip.participants);
  const meId = people.find((person) => person.is_me)?.id ?? null;

  let from = $state<number>(editing?.from_participant ?? suggested?.from ?? people.find((p) => !p.is_me)?.id ?? people[0].id);
  let to = $state<number>(editing?.to_participant ?? suggested?.to ?? meId ?? people[0].id);
  let date = $state(editing?.date ?? today());
  let amountText = $state(amountInput(editing?.amount ?? suggested?.amount ?? null));
  let currency = $state(editing?.currency ?? untrack(() => app.baseCurrency));
  let currencies = $state<Currency[]>([]);
  let accounts = $state<Account[]>([]);
  let toAccount = $state(editing ? editing.account_id !== null : false);
  let accountId = $state<number | null>(editing?.account_id ?? null);
  let error = $state('');
  let saving = $state(false);
  let amountField: HTMLInputElement | undefined = $state();

  $effect(() => {
    api.listCurrencies().then((list) => (currencies = list), () => (currencies = []));
    api.listAccounts(untrack(() => app.month)).then(
      (list) => {
        accounts = list.filter((account) => !account.archived && !account.paired && account.type !== 'loan');
        if (accountId === null) {
          const remembered = Number(localStorage.getItem('last_account'));
          accountId = (accounts.find((a) => a.id === remembered) ?? accounts[0])?.id ?? null;
        }
      },
      () => (accounts = []),
    );
    untrack(() => amountField?.focus());
  });

  const withMe = $derived(meId !== null && (from === meId || to === meId));
  const amount = $derived(parseAmount(amountText));

  async function save() {
    if (amount === null || amount <= 0) {
      error = errorText('repayment_amount_positive');
      return;
    }
    saving = true;
    try {
      const input = { trip_id: trip.id, from_participant: from, to_participant: to, date, amount, currency, account_id: withMe && toAccount ? accountId : null };
      if (editing) await api.updateTripRepayment(editing.id, input, today());
      else await api.createTripRepayment(input, today());
      toast.success(t('trips.repayment_saved'));
      refresh();
      onclose();
    } catch (e) {
      error = String(e) === 'missing_rate' ? t('trips.cost_missing_rate', { currency }) : errorText(e);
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
  <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="trip-repayment-title">
    <form use:enterSave onsubmit={(e) => { e.preventDefault(); save(); }}>
      <div class="head">
        <h2 id="trip-repayment-title">{t('trips.repayment_title', { name: trip.name })}</h2>
        <button class="btn icon ghost" type="button" aria-label={t('common.close')} title="Esc" onclick={onclose}><Icon name="close" size={18} stroke={2} /></button>
      </div>
      <div class="row">
        <label class="field">{t('trips.repayment_from')}
          <select class="input" bind:value={from}>
            {#each people as person (person.id)}<option value={person.id}>{person.name}</option>{/each}
          </select>
        </label>
        <label class="field">{t('trips.repayment_to')}
          <select class="input" bind:value={to}>
            {#each people as person (person.id)}<option value={person.id}>{person.name}</option>{/each}
          </select>
        </label>
        <label class="field">{t('trips.cost_date')}<input class="input" type="date" bind:value={date} required /></label>
      </div>
      <div class="amount">
        <label class="amount-value">
          <span class="sr">{t('trips.cost_amount')}</span>
          <input bind:this={amountField} bind:value={amountText} use:amountMask inputmode="decimal" placeholder="0,00" autocomplete="off" />
        </label>
        <select class="input currency" aria-label={t('trips.cost_currency')} bind:value={currency}>
          {#if !currencies.some((c) => c.code === currency)}<option value={currency}>{currency}</option>{/if}
          {#each currencies as option (option.code)}<option value={option.code}>{option.code}</option>{/each}
        </select>
      </div>
      {#if suggested && !editing}<span class="muted small num of">{t('trips.repayment_of', { amount: money(suggested.amount, app.baseCurrency) })}</span>{/if}
      {#if withMe && accounts.length > 0}
        <button class="switch" type="button" role="switch" aria-checked={toAccount} onclick={() => (toAccount = !toAccount)}><span class="track"></span>{t(from === meId ? 'trips.repayment_from_account' : 'trips.repayment_to_account')}</button>
        {#if toAccount}
          <label class="field">{t('trips.repayment_account')}
            <select class="input" bind:value={accountId}>
              {#each accounts as option (option.id)}<option value={option.id}>{targetName(option)} · {option.currency}</option>{/each}
            </select>
          </label>
        {/if}
      {/if}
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
    width: 600px;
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

  .row {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 10px;
  }

  .amount {
    display: flex;
    align-items: center;
    gap: 10px;
    height: 72px;
    padding: 0 16px;
    border: 1px solid var(--line);
    border-radius: 12px;
    background: var(--bg);
  }

  .amount:focus-within {
    border-color: var(--accent);
  }

  .amount-value {
    flex: 1;
    min-width: 0;
    display: flex;
  }

  .amount-value input {
    flex: 1;
    min-width: 0;
    border: 0;
    outline: 0;
    background: transparent;
    text-align: right;
    font-size: 32px;
    font-weight: 700;
    color: var(--ink);
    font-variant-numeric: tabular-nums;
  }

  .currency {
    flex: none;
    width: 88px;
    height: 36px;
    background: var(--surface);
  }

  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip: rect(0 0 0 0);
  }

  .of {
    align-self: flex-end;
    margin-top: -6px;
    font-size: 12px;
  }

  .switch {
    align-self: flex-start;
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 0;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    font-size: 13px;
    font-weight: 600;
  }

  .switch[aria-checked='true'] .track {
    border-color: var(--accent);
    background: var(--accent);
  }

  .switch[aria-checked='true'] .track::after {
    left: 15px;
    background: var(--on-accent);
  }

  .track {
    position: relative;
    flex: none;
    width: 30px;
    height: 18px;
    border: 1px solid var(--muted);
    border-radius: 999px;
    background: var(--surface);
  }

  .track::after {
    content: '';
    position: absolute;
    top: 3px;
    left: 3px;
    width: 10px;
    height: 10px;
    border-radius: 50%;
    background: var(--muted);
  }

  .error {
    margin: 0;
  }

  .dialog-actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
</style>
