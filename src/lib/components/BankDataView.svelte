<script lang="ts">
  import { closeOnBackdrop } from '$lib/backdrop';
  import { onMount } from 'svelte';
  import type { BankData } from '$lib/api';
  import { dateLabel, signedMoney } from '$lib/format';
  import { t } from '$lib/i18n/index.svelte';
  import { modal } from '$lib/modal';
  import Icon from './Icon.svelte';

  let { rows, error, onclose }: { rows: BankData[]; error: string; onclose: () => void } = $props();

  let body = $state<HTMLDivElement>();

  onMount(() => body?.focus());

  function details(row: BankData) {
    return [
      { label: 'bank_data.bank', value: t(`bank.${row.bank}`) },
      { label: 'bank_data.imported_on', value: dateLabel(row.imported_on) },
      { label: 'tx.account', value: row.account_name },
      { label: 'bank_data.transaction_date', value: dateLabel(row.transaction_date) },
      { label: 'bank_data.booking_date', value: dateLabel(row.booking_date) },
      { label: 'tx.amount', value: signedMoney(row.amount, row.currency, 2) },
      { label: 'bank_data.counterparty', value: row.counterparty },
      { label: 'bank_data.counterparty_number', value: row.counterparty_number },
      { label: 'bank_data.text', value: row.title },
    ];
  }
</script>

<div class="scrim" role="presentation" {...closeOnBackdrop(onclose)}>
  <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="bank-data-title" tabindex="-1" use:modal={onclose}>
    <div class="head">
      <h2 id="bank-data-title">{t('bank_data.title')}</h2>
      <button class="btn icon ghost" type="button" aria-label={t('common.close')} title="Esc" onclick={onclose}><Icon name="close" size={18} stroke={2} /></button>
    </div>
    <div class="body" data-scrolls tabindex="-1" role="group" aria-labelledby="bank-data-title" bind:this={body}>
      {#if error}<p class="error" role="alert">{error}</p>{/if}
      {#each rows as row, index (index)}
        <section class:second={index > 0}>
          {#if rows.length > 1}<h3 class="row">{t('bank_data.row', { n: index + 1 })}</h3>{/if}
          <dl>
            {#each details(row) as { label, value } (label)}
              <dt>{t(label)}</dt>
              <dd>{value || '–'}</dd>
            {/each}
          </dl>
          <h3>{t('bank_data.columns')}</h3>
          <dl>
            {#each row.columns as column, position (position)}
              <dt>{column.name ?? t('bank_data.column', { n: position + 1 })}</dt>
              <dd>{column.value || '–'}</dd>
            {/each}
          </dl>
        </section>
      {/each}
    </div>
  </div>
</div>

<style>
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 65;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 12px;
    background: var(--scrim);
  }

  .dialog {
    width: 640px;
    max-width: 100%;
    max-height: 100%;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    background: var(--surface);
    color: var(--ink);
    border: 1px solid var(--line);
    border-radius: var(--radius);
  }

  .head {
    flex: none;
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 8px 16px 4px 24px;
  }

  h2 {
    font-size: 18px;
    font-weight: 700;
  }

  .body {
    min-height: 0;
    padding: 8px 24px 20px;
    overflow-y: auto;
    scrollbar-width: thin;
  }

  .body:focus {
    outline: 0;
  }

  .body:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: -2px;
  }

  .second {
    margin-top: 20px;
    padding-top: 20px;
    border-top: 2px solid var(--line);
  }

  h3 {
    margin: 16px 0 8px;
    font-size: 14px;
  }

  .row {
    margin-top: 0;
  }

  dl {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 2fr);
    gap: 8px 16px;
    margin: 0;
    font-size: 13px;
  }

  dt {
    color: var(--muted);
  }

  dt,
  dd {
    margin: 0;
    overflow-wrap: anywhere;
  }

  p {
    margin: 0;
  }
</style>
