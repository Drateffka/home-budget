<script lang="ts">
  import { page } from '$app/state';
  import { t } from '$lib/i18n/index.svelte';
  import { openQuickAdd } from '$lib/app.svelte';
  import Icon from './Icon.svelte';
  import Logo from './Logo.svelte';
  import { version } from '../../../package.json';

  const items = [
    { href: '/', key: 'nav.dashboard', icon: 'dashboard' },
    { href: '/month', key: 'nav.month', icon: 'month' },
    { href: '/budget', key: 'nav.budget', icon: 'budget' },
    { href: '/accounts', key: 'nav.accounts', icon: 'accounts' },
    { href: '/import', key: 'nav.import', icon: 'import' },
  ];

  function active(href: string) {
    return href === '/' ? page.url.pathname === '/' : page.url.pathname.startsWith(href);
  }
</script>

<nav aria-label={t('nav.main')}>
  <div class="brand">
    <Logo size={36} />
    <span class="name">
      {t('app.name')}
      <small>{t('app.version', { version })}</small>
    </span>
  </div>

  <button class="btn primary add" type="button" onclick={() => openQuickAdd()}>
    <Icon name="plus" size={18} stroke={2} />
    {t('nav.add')}
    <kbd>N</kbd>
  </button>

  <div class="items">
    {#each items as item (item.href)}
      <a href={item.href} class:active={active(item.href)} aria-current={active(item.href) ? 'page' : undefined}>
        <Icon name={item.icon} />
        {t(item.key)}
      </a>
    {/each}
  </div>

  <div class="spacer"></div>

  <a href="/settings" class:active={active('/settings')} aria-current={active('/settings') ? 'page' : undefined}>
    <Icon name="settings" />
    {t('nav.settings')}
  </a>
</nav>

<style>
  nav {
    width: 232px;
    flex: none;
    min-height: 100vh;
    padding: 20px 16px;
    background: var(--side);
    border-right: 1px solid var(--line);
    display: flex;
    flex-direction: column;
    gap: 20px;
    position: sticky;
    top: 0;
    height: 100vh;
  }

  .brand {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 0 6px;
    font-weight: 800;
    font-size: 16px;
    letter-spacing: -0.01em;
  }

  .name {
    display: flex;
    flex-direction: column;
    gap: 1px;
  }

  .name small {
    font-size: 11px;
    font-weight: 500;
    color: var(--muted);
    letter-spacing: 0;
  }

  .add {
    height: 44px;
    justify-content: center;
  }

  kbd {
    font: inherit;
    font-size: 12px;
    opacity: 0.75;
    font-weight: 500;
  }

  .items {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .spacer {
    flex: 1;
  }

  a {
    height: 44px;
    padding: 0 12px;
    border-radius: var(--radius-s);
    color: var(--ink);
    text-decoration: none;
    display: flex;
    align-items: center;
    gap: 12px;
    font-weight: 500;
  }

  a:hover {
    background: var(--surface);
  }

  a.active {
    background: var(--side-active);
    color: var(--accent-ink);
    font-weight: 700;
  }
</style>
