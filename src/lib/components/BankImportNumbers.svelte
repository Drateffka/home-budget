<script lang="ts">
  import type { BankImport, BankImportGroup, BankImportNumber } from '$lib/api';
  import { goto } from '$app/navigation';
  import type { BankImportReview } from '$lib/bankImport.svelte';
  import { dateLabel, shortNumber as shortLastFour } from '$lib/format';
  import { untrack } from 'svelte';
  import { t } from '$lib/i18n/index.svelte';
  import { openingDateHref } from '$lib/importReview';
  import Icon from './Icon.svelte';

  let { review }: { review: BankImportReview } = $props();

  type ImportAccount = BankImport['accounts'][number];

  const unchosen = '';
  const skip = 'skip';

  let collapsed = $state(untrack(() => allLinked(review.view)));

  const view = $derived(review.view);
  const groups = $derived(view.groups.filter((group) => group.rows > 0));
  const disabled = $derived(review.saving);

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

  function chipLabel(number: BankImportNumber): string {
    return t('import.numbers.chip', { number: shortNumber(number), count: number.rows });
  }
</script>

{#snippet chip(label: string, shown: boolean, style: string, labelId: string | undefined, toggle: () => void)}
  <button class="chip" type="button" {style} aria-pressed={shown} aria-label={t('import.numbers.show_rows', { number: label })} title={t('import.numbers.show_rows', { number: label })} onclick={toggle}>
    <span id={labelId}>{label}</span>
  </button>
{/snippet}

<section class="card numbers" aria-labelledby="import-numbers-title">
  <div class="head">
    <h2 id="import-numbers-title">{t('import.numbers.title')}</h2>
    {#if collapsed}
      <ul class="chips">
        {#each view.numbers as number (number.id)}
          <li>{@render chip(chipLabel(number), !review.hiddenNumbers.has(number.id), colorStyle(number), undefined, () => review.showNumberRows(number.id, review.hiddenNumbers.has(number.id)))}</li>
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
  {#if !collapsed}
    <ul class="entries">
      {#each view.numbers as number (number.id)}
        {@const missing = missingOf(number)}
        {@const rowsShown = !review.hiddenNumbers.has(number.id)}
        <li class="entry" aria-labelledby="import-number-{number.id}">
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
            {#if number.locked && number.status !== 'archived' && number.account_id !== null}
              {@const href = `/accounts?edit=${number.account_id}`}
              <button class="btn action" type="button" onclick={() => goto(href)}>{t('import.numbers.edit_account')}</button>
            {/if}
            {#if review.numberError?.numberId === number.id}<p class="line error" role="alert">{review.numberError.text}</p>{/if}
            {#if number.lost}<p class="line warn">{t('import.numbers.lost')}</p>{/if}
            {#if number.status === 'new' && !hasAccountInCurrency(number)}
              <p class="line">{t('import.accounts.no_currency_account', { currency: number.currencies.join(', ') })} <a href="/accounts">{t('nav.accounts')}</a></p>
            {/if}
            {#if number.status === 'new' && number.rows > 0}
              <p class="line">{t('import.numbers.waiting', { count: number.rows })}</p>
            {:else if number.status === 'skipped' || number.status === 'archived'}
              <p class="line muted">{t('import.numbers.not_imported', { count: number.rows })}</p>
            {:else if missing > 0}
              <p class="line">{t(rowsShown ? 'import.numbers.missing' : 'import.numbers.hidden_missing', { count: missing })}</p>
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
        <li class="entry" aria-labelledby="import-group-{group.id}">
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
    gap: 6px;
    min-width: 0;
    overflow: hidden;
  }

  .entries {
    min-height: 0;
    max-height: 156px;
    overflow-y: auto;
    scrollbar-width: thin;
  }

  .entry {
    display: grid;
    grid-template-columns: 176px minmax(160px, 260px) minmax(0, 1fr);
    align-items: center;
    gap: 4px 12px;
    min-height: 44px;
    padding: 4px 0;
    border-top: 1px solid var(--line);
  }

  .chip {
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

  .input[aria-invalid='true'] {
    border-color: var(--expense);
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
