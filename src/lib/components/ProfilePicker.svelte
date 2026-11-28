<script lang="ts">
  import { goto } from '$app/navigation';
  import type { Avatar as AvatarKey } from '$lib/api';
  import { app, createAndOpenProfile, openProfile } from '$lib/app.svelte';
  import { errorText, getLocale, locales, t, type Locale } from '$lib/i18n/index.svelte';
  import Avatar from './Avatar.svelte';
  import AvatarPicker from './AvatarPicker.svelte';
  import Icon from './Icon.svelte';
  import Logo from './Logo.svelte';

  let adding = $state<{ name: string; avatar: AvatarKey; locale: Locale } | null>(null);
  let error = $state('');
  let busy = $state(false);
  let nameInput = $state<HTMLInputElement | null>(null);

  $effect(() => {
    nameInput?.focus();
  });

  async function choose(id: string) {
    if (busy) return;
    busy = true;
    error = '';
    try {
      await openProfile(id);
      goto('/');
    } catch (e) {
      error = errorText(e);
    } finally {
      busy = false;
    }
  }

  function startAdding() {
    error = '';
    adding = { name: '', avatar: 'odi-sage', locale: getLocale() };
  }

  async function save() {
    if (!adding || busy) return;
    const name = adding.name.trim();
    if (!name) {
      error = t('error.name_required');
      return;
    }
    busy = true;
    try {
      await createAndOpenProfile(name, adding.avatar, adding.locale);
      adding = null;
      goto('/accounts?new=1');
    } catch (e) {
      error = errorText(e);
    } finally {
      busy = false;
    }
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key === 'Escape' && adding) {
      adding = null;
      error = '';
    }
  }
</script>

<svelte:window onkeydown={onKeydown} />

<div class="picker">
  <Logo size={56} />
  <h1>{t('profile.picker_title')}</h1>
  <div class="tiles">
    {#each app.profiles as profile (profile.id)}
      <button class="tile" type="button" disabled={busy} onclick={() => choose(profile.id)}>
        <Avatar avatar={profile.avatar} name={profile.name} size={120} decorative />
        <span class="name">{profile.name}</span>
      </button>
    {/each}
    <button class="tile add" type="button" onclick={startAdding}>
      <span class="plus"><Icon name="plus" size={40} stroke={2} /></span>
      <span class="name">{t('profile.add')}</span>
    </button>
  </div>
  {#if error && !adding}<p class="error" role="alert">{error}</p>{/if}
</div>

{#if adding}
  <div class="scrim" role="presentation" onclick={(e) => e.target === e.currentTarget && (adding = null)}>
    <form class="dialog" aria-label={t('profile.new')} onsubmit={(e) => { e.preventDefault(); save(); }}>
      <h2>{t('profile.new')}</h2>
      <label class="field">{t('profile.name')}<input class="input" bind:value={adding.name} bind:this={nameInput} maxlength="40" /></label>
      <AvatarPicker bind:value={adding.avatar} name={adding.name} />
      <div class="field">
        <span id="profile-language">{t('settings.language')}</span>
        <div class="segmented" role="radiogroup" aria-labelledby="profile-language">
          {#each locales as option (option.code)}
            <button type="button" role="radio" aria-checked={adding.locale === option.code} onclick={() => adding && (adding.locale = option.code)}>{option.label}</button>
          {/each}
        </div>
      </div>
      {#if error}<p class="error" role="alert">{error}</p>{/if}
      <div class="dialog-actions">
        <button class="btn" type="button" onclick={() => { adding = null; error = ''; }}>{t('common.cancel')}</button>
        <button class="btn primary" type="submit" disabled={busy}>{t('profile.create')}</button>
      </div>
    </form>
  </div>
{/if}

<style>
  .picker {
    min-height: 100vh;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 20px;
    padding: 32px 16px;
    text-align: center;
  }

  h1 {
    margin: 0 0 8px;
  }

  .tiles {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 24px;
    max-width: 840px;
  }

  .tile {
    width: 152px;
    padding: 12px 8px;
    border: 2px solid transparent;
    border-radius: var(--radius);
    background: transparent;
    color: var(--ink);
    cursor: pointer;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 12px;
    font: inherit;
  }

  .tile:hover:not(:disabled),
  .tile:focus-visible {
    background: var(--surface);
    border-color: var(--accent);
    outline: none;
  }

  .tile:disabled {
    cursor: progress;
  }

  .name {
    font-weight: 700;
    font-size: 15px;
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .plus {
    width: 120px;
    height: 120px;
    border-radius: 50%;
    border: 2px dashed var(--line);
    color: var(--muted);
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .add .name {
    color: var(--muted);
  }

  .scrim {
    position: fixed;
    inset: 0;
    background: var(--scrim);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 50;
    padding: 24px;
  }

  .dialog {
    width: 460px;
    max-width: 100%;
    max-height: 100%;
    overflow-y: auto;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--radius);
    padding: 24px;
    display: flex;
    flex-direction: column;
    gap: 14px;
    text-align: left;
  }

  .dialog h2 {
    font-size: 20px;
    margin: 0;
  }

  .dialog-actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
</style>
