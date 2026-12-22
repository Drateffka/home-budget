# Data model

- **Last change:** 2026-12-01 (BBB-103)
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
| type | TEXT | `current`, `savings`, `cash`, `investment`, `loan` (ADR-0015), `credit_card` (BBB-088, migration 0011: behaves like `current`) |
| loan_direction | TEXT NULL | `loan` only: `lent` (receivable, someone owes me) / `borrowed` (payable, I owe someone) |
| counterparty | TEXT NULL | `loan` only: who the loan is with |
| due_date | TEXT NULL | `loan` only, optional |
| currency | TEXT FK -> currencies | |
| opening_balance | INTEGER | initial balance (minor units); for an existing loan = the amount still owed, positive for `lent`, negative for `borrowed` |
| opening_date | TEXT | balances are computed from this date |
| notes | TEXT | |
| sort_order | INTEGER | |
| archived_at | TEXT NULL | |

Migration 0011 (`0011_imports.sql`, BBB-088) is the single migration of phase 9. BBB-060 added the bank import tables to the same file, so if it fails before its COMMIT ends, the profile stays at version 10. If only turning foreign keys back on after the COMMIT fails, the profile is already at version 11.

- **Rebuild:** SQLite cannot change a CHECK, so the migration drops both views, creates `accounts_new`, copies every column by name, drops `accounts`, renames `accounts_new` to `accounts` and recreates the views as in 0010. The old table is never renamed first, because that could rewrite references in other tables. Only the CHECK on `type` changes.
- **Foreign keys:** for this migration only, they are turned off before BEGIN, because with them on DROP TABLE deletes the rows first. The setting is read back to check that it changed. After COMMIT or ROLLBACK the earlier setting is restored and read back. If it does not change, opening the profile fails and the connection is not used.
- **Check:** `PRAGMA foreign_key_check` runs inside the transaction before and after the SQL. The results are compared by table, rowid, parent and key number, counting identical entries. Any new violation rolls everything back; violations that were already there do not block the upgrade.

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
| scope | TEXT | `general` (default) / `property` / `property_group` (BBB-086, ADR-0022, migration 0008) / `vehicle` / `vehicle_group` (BBB-117, ADR-0026, migration 0015) / `trip` / `trip_group` (BBB-136, migration 0020) |
| fuel | INTEGER | 1 for the fuel category of the Vehicles module, else 0 (BBB-043, migration 0014); a partial unique index allows at most one; since 0015 only an active `vehicle` expense category |

Scopes (BBB-086): `general` is the ordinary list (income and expense). `property` is the list of property cost categories: always `kind = 'expense'`, with its own `expense_class`; an expense line with a property (asset of kind `real_estate`/`other`, role `rental`/`own_use`) must use one, and a line without a property must not (`property_category_required`, `property_required`; checked in `save_transaction`, `create_recurring` and `update_recurring_rule`; generated recurring occurrences are not re-checked). Income lines always use `general`; vehicle expense lines use `vehicle` (below). `property_group` is exactly one row, `kind = 'expense'`, `expense_class` NULL, the budget and dashboard line "Nieruchomości" / "Properties"; it is never used on a line (`invalid_category`), can only be renamed (`category_group_locked` for archive and delete) and holds the plan of the whole Properties line in `budgets`. Property categories have no plans (`set_budget` refuses them with `invalid_category`). Merge works only within one scope (`merge_scope_mismatch`, also for the group row and for merging a category into itself).

Vehicle scopes (BBB-117, ADR-0026, migration 0015): `vehicle` is the list of vehicle cost categories, always `kind = 'expense'` with its own class; an expense line with a vehicle (asset role `vehicle`) must use one (`vehicle_category_required`) and a `vehicle` category needs a vehicle (`vehicle_required`), checked where the property pairing is checked. `vehicle_group` is one row, the budget and dashboard line "Pojazdy" / "Vehicles", with the same rules as `property_group`. Defaults (seeded by 0015 and `seed_categories`, profile language, all operating): Paliwo / Fuel (`fuel = 1`), Ubezpieczenie / Insurance, Serwis / Service, Opony / Tyres, Parkingi / Parking, Autostrady / Motorways. 0015 rebuilds `categories` (foreign keys off, ids kept) for the new CHECK, clears `fuel` on every other category, and moves dev-build vehicle expense lines, template lines and import rules to the vehicle category of the same name, else to a new one (all or nothing, as 0008). `set_fuel_category` accepts only an active `vehicle` expense category (`invalid_fuel_category`); the flagged category cannot be archived or deleted (`fuel_category_locked`). Turning the module on changes no category.

Trip scopes (BBB-136, migration 0020, docs/analysis/phase8-trips.md section 3.2): `trip` is the list of trip cost categories, always `kind = 'expense'`, `operating`; `trip_group` is one row, the future budget and dashboard line "Podróże" / "Trips", with the same rules as the other group rows (`invalid_category` on a line, group locks, merge only within one scope). Defaults (seeded by 0020 on an existing profile that has categories and no `trip_group` row, and by `seed_categories` for a new profile, profile language): Transport / Transport, Noclegi / Accommodation, Jedzenie / Food, Atrakcje / Attractions, Ubezpieczenie / Insurance, Inne / Other. 0020 rebuilds `categories` (foreign keys off, ids kept) for the new CHECK; no line moves. Settings and merge (BBB-139): `create_category` accepts scope `trip` for expense categories only and always stores `operating`; `update_category` keeps `operating` on a trip category and NULL on the group row. `usage` in `list_categories` counts lines plus `trip_costs`; `delete_category` refuses a category used by either (`category_in_use`); `merge_category` works only within the trip scope and also moves `trip_costs`. `set_budget` refuses trip categories (`invalid_category`); the plan of trips is set on the `trip_group` row. Lines (BBB-137): an expense line with a trip must use a `trip` category (`trip_category_required`) and a `trip` category needs a trip (`trip_required`); an income line with a trip keeps a general income category. `budget_rows` and `query_category_months` (dashboard and summaries without a filter) fold `category_scope = 'trip'` into the `trip_group` row, as vehicles; the group row is left out while the Trips module is off and it has no plan and no amounts. Import rules (`import_rule_category_unavailable`) and the bank import review never offer `trip` or `trip_group` categories, and `suggest` returns no category when the remembered one is a trip category.

General income defaults (`seed_categories`, profile language, in this order): Wynagrodzenie / Salary, Odsetki / Interest, Dywidendy / Dividends (BBB-122 mockup, migration 0018), Zwroty / Refunds, Inne przychody / Other income. Migration 0018 adds the income category Dywidendy (Dividends with the `locale` setting `en`) to an existing profile: only when the database already has categories (a new profile gets it from `seed_categories`) and no income category is named Dywidendy or Dividends (trimmed, case-insensitive, archived ones included). Its `sort_order` is right after the general income category Odsetki or Interest (later general income categories move down by one), or after the last general income category when neither exists. No table is rebuilt.

Vehicle archive (BBB-043, `src-tauri/src/vehicles.rs`): `set_vehicle_archived(id, archived)` sets or clears `assets.archived_at` of a vehicle (`not_found`, `invalid_asset_kind` for other assets); archiving an archived vehicle keeps its date. Vehicles are created and edited with `create_asset` / `update_asset` (kind and role `vehicle`).

Fuel category before 0015 (BBB-043, replaced by BBB-117): when `module_vehicles` is set to 1 and no category has `fuel = 1`, the first active general expense category named "Paliwo" or "Fuel" (trimmed, case- and Polish-diacritics-insensitive) is marked, else a general `operating` expense category "Paliwo" / "Fuel" (profile language) is created and marked, in the same transaction as the setting. Turning the module off keeps the flag. `set_fuel_category` moves the flag to another active general expense category (`invalid_fuel_category` otherwise). Merging the fuel category moves the flag to the target.

New profiles (`seed_categories(locale)`): the general defaults as before, then the group row (sort order -1, so it is the first expense row of the budget) and ten property categories in the profile language: Czynsz / Rent and service charge, Ogrzewanie / Heating, Prąd / Electricity, Gaz / Gas, Woda / Water, Internet / Internet, Wyposażenie / Equipment (`capital`), Remonty / Repairs (`capital`), Ubezpieczenie / Insurance, Podatek od nieruchomości / Property tax; the rest `operating`.

Migration 0008 (SQL plus a Rust step in the same transaction, `src-tauri/src/property_categories.rs`): adds `scope`, recreates `line_values` with `category_scope`; on a database that already has categories it seeds the group row and the ten defaults in the `locale` setting (Polish without one) and moves dev-build data: every expense line with a property, every expense recurring-template line with a property, every import rule with a property and an expense category, and every bill schedule moves to the property category with the same name and class (names compared trimmed, case- and Polish-diacritics-insensitive), else to a new property category with the old name and class (one per old category). Only `category_id` changes, so monthly totals by kind and class stay identical; general categories, plans, income and vehicle lines are not touched. Anything that cannot be placed (a line or schedule whose category is missing or not an expense category) aborts the whole migration 0008: none of its changes are saved, `user_version` stays 7 and opening the profile fails with `migration_failed|<backup path>|<what>` (e.g. `bill_schedule 4`), shown in the profile picker with the backup path. Before any pending migration on an existing database (user_version 1 or more) with at least one transaction, `open_profile` writes `backup-<timestamp>-before-<first pending migration, 4 digits>.db` (e.g. `-before-0008` from version 7, `-before-0009` from version 8; BBB-090: before that it was named after the last migration, which was the same while only one was pending) into the profile's backup folder (if that fails: `migration_backup_failed|<detail>`, nothing is opened). Profile open, renaming a profile that is not open (TST-050), the single-database migration and backup restore make this backup; a `.bbb` import migrates its own copy, so the source file is the backup and the error has no path. An empty database (new profile) gets only the schema; `seed_categories` adds the rows.

Failed upgrade (TST-052): each migration is committed separately. If one fails, the earlier ones stay, and the next attempt goes on from the last finished one. The backup is from before this attempt, not from before the whole upgrade: when 0011 fails in an upgrade from version 2, the profile stays at version 10 and `-before-0003` has version 2; the next attempt makes `-before-0011` with version 10. Both `migration_failed` messages (with and without a backup) say that the update did not finish and that some changes may already be saved, because an error can also come after a COMMIT.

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
| archived_at | TEXT NULL | for properties (BBB-074) the disposal date `YYYY-MM-DD`: the day the property leaves net worth; set by sell / hand over, cleared by undo. Investments (BBB-122): the closing date `YYYY-MM-DD`, the same on the paired account. Other assets: set by archive (`datetime('now')`) |
| disposal | TEXT NULL | BBB-074, migration 0005: `sold` / `handed_over`; set exactly when a property's `archived_at` is set |
| sale_price | INTEGER NULL | sold only, >= 0, in the currency of `sale_account_id` (kept for realised gains, BBB-070) |
| sale_account_id | INTEGER NULL FK -> accounts | sold only |
| sale_transaction_id | INTEGER NULL FK -> transactions | sold with a price > 0: the transaction that books the price (ADR-0020) |
| disposal_note | TEXT | default `''` |
| property_type_id | INTEGER NULL FK -> property_types | BBB-085, migration 0007: set for properties (kind `real_estate`/`other`, role `rental`/`own_use`), NULL for other assets |
| created_at | TEXT NULL | migration 0016: the local date the asset was created (`create_asset`); NULL for assets created before 0016. Not used by the vehicle period choice (owner decision 2026-12-12); kept because 0016 is already applied |
| investment_type_id | INTEGER NULL FK -> investment_types | migration 0017 (ADR-0027): required for kind `securities` (checked in Rust, BBB-122); NULL for other assets |
| account_id | INTEGER NULL FK -> accounts | migration 0017 (ADR-0027): the paired account of an investment; unique when set (`idx_assets_account`) |
| purchase_transaction_id | INTEGER NULL FK -> transactions | migration 0017 (BBB-128, ADR-0020 amendment): the expense without lines that books a purchase paid from an account, the mirror of `sale_transaction_id` |

### investment_types (BBB-122, ADR-0027, migration 0017)

| column | type | notes |
|---|---|---|
| id | INTEGER PK | |
| name | TEXT | |
| sort_order | INTEGER | list order |

Seeded by 0017 in the profile language (the `locale` setting, as 0007 does for property types): Obligacje / Bonds, Akcje / Shares, ETF / ETF, Fundusze / Funds, Inne / Other. A new profile gets them again in its language when its categories are seeded, as long as no asset uses a type. No table is rebuilt by 0017, and `account_movements` and `line_values` do not change.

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
- `undo_property_disposal(id)`: `not_found`; `asset_not_disposed` when `disposal` is NULL; otherwise clears `archived_at`, `disposal`, the sale columns and the note, and deletes the sale transaction (one database transaction, no undo token). It never touches `purchase_transaction_id`.
- **Purchase paid from an account** (BBB-128, ADR-0020 amendment): `create_asset` / `update_asset` take optional `purchase_account_id` and `purchase_amount`; `list_assets` returns them (the account and amount of the linked purchase transaction, NULL without one). With an account: the asset must be a property (`invalid_asset_kind`), `purchase_date` is required (`date_required`), `purchase_price` > 0 (`purchase_price_required`), the account must exist and not be a loan (`account_required`) and not be archived unless the purchase already uses it (`account_archived`); when the account currency differs from the asset currency `purchase_amount` > 0 is required (`purchase_amount_required`), otherwise the price is booked; the account currency needs a rate on the purchase date (`missing_rate`). The save writes, in the same database transaction as the asset row, one `expense` without lines: `date` = the purchase date, `account_id`, `amount`, `rate_to_base` of the account currency, description "Zakup: <name>" / "Purchase: <name>" (profile language at save time), linked by `assets.purchase_transaction_id`. A later save with an account updates that transaction in place (same id); a save without an account clears the link and deletes it, so no orphan is left. Any refusal saves nothing.
- **System bookings** (BBB-128): an `income` or `expense` without lines is a system booking (sale, purchase, or a forgiveness on a loan account, BBB-049). `list_transactions` / `search_transactions` / `get_transaction` return `booking` (`sale`, `purchase`, `forgiveness`, or NULL) and `booking_asset_id` (the property of a sale or purchase). `update_transaction` refuses any system booking, and any transaction linked as a sale or purchase (`sale_transaction_locked`); `delete_transaction` refuses a sale or purchase (a forgiveness can be deleted); `undo_bank_import` refuses a batch with any of them; `suggest` skips every income or expense without lines. The analytical Excel export lists a purchase with the kind "Zakup nieruchomości" / "Property purchase" and an empty net amount (sales and forgiveness entries get their own kinds since BBB-049).
- Migration 0005 adds the columns and marks every property archived before it (kind `real_estate`/`other`, role `rental`/`own_use`, `archived_at` set) as `handed_over` with `archived_at = substr(archived_at, 1, 10)`, so they keep leaving net worth on the same day. Other archived assets (vehicles, metals, securities) are not touched.

