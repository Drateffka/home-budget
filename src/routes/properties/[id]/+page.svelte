<script lang="ts">
  import FigureColumns from '$lib/components/FigureColumns.svelte';
  import { closeOnBackdrop } from '$lib/backdrop';
  import SaveButton from '$lib/components/SaveButton.svelte';
  import { enterSave } from '$lib/enterSave';
  import { tick } from 'svelte';
  import { page } from '$app/state';
  import { api, type Account, type Asset, type BillCell, type BillFrequency, type BillSchedule, type Category, type Disposal, type PropertyDetail, type ValuePoint } from '$lib/api';
  import { app, periodBounds, refresh, showPropertyTransactions, toastDeleted, transactionDialogOpen } from '$lib/app.svelte';
  import { amountInput, currentMonth, dateLabel, money, moneyShort, monthLabel, monthShort, parseAmount, plainPercent, signedMoney, today } from '$lib/format';
  import { monthlyAverage } from '$lib/averages';
  import { errorText, intlLocale, t } from '$lib/i18n/index.svelte';
  import { amountMask } from '$lib/mask';
  import { pluralKey } from '$lib/vehicles';
  import BillStatus from '$lib/components/BillStatus.svelte';
  import HelpTip from '$lib/components/HelpTip.svelte';
  import Icon from '$lib/components/Icon.svelte';
  import PropertyValuationDialog from '$lib/components/PropertyValuationDialog.svelte';
  import ValueChart from '$lib/components/ValueChart.svelte';
  import { toast } from '$lib/toast.svelte';
  import { ask } from '$lib/confirm.svelte';

  const kinds = ['real_estate', 'other'];
  const frequencies: BillFrequency[] = ['monthly', 'bimonthly', 'quarterly', 'yearly'];

  type BillForm = {
    id: number | null;
    categoryId: number | null;
    frequency: BillFrequency;
    dueDay: number | null;
    graceDays: number | null;
    startMonth: string;
    fixed: boolean;
    amountText: string;
  };

  let asset = $state<Asset | null>(null);
  let detail = $state<PropertyDetail | null>(null);
  let series = $state<{ assetId: number; points: ValuePoint[] } | null>(null);
  let loaded = $state(false);
  let bills = $state<{ assetId: number; items: BillSchedule[] } | null>(null);
  let categories = $state<Category[]>([]);
  let billCells = $state<{ month: string; cells: Map<number, BillCell> } | null>(null);
  let billEditor = $state<BillForm | null>(null);
  let billError = $state('');
  let billAverage = $state<number | null>(null);
  let billCategoryInput: HTMLSelectElement | undefined = $state();
  let billOpener: HTMLElement | null = null;
  let accounts = $state<Account[]>([]);
  let disposer = $state<{ asset: Asset; disposal: Disposal; dateText: string; priceText: string; accountId: number | null; note: string } | null>(null);
  let disposerError = $state('');
  let disposerDateInput: HTMLInputElement | undefined = $state();
  let disposerOpener: HTMLElement | null = null;
  let valuing = $state<Asset | null>(null);
  let valuingOpener: HTMLElement | null = null;
  let heading: HTMLHeadingElement | undefined = $state();

  const enabled = $derived(app.settings.module_properties === '1');
  const assetId = $derived(Number(page.params.id));
  let capexOpen = $state(false);

  function failed(e: unknown) {
    toast.error(errorText(e));
  }

  $effect(() => {
    void app.version;
    const id = assetId;
    if (!enabled) return;
    let current = true;
    api.listAssets(true).then(
      (assets) => {
        if (!current) return;
        asset = assets.find((a) => a.id === id && kinds.includes(a.kind) && a.role !== 'vehicle') ?? null;
        loaded = true;
      },
      (e) => {
        if (current) failed(e);
      },
    );
    return () => {
      current = false;
    };
  });

  $effect(() => {
    void app.version;
    const id = assetId;
    if (!enabled || !Number.isInteger(id)) return;
    let current = true;
    api.assetValueSeries(id, today()).then(
      (points) => {
        if (current) series = { assetId: id, points };
      },
      (e) => {
        if (!current) return;
        series = null;
        failed(e);
      },
    );
    return () => {
      current = false;
    };
  });

  $effect(() => {
    void app.version;
    const id = assetId;
    const month = periodBounds().to;
    if (!enabled || !Number.isInteger(id)) return;
    let current = true;
    api.propertyDetail(id, month).then(
      (result) => {
        if (current) detail = result;
      },
      (e) => {
        if (!current) return;
        detail = null;
        failed(e);
      },
    );
    return () => {
      current = false;
    };
  });

  $effect(() => {
    void app.version;
    const id = assetId;
    const month = app.month;
    if (!enabled || !Number.isInteger(id)) return;
    let current = true;
    api.listBillSchedules(id, month, today()).then(
      (items) => {
        if (current) bills = { assetId: id, items };
      },
      (e) => {
        if (current) failed(e);
      },
    );
    return () => {
      current = false;
    };
  });

  $effect(() => {
    void app.version;
    const month = app.month;
    const id = assetId;
    if (!enabled || !Number.isInteger(id)) return;
    let current = true;
    api.billsBoard(month, 1, today(), id).then(
      (board) => {
        if (current) billCells = { month, cells: new Map(board.rows.map((row) => [row.schedule_id, row.cells[0]])) };
      },
      (e) => {
        if (current) failed(e);
      },
    );
    return () => {
      current = false;
    };
  });

  $effect(() => {
    void app.version;
    if (!enabled) return;
    let current = true;
    api.listCategories().then(
      (items) => {
        if (current) categories = items;
      },
      (e) => {
        if (current) failed(e);
      },
    );
    return () => {
      current = false;
    };
  });

  $effect(() => {
    const id = assetId;
    const scheduleId = billEditor?.id ?? null;
    const categoryId = billEditor?.categoryId ?? null;
    const frequency = billEditor?.frequency;
    const dueDay = wholeNumber(billEditor?.dueDay ?? null);
    const graceDays = wholeNumber(billEditor?.graceDays ?? null);
    const startMonth = billEditor?.startMonth ?? '';
    const month = app.month;
    billAverage = null;
    if (categoryId === null || !frequency || dueDay === null || graceDays === null || !startMonth) return;
    const input = { asset_id: id, category_id: categoryId, frequency, due_day: dueDay, expected_amount: null, grace_days: graceDays, active_from: startMonth };
    let current = true;
    api.billAverage(scheduleId, input, month, today()).then(
      (average) => {
        if (current) billAverage = average;
      },
      () => {},
    );
    return () => {
      current = false;
    };
  });

  const saleAccounts = $derived(accounts.filter((a) => !a.archived && a.type !== 'loan' && !a.paired));
  const saleCurrency = $derived(saleAccounts.find((a) => a.id === disposer?.accountId)?.currency ?? app.baseCurrency);
  const activeBills = $derived(bills && bills.assetId === assetId ? bills.items.filter((b) => b.active_to === null) : []);
  const editedCategoryId = $derived(billEditor && billEditor.id !== null ? (activeBills.find((b) => b.id === billEditor?.id)?.category_id ?? null) : null);
  const billCategories = $derived(
    categories
      .filter((c) => c.scope === 'property' && c.expense_class !== 'capital' && (!c.archived || c.id === editedCategoryId))
      .sort((a, b) => a.name.localeCompare(b.name, intlLocale())),
  );

  const current = $derived(detail && asset && detail.asset_id === asset.id && detail.month === periodBounds().to ? detail : null);
  const rental = $derived(asset?.role === 'rental');
  const incomeRows = $derived(current ? current.rows.filter((r) => r.kind === 'income') : []);
  const costRows = $derived(current ? current.rows.filter((r) => r.kind === 'expense') : []);
  const shownRows = $derived(rental ? incomeRows.length + costRows.length : costRows.length);
  const lastIndex = $derived(current ? current.months.length - 1 : 0);
  const capexCount = $derived(current?.capex_lines.length ?? 0);
  const capexCountText = $derived(t(pluralKey('property.capex_count', capexCount), { count: capexCount }));
  const compareMax = $derived(Math.max(1, ...(current?.comparison ?? []).map((c) => c.average)));

  function toggleCapex() {
    capexOpen = !capexOpen;
  }

  $effect(() => {
    void assetId;
    capexOpen = false;
  });

  function base(minor: number) {
    return moneyShort(minor, app.baseCurrency);
  }

  function cell(minor: number) {
    if (minor === 0) return '–';
    const units = Math.round(Math.abs(minor) / 100).toLocaleString(intlLocale());
    return minor < 0 ? `−${units}` : units;
  }

  function averageOf(total: number, months: string[]) {
    return monthlyAverage(total, months, currentMonth()) ?? 0;
  }

  function signedCell(minor: number) {
    if (minor === 0) return '–';
    return minor > 0 ? `+${cell(minor)}` : cell(minor);
  }

  function amount(minor: number, currency: string) {
    return money(minor, currency, minor % 100 === 0 ? 0 : 2);
  }

  function yieldText(rate: number) {
    return new Intl.NumberFormat(intlLocale(), { style: 'percent', minimumFractionDigits: 1, maximumFractionDigits: 1 }).format(rate);
  }

  function yieldHint(d: PropertyDetail, a: Asset) {
    if (d.value === null || d.value_date === null || d.value_base === 0) return t('property.yield_none');
    if (d.value_base === null) return t('property.yield_no_rate', { currency: a.currency });
    return t('property.yield_hint', { value: amount(d.value, a.currency), date: dateLabel(d.value_date) });
  }

  function showYear(months: string[], index: number) {
    return index === 0 || months[index].endsWith('-01');
  }

  function showMonth(month: string) {
    if (asset) showPropertyTransactions(asset.id, month);
  }

  function billRule(bill: BillSchedule) {
    return t('property.bill_rule', { frequency: t(`property.bill_frequency.${bill.frequency}`), day: bill.due_day });
  }

  function firstFreeCategory() {
    return billCategories.find((c) => !activeBills.some((b) => b.category_id === c.id))?.id ?? billCategories[0]?.id ?? null;
  }

  async function openBill(bill: BillSchedule | null) {
    billOpener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    billError = '';
    billEditor = bill
      ? {
          id: bill.id,
          categoryId: bill.category_id,
          frequency: bill.frequency,
          dueDay: bill.due_day,
          graceDays: bill.grace_days,
          startMonth: bill.active_from.slice(0, 7),
          fixed: bill.expected_amount !== null,
          amountText: amountInput(bill.expected_amount),
        }
      : {
          id: null,
          categoryId: firstFreeCategory(),
          frequency: 'monthly',
          dueDay: 10,
          graceDays: 7,
          startMonth: currentMonth(),
          fixed: false,
          amountText: '',
        };
    await tick();
    billCategoryInput?.focus();
  }

  function closeBill() {
    billEditor = null;
    billOpener?.focus();
    billOpener = null;
  }

  function wholeNumber(value: number | null) {
    return typeof value === 'number' && Number.isInteger(value) ? value : null;
  }

  async function saveBill() {
    if (!billEditor || !asset) return;
    if (billEditor.categoryId === null) {
      billError = t('error.bill_category_invalid');
      return;
    }
    const dueDay = wholeNumber(billEditor.dueDay);
    if (dueDay === null || dueDay < 1 || dueDay > 31) {
      billError = t('error.invalid_due_day');
      return;
    }
    const graceDays = wholeNumber(billEditor.graceDays);
    if (graceDays === null || graceDays < 0 || graceDays > 60) {
      billError = t('error.invalid_grace_days');
      return;
    }
    const expected = billEditor.fixed ? parseAmount(billEditor.amountText.trim()) : null;
    if (billEditor.fixed && (expected === null || expected < 0)) {
      billError = t('error.invalid_expected_amount');
      return;
    }
    if (!billEditor.startMonth) {
      billError = t('error.invalid_date');
      return;
    }
    const input = {
      asset_id: asset.id,
      category_id: billEditor.categoryId,
      frequency: billEditor.frequency,
      due_day: dueDay,
      expected_amount: expected,
      grace_days: graceDays,
      active_from: billEditor.startMonth,
    };
    try {
      if (billEditor.id === null) await api.createBillSchedule(input);
      else await api.updateBillSchedule(billEditor.id, input);
      closeBill();
      toast.success(t('property.bill_saved'));
      refresh();
    } catch (e) {
      billError = errorText(e);
    }
  }

  async function removeBill(bill: BillSchedule) {
    if (bill.in_use && !(await ask({ title: t('confirm.end_bill_title'), message: t('confirm.end_bill_message'), names: { name: bill.category_name }, confirmLabel: t('confirm.end') }))) return;
    try {
      const removed = await api.removeBillSchedule(bill.id, today());
      if (removed.token !== null) toastDeleted(t('property.bill_deleted', { name: bill.category_name }), removed.token);
      else toast.success(t('property.bill_ended', { name: bill.category_name, date: dateLabel(removed.ended ?? today()) }));
      refresh();
    } catch (e) {
      toast.error(errorText(e));
    }
  }

  async function openDisposer(asset: Asset, disposal: Disposal) {
    disposerOpener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    disposerError = '';
    if (disposal === 'sold') {
      try {
        accounts = await api.listAccounts(app.month);
      } catch (e) {
        toast.error(errorText(e));
        return;
      }
    }
    const usable = accounts.filter((a) => !a.archived && a.type !== 'loan' && !a.paired);
    disposer = { asset, disposal, dateText: today(), priceText: '', accountId: usable[0]?.id ?? null, note: '' };
    await tick();
    disposerDateInput?.focus();
  }

  function openValuations(a: Asset) {
    valuingOpener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    valuing = a;
  }

  function closeValuations() {
    valuing = null;
    valuingOpener?.focus();
    valuingOpener = null;
  }

  function closeDisposer() {
    disposer = null;
    disposerOpener?.focus();
    disposerOpener = null;
  }

  async function dispose() {
    if (!disposer) return;
    const sold = disposer.disposal === 'sold';
    if (!disposer.dateText) {
      disposerError = t('error.invalid_date');
      return;
    }
    const price = sold ? parseAmount(disposer.priceText.trim()) : null;
    if (sold && (price === null || price < 0)) {
      disposerError = t('error.invalid_sale_price');
      return;
    }
    if (sold && disposer.accountId === null) {
      disposerError = t('error.account_required');
      return;
    }
    const { asset } = disposer;
    try {
      await api.disposeProperty(
        asset.id,
        { disposal: disposer.disposal, date: disposer.dateText, price, account_id: sold ? disposer.accountId : null, note: disposer.note },
        today(),
      );
      disposer = null;
      disposerOpener = null;
      toast.success(t(sold ? 'properties.sold_done' : 'properties.handed_over_done', { name: asset.name }));
      refresh();
      await tick();
      heading?.focus();
    } catch (e) {
      disposerError = errorText(e);
    }
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key !== 'Escape' || transactionDialogOpen()) return;
    if (billEditor) {
      event.preventDefault();
      closeBill();
    } else if (disposer) {
      event.preventDefault();
      closeDisposer();
    }
  }

  function disposalStatus(a: Asset) {
    const date = a.disposed_on ? dateLabel(a.disposed_on) : '';
    if (a.disposal === 'sold') return t('property.status.sold', { date, price: amount(a.sale_price ?? 0, a.sale_currency ?? app.baseCurrency) });
    return t('property.status.handed_over', { date });
  }

  function purchase(a: Asset) {
    const parts = [a.purchase_date ? dateLabel(a.purchase_date) : null, a.purchase_price === null ? null : amount(a.purchase_price, a.currency)];
    const details = parts.filter((part) => part !== null).join(' · ');
    return details ? t('properties.purchased', { details }) : '';
  }
