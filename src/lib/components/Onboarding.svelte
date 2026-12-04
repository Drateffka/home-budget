<script lang="ts">
  import { goto } from '$app/navigation';
  import { tick } from 'svelte';
  import { api, type AccountInput, type AccountType, type Category, type Currency } from '$lib/api';
  import { app, finishOnboarding } from '$lib/app.svelte';
  import { currencyName, today } from '$lib/format';
  import { errorText, t } from '$lib/i18n/index.svelte';
  import { amountMask } from '$lib/mask';
  import { parseOpeningBalance } from '$lib/openingBalance';
  import Icon from './Icon.svelte';

  interface Draft {
    key: number;
    name: string;
    type: AccountType;
    currency: string;
    balanceText: string;
    opening_date: string;
  }

  const TOTAL = 4;
  const types: AccountType[] = ['current', 'credit_card', 'savings', 'cash', 'investment'];
  const suggestions: AccountType[] = ['current', 'cash', 'savings'];
  const categoryKinds = ['expense', 'income'] as const;

  let step = $state(2);
  let currencies = $state<Currency[]>([]);
  const popular = ['PLN', 'EUR', 'USD', 'GBP', 'CHF'];
  const popularCurrencies = $derived(currencies.filter((c) => popular.includes(c.code)));
  const otherCurrencies = $derived(currencies.filter((c) => !popular.includes(c.code)));
  let base = $state(app.baseCurrency);
  let nextKey = 1;
  let drafts = $state<Draft[]>([emptyDraft()]);
  let categories = $state<Category[]>([]);
  let newCategory = $state({ kind: 'expense' as 'expense' | 'income', name: '' });
  let error = $state('');
  let busy = $state(false);
  let body = $state<HTMLElement | null>(null);

  const titles: Record<number, string> = {
    2: 'onboarding.currency_title',
    3: 'onboarding.accounts_title',
    4: 'onboarding.categories_title',
  };
  const expenses = $derived(categories.filter((c) => c.kind === 'expense' && c.scope === 'general' && !c.archived));
  const incomes = $derived(categories.filter((c) => c.kind === 'income' && !c.archived));

  api.listCurrencies().then(async (list) => {
    currencies = list;
    await tick();
    body?.querySelector<HTMLElement>('input[type="radio"]:checked')?.focus();
  });
  loadCategories();

  function emptyDraft(): Draft {
    return { key: nextKey++, name: '', type: 'current', currency: app.baseCurrency, balanceText: '', opening_date: today() };
  }

  async function loadCategories() {
    categories = await api.listCategories();
  }

  async function show(next: number) {
    error = '';
    step = next;
    await tick();
    body?.scrollTo({ top: 0 });
    body?.querySelector<HTMLElement>('input:not([type="radio"]), input[type="radio"]:checked, select')?.focus();
  }

  function isBlank(draft: Draft) {
    return draft.name.trim() === '' && draft.balanceText.trim() === '';
  }

  function accountInputs(): AccountInput[] {
    const filled = drafts
      .filter((d) => !isBlank(d))
      .map((d) => {
        const openingBalance = parseOpeningBalance(d.balanceText, d.type, null);
        if (openingBalance === null) throw 'invalid_opening_balance';
        return { ...d, openingBalance };
      });
    if (filled.some((d) => d.name.trim() === '')) throw 'name_required';
    if (filled.length === 0) throw 'account_required_onboarding';
    const names = filled.map((d) => d.name.trim().toLowerCase());
    if (new Set(names).size !== names.length) throw 'account_name_taken';
    return filled.map((d) => ({
      name: d.name.trim(),
      type: d.type,
      loan_direction: null,
      counterparty: null,
      due_date: null,
      currency: d.currency,
      opening_balance: d.openingBalance,
      opening_date: d.opening_date || today(),
      notes: '',
    }));
  }

  async function next() {
    if (busy) return;
    busy = true;
    try {
      if (step === 2) {
        if (base !== app.baseCurrency) {
          await api.setBaseCurrency(base);
          const previous = app.baseCurrency;
          app.baseCurrency = base;
          drafts = drafts.map((d) => (d.currency === previous ? { ...d, currency: base } : d));
        }
        await show(3);
      } else if (step === 3) {
        accountInputs();
        await show(4);
      } else {
        await finish('/');
      }
    } catch (e) {
      error = errorText(e);
    } finally {
      busy = false;
    }
  }

  async function finish(target: string) {
    let accounts: AccountInput[];
    try {
      accounts = accountInputs();
    } catch (e) {
      if (step !== 3) await show(3);
      throw e;
    }
    await finishOnboarding(accounts);
    goto(target);
  }

  async function skip() {
    if (busy) return;
    busy = true;
    try {
      if (step === 3) {
        await finishOnboarding([]);
        goto('/accounts');
      } else {
        await finish('/accounts');
      }
    } catch (e) {
      error = errorText(e);
    } finally {
      busy = false;
    }
  }

  async function back() {
    if (step > 2) await show(step - 1);
  }

  async function suggest(type: AccountType) {
    const name = t(`onboarding.suggest.${type}`);
    const target = drafts.findIndex((d) => d.name.trim() === '');
    if (target >= 0) {
      drafts[target].name = name;
      drafts[target].type = type;
    } else {
      drafts = [...drafts, { ...emptyDraft(), name, type }];
    }
    error = '';
    await tick();
    const index = target >= 0 ? target : drafts.length - 1;
    body?.querySelectorAll<HTMLInputElement>('.balance-input')[index]?.focus();
  }

  async function addDraft() {
    drafts = [...drafts, emptyDraft()];
    await tick();
    const inputs = body?.querySelectorAll<HTMLInputElement>('.name-input');
    inputs?.[inputs.length - 1]?.focus();
  }

  function removeDraft(key: number) {
    drafts = drafts.filter((d) => d.key !== key);
  }

  async function removeCategory(category: Category) {
    error = '';
    try {
      await api.deleteCategory(category.id);
      await loadCategories();
    } catch (e) {
      error = errorText(e);
    }
  }

  async function addCategory() {
    const name = newCategory.name.trim();
    if (!name) {
      error = t('error.name_required');
      return;
    }
    error = '';
    try {
      await api.createCategory(newCategory.kind, name, null);
      newCategory.name = '';
      await loadCategories();
    } catch (e) {
      error = errorText(e);
    }
  }
