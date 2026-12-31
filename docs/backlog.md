# Backlog and development plan

- **Last change:** 2026-12-12
- **Keys:** `BBB-NNN` = feature or task (Bad Boy Budget), `TST-NNN` = bug found in testing. Numbers are never reused.
- **Sizes:** S = up to half a day, M = 1-2 days, L = 3+ days (rough, for ordering only).
- **Statuses:** To do, In progress, In test (built, waiting for the owner's manual test), Done.

## Workflow

- Every commit references a key, in Conventional Commits form with the key as scope:
  - `feat(BBB-030): add assets management`
  - `fix(TST-003): keep month when closing quick add`
  - `docs(BBB-058): add bank csv formats analysis`
  - Work without a ticket (rare): `chore: ...`, `docs: ...`.
- Each new phase is built on its own branch, not on `main` (phase 9: `feature/imports`). After the owner accepts it, the branch is squash-merged into `main`. The merge and every push need the owner's explicit approval.
- Work is done by subagents coordinated by the developer session ("mother process"): one developer subagent per ticket or bug, and a separate test-writer subagent that writes the end-to-end tests for that ticket from the documentation first and the code second. Roles and lifecycle: [process/agents.md](process/agents.md).
- The mother process commits per ticket (owner's standing permission); pushing needs the owner's explicit approval.
- After editing this file run `python -I scripts/backlog_board.py` to refresh `docs/backlog.html`.
- A phase ends with a version bump, an entry in `docs/version-history.txt` (Polish) and a manual test by the owner. Bugs found get `TST` keys in the Bugs section below.
- New ideas go to the Ideas section first; they get a `BBB` key when planned into a phase.

## Roadmap

| Phase | Version | Goal | Status |
|---|---|---|---|
| 0 | - | Analysis and design | Done |
| 1 | 0.0.1 | Foundation | Done |
| 2 | 0.0.2 | Everyday use | Done |
| 3 | 0.0.3 | Stabilisation and distribution | Done |
| 4 | 0.1.0 | Assets and properties | Done |
| 5 | 0.1.0 | Bills control | Done |
| 9 | 0.2.0 | Imports (bank CSV, old Excel) | Done |
| 11 | 0.2.2 | Fixes: negative amounts, typed filter dates, in-app updates | Done |
| 6 | 0.3.0 | Vehicles | Done |
| 7 | 0.4.0 | Loans, investments and net worth | Done |
| 12 | 0.5.0 | Trips | In progress |
| 13 | 0.6.0 | Shared profile synced through Google Drive | To do |
| 14 | 0.7.0 | Mobile app that syncs with the desktop app | To do |
| 8 | 0.8.0 | Goals | To do |
| 10 | 1.0.0 | Release | To do |

The rows are in the order of work. Owner decision 2026-11-30: imports (phase 9) come right after the current round (phases 4 and 5), because the bank import analysis is ready. The phases keep their numbers, because older documents refer to them; only the order and the planned versions changed. After that, vehicles come before the nice-to-haves.

## Phase 0: Analysis and design (Done)

| Key | Title | Size | Status |
|---|---|---|---|
| BBB-001 | Analyse Excel template v3 (logic, formulas, bugs) | M | Done |
| BBB-002 | Choose the stack: Tauri 2 + Svelte + SQLite (ADR-0001) | S | Done |
| BBB-003 | Data model and decisions ADR-0002 to ADR-0018 | L | Done |
| BBB-004 | Mockups and visual direction A "Sage" | L | Done |
| BBB-005 | App name "Bad Boy Budget" and Odi logo | S | Done |

## Phase 1: Foundation, v0.0.1 (Done)

| Key | Title | Size | Status |
|---|---|---|---|
| BBB-006 | Project scaffold, app icons, installers build | S | Done |
| BBB-007 | Database schema, migrations, calculation views, unit tests | L | Done |
| BBB-008 | Polish/English UI and welcome screen with language choice | M | Done |
| BBB-009 | App shell: sidebar, KPI bar, light/dark/system theme | M | Done |
| BBB-010 | Accounts and manual exchange rates | M | Done |
| BBB-011 | Categories: rename, class, archive, delete, merge | M | Done |
| BBB-012 | Transactions and quick-add dialog | L | Done |
| BBB-013 | Month view | M | Done |
| BBB-014 | Budget planning | M | Done |
| BBB-015 | Analytics dashboard | M | Done |

## Phase 2: Everyday use, v0.0.2 (Done)

Committed in `a8030b8`; waiting for the owner's manual test.

| Key | Title | Size | Status |
|---|---|---|---|
| BBB-016 | Recurring transactions (auto or confirmed, list in Settings) | L | Done |
| BBB-017 | Split lines in the quick-add dialog | M | Done |
| BBB-018 | NBP exchange rates (button and automatic on start) | S | Done |
| BBB-019 | Daily backups, manual backup, restore | M | Done |
| BBB-020 | CSV export of transactions | S | Done |
| BBB-022 | Version under the logo and Polish version history | S | Done |

## Phase 3: Stabilisation and distribution, v0.0.3 (Done)

| Key | Title | Size | Done when | Status |
|---|---|---|---|---|
| BBB-023 | First push and tagged release | S | release notes and owner checklist ready (docs/release/v0.0.3.md); the owner pushes and tags `v0.0.3`, CI builds the Windows installers (macOS check moved to BBB-021, phase 10) | Done |
| BBB-024 | Onboarding wizard | M | After the language: base currency, first accounts with opening balances, review of default categories; the app can be used without visiting Accounts first | Done |
| BBB-025 | Search across all months | S | Search in the Month view can switch to "all months" and shows the month of each result | Done |
| BBB-026 | Undo after delete | S | Deleting a transaction, account or category shows a toast with "Undo" for a few seconds | Done |
| BBB-027 | Polish installer | S | The Windows installer and uninstaller speak Polish (English selectable) | Done |
| BBB-028 | Account safeguards | S | Archiving an account with a non-zero balance warns; an account without transactions can be deleted | Done |
| BBB-029 | Backup folder choice | S | Settings lets the owner pick the backup folder (e.g. OneDrive) | Done |
| BBB-030 | Fixes from the v0.0.2 manual test | - | All TST items found in v0.0.2 are fixed or moved | Done |
| BBB-068 | Profiles | L | At start a Netflix-style picker shows profile tiles (avatar + name) and "Add profile"; each profile is a separate SQLite file (app data dir `profiles/<id>/budget.db`, registry `profiles.json` with id, name, avatar, created); the existing `budget.db` is migrated into the first profile; switch profile from the sidebar; option "show the picker on start" (default on; off = open the last profile); backups per profile (ADR-0019) | Done |
| BBB-071 | Success toasts | S | Successful actions (backup made, backup restored, CSV exported, NBP rates fetched, settings saved) show a visible toast for a few seconds, not only a small text line; errors stay visible until closed; one shared toast component, later reused by BBB-026 (undo) | Done |
| BBB-069 | Profile export, import and delete | M | Export a profile to a single file (`.bbb`, a SQLite copy); import such a file as a new profile (name editable); delete a profile only after a confirmation dialog in which the user types the profile name; deletion removes the profile file (a last backup is kept in the backups folder) | Done |
| BBB-072 | README split: installation and project | S | `README.md` starts with installation instructions in Polish and English, separate for Windows (download the setup from GitHub Releases, SmartScreen "More info > Run anyway" for the unsigned app, upgrade keeps the data) and macOS (`.dmg`, Gatekeeper "Open anyway"), plus where the data and backups live and how to uninstall; the technical part (stack, development commands, releases, project layout) moves to `docs/development.md`, linked from the README | Done |

## Phase 4: Assets and properties, v0.1.0 (Done)

| Key | Title | Size | Done when | Status |
|---|---|---|---|---|
| BBB-065 | In-app help | M | Opened only on demand from a question-mark icon next to Settings in the sidebar (never pops up by itself). Two tabs in Polish and English: "What's new" with the changes of the current version (from the version history, latest first) and a short tour of a few steps with screenshots or mockups showing what the app can do (quick add, month view, budget, dashboard, accounts, settings and backups); steps can be browsed forwards and back and closed at any time. A small dot on the icon after an update until "What's new" is opened | Done |
| BBB-073 | Profile photo | S | Besides the Odi avatars and initials, a profile can use the user's own picture (choose an image file, crop to a circle, stored inside the profile so export/import keeps it); shown in the picker and the sidebar | Done |
| BBB-031 | Mockups: Properties, Asset detail, Bills control | M | Screens drawn on the design canvas in "Sage" and accepted | Done |
| BBB-032 | Assets management | M | With the Properties module on: add/edit/archive properties with kind, role (own use / rental), purchase date and price, notes | Done |
| BBB-033 | Asset valuations | S | Valuation history per asset; latest value counts into net worth | Done |
| BBB-034 | Asset field on transactions | M | Quick add and split lines get an optional "Property" field, visible only when the module is on and at least one asset exists; suggested from the last transaction with the same description | Done |
| BBB-035 | Properties view | M | List of properties with this month's costs, income and result; own-use homes show monthly cost of living | Done |
| BBB-036 | Asset detail page | L | Per property: category x month matrix, monthly P&L (rental), capex shown separately, yield (rental), cost comparison between properties | Done |
| BBB-037 | Capitalised capex | S | A capital expense on a rental property can be marked "increases value" and is added to its valuation | Done |
| BBB-038 | Filter by asset | S | Month view and dashboard can be filtered to one property | Done |
| BBB-074 | Sell or hand over a property instead of archiving | M | Owner decision 2026-11-29: "Archive" on a property is replaced by two actions. "Sell" asks for the date, the price and the account; the money goes to that account and the property leaves net worth from the sale date. "Hand over" (e.g. a gift) asks only for the date; no money moves and the property leaves net worth from that date. Sold and handed-over properties keep their history (detail page, past months, transactions) and are listed in their own group with the date. Existing archived properties are migrated or shown as handed over | Done |
| BBB-075 | README: unblocking the Windows installer | S | The Windows part of the README (PL and EN) describes what worked on the client's laptop: in Edge the hidden "Keep anyway" option (under the "..." menu of the download), then file Properties > "Unblock" before running the setup, which then starts without a SmartScreen warning | Done |
| BBB-076 | Category merge behind an icon | S | Owner manual test 2026-11-29. In Settings > Categories each row shows a merge icon instead of the always-visible "Merge into" dropdown; the icon has the tooltip "Scal z" / "Merge into" and opens the target picker; the merge still asks for confirmation | Done |
| BBB-077 | Edit recurring rules in a dialog; end date when adding | M | Owner manual test 2026-11-29. The recurring list in Settings no longer has an inline end-date field (it read as the next date). Clicking a rule opens a dialog like Quick add, used to edit the rule: amount, description, category, account, property, frequency, automatic / confirm, and an end date with a clear label. Quick add's "Repeat" section also gets an optional end date | Done |
| BBB-078 | Remove the backup folder choice | S | Owner manual test 2026-11-29: the custom folder (BBB-029) is not wanted. "Change folder...", "Use the default folder", the copy of existing backups and the fallback warning are removed; backups always go to Documents > Bad Boy Budget > backups > profile. A profile that had a custom folder keeps working: the setting is ignored or dropped, and the user is told once where backups now go (no silent failure). Backward compatibility of the setting is not needed (owner: no production installs yet) | Done |
| BBB-079 | CSV export: comma separator and dot decimals | S | Owner decision 2026-11-29: the export uses `,` as the field separator and `.` as the decimal separator (`1234.56`), UTF-8; fields with commas or quotes are quoted. The owner accepts that a double click in Polish Excel may not split columns. Help/README text updated | Done |
| BBB-080 | Help tour covers Properties and Bills | S | Owner manual test 2026-11-29. The "Guide" tab of Help has steps for the Properties module (list, detail page, valuations, property field) and Bills (schedules, board), shown when the module is on; the step counter follows the number of steps | Done |
| BBB-081 | Settings split into two pages | M | Owner manual test 2026-11-29. Settings are split into an app part (working name "Aplikacja" / "App": language, theme, profile, modules, exchange-rate switch, backups, export and import) and a finance part (working name "Finanse" / "Finances": categories, recurring transactions, later property categories and types). Both reachable from the sidebar or as two tabs; final names proposed by the developer | Done |
| BBB-082 | Currencies outside the NBP list | M | Owner manual test 2026-11-29. The user can add any currency (code and name) that is not in the NBP table; such a currency is marked "no NBP rate, enter it yourself" and its rates are entered manually. Onboarding offers the same currency list as Accounts (today it is shorter) | Done |
| BBB-083 | Property actions: icons on the list, sell and hand over on the detail page | S | Owner manual test 2026-11-29. On the properties list the row actions are icon-only with tooltips (no text). Sell and Hand over are not on the list; they are two buttons at the bottom of the property detail page, in clearly different, stronger colours than other actions | Done |
| BBB-084 | Purchase price as the first valuation | S | Owner manual test 2026-11-29. When a property has a purchase price (and date), its value is filled from it automatically as the first valuation on the purchase date, without "Add valuation"; later valuations work as now. Editing the purchase price or date updates that first valuation | Done |
| BBB-085 | Property types | M | Owner manual test 2026-11-29. "Kind" with the single option "Property" is replaced by a property type: apartment, house, semi-detached house, plot by default ("mieszkanie / dom / bliźniak / działka"), editable (add, rename, remove unused) in Settings (finance part) and in the Properties module. Existing properties get a sensible default | Done |
| BBB-086 | Property cost categories | L | Owner manual test 2026-11-29 and decision of the same day. Property costs use their own category list, editable in the Properties module and in Settings: by default rent/service charge ("czynsz"), heating, electricity, gas, water, internet, equipment, repairs, insurance, tax; the list can mark a category as capital expense (BBB-037). Bill schedules use only this list. In Quick add and split lines, choosing a property switches the category list to the property categories. These costs still count as expenses (expenses, result, savings rate, KPI); the budget shows them as one "Nieruchomości" / "Properties" line. The rule "a category used by a bill cannot be deleted" moves to this list. Design note (ADR) with the data model and the migration of existing property transactions and bill schedules before coding | Done |
| BBB-089 | Slim down the E2E suite | M | Owner decision 2026-11-29. The suite (314 tests, about 60 min) is cut to the important flows and money/data correctness, following the tester's audit (about 85 tests in about 13 files, recorded in docs/log.md): drop per-language and per-feature 960x640 variants, repeated dialog mechanics, restart checks and UI tests of logic covered by Rust unit tests; merge tests with the same setup. Exceptions: keep the whole layout spec (960x640). Remove every test written only for an accepted bug fix (TST); its Rust unit test stays. Add a fast script that compares the keys of pl.json and en.json (no E2E) and run it in npm run check. test-plan.md updated to match; full run green | Done |
| BBB-092 | Links to category editing | S | Owner manual test 2026-11-29 (round 2). Quick add (and the recurring rule dialog) and the bill schedule dialog have a small link or icon next to the category field that opens the matching category editor (general categories in Settings > Finances; property categories in the property categories editor). Nothing typed so far is lost silently (either kept or the user is asked) | Done |
| BBB-093 | Quick add field order: property before category, amount last | S | Owner manual test 2026-11-29 (round 2). In Quick add, the rule dialog and split lines the Property field comes before the category (a property changes the category list, not the other way round). The amount moves to the bottom of the form, after the other fields and before Repeat and the save buttons; in a split the total amount is at the bottom too. Initial focus and Tab order follow the new order; Enter and Ctrl+Enter keep working; the layout still fits 960x640 | Done |
| BBB-094 | Property filter: empty means everything, "All properties" means property costs only | S | Owner manual test 2026-11-29 (round 2). The property filter in the month view and on the dashboard is empty by default (placeholder like "Nieruchomość: dowolna" / "Property: any") and then shows everything. The option "Wszystkie nieruchomości" / "All properties" shows only transactions (and split parts) assigned to any property, without food and other general items; a single property works as now. Dashboard figures follow the same rule (margin instead of savings rate, as for one property) | Done |
| BBB-097 | Delete buttons stand out | S | Owner manual test 2026-11-30 (round 3). Every button that deletes (confirmation dialogs and the Delete button in the edit dialogs) is solid orange with white text and icon in both themes, with a contrast of at least 4.5:1 (the light orange of the dark theme is too light for white text). Icon-only row actions stay as they are, and so does the Delete button on account cards (the owner asked about dialogs only; found in the retest of batch E) | Done |
| BBB-098 | Property filter inside the Filters panel | S | Owner manual test 2026-11-30 (round 3). On Transactions the property filter moves from its own select into the "Filtry" / "Filters" panel, with the same chips and clearing as the other filters ("Clear filters" now clears it too). "Wszystkie nieruchomości" / "All properties" becomes "Tylko nieruchomości" / "Properties only". The meaning of the states does not change (BBB-094). The Bills page keeps its own property select | Done |
| BBB-099 | Filters on the dashboard | L | Owner manual test 2026-11-30 (round 3). and decision of the same day. The dashboard gets the same Filters panel as Transactions (property, expense, property and income categories, accounts, date range within the year) and all its figures, charts and heat maps follow the filters, with split lines counted by the matching part. With any filter on, the net worth card and chart disappear, and the margin replaces the savings rate, as with the property filter today. Categories, accounts and property are shared between the dashboard and Transactions; the date range is separate on each. Sums are calculated in Rust. The KPI bar stays unfiltered | Done |
| BBB-100 | Income heat map on the dashboard | S | Owner manual test 2026-11-30 (round 3). A category x month heat map of income for all income categories, like the one for expenses; it follows the dashboard filters | Done |
| BBB-101 | Refunds | L | Owner manual test 2026-11-30 (round 3). A saved expense opened for editing (never the form for a new one) has a large green "Zwrot" / "Refund" banner button above the description. It opens a separate dialog: refund all or part, to the same account or other accounts (one or more). The refunded part is a cancellation: it is not counted as an expense, and the refund is never income. Design note (ADR-0024) reviewed by the tester before coding; migration with a backup before it and an upgrade test; Rust tests for every place that sums expenses. **Reopened 2026-11-30 (owner, round 4):** one line per refund, and a new layout; see "BBB-101, round 4" below. Where the two differ, the round 4 text wins | Done |
| BBB-104 | Spending map at full width | S | Owner decision 2026-11-30. On the dashboard the spending map takes the full width, like the income map, and the list of expenses by category is a separate full-width card above it. At 1280x650 all 12 months are visible without sideways scrolling. In narrower windows the map can still scroll inside its card, with the name column in view | Done |
## Phase 5: Bills control, v0.1.0 (Done)

| Key | Title | Size | Done when | Status |
|---|---|---|---|---|
| BBB-039 | Bill schedules | M | From a property page: "expect this bill" with category, frequency (monthly, every 2 months, quarterly, yearly), due day, expected amount or 12-month average | Done |
| BBB-040 | Bills board | M | Per property and period: paid / missing / unusual amount (over 20% from average); widget on the dashboard with what is missing this month | Done |
| BBB-041 | Bills from recurring transactions | S | A recurring transaction can be linked to a bill schedule so confirming it marks the bill as paid | Done |
| BBB-042 | Bill price trends | S | Chart of a bill over time per property (e.g. gas in flat 2 vs flat 3) | Done |
| BBB-087 | Bills board: tooltips instead of a legend | S | Owner manual test 2026-11-29. The legend under the bills board is removed; each status icon has its text as a tooltip and as an accessible name, so the status is still not shown by colour alone | Done |
| BBB-090 | Bills: acknowledge problems to clear the badge | M | Owner manual test 2026-11-29 (round 2). and decision of the same day. When the bills board has problems the user has not acknowledged yet (missing bills and unusual amounts), a banner at the top of the Bills page lists them with a button "OK, widzę" / "OK, got it". The button acknowledges all of them: the sidebar badge and the banner drop them, the board keeps showing their statuses. The badge and the banner come back only for a new problem (another bill or another period, or a status that changed). Acknowledgements are stored in the profile | Done |
| BBB-091 | Bills board: payment history per bill and property | M | Reopened 2026-11-30 (owner): the whole row must be clickable. A click anywhere outside a status cell or a link (first column, expected amount, months without a due date) opens the payment history; a status cell opens its period. Keyboard access stays on the existing buttons. Owner manual test 2026-11-29 (round 2). Clicking a bill row (bill x property) opens the list of all past payments of that bill (date, amount, assigned period, link to the transaction). Clicking a status cell opens the details of that one period as now; the whole cell is clickable, not only the icon | Done |
| BBB-095 | Month view: filter by category, account and dates | M | Owner manual test 2026-11-29 (round 2). Besides the kind filter, the month view (later Transactions) can be filtered by expense categories, income categories, accounts and a date range chosen with a slider within the shown period; filters combine, show what is active and can be cleared at once | Done |
| BBB-096 | Transactions view: month picker, whole year and search fallback | L | Owner manual test 2026-11-29 (round 2). and decision of the same day. (a) Clicking the month name opens a month picker: a 4x3 grid of months with a year switch at the top, months only. (b) Under the grid a "Cały rok" / "Whole year" button. (c) The whole-year view lists the year's transactions, the KPI bar shows the year (sums), the side panel shows summed budgets (hidden when the year has no budget) and account balances for the year; transactions can be added as usual. (d) The "This month / All months" switch is removed; when a search finds nothing in the shown month the view says so ("Brak takich transakcji w okresie ...") with a link that searches the whole year; when the year finds nothing too, a link searches all years (results list without KPI and budget, like today's All months). (e) The tab is renamed "Transakcje" / "Transactions". Other pages keep using a single month | Done |
## Phase 9: Imports, v0.2.0

| Key | Title | Size | Done when | Status |
|---|---|---|---|---|
| BBB-059 | Bank CSV formats analysis | S | Formats of the supported banks (Erste, Alior, Pekao) documented with invented examples and a list of what is not confirmed; requirements and ADR-0025 written (analysis/bank-csv-formats.md) | Done |
| BBB-060 | Bank import: files and accounts | L | Bank list (Erste, Alior, Pekao), parsers for CSV and Erste ZIP with a check of the chosen bank, no column mapping; account numbers linked to accounts, also for accounts without files; a question about Alior rows without an account; opening date rule; migration (spec: Bank import; ADR-0025). Released only together with BBB-102 and BBB-103 | Done |
| BBB-102 | Bank import: review, save and undo | L | After BBB-060 and BBB-101: review with red rows and a blocked button; category, transfer, refund or skip, also for many rows; save in one database transaction; summary; imported mark and original bank data; Undo of the latest import (spec: Bank import; ADR-0025). Released only together with BBB-060 and BBB-103 | Done |
| BBB-103 | Bank import: repeated rows and transfers | L | After BBB-102: rows already imported are hidden using the original bank data and the number of rows; "Show hidden" for skipped and deleted ones; possible duplicates marked yellow; both sides of a transfer joined, also across imports (spec: Bank import; ADR-0025). Released only together with BBB-060 and BBB-102 | Done |
| BBB-088 | Credit card account type | S | Owner decision 2026-11-29: account type "Karta kredytowa" / "Credit card" (`credit_card`) in the account form, onboarding and Accounts (own group); works like a current account, no "repay card" action (spec: Accounts) | Done |
| BBB-061 | Import rules | M | "Description contains X" (optional account) -> category, asset, tags; case- and diacritic-insensitive; checks counterparty and title; applied in the bank import review (after BBB-102), offered after a manual choice there with a suggested fragment without changing numbers; managed in Settings (finance part); "Suggest rules from history" proposes rules from the profile's transactions (spec: Import rules (BBB-061)) | Done |
| BBB-062 | Import of the old Excel file (temporary) | L | Template-layout `.xlsx` imports into a new profile: all accounts (incl. BO), categories, transactions, transfers, plans; NBP rates by date; nothing converted or archived; plain-text report of skipped rows, warnings and a balance check; isolated code, retired after the owner's and the client's migration (ADR-0021, spec: Excel import (BBB-062, temporary)) | Done |
| BBB-106 | Bank import: one review screen with the account numbers panel | L | Owner manual test 2026-12-02. The accounts step is removed: the review opens at once with a panel of the file's account numbers at the top, each with its account list (filled in when the link is known), its own colour on all its rows (theme tint, readable in light and dark) and a toggle that shows or hides its rows. Rows of an unlinked number can't be decided until it has an account; rows without a number keep their own account list and say why. Links are saved only with the import (TST-058); leaving the import and coming back keeps the whole session (TST-054). Checks for archived accounts, groups and "Nie importuj" stay; matching and saving don't change. Quick add still needs no scrolling; the review fits at 1280x650 and 960x640 (spec: Bank import) | Done |
| BBB-105 | Bank import: smaller review changes | M | Owner manual test 2026-12-02. (a) The bulk category is applied as soon as it is chosen, without "Zastosuj", like Skip. (c) A skipped row is greyed and struck through and can be undone. (e) "Tylko do uzupełnienia" is a switch (spec: Bank import) | Done |
| BBB-107 | Bank import: review layout | M | Owner manual test 2026-12-03. (a) "Pomiń" and "Kategoria" in the bulk bar are small controls, right-aligned: "Pomiń" barely wider than its word, "Kategoria" as wide as its longest option with a max width. (b) The description field is wider; the column right of the category (other-currency amount or linked transfer) takes no space unless the row needs it. (c) Number chips have one width (room for "(999)", wider only for larger counts), centred text, no eye icon: a click on the chip shows or hides its rows (aria-pressed, clear accessible name); the same for "Bez numeru". (d) The panel starts collapsed when every number is already linked. (e) "Edytuj konto" opens the account form at once and returns to the import after save or cancel. (f) "Zmień datę otwarcia" has a visible button look, aligned. (g) The review says how many rows were left out because they are already in the app. Fits at 1280x650 and 960x640, light and dark (spec: Bank import) | Done |
| BBB-108 | Import view: start screen | M | Owner manual test 2026-12-03. (a) The bank choice (Erste, Pekao, Alior) is a dropdown on the first Import screen next to "Importuj z banku", not a separate screen. (b) A link to the import rules in Settings opens that section. (c) The Excel import report stays available in the Import view: an expandable section below the bank import when the active profile has a report (spec: Bank import, Excel import) | Done |
| BBB-109 | Bank import: remember the bank per profile | S | Owner answer 2026-12-03. The "Bank" list on the Import page preselects the bank last used for an import in the active profile, also after a restart; each profile keeps its own choice. Default Erste, order Erste, Alior, Pekao. Saved when files are loaded for an import, in the profile's settings. The export hint and the Import tour step no longer mention 30 days: any period works and overlapping periods are fine, repeated rows are hidden (spec: Bank import) | Done |
| BBB-110 | Bank import: clearer possible duplicates | S | Owner manual test 2026-12-03 (round 3). The choice "To ta sama" becomes "Potwierdzam duplikat" / "Confirm duplicate" everywhere it shows; "Dodaj jako nową" stays. A switch "Tylko duplikaty" / "Only duplicates" next to "Tylko do uzupełnienia", in the same style, shown only when the review has a possible duplicate; decided rows stay visible until the switch is turned off. Fits at 1280x650 and 960x640 (spec: Bank import) | Done |
| BBB-111 | Old Excel import moves to Settings | S | Owner decision 2026-12-04. "Importuj stary plik Excel" with its note and dialogs moves from the Import page to Settings > Application, in a section "Import ze starego pliku Excel" / "Old Excel file import" with the same card layout. The Import page shows "Ostatni raport importu" only in a profile created by the Excel import; other profiles have no Excel section there. Help and tour texts follow (spec: Excel import) | Done |
| BBB-112 | Bank import: Revolut | M | Owner decision 2026-12-04. Revolut in the Bank list (Erste, Alior, Pekao, Revolut). One CSV holds all accounts, one per currency, with no account numbers: the panel shows the currency ("EUR (12)") and links it to an account in that currency, saved per profile with the import, locked once linked, changeable while "Nie importuj". English and Polish exports, chosen by the header row. Only completed rows are imported, with reasons for the others; fees and exchanges between own currency accounts follow the spec; repeated rows are hidden across overlapping exports. Same review, rules, duplicates, refunds and opening date rule as the other banks (spec: Bank import) | Done |
## Phase 11: Fixes, v0.2.2 (Done)

| Key | Title | Size | Done when | Status |
|---|---|---|---|---|
| BBB-113 | Negative and zero income and expense amounts | M | Owner decision 2026-12-05, a client request: a refund that cannot be matched to one purchase is entered as a negative expense in the same category, so the year sums to the right total. Income and expense transactions (also each split line) accept a negative amount and 0 in Add, Edit and Quick add; transfers, recurring templates, plans, refunds, assets and account fields keep their rules. A new migration lifts the `amount > 0` checks on transactions and their lines only, keeping all data. A negative expense raises the account balance and lowers its category's total; a negative income does the opposite. The transaction list shows such a row with the sign of its effect (an expense of -50 shows as +50,00). Totals, budgets, plan vs actual, dashboard and reports net them; a chart of shares leaves out a category whose total is 0 or below and does not break. A negative expense cannot get a refund ("Zwrot" hidden or disabled). CSV export and backups keep the sign. Fits at 1280x650 and 960x640; Quick add does not scroll (spec: Transactions) | Done |
| BBB-114 | Filters: type the dates | S | Owner request 2026-12-05: with a long period the sliders are hard to use. In the Filters panel (month view and dashboard, both use the shared panel), "Od" and "Do" each get a date field (`type="date"`, as in Quick add) next to its slider. The field and the slider show the same date and update each other. A typed date outside the period is moved to its nearest end; a typed "from" after "to" moves "to" to the same day, and the other way round (the sliders keep stopping at the other date); an empty or unfinished date changes nothing. The chip and "Wyczyść" work as before. Fits at 1280x650 and 960x640 (spec: Filters) | Done |
| BBB-116 | Updates from inside the app | M | Owner decision 2026-12-05. Official Tauri updater (crates.io and npm packages from Tauri only). Updates are signed: the owner generates the key pair, keeps the private key and its password as GitHub secrets, the public key goes into the config. The release workflow also publishes the updater files and `latest.json`; the app reads `releases/latest/download/latest.json` of the public repo, so only published releases are offered, never drafts. At start the app checks quietly; with a newer version it shows a dialog with the version and "Zainstaluj teraz" / "Później". "Zainstaluj teraz" downloads, installs and restarts the app; "Później" asks again at the next start. Settings > Application gets "Aktualizacje" with the current version and "Sprawdź aktualizacje", which says "Masz najnowszą wersję" or offers the update the same way. No network or a failed check: silent at start, a short message in Settings; a failed install leaves the current version working. No check in debug builds or when `BBB_DATA_DIR` is set (E2E, test app). Both languages. Release notes in docs/release say that 0.2.2 is the last version installed by hand (spec: Updates) | Done |

## Phase 6: Vehicles, v0.3.0 (Done)

| Key | Title | Size | Done when | Status |
|---|---|---|---|---|
| BBB-043 | Vehicles module | M | With the module on: vehicles as assets (role vehicle), vehicle field on transactions (one asset field with Properties and Vehicles groups). The fuel default of the first analysis is dropped by ADR-0026. Owner feedback 2026-12-12: an optional odometer field in the vehicle dialog, saved as a dated reading (`vehicle_readings`, migration 0016) that counts like the other readings | Done |
| BBB-044 | Fuel log | M | Fuel expenses get optional litres, odometer and "full tank"; consumption l/100 km and price per litre are computed | Done |
| BBB-045 | Vehicle page | M | Costs by category per month and year, cost per km, fuel charts. Owner feedback 2026-12-12: a mileage chart (odometer readings over time) next to the fuel charts when the period has readings; the period is a dropdown with "Ostatnie 12 mies." and every year from the vehicle's first transaction to the selected year (owner decision 2026-12-12) | Done |
| BBB-046 | Vehicle reminders | M | Insurance, inspection, oil service, tyres by date and/or mileage; overdue and upcoming shown on the dashboard. "Mark as done" has no hint text (owner, 2026-12-06) | Done |
| BBB-047 | Vehicle comparison | S | Two or more vehicles side by side: monthly cost, cost per km, consumption. Owner decision 2026-12-12: the period is the same dropdown, from the earliest first transaction among active vehicles | Done |
| BBB-115 | Analytical Excel export: the file | M | Owner answers 2026-12-06. `export_analysis(from, to, path)` writes one `.xlsx` for a date range, all transactions, no filters: Sheet 1 Summary (title row with the profile name, period totals, months, expenses by category, expense and income category x month, properties and vehicles with their modules on), Sheet 2 Transactions (one row per line, no tags). Values only, no new dependency. The file is named `<profile name> <from> <to>.xlsx`, with characters Windows forbids replaced. The figures equal the dashboard's for the same dates (Rust test on invented data) (spec: Dashboard, data model Analytical Excel export) | Done |
| BBB-117 | Vehicle cost categories | M | Owner answer Q1, ADR-0026. Migration 0015 rebuilds `categories` with scopes `vehicle` and `vehicle_group`, seeds the group row and six defaults, puts the fuel flag on "Paliwo" / "Fuel" and moves dev-build data. Lines with a vehicle use vehicle categories (`vehicle_category_required`, `vehicle_required`); one "Vehicles" row in the budget and one item on the dashboard; the editor with the fuel category choice in Settings and on the vehicle list; turning the module on creates nothing | Done |
| BBB-118 | Vehicle reminder badge | S | Owner answer Q5, corrected 2026-12-06 (mockups approved): a sidebar badge with the upcoming and overdue reminders not seen yet; opening the Vehicles module marks them seen and the badge disappears (no button). A collapsible list on top of the Vehicles page keeps them with their status until done. The badge comes back only when a reminder becomes upcoming or turns overdue, or after it is saved. Mockups approved 2026-12-06 | Done |
| BBB-119 | Vehicle filter | M | Owner answer Q12. The Dashboard and Transactions filters offer "Tylko pojazdy" / "Vehicles only" and each vehicle in the asset choice (`asset_id` -1 for all vehicles); the vehicle page links to its transactions. Mockups approved 2026-12-06 | Done |
| BBB-120 | Vehicles in the bank import review | S | Owner answer Q8. The row and bulk asset field offer vehicles by hand; rules never assign a vehicle and the "Save as a rule" checkbox is hidden after a vehicle choice, with no note. Mockups approved 2026-12-06 | Done |
| BBB-121 | Excel export dialog on the Dashboard | S | Owner answers 2026-12-06. "Eksport do Excela" / "Export to Excel" in the Dashboard head: a date range (default the dashboard filter's date range, else the shown period), no hint or note, the save dialog in the Downloads folder (owner feedback 2026-12-12) with the profile name in the file name, and a toast. Settings keeps only the CSV export. Mockups approved 2026-12-06 | Done |

## Phase 7: Loans, investments and net worth, v0.4.0

| Key | Title | Size | Done when | Status |
|---|---|---|---|---|
| BBB-048 | Loans in "Konta i kursy" | M | Owner 2026-12-12 (scope review): no Loans page and no Loans module; a "Pożyczki" / "Loans" section on the Accounts page (shown when a loan exists, "Nowa pożyczka" in the page head) with open loans in both directions: counterparty, remaining amount, last repayment, due date and overdue; a loan at 0 moves to "Spłacone" by itself and comes back if its balance changes; written-off loans are listed there as archived; the `loan` type is always offered and the "Pożyczki i leasing" toggle is removed | Done |
| BBB-049 | Loan actions | S | "Repayment" shortcut (transfer pre-filled), interest as income/expense (Quick add pre-filled). "Umórz" / "Forgive" (owner 2026-12-12 and 2026-12-13, replaces the write-off and the categories of the ADR-0015 amendment of 2026-11-29): the dialog "Umórz pożyczkę" asks for the amount (default the whole balance, > 0 and not more than it, `forgiveness_amount_invalid`) and the date; one entry "Umorzenie: <loan name>" without lines on the loan account lowers the balance, partial allowed; no categories; shown neutral in lists; excluded from KPIs, budget and the Excel export; net worth changes by the amount; nothing is archived, a loan at 0 is settled and labelled by the entry that brought it to 0 ("Umorzona <date>" or "Spłacona <date>"); deleting the entry restores the balance; Rust tests for all of this | Done |
| BBB-051 | Net worth on "Podsumowanie" | M | Owner 2026-12-12: no separate page. The renamed Dashboard (BBB-125) gets a net worth card: accounts by type, lent loans, properties, investments, borrowed loans, with shares and gains; the net worth chart follows the page period (last 12 months or a year). Owner 2026-12-13: the Zainwestowano card (BBB-125 rule) and the Excel summary row "Zainwestowano" in "Podsumowanie okresu", the same figure as the card, with the Investments module on only; a Rust test checks the row equals the card | Done |
| BBB-070 | Valuation history and capital gains/losses | M | Extends BBB-033. Properties and investments only, vehicles keep no value (owner 2026-12-12): value-over-time chart; property gain = sale price or value - (purchase price + value-increasing outlays), only with a purchase price; investment gain = value + received - paid + linked income; totals in the net worth card | Done |
| BBB-122 | Investments: bonds, shares, ETFs | L | Owner request and decisions 2026-12-12, ADR-0027; includes the former BBB-053 (merged). Module "Inwestycje": each investment is a `securities` asset paired with its own hidden investment account (`assets.account_id`); editable type list; buys and sales are transfers (another currency allowed, target amount as in a transfer); value updates in `asset_valuations` reconcile the value; selling all ends with a transfer out and closes both rows; closed ones stay viewable with history and gain; interest and dividends are income linked by `asset_id` and count in the gain and return; net worth counts each investment once and skips the paired account; Rust refuses any pair disagreement with an error code | Done |
| BBB-123 | Remove the Import page | M | Owner 2026-12-12: no "Import" sidebar item; "Importuj z pliku" (bank import) in the Transactions page head, the review badge on "Transakcje"; the old Excel import moves to Settings next to the import rules | Done |
| BBB-124 | Budget as a module | S | Owner 2026-12-12: "Budżet" / "Budget" module in Settings, off by default; with it off the sidebar item, the KPI "left in budget" and the Transactions budget sidebar are hidden and plans are kept; migration 0017 turns it on in profiles that already have a plan | Done |
| BBB-125 | "Podsumowanie" with one shared period | M | Owner 2026-12-12: the Dashboard ("Panel") is renamed "Podsumowanie" / "Summary" (sidebar, title, docs) and holds the net worth card of BBB-051; one shared period in the top bar drives the KPI bar and the cards, with no separate month picker next to card periods. Owner 2026-12-13: the Przychody and Wydatki cards lose the "średnio ... / mies." line; a new card "Zainwestowano" / "Invested" (investment buys minus sales in the period, base currency, without linked income, may be negative; Investments module only, hidden with a filter); five cards in one row at 1280 and 960 px | Done |
| BBB-126 | Bills as a tab of "Nieruchomości" | S | Owner 2026-12-12: the bills board becomes the tab "Rachunki" / "Bills" on the Properties page (shown when schedules exist); the "Rachunki" sidebar item is removed and its badge moves to "Nieruchomości" | Done |
| BBB-127 | Help and tour for the new menu | S | Owner 2026-12-12: the tour, its images and the help texts follow the eight-item menu (Podsumowanie, Transakcje, Budżet, Konta i kursy, Nieruchomości, Pojazdy, Inwestycje, Ustawienia; no Import and no Rachunki items); "What's new" explains the moves | Done |
| BBB-128 | Property purchase paid from an account | S | Owner 2026-12-12 (point 11), ADR-0020 amendment: optional "Zapłacono z konta" in the property dialog books an expense without lines on that account for the purchase price on the purchase date, linked by `assets.purchase_transaction_id`; excluded from KPIs, budget, Podsumowanie spending and the Excel export (TST-078 fix); locked like the sale and changed only through the property dialog, no orphans; Rust tests: net worth unchanged when the value equals the price, the balance drops, KPIs and budget unchanged, edit and delete keep the link consistent | Done |
| BBB-129 | Fewer explanation texts | S | Owner 2026-12-13, before 0.4.0: property page lines removed (bills, comparison, period and matrix hints; "first period" in the bill list; "do 10 dnia miesiąca"); capex note behind a "?" tooltip; sweep A removes budget.subtitle, dashboard.heatmap_hint, three property list captions (costs caption stays), property result/average/month-cost captions, bills board, trend and history hints, month.pending_hint; sweep B moves the rates note, valuations hint, bill form hints and the category, property type and property category hints behind a shared "?" tooltip (keyboard reachable, not clipped at 1280x650 and 960x640, also in dialogs); dialog warnings, Settings file/NBP hints and module hints stay; Quick add still does not scroll | Done |
| BBB-130 | Settings > Finance as collapsed sections | S | Owner 2026-12-19, 0.4.2, variant A of docs/design/v0.4.2 (local): every list on Ustawienia > Finanse is a collapsed section with its name, a short count and a chevron, in three groups (Kategorie: ogólne, nieruchomości, pojazdów; Typy: nieruchomości, inwestycji; Transakcje i import: cykliczne, reguły importu, import z Excela); always collapsed on entry, open state not remembered; opening shows the current editor unchanged; sections of modules that are off are hidden; works with the keyboard (button with aria-expanded) | Done |
| BBB-131 | "Środki": money on accounts next to net worth | S | Owner 2026-12-19, 0.4.2: sum of all accounts in Konta i kursy (current, savings, cash, credit cards as minus, loans given plus and received minus) without properties, vehicles, investments and accounts of type "Inwestycje"; on the date of net worth (period end or today); shown in the top bar right after "Majątek netto" and in the Podsumowanie net worth card; layout per the owner's choice of the mockup | Done |
| BBB-132 | Amount filter in Transakcje filters | S | Owner 2026-12-19, 0.4.2: "Kwota" in the filters panel with two sliders and two typed fields, like the date range; details per the owner's answers | Done |
| BBB-133 | "Co nowego" with all versions | S | Owner 2026-12-19, 0.4.2: Pomoc > Co nowego lists every released version from docs/version-history(-en).txt, newest first, each as a collapsible section titled as in the file ("Wersja 0.4.1 (19.12.2026)"); the newest is expanded, the rest collapsed; an unreleased header is not shown; keyboard and screen reader friendly (details/summary or a button with aria-expanded) | Done |
| BBB-134 | Podsumowanie: three blocks in one row | S | Owner 2026-12-19/20, 0.4.2: the cards Przychody, Wydatki and Bilans become one block: the period once in its header, Przychody with Wydatki below it separated by the same thin line as Majątek netto / Środki, and Bilans with the savings rate next to them; then "Zainwestowano" (when the module is on) and "Majątek netto" with the "Środki" line (BBB-131); the blocks spread evenly across the row; the filtered view keeps its rules; fits at 1280x650 and 960x640 without overlapping labels | Done |
| BBB-135 | Konta i kursy: no monthly change, "Transakcje" button | S | Owner 2026-12-19/20, 0.4.2: the account card drops the "… w tym miesiącu" line (the ≈ base amount for a foreign currency account stays); each account card and each loan row gets a "Transakcje" action with an eye icon that opens Transakcje with ALL transactions of that account from every year (not limited to the period at the top), newest first, with the account shown as an active filter that can be removed; for a loan, its loan account | Done |

TST-078 (Excel export counts a property sale in the dashboard amount column) is fixed in this phase, 0.4.0 (owner 2026-12-12); the fix (`l.id IS NOT NULL`) also covers property purchases (BBB-128) and loan forgiveness entries (BBB-049). Leasing (BBB-050) and the net worth change breakdown (BBB-052) moved to Ideas. BBB-053 is merged into BBB-122.

## Phase 12: Trips, v0.5.0

Owner 2026-12-21. Analysis and accepted answers: `docs/analysis/phase8-trips.md`; mockups in `docs/design/phase8/` (local). Built on the local branch `feature/trips`. TST-088 is fixed in this phase (owner 2026-12-21).

| Key | Title | Size | Done when | Status |
|---|---|---|---|---|
| BBB-136 | Trips module and trip records | L | Owner 2026-12-21, docs/analysis/phase8-trips.md (option C): migration 0020 (trips, participants, trip_costs, trip_cost_shares, trip_settlements, `refunds.trip_settlement_id`, `transaction_lines.trip_id`, categories rebuild with trip scopes and seeds, `line_values` with `trip_id`, `module_trips`); Moduły switch; sidebar item "Podróże"; list page with empty state; new trip dialog; trip page header and cards (Razem, Na osobę, Na dzień, totals in the base currency); archive, delete. Batch 1 | In test |
| BBB-139 | Trip categories | S | "Kategorie podróży" section in Settings > Finanse; "+" quick add in the cost dialog; merge and delete rules. Batch 1 | In test |
| BBB-138 | Trip costs outside the accounts | M | `trip_costs` commands; add cost dialog with the "Z konta" switch and the collapsed "Dzielone na" control (both kinds of cost, "Po równo" or "Kwoty" summing to the cost); `trip_cost_shares`; currencies with `rate_to_base`; costs table union on the trip page; outside costs never touch KPIs, net worth or Środki; the dialog does not scroll at 960x640. Batch 1 | In test |
| BBB-137 | Trip costs from transactions | L | `LineInput.trip_id` and `trip_shares`; validation errors; shares cleared on detach, move and trip delete, "Kwoty" reset on amount edit, undo keeps the split; "PODRÓŻE" in the Quick add "Przypisz do" picker (Quick add does not grow or scroll) and the transaction editor; trip name in Transakcje and account history; "Dołącz z transakcji" changes the category to a trip category (owner Q4); Budżet and Podsumowanie fold trip categories under "Podróże"; suggestions, recurring, duplicate, import rules guards. Batch 2 | In test |
| BBB-142 | Trips in filters, chips and search | S | `LineFilter.trip_id`; "Podróże" filter group and chip; search by trip name. Batch 2 | In test |
| BBB-143 | Trips in Excel and CSV export | S | "Podróż" column; "Podróże" sheet with "Liczone w wydatkach", "Podział" and the recorded repayments; repayment refunds in the existing "Refunded" column; CSV column and `trip_costs.csv`, `trip_cost_shares.csv`, `trip_settlements.csv`. Batch 2 | In test |
| BBB-140 | Per person, settlement and repayments | L | Participant names, payer, shares in the balances, open transfers; "Zapisz zwrot" per person (full open amount prefilled, partial allowed); "Na konto" books refunds through `refunds.rs` on the user's card payments for the trip (Wydatki and "Podróże" go down, Przychody unchanged, trip total and Na osobę unchanged, owner Q20); excess per the TST-088 rule ("Inne" income); locking; collapsed "Rozliczenie" and "Notatka" sections; the per-category bars card from the `Podroz` mockup. Batch 3 | In test |
| BBB-141 | Trip comparison | M | Picker of 2 to 5 trips; side by side panel; lowest value marked only in "Na osobę" and "Na osobę dziennie" and only among ended trips; works at 960x640 with 5 columns. Batch 3 | In test |
| BBB-144 | Help and What's new for trips | S | Tour step and help text when the module is on; version history entries (PL and EN). Batch 3 | In test |
| BBB-160 | Vehicle page: monthly cost chart per category | S | Owner 2026-12-21: on the vehicle page, a chart of the monthly costs per category for the selected period, between the cards and the category x month table. Owner 2026-12-21 chose variant B of docs/design/phase8/Pojazd-wykres-B (local): one line per category in the BillTrend style, months without a cost at 0, legend, crosshair tooltip with each category and the total; 7 or more categories still get distinct series (colour plus dash and marker); fits 1280x650 and 960x640; no hint lines. Batch 4 | In test |
| BBB-161 | Property page: collapsible capital outlays | S | Owner 2026-12-21: with many capital outlays it is hard to scroll down to the bills. The "Nakłady inwestycyjne" card becomes a collapsed section (like Settings > Finanse, BBB-130), always collapsed on entry; its head shows the count and the total for the period; the rows open on click; the "?" tip stays. Confirmed by the owner 2026-12-21. Fits 1280x650 and 960x640; no hint lines. Batch 4 | In test |
| BBB-162 | Summary heat maps: row and column totals | S | Owner 2026-12-22 (client request): both heat maps (expenses and income by month) get a "Razem" column with each category's total over the shown months and a "Razem" row with each month's total over all categories, plus the grand total in the corner. The totals match the income and expense figures of the same months. Fits 1280x650 and 960x640; no hint lines. | Done |
| BBB-163 | Overview by category on Nieruchomości, Pojazdy and Podróże | M | Owner 2026-12-22, layout variant B chosen 2026-12-25 (a collapsed "Kategorie" card under the list whose head shows the period and the totals; with one month chosen the tables show the 12 months ending in that month, as in Podsumowanie): the categories folded in Podsumowanie (property, vehicle and trip categories) need an overview "outside" the single objects. Each module list page gets the same month-by-category tables as Podsumowanie (expenses, and income where the module has it, e.g. rent on Nieruchomości), for all objects of the module together, for the shown period, with row and column totals (BBB-162). Totals match the module figures on the same page and the folded row in Podsumowanie. Fits 1280x650 and 960x640; no hint lines. | Done |
| BBB-164 | Monthly averages next to the totals in every month table | S | Owner 2026-12-25: every month-by-category table (Podsumowanie heat maps, the BBB-163 module tables, the property page 12-month table, the vehicle page table) gets a "Średnio" column next to "Razem": the category total divided by the number of shown months that have started (months after the current month are not counted; months without amounts count as 0). The "Razem" row gets the average monthly total. Rust or unit test for the divisor (a year in progress, a past year, the last 12 months). Fits 1280x650 and 960x640. Owner 2026-12-26: the property and vehicle average cards ("Średnio za miesiąc", "Średnio miesięcznie") follow the same rule (the vehicle counts only months between purchase and sale, in the card and the column); for a past year all 12 months are shown and the divisor is 12, even if data ends earlier. | Done |
| BBB-165 | Rachunki tab works without expected bills | M | Owner 2026-12-25: Nieruchomości > Rachunki today shows only "Nie ma jeszcze oczekiwanych rachunków" until a bill is expected. It should be available as soon as properties have operating expenses: one row per property and expense category with the paid amounts per month. The expected-bill features (status, due date, missing and late marks, the badge) stay only on rows with an expectation. Owner 2026-12-25 after the mockup: variant A (one block per property: a header row with the property monthly total, all its categories with and without an expectation alphabetically, a "Razem" row at the bottom); the paid amount sits above the status pill; rows are all property operating-cost categories (capex out), no row for a category without payments in the shown months, payments in their transaction month, a click opens the payment history, "Tylko brakujące"/"Tylko nietypowe" only touch expected rows, the tab shows when there is an expected bill or a property operating expense, badges count only expected bills; every row gets "Razem" and "Średnio" columns (BBB-164 rule). Totals equal the property operating costs of the same months. Owner 2026-12-26: cells, "Razem" and "Średnio" all count a bill in its bill period (an October bill paid on 3 November counts in October), so the table always adds up. | Done |
| BBB-166 | Net worth and investments use the rates of their time | M | Client via owner 2026-12-29, owner decision for 0.5.1: net worth (cards, charts, month changes) and investments convert foreign values with the rate valid at that date. No past rates are fetched from NBP or any API; only rates already in the app count. When `exchange_rates` has no rate on or before the date, use the last rate stored on a transaction in that currency (`rate_to_base`) on or before the date; only then fall back to the earliest known rate. Rust tests: a past month with only transaction rates, a month with a stored rate, a currency with no rate before the date; net worth of a past month changes with the rate of its time. Owner 2026-12-29 (follow-up): new bookings without a stored rate on or before their date (transaction dialog, Quick add, recurring, refunds, imports, property purchase and sale, loan forgiveness, trip costs and settlements) take the same rate as valuations; the bank import still asks NBP for missing PLN-profile dates first and uses the earlier transaction rate only when NBP fails or is off; an edit with a changed date never takes its own old rate. | Done |
| BBB-167 | Properties year view: months, YTD and expandable costs | M | Client via owner 2026-12-29, owner decision for 0.5.1: on the Properties list with a whole year chosen, show every month of the period and a year-to-date total at the end for each property, and a "+" next to the costs that expands them into categories (prąd, gaz, internet...). Mockup first: the owner decides the layout (which figures sit in the month columns, what the expanded row shows) from a mockup. Fits 1280x650 and 960x640. Owner 2026-12-29 after the mockup: variant A (one row per property; month columns show the result for rented and the costs for own-use properties; "+" by the name opens Przychody and Koszty, "+" by Koszty opens the categories; Razem row for the rented group) plus a "Średnio" column at the right after the total (BBB-164 rule, also on the expanded rows). Defaults accepted: the month view only for a year or the last 12 months (a single month keeps today's view); no "Wartość" column in the year view; capex stays out of Koszty and Wynik; last column "Od pocz. roku" for the current year, "Razem" for a past year and the last 12 months; sold or handed-over properties show "–" after the sale month; no links from category rows to transactions. | Done |
| BBB-168 | Bank import: UBS accounts and cards | L | Owner 2026-12-29, for 0.5.1. UBS in the bank list; account and card CSV recognised by structure in any language, read together; collective orders as separate payments; rows not booked yet left out and counted; repeated rows by transaction number or card data; migration 0023 (spec: UBS; ADR-0028; formats: analysis/bank-csv-formats.md). No original files are available, so tests use invented ones. Released only together with BBB-169 and BBB-170 | Done |
| BBB-169 | Bank import: categories from the bank | M | Owner 2026-12-29, for 0.5.1. After BBB-168: the bank's category is saved with the row, linked to an app category once and then used by itself; list above the review and in Settings (spec: Bank categories; ADR-0028) | Done |
| BBB-170 | Bank import: paying off a UBS card as a transfer | S | For 0.5.1. After BBB-168: suggested by amount and date, because the card has no IBAN; otherwise the same expenses count twice (spec: Paying off a UBS card; ADR-0028) Owner 2026-12-29 (gap found in the build): when the card credit (payoff) comes in a card file and the other side was already saved as an expense (not a transfer) on another account, same currency and amount, at most 5 days apart, the review suggests turning that saved expense into the transfer to the card account instead of importing the card credit as income; never preselected unless unique on both sides; Undo of the import restores the expense. | Done |
| BBB-172 | Bank import: opening balance from the UBS file and a balance check | M | Owner 2026-12-29, for 0.5.1. After BBB-168: the first import to an empty account sets its opening balance and date from the file; the file's balances are checked against its transactions, and the app's balance against the bank's closing balance (spec: Opening balance from the file; ADR-0028). Same migration 0023 | Done |
| BBB-173 | Trips list: cost per person per day | S | Owner 2026-12-29, for 0.5.1: the trips list (the overview before entering a trip) gets a column with the cost per person per day next to "Na osobę", computed as in the comparison (`per_person_day`, the same label "Na osobę dziennie"); "–" when the trip has no dates or no people. Fits 1280x650 and 960x640. | Done |
| BBB-174 | Summary columns stand out in every month table | S | Owner 2026-12-30, for 0.5.1: in every month table (Podsumowanie heat maps, the module Kategorie tables, the Properties year view, the property page, the vehicle page, the Rachunki tab) the "Razem", "Od pocz. roku" and "Średnio" columns (and the "Razem" row) are visibly different from month columns: bold figures and a light background over the whole column, the same style everywhere, from theme tokens (light and dark). Today only some places tint some rows. | Done |
| BBB-175 | Property valuation from the property page | S | Owner 2026-12-30, for 0.5.1: adding a valuation is today only possible from one Properties list screen (single-month view), which is confusing. The property page gets an "update value" button like the investment page (same placement and wording as investments, reusing its pattern), opening the existing valuation dialog. The list entry stays. | Done |
| BBB-176 | One way to create a category from the expense forms | M | Owner 2026-12-30, for 0.5.1: creating a new category while adding a regular expense (transaction dialog, Quick add) is harder than in trips (TripCategoryChips), which the owner finds simpler and more intuitive. Make them one consistent way, based on the trips pattern. Developer compares both first and shows the owner a short before/after (mockup if the dialog changes visibly). | Done |
| BBB-177 | Simpler bank import review screen | L | Owner 2026-12-30, for 0.5.1: the review is "too much" (too many choices, misaligned). Owner's points: the orange "Najpierw wybierz konto dla ..." text is misaligned; "Bez przypisania" says little and changes the field to its left (backwards); "Do uzupełnienia" labels are noisy (proposal: undecided rows have a tinted background, decided rows the default one); rules are proposed even when nothing similar exists and demand another decision; the greyed bulk controls at the top look important but are disabled until a row is selected (proposal: show them only after selecting). The tester's design review (high-model subagent) proposes mockups; the owner picks before any build. Also: "Utwórz kategorię …" goes to the top of the bank-category dropdown (BBB-169). Owner 2026-12-30 after the design review (variant A "Spokojna lista", tester's mockup import-redesign.html): for every bank, not only UBS; row background is the only state signal (tinted = needs a decision, default = decided, grey = waiting for an account), no per-row "Do uzupełnienia" label (kept as accessible name); one compact top card with a line per file account (chip, account select, opening balance on the same line), collapsing to one line when answered; blocked rows show one aligned "Wybierz konto ··NNNN" button in the decision column; one row grid at both sizes, description as text with account and mark on a sub-line; the asset field appears only when the category needs it ("Bez przypisania" gone, category first); the bulk bar replaces the filter bar only when rows are selected; filter as "Wszystkie N | Do uzupełnienia N"; the similar-rows prompt only when something similar exists, with only "Zapamiętaj jako regułę"; "Pominięte przez bank: N"; "Importuj" with "Zostało N". Change to A: bank categories stay in their own tab of the top card (a calm list, one per line, scrolling inside the tab), because UBS can bring up to ~100 categories; no inline bank-category chips. | Done |
| BBB-178 | Trip cost dialog: split into lines | M | Owner 2026-12-30, for 0.5.1 (consistency of all dialogs): the trip cost dialog gets "Podziel na pozycje" like the transaction dialog (several categories in one cost, the same split UI with the "+" category per line, "Pozostało do przypisania"). Per-person shares and settlement keep working on the whole cost. Developer checks how trip costs from accounts and outside costs are stored and proposes; mockup if the dialog changes visibly. Also: the transaction dialog and Quick add drop the "Edytuj kategorie" link (BBB-176 follow-up; category management stays in Settings). | Done |
| BBB-179 | Consistent dialog footers and titles | S | Owner 2026-12-30, for 0.5.1 (dialog survey): the fast entry dialogs (transaction / Quick add, trip cost) keep no "Anuluj" button and show "(Enter)"; every other dialog adds the "(Enter)" label to "Zapisz" (Enter already saves or is made to save consistently). Titles: "Nowa/Nowy X" when creating, "X · {name}" for context (e.g. "Dodaj nieruchomość" -> "Nowa nieruchomość", "Wyceny: {name}" -> "Wyceny · {name}"). Delete inside dialogs stays as is. | Done |
| BBB-180 | Properties list: month view like the year view, capital outlays in the table | M | Client via owner 2026-12-30, for 0.5.2: with a single month chosen, the Properties list shows the same table as the year view instead of the valuation, which rarely changes and is not needed on the main screen. Move the month columns closer to the names and add capital outlays: a sum on the collapsed row and one more row when expanded. Mockup accepted by the owner 2026-12-30: a single month shows the 12 months ending with it (as on the property page), framed, with "Razem" and "Średnio"; a whole year stays January to December. The outlays column comes after "Średnio", in both views; the expanded outlays row has no average. The "+" on positive amounts stays, the table scrolls sideways when it does not fit. On a wide window the free width is shared by the month columns. No valuation on the list; the sold group keeps only its state and actions, and the valuation history of a sold or handed-over property opens from its page. | Done |
| BBB-182 | Remove the old Excel import | M | Owner 2026-12-30 (through the analyst session), for 0.5.2: the temporary import of the old Excel file (BBB-062, ADR-0021) is removed and no 2025 import is built in the app. Goes: the Rust module `excel_import` with its commands and tests, `ExcelImport.svelte`, `ExcelImportReport.svelte`, `excelReport.ts`, the section and the last report card in Settings > Finances, the i18n keys, the E2E spec and the dependencies nothing else uses. Stays: the analytical Excel export (BBB-115). The `excel_import_report` setting in existing profiles is left unread, no migration (tester default). Done when: no trace of the import in the app, the export and the bank import work as before, features.md and ADR-0021 say "retired in 0.5.2". | Done |
| BBB-171 | Bank import: learn from earlier decisions | M | Owner 2026-12-29, for 0.5.1, all banks. A row gets the category and property, or the transfer, of up to the last 3 transactions with the same bank text if they agree (spec: Learning from earlier decisions; ADR-0028) | Done |

## Phase 13: Shared profile synced through Google Drive, v0.6.0

Owner 2026-12-21. Analysis and accepted answers: `docs/analysis/sync-shared-profile.md` (option 2: Drive API with `drive.file`, sync per profile, later sync wins with a backup). Built after phase 12.

| Key | Title | Size | Done when | Status |
|---|---|---|---|---|
| BBB-145 | Spike with test accounts | S | Run by the owner with test Google accounts; agents only prepare the steps: desktop Picker shows "Shared with me" and gives file access; a properties write adds no revision and its effect on `modifiedTime`; who-am-I; `keyring` backend on Windows. If the Picker check fails, the plan moves to the shared-folder variant (2b) | To do |
| BBB-146 | ADR and docs for sync | S | New ADR (per-profile sync through Google Drive), ADR-0019 amendment, `development.md` (CI secrets entered by the owner, the fake Drive, `BBB_SYNC_TEST`) | To do |
| BBB-147 | Registry sync block | S | Optional `sync` block in `profiles.json`; old registries keep working; local profiles make no sync calls | To do |
| BBB-148 | Read-only mode | M | Flag on `Active` plus `query_only`, `profile_read_only`; automatic writes skipped or kept in memory; temporary migrated copy for viewing a cloud copy | To do |
| BBB-149 | Google sign-in | M | Loopback listener, PKCE, token refresh, `keyring` storage, sign-out; crates `keyring`, `getrandom`, `sha2` (owner Q16); client id only from the build environment, never seen by agents | To do |
| BBB-150 | Drive client and fake | M | Drive calls over `ureq` (metadata, create, upload, download, properties, permissions, about) and a fake Drive for unit tests and E2E; no real Google calls in tests | To do |
| BBB-151 | Lock | M | Lock in the file's properties with Google server time, 5-minute heartbeat, 30-minute stale takeover with confirmation, read-only open under a fresh lock held by someone else | To do |
| BBB-152 | Sync engine | L | Copy comparison, download with `-before-download`, upload every minute while changed and on close and exit (owner Q5), schema guard, app-version mismatch | To do |
| BBB-153 | Offline editing | M | Editable offline open (owner Q3), warning for a copy older than 3 days (Q18), reconnect cases A-C, waiting read-only while someone else edits (Q17) | To do |
| BBB-154 | Later sync wins | M | `-replaced-cloud` backup, `bbb_replaced_*` properties, one-line notice on both sides, `-unsent-local` set-aside after a crash | To do |
| BBB-155 | Sync on and off | M | Create-profile switch (off by default), "Synchronizacja" block in the profile settings, first upload with `-before-sync`, turning sync off, optional delete from Drive | To do |
| BBB-156 | Invite and join | M | `writer` permission, people list and "Usuń dostęp" (file owner only), "Dołącz do wspólnego profilu" through the Picker | To do |
| BBB-157 | Profile list and other actions | S | Cloud icon states on profile tiles, delete only the local copy, restore through the lock, `.bbb` import without sync | To do |
| BBB-158 | Sync tests | M | E2E with the fake Drive, the tester's checklist, the owner's real test on a release candidate with `BBB_SYNC_TEST=1` and test accounts | To do |
| BBB-159 | Help and What's new for sync | S | Help, "Co nowego", version history entries | To do |

## Phase 14: Mobile app, v0.7.0

Owner 2026-12-30. A mobile app that can also sync the shared profile. Built after phase 13 and on top of its sync. The scope is not decided yet.

| Key | Title | Size | Done when | Status |
|---|---|---|---|---|
| BBB-181 | Mobile app: analysis | M | Requirements agreed with the owner: Android, iPhone or both; which screens the first version has; how it syncs through Google Drive with the phase 13 lock (one editor at a time) and works offline; the technology (check Tauri 2 mobile first, because it could reuse the current code); how people install it. The build tickets are written after this analysis | To do |

## Phase 8: Goals, v0.8.0

| Key | Title | Size | Done when | Status |
|---|---|---|---|---|
| BBB-054 | Goals | M | With the module on: goals with target, optional date and account; allocations; progress and "at this pace: done by" | To do |
| BBB-055 | Goal contributions in the budget | S | Planned monthly contributions per goal in the Budget view | To do |

## Phase 10: Release, v1.0.0

| Key | Title | Size | Done when | Status |
|---|---|---|---|---|
| BBB-021 | GitHub Actions release workflow (Windows, macOS) | S | Built in 0.0.2; a `v*` tag builds the Windows and macOS installers and attaches them to the release (verified after the first push) | In test |
| BBB-063 | Performance check | S | 10 years of generated data: every screen opens in under a second | To do |
| BBB-064 | Accessibility and keyboard pass | S | All actions reachable by keyboard; contrast checked in both themes | To do |
| BBB-066 | Updates | M | Decide and implement how family members get new versions (Tauri updater from GitHub Releases or manual) | To do |
| BBB-067 | Code signing decision | S | Decision recorded (stay unsigned or buy certificates) | To do |

## Bugs

| Key | Title | Found in | Fixed in | Status |
|---|---|---|---|---|
| TST-001 | Broken characters in the module hints in Settings | 0.0.1 | 0.0.2 | Done |
| TST-002 | Amount fields accept letters | 0.0.1 | 0.0.2 | Done |
| TST-003 | Confirming or skipping a later pending recurring item drops the older ones | 0.0.2 | 0.0.3 | Done |
| TST-004 | Deleting a category used by a recurring template silently breaks recurring transactions | 0.0.2 | 0.0.3 | Done |
| TST-005 | Editing a transaction recaptures its exchange rate and changes history | 0.0.2 | 0.0.3 | Done |
| TST-006 | Category with only a budget plan offers Delete, which then fails | 0.0.2 | 0.0.3 | Done |
| TST-007 | Duplicate account name shows a raw database error | 0.0.2 | 0.0.3 | Done |
| TST-008 | Copy budget from previous month overwrites without confirmation | 0.0.2 | 0.0.3 | Done |
| TST-009 | Quick-add dialog is taller than the window and needs scrolling | 0.0.2 | 0.0.3 | Done |
| TST-010 | First window is bigger than the screen and its bottom hides under the taskbar | 0.0.2 | 0.0.3 | Done |
| TST-011 | Profiles sharing a custom backup folder see, prune and restore each other's backups | 0.0.3 | 0.0.3 | Done |
| TST-012 | Daily backup is silently skipped when the custom backup folder is unavailable | 0.0.3 | 0.0.3 | Done |
| TST-013 | A failed undo drops the undo entry, so the deleted transaction is lost for good | 0.0.3 | 0.0.3 | Done |
| TST-014 | Undo of a deleted account bypasses the case-insensitive unique name rule | 0.0.3 | 0.0.3 | Done |
| TST-015 | All-months search hangs without a message when the search command fails | 0.0.3 | 0.0.3 | Done |
| TST-016 | After a failed month load the heading and the list show different months | 0.0.3 | 0.1.0 | Done |
| TST-017 | Installer stays in English after choosing Polish in its language selector | 0.0.3 | | To do |
| TST-018 | Quick-add shortcut hint wraps in the middle of "Ctrl+Enter adds another" | 0.0.3 | 0.0.3 | Done |
| TST-019 | "Exchange rates" sits inside the CSV export section of Settings | 0.0.3 | 0.0.3 | Done |
| TST-020 | KPI bar wraps into two rows when the net worth value is long | 0.0.3 | 0.0.3 | Done |
| TST-021 | Help tour footer sometimes ends below the dialog in Polish at 960x640 | 0.0.3 | 0.1.0 | Done |
| TST-022 | Esc does not close Quick add after focus leaves the dialog | 0.0.3 | 0.1.0 | Done |
| TST-023 | A valuation can be dated in the future | 0.0.3 | 0.1.0 | Done |
| TST-024 | Skipping the accounts step still opens the new account form | 0.0.3 | 0.1.0 | Done |
| TST-025 | Recurring transaction with a past start date adds only the first occurrence | 0.0.3 | 0.1.0 | Done |
| TST-026 | Confirmations use the browser's native dialog instead of an in-app one | 0.0.3 | 0.1.0 | Done |
| TST-027 | A split cannot be removed: its close button is disabled | 0.0.3 | 0.1.0 | Done |
| TST-028 | Ctrl+Enter does nothing after a failed save until a mouse click | 0.0.3 | 0.1.0 | Done |
| TST-029 | Bill paid in its month after the due date stays "missing" | 0.0.3 | 0.1.0 | Done |
| TST-030 | Long net worth shrinks and wraps in the KPI bar although there is free space | 0.0.3 | 0.1.0 | Done |
| TST-031 | Explanation text on the properties list is cut off on the left | 0.0.3 | 0.1.0 | Done |
| TST-032 | A toast moves above a confirmation dialog and never disappears | 0.0.3 | 0.1.0 | Done |
| TST-033 | Capital expense on the day of a valuation does not increase the value | 0.0.3 | 0.1.0 | Done |
| TST-034 | Bill trend sums payments by transaction date, not by assigned period | 0.0.3 | 0.1.0 | Done |
| TST-035 | Bill trend gives one property different colours in different bills | 0.0.3 | 0.1.0 | Done |
| TST-036 | 12-month average divides by 12 for a bill that started recently | 0.0.3 | 0.1.0 | Done |
| TST-037 | Bill schedules table repeats the month in the status column header | 0.0.3 | 0.1.0 | Done |
| TST-038 | Custom currency form: Cancel and Add buttons have uneven widths | 0.0.3 | 0.1.0 | Done |
| TST-039 | Delete confirmations are wordy and the object's name blends in | 0.0.3 | 0.1.0 | Done |
| TST-040 | Value increase is not offered for own-use properties | 0.0.3 | 0.1.0 | Done |
| TST-041 | Wide windows: pages and Help stop short of the window width | 0.0.3 | 0.1.0 | Done |
| TST-042 | Quick add has to be scrolled on a small screen again | 0.0.3 | 0.1.0 | Done |
| TST-043 | Bill problems in the banner are cut off | 0.0.3 | 0.1.0 | Done |
| TST-044 | "Kategorie nieruchomości" is ambiguous | 0.0.3 | 0.1.0 | Done |
| TST-045 | Large amounts do not fit in the dashboard cards in a narrow window | 0.0.3 | 0.1.0 | Done |
| TST-046 | The currency of an account in use can be changed | 0.0.3 | 0.1.0 | Done |
| TST-047 | A currency added to the rates panel cannot be removed | 0.0.3 | 0.1.0 | Done |
| TST-048 | The property filter option "dowolna" starts with a small letter | 0.0.3 | 0.1.0 | Done |
| TST-049 | A negative opening balance cannot be entered, and editing an account removes its minus | 0.1.0 | 0.2.0 | Done |
| TST-050 | Renaming a profile that is not open upgrades its database without a backup | 0.1.0 | 0.2.0 | Done |
| TST-051 | A pasted amount with thousands separators or too many decimals is silently changed | 0.1.0 | 0.2.0 | Done |
| TST-052 | After a failed data update, the message can wrongly say that nothing was changed | 0.1.0 | 0.2.0 | Done |
| TST-053 | A failed restore leaves the profile replaced and the app on an empty database | 0.1.0 | 0.2.0 | Done |
| TST-054 | Leaving the bank import for another view and coming back resets all the work | phase 9 | 0.2.0 | Done |
| TST-055 | With no account, "Importuj z banku" opens the next screen with an error | phase 9 | 0.2.0 | Done |
| TST-056 | The bank import screens are narrower than the other views | phase 9 | 0.2.0 | Done |
| TST-057 | A real Pekao file offers none of the profile's accounts for its numbers | phase 9 | 0.2.0 | Done |
| TST-058 | An account number is linked to an account before the import is saved | phase 9 | 0.2.0 | Done |
| TST-059 | Erste: the review says there are no new transactions after the accounts step showed about 30 | phase 9 | 0.2.0 | Done |
| TST-060 | An account in another currency disappears from a number's account list | phase 9 | 0.2.0 | Done |
| TST-061 | The Excel import button looks the same as the bank import button | phase 9 | 0.2.0 | Done |
| TST-062 | A new number whose rows are all before the opening date gives an empty review with Import enabled and no reason line | phase 9 | 0.2.0 | Done |
| TST-063 | The import summary writes a not-imported number as "…1234" instead of "••1234" | phase 9 | 0.2.0 | Done |
| TST-064 | A click inside the "Przelew z wcześniejszego importu" panel closes the window | phase 9 | 0.2.0 | Done |
| TST-065 | "Bez numeru" can't hide its rows | phase 9 | 0.2.0 | Done |
| TST-066 | The "Zwrot" button in the edit dialog is not aligned with the fields next to it | phase 9 | 0.2.0 | Done |
| TST-067 | Dialogs close when the mouse is pressed inside and released outside | phase 9 | 0.2.0 | Done |
| TST-068 | A number saved as "Nie importuj" can never be changed | phase 9 | 0.2.0 | Done |
| TST-069 | The import start screen still shows an Erste hint | phase 9 | 0.2.0 | Done |
| TST-070 | The Excel import button is not placed like the bank import button | phase 9 | 0.2.0 | Done |
| TST-071 | Transfer names are cut off in the transaction list | 0.2.0 | 0.2.1 | Done |
| TST-072 | The Excel import skips income and expense rows with a negative or zero amount | 0.2.1 | 0.2.2 | Done |
| TST-073 | A negative expense in a bill category counts as a bill payment | 0.2.2 | 0.2.2 | Done |
| TST-074 | Dashboard headings say the year when the filters cover a shorter range | 0.2.2 | 0.2.2 | Done |
| TST-075 | Vehicle cost table shows every month header twice | 0.3.0 | 0.3.0 | Done |
| TST-076 | Excel export dialog buttons are not placed like the other dialogs | 0.3.0 | 0.3.0 | Done |
| TST-077 | Dashboard net worth card shows the last month with transactions, not the selected month | 0.2.2 | 0.3.0 | Done |
| TST-078 | Excel export counts a property sale in the dashboard amount column | 0.3.0 | 0.4.0 | Done |
| TST-079 | Top bar wraps to two rows at 960x640 | 0.4.0 | 0.4.0 | Done |
| TST-080 | Loan forgiveness and property purchase count in the Wydatki and Przychody filters | 0.4.0 | 0.4.0 | Done |
| TST-081 | A buy on the same day as a valuation is left out of the investment value | 0.4.0 | 0.4.0 | Done |
| TST-082 | Net worth table and history are hidden until the first income or expense | 0.4.0 | 0.4.0 | Done |
| TST-083 | Summary cards wrap their labels at 960x640 and the net worth card shows a future date | 0.4.0 | 0.4.0 | Done |
| TST-084 | The "?" tip does not show when focusing it scrolls the page | 0.4.0 | 0.4.0 | Done |
| TST-085 | Description suggestions in Quick add do not close and cover the category | 0.4.0 | 0.4.1 | Done |
| TST-086 | Property page: capital outlays and cost comparison leave an empty column | 0.4.1 | 0.4.2 | Done |
| TST-087 | Top bar shortens ordinary amounts to "tys. zł" at 960 | 0.4.2 | 0.4.2 | Done |
| TST-088 | A refund larger than the purchase cannot be recorded (bank import and manual) | 0.4.2 | 0.5.0 | Done |
| TST-089 | Repayment dialog says "Na konto" when the user pays someone back | 0.5.0 RC | 0.5.0 | Done |
| TST-090 | Sidebar "Dodaj" button shrinks when many modules are on | 0.5.0 | 0.5.1 | Done |
| TST-091 | Settings lists the unbuilt "Cele" module | 0.5.0 | 0.5.1 | Done |
| TST-092 | "N" opens Quick add over trip and other dialogs; Enter saves in both, Esc closes both | 0.5.0 | 0.5.1 | Done |
| TST-093 | Removing a trip participant silently re-splits costs that were split to that person only | 0.5.0 | 0.5.1 | Done |
| TST-094 | A refund can be recorded on a trip repayment booking and is lost when the repayment is edited | 0.5.0 | 0.5.1 | Done |
| TST-095 | Startup NBP rate fetch has no timeout and can write rates into another profile after a switch | 0.5.0 | 0.5.1 | Done |
| TST-096 | Late responses and silent load errors on several pages | 0.5.0 | 0.5.1 | Done |
| TST-097 | Slow balances, budget and search on large data; missing indexes | 0.5.0 | 0.5.1 | Done |
| TST-098 | No backup before a database upgrade for a profile without transactions | 0.5.0 | 0.5.1 | Done |
| TST-099 | Small trip, currency and search inconsistencies found in the code review | 0.5.0 | 0.5.1 | Done |
| TST-100 | Budget table hides the spending of a category archived this month | 0.5.0 | 0.5.1 | Done |
| TST-101 | Flaky Rust test: a_failed_backup_stops_the_restore depends on the backup timestamp | 0.5.1 dev | | To do |
| TST-102 | Properties with "Rok" chosen show only one month's income and costs | 0.5.0 | 0.5.1 | Done |
| TST-103 | Summary expense heat map shows only the top 10 categories | 0.5.0 | 0.5.1 | Done |
| TST-104 | Manual rate of an NBP currency disappears from the rates list after leaving Konta | 0.5.0 | 0.5.1 | In test |
| TST-105 | One investment account cannot be paired with an investment | 0.5.0 | | To do |
| TST-106 | Property sale and hand-over dialogs open with a long explanatory paragraph | 0.5.0 | 0.5.1 | Done |
| TST-107 | Trip page Categories card cuts typical category names such as "Accommodation" at 1280 | 0.5.0 | 0.5.1 | Done |
Template for a new bug: key, title, version, steps to reproduce, expected, actual, screenshot (optional).

Test run 2026-11-28 (tester): plan in `docs/testing/test-plan.md`, E2E in `e2e/` (`npm run build:e2e`, `npm run test:e2e`). Each bug below has a failing E2E test named after it.

### TST-003 (P1, BBB-016)

- **Steps:** add an expense dated on the 1st three months ago with Repeat "Every month", not automatic. Month view shows 3 items "To confirm". Click "Skip" (or "Add") on the newest one.
- **Expected:** the two older items stay.
- **Actual:** all items disappear; the older occurrences are lost without a trace (`last_generated` jumps to the clicked date). Test `REC-04`.

### TST-004 (P1, BBB-016, BBB-011)

- **Steps:** create category "Gym"; add an expense in Gym with Repeat "Every month"; edit that transaction to another category; delete Gym in Settings (it is offered, usage 0).
- **Expected:** deleting is refused (the rule template uses it) or the rule keeps working.
- **Actual:** Settings > Recurring transactions shows "None yet", the Month "To confirm" box and the automatic generation stop working, with no error message (`describe()` fails on the missing category and the front end swallows the rejection). Test `CAT-09`.

### TST-005 (P1, BBB-012, ADR-0003)

- **Steps:** EUR account, rate 4,00 today; expense 10 EUR (KPI expenses 40 zł); set the rate for the same day to 5,00; edit the transaction and change only the description.
- **Expected:** expenses stay 40 zł; the rate stored when the transaction was saved is kept.
- **Actual:** expenses become 50 zł; `write_transaction` recomputes `rate_to_base` on every update. Test `DAT-05`.

### TST-006 (P3, BBB-011)

- **Steps:** set a plan of 100 for "Gifts" in Budget (no transactions); Settings > Categories > Delete Gifts.
- **Expected:** the delete button is not offered (archive/merge instead), as for used categories.
- **Actual:** the button is shown and the click ends with "This category has transactions or a plan". Test `CAT-06`.

### TST-007 (P3, BBB-010)

- **Steps:** create account "PKO", then another account "PKO".
- **Expected:** translated message, e.g. "An account with this name already exists".
- **Actual:** "Something went wrong: UNIQUE constraint failed: accounts.name". Test `ACC-03`.

### TST-008 (P2, BBB-014)

- **Steps:** Budget for the current month: plan 500 for Food; previous month has no plan; click "Copy plan from previous month".
- **Expected:** confirmation before overwriting (acceptance criterion in `features.md`).
- **Actual:** no question; the current plan is wiped (copied from an empty month). Test `BUD-03`.


### TST-009 (P2, BBB-012, BBB-016, BBB-017)

- **Found by:** the owner, manual test 2026-11-28.
- **Steps:** default window (1360x880) on Windows; press N or "Add".
- **Expected:** the whole dialog (kind, amount, category, accounts, date, description, Repeat, buttons) fits without scrolling; Save is visible at once; splitting into 3+ lines may scroll only the lines area.
- **Actual:** the dialog is taller than the window and must be scrolled to reach the fields and buttons at the bottom (the Repeat row added in 0.0.2 made it longer).
- **Hint:** a more compact layout (e.g. date, account and repeat in one row, smaller amount field, hint text shortened), checked at the minimum window size 960x640 too.
### TST-010 (P2, BBB-009)

- **Found by:** the owner, 2026-11-28; measured by the tester.
- **Environment:** 1920x1080 at 150% scaling, so the screen is 1280x720 logical px and the work area above the taskbar is 1280x672.
- **Steps:** start the app (first start or any start).
- **Expected:** the whole window is visible above the taskbar (e.g. start maximized, or a size clamped to the work area and centred); the size the user chose is kept (optional).
- **Actual:** `tauri.conf.json` asks for 1360x880. Windows clamps it to the screen, not to the work area: the window opens at y=30 with a 1283x700 content area, so about 60 px at the bottom (and the KPI or Save buttons on short screens) are under the taskbar until the user maximizes the window.
- **Note:** the TST-009 E2E tests use `setViewportSize` and do not catch this; a test should read `screen.availHeight` against the real window (`screenY + outerHeight`).

Retest 2026-11-28 (tester, 0.0.3 at `78ee4e2`): TST-011 and TST-012 from a code read of `maintenance.rs`; TST-013 to TST-015 from a code review of `commands.rs` and the Month view.

### TST-011 (P2, BBB-029, BBB-068)

- **Steps:** profiles Anna and Jan; in both, Settings > Backups > choose the same folder (e.g. `OneDrive\Budget`); make backups in both; in Anna open the backup list and restore Jan's newest backup.
- **Expected:** each profile lists, prunes and restores only its own backups, even in a shared folder (e.g. a per-profile subfolder or the profile id in the file name).
- **Actual:** backup names are `backup-<timestamp>.db` with no profile, so Anna lists Jan's backups and restoring one replaces Anna's data with Jan's; the 30-file limit counts both profiles, so Jan's daily backups prune Anna's, including the `-before-delete` backup left by a deleted profile.

### TST-012 (P2, BBB-029)

- **Steps:** choose a custom backup folder on a drive or OneDrive path, then make it unavailable (disconnect the drive, rename the folder's parent so it cannot be created); start the app with data.
- **Expected:** the daily backup still happens (fallback to the default folder) and a toast says the chosen folder was unavailable; Settings shows the problem.
- **Actual:** `daily_backup` fails on `create_dir_all` and the error is ignored in `open_profile` (`let _ =`), so no backup is made and nothing is shown.

### TST-013 (P2, BBB-026)

- **Steps:** category "Cinema" used only by transaction T; delete T (Undo toast 1); delete "Cinema" in Settings (Undo toast 2); click Undo on toast 1, then Undo on toast 2, then try to restore T again.
- **Expected:** a failed undo keeps the entry so it can be tried again once the category is back (or the restore order is handled).
- **Actual:** `UndoLog::take` removes the entry before `restore` runs; the restore fails on the foreign key ("can no longer be undone") and T is lost for good. Same for a transaction followed by its account.

### TST-014 (P3, BBB-026, BBB-010)

- **Steps:** delete account "PKO"; create account "pko"; click Undo on the first toast.
- **Expected:** "This can no longer be undone" (the name is taken, case-insensitively, as `write_account` checks).
- **Actual:** the raw insert passes the case-sensitive `UNIQUE` constraint and there are two accounts, "PKO" and "pko".

### TST-015 (P3, BBB-025)

- **Steps:** Month view, search scope "All months", type a query while the backend returns an error (e.g. `no_profile` during a profile switch).
- **Expected:** an error toast or message; the list is usable again.
- **Actual:** `api.searchTransactions(...).then(...)` in `src/routes/month/+page.svelte` has no `catch`: unhandled rejection, `searchPending` stays true and the list stays blank.

### TST-016 (P3, BBB-013)

- **Found by:** the developer while fixing TST-015, 2026-11-28.
- **Steps:** Month view; make the month load fail (backend error); click Next month, then Previous month.
- **Expected:** the heading stays on the month whose rows are shown (or the list is cleared), and Previous goes back one month.
- **Actual:** the heading shows the new month while the list keeps the old rows; the next Previous click jumps two months.

### TST-017 (P3, BBB-027)

- **Found by:** the owner, installer test of 0.0.3, 2026-11-28.
- **Steps:** run `Bad Boy Budget_0.0.3_x64-setup.exe`; the first screen is in English; choose Polish in the language selector.
- **Expected:** the next installer screens are in Polish.
- **Actual:** the installer stays in English. The owner accepts this for 0.0.3 (not blocking).

### TST-018 (P3, BBB-012)

- **Found by:** the owner, 2026-11-28.
- **Steps:** open quick add (N) in the default window.
- **Expected:** the shortcut hint fits or is not needed.
- **Actual:** "Enter zapisuje · Ctrl+Enter dodaje kolejną · Esc zamyka" does not fit in one line and breaks between "Ctrl+Enter" and "dodaje".
- **Owner's decision:** remove the hint line; show the shortcuts in brackets on the buttons instead, e.g. "Zapisz (Enter)" and "Dodaj kolejną (Ctrl+Enter)"; no Esc label (both languages).

### TST-019 (P3, BBB-018)

- **Found by:** the owner, 2026-11-28.
- **Steps:** Settings; look for the exchange rates (NBP) settings.
- **Expected:** "Exchange rates" is its own group next to Modules (owner: it belongs with the modules).
- **Actual:** "Exchange rates" is shown inside the "CSV export" section, where it does not belong.

### TST-020 (P3, BBB-009)

- **Found by:** the owner, 2026-11-28.
- **Steps:** Month view for November 2026 with the owner's data (long net worth value).
- **Expected:** the top bar stays one row while there is room (there is plenty of space between the month name and the arrows).
- **Actual:** the bar wraps into two rows and becomes needlessly tall; other months with shorter values stay in one row. The KPI values should shrink or the layout should use the free space before wrapping.

### TST-021 (P3, BBB-065)

- **Found by:** the tester, retest of phase 4 group 1 (2026-11-28); intermittent, 2 of 6 runs.
- **Steps:** E2E `HELP-08b`: Polish, window 960x640, open Help, Tour tab, browse the 6 steps.
- **Expected:** the footer (Back, step counter, Next/Close) is always inside the dialog.
- **Actual:** in some runs a footer control ends at y=588.5 while the dialog ends at 575 (`expectInside`, help.spec.ts:187 via :446). Either a real overflow that depends on timing (e.g. the language-saved toast docking above the dialog, or the drawing size settling) or a test race; find out which and fix the cause, not only the test.
- **Resolution:** a test race (two separate `boundingBox()` reads while a docked toast disappeared and the dialog re-centred); the test now reads both boxes in one evaluate. Retest: help.spec x2 22/22, HELP-08b x6 6/6.

### TST-022 (P3, BBB-012)

- **Found by:** the BBB-034 test writer (2026-11-29), E2E `asset-field.spec.ts`.
- **Steps:** open Quick add, type a description and click a description suggestion (the suggestion button disappears), or press Save when the save fails (Save is disabled for a moment); then press Esc.
- **Expected:** Esc closes Quick add wherever the focus is while it is open.
- **Actual:** nothing happens; the Esc handler sits on the dialog element, so once focus has fallen back to the page body the key never reaches it and the scrim stays.
- **Resolution:** Esc is now handled on the window while Quick add is open, so it closes the dialog wherever focus is (the Properties page ignores Esc while Quick add is open, so only Quick add closes). Focus also stays in the dialog: picking a suggestion moves it to the description field, and after a failed save it returns to the element that had it (the Save button) or to the amount field.

### TST-023 (P3, BBB-033)

- **Found by:** owner decision on an open question, 2026-11-29.
- **Steps:** Properties > a property's value > Valuations; enter a date after today and a value; Add.
- **Expected:** a valuation cannot be dated after today. The date field does not offer future dates, and the backend refuses them with an error translated in PL and EN.
- **Actual:** the valuation is saved and shown in the list with its future date.
- **Resolution:** the valuation date field has `max` = today and `save_asset_valuation` takes the front end's local `today` and refuses a later date with `valuation_in_future` ("Wycena nie może mieć daty z przyszłości." / "A valuation cannot be dated in the future."), also when editing. Future manual rows stored earlier are kept, still counted from their date and deletable; saving one again needs a non-future date. Capitalised increments (BBB-037) may still be in the future. Specs and log updated.

### TST-024 (P2, BBB-024)

- **Found by:** the owner on the client's laptop, 2026-11-29.
- **Steps:** create a new profile; in the onboarding wizard, on step 3 "Twoje konta", click "Pomiń na razie".
- **Expected:** the user chose not to add an account, so no add-account form opens. The app lands on a screen without an open dialog; the empty state of Accounts still offers adding one.
- **Actual:** Accounts opens with the new account form already open.
- **Note:** features.md (Profiles, Finish / Skip for now) describes the old behaviour and must be updated with the fix.
- **Resolution:** "Pomiń na razie" on step 3 now navigates to `/accounts` without `?new=1`, so Accounts opens with no dialog; the empty state and the "Nowe konto" button still offer adding an account. The unused `?new=1` handler on the Accounts page is removed. features.md updated.

### TST-025 (P1, BBB-016)

- **Found by:** the owner, manual test 2026-11-29.
- **Steps:** today is 1 November. Quick add, an expense dated 10 October, Repeat weekly, automatic; Add.
- **Expected:** every occurrence from the start date up to today is added (10, 17, 24 and 31 October); the next due date in Settings is 7 November. If a confirmed (not automatic) rule starts in the past, the past occurrences wait for confirmation.
- **Actual:** only the 10 October transaction is added; Settings shows the next occurrence on 7 November, and 17, 24 and 31 October are lost without a warning.
- **Resolution:** the due dates were computed correctly, but an automatic rule only generated its missed occurrences at the next app start, so right after Add only the saved transaction existed. Quick add now calls `catch_up_recurring(id, today)` after `create_recurring`, and `update_recurring` takes `today`; an automatic rule at once creates every occurrence after the start date up to today (and its end date), each with its own date and an occurrence row, so the next date is the first one after today; app start still catches up rules that fell behind. A confirmed rule lists every past occurrence in the Month view's "To confirm" card (all months, oldest first, with Add/Skip). A toast gives the count: "Dodano też wcześniejsze wystąpienia: N." / "Earlier occurrences added too: N." or "Wcześniejsze wystąpienia czekają na potwierdzenie w widoku Miesiąc: N." / "Earlier occurrences wait for confirmation in the Month view: N.". Unit tests for weekly, every 2 weeks, monthly on the 31st, every 2/3/6 months, yearly from 29 Feb, end date before today, switching to automatic and app start.

### TST-026 (P2, BBB-012, BBB-026, BBB-028)

- **Found by:** the owner, manual test 2026-11-29 (screenshot: "Komunikat z witryny tauri.localhost").
- **Steps:** delete a transaction in Quick add; "Set from averages" in Budget with a plan; archive an account with a balance; delete an unused account.
- **Expected:** every confirmation is an in-app dialog in the app's style (PL/EN, keyboard: Enter confirms, Esc cancels, focus kept), like the other dialogs.
- **Actual:** the browser's native `confirm()` box with the title "Komunikat z witryny tauri.localhost" opens. All uses: Quick add delete, account archive and delete, budget copy and averages, property disposal undo, bill end, backup restore, category merge, recurring delete.
- **Resolution:** all 10 native `confirm()` calls are replaced by one in-app confirmation dialog (`ConfirmDialog.svelte`, opened with `await ask({ title, message, confirmLabel, danger })` from `src/lib/confirm.svelte.ts`, mounted once in the layout above every other dialog). It is an `alertdialog` labelled by its title and described by the message, with "Anuluj" / "Cancel" and a confirm button named after the action (red for deleting or replacing data). Focus starts on the confirm button, Tab is trapped between the two buttons, Enter confirms, Esc or a scrim click cancels, focus returns to the opener. While open it takes every key at window level first, so Esc closes only the confirmation (Quick add and property dialogs stay open) and `N` does nothing. Docked toasts show only in the topmost dialog. Recurring delete got its own message (it has no undo). features.md has a general section "Confirmation dialog" and refers to it.

### TST-027 (P2, BBB-017)

- **Found by:** the owner, manual test 2026-11-29.
- **Steps:** Quick add, an expense, "Split into lines".
- **Expected:** the split can be removed again (back to a single category), keeping the amount.
- **Actual:** the "X" that should remove the split is disabled; the split cannot be undone.
- **Resolution:** the line remove buttons were disabled at two lines, and the only way back was the small "Jedna kategoria" / "Single category" link, which was easy to miss. The remove button is now always enabled; removing one of the last two lines returns to a single category with the remaining line's category, property and "Increases property value" tick, keeping the total amount, also when editing a saved split. After removal focus goes to the next line's category, or to "Podziel na pozycje" / "Split into lines" when back to one category (also after the "Single category" link, so Enter still saves). features.md and log updated.

### TST-028 (P2, BBB-012)

- **Found by:** the owner, manual test 2026-11-29.
- **Steps:** Quick add, enter an amount without a category, press Ctrl+Enter (the message asks for a category); choose a category; press Ctrl+Enter again.
- **Expected:** the second Ctrl+Enter (and Enter) saves.
- **Actual:** nothing happens until the user clicks somewhere in the dialog with the mouse.
- **Resolution:** clicking a category chip focuses that button, and the dialog's Enter handler ignored every key press on a button (and on the "More categories" select), so Ctrl+Enter did nothing until a click moved focus elsewhere. Enter and Ctrl+Enter are now handled on the window, next to Esc, while Quick add is open: Ctrl+Enter always saves and adds another; plain Enter saves except on buttons, selects and multi-line fields, and on the already chosen category chip it saves too. A confirmation dialog still takes the keys first. Spec and log updated.

### TST-029 (P2, BBB-040)

- **Found by:** the owner, manual test 2026-11-29.
- **Steps:** a bill schedule with due day 10; add the matching payment dated the 29th of the same month.
- **Expected:** the period shows as paid ("Ok"), possibly marked as paid late.
- **Actual:** the period stays "Brak" (missing).
- **Resolution:** the period window ended on the deadline (due date + grace days), so a payment after it moved to the next period. A window now ends on the last day of the due month or on the deadline when that is later, and starts the day after the previous window (also for 2-month, quarterly and yearly bills over their cycle months); due 28th with 7 grace days still counts a payment on the 3rd of the next month for its own period. A payment after the deadline but inside the window shows the new status "Zapłacone po terminie" / "Paid late" (short "późno" / "late", legend, tooltip and cell name), not counted in the badge or the dashboard card; an unusual amount still wins. The recurring payment offer follows the new window. Board cells add `window_start` / `window_end`; `deadline` is now the real deadline. Unit tests for the ticket case, BBB-040 grace, boundary days, month-end clamping, 2-month and quarterly bills, unusual over late and the recurring offer. Specs and log updated. Reopened fix: payments are allocated per transaction; a payment goes to the period whose window holds its date, or to the next period when that one is already settled (paid automatically at least 80% of the expected amount, or any payment with no expected amount), never more than one ahead and never automatically to an earlier period; amounts assigned to a period add up for unusual, the earliest assigned payment decides late. The details panel lists the period's payments with "Przypisz do okresu…" / "Assign to period…" (two periods before and after) and "Przywróć automatyczne" / "Back to automatic"; manual assignments are stored in the new table `bill_payment_overrides` (migration 0006, cascades with the transaction and the schedule, restored by Undo of a transaction delete). ADR-0022 moved to migration 0007. Rust tests for prepaying with the previous period paid and unpaid, partial payments, moves both ways and back, edit/delete/undo, an override to a month no longer due and the upgrade from user_version 5. Fix after the batch 3 E2E (BOARD-06): a payment in a month marked not applicable stays there and never pays the next month ahead; manual moves are applied after the automatic allocation and never shift other payments (tests for both).
- **Reopened 2026-11-29 (owner):** a payment made before its due month (e.g. November's bill, due day 10, paid on 25 October while October is already paid) counts for October as paid late and November shows missing. Owner: an obvious bug. Decision: a payment goes automatically to the oldest unpaid period of that schedule (a second payment in October pays November); in the bill cell details the user can move a payment to another period by hand (stored override). The late-payment window from b06fe84/a020887 stays.

### TST-030 (P3, BBB-009, TST-020)

- **Found by:** the owner, manual test 2026-11-29 (screenshot).
- **Steps:** net worth of 15 000 000 zł (e.g. a large income); look at the KPI bar at a normal window width.
- **Expected:** the values keep their size on one row while there is space (the month switcher leaves a lot of free space on the left).
- **Actual:** the text gets smaller and "Zostało w budżecie" / "Stopa oszczędności" wrap into a second row although the left side is empty.
- **Resolution:** the values really were wider than the room next to the month switcher (Polish labels, a 15 000 000 zł net worth with its change, income and balance need about 900 px at full size; a 1280 px window leaves about 735 px). The fit step shrank text and gaps together to 70 % and then wrapped right-aligned, leaving the empty space under the month switcher. Fix: the net-worth change moved from the label line to its own small line under the value (owner choice; the bar is about 13 px taller), the gaps narrow first (26 to 12 px) and only then the text shrinks, and the fit reruns after the app font loads. Measured on a copy of the bar in Edge with that data ("Listopad 2026"): 1536 and 1366 px full size, 1280 px 95 %, 1200 px 80 %, all one row (before: 85 % at 1366, 70 % at 1280, wrapped at 1200); 1100 and 960 px still wrap at 70 % with no overflow. Spec and log updated.

### TST-031 (P3, BBB-035)

- **Found by:** the owner, manual test 2026-11-29.
- **Steps:** Properties list, the explanation under the table ("Kwoty za wybrany miesiąc w walucie bazowej...").
- **Expected:** the text is aligned with the content of the page and fully visible.
- **Actual:** the text is cut off on the left as if inside an invisible frame.
- **Resolution:** not reproduced as clipping: rendered with mocked data in Edge at 960x640, 1100, 1280, 1366, 1536 and 1920 px wide, the note starts at the tables' left edge and nothing is hidden or overflows. The visible fault is `max-width: 720px` on `p.note`: on a wide window the text wraps inside a 720 px box on the left while the tables span up to 1216 px, which reads as text boxed in on the left. The limit is removed, so the note runs the full width of the tables (1216 px at 1536 px, unchanged 664 px at 960 px). Spec and log updated.

### TST-032 (P2, BBB-012, TST-026)

- **Found by:** the owner, manual test 2026-11-29 (round 2).
- **Steps:** With a toast visible in the bottom-right corner, open a confirmation dialog (e.g. delete a custom currency in Accounts, or add a property with a name that already exists).
- **Expected:** Toasts stay in their corner (or under the dialog) and disappear as usual.
- **Actual:** The toast jumps to the top right, above the dialog, and never disappears. Probably the same for every dialog opened while a toast is visible.
- **Reopened 2026-11-30 (owner):** the toast still moves when a dialog opens, now to a place under the dialog. Reproduced by the tester at 1280x650: "Currency XAA added" is at y = 573; after the delete confirmation opens it jumps to y = 383, and disappears on time. Two visible toasts also push Quick add up and shrink its form to 357 px (TST-042). Expected: a toast never changes its place when a dialog opens or closes, never changes the size or position of a dialog, and never covers its buttons. Owner decision: ALL toasts disappear after 4 seconds, including errors, warnings, backup messages and those with Undo.

### TST-033 (P2, BBB-037)

- **Found by:** the owner, manual test 2026-11-29 (round 2).
- **Steps:** A rental property with a valuation dated D; add a capital expense on the same property dated D with "Increases value".
- **Expected:** The value on D is the valuation plus the expense, as for an expense on any other day.
- **Actual:** The expense is not added when the valuation and the expense have the same date.

### TST-034 (P2, BBB-042, TST-029)

- **Found by:** the owner, manual test 2026-11-29 (round 2).
- **Steps:** A bill paid ahead or late (a payment assigned to another period, automatically or by hand); open "Trend rachunków".
- **Expected:** The chart and its table use the period each payment is assigned to, as the board does.
- **Actual:** Amounts are summed by the month of the transaction date.

### TST-035 (P3, BBB-042)

- **Found by:** the owner, manual test 2026-11-29 (round 2).
- **Steps:** Several properties, some without a given bill (e.g. no gas in a new flat); switch the bill in "Trend rachunków".
- **Expected:** A property has the same colour, line style and marker in every bill.
- **Actual:** Colours depend on the position in the current bill's list, so the same property changes colour.

### TST-036 (P2, BBB-039)

- **Found by:** the owner, manual test 2026-11-29 (round 2).
- **Steps:** A bill schedule with "12-month average" whose first period is e.g. November; a few payments since then.
- **Expected:** The average divides by the periods that were due (or paid) in those 12 months.
- **Actual:** It divides by 12, so the expected amount and the unusual-amount check are far too low.

### TST-037 (P3, BBB-039)

- **Found by:** the owner, manual test 2026-11-29 (round 2).
- **Steps:** Property page, card "Rachunki".
- **Expected:** The column is called "Stan" / "Status"; the month is already shown at the top.
- **Actual:** The header reads e.g. "Stan, Październik 2026".

### TST-038 (P3, BBB-082)

- **Found by:** the owner, manual test 2026-11-29 (round 2).
- **Steps:** Accounts, add a custom currency.
- **Expected:** The two buttons share the row equally.
- **Actual:** "Anuluj" stretches to the width of the name field and "Dodaj" is squeezed to the width of the code field.

### TST-039 (P3, TST-026)

- **Found by:** the owner, manual test 2026-11-29 (round 2).
- **Steps:** Delete a transaction; archive or delete an account.
- **Expected:** A short question, e.g. "Czy na pewno chcesz usunąć transakcję?" (owner's choice, neutral form), with the name of the object (account, category, rule...) visually emphasised. No sentence about undo being available for a few seconds.
- **Actual:** The text includes the undo sentence, and the account name looks like the rest of the text. Applies to every confirmation in the app.

### TST-040 (P2, BBB-037)

- **Found by:** the owner, manual test 2026-11-29 (round 2).
- **Steps:** A capital expense on a property for own use.
- **Expected:** "Zwiększa wartość nieruchomości" is offered for own-use properties too (a user may move out and sell, and may track the value of a home they live in). Still not for operating costs.
- **Actual:** The field is shown only for rental properties.

### TST-041 (P2, BBB-009, BBB-065)

- **Found by:** the owner, manual test 2026-11-29 (round 2).
- **Steps:** Maximise the window on a large (e.g. 24-inch) screen; open pages and Help.
- **Expected:** Page content uses the width of the window (in line with the KPI bar), and the Help dialog (especially "Co nowego") is wider, sized in % of the window.
- **Actual:** Content ends where the KPI values start in the top bar; Help is very narrow. Small windows look fine and must stay so (960x640).

### TST-042 (P1, BBB-012, BBB-093, TST-009)

- **Found by:** the owner, manual test 2026-11-30 (round 3).
- **Steps:** Windows at 1920x1080 with 150% scaling (window content 1280x650), Properties module on; open Quick add.
- **Expected:** Quick add and the edit dialog NEVER scroll, down to 960x640 (key requirement of the owner). Owner's choice: a wider dialog with two columns (left: description, property, category, value increase; right: account, date, repeat, amount). This holds with the value increase, Repeat with all its fields and hints, a transfer between currencies, an error message and a visible toast. In a split with many lines only the list of lines may scroll; all other fields and the buttons stay in place.
- **Actual:** Measured by the tester (content / visible height of the form, no toast): at 1280x650 a plain expense 523/484, with Repeat 571/484, a 3-line split 533/484; at 960x640 523/474, 571/474, 533/474. Two visible toasts shrink the form to 357 px at 1280x650, because the docked toasts take height from the dialog (TST-032). TX-23 checks 1360x880 only and TX-24 accepts scrolling at 960x640, so the E2E suite did not catch it.

### TST-043 (P3, BBB-090)

- **Found by:** the owner, manual test 2026-11-30 (round 3).
- **Steps:** Bills page with several problems in the banner.
- **Expected:** One problem per line, one under another, with the full text (wrapping if needed, no ellipsis).
- **Actual:** Problems are placed side by side and long names are cut off.

### TST-044 (P3, BBB-086)

- **Found by:** the owner, manual test 2026-11-30 (round 3).
- **Steps:** Settings > Finance.
- **Expected:** "Kategorie wydatków dla nieruchomości" / "Expense categories for properties", the same name everywhere the list is named.
- **Actual:** "Kategorie nieruchomości" can be read as categories of properties.

### TST-045 (P3, BBB-099)

- **Found by:** the developer during batch F (mocked data in Edge); the tester saw the start of it in the app. Not caused by batch F.
- **Steps:** Dashboard at 960x640, no filters, amounts of five digits or more.
- **Expected:** amounts up to 9 999 999 with a sign stay inside the padding of all four cards at 960x640, in PL and EN. The cards at 1280x650 do not change.
- **Actual:** tester, PL: "+43 435 zł" ends at about x = 737, inside the right padding of a card that ends at about x = 747 (read from a screenshot). Developer, mocked data: larger amounts run past the edge of the cards, and in EN "PLN 123,457" does not fit in the net worth card.

### TST-046 (P2, data correctness)

- **Found by:** the developer while preparing ADR-0024. Confirmed by the tester in the code (the account form and `write_account`), not reproduced in the app. Older than round 3.
- **Steps:** edit an account that has transactions and change its currency.
- **Expected:** the currency of an account in use (the same `ACCOUNT_USES` check that hides Delete) cannot be changed. The field is disabled with a short reason, and Rust refuses the change with its own error (PL and EN). All other fields can still be edited. Accounts not in use work as today. This one lock also covers accounts used by refunds (BBB-101).
- **Actual:** the change is saved without any check. The stored amounts do not change, so they now mean another currency, while old transactions keep their old rate.

### TST-047 (P2, BBB-082)

- **Found by:** owner, manual test 2026-11-30 (round 4). Cause from reading the code, not reproduced: the Delete icon is shown only for unused custom currencies. An NBP currency added with "+ Waluta" has no icon and disappears only when the page is opened again.
- **Steps:** Konta i kursy, rates panel, "+ Waluta", choose for example USD, which no account uses.
- **Expected:** a row that was added by hand and whose currency no active account uses can be removed from the panel right away, without a question. Afterwards the currency is in "+ Waluta" again. For an NBP currency only the row is removed; saved rates stay. Custom currencies work as today (a question, then delete). Currencies of active accounts cannot be removed.
- **Actual:** there is no way to remove the row.

### TST-048 (P4, BBB-098)

- **Found by:** owner, manual test 2026-11-30 (round 4).
- **Expected:** "Dowolna" in PL; EN also starts with a capital letter. The text is also used by the property filter on Bills.
- **Actual:** "dowolna".

### TST-049 (P2, BBB-010, BBB-088)

- **Found by:** developer, reading the code for BBB-088; confirmed by the tester in the code, not reproduced in the app.
- **Steps:** 1. Add a credit card with a debt as its opening balance. 2. In a profile where an account that is not a loan has a negative opening balance, change only the account's name and save.
- **Expected:** for accounts that are not loans, the account form and onboarding accept a minus and keep it. Saving a change of another field never changes the opening balance. Loans work as today (an amount without a minus; the direction gives the sign).
- **Actual:** the minus cannot be typed. The account form loads the amount without its minus and saves it as positive, so the balance changes.

### TST-050 (P4, BBB-068)

- **Found by:** developer, reading the code. The tester confirmed the cause in the Rust command. Corrected on 2026-12-01 (P2 -> P4): the app cannot cause this, also in 0.1.0, because Settings changes only the open profile and there is no other caller. The fix protects the command itself.
- **Steps:** call `rename_profile` directly for a profile that is not open, has transactions and a database from an older version.
- **Expected:** the same backup as when the profile is opened (`-before-NNNN`) is made before the upgrade. If the backup or the upgrade fails, the name, the avatar and the photo stay as they were. A failed backup changes no data. After a failed upgrade, earlier migrations can stay (TST-052).
- **Actual:** the database is upgraded without that backup.

### TST-051 (P2, all amount fields)

- **Found by:** developer, reading the code for TST-049. The tester confirmed it by running the function in `mask.ts`, not in the app.
- **Steps:** paste `1.234,56`, `1,234.56`, `1.234` or `1234,567` into an amount field with two decimals.
- **Expected:** pasted text is either read exactly or refused as a whole, and then the field stays as it was. A drop into an amount field is always refused. The check covers the whole value after the paste, also when it goes into existing text or replaces a selection. `1.234,56`, `1,234.56` and `1 234,56` (also with non-breaking spaces) give 1234.56. In fields with two decimals, text that can be read in two ways (`1.234`, `1,234`) or has too many decimals (`1234,567`) is refused. In rate fields (6 decimals), a single separator is the decimal one, so `1.234` stays 1.234. Typing and the minus rules of TST-049 stay as they are.
- **Actual:** the first separator counts as the decimal one, and extra digits are cut off: `1.234,56` gives `1.23`, `1234,567` gives `1234,56`.

### TST-052 (P3, migrations)

- **Found by:** developer, reading the code; confirmed by the tester in the code, not reproduced in the app.
- **Steps:** open a profile whose database is more than one migration behind, when a later migration fails.
- **Expected:** both messages (with and without a backup) are true in every case, in PL and EN. They say that the update did not finish and that some changes may already be saved. They do not say that nothing was changed. The backup is described as made before this attempt, because after an earlier failed attempt it can already have some of the changes. The migration runner does not change: each migration is still saved separately, and the next attempt continues from the last finished one.
- **Actual:** "Nic nie zostało zmienione." / "Nothing was changed.", although the earlier migrations are already saved.

### TST-053 (P2, backups)

- **Found by:** developer, reading the code for TST-052; confirmed by the tester in the code (also in 0.1.0), not reproduced in the app.
- **Steps:** restore a backup when copying the file, the backup before its data update, or the update itself fails.
- **Expected:** the backup is first copied to a temporary file next to the profile, checked and updated there. The profile file is replaced only if this worked. If anything fails before the replacement, or the replacement itself fails, the profile's data stays unchanged, the profile is open on it, and the message is true for a restore. The `-before-restore` backup is still made first. Temporary files are removed. A successful restore works as today.
- **Actual:** the profile file is replaced first, and the update comes after. After a failure, the app stays on an empty in-memory database until a profile is opened again, and the message can be wrong. The old data is in the `-before-restore` backup.

### TST-054 (P2, BBB-060, BBB-102)

- **Found by:** owner, manual test 2026-12-02.
- **Steps:** in the bank import, in the accounts step or the review, go to another view (for example to add an account) and come back.
- **Expected:** the session and all decisions stay until the user cancels or saves. The account list is refreshed on the way back. Covered by BBB-106.
- **Actual:** the import starts again from the beginning.

### TST-055 (P3, BBB-060)

- **Found by:** owner, manual test 2026-12-02.
- **Steps:** in a profile with no account, click "Importuj z banku".
- **Expected:** an error toast, and the user stays where they are.
- **Actual:** the next screen opens with an error.

### TST-056 (P3, BBB-060, BBB-102, TST-041)

- **Found by:** owner, manual test 2026-12-02 (an old bug that came back).
- **Expected:** the bank import screens (file choice, accounts, review, summary) use the same width as the other views.
- **Actual:** they are narrower.

### TST-057 (P1, BBB-060, blocker)

- **Found by:** owner, manual test 2026-12-02, with a real Pekao file.
- **Steps:** add 2 PLN accounts, choose the Pekao file.
- **Expected:** each recognised number offers the profile's accounts in its currency, and the same file always gives the same numbers.
- **Actual:** the list has only "Nie importuj" and "Wybierz", also after the opening date was changed. The number of recognised numbers changed between attempts with the same file (first 2, later 3).
- **Cause (developer, 2026-12-03, checked on the owner's anonymised copy):** not a parser bug. The file is read the same way every time. It has own numbers in several currencies, and the numbers whose currency has no account had empty lists (TST-060). Links saved before the import (TST-058) change which numbers are asked the next time. Stays open until the owner retries with the TST-058 and TST-060 fixes.
- **Retest by the owner 2026-12-03 (real file):** passes.

### TST-058 (P2, BBB-060)

- **Found by:** owner, manual test 2026-12-02.
- **Expected:** links between numbers and accounts are saved only together with the import, in the same database transaction. Until then they live in the session.
- **Actual:** a number was linked to an account although the import was never saved.

### TST-059 (P1, BBB-060, BBB-102, blocker)

- **Found by:** owner, manual test 2026-12-02, with a real Erste file.
- **Steps:** choose the file, finish the accounts step (about 30 transactions shown), open the review.
- **Expected:** the review is never empty without saying why: it gives the number of rows left out, the reason and how to change the opening date. The opening date rule itself waits for the owner.
- **Actual:** the review says there are no new transactions.
- **Cause (developer, 2026-12-03, confirmed on the owner's anonymised copy):** all rows of the linked number are before the account's opening date (today), so the review has no rows and says nothing about why. The rule stays (owner, option A); the fix is in the review and the BBB-106 panel.

### TST-060 (P3, BBB-060)

- **Found by:** owner, manual test 2026-12-02 (tester's analysis).
- **Expected:** an account in another currency stays in the number's list, disabled, with the reason "inna waluta" / "other currency".
- **Actual:** it is hidden.

### TST-061 (P3, BBB-062)

- **Found by:** owner, manual test 2026-12-02.
- **Expected:** "Importuj stary plik Excel" is visibly different from "Importuj z banku" (a secondary button). The rest of the owner's Excel remark waits for the owner.
- **Actual:** both buttons look the same.
- **Reopened (owner, manual test 2026-12-03):** the owner wants the Excel button green and exactly like "Importuj z banku" (primary), not secondary. The earlier reading of the remark was wrong.

### TST-062 (P3, BBB-106)

- **Found by:** test writer (IMP update, 2026-12-03), confirmed by the tester's code review.
- **Steps:** choose a file with a number that has no link yet and whose rows are all before its account's opening date; choose that account in the numbers panel.
- **Expected:** the review gives the same reason line as an empty review ("Nic do zaimportowania." with the before-opening count), and the button says what will be saved (the link only).
- **Actual:** the list is empty, Import is enabled and there is no reason line; only the panel entry explains it. This is the situation of TST-059.

### TST-063 (P3, BBB-106)

- **Found by:** test writer, confirmed in the tester's retest 2026-12-03.
- **Expected:** the import summary writes account numbers like the panel and the rows: "••1234".
- **Actual:** "Nieimportowane rachunki: …1234".

### TST-064 (P3, BBB-103)

- **Found by:** owner, manual test 2026-12-03.
- **Steps:** in the bank import review open the window "Przelew z wcześniejszego importu" and click inside the panel "ta sama transakcja w aplikacji".
- **Expected:** only Esc, X or a click outside the window closes it.
- **Actual:** a click inside the panel closes the window.

### TST-065 (P3, BBB-106)

- **Found by:** owner, manual test 2026-12-03.
- **Expected:** the "Bez numeru" entry shows or hides its rows like the number chips, also after an account is chosen for it.
- **Actual:** its rows can't be hidden.

### TST-066 (P3, BBB-101)

- **Found by:** owner, manual test 2026-12-03.
- **Expected:** in the transaction edit dialog the "Zwrot" button has the height of the fields next to it (account, date), is aligned with them and has no label above. Quick add still needs no scrolling at 1280x650 and 960x640.
- **Actual:** the button is not aligned with the fields.

### TST-067 (P3, TST-064)

- **Found by:** developer during TST-064; owner's answer 2026-12-03: fix it.
- **Steps:** open Quick add, the account form, a confirmation or any other dialog that closes on a backdrop click; press the mouse inside the dialog and release it over the backdrop.
- **Expected:** the dialog stays open. A real click on the backdrop still closes the dialogs that closed on it before.
- **Actual:** the dialog closes. The import dialogs were fixed in TST-064.

### TST-068 (P1, BBB-106, blocker)

- **Found by:** owner, manual test 2026-12-03 (round 3).
- **Steps:** Erste files with 4 numbers. Link one to an account, set the other three to "Nie importuj" and save the import. Import the same files again.
- **Expected:** a number saved as not imported stays changeable in the numbers panel of every later import: "Nie importuj" is preselected, and the user can choose an account. The change is saved with the import, like a new link, and counted in the summary like one. No "Edytuj konto" and no "already linked" hint for such numbers. Rows of a number switched to an account appear in the review and are not treated as repeated just because the file was imported before. Numbers linked to an account keep today's behaviour.
- **Actual:** the three numbers are locked like linked ones. The list is disabled and the hint says the number can be changed in the account form, but there is no account to edit.


### TST-069 (P2, BBB-109)

- **Found by:** owner, before the release, 2026-12-03.
- **Expected:** no hint text on the import start screen for any bank. The Erste note "Jeśli okresy się nie nakładają, może zabraknąć późniejszych płatności kartą." is removed.
- **Actual:** the note shows when Erste is chosen.

### TST-070 (P2, TST-061)

- **Found by:** owner, before the release, 2026-12-03.
- **Expected:** the Excel import card has the same layout as the bank card: the text that the import always creates a new profile on the left, the green "Importuj stary plik Excel" button on the right, lined up with "Importuj z banku" at 1280x650 and 960x640.
- **Actual:** the button is not placed like the bank import button.

### TST-071 (P3, BBB-012)

- **Found by:** owner, after the 0.2.0 build, 2026-12-04. Fixed in 0.2.1.
- **Expected:** in the transaction list, the account name or names of a row sit on the right next to the amount, and the description gets the freed width. If the text is still cut off, a tooltip shows the full text, only when it is really truncated. Ordinary transactions in the same list stay consistent. No sideways scroll at 1280x650 and 960x640, the amounts stay aligned, and a long account name does not push the amount out.
- **Actual:** a transfer's description is often cut off with an ellipsis and no tooltip, while there is unused space between the account name and the amount.

### TST-072 (P2, BBB-062, needs BBB-113)

- **Found by:** owner, 2026-12-05. The analysis of the old Excel file assumed income and expense amounts are always above 0.
- **Expected:** income and expense rows with a negative or zero amount are imported as transactions with that amount, in their category and account, like other rows; they count in the report as imported. Transfer rows and plan (budget) rows keep their current rules. The report reasons "kwota jest ujemna" and "kwota po zaokrągleniu to 0" stay only where they still apply.
- **Actual:** such rows are skipped with the reason "kwota jest ujemna" or "kwota po zaokrągleniu to 0".

### TST-073 (P2, BBB-113)

- **Found by:** tester, retest of BBB-113, 2026-12-05 (code review of `bills.rs`, exe a3d97043).
- **Expected:** on the bills board and in a bill's payment history, only transactions whose total in the bill's category and property is above 0 count as payments. A negative or zero expense there (an unmatched refund) does not mark a period as paid or unusual and is not listed as a payment; it still lowers the category totals elsewhere.
- **Actual:** `schedule_payments` and `history` take every expense line of the category and property, so a negative expense is assigned to a period as a payment: the period shows paid or unusual with a lowered or negative amount.

### TST-074 (P2, BBB-099, BBB-114)

- **Found by:** owner, manual test of 0.2.2, 2026-12-06. A screenshot of a filtered dashboard says something untrue.
- **Expected:** the dashboard texts that name the year of the shown data ("Przychody 2026", "Wydatki 2026", "Bilans roku", "Wydatki według kategorii · 2026", the empty texts "... w 2026") follow the date range of the filters:
  - no date range (the whole year): as now;
  - exactly one whole calendar month: the month and year, e.g. "Przychody · grudzień 2026", "Wydatki · grudzień 2026", "Bilans · grudzień 2026" ("Income · December 2026", "Balance · December 2026"); the "średnio ... / mies." line is hidden, because it would repeat the total;
  - any other range: "Przychody w okresie", "Wydatki w okresie", "Bilans w okresie" ("Income in the period", "Expenses in the period", "Balance in the period"), and "w tym okresie" in the other texts; the chip already shows the dates.
  The year selector ("Rok 2026") and the top bar stay as they are. Both languages. Fits at 1280x650 and 960x640.
- **Actual:** with a date range of one month or a few days, the cards still say "Przychody 2026", "Wydatki 2026" and "Bilans roku".

### TST-075 (P2, BBB-045)

- **Found by:** tester, phase 6 batch, exe 3e7200e7, 2026-12-06, at 1280x650 and 960x640.
- **Steps:** a vehicle with costs in several months; open its page, "Koszty według kategorii".
- **Expected:** each month column has one short header ("sty", with the year under the first month of a year), as on the property page and in the mockup. The full month name is only for screen readers.
- **Actual:** under the short header the full name is shown too ("sty 2026 / Styczeń 2026", "lut / Luty 2026" ...), so the header row is three lines high. `src/routes/vehicles/[id]/+page.svelte` uses the class `visually-hidden`, which is not defined for this page.

### TST-076 (P3, BBB-121)

- **Found by:** tester, phase 6 batch, exe 3e7200e7, 2026-12-06.
- **Expected:** the "Eksport do Excela" dialog has its buttons in a footer at the bottom right (Anuluj, Eksportuj), as in the approved mockup and the other dialogs (for example "Oznacz jako zrobione").
- **Actual:** Anuluj and Eksportuj sit at the left, right under the date fields, with no footer.

### TST-077 (P2, BBB-099)

- **Found by:** tester, phase 6 batch, exe 3e7200e7, 2026-12-06. Also in 0.2.2 (since the first dashboard).
- **Steps:** an account opened in the current month; expenses only in earlier months; the Dashboard with the current month selected and no filters.
- **Expected:** the "Majątek netto" card and the end of the net worth chart use the month selected at the top when it is in the shown year (December for a past year, January for a future one), so the card matches the top bar for the current month. With a date filter, the existing rule for the range stays.
- **Actual:** the card and the chart stop at the last month with income or expenses (`lastIndex` in src/routes/+page.svelte). The card said 0 zł and "0 zł od początku roku", while the top bar said 17 980 zł.
- **Not changed:** the averages and totals still count the months with data.

### TST-082 (P2, BBB-051)

- **Found by:** tester, retest of BBB-051, 2026-12-13, exe b6ffc4f1, new profile in Polish.
- **Steps:** accounts, two investments, a property with a purchase price and two loans, but no income or expense yet; open Podsumowanie (month or year).
- **Expected:** the "Majątek netto" table and "Historia majątku netto" show (net worth 379 000 zł is known); only the income/expense charts wait for transactions.
- **Actual:** the whole lower area is replaced by "Dodaj pierwsze transakcje, a tutaj pojawią się wykresy.", so the net worth breakdown is hidden. After one expense it appears, with correct figures.

### TST-105 (P2, Inwestycje)

- **Found by:** client via owner, 0.5.0, 2026-12-29: 10 investment accounts were paired with investments, one cannot be.
- **Owner 2026-12-29:** the account has the type "Inwestycje" but is not offered in the "z konta inwestycyjnego" list at all; it may have expenses. Expenses do not affect the list. The list hides an account only when it is archived, already paired with an investment (also a sold or closed one, `assets.account_id`) or not of type "investment".
- **Cause:** not known yet; waiting for the client's checks. Owner 2026-12-29: on hold until the owner checks it herself on the client's data; likely a later version. Read in code: the "z konta inwestycyjnego" list (`InvestmentDialog.svelte:29`) shows only unarchived, unpaired accounts of type "investment"; saving (`investments.rs` `create_investment_in`) refuses with `asset_name_taken` when the investment name equals the name of any asset (property, vehicle, other investment, also archived), and with `investment_currency_mismatch`, `account_archived` or `investment_account_taken`.

### TST-104 (P2, Konta)

- **Found by:** client via owner (macOS), 0.5.0, 2026-12-29; read in code, the same on Windows.
- **Steps:** a profile with a base currency other than PLN (e.g. EUR); Konta > Kursy: add a currency that NBP publishes (e.g. PLN or USD) and no account uses; enter its rate and save; go to another page and back.
- **Expected:** the currency and its saved rate stay in the rates list.
- **Actual:** the row disappears (the rate is still stored and used in conversions, so the client re-adds it). `accounts/+page.svelte:127` lists a non-base currency only when an account uses it, it is in the page-local `added` list (lost on leaving the page) or it is not an NBP currency. A currency with a stored rate (`rate_date`) should stay listed.

### TST-103 (P3, Podsumowanie)

- **Found by:** client via owner, 0.5.0, 2026-12-22 ("chyba nie wszystkie kategorie są pokazane").
- **Cause (read in code):** `src/routes/+page.svelte:562` renders `expenseHeat.slice(0, 10)`, so only the 10 largest expense categories are shown and the rest disappear without a note. The income heat map shows all. Property, vehicle and trip categories are folded into "Nieruchomości", "Pojazdy" and "Podróże" without a property, vehicle or trip filter (by design, BBB-138/phase 12); categories with a net total of 0 or less in the window are left out (`categoryTotals`, `total > 0`).
- **Expected (owner 2026-12-22):** every expense category with spending in the shown months has a row (no top-10 cut). "Nieruchomości", "Pojazdy" and "Podróże" stay folded; their breakdown is on the module pages (BBB-163). Income categories are never folded (asset scopes are expense-only), so rent appears under its own income category; keep it so.

### TST-102 (P2, Nieruchomości)

- **Found by:** client via owner, 0.5.0, 2026-12-22.
- **Steps:** choose "Rok 2026" in the top bar period list; open Nieruchomości.
- **Expected (owner 2026-12-22):** the income, costs and result per property and in total are for the whole chosen period (the year; also the last 12 months), on the Properties list and on the single property page, consistent with Transactions and Podsumowanie. Update features.md "How the pages use it".
- **Actual:** the page uses only `app.month` (`properties/+page.svelte:66`, `property_month`), i.e. the month kept in the chosen year (December when it was last chosen), while the top bar shows the whole year. This matches the current spec (features.md "How the pages use it"), which the owner now changes.

### TST-101 (P3, tests)

- **Found by:** developer, full `cargo test` run on fix/0.5.1, 2026-12-22.
- **Actual:** `maintenance::restore::tests::a_failed_backup_stops_the_restore` failed once in a full run and passed alone and in the next full run. It blocks a backup file whose name contains a timestamp, so the result depends on timing.
- **Expected:** the test is deterministic (block the backup in a way that does not depend on the clock). Test-only change, no release needed.

### TST-100 (P3, Budżet)

- **Found by:** tester code review of 0.5.0; owner decision 2026-12-22.
- **Steps:** "Kino" has 200 zł spent this month; archive "Kino"; open Budżet for this month.
- **Expected (owner):** an archived category stays visible in the Budget table in every month where it has actual spending or a plan, with those amounts, so the table totals match Wydatki in Podsumowaniu. In months with no amounts it stays hidden.
- **Actual:** `budget_rows` (`commands.rs:2008`) filters `c.archived_at IS NULL`, so the 200 zł disappear from the table while `month_flow` still counts them (and its `planned` includes plans of archived categories).

### TST-099 (P3, code review 2026-12-22)

- **Found by:** tester code review of 0.5.0 (read in code).
- **Items:**
  - `TripCostDialog.svelte:80`: the "missing rate" message names the hidden currency selector instead of the account currency when "Z konta" is on.
  - `trips/settlement.rs:143` `split_value`: the rounding remainder goes to the first participant even with weight 0 (EUR 1.00 split 0/50/50 at 4.33 gives "Ja" -1). Give it to the largest weight.
  - `trips.rs:333`: `linked_count` also counts repayment bookings, so the delete confirmation shows one payment too many.
  - `commands.rs:360` currency `in_use` ignores `trip_costs` and `trip_settlements`; deleting a currency used only there shows a raw "FOREIGN KEY constraint failed" instead of `currency_in_use`.
  - `commands.rs:1024` `SearchText::matches` formats -150 as "-1.-50", so "1,50" does not find a -1,50 line.
- **Expected:** each behaves as described in the fix.

### TST-098 (P3, db.rs)

- **Found by:** tester code review of 0.5.0 (read in code).
- **Steps:** a profile with accounts, properties and vehicles but no transactions yet; open it with a version that upgrades the database.
- **Expected:** a `-before-NNNN` backup is written whenever the profile has any data (the same rule as the daily backup, accounts count).
- **Actual:** `backup_before_migration` (`db.rs:163`) skips the backup when there are no transactions.

### TST-097 (P3, performance)

- **Found by:** tester code review of 0.5.0, measured on a 20k-transaction copy of the schema.
- **Items:**
  - `account_balance` (`commands.rs:479`) filters `account_movements` with `m.account_id = a.id`, which stops SQLite pushing the filter into the view: 31 ms per call against 5 ms with `?1`. It is called several times per account in accounts, net worth, Środki and period summaries; `query_months` also recomputes the previous month for every month.
  - `budget_rows` (`commands.rs:2008`): the `matched` CTE is evaluated three times per category, about 1.6 s per month and 19 s for a year; `AS MATERIALIZED` gives 0.31 s with identical rows.
  - Missing indexes (new migration): `transaction_lines(to_account_id) WHERE to_account_id IS NOT NULL`, `refunds(excess_transaction_id)`, `refunds(trip_settlement_id)`, `trip_settlements(payment_transaction_id)`, `trip_settlements(excess_transaction_id)`.
  - `find_transactions` and `read_account_history` (`commands.rs:988, 1047`) and `read_refunds` (`refunds.rs:464`) load every transaction and query lines one transaction at a time.
  - `Sidebar.svelte:24` loads the whole bills board on every refresh only for the badge (twice on a property page); `Sidebar.svelte:48` re-syncs vehicle alerts on every navigation.
- **Expected:** same results, without the repeated work.

### TST-096 (P3, front end)

- **Found by:** tester code review of 0.5.0 (read in code).
- **Late responses:** budget (`budget/+page.svelte:22`), Konta i kursy (`accounts/+page.svelte:50`, which also rebuilds the rate inputs and wipes a rate being typed), vehicles list (`vehicles/+page.svelte:48`), comparison (`trips/compare/+page.svelte:36`) and the property bill schedules (`properties/[id]/+page.svelte:101`, month not checked) accept a response for an older month or selection. Month, KpiBar and bills already guard with `let current = true`.
- **Silent load errors:** loads with no error handling leave a blank page or old figures: vehicle page (`vehicles/[id]/+page.svelte:42, 60`), property pages, bills page, budget, accounts, `KpiBar.svelte:23` (old figures under a new period label), `QuickAdd.svelte:406` (empty lists), `settings/+page.svelte:76`, `switchProfile` (`app.svelte.ts:285`).
- **Expected:** a late response is ignored; a failed load shows the translated error.

### TST-095 (P2, NBP rates)

- **Found by:** tester code review of 0.5.0 (read in code).
- **Steps:** profile A (base PLN) starts and fetches NBP table A; the network is slow; the user switches to profile B (base EUR) before the answer arrives.
- **Expected:** the rates are written only to the profile that asked for them, and only if its base is PLN; the call has a timeout like `nbp.rs` (15 s).
- **Actual:** `fetch_nbp_rates` (`maintenance.rs:415`) checks the base, calls the network with no timeout and no lock, then writes through a second `with_conn` into whichever profile is active, checking only `is_base = 0`. Profile B gets PLN-based rates stored as rates to EUR.

### TST-094 (P2, trip repayments)

- **Found by:** tester code review of 0.5.0 (read in code).
- **Steps:** record a trip repayment "Ja → Ola" 300 zł "Z konta"; on that expense in Transakcje record a refund of 100 zł; then edit the repayment.
- **Expected:** a repayment booking is locked like the other repayment entries: no refund can be recorded on it (and its line cannot be detached from the trip).
- **Actual:** `add_refund_in` (`refunds.rs:184`) does not check `booked_transaction`; editing the repayment deletes the booking with its refunds (`settlement.rs:412`), so the 100 zł refund and its excess income disappear without undo. `trips/links.rs:109` detach has the same gap.

### TST-093 (P2, trip settlement)

- **Found by:** tester code review of 0.5.0 (read in code).
- **Steps:** a trip with Ja, Ola, Kuba, Ewa; a 300 zł museum cost split to Ola only (paid by Ja); edit the trip and remove Ola.
- **Expected:** the removal is refused while Ola has a share in any cost (like `participant_has_costs` for payers), or the app asks what to do with those costs.
- **Actual:** `save_participants` (`settlement.rs:108`) clears the amounts and deletes Ola with her share rows; the cost has no shares left and is split equally among the other three (100 each), so the settlement changes silently.

### TST-092 (P2, keyboard)

- **Found by:** tester code review of 0.5.0 (read in code, `+layout.svelte:65`).
- **Steps:** open a trip, "Dodaj koszt", click a category chip, press N; type an amount in Quick add and press Enter (or press Esc).
- **Expected:** "N" does nothing while any dialog is open.
- **Actual:** the shortcut only checks Quick add, refunds, help and confirm (`transactionDialogOpen()`), so Quick add opens over the trip dialog; both dialogs listen on the window, so Enter saves in both and Esc closes both. The same applies to the other trip dialogs and the property and vehicle page dialogs.

### TST-091 (P3, Settings > Moduły)

- **Found by:** owner, 0.5.0, 2026-12-22.
- **Steps:** Ustawienia > Aplikacja > Moduły.
- **Expected:** only modules that exist are listed. "Cele" (Goals, phase 8, v0.7.0) is hidden until it is built; the setting key `module_goals` and any stored value stay untouched.
- **Actual:** "Cele" is listed as a module in preparation.

### TST-090 (P3, sidebar)

- **Found by:** owner, 0.5.0, 2026-12-22.
- **Steps:** turn on every module (Budżet, Nieruchomości, Pojazdy, Inwestycje, Podróże) and look at the sidebar at 1280x650 and 960x640.
- **Expected:** the "Dodaj" button and the menu items keep their normal size; when the items do not fit, the menu scrolls.
- **Actual:** the "Dodaj" button gets smaller to make room for the menu items.

### TST-089 (P3, BBB-140)

- **Found by:** owner, manual test of the 0.5.0 RC (4a6363ed), 2026-12-22.
- **Steps:** a trip where "Ja" owes someone; Rozliczenie, "Zapisz zwrot" on the row "Ja → Kuba".
- **Expected:** the account switch says "Z konta" ("From an account") when Ja pays, and "Na konto" ("To an account") only when someone pays Ja; the account field label follows. It also follows a change of the "Kto oddaje" / "Komu" selects inside the dialog.
- **Actual:** the switch always says "Na konto".

### TST-088 (P2, refunds)

- **Found by:** owner, 0.4.2, 2026-12-21; confirmed by the tester in the code (`refund_above_left` in `src-tauri/src/refunds.rs`, `import.refund.left_too_low` in `BankImportRefund.svelte`).
- **Steps:** an expense of 100,00 zł; in the bank import review, mark an incoming 120,00 zł as its refund, or record a manual refund of 120,00 zł on it.
- **Expected:** the refund can be larger than what is left of the purchase, for example when someone pays back more out of gratitude or rounds up. The part up to what is left is the refund and lowers the expense. The difference is recorded as income in a general "Inne" income category (no category choice needed).
- **Actual:** the import does not offer the purchase as a refund target ("left too low"), and the manual refund is refused with "refund_above_left".
- **Fix:** the part up to what is left is the refund; the excess is an income in the general "Inne przychody" category (the BBB-140 rule), linked by `refunds.excess_transaction_id` (migration 0021), locked, and removed with the refund, the purchase or the bank import undo. The import offers any purchase with something left.

### TST-087 (P2, BBB-131)

- **Found by:** tester, retest of the 0.4.2 batch, 2026-12-20, debug build of c76dc7c, new Polish profile at 960x640, modules Budżet, Nieruchomości, Pojazdy and Inwestycje on.
- **Steps:** Podsumowanie with net worth 507 701 zł, Środki 42 701 zł, income 8000 zł, expenses 1200 zł.
- **Expected:** full amounts in the top bar ("507 701 zł", "8000 zł"). The short form ("132,1 mln zł") is only a fallback for amounts that cannot fit in any layout. Wrapping the bar to two rows, as before 0.4.2, is fine.
- **Actual:** every top bar amount is shortened ("507,7 tys. zł", "8 tys. zł", "1,2 tys. zł", "+6,8 tys. zł"), and the bar still takes two rows. At 1280x650 the amounts are full.

### TST-086 (P3, property page)

- **Found by:** owner, 0.4.1, 2026-12-19; confirmed by the tester on a new profile.
- **Steps:** open an own-use or a rental property at 1280x650 and scroll to "Nakłady inwestycyjne".
- **Expected:** the two cards "Nakłady inwestycyjne" and "Porównanie kosztów" fill the row width, like the cards above.
- **Actual:** both cards sit at the left and about a third of the row is empty on the right. At 960x640 they already fill the width.

### TST-085 (P2, Quick add)

- **Found by:** owner, 0.4.0, 2026-12-19.
- **Steps:** Quick add, type at least 2 letters of a description that matches earlier transactions, do not pick a suggestion; click elsewhere in the dialog or move to another field (Category).
- **Expected:** the suggestion list closes when the description field loses focus, on a click outside the list and on Esc (Esc closes only the list, not the dialog); the category field can be used.
- **Actual:** the list stays open over the fields below it, so the category cannot be set. In QuickAdd.svelte the list is cleared only by picking a suggestion, by reset or by a description shorter than 2 characters.

### TST-084 (P3, BBB-129)

- **Found by:** tester, check of BBB-129, 2026-12-13, debug build of 43eed57, new profile in Polish, at 1280x650 and 960x640.
- **Steps:** property detail page scrolled to the top; move focus with the keyboard to the "?" next to "Nakłady inwestycyjne" (below the fold). The same with the bill form "?" buttons in a scrolled dialog and the "?" next to "Kategorie nieruchomości" and "Typy nieruchomości" in Ustawienia > Finanse.
- **Expected:** the page scrolls to the button and the tip shows, as it does with the mouse.
- **Actual:** the page scrolls to the button but no tip appears. Focusing scrolls the page, and the scroll listener in HelpTip hides the tip that has just opened. If the button is already in view, the tip shows and stays inside the window.

### TST-083 (P3, BBB-051)

- **Found by:** tester, same run.
- **Steps:** Podsumowanie at 960x640 with the Budżet and Inwestycje modules on, period "Rok 2026"; and at 1280x650 with "Rok 2026" on 13.12.2026.
- **Expected:** card labels on one line as in the accepted mockup ("Przychody 2026", "Majątek netto", "Zainwestowano" not touching the card edge); the table date is not in the future ("na 13.12.2026" for the current year or month).
- **Actual:** at 960 "Przychody 2026", "Wydatki 2026" and "Majątek netto" wrap to two lines and "Zainwestowano" reaches the card edge; the table says "na 31.12.2026". Use the earlier of the period end and today for the date.

### TST-081 (P2, BBB-122)

- **Found by:** tester, retest of BBB-122, 2026-12-13, exe 0e6e2dc3, new profile in Polish.
- **Steps:** an investment bought for 10 000 zł a month ago; "Aktualizuj wartość" today to 10 500 zł; then a 1 000 zł expense dated today is changed to a transfer to that investment (point 8), the same as a "Dokup" dated today.
- **Expected:** the value is 11 500 zł (the valuation plus the later buy), net worth is unchanged by the conversion, and the gain stays +700 zł (+3,9% on the list summary).
- **Actual:** the value stays 10 500 zł, net worth drops by 1 000 zł (100 700 -> 99 700 relative to before the expense), and the list summary turns to -1,6%. The rule "latest valuation + transfers after it" compares dates only, so a transfer on the valuation date is never counted.
- **Fix idea:** order by date and then by entry order (id), so a transfer entered after the valuation on the same day counts. Rust test for both orders on one day, and the net worth card equal to the summary.

### TST-080 (P3, BBB-049, BBB-128)

- **Found by:** tester, retest of phase 7 batch 2, 2026-12-13, exe fe185beb, new profile in Polish.
- **Steps:** forgive part of a borrowed loan and all of a lent loan, and add a property paid from an account; open Transakcje.
- **Expected:** these entries are neutral (owner 2026-12-12: neither expense nor income). They are not counted in the "Wydatki · N" and "Przychody · N" chips and not listed under those filters; they show under "Wszystkie" only.
- **Actual:** the chips read "Wydatki · 2" (purchase and the lent forgiveness) and "Przychody · 1" (the borrowed forgiveness), with no real expense or income in the month, and the rows are listed under those filters. The totals line correctly leaves them out.

### TST-079 (P2, BBB-125)

- **Found by:** tester, retest of phase 7 batch 1, 2026-12-13, exe a44ac643, new profile in Polish.
- **Steps:** set the window to 960x640 and open any page (Podsumowanie, Transakcje > Importuj z pliku), with the period "Rok 2026" or a month; with or without the Budżet module.
- **Expected:** the top bar stays one row at 960x640, as at 1280x650; no KPI moves to a second line.
- **Actual:** "Stopa oszczędności" (and "Zostało w budżecie" with the Budżet module on) wraps to a second row and the bar grows to about 125 px, taking space from every page. The new period select with its arrows is wider than the old month label.
- **Fix idea:** a narrower select at widths below 1280 px or a compact KPI layout; the developer chooses. Add a 960x640 check to the existing KPI-06 layout test (one row, bar height unchanged).

### TST-078 (P2, BBB-115)

- **Found by:** developer session, code read during the phase 7 analysis, 2026-12-12. Confirmed by the tester in `src-tauri/src/analysis_export.rs` (transactions_sheet).
- **Steps:** a property sold in the export range (the sale is an income with no lines, ADR-0020); export to Excel and sum the Transactions sheet's dashboard amount column.
- **Expected:** the sale has no value in that column, as it does not count on the Dashboard; the column sums to the Dashboard totals.
- **Actual:** the flag `t.kind <> 'transfer' AND l.to_account_id IS NULL` is true when the LEFT JOIN finds no line, so the sale gets a value and the column overstates income.
- **Fix:** add `l.id IS NOT NULL` to the flag, with a Rust test for a property sale.
### TST-032, round 4

- **Owner:** the toasts should be on the right, not on the left. The left side was the developer's choice in batch E, accepted by the tester; the owner did not ask for it.
- **Expected:** toasts are in the bottom right corner. They still stay above dialogs, do not move between layers and disappear after 4 seconds.
- **With a dialog open (tester's decision 2026-11-30, for the owner to judge):** one stack, always at the right edge. It moves only up, and only when it would otherwise cover a footer button of the top dialog. It does not come back down while any toast is visible; with no toasts left, the next one starts in the corner. With confirmations and dialogs up to 560 px wide it stays in the corner. One or two ordinary toasts do not cover Close or the error either. Clicks go through a toast, except on its own buttons. This is the one exception to the rule that a toast never moves when a dialog opens or closes.

- **After the first E2E run (tester's decisions 2026-11-30, for the owner to judge):**
  - Quick add and the refund dialogs: the stack is placed against the first loaded layout. Before this, the empty dialog of the first 1-2 frames could push the stack too high, and it stayed there, over Close.
  - After a backup and a CSV export, the toast shows only the file name. "Otwórz folder" is next to both in Settings.
  - Accepted: rare long messages, three or more toasts, and "Cofnij" over another control. The list is in features.md (Notifications).

### BBB-101, round 4

Owner's remarks:

- **One line per refund.** A refund never covers several lines. This replaces the rule "an amount is given per line". Several refunds of one purchase are still allowed.
- **Sum:** the refund sum is the total of the account amounts. The user never has to add them up.
- **Columns:** left = data of the purchase, read-only; right = data of the refund, editable. The left side has separate read-only text fields (not values joined with "·") and the refund sum, also read-only. The name is shown once. The headings "Zakup" and "Pozycje" are removed.
- **Accounts:** "Konta" directly above "Konto" is one heading too many; only "Konto" stays.
- **Edit form:** the "Zwrot" button lines up with the first row of the right column, so the next rows line up as in the add form. Only if that is impossible, the button takes the full width.

Tester's defaults (the owner can change them):

- **Split purchase:** the right column has one required list, "Kategoria do zwrotu", with the lines that still have something left. It is chosen automatically when only one such line is left; otherwise nothing is chosen at first. A purchase without a split has no list. A whole split is refunded with one refund per line.
- **Left fields:** name, purchase date, purchase amount, category and property (only without a split, and property only when it is set and the module is on), what is left to refund (of the chosen line) and the refund sum.
- **Amounts:** with one account the amount starts as everything that is left and can be edited. A new account starts empty. A sum above what is left gives an error. "Całość" and "Do przypisania" are removed, because they are no longer needed.
- **Details:** the same two columns, all read-only, with the category (and property) of the refund on the right for a split.
- **Backend:** a request has one line, and its refund amount is the sum of the payouts. Migration 0010 and its tables do not change, because the owner's test profile is already at version 10.

## Open questions for the owner

Questions that block a ticket while the owner is away. The ticket waits; the rest goes on.

- Phase 7 (2026-12-12, details in `docs/analysis/phase7-net-worth.md`, sections 10 and 12): point 8, marking an already imported expense as an investment purchase later. The mockups will propose "Przelew na" in the transaction edit dialog (turning the expense into a transfer to the investment's account).

## Ideas (not planned yet)

- Sync between family members' computers.
- Shared household budget across several people.
- Attachments (receipt photos, invoices) on transactions.
- Meter readings for utilities (open question 1).
- From the bills mockup, kept as tasks for later (owner, 2026-11-29: "na razie nie"): a bill warning on the properties list rows; a "not applicable" button in each row of the bills board; a side schedule editor on the board ("Oczekuj nowego rachunku").
- BBB-056 Tags (dropped from phase 8 by the owner, 2026-12-12): free tags on transactions, filter and totals by tag.
- BBB-057 Reports (dropped from phase 8 by the owner, 2026-12-12): year over year, category drill-down, custom date range.
- BBB-058 Forecast (dropped from phase 8 by the owner, 2026-12-12): expected balance for the coming months from recurring transactions and bill schedules.
- BBB-050 Leasing contracts (moved out of phase 7 by the owner, 2026-12-12; analysis kept in `docs/analysis/phase7-net-worth.md`, section 13): contract on a vehicle (instalment, count, start, buyout), instalments as a recurring expense, remaining obligation on the vehicle page and in net worth; the fix for ended contracts in `net_worth` goes with it.
- BBB-052 Net worth change breakdown (dropped from phase 7 by the owner, 2026-12-12): the monthly change split into result, capital outlays, value changes, exchange rates and other.
- Zero-decimal currencies (JPY, KRW and others) are stored and shown with two decimals like every currency; show and enter them without decimals (BBB-082 follow-up, 2026-11-29).
