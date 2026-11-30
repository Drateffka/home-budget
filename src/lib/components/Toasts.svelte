<script lang="ts">
  import { t } from '$lib/i18n/index.svelte';
  import { dismissToast, toasts, type Toast } from '$lib/toast.svelte';
  import Icon from './Icon.svelte';

  const icons = { success: 'check', info: 'info', warning: 'alert', error: 'alert' };

  const cornerGap = 12;
  const footerGap = 8;

  let stack = $state<HTMLDivElement>();

  $effect(() => {
    if (stack) return keepFootersClear(stack);
  });

  function keepFootersClear(element: HTMLDivElement) {
    let bottom = cornerGap;
    let windowSize = '';
    let frame = 0;

    function isOnTop(button: Element, box: DOMRect): boolean {
      const hit = document.elementsFromPoint(box.left + box.width / 2, box.top + box.height / 2).find((found) => !element.contains(found));
      return !!hit && button.contains(hit);
    }

    function place() {
      const size = `${window.innerWidth}x${window.innerHeight}`;
      if (size !== windowSize) bottom = cornerGap;
      windowSize = size;
      element.style.bottom = `${bottom}px`;
      for (const button of document.querySelectorAll('[data-dialog-footer] button')) {
        const box = button.getBoundingClientRect();
        const own = element.getBoundingClientRect();
        const covers = own.left < box.right && own.right > box.left && own.top < box.bottom && own.bottom > box.top;
        if (!covers || !isOnTop(button, box)) continue;
        bottom += own.bottom - box.top + footerGap;
        element.style.bottom = `${bottom}px`;
      }
      frame = requestAnimationFrame(place);
    }

    place();
    return () => cancelAnimationFrame(frame);
  }

  function runAction(item: Toast) {
    dismissToast(item.id);
    item.action?.run();
  }
</script>

{#if toasts.length > 0}
  <div class="toasts" bind:this={stack}>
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
    right: 12px;
    bottom: 12px;
    z-index: 100;
    width: min(340px, calc(50% - 272px));
    display: flex;
    flex-direction: column-reverse;
    gap: 6px;
    pointer-events: none;
  }

  .toast {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: flex-end;
    gap: 4px 10px;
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

  .toast button {
    pointer-events: auto;
  }

  .text {
    flex: 1 1 90px;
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
