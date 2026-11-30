# Data model

- **Last change:** 2026-11-30 (BBB-101)
- **Status:** Draft
- **Based on:**
  - accepted: [ADR-0002](../decisions/ADR-0002-single-transactions-table.md), [ADR-0003](../decisions/ADR-0003-exchange-rate-history.md), [ADR-0006](../decisions/ADR-0006-transaction-kinds-and-expense-classes.md) to [ADR-0014](../decisions/ADR-0014-simple-by-default.md);
  - proposed: [ADR-0015](../decisions/ADR-0015-loans-and-leasing.md) (loans, leasing), [ADR-0016](../decisions/ADR-0016-vehicles-module.md) (vehicles).

## Conventions

- **Amounts:** `INTEGER` in minor units (1/100 of the currency), to avoid rounding errors. Rates: `REAL`.
- **Dates:** `TEXT` ISO `YYYY-MM-DD`. Months: `YYYY-MM`.
- **References by id**, never by name (ADR-0011).
- **Deleting:** dictionaries used by transactions are archived (`archived_at`), not deleted.

## Tables

### currencies

| column | type | notes |
|---|---|---|
| code | TEXT PK | ISO 4217, e.g. `PLN`, `EUR` |
| name | TEXT | |
| is_base | INTEGER | exactly one = 1 (base currency) |

Seeded on every open (`INSERT OR IGNORE`, `db::CURRENCIES`): PLN (base) and every currency of NBP table A (BBB-082), with English names; the UI shows NBP currency names in the app language. Custom currencies (BBB-082) are rows the user added with `add_currency(code, name)`: code trimmed and upper-cased, exactly three letters A–Z (`invalid_currency_code`), not already in the table or the NBP list (`currency_exists`), name trimmed and required (`name_required`); returns the code. No schema change: whether a currency is from NBP is derived, `nbp` = the code is in the seeded NBP list or has at least one `exchange_rates` row with `source = 'nbp'`. `list_currencies` returns `nbp` and `in_use` (an account, asset or leasing contract uses it). `delete_currency(code)` removes a custom currency and its rates in one transaction; refused for an NBP or base currency (`currency_not_custom`), a used one (`currency_in_use`) or an unknown one (`not_found`). `fetch_nbp_rates` is unchanged: it inserts and rates only the codes NBP returns, so a custom code NBP does not publish keeps its manual rates; `rate_to_base` and `missing_rate` work the same for custom currencies.

### exchange_rates

| column | type | notes |
|---|---|---|
| currency | TEXT FK -> currencies | |
| date | TEXT | effective date |
| rate | REAL | base-currency units per 1 unit of the currency |
| source | TEXT | `manual` / `nbp` |
| | | PK (currency, date) |

### accounts

| column | type | notes |
|---|---|---|
| id | INTEGER PK | |
| name | TEXT UNIQUE | editable |
| type | TEXT | `current`, `savings`, `cash`, `investment`, `loan` (ADR-0015), `credit_card` (BBB-088: behaves like `current`) |
| loan_direction | TEXT NULL | `loan` only: `lent` (receivable, someone owes me) / `borrowed` (payable, I owe someone) |
| counterparty | TEXT NULL | `loan` only: who the loan is with |
| due_date | TEXT NULL | `loan` only, optional |
| currency | TEXT FK -> currencies | |
| opening_balance | INTEGER | initial balance (minor units); for an existing loan = the amount still owed, positive for `lent`, negative for `borrowed` |
| opening_date | TEXT | balances are computed from this date |
| notes | TEXT | |
| sort_order | INTEGER | |
| archived_at | TEXT NULL | |

### categories

| column | type | notes |
|---|---|---|
| id | INTEGER PK | |
| kind | TEXT | `income` / `expense` |
| expense_class | TEXT NULL | `operating` (default) / `capital`; expense only, set once per category (ADR-0014) |
| name | TEXT | editable |
| parent_id | INTEGER NULL FK -> categories | one level (unused) |
| sort_order | INTEGER | |
| archived_at | TEXT NULL | |
| scope | TEXT | `general` (default) / `property` / `property_group` (BBB-086, ADR-0022, migration 0008) |

Scopes (BBB-086): `general` is the ordinary list (income and expense). `property` is the list of property cost categories: always `kind = 'expense'`, with its own `expense_class`; an expense line with a property (asset of kind `real_estate`/`other`, role `rental`/`own_use`) must use one, and a line without a property must not (`property_category_required`, `property_required`; checked in `save_transaction`, `create_recurring` and `update_recurring_rule`; generated recurring occurrences are not re-checked). Income lines and vehicle lines always use `general`. `property_group` is exactly one row, `kind = 'expense'`, `expense_class` NULL, the budget and dashboard line "Nieruchomości" / "Properties"; it is never used on a line (`invalid_category`), can only be renamed (`category_group_locked` for archive and delete) and holds the plan of the whole Properties line in `budgets`. Property categories have no plans (`set_budget` refuses them with `invalid_category`). Merge works only within one scope (`merge_scope_mismatch`, also for the group row and for merging a category into itself).

New profiles (`seed_categories(locale)`): the general defaults as before, then the group row (sort order -1, so it is the first expense row of the budget) and ten property categories in the profile language: Czynsz / Rent and service charge, Ogrzewanie / Heating, Prąd / Electricity, Gaz / Gas, Woda / Water, Internet / Internet, Wyposażenie / Equipment (`capital`), Remonty / Repairs (`capital`), Ubezpieczenie / Insurance, Podatek od nieruchomości / Property tax; the rest `operating`.

Migration 0008 (SQL plus a Rust step in the same transaction, `src-tauri/src/property_categories.rs`): adds `scope`, recreates `line_values` with `category_scope`; on a database that already has categories it seeds the group row and the ten defaults in the `locale` setting (Polish without one) and moves dev-build data: every expense line with a property, every expense recurring-template line with a property, every import rule with a property and an expense category, and every bill schedule moves to the property category with the same name and class (names compared trimmed, case- and Polish-diacritics-insensitive), else to a new property category with the old name and class (one per old category). Only `category_id` changes, so monthly totals by kind and class stay identical; general categories, plans, income and vehicle lines are not touched. Anything that cannot be placed (a line or schedule whose category is missing or not an expense category) aborts the whole migration: nothing changes, `user_version` stays 7 and opening the profile fails with `migration_failed|<backup path>|<what>` (e.g. `bill_schedule 4`), shown in the profile picker with the backup path. Before any pending migration on an existing database (user_version 1 or more) with at least one transaction, `open_profile` writes `backup-<timestamp>-before-<first pending migration, 4 digits>.db` (e.g. `-before-0008` from version 7, `-before-0009` from version 8; BBB-090: before that it was named after the last migration, which was the same while only one was pending) into the profile's backup folder (if that fails: `migration_backup_failed|<detail>`, nothing is opened). Profile open, the single-database migration and backup restore make this backup; a `.bbb` import migrates its own copy, so the source file is the backup and the error has no path. An empty database (new profile) gets only the schema; `seed_categories` adds the rows.

### assets (ADR-0008, ADR-0014)

| column | type | notes |
|---|---|---|
| id | INTEGER PK | |
| kind | TEXT | `real_estate`, `vehicle`, `precious_metal`, `securities`, `other` |
| role | TEXT | `own_use` (home you live in: bills are operating costs, no yield), `rental` (income, costs, capex, yield), `vehicle` (running costs); default `own_use`, `vehicle` for kind `vehicle` |
| name | TEXT | editable |
| purchase_date | TEXT NULL | |
| purchase_price | INTEGER NULL | |
| currency | TEXT FK -> currencies | |
| notes | TEXT | |
| archived_at | TEXT NULL | for properties (BBB-074) the disposal date `YYYY-MM-DD`: the day the property leaves net worth; set by sell / hand over, cleared by undo. Other assets: set by archive (`datetime('now')`) |
| disposal | TEXT NULL | BBB-074, migration 0005: `sold` / `handed_over`; set exactly when a property's `archived_at` is set |
| sale_price | INTEGER NULL | sold only, >= 0, in the currency of `sale_account_id` (kept for realised gains, BBB-070) |
| sale_account_id | INTEGER NULL FK -> accounts | sold only |
| sale_transaction_id | INTEGER NULL FK -> transactions | sold with a price > 0: the transaction that books the price (ADR-0020) |
| disposal_note | TEXT | default `''` |
| property_type_id | INTEGER NULL FK -> property_types | BBB-085, migration 0007: set for properties (kind `real_estate`/`other`, role `rental`/`own_use`), NULL for other assets |

### property_types (BBB-085, migration 0007)

| column | type | notes |
|---|---|---|
| id | INTEGER PK | |
| name | TEXT | trimmed, unique case-insensitively (checked in Rust) |
| sort_order | INTEGER | list order; new types go last |

