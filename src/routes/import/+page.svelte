<script lang="ts">
  import { onDestroy, tick } from 'svelte';
  import { api, banks } from '$lib/api';
  import { BankImportReview, lastImportBank, rememberImportBank } from '$lib/bankImport.svelte';
  import { currentMonth } from '$lib/format';
  import { errorText, t } from '$lib/i18n/index.svelte';
  import { importSession } from '$lib/importSession.svelte';
  import { toast } from '$lib/toast.svelte';
  import BankImport from '$lib/components/BankImport.svelte';
  import BankImportList from '$lib/components/BankImportList.svelte';
  import ExcelImportReport from '$lib/components/ExcelImportReport.svelte';
  import Icon from '$lib/components/Icon.svelte';

  let isOpen = $state(importSession.review !== null);
  let fresh = $state(false);
  let bank = $state(lastImportBank());
  let checking = $state(false);
  let error = $state('');
  let openButton = $state<HTMLButtonElement>();
  let closed = false;

  onDestroy(() => {
    closed = true;
  });

  async function open() {
    if (checking) return;
    checking = true;
    error = '';
    try {
      const hasAccounts = (await api.listAccounts(currentMonth())).some((account) => !account.archived);
      if (!hasAccounts) {
        toast.error(t('import.bank.no_accounts_toast'));
        return;
      }
      const loaded = await api.startBankImport(bank);
      if (!loaded) return;
      rememberImportBank(bank);
      if (closed) {
        await api.cancelBankImport(loaded.token);
        return;
      }
      importSession.review = new BankImportReview(loaded, { onsaved: () => {}, onexpired: () => {} });
      fresh = true;
      isOpen = true;
    } catch (e) {
      error = errorText(e);
    } finally {
      checking = false;
    }
  }

  async function close() {
    isOpen = false;
    fresh = false;
    await tick();
    openButton?.focus();
  }
</script>

{#if isOpen || importSession.review}
  <BankImport {fresh} onclose={close} />
{:else}
  <div class="page">
    <div class="page-head">
      <h1>{t('nav.import')}</h1>
    </div>
    <section class="part" aria-labelledby="bank-import-heading">
      <div class="part-head">
        <h2 id="bank-import-heading">{t('import.bank_section')}</h2>
        <a class="rules" href="/settings/finance#import-rules">{t('import.rules_link')}</a>
      </div>
      <div class="card entry" aria-busy={checking}>
        <label class="field bank">
          {t('import.bank.choose')}
          <select class="input" bind:value={bank} disabled={checking}>
            {#each banks as option (option)}<option value={option}>{t(`bank.${option}`)}</option>{/each}
          </select>
        </label>
        <button class="btn primary" type="button" bind:this={openButton} aria-busy={checking} onclick={open}>
          <Icon name="import" size={18} stroke={2} />
          {checking ? t('import.bank.loading') : t('import.bank.title')}
        </button>
        {#if error}<p class="error" role="alert">{error}</p>{/if}
      </div>
      <BankImportList />
    </section>
    <ExcelImportReport />
  </div>
{/if}

<style>
  .entry {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    justify-content: space-between;
    gap: 8px 16px;
  }

  .bank {
    width: 180px;
  }

  .btn {
    flex: none;
  }

  .error {
    flex-basis: 100%;
    margin: 0;
  }

  .part {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .part-head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 16px;
  }

  .rules {
    color: var(--accent-ink);
    font-weight: 600;
  }
</style>
