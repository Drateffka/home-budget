<script lang="ts">
  import { onMount } from 'svelte';
  import { t } from '$lib/i18n/index.svelte';
  import { answerConfirm, confirmDialog, emphasiseNames } from '$lib/confirm.svelte';
  import Toasts from './Toasts.svelte';

  const request = confirmDialog.request!;
  const title = emphasiseNames(request.title, request.names);
  const message = request.message ? emphasiseNames(request.message, request.names) : [];

  let cancelButton: HTMLButtonElement | undefined = $state();
  let confirmButton: HTMLButtonElement | undefined = $state();

  function onKeydown(event: KeyboardEvent) {
    event.stopPropagation();
    if (event.key === 'Escape') {
      event.preventDefault();
      answerConfirm(false);
    } else if (event.key === 'Enter') {
      event.preventDefault();
      answerConfirm(document.activeElement !== cancelButton);
    } else if (event.key === 'Tab') {
      event.preventDefault();
      (document.activeElement === confirmButton ? cancelButton : confirmButton)?.focus();
    }
  }

  onMount(() => {
    confirmButton?.focus();
    window.addEventListener('keydown', onKeydown, true);
    return () => window.removeEventListener('keydown', onKeydown, true);
  });
</script>

<div class="scrim" role="presentation" onclick={(e) => e.target === e.currentTarget && answerConfirm(false)}>
  <div class="dialog" role="alertdialog" aria-modal="true" aria-labelledby="confirm-title" aria-describedby={message.length ? 'confirm-message' : undefined}>
    <h2 id="confirm-title">{#each title as part, index (index)}{#if part.emphasis}<strong>{part.text}</strong>{:else}{part.text}{/if}{/each}</h2>
    {#if message.length}
      <p id="confirm-message">{#each message as part, index (index)}{#if part.emphasis}<strong>{part.text}</strong>{:else}{part.text}{/if}{/each}</p>
    {/if}
    <div class="actions">
      <button class="btn" type="button" bind:this={cancelButton} onclick={() => answerConfirm(false)}>{t('common.cancel')}</button>
      <button class="btn" class:danger={request.danger} class:primary={!request.danger} type="button" bind:this={confirmButton} onclick={() => answerConfirm(true)}>{request.confirmLabel}</button>
    </div>
  </div>
  <Toasts docked />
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
    gap: 12px;
    z-index: 70;
    padding: 16px;
  }

  .dialog {
    width: 440px;
    max-width: 100%;
    max-height: 100%;
    min-height: 0;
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
    overflow-wrap: anywhere;
  }

  strong {
    font-weight: 800;
  }

  p {
    margin: 0;
    font-size: 14px;
    line-height: 1.5;
    overflow-wrap: anywhere;
  }

  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 6px;
  }
</style>
