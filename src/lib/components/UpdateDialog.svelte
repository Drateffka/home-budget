<script lang="ts">
  import { onMount } from 'svelte';
  import { version as currentVersion } from '../../../package.json';
  import { closeOnBackdrop } from '$lib/backdrop';
  import { t } from '$lib/i18n/index.svelte';
  import { modal } from '$lib/modal';
  import { installUpdate, later, updates } from '$lib/updates.svelte';

  let installButton: HTMLButtonElement | undefined = $state();
  const version = $derived(updates.offer?.version ?? '');

  onMount(() => installButton?.focus());
</script>

<div class="scrim" role="presentation" {...closeOnBackdrop(later)}>
  <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="update-title" aria-describedby="update-message" use:modal={later}>
    <h2 id="update-title">{t('update.title')}</h2>
    <p id="update-message">{t('update.message', { version, current: currentVersion })}</p>
    {#if updates.installing}
      <p class="muted" role="status">{updates.progress === null ? t('update.installing') : t('update.downloading', { percent: updates.progress })}</p>
    {:else if updates.failed}
      <p class="error" role="alert">{t('update.install_failed')}</p>
    {/if}
    <div class="actions" data-dialog-footer>
      <button class="btn" type="button" disabled={updates.installing} onclick={later}>{t('update.later')}</button>
      <button class="btn primary" type="button" bind:this={installButton} disabled={updates.installing} onclick={installUpdate}>{t('update.install')}</button>
    </div>
  </div>
</div>

<style>
  .scrim {
    position: fixed;
    inset: 0;
    background: var(--scrim);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 60;
    padding: 16px;
  }

  .dialog {
    width: 440px;
    max-width: 100%;
    max-height: 100%;
    overflow-y: auto;
    background: var(--surface);
    color: var(--ink);
    border: 1px solid var(--line);
    border-radius: var(--radius);
    padding: 22px 24px 18px;
    display: flex;
    flex-direction: column;
    gap: 12px;
    text-align: left;
  }

  h2 {
    font-size: 18px;
    font-weight: 600;
    margin: 0;
  }

  p {
    margin: 0;
    font-size: 14px;
    line-height: 1.5;
  }

  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 6px;
  }
</style>
