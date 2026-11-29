# ADR-0023: Transactions view: periods, search fallback and filters

- **Date:** 2026-11-29
- **Status:** Accepted (2026-11-29, tester for the owner; year budget rule changed on acceptance)
- **Backlog:** BBB-096, BBB-095 (owner and tester decisions: `docs/log.md`, "tester: owner's second manual test")

## Context

The month view (`src/routes/month/+page.svelte`) shows one month: transactions (`list_transactions(month, asset_id)`), the expense budget (`budget(month)`) and account opening/closing balances (`list_accounts(month)`). The KPI bar (`KpiBar.svelte`) sits in the layout above every page, has its own month arrows and calls `month_summary(month)`. All of them read the global `app.month`, as do the dashboard, budget, accounts, properties, bills, the sidebar badge and Quick add. A "This month / All months" switch changes the search to `search_transactions` (all months, newest 200).

Note: the KPI bar and the side panel do **not** follow the property filter today (`filter.month_note`: "the top bar and the side panel show the whole budget"); only the list does (BBB-038/094).

The owner wants a month picker, a whole-year view, a step-by-step search fallback (month, year, all years), more filters, and the tab renamed "Transakcje" / "Transactions". The whole-year view is a state of this page only.

## Decision

### 1. State model

- `app.month` stays the single global month. A new global flag `app.wholeYear: boolean` means "the Transactions page shows the year of `app.month`". The shown period is derived on the page: `wholeYear ? year(app.month) : app.month`.
- It is global (not page-local) only because the KPI bar lives in the layout and must show the year too. Only two readers use it: the Transactions page, and the KPI bar while the route is `/month`. Every other page ignores it and keeps showing `app.month`.
- Leaving and coming back keeps the whole year (like the property filter). Opening or switching a profile and the property links that open a given month (`showPropertyTransactions`) reset it to `false`.
- Choosing "Whole year" for year Y keeps the month number: `app.month = Y-<mm>`. Other pages then show that month of Y; Quick add keeps its default date rule (today in the current month, else the 1st of `app.month`).
- In year mode the KPI bar shows "2026" and its arrows move by a year (`shiftMonth(month, ±12)`).
- All-years search is page-local (`allYears`), only while the search text is not empty; clearing the search, the picker or the "back" link ends it.

### 2. Backend

- `list_transactions(period, asset_id)`: `period` is `YYYY-MM` or `YYYY`; the filter becomes `substr(t.date, 1, length(?1)) = ?1`. Same SQL otherwise; the bills page caller passes its month as before.
- `list_accounts(month, from_month: Option)`: balances at the end of `month`; `month_change` is measured from the end of the month before `from_month` (default: `month`). Year mode passes `Y-12` and `Y-01`, so opening = 31 Dec of Y-1 and closing = 31 Dec of Y. Existing callers are unchanged.
- New `year_total(year) -> MonthSummary` (field `month = "YYYY"`). `summary` is split into the flow part (income, operating, capital, planned per month, one `line_values` query) and net worth; the year folds 12 month flows:
  - income, operating, capital, result and cash flow are sums;
  - savings rate = year cash flow / year income (not an average of monthly rates), `None` when income is 0;
  - net worth at 31 Dec of Y, change against 31 Dec of Y-1 (two `net_worth` calls, not 24). For the current year this is the period end, the same rule the month view already uses for the current month, so the year and its December agree;
  - planned = sum of monthly plans; left in budget = planned minus the whole year's expenses (all 12 months, not only months with a plan, so no spending is hidden; same rule as the year budget card).
- New `year_budget(year) -> Vec<BudgetRow>`: loops `budget_rows` over the 12 months; per category planned = sum of all monthly plans in the year, actual = the whole year's actual (not only the months with a plan, which would hide spending); `previous_actual` and `average` are 0. The card says how many months have a plan: "Plan na <n> z 12 miesięcy" / "Plan for <n> of 12 months". It is hidden when no month in the year has a plan.
- `search_transactions` is unchanged (all years, limit 200).

### 3. Search fallback

