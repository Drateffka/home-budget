const NOT_TYPING = ['button', 'submit', 'reset', 'file', 'image'];

export function enterSavesFrom(target: EventTarget | null): boolean {
  if (!(target instanceof Element)) return false;
  if (target.closest('.new-category')) return false;
  if (target instanceof HTMLSelectElement || target instanceof HTMLTextAreaElement) return false;
  if (target.matches('[aria-expanded="true"]')) return false;
  if (target instanceof HTMLButtonElement) return target.matches('.chip[aria-pressed="true"]');
  if (target instanceof HTMLInputElement) return !NOT_TYPING.includes(target.type);
  return true;
}

export function isPlainEnter(event: KeyboardEvent) {
  return event.key === 'Enter' && !event.isComposing && !event.ctrlKey && !event.metaKey && !event.altKey && !event.shiftKey;
}

export function enterSave(node: HTMLElement, save?: () => void) {
  let current = save;
  function onKeydown(event: KeyboardEvent) {
    if (!isPlainEnter(event) || event.defaultPrevented || !(event.target instanceof Node) || !node.contains(event.target)) return;
    const saves = enterSavesFrom(event.target);
    if (!saves) {
      if (event.target instanceof HTMLInputElement) event.preventDefault();
      return;
    }
    event.preventDefault();
    if (event.repeat) return;
    if (current) current();
    else if (node instanceof HTMLFormElement) node.requestSubmit();
    else node.querySelector('form')?.requestSubmit();
  }
  window.addEventListener('keydown', onKeydown);
  return {
    update(next?: () => void) {
      current = next;
    },
    destroy() {
      window.removeEventListener('keydown', onKeydown);
    },
  };
}
