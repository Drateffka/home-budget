<script lang="ts">
  import { closeOnBackdrop } from '$lib/backdrop';
  import { onMount } from 'svelte';
  import { app, closeHelp, markHelpSeen } from '$lib/app.svelte';
  import { getLocale, t } from '$lib/i18n/index.svelte';
  import { allReleaseNotes, releaseNotes } from '$lib/releaseNotes';
  import Icon from './Icon.svelte';
  import TourImage from './TourImage.svelte';
  import { version } from '../../../package.json';

  const tabs = ['news', 'tour'] as const;
  const propertySteps = ['properties', 'property_detail', 'valuations', 'property_quick_add', 'bill_schedules', 'bills_board'];
  const properties = $derived(app.settings.module_properties === '1');
  const budget = $derived(app.settings.module_budget === '1');
  const vehicles = $derived(app.settings.module_vehicles === '1');
  const investments = $derived(app.settings.module_investments === '1');
  const trips = $derived(app.settings.module_trips === '1');
  const steps = $derived([
    'quick_add',
    'dashboard',
    'month',
    'import',
    ...(budget ? ['budget'] : []),
    'accounts',
    ...(properties ? propertySteps : []),
    ...(vehicles ? ['vehicles'] : []),
    ...(investments ? ['investments'] : []),
    ...(trips ? ['trips'] : []),
    'settings',
  ]);

  let tab = $state<(typeof tabs)[number]>('news');
  let step = $state(0);
  let tabButtons: HTMLButtonElement[] = $state([]);
  let nextButton: HTMLButtonElement | undefined = $state();
  const last = $derived(step === steps.length - 1);
  const notes = $derived(releaseNotes(getLocale(), version));
  const history = $derived(allReleaseNotes(getLocale()));

  onMount(() => {
    const opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    tabButtons[0]?.focus();
    return () => opener?.focus();
  });

  $effect(() => {
    if (tab === 'news') markHelpSeen().catch(() => null);
  });

  function selectTab(next: (typeof tabs)[number]) {
    tab = next;
    tabButtons[tabs.indexOf(next)]?.focus();
  }

  function onTabKeydown(event: KeyboardEvent) {
    if (event.key === 'ArrowRight' || event.key === 'ArrowLeft') {
      event.preventDefault();
      selectTab(tab === 'news' ? 'tour' : 'news');
    }
  }

  function next() {
    if (last) closeHelp();
    else step += 1;
  }

  function back() {
    step -= 1;
    if (step === 0) nextButton?.focus();
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key === 'Escape') {
      event.preventDefault();
      closeHelp();
    }
  }
</script>

<svelte:window onkeydown={onKeydown} />

