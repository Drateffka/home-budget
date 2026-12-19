<script lang="ts">
  import { goto } from '$app/navigation';
  import { page } from '$app/state';
  import { api, type Account, type Currency, type InvestmentDetail, type InvestmentHistoryRow, type InvestmentType, type ValuePoint } from '$lib/api';
  import { app, openQuickAdd, refresh, toastDeleted } from '$lib/app.svelte';
  import { dateLabel, money, plainPercent, signedMoney, today } from '$lib/format';
  import { errorText, t } from '$lib/i18n/index.svelte';
  import { ask } from '$lib/confirm.svelte';
  import { toast } from '$lib/toast.svelte';
  import Icon from '$lib/components/Icon.svelte';
  import InvestmentDialog from '$lib/components/InvestmentDialog.svelte';
  import InvestmentTrade from '$lib/components/InvestmentTrade.svelte';
  import ValueChart from '$lib/components/ValueChart.svelte';

  const enabled = $derived(app.settings.module_investments === '1');
  const id = $derived(Number(page.params.id));

  let detail = $state<InvestmentDetail | null>(null);
  let loaded = $state(false);
  let loadError = $state('');
  let accounts = $state<Account[]>([]);
  let series = $state<ValuePoint[]>([]);
  let trade = $state<'buy' | 'sell' | 'value' | null>(null);
  let editing = $state<{ currencies: Currency[]; types: InvestmentType[] } | null>(null);
  let heading: HTMLHeadingElement | undefined = $state();
  let opener: HTMLElement | null = null;

  $effect(() => {
    if (!enabled) goto('/', { replaceState: true });
  });

  $effect(() => {
    void app.version;
    const current = id;
    if (!enabled || !Number.isInteger(current)) return;
    Promise.all([api.investmentDetail(current, today()), api.listAccounts(app.month), api.assetValueSeries(current, today())]).then(
      ([result, list, points]) => {
        if (current !== id) return;
        detail = result;
        accounts = list;
        series = points;
        loadError = '';
        loaded = true;
      },
      (e) => {
        if (current !== id) return;
        detail = null;
        loadError = String(e) === 'not_found' ? '' : errorText(e);
        loaded = true;
      },
    );
  });

  const closingIndex = $derived(detail?.closed ? (detail.history.findIndex((row) => row.kind === 'sale' && row.date === detail?.closed_on)) : -1);

  function remember() {
    opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
  }

  function restoreFocus() {
    (opener?.isConnected ? opener : heading)?.focus();
    opener = null;
  }

  function openTrade(mode: 'buy' | 'sell' | 'value') {
    remember();
    trade = mode;
  }

  function closeTrade() {
    trade = null;
    restoreFocus();
  }

  async function openEdit() {
    remember();
    const [currencies, types] = await Promise.all([api.listCurrencies(), api.listInvestmentTypes()]);
    editing = { currencies, types };
  }

  function closeEdit() {
    editing = null;
    restoreFocus();
  }

  function kindLabel(row: InvestmentHistoryRow, index: number) {
    const kind = t(`investments.kind.${index === closingIndex ? 'sale_all' : row.kind}`);
    return row.category ? `${kind} · ${row.category}` : kind;
  }

  function amountText(row: InvestmentHistoryRow, currency: string) {
    return row.kind === 'income' ? signedMoney(row.amount, currency, 2) : money(row.amount, currency);
  }

  async function openRow(row: InvestmentHistoryRow) {
    if (row.transaction_id === null) return;
    try {
      openQuickAdd(await api.getTransaction(row.transaction_id));
    } catch (e) {
      toast.error(errorText(e));
    }
  }

  async function deleteValuation(row: InvestmentHistoryRow) {
    if (!detail) return;
    try {
      const token = await api.deleteAssetValuation(detail.id, row.date);
      toastDeleted(t('investments.valuation_deleted', { date: dateLabel(row.date) }), token);
      refresh();
      heading?.focus();
    } catch (e) {
      toast.error(errorText(e));
    }
  }

  async function undoSale() {
    if (!detail) return;
    const investment = detail;
    if (!(await ask({ title: t('investments.confirm_undo_sale'), names: { name: investment.name }, confirmLabel: t('investments.undo_sale') }))) return;
    try {
      await api.undoInvestmentClose(investment.id);
      toast.success(t('investments.sale_undone'));
      refresh();
    } catch (e) {
      toast.error(errorText(e));
    }
  }

  async function remove() {
    if (!detail) return;
    const investment = detail;
    const confirmed = await ask({
      title: t('investments.confirm_delete'),
      message: t('investments.confirm_delete_message'),
      names: { name: investment.name },
      confirmLabel: t('common.delete'),
      danger: true,
    });
    if (!confirmed) return;
    try {
      const token = await api.deleteInvestment(investment.id);
      toastDeleted(t('investments.deleted', { name: investment.name }), token);
      refresh();
      await goto('/investments');
    } catch (e) {
      toast.error(errorText(e));
    }
  }
