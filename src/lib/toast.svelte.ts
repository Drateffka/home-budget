export type ToastKind = 'success' | 'info' | 'warning' | 'error';

export type ToastAction = { label: string; run: () => unknown };

export type Toast = { id: number; kind: ToastKind; text: string; action: ToastAction | null };

const visibleLimit = 3;
const successDuration = 4000;

let nextId = 1;
const timers = new Map<number, ReturnType<typeof setTimeout>>();

export const toasts = $state<Toast[]>([]);

export const toastDock = $state({ stack: [] as number[] });

let nextDockId = 1;

export function dockToasts() {
  const id = nextDockId++;
  toastDock.stack.push(id);
  return id;
}

export function undockToasts(id: number) {
  const index = toastDock.stack.indexOf(id);
  if (index >= 0) toastDock.stack.splice(index, 1);
}

function show(kind: ToastKind, text: string, options: { action?: ToastAction; duration?: number } = {}) {
  const id = nextId++;
  toasts.unshift({ id, kind, text, action: options.action ?? null });
  while (toasts.length > visibleLimit) dismissToast(toasts[toasts.length - 1].id);
  if (kind !== 'error' && kind !== 'warning') timers.set(id, setTimeout(() => dismissToast(id), options.duration ?? successDuration));
  return id;
}

export function dismissToast(id: number) {
  clearTimeout(timers.get(id));
  timers.delete(id);
  const index = toasts.findIndex((item) => item.id === id);
  if (index >= 0) toasts.splice(index, 1);
}

export function clearToasts() {
  for (const item of [...toasts]) dismissToast(item.id);
}

export const toast = {
  success: (text: string, options?: { action?: ToastAction; duration?: number }) => show('success', text, options),
  info: (text: string, options?: { action?: ToastAction; duration?: number }) => show('info', text, options),
  warning: (text: string) => show('warning', text),
  error: (text: string, options?: { action?: ToastAction }) => show('error', text, options),
};
