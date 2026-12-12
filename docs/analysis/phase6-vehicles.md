# Phase 6 analysis: Vehicles (v0.3.0)

Sources: ADR-0008, ADR-0014, ADR-0015, ADR-0016, features.md (Modules, Quick-add dialog, Vehicle page, Asset detail), data-model.md (assets, transaction_lines, leasing_contracts, vehicle_reminders, Formulas), backlog rows BBB-043 to BBB-047 and BBB-115, the owner answers of 2026-12-06 (sections 2a-2d, 8 and 9, ADR-0026), and the current code. All examples use invented data.

## 0. What exists today

- `assets` already allows `kind = 'vehicle'` with `role = 'vehicle'` (`assets.rs` refuses any other pairing). No screen creates a vehicle yet: the Properties lists filter vehicles out.
- `transaction_lines` has `fuel_litres REAL`, `odometer_km INTEGER` and `full_tank INTEGER` since 0001, with no CHECKs. Nothing writes them: `LineInput` has no such fields. An edit keeps the stored values (BBB-101), and 0013 copied them.
- `vehicle_reminders` exists since 0001 (kind, title, due_date, due_odometer_km, repeat_months, repeat_km, done_at, and a CHECK that one trigger is set). It has no other CHECKs and no index, and nothing reads or writes it.
- `leasing_contracts` exists. `net_worth` already subtracts the remaining obligation of open contracts. No screen writes it.
- Setting `module_vehicles` exists, with its toggle in Settings ("Pojazdy" / "Vehicles", currently marked "Moduł w przygotowaniu" / "Module in preparation"). Nothing else reads it. Properties code reads `module_properties` in the sidebar, the asset field in Quick add, the filters, the dashboard and the property pages.
- Categories: vehicle lines must use `general` categories (data-model, BBB-086). The general defaults have "Transport" / "Transport" but no fuel category.

## 1. Scope per ticket

**BBB-043 Vehicles module**
- Turning the module on shows "Pojazdy" / "Vehicles" in the sidebar, the vehicle list (add, rename, archive) and the vehicle choice on income and expense lines. The data stays when it is turned off.
- A vehicle is an asset with kind and role `vehicle`. The existing commands get a list filter on the front end only.
- The asset field shows vehicles when the module is on and at least one active vehicle exists. With both modules on it is one field with two groups, Properties and Vehicles.
- Vehicle cost categories (owner answer Q1, section 2a): an expense line with a vehicle uses the vehicle list, as a line with a property uses the property list. Choosing or clearing a vehicle after a category clears the category. The fuel default of the first analysis (choosing fuel fills in the only vehicle) is dropped, because the fuel category is offered only after a vehicle is chosen.
- The module drops the "in preparation" mark.

**BBB-044 Fuel log**
- Three optional fields on an expense line with a vehicle:
  - litres and full tank: only with the fuel category;
  - odometer: on any vehicle expense line, because a service also records the mileage.
- Validation in Rust (section 6) and in the UI.
- They are stored on the line. They work in Add, Edit and Split, but not in recurring templates.
- Computed values: consumption (l/100 km) and price per litre, shown on the vehicle page (BBB-045).

**BBB-045 Vehicle page**
- Route `/vehicles/<id>`, opened from the list.
- A category x month matrix for 12 months up to the selected month, with yearly totals.
- Cost per km and total km for the period.
- A fuel section:
  - fill list (date, litres, price per litre, odometer, full tank);
  - average consumption;
  - charts of price per litre and consumption per segment.
- Explanations while data is missing.
- Leasing is not shown (section 4).

**BBB-046 Vehicle reminders**
- Add, edit, delete (with Undo) and mark as done.
- Triggers: a date, a mileage, or both.
- Kinds: insurance (OC/AC), inspection, oil service, tyres, other.
- Status per reminder: scheduled, upcoming or overdue.
- A dashboard card lists the upcoming and overdue reminders of all active vehicles, when the module is on and at least one exists.

**BBB-047 Vehicle comparison**
- One table of all active vehicles over a chosen period: average monthly cost, cost per km, consumption and km driven.
- Shown on the vehicle list when there are two or more vehicles.

## 2. Data model changes

One new migration. Rules for it:
- 0001-0013 stay as they are.
- `transaction_lines` is not rebuilt again, so the fuel fields get no new CHECKs and are validated in Rust.
- `line_values` and `account_movements` do not change.

### 0014_vehicles.sql

