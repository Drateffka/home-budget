<script lang="ts">
  import { tick, untrack } from 'svelte';
  import { closeOnBackdrop } from '$lib/backdrop';
  import { api, type Account, type Category, type Currency, type TripCost, type TripDetail, type TripShare } from '$lib/api';
  import { app, refresh } from '$lib/app.svelte';
  import { amountInput, money, parseAmount, today } from '$lib/format';
  import { errorText, t } from '$lib/i18n/index.svelte';
  import { amountMask } from '$lib/mask';
  import { ask } from '$lib/confirm.svelte';
  import { toast } from '$lib/toast.svelte';
  import { pluralKey } from '$lib/vehicles';
  import { targetName } from '$lib/transferTargets';
  import Icon from './Icon.svelte';
  import NewCategory from './NewCategory.svelte';
  import SaveButton from './SaveButton.svelte';
  import { enterSavesFrom } from '$lib/enterSave';
  import TripCategoryChips from './TripCategoryChips.svelte';

  type CostLine = { categoryId: number | null; amountText: string };

  let { trip, cost = null, onclose }: { trip: TripDetail; cost?: TripCost | null; onclose: () => void } = $props();

  const editing = untrack(() => cost);
  const people = untrack(() => trip.participants);
  const me = people.find((person) => person.is_me);
  const lastOutside = untrack(() => trip.costs.filter((c) => c.kind === 'outside').at(-1));

  let description = $state(editing?.description ?? '');
  let categoryId = $state<number | null>(editing?.category_id ?? null);
  let payer = $state<number | null>(editing?.paid_by ?? null);
  let date = $state(editing?.date ?? lastOutside?.date ?? today());
  let amountText = $state(amountInput(editing?.amount));
  let currency = $state(editing?.currency ?? lastOutside?.currency ?? untrack(() => app.baseCurrency));
  let currencies = $state<Currency[]>([]);
  let accounts = $state<Account[]>([]);
  let accountId = $state<number | null>(null);
  let fromAccount = $state(!editing);
  let splitOpen = $state(false);
  let amountsMode = $state(editing?.shares.some((s) => s.amount !== null) ?? false);
  let ticked = $state<number[]>(editing && editing.shares.length > 0 ? editing.shares.map((s) => s.participant_id) : people.map((p) => p.id));
  let shareTexts = $state<Record<number, string>>(Object.fromEntries(people.map((p) => [p.id, amountInput(editing?.shares.find((s) => s.participant_id === p.id)?.amount ?? null)])));
  let lines = $state<CostLine[]>((editing?.lines ?? []).map((line) => ({ categoryId: line.category_id, amountText: amountInput(line.amount) })));
  let lineAdding = $state<Record<number, boolean>>({});
  let tripCategories = $state<Category[]>([]);
  let error = $state('');
  let saving = $state(false);
  let descriptionInput: HTMLInputElement | undefined = $state();
  let linesList: HTMLDivElement | undefined = $state();
  const keptCategories = new Set(untrack(() => (editing?.lines ?? []).map((line) => line.category_id)));

  $effect(() => {
    void app.version;
    api.listCategories().then(
      (all) => (tripCategories = all.filter((c) => c.scope === 'trip' && c.kind === 'expense' && (!c.archived || keptCategories.has(c.id)))),
      () => (tripCategories = []),
    );
  });

  $effect(() => {
    api.listCurrencies().then((list) => (currencies = list), () => (currencies = []));
    if (!editing) {
      api.listAccounts(untrack(() => app.month)).then(
        (list) => {
          accounts = list.filter((account) => !account.archived && !account.paired);
          const remembered = Number(localStorage.getItem('last_account'));
          accountId = (accounts.find((a) => a.id === remembered) ?? accounts.find((a) => a.type !== 'loan') ?? accounts[0])?.id ?? null;
          if (accounts.length === 0) fromAccount = false;
        },
        () => (fromAccount = false),
      );
    }
    untrack(() => descriptionInput?.focus());
  });

  const amount = $derived(parseAmount(amountText));
  const splitting = $derived(lines.length > 0);
  const remaining = $derived((amount ?? 0) - lines.reduce((sum, line) => sum + (parseAmount(line.amountText) ?? 0), 0));
  const account = $derived(accounts.find((a) => a.id === accountId));
  const shownCurrency = $derived(fromAccount ? (account?.currency ?? app.baseCurrency) : currency);
  const everyone = $derived(ticked.length === people.length && !amountsMode);
  const splitLabel = $derived(everyone ? t('trips.split_everyone', { count: people.length }) : t(pluralKey('trips.split_people', ticked.length), { count: ticked.length }));
  const shareSum = $derived(ticked.reduce((sum, id) => sum + (parseAmount(shareTexts[id] ?? '') ?? 0), 0));
  const approx = $derived.by(() => {
    if (shownCurrency === app.baseCurrency || amount === null) return '';
    const rate = currencies.find((c) => c.code === shownCurrency)?.rate;
    return rate ? `≈ ${money(Math.round(amount * rate), app.baseCurrency, 0)}` : '';
  });
  const title = $derived(t(editing ? 'trips.cost_edit' : 'trips.cost_new', { name: trip.name }));

  function startSplit() {
    lines = [
      { categoryId, amountText: amount ? amountInput(amount) : '' },
      { categoryId: null, amountText: '' },
    ];
  }

  async function stopSplit() {
    categoryId = lines[0]?.categoryId ?? null;
    lines = [];
    lineAdding = {};
    await tick();
    descriptionInput?.focus();
  }

  async function addLine() {
    lines = [...lines, { categoryId: null, amountText: remaining > 0 ? amountInput(remaining) : '' }];
    await tick();
    linesList?.querySelectorAll<HTMLSelectElement>('.line-category')[lines.length - 1]?.focus();
  }

  async function removeLine(index: number) {
    if (lines.length <= 2) {
      lines = lines.filter((_, i) => i !== index);
      await stopSplit();
      return;
    }
    lines = lines.filter((_, i) => i !== index);
    lineAdding = {};
    await tick();
    linesList?.querySelectorAll<HTMLSelectElement>('.line-category')[Math.min(index, lines.length - 1)]?.focus();
  }

  function createdLineCategory(index: number, category: Category) {
    tripCategories = [...tripCategories, category];
    lines[index].categoryId = category.id;
  }

  function costLines() {
    return lines.map((line) => ({ category_id: line.categoryId, amount: parseAmount(line.amountText) ?? 0 }));
  }

  function toggleTicked(id: number, on: boolean) {
    ticked = on ? people.map((p) => p.id).filter((other) => other === id || ticked.includes(other)) : ticked.filter((other) => other !== id);
  }

  function split(): TripShare[] | null {
    if (people.length === 0 || everyone) return null;
    return ticked.map((id) => ({ participant_id: id, amount: amountsMode ? (parseAmount(shareTexts[id] ?? '') ?? 0) : null }));
  }

  function message(e: unknown): string {
    return String(e) === 'missing_rate' ? t('trips.cost_missing_rate', { currency: shownCurrency }) : errorText(e);
  }

  async function save(addAnother: boolean) {
    if (saving) return;
    error = '';
    const input = { trip_id: trip.id, date, description, category_id: splitting ? null : categoryId, amount: amount ?? 0, currency, paid_by: payer, split: split(), lines: costLines() };
    if (fromAccount && accountId === null) {
      error = t('error.account_required');
      return;
    }
    if (fromAccount && (amount ?? 0) <= 0) {
      error = t('error.trip_cost_amount_positive');
      return;
    }
    if (splitting && lines.some((line) => line.categoryId === null)) {
      error = t('error.trip_category_required');
      return;
    }
    if (splitting && remaining !== 0) {
      error = t('error.lines_sum_mismatch');
      return;
    }
    if (fromAccount && !splitting && categoryId === null) {
      error = t('error.trip_category_required');
      return;
    }
    saving = true;
    try {
      if (editing) await api.updateTripCost(editing.id, input);
      else if (fromAccount && accountId !== null) await saveTransaction(accountId, amount ?? 0);
      else await api.createTripCost(input);
      refresh();
      if (addAnother && !editing) {
        toast.success(t('trips.cost_added'));
        description = '';
        amountText = '';
        categoryId = null;
        lines = [];
        lineAdding = {};
        shareTexts = Object.fromEntries(people.map((p) => [p.id, '']));
        await tick();
        descriptionInput?.focus();
      } else {
        onclose();
      }
    } catch (e) {
      error = message(e);
    } finally {
      saving = false;
    }
  }

  async function saveTransaction(account: number, value: number) {
    const parts = splitting ? costLines() : [{ category_id: categoryId, amount: value }];
    const transactionLines = parts.map((part) => ({ amount: part.amount, category_id: part.category_id, asset_id: null, trip_id: trip.id }));
    await api.createTripTransaction({ kind: 'expense', date, description, account_id: account, to_account_id: null, amount: value, amount_to: null, lines: transactionLines }, split());
    localStorage.setItem('last_account', String(account));
  }

  async function remove() {
    if (!editing) return;
    const confirmed = await ask({
      title: t('trips.cost_confirm_delete'),
      names: { name: editing.description || (editing.category_name ?? (editing.lines.length > 0 ? t('tx.split', { count: editing.lines.length }) : '')) },
      confirmLabel: t('common.delete'),
      danger: true,
    });
    if (!confirmed) return;
    try {
      await api.deleteTripCost(editing.id);
      toast.success(t('trips.cost_deleted'));
      refresh();
      onclose();
    } catch (e) {
      error = message(e);
    }
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key === 'Escape') {
      event.preventDefault();
      onclose();
    } else if (event.key === 'Enter' && !event.isComposing) {
      const addAnother = event.ctrlKey || event.metaKey;
      if (event.target instanceof Element && event.target.closest('.new-category')) return;
      if (!addAnother && !enterSavesFrom(event.target)) return;
      event.preventDefault();
      save(addAnother);
    }
  }
