<script lang="ts">
  import { api, type Account, type BudgetRow, type CategoryScope, type Kind, type Line, type PendingOccurrence, type Transaction } from '$lib/api';
  import { app, matchesProperty, openQuickAdd, propertyFilter, refresh } from '$lib/app.svelte';
  import { tick } from 'svelte';
  import { billNames, dateLabel, dayLabel, money, monthInText, monthLabel, monthShort, moneyShort, signedMoney, today } from '$lib/format';
  import { errorText, t } from '$lib/i18n/index.svelte';
  import Icon from '$lib/components/Icon.svelte';
  import PropertyFilter from '$lib/components/PropertyFilter.svelte';
  import { toast } from '$lib/toast.svelte';

  let transactions = $state<Transaction[]>([]);
  let budget = $state<BudgetRow[]>([]);
  let plannedMonths = $state(0);
  let accounts = $state<Account[]>([]);
  let filter = $state<Kind | 'all'>('all');
  let search = $state('');
  let allYears = $state(false);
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

  const year = $derived(app.month.slice(0, 4));
  const period = $derived(app.wholeYear ? year : app.month);

  function loadBudget(shown: string) {
    if (shown.length === 4) return api.yearBudget(Number(shown));
    return api.budget(shown).then((rows) => ({ planned_months: 0, rows }));
  }

  function loadAccounts(shown: string) {
    return shown.length === 4 ? api.listAccounts(`${shown}-12`, `${shown}-01`) : api.listAccounts(shown);
  }

  let loaded = { period: '', month: '', wholeYear: false };
  let returning = false;

  $effect(() => {
    const shown = period;
    const asset = assetId;
    void app.version;
    if (returning && shown === loaded.period) {
      returning = false;
      return;
    }
    returning = false;
    let current = true;
    Promise.all([api.listTransactions(shown, asset), loadBudget(shown), loadAccounts(shown)])
      .then(([tx, b, a]) => {
        if (!current) return;
        loaded = { period: shown, month: app.month, wholeYear: app.wholeYear };
        transactions = tx;
        budget = b.rows;
        plannedMonths = b.planned_months;
        accounts = a;
      })
      .catch((e) => {
        if (!current) return;
        toast.error(errorText(e));
        if (loaded.period && loaded.period !== shown) {
          returning = true;
          app.month = loaded.month;
          app.wholeYear = loaded.wholeYear;
        }
      });
    return () => {
      current = false;
    };
  });

  const query = $derived(search.trim());
  const showAllYears = $derived(allYears && query !== '');

  $effect(() => {
    if (!query) allYears = false;
  });

  $effect(() => {
    if (!showAllYears) return;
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

  const source = $derived(showAllYears ? (resultsQuery === query ? results : []) : transactions);
  const searchPending = $derived(showAllYears && resultsQuery !== query);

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

  type CategoryGroup = 'expense' | 'property' | 'income';
  type Choice = { id: number; name: string };
  type CategoryChoice = Choice & { group: CategoryGroup };

  let filtersOpen = $state(false);
  let filtersButton = $state<HTMLButtonElement>();
  let filtersPanel = $state<HTMLDivElement>();
  let chipList = $state<HTMLDivElement>();
  let chosenCategories = $state<CategoryChoice[]>([]);
  let chosenAccounts = $state<Choice[]>([]);
  let dayRange = $state<{ from: number; to: number } | null>(null);
  let categoryScopes = $state<Map<number, CategoryScope>>(new Map());

  $effect(() => {
    void app.version;
    let current = true;
    api.listCategories().then(
      (list) => {
        if (current) categoryScopes = new Map(list.map((c) => [c.id, c.scope]));
      },
      () => {},
    );
    return () => {
      current = false;
    };
  });

  $effect(() => {
    void period;
    dayRange = null;
  });

  function isoDate(date: Date): string {
    return `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, '0')}-${String(date.getDate()).padStart(2, '0')}`;
  }

  const periodStart = $derived(period.length === 4 ? new Date(Number(period), 0, 1) : new Date(Number(period.slice(0, 4)), Number(period.slice(5, 7)) - 1, 1));
  const periodEnd = $derived(period.length === 4 ? new Date(Number(period), 11, 31) : new Date(periodStart.getFullYear(), periodStart.getMonth() + 1, 0));
  const periodDays = $derived(Math.round((periodEnd.getTime() - periodStart.getTime()) / 86400000) + 1);

  function dayDate(index: number): string {
    return isoDate(new Date(periodStart.getFullYear(), periodStart.getMonth(), periodStart.getDate() + index));
  }

  const rangeFrom = $derived(dayRange?.from ?? 0);
  const rangeTo = $derived(dayRange?.to ?? periodDays - 1);
  const dateFilterOn = $derived(!showAllYears && (rangeFrom > 0 || rangeTo < periodDays - 1));
  const fromDate = $derived(dayDate(rangeFrom));
  const toDate = $derived(dayDate(rangeTo));
  const categoryIds = $derived(chosenCategories.map((c) => c.id));
  const accountIds = $derived(chosenAccounts.map((a) => a.id));
  const lineFilterOn = $derived(assetId !== null || categoryIds.length > 0);
  const extraFiltersOn = $derived(categoryIds.length > 0 || accountIds.length > 0 || dateFilterOn);
  const anyFilterOn = $derived(extraFiltersOn || filter !== 'all');
  const filterCount = $derived(chosenCategories.length + chosenAccounts.length + (dateFilterOn ? 1 : 0));

  function setFrom(value: number) {
    dayRange = { from: Math.min(value, rangeTo), to: rangeTo };
  }

  function setTo(value: number) {
    dayRange = { from: rangeFrom, to: Math.max(value, rangeFrom) };
  }

  function lineMatches(line: Line): boolean {
    return matchesProperty(assetId, line.asset_id) && (categoryIds.length === 0 || (line.category_id !== null && categoryIds.includes(line.category_id)));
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

  function shownBase(tx: Transaction): number {
    return isPart(tx) ? matchedLines(tx).reduce((sum, l) => sum + (l.base_amount ?? 0), 0) : tx.base_amount;
  }

  function passesFilters(tx: Transaction): boolean {
    if (categoryIds.length > 0 && matchedLines(tx).length === 0) return false;
    if (accountIds.length > 0 && !accountIds.includes(tx.account_id) && !(tx.to_account_id !== null && accountIds.includes(tx.to_account_id))) return false;
    if (dateFilterOn && (tx.date < fromDate || tx.date > toDate)) return false;
    return true;
  }

  function sortedChoices(found: Map<number, string>, chosen: Choice[]): Choice[] {
    const all = new Map(found);
    for (const c of chosen) if (!all.has(c.id)) all.set(c.id, c.name);
    return [...all].map(([id, name]) => ({ id, name })).sort((a, b) => a.name.localeCompare(b.name));
  }

  function categoryGroup(kind: Kind, categoryId: number): CategoryGroup {
    if (kind === 'income') return 'income';
    const scope = categoryScopes.get(categoryId);
    return propertiesOn && scope !== undefined && scope !== 'general' ? 'property' : 'expense';
  }

  const groupKeys: Record<CategoryGroup, string> = {
    expense: 'month.filter_expense_categories',
    property: 'month.filter_property_categories',
    income: 'month.filter_income_categories',
  };

  const categoryGroups = $derived.by(() => {
    const found: Record<CategoryGroup, Map<number, string>> = { expense: new Map(), property: new Map(), income: new Map() };
    for (const tx of source) {
      for (const line of tx.lines) {
        if (line.category_id === null || !line.category_name) continue;
        found[categoryGroup(tx.kind, line.category_id)].set(line.category_id, line.category_name);
      }
    }
    return (['expense', 'property', 'income'] as CategoryGroup[])
      .map((group) => ({
        group,
        items: sortedChoices(
          found[group],
          chosenCategories.filter((c) => c.group === group),
        ),
      }))
      .filter((g) => g.items.length > 0);
  });

  const accountChoices = $derived.by(() => {
    const found = new Map<number, string>();
    for (const tx of source) {
      found.set(tx.account_id, tx.account_name);
      if (tx.to_account_id !== null && tx.to_account_name) found.set(tx.to_account_id, tx.to_account_name);
    }
    return sortedChoices(found, chosenAccounts);
  });

  function toggleCategory(choice: Choice, group: CategoryGroup, on: boolean) {
    chosenCategories = chosenCategories.filter((c) => c.id !== choice.id);
    if (on) chosenCategories = [...chosenCategories, { ...choice, group }];
  }

  function toggleAccount(choice: Choice, on: boolean) {
    chosenAccounts = chosenAccounts.filter((c) => c.id !== choice.id);
    if (on) chosenAccounts = [...chosenAccounts, choice];
  }

  type ActiveChip = { key: string; name: string; remove: () => void };

  const activeChips = $derived.by(() => {
    const chips: ActiveChip[] = [];
    if (dateFilterOn) chips.push({ key: 'dates', name: `${dateLabel(fromDate)} – ${dateLabel(toDate)}`, remove: () => (dayRange = null) });
    for (const c of chosenCategories) chips.push({ key: `c${c.id}`, name: c.name, remove: () => toggleCategory(c, c.group, false) });
    for (const a of chosenAccounts) chips.push({ key: `a${a.id}`, name: a.name, remove: () => toggleAccount(a, false) });
    return chips;
  });

  async function removeChip(index: number) {
    activeChips[index].remove();
    await tick();
    const buttons = chipList?.querySelectorAll<HTMLButtonElement>('button.chip-remove') ?? [];
    (buttons[Math.min(index, buttons.length - 1)] ?? filtersButton)?.focus();
  }

  async function clearFilters() {
    filter = 'all';
    chosenCategories = [];
    chosenAccounts = [];
    dayRange = null;
    if (filtersOpen) return;
    await tick();
    filtersButton?.focus();
  }

  async function openFilters() {
    filtersOpen = true;
    await tick();
    filtersPanel?.querySelector<HTMLElement>('input, .panel-body button')?.focus();
  }

  function closeFilters() {
    filtersOpen = false;
    filtersButton?.focus();
  }

  function onFiltersKeydown(event: KeyboardEvent) {
    if (event.key !== 'Escape') return;
    event.stopPropagation();
    closeFilters();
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

  const filtered = $derived(extraFiltersOn ? source.filter(passesFilters) : source);

  const counts = $derived({
    all: filtered.length,
    expense: filtered.filter((x) => x.kind === 'expense').length,
    income: filtered.filter((x) => x.kind === 'income').length,
    transfer: filtered.filter((x) => x.kind === 'transfer').length,
  });

  const visible = $derived.by(() => {
    const needle = query.toLowerCase();
    return filtered.filter((tx) => {
      if (filter !== 'all' && tx.kind !== filter) return false;
      if (showAllYears || !needle) return true;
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

  const visibleTotals = $derived.by(() => {
    let income = 0;
    let expenses = 0;
    for (const tx of visible) {
      if (tx.kind === 'income' && tx.sale_asset_id === null) income += shownBase(tx);
      if (tx.kind === 'expense') expenses += shownBase(tx);
    }
    return { income, expenses };
  });
  const showTotals = $derived(anyFilterOn || assetId !== null || query !== '');

  const planned = $derived(budget.filter((b) => b.kind === 'expense' && (b.planned ?? 0) > 0));
  const showBudget = $derived(!app.wholeYear || plannedMonths > 0);
  const monthHeadings = $derived(showAllYears || app.wholeYear);

  function emptyKey(): string {
    const suffix = app.wholeYear ? '_year' : '';
    if (assetId === null) return `month.empty${suffix}`;
    return assetId === 'any' ? `month.empty_properties${suffix}` : `month.empty_property${suffix}`;
  }

  let pickerOpen = $state(false);
  let pickerYear = $state(0);
  let periodButton = $state<HTMLButtonElement>();
  let picker = $state<HTMLDivElement>();
  const pickerMonths = $derived(Array.from({ length: 12 }, (_, i) => `${pickerYear}-${String(i + 1).padStart(2, '0')}`));

  async function openPicker() {
    pickerYear = Number(year);
    pickerOpen = true;
    await tick();
    picker?.querySelector<HTMLButtonElement>('button[aria-pressed="true"]')?.focus();
  }

  function closePicker() {
    pickerOpen = false;
    periodButton?.focus();
  }

  function chooseMonth(month: string) {
    app.month = month;
    app.wholeYear = false;
    allYears = false;
    closePicker();
  }

  function chooseWholeYear() {
    app.month = `${pickerYear}-${app.month.slice(5)}`;
    app.wholeYear = true;
    allYears = false;
    closePicker();
  }

  function onPickerKeydown(event: KeyboardEvent) {
    if (event.key !== 'Escape') return;
    event.stopPropagation();
    closePicker();
  }

  function onWindowPointerdown(event: PointerEvent) {
    if (!(event.target instanceof Node)) return;
    if (filtersOpen && !filtersPanel?.contains(event.target) && !filtersButton?.contains(event.target)) filtersOpen = false;
    if (!pickerOpen) return;
    if (picker?.contains(event.target) || periodButton?.contains(event.target)) return;
    closePicker();
  }

  function backToPeriod() {
    allYears = false;
    search = '';
  }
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

<svelte:window onpointerdown={onWindowPointerdown} />

<div class="page">
  <div class="page-head">
    <div class="period">
      <h1>
        <button class="period-button" type="button" bind:this={periodButton} aria-haspopup="dialog" aria-expanded={pickerOpen} title={t('month.picker')} onclick={() => (pickerOpen ? closePicker() : openPicker())}>
          {app.wholeYear ? t('month.year', { year }) : monthLabel(app.month)}
          <Icon name="chevron-down" size={20} stroke={2} />
        </button>
      </h1>
      {#if pickerOpen}
        <div class="picker card" role="dialog" tabindex="-1" aria-label={t('month.picker')} bind:this={picker} onkeydown={onPickerKeydown}>
          <div class="picker-year">
            <button class="btn icon ghost" type="button" aria-label={t('kpi.prev_year')} onclick={() => (pickerYear -= 1)}><Icon name="left" size={18} stroke={2} /></button>
            <strong class="num" aria-live="polite">{pickerYear}</strong>
            <button class="btn icon ghost" type="button" aria-label={t('kpi.next_year')} onclick={() => (pickerYear += 1)}><Icon name="right" size={18} stroke={2} /></button>
          </div>
          <div class="picker-grid">
            {#each pickerMonths as month (month)}
              <button class="chip" type="button" aria-label={monthLabel(month)} aria-pressed={!app.wholeYear && app.month === month} onclick={() => chooseMonth(month)}>{monthShort(month)}</button>
            {/each}
          </div>
          <button class="chip whole" type="button" aria-pressed={app.wholeYear && Number(year) === pickerYear} onclick={chooseWholeYear}>{t('month.whole_year', { year: pickerYear })}</button>
        </div>
      {/if}
    </div>
    <div class="tools">
      <label class="search">
        <Icon name="search" size={18} stroke={2} />
        <input type="search" bind:value={search} placeholder={t('month.search')} aria-label={t('month.search')} />
      </label>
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
    <div class="filters-anchor">
      <button class="chip filters-button" class:active={filterCount > 0} type="button" bind:this={filtersButton} aria-haspopup="dialog" aria-expanded={filtersOpen} aria-controls="transaction-filters" onclick={() => (filtersOpen ? closeFilters() : openFilters())}>
        {filterCount > 0 ? `${t('month.filters')} · ${filterCount}` : t('month.filters')}
        <Icon name="chevron-down" size={16} stroke={2} />
      </button>
      {#if filtersOpen}
        <div class="filters-panel card" id="transaction-filters" role="dialog" tabindex="-1" aria-label={t('month.filters_dialog')} bind:this={filtersPanel} onkeydown={onFiltersKeydown}>
          <div class="panel-head">
            <h2>{t('month.filters_dialog')}</h2>
            <button class="btn icon ghost" type="button" aria-label={t('month.filters_close')} title={t('month.filters_close')} onclick={closeFilters}><Icon name="close" size={18} stroke={2} /></button>
          </div>
          <div class="panel-body">
            {#if showAllYears}
              <p class="muted small">{t('month.filter_dates_all_years')}</p>
            {:else}
              <fieldset>
                <legend>{t('month.filter_dates')}</legend>
                <label class="range">
                  <span class="range-label">{t('month.filter_from')}: <strong class="num">{dateLabel(fromDate)}</strong></span>
                  <input type="range" min="0" max={periodDays - 1} step="1" value={rangeFrom} aria-label={t('month.filter_from')} aria-valuetext={dateLabel(fromDate)} oninput={(e) => {
                      setFrom(Number(e.currentTarget.value));
                      e.currentTarget.value = String(rangeFrom);
                    }} />
                </label>
                <label class="range">
                  <span class="range-label">{t('month.filter_to')}: <strong class="num">{dateLabel(toDate)}</strong></span>
                  <input type="range" min="0" max={periodDays - 1} step="1" value={rangeTo} aria-label={t('month.filter_to')} aria-valuetext={dateLabel(toDate)} oninput={(e) => {
                      setTo(Number(e.currentTarget.value));
                      e.currentTarget.value = String(rangeTo);
                    }} />
                </label>
              </fieldset>
            {/if}
            {#each categoryGroups as g (g.group)}
              <fieldset>
                <legend>{t(groupKeys[g.group])}</legend>
                {#each g.items as item (item.id)}
                  <label class="check"><input type="checkbox" checked={categoryIds.includes(item.id)} onchange={(e) => toggleCategory(item, g.group, e.currentTarget.checked)} /><span>{item.name}</span></label>
                {/each}
              </fieldset>
            {/each}
            {#if accountChoices.length > 0}
              <fieldset>
                <legend>{t('month.filter_accounts')}</legend>
                {#each accountChoices as item (item.id)}
                  <label class="check"><input type="checkbox" checked={accountIds.includes(item.id)} onchange={(e) => toggleAccount(item, e.currentTarget.checked)} /><span>{item.name}</span></label>
                {/each}
              </fieldset>
            {/if}
            {#if categoryGroups.length === 0 && accountChoices.length === 0}
              <p class="muted small">{t('month.filter_nothing')}</p>
            {/if}
          </div>
          <div class="panel-foot">
            <button class="btn" type="button" onclick={clearFilters}>{t('month.filters_clear')}</button>
          </div>
        </div>
      {/if}
    </div>
    <PropertyFilter note="filter.month_note" />
  </div>

  {#if activeChips.length > 0 || filter !== 'all'}
    <div class="active-filters" role="group" aria-label={t('month.active_filters')} bind:this={chipList}>
      {#each activeChips as chip, i (chip.key)}
        <span class="filter-chip">
          <span>{chip.name}</span>
          <button class="chip-remove" type="button" aria-label={t('month.filter_remove', { name: chip.name })} title={t('month.filter_remove', { name: chip.name })} onclick={() => removeChip(i)}><Icon name="close" size={14} stroke={2} /></button>
        </span>
      {/each}
      <button class="link" type="button" onclick={clearFilters}>{t('month.filters_clear')}</button>
    </div>
  {/if}

  <div class="layout">
    <section class="card list" aria-label={t('nav.month')}>
      {#if showAllYears}
        <div class="list-head">
          <h2>{t('month.all_years')}</h2>
          <button class="link" type="button" onclick={backToPeriod}>{t('month.back_to', { period: app.wholeYear ? year : monthLabel(app.month) })}</button>
        </div>
      {/if}
      {#if showTotals && !searchPending && visible.length > 0}
        <p class="totals num" aria-live="polite">{t('month.visible_totals', { income: signedMoney(visibleTotals.income, app.baseCurrency, 2), expenses: signedMoney(-visibleTotals.expenses, app.baseCurrency, 2) })}</p>
      {/if}
      {#if searchPending}
        <div class="empty"></div>
      {:else if query && visible.length === 0 && !showAllYears}
        <div class="empty fallback">
          {#if app.wholeYear}
            <p>{t('month.none_in_year', { year })}</p>
            <button class="link" type="button" onclick={() => (allYears = true)}>{t('month.search_all_years')}</button>
          {:else}
            <p>{t('month.none_in_month', { period: monthInText(app.month) })}</p>
            <button class="link" type="button" onclick={() => (app.wholeYear = true)}>{t('month.search_year', { year })}</button>
          {/if}
          {#if anyFilterOn}<button class="link" type="button" onclick={clearFilters}>{t('month.filters_clear')}</button>{/if}
        </div>
      {:else if !showAllYears && transactions.length === 0}
        <div class="empty">{t(emptyKey())}</div>
      {:else if visible.length === 0 && anyFilterOn && !query}
        <div class="empty fallback">
          <p>{t('month.no_filter_results')}</p>
          <button class="link" type="button" onclick={clearFilters}>{t('month.filters_clear')}</button>
        </div>
      {:else if visible.length === 0}
        <div class="empty">{t('month.no_results')}</div>
      {:else}
        {#if showAllYears && results.length >= searchLimit}
          <p class="limit muted">{t('month.search_limit', { count: searchLimit })}</p>
        {/if}
        {#each months as group (group.month)}
          {#if monthHeadings}<h2 class="month-head">{monthLabel(group.month)}</h2>{/if}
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

    {#if !showAllYears}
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
                  <div class="bar-track thin"><div class="bar-fill" class:over={share > 1} style:width="{Math.min(100, share * 100)}%"></div></div>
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

  .period {
    position: relative;
  }

  .period-button {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 2px 8px;
    margin-left: -8px;
    border: 0;
    border-radius: var(--radius-s);
    background: transparent;
    color: inherit;
    font: inherit;
    cursor: pointer;
  }

  .period-button:hover {
    background: var(--surface-2);
  }

  .period-button:focus-visible {
    outline: 2px solid var(--accent);
  }

  .picker {
    position: absolute;
    top: calc(100% + 8px);
    left: 0;
    z-index: 10;
    width: 280px;
    padding: 12px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    box-shadow: 0 8px 24px rgb(0 0 0 / 0.16);
  }

  .picker-year {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .picker-grid {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 6px;
  }

  .picker-grid .chip {
    padding: 0;
  }

  .whole {
    width: 100%;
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

  .filters-anchor {
    position: relative;
  }

  .filters-button {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }

  .filters-button.active {
    border-color: var(--accent);
    box-shadow: inset 0 0 0 1px var(--accent);
    font-weight: 600;
  }

  .filters-panel {
    position: absolute;
    top: calc(100% + 8px);
    left: 0;
    z-index: 10;
    width: 360px;
    max-width: calc(100vw - 48px);
    max-height: max(260px, calc(100vh - 240px));
    padding: 0;
    display: flex;
    flex-direction: column;
    box-shadow: 0 8px 24px rgb(0 0 0 / 0.16);
  }

  .panel-head,
  .panel-foot {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 8px;
    padding: 10px 16px;
  }

  .panel-head {
    border-bottom: 1px solid var(--line);
  }

  .panel-head h2 {
    margin: 0;
    font-size: 15px;
  }

  .panel-foot {
    border-top: 1px solid var(--line);
    justify-content: flex-end;
  }

  .panel-body {
    overflow-y: auto;
    padding: 12px 16px;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .panel-body p {
    margin: 0;
  }

  fieldset {
    margin: 0;
    padding: 0;
    border: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-width: 0;
  }

  legend {
    padding: 0;
    margin-bottom: 6px;
    font-size: 12px;
    font-weight: 600;
    color: var(--muted);
  }

  .range {
    display: flex;
    flex-direction: column;
    gap: 4px;
    font-size: 13px;
  }

  .range input {
    width: 100%;
  }

  .check {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 13px;
    cursor: pointer;
  }

  .check span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .active-filters {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 8px;
  }

  .filter-chip {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    height: 28px;
    padding: 0 4px 0 12px;
    border-radius: 999px;
    background: var(--accent-soft);
    font-size: 12px;
    max-width: 260px;
  }

  .filter-chip > span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .chip-remove {
    width: 22px;
    height: 22px;
    flex: none;
    display: flex;
    align-items: center;
    justify-content: center;
    border: 0;
    border-radius: 999px;
    background: transparent;
    color: var(--ink);
    cursor: pointer;
  }

  .chip-remove:hover {
    background: var(--surface);
  }

  .chip-remove:focus-visible {
    outline: 2px solid var(--accent);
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