1. `ALTER TABLE categories ADD COLUMN fuel INTEGER NOT NULL DEFAULT 0 CHECK (fuel IN (0, 1));`
2. `CREATE UNIQUE INDEX idx_categories_fuel ON categories(fuel) WHERE fuel = 1;`. This allows at most one fuel category.
3. Rebuild `vehicle_reminders`. Nothing references it, so `foreign_keys` can stay on and 14 is not added to `REBUILD_MIGRATION_VERSIONS`. Create `vehicle_reminders_new`, copy every row, drop the old table, rename, then create the index. The new table:

| column | type | constraint |
|---|---|---|
| id | INTEGER PK | |
| asset_id | INTEGER NOT NULL | REFERENCES assets(id); role `vehicle` checked in Rust |
| kind | TEXT NOT NULL | IN ('insurance', 'inspection', 'oil_service', 'tyres', 'other') |
| title | TEXT NOT NULL | trimmed, not empty (Rust) |
| due_date | TEXT NULL | real date (Rust) |
| due_odometer_km | INTEGER NULL | >= 0 |
| repeat_months | INTEGER NULL | BETWEEN 1 AND 120 |
| repeat_km | INTEGER NULL | > 0 |
| done_at | TEXT NULL | date the reminder was done |
| done_odometer_km | INTEGER NULL | new; >= 0 |
| previous_id | INTEGER NULL | new; REFERENCES vehicle_reminders(id) ON DELETE SET NULL; the reminder this one was created from on completion |
| notes | TEXT NOT NULL | new; DEFAULT '' |
| table CHECK | | due_date IS NOT NULL OR due_odometer_km IS NOT NULL (kept) |
| table CHECK | | repeat_months IS NULL OR due_date IS NOT NULL |
| table CHECK | | repeat_km IS NULL OR due_odometer_km IS NOT NULL |

- Index: `idx_vehicle_reminders_asset ON vehicle_reminders(asset_id, done_at)`.
- Old rows that break a new CHECK (a repeat without its trigger, a repeat of 0) keep the trigger and get a NULL repeat. This is done in the INSERT ... SELECT with CASE, so the copy cannot fail.

Upgrade backup: as for the earlier migrations, `backup_before_migration` in `db.rs` writes one `-before-0014` backup per profile that has transactions when a 0.2.2 profile (version 13) is first opened; an older profile gets one backup named after its first pending migration. Nothing is specific to 0014.

### Rust step, outside the migration (BBB-043, replaced by section 2a)

What BBB-043 built, kept here for the history. Migration 0015 and BBB-117 replace it: turning the module on no longer marks or creates a category.

When the module is turned on (`update_setting('module_vehicles', '1')`), if no category has `fuel = 1`:
- the first active general expense category named "Paliwo" or "Fuel" is marked as the fuel category (trimmed, case- and diacritics-insensitive, as in 0008);
- otherwise a general expense category "Paliwo" / "Fuel" (profile language, class `operating`) is created and marked.

Settings > Finances later lets the user pick another category as the fuel category.

### Fields in commands

- `LineInput` gets `fuel_litres: Option<f64>`, `odometer_km: Option<i64>` and `full_tank: bool` (all serde default).
- An update writes them in place, together with the other line fields.
- Recurring templates and their copies drop them: `skip_serializing`, cleared in `template_of`.

## 2a. Vehicle cost categories (owner answer Q1, ADR-0026, BBB-117)

Vehicles get their own expense categories, the same way properties do (ADR-0022).

### 0015_vehicle_categories.sql

1. Rebuild `categories`, because SQLite cannot change the CHECK on `scope`. The new CHECK is `scope IN ('general', 'property', 'property_group', 'vehicle', 'vehicle_group')`. Every other column, the CHECKs, `fuel` and its unique partial index stay. Other tables reference `categories`, so the rebuild runs with `foreign_keys` off and 15 is added to `REBUILD_MIGRATION_VERSIONS`, as for 0011-0013. The ids do not change.
2. `ALTER TABLE vehicle_reminders ADD COLUMN acknowledged_status TEXT CHECK (acknowledged_status IN ('upcoming', 'overdue'))` (Q5, section 2b).
3. `line_values` needs no change: it already has `category_scope`.

### Rust step in the same transaction (like 0008)

On a database that already has categories:
- seed the group row `vehicle_group` "Pojazdy" / "Vehicles" and the six defaults in the `locale` setting (Polish without one), all `kind = 'expense'`, class `operating`:
  - Paliwo / Fuel, with `fuel = 1`;
  - Ubezpieczenie / Insurance;
  - Serwis / Service;
  - Opony / Tyres;
  - Parkingi / Parking;
  - Autostrady / Motorways.
