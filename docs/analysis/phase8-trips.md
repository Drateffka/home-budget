# Phase 8: Trips (analysis)

Status: draft for the owner, 2026-12-21. Branch `feature/trips` (from `main` 193b83a, after 0.4.2). Nothing is built yet. Mockups: `docs/design/phase8/` (local only, see its README).

The owner asked for this on 2026-12-21: an optional "Podróże" module in which every trip is a record, like a vehicle or a property. The main purpose is recording trip costs and looking at them later; planning comes second. Trips can be compared side by side (2 to about 5), like products in an online shop.

Phase number: `docs/backlog.md` still has "Phase 8: Goals, v0.5.0" (BBB-054, BBB-055), and numbers 0 to 11 are taken. This document says "phase 8" because the brief does; the proposed default is phase 12 for Trips (v0.5.0), phase 13 for syncing a shared profile (v0.6.0), and Goals after both (question 1 in section 12).

## 0 What exists today

- Modules are settings keys with `'0'`/`'1'` values: `module_properties`, `module_vehicles`, `module_budget`, `module_investments`, `module_goals` (`DEFAULT_SETTINGS` in `src-tauri/src/db.rs`). Settings > Aplikacja > Moduły lists them with a switch and a one-line hint; the sidebar (`src/lib/components/Sidebar.svelte`) shows an item only when its module is on. Turning a module off hides it but keeps the data.
- Vehicles (phase 6) are rows in `assets` (kind/role `vehicle`). A cost line points at its vehicle through `transaction_lines.asset_id`; the line category must have scope `vehicle` (`vehicle_category_required`), and a vehicle-scope category needs a vehicle (`vehicle_required`). All vehicle categories are folded under one `vehicle_group` row in Budżet and Podsumowanie (ADR-0026), unless a filter is on.
- `categories.scope` is `general | property | property_group | vehicle | vehicle_group` (CHECK constraint since 0015, so a new scope needs a table rebuild; migration numbers that rebuild are listed in `REBUILD_MIGRATION_VERSIONS` in `db.rs`).
- All income and expense figures come from the view `line_values` (lines of income and expense transactions, net of refunds). Balances, net worth and Środki come from `account_movements`. Anything that is not a transaction line is invisible to both.
- `LineFilter` (commands.rs) filters by `asset_id` (null = any, 0 = all properties, -1 = all vehicles, -2 = all investments, id = one asset), categories, accounts, dates and the amount range (BBB-132). `filtered_lines()` builds the shared SQL.
- Currencies: every transaction stores `rate_to_base` (ADR-0003); `db::rate_to_base(conn, currency, date)` takes the latest rate on or before the date (NBP rates can be downloaded). `missing_rate` is returned when no rate exists.
- Settings > Finanse is a list of collapsed sections in three groups (BBB-130); the sections of modules that are off are hidden.
- Nothing about trips exists. The only travel-like things today are general categories such as "Rozrywka" or "Nieregularne".

## 1 Scope per owner point

| # | Owner point | Where it lands |
|---|---|---|
| 1 | Dates | `trips.start_date`, `trips.end_date` (end optional while planning) |
| 2 | Number of participants | `trips.people` (count); names only when the settlement is used (point 5) |
| 3 | Destination and description | `trips.name` (shown as the title, e.g. "Lizbona"), `trips.destination`, `trips.description` |
| 4 | Free planning note, secondary | `trips.note`, a collapsed section at the bottom of the trip page |
| 5 | Cost per person and who owes whom, secondary | Computed (section 4); participants and payers in `trip_participants` and `trip_costs.paid_by`; split per cost in `trip_cost_shares` (3.6); repayments in `trip_settlements` (3.5) |
| 6 | Trip expense categories, from Settings > Finanse or quickly from the module | Categories with scope `trip`, under one `trip_group` row; a new collapsed section "Kategorie podróży"; a "+" chip in the cost dialog |
| 7 | Several currencies, simply | Each cost keeps its currency and `rate_to_base`; trip totals in the base currency |
| 8 | Costs synced with Transactions or entered separately | Section 2 (options) and section 3 (model) |
| - | Comparison of 2 to about 5 trips | "Porównaj" panel inside the module (section 6) |
| - | Optional module | `module_trips` (section 3.3) |

## 2 Trip costs and transactions (owner point 8)

The question: a trip cost may already be in Transakcje (paid by card from an account, imported from the bank), or it may never touch the accounts in the app (cash brought from home and already counted when withdrawn, a share paid by a co-traveller, a cost from before the app was used). The owner wants both, and they must not be counted twice.

### Option A: tag on the transaction line only (the vehicle pattern)

Every trip cost is a normal transaction line with a new column `transaction_lines.trip_id`.

```sql
CREATE TABLE trips (id INTEGER PRIMARY KEY, name TEXT NOT NULL, start_date TEXT, end_date TEXT, people INTEGER NOT NULL DEFAULT 1, ...);
ALTER TABLE transaction_lines ADD COLUMN trip_id INTEGER REFERENCES trips(id) ON DELETE SET NULL;
```

Costs "outside the accounts" are recorded by creating a cash account (for example "Gotówka w podróży") and booking expenses from it.

- Pros: one source of truth; KPIs, budget, export, filters and search work as for vehicles; least code; no double counting by construction.
- Cons: costs that are not the user's money (a co-traveller paid the hotel) would wrongly raise Wydatki and lower Środki; a cash account must be topped up by a transfer first, which is extra work; there is no "who paid" for the settlement; old trips from before the app cannot be entered without faking account history.

### Option B: a separate trip ledger only

Trip costs live in their own table and never touch accounts or KPIs. A "Kopiuj do transakcji" action may create a transaction, but the two are not linked.

```sql
CREATE TABLE trip_costs (id INTEGER PRIMARY KEY, trip_id INTEGER NOT NULL REFERENCES trips(id) ON DELETE CASCADE,
  date TEXT NOT NULL, description TEXT NOT NULL DEFAULT '', category_id INTEGER NOT NULL REFERENCES categories(id),
  amount INTEGER NOT NULL, currency TEXT NOT NULL, rate_to_base REAL NOT NULL, paid_by INTEGER REFERENCES trip_participants(id));
```

- Pros: the module is fully isolated; no shared screen changes; any payer, any date, any currency.
- Cons: everything paid by card must be typed twice (once in Transakcje, once in the trip) or the trip total is wrong; bank import cannot fill trips; edits on one side never reach the other; the owner explicitly asked for sync with Transakcje.

### Option C (recommended): tag on the line plus costs outside the accounts

Two kinds of trip cost, shown in one list on the trip page:

1. Linked cost: a normal transaction line with `transaction_lines.trip_id` set (option A). It is the user's money, it counts in KPIs, budget and balances exactly as any expense, and it is created from Quick add, from the transaction editor, from the trip page ("Dodaj koszt" with "Z konta" on), or by attaching existing transactions ("Dołącz z transakcji"). Its payer is always "Ja".
2. Cost outside the accounts: a row in `trip_costs` (option B table). It never appears in Transakcje, KPIs, Budżet, net worth or Środki. It has its own date, amount, currency, rate and payer.

Trip total = linked line values + outside costs, both in the base currency. A cost is in exactly one place, so nothing is counted twice.

