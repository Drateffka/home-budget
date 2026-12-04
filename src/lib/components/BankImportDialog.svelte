<script lang="ts">
  import { closeOnBackdrop } from '$lib/backdrop';
  import type { Snippet } from 'svelte';
  import type { BankImportRow } from '$lib/api';
  import { dateLabel, signedMoney } from '$lib/format';
  import { t } from '$lib/i18n/index.svelte';
  import { modal } from '$lib/modal';
  import Icon from './Icon.svelte';

  let { title, row, fit = false, onclose, children }: { title: string; row: BankImportRow; fit?: boolean; onclose: () => void; children: Snippet } = $props();
</script>

<div class="scrim" role="presentation" {...closeOnBackdrop(onclose)}>
  <div class="dialog" class:fit role="dialog" aria-modal="true" aria-labelledby="import-dialog-title" tabindex="-1" use:modal={onclose}>
    <div class="head">
      <h2 id="import-dialog-title">{title}</h2>
      <span class="num">{dateLabel(row.transaction_date)}</span>
      <strong class="num">{signedMoney(row.amount, row.currency, 2)}</strong>
      <button class="btn icon ghost" type="button" aria-label={t('common.close')} title="Esc" onclick={onclose}><Icon name="close" size={18} stroke={2} /></button>
    </div>
    {@render children()}
  </div>
</div>

<style>
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 50;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 12px;
    background: var(--scrim);
  }

  .dialog {
    width: 640px;
    max-width: 100%;
    height: 560px;
    max-height: 100%;
    display: flex;
    flex-direction: column;
    gap: 10px;
    overflow: hidden;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--radius);
  }

  .fit {
    height: auto;
    max-height: min(100%, 560px);
  }

  .head {
    flex: none;
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 8px 16px 0 24px;
  }

  h2 {
    min-width: 0;
    margin-right: auto;
    font-size: 18px;
    font-weight: 700;
  }

  .head span,
  .head strong {
    white-space: nowrap;
  }

  .dialog :global(.body) {
    flex: 1 1 0;
    min-height: 0;
    padding: 2px 24px 16px;
    overflow-y: auto;
    scrollbar-width: thin;
    font-size: 13px;
  }

  .fit :global(.body) {
    flex: 0 1 auto;
  }

  .dialog :global(.body:focus) {
    outline: 0;
  }

  .dialog :global(.body:focus-visible) {
    outline: 2px solid var(--accent);
    outline-offset: -2px;
  }

  .dialog :global(ul) {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .dialog :global(li) {
    border-bottom: 1px solid var(--line);
  }

  .dialog :global(:where(.choice)) {
    display: grid;
    grid-template-columns: 76px minmax(0, 1fr) auto;
    align-items: center;
    gap: 2px 12px;
    width: 100%;
    min-height: 40px;
    padding: 8px;
    border: 0;
    border-radius: var(--radius-s);
    background: transparent;
    text-align: left;
    cursor: pointer;
  }

  .dialog :global(:where(.choice:hover:not(:disabled))) {
    background: var(--surface-2);
  }

  .dialog :global(:where(.choice[aria-pressed='true'])) {
    background: var(--accent-soft);
    color: var(--accent-ink);
  }

  .dialog :global(:where(.choice:focus-visible)) {
    outline: 2px solid var(--accent);
    outline-offset: -2px;
  }

  .dialog :global(:where(.choice:disabled)) {
    color: var(--muted);
    cursor: not-allowed;
  }

  .dialog :global(.what) {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
    overflow-wrap: anywhere;
  }

  .dialog :global(:where(.reason)) {
    grid-column: 2 / -1;
    color: var(--warn-fg);
  }
</style>
