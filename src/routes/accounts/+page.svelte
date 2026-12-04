<script lang="ts">
  import { closeOnBackdrop } from '$lib/backdrop';
  import { api, type Account, type AccountInput, type AccountType, type Currency } from '$lib/api';
  import { app, refresh, toastDeleted } from '$lib/app.svelte';
  import { tick } from 'svelte';
  import { goto } from '$app/navigation';
  import { page } from '$app/state';
  import { accountNumberText, currencyName, dateLabel, money, moneyShort, signedMoney, today } from '$lib/format';
  import { errorText, t } from '$lib/i18n/index.svelte';
  import { amountMask } from '$lib/mask';
  import { openingBalanceForType, openingBalanceText, parseOpeningBalance } from '$lib/openingBalance';
  import Icon from '$lib/components/Icon.svelte';
  import { toast } from '$lib/toast.svelte';
  import { ask } from '$lib/confirm.svelte';
  import { endImport, importSession } from '$lib/importSession.svelte';

  interface Editor {
    id: number | null;
    inUse: boolean;
    form: AccountInput;
    balanceText: string;
    unchangedBalance: number | null;
    savedNumber: string;
    numberText: string;
    fromImport: boolean;
    openingHint: boolean;
  }

  let accounts = $state<Account[]>([]);
  let currencies = $state<Currency[]>([]);
  let showArchived = $state(false);
  let editor = $state<Editor | null>(null);
  let editorRequest = 0;
  let error = $state('');
  let rateInputs = $state<Record<string, { rate: string; date: string }>>({});
  let linkedEdit: { id: number; openingDate: string | null } | null = linkFromUrl();

  const types: AccountType[] = ['current', 'credit_card', 'savings', 'cash', 'investment', 'loan'];
  const loansEnabled = $derived(app.settings.module_loans === '1');
  const isLoan = $derived(editor?.form.type === 'loan');
  const loanBalanceToSave = $derived(editor?.form.type === 'loan' && editor.form.loan_direction ? openingBalance(editor) : null);
  const availableTypes = $derived(types.filter((type) => type !== 'loan' || loansEnabled || editor?.form.type === 'loan'));

  $effect(() => {
    const month = app.month;
    void app.version;
    Promise.all([api.listAccounts(month), api.listCurrencies()]).then(([a, c]) => {
      accounts = a;
      currencies = c;
      rateInputs = Object.fromEntries(
        c.filter((x) => !x.is_base).map((x) => [x.code, savedRate(x)]),
      );
      openLinkedEdit();
    });
  });

  function linkFromUrl() {
    const id = Number(page.url.searchParams.get('edit'));
    const openingDate = page.url.searchParams.get('opening_date');
    return id > 0 ? { id, openingDate } : null;
  }

  async function openLinkedEdit() {
    const link = linkedEdit;
    const account = accounts.find((a) => a.id === link?.id);
    linkedEdit = null;
    if (!link || !account) return;
    await openEditor(account);
    if (editor?.id !== account.id) return;
    if (link.openingDate) {
      editor.form.opening_date = link.openingDate;
      editor.openingHint = true;
    }
    editor.fromImport = true;
  }

  function closeEditor() {
    const fromImport = editor?.fromImport;
    editor = null;
    if (fromImport) void goto('/import');
  }

  const visible = $derived(accounts.filter((a) => showArchived || !a.archived));
  const archivedCount = $derived(accounts.filter((a) => a.archived).length);
  const groups = $derived(
    types
      .map((type) => {
        const items = visible.filter((a) => a.type === type);
        return { type, items, total: items.reduce((sum, a) => sum + (a.archived ? 0 : (a.base_balance ?? 0)), 0) };
      })
      .filter((g) => g.items.length > 0),
  );
  const usedCurrencies = $derived(new Set(accounts.filter((a) => !a.archived).map((a) => a.currency)));
  let added = $state<string[]>([]);
  let currencySelect = $state<HTMLSelectElement>();
  const rateCurrencies = $derived(currencies.filter((c) => !c.is_base && (usedCurrencies.has(c.code) || added.includes(c.code) || !c.nbp)));
  const otherCurrencies = $derived(currencies.filter((c) => !c.is_base && !rateCurrencies.includes(c)));

  async function openEditor(account: Account | null) {
    const request = ++editorRequest;
    let savedNumber = '';
    if (account) {
      try {
        savedNumber = accountNumberText((await api.accountNumber(account.id)) ?? '');
      } catch (e) {
        toast.error(errorText(e));
        return;
      }
      if (request !== editorRequest) return;
    }
    error = '';
    editor = account
      ? {
          id: account.id,
          inUse: account.in_use,
          form: {
            name: account.name,
            type: account.type,
            loan_direction: account.loan_direction,
            counterparty: account.counterparty,
            due_date: account.due_date,
            currency: account.currency,
            opening_balance: account.opening_balance,
            opening_date: account.opening_date,
            notes: account.notes,
          },
          balanceText: openingBalanceText(account.opening_balance, account.type),
          unchangedBalance: account.opening_balance,
          savedNumber,
          numberText: savedNumber,
          fromImport: false,
          openingHint: false,
        }
      : {
          id: null,
          inUse: false,
          form: { name: '', type: 'current', loan_direction: null, counterparty: null, due_date: null, currency: app.baseCurrency, opening_balance: 0, opening_date: today(), notes: '' },
          balanceText: '',
          unchangedBalance: null,
          savedNumber,
          numberText: '',
          fromImport: false,
          openingHint: false,
        };
  }

  function openingBalance({ form, balanceText, unchangedBalance }: Editor): number | null {
    return unchangedBalance ?? parseOpeningBalance(balanceText, form.type, form.loan_direction);
  }

  function changeType(type: AccountType) {
    if (!editor) return;
    const next = openingBalanceForType(openingBalance(editor), editor.balanceText, editor.form.loan_direction, editor.form.type, type);
    editor.form.type = type;
    editor.form.loan_direction = next.direction;
    editor.balanceText = next.text;
    editor.unchangedBalance = null;
  }

  function markBalanceChanged() {
    if (editor) editor.unchangedBalance = null;
  }

  async function saveAccount() {
    if (!editor) return;
    const balance = openingBalance(editor);
    if (balance === null) {
      error = t('error.invalid_opening_balance');
      return;
    }
    const form: AccountInput = { ...editor.form };
    if (editor.numberText !== editor.savedNumber) form.number = editor.numberText;
    form.opening_balance = balance;
    if (form.type !== 'loan') {
      form.loan_direction = null;
      form.counterparty = null;
      form.due_date = null;
    }
    try {
      if (editor.id === null) await api.createAccount(form);
      else await api.updateAccount(editor.id, form);
      closeEditor();
      toast.success(t('accounts.saved'));
      refresh();
    } catch (e) {
      error = errorText(e);
    }
  }

  async function toggleArchive(account: Account) {
    const archive = !account.archived;
    const amount = money(account.type === 'loan' ? Math.abs(account.current_balance) : account.current_balance, account.currency);
    if (archive && account.current_balance !== 0 && !(await ask({ title: t('confirm.archive_account_title'), message: t('confirm.archive_account_message', { amount }), names: { name: account.name }, confirmLabel: t('common.archive') }))) return;
    try {
      await api.setAccountArchived(account.id, archive);
      toast.success(t(archive ? 'accounts.archived_done' : 'accounts.restored_done', { name: account.name }));
      refresh();
    } catch (e) {
      toast.error(errorText(e));
    }
  }

  async function deleteAccount(account: Account) {
    const open = importSession.review;
    const endsImport = open !== null && (!open.nothingToSave || open.saving);
    const message = endsImport ? t('confirm.delete_account_ends_import') : undefined;
    if (!(await ask({ title: t('confirm.delete_account_title'), message, names: { name: account.name }, confirmLabel: t('common.delete'), danger: true }))) return;
    try {
      const token = await api.deleteAccount(account.id);
      endImport();
      toastDeleted(t('accounts.deleted_done', { name: account.name }), token);
      refresh();
    } catch (e) {
      toast.error(errorText(e));
    }
  }

  async function saveRate(code: string) {
    const input = rateInputs[code];
    const rate = Number(input.rate.replace(',', '.'));
    try {
      await api.setRate(code, input.date, rate);
      refresh();
    } catch (e) {
      toast.error(errorText(e));
    }
  }

  let fetching = $state(false);

  async function fetchNbp() {
    fetching = true;
    try {
      const date = await api.fetchNbpRates();
      toast.success(t('accounts.nbp_done', { date }));
      refresh();
    } catch (e) {
      toast.error(errorText(e));
    } finally {
      fetching = false;
    }
  }

  function savedRate(currency: Currency) {
    return { rate: currency.rate ? String(currency.rate).replace('.', ',') : '', date: today() };
  }

  async function hideCurrency(currency: Currency) {
    added = added.filter((code) => code !== currency.code);
    rateInputs[currency.code] = savedRate(currency);
    await tick();
    currencySelect?.focus();
  }

  function addCurrency(code: string) {
    if (code) added = [...added, code];
  }

  let customOpen = $state(false);
  let customCode = $state('');
  let customName = $state('');
  let customCodeField: HTMLInputElement | undefined = $state();
  let ratesHeading: HTMLHeadingElement | undefined = $state();

  async function openCustom() {
    customOpen = true;
    await tick();
    customCodeField?.focus();
  }

  async function closeCustomOnEscape(event: KeyboardEvent) {
    if (event.key !== 'Escape') return;
    event.preventDefault();
    customOpen = false;
    await tick();
    document.querySelector<HTMLButtonElement>('.add-custom')?.focus();
  }

  async function addCustomCurrency() {
    try {
      const code = await api.addCurrency(customCode, customName);
      added = [...added, code];
      customCode = '';
      customName = '';
      customOpen = false;
      toast.success(t('accounts.custom_added', { code }));
      refresh();
      await waitForRateInput(code);
    } catch (e) {
      toast.error(errorText(e));
    }
  }

  async function waitForRateInput(code: string) {
    for (let attempt = 0; attempt < 20; attempt++) {
      await tick();
      const input = document.querySelector<HTMLInputElement>(`[data-rate-for="${code}"]`);
      if (input) return input.focus();
      await new Promise((resolve) => setTimeout(resolve, 25));
    }
  }

  async function deleteCurrency(code: string) {
    const confirmed = await ask({
      title: t('confirm.delete_currency_title'),
      message: t('confirm.delete_currency_message'),
      names: { code },
      confirmLabel: t('common.delete'),
      danger: true,
    });
    if (!confirmed) return;
    try {
      await api.deleteCurrency(code);
      added = added.filter((c) => c !== code);
      toast.success(t('accounts.currency_deleted', { code }));
      refresh();
      ratesHeading?.focus();
    } catch (e) {
      toast.error(errorText(e));
    }
  }
