<script lang="ts">
  import { closeOnBackdrop } from '$lib/backdrop';
  import { invoke } from '@tauri-apps/api/core';
  import { listen, type UnlistenFn } from '@tauri-apps/api/event';
  import { photoAvatar, type Avatar, type DailyBackup, type Profile } from '$lib/api';
  import { loadProfiles, showOpenedProfile, showPickerWithError } from '$lib/app.svelte';
  import { today } from '$lib/format';
  import { errorText, getLocale, t } from '$lib/i18n/index.svelte';
  import { guardLeaving } from '$lib/leaving';
  import Icon from './Icon.svelte';
  import { modal } from '$lib/modal';
  import { photoBytes } from '$lib/photo';
  import { toast } from '$lib/toast.svelte';
  import { copyExcelReport, saveExcelReport } from '$lib/excelReport';
  import AvatarPicker from './AvatarPicker.svelte';

  type Counts = Record<'accounts' | 'categories' | 'currencies' | 'months' | 'income' | 'expenses' | 'transfers' | 'plans', number>;
  type Summary = { token: number; name: string; counts: Counts; warnings: string[]; asks_nbp: boolean };
  type Imported = { profile: Profile; report: string | null; backup: DailyBackup | null; open_error: string | null };

  const countKeys: (keyof Counts)[] = ['accounts', 'categories', 'currencies', 'months', 'income', 'expenses', 'transfers', 'plans'];

  let { inSection = false }: { inSection?: boolean } = $props();
  let choosing = $state(false);
  let failure = $state('');
  let summary = $state.raw<Summary | null>(null);
  let name = $state('');
  let avatar = $state<Avatar>('odi-sage');
  let photo = $state<string | null>(null);
  let error = $state('');
  let importing = $state(false);
  let progress = $state.raw<[number, number] | null>(null);
  let report = $state<string | null>(null);
  let saving = $state(false);

  function focus(node: HTMLElement) {
    node.focus();
  }

  async function choose() {
    if (choosing) return;
    choosing = true;
    failure = '';
    try {
      const chosen = await invoke<Summary | null>('choose_excel_file', { locale: getLocale(), today: today() });
      if (!chosen) return;
      summary = chosen;
      name = chosen.name;
      avatar = 'odi-sage';
      photo = null;
      error = '';
    } catch (e) {
      summary = null;
      failure = errorText(e);
    } finally {
      choosing = false;
    }
  }

  function closeFailure() {
    failure = '';
  }

  function closeSummary() {
    if (importing || !summary) return;
    invoke('cancel_excel_import', { token: summary.token }).catch(() => null);
    summary = null;
    error = '';
  }

  function onSummaryKeydown(event: KeyboardEvent) {
    event.stopPropagation();
    if (event.key === 'Escape') {
      event.preventDefault();
      closeSummary();
    }
  }

  async function startImport() {
    if (!summary || importing) return;
    const profileName = name.trim();
    if (!profileName) {
      error = t('error.name_required');
      return;
    }
    importing = true;
    error = '';
    progress = null;
    const removeGuard = guardLeaving(async () => false);
    let unlisten: UnlistenFn | null = null;
    try {
      unlisten = await listen<[number, number]>('excel-import-progress', (event) => (progress = event.payload));
      const shownPhoto = avatar === photoAvatar ? photo : null;
      const imported = await invoke<Imported>('import_excel_file', {
        token: summary.token,
        name: profileName,
        avatar,
        photo: photoBytes(shownPhoto),
        locale: getLocale(),
        today: today(),
      });
      summary = null;
      removeGuard();
      await showImported(imported);
    } catch (e) {
      if (summary) error = errorText(e);
      else toast.error(errorText(e));
    } finally {
      unlisten?.();
      removeGuard();
      importing = false;
      progress = null;
    }
  }

  async function showImported(imported: Imported) {
    await loadProfiles();
    if (imported.open_error !== null) {
      showPickerWithError(imported.open_error);
      return;
    }
    await showOpenedProfile(imported.profile.id, imported.backup ?? { status: 'ok' });
    toast.success(t('excel_import.done', { name: imported.profile.name }));
    report = imported.report;
  }

  function closeReport() {
    report = null;
  }

  async function saveReport(text: string | null) {
    if (text === null || saving) return;
    saving = true;
    await saveExcelReport(text);
    saving = false;
  }
</script>

<section class="excel" class:card={!inSection} aria-labelledby="excel-import-heading">
  <h2 id="excel-import-heading" class:visually-hidden={inSection}>{t('import.excel_section')}</h2>
  <div class="row">
    <p class="muted note">{t('excel_import.new_profile_note')}</p>
    <button class="btn primary" type="button" disabled={choosing} onclick={choose}>
      <Icon name="import" size={18} stroke={2} />
      {t('excel_import.button')}
    </button>
  </div>
</section>

