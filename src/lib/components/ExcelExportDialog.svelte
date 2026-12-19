<script lang="ts">
  import { closeOnBackdrop } from '$lib/backdrop';
  import { onMount, tick, untrack } from 'svelte';
  import { api, type DateRange } from '$lib/api';
  import Icon from '$lib/components/Icon.svelte';
  import { today } from '$lib/format';
  import { errorText, t } from '$lib/i18n/index.svelte';
  import { toast } from '$lib/toast.svelte';

  let { range, onclose }: { range: DateRange; onclose: () => void } = $props();

  const initial = untrack(() => range);
  let from = $state(initial.from);
  let to = $state(initial.to);
  let error = $state('');
  let busy = $state(false);
  let fromInput: HTMLInputElement | undefined = $state();

  onMount(() => {
    tick().then(() => fromInput?.focus());
  });

  function exportError(e: unknown): string {
    return String(e) === 'invalid_period' ? t('export.invalid_period') : errorText(e);
  }

  async function save() {
    if (!from || !to || to < from) {
      error = t('export.invalid_period');
      return;
    }
    busy = true;
    error = '';
    try {
      const path = await api.pickAnalysisPath(from, to);
      if (path === null) return;
      const saved = await api.exportAnalysis(from, to, path, today());
      onclose();
      toast.success(t('settings.export_done', { name: saved.split(/[\\/]/).pop() ?? saved }));
    } catch (e) {
      error = exportError(e);
    } finally {
      busy = false;
    }
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key !== 'Escape' || busy) return;
    event.preventDefault();
    onclose();
  }
</script>

<svelte:window onkeydown={onKeydown} />

<div class="scrim" role="presentation" {...closeOnBackdrop(() => !busy && onclose())}>
  <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="excel-export-title">
    <form onsubmit={(e) => { e.preventDefault(); save(); }}>
      <div class="head">
        <h2 id="excel-export-title">{t('dashboard.export')}</h2>
        <button class="btn icon ghost" type="button" aria-label={t('common.close')} title={t('common.close')} onclick={onclose} disabled={busy}><Icon name="close" size={18} stroke={2} /></button>
      </div>
      <div class="two">
        <label class="field">{t('export.from')}<input class="input" type="date" bind:this={fromInput} bind:value={from} required /></label>
        <label class="field">{t('export.to')}<input class="input" type="date" bind:value={to} required /></label>
      </div>
      {#if error}<p class="error" role="alert">{error}</p>{/if}
      <div class="dialog-actions" data-dialog-footer>
        <button class="btn" type="button" onclick={onclose} disabled={busy}>{t('common.cancel')}</button>
        <button class="btn primary" type="submit" disabled={busy}>{t('export.submit')}</button>
      </div>
    </form>
  </div>
</div>

<style>
  .scrim {
    position: fixed;
    inset: 0;
    background: var(--scrim);
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    z-index: 50;
    padding: 24px;
  }

  .dialog {
    width: 460px;
    max-width: 100%;
    max-height: 100%;
    overflow-y: auto;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--radius);
    padding: 22px 24px;
  }

  form {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }

  h2 {
    font-size: 20px;
  }

  .two {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 12px;
  }

  .dialog-actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
</style>