- Before setting the flag, `fuel` is cleared on every other category. A general "Paliwo" marked by a dev build of BBB-043 stays a general category without the flag.
- Dev-build data only (no released version has vehicles): every expense line, recurring template line and import rule with a vehicle moves to the vehicle category with the same name (trimmed, case- and diacritics-insensitive), else to a new vehicle category with the old name and class. Only `category_id` changes, so monthly totals stay identical. A line whose category is missing or not an expense category aborts the migration, as in 0008.
- New profiles: `seed_categories` seeds the same rows.
- The `-before-0015` backup comes from `backup_before_migration`, as before.

### Rules

- An expense line with a vehicle uses only active `vehicle` categories (`vehicle_category_required` otherwise). A `vehicle` category without a vehicle is refused (`vehicle_required`). The checks run in `save_transaction`, the recurring commands and the bank import save, like the property ones. Income lines with a vehicle keep the general income list (Q10).
- `vehicle_group` is never used on a line (`invalid_category`), can only be renamed (`category_group_locked`) and holds the plan of the whole "Pojazdy" / "Vehicles" budget row. Vehicle categories have no plans.
- Merge only within one scope (`merge_scope_mismatch`). Merging the fuel category moves the flag to the target, as today.
- **The fuel flag:** the unique index still allows one fuel category per profile, and it must be an active `vehicle` expense category. `set_fuel_category` refuses any other category with `invalid_fuel_category`. The flag marks the fuel category even after a rename, so the name never matters. The fuel category cannot be archived or deleted while it has the flag (`fuel_category_locked`); the user moves the flag first. One fuel category stays enough, because there is no dual-fuel or electric car (Q2).
- Turning the module on or off changes no category. The vehicle list is hidden while the module is off, like the property list.
- Budget: one row "Pojazdy" / "Vehicles" (the group row), with the sum of `line_values` where `category_scope = 'vehicle'`. It is left out while the module is off and it has no plan and no amounts.
- Dashboard: expenses by category and the expense heat map fold the vehicle categories into one "Pojazdy" / "Vehicles" item. With a vehicle or category filter they are listed individually, as for properties.
- Settings, finance part: a card "Kategorie wydatków dla pojazdów" / "Expense categories for vehicles", the same editor as for properties, plus the choice "Kategoria paliwa" / "Fuel category". The vehicle list page opens the same editor with "Kategorie kosztów" / "Cost categories". Both only with the module on.
- Bill schedules keep accepting property categories only.

## 2b. Reminder badge (owner answer Q5, corrected 2026-12-06, BBB-118)

Like the bills badge (BBB-040), but there is no "OK, widzę" button: opening the module counts as seeing the alerts.

- **Sidebar badge** on "Pojazdy" / "Vehicles": the number of open reminders of active vehicles that are upcoming or overdue and not seen yet. No badge at 0. The link name for screen readers is "Pojazdy (nowe przypomnienia: 2)" / "Vehicles (2 new reminders)".
- **Seen:** opening the Vehicles module (the vehicle list or a vehicle page) marks every current alert as seen, and the badge disappears. No other action is needed.
- **Collapsible list on top of the Vehicles page:**
  - region "Przypomnienia: n" / "Reminders: n";
  - one line per upcoming or overdue reminder: status pill, "<title> · <vehicle> · <due date and/or km>";
  - 4 shown at first, then "Pokaż wszystkie (n)" / "Show all (n)", and "Zwiń" / "Collapse".
  - The reminders stay listed with their status until they are done. Seeing them does not remove them.
- **When the badge comes back:** only for an alert not seen yet, that is a reminder that becomes upcoming, or an upcoming one that becomes overdue. `acknowledged_status` stores the status that was seen. Saving the reminder clears it, but a save inside the module (the reminder dialog is only there) marks the current alerts seen again in the same step, so the badge never flashes after a save. A done reminder is never counted.
- **Dashboard card** (BBB-046) lists all upcoming and overdue reminders, seen or not, like the list on the Vehicles page.
- **Commands:**
  - `reminder_alerts(today)` returns `seen` per reminder and the badge count (the alerts not seen);
  - `mark_vehicle_reminders_seen(today)`, called when the Vehicles module opens, stores the current status of every open upcoming or overdue reminder of active vehicles.

## 2c. Vehicle filter (owner answer Q12, BBB-119)

