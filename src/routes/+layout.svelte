<script lang="ts">
  import '@fontsource-variable/manrope';
  import '$lib/theme.css';
  import { onMount } from 'svelte';
  import { goto } from '$app/navigation';
  import { api } from '$lib/api';
  import { app, loadAppState, openQuickAdd } from '$lib/app.svelte';
  import { locales, setLocale, t, type Locale } from '$lib/i18n/index.svelte';
  import KpiBar from '$lib/components/KpiBar.svelte';
  import Logo from '$lib/components/Logo.svelte';
  import QuickAdd from '$lib/components/QuickAdd.svelte';
  import Sidebar from '$lib/components/Sidebar.svelte';
  import Toasts from '$lib/components/Toasts.svelte';

  let { children } = $props();
  let chosen = $state<Locale>('pl');

  onMount(loadAppState);

  async function start() {
    await api.initialize(chosen);
    await loadAppState();
    goto('/accounts?new=1');
  }

  function onKeydown(event: KeyboardEvent) {
    const target = event.target instanceof Element ? event.target : null;
    const typing = target?.closest('input, textarea, select, [contenteditable]');
    if (!typing && !app.quickAdd.open && app.initialized && (event.key === 'n' || event.key === 'N') && !event.ctrlKey && !event.metaKey) {
      event.preventDefault();
      openQuickAdd();
    }
  }
</script>

<svelte:window onkeydown={onKeydown} />

{#if !app.ready}
  <div class="center"><Logo size={72} /></div>
{:else if !app.initialized}
  <div class="center">
    <div class="welcome card">
      <Logo size={96} />
      <h1>{t('welcome.title')}</h1>
      <p class="muted">{t('welcome.subtitle')}</p>
      <div class="segmented" role="radiogroup" aria-label={t('settings.language')}>
        {#each locales as option (option.code)}
          <button type="button" role="radio" aria-checked={chosen === option.code} onclick={() => { chosen = option.code; setLocale(option.code); }}>{option.label}</button>
        {/each}
      </div>
      <button class="btn primary big" type="button" onclick={start}>{t('welcome.start')}</button>
    </div>
  </div>
{:else}
  <div class="shell">
    <Sidebar />
    <div class="main">
      <KpiBar />
      {@render children()}
    </div>
  </div>
  {#if app.quickAdd.open}
    {#key app.quickAdd.editing}
      <QuickAdd />
    {/key}
  {/if}
{/if}

<Toasts />

<style>
  .shell {
    display: flex;
    min-height: 100vh;
  }

  .main {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }

  .center {
    min-height: 100vh;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 24px;
  }

  .welcome {
    width: 440px;
    padding: 40px;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 16px;
    text-align: center;
  }

  .welcome p {
    margin: 0;
  }

  .welcome .segmented {
    width: 100%;
  }

  .big {
    height: 48px;
    width: 100%;
    justify-content: center;
    font-size: 15px;
  }
</style>