{#if failure}
  <div class="scrim" role="presentation" {...closeOnBackdrop(closeFailure)}>
    <div class="dialog" role="alertdialog" aria-modal="true" aria-labelledby="excel-failure-title" aria-describedby="excel-failure-text" use:modal={closeFailure}>
      <h2 id="excel-failure-title">{t('excel_import.title')}</h2>
      <p id="excel-failure-text" class="message">{failure}</p>
      <div class="actions" data-dialog-footer>
        <button class="btn" type="button" onclick={closeFailure}>{t('common.close')}</button>
        <button class="btn primary" type="button" use:focus onclick={choose}>{t('excel_import.choose_other')}</button>
      </div>
    </div>
  </div>
{/if}

{#if summary}
  <div class="scrim" role="presentation" {...closeOnBackdrop(closeSummary)} onkeydown={onSummaryKeydown}>
    <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="excel-import-title" aria-busy={importing}>
      <form
        class="form"
        onsubmit={(e) => {
          e.preventDefault();
          startImport();
        }}
      >
        <h2 id="excel-import-title">{t('excel_import.title')}</h2>
        <div class="body">
          <p class="muted">{t('excel_import.found')}</p>
          <dl class="counts">
            {#each countKeys as key (key)}
              <div><dt>{t(`excel_import.count.${key}`)}</dt><dd class="num">{summary.counts[key]}</dd></div>
            {/each}
          </dl>
          {#if summary.warnings.length > 0}
            <section class="warnings" aria-labelledby="excel-import-warnings">
              <h3 id="excel-import-warnings">{t('excel_import.warnings')}</h3>
              <ul>
                {#each summary.warnings as warning, index (index)}<li>{warning}</li>{/each}
              </ul>
            </section>
          {/if}
          {#if summary.asks_nbp}<p class="note">{t('excel_import.nbp_note')}</p>{/if}
          <p class="note">{t('excel_import.new_profile_note')}</p>
          <label class="field">{t('profile.name')}<input class="input" bind:value={name} use:focus maxlength="40" disabled={importing} /></label>
          <AvatarPicker bind:value={avatar} bind:photo {name} />
        </div>
        {#if error}<p class="error" role="alert">{error}</p>{/if}
        {#if importing}
          <p class="muted status" role="status">{progress ? t('excel_import.progress', { done: progress[0], all: progress[1] }) : t('excel_import.importing')}</p>
        {/if}
        <div class="actions" data-dialog-footer>
          <button class="btn" type="button" disabled={importing} onclick={closeSummary}>{t('common.cancel')}</button>
          <button class="btn primary" type="submit" disabled={importing}>{t('excel_import.import')}</button>
        </div>
      </form>
    </div>
  </div>
{/if}

{#if report !== null}
  <div class="scrim" role="presentation" {...closeOnBackdrop(closeReport)}>
    <div class="dialog report" role="dialog" aria-modal="true" aria-labelledby="excel-report-title" use:modal={closeReport}>
      <h2 id="excel-report-title">{t('excel_import.report_title')}</h2>
      <pre data-scrolls tabindex="-1">{report}</pre>
      <div class="actions" data-dialog-footer>
        <button class="btn" type="button" onclick={() => report !== null && copyExcelReport(report)}>{t('excel_import.copy')}</button>
        <button class="btn" type="button" disabled={saving} onclick={() => saveReport(report)}>{t('excel_import.save')}</button>
        <button class="btn primary" type="button" use:focus onclick={closeReport}>{t('common.close')}</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .excel {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
  }

  .row .btn {
    flex: none;
  }

  .note {
    margin: 0;
    font-size: 13px;
    line-height: 1.5;
  }

  .scrim {
    position: fixed;
    inset: 0;
    z-index: 50;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 16px;
    background: var(--scrim);
  }

  .dialog {
    width: 640px;
    max-width: 100%;
    max-height: 100%;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 22px 24px 18px;
    overflow: hidden;
    background: var(--surface);
    color: var(--ink);
    border: 1px solid var(--line);
    border-radius: var(--radius);
    text-align: left;
  }

  .form {
    display: contents;
  }

  .report {
    width: 760px;
    height: 100%;
    max-height: 640px;
  }

  .dialog h2 {
    flex: none;
    margin: 0;
    font-size: 18px;
    font-weight: 600;
  }

  h3 {
    margin: 0 0 4px;
    font-size: 14px;
    font-weight: 600;
  }

  .body {
    flex: 0 1 auto;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
    overflow-y: auto;
  }

  .body p {
    margin: 0;
  }

  .counts {
    display: grid;
    grid-template-columns: repeat(4, auto);
    gap: 4px 20px;
    margin: 0;
  }

  .counts div {
    display: flex;
    justify-content: space-between;
    gap: 8px;
    min-width: 0;
    border-bottom: 1px solid var(--line);
    padding: 2px 0;
  }

  .counts dd {
    margin: 0;
  }

  .body > .warnings {
    flex: 0 1 auto;
    min-height: 65px;
    display: flex;
    flex-direction: column;
    padding: 10px 12px;
    border-radius: var(--radius-s);
    background: var(--warn-bg);
    color: var(--warn-fg);
    font-size: 13px;
    line-height: 1.5;
  }

  .warnings ul {
    min-height: 0;
    margin: 0;
    padding-left: 18px;
    overflow-y: auto;
    scrollbar-width: thin;
  }

  .message,
  .warnings li,
  .note {
    overflow-wrap: anywhere;
  }

  .message {
    margin: 0;
    font-size: 14px;
    line-height: 1.5;
  }

  .error,
  .status {
    flex: none;
    margin: 0;
  }

  pre {
    flex: 1 1 auto;
    min-height: 0;
    margin: 0;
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

  pre:focus {
    outline: 0;
  }

  pre:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: -2px;
  }

  .actions {
    flex: none;
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 8px;
  }
</style>
