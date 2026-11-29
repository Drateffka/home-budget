<script lang="ts">
  import { api, type Account, type BudgetRow, type Kind, type PendingOccurrence, type Transaction } from '$lib/api';
  import { app, matchesProperty, openQuickAdd, propertyFilter, refresh } from '$lib/app.svelte';
  import { billNames, dayLabel, money, monthLabel, moneyShort, signedMoney, today } from '$lib/format';
  import { errorText, t } from '$lib/i18n/index.svelte';
  import Icon from '$lib/components/Icon.svelte';
  import PropertyFilter from '$lib/components/PropertyFilter.svelte';
  import { toast } from '$lib/toast.svelte';

  let transactions = $state<Transaction[]>([]);
  let budget = $state<BudgetRow[]>([]);
  let accounts = $state<Account[]>([]);
  let filter = $state<Kind | 'all'>('all');
  let search = $state('');
  let scope = $state<'month' | 'all'>('month');
  let results = $state<Transaction[]>([]);
  let resultsQuery = $state('');
  const searchLimit = 200;
  let pending = $state<PendingOccurrence[]>([]);
  let pendingError = $state('');
  let pendingLoadError = $state('');
  const assetId = $derived(propertyFilter());
  const propertiesOn = $derived(app.settings.module_properties === '1');

  $effect(() => {
    void app.version;
    api.pendingRecurring(today()).then(
      (p) => {
        pending = p;
        pendingLoadError = '';
      },
      (e) => {
        pending = [];
        pendingLoadError = errorText(e);
      },
    );
  });

  let busy = $state<string[]>([]);

  function pendingKey(item: PendingOccurrence) {
    return `${item.rule_id}-${item.date}`;
  }

  async function handlePending(item: PendingOccurrence, action: (ruleId: number, date: string) => Promise<unknown>) {
    const key = pendingKey(item);
    if (busy.includes(key)) return;
    busy = [...busy, key];
    pendingError = '';
    try {
      await action(item.rule_id, item.date);
      refresh();
    } catch (e) {
      pendingError = errorText(e);
    } finally {
      busy = busy.filter((k) => k !== key);
    }
  }

  let loadedMonth = '';
  let returning = false;

  $effect(() => {
    const month = app.month;
    const asset = assetId;
    void app.version;
    if (returning && month === loadedMonth) {
      returning = false;
      return;
    }
    returning = false;
    let current = true;
    Promise.all([api.listTransactions(month, asset), api.budget(month), api.listAccounts(month)])
      .then(([tx, b, a]) => {
        if (!current) return;
        loadedMonth = month;
        transactions = tx;
        budget = b;
        accounts = a;
      })
      .catch((e) => {
        if (!current) return;
        toast.error(errorText(e));
        if (loadedMonth && loadedMonth !== month) {
          returning = true;
          app.month = loadedMonth;
        }
      });
    return () => {
      current = false;
    };
  });

  const query = $derived(search.trim());

  $effect(() => {
    if (scope !== 'all') return;
    const text = query;
    const asset = assetId;
    void app.version;
    if (!text) {
      results = [];
      resultsQuery = '';
      return;
    }
    let cancelled = false;
    const timer = setTimeout(() => {
      api.searchTransactions(text, searchLimit, asset).then(
        (found) => {
          if (cancelled) return;
          results = found;
          resultsQuery = text;
        },
        (e) => {
          if (cancelled) return;
          resultsQuery = text;
          toast.error(errorText(e));
        },
      );
    }, 200);
    return () => {
      cancelled = true;
      clearTimeout(timer);
    };
  });

  const source = $derived(scope === 'all' ? (resultsQuery === query ? results : []) : transactions);
  const searchPending = $derived(scope === 'all' && query !== '' && resultsQuery !== query);

  function categoryLabel(tx: Transaction): string {
    if (tx.kind === 'transfer') return t('kind.transfer');
    if (tx.sale_asset_id !== null) return t('month.sale');
    if (tx.lines.length > 1) return t('tx.split', { count: tx.lines.length });
    return tx.lines[0]?.category_name ?? '';
  }

  function assetLabel(tx: Transaction): string {
    if (app.settings.module_properties !== '1' || tx.kind === 'transfer') return '';
    return [...new Set(tx.lines.map((l) => l.asset_name).filter((name) => !!name))].join(', ');
  }

  function accountLabel(tx: Transaction): string {
    return tx.kind === 'transfer' ? `${tx.account_name} → ${tx.to_account_name}` : tx.account_name;
  }

  function propertyLines(tx: Transaction) {
    return tx.lines.filter((l) => matchesProperty(assetId, l.asset_id));
  }

  function isPart(tx: Transaction): boolean {
    return assetId !== null && tx.kind !== 'transfer' && propertyLines(tx).length < tx.lines.length;
  }

  function shownAmount(tx: Transaction): number {
    return isPart(tx) ? propertyLines(tx).reduce((sum, l) => sum + l.amount, 0) : tx.amount;
  }

  function shownBase(tx: Transaction): number {
    return isPart(tx) ? propertyLines(tx).reduce((sum, l) => sum + (l.base_amount ?? 0), 0) : tx.base_amount;
  }

  function amountLabel(tx: Transaction): string {
    const value = money(shownAmount(tx), tx.currency);
    if (tx.kind === 'expense') return `−${value}`;
    if (tx.kind === 'income') return `+${value}`;
    return value;
  }

  function subLabel(tx: Transaction): string {
    if (tx.kind === 'transfer' && tx.amount_to !== null && tx.to_currency && tx.to_currency !== tx.currency) {
      return `→ ${money(tx.amount_to, tx.to_currency)}`;
    }
    if (tx.currency !== app.baseCurrency) return `≈ ${money(shownBase(tx), app.baseCurrency)}`;
    return '';
  }

  const counts = $derived({
    all: source.length,
    expense: source.filter((x) => x.kind === 'expense').length,
    income: source.filter((x) => x.kind === 'income').length,
    transfer: source.filter((x) => x.kind === 'transfer').length,
  });

  const visible = $derived.by(() => {
    const needle = query.toLowerCase();
    return source.filter((tx) => {
      if (filter !== 'all' && tx.kind !== filter) return false;
      if (scope === 'all' || !needle) return true;
      const haystack = [tx.description, categoryLabel(tx), assetLabel(tx), accountLabel(tx), (tx.amount / 100).toFixed(2), (tx.amount / 100).toFixed(2).replace('.', ',')].join(' ').toLowerCase();
      return haystack.includes(needle);
    });
  });

  const months = $derived.by(() => {
    const groups: { month: string; days: { date: string; sum: number; rows: Transaction[] }[] }[] = [];
    for (const tx of visible) {
      const key = tx.date.slice(0, 7);
      let monthGroup = groups.find((g) => g.month === key);
      if (!monthGroup) {
        monthGroup = { month: key, days: [] };
        groups.push(monthGroup);
      }
      let group = monthGroup.days.find((g) => g.date === tx.date);
      if (!group) {
        group = { date: tx.date, sum: 0, rows: [] };
        monthGroup.days.push(group);
      }
      group.rows.push(tx);
      if (tx.kind === 'income' && tx.sale_asset_id === null) group.sum += shownBase(tx);
      if (tx.kind === 'expense') group.sum -= shownBase(tx);
    }
    return groups;
  });

  const planned = $derived(budget.filter((b) => b.kind === 'expense' && (b.planned ?? 0) > 0));
  const activeAccounts = $derived(accounts.filter((a) => !a.archived || a.month_change !== 0));

  const filters: { value: Kind | 'all'; key: string }[] = [
    { value: 'all', key: 'month.all' },
    { value: 'expense', key: 'month.expenses' },
    { value: 'income', key: 'month.incomes' },
    { value: 'transfer', key: 'month.transfers' },
  ];
