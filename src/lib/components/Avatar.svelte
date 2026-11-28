<script lang="ts">
  import { photoAvatar, type Avatar } from '$lib/api';
  import Logo from './Logo.svelte';

  let {
    avatar,
    name,
    photo = null,
    size = 36,
    label = '',
    decorative = false,
  }: { avatar: Avatar | string; name: string; photo?: string | null; size?: number; label?: string; decorative?: boolean } = $props();

  const badges: Record<string, string> = {
    'odi-sage': '#2F6B4F',
    'odi-blue': '#3A6A9A',
    'odi-plum': '#74466F',
    'odi-terracotta': '#B4572B',
    'odi-graphite': '#474D49',
    'odi-mustard': '#B08A1E',
  };

  const initials = $derived(
    name
      .trim()
      .split(/\s+/)
      .filter(Boolean)
      .slice(0, 2)
      .map((part) => part[0]?.toUpperCase() ?? '')
      .join('') || '?',
  );
</script>

<span class="avatar" aria-hidden={decorative ? 'true' : undefined}>
  {#if avatar === photoAvatar && photo}
    <img class="photo" src={photo} alt={decorative ? '' : label || name} width={size} height={size} />
  {:else if badges[avatar]}
    <Logo {size} badge={badges[avatar]} label={label || name} />
  {:else}
    <span class="initials" role="img" aria-label={label || name} style:width="{size}px" style:height="{size}px" style:font-size="{Math.round(size * 0.38)}px">{initials}</span>
  {/if}
</span>

<style>
  .avatar {
    display: inline-flex;
    flex: none;
  }

  .photo {
    flex: none;
    border-radius: 50%;
    object-fit: cover;
    background: var(--accent-soft);
  }

  .initials {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex: none;
    border-radius: 50%;
    background: var(--accent-soft);
    color: var(--accent-ink);
    font-weight: 800;
    letter-spacing: 0.02em;
  }
</style>
