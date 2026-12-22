<script lang="ts">
  import { api, type Account, type AmountRange, type BudgetRow, type DateRange, type Kind, type Line, type PendingOccurrence, type PropertyScope, type Refund, type Transaction } from '$lib/api';
  import { activeTripFilter, app, matchesProperty, matchesTrip, openQuickAdd, openRefundDetails, propertyFilter, refresh, scopeKind, toastDeleted } from '$lib/app.svelte';
  import { ask } from '$lib/confirm.svelte';
  import { billNames, dayLabel, money, monthInText, monthLabel, moneyShort, signedMoney, today } from '$lib/format';
  import { errorText, t } from '$lib/i18n/index.svelte';
  import FiltersPanel from '$lib/components/FiltersPanel.svelte';
  import Icon from '$lib/components/Icon.svelte';
  import { toast } from '$lib/toast.svelte';
  import { truncationTitle } from '$lib/truncationTitle';
  import { kmText, litresText } from '$lib/vehicles';

  let transactions = $state<Transaction[]>([]);
  let refunds = $state<Refund[]>([]);
  let budget = $state<BudgetRow[]>([]);
  let plannedMonths = $state(0);
  let accounts = $state<Account[]>([]);
  let filter = $state<Kind | 'all'>('all');
  let search = $state('');
  let allYears = $state(false);
  let results = $state<Transaction[]>([]);
  let refundResults = $state<Refund[]>([]);
  let resultsQuery = $state('');
  const searchLimit = 200;
  let pending = $state<PendingOccurrence[]>([]);
  let pendingError = $state('');
  let pendingLoadError = $state('');
  const assetId = $derived(propertyFilter());
  const tripScope = $derived(activeTripFilter());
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

  const year = $derived(app.month.slice(0, 4));
  const period = $derived(app.wholeYear ? year : app.month);

  function loadBudget(shown: string) {
    if (shown.length === 4) return api.yearBudget(Number(shown));
    return api.budget(shown).then((rows) => ({ planned_months: 0, rows }));
  }

  function loadAccounts(shown: string) {
    return shown.length === 4 ? api.listAccounts(`${shown}-12`, `${shown}-01`) : api.listAccounts(shown);
  }

  let loaded = { period: '', month: '', wholeYear: false, asset: null as PropertyScope, version: 0 };
  let returning = false;
  let loadError = $state('');
  let searchError = $state('');
  let attempt = $state(0);

  $effect(() => {
    const shown = period;
    const asset = assetId;
    const version = app.version;
    void attempt;
    if (returning) {
      returning = false;
      if (shown === loaded.period && asset === loaded.asset && version === loaded.version) {
        loadError = '';
        return;
      }
    }
    let current = true;
    Promise.all([api.listTransactions(shown, asset), loadBudget(shown), loadAccounts(shown), api.listRefunds(shown, null, asset)])
      .then(([tx, b, a, r]) => {
        if (!current) return;
        loaded = { period: shown, month: app.month, wholeYear: app.wholeYear, asset, version };
        loadError = '';
        transactions = tx;
        refunds = r;
        budget = b.rows;
        plannedMonths = b.planned_months;
        accounts = a;
      })
      .catch((e) => {
        if (!current) return;
        if (!loaded.period || loaded.period === shown) {
          loadError = errorText(e);
          return;
        }
        toast.error(errorText(e));
        returning = true;
        app.month = loaded.month;
        app.wholeYear = loaded.wholeYear;
      });
    return () => {
      current = false;
    };
  });

  const query = $derived(search.trim());
  const showAllYears = $derived(allYears && query !== '');
  const historyAccount = $derived(app.accountFilter.length === 1 && app.accountFilter[0] === app.accountHistory ? app.accountHistory : null);
  const historyMode = $derived(historyAccount !== null && !showAllYears);
  const wideView = $derived(showAllYears || historyMode);
  let historyRows = $state<Transaction[]>([]);
  let historyRefunds = $state<Refund[]>([]);
  let historyFor = $state('');
  let historyError = $state('');
  const historyKey = $derived(`${historyAccount}|${assetId}|${app.version}|${attempt}`);
  let periodSeen = '';

  $effect(() => {
    const shown = `${period}|${app.last12}`;
    const changed = periodSeen !== '' && shown !== periodSeen;
    periodSeen = shown;
    if (changed) app.accountHistory = null;
  });

  $effect(() => {
    if (app.accountHistory !== null && historyAccount === null) app.accountHistory = null;
  });

  $effect(() => {
    if (!historyMode || historyAccount === null) return;
    const key = historyKey;
    let current = true;
    api.accountHistory(historyAccount, assetId).then(
      (found) => {
        if (!current) return;
        historyRows = found.transactions;
        historyRefunds = found.refunds;
        historyError = '';
        historyFor = key;
      },
      (e) => {
        if (!current) return;
        historyError = errorText(e);
        historyFor = key;
      },
    );
    return () => {
      current = false;
    };
  });

  $effect(() => {
    if (!query) allYears = false;
  });

  $effect(() => {
    if (!showAllYears) return;
    const text = query;
    const asset = assetId;
    void app.version;
    void attempt;
    if (!text) {
      results = [];
      refundResults = [];
      resultsQuery = '';
      return;
    }
    let cancelled = false;
    const timer = setTimeout(() => {
      Promise.all([api.searchTransactions(text, searchLimit, asset), api.listRefunds(null, text, asset, searchLimit)]).then(
        ([found, foundRefunds]) => {
          if (cancelled) return;
          results = found;
          refundResults = foundRefunds;
          resultsQuery = text;
          searchError = '';
        },
        (e) => {
          if (cancelled) return;
          resultsQuery = text;
          searchError = errorText(e);
        },
      );
    }, 200);
    return () => {
      cancelled = true;
      clearTimeout(timer);
    };
  });

  const historyReady = $derived(historyFor === historyKey);
  const shownError = $derived(showAllYears ? searchError : historyMode ? (historyReady ? historyError : '') : loadError);
  const listed = $derived(showAllYears ? (resultsQuery === query ? results : []) : historyMode ? (historyReady ? historyRows : []) : transactions);
  const source = $derived(shownError ? [] : listed);
  const listedRefunds = $derived(showAllYears ? (resultsQuery === query ? refundResults : []) : historyMode ? (historyReady ? historyRefunds : []) : refunds);
  const refundSource = $derived(shownError ? [] : listedRefunds);
  const searchPending = $derived((showAllYears && resultsQuery !== query) || (historyMode && !historyReady));

  function categoryLabel(tx: Transaction): string {
    if (tx.kind === 'transfer') return t('kind.transfer');
    if (tx.booking) return t(`month.${tx.booking}`);
    if (tx.lines.length > 1) return t('tx.split', { count: tx.lines.length });
    return tx.lines[0]?.category_name ?? '';
  }

  async function undoForgiveness(tx: Transaction) {
    if (!(await ask({ title: t('confirm.delete_transaction_title'), confirmLabel: t('common.delete'), danger: true }))) return;
    try {
      const token = await api.deleteTransaction(tx.id);
      refresh();
      toastDeleted(t('tx.deleted_done'), token);
    } catch (e) {
      toast.error(errorText(e));
    }
  }

  function fuelText(tx: Transaction): string {
    const line = tx.lines.find((l) => l.fuel_litres != null || l.odometer_km != null);
    if (!line) return '';
    const parts = [];
    if (line.fuel_litres != null) parts.push(litresText(line.fuel_litres));
    if (line.odometer_km != null) parts.push(kmText(line.odometer_km));
    if (line.fuel_litres != null) parts.push(t(line.full_tank ? 'vehicle.full_tank' : 'vehicle.partial'));
    return parts.join(' · ');
  }

  function assetLabel(tx: Transaction): string {
    if (tx.kind === 'transfer') return '';
    const assets = app.settings.module_properties === '1' ? tx.lines.map((l) => l.asset_name) : [];
    const trips = app.settings.module_trips === '1' ? tx.lines.map((l) => l.trip_name) : [];
    return [...new Set([...assets, ...trips].filter((name) => !!name))].join(', ');
  }

  function accountLabel(tx: Transaction): string {
    return tx.kind === 'transfer' ? `${tx.account_name} → ${tx.to_account_name}` : tx.account_name;
  }

  let filtersPanel = $state<ReturnType<typeof FiltersPanel>>();
  let dateRange = $derived.by<DateRange | null>(() => {
    void period;
    return null;
  });
  let amountRange = $derived.by<AmountRange | null>(() => {
    void period;
    return null;
  });
  const categoryIds = $derived(app.categoryFilter);
  const accountIds = $derived(app.accountFilter);
  const shownRange = $derived(wideView ? null : dateRange);
  const lineFilterOn = $derived(assetId !== null || tripScope !== null || categoryIds.length > 0);
  const extraFiltersOn = $derived(categoryIds.length > 0 || accountIds.length > 0 || shownRange !== null || amountRange !== null);
  const anyFilterOn = $derived(extraFiltersOn || assetId !== null || tripScope !== null || filter !== 'all');
  const usedCategories = $derived(new Set([...source, ...refundSource].flatMap((row) => row.lines.map((l) => l.category_id)).filter((id) => id !== null)));
  const usedAccounts = $derived(
    new Set([...source.flatMap((tx) => [tx.account_id, tx.to_account_id]), ...refundSource.flatMap((r) => r.payouts.map((p) => p.account_id))].filter((id) => id !== null)),
  );

  function lineMatches(line: Pick<Line, 'asset_id' | 'category_id' | 'trip_id'>): boolean {
    return matchesProperty(assetId, line.asset_id) && matchesTrip(tripScope, line.trip_id) && (categoryIds.length === 0 || (line.category_id !== null && categoryIds.includes(line.category_id)));
  }

  function matchedLines(tx: Transaction) {
    return tx.lines.filter(lineMatches);
  }

  function isPart(tx: Transaction): boolean {
    return lineFilterOn && tx.kind !== 'transfer' && matchedLines(tx).length < tx.lines.length;
  }

  function shownAmount(tx: Transaction): number {
    return isPart(tx) ? matchedLines(tx).reduce((sum, l) => sum + l.amount, 0) : tx.amount;
  }

  function matchedBase(tx: Transaction): number {
    return matchedLines(tx).reduce((sum, l) => sum + (l.base_amount ?? 0), 0);
  }

  function shownBase(tx: Transaction): number {
    return isPart(tx) ? matchedBase(tx) : tx.base_amount;
  }

  function matchedNetBase(tx: Transaction): number {
    return matchedLines(tx).reduce((sum, l) => sum + (l.net_base_amount ?? 0), 0);
  }

  function shownNetBase(tx: Transaction): number {
    return isPart(tx) ? matchedNetBase(tx) : tx.net_base_amount;
  }

  function shownRefunded(tx: Transaction): number {
    return isPart(tx) ? matchedLines(tx).reduce((sum, l) => sum + (l.refunded ?? 0), 0) : tx.refunded;
  }

  function matchedRefundLines(refund: Refund) {
    return refund.lines.filter(lineMatches);
  }

  function isRefundPart(refund: Refund): boolean {
    return lineFilterOn && matchedRefundLines(refund).length < refund.lines.length;
  }

  function refundAmount(refund: Refund): number {
    return isRefundPart(refund) ? matchedRefundLines(refund).reduce((sum, l) => sum + l.amount, 0) : refund.amount;
  }

  function uniqueNames(names: (string | null)[]): string {
    return [...new Set(names.filter((name) => !!name))].join(', ');
  }

  function refundCategories(refund: Refund): string {
    return uniqueNames(refund.lines.map((l) => l.category_name));
  }

  function refundAssets(refund: Refund): string {
    return propertiesOn ? uniqueNames(refund.lines.map((l) => l.asset_name)) : '';
  }

  function refundAccounts(refund: Refund): string {
    return refund.payouts.map((p) => p.account_name).join(', ');
  }

  function foreignPayouts(refund: Refund) {
    return isRefundPart(refund) ? [] : refund.payouts.filter((p) => p.currency !== refund.currency);
  }

  function refundBase(refund: Refund): number {
    return Math.round(refundAmount(refund) * refund.rate_to_base);
  }

  const amountStops = $derived([...new Set([0, ...source.map((tx) => Math.abs(shownBase(tx))), ...refundSource.map((r) => Math.abs(refundBase(r)))])].sort((a, b) => a - b));

  function amountMatches(base: number): boolean {
    return amountRange === null || (Math.abs(base) >= amountRange.from && Math.abs(base) <= amountRange.to);
  }

  function refundPassesFilters(refund: Refund): boolean {
    if (lineFilterOn && matchedRefundLines(refund).length === 0) return false;
    if (accountIds.length > 0 && !refund.payouts.some((p) => accountIds.includes(p.account_id))) return false;
    if (shownRange && (refund.date < shownRange.from || refund.date > shownRange.to)) return false;
    return amountMatches(refundBase(refund));
  }

  function amountTexts(minor: number): string[] {
    const text = (minor / 100).toFixed(2);
    return [text, text.replace('.', ',')];
  }

  function passesFilters(tx: Transaction): boolean {
    if ((categoryIds.length > 0 || tripScope !== null) && matchedLines(tx).length === 0) return false;
    if (accountIds.length > 0 && !accountIds.includes(tx.account_id) && !(tx.to_account_id !== null && accountIds.includes(tx.to_account_id))) return false;
    if (shownRange && (tx.date < shownRange.from || tx.date > shownRange.to)) return false;
    return amountMatches(shownBase(tx));
  }

  function clearFilters() {
    filtersPanel?.clear();
  }

  function amountEffect(tx: Transaction): number {
    if (tx.kind === 'transfer' || tx.booking) return 0;
    return tx.kind === 'expense' ? -shownAmount(tx) : shownAmount(tx);
  }

  function amountLabel(tx: Transaction): string {
    if (tx.kind === 'transfer' || tx.booking) return money(shownAmount(tx), tx.currency);
    const change = amountEffect(tx);
    const sign = change < 0 ? '−' : change > 0 ? '+' : '';
    return `${sign}${money(Math.abs(change), tx.currency)}`;
  }

  function subLabel(tx: Transaction): string {
    if (tx.kind === 'transfer' && tx.amount_to !== null && tx.to_currency && tx.to_currency !== tx.currency) {
      return `→ ${money(tx.amount_to, tx.to_currency)}`;
    }
    if (tx.currency !== app.baseCurrency) return `≈ ${money(shownBase(tx), app.baseCurrency)}`;
    return '';
  }

  const filtered = $derived(extraFiltersOn || tripScope !== null ? source.filter(passesFilters) : source);
  const filteredRefunds = $derived(refundSource.filter(refundPassesFilters));

  function chipKind(tx: Transaction): Kind | null {
    return tx.booking ? null : tx.kind;
  }

  const counts = $derived({
    all: filtered.length + filteredRefunds.length,
    expense: filtered.filter((x) => chipKind(x) === 'expense').length,
    income: filtered.filter((x) => chipKind(x) === 'income').length,
    transfer: filtered.filter((x) => chipKind(x) === 'transfer').length,
  });

  const visible = $derived.by(() => {
    const needle = query.toLowerCase();
    return filtered.filter((tx) => {
      if (filter !== 'all' && chipKind(tx) !== filter) return false;
      if (showAllYears || !needle) return true;
      const haystack = [tx.description, categoryLabel(tx), assetLabel(tx), accountLabel(tx), ...amountTexts(tx.amount)].join(' ').toLowerCase();
      return haystack.includes(needle);
    });
  });

  const visibleRefunds = $derived.by(() => {
    if (filter !== 'all') return [];
    const needle = query.toLowerCase();
    if (showAllYears || !needle) return filteredRefunds;
    return filteredRefunds.filter((refund) => {
      const amounts = [refund.amount, ...refund.payouts.flatMap((p) => [p.amount, p.received])];
      const haystack = [refund.description, refundCategories(refund), refundAssets(refund), refundAccounts(refund), ...amounts.flatMap(amountTexts)].join(' ').toLowerCase();
      return haystack.includes(needle);
    });
  });
  const nothingVisible = $derived(visible.length === 0 && visibleRefunds.length === 0);

  type ListRow = { key: string; date: string; tx: Transaction | null; refund: Refund | null };

  const listRows = $derived<ListRow[]>(
    [
      ...visible.map((tx) => ({ key: `tx-${tx.id}`, date: tx.date, tx, refund: null })),
      ...visibleRefunds.map((refund) => ({ key: `refund-${refund.id}`, date: refund.date, tx: null, refund })),
    ].sort((a, b) => (a.date === b.date ? 0 : a.date < b.date ? 1 : -1)),
  );

  const months = $derived.by(() => {
    const groups: { month: string; days: { date: string; sum: number; rows: ListRow[] }[] }[] = [];
    for (const row of listRows) {
      const key = row.date.slice(0, 7);
      let monthGroup = groups.find((g) => g.month === key);
      if (!monthGroup) {
        monthGroup = { month: key, days: [] };
        groups.push(monthGroup);
      }
      let group = monthGroup.days.find((g) => g.date === row.date);
      if (!group) {
        group = { date: row.date, sum: 0, rows: [] };
        monthGroup.days.push(group);
      }
      group.rows.push(row);
      if (row.tx && chipKind(row.tx) === 'income') group.sum += shownNetBase(row.tx);
      if (row.tx && chipKind(row.tx) === 'expense') group.sum -= shownNetBase(row.tx);
    }
    return groups;
  });

  const visibleTotals = $derived.by(() => {
    let income = 0;
    let expenses = 0;
    for (const tx of visible) {
      if (chipKind(tx) === 'income') income += matchedNetBase(tx);
      if (chipKind(tx) === 'expense') expenses += matchedNetBase(tx);
    }
    return { income, expenses };
  });
  const showTotals = $derived(anyFilterOn || query !== '');

  const planned = $derived(budget.filter((b) => b.kind === 'expense' && (b.planned ?? 0) > 0));
  const showBudget = $derived(app.settings.module_budget === '1' && (!app.wholeYear || plannedMonths > 0));
  const monthHeadings = $derived(wideView || app.wholeYear);

  function emptyKey(): string {
    const suffix = app.wholeYear ? '_year' : '';
    if (assetId === null || tripScope !== null) return `month.empty${suffix}`;
    return `month.empty_${scopeKind(assetId)}${suffix}`;
  }

  function backToPeriod() {
    allYears = false;
    search = '';
    app.accountHistory = null;
  }
  function withAsset(category: string, asset: string): string {
    return asset ? `${category} · ${asset}` : category;
  }

  const activeAccounts = $derived(accounts.filter((a) => !a.paired && (!a.archived || a.month_change !== 0)));

  const filters: { value: Kind | 'all'; key: string }[] = [
    { value: 'all', key: 'month.all' },
    { value: 'expense', key: 'month.expenses' },
    { value: 'income', key: 'month.incomes' },
    { value: 'transfer', key: 'month.transfers' },
  ];