</script>

{#snippet rowContent(tx: Transaction)}
  <span class="icon {tx.kind}"><Icon name={tx.kind} size={18} stroke={2} /></span>
  <span class="what">
    <strong>{tx.description || categoryLabel(tx)}</strong>
    <small class="muted">{categoryLabel(tx)}{#if assetLabel(tx)}<span class="asset">{` · ${assetLabel(tx)}`}</span>{/if}{#if tx.recurring_id}<span class="badge">{t('tx.recurring_badge')}</span>{/if}</small>
  </span>
  <span class="acc muted">{accountLabel(tx)}</span>
  <span class="amt">
    <strong class="num" class:income={tx.kind === 'income'} class:expense={tx.kind === 'expense'}>{amountLabel(tx)}</strong>
    {#if subLabel(tx)}<small class="muted num">{subLabel(tx)}</small>{/if}
    {#if isPart(tx)}<small class="muted num part">{t('month.part_of', { amount: money(tx.amount, tx.currency) })}</small>{/if}
  </span>
{/snippet}

<div class="page">
  <div class="page-head">
    <h1>{monthLabel(app.month)}</h1>
    <div class="tools">
      <label class="search">
        <Icon name="search" size={18} stroke={2} />
        <input type="search" bind:value={search} placeholder={t('month.search')} aria-label={t('month.search')} />
      </label>
      <div class="scope" role="group" aria-label={t('month.scope')}>
        <button class="chip" type="button" aria-pressed={scope === 'month'} onclick={() => (scope = 'month')}>{t('month.scope_month')}</button>
        <button class="chip" type="button" aria-pressed={scope === 'all'} onclick={() => (scope = 'all')}>{t('month.scope_all')}</button>
      </div>
      <button class="btn primary" type="button" onclick={() => openQuickAdd()}><Icon name="plus" size={18} stroke={2} />{t('month.add')}</button>
    </div>
  </div>

  {#if pending.length > 0 || pendingLoadError || app.startupError}
    <section class="card pending">
      <div>
        <h2>{t('month.pending', { count: pending.length })}</h2>
        <span class="muted small">{t('month.pending_hint')}</span>
      </div>
      {#if pendingError}<p class="error" role="alert">{pendingError}</p>{/if}
      {#if pendingLoadError}<p class="error" role="alert">{pendingLoadError}</p>{/if}
      {#if app.startupError}<p class="error" role="alert">{app.startupError}</p>{/if}
      {#each pending as item (pendingKey(item))}
        <div class="pending-row">
          <span class="num muted">{item.date}</span>
          <strong>{item.description || item.category_name}</strong>
          <span class="muted">
            {item.category_name ?? t('kind.transfer')} · {item.account_name ?? '?'}
            {#if propertiesOn && item.bills.length > 0}<small class="pays-bill">{t('recurring.pays_bill', { bills: billNames(item.bills) })}</small>{/if}
          </span>
          <strong class="num" class:income={item.kind === 'income'} class:expense={item.kind === 'expense'}>{money(item.amount, item.currency)}</strong>
          <div class="pending-actions">
            <button class="btn primary" type="button" disabled={busy.includes(pendingKey(item))} onclick={() => handlePending(item, api.confirmRecurring)}>{t('month.confirm')}</button>
            <button class="btn" type="button" disabled={busy.includes(pendingKey(item))} onclick={() => handlePending(item, api.skipRecurring)}>{t('month.skip')}</button>
          </div>
        </div>
      {/each}
    </section>
  {/if}

  <div class="filter-bar">
    <div class="filters" role="group" aria-label={t('month.filter')}>
      {#each filters as f (f.value)}
        <button class="chip" type="button" aria-pressed={filter === f.value} onclick={() => (filter = f.value)}>{t(f.key)} · {counts[f.value]}</button>
      {/each}
    </div>
    <PropertyFilter note="filter.month_note" />
  </div>

  <div class="layout">
    <section class="card list" aria-label={t('nav.month')}>
      {#if scope === 'all' && !query}
        <div class="empty">{t(propertiesOn ? 'month.search_hint_properties' : 'month.search_hint')}</div>
      {:else if searchPending}
        <div class="empty"></div>
      {:else if scope === 'month' && transactions.length === 0}
        <div class="empty">{t(assetId === null ? 'month.empty' : assetId === 'any' ? 'month.empty_properties' : 'month.empty_property')}</div>
      {:else if visible.length === 0}
        <div class="empty">{t('month.no_results')}</div>
      {:else}
        {#if scope === 'all' && results.length >= searchLimit}
          <p class="limit muted">{t('month.search_limit', { count: searchLimit })}</p>
        {/if}
        {#each months as group (group.month)}
          {#if scope === 'all'}<h2 class="month-head">{monthLabel(group.month)}</h2>{/if}
          {#each group.days as day (day.date)}
            <div class="day">
              <span>{dayLabel(day.date)}</span>
              <span class="num">{day.sum ? signedMoney(day.sum, app.baseCurrency, 2) : ''}</span>
            </div>
            {#each day.rows as tx (tx.id)}
              {#if tx.sale_asset_id !== null}
                <a class="row" href="/properties/{tx.sale_asset_id}" title={t('month.sale_hint')}>{@render rowContent(tx)}</a>
              {:else}
                <button class="row" type="button" onclick={() => openQuickAdd(tx)}>{@render rowContent(tx)}</button>
              {/if}
            {/each}
          {/each}
        {/each}
      {/if}
    </section>

    <aside>
      <section class="card side">
        <div class="side-head">
          <h2>{t('month.budget')}</h2>
          <a href="/budget">{t('month.edit_plan')}</a>
        </div>
        {#if planned.length === 0}
          <p class="muted">{t('month.no_plan')}</p>
        {:else}
          {#each planned as row (row.category_id)}
            {@const share = row.planned ? row.actual / row.planned : 0}
            <div class="budget-row">
              <div class="line">
                <span>{row.name}</span>
                <span class="num" class:expense={share > 1}><strong>{moneyShort(row.actual, app.baseCurrency)}</strong> <span class="muted">/ {moneyShort(row.planned ?? 0, app.baseCurrency)}</span></span>
              </div>
              <div class="bar-track thin"><div class="bar-fill" class:over={share > 1} style:width="{Math.min(100, share * 100)}%"></div></div>
            </div>
          {/each}
        {/if}
      </section>

      <section class="card side">
        <h2>{t('month.accounts')}</h2>
        <div class="acc-grid num">
          <span class="muted"></span><span class="muted right">{t('month.opening')}</span><span class="muted right">{t('month.closing')}</span>
          {#each activeAccounts as account (account.id)}
            <span>{account.name}</span>
            <span class="right muted">{money(account.balance - account.month_change, account.currency, 0)}</span>
            <span class="right strong">{money(account.balance, account.currency, 0)}</span>
          {/each}
        </div>
      </section>
    </aside>
  </div>
</div>

<style>
  .pending {
    display: flex;
    flex-direction: column;
    gap: 10px;
    border: 2px solid var(--accent);
  }

  .pending-row {
    display: grid;
    grid-template-columns: 96px minmax(0, 1fr) minmax(0, 1.2fr) 130px auto;
    gap: 12px;
    align-items: center;
    padding-top: 10px;
    border-top: 1px solid var(--line);
  }

  .pays-bill {
    display: block;
    font-size: 12px;
    color: var(--accent-ink);
  }

  .pending-actions {
    display: flex;
    gap: 8px;
  }

  .small {
    font-size: 12px;
  }

  .badge {
    margin-left: 8px;
    padding: 1px 8px;
    border: 1px solid var(--line);
    border-radius: 999px;
    font-size: 11px;
  }

  .tools {
    display: flex;
    gap: 12px;
    flex-wrap: wrap;
  }

  .search {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 40px;
    padding: 0 12px;
    border-radius: var(--radius-s);
    border: 1px solid var(--line);
    background: var(--surface);
    color: var(--muted);
    min-width: 280px;
  }

  .search input {
    border: 0;
    outline: 0;
    background: transparent;
    flex: 1;
    color: var(--ink);
  }

  .scope {
    display: flex;
    gap: 8px;
    align-items: center;
  }

  .month-head {
    margin: 0;
    padding: 14px 20px 8px;
    font-size: 15px;
    border-top: 1px solid var(--line);
  }

  .month-head:first-child {
    border-top: 0;
  }

  .limit {
    margin: 0;
    padding: 10px 20px;
    font-size: 12px;
  }

  .filter-bar {
    display: flex;
    gap: 8px 16px;
    flex-wrap: wrap;
    align-items: flex-start;
  }

  .filters {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
  }

  .part {
    white-space: nowrap;
  }

  .layout {
    display: flex;
    gap: 24px;
    align-items: flex-start;
    flex-wrap: wrap;
  }

  .list {
    flex: 999 1 520px;
    min-width: 0;
    padding: 0;
    overflow: hidden;
  }

  aside {
    flex: 1 1 320px;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  .day {
    padding: 10px 20px;
    background: var(--surface-2);
    display: flex;
    justify-content: space-between;
    font-size: 12px;
    font-weight: 600;
    color: var(--muted);
  }

  .row {
    width: 100%;
    display: grid;
    grid-template-columns: 40px minmax(0, 1fr) 200px 150px;
    gap: 16px;
    align-items: center;
    padding: 12px 20px;
    border: 0;
    border-top: 1px solid var(--line);
    background: transparent;
    text-align: left;
    cursor: pointer;
  }

  .row:hover {
    background: var(--bg);
  }

  a.row {
    color: inherit;
    text-decoration: none;
  }

  .icon {
    width: 40px;
    height: 40px;
    border-radius: var(--radius-s);
    display: flex;
    align-items: center;
    justify-content: center;
    background: var(--accent-soft);
  }

  .icon.expense {
    color: var(--expense);
  }

  .icon.income {
    color: var(--income);
  }

  .icon.transfer {
    background: var(--surface-2);
    color: var(--muted);
  }

  .what,
  .amt {
    display: flex;
    flex-direction: column;
    gap: 3px;
    min-width: 0;
  }

  .what strong {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .amt {
    align-items: flex-end;
  }

  .amt strong {
    font-size: 15px;
  }

  .acc {
    font-size: 13px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  small {
    font-size: 12px;
  }

  .side {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .side p {
    margin: 0;
  }

  .side-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }

  .budget-row {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .line {
    display: flex;
    justify-content: space-between;
    gap: 8px;
    font-size: 13px;
  }

  .thin {
    height: 6px;
  }

  .over {
    background: var(--expense);
  }

  .acc-grid {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto auto;
    gap: 8px 16px;
    font-size: 13px;
  }

  .right {
    text-align: right;
  }

  .strong {
    font-weight: 600;
  }
</style>