<div class="scrim" role="presentation" {...closeOnBackdrop(closeHelp)}>
  <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="help-title" tabindex="-1">
    <div class="head">
      <h2 id="help-title">{t('help.title')}</h2>
      <button class="btn icon ghost" type="button" aria-label={t('common.close')} title="Esc" onclick={closeHelp}><Icon name="close" size={18} stroke={2} /></button>
    </div>

    <div class="tabs">
      <div class="segmented" role="tablist" aria-label={t('help.tabs')}>
        {#each tabs as option, i (option)}
          <button
            bind:this={tabButtons[i]}
            type="button"
            role="tab"
            id="help-tab-{option}"
            aria-selected={tab === option}
            aria-controls="help-panel-{option}"
            tabindex={tab === option ? 0 : -1}
            onclick={() => selectTab(option)}
            onkeydown={onTabKeydown}>{t(`help.tab_${option}`)}</button>
        {/each}
      </div>
    </div>

    {#if tab === 'news'}
      <div class="body" role="tabpanel" id="help-panel-news" aria-labelledby="help-tab-news" tabindex="0">
        {#if !notes}<p class="muted">{t('help.news_missing', { version })}</p>{/if}
        {#each history as entry, e (entry.title)}
          <details class="version" open={e === 0}>
            <summary><h3>{entry.title}</h3></summary>
            {#each entry.groups as group, g (g)}
              {#if group.heading}<p class="group">{group.heading}</p>{/if}
              {#if group.items.length}
                <ul>
                  {#each group.items as item, i (i)}
                    <li>
                      {item.text}
                      {#if item.children.length}
                        <ul>
                          {#each item.children as child, c (c)}<li>{child}</li>{/each}
                        </ul>
                      {/if}
                    </li>
                  {/each}
                </ul>
              {/if}
            {/each}
          </details>
        {/each}
      </div>
    {:else}
      <div class="body tour" role="tabpanel" id="help-panel-tour" aria-labelledby="help-tab-tour">
        <TourImage step={steps[step]} {budget} {properties} {vehicles} {investments} {trips} />
        <h3 aria-live="polite">{t(`help.tour.${steps[step]}.title`)}</h3>
        <p>{t(`help.tour.${steps[step]}.text`)}</p>
      </div>
      <div class="foot" data-dialog-footer>
        <span class="counter muted">{t('help.step', { current: step + 1, total: steps.length })}</span>
        <div class="actions">
          <button class="btn" type="button" disabled={step === 0} onclick={back}>
            <Icon name="left" size={16} stroke={2} />
            {t('help.back')}
          </button>
          <button bind:this={nextButton} class="btn primary" type="button" onclick={next}>
            {last ? t('common.close') : t('help.next')}
            {#if !last}<Icon name="right" size={16} stroke={2} />{/if}
          </button>
        </div>
      </div>
    {/if}
  </div>
</div>

<style>
  .scrim {
    position: fixed;
    inset: 0;
    background: var(--scrim);
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
    z-index: 50;
    padding: 16px;
  }

  .dialog {
    width: clamp(560px, 55vw, 1040px);
    max-width: 100%;
    max-height: 100%;
    min-height: 0;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--radius);
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  .dialog:focus {
    outline: none;
  }

  .head {
    flex: none;
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 14px 16px 6px 24px;
  }

  .head h2 {
    font-size: 18px;
    font-weight: 700;
  }

  .tabs {
    flex: none;
    padding: 6px 24px 10px;
  }

  .body {
    flex: 1 1 auto;
    min-height: 0;
    overflow-y: auto;
    padding: 6px 24px 20px;
    line-height: 1.5;
  }

  .body:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: -2px;
  }

  h3 {
    margin: 0 0 8px;
    font-size: 15px;
    font-weight: 700;
  }

  .version {
    padding: 8px 0;
    border-bottom: 1px solid var(--line);
  }

  .version:last-child {
    border-bottom: 0;
  }

  .version[open] {
    padding-bottom: 14px;
  }

  summary {
    display: flex;
    align-items: center;
    gap: 8px;
    cursor: pointer;
    list-style: none;
  }

  summary::-webkit-details-marker {
    display: none;
  }

  summary::before {
    content: '';
    flex: none;
    width: 7px;
    height: 7px;
    border-right: 2px solid var(--muted);
    border-bottom: 2px solid var(--muted);
    transform: rotate(-45deg);
    transition: transform 0.15s;
  }

  .version[open] > summary::before {
    transform: rotate(45deg);
  }

  summary h3 {
    margin: 0;
  }

  summary:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
    border-radius: 4px;
  }

  .version[open] > summary {
    margin-bottom: 4px;
  }

  .group {
    margin: 14px 0 4px;
    font-weight: 600;
  }

  ul {
    margin: 0;
    padding-left: 20px;
  }

  li {
    margin: 4px 0;
  }

  li ul {
    margin-top: 4px;
  }

  .tour {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .tour h3 {
    margin: 12px 0 0;
  }

  .tour p {
    margin: 0;
  }

  .foot {
    flex: none;
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 12px;
    padding: 14px 24px 18px;
    border-top: 1px solid var(--line);
  }

  .counter {
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }

  .actions {
    display: flex;
    gap: 8px;
  }
</style>
