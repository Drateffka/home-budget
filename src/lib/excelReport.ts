import { invoke } from '@tauri-apps/api/core';
import { errorText, t } from './i18n/index.svelte';
import { toast } from './toast.svelte';

export async function copyExcelReport(text: string) {
  try {
    await navigator.clipboard.writeText(text);
    toast.success(t('excel_import.copied'));
  } catch (e) {
    toast.error(errorText(e));
  }
}

export async function saveExcelReport(text: string) {
  try {
    const path = await invoke<string | null>('save_excel_report', { text });
    if (path) toast.success(t('excel_import.saved', { path }));
  } catch (e) {
    toast.error(errorText(e));
  }
}
