# Phase 7 analysis: Loans, investments and net worth (v0.4.0)

Sources: ADR-0006, ADR-0008, ADR-0010, ADR-0014, ADR-0015 (with its 2026-11-29 amendment), ADR-0016, ADR-0020, ADR-0022, ADR-0024, ADR-0026, ADR-0027, features.md (KPI bar, Dashboard, Accounts and rates, Assets panel, Asset detail, Loans, Vehicle page), data-model.md (accounts, assets, asset_valuations, leasing_contracts, Computed values), backlog rows BBB-048, BBB-049, BBB-051, BBB-070, BBB-122 to BBB-128 and TST-078, docs/analysis/phase6-vehicles.md, the owner answers of 2026-12-12 (section 12), and the current code on `feature/net-worth` (migrations 0001-0016). All examples use invented data.

**State after the owner decisions of 2026-12-12 (section 12):**
- Investments use the pair model (ADR-0027).
- The menu has 8 items, with no Import page and no Loans page.
- Loans live on "Konta i kursy".
- Bills become a tab of "Nieruchomości".
- Leasing (BBB-050) and the change breakdown (BBB-052) are deferred (section 13).
- Tags, Reports and Forecast are ideas. Goals is the next phase.
- One question is still open: point 8 (section 10).

## 0. What exists today

**Accounts and loans**
- `accounts.type` allows `current`, `credit_card`, `savings`, `cash`, `investment` and `loan` (0011). `loan_direction`, `counterparty` and `due_date` exist since 0001.
- The Accounts page offers the `loan` type only with `module_loans` on (`src/routes/accounts/+page.svelte:38-42`).
  - The form handles the sign of a loan's opening balance: `lent` positive, `borrowed` negative.
  - `save_account` refuses a loan without a direction (`loan_direction_required`, `commands.rs:536`).
- There is no loans view, no repayment, interest or write-off action, and no "settled" state.
- Settings lists the module "Pożyczki i leasing" / "Loans & leasing" (`settings/+page.svelte:126`). Only Goals is marked "Moduł w przygotowaniu" (line 195).

**Investments**
- `investment` is only an account type: a cash account whose balance counts in `net_worth` (`commands.rs:1504-1516`).
- `account_valuations (account_id, date, value)` exists since 0001. Nothing writes or reads it: it is only deleted together with an unused account (`commands.rs:663-668`), and tests use it. data-model.md and features.md describe it as planned (old BBB-053).
- `assets.kind` allows `securities` and `precious_metal`, but no screen creates them.
- So today there is no tracking per instrument, no value update, no gain and no closing for investments.

**Asset values, purchase and disposal**
- `asset_value` (`assets.rs:104`) is the latest manual valuation, or the purchase price (properties only, BBB-084). Value-increasing outlays dated on or after it are added, and their refunds are subtracted (BBB-037, BBB-101).
- A property's purchase price is a field only. It takes no money from any account.
- Selling a property (ADR-0020, `dispose_asset`, `assets.rs:446`) books an `income` with no lines. `account_movements` counts it, `line_values` does not, so it moves the balance but never the KPIs.
  - `assets.sale_transaction_id` links it.
  - `ensure_not_sale` locks it against edit and delete (`commands.rs:1354`, also `bank_import/batches.rs:64`).
  - The month view links it to the property and leaves it out of the day totals.
- There is no value chart and no gain or loss anywhere.

**Net worth**
- `net_worth(conn, date)` = account balances + asset values - leasing, at the rate of that date, with a `missing_rate` flag. Vehicles add nothing (phase 6 Q7). Nothing writes `leasing_contracts`, so leasing is always 0.
- It is used by the KPI bar, the dashboard trend (one value per month end, hidden while any filter is on) and the Excel export.

**Menu and pages**
- The sidebar (`src/lib/components/Sidebar.svelte:50-57`) has Panel, Transakcje, Budżet, Konta i kursy, Nieruchomości (module), Rachunki (module, only when schedules exist), Pojazdy (module), Import, and Settings below.
- The KPI bar has its own month. The dashboard has its own period choice.

**Lines and the asset field**
- `transaction_lines.asset_id` references `assets(id)`. Quick add, the filters and the import review offer properties and vehicles.
- `save_transaction` accepts any existing asset id (`commands.rs:1150-1155`). Only the UI limits the choice.

## 1. Scope per ticket

**Menu (BBB-125, BBB-123, BBB-124, BBB-126, BBB-127)**

The menu has eight items, in this order:

| item | content | shown |
|---|---|---|
| Podsumowanie / Summary | the old Panel, with the net worth card | always |
| Transakcje / Transactions | with "Importuj z pliku" / "Import from file" (bank import) | always |
| Budżet / Budget | budget | module, off by default; on in profiles that already have a plan |
| Konta i kursy / Accounts and rates | accounts, rates, and a Loans section | always |
| Nieruchomości / Properties | properties, with a "Rachunki" / "Bills" tab | module |
| Pojazdy / Vehicles | vehicles | module |
| Inwestycje / Investments | investments | module |
| Ustawienia / Settings | the old Excel import and the import rules included | always |

- The Import page and its sidebar item are removed. There is no Loans page and no Loans module.

**BBB-048 Loans in "Konta i kursy"**
- The loans are a section "Pożyczki" / "Loans" on the Accounts page, shown when at least one loan exists. A head button "Nowa pożyczka" / "New loan" is always there.
- The `loan` account type is always offered. The Settings toggle "Pożyczki i leasing" is removed.
- The section has two lists, "Pożyczyłem" / "Lent" and "Pożyczyłem od kogoś" / "Borrowed". Each list is hidden when it is empty.
- Each row shows the counterparty, the remaining amount, the last repayment (date and amount), and the due date with the pill "Po terminie" / "Overdue".
- A loan at 0 moves to a collapsed list "Spłacone" / "Settled" by itself and comes back if its balance changes (answer 16).
- A loan brought to 0 by a forgiveness is listed there too, as "Umorzona <date>" / "Forgiven <date>" (section 4).
- "Nowa pożyczka" creates the loan account and its first transfer in one step.

