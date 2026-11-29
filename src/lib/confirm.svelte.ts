export type ConfirmOptions = {
  title: string;
  message?: string;
  names?: Record<string, string>;
  confirmLabel: string;
  danger?: boolean;
};

export type TextPart = { text: string; emphasis: boolean };

export function emphasiseNames(text: string, names: Record<string, string> = {}): TextPart[] {
  return text
    .split(/(\{\w+\})/)
    .filter((piece) => piece !== '')
    .map((piece) => {
      const key = piece.slice(1, -1);
      return piece.startsWith('{') && Object.hasOwn(names, key) ? { text: names[key], emphasis: true } : { text: piece, emphasis: false };
    });
}

type ConfirmRequest = ConfirmOptions & { resolve: (answer: boolean) => void; opener: HTMLElement | null };

export const confirmDialog = $state({ request: null as ConfirmRequest | null });

export function ask(options: ConfirmOptions): Promise<boolean> {
  confirmDialog.request?.resolve(false);
  const opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
  return new Promise((resolve) => {
    confirmDialog.request = { ...options, resolve, opener };
  });
}

export function answerConfirm(answer: boolean) {
  const request = confirmDialog.request;
  if (!request) return;
  confirmDialog.request = null;
  if (request.opener?.isConnected) request.opener.focus();
  request.resolve(answer);
}