</script>

<div class="page">
  <div class="page-head">
    <h1>{t('accounts.title')}</h1>
    <div class="tools">
      {#if archivedCount > 0}
        <button class="btn" type="button" onclick={() => (showArchived = !showArchived)}>
          {showArchived ? t('accounts.hide_archived') : t('accounts.show_archived', { count: archivedCount })}
        </button>
      {/if}
      <button class="btn primary" type="button" onclick={() => openEditor(null)}><Icon name="plus" size={18} stroke={2} />{t('accounts.new')}</button>
    </div>
  </div>

  <div class="layout">
    <div class="groups">
      {#if accounts.length === 0}
        <div class="card empty">{t('accounts.empty')}</div>
      {/if}
      {#each groups as group (group.type)}
        <section class="group">
          <div class="group-head">
            <h2 class="muted">{t(`accounts.group.${group.type}`)}</h2>
            <span class="num strong">{moneyShort(group.total, app.baseCurrency)}</span>
          </div>
          <div class="cards">
            {#each group.items as account (account.id)}
              <div class="card account" class:archived={account.archived}>
                <div class="top">
                  <strong>{account.name}</strong>
                  <span class="badge">{account.currency}</span>
                </div>
                {#if account.type === 'loan'}
                  <span class="muted small">{t(`accounts.loan.${account.loan_direction}`)}{account.counterparty ? ` · ${account.counterparty}` : ''}</span>
                {/if}
                <span class="balance num">{money(account.type === 'loan' ? Math.abs(account.balance) : account.balance, account.currency)}</span>
                <span class="muted small num">
                  {#if account.currency !== app.baseCurrency}
                    {account.base_balance !== null ? `≈ ${moneyShort(account.base_balance, app.baseCurrency)} · ` : `${t('accounts.no_rate')} · `}
                  {/if}
                  {t('accounts.month_change', { amount: signedMoney(account.month_change, account.currency) })}
                </span>
                <div class="actions">
                  <button class="btn ghost small-btn" type="button" onclick={() => openEditor(account)}><Icon name="edit" size={16} />{t('common.edit')}</button>
                  {#if account.archived || account.in_use}
                    <button class="btn ghost small-btn" type="button" onclick={() => toggleArchive(account)}><Icon name="archive" size={16} />{account.archived ? t('common.restore') : t('common.archive')}</button>
                  {/if}
                  {#if !account.in_use}
                    <button class="btn ghost small-btn" type="button" onclick={() => deleteAccount(account)}><Icon name="trash" size={16} />{t('common.delete')}</button>
                  {/if}
                </div>
              </div>
            {/each}
          </div>
        </section>
      {/each}
    </div>

    <aside class="card rates">
      <div class="rates-head">
        <h2 tabindex="-1" bind:this={ratesHeading}>{t('accounts.rates')}</h2>
        <button class="btn small-btn" type="button" onclick={fetchNbp} disabled={fetching}><Icon name="refresh" size={14} stroke={2} />{t('accounts.nbp')}</button>
      </div>
      <span class="muted small">{t('accounts.base', { code: app.baseCurrency })}</span>
      {#each rateCurrencies as currency (currency.code)}
        {#if rateInputs[currency.code]}
          <div class="rate-row">
            <strong>{currency.code}</strong>
            <input class="input num" data-rate-for={currency.code} aria-label={t('accounts.rate_for', { code: currency.code, base: app.baseCurrency })} bind:value={rateInputs[currency.code].rate} use:amountMask={{ decimals: 6 }} inputmode="decimal" />
            <input class="input" type="date" aria-label={t('accounts.rate_date', { code: currency.code })} bind:value={rateInputs[currency.code].date} />
            <button class="btn small-btn" type="button" onclick={() => saveRate(currency.code)}>{t('common.save')}</button>
            {#if !currency.nbp && !currency.in_use}
              <button class="btn icon ghost remove-currency" type="button" aria-label={t('accounts.delete_currency', { code: currency.code })} title={t('accounts.delete_currency', { code: currency.code })} onclick={() => deleteCurrency(currency.code)}><Icon name="trash" size={16} /></button>
            {:else if currency.nbp && !usedCurrencies.has(currency.code)}
              <button class="btn icon ghost remove-currency" type="button" aria-label={t('accounts.hide_currency', { code: currency.code })} title={t('accounts.hide_currency', { code: currency.code })} onclick={() => hideCurrency(currency)}><Icon name="trash" size={16} /></button>
            {/if}
          </div>
          {#if !currency.nbp}<span class="custom tiny">{currency.name} · {t('accounts.custom_marker')}</span>{/if}
          {#if currency.rate_date}<span class="muted tiny num">{currency.rate_date}: {currency.rate}</span>{/if}
        {/if}
      {/each}
      {#if otherCurrencies.length > 0}
        <select class="input" bind:this={currencySelect} aria-label={t('accounts.currency')} onchange={(e) => addCurrency(e.currentTarget.value)}>
          <option value="">+ {t('accounts.currency')}</option>
          {#each otherCurrencies as currency (currency.code)}<option value={currency.code}>{currency.code} · {currencyName(currency)}</option>{/each}
        </select>
      {/if}
      {#if customOpen}
        <form class="custom-form" aria-label={t('accounts.add_custom')} onsubmit={(e) => { e.preventDefault(); addCustomCurrency(); }}>
          <input class="input code-input" bind:this={customCodeField} bind:value={customCode} aria-label={t('accounts.custom_code')} placeholder="ABC" maxlength="3" autocomplete="off" oninput={() => (customCode = customCode.toUpperCase())} onkeydown={closeCustomOnEscape} />
          <input class="input" bind:value={customName} aria-label={t('accounts.custom_name')} placeholder={t('accounts.custom_name')} maxlength="40" autocomplete="off" onkeydown={closeCustomOnEscape} />
          <div class="custom-actions">
            <button class="btn small-btn primary" type="submit">{t('common.add')}</button>
            <button class="btn small-btn" type="button" onclick={() => (customOpen = false)}>{t('common.cancel')}</button>
          </div>
        </form>
      {:else}
        <button class="btn ghost small-btn add-custom" type="button" onclick={openCustom}><Icon name="plus" size={14} stroke={2} />{t('accounts.add_custom')}</button>
      {/if}
      <p class="note">{t('accounts.rates_note')}</p>
    </aside>
  </div>
</div>

{#if editor}
  <div class="scrim" role="presentation" {...closeOnBackdrop(closeEditor)}>
    <form class="dialog" aria-label={editor.id === null ? t('accounts.new') : t('accounts.edit')} onsubmit={(e) => { e.preventDefault(); saveAccount(); }}>
      <h2>{editor.id === null ? t('accounts.new') : t('accounts.edit')}</h2>
      <label class="field">{t('accounts.name')}<input class="input" bind:value={editor.form.name} required /></label>
      <div class="two">
        <label class="field">{t('accounts.type')}
          <select class="input" bind:value={() => editor?.form.type ?? 'current', changeType}>
            {#each availableTypes as type (type)}<option value={type}>{t(`accounts.type.${type}`)}</option>{/each}
          </select>
        </label>
        <label class="field">{t('accounts.currency')}
          <select class="input" bind:value={editor.form.currency} disabled={editor.inUse} aria-describedby={editor.inUse ? 'currency-locked' : undefined}>
            {#each currencies as currency (currency.code)}<option value={currency.code} title={currencyName(currency)}>{currency.code}</option>{/each}
          </select>
        </label>
      </div>
      {#if editor.inUse}<p class="muted small locked-note" id="currency-locked">{t('accounts.currency_locked')}</p>{/if}
      {#if editor.form.type === 'loan'}
        <label class="field">{t('accounts.loan_direction')}
          <select class="input" bind:value={editor.form.loan_direction} onchange={markBalanceChanged}>
            <option value="lent">{t('accounts.loan.lent')}</option>
            <option value="borrowed">{t('accounts.loan.borrowed')}</option>
          </select>
        </label>
        <div class="two">
          <label class="field">{t('accounts.counterparty')}<input class="input" bind:value={editor.form.counterparty} /></label>
          <label class="field">{t('accounts.due_date')}<input class="input" type="date" bind:value={editor.form.due_date} /></label>
        </div>
      {/if}
      <div class="two">
        <label class="field">{t('accounts.opening_balance')}<input class="input num" bind:value={editor.balanceText} oninput={markBalanceChanged} use:amountMask={{ signed: !isLoan }} inputmode="decimal" aria-describedby={[editor.openingHint ? 'opening-hint' : '', loanBalanceToSave ? 'balance-to-save' : ''].join(' ').trim() || undefined} /></label>
        <label class="field">{t('accounts.opening_date')}<input class="input" type="date" bind:value={editor.form.opening_date} /></label>
      </div>
      {#if editor.openingHint}<p class="muted small locked-note" id="opening-hint">{t('accounts.opening_balance_hint', { date: editor.form.opening_date ? dateLabel(editor.form.opening_date) : '' })}</p>{/if}
      {#if loanBalanceToSave}<p class="muted small locked-note num" id="balance-to-save">{t('accounts.balance_to_save', { amount: money(loanBalanceToSave, editor.form.currency) })}</p>{/if}
      <div class="two number-and-notes">
        <label class="field">{t('accounts.number')}<input class="input num" bind:value={editor.numberText} autocomplete="off" spellcheck="false" /></label>
        <label class="field">{t('accounts.notes')}<input class="input" bind:value={editor.form.notes} /></label>
      </div>
      {#if error}<p class="error" role="alert">{error}</p>{/if}
      <div class="dialog-actions" data-dialog-footer>
        <button class="btn" type="button" onclick={closeEditor}>{t('common.cancel')}</button>
        <button class="btn primary" type="submit">{t('common.save')}</button>
      </div>
    </form>
  </div>
{/if}

<style>
  .tools {
    display: flex;
    gap: 12px;
  }

  .layout {
    display: flex;
    gap: 24px;
    align-items: flex-start;
    flex-wrap: wrap;
  }

  .groups {
    flex: 999 1 520px;
    display: flex;
    flex-direction: column;
    gap: 20px;
  }

  .group {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .group-head {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
  }

  .group-head h2 {
    font-size: 15px;
  }

  .cards {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 12px;
  }

  .account {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .account.archived {
    opacity: 0.6;
  }

  .top {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 8px;
  }

  .badge {
    font-size: 11px;
    font-weight: 700;
    padding: 3px 8px;
    border-radius: 999px;
    background: var(--surface-2);
    color: var(--muted);
  }

  .balance {
    font-size: 22px;
    font-weight: 700;
  }

  .small {
    font-size: 12px;
  }

  .tiny {
    font-size: 11px;
    margin-top: -6px;
  }

  .strong {
    font-weight: 600;
  }

  .actions {
    display: flex;
    gap: 4px;
    margin-left: -12px;
  }

  .small-btn {
    height: 34px;
    font-size: 12px;
    padding: 0 12px;
  }

  .rates {
    flex: 1 1 320px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .rates-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }

  .rate-row {
    display: grid;
    grid-template-columns: 40px minmax(0, 1fr) auto;
    gap: 8px;
    align-items: center;
  }

  .rate-row input[type='date'] {
    grid-column: 2;
    grid-row: 2;
  }

  .remove-currency {
    grid-column: 3;
    grid-row: 2;
    justify-self: end;
  }

  .custom {
    color: var(--warn-fg);
    margin-top: -6px;
  }

  .custom-form {
    display: grid;
    grid-template-columns: 64px minmax(0, 1fr);
    gap: 8px;
  }

  .custom-actions {
    grid-column: 1 / -1;
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
  }

  .code-input {
    text-transform: uppercase;
  }

  .add-custom {
    align-self: flex-start;
  }

  .note {
    margin: 0;
    padding: 12px;
    border-radius: var(--radius-s);
    background: var(--surface-2);
    font-size: 12px;
    line-height: 1.5;
    color: var(--muted);
  }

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
    padding: 12px;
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
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .dialog p {
    margin: 0;
  }

  .dialog .locked-note {
    margin-top: -8px;
  }

  .dialog h2 {
    font-size: 20px;
  }

  .two {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 12px;
  }

  .number-and-notes {
    grid-template-columns: minmax(0, 3fr) minmax(0, 2fr);
  }

  .dialog-actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
</style>