**BBB-049 Loan actions** (icon buttons on each row)
- "Spłata" / "Repayment" opens Quick add as a transfer, pre-filled with the loan and the remaining amount.
- "Odsetki" / "Interest" opens Quick add as an income (lent) or an expense (borrowed), with the description "Odsetki: <counterparty>". The account is the last used bank account.
- "Umórz" / "Forgive" (answer 17, owner 2026-12-13) opens "Umórz pożyczkę" / "Forgive loan" with the remaining amount, an amount field (default: the whole balance) and a date (default: today). It works the same in both directions.
  - The amount must be > 0 and not more than the remaining amount (`forgiveness_amount_invalid`). A partial forgiveness is allowed, for example a gift of part of the debt.
  - It books the entry "Umorzenie: <loan name>" / "Forgiveness: <loan name>", which lowers the balance by the amount.
  - The entry is neither an expense nor an income, and no categories are created.
  - The booking is in section 3. The rules are in section 4.
- "Edytuj" / "Edit" opens the existing account editor.

**BBB-051 Net worth on "Podsumowanie"**
- The net worth card ("Majątek netto" / "Net worth") shows the structure: accounts by type, lent loans, properties, investments and borrowed loans. Each part has its amount and its share of the assets. Properties and investments also show their gain or loss (BBB-070).
- The values are at the end of the page's period (BBB-125). The net worth chart follows the same period (answer 20).
- The card is hidden with any filter on, as today. The KPI bar net worth links to Podsumowanie.

**BBB-070 Valuation history and capital gains/losses**
- For properties and investments only. Vehicles keep no value (answer 12).
- A chart of the value over time on the property page and the investment page.
- Gain or loss: unrealised while the asset is held, realised after a sale (answers 9, 10).
- The totals are shown in the net worth card.

**BBB-122 Investments** (the old BBB-053 is merged into it)
- The module "Inwestycje" / "Investments" (answer 1), with route `/investments` and a page per investment.
- Each investment is a pair: an asset of kind `securities` and its own hidden investment account (ADR-0027).
- Investment types are an editable list (answer 2): Obligacje, Akcje, ETF, Fundusze, Inne.
- Actions:
  - "Nowa inwestycja" / "New investment" (the first buy);
  - "Dokup" / "Buy more" (answer 3);
  - "Aktualizuj wartość" / "Update value", which reconciles to the market value;
  - "Sprzedaj" / "Sell", for part or all (answer 4).
- Buys and sales are transfers. The paying account can be in another currency, and the amount in the target currency is entered as for any transfer (answer 5).
- Selling everything ends with a transfer out and closes the investment. A closed investment stays viewable, with its history and gains (answer 4).
- Interest and dividends are income. A line linked to the investment counts in its gain and return (answer 6).
- The old BBB-053 (values for a whole brokerage or IKE account) is covered: a portfolio is one investment (answer 7).

**BBB-123 Import moved**
- The bank file import starts from "Importuj z pliku" / "Import from file" in the Transactions page head. The review keeps its content, and its layout is in the mockups.
- The badge of an open review moves to "Transakcje".
- The old Excel import (BBB-062) moves to Settings, next to the import rules.

**BBB-124 Budget module**
- "Budżet" / "Budget" is a module, off by default.
- With it off, the sidebar item, the KPI bar's "left in budget" and the budget sidebar on Transactions are hidden. Plans are kept.
- Migration 0017 turns it on in profiles that already have a plan.

**BBB-125 "Podsumowanie" and one shared period**
- The Dashboard is renamed "Podsumowanie" / "Summary" and holds the net worth card of BBB-051.
- The top bar has one shared period for the KPI bar and the cards. There is no separate month picker next to card periods. The control and its choices are drawn in the mockups.

**BBB-126 Bills as a tab of "Nieruchomości"**
- The Bills board moves into "Nieruchomości" as the tab "Rachunki" / "Bills", shown when bill schedules exist.
- The sidebar item "Rachunki" is removed. The bills badge moves to "Nieruchomości".

**BBB-127 Help and tour for the new menu**
- The in-app tour, its images and the help texts follow the eight-item menu: no Import or Rachunki items, and Podsumowanie instead of Panel.
- The "What's new" entry explains the moves.

**BBB-128 Property purchase paid from an account** (answer 11)
- An optional field "Zapłacono z konta" / "Paid from account" in the property dialog, next to the purchase date and price.
- It books the money out of the account as a no-line expense linked to the property. It never counts as spending (section 3).

**TST-078** is fixed in 0.4.0. The fix (`l.id IS NOT NULL`) covers every no-line booking: property sales, property purchases (BBB-128) and loan forgiveness entries.

## 2. Investment model (ADR-0027)

The pair was chosen over an asset-only model, because transfers already handle another currency (answer 5) and the bank import's "Przelew na" (point 8). An asset-only model would need new mechanisms for both.

- **The pair:** an asset of kind `securities` and its own account of type `investment`, joined by a new nullable `assets.account_id`. Create, rename and close change both rows in one Rust transaction. The user sees one "investment".
- **On the account:** the money flows. Buys and sales are real transfers. A buy from an account in another currency stores the target amount in `amount_to`.
- **On the asset:** name, type, closing (`archived_at`, as for properties) and the history.
- **Value updates** use the existing `asset_valuations` (source `manual`), so the BBB-070 chart works unchanged.
- **Income:** interest and dividend lines link through the existing `transaction_lines.asset_id`. The asset field and the asset filter offer investments when the module is on. No second link column is added.
- **Value on day d** = the latest manual valuation on or before d (it includes the transfers of its own date), plus the transfers into the account after it, minus the transfers out after it. Without a valuation, the value is the account balance. It is never below 0.
- **Closed:** from the asset's archive date, the investment counts 0 and its account is left out of net worth.
- **Gain** = value + withdrawn - paid in + linked income lines. "Paid in" includes the account's opening balance.
- **Net worth counts each investment once:** the value counts on the asset side, and `net_worth` skips the paired account in its accounts loop.
- **Account lists** hide paired accounts, except as transfer targets and in the import's "Przelew na". The Accounts page does not list them.
- **Consistency:** when the two rows disagree, Rust refuses with an error code and never repairs anything silently (section 5).
- `account_valuations` stays unused and is not dropped.
- **Existing investment accounts:** an investment can be created on an existing account of type `investment` that is not yet paired. Its balance becomes the paid-in amount from its opening date.