- The Filters panel on the Dashboard and in Transactions gets vehicles in the same choice as properties (one choice, as in Quick add, Q11).
  - With both modules on, the choice is "Majątek" / "Asset", with "Dowolny" / "Any", "Tylko nieruchomości" / "Properties only", "Tylko pojazdy" / "Vehicles only", then the property group and the vehicle group.
  - With one module on, it keeps its single-module name: "Nieruchomość" / "Property" or "Pojazd" / "Vehicle".
  - Archived vehicles are listed last as "<name> (w archiwum)" / "<name> (archived)".
- In the commands, `asset_id` keeps null for any and `0` for all properties, and gets `-1` for all vehicles. A vehicle id filters to one vehicle.
- With a vehicle or "Vehicles only" filter, the dashboard works as with a property filter: the margin replaces the savings rate, net worth is hidden, and the vehicle categories are listed individually. The missing bills card is hidden, because no bill belongs to a vehicle. The reminders card follows the filter: one vehicle shows only its reminders, "Vehicles only" all of them, and a property filter hides the card (as the bills card follows the property filter).
- The Bills page keeps a property-only select. The shared filter value is ignored there when it is a vehicle.
- The vehicle page gets "Pokaż transakcje" / "Show transactions", which opens Transactions filtered to the vehicle, like the property page.

## 2d. Vehicles in the bank import review (owner answer Q8, BBB-120)

- Each row's property field becomes the asset field with two groups, Properties and Vehicles (Q11), shown when either module is on. Choosing a vehicle switches the row to the vehicle categories, as a property does.
- The tools for selected rows offer vehicles in the same field. "Zastosuj do podobnych" / "Apply to similar rows" copies the vehicle and its category.
- Import rules never assign a vehicle. Rust already refuses a rule with an asset that is not a property (`unknown_asset`), and a rule with a vehicle category has no vehicle (`vehicle_required`). After choosing a vehicle row, the prompt offers "Zastosuj do podobnych" only. The checkbox "Zapamiętaj jako regułę" / "Save as a rule" is hidden, with no note in its place.
- The fuel fields are not set in the review. They are added later by editing the transaction.
- The CSV import in Settings and the Excel import stay without vehicles.

## 3. Formulas

A "vehicle line" is an expense line with `asset_id` = the vehicle. The sources are split:

- Odometer readings and litres come from `transaction_lines` joined to `transactions`, so every line counts, also a fully refunded one or a line of 0.
- Money comes from `line_values`: the line's `base_amount`, net of refunds (BBB-101) and in the base currency at the stored rate. `line_values` leaves out a fully refunded line and, since 0013, a line of 0.
- So a fully refunded fill keeps its odometer as a reading and still counts its litres in its consumption segment, because the fuel was put in and only the money came back. It is not a fill for price per litre.

### Readings and order

- An odometer reading is any vehicle line with `odometer_km` (0 included), plus `done_odometer_km` of a done reminder.
- Fills and readings are ordered by date, then odometer, then line id.
- A reading lower than an earlier one of the same vehicle is allowed (readings of other vehicles are never compared), for example after a typo is fixed later. It is listed as "Odczyt niższy niż poprzedni" / "Lower than the previous reading". Segments that use it are skipped.

### Consumption (l/100 km)

- A segment runs from one full-tank fill with an odometer reading (start) to the next full-tank fill with an odometer reading (end).
- Litres of a segment = `fuel_litres` of every fuel line after the start, up to and including the end, partial fills included. The start fill's litres are not counted.
- km of a segment = odometer(end) - odometer(start).
- Segment consumption = litres / km x 100.
- A full-tank fill without an odometer reading cannot close a segment. Its litres go into the segment that ends at the next full-tank fill with a reading.
- A segment is skipped, and the reason listed, when:
  - any fuel line in it has no litres;
  - km <= 0.
- The first full-tank fill with a reading only starts the first segment. Fills before it are not counted.
- Average for a period = sum of litres / sum of km x 100 over the segments whose end fill is in the period. It is weighted by km, not an average of the segment values.
- With no valid segment, the page says what is missing:
  - "Potrzebne są dwa tankowania do pełna z przebiegiem." / "Two full-tank fills with odometer readings are needed."

### Price per litre

- Per fill: `base_amount / fuel_litres`, for lines with litres > 0 that are in `line_values`. A fully refunded fill is not a fill here. Shown in the base currency per litre, 2 decimals.
- Average for a month or period = sum of `base_amount` / sum of litres over those fills. A fill of 10 litres counts less than one of 50.
- The chart shows the monthly averages.

