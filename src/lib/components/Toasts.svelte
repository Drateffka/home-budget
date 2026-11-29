<script lang="ts">
  import { t } from '$lib/i18n/index.svelte';
  import { onMount } from 'svelte';
  import { dismissToast, dockToasts, toastDock, toasts, undockToasts, type Toast } from '$lib/toast.svelte';
  import Icon from './Icon.svelte';

  let { docked = false }: { docked?: boolean } = $props();

  let dockId = $state(0);

  onMount(() => {
    if (!docked) return;
    dockId = dockToasts();
    return () => undockToasts(dockId);
  });

  const icons = { success: 'check', info: 'info', warning: 'alert', error: 'alert' };

  function runAction(item: Toast) {
    dismissToast(item.id);
    item.action?.run();
  }
</script>

{#if docked ? toasts.length > 0 && toastDock.stack.at(-1) === dockId : toastDock.stack.length === 0}
  <div class="toasts" class:docked>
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
    right: 24px;
    bottom: 24px;
    z-index: 100;
    width: min(380px, calc(100vw - 32px));
    display: flex;
    flex-direction: column;
    gap: 8px;
    pointer-events: none;
  }

  .toasts.docked {
    position: static;
    flex: none;
    align-self: flex-end;
    width: min(380px, 100%);
  }

  .toast {
    pointer-events: auto;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 6px 10px 14px;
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
