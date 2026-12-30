<script lang="ts">
  import { closeOnBackdrop } from '$lib/backdrop';
  import { enterSavesFrom, isPlainEnter } from '$lib/enterSave';
  import type { Snippet } from 'svelte';
  import { t } from '$lib/i18n/index.svelte';
  import Icon from './Icon.svelte';

  let {
    title,
    error,
    loaded,
    onclose,
    onenter,
    tools,
    left,
    right,
    actions,
    dialog = $bindable(),
  }: {
    title: string;
    error: string;
    loaded: boolean;
    onclose: () => void;
    onenter?: () => void;
    tools?: Snippet;
    left: Snippet;
    right: Snippet;
    actions: Snippet;
    dialog?: HTMLDivElement;
  } = $props();

  function onWindowKeydown(event: KeyboardEvent) {
    if (event.key === 'Escape') {
      event.preventDefault();
      onclose();
    } else if (onenter && isPlainEnter(event) && event.target instanceof HTMLInputElement && enterSavesFrom(event.target)) {
      event.preventDefault();
      if (!event.repeat) onenter();
    }
  }
</script>

<svelte:window onkeydown={onWindowKeydown} />

<div class="scrim" role="presentation" {...closeOnBackdrop(onclose)}>
  <div class="dialog" bind:this={dialog} role="dialog" aria-modal="true" aria-label={title} tabindex="-1">
    <div class="head">
      <h2>{title}</h2>
      {@render tools?.()}
      {#if error}<p class="save-error" role="alert">{error}</p>{/if}
      <button class="btn icon ghost" type="button" aria-label={t('common.close')} title="Esc" onclick={onclose}><Icon name="close" size={18} stroke={2} /></button>
    </div>
    <div class="body">
      <div class="columns">
        <div class="column">{@render left()}</div>
        <div class="column">{@render right()}</div>
      </div>
    </div>
    <div class="foot" data-dialog-footer={loaded ? '' : undefined}>{@render actions()}</div>
  </div>
</div>

<style>
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 50;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    padding: 12px;
    background: var(--scrim);
  }

  .dialog {
    width: 1040px;
    max-width: 100%;
    max-height: 100%;
    min-height: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--radius);
  }

  .dialog:focus {
    outline: 0;
  }

  .head {
    flex: none;
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 8px 16px 4px 24px;
  }

  .head h2 {
    flex: none;
    font-size: 18px;
    font-weight: 700;
  }

  .head > .btn {
    flex: none;
    margin-left: auto;
  }

  .save-error {
    flex: 0 1 auto;
    min-width: 0;
    margin: 0 0 0 auto;
    padding: 2px 12px;
    border-radius: var(--radius-s);
    background: var(--warn-bg);
    color: var(--warn-fg);
    font-size: 13px;
    font-weight: 600;
    line-height: 1.35;
    overflow-wrap: anywhere;
  }

  .save-error + .btn {
    margin-left: 0;
  }

  .body {
    flex: 1 1 auto;
    min-height: 0;
    display: flex;
    flex-direction: column;
    overflow-y: auto;
    padding: 4px 24px 12px;
  }

  .columns {
    flex: 1 1 auto;
    min-height: 0;
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1.15fr);
    grid-template-rows: minmax(0, 1fr);
    gap: 24px;
  }

  .column {
    min-width: 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .column :global(.pair) {
    flex: none;
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 12px;
  }

  .column :global(.payouts) {
    flex: none;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .column :global(.payout-row) {
    display: grid;
    align-items: center;
    gap: 6px;
  }

  .column :global(.payout-heads) {
    font-size: 12px;
    font-weight: 600;
    text-align: right;
  }

  .column :global(.payout-heads span:first-child) {
    text-align: left;
  }

  .foot {
    flex: none;
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    padding: 10px 24px;
    border-top: 1px solid var(--line);
  }
</style>