</script>

<svelte:window onkeydown={onKeydown} />

<div class="scrim" role="presentation" {...closeOnBackdrop(onclose)}>
  <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="trip-cost-title">
    <div class="head">
      <h2 id="trip-cost-title">{title}</h2>
      <button class="btn icon ghost" type="button" aria-label={t('common.close')} title="Esc" onclick={onclose}><Icon name="close" size={18} stroke={2} /></button>
    </div>
    <div class="body">
      <button class="switch" type="button" role="switch" aria-checked={fromAccount} disabled={!!editing || accounts.length === 0} onclick={() => (fromAccount = !fromAccount)}><span class="track"></span>{t('trips.cost_from_account')}</button>
      <div class="columns">
        <div class="column">
          <label class="field">{t('trips.cost_description')}<input class="input" bind:this={descriptionInput} bind:value={description} maxlength="120" autocomplete="off" /></label>
          <div class="field">
            <div class="field-head">
              <span>{t('trips.cost_category')}</span>
              {#if splitting}
                <button class="link" type="button" onclick={stopSplit}>{t('tx.unsplit')}</button>
              {:else}
                <button class="link" type="button" onclick={startSplit}>{t('tx.split_link')}</button>
              {/if}
            </div>
            {#if splitting}
              <div class="cost-lines" bind:this={linesList}>
                {#each lines as line, i (i)}
                  <div class="cost-line">
                    <div class="line-category-cell">
                      {#if !lineAdding[i]}
                        <select class="input line-category" aria-label={t('tx.line_category', { n: i + 1 })} bind:value={line.categoryId}>
                          <option value={null}>–</option>
                          {#each tripCategories as category (category.id)}<option value={category.id}>{category.name}</option>{/each}
                        </select>
                      {/if}
                      <NewCategory kind="expense" scope="trip" chip={false} bind:adding={lineAdding[i]} oncreated={(category) => createdLineCategory(i, category)} />
                    </div>
                    <input class="input num" aria-label={t('tx.line_amount', { n: i + 1 })} bind:value={line.amountText} use:amountMask inputmode="decimal" autocomplete="off" />
                    <button class="btn icon ghost" type="button" aria-label={t('tx.remove_line', { n: i + 1 })} onclick={() => removeLine(i)}><Icon name="close" size={16} /></button>
                  </div>
                {/each}
              </div>
              <div class="field-head">
                <span class="num small" class:expense={remaining !== 0}>{t('tx.remaining', { amount: amountInput(remaining) })}</span>
                <button class="link" type="button" onclick={addLine}>+ {t('tx.add_line')}</button>
              </div>
            {:else}
              <TripCategoryChips bind:value={categoryId} label={t('trips.cost_category')} />
            {/if}
          </div>
        </div>
        <div class="column">
          <div class="pair" class:wide={fromAccount}>
            {#if fromAccount}
              <label class="field">{t('tx.from_account')}
                <select class="input" bind:value={accountId}>
                  {#each accounts as option (option.id)}<option value={option.id}>{targetName(option)} · {option.currency}</option>{/each}
                </select>
              </label>
            {:else if people.length > 0}
              <label class="field">{t('trips.cost_paid_by')}
                <select class="input" bind:value={payer}>
                  <option value={null}>{me?.name ?? t('trips.me')}</option>
                  {#each people.filter((person) => !person.is_me) as person (person.id)}<option value={person.id}>{person.name}</option>{/each}
                </select>
              </label>
            {/if}
            <label class="field">{t('trips.cost_date')}<input class="input" type="date" bind:value={date} required /></label>
          </div>
          <div class="amount">
            <label class="amount-value">
              <span class="sr">{t('trips.cost_amount')}</span>
              <input bind:value={amountText} use:amountMask inputmode="decimal" placeholder="0,00" autocomplete="off" />
            </label>
            {#if fromAccount}
              <span class="fixed-currency">{shownCurrency}</span>
            {:else}
              <select class="input currency" aria-label={t('trips.cost_currency')} bind:value={currency}>
                {#if !currencies.some((c) => c.code === currency)}<option value={currency}>{currency}</option>{/if}
                {#each currencies as option (option.code)}<option value={option.code}>{option.code}</option>{/each}
              </select>
            {/if}
          </div>
          <div class="under">
            {#if people.length > 0}
              <button class="split-toggle" type="button" aria-expanded={splitOpen} aria-controls="trip-cost-split" onclick={() => (splitOpen = !splitOpen)}>
                {splitLabel}<Icon name="chevron-down" size={16} />
              </button>
            {/if}
            {#if approx}<span class="muted small num">{approx}</span>{/if}
          </div>
        </div>
      </div>
      {#if splitOpen && people.length > 0}
        <div class="split" id="trip-cost-split">
          <div class="split-head">
            <div class="segmented" role="group" aria-label={t('trips.split_mode')}>
              <button type="button" aria-pressed={!amountsMode} onclick={() => (amountsMode = false)}>{t('trips.split_equal')}</button>
              <button type="button" aria-pressed={amountsMode} onclick={() => (amountsMode = true)}>{t('trips.split_amounts')}</button>
            </div>
            {#if amountsMode}<span class="muted small num sum">{t('trips.split_sum', { sum: amountInput(shareSum), total: amountInput(amount ?? 0), currency: shownCurrency })}</span>{/if}
          </div>
          <div class="split-grid">
            {#each people as person (person.id)}
              <div class="split-row">
                <label class="person"><input type="checkbox" checked={ticked.includes(person.id)} onchange={(e) => toggleTicked(person.id, e.currentTarget.checked)} />{person.name}</label>
                {#if amountsMode}
                  <input class="input num share" aria-label={t('trips.split_share', { name: person.name })} bind:value={shareTexts[person.id]} use:amountMask inputmode="decimal" autocomplete="off" disabled={!ticked.includes(person.id)} />
                {/if}
              </div>
            {/each}
          </div>
        </div>
      {/if}
      {#if error}<p class="error" role="alert">{error}</p>{/if}
    </div>
    <div class="foot" data-dialog-footer>
      {#if editing}
        <button class="btn danger" type="button" onclick={remove}><Icon name="trash" size={16} />{t('common.delete')}</button>
      {:else}
        <button class="btn" type="button" aria-keyshortcuts="Control+Enter" onclick={() => save(true)} disabled={saving}>{t('trips.cost_save_next')} <span class="key" aria-hidden="true">(Ctrl+Enter)</span></button>
      {/if}
      <SaveButton type="button" onclick={() => save(false)} disabled={saving} />
    </div>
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
    width: 860px;
    max-width: 100%;
    max-height: 100%;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--radius);
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  .head {
    flex: none;
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 16px;
    padding: 8px 16px 4px 24px;
  }

  .head h2 {
    font-size: 18px;
    font-weight: 700;
    overflow-wrap: anywhere;
  }

  .body {
    flex: 1 1 auto;
    min-height: 0;
    overflow-y: auto;
    padding: 4px 24px 12px;
    display: flex;
    flex-direction: column;
    gap: 10px;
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

  .switch:disabled {
    opacity: 0.55;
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

  .columns {
    display: grid;
    grid-template-columns: minmax(0, 1.35fr) minmax(0, 1fr);
    gap: 16px;
  }

  .column {
    display: flex;
    flex-direction: column;
    gap: 12px;
    min-width: 0;
  }

  .pair {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    gap: 8px;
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
    color: var(--expense);
    font-variant-numeric: tabular-nums;
  }

  .amount:focus-within {
    border-color: var(--accent);
  }

  .pair.wide {
    grid-template-columns: minmax(0, 1.3fr) minmax(0, 1fr);
  }

  .fixed-currency {
    flex: none;
    font-size: 15px;
    font-weight: 600;
    color: var(--muted);
  }

  .currency {
    flex: none;
    width: 88px;
    height: 36px;
    background: var(--surface);
  }

  .under {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 8px;
    min-height: 20px;
  }

  .split-toggle {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 0;
    border: 0;
    background: none;
    color: var(--accent-ink);
    font: inherit;
    font-size: 13px;
    font-weight: 600;
    cursor: pointer;
  }

  .split-toggle[aria-expanded='true'] :global(svg) {
    transform: rotate(180deg);
  }

  .split {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 8px 12px;
    border: 1px solid var(--line);
    border-radius: 10px;
  }

  .split-head {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .split-head .segmented {
    flex: none;
  }

  .split-head .segmented button {
    height: 28px;
    white-space: nowrap;
  }

  .sum {
    margin-left: auto;
  }

  .split-grid {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 8px 16px;
  }

  .split-row {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }

  .person {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    font-size: 13px;
    font-weight: 600;
    overflow-wrap: anywhere;
  }

  .share {
    width: 84px;
    height: 32px;
    margin-left: auto;
    flex: none;
  }

  .small {
    font-size: 12px;
  }

  .field-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 8px;
  }

  .link {
    border: 0;
    background: transparent;
    padding: 0;
    color: var(--accent-ink);
    font-weight: 600;
    font-size: 12px;
    cursor: pointer;
    text-decoration: underline;
  }

  .cost-lines {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .cost-line {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 110px 32px;
    gap: 8px;
    align-items: center;
  }

  .line-category-cell {
    display: flex;
    gap: 6px;
    align-items: center;
    min-width: 0;
  }

  .line-category-cell .line-category {
    flex: 1 1 auto;
    min-width: 0;
  }

  .line-category-cell :global(.new-category) {
    flex: 1 1 auto;
  }

  .line-category-cell :global(.new-category .input) {
    flex: 1 1 auto;
    width: auto;
  }

  .cost-line input.num {
    padding: 0 8px;
    text-align: right;
  }

  .error {
    margin: 0;
  }

  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip: rect(0 0 0 0);
  }

  .foot {
    flex: none;
    display: flex;
    justify-content: flex-end;
    align-items: center;
    gap: 10px;
    padding: 10px 24px;
    border-top: 1px solid var(--line);
  }

  .key {
    font-weight: 500;
    opacity: 0.75;
  }

</style>
