<script lang="ts">
  import { t } from '$lib/i18n/index.svelte';

  let {
    label,
    type = 'submit',
    disabled = false,
    onclick,
  }: { label?: string; type?: 'submit' | 'button'; disabled?: boolean; onclick?: () => void } = $props();
</script>

<button class="btn primary" {type} aria-keyshortcuts="Enter" {disabled} {onclick}>{label ?? t('common.save')} <span class="key" aria-hidden="true">(Enter)</span></button>

<style>
  .key {
    font-weight: 500;
    opacity: 0.75;
  }
</style>
