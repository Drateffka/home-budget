<script lang="ts">
  import type { Snippet } from 'svelte';
  import { page } from '$app/state';
  import { t } from '$lib/i18n/index.svelte';

  let { children }: { children: Snippet } = $props();

  const sections = [
    { href: '/settings', key: 'settings.section.app' },
    { href: '/settings/finance', key: 'settings.section.finance' },
  ];
</script>

<div class="page">
  <div class="page-head">
    <h1>{t('settings.title')}</h1>
    <div class="segmented sections" role="group" aria-label={t('settings.sections')}>
      {#each sections as section (section.href)}
        <a href={section.href} aria-current={page.url.pathname === section.href ? 'page' : undefined}>{t(section.key)}</a>
      {/each}
    </div>
  </div>

  {@render children()}
</div>

<style>
  .sections {
    min-width: 260px;
  }

  .sections a {
    flex: 1;
    height: 34px;
    padding: 0 14px;
    border-radius: var(--radius-s);
    color: var(--muted);
    font-weight: 500;
    text-decoration: none;
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .sections a:hover {
    color: var(--ink);
  }

  .sections a:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }

  .sections a[aria-current='page'] {
    background: var(--surface);
    color: var(--ink);
    font-weight: 600;
  }
</style>