## 3. Data model changes

One new migration, `0017_net_worth.sql`. Rules:
- 0001-0016 stay as they are.
- No table is rebuilt, so 17 is not added to `REBUILD_MIGRATION_VERSIONS`.
- `account_movements` and `line_values` do not change.

### 0017_net_worth.sql

1. `CREATE TABLE investment_types (id INTEGER PRIMARY KEY, name TEXT NOT NULL, sort_order INTEGER NOT NULL DEFAULT 0);`
   - Seeded in the `locale` setting with INSERT ... SELECT and CASE, as in 0007: Obligacje / Bonds, Akcje / Shares, ETF / ETF, Fundusze / Funds, Inne / Other.
   - New profiles get the same rows.
2. `ALTER TABLE assets ADD COLUMN investment_type_id INTEGER REFERENCES investment_types(id);`
   - Required for kind `securities` (Rust).
3. `ALTER TABLE assets ADD COLUMN account_id INTEGER REFERENCES accounts(id);`
4. `CREATE UNIQUE INDEX idx_assets_account ON assets(account_id) WHERE account_id IS NOT NULL;`
5. `ALTER TABLE assets ADD COLUMN purchase_transaction_id INTEGER REFERENCES transactions(id);`
   - BBB-128, the mirror of `sale_transaction_id`.
6. `INSERT INTO settings (key, value) SELECT 'module_budget', '1' WHERE EXISTS (SELECT 1 FROM budgets WHERE planned <> 0) ON CONFLICT(key) DO UPDATE SET value = '1';`
   - `DEFAULT_SETTINGS` gets `module_budget = '0'`. The upsert also works when `seed_defaults` wrote the 0 first.

The `-before-0017` backup comes from `backup_before_migration`, as before. SQLite allows a REFERENCES column in ADD COLUMN when its default is NULL.

### No-line bookings

A transaction of kind `income` or `expense` with no lines is a system booking. `account_movements` counts it, and `line_values` never does. There are three kinds:

| booking | kind | account | link | description |
|---|---|---|---|---|
| property sale (ADR-0020, existing) | `income` | the sale account | `assets.sale_transaction_id` | "Sprzedaż: <name>" / "Sale: <name>" |
| property purchase (BBB-128) | `expense` | "Zapłacono z konta" | `assets.purchase_transaction_id` | "Zakup: <name>" / "Purchase: <name>" |
| loan forgiveness (BBB-049) | `expense` on a `lent` loan, `income` on a `borrowed` loan | the loan account | none; a no-line transaction on a loan account is a forgiveness | "Umorzenie: <loan name>" / "Forgiveness: <loan name>" |

- **Property purchase:**
  - The amount is the purchase price, dated on the purchase date.
  - When the account's currency differs from the property's, the dialog asks for the amount taken from the account, as for a transfer, and the price stays in the property's currency.
  - The purchase date is required when an account is chosen.
  - The purchase valuation (BBB-084) appears on the same date, so net worth does not change when the value equals the price paid.
- **Forgiveness:**
  - The amount is chosen in the dialog: > 0 and not more than the remaining amount. It moves the balance towards 0 and never past it.
  - Nothing is archived. A loan at 0 is settled by the computed rule (section 4), so a full forgiveness moves it to "Spłacone" and a partial one leaves it in its list.
  - Net worth changes by the forgiven amount: down for a lent loan, up for a borrowed one.
  - No category is created, and the ADR-0015 categories "Loan write-off" and "Umorzenie pożyczki" are replaced (ADR-0015 amendment of 2026-12-12).
- **Locks:**
  - `ensure_not_sale` becomes "ensure not a system booking". It refuses to edit a no-line income or expense (`sale_transaction_locked`, the same message) and to delete a sale or purchase.
  - The sale is changed only by undoing it on the property.
  - The purchase is changed only through the property dialog: changing the account, amount or date updates the transaction in place, and clearing the account deletes it. No orphans are left either way.
  - Deleting a forgiveness is allowed, and it is the undo: the balance goes back up, and a loan that was settled returns to its list by itself, because settled is computed.
  - The import batch undo refuses all three, as it does for sales today.
- **Existing-row check:** today no no-line expense exists in real data, and a no-line income always has a `sale_transaction_id`. So a no-line transaction on a loan account can only be a forgiveness. Rust refuses a no-line booking on a loan account from any other path.

### Investment rows

| field | where | rule |
|---|---|---|
| kind / role | asset | `securities` / `own_use` (the role CHECK needs a value; it is never shown) |
| investment_type_id | asset | required |
| name | asset and account | the same name on both; a clash refused (`asset_name_taken`, `account_name_taken`) |
| currency | asset and account | always equal |
| account_id | asset | the paired account, of type `investment` |
| purchase_*, sale_*, disposal, property_type_id | asset | NULL |
| closing | asset and account | `archived_at` = the closing date on both |
| value updates | `asset_valuations` | `source = 'manual'` |
| buys and sales | `transactions` | transfers to and from the paired account |
| linked income | `transaction_lines` | income lines with `asset_id` = the asset |

### Fields in commands

- `save_transaction`:
  - refuses an investment on an expense line (`invalid_asset_kind`);
  - accepts it on an income line with a general income category;
  - refuses a transfer to or from a closed investment's account (`investment_closed`).
- `save_account` and archive or restore of a paired account check the pair (section 5).
- `TransactionRow` gets `booking`: `sale`, `purchase`, `forgiveness` or null, plus the asset id where there is one. The month view uses it for the row text, the link and the totals.

