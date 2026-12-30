<script lang="ts">
  import { page } from '$app/state';
  import { billsBadge } from '$lib/app.svelte';
  import { t } from '$lib/i18n/index.svelte';

  const tabs = [
    { href: '/properties', key: 'properties.tab_list' },
    { href: '/properties/bills', key: 'properties.tab_bills' },
  ];
</script>

{#if billsBadge.schedules > 0 || billsBadge.property_costs}
  <div class="segmented tabs" role="group" aria-label={t('properties.tabs')}>
    {#each tabs as tab (tab.href)}
      <a href={tab.href} aria-current={page.url.pathname === tab.href ? 'page' : undefined}>
        {t(tab.key)}
        {#if tab.href === '/properties/bills' && billsBadge.attention > 0}
          <span class="badge" aria-hidden="true">{billsBadge.attention}</span>
          <span class="visually-hidden">({t(billsBadge.attention === 1 ? 'nav.bills_attention_one' : 'nav.bills_attention', { count: billsBadge.attention })})</span>
        {/if}
      </a>
    {/each}
  </div>
{/if}

<style>
  .tabs {
    align-self: flex-start;
    min-width: 260px;
  }

  .tabs a {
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
    gap: 8px;
  }

  .tabs a:hover {
    color: var(--ink);
  }

  .tabs a:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }

  .tabs a[aria-current='page'] {
    background: var(--surface);
    color: var(--ink);
    font-weight: 600;
  }

  .badge {
    min-width: 22px;
    height: 22px;
    padding: 0 7px;
    border-radius: 999px;
    background: var(--bad-bg);
    color: var(--bad-fg);
    font-size: 12px;
    font-weight: 700;
    display: inline-flex;
    align-items: center;
    justify-content: center;
  }

  .visually-hidden {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip: rect(0 0 0 0);
    white-space: nowrap;
  }
</style>
