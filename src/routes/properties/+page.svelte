<script lang="ts">
  import { tick } from 'svelte';
  import { api, type Account, type Asset, type AssetInput, type AssetKind, type AssetRole, type Currency, type Disposal, type PropertyMonth, type PropertyMonthRow, type Valuation } from '$lib/api';
  import { app, refresh, toastDeleted } from '$lib/app.svelte';
  import { amountInput, dateLabel, money, moneyShort, monthLabel, parseAmount, signedMoney, today } from '$lib/format';
  import { errorText, intlLocale, t } from '$lib/i18n/index.svelte';
  import { amountMask } from '$lib/mask';
  import Icon from '$lib/components/Icon.svelte';
  import Toasts from '$lib/components/Toasts.svelte';
  import { toast } from '$lib/toast.svelte';
  import { ask } from '$lib/confirm.svelte';

  const kinds: AssetKind[] = ['real_estate', 'other'];
  const roles: AssetRole[] = ['rental', 'own_use'];

  let assets = $state<Asset[]>([]);
  let currencies = $state<Currency[]>([]);
  let loaded = $state(false);
  let figures = $state<PropertyMonth | null>(null);
  let accounts = $state<Account[]>([]);
  let disposer = $state<{ asset: Asset; disposal: Disposal; dateText: string; priceText: string; accountId: number | null; note: string } | null>(null);
  let disposerError = $state('');
  let disposerDateInput: HTMLInputElement | undefined = $state();
  let editor = $state<{ id: number | null; form: AssetInput; priceText: string; dateText: string } | null>(null);
  let error = $state('');
  let nameInput: HTMLInputElement | undefined = $state();
  let opener: HTMLElement | null = null;
  let history = $state<{ asset: Asset; items: Valuation[]; editing: string | null; dateText: string; valueText: string } | null>(null);
  let historyError = $state('');
  let valuationDateInput: HTMLInputElement | undefined = $state();
  let valuationValueInput: HTMLInputElement | undefined = $state();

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

  $effect(() => {
    void app.version;
    const month = app.month;
    if (!enabled) return;
    api.propertyMonth(month).then((result) => {
      if (result.month === app.month) figures = result;
    });
  });

  $effect(() => {
    void app.version;
    const id = history?.asset.id;
    if (id === undefined) return;
    api.listAssetValuations(id).then((items) => {
      if (history?.asset.id === id) history.items = items;
    });
  });

  const byName = (a: Asset, b: Asset) => a.name.localeCompare(b.name, intlLocale());
  const properties = $derived(assets.filter((a) => kinds.includes(a.kind) && a.role !== 'vehicle').sort(byName));
  const active = $derived(properties.filter((a) => !a.archived));
  const disposed = $derived(properties.filter((a) => a.archived));
  const groups = $derived([
    ...roles.map((role) => ({ key: role, items: active.filter((a) => a.role === role) })),
    { key: 'disposed', items: disposed },
  ].filter((g) => g.items.length > 0));
  const saleAccounts = $derived(accounts.filter((a) => !a.archived && a.type !== 'loan'));
  const saleCurrency = $derived(saleAccounts.find((a) => a.id === disposer?.accountId)?.currency ?? app.baseCurrency);

  const monthRows = $derived(new Map((figures?.rows ?? []).map((row) => [row.asset_id, row])));
  const monthName = $derived(monthLabel(app.month));
  const shownRows = $derived(figures?.month === app.month ? figures.rows : []);
  const hasRental = $derived(shownRows.some((r) => r.role === 'rental'));
  const hasOwnUse = $derived(shownRows.some((r) => r.role === 'own_use'));

  function monthRow(asset: Asset): PropertyMonthRow | null {
    return figures?.month === app.month ? (monthRows.get(asset.id) ?? null) : null;
  }

  function breakableCurrency(text: string) {
    return text.replace(/\u00a0(?=[^\d\u00a0]+$)/, ' ').replace(/^([−+]?[^\d\s]+)\u00a0/, '$1 ');
  }

  const breakFrom = 100_000_000;

  function base(minor: number) {
    const text = moneyShort(minor, app.baseCurrency);
    return Math.abs(minor) >= breakFrom ? breakableCurrency(text) : text;
  }

  function signedBase(minor: number) {
    const text = signedMoney(minor, app.baseCurrency);
    return Math.abs(minor) >= breakFrom ? breakableCurrency(text) : text;
  }

  function purchase(asset: Asset) {
    const parts = [asset.purchase_date ? dateLabel(asset.purchase_date) : null, asset.purchase_price === null ? null : price(asset)];
    const details = parts.filter((part) => part !== null).join(' · ');
    return details ? t('properties.purchased', { details }) : '';
  }

  function amount(minor: number, currency: string) {
    return money(minor, currency, minor % 100 === 0 ? 0 : 2);
  }

  function price(asset: Asset) {
    return asset.purchase_price === null ? '–' : amount(asset.purchase_price, asset.currency);
  }

  function valuationAmount(valuation: Valuation, currency: string) {
    if (valuation.source === 'manual') return amount(valuation.value, currency);
    return signedMoney(valuation.value, currency, valuation.value % 100 === 0 ? 0 : 2);
  }

  async function openHistory(asset: Asset) {
    opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    historyError = '';
    const items = await api.listAssetValuations(asset.id);
    const prefill = items.length === 0 && asset.purchase_price !== null;
    history = {
      asset,
      items,
      editing: null,
      dateText: prefill ? (asset.purchase_date ?? today()) : today(),
      valueText: prefill ? amountInput(asset.purchase_price) : '',
    };
    await tick();
    valuationDateInput?.focus();
  }

  function closeHistory() {
    history = null;
    opener?.focus();
    opener = null;
  }

  async function startNewValuation() {
    if (!history) return;
    history.editing = null;
    history.dateText = today();
    history.valueText = '';
    historyError = '';
    await tick();
    valuationDateInput?.focus();
  }

  async function editValuation(valuation: Valuation) {
    if (!history) return;
    history.editing = valuation.date;
    history.dateText = valuation.date;
    history.valueText = amountInput(valuation.value);
    historyError = '';
    await tick();
    valuationValueInput?.focus();
  }

  async function saveValuation() {
    if (!history) return;
    const value = parseAmount(history.valueText.trim());
    if (value === null || value < 0) {
      historyError = t('error.invalid_valuation_value');
      return;
    }
    if (!history.dateText) {
      historyError = t('error.invalid_date');
      return;
    }
    try {
      await api.saveAssetValuation(history.asset.id, history.editing, history.dateText, value, today());
      toast.success(t('properties.valuations.saved'));
      refresh();
      await startNewValuation();
    } catch (e) {
      historyError = errorText(e);
    }
  }

  async function deleteValuation(valuation: Valuation) {
    if (!history) return;
    try {
      const token = await api.deleteAssetValuation(history.asset.id, valuation.date);
      toastDeleted(t('properties.valuations.deleted', { date: dateLabel(valuation.date) }), token);
      refresh();
      if (history.editing === valuation.date) await startNewValuation();
      else valuationDateInput?.focus();
    } catch (e) {
      toast.error(errorText(e));
    }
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

  function disposalStatus(asset: Asset) {
    const date = asset.disposed_on ? dateLabel(asset.disposed_on) : '';
    if (asset.disposal === 'sold') {
      return t('properties.status.sold', { date, price: amount(asset.sale_price ?? 0, asset.sale_currency ?? app.baseCurrency) });
    }
    return t('properties.status.handed_over', { date });
  }

  async function openDisposer(asset: Asset, disposal: Disposal) {
    opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    disposerError = '';
    if (disposal === 'sold') {
      try {
        accounts = await api.listAccounts(app.month);
      } catch (e) {
        toast.error(errorText(e));
        return;
      }
    }
    const usable = accounts.filter((a) => !a.archived && a.type !== 'loan');
    disposer = { asset, disposal, dateText: today(), priceText: '', accountId: usable[0]?.id ?? null, note: '' };
    await tick();
    disposerDateInput?.focus();
  }

  function closeDisposer() {
    disposer = null;
    opener?.focus();
    opener = null;
  }

  async function dispose() {
    if (!disposer) return;
    const sold = disposer.disposal === 'sold';
    if (!disposer.dateText) {
      disposerError = t('error.invalid_date');
      return;
    }
    const price = sold ? parseAmount(disposer.priceText.trim()) : null;
    if (sold && (price === null || price < 0)) {
      disposerError = t('error.invalid_sale_price');
      return;
    }
    if (sold && disposer.accountId === null) {
      disposerError = t('error.account_required');
      return;
    }
    const { asset } = disposer;
    try {
      await api.disposeProperty(
        asset.id,
        { disposal: disposer.disposal, date: disposer.dateText, price, account_id: sold ? disposer.accountId : null, note: disposer.note },
        today(),
      );
      disposer = null;
      opener = null;
      toast.success(t(sold ? 'properties.sold_done' : 'properties.handed_over_done', { name: asset.name }));
      refresh();
    } catch (e) {
      disposerError = errorText(e);
    }
  }

  async function undoDisposal(asset: Asset) {
    const sold = asset.disposal === 'sold';
    const confirmed = await ask({
      title: t(sold ? 'confirm.undo_sale_title' : 'confirm.undo_hand_over_title'),
      message: t(sold ? 'properties.undo_sale_confirm' : 'properties.undo_hand_over_confirm', { name: asset.name }),
      confirmLabel: t('common.undo'),
      danger: sold,
    });
    if (!confirmed) return;
    try {
      await api.undoPropertyDisposal(asset.id);
      toast.success(t('properties.undo_done', { name: asset.name }));
      refresh();
    } catch (e) {
      toast.error(errorText(e));
    }
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key !== 'Escape' || app.quickAdd.open) return;
    if (editor) {
      event.preventDefault();
      closeEditor();
    } else if (disposer) {
      event.preventDefault();
      closeDisposer();
    } else if (history) {
      event.preventDefault();
      closeHistory();
    }
  }