## 4. Formulas

### Investment value

- See section 2. In the investment's currency, a transfer counts with `amount` when the investment is the source and with `amount_to` when it is the target.
- A valuation includes the transfers of its own date. Investments differ from properties here: for a property, an outlay on the valuation date is added on top of it (TST-033). For an investment, updating the value on the day of a buy must not double it.
- From the closing date, the cash replaces the investment (ADR-0020 timing).

### Gain or loss of an investment (answers 6, 9)

- Paid in = transfers in plus the opening balance.
- Withdrawn = transfers out.
- Linked income = income lines with `asset_id` = the investment, in its currency. When the currency differs, the base amount is divided by the rate of the line date, as for capitalised outlays.
- Gain = value + withdrawn - paid in + linked income.
- After closing, the value is 0, so the gain is the realised gain. The same formula works for partial sales, with no cost allocation per unit.
- Return (%) = gain / paid in. It is not shown when paid in = 0.

Example ("Bonds A"):

| date | event | value | paid in | withdrawn | income | gain |
|---|---|---|---|---|---|---|
| 2026-01-10 | buy 10 000 | 10 000 | 10 000 | 0 | 0 | 0 |
| 2026-03-31 | value update 10 400 | 10 400 | 10 000 | 0 | 0 | +400 |
| 2026-05-05 | buy more 5 000 | 15 400 | 15 000 | 0 | 0 | +400 |
| 2026-07-01 | sell part 3 000 | 12 400 | 15 000 | 3 000 | 0 | +400 |
| 2026-08-20 | interest 200 to a bank account, linked | 12 400 | 15 000 | 3 000 | 200 | +600 |
| 2026-09-30 | value update 12 900 | 12 900 | 15 000 | 3 000 | 200 | +1 100 |
| 2026-11-15 | sell all 13 100 | 0 (closed) | 15 000 | 16 100 | 200 | +1 300 realised (8,7%) |

The paired account's balance after the closing sale is -1 100. It never counts (section 2).

### Invested in the period (owner 2026-12-13)

- Zainwestowano = the transfers into investment accounts in the period - the transfers out of them, in the base currency at each transfer's stored rate (ADR-0003). It can be negative.
- Linked income is not included; dividends and interest stay income.
- A transfer between two investment accounts adds 0. An opening balance (an investment added without a transfer) is not a flow in the period and does not count.
- The card is shown only with the Investments module on, and is hidden with any filter, like the net worth card. It has no sub-line.
- Five cards fit in one row at 1280x650 and 960x640. Below 1280 px the grid keeps one row with smaller numbers (18 px) and padding (12 px), instead of today's 2 x 2.

### Investments summary (owner feedback, 2026-12-13)

The Inwestycje page starts with two numbers over all active investments, with no labels:
- total value = the sum of the investment values in the base currency;
- gain or loss % = the sum of the gains / the sum of paid in, both in the base currency. Green when positive, red when negative, not shown when paid in = 0.

Each investment's value, gain and paid in are converted at the rate used for net worth (`missing_rate` as today). The sum of the gains is the same number as the investments gain on the net worth card, so the page and the card always agree.

### Gain or loss of a property (answer 10)

- Cost basis = purchase price + value-increasing outlays, net of their refunds.
- Unrealised = current `asset_value` - cost basis.
- Realised = sale price - cost basis. When the currencies differ, the sale price is converted to the property's currency at the rate of the sale date.
- Not shown without a purchase price, or for a property that was handed over.

### Value chart (BBB-070)

- One point on each date the value changes: a value update, the purchase price, an outlay or its refund, a transfer, and the closing date. For an asset still held, one more point for today.
- Steps in the asset's currency, shown from two points.

### Net worth parts (BBB-051)

The total is the sum of the parts, so the card and the KPI bar never differ.

| part | content |
|---|---|
| `accounts` (per type) | balances of the accounts that are not loans and not paired with an investment |
| `lent` | balances of `lent` loans (positive) |
| `properties` | `asset_value` of properties |
| `investments` (per type) | investment values (section 2) |
| `other_assets` | any other asset with a value; shown only when not 0 |
| `borrowed` | balances of `borrowed` loans (negative) |

- Rates and `missing_rate` work as today.
- Share = the part / the sum of the positive parts. Liabilities have no share.
- The leasing deduction stays in `net_worth`, but it is always 0 (section 13).

### Loans (BBB-048)

- Remaining = |balance today|, including rows dated in the future.
- Last repayment = the latest transfer that moved the balance towards 0. A forgiveness is not a repayment.
- Settled = balance 0 and at least one movement or an opening balance. It is computed, not stored (answer 16).
- Settled label (owner 2026-12-13): the entry that brought the balance to 0 decides it. That is the latest movement by date, then by id. A forgiveness gives "Umorzona <date>" / "Forgiven <date>". A repayment or any other transfer gives "Spłacona <date>" / "Repaid <date>". So repayments plus a final partial forgiveness show "Umorzona", and a partial forgiveness followed by a final repayment shows "Spłacona".
- Deleting the last entry recomputes everything; nothing is stored.
- Overdue = the due date is before today and remaining > 0.

## 5. Planned Rust commands

