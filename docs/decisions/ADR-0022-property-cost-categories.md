# ADR-0022: Property cost categories

- **Date:** 2026-11-29
- **Status:** Accepted (owner answers 2026-11-29, migration simplified by the tester); Implemented 2026-11-29 (BBB-086, see `docs/log.md`)
- **Backlog:** BBB-086 (related: BBB-037, BBB-039..042, BBB-074, BBB-081, BBB-085)

## Context

The owner's manual test (2026-11-29) asked for a separate, editable list of property cost categories (rent/service charge, heating, electricity, gas, water, internet, equipment, repairs, insurance, tax), used by bill schedules and offered in Quick add when a property is chosen. Owner answers: these costs still count as expenses (expenses, result, savings rate, KPI); the budget shows them as one "Nieruchomości" / "Properties" line; old settings need no backward compatibility, but existing data must carry over or fail with a visible message, never silently.

Today `categories` is one list (`kind`, `expense_class`, unused `parent_id`). Everything (line_values, budget, merge, undo, bills, `.bbb` export/import, reports) references categories by id (ADR-0008, ADR-0011).

## Decision

### 1. Data model: a scope column, not a new table

- Migration 0008 adds `categories.scope TEXT NOT NULL DEFAULT 'general' CHECK (scope IN ('general', 'property', 'property_group'))`.
  - `property`: a property cost category; always `kind = 'expense'`, with its own `expense_class`.
  - `property_group`: exactly one row per profile, the budget line "Nieruchomości" / "Properties" (holds its plan, see 4). It is never offered on a line (Rust refuses it with `invalid_category`).
- `line_values` is recreated (DROP/CREATE VIEW in 0008) with one extra column `category_scope`. Income, expense, result, savings rate and the KPI bar sum by kind and class as before, so property costs keep counting as expenses with no query change.
- Because property categories are ordinary `categories` rows, ids, line references, plans, recurring templates, import rules, bill schedules, undo (rows are copied whole), backups and `.bbb` export/import keep working. `parent_id` stays unused.
- Alternatives: a separate `property_categories` table (needs a second foreign key on `transaction_lines`, `bill_schedules`, `budgets`, `import_rules` and templates, and a change to every report; rejected); a parent "Properties" category with children via `parent_id` (works, but makes "is this a property category" a join and mixes it with future subcategories; rejected for the explicit column).

### 2. Which list a line shows

- An **expense line with a property** (asset of kind `real_estate`/`other`, role `rental`/`own_use`) uses only active `property` categories; an **expense line without a property** uses only `general` ones. Income lines always use the general income list (rent received stays general income). Vehicle lines use the general list (superseded by ADR-0026: vehicle lines use the vehicle list). Each split line follows its own property select.
- Choosing a property after a general category (or clearing the property after a property category) clears the category and focuses it; the dialog never guesses by name. The description suggestion fills property and category together, so they always match.
- Rust enforces the pairing on every write (`save_transaction`, recurring templates, import rules, CSV import): `property_category_required` (expense line with a property but a non-property category) and `property_required` (property category without a property). Generated recurring occurrences are not re-validated (same as BBB-037).
- Editing an old transaction: after migration every stored line already matches, so it loads unchanged; an archived category stays shown, as today. With the Properties module off no property categories are offered for new lines; an edited line keeps its property and category.

### 3. Capital class

The class stays on the category (`expense_class`, ADR-0007/0014), editable in the property list. BBB-037 is unchanged: "increases property value" needs an expense, a `capital` category (now always a property category) and a `rental` property. Defaults: Equipment and Repairs `capital`, the rest `operating` (owner answer 3).

### 4. Budget and reports

- The budget shows one row "Nieruchomości" / "Properties" (the `property_group` row): actual = sum of `line_values` with `category_scope = 'property'` (operating and capital), previous month and average the same way; plan per line, stored in `budgets` on the group row's id, so copy, set from averages and "left to allocate" work unchanged. Property categories have no plans and no budget rows.
- Dashboard "expenses by category" and the category x month heat map collapse property categories into one "Properties" item; with the property filter on (BBB-038) they show the property categories individually. Property month and detail pages, bills and trends already show per-category detail. The Month view shows the real category name per line.

