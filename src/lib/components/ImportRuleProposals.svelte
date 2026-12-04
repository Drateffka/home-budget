<script lang="ts">
  import { onDestroy, onMount, tick } from 'svelte';
  import { api, type ImportRuleProposal } from '$lib/api';
  import { refresh } from '$lib/app.svelte';
  import { errorText, t } from '$lib/i18n/index.svelte';
  import { toast } from '$lib/toast.svelte';

  let { onclose }: { onclose: () => void } = $props();

  let proposals = $state.raw<ImportRuleProposal[] | null>(null);
  let unclear = $state(0);
  let unchecked = $state.raw<ReadonlySet<string>>(new Set());
  let error = $state('');
  let busy = $state(false);
  let heading = $state<HTMLHeadingElement>();
  let isOpen = true;

  const chosen = $derived((proposals ?? []).filter((proposal) => !unchecked.has(key(proposal))));
  const hasProperties = $derived((proposals ?? []).some((proposal) => proposal.asset_id !== null));

  onMount(() => {
    heading?.focus();
    void load();
  });

  onDestroy(() => (isOpen = false));

  function key({ pattern, account_id }: ImportRuleProposal): string {
    return JSON.stringify([pattern, account_id]);
  }

  async function load() {
    const found = await api.suggestImportRules().catch((e) => {
      error = error || errorText(e);
      return null;
    });
    if (!found || !isOpen) return;
    proposals = found.proposals;
    unclear = found.unclear_kinds;
    await tick();
    if (document.activeElement === heading) heading?.scrollIntoView({ block: 'nearest' });
  }

  async function retry() {
    if (busy) return;
    busy = true;
    error = '';
    await load();
    busy = false;
  }

  function check(items: ImportRuleProposal[], on: boolean) {
    const next = new Set(unchecked);
    for (const item of items) {
      if (on) next.delete(key(item));
      else next.add(key(item));
    }
    unchecked = next;
  }

  async function create() {
    if (busy || chosen.length === 0) return;
    const count = chosen.length;
    busy = true;
    error = '';
    try {
      await api.createImportRules(chosen.map(({ pattern, account_id, category_id, asset_id }) => ({ pattern, account_id, category_id, asset_id })));
      toast.success(t('import_rules.proposals.created', { count }));
      refresh();
      if (isOpen) onclose();
    } catch (e) {
      error = errorText(e);
      if (!isOpen) toast.error(error);
      else await load();
    } finally {
      busy = false;
    }
  }
</script>

<div class="proposals" aria-busy={busy || (proposals === null && !error)}>
  <div class="head">
    <h3 tabindex="-1" bind:this={heading}>{t('import_rules.proposals.title')}</h3>
    <button class="btn" type="button" onclick={() => busy || onclose()}>{t(proposals?.length === 0 ? 'common.close' : 'common.cancel')}</button>
    {#if proposals && proposals.length > 0}
      <button class="btn primary" type="button" disabled={chosen.length === 0} aria-disabled={busy} onclick={create}>{t('import_rules.proposals.create')}</button>
    {/if}
  </div>
  {#if error}
    <div class="failed">
      <p class="error" role="alert">{error}</p>
      {#if proposals === null}<button class="btn" type="button" onclick={retry}>{t('common.retry')}</button>{/if}
    </div>
  {/if}
  {#if proposals === null}
    {#if !error}<p class="muted" role="status">{t('import.bank.loading')}</p>{/if}
  {:else if proposals.length === 0}
    <p class="muted" role="status">{t('import_rules.proposals.none')}</p>
  {:else}
    <p class="muted">{t('import_rules.proposals.hint')}</p>
  {/if}
  {#if unclear > 0}<p class="muted">{t('import_rules.proposals.unclear', { count: unclear })}</p>{/if}
  {#if proposals && proposals.length > 0}
    <label class="all">
      <input
        type="checkbox"
        checked={chosen.length === proposals.length}
        indeterminate={chosen.length > 0 && chosen.length < proposals.length}
        onchange={(e) => check(proposals ?? [], e.currentTarget.checked)}
      />
      {t('import.review.select_all', { count: proposals.length })}
    </label>
    <ul aria-label={t('import_rules.proposals.title')}>
      {#each proposals as proposal (key(proposal))}
        {@const account = proposal.account_name ?? t('import_rules.any_account')}
        <li>
          <label class:with-property={hasProperties}>
            <input type="checkbox" checked={!unchecked.has(key(proposal))} onchange={(e) => check([proposal], e.currentTarget.checked)} />
            <strong title={proposal.pattern}>{proposal.pattern}</strong>
            <span title={account}>{account}</span>
            <span title={proposal.category_name}>{proposal.category_name}</span>
            {#if hasProperties}<span title={proposal.asset_name ?? undefined}>{proposal.asset_name ?? ''}</span>{/if}
            <span class="num">{t('import_rules.proposals.lines', { count: proposal.lines })}</span>
            {#if proposal.different > 0}<small>{t('import_rules.proposals.different', { count: proposal.different })}</small>{/if}
            {#if proposal.has_other_kind}<small>{t('import_rules.proposals.other_kind')}</small>{/if}
          </label>
        </li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .proposals {
    display: flex;
    flex-direction: column;
    gap: 12px;
    font-size: 13px;
  }

  .head,
  .failed {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  h3 {
    flex: 1;
    min-width: 0;
    margin: 0;
    font-size: 14px;
  }

  h3:focus {
    outline: 0;
  }

  p {
    margin: 0;
    line-height: 1.5;
    overflow-wrap: anywhere;
  }

  .failed p {
    flex: 1;
    min-width: 0;
  }

  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    border-top: 1px solid var(--line);
  }

  .all {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  li label {
    display: grid;
    grid-template-columns: 18px minmax(0, 1.4fr) minmax(0, 1fr) minmax(0, 1fr) 92px;
    align-items: center;
    gap: 2px 10px;
    min-height: 44px;
    padding: 6px 0;
    cursor: pointer;
  }

  li .with-property {
    grid-template-columns: 18px minmax(0, 1.4fr) minmax(0, 1fr) minmax(0, 1fr) minmax(0, 1fr) 92px;
  }

  input {
    width: 18px;
    height: 18px;
    margin: 0;
    accent-color: var(--accent);
  }

  strong,
  span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .num {
    text-align: right;
  }

  small {
    grid-column: 2 / -1;
    color: var(--warn-fg);
    font-size: 12px;
  }
</style>
