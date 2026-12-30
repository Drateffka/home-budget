<script lang="ts">
  import type { BankImport, BankImportCategory, BankImportFileCheck, BankImportGroup, BankImportNumber, BankImportOpening } from '$lib/api';
  import { goto } from '$app/navigation';
  import type { BankImportReview } from '$lib/bankImport.svelte';
  import { dateLabel, money, shortNumber as shortLastFour } from '$lib/format';
  import { tick, untrack } from 'svelte';
  import { intlLocale, t } from '$lib/i18n/index.svelte';
  import { openingDateHref } from '$lib/importReview';
  import Icon from './Icon.svelte';

  let { review }: { review: BankImportReview } = $props();

  type ImportAccount = BankImport['accounts'][number];

  const unchosen = '';
  const skip = 'skip';

  const bankCategories = $derived(review.view.review?.bank_categories ?? []);
  const openings = $derived(review.view.review?.openings ?? []);
  const fileChecks = $derived((review.view.review?.file_checks ?? []).filter((check) => check.difference !== 0));
  const undecidedCategories = $derived(bankCategories.filter((category) => category.choice === null).length);
  const accountsWarning = $derived(openings.some((opening) => opening.problem !== null) || fileChecks.length > 0);
  const hasTabs = $derived(bankCategories.length > 0);
  const expenseCategories = $derived(
    [...review.lists.categories.values()].filter((category) => category.kind === 'expense' && !category.archived && ['general', 'property', 'vehicle'].includes(category.scope)),
  );

  const answered = $derived(allLinked(review.view) && undecidedCategories === 0);

  let collapsed = $state(untrack(() => answered));
  let tab = $state<'accounts' | 'categories'>(untrack(() => (allLinked(review.view) && undecidedCategories > 0 ? 'categories' : 'accounts')));
  let wasAnswered = untrack(() => answered);

  const shownTab = $derived(hasTabs ? tab : 'accounts');
  const view = $derived(review.view);
  const groups = $derived(view.groups.filter((group) => group.rows > 0));
  const disabled = $derived(review.saving);
  const inlineOpenings = $derived(!collapsed && shownTab === 'accounts' ? new Set(view.numbers.map((number) => number.account_id)) : new Set<number | null>());
  const separateOpenings = $derived(openings.filter((opening) => !inlineOpenings.has(opening.account_id)));

  $effect(() => {
    if (answered === wasAnswered) return;
    wasAnswered = answered;
    collapsed = answered;
  });

  $effect(() => {
    const request = review.numberRequest;
    if (request) void focusNumber(request.numberId);
  });

  async function focusNumber(numberId: number) {
    review.numberRequest = null;
    tab = 'accounts';
    collapsed = false;
    await tick();
    const select = document.getElementById(`import-number-select-${numberId}`);
    select?.scrollIntoView({ block: 'nearest' });
    select?.focus();
  }

  function allLinked({ numbers, groups }: BankImport): boolean {
    const numbersLinked = numbers.every((number) => number.locked);
    return numbers.length > 0 && numbersLinked && groups.every((group) => group.rows === 0 || group.account_id !== null);
  }

  function shortNumber(number: BankImportNumber): string {
    return shortLastFour(number.last_four);
  }

  function inCurrency(number: BankImportNumber, account: ImportAccount): boolean {
    return number.currencies.length === 0 || number.currencies.includes(account.currency);
  }

  function hasAccountInCurrency(number: BankImportNumber): boolean {
    return number.currencies.length === 0 || view.accounts.some((account) => inCurrency(number, account));
  }

  function chosenFor(number: BankImportNumber, account: ImportAccount): BankImportNumber | undefined {
    return view.numbers.find((other) => other.id !== number.id && other.pending && other.status === 'linked' && other.account_id === account.id);
  }

  function isTaken(number: BankImportNumber, account: ImportAccount): boolean {
    return account.last_four !== null && account.id !== number.account_id;
  }

  function accountLabel(number: BankImportNumber, account: ImportAccount): string {
    if (!inCurrency(number, account)) return t('import.accounts.other_currency', { name: account.name });
    const other = chosenFor(number, account);
    if (other) return t('import.numbers.chosen_for', { name: account.name, number: shortNumber(other) });
    if (isTaken(number, account)) return t('import.accounts.has_number', { number: shortLastFour(account.last_four ?? ''), name: account.name });
    return account.name;
  }

  function numberValue(number: BankImportNumber): string {
    if (review.requestedNumbers.has(number.id)) {
      const requested = review.requestedNumbers.get(number.id);
      return requested === null ? skip : String(requested);
    }
    if (number.status === 'skipped') return skip;
    return number.status === 'linked' && number.account_id !== null ? String(number.account_id) : unchosen;
  }

  function groupValue(group: BankImportGroup): string {
    const accountId = review.requestedGroups.get(group.id) ?? group.account_id;
    return accountId === null ? unchosen : String(accountId);
  }

  function chooseNumber(number: BankImportNumber, value: string) {
    review.chooseNumber(number.id, value === skip ? null : Number(value));
  }

  function rowsOf(number: BankImportNumber) {
    return review.rows.filter((row) => row.number_id === number.id);
  }

  function missingOf(number: BankImportNumber): number {
    return rowsOf(number).filter((row) => review.missing.has(row.id)).length;
  }

  function openingDate(number: BankImportNumber): string {
    const date = view.accounts.find((account) => account.id === number.account_id)?.opening_date;
    return date ? dateLabel(date) : '';
  }

  function colorStyle(number: BankImportNumber): string {
    const color = review.colorOf(number.id);
    return color === null ? '' : `--chip-bar: var(--number-${color}); --chip-tint: var(--number-${color}-tint)`;
  }

  function groupAccounts(group: BankImportGroup): ImportAccount[] {
    const linked = view.numbers.filter((number) => group.number_ids.includes(number.id) && number.status === 'linked').map((number) => number.account_id);
    return view.accounts.filter((account) => linked.includes(account.id));
  }

  function groupNumbers(group: BankImportGroup): BankImportNumber[] {
    return view.numbers.filter((number) => group.number_ids.includes(number.id));
  }

  function showTab(shown: 'accounts' | 'categories') {
    tab = shown;
    collapsed = false;
  }

  function checkText(check: BankImportFileCheck): string {
    const account = view.accounts.find((option) => option.id === check.account_id);
    const currency = account?.currency ?? view.numbers[check.number_id]?.currencies[0] ?? '';
    return t('import.opening.file_check', { name: account?.name ?? check.file, amount: money(Math.abs(check.difference), currency) });
  }

  function openingText(opening: BankImportOpening): string {
    const set = t('import.opening.set', { balance: money(opening.balance ?? 0, opening.currency), date: dateLabel(opening.date ?? '') });
    if (opening.current_balance === 0) return set;
    return `${set} · ${t('import.opening.now', { balance: money(opening.current_balance, opening.currency), date: dateLabel(opening.current_date) })}`;
  }

  function conflictText(opening: BankImportOpening): string {
    const balances = new Intl.ListFormat(intlLocale(), { type: 'conjunction' }).format(opening.conflict_balances.map((balance) => money(balance, opening.currency)));
    return t('import.opening.conflict', { date: dateLabel(opening.date ?? ''), balances });
  }

  function categoryValue(category: BankImportCategory): string {
    if (category.choice === null) return unchosen;
    return category.choice.choice === 'category' ? String(category.choice.category_id) : category.choice.choice;
  }

  function chooseCategory(category: BankImportCategory, value: string) {
    if (value === 'create' || value === 'each') review.chooseBankCategory(category.name_key, { choice: value });
    else review.chooseBankCategory(category.name_key, { choice: 'category', category_id: Number(value) });
  }

  function openingOf(number: BankImportNumber): BankImportOpening | undefined {
    return number.account_id === null ? undefined : openings.find((opening) => opening.account_id === number.account_id);
  }

  function chipLabel(number: BankImportNumber): string {
    return t('import.numbers.chip', { number: shortNumber(number), count: number.rows });
  }
