<script lang="ts">
  import { t } from '$lib/i18n/index.svelte';
  import { dismissToast, toasts, type Toast } from '$lib/toast.svelte';
  import Icon from './Icon.svelte';

  const icons = { success: 'check', info: 'info', warning: 'alert', error: 'alert' };

  function runAction(item: Toast) {
    dismissToast(item.id);
    item.action?.run();
  }
</script>

{#if toasts.length > 0}
  <div class="toasts">
    {#each toasts as item (item.id)}
      <div class="toast {item.kind}" role={item.kind === 'error' || item.kind === 'warning' ? 'alert' : 'status'}>
        <span class="mark"><Icon name={icons[item.kind]} size={20} stroke={2} /></span>
        <span class="text">{item.text}</span>
        {#if item.action}
          <button class="btn ghost action" type="button" onclick={() => runAction(item)}>{item.action.label}</button>
        {/if}
        <button class="btn icon ghost close" type="button" aria-label={t('common.close')} onclick={() => dismissToast(item.id)}><Icon name="close" size={16} stroke={2} /></button>
      </div>
    {/each}
  </div>
{/if}

<style>
  .toasts {
    position: fixed;
    left: 244px;
    bottom: 12px;
    z-index: 100;
    width: min(340px, calc(50vw - 230px));
    display: flex;
    flex-direction: column-reverse;
    gap: 6px;
    pointer-events: none;
  }

  .toast {
    pointer-events: auto;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 6px 6px 14px;
    background: var(--surface);
    color: var(--ink);
    border: 1px solid var(--line);
    border-left: 4px solid var(--accent);
    border-radius: var(--radius-s);
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.14);
    font-size: 13px;
    font-weight: 500;
    line-height: 1.45;
  }

  .toast.info {
    border-left-color: var(--muted);
  }

  .toast.warning,
  .toast.error {
    border-left-color: var(--expense);
  }

  .mark {
    display: flex;
    flex: none;
    color: var(--accent);
  }

  .info .mark {
    color: var(--muted);
  }

  .warning .mark,
  .error .mark {
    color: var(--expense);
  }

  .text {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .action {
    height: 32px;
    padding: 0 10px;
    color: var(--accent-ink);
  }

  .close {
    flex: none;
    width: 32px;
    height: 32px;
    color: var(--muted);
  }
</style>