- Pros: covers both cases the owner named; bank import and card payments fill trips through the normal transaction flow; the module adds no second copy of any amount; the settlement can use payers; turning the module off leaves Transakcje intact.
- Cons: two code paths on the trip page (list union, edit opens either the transaction editor or the cost dialog); shared screens must learn the trip tag (section 7); a linked line cannot be both a vehicle cost and a trip cost (question 5).

Variant rejected inside C: putting every cost in `trip_costs` with an optional `line_id` pointer to the transaction. It keeps amount, date and currency in two places, needs sync on every edit, refund, import merge and undo, and breaks when a line is deleted. The tag on the line avoids that.

Recommendation: option C. Mockups: the recommended flow is `Koszt-z-konta` and `Koszt-poza-kontami` (one dialog, switch "Z konta"); the alternative B flow is `Alternatywa-B-koszt`, and the plain tag of option A is what Quick add shows in `SzybkieDodawanie-podroz`.

## 3 Data model (proposed migration 0020, not written as a file)

Migrations 0001-0019 stay unchanged. 0020 rebuilds `categories` (new scopes in the CHECK), so 20 joins `REBUILD_MIGRATION_VERSIONS`.

```sql
CREATE TABLE trips (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    destination TEXT NOT NULL DEFAULT '',
    description TEXT NOT NULL DEFAULT '',
    start_date TEXT,
    end_date TEXT,
    people INTEGER NOT NULL DEFAULT 1 CHECK (people >= 1),
    note TEXT NOT NULL DEFAULT '',
    archived_at TEXT,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%d %H:%M:%f', 'now')),
    CHECK (end_date IS NULL OR start_date IS NULL OR end_date >= start_date)
);

CREATE TABLE trip_participants (
    id INTEGER PRIMARY KEY,
    trip_id INTEGER NOT NULL REFERENCES trips(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    is_me INTEGER NOT NULL DEFAULT 0 CHECK (is_me IN (0, 1)),
    sort_order INTEGER NOT NULL DEFAULT 0
);
CREATE UNIQUE INDEX trip_participants_one_me ON trip_participants(trip_id) WHERE is_me = 1;

CREATE TABLE trip_costs (
    id INTEGER PRIMARY KEY,
    trip_id INTEGER NOT NULL REFERENCES trips(id) ON DELETE CASCADE,
    date TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    category_id INTEGER NOT NULL REFERENCES categories(id),
    amount INTEGER NOT NULL CHECK (amount > 0),
    currency TEXT NOT NULL REFERENCES currencies(code),
    rate_to_base REAL NOT NULL,
    paid_by INTEGER REFERENCES trip_participants(id) ON DELETE SET NULL
);
CREATE INDEX trip_costs_trip ON trip_costs(trip_id);

ALTER TABLE transaction_lines ADD COLUMN trip_id INTEGER REFERENCES trips(id) ON DELETE SET NULL;
CREATE INDEX transaction_lines_trip ON transaction_lines(trip_id);

CREATE TABLE trip_cost_shares (
    id INTEGER PRIMARY KEY,
    line_id INTEGER REFERENCES transaction_lines(id) ON DELETE CASCADE,
    trip_cost_id INTEGER REFERENCES trip_costs(id) ON DELETE CASCADE,
    participant_id INTEGER NOT NULL REFERENCES trip_participants(id) ON DELETE CASCADE,
    amount INTEGER CHECK (amount IS NULL OR amount >= 0),
    CHECK ((line_id IS NULL) <> (trip_cost_id IS NULL))
);
CREATE UNIQUE INDEX trip_cost_shares_line ON trip_cost_shares(line_id, participant_id) WHERE line_id IS NOT NULL;
CREATE UNIQUE INDEX trip_cost_shares_cost ON trip_cost_shares(trip_cost_id, participant_id) WHERE trip_cost_id IS NOT NULL;

CREATE TABLE trip_settlements (
    id INTEGER PRIMARY KEY,
    trip_id INTEGER NOT NULL REFERENCES trips(id) ON DELETE CASCADE,
    from_participant INTEGER NOT NULL REFERENCES trip_participants(id) ON DELETE RESTRICT,
    to_participant INTEGER NOT NULL REFERENCES trip_participants(id) ON DELETE RESTRICT,
    date TEXT NOT NULL,
    amount INTEGER NOT NULL CHECK (amount > 0),
    currency TEXT NOT NULL REFERENCES currencies(code),
    rate_to_base REAL NOT NULL,
    payment_transaction_id INTEGER REFERENCES transactions(id) ON DELETE SET NULL,
    excess_transaction_id INTEGER REFERENCES transactions(id) ON DELETE SET NULL,
    CHECK (from_participant <> to_participant)
);
CREATE INDEX trip_settlements_trip ON trip_settlements(trip_id);

ALTER TABLE refunds ADD COLUMN trip_settlement_id INTEGER REFERENCES trip_settlements(id) ON DELETE CASCADE;

-- categories rebuild as in 0015, CHECK becomes:
-- scope IN ('general','property','property_group','vehicle','vehicle_group','trip','trip_group')
-- then seed one trip_group row and the default trip categories (section 3.2)

INSERT INTO settings (key, value) VALUES ('module_trips', '0') ON CONFLICT(key) DO NOTHING;
```

Notes for the developer (Rust and SQL, briefly):

- `line_values` does not need a new column for the shared screens, because the trip tag only matters on the trip page and in the filter. It is still simpler to add `l.trip_id` to the view (drop and recreate in 0020, as 0015 did) so the filter and the trip totals reuse it. Recommended.
- `paid_by` NULL means "Ja" (the user). A trip without participant names still works: the settlement section is simply empty.
- `trip_costs.rate_to_base` is set by Rust from `db::rate_to_base` at the cost date, exactly like transactions; `missing_rate` when no rate exists. Editing a cost keeps the rate unless date or currency changed (same rule as `store_transaction`).
- `currency` must be an enabled currency of the profile; the dialog offers the profile currencies and the "+" from Konta i kursy is not repeated here (question 12).
- `trips.people` is the head count for "na osobę". When participant names exist, the UI keeps `people` equal to the number of names (one field, no mismatch).
- `trip_cost_shares` holds the split of one cost (section 3.6). No rows means "everyone, equally", so most costs have no rows.
- `trip_settlements` holds repayments between participants (section 3.5). A repayment received on the user's account is stored as ordinary refunds (`refunds` with `refund_lines` and `refund_payouts`) on the user's own card payments of the trip; `refunds.trip_settlement_id` marks them, so deleting the repayment deletes its refunds by cascade. `payment_transaction_id` is the user's own payment when the user pays someone back; `excess_transaction_id` is the "Inne" income for the part above what can be refunded.
- `trip_settlements.from_participant` / `to_participant` use `ON DELETE RESTRICT`: a participant with recorded repayments cannot be removed (`participant_has_repayments`); deleting the trip removes the repayments first through the trip cascade (Rust deletes `trip_settlements` before participants in one transaction, because SQLite does not order cascades).

### 3.1 Fields in commands

