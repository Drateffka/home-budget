<script lang="ts">
  import type { BankImportReview } from '$lib/bankImport.svelte';
  import { t } from '$lib/i18n/index.svelte';
  import { targetName } from '$lib/transferTargets';

  let {
    review,
    prompt,
    ondone,
    onsaved,
  }: {
    review: BankImportReview;
    prompt: NonNullable<BankImportReview['similar']>;
    ondone: (rowId: number) => void;
    onsaved: (rowId: number) => void;
  } = $props();

  let saveAsRule = $state(false);
  let onlyForAccount = $state(false);
  let createsRule = $state(false);

  const category = $derived(review.categories.find((c) => c.id === prompt.chosen.categoryId)?.name ?? '');
  const sourceAccount = $derived(review.lists.accounts.get(prompt.source.account_id ?? 0));
  const account = $derived(sourceAccount ? targetName(sourceAccount) : '');
  const accountLabel = $derived(t('import.similar.only_account', { name: account }));
  const status = $derived(review.similarMatches.status);
  const count = $derived(review.similarIds.length);
  const onVehicle = $derived(prompt.chosen.assetId !== null && review.lists.vehicles.has(prompt.chosen.assetId));

  $effect.pre(() => {
    if (status === 'found') createsRule = count === 0 && !onVehicle;
  });

  function finish(action: () => void) {
    if (review.savingRule) return;
    const rowId = prompt.source.id;
    action();
    ondone(rowId);
  }

  async function apply() {
    if (onVehicle || (!createsRule && !saveAsRule)) {
      finish(() => review.applyToSimilar());
      return;
    }
    const rowId = prompt.source.id;
    if (await review.saveRule(onlyForAccount)) onsaved(rowId);
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key !== 'Escape') return;
    event.preventDefault();
    event.stopPropagation();
    finish(() => review.closeSimilar());
  }
</script>

<div class="similar" role="group" aria-label={t('import.similar.label', { category })} aria-busy={review.savingRule}>
  <div class="what">
    <label for="import-similar-text" title={t('import.similar.label', { category })}>{t('import.similar.for', { category })}</label>
    <span class="num" class:error={review.ruleError} title={review.ruleError || undefined}>
      {#if review.savingRule}{t('import.similar.saving')}{:else if review.ruleError}{t('import.similar.not_saved')}{:else if status === 'too_short'}{t('import.similar.too_short')}{:else if status === 'found'}{t('import.similar.count', { count })}{/if}
    </span>
  </div>
  <input
    class="input"
    id="import-similar-text"
    title="Alt+P"
    aria-keyshortcuts="Alt+P"
    autocomplete="off"
    value={prompt.text}
    readonly={review.savingRule}
    oninput={(e) => review.setSimilarText(e.currentTarget.value)}
    onkeydown={onKeydown}
  />
  <div class="rule" title={onVehicle ? undefined : t('import.similar.rule_hint')}>
    {#if onVehicle}
      <span></span>
    {:else}
    {#if !createsRule}
      <label>
        <input type="checkbox" bind:checked={saveAsRule} onkeydown={onKeydown} />
        <span>{t('import.similar.save_rule')}</span>
      </label>
    {/if}
    <label class:unused={!createsRule && !saveAsRule}>
      <input type="checkbox" bind:checked={onlyForAccount} onkeydown={onKeydown} />
      <span title={accountLabel}>{accountLabel}</span>
    </label>
    {/if}
  </div>
  <button class="btn primary" type="button" disabled={status !== 'found' || (!createsRule && count === 0)} onkeydown={onKeydown} onclick={apply}>
    <span class="labels">
      <span class:unused={createsRule}>{t('import.similar.apply')}</span>
      <span class:unused={!createsRule}>{t('import.similar.create')}</span>
    </span>
  </button>
  <button class="btn" type="button" onkeydown={onKeydown} onclick={() => finish(() => review.closeSimilar())}>{t('import.similar.not_now')}</button>
</div>

<style>
  .similar {
    flex: none;
    display: grid;
    grid-template-columns: minmax(84px, max-content) minmax(100px, 1fr) minmax(156px, 182px) auto auto;
    align-items: center;
    gap: 8px;
    height: 48px;
    padding: 0 12px;
    border-bottom: 1px solid var(--line);
    background: var(--accent-soft);
    font-size: 13px;
  }

  .what {
    min-width: 0;
    max-width: 180px;
    display: flex;
    flex-direction: column;
    gap: 2px;
    line-height: 18px;
  }

  .what label,
  .what span,
  .rule span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .what span {
    height: 18px;
    font-size: 12px;
  }

  .error {
    color: var(--warn-fg);
    font-weight: 600;
  }

  .rule {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .rule label {
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 6px;
    height: 20px;
  }

  .rule input {
    flex: none;
    width: 16px;
    height: 16px;
    margin: 0;
    accent-color: var(--accent);
  }

  .labels {
    display: grid;
    justify-items: center;
  }

  .labels span {
    grid-area: 1 / 1;
  }

  .unused {
    visibility: hidden;
  }

  .input,
  .btn {
    height: 32px;
    font-size: 13px;
  }

  .btn {
    padding: 0 10px;
  }

  [aria-busy='true'] .btn {
    opacity: 0.6;
  }
</style>