### Cost per km

- Costs: every vehicle line of class `operating` in the period, all categories (fuel, insurance, service, tyres, parking, tolls, leasing instalments, other).
  - Capital lines (class `capital`, such as buying the car) are left out and listed separately.
  - Income lines with the vehicle (for example selling old tyres) are not subtracted. The page shows them on their own line.
- Period: the 12 months ending with the selected month by default. The comparison uses its chosen period.
- km: (the last reading on or before the period end) - (the last reading on or before the period start). If there is no reading before the start, the first reading in the period is used.
  - This replaces "max - min reading in the period" in data-model.md. The old rule counts all costs of the period but only the km between its first and last reading, which inflates the cost per km.
- Cost per km = costs / km. It is not shown when km <= 0 or there are fewer than two readings.

### Monthly average cost

- Average monthly cost = operating costs of the period / the number of months it is averaged over, rounded to minor units. The same rule applies on the vehicle page and in the comparison.
- The months are counted from the later of the period start and the vehicle's start month, up to the period end, and are always at least 1.
- The start month is the month of the purchase date when the vehicle has one, otherwise the month of the vehicle's first line.
- Example: a car bought in April, with a period from January to June, is averaged over 3 months (April to June), not 6. The count is returned with the average (`avg_months`), so the page can say "średnio z 3 mies." / "average of 3 months".

### Reminders

- Latest odometer of a vehicle = the highest reading on or before today.
- Status of a reminder that is not done:
  - **overdue** when `due_date < today`, or the latest odometer >= `due_odometer_km`;
  - **upcoming** when `due_date <= today + 30 days`, or the latest odometer >= `due_odometer_km - 1000`;
  - **scheduled** otherwise.
- With both triggers, whichever comes first decides, so the worse status wins.
- A done reminder has no status and is listed under "Zrobione" / "Done".
- **Mark as done** (date, default today and not in the future; odometer, default the latest reading):
  - sets `done_at` and `done_odometer_km`;
  - if the reminder repeats, inserts the next one with the same kind, title, repeats and notes, and `previous_id` = this one:
    - next `due_date` = done date + `repeat_months`, with the day clamped to the month's last day. For kind `insurance`: previous `due_date` + `repeat_months`, because a policy period does not move when it is renewed early or late;
    - next `due_odometer_km` = done odometer + `repeat_km`. Without a done odometer: previous `due_odometer_km` + `repeat_km`.
  - All in one database transaction.
- **Undo of done** (toast "Cofnij" / "Undo"): clears `done_at` and `done_odometer_km`, and deletes the next reminder if it was not edited since. If it was edited, Undo is refused with `reminder_changed`.

## 4. Leasing (needs the Loans module)

Leasing stays out of this phase. It belongs to BBB-050 in phase 7 (v0.4.0).

- ADR-0015: "Loans are part of the 'Loans and leasing' module in Settings, off by default (ADR-0014)."
- ADR-0014, module table: "Loans and leasing | `loan` accounts in both directions, leasing contracts".
- ADR-0016 lists "Leasing contract, if there is one (ADR-0015)" on the vehicle page. features.md (Vehicle page) shows it only "when the Loans and leasing module is on".

What phase 7 adds to the vehicle page:
- the contract card: instalment, instalments paid of total, buyout, remaining obligation;
- the recurring "Leasing" expense.

In this phase:
- Leasing instalments entered as ordinary vehicle expenses already count in the cost per km and the comparison.
- `net_worth` keeps subtracting existing contracts, as today.

## 5. Default decisions