- `LineInput` gets `trip_id: Option<i64>` and `trip_shares: Option<Vec<ShareInput>>`, both `#[serde(default)]`, so recurring templates, undo entries and import payloads stored as JSON without them still load. `trip_shares` is `None` from Quick add and the transaction editor (shares left as they are) and set by the trip cost dialog and by undo (so undo restores the split).
- `TransactionRow` lines get `trip_id` and `trip_name` for display in Transakcje and account history.
- New structs: `Trip`, `TripInput`, `TripParticipant`, `TripCost`, `TripCostInput` (with `shares`), `ShareInput { participant_id, amount: Option<i64> }`, `TripSettlement`, `TripSettlementInput` (with optional `account_id` for booking; no category), `TripDetail` (trip, costs union, totals, per person, per category, shares, balances, open transfers, recorded repayments), `TripComparison`.

### 3.2 Trip categories

Trip categories are rows in `categories` with `scope = 'trip'` and `kind = 'expense'`, children of one `scope = 'trip_group'` row "Podróże" (the ADR-0022/ADR-0026 pattern):

- one budget and dashboard item "Podróże" for everything spent on trips from the accounts;
- `trip_costs.category_id` uses the same categories, so the trip page and the comparison have one set of rows for both kinds of cost;
- a line with `trip_id` must have a trip-scope category (`trip_category_required`), and a trip-scope category on a line needs a trip (`trip_required`), mirroring vehicles.

Seeded (Polish profile; English names for an English profile, as 0015 does): Transport, Noclegi, Jedzenie, Atrakcje, Ubezpieczenie, Inne. Expense class: operating (question 10).

Alternative considered: a separate `trip_categories` table with the general category kept on the line. It needs no rebuild and no budget change, but a card payment would need two categories (the general one and the trip one) and Quick add would show two chip rows. Rejected for simplicity of entry; listed as question 3.

### 3.3 Module flag

- Key `module_trips`, default `'0'`, added to `DEFAULT_SETTINGS` and seeded by 0020 for existing profiles.
- Settings > Moduły: "Podróże", hint "Koszty wyjazdów, koszt na osobę i porównanie podróży." (same length as the others).
- Off: no sidebar item, no trip picker in Quick add and the transaction editor, no "Podróż" filter group, no "Kategorie podróży" section in Finanse, no trip names in search. Data stays. Existing lines with `trip_id` still show their trip-scope category in Transakcje (as vehicle lines do with the vehicles module off), and still count in KPIs.
- Errors when the module is off and a payload still has `trip_id`: `module_off` is not needed; the picker is hidden, and Rust accepts the tag as stored (edit of an old line keeps it).

### 3.4 Relations

- Transactions: through `transaction_lines.trip_id` only. A split transaction may have lines on different trips or on no trip. Deleting a transaction removes its lines, so the trip loses those costs (expected). Undo restores them, because the undo entry stores `LineInput`.
- Categories: trip scope as above; merge only within trip scope (`merge_scope_mismatch` extended); delete blocked while used by lines or `trip_costs` (usage count includes `trip_costs`).
- Vehicles: a line has either `asset_id` (vehicle, property, investment) or `trip_id`, never both (`trip_asset_conflict`). Fuel bought on a road trip by car is booked either as the vehicle's fuel (counts in consumption) or as the trip's Transport, not both. Question 9.
- Properties: none. A rented holiday flat is a trip cost (Noclegi), not a property cost.
- Accounts: only linked costs touch accounts. `trip_costs` have no account.
- Refunds: a refund on a linked line lowers `line_values`, so it lowers the trip total too (a cancelled excursion refunded by card). Repayments between participants are not refunds and never lower the trip total (question 6, section 3.5).

### 3.5 Repayments (owner answers to questions 6, 11 and 20)

The settlement can record that someone paid back, fully or partly. In "Do oddania" each open transfer has a "Zapisz zwrot" button next to the person; it opens a small dialog with who pays, to whom, date, amount and currency. The amount is prefilled with the full open amount and can be lowered for a partial repayment. The row goes to `trip_settlements` and the open balances go down; the rest stays in "Do oddania". The trip total, "Na osobę" and the comparison never change (question 6).

Optional booking in an account (switch "Na konto", shown only when one side is the user):

