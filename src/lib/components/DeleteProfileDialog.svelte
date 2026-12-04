<script lang="ts">
  import { closeOnBackdrop } from '$lib/backdrop';
  import type { Profile } from '$lib/api';
  import { deleteProfile } from '$lib/app.svelte';
  import { errorText, t } from '$lib/i18n/index.svelte';
  import { toast } from '$lib/toast.svelte';

  let { profile, onclose }: { profile: Profile; onclose: () => void } = $props();

  let typed = $state('');
  let error = $state('');
  let busy = $state(false);
  let input = $state<HTMLInputElement | null>(null);
  const matches = $derived(typed === profile.name);

  $effect(() => {
    input?.focus();
  });

  async function confirmDelete() {
    if (!matches || busy) return;
    busy = true;
    error = '';
    const name = profile.name;
    try {
      const backup = await deleteProfile(profile.id);
      onclose();
      toast.success(backup ? t('profile.deleted_backup', { name, path: backup }) : t('profile.deleted', { name }));
    } catch (e) {
      error = errorText(e);
    } finally {
      busy = false;
    }
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key === 'Escape') onclose();
  }
</script>

<svelte:window onkeydown={onKeydown} />

<div class="scrim" role="presentation" {...closeOnBackdrop(onclose)}>
  <form class="dialog" aria-label={t('profile.delete_title')} onsubmit={(e) => { e.preventDefault(); confirmDelete(); }}>
    <h2>{t('profile.delete_title')}</h2>
    <p class="hint">{t('profile.delete_warning', { name: profile.name })}</p>
    <label class="field">{t('profile.delete_type', { name: profile.name })}<input class="input" bind:value={typed} bind:this={input} autocomplete="off" spellcheck="false" /></label>
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    <div class="dialog-actions" data-dialog-footer>
      <button class="btn" type="button" onclick={onclose}>{t('common.cancel')}</button>
      <button class="btn danger" type="submit" disabled={!matches || busy}>{t('profile.delete_confirm')}</button>
    </div>
  </form>
</div>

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
    font-size: 14px;
    line-height: 1.5;
  }

  .dialog-actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
</style>