</script>

<div class="center">
  <form class="wizard card" aria-labelledby="onboarding-title" onsubmit={(e) => { e.preventDefault(); next(); }}>
    <header>
      <p class="steps muted">
        <span class="dots" aria-hidden="true">
          {#each Array.from({ length: TOTAL }, (_, i) => i + 1) as n (n)}<span class="dot" class:done={n <= step}></span>{/each}
        </span>
        {t('onboarding.step', { current: step, total: TOTAL })}
      </p>
      <h1 id="onboarding-title">{t(titles[step])}</h1>
    </header>

    <div class="body" bind:this={body}>
      {#if step === 2}
        <p class="muted">{t('onboarding.currency_hint')}</p>
        <div class="currencies" role="radiogroup" aria-label={t('onboarding.currency_title')}>
          {#each popularCurrencies as currency (currency.code)}
            <label class="currency" class:checked={base === currency.code}>
              <input type="radio" name="base-currency" value={currency.code} bind:group={base} />
              <strong>{currency.code}</strong>
              <span class="muted">{currencyName(currency)}</span>
            </label>
          {/each}
        </div>
        {#if otherCurrencies.length > 0}
          <label class="field other-base">{t('onboarding.other_currency')}
            <select class="input" value={popular.includes(base) ? '' : base} onchange={(e) => e.currentTarget.value && (base = e.currentTarget.value)}>
              <option value="">–</option>
              {#each otherCurrencies as currency (currency.code)}<option value={currency.code}>{currency.code} · {currencyName(currency)}</option>{/each}
            </select>
          </label>
        {/if}
        <p class="note" class:warn={base !== 'PLN'}><Icon name="info" size={16} />{t('onboarding.currency_nbp')}</p>
      {:else if step === 3}
        <p class="muted">{t('onboarding.accounts_hint')}</p>
        <div class="chips" role="group" aria-label={t('onboarding.suggestions')}>
          {#each suggestions as type (type)}
            <button class="chip" type="button" onclick={() => suggest(type)}><Icon name="plus" size={14} stroke={2} />{t(`onboarding.suggest.${type}`)}</button>
          {/each}
        </div>
        {#each drafts as draft, index (draft.key)}
          <fieldset class="account" aria-label={t('onboarding.account_n', { n: index + 1 })}>
            <legend class="label-caps">{t('onboarding.account_n', { n: index + 1 })}</legend>
            <div class="row">
              <label class="field grow">{t('accounts.name')}<input class="input name-input" bind:value={draft.name} oninput={() => (error = '')} maxlength="60" /></label>
              <label class="field">{t('accounts.type')}
                <select class="input" bind:value={draft.type}>
                  {#each types as type (type)}<option value={type}>{t(`accounts.type.${type}`)}</option>{/each}
                </select>
              </label>
            </div>
            <div class="row">
              <label class="field small">{t('accounts.currency')}
                <select class="input" bind:value={draft.currency}>
                  {#each currencies as currency (currency.code)}<option value={currency.code}>{currency.code}</option>{/each}
                </select>
              </label>
              <label class="field grow">{t('accounts.opening_balance')}<input class="input num balance-input" bind:value={draft.balanceText} oninput={() => (error = '')} use:amountMask={{ signed: true }} inputmode="decimal" /></label>
              <label class="field">{t('accounts.opening_date')}<input class="input" type="date" bind:value={draft.opening_date} /></label>
              {#if drafts.length > 1}
                <button class="btn icon ghost remove" type="button" aria-label={t('onboarding.remove_account', { n: index + 1 })} onclick={() => removeDraft(draft.key)}><Icon name="trash" size={16} /></button>
              {/if}
            </div>
          </fieldset>
        {/each}
        <button class="btn ghost add" type="button" onclick={addDraft}><Icon name="plus" size={16} stroke={2} />{t('onboarding.add_account')}</button>
      {:else}
        <p class="muted">{t('onboarding.categories_hint')}</p>
        {#each [{ key: 'expense_categories', items: expenses }, { key: 'income_categories', items: incomes }] as group (group.key)}
          <section class="cat-group" aria-label={t(`onboarding.${group.key}`)}>
            <h2 class="label-caps">{t(`onboarding.${group.key}`)}</h2>
            <ul class="chips">
              {#each group.items as category (category.id)}
                <li class="tag">
                  <span>{category.name}</span>
                  <button type="button" aria-label={t('onboarding.remove_category', { name: category.name })} onclick={() => removeCategory(category)}><Icon name="close" size={14} stroke={2.5} /></button>
                </li>
              {/each}
            </ul>
          </section>
        {/each}
        <div class="row add-category">
          <div class="segmented" role="radiogroup" aria-label={t('onboarding.category_kind')}>
            {#each categoryKinds as kind (kind)}
              <button type="button" role="radio" aria-checked={newCategory.kind === kind} onclick={() => (newCategory.kind = kind)}>{t(`onboarding.kind.${kind}`)}</button>
            {/each}
          </div>
          <input
            class="input grow"
            aria-label={t('onboarding.new_category')}
            placeholder={t('onboarding.new_category')}
            bind:value={newCategory.name}
            maxlength="60"
            onkeydown={(e) => { if (e.key === 'Enter') { e.preventDefault(); addCategory(); } }}
          />
          <button class="btn" type="button" onclick={addCategory}><Icon name="plus" size={16} stroke={2} />{t('common.add')}</button>
        </div>
      {/if}
    </div>

    {#if error}<p class="error" role="alert">{error}</p>{/if}

    <footer>
      {#if step > 2}<button class="btn" type="button" onclick={back} disabled={busy}><Icon name="left" size={16} stroke={2} />{t('onboarding.back')}</button>{/if}
      {#if step >= 3}<button class="btn ghost" type="button" onclick={skip} disabled={busy}>{t('onboarding.skip')}</button>{/if}
      <span class="spacer"></span>
      <button class="btn primary" type="submit" disabled={busy}>{step === TOTAL ? t('onboarding.finish') : t('onboarding.next')}{#if step < TOTAL}<Icon name="right" size={16} stroke={2} />{/if}</button>
    </footer>
  </form>
</div>

<style>
  .center {
    height: 100vh;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 24px;
  }

  .wizard {
    width: 600px;
    max-width: 100%;
    max-height: 100%;
    padding: 28px 32px 24px;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  header {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  h1 {
    margin: 0;
    font-size: 24px;
  }

  .steps {
    margin: 0;
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: 13px;
    font-weight: 600;
  }

  .dots {
    display: flex;
    gap: 6px;
  }

  .dot {
    width: 22px;
    height: 6px;
    border-radius: 999px;
    background: var(--surface-2);
  }

  .dot.done {
    background: var(--accent);
  }

  .body {
    flex: 1 1 auto;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 2px;
    margin: -2px;
  }

  .body p {
    margin: 0;
  }

  .currencies {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(160px, 1fr));
    gap: 8px;
  }

  .currency {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 12px;
    border: 1px solid var(--line);
    border-radius: var(--radius-s);
    cursor: pointer;
  }

  .other-base {
    max-width: 320px;
  }

  .currency.checked {
    border-color: var(--accent);
    background: var(--accent-soft);
  }

  .currency input {
    accent-color: var(--accent);
    margin: 0;
  }

  .currency:focus-within {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }

  .note {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 13px;
    color: var(--muted);
  }

  .note.warn {
    color: var(--expense);
  }

  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .chip {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }

  .account {
    margin: 0;
    padding: 10px 14px 14px;
    border: 1px solid var(--line);
    border-radius: var(--radius-s);
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .account legend {
    padding: 0 6px;
  }

  .row {
    display: flex;
    gap: 10px;
    align-items: flex-end;
  }

  .row .field {
    min-width: 0;
  }

  .grow {
    flex: 1 1 0;
  }

  .field.small {
    width: 92px;
  }

  .remove {
    flex: none;
  }

  .add {
    align-self: flex-start;
  }

  .cat-group {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .cat-group h2 {
    margin: 0;
  }

  .tag {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    height: 32px;
    padding: 0 4px 0 12px;
    border-radius: 999px;
    border: 1px solid var(--line);
    background: var(--surface);
    font-size: 13px;
  }

  .tag button {
    width: 24px;
    height: 24px;
    border: 0;
    border-radius: 50%;
    background: transparent;
    color: var(--muted);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
  }

  .tag button:hover,
  .tag button:focus-visible {
    background: var(--surface-2);
    color: var(--expense);
    outline: none;
  }

  .add-category {
    align-items: center;
  }

  .error {
    margin: 0;
  }

  footer {
    display: flex;
    align-items: center;
    gap: 8px;
    padding-top: 4px;
  }

  .spacer {
    flex: 1;
  }
</style>
