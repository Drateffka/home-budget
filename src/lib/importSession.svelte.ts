import type { BankImportReview } from './bankImport.svelte';
import { answerConfirm, ask } from './confirm.svelte';
import { t } from './i18n/index.svelte';

export const importSession = $state({ review: null as BankImportReview | null });

let asking = false;

export function endImport() {
  const review = importSession.review;
  importSession.review = null;
  review?.close();
  if (asking) answerConfirm(false);
}

export async function confirmEndImport(): Promise<boolean> {
  const review = importSession.review;
  if (!review) return true;
  if (review.nothingToSave && !review.saving) {
    endImport();
    return true;
  }
  if (asking) return false;
  asking = true;
  const confirmed = await ask({
    title: t('import.leave.title'),
    message: t(review.saving ? 'import.leave.while_saving' : 'import.leave.message'),
    confirmLabel: t('import.leave.confirm'),
  });
  asking = false;
  if (!confirmed || importSession.review !== review) return false;
  endImport();
  return true;
}
