import { confirmDialog } from './confirm.svelte';

const tabStops = 'button:not(:disabled), input:not(:disabled), [data-scrolls]';

export function modal(node: HTMLElement, onclose: () => void) {
  const opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;

  function moveFocus(step: number) {
    const stops = [...node.querySelectorAll<HTMLElement>(tabStops)];
    const current = stops.findIndex((stop) => stop === document.activeElement);
    const next = current < 0 && step < 0 ? stops.length - 1 : (current + step + stops.length) % stops.length;
    stops[next]?.focus();
  }

  function onKeydown(event: KeyboardEvent) {
    if (confirmDialog.request) return;
    event.stopPropagation();
    if (event.key === 'Tab') {
      event.preventDefault();
      moveFocus(event.shiftKey ? -1 : 1);
    } else if (event.key === 'Escape') {
      event.preventDefault();
      onclose();
    }
  }

  window.addEventListener('keydown', onKeydown, true);
  return {
    destroy() {
      window.removeEventListener('keydown', onKeydown, true);
      if (opener?.isConnected) opener.focus();
    },
  };
}
