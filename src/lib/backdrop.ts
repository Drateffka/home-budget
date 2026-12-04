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