### asset_valuations (ADR-0008, ADR-0010)

| column | type | notes |
|---|---|---|
| asset_id | INTEGER FK -> assets | |
| date | TEXT | |
| value | INTEGER | in the asset currency |
| source | TEXT | `manual` / `capitalised` (from a capital expense line) |
| included_moves | INTEGER | migration 0019 (TST-081): for a `manual` valuation of an investment, the sum of the paired account's `account_movements` deltas dated on the valuation day at the moment the valuation was saved (written again when it is edited); 0 for other rows. 0019 fills it for existing investment valuations with the current same-day sum, so their values do not change |
| | | PK (asset_id, date, source) |

Rules (BBB-033, `src-tauri/src/assets.rs`): `manual` rows are entered by the user, at most one per asset and date. Capitalised amounts are increments, not full values.

- **Capitalised amounts (BBB-037)** are derived, not written: every income/expense line with `increases_asset_value = 1`, an expense category of class `capital` and a property asset (kind `real_estate` or `other`, role `rental` or `own_use`; TST-040, was `rental` only), of an `expense` transaction (transfer parts excluded), is one capitalised increment of that asset dated with the transaction date. No row is inserted into `asset_valuations`, so edit, delete, undo, recurring copies and imports need no syncing, and two flagged lines on the same day do not collide on the primary key. A stored line whose category class or asset role later stops qualifying simply stops counting (and counts again when it qualifies). `capitalised` rows already in `asset_valuations` (none are written by the app; tests seed them) still count as increments, read-only.
- **Purchase valuation (BBB-084)** is derived, not written, like the capitalised amounts: a property (kind `real_estate` or `other`, role `rental` or `own_use`) with both `purchase_date` and `purchase_price` has a valuation of `purchase_price` (in the property currency) dated `purchase_date`, source `purchase`. Editing the purchase price or date moves it, clearing either removes it; nothing to sync, no migration, and existing properties with a purchase price get it at once. A `manual` valuation on the same date replaces it (the purchase row is then not listed). A purchase date in the future is allowed (the asset form never refused it) and the value counts from that date, like any dated value. Vehicles and other assets do not get it.
- **Currency of an increment:** the line amount when the account currency equals the asset currency; otherwise `round(amount x rate_to_base / rate(asset currency, transaction date))`, i.e. the stored base amount converted to the asset currency at the rate of the transaction date (`db::rate_to_base` lookup). Writing a flagged line whose asset currency differs from the account currency and has no rate is refused with `missing_asset_rate`.

- **Asset value on day d** (`asset_value`) = the latest `manual` or purchase value dated on or before d (BBB-084; a manual one on the purchase date wins), plus the capitalised increments (derived lines and stored rows) dated on or after that valuation's date and on or before d. TST-033 replaced the BBB-037 rule that a same-day capitalised amount is included in the valuation: an increment on the date of a manual valuation or of the purchase valuation is added on top of it, as one on any later day; increments dated before it are taken as included in it. Each increment is counted once: the manual and purchase values never stack (a manual one on the purchase date replaces the purchase row). With no manual valuation on or before d: the sum of capitalised amounts up to d. With no rows and no purchase valuation: no value (the asset adds nothing to net worth). **Refunds of an outlay (BBB-101)** are derived as well: each refund lowers the value from its own date, but only while its outlay is still added, so a refund of an outlay dated before the latest valuation changes nothing. This rule is in one place, `ValueChange::counts_after` in `src-tauri/src/assets.rs`. With N(c) = the value of `amount - c` in the asset currency (the date and rate of the outlay), a refund lowers the value by N(refunded before it) - N(refunded including it); refunds are taken by date, then id, so a full refund removes exactly what the outlay added. With no manual or purchase value, and every outlay refunded in full by day d, there is no value (not 0). The returned date is that of the latest change that counts, so it can be a refund date. BBB-084 replaced the BBB-033 rule "the purchase price is not a valuation": a property with a purchase price and date now counts towards net worth from its purchase date, which changes past months' net worth for such properties.
- Commands: `list_asset_valuations(asset_id)` (manual rows, the purchase valuation (`source = 'purchase'`, read-only) and all capitalised increments, newest first; on the same date capitalised increments come before the manual or purchase row they add to (TST-033), increments then by line id, refund id and value, all descending, so ties are deterministic; an outlay keeps its full amount and each of its refunds is its own row with a negative value, `source = 'refund'`, read-only (BBB-101); each row has `date`, `value`, `source`, and for derived rows `line_id`, `transaction_id`, `description` and `category`, for refunds also `refund_id`, otherwise null), `save_asset_valuation(asset_id, original_date, date, value, today)` (add when `original_date` is null, otherwise move/update that manual row; `today` is the local date from the front end, as for bills and recurring), `delete_asset_valuation(asset_id, date)` (manual only, returns an undo token, BBB-026). `list_assets` returns `value` and `value_date` (the latest value over all dates and the date of the newest row it uses).
- Errors: `not_found` (asset or manual valuation), `invalid_date` (not a real `YYYY-MM-DD`), `invalid_valuation_value` (negative), `valuation_date_taken` (another manual valuation on that date), `valuation_in_future` (TST-023: `date` after `today`, also when editing). Manual future-dated rows stored before TST-023 are kept and still count from their date on; they can be deleted, and saving one again needs a date no later than today. Capitalised increments can still be dated in the future (they follow the transaction date). Valuations of archived assets can still be edited. No schema change.

`account_valuations(account_id, date, value)` stays unused (ADR-0027): investment value updates are `manual` rows of the investment's asset. BBB-122 adds two date rules for investments to `save_asset_valuation`: `valuation_before_purchase` (no transfer in or opening balance on or before the date) and `valuation_after_sale` (on or after the closing date). A broken pair is refused with its pair error (see Investments).

### transactions

| column | type | notes |
|---|---|---|
| id | INTEGER PK | |
| kind | TEXT | `income` / `expense` / `transfer` (one transfer kind, ADR-0006) |
| date | TEXT | |
| description | TEXT | |
| account_id | INTEGER FK | source account (expense, transfer) or target account (income) |
| to_account_id | INTEGER NULL FK | transfer only |
| amount | INTEGER | total, in the `account_id` currency; > 0 for a transfer, any sign (0 included) for income and expense since BBB-113 (migration 0013) |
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
| amount | INTEGER | lines sum to the transaction amount; any sign (0 included) since BBB-113 |
| category_id | INTEGER NULL FK | required for income/expense lines |
| asset_id | INTEGER NULL FK -> assets | optional second dimension (ADR-0008) |
| to_account_id | INTEGER NULL FK | set when the line is a transfer part, e.g. loan principal |
| increases_asset_value | INTEGER | 0/1, capital lines of property assets only (kind `real_estate`/`other`, role `rental` or `own_use`; TST-040 added `own_use`). BBB-037: counts as a capitalised increment of the asset (see asset_valuations) |
| goal_id | INTEGER NULL FK -> goals | "paid from goal" (ADR-0009) |
| fuel_litres | REAL NULL | fuel lines of a vehicle only, optional (ADR-0016) |
| odometer_km | INTEGER NULL | optional; any vehicle line, typically fuel |
| full_tank | INTEGER NULL | 0/1, fuel lines only; consumption is computed between full-tank fills |
| trip_id | INTEGER NULL FK -> trips, ON DELETE SET NULL | the trip of a cost paid from an account (BBB-136, migration 0020; written from BBB-137); index `transaction_lines_trip` |

Indexes: `transactions(date)`, `transactions(account_id, date)`, `transactions(to_account_id, date)`, `transaction_lines(category_id)`, `transaction_lines(asset_id)`.

Signed amounts (BBB-113, migration 0013): an income or expense, and each of its lines, may have a negative amount or 0 (a correction, a return without a refund). The only CHECK left is `kind <> 'transfer' OR amount > 0` on `transactions`; the lines have none. Migration 0013 rebuilds both tables with foreign keys off (like 0011 and 0012: version 13 is in `REBUILD_MIGRATION_VERSIONS`, with the usual pre-upgrade backup `-before-0013`), keeps every row and id, recreates the indexes and drops and recreates the views `account_movements` and `line_values`. `line_values` keeps a line while `amount <> refunded` (was `>`), so negative lines count. Nothing else changes: `account_movements` adds income and subtracts expenses, so a negative expense raises the balance and lowers its category total, a negative income does the opposite, and every total (budgets, month summary, dashboard, year, reports, properties, bills) nets. Commands: `create_transaction` / `update_transaction` refuse a transfer amount <= 0 (`amount_positive`) and need a category on every income and expense line (`category_required`); recurring rules still need the amount and every line above 0 (`amount_positive`). A refund needs an expense with an amount above 0 (`refund_negative_purchase`), and an expense with refunds cannot be edited to an amount <= 0 (`refunded_amount_positive`). The bank import keeps storing absolute amounts with the kind from the sign, and does not offer an expense <= 0 as a purchase to refund.

Asset rules (BBB-034, `src-tauri/src/commands.rs`): `asset_id` is optional on income and expense lines and ignored on transfers (they store no lines). Every write checks that the asset exists (`unknown_asset`, also for recurring occurrences). `create_transaction` and `update_transaction` (`save_transaction`) also refuse an archived asset (`asset_archived`) unless the edited transaction already had a line with that asset, so editing keeps it. Recurring occurrences are generated from their template and keep its asset even after the asset was archived, like categories and accounts. Turning the Properties module off does not touch `asset_id`. `list_transactions`, `search_transactions` and `get_transaction` also return `imported` (`import_batch_id` is set, BBB-102). `list_transactions` and `search_transactions` return `asset_name` per line; `suggest` returns `asset_id` of the first line of the last transaction with that description. No schema change.

Value increase rules (BBB-037): `LineInput.increases_asset_value` (default false, so older recurring templates without the field still load) is stored on the line and returned by `list_transactions`/`search_transactions`. `save_transaction` refuses a flagged line unless the transaction is an `expense`, the line's category is an expense category of class `capital` and its asset has role `rental` (archived or not) (`value_increase_not_allowed`), and refuses `missing_asset_rate` when the asset currency differs from the account currency and has no rate. Recurring templates copy the flag; generated occurrences are not re-validated (a stale flag just does not count). Transfers ignore it. No schema change: the column exists since 0001.

Stable line ids (BBB-101, ADR-0024): `LineInput.id` is optional. `update_transaction` updates the lines whose id is in the input in place (`amount`, `category_id`, `asset_id` and `increases_asset_value`; `goal_id` and `to_account_id` stay; the fuel fields only when given, see Fuel fields below), deletes the other saved lines and inserts the lines without an id. An edit without any ids replaces all lines, as before BBB-101. Changing the kind to a transfer deletes all lines. Errors: `unknown_line` (an id that is not a line of this transaction, and any id in `create_transaction`) and `duplicate_line`. All checks and the write are one database transaction. The id is read from requests but never serialised, so recurring templates never contain it (creating, editing and merging included).

Fuel fields (BBB-044, `src-tauri/src/vehicles.rs`): `LineInput` has `fuel_litres`, `odometer_km` and `full_tank`. Create writes them. An update writes a field that is in the request (`null` clears it) and keeps a field that is left out, so a form that does not know them keeps the stored values. They are never serialised, so recurring templates and their copies have none. The checks run on the values the line will have after the save (the stored value for a field left out), in this order:
- `fuel_needs_vehicle`: any fuel field on a line that is not an expense line with an asset of role `vehicle`;
- `fuel_needs_fuel_category`: litres or full tank on a category other than the fuel category;
- `fuel_litres_invalid`: litres not above 0, above 500, or with more than 2 decimals;
- `odometer_invalid`: not between 0 and 2 000 000 (0 is accepted);
- `full_tank_needs_litres`: full tank without litres;
- `fuel_amount_positive`: any fuel field on a line with an amount of 0 or less.
`list_transactions` returns the three fields on each line (`full_tank` false when NULL).