1. ~~Vehicle lines keep `general` categories.~~ Replaced by the owner's answer to Q1: vehicle lines use their own `vehicle` categories, with the `fuel` flag on one of them (section 2a, ADR-0026).
2. One fuel category. Reason: consumption needs one kind of fuel, and two fuels per car is an open question (Q2).
3. ~~The fuel category is created or marked when the module is first turned on.~~ Replaced: the vehicle categories are seeded in every profile and hidden while the module is off, like the property categories (section 2a).
4. ~~No other vehicle categories are seeded.~~ Replaced: six defaults are seeded (Q1).
5. One asset field with Properties and Vehicles groups. Reason: a line has one `asset_id`, so two fields could conflict.
6. The odometer is allowed on any vehicle expense line, but litres and full tank only on the fuel category. Reason: ADR-0016 and data-model, and a service record has a mileage too.
7. Full tank needs litres. Reason: a full fill without litres would break the segment.
8. No fuel fields on a line with an amount <= 0. Reason: a negative fuel line is a correction (BBB-113), not a fill.
9. Fuel fields are not kept in recurring templates. Reason: each fill is different.
10. Lower odometer readings are allowed and marked, not refused. Reason: data entry mistakes get fixed later, and a refusal would block the save.
11. Cost per km uses operating lines only, and km from readings around the period. Reason: purchases are not running costs (ADR-0016), and the costs and km must cover the same span.
12. Consumption is averaged by km, not over segments. Reason: short segments would weigh too much.
13. Thresholds are 30 days and 1 000 km. Reason: data-model.md.
14. Insurance repeats from its due date, other kinds from the done date. Reason: policy periods are fixed, services are counted from when they were done.
15. Done reminders are kept, with a link to the next one. Reason: history, and Undo.
16. Vehicles have no value in net worth in this phase, and no valuation screen. Reason: ADR-0016 says vehicles are not an investment.
17. Import rules do not assign vehicles. The bank import review lets the user choose a vehicle by hand (Q8, section 2d).
18. A vehicle is archived, not sold, and disappears from new choices. Reason: the sale flow (BBB-074) is built for properties.
19. ~~No sidebar badge for reminders.~~ Replaced: a badge, cleared by opening the module, and a collapsible list on top (Q5, section 2b).
20. ~~The asset filter stays properties-only.~~ Replaced: the filters offer vehicles (Q12, section 2c).
21. With the module off, lines keep their `asset_id`. Editing such a line keeps the vehicle and the fuel fields unchanged, as properties do with their module off. Reason: turning a module off never changes data (ADR-0014).
22. In Quick add the three fuel fields share one compact row, shown only with the fuel category and a vehicle chosen. Reason: Quick add never scrolls at 1280x650 and 960x640.

## 6. Planned Rust commands and unit tests

### Commands

Vehicles reuse `list_assets`, `create_asset` and `update_asset` (kind and role `vehicle`) and the existing archive rule.

| Command | Purpose |
|---|---|
| `save_transaction` (changed) | validates and writes the fuel fields |
| `set_fuel_category(category_id)` | marks the fuel category (general, expense, active) |
| `vehicle_detail(asset_id, month)` | category x month matrix, yearly totals, capital lines, income lines, cost per km, km |
| `fuel_log(asset_id, from, to)` | fills with price per litre, segments, skipped segments with reasons, average consumption, monthly price averages |
| `list_vehicle_reminders(asset_id, today)` | reminders with status and latest odometer |
| `save_vehicle_reminder(id, input)` | add or edit |
| `delete_vehicle_reminder(id)` | delete with an undo token |
| `complete_vehicle_reminder(id, date, odometer_km, today)` | mark as done and create the next one |
| `undo_vehicle_reminder_done(id)` | undo of done |
| `reminder_alerts(today)` | upcoming and overdue reminders of active vehicles, for the dashboard |
| `vehicle_comparison(from_month, to_month)` | per vehicle: average monthly cost, cost per km, consumption, km |
| `mark_vehicle_reminders_seen(today)` | BBB-118: stores the seen status when the module opens |
| `list_transactions`, `search_transactions`, `year_summary`, `category_months` (changed) | BBB-119: `asset_id` -1 for all vehicles, a vehicle id for one vehicle |
| `export_analysis(from, to, path)` | BBB-115: writes the analytical `.xlsx` |

### Fuel field errors

- `fuel_needs_vehicle`: fuel fields on a line without a vehicle, or on an income or transfer.
- `fuel_needs_fuel_category`: litres or full tank on a category that is not the fuel category.
- `fuel_litres_invalid`: litres not > 0, above 500, or with more than 2 decimals.
- `odometer_invalid`: not between 0 and 2 000 000.
- `full_tank_needs_litres`: full tank without litres.
- `fuel_amount_positive`: litres on a line with an amount <= 0.

### Unit tests

**Vehicle role**
- A vehicle is created only with kind and role `vehicle`.
- Property commands (`property_month`, `property_detail`, bill schedules, `dispose_property`) still refuse or skip it.
- `ensure_category_scopes` refuses a property category on a vehicle line.

**Fuel fields**
- Every error above, and the order in which they are checked.
- Values are kept on edit and stay unchanged when the request leaves them out of an edited line.
- They are dropped from recurring templates.
- With the module off, editing a vehicle line keeps its `asset_id` and its fuel fields unchanged.
- The fuel default is applied only with exactly one active vehicle. This is tested in the UI logic test, and the Rust side checks nothing.
- `set_fuel_category` keeps one fuel category, and the unique index holds.

