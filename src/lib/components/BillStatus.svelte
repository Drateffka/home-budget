<script lang="ts">
  import type { BillStatus } from '$lib/api';
  import { t } from '$lib/i18n/index.svelte';
  import Icon from './Icon.svelte';

  let { status, compact = false }: { status: BillStatus; compact?: boolean } = $props();

  const shortText = $derived(['paid', 'late', 'missing', 'unusual', 'skipped'].includes(status) ? t(`bills.short.${status}`) : '');
</script>

<span class="bill-status {status}" class:compact>
  {#if status !== 'none'}<Icon name={status === 'late' ? 'paid' : status} size={compact ? 13 : 14} stroke={2.25} />{/if}
  {#if compact}
    {#if shortText}<span aria-hidden="true">{shortText}</span>{/if}
  {:else}
    <span>{t(`bills.status.${status}`)}</span>
  {/if}
</span>

<style>
  .bill-status {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 4px;
    min-height: 24px;
    padding: 2px 8px;
    border-radius: 999px;
    border: 1px solid transparent;
    font-size: 12px;
    font-weight: 600;
    white-space: nowrap;
  }

  .compact {
    width: 52px;
    height: 26px;
    padding: 0 4px;
    font-size: 11px;
  }

  .paid {
    background: var(--ok-bg);
    color: var(--ok-fg);
  }

  .late {
    background: var(--ok-bg);
    color: var(--ok-fg);
    border-color: var(--ok-fg);
  }

  .missing {
    background: var(--bad-bg);
    color: var(--bad-fg);
  }

  .unusual {
    background: var(--warn-bg);
    color: var(--warn-fg);
    border-color: var(--warn-fg);
  }

  .skipped {
    background: var(--na-bg);
    color: var(--na-fg);
  }

  .pending {
    background: transparent;
    color: var(--muted);
    border: 1px dashed var(--muted);
  }

  .none {
    background: transparent;
    color: var(--muted);
    border: 1px dashed var(--line);
  }
</style>
