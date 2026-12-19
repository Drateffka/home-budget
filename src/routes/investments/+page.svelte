<script lang="ts">
  import { goto } from '$app/navigation';
  import { api, type Account, type Currency, type Investment, type InvestmentList, type InvestmentType } from '$lib/api';
  import { app } from '$lib/app.svelte';
  import { dateLabel, money, signedMoney, signedPercent, today } from '$lib/format';
  import { errorText, t } from '$lib/i18n/index.svelte';
  import Icon from '$lib/components/Icon.svelte';
  import InvestmentDialog from '$lib/components/InvestmentDialog.svelte';

  const enabled = $derived(app.settings.module_investments === '1');

  let list = $state<InvestmentList | null>(null);
  let loadError = $state('');
  let creating = $state<{ accounts: Account[]; currencies: Currency[]; types: InvestmentType[] } | null>(null);
  let opener: HTMLElement | null = null;

  $effect(() => {
    if (!enabled) goto('/', { replaceState: true });
  });

  $effect(() => {
    void app.version;
    if (!enabled) return;
    api.listInvestments(today()).then(
      (result) => {
        list = result;
        loadError = '';
      },
      (e) => (loadError = errorText(e)),
    );
  });

  const active = $derived(list?.investments.filter((i) => !i.closed) ?? []);
  const closed = $derived(list?.investments.filter((i) => i.closed) ?? []);
  const groups = $derived(
    active.reduce<{ type: string; items: Investment[] }[]>((all, item) => {
      const type = item.type_name ?? '';
      const group = all.find((g) => g.type === type);
      if (group) group.items.push(item);
      else all.push({ type, items: [item] });
      return all;
    }, []),
  );

  async function openNew() {
    opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    const [accounts, currencies, types] = await Promise.all([api.listAccounts(app.month), api.listCurrencies(), api.listInvestmentTypes()]);
    creating = { accounts, currencies, types };
  }

  function closeNew() {
    creating = null;
    opener?.focus();
    opener = null;
  }

  function gainText(item: Investment) {
    return signedMoney(item.gain, item.currency);
  }
</script>

{#snippet gain(item: Investment)}
  <span class:income={item.gain > 0} class:expense={item.gain < 0}>{gainText(item)}</span>
  {#if item.return_rate !== null}<span class="muted small">({signedPercent(item.return_rate)})</span>{/if}
{/snippet}

<div class="page">
  <div class="page-head">
    <h1>{t('investments.title')}</h1>
    {#if list && list.investments.length > 0}
      <button class="btn primary" type="button" onclick={openNew}><Icon name="plus" size={18} stroke={2} />{t('investments.new')}</button>
    {/if}
  </div>

  {#if loadError}
    <p class="error" role="alert">{loadError}</p>
  {:else if list && list.investments.length === 0}
    <div class="card empty-state">
      <p>{t('investments.empty')}</p>
      <button class="btn primary" type="button" onclick={openNew}><Icon name="plus" size={18} stroke={2} />{t('investments.new')}</button>
    </div>
  {:else if list}
    {#if active.length > 0}
      <section class="card summary" aria-label={t('investments.summary')}>
        <span class="num big">{money(list.total_value, app.baseCurrency, 0)}</span>
        {#if list.gain_rate !== null}
          <span class="num big" class:income={list.gain_rate > 0} class:expense={list.gain_rate < 0}>{signedPercent(list.gain_rate)}</span>
        {/if}
      </section>

      <div class="card table-card">
        <table>
          <thead>
            <tr>
              <th scope="col">{t('investments.col_name')}</th>
              <th scope="col" class="r">{t('investments.col_value')}</th>
              <th scope="col" class="r">{t('investments.col_paid_in')}</th>
              <th scope="col" class="r">{t('investments.col_gain')}</th>
            </tr>
          </thead>
          <tbody>
            {#each groups as group (group.type)}
              <tr class="group"><th scope="rowgroup" colspan="4">{group.type}</th></tr>
              {#each group.items as item (item.id)}
                <tr>
                  <th scope="row" class="name-cell">
                    <a class="name" href="/investments/{item.id}">{item.name}</a>
                    <span class="muted small">{item.currency}</span>
                  </th>
                  <td class="r num">
                    {money(item.value, item.currency, 0)}
                    {#if item.value_date}<span class="muted small block">{t('investments.as_of', { date: dateLabel(item.value_date) })}</span>{/if}
                  </td>
                  <td class="r num">{money(item.paid_in, item.currency, 0)}</td>
                  <td class="r num">{@render gain(item)}</td>
                </tr>
              {/each}
            {/each}
          </tbody>
        </table>
      </div>
    {/if}

    {#if closed.length > 0}
      <details class="closed">
        <summary>{t('investments.closed_list', { count: closed.length })}</summary>
        <div class="card table-card">
          <table>
            <tbody>
              {#each closed as item (item.id)}
                <tr>
                  <th scope="row" class="name-cell">
                    <a class="name" href="/investments/{item.id}">{item.name}</a>
                    <span class="muted small">{item.type_name ?? ''} · {t('investments.sold_on', { date: dateLabel(item.closed_on ?? '') })}</span>
                  </th>
                  <td class="r num">{@render gain(item)}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
      </details>
    {/if}
  {/if}
</div>

{#if creating}
  <InvestmentDialog accounts={creating.accounts} currencies={creating.currencies} types={creating.types} onclose={closeNew} onsaved={(id) => goto(`/investments/${id}`)} />
{/if}

<style>
  .summary {
    display: flex;
    gap: 28px;
    align-items: baseline;
  }

  .big {
    font-size: 24px;
    font-weight: 700;
  }

  .empty-state {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    flex-wrap: wrap;
  }

  .empty-state p {
    margin: 0;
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
    padding: 10px 16px;
    text-align: left;
    border-top: 1px solid var(--line);
    vertical-align: top;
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

  .group th {
    font-size: 12px;
    font-weight: 600;
    color: var(--muted);
    background: var(--surface-2, transparent);
  }

  .name-cell {
    font-weight: 400;
  }

  .name {
    display: block;
    font-weight: 600;
    color: var(--accent-ink);
    text-decoration: none;
  }

  .name:hover {
    text-decoration: underline;
  }

  .small {
    font-size: 12px;
  }

  .block {
    display: block;
  }

  .closed summary {
    cursor: pointer;
    font-weight: 600;
    font-size: 13px;
    color: var(--muted);
    padding: 4px 0;
  }

  .closed .table-card {
    margin-top: 8px;
  }
</style>
