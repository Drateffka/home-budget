<script lang="ts">
  import { closeOnBackdrop } from '$lib/backdrop';
  import { goto } from '$app/navigation';
  import { api, type Avatar as AvatarKey, type Profile } from '$lib/api';
  import { app, createAndOpenProfile, openProfile } from '$lib/app.svelte';
  import { errorText, getLocale, locales, t, type Locale } from '$lib/i18n/index.svelte';
  import Avatar from './Avatar.svelte';
  import { toast } from '$lib/toast.svelte';
  import AvatarPicker from './AvatarPicker.svelte';
  import DeleteProfileDialog from './DeleteProfileDialog.svelte';
  import Icon from './Icon.svelte';
  import ImportProfile from './ImportProfile.svelte';
  import Logo from './Logo.svelte';

  let adding = $state<{ name: string; avatar: AvatarKey; photo: string | null; locale: Locale } | null>(null);
  let error = $state(app.pickerError);
  let busy = $state(false);
  let nameInput = $state<HTMLInputElement | null>(null);
  let menuFor = $state<string | null>(null);
  let deleting = $state<Profile | null>(null);

  $effect(() => {
    nameInput?.focus();
  });

  async function choose(id: string) {
    if (busy) return;
    busy = true;
    error = '';
    app.pickerError = '';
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
    adding = { name: '', avatar: 'odi-sage', photo: null, locale: getLocale() };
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
      await createAndOpenProfile(name, adding.avatar, adding.locale, adding.photo);
      adding = null;
      goto('/');
    } catch (e) {
      error = errorText(e);
    } finally {
      busy = false;
    }
  }

  async function exportProfile(profile: Profile) {
    menuFor = null;
    try {
      const path = await api.exportProfile(profile.id);
      if (path) toast.success(t('profile.exported', { path }));
    } catch (e) {
      toast.error(errorText(e));
    }
  }

  function startDeleting(profile: Profile) {
    menuFor = null;
    deleting = profile;
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key !== 'Escape') return;
    menuFor = null;
    if (adding) {
      adding = null;
      error = '';
    }
  }

  function onWindowClick(event: MouseEvent) {
    if (menuFor && !(event.target instanceof Element && event.target.closest('.tile-menu, .menu-toggle'))) menuFor = null;
  }
</script>

<svelte:window onkeydown={onKeydown} onclick={onWindowClick} />

<div class="picker">
  <Logo size={56} />
  <h1>{t('profile.picker_title')}</h1>
  <div class="tiles">
    {#each app.profiles as profile (profile.id)}
      <div class="tile-wrap">
        <button class="tile" type="button" disabled={busy} onclick={() => choose(profile.id)}>
          <Avatar avatar={profile.avatar} name={profile.name} photo={app.photos[profile.id]} size={120} decorative />
          <span class="name">{profile.name}</span>
        </button>
        <button
          class="btn icon ghost menu-toggle"
          type="button"
          aria-label={t('profile.options', { name: profile.name })}
          aria-haspopup="menu"
          aria-expanded={menuFor === profile.id}
          onclick={() => (menuFor = menuFor === profile.id ? null : profile.id)}
        ><Icon name="more" size={18} stroke={2.5} /></button>
        {#if menuFor === profile.id}
          <div class="tile-menu" role="menu" aria-label={t('profile.options', { name: profile.name })}>
            <button type="button" role="menuitem" onclick={() => exportProfile(profile)}><Icon name="export" size={16} />{t('profile.export')}</button>
            <button type="button" role="menuitem" class="danger" onclick={() => startDeleting(profile)}><Icon name="trash" size={16} />{t('profile.delete')}</button>
          </div>
        {/if}
      </div>
    {/each}
    <button class="tile add" type="button" onclick={startAdding}>
      <span class="plus"><Icon name="plus" size={40} stroke={2} /></span>
      <span class="name">{t('profile.add')}</span>
    </button>
  </div>
  <ImportProfile />
  {#if error && !adding}<p class="error" role="alert">{error}</p>{/if}
</div>

{#if deleting}
  <DeleteProfileDialog profile={deleting} onclose={() => (deleting = null)} />
{/if}

{#if adding}
  <div class="scrim" role="presentation" {...closeOnBackdrop(() => (adding = null))}>
    <form class="dialog" aria-label={t('profile.new')} onsubmit={(e) => { e.preventDefault(); save(); }}>
      <p class="step muted">{t('onboarding.step', { current: 1, total: 4 })}</p>
      <h2>{t('profile.new')}</h2>
      <label class="field">{t('profile.name')}<input class="input" bind:value={adding.name} bind:this={nameInput} maxlength="40" /></label>
      <AvatarPicker bind:value={adding.avatar} bind:photo={adding.photo} name={adding.name} />
      <div class="field">
        <span id="profile-language">{t('settings.language')}</span>
        <div class="segmented" role="radiogroup" aria-labelledby="profile-language">
          {#each locales as option (option.code)}
            <button type="button" role="radio" aria-checked={adding.locale === option.code} onclick={() => adding && (adding.locale = option.code)}>{option.label}</button>
          {/each}
        </div>
      </div>
      {#if error}<p class="error" role="alert">{error}</p>{/if}
      <div class="dialog-actions" data-dialog-footer>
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

  .tile-wrap {
    position: relative;
  }

  .menu-toggle {
    position: absolute;
    top: 4px;
    right: 4px;
    width: 32px;
    height: 32px;
    border-radius: 50%;
    color: var(--muted);
  }

  .menu-toggle:hover,
  .menu-toggle[aria-expanded='true'] {
    background: var(--surface);
    border-color: var(--line);
    color: var(--ink);
  }

  .tile-menu {
    position: absolute;
    top: 40px;
    right: 4px;
    z-index: 10;
    min-width: 180px;
    padding: 6px;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--radius-s);
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.12);
    display: flex;
    flex-direction: column;
    text-align: left;
  }

  .tile-menu button {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 36px;
    padding: 0 10px;
    border: 0;
    border-radius: var(--radius-s);
    background: transparent;
    color: var(--ink);
    font: inherit;
    font-weight: 600;
    font-size: 14px;
    cursor: pointer;
  }

  .tile-menu button:hover,
  .tile-menu button:focus-visible {
    background: var(--bg);
    outline: none;
  }

  .tile-menu .danger {
    color: var(--expense);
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

  .dialog .step {
    margin: 0 0 -8px;
    font-size: 13px;
    font-weight: 600;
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
