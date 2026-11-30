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

  type PayoutRow = { key: number; accountId: number | null; amountText: string; receivedText: string };

  const purchaseId = app.refund!.purchaseId;
  const maxAccounts = 4;
  const maxAmountLength = 13;

  let purchase = $state<Transaction | null>(null);
  let accounts = $state<Account[]>([]);
  let lineId = $state<number | null>(null);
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
  const split = $derived((purchase?.lines.length ?? 0) > 1);
  const refundable = $derived(purchase?.lines.filter((l) => leftOn(l) > 0) ?? []);
  const line = $derived(purchase?.lines.find((l) => l.id === lineId));
  const leftToRefund = $derived(line ? leftOn(line) : null);
  const lineProperty = $derived(split && propertiesOn ? line?.asset_name : null);
  const lineLabels = $derived(refundable.map(lineLabel));
  const single = $derived(payouts.length === 1);
  const anyForeign = $derived(payouts.some(isForeign));
  const total = $derived(sumOf(payouts));
  const aboveLeft = $derived(leftToRefund === null ? -1 : payouts.findIndex((_, i) => sumOf(payouts.slice(0, i + 1)) > leftToRefund));

  function leftOn(line: Line): number {
    return line.amount - (line.refunded ?? 0);
  }

  function sumOf(rows: PayoutRow[]): number {
    return rows.reduce((sum, p) => sum + (parseAmount(p.amountText) ?? 0), 0);
  }

  function lineLabel(choice: Line): string {
    const property = propertiesOn ? choice.asset_name : null;
    return [choice.category_name, t('refund.left', { amount: money(leftOn(choice), currency) }), property].filter(Boolean).join(' · ');
  }

  function choiceLabel(index: number): string {
    const label = lineLabels[index];
    if (lineLabels.indexOf(label) === lineLabels.lastIndexOf(label)) return label;
    return `${label} · ${t('refund.line_number', { n: (purchase?.lines.findIndex((l) => l.id === refundable[index].id) ?? 0) + 1 })}`;
  }

  function payout(accountId: number | null): PayoutRow {
    return { key: nextKey++, accountId, amountText: '', receivedText: '' };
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

  function resetSingleAmount() {
    if (!single) return;
    payouts[0].amountText = leftToRefund ? amountInput(leftToRefund) : '';
    payouts[0].receivedText = '';
  }

  function applyPurchase(found: Transaction) {
    const firstLoad = purchase === null;
    const previous = { lineId, leftToRefund };
    purchase = found;
    if (firstLoad) payouts = [payout(accounts.some((a) => a.id === found.account_id) ? found.account_id : null)];
    if (!split) lineId = found.lines[0]?.id ?? null;
    else if (firstLoad && refundable.length === 1) lineId = refundable[0].id ?? null;
    else if (!refundable.some((l) => l.id === lineId)) lineId = null;
    if (lineId !== previous.lineId || (leftToRefund !== previous.leftToRefund && total > (leftToRefund ?? 0))) resetSingleAmount();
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
    focusFirstField();
  }

  function focusFirstField() {
    const field = dialog?.querySelector<HTMLElement>(lineId === null ? '.line-choice' : '.payout-amount');
    field?.focus();
    if (field instanceof HTMLInputElement) field.select();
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

  async function addAccount() {
    payouts.push(payout(null));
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
    if (refundable.length === 0) return reject(t('error.refund_nothing_left'), split ? '.line-choice' : '.payout-amount', 0);
    if (!line?.id || leftToRefund === null) return reject(t('error.refund_line_invalid'), '.line-choice', 0);
    const withoutAccount = payouts.findIndex((p) => p.accountId === null);
    if (withoutAccount >= 0) return reject(t('error.account_required'), '.payout select', withoutAccount);
    const withoutAmount = payouts.findIndex((p) => (parseAmount(p.amountText) ?? 0) <= 0);
    if (withoutAmount >= 0) return reject(t('error.refund_payout_required'), '.payout-amount', withoutAmount);
    const foreign = payouts.filter(isForeign);
    const withoutReceived = foreign.findIndex((p) => (parseAmount(p.receivedText) ?? 0) <= 0);
    if (withoutReceived >= 0) return reject(t('error.refund_received_required'), '.payout-received', withoutReceived);
    if (aboveLeft >= 0) return reject(t('error.refund_above_left', { amount: money(leftToRefund, currency), category: line.category_name ?? '' }), '.payout-amount', aboveLeft);

    const input = {
      transaction_id: purchaseId,
      line_id: line.id,
      date,
      payouts: payouts.map((row) => ({
        account_id: row.accountId ?? 0,
        amount: parseAmount(row.amountText) ?? 0,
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
      if (lineId === null) focusFirstField();
      else if (!dialog?.contains(document.activeElement) || document.activeElement === dialog) {
        if (focused?.isConnected && dialog?.contains(focused) && !focused.matches(':disabled')) focused.focus();
        else focusFirstField();
      }
    } finally {
      saving = false;
    }
  }
</script>

<RefundFrame title={t('refund.title')} {error} loaded={!!purchase || loadFailed} onclose={cancel} onenter={save} bind:dialog>
  {#snippet left()}
    {#if purchase}
      <RefundPurchase {purchase} left={leftToRefund} {total} />
    {/if}
  {/snippet}

  {#snippet right()}
    {#if purchase}
      {#if split}
        <div class="field">
          <label for="refund-line">{t('refund.line')}</label>
          <select id="refund-line" class="input line-choice" title={line && lineLabel(line)} aria-describedby={lineProperty ? 'refund-line-property' : undefined} required bind:value={lineId} onchange={resetSingleAmount}>
            <option value={null}>{t('refund.choose_line')}</option>
            {#each refundable as choice, i (choice.id)}<option value={choice.id}>{choiceLabel(i)}</option>{/each}
          </select>
          {#if lineProperty}<small id="refund-line-property">{lineProperty}</small>{/if}
        </div>
      {/if}
      <label class="field">
        {t('refund.date')}
        <input class="input" type="date" min={purchase.date} max={today()} bind:value={date} />
      </label>
      <div class="payouts" class:foreign={anyForeign} class:several={!single}>
        <div class="payout-row payout-heads muted" aria-hidden="true">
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
            <input class="input num payout-amount" aria-label={t('refund.account_amount', { n: i + 1 })} aria-invalid={i === aboveLeft} bind:value={row.amountText} use:amountMask maxlength={maxAmountLength} inputmode="decimal" autocomplete="off" />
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
        {#if payouts.length < maxAccounts && payouts.length < accounts.length}
          <button class="link" type="button" onclick={addAccount}>+ {t('refund.add_account')}</button>
        {/if}
      </div>
    {/if}
  {/snippet}

  {#snippet actions()}
    {#if loadFailed}<button class="btn" type="button" onclick={start} disabled={loading}>{t('common.retry')}</button>{/if}
    <button class="btn" type="button" onclick={cancel} disabled={saving}>{t('common.cancel')}</button>
    <button class="btn primary" type="button" aria-keyshortcuts="Enter" onclick={save} disabled={saving || loading || !purchase || loadFailed}>{t('common.save')} <span class="key" aria-hidden="true">(Enter)</span></button>
  {/snippet}
</RefundFrame>

<style>
  .line-choice {
    padding: 0 4px 0 8px;
  }

  .field small {
    font-size: 12px;
    overflow-wrap: anywhere;
  }

  .link {
    align-self: flex-end;
    border: 0;
    background: transparent;
    padding: 0;
    color: var(--accent-ink);
    font-size: 12px;
    font-weight: 600;
    text-decoration: underline;
    cursor: pointer;
  }

  .payout-amount,
  .payout-received {
    padding: 0 8px;
    text-align: right;
  }

  .payout-amount[aria-invalid='true'] {
    border-color: var(--expense);
    color: var(--expense);
  }

  .payout-row {
    grid-template-columns: minmax(0, 1fr) 108px;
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

  .key {
    font-weight: 500;
    opacity: 0.75;
  }
</style>
