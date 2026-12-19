# ADR-0020: Selling or handing over a property

- **Date:** 2026-11-29
- **Status:** Accepted (owner decision 2026-11-29, defaults by the developer while the owner was away)
- **Backlog:** BBB-074 (later: BBB-070 realised gains)

## Context

"Archive" on a property was a technical concept the owner found strange. A property leaves the household in two real ways: it is sold (money arrives on an account) or handed over, e.g. as a gift (no money). In both cases its history must stay.

A sale turns an asset into cash. Net worth must reflect that (the property value leaves, the cash arrives), but the sale price is not earned income: counting it as income would inflate the monthly result, the savings rate and the rental result of the property (ADR-0006, ADR-0009).

## Decision

- **Storage:** migration 0005 adds `disposal` (`sold` / `handed_over`), `sale_price`, `sale_account_id`, `sale_transaction_id` and `disposal_note` to `assets`. The existing `archived_at` column holds the disposal date (`YYYY-MM-DD`) for properties, so every rule that already treats archived assets (net worth from that date, not offered for new lines, left out of the bills board, badge and trend) applies unchanged. `disposal` is set exactly when a property's `archived_at` is set.
- **Existing archived properties** become `handed_over` on the date they were archived (`archived_at` truncated to the date). No money is invented for them; the user can undo and sell them instead.
- **Booking the sale:** a transaction of kind `income` with the sale price on the chosen account and **no transaction lines**. `account_movements` counts it, so the balance and net worth rise on the sale date. Every income and expense figure in the app is built on `line_values`, which only has rows for lines, so the sale is excluded from the KPI bar, the dashboard, the budget, the property month figures and detail, and the bills without any extra filter. The month view shows it (category line "Property sale"), leaves it out of the day total and links it to the property instead of the edit dialog. The backend refuses to edit or delete it (`sale_transaction_locked`); undoing the sale deletes it. A price of 0 books nothing.
- **Net worth timing:** the property counts up to the day before the disposal date; the sale money counts from the sale date. On the sale date the asset value is replaced by the cash.
- **History:** the detail page, valuations and transactions stay. Property month figures include a disposed property in every month up to and including its disposal month and leave it out afterwards (replacing "archived properties are left out of every month").
- **Undo:** one action per disposed property clears the disposal and deletes the sale transaction. A sale is changed by undoing it and selling again; there is no edit of a disposal.

## Consequences

- No new transaction kind, no new category class and no table rebuild: the `transactions.kind` CHECK stays as it is.
- The sale price and account are stored on the asset, so BBB-070 can compute the realised gain (sale price minus cost basis) later without another migration of existing sales.
- A transaction without lines is now a valid income in the database. Code that assumes an income always has lines must check `sale_asset_id` (only the month view opens transactions for editing today).
- `set_asset_archived` is removed; other asset kinds have no archive action in the UI yet (vehicles module).

## Alternatives

- A new transaction kind `sale`: clearest semantics, but SQLite cannot change the `kind` CHECK without rebuilding `transactions` (and its foreign keys), and every place that lists kinds would need it. Rejected.
- An income line in a new category class `capital` excluded from income sums: needs the exclusion in every query that sums income and a hidden system category per profile. Rejected for more moving parts.
- A transfer from a virtual "property" account: would mix assets with accounts, which ADR-0010 rejected.

## Amendments (2026-12-12)

- **Purchase paid from an account** (BBB-128, owner decision): the property dialog has an optional "Zapłacono z konta" / "Paid from account".
  - It books an `expense` without lines on that account for the purchase price, on the purchase date. When the account's currency differs, the user enters the amount taken from the account.
  - The booking is linked by the new `assets.purchase_transaction_id` (migration 0017). It is the sale booking reversed: the balance drops, no KPI, budget or export spending changes, and with the purchase valuation (BBB-084) net worth stays the same.
  - It is locked like the sale. It changes only through the property dialog (account, amount, date), and clearing the account deletes it, so no orphan is left.
- The Excel export's net amount is empty for every transaction without lines (TST-078).
