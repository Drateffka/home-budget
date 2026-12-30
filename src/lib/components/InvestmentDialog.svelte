<script lang="ts">
  import { closeOnBackdrop } from '$lib/backdrop';
  import SaveButton from './SaveButton.svelte';
  import { enterSave } from '$lib/enterSave';
  import { untrack } from 'svelte';
  import { api, type Account, type Currency, type Investment, type InvestmentType } from '$lib/api';
  import { app, refresh } from '$lib/app.svelte';
  import { currencyName, parseAmount, today } from '$lib/format';
  import { errorText, t } from '$lib/i18n/index.svelte';
  import { amountMask } from '$lib/mask';
  import { toast } from '$lib/toast.svelte';

  let {
    investment = null,
    accounts,
    currencies,
    types,
    onclose,
    onsaved,
  }: {
    investment?: Investment | null;
    accounts: Account[];
    currencies: Currency[];
    types: InvestmentType[];
    onclose: () => void;
    onsaved?: (id: number) => void;
  } = $props();

  const editing = untrack(() => investment);
  const paying = $derived(accounts.filter((a) => a.type !== 'loan' && !a.archived && !a.paired));
  const existing = $derived(accounts.filter((a) => a.type === 'investment' && !a.archived && !a.paired));

  let name = $state(editing?.name ?? '');
  let typeId = $state<number | null>(untrack(() => editing?.type_id ?? types[0]?.id ?? null));
  let currency = $state(editing?.currency ?? app.baseCurrency);
  let notes = $state(editing?.notes ?? '');
  let source = $state<string>(untrack(() => (paying[0] ? `from:${paying[0].id}` : 'none')));
  let date = $state(today());
  let amountText = $state('');
  let amountToText = $state('');
  let error = $state('');
  let saving = $state(false);
  let nameInput: HTMLInputElement | undefined = $state();

  const sourceKind = $derived(source.split(':')[0]);
  const sourceId = $derived(Number(source.split(':')[1]) || null);
  const sourceAccount = $derived(accounts.find((a) => a.id === sourceId) ?? null);
  const shownCurrency = $derived(sourceKind === 'pair' && sourceAccount ? sourceAccount.currency : currency);
  const otherCurrency = $derived(sourceKind === 'from' && !!sourceAccount && sourceAccount.currency !== shownCurrency);

  $effect(() => {
    nameInput?.focus();
  });

  async function save() {
    error = '';
    saving = true;
    try {
      if (editing) {
        await api.updateInvestment(editing.id, { name, investment_type_id: typeId, notes });
        toast.success(t('investments.saved'));
        refresh();
        onclose();
        return;
      }
      const amount = sourceKind === 'pair' ? null : parseAmount(amountText.trim());
      if (sourceKind !== 'pair' && (amount === null || amount <= 0)) {
        error = t('error.amount_invalid');
        return;
      }
      const id = await api.createInvestment(
        {
          name,
          investment_type_id: typeId,
          currency: shownCurrency,
          notes,
          account_id: sourceKind === 'from' ? sourceId : null,
          pair_account_id: sourceKind === 'pair' ? sourceId : null,
          date,
          amount,
          amount_to: otherCurrency ? parseAmount(amountToText.trim()) : null,
        },
        today(),
      );
      toast.success(t('investments.saved'));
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
  <form class="dialog" aria-labelledby="investment-dialog-title" use:enterSave onsubmit={(e) => { e.preventDefault(); save(); }}>
    <h2 id="investment-dialog-title">{editing ? t('investments.edit') : t('investments.new')}</h2>
    <label class="field">{t('investments.name')}<input class="input" bind:this={nameInput} bind:value={name} required maxlength="80" /></label>
    <div class="two">
      <label class="field">{t('investments.type')}
        <select class="input" bind:value={typeId}>
          {#each types as type (type.id)}<option value={type.id}>{type.name}</option>{/each}
        </select>
      </label>
      {#if !editing}
        <label class="field">{t('investments.currency')}
          <select class="input" bind:value={currency} disabled={sourceKind === 'pair'}>
            {#each currencies as option (option.code)}<option value={option.code}>{option.code} · {currencyName(option)}</option>{/each}
          </select>
        </label>
      {/if}
    </div>
    {#if editing}
      <label class="field">{t('investments.notes')}<input class="input" bind:value={notes} maxlength="200" /></label>
    {:else}
      <div class="two">
        <label class="field">{t('investments.from_account')}
          <select class="input" bind:value={source}>
            {#each paying as account (account.id)}<option value="from:{account.id}">{account.name} · {account.currency}</option>{/each}
            <option value="none">{t('investments.no_transfer')}</option>
            {#if existing.length > 0}
              <optgroup label={t('investments.existing_accounts')}>
                {#each existing as account (account.id)}<option value="pair:{account.id}">{account.name} · {account.currency}</option>{/each}
              </optgroup>
            {/if}
          </select>
        </label>
        <label class="field">{t('tx.date')}<input class="input" type="date" bind:value={date} required disabled={sourceKind === 'pair'} /></label>
      </div>
      {#if sourceKind !== 'pair'}
        <div class="two">
          <label class="field">{otherCurrency ? t('investments.amount_from') : t('investments.amount')}
            <span class="unit-input"><input class="input num" bind:value={amountText} use:amountMask inputmode="decimal" required /><span class="unit" aria-hidden="true">{sourceKind === 'from' && sourceAccount ? sourceAccount.currency : shownCurrency}</span></span>
          </label>
          {#if otherCurrency}
            <label class="field">{t('investments.amount_in', { currency: shownCurrency })}
              <span class="unit-input"><input class="input num" bind:value={amountToText} use:amountMask inputmode="decimal" required /><span class="unit" aria-hidden="true">{shownCurrency}</span></span>
            </label>
          {/if}
        </div>
      {/if}
    {/if}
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
