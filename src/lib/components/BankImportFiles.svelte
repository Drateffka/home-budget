<script lang="ts">
  import { onDestroy, onMount, untrack } from 'svelte';
  import { api, banks, type Bank, type BankImport } from '$lib/api';
  import { currentMonth } from '$lib/format';
  import { errorText, t } from '$lib/i18n/index.svelte';
  import { lastImportBank, rememberImportBank } from '$lib/bankImport.svelte';

  let { message = '', onready, oncancel }: { message?: string; onready: (view: BankImport) => void; oncancel: () => void } = $props();

  let bank = $state<Bank>(lastImportBank());
  let error = $state(untrack(() => message));
  let busy = $state(false);
  let hasAccounts = $state(true);
  let closed = false;

  onMount(async () => {
    try {
      hasAccounts = (await api.listAccounts(currentMonth())).some((account) => !account.archived);
    } catch (e) {
      if (!closed && !error) error = errorText(e);
    }
  });

  onDestroy(() => {
    closed = true;
  });

  async function chooseFiles() {
    if (busy) return;
    busy = true;
    error = '';
    try {
      const loaded = await api.startBankImport(bank);
      if (!loaded) return;
      rememberImportBank(bank);
      if (closed) await api.cancelBankImport(loaded.token);
      else onready(loaded);
    } catch (e) {
      error = errorText(e);
    } finally {
      busy = false;
    }
  }
</script>

<section class="card bank-import" aria-labelledby="bank-import-title" aria-busy={busy}>
  <h2 id="bank-import-title">{t('import.bank.title')}</h2>
  {#if hasAccounts}
    <div class="field">
      {t('import.bank.choose')}
      <div class="segmented" role="radiogroup" aria-label={t('import.bank.choose')}>
        {#each banks as option (option)}
          <button type="button" role="radio" aria-checked={bank === option} disabled={busy} onclick={() => (bank = option)}>{t(`bank.${option}`)}</button>
        {/each}
      </div>
    </div>
  {:else}
    <p>{t('import.bank.no_accounts')} <a href="/accounts">{t('nav.accounts')}</a></p>
  {/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  <div class="actions">
    <button class="btn" type="button" onclick={oncancel}>{t('common.cancel')}</button>
    <button class="btn primary" type="button" disabled={busy || !hasAccounts} onclick={chooseFiles}>{busy ? t('import.bank.loading') : t('import.bank.files')}</button>
  </div>
</section>

<style>
  .bank-import {
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  p {
    margin: 0;
    line-height: 1.5;
    overflow-wrap: anywhere;
  }

  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
</style>