Trip fields (BBB-137, `src-tauri/src/trips/costs.rs`, `src-tauri/src/trips/links.rs`): `LineInput` has `trip_id` (serialised only when set, so old recurring templates load) and `trip_shares` (never serialised; left out = keep the stored shares, `null` = everyone equally, a list = the split of section 3.6, checked with `checked_split` against the trip's participants). Checks in `ensure_category_scopes`, per line with a trip: `trip_not_found`, `trip_asset_conflict` (an asset and a trip on one line), `trip_category_required` (expense line without a `trip` category); a `trip` category without a trip gives `trip_required`. Shares on save: a line moved to another trip or detached (`trip_id` changed) loses its shares; a changed amount on the same trip keeps the people and clears the amounts ("Kwoty" becomes "Po równo"); a given `trip_shares` replaces them. `list_transactions`, `search_transactions`, `account_history` and `get_transaction` return `trip_id` and `trip_name` on each line. `delete_transaction` keeps the line shares in its undo rows, so Undo restores the tag and the split. Recurring: `create_recurring` and `update_recurring_rule` refuse a template with a trip line (`trip_recurring`); the template copy keeps `trip_id`, so a transaction with a trip cannot become recurring.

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
| refunds | trip_settlement_id | INTEGER NULL FK -> trip_settlements, ON DELETE CASCADE | set on refunds created by a trip repayment booked to an account (migration 0020, used from BBB-140) |
| refunds | excess_transaction_id | INTEGER NULL FK -> transactions, ON DELETE SET NULL | the income transaction that books the part of a refund above what was left on the line (TST-088, migration 0021) |

Indexes: `refunds(transaction_id)`, `refunds(date)`, `refund_lines(line_id)`, `refund_payouts(account_id)`. The migration recreates both views and changes no existing rows.

A refund has no edit: it is deleted and added again. Commands (`src-tauri/src/refunds.rs`; each write is one database transaction):

- `create_refund(input, today)` returns the id. `input` = `{ transaction_id, line_id, date, payouts: [{ account_id, amount, received }] }`. A refund covers one line, so it gets one `refund_lines` row, and its amount is the sum of the payout amounts. Older refunds can have several rows; everything that reads, deletes or restores refunds handles both. `received` is ignored when the currencies are the same. No exchange rate is needed. Errors, in this order: `not_found`; `refund_only_expenses`; `refund_negative_purchase` (an expense amount not above 0, BBB-113); `refund_purchase_in_future`; `invalid_date`; `refund_before_purchase`; `refund_in_future`; `refund_nothing_left` (on the whole purchase); `refund_line_invalid` (not a line of the purchase, a line with `to_account_id`, or nothing left on it); `account_required` (no payout, or an unknown account); `refund_too_many_accounts` (over 4); `refund_account_repeated`; per payout `account_archived`, `refund_payout_required` (amount not above 0), `refund_received_required` (another currency without an amount above 0); `refund_above_left|<left>|<currency>|<category>` (the sum is too large for an integer, or the part above what is left is larger than the last payout, or with another currency it leaves that payout nothing received or rounds to 0). TST-088: a sum above what is left is no longer refused. The excess (sum - left) is taken from the last payout: its `amount` is lowered by the excess and its `received` by the excess (same currency) or by `ROUND(received * excess / amount)` (another currency); a last payout equal to the excess (with more than one payout) is dropped. The excess is booked by `refunds::excess_income` as an income transaction on that payout's account, dated the refund date, with the purchase's description, one line in `refunds::other_income` (the general income category "Inne przychody" / "Other income", else "Inne" / "Other", created when none exists; shared with the trip repayment excess of BBB-140), and stored in `refunds.excess_transaction_id`. Such a transaction cannot be edited or deleted (`refund_excess_locked`). `delete_refund`, deleting the purchase (`delete_with_refunds`) and the bank import undo delete it too; the undo of a refund or purchase deletion restores it. The bank import uses the same function, so a refund decision above what is left books the excess the same way. A request without `line_id` (such as the old one with `lines`) is refused before these checks.
- `delete_refund(id)` returns an undo token (`not_found`).
- `list_refunds(period?, query?, asset_id?, limit?)` is read-only: refunds by their own date (`YYYY` or `YYYY-MM`; empty = all), newest first (date, then id). `asset_id` keeps refunds with at least one line on that asset (0 = any property, -1 = any vehicle since BBB-119) and still returns all their lines. `query` uses the same matching code as `search_transactions` on the purchase description, the categories, the receiving accounts, the amounts (the refund, each payout and each received amount) and, with the Properties module on, the property names. A blank `query` returns nothing; a null one does not search.
- `purchase_refunds(transaction_id)` returns all refunds of one purchase, in the same order and shape. `get_transaction(id)` returns one `list_transactions` row from any period (`not_found`).
- A refund row has `id`, `transaction_id`, `date`, `amount` and `currency` (of the purchase), `description`, `purchase_date`, `purchase_amount`, `purchase_refunded` (by all refunds of the purchase), `lines` (`line_id`, `category_id`, `category_name`, `asset_id`, `asset_name`, `amount`) and `payouts` (`account_id`, `account_name`, `currency`, `amount`, `received`).

Editing a purchase with refunds is checked before the other rules, in this order (values are in minor units; the UI formats them): `refund_kind_locked`; `refunded_amount_positive` (an amount not above 0, BBB-113); `refund_currency_locked|<currency>`; `date_after_refund|<earliest refund date>`; then for each refunded line `refunded_line_removed|<refunded>|<currency>|<category>` (also when the request has no ids) and `amount_below_refund|<refunded>|<currency>|<category>`. The category is always last because its name may contain `|`.

Deleting and Undo:

- `delete_transaction` also deletes the refunds (before the lines, because of the foreign key). One undo restores the purchase, lines, tags, bill assignments, refunds, refund lines and payouts. With refunds, the undo entry also stores the currency of the purchase's account and of every receiving account.
- Undo of a deleted refund checks in the same database transaction, in this order: the purchase exists with the same `created_at` (`undo_blocked`), has the same `updated_at` and is an expense (`refund_undo_conflict`); the refunded lines still belong to it (`undo_blocked`); the purchase's account and the receiving accounts exist (`undo_blocked`) and have the stored currencies (`refund_undo_conflict`); the refund date is not before the purchase date and no line would be refunded above its amount (`refund_undo_conflict`). Archived accounts are allowed.
- After `undo_blocked` and `refund_undo_conflict` the entry stays in the undo log; other errors remove it. Nothing is restored in part. As for every row, an id taken in the meantime (also of the refund itself) gives `undo_expired`.
- A payout counts as use of its account (`ACCOUNT_USES`), so the account cannot be deleted and its currency is locked (TST-046).

### trips, trip_participants, trip_costs, trip_cost_shares, trip_settlements (phase 12, migration 0020)

Module Trips (`module_trips`), docs/analysis/phase8-trips.md sections 3 to 5. Migration 0020 creates all tables of the phase; BBB-136 uses `trips` only.

| table | column | type | notes |
|---|---|---|---|
| trips | id | INTEGER PK | |
| | name | TEXT | trimmed, required (`trip_name_required`) |
| | destination, description | TEXT | default '' |
| | start_date, end_date | TEXT NULL | `YYYY-MM-DD`; CHECK end >= start (`trip_dates_invalid`, also for an invalid date) |
| | people | INTEGER >= 1 | head count for "Na osobę"; the app accepts 1 to 999 (`trip_people_invalid`) |
| | note | TEXT | planning note, default '' (BBB-140) |
| | archived_at | TEXT NULL | |
| | created_at | TEXT | |
| trip_participants | id, trip_id (CASCADE), name, is_me (0/1, at most one per trip), sort_order | | names for the settlement (BBB-140) |
| trip_costs | id, trip_id (CASCADE), date, description, category_id (FK categories), amount (> 0), currency (FK currencies), rate_to_base, paid_by (FK participants, SET NULL; NULL = the user) | | costs outside the accounts (BBB-138); index `trip_costs_trip` |
| trip_cost_shares | id, line_id (CASCADE) or trip_cost_id (CASCADE), participant_id (CASCADE), amount (NULL or >= 0) | | split of one cost; exactly one of line_id and trip_cost_id; unique per cost and participant (BBB-138, BBB-140) |
| trip_settlements | id, trip_id (CASCADE), from_participant, to_participant (both RESTRICT, different), date, amount (> 0), currency, rate_to_base, payment_transaction_id, excess_transaction_id (both SET NULL) | | recorded repayments (BBB-140); index `trip_settlements_trip` |

`line_values` gets `trip_id` (the line's trip). No trip table touches `account_movements`.

Trip total (`trips::trip_totals`, used by the list and the trip page):

- linked (BBB-138: one SQL, `trips::costs::LINKED_ROWS`, shared by the total and the cost list) = for each income or expense line with the trip (not a transfer part), `ROUND((amount - real refunds) * rate_to_base)` of its transaction, where real refunds are refunds without `trip_settlement_id` (so repayments never lower the total; a real refund does); income lines subtract; lines of transactions that are `trip_settlements.payment_transaction_id` and lines fully refunded by real refunds are left out;
- outside = sum of `ROUND(amount * rate_to_base)` of the trip's `trip_costs`;
- total = linked + outside; per person = ROUND(total / people); days = end - start + 1 and per day = ROUND(total / days), only with both dates.

Commands (`src-tauri/src/trips.rs`):

- `list_trips(include_archived, today)`: id, name, destination, dates, people, total, per person, archived, ended. A trip has ended when its end date (or, without one, its start date) is before `today`; a trip without dates has not. Not ended first (start date ascending, undated last), then ended by start date descending; ties by name.
- `get_trip(id)`: the header fields plus days, total, linked and outside totals, per person, per day, `linked_count` (transactions with a line on the trip) and `outside_count` (`trip_not_found`).
- `get_trip` also returns `participants` (id, name, is_me; sort order) and `costs` (BBB-138): the cost list, linked lines and outside costs together, sorted by date, then linked before outside, then id. A row has `kind` (`linked` / `outside`), `id` (line id or `trip_costs.id`), `transaction_id` (linked only), `date`, `description` (of the transaction for a linked line), `category_id`, `category_name`, `amount` and `currency` (the account currency for a linked line, net of real refunds, negative for income), `base_amount`, `paid_by` (outside only; NULL = the user) and `shares`.
- `create_trip_cost(input)` returns the id; `update_trip_cost(id, input)`; `delete_trip_cost(id)` (its shares go by cascade). Input = trip_id (ignored on update), date, description, category_id, amount (minor units of `currency`), currency, paid_by, split. Checked in this order: `trip_not_found`, `invalid_date`, `trip_cost_amount_positive`, `trip_category_required` (missing, not a `trip` category, or archived unless it is the cost's current category), `unknown_currency`, `invalid_participant` (payer not a participant of the trip), the split, `missing_rate`; `trip_cost_not_found` on update and delete. `rate_to_base` comes from `db::rate_to_base` at the cost date (the latest rate on or before it, else the earliest rate; 1 for the base currency); an update keeps the stored rate unless the date or the currency changes, as transactions do. Outside costs never touch accounts, KPIs, net worth or Środki.
- Split (`split`, docs/analysis/phase8-trips.md section 3.6): NULL = everyone, equally (no share rows); a list of `{ participant_id, amount }` of the ticked people: empty gives `split_empty`; unknown or repeated people give `invalid_participant`; all amounts NULL = equally among them (no rows when everyone is ticked); all amounts set = "Kwoty", each at least 0 and together equal to the cost amount, else `split_sum_mismatch` (also for a mix of NULL and amounts). An update replaces the rows.
- `create_trip(input)` returns the id; `update_trip(id, input)`; input = name, destination, description, start_date, end_date, people (empty dates become NULL).
- BBB-140: `create_trip` / `update_trip` take `participants` (optional; omitted = unchanged): `[{ id?, name, is_me }]`. An empty list removes all names (the typed head count stays); otherwise at least two names with exactly one `is_me` (`participants_invalid`), trimmed names not empty (`participant_name_required`) and different ignoring case (`participant_name_repeated`), ids of this trip (`invalid_participant`); `people` becomes the number of names. Kept ids keep their rows, new names are inserted, the order is stored in `sort_order`. A removed person must have no repayments (`participant_has_repayments`) and, unless it is the user, pay no outside cost (`participant_has_costs`); their share rows go, and every cost they had a share in switches from "Kwoty" to "Po równo" among the rest.
- BBB-140: `get_trip` also returns `note`, `categories` (`[{ category_id, name, amount }]`: the costs summed per category in base currency, ordered by the category sort order, zero sums left out) and `settlement` (null with fewer than two names): `balances` (per participant in their order: `paid`, `share`, `balance`), `transfers` (`[{ from, to, amount }]`) and `repayments` (`[{ id, from_participant, to_participant, date, amount, currency, base_amount, account_id, account_name }]`, by date). Formulas (analysis section 4): paid = costs paid by the person (linked costs and outside costs with `paid_by` NULL count for the `is_me` person); the share of a cost is its base value split by weights (no share rows: everyone 1; rows without amounts: the ticked people 1; rows with amounts: the amounts), each part rounded and the first person of the cost taking the rest, so the parts add up to the cost; balance = paid - share + base value of repayments sent - received. Transfers repeatedly match the largest debtor with the largest creditor and stop when either side is below 1.00 of the base currency (at most n transfers, in practice n - 1).
- BBB-140: `set_trip_note(id, note)` stores the note (trailing whitespace trimmed).
- BBB-140 repayments (`src-tauri/src/trips/settlement.rs`): `create_trip_repayment(input, today)`, `update_trip_repayment(id, input, today)` and `delete_trip_repayment(id)`; input = trip_id (ignored on update), from_participant, to_participant, date, amount, currency, account_id (optional). Checks: both people of the trip (`invalid_participant`), different (`repayment_same_person`), amount > 0 (`repayment_amount_positive`), `invalid_date`, `unknown_currency`, `missing_rate` (rate stored in `rate_to_base`, kept on update when date and currency stay), an account only when one side is the user (`repayment_account_needs_me`); with an account also `account_required`, `account_archived` and a date not after `today` (`date_in_future`). Everything runs in one SQL transaction; an update or delete first removes the old bookings (refunds with `trip_settlement_id`, the payment and excess transactions) and books again.
  - Received ("Ja" is the receiver, with an account): the amount is converted to the account currency (rates of the repayment date). The user's card payments of the trip (expense lines with the trip, not transfer parts, not repayment payments, dated on or before the repayment) are refunded oldest first, each up to what is left of the line, through `refunds::add_refund_in` with one payout to the chosen account (`received` in the account currency, the refund in the purchase currency at the repayment-date rates); the refunds get `trip_settlement_id`. What cannot be refunded is one income transaction on the account, description = the trip name, in the general income category "Inne przychody" / "Other income" (else "Inne" / "Other"; created when none exists), without a trip, stored in `excess_transaction_id` (TST-088 rule).
  - Paid ("Ja" is the payer, with an account): one expense on the account, description = the trip name, one line with the trip and the trip category "Inne" / "Other" (else the first active trip category), stored in `payment_transaction_id`.
  - The trip total ignores both (`LINKED_ROWS` adds repayment refunds back and leaves payment transactions out), so Razem and Na osobę never change; a real refund still lowers the total.
  - Locking (`repayment_locked`): `update_transaction` and `delete_transaction` of a payment or excess transaction; `delete_transaction` of a purchase with repayment refunds; `delete_refund` of a repayment refund; changing the trip of a line with repayment refunds in the editor or with `detach_trip_line`. `delete_trip` deletes the repayments with their refunds, payment and excess transactions before the trip.
- BBB-141: `compare_trips(ids, today)` (`src-tauri/src/trips/compare.rs`): 2 to 5 different ids, in the given order (`compare_count` otherwise; repeated ids count once; `trip_not_found`). Returns `trips` (id, name, dates, days, people, total, per_person, per_day, per_person_day = ROUND(total / (people x days)), outside_total, ended), `categories` (`[{ name, amounts }]`: the union of the trips' category totals by name, in category sort order, `amounts` per trip with null for none) and `lowest_per_person` / `lowest_per_person_day` (the trip id with the lowest value among ended trips that have it, null when fewer than two such trips; a tie goes to the first). The totals are the trip totals (linked + outside), so repayments never change them.
- `set_trip_archived(id, archived)` sets or clears `archived_at` (keeps the first date when archived again).
- `trip_candidates(trip_id)` (BBB-137): expense lines that are not transfer parts and have no trip and no asset, dated from 14 days before the trip start to its end (only start: up to the start; only end: from 14 days before it; no dates: all), by date: line_id, transaction_id, date, description, account_name, amount and currency (the account's), category_id and category_name (the current, general one); `trip_not_found`.
- `attach_trip_lines(trip_id, lines)` (BBB-137): `lines` = `[{ line_id, category_id }]`; in one database transaction sets `trip_id` and the given category on each line and returns the count. Errors: `trip_not_found`, `line_not_found`, `line_not_attachable` (not a free expense line as above), `trip_category_required` (missing, not an active `trip` expense category). The amounts move from their general category to "Podróże" in Budżet and Podsumowanie, also in months that are already planned (owner question 4).
- `detach_trip_line(line_id, category_id)` (BBB-137): clears the trip, deletes the line's shares and sets the given active general category of the line's kind (`category_required` otherwise); `line_not_found` when the line has no trip.
- `delete_trip(id)` in one database transaction: deletes the shares of the trip's lines, its repayments, moves every line of the trip that has a `trip` category to the active general expense category with the same name (trimmed, case-insensitive), else to the active general expense "Inne" / "Other", and refuses with `trip_delete_no_general_category` (nothing changed) when neither exists; then deletes the trip (participants, outside costs and their shares by cascade); lines keep their transactions and lose the tag (`ON DELETE SET NULL`). Income lines keep their general category. With the Trips module off, lines keep their trip and trip category and can still be edited (Quick add keeps offering the line's trip).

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

### vehicle_readings (migration 0016, module Vehicles, owner feedback 2026-12-12)

| column | type | notes |
|---|---|---|
| id | INTEGER PK | |
| asset_id | INTEGER NOT NULL FK -> assets | a vehicle |
| date | TEXT NOT NULL | the day the reading was saved in the vehicle dialog |
| odometer_km | INTEGER NOT NULL | 0-2 000 000 |

`UNIQUE (asset_id, date)`: a second change on the same day updates the row. Odometer readings are the union of expense lines with `odometer_km`, done reminders with `done_odometer_km` and these rows, ordered by date (on the same date: value, then lines, reminders, dialog readings). They count everywhere: cost per km, the latest odometer, reminder statuses and the done-dialog default, the lower-reading mark and the export's vehicle block. A lower value is saved and marked, never refused. `create_asset` / `update_asset` take optional `odometer_km` and `today`: for a vehicle, a value different from the latest reading (`vehicle_odometer(asset_id, today)`, also the dialog's prefill) is upserted for `today`; an empty or unchanged value saves nothing; out of range gives `odometer_invalid` before anything is saved. `vehicle_detail` returns `readings`, the readings of its period, for the mileage chart.

### vehicle_reminders (ADR-0016, module Vehicles)

| column | type | notes |
|---|---|---|
| id | INTEGER PK | |
| asset_id | INTEGER FK -> assets | role `vehicle` |
| kind | TEXT | `insurance`, `inspection`, `oil_service`, `tyres`, `other` |
| title | TEXT | editable label, e.g. "OC/AC renewal" |
| due_date | TEXT NULL | date trigger |
| due_odometer_km | INTEGER NULL | mileage trigger, >= 0; at least one trigger is set |
| repeat_months | INTEGER NULL | 1-120; next due date after completion; needs `due_date` |
| repeat_km | INTEGER NULL | > 0; next due mileage after completion; needs `due_odometer_km` |
| done_at | TEXT NULL | |
| done_odometer_km | INTEGER NULL | >= 0; mileage when done (migration 0014) |
| previous_id | INTEGER NULL FK -> vehicle_reminders | ON DELETE SET NULL; the reminder this one was created from on completion (migration 0014) |
| notes | TEXT | default '' (migration 0014) |
| acknowledged_status | TEXT NULL | `upcoming` / `overdue`: the status already seen (set when the Vehicles module opens); cleared when the reminder is saved, and set again at once because the save happens inside the module (the UI calls `mark_vehicle_reminders_seen` after the save, before the badge refreshes) (BBB-118, migration 0015) |

Migration 0014 rebuilds the table with these CHECKs and the index `(asset_id, done_at)`. Foreign keys stay on, since nothing references it. Old rows keep their triggers; a repeat that breaks a new CHECK becomes NULL and a negative due mileage becomes 0, so the copy cannot fail.

Commands (BBB-046, `src-tauri/src/vehicles/reminders.rs`):
- `save_vehicle_reminder(id, input)` adds or edits (asset, kind, title, triggers, repeats, notes; title and notes trimmed). Errors in order: `not_found` / `invalid_asset_kind` (not a vehicle), `vehicle_archived` (a new reminder, or a move, to an archived vehicle; an existing one can still be edited), `invalid_reminder_kind`, `name_required`, `reminder_trigger_required`, `invalid_date`, `odometer_invalid` (0-2 000 000), `invalid_repeat` (months 1-120, km >= 1), `repeat_needs_trigger`.
- `delete_vehicle_reminder(id)` deletes with an undo token; a reminder created from it keeps its row with `previous_id` NULL, also after Undo.
- `complete_vehicle_reminder(id, date, odometer_km, today)`: date defaults to today (`invalid_date`, `reminder_done_in_future`), the odometer is optional (`odometer_invalid`); the UI pre-fills it with `latest_odometer_km` from the list. `reminder_done` when already done. A repeating reminder gets the next one in the same transaction (see Formulas); the command returns its id.
- `undo_vehicle_reminder_done(id)`: `reminder_not_done`; `reminder_changed` when a reminder created from it differs from what completion created (edited or done since); otherwise deletes it and clears `done_at` and `done_odometer_km`.
- `list_vehicle_reminders(asset_id, today)`: `latest_odometer_km` and every reminder with its status (each reminder also carries its vehicle's `latest_odometer_km`, as in `reminder_alerts`, for the km left in the pill); open ones first (overdue, upcoming, scheduled, then by due date), done ones last, newest first.
- `reminder_alerts(today)`: upcoming and overdue reminders of active vehicles with the vehicle name and `seen` (BBB-118: true when `acknowledged_status` equals the current status), plus the badge count `unseen` (the ones not seen); empty with the module off. The dashboard card and the list on the Vehicles page show all of them, seen or not.
- `mark_vehicle_reminders_seen(today)` (BBB-118): called when the Vehicles module opens; sets `acknowledged_status` to the current status of every open, upcoming or overdue reminder of an active vehicle.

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

Pending occurrences of a rule = due dates (from start_date, up to today and end_date) later than `last_generated` and not in `recurring_occurrences`. Confirming or skipping records one row; `last_generated` then advances only over the contiguous run of handled dates, so handling a later item never drops older ones. Automatic rules record a `created` row for each generated date. Each generated transaction and its occurrence row are saved in one database transaction. A bank import does the same in its own transaction, with the bank's date on the transaction and the rule's original date on the occurrence (BBB-103).

Catch-up (TST-025): the transaction saved by Quick add is the first occurrence (`start_date` = its date, `last_generated` = `start_date`). `create_recurring(transaction_id, frequency, interval, auto_confirm, end_date)` returns the rule id (`end_date` optional, BBB-077; `end_before_start` when it is before the transaction date); Quick add then calls `catch_up_recurring(id, today)`, and `update_recurring(id, auto_confirm, end_date, today)` does the same catch-up after saving (`today` is the front end's local date; optional in `update_recurring`, and when it is missing nothing is generated until the next start). Both return `{ created, pending }`. For an automatic rule they create every due occurrence after the start date up to `today` (and up to `end_date`), each as its own transaction with its own date and a `created` row, the same way `run_auto_recurring(today)` does at app start for rules that fell behind. A rule that needs confirmation creates nothing (`created` = 0): its past occurrences are pending, `pending` is their count and `pending_recurring(today)` returns them. `update_recurring_rule(id, { template, frequency, interval, end_date, auto_confirm }, today)` (BBB-077) replaces the template (its `date` becomes `start_date`, its day `day`) and the schedule, keeps `last_generated` and the occurrence rows, and returns the same catch-up. It validates the template like `save_transaction` (`validate_transaction`, value increases; an archived asset only when the old template had it) plus `invalid_frequency`, `date_required` and `end_before_start`; on any error nothing changes. Because `last_generated` stays, a new schedule never generates dates on or before it. `list_recurring` also returns `start_date` and `template`. `next_date` in `list_recurring` is the earliest occurrence not yet handled: for an automatic rule after a catch-up that is the first occurrence after today; for a rule that needs confirmation it is the oldest pending one until it is added or skipped.

### import_rules

`id PK, pattern TEXT, match_type TEXT (contains/regex), account_id NULL FK, category_id FK, asset_id NULL FK, tag_ids TEXT NULL, priority INTEGER`

BBB-061 (2026-11-29): only `contains` is used. `pattern` is stored normalised (`similar::prepared`: words that are exactly "-" are left out, single spaces, lowercase, Polish diacritics folded) and compared with the bank's counterparty and title joined with a space and normalised the same way (2026-11-30, the "-" rule 2026-12-01). Order of rules: `account_id` set first, then longer `pattern` in characters, then higher `id`. The first matching rule is the only one that can be used. `priority` and `tag_ids` stay unused, and saving a rule never changes them. BBB-061 needed no migration. One rule for each `pattern` and `account_id` is enforced in Rust, not in the database.

Commands (`src-tauri/src/import_rules.rs`). A rule is `{ pattern, account_id, category_id, asset_id }`, and everything is checked in the database transaction that saves it:

| command | result |
|---|---|
| `list_import_rules()` | all rules by text, then account name and id. Each also has `id`, `account_name`, `category_name`, `asset_name` and `problem` (why it is not used, or null): `regex`, `too_short`, `account_archived`, `category_archived`, `category_not_allowed` (the group row), `properties_off`, `property_archived`, `not_a_property`, `property_required` or `property_category_required`. Only the first reason is returned |
| `create_import_rules(rules)` | creates all the rules or none, also for the checklist from history |
| `update_import_rule(id, rule)` | keeps `id`. An unchanged archived account, category or property is allowed, and so is an unchanged property when the module is off |
| `delete_import_rule(id)` | no undo |
| `suggest_import_rules()` | `{ proposals, unclear_kinds }`. Each proposal is a rule with the three names, `lines` (with the proposed category), `different` (lines of the same direction that the rule would match, but with another category or property) and `has_other_kind`. `unclear_kinds` is the number of descriptions without a proposal for which one direction alone would give a category. It only reads data (`import_rules/history.rs`) |
| `save_rule_in_import(token, id or null, rule)` | creates or changes a rule from the import prompt, and returns the rules of all rows as `[{ row_id, rule }]`. Both are in one database transaction. It does not change the session or what the review remembers. An old token gives `import_expired` and saves nothing |

Errors: `import_rule_too_short`, `import_rule_regex` (a regex rule cannot be edited), `import_rule_properties_off`, `import_rule_exists|[id, pattern, category name]`, `import_account_unavailable`, `import_category_unavailable`, `unknown_asset`, `asset_archived`, `property_required`, `property_category_required` and `not_found`. `import_rule_not_saved` is used only in the UI, when the call was not sent. Deleting a used account or category gives `account_used_by_rules|{ "names", "others" }` or `category_used_by_rules|{ "names", "others" }`, before `account_in_use` or `category_in_use`. The part after `|` is JSON, because the texts can contain `|`. `list_categories` also returns `import_rules` (the number of rules), and `merge_category` moves the rules in its transaction.

### Excel import report (BBB-062, temporary)

The last import report is kept as text in `settings` (key `excel_import_report`) of the profile created by the import, so the Import view can show it again. It goes away with the importer (ADR-0021).

The report is written in the import's own database transaction, before the commit. It is in the app language used for the import, which is also the new profile's `locale`, and it is not translated later. Its texts are all in `excel_import/report.rs`. `onboarding_done` is `1` in the new profile. Nothing else is stored for the import, so the schema does not change.

The Import view reads it with `excel_import_report()` (the active profile's report, or nothing) and saves it with `save_excel_report(text)` as a `.txt` file. These commands, `choose_excel_file`, `import_excel_file` and `cancel_excel_import` exist in every build (owner, 2026-12-03; features.md, "Excel import"). The prepared plan is kept only in memory, under a token, until it is imported, cancelled or replaced by another file.

### bank_accounts, import_batches, import_rows (BBB-060, BBB-102, BBB-103, ADR-0025)

Created by migration 0011, the single migration of phase 9 (see accounts). It also drops the unused `import_profiles` table. `ACCOUNT_USES` counts `import_rows` instead of it, but not `bank_accounts`. `bank` and `status` have CHECKs with the values below. `transactions.import_batch_id` already exists and is empty; it has no foreign key, so Rust checks it.

**bank_accounts**

| column | type | notes |
|---|---|---|
| number | TEXT PK, NOT NULL | in capital letters, without spaces, `'` or the `PL` prefix: 26 digits for a Polish account; other IBANs keep the country code. The checksum is valid, and the check digits are 02-98 |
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
| account_number | TEXT NOT NULL | the normalised bank number the row belonged to when it was saved (BBB-103): its own number, or its only possible number. Otherwise it is the group's number that is linked to the chosen account, read in the save transaction. If that is not exactly one number, the error is `import_account_number_unclear`. Later links do not change it, only restoring the row does. It is private like `raw`: the UI, logs and error texts never get it |
| row_key | TEXT | the bank's data that is compared, without the account (spec: Repeated rows and transfers). **Not unique:** identical rows are stored separately |
| booking_date, transaction_date | TEXT | `YYYY-MM-DD` |
| amount, currency | INTEGER, TEXT | signed amount in minor units, in the account currency |
| counterparty, counterparty_number, title | TEXT | original text; can be empty |
| raw | TEXT (JSON) | original fields, shown in the transaction details |
| status | TEXT | `created`, `linked`, `refund` or `skipped` |
| counted | INTEGER NOT NULL, default 1 | 0 or 1. 0 = the same payment as another row of the same import, kept only as bank data (BBB-103). It never takes part in the comparison and is never offered to restore. Without it, one payment would count as two stored rows and could hide a second real one |
| transaction_id | INTEGER NULL FK -> transactions, ON DELETE SET NULL | for `created` and `linked`; both sides of a transfer point to the same transaction |
| refund_id | INTEGER NULL FK -> refunds, ON DELETE SET NULL | for `refund`, and for `linked` when the row is a refund already in the app |

Indexes: `(account_number, row_key)`, `account_id` (for `ACCOUNT_USES`), `batch_id`, `transaction_id`, `refund_id`.

Statuses (BBB-103): `created` means that the import that stored the row created the transaction. This also covers an occurrence and both rows of a pair. `linked` means that the transaction or refund was already in the app, also for the second side of a transfer from an earlier import. A row with `counted = 0` has the same status, links, account and number as its main row.

- A `created`, `linked` or `refund` row with both ids NULL belongs to a deleted transaction or refund. It stays stored, so it stays hidden. Because SQLite can reuse ids, the links are cleared by the foreign key, and Undo of the deletion must restore exactly the same links (transactions and refunds).
  - The undo entry of a deleted transaction (with its refunds) or refund stores each of its rows (`bank_import/links.rs`): the id, both links and all the other columns. Before anything is restored, in the same database transaction, each row must still exist, have no links and have the same other columns. Otherwise the error is `import_undo_conflict` and nothing changes. Comparing every column also catches a new row with a reused id. This error removes the undo entry, because nothing in the app can bring the row back to its old state.
  - If the id of a transaction or refund is taken, the undo fails as a whole with `undo_expired`, so no link is restored. Other undo types, category merges, backups, `.bbb` files and deleting a profile never change a link in an open profile. Undoing a property sale deletes the sale transaction, and the foreign key clears its link. Selling the property again does not restore the link.
- Restoring a hidden row changes its `batch_id`, `account_id`, `account_number`, `status` and ids. Undoing that import removes the row, so it is new in the next import. The earlier import no longer owns that row.
- Undo is allowed only for the highest `import_batches.id`. It checks for refunds first, then removes the batch's refunds, transactions, rows and the batch itself in one database transaction. Transactions created by other imports or by hand are not changed.
  - The batch's transactions have its `import_batch_id`. Its refunds are in its rows with the status `refund`, so linked refunds stay. Lines, tags and bill assignments are removed with the transactions, and recurring occurrences keep their status. A property sale is never removed.
  - The locks are taken in the order `Db.active`, `Db.import`, `Db.undo`, and held until the undo log and the import session are cleared. This happens only after a successful commit. Deleting an account uses the same order and also clears the session, but not the undo log.
- A transfer side is free when no `import_rows` row has both its `transaction_id` and the account of that side.
- A property category merge, edit or split does not change `import_rows`.
- The last account chosen for Alior rows without a number is kept in `settings` (key `alior_row_accounts`): a JSON object. Each key is the sorted account numbers joined with a comma, and the value is the account id. An account that is no longer available is ignored, and so is a value that is not valid JSON. Deleting an account removes its id from this setting in the same database transaction, and removes the whole setting if it cannot be read. After the deletion, the import session is cleared, so a new account with the same id never gets an old choice. A refused or failed deletion changes neither. Undo of the deletion does not change the setting. `app_state` never returns this setting, because it contains full account numbers.

**Account number (BBB-060, `src-tauri/src/bank_import/numbers.rs`):**

- `create_account`, `update_account` and `complete_onboarding` read the optional `number` of an account. Without the field, or with null, the saved number stays; an empty text removes it. Errors: `invalid_account_number` and `account_number_taken|<account name>`. The account and its number are saved in one database transaction.
- `account_number(id)` returns the full number (or null) for the account form. No other command returns a full number.
- Deleting an account also deletes its `bank_accounts` row, and Undo restores the same row. If the number is in `bank_accounts` again, Undo gives `account_number_undo_conflict` before the other checks, restores nothing and keeps the entry.

**Row key (BBB-102, `bank_import/row_key.rs`):** `row_key` is a JSON array as text. The format is stored, so it must not change. Dates are `YYYY-MM-DD` and amounts are signed integers in minor units.

| bank | parts, in order |
|---|---|
| Erste | `"erste"`, booking date, transaction date, amount, currency, title, counterparty, counterparty's number |
| Alior | `"alior"`, booking date, transaction date, amount, currency, `[operation amount, its currency]`, sender, recipient, details, counterparty's number, whether the row has its own number (`true` / `false`) |
| Pekao, with a reference | `"pekao"`, `"reference"`, amount, currency, reference |
| Pekao, without a reference | `"pekao"`, `"columns"`, booking date, transaction date, amount, currency, counterparty, address, title, operation type, counterparty's number |

- **Texts** are in lower case with single spaces and keep their diacritics. In Alior and Pekao, `"` is removed from them before they are compared. Erste keeps it.
- **Account numbers** are compared without spaces, `'` and the `PL` prefix, in capital letters, also when they are invalid. The Pekao reference is compared without spaces at the ends and a leading `'`, and its case counts.
- The key has no own account, balance or row number. For Alior, only whether the row has its own number is kept, so a row without a number never equals a row with one. The key of a row without a number does not depend on its account. It is compared with every stored `account_number` that is in the row's "Produkty", also when the number is not linked (BBB-103).
- The Pekao currency is in the key because the same amount in two currencies is two different amounts. This can only make a row count as new, never hide it.

**Import session (BBB-060, `src-tauri/src/bank_import/`):** nothing from the files is written to disk. The session is in memory (`Db.import`), and there is at most one. It has a token and belongs to the open profile. Starting another import, `cancel_bank_import`, opening, closing or deleting any profile, or restoring a backup clears it and makes the token invalid. This also covers a start whose dialog or reading has not finished yet. No lock is held while the dialog is open or the files are read. An old token, or one from another profile, gives `import_expired`.

| command | result |
|---|---|
| `start_bank_import(bank, today)` | clears the old session, opens the dialog and reads the files. Returns the view, or null when cancelled; a failure leaves no session |
| `bank_import(token, today)` | the view, worked out again from the current accounts |
| `save_import_accounts(token, { numbers: [{ number_id, account_id or null }], groups: [{ group_id, account_id }] }, today)` | saves every choice in one database transaction and returns the view. All `new` numbers, and all groups with an account to choose, need a choice. null = "Do not import" |
| `change_import_row_account(token, row_id, account_id, today)` | changes the account of one Alior row without a number, in the session only. Returns the whole view, because other rows can change too |
| `hidden_import_rows(token)` | the hidden rows that "Show hidden" lists, as the last view found them: `reason` (`skipped` or `deleted`), `can_restore` and `row` |
| `restore_import_row(token, row_id, restored, today)` | restores a hidden row or hides it again, in the session only. Returns the view |
| `answer_import_overlap(token, row_id, answer, today)` | answers the question about rows with partly overlapping lists, in the session only. `answer` is `{ answer: 'same_transaction', row_id }`, `{ answer: 'add_as_new' }` or null (no answer). Returns the view |
| `import_refund_options(token, row_id, query, today, limit)` | purchases that a positive row can refund (see below). It changes nothing and accepts a blank `query` |
| `similar_import_rows(token, row_id, text)` | ids of the other rows with the same sign whose original counterparty and title (joined with a space) contain the text, or null when the text has fewer than 3 letters. Both are prepared with `similar::prepared`, like import rules. No bank text is returned. An unknown row gives `import_choice_invalid` |
| `save_bank_import(token, decisions, today)` | saves the import (see Saving an import) |
| `cancel_bank_import(token)` | clears the session; does nothing for an old token |
| `list_bank_imports()` | newest first: `id`, `date` (the local day), `bank`, `files`, `created` (transactions that are still in the app) and `can_undo` |
| `undo_bank_import(id)` | `import_not_latest`, `import_undo_refund\|<date>\|<description>`, `sale_transaction_locked`, `import_undo_blocked` |
| `transaction_bank_data(transaction_id)`, `refund_bank_data(refund_id)` | the bank rows of the transaction or refund, lowest amount first, or an empty list. Each row has `bank`, `imported_on` (the local day), `account_name`, both dates, `amount`, `currency`, `counterparty`, `counterparty_number`, `title` and `columns` (`name`, which is null for Erste, and `value`). Numbers are masked as in the session. An unreadable row gives `bank_data_unreadable` |

- **View:** `token`, `bank`, `files`, `accounts` (active ones, with their currency, opening date and the last 4 digits of their number), `numbers` (`new`, `linked`, `skipped` or `archived`, with their files, number of rows and currencies: from the rows, and for Erste also from the first line of each file; the check on save uses the same list), `groups` (Alior rows without a number, with the prefilled account) and `review`. `review` is null until every choice is made. Then it has the `rows`, the number of `hidden` rows that "Show hidden" lists, and the `summary` (`zero_amount`, `repeated`, `not_imported`, `before_opening`). Repeated rows are not in `rows`. `today` is used only for due occurrences.
- **Rows:** a row's id is its position among all rows of the session and does not change. The UI sends only ids and decisions. Amounts, dates, numbers and texts always come from the session. `problem` is `account_required`, `before_opening` (only Alior rows whose account can be changed) or `other_currency` (only Skip is allowed). `account_choices` is empty unless the account can be changed. `fields` has the masked original columns. `description` is the default description. It is built from the masked text and then masked again, so a number split between the counterparty and the title does not show. `category_kind` is `expense` or `income`. `allowed` lists the possible decisions: `category`, `transfer`, `refund` (positive rows only) and `skip`. With `other_currency` it is only `skip`, and with `account_required` or `before_opening` it is empty.
- **Matches (BBB-103, `repeats.rs`, `app_sides.rs`, `transfers.rs`, `matching.rs`):** each row also has:
  - `state`: `new`, `possible_duplicate`, `possible_pair`, `paired` or `linked`;
  - `matches`: each has the fields of its decision (`decision` and ids), `kind`, `date`, masked `description`, both accounts with their names, signed `amount` and `currency` on the row's account, `difference` (the row's amount minus the saved one), `has_bank_data`, `automatic`, and `blocked` (an error code, or null if it can be chosen);
  - `pairs`: the ids of rows that can be the other side, and `suggestion`: the decision to preselect, in the form used for saving, or null;
  - `notice`: `other_side_before_opening`, `transfer_before_opening` or null, and `closed_transfer_accounts`: accounts that cannot be the other side of a transfer;
  - `overlap`: null or `{ rows, answer }`, where `rows` are the rows that may be the same payment, each as `{ row_id, can_be_same }`. `can_be_same` is true if the row can be chosen as "Same transaction": the two lists, after earlier answers, share a number whose account can be imported. Any other choice gives `import_choice_invalid`. If an earlier answer is lost, its row is also in `rows` with `can_be_same` = false, even if it is no longer in the review. A row answered as `same_transaction` takes no decision, so `allowed` is empty;
  - `restored`, and `rules_allowed`: whether an import rule (BBB-061) may fill in the row. A row that asks about overlapping lists never gets a rule, also after an answer;
  - `rule`: the rule that can fill in the row with its current account (`id`, `pattern`, `category_id`, `asset_id`), or null. It is not part of what the session remembers, so it cannot cause `import_row_changed`;
  - `suggested_fragment`: the text that the prompt suggests, or null. The session prepares each row's text and fragment once, when the files are read. The prepared text is never sent.

  `allowed` can also have `same` and `pair`, and a restored row has no `skip`. Rust works out all matches, pairs and suggestions from the files, account choices, restored rows and overlap answers, never from other decisions. The UI keeps the decisions. It must not use the same match for two rows, except for the two sides of a transfer. It hides the incoming row of a chosen pair. After each new view, the UI keeps a decision only if it is still possible. An unchanged suggestion is replaced by the new one. Splitting a pair leaves both rows undecided.
  - **Comparison:** `maximum_matching` adds stored rows one at a time in a fixed order and moves earlier matches if needed (augmenting paths). A stored row that has a match never loses it. The result is therefore the largest matching, and it always uses the same stored rows. In one file, all rows with the same key and no own number have the same list. The general matching also covers rows with different own numbers.
  - **Lost answers:** "Same transaction" works only while `can_be_same` is true for its row. When a view shows that an answer no longer works, the session changes it to "no answer" and keeps only its row (`Overlap::ask_again`). So the question comes back, and stays until the user answers, even if no possible row is left. A saved "Add as new" keeps its rows with their flags. It works only if each possible row was in that answer, and only if none of them has changed from `can_be_same` = false to true.
  - **Candidate lists:** an earlier new row can match a later one only if its list is inside the later list. An answer "Same transaction" keeps only the numbers that are on both lists. For lists that are equal, inside one another or have nothing in common, the count is the smallest number of payments that explains every file and all stored rows. With lists that partly overlap, the count assumes different payments until the user answers.
  - **Stale review:** the session remembers every row's match result, candidate lists, hidden rows and occurrence templates. The save works them out again in its transaction, and any difference gives `import_row_changed`. The three commands that change the session and the account change command also refuse with this error if the data is no longer what the last view showed. After that, the UI must load the view again.
- **Refund options:** each option has `transaction_id` (saved) or `row_id` (a new row of this import), `date`, `description`, `account_id`, `account_name`, `amount`, `currency`, `lines` (`line_id`, `category_name`, `asset_name`, `amount`, `left`; empty for a new row) and `suggested`. Each is an expense in the row's currency, dated no later than the row, with something left on one line (TST-088: no longer at least the row's amount); other lines are not returned. A new row is a purchase only if its decision is a category. The options do not count other unsaved refunds, but the save does. Suggested options come first, then the newest. The search covers descriptions, accounts, dates, categories and amounts. A row dated after `today` has no options. A row that cannot be a refund gives `import_choice_invalid`.
- **Saving an import (BBB-102, `bank_import/save.rs`):** each row in the review needs exactly one decision, except a `before_opening` row, which takes none. An `account_required` row needs an account first. `decisions` is a list of `{ row_id, description, decision, ... }`:
  - `category`: `category_id`, `asset_id` (or null);
  - `transfer`: `other_account_id`, `other_amount` (needed only for another currency, in that account's currency);
  - `refund`: `transaction_id` and `line_id` of a saved purchase;
  - `refund_of_row`: `purchase_row_id`, a row of this import whose decision is an expense category;
  - `pair`: `pair_row_id`, sent only for the outgoing row. The incoming row has no decision;
  - `same_transaction` with `transaction_id`, `same_refund` with `refund_id`, or `same_occurrence` with `rule_id` and `occurrence_date`. These must be in the row's `matches`;
  - `skip` (not for a restored row).

  Any normal decision on a row with matches means "Add as new". Automatic links and pairs must be sent too. A hidden row and a row answered as `same_transaction` take no decision. A missing `description` counts as empty. It is saved only for a category, a transfer or a pair, with spaces at the ends removed. Amounts, dates, accounts, currencies and bank texts come only from the session.
  1. With the locks held, all decisions are planned and missing rates are found. The locks are then released for the NBP request, if one is needed (`src-tauri/src/nbp.rs`).
  2. With `Db.active` and `Db.import` locked again, the token, the profile and what the review showed are checked. One database transaction then plans everything again, saves the missing rates and the batch, and then saves in this order: refunds of saved purchases, new transactions, refunds of new purchases, all bank rows. Saved purchases come first, so a new transaction with a reused id is never refunded by mistake. Manual saves use the same checks (`save_transaction_in`, `add_refund_in`).
  3. After COMMIT, the session is cleared before the locks are released. After an error, everything is rolled back and the session stays.

  The result is `batch_id` (null when nothing needed saving; nothing is written, and the session stays until `cancel_bank_import`), `expenses`, `income`, `transfers`, `refunds`, `linked` (rows linked to a transaction or refund that was already in the app), `skipped` and `summary` (as in the view, with `repeated`). An occurrence counts by its type, and a pair counts as one transfer. The second row of a pair or occurrence and the second row of an overlap add nothing to these numbers; only the second row of an overlap counts as repeated.
  - **Transfer amounts:** a negative row is the account the money leaves, so its amount is `amount` and `other_amount` is `amount_to`. A positive row is the account that receives it, so `other_amount` is `amount` and the row's amount is `amount_to`. The bank row keeps its own account and signed amount. The other side stays free for a later import.
  - **What happens to a row:** a decided row is stored in `import_rows` with the status `created`, `linked`, `refund` or `skipped`, its own account and number and its original fields as they were read from the CSV, not masked. A row with another currency can only be `skipped`. Rows with amount 0, rows that are not imported and rows before the opening date are never stored. A row without an account blocks the save.
  - **Errors:** an error in one row is `import_row|<row id>|<error>`, and the UI shows the last part. The import's own ones are `import_decision_missing`, `import_decision_invalid` (an unknown id, or two decisions for one row), `import_row_changed` (also for a decision that the row does not need), `import_row_account_required`, `import_row_other_currency`, `import_account_unavailable`, `import_category_unavailable`, `import_other_amount_required`, `import_transfer_before_opening`, `import_refund_not_allowed`, `import_refund_currency`, `import_refund_row_invalid`, `import_match_unavailable`, `import_match_used`, `import_pair_invalid`, `import_transfer_twice`, `import_other_side_too_old`, `import_overlap_undecided`, `import_account_number_unclear` and `import_missing_rate|<currency>`. The errors of manual saves and refunds also appear there. Without a row: `import_expired`, `no_profile`, `invalid_date`, `import_choice_missing`, `import_row_changed` (what the review showed changed during the save) and database errors. The plain `missing_rate` code and its text do not change.
  - **Rates:** `nbp::fetch_rates` gets the download function as a parameter, so tests never use the network. Each request starts 14 days before its first date, covers at most 93 days and never ends after `today`. After a split, the next range also starts 14 days before its first date, so it always includes a working day. The timeout is 15 seconds per request. The answer must be from table A, for the requested currency, with valid and unique dates inside the range and rates above 0. Only the tables that are used are saved (`source = 'nbp'`), with a plain INSERT, so a saved rate is never replaced. `may_fetch` checks the three conditions before the request and again in the save.
  - **Known limit:** between the review and the save, a deleted category, property or purchase can have its id taken by a new one, like in an open Quick add or refund dialog. The save then uses the new one if it passes every check. Only accounts are protected from this.
- **Errors:** files give `bank_file_*`, `bank_zip_*`, `bank_files_too_large` and `bank_row_*` as `<code>|<file>`, `<code>|<line>|<file>` or `bank_file_other_bank|<bank>|<file>`. The file name is last, because it may contain `|`. Choices give `import_choice_missing`, `import_choice_invalid`, `import_account_unavailable`, `import_account_currency|<account name>`, `import_account_repeated` and `account_has_number|<account name>`.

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
- module toggles, all `0` by default (ADR-0014): `module_properties`, `module_vehicles`, `module_goals` (`module_loans` is no longer a default or read since BBB-048; an existing row is ignored), `module_budget` (BBB-124, migration 0017: set to `1` in an existing profile that has a budget row with `planned <> 0`, and by the Excel import when the file has a non-zero plan, else the default `0`), `module_investments` (BBB-122), `module_trips` (BBB-136, migration 0020);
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
    assets ||--o{ vehicle_readings : "odometer readings"
    investment_types ||--o{ assets : "investment type"
    accounts |o--o| assets : "paired investment"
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
- **Budget rows** (BBB-086, BBB-117): one row per active general category, one row for the `property_group` row and one for the `vehicle_group` row (sum of `category_scope = 'vehicle'`, left out while the Vehicles module is off and it has no plan and no amounts); property and vehicle categories have no rows. The group row's actual, previous month and 6-month average are sums of `line_values` with `category_scope = 'property'` (operating and capital); its plan is stored on the group row's id. The group row is left out while the Properties module is off and it has no plan and no amounts.
- **Expenses by category and the category x month heat map** (`category_months`, BBB-086): without a property or category filter every property-category line counts under the group row (one "Properties" item), also with only account or date filters; with `asset_id` or `category_ids` in the filter the property categories are listed individually (BBB-099).
- **Monthly result** = income - operating expenses (ADR-0009).
- **Cash flow** = monthly result - capital expenses.
- **Savings rate** = cash flow / income (empty when income = 0).
- **Loan balance** = the ordinary account balance:
  - `lent`: lending is a transfer into the loan account and a repayment is a transfer out of it, so the balance is positive;
  - `borrowed`: borrowing is a transfer out of the loan account and a repayment is a transfer into it, so the balance is negative.
  
  The amount still owed is the absolute value; the UI shows it as a positive number. Nothing is archived: a loan at 0 is settled by a computed rule (BBB-048).
- **Loans** (BBB-048, `src-tauri/src/loans.rs`): `list_loans(today)` returns every `loan` account not paired with an asset (`assets.account_id`), ordered like the accounts, with `direction`, `counterparty`, `currency`, `remaining` = |opening balance + all movements, future-dated ones included|, `base_remaining` (at the rate of `today`, NULL without a rate), `last_repayment` (`{date, amount}` of the latest transfer, or transfer line, that moved the balance towards 0, walking the movements by date then transaction id; a forgiveness is not a repayment), `due_date`, `overdue` (due date before `today` and remaining > 0), `settled` (remaining 0 and an opening balance or at least one movement), `settled_on` and `settled_by` (`forgiveness` when the latest movement is an income or expense without lines, else `repayment`). Movements are those of `account_movements` (transactions, transfer lines, refund payouts). `create_loan(input { direction, counterparty, amount, date?, account_id?, due_date? }, today)` checks the direction (`loan_direction_required`), the trimmed counterparty (`counterparty_required`), `amount > 0` (`amount_invalid`), the dates (`invalid_date`; `date` defaults to `today`) and the account (exists and not a loan: `account_required`; not archived: `account_archived`). In one database transaction it inserts the loan account (name = the counterparty, or "<counterparty> (n)" from 2 up when taken case-insensitively; currency of the account, or the base currency without one; due date) and either a transfer (account to loan for `lent`, loan to account for `borrowed`, empty description, the usual `missing_rate` check) or, without an account, the opening balance (`+amount` lent, `-amount` borrowed) on `date`. `list_accounts` returns `paired` (an asset has `account_id` = the account) and `investment_name` (that asset's name, else null); the bank import's account options carry the same `investment_name` (BBB-122). BBB-049: `list_loans` leaves out archived loan accounts. `forgive_loan(account_id, amount, date, today)`: the account exists (`not_found`) and is a loan (`account_required`); `date` is a real date (`invalid_date`) not after `today` (`date_in_future`); the balance (all dates) is not 0 (`loan_settled`); `0 < amount <= |balance|` (`forgiveness_amount_invalid`); the loan currency needs a rate on `date` (`missing_rate`). It inserts one transaction without lines on the loan account: `expense` when the balance is positive (lent), `income` when negative (borrowed), description "Umorzenie: <account name>" / "Forgiveness: <account name>" (profile language), and returns its id. Nothing is archived. `delete_transaction` deletes it (the undo of the forgiveness, with the usual undo token); `update_transaction` refuses it (`sale_transaction_locked`). The analytical export's Transactions sheet gives every system booking its own kind: "Sprzedaż nieruchomości" / "Property sale", "Zakup nieruchomości" / "Property purchase", "Umorzenie pożyczki" / "Loan forgiveness" (from the `booking` rule), each with an empty net amount.
- **Investments** (BBB-122, ADR-0027, `src-tauri/src/investments.rs`): an investment is an asset of kind `securities` (role `own_use`) with `investment_type_id` and `account_id` = its own account of type `investment`, same name, notes and currency.
  - **Pair check** (`pair_of`, run first by every investment command, refusing with nothing changed): `investment_account_missing` (`account_id` NULL or no such account), `investment_account_invalid` (the account is not of type `investment`), `investment_currency_mismatch`, `investment_archive_mismatch` (one side closed, or different closing days). Generic paths: `update_account` refuses a type change (`investment_account_invalid`) or currency change (`investment_currency_mismatch`) of a paired account; `set_account_archived` refuses a paired account (`investment_archive_mismatch`); `delete_account` refuses it (`investment_account_taken`); `update_asset` refuses another currency (`investment_currency_mismatch`) or kind (`invalid_asset_kind`) for a paired asset. `net_worth` never refuses.
  - **Value on day d** (`asset_value` for a paired asset): 0 from the closing date; else the latest `manual` valuation on or before d plus every `account_movements` delta of the paired account dated after it and on or before d, plus the same-day correction: the deltas dated on the valuation day now minus `included_moves` (TST-081). So a valuation includes the transfers of its own day that existed when it was saved, and a buy or sale entered later on that day (also an expense turned into a transfer, or a transfer moved to that date) counts on top of it; deleting or changing a same-day transfer after the valuation moves the value by the difference. Transaction and valuation ids are separate sequences and `transactions.created_at` (seconds, unchanged by an edit) cannot tell when an expense became a transfer, so the order is kept by this snapshot instead of a timestamp; without a valuation, the opening balance (when its date is on or before d) plus the movements up to d; no value before the first movement or opening balance. Never below 0. The value date is the latest movement or valuation used.
  - **Paid in** = the opening balance (opening date on or before the end date) + transfers into the paired account (`amount_to`) + transfer lines into it. **Withdrawn** = transfers out (`amount`). **Linked income** = income lines with `asset_id` = the investment, in its currency (line amount, or `round(amount x rate_to_base / rate(investment currency, line date))`; no rate sets `missing_rate`). **Gain** = value + withdrawn - paid in + linked income. **Return** = gain / paid in, NULL when paid in <= 0. After closing, the value is 0 and the gain is realised.
  - `list_investments(today)` returns `investments` (active first, by type order then name) with `id`, `name`, `type_id`, `type_name`, `currency`, `notes`, `account_id`, `value`, `value_date`, `paid_in`, `withdrawn`, `income`, `gain`, `return_rate`, `closed`, `closed_on`, `base_value`, `base_paid_in`, `base_gain` (at the rate of `today`, NULL without one) and `missing_rate`; plus `total_value` (sum of active `base_value`), `gain_rate` (sum of active `base_gain` / sum of active `base_paid_in`, NULL when that is 0) and `missing_rate`. The list reads the asset side and does not refuse a broken pair.
  - `investment_detail(id, today)`: the same fields plus `history`, newest first: `{date, kind, amount, account_id, account_name, transaction_id, category}` (`category` = the category name of a linked income line, else null) with kind `buy` (transfer or transfer line in, `amount_to`), `sale` (transfer out), `valuation`, `income` (a linked income line, converted), or `income`/`expense` for a transaction booked on the paired account itself. The chart points come with BBB-070.
  - `create_investment(input { name, investment_type_id, currency, notes, account_id?, pair_account_id?, date?, amount?, amount_to? }, today)`: checks the name (`name_required`, `asset_name_taken`; `account_name_taken` from the account), the type (`investment_type_required` when missing or unknown), `unknown_currency`, the date (`invalid_date`, `date_in_future`, default `today`), the paying account (exists and not a loan: `account_required`; a closed investment's account: `investment_closed`; archived: `account_archived`) and `amount > 0` (`amount_invalid`). One database transaction: the paired account (opening balance = `amount` on `date` when there is no paying account, else 0) or, with `pair_account_id`, an existing unpaired investment account (`investment_account_missing`, `investment_account_invalid`, `investment_account_taken`, `account_archived`, `investment_currency_mismatch`), renamed to the investment name, whose balance becomes the paid-in amount; then the asset; then with a paying account the first buy, a transfer from it (`amount`, and `amount_to` in the investment currency when the currencies differ: `amount_to_required`, `missing_rate`). Returns the asset id.
  - `update_investment(id, input { name, investment_type_id, notes })`: name and notes on both rows, the type on the asset.
  - `buy_investment(id, input { account_id, date, amount, amount_to?, all }, today)` / `sell_investment(...)`: a transfer from the account to the paired account / from the paired account to the account, empty description. Errors: `investment_closed`, `invalid_date`, `date_in_future`, `amount_invalid` (not > 0; a sale with `all` may be 0, then nothing is transferred), `same_account`, the account checks above, `sale_before_purchase` (a sale dated before the first transfer in or opening balance). `all = true` on a sale also closes: `archived_at` = the date on the asset and the account; refused with `valuation_after_sale` when a valuation is dated after it and `invalid_date` when the paired account has a movement after it.
  - `undo_investment_close(id)`: clears `archived_at` on both rows and deletes the closing transfer (the latest transfer out of the paired account on the closing date). `investment_not_closed` otherwise.
  - `delete_investment(id)`: deletes the asset, its valuations, the paired account (with its `bank_accounts` and `account_valuations` rows) and every transaction on or to it, with an undo token (kind `investment`) that restores them exactly, import links and recurring occurrences included. Refused with `investment_in_use` when linked income lines, transfer lines into the account, refund payouts, goals, import rows, import rules or recurring rules use it.
  - `save_transaction` refuses an investment on an expense line (`invalid_asset_kind`; income lines may link one), and any transaction on or to a closed investment's account dated on or after its closing date (`investment_closed`), also for the saved version when editing; `delete_transaction` refuses the same (so the closing transfer is undone only by `undo_investment_close`). Point 8: an expense becomes a buy by saving it as a transfer to the paired account (`update_transaction`); its lines are removed and its import link stays.
  - **Invested in a period** (`invested_in_period(from, to)`, dates inclusive): sum over transfers dated in the period of `round(amount x rate_to_base)` x (1 when the target is a paired account) - (1 when the source is), plus transfer lines into a paired account. A transfer between two investments adds 0; opening balances and linked income are not included. It can be negative.
  - **Types:** `list_investment_types` (`id`, `name`, `sort_order`, `usage`), `save_investment_type(id?, name)` (create or rename; `name_required`, `investment_type_name_taken`, `not_found`), `delete_investment_type(id)` (undo token; `investment_type_in_use` when an asset uses it), `reorder_investment_types(ids)` (all ids in the new order, else `not_found`).
- **Net worth on day d**, in base currency (ADR-0010, ADR-0015):
  - `+` base valuations of all non-archived account balances, loans included (`lent` positive, `borrowed` negative); accounts paired with an investment are skipped (BBB-122), so each investment counts once, through its asset;
  - `+` asset value on day d (see asset_valuations) x `rate(asset currency, d)`, for assets not archived on d (`archived_at` empty or its date after d); for a sold or handed-over property `archived_at` is the disposal date, so it counts up to the day before (BBB-074), and the sale price is part of the sale account's balance from the sale date;
  - `-` remaining leasing obligations.
- **Net worth parts** (BBB-051, `net_worth_parts(date)`, `src-tauri/src/net_worth.rs`): `{date, total, missing_rate, parts}`; each part is `{kind, account_type, amount, share, gain, types}` in the base currency, every item converted and rounded as in net worth, so `total` (the sum of the parts) and `missing_rate` equal `net_worth(date)`. Kinds in order, each left out when 0: `accounts` per account type (`current`, `credit_card`, `savings`, `cash`, `investment`, then any other non-loan type; accounts opened on or before the date and not paired with an investment), `lent` (loan accounts with direction `lent`), `properties` (assets of kind `real_estate` or `other` with role `rental` or `own_use`; shown also when 0 if one has a value; `gain` = the sum of their gains at the date: value at the date - purchase price - capital outlays up to the date, the sale price instead of the value once sold on or before the date, converted at the date's rate), `investments` (paired `securities` assets with a value; `gain` = the investment gain at the date in base currency, `types` = `{name, amount}` per investment type in type order, name empty without a type), `other_assets` (any other asset with a value, e.g. vehicles or a security without an account), `borrowed` (loan accounts with direction `borrowed`, negative), `leasing` (minus the remaining leasing obligations). `share` = amount / the sum of the positive asset parts, only for positive parts other than `borrowed` and `leasing`; else null. A part whose rate is missing is left out and sets `missing_rate`.
- **Funds ("Środki", BBB-131)** on day d (`net_worth::funds`): the sum of the balances of accounts opened on or before d that are not paired with an investment and not of type `investment`, each converted and rounded as in net worth: current, savings and cash accounts, credit cards (negative), loans given (positive) and received (negative). `MonthSummary` has `funds` and `funds_change` (at the same dates as its net worth), and `net_worth_parts` has `funds` (= the account parts other than `investment` plus `lent` and `borrowed`).
- **Remaining leasing obligation on day d** = (instalments_total - instalments due by d) x instalment + buyout_amount; 0 after `ended_at`.
- **Vehicle fuel consumption** (l/100 km, BBB-044 `fuel_log(asset_id, from_month, to_month)`): fuel lines are the vehicle's expense lines with litres or the fuel category; readings and litres come from `transaction_lines` joined to `transactions` (a fully refunded fill still counts), money from `line_values`. Fills are ordered by date, odometer (none last) and line id. A segment runs from a full-tank fill with a reading to the next one; its litres are those of every fuel line after the start up to and including the end. It is skipped with `lower_reading` (its start or end reading is lower than an earlier reading of the same vehicle, done reminder readings included), `missing_litres` (a fuel line in it has no litres) or `no_distance` (km <= 0). The period average = sum of litres / sum of km x 100 over the valid segments whose end fill is in the period.
- **Price per litre** = `base_amount` from `line_values` / fuel_litres, rounded to minor units; a fully refunded fill has none. Monthly and period averages are weighted by litres (sum of amounts / sum of litres).
- **Vehicle page** (BBB-045 `vehicle_detail(asset_id, month)`): the 12 months up to the chosen month; a row per operating expense category of the vehicle (sorted by total, largest first) with monthly values and the 12-month total, monthly cost totals and the monthly average (see Vehicle monthly average); capital lines and income lines are listed apart and never change the costs; the distance and cost per km below; the fuel log of the same 12 months. Amounts come from `line_values` (base currency, net of refunds). Errors: `not_found`, `invalid_asset_kind` (not a vehicle).
- **Vehicle cost per km** = operating expense lines of the vehicle in the period / km driven in the period. km = the last reading on or before the period end - the last reading on or before the period start (the first reading in the period when there is none before). Not shown when both ends are the same reading, with no reading, or km <= 0. Readings (lines with an odometer and done reminders with a done odometer) come from `transaction_lines` (a fully refunded line still has its reading); money comes from `line_values`.
- **Vehicle monthly average** (BBB-045, BBB-047): operating costs of the period / `avg_months`, rounded to minor units. `avg_months` counts the months from the later of the period start and the vehicle's start month (the purchase date's month, else the month of its first line) up to the period end, at least 1. Both commands return `avg_months`.
- **Vehicle filter** (BBB-119): the `asset_id` of the line filter (`list_transactions`, `search_transactions`, `range_months` (`year_summary` before BBB-125), `category_months`) is null for any, `0` for all properties, `-1` for all vehicles (asset role `vehicle`), `-2` for all investments (asset kind `securities`, BBB-051), else one asset id.
- **Vehicle comparison** (BBB-047 `vehicle_comparison(from_month, to_month)`): one row per active vehicle, sorted by name: operating costs of the period, average monthly cost (see Vehicle monthly average), km and cost per km as on the vehicle page, the litres and consumption of the fuel log for the same period, and `fuel_costs` (the `line_values` base amounts of lines in the fuel category, summed like the operating costs). The same 12 months give the same figures as `vehicle_detail`. Archived vehicles are left out; the UI shows the table with two or more vehicles. Error: `invalid_period` (a month that is not `YYYY-MM`, or the first after the last). Each row and `vehicle_detail` also carry `start_date` (owner decision 2026-12-12): the date of the first transaction line on the vehicle, NULL without lines. The period dropdown offers the years from its year to the selected year.
- **Reminder status:** latest odometer = the highest reading dated on or before today (lines and done reminders). `overdue` when due_date < today or the latest odometer >= due_odometer_km; `upcoming` when due_date <= today + 30 days or the latest odometer >= due_odometer_km - 1 000; else `scheduled`. With both triggers the worse status wins. Done reminders have no status.
- **Next reminder on completion:** same asset, kind, title, repeats and notes, `previous_id` = the done one. `due_date` = done date + `repeat_months` (for `insurance`: the previous due date + `repeat_months`), the day clamped to the month's last day; `due_odometer_km` = done odometer + `repeat_km`, or the previous due mileage + `repeat_km` without a done odometer. A trigger without its repeat is not carried over.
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
  - `gain` (BBB-070, `property_gain`): null unless the asset is a property with a purchase price and not handed over. `purchase_price`; `outlays` = the sum of the value changes from outlays marked "increases value" (stored `capitalised` rows, flagged capital lines converted to the asset currency, minus their refunds), all dates; `cost_basis = purchase_price + outlays`; `value` = the current `asset_value` (all dates), or for a sold property the sale price converted from the sale account currency at the sale date's rates (null without a rate, 0 for a sale for nothing); `gain = value - cost_basis`; `gain_rate = gain / cost_basis` when `cost_basis > 0`; `realised` = sold.
- **Value series** (BBB-070, `asset_value_series(asset_id, today)` in `src-tauri/src/assets.rs`, `not_found` for an unknown asset): `[{date, value}]` oldest first, in the asset currency. Candidate dates: for a property the dates of `query_valuations` (manual, purchase, capitalised, flagged lines and their refunds); for an investment its manual valuations, every `account_movements` date of the paired account and the opening date with a non-zero opening balance. Plus the end: `today`, or the disposal or closing date (`archived_at`). Dates after the end are left out. Each date gets `asset_value` on that day (0 from the end date on); a date without a value is skipped, and a point is kept only when its value differs from the previous point, except the end point, which is always kept. Vehicles and other assets return an empty list.
- **Property filter** (BBB-038): `list_transactions(month, asset_id?)` and `search_transactions(query, limit, asset_id?)` return only income and expenses with at least one line with that `asset_id` and no `to_account_id` (so transfers are never returned). Since BBB-101 this reads `transaction_lines`, so a purchase refunded in full stays in the list. All lines of such a transaction are returned. Each line has its `id`, the full `amount` and `base_amount = ROUND(amount x rate_to_base)`, `refunded` (in the purchase currency) and `net_base_amount` (the `base_amount` of `line_values`, 0 when refunded in full), so the UI can show and sum the property's part of a split. The transaction has the full `amount` and `base_amount`, `refunded` and `net_base_amount = ROUND((amount - refunded) x rate_to_base)`, rounded once. `year_summary(year, filter)` and `category_months(from_month, to_month, filter)` (BBB-099) take one `LineFilter` (`asset_id`, `trip_id`, `category_ids`, `account_ids`, `from`, `to`; null or an empty list means no filter; `trip_id` (BBB-142) is 0 for lines with any trip or a trip id for one trip, matched on `line_values.trip_id`, and with it `category_months` returns the trip categories themselves instead of the folded "Podróże" row) and sum the `line_values` rows that match all its parts, joined to `transactions` for `account_id`; both dates are included and the id lists are bound as JSON for `json_each`. `year_summary` returns per month income, operating and capital expenses, and net worth with its change, which are null (not calculated) with any filter. `month_summary` (KPI bar), `year_total` and the budget never take a filter. Without a filter the sums are as before. `search_transactions` also matches the asset names of the lines when the setting `module_properties` is `1`, and the trip names of the lines when `module_trips` is `1` (BBB-142). Refund lines in `list_refunds` carry the `trip_id` of their purchase line (BBB-142). No schema change.
- **CSV export** (`export_csv(year?)`, `src-tauri/src/maintenance.rs`, BBB-101): one row per line of every transaction dated in the period, with its full amounts. The last two columns are the refunded amount of the line (purchase currency, positive, empty when nothing was refunded) and the net base amount with its sign (equal to the base column for income and transfers). Each payout of a refund dated in the period is its own row, after the transactions of the same day: kind `refund`, the purchase description, the receiving account, the received amount and currency, and the other columns empty. Adding up the expense rows of a year in the last column gives the year's expenses in the app. BBB-143: a column "Podróż" / "Trip" (the line's trip name, empty otherwise) after the category. When the profile has at least one trip, three more files with the same suffix are written to the export folder (the command still returns the transactions file path): `trip_costs-<suffix>` (outside costs: trip, date, description, category, amount, currency, rate, base amount, paid by; the payer is empty for the user), `trip_cost_shares-<suffix>` (one row per stored share: trip, date and description of the cost, source "z konta"/"poza kontami" or "account"/"outside", person, amount (empty = equal share), currency) and `trip_settlements-<suffix>` (trip, date, from, to, amount, currency, rate). The year filters them by the cost, line or settlement date. Headers follow the profile language; UTF-8 with BOM, commas, CRLF.
- **Analytical Excel export** (`export_analysis(from, to, path)`, BBB-115): one `.xlsx` (the `zip` crate and plain SpreadsheetML, values only) for the dates `from`..`to` inclusive, all transactions, no filters (`invalid_period` when `to` is before `from`). Sheet 1 "Podsumowanie" / "Summary": a title row with the profile name, the period totals (with the Investments module on, a row "Zainwestowano" / "Invested" after "Średnia stopa oszczędności" / "Average savings rate", equal to `invested_in_period(from, to)`, BBB-051), the block "Majątek netto na koniec okresu" / "Net worth at the end of the period" (BBB-051: header "Część" / "Part", "Kwota" / "Amount", "Udział" / "Share"; one row per `net_worth_parts(to)` part in its order with the part's share, the investments part split into "Inwestycje: <type>" / "Investments: <type>" rows with share = type amount / the sum of the positive asset parts; a bold total row "Majątek netto" / "Net worth" = `net_worth(d)`, where d = the earlier of `to` and `today` (TST-083, `export_analysis(from, to, path, today)`); when d is before `to` the title row has d as text in column B, and "Majątek netto na końcu" / "Net worth at the end" and the change use d too), then with the Investments module on and at least one investment held in the range the block "Inwestycje" / "Investments" (BBB-051): one row per investment in the investments list order, with "Inwestycja", "Typ", "Waluta", "Wartość na początku", "Wpłacono", "Wypłacono", "Przychody", "Wartość na końcu", "Zysk w okresie" / "Investment", "Type", "Currency", "Value at start", "Paid in", "Withdrawn", "Income", "Value at end", "Gain in period", amounts in the investment currency; value at start = the value on the day before `from`, value at end = the value on `to` (0 once closed), paid in / withdrawn / income = the investment's cumulative figures at `to` minus those on the day before `from`; gain = value at end - value at start - paid in + withdrawn + income; an investment is held in the range when any of those five figures is not 0 (closed in the range included, closed before it or opened after it left out); no total row (currencies may differ), one row per month, expenses by category (property and vehicle categories folded), expense and income category x month with totals, and with the modules on one row per property (income, operating costs, result, capital outlays) and per vehicle (costs, `avg_months` average, km, cost per km, litres, consumption, by the vehicle formulas over the same dates). Sheet 2 "Transakcje" / "Transactions": one row per line (date, kind, description, account, account currency, amount, rate, base amount, refunded amount, net base amount, category, class, list, property or vehicle, litres, odometer, full tank, target account), frozen header and autofilter. Amounts from `line_values` and `account_movements` as on the dashboard, so the figures match the dashboard for the same dates without filters. No tags. Cells: amounts are numbers in base-currency major units with the format `#,##0.00`, dates are Excel date serials with `dd.mm.yyyy`, rates `0.0000`, litres and cost per km `0.00`, odometer and km `0`, consumption `0.0`, savings rate and shares `0%`; labels (months, the period line) are text. A month cut by the period counts only its days, and its net worth is taken on the period's last day; the net worth at the start is the day before `from`. The category x month grids list every category with lines in the period (property and vehicle categories with the suffix "(nieruchomości)" / "(pojazdy)"), with empty cells for months without lines and a bold total row. Properties and vehicles archived before `from` are left out. Transactions sheet: amount, base amount and net amount are negative for expenses and positive for income and transfers (as in the CSV export); the refunded amount is positive, in the base currency; the net amount is empty for transfers and for lines that move money to another account (they do not count on the dashboard); full tank is "tak"/"nie" only on lines with litres or an odometer reading; refund payouts get no rows of their own (the refunded column covers them). BBB-143: the Transactions sheet has a 19th column "Podróż" / "Trip" (the line's trip name), and the list of a trip-category line is "podróż" / "trip". Sheet 3 "Podróże" / "Trips" exists only when the profile has at least one trip; it is not limited to the period. Columns: trip, date, description, category, source ("Z konta" / "From an account" or "Poza kontami" / "Outside accounts"), amount (signed for linked lines, as on the trip page), currency, base amount, "Liczone w wydatkach" / "Counted in expenses" (tak for linked lines, nie for outside costs), "Zapłacił" / "Paid by" (the participant, the "is me" participant or "Ja" / "Me" when the user paid), "Podział" / "Split" (empty for everyone equally, "<n> z <m> osób" / "<n> of <m> people" for equal shares of the ticked people, otherwise "<name> <amount>; ..."). The rows are the `trip_costs(trip)` list of each trip (trips ordered by start date, then name), followed by a bold row "Razem: <name>" / "Total: <name>" with `trip_totals(trip).total()` in the base amount column, so it equals `get_trip(id).total`. When repayments exist, an empty row, the bold title "Zwroty" / "Repayments" and a table (trip, date, "Kto oddał" / "Paid back by", "Komu" / "To", amount, currency, account: the payment transaction's account, else the account of the first payout of a refund with that `trip_settlement_id`, else the excess transaction's account). Repayments booked as refunds of a line show in the existing refunded column of the Transactions sheet. `pick_analysis_path(from, to)` checks the period and opens the save dialog in the user's Downloads folder (Tauri `download_dir`; the profile's export folder when it is unavailable, owner feedback 2026-12-12) with the default name from `file_name` (`<profile name> <from> <to>.xlsx`, `<>:"/\|?*` and control characters as `_`, trailing dots and spaces removed); write errors return `export_write_failed|<detail>`.
- **Transactions view periods** (BBB-096, ADR-0023, `src-tauri/src/commands.rs`, no schema change):
  - `list_transactions(month, asset_id?)`: `month` is a period, `YYYY-MM` or `YYYY`; the filter is `substr(t.date, 1, length(?1)) = ?1`. The argument keeps its name `month`, so existing callers (the bills page, test helpers) are unchanged.
  - `list_accounts(month, from_month?)`: `balance` at the end of `month`; `month_change` is measured from the end of the month before `from_month` (default `month`). The whole year passes `Y-12` and `Y-01`, so opening = balance at 31 Dec of Y-1 and closing = 31 Dec of Y.
  - `year_total(year) -> MonthSummary` (field `month = "YYYY"`): the month summary is split into the flow part (income, operating, capital expenses and the expense plan of one month, from `line_values` and `budgets`) and net worth. The year folds the 12 month flows: income, operating and capital expenses, result and cash flow are sums; `savings_rate` = year cash flow / year income (empty when income is 0); `planned_expenses` = sum of the monthly expense plans; `left_in_budget` = planned minus the whole year's operating and capital expenses (all 12 months, also months without a plan); `net_worth` at 31 Dec of Y and `net_worth_change` against 31 Dec of Y-1 (two snapshots). Never filtered by property.
  - Shared period (BBB-125): the commands `year_total` and `year_summary` are replaced by `range_total(from_month, to_month) -> MonthSummary` (field `month` = `to_month`; the same folding as `year_total` above over the months `from_month`..`to_month`, net worth at the end of `to_month` with the change against the end of the month before `from_month`) and `range_months(from_month, to_month, filter) -> YearMonth[]` (one row per month, as `year_summary` did for a year). At most 1200 months; `to_month` before `from_month` gives no months. `first_month() -> YYYY-MM | null` is the month of the earliest transaction, for the period list. No schema change.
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
- **Restore (TST-053, `src-tauri/src/maintenance/restore.rs`):** `restore_backup(name)` keeps the locks `Db.active`, `Db.import` and `Db.undo` (in this order) the whole time. `list_profiles` also holds `Db.active` while it reads the profile files. The name must be a backup file name in the folder of the open profile. Otherwise the error is `not_found`, before anything else. Then:
  1. Temporary files left by an earlier restore are removed. The `-before-restore` backup of the current data is written and synced to the disk.
  2. The chosen file is copied to a new `budget.db.restore-<number>` in the profile folder. It is only read. If it has a `-wal` or `-journal` with data, the restore stops (`backup_unfinished`), because the file alone may not be complete. The program that created these files has to close the backup properly.
  3. The copy must pass the `.bbb` import checks and `PRAGMA integrity_check`. The full check also compares indexes with tables, which `quick_check` does not do. Profile files should be small enough for it, but its time was not measured. Then come the usual backup and migrations (the backup has the data of the chosen file), the default settings and removing the custom backup folder. Old backups are not removed yet.
  4. The copy is finished with `PRAGMA wal_checkpoint(TRUNCATE)`. Its result must be 0 for busy, log and checkpointed frames (or 0, -1, -1 where WAL mode is not available). The copy is then closed, must have no `-wal`, `-shm` or `-journal` file, and is synced.
  5. The same checkpoint moves the whole `-wal` of the current profile into its main file, and the empty `-wal` is synced. Until now the profile has stayed open, and any failure leaves it open with its data unchanged. Then the connection is closed. If closing fails, the same connection stays in use.
  6. There must be no `-wal`, `-shm` or `-journal` file next to the profile. If there is one, another program may still have the profile open, so the restore stops. The app never deletes these files itself. Only SQLite does, when the last connection closes. One rename then replaces the profile file, and the new file is synced again.
  7. The new file is opened, or the old one if the replacement failed. SQLite must not create a missing file, the file must be writable, and its version must be the app's version. Otherwise the profile is closed (`active = None`). There is no temporary in-memory connection.
  8. Temporary files are removed, also after a failure. After a success, or if the profile had to be closed, Undo and the import session are cleared. After a success, old backups are removed (`backup_keep` of the profile before the restore).
  - **Errors:** while the profile stays open, the error is `restore_failed|<reason>`. The reasons are `current_backup_failed|<detail>`, `backup_unfinished`, `copy_failed|<detail>`, `backup_invalid`, `backup_too_new`, `migration_backup_failed|<detail>`, `migration_failed|<backup path>|<detail>` (the path is not shown, because the chosen backup did not change), `file_in_use`, `replace_failed|<detail>` or another error text. If the profile had to be closed, the error is `restore_not_opened|<path of the -before-restore backup>|<detail>` (replaced) or `restore_profile_closed|<path>|<detail>` (not replaced). If no profile is open, the error is `no_profile`.
  - **After a crash** in steps 1 to 6, before the rename, the profile opens with all the old data: before the checkpoint from the main file and its `-wal`, later from the main file alone. After the rename, it opens with all the new data. No log with data is left next to the new file. A power loss can bring back only an empty `-wal`, because the empty file was synced. SQLite never uses an old `-shm`: the first connection rebuilds it.
  - **Temporary files left by a crash** are never listed as a profile or a backup and do not block anything. The next restore of this profile removes them, and deleting the profile does too. Only the exact names that the app uses are removed.
  - **Limits:** a rename is one change on a local NTFS or APFS disk, but this is not guaranteed on network drives, other file systems or disks that lose synced data. A power loss right after the rename can still bring back the old file. The app cannot block another program between the last check and the rename. On Windows, SQLite keeps its files from being replaced while they are open. On macOS, they can be replaced, so a program that opens the profile at this moment could write its old data next to the new file. Any changes that another program makes after the `-before-restore` backup and before the rename are not in that backup.
- **Commands:** `list_profiles` (profiles, `last_profile`, `show_picker`, the active id, the last profile's locale and `photos`: a map profile id -> `data:<mime>;base64,...` URL for every profile that has a photo), `create_profile(name, avatar, locale, photo)` (new database with migrations, default settings and categories in that locale), `open_profile(id)` (closes the active database, opens the selected one, runs its daily backup and returns its result `{ status: 'ok' | 'moved' | 'error', ... }`, sets `last_profile`), `rename_profile(id, name, avatar, photo)`, `set_show_picker(show)`, `export_profile(id)` (save dialog, returns the written path or `null` when cancelled), `pick_import_file()` (open dialog filtered to `*.bbb`, validates the file and returns `{ path, name, avatar, photo }` or `null`), `import_profile(path, name, avatar, photo)`, `delete_profile(id)` (returns the last backup's path), `close_profile()`. Data commands work on the active profile and return `no_profile` when none is open. Error codes: `name_required`, `invalid_avatar`, `not_found`, `profile_missing`, `invalid_profile_file`, `profile_file_too_new`, `photo_invalid`, `photo_too_large`.
- **Photo (BBB-073):** the `photo` argument of `create_profile`, `rename_profile` and `import_profile` is the profile's final photo as an array of bytes, or `null` for no photo (an existing photo is then deleted; omitting the argument means `null`). It is used only when `avatar` is `photo`; with any other avatar the photo is ignored and the stored one deleted, so the database and its export never hold a photo that is not shown. Rust checks it before anything is written: over 512 KB gives `photo_too_large`; anything that does not start with a PNG, JPEG or WebP signature (`RIFF....WEBP`) gives `photo_invalid`. `rename_profile` writes the photo through the open connection when the profile is active, otherwise it opens that profile's database in the same way as `open_profile`: with the same backup before pending migrations and the same errors (TST-050). The name, avatar, photo and file are checked first. If the backup, a migration or saving the photo fails, the old photo stays and `profiles.json` does not change; a backup already made is kept. Earlier migrations can stay (see "Failed upgrade" under categories). `list_profiles` reads each profile's photo through a read-only connection without running migrations; a missing file, a database without the `profile_photo` table (not opened since 0.0.3) or a stored blob that fails the signature check simply gives no photo.
