<script lang="ts">
  import { onDestroy, onMount, tick, untrack } from 'svelte';
  import { api, type Account, type Line, type Transaction } from '$lib/api';
  import { app, closeRefund, openPurchaseFromRefund, refresh } from '$lib/app.svelte';
  import { amountInput, money, parseAmount, today } from '$lib/format';
  import { errorText, t } from '$lib/i18n/index.svelte';
  import { amountMask } from '$lib/mask';
  import { toast } from '$lib/toast.svelte';
  import Icon from './Icon.svelte';
  import RefundFrame from './RefundFrame.svelte';
  import RefundPurchase from './RefundPurchase.svelte';

  type RefundLineRow = { id: number; line: Line; left: number; amountText: string };
  type PayoutRow = { key: number; accountId: number | null; amountText: string; receivedText: string };

  const purchaseId = app.refund!.purchaseId;
  const maxAccounts = 4;
  const maxAmountLength = 13;

  let purchase = $state<Transaction | null>(null);
  let accounts = $state<Account[]>([]);
  let lines = $state<RefundLineRow[]>([]);
  let payouts = $state<PayoutRow[]>([]);
  let date = $state(today());
  let error = $state('');
  let loadFailed = $state(false);
  let loading = $state(false);
  let saving = $state(false);
  let leaving = false;
  let destroyed = false;
  let nextKey = 0;
  let latestLoad = 0;
  let shownVersion = app.version;
  let dialog = $state<HTMLDivElement>();

  const propertiesOn = $derived(app.settings.module_properties === '1');
  const currency = $derived(purchase?.currency ?? app.baseCurrency);
  const total = $derived(lines.reduce((sum, l) => sum + (parseAmount(l.amountText) ?? 0), 0));
  const single = $derived(payouts.length === 1);
  const anyForeign = $derived(payouts.some(isForeign));
  const unassigned = $derived(total - payouts.reduce((sum, p) => sum + (parseAmount(p.amountText) ?? 0), 0));
  const name = $derived(purchase ? purchase.description || [...new Set(purchase.lines.map((l) => l.category_name).filter(Boolean))].join(', ') : '');

  function leftOn(line: Line): number {
    return line.amount - (line.refunded ?? 0);
  }

  function payout(accountId: number | null, amountText = ''): PayoutRow {
    return { key: nextKey++, accountId, amountText, receivedText: '' };
  }

  function accountOf(row: PayoutRow) {
    return accounts.find((a) => a.id === row.accountId);
  }

  function isForeign(row: PayoutRow): boolean {
    const account = accountOf(row);
    return !!account && account.currency !== currency;
  }

  function choicesFor(row: PayoutRow): Account[] {
    return accounts.filter((a) => a.id === row.accountId || !payouts.some((p) => p.accountId === a.id));
  }

  function isAboveLeft(row: RefundLineRow): boolean {
    return (parseAmount(row.amountText) ?? 0) > row.left;
  }

  function applyPurchase(found: Transaction) {
    const before = new Map(lines.map((row) => [row.id, row]));
    const firstLoad = purchase === null;
    purchase = found;
    lines = found.lines.map((line) => {
      const id = line.id ?? 0;
      const previous = before.get(id);
      const typed = parseAmount(previous?.amountText ?? '') ?? 0;
      const keep = previous && (previous.left === leftOn(line) || typed <= leftOn(line));
      return { id, line, left: leftOn(line), amountText: keep ? previous.amountText : amountInput(leftOn(line)) };
    });
    if (firstLoad) payouts = [payout(accounts.some((a) => a.id === found.account_id) ? found.account_id : null)];
  }

  function applyAccounts(found: Account[]) {
    const previous = new Map(accounts.map((a) => [a.id, a.currency]));
    accounts = found.filter((a) => !a.archived);
    for (const row of payouts) {
      const account = accountOf(row);
      if (!account) row.accountId = null;
      if (!account || previous.get(account.id) !== account.currency) row.receivedText = '';
    }
  }

  async function load(): Promise<boolean> {
    const request = ++latestLoad;
    const isStale = () => destroyed || request !== latestLoad;
    loading = true;
    try {
      const [found, foundAccounts] = await Promise.all([api.getTransaction(purchaseId), api.listAccounts(app.month)]);
      if (isStale()) return false;
      applyAccounts(foundAccounts);
      applyPurchase(found);
      loadFailed = false;
      return true;
    } catch (e) {
      if (!isStale()) {
        loadFailed = true;
        error = errorText(e);
      }
      return false;
    } finally {
      if (!isStale()) loading = false;
    }
  }

  $effect(() => {
    if (app.version === shownVersion) return;
    shownVersion = app.version;
    untrack(() => {
      if (!saving) load();
    });
  });

  async function start() {
    error = '';
    if (!(await load())) return;
    await tick();
    focusFirstAmount();
  }

  function focusFirstAmount() {
    const field = dialog?.querySelector<HTMLInputElement>('.line-amount:not(:disabled)');
    field?.focus();
    field?.select();
  }

  onMount(() => {
    dialog?.focus();
    start();
  });

  onDestroy(() => {
    destroyed = true;
  });

  function cancel() {
    if (saving || leaving) return;
    leaving = true;
    openPurchaseFromRefund(purchaseId);
  }

  function fillFull() {
    for (const row of lines) row.amountText = amountInput(row.left);
  }

  async function addAccount() {
    if (payouts.length === 1) payouts[0].amountText = amountInput(total);
    payouts.push(payout(null, unassigned > 0 ? amountInput(unassigned) : ''));
    await tick();
    const selects = dialog?.querySelectorAll<HTMLSelectElement>('.payout select');
    selects?.[selects.length - 1]?.focus();
  }

  async function removeAccount(index: number) {
    payouts.splice(index, 1);
    await tick();
    dialog?.querySelectorAll<HTMLSelectElement>('.payout select')[Math.min(index, payouts.length - 1)]?.focus();
  }

  async function reject(text: string, selector: string, index: number) {
    error = text;
    await tick();
    dialog?.querySelectorAll<HTMLElement>(selector)[index]?.focus();
  }

  async function save() {
    if (saving || loading || leaving || !purchase || loadFailed) return;
    error = '';
    const above = lines.findIndex(isAboveLeft);
    if (above >= 0) {
      const row = lines[above];
      return reject(t('error.refund_above_left', { amount: money(row.left, currency), category: row.line.category_name ?? '' }), '.line-amount', above);
    }
    if (total <= 0) return reject(t('error.refund_amount_required'), '.line-amount:not(:disabled)', 0);
    const withoutAccount = payouts.findIndex((p) => p.accountId === null);
    if (withoutAccount >= 0) return reject(t('error.account_required'), '.payout select', withoutAccount);
    const withoutAmount = single ? -1 : payouts.findIndex((p) => (parseAmount(p.amountText) ?? 0) <= 0);
    if (withoutAmount >= 0) return reject(t('error.refund_payout_required'), '.payout-amount', withoutAmount);
    const foreign = payouts.filter(isForeign);
    const withoutReceived = foreign.findIndex((p) => (parseAmount(p.receivedText) ?? 0) <= 0);
    if (withoutReceived >= 0) return reject(t('error.refund_received_required'), '.payout-received', withoutReceived);
    if (!single && unassigned !== 0) return reject(t('error.refund_sum_mismatch'), '.payout-amount', payouts.length - 1);

    const input = {
      transaction_id: purchaseId,
      date,
      lines: lines.map((row) => ({ line_id: row.id, amount: parseAmount(row.amountText) ?? 0 })).filter((line) => line.amount > 0),
      payouts: payouts.map((row) => ({
        account_id: row.accountId ?? 0,
        amount: single ? total : (parseAmount(row.amountText) ?? 0),
        received: isForeign(row) ? parseAmount(row.receivedText) : null,
      })),
    };
    const focused = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    saving = true;
    try {
      await api.createRefund(input, today());
      if (destroyed) return;
      closeRefund();
      refresh();
      toast.success(t('refund.saved'));
    } catch (e) {
      if (destroyed) return;
      error = errorText(e);
      const refused = error;
      if (await load()) error = refused;
      await tick();
      if (!dialog?.contains(document.activeElement) || document.activeElement === dialog) {
        if (focused?.isConnected && dialog?.contains(focused) && !focused.matches(':disabled')) focused.focus();
        else focusFirstAmount();
      }
    } finally {
      saving = false;
    }
  }
