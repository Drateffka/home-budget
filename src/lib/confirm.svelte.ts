export type ConfirmOptions = {
  title: string;
  message: string;
  confirmLabel: string;
  danger?: boolean;
};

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
