<script lang="ts">
  import { tick } from 'svelte';
  import { api, type Asset, type AssetInput, type AssetKind, type AssetRole, type Currency } from '$lib/api';
  import { app, refresh } from '$lib/app.svelte';
  import { amountInput, dateLabel, money, parseAmount } from '$lib/format';
  import { errorText, intlLocale, t } from '$lib/i18n/index.svelte';
  import { amountMask } from '$lib/mask';
  import Icon from '$lib/components/Icon.svelte';
  import Toasts from '$lib/components/Toasts.svelte';
  import { toast } from '$lib/toast.svelte';

  const kinds: AssetKind[] = ['real_estate', 'other'];
  const roles: AssetRole[] = ['rental', 'own_use'];

  let assets = $state<Asset[]>([]);
  let currencies = $state<Currency[]>([]);
  let loaded = $state(false);
  let showArchived = $state(false);
  let editor = $state<{ id: number | null; form: AssetInput; priceText: string; dateText: string } | null>(null);
  let error = $state('');
  let nameInput: HTMLInputElement | undefined = $state();
  let opener: HTMLElement | null = null;

  const enabled = $derived(app.settings.module_properties === '1');

  $effect(() => {
    void app.version;
    if (!enabled) return;
    Promise.all([api.listAssets(true), api.listCurrencies()]).then(([a, c]) => {
      assets = a;
      currencies = c;
      loaded = true;
    });
  });

  const byName = (a: Asset, b: Asset) => a.name.localeCompare(b.name, intlLocale());
  const properties = $derived(assets.filter((a) => kinds.includes(a.kind) && a.role !== 'vehicle').sort(byName));
  const active = $derived(properties.filter((a) => !a.archived));
  const archived = $derived(properties.filter((a) => a.archived));
  const groups = $derived([
    ...roles.map((role) => ({ key: role, items: active.filter((a) => a.role === role) })),
    ...(showArchived ? [{ key: 'archived', items: archived }] : []),
  ].filter((g) => g.items.length > 0));

  function price(asset: Asset) {
    if (asset.purchase_price === null) return '–';
    return money(asset.purchase_price, asset.currency, asset.purchase_price % 100 === 0 ? 0 : 2);
  }

  async function openEditor(asset: Asset | null) {
    opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    error = '';
    editor = asset
      ? {
          id: asset.id,
          form: {
            kind: asset.kind,
            role: asset.role,
            name: asset.name,
            purchase_date: asset.purchase_date,
            purchase_price: asset.purchase_price,
            currency: asset.currency,
            notes: asset.notes,
          },
          priceText: amountInput(asset.purchase_price),
          dateText: asset.purchase_date ?? '',
        }
      : {
          id: null,
          form: { kind: 'real_estate', role: 'rental', name: '', purchase_date: null, purchase_price: null, currency: app.baseCurrency, notes: '' },
          priceText: '',
          dateText: '',
        };
    await tick();
    nameInput?.focus();
  }

  function closeEditor() {
    editor = null;
    opener?.focus();
    opener = null;
  }

  async function save() {
    if (!editor) return;
    const priceText = editor.priceText.trim();
    const purchasePrice = parseAmount(priceText);
    if (priceText !== '' && purchasePrice === null) {
      error = t('error.invalid_purchase_price');
      return;
    }
    const form: AssetInput = { ...editor.form, purchase_price: purchasePrice, purchase_date: editor.dateText || null };
    try {
      if (editor.id === null) await api.createAsset(form);
      else await api.updateAsset(editor.id, form);
      closeEditor();
      toast.success(t('properties.saved'));
      refresh();
    } catch (e) {
      error = errorText(e);
    }
  }

  async function setArchived(asset: Asset, archive: boolean) {
    if (archive && !confirm(t('properties.archive_confirm', { name: asset.name }))) return;
    try {
      await api.setAssetArchived(asset.id, archive);
      toast.success(t(archive ? 'properties.archived_done' : 'properties.restored_done', { name: asset.name }));
      refresh();
    } catch (e) {
      toast.error(errorText(e));
    }
  }

  function onKeydown(event: KeyboardEvent) {
    if (editor && event.key === 'Escape') {
      event.preventDefault();
      closeEditor();
    }
  }
</script>

<svelte:window onkeydown={onKeydown} />

