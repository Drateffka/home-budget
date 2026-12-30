<script lang="ts">
  import '@fontsource-variable/manrope';
  import '$lib/theme.css';
  import { onMount } from 'svelte';
  import { goto } from '$app/navigation';
  import { anyDialogOpen } from '$lib/backdrop';
  import type { Avatar } from '$lib/api';
  import { app, createAndOpenProfile, openQuickAdd, startApp, transactionDialogOpen } from '$lib/app.svelte';
  import ConfirmDialog from '$lib/components/ConfirmDialog.svelte';
  import { confirmDialog } from '$lib/confirm.svelte';
  import Help from '$lib/components/Help.svelte';
  import { errorText, getLocale, locales, setLocale, t, type Locale } from '$lib/i18n/index.svelte';
  import AvatarPicker from '$lib/components/AvatarPicker.svelte';
  import ImportProfile from '$lib/components/ImportProfile.svelte';
  import KpiBar from '$lib/components/KpiBar.svelte';
  import Logo from '$lib/components/Logo.svelte';
  import Onboarding from '$lib/components/Onboarding.svelte';
  import ProfilePicker from '$lib/components/ProfilePicker.svelte';
  import QuickAdd from '$lib/components/QuickAdd.svelte';
  import RefundDetails from '$lib/components/RefundDetails.svelte';
  import RefundForm from '$lib/components/RefundForm.svelte';
  import Sidebar from '$lib/components/Sidebar.svelte';
  import Toasts from '$lib/components/Toasts.svelte';
  import UpdateDialog from '$lib/components/UpdateDialog.svelte';
  import { checkAtStart, updates } from '$lib/updates.svelte';

  let { children } = $props();
  let chosen = $state<Locale>('pl');
  let customName = $state<string | null>(null);
  let avatar = $state<Avatar>('odi-sage');
  let photo = $state<string | null>(null);
  let startError = $state('');
  let busy = $state(false);
  const profileName = $derived(customName ?? t('profile.default_name'));

  onMount(() => {
    startApp();
    checkAtStart();
  });

  $effect(() => {
    if (app.phase === 'welcome') chosen = getLocale();
  });

  async function start() {
    const name = profileName.trim();
    if (!name) {
      startError = t('error.name_required');
      return;
    }
    if (busy) return;
    busy = true;
    try {
      await createAndOpenProfile(name, avatar, chosen, photo);
      goto('/');
    } catch (e) {
      startError = errorText(e);
    } finally {
      busy = false;
    }
  }

  function onKeydown(event: KeyboardEvent) {
    const target = event.target instanceof Element ? event.target : null;
    const typing = target?.closest('input, textarea, select, [contenteditable]');
    if (event.key !== 'n' && event.key !== 'N') return;
    if (!typing && !transactionDialogOpen() && !app.helpOpen && !confirmDialog.request && !anyDialogOpen() && app.phase === 'main' && !event.ctrlKey && !event.metaKey) {
      event.preventDefault();
      openQuickAdd();
    }
  }
</script>

<svelte:window onkeydown={onKeydown} />

{#if app.phase === 'loading'}
  <div class="center"><Logo size={72} /></div>
{:else if app.phase === 'welcome'}
  <div class="center">
    <div class="welcome card">
      <p class="step muted">{t('onboarding.step', { current: 1, total: 4 })}</p>
      <Logo size={80} />
      <h1>{t('welcome.title')}</h1>
      <p class="muted">{t('welcome.subtitle')}</p>
      <div class="segmented" role="radiogroup" aria-label={t('settings.language')}>
        {#each locales as option (option.code)}
          <button type="button" role="radio" aria-checked={chosen === option.code} onclick={() => { chosen = option.code; setLocale(option.code); }}>{option.label}</button>
        {/each}
      </div>
      <label class="field">{t('profile.name')}
        <input class="input" value={profileName} oninput={(e) => { customName = e.currentTarget.value; startError = ''; }} onkeydown={(e) => e.key === 'Enter' && start()} maxlength="40" />
      </label>
      <AvatarPicker bind:value={avatar} bind:photo name={profileName} />
      {#if startError}<p class="error" role="alert">{startError}</p>{/if}
      <button class="btn primary big" type="button" onclick={start}>{t('welcome.start')}</button>
      <ImportProfile />
    </div>
  </div>
{:else if app.phase === 'picker'}
  <ProfilePicker />
{:else if app.phase === 'onboarding'}
  <Onboarding />
{:else}
  <div class="shell" inert={app.refund !== null}>
    <Sidebar />
    <div class="main">
      <KpiBar />
      {@render children()}
    </div>
  </div>
  {#if app.quickAdd.open}
    {#key app.quickAdd.editing ?? app.quickAdd.rule}
      <QuickAdd />
    {/key}
  {/if}
  {#if app.refund}
    {#key app.refund}
      {#if app.refund.kind === 'form'}<RefundForm />{:else}<RefundDetails />{/if}
    {/key}
  {/if}
  {#if app.helpOpen}
    <Help />
  {/if}
{/if}

{#if confirmDialog.request}
  {#key confirmDialog.request}
    <ConfirmDialog />
  {/key}
{/if}

{#if updates.offer}
  <UpdateDialog />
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
    position: relative;
    width: 480px;
    max-width: 100%;
    padding: 32px 40px;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 14px;
    text-align: center;
  }

  .welcome p {
    margin: 0;
  }

  .welcome .step {
    position: absolute;
    top: 16px;
    left: 20px;
    font-size: 13px;
    font-weight: 600;
  }

  .welcome .segmented,
  .welcome :global(.field) {
    width: 100%;
    text-align: left;
  }

  .big {
    height: 48px;
    width: 100%;
    justify-content: center;
    font-size: 15px;
  }
</style>
