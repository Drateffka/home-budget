<script lang="ts">
  import { api, type Loan, type LoanDirection } from '$lib/api';
  import { app, openQuickAdd, resetSharedFilters, showAccountTransactions } from '$lib/app.svelte';
  import { dateLabel, money, moneyShort } from '$lib/format';
  import { errorText, t } from '$lib/i18n/index.svelte';
  import { toast } from '$lib/toast.svelte';
  import Icon from '$lib/components/Icon.svelte';
  import ForgiveLoan from '$lib/components/ForgiveLoan.svelte';

  let { loans, onedit }: { loans: Loan[]; onedit: (id: number) => void } = $props();

  const directions: LoanDirection[] = ['lent', 'borrowed'];
  const lists = $derived(
    directions
      .map((direction) => {
        const items = loans.filter((loan) => !loan.settled && loan.direction === direction);
        const total = items.reduce((sum, loan) => sum + (loan.base_remaining ?? 0), 0);
        return { direction, items, total: direction === 'borrowed' ? -total : total };
      })
      .filter((list) => list.items.length > 0),
  );
  const settled = $derived(loans.filter((loan) => loan.settled));

  function amount(minor: number, currency: string) {
    return money(minor, currency, minor % 100 === 0 ? 0 : 2);
  }

  function settledLabel(loan: Loan) {
    const date = loan.settled_on ? dateLabel(loan.settled_on) : '';
    return t(loan.settled_by === 'forgiveness' ? 'loans.forgiven_on' : 'loans.repaid_on', { date });
  }

  let forgiving = $state<Loan | null>(null);

  function repay(loan: Loan) {
    openQuickAdd(null, {
      kind: 'transfer',
      description: t('loans.repay', { name: loan.name }),
      amount: loan.remaining,
      loan: { id: loan.id, side: loan.direction === 'lent' ? 'from' : 'to' },
    });
  }

  async function addInterest(loan: Loan) {
    const kind = loan.direction === 'lent' ? 'income' : 'expense';
    try {
      const categories = await api.listCategories();
      const interest = categories.find((c) => c.kind === kind && c.scope === 'general' && !c.archived && ['odsetki', 'interest'].includes(c.name.trim().toLowerCase()));
      openQuickAdd(null, { kind, description: t('loans.interest', { name: loan.name }), categoryId: interest?.id ?? null, loan: { id: loan.id, side: 'none' } });
    } catch (e) {
      toast.error(errorText(e));
    }
  }

  function showHistory(loan: Loan) {
    resetSharedFilters();
    app.accountFilter = [loan.id];
    if (loan.settled_on) app.month = loan.settled_on.slice(0, 7);
    app.wholeYear = true;
    app.last12 = false;
  }
</script>