</script>

{#snippet rowContent(tx: Transaction)}
  <span class="icon {tx.booking ? 'transfer' : tx.kind}">
    <Icon name={tx.booking_asset_id !== null ? 'property' : tx.kind} size={18} stroke={2} />
    {#if tx.imported}<span class="imported" role="img" aria-label={t('month.imported')} title={t('month.imported')}><Icon name="import" size={12} stroke={2.4} /></span>{/if}
  </span>
  <span class="what">
    <strong use:truncationTitle={tx.description || categoryLabel(tx)}>{tx.description || categoryLabel(tx)}</strong>
    {#if fuelText(tx)}<small class="muted num fuel">{fuelText(tx)}</small>{/if}
    <span class="meta">
      <small class="muted" use:truncationTitle={withAsset(categoryLabel(tx), assetLabel(tx))}>{categoryLabel(tx)}{#if assetLabel(tx)}<span class="asset">{` · ${assetLabel(tx)}`}</span>{/if}{#if tx.recurring_id}<span class="badge">{t('tx.recurring_badge')}</span>{/if}</small>
      <span class="acc muted" use:truncationTitle={accountLabel(tx)}>{accountLabel(tx)}</span>
    </span>
    {#if shownRefunded(tx) > 0}<small class="num refunded">{t('refund.done_of', { refunded: money(shownRefunded(tx), tx.currency), amount: money(shownAmount(tx), tx.currency) })}</small>{/if}
  </span>
  <span class="amt">
    <strong class="num" class:income={amountEffect(tx) > 0} class:expense={amountEffect(tx) < 0}>{amountLabel(tx)}</strong>
    {#if subLabel(tx)}<small class="muted num">{subLabel(tx)}</small>{/if}
    {#if isPart(tx)}<small class="muted num part">{t('month.part_of', { amount: money(tx.amount, tx.currency) })}</small>{/if}
  </span>
{/snippet}

{#snippet refundContent(refund: Refund)}
  <span class="icon transfer"><Icon name="refund" size={18} stroke={2} /></span>
  <span class="what">
    <strong use:truncationTitle={t('refund.row', { name: refund.description || refundCategories(refund) })}>{t('refund.row', { name: refund.description || refundCategories(refund) })}</strong>
    <span class="meta">
      <small class="muted" use:truncationTitle={withAsset(refundCategories(refund), refundAssets(refund))}>{refundCategories(refund)}{#if refundAssets(refund)}<span class="asset">{` · ${refundAssets(refund)}`}</span>{/if}</small>
      <span class="acc muted" use:truncationTitle={refundAccounts(refund)}>{refundAccounts(refund)}</span>
    </span>
  </span>
  <span class="amt">
    <strong class="num">{money(refundAmount(refund), refund.currency)}</strong>
    {#each foreignPayouts(refund) as payout (payout.account_id)}<small class="muted num">→ {money(payout.received, payout.currency)}</small>{/each}
    {#if isRefundPart(refund)}<small class="muted num part">{t('month.part_of', { amount: money(refund.amount, refund.currency) })}</small>{/if}
  </span>
{/snippet}

<div class="page">
  <div class="page-head">
    <h1>{app.wholeYear ? t('kpi.year', { year }) : monthLabel(app.month)}</h1>
    <div class="tools">
      <label class="search">
        <Icon name="search" size={18} stroke={2} />
        <input type="search" bind:value={search} placeholder={t('month.search')} aria-label={t('month.search')} />
      </label>
      <a class="btn import-file" href="/month/import"><Icon name="import" size={18} stroke={2} />{t('month.import_file')}</a>
      <button class="btn primary" type="button" onclick={() => openQuickAdd()}><Icon name="plus" size={18} stroke={2} />{t('month.add')}</button>
    </div>
  </div>

  {#if pending.length > 0 || pendingLoadError || app.startupError}
    <section class="card pending">
      <h2>{t('month.pending', { count: pending.length })}</h2>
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

  <FiltersPanel
    bind:this={filtersPanel}
    title="month.filters_dialog"
    {period}
    bind:range={dateRange}
    bind:amount={amountRange}
    amounts={shownError ? undefined : amountStops}
    allYears={wideView}
    usedCategories={shownError ? undefined : usedCategories}
    usedAccounts={shownError ? undefined : usedAccounts}
    kindFilterOn={filter !== 'all'}
    onclear={() => (filter = 'all')}
  >
    {#snippet bar(filtersButton)}
      <div class="filter-bar">
        <div class="filters" role="group" aria-label={t('month.filter')}>
          {#each filters as f (f.value)}
            <button class="chip" type="button" aria-pressed={filter === f.value} onclick={() => (filter = f.value)}>{t(f.key)}{shownError ? '' : ` · ${counts[f.value]}`}</button>
          {/each}
        </div>
        {@render filtersButton()}
      </div>
    {/snippet}
  </FiltersPanel>

  <div class="layout">
    <section class="card list" aria-label={t('nav.month')}>
      {#if wideView}
        <div class="list-head">
          <h2>{t('month.all_years')}</h2>
          <button class="link" type="button" onclick={backToPeriod}>{t('month.back_to', { period: app.wholeYear ? year : monthLabel(app.month) })}</button>
        </div>
      {/if}
      {#if showTotals && !searchPending && !nothingVisible}
        <p class="totals num" aria-live="polite">{t('month.visible_totals', { income: signedMoney(visibleTotals.income, app.baseCurrency, 2), expenses: signedMoney(-visibleTotals.expenses, app.baseCurrency, 2) })}</p>
      {/if}
      {#if shownError}
        <div class="empty fallback">
          <div role="alert">
            <p>{t('common.load_failed')}</p>
            <p class="error">{shownError}</p>
          </div>
          <button class="btn" type="button" onclick={() => (attempt += 1)}>{t('common.retry')}</button>
        </div>
      {:else if searchPending}
        <div class="empty"></div>
      {:else if query && nothingVisible && !wideView}
        <div class="empty fallback">
          {#if app.wholeYear}
            <p>{t('month.none_in_year', { year })}</p>
            <button class="link" type="button" onclick={() => (allYears = true)}>{t('month.search_all_years')}</button>
          {:else}
            <p>{t('month.none_in_month', { period: monthInText(app.month) })}</p>
            <button class="link" type="button" onclick={() => { app.wholeYear = true; app.last12 = false; }}>{t('month.search_year', { year })}</button>
          {/if}
          {#if anyFilterOn}<button class="link" type="button" onclick={clearFilters}>{t('month.filters_clear')}</button>{/if}
        </div>
      {:else if !wideView && transactions.length === 0 && refunds.length === 0}
        <div class="empty fallback">
          <p>{t(emptyKey())}</p>
          {#if assetId !== null || tripScope !== null}<button class="link" type="button" onclick={clearFilters}>{t('month.filters_clear')}</button>{/if}
        </div>
      {:else if nothingVisible && anyFilterOn && !query}
        <div class="empty fallback">
          <p>{t('month.no_filter_results')}</p>
          <button class="link" type="button" onclick={clearFilters}>{t('month.filters_clear')}</button>
        </div>
      {:else if nothingVisible}
        <div class="empty fallback">
          <p>{t('month.no_results')}</p>
          {#if anyFilterOn}<button class="link" type="button" onclick={clearFilters}>{t('month.filters_clear')}</button>{/if}
        </div>
      {:else}
        {#if showAllYears && results.length >= searchLimit}
          <p class="limit muted">{t('month.search_limit', { count: searchLimit })}</p>
        {/if}
        {#if showAllYears && refundResults.length >= searchLimit}
          <p class="limit muted">{t('month.search_limit_refunds', { count: searchLimit })}</p>
        {/if}
        {#each months as group (group.month)}
          {#if monthHeadings}<h2 class="month-head">{monthLabel(group.month)}</h2>{/if}
          {#each group.days as day (day.date)}
            <div class="day">
              <span>{dayLabel(day.date)}</span>
              <span class="num">{day.sum ? signedMoney(day.sum, app.baseCurrency, 2) : ''}</span>
            </div>
            {#each day.rows as { key, tx, refund } (key)}
              {#if refund}
                <button class="row refund" type="button" onclick={() => openRefundDetails(refund.transaction_id, refund.id, false)}>{@render refundContent(refund)}</button>
              {:else if tx && tx.booking_asset_id !== null}
                <a class="row" href="/properties/{tx.booking_asset_id}" title={t(tx.booking === 'purchase' ? 'month.purchase_hint' : 'month.sale_hint')}>{@render rowContent(tx)}</a>
              {:else if tx && tx.booking === 'forgiveness'}
                <div class="booking-row">
                  <a class="row" href="/accounts" title={t('month.forgiveness_hint')}>{@render rowContent(tx)}</a>
                  <button class="btn icon ghost undo-booking" type="button" aria-label={t('month.undo_forgiveness', { name: tx.description })} title={t('month.undo_forgiveness', { name: tx.description })} onclick={() => undoForgiveness(tx)}><Icon name="trash" size={16} /></button>
                </div>
              {:else if tx}
                <button class="row" type="button" onclick={() => openQuickAdd(tx)}>{@render rowContent(tx)}</button>
              {/if}
            {/each}
          {/each}
        {/each}
      {/if}
    </section>

    {#if !wideView && !loadError}
      <aside>
        {#if showBudget}
          <section class="card side">
            <div class="side-head">
              <h2>{app.wholeYear ? t('month.budget_year', { year }) : t('month.budget')}</h2>
              <a href="/budget">{t('month.edit_plan')}</a>
            </div>
            {#if app.wholeYear}<p class="muted small">{t('month.plan_months', { count: plannedMonths })}</p>{/if}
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
                  <div class="bar-track thin"><div class="bar-fill" class:over={share > 1} style:width="{Math.min(100, Math.max(0, share * 100))}%"></div></div>
                </div>
              {/each}
            {/if}
          </section>
        {/if}

        <section class="card side">
          <h2>{app.wholeYear ? t('month.accounts_year', { year }) : t('month.accounts')}</h2>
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
    {/if}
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

  .import-file {
    text-decoration: none;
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

  .list-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 12px;
    padding: 14px 20px;
    border-bottom: 1px solid var(--line);
  }

  .fallback {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
  }

  .fallback p {
    margin: 0;
  }

  .link {
    padding: 0;
    border: 0;
    background: none;
    color: var(--accent-ink);
    font: inherit;
    font-size: 13px;
    text-decoration: underline;
    cursor: pointer;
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

  .refunded {
    color: var(--accent-ink);
    font-weight: 600;
  }

  .totals {
    margin: 0;
    padding: 10px 20px;
    font-size: 13px;
    border-bottom: 1px solid var(--line);
    color: var(--muted);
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
    grid-template-columns: 40px minmax(0, 1fr) 150px;
    grid-template-rows: auto auto;
    gap: 3px 16px;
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

  .booking-row {
    display: flex;
    align-items: center;
    border-top: 1px solid var(--line);
  }

  .booking-row .row {
    flex: 1;
    min-width: 0;
    border-top: 0;
  }

  .undo-booking {
    flex: none;
    margin-right: 8px;
  }

  .icon {
    grid-row: 1 / span 2;
    position: relative;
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

  .imported {
    position: absolute;
    right: -6px;
    bottom: -6px;
    width: 20px;
    height: 20px;
    display: flex;
    align-items: center;
    justify-content: center;
    border: 1px solid var(--line);
    border-radius: 50%;
    background: var(--surface);
    color: var(--ink);
  }

  .what,
  .amt {
    display: contents;
  }

  .what strong {
    grid-column: 2;
    grid-row: 1;
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .what > small {
    grid-column: 2;
  }

  .what > small.fuel {
    grid-row: 3;
  }

  .meta {
    grid-column: 2 / 4;
    grid-row: 2;
    display: flex;
    gap: 12px;
    min-width: 0;
  }

  .meta small,
  .acc {
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .meta small {
    flex: 0 1 auto;
    max-width: 70%;
  }

  .acc {
    flex: 1 1 0;
    text-align: right;
    font-size: 12px;
  }

  .amt strong,
  .amt small {
    grid-column: 3;
    justify-self: end;
    text-align: right;
  }

  .amt strong {
    grid-row: 1;
    font-size: 15px;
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
