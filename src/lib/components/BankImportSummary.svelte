<script lang="ts">
  import type { BankImportNumber, SavedBankImport } from '$lib/api';
  import { dateLabel, money, shortNumber } from '$lib/format';
  import { t } from '$lib/i18n/index.svelte';

  let {
    saved,
    numbers,
    twoRowTransfers,
    onclose,
  }: { saved: SavedBankImport; numbers: BankImportNumber[]; twoRowTransfers: number; onclose: () => void } = $props();

  const counts = $derived(
    [
      { label: t('month.expenses'), count: saved.expenses },
      { label: t('month.incomes'), count: saved.income },
      { label: t('month.transfers'), count: saved.transfers },
      { label: t('import.summary.refunds'), count: saved.refunds },
      { label: t('import.summary.linked'), count: saved.linked },
      { label: t('import.summary.numbers_linked'), count: saved.numbers_linked },
      { label: t('import.summary.skipped'), count: saved.skipped },
      { label: t('import.summary.repeated'), count: saved.summary.repeated },
      { label: t('import.summary.zero_amount'), count: saved.summary.zero_amount },
      { label: t('import.summary.not_completed'), count: saved.summary.not_completed },
      ...saved.summary.before_opening.map((entry) => ({ label: t('import.summary.before_opening', { name: entry.account_name }), count: entry.rows })),
      ...saved.summary.not_imported.map((entry) => ({ label: t('import.summary.not_imported', { numbers: shortNumbers(entry.number_ids) }), count: entry.rows })),
    ].filter(({ count }) => count > 0),
  );

  function shortNumbers(ids: number[]): string {
    return numbers
      .filter((number) => ids.includes(number.id))
      .map((number) => shortNumber(number.last_four))
      .join(', ');
  }
</script>

<section class="card" aria-labelledby="import-summary-title">
  <h2 id="import-summary-title">{t(saved.batch_id === null ? 'import.summary.nothing_saved' : 'import.summary.title')}</h2>
  {#if counts.length > 0}
    <dl>
      {#each counts as { label, count }, index (index)}
        <dt>{label}</dt>
        <dd class="num">{count}</dd>
      {/each}
    </dl>
  {/if}
  {#if saved.balance_checks.length > 0}
    <ul class="checks">
      {#each saved.balance_checks as check (check.account_id)}
        {@const currency = check.currency}
        <li class:warn={check.difference !== 0}>
          <strong>{check.account_name}:</strong>
          {check.difference === 0
            ? t('import.summary.balance_ok')
            : t('import.summary.balance_differs', {
                date: dateLabel(check.date),
                bank: money(check.bank_balance, currency),
                app: money(check.app_balance, currency),
                difference: money(check.difference, currency),
              })}
        </li>
      {/each}
    </ul>
  {/if}
  {#if twoRowTransfers > 0}<p class="muted">{t('import.summary.two_rows', { count: twoRowTransfers })}</p>{/if}
  <div class="actions">
    <button class="btn primary" type="button" onclick={onclose}>{t('import.summary.close')}</button>
  </div>
</section>

<style>
  .card {
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  dl {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 8px 24px;
    margin: 0;
  }

  p {
    margin: 0;
  }

  .checks {
    display: flex;
    flex-direction: column;
    gap: 4px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .checks .warn {
    color: var(--warn-fg);
  }

  dt {
    overflow-wrap: anywhere;
  }

  dd {
    margin: 0;
    font-weight: 700;
    text-align: right;
  }

  .actions {
    display: flex;
    justify-content: flex-end;
  }
</style>
