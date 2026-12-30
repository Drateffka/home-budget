<script lang="ts">
  import { closeOnBackdrop } from '$lib/backdrop';
  import { tick } from 'svelte';
  import { api, type Account, type Asset, type BillSchedule, type Category, type Frequency, type Kind, type Line, type Suggestion, type TripRow } from '$lib/api';
  import { app, closeQuickAdd, forgetOpener, openRefundDetails, openRefundForm, refresh, toastDeleted } from '$lib/app.svelte';
  import { amountInput, billNames, currentMonth, money, parseAmount, today } from '$lib/format';
  import { errorText, intlLocale, t } from '$lib/i18n/index.svelte';
  import { toast } from '$lib/toast.svelte';
  import { ask } from '$lib/confirm.svelte';
  import { amountMask } from '$lib/mask';
  import { categoriesForLine, fitsLine, lineScope, isActiveProperty, isActiveVehicle, isVehicle, vehicleIdsOf } from '$lib/categoryRules';
  import { targetName, transferGroups } from '$lib/transferTargets';
  import BankDataButton from './BankDataButton.svelte';
  import Icon from './Icon.svelte';
  import NewCategory from './NewCategory.svelte';
  import SaveButton from './SaveButton.svelte';
  import { enterSavesFrom } from '$lib/enterSave';

  const editing = app.quickAdd.editing;
  const rule = app.quickAdd.rule;
  const source = editing ?? rule?.template ?? null;
  const savedExpense = editing?.kind === 'expense' ? editing : null;
  const hasRefunds = (savedExpense?.refunded ?? 0) > 0;
  const refundBlocked = savedExpense && savedExpense.refunded >= savedExpense.amount ? 'refund.all_refunded' : savedExpense && savedExpense.date > today() ? 'refund.in_future' : '';

  type FuelState = { litresText: string; odometerText: string; fullTank: boolean };
  type FuelMode = 'none' | 'odometer' | 'fill';
  const emptyFuel = (): FuelState => ({ litresText: '', odometerText: '', fullTank: false });
  const fuelOf = (line: Line | undefined): FuelState =>
    !editing || !line
      ? emptyFuel()
      : {
          litresText: line.fuel_litres == null ? '' : amountInput(Math.round(line.fuel_litres * 100)),
          odometerText: line.odometer_km == null ? '' : String(line.odometer_km),
          fullTank: !!line.full_tank,
        };
  const originalLines = new Map((editing?.lines ?? []).filter((l) => l.id != null).map((l) => [l.id as number, l]));

  let accounts = $state<Account[]>([]);
  let categories = $state<Category[]>([]);
  let createdIds = $state<number[]>([]);
  let lineAdding = $state<Record<number, boolean>>({});
  let assets = $state<Asset[]>([]);
  let schedules = $state<BillSchedule[]>([]);
  const preset = source ? null : app.quickAdd.preset;
  let kind = $state<Kind>(source?.kind ?? preset?.kind ?? 'expense');
  let amountText = $state(source ? amountInput(source.amount) : preset?.amount ? amountInput(preset.amount) : '');
  let amountToText = $state(source?.amount_to ? amountInput(source.amount_to) : '');
  let categoryId = $state<number | null>(source?.lines[0]?.category_id ?? preset?.categoryId ?? null);
  let assetId = $state<number | null>(source?.lines[0]?.asset_id ?? preset?.assetId ?? null);
  let tripId = $state<number | null>(editing?.lines[0]?.trip_id ?? null);
  let trips = $state<TripRow[]>([]);
  let lineId = $state<number | null>(editing?.lines[0]?.id ?? null);
  let fuel = $state<FuelState>(source && source.lines.length === 1 ? fuelOf(source.lines[0]) : emptyFuel());
  let increasesValue = $state(source?.lines.length === 1 && !!source.lines[0].increases_asset_value);
  let assetTouched = $state(source?.lines.some((l) => l.asset_id !== null || l.trip_id != null) ?? preset?.assetId !== undefined);
  let accountId = $state<number | null>(source?.account_id ?? null);
  let toAccountId = $state<number | null>(source?.to_account_id ?? null);
  let date = $state(source?.date ?? (app.month === currentMonth() ? today() : `${app.month}-01`));
  let description = $state(source?.description ?? preset?.description ?? '');
  let suggestions = $state<Suggestion[]>([]);
  let error = $state('');
  let saving = $state(false);
  let loaded = $state(false);
  let loadFinished = $state(false);
  let amountField: HTMLInputElement | undefined = $state();
  let descriptionField: HTMLInputElement | undefined = $state();
  let dialog: HTMLDivElement | undefined = $state();
  let splitList: HTMLDivElement | undefined = $state();
  let suggestionsStyle = $state('');
  type SplitLine = { id: number | null; categoryId: number | null; assetId: number | null; tripId: number | null; increasesValue: boolean; amountText: string; fuel: FuelState };
  let splitLines = $state<SplitLine[]>(
    source && source.lines.length > 1
      ? source.lines.map((l) => ({
          id: editing ? (l.id ?? null) : null,
          categoryId: l.category_id,
          assetId: l.asset_id,
          tripId: editing ? (l.trip_id ?? null) : null,
          increasesValue: !!l.increases_asset_value,
          amountText: amountInput(l.amount),
          fuel: fuelOf(l),
        }))
      : [],
  );
  let repeat = $state(rule ? `${rule.frequency}.${rule.interval}` : 'none');
  let repeatAuto = $state(rule?.auto_confirm ?? false);
  let repeatUntil = $state(rule?.end_date ?? '');
  let accountTouched = $state(false);
  let pristine = formState();

  const repeatOptions = ['none', 'weekly.1', 'weekly.2', 'monthly.1', 'monthly.2', 'monthly.3', 'monthly.6', 'yearly.1'].filter(
    (option) => !rule || option !== 'none',
  );
  const title = $derived(rule ? t('recurring.edit_title') : editing ? t('tx.edit') : t('tx.new'));
  const splitting = $derived(splitLines.length > 0);
  const remaining = $derived((parseAmount(amountText) ?? 0) - splitLines.reduce((sum, l) => sum + (parseAmount(l.amountText) ?? 0), 0));

  const unsplitBlocked = $derived(splitLines.slice(1).some((l) => isRefunded(l.id)));
  const removalBlocked = $derived(splitLines.some((l) => isRefunded(l.id)));

  function isRefunded(id: number | null): boolean {
    return hasRefunds && id !== null && !!savedExpense?.lines.some((l) => l.id === id && (l.refunded ?? 0) > 0);
  }

  function formState() {
    return JSON.stringify({ kind, amountText, amountToText, categoryId, assetId, tripId, increasesValue, fuel, toAccountId, date, description, splitLines, repeat, repeatAuto, repeatUntil });
  }

  function isTouched() {
    return accountTouched || formState() !== pristine;
  }

  async function openRefunds(open: (purchaseId: number) => void) {
    if (!savedExpense || saving) return;
    const discard = { title: t('confirm.discard_for_refund_title'), message: t('confirm.discard_for_refund_message'), confirmLabel: t('confirm.discard') };
    if (isTouched() && !(await ask(discard))) return;
    if (app.quickAdd.editing?.id === savedExpense.id && !saving) open(savedExpense.id);
  }

  function startSplit() {
    const amount = parseAmount(amountText);
    splitLines = [
      { id: lineId, categoryId, assetId, tripId, increasesValue, amountText: amount ? amountInput(amount) : '', fuel: { ...fuel } },
      { id: null, categoryId: null, assetId: null, tripId: null, increasesValue: false, amountText: '', fuel: emptyFuel() },
    ];
  }

  async function stopSplit() {
    if (unsplitBlocked) return;
    lineId = splitLines[0]?.id ?? null;
    categoryId = splitLines[0]?.categoryId ?? null;
    assetId = splitLines[0]?.assetId ?? null;
    tripId = splitLines[0]?.tripId ?? null;
    increasesValue = splitLines[0]?.increasesValue ?? false;
    fuel = splitLines[0] ? { ...splitLines[0].fuel } : emptyFuel();
    splitLines = [];
    lineAdding = {};
    await tick();
    amountField?.focus();
  }

  async function addLine() {
    splitLines.push({ id: null, categoryId: null, assetId: null, tripId: null, increasesValue: false, amountText: remaining > 0 ? amountInput(remaining) : '', fuel: emptyFuel() });
    await tick();
    splitList?.scrollTo(0, splitList.scrollHeight);
  }

  async function removeLine(index: number) {
    if (isRefunded(splitLines[index].id)) return;
    splitLines.splice(index, 1);
    lineAdding = {};
    if (splitLines.length === 1) return stopSplit();
    await tick();
    const categorySelects = dialog?.querySelectorAll<HTMLSelectElement>('.split-row .line-category');
    categorySelects?.[Math.min(index, splitLines.length - 1)]?.focus();
  }

  const usable = $derived(accounts.filter((a) => (!a.archived || a.id === rule?.template.account_id) && (!hasRefunds || a.currency === savedExpense?.currency)));
  const fromAccounts = $derived(usable.filter((a) => !a.paired || a.id === source?.account_id));
  const toGroups = $derived(transferGroups(usable.filter((a) => a.id !== accountId)));
  const propertiesOn = $derived(app.settings.module_properties === '1');
  const vehiclesOn = $derived(app.settings.module_vehicles === '1');
  const investmentsOn = $derived(app.settings.module_investments === '1');
  const vehicleIds = $derived(vehicleIdsOf(assets));
  const keptAssetIds = new Set((source?.lines ?? []).map((l) => l.asset_id).filter((id) => id !== null));
  const byArchivedAndName = (a: Asset, b: Asset) => Number(a.archived) - Number(b.archived) || a.name.localeCompare(b.name, intlLocale());
  const propertyOptions = $derived(
    propertiesOn ? assets.filter((a) => !isVehicle(a) && !isInvestment(a) && (isActiveProperty(a) || keptAssetIds.has(a.id))).sort(byArchivedAndName) : [],
  );
  const vehicleOptions = $derived(vehiclesOn ? assets.filter((a) => isVehicle(a) && (isActiveVehicle(a) || keptAssetIds.has(a.id))).sort(byArchivedAndName) : []);
  const investmentOptions = $derived(
    investmentsOn && kind === 'income' ? assets.filter((a) => isInvestment(a) && (!a.archived || keptAssetIds.has(a.id))).sort(byArchivedAndName) : [],
  );
  const assetOptions = $derived([...propertyOptions, ...vehicleOptions, ...investmentOptions]);
  const keptTripIds = new Set((editing?.lines ?? []).map((l) => l.trip_id).filter((id) => id != null));
  const tripsOn = $derived(app.settings.module_trips === '1');
  const tripsOffered = $derived(!rule && repeat === 'none' && kind !== 'transfer');
  const tripOptions = $derived(tripsOffered ? trips.filter((trip) => (tripsOn && !trip.archived) || keptTripIds.has(trip.id)) : []);
  const showAssets = $derived(assetOptions.length > 0 || tripOptions.length > 0);
  type TargetOption = { value: string; label: string };
  const assetGroupList = $derived(
    [
      { key: 'tx.group_properties', items: propertyOptions.map(assetTarget) },
      { key: 'tx.group_vehicles', items: vehicleOptions.map(assetTarget) },
      { key: 'tx.group_investments', items: investmentOptions.map(assetTarget) },
      { key: 'tx.group_trips', items: tripOptions.map((trip): TargetOption => ({ value: `t${trip.id}`, label: trip.name })) },
    ].filter((group) => group.items.length > 0),
  );
  const assetGroups = $derived(assetGroupList.length > 1);
  const withInvestments = $derived(investmentOptions.length > 0);
  const onlyTrips = $derived(assetOptions.length === 0);
  const assetLabelKey = $derived(
    tripOptions.length > 0
      ? onlyTrips
        ? 'tx.trip'
        : 'tx.assign_to'
      : withInvestments
        ? assetGroups
          ? 'tx.asset_any'
          : 'tx.investment'
        : assetGroups
          ? 'tx.asset_or_vehicle'
          : vehicleOptions.length > 0
            ? 'tx.vehicle'
            : 'tx.asset',
  );
  const assetNoneKey = $derived(
    tripOptions.length > 0
      ? onlyTrips
        ? 'tx.trip_none'
        : 'tx.asset_or_vehicle_none'
      : withInvestments
        ? assetGroups
          ? 'tx.asset_or_vehicle_none'
          : 'tx.investment_none'
        : assetGroups
          ? 'tx.asset_or_vehicle_none'
          : vehicleOptions.length > 0
            ? 'tx.vehicle_none'
            : 'tx.asset_none',
  );
  const lineAssetKey = $derived(
    tripOptions.length > 0
      ? onlyTrips
        ? 'tx.line_trip'
        : 'tx.line_assign_to'
      : withInvestments
        ? assetGroups
          ? 'tx.line_asset_any'
          : 'tx.line_investment'
        : assetGroups
          ? 'tx.line_asset_or_vehicle'
          : vehicleOptions.length > 0
            ? 'tx.line_vehicle'
            : 'tx.line_asset',
  );

  function assetTarget(asset: Asset): TargetOption {
    return { value: `a${asset.id}`, label: assetLabel(asset) };
  }

  function targetValue(lineAssetId: number | null, lineTripId: number | null) {
    return lineTripId !== null ? `t${lineTripId}` : lineAssetId !== null ? `a${lineAssetId}` : '';
  }

  function readTarget(value: string): { assetId: number | null; tripId: number | null } {
    const id = Number(value.slice(1)) || null;
    return { assetId: value.startsWith('a') ? id : null, tripId: value.startsWith('t') ? id : null };
  }

  $effect(() => {
    if (!loaded || tripOptions.length > 0 || trips.length === 0) return;
    if (tripId !== null) {
      tripId = null;
      if (!fitsAsset(categoryId, assetId, null)) categoryId = null;
    }
    for (const line of splitLines) {
      if (line.tripId === null) continue;
      line.tripId = null;
      if (!fitsAsset(line.categoryId, line.assetId, null)) line.categoryId = null;
    }
  });

  function isInvestment(asset: Asset) {
    return asset.kind === 'securities';
  }

  $effect(() => {
    if (!loaded || kind === 'income') return;
    const investmentIds = new Set(assets.filter(isInvestment).map((a) => a.id));
    if (assetId !== null && investmentIds.has(assetId)) assetId = null;
    for (const line of splitLines) {
      if (line.assetId !== null && investmentIds.has(line.assetId)) line.assetId = null;
    }
  });
  function canIncreaseValue(lineCategoryId: number | null, lineAssetId: number | null) {
    return (
      kind === 'expense' &&
      categories.some((c) => c.id === lineCategoryId && c.expense_class === 'capital') &&
      assets.some((a) => a.id === lineAssetId && ['real_estate', 'other'].includes(a.kind) && ['rental', 'own_use'].includes(a.role))
    );
  }

  $effect(() => {
    if (!loaded) return;
    if (increasesValue && !canIncreaseValue(categoryId, assetId)) increasesValue = false;
    for (const line of splitLines) {
      if (line.increasesValue && !canIncreaseValue(line.categoryId, line.assetId)) line.increasesValue = false;
    }
  });

  const listedBillsLimit = 3;
  const paidBills = $derived.by(() => {
    if (!propertiesOn || kind !== 'expense' || repeat === 'none') return [];
    const lines = splitting ? splitLines : [{ categoryId, assetId }];
    return schedules.filter((s) => s.active_to === null && lines.some((l) => l.categoryId === s.category_id && l.assetId === s.asset_id));
  });

  const paidBillsText = $derived(
    billNames(paidBills.slice(0, listedBillsLimit)) + (paidBills.length > listedBillsLimit ? ` (+${paidBills.length - listedBillsLimit})` : ''),
  );

  function categoriesFor(lineAssetId: number | null, lineTripId: number | null) {
    return categoriesForLine(categories, kind, lineAssetId, vehicleIds, lineTripId);
  }

  function fitsAsset(lineCategoryId: number | null, lineAssetId: number | null, lineTripId: number | null) {
    return fitsLine(categories.find((c) => c.id === lineCategoryId), kind, lineAssetId, vehicleIds, lineTripId);
  }

  async function onAssetChange(value: string) {
    ({ assetId, tripId } = readTarget(value));
    assetTouched = true;
    if (fitsAsset(categoryId, assetId, tripId)) return;
    categoryId = null;
    await tick();
    dialog?.querySelector<HTMLElement>('.chips .chip, .chips select')?.focus();
  }

  async function onLineAssetChange(index: number, value: string) {
    const line = splitLines[index];
    if (!line) return;
    ({ assetId: line.assetId, tripId: line.tripId } = readTarget(value));
    if (fitsAsset(line.categoryId, line.assetId, line.tripId)) return;
    line.categoryId = null;
    await tick();
    dialog?.querySelectorAll<HTMLSelectElement>('.split-row .line-category')[index]?.focus();
  }

  const fuelCategoryId = $derived(categories.find((c) => c.fuel)?.id ?? null);

  function fuelMode(lineCategoryId: number | null, lineAssetId: number | null): FuelMode {
    if (rule || !vehiclesOn || kind !== 'expense' || lineAssetId === null || !vehicleIds.has(lineAssetId)) return 'none';
    return lineCategoryId !== null && lineCategoryId === fuelCategoryId ? 'fill' : 'odometer';
  }

  function readLitres(state: FuelState): number | null {
    const value = parseAmount(state.litresText);
    return value === null ? null : value / 100;
  }

  function readOdometer(state: FuelState): number | null {
    const value = parseAmount(state.odometerText);
    return value === null ? null : value / 100;
  }

  function fuelError(state: FuelState, mode: FuelMode, amount: number): string {
    if (mode === 'none') return '';
    const litres = mode === 'fill' ? readLitres(state) : null;
    const odometer = readOdometer(state);
    const fullTank = mode === 'fill' && state.fullTank;
    if (litres === null && odometer === null && !fullTank) return '';
    if (litres !== null && (litres <= 0 || litres > 500)) return 'fuel_litres_invalid';
    if (odometer !== null && (!Number.isInteger(odometer) || odometer < 0 || odometer > 2_000_000)) return 'odometer_invalid';
    if (fullTank && litres === null) return 'full_tank_needs_litres';
    if (amount <= 0) return 'fuel_amount_positive';
    return '';
  }

  function fuelFields(state: FuelState, lineCategoryId: number | null, lineAssetId: number | null, id: number | null) {
    if (rule) return {};
    const original = id === null ? undefined : originalLines.get(id);
    if (!vehiclesOn) {
      const changed = !!original && (original.category_id !== lineCategoryId || original.asset_id !== lineAssetId || kind !== 'expense');
      return changed ? { fuel_litres: null, odometer_km: null, full_tank: false } : {};
    }
    const mode = fuelMode(lineCategoryId, lineAssetId);
    return {
      fuel_litres: mode === 'fill' ? readLitres(state) : null,
      odometer_km: mode === 'none' ? null : readOdometer(state),
      full_tank: mode === 'fill' && state.fullTank,
    };
  }

  const pricePerLitre = $derived.by(() => {
    if (splitting || fuelMode(categoryId, assetId) !== 'fill') return '';
    const litres = readLitres(fuel);
    const amount = parseAmount(amountText);
    if (litres === null || litres <= 0 || litres > 500 || amount === null || amount <= 0) return '';
    return money(Math.round(amount / litres), fromAccount?.currency ?? app.baseCurrency, 2);
  });

  const kindCategories = $derived(categoriesFor(assetId, tripId));
  const topCategories = $derived([...kindCategories].sort((a, b) => b.usage - a.usage || a.sort_order - b.sort_order).slice(0, 8));
  const frequent = $derived([...topCategories, ...kindCategories.filter((c) => createdIds.includes(c.id) && !topCategories.includes(c))]);
  const others = $derived(kindCategories.filter((c) => !frequent.some((f) => f.id === c.id)));
  const fromAccount = $derived(accounts.find((a) => a.id === accountId));
  const toAccount = $derived(accounts.find((a) => a.id === toAccountId));
  const needsAmountTo = $derived(kind === 'transfer' && !!fromAccount && !!toAccount && fromAccount.currency !== toAccount.currency);
  const impliedRate = $derived.by(() => {
    const from = parseAmount(amountText);
    const to = parseAmount(amountToText);
    return from && to ? (from / to).toFixed(4) : null;
  });

  $effect(() => {
    const tripList = app.settings.module_trips === '1' || keptTripIds.size > 0 ? api.listTrips(true, today()) : Promise.resolve([]);
    let current = true;
    Promise.all([api.listAccounts(app.month), api.listCategories(), api.listAssets(true), tripList]).then(([a, c, s, tr]) => {
      if (!current) return;
      accounts = a;
      categories = c;
      assets = s;
      trips = tr;
      loaded = true;
      const remembered = Number(localStorage.getItem('last_account'));
      if (preset?.loan) {
        const bank = a.find((x) => x.id === remembered && !x.archived && x.type !== 'loan') ?? a.find((x) => !x.archived && x.type !== 'loan' && !x.paired);
        const bankId = bank?.id ?? null;
        accountId = preset.loan.side === 'from' ? preset.loan.id : bankId;
        if (preset.loan.side !== 'none') toAccountId = preset.loan.side === 'from' ? bankId : preset.loan.id;
        const loanCurrency = a.find((x) => x.id === preset.loan?.id)?.currency;
        if (preset.loan.side === 'to' && bank && loanCurrency && bank.currency !== loanCurrency) {
          amountToText = amountText;
          amountText = '';
        }
        pristine = formState();
      } else if (accountId === null) {
        const fallback = a.find((x) => !x.archived && x.type !== 'loan' && !x.paired) ?? a.find((x) => !x.archived && !x.paired);
        accountId = a.some((x) => x.id === remembered && !x.archived && !x.paired) ? remembered : (fallback?.id ?? null);
      }
    }, (e) => {
      if (current) error = errorText(e);
    }).finally(() => {
      if (current) loadFinished = true;
    });
    descriptionField?.focus();
    return () => {
      current = false;
    };
  });

  $effect(() => {
    if (!propertiesOn) return;
    api.listBillSchedules(null, app.month, today()).then(
      (s) => (schedules = s),
      () => (schedules = []),
    );
  });

  function setKind(next: Kind) {
    if (next === kind) return;
    kind = next;
    categoryId = null;
    if (splitting) lineId = splitLines[0].id;
    splitLines = [];
    error = '';
  }

  let suggestTimer: ReturnType<typeof setTimeout> | undefined;
  function onDescription() {
    clearTimeout(suggestTimer);
    const prefix = description.trim();
    if (prefix.length < 2) {
      suggestions = [];
      return;
    }
    suggestTimer = setTimeout(async () => {
      const found = (await api.suggest(prefix)).filter((s) => s.description !== description && ((!rule && !hasRefunds) || s.kind === kind));
      if (!suggestionsFocused()) return;
      suggestions = found;
      placeSuggestions();
    }, 150);
  }

  let suggestionsBox = $state<HTMLDivElement>();

  function suggestionsFocused(target: EventTarget | null = document.activeElement) {
    return target instanceof Node && (target === descriptionField || (suggestionsBox?.contains(target) ?? false));
  }

  function closeSuggestions() {
    clearTimeout(suggestTimer);
    suggestions = [];
  }

  function onSuggestionsFocusOut(event: FocusEvent) {
    if (!suggestionsFocused(event.relatedTarget)) closeSuggestions();
  }

  function placeSuggestions() {
    if (!descriptionField || suggestions.length === 0) return;
    const box = descriptionField.getBoundingClientRect();
    const below = window.innerHeight - box.bottom - 12;
    const above = box.top - 12;
    const vertical =
      below >= 200 || below >= above ? `top: ${box.bottom + 4}px; max-height: ${below}px;` : `bottom: ${window.innerHeight - box.top + 4}px; max-height: ${above}px;`;
    suggestionsStyle = `${vertical} left: ${box.left}px; width: ${box.width}px;`;
  }

  function applySuggestion(s: Suggestion) {
    description = s.description;
    if (s.kind !== kind) kind = s.kind;
    if (!assetTouched) assetId = assetOptions.some((a) => a.id === s.asset_id && !a.archived) ? s.asset_id : null;
    categoryId = categoriesFor(assetId, tripId).some((c) => c.id === s.category_id) ? s.category_id : null;
    accountId = s.account_id;
    if (!amountText) amountText = amountInput(s.amount);
    suggestions = [];
    descriptionField?.focus();
  }

  function reset() {
    amountText = '';
    amountToText = '';
    description = '';
    lineId = null;
    categoryId = null;
    assetId = null;
    tripId = null;
    increasesValue = false;
    fuel = emptyFuel();
    assetTouched = false;
    splitLines = [];
    repeat = 'none';
    repeatAuto = false;
    repeatUntil = '';
    error = '';
    suggestions = [];
    descriptionField?.focus();
  }

  async function save(addAnother: boolean) {
    if (saving) return;
    error = '';
    const amount = parseAmount(amountText);
    const repeating = repeat !== 'none' && !editing?.recurring_id;
    const mustBePositive = kind === 'transfer' || !!rule || repeating;
    const lineAmounts = splitting ? splitLines.map((l) => parseAmount(l.amountText) ?? 0) : [];
    if (amount === null) {
      error = t('error.amount_required');
      return;
    }
    if (mustBePositive && (amount <= 0 || lineAmounts.some((lineAmount) => lineAmount <= 0))) {
      error = t('error.amount_positive');
      return;
    }
    if (accountId === null) {
      error = t('error.account_required');
      return;
    }
    const fuelProblem = splitting
      ? splitLines.map((l) => fuelError(l.fuel, fuelMode(l.categoryId, l.assetId), parseAmount(l.amountText) ?? 0)).find((code) => code !== '')
      : fuelError(fuel, fuelMode(categoryId, assetId), amount);
    if (fuelProblem) {
      error = t(`error.${fuelProblem}`);
      return;
    }
    const savedId = (id: number | null) => (editing && id !== null ? { id } : {});
    const input = {
      kind,
      date,
      description,
      account_id: accountId,
      to_account_id: kind === 'transfer' ? toAccountId : null,
      amount,
      amount_to: needsAmountTo ? parseAmount(amountToText) : null,
      lines:
        kind === 'transfer'
          ? []
          : splitting
            ? splitLines.map((l) => ({
                ...savedId(l.id),
                amount: parseAmount(l.amountText) ?? 0,
                category_id: l.categoryId,
                asset_id: l.assetId,
                trip_id: l.tripId,
                increases_asset_value: l.increasesValue && canIncreaseValue(l.categoryId, l.assetId),
                ...fuelFields(l.fuel, l.categoryId, l.assetId, editing ? l.id : null),
              }))
            : [
                {
                  ...savedId(lineId),
                  amount,
                  category_id: categoryId,
                  asset_id: assetId,
                  trip_id: tripId,
                  increases_asset_value: increasesValue && canIncreaseValue(categoryId, assetId),
                  ...fuelFields(fuel, categoryId, assetId, editing ? lineId : null),
                },
              ],
    };
    if (splitting && remaining !== 0) {
      error = t('error.lines_sum_mismatch');
      return;
    }
    const until = repeating && repeatUntil ? repeatUntil : null;
    if (until && until < date) {
      error = t('error.end_before_start');
      return;
    }
    const [frequency, interval] = repeat.split('.');
    const focused = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    saving = true;
    try {
      if (rule) {
        const caught = await api.updateRecurringRule(
          rule.id,
          { template: input, frequency: frequency as Frequency, interval: Number(interval), end_date: until, auto_confirm: repeatAuto },
          today(),
        );
        if (caught.created > 0) toast.success(t('recurring.earlier_added', { count: caught.created }));
      } else {
        const id = editing ? await api.updateTransaction(editing.id, input) : await api.createTransaction(input);
        if (repeating) {
          const ruleId = await api.createRecurring(id, frequency as Frequency, Number(interval), repeatAuto, until);
          const caught = await api.catchUpRecurring(ruleId, today());
          if (caught.created > 0) toast.success(t('recurring.earlier_added', { count: caught.created }));
          if (caught.pending > 0) toast.info(t('recurring.earlier_pending', { count: caught.pending }));
        }
      }
      localStorage.setItem('last_account', String(accountId));
      refresh();
      if (addAnother && !editing && !rule) reset();
      else closeQuickAdd();
    } catch (e) {
      error = errorText(e);
    } finally {
      saving = false;
    }
    if (!error) return;
    await tick();
    keepFocusInDialog(focused);
  }

  function keepFocusInDialog(preferred: HTMLElement | null) {
    if (!dialog || dialog.contains(document.activeElement)) return;
    if (preferred?.isConnected && dialog.contains(preferred)) preferred.focus();
    else descriptionField?.focus();
  }

  async function removeRule() {
    if (!rule) return;
    const confirmed = await ask({ title: t('confirm.delete_recurring_title'), message: t('confirm.delete_recurring_message'), names: { name: rule.description || rule.category_name || t(`kind.${rule.kind}`) }, confirmLabel: t('common.delete'), danger: true });
    if (!confirmed) return;
    try {
      await api.deleteRecurring(rule.id);
      refresh();
      closeQuickAdd();
    } catch (e) {
      error = errorText(e);
    }
  }

  async function removeTransaction() {
    if (!editing || saving) return;
    error = '';
    try {
      const refunds = editing.kind === 'expense' ? await api.purchaseRefunds(editing.id) : [];
      const refunded = money(refunds.reduce((sum, refund) => sum + refund.amount, 0), editing.currency);
      const message = refunds.length > 0 ? t('confirm.delete_refunded_message', { count: refunds.length, amount: refunded }) : undefined;
      if (app.quickAdd.editing?.id !== editing.id) return;
      if (!(await ask({ title: t('confirm.delete_transaction_title'), message, confirmLabel: t('common.delete'), danger: true }))) return;
      const token = await api.deleteTransaction(editing.id);
      forgetOpener();
      refresh();
      closeQuickAdd();
      toastDeleted(t('tx.deleted_done'), token);
    } catch (e) {
      error = errorText(e);
    }
  }

  function assetLabel(asset: Asset) {
    if (isInvestment(asset)) return asset.name;
    if (isVehicle(asset)) return asset.archived ? t('tx.vehicle_archived', { name: asset.name }) : asset.name;
    return asset.archived ? t(asset.disposal === 'sold' ? 'tx.asset_sold' : 'tx.asset_handed_over', { name: asset.name }) : asset.name;
  }

  function onWindowKeydown(event: KeyboardEvent) {
    if (event.key === 'Escape') {
      event.preventDefault();
      if (suggestions.length > 0) closeSuggestions();
      else closeQuickAdd();
    } else if (event.key === 'Enter' && !event.isComposing) {
      const addAnother = event.ctrlKey || event.metaKey;
      if (!addAnother && !enterSavesFrom(event.target)) return;
      event.preventDefault();
      save(addAnother);
    }
  }

  async function createdCategory(category: Category) {
    categories = [...categories, category];
    createdIds = [...createdIds, category.id];
    categoryId = category.id;
    await tick();
    dialog?.querySelector<HTMLButtonElement>('.chips .chip[aria-pressed="true"]')?.focus();
  }

  async function createdLineCategory(index: number, category: Category) {
    categories = [...categories, category];
    splitLines[index].categoryId = category.id;
    await tick();
    dialog?.querySelectorAll<HTMLSelectElement>('.split-row .line-category')[index]?.focus();
  }
