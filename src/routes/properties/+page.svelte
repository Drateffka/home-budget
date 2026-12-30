<script lang="ts">
  import { closeOnBackdrop } from '$lib/backdrop';
  import SaveButton from '$lib/components/SaveButton.svelte';
  import { enterSave } from '$lib/enterSave';
  import { tick } from 'svelte';
  import { api, type Account, type Asset, type AssetInput, type AssetKind, type AssetRole, type CategoryMonth, type Currency, type PropertyMonth, type PropertyMonthRow, type PropertyMonths, type PropertyMonthsRow, type PropertyType } from '$lib/api';
  import { app, periodBounds, refresh, toastDeleted, transactionDialogOpen } from '$lib/app.svelte';
  import { heatWindow, moduleCategories } from '$lib/components/HeatMap.svelte';
  import { monthlyAverage, shownMonths } from '$lib/averages';
  import { amountInput, currentMonth, dateLabel, money, moneyShort, monthShort, parseAmount, signedMoney, today } from '$lib/format';
  import { errorText, intlLocale, t } from '$lib/i18n/index.svelte';
  import { amountMask } from '$lib/mask';
  import Icon from '$lib/components/Icon.svelte';
  import CategoryEditor from '$lib/components/CategoryEditor.svelte';
  import PropertyTabs from '$lib/components/PropertyTabs.svelte';
  import PropertyTypes from '$lib/components/PropertyTypes.svelte';
  import PropertyValuationDialog from '$lib/components/PropertyValuationDialog.svelte';
  import FigureColumns from '$lib/components/FigureColumns.svelte';
  import { figureWidth } from '$lib/figureColumns';
  import { toast } from '$lib/toast.svelte';
  import { ask } from '$lib/confirm.svelte';

  const kinds: AssetKind[] = ['real_estate', 'other'];
  const roles: AssetRole[] = ['rental', 'own_use'];

  let assets = $state<Asset[]>([]);
  let currencies = $state<Currency[]>([]);
  let propertyTypes = $state<PropertyType[]>([]);
  let typesOpen = $state(false);
  let typesOpener: HTMLElement | null = null;
  let typesDialog: HTMLDivElement | undefined = $state();
  let costCategoriesOpen = $state(false);
  let costCategoriesOpener: HTMLElement | null = null;
  let costCategoriesDialog: HTMLDivElement | undefined = $state();
  let loaded = $state(false);
  let figures = $state<PropertyMonth | null>(null);
  let monthGrid = $state<PropertyMonths | null>(null);
  let expanded = $state<Record<string, boolean>>({});
  let accounts = $state<Account[]>([]);
  let editor = $state<{ id: number | null; form: AssetInput; priceText: string; dateText: string; accountId: number | null; amountText: string } | null>(null);
  let error = $state('');
  let nameInput: HTMLInputElement | undefined = $state();
  let opener: HTMLElement | null = null;
  let valuing = $state<Asset | null>(null);

  const enabled = $derived(app.settings.module_properties === '1');
  const bounds = $derived(periodBounds());
  const yearView = $derived(bounds.from !== bounds.to);

  let categoryMonths = $state<CategoryMonth[]>([]);

  $effect(() => {
    void app.version;
    const { from, to } = heatWindow();
    if (!enabled) return;
    let current = true;
    api.categoryMonths(from, to, { scope: 'any', trip: null, categoryIds: [], accountIds: [], range: null }).then(
      (rows) => {
        if (current) categoryMonths = rows;
      },
      (e) => {
        if (current) toast.error(errorText(e));
      },
    );
    return () => {
      current = false;
    };
  });

  $effect(() => {
    void app.version;
    if (!enabled) return;
    let current = true;
    Promise.all([api.listAssets(true), api.listCurrencies(), api.listPropertyTypes()]).then(
      ([a, c, p]) => {
        if (!current) return;
        assets = a;
        currencies = c;
        propertyTypes = p;
        loaded = true;
      },
      (e) => {
        if (current) toast.error(errorText(e));
      },
    );
    return () => {
      current = false;
    };
  });

  $effect(() => {
    void app.version;
    const { from, to } = bounds;
    if (!enabled) return;
    let current = true;
    api.propertyMonth(from, to).then(
      (result) => {
        if (current) figures = result;
      },
      (e) => {
        if (!current) return;
        figures = null;
        toast.error(errorText(e));
      },
    );
    return () => {
      current = false;
    };
  });

  $effect(() => {
    void app.version;
    const { from, to } = bounds;
    if (!enabled || !yearView) return;
    let current = true;
    api.propertyMonths(from, to).then(
      (result) => {
        if (current) monthGrid = result;
      },
      (e) => {
        if (!current) return;
        monthGrid = null;
        toast.error(errorText(e));
      },
    );
    return () => {
      current = false;
    };
  });

  const byName = (a: Asset, b: Asset) => a.name.localeCompare(b.name, intlLocale());
  const properties = $derived(assets.filter((a) => kinds.includes(a.kind) && a.role !== 'vehicle').sort(byName));
  const active = $derived(properties.filter((a) => !a.archived));
  const disposed = $derived(properties.filter((a) => a.archived));
  const groups = $derived([
    ...roles.map((role) => ({ key: role, items: active.filter((a) => a.role === role) })),
    { key: 'disposed', items: disposed },
  ].filter((g) => g.items.length > 0));

  const monthRows = $derived(new Map((figures?.rows ?? []).map((row) => [row.asset_id, row])));
  const shownFigures = $derived(figures && figures.from === bounds.from && figures.to === bounds.to ? figures : null);
  const shownRows = $derived(shownFigures?.rows ?? []);
  const hasRental = $derived(shownRows.some((r) => r.role === 'rental'));
  const hasOwnUse = $derived(shownRows.some((r) => r.role === 'own_use'));

  const grid = $derived(yearView && monthGrid && monthGrid.from === bounds.from && monthGrid.to === bounds.to ? monthGrid : null);
  const assetById = $derived(new Map(properties.map((a) => [a.id, a])));
  const gridIndexes = $derived.by(() => {
    if (!grid) return [];
    const { months, rows } = grid;
    const hasAmount = (month: string) => {
      const i = months.indexOf(month);
      return rows.some((row) => row.income[i] !== 0 || row.costs[i] !== 0);
    };
    return shownMonths(months, currentMonth(), hasAmount).map((month) => months.indexOf(month));
  });
  const gridMonths = $derived(grid ? gridIndexes.map((i) => grid.months[i]) : []);
  const gridGroups = $derived(
    grid ? roles.map((role) => ({ key: role, rows: grid.rows.filter((row) => row.role === role && assetById.has(row.asset_id)) })).filter((g) => g.rows.length > 0) : [],
  );
  const totalLabel = $derived(!app.last12 && bounds.from.slice(0, 4) === currentMonth().slice(0, 4) ? t('properties.year_to_date') : t('common.total'));
  const listGroups = $derived(yearView ? groups.filter((g) => g.key === 'disposed') : groups);

  function picked(values: number[]) {
    return gridIndexes.map((i) => values[i]);
  }

  function columnSums(lines: number[][]) {
    return gridIndexes.map((_, j) => lines.reduce((sum, line) => sum + line[j], 0));
  }

  function gridNumber(minor: number | null) {
    const whole = minor === null ? 0 : Math.round(minor / 100);
    return whole === 0 ? '–' : whole.toLocaleString(intlLocale());
  }

  function gridSigned(minor: number | null) {
    const whole = minor === null ? 0 : Math.round(minor / 100);
    if (whole === 0) return '–';
    return `${whole > 0 ? '+' : '−'}${Math.abs(whole).toLocaleString(intlLocale())}`;
  }

  function toggleRow(key: string) {
    expanded[key] = !expanded[key];
  }

  function mainValues(row: PropertyMonthsRow) {
    return picked(row.role === 'rental' ? row.result : row.costs);
  }

  const gridWidths = $derived.by(() => {
    const months: string[] = [];
    const totals: string[] = [];
    const add = (values: number[], signed: boolean) => {
      const format = signed ? gridSigned : gridNumber;
      months.push(...values.map(format));
      totals.push(format(values.reduce((sum, v) => sum + v, 0)));
    };
    for (const group of gridGroups) {
      const signed = group.key === 'rental';
      for (const row of group.rows) {
        add(mainValues(row), signed);
        add(picked(row.income), false);
        add(picked(row.costs), false);
        for (const category of row.categories) add(picked(category.values), false);
      }
      if (signed) add(columnSums(group.rows.map(mainValues)), true);
    }
    return { month: figureWidth(months, 8), summary: figureWidth(totals, 18, 1.15) };
  });

  function monthRow(asset: Asset): PropertyMonthRow | null {
    return shownFigures ? (monthRows.get(asset.id) ?? null) : null;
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

  function openHistory(asset: Asset) {
    opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    valuing = asset;
  }

  function closeHistory() {
    valuing = null;
    opener?.focus();
    opener = null;
  }

  const payingAccounts = $derived(accounts.filter((a) => a.type !== 'loan' && !a.paired && (!a.archived || a.id === editor?.accountId)));
  const payingAccount = $derived(accounts.find((a) => a.id === editor?.accountId) ?? null);
  const otherCurrency = $derived(payingAccount !== null && payingAccount.currency !== editor?.form.currency);

  async function openEditor(asset: Asset | null) {
    opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    error = '';
    try {
      accounts = await api.listAccounts(app.month);
    } catch (e) {
      toast.error(errorText(e));
      return;
    }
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
            property_type_id: asset.property_type_id ?? propertyTypes[0]?.id ?? null,
          },
          priceText: amountInput(asset.purchase_price),
          dateText: asset.purchase_date ?? '',
          accountId: asset.purchase_account_id,
          amountText: amountInput(asset.purchase_amount),
        }
      : {
          id: null,
          form: {
            kind: 'real_estate',
            role: 'rental',
            name: '',
            purchase_date: null,
            purchase_price: null,
            currency: app.baseCurrency,
            notes: '',
            property_type_id: propertyTypes[0]?.id ?? null,
          },
          priceText: '',
          dateText: '',
          accountId: null,
          amountText: '',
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
    const purchaseAmount = otherCurrency ? parseAmount(editor.amountText.trim()) : null;
    const form: AssetInput = {
      ...editor.form,
      purchase_price: purchasePrice,
      purchase_date: editor.dateText || null,
      purchase_account_id: editor.accountId,
      purchase_amount: purchaseAmount,
    };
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

  async function undoDisposal(asset: Asset) {
    const sold = asset.disposal === 'sold';
    const confirmed = await ask({
      title: t(sold ? 'confirm.undo_sale_title' : 'confirm.undo_hand_over_title'),
      message: sold ? t('confirm.undo_sale_message') : undefined,
      names: { name: asset.name },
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

  async function openTypes() {
    typesOpener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    typesOpen = true;
    await tick();
    typesDialog?.focus();
  }

  function closeTypes() {
    typesOpen = false;
    typesOpener?.focus();
    typesOpener = null;
  }

  async function openCostCategories() {
    costCategoriesOpener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    costCategoriesOpen = true;
    await tick();
    costCategoriesDialog?.focus();
  }

  function closeCostCategories() {
    costCategoriesOpen = false;
    costCategoriesOpener?.focus();
    costCategoriesOpener = null;
  }

  function typeLine(asset: Asset, disposed: boolean) {
    return [asset.property_type_name, disposed ? t(`properties.role.${asset.role}`) : null, asset.notes || null].filter(Boolean).join(' · ');
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key !== 'Escape' || transactionDialogOpen()) return;
    if (typesOpen) {
      event.preventDefault();
      closeTypes();
    } else if (costCategoriesOpen) {
      event.preventDefault();
      closeCostCategories();
    } else if (editor) {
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
        <button class="btn" type="button" onclick={openCostCategories}>{t('property_categories.open')}</button>
        <button class="btn" type="button" onclick={openTypes}>{t('property_types.title')}</button>
        <button class="btn primary" type="button" onclick={() => openEditor(null)}><Icon name="plus" size={18} stroke={2} />{t('properties.new')}</button>
      </div>
    {/if}
  </div>

  {#if enabled}<PropertyTabs />{/if}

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

    {#if shownFigures && shownRows.length > 0}
      <section class="cards" aria-label={t('properties.summary')}>
        {#if hasRental}
          <div class="card stat">
            <span class="muted">{t('properties.summary.rental_income')}</span>
            <strong class="num income">{base(shownFigures.totals.rental_income)}</strong>
          </div>
          <div class="card stat">
            <span class="muted">{t('properties.summary.rental_costs')}</span>
            <strong class="num expense">{base(shownFigures.totals.rental_costs)}</strong>
            <span class="muted small">{t('properties.summary.costs_hint')}</span>
          </div>
          <div class="card stat">
            <span class="muted">{t('properties.summary.rental_result')}</span>
            <strong class="num" class:income={shownFigures.totals.rental_result > 0} class:expense={shownFigures.totals.rental_result < 0}>{signedBase(shownFigures.totals.rental_result)}</strong>
          </div>
        {/if}
        {#if hasOwnUse}
          <div class="card stat">
            <span class="muted">{t('properties.summary.own_use_costs')}</span>
            <strong class="num expense">{base(shownFigures.totals.own_use_costs)}</strong>
          </div>
        {/if}
      </section>
    {/if}

    {#each gridGroups as group (group.key)}
      {@const signed = group.key === 'rental'}
      {@const groupValues = columnSums(group.rows.map(mainValues))}
      <section class="group" aria-labelledby="properties-grid-{group.key}">
        <h2 class="muted" id="properties-grid-{group.key}">{t(`properties.group.${group.key}`)}</h2>
        <div class="card table-card">
          <table class="grid figures">
            <FigureColumns months={gridMonths.length} month={gridWidths.month} summary={gridWidths.summary} trailing={1} />
            <thead>
              <tr>
                <th scope="col">{t(signed ? 'properties.result' : 'properties.costs')}</th>
                {#each gridMonths as month (month)}<th scope="col" class="num-col month-cell">{monthShort(month)}</th>{/each}
                <th scope="col" class="num-col total-col summary-cell">{totalLabel}</th>
                <th scope="col" class="num-col summary-cell">{t('common.average')}</th>
                <th scope="col" class="grid-actions"><span class="visually-hidden">{t('properties.actions')}</span></th>
              </tr>
            </thead>
            <tbody>
              {#each group.rows as row (row.asset_id)}
                {@const asset = assetById.get(row.asset_id)}
                {@const open = expanded[`${row.asset_id}`] ?? false}
                {@const costsOpen = expanded[`${row.asset_id}:costs`] ?? false}
                {@const categoryRows = row.categories.map((c) => ({ id: c.category_id, name: c.name, values: picked(c.values) })).filter((c) => c.values.some((v) => v !== 0))}
                <tr class="property-row" class:archived={asset?.archived}>
                  <th scope="row" class="name-cell">
                    <div class="name-line">
                      <button class="toggle" type="button" aria-expanded={open} aria-label={t(open ? 'properties.collapse_named' : 'properties.expand_named', { name: asset?.name ?? '' })} onclick={() => toggleRow(`${row.asset_id}`)}><Icon name={open ? 'minus' : 'plus'} size={14} stroke={2.25} /></button>
                      <div class="name-stack">
                        <a class="name" href="/properties/{row.asset_id}">{asset?.name}</a>
                        <span class="sub muted">{asset?.property_type_name ?? ''}</span>
                      </div>
                    </div>
                  </th>
                  {@render figureCells(mainValues(row), signed, row.last_month, true)}
                  <td class="grid-actions">
                    {#if asset}
                      <button class="btn ghost icon-btn" type="button" aria-label={t('properties.edit_named', { name: asset.name })} title={t('common.edit')} onclick={() => openEditor(asset)}><Icon name="edit" size={16} /></button>
                    {/if}
                  </td>
                </tr>
                {#if open && signed}
                  <tr class="detail-row">
                    <th scope="row" class="name-cell indent"><span class="name-line"><span class="toggle-gap"></span>{t('properties.income')}</span></th>
                    {@render figureCells(picked(row.income), false, row.last_month, false)}
                    <td class="grid-actions"></td>
                  </tr>
                  <tr class="detail-row">
                    <th scope="row" class="name-cell indent">
                      <span class="name-line">
                        {#if categoryRows.length > 0}
                          <button class="toggle" type="button" aria-expanded={costsOpen} aria-label={t(costsOpen ? 'properties.collapse_costs' : 'properties.expand_costs', { name: asset?.name ?? '' })} onclick={() => toggleRow(`${row.asset_id}:costs`)}><Icon name={costsOpen ? 'minus' : 'plus'} size={14} stroke={2.25} /></button>
                        {:else}
                          <span class="toggle-gap"></span>
                        {/if}
                        {t('properties.costs')}
                      </span>
                    </th>
                    {@render figureCells(picked(row.costs), false, row.last_month, false)}
                    <td class="grid-actions"></td>
                  </tr>
                {/if}
                {#if open && (signed ? costsOpen : true)}
                  {#each categoryRows as category (category.id)}
                    <tr class="category-row">
                      <th scope="row" class="name-cell indent-2">{category.name}</th>
                      {@render figureCells(category.values, false, row.last_month, false)}
                      <td class="grid-actions"></td>
                    </tr>
                  {/each}
                {/if}
              {/each}
            </tbody>
            {#if signed && group.rows.length > 1}
              <tfoot>
                <tr>
                  <th scope="row" class="name-cell summary-cell">{t('common.total')}</th>
                  {@render figureCells(groupValues, true, null, true, true)}
                  <td class="grid-actions summary-cell"></td>
                </tr>
              </tfoot>
            {/if}
          </table>
        </div>
      </section>
    {/each}

    {#each listGroups as group (group.key)}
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
                        {typeLine(asset, group.key === 'disposed')}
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
                      <button class="btn ghost icon-btn" type="button" aria-label={t('properties.edit_named', { name: asset.name })} title={t('common.edit')} onclick={() => openEditor(asset)}><Icon name="edit" size={16} /></button>
                      {#if asset.archived}
                        <button class="btn ghost icon-btn" type="button" aria-label={t(asset.disposal === 'sold' ? 'properties.undo_sale_named' : 'properties.undo_hand_over_named', { name: asset.name })} title={t(asset.disposal === 'sold' ? 'properties.undo_sale' : 'properties.undo_hand_over')} onclick={() => undoDisposal(asset)}><Icon name="refresh" size={16} /></button>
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

    {@render moduleCategories(categoryMonths, true)}
  {/if}
</div>

{#snippet figureCells(values: number[], signed: boolean, last: string | null, strong: boolean, summaryRow = false)}
  {@const total = values.reduce((sum, v) => sum + v, 0)}
  {@const average = monthlyAverage(total, gridMonths, currentMonth(), null, last)}
  {#each values as value, i (gridMonths[i])}
    <td class="num num-col month-cell" class:summary-cell={summaryRow} class:income={signed && Math.round(value / 100) > 0} class:expense={signed && Math.round(value / 100) < 0} title={moneyShort(value, app.baseCurrency)}>{signed ? gridSigned(value) : gridNumber(value)}</td>
  {/each}
  <td class="num num-col total-col summary-cell" class:strong class:income={signed && Math.round(total / 100) > 0} class:expense={signed && Math.round(total / 100) < 0} title={moneyShort(total, app.baseCurrency)}>{signed ? gridSigned(total) : gridNumber(total)}</td>
  <td class="num num-col average-col summary-cell" class:income={signed && average !== null && Math.round(average / 100) > 0} class:expense={signed && average !== null && Math.round(average / 100) < 0} title={average === null ? undefined : moneyShort(average, app.baseCurrency)}>{signed ? gridSigned(average) : gridNumber(average)}</td>
{/snippet}

{#if typesOpen}
  <div class="scrim" role="presentation" {...closeOnBackdrop(closeTypes)}>
    <div class="dialog" role="dialog" aria-modal="true" aria-label={t('property_types.title')} tabindex="-1" bind:this={typesDialog}>
      <PropertyTypes />
      <div class="types-actions" data-dialog-footer>
        <button class="btn" type="button" onclick={closeTypes}>{t('common.close')}</button>
      </div>
    </div>
  </div>
{/if}

{#if costCategoriesOpen}
  <div class="scrim" role="presentation" {...closeOnBackdrop(closeCostCategories)}>
    <div class="dialog wide" role="dialog" aria-modal="true" aria-label={t('property_categories.title')} tabindex="-1" bind:this={costCategoriesDialog}>
      <CategoryEditor scope="property" />
      <div class="types-actions" data-dialog-footer>
        <button class="btn" type="button" onclick={closeCostCategories}>{t('common.close')}</button>
      </div>
    </div>
  </div>
{/if}

{#if editor}
  <div class="scrim" role="presentation" {...closeOnBackdrop(closeEditor)}>
    <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="property-dialog-title">
      <form use:enterSave onsubmit={(e) => { e.preventDefault(); save(); }}>
        <h2 id="property-dialog-title">{editor.id === null ? t('properties.new_title') : t('properties.edit')}</h2>
        <label class="field">{t('properties.name')}<input class="input" bind:this={nameInput} bind:value={editor.form.name} required maxlength="80" /></label>
        <div class="two">
          <label class="field">{t('properties.type')}
            <select class="input" bind:value={editor.form.property_type_id}>
              {#each propertyTypes as type (type.id)}<option value={type.id}>{type.name}</option>{/each}
            </select>
          </label>
          <label class="field">{t('properties.role')}
            <select class="input" bind:value={editor.form.role}>
              {#each roles as role (role)}<option value={role}>{t(`properties.role.${role}`)}</option>{/each}
            </select>
          </label>
        </div>
        <div class="three">
          <label class="field">{t('properties.purchase_date')}<input class="input" type="date" bind:value={editor.dateText} required={editor.accountId !== null} /></label>
          <label class="field">{t('properties.purchase_price')}<input class="input num" bind:value={editor.priceText} use:amountMask inputmode="decimal" /></label>
          <label class="field">{t('properties.currency')}
            <select class="input" bind:value={editor.form.currency}>
              {#each currencies as currency (currency.code)}<option value={currency.code}>{currency.code}</option>{/each}
            </select>
          </label>
        </div>
        <div class="two">
          <label class="field">{t('properties.paid_from')}
            <select class="input" bind:value={editor.accountId}>
              <option value={null}>–</option>
              {#each payingAccounts as account (account.id)}<option value={account.id}>{account.name} · {account.currency}</option>{/each}
            </select>
          </label>
          {#if otherCurrency && payingAccount}
            <label class="field">{t('properties.paid_amount', { currency: payingAccount.currency })}<input class="input num" bind:value={editor.amountText} use:amountMask inputmode="decimal" required /></label>
          {/if}
        </div>
        <label class="field">{t('properties.notes')}<textarea class="input notes" bind:value={editor.form.notes} rows="3"></textarea></label>
        {#if error}<p class="error" role="alert">{error}</p>{/if}
        <div class="dialog-actions" data-dialog-footer>
          <button class="btn" type="button" onclick={closeEditor}>{t('common.cancel')}</button>
          <SaveButton />
        </div>
      </form>
    </div>
  </div>
{/if}

{#if valuing}
  <PropertyValuationDialog asset={valuing} onclose={closeHistory} />
{/if}

<style>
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

  .types-actions {
    display: flex;
    justify-content: flex-end;
    margin-top: 16px;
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

  .dialog.wide {
    width: 760px;
  }

  form {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .dialog h2 {
    font-size: 20px;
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

  .grid {
    font-size: 13px;
  }

  .grid thead th {
    padding: 12px 6px;
    white-space: nowrap;
  }

  .grid thead th:first-child {
    padding-left: 14px;
  }

  .grid tbody td,
  .grid tbody th,
  .grid tfoot td,
  .grid tfoot th {
    padding: 8px 6px;
  }

  .grid .name-cell {
    padding-left: 14px;
    min-width: 130px;
  }

  .grid :global(col) {
    font-size: 12px;
  }

  .grid thead th.month-cell,
  .grid td.month-cell {
    padding-left: 4px;
    padding-right: 4px;
    font-size: 12px;
  }

  .grid :is(th, td).summary-cell:not(.name-cell, .month-cell, .grid-actions) {
    padding-left: 10px;
    padding-right: 8px;
  }

  .grid .name-line {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .grid .name-stack {
    min-width: 0;
  }

  .toggle {
    flex: none;
    width: 22px;
    height: 22px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    border: 1px solid var(--line);
    border-radius: 6px;
    background: var(--surface);
    color: var(--ink);
    cursor: pointer;
  }

  .toggle:hover {
    border-color: var(--accent);
    color: var(--accent-ink);
  }

  .toggle-gap {
    flex: none;
    width: 22px;
  }

  .grid .detail-row th,
  .grid .detail-row td {
    background: color-mix(in srgb, var(--line) 25%, var(--surface));
  }

  .grid .detail-row th {
    font-weight: 600;
  }

  .grid .category-row th,
  .grid .category-row td {
    font-size: 12px;
    color: var(--muted);
  }

  .grid .indent {
    padding-left: 44px;
  }

  .grid .indent-2 {
    padding-left: 74px;
    font-weight: 400;
    text-align: left;
  }

  .grid .grid-actions {
    position: relative;
    width: 1%;
    padding: 4px 8px 4px 0;
    text-align: right;
  }

  .grid .total-col {
    border-left: 1px solid var(--line);
    font-weight: 600;
  }

  .grid tfoot tr {
    border-top: 2px solid var(--ink);
  }

  .grid tfoot th,
  .grid tfoot td {
    font-weight: 700;
  }

  .grid tfoot th {
    text-align: left;
  }

  .strong {
    font-weight: 700;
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
