<script lang="ts">
  import { closeOnBackdrop } from '$lib/backdrop';
  import { api, type ImportCandidate } from '$lib/api';
  import { importProfile } from '$lib/app.svelte';
  import { errorText, t } from '$lib/i18n/index.svelte';
  import { toast } from '$lib/toast.svelte';
  import AvatarPicker from './AvatarPicker.svelte';
  import Icon from './Icon.svelte';

  let candidate = $state<ImportCandidate | null>(null);
  let error = $state('');
  let busy = $state(false);
  let nameInput = $state<HTMLInputElement | null>(null);

  $effect(() => {
    nameInput?.focus();
  });

  async function pick() {
    if (busy) return;
    busy = true;
    try {
      const picked = await api.pickImportFile();
      if (picked) {
        error = '';
        candidate = picked;
      }
    } catch (e) {
      toast.error(errorText(e));
    } finally {
      busy = false;
    }
  }

  function close() {
    candidate = null;
    error = '';
  }

  async function save() {
    if (!candidate || busy) return;
    const name = candidate.name.trim();
    if (!name) {
      error = t('error.name_required');
      return;
    }
    busy = true;
    try {
      await importProfile(candidate.path, name, candidate.avatar, candidate.photo);
      close();
      toast.success(t('profile.imported', { name }));
    } catch (e) {
      error = errorText(e);
    } finally {
      busy = false;
    }
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key === 'Escape' && candidate) close();
  }
</script>

<svelte:window onkeydown={onKeydown} />

<button class="btn ghost" type="button" disabled={busy} onclick={pick}><Icon name="import" size={16} />{t('profile.import')}</button>

{#if candidate}
  <div class="scrim" role="presentation" {...closeOnBackdrop(close)}>
    <form class="dialog" aria-label={t('profile.import_title')} onsubmit={(e) => { e.preventDefault(); save(); }}>
      <h2>{t('profile.import_title')}</h2>
      <p class="muted hint">{t('profile.import_hint')}</p>
      <label class="field">{t('profile.name')}<input class="input" bind:value={candidate.name} bind:this={nameInput} maxlength="40" /></label>
      <AvatarPicker bind:value={candidate.avatar} bind:photo={candidate.photo} name={candidate.name} />
      {#if error}<p class="error" role="alert">{error}</p>{/if}
      <div class="dialog-actions" data-dialog-footer>
        <button class="btn" type="button" onclick={close}>{t('common.cancel')}</button>
        <button class="btn primary" type="submit" disabled={busy}>{t('profile.import_confirm')}</button>
      </div>
    </form>
  </div>
{/if}

<style>
  .scrim {
    position: fixed;
    inset: 0;
    background: var(--scrim);
    display: flex;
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
    padding: 24px;
    display: flex;
    flex-direction: column;
    gap: 14px;
    text-align: left;
  }

  .dialog h2 {
    font-size: 20px;
    margin: 0;
  }

  .hint {
    margin: 0;
    font-size: 13px;
    line-height: 1.5;
  }

  .dialog-actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
</style>