<section class="loans" aria-labelledby="loans-title">
  <h2 id="loans-title">{t('loans.title')}</h2>
  {#each lists as list (list.direction)}
    <div class="list-head">
      <h3 class="muted" id="loans-{list.direction}">{t(`loans.list.${list.direction}`)}</h3>
      <span class="num strong" class:expense={list.total < 0}>{moneyShort(list.total, app.baseCurrency)}</span>
    </div>
    <div class="card table-card">
      <table aria-labelledby="loans-{list.direction}">
        <thead>
          <tr>
            <th scope="col" class="who">{t('loans.who')}</th>
            <th scope="col" class="num-col">{t('loans.remaining')}</th>
            <th scope="col">{t('loans.last_repayment')}</th>
            <th scope="col">{t('loans.due_date')}</th>
            <th scope="col" class="actions-col"><span class="visually-hidden">{t('loans.actions')}</span></th>
          </tr>
        </thead>
        <tbody>
          {#each list.items as loan (loan.id)}
            <tr>
              <td class="who strong">{loan.name}</td>
              <td class="num num-col">{amount(loan.remaining, loan.currency)}</td>
              <td class="num">
                {#if loan.last_repayment}{dateLabel(loan.last_repayment.date)} · {amount(loan.last_repayment.amount, loan.currency)}{:else}<span class="muted">–</span>{/if}
              </td>
              <td class="num">
                {#if loan.due_date}{dateLabel(loan.due_date)}{:else}<span class="muted">–</span>{/if}
                {#if loan.overdue}<span class="pill bad">{t('loans.overdue')}</span>{/if}
              </td>
              <td class="actions-col">
                <div class="actions">
                  <button class="btn ghost icon-btn" type="button" aria-label={t('loans.transactions', { name: loan.name })} title={t('loans.transactions', { name: loan.name })} onclick={() => showAccountTransactions(loan.id)}><Icon name="eye" size={16} /></button>
                  <button class="btn ghost icon-btn" type="button" aria-label={t('loans.repay', { name: loan.name })} title={t('loans.repay', { name: loan.name })} onclick={() => repay(loan)}><Icon name="transfer" size={16} /></button>
                  <button class="btn ghost icon-btn" type="button" aria-label={t('loans.interest', { name: loan.name })} title={t('loans.interest', { name: loan.name })} onclick={() => addInterest(loan)}><Icon name="percent" size={16} /></button>
                  <button class="btn ghost icon-btn" type="button" aria-label={t('loans.forgive', { name: loan.name })} title={t('loans.forgive', { name: loan.name })} onclick={() => (forgiving = loan)}><Icon name="forgive" size={16} /></button>
                  <button class="btn ghost icon-btn" type="button" aria-label={t('loans.edit', { name: loan.name })} title={t('loans.edit', { name: loan.name })} onclick={() => onedit(loan.id)}><Icon name="edit" size={16} /></button>
                </div>
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  {/each}
  {#if settled.length > 0}
    <details>
      <summary class="muted">{t('loans.settled', { count: settled.length })}</summary>
      <div class="card table-card">
        <table>
          <tbody>
            {#each settled as loan (loan.id)}
              <tr>
                <td class="who"><a href="/month" onclick={() => showHistory(loan)}>{loan.name}</a></td>
                <td class="muted">{t(`loans.direction.${loan.direction}`)}</td>
                <td class="num num-col">{settledLabel(loan)}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    </details>
  {/if}
</section>

{#if forgiving}
  <ForgiveLoan loan={forgiving} onclose={() => (forgiving = null)} />
{/if}

<style>
  .loans {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .loans > h2 {
    font-size: 18px;
  }

  .list-head {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
  }

  .list-head h3 {
    font-size: 15px;
    margin: 0;
  }

  .strong {
    font-weight: 600;
  }

  .expense {
    color: var(--expense);
  }

  .table-card {
    padding: 0;
    overflow-x: auto;
  }

  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 14px;
  }

  thead th {
    padding: 12px 8px;
    text-align: left;
    font-size: 12px;
    font-weight: 600;
    color: var(--muted);
  }

  tbody tr + tr,
  thead + tbody tr {
    border-top: 1px solid var(--line);
  }

  td {
    padding: 10px 8px;
    vertical-align: middle;
  }

  .who {
    padding-left: 18px;
  }

  .num {
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }

  .num-col {
    text-align: right;
  }

  .actions-col {
    width: 1%;
    padding-right: 12px;
  }

  .actions {
    display: flex;
    gap: 2px;
    justify-content: flex-end;
    white-space: nowrap;
  }

  .icon-btn {
    width: 34px;
    height: 34px;
    padding: 0;
    justify-content: center;
  }

  .pill {
    display: inline-flex;
    margin-left: 6px;
    padding: 2px 8px;
    border-radius: 999px;
    font-size: 11px;
    font-weight: 600;
    background: var(--bad-bg);
    color: var(--bad-fg);
  }

  summary {
    cursor: pointer;
    font-size: 13px;
    font-weight: 600;
  }

  details .table-card {
    margin-top: 8px;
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
