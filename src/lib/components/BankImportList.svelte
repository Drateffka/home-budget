<script lang="ts">
  import { api, type BankImportBatch } from '$lib/api';
  import { app, refresh } from '$lib/app.svelte';
  import { ask } from '$lib/confirm.svelte';
  import { confirmEndImport } from '$lib/importSession.svelte';
  import { currentMonth, dateLabel } from '$lib/format';
  import { errorText, t } from '$lib/i18n/index.svelte';
  import { removeToastActions, toast } from '$lib/toast.svelte';

  let batches = $state.raw<BankImportBatch[]>([]);
  let undoError = $state('');
  let loadError = $state('');
  let busy = $state(false);
  let attempt = $state(0);
  let heading = $state<HTMLHeadingElement>();

  $effect(() => {
    void app.version;
    void attempt;
    let current = true;
    api.listBankImports().then(
      (found) => {
        if (!current) return;
        batches = found;
        loadError = '';
      },
      (e) => {
        if (current) loadError = errorText(e);
      },
    );
    return () => {
      current = false;
    };
  });

  async function undo(batch: BankImportBatch) {
    if (busy || !(await confirmEndImport())) return;
    const confirmed = await ask({
      title: t('import.list.undo_title'),
      message: t('import.list.undo_message'),
      names: { date: dateLabel(batch.date) },
      confirmLabel: t('common.undo'),
      danger: true,
    });
    if (!confirmed || busy) return;
    busy = true;
    undoError = '';
    try {
      const { opening_kept } = await api.undoBankImport(batch.id);
      removeToastActions();
      toast.success(t('import.list.undone'));
      if (opening_kept.length > 0) {
        const accounts = await api.listAccounts(currentMonth());
        const names = accounts.filter((account) => opening_kept.includes(account.id)).map((account) => account.name);
        toast.info(t('import.list.opening_kept', { names: names.join(', ') }));
      }
      heading?.focus({ preventScroll: true });
    } catch (e) {
      undoError = errorText(e);
    } finally {
      busy = false;
      refresh();
    }
  }
</script>

{#if loadError}
  <section class="card">
    <p class="error" role="alert">{loadError}</p>
    <button class="btn" type="button" onclick={() => (attempt += 1)}>{t('common.retry')}</button>
  </section>
{:else if batches.length > 0}
  <section class="card" aria-labelledby="import-list-title" aria-busy={busy}>
    <h3 id="import-list-title" tabindex="-1" bind:this={heading}>{t('import.list.title')}</h3>
    {#if undoError}<p class="error" role="alert">{undoError}</p>{/if}
    <ul>
      {#each batches as batch (batch.id)}
        <li>
          <span class="num">{dateLabel(batch.date)}</span>
          <span>{t(`bank.${batch.bank}`)}</span>
          <span class="files muted">{batch.files.join(', ')}</span>
          <span class="num">{t('import.list.created', { count: batch.created })}</span>
          {#if batch.can_undo}
            <button class="btn" type="button" aria-label={t('import.list.undo', { date: dateLabel(batch.date) })} disabled={busy} onclick={() => undo(batch)}>{t('common.undo')}</button>
          {/if}
        </li>
      {/each}
    </ul>
  </section>
{/if}

<style>
  .card {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 12px;
  }

  h3 {
    margin: 0;
    font-size: 14px;
    font-weight: 600;
  }

  h3:focus {
    outline: 0;
  }

  p {
    margin: 0;
    overflow-wrap: anywhere;
  }

  ul {
    width: 100%;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    display: grid;
    grid-template-columns: 80px 56px minmax(0, 1fr) 120px 88px;
    gap: 16px;
    align-items: center;
    min-height: 56px;
    padding: 8px 0;
    border-top: 1px solid var(--line);
    font-size: 13px;
  }

  .files {
    overflow-wrap: anywhere;
  }

  .btn {
    justify-content: center;
  }
</style>