</script>

<RefundFrame title={t('refund.title')} {error} onclose={cancel} onenter={save} bind:dialog>
  {#snippet left()}
    {#if purchase}
      <RefundPurchase {name} date={purchase.date} amount={purchase.amount} refunded={purchase.refunded} {currency} />
      <div class="lines-box">
        <div class="box-head">
          <h3>{t('refund.lines')}</h3>
          <button class="link" type="button" onclick={fillFull}>{t('refund.full')}</button>
        </div>
        <ul class="lines">
          {#each lines as row, i (row.id)}
            <li>
              <span class="what">
                <strong>{row.line.category_name ?? ''}</strong>
                {#if propertiesOn && row.line.asset_name}<small class="muted">{row.line.asset_name}</small>{/if}
                <small class="muted num" id="refund-left-{row.id}">{t('refund.left', { amount: money(row.left, currency) })}</small>
              </span>
              <input
                class="input num line-amount"
                aria-label={t('refund.line_amount', { n: i + 1 })}
                aria-describedby="refund-left-{row.id}"
                aria-invalid={isAboveLeft(row)}
                disabled={row.left === 0}
                bind:value={row.amountText}
                use:amountMask
                maxlength={maxAmountLength}
                inputmode="decimal"
                autocomplete="off"
              />
            </li>
          {/each}
        </ul>
      </div>
    {/if}
  {/snippet}

  {#snippet right()}
    {#if purchase}
      <label class="field">
        {t('refund.date')}
        <input class="input" type="date" min={purchase.date} max={today()} bind:value={date} />
      </label>
      <div class="payouts" class:foreign={anyForeign} class:several={!single}>
        <h3>{t('refund.accounts')}</h3>
        <div class="payout-row heads muted" aria-hidden="true">
          <span>{t('tx.account')}</span>
          <span>{t('refund.amount_in', { currency })}</span>
          {#if anyForeign}<span>{t('refund.received')}</span>{/if}
        </div>
        {#each payouts as row, i (row.key)}
          <div class="payout payout-row">
            <select class="input" aria-label={t('refund.account', { n: i + 1 })} bind:value={row.accountId} onchange={() => (row.receivedText = '')}>
              <option value={null}>{t('refund.choose_account')}</option>
              {#each choicesFor(row) as account (account.id)}<option value={account.id}>{account.name} · {account.currency}</option>{/each}
            </select>
            {#if single}
              <input class="input num payout-amount" aria-label={t('refund.account_amount', { n: i + 1 })} value={amountInput(total)} readonly tabindex="-1" />
            {:else}
              <input class="input num payout-amount" aria-label={t('refund.account_amount', { n: i + 1 })} bind:value={row.amountText} use:amountMask maxlength={maxAmountLength} inputmode="decimal" autocomplete="off" />
            {/if}
            {#if isForeign(row)}
              <span class="received">
                <input class="input num payout-received" aria-label={t('refund.account_received', { n: i + 1, currency: accountOf(row)?.currency ?? '' })} bind:value={row.receivedText} use:amountMask maxlength={maxAmountLength} inputmode="decimal" autocomplete="off" />
                <span class="muted" aria-hidden="true">{accountOf(row)?.currency}</span>
              </span>
            {/if}
            {#if !single}
              <button class="btn icon ghost remove" type="button" aria-label={t('refund.remove_account', { n: i + 1 })} onclick={() => removeAccount(i)}><Icon name="close" size={16} /></button>
            {/if}
          </div>
        {/each}
        <div class="box-head">
          <span class="num" class:expense={unassigned !== 0} role="status">{single ? '' : t('tx.remaining', { amount: amountInput(unassigned) })}</span>
          {#if payouts.length < maxAccounts && payouts.length < accounts.length}
            <button class="link" type="button" onclick={addAccount}>+ {t('refund.add_account')}</button>
          {/if}
        </div>
      </div>
      <p class="total"><span class="muted">{t('refund.total')}</span><strong class="num">{money(total, currency)}</strong></p>
    {/if}
  {/snippet}

  {#snippet actions()}
    {#if loadFailed}<button class="btn" type="button" onclick={start} disabled={loading}>{t('common.retry')}</button>{/if}
    <button class="btn" type="button" onclick={cancel} disabled={saving}>{t('common.cancel')}</button>
    <button class="btn primary" type="button" aria-keyshortcuts="Enter" onclick={save} disabled={saving || loading || !purchase || loadFailed}>{t('common.save')} <span class="key" aria-hidden="true">(Enter)</span></button>
  {/snippet}
</RefundFrame>

<style>
  h3 {
    margin: 0;
    font-size: 12px;
    font-weight: 600;
    color: var(--muted);
  }

  .lines-box {
    flex: 0 1 auto;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .box-head {
    flex: none;
    min-height: 18px;
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 8px;
    font-size: 12px;
    font-weight: 600;
  }

  .link {
    border: 0;
    background: transparent;
    padding: 0;
    color: var(--accent-ink);
    font-size: 12px;
    font-weight: 600;
    text-decoration: underline;
    cursor: pointer;
  }

  .lines {
    min-height: 0;
    margin: 0 -3px;
    padding: 3px;
    overflow-y: auto;
    scrollbar-width: thin;
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .lines li {
    flex: none;
    display: grid;
    grid-template-columns: minmax(0, 1fr) 130px;
    align-items: center;
    gap: 12px;
  }

  .what {
    display: flex;
    flex-direction: column;
    gap: 1px;
    font-size: 13px;
    overflow-wrap: anywhere;
  }

  .what small {
    font-size: 12px;
  }

  .line-amount,
  .payout-amount,
  .payout-received {
    padding: 0 8px;
    text-align: right;
  }

  .line-amount[aria-invalid='true'] {
    border-color: var(--expense);
    color: var(--expense);
  }

  .input:disabled,
  .input:read-only:not(select, [type='date']) {
    background: var(--surface-2);
    color: var(--muted);
  }

  .payouts {
    flex: none;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .payout-row {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 108px;
    align-items: center;
    gap: 6px;
  }

  .several .payout-row {
    grid-template-columns: minmax(0, 1fr) 108px 28px;
  }

  .foreign .payout-row {
    grid-template-columns: minmax(0, 1fr) 108px 132px;
  }

  .foreign.several .payout-row {
    grid-template-columns: minmax(0, 1fr) 108px 132px 28px;
  }

  .payout-row select.input {
    padding: 0 4px 0 8px;
  }

  .heads {
    font-size: 12px;
    font-weight: 600;
    text-align: right;
  }

  .heads span:first-child {
    text-align: left;
  }

  .received {
    position: relative;
  }

  .received .input {
    padding-right: 34px;
  }

  .received span {
    position: absolute;
    right: 8px;
    top: 50%;
    transform: translateY(-50%);
    font-size: 11px;
    font-weight: 600;
  }

  .remove {
    grid-column: -2 / -1;
    width: 28px;
  }

  .total {
    flex: none;
    margin: 0;
    padding-top: 8px;
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    border-top: 2px solid var(--line);
  }

  .total strong {
    font-size: 24px;
  }

  .key {
    font-weight: 500;
    opacity: 0.75;
  }
</style>
