export function closeOnBackdrop(close: () => void) {
  let pressedOutside = false;
  return {
    onpointerdown: (event: PointerEvent) => {
      pressedOutside = event.target === event.currentTarget;
    },
    onclick: (event: MouseEvent) => {
      if (pressedOutside && event.target === event.currentTarget) close();
    },
  };
}

export function anyDialogOpen(): boolean {
  return document.querySelector('.scrim, [role="dialog"], [role="alertdialog"], [aria-modal="true"]') !== null;
}