<div class="page">
  <div class="page-head">
    <h1>{t('properties.title')}</h1>
    {#if enabled}
      <div class="tools">
        {#if archived.length > 0}
          <button class="btn" type="button" aria-pressed={showArchived} onclick={() => (showArchived = !showArchived)}>
            {showArchived ? t('properties.hide_archived') : t('properties.show_archived', { count: archived.length })}
          </button>
        {/if}
        <button class="btn primary" type="button" onclick={() => openEditor(null)}><Icon name="plus" size={18} stroke={2} />{t('properties.new')}</button>
      </div>
    {/if}
  </div>

  {#if !enabled}
    <div class="card notice">
      <p>{t('properties.module_off')}</p>
      <a class="btn" href="/settings">{t('properties.open_settings')}</a>
    </div>
  {:else if loaded}
    {#if active.length === 0}
      <section class="card empty-state" aria-labelledby="properties-empty-title">
        <span class="empty-icon"><Icon name="property" size={30} /></span>
        <h2 id="properties-empty-title">{t('properties.empty_title')}</h2>
        <p class="muted">{t('properties.empty_text')}</p>
        <button class="btn primary" type="button" onclick={() => openEditor(null)}>{t('properties.new')}</button>
      </section>
    {/if}

    {#each groups as group (group.key)}
      <section class="group" aria-labelledby="properties-group-{group.key}">
        <h2 class="muted" id="properties-group-{group.key}">{t(`properties.group.${group.key}`)}</h2>
        <div class="card table-card">
          <table>
            <thead>
              <tr>
                <th scope="col">{t('properties.name')}</th>
                <th scope="col">{t('properties.purchase_date')}</th>
                <th scope="col" class="num-col">{t('properties.purchase_price')}</th>
                <th scope="col" class="actions-col"><span class="visually-hidden">{t('properties.actions')}</span></th>
              </tr>
            </thead>
            <tbody>
              {#each group.items as asset (asset.id)}
                <tr class:archived={asset.archived}>
                  <th scope="row" class="name-cell">
                    <div class="name-stack">
                      <span class="name">{asset.name}</span>
                      <span class="sub muted" title={asset.notes || undefined}>
                        {t(`properties.kind.${asset.kind}`)}{group.key === 'archived' ? ` · ${t(`properties.role.${asset.role}`)}` : ''}{asset.notes ? ` · ${asset.notes}` : ''}
                      </span>
                    </div>
                  </th>
                  <td class="num">{asset.purchase_date ? dateLabel(asset.purchase_date) : '–'}</td>
                  <td class="num num-col">{price(asset)}</td>
                  <td class="actions-col">
                    <div class="actions">
                      <button class="btn ghost small-btn" type="button" aria-label={t('properties.edit_named', { name: asset.name })} onclick={() => openEditor(asset)}><Icon name="edit" size={16} />{t('common.edit')}</button>
                      {#if asset.archived}
                        <button class="btn ghost small-btn" type="button" aria-label={t('properties.restore_named', { name: asset.name })} onclick={() => setArchived(asset, false)}><Icon name="refresh" size={16} />{t('common.restore')}</button>
                      {:else}
                        <button class="btn ghost small-btn" type="button" aria-label={t('properties.archive_named', { name: asset.name })} onclick={() => setArchived(asset, true)}><Icon name="archive" size={16} />{t('common.archive')}</button>
                      {/if}
                    </div>
                  </td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
      </section>
    {/each}
  {/if}
</div>

{#if editor}
  <div class="scrim" role="presentation" onclick={(e) => e.target === e.currentTarget && closeEditor()}>
    <Toasts docked />
    <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="property-dialog-title">
      <form onsubmit={(e) => { e.preventDefault(); save(); }}>
        <h2 id="property-dialog-title">{editor.id === null ? t('properties.new') : t('properties.edit')}</h2>
        <label class="field">{t('properties.name')}<input class="input" bind:this={nameInput} bind:value={editor.form.name} required maxlength="80" /></label>
        <div class="two">
          <label class="field">{t('properties.kind')}
            <select class="input" bind:value={editor.form.kind}>
              {#each kinds as kind (kind)}<option value={kind}>{t(`properties.kind.${kind}`)}</option>{/each}
            </select>
          </label>
          <label class="field">{t('properties.role')}
            <select class="input" bind:value={editor.form.role} aria-describedby="property-role-hint">
              {#each roles as role (role)}<option value={role}>{t(`properties.role.${role}`)}</option>{/each}
            </select>
          </label>
        </div>
        <p class="hint muted" id="property-role-hint">{t('properties.role_hint')}</p>
        <div class="three">
          <label class="field">{t('properties.purchase_date')}<input class="input" type="date" bind:value={editor.dateText} /></label>
          <label class="field">{t('properties.purchase_price')}<input class="input num" bind:value={editor.priceText} use:amountMask inputmode="decimal" /></label>
          <label class="field">{t('properties.currency')}
            <select class="input" bind:value={editor.form.currency}>
              {#each currencies as currency (currency.code)}<option value={currency.code}>{currency.code}</option>{/each}
            </select>
          </label>
        </div>
        <label class="field">{t('properties.notes')}<textarea class="input notes" bind:value={editor.form.notes} rows="3"></textarea></label>
        {#if error}<p class="error" role="alert">{error}</p>{/if}
        <div class="dialog-actions">
          <button class="btn" type="button" onclick={closeEditor}>{t('common.cancel')}</button>
          <button class="btn primary" type="submit">{t('common.save')}</button>
        </div>
      </form>
    </div>
  </div>
{/if}

<style>
  .tools {
    display: flex;
    gap: 12px;
    flex-wrap: wrap;
  }

  .notice {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    flex-wrap: wrap;
  }

  .notice p {
    margin: 0;
  }

  .notice a {
    text-decoration: none;
  }

  .empty-state {
    padding: 56px 32px;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 14px;
    text-align: center;
  }

  .empty-state h2 {
    font-size: 20px;
  }

  .empty-state p {
    margin: 0;
    max-width: 520px;
    font-size: 14px;
    line-height: 1.6;
  }

  .empty-icon {
    width: 64px;
    height: 64px;
    border-radius: 50%;
    background: var(--accent-soft);
    color: var(--accent-ink);
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .group {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .group h2 {
    font-size: 15px;
  }

  .table-card {
    padding: 0;
    overflow-x: auto;
  }

  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 14px;
  }

  thead th {
    padding: 12px 12px;
    text-align: left;
    font-size: 12px;
    font-weight: 600;
    color: var(--muted);
  }

  thead th:first-child,
  .name-cell {
    padding-left: 18px;
  }

  tbody tr {
    border-top: 1px solid var(--line);
  }

  tbody td,
  tbody th {
    padding: 10px 12px;
    vertical-align: middle;
  }

  tr.archived .name,
  tr.archived td.num {
    opacity: 0.7;
  }

  .name-cell {
    text-align: left;
    font-weight: 400;
  }

  .name-stack {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .name {
    font-weight: 600;
    overflow-wrap: anywhere;
  }

  .sub {
    font-size: 12px;
    font-weight: 500;
    overflow-wrap: anywhere;
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    overflow: hidden;
  }

  .num {
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }

  .num-col {
    text-align: right;
  }

  .actions-col {
    width: 1%;
    padding-right: 12px;
  }

  .actions {
    display: flex;
    gap: 4px;
    justify-content: flex-end;
    white-space: nowrap;
  }

  .small-btn {
    height: 34px;
    font-size: 12px;
    padding: 0 12px;
  }

  .visually-hidden {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip: rect(0 0 0 0);
    white-space: nowrap;
  }

  .scrim {
    position: fixed;
    inset: 0;
    background: var(--scrim);
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
    z-index: 50;
    padding: 24px;
  }

  .dialog {
    width: 560px;
    max-width: 100%;
    min-height: 0;
    overflow-y: auto;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--radius);
    padding: 24px;
  }

  form {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .dialog h2 {
    font-size: 20px;
  }

  .two {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 12px;
  }

  .three {
    display: grid;
    grid-template-columns: minmax(0, 1.2fr) minmax(0, 1.2fr) minmax(0, 0.8fr);
    gap: 12px;
  }

  .hint {
    margin: -6px 0 0;
    font-size: 12px;
    line-height: 1.5;
  }

  .notes {
    height: auto;
    padding: 10px 12px;
    font: inherit;
    font-size: 14px;
    resize: vertical;
  }

  .dialog-actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
</style>