**Consumption, price per litre, cost per km**
- Invented log for car "Car A":
  - full tank at 10 000 km;
  - partial fill of 20 l;
  - full tank of 30 l at 10 800 km;
  - expected: 50 / 800 x 100 = 6,25 l/100 km.
- A full tank without a reading extends the segment.
- A fill without litres skips its segment.
- A lower reading skips the segments around it and is listed.
- The first fill only starts a segment.
- The weighted average over two segments.
- Price per litre is weighted by litres and is net of a refund.
- A fully refunded fill: its odometer is still a reading, its litres still count in the segment, and it is not a fill for price per litre.
- An odometer of 0 is accepted. A lower reading is marked only against earlier readings of the same vehicle, never another vehicle's.
- Cost per km:
  - covers all operating categories;
  - leaves out capital lines;
  - takes km from the reading before the period;
  - uses the first reading in the period when there is none before;
  - is empty with fewer than two readings.

**Reminders**
- Validation: one trigger at least, repeats need their trigger, the asset is a vehicle.
- Status by date: overdue, upcoming at exactly 30 days, and scheduled at 31.
- Status by mileage: overdue, upcoming at exactly 1 000 km, and scheduled.
- With both triggers, the worse status wins.
- A reminder done reading counts as the latest odometer.
- Mark as done:
  - date repeat from the done date, and from the due date for insurance;
  - the day is clamped on 31 January + 1 month;
  - km repeat from the done odometer, or from the due km without one;
  - no next reminder without repeats.
- Undo of done: restores and deletes the next one; refused after an edit.
- `reminder_alerts` leaves out archived vehicles and done reminders.
- Migration 0014: rows are copied, broken repeats are cleared, the CHECKs refuse bad rows, and the fuel index allows one category.

**Comparison**
- Two vehicles with invented data give separate figures, and a vehicle without readings has no cost per km.
- Archived vehicles are left out.
- The period limits apply to costs and segments the same way as on the vehicle page.

## 7. Notes for the UI step

