<script lang="ts">
  import { avatars, photoAvatar, type Avatar as AvatarKey } from '$lib/api';
  import { t } from '$lib/i18n/index.svelte';
  import { checkPhotoFile, loadImage, photoTypes, releaseImage } from '$lib/photo';
  import Avatar from './Avatar.svelte';
  import PhotoCrop from './PhotoCrop.svelte';

  let { value = $bindable(), name, photo = $bindable(null) }: { value: AvatarKey; name: string; photo?: string | null } = $props();
  const uid = $props.id();

  let fileInput = $state<HTMLInputElement | null>(null);
  let chooseButton = $state<HTMLButtonElement | null>(null);
  let cropping = $state<HTMLImageElement | null>(null);
  let error = $state('');

  async function onFile(event: Event & { currentTarget: HTMLInputElement }) {
    const file = event.currentTarget.files?.[0];
    event.currentTarget.value = '';
    if (!file) return;
    const problem = checkPhotoFile(file);
    if (problem) {
      error = t(problem);
      return;
    }
    try {
      cropping = await loadImage(file);
      error = '';
    } catch {
      error = t('photo.error_unreadable');
    }
  }

  function closeCrop() {
    if (cropping) releaseImage(cropping);
    cropping = null;
    chooseButton?.focus();
  }

  function useCropped(cropped: string) {
    photo = cropped;
    value = photoAvatar;
    closeCrop();
  }

  function removePhoto() {
    photo = null;
    error = '';
    if (value === photoAvatar) value = 'odi-sage';
    chooseButton?.focus();
  }
</script>

<div class="field">
  <span id="{uid}-avatar">{t('profile.avatar')}</span>
  <div class="avatars" role="radiogroup" aria-labelledby="{uid}-avatar">
    {#each avatars as key (key)}
      <button type="button" role="radio" aria-checked={value === key} aria-label={t(`avatar.${key}`)} onclick={() => (value = key)}>
        <Avatar avatar={key} {name} size={40} decorative />
      </button>
    {/each}
    {#if photo}
      <button type="button" role="radio" aria-checked={value === photoAvatar} aria-label={t('avatar.photo')} onclick={() => (value = photoAvatar)}>
        <Avatar avatar={photoAvatar} {name} {photo} size={40} decorative />
      </button>
    {/if}
  </div>
  <div class="photo-actions">
    <button class="btn" type="button" bind:this={chooseButton} onclick={() => fileInput?.click()}>{t(photo ? 'photo.change' : 'photo.choose')}</button>
    {#if photo}
      <button class="btn ghost" type="button" onclick={removePhoto}>{t('photo.remove')}</button>
    {/if}
    <small class="muted">{t('photo.hint')}</small>
  </div>
  <input class="file" type="file" accept={photoTypes.join(',')} tabindex="-1" aria-hidden="true" bind:this={fileInput} onchange={onFile} />
  {#if error}<p class="error" role="alert">{error}</p>{/if}
</div>

{#if cropping}
  <PhotoCrop image={cropping} onsave={useCropped} oncancel={closeCrop} />
{/if}

<style>
  .avatars {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }

  .avatars button {
    padding: 3px;
    border: 2px solid transparent;
    border-radius: 50%;
    background: transparent;
    cursor: pointer;
    display: inline-flex;
  }

  .avatars button[aria-checked='true'] {
    border-color: var(--accent);
  }

  .avatars button:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }

  .photo-actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }

  .photo-actions .btn {
    height: 32px;
    padding: 0 12px;
    font-size: 13px;
  }

  .photo-actions small {
    font-size: 12px;
  }

  .file {
    display: none;
  }

  .error {
    margin: 0;
  }
</style>