| Command | Purpose |
|---|---|
| `net_worth_parts(date)` | parts, total, shares, `missing_rate` |
| `list_loans(today)` | loans with direction, counterparty, currency, remaining, last repayment, due date, overdue, settled, settled date and settled by (`repayment` or `forgiveness`) |
| `create_loan(input, today)` | the loan account and its first transfer, or the opening balance with "Bez przelewu" / "No transfer" |
| `forgive_loan(account_id, amount, date, today)` | the no-line entry; `forgiveness_amount_invalid` when the amount is not > 0 or exceeds the remaining amount |
| `delete_transaction` (changed) | allows deleting a forgiveness; refuses sales and purchases |
| `list_investment_types`, `save_investment_type`, `delete_investment_type`, `reorder_investment_types` | the editable type list |
| `list_investments(today)` | value and value date, paid in, withdrawn, linked income, gain, return, closed |
| `investment_detail(id)` | the same, plus the history (transfers, value updates, linked income) and the chart points |
| `create_investment(input, today)` | the asset, the account (or an existing unpaired investment account) and the first buy transfer |
| `update_investment(id, input)` | name, type and notes, on both rows |
| `buy_investment(id, input, today)` / `sell_investment(id, input, today)` | a transfer; `input.all = true` also closes the investment |
| `undo_investment_close(id)` | reopens both rows and deletes the closing transfer |
| `delete_investment(id)` | both rows, the transfers and the value updates, with an undo token |
| `save_asset_valuation`, `delete_asset_valuation` (changed) | also for investments, with the date rules below |
| `asset_value_series(asset_id)` | chart points for a property or an investment |
| `create_asset`, `update_asset` (changed) | BBB-128: `purchase_account_id` and, for another currency, `purchase_account_amount`; writes, updates or deletes the purchase booking in the same transaction |
| `property_detail` (changed) | cost basis and the gain or loss |
| `read_transactions`, `suggestions`, `save_transaction`, `ensure_not_sale` (changed) | section 3; suggestions leave out every no-line booking |
| `export_analysis` (changed) | section 7 and TST-078 |

### Errors

- **Loans:**
  - `counterparty_required`;
  - `amount_invalid`;
  - `loan_settled` (writing off a loan at 0);
  - `account_archived`;
  - `missing_rate`.
- **Property purchase:**
  - `purchase_date_required` (an account without a purchase date);
  - `purchase_price_required`;
  - `account_archived`;
  - `missing_rate`.
- **Investments:**
  - `investment_type_required`;
  - `investment_type_in_use`;
  - `amount_invalid`;
  - `invalid_date`;
  - `date_in_future`;
  - `investment_closed` (a transfer, buy, sale or value update on or after the closing);
  - `sale_before_purchase`;
  - `valuation_before_purchase`;
  - `valuation_after_sale`;
  - `account_archived`;
  - `missing_rate`;
  - `invalid_asset_kind` (an investment on an expense line).
- **Pair consistency (ADR-0027).** Every investment command checks the pair first. `save_account` and archive or restore of a paired account check it too. When the rows disagree, the change is refused and nothing is repaired silently.
  - `investment_archive_mismatch`: the asset is closed and the account is active, or the reverse, or the dates differ;
  - `investment_currency_mismatch`: the currencies differ, including a change of one side;
  - `investment_account_taken`: the account is already linked to another asset;
  - `investment_account_invalid`: the linked account is not of type `investment`, including a type change;
  - `investment_account_missing`: `account_id` points to no account.
  - `net_worth` does not refuse, because the KPI bar must load. It uses the asset side only, and a broken pair shows up through the investment commands.

## 6. UI outline

