export function truncationTitle(node: HTMLElement, text: string) {
  let fullText = text;

  function check() {
    if (node.scrollWidth > node.clientWidth) node.title = fullText;
    else node.removeAttribute('title');
  }

  const observer = new ResizeObserver(check);
  observer.observe(node);
  node.addEventListener('pointerenter', check);

  return {
    update(next: string) {
      fullText = next;
      check();
    },
    destroy() {
      observer.disconnect();
      node.removeEventListener('pointerenter', check);
    },
  };
}