Migration 0007 creates the table with the four defaults (ids 1-4: Mieszkanie / Apartment, Dom / House, Bliźniak / Semi-detached house, Działka / Plot) in the language of the profile's `locale` setting (Polish when there is none), adds `assets.property_type_id` and gives every existing property type 1. A new profile is created in an empty database (Polish defaults from the migration), so `seed_categories(locale)` rewrites the defaults in the profile language while no asset uses a type (it runs only for a database without categories). Commands (`src-tauri/src/property_types.rs`): `list_property_types` (with `usage`, the number of assets of that type, sold and handed-over ones included), `create_property_type(name)`, `rename_property_type(id, name)`, `delete_property_type(id)` (undo token, BBB-026; `property_type_in_use` while an asset has it). Errors: `name_required`, `property_type_name_taken`, `not_found`. `create_asset` / `update_asset` take an optional `property_type_id`: for a property it must exist (`unknown_property_type`); when it is missing the first type by `sort_order` is used, and with no types at all the write is refused (`property_type_required`); for other assets it is stored as NULL. `list_assets` returns `property_type_id` and `property_type_name`. The internal `kind` stays as before, so every rule that checks `kind IN ('real_estate', 'other')` (filters, valuations, disposal) is unchanged.

Rules enforced in `src-tauri/src/assets.rs` (BBB-032): name trimmed, required and unique case-insensitively among all assets including archived ones (`asset_name_taken`); `kind` and `role` from the lists above, and `role = vehicle` exactly when `kind = vehicle` (`invalid_asset_kind`, `invalid_asset_role`); `purchase_date` empty or a real `YYYY-MM-DD` date (`invalid_date`); `purchase_price` empty or >= 0 in minor units (`invalid_purchase_price`); `currency` must exist in `currencies` (`unknown_currency`). Commands: `list_assets(include_archived)`, `create_asset`, `update_asset`. BBB-074 replaced `set_asset_archived` with `dispose_property` / `undo_property_disposal` (below); `list_assets` also returns `disposal`, `disposed_on` (`substr(archived_at, 1, 10)` when `disposal` is set), `sale_price`, `sale_account_id`, `sale_account_name`, `sale_currency` (the sale account's currency) and `disposal_note`.

Disposal rules (BBB-074, ADR-0020, `src-tauri/src/assets.rs`):

- `dispose_property(id, input { disposal, date, price, account_id, note }, today)`: the asset exists (`not_found`) and is a property (kind `real_estate`/`other`, role `rental`/`own_use`, else `invalid_asset_kind`); it is not disposed or archived yet (`asset_disposed`); `disposal` is `sold` or `handed_over` (`invalid_disposal`); `date` a real date (`invalid_date`) not after `today` (`disposal_in_future`). Sold also needs `price` >= 0 (`invalid_sale_price`) and an existing account (`account_required`) that is not archived (`account_archived`); with `price > 0` the account currency needs a rate on `date` (`missing_rate`). Writes `archived_at = date`, `disposal`, `sale_price`, `sale_account_id`, `disposal_note` (trimmed) and, for a sold property with `price > 0`, inserts the sale transaction and stores its id in `sale_transaction_id`, all in one database transaction. Handed over: no transaction, sale columns NULL.
- **Sale transaction:** `kind = 'income'`, `date` = the sale date, `account_id` = the sale account, `amount` = the price, `rate_to_base` of the account currency on that date, description "Sprzedaż: <name>" (or "Sale: <name>" when the profile language is English), and **no transaction lines**. `account_movements` counts it (the balance and net worth rise from the sale date); `line_values` has no row for it, so every income, expense, result, savings-rate, budget, property and bill figure (all built on `line_values`) ignores it. `list_transactions` / `search_transactions` return it with `sale_asset_id` (set for no other transaction) and no lines; `list_transactions(month, asset_id)` does not return it; `suggest` skips it; CSV export lists it as an income row without a category. `update_transaction` and `delete_transaction` refuse it with `sale_transaction_locked`.
- `undo_property_disposal(id)`: `not_found`; `asset_not_disposed` when `disposal` is NULL; otherwise clears `archived_at`, `disposal`, the sale columns and the note, and deletes the sale transaction (one database transaction, no undo token).
- Migration 0005 adds the columns and marks every property archived before it (kind `real_estate`/`other`, role `rental`/`own_use`, `archived_at` set) as `handed_over` with `archived_at = substr(archived_at, 1, 10)`, so they keep leaving net worth on the same day. Other archived assets (vehicles, metals, securities) are not touched.

### asset_valuations (ADR-0008, ADR-0010)

| column | type | notes |
|---|---|---|
| asset_id | INTEGER FK -> assets | |
| date | TEXT | |
| value | INTEGER | in the asset currency |
| source | TEXT | `manual` / `capitalised` (from a capital expense line) |
| | | PK (asset_id, date, source) |

Rules (BBB-033, `src-tauri/src/assets.rs`): `manual` rows are entered by the user, at most one per asset and date. Capitalised amounts are increments, not full values.

- **Capitalised amounts (BBB-037)** are derived, not written: every income/expense line with `increases_asset_value = 1`, an expense category of class `capital` and a property asset (kind `real_estate` or `other`, role `rental` or `own_use`; TST-040, was `rental` only), of an `expense` transaction (transfer parts excluded), is one capitalised increment of that asset dated with the transaction date. No row is inserted into `asset_valuations`, so edit, delete, undo, recurring copies and imports need no syncing, and two flagged lines on the same day do not collide on the primary key. A stored line whose category class or asset role later stops qualifying simply stops counting (and counts again when it qualifies). `capitalised` rows already in `asset_valuations` (none are written by the app; tests seed them) still count as increments, read-only.
- **Purchase valuation (BBB-084)** is derived, not written, like the capitalised amounts: a property (kind `real_estate` or `other`, role `rental` or `own_use`) with both `purchase_date` and `purchase_price` has a valuation of `purchase_price` (in the property currency) dated `purchase_date`, source `purchase`. Editing the purchase price or date moves it, clearing either removes it; nothing to sync, no migration, and existing properties with a purchase price get it at once. A `manual` valuation on the same date replaces it (the purchase row is then not listed). A purchase date in the future is allowed (the asset form never refused it) and the value counts from that date, like any dated value. Vehicles and other assets do not get it.
- **Currency of an increment:** the line amount when the account currency equals the asset currency; otherwise `round(amount x rate_to_base / rate(asset currency, transaction date))`, i.e. the stored base amount converted to the asset currency at the rate of the transaction date (`db::rate_to_base` lookup). Writing a flagged line whose asset currency differs from the account currency and has no rate is refused with `missing_asset_rate`.

- **Asset value on day d** (`asset_value`) = the latest `manual` or purchase value dated on or before d (BBB-084; a manual one on the purchase date wins), plus the capitalised increments (derived lines and stored rows) dated on or after that valuation's date and on or before d. TST-033 replaced the BBB-037 rule that a same-day capitalised amount is included in the valuation: an increment on the date of a manual valuation or of the purchase valuation is added on top of it, as one on any later day; increments dated before it are taken as included in it. Each increment is counted once: the manual and purchase values never stack (a manual one on the purchase date replaces the purchase row). With no manual valuation on or before d: the sum of capitalised amounts up to d. With no rows and no purchase valuation: no value (the asset adds nothing to net worth). **Refunds of an outlay (BBB-101)** are derived as well: each refund lowers the value from its own date, but only while its outlay is still added, so a refund of an outlay dated before the latest valuation changes nothing. This rule is in one place, `ValueChange::counts_after` in `src-tauri/src/assets.rs`. With N(c) = the value of `amount - c` in the asset currency (the date and rate of the outlay), a refund lowers the value by N(refunded before it) - N(refunded including it); refunds are taken by date, then id, so a full refund removes exactly what the outlay added. With no manual or purchase value, and every outlay refunded in full by day d, there is no value (not 0). The returned date is that of the latest change that counts, so it can be a refund date. BBB-084 replaced the BBB-033 rule "the purchase price is not a valuation": a property with a purchase price and date now counts towards net worth from its purchase date, which changes past months' net worth for such properties.
- Commands: `list_asset_valuations(asset_id)` (manual rows, the purchase valuation (`source = 'purchase'`, read-only) and all capitalised increments, newest first; on the same date capitalised increments come before the manual or purchase row they add to (TST-033), increments then by line id, refund id and value, all descending, so ties are deterministic; an outlay keeps its full amount and each of its refunds is its own row with a negative value, `source = 'refund'`, read-only (BBB-101); each row has `date`, `value`, `source`, and for derived rows `line_id`, `transaction_id`, `description` and `category`, for refunds also `refund_id`, otherwise null), `save_asset_valuation(asset_id, original_date, date, value, today)` (add when `original_date` is null, otherwise move/update that manual row; `today` is the local date from the front end, as for bills and recurring), `delete_asset_valuation(asset_id, date)` (manual only, returns an undo token, BBB-026). `list_assets` returns `value` and `value_date` (the latest value over all dates and the date of the newest row it uses).
- Errors: `not_found` (asset or manual valuation), `invalid_date` (not a real `YYYY-MM-DD`), `invalid_valuation_value` (negative), `valuation_date_taken` (another manual valuation on that date), `valuation_in_future` (TST-023: `date` after `today`, also when editing). Manual future-dated rows stored before TST-023 are kept and still count from their date on; they can be deleted, and saving one again needs a date no later than today. Capitalised increments can still be dated in the future (they follow the transaction date). Valuations of archived assets can still be edited. No schema change.

Investment accounts get market-value updates in `account_valuations(account_id, date, value)`, which has the same shape.

### transactions

| column | type | notes |
|---|---|---|
| id | INTEGER PK | |
| kind | TEXT | `income` / `expense` / `transfer` (one transfer kind, ADR-0006) |
| date | TEXT | |
| description | TEXT | |
| account_id | INTEGER FK | source account (expense, transfer) or target account (income) |
| to_account_id | INTEGER NULL FK | transfer only |
| amount | INTEGER > 0 | total, in the `account_id` currency |
| amount_to | INTEGER NULL | transfer only: amount in the `to_account_id` currency (= amount for the same currency) |
| rate_to_base | REAL | rate of the `account_id` currency to base on `date`; captured on create and recaptured on edit only when `date` or `account_id` changes (ADR-0003) |
| recurring_id | INTEGER NULL FK -> recurring_rules | |
| import_batch_id | INTEGER NULL | the bank import that created the transaction (`import_batches.id`), for the mark and Undo. Not set for existing transactions that were only linked |
| created_at, updated_at | TEXT | `created_at` has seconds. Every saved edit sets `updated_at` with milliseconds (BBB-101), so two edits in the same second differ; Undo of a deleted refund compares it |

### transaction_lines (ADR-0007)

| column | type | notes |
|---|---|---|
| id | INTEGER PK | |
| transaction_id | INTEGER FK -> transactions | |
| amount | INTEGER > 0 | lines sum to the transaction amount |
| category_id | INTEGER NULL FK | required for income/expense lines |
| asset_id | INTEGER NULL FK -> assets | optional second dimension (ADR-0008) |
| to_account_id | INTEGER NULL FK | set when the line is a transfer part, e.g. loan principal |
| increases_asset_value | INTEGER | 0/1, capital lines of property assets only (kind `real_estate`/`other`, role `rental` or `own_use`; TST-040 added `own_use`). BBB-037: counts as a capitalised increment of the asset (see asset_valuations) |
| goal_id | INTEGER NULL FK -> goals | "paid from goal" (ADR-0009) |
| fuel_litres | REAL NULL | fuel lines of a vehicle only, optional (ADR-0016) |
| odometer_km | INTEGER NULL | optional; any vehicle line, typically fuel |
| full_tank | INTEGER NULL | 0/1, fuel lines only; consumption is computed between full-tank fills |

Indexes: `transactions(date)`, `transactions(account_id, date)`, `transactions(to_account_id, date)`, `transaction_lines(category_id)`, `transaction_lines(asset_id)`.

Asset rules (BBB-034, `src-tauri/src/commands.rs`): `asset_id` is optional on income and expense lines and ignored on transfers (they store no lines). Every write checks that the asset exists (`unknown_asset`, also for recurring occurrences). `create_transaction` and `update_transaction` (`save_transaction`) also refuse an archived asset (`asset_archived`) unless the edited transaction already had a line with that asset, so editing keeps it. Recurring occurrences are generated from their template and keep its asset even after the asset was archived, like categories and accounts. Turning the Properties module off does not touch `asset_id`. `list_transactions` and `search_transactions` return `asset_name` per line; `suggest` returns `asset_id` of the first line of the last transaction with that description. No schema change.

Value increase rules (BBB-037): `LineInput.increases_asset_value` (default false, so older recurring templates without the field still load) is stored on the line and returned by `list_transactions`/`search_transactions`. `save_transaction` refuses a flagged line unless the transaction is an `expense`, the line's category is an expense category of class `capital` and its asset has role `rental` (archived or not) (`value_increase_not_allowed`), and refuses `missing_asset_rate` when the asset currency differs from the account currency and has no rate. Recurring templates copy the flag; generated occurrences are not re-validated (a stale flag just does not count). Transfers ignore it. No schema change: the column exists since 0001.

Stable line ids (BBB-101, ADR-0024): `LineInput.id` is optional. `update_transaction` updates the lines whose id is in the input in place (only `amount`, `category_id`, `asset_id` and `increases_asset_value`; `goal_id`, `to_account_id`, `fuel_litres`, `odometer_km` and `full_tank` stay), deletes the other saved lines and inserts the lines without an id. An edit without any ids replaces all lines, as before BBB-101. Changing the kind to a transfer deletes all lines. Errors: `unknown_line` (an id that is not a line of this transaction, and any id in `create_transaction`) and `duplicate_line`. All checks and the write are one database transaction. The id is read from requests but never serialised, so recurring templates never contain it (creating, editing and merging included).

### refunds, refund_lines, refund_payouts (BBB-101, ADR-0024, migration 0010)

| table | column | type | notes |
|---|---|---|---|
| refunds | id | INTEGER PK | |
| | transaction_id | INTEGER FK -> transactions, ON DELETE CASCADE | the purchase |
| | date | TEXT | from the purchase date to the day it was saved |
| | created_at | TEXT | `datetime('now')` |
| refund_lines | refund_id | INTEGER FK -> refunds, ON DELETE CASCADE | |
| | line_id | INTEGER FK -> transaction_lines, no cascade | the database refuses to delete a line with a refund |
| | amount | INTEGER > 0 | in the purchase currency; PK (refund_id, line_id) |
| refund_payouts | refund_id | INTEGER FK -> refunds, ON DELETE CASCADE | |
| | account_id | INTEGER FK -> accounts | |
| | amount | INTEGER > 0 | in the purchase currency; PK (refund_id, account_id) |
| | received | INTEGER > 0 | in the account currency; equals `amount` when the currencies are the same |

Indexes: `refunds(transaction_id)`, `refunds(date)`, `refund_lines(line_id)`, `refund_payouts(account_id)`. The migration recreates both views and changes no existing rows.

A refund has no edit: it is deleted and added again. Commands (`src-tauri/src/refunds.rs`; each write is one database transaction):

- `create_refund(input, today)` returns the id. `input` = `{ transaction_id, line_id, date, payouts: [{ account_id, amount, received }] }`. A refund covers one line, so it gets one `refund_lines` row, and its amount is the sum of the payout amounts. Older refunds can have several rows; everything that reads, deletes or restores refunds handles both. `received` is ignored when the currencies are the same. No exchange rate is needed. Errors, in this order: `not_found`; `refund_only_expenses`; `refund_purchase_in_future`; `invalid_date`; `refund_before_purchase`; `refund_in_future`; `refund_nothing_left` (on the whole purchase); `refund_line_invalid` (not a line of the purchase, a line with `to_account_id`, or nothing left on it); `account_required` (no payout, or an unknown account); `refund_too_many_accounts` (over 4); `refund_account_repeated`; per payout `account_archived`, `refund_payout_required` (amount not above 0), `refund_received_required` (another currency without an amount above 0); `refund_above_left|<left>|<currency>|<category>` (the sum is above what is left on the line, or too large for an integer). A request without `line_id` (such as the old one with `lines`) is refused before these checks.
- `delete_refund(id)` returns an undo token (`not_found`).
- `list_refunds(period?, query?, asset_id?, limit?)` is read-only: refunds by their own date (`YYYY` or `YYYY-MM`; empty = all), newest first (date, then id). `asset_id` keeps refunds with at least one line on that property (0 = any property) and still returns all their lines. `query` uses the same matching code as `search_transactions` on the purchase description, the categories, the receiving accounts, the amounts (the refund, each payout and each received amount) and, with the Properties module on, the property names. A blank `query` returns nothing; a null one does not search.
- `purchase_refunds(transaction_id)` returns all refunds of one purchase, in the same order and shape. `get_transaction(id)` returns one `list_transactions` row from any period (`not_found`).
- A refund row has `id`, `transaction_id`, `date`, `amount` and `currency` (of the purchase), `description`, `purchase_date`, `purchase_amount`, `purchase_refunded` (by all refunds of the purchase), `lines` (`line_id`, `category_id`, `category_name`, `asset_id`, `asset_name`, `amount`) and `payouts` (`account_id`, `account_name`, `currency`, `amount`, `received`).

Editing a purchase with refunds is checked before the other rules, in this order (values are in minor units; the UI formats them): `refund_kind_locked`; `refund_currency_locked|<currency>`; `date_after_refund|<earliest refund date>`; then for each refunded line `refunded_line_removed|<refunded>|<currency>|<category>` (also when the request has no ids) and `amount_below_refund|<refunded>|<currency>|<category>`. The category is always last because its name may contain `|`.

Deleting and Undo:

- `delete_transaction` also deletes the refunds (before the lines, because of the foreign key). One undo restores the purchase, lines, tags, bill assignments, refunds, refund lines and payouts. With refunds, the undo entry also stores the currency of the purchase's account and of every receiving account.
- Undo of a deleted refund checks in the same database transaction, in this order: the purchase exists with the same `created_at` (`undo_blocked`), has the same `updated_at` and is an expense (`refund_undo_conflict`); the refunded lines still belong to it (`undo_blocked`); the purchase's account and the receiving accounts exist (`undo_blocked`) and have the stored currencies (`refund_undo_conflict`); the refund date is not before the purchase date and no line would be refunded above its amount (`refund_undo_conflict`). Archived accounts are allowed.
- After `undo_blocked` and `refund_undo_conflict` the entry stays in the undo log; other errors remove it. Nothing is restored in part. As for every row, an id taken in the meantime (also of the refund itself) gives `undo_expired`.
- A payout counts as use of its account (`ACCOUNT_USES`), so the account cannot be deleted and its currency is locked (TST-046).

### tags, transaction_tags

- `tags(id PK, name UNIQUE)`
- `transaction_tags(transaction_id FK, tag_id FK, PK(transaction_id, tag_id))`

### budgets

| column | type | notes |
|---|---|---|
| month | TEXT | `YYYY-MM` |
| category_id | INTEGER NULL FK | planned income/expense per category; general categories and the `property_group` row only (BBB-086) |
| goal_id | INTEGER NULL FK | planned goal contribution, only when goals exist (ADR-0009, ADR-0014) |
| planned | INTEGER | in base currency |
| | | UNIQUE (month, category_id, goal_id); exactly one of them set |

### goals and goal_allocations (ADR-0009, optional)

- `goals(id PK, name, target_amount INTEGER, due_date TEXT NULL, account_id NULL FK, archived_at)`
- `goal_allocations(id PK, goal_id FK, date, amount INTEGER)`: positive = earmark, negative = release.

### bill_schedules (ADR-0008, optional, created from an asset page)

| column | type | notes |
|---|---|---|
| id | INTEGER PK | |
| asset_id | INTEGER FK -> assets | |
| category_id | INTEGER FK -> categories | an active `property` category of class `operating` (BBB-086; `bill_category_invalid` otherwise, an archived one stays valid on its own schedule) |
| frequency | TEXT | `monthly`, `bimonthly`, `quarterly`, `yearly` |
| due_day | INTEGER | day of month |
| expected_amount | INTEGER NULL | NULL = use the 12-month average; base currency |
| grace_days | INTEGER | default 7 |
| active_from, active_to | TEXT | `active_from` = `YYYY-MM-01` of the first period (the anchor); `active_to` = last active day, NULL while active (BBB-039) |

### bill_skips (BBB-040, migration 0004)

| column | type | notes |
|---|---|---|
| schedule_id | INTEGER FK -> bill_schedules, ON DELETE CASCADE | |
| period | TEXT | `YYYY-MM`, the due month marked "not applicable" |

Primary key `(schedule_id, period)`. A row exists only while the period is marked; deleting a schedule removes its rows (undo of that delete restores the schedule without them).

### bill_payment_overrides (TST-029, migration 0006)

| column | type | notes |
|---|---|---|
| transaction_id | INTEGER FK -> transactions, ON DELETE CASCADE | the payment (all its matching lines together) |
| schedule_id | INTEGER FK -> bill_schedules, ON DELETE CASCADE | |
| period | TEXT | `YYYY-MM`, the due month the user assigned the payment to |

Primary key `(transaction_id, schedule_id)`. A row exists only while the payment is assigned by hand ("Back to automatic" deletes it). Deleting the transaction removes the row and undo of that delete restores it with the transaction; editing the transaction keeps it. Deleting a schedule removes its rows (as for `bill_skips`). A row whose transaction no longer pays the schedule (other property or category) or whose period is no longer a due month of the schedule (frequency or start changed, schedule ended) is ignored and the payment is assigned automatically.

### bill_acknowledgements (BBB-090, migration 0009)

| column | type | notes |
|---|---|---|
| schedule_id | INTEGER FK -> bill_schedules, ON DELETE CASCADE | |
| period | TEXT | `YYYY-MM`, the due month (board column) of the problem |
| status | TEXT | `missing` / `unusual` (CHECK), the status that was acknowledged |
| acknowledged_at | TEXT | `datetime('now')` at insert, for information only |

Primary key `(schedule_id, period, status)`: the acknowledgement key. A row means "OK, got it" was pressed while that period of that bill had that status. The board still shows the status; the row only takes the cell out of the sidebar badge, the Bills page banner and the dashboard card. Rules (BBB-090):

- Another bill or another period is a new key, so it counts again.
- A status change for the same period is a new key: missing -> unusual (a payment arrives but is more than 20% off) or unusual -> missing (the payment is removed) counts again. A different unusual amount in the same period (e.g. a second payment) keeps the status `unusual` and stays acknowledged: the key has no amount, so the user is not asked again for every correction of an already acknowledged period.
- A problem that is resolved (paid, marked n/a) and later comes back with the same status for the same period stays acknowledged: the row is never deleted when the status changes, only with its schedule.
- `paid`, `late`, `pending`, `skipped` and `none` are never stored (the command refuses them).

Deleting a schedule removes its rows (as for `bill_skips`; undo of that delete restores the schedule without them, so its current problems count again). The app never deletes a property (it is archived or disposed of), and archived properties are not on the board, so their acknowledgements simply stay unused. Export (`.bbb`), import and backups copy the whole database file, so the table travels with them; there is no per-table export list.

### leasing_contracts (ADR-0015, module Loans and leasing)

| column | type | notes |
|---|---|---|
| id | INTEGER PK | |
| asset_id | INTEGER FK -> assets | role `vehicle` |
| instalment | INTEGER | monthly instalment |
| instalments_total | INTEGER | number of instalments |
| start_date | TEXT | first instalment |
| buyout_amount | INTEGER | 0 when there is no buyout |
| currency | TEXT FK -> currencies | |
| recurring_id | INTEGER NULL FK -> recurring_rules | instalments generated as "Leasing" expenses |
| notes | TEXT | |
| ended_at | TEXT NULL | |

### vehicle_reminders (ADR-0016, module Vehicles)

| column | type | notes |
|---|---|---|
| id | INTEGER PK | |
| asset_id | INTEGER FK -> assets | role `vehicle` |
| kind | TEXT | `insurance`, `inspection`, `oil_service`, `tyres`, `other` |
| title | TEXT | editable label, e.g. "OC/AC renewal" |
| due_date | TEXT NULL | date trigger |
| due_odometer_km | INTEGER NULL | mileage trigger; at least one trigger is set |
| repeat_months | INTEGER NULL | next due date after completion |
| repeat_km | INTEGER NULL | next due mileage after completion |
| done_at | TEXT NULL | |

### recurring_rules

| column | type | notes |
|---|---|---|
| id | INTEGER PK | |
| template | JSON | transaction header and lines |
| frequency | TEXT | `monthly` / `weekly` / `yearly` |
| interval | INTEGER | every N periods |
| day | INTEGER | day of month / week |
| start_date, end_date | TEXT | end_date NULL = no end |
| auto_confirm | INTEGER | 0 = needs confirmation |
| last_generated | TEXT | watermark: every occurrence up to this date is handled |

### recurring_occurrences (TST-003)

| column | type | notes |
|---|---|---|
| rule_id | INTEGER FK -> recurring_rules | ON DELETE CASCADE |
| date | TEXT | occurrence date; PK (rule_id, date) |
| status | TEXT | `created` / `skipped` |
| transaction_id | INTEGER NULL FK -> transactions | generated transaction; ON DELETE SET NULL |

Pending occurrences of a rule = due dates (from start_date, up to today and end_date) later than `last_generated` and not in `recurring_occurrences`. Confirming or skipping records one row; `last_generated` then advances only over the contiguous run of handled dates, so handling a later item never drops older ones. Automatic rules record a `created` row for each generated date.

Catch-up (TST-025): the transaction saved by Quick add is the first occurrence (`start_date` = its date, `last_generated` = `start_date`). `create_recurring(transaction_id, frequency, interval, auto_confirm, end_date)` returns the rule id (`end_date` optional, BBB-077; `end_before_start` when it is before the transaction date); Quick add then calls `catch_up_recurring(id, today)`, and `update_recurring(id, auto_confirm, end_date, today)` does the same catch-up after saving (`today` is the front end's local date; optional in `update_recurring`, and when it is missing nothing is generated until the next start). Both return `{ created, pending }`. For an automatic rule they create every due occurrence after the start date up to `today` (and up to `end_date`), each as its own transaction with its own date and a `created` row, the same way `run_auto_recurring(today)` does at app start for rules that fell behind. A rule that needs confirmation creates nothing (`created` = 0): its past occurrences are pending, `pending` is their count and `pending_recurring(today)` returns them. `update_recurring_rule(id, { template, frequency, interval, end_date, auto_confirm }, today)` (BBB-077) replaces the template (its `date` becomes `start_date`, its day `day`) and the schedule, keeps `last_generated` and the occurrence rows, and returns the same catch-up. It validates the template like `save_transaction` (`validate_transaction`, value increases; an archived asset only when the old template had it) plus `invalid_frequency`, `date_required` and `end_before_start`; on any error nothing changes. Because `last_generated` stays, a new schedule never generates dates on or before it. `list_recurring` also returns `start_date` and `template`. `next_date` in `list_recurring` is the earliest occurrence not yet handled: for an automatic rule after a catch-up that is the first occurrence after today; for a rule that needs confirmation it is the oldest pending one until it is added or skipped.

### import_rules

`id PK, pattern TEXT, match_type TEXT (contains/regex), account_id NULL FK, category_id FK, asset_id NULL FK, tag_ids TEXT NULL, priority INTEGER`

BBB-061 (2026-11-29): only `contains` is used. `pattern` is stored normalised (lowercase, Polish diacritics folded, trimmed, single spaces) and compared with the bank's counterparty and title joined with a space and normalised the same way (2026-11-30). Order of rules: `account_id` set first, then longer `pattern`, then higher `id`; `priority` stays unused.

### Excel import report (BBB-062, temporary)

The last import report is kept as text in `settings` (key `excel_import_report`) of the profile created by the import, so the Import view can show it again. It goes away with the importer (ADR-0021).

### bank_accounts, import_batches, import_rows (BBB-060, BBB-102, BBB-103, ADR-0025)

Added by the next free migration. It also drops the unused, empty `import_profiles` table, and `ACCOUNT_USES` no longer counts it. `transactions.import_batch_id` already exists and is empty; it has no foreign key, so Rust checks it.

**bank_accounts**

| column | type | notes |
|---|---|---|
| number | TEXT PK | without spaces, `'` or the `PL` prefix: 26 digits for a Polish account; other IBANs keep the country code |
| account_id | INTEGER NULL UNIQUE FK -> accounts, ON DELETE CASCADE | NULL = "Do not import" |

**import_batches**

| column | type | notes |
|---|---|---|
| id | INTEGER PK AUTOINCREMENT | an id is never used again; the highest id is the latest import |
| bank | TEXT | `erste` / `alior` / `pekao` |
| files | TEXT (JSON) | file names; any sequence of 8 or more digits keeps only its last 4 |
| created_at | TEXT | |

**import_rows:** one row for each original bank row that was imported, linked or skipped. Rows waiting for a decision are never stored.

| column | type | notes |
|---|---|---|
| id | INTEGER PK | |
| batch_id | INTEGER FK -> import_batches | the import that stored the row, or the one that restored it |
| bank | TEXT | |
| account_id | INTEGER FK -> accounts | the account when the row was imported; later edits of the transaction do not change it. Counts as a use in `ACCOUNT_USES` |
| row_key | TEXT | the bank's data that is compared, without the account (spec: Repeated rows and transfers). **Not unique:** identical rows are stored separately |
| booking_date, transaction_date | TEXT | `YYYY-MM-DD` |
| amount, currency | INTEGER, TEXT | signed amount in minor units, in the account currency |
| counterparty, counterparty_number, title | TEXT | original text; can be empty |
| raw | TEXT (JSON) | original fields, shown in the transaction details |
| status | TEXT | `created`, `linked`, `refund` or `skipped` |
| transaction_id | INTEGER NULL FK -> transactions, ON DELETE SET NULL | for `created` and `linked`; both sides of a transfer point to the same transaction |
| refund_id | INTEGER NULL FK -> refunds, ON DELETE SET NULL | for `refund`, and for `linked` when the row is a refund already in the app |

Indexes: `(account_id, row_key)`, `batch_id`, `transaction_id`, `refund_id`.

- A `created`, `linked` or `refund` row with both ids NULL belongs to a deleted transaction or refund. It stays stored, so it stays hidden. Because SQLite can reuse ids, the links are cleared by the foreign key, and Undo of the deletion must restore exactly the same links (transactions and refunds).
- Restoring a hidden row changes its `batch_id`, `status` and ids. Undoing that import removes the row, so it is new in the next import. The earlier import no longer owns that row.
- Undo is allowed only for the highest `import_batches.id`. It checks for refunds first, then removes the batch's refunds, transactions, rows and the batch itself in one database transaction. Transactions created by other imports or by hand are not changed.
- A transfer side is free when no `import_rows` row has both its `transaction_id` and the account of that side.
- A property category merge, edit or split does not change `import_rows`.
- The last account chosen for Alior rows without a number is kept in `settings` (key `alior_row_accounts`): JSON with the sorted account numbers as the key and the account id as the value. An account that is no longer available is ignored.

### profile_photo (BBB-073, migration 0003)

| Column | Type | Notes |
|---|---|---|
| id | INTEGER PK | always `1` (`CHECK (id = 1)`): at most one photo per profile database |
| mime | TEXT | `image/png`, `image/jpeg` or `image/webp`, taken from the file signature, never from the front end |
| data | BLOB | the cropped photo as sent by the app (256x256 JPEG, typically tens of KB); at most 512 KB |

The photo lives inside the profile database, so backups, restore and `.bbb` export/import carry it. It exists only while the registry `avatar` is `photo` (saving another avatar deletes it), see Profiles.

### settings

`key TEXT PK, value TEXT`. Keys:

- `locale`: `pl` (default) / `en` (ADR-0012);
- module toggles, all `0` by default (ADR-0014): `module_properties`, `module_vehicles`, `module_loans`, `module_goals`;
- `theme`: `light` / `dark` / `system`;
- `nbp_enabled`, `backup_keep` (number of app backups kept in the backup folder, default 30);
- `backup_dir` (BBB-029, legacy since BBB-078): a custom backup folder from earlier versions. It is never used. The daily backup on opening the profile removes it after a successful run and returns `{ status: 'moved', custom: '<backup_dir>/<profile id>', used: '<default folder>' }` once; it is also removed on profile import and after `restore_backup`.

## Diagram

```mermaid
erDiagram
    currencies ||--o{ exchange_rates : "has rates"
    currencies ||--o{ accounts : "currency"
    accounts ||--o{ transactions : "account_id"
    accounts ||--o{ transactions : "to_account_id"
    transactions ||--|{ transaction_lines : "lines"
    categories ||--o{ categories : "parent_id"
    categories ||--o{ transaction_lines : "category"
    assets ||--o{ transaction_lines : "asset"
    assets ||--o{ asset_valuations : "valuations"
    assets {
        int id PK
        text kind
        text role
        text name
    }
    settings {
        text key PK
        text value
    }
    accounts ||--o{ account_valuations : "market value"
    assets ||--o{ bill_schedules : "expected bills"
    categories ||--o{ bill_schedules : "bill type"
    bill_schedules ||--o{ bill_skips : "not applicable periods"
    bill_schedules ||--o{ bill_payment_overrides : "payments assigned by hand"
    bill_schedules ||--o{ bill_acknowledgements : "acknowledged problems"
    transactions ||--o{ bill_payment_overrides : "assigned payment"
    transactions ||--o{ refunds : "refunds"
    refunds ||--|{ refund_lines : "refunded amounts"
    transaction_lines ||--o{ refund_lines : "refunded in"
    refunds ||--|{ refund_payouts : "money back"
    accounts ||--o{ refund_payouts : "receives"
    categories ||--o{ budgets : "plan"
    goals ||--o{ budgets : "planned contribution"
    goals ||--o{ goal_allocations : "allocations"
    goals ||--o{ transaction_lines : "paid from goal"
    accounts ||--o{ goals : "linked account"
    categories ||--o{ import_rules : "assigns"
    assets ||--o{ import_rules : "assigns"
    transactions ||--o{ transaction_tags : ""
    tags ||--o{ transaction_tags : ""
    recurring_rules ||--o{ transactions : "generates"
    accounts ||--o| bank_accounts : "number"
    accounts ||--o{ import_rows : "bank rows"
    import_batches ||--o{ import_rows : ""
    import_batches ||--o{ transactions : "creates"
    transactions |o--o{ import_rows : "bank data"
    refunds |o--o{ import_rows : "bank data"
    assets ||--o{ leasing_contracts : "leased vehicle"
    recurring_rules ||--o| leasing_contracts : "instalments"
    assets ||--o{ vehicle_reminders : "reminders"
    accounts {
        int id PK
        text type
        text loan_direction
        text counterparty
    }
```

## Computed values

Notation: `base(x)` = value in base currency (`amount x rate_to_base`). `rate(c, d)` = the latest rate of currency `c` dated on or before `d` (1 for the base currency).

- **Net movement of account A in [d1, d2]**, all in the currency of A:
  `+ income amounts (account_id = A)`
  `- expense amounts (account_id = A)`
  `- transfer amounts (account_id = A)`
  `+ transfer amount_to (to_account_id = A)`
  plus transfer lines with `to_account_id = A` (split principal parts)
  plus `refund_payouts.received` with `account_id = A`, dated with the refund (BBB-101).
- **Views:** `account_movements` (`account_id`, `date`, `delta`) lists all these movements. `line_values` lists the income and expense lines without `to_account_id`. Its `amount` and `base_amount` are **net** (BBB-101): `net = amount - the line's refund_lines`, whatever the refund date, and `base_amount = ROUND(net x rate_to_base)`, never a sum of rounded refunds. A line refunded in full is not in the view, so it is not a budget month, a listed outlay or a bill payment. A refund is never income and has no row of its own. Property value reads `transaction_lines` directly and needs the full amounts.
- **Opening balance of A for month M** = `opening_balance` + net movement from `opening_date` to the day before the 1st of M.
- **Closing balance of A for month M** = opening balance(M) + net movement in M.
- **Base value of a transaction** = `amount x rate_to_base`. Stored once; never changes when rates are updated. Editing keeps `rate_to_base` unless the date or account changes.
- **Base valuation of a balance on day d** = balance x `rate(account currency, d)`.
- **Income / operating expenses / capital expenses of a period** = sum of the net `base_amount` of `line_values` by category kind and class, dated in the period. Transfers are excluded. Property categories are expense categories, so they count here like any other (BBB-086).
- **Budget rows** (BBB-086): one row per active general category and one row for the `property_group` row; property categories have no rows. The group row's actual, previous month and 6-month average are sums of `line_values` with `category_scope = 'property'` (operating and capital); its plan is stored on the group row's id. The group row is left out while the Properties module is off and it has no plan and no amounts.
- **Expenses by category and the category x month heat map** (`category_months`, BBB-086): without a property or category filter every property-category line counts under the group row (one "Properties" item), also with only account or date filters; with `asset_id` or `category_ids` in the filter the property categories are listed individually (BBB-099).
- **Monthly result** = income - operating expenses (ADR-0009).
- **Cash flow** = monthly result - capital expenses.
- **Savings rate** = cash flow / income (empty when income = 0).
- **Loan balance** = the ordinary account balance:
  - `lent`: lending is a transfer into the loan account and a repayment is a transfer out of it, so the balance is positive;
  - `borrowed`: borrowing is a transfer out of the loan account and a repayment is a transfer into it, so the balance is negative.
  
  The amount still owed is the absolute value; the UI shows it as a positive number. The loan is archived automatically when the balance reaches 0.
- **Net worth on day d**, in base currency (ADR-0010, ADR-0015):
  - `+` base valuations of all non-archived account balances, loans included (`lent` positive, `borrowed` negative);
  - `+` asset value on day d (see asset_valuations) x `rate(asset currency, d)`, for assets not archived on d (`archived_at` empty or its date after d); for a sold or handed-over property `archived_at` is the disposal date, so it counts up to the day before (BBB-074), and the sale price is part of the sale account's balance from the sale date;
  - `-` remaining leasing obligations.
- **Remaining leasing obligation on day d** = (instalments_total - instalments due by d) x instalment + buyout_amount; 0 after `ended_at`.
- **Vehicle fuel consumption** (l/100 km) = litres of all fuel lines after a full-tank fill up to and including the next full-tank fill / km between their odometer readings x 100; average over the selected period.
- **Price per litre** = line amount / fuel_litres.
- **Vehicle cost per km** = operating expense lines of the vehicle in the period / km driven in the period (max - min odometer reading).
- **Reminder status:** `overdue` when due_date < today or the latest odometer >= due_odometer_km; `upcoming` within 30 days or 1 000 km.
- **Net-worth change decomposition** = monthly result - capital expenses + valuation changes (assets, FX, investment accounts). Capitalised capital lines count as valuation changes instead of capital expenses. BBB-037: the app has no decomposition view yet; `month_summary.net_worth_change` is the difference of two net-worth snapshots, so a flagged line is neutral there automatically (cash down, asset value up by the same amount, apart from FX differences). `capital_expenses`, `cash_flow` and the savings rate still include flagged lines, because they are cash leaving the accounts.
- **Asset P&L for a period** (`rental`) = income lines with that asset - operating expense lines with that asset; capital lines shown separately.
- **Asset yield** (`rental` only) = annual P&L / latest valuation. BBB-036: annual P&L = the result of the 12 months ending with the selected month; the valuation is the asset value on the last day of that period (see asset_valuations) x `rate(asset currency, that day)`; no yield without a value, with a value of 0 or without a rate.
- **Monthly cost per place** (`own_use`, `vehicle`) = operating expense lines with that asset in the month; for comparison only, no yield.
- **Property month figures** (BBB-035, command `property_month(month)` in `src-tauri/src/assets.rs`): for every asset of kind `real_estate` or `other` with role `rental` or `own_use` that is active or (BBB-074) disposed in month M or later (`substr(archived_at, 1, 7) >= M`), from `line_values` (so transfers and transfer parts of splits are excluded, amounts are `base_amount` with the stored `rate_to_base`) with `month = M`:
  - `income` = sum of lines whose category kind is `income`;
  - `costs` = sum of expense lines with class `operating` (the class of a category without one is `operating`);
  - `capex` = sum of expense lines with class `capital`, reported separately and never part of `costs` or `result`, whether or not the line increases the asset value (BBB-037);
  - `result` = `income - costs` (shown for `rental`; for `own_use` the UI shows `costs` as the monthly cost of living);
  - `totals`: `rental_income`, `rental_costs`, `rental_capex`, `rental_result` (sums over `rental` rows) and `own_use_costs`, `own_use_capex` (sums over `own_use` rows).
  Rows come sorted by name; a property without lines has zeros. BBB-074: a sold or handed-over property has a row (and counts in the totals) in every month up to and including its disposal month and no row after it, so lines dated after the disposal month are left out of the list (they still show on the detail page and in the month view). No schema change.
- **Property detail** (BBB-036, command `property_detail(asset_id, month)` in `src-tauri/src/assets.rs`, error `not_found` for an unknown asset): period = the 12 months `M-11 .. M`; same sources and classes as property month figures (`line_values`, lines with that `asset_id`, archived or not):
  - `rows`: one per category with income or operating expense lines in the period: `values` per month and `total`; income categories first, then by name;
  - `income`, `costs`, `capex`, `result` per month (`result = income - costs`) and `totals` (sums, plus `average_costs = round(costs / 12)`);
  - `capex_lines`: capital-class expense lines in the period (transaction id, date, description, category name, base amount, `increases_value` = the line is flagged; rental and own-use alike, TST-040), newest first; never part of `rows`, `costs` or `result`, flagged or not;
  - `value`, `value_date`: asset value on the last day of the period in the asset currency; `value_base` = value x `rate(asset currency, that day)` (empty without a rate); `yield_rate = totals.result / value_base` when `value_base > 0`;
  - `comparison`: every non-archived asset of kind `real_estate`/`other` with role `rental`/`own_use`, plus the asset itself: operating costs in the period and `average = round(costs / 12)`, sorted by costs descending. Each `costs` equals the sum of `property_month(m).costs` over the 12 months.
- **Property filter** (BBB-038): `list_transactions(month, asset_id?)` and `search_transactions(query, limit, asset_id?)` return only income and expenses with at least one line with that `asset_id` and no `to_account_id` (so transfers are never returned). Since BBB-101 this reads `transaction_lines`, so a purchase refunded in full stays in the list. All lines of such a transaction are returned. Each line has its `id`, the full `amount` and `base_amount = ROUND(amount x rate_to_base)`, `refunded` (in the purchase currency) and `net_base_amount` (the `base_amount` of `line_values`, 0 when refunded in full), so the UI can show and sum the property's part of a split. The transaction has the full `amount` and `base_amount`, `refunded` and `net_base_amount = ROUND((amount - refunded) x rate_to_base)`, rounded once. `year_summary(year, filter)` and `category_months(from_month, to_month, filter)` (BBB-099) take one `LineFilter` (`asset_id`, `category_ids`, `account_ids`, `from`, `to`; null or an empty list means no filter) and sum the `line_values` rows that match all its parts, joined to `transactions` for `account_id`; both dates are included and the id lists are bound as JSON for `json_each`. `year_summary` returns per month income, operating and capital expenses, and net worth with its change, which are null (not calculated) with any filter. `month_summary` (KPI bar), `year_total` and the budget never take a filter. Without a filter the sums are as before. `search_transactions` also matches the asset names of the lines when the setting `module_properties` is `1`. No schema change.
- **CSV export** (`export_csv(year?)`, `src-tauri/src/maintenance.rs`, BBB-101): one row per line of every transaction dated in the period, with its full amounts. The last two columns are the refunded amount of the line (purchase currency, positive, empty when nothing was refunded) and the net base amount with its sign (equal to the base column for income and transfers). Each payout of a refund dated in the period is its own row, after the transactions of the same day: kind `refund`, the purchase description, the receiving account, the received amount and currency, and the other columns empty. Adding up the expense rows of a year in the last column gives the year's expenses in the app.
- **Transactions view periods** (BBB-096, ADR-0023, `src-tauri/src/commands.rs`, no schema change):
  - `list_transactions(month, asset_id?)`: `month` is a period, `YYYY-MM` or `YYYY`; the filter is `substr(t.date, 1, length(?1)) = ?1`. The argument keeps its name `month`, so existing callers (the bills page, test helpers) are unchanged.
  - `list_accounts(month, from_month?)`: `balance` at the end of `month`; `month_change` is measured from the end of the month before `from_month` (default `month`). The whole year passes `Y-12` and `Y-01`, so opening = balance at 31 Dec of Y-1 and closing = 31 Dec of Y.
  - `year_total(year) -> MonthSummary` (field `month = "YYYY"`): the month summary is split into the flow part (income, operating, capital expenses and the expense plan of one month, from `line_values` and `budgets`) and net worth. The year folds the 12 month flows: income, operating and capital expenses, result and cash flow are sums; `savings_rate` = year cash flow / year income (empty when income is 0); `planned_expenses` = sum of the monthly expense plans; `left_in_budget` = planned minus the whole year's operating and capital expenses (all 12 months, also months without a plan); `net_worth` at 31 Dec of Y and `net_worth_change` against 31 Dec of Y-1 (two snapshots). Never filtered by property.
  - `year_budget(year) -> { planned_months, rows }`: `rows` merge `budget(month)` over the 12 months per category: `planned` = sum of all monthly plans (empty when no month has one), `actual` = the whole year's actual (all 12 months), `previous_actual` and `average` = 0. `planned_months` = number of months in the year with at least one expense plan above 0; the UI hides the budget card when it is 0.
- **Bill schedules** (BBB-039, commands in `src-tauri/src/bills.rs`, no schema change):
  - `active_from` is stored as the first day of the first period's month (`YYYY-MM-01`); the UI sends `YYYY-MM`. It is the anchor: a month is a due period when it is not before `active_from` and its distance in months from it is a multiple of the step (monthly 1, bimonthly 2, quarterly 3, yearly 12). The due date of a period is `due_day` clamped to the month's last day (31 -> 30 April, 28/29 February).
  - Validation: the asset exists (`not_found`) and is a property (kind `real_estate`/`other`, role not `vehicle`, else `bill_asset_invalid`); a new schedule on an archived property is refused (`asset_archived`); the category is a non-archived expense category of class `operating`, except the schedule's own category on update (`bill_category_invalid`); `invalid_frequency`; `due_day` 1..31 (`invalid_due_day`); `expected_amount` NULL or >= 0, in base-currency minor units (`invalid_expected_amount`); `grace_days` 0..60 (`invalid_grace_days`); `active_from` a valid month or date (`invalid_date`).
  - At most one schedule per asset and category at any time: a schedule whose range `[active_from, active_to or open]` overlaps another one of the same asset and category is refused (`bill_schedule_exists`). After a schedule is ended, a new one for the same category can start in a later month.
  - 12-month average (`bill_average(schedule_id?, input, month, today)` for the editor and `average` in the list): the same reference as the board's `expected` for `month` (see "Bill status", TST-036), computed from the schedule (or the edited draft: frequency, due day, grace days, start month; with `schedule_id` its not-applicable marks count too). `month` is the month selected in the KPI bar (the detail page period). `expected = expected_amount ?? average`.
  - `list_bill_schedules(asset_id?, month, today)`: all schedules (ended ones too, with `active_to`) with asset and category names, `average`, `expected` and `in_use` (the first due date is before `today`), sorted by asset name, category name, start.
  - `create_bill_schedule(input)`, `update_bill_schedule(id, input)`: `active_to` is kept; the asset cannot change (an `asset_id` other than the schedule's gives `bill_asset_mismatch`, an unknown id `not_found`).
  - `remove_bill_schedule(id, today)` returns `{ token, ended }`: a schedule in use gets `active_to = today` (kept for the bill history; `ended` = that date, an already ended one keeps its date); otherwise the row is deleted and `token` is an undo token for `undo_delete`.
  - Categories: `list_categories` returns `bills` (number of schedules, ended ones too) next to `usage`, `plans` and `rules`; `delete_category` counts bill schedules as usage (`category_in_use`); `merge_category` moves them to the target category, but is refused with `merge_bill_conflict` (nothing changed) when an asset has a schedule in the source and one in the target category whose ranges overlap, so the one-schedule-per-asset-and-category rule always holds.
- **Bill status for (schedule, month)** (BBB-040, `src-tauri/src/bills.rs`):
  - A month M has a status only when it is a due month of the schedule (anchor rule above) and its due date is not after `active_to`; otherwise `none` (no due date).
  - Deadline of a due month = its due date (`due_day` clamped to the month's last day) + `grace_days`.
  - Period window (by transaction date, inclusive; TST-029): window end = the later of the last day of M and the deadline of M; window start = the day after the window end of the previous period. The previous period is the month `M - step`, taken as a virtual period with the same rule even before `active_from` (so the first period's window has the same length as the others). For bimonthly, quarterly and yearly bills the window therefore covers the cycle months since the previous due month. Consecutive windows touch without overlapping or leaving gaps. Examples: monthly due the 10th with 7 grace days: October = 1..31 Oct, so a payment on 29 Oct counts for October (paid late); due the 28th with 7 grace days: October = 6 Oct..4 Nov, November = 5 Nov..5 Dec, so a payment on 3 Nov counts for October (BBB-040) and one on 5 Nov for November; due the 31st with 3 grace days: February = 4 Feb..3 Mar, March = 4 Mar..3 Apr.
  - Matching lines: `line_values` rows with the schedule's asset and category, `category_kind = 'expense'`, `expense_class = 'operating'` (same line source as the 12-month average: base currency via the stored rate, transfers and capital lines never count). A **payment** is one transaction's matching lines together (base sum, transaction date).
  - `expected` = `expected_amount` when set, else the average before the period (TST-036): for each due month of the schedule in `month - 12 .. month - 1` (not before `active_from`, not after `active_to`), the base sum of the matching lines dated in that period's window; a period counts when it has a payment, or when it is not marked not applicable and `today` is after its deadline. Average = sum of the counted periods / their number, rounded; 0 when none counts. A long-running monthly schedule therefore still divides by 12 (4 quarterly, 6 every 2 months, 1 yearly). The period being judged never pulls its own reference. The trend (BBB-041) builds its ledgers as of the last day of its last month.
  - **Payment allocation** (TST-029 reopened): the periods of a schedule are its due months from `active_from` (up to `active_to`). A period is **settled** when the payments assigned to it automatically are at least one and (`expected = 0` or their sum x 100 >= expected x 80, i.e. not below the unusual band; overpaid counts as settled). Payments assigned by hand and the "not applicable" mark do not make a period settled. Payments are assigned in two steps:
    1. Automatic, for every payment without a usable manual assignment, in date order (then transaction id): the **home** period is the one whose window holds the payment date (none before the first window or after the last period: the payment is ignored, as before). The payment goes to the next period (paid ahead) only when the home period is settled and not marked not applicable, and the next period exists, is not marked not applicable and is not settled; otherwise it stays in the home period and adds to its sum. So a payment dated in a period marked not applicable stays there (absorbed, the mark hides it) and never shifts into the next period. A payment never goes automatically to a period before its home period, and never more than one period ahead.
    2. Manual: a payment with a `bill_payment_overrides` row for the schedule whose `period` is still a due month is then added to that period. Because this runs after step 1 and manual payments never count as settled, a move by hand never shifts other payments: moving a second payment into an already paid period adds it there (e.g. unusual when the sum is over) and the original payment stays.
    - So: October paid on the 10th, a second payment on 25 October pays November (paid, not late); with October unpaid, the 25 October payment pays October (late after the 17th); two partial payments in one window add up before anything is paid ahead; a third full payment when October and November are both settled stays in October (unusual); with October marked not applicable its own payment stays in October and November stays pending. A user who always pays ahead keeps paying the next period. A payment that really belongs to an earlier period (e.g. October's bill paid on 3 November) is assigned by hand.
    - Forward only (owner decision 2026-11-29): the automatic pass never moves a payment to an earlier period, so a bill paid after its own window (e.g. October's bill paid on 3 November with 7 grace days and due day 10) lands on November and is moved to October by hand.
    - `paid` = base sum of the payments assigned to the period; the earliest assigned payment decides late or paid.
  - Status, first match wins: `skipped` (a `bill_skips` row for (schedule, M)); `unusual` (at least one payment and `expected > 0` and `|paid - expected| x 100 > expected x 20`; exactly 20% is not unusual, an expected 0 never is); `late` (at least one payment and the earliest assigned payment is dated after the deadline; TST-029; a payment assigned by hand to an earlier period is late when dated after that period's deadline); `paid` (at least one payment, the earliest on or before the deadline); `missing` (`today` > deadline, deadline = due date + `grace_days`); `pending` (not paid, deadline not passed).
  - `bills_board(month, periods, today, asset_id?)` returns `{ schedules, months, rows }`: `schedules` = number of all schedules (any property, ended or not; drives the sidebar item), `months` = the `periods` months ending with `month` (clamped to 1..24), `rows` = schedules of non-archived properties whose range overlaps those months (with `asset_id`: only that property's schedules, archived or not, used by the property page), sorted by property name and category name, each with `cells` per month: `month`, `status`, `due_date`, `deadline` (due date + grace days; before TST-029 it was the window end), `window_start`, `window_end` (null for `none`), `paid` (null without payments), `expected`, `payments: [{ transaction_id, date, description, amount, manual }]` (assigned to the period, by date; `amount` in base currency; `manual` = assigned by hand), `move_to` (due months among the two periods before and the two after, `YYYY-MM`, offered for moving a payment; empty when the period has no payments). `late` counts as paid: it is not counted in the sidebar badge or the dashboard card (only `missing` and `unusual` are), and the board summary adds it to "paid". Error `invalid_date` for a bad month.
  - Acknowledgements (BBB-090): each cell has `acknowledged` (true only for a `missing` or `unusual` cell with a `bill_acknowledgements` row for (schedule, month, status)), and the board has `problems: [{ schedule_id, asset_id, asset_name, category_name, month, status }]` = every `missing` or `unusual` cell of `rows` that is not acknowledged, newest month first, then in row order. The sidebar badge is `problems.length` of `bills_board(selected month, 1, today)` (one cell per row, so the number of bills with an open problem in the selected month); the dashboard card lists the same cells; the Bills page banner lists the problems of its 6 months (property filter applied).
  - `acknowledge_bill_problems(problems: [{ schedule_id, month, status }])`: inserts one row per item (idempotent, `month` as `YYYY-MM` or a date in the month), all or nothing in one transaction. Errors: `invalid_bill_problem` (status other than `missing`/`unusual`), `not_found` (schedule), `invalid_date`. It does not recompute the board: the UI sends the problems it listed.
  - `set_bill_payment_period(schedule_id, transaction_id, period | null)`: `period` stores or replaces the manual assignment (`YYYY-MM` or a date in the month); `null` deletes it (idempotent). Errors: `not_found` (schedule), `bill_payment_invalid` (the transaction has no matching line for the schedule), `invalid_date`, `bill_not_due` (not a due month of the schedule, also before `active_from` or after `active_to`). Any due month is accepted; the UI offers the two before and after.
  - `set_bill_skip(schedule_id, month, skipped)`: `skipped = true` inserts the row (idempotent) and is refused with `bill_not_due` when M is not a due month of the schedule (also before `active_from` or after `active_to`); `false` deletes it (idempotent, no check). `not_found` for an unknown schedule, `invalid_date` for a bad month.
- **Bills from recurring transactions** (BBB-041, no migration): a recurring rule is linked to a bill schedule by matching, not by a stored id. A rule pays a schedule when its template is an expense and has a line with the schedule's `asset_id` and `category_id`; the link lasts while the schedule is open (`active_to IS NULL`) and while the rule has not ended (it still has an open or future occurrence, `next_date` not NULL). An ended schedule keeps its cell statuses but has no linked rules and no recurring offer in any period; an ended rule lists no bills. Nothing else is needed for the status: a confirmed occurrence creates an ordinary transaction with that line, so the period whose window holds the occurrence date becomes `paid` (or `late` or `unusual`) by the rules above; an automatic rule does the same when `run_auto_recurring` generates it; a skipped occurrence creates no transaction and leaves the period `missing`/`pending`. An occurrence dated outside the period window (e.g. a rule on the 1st for a bill due the 28th with 0 grace days) counts for the period whose window holds its date; one dated after the deadline but in the window (a rule on the 20th for a bill due the 10th with 0 grace days) is offered for, and pays late, its own month.
  - `list_bill_schedules` adds `recurring: [{ rule_id, description }]` (linked rules as above; empty for an ended schedule).
  - Board cells add `recurring: { rule_id, date, description } | null`: for a `missing` or `pending` cell of an open schedule (`active_to IS NULL`; never for an ended one, BBB-041 fix RBILL-08), the earliest open due occurrence (date <= `today`, not created or skipped) of a linked rule that needs confirmation (`auto_confirm = 0`) dated in the period window; confirming it with `confirm_recurring(rule_id, date)` pays the period.
  - `list_recurring` and `pending_recurring` add `bills: [{ schedule_id, asset_name, category_name }]`: the open schedules the rule's template pays. In `list_recurring` an ended rule (no next date, shown as "ended" in Settings) has `bills = []`; a pending occurrence of a rule whose end date has passed still shows its bills, since confirming it still pays.
- **Bill trend** (BBB-042, `bill_trend(month, months)` in `src-tauri/src/bills.rs`, no schema change): `months` = the `months` months ending with `month` (clamped to 1..24, `invalid_date` for a bad month). Series = distinct (category, asset) pairs of `bill_schedules` on non-archived assets whose range overlaps those months (same overlap rule as the board), sorted by category name, then asset name. Each series has `values[i]` = `SUM(line_values.base_amount)` of lines with that asset and category, `category_kind = 'expense'`, `expense_class = 'operating'` and `line_values.month = months[i]` (calendar month of the transaction date, not the period window), or `null` when there is no such line. Returns `{ months, categories: [{ category_id, category_name }], series: [{ category_id, asset_id, asset_name, values }] }`; `categories` lists each category with at least one series once.
- **Goal progress** = sum of `goal_allocations` for the goal.
- **Left in budget** = planned expenses - expenses in the month.
- **Left to allocate** = planned income - planned expenses - planned goal contributions.
- **Monthly average of a category** = sum / number of months with a non-zero value (Excel mode) or / number of months in the period.

## Profiles (ADR-0019)

Each profile is a separate SQLite file with the full schema above: `<data dir>/profiles/<id>/budget.db`. `<data dir>` is `BBB_DATA_DIR` when set, otherwise the app data dir. The list of profiles lives outside the databases in `<data dir>/profiles.json`:

| field | notes |
|---|---|
| `profiles[].id` | folder name: slug of the name at creation (lowercase ASCII, Polish letters folded, other characters as `-`, max 20 chars, `profile` if empty) + `-` + 8 base-36 characters from the clock; never changes on rename |
| `profiles[].name` | editable display name, trimmed, required |
| `profiles[].avatar` | `odi-sage`, `odi-blue`, `odi-plum`, `odi-terracotta`, `odi-graphite`, `odi-mustard`, `initials` or `photo` (BBB-073: show the photo stored in the profile's `profile_photo` table; accepted only when that profile has a photo; if the photo is missing, e.g. after restoring an older backup, the app shows the initials) |
| `profiles[].created` | local date-time `YYYY-MM-DDTHH:MM:SS` |
| `last_profile` | id of the profile opened last, `null` before the first open |
| `show_picker` | `true` (default) = show the picker on start; `false` = open `last_profile` directly |

Missing fields take their defaults. The file is written to `profiles.json.tmp` and renamed, so a crash never leaves half a registry.

Settings inside each database (`settings` table) stay per profile (language, theme, modules, NBP, `backup_keep`).

- **Migration of the single database:** on start, when `<data dir>/budget.db` exists and `profiles.json` does not, the database is migrated and checkpointed, its categories are seeded if missing, and the file (with `-wal`/`-shm` if present) is moved to a new profile named "Mój budżet" or "My budget" (by its `locale` setting) with the `odi-sage` avatar; it becomes `last_profile`. Backups made before profiles (`*.db` files directly in `<root>/Bad Boy Budget/backups/`) are moved into that profile's backups folder; other files and folders there are left untouched.
- **Backups and exports** go to `<root>/Bad Boy Budget/backups/<profile id>/` and `<root>/Bad Boy Budget/export/<profile id>/`, where `<root>` is `BBB_DATA_DIR` when set, otherwise the Documents folder. The backup folder cannot be changed (BBB-078 removed `pick_backup_folder` and `set_backup_folder`); `backup_folder()` returns its path including the profile id.
- **Export file (`.bbb`):** a consistent SQLite copy of the profile database made with `VACUUM INTO` (works while the profile is open), written to `<target>.part` and renamed. The copy carries two extra `settings` rows, `profile_name` and `profile_avatar`, so an import can prefill them; they are removed from the imported database. The `profile_photo` table is part of the copy (BBB-073).
- **Import validation:** the file must open as SQLite, have `PRAGMA user_version` between 1 and the number of known migrations, and contain the tables `settings`, `currencies`, `accounts`, `categories`, `transactions` and `transaction_lines`. Otherwise `invalid_profile_file`; a higher `user_version` gives `profile_file_too_new`. The suggested name is `profile_name` from the file, else the file name without extension (max 40 chars); the avatar is `profile_avatar` if valid (`photo` only when the file has a readable photo), else `odi-sage`; the candidate also carries the file's photo as a data URL (`photo`, `null` when the file has none or predates migration 0003). The import copies the file with `VACUUM INTO` into a new `profiles/<id>/budget.db`, runs migrations and default settings, seeds categories if there are none (in the file's `locale`) and registers the profile. A failed import removes the half-made folder.
- **Delete:** first a last backup `backup-<timestamp>-before-delete.db` is written into the profile's backup folder `<root>/Bad Boy Budget/backups/<profile id>/` (kept, never removed with the profile; the usual `backup_keep` pruning applies), then the active connection is closed if it is that profile, the `profiles/<id>/` folder is removed, the registry entry is dropped and `last_profile` is cleared if it pointed there.
- **Commands:** `list_profiles` (profiles, `last_profile`, `show_picker`, the active id, the last profile's locale and `photos`: a map profile id -> `data:<mime>;base64,...` URL for every profile that has a photo), `create_profile(name, avatar, locale, photo)` (new database with migrations, default settings and categories in that locale), `open_profile(id)` (closes the active database, opens the selected one, runs its daily backup and returns its result `{ status: 'ok' | 'moved' | 'error', ... }`, sets `last_profile`), `rename_profile(id, name, avatar, photo)`, `set_show_picker(show)`, `export_profile(id)` (save dialog, returns the written path or `null` when cancelled), `pick_import_file()` (open dialog filtered to `*.bbb`, validates the file and returns `{ path, name, avatar, photo }` or `null`), `import_profile(path, name, avatar, photo)`, `delete_profile(id)` (returns the last backup's path), `close_profile()`. Data commands work on the active profile and return `no_profile` when none is open. Error codes: `name_required`, `invalid_avatar`, `not_found`, `profile_missing`, `invalid_profile_file`, `profile_file_too_new`, `photo_invalid`, `photo_too_large`.
- **Photo (BBB-073):** the `photo` argument of `create_profile`, `rename_profile` and `import_profile` is the profile's final photo as an array of bytes, or `null` for no photo (an existing photo is then deleted; omitting the argument means `null`). It is used only when `avatar` is `photo`; with any other avatar the photo is ignored and the stored one deleted, so the database and its export never hold a photo that is not shown. Rust checks it before anything is written: over 512 KB gives `photo_too_large`; anything that does not start with a PNG, JPEG or WebP signature (`RIFF....WEBP`) gives `photo_invalid`. `rename_profile` writes the photo through the open connection when the profile is active, otherwise it opens (and migrates) that profile's database. `list_profiles` reads each profile's photo through a read-only connection without running migrations; a missing file, a database without the `profile_photo` table (not opened since 0.0.3) or a stored blob that fails the signature check simply gives no photo.