Fewer texts (owner's standing rule): no hint or explanation lines unless they are needed. Empty states have one short line and one button.

**Sidebar:** the eight items of section 1.

**Settings**
- New module toggles "Budżet" / "Budget" and "Inwestycje" / "Investments". "Pożyczki i leasing" is removed.
- The finance part gets the editor "Typy inwestycji" / "Investment types" (with the module on) and the Excel import (BBB-123), next to the import rules.

**Podsumowanie**
- One period control in the top bar for the KPI bar and the cards (BBB-125).
- The net worth card: part, amount, share, and the gain or loss for properties and investments. It sits next to the net worth chart.
- A missing rate shows the existing KPI warning text once.

**Transakcje**
- "Importuj z pliku" / "Import from file" in the page head (BBB-123).
- System bookings are shown neutral: not coloured or signed as an expense or income, and left out of the day totals and "Widoczne":
  - "Sprzedaż: <name>" and "Zakup: <name>" link to the property;
  - "Umorzenie: <loan name>" links to the loan in Konta i kursy. Its delete icon undoes the forgiveness, after a confirmation.

**Konta i kursy**
- The Loans section (BBB-048), with "Nowa pożyczka" in the page head.
- The "New loan" dialog:
  - "Pożyczyłem" / "I lent" or "Pożyczyłem od kogoś" / "I borrowed";
  - counterparty;
  - amount;
  - date;
  - account, whose first option is "Bez przelewu" / "No transfer";
  - due date (optional).
- The account name is the counterparty, with " (2)" and so on when the name is taken.
- The "Umórz pożyczkę" dialog: the counterparty and the remaining amount, then the amount (default: the whole balance) and the date (today).
- In "Spłacone" a loan shows "Spłacona <date>" or "Umorzona <date>" (section 4) and opens its history.
- Paired investment accounts are not listed.

**Nieruchomości**
- The tab "Rachunki" / "Bills" (BBB-126), with the badge on the sidebar item.
- The property dialog: an optional "Zapłacono z konta" / "Paid from account". It shows a second amount only for another currency.
- The property page:
  - the gain or loss card: "Zysk/strata" / "Gain/loss", or "Zysk ze sprzedaży" / "Gain on sale";
  - the value chart.

**Inwestycje**
- The list:
  - "Nowa inwestycja" / "New investment" in the page head;
  - a summary card with two numbers and no labels: the total value in the base currency and the gain or loss % (section 4);
  - active investments grouped by type, with value and "z <date>" / "as of <date>", paid in, gain or loss (amount and %);
  - closed investments in a collapsed "Zamknięte" / "Closed" list, with their realised gain.
- The investment page:
  - header: name · type · currency, or "Sprzedana <date>" / "Sold on <date>";
  - cards: value, paid in, gain or loss with the return;
  - the value chart;
  - history: date, kind ("Zakup" / "Buy", "Sprzedaż" / "Sale", "Wycena" / "Value update", "Przychód" / "Income"), amount and account. A transfer opens in Quick add.
  - Actions: "Dokup" / "Buy more", "Aktualizuj wartość" / "Update value", "Sprzedaj" / "Sell", with the checkbox "Całość" / "All of it" checked by default.
  - A closed investment shows "Cofnij sprzedaż" / "Undo sale" and stays fully viewable.

**Quick add, filters, import review**
- The asset field offers "Inwestycje" / "Investments" on income lines when the module is on.
- The filters offer the same group.
- The import's "Przelew na" offers the paired accounts.

**Point 8 (accepted 2026-12-13):** an imported expense can be marked as an investment purchase later. In the transaction edit dialog, "Przelew na" turns the expense into a transfer to the investment's account.

## 7. Effects on existing features

- **KPI bar and Podsumowanie:**
  - Net worth includes investments and moves with forgiveness entries.
  - Buys and sales are transfers, and the property purchase and the forgiveness have no lines, so income, expenses, result, savings rate and budget never change because of them.
  - Linked investment income counts as income, as before.
  - With an investment filter, the page behaves as with a property filter.
  - The Przychody and Wydatki cards lose the "średnio ... / mies." line (owner 2026-12-13). The big numbers stay the period sums.
  - New card "Zainwestowano" / "Invested" (section 4), between Bilans and Majątek netto.
- **Excel analysis export (answer 22):**
  - Summary sheet:
    - the net worth parts at the period end;
    - an "Inwestycje" / "Investments" block with the module on: value at the start, paid in, withdrawn, linked income, value at the end and gain in the period;
    - a "Zainwestowano" / "Invested" row in "Podsumowanie okresu" after "Średnia stopa oszczędności", with the module on only, the same figure as the card (owner 2026-12-13).
  - Transactions sheet:
    - system bookings get the kinds "Sprzedaż nieruchomości" / "Property sale", "Zakup nieruchomości" / "Property purchase" and "Umorzenie pożyczki" / "Loan forgiveness", with an empty net amount (TST-078 fix);
    - investment transfers are transfers.
- **CSV export:** unchanged.
- **Bank import:**
  - From Transactions (BBB-123).
  - A buy or sale is "Przelew na" the paired account.
  - A property purchase or forgiveness that already exists is shown as already in the app, as sales are today.
  - Import rules never assign an investment.
- **Excel import:** moves to Settings; its logic is unchanged.
- **Property disposal:** unchanged. `dispose_asset` refuses investments. Undoing a sale does not touch the purchase booking.
- **Refunds:** no-line bookings and transfers cannot be refunded (`refund_options.rs` joins lines).
- **Bills:** the board, the badge and the dashboard card keep their logic. Only the place (BBB-126) and the badge's item change.
- **Budget module:** `budget` and `year_budget` keep working, so turning the module back on shows the plans.
- **Loans module setting:** `module_loans` is no longer read. The stored value stays, and nothing migrates it.
- **Vehicles:** unchanged (leasing deferred).
- **Undo, backups, `.bbb`:** whole rows are copied, so the new asset columns travel with them.
- **Specs and decisions:**
  - ADR-0027 (new, Accepted);
  - pointers in ADR-0010;
  - amendments to ADR-0014 (modules), ADR-0015 (forgiveness booking, loans without a module) and ADR-0020 (purchase booking);
  - features.md and data-model.md are updated when the tickets are built;
  - version 0.4.0 in the three files and both version-history files.

## 8. Unit tests

**Migration 0017**
- The types are seeded in both locales and in new profiles.
- `module_budget` is 1 only with a plan.
- The columns and the unique index exist.
- The totals and net worth of a seeded profile are unchanged.

**Loans**
- `create_loan`: in both directions, and with "no transfer". Net worth is unchanged by lending and repaying.
- Remaining, last repayment, overdue, settled, and the return from settled after a new movement.
- Forgiveness:
  - On a lent loan, full: the balance goes to 0, the loan is settled with "forgiveness" and the date, and net worth falls by the amount.
  - On a borrowed loan: net worth rises by the amount.
  - Partial: the balance falls by the amount and the loan is not settled; the last repayment is unchanged.
  - The amount 0, a negative amount or more than the remaining amount gives `forgiveness_amount_invalid`.
  - Repayments plus a final forgiveness: settled by "forgiveness". A forgiveness plus a final repayment: settled by "repayment".
  - Income, expenses, result, savings rate, budget and the Podsumowanie figures are unchanged.
  - The entry is excluded from the export's net amount.
  - It cannot be edited. Deleting it restores the balance, and a settled loan becomes active again.
  - `loan_settled` on a loan at 0.

**Property purchase (BBB-128)**
- With the property value equal to the price paid, net worth is unchanged on the purchase date and after it.
- The account balance drops by the amount.
- The KPIs, the budget and the Podsumowanie spending are unchanged.
- The export has an empty net amount for it.
- Changing the account, price or date in the property dialog updates the booking. Clearing the account deletes it. Undoing a sale leaves it alone.
- Editing or deleting it through `save_transaction`, `delete_transaction` or the import batch undo is refused.
- No orphan booking or dangling `purchase_transaction_id` is left after any of these.
- Another currency stores both amounts.

**Investments**
- Create: the account goes down, the value goes up, and net worth and the month figures are unchanged.
- The value rule:
  - an update includes its own day's transfers;
  - later transfers are added or subtracted;
  - the value is never below 0;
  - there is no value before the first buy.
- The table of section 4 as one test: value, paid in, withdrawn, income and gain on each date, and +1 300 realised.
- Counted once: a buy, a value update, a later buy, then a full sale. At each step, net worth = the other accounts + the investment value, and the paired account balance never counts. After the full sale, the investment counts 0, while the account holds -1 100.
- Currency: a PLN account buying a EUR investment stores both amounts, and the value and gain are in EUR.
- Pair refusals, one test per code: `investment_archive_mismatch` (archive or restore one side, or different dates), `investment_currency_mismatch`, `investment_account_taken`, `investment_account_invalid` (a wrong type, or a type change), `investment_account_missing`. In each case nothing in the database changes.
- Other refusals:
  - a transfer to a closed investment;
  - an investment on an expense line;
  - valuation dates before the first buy or after the closing.
- An investment on an income line is accepted, and its income is converted.
- Undo of the closing and of a deleted investment restores the balances and values exactly.
- A type in use cannot be deleted.
- Paired accounts are left out of the account lists, except as transfer targets.

**Properties (BBB-070)**
- Cost basis with outlays and a refund.
- Unrealised and realised gain, with a sale price in another currency.
- No gain without a purchase price, or when the property was handed over.
- The chart points match `query_valuations`.

**Net worth parts:** the parts add up to `net_worth` on several dates, with loans, a forgiven loan, a property, an investment and a foreign account.

**Invested:** buys minus sales in the period in the base currency, a sale bigger than the buys gives a negative figure, a transfer between two investments adds 0, linked income and opening balances are left out. The export's "Zainwestowano" row equals the card for the same dates, and is absent with the module off.

**Export:**
- The Summary parts equal `net_worth_parts` at the end date.
- The Investments block matches the example.
- TST-078: every no-line booking has an empty net amount, and the sheet's net income and expenses equal the Summary.

## 9. Default decisions

1. Investments use the pair model (ADR-0027, owner 2026-12-12).
2. A valuation includes the same day's transfers. Reason: updating the value on the day of a buy must not count the buy twice.
3. Gain = value + withdrawn - paid in + linked income. Reason: it is exact for partial sales.
4. Settled is computed from the balance, also after a forgiveness, and nothing is archived (owner 2026-12-13: partial forgiveness). Reason: one rule for repaid and forgiven loans, and deleting a forgiveness needs no un-archive step.
5. A loan account is named after the counterparty. Reason: one field fewer.
6. The property purchase and the forgiveness are no-line bookings (the ADR-0020 pattern). Reason: they must never count as spending or income, and a transfer needs a target account.
7. The forgiveness is undone by deleting its entry. The purchase and the sale are changed only on the property. Reason: one obvious place to undo each, and no orphan links.
8. The property gain needs a purchase price.
9. One migration, no table rebuild.
10. No hint lines on the new screens (the owner's rule).

## 10. Questions for the owner, with the answers

1. A separate module "Inwestycje"? **Yes.**
2. Types: Obligacje, Akcje, ETF, Fundusze, Inne? **Yes, as an editable list.**
3. Buy more of the same investment later? **Yes.**
4. Sell part of an investment? **Yes.** Closed investments stay viewable with their history and gain.
5. Always in the currency of the paying account? **No.** As for a transfer, the amount in the target currency is entered.
6. Interest and dividends: ordinary income, not part of the gain? **Ordinary income, but they also count in that product's gain and return.**
7. A portfolio as one investment instead of account values (old BBB-053)? **Yes**, settled by the pair model. BBB-053 is merged into BBB-122.
8. Bank import of a purchase? **Still open.** The import's "Przelew na" covers a row on import. Marking an already imported expense as a purchase later is proposed in the mockups as "Przelew na" in the edit dialog, pending the owner.
9. Gain or loss = value + received - paid, with a %? **Yes**, plus linked income.
10. Gain on a property? **Yes.**
11. Buying a property takes money from an account? **Yes, optionally:** "Zapłacono z konta". The money goes out of the account, and it is not an expense (BBB-128).
12. No vehicle value? **Yes.**
13-15. Leasing? **Deferred** (section 13).
16. A loan at 0 moves to "Spłacone" by itself? **Yes.**
17. Write-off categories? **No categories.** A forgiveness lowers the balance with the entry "Umorzenie: <loan name>", neither an expense nor an income (renamed and made partial on 2026-12-13, section 12).
18. A separate Loans page? First answer: provisionally yes. **Replaced:** loans are a section of "Konta i kursy", with no Loans page and no Loans module.
19. A net worth page? **No:** net worth is a card on "Podsumowanie".
20. History for 12 months or a year? **Yes**, following the page's period.
21. The change breakdown? **No** (BBB-052 dropped).
22. Net worth parts and an investments block in the Excel export? **Yes.**

## 11. Findings in the current code

1. **TST-078, fixed in 0.4.0.** On the Excel Transactions sheet, a no-line booking gets a net amount: `counted` is `t.kind <> 'transfer' AND l.to_account_id IS NULL` with a LEFT JOIN (`analysis_export.rs:510`). Fix: `l.id IS NOT NULL`. This covers sales, purchases and loan forgiveness entries.
2. **The dashboard drops the missing-rate flag.** `query_year_months` (`commands.rs:1722-1723`) returns no `missing_rate`. `net_worth_parts` should return it.
3. **The Loans module is not marked as in progress** (`settings/+page.svelte:195`). The module is removed in this phase anyway.
4. **The specs describe valuations that do not exist.** data-model.md and features.md describe `account_valuations` market values, which nothing writes or reads. They are updated with BBB-122.
5. **The asset field is limited only by the UI.** `save_transaction` accepts any asset id on a line (`commands.rs:1150-1155`). With investments, it must refuse them on expense lines.
6. The leasing findings are in section 13.

## 12. Owner answers, 2026-12-12

**Round 1**
- Leasing (BBB-050) is out of phase 7 and moved to Ideas.
- The change breakdown (BBB-052) is dropped and moved to Ideas.
- TST-078 is fixed in 0.4.0.
- New scope: BBB-123, BBB-124, BBB-125.
- Answers 1-6, 9, 10, 12, 16, 18, 20 and 22, as in section 10.

**Round 2, the scope review (all five proposals accepted)**
1. **The menu has eight items** (section 1). The Import page is removed. Loans are a section of Konta i kursy, with no Loans page and no Loans module. Bills are a tab of Nieruchomości, with the badge moved. Settings gets the old Excel import next to the import rules. The help and tour follow the new menu (BBB-126, BBB-127).
2. **Investments use the pair model** (ADR-0027). BBB-053 is merged into BBB-122.
3. **Point 11:** an optional "Zapłacono z konta" on the property purchase. The money goes out of the account and is not an expense (BBB-128).
   **Point 17:** a write-off zeroes the balance with "Spisanie: <loan name>". It is neither an expense nor an income, and no categories are created.
   The tester confirmed both bookings and their conditions (sections 3, 7 and 8).
4. **Dropped:** Tags (BBB-056), Reports (BBB-057) and Forecast (BBB-058) are moved to Ideas. Goals (BBB-054, BBB-055) is a separate optional module in the next phase (phase 8).
5. **One shared period** for the KPI bar and the cards on Podsumowanie (BBB-125).

**Still open:** point 8. The mockups will propose "Przelew na" in the transaction edit dialog.

**Round 3, mockup feedback (2026-12-13)**
- Point 8 accepted: an imported expense can be changed in the edit dialog into a transfer "Przelew na" an investment.
- The net worth card keeps "+38 900 zł od początku roku".
- The Inwestycje page gets a two-number summary (section 4).

**Round 4, mockups accepted (2026-12-13)**
- "Spisz" is renamed to "Umorzenie" in both directions: button "Umórz", dialog "Umórz pożyczkę", entry "Umorzenie: <name>", settled label "Umorzona <date>".
- Partial forgiveness: an amount field, default the whole balance, > 0 and not more than the balance. A loan reaches "Spłacone" only at 0. The label follows the entry that brought it to 0 (section 4).
- Podsumowanie: no "średnio ... / mies." lines; a new "Zainwestowano" card (section 4).

**Round 5, last answers (2026-12-13); the mockups are final**
- The Wydatki sub-line "W tym nakłady inwestycyjne" keeps its label.
- The Excel summary sheet gets a "Zainwestowano" row, the same figure as the card, with the Investments module on only (section 7).

**Round 6, build questions (2026-12-13)**
- The default shared period is the current month.
- The Transakcje h1 is plain text showing the period. Its own period picker is removed; the top bar "Okres" select with its arrows is the only period control.
- The top bar arrows stay: one month in month mode, one year in year mode, hidden for "Ostatnie 12 mies." (tester, from the mockups).

## 13. Deferred: leasing (BBB-050) and the change breakdown (BBB-052)

Kept for when the tickets return.

### Leasing

- **What exists:** `leasing_contracts` since 0001, which nothing writes. `net_worth` subtracts (count - instalments due by the calendar) x instalment + buyout for open contracts.
- **Proposal at the time:**
  - a contract card on the vehicle page, with instalment, count, first instalment date, buyout, account and notes;
  - a monthly recurring expense in a new vehicle category "Leasing";
  - "Zakończ umowę" / "End contract" sets `ended_at`, and the buyout is an ordinary vehicle expense;
  - one open contract per vehicle;
  - archiving a vehicle with an open contract is refused.
- With no Loans module any more, leasing would belong to the Vehicles module when it returns.
- **Open points:** Q13-Q15. Net worth drops by the whole obligation, because a vehicle has no value. Also open: the category and cost per km, and the buyout.
- **Findings that move with it:**
  - Ended contracts disappear from past net worth: `net_worth` reads only `ended_at IS NULL` (`commands.rs:1530-1531`). Fix: `(ended_at IS NULL OR ended_at > ?1)`. No real data is affected.
  - An instalment day of 29-31 counts as due in a shorter month only in the next month (`commands.rs:1539-1541`).
  - A lease in a currency without a rate sets `missing_rate` even when the remaining amount is 0 (`commands.rs:1543-1547`).

### Change breakdown

- **Proposal at the time:** for month M, six terms that add up to the change:
  - the result;
  - capital outlays that do not increase a value;
  - value changes;
  - exchange rates;
  - leasing;
  - "other" as the remainder.
- Dropped by the owner on 2026-12-12 (answer 21).

## 14. Build order

The build starts after the mockups are final. Each step is one ticket and one commit on `feature/net-worth`, with `cargo test` and `npm run check`. E2E runs once per batch, on the related specs only.

**Batch 1: schema and menu**
1. Migration `0017_net_worth.sql` with every schema change of section 3, plus the TST-078 fix (`l.id IS NOT NULL`). Nothing in the UI uses the new columns yet.
2. BBB-124: the Budget module, on in profiles that already have a plan.
3. BBB-123: the Import page is removed; "Importuj z pliku" moves to Transakcje, and the Excel import moves to Ustawienia.
4. BBB-126: Rachunki becomes a tab of Nieruchomości, and the badge moves.
5. BBB-125: Podsumowanie with one shared period and no average lines. The Wydatki sub-line "W tym nakłady inwestycyjne" keeps its label.
6. E2E: navigation, layout, import, bills and dashboard specs.

**Batch 2: system bookings and loans**
7. "Ensure not a system booking" and the `booking` field of `TransactionRow` (section 3), done in the first ticket that needs them.
8. BBB-128: the property purchase paid from an account.
9. BBB-048: the Loans section in Konta i kursy, with the computed settled state and label.
10. BBB-049: Spłata, Odsetki and Umórz (partial forgiveness, deleting the entry as the undo).
11. E2E: properties, property detail, accounts and the new loan specs.

**Batch 3: investments and net worth**
12. BBB-122: investments with the pair model, types in Settings, buy, sell, value update, closing, linked income, point 8 ("Przelew na" an investment in the edit dialog and in the bank import), and the Inwestycje summary.
13. BBB-070: the value chart and the gain for properties and investments.
14. BBB-051: the net worth card and history, the Zainwestowano card, and the Excel summary blocks with the "Zainwestowano" row (a Rust test checks it equals the card).
15. BBB-127: the help, the tour and "Co nowego". The "Rachunki" step says that bills are added on the property page and then appear in the Rachunki tab, which shows only when bill schedules exist (tester, 2026-12-13).
16. E2E: investments, net worth, export and help specs. Then a full check before the owner's acceptance.

**Reasons**
- The menu changes come first, so the later screens are built in their final places.
- The bookings without lines (purchase, forgiveness) share one lock and one display rule, so they are built next to each other.
- Net worth comes after investments and loans, because it adds up their values.
