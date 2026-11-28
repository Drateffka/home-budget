<script lang="ts">
  import { avatars, type Avatar as AvatarKey } from '$lib/api';
  import { t } from '$lib/i18n/index.svelte';
  import Avatar from './Avatar.svelte';

  let { value = $bindable(), name }: { value: AvatarKey; name: string } = $props();
  const uid = $props.id();
</script>

<div class="field">
  <span id="{uid}-avatar">{t('profile.avatar')}</span>
  <div class="avatars" role="radiogroup" aria-labelledby="{uid}-avatar">
    {#each avatars as key (key)}
      <button type="button" role="radio" aria-checked={value === key} aria-label={t(`avatar.${key}`)} onclick={() => (value = key)}>
        <Avatar avatar={key} {name} size={40} decorative />
      </button>
    {/each}
  </div>
</div>

<style>
  .avatars {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }

  button {
    padding: 3px;
    border: 2px solid transparent;
    border-radius: 50%;
    background: transparent;
    cursor: pointer;
    display: inline-flex;
  }

  button[aria-checked='true'] {
    border-color: var(--accent);
  }

  button:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
</style>
