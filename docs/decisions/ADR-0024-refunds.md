# ADR-0024: Refunds

- **Date:** 2026-11-30
- **Status:** Accepted (2026-11-30, reviewed by the tester, with the review changes included). The owner confirmed only the rules marked [O]
- **Backlog:** BBB-101

Every rule below has a mark:

- **[O]** confirmed by the owner, fixed.
- **[T]** the tester's default or decision, not the owner's.
- **[D]** proposed by the developer and accepted in the tester's review, not decided by the owner.

## Context

A purchase can be returned in full or in part. The refunded part is a cancellation: it is not an expense, and the money that comes back is not income. Booking it as income inflates income and leaves the expense too high.

Three facts in the code shape the design:

1. Almost every sum uses the view `line_values`, and every balance uses the view `account_movements`. A few places read `transaction_lines` or `transactions` directly (see section 4).
2. Saving an edited transaction (`write_transaction`) deletes all its lines and inserts new ones, so line ids change on every edit. A refund per line needs ids that do not change.
3. The ids are plain rowids, so SQLite can reuse the id of a deleted row. The undo log puts raw rows back, so it must not attach a refund to another transaction or line that now has the same id.

## Decision

### 1. Data (migration 0010)

```sql
CREATE TABLE refunds (
    id INTEGER PRIMARY KEY,
    transaction_id INTEGER NOT NULL REFERENCES transactions(id) ON DELETE CASCADE,
    date TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE TABLE refund_lines (
    refund_id INTEGER NOT NULL REFERENCES refunds(id) ON DELETE CASCADE,
    line_id INTEGER NOT NULL REFERENCES transaction_lines(id),
    amount INTEGER NOT NULL CHECK (amount > 0),
    PRIMARY KEY (refund_id, line_id)
);
CREATE TABLE refund_payouts (
    refund_id INTEGER NOT NULL REFERENCES refunds(id) ON DELETE CASCADE,
    account_id INTEGER NOT NULL REFERENCES accounts(id),
    amount INTEGER NOT NULL CHECK (amount > 0),
    received INTEGER NOT NULL CHECK (received > 0),
    PRIMARY KEY (refund_id, account_id)
);
```

There are also indexes on `refunds(transaction_id)`, `refunds(date)`, `refund_lines(line_id)` and `refund_payouts(account_id)`.

- `refund_lines.amount` and `refund_payouts.amount` are in the currency of the purchase. `refund_payouts.received` is in the currency of the receiving account, and equals `amount` when the currencies are the same.
- `refund_lines.line_id` has no cascade on purpose: the database refuses to remove a line that has a refund.
- Nothing is stored about rates. The expense uses the purchase's `rate_to_base`; balances use `received`.

Both views are dropped and recreated in the same migration:

- **`account_movements`** gets one more part: `account_id, refunds.date, received` for every payout.
- **`line_values`** keeps its columns, but `amount` is `l.amount - refunded`, and `base_amount` is `ROUND((l.amount - refunded) * rate_to_base)`. `refunded` is the sum of the line's `refund_lines.amount`, whatever the refund date. **A line refunded in full is not in the view.**

The migration changes no existing rows. There is nothing to seed and no Rust step.

### 2. Rules for a refund

