<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { app } from '$lib/app.svelte';
  import { copyExcelReport, saveExcelReport } from '$lib/excelReport';
  import { t } from '$lib/i18n/index.svelte';

  let report = $state<string | null>(null);
  let saving = $state(false);

  $effect(() => {
    const id = app.profile?.id;
    report = null;
    if (!id) return;
    invoke<string | null>('excel_import_report')
      .then((text) => {
        if (app.profile?.id === id) report = text;
      })
      .catch(() => (report = null));
  });

  async function save(text: string) {
    if (saving) return;
    saving = true;
    await saveExcelReport(text);
    saving = false;
  }
</script>

{#if report !== null}
  {@const text = report}
  <section class="part" aria-labelledby="excel-report-heading">
    <h2 id="excel-report-heading">{t('import.excel_section')}</h2>
    <details class="card last-report">
      <summary>{t('excel_import.last_report')}</summary>
      <pre tabindex="-1">{text}</pre>
      <div class="actions">
        <button class="btn" type="button" onclick={() => copyExcelReport(text)}>{t('excel_import.copy')}</button>
        <button class="btn" type="button" disabled={saving} onclick={() => save(text)}>{t('excel_import.save')}</button>
      </div>
    </details>
  </section>
{/if}

<style>
  .part {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .last-report {
    display: flex;
    flex-direction: column;
  }

  summary {
    font-weight: 700;
    cursor: pointer;
  }

  .last-report[open] summary {
    margin-bottom: 12px;
  }

  pre {
    max-height: 240px;
    margin: 0 0 12px;
    padding: 12px;
    overflow-y: auto;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    font-size: 12px;
    line-height: 1.5;
    background: var(--surface-2);
    border: 1px solid var(--line);
    border-radius: var(--radius-s);
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 8px;
  }
</style>
