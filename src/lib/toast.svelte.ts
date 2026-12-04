export type ToastKind = 'success' | 'info' | 'warning' | 'error';

export type ToastAction = { label: string; run: () => unknown };

export type Toast = { id: number; kind: ToastKind; text: string; action: ToastAction | null };

const visibleLimit = 3;
const duration = 4000;

let nextId = 1;
const timers = new Map<number, ReturnType<typeof setTimeout>>();

export const toasts = $state<Toast[]>([]);

function show(kind: ToastKind, text: string, options: { action?: ToastAction } = {}) {
  const id = nextId++;
  toasts.unshift({ id, kind, text, action: options.action ?? null });
  while (toasts.length > visibleLimit) dismissToast(toasts[toasts.length - 1].id);
  timers.set(id, setTimeout(() => dismissToast(id), duration));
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

export function removeToastActions() {
  for (const item of toasts) item.action = null;
}

export const toast = {
  success: (text: string, options?: { action?: ToastAction }) => show('success', text, options),
  info: (text: string, options?: { action?: ToastAction }) => show('info', text, options),
  warning: (text: string) => show('warning', text),
  error: (text: string, options?: { action?: ToastAction }) => show('error', text, options),
};