1. **[O]** The expense drops in its **original** month. The money returns to the account on the refund date. There is no income.
2. **[O]** Several partial refunds are allowed, up to the full amount. A refund covers exactly one line (the owner's round 4 decision, 2026-11-30). This replaced "an amount per line in a split". A whole split is refunded with one refund per line. Older refunds can have several lines. They are still read, counted, shown, deleted and restored as before, so the tables and migration 0010 did not change.
3. **[T]** Only saved expenses can be refunded. **[D]** Lines with `to_account_id` cannot be refunded (the app does not create them today). Income, transfers and property sales cannot be refunded.
4. **[T]** The refund date is from the purchase date to today, both included. A purchase dated in the future cannot be refunded yet.
5. **[T]** The money can go to one or more accounts, at most 4. **[D]** Each is used once per refund. They must be active when the refund is saved. Any account type that Quick add offers is allowed, so a purchase on a credit account can be refunded to it. The purchase's account is preselected if it is active; otherwise the user chooses one.
6. **[O]** The refund amount is the sum of the payout amounts, in the purchase currency. **[T]** The request has one `line_id`. **[D]** Each payout is above 0, and their sum is at most what is left on the line. Rust checks this in the same transaction, and a sum too large for an integer counts as above what is left.
7. **[T]** For an account in another currency, the user enters the amount received. The difference between the rates is neither income nor an expense; it only changes net worth, like a transfer between currencies. **[D]** No rate is needed to save. If that currency has no rate, net worth shows the same warning as today.
8. **[D] Rounding:** the net base amount is always worked out from the net amount of the line, never by adding up rounded refunds. The result does not depend on how many refunds there are or in what order, and a fully refunded line is exactly 0. The base value of one refund is shown nowhere, so it needs no rounding.
9. **[D]** A refund is never edited. It is removed and added again. **[T]** A removal has Undo.

All checks are in Rust, in one database transaction. The UI only repeats them to help the user.

### 3. Property value

A value-increasing outlay is added to the value when its date is on or after the date of the latest valuation or purchase price (BBB-037, TST-033). For the value on date X:

- **[T]** Each refund dated on or before X lowers the value from the refund date, so past net worth does not dip. The outlay itself still counts in full from its own date.
- **[O]** This applies **only while the outlay itself is still added** (see "Property value after a newer valuation"; confirmed by the owner on 2026-11-30). The rule is in one place in the code.
- **[T] Value without a base:** when a property has no valuation and no purchase price, its value comes only from outlays. When refunds have cancelled all of them, there is no value (none, not 0) from the refund date. If anything is left, that amount is the value. With a valuation or purchase price, the value is always returned, even if it is 0.
- **[T] Date of the value:** the returned date is the date of the latest change that counts, so it can be a refund date.
- **[D] Currency and rounding:** with N(c) = the value of `amount - c` in the property's currency, using the same conversion as the outlay (its date and rate), a refund lowers the value by N(refunded before it) - N(refunded including it). Refunds are taken by date, then id. The steps add up exactly, so a full refund removes exactly what the outlay added.
- **[D]** The valuation history keeps the outlay at its full amount and shows each refund as its own negative row on the refund date ("Zwrot nakładu" / "Refund of an outlay"). Like outlays, it cannot be edited there.
- **[D]** The refund uses the same conditions as the outlay (flag, capital class, property role). If one of them changes later, both stop counting.
- **[D]** An outlay on a sold or handed-over property can be refunded. The money returns to the account, and the property's value already stopped counting on the disposal date.

### 4. Every place that sums or lists expenses

**[T]** Everything that sums expenses uses net amounts. "Net" means after all refunds, whatever their date.

| Place | Reads | Change |
|---|---|---|
| KPI bar: month (`month_summary`) and year (`year_total`), with result, cash flow, savings rate and left in budget | `line_values` | Net, through the view |
| Net worth (KPI bar, dashboard) | balances, `asset_value` | Money from the refund date through `account_movements`; property value as in section 3 |
| Dashboard: cards, monthly bars, margin, categories, heat maps (`year_summary`, `category_months`) | `FILTERED_LINES` on `line_values` | Net, through the view. `LineFilter` does not change |
| Budget: actual, previous month, 6-month average (`budget`, `year_budget`) | `line_values` | Net. The average divides by the months that still have spending, so a month with only fully refunded lines is not counted |
| Budget plan copied from the previous month | `budgets` | No change (it copies plans, not spending) |
| Properties list: month costs, capex, result, totals (`property_month`) | `line_values` | Net |
| Property page: matrix, capex, results, average costs, comparison (`property_detail`) | `line_values` | Net. A fully refunded outlay is not listed |
| Property page: yield | result / `asset_value` | Net result; value as in section 3 |
| Property value, valuation history, net worth (`capitalised`, `asset_value`, `query_valuations`) | `transaction_lines` directly | **Own change** (section 3). It must keep full amounts and not use the new view |
| Bills: board, badge, banner, dashboard card, averages, trend, history (`schedule_payments`, `history`) | `line_values` | Net. **[O]** A fully refunded payment does not pay its bill: it is not a payment at all, so its period can become missing and later payments are assigned again. If a payment has several lines for the bill, it counts until all of them are fully refunded. **[D]** A partly refunded payment still pays, with the net amount, and can become unusual. **[T]** A fully refunded payment is also left out of the bill's payment history and trend |
| Bills: payment assigned by hand (`set_payment_period`) | `line_values` | The assignment of a fully refunded payment stays in the database without effect, and works again if the refund is removed. A fully refunded payment cannot be assigned. If a period changes status, the badge returns as it does today (BBB-090) |
| Transactions: list and property filter (`read_transactions`, also used by search) | `transactions`, `EXISTS (... line_values ...)` | **Own change:** the property check must use `transaction_lines` (same conditions: income or expense, no `to_account_id`). Otherwise a fully refunded purchase disappears from the filtered list |
| Transactions: line amounts | `transaction_lines` | **Own change:** each line also gets its id, the refunded amount and the net base amount. The full amount stays for editing |
| Transactions: "Widoczne" | net base amounts of the matching lines | Net; the same formula as `line_values` |
| Transactions: day totals | `transactions.amount` at its rate, or the matching lines | Net. A transaction shown whole is still rounded once (accepted in batch F), now from `amount - refunded` |
| Transactions: row amount and "≈" | transaction or matching lines | No change: the full purchase amount. The refund is shown by the mark (section 5) |
| Transactions: side panel balances, Accounts page (balances, month change, opening and closing) | `account_movements` | The refund money counts on the refund date |
| CSV export (`transactions_csv`) | `transactions`, `transaction_lines` directly | **Own change** (section 9) |
| Category usage (delete, frequent categories, filter choices), account usage (`ACCOUNT_USES`) | counts | Category: no change (lines stay). Account: also counts `refund_payouts` |
| Quick add suggestions (`suggest`) | `transactions` | No change: the full amount, because the next purchase is not refunded |
| Recurring: templates, catch-up, skipped and pending items | `recurring_rules`, `transaction_lines` | No change. A rule made from a purchase copies its full amounts and no refunds. A fully refunded occurrence still counts as done, so it is not offered again |
| Base currency lock, backup before a migration | `COUNT` of `transactions` | No change. A refund always has a transaction |
| Backups, profile export and import | the whole file | No change. An imported older file is migrated as today |
| Category scope change 0008 (`property_categories`) | `transaction_lines` | No change. It runs before 0010 |

Net amounts can change closed months. If something bought in November is refunded in January, the November and year results change in January. This follows from the owner's first rule. Between the two dates, the result of a month is not the same as the change in the account balances.

**Consequence for speed:** `line_values` joins the refunds grouped by line. The first version looked up each line's refunds separately and was 1.8 to 2.5 times slower on the dashboard queries; with the join they are at most 1.13 times slower than before. They were timed on 36 000 transactions in memory, with and without 1 000 refunds. The limit was 1.5 times the old time.

### 5. Transactions list and filters

- **[O]** A refund is its own row on its date, outside the totals. The purchase is marked "Zwrócono X z Y" / "Refunded X of Y".
- The row shows "Zwrot: <description or category>" / "Refund: <description or category>", the categories and properties of its lines, and its accounts. The amount is neutral (no income colour), in the purchase currency; amounts received in another currency are shown below it. It is in no day total, no "Widoczne" total and no KPI.
- A new read-only command, `list_refunds(period, query, asset_id, limit)`, returns these rows with their lines and payouts. `list_transactions` does not change its meaning. All-years search asks both commands, and each has the 200-row limit. In a month or year the search filters the loaded refunds on the page, as it does for transactions.
- **[D] How the filters treat a refund row** (this only decides whether the row is shown, never a sum):

| Filter | Refund row | Purchase and its sums |
|---|---|---|
| Date | by the refund date | by the purchase date |
| Account | shown if any receiving account matches | by the purchase account only |
| Category, property | shown if one refund line matches both, as for split lines. The row then shows the matching part ("część z X" / "part of X") and no received amount, because payouts are not divided by line | by the matching lines |
| Kind | only with "Wszystkie" / "All" | as today |
| Search | description of the purchase, categories, properties, receiving accounts and amounts | as today |

- **Why the dashboard and "Widoczne" still agree:** both add up the same net amounts of the same purchase lines, chosen by the purchase's own date, account, categories and property. Refund rows add nothing on either page. So a refund outside the chosen dates still lowers a purchase inside them. A refund inside the dates for a purchase outside them adds nothing. The receiving account has no influence.
- Example: a purchase of 100 on 10 March from PKO, with a refund of 40 on 5 May to Revolut:

| Filters | Purchase row | Refund row | Expenses on both pages |
|---|---|---|---|
| March | yes, "Zwrócono 40 z 100" | no | 60 |
| May | no | yes | 0 |
| PKO, whole year | yes | no | 60 |
| Revolut, whole year | no | yes | 0 |

- With a category or property filter, the mark on a split uses only the matching lines, like "part of X".
- A purchase refunded in full stays in the list with its mark and adds 0.
- Refund rows count only in "Wszystkie · n" / "All · n". The choices in the Filters panel also include the categories and accounts of the refund rows shown.
- A period with only refund rows is not empty. "Nothing found" and its fallback links appear only when there are no transactions and no refund rows.
- Clicking a refund row opens its details (section 6). "Open purchase" also works for a purchase from another period.

### 6. Entry point and dialog (BBB-101)

- A saved expense opened for editing has a large green banner button "Zwrot" / "Refund" above the description, as the first row of the left column. **[O]** It lines up with the first row of the right column. **[D]** It is as tall as that row (a label and a field, 62 px in the app), so the description and the rows below it line up as in the add form. It is not shown for a new transaction, another kind or a recurring rule. It is disabled, with the reason shown, when everything is refunded or the purchase is dated in the future.
- **[T] From the purchase to its refunds:** once there are refunds, the banner also has a separate button "Zwrócono X z Y" / "Refunded X of Y" next to "Zwrot". It opens the refund details, starting with the latest refund (by date, then id). It also works when "Zwrot" is disabled. The banner keeps its height.
- The refund uses the **saved** purchase. If the edit form has changes, the app first asks whether to discard them (as with "Edit categories"). Changing the kind in the form counts as a change. The same question is asked before the details open. The refund dialog or the details replace Quick add. If they were opened from the purchase, Cancel or Close opens the saved purchase again.
- **Refund dialog:** up to 1040 px wide, with two columns, like Quick add. **[O]** The left column is the purchase, read-only, and the right column is the refund, editable.
  - **Left [T]:** separate read-only text fields: name, purchase date, purchase amount, what is left to refund and the refund sum. Without a split also the category and the property (only when it is set and the module is on). **[D]** In a split, "left to refund" is "–" until a category is chosen.
  - **Right:** for a split the required list "Kategoria do zwrotu" / "Category to refund", then the refund date and the accounts. Each account is one row: account, amount and, for another currency, the amount received. Below them is "Dodaj konto" / "Add account" (up to 4).
- **[T] Choosing the line:** the list has only the lines with something left. It is chosen automatically only when the dialog opens with exactly one such line. A purchase without a split has no list. **[T]** Each choice shows only the category, with the property in brackets if it is set and the module is on. Choices that would look the same also get their line number in the brackets. The amount left and the property are not repeated under the list. If the chosen line cannot be refunded any more, the choice is cleared and never moves to another line.
- **[T] Amounts:** the default is today and the purchase's account. With one account, its amount starts as everything left on the line (empty until a line is chosen). Changing the line sets it again, and **[D]** clears the amount received. With more accounts, changing the line changes no amount. A new account starts empty, and the last one left keeps its amount. A sum above what is left is refused.
- **No scrolling** at 1280x650 and 960x640, in PL and EN, with errors and 4 accounts in other currencies. Only a long list of lines scrolls, inside its own area: in Quick add and the edit form, and in the details of an older refund. Read-only fields wrap up to 4 lines; only longer text scrolls inside its field. That is why accounts are limited to 4 and earlier refunds are not listed here.
- **[T] Refund details dialog:** the same two columns, all read-only. For a split, the right column shows the category and property of the refund (**[D]** for an older refund, a list of all its lines with their amounts), then the date, accounts, amounts and received amounts. **[D]** "Left to refund" is what is left now on the lines of this refund. The buttons are "Usuń zwrot" / "Delete refund", "Otwórz zakup" / "Open purchase" and "Zamknij" / "Close". If the purchase has several refunds, there are previous and next buttons and a counter ("1 z 3" / "1 of 3"; 1 is the latest). From a row in the list, the details start with that refund.
- Errors are in the header, as in Quick add. Enter saves and Esc cancels. The initial focus is on the list if nothing is chosen, otherwise on the first amount. **[T] After saving**, the dialog closes and Quick add does not open again. The toast "Zapisano zwrot." / "Refund saved." appears, and the page underneath refreshes with its month or whole year, search and filters unchanged.
- Deleting a refund asks first in the in-app dialog (solid orange button). The message says that the expense goes back up and the money is taken off the accounts. After that, the details close, the page refreshes in the same way and a toast with Undo appears.

### 7. Editing a purchase that has refunds

**[T]** The purchase cannot be edited below the refunded amount. **[D]** The rest:

| Edit | Allowed? |
|---|---|
| Description, category, value-increase flag | Yes, with today's checks. The refund belongs to the line, so it follows the new category |
| Property | Yes, with today's checks. The refund follows the line to the new property, so the property value and bills are worked out again |
| Amount of a line | Yes, but not below its refunded amount. The purchase total follows |
| Adding lines, removing a line without refunds | Yes |
| Removing a line with refunds, also with "Jedna kategoria" / "Single category" | No. In "Single category" line 1 stays, so it works only when no other line has refunds |
| Date | Yes, up to the earliest refund date. The rate changes as it does today, and the net base amount follows it |
| Account in the same currency | Yes. The refunds stay on their own accounts |
| Account in another currency | No. The refund amounts are in the purchase currency |
| Kind | No |

**Stable line ids:** `LineInput` gets an optional `id`. Quick add sends it for saved lines, and split, single category and line removal in the UI keep it with the right line. `write_transaction` updates lines whose id belongs to this transaction, inserts lines without an id, and deletes the rest. An id from another transaction, or the same id twice, is an error. Recurring templates never store line ids. For a purchase with refunds, every refunded line must be in the input. A request without ids is therefore refused and never guessed.

Errors: `refunded_line_removed`, `amount_below_refund`, `date_after_refund`, `refund_currency_locked` and `refund_kind_locked`, each with PL and EN texts that name the limit.

### 8. Deleting, Undo, archiving and merging

- **[T] Deleting a purchase** also deletes its refunds. The confirmation says so, with their number and total, and that the refund money is taken off the accounts. One Undo restores everything: the purchase, its lines, tags, bill assignments, refunds, refund lines and payouts. The refund rows are deleted before the lines, because of the foreign key.
- **[T] Deleting a refund** has Undo. Before Undo puts it back, Rust checks in the same database transaction that:
  - the purchase still has the same id, `created_at` and `updated_at`, and is an expense;
  - every refund line id still belongs to that purchase;
  - the purchase's account still has the currency stored in the undo entry;
  - each receiving account still has the currency stored in the undo entry;
  - the refund date is still allowed;
  - no line would be refunded above its amount.

  Any saved edit of the purchase changes `updated_at`, so it blocks Undo. A category merge does not change it, so Undo still works after one. Restoring a deleted purchase puts its old `updated_at` back.
- **[D] Precision of `updated_at`:** `datetime('now')` only has seconds, so two saves in the same second would look the same. The update in `write_transaction` therefore stores milliseconds (`strftime('%Y-%m-%d %H:%M:%f', 'now')`). Nothing else reads this column.
- **[D] Can a line id move to another line without changing `updated_at`?** In the code, only `write_transaction`, the deletion of a whole transaction and the undo log add or remove lines. The category merge and migration 0008 only change `category_id`. An edit changes `updated_at`. When a whole purchase is deleted, a new one can reuse its ids, but it has its own `created_at`. That value has only seconds, so it is the same only if both purchases were created in the same second; this is accepted. Undo of a purchase whose id is taken fails with `undo_expired`, as today.
- **[T] Undo of a deleted purchase with refunds** also compares the currencies. Its undo entry stores the currency of the purchase's account and of every receiving account. After the delete, an account may no longer be in use, so its currency could be changed. Undo of a purchase without refunds has the same gap, and the tester decided to leave it.
- **Errors:** if the purchase or an account no longer exists, or a line is missing although the purchase was not edited, the error is `undo_blocked`. If an edit removed the line, the error is `refund_undo_conflict`, because `updated_at` is checked first and nothing can bring that line back. Its text also mentions the transaction ("Najpierw przywróć..." / "Restore ... first"). If the purchase was edited, the refund no longer fits or a currency has changed, the error is `refund_undo_conflict` ("Nie można cofnąć, bo zmienił się zakup albo waluta konta." / "This can't be undone because the purchase or an account's currency has changed."). In both cases the entry stays in the undo log, so Undo can be tried again, and nothing is restored in part.
- **[T] Known limits of Undo (accepted, because Undo is offered for only 4 seconds):**
  - A new refund can take the id of a deleted one. Undo then gives `undo_expired` and restores nothing. This is tested for a deleted refund, not for a deleted purchase.
  - If an account that received the deleted refund is deleted too, a new account in the same currency can take its id, and Undo would pay the refund to the new account. This case is not tested. Undo of ordinary transactions has the same gap.
- **Account:** an account that received a refund cannot be deleted (it counts as used), but it can be archived as today. Its refunds stay, and Undo can restore a refund to an archived account. **[T]** A refund payout counts as use of an account (`ACCOUNT_USES`). TST-046 locks the currency of every account in use, so refunds need no rule of their own.
- **Category:** deleting one is blocked by its lines, and archiving works as today. A merge moves the lines, so refunds, sums and bills follow them. No refund data changes.
- **Property:** selling it, handing it over and undoing either do not change refunds. Nothing in the app deletes a property that has lines.

### 9. CSV export

**[T]** The export covers refunds, in this format:

- The existing columns and amounts do not change: a purchase row keeps its full, negative amount.
- Two columns are added at the end:
  - "Zwrócono" / "Refunded": the amount refunded on this line, in the purchase currency, positive. Empty when nothing was refunded.
  - "Kwota po zwrotach w walucie głównej" / "Amount after refunds in base currency": the net base amount with its sign. For income and transfers it equals the existing base column.
- Each payout is its own row: kind `refund`, the refund date, the purchase description, the receiving account, no category, and the amount received in the account's currency (positive). Both base amount columns and "Zwrócono" are empty, so the row changes no total in the base currency.
- **Adding up the expense rows of a year in the new column gives the same expenses as the app.** A yearly export selects rows by their own date. A purchase row shows all of its refunds, including those from a later year, and a refund row is in the year of its own date.
- To follow an account, use the amount columns: `income`, `expense` and `refund` rows with their amounts as they are, transfers as today, plus the opening balance.

### 10. Migration and upgrade

- **[T]** Migration 0010 makes the usual backup first (`-before-0010`). The backup must open as version 9 with the same data.
- **[T]** The upgrade test starts with a v9 database that has splits, foreign currencies, transfers, a property sale, flagged outlays, valuations, bills with assignments, budgets and recurring rules. It checks before and after that:
  - all old rows, the rows of both views, balances and net worth on several dates are identical;
  - month and year summaries, budgets, property results, values, bills and the CSV base columns are identical;
  - `PRAGMA foreign_key_check` is empty and the version is 10;
  - a failed migration leaves version 9 unchanged.
- The tester also runs the upgrade on a copy of the owner's profiles, as before.

## Property value after a newer valuation

**[O]** The owner confirmed the rule in section 3 on 2026-11-30. It replaces the tester's first default, where a refund always lowered the property value from the refund date.

- **Example:** value 500 000; an outlay of 10 000 in January makes it 510 000. In March the user enters a valuation of 520 000, so the outlay is no longer added. In April the 10 000 is refunded.
- **First default (not used):** the value drops to 510 000, although the user entered 520 000 and the outlay adds nothing to it.
- **Confirmed rule:** the value stays 520 000, because a valuation replaces everything before it, as it does for outlays. If the valuation is now too high, the user enters a new one. Net worth rises by 10 000 in April.

## Tests

- **Rust:**
  - **Rules:** every rule in section 2, with its error; older refunds of several lines, inserted directly; several refunds and their rounding (EUR, odd cents, different order, full refund exactly 0); one and four accounts in different currencies; balances before, on and after the refund date; no income.
  - **Sums:** one test for each "Net" and "Own change" row in section 4, each with a partial and a full refund, also in another month and year. Removing the refund returns every figure to its first value.
  - **Dashboard and Transactions:** the 320-combination test from batch F, with refunds outside the date range, to another account and on single split lines.
  - **Bills:** missing after a full refund; unusual after a partial one; later payments assigned again; assignments made by hand; averages, trend, history and badge.
  - **Property value:** value and net worth on each date around the outlay, the refund and a valuation (before, between, after and on the same day); other currencies; steps that add up exactly; a property without a base after a full refund (none), a partial one, and with another outlay left; a base of 0; the returned date when the latest change is a refund.
  - **Editing:** every row in section 7; stable line ids; foreign, repeated and missing ids; recurring templates without ids.
  - **Undo and other data:** everything in section 8, including reused ids, an edit in the same second, a category merge, a refund that no longer fits and changed account currencies (for a deleted refund and a deleted purchase); account delete, archive and use by a payout; CSV totals equal to the app; the upgrade from v9.
- **E2E:** one short spec for the key money flow. A split expense is partly refunded to another account in a later month. It checks the purchase month, the balance, the refund row and the mark, then removes the refund and uses Undo. The scrolling tests TX-23 and TX-24 get the edited expense with the banner, and the refund and details dialogs in their worst cases.

## Consequences

- Three new tables and two recreated views. No existing row changes, and there is no new transaction kind, category or setting.
- Most sums become net through one view. Property value, the property filter of the list, line amounts in the list and the CSV need their own change, so each has its own test.
- Saving a transaction now keeps line ids for every transaction, not only for refunded ones. This touches the main save path, so the tests also cover purchases without refunds.
- Closed months can change after a later refund (the owner's rule).

## Alternatives

- **A refund as a transaction (a new kind, or an expense with a negative amount):** the `kind` and `amount > 0` checks would need the main table rebuilt, every place that lists kinds would have to change, and the expense would drop in the refund month. Rejected.
- **An income without lines, like a property sale (ADR-0020):** gives the right balance and no income, but it has nowhere to store amounts per line or per account, and nothing reduces the expense. Rejected.
- **Changing the purchase amount itself:** loses the history, takes the money back on the purchase date instead of the refund date, and cannot be undone properly. Rejected.
- **Net sums added to each query, with the view unchanged:** more than ten places to change, and any of them could be missed. Rejected.

## Found while preparing this ADR (not part of BBB-101)

- The currency of an account with transactions can be changed today. This is now TST-046: one general lock for every account in use, in its own commit.
- Undo of a deleted transaction without refunds does not check whether the currency of its accounts has changed. The tester decided to leave this as it is.

## Open points

None. The owner answered the question about the property value on 2026-11-30 (section 3).