</script>

{#snippet chip(label: string, shown: boolean, style: string, labelId: string | undefined, toggle: () => void)}
  <button class="chip" type="button" {style} aria-pressed={shown} aria-label={t('import.numbers.show_rows', { number: label })} title={t('import.numbers.show_rows', { number: label })} onclick={toggle}>
    <span id={labelId}>{label}</span>
  </button>
{/snippet}

{#snippet openingLine(opening: BankImportOpening)}
  {#if opening.balance !== null}
    <label class="line opening">
      <input type="checkbox" checked={opening.chosen} {disabled} onchange={(e) => review.chooseOpening(opening.account_id, e.currentTarget.checked)} />
      <span><strong>{opening.account_name}:</strong> {openingText(opening)}</span>
    </label>
  {:else}
    <p class="line warn"><strong>{opening.account_name}:</strong> {conflictText(opening)}</p>
  {/if}
{/snippet}

<section class="card numbers" aria-labelledby={hasTabs ? undefined : 'import-numbers-title'} aria-label={hasTabs ? t('import.numbers.title') : undefined}>
  <div class="head">
    {#if hasTabs}
      <div class="tabs" role="tablist">
        <button type="button" role="tab" aria-selected={shownTab === 'accounts'} onclick={() => showTab('accounts')}>
          {t('import.numbers.title')}{#if accountsWarning}<span class="badge">!</span>{/if}
        </button>
        <button type="button" role="tab" aria-selected={shownTab === 'categories'} onclick={() => showTab('categories')}>
          {t('import.bank_categories.title')}{#if undecidedCategories > 0}<span class="badge">{undecidedCategories}</span>{/if}
        </button>
      </div>
    {:else}
      <h2 id="import-numbers-title">{t('import.numbers.title')}</h2>
    {/if}
    {#if collapsed && shownTab === 'accounts'}
      <ul class="chips">
        {#each view.numbers as number (number.id)}
          <li>
            {@render chip(chipLabel(number), !review.hiddenNumbers.has(number.id), colorStyle(number), undefined, () => review.showNumberRows(number.id, review.hiddenNumbers.has(number.id)))}
            {#if number.account_name}<span class="chip-name" title={number.account_name}>{number.account_name}</span>{/if}
          </li>
        {/each}
        {#each groups as group (group.id)}
          <li>{@render chip(t('import.numbers.group', { count: group.rows }), !review.hiddenGroups.has(group.id), '', undefined, () => review.showGroupRows(group.id, review.hiddenGroups.has(group.id)))}</li>
        {/each}
      </ul>
    {/if}
    <button class="btn ghost collapse" type="button" aria-expanded={!collapsed} onclick={() => (collapsed = !collapsed)}>
      <Icon name="chevron-down" size={16} stroke={2} />
      {t(collapsed ? 'import.numbers.expand' : 'import.numbers.collapse')}
    </button>
  </div>
  {#if separateOpenings.length > 0 || fileChecks.length > 0}
    <div class="lines openings">
      {#each fileChecks as check (check.file)}<p class="line warn">{checkText(check)}</p>{/each}
      {#each separateOpenings as opening (opening.account_id)}{@render openingLine(opening)}{/each}
    </div>
  {/if}
  {#if !collapsed && shownTab === 'categories'}
    <ul class="entries">
      {#each bankCategories as category, index (category.name_key)}
        <li class="category" class:needed={category.choice === null}>
          <span class="name" id="import-bank-category-{index}" title={category.name}>{category.name}</span>
          <span class="count">{category.rows}</span>
          <select
            class="input"
            aria-labelledby="import-bank-category-{index}"
            aria-invalid={category.choice === null}
            {disabled}
            value={categoryValue(category)}
            onchange={(e) => chooseCategory(category, e.currentTarget.value)}
          >
            <option value={unchosen} disabled>{t('import.accounts.choose')}</option>
            <option value="create">{t('import.bank_categories.create', { name: category.name })}</option>
            {#each expenseCategories as option (option.id)}<option value={String(option.id)}>{option.name}</option>{/each}
            <option value="each">{t('import.bank_categories.each')}</option>
          </select>
        </li>
      {/each}
    </ul>
  {:else if !collapsed}
    <ul class="entries">
      {#each view.numbers as number (number.id)}
        {@const rowsShown = !review.hiddenNumbers.has(number.id)}
        {@const opening = openingOf(number)}
        <li class="entry" class:needed={number.status === 'new'} aria-labelledby="import-number-{number.id}">
          {@render chip(chipLabel(number), rowsShown, colorStyle(number), `import-number-${number.id}`, () => review.showNumberRows(number.id, !rowsShown))}
          {#if number.status === 'archived'}
            <p class="line">{t('import.numbers.archived', { name: number.account_name ?? '' })}</p>
          {:else if number.locked}
            <span class="saved" data-tooltip={t('import.numbers.saved_hint')}>
              <select class="input" aria-labelledby="import-number-{number.id}" disabled value={numberValue(number)}>
                <option value={numberValue(number)}>{number.status === 'skipped' ? t('import.accounts.skip') : number.account_name}</option>
              </select>
            </span>
          {:else}
            <select
              class="input"
              id="import-number-select-{number.id}"
              aria-labelledby="import-number-{number.id}"
              aria-invalid={number.status === 'new'}
              {disabled}
              value={numberValue(number)}
              onchange={(e) => chooseNumber(number, e.currentTarget.value)}
            >
              <option value={unchosen} disabled>{t('import.numbers.choose')}</option>
              <option value={skip}>{t('import.accounts.skip')}</option>
              {#each view.accounts.filter((option) => !option.investment_name) as account (account.id)}
                <option value={String(account.id)} disabled={!inCurrency(number, account) || isTaken(number, account)}>{accountLabel(number, account)}</option>
              {/each}
            </select>
          {/if}
          <div class="lines">
            {#if opening}{@render openingLine(opening)}{/if}
            {#if number.locked && number.status !== 'archived' && number.account_id !== null}
              {@const href = `/accounts?edit=${number.account_id}`}
              <button class="btn action" type="button" onclick={() => goto(href)}>{t('import.numbers.edit_account')}</button>
            {/if}
            {#if review.numberError?.numberId === number.id}<p class="line error" role="alert">{review.numberError.text}</p>{/if}
            {#if number.lost}<p class="line warn">{t('import.numbers.lost')}</p>{/if}
            {#if number.status === 'new' && !hasAccountInCurrency(number)}
              <p class="line">{t('import.accounts.no_currency_account', { currency: number.currencies.join(', ') })} <a href="/accounts">{t('nav.accounts')}</a></p>
            {/if}
            {#if number.status === 'skipped' || number.status === 'archived'}
              <p class="line muted">{t('import.numbers.not_imported', { count: number.rows })}</p>
            {:else if !rowsShown && missingOf(number) > 0}
              <p class="line">{t('import.numbers.hidden_missing', { count: missingOf(number) })}</p>
            {/if}
            {#if number.status === 'linked' && number.before_opening > 0}
              <p class="line">
                {t('import.numbers.before_opening', { count: number.before_opening, date: openingDate(number), first: number.first_date ? dateLabel(number.first_date) : '' })}
              </p>
              {#if number.account_id !== null && number.first_date}
                {@const href = openingDateHref(number.account_id, number.first_date)}
                <button class="btn action" type="button" onclick={() => goto(href)}>{t('import.numbers.change_opening')}</button>
              {/if}
            {/if}
          </div>
        </li>
      {/each}
      {#each groups as group (group.id)}
        {@const accounts = groupAccounts(group)}
        {@const waiting = groupNumbers(group).filter((number) => number.status === 'new')}
        {@const groupShown = !review.hiddenGroups.has(group.id)}
        {@const groupName = t('import.numbers.group', { count: group.rows })}
        <li class="entry" class:needed={accounts.length > 0 && waiting.length === 0 && group.account_id === null} aria-labelledby="import-group-{group.id}">
          {@render chip(groupName, groupShown, '', `import-group-${group.id}`, () => review.showGroupRows(group.id, !groupShown))}
          {#if accounts.length > 0 && waiting.length === 0}
            <select
              class="input"
              aria-labelledby="import-group-{group.id}"
              aria-invalid={group.account_id === null}
              {disabled}
              value={groupValue(group)}
              onchange={(e) => review.chooseGroup(group.id, Number(e.currentTarget.value))}
            >
              <option value={unchosen} disabled>{t('import.numbers.choose')}</option>
              {#each accounts as account (account.id)}<option value={String(account.id)}>{account.name}</option>{/each}
            </select>
          {:else}
            <span></span>
          {/if}
          <div class="lines">
            {#if waiting.length > 0}
              <p class="line">{t('import.numbers.group_waiting', { numbers: waiting.map(shortNumber).join(', ') })}</p>
            {:else if accounts.length === 0}
              <p class="line muted">{t('import.numbers.not_imported', { count: group.rows })}</p>
            {:else}
              <p class="line muted">{t('import.accounts.card_payments')}</p>
              {#if accounts.length < groupNumbers(group).length}<p class="line">{t('import.numbers.group_partial')}</p>{/if}
            {/if}
            {#if !groupShown}
              {@const groupMissing = review.rows.filter((row) => row.group_id === group.id && review.missing.has(row.id)).length}
              {#if groupMissing > 0}<p class="line">{t('import.numbers.hidden_missing', { count: groupMissing })}</p>{/if}
            {/if}
          </div>
        </li>
      {/each}
    </ul>
  {/if}
</section>

<style>
  .numbers {
    flex: 0 1 auto;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 8px 12px;
  }

  .head {
    display: flex;
    align-items: center;
    gap: 12px;
    min-width: 0;
  }

  h2 {
    flex: none;
    margin: 0;
    font-size: 14px;
  }

  .tabs {
    flex: none;
    display: flex;
    gap: 2px;
    padding: 2px;
    border-radius: 8px;
    background: var(--surface-2);
  }

  .tabs button {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 28px;
    padding: 0 10px;
    border: 0;
    border-radius: 6px;
    background: none;
    color: var(--muted);
    font: inherit;
    font-size: 13px;
    white-space: nowrap;
    cursor: pointer;
  }

  .tabs button[aria-selected='true'] {
    background: var(--surface);
    color: var(--ink);
    font-weight: 600;
  }

  .tabs button:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }

  .badge {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: 18px;
    height: 18px;
    padding: 0 5px;
    border-radius: 999px;
    background: var(--expense);
    color: var(--on-accent);
    font-size: 11px;
    font-weight: 700;
  }

  .category {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 40px minmax(160px, 320px);
    align-items: center;
    gap: 12px;
    min-height: 40px;
    padding: 4px 8px;
    border-top: 1px solid var(--line);
    font-size: 13px;
  }

  .category.needed,
  .entry.needed {
    background: var(--row-needed);
  }

  .category .name {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-weight: 600;
  }

  .category .count {
    color: var(--muted);
    text-align: right;
    font-variant-numeric: tabular-nums;
  }

  .opening {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .opening input {
    flex: none;
    width: 16px;
    height: 16px;
    margin: 0;
    accent-color: var(--accent);
  }

  .collapse {
    flex: none;
    height: 28px;
    margin-left: auto;
    padding: 0 8px;
    font-size: 13px;
  }

  .collapse[aria-expanded='false'] :global(svg) {
    transform: rotate(-90deg);
  }

  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .chips {
    display: flex;
    gap: 16px;
    min-width: 0;
    overflow: hidden;
  }

  .chips li {
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .chip-name {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 13px;
  }

  .entries {
    min-height: 0;
    max-height: 156px;
    overflow-y: auto;
    scrollbar-width: thin;
  }

  .entry {
    display: grid;
    grid-template-columns: 120px minmax(160px, 240px) minmax(0, 1fr);
    align-items: center;
    gap: 4px 12px;
    min-height: 40px;
    padding: 4px 8px;
    border-top: 1px solid var(--line);
  }

  .chip {
    flex: none;
    justify-self: start;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: 13ch;
    height: 26px;
    padding: 0 8px;
    border: 2px solid var(--chip-bar, var(--line));
    border-radius: 999px;
    background: var(--chip-tint, transparent);
    color: var(--ink);
    font: inherit;
    font-size: 12px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
    cursor: pointer;
  }

  .chip[aria-pressed='false'] {
    border-style: dashed;
    background: transparent;
    color: var(--muted);
    text-decoration: line-through;
  }

  .chip:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }

  .action {
    align-self: flex-start;
    height: 26px;
    padding: 0 10px;
    font-size: 12px;
  }

  .saved {
    display: block;
    min-width: 0;
  }

  .input {
    width: 100%;
    height: 32px;
    padding: 0 2px 0 6px;
    font-size: 13px;
    text-overflow: ellipsis;
  }

  .lines {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .line {
    margin: 0;
    font-size: 12px;
    line-height: 1.4;
    overflow-wrap: anywhere;
  }

  .line.error,
  .line.warn {
    color: var(--warn-fg);
    font-weight: 600;
  }
</style>
