<script lang="ts">
  import type { BankData } from '$lib/api';
  import { errorText, t } from '$lib/i18n/index.svelte';
  import BankDataView from './BankDataView.svelte';
  import Icon from './Icon.svelte';

  let { load, id }: { load: (id: number) => Promise<BankData[]>; id: number } = $props();

  let rows = $state.raw<BankData[]>([]);
  let error = $state('');
  let open = $state(false);

  $effect(() => {
    let current = true;
    rows = [];
    error = '';
    open = false;
    load(id).then(
      (found) => {
        if (current) rows = found;
      },
      (e) => {
        if (current && String(e) === 'bank_data_unreadable') error = errorText(e);
      },
    );
    return () => {
      current = false;
    };
  });
</script>

{#if rows.length > 0 || error}
  <button class="btn" type="button" aria-haspopup="dialog" onclick={() => (open = true)}><Icon name="import" size={16} stroke={2} />{t('bank_data.title')}</button>
{/if}
{#if open}
  <BankDataView {rows} {error} onclose={() => (open = false)} />
{/if}

<style>
  .btn {
    margin-right: auto;
  }
</style>
