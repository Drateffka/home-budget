<script lang="ts">
  import type { BankImportReview } from '$lib/bankImport.svelte';
  import { t } from '$lib/i18n/index.svelte';
  import Icon from './Icon.svelte';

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

  const category = $derived(review.categories.find((c) => c.id === prompt.chosen.categoryId)?.name ?? '');
  const status = $derived(review.similarMatches.status);
  const count = $derived(review.similarIds.length);
  const onVehicle = $derived(prompt.chosen.assetId !== null && review.lists.vehicles.has(prompt.chosen.assetId));

  function finish(action: () => void) {
    if (review.savingRule) return;
    const rowId = prompt.source.id;
    action();
    ondone(rowId);
  }

  async function apply() {
    if (onVehicle || !saveAsRule) {
      finish(() => review.applyToSimilar());
      return;
    }
    const rowId = prompt.source.id;
    if (await review.saveRule()) onsaved(rowId);
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key !== 'Escape') return;
    event.preventDefault();
    event.stopPropagation();
    finish(() => review.closeSimilar());
  }
</script>

<li class="similar" role="group" aria-label={t('import.similar.label', { category })} aria-busy={review.savingRule}>
  <label for="import-similar-text" title={t('import.similar.label', { category })}>{t('import.similar.for', { category })}</label>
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
  <span class="num count" class:error={review.ruleError} title={review.ruleError || undefined}>
    {#if review.savingRule}{t('import.similar.saving')}{:else if review.ruleError}{t('import.similar.not_saved')}{:else if status === 'too_short'}{t('import.similar.too_short')}{:else if status === 'found'}{t('import.similar.count', { count })}{/if}
  </span>
  {#if onVehicle}
    <span></span>
  {:else}
    <label class="rule">
      <input type="checkbox" bind:checked={saveAsRule} onkeydown={onKeydown} />
      <span>{t('import.similar.save_rule')}</span>
    </label>
  {/if}
  <button class="btn primary" type="button" disabled={status !== 'found' || count === 0} onkeydown={onKeydown} onclick={apply}>{t('import.similar.apply')}</button>
  <button class="btn icon ghost close" type="button" aria-label={t('import.similar.not_now')} title={t('import.similar.not_now')} onkeydown={onKeydown} onclick={() => finish(() => review.closeSimilar())}>
    <Icon name="close" size={16} stroke={2} />
  </button>
</li>

<style>
  .similar {
    display: grid;
    grid-template-columns: max-content minmax(100px, 220px) minmax(0, 1fr) auto auto 28px;
    align-items: center;
    gap: 8px;
    min-height: 44px;
    padding: 4px 8px 4px 94px;
    border-left: 4px solid transparent;
    border-bottom: 1px solid var(--line);
    background: var(--accent-soft);
    font-size: 13px;
  }

  @container (max-width: 899px) {
    .similar {
      grid-template-columns: minmax(0, max-content) minmax(64px, 1fr) max-content auto auto 28px;
      padding-left: 34px;
    }
  }

  label,
  .count,
  .rule span {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .count {
    font-weight: 600;
  }

  .error {
    color: var(--warn-fg);
  }

  .rule {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .rule input {
    flex: none;
    width: 16px;
    height: 16px;
    margin: 0;
    accent-color: var(--accent);
  }

  .input,
  .btn {
    height: 30px;
    font-size: 13px;
  }

  .btn {
    padding: 0 10px;
  }

  .close {
    width: 28px;
    padding: 0;
  }

  [aria-busy='true'] .btn {
    opacity: 0.6;
  }
</style>