- In a month or a year the search filters the loaded list on the client, as today. The "This month / All months" switch is removed.
- Nothing found in a month: "Brak takich transakcji w okresie: listopad 2026." / "No such transactions in November 2026." and a link "Szukaj w całym roku 2026" / "Search the whole year 2026", which switches to the whole year and keeps the search text.
- Nothing found in a year: "Brak takich transakcji w okresie: rok 2026." / "No such transactions in 2026." and a link "Szukaj we wszystkich latach" / "Search all years", which sets `allYears`.
- All years: `search_transactions` results grouped by month headings and the limit note, as today's All months. The side panel is hidden; the KPI bar stays as the app's top bar (as today in All months). A heading "Wyniki ze wszystkich lat" / "Results from all years" with "Wróć do: 2026" / "Back to: 2026". Nothing found: the existing `month.no_results`.
- Removed keys: `month.scope`, `month.scope_month`, `month.scope_all`, `month.search_hint`, `month.search_hint_properties`.

### 4. Filters (BBB-095)

- Client-side, over the loaded list (a year is a few thousand rows at most) and over the all-years results. No new command.
- A "Filtry" / "Filters" button next to the kind chips opens a panel with three checkbox groups (expense categories, with property categories as their own group when the module is on; income categories; accounts) and a date range of two range inputs with day steps, from the first to the last day of the shown period (hidden in all years). Labels show the chosen dates.
- Rules: OR within a group (expense and income categories are one group), AND across groups and with the kind, property and search filters. A transaction matches a category if any line has it; the row then shows the matching lines' amount with "part of X", the same way as the property filter (one line predicate for both). Transfers and property sales have no lines, so a category filter hides them. An account matches `account_id` or `to_account_id`.
- Active filters show as chips under the bar, each with a remove button; "Wyczyść filtry" / "Clear filters" clears kind, categories, accounts and dates. The property filter keeps its own clear button (it is shared with other pages). Kind counts reflect the other filters. The date range resets when the period changes; categories and accounts stay.
- KPIs and the side panel do not follow these filters (nor the property filter, as today): they describe the whole budget of the period. When any filter or search is active, one line above the list shows the visible income and expense totals in the base currency, so the filtered sum is still answered.

### 5. Rename

The route stays `/month` (links from properties, bills and tests keep working); only labels change. `nav.month` keeps its key with new values "Transakcje" / "Transactions". The page heading is the period label as a button that opens the picker.

### 6. Picker, layout and keyboard

- A popover under the heading: year row (previous year, "2026", next year buttons), a 4x3 grid of short month names (the shown month marked with `aria-pressed`), then a full-width "Cały rok 2026" / "Whole year 2026" button. The year buttons change only the grid; a month or "Whole year" applies and closes.
- Keyboard: plain buttons in Tab order, focus goes to the shown month on open, Esc or a click outside closes and returns focus to the heading button. No arrow-key grid.
- At 960x640: the removed scope chips free the head row (heading, search, add). The picker is about 280 px wide; the filter panel about 360 px wide with internal scroll (max height of the viewport minus the top bar). The side panel keeps its place; in year mode it reads "Budżet wydatków 2026" and "Konta w roku 2026".

## Tests

- Rust: `list_transactions` with a year; `list_accounts` with `from_month` (opening at the previous year end, archived account with movement still listed); `year_total` (sums, savings rate from sums, net worth at both year ends, left in budget against the whole year); `year_budget` (sums of plans, whole-year actuals, count of months with a plan, year without plans).
- E2E (test writer, key flows only): (1) picker: switch year, pick a month, Esc closes; (2) whole year: transactions of two months listed, KPI shows the year sums, budget card shows summed plans and is hidden for a year without plans, a transaction added in year mode appears; (3) whole year on Transactions, Budget shows one month, back on Transactions still the year; (4) search fallback month, year, all years with the texts and the back link; (5) category + account + date filters combined, chips, split shown as part, clear all.

## Order

BBB-096 first (period model, commands, fallback), then BBB-095 (the date range depends on the period and filters must work in all three modes). Both in batch D with one E2E run after both.

## Consequences

- One new global flag and two new read-only commands; no migration.
- The KPI bar gains a route check. If more pages ever need a year, the flag would have to become a proper period; not now.

## Open points for the owner

None blocking. Defaults she may want to check in the manual test:

1. "Without KPI" for all-years results is read as "no side panel"; the global top bar stays (it is on every page and today's All months keeps it too).
2. Year budget: plans summed over the months that have one, actuals over the whole year, and the card shows "Plan for <n> of 12 months" (tester's change on acceptance; the draft counted actuals of planned months only).
3. KPIs do not follow the filters; the visible totals line answers "how much on X".
