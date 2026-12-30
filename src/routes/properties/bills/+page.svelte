<script lang="ts">
  import FigureColumns from '$lib/components/FigureColumns.svelte';
  import { tick } from 'svelte';
  import { api, type BillCell, type BillHistoryPayment, type BillPayment, type BillsBoard, type BillsBoardRow, type BillStatus as Status } from '$lib/api';
  import { app, billsFilter, matchesProperty, openQuickAdd, refresh, transactionDialogOpen } from '$lib/app.svelte';
  import BillStatus from '$lib/components/BillStatus.svelte';
  import BillTrend from '$lib/components/BillTrend.svelte';
  import Icon from '$lib/components/Icon.svelte';
  import PropertyFilter from '$lib/components/PropertyFilter.svelte';
  import PropertyTabs from '$lib/components/PropertyTabs.svelte';
  import { monthlyAverage } from '$lib/averages';
  import { currentMonth, dateLabel, moneyShort, monthLabel, monthShort, today } from '$lib/format';
  import { errorText, intlLocale, t } from '$lib/i18n/index.svelte';
  import { toast } from '$lib/toast.svelte';

  type Filter = 'all' | 'missing' | 'unusual';
  type Item = { key: string; name: string; assetId: number; assetName: string; categoryId: number; bill: BillsBoardRow | null; amounts: number[] };
  type Group = { assetId: number; assetName: string; items: Item[]; totals: number[] };

  const periods = 6;

  let board = $state<BillsBoard | null>(null);
  let filter = $state<Filter>('all');
  let selected = $state<{ scheduleId: number; month: string } | null>(null);
  let busy = $state(false);
  let detailsHeading = $state<HTMLHeadingElement | null>(null);
  let history = $state<{ assetId: number; categoryId: number; bill: string; property: string } | null>(null);
  let historyPayments = $state<BillHistoryPayment[] | null>(null);
  let historyHeading = $state<HTMLHeadingElement | null>(null);

  const enabled = $derived(app.settings.module_properties === '1');
  const assetId = $derived(billsFilter());

  $effect(() => {
    void app.version;
    const month = app.month;
    if (!enabled) return;
    let current = true;
    api.billsBoard(month, periods, today()).then(
      (result) => {
        if (current) board = result;
      },
      (e) => {
        if (!current) return;
        board = null;
        toast.error(errorText(e));
      },
    );
    return () => {
      current = false;
    };
  });

  $effect(() => {
    void app.version;
    const chosen = history;
    if (!chosen) {
      historyPayments = null;
      return;
    }
    let current = true;
    api.billHistory(chosen.assetId, chosen.categoryId, today()).then(
      (result) => {
        if (current) historyPayments = result;
      },
      (e) => {
        if (current) toast.error(errorText(e));
      },
    );
    return () => {
      current = false;
    };
  });

  const rows = $derived((board?.rows ?? []).filter((row) => matchesProperty(assetId, row.asset_id)));
  const months = $derived(board?.months ?? []);
  const problemLimit = 4;
  let problemsExpanded = $state(false);
  const problems = $derived((board?.problems ?? []).filter((problem) => matchesProperty(assetId, problem.asset_id)));
  const visibleProblems = $derived(problemsExpanded ? problems : problems.slice(0, problemLimit));

  async function acknowledgeProblems() {
    if (busy || problems.length === 0) return;
    busy = true;
    try {
      await api.acknowledgeBillProblems(problems.map(({ schedule_id, month, status }) => ({ schedule_id, month, status })));
      problemsExpanded = false;
      toast.success(t('bills.ack_done'));
      refresh();
    } catch (e) {
      toast.error(errorText(e));
    } finally {
      busy = false;
    }
  }
  const has = (row: BillsBoardRow, status: Status) => row.cells.some((cell) => cell.status === status);
  const items = $derived<Item[]>([
    ...rows.map((row) => ({ key: `s${row.schedule_id}`, name: row.category_name, assetId: row.asset_id, assetName: row.asset_name, categoryId: row.category_id, bill: row, amounts: row.amounts })),
    ...(board?.paid ?? [])
      .filter((line) => matchesProperty(assetId, line.asset_id))
      .map((line) => ({ key: `c${line.asset_id}-${line.category_id}`, name: line.category_name, assetId: line.asset_id, assetName: line.asset_name, categoryId: line.category_id, bill: null, amounts: line.amounts })),
  ]);
  const groups = $derived.by(() => {
    const byAsset = new Map<number, Group>();
    for (const item of items) {
      const group = byAsset.get(item.assetId) ?? { assetId: item.assetId, assetName: item.assetName, items: [], totals: months.map(() => 0) };
      group.items.push(item);
      item.amounts.forEach((amount, i) => (group.totals[i] += amount));
      byAsset.set(item.assetId, group);
    }
    const locale = intlLocale();
    const sorted = [...byAsset.values()].sort((a, b) => a.assetName.localeCompare(b.assetName, locale) || a.assetId - b.assetId);
    for (const group of sorted) group.items.sort((a, b) => a.name.localeCompare(b.name, locale) || a.key.localeCompare(b.key));
    return sorted;
  });
  const grandTotals = $derived(months.map((_, i) => groups.reduce((sum, group) => sum + group.totals[i], 0)));
  const counts = $derived({ all: items.length, missing: rows.filter((r) => has(r, 'missing')).length, unusual: rows.filter((r) => has(r, 'unusual')).length });
  const shownGroups = $derived.by(() => {
    const chosen = filter;
    if (chosen === 'all') return groups;
    return groups.map((group) => ({ ...group, items: group.items.filter((item) => item.bill !== null && has(item.bill, chosen)) })).filter((group) => group.items.length > 0);
  });
  const summary = $derived.by(() => {
    const last = rows.map((row) => row.cells[row.cells.length - 1]?.status);
    const count = (status: Status) => last.filter((s) => s === status).length;
    return { paid: count('paid') + count('late'), missing: count('missing'), unusual: count('unusual'), pending: count('pending') };
  });
  const filters = $derived<{ key: Filter; label: string }[]>([
    { key: 'all', label: t('bills.filter_all', { count: counts.all }) },
    { key: 'missing', label: t('bills.filter_missing', { count: counts.missing }) },
    { key: 'unusual', label: t('bills.filter_unusual', { count: counts.unusual }) },
  ]);

  const details = $derived.by(() => {
    if (!selected) return null;
    const row = rows.find((r) => r.schedule_id === selected?.scheduleId);
    const cell = row?.cells.find((c) => c.month === selected?.month);
    return row && cell ? { row, cell } : null;
  });

  function showYear(index: number) {
    return index === 0 || months[index].endsWith('-01');
  }

  function rule(row: BillsBoardRow) {
    return t('property.bill_rule', { frequency: t(`property.bill_frequency.${row.frequency}`), day: row.due_day });
  }

  function attention(row: BillsBoardRow) {
    const last = row.cells[row.cells.length - 1]?.status;
    return last === 'missing' || last === 'unusual';
  }

  function base(minor: number) {
    return moneyShort(minor, app.baseCurrency);
  }

  function amountText(minor: number) {
    return minor === 0 ? '–' : base(minor);
  }

  function sum(values: number[]) {
    return values.reduce((total, value) => total + value, 0);
  }

  function averageText(values: number[]) {
    const average = monthlyAverage(sum(values), months, currentMonth());
    return average === null ? '–' : amountText(average);
  }

  function expectedText(row: BillsBoardRow, cell: BillCell) {
    if (row.expected_amount !== null) return base(cell.expected);
    return cell.expected > 0 ? `≈ ${base(cell.expected)}` : t('bills.average_none');
  }

  function cellLabel(row: BillsBoardRow, cell: BillCell) {
    return t('bills.cell_label', { bill: row.category_name, property: row.asset_name, month: monthLabel(cell.month), status: t(`bills.status.${cell.status}`) });
  }

  function choose(row: BillsBoardRow, cell: BillCell) {
    const same = selected?.scheduleId === row.schedule_id && selected.month === cell.month;
    selected = same ? null : { scheduleId: row.schedule_id, month: cell.month };
    if (selected) history = null;
  }

  function historyOpen(item: Item) {
    return history?.assetId === item.assetId && history.categoryId === item.categoryId;
  }

  async function chooseHistory(item: Item) {
    if (historyOpen(item)) {
      history = null;
      return;
    }
    selected = null;
    historyPayments = null;
    history = { assetId: item.assetId, categoryId: item.categoryId, bill: item.name, property: item.assetName };
    await tick();
    historyHeading?.focus();
  }

  function onRowClick(event: MouseEvent, item: Item) {
    const target = event.target as Element;
    if (target.closest('a, button')) return;
    const statusCell = target.closest('td.clickable');
    if (statusCell) statusCell.querySelector('button')?.click();
    else chooseHistory(item);
  }

  async function openTransaction(payment: BillHistoryPayment) {
    try {
      const found = await api.getTransaction(payment.transaction_id);
      if (!transactionDialogOpen()) openQuickAdd(found);
    } catch (e) {
      toast.error(String(e) === 'not_found' ? t('bills.transaction_missing') : errorText(e));
    }
  }

  async function confirmRecurring(row: BillsBoardRow, cell: BillCell) {
    if (busy || !cell.recurring) return;
    busy = true;
    try {
      await api.confirmRecurring(cell.recurring.rule_id, cell.recurring.date);
      toast.success(t('bills.confirmed_recurring', { bill: `${row.category_name} · ${row.asset_name}`, month: monthLabel(cell.month) }));
      refresh();
    } catch (e) {
      toast.error(errorText(e));
    } finally {
      busy = false;
    }
  }

  async function assignPayment(row: BillsBoardRow, payment: BillPayment, period: string | null) {
    if (busy) return;
    busy = true;
    try {
      await api.setBillPaymentPeriod(row.schedule_id, payment.transaction_id, period);
      const date = dateLabel(payment.date);
      toast.success(period ? t('bills.payment_moved', { date, month: monthLabel(period) }) : t('bills.payment_auto_done', { date }));
      refresh();
      await tick();
      detailsHeading?.focus();
    } catch (e) {
      toast.error(errorText(e));
    } finally {
      busy = false;
    }
  }

  function moveChosen(select: HTMLSelectElement, row: BillsBoardRow, payment: BillPayment) {
    const period = select.value;
    select.value = '';
    if (period) assignPayment(row, payment, period);
  }

  function paymentParams(payment: BillPayment | BillHistoryPayment) {
    return { date: dateLabel(payment.date), amount: base(payment.amount) };
  }

  async function toggleSkip(row: BillsBoardRow, cell: BillCell) {
    if (busy) return;
    busy = true;
    const skipped = cell.status !== 'skipped';
    try {
      await api.setBillSkip(row.schedule_id, cell.month, skipped);
      const params = { bill: `${row.category_name} · ${row.asset_name}`, month: monthLabel(cell.month) };
      toast.success(t(skipped ? 'bills.skipped_done' : 'bills.unskipped_done', params));
      refresh();
    } catch (e) {
      toast.error(errorText(e));
    } finally {
      busy = false;
    }
  }