1. When the category or the vehicle of a line changes, the form sends null for all three fuel fields, with the module on or off. Otherwise the edit fails with `fuel_needs_fuel_category`.
2. Cost per km comes in minor units per km. Show it with 2 decimals in the base currency's major unit (0,78 zł), using the same minor-unit rule for other base currencies.
3. "Mark as done" dialog (owner, 2026-12-06): no hint text at all. "domyślnie dzisiaj" and "ostatni przebieg ..." are removed. The fields keep their defaults (today, the latest reading).
4. Odometer and litres stay optional everywhere.
5. The owner approved all phase 6 mockups on 2026-12-06, so the whole UI can be built.
6. Fewer texts (owner's standing rule, 2026-12-06): no hint or explanation lines in the UI unless they are really needed. The import review has no note after a vehicle choice, and the export dialog has no hint or note.

## 8. Owner answers (2026-12-06, through the tester)

1. Vehicles get their own expense categories, as properties do, with the six defaults (section 2a, ADR-0026).
2. No dual fuel or electric car for now. The model stays.
3. Yes: insurance repeats from its due date, the others from the done date.
4. Yes: 30 days or 1 000 km for every kind.
5. As in the bills module: a badge and a collapsible list on top. Corrected by the owner: opening the module marks the alerts as seen and the badge disappears, with no button; the reminders stay in the list until done (section 2b).
6. The odometer is entered on transactions and on reminder completion, as in the mockups. There is no separate reading entry. A vehicle's starting reading is entered as an odometer on its first transaction.
7. No vehicle value in net worth.
8. Import rules do not assign a vehicle, but the import review lets the owner choose a vehicle and one of its categories by hand (section 2d).
9. Cost per km over the last 12 months, as built: the vehicle page uses the 12 months ending with the selected month, and the comparison defaults to the last 12 months.
10. Income linked to a vehicle stays on its own line and does not lower the costs.
11. Yes: one asset field with two groups, Properties and Vehicles.
12. Yes: the filters on the Dashboard and in Transactions offer vehicles (section 2c).

## 9. BBB-115 analytical Excel export (owner answers 2026-12-06)

- **Where:** the "Panel" / "Dashboard" page head gets the button "Eksport do Excela" / "Export to Excel". Settings keeps only the CSV export.
- **Dialog** "Eksport do Excela" / "Export to Excel" (BBB-121):
  - "Od" / "From" and "Do" / "To" date fields, by default the date range of the dashboard filter, or the period the dashboard shows when no date range is set;
  - no other filters, and no hint or note text: the dialog has only the two dates and the buttons "Anuluj" / "Cancel" and "Eksportuj" / "Export".
  - "Eksportuj" / "Export" opens the save dialog with the name `<profile name> <from> <to>.xlsx` (e.g. `Mój budżet 2026-01-01 2026-12-31.xlsx`); characters Windows forbids in file names (`<>:"/\|?*` and control characters) become `_`, and trailing dots and spaces are removed. A toast confirms the save.
  - Errors: `invalid_period` (to before from), and the write error in the dialog.
- **Format:** one `.xlsx` file, written with the existing `zip` crate and plain SpreadsheetML. No new dependency. Numbers are numbers and dates are dates, with no formulas, pivots or charts. Sheet names and headers are in the profile language. Amounts are in the base currency, net of refunds, unless a column says otherwise.
- **Sheet 1 "Podsumowanie" / "Summary"**, blocks one under another, each with a bold title row:
  1. A title row with the profile name, then the period and the base currency.
  2. Totals of the period: income, expenses (operating), capital outlays, result, average savings rate, net worth at the start and at the end, and the net worth change.
  3. Months: one row per month of the period with income, expenses, capital outlays, result, savings rate and net worth at the month end. A month cut by the period counts only its days in the period.
  4. Expenses by category, as on the dashboard (the property and vehicle categories as one item each): category, amount, share of expenses.
  5. Expenses: category x month, all expense categories, with row and column totals.
  6. Income: category x month, with totals.
  7. Properties (module on and at least one property): one row per property with income, operating costs, result and capital outlays in the period.
  8. Vehicles (module on and at least one vehicle): one row per vehicle with costs, average monthly cost, km, cost per km, litres and consumption, by the vehicle rules over the chosen dates.
- **Sheet 2 "Transakcje" / "Transactions":** one row per line, sorted by date and transaction. Columns:
  - date, kind, description;
  - account, account currency, amount in the account currency, rate, base amount, refunded amount, net base amount;
  - category, class (operating or capital), list (general, property, vehicle);
  - property or vehicle;
  - litres, odometer, full tank (vehicle lines);
  - target account (transfers).
- A frozen header row and an autofilter on Sheet 2.
- No tags column.
- The figures equal the dashboard's for the same dates without filters. A Rust test checks this on invented data.

## 10. Owner feedback, round 1 (2026-12-12)

- **Odometer in the vehicle dialog (BBB-043, BBB-045):** an optional "Przebieg" / "Odometer" field (km) in add and edit, prefilled with the latest known reading. A new or changed value is a reading dated today in `vehicle_readings` (migration 0016, one row per vehicle and day, a same-day change updates it); an empty or unchanged value saves nothing. A separate table, not columns on the asset, so a later edit never overwrites an earlier reading or changes past cost per km. These readings join the line and done-reminder readings everywhere (cost per km, the latest odometer, reminder statuses and the done-dialog default, the lower-reading mark, the export's vehicle block). A lower value is saved and marked, as for lines. Validation `odometer_invalid` (0-2 000 000). The vehicle page gets a mileage chart next to the fuel charts: the odometer readings of the period over time (points and a line), shown when the period has readings. Km per month was not chosen: it would need interpolation between sparse readings.
- **Period choice (BBB-045, BBB-047, owner decision 2026-12-12):** on the vehicle page and in the comparison the period is one dropdown (native select, aria-label "Okres" / "Period", no hint): "Ostatnie 12 mies." first and by default, then every year from the year of the vehicle's first transaction (its first line on that vehicle) down to the selected year, newest first. The comparison uses the earliest first transaction among the active vehicles. A vehicle without transactions gets only "Ostatnie 12 mies." and the selected year. Purchase date, `created_at`, readings and done dates do not set the start. Rust returns the start as `start_date` (the date of the first line, NULL without lines) with the detail and each comparison row. When the chosen period disappears, the choice goes back to the 12 months. This replaces the first rule of the same day (the previous year only from the start year, with purchase date and other traces). `assets.created_at` (migration 0016, already applied in the retest, so not changed) stays and is still set on create, but no longer used.
- **Excel export folder (BBB-115, BBB-121):** the save dialog opens in the user's Downloads folder (Tauri `download_dir`), with the profile's export folder as the fallback when Downloads is unavailable. The Settings CSV export is unchanged.
