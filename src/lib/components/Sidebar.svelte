<script lang="ts">
  import { tick } from 'svelte';
  import { page } from '$app/state';
  import { api } from '$lib/api';
  import { today } from '$lib/format';
  import { t } from '$lib/i18n/index.svelte';
  import { app, billsBadge, helpHasNews, openHelp, openQuickAdd, switchProfile } from '$lib/app.svelte';
  import { importSession } from '$lib/importSession.svelte';
  import { syncVehicleAlerts, vehicleAlerts } from '$lib/reminders.svelte';
  import Avatar from './Avatar.svelte';
  import Icon from './Icon.svelte';
  import Logo from './Logo.svelte';
  import { version } from '../../../package.json';

  const properties = $derived(app.settings.module_properties === '1');
  const vehicles = $derived(app.settings.module_vehicles === '1');
  const budget = $derived(app.settings.module_budget === '1');
  const investments = $derived(app.settings.module_investments === '1');
  const trips = $derived(app.settings.module_trips === '1');

  $effect(() => {
    void app.version;
    const month = app.month;
    if (!properties || !app.profile) return;
    let current = true;
    api.billsBadge(month, today()).then(
      (counts) => {
        if (!current) return;
        billsBadge.schedules = counts.schedules;
        billsBadge.attention = counts.attention;
        billsBadge.property_costs = counts.property_costs;
      },
      () => {
        if (!current) return;
        billsBadge.schedules = 0;
        billsBadge.attention = 0;
        billsBadge.property_costs = false;
      },
    );
    return () => {
      current = false;
    };
  });

  $effect(() => {
    void app.version;
    if (!app.profile) return;
    if (!vehicles) {
      vehicleAlerts.unseen = 0;
      vehicleAlerts.reminders = [];
      return;
    }
    syncVehicleAlerts(page.url.pathname === '/vehicles' || page.url.pathname.startsWith('/vehicles/'));
  });

  const items = $derived([
    { href: '/', key: 'nav.dashboard', icon: 'dashboard' },
    { href: '/month', key: 'nav.month', icon: 'month' },
    ...(budget ? [{ href: '/budget', key: 'nav.budget', icon: 'budget' }] : []),
    { href: '/accounts', key: 'nav.accounts', icon: 'accounts' },
    ...(properties ? [{ href: '/properties', key: 'nav.properties', icon: 'property' }] : []),
    ...(vehicles ? [{ href: '/vehicles', key: 'nav.vehicles', icon: 'vehicle' }] : []),
    ...(investments ? [{ href: '/investments', key: 'nav.investments', icon: 'investment' }] : []),
    ...(trips ? [{ href: '/trips', key: 'nav.trips', icon: 'suitcase' }] : []),
  ]);

  let itemList: HTMLDivElement | undefined = $state();

  $effect(() => {
    void page.url.pathname;
    void items.length;
    tick().then(() => itemList?.querySelector('a.active')?.scrollIntoView({ block: 'nearest' }));
  });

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

  {#if app.profile}
    <div class="profile">
      <Avatar avatar={app.profile.avatar} name={app.profile.name} photo={app.photos[app.profile.id]} size={32} decorative />
      <span class="who">
        <strong>{app.profile.name}</strong>
        <button class="switch" type="button" onclick={switchProfile}>{t('profile.switch')}</button>
      </span>
    </div>
  {/if}

  <button class="btn primary add" type="button" onclick={() => openQuickAdd()}>
    <Icon name="plus" size={18} stroke={2} />
    {t('nav.add')}
    <kbd>N</kbd>
  </button>

  <div class="items" bind:this={itemList}>
    {#each items as item (item.href)}
      <a href={item.href} class:active={active(item.href)} aria-current={active(item.href) ? 'page' : undefined}>
        <Icon name={item.icon} />
        {t(item.key)}
        {#if item.href === '/properties' && billsBadge.schedules > 0 && billsBadge.attention > 0}
          <span class="badge" aria-hidden="true">{billsBadge.attention}</span>
          <span class="visually-hidden">({t(billsBadge.attention === 1 ? 'nav.bills_attention_one' : 'nav.bills_attention', { count: billsBadge.attention })})</span>
        {/if}
        {#if item.href === '/vehicles' && vehicleAlerts.unseen > 0}
          <span class="badge" aria-hidden="true">{vehicleAlerts.unseen}</span>
          <span class="visually-hidden">({t(vehicleAlerts.unseen === 1 ? 'nav.vehicles_unseen_one' : 'nav.vehicles_unseen', { count: vehicleAlerts.unseen })})</span>
        {/if}
        {#if item.href === '/month' && importSession.review}
          <span class="session" aria-hidden="true"></span>
          <span class="visually-hidden">({t('nav.import_open')})</span>
        {/if}
      </a>
    {/each}
  </div>

  <div class="spacer"></div>

  <div class="bottom">
    <a href="/settings" class:active={active('/settings')} aria-current={active('/settings') ? 'page' : undefined}>
      <Icon name="settings" />
      {t('nav.settings')}
    </a>
    <button
      class="btn icon ghost help"
      type="button"
      aria-label={t('help.open')}
      aria-describedby={helpHasNews() ? 'help-news' : undefined}
      onclick={openHelp}>
      <Icon name="help" />
      {#if helpHasNews()}<span class="dot" aria-hidden="true"></span>{/if}
    </button>
    {#if helpHasNews()}<span id="help-news" hidden>{t('help.has_news')}</span>{/if}
  </div>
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

  nav > * {
    flex: none;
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

  .profile {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px;
    border-radius: var(--radius-s);
    background: var(--surface);
    border: 1px solid var(--line);
    margin-top: -6px;
  }

  .who {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 2px;
    min-width: 0;
  }

  .who strong {
    font-size: 14px;
    max-width: 140px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .switch {
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--accent-ink);
    font: inherit;
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
    text-decoration: underline;
    text-underline-offset: 2px;
  }

  .switch:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
    border-radius: 4px;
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

  nav > .items {
    flex: 0 1 auto;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .items a {
    flex: none;
  }

  .items a:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: -2px;
  }

  nav > .spacer {
    flex: 1;
  }

  .bottom {
    display: flex;
    align-items: center;
    gap: 4px;
  }

  .bottom a {
    flex: 1;
  }

  .help {
    position: relative;
    height: 44px;
    width: 44px;
    flex: none;
    color: var(--ink);
  }

  .help:hover {
    background: var(--surface);
  }

  .dot {
    position: absolute;
    top: 9px;
    right: 9px;
    width: 9px;
    height: 9px;
    border-radius: 50%;
    background: var(--expense);
    border: 2px solid var(--side);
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

  .badge {
    margin-left: auto;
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

  .session {
    margin-left: auto;
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--accent);
  }

  .visually-hidden {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip: rect(0 0 0 0);
    white-space: nowrap;
  }

  a.active {
    background: var(--side-active);
    color: var(--accent-ink);
    font-weight: 700;
  }
</style>