</script>

{#snippet fuelRow(state: FuelState, mode: FuelMode, n: number | null)}
  <div class="fuel-row" class:line-fuel={n !== null} class:fill={mode === 'fill'}>
    {#if mode === 'fill'}
      <label class="field">
        {#if n === null}{t('tx.litres')}{/if}
        <span class="unit-input">
          <input class="input num" aria-label={n === null ? undefined : t('tx.line_litres', { n })} bind:value={state.litresText} use:amountMask inputmode="decimal" autocomplete="off" />
          <span class="unit" aria-hidden="true">l</span>
        </span>
      </label>
    {/if}
    <label class="field">
      {#if n === null}{t('tx.odometer')}{/if}
      <span class="unit-input">
        <input class="input num" aria-label={n === null ? undefined : t('tx.line_odometer', { n })} bind:value={state.odometerText} use:amountMask={{ decimals: 0 }} inputmode="numeric" autocomplete="off" />
        <span class="unit" aria-hidden="true">km</span>
      </span>
    </label>
    {#if mode === 'fill'}
      <label class="check">
        <input type="checkbox" aria-label={n === null ? undefined : t('tx.line_full_tank', { n })} bind:checked={state.fullTank} />
        <span aria-hidden={n !== null}>{t('tx.full_tank')}</span>
      </label>
    {/if}
  </div>
{/snippet}

{#snippet assetChoices()}
  <option value="">{t(assetNoneKey)}</option>
  {#if assetGroups}
    {#each assetGroupList as group (group.key)}
      <optgroup label={t(group.key)}>
        {#each group.items as option (option.value)}<option value={option.value}>{option.label}</option>{/each}
      </optgroup>
    {/each}
  {:else}
    {#each assetGroupList.flatMap((group) => group.items) as option (option.value)}<option value={option.value}>{option.label}</option>{/each}
  {/if}
{/snippet}

<svelte:window onresize={placeSuggestions} onkeydown={onWindowKeydown} />

<div class="scrim" role="presentation" {...closeOnBackdrop(closeQuickAdd)}>
  <div class="dialog" bind:this={dialog} role="dialog" aria-modal="true" aria-label={title} tabindex="-1">
    <div class="head">
      <h2>{title}</h2>
      {#if error}<p class="error save-error" role="alert">{error}</p>{/if}
      <button class="btn icon ghost" type="button" aria-label={t('common.close')} title="Esc" onclick={closeQuickAdd}><Icon name="close" size={18} stroke={2} /></button>
    </div>

    <div class="body" onscroll={placeSuggestions}>
      <div class="segmented" role="tablist" aria-label={t('tx.kind')}>
        {#each ['expense', 'income', 'transfer'] as const as option (option)}
          <button type="button" role="tab" aria-selected={kind === option} disabled={(!!rule || hasRefunds) && option !== kind} title={hasRefunds && option !== kind ? t('error.refund_kind_locked') : undefined} onclick={() => setKind(option)}>{t(`kind.${option}`)}</button>
        {/each}
      </div>

      <div class="columns" class:splitting>
        <div class="column">
          {#if savedExpense && (savedExpense.amount > 0 || hasRefunds) && (!savedExpense.repayment_booking || hasRefunds)}
            <div class="refund-banner">
              {#if !savedExpense.repayment_booking}
                <button class="refund-button" type="button" disabled={refundBlocked !== ''} aria-describedby={refundBlocked ? 'refund-blocked' : undefined} onclick={() => openRefunds(openRefundForm)}>
                  <Icon name="refund" size={18} stroke={2.2} />
                  <span class="refund-label">
                    {t('refund.action')}
                    {#if refundBlocked}<small id="refund-blocked" aria-hidden="true">{t(refundBlocked)}</small>{/if}
                  </span>
                </button>
              {/if}
              {#if hasRefunds}
                <button class="refunded-button num" type="button" onclick={() => openRefunds((id) => openRefundDetails(id, null, true))}>{t('refund.done_of', { refunded: money(savedExpense.refunded, savedExpense.currency), amount: money(savedExpense.amount, savedExpense.currency) })}</button>
              {/if}
            </div>
          {/if}
          <label class="field">
            {t('tx.description')}
            <input class="input" bind:this={descriptionField} bind:value={description} oninput={onDescription} onfocusout={onSuggestionsFocusOut} autocomplete="off" />
          </label>
          {#if suggestions.length > 0}
            <div class="suggestions" style={suggestionsStyle} bind:this={suggestionsBox} onfocusout={onSuggestionsFocusOut}>
              {#each suggestions as s (s.description)}
                <button type="button" onmousedown={(event) => event.preventDefault()} onclick={() => applySuggestion(s)}>{s.description}</button>
              {/each}
            </div>
          {/if}

          {#if kind !== 'transfer' && splitting}
            <div class="field split">
              <div class="field-head">
                {t('tx.category')}
                {#if !unsplitBlocked}<button class="link" type="button" onclick={stopSplit}>{t('tx.unsplit')}</button>{/if}
              </div>
              <div class="split-lines" bind:this={splitList}>
                {#each splitLines as line, i (i)}
                  <div class="split-row" class:with-asset={showAssets}>
                    {#if showAssets}
                      <select class="input" aria-label={t(lineAssetKey, { n: i + 1 })} value={targetValue(line.assetId, line.tripId)} onchange={(e) => onLineAssetChange(i, e.currentTarget.value)}>
                        {@render assetChoices()}
                      </select>
                    {/if}
                    <div class="line-category-cell">
                      {#if !lineAdding[i]}
                        <select class="input line-category" aria-label={t('tx.line_category', { n: i + 1 })} bind:value={line.categoryId}>
                          <option value={null}>–</option>
                          {#each categoriesFor(line.assetId, line.tripId) as category (category.id)}<option value={category.id}>{category.name}</option>{/each}
                        </select>
                      {/if}
                      <NewCategory kind={kind === 'income' ? 'income' : 'expense'} scope={lineScope(kind, line.assetId, vehicleIds, line.tripId)} chip={false} bind:adding={lineAdding[i]} oncreated={(category) => createdLineCategory(i, category)} />
                    </div>
                    <input class="input num" aria-label={t('tx.line_amount', { n: i + 1 })} bind:value={line.amountText} use:amountMask={{ signed: !rule }} inputmode="decimal" autocomplete="off" />
                    <button class="btn icon ghost" type="button" aria-label={t('tx.remove_line', { n: i + 1 })} disabled={isRefunded(line.id)} title={isRefunded(line.id) ? t('refund.line_locked') : undefined} onclick={() => removeLine(i)}><Icon name="close" size={16} /></button>
                    {#if showAssets && canIncreaseValue(line.categoryId, line.assetId)}
                      <label class="check line-check">
                        <input type="checkbox" aria-label={t('tx.line_increases_value', { n: i + 1 })} bind:checked={line.increasesValue} />
                        <span aria-hidden="true">{t('tx.increases_value')}</span>
                      </label>
                    {/if}
                    {#if fuelMode(line.categoryId, line.assetId) !== 'none'}
                      {@render fuelRow(line.fuel, fuelMode(line.categoryId, line.assetId), i + 1)}
                    {/if}
                  </div>
                {/each}
              </div>
              {#if removalBlocked}<p class="hint">{t('refund.line_locked')}</p>{/if}
              <div class="field-head">
                <span class="num" class:expense={remaining !== 0}>{t('tx.remaining', { amount: amountInput(remaining) })}</span>
                <button class="link" type="button" onclick={addLine}>+ {t('tx.add_line')}</button>
              </div>
            </div>
          {:else if kind !== 'transfer'}
            {#if showAssets}
              <label class="field">
                {t(assetLabelKey)}
                <select class="input" value={targetValue(assetId, tripId)} onchange={(e) => onAssetChange(e.currentTarget.value)}>
                  {@render assetChoices()}
                </select>
              </label>
            {/if}
            <div class="field">
              <div class="field-head">
                {t('tx.recent_categories')}
                <button class="link" type="button" onclick={startSplit}>{t('tx.split_link')}</button>
              </div>
              <div class="chips">
                {#each frequent as category (category.id)}
                  <button class="chip" type="button" aria-pressed={categoryId === category.id} onclick={() => (categoryId = category.id)}>{category.name}</button>
                {/each}
                <NewCategory kind={kind === 'income' ? 'income' : 'expense'} scope={lineScope(kind, assetId, vehicleIds, tripId)} oncreated={createdCategory} />
                {#if others.length > 0}
                  <select
                    class="input more"
                    class:chosen={others.some((c) => c.id === categoryId)}
                    aria-label={t('tx.more_categories')}
                    value={others.some((c) => c.id === categoryId) ? categoryId : ''}
                    onchange={(e) => (categoryId = Number(e.currentTarget.value) || null)}
                  >
                    <option value="">{t('tx.more_categories')}</option>
                    {#each others as category (category.id)}
                      <option value={category.id}>{category.name}</option>
                    {/each}
                  </select>
                {/if}
              </div>
            </div>
            {#if fuelMode(categoryId, assetId) !== 'none'}
              {@render fuelRow(fuel, fuelMode(categoryId, assetId), null)}
            {/if}
            {#if showAssets && canIncreaseValue(categoryId, assetId)}
              <label class="check">
                <input type="checkbox" aria-describedby="increases-value-hint" bind:checked={increasesValue} />
                <span>{t('tx.increases_value')} <small class="hint" id="increases-value-hint" aria-hidden="true">{t('tx.increases_value_hint')}</small></span>
              </label>
            {/if}
          {/if}

          {#if rule}<p class="hint">{t('recurring.edit_note')}</p>{/if}
        </div>

        <div class="column">
          {#if loaded && usable.length === 0}
            <p class="error">{t('tx.no_accounts')}</p>
          {/if}

          <div class="row">
            <label class="field">
              {kind === 'income' ? t('tx.to_account') : t('tx.from_account')}
              <select class="input" bind:value={accountId} onchange={() => (accountTouched = true)}>
                {#each fromAccounts as account (account.id)}
                  <option value={account.id}>{targetName(account)} · {account.currency}</option>
                {/each}
              </select>
            </label>
            {#if kind === 'transfer'}
              <label class="field">
                {t('tx.to_account')}
                <select class="input" bind:value={toAccountId}>
                  <option value={null}>–</option>
                  {#if toGroups.investments.length > 0}
                    <optgroup label={t('tx.group_accounts')}>
                      {#each toGroups.accounts as account (account.id)}<option value={account.id}>{account.name} · {account.currency}</option>{/each}
                    </optgroup>
                    <optgroup label={t('tx.group_investments')}>
                      {#each toGroups.investments as account (account.id)}<option value={account.id}>{targetName(account)} · {account.currency}</option>{/each}
                    </optgroup>
                  {:else}
                    {#each toGroups.accounts as account (account.id)}<option value={account.id}>{account.name} · {account.currency}</option>{/each}
                  {/if}
                </select>
              </label>
            {/if}
            <label class="field">
              {rule ? t('recurring.start_date') : t('tx.date')}
              <input class="input" type="date" bind:value={date} />
            </label>
            {#if !editing?.recurring_id}
              <label class="field">
                {t('tx.repeat')}
                <select class="input" bind:value={repeat}>
                  {#each repeatOptions as option (option)}<option value={option}>{t(`repeat.${option}`)}</option>{/each}
                </select>
              </label>
              {#if repeat !== 'none'}
                <label class="field">
                  {t('tx.repeat_until')}
                  <input class="input" type="date" min={date} bind:value={repeatUntil} />
                </label>
              {/if}
            {/if}
          </div>

          {#if editing?.recurring_id}
            <p class="hint">{t('tx.recurring_note')}</p>
          {:else if repeat !== 'none'}
            <label class="check" title={t('tx.repeat_auto_hint')}>
              <input type="checkbox" bind:checked={repeatAuto} />
              <span>{t('tx.repeat_auto')} <small class="hint">{t('tx.repeat_auto_hint')}</small></span>
            </label>
            {#if paidBills.length > 0}
              <p class="hint pays-bill" role="status" title={billNames(paidBills)}>{t('tx.repeat_pays_bill', { bills: paidBillsText })}</p>
            {/if}
          {/if}

          <label class="amount" class:income={kind === 'income'} class:expense={kind === 'expense'}>
            <span class="sr">{t('tx.amount')}</span>
            <input bind:this={amountField} bind:value={amountText} use:amountMask={{ signed: kind !== 'transfer' && !rule }} inputmode="decimal" placeholder="0,00" autocomplete="off" />
            <span class="currency">{fromAccount?.currency ?? app.baseCurrency}</span>
          </label>
          {#if pricePerLitre}<p class="hint price-per-litre num">{t('tx.price_per_litre', { price: pricePerLitre })}</p>{/if}

          {#if needsAmountTo}
            <label class="field amount-to">
              <span>
                {t('tx.amount_to', { currency: toAccount?.currency ?? '' })}
                {#if impliedRate}<span class="hint num">{t('tx.implied_rate', { rate: impliedRate })}</span>{/if}
              </span>
              <input class="input num" bind:value={amountToText} use:amountMask inputmode="decimal" autocomplete="off" />
            </label>
          {/if}
        </div>
      </div>
    </div>

    <div class="foot" data-dialog-footer={loadFinished ? '' : undefined}>
      {#if editing}<BankDataButton load={api.transactionBankData} id={editing.id} />{/if}
      <div class="actions">
        {#if rule}
          <button class="btn danger" type="button" onclick={removeRule}><Icon name="trash" size={16} />{t('common.delete')}</button>
        {:else if editing}
          <button class="btn danger" type="button" onclick={removeTransaction}><Icon name="trash" size={16} />{t('common.delete')}</button>
        {:else}
          <button class="btn" type="button" aria-keyshortcuts="Control+Enter" onclick={() => save(true)}>{t('tx.save_next')} <span class="key" aria-hidden="true">(Ctrl+Enter)</span></button>
        {/if}
        <SaveButton type="button" onclick={() => save(false)} disabled={saving} />
      </div>
    </div>
  </div>
</div>

<style>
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
    padding: 12px;
  }

  .dialog {
    width: 1040px;
    max-width: 100%;
    max-height: 100%;
    min-height: 0;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--radius);
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  .head {
    flex: none;
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 16px;
    padding: 8px 16px 4px 24px;
  }

  .head .btn {
    flex: none;
  }

  .head h2 {
    flex: none;
    font-size: 18px;
    font-weight: 700;
  }

  .body {
    flex: 1 1 auto;
    min-height: 0;
    overflow-y: auto;
    padding: 4px 24px 10px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .body > .segmented {
    flex: none;
  }

  .columns {
    flex: 1 1 auto;
    min-height: 0;
    display: grid;
    grid-template-columns: minmax(0, 1.35fr) minmax(0, 1fr);
    grid-template-rows: minmax(0, 1fr);
    gap: 24px;
  }

  .columns.splitting {
    grid-template-columns: minmax(0, 1.5fr) minmax(0, 1fr);
  }

  .columns select.input {
    padding: 0 4px 0 8px;
  }

  .columns select.more {
    padding-right: 0;
  }

  .column {
    min-width: 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .column > * {
    flex: none;
  }

  .column > .split {
    flex: 0 1 auto;
    min-height: 0;
  }

  .split-lines {
    min-height: 0;
    margin: -3px -3px 0;
    padding: 3px;
    overflow-y: auto;
    scrollbar-width: thin;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .refund-banner {
    display: flex;
    align-items: flex-end;
    gap: 8px;
    height: calc(1lh + 46px);
    font-size: 12px;
  }

  .refund-banner button {
    height: 40px;
    min-width: 0;
    border-radius: var(--radius-s);
    font-weight: 700;
    cursor: pointer;
  }

  .refund-banner button:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }

  .refund-button {
    flex: 1 0 auto;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    padding: 0 12px;
    border: 1px solid var(--accent);
    background: var(--accent);
    color: var(--on-accent);
    font-size: 15px;
  }

  .refund-button:disabled {
    border: 1px dashed var(--muted);
    background: var(--surface-2);
    color: var(--muted);
    cursor: not-allowed;
  }

  .refund-label {
    display: flex;
    flex-direction: column;
    line-height: 1.2;
    text-align: left;
  }

  .refund-label small {
    white-space: nowrap;
    font-size: 11px;
    font-weight: 600;
  }

  .refunded-button {
    flex: 1 1 auto;
    padding: 0 10px;
    border: 1px solid var(--accent);
    background: var(--accent-soft);
    color: var(--accent-ink);
    font-size: 13px;
    line-height: 1.2;
  }

  .foot {
    flex: none;
    display: flex;
    justify-content: flex-end;
    align-items: center;
    gap: 12px;
    padding: 10px 24px;
    border-top: 1px solid var(--line);
  }

  .key {
    font-weight: 500;
    opacity: 0.75;
  }

  .actions {
    flex: none;
    display: flex;
    gap: 8px;
  }

  .amount {
    display: flex;
    align-items: baseline;
    justify-content: center;
    gap: 8px;
    padding: 0 0 2px;
    border-bottom: 2px solid var(--line);
  }

  .amount.income {
    border-color: var(--income);
  }

  .amount.expense {
    border-color: var(--expense);
  }

  .amount input {
    flex: 1;
    min-width: 0;
    border: 0;
    outline: 0;
    background: transparent;
    text-align: right;
    font-size: 32px;
    font-weight: 700;
    font-variant-numeric: tabular-nums;
  }

  .amount.income input {
    color: var(--income);
  }

  .amount.expense input {
    color: var(--expense);
  }

  .currency {
    font-size: 18px;
    font-weight: 600;
    color: var(--muted);
  }

  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip: rect(0 0 0 0);
  }

  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }

  .chips .chip {
    max-width: calc((100% - 13px) / 3);
    height: auto;
    min-height: 32px;
    padding: 1px 12px;
    line-height: 1.2;
    overflow-wrap: anywhere;
  }

  .more {
    flex: 1 1 calc((100% - 13px) / 3);
    width: auto;
    min-width: 0;
    max-width: 260px;
    height: 32px;
    border-radius: 999px;
    font-size: 13px;
  }

  .more.chosen {
    background: var(--accent);
    border-color: var(--accent);
    color: var(--on-accent);
    font-weight: 600;
  }

  .more option {
    background: var(--surface);
    color: var(--ink);
  }

  .row {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 12px;
  }

  .amount-to {
    flex-direction: row;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }

  .amount-to .input {
    flex: none;
    width: 140px;
    text-align: right;
  }

  .amount-to .hint {
    display: block;
    margin-top: 2px;
  }

  .field-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 8px;
  }

  .link {
    border: 0;
    background: transparent;
    padding: 0;
    color: var(--accent-ink);
    font-weight: 600;
    font-size: 12px;
    cursor: pointer;
    text-decoration: underline;
  }

  .split-row {
    flex: none;
    display: grid;
    grid-template-columns: minmax(0, 1fr) 130px 40px;
    gap: 8px;
  }

  .split-row.with-asset {
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr) 108px 32px;
  }

  .line-category-cell {
    display: flex;
    gap: 6px;
    align-items: center;
    min-width: 0;
  }

  .line-category-cell .line-category {
    flex: 1 1 auto;
    min-width: 0;
  }

  .line-category-cell :global(.new-category) {
    flex: 1 1 auto;
  }

  .line-category-cell :global(.new-category .input) {
    flex: 1 1 auto;
    width: auto;
  }

  .split-row input.num {
    padding: 0 8px;
  }

  .split-row .btn.icon {
    width: 100%;
  }

  .fuel-row {
    display: grid;
    grid-template-columns: minmax(0, 220px);
    gap: 8px;
    align-items: end;
  }

  .fuel-row.fill {
    grid-template-columns: minmax(0, 1fr) minmax(0, 1.2fr) auto;
  }

  .fuel-row .check {
    min-height: 40px;
  }

  .line-fuel {
    grid-column: 1 / -1;
  }

  .line-fuel .input {
    height: 34px;
  }

  .line-fuel .check {
    min-height: 34px;
    font-size: 12px;
  }

  .unit-input {
    position: relative;
    display: block;
  }

  .unit-input .input {
    width: 100%;
    padding-right: 36px;
  }

  .unit {
    position: absolute;
    right: 12px;
    top: 50%;
    transform: translateY(-50%);
    font-size: 13px;
    color: var(--muted);
    pointer-events: none;
  }

  .price-per-litre {
    margin: 0;
  }

  .line-check {
    grid-column: 1 / -1;
    font-size: 12px;
  }

  .check {
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: 13px;
    font-weight: 600;
  }

  .check input {
    flex: none;
    width: 18px;
    height: 18px;
    margin: 0;
    accent-color: var(--accent);
  }

  .suggestions {
    position: fixed;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--radius-s);
    display: flex;
    flex-direction: column;
    z-index: 60;
    overflow-y: auto;
  }

  .suggestions button {
    flex: none;
    text-align: left;
    padding: 10px 12px;
    border: 0;
    background: transparent;
    cursor: pointer;
    font-weight: 500;
  }

  .suggestions button:hover {
    background: var(--surface-2);
  }

  .error {
    margin: 0;
    overflow-wrap: anywhere;
  }

  .save-error {
    flex: 0 1 auto;
    min-width: 0;
    margin-left: auto;
    padding: 2px 12px;
    border-radius: var(--radius-s);
    background: var(--warn-bg);
    color: var(--warn-fg);
    font-weight: 600;
    line-height: 1.35;
  }

  .hint {
    margin: 0;
    font-size: 12px;
    color: var(--muted);
    font-weight: 500;
  }

  .pays-bill {
    color: var(--accent-ink);
  }

  .segmented button:disabled {
    opacity: 0.45;
    cursor: default;
  }

</style>
