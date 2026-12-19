<script lang="ts">
  import { onDestroy, onMount, tick } from 'svelte';
  import type { BankImport, BankImportNumber, SavedBankImport } from '$lib/api';
  import { app } from '$lib/app.svelte';
  import { BankImportReview, type ReviewEvents } from '$lib/bankImport.svelte';
  import { t } from '$lib/i18n/index.svelte';
  import { countTwoRowTransfers } from '$lib/importLinks';
  import { confirmEndImport, endImport, importSession } from '$lib/importSession.svelte';
  import { toast } from '$lib/toast.svelte';
  import BankImportFiles from './BankImportFiles.svelte';
  import BankImportList from './BankImportList.svelte';
  import BankImportRows from './BankImportRows.svelte';
  import BankImportSummary from './BankImportSummary.svelte';
  import Icon from './Icon.svelte';

  let { onclose }: { onclose: () => void } = $props();

  type Step =
    | { name: 'files'; message: string }
    | { name: 'review' }
    | { name: 'summary'; saved: SavedBankImport; numbers: BankImportNumber[]; twoRowTransfers: number };

  const shownEvents: ReviewEvents = {
    onsaved: showSummary,
    onexpired: (message) => {
      endImport();
      showStep({ name: 'files', message });
    },
  };

  let step = $state.raw<Step>(importSession.review ? { name: 'review' } : { name: 'files', message: '' });
  let heading = $state<HTMLHeadingElement>();
  const review = $derived(importSession.review);

  async function showStep(next: Step) {
    step = next;
    await tick();
    heading?.focus({ preventScroll: true });
  }

  function showReview(view: BankImport) {
    if (review?.token === view.token) {
      review.show(view);
    } else {
      endImport();
      importSession.review = new BankImportReview(view, shownEvents);
    }
    showStep({ name: 'review' });
  }

  function showSummary(saved: SavedBankImport) {
    const numbers = review?.view.numbers ?? [];
    const twoRowTransfers = saved.batch_id !== null && review ? countTwoRowTransfers(review.drafts) : 0;
    endImport();
    showStep({ name: 'summary', saved, numbers, twoRowTransfers });
  }

  function awayEvents(profile: string): ReviewEvents {
    return {
      onsaved: (saved) => {
        endImport();
        if (saved.batch_id !== null) toast.success(t('import.leave.saved', { profile }));
        else toast.info(t('import.leave.not_saved', { profile }));
      },
      onexpired: (message) => {
        endImport();
        toast.warning(message);
      },
    };
  }

  async function cancel() {
    if (await confirmEndImport()) onclose();
  }

  $effect(() => {
    if (step.name === 'review' && !review) showStep({ name: 'files', message: '' });
  });

  onMount(() => {
    if (review) {
      review.events = shownEvents;
      review.reloadOnReturn();
    }
    heading?.focus({ preventScroll: true });
  });

  onDestroy(() => {
    if (review) review.events = awayEvents(app.profile?.name ?? '');
  });
</script>

{#if step.name === 'review' && review}
  <BankImportRows {review} oncancel={cancel} bind:heading />
{:else}
  <div class="page">
    <a class="back" href="/month"><Icon name="left" size={16} />{t('import.back')}</a>
    <div class="page-head">
      <h1 tabindex="-1" bind:this={heading}>{t('import.title')}</h1>
    </div>
    {#if step.name === 'summary'}
      <BankImportSummary saved={step.saved} numbers={step.numbers} twoRowTransfers={step.twoRowTransfers} onclose={cancel} />
    {:else if step.name === 'files'}
      <BankImportFiles message={step.message} onready={showReview} oncancel={cancel} />
      <BankImportList />
    {/if}
  </div>
{/if}

<style>
  h1:focus {
    outline: 0;
  }

  .back {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    align-self: flex-start;
    font-size: 13px;
    font-weight: 600;
    color: var(--accent-ink);
    text-decoration: none;
  }

  .back:hover {
    text-decoration: underline;
  }
</style>