### 5. Bill schedules

Bill schedules accept only active `property` categories of class `operating` (`bill_category_invalid` otherwise); the dialog lists only them. The rule "a category used by a bill schedule counts as used" (cannot be deleted, only archived or merged) applies unchanged, now only to property categories. Merge is allowed only within the same scope (`merge_scope_mismatch`); the existing `merge_bill_conflict` check stays.

### 6. Migration 0008

Numbered 0008 because migration 0006 went to the bill payment overrides of TST-029 and 0007 to the property types of BBB-085 (both 2026-11-29).

No released version has properties or bill schedules in use and there are no production installs (tester, 2026-11-29), so the migration is kept minimal:

1. A pre-migration copy `backup-<timestamp>-before-0008.db` is written to the profile's backup folder when the database has transactions.
2. Add `scope`, recreate `line_values`, insert the group row and the default list in the profile's `locale`: Czynsz / Rent and service charge, Ogrzewanie / Heating, Prąd / Electricity, Gaz / Gas, Woda / Water, Internet / Internet, Wyposażenie / Equipment (`capital`), Remonty / Repairs (`capital`), Ubezpieczenie / Insurance, Podatek od nieruchomości / Property tax. Existing general categories (including "Mieszkanie" / "Rachunki") are not touched.
3. Dev-build data only: an expense line, recurring template line or import rule with a property asset, and every bill schedule, moves to the default property category with the same name (case- and diacritics-insensitive), else to a new property category with the old name and class. Only `category_id` changes, so expense totals stay identical. Income and vehicle lines are not touched. There is no conversion in place, no plan summing and no report dialog.
4. Anything this cannot place aborts the migration (all or nothing, same database transaction): the profile does not open and an error stays on screen naming the problem and the backup; nothing is changed. Never silent. Old `.bbb` files go through the same path on import.

New profiles: `seed_categories` also seeds the group row and the default property list; the general defaults stay, since users without the Properties module need them.

### 7. Editing UI

One editor component in two places: Settings, finance part (BBB-081), tab "Kategorie nieruchomości" / "Property categories" next to the expense and income tabs, and the Properties module page, button "Kategorie kosztów" / "Cost categories" next to property types (BBB-085). Same actions as general categories: add, rename, reorder, class, archive, delete unused, merge within the list. Both appear only with the Properties module on. The group row is renamable only (no class, archive or delete).

## Consequences

- No new table and no table rebuild; every id-based feature keeps working. The cost is a scope check in category pickers (Quick add, splits, recurring, CSV preview, import rules, bill dialog) and in Rust validation.
- Two lists can hold the same name (e.g. "Prąd" general and property). The budget and dashboard collapse property ones, so this is rarely visible.
- The same pattern can later serve vehicles (`scope = 'vehicle'`), not now.
- Risks: missing a category picker that should switch lists; dev-build data in the migration (mitigated by the backup and the all-or-nothing step).

Tests: Rust unit tests for the migration (seeds in both locales, moving dev-build lines, templates, rules and schedules by name or to a new category, unchanged monthly totals, abort) and validation. Key E2E flows: (1) Quick add expense with a property shows only property categories, saves, and appears in the budget "Properties" line and the KPI expenses; (2) the bill dialog offers only property categories and a payment marks the bill paid; (3) a fresh profile has the group row and the 10 defaults next to the unchanged general list; (4) a capital property category on a rental property shows "increases property value".

## Owner answers (2026-11-29)

All as recommended:

1. Budget: one plan for the whole "Properties" row.
2. Dashboard: one "Properties" item in expenses by category and the heat map; each property category only with the property filter on.
3. Equipment and Repairs are capital outlays by default.
4. Rent received stays general income; the separate list is for costs only.
5. Own-use property bills also go through property categories and the "Properties" line. The general defaults "Mieszkanie" / "Rachunki" stay in new profiles (users without the module need them).
6. Choosing or clearing a property after a category clears the category.