</script>

<svelte:window onkeydown={onKeydown} />

<div class="page">
  <div class="page-head">
    <div class="title">
      <h1>{t('properties.title')}</h1>
      {#if enabled && loaded && active.length > 0}<span class="muted">{t('properties.month_subtitle', { month: monthName })}</span>{/if}
    </div>
    {#if enabled}
      <div class="tools">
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

    {#if figures && shownRows.length > 0}
      <section class="cards" aria-label={t('properties.summary')}>
        {#if hasRental}
          <div class="card stat">
            <span class="muted">{t('properties.summary.rental_income')}</span>
            <strong class="num income">{base(figures.totals.rental_income)}</strong>
            <span class="muted small">{t('properties.summary.income_hint')}</span>
          </div>
          <div class="card stat">
            <span class="muted">{t('properties.summary.rental_costs')}</span>
            <strong class="num expense">{base(figures.totals.rental_costs)}</strong>
            <span class="muted small">{t('properties.summary.costs_hint')}</span>
          </div>
          <div class="card stat">
            <span class="muted">{t('properties.summary.rental_result')}</span>
            <strong class="num" class:income={figures.totals.rental_result > 0} class:expense={figures.totals.rental_result < 0}>{signedBase(figures.totals.rental_result)}</strong>
            <span class="muted small">{t('properties.summary.result_hint')}</span>
          </div>
        {/if}
        {#if hasOwnUse}
          <div class="card stat">
            <span class="muted">{t('properties.summary.own_use_costs')}</span>
            <strong class="num expense">{base(figures.totals.own_use_costs)}</strong>
            <span class="muted small">{t('properties.summary.own_use_hint')}</span>
          </div>
        {/if}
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
                <th scope="col" class="num-col">{t('properties.value')}</th>
                {#if group.key === 'rental'}
                  <th scope="col" class="num-col">{t('properties.income')}</th>
                  <th scope="col" class="num-col">{t('properties.costs')}</th>
                  <th scope="col" class="num-col">{t('properties.result')}</th>
                {:else if group.key === 'own_use'}
                  <th scope="col" class="num-col">{t('properties.cost_of_living')}</th>
                {:else}
                  <th scope="col">{t('properties.status')}</th>
                  <th scope="col" class="num-col">{t('properties.this_month')}</th>
                {/if}
                <th scope="col" class="actions-col"><span class="visually-hidden">{t('properties.actions')}</span></th>
              </tr>
            </thead>
            <tbody>
              {#each group.items as asset (asset.id)}
                <tr class:archived={asset.archived}>
                  <th scope="row" class="name-cell">
                    <div class="name-stack">
                      <a class="name" href="/properties/{asset.id}">{asset.name}</a>
                      <span class="sub muted" title={asset.notes || undefined}>
                        {t(`properties.kind.${asset.kind}`)}{group.key === 'disposed' ? ` · ${t(`properties.role.${asset.role}`)}` : ''}{asset.notes ? ` · ${asset.notes}` : ''}
                      </span>
                      {#if purchase(asset)}<span class="sub muted purchase">{purchase(asset)}</span>{/if}
                    </div>
                  </th>
                  <td class="num-col value-cell">
                    <button class="value-btn" type="button" onclick={() => openHistory(asset)}>
                      <span class="visually-hidden">{t('properties.valuations_named', { name: asset.name })}</span>
                      {#if asset.value !== null && asset.value_date}
                        <span class="value num">{amount(asset.value, asset.currency)}</span>
                        <span class="sub muted num">{t('properties.value_as_of', { date: dateLabel(asset.value_date) })}</span>
                      {:else}
                        <span class="add-value"><Icon name="plus" size={14} stroke={2} />{t('properties.add_valuation')}</span>
                      {/if}
                    </button>
                  </td>
                  {#if group.key === 'disposed'}
                    {@const row = monthRow(asset)}
                    <td class="status-cell">
                      <span class="status">{disposalStatus(asset)}</span>
                      {#if asset.disposal_note}<span class="sub muted">{asset.disposal_note}</span>{/if}
                    </td>
                    <td class="num-col figure">
                      {#if row === null}
                        <span class="num">–</span>
                      {:else if asset.role === 'rental'}
                        <span class="num" class:income={row.result > 0} class:expense={row.result < 0}>{signedBase(row.result)}</span>
                        <span class="sub muted">{t('properties.month_result')}</span>
                      {:else}
                        <span class="num">{base(row.costs)}</span>
                        <span class="sub muted">{t('properties.month_costs')}</span>
                      {/if}
                    </td>
                  {:else}
                    {@const row = monthRow(asset)}
                    {#if group.key === 'rental'}
                      <td class="num num-col figure">{row ? base(row.income) : '–'}</td>
                    {/if}
                    <td class="num-col figure">
                      <span class="num">{row ? base(row.costs) : '–'}</span>
                      {#if row && row.capex !== 0}<span class="sub muted capex">{t('properties.capex', { amount: base(row.capex) })}</span>{/if}
                    </td>
                    {#if group.key === 'rental'}
                      <td class="num num-col figure strong" class:income={row !== null && row.result > 0} class:expense={row !== null && row.result < 0}>{row ? signedBase(row.result) : '–'}</td>
                    {/if}
                  {/if}
                  <td class="actions-col">
                    <div class="actions">
                      <button class="btn ghost small-btn" type="button" aria-label={t('properties.edit_named', { name: asset.name })} onclick={() => openEditor(asset)}><Icon name="edit" size={16} />{t('common.edit')}</button>
                      {#if asset.archived}
                        <button class="btn ghost small-btn" type="button" aria-label={t(asset.disposal === 'sold' ? 'properties.undo_sale_named' : 'properties.undo_hand_over_named', { name: asset.name })} onclick={() => undoDisposal(asset)}><Icon name="refresh" size={16} />{t('common.undo')}</button>
                      {:else}
                        <button class="btn ghost small-btn" type="button" aria-label={t('properties.sell_named', { name: asset.name })} onclick={() => openDisposer(asset, 'sold')}><Icon name="income" size={16} />{t('properties.sell')}</button>
                        <button class="btn ghost small-btn" type="button" aria-label={t('properties.hand_over_named', { name: asset.name })} onclick={() => openDisposer(asset, 'handed_over')}><Icon name="export" size={16} />{t('properties.hand_over')}</button>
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

    {#if shownRows.length > 0}<p class="note muted">{t('properties.figures_note')}</p>{/if}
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

{#if disposer}
  {@const sold = disposer.disposal === 'sold'}
  <div class="scrim" role="presentation" onclick={(e) => e.target === e.currentTarget && closeDisposer()}>
    <Toasts docked />
    <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="disposal-dialog-title" aria-describedby="disposal-dialog-hint">
      <form onsubmit={(e) => { e.preventDefault(); dispose(); }}>
        <div class="dialog-head">
          <h2 id="disposal-dialog-title">{t(sold ? 'properties.sell_title' : 'properties.hand_over_title')}</h2>
          <span class="muted">{disposer.asset.name}</span>
        </div>
        <p class="hint muted" id="disposal-dialog-hint">{t(sold ? 'properties.sell_hint' : 'properties.hand_over_hint')}</p>
        {#if sold}
          <div class="two">
            <label class="field">{t('properties.disposal.sale_date')}<input class="input" type="date" bind:this={disposerDateInput} bind:value={disposer.dateText} max={today()} required /></label>
            <label class="field">{t('properties.disposal.price', { currency: saleCurrency })}<input class="input num" bind:value={disposer.priceText} use:amountMask inputmode="decimal" required /></label>
          </div>
          <label class="field">{t('properties.disposal.account')}
            <select class="input" bind:value={disposer.accountId} required>
              {#each saleAccounts as account (account.id)}<option value={account.id}>{account.name} · {account.currency}</option>{/each}
            </select>
          </label>
        {:else}
          <label class="field">{t('properties.disposal.hand_over_date')}<input class="input" type="date" bind:this={disposerDateInput} bind:value={disposer.dateText} max={today()} required /></label>
        {/if}
        <label class="field">{t('properties.disposal.note')}<input class="input" bind:value={disposer.note} maxlength="200" /></label>
        {#if disposerError}<p class="error" role="alert">{disposerError}</p>{/if}
        <div class="dialog-actions">
          <button class="btn" type="button" onclick={closeDisposer}>{t('common.cancel')}</button>
          <button class="btn primary" type="submit">{t(sold ? 'properties.sell' : 'properties.hand_over')}</button>
        </div>
      </form>
    </div>
  </div>
{/if}

{#if history}
  <div class="scrim" role="presentation" onclick={(e) => e.target === e.currentTarget && closeHistory()}>
    <Toasts docked />
    <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="valuations-dialog-title">
      <div class="history">
        <h2 id="valuations-dialog-title">{t('properties.valuations_named', { name: history.asset.name })}</h2>
        <p class="hint muted">{t('properties.valuations.hint')}</p>
        <form
          class="valuation-form"
          aria-label={history.editing ? t('properties.valuations.edit') : t('properties.valuations.new')}
          onsubmit={(e) => { e.preventDefault(); saveValuation(); }}
        >
          <div class="valuation-fields">
            <label class="field">{t('properties.valuations.date')}<input class="input" type="date" bind:this={valuationDateInput} bind:value={history.dateText} max={today()} required /></label>
            <label class="field">{t('properties.valuations.value', { currency: history.asset.currency })}<input class="input num" bind:this={valuationValueInput} bind:value={history.valueText} use:amountMask inputmode="decimal" required /></label>
          </div>
          {#if historyError}<p class="error" role="alert">{historyError}</p>{/if}
          <div class="valuation-buttons">
            {#if history.editing}<button class="btn" type="button" onclick={startNewValuation}>{t('properties.valuations.cancel_edit')}</button>{/if}
            <button class="btn primary" type="submit">{history.editing ? t('common.save') : t('common.add')}</button>
          </div>
        </form>
        <section class="history-list" aria-labelledby="valuations-history-title">
          <h3 id="valuations-history-title">{t('properties.valuations.history')}</h3>
          {#if history.items.length === 0}
            <p class="muted empty-history">{t('properties.valuations.empty')}</p>
          {:else}
            <table>
              <thead>
                <tr>
                  <th scope="col">{t('properties.valuations.date')}</th>
                  <th scope="col"><span class="visually-hidden">{t('properties.kind')}</span></th>
                  <th scope="col" class="num-col">{t('properties.value')}</th>
                  <th scope="col" class="actions-col"><span class="visually-hidden">{t('properties.actions')}</span></th>
                </tr>
              </thead>
              <tbody>
                {#each history.items as valuation (`${valuation.date}-${valuation.source}-${valuation.line_id ?? ''}`)}
                  <tr class:editing={valuation.source === 'manual' && history.editing === valuation.date}>
                    <th scope="row" class="num date-cell">{dateLabel(valuation.date)}</th>
                    <td>
                      {#if valuation.source === 'capitalised'}
                        <span class="badge">{t('properties.valuations.source.capitalised')}</span>
                        {#if valuation.description || valuation.category}
                          <span class="muted capitalised-from">{valuation.description || valuation.category}</span>
                        {/if}
                      {:else}
                        <span class="muted">{t('properties.valuations.source.manual')}</span>
                      {/if}
                    </td>
                    <td class="num num-col strong">{valuationAmount(valuation, history.asset.currency)}</td>
                    <td class="actions-col">
                      {#if valuation.source === 'manual'}
                        <div class="actions">
                          <button class="btn ghost icon-btn" type="button" aria-label={t('properties.valuations.edit_named', { date: dateLabel(valuation.date) })} title={t('common.edit')} onclick={() => editValuation(valuation)}><Icon name="edit" size={16} /></button>
                          <button class="btn ghost icon-btn" type="button" aria-label={t('properties.valuations.delete_named', { date: dateLabel(valuation.date) })} title={t('common.delete')} onclick={() => deleteValuation(valuation)}><Icon name="trash" size={16} /></button>
                        </div>
                      {/if}
                    </td>
                  </tr>
                {/each}
              </tbody>
            </table>
          {/if}
        </section>
        <div class="dialog-actions">
          <button class="btn" type="button" onclick={closeHistory}>{t('common.close')}</button>
        </div>
      </div>
    </div>
  </div>
{/if}

<style>
  .title {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .cards {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(150px, 1fr));
    gap: 12px;
  }

  .stat {
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
    container-type: inline-size;
  }

  .stat strong {
    font-size: clamp(16px, 14cqi, 22px);
    white-space: normal;
    overflow-wrap: anywhere;
  }

  .small {
    font-size: 12px;
  }

  .figure .capex {
    display: block;
    font-variant-numeric: tabular-nums;
  }

  .name-stack .purchase {
    display: block;
    overflow: visible;
    -webkit-line-clamp: none;
    line-clamp: none;
  }

  .note {
    margin: 0;
    font-size: 12px;
    line-height: 1.5;
    max-width: 720px;
  }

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
    container-type: inline-size;
  }

  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 14px;
  }

  thead th {
    padding: 12px 8px;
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
    padding: 10px 8px;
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
    min-width: 100px;
  }

  .name {
    font-weight: 600;
    overflow-wrap: anywhere;
  }

  a.name {
    color: var(--ink);
    text-decoration: underline;
    text-decoration-color: var(--line);
    text-underline-offset: 3px;
  }

  a.name:hover {
    color: var(--accent-ink);
    text-decoration-color: currentColor;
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

  @container (max-width: 760px) {
    .actions {
      flex-direction: column;
      align-items: stretch;
    }

    tbody td,
    tbody th,
    thead th {
      padding-left: 4px;
      padding-right: 4px;
    }

    thead th:first-child,
    .name-cell {
      padding-left: 12px;
    }

    .actions .small-btn {
      padding: 0 8px;
    }

    .value-cell .value-btn {
      margin-right: -4px;
    }

    .figure,
    .value-btn .value {
      font-size: 13px;
    }

    .figure,
    .figure .num {
      white-space: normal;
    }

    .name-stack {
      min-width: 80px;
    }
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

  .dialog-head {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .dialog-head span {
    font-size: 13px;
    overflow-wrap: anywhere;
  }

  .status-cell {
    min-width: 120px;
  }

  .status {
    font-size: 13px;
    font-weight: 600;
  }

  .status-cell .sub,
  .figure .sub {
    display: block;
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

  .value-cell {
    padding-top: 6px;
    padding-bottom: 6px;
  }

  .value-btn {
    position: relative;
    display: inline-flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 2px;
    max-width: 100%;
    padding: 6px;
    margin-right: -6px;
    border: 0;
    border-radius: 8px;
    background: transparent;
    color: var(--ink);
    font: inherit;
    text-align: right;
    cursor: pointer;
  }

  .value-btn:hover {
    background: var(--accent-soft);
  }

  .value-btn:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }

  .value-btn .value {
    font-weight: 600;
    text-decoration: underline;
    text-decoration-color: var(--line);
    text-underline-offset: 3px;
  }

  .value-btn .sub {
    white-space: nowrap;
  }

  .add-value {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 13px;
    font-weight: 600;
    color: var(--accent-ink);
    white-space: nowrap;
  }

  .history {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .history h3 {
    margin: 0;
    font-size: 15px;
  }

  .history .hint {
    margin: -6px 0 0;
  }

  .valuation-form {
    gap: 10px;
  }

  .valuation-fields {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 12px;
  }

  .valuation-buttons {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }

  .history-list {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .empty-history {
    margin: 0;
    font-size: 14px;
    line-height: 1.5;
  }

  .history-list thead th:first-child,
  .history-list .date-cell {
    padding-left: 0;
  }

  .history-list .actions-col {
    padding-right: 0;
  }

  .date-cell {
    text-align: left;
    font-weight: 400;
  }

  .strong {
    font-weight: 700;
  }

  tr.editing {
    background: var(--accent-soft);
  }

  .capitalised-from {
    display: block;
    margin-top: 4px;
    font-size: 12px;
    overflow-wrap: anywhere;
  }

  .badge {
    display: inline-flex;
    padding: 3px 8px;
    border-radius: 999px;
    font-size: 11px;
    font-weight: 700;
    background: var(--accent-soft);
    color: var(--accent-ink);
    white-space: nowrap;
  }

  .icon-btn {
    width: 34px;
    height: 34px;
    padding: 0;
    justify-content: center;
  }

  .dialog-actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
</style>