</script>

<div class="page">
  <a class="back" href="/investments"><Icon name="left" size={16} />{t('investments.back')}</a>

  {#if loadError}
    <p class="error" role="alert">{loadError}</p>
  {:else if loaded && !detail}
    <div class="card"><p class="plain">{t('investments.not_found')}</p></div>
  {:else if detail}
    {@const item = detail}
    <div class="page-head">
      <div class="title">
        <h1 tabindex="-1" bind:this={heading}>{item.name}</h1>
        <div class="meta">
          <span class="muted">{item.type_name ?? ''} · {item.currency}</span>
          {#if item.closed && item.closed_on}<span class="pill">{t('investments.sold_badge', { date: dateLabel(item.closed_on) })}</span>{/if}
        </div>
      </div>
      <div class="actions">
        {#if item.closed}
          <button class="btn" type="button" onclick={undoSale}>{t('investments.undo_sale')}</button>
        {:else}
          <button class="btn" type="button" onclick={() => openTrade('buy')}><Icon name="plus" size={16} stroke={2} />{t('investments.buy')}</button>
          <button class="btn" type="button" onclick={() => openTrade('value')}>{t('investments.update_value')}</button>
          <button class="btn" type="button" onclick={() => openTrade('sell')}>{t('investments.sell')}</button>
          <button class="btn" type="button" onclick={() => openQuickAdd(null, { kind: 'income', assetId: item.id })}>{t('investments.add_income')}</button>
        {/if}
        <button class="btn icon ghost" type="button" aria-label="{t('common.edit')}: {item.name}" title={t('common.edit')} onclick={openEdit}><Icon name="edit" size={16} /></button>
        <button class="btn icon ghost" type="button" aria-label="{t('common.delete')}: {item.name}" title={t('common.delete')} onclick={remove}><Icon name="trash" size={16} /></button>
      </div>
    </div>

    <section class="cards" aria-label={item.name}>
      {#if item.closed}
        <div class="card stat">
          <span class="muted">{t('investments.col_paid_in')}</span>
          <strong class="num">{money(item.paid_in, item.currency, 0)}</strong>
        </div>
        <div class="card stat">
          <span class="muted">{t('investments.withdrawn')}</span>
          <strong class="num">{money(item.withdrawn, item.currency, 0)}</strong>
          {#if item.income !== 0}<span class="muted small">{t('investments.income_sub', { income: money(item.income, item.currency, 0) })}</span>{/if}
        </div>
      {:else}
        <div class="card stat">
          <span class="muted">{t('investments.value')}</span>
          <strong class="num">{money(item.value, item.currency, 0)}</strong>
          {#if item.value_date}<span class="muted small">{t('investments.as_of', { date: dateLabel(item.value_date) })}</span>{/if}
        </div>
        <div class="card stat">
          <span class="muted">{t('investments.col_paid_in')}</span>
          <strong class="num">{money(item.paid_in, item.currency, 0)}</strong>
          {#if item.withdrawn !== 0 || item.income !== 0}
            <span class="muted small">{t('investments.paid_in_sub', { withdrawn: money(item.withdrawn, item.currency, 0), income: money(item.income, item.currency, 0) })}</span>
          {/if}
        </div>
      {/if}
      <div class="card stat">
        <span class="muted">{item.closed ? t('investments.gain_on_sale') : t('investments.col_gain')}</span>
        <strong class="num" class:income={item.gain > 0} class:expense={item.gain < 0}>{signedMoney(item.gain, item.currency)}</strong>
        {#if item.return_rate !== null}<span class="muted small">{t('investments.return_sub', { rate: plainPercent(item.return_rate) })}</span>{/if}
      </div>
    </section>

    {#if series.length >= 2}<ValueChart points={series} currency={item.currency} />{/if}

    <section class="history" aria-labelledby="investment-history-title">
      <h2 id="investment-history-title">{t('investments.history')}</h2>
      <div class="card table-card">
        <table>
          <thead>
            <tr>
              <th scope="col">{t('investments.col_date')}</th>
              <th scope="col">{t('investments.col_kind')}</th>
              <th scope="col" class="r">{t('investments.col_amount')}</th>
              <th scope="col">{t('investments.col_account')}</th>
              <th scope="col"><span class="visually-hidden">{t('common.delete')}</span></th>
            </tr>
          </thead>
          <tbody>
            {#each item.history as row, index (`${row.kind}-${row.transaction_id ?? row.date}-${index}`)}
              <tr>
                <td class="num">{dateLabel(row.date)}</td>
                <td>
                  {#if row.transaction_id !== null}
                    <button class="row-link" type="button" aria-label={t('investments.open_row', { kind: kindLabel(row, index), date: dateLabel(row.date) })} onclick={() => openRow(row)}>{kindLabel(row, index)}</button>
                  {:else}
                    {kindLabel(row, index)}
                  {/if}
                </td>
                <td class="r num" class:income={row.kind === 'income'}>{amountText(row, item.currency)}</td>
                <td>{row.account_name ?? ''}</td>
                <td class="r">
                  {#if row.kind === 'valuation'}
                    <button class="btn icon ghost" type="button" aria-label={t('investments.delete_valuation', { date: dateLabel(row.date) })} title={t('common.delete')} onclick={() => deleteValuation(row)}><Icon name="trash" size={16} /></button>
                  {/if}
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    </section>
  {/if}
</div>

{#if trade && detail}
  <InvestmentTrade mode={trade} investment={detail} {accounts} onclose={closeTrade} />
{/if}

{#if editing && detail}
  <InvestmentDialog investment={detail} {accounts} currencies={editing.currencies} types={editing.types} onclose={closeEdit} />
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

  .plain {
    margin: 0;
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
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
    font-size: 13px;
  }

  .pill {
    padding: 2px 10px;
    border-radius: 999px;
    background: var(--line);
    font-size: 12px;
    font-weight: 600;
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    align-items: center;
  }

  .cards {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(170px, 1fr));
    gap: 12px;
  }

  .stat {
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
  }

  .stat strong {
    font-size: 22px;
    overflow-wrap: anywhere;
  }

  .small {
    font-size: 12px;
  }

  .history {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .table-card {
    padding: 0;
    overflow-x: auto;
  }

  table {
    width: 100%;
    border-collapse: collapse;
  }

  th,
  td {
    padding: 8px 16px;
    text-align: left;
    border-top: 1px solid var(--line);
    vertical-align: middle;
  }

  thead th {
    border-top: none;
    font-size: 12px;
    font-weight: 600;
    color: var(--muted);
  }

  .r {
    text-align: right;
  }

  .row-link {
    border: none;
    background: none;
    padding: 0;
    font: inherit;
    color: var(--accent-ink);
    cursor: pointer;
    text-align: left;
  }

  .row-link:hover {
    text-decoration: underline;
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