</script>

<div class="page">
  <div class="page-head">
    <div class="title">
      <h1>{t('properties.title')}</h1>
      {#if enabled && rows.length > 0}
        <span class="muted">{t('bills.summary', { month: monthLabel(app.month), ...summary })}</span>
      {/if}
    </div>
    {#if enabled}<PropertyFilter note="filter.bills_note" />{/if}
  </div>

  {#if enabled}<PropertyTabs />{/if}

  {#if !enabled}
    <div class="card notice">
      <p>{t('properties.module_off')}</p>
      <a class="btn" href="/settings">{t('properties.open_settings')}</a>
    </div>
  {:else if board}
    {#if board.schedules === 0 && board.paid.length === 0}
      <section class="card empty-state">
        <span class="empty-icon"><Icon name="bill" size={30} /></span>
        <p class="muted">{t('bills.empty')}</p>
        <a class="btn primary" href="/properties">{t('bills.go_properties')}</a>
      </section>
    {:else}
      {#if problems.length > 0}
        <section class="card problems" aria-labelledby="bills-problems-title">
          <div class="problems-head">
            <div class="problems-text">
              <h2 id="bills-problems-title">{t('bills.ack_title', { count: problems.length })}</h2>
              <p class="muted small">{t('bills.ack_hint')}</p>
            </div>
            <button class="btn primary" type="button" disabled={busy} onclick={acknowledgeProblems}>{t('bills.ack_button')}</button>
          </div>
          <ul>
            {#each visibleProblems as problem (`${problem.schedule_id}-${problem.month}-${problem.status}`)}
              {@const label = t('bills.ack_item', { bill: problem.category_name, property: problem.asset_name, month: monthLabel(problem.month) })}
              <li>
                <BillStatus status={problem.status} />
                <span class="problem-name">{label}</span>
              </li>
            {/each}
          </ul>
          {#if problems.length > problemLimit}
            <button class="btn ghost more" type="button" aria-expanded={problemsExpanded} onclick={() => (problemsExpanded = !problemsExpanded)}>
              {problemsExpanded ? t('bills.ack_less') : t('bills.ack_more', { count: problems.length })}
            </button>
          {/if}
        </section>
      {/if}

      <div class="segmented" role="group" aria-label={t('bills.filter')}>
        {#each filters as item (item.key)}
          <button type="button" aria-pressed={filter === item.key} onclick={() => (filter = item.key)}>{item.label}</button>
        {/each}
      </div>

      <section class="card board" aria-labelledby="bills-table-title">
        <div class="section-head">
          <h2 id="bills-table-title">{t('bills.table')}</h2>
        </div>
        {#if items.length === 0}
          <p class="muted empty-note">{t('bills.empty_period')}</p>
        {:else if shownGroups.length === 0}
          <p class="muted empty-note">{t('bills.empty_filter')}</p>
        {:else}
          <div class="board-scroll">
            <table class="figures" aria-labelledby="bills-table-title">
              <FigureColumns lead={2} months={months.length} />
              <thead>
                <tr>
                  <th scope="col" class="sticky">{t('bills.col_bill')}</th>
                  <th scope="col" class="num-col">{t('bills.col_expected')}</th>
                  {#each months as month, i (month)}
                    <th scope="col" class="month-col">
                      <span aria-hidden="true">{monthShort(month)}{#if showYear(i)}<small>{month.slice(0, 4)}</small>{/if}</span>
                      <span class="visually-hidden">{monthLabel(month)}</span>
                    </th>
                  {/each}
                  <th scope="col" class="num-col summary-cell">{t('common.total')}</th>
                  <th scope="col" class="num-col summary-cell">{t('common.average')}</th>
                </tr>
              </thead>
              {#each shownGroups as group (group.assetId)}
                <tbody>
                  <tr class="group">
                    <th scope="rowgroup" class="sticky"><a href="/properties/{group.assetId}">{group.assetName}</a></th>
                    <td></td>
                    {#each group.totals as value, i (months[i])}<td class="month-col num">{amountText(value)}</td>{/each}
                    <td class="num num-col summary-cell">{amountText(sum(group.totals))}</td>
                    <td class="num num-col summary-cell">{averageText(group.totals)}</td>
                  </tr>
                  {#each group.items as item (item.key)}
                    <tr class:issue={item.bill !== null && attention(item.bill)} class:open={historyOpen(item)} onclick={(e) => onRowClick(e, item)}>
                      <th scope="row" class="sticky">
                        <button
                          class="bill-name"
                          class:open={historyOpen(item)}
                          type="button"
                          aria-label={t('bills.history_title', { bill: item.name, property: item.assetName })}
                          aria-expanded={historyOpen(item)}
                          aria-controls="bills-details"
                          onclick={() => chooseHistory(item)}>{item.name}</button
                        >
                        {#if item.bill}<span class="muted small block">{rule(item.bill)}</span>{/if}
                      </th>
                      {#if item.bill}
                        {@const row = item.bill}
                        {@const last = row.cells[row.cells.length - 1]}
                        <td class="num num-col">{last ? expectedText(row, last) : '–'}</td>
                        {#each row.cells as cell, i (cell.month)}
                          <td class="month-col" class:clickable={cell.status !== 'none'}>
                            {#if cell.status === 'none'}
                              <span class="none-cell" title={t('bills.tooltip.none')}>{#if row.amounts[i]}<span class="amount-paid num">{base(row.amounts[i])}</span>{/if}<BillStatus status="none" compact /><span class="visually-hidden">{cellLabel(row, cell)}</span></span>
                            {:else}
                              {@const open = selected?.scheduleId === row.schedule_id && selected.month === cell.month}
                              <button class="cell" class:open type="button" title={t(`bills.tooltip.${cell.status}`)} aria-label={cellLabel(row, cell)} aria-expanded={open} aria-controls="bills-details" onclick={() => choose(row, cell)}>
                                {#if row.amounts[i]}<span class="amount-paid num">{base(row.amounts[i])}</span>{/if}
                                <BillStatus status={cell.status} compact />
                              </button>
                            {/if}
                          </td>
                        {/each}
                      {:else}
                        <td class="num num-col muted">–</td>
                        {#each item.amounts as value, i (months[i])}<td class="month-col num" class:muted={value === 0}>{amountText(value)}</td>{/each}
                      {/if}
                      <td class="num num-col summary-cell">{amountText(sum(item.amounts))}</td>
                      <td class="num num-col summary-cell">{averageText(item.amounts)}</td>
                    </tr>
                  {/each}
                </tbody>
              {/each}
              <tfoot>
                <tr>
                  <th scope="row" class="sticky summary-cell">{t('common.total')}</th>
                  <td class="summary-cell"></td>
                  {#each grandTotals as value, i (months[i])}<td class="month-col num summary-cell">{amountText(value)}</td>{/each}
                  <td class="num num-col summary-cell">{amountText(sum(grandTotals))}</td>
                  <td class="num num-col summary-cell">{averageText(grandTotals)}</td>
                </tr>
              </tfoot>
            </table>
          </div>
        {/if}
      </section>

      <section id="bills-details" class="card details" aria-live="polite" aria-label={history ? t('bills.history') : t('bills.details')} hidden={!details && !history}>
        {#if history}
          <div class="section-head">
            <h2 tabindex="-1" bind:this={historyHeading}>{t('bills.history_title', { bill: history.bill, property: history.property })}</h2>
            <button class="btn ghost icon" type="button" aria-label={t('bills.close_history')} title={t('bills.close_history')} onclick={() => (history = null)}><Icon name="close" size={18} /></button>
          </div>
          {#if historyPayments && historyPayments.length === 0}
            <p class="muted">{t('bills.history_empty')}</p>
          {:else if historyPayments}
            <div class="payments">
              <ul>
                {#each historyPayments as payment (payment.transaction_id)}
                  <li>
                    <span class="payment-text">
                      <span class="num">{dateLabel(payment.date)}</span>
                      {#if payment.description}<span>{payment.description}</span>{/if}
                      <span class="num amount">{base(payment.amount)}</span>
                      {#if payment.period}
                        <span class="period">{t('bills.history_period', { month: monthLabel(payment.period) })}</span>
                      {:else}
                        <span class="period muted" title={t('bills.history_no_period_note')}>{t('bills.history_no_period')}</span>
                      {/if}
                      {#if payment.manual}<span class="manual small">{t('bills.payment_manual')}</span>{/if}
                    </span>
                    <span class="payment-actions">
                      <button class="btn" type="button" aria-label={t('bills.open_transaction_label', paymentParams(payment))} onclick={() => openTransaction(payment)}>{t('bills.open_transaction')}</button>
                    </span>
                  </li>
                {/each}
              </ul>
            </div>
          {/if}
        {:else if details}
          {@const { row, cell } = details}
          <div class="section-head">
            <h2 tabindex="-1" bind:this={detailsHeading}>{t('bills.details_title', { bill: row.category_name, property: row.asset_name, month: monthLabel(cell.month) })}</h2>
            <button class="btn ghost icon" type="button" aria-label={t('bills.close_details')} title={t('bills.close_details')} onclick={() => (selected = null)}><Icon name="close" size={18} /></button>
          </div>
          <dl>
            <div><dt>{t('bills.detail_status')}</dt><dd><BillStatus status={cell.status} /></dd></div>
            {#if cell.due_date}
              <div><dt>{t('bills.detail_due')}</dt><dd>{dateLabel(cell.due_date)}</dd></div>
            {/if}
            {#if cell.deadline}
              <div><dt>{t('bills.detail_deadline')}</dt><dd>{dateLabel(cell.deadline)}</dd></div>
            {/if}
            <div><dt>{t('bills.detail_paid')}</dt><dd class="num">{cell.paid === null ? '–' : base(cell.paid)}</dd></div>
            <div>
              <dt>{t('bills.detail_expected')}</dt>
              <dd class="num">{expectedText(row, cell)}{#if row.expected_amount === null}<span class="muted small block">{t('bills.average_note')}</span>{/if}</dd>
            </div>
            {#if cell.recurring}
              <div><dt>{t('bills.detail_recurring')}</dt><dd>{t('bills.recurring_due', { name: cell.recurring.description || row.category_name, date: dateLabel(cell.recurring.date) })}</dd></div>
            {/if}
          </dl>
          {#if cell.status === 'none'}<p class="muted">{t('bills.detail_none')}</p>{/if}
          {#if cell.payments.length > 0}
            <div class="payments">
              <h3>{t('bills.payments')}</h3>
              <ul>
                {#each cell.payments as payment (payment.transaction_id)}
                  <li>
                    <span class="payment-text">
                      <span class="num">{dateLabel(payment.date)}</span>
                      {#if payment.description}<span>{payment.description}</span>{/if}
                      <span class="num amount">{base(payment.amount)}</span>
                      {#if payment.manual}<span class="manual small">{t('bills.payment_manual')}</span>{/if}
                    </span>
                    <span class="payment-actions">
                      {#if cell.move_to.length > 0}
                        <select class="input" aria-label={t('bills.move_payment_label', paymentParams(payment))} value="" disabled={busy} onchange={(e) => moveChosen(e.currentTarget, row, payment)}>
                          <option value="" disabled>{t('bills.move_payment')}</option>
                          {#each cell.move_to as month (month)}<option value={month}>{monthLabel(month)}</option>{/each}
                        </select>
                      {/if}
                      {#if payment.manual}
                        <button class="btn" type="button" aria-label={t('bills.payment_auto_label', paymentParams(payment))} disabled={busy} onclick={() => assignPayment(row, payment, null)}>{t('bills.payment_auto')}</button>
                      {/if}
                    </span>
                  </li>
                {/each}
              </ul>
              <p class="muted small note">{t('bills.payment_note')}</p>
            </div>
          {/if}
          <div class="detail-actions">
            {#if cell.recurring}
              <button class="btn primary" type="button" disabled={busy} onclick={() => confirmRecurring(row, cell)}>{t('bills.confirm_recurring', { date: dateLabel(cell.recurring.date) })}</button>
            {/if}
            {#if cell.status !== 'none' && cell.status !== 'paid' && cell.status !== 'late'}
              <button class="btn" type="button" disabled={busy} onclick={() => toggleSkip(row, cell)}>{cell.status === 'skipped' ? t('bills.unskip') : t('bills.skip')}</button>
            {/if}
            <a class="btn ghost" href="/properties/{row.asset_id}"><Icon name="property" size={18} />{row.asset_name}</a>
          </div>
        {/if}
      </section>

      <BillTrend {assetId} />
    {/if}
  {/if}
</div>

<style>
  .title {
    display: flex;
    flex-direction: column;
    gap: 6px;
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

  .empty-state {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 12px;
    text-align: center;
    padding: 40px 20px;
  }

  .empty-state p {
    margin: 0;
    max-width: 480px;
    line-height: 1.5;
  }

  .empty-icon {
    width: 64px;
    height: 64px;
    border-radius: 50%;
    background: var(--accent-soft);
    color: var(--accent-ink);
    display: grid;
    place-items: center;
  }

  .problems {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding-top: 12px;
    padding-bottom: 12px;
    border-color: var(--warn-fg);
    background: var(--issue-row);
  }

  .problems-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px 16px;
    flex-wrap: wrap;
  }

  .problems-text {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .problems h2 {
    margin: 0;
    font-size: 15px;
  }

  .problems-text p {
    margin: 0;
    line-height: 1.4;
  }

  .problems ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .problems li {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    min-width: 0;
    font-size: 13px;
  }

  .problem-name {
    min-width: 0;
    padding-top: 3px;
    line-height: 1.4;
    overflow-wrap: anywhere;
  }

  .more {
    align-self: flex-start;
    min-height: 28px;
    padding: 2px 8px;
    font-size: 12px;
  }

  .segmented {
    align-self: flex-start;
    flex-wrap: wrap;
  }

  .segmented button {
    white-space: nowrap;
  }

  .board,
  .details {
    display: flex;
    flex-direction: column;
    gap: 12px;
    min-width: 0;
  }

  .section-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 12px;
  }

  .empty-note {
    margin: 0;
    line-height: 1.5;
  }

  .small {
    font-size: 12px;
  }

  .block {
    display: block;
  }

  .board-scroll {
    position: relative;
    overflow-x: auto;
    margin: 0 -8px;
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

  tbody tr {
    border-top: 1px solid var(--line);
  }

  tbody th,
  tbody td {
    padding: 6px 8px;
    vertical-align: middle;
  }

  tbody th {
    text-align: left;
    font-weight: 500;
  }

  th.sticky {
    position: sticky;
    left: 0;
    z-index: 1;
    background: var(--surface);
    min-width: 170px;
    max-width: 240px;
    overflow-wrap: anywhere;
  }

  tr.issue,
  tr.issue th.sticky {
    background: var(--issue-row);
  }

  tbody tr {
    cursor: pointer;
  }

  tbody tr.open,
  tbody tr.open th.sticky,
  tbody tr:not(.group):hover:not(:has(td.clickable:hover, a:hover)),
  tbody tr:not(.group):hover:not(:has(td.clickable:hover, a:hover)) th.sticky {
    background: var(--surface-2);
  }

  tbody tr:hover:not(:has(td.clickable:hover, a:hover)) .bill-name {
    text-decoration-color: currentColor;
  }

  .bill-name {
    display: block;
    padding: 0;
    border: 0;
    background: transparent;
    color: inherit;
    font: inherit;
    font-weight: 700;
    text-align: left;
    cursor: pointer;
    text-decoration: underline;
    text-decoration-color: transparent;
    text-underline-offset: 3px;
  }

  .bill-name:hover,
  .bill-name.open {
    text-decoration-color: currentColor;
  }

  .bill-name:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }

  .num-col {
    text-align: right;
    white-space: nowrap;
  }

  .month-col {
    text-align: center;
    min-width: 60px;
  }

  tbody td.clickable {
    padding: 2px;
    height: 1px;
  }

  .cell {
    display: flex;
    flex-direction: column;
    gap: 3px;
    align-items: center;
    justify-content: center;
    width: 100%;
    height: 100%;
    min-height: 40px;
    padding: 4px;
    border: 2px solid transparent;
    border-radius: 8px;
    background: transparent;
    cursor: pointer;
    line-height: 0;
  }

  .none-cell {
    display: inline-flex;
    flex-direction: column;
    align-items: center;
    gap: 3px;
  }

  .amount-paid {
    font-size: 13px;
    line-height: 1.1;
    white-space: nowrap;
  }

  .month-col.num {
    white-space: nowrap;
  }

  tr.group,
  tr.group th.sticky {
    background: var(--surface-2);
    cursor: default;
  }

  tr.group th a {
    font-weight: 700;
    color: var(--ink);
    text-decoration: none;
  }

  tr.group td,
  tfoot td,
  tfoot th {
    font-weight: 700;
  }

  tfoot tr {
    border-top: 2px solid var(--ink);
  }

  tfoot th,
  tfoot td {
    padding: 8px;
    font-size: 14px;
  }

  tfoot th {
    text-align: left;
  }

  .cell:hover,
  .cell.open {
    border-color: var(--accent);
  }

  .cell:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }

  .details[hidden] {
    display: none;
  }

  dl {
    margin: 0;
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(140px, 1fr));
    gap: 12px 20px;
  }

  dt {
    font-size: 12px;
    color: var(--muted);
    margin-bottom: 4px;
  }

  dd {
    margin: 0;
    font-weight: 600;
  }

  h2:focus {
    outline: none;
  }

  h2:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }

  .payments {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .payments h3 {
    margin: 0;
    font-size: 13px;
    color: var(--muted);
    font-weight: 600;
  }

  .payments ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
  }

  .payments li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px 16px;
    padding: 8px 0;
    border-top: 1px solid var(--line);
  }

  .payment-text {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 4px 12px;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .amount {
    font-weight: 600;
  }

  .period {
    font-size: 13px;
  }

  .manual {
    padding: 1px 8px;
    border-radius: 999px;
    background: var(--accent-soft);
    color: var(--accent-ink);
    font-weight: 600;
  }

  .payment-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }

  .payment-actions select {
    width: auto;
  }

  .note {
    margin: 0;
    line-height: 1.5;
  }

  .detail-actions {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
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