</script>

<svelte:window onkeydown={onKeydown} />

<div class="page">
  <a class="back" href="/properties"><Icon name="left" size={16} />{t('property.back')}</a>

  {#if !enabled}
    <div class="card notice">
      <p>{t('properties.module_off')}</p>
      <a class="btn" href="/settings">{t('properties.open_settings')}</a>
    </div>
  {:else if loaded && !asset}
    <div class="card notice"><p>{t('property.not_found')}</p></div>
  {:else if asset}
    <div class="page-head">
      <div class="title">
        <h1 tabindex="-1" bind:this={heading}>{asset.name}</h1>
        <span class="muted meta">
          {t(`properties.role.${asset.role}`)}{asset.property_type_name ? ` · ${asset.property_type_name}` : ''}{asset.notes ? ` · ${asset.notes}` : ''}{purchase(asset) ? ` · ${purchase(asset)}` : ''}
        </span>
        {#if asset.archived}
          <p class="disposal-status">
            <strong>{disposalStatus(asset)}</strong>
            {#if asset.disposal_note}<span class="muted">{asset.disposal_note}</span>{/if}
          </p>
        {/if}
        {#if current}
          <p class="period">
            <strong>{t('property.period', { from: monthLabel(current.months[0]), to: monthLabel(current.months[lastIndex]) })}</strong>
          </p>
        {/if}
      </div>
      <div class="head-actions">
        {#if !asset.disposal}<button class="btn" type="button" onclick={() => asset && openValuations(asset)}>{t('investments.update_value')}</button>{/if}
        <a class="btn" href="/month" onclick={() => showMonth(app.month)}><Icon name="month" size={18} stroke={2} />{t('property.show_transactions')}</a>
      </div>
    </div>

    {#if current?.gain}
      {@const gain = current.gain}
      <section class="cards" aria-label={t('property.value_and_gain')}>
        <div class="card stat">
          <span class="muted">{gain.realised ? t('property.sale_price') : t('property.value')}</span>
          <strong class="num">{amount(gain.value, asset.currency)}</strong>
          {#if !gain.realised && asset.value_date}<span class="muted small">{t('property.value_as_of', { date: dateLabel(asset.value_date) })}</span>{/if}
        </div>
        <div class="card stat">
          <span class="muted">{t('property.cost_basis')}</span>
          <strong class="num">{amount(gain.cost_basis, asset.currency)}</strong>
          {#if gain.outlays !== 0}<span class="muted small">{t('property.cost_basis_sub', { price: amount(gain.purchase_price, asset.currency), outlays: amount(gain.outlays, asset.currency) })}</span>{/if}
        </div>
        <div class="card stat">
          <span class="muted">{gain.realised ? t('property.gain_on_sale') : t('property.gain')}</span>
          <strong class="num" class:income={gain.gain > 0} class:expense={gain.gain < 0}>{signedMoney(gain.gain, asset.currency)}</strong>
          {#if gain.gain_rate !== null}<span class="muted small">{t('property.gain_rate', { rate: plainPercent(gain.gain_rate) })}</span>{/if}
        </div>
      </section>
    {/if}

    {#if series && series.assetId === asset.id && series.points.length >= 2}
      <ValueChart points={series.points} currency={asset.currency} />
    {/if}

    {#if current}
      <section class="cards" aria-label={t('property.summary')}>
        {#if rental}
          <div class="card stat">
            <span class="muted">{t('property.income')}</span>
            <strong class="num income">{base(current.totals.income)}</strong>
            <span class="muted small">{t('property.income_hint', { amount: base(Math.round(current.totals.income / 12)) })}</span>
          </div>
          <div class="card stat">
            <span class="muted">{t('property.costs')}</span>
            <strong class="num expense">{base(current.totals.costs)}</strong>
            <span class="muted small">{t('property.costs_hint')}</span>
          </div>
          <div class="card stat">
            <span class="muted">{t('property.result')}</span>
            <strong class="num" class:income={current.totals.result > 0} class:expense={current.totals.result < 0}>{signedMoney(current.totals.result, app.baseCurrency)}</strong>
          </div>
          <div class="card stat">
            <span class="muted">{t('property.yield')}</span>
            <strong class="num">{current.yield_rate === null ? '–' : yieldText(current.yield_rate)}</strong>
            <span class="muted small">{yieldHint(current, asset)}</span>
          </div>
        {:else}
          <div class="card stat">
            <span class="muted">{t('property.month_cost', { month: monthLabel(current.months[lastIndex]) })}</span>
            <strong class="num expense">{base(current.costs[lastIndex])}</strong>
          </div>
          <div class="card stat">
            <span class="muted">{t('property.average')}</span>
            <strong class="num">{monthlyAverage(current.totals.costs, current.months, currentMonth()) === null ? '–' : base(averageOf(current.totals.costs, current.months))}</strong>
          </div>
          <div class="card stat">
            <span class="muted">{t('property.total_costs')}</span>
            <strong class="num">{base(current.totals.costs)}</strong>
            <span class="muted small">{t('property.costs_hint')}</span>
          </div>
          {#if !current.gain}
            <div class="card stat">
              <span class="muted">{t('property.value')}</span>
              <strong class="num">{current.value === null ? '–' : amount(current.value, asset.currency)}</strong>
              <span class="muted small">{current.value_date ? t('property.value_hint', { date: dateLabel(current.value_date) }) : t('property.value_none')}</span>
            </div>
          {/if}
        {/if}
      </section>

      <section class="card section" aria-labelledby="property-matrix-title">
        <div class="section-head">
          <h2 id="property-matrix-title">{rental ? t('property.matrix_rental') : t('property.matrix_own_use')}</h2>
        </div>
        {#if shownRows === 0}
          <p class="muted empty-note">{t('property.matrix_empty')}</p>
        {:else}
          <div class="matrix-scroll">
            <table class="matrix figures" aria-labelledby="property-matrix-title">
              <FigureColumns months={current.months.length} />
              <thead>
                <tr>
                  <th scope="col" class="sticky">{t('property.category')}</th>
                  {#each current.months as month, i (month)}
                    <th scope="col" class="num-col">
                      <a class="month-link" href="/month" title={t('property.show_month', { month: monthLabel(month) })} aria-label={t('property.show_month', { month: monthLabel(month) })} onclick={() => showMonth(month)}>
                        <span aria-hidden="true">{monthShort(month)}{#if showYear(current.months, i)}<small>{month.slice(0, 4)}</small>{/if}</span>
                        <span class="visually-hidden">{monthLabel(month)}</span>
                      </a>
                    </th>
                  {/each}
                  <th scope="col" class="num-col total-col summary-cell">{t('property.total')}</th>
                  <th scope="col" class="num-col total-col summary-cell">{t('common.average')}</th>
                </tr>
              </thead>
              <tbody>
                {#if rental}
                  {#each incomeRows as row (row.category_id)}
                    <tr>
                      <th scope="row" class="sticky">{row.name}</th>
                      {#each row.values as value, i (current.months[i])}<td class="num num-col income">{cell(value)}</td>{/each}
                      <td class="num num-col total-col summary-cell income">{cell(row.total)}</td>
                      <td class="num num-col total-col summary-cell income">{cell(averageOf(row.total, current.months))}</td>
                    </tr>
                  {/each}
                  {#if incomeRows.length > 0}
                    <tr class="subtotal">
                      <th scope="row" class="sticky summary-cell">{t('property.income_total')}</th>
                      {#each current.income as value, i (current.months[i])}<td class="num num-col summary-cell">{cell(value)}</td>{/each}
                      <td class="num num-col total-col summary-cell">{cell(current.totals.income)}</td>
                      <td class="num num-col total-col summary-cell">{cell(averageOf(current.totals.income, current.months))}</td>
                    </tr>
                  {/if}
                {/if}
                {#each costRows as row (row.category_id)}
                  <tr>
                    <th scope="row" class="sticky">{row.name}</th>
                    {#each row.values as value, i (current.months[i])}<td class="num num-col">{cell(value)}</td>{/each}
                    <td class="num num-col total-col summary-cell">{cell(row.total)}</td>
                    <td class="num num-col total-col summary-cell">{cell(averageOf(row.total, current.months))}</td>
                  </tr>
                {/each}
                <tr class="subtotal" class:final={!rental}>
                  <th scope="row" class="sticky summary-cell">{rental ? t('property.costs_total') : t('property.cost_of_living_row')}</th>
                  {#each current.costs as value, i (current.months[i])}<td class="num num-col expense summary-cell">{cell(value)}</td>{/each}
                  <td class="num num-col total-col summary-cell expense">{cell(current.totals.costs)}</td>
                  <td class="num num-col total-col summary-cell expense">{cell(averageOf(current.totals.costs, current.months))}</td>
                </tr>
                {#if rental}
                  <tr class="subtotal final">
                    <th scope="row" class="sticky summary-cell">{t('property.result_row')}</th>
                    {#each current.result as value, i (current.months[i])}
                      <td class="num num-col summary-cell" class:income={value > 0} class:expense={value < 0}>{signedCell(value)}</td>
                    {/each}
                    <td class="num num-col total-col summary-cell" class:income={current.totals.result > 0} class:expense={current.totals.result < 0}>{signedCell(current.totals.result)}</td>
                    <td class="num num-col total-col summary-cell" class:income={current.totals.result > 0} class:expense={current.totals.result < 0}>{signedCell(averageOf(current.totals.result, current.months))}</td>
                  </tr>
                {/if}
              </tbody>
            </table>
          </div>
        {/if}
      </section>

      <div class="columns">
        <section class="card capex" class:open={capexOpen} aria-labelledby="property-capex-title">
          <div class="capex-head">
            <h2 id="property-capex-title">
              <button class="capex-toggle" type="button" aria-expanded={capexOpen} aria-controls="property-capex-body" aria-describedby="property-capex-count" onclick={toggleCapex}>{t('property.capex_title')}</button>
            </h2>
            <HelpTip text={t('property.capex_help')} />
            <button class="capex-toggle rest" type="button" tabindex="-1" aria-hidden="true" onclick={toggleCapex}>
              <span class="count muted" id="property-capex-count">
                {capexCountText}{#if capexCount > 0}{' · '}<span class="num">{base(current.totals.capex)}</span>{/if}
              </span>
              <span class="chevron"><Icon name="chevron-down" size={18} /></span>
            </button>
          </div>
          {#if capexOpen}
            <div class="capex-body" id="property-capex-body">
              {#if current.capex_lines.length === 0}
                <p class="muted empty-note">{t('property.capex_empty')}</p>
              {:else}
                <table class="list" aria-labelledby="property-capex-title">
                  <thead>
                    <tr>
                      <th scope="col">{t('property.date')}</th>
                      <th scope="col">{t('property.description')}</th>
                      <th scope="col" class="num-col">{t('property.amount')}</th>
                    </tr>
                  </thead>
                  <tbody>
                    {#each current.capex_lines as line, i (`${line.transaction_id}-${i}`)}
                      <tr>
                        <td class="num">{dateLabel(line.date)}</td>
                        <th scope="row">
                          <span class="line-name">{line.description || line.category}</span>
                          {#if line.description}<span class="muted small block">{line.category}</span>{/if}
                          {#if line.increases_value}<span class="badge"><Icon name="up" size={12} stroke={2.5} />{t('property.increases_value')}</span>{/if}
                        </th>
                        <td class="num num-col">{base(line.amount)}</td>
                      </tr>
                    {/each}
                  </tbody>
                  <tfoot>
                    <tr>
                      <th scope="row" colspan="2">{t('property.total')}</th>
                      <td class="num num-col strong">{base(current.totals.capex)}</td>
                    </tr>
                  </tfoot>
                </table>
              {/if}
            </div>
          {/if}
        </section>

        <section class="card section compare" aria-labelledby="property-compare-title">
          <div class="section-head">
            <h2 id="property-compare-title">{t('property.compare_title')}</h2>
          </div>
          <table class="list" aria-labelledby="property-compare-title">
            <thead>
              <tr>
                <th scope="col">{t('property.compare_property')}</th>
                <th scope="col" class="num-col">{t('property.compare_average')}</th>
                <th scope="col" class="num-col">{t('property.compare_total')}</th>
              </tr>
            </thead>
            <tbody>
              {#each current.comparison as row (row.asset_id)}
                {@const self = row.asset_id === current.asset_id}
                <tr class:self>
                  <th scope="row">
                    {#if self}
                      <span class="line-name">{row.name}</span><span class="visually-hidden"> {t('property.this_one')}</span>
                    {:else}
                      <a class="line-name" href="/properties/{row.asset_id}">{row.name}</a>
                    {/if}
                    <span class="muted small block">{t(`properties.role.${row.role}`)}</span>
                    <span class="bar" aria-hidden="true"><span style:width="{Math.max(0, Math.round((row.average / compareMax) * 100))}%"></span></span>
                  </th>
                  <td class="num num-col">{base(row.average)}</td>
                  <td class="num num-col">{base(row.costs)}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        </section>

        <section class="card section bills" aria-labelledby="property-bills-title">
          <div class="section-head">
            <h2 id="property-bills-title">{t('property.bills_title')}</h2>
          </div>
          {#if activeBills.length === 0}
            <p class="muted empty-note">{t('property.bills_empty')}</p>
          {:else}
            <table class="list" aria-labelledby="property-bills-title">
              <thead>
                <tr>
                  <th scope="col">{t('property.bills_bill')}</th>
                  <th scope="col" class="num-col">{t('property.bills_expected')}</th>
                  <th scope="col" class="status-col">{t('property.bills_status')}</th>
                  <th scope="col" class="actions-col"><span class="visually-hidden">{t('property.bills_actions')}</span></th>
                </tr>
              </thead>
              <tbody>
                {#each activeBills as bill (bill.id)}
                  <tr>
                    <th scope="row">
                      <span class="line-name">{bill.category_name}</span>
                      <span class="muted small block">{billRule(bill)}</span>
                      {#if bill.recurring.length > 0}
                        <span class="small block paid-by">{t('property.bill_paid_by', { names: bill.recurring.map((r) => r.description || bill.category_name).join(', ') })}</span>
                      {/if}
                    </th>
                    <td class="num num-col">
                      {#if bill.expected_amount === null}
                        <span class="strong">≈ {base(bill.expected)}</span>
                        <span class="muted small block">{t('property.bill_average_short')}</span>
                      {:else}
                        <span class="strong">{amount(bill.expected_amount, app.baseCurrency)}</span>
                      {/if}
                    </td>
                    <td class="status-col">
                      {#if billCells?.month === app.month}
                        {@const cell = billCells.cells.get(bill.id)}
                        <BillStatus status={cell?.status ?? 'none'} />
                        {#if cell?.due_date}<span class="muted small block">{t('dashboard.bills_due', { date: dateLabel(cell.due_date) })}</span>{/if}
                      {/if}
                    </td>
                    <td class="actions-col">
                      <div class="row-actions">
                        <button class="btn ghost icon-btn" type="button" aria-label={t('property.bill_edit_named', { name: bill.category_name })} title={t('common.edit')} onclick={() => openBill(bill)}><Icon name="edit" size={16} /></button>
                        <button class="btn ghost icon-btn" type="button" aria-label={t('property.bill_remove_named', { name: bill.category_name })} title={t('common.delete')} onclick={() => removeBill(bill)}><Icon name="trash" size={16} /></button>
                      </div>
                    </td>
                  </tr>
                {/each}
              </tbody>
            </table>
          {/if}
          {#if !asset.archived}
            <button class="btn add-bill" type="button" onclick={() => openBill(null)}><Icon name="plus" size={18} stroke={2} />{t('property.bills_add')}</button>
          {/if}
        </section>
      </div>
    {/if}
    {#if !asset.archived}
      {@const shown = asset}
      <div class="disposal-actions">
        <button class="btn sell" type="button" onclick={() => openDisposer(shown, 'sold')}><Icon name="income" size={18} stroke={2} />{t('properties.sell_title')}</button>
        <button class="btn hand-over" type="button" onclick={() => openDisposer(shown, 'handed_over')}><Icon name="export" size={18} stroke={2} />{t('properties.hand_over_title')}</button>
      </div>
    {/if}
  {/if}
</div>

{#if billEditor}
  <div class="scrim" role="presentation" {...closeOnBackdrop(closeBill)}>
    <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="bill-dialog-title">
      <form use:enterSave onsubmit={(e) => { e.preventDefault(); saveBill(); }}>
        <h2 id="bill-dialog-title">{t(billEditor.id === null ? 'property.bill_new' : 'property.bill_edit', { name: asset?.name ?? '' })}</h2>
        <div class="category-row">
          <div class="field">
            <label for="bill-category">{t('property.bill_category')}</label>
            <select class="input" id="bill-category" bind:this={billCategoryInput} bind:value={billEditor.categoryId} required>
              {#each billCategories as category (category.id)}<option value={category.id}>{category.name}</option>{/each}
            </select>
          </div>
          <label class="field"><span class="with-help">{t('property.bill_grace')}<HelpTip text={t('property.bill_grace_hint')} /></span><input class="input num" type="number" min="0" max="60" step="1" inputmode="numeric" bind:value={billEditor.graceDays} required aria-label={t('property.bill_grace')} /></label>
        </div>
        {#if billCategories.length === 0}<p class="muted small form-hint">{t('property.bill_no_categories')}</p>{/if}
        <div class="three">
          <label class="field">{t('property.bill_frequency')}
            <select class="input" bind:value={billEditor.frequency}>
              {#each frequencies as frequency (frequency)}<option value={frequency}>{t(`property.bill_frequency.${frequency}`)}</option>{/each}
            </select>
          </label>
          <label class="field"><span class="with-help">{t('property.bill_due_day')}<HelpTip text={t('property.bill_dates_hint')} /></span><input class="input num" type="number" min="1" max="31" step="1" inputmode="numeric" bind:value={billEditor.dueDay} required aria-label={t('property.bill_due_day')} /></label>
          <label class="field">{t('property.bill_start')}<input class="input" type="month" bind:value={billEditor.startMonth} required /></label>
        </div>
        <fieldset class="amount-mode" aria-labelledby="bill-amount-legend">
          <legend class="with-help"><span id="bill-amount-legend">{t('property.bill_amount')}</span><HelpTip text={t('property.bill_average_hint', { month: monthLabel(app.month) })} /></legend>
          <label class="radio">
            <input type="radio" name="bill-amount-mode" value={false} bind:group={billEditor.fixed} />
            {billAverage === null || billAverage === 0 ? t('property.bill_amount_average_none') : t('property.bill_amount_average', { amount: `≈ ${base(billAverage)}` })}
          </label>
          <label class="radio">
            <input type="radio" name="bill-amount-mode" value={true} bind:group={billEditor.fixed} />
            {t('property.bill_amount_fixed')}
          </label>
          {#if billEditor.fixed}
            <label class="field">{t('property.bill_amount_value', { currency: app.baseCurrency })}<input class="input num" bind:value={billEditor.amountText} use:amountMask inputmode="decimal" required /></label>
          {/if}
        </fieldset>
        {#if billError}<p class="error" role="alert">{billError}</p>{/if}
        <div class="dialog-actions" data-dialog-footer>
          <button class="btn" type="button" onclick={closeBill}>{t('common.cancel')}</button>
          <SaveButton />
        </div>
      </form>
    </div>
  </div>
{/if}

{#if disposer}
  {@const sold = disposer.disposal === 'sold'}
  <div class="scrim" role="presentation" {...closeOnBackdrop(closeDisposer)}>
    <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="disposal-dialog-title">
      <form use:enterSave onsubmit={(e) => { e.preventDefault(); dispose(); }}>
        <h2 id="disposal-dialog-title">{t(`properties.disposal_title.${disposer.disposal}`, { name: disposer.asset.name })}</h2>
        {#if sold}
          <div class="two">
            <label class="field">{t('properties.disposal.sale_date')}<input class="input" type="date" bind:this={disposerDateInput} bind:value={disposer.dateText} max={today()} required /></label>
            <label class="field">{t('properties.disposal.price', { currency: saleCurrency })}<input class="input num" bind:value={disposer.priceText} use:amountMask inputmode="decimal" required /></label>
          </div>
          <label class="field">{t('properties.disposal.account')}
            <select class="input" bind:value={disposer.accountId} required>
              {#each saleAccounts as account (account.id)}<option value={account.id}>{account.name} · {account.currency}</option>{/each}
            </select>
          </label>
        {:else}
          <label class="field">{t('properties.disposal.hand_over_date')}<input class="input" type="date" bind:this={disposerDateInput} bind:value={disposer.dateText} max={today()} required /></label>
        {/if}
        <label class="field">{t('properties.disposal.note')}<input class="input" bind:value={disposer.note} maxlength="200" /></label>
        {#if disposerError}<p class="error" role="alert">{disposerError}</p>{/if}
        <div class="dialog-actions" data-dialog-footer>
          <button class="btn" type="button" onclick={closeDisposer}>{t('common.cancel')}</button>
          <SaveButton label={t(sold ? 'properties.sell' : 'properties.hand_over')} />
        </div>
      </form>
    </div>
  </div>
{/if}


{#if valuing}
  <PropertyValuationDialog asset={valuing} onclose={closeValuations} />
{/if}

<style>
  .back {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    align-self: flex-start;
    font-size: 13px;
    font-weight: 600;
    color: var(--accent-ink);
    text-decoration: none;
  }

  .back:hover {
    text-decoration: underline;
  }

  .head-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    align-items: center;
  }

  .head-actions > .btn {
    text-decoration: none;
  }

  .month-link {
    color: inherit;
    text-decoration: none;
  }

  .month-link:hover {
    color: var(--accent-ink);
    text-decoration: underline;
  }

  .title {
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
  }

  .title h1 {
    overflow-wrap: anywhere;
  }

  .meta {
    font-size: 13px;
    overflow-wrap: anywhere;
  }

  .disposal-status {
    margin: 2px 0 0;
    display: flex;
    flex-wrap: wrap;
    gap: 4px 10px;
    font-size: 13px;
    color: var(--accent-ink);
  }

  .disposal-status .muted {
    overflow-wrap: anywhere;
  }

  .period {
    margin: 6px 0 0;
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    column-gap: 10px;
    font-size: 14px;
  }

  .notice {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    flex-wrap: wrap;
  }

  .notice p {
    margin: 0;
  }

  .notice a {
    text-decoration: none;
  }

  .cards {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(150px, 1fr));
    gap: 12px;
  }

  .stat {
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
    container-type: inline-size;
  }

  .stat strong {
    font-size: clamp(16px, 13cqi, 22px);
    white-space: normal;
    overflow-wrap: anywhere;
  }

  .small {
    font-size: 12px;
  }

  .block {
    display: block;
  }

  .paid-by {
    color: var(--accent-ink);
  }

  .section {
    display: flex;
    flex-direction: column;
    gap: 10px;
    min-width: 0;
  }

  .section-head {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    gap: 12px;
    flex-wrap: wrap;
  }

  .section-head h2 {
    font-size: 16px;
  }

  .capex {
    align-self: start;
    padding: 0;
    min-width: 0;
    container-type: inline-size;
  }

  .compare {
    align-self: start;
  }

  .capex-head {
    display: flex;
    align-items: center;
    gap: 6px;
    min-height: 52px;
    padding-right: 12px;
  }

  .capex-head h2 .capex-toggle {
    min-height: 24px;
  }

  .capex-head h2 {
    display: flex;
    align-self: stretch;
    font-size: 16px;
  }

  .capex-toggle {
    padding: 0 0 0 18px;
    border: 0;
    background: transparent;
    color: var(--ink);
    font: inherit;
    font-weight: 600;
    text-align: left;
    cursor: pointer;
    border-radius: var(--radius) 0 0 var(--radius);
  }

  .capex-toggle:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: -2px;
  }

  .capex-toggle.rest {
    flex: 1;
    align-self: stretch;
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 12px;
    min-width: 0;
    padding: 0;
    font-size: 13px;
    font-weight: 400;
  }

  .count {
    min-width: 0;
    white-space: nowrap;
  }

  @container (max-width: 420px) {
    .capex-head {
      flex-wrap: wrap;
      padding-top: 14px;
    }

    .capex-toggle.rest {
      flex-basis: 100%;
      justify-content: space-between;
      min-height: 34px;
      padding-left: 18px;
      border-radius: 0 0 var(--radius) var(--radius);
    }
  }

  .chevron {
    display: flex;
    color: var(--muted);
    transition: transform 0.15s;
  }

  .open .chevron {
    transform: rotate(180deg);
  }

  .capex-body {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 14px 18px 18px;
    border-top: 1px solid var(--line);
  }

  .empty-note {
    margin: 0;
    line-height: 1.5;
    font-size: 14px;
  }

  .matrix-scroll {
    position: relative;
    overflow-x: auto;
    margin: 0 -8px;
  }

  .matrix-scroll:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }

  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 13px;
  }

  thead th {
    padding: 8px;
    text-align: left;
    font-size: 12px;
    font-weight: 600;
    color: var(--muted);
    vertical-align: bottom;
  }

  thead th small {
    display: block;
    font-size: 10px;
    font-weight: 500;
  }

  tbody tr,
  tfoot tr {
    border-top: 1px solid var(--line);
  }

  tbody th,
  tbody td,
  tfoot th,
  tfoot td {
    padding: 8px;
    vertical-align: middle;
  }

  tbody th,
  tfoot th {
    text-align: left;
    font-weight: 500;
  }

  .matrix th.sticky {
    position: sticky;
    left: 0;
    z-index: 1;
    background: var(--surface);
    min-width: 130px;
    max-width: 180px;
    overflow-wrap: anywhere;
  }

  .matrix td {
    min-width: 52px;
  }

  .matrix .total-col {
    font-weight: 700;
    padding-left: 12px;
  }

  .final {
    border-top: 2px solid var(--line);
  }

  .num {
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }

  .num-col {
    text-align: right;
  }

  .badge {
    display: flex;
    width: fit-content;
    align-items: center;
    gap: 4px;
    padding: 3px 8px;
    border-radius: 999px;
    font-size: 11px;
    font-weight: 700;
    background: var(--accent-soft);
    color: var(--accent-ink);
    white-space: nowrap;
    margin-top: 4px;
  }

  .strong {
    font-weight: 700;
  }

  .columns {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(max(300px, calc((100% - 16px) / 2)), 1fr));
    gap: 16px;
  }

  .list thead th:first-child,
  .list tbody > tr > :first-child,
  .list tfoot th {
    padding-left: 0;
  }

  .list .num-col:last-child {
    padding-right: 0;
  }

  .line-name {
    font-weight: 600;
    overflow-wrap: anywhere;
  }

  a.line-name {
    color: var(--ink);
    text-decoration: underline;
    text-decoration-color: var(--line);
    text-underline-offset: 3px;
  }

  a.line-name:hover {
    color: var(--accent-ink);
  }

  .self .line-name {
    color: var(--accent-ink);
  }

  .bar {
    display: block;
    height: 6px;
    margin-top: 6px;
    border-radius: 3px;
    background: var(--surface-2);
    overflow: hidden;
  }

  .bar span {
    display: block;
    height: 100%;
    border-radius: 3px;
    background: color-mix(in srgb, var(--accent) 45%, var(--surface));
  }

  .self .bar span {
    background: var(--accent);
  }

  .actions-col {
    width: 1%;
    white-space: nowrap;
  }

  .list .actions-col:last-child {
    padding-right: 0;
  }

  .row-actions {
    display: flex;
    justify-content: flex-end;
    gap: 2px;
  }

  .icon-btn {
    width: 34px;
    height: 34px;
    padding: 0;
    justify-content: center;
  }

  .add-bill {
    align-self: flex-start;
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
    padding: 24px;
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
  }

  .dialog form {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .dialog h2 {
    font-size: 20px;
    overflow-wrap: anywhere;
  }

  .three {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 12px;
  }

  .form-hint {
    margin: -6px 0 0;
    line-height: 1.5;
  }

  .amount-mode {
    margin: 0;
    padding: 0;
    border: 0;
    display: flex;
    flex-direction: column;
    gap: 10px;
    min-width: 0;
  }

  .amount-mode legend {
    padding: 0 0 4px;
    font-size: 13px;
    font-weight: 600;
  }

  .radio {
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: 14px;
    cursor: pointer;
  }

  .radio input {
    width: 18px;
    height: 18px;
    margin: 0;
    flex: none;
    accent-color: var(--accent);
  }

  .category-row {
    display: grid;
    grid-template-columns: minmax(0, 2fr) minmax(0, 1fr);
    align-items: end;
    gap: 12px;
  }

  .bills {
    grid-column: 1 / -1;
  }

  .two {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 12px;
  }

  .title h1:focus {
    outline: none;
  }

  .title h1:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }

  .disposal-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 12px;
    padding-top: 20px;
    border-top: 1px solid var(--line);
  }

  .btn.sell {
    background: var(--bad-bg);
    border-color: var(--bad-bg);
    color: var(--bad-fg);
  }

  .btn.hand-over {
    background: var(--ink);
    border-color: var(--ink);
    color: var(--bg);
  }

  .btn.sell:hover:not(:disabled),
  .btn.hand-over:hover:not(:disabled) {
    border-color: var(--ink);
    filter: brightness(1.08);
  }

  .dialog-actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }

  .status-col {
    white-space: nowrap;
  }

  .visually-hidden {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip: rect(0 0 0 0);
    white-space: nowrap;
  }
</style>