- Someone pays the user back: the money is booked as a refund, exactly like a shop refund (owner answer to question 20). It lowers Wydatki and does not raise Przychody.
  - It reuses `refunds.rs`: Rust creates one ordinary refund per user's card payment of the trip (linked lines whose payer is the user), oldest payment first, each up to what is left of that line (`amount - refunded`), until the repayment is used up. The payout goes to the chosen account (`refund_payouts.received` in the account currency, as in a manual refund). The refunds carry `trip_settlement_id`.
  - Amounts: the repayment is converted to each purchase's currency at the repayment date (`db::rate_to_base`), as `refund_payouts.amount`; `received` is the repayment in the account currency.
  - Excess: the part above what can be refunded (all the user's trip card payments already fully refunded, or the repayment is larger than the person still owed) follows TST-088: the part up to what is left is the refund, the rest is one income transaction in the general "Inne" income category on the same account, without `trip_id`, stored in `excess_transaction_id`. TST-088 itself (refunds above the remaining amount in bank import and manual refunds) is fixed separately, in phase 12 or 0.4.3 as the owner decides; this design only uses its rule.
  - Repayments for outside costs the user paid in cash have no card payment to refund; with no linked payments left, the whole amount is the "Inne" excess.
- The user pays someone back: one expense transaction on the chosen account, with `trip_id` and a trip category (default "Inne" of the trip), stored in `payment_transaction_id`. It is real spending on the trip, so it counts in Wydatki under "Podróże"; it is excluded from the trip total because the cost it pays for is already in the trip (as an outside cost the other person paid).
- Trip total rule (pick and reason): the repayment cannot avoid `trip_id`, because a refund always sits on the original trip line, and `line_values` is net of refunds. So the trip sum excludes settlement effects instead: refunds with `trip_settlement_id` are added back, and lines of `payment_transaction_id` transactions are left out (section 4). A real refund of a trip line (a cancelled excursion) still lowers the trip total, as question 6 says.
- The refunds and transactions created by a repayment are locked in Transakcje (like phase 7 no-line bookings and the property sale): they are edited or deleted only from the trip. Deleting the repayment deletes its refunds (cascade) and its payment and excess transactions in the same SQL transaction. If a transaction is deleted anyway (a profile import merge), `ON DELETE SET NULL` keeps the repayment.
- Editing a linked trip line that already has repayment refunds follows the existing refund rules (`ensure_refunds_kept`, `refund_kind_locked`): the amount cannot drop below what is refunded.
- Repayments between two other participants (Ola pays Kuba) are recorded only in the trip, never in an account.

Where a received repayment lands:

| Place | Effect |
|---|---|
| Top bar Wydatki, Bilans, Stopa oszczędności | Lower in the month of the refunded card payment, not the repayment month, because `line_values` keeps the purchase date (as every refund today). The "Inne" excess raises Przychody in the repayment month |
| Top bar Przychody | Unchanged, except the excess |
| Majątek netto, Środki, account balance | Up on the repayment date (`refund_payouts` in `account_movements`) |
| Budżet | The "Podróże" group row goes down in the purchase month, where the full card payment sat |
| Podsumowanie | Same as Budżet: "Podróże" goes down in the purchase month |
| Trip total, "Na osobę", comparison | Unchanged |
| Excel, transactions sheet | The refunded card payment shows the refund in "Refunded" and a lower net amount (existing columns); the excess is an ordinary income row in "Inne" |
| Excel, "Podróże" sheet | The repayment row with date, from, to, amount and the account; costs keep their gross amounts |

### 3.6 Split per cost (owner answer to question 9)

Each cost, linked or outside, can be split differently from "everyone, equally".

- "Dzielone na" with a checkbox per participant (all ticked by default) and a mode switch "Po równo" / "Kwoty".
- Po równo: one `trip_cost_shares` row per ticked participant with `amount` NULL. If everyone is ticked, no rows are stored.
- Kwoty: one row per ticked participant with an amount in the cost's own currency; the amounts must add up to the cost amount (`split_sum_mismatch`); at least one person is ticked (`split_empty`).
- Shares exist only when the trip has participant names; with only a head count, every cost is "everyone, equally".
- Key: `line_id` for linked costs, `trip_cost_id` for outside costs. Deleting the line or the outside cost deletes its shares (`ON DELETE CASCADE`); deleting a participant deletes their share rows (the UI blocks removing a participant who paid a cost or has repayments, so this only happens for people with nothing paid).
- Detaching a line from a trip (`trip_id` set to NULL by `detach_trip_line`, by editing the line, or by deleting the trip through `ON DELETE SET NULL`) does not cascade, so Rust deletes the line's shares in the same transaction; `delete_trip` does this before removing the trip. Moving a line to another trip also clears its shares (the participants belong to the old trip).
- Editing a linked line's amount in the transaction editor when it has "Kwoty" shares: the amounts no longer add up, so Rust switches that line to "Po równo" among the same ticked people (keeps who, drops the amounts). The trip page shows the cost as "Po równo" afterwards. No error, because the transaction editor does not show the split.
- A refund on a linked line lowers its value; shares in "Kwoty" mode are applied as fractions of the original line amount to the net value, so the shares still add up to the cost.
- "Na osobę" in the cards, the list and the comparison stays total / people. The split only affects the settlement.

## 4 Formulas

All money in minor units; base currency = profile base currency.

- Linked part: `SUM(base_amount) FROM line_values WHERE trip_id = :trip`, plus the base value of refunds with `trip_settlement_id` on those lines (added back, so repayments never lower the trip), minus lines of transactions referenced by `trip_settlements.payment_transaction_id` (the user's own repayments). Net of real refunds; expense lines only; an income line on a trip, for example a deposit returned, is subtracted (question 13).
- Outside part: `SUM(ROUND(amount * rate_to_base)) FROM trip_costs WHERE trip_id = :trip`.
- Total = linked + outside.
- Per person = ROUND(total / people). Per day = ROUND(total / days), days = end - start + 1 (only with both dates). Per person per day only in the comparison.
- Per category: union of both parts grouped by `category_id`.
- Share of participant i in cost c (base currency, value_c = the cost's base value):
  - no share rows: value_c / n;
  - "Po równo" rows: value_c / k for the k ticked people, 0 for the others;
  - "Kwoty" rows: value_c * amount_i / cost amount (exact for outside costs; for a linked line with real refunds it scales to the net value; repayment refunds are not deducted, see the linked part).
  - Each cost is rounded to minor units separately; the remainder goes to the first ticked participant, so the shares of a cost add up to its value.
- share_i = sum of share of i over all costs. My share is shown in the settlement.
- Settlement (only with at least two named participants):
  - paid_i = sum of costs whose payer is i (linked costs: the `is_me` participant);
  - sent_i / received_i = sum of recorded repayments from / to i, each `ROUND(amount * rate_to_base)`;
  - balance_i = paid_i - share_i + sent_i - received_i (sums to 0 across participants);
  - open transfers: repeatedly match the largest debtor with the largest creditor and move min(|debt|, credit); at most n - 1 transfers; balances within 1 unit of the base currency count as settled.
- Repayments change only the balances, never the trip total or "Na osobę".
- Currency display: a cost shows its original amount and currency; totals, per person and the settlement are in the base currency. When a trip has costs in one foreign currency only, the trip header also shows the total in that currency (question 12). "Base currency" is the profile's base currency, whatever it is (PLN in the mockups); no text assumes zł.

## 5 Planned Rust commands

New module `src-tauri/src/trips.rs` (plus `trips/` for comparison and settlement if it grows), tests at the bottom as elsewhere.

| Command | Purpose |
|---|---|
| `list_trips(include_archived)` | List rows: name, dates, people, total, per person, cost count |
| `get_trip(id)` | `TripDetail`: header, participants, costs union sorted by date, per category, totals, settlement |
| `create_trip(input)` / `update_trip(id, input)` | Header fields and participant names |
| `set_trip_archived(id, archived)` | Archive or restore |
| `delete_trip(id)` | Deletes the trip and its outside costs; linked lines lose the tag (`ON DELETE SET NULL`); the confirm shows both counts |
| `create_trip_cost(input)` / `update_trip_cost(id, input)` / `delete_trip_cost(id)` | Outside costs |
| `attach_trip_lines(trip_id, lines)` / `detach_trip_line(line_id, category_id)` | Tag existing lines with the trip category picked per line; detaching restores a general category and deletes the line's shares |
| `set_cost_shares(target, shares)` | Split of one cost; target is a line id or a trip cost id |
| `create_trip_settlement(input)` / `update_trip_settlement(id, input)` / `delete_trip_settlement(id)` | Repayments; with "Na konto", creates (or recreates on update) the repayment refunds through `refunds::add_refund_in`, the "Inne" excess income, or the user's payment transaction, all in one SQL transaction |
| `trip_candidates(trip_id)` | Expense lines in the trip dates (plus 14 days before for advance bookings) without a trip, for "Dołącz z transakcji" |
| `compare_trips(ids)` | 2 to 5 ids; rows for section 6 |

"Dodaj koszt" with "Z konta" on calls the existing `create_transaction` with one line carrying `trip_id`; no new command.

Errors (UI keys `error.*`): `trip_name_required`, `trip_dates_invalid`, `trip_people_invalid`, `trip_category_required`, `trip_required`, `trip_asset_conflict`, `trip_not_found`, `trip_cost_amount_positive`, `split_sum_mismatch`, `split_empty`, `repayment_same_person`, `repayment_amount_positive`, `repayment_account_needs_me`, `repayment_locked` (editing a repayment refund or transaction outside the trip) (booking to an account when neither side is the user), `participant_has_repayments`, `participant_has_costs`, `compare_count` (fewer than 2 or more than 5), `missing_rate` (existing), `merge_scope_mismatch` (existing, extended).

## 6 UI outline

Sidebar: "Podróże" after "Inwestycje" (icon: a suitcase, 1.75 px stroke). Menu becomes nine items with the module on.

- List (`/trips`): title "Podróże", buttons "Porównaj" and "Nowa podróż". Table: name with destination and dates under it, people, total, per person. Upcoming and current trips first, then past by start date descending. "Zarchiwizowane (n)" collapsed at the bottom. Empty state: one line and the "Nowa podróż" button (mockup `Podroze-pusto`).
- New trip: a dialog with name, destination, dates, people; description optional. Saving opens the trip page (mockup `Podroz-nowa`).
- Trip page: header (name, destination, dates, people, actions "Edytuj", "Dodaj koszt"); three cards: Razem, Na osobę, Na dzień; costs table (date, description, category, amount in original currency, base amount, "Z konta"/"Poza kontami" marker, payer when the settlement is used); per category bars; then two collapsed secondary sections: "Rozliczenie" and "Notatka" (mockup `Podroz`).
- Add cost dialog (recommended): one dialog, switch "Z konta" on by default. On: account, date, amount, category chips (trip categories plus "+"), description; saving creates a transaction. Off: currency, date, amount, category chips, description, "Kto zapłacił" (only with participant names). Under the amount a small "Dzielone na: wszyscy (4)" control (only with participant names) expands a panel with a checkbox per person, "Po równo" / "Kwoty", an amount per person in "Kwoty" mode, and "Suma x z y". Collapsed by default, so the dialog keeps its height; expanded it is 455 px at 960x640 and still does not scroll. Mockups `Koszt-z-konta`, `Koszt-poza-kontami`, `Koszt-podzial`.
- Attach existing: "Dołącz z transakcji" lists candidate lines with checkboxes. Each row shows date, description, amount and the line's current category (for example "Jedzenie"), and next to it a trip category picker the user must fill for that line (for example "Jedzenie" of the trip, or "Noclegi"). Under option C with trip scopes the general category cannot be kept: attaching moves the amount from its general category to "Podróże" in Budżet and Podsumowanie, also in months that are already budgeted. The dialog says this once above the list ("Kategoria zmieni się na kategorię podróży") and Save shows the count of changed lines. Detaching asks for a general category to restore (question 4).
- Comparison: "Porównaj" opens a picker of trips (checkboxes, 2 to 5), then a side by side panel: one column per trip, rows Termin, Dni, Osoby, Razem, Na osobę, Na dzień, Na osobę dziennie, then one row per trip category, then "Poza kontami". The lowest value is marked (dot and bold accent) only in "Na osobę" and "Na osobę dziennie", and only among trips that have ended; a trip that has not ended (only advance costs) is never marked. Other rows are plain. Mockups `Porownanie-2`, `Porownanie-5`.
- Settlement section ("Rozliczenie", collapsed by default): participant chips with "+ Osoba"; one card per person with the open balance, the share and what they paid; "Do oddania" with the open transfers, each with "Zapisz zwrot"; "Zwroty" with the recorded repayments (date, who to whom, amount, account tag when booked). In the costs table the payer column shows the split under the payer ("3 z 4 osób", "kwoty"). Mockups `Podroz-rozliczenie`, `Zwrot-zapis`.
- Repayment dialog: opened by "Zapisz zwrot" next to a person in "Do oddania" (or empty from the section header). Kto oddaje, Komu (prefilled), Data, amount with currency prefilled with the full open amount and editable for a partial repayment ("z 2 030,00 zł" next to it), switch "Na konto" (shown only when one side is "Ja") with Konto. No category field. Mockup `Zwrot-zapis`.
- Quick category add: the "+" chip at the end of the category row opens a small inline field "Nowa kategoria" with "Dodaj"; the new category is selected. Mockup `Koszt-nowa-kategoria`.
- Quick add (global "Dodaj"): the existing "Przypisz do" picker gets a "PODRÓŻE" group (active trips only). Choosing a trip switches the category chips to trip categories. No new field, so the dialog height does not change and never scrolls (mockup `SzybkieDodawanie-podroz`).
- Settings > Finanse: section "Kategorie podróży" in the Kategorie group, after "Kategorie pojazdów"; count "6 kategorii". Settings > Moduły: the new switch (mockup `Ustawienia-moduly`).

## 7 Effects on existing features (every place that sums or filters transactions)

The phase 7 lesson (TST-078, TST-080): every place that sums or filters transactions is listed with what changes or why nothing does. "Linked" = line with `trip_id`; "outside" = `trip_costs` row.

| # | Place | Code | Change | Why |
|---|---|---|---|---|
| 1 | Top bar: Przychody, Wydatki, Bilans, Stopa oszczędności | `month_flow` via `filtered_lines()` on `line_values` | None | Linked costs are ordinary expense lines and must count; outside costs are not in `line_values`, so they never count. Test: an outside cost leaves the top bar unchanged |
| 2 | Top bar: Zostało w budżecie | `month_flow` planned vs spent | None in the formula | Linked trip spending is part of operating expenses; the plan is set on the "Podróże" group row (item 4) |
| 3 | Top bar: Majątek netto | `net_worth` on `account_movements` | None | Linked transactions move accounts as before; outside costs have no account |
| 4 | Top bar: Środki | `net_worth::funds` | None | Same as 3 |
| 5 | Budżet (month and year) | `budget_rows`, `year_budget`, `query_category_months` | Map scope `trip` to the `trip_group` row, as `vehicle` maps to `vehicle_group`; show "Podróże" only when the module is on or it has spending | Otherwise trip categories would appear as loose rows or be missing |
| 6 | Podsumowanie (three blocks, category charts, year months) | `range_months`, `category_months`, `range_total`, dashboard folding in `src/routes/+page.svelte` | Fold trip categories under "Podróże" unless a filter is on, exactly like vehicles | Same reason as 5 |
| 7 | Majątek netto history and breakdown (Konta i kursy) | `net_worth.rs` | None | Account based |
| 8 | Transakcje list | `read_transactions` | Show the trip name next to the category on tagged lines | Display only; sums unchanged. Outside costs are not transactions and are not listed (they live on the trip page) |
| 9 | Filters panel and chips | `LineFilter`, `FiltersPanel.svelte`, chips in `routes/month/+page.svelte` | New group "Podróże" in the assignment filter: "Tylko podróże" (any trip) and one entry per trip; chip "Podróż: Lizbona". Implemented as a separate `trip_id` field in `LineFilter` (null any, 0 any trip, id one trip) because trips are not assets | Owner can see all trip spending in Transakcje and on Podsumowanie |
| 10 | Amount filter (BBB-132) | `LineFilter` amount range | None | Works on lines; trip lines are lines |
| 11 | Search | `find_transactions`, `searchable_assets` | Match trip names on tagged lines when the module is on (as property and vehicle names) | Typing "Lizbona" should find the trip's card payments |
| 12 | Quick add | `QuickAdd.svelte`, `validate_transaction` | "PODRÓŻE" group in "Przypisz do"; trip categories when a trip is chosen; `trip_category_required`, `trip_required`, `trip_asset_conflict` | Main way linked costs are created |
| 13 | Suggestions (description autocomplete) | `suggestions` | Do not carry `trip_id`; when the remembered category is trip scope, the suggestion keeps the description and amount but not the category | A trip is one-off; copying a trip category without a trip would fail `trip_required` |
| 14 | Recurring transactions | `recurring.rs` (templates as JSON) | Trip picker hidden in recurring mode; Rust rejects `trip_id` in a template (`trip_recurring`) | Trips are one-off; old templates load because of `serde(default)` |
| 15 | Duplicate transaction | `recurring.rs:418` line copy | Copy `trip_id` too | A second dinner on the same trip |
| 16 | Import review (bank import) | `bank_import/*`, `app_sides.rs`, `BankImportRow.svelte` | No trip picker in the review in v1; trip-scope categories are not offered there. Imported card payments are tagged afterwards with "Dołącz z transakcji" on the trip page | Keeps the review unchanged; matching (`app_sides`) is per transaction and unaffected by a line tag |
| 17 | Import rules | `import_rules.rs` | Trip-scope categories excluded from rule targets (problem like `VehicleRequired`) | A rule cannot know the trip |
| 18 | Refunds | `refunds.rs`, `refund_options.rs`, refund dialog, bank import refund matching | Repayment refunds are created through `add_refund_in` with `refunds.trip_settlement_id`; such refunds are locked in the refund dialog and in the purchase view (edited from the trip); bank import does not offer them for matching | A real refund still lowers the trip total; a repayment refund is added back in the trip sum (section 3.5). Refunds above the remaining amount follow TST-088 |
| 19 | Excel export (analysis workbook) | `analysis_export.rs`, `ExcelExportDialog.svelte` | Transactions sheet: new column "Podróż". New sheet "Podróże": one row per cost of every trip (linked and outside), column "Liczone w wydatkach" Tak/Nie, a "Podział" column (empty, "3 z 4 osób", or the amounts), plus a per-trip total row; below, the recorded repayments (date, from, to, amount, booked account). Repayments booked to an account appear in the transactions sheet as refunds on the trip card payments ("Refunded" column, lower net amount), the "Inne" excess as ordinary income, and the user's own repayment as a trip expense row. Sheet only when trips exist | Owner reviews data in Excel; outside costs must be visible but clearly not counted |
| 20 | CSV export | `maintenance.rs` (around line 215) | Add column "trip" | Full data export should not lose the tag; outside costs, shares and repayments are separate CSVs `trip_costs.csv`, `trip_cost_shares.csv`, `trip_settlements.csv` (question 14) |
| 21 | Bills (Rachunki tab) | `bills.rs` | None | Property scope only |
| 22 | Vehicle pages, comparison, fuel stats | `vehicles/*.rs` | None in code | They read lines with a vehicle `asset_id`; a trip line has none. Fuel booked on a trip is not in consumption (question 5) |
| 23 | Property pages and categories | `property_categories.rs`, `assets.rs` | None | Property scope only |
| 24 | Investments | `investments.rs` | None | Securities assets only |
| 25 | Category editor, merge, archive, delete | `merge_category`, `delete_category`, `CategoryEditor.svelte` | Trip scope section; merge only inside trip scope; usage counts include `trip_costs` | Avoid orphaned or mixed categories |
| 26 | Undo delete | `UndoLog` with `TransactionInput` | Fill `LineInput.trip_shares` when the undo entry is made | Restores the tag and the split |
| 27 | Old Excel import | `excel_import` | None | Template has no trips |
| 28 | Profile backup, restore, import | whole SQLite file | None | Tables travel with the file |
| 29 | Help and "What's new" | `Help.svelte`, version history | New tour step and help line for Podróże when the module is on | BBB-127 rule: help follows the menu |
| 30 | Repayments booked to an account | `trip_settlements`, `refunds.trip_settlement_id`, `ensure_edit_allowed` | New: received repayment = refunds on the user's trip card payments (+ "Inne" income for any excess, TST-088 rule); paid repayment = expense with `trip_id` excluded from the trip sum; all locked in Transakcje | Wydatki and "Podróże" in Budżet and Podsumowanie go down in the purchase month; Przychody unchanged except the excess; balances, Majątek netto and Środki move on the repayment date; trip total unchanged (table in section 3.5) |

## 8 Unit tests (Rust, bottom of `trips.rs` / `commands.rs`)

- An outside cost changes neither `summary` (income, expenses, budget left) nor `net_worth` nor `funds`.
- A linked cost counts once in `summary` and once in the trip total; the same amount as an outside cost plus a linked cost gives a total of two amounts and Wydatki of one.
- Trip total, per person, per day; trip without end date has no per day; people = 1.
- Multi-currency: an EUR outside cost uses the rate on or before its date; `missing_rate` without a rate; editing the description keeps the stored rate.
- Settlement: three people, two payers, balances sum to 0 with odd minor units; at most n - 1 transfers; no names gives no settlement.
- Split: "Po równo" among 3 of 4 gives 0 to the fourth; "Kwoty" in EUR converts with the cost's rate; `split_sum_mismatch`, `split_empty`; shares of every cost add up to its value after rounding.
- Split lifecycle: detaching a line, moving it to another trip and deleting the trip remove its shares; deleting the line or the outside cost cascades; editing a linked line's amount turns "Kwoty" into "Po równo" among the same people; undo of a deleted transaction restores the split.
- Repayments: a recorded repayment lowers the open balances and leaves the trip total, "Na osobę" and the comparison unchanged; a partial repayment leaves the rest open; "Na konto" for a received repayment creates refunds on the user's trip card payments, oldest first, lowering Wydatki and the "Podróże" budget row in the purchase month and leaving Przychody unchanged; a repayment above what is left creates the "Inne" excess income; a paid repayment adds Wydatki but not the trip total; a real refund on the same line still lowers the trip total; deleting the repayment deletes its refunds and transactions; editing them outside the trip gives `repayment_locked`; `repayment_same_person`, `repayment_account_needs_me`; `participant_has_repayments`; deleting a trip with repayments works.
- An income line tagged with a trip (question 13) lowers the trip total; the "Inne" excess of a repayment has no `trip_id` and never does.
- `trip_category_required`, `trip_required`, `trip_asset_conflict`, `trip_recurring`.
- Refund on a linked line lowers the trip total.
- Deleting a trip keeps the linked transactions and removes the outside costs; deleting a transaction removes its cost from the trip.
- Budget and `category_months` map trip categories to the "Podróże" group row.
- `LineFilter` with `trip_id` 0 and with one id; search finds the trip name only with the module on.
- `compare_trips` rejects 1 and 6 ids; category rows are the union of the trips' categories.
- Migration 0020 on a 0.4.2 database keeps every category id and line, and seeds `module_trips = '0'`.

## 9 Default decisions (used unless the owner says otherwise)

1. Option C for point 8.
2. Trip categories in `categories` with scope `trip` under one "Podróże" group row.
3. One line belongs to either an asset or a trip, never both.
4. Every cost is shared equally by all participants unless its split says otherwise ("Dzielone na": people excluded, or amounts per person). "Na osobę" stays total / people.
5. Linked costs are paid by "Ja"; outside costs default to "Ja" too.
6. Totals in the profile's base currency; one foreign-currency total in the header when all foreign costs use one currency.
7. Comparison: 2 to 5 trips; all trips can be picked, archived ones too.
8. Comparison values: totals in base currency; the lowest value is marked only in "Na osobę" and "Na osobę dziennie", among ended trips only.
9. Trip dates do not restrict which transactions can be attached (advance bookings are common); candidates are suggested from 14 days before the start.
10. Repayments are recorded in the settlement with "Zapisz zwrot" next to the person, prefilled with the full open amount and editable for a partial repayment; they lower the open balances, never the trip cost. Booked to an account, a received repayment is a refund on the user's trip card payments (lowers Wydatki, not Przychody); any excess is "Inne" income (TST-088 rule); a paid repayment is a trip expense left out of the trip total.
11. No trip picker in bank import review and recurring.
12. The planning note is plain text, collapsed by default.

## 10 Proposed tickets

Next free key: BBB-136 (highest in `docs/backlog.md` is BBB-135). Not added to the backlog; the coordinator adds them after the owner's answers.

| Key | Title | Size | Content |
|---|---|---|---|
| BBB-136 | Trips module and trip records | L | Migration 0020 (trips, participants, trip_costs, trip_cost_shares, trip_settlements, `refunds.trip_settlement_id`, `transaction_lines.trip_id`, categories rebuild with trip scopes and seeds, `line_values` with `trip_id`, `module_trips`); Moduły switch; sidebar item; list page with empty state; new trip dialog; trip page header and cards; archive, delete |
| BBB-137 | Trip costs from transactions | L | `LineInput.trip_id` and `trip_shares`; validation errors; shares cleared on detach, move and trip delete, "Kwoty" reset on amount edit, undo keeps the split; "PODRÓŻE" in Quick add and the transaction editor; trip name in Transakcje and account history; "Dołącz z transakcji"; Budżet and Podsumowanie folding under "Podróże"; suggestions, recurring, duplicate, import rules guards |
| BBB-138 | Trip costs outside the accounts | M | `trip_costs` commands; add cost dialog with the "Z konta" switch and the collapsed "Dzielone na" control (both kinds of cost); `trip_cost_shares` and `set_cost_shares`; currencies with `rate_to_base`; costs table union on the trip page |
| BBB-139 | Trip categories | S | "Kategorie podróży" section in Settings > Finanse; "+" quick add in the cost dialog; merge and delete rules |
| BBB-140 | Per person, settlement and repayments | L | Participant names, payer, shares in the balances, open transfers; `trip_settlements` and the repayment dialog ("Zapisz zwrot" per person, prefilled full amount, partial allowed); "Na konto": refunds through `refunds.rs` with `refunds.trip_settlement_id` (oldest card payment first), "Inne" excess per the TST-088 rule, user's payment as an excluded trip expense; trip sum add-back and exclusion; locking; collapsed "Rozliczenie" section with recorded repayments; planning note section. Depends on the TST-088 rule being agreed, not on its fix |
| BBB-141 | Trip comparison | M | Picker of 2 to 5 trips; side by side panel; lowest per-person highlight among ended trips; works at 960x640 with 5 columns |
| BBB-142 | Trips in filters, chips and search | S | `LineFilter.trip_id`; "Podróże" filter group and chip; search by trip name |
| BBB-143 | Trips in Excel and CSV export | S | "Podróż" column; "Podróże" sheet with "Liczone w wydatkach", "Podział" and the recorded repayments (date, from, to, amount, account); repayment refunds in the existing "Refunded" column; CSV column and `trip_costs.csv`, `trip_cost_shares.csv`, `trip_settlements.csv` |
| BBB-144 | Help and What's new for trips | S | Tour step and help text when the module is on; version history entries (PL and EN) |

Build order (one ticket = one commit; E2E once per batch, related specs only):

1. Batch 1: BBB-136, BBB-139, BBB-138 (records, categories, outside costs; nothing shared changes yet). E2E: create trip, add outside costs in two currencies, top bar unchanged.
2. Batch 2: BBB-137, BBB-142, BBB-143 (the shared places from section 7). E2E: card payment tagged in Quick add, counted once in Wydatki and once in the trip; filter chip; export sheet.
3. Batch 3: BBB-140, BBB-141, BBB-144. E2E: settlement for three people with one cost split by amounts; a partial repayment booked to an account (Wydatki and "Podróże" down in the purchase month, Przychody unchanged, trip total unchanged, rest still open); comparison of 2 and 5 trips at 960x640.

## 11 Findings

1. The backlog's phase 8 is Goals (v0.5.0) and phase numbers 0 to 11 are used. Proposed: Trips = phase 12, v0.5.0; syncing a shared profile = phase 13, v0.6.0; Goals (phase 8) moves to v0.7.0 (question 1).
2. A line cannot carry both a vehicle and a trip without changing the vehicle rules; the analysis keeps them exclusive (question 5).
3. `line_values` is net of refunds, so trip totals drop when a linked cost is refunded. Good for cancellations; repayments from co-travellers therefore have their own table and are never booked as refunds (section 3.5).
4. The comparison with 5 trips at 960x640 leaves about 115 px per column next to the row labels; amounts up to "12 345 zł" and names like "Gdańsk 2025" fit; long row labels wrap to two lines (checked in the mockups).
5. Quick add has room for the trip only inside the existing "Przypisz do" picker; a separate field would push the dialog past 640 px height.
6. Turning the module off does not hide trip categories on existing lines; this matches vehicles but may surprise (no question; same rule as phase 6).
7. Outside costs never appear in Transakcje. If the owner expects to see them there, option C must change (question 2).
8. Attaching an existing transaction to a trip replaces its general category with a trip category, so past months in Budżet and Podsumowanie change (question 4).
9. A split keyed by `line_id` survives transaction edits only because `store_lines` keeps line ids when it updates; a future change that rewrites lines would drop splits silently. Worth a unit test (section 8).
10. A received repayment booked to an account lowers Wydatki in the month of the original card payment, which may be an earlier, already closed month (as every refund does today). That is consistent with refunds but can surprise; the trip page shows the repayment date.
11. The trip sum must add back repayment refunds and leave out the user's repayment payments; a query that reads `line_values` alone for a trip would be wrong. Worth one shared SQL function used by the trip page, the list, the comparison and the export.

## 12 Pytania do właściciela

### Odpowiedzi właściciela 2026-12-21

- Decyzje 1-7 zatwierdzone (faza 12 i wersja 0.5.0, wariant C, osobne kategorie podróży z pozycją "Podróże", zmiana kategorii przy dołączaniu, paliwo w jednym miejscu, zwrot z banku obniża koszt, wyróżnienie tylko na osobę i tylko dla zakończonych podróży).
- Q6 i Q11: potrzebny mechanizm zapisywania oddanych pieniędzy. Dodane: "Zapisz zwrot" w rozliczeniu, opcjonalnie na konto; zwrot zmniejsza salda do oddania, nie koszt podróży (sekcja 3.5, makiety `Podroz-rozliczenie`, `Zwrot-zapis`).
- Q9: koszt może pomijać osoby albo mieć różne kwoty na osobę. Dodane: "Dzielone na" w oknie kosztu (sekcja 3.6, makieta `Koszt-podzial`); "Na osobę" dalej liczy razem / liczba osób.
- Q12: sumy w walucie domyślnej profilu, plus suma w walucie wyjazdu.
- Domyślne 8, 10 i 13-19 zatwierdzone.
- Zwrot (ostatecznie): w rozliczeniu przycisk "Zapisz zwrot" przy konkretnej osobie; kwota podpowiada całość do oddania i można ją zmniejszyć (zwrot częściowy).
- Q20: zwrot zapisany na konto działa jak zwykły zwrot pieniędzy: zmniejsza Wydatki (pozycja "Podróże" w miesiącu zakupu), nie zwiększa Przychodów i nie zmienia kosztu podróży. Nadwyżka ponad to, co zostało, idzie jako przychód "Inne" (zasada z TST-088). Kategorie "Rozliczenia" nie są potrzebne.

### Decyzje

1. Numer fazy i wersja. Numery faz 0-11 są już zajęte, a w backlogu faza 8 to "Cele" (wersja 0.5.0). Wiadomo już, że synchronizacja wspólnego profilu ma być zaraz po Podróżach. Domyślnie: Podróże = faza 12, wersja 0.5.0; synchronizacja wspólnego profilu = faza 13, wersja 0.6.0; Cele (faza 8) przesuwają się za obie, wersja 0.7.0.
2. Jak łączyć koszty podróży z Transakcjami (punkt 8). Proponuję wariant C: koszt zapłacony z konta jest zwykłą transakcją oznaczoną podróżą i liczy się w wydatkach; koszt "poza kontami" zapisujesz tylko w podróży i nie liczy się ani w wydatkach, ani w majątku. "Poza kontami" obejmuje: (a) zapłacił ktoś inny, (b) gotówka odjęta już przy wypłacie z bankomatu, (c) stara podróż sprzed aplikacji. Takie koszty widać tylko na stronie podróży i w Excelu, nie w Transakcjach. Alternatywy: A (wszystko jako transakcje, gotówka jako osobne konto) albo B (podróże całkiem osobno, bez połączenia z Transakcjami). Domyślnie: C, wszystkie trzy przypadki jako "poza kontami", bez pokazywania ich w Transakcjach.
3. Kategorie podróży. Proponuję osobną listę (Transport, Noclegi, Jedzenie, Atrakcje, Ubezpieczenie, Inne), a w Budżecie i Podsumowaniu jedną pozycję "Podróże" (jak "Pojazdy"). Druga możliwość: każda płatność ma zwykłą kategorię i dodatkowo kategorię podróży (dwa wybory przy dodawaniu, bez zmian w Budżecie). Domyślnie: osobna lista i jedna pozycja "Podróże".
4. Dołączanie istniejących płatności do podróży ("Dołącz z transakcji"). Przy osobnej liście kategorii (pytanie 3) płatność nie może zachować zwykłej kategorii: kolacja zapisana jako "Jedzenie" po dołączeniu staje się "Jedzenie" podróży i w Budżecie oraz Podsumowaniu przechodzi z "Jedzenie" do "Podróże", także w miesiącach, które już zaplanowałaś. Okno dołączania pokaże przy każdej płatności jej obecną kategorię i pole wyboru kategorii podróży. Czy tak może być? Jeśli nie, trzeba wybrać drugą możliwość z pytania 3. Domyślnie: tak, kategoria się zmienia, a przy odłączeniu wybierasz z powrotem zwykłą kategorię.
5. Paliwo w podróży autem: ma się liczyć do spalania auta (Pojazdy) czy do kosztów podróży? Jedna płatność nie może być w obu miejscach. Domyślnie: wybierasz przy dodawaniu; zwykle do podróży (wtedy nie wlicza się do spalania).
6. Zwrot pieniędzy: gdy wycieczka zostanie odwołana i bank zwróci pieniądze, koszt podróży maleje. Gdy współtowarzysz odda Ci swoją część, czy to też ma zmniejszać koszt podróży? Domyślnie: zwrot z banku zmniejsza koszt; oddanie części przez współtowarzysza nie jest zapisywane w podróży.
7. Wyróżnienie w porównaniu. Wyróżnianie najniższej kwoty w każdym wierszu myli: wygrywają podróże, które jeszcze się nie odbyły (mają tylko zaliczki), i wyjazdy we dwoje. Domyślnie: wyróżniam najniższą kwotę tylko w wierszach "Na osobę" i "Na osobę dziennie" i nigdy dla podróży, która się jeszcze nie skończyła.

Decyzje ok - zatwierdzam, mam tylko nadzieje ze do punktu 6 jest jakiś mechanizm oddawania (nie widziałam go w makietach)

### Domyślne — potwierdź albo zmień

8. Liczba osób wystarczy; imiona tylko do rozliczenia. - tak 
9. Koszt dzieli się po równo na wszystkich uczestników. - dobrze żeby był mechanizm wyłączania osób z kosztów - np. ktoś nie poszedł do muzeum więc za nie nie płaci, albo w restauracji zapłacił mniej.
10. Wydatki na podróże są bieżące, nie majątkowe. - tak
11. Rozliczenie tylko wylicza, kto komu ile odda; nie zapisuje, że już oddano. - tak, ale tak jak wyżej pisałam - musi być jakiś mechanizm na to oddawanie
12. Sumy w złotych, plus suma w walucie wyjazdu, gdy wszystkie koszty zagraniczne są w jednej walucie. - suma w walucie domyślnej profilu, poza tym tak
13. Przychody w podróży (np. zwrot kaucji) odejmują się od jej kosztów. - tak
14. W Excelu osobny arkusz "Podróże" z kolumną "Liczone w wydatkach: Tak/Nie". - tak
15. Porównanie do 5 podróży naraz, także zarchiwizowanych. - tak
16. Planowanie: tylko notatka, bez budżetu podróży. - tak
17. Lista: najpierw trwające i nadchodzące, potem przeszłe od najnowszej. - tak
18. Usunięcie podróży: płatności z kont zostają w Transakcjach, koszty "poza kontami" znikają (z potwierdzeniem). - tak
19. Przy imporcie z banku nie ma wyboru podróży; dołączasz później na stronie podróży. - tak

### Nowe pytania

20. Zwrot zapisany na konto: gdy Ola odda Ci 1 500 zł, a Ty zaznaczysz "Na konto", proponuję zapisać to jako przychód w kategorii "Rozliczenia" (a gdy Ty oddajesz komuś, jako wydatek w tej kategorii). Wtedy saldo konta i Bilans miesiąca są prawdziwe, ale Przychody rosną o pieniądze, które nie są zarobkiem. Druga możliwość: zapis "neutralny", który zmienia tylko saldo konta, bez Przychodów i Wydatków (jak sprzedaż nieruchomości). Domyślnie: przychód lub wydatek w kategorii "Rozliczenia".

Odpowiedź właściciela: zwrot zapisany na konto ma działać jak normalny zwrot: zmniejsza Wydatki, nie zwiększa Przychodów, nie zmienia kosztu podróży. Przycisk zwrotu przy konkretnej osobie, kwota do zmiany przy zwrocie częściowym. Nadwyżka według TST-088 (przychód "Inne").

21. Gdy to Ty oddajesz komuś pieniądze z konta: wydatek z oznaczoną podróżą w kategorii podróży "Inne", liczy się w Wydatkach pod "Podróże", ale nie zwiększa kosztu podróży (ten koszt jest już w podróży jako koszt poza kontami). Domyślnie: tak.

Odpowiedź właściciela (2026-12-21): tak, jak w propozycji.
