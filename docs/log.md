# Log of agreements

## 2026-11-27 (session 1)

- **Excel analysis.** Analysed the empty template (version 3): sheets, formulas, charts, bugs. Result: [analysis/excel-v3.md](analysis/excel-v3.md).
- **Technology.** Chose Tauri 2 + Svelte/TypeScript + SQLite ([ADR-0001](decisions/ADR-0001-stack.md)).
- **Data model.** One transactions table instead of monthly sheets; opening and closing balances are computed ([ADR-0002](decisions/ADR-0002-single-transactions-table.md)). Exchange rates kept with history and stored on each transaction ([ADR-0003](decisions/ADR-0003-exchange-rate-history.md)).
- **v1 scope.** All proposed features go into the first version:
  - quick add with suggestions,
  - recurring transactions,
  - copying the budget from the previous month,
  - CSV import with categorisation rules,
  - NBP exchange rates,
  - subcategories and tags,
  - search and filters,
  - savings goals,
  - net-worth chart and year-over-year comparison,
  - backups,
  - CSV/Excel export,
  - import of the existing Excel file.
- **No password and no encryption** ([ADR-0004](decisions/ADR-0004-no-encryption.md)).
- **UI.**
  - Charts and analyses live in a separate view: the analytics Dashboard.
  - A bar with the key values (KPI) is always visible on every screen.
- **Spender tracking removed.** The feature was dropped in later fixes to the Excel file ([ADR-0005](decisions/ADR-0005-no-spender-tracking.md)).
- **Excel import.** The owner will provide a real, anonymised file. Her version contains fixes compared with template v3, so the importer will be designed from that file.
- **Repository.** Created the `home-budget` repository on GitHub. Documentation is kept in `docs/`.
- **Mockups.** Started the mockups: 3 visual directions, screens and an app diagram ([design/mockups.md](design/mockups.md)).

## 2026-11-27 (session 2)

- **Project language.** English for file and directory names, code, commits and all documentation. Polish only for UI strings, kept in a single locale file. Docs translated and renamed accordingly.
- **Visual direction.** Direction A "Sage" (Szałwia) chosen. Front-end mockups accepted without changes ([design/mockups.md](design/mockups.md)).
- **Tooling.** Node.js LTS, Rust (rustup) and MSVC Build Tools are being installed on the dev machine. End users need nothing besides the app installer.
- **Excel import postponed.** The real anonymised Excel will not be delivered in this phase. "Import old Excel" stays in the UI as a disabled button with the tooltip "Do dorobienia" ("Coming soon").
- **App name.** To be decided; candidates under discussion.
- **Project CLAUDE.md.** Added locally and excluded from git via `.gitignore`.
- **New requirements from the client** (persona: a client who owns 5 properties and 2 cars):
  - per-property and per-vehicle control of bills (gas, electricity, rent, internet, insurance, fuel) and of income from each property;
  - a single kind of transfer between own accounts instead of the "Savings" and "Investment" transfer types, and a special treatment for outlays such as buying a TV for a rented flat (not consumption, not a transferable asset);
  - an equity panel with valuable possessions (house, flat, vehicle, gold) that are part of net worth;
  - categories, accounts and assets must be renamable at any time; income categories must be editable in Settings.
- **Proposals for the above** recorded as `Proposed` ADRs, awaiting approval: [ADR-0006](decisions/ADR-0006-transaction-kinds-and-expense-classes.md), [ADR-0007](decisions/ADR-0007-transaction-splits.md), [ADR-0008](decisions/ADR-0008-tracked-assets.md), [ADR-0009](decisions/ADR-0009-savings-as-outcome-and-goals.md), [ADR-0010](decisions/ADR-0010-net-worth.md), [ADR-0011](decisions/ADR-0011-editable-names.md).

## 2026-11-27 (session 3)

- **Languages.** UI in Polish by default with a switch to English in Settings. Every UI string is written in both languages from day one; user data is not translated ([ADR-0012](decisions/ADR-0012-i18n.md)). This replaces the earlier "Polish UI strings in a single locale file" note.
- **Platforms.** Windows (the owner, the client) and macOS (3 family members on MacBooks). Release builds on GitHub Actions: `.msi`/`.exe` and a universal `.dmg`. Unsigned for now; first-launch warning on both systems. Each computer keeps its own database, no sync ([ADR-0013](decisions/ADR-0013-platforms-and-distribution.md)).
- **ADR-0006 to ADR-0011 accepted**, with the owner's two concerns addressed: the app must not get harder for users without properties, and savings/goals must stay user-friendly.
- **Simple by default** ([ADR-0014](decisions/ADR-0014-simple-by-default.md)):
  - asset tracking is a Settings toggle, off by default; the asset field appears only after the first asset exists;
  - asset roles: `own_use` (home you live in, bills are ordinary operating costs for comparison), `rental`, `vehicle`;
  - expense class set once on the category, never per transaction;
  - splitting hidden behind a "Split" link;
  - goals and bill schedules optional; the savings rate works without goals.
- **Tooling.** Node.js LTS and Rust installed on the dev machine; MSVC Build Tools installation in progress.

## 2026-11-27 (session 4)

- **Tooling ready.** Node.js 26.13, npm 11.20, Rust 1.100 and Visual Studio 2022 Build Tools (MSVC) installed; a test Rust program compiled and ran.
- **Liabilities in v1** (open question resolved):
  - bank credits and mortgages: **not needed**;
  - leasing: **needed**;
  - personal loans in **both directions**: needed. The owner used to model money lent to someone as a separate account and record repayments as transfers. Money she owes is not recorded anywhere today.
  
  Proposal: [ADR-0015](decisions/ADR-0015-loans-and-leasing.md) (Proposed).
- **Vehicles module** wanted: monitoring costs per vehicle, including fuel. This is monitoring, not investment. Proposal: [ADR-0016](decisions/ADR-0016-vehicles-module.md) (Proposed).
- **Modules.** Advanced features grouped into Settings modules, all off by default: Properties, Vehicles, Loans and leasing, Goals ([ADR-0014](decisions/ADR-0014-simple-by-default.md) amended).
- **App name.** The candidate list below was re-sent to the owner in chat, unchanged. Still open.

### Open: app name

None of the first candidates were accepted. New candidates based on the owner's Jack Russell terrier Odi (Odyseusz):

- **Odi**: works in both languages (recommended);
- **Aport** (PL): the "fetch!" command;
- **Odyseja** (PL): the journey with your money;
- **Odi's Den** (EN);
- **Good Boy Budget** (EN);
- **Fetch** (EN): note that a "Fetch Rewards" app already exists.

## 2026-11-27 (session 5)

- **App name decided: "Bad Boy Budget"** (resolves "Open: app name" above). Written without an apostrophe: the compound noun works as a modifier and keeps the alliteration. The possessive "Bad Boy's Budget" was considered and rejected. The repository stays `home-budget` ([ADR-0017](decisions/ADR-0017-app-name-and-logo.md)).
- **Logo.** Odi, the owner's Jack Russell terrier, in black sunglasses: a flat vector in a sage circle. Files in `assets/logo/` (`odi-mark.svg`, `odi-mark-1024.png`); app icons generated from it with `tauri icon`.
- **Liabilities are in v1:** borrowed loans and leasing. [ADR-0015](decisions/ADR-0015-loans-and-leasing.md) and [ADR-0016](decisions/ADR-0016-vehicles-module.md) accepted.
- **Milestone 1 (foundation) implemented** ([ADR-0018](decisions/ADR-0018-implementation-architecture.md)):
  - stack: Tauri 2 + SvelteKit (Svelte 5, static adapter) + `rusqlite` with bundled SQLite;
  - full v1 schema in `src-tauri/migrations/0001_initial.sql`, versioned with `PRAGMA user_version`;
  - calculation logic in the SQL views `account_movements` and `line_values`; commands in `src-tauri/src/commands.rs`;
  - Rust unit tests (5 passing): balances, FX transfer with the historical rate, transfer neutrality and validation, leasing in net worth, month helpers;
  - screens:
    - welcome: the language choice seeds the default categories in that language;
    - dashboard;
    - month: list, filters, search, budget sidebar, account opening and closing balances;
    - budget: plan per category, copy the previous month, set from averages;
    - accounts and rates: manual rates; loan accounts when the Loans module is on;
    - import: placeholder, "coming soon";
    - settings: language, theme, modules, categories (rename, class operating/capital, archive, delete unused, merge);
  - quick-add dialog: `N` shortcut, Enter / Ctrl+Enter, suggestions from past descriptions, remembers the last account;
  - KPI bar on every screen; light, dark and system theme;
  - Manrope bundled locally (`@fontsource-variable/manrope`), so the app works offline.
- **Not built yet (next milestones):**
  - NBP rates fetch;
  - CSV import;
  - backups and export;
  - recurring transactions;
  - splits UI;
  - Properties, Vehicles and Goals modules UI;
  - leasing contracts UI;
  - bill schedules;
  - Excel import (disabled, tooltip "Do dorobienia" / "Coming soon");
  - GitHub Actions release builds.

## 2026-11-28 (session 6)

- **First manual test (owner).** Two bugs reported and fixed: broken characters in the module hints in Settings (a file had been re-encoded by a PowerShell edit; only one string was affected) and amount fields accepting letters (now an input mask: digits and one decimal separator, 2 decimals for amounts, 6 for rates). Committed locally as milestone 1 (`docs: ...`, `feat: ...`), not pushed.
- **CSV import on hold.** The owner will provide sample formats from the banks that matter before this module is built.
- **Milestone 2 (everyday use) implemented:** recurring transactions (rules stored as a transaction template; due dates computed from start date, frequency and interval, clamped to month end; automatic or confirmed in the Month view), split lines in the quick-add dialog, NBP table A rates (button and optional automatic fetch on start), daily automatic backups with restore (`VACUUM INTO`, files in Documents/Bad Boy Budget/backups, keep 30), CSV export of transactions, GitHub Actions release workflow for Windows and macOS. New Rust modules: `dates.rs`, `recurring.rs`, `maintenance.rs`; 8 unit tests.
- **Next:** manual test of milestone 2 by the owner; then modules (Properties, Vehicles, Loans and leasing, Goals) and bill control.
- **Versioning.** Milestone 1 = version 0.0.1, milestone 2 = version 0.0.2 (owner's decision). The version is kept in `package.json`, `src-tauri/tauri.conf.json` and `src-tauri/Cargo.toml` (bump all three) and shown under the logo in the sidebar. A user-facing version history is kept in Polish in `docs/version-history.txt` (an explicit exception to the English-docs rule, requested by the owner); update it with every version.
- **Backlog and commit keys.** Development plan with phases and tickets in `docs/backlog.md`: features and tasks `BBB-NNN`, bugs found in testing `TST-NNN`; completed work numbered retroactively (BBB-001 to BBB-022, TST-001, TST-002). Commits use Conventional Commits with the key as scope, e.g. `feat(BBB-030): ...`, `fix(TST-003): ...`. Phase order agreed as proposed: stabilisation (0.0.3), assets and properties (0.1.0), bills control (0.2.0), vehicles (0.3.0), loans/leasing/net worth (0.4.0), goals and reporting (0.5.0), imports (0.6.0), release (1.0.0).
- **v0.0.2 committed** as `a8030b8` (owner's approval); BBB-016 to BBB-022 stay "In test" until the owner's manual test.
- **No branches** for now (single developer); commits go directly to main.
- **Working mode:** the main session acts as the "mother process" and delegates each phase task or bug to a subagent.
- **Phase order confirmed** as in `backlog.md`.
- **New backlog items:** BBB-068 Profiles and BBB-069 Profile export, import and delete (phase 3); BBB-070 Valuation history and capital gains/losses (phase 7, extends BBB-033 and BBB-053).
- **Profiles storage:** one SQLite file per profile with a JSON registry outside the databases ([ADR-0019](decisions/ADR-0019-profiles.md)).
- **Backlog board:** `docs/backlog.html` generated from `docs/backlog.md` by `scripts/backlog_board.py` (Kanban by status, phases roadmap, filters); regenerate after every backlog edit.
- **Commit permission.** The owner gave standing permission to commit per ticket (`BBB-NNN` / `TST-NNN`). Pushing still needs explicit approval each time.
- **Phase 3 waits** for the owner's testing agent, which is testing phases 0-2 and writing end-to-end tests for the existing features.
- **Agent roles** (`docs/process/agents.md`): developer subagents implement tickets with unit tests. A different subagent writes the end-to-end tests for each ticket, deriving cases from the documentation first and reading the code only second. The tester owns `docs/testing/` and the Playwright setup.

## 2026-11-28 (test run)

- **Test plan** for v0.0.2 with regression of phase 1: [testing/test-plan.md](testing/test-plan.md) (test cases per area, suspected defects from the code review, open questions Q-01 to Q-07).
- **E2E tests** with Playwright in `e2e/`, driving the real app (debug build) through WebView2 over CDP. Each test starts the app on an empty temporary folder set by the new `BBB_DATA_DIR` environment variable (database, backups and export), so the owner's data is never touched. Commands: `npm run build:e2e`, `npm run test:e2e`. From now on new E2E tests are written by the developing agent together with each feature or fix; `BBB_DATA_DIR` must keep working (also after profiles, BBB-068).
- **Result:** 33 E2E tests, 27 passed; 6 bugs confirmed and logged as TST-003 to TST-008 (each has a failing E2E test).
- **Statuses:** phase 0 confirmed Done. Phase 1 back to In test (BBB-010, BBB-011, BBB-012, BBB-014 have bugs). Phase 2: BBB-017, BBB-018, BBB-022 Done; BBB-016 In test (TST-003, TST-004); BBB-019, BBB-020 wait for manual checks; BBB-021 waits for the first push.
- **Tester skill** `.claude/skills/test-ticket` describes how to test one ticket, one bug or a whole phase and record the result.


## 2026-11-28 (TST-003)

- **Recurring occurrences fix:** confirming or skipping a pending recurring item no longer drops older ones. New table `recurring_occurrences` (migration 0002) records each handled date (`created` / `skipped`, with the generated transaction). Pending = due dates after `recurring_rules.last_generated` and not recorded; `last_generated` stays as the watermark and advances only over a contiguous run of handled dates. Automatic rules record their generated dates the same way.

## 2026-11-28 (TST-004)

- **Categories used by recurring rules:** a category referenced by a recurring rule template counts as used. `delete_category` refuses it with `category_in_use`; `list_categories` returns a separate `rules` count and Settings offers Archive/Merge instead of Delete when `usage` or `rules` is above 0. `merge_category` rewrites the template category ids to the target ([ADR-0011](decisions/ADR-0011-editable-names.md)).
- **Broken rules no longer hide the list:** a rule whose category or account no longer exists is listed with an empty name (account currency falls back to the base currency) instead of failing `list_recurring` and `pending_recurring`.
- **Load errors are shown:** Settings > Recurring transactions and the Month "To confirm" box show the translated error when loading fails; an error from the automatic generation at startup is shown in the Month "To confirm" box.

## 2026-11-28 (TST-005)

- **Rate kept on edit:** updating a transaction keeps its stored `rate_to_base` unless the date or the account (and therefore its currency) changed. Changing only the description, category, amount, lines or transfer target keeps the original rate; changing the date or account recaptures the rate for the new date and currency, failing with `missing_rate` if none exists. Creating a transaction is unchanged ([ADR-0003](decisions/ADR-0003-exchange-rate-history.md), amendment 2026-11-28).


## 2026-11-28 (TST-009)

- **Compact quick-add dialog:** the dialog is a flex column limited to the window height (16 px margin) with a fixed header (title, close) and footer (shortcut hint, buttons) and a scrolling middle; only the middle scrolls when the window is too low (e.g. 3+ split lines at 960x640). Amount field 32 px, gaps 12 px, account (or from/to accounts), date and Repeat in one row; for a transfer between currencies the target amount and the implied rate sit next to Repeat. "Other categories" is a pill-shaped select in the chip row (up to 8 most used categories as chips). The "Add automatically" hint sits next to the checkbox. Keyboard hint shortened (pl/en) and repeated as button tooltips. The description suggestions list is positioned over the dialog (fixed), opening upwards when there is no room below, so it is never clipped. Measured dialog height: expense 509 px (was 712), transfer between currencies 501 px (was 662) at both 1360x880 and 960x640; expense with 3 split lines and Repeat 641 px at 1360x880 (was 756), and at 960x640 the dialog takes 608 px with only the middle scrolling (474 of 507 px visible), Save always visible.

## 2026-11-28 (TST-008)

- **Budget overwrite confirmation:** "Copy plan from previous month" leaves the current plan untouched and shows "Previous month has no plan" when the previous month has no planned values; `copy_budget` refuses such a copy with `nothing_to_copy` for any caller. When the current month already has a plan (any category with a planned value), copying and "Set from averages" ask for confirmation naming the month(s) before overwriting; an empty current plan is filled without asking.

## 2026-11-28 (TST-006)

- **Planned-only categories:** `list_categories` also returns `plans` (number of budget plan rows referencing the category). Settings offers Delete only when a category has no transaction lines, no budget plans and no recurring rule templates; otherwise Archive and Merge, as for categories with transactions (merge keeps dropping the source category's plans). The usage label adds " · plan" / " · recurring" (pl: " · plan" / " · cykliczna") when the category has no lines but is used by a plan or a rule.

## 2026-11-28 (TST-007)

- **Unique account names:** `create_account` and `update_account` refuse a name that another account already has, compared after trimming and ignoring case (e.g. "PKO" and " pko "), with the error code `account_name_taken` ("An account with this name already exists." / "Konto o tej nazwie już istnieje."). Renaming an account to its own name (in any case) still works. The `UNIQUE` constraint on `accounts.name` stays as the last line of defence and its violation is mapped to the same code. Other user-facing `UNIQUE` constraints need no change: budget plans delete the existing row before inserting, tags are not used yet, categories have no `UNIQUE` constraint.

## 2026-11-28 (BBB-071)

- **Success toasts:** one shared toast store (`src/lib/toast.svelte.ts`: `toast.success`, `toast.info`, `toast.error`, optional `action: { label, run }` for undo in BBB-026) and one `Toasts` component rendered once in the layout, bottom-right above dialogs, newest on top, at most 3 visible. Success and info toasts close after about 4 s (`role="status"`); errors stay until closed (`role="alert"`, close button "Zamknij" / "Close"). Sage styling: surface background, line border, coloured left edge and icon (accent for success, muted for info, expense colour for error), works in both themes; width capped at 380 px so at the default window size it does not reach the centred quick-add dialog. Used for backup made, backup restored, CSV exported (file path), NBP rates fetched (date), settings saved (language, theme, module toggles, NBP auto toggle, category rename and expense class change: "Zapisano ustawienia" / "Settings saved"), budget plan copied, "Previous month has no plan" (info), account saved; errors from these actions and from other Settings, Budget and exchange-rate actions go to error toasts. The inline message lines in Settings (backups, export, page error), Accounts (NBP message, page error) and Budget (page error) are removed; validation errors inside dialogs stay inline.
- **Toasts and dialogs (test finding):** at 960x640 two stacked bottom-right toasts covered the quick-add footer. While a modal dialog is open (quick-add, account editor) the stack is now rendered inside the dialog's scrim, top-right above the dialog in normal flow (`Toasts docked`, the layout's fixed stack hides meanwhile); the scrim is a column and the dialog shrinks with its body scrolling, so toasts can never overlap Save, Save and add another, Delete or close. Without a dialog the stack stays bottom-right; look, limit of 3, roles and timing unchanged.

## 2026-11-28 (retest)

- **Bug round closed.** Tester retest of TST-003 to TST-009 and BBB-071 at commit `9ec9897`: unit 25/25, E2E 42/42 (run in batches because of low memory), upgrade of a copy of the owner's 0.0.2 database to migration 0002 without errors. All moved to Done, with BBB-030; phase 1 Done again; phase 2 waits only for BBB-021 (first push, owner). Details in [testing/test-plan.md](testing/test-plan.md).
- **Working agreement between sessions:** only one session builds or runs E2E at a time (shared debug exe and CDP port 9333); E2E runs one spec file per command.
- **BBB-023 moved to phase 10** (owner, 2026-11-28): no Mac testers available now, so the first push, tagged release and macOS install wait for the release phase.

## 2026-11-28 (TST-010)

- **Window fits the work area on start:** `tauri.conf.json` keeps 1360x880 as the desired size and 960x640 as the minimum, but the main window is created hidden (`"visible": false`). In `setup` (`fit_main_window` in `src-tauri/src/lib.rs`) the app reads the current monitor's work area (`Monitor::work_area()`, physical px, so the taskbar is excluded), converts it to logical px with the monitor's `scale_factor`, subtracts the window frame (outer minus inner size) and a 16 px margin, and sets the content size to the desired size clamped to that, never below the minimum. The window is then centred in the work area and shown, so there is no visible jump. If the work area cannot hold the minimum size plus the frame, the window is maximized instead (the restored size is still the clamped one, centred). On the owner's screen (1920x1080 at 150%, work area 1280x672 logical) 640 + the 37 px title bar and borders does not fit, so the app starts maximized: content 1280x650 at y=23, bottom at the work area edge. With a smaller minimum (checked temporarily) the same screen gives a centred 1249x619 window. Remembering the user's last size is not done (optional, left for later).
- **Correction** of the entry above: the owner meant **BBB-021**, not BBB-023. BBB-023 is back in phase 3. BBB-021 (verifying the CI release workflow for Windows and macOS installers) moves to phase 10, because no Mac testers are available now. Phase 2 is Done.

## 2026-11-28 (BBB-068)

- **Profiles built** (ADR-0019, amended). Registry `profiles.json` (`profiles[]` with `id`, `name`, `avatar`, `created`; `last_profile`; `show_picker`, default true) and one database per profile at `profiles/<id>/budget.db`, both in `BBB_DATA_DIR` or the app data dir. The Rust state holds the active profile (id, path, connection) or none; data commands return `no_profile` until a profile is opened. New commands `list_profiles`, `create_profile`, `open_profile`, `rename_profile`, `set_show_picker`; `initialize` removed.
- **Start flow:** no profiles = welcome screen (language, profile name prefilled "Mój budżet" / "My budget", avatar); picker on (default) or no last profile = Netflix-style picker in the last profile's language (Polish if unknown); picker off = last profile opens directly. Add profile dialog: name, avatar, language. Sidebar shows the active profile with "Switch profile"; Settings > General has "Show profile picker on start" and the current profile's name and avatar. Opening a profile closes quick-add, clears toasts, resets the month and reloads all screens.
- **Avatars:** Odi logo artwork with six badge colours (sage #2F6B4F, blue #3A6A9A, plum #74466F, terracotta #B4572B, graphite #474D49, mustard #B08A1E) or initials on the accent-soft circle.
- **Existing data:** a single `budget.db` from earlier versions moves (after a WAL checkpoint, with `-wal`/`-shm`) into the first profile, named by its language; it becomes the last profile. Old backups in `Bad Boy Budget/backups/` are left in place.
- **Backups and exports per profile:** `Bad Boy Budget/backups/<profile id>/` and `Bad Boy Budget/export/<profile id>/` under Documents, or under `BBB_DATA_DIR` when set. The daily backup runs when a profile is opened; restore writes into the active profile's file.
- **E2E impact:** the first start keeps the language radios and "Let's go" / "Zaczynamy" (name and avatar are prefilled), but after a restart the picker is shown, and backup/export files are one folder deeper. Tests that restart or read those folders need the helpers adapted (test writer).

## 2026-11-28 (BBB-069)

- **Profile export, import and delete built** (ADR-0019 amended). New commands `export_profile`, `pick_import_file`, `import_profile`, `delete_profile`, `close_profile`. Export writes a `.bbb` SQLite copy with `VACUUM INTO` (works for the open profile) through a save dialog that starts in the profile's export folder; import validates the file (SQLite, expected tables, `user_version` <= known migrations; errors `invalid_profile_file`, `profile_file_too_new`), prefills name and avatar from the export (or the file name) and adds a new profile; delete needs the exact profile name typed, keeps `backup-<timestamp>-before-delete.db` in the profile's backups folder, removes `profiles/<id>/` and the registry entry, closes the profile if it was open (back to the picker, or the first-start screen when no profile is left). Entry points: picker tile options menu (Export, Delete), "Import profile" on the picker and the first-start screen, Settings > Current profile (Export, Delete). Switching profiles now closes the open database.
- **Pre-profile backups:** the legacy migration moves `*.db` files found directly in `Bad Boy Budget/backups/` into the migrated profile's backups folder (BBB-068 open question 1); other files and subfolders stay untouched.
- **Dialog dependency:** `rfd` (Rust) instead of `tauri-plugin-dialog`. The plugin was tried first: its injected script replaces `window.confirm` with an async function, so existing confirms (restore backup, merge category, copy plan) would always proceed and three Budget E2E tests failed. `rfd` is the library the plugin uses internally; dialogs are shown from Rust on the main thread, so no npm package or capability permission is needed.
- **E2E seam for file dialogs:** when both `BBB_DATA_DIR` and `BBB_E2E_DIALOG_PATH` are set, `export_profile` writes to that path and `pick_import_file` reads that path instead of showing a dialog. Without `BBB_DATA_DIR` the variable is ignored, so normal use is unaffected. Default dialog folders are under `BBB_DATA_DIR` when it is set.

## 2026-11-28 (BBB-024)

- **Onboarding wizard built.** Every newly created profile (first start and Add profile) goes through four steps: 1 profile and language (the existing welcome screen or Add profile dialog, now labelled "Step 1 of 4"), 2 base currency, 3 first accounts with opening balances (suggestion chips Personal account / Cash / Savings), 4 review of the default categories (remove unused ones, add own). Finish opens the Dashboard; "Skip for now" (steps 3 and 4) opens Accounts, from step 3 with the new account form as before. Spec in [spec/features.md](spec/features.md) (Profiles).
- **Flag:** profile creation writes the setting `onboarding_done = 0`; `app_state` returns `onboarding = true` only when that setting is `0` and the profile has no accounts. A missing setting means done, so profiles created earlier, imported (import also drops the key) or migrated never see the wizard. The front end has a new phase `onboarding` between opening a profile and the main shell.
- **New commands:** `set_base_currency(code)` switches `currencies.is_base` while the profile has no transactions (else `base_currency_locked`), clears `exchange_rates` (they were relative to the old base) and turns `nbp_enabled` off for a non-PLN base; `complete_onboarding(accounts)` creates the accounts and sets `onboarding_done = 1` in one SQLite transaction, so a failing account leaves nothing half-saved. Accounts are collected in the wizard and saved only at Finish/Skip; category changes in step 4 are applied immediately with the existing commands.
- **E2E impact:** after "Let's go" / "Zaczynamy" (and "Create profile") the wizard appears instead of the account form. To reach the old state a test clicks "Next" ("Dalej") and then "Skip for now" ("Pomiń na razie"), which lands on Accounts with the "New account" form open.

## 2026-11-28 (BBB-028)

- **Account safeguards built.** Archiving an account with a non-zero current balance (all transactions, not only up to the viewed month) shows a confirmation naming the account and its balance; a zero balance archives directly. An account not referenced by transactions (`account_id`, `to_account_id`), split lines (`transaction_lines.to_account_id`), goals, import profiles, import rules or recurring rule templates (`$.account_id`, `$.to_account_id`) can be deleted: the card shows "Delete" instead of "Archive", with a confirmation. New command `delete_account` (error `account_in_use` otherwise) also removes the account's `account_valuations`. `list_accounts` returns `current_balance` and `in_use`. Archive, restore and delete show a success toast.

## 2026-11-28 (BBB-025)

- **Search across all months built.** The Month view has a scope switch next to the search field: "This month" / "Ten miesiąc" (default, unchanged client-side search) and "All months" / "Wszystkie miesiące". All months calls the new command `search_transactions(query, limit)` (the UI passes 200), which returns the `list_transactions` row shape, newest first (date, then id).
- **Matching:** description, category name of any split line, account and target account names, and the amount (and target amount) both as text (`186.40` and `186,40`, substring) and as a number (the query with spaces removed and comma as decimal point, compared in minor units). Case folding is done in Rust (`to_lowercase`, Unicode-aware) because SQLite `lower()` is ASCII-only; the rows are read with `list_transactions`' query and filtered in Rust, which is fast enough for a household's history. The generic "Transfer" label is a UI translation and is not searchable in All months.
- **UI:** results grouped by month (heading with the month name) and day, kind filters and counts apply to the results, clicking a row opens the edit dialog, a note "Showing the newest 200 results" when the limit is reached, a hint instead of results for an empty query. The search runs 200 ms after the last keystroke and again after any data change.

## 2026-11-28 (BBB-026)

- **Undo after delete built.** `delete_transaction`, `delete_account` and `delete_category` now snapshot the rows they delete (transaction + `transaction_lines` + `transaction_tags` + the `recurring_occurrences` it was linked to; account + `account_valuations`; category) and return an undo token. The snapshots live in memory in the Rust state (`Db.undo`, last 10 entries, each with token and profile id); nothing is written to the database. New command `undo_delete(token)` re-inserts the rows with their original ids in one SQLite transaction (recurring occurrences are relinked, not re-created) and returns the restored kind (`transaction`, `account`, `category`). It returns `undo_expired` for an unknown token, a token of another profile, or when a constraint fails (id or unique name taken in the meantime, referenced row gone). Tokens are dropped when a profile is opened or closed, when the open profile is deleted and when a backup is restored.
- **UI:** after a successful delete a success toast with an "Undo" / "Cofnij" button stays for 8 seconds (other success toasts 4 s); Undo refreshes all screens and shows "Restored." / "Przywrócono.". The existing confirmations are unchanged; their text "This cannot be undone." / "Tej operacji nie można cofnąć." is now slightly inaccurate (open question for the owner). Category delete in Settings had no confirmation and still has none.

## 2026-11-28 (BBB-029)

- **Backup folder choice built.** New per-profile setting `backup_dir` (absolute path; empty or missing = default `<root>/Bad Boy Budget/backups/<profile id>/`). A chosen folder receives the backups directly, without a profile subfolder. Settings > Backups shows the current folder, "Change folder…" (native folder picker via `rfd`, same main-thread helper as the profile dialogs; returns `BBB_E2E_DIALOG_PATH` when that and `BBB_DATA_DIR` are set) and "Use default folder". The folder is created if missing and must pass a write test (temporary file created and removed), otherwise `backup_folder_not_writable`. A checkbox (on by default) copies existing backups from the old folder to the new one; nothing is moved or deleted, same-name files in the target are kept.
- **Effective folder everywhere:** daily backup, `backup_now`, `list_backups`, `restore_backup`, `open_folder('backups')` and the last backup before profile delete (falls back to the default folder if the custom one fails). Pruning to `backup_keep` (30) and the backup list now only match the app's names `backup-YYYY-MM-DD-HHMMSS[-suffix].db`, so unrelated files in a shared folder (OneDrive) are never removed; restore only accepts such names.
- `backup_dir` is removed on profile import, because the path belongs to the exporting computer. Two profiles pointing at the same custom folder would share one list and one pruning limit (not prevented; open question for the owner).
- **Restore keeps the backup folder (test finding).** `backup_dir` is device-specific, so `restore_backup` reads the current value before replacing the database and writes it back afterwards (removing it if none was set); the "-before-restore" backup goes to the folder in effect at restore time.

## 2026-11-28 (BBB-027)

- **Polish installer built.** `src-tauri/tauri.conf.json` > `bundle.windows`:
  - NSIS: `languages: ["Polish", "English"]` and `displayLanguageSelector: true`. Both the installer and the uninstaller open with a language dialog that preselects the Windows display language, or Polish when that is neither. The choice is stored in `HKCU` (`Installer Language` under the product key), so the uninstaller remembers it. The standard NSIS pages use NSIS's built-in Polish texts. Tauri ships its own extra strings (reinstall/maintenance page, "Create desktop shortcut", "Delete the application data" in the uninstaller, app-running and WebView2 messages) only in English, so they are translated in `src-tauri/nsis/Polish.nsh` (`customLanguageFiles`). That file is UTF-8 without a BOM, because Tauri adds its own and a second one breaks `makensis`. It uses `${PRODUCTNAME}` instead of `{{product_name}}`, because custom files are copied without templating.
  - WiX: `language: ["pl-PL", "en-US"]` builds two MSIs from one compile (one extra `light` link, a few seconds).
- **Output** (`npm run tauri build`, in `src-tauri/target/release/bundle/`): `nsis/Bad Boy Budget_<version>_x64-setup.exe` (Polish + English, about 3 MB), `msi/Bad Boy Budget_<version>_x64_pl-PL.msi` and `msi/Bad Boy Budget_<version>_x64_en-US.msi` (about 4 MB each). The `-setup.exe` is the file to give the family. See the ADR-0013 amendment.

## 2026-11-28 (BBB-023, v0.0.3)

- **Version 0.0.3:** bumped in `package.json` (and `package-lock.json`), `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml` (and `Cargo.lock`). There is a Polish entry in `docs/version-history.txt` covering the fixes TST-003 to TST-010 and the phase 3 features (profiles, profile export/import/delete, onboarding wizard, search across all months, undo after delete, account safeguards, backup folder choice, toasts, Polish installer). "W planach" now lists the remaining phases by version.
- **Release prepared, not pushed:** [release/v0.0.3.md](release/v0.0.3.md) holds the GitHub release notes and the owner's checklist: `git push origin main`, `git tag v0.0.3`, `git push origin v0.0.3`, the expected draft-release assets (`-setup.exe`, two MSIs, macOS `.dmg`) and what to verify. No push or tag was made. `main` is 36 commits ahead of `origin/main`.
- **Release workflow review:** no changes to `.github/workflows/release.yml`.
  - `npm ci` works with the lock file, including `@playwright/test`, which installs no browsers.
  - `cargo test` runs before the frontend build. This is fine: checked locally with `build/` removed, the test build compiles, because the dev profile does not embed `frontendDist`.
  - `tauri-action` builds the NSIS setup and both WiX MSIs from `bundle.windows`. `src-tauri/nsis/Polish.nsh` is tracked.
  - Node `lts/*` and Rust stable are fine for Vite 8 and edition 2024.
  - The macOS job stays in the matrix, although the Mac install check moved to phase 10 (BBB-021).
  - Open points:
    - A manual `workflow_dispatch` run from `main` would create a draft release for the tag name `main`. Using `tagName: v__VERSION__` would avoid this.
    - The BBB-023 "Done when" still mentions installing on a MacBook, which now belongs to BBB-021.

## 2026-11-28 (phase 3 retest)

- Tester retest of 0.0.3 at `78ee4e2`: cargo 58/58, check clean, E2E 96/96 in batches, upgrade of a copy of the owner's 0.0.2 data into the first profile verified.
- Done: TST-010, BBB-024, BBB-025, BBB-028, BBB-068, BBB-069. New bugs: TST-011 (profiles sharing a custom backup folder mix their backups), TST-012 (daily backup silently skipped when the custom folder is unavailable), TST-013 (failed undo drops the entry), TST-014 (account undo bypasses the case-insensitive name rule), TST-015 (all-months search hangs on an error).
- Accepted as designed: a manual backup counts as the day's backup; category delete in Settings has no confirmation because Undo covers it (once TST-013 is fixed).


## 2026-11-28 (TST-011)

- **Custom backup folder is a parent folder.** The effective backup folder of a profile with `backup_dir` set is `<backup_dir>/<profile id>/` (created on demand), mirroring the default `<root>/Bad Boy Budget/backups/<profile id>/`. Profiles choosing the same custom folder (e.g. a shared OneDrive folder) therefore list, prune (`backup_keep`, 30, including `-before-delete` and `-before-restore` files) and restore only their own backups. Replaces the BBB-029 rule "a chosen folder receives the backups directly"; no migration, because BBB-029 was not released.
- The write test, "Copy existing backups" and the last backup before profile delete all use the effective subfolder; Settings shows the effective path (`backup-folder-path`) including the profile id. The folder picker opens in the chosen parent folder when one is set.

## 2026-11-28 (TST-012)

- **Daily backup falls back to the default folder.** When the custom backup folder (`<backup_dir>/<profile id>/`) cannot be created or written, the daily backup is made in the default `<root>/Bad Boy Budget/backups/<profile id>/` for that day; the `backup_dir` setting is kept. The "already backed up today" check runs in the folder actually used.
- `open_profile` returns the daily backup status instead of discarding it: `{ status: 'ok' }`, `{ status: 'fallback', custom, used }` or `{ status: 'error', code }`. After opening, the app shows a persistent warning toast (new toast kind `warning`, like errors it stays until closed) for a fallback, and a persistent error toast for any other failure. When the daily backup runs is unchanged.
- `backup_folder` no longer fails when the custom folder is missing: it returns the effective path and `available` (the folder can be created and passes the write test). Settings > Backups shows a warning line under the path (`backup-folder-unavailable`) while a custom folder is unavailable. Other backup actions ("Back up now", list, restore, "Open folder") still use the custom folder and report an error while it is unavailable; the Settings backup list shows as empty instead of hanging.

## 2026-11-28 (TST-013)

- **A blocked undo keeps the deletion.** `UndoLog` no longer removes the entry before restoring: `undo` finds the entry, runs `restore` and removes the entry on success or on any failure except a foreign-key failure. A foreign-key failure (`SQLITE_CONSTRAINT_FOREIGNKEY`, e.g. a transaction whose category or account was deleted after it) returns the new code `undo_blocked` and keeps the entry, so Undo on the transaction works once the category or account has been restored. Unknown token or another profile stays `undo_expired` (entry gone), as do other constraint failures (id or unique name taken). Kept entries still count towards the 10-entry cap and are cleared on profile open/close/delete and backup restore.
- **UI:** `undo_blocked` shows an error toast "Restore the deleted category or account first, then try again." / "Najpierw przywróć usuniętą kategorię lub konto, potem spróbuj ponownie." with an "Undo" / "Cofnij" button that retries the same token; like other error toasts it stays until closed. Automatic restore ordering (restoring the category together with the transaction) was not done.

## 2026-11-28 (TST-014)

- **Account undo respects the case-insensitive name rule.** Before re-inserting a deleted account, `restore` runs the same Unicode-aware check as `write_account` (`ensure_account_name_free`, trimmed `to_lowercase`). If another account now has the same name in any letter case (delete "PKO", create "pko", Undo), the undo fails with `undo_expired` ("This can no longer be undone."), the entry is dropped and no second account is created.
- **Minor fix (tester's note, no ticket):** deleting a transaction, account or category that no longer exists returned an undo token with empty snapshots, so Undo said "Restored." while nothing happened. The delete commands now return `not_found` ("Not found." / "Nie znaleziono.") and record no undo entry; the existing error display of each delete action shows it.
- Owner request: BBB-072 (README starts with installation steps in Polish and English for Windows and macOS; the technical part moves to `docs/development.md`) added to phase 3. BBB-065 (in-app help) redefined as on-demand help behind a question-mark icon with "What's new" and a short screenshot tour, moved from phase 10 to the start of phase 4.

## 2026-11-28 (TST-015)

- **Month view handles failed loads.** The all-months search now has an error handler: when `search_transactions` fails, an error toast shows the translated error (`errorText`, e.g. `no_profile` gives "No profile is open. Choose a profile first." / "Żaden profil nie jest otwarty. Najpierw wybierz profil."), the pending state ends (the query counts as answered) and the list shows the previous results, or the hint when the box is empty. A later search with another text, or the same text after any data change (`app.version`), runs normally. The month-scope load (`list_transactions`, `budget`, `list_accounts` together) had the same missing handler; it now shows an error toast and keeps the previously loaded data. The recurring "To confirm" load already had an error handler.
- **E2E trigger (no backdoor added):** Tauri's `invoke` and `ipc` properties are read-only, but on Windows the IPC goes through `fetch` to `http://ipc.localhost/<command>`. A test can wrap `window.fetch` with `page.evaluate` so a request whose URL ends with `/search_transactions` resolves to `new Response(JSON.stringify('no_profile'), { headers: { 'Tauri-Response': 'error', 'Content-Type': 'application/json' } })`; Tauri then rejects the call with `no_profile`. Restoring the original `fetch` makes later searches work.

## 2026-11-28 (BBB-072)

- **README is for end users.** `README.md` now starts with the product intro (name, Odi logo, two-line description in English and Polish), then "Instalacja (PL)" and "Installation (EN)", each with Windows and macOS steps: download from GitHub Releases (`..._x64-setup.exe` recommended, MSI pl-PL/en-US for administrators, macOS `.dmg` marked as not yet verified), the unsigned-build warnings (SmartScreen "Więcej informacji" > "Uruchom mimo to" / "More info" > "Run anyway"; Gatekeeper "Open Anyway" in Privacy & Security, or right-click > Open), upgrading over the old version (0.0.2 data moves into the first profile), data and backup locations, and uninstalling (the `.exe` uninstaller's "Delete the application data" option; backups and exports in Documents are not removed).
- **Language exception:** the README install sections are written in Polish and English at the owner's request, like `docs/version-history.txt`. File names and all other docs stay English.
- **Technical part moved** to `docs/development.md` (stack, status, development commands, project layout, releases, build requirements, documentation index), linked from the README section "Dla deweloperów / For developers" and listed in `docs/README.md`.
- `docs/release/v0.0.3.md` Part 1 keeps the short download/unsigned/upgrade notes and links to the README install sections instead of repeating the data locations; the owner checklist gained a check of those links.
- Paths verified against the code: identifier `com.badboybudget.app` (Tauri `app_data_dir`), backups and exports under `document_dir()/Bad Boy Budget/{backups,export}/<profile id>/`, custom backup folder plus `<profile id>` subfolder. Not verified on a Mac: the exact `.dmg` file name, the Gatekeeper flow and a possible Documents-access prompt.
- Tester retest at `b45002a`: cargo 67/67, E2E 103/103 in batches. TST-011 to TST-015, BBB-026, BBB-029 and BBB-072 Done. TST-016 (P3, month heading and list out of sync after a failed load) recorded, not blocking. Phase 3 waits for the owner: the 0.0.3 installer check (BBB-027, release bundle not built yet because of low memory) and the first push and tag (BBB-023).

## 2026-11-28 (owner test of 0.0.3)

- Owner checks passed: TST-009 quick add fits the real window, TST-010 window above the taskbar, profiles (wizard, export, import, delete), undo, search across all months, backup folder.
- BBB-027 Done: the installer works; it stays in English after choosing Polish (TST-017), which the owner accepts for now.
- To fix before the first push (BBB-023): TST-018 (quick-add hint replaced by shortcuts on the buttons), TST-019 (Exchange rates moved out of CSV export, next to Modules), TST-020 (KPI bar wraps when the net worth value is long).
- BBB-073 (own profile photo) added to phase 4.
- Tester retest at `333f5c1`: check clean, cargo 67/67 (developer), targeted E2E TX-29, TX-29b, MOD-04, KPI-06, KPI-07, GEN-15, GEN-16, TX-08 passed; KpiBar fit-to-one-row code reviewed. TST-018, TST-019, TST-020 Done. 0.0.3 is ready for the owner's push and tag (BBB-023).
- Owner rule: fix rounds run only the E2E tests related to the change (plus check and cargo test); the full suite runs at the end of a phase.

## 2026-11-28 (release v0.0.3)

- Before the first push the 55 local commits were rewritten: author and committer are now the owner's GitHub account with its noreply email, and the log no longer names who the client is (the repo is public; only the client's needs are described). Commit hashes quoted earlier in the docs refer to the old history.
- The owner pushed `main` and the tag `v0.0.3`; CI built the installers and the release was published. BBB-023 Done, phase 3 Done.
- Open: on the client's laptop Windows blocks the 0.0.3 installer; the owner investigates (SmartScreen / Smart App Control).
- Next iteration: phase 4 (v0.1.0), starting with TST-016, BBB-065, BBB-073 and the BBB-031 mockups.

## 2026-11-28 (BBB-065)

- **In-app help** opens only from a "?" button next to Settings at the bottom of the sidebar (no extra row, so 960x640 is not crowded). Dialog with two tabs, "What's new" (selected on open) and "Tour".
- **Source of What's new:** the version history files themselves, bundled at build time with Vite `?raw`: `docs/version-history.txt` for Polish and a new `docs/version-history-en.txt` (English translation, same structure) for English. A small parser (`src/lib/releaseNotes.ts`) takes the section whose header contains the current `package.json` version and keeps sub-headings and nested bullets. Every new version now needs an entry in both files; the Polish file stays the primary one.
- **Tour:** 6 steps with small inline SVG drawings in the theme tokens (no screenshots, no network, works in dark mode).
- **Dot after an update:** stored per profile in the settings table, key `help_seen_version`, through the existing generic `set_setting` command (no Rust change). Showing What's new writes the current version. New profiles get the current version at creation (so no dot on a fresh profile); profiles without the key (upgraded from 0.0.3, imported, migrated) show the dot until What's new is opened.

## 2026-11-28 (BBB-073)

- **Profile photo storage:** inside the profile database, new table `profile_photo` (one row, `id = 1`, `mime`, `data` BLOB) added by migration `0003_profile_photo.sql`. Being in the database, the photo travels with `.bbb` export/import, backups and restore with no extra code. Databases from 0.0.3 get the table on their next open through the usual `PRAGMA user_version` migrations. No ADR: it extends ADR-0019 without changing its decisions.
- **Which avatar is shown** stays in `profiles.json`: the new avatar value `photo` means "show the stored photo". It is accepted only together with a photo; a registry entry saying `photo` without one (e.g. after restoring an older backup) falls back to initials in the UI. Saved data matches what is shown (coordinator decision): creating, importing or saving a profile with any avatar other than `photo` deletes the stored photo, so no hidden photo stays in the database or its export. Inside the open form the photo stays a selectable choice until the form is saved.
- **API:** no new commands. `create_profile`, `rename_profile` and `import_profile` take an optional `photo` (bytes; the final state, `null` deletes; ignored and deleted unless `avatar` is `photo`). `list_profiles` returns `photos` (profile id -> data URL) and `pick_import_file` returns the file's `photo`, so the picker never opens a profile fully: each database is read through a read-only connection without migrating it, and a missing table, file or invalid blob simply means no photo.
- **Limits:** the browser accepts PNG, JPEG and WebP up to 5 MB, crops to a circle (drag or arrow keys, zoom slider or +/-) and draws a 256x256 JPEG (quality 0.88) on a canvas, so stored photos are tens of KB. Rust checks again by file signature and size (512 KB) before writing: `photo_invalid`, `photo_too_large`. The MIME type stored is the one detected from the signature.
- **No new dependencies:** bytes are sent from the front end as a JSON number array (small at 256x256) and returned as a base64 data URL built by a small encoder in `profiles.rs`, instead of adding a base64 crate.
- Tester retest of phase 4 group 1 at `81be495`: check clean, cargo 72/72, targeted E2E search 7, help 11 (HELP-08b intermittent, TST-021), photo 12, profiles 20, smoke 6. Upgrade of a copy of the owner's 0.0.3 data: the opened profile migrated to `user_version` 3 with its data and a daily backup. TST-016 and BBB-073 Done; BBB-065 stays In test (TST-021).
- Tester retest of TST-021 at `3cd40a2`: cause was a test race, not an overflow; help.spec x2 22/22 and HELP-08b x6 6/6. TST-021 and BBB-065 Done.

## 2026-11-28 (owner acceptance, BBB-065 and BBB-073)

- The owner accepted BBB-065 as built: the "?" help button sits next to Settings at the bottom of the sidebar (the "Done when" wording changed from "in the corner" to "next to Settings in the sidebar").
- The owner accepted BBB-073 as built: circle crop with always-JPEG 256x256 output, and the stored photo is deleted when another avatar is chosen.
- BBB-031: the owner approved publishing the phase 4 mockups to the design canvas.
## 2026-11-28 (BBB-031)

- The owner accepted the phase 4 mockups on the design canvas (page "Faza 4: nieruchomości i rachunki": sidebar, properties list, rental and own-use property detail, bills control). BBB-031 Done; BBB-032 started.

## 2026-11-28 (BBB-032)

- **Properties page:** new route `/properties` with a sidebar item "Nieruchomości" / "Properties" between "Konta i kursy" and "Import", shown only when `module_properties` is on (the sidebar reads the setting live, so toggling the module needs no restart). With the module off, the route shows a note linking to Settings.
- **No schema change:** the existing `assets` table is enough. Commands live in a new `src-tauri/src/assets.rs`: `list_assets(include_archived)`, `create_asset`, `update_asset`, `set_asset_archived` (archive and restore in one command, like accounts). No delete in this ticket: archive only.
- **Kinds offered on the Properties page:** `real_estate` and `other`. Sub-types such as flat, house or plot are not modelled; the user writes them in the name or notes, which show under the name in the list. Vehicles stay for the Vehicles module; Rust allows `role = vehicle` only together with `kind = vehicle`.
- **Names are unique** case-insensitively among all assets, archived included, because the asset field on transactions (BBB-034) will pick assets by name. Error `asset_name_taken`.
- **Validation codes:** `name_required`, `invalid_asset_kind`, `invalid_asset_role`, `invalid_date` (not a real `YYYY-MM-DD` date), `invalid_purchase_price` (negative), `unknown_currency`, `not_found`.
- **List layout:** grouped by role (rental first, then own use), one table per group, as in the accepted mockup, so BBB-035 can add this month's columns to the same tables. Archived properties appear in their own group after "Show archived (N)".
- **Archiving** keeps the first archive timestamp if called twice and is confirmed with a native confirm dialog, like accounts. Archived assets already drop out of net worth (`archived_at IS NULL` in `net_worth`).
- Coordinator defaults for the developer's open questions (owner away): the "Module in progress" note on the Properties toggle stays until the end of phase 4; sub-kinds and area (e.g. "flat, 54 m2") go into the notes for now, no new columns; asset names stay unique including archived ones (BBB-034 picks assets by name); dialogs keep the existing behaviour of the Accounts dialog (no focus trap, N still opens Quick add).
- E2E for BBB-032: PROP-01..12 and 05b in `e2e/properties.spec.ts`, 13/13 after the 960x640 overflow fix (long names and notes now wrap); smoke and layout specs 14/14.

## 2026-11-28 - Retest of BBB-032 (tester)

BBB-032 (properties management, 01d5f16) retested: `npm run check` 0 errors, `cargo test` 75/75, E2E `properties.spec.ts` 13/13 and `layout.spec.ts` 8/8. Error codes from `assets.rs` all have `error.*` keys in both languages. Status Done; PROP-13 (dark theme) stays in the owner's manual checks.

## 2026-11-28 (BBB-033)

- **Valuation history per property** in a dialog opened from the new "Wartość" / "Value" column of the properties list (the value cell is the button, so the row keeps two action buttons and fits 960x640). No detail page and no chart (BBB-036, BBB-070).
- **Latest value rule:** the latest manual valuation dated on or before the day plus the capitalised amounts dated after it; same-day capitalised amounts count as included in the manual valuation; without a manual valuation, the sum of capitalised amounts; without rows, no value. Capitalised rows are increments (the accepted mockup shows "+18 500 zł"), so BBB-037 only has to insert them. Implemented once in `assets::asset_value` and used by both the list and `net_worth`.
- **Net worth and archiving:** an archived asset now drops out of net worth from its archive date on (`date(archived_at) > d` keeps it), as the Assets panel acceptance criterion says, instead of from all dates. Months before the archive keep the asset.
- **One manual valuation per date:** adding a second one on the same date, or moving one onto a taken date, is refused with `valuation_date_taken` instead of a silent overwrite. Value must be >= 0 (`invalid_valuation_value`); dates must be real `YYYY-MM-DD` (`invalid_date`); future dates are allowed.
- **Delete with undo** (BBB-026) instead of a confirmation, because the existing undo log takes the deleted row as is; the undo fails with "This can no longer be undone." when a new valuation took the same date meanwhile.
- **No automatic valuation from the purchase price:** a purchase price is history, not a current value. When a property has no valuations yet, the form opens prefilled with the purchase date and price so one click on "Add" records it.
- Capitalised rows are listed read-only with the badge "Zwiększa wartość" / "Increases value"; they cannot be edited or deleted on this page.
- No schema change.
- **Layout fix after E2E (PROP-12, VAL-13):** the properties tables use 8 px cell padding, the name keeps at least 100 px, and when a table is narrower than 760 px (e.g. 960x640 beside the sidebar) the Edit and Archive buttons stack vertically, so long names and up to 9-digit amounts fit without horizontal scrolling.
- E2E for BBB-033: VAL-01..13 in `e2e/properties.spec.ts` (BBB-032 tests adjusted for the Value column), properties spec 26/26 after the 960x640 fix; smoke and layout 14/14.

## 2026-11-28 - Retest of BBB-033 (tester)

BBB-033 (property valuations, 1d1a70c) retested: `npm run check` 0 errors, `cargo test` 78/78, E2E `properties.spec.ts` 26/26, `layout.spec.ts` 8/8, `undo.spec.ts` 9/9 (the undo log and net worth code were touched). Code read of `asset_value` and the asset part of net worth matches features.md. Status Done; VAL-14 (dark theme) goes to the owner's manual checks. Open for the owner, not blocking: the value cell as the entry point instead of a separate button, and whether future-dated valuations should be allowed.

## 2026-11-28 (BBB-034)

- **Property field on transactions:** an optional "Nieruchomość" / "Property" select on the single line of an income or expense and on every split line, with "Bez nieruchomości" / "No property" as the default. Shown only with the Properties module on and at least one active property (kinds real estate and other, as on the Properties page; vehicles wait for the Vehicles module). In single mode it sits below the category; in split mode it is a second select on each line, between category and amount.
- **Suggestion rule:** the existing description suggestion (pick from the list) now also fills in the property of the first line of the last transaction with that description, the same rule as the category. It does so only while the user has not changed the property field in this dialog, and never replaces the property an edited transaction already has. A suggested property that is archived is not filled in. No automatic suggestion on typing alone, because the category does not do that either.
- **Archived properties:** cannot be newly assigned (`asset_archived`), but an edited transaction keeps the archived property its line already has; the select shows it as "<name> (zarchiwizowana)" / "(archived)". The check is in `save_transaction`, used by `create_transaction` and `update_transaction` only, so recurring occurrences keep generating from their template after the property is archived (accounts and categories behave the same). All writes check that the asset exists (`unknown_asset`).
- **Module off:** the field is hidden and nothing is suggested, but `asset_id` stays in the data and is sent back unchanged when a transaction is edited.
- **Month view:** the existing small line under the description now ends with " · <property>" (distinct names of the lines for a split), only with the module on. Filtering by property stays for BBB-038; the property is not part of full-text search yet.
- No schema change.
- Coordinator defaults for the developer's open questions (owner away): the property suggestion fills in only when a description suggestion is picked, like the category; new split lines start with no property; property names in the month search go with BBB-038; the Vehicles module decides later whether it reuses this field.
- E2E for BBB-034: PASSET-01..13 in `e2e/asset-field.spec.ts` 13/13 after fixing the missing space before " · " in the month row; transactions 19/19, layout 8/8, search 7/7, properties 26/26. A pre-existing Esc issue in Quick add found on the way is TST-022.

## 2026-11-29 - Retest of BBB-034 (tester)

BBB-034 (property field on transactions, c79e26e) retested: `npm run check` 0 errors, `cargo test` 84/84, E2E `asset-field.spec.ts` 13/13, `transactions.spec.ts` 19/19, `search.spec.ts` 7/7. The new error codes `unknown_asset` and `asset_archived` are translated in both languages. Status Done; PASSET-14 (dark theme) goes to the owner's manual checks. TST-022 row corrected: found in 0.0.3 (the current version), "Fixed in" empty until fixed.

## 2026-11-29 (BBB-035)

- **Properties view with month figures:** the Properties page shows, for the month selected in the KPI bar, per rental property income, costs and result, and per own-use property the monthly cost of living, plus summary cards (rental income, rental costs, rental result, cost of living). No own month switcher: the KPI bar arrows already set `app.month` for every page, so the page and the KPI bar always show the same month; the page repeats it as "Miesiąc: <month>".
- **Definitions:** income = income lines with the property; costs = operating expense lines with the property; result = income - costs; cost of living (own use) = that month's costs of the home. All in the base currency from `line_values.base_amount` (stored `rate_to_base`), like the month view and the KPI bar; transfers excluded by the view. Income lines on an own-use home are not shown.
- **Capital outlays (ADR-0006):** capital-class lines are not part of costs, result or cost of living, consistent with "monthly result = income - operating expenses". They are returned separately (`capex`) and shown as a small "nakłady <amount>" / "outlays <amount>" line under the costs, so the month view's higher expenses are explained; the detail page (BBB-036) and capitalised capex (BBB-037) build on the same split.
- **Archived properties** have no month figures and their lines are not in the totals; restoring brings them back.
- **Columns:** purchase date and purchase price moved from their own columns to a line under the name ("Zakup: <date> · <price>" / "Purchased: ..."), so the added figure columns fit 960x640. In a table narrower than 760 px cells use 4 px side padding, the row buttons 8 px, the name keeps at least 80 px, figures and the value are 13 px, the value button's negative right margin shrinks to the padding so no cell overflows, and month figures of 1 000 000 or more may wrap between the number and the currency (for those the space before or after the currency is a normal space instead of a no-break space; digit groups stay together; smaller amounts keep the no-break space and never wrap); the purchase line wraps instead of being cut. Found by E2E PMON-15 (7 px overflow with 8-digit amounts and an outlays line). The summary cards scale their numbers to the card width, wrap the same way, and the "Wynik najmu" / "Rental result" card is green when positive and orange when negative, like the row results. Yield, the 12-month average and bill status from the mockup are left to BBB-036 and BBB-039.
- New command `property_month(month)`; no schema change.
- Coordinator defaults for the developer's open questions (owner away): yield, the 12-month average for own-use homes, bill status and a "property value" card wait for BBB-036 and BBB-039; income on an own-use home does not reduce its cost of living; archived properties are left out of past months as well.
- E2E for BBB-035: PMON-01..15 in `e2e/property-month.spec.ts` 15/15 after two layout fix rounds at 960x640 (amounts of 1 000 000 or more may wrap before the currency; the value button margin in narrow tables); properties 26/26 (updated for the new columns), asset-field and layout 21/21.

## 2026-11-29 - Retest of BBB-035 (tester)

BBB-035 (properties view with this month's figures, 73a88e6) retested: `npm run check` 0 errors, `cargo test` 86/86, E2E `property-month.spec.ts` 15/15 and `properties.spec.ts` 26/26. A code read of `query_property_month` matches the agreed rules: operating costs in the result, capex separate, transfers excluded, amounts in the base currency at the stored rate. Status Done; PMON-16 (dark theme) goes to the owner's manual checks. To confirm with the owner later: an archived property disappears from past months too, so totals for a past month change after archiving.

## 2026-11-29 (BBB-036)

- **Property detail page** at `/properties/<id>` (SvelteKit dynamic route; the app is a SPA with the static adapter's `index.html` fallback, so it works like every other route). Reached from the property name in the list, which is now a link (archived properties too); all existing button names stay.
- **Period:** the 12 months ending with the month selected in the KPI bar, not the calendar year: the yield needs 12 months, and the KPI bar arrows already move the month for every page, so no period switcher of its own (the mockup's "Ostatnie 12 mies. / 2026 / 2025" switch is left out). Always 12 full months, so no annualisation; months before the purchase simply count as zero.
- **Same definitions as BBB-035:** income lines, operating expense lines and capital lines of the property from `line_values` (base currency, stored rate, transfers excluded), so the detail matches the list month by month. Capital outlays are only in their own list, never in the matrix, costs or result.
- **Yield** = 12-month result / the property value on the last day of the period, converted at the rate of that day (same value rule as net worth). "–" with a hint without a value, with a value of 0 or without a rate.
- **Own use:** cost-of-living row and an average per month (12-month costs / 12, months without costs count), plus the value card. Income lines of an own-use home are not shown, as in the list.
- **Cost comparison:** all active properties of both roles, as in the accepted mockup (not only the same role), with the average monthly operating costs and the 12-month total; this property is highlighted and added even when archived.
- **Left out:** bills (BBB-039), "increases value" (BBB-037), the valuation chart (BBB-070; the cards show the value and its date), links from numbers to transactions (the spec's acceptance item stays open; needs a filter by property, BBB-038).
- **Layout:** the matrix scrolls sideways inside its card with the category column fixed; the page itself does not scroll sideways at 960x640.
- New command `property_detail(asset_id, month)`; no schema change.
- Coordinator defaults for the developer's open questions (owner away): the comparison shows both roles, as in the mockup; the monthly average always divides by 12; links from numbers to transactions wait for BBB-038; the value card and yield use the value at the period end (the list keeps the latest over all dates). Spec clarified after E2E: the "Total income" row is left out when the period has no income lines, and equal comparison totals are ordered by name.
- E2E for BBB-036: PDET-01..17 in `e2e/property-detail.spec.ts` 17/17; property-month 15/15, properties 26/26, layout 8/8.

## 2026-11-29 - Retest of BBB-036 (tester)

BBB-036 (property detail page, aeccf0b) retested: `npm run check` 0 errors, `cargo test` 88/88, E2E `property-detail.spec.ts` 17/17, `properties.spec.ts` 26/26 and `property-month.spec.ts` 15/15. The yield is the 12-month result divided by the value at the end of the period, and is empty without a valuation or with a value of 0 (unit tests cover a foreign currency). Status Done; PDET-18 (dark theme) goes to the owner's manual checks.

## 2026-11-29 (BBB-037)

- **Capitalised capex is derived, not stored:** a capital expense line flagged `increases_asset_value` counts as a capitalised increment of its property directly from `transaction_lines`, inside `assets::asset_value` and `list_asset_valuations`; nothing is written to `asset_valuations`. Writing one `capitalised` row per line would collide on the primary key `(asset_id, date, source)` when two flagged lines share a date, and every edit, delete, undo, recurring copy and import would have to keep the copies in sync. Existing `capitalised` rows (seeded only by tests) keep counting, read-only. No migration.
- **Who qualifies:** an expense transaction, a category of class `capital` and a property with role `rental` (archived properties included, so editing keeps the flag). Own-use homes do not qualify, per ADR-0008 ("own_use: no yield, no capex") and data-model.md ("never for own_use"). The backend refuses other combinations with `value_increase_not_allowed`; a line that stops qualifying later (category class or property role changed) simply stops counting.
- **Currency:** the increment is in the property currency: the line amount when the account has the same currency, otherwise the stored base amount divided by the property currency's rate on the transaction date. A flagged line whose property currency has no rate is refused with `missing_asset_rate` (own error text naming the property currency; `missing_rate` would wrongly blame the account currency).
- **Same-day rule kept:** a manual valuation on the same date as a flagged line is treated as already including it (the value after the renovation); the increment counts from the transaction date and a later manual valuation supersedes it. Simplest rule, unchanged from BBB-033.
- **Net worth and KPI:** no code change needed. The net-worth change is the difference of two snapshots, so a flagged outlay is neutral there (cash down, value up). Expenses, cash flow and the savings rate keep the outlay because it is cash leaving the accounts. The data model's decomposition view does not exist yet; this is documented in data-model.md.
- **UI:** Quick add shows "Zwiększa wartość nieruchomości" / "Increases property value" for qualifying single and split lines (split: "Pozycja N zwiększa wartość nieruchomości" / "Line N increases property value"); it is cleared when the line stops qualifying and kept on edit with the module off. The valuations dialog lists each flagged line as a read-only "Zwiększa wartość" row with "+amount" and the transaction description. The detail page keeps the line in "Nakłady inwestycyjne" (never in costs or result) with a "zwiększa wartość" badge, plus a hint for rental properties; its value card and yield include the increment.
- Recurring templates copy the flag; older templates without the field load with the flag off.
- Coordinator defaults for the developer's open questions (owner away): a manual valuation on the same day as a flagged outlay counts as already including it; an outlay in another currency than the property's is converted at the rate on the transaction date, so adding older rates later can shift it.
- E2E for BBB-037: CAPX-01..13 in `e2e/capex-value.spec.ts` 13/13 (after the new `missing_asset_rate` error); properties 26/26 (valuation helper now ignores the new row fields), asset-field 13/13, property-detail 17/17, transactions 19/19, layout 8/8, recurring 6/6.

## 2026-11-29 - Retest of BBB-037 (tester)

BBB-037 (capital outlays that increase a property's value, 46ff9b4) retested: `npm run check` 0 errors, `cargo test` 96/96, E2E `capex-value.spec.ts` 13/13, `properties.spec.ts` 26/26, `recurring.spec.ts` 6/6. PROP-07, which the developer saw fail once, passed 5/5 with `--repeat-each=5`. It is not filed as a bug; if it fails again, it gets a TST ticket. The new error codes `missing_asset_rate` and `value_increase_not_allowed` are translated in both languages. Status Done; CAPX-14 (dark theme) goes to the owner's manual checks.

## 2026-11-29 (BBB-038)

- **One property filter, shared and in memory:** a select "Nieruchomość" / "Property" on the month view and the dashboard, shown only with the Properties module on and at least one property. One app-level value for both screens (choosing a property on one screen keeps it on the other), not saved: switching or reopening a profile and restarting the app clear it. Simplest model that matches "filter by asset" without a settings key.
- **Archived properties are offered** after the active ones, marked "(zarchiwizowana)" / "(archived)", because their history is still worth reviewing and the detail page links archived properties too.
- **Split transactions:** only the lines on the property count. The month row shows the property's part with "część z <total>" / "part of <total>"; day totals and all dashboard sums use only those lines. The backend now returns `base_amount` per line for this.
- **KPI bar stays unfiltered**, as does the month view's side panel (budget, balances); a note under the select says so while a filter is on, with a clear button next to it.
- **Dashboard:** transaction-based figures follow the filter (income, expenses, balance, savings rate, monthly bars, categories, heat map). Net worth cannot be split by property, so its card and chart are hidden while filtered rather than shown unfiltered next to filtered numbers; the note says why. While filtered, result / income is labelled "marża <rate>" / "margin <rate>" instead of "stopa oszczędności" / "savings rate", since for a property it is a margin, not a savings rate (coordinator decision).
- **Search:** property names of the lines are searched in both scopes (handed over from BBB-034), only with the module on, so a hit always has a visible reason. The All months hint names properties when the module is on.
- **Links from the detail page** (handed over from BBB-036): a "Pokaż transakcje" / "Show transactions" button and links on the matrix month headings open the month view filtered to the property for that month. Links from single matrix cells are left out (they would also need a category filter).
- Commands `list_transactions`, `search_transactions`, `year_summary` and `category_months` take an optional `asset_id`; existing callers are unchanged. No schema change.
- Coordinator defaults (owner away): while the dashboard is filtered the rate line reads "marża" / "margin"; the filter chosen before turning the module off comes back when the module is turned on again in the same session (spec clarified). Noted, not fixed: right after clearing the filter the dashboard shows the net-worth card a moment before the year figures finish reloading.
- E2E for BBB-038: PFLT-01..11 in `e2e/property-filter.spec.ts` 11/11; search 7/7, asset-field 13/13, property-detail 17/17, layout 8/8. There is no separate dashboard spec; PFLT-07, 08 and 10 cover the dashboard.

## Unreleased - draft version-history entry (next release)

**Used in 0.1.0 (2026-11-30).** Kept as a record; the final text is in `docs/version-history.txt` and `docs/version-history-en.txt`. Start a new draft section for the next release.

Draft lines collected per ticket while there is no version bump (owner's rule, 2026-11-28). At release they go into `docs/version-history.txt` (PL) and `docs/version-history-en.txt` (EN); not added there yet.

- PL:
  - BBB-065: Pomoc w aplikacji: przycisk „?” obok Ustawień otwiera „Co nowego” i krótki przewodnik po aplikacji; kropka przy przycisku po aktualizacji.
  - BBB-073: Własne zdjęcie profilu: oprócz awatarów Odiego i inicjałów można wybrać zdjęcie i przyciąć je do koła.
  - TST-016: Poprawka: po nieudanym wczytaniu miesiąca nagłówek i pasek KPI zostają na pokazanym miesiącu.
  - BBB-032: Nieruchomości: nowy moduł (włączany w Ustawieniach) z listą nieruchomości na wynajem i do własnego użytku; dodawanie, edycja, archiwizacja i przywracanie.
  - BBB-033: Wyceny nieruchomości: historia wycen każdej nieruchomości (dodawanie, edycja, usuwanie z możliwością cofnięcia), a ostatnia wycena widoczna na liście i wliczana do majątku netto.
  - BBB-034: Nieruchomość przy transakcji: przy wydatku i przychodzie (także przy każdej pozycji podziału) można wybrać nieruchomość; podpowiedź opisu uzupełnia ją z ostatniej takiej transakcji, a widok miesiąca pokazuje ją obok kategorii.
  - BBB-035: Nieruchomości: lista pokazuje wyniki wybranego miesiąca (przy wynajmowanych przychody, koszty i wynik, przy własnych koszt utrzymania) oraz karty podsumowania; nakłady inwestycyjne są pokazane osobno i nie wchodzą do kosztów.
  - BBB-036: Strona nieruchomości: po kliknięciu nazwy widać 12 miesięcy do wybranego miesiąca: przychody i koszty w podziale na kategorie i miesiące, wynik i rentowność (najem) albo koszt utrzymania i średnią (własne), osobną listę nakładów inwestycyjnych i porównanie kosztów z innymi nieruchomościami.
  - BBB-037: Nakład inwestycyjny na nieruchomość na wynajem można oznaczyć jako „Zwiększa wartość nieruchomości”: kwota dolicza się do wyceny od dnia transakcji (lista, historia wycen, majątek netto, rentowność).
  - BBB-038: Filtr nieruchomości w widoku miesiąca i na panelu: pokazuje tylko transakcje wybranej nieruchomości (przy podziale liczą się tylko jej pozycje), wyszukiwanie znajduje też nazwy nieruchomości, a strona nieruchomości ma przycisk „Pokaż transakcje”.
  - TST-022: Poprawka: Esc zamyka okno szybkiego dodawania także po kliknięciu podpowiedzi opisu albo po nieudanym zapisie.
  - BBB-039: Rachunki nieruchomości: na stronie nieruchomości „Oczekuj tego rachunku” zapisuje oczekiwany rachunek (kategoria, co miesiąc / co 2 miesiące / co kwartał / co rok, termin, stała kwota albo średnia z 12 miesięcy, dni tolerancji); rachunki można zmieniać, kończyć i usuwać.
  - BBB-040: Kontrola rachunków: nowy ekran „Rachunki” pokazuje dla każdej nieruchomości i rachunku stan z ostatnich 6 miesięcy (zapłacone, brakuje, nietypowa kwota, przed terminem, nie dotyczy), z filtrami i szczegółami; okres można oznaczyć jako „nie dotyczy”. Plakietka w menu liczy rachunki do sprawdzenia, a panel pokazuje brakujące rachunki w tym miesiącu.
  - BBB-041: Cykliczne płatności rachunków: cykliczny wydatek z tą samą nieruchomością i kategorią co oczekiwany rachunek opłaca go; potwierdzenie (także z panelu szczegółów na tablicy rachunków) oznacza okres jako zapłacony, a pominięcie nie. Powiązanie widać na stronie nieruchomości, w widoku Miesiąc, w Ustawieniach i w szybkim dodawaniu.
  - BBB-042: Trend rachunków: na stronie Rachunki nowy wykres pokazuje, jak zmieniała się kwota wybranego rachunku (np. gazu) w ostatnich 12 lub 24 miesiącach, osobno dla każdej nieruchomości; te same dane można zobaczyć w tabeli.
  - TST-023: Poprawka: wyceny nieruchomości nie można już ustawić z datą z przyszłości.
  - TST-024: Poprawka: „Pomiń na razie” w kreatorze profilu nie otwiera już formularza nowego konta.
  - BBB-075: README opisuje, jak odblokować instalator w Windows (Edge „Zachowaj mimo to”, Właściwości > Odblokuj).
  - BBB-074: Nieruchomość można teraz sprzedać albo przekazać (np. darowizna) zamiast archiwizować. Przy sprzedaży podajesz datę, cenę i konto: pieniądze trafiają na konto, ale nie liczą się do przychodów ani wyniku. Od tej daty nieruchomość nie liczy się do majątku netto, a jej historia zostaje w grupie „Sprzedane i przekazane”. Sprzedaż i przekazanie można cofnąć. Dotychczas zarchiwizowane nieruchomości są pokazane jako przekazane.
  - TST-025: Poprawka: cykliczna transakcja z datą startu w przeszłości dodaje od razu wszystkie wystąpienia do dziś (albo pokazuje je do potwierdzenia) i mówi o tym komunikatem.
  - TST-026: Poprawka: wszystkie potwierdzenia (usuwanie, archiwizacja, nadpisanie planu, przywrócenie kopii, scalanie i inne) są teraz oknem aplikacji zamiast systemowego okna przeglądarki.
  - TST-027: Poprawka: podział transakcji na pozycje można cofnąć (przycisk przy pozycji działa także przy dwóch pozycjach).
  - TST-029: Poprawka: rachunek zapłacony po terminie, ale w swoim okresie, ma stan „Zapłacone po terminie”; wpłata z góry opłaca następny niezapłacony okres, a wpłatę można ręcznie przenieść do innego okresu w szczegółach rachunku.
  - TST-028: Poprawka: Ctrl+Enter i Enter w szybkim dodawaniu zapisują także po wybraniu kategorii myszą.
  - TST-030: Poprawka: pasek u góry nie łamie się bez potrzeby; zmiana majątku netto jest teraz pod jego wartością.
  - TST-031: Poprawka: objaśnienie pod tabelą nieruchomości zajmuje całą szerokość.
  - BBB-076: Scalanie kategorii jest pod ikoną przy kategorii zamiast stałej listy.
  - BBB-077: Transakcję cykliczną edytuje się w oknie jak szybkie dodawanie; przy powtarzaniu można podać ostatnią datę.
  - BBB-078: Kopie zapasowe trafiają zawsze do folderu Dokumenty > Bad Boy Budget > backups; wybór folderu usunięto.
  - BBB-079: Eksport CSV ma przecinki między polami i kropkę w kwotach.
  - BBB-080: Przewodnik w Pomocy ma kroki o Nieruchomościach i Rachunkach, gdy moduł jest włączony.
  - BBB-081: Ustawienia mają dwie części: Aplikacja i Finanse.
  - BBB-082: Pełna lista walut NBP od początku, także w kreatorze; można dodać własną walutę spoza listy NBP i wpisywać jej kursy.
  - BBB-083: Sprzedaż i przekazanie nieruchomości są na dole strony nieruchomości; akcje na liście to ikony.
  - BBB-084: Cena i data zakupu nieruchomości są jej pierwszą wyceną.
  - BBB-085: Typy nieruchomości (mieszkanie, dom, bliźniak, działka) do edycji w Ustawieniach i w Nieruchomościach.
  - BBB-086: Kategorie wydatków dla nieruchomości: osobna lista kategorii przy wydatkach na nieruchomość i jeden wiersz „Nieruchomości” w budżecie i na panelu.
  - BBB-087: Na tablicy rachunków zamiast legendy są podpowiedzi przy komórkach.
  - TST-037: Poprawka: kolumna stanu rachunków na stronie nieruchomości nazywa się po prostu „Stan”.
  - TST-038: Poprawka: przyciski „Dodaj” i „Anuluj” przy własnej walucie mają równą szerokość.
  - TST-032: Poprawka: powiadomienia są w prawym dolnym rogu, nad oknami, i wszystkie znikają po 4 sekundach (także błędy i te z „Cofnij”). Przesuwają się w górę tylko wtedy, gdy inaczej zasłoniłyby przyciski na dole wczytanego okna, a kliknięcia przechodzą przez nie (poza ich własnymi przyciskami). Po zrobieniu kopii i eksporcie CSV pokazują samą nazwę pliku.
  - TST-039: Poprawka: potwierdzenia to krótkie pytania (np. „Czy na pewno chcesz usunąć transakcję?”) bez zdania o cofaniu, a nazwa konta, kategorii czy reguły jest pogrubiona.
  - TST-041: Poprawka: na dużych ekranach strony zajmują całą szerokość okna, a Pomoc (także „Co nowego”) jest szersza.
  - BBB-093: Szybkie dodawanie ma dwie kolumny i nigdy nie trzeba go przewijać: po lewej opis, nieruchomość i kategoria, po prawej konto, data, powtarzanie i kwota; kursor startuje w opisie.
  - BBB-092: Przy wyborze kategorii w szybkim dodawaniu, regule cyklicznej i oknie rachunku jest link „Edytuj kategorie”; gdy coś już wpisano, aplikacja najpierw pyta.
  - TST-033: Poprawka: nakład zwiększający wartość z tą samą datą co wycena (albo zakup) dolicza się do wartości tego dnia.
  - TST-040: Poprawka: „Zwiększa wartość nieruchomości” można zaznaczyć także przy nieruchomości do własnego użytku.
  - BBB-094: Filtr nieruchomości jest domyślnie pusty i pokazuje wszystko; „Tylko nieruchomości” pokazuje tylko koszty i przychody przypisane do nieruchomości, także na panelu.
  - TST-034: Poprawka: trend rachunków liczy wpłatę w okresie, który opłaca (jak na tablicy rachunków), a nie w miesiącu daty transakcji.
  - TST-036: Poprawka: średnia z 12 miesięcy dla nowego rachunku dzieli przez okresy, które już minęły lub są zapłacone, a nie przez 12.
  - TST-035: Poprawka: w trendzie rachunków nieruchomość ma ten sam kolor, styl linii i znacznik przy każdym rachunku.
  - BBB-090: Strona Rachunki pokazuje nowe problemy (brak rachunku, nietypowa kwota) z przyciskiem „OK, widzę”; plakietka wraca dopiero przy nowym problemie. Przed aktualizacją bazy powstaje kopia zapasowa.
  - BBB-091: Na tablicy rachunków kliknięcie w dowolne miejsce wiersza poza komórką stanu i linkiem pokazuje historię wpłat rachunku dla nieruchomości (data, kwota, okres, link do transakcji); komórka stanu otwiera swój okres.
  - BBB-096: Zakładka „Miesiąc” nazywa się teraz „Transakcje”. Kliknięcie nazwy miesiąca otwiera wybór miesiąca i roku z opcją „Cały rok” (transakcje, sumy, budżet i salda za rok); wyszukiwanie bez wyników proponuje cały rok, a potem wszystkie lata.
  - BBB-095: W Transakcjach są filtry kategorii, kont i zakresu dat (suwak); aktywne filtry widać jako etykiety, a „Wyczyść filtry” usuwa je naraz.
  - TST-043: Poprawka: problemy z rachunkami na stronie Rachunki są jeden pod drugim, z pełną nazwą.
  - BBB-097: Przyciski usuwania w oknach są pomarańczowe z białym napisem, w jasnym i ciemnym motywie.
  - TST-044: Poprawka: lista kategorii dla nieruchomości nazywa się wszędzie „Kategorie wydatków dla nieruchomości”.
  - TST-042: Poprawka: okno dodawania i edycji transakcji mieści się bez przewijania także na małym ekranie; przewija się tylko długa lista pozycji podziału, a błędy widać u góry okna.
  - BBB-098: W Transakcjach nieruchomość wybiera się w panelu „Filtry”; „Wyczyść filtry” usuwa też ten wybór.
  - BBB-099: Panel ma takie same filtry jak Transakcje: nieruchomość, kategorie, konta i zakres dat. Liczby i wykresy pokazują wybrane dane, a majątek netto jest wtedy ukryty; pasek u góry nadal pokazuje cały budżet.
  - BBB-100: Na panelu jest mapa przychodów: kategorie i miesiące, tak jak w mapie wydatków. Liczby na obu mapach są czytelniejsze, a długie nazwy kategorii się zawijają.
  - TST-045: Poprawka: duże kwoty na kartach panelu mieszczą się też w wąskim oknie.
  - TST-046: Poprawka: nie można zmienić waluty konta, które jest już używane (np. ma transakcje), żeby zapisane kwoty nie zmieniły znaczenia.
  - BBB-104: Mapa wydatków na panelu zajmuje całą szerokość, a lista wydatków według kategorii jest nad nią.
  - BBB-101: Zwroty: zapisany wydatek można zwrócić w całości lub w części, na jedno lub kilka kont. Wydatek maleje w miesiącu zakupu, pieniądze wracają na konta w dniu zwrotu, a zwrot nie liczy się jako przychód. Przed aktualizacją bazy powstaje kopia zapasowa.
  - TST-048: Poprawka: opcja „Dowolna” w filtrze nieruchomości zaczyna się wielką literą.
  - TST-047: Poprawka: walutę dodaną do listy kursów przyciskiem „+ Waluta” można od razu usunąć z listy (zapisane kursy zostają).
- EN:
  - BBB-065: In-app help: the "?" button next to Settings opens "What's new" and a short tour; a dot on the button after an update.
  - BBB-073: Own profile photo: besides the Odi avatars and initials, a picture can be chosen and cropped to a circle.
  - TST-016: Fix: after a failed month load the heading and the KPI bar stay on the shown month.
  - BBB-032: Properties: a new module (turned on in Settings) listing rental and own-use properties; add, edit, archive and restore.
  - BBB-033: Property valuations: a valuation history for each property (add, edit, delete with undo); the latest value shows in the list and counts towards net worth.
  - BBB-034: Property on transactions: expenses and income (and every split line) can be linked to a property; picking a description suggestion fills it from the last such transaction, and the month view shows it next to the category.
  - BBB-035: Properties: the list shows the selected month's figures (income, costs and result for rentals, cost of living for own-use homes) plus summary cards; capital outlays are shown separately and do not count as costs.
  - BBB-036: Property page: clicking a name shows the 12 months up to the selected month: income and costs by category and month, result and yield (rental) or cost of living and average (own use), a separate list of capital outlays and a cost comparison with other properties.
  - BBB-037: A capital outlay on a rental property can be marked “Increases property value”: the amount is added to its valuation from the transaction date (list, valuation history, net worth, yield).
  - BBB-038: Property filter on the month view and the dashboard: shows only the chosen property's transactions (for splits only its lines count), search also finds property names, and the property page has a "Show transactions" button.
  - TST-022: Fix: Esc closes Quick add also after picking a description suggestion or after a failed save.
  - BBB-039: Property bills: on a property page, "Expect this bill" records an expected bill (category, monthly / every 2 months / quarterly / yearly, due day, a fixed amount or the 12-month average, grace days); bills can be edited, ended and removed.
  - BBB-040: Bills control: a new "Bills" screen shows, per property and bill, the status of the last 6 months (paid, missing, unusual amount, not yet due, not applicable), with filters and details; a period can be marked as not applicable. A badge in the menu counts bills that need attention, and the dashboard lists this month's missing bills.
  - BBB-041: Bills from recurring transactions: a recurring expense with the same property and category as an expected bill pays it; confirming it (also from the bills board details) marks the period as paid, skipping does not. The link is shown on the property page, in the Month view, in Settings and in Quick add.
  - BBB-042: Bill trends: a new chart on the Bills page shows how the amount of a chosen bill (e.g. gas) changed over the last 12 or 24 months, separately for each property; the same data is available as a table.
  - TST-023: Fix: a property valuation can no longer be dated in the future.
  - TST-024: Fix: "Skip for now" in the profile wizard no longer opens the new account form.
  - BBB-075: The README explains how to unblock the Windows installer (Edge "Keep anyway", Properties > Unblock).
  - BBB-074: A property can now be sold or handed over (e.g. as a gift) instead of archived. A sale asks for the date, the price and the account: the money goes to the account but does not count as income or towards the result. From that date the property no longer counts towards net worth, and its history stays in the "Sold and handed over" group. A sale or hand-over can be undone. Properties archived before are shown as handed over.
  - TST-025: Fix: a recurring transaction with a past start date adds every occurrence up to today at once (or lists them for confirmation) and says so in a message.
  - TST-026: Fix: every confirmation (delete, archive, overwrite the plan, restore a backup, merge and others) is now an in-app dialog instead of the browser's native box.
  - TST-027: Fix: a split can be removed again (the line remove button also works with two lines).
  - TST-029: Fix: a bill paid after the due date but within its period shows "Paid late"; a payment made ahead pays the next unpaid period, and a payment can be moved to another period by hand in the bill details.
  - TST-028: Fix: Ctrl+Enter and Enter in Quick add also save after a category was picked with the mouse.
  - TST-030: Fix: the top bar no longer wraps when there is room; the net worth change is now under its value.
  - TST-031: Fix: the note under the properties table spans the full width.
  - BBB-076: Category merge sits behind an icon next to the category instead of an always visible list.
  - BBB-077: A recurring transaction is edited in a dialog like Quick add; a last date can be set when repeating.
  - BBB-078: Backups always go to Documents > Bad Boy Budget > backups; the folder choice was removed.
  - BBB-079: The CSV export uses commas between fields and a dot in amounts.
  - BBB-080: The Help tour has steps for Properties and Bills when the module is on.
  - BBB-081: Settings have two parts: App and Finances.
  - BBB-082: The full NBP currency list from the start, also in onboarding; a currency not on the NBP list can be added and its rates entered by hand.
  - BBB-083: Selling and handing over a property are at the bottom of the property page; list actions are icons.
  - BBB-084: A property's purchase price and date are its first valuation.
  - BBB-085: Property types (apartment, house, semi-detached house, plot), editable in Settings and in Properties.
  - BBB-086: Expense categories for properties: a separate category list for property expenses and one "Properties" line in the budget and on the dashboard.
  - BBB-087: The bills board shows tooltips on cells instead of a legend.
  - TST-037: Fix: the bills status column on a property page is now just "Status".
  - TST-038: Fix: the "Add" and "Cancel" buttons of the custom currency form have equal widths.
  - TST-032: Fix: notifications are in the bottom right corner, above dialogs, and all disappear after 4 seconds (errors and those with Undo too). They move up only when they would otherwise cover the bottom buttons of a loaded dialog, and clicks go through them (except on their own buttons). After a backup or a CSV export they show only the file name.
  - TST-039: Fix: confirmations are short questions (e.g. "Delete this transaction?") without the undo sentence, and the name of the account, category or rule is in bold.
  - TST-041: Fix: on large screens pages use the full window width, and Help (including "What's new") is wider.
  - BBB-093: Quick add has two columns and never needs scrolling: description, property and category on the left, account, date, Repeat and amount on the right; the cursor starts in the description.
  - BBB-092: Quick add, the recurring rule and the bill dialog have an "Edit categories" link next to the category; if something was already entered, the app asks first.
  - TST-033: Fix: a value-increasing outlay dated on the day of a valuation (or the purchase) is added to that day's value.
  - TST-040: Fix: "Increases property value" can be ticked for own-use properties too.
  - BBB-094: The property filter is empty by default and shows everything; "Properties only" shows only costs and income assigned to properties, on the dashboard too.
  - TST-034: Fix: bill trends count a payment in the period it pays (as on the bills board), not in the month of the transaction date.
  - TST-036: Fix: the 12-month average of a new bill divides by the periods already due or paid, not by 12.
  - TST-035: Fix: in bill trends a property has the same colour, line style and marker in every bill.
  - BBB-090: The Bills page lists new problems (missing bill, unusual amount) with an "OK, got it" button; the badge comes back only for a new problem. A backup is made before the database upgrade.
  - BBB-091: On the bills board, clicking anywhere in a row outside a status cell or a link shows the bill's payment history for the property (date, amount, period, link to the transaction); a status cell opens its period.
  - BBB-096: The "Month" tab is now "Transactions". Clicking the month name opens a month and year picker with "Whole year" (the year's transactions, sums, budget and balances); a search with no results offers the whole year, then all years.
  - BBB-095: Transactions can be filtered by categories, accounts and a date range (slider); active filters show as chips and "Clear filters" removes them at once.
  - TST-043: Fix: bill problems on the Bills page are listed one under another with their full text.
  - BBB-097: Delete buttons in dialogs are solid orange with white text in the light and dark themes.
  - TST-044: Fix: the category list for properties is called "Expense categories for properties" everywhere.
  - TST-042: Fix: the dialog for adding and editing a transaction fits a small screen without scrolling; only a long list of split lines scrolls, and errors show at the top of the dialog.
  - BBB-098: In Transactions you choose a property in the "Filters" panel; "Clear filters" clears this choice too.
  - BBB-099: The dashboard has the same filters as Transactions: property, categories, accounts and a date range. Its figures and charts show the selected data, and net worth is hidden then; the top bar still shows the whole budget.
  - BBB-100: The dashboard has an income map by category and month, like the spending map. Numbers on both maps are easier to read, and long category names wrap.
  - TST-045: Fix: large amounts on the dashboard cards fit in a narrow window too.
  - TST-046: Fix: the currency of an account in use (for example, one with transactions) can't be changed, so saved amounts keep their meaning.
  - BBB-104: The spending map on the dashboard takes the full width, with the list of expenses by category above it.
  - BBB-101: Refunds: you can refund all or part of a saved expense to one or more accounts. The expense drops in the month of the purchase, the money returns to the accounts on the refund date, and a refund never counts as income. A backup is made before the database upgrade.
  - TST-048: Fix: the "Any" option in the property filter starts with a capital letter.
  - TST-047: Fix: a currency added to the rates list with "+ Currency" can be removed from the list right away (saved rates stay).

## 2026-11-29 - Retest of BBB-038 and phase 4 full run (tester)

BBB-038 (property filter, 02161dd) and b833d69 (Properties module no longer marked "in preparation") retested in the phase-end full run at 5718448: `npm run check` 0 errors, `cargo test` 99/99, all 18 E2E specs green, 228/228, run one spec per command: asset-field 13, capex-value 13, data 15, help 11, layout 8, onboarding 15, photo 12, profiles 20, properties 27, property-detail 17, property-filter 11, property-month 15, recurring 6, search 7, smoke 6, toasts 4, transactions 19, undo 9. Phase 4 adds no migration (the last one is 0003, already checked on a copy of real data). BBB-038 Done. Phase 4 moves to In test: every ticket is Done, and it waits for the owner's manual checks (dark theme PROP-13, VAL-14, PASSET-14, PMON-16, PDET-18, CAPX-14, PFLT-12; dashboard DSH-01..03 by hand) and for the version bump at the release she decides on.

## 2026-11-29 (TST-022)

Esc closes Quick add wherever focus is: the handler moved from the dialog element to the window while the dialog is open. Before, clicking a description suggestion (the button disappears) or a failed save (Save briefly disabled) dropped focus to the page body and Esc never reached the dialog. Focus is now also kept in the dialog: after a suggestion it goes to the description field, after a failed save back to the element that had it, else the amount field. The Properties page Esc handler (property and valuations dialogs) skips while Quick add is open, so one Esc closes only Quick add. The `N` shortcut was already blocked while Quick add is open. Spec: keyboard line added under Quick-add dialog.
- E2E for TST-022: TX-30..32 in `e2e/transactions.spec.ts` (22/22), PROP-14 and VAL-15 in `e2e/properties.spec.ts` (29/29), PASSET-07/09/12 now close with Esc (asset-field 13/13). Open, not in scope: Quick add has no focus return to its opener; one Esc closes Quick add even with the suggestion list open.

## 2026-11-29 - Retest of TST-022 (tester)

TST-022 (Esc in Quick add, a32be5c) retested: `npm run check` 0 errors, E2E `transactions.spec.ts` 22/22, `properties.spec.ts` 29/29, `asset-field.spec.ts` 13/13. Code read: the window-level Esc handler exists only while Quick add is mounted, the properties page ignores Esc while Quick add is open, and N is blocked while Help is open, so one Esc closes one layer. Status Done.

## 2026-11-29 (BBB-039)

Bill schedules on the property page (developer; the owner was away, so the simplest defaults were taken and are recorded here):

- No migration. `active_from` is stored as `YYYY-MM-01` and is the anchor month: bimonthly, quarterly and yearly periods count from it (every 2/3/12 months). The dialog asks for "Pierwszy okres" / "First period" (a month, default the current calendar month).
- Due day 1-31; in a shorter month the due date is the month's last day.
- 12-month average = this property's operating expenses in the category over the 12 months up to the month selected in the KPI bar (the page period), in the base currency, divided by the number of periods in 12 months (12 / 6 / 4 / 1), rounded. A fixed expected amount is also in the base currency. `expected_amount` NULL means "use the average".
- One schedule per property and category at any time (overlapping ranges are refused, `bill_schedule_exists`); several categories per property are fine.
- Only operating expense categories can be expected bills (capital outlays and income are not bills), and only on properties (`real_estate`/`other`, not vehicles); none can be added to an archived property. Vehicle bills wait for the Vehicles module.
- Remove = delete with undo when the schedule never had a due date before today; otherwise it is ended (`active_to` = today, after a confirm) so BBB-040 can keep the history. Ended schedules are not shown on the property page. Editing keeps `active_to`.
- Grace days are editable (0-60, default 7). The mockup's "co pół roku" / "every 6 months" frequency and the per-schedule "Nietypowa od (±%)" field are left out: the schema allows four frequencies and ADR-0008 fixes the threshold at 20%.
- The bills card spans the full width under capital outlays and the comparison (the mockup's half-width card is too narrow at 960 px).
- Categories: deleting a category used by a schedule is refused (`category_in_use`, the message now also mentions property bills); merging moves schedules to the target category.
- Open question 1 (granularity) narrowed: for now the four frequencies with a due day, no meter readings or settlement periods; a yearly gas settlement is an ordinary expense line.
- Not in this ticket: status, bills board, dashboard widget, sidebar badge (BBB-040), recurring link (BBB-041), trends (BBB-042).
- Fix round after the BBB-039 test writing: Settings counts bill schedules as category usage (label "rachunek" / "bill"; Delete hidden, Merge and Archive offered). A merge that would leave two overlapping schedules for one property and category is refused with `merge_bill_conflict` (simplest safe rule: no automatic ending or dropping of the user's schedules; she ends or removes one on the property page first). `update_bill_schedule` with another `asset_id` now returns `bill_asset_mismatch` instead of `not_found`.
- Coordinator defaults for BBB-039 (owner away): ended schedules are hidden on the property page; "every 6 months" and a per-schedule "unusual" percentage are left out (would need a migration; the threshold stays at 20% per ADR-0008); vehicle bills wait for the Vehicles module; the first period defaults to the current month.
- E2E for BBB-039: BILL-01..14 and 16 in `e2e/bill-schedules.spec.ts` 15/15 after the fix round (Settings counts bill schedules as usage, merge_bill_conflict, bill_asset_mismatch); property-detail 17/17, data 15/15, undo 9/9, layout 8/8.

## 2026-11-29 - Retest of BBB-039 (tester)

BBB-039 (bill schedules, dd1b70f) retested: `npm run check` 0 errors, `cargo test` 108/108, E2E `bill-schedules.spec.ts` 15/15, `data.spec.ts` 15/15 (category use and merge with schedules), `property-detail.spec.ts` 17/17. The table `bill_schedules` already exists in 0001, so there is no migration. Every error code in `bills.rs`, plus `merge_bill_conflict` and `category_in_use`, is translated in both languages. Status Done; BILL-15 (dark theme and keyboard) goes to the owner's manual checks. Roadmap row 5 -> In progress.

## 2026-11-29 (BBB-040)

Bills board, status, sidebar badge and dashboard widget (developer; the owner was away, so the simplest defaults were taken and are recorded here):

- Migration `0004_bill_skips.sql`: `bill_skips(schedule_id, period 'YYYY-MM')` with primary key `(schedule_id, period)` and `ON DELETE CASCADE`; applied by `PRAGMA user_version` like the others, so 0.0.3 databases and older `.bbb` files are upgraded on open/import.
- Period window (coordinator decision, replaces the first calendar-month version): by transaction date, from the day after the previous period's deadline to this period's deadline (deadline = due date clamped to the month end + grace days), inclusive. The previous period is the virtual due month `M - step`, also before `active_from`, so every window has the same shape. Windows touch without overlap or gaps: due the 28th and paid the 3rd of the next month with 7 grace days counts for its own period; a payment after the deadline counts for the next period.
- Statuses: not applicable (a skip row) > unusual > paid > missing (today after due date + grace days) > pending; months that are not due months show "no due date". Ended schedules have statuses only for due dates up to `active_to`; months before `active_from` have none. Schedules of archived properties are left out of the board, the badge and the widget.
- Unusual reference = the expected amount: the fixed amount when set, else the average of the lines dated in the 12 months before the window start (window start - 12 months .. the day before), divided by the periods in 12 months; the period itself is excluded so a high bill does not raise its own reference. Exactly 20% is not unusual; with an expected 0 (no history) nothing is unusual. Same line source as the BBB-039 average (operating expense lines of the property and category, base currency, no transfers or capital lines).
- Badge = missing + unusual in the month selected at the top (not all six shown months; confirmed by the coordinator), for all properties (the property filter does not apply, like the KPI bar). The Bills item is visible with the Properties module on and at least one schedule (ended or on an archived property included).
- Board filters list a bill when any of the six shown months has that status (the mockup used only the last month; any month is more useful for catching last month's missing bill).
- "Not applicable" is set per bill and due month from the details panel (choose a cell); the mockup's per-row button and the side schedule editor were left out (width at 960 px; schedules stay on the property page). Unmarking is allowed for any stored month.
- The board honours the BBB-038 property filter (shared select); the dashboard widget too. The widget is hidden when nothing is missing or unusual in the selected month.
- Property page: a status column for the selected month in the Bills card. Fix round after E2E (BOARD-11): a listed bill without a period in that month (starts later, or the month is before its start) shows "Not due this month"; the page asks `bills_board` with its own `asset_id`, which also includes an archived property, so an archived property's own page keeps showing statuses (simplest consistent choice: the page lists those bills, BILL-09) while the board, the badge and the dashboard still leave archived properties out. The English badge name uses "1 needs attention" for one bill (key `nav.bills_attention_one`; the i18n has no plural mechanism, Polish "do sprawdzenia: N" needs none). The warning on the properties list rows ("Nietypowa kwota: gaz") is not built (coordinator: skip).
- New error code `bill_not_due` (marking a month without a due date).
- E2E for BBB-040: BOARD-01..14 in `e2e/bills-board.spec.ts` 14/14 after the fix round (status "Not due this month" on the property page, archived property page shows its statuses, EN singular badge name); bill-schedules 15/15 (status column), property-detail 17/17, property-filter and smoke 17/17, properties 29/29, layout 8/8, HELP-06 upgrade cases 2/2; BOARD-12 upgrades a 0.0.3-shaped profile to user_version 4.

## 2026-11-29 - Retest of BBB-040 and upgrade check for migration 0004 (tester)

BBB-040 (bills board, b1d476e) retested: `npm run check` 0 errors, `cargo test` 118/118, E2E `bills-board.spec.ts` 14/14, `bill-schedules.spec.ts` 15/15, `property-filter.spec.ts` 11/11, `layout.spec.ts` 8/8, `smoke.spec.ts` 6/6, `help.spec.ts -g HELP-06` 2/2.

Upgrade check on a scratch copy of the owner's real profiles. Both copies were at user_version 2, the 0.0.3 schema. Migrations 0003 and 0004 were applied in order the way the app applies them. Result: both profiles went from v2 to v4, with integrity_check ok, 0 foreign key violations and row counts unchanged in every table. The new tables are `profile_photo` and `bill_skips`. The copy was deleted afterwards and the real folder was only read.

Status Done; BOARD-15 (dark theme and keyboard) goes to the owner's manual checks. Known date-dependent tests: BOARD-02 skips itself on the 1st of a month, and the BOARD-12 badge assumes a day after the 10th. A full run on those days may need a note.

## 2026-11-29 (BBB-041)

Bills from recurring transactions (developer; the owner was away, so the simplest defaults were taken and are recorded here):

- No stored link and no migration: a recurring rule pays a bill schedule when its template is an expense with a line of the schedule's property and category. The BBB-040 status already counts any such line dated in the period window, so a confirmed occurrence (an ordinary transaction) marks the period paid and an automatic rule does it when it runs; a skipped occurrence creates nothing and the period stays missing/pending. A `recurring_rules.bill_schedule_id` column would only duplicate this and could disagree with the lines, so it was not added. The 0.0.3 upgrade path is untouched (user_version stays 4).
- The link holds while the schedule is open (`active_to` NULL); the property page lists only rules that still have an open or future occurrence.
- Bills board details offer "Potwierdź płatność z <date>" / "Confirm the payment of <date>" for a missing or not-yet-due period when a linked rule that needs confirmation has a due, unhandled occurrence dated in that period's window (the earliest one); it calls the existing `confirm_recurring`. Automatic rules are not offered.
- The link is shown in the Month view due rows, the Settings recurring list, the property page Bills card and as a status hint in Quick add when Repeat is on. The rule's frequency is not compared with the schedule's: an occurrence counts for whatever period window holds its date (same as a manual payment).
- Not built (to keep the ticket S): a "Create recurring transaction" button prefilled from a schedule (would need Quick add prefill and a schedule-to-repeat frequency mapping; "every 2 months" and "every 3 months" exist in Repeat, so it can be added later without schema changes).
- Fix round after E2E (RBILL-08): the board no longer offers "Potwierdź płatność z <date>" for any period of an ended schedule (`active_to` set); its cells keep their statuses, and `list_bill_schedules` returns no linked rules for it. For consistency the Settings recurring list shows no "Opłaca rachunek" on an ended rule (no next date); a still-pending occurrence of a rule past its end date keeps the hint in the Month view because confirming it still pays the bill.
- Coordinator defaults for BBB-041 (owner away): no stored link (property + category match is enough); a "Create recurring transaction" button prefilled from a bill was left out to keep the ticket small; an ended schedule offers no recurring payment (RBILL-08 fix).
- E2E for BBB-041: RBILL-01..11 in `e2e/recurring-bills.spec.ts` 11/11 after the fix; recurring and bills-board 20/20, bill-schedules 15/15, transactions 22/22, asset-field 13/13, layout 8/8.

## 2026-11-29 - Retest of BBB-041 and of the date-independent bills board tests (tester)

BBB-041 (recurring expenses pay bills, 552cf19) and 33f01fe (BOARD-02 and BOARD-12 no longer depend on the day) retested on the current build: `npm run check` 0 errors, `cargo test` 126/126, E2E `recurring-bills.spec.ts` 11/11, `recurring.spec.ts` 6/6, `bills-board.spec.ts` 14/14, `bill-schedules.spec.ts` 15/15, `transactions.spec.ts` 22/22, `asset-field.spec.ts` 13/13. Status Done; RBILL-12 goes to the owner's manual checks. Follow-up for the developer: RBILL-07 should assert that an ended rule no longer shows "Opłaca rachunek" in Settings.

## 2026-11-29 (BBB-042)

Bill price trends (developer; the owner was away, so the simplest defaults were taken and are recorded here):

- Place: one card "Trend rachunków" / "Bill trends" at the bottom of the bills board (not in the details panel and not on the property page): comparing properties for one bill needs all properties at once, which only the board has. Bill select (categories with a schedule in the period) and 12 / 24 months ending with the selected month (default 12).
- Values per calendar month of the transaction date, not per bill period window: simpler to read as a price trend and to check against the Month view. Same lines as the bill status (operating expense lines of the property and category, base currency via the stored rate, no transfers or capital lines). A month without a line is `null` ("–" in the table, no point); the line joins the points across such months so bimonthly or quarterly bills stay one line.
- Series: only properties with a schedule of that category overlapping the period (ended ones too); properties without a schedule are left out even if they have such expenses. Archived properties are left out, like the board; the BBB-038 property filter narrows the series and the bill list in the UI (one command for all categories, filtered on the client).
- No expected amount reference line: it differs per property (fixed or average) and would double the number of lines; the board's details panel still shows it per period.
- Accessibility: SVG `role="img"` with title and description, legend list, a "Pokaż tabelę" / "Show table" toggle with the exact values, each property with its own dash pattern and marker shape besides the colour. Six new categorical tokens `--series-1..6` in `theme.css` (light and dark sets, checked with a CVD and contrast palette validator; light colours are below 3:1 contrast on white, relieved by markers, legend and table). More than six properties on one bill would repeat a colour/dash/marker set; the client has five.
- No new dependency, no migration (user_version stays 4).

## 2026-11-29 - Owner answers after the night run

- Valuations are entered by clicking the value itself; that is how it already works, with the value cell as the button.
- Future-dated valuations are not allowed: TST-023.
- Archiving a property is a strange concept. Replace it with "Sell" (the money goes to an account) and "Hand over" (no money): BBB-074, phase 4 reopened (In progress).
- The Bills badge counting only the selected month is fine.
- The skipped bills mockup items (warning on the properties list, per-row "not applicable", side schedule editor) are not wanted now; kept under Ideas.
- The Windows installer on the client's laptop works after file Properties > "Unblock", with no SmartScreen prompt then. In Edge the "Keep anyway" option is well hidden. README update: BBB-075.
- Bug from the client's laptop: "Skip for now" on the accounts step still opens the new account form: TST-024.
- After phase 5 the owner tests every feature by hand from a Polish checklist (untracked working file `docs/testing/manual-test-pl.md`); fixes follow, then one release.
- Coordinator defaults for BBB-042: no expected-amount reference line, no trend on the property page, values per calendar month of the transaction date, properties without a schedule of that bill get no line. Fixed after E2E: the chart is named by its title only and described by the range text (aria-describedby).
- E2E for BBB-042: TREND-01..07 in `e2e/bill-trends.spec.ts` 7/7 after the fix; RBILL-07 now asserts an ended rule has no "Pays the bill" line in Settings (recurring-bills 11/11); bills-board 14/14, property-filter 11/11, layout 8/8.

## 2026-11-29 (TST-024)

- "Skip for now" / "Pomiń na razie" on onboarding step 3 still finishes the wizard with no accounts and lands on Accounts, but no longer opens the "New account" form: the user chose not to add an account. The empty state text and the "New account" button offer adding the first one. Skip on step 4 and Finish are unchanged.
- The `/accounts?new=1` query parameter was used only by this path and is removed.
- E2E impact: helpers and tests that cancel the "New account" form after skipping onboarding must stop doing so (ONB-08b and the skip helper in `e2e/helpers.ts`).

## 2026-11-29 (TST-023)

- **Owner decision:** a manual property valuation cannot be dated after today (open question from the BBB-033 retest). The valuation date field gets `max` = today, and `save_asset_valuation` takes `today` from the front end (local date, same pattern as bills and recurring) and refuses a later `date` with `valuation_in_future` ("Wycena nie może mieć daty z przyszłości." / "A valuation cannot be dated in the future."). Checked after the date format, also when editing.
- **Existing future rows:** manual valuations already stored with a future date are kept (no migration), still listed and counted from their date on; they can be deleted, and saving one again (value or date) needs a date no later than today.
- **Capitalised increments unchanged:** a flagged capital outlay (BBB-037) still counts from its transaction date, which can be in the future; the list can show a future "as of" date only for such increments or old manual rows.
- Unit test `refuses_manual_valuations_dated_after_today`; other asset tests pass a fixed test date. E2E that save future valuations or call `save_asset_valuation` without `today` need updating by the test writer.

## 2026-11-29 - Retest of BBB-042 (tester)

BBB-042 (bill price trends, e414418) retested: `npm run check` 0 errors, `cargo test` 129/129, E2E `bill-trends.spec.ts` 7/7, `recurring-bills.spec.ts` 11/11 (RBILL-07 now asserts that an ended rule shows no "Pays the bill"), `bills-board.spec.ts` 14/14. Status Done. Every phase 5 ticket is now Done; the phase moves to In test. The full suite runs after TST-024, TST-023, BBB-075 and BBB-074, followed by the owner's manual test (TREND-08 included).
- E2E for TST-023 and TST-024 (one test writer, one build): every spec in e2e/ run one at a time, 22 files, 281/281. Coordinator defaults: after "Skip for now" on step 3 the app stays on Accounts (no dialog); the unused /accounts?new=1 hook was removed; old future-dated manual valuations are kept and count from their date.

## 2026-11-29 - Retest of TST-023, TST-024 and BBB-075 (tester)

TST-024 (9c9461c..4ffb39b, Skip on the accounts step opens Accounts with no form) and TST-023 (valuations cannot be dated after today, `valuation_in_future` translated PL/EN) retested: `npm run check` 0 errors, `cargo test` 130/130, E2E `onboarding.spec.ts` 16/16, `smoke.spec.ts` 6/6, `properties.spec.ts` 29/29, `property-detail.spec.ts` 17/17 (the developer also ran all 22 specs, 281/281). BBB-075 (07d378b) README read: the Edge path "..." > Keep > Show more > Keep anyway and Properties > Unblock in PL and EN, with the SmartScreen steps kept as a fallback. All three Done, fixed in 0.1.0. Minor note for the owner's manual test: editing a valuation that was dated in the future before this fix keeps its date, and the browser's date limit stops the save without an app message until the date is moved. Only data entered before the fix is affected, so no ticket.

## 2026-11-29 (BBB-074)

"Archive" on a property is replaced by "Sell" and "Hand over" (owner decision 2026-11-29). Developer defaults while the owner was away, recorded in ADR-0020:

- **Storage:** migration 0005 adds `disposal` (`sold` / `handed_over`), `sale_price`, `sale_account_id`, `sale_transaction_id` and `disposal_note` to `assets`. For properties `archived_at` now holds the disposal date (`YYYY-MM-DD`), so every existing "archived" rule (net worth, property field, bills board, badge, trend, new bill schedules) keeps working without change. `set_asset_archived` is removed; new commands `dispose_property(id, input, today)` and `undo_property_disposal(id)`.
- **Existing archived properties** are migrated to `handed_over` on the date they were archived (time dropped). No sale price is invented; the user can undo and sell instead. Archived vehicles and other non-property assets are untouched.
- **Booking the sale:** an `income` transaction on the chosen account with the sale price and no transaction lines, description "Sprzedaż: <name>" / "Sale: <name>" (profile language). `account_movements` counts it (balance and net worth), `line_values` does not, so it never reaches income, operating result, savings rate, budget, property month/detail or bills. No new kind or category class. The month view lists it under Incomes with "Sprzedaż nieruchomości" / "Property sale", leaves it out of the day total and links it to the property page instead of the edit dialog; editing or deleting it via the API is refused (`sale_transaction_locked`); it is not a description suggestion and not shown under the property filter. A price of 0 records the sale without a transaction.
- **Sale price currency:** the currency of the chosen account (the dialog label shows it). Accounts offered: active, not loans.
- **Dates:** the disposal date cannot be after today (`disposal_in_future`), like valuations. No check against the purchase date.
- **Net worth timing:** the property counts up to the day before the disposal date (same as the old archived rule); the sale money counts from the sale date.
- **History rules:** detail page, valuations and transactions stay. Property month figures now include a disposed property in every month up to and including its disposal month (rows and totals) and leave it out afterwards; the list shows those figures in a "W tym miesiącu" / "This month" column of the "Sprzedane i przekazane" / "Sold and handed over" group, and the summary cards appear whenever the month has any property with figures. The cost comparison on the detail page keeps "active properties plus this one". Bills board, badge and trend keep leaving disposed properties out; their bill schedules are not ended automatically.
- **List:** the disposed group is always shown when it is not empty (no "Show archived" toggle any more), with the status "sprzedana <date> za <price>" / "sold on <date> for <price>" or "przekazana <date>" / "handed over on <date>" and the note. The detail page header shows "Sprzedana <date> za <price>" / "Przekazana <date>".
- **Undo:** "Cofnij" / "Undo" on a disposed row (after a confirm) deletes the sale transaction and makes the property active again. There is no edit of a disposal: undo and sell again.
- BBB-070 (realised gains) is not built; it can use `sale_price`, `sale_account_id` and the disposal date.
- E2E impact (for the test writer): every helper that calls `set_asset_archived` must call `dispose_property` instead (`{ disposal: 'handed_over', date, price: null, account_id: null, note: '' }` plus `today`); the archive/restore UI, the "(zarchiwizowana)" / "(archived)" suffixes and the old `asset_archived` text are gone; PMON-09 expected the old "archived properties disappear from every month" rule.
- Coordinator defaults for BBB-074 (owner away from the keyboard): a disposal date before the purchase date is not refused; open bill schedules are not ended automatically (the board leaves the property out); migrated archived properties show as handed over with no price (a past sale needs undo, then sell); the sale is counted under the "Przychody" / "Income" chip with its own category line.
- E2E for BBB-074: DISP-01..13 in `e2e/property-disposal.spec.ts` 13/13 after the suggestion fix (DISP-13); all other specs one at a time 281/281 before the fix, transactions 22/22 after it.

## 2026-11-29 (tester: retest of BBB-074, phase 4 and 5 full run)

- BBB-074 retested at f55f8e1, debug exe newer than every changed source file. `npm run check` 0/0, `cargo test` 137/137.
- Upgrade check on a read-only copy of the owner's two real profiles: v2 -> v5 (0003, 0004, 0005), integrity ok, no foreign key errors, row counts unchanged; neither profile had archived assets, so the "archived -> handed_over" update is covered only by unit tests and BOARD-12. The copy was deleted.
- Code read: a sale books an `income` transaction without lines, so it moves the balance and net worth but no income, result, savings rate, budget or property figures; the sale cannot be edited or deleted (`sale_transaction_locked`); undo removes it. Every new error code has PL and EN text.
- Full E2E run, one spec per command: 294/294. In the first pass ACC-15 and ACC-17 failed with no internet and PASSET-08 failed when the browser closed during a 38-minute stall; both specs passed on rerun (transactions 22/22, asset-field 13/13). Not filed.
- Minor note, no ticket: the account check for a sale (active, not a loan) refuses archived accounts in Rust, but the "not a loan" rule is only in the dialog's account list.
- BBB-074 -> Done. Phases 4 and 5 -> In test, waiting for the owner's manual test (`docs/testing/manual-test-pl.md`, local, not committed).

## 2026-11-29 (owner manual test of phases 4 and 5, first round)

The owner tested the app by hand on a separate test data folder (debug build, empty profile). Decisions and findings:

- **Bugs filed:** TST-025 (P1, recurring with a past start date adds only the first occurrence), TST-026 (P2, native `confirm()` dialogs, 10 places), TST-027 (P2, split cannot be removed), TST-028 (P2, Ctrl+Enter after a failed save), TST-029 (P2, bill paid after the due date in its month stays missing), TST-030 (P3, KPI bar shrinks and wraps with free space), TST-031 (P3, properties explanation text cut off).
- **Changes requested:** BBB-076 (merge behind an icon), BBB-077 (recurring rules edited in a dialog, end date when adding), BBB-078 (remove the backup folder choice), BBB-079 (CSV with `,` and `.`), BBB-080 (help tour for Properties and Bills), BBB-081 (Settings split into an app part and a finance part), BBB-082 (currencies outside the NBP list), BBB-083 (property actions as icons; sell and hand over on the detail page), BBB-084 (purchase price as the first valuation), BBB-085 (editable property types), BBB-086 (property cost categories), BBB-087 (bills board tooltips instead of a legend).
- **Property cost categories (BBB-086):** property costs get their own editable category list (rent, heating, electricity, water, internet, equipment...), used by bill schedules and by Quick add when a property is chosen. Owner answer: these costs still count as expenses (expenses, result, savings rate, KPI); the budget shows them as one "Properties" line. The current rule "a category used by a bill cannot be deleted" is superseded.
- **CSV (BBB-079):** owner answer: comma separator and dot decimals, accepting that a double click in Polish Excel may not split columns.
- **Backward compatibility:** the owner says the app has no production installs yet, so changes do not need to keep old settings (e.g. the custom backup folder). Data must still carry over or fail with a visible message, never silently.
- **Not a bug:** description suggestions work; the owner did not know how to trigger them (type the start of a description used before, then pick it from the list).
- Phases 4 and 5 are back In progress. The properties and bills sections of the manual test wait for BBB-083..087 and TST-029..031; the owner tests them after these changes.

## 2026-11-29 (TST-025)

Recurring transaction with a past start date (developer):

- **Cause:** the rule's due dates (start date up to today, after `last_generated`) were already right, and the Month view already listed the past occurrences of a rule that needs confirmation. An automatic rule, however, generated its missed occurrences only in `run_auto_recurring` at app start, so right after Quick add only the saved transaction existed and the later dates appeared only after a restart, in their own (past) months, with no notice.
- **Fix:** new command `catch_up_recurring(id, today)`, called by Quick add right after `create_recurring` (which still returns the rule id, so tests that use that id keep working); `update_recurring` takes an optional `today` (same pattern as bills; without it nothing is generated until the next start) and does the same catch-up after saving. Both return `{ created, pending }`. For an automatic rule they create every due occurrence after the start date up to today and the end date right away, each as its own transaction with its own date and a `created` occurrence row (so app start does not create them again). Switching a rule to automatic in Settings therefore also adds the waiting occurrences at once (skipped ones stay skipped). `run_auto_recurring` at start is unchanged and still catches up rules that fell behind.
- **Past due items:** no change in the Month view: the "Do potwierdzenia" / "To confirm" card lists every due item of every month, oldest first with its date, whichever month is open, so past occurrences are reached from the current month. Confirming one creates the transaction in its own month.
- **Next date:** `next_date` stays "the earliest occurrence not yet handled": for an automatic rule after the catch-up it is the first one after today (7 November in the ticket's example); for a rule that needs confirmation it is the oldest pending item until it is added or skipped (RBILL tests rely on this).
- **Notice (coordinator decision):** the owner complained that occurrences went by without notice, so Quick add shows a success toast "Dodano też wcześniejsze wystąpienia: N." / "Earlier occurrences added too: N." after an automatic catch-up and an info toast "Wcześniejsze wystąpienia czekają na potwierdzenie w widoku Miesiąc: N." / "Earlier occurrences wait for confirmation in the Month view: N." for a confirmed rule with past occurrences; Settings shows the first one when switching a rule to automatic (or a new end date) adds occurrences. Keys `recurring.earlier_added`, `recurring.earlier_pending`. The count is returned by the command, not computed in the UI.
- Coordinator decisions: the next date of a confirmed rule stays the oldest pending occurrence; a failed catch-up after the first transaction was saved shows its error in Quick add (the transaction and the rule stay), as before for the rule itself.
- No migration.
- E2E for TST-025: REC-18..24 in `e2e/recurring.spec.ts` 13/13 (REC-02, REC-06 and CAPX-11 also check the new toasts); recurring-bills 11/11, capex-value 13/13, toasts 4/4, transactions 22/22, data 15/15.

## 2026-11-29 (TST-026)

In-app confirmation dialog instead of the browser's native `confirm()` ("Komunikat z witryny tauri.localhost"):
- **One component, one helper:** `src/lib/components/ConfirmDialog.svelte`, mounted once at the end of the layout (z-index above Quick add, Help and page dialogs), driven by `ask({ title, message, confirmLabel, danger })` in `src/lib/confirm.svelte.ts`, which returns a promise of true/false. Call sites changed from `if (!confirm(x)) return` to `if (!(await ask(...))) return`. A second `ask` while one is open cancels the first.
- **Uses (all 10):** Quick add delete, account archive with a balance, account delete, budget copy and set from averages, undo of a property sale or hand-over, ending a bill, backup restore, category merge, recurring transaction delete. Each has its own title and an action-named confirm button; existing messages are kept, except recurring delete, which used the generic "you can undo it for a few seconds" text although it has no undo: it now says that transactions already added stay and it cannot be undone. A cancelled merge resets the "Merge into…" select.
- **Danger rule:** the confirm button uses the red danger style when the action deletes or replaces data (delete, overwrite a plan, undo a sale, restore a backup, merge); archive, end a bill and undo a hand-over use the primary button.
- **Focus and keys (one rule for all):** focus starts on the confirm button, as with the native box, so Enter confirms; Tab and Shift+Tab cycle between Cancel and the confirm button; Enter on Cancel cancels; Esc and a scrim click cancel; focus returns to the opener if it still exists. The dialog listens to `keydown` on the window in the capture phase and stops propagation, so while it is open no key reaches anything else: Esc closes only the confirmation (Quick add, property, valuation, bill and Help dialogs underneath stay open), Quick add's Enter / Ctrl+Enter do not save, and `N` is blocked (the layout also checks the open dialog).
- **Docked toasts (BBB-071):** the confirmation scrim has `<Toasts docked />`. Docked toast stacks now register in a stack and only the topmost shows, so a toast is not shown twice when the confirmation opens over Quick add or a page dialog.
- Spec: new section "Confirmation dialog (TST-026)" under Persistent UI elements; the places that ask first refer to it with their titles and buttons.

## 2026-11-29 (tester: retest of TST-025)

- TST-025 at 6fb25c9, debug exe of 13:05 (newer than the changed sources). `npm run check` 0/0, `cargo test` 148/148; E2E recurring 13/13 and recurring-bills 11/11 on that build. Code read: an automatic rule creates every missed occurrence up to today right after Add (`catch_up_recurring`), a confirm-mode rule leaves them pending, with a toast in both cases.
- The developer rebuilt the exe with TST-026 work in progress at 13:31 and edited specs during the retest, so the later specs in the run (toasts, capex-value, data 7 failed, undo) ran on mixed code and do not count. Rule repeated to the developer: no build, E2E run or spec edit between "E2E done" and "retest done".
- TST-025 -> Done, fixed in 0.1.0.
- Coordinator defaults for TST-026: focus starts on the confirm button for every dialog (Enter confirms, like the native box); destructive actions use the existing red-text danger button; a scrim click cancels; only the topmost dialog shows docked toasts.
- E2E for TST-026: CONF-01..13 (new e2e/confirm.spec.ts and a fixture guard that fails any test opening a native dialog); every spec one at a time 312/312.

## 2026-11-29 (TST-027)

- **Cause:** in Quick add's split mode the "Usuń pozycję N" / "Remove line N" buttons were disabled while two lines were left, so the visible X could not undo a split; the only way back was the small "Jedna kategoria" / "Single category" link in the category heading.
- **Fix:** the remove buttons are always enabled. Removing one of the last two lines leaves split mode with the remaining line's category, property and "Increases property value" tick (same rule as the link, which uses line 1); the amount stays the total. Works for new transactions and for edits of saved splits (saved as one line). Focus after removal: the category select of the line now in that place (or the last line); after leaving split mode, the amount field, so Enter / Ctrl+Enter save (changed after E2E SPL-15/16: on the link, Enter re-split and Ctrl+Enter did nothing). The link text is kept so existing tests and habits are unaffected.

## 2026-11-29 (analyst: old Excel file, BBB-061 and BBB-062)

- **Template layout analysed.** The detailed analysis stays local.
- **Proposals decided by the owner:**
  - P1 (percentage of income to a goal): rejected.
  - P2: a credit card account type is added (BBB-088), without a "repay card" action.
  - P4: rules suggested from the profile's history (part of BBB-061).
- **Excel import decisions** ([ADR-0021](decisions/ADR-0021-temporary-excel-importer.md)):
  - one Excel file = one new profile; the import never writes into an existing profile;
  - the importer is general for the template layout and copies the data as it is; irregular bookings are not converted (the user fixes them by hand);
  - at the end a plain-text report lists what was not imported, warnings and what to check (no separate module);
  - rates: NBP rate of the transaction date;
  - all accounts and categories are imported, none archived or skipped;
  - no fixture from the real file in the repository;
  - the feature is temporary and will be retired after the owner's and the client's migration (Ideas in the backlog).
- **Requirements** for BBB-061 and BBB-062 written in [spec/features.md](spec/features.md) ("Import rules (BBB-061)", "Excel import (BBB-062, temporary)"); BBB-062 resized to L.

## 2026-11-29 (TST-029)

- **Cause:** a period window ran from the day after the previous deadline to this period's deadline (due date + grace days), so a bill due on the 10th with 7 grace days and paid on the 29th of the same month counted for the next month and its own month stayed "Brakuje" / "Missing".
- **New window rule (coordinator decision):** window end of a period = the later of the last day of its due month and its deadline (clamped due date + grace days); window start = the day after the previous period's window end (the previous period computed virtually before `active_from`, as before). The BBB-040 grace-in-next-month case still holds (due 28th, 7 grace days: October = 6 Oct..4 Nov, November = 5 Nov..5 Dec). For 2-month, quarterly and yearly bills the window covers the cycle months since the previous due month. The 12-month average reference and the recurring payment offer use the new window; the trend (calendar months) is unaffected.
- **Paid late:** a period whose earliest matching payment is after the deadline but inside the window gets the status `late`, "Zapłacone po terminie" / "Paid late" (short "późno" / "late", check mark with an outline). Order: skipped, unusual, late, paid, missing, pending. Decision: late counts as paid, so it is not in the sidebar badge, the dashboard card or the "missing" filter, and the board summary counts it under "paid"; no "Not applicable" button for it.
- Board cells: `deadline` is now always due date + grace days (it was the window end), plus new `window_start` and `window_end`.
- Side effect to note: a payment made early, before the due month starts (e.g. November's bill paid on 25 Oct with due day 10), now counts for the earlier period (October, as paid late) instead of the next one.

## 2026-11-29 (tester: retest of TST-026)

- TST-026 at c5806eb, debug exe of 13:31 (newer than the changed sources, unchanged during the run). `npm run check` 0/0, no Rust change. No `confirm()`, `alert()` or `prompt()` left in `src/`.
- E2E, one spec per command: confirm 11, transactions 22, undo 9, data 15, toasts 4, recurring 13, recurring-bills 11, properties 29, property-disposal 13, property-month 15, bill-schedules 15, capex-value 13, smoke 6: 176/176. The first background run was stopped for low memory after `npm run check`; rerun in smaller foreground batches.
- Owner rule (2026-11-29): after a low-memory kill, rerun only the specs that did not finish or failed.
- TST-026 -> Done, fixed in 0.1.0.

## 2026-11-29 (owner: E2E scope and batches)

- **E2E audit:** a read-only review by the tester proposed cutting the suite from 314 to about 85 tests in about 13 files (full run about 20 min instead of 60): drop per-language and per-feature 960x640 variants, repeated Esc/Cancel/scrim tests, restart checks and UI tests of logic covered by Rust unit tests (bills windows, capex, disposal validation, migrations, backups), merge tests with the same setup, merge bill-schedules/bills-board/bill-trends/recurring-bills into one bills spec, property-month/detail/filter into one, photo into profiles, confirm and toasts into undo, help into smoke. Tester's changes accepted by the owner: keep the whole layout spec, and replace the Polish-string E2E with a key comparison of pl.json and en.json in `npm run check`. Ticket BBB-089, after TST-027.
- **No permanent E2E per bug (owner):** tests written only for a bug fix (TST) are removed after the fix is accepted, including the ones for the bugs already done; a temporary test while fixing is fine.
- **Batches (owner):** E2E never runs after a single small bug. Similar bugs and features are grouped into a batch; per ticket only `npm run check` and `cargo test`; the related specs run once after the batch and the tester retests the batch as one. Recorded in `docs/process/agents.md` and the project instructions.
- **Excel analysis:** the detailed analysis stays local and is not committed.

## 2026-11-29 (BBB-086 ADR draft)

- Design note for property cost categories written as [ADR-0022](decisions/ADR-0022-property-cost-categories.md) (Proposed): `categories.scope` (`general` / `property` / `property_group`) instead of a new table, list switching in Quick add and splits, one "Properties" budget line, bill schedules on property categories only, migration 0006 with a backup, an all-or-nothing remap and a visible report. Open questions for the owner are listed in the ADR; no code yet.

## 2026-11-29 (BBB-086 ADR accepted)

- [ADR-0022](decisions/ADR-0022-property-cost-categories.md) accepted. Owner answers, all as recommended: one plan for the "Properties" budget row; one "Properties" item on the dashboard (categories only with the property filter); Equipment and Repairs capital by default; rent received stays general income; own-use property bills use property categories too, and the general defaults "Mieszkanie" / "Rachunki" stay in new profiles; the category is cleared when the property changes.
- Migration 0006 simplified (tester: no released version has properties or bills in use): backup before migrating, seed the group row and the 10 defaults; dev-build property lines, templates, rules and bill schedules move to the same-named default or a new property category, else the migration aborts with a visible error naming the backup. No conversion in place, plan summing or report dialog.
- E2E for batch 1 (TST-027, TST-029), one build: transactions 28/28 (after the focus fix: leaving split mode now focuses the amount field), asset-field 14/14, capex-value 14/14, confirm 11/11, bills-board 16/16, recurring-bills 11/11, bill-schedules 15/15, property-detail 17/17, layout 8/8. The SPL-11..16, PASSET-15, CAPX-15, BOARD-16/17 tests are TST-only and get removed after acceptance (owner rule).
- Privacy: a family detail in the analyst's ADR-0015 amendment was removed before committing (public repo).

## 2026-11-29 (TST-028)

- **Cause:** in the WebView a mouse click on a category chip focuses that button. The Enter / Ctrl+Enter handler sat on the dialog and skipped every key press whose target was a button or a select, so after choosing a chip (or a category from "More categories") Ctrl+Enter and Enter did nothing until a click elsewhere moved focus.
- **Fix:** Enter and Ctrl+Enter moved to the window-level handler of Quick add (with Esc, TST-022), so they work wherever focus is while Quick add is open. Ctrl+Enter always saves and adds another (Save when editing). Plain Enter keeps today's guards (ignored on buttons, selects and multi-line fields, and while composing text), with one exception: Enter on the already chosen category chip saves, Enter on an unchosen chip still chooses it. The confirmation dialog's capturing handler still stops the keys first.
- Checks: `npm run check` 0 errors, `cargo test` 155 passed; no E2E (batch rule).

## 2026-11-29 (TST-030)

- **Cause:** not a measuring bug. With Polish labels and a 15 000 000 zł net worth (plus its change), income and balance, the values need about 900 px at full size, while a 1280 px window leaves about 735 px next to the month switcher. `fit()` scaled the text and the gaps together to 70 % and then let the row wrap; the wrap is right-aligned, which leaves the empty space under the month switcher that the owner saw.
- **Fix:** `fit()` narrows the gaps between the values first (26 px to 12 px in 2 px steps) and only then shrinks the text (1 to 0.7), so the text keeps its size for longer. The fit also reruns after the app font finishes loading (`document.fonts`), so a measurement taken with the fallback font does not stay.
- Measured on a static copy of the bar in Edge (not E2E) with the owner's case: 1536 px full size and unchanged, 1440 px full size (was 95 %), 1366 px full size (was 85 %), 1280 px 80 % one row (was 70 %), 1200 px and below still wraps at 70 %. KPI-06 / KPI-07 expectations are unchanged.
- Not done, for the owner to decide: one row at full size at about 1280 px and below needs less content per row, for example the net-worth change under the value instead of next to the label (about 13 px taller bar) or compact amounts such as "15 mln zł".
- Checks: `npm run check` 0 errors, no Rust change; no E2E (batch rule).

## 2026-11-29 (tester: retest of batch 1, TST-027 and TST-029)

- First batch under the new rule: TST-027 at b06fe84 and TST-029 at a020887, debug exe of 15:14 (newer than the changed sources, unchanged during the run). `npm run check` 0/0, `cargo test` 155/155; E2E transactions 28/28, bills-board 16/16, recurring-bills 11/11 (the developer's own run of nine specs was also green).
- TST-027: the split can be left again; the remaining line keeps its category, property and capital tick, and focus goes to the amount, so Enter and Ctrl+Enter save.
- TST-029: a payment within the due month after the deadline is now "Paid late" and counts as paid. Open for the owner: a payment made before the due month starts counts for the previous period.
- TST-027 and TST-029 -> Done, fixed in 0.1.0. Their temporary E2E tests are removed in BBB-089.

## 2026-11-29 (BBB-076)

- Settings > Categories: the always-visible "Scal z…" / "Merge into…" list on each used category row is replaced by an icon button (new `merge` icon) with the tooltip "Scal z" / "Merge into" (new key `settings.merge_tooltip`) and the accessible name "Scal z…: <name>" / "Merge into…: <name>". The click shows the same native list in its place, focused and opened (`showPicker`, ignored when the WebView refuses it). The list offers the other active categories of the same kind, as before. Esc closes it and focuses the icon; leaving the list closes it.
- Picking a target closes the list and asks in the app's confirmation dialog (TST-026). Cancel, or a refused merge (e.g. `merge_bill_conflict`), leaves nothing selected and focus goes back to the icon. A merge that succeeds archives the category, so its row moves to the archived list.
- Decision: a native select revealed on demand instead of a custom popover or listbox, because it is keyboard-usable and accessible with no new component.
- Checks: `npm run check` 0 errors, no Rust change; no E2E (batch rule).

## 2026-11-29 (BBB-076 follow-up)

- After a successful merge focus moves to the merge icon of the next used category row (below the merged one), or to the categories heading when there is none (coordinator decision).

## 2026-11-29 (BBB-078)

- The backup folder choice (BBB-029) is removed: no "Zmień folder…" / "Change folder…", "Użyj domyślnego folderu" / "Use default folder", copy of existing backups or unavailable-folder fallback and warning (TST-012). Backups always go to `Documents/Bad Boy Budget/backups/<profile id>/` (or under `BBB_DATA_DIR`). Settings > Backups still shows the folder path, read-only, and "Open folder".
- Rust: `pick_backup_folder`, `set_backup_folder`, the copy and write-probe helpers and the folder dialog are gone; `backup_folder()` returns the path as a string; the daily backup result `fallback` is replaced by `moved`.
- A profile with a stored `backup_dir` is never changed silently: the first daily backup after the update goes to the default folder, then the setting is removed and `open_profile` returns `moved` with the old effective folder (`<chosen>/<profile id>`) and the default one. The app shows a warning toast that stays until closed ("Wyboru folderu kopii już nie ma, …" / "Choosing a backup folder is no longer available, …"), once. When the daily backup fails, the setting is kept and the message comes on a later opening; a profile without accounts gets the message without a backup. Old backups in the custom folder are left where they are (mentioned in the message). Restoring an old backup that still carries the setting removes it without a message.
- README (PL and EN): the backups row is no longer "default", and the note about changing the folder is replaced by "always this folder; copy it or let OneDrive back up Documents".
- Rust tests: the custom-folder tests were replaced by: daily backup always in the default folder once a day; a stored custom folder is ignored, reported once and removed; reported without accounts and kept when the backup fails; restore drops a stored folder. `cargo test` 151 passed, `npm run check` 0 errors; no E2E (batch rule).
- E2E touching the removed choice (for the test writer): `e2e/data.spec.ts` BAK-10 and its `backup folder` group helper (around line 151). Other uses of `BBB_E2E_DIALOG_PATH` (profile export/import in profiles, photo and onboarding specs) are unaffected.

## 2026-11-29 (BBB-079)

- CSV export (owner decision): `,` between fields and `.` as the decimal separator in both languages (before: `;` and a decimal comma for Polish). Amounts keep two decimals and a leading minus for expenses (`-1234.56`, `0.05`). Quoting follows RFC 4180: a field with a comma, a double quote, CR or LF is quoted and its quotes doubled; the header fields go through the same quoting.
- Kept: UTF-8 with BOM (so Excel recognises UTF-8 and Polish letters when it opens the file), CRLF line ends, the header row in the profile language and the column order, the file name and folder. The owner accepts that a double click in Polish Excel may not split columns; the Settings hint now says the file uses commas and a dot and to open it with Data > From Text/CSV (PL/EN).
- Rust: the CSV text is built by `transactions_csv(conn, year)`, separate from writing the file, so it is unit-tested: amounts (`1234.56`, `0.05`, `-0.05`, `-1234.00`, `0.00`), quoting (comma, quotes, LF, CRLF, semicolon not quoted, Polish letters untouched) and a whole export in Polish and English (header, comma separator, no `;`, year filter). `cargo test` 154 passed, `npm run check` 0 errors; no E2E (batch rule).
- README does not describe the format; the version history entry of the release that added the export is history and stays.
- E2E that read the CSV (for the test writer): `e2e/data.spec.ts` EXP-01/EXP-04/EXP-06 (English export; header, quoting of `Shop; "big"`, `-60.00` / `1000.00`), unchanged expectations apart from the Polish rule. Specs that only click "Export to CSV" and count files: `profiles.spec.ts` (around lines 337-361), `undo.spec.ts` (around line 289), `layout.spec.ts` MOD-04 (card only).

## 2026-11-29 (owner: TST-029 reopened, TST-030 layout)

- **TST-029 reopened:** a bill paid before its due month must not count for the previous period. Owner decision: a payment goes automatically to the oldest unpaid period of the schedule, and the bill cell details let the user move a payment to another period by hand (stored override). Back to To do, in batch 3 (bills).
- **TST-030:** owner chose option (a): the net-worth change moves to its own small line under the value, so the KPI bar stays one row at full size down to about 1200 px (bar about 13 px taller). No compact amounts.

## 2026-11-29 (TST-030, part 2)

- Owner chose option (a): the net-worth change moved from the label line ("Majątek netto +15 000 000 zł") to its own small line under the net-worth value; no compact amounts. The gap-first fit from the first part stays as the fallback.
- New structure of the net-worth item: `.kpi > .name` (label only), `.kpi > .value.num`, `.kpi > small.change.num` (class `income` when >= 0, `expense` when < 0), then the optional `.warn`. The old selector `.kpi .name small` no longer exists; use `header .kpi small.change` (for the test writer: KPI-06 / `addLongKpiValues`).
- Measured on the static copy in Edge (owner case, Polish, month "Listopad 2026"; bar height 91 px at full size instead of 78 px): 1536 px full size; 1366 px full size; 1280 px 95 %; 1200 px 80 %; all one row. 1100 px and 960 px wrap at 70 % (bar about 128 and 134 px tall, before 115 px), no header or page overflow. With "Październik 2026" (the longest month label) 1280 px is 90 % and 1200 px 75 %. Full size at 1200 px is not reachable with these values: the six values alone need about 750 px at full size with 12 px gaps, the room is about 650 px.
- Checks: `npm run check` 0 errors, no Rust change; no E2E (batch rule).
- E2E for batch 2 (TST-028, TST-030, BBB-076, BBB-078, BBB-079) ran as part of the BBB-089 slim suite on the final build e50fd36: 84/84 in 20 specs, full run 11 min 9 s (was about 60 min). BBB-089: 314 -> 84 tests; removed confirm, toasts, help and photo specs; TST-only tests removed (their Rust tests stay); new scripts/i18n-keys.mjs runs first in npm run check (695 keys, placeholders compared).

## 2026-11-29 (TST-029)

- **Reopened:** a payment for November's bill made on 25 October while October was already paid counted for October (paid late) and November stayed missing.
- **Allocation rule (developer decision within the owner's "oldest unpaid period"):** a payment is one transaction's matching lines. Manual assignments go first. The rest, in date order: the home period is the one whose window holds the date; the payment goes there unless the home period is already settled, then to the next period if that one is not settled, otherwise it stays home. Settled = marked not applicable, or paid at least 80% of the expected amount (the lower unusual bound), or any payment when the expected amount is 0. Amounts of all payments assigned to a period add up for unusual; the earliest assigned payment decides late. Owner's cases: October paid + 25 Oct payment pays November (paid); October unpaid + 25 Oct payment pays October (late). Partial payments in one window add up before anything is paid ahead (BOARD-02's two halves stay in one period).
- **Why no automatic move backwards:** "oldest unpaid" applied backwards would let one forgotten or untracked period (e.g. a schedule started before the data) pull every later payment one period back, so all periods would show late and the latest missing. The TST-029 window already runs to the end of the due month; a payment that really belongs to an earlier period (paid after its window) is moved by hand. Never more than one period ahead, so a duplicate payment shows as unusual in its own period instead of shifting the future.
- **Manual assignment:** table `bill_payment_overrides (transaction_id, schedule_id, period)`, primary key `(transaction_id, schedule_id)`, migration 0006, both foreign keys `ON DELETE CASCADE`. The transaction delete snapshot includes the row, so Undo restores it; editing a transaction keeps it. Ignored when the transaction no longer pays the schedule or the month is no longer due. Command `set_bill_payment_period(schedule_id, transaction_id, period | null)`, new error `bill_payment_invalid`. Board cells add `payments` and `move_to`.
- **UI:** the details panel lists "Płatności w tym okresie" / "Payments in this period" with a "Przypisz do okresu…" / "Assign to period…" select (two due periods before and after) and, for a moved payment, the tag "przypisana ręcznie" / "assigned by hand" and "Przywróć automatyczne" / "Back to automatic". After a change focus goes to the details heading.
- ADR-0022 (BBB-086) now plans migration 0007.
- Checks: `cargo test` 161 passed, `npm run check` 0 errors; no E2E (batch rule). E2E expectations unchanged as far as read: BOARD-02's two half payments stay in one period; bills-board, recurring-bills and bill-schedules seed one payment per period.

## 2026-11-29 (TST-031)

- **Finding:** no clipping could be reproduced. The Properties list was rendered from the dev server with mocked Tauri calls in Edge (rental, own-use and sold groups, Polish) at 960x640, 1100, 1280, 1366, 1536 and 1920 px wide. The note always started at x = 264, the same as the tables, and no wrapper clips or scrolls it: `.page` and `.main` have no overflow and the document never scrolls sideways.
- **Cause taken:** `p.note` had `max-width: 720px`. On a wide window the text wraps in a 720 px column on the left under tables up to 1216 px wide, which looks like an invisible frame. The limit is removed, so the note runs the full width of the tables; at 960 px it is unchanged (664 px).
- If the owner saw letters really hidden at the left edge, that needs a screenshot and the window size: it did not happen in any of the widths above.
- Checks: `npm run check` 0 errors, no Rust change; no E2E (batch rule).

## 2026-11-29 (BBB-083)

- Properties list: the row actions are icon buttons with a native tooltip (`title`) and no text: Edit (pencil, "Edytuj: <name>" / "Edit: <name>") and, for sold and handed-over properties, Undo (circular arrow, "Cofnij sprzedaż: <name>" / "Undo sale: <name>" or "Cofnij przekazanie: <name>" / "Undo hand-over: <name>", tooltip "Cofnij sprzedaż" / "Cofnij przekazanie"). Decision: Undo stays on the list as an icon; the detail page of a disposed property shows only the status line (as before), no Undo. `title` instead of the `data-tooltip` CSS tooltip because the table card scrolls sideways and would clip a CSS tooltip at the right edge. The narrow-table rule that stacked the text buttons is gone.
- Sell and Hand over left the list. The detail page of an active property ends with two buttons below a separator line: "Sprzedaj nieruchomość" / "Sell property" (filled `--bad-bg` / `--bad-fg`) and "Przekaż nieruchomość" / "Hand over property" (filled `--ink` / `--bg`, light in dark mode), with icons and text labels. They open the same dialog as before (moved from the list page with its checks, Esc and focus return); after success the page refreshes, shows the status line instead of the buttons and focuses the heading. The keys `properties.sell_named` / `properties.hand_over_named` were removed; new `properties.undo_sale` / `properties.undo_hand_over`.
- Checked on the dev server with mocked data in Edge at 960x640 (list, detail light and dark, sell dialog in dark): no horizontal page scroll; the list rows now end with one icon.
- Checks: `npm run check` 0 errors, no Rust change; no E2E (batch rule).
- E2E affected (for the test writer): accessible names of Edit, Undo and the value button are unchanged; the row buttons "Sprzedaj: <name>" / "Sell: <name>" and "Przekaż: <name>" / "Hand over: <name>" no longer exist. `property-disposal.spec.ts`: the sell helper (around line 378), DISP-01 (opener around line 444, the sold row's missing buttons at 483-484 still hold), DISP-05 (line 594) and DISP-07 (line 643, the restored property shows the sell button) must open `/properties/<id>` and use "Sell property" / "Hand over property"; focus after closing the dialog returns to that button. `properties.spec.ts` PROP-01 (lines 439-440 expect the row's sell and hand-over buttons; now they must be absent from the list and present on the detail page). `property-month.spec.ts` only defines the old names (lines 35-36, 74-75), unused as far as read. `layout.spec.ts`: no properties-specific selector found; its 960x640 checks still apply.

## 2026-11-29 (BBB-084)

- **Replaces the BBB-033 decision** "no automatic valuation from the purchase price" (log 2026-11-28, data-model): a property's purchase price with its purchase date is now its first valuation.
- **Storage (developer decision):** derived, not stored, the same way capitalised increases are (BBB-037). `asset_value` and `list_asset_valuations` read `assets.purchase_date` / `purchase_price` and treat them as a valuation with source `purchase`. No migration, no new source in the `asset_valuations` CHECK, no sync code: editing the price or date moves it, clearing either removes it, existing properties get it at once (no backfill needed). Migration 0007 stays free for BBB-086 (ADR-0022 unchanged).
- **Rules:** properties only (kind `real_estate`/`other`, role `rental`/`own_use`); vehicles and other assets do not get it. Needs both price and date: with no date there is no purchase valuation (not "today", so the value does not drift with the clock); the valuations form is still prefilled with today and the price. Price in the property currency, as the form already asks. A manual valuation on the purchase date wins and hides the purchase row; a manual valuation before the purchase date is overridden from the purchase date on. A future purchase date is accepted as before and counts from that date (TST-023 only limits manual valuations). Capital increases after the purchase date add to it.
- **Net worth changes history:** every property with a purchase price and date now counts towards net worth from its purchase date, also in past months, and the list shows a value where it showed "Add valuation". Accepted by the ticket (owner: no production installs).
- **UI:** the valuations dialog shows the row "Cena zakupu" / "Purchase price" with "zmień w „Edytuj”" / "change it with “Edit”", read-only; amount shown unsigned. Dialog hint updated (PL/EN). New keys `properties.valuations.source.purchase`, `properties.valuations.purchase_note`.
- Rust tests: the purchase as first valuation and its edit/clear, a manual valuation on and before the purchase date, capital increases on top, a future purchase date, vehicles excluded, net worth from the purchase date. The test helper `flat()` no longer has a purchase price, so the older valuation tests keep their meaning. `cargo test` 165 passed, `npm run check` 0 errors; no E2E (batch rule).
- E2E affected (for the test writer): `properties.spec.ts` VAL-01 ("the first valuation is prefilled from the purchase and saved only on Add") no longer holds when the property has a purchase date: the purchase row is already there and the form opens empty with today; other VAL-* and PROP-* tests that create properties with a purchase price and date and expect "Dodaj wycenę" / "Add valuation", no value or a given net worth see the purchase value. `property-disposal.spec.ts` net worth checks around the disposal and `property-detail.spec.ts` yield hints may change if their properties have a purchase price and date.

## 2026-11-29 (BBB-087)

- The legend under the bills board is removed. Each cell's native tooltip (`title`, the same approach as BBB-083, because the table card scrolls sideways and would clip a CSS tooltip) now starts with the status text and adds the short explanation the legend had: "Zapłacone po terminie: po terminie i dniach tolerancji, ale w okresie rachunku" / "Paid late: after the due day and grace days, but within the bill's period", "Brakuje: …" / "Missing: …", "Nietypowa kwota: różni się o ponad 20% od oczekiwanej" / "Unusual amount: more than 20% away from the expected one", "Przed terminem: termin jeszcze nie minął" / "Not yet due", and plain "Zapłacone" / "Paid", "Nie dotyczy w tym okresie" / "Not applicable this period", "Brak terminu w tym miesiącu" / "Not due this month". Accessible names ("<bill>, <property>, <Month year>: <status>") and the short texts in the cells are unchanged, so the status does not rely on colour.
- Keys: `bills.legend` and `bills.legend.*` replaced by `bills.tooltip.*`; the board hint now says to point at a cell to see what its status means (PL/EN).
- Checks: `npm run check` 0 errors, no Rust change; no E2E (batch rule).
- E2E affected (for the test writer): `bills-board.spec.ts` defines `legend` / `legendLate` texts (lines 29-30, 86-87) and the old `hint` text (lines 24, 81); none of them appears to be used in an assertion now, but any check of the "Legend" / "Legenda" list or of the hint text must go. `bill-trends.spec.ts` uses its own "Trend legend", which stays.


## 2026-11-29 (tester: retest of batch 2 and BBB-089)

- Batch 2 (TST-028 33b2560, TST-030 27cc8ca + e50fd36, BBB-076 c3ecbe1, BBB-078 2b4a0b7, BBB-079 2e1521a) and BBB-089 (af41c37), debug exe of 15:59 (newer than the changed sources, unchanged during the run). `npm run check` 0/0 including the new pl/en key comparison (`scripts/i18n-keys.mjs`), `cargo test` 154/154.
- Acceptance of BBB-089: the whole slim suite, one spec per command: 84/84 in 20 specs (asset-field 7, bill-schedules 3, bill-trends 1, bills-board 4, capex-value 3, data 4, layout 8, onboarding 3, profiles 7, properties 4, property-detail 4, property-disposal 5, property-filter 2, property-month 3, recurring-bills 2, recurring 2, search 1, smoke 3, transactions 10, undo 8). Two background runs were stopped for low memory; per the owner's rule only the unfinished specs were rerun. CAPX-02 timed out once at 60 s while memory was low; the spec passed alone in 24 s.
- Only `layout.spec.ts` still has tests named after bugs (kept whole by owner decision).
- Code read for BBB-079: separator `,`, amounts with `.` and two decimals, RFC 4180 quoting, UTF-8 BOM, CRLF, with Rust tests.
- TST-028, TST-030 -> Done (fixed in 0.1.0); BBB-076, BBB-078, BBB-079, BBB-089 -> Done. TST-030 note: full size down to 1366 px, 95% at 1280, 80% at 1200, wraps below.

## 2026-11-29 (BBB-080)

- Help > "Przewodnik" / "Tour": with the Properties module on, six steps follow "Accounts & rates" and come before "Settings and backups": Properties (list), Property page (12 months, outlays, yield, sell and hand over at the bottom), Valuations (dialog, purchase price as the first valuation, BBB-084), Property expenses (property field in Quick add), Expected bills (schedules on the property page), Bills control (board, badge, details). The counter follows the step list: "1 / 6" without the module, "1 / 12" with it. Texts are short, PL and EN.
- Drawings: new cases in `TourImage.svelte`, the same schematic style (inline SVG, theme tokens only, no images or network). New fill classes for the drawings use existing tokens (`--ink`, `--ok-*`, `--bad-*`, `--warn-*`, `--na-*`), so dark mode follows. With the module on, the drawn sidebar shows the Properties and Bills items (Bills with a badge dot) in every step, highlighted on their steps.
- Keyboard navigation unchanged (tabs with arrows, Back/Next, Esc). Checked on the dev server with mocked data in Edge at 960x640, light and dark: all 12 steps fit, no page overflow.
- Checks: `npm run check` 0 errors (718 i18n keys), no Rust change; no E2E (batch rule).
- E2E affected (for the test writer): none found in the slimmed suite (HELP-01 in `smoke.spec.ts` checks What's new and the news dot only; no spec asserts the tour counter "1 / 6" any more). A tour check with the module on would expect "1 / 12".

## 2026-11-29 (TST-029)

- **Regression from ea8004d (batch 3 E2E, BOARD-06):** a month marked "Nie dotyczy w tym okresie" counted as settled, so its own (unusual) payment was paid ahead into the next month, which turned "Nietypowa kwota" instead of "Przed terminem". Fix (coordinator rule): a payment whose home period is marked not applicable stays there, and a marked period never receives a payment paid ahead; "settled" now counts only payments assigned automatically. This also answers the open question: a payment in a not applicable month does not pay the next one.
- **Manual moves (coordinator rule):** manual assignments used to go first, so moving a second payment by hand into a paid period pushed that period's own payment ahead and the move looked like it had no effect. Now the automatic allocation runs first on the payments without a manual assignment (manual ones do not count towards settled), then each manually assigned payment is added to its chosen period; the user's choice never shifts other payments.
- Rust tests added: a not applicable month keeps its payment and the next stays pending; a payment moved into a paid month leaves the original in place and the month becomes unusual. `cargo test` 167 passed, `npm run check` 0 errors; no E2E.

- E2E for batch 3 (TST-029 reopened, TST-031, BBB-083, BBB-084, BBB-087, BBB-080), one build after the BOARD-06 fix: properties 4/4, property-disposal 5/5, property-detail 4/4, property-month 3/3, property-filter 2/2, capex-value 3/3, asset-field 7/7, bills-board 5/5 (BOARD-18 temporary for TST-029), bill-schedules + recurring-bills 5/5, bill-trends 1/1, smoke 3/3, layout 8/8.

## 2026-11-29 (BBB-081)

- **Settings split into two routes** (developer decision): "Aplikacja" / "App" at `/settings` (General with language, theme, profile picker toggle and current profile; Modules with Exchange rates; Backups; Export to CSV) and "Finanse" / "Finances" at `/settings/finance` (Categories, Recurring transactions; later property categories BBB-086, property types BBB-085 and import rules). Routes instead of `role=tablist` tabs on one route: each part has its own URL for deep links, Back works, and each page loads only its own data. A shared `src/routes/settings/+layout.svelte` renders the heading and the switch.
- **Names:** the owner's working names are kept: "Aplikacja" / "App" and "Finanse" / "Finances". Short, one word each, fit the segmented switch at 960 px and say plainly what is inside (how the app works vs. how money is sorted). "Ogólne" / "General" was rejected because it is already the heading of the first card; "Budżet" because it is a sidebar item.
- **Navigation:** one sidebar item "Ustawienia" / "Settings" as before (no new item, bottom area unchanged, highlighted on both parts); it opens the app part. Next to the h1 "Ustawienia" / "Settings" (same heading on both parts) a segmented switch of two links in a group "Części ustawień" / "Settings sections", the current one with `aria-current="page"`. Links, not ARIA tabs, because they navigate between pages; Tab and Enter work as for any link. No second `nav` landmark: the E2E helpers address the sidebar as the only `navigation`.
- **Deep links:** "Przejdź do Ustawień" / "Go to Settings" (module off on Properties, property page, Bills) still goes to `/settings`, where Modules are; `properties.module_off` text unchanged. Hints that point to categories or recurring now name the part: `tx.recurring_note`, `onboarding.categories_hint`, `property.bill_no_categories` ("w Ustawieniach, w części Finanse" / "in Settings, under Finances"). The Help tour settings step text names both parts (drawing unchanged). The BBB-078 backup toasts have no link and backups stay in the app part.
- Every control's label and accessible name is unchanged. Checks: `npm run check` 0 errors (721 i18n keys), `cargo test` 167 passed (no Rust change); no E2E (batch rule).
- E2E affected (for the test writer): only tests that use categories or recurring rules after `goTo(page, 'Settings')` must then click the link "Finances" / "Finanse": `smoke.spec.ts` GEN-02 (line 92) and GEN-03 (100); `onboarding.spec.ts` (109); `profiles.spec.ts` (268, 302); `data.spec.ts` (34, category merge); `undo.spec.ts` (129, 146, 155 categories; 271 recurring delete); `recurring.spec.ts` (41). Unchanged, they stay on the app part: module toggles in asset-field, bill-schedules, bill-trends, bills-board, capex-value, properties (incl. line 391, h1 "Ustawienia" after "Przejdź do Ustawień"), property-detail, property-disposal, property-filter, property-month, recurring-bills; backups and export in data (99, 103, 112, 133), profiles (333, 354), undo (87, 288 with the theme radio); profile form in profiles (478, 506, 546, 582); layout MOD-04 (241) and GEN-14 (sidebar link "Settings").

## 2026-11-29 (tester: retest of batch 3)

- Batch 3: TST-029 (ea8004d, 3d6dcfa), TST-031 (707fedd), BBB-083 (0522990), BBB-084 (e56831a), BBB-087 (f5ffa49), BBB-080 (db7c745), tests ffb6a75; debug exe of 17:37 (newer than the changed sources, unchanged during the run). `npm run check` 0/0, `cargo test` 167/167.
- Upgrade check on a read-only copy of the owner's two real profiles: v2 -> v6 (0003..0006), integrity ok, no foreign key errors, row counts unchanged; copy deleted.
- E2E: bills-board 5/5, bill-schedules 3/3, recurring-bills 2/2, properties 4/4, property-detail 4/4, property-disposal 5/5, smoke 3/3.
- TST-029 allocation rule: the developer built "forward only" (a payment goes to its own period, or to the next one when its own is already settled; never backwards) instead of "oldest unpaid period", so that a real missed month stays visible on the board. Owner decision 2026-11-29: forward only is accepted; a late payment after its window is moved back by hand with "Przypisz do okresu...".
- TST-031: not reproducible at 960 to 1920 px; the note now spans the page width. The owner checks it in her manual test.
- TST-029, TST-031 -> Done (fixed in 0.1.0); BBB-080, BBB-083, BBB-084, BBB-087 -> Done. Temporary test BOARD-18 is removed in the next test update.

## 2026-11-29 (BBB-077)

- **Rule edit reuses Quick add** (developer decision): `QuickAdd.svelte` gets a rule mode (`openRuleEdit(rule)` in `app.svelte.ts`), prefilled from the rule's template, instead of a second form. Title "Edytuj transakcję cykliczną" / "Edit recurring transaction"; all Quick add fields are editable, split lines included (no read-only splits); the date field is "Pierwsza data" / "First date" (the start date); "Powtarzaj" / "Repeat" offers the same frequencies without "Do not repeat"; footer Delete (the TST-026 confirmation) and Save; no "Save and add next" (Ctrl+Enter saves and closes). Esc, Enter and Ctrl+Enter work as in Quick add. A note says changes apply to the next occurrences only.
- **End date label:** "Ostatnia data (opcjonalnie)" / "Last date (optional)", next to "Dodawaj automatycznie" / "Add automatically", in Quick add whenever a repeat is chosen and in the rule dialog. "Powtarzaj do" / "Repeat until" was the first idea, but any label containing "Powtarzaj" / "Repeat" would also match the E2E helpers' non-exact `getByLabel('Repeat')`; for the same reason the start is "Pierwsza data" / "First date" and not "Repeat from". The date picker starts at the first date.
- **Settings list (Finances):** the inline end-date field is gone. The rule name is a button ("Edytuj: <name>" / "Edit: <name>") that opens the dialog; the details line adds "do <date>" / "until <date>" while an end date is set and the rule has not ended. The auto checkbox and Delete stay. Focus returns to the rule's button after the dialog closes (to the section heading after a delete). Key `settings.end_date` removed.
- **Edit semantics (simplest safe rule):** the template is replaced; transactions already added are never touched; later occurrences (automatic, and pending ones at the moment they are confirmed) use the new values. Frequency, interval and start date are recalculated from the new start, but `last_generated` and the occurrence rows stay, so nothing on or before the last handled date is generated again: an earlier start adds nothing in the past, a later start drops the dates before it, and pending dates of the old schedule that are not on the new one disappear. Dates of the new schedule after that point up to today are caught up as in TST-025 (automatic: added with the "Dodano też wcześniejsze wystąpienia: N." toast; confirm: listed in "To confirm", no toast, as for the auto toggle).
- **Validation:** the template is checked like `save_transaction` (amount > 0, category, lines sum, accounts, unknown asset, value increase), an archived property only if the rule already had it (`asset_archived`); `invalid_frequency`, `date_required`, `end_before_start` ("Ostatnia data nie może być wcześniejsza niż pierwsza data." / "The last date cannot be before the first date."). Nothing changes on an error. Quick add checks the end date before saving the transaction; `create_recurring` checks it too.
- **Rust:** new command `update_recurring_rule(id, input, today)`; `create_recurring` takes an optional `end_date`; `list_recurring` returns `start_date` and `template`; `validate_transaction` and `ensure_value_increases_allowed` are now `pub(crate)`. No migration. Tests: an edit changes only later occurrences, pending ones use the new template when confirmed, a new frequency applies after the last handled date, a later or earlier start date, an end date set and cleared, invalid edits change nothing, archived property kept only if already there, creating with an end date.
- Checks: `cargo test` 176 passed, `npm run check` 0 errors (727 i18n keys); no E2E (batch rule). Not rendered in a browser: the extra "Last date" field adds one row to Quick add when a repeat is chosen; the dialog body already scrolls at 960x640 with Save fixed in the footer.
- E2E affected (for the test writer): `undo.spec.ts` CONF-09 (line 271): `.rule` with "Rent" and "Delete: Rent" still work; the name is now a button "Edit: Rent". `recurring.spec.ts` REC-06 (line 42) `.rule` hasText still works. `layout.spec.ts` openTransferBetweenCurrencies / openThreeLineSplit (lines 10-27) choose a repeat, so the dialog now also shows "Last date (optional)": the fit and scroll checks at 960x640 should be rerun. `helpers.ts` fillTransaction fills "Date" before choosing "Repeat", so `getByLabel('Date')` stays unique; a test that fills Date after choosing a repeat would now match "Last date" too. `recurring-bills.spec.ts` RBILL-* create rules through Quick add or `invoke`; `create_recurring` called through `invoke` without `endDate` still works (the argument is optional). No spec used the old inline end-date field ("Until" / "Do kiedy").

## 2026-11-29 (BBB-077 follow-up: kind locked)

- Coordinator decision: the kind of an existing recurring rule is fixed. In the rule dialog the other kind tabs are disabled (the current one stays selected and visible), description suggestions of another kind are not offered, and `update_recurring_rule` refuses a different kind with `kind_locked` ("Rodzaju transakcji cyklicznej nie można zmienić." / "The kind of a recurring transaction cannot be changed."). Rust test added to the invalid-edit cases.

## 2026-11-29 (BBB-082)

- **Same list everywhere:** the cause of the shorter onboarding list was that only PLN, EUR, USD, GBP and CHF were seeded; the rest of NBP table A arrived only with the first NBP fetch. Now `db::CURRENCIES` seeds PLN plus all 32 currencies of table A (AUD, BRL, CAD, CHF, CLP, CNY, CZK, DKK, EUR, GBP, HKD, HUF, IDR, ILS, INR, ISK, JPY, KRW, MXN, MYR, NOK, NZD, PHP, RON, SEK, SGD, THB, TRY, UAH, USD, XDR, ZAR) on every open (`INSERT OR IGNORE`, so 0.0.3 profiles get them too). BGN is left out because Bulgaria uses the euro from 2026; if NBP still publishes it, the fetch adds it as before.
- **Onboarding base currency:** the five common currencies stay as radio tiles (PLN default), the rest is in a select "Inna waluta" / "Other currency" below them, so the step does not turn into 33 tiles. Account rows in onboarding and the account form list every currency (codes), as before but now complete.
- **Names:** NBP currencies show their name in the app language via `Intl.DisplayNames` (no new dependency; falls back to the stored English name); custom ones show the name the user typed.
- **Custom currencies (developer decisions):** added in Accounts and rates with "Dodaj walutę spoza listy NBP" / "Add a currency not on the NBP list" (code + name). Code: three letters A–Z after trimming and upper-casing, not already on the list and not an NBP code. A custom currency always has a rate row with "<name> · brak kursu NBP, wpisz go sam" / "<name> · no NBP rate, enter it yourself"; rates are entered by hand with the existing rate form. It can be deleted (with its rates, after a confirmation) while no account, asset or leasing contract uses it; NBP and base currencies cannot be deleted. No marker or delete on the base currency.
- **No migration:** "from NBP" is derived instead of stored: the code is in the seeded NBP list or has at least one rate with `source = 'nbp'`. So a custom code that NBP starts publishing later simply gets NBP rates on the next fetch and loses the marker; the fetch itself is unchanged (it only writes codes NBP returns). Migration 0007 stays free for BBB-086 (ADR-0022 unchanged).
- **missing_rate:** unchanged and shared: a transaction in a custom currency with no rate at all is refused with `missing_rate`; once a manual rate exists the usual lookup (latest rate on or before the date, else the earliest) applies.
- Rust tests: the whole NBP list is seeded and marked NBP; adding a custom currency (normalising, invalid codes, duplicates including NBP codes, name required); missing rate until a manual rate exists; deleting only an unused custom currency with its rates; a custom code with an NBP rate counts as NBP. Checks: `cargo test` 181 passed, `npm run check` 0 errors (742 i18n keys); no E2E (batch rule). Not rendered in a browser.
- E2E affected (for the test writer): `onboarding.spec.ts` ONB-02 picks the EUR radio by `^EUR` (still a tile, its name now comes from Intl, e.g. "euro"); a test that counts the base-currency radios or the options of a currency select would now see the full list. `helpers.ts` createAccount selects the account currency by value (unchanged). The Accounts rates card gets the "Add a currency not on the NBP list" button; the existing "+ Currency" select and rate fields keep their names. New flows to cover: add a custom currency, enter its rate, use it in an account and a transaction; delete an unused one.

## 2026-11-29 (BBB-085)

- **Storage:** migration `0007_property_types.sql`: table `property_types (id, name, sort_order)` and `assets.property_type_id` (nullable FK). Applied migrations untouched; a database at user_version 6 (0.0.3 and later) upgrades in place. ADR-0022 (BBB-086) now plans migration 0008 (section 6 and the `scope` lines updated).
- **Defaults and language (developer decision, same idea as the ADR-0022 seed):** the migration inserts Mieszkanie / Dom / Bliźniak / Działka, or Apartment / House / Semi-detached house / Plot when the profile's `locale` setting is `en`. A brand-new profile is migrated while its settings are still empty, so `seed_categories(locale)` (which runs only for a database without categories) rewrites the four defaults in the chosen language while no asset uses a type. Changing the app language later does not rename types, the same as categories.
- **Existing properties** (kind `real_estate`/`other`, role `rental`/`own_use`, sold and handed-over ones included) get type 1 "Mieszkanie" / "Apartment": the old kind ("Real estate" / "Other") says nothing about the type, so nothing is derived. Vehicles stay NULL.
- **kind stays internal:** `assets.kind` is unchanged and still drives every rule that checks `kind IN ('real_estate', 'other')` (filters, valuations and the purchase valuation of BBB-084, disposal of BBB-074, bills). New properties are saved with kind `real_estate`; editing keeps the stored kind. The form's "Rodzaj" / "Kind" select (Real estate / Other) is replaced by "Typ" / "Type". Keys `properties.kind.real_estate` / `.other` removed; `properties.kind` stays (valuations table header).
- **Writes:** `property_type_id` is optional in `create_asset` / `update_asset`; for a property a missing one means the first type by `sort_order` (so scripts and E2E helpers that create properties through `invoke` keep working), an unknown one is `unknown_property_type`, and with no types at all `property_type_required`. Other assets always store NULL.
- **Editor:** one component `PropertyTypes.svelte`, shown in Settings > Finances (card, only with the Properties module on) and on the Properties page through a "Typy nieruchomości" / "Property types" button that opens it in a dialog. Add, rename (inline), delete only when unused (with the usual Undo toast, BBB-026); a type in use shows no delete button and Rust refuses it with `property_type_in_use` ("Tego typu ma co najmniej jedna nieruchomość. Zmień najpierw jej typ." / "At least one property has this type. Change its type first."). Names are unique case-insensitively (`property_type_name_taken`). No reordering (not asked).
- **Display:** the list shows the type under the name (with the use for sold / handed-over rows and the notes); the detail page header shows "<use> · <type>".
- **Profiles, backups, export and import:** the table lives in the profile database, so backups, restore and `.bbb` export carry it; an older `.bbb` is migrated on import like any profile.
- Rust tests: migration from user_version 6 with properties of both kinds, a vehicle and a sold property (English locale); Polish without a locale; new profile defaults in its language and not rewritten later; add / rename / delete unused / in-use refusal / duplicate names; assets get the first type by default, a chosen type, NULL for vehicles, unknown type and no types. `cargo test` 186 passed, `npm run check` 0 errors (751 i18n keys); no E2E (batch rule). Not rendered in a browser.
- E2E affected (for the test writer): `properties.spec.ts` uses the "Rodzaj" / "Kind" select: the fill helper (line 162, `t.kind` with `realEstate`), PROP-* checks at lines 411-412 (options "Nieruchomość", "Inne"), 472 and 484 (checked option): the select is now "Typ" / "Type" with the four default types, and the list line under a name shows the type ("Mieszkanie" / "Apartment") instead of "Nieruchomość" / "Real estate". `property-disposal.spec.ts` line 500 expects "Real estate · Rental", now "Apartment · Rental". Specs that create properties through `invoke('create_asset')` without `property_type_id` keep working (they get the first type). `property-detail.spec.ts` checks of the header meta line, if any, now see the type instead of the kind. New flows to cover: change a property's type; add, rename and delete a type in Settings > Finances and from the Properties page; refusal for a type in use.
- E2E for batch 4 (BBB-081, BBB-077, BBB-082, BBB-085), one build, every slim spec one at a time: 87/87 in about 7 min 40 s; new REC-25, ACC-26, PROP-15; temporary BOARD-18 removed (TST-029 accepted). Open for the owner: merge for property types in use; zero-decimal currencies (JPY, KRW) are stored with two decimals as before.

## 2026-11-29 (tester: retest of batch 4)

- Batch 4: BBB-081 (f48fd02), BBB-077 (8a6a453), BBB-082 (888b884), BBB-085 (79958be), tests 8537da3; debug exe of 18:03 (newer than the changed sources, unchanged during the run). `npm run check` 0/0, `cargo test` 186/186.
- Upgrade check on a read-only copy of the owner's two real profiles: v2 -> v7 (0003..0007), integrity ok, no foreign key errors, row counts unchanged; copy deleted.
- E2E: recurring 3/3, transactions 11/11, onboarding 3/3, properties 5/5, data 4/4, smoke 3/3 (the developer's own run of the whole slim suite: 87/87).
- Defaults proposed to the owner for the developer's open points: no merge of property types (reassign, then delete); zero-decimal currencies (JPY, KRW) keep two decimals for now (Ideas); a custom currency is added in Accounts only, not in onboarding.
- BBB-077, BBB-081, BBB-082, BBB-085 -> Done.

## 2026-11-29 (BBB-086)

- **Built as ADR-0022** (now marked Implemented): `categories.scope` (`general` / `property` / `property_group`), migration `0008_property_categories.sql` (column, `line_values` recreated with `category_scope`) plus a Rust step in the same transaction (`src-tauri/src/property_categories.rs`, run by `db::migrate` for version 8). Applied migrations untouched; 0.0.3 and later upgrade through `PRAGMA user_version` as before.
- **Migration behaviour:** a database that already has categories gets the group row and the ten defaults in its `locale` (Polish without one); an empty database (new profile) gets only the schema and `seed_categories(locale)` adds general defaults, group row and property defaults. Dev-build data moves by name and class (developer decision: a match needs the same class as well as the same name, trimmed, case- and Polish-diacritics-insensitive; otherwise a new property category with the old name and class), so totals per month, kind and class stay identical and bill schedules never land on a capital category. Moved: expense lines with a property, expense recurring-template lines with a property, import rules with a property and an expense category, every bill schedule. A line or schedule whose category is missing or not an expense aborts everything (rollback, `user_version` stays 7).
- **Backup before migration:** `db::open_profile(path, backups)` writes `backup-<timestamp>-before-0008.db` (suffix = target schema version, so later migrations name themselves) when the database is at user_version 1 or more, a migration is pending and there is at least one transaction. Used by profile open (`<root>/Bad Boy Budget/backups/<profile id>/`), the single-database migration (legacy folder, then moved with the other legacy backups) and backup restore. `.bbb` import migrates its own copy without a backup (the source file stays). Backup names may now contain digits in the suffix (pruning and the list accept them).
- **Errors:** `migration_failed|<backup path>|<what>` (e.g. `bill_schedule 4`, `transaction_line 17`, `recurring_rule 2`, `import_rule 3`) and `migration_backup_failed|<detail>`; `errorText` turns them into "Nie udało się zaktualizować danych profilu (<what>). Nic nie zostało zmienione. Kopia sprzed aktualizacji: <path>" / "The profile data could not be updated (<what>). Nothing was changed. Copy from before the update: <path>". The picker keeps the message (`role="alert"`); when the last profile is opened automatically on start and fails, the picker now shows the error instead of opening silently (new `app.pickerError`).
- **Validation (Rust):** `ensure_category_scopes` in `save_transaction`, `create_recurring` and `update_recurring_rule`: `property_category_required`, `property_required`, `invalid_category` (group row on a line). Generated occurrences are not re-checked. Bills: only `scope = 'property'` operating categories (`bill_category_invalid`). `set_budget` refuses a property category (`invalid_category`). Group row: rename only, `category_group_locked` for archive and delete, no class. Merge: `merge_scope_mismatch` across scopes, for the group row and for a category into itself. `create_category` takes an optional `scope` (`general` default, `property` only for expenses).
- **Budget and dashboard:** `budget` returns `scope`; one group row (sort order -1, first expense row) with actual, previous and average over `category_scope = 'property'`; property categories have no rows. Developer decision: the group row is left out while the Properties module is off and it has no plan and no amounts, so users without the module see no empty "Properties" row. `category_months` maps property lines to the group row unless `asset_id` is given (property filter on), so the dashboard needs no front-end change.
- **Front end:** one component `CategoryEditor.svelte` (`scope` general or property) replaces the inline editor in Settings > Finances; with the Properties module on a second card "Kategorie nieruchomości" / "Property categories" follows the general one (developer decision: a card, as for property types, instead of a third tab in the general card, so both places reuse the same component unchanged), and the Properties page has "Kategorie kosztów" / "Cost categories" next to "Typy nieruchomości" / "Property types" opening it in a dialog. Quick add, split lines and the rule edit dialog pick the list per line; choosing or clearing a property clears a category from the other list and focuses the category (first chip, or the line's category select). The bill dialog lists only operating property categories; onboarding reviews only general categories.
- Checks: `cargo test` 198 passed (new: migration of dev-build data in EN with unchanged totals, PL diacritics and class matching, empty database, new profile seeds PL/EN, backup only with transactions, abort with rollback and backup path, line scope validation, value increase with a capital property category, budget Properties line and one plan, empty group row only with the module on, merge refusals and group row lock, property category creation; dashboard aggregation in the existing property filter test). `npm run check` 0 errors (763 i18n keys). No E2E (batch rule). Not rendered in a browser.
- **E2E affected (for the test writer):** every spec that books a property expense or creates a bill schedule with a general category now fails with `property_category_required` / `bill_category_invalid`: `asset-field.spec.ts` (addWithProperty with "Bills"/"Housing", split lines with properties, PASSET-06 suggestions), `bill-schedules.spec.ts`, `bill-trends.spec.ts`, `bills-board.spec.ts`, `recurring-bills.spec.ts`, `capex-value.spec.ts`, `property-detail.spec.ts`, `property-disposal.spec.ts`, `property-filter.spec.ts`, `property-month.spec.ts`, `properties.spec.ts` (where it books expenses). Fixes: `invoke('create_category', { kind: 'expense', name, expenseClass, scope: 'property' })`, or use the seeded defaults (EN: Rent and service charge, Heating, Electricity, Gas, Water, Internet, Equipment, Repairs, Insurance, Property tax); note that a fresh EN profile already has property "Gas", "Water", "Electricity", "Heating", so a test that creates a general "Gas" now has two categories of that name. In the UI choose the property first, then the category: `addWithProperty` fills the category before the property, which now clears the category. Dashboard checks of expenses by category / heat map without the filter see one "Properties" item. Budget checks: with the Properties module on the expense table has an extra first row "Properties" ("Plan: Properties"). Settings > Finances with the module on has a second "New category" form and "Category name" field (the property card), so `getByLabel('Category name')` is no longer unique there; scope locators to the card. `profiles.spec.ts` legacy-migration tests: a legacy database with transactions now also gets a `-before-0008` backup in the profile's backup folder.
- E2E for batch 5 (BBB-086), one build, every slim spec one at a time: 90/90 in about 8 min; new e2e/property-categories.spec.ts (PCAT-01, 03, 04 incl. the v7 -> v8 upgrade with the before-0008 backup); property flows now pick the property before the category. Not in the docs yet, noted: the bill dialog category list is alphabetical; a description suggestion whose category cannot be used fills no category.

## 2026-11-29 (tester: retest of batch 5, end of the fix round)

- BBB-086 at 7f84402, tests 0651b54, debug exe of 18:34 (newer than the changed sources, unchanged during the run). `npm run check` 0/0, `cargo test` 198/198.
- Upgrade check with the real program: a read-only copy of the owner's two real profiles was opened by the debug exe on a separate `BBB_DATA_DIR`. The last profile went v2 -> v8 in one open, made `backup-...-before-0008.db` first, integrity ok, no foreign key errors; transactions and amounts identical to the backup; the "Nieruchomości" group row and 10 default property categories were added (Wyposażenie and Remonty capital). The unopened profile stayed v2. The copy was deleted.
- Full slim suite at the end of the fix round, one spec per command: 90/90 in 21 specs, no kills.
- BBB-086 -> Done. All items of phases 4 and 5 are Done; phases 4 and 5 -> In test, waiting for the owner's second manual test.

## 2026-11-29 (tester: owner's second manual test)

- Owner's remarks from the second manual test turned into TST-032..041 (bugs) and BBB-090..096 (features). All of them go into the next release; the owner leaves the team to work alone and the release still waits for her approval.
- Owner decisions: "OK, got it" on the Bills page acknowledges missing bills and unusual amounts alike (they come back only as a new problem); a search with no results falls back step by step (month, then the whole year, then all years); delete confirmations use the neutral "Czy na pewno chcesz usunąć ...?" without the undo sentence; the value increase is offered for own-use properties too.
- Tester decisions where the owner offered a choice: the month view is renamed "Transakcje" / "Transactions" (it also lists transfers); the whole-year view is a state of the Transactions page only, other pages keep a single month.
- Work order, one batch at a time with E2E once per batch: A UI polish (TST-032, 037, 038, 039, 041, BBB-092, 093); B properties (TST-033, 040, BBB-094); C bills (TST-034, 035, 036, BBB-090, 091); D transactions view (BBB-095, 096); full slim suite at the end. Questions that block a ticket go to "Open questions for the owner" in docs/backlog.md.

## 2026-11-29 (tester: retest of batch A, round 2)

- Batch A: TST-037 (da37b98), TST-038 (2e87a6e), TST-032 (c8a654d), TST-039 (f3cb652), TST-041 (ab071e1), BBB-093 (ee50453), BBB-092 (44b7019), tests 0052021; debug exe of 21:26 (newer than the changed sources, unchanged during the run). `npm run check` 0/0, `cargo test` 198/198.
- E2E: transactions 11/11, undo 8/8, layout 8/8, smoke 3/3, asset-field 7/7, property-categories 4/4, bill-schedules 3/3, data 4/4.
- Object names in confirmations are rendered as text in `<strong>` (no raw HTML). TST-032: "never disappears" not reproduced for success toasts; the stack now stays under the dialog with its timers; error toasts stay until closed by design. The owner checks it in the manual test.
- TST-032, 037, 038, 039, 041, BBB-092, 093 -> Done.

## 2026-11-29 (developer: TST-033)

- Property value rule changed (replaces the BBB-037 same-day rule): a capitalised increment dated on or after the latest manual or purchase valuation counts on top of it, the same day included; increments dated before the valuation are taken as included in it. One place computes it (`asset_value` in `src-tauri/src/assets.rs`), used by the properties list, net worth (KPI bar, dashboard), the detail page value and yield. The valuation history lists same-day increments above the valuation they add to, with a deterministic tie order.

## 2026-11-29 (developer: TST-040)

- "Increases property value" is offered for own-use properties too (owner's decision of the second manual test), still only on capital expense lines; vehicles and other asset kinds stay excluded. Own-use values use the same rule as rentals (latest valuation plus flagged capex on or after its date); cost of living still counts operating costs only. ADR-0008 updated: the "no capex" note for own use no longer applies to the value increase.

## 2026-11-29 (tester: retest of batch B, round 2)

- Batch B: TST-033 (06897fe), TST-040 (7277360), BBB-094 (cec03ff), tests 647c412; debug exe of 21:58 (newer than the changed sources, unchanged during the run). `npm run check` 0/0, `cargo test` 203/203.
- E2E: asset-field 7/7, capex-value 3/3, property-filter 3/3, property-disposal 5/5, properties 5/5, property-detail 4/4.
- TST-033, TST-040, BBB-094 -> Done.

## 2026-11-29 (developer: BBB-090)

- Bill problem acknowledgement key = schedule id + period month + status (`bill_acknowledgements`, migration 0009). A new bill, a new period or a changed status (missing <-> unusual) counts again; a different unusual amount in the same period and the same status coming back for the same period after it was resolved stay acknowledged (rows are only removed with their schedule).
- The sidebar badge and the dashboard card count only unacknowledged missing/unusual cells of the selected month; the Bills page banner lists those of its 6 months (property filter applied) and "OK, widzę" / "OK, got it" acknowledges exactly the listed ones.
- The pre-migration backup is now named after the first pending migration (`-before-0009` from version 8) instead of the last known one; the same name as before for a single pending migration.

## 2026-11-29 (tester: retest of batch C, round 2)

- Batch C: TST-034 (f6d1382), TST-036 (5157345), TST-035 (8f8b6c8), BBB-090 (44f9e39, migration 0009), BBB-091 (f4cf62c), tests 89e04dd; debug exe of 22:36 (newer than the changed sources, unchanged during the run). `npm run check` 0/0, `cargo test` 215/215.
- E2E: bills-board 6/6, bill-schedules 3/3, bill-trends 1/1, recurring-bills 2/2, property-filter 3/3.
- Upgrade check with the real program on a read-only copy of the owner's two real profiles (separate `BBB_DATA_DIR`): the last profile went v2 -> v9 in one open with one backup named after the first pending migration (`-before-0003`), integrity ok, no foreign key errors, transactions and amounts unchanged, no page errors; the unopened profile stayed v2. Copy deleted (older leftover copies from 2026-11-28 in the tester's scratchpad deleted as well).
- TST-034, 035, 036, BBB-090, 091 -> Done.
- ADR-0023 (BBB-096) reviewed: accepted with one change to the year budget: the plan is the sum of the monthly plans of the year, the actual is the whole year, and the card says for how many months there is a plan (counting actuals only in planned months would hide spending). Other defaults accepted: top bar in all-years results as in today's All months; KPI bar and side panel ignore the BBB-095 filters.

## 2026-11-29 (developer: ADR-0023 accepted)

- ADR-0023 (Transactions view: month picker, whole year, search fallback, filters) accepted by the tester for the owner, with one change: the year budget sums all monthly plans per category and compares them with the whole year's actuals, and says how many months have a plan ("Plan na 3 z 12 miesięcy" / "Plan for 3 of 12 months"); hidden when no month has a plan. "Left in budget" in the year KPI uses the same rule. Defaults kept: the top bar stays for all-years results; the KPI bar and the side panel ignore the BBB-095 filters.

## 2026-11-29 (developer: BBB-095)

- Transactions filters are client-side in a "Filtry" / "Filters" popover: the panel lists only categories and accounts present in the shown data (plus chosen ones); the date range resets when the period changes and is not applied in all-years results; categories and accounts stay while on the page; kind chip counts follow the panel filters but not the search; the visible-totals line also shows when only the property filter is on (the KPI bar ignores it too).

## 2026-11-29 (tester: retest of batch D, end of round 2)

- Batch D: BBB-096 (0081aaf), BBB-095 (9c3d7f4), tests fdad83f, ADR-0023 Accepted (9039b75); debug exe of 23:04 (newer than the changed sources, unchanged during the run). `npm run check` 0/0, `cargo test` 219/219; `year_budget_rows` checked: plans summed per category, actuals for the whole year.
- E2E: transactions-periods 3/3, search 1/1, transactions 11/11, layout 8/8, smoke 3/3, property-categories 4/4, data 4/4 (the developer's full slim suite: 97/97 in 22 specs).
- BBB-095, BBB-096 -> Done. All remarks of the owner's second manual test are built; phases 4 and 5 -> In test, waiting for the owner's check. No open questions for the owner.

## 2026-11-30 (tester: owner's third manual test)

- New: TST-042..044 and BBB-097..101. Reopened: TST-032 and BBB-091. Everything goes into this release: the owner wants to be fully satisfied with the current functions first; the next release should only add modules.
- Tester's mistake: TST-032 was accepted without checking the position of the toast, and the E2E checks of Quick add did not cover the owner's window size (1280x650). Retests of layout fixes are now measured at 1280x650 and 960x640, also with a toast visible.
- Owner decisions: Quick add gets two columns and never scrolls (only a long list of split lines may); categories, accounts and property are shared between the dashboard and Transactions, the date range is separate; ALL toasts disappear after 4 seconds (errors, warnings, backup messages and Undo included), which replaces the rule that errors stay until closed.
- Refund rule from the owner: a refund cancels the expense in the refunded part; it is not income.
- Work order: E (TST-032, 042, 043, 044, BBB-091, 097), F (BBB-098, 099, 100), G (BBB-101, ADR-0024 reviewed before coding); E2E once per batch, the full slim suite after G. No release or version bump without the owner's approval.

## 2026-11-30 (developer: batch E decisions)

- TST-032: one toast stack, fixed at the bottom of the window just right of the sidebar and independent of dialogs (the docked stacks are removed). Dialog footer buttons are on the right, so in narrow windows the stack ends just before the middle of the window (x = 476 at 960 px; the leftmost dialog button measured, Cancel next to "Archiwizuj", starts at 481). The first version sat in the bottom-left corner; the E2E run showed that it covered Settings and Help, so a deletion that needs a trip to Settings could not be undone by mouse in 4 seconds. The stack was moved before the hand-over.
- TST-042: errors of Quick add moved from the form to its header, where they take no height. The hint about paid bills names at most three bills, then "(+N)", with all of them in its tooltip.
- BBB-097: the solid orange style applies to every danger button, so also to confirmations that replace data (overwrite a plan, restore a backup, merge, undo a sale), and to Delete on the account cards.
- TST-044: the button "Kategorie kosztów" / "Cost categories" on the Properties page gets the same new name as the list.

## 2026-11-30 (tester: refund rules confirmed by the owner)

- BBB-101, confirmed by the owner: a refund lowers the expense in its original month, and the money returns to the account on the refund date, without any income. Several partial refunds are allowed up to the full amount; in a split, an amount is given per line. On the list the refund is its own row outside the totals, and the purchase is marked "Zwrócono X z Y". A fully refunded payment does not pay its bill.

## 2026-11-30 (tester: retest of batch E, round 3)

- TST-032 (84ce56b, 62cfe29, 108664d), TST-042 (977bf9b), TST-043 (35153a0), TST-044 (49a5b9b), BBB-091 (d0ea378) -> Done; details in docs/testing/test-plan.md.
- BBB-097 (bc35441) -> In progress: the dialogs are accepted, but the Delete button on account cards also became solid orange. The owner asked about dialogs only, so the card goes back to its earlier style in batch F.
- Accepted limit of TST-032, for the owner to judge: toasts are now next to the sidebar, in the bottom left part of the content (they no longer fit on the right next to the wider Quick add). In the developer's sweep no toast covered a sidebar item, and after 108664d footer buttons, Close and "Add line" should stay clear (multi-toast case by calculation, not re-measured). Two or three toasts at once, with a long text, can still cover other controls in a dialog, such as category chips, for up to 4 s. The tester's one-toast checks and "Add another" had no overlap.

## 2026-11-30 (developer: BBB-097 after the retest)

- The solid orange style is for dialogs only. Delete on the account cards is again the plain button it was before BBB-097 (it never had orange text), and "Delete profile" in Settings again has orange text without a fill. This replaces the BBB-097 line of the batch E decisions.

## 2026-11-30 (developer: batch F decisions, BBB-098)

- On Transactions the property is a single choice (radio buttons) at the top of the Filters panel. The panel is one component, reused by the dashboard (BBB-099).
- Property, categories and accounts are shared state and kept as ids only, so a rename shows up at once. Ids that no longer exist are dropped only after all lists have loaded. Opening or switching a profile clears them. "Show transactions" on a property also clears the category and account filters, so they cannot hide what the link promises.
- The panel always stays inside the window: it opens below its button, or to its left when there is less than 380 px below. This replaces the matching rules of ADR-0023, section 4 (the property filter's own clear button, page-local categories and accounts, the panel's height). Bills keeps its own select with "Wszystkie nieruchomości" / "All properties".

## 2026-11-30 (developer: batch F decisions, BBB-099)

- The dashboard uses the shared Filters panel; its date range is its own and is reset when the year changes. Rust applies one `LineFilter` (property, categories, accounts, dates) to `year_summary` and `category_months`. With any filter on, net worth is neither calculated nor returned. Property categories are folded into one row only without a property or category filter. The missing-bills card follows the property and category filters, not accounts or dates, because it describes the selected month.
- "Widoczne" on Transactions now sums base amounts rounded per line, like the dashboard and the KPI bar. Before, a whole foreign-currency split was rounded once, so the two could differ by a few hundredths. Day totals and the "≈" amounts in rows still round once per transaction (they are also shown without filters), so they can differ from "Widoczne" by a few hundredths.
- A chosen category that is archived and has no transactions (for example after a merge) is dropped from the filters; archived categories with transactions stay. Failed loads show an error with "Try again" instead of old data under new filters.

## 2026-11-30 (developer: batch F decisions, BBB-100)

- The income heat map lists all income categories, full width under the expense cards, from the same snippet as the expense heat map. It is hidden without income, and both expense cards are hidden without expenses. The two expense cards stack when each would be narrower than 400 px.
- Heat map cells: shades 8-48 % with the normal text color. The old scale (8-88 %, text color switched at 50 %) went down to 2.1:1 in light and 2.9:1 in dark; the new one is at least 4.66:1. The hint is now "Mocniejszy kolor = więcej" / "Stronger color = more", because "darker" was wrong in the dark theme.
- On the dashboard a new date range loads 150 ms after the last slider change, because each step runs both queries; other filters load at once. Transactions has no delay.
- Not changed (existed before): large amounts run past the edge of the dashboard's four cards at 960 px, and at 1280 px there can be empty space under the expense heat map.

## 2026-11-30 (tester: retest of batch F, round 3)

- BBB-097 (40201b6), BBB-098 (1d029df), BBB-099 (6b28275), BBB-100 (6b53fb6) -> Done; details in docs/testing/test-plan.md.
- Correction: the tester's batch E note asked for orange text on the account card Delete button. Before BBB-097 it was a plain button, so the developer's restored style is the right one.
- New TST-045 (P3, older than batch F): large amounts do not fit in the dashboard cards at 960 px. It goes into batch G.
- Accepted as is: day totals and the "≈" amounts in rows still round once per transaction, so they can differ from "Widoczne" by a few hundredths.
- For the owner to judge, not a ticket: at 1280 px the spending map shows about seven months and the rest needs sideways scrolling inside its card. The 40 px minimum cell width is older than batch F. The income map uses the full width and fits. There can also be empty space under the spending map.

## 2026-11-30 (developer: ADR-0024 proposed, BBB-101)

- ADR-0024 (Proposed): refunds in three new tables (migration 0010); `line_values` becomes net and `account_movements` gets the refund money; line ids stay the same when a transaction is edited. It lists every place that sums expenses and marks each rule as the owner's, the tester's default or the developer's proposal. No refund code before the tester's review.
- Proposed change to one default: a refund lowers the property value only while the outlay itself is still added (a newer valuation replaces it).
- Found on the way: the currency of an account with transactions can be changed. Not part of BBB-101; the tester decides about a ticket.

## 2026-11-30 (tester: review of ADR-0024, refunds)

- The design is accepted once the review changes are in the ADR. The owner's four rules are in it unchanged. The points below are decisions of the tester, not of the owner.
- Property value: the developer's proposal replaces the tester's default. A refund lowers the value only while the outlay itself is still added. It is listed as a non-blocking question for the owner.
- Accepted as proposed: at most 4 accounts per refund; fully refunded payments are left out of the bill's history and trend; the two new CSV columns and the `refund` rows.
- Changes asked for: no value (instead of 0) when a property has no valuation or purchase price and all its outlays are fully refunded; a simpler check before a refund is restored by Undo (the purchase's `created_at` and `updated_at`, the amounts and the currencies of the receiving accounts); a way from the purchase to its earlier refunds.
- New TST-046 (P2): the currency of an account in use can be changed. It goes into batch G as one general lock, instead of a separate lock for accounts with refunds.

## 2026-11-30 (developer: ADR-0024 accepted with the review changes)

- ADR-0024 is updated with the tester's review: no value instead of 0 without a base, the date of the value, a simpler check before Undo (the purchase's `created_at` and `updated_at`, and the currencies of the accounts), a way from the purchase to its refunds, and what happens after saving. The account currency rule is now TST-046.
- `updated_at` gets milliseconds when a transaction is edited, because with seconds two edits in the same second look the same.

## 2026-11-30 (analyst: bank import, BBB-059, BBB-060, BBB-102 and BBB-103)

- The formats of the supported banks (Erste, Alior, Pekao) are described in docs/analysis/bank-csv-formats.md, with invented examples and a list of what is not confirmed.
- Documents in the repository have only the general formats and rules. Bank files are never added to the repository, and tests use invented files.
- The app supports Erste, Alior and Pekao, and reads Erste's ZIP directly. Decided: a bank list, CSV data only; account numbers linked to accounts; a mark on imported transactions; rows that were already imported are not shown; undecided rows are red and block the import; one import can cover several accounts.
- Decided: the date is the transaction date. For Alior rows without an account, the app asks once per import and the account can be changed in each row. Skipped rows and rows of deleted transactions stay hidden, with "Show hidden" to restore them. A refund without a purchase in the app gets an income category or is skipped. The import does not ask for a balance.
- Proposed by the analyst (marked [A] in ADR-0025): a stored copy of the bank rows and a comparison of the number of rows, yellow possible duplicates, transfers joined across imports, refunds linked to purchases, Undo of the latest import only. Because no balance is entered, rows before the account's opening date are not imported and rows on that day are, which matches how balances are calculated today.
- Column mapping and `import_profiles` are dropped. BBB-060 is split into BBB-060, BBB-102 and BBB-103, which are released together. BBB-061 now checks counterparty and title, and suggests a fragment without changing numbers.
- Erste exports by transaction date and only booked rows seem to be included. The app therefore asks for the last 30 days each time, and the date of the last import is never used to skip rows.

## 2026-11-30 (developer: refunds backend, BBB-101)

- The refunds backend is built as described in ADR-0024. The view `line_values` joins refunds grouped by line, because looking them up line by line made the dashboard queries 1.8 to 2.5 times slower. Now they are at most 1.13 times slower than before refunds.
- Tester's decisions: the two cases of reused ids in Undo stay as known limits (ADR-0024, section 8). If an edit removed a refunded line after its refund was deleted, Undo gives `refund_undo_conflict`. Two migration backups in the same second get the same name; the second upgrade attempt stops before anything changes, and a later retry works. No ticket.
- Existing limits on 36 000 invented transactions, not part of this round and without a ticket: the unfiltered dashboard takes about 5 s (net worth is calculated 24 times; a rough time from separate runs), and `budget` takes about 0.55 s.

## 2026-11-30 (tester: owner's answers and the order of phases)

- Owner: imports (phase 9) come right after the current round. The phases keep their numbers; the order is now 9, 6, 7, 8, 10, and the planned versions are 0.3.0 (imports), 0.4.0 (vehicles), 0.5.0 (loans) and 0.6.0 (goals). No import ticket starts before the current release is approved.
- Owner: the general version of the bank import documents can be committed after the tester's check. This is not an approval to push. The tester read the new and changed text about the bank import; it has only the general formats and rules, with examples marked as invented.
- Owner: the spending map takes the full width (BBB-104, batch G).
- The owner's answer about the property value after a newer valuation (BBB-101) was not clear, so the question stays open. The built rule (the valuation stays) does not change until then.

## 2026-11-30 (developer: spending map at full width, BBB-104)

- Expenses by category, the spending map and the income map are separate full-width cards, in this order. This replaces the BBB-100 layout, where the first two were side by side (stacked below 400 px each).

## 2026-11-30 (tester: owner's answer about the property value)

- Owner, BBB-101: a refund of an outlay does not lower a newer valuation. In the example, the value stays 520 000. This confirms the built rule, so the code does not change, and there are no open questions for the owner.

## 2026-11-30 (developer: refunds UI, BBB-101)

- A saved expense can be refunded in full or in part, per line, to 1-4 accounts, also in other currencies. Edits keep line ids, so refunds stay on their lines. Within a day, refund rows come after transactions. A too high amount is refused, not lowered.
- Browser tests in Edge with a mock backend (not the real app): 42 behaviour tests, and 432 measured dialog states at 1280x650 and 960x640 in both languages, with the worst cases in dark too. No dialog scrolls. They found two cut-off texts and a scrollbar touching amounts, all fixed. E2E and the checks in the real app come next.
- As in Quick add, a click outside the refund form closes it without asking (for the owner to judge).
- The shared `t()` function now inserts values literally, so text such as `$&` in a description is shown as typed.

## 2026-11-30 (developer: TST-046 after the E2E run)

- The reason under the locked currency made the form of a loan in use scroll (14 px at 1280x650, 24 px at 960x640). The space around the account dialog is now 12 px instead of 24 px, and the reason is closer to its field.

## 2026-11-30 (tester: retest of batch G, round 3)

- BBB-101 (d5f7905, 6994d00), BBB-104 (8cc5f5b), TST-045 (4e5d6bc), TST-046 (01896ef, 4e1f153) -> Done; details in docs/testing/test-plan.md. Phases 4 and 5 -> In test. They wait for the owner's manual test.
- Accepted as is: the form of a loan in use scrolls by 14 px (1280x650) or 24 px (960x640) with the "name already exists" error. Save and Cancel stay visible, and only Quick add and the refund dialogs must never scroll.
- Accepted as is: 18 specs of the full suite last ran on the build before 4e1f153. That commit changes only the spacing in the account dialog and the position of its currency note.
- Not tickets, for the owner to judge in the manual test: the height of the top bar for a moment after a month change (the "ResizeObserver loop" message); a click outside the refund form closes it without a question. The reason for a disabled kind stays a tooltip.
- Upgrade checks on a copy: opening the real database read-only with SQLite updates the time of its `budget.db-shm` helper file. `budget.db` and `budget.db-wal` did not change. From now on the files are copied first (the app closed) and SQLite opens only the copy.

## 2026-11-30 (tester: owner's fourth manual test)

- No new features. Reopened: BBB-101 (layout, one line per refund, automatic sum) and TST-032 (toasts on the right). New: TST-047 (a currency cannot be removed from the rates panel) and TST-048 ("Dowolna"). All of them are batch H. Phases 4 and 5 -> In progress.
- Owner decision, BBB-101: a refund covers at most one line. This replaces "in a split, an amount is given per line" (ADR-0024); the other confirmed refund rules stay.
- The details under "Tester's defaults" in the backlog are the tester's, not the owner's.
- Accepted by the owner: the other refund items (including closing the form with a click outside), the dashboard filters and maps, large amounts in the cards, the currency lock, the orange buttons in dialogs, bill cells and bill problems, Quick add without scrolling, and the top bar on a month change.
- E2E for batch H: related specs only, once. The full slim suite ran today after batch G.

## 2026-11-30 (TST-032, round 4: toasts on the right)

- Tester's decision (not the owner's, who judges it in the manual test): one toast stack in the bottom right corner. It moves only up, and only when it would otherwise cover a footer button of the top dialog. It does not come back down while any toast is visible; with no toasts left, the next one starts in the corner. This is the one exception to the rule that a toast never moves when a dialog opens or closes, and it replaces the place next to the sidebar (batch E).
- Reason: no fixed place on the right works. Wide dialogs are centred and their heights vary. At 960x640, the footer buttons of Quick add are between y 481-521 (plain) and y 577-617 (10-line split). A toast in the corner covers Save of the split, and a place above all footers would be far from the corner. With confirmations and dialogs up to 560 px wide the stack stays in the corner, because it is narrower than the space next to them.
- Dialog footers are marked with `data-dialog-footer`. In narrow toasts, the action and close buttons go to a second row.

## 2026-11-30 (developer: BBB-101, round 4)

- A refund request has one `line_id`, and its amount is the sum of the payouts. Migration 0010 and its tables do not change. Older refunds with several lines are still read, counted, shown, deleted and restored.
- Both refund dialogs: the purchase on the left (read-only fields), the refund on the right. A split has the list "Kategoria do zwrotu". Removed: "Całość", "Do przypisania" and the errors `refund_amount_negative`, `refund_amount_required` and `refund_sum_mismatch`.
- Developer's decisions: "–" until a line is chosen. After a reload, a chosen line with nothing left is cleared and never replaced, so a second Enter cannot refund another line. Setting a single amount again also clears its received amount. Choices show the category, what is left and the property, plus the line number if they would look the same.
- The refund button in the edit form is as tall as the first row on the right (63 px), so the rows line up (0 px difference in all 18 measured cases). Two Quick add spacings are smaller by 6 px in total; without that, a 3-line split scrolled by 5 px at 960x640. It now has 1 px to spare there. "Add line" keeps its place at 1280 px at every width (under the list, on the right).
- In the spec of the bank import (BBB-102), "an amount per line" is replaced with the one refunded line.
- Checks so far: `npm run check` 0/0, `cargo test` 290/290, 3 mutations caught, 52 browser tests and 288 layout measurements with a mock backend, without problems. The 52 tests ran before the last CSS-only changes.

## 2026-11-30 (TST-032, round 4: fixes after the first E2E run)

- The first E2E run (exe of 19:26:03, 5db7b29) found no covered footer button, but two toasts could cover Close and the error. The decisions below are the tester's, not the owner's; the owner judges them in the manual test.
- **Cause 1:** the refund dialogs are empty for 1-2 frames while they load. If the toasts would cover their footer in that layout, the stack moved up and did not come back down. The edit form of Quick add also has another height for 1-2 frames; a new transaction was not sampled. Now Quick add and the refund dialogs get `data-dialog-footer` only when the first load has succeeded or failed, and keep it. While they load, a toast may cover their footer. `Toasts.svelte` does not change.
- **Cause 2:** at 960x640 a backup toast with its full path and an Undo toast were 295.9 px high. The refund form of a split with one account has room for 276.6 px, and the dashboard filters for 283.0 px. The backup and CSV export toasts now show only the file name; "Open folder" is next to both in Settings. Their only place is Settings.
- **Accepted limits:** rare long messages, three or more toasts, and "Cofnij" over another control of a dialog. The cases and measurements are in features.md (Notifications). Undo must stay clickable over a dialog, because deleting inside a dialog (a category, a valuation) relies on it.
- **Known limit, no ticket (tester):** backups in the same second get the same name. This also happens with "Back up now" in the same second as the daily backup: it shows "Coś poszło nie tak: output file already exists". The backup stops with an error; that nothing is overwritten was not tested. The same limit of migration backups is in an earlier entry.
- The refund button in the edit form is 62 px high in the app (WebView2), not 63 px (the earlier value came from Edge). It is as tall as the first row on the right, and the rows still line up (0 px).
- Process: every temporary spec has an action timeout, and only processes started by the own run are stopped, by PID, never by name.

## 2026-11-30 (batch H: first retest)

- Tester: TST-032, TST-047 and TST-048 are accepted; their statuses change after the final check. One BBB-101 fix is left.
- BBB-101, tester's decision: a choice in "Kategoria do zwrotu" shows only the category and, in brackets, the property ("Remonty (Mieszkanie przy Nadrzecznej)"). The line number is added in the brackets only when two choices would look the same. The amount left is no longer in the choices, and the property is no longer repeated under the list; the list's tooltip has the full text. Reason: the owner's remarks about repeated information and values joined with "·" on this screen. This replaces the developer's earlier choice text. The text `refund.left` is removed.
- Accepted by the tester, no code: the form of a recurring rule with one bill can grow when its bill schedules load late (features.md, Notifications). Quick add showing no error when its data fails to load is older than this batch and stays. Refunds get no idempotency key.

## 2026-11-30 (tester: retest of batch H, round 4)

- BBB-101 (5db7b29, aa6c6ee), TST-032 (dd107b1, ad30ac3), TST-047 (591f787), TST-048 (337ea32) -> Done; details in docs/testing/test-plan.md. Phases 4 and 5 -> In test. They wait for the owner's manual test.
- Accepted as is: at 960x640 the closed "Kategoria do zwrotu" list can cut off a very long choice, including its line number. The full text is in the tooltip.
- For the owner to judge: toasts move up when they would cover the footer buttons of a dialog, and backup and CSV export toasts show only the file name.
- The owner confirmed that the five items left without a tick in round 4 work: the new CSV columns, the new name of the property expense categories, "Pokaż transakcje", the property in Filters, and its chip and note.

## 2026-11-30 (release 0.1.0)

- The owner approved the current version for release. 0.1.0 covers phases 4 and 5, which are now Done. Pushing and tagging need a separate approval.
- Version numbers (tester's decision, not the owner's): phases 4 and 5 are both in 0.1.0, and the planned versions move down: phase 9 is 0.2.0, phase 6 is 0.3.0, phase 7 is 0.4.0, phase 8 is 0.5.0. Phase 10 stays 1.0.0. The order of the phases does not change.
- The release notes describe how things work now, for a user of 0.0.3. Changes that were replaced later, and bugs that only existed between releases, are merged or left out. 0.0.3 had no properties, so the notes do not mention that archived properties become handed over.
- The GitHub release notes and the owner's steps are in `docs/release/v0.1.0.md`. The update from 0.0.3 is tested with the installer from the draft release, before it is published.
- Local history cleaned before the release.

## 2026-11-30 (phase 9 starts, branches)

- Owner: phase 9 (imports) starts now and is built without supervision. The sessions take the decisions themselves; the owner checks the finished module, mainly its look and layout. End-to-end tests stay limited to key flows. After a low-memory stop, they are repeated in small groups.
- Owner: a new phase is built on its own branch and later squash-merged into `main`. Phase 9 is on `feature/imports`. The merge and every push still need the owner's approval, so the branch is local for now. `main` stays at 0.1.0.
- Tester's decisions: the order is BBB-088, 060, 102, 103, 061, 062. BBB-062 is included, because it is part of phase 9 and its requirements are decided. The version number changes only when the owner approves the release.
- The agent instructions are cleaned up: roles as they are now, the rule for branches, the retest handover and work while the owner is away.

### Phase 9: rules for the build (tester's decisions)

- Batch I1 is BBB-088, 060, 102, 103 and 061, with one end-to-end round after all five. Batch I2 is BBB-062, with the full suite once at its end.
- Migrations 0001-0010 never change. Phase 9 has one migration, `0011_imports.sql`, which may change only until the first "E2E done". Each migration is committed separately, so with two files a failure in the second one would leave the profile at version 11 instead of 10.
- New dependencies: only a small ZIP reader (deflate) and one `.xlsx` reader for BBB-062, with the same version of a shared ZIP crate. The 20 MB limit counts the bytes actually unpacked. No libraries for a CSV wizard, a virtual list or UI.
- The bank import entry stays unavailable until BBB-060, 102 and 103 work together.
- The review is a page in the Import view, not a dialog. Its rows are compact, details expand on demand, and the Import button with its counter is always visible. It never scrolls sideways at 1280x650 or 960x640.
- Quick add must still not scroll. Bank data and refund details open in a separate read-only view.
- 2000 rows must reach the review in under 3 seconds and stay usable. Filters, counters and "select all" cover all rows, also those not shown yet.
- Import rules have no tags or vehicles, because these have no UI yet.
- Rust checks everything again on save, and each row must match the parsed files. Logs, errors and toasts never contain full account numbers, row contents or bank file paths. Only the last 4 digits of an account number are shown, except in the account form.
- If the spec is unclear, the option that never loses, duplicates or silently changes money is used and written down.
- Deleting an account: Undo restores the same bank number. If the number has been linked or set to "Do not import" since then, Undo fails with a clear error and changes nothing. An account with imported bank rows cannot be deleted.

### BBB-088: credit card account type

- The CHECK on `accounts.type` did not allow `credit_card`, and SQLite cannot change a CHECK, so 0011 rebuilds the accounts table. Foreign keys are off only for this migration and only outside a transaction. Every change of the setting is read back, and it is restored after a success or a failure.
- The foreign key check runs before and after the migration and compares the violations themselves, not only their number. Only a new violation stops and rolls back the upgrade.
- The type comes right after the current account and has its own group in Accounts. Onboarding offers it as a type, without a suggestion chip.
- `cargo test` 302 passed, `npm run check` 0 errors. The UI has not been run yet; end-to-end tests come after batch I1.
- Until BBB-060 adds its tables to 0011, builds from this branch are only for temporary test profiles. A profile already at version 11 would not get the new tables.
- Found, not changed: the account form does not accept a negative opening balance. Editing an account that is not a loan also drops the minus of a saved one, so the balance would change. Today it matters for a card with debt, later also for accounts from the Excel import. This is TST-049.
- Found, not changed: renaming a profile that is not open upgrades its database without the backup before the migration. This is TST-050.

- Known limit, no ticket (accepted by the tester): if foreign keys cannot be turned back on after a successful COMMIT, opening the profile fails with the text "Nothing was changed", although the profile is already at a complete version 11. The connection is not used, and the next open uses a new one.
- Importing a `.bbb` file stays without a backup before the migration, because it upgrades a copy (tester's decision).

### TST-049 and TST-050 (tester's decisions, batch I1)

- Both bugs are older than phase 9. They are fixed on `feature/imports` only; whether 0.1.0 also needs a fix is the owner's decision. Neither gets a permanent end-to-end test.
- TST-049: only the opening balance of an account that is not a loan accepts a minus, in the account form and onboarding. It accepts one minus at the start, as "-" or U+2212, also pasted. Text that cannot be read is an error and nothing is saved; an empty field stays 0. Changing the type from or to a loan never silently loses or adds a minus.
- TST-050: renaming makes the same backup as opening the profile. If the backup or the upgrade fails, the name, avatar, photo and database stay as they were. A profile that needs no upgrade gets no extra backup.

### BBB-060: bank import, files and accounts

- The parsed files stay in Rust memory, in one session with a token that belongs to the open profile. The UI sends back only row ids and choices, so it cannot change an amount, a date or an account number. The bank import is still not available in the Import view.
- `0011_imports.sql` now has all three import tables and drops `import_profiles`.
- New dependency: `zip` 9.8.2 (MIT, deflate only), so that the app needs no ZIP code of its own. `calamine` 0.37-0.39 (a possible reader for BBB-062) also uses `zip` 9.x. The CSV and Windows-1250 code is our own, because it is short and Alior and Pekao need a special rule for quotes.
- An amount that can be read in two ways, such as "1.234", stops the import. So do an invalid own account number and a row whose account cannot be known. Each chosen file, the unpacked data of each ZIP and all CSV data of one import are limited to 20 MB.
- An archived account keeps its number, and its rows are neither imported nor stored, so they are new again after the account is restored. The accounts step says this, and the summary counts the rows.
- If the chosen account of an Alior row has a later opening date, the row is counted as too old but stays in the review, so that its account can be changed. BBB-102 must not save such a row or count it twice.
- An Erste number takes its currency from the first line of its files, also without transactions. An Alior number without non-zero rows of its own has no known currency and can be linked to any active account. The currency of each row is always checked.
- If the number of a deleted account is already used, Undo is refused with its own message and changes nothing. The toast keeps the usual 4 seconds and has an Undo button.
- For BBB-103: whether quotes are removed (Alior, Pekao) depends on the whole file, so the same row can have quotes in one export and not in another. The comparison needs a rule for this.
- Known limits: an unusual foreign account number that is not a valid IBAN can stay visible in a text. A ZIP made on a Mac can contain extra `._*.csv` files, which probably stop the import with a message. The test of a password-protected ZIP only sets the encryption flag, and no real bank files were used.
- `cargo test` 355 passed, `npm run check` 0 errors. The UI has not been run yet.

### BBB-060: tester's code review

- No money or data bugs found, and the final 0011 is accepted. BBB-060 stays In test until the I1 retest. The decisions and known limits are accepted, except the `__MACOSX/` files below.
- **ZIP crate:** `zip` 9.8.2 is too new and 9.x changes too often for code that reads files from outside. It will be replaced by `zip` 8.6.0 (deflate only), and BBB-062 will use `calamine` 0.36.1, which needs `zip` ^8.6. All protections and their tests stay. If 8.6 cannot find duplicate names through its API, an exact 9.x version that is at least 14 days old is used instead.
- **`__MACOSX/`:** only entries in this folder are skipped. Any other `._*.csv` still stops the import.
- **Quotes (BBB-103):** `"` is ignored only in the text columns that are compared for Alior and Pekao. Dates, amounts, currencies, account numbers and the Pekao reference are compared as values. The stored row does not change, the parts of `row_key` are clearly separated (for example a JSON array), and the number of rows still counts. The accepted risk goes to ADR-0025 as [A]: if the only difference is the quotes, and one row is stored and one is in the file, the file's row counts as already imported. The Erste rule does not change.
- **Counterparty number (BBB-102, BBB-103):** it is stored as in the file. It is normalised only to find own accounts and pair transfers. An invalid number is not an error and matches no account.
- **Save (BBB-102):** links, archived state, opening dates and currencies are read again in the same database transaction. One token cannot save twice, also after a double click or a retry after an error. After a failed save the review stays usable.
- **Reused account ids (BBB-102, BBB-103):** a deleted account's id can be given to a new account, and the account choices for groups and rows store only ids. The save also checks that the account is linked to one of the group's numbers. If the new account with the same id gets one of these numbers, the old choice must not come back unless the user chooses again. This needs a test.
  - The old choice can come back in the current code (found by reading it, not reproduced), so this is fixed at the start of BBB-102, without a schema change. Deleting an account removes its id from `alior_row_accounts` in the same database transaction. After a successful deletion the open import session is cleared, and its token gives `import_expired`. A failed or refused deletion keeps both. A simpler fix with the same result is fine.
  - Undo of the deletion does not have to restore the saved choice, and it never restores one that has been replaced. If `alior_row_accounts` cannot be read as JSON, the whole setting is removed and the account is still deleted.
  - Tests: all three places that store the id, a failed deletion, and every other place where an account can be deleted.

### TST-049: negative opening balance

- `src/lib/openingBalance.ts` reads and shows the opening balance in the account form, and reads it in onboarding. `amountMask` accepts a minus only with `signed`, which is off by default and used only for opening balances of accounts that are not loans.
- The form keeps the exact saved balance until the amount, the type or the loan direction is edited, so another change never changes it.
- Loans still take the amount without a minus, and the line "Zostanie zapisane" / "Will be saved as" shows it with its sign. A negative balance changed to a loan becomes `borrowed`. A positive one never becomes `borrowed` by itself. Changing a loan to another type shows the sign in the field.
- Text that cannot be read is an error in both forms, also on Finish and step 4's "Skip for now", and nothing is saved.
- `npm run check` 0 errors. A temporary Node script outside the repo passed with the real functions. It covers parsing, the mask in a simulated input, type changes in a small copy of the form logic, and loading and saving 50,019 values in both languages. There is no permanent test, because the project has no front-end test setup. The UI has not been run yet. Rust did not change.
- Older issue, not changed: every amount field with this mask shortens a pasted "1.234,56" to "1.23", because the first separator counts as the decimal one. The wrong amount is visible before saving. Reported to the tester.

### BBB-060: zip 9.1.3 and `__MACOSX/`

- The fallback is used: `zip` is exactly 9.1.3 (2026-10-27, MIT, deflate only). With two entries of the same name, 8.6.0 keeps only the last one, and its stable API cannot show that another one was lost. It also ignores the unpacked size in the header. 9.1.3 is the last 9.1.x version. The exact version makes every update a deliberate change. All protections and existing tests stay.
- `nix`, which `zip` uses only on macOS and BSD, is locked to 0.31.3 (2026-05-11), because 0.31.4 was 13 days old. Compared with the version before BBB-060, `Cargo.lock` adds `zip`, `typed-path`, `nix` and `cfg_aliases`, and `getrandom` gets two dependency entries that were already in the file. Nothing is removed, and no other package changes version.
- Entries whose full name starts with exactly `__MACOSX/` are skipped, after the check for duplicate names. Other names are still read, also with `\` as the separator, and stop the import if they are not valid bank files.
- Known limit: 9.1.3 does not have a fix from 9.8.2 for specially made multi-disk ZIP files. This case was not tested.
- Open for BBB-062 (tester): `calamine` 0.36.1 needs `zip` ^8.6. With it, the app would have two `zip` versions, and the copy used by `calamine` would have the limits of 8.6.0 above. This is decided before BBB-062 starts.
- `cargo test` 357 passed, `cargo check --locked` without warnings. The front end did not change.

### BBB-062: the .xlsx reader (tester's decisions)

- `calamine` is exactly 0.38.0 (2026-11-02, MIT). It needs `zip` ^9.0, so it should share `zip` 9.1.3. This replaces 0.36.1 above. If it does not fit, exactly 0.37.0 is tried. If that fails too, the `calamine` work stops, the tester decides, and work that does not need the reader goes on. The `zip` version does not change.
- Before any feature code: confirm with `cargo tree` and `Cargo.lock` that there is exactly one `zip`, 9.1.3, and that `calamine` builds with it. Check which features its `deflate` turns on, because Cargo combines features and the app's own code gets them too. Run all ZIP tests again and list the lock changes.
- An `.xlsx` file is not trusted. Before `calamine` opens it, the app's own code checks the same bytes in memory: the file size, a password or other encryption, duplicate names, and the bytes actually unpacked from all entries, counted without keeping them in memory. `calamine` then gets the same bytes, so the file is not read from disk again.
- The total limit leaves plenty of room for a normal template workbook and is recorded. The number of rows and columns is limited before the app builds its own data. This does not limit the memory `calamine` uses inside, which is a known limit. Every limit and every error has a test. Formulas are not evaluated and external links are not opened.
- The `zip` change (1be37af) is accepted, with the multi-disk limit. For dependencies, agents may contact only crates.io, and nothing from the project or about the owner is sent.

## 2026-12-01 (phase 9)

### TST-050: backup before renaming a profile that is not open

- Renaming such a profile now opens its database with the same code as opening the profile, so it makes the same backup by the same rules. The name, avatar, photo, registry and file are checked first. If the backup, the upgrade or saving the photo fails, the old name, avatar and photo stay. If only saving the photo fails, the upgrade stays.
- **The app cannot cause this bug:** the only place that renames a profile (Settings, current profile) always sends the id of the open profile. The fix protects the `rename_profile` command, and the bug can only be checked by a Rust test or by calling the command directly. Nothing is added to the version history.
- If the documents folder cannot be found, renaming a profile that is not open is refused, also when it needs no upgrade. This is simpler and safer than checking the version first, and opening a profile is already blocked in the same way.
- **Open question for the tester:** each migration is committed separately. If a profile is more than one migration behind and a later one fails, the earlier ones stay. A profile at version 2 can, for example, stop at version 10. Opening a profile does the same, and then the text "Nothing was changed" is not true. The backup still has the old data. A profile at version 10 is fully rolled back. This was found by reading the code; it was not reproduced or changed.
- Older risks, not changed: if saving `profiles.json` fails after the photo was saved, the new photo stays with the old name and avatar. If adding the default settings fails after a successful upgrade, the upgrade stays and the error does not name the backup. Each failed upgrade of a profile with transactions adds a backup, and these count towards the limit, so many attempts can push out older backups. Two backups in the same second get the same name, so the second one can fail.
- `cargo test` 363 passed, `npm run check` 0 errors.

### TST-050 review and TST-052 (tester's decisions)

- TST-050 passes the code review. 0.1.0 does not need this fix, because the app cannot cause the bug there either. The ticket is now P4, and the retest uses the Rust tests. Refusing to rename a profile that is not open when the documents folder cannot be found is accepted. The older risks listed above are known limits of this phase, without tickets.
- The migration runner does not change, so after a failed upgrade the earlier migrations can stay.
- TST-052 changes both `migration_failed` texts (with and without a backup), in both languages. They do not say that nothing was changed and do not promise that all the data is fine. They must also be true when the error comes after COMMIT. The backup is described as made before this attempt, because after a partly finished upgrade a new backup already has the newer version. `migration_backup_failed` stays, because then no migration has started.
- If there is no such Rust test yet, one is added: from version 2 with 0011 failing, the profile stays at version 10 and the `-before-0003` backup has the version 2 data. The next attempt makes a `-before-0011` backup and finishes. There is no E2E test for this.

### TST-051: pasted amounts

- The fix is in the shared mask (`src/lib/mask.ts`), so it covers every amount field, including new ones. All rules are in features.md, "Amount fields (TST-051)". Pasted, dropped or other text put in as a whole is read exactly or refused as a whole, and typing works as before.
- If part of the old amount stays in the field, only digits can be added, plus a minus where the TST-049 rules allow it. An amount with a separator must replace the whole old amount, so it cannot join the old text into another valid amount.
- Text can be dropped only into an empty field, always as a copy. A drop position is not reliable in both browser engines.
- The mask removes the browser's `maxlength` (13, refunds) and checks the limit itself, because the browser would cut the text. Inserted text has a limit on digits, so that the saved number is exact: 13 before the decimal separator, or 9 in rate fields. Typing does not have this limit.
- Accepted text goes in with the browser's editing command, so that undo and the budget's `change` event should work. If the command fails, nothing is inserted.
- One exception to "the field stays as it was": if the browser sends no `beforeinput` (for example some autofill), the old value is not known, and text that cannot be read empties the field.
- `npm run check` 0 errors. Two temporary Node scripts outside the repo passed: the unchanged TST-049 script and a new one that uses the real functions and simulated browser events. In the last random run, all of the more than 200,000 accepted amounts were read exactly. Rust did not change.
- **Only the real app can confirm:** real paste (with Excel cells), drag and drop, undo, the budget's `change` event, the 13-character limit, IME, WebKit on macOS, and that the mask's `input` listener runs before Svelte's.
- Older issues, not changed: a typed "1.234,56" still gives "1.23", a comma typed inside a number can cut its end, and very large typed amounts can be rounded. Idea for later: a short message when a paste is refused.

### TST-051: simpler event handling (tester's code review)

This replaces the event handling, drop, `maxlength`, IME and "no `beforeinput`" notes in the TST-051 section above, and will be done before the I1 end-to-end run. The rules, limits and tests for reading inserted text stay.

- **Why:** tracking edits changes normal typing in every amount field, which is a bigger risk than the bug. Emptying a field is not acceptable either, because an empty opening balance is saved as 0.
- **Paste:** the mask cancels the paste, reads the text for the current value and selection, and inserts accepted text with the browser's editing command. The native `maxlength` stays and is also read as a limit.
- **Drag and drop:** a drop into an amount field is always refused, and a drag cannot start from one.
- **`beforeinput`:** one character works as after TST-049. Several characters go in only if the reading gives exactly the same text, and are never converted. Inserts without data and `deleteByDrag` can be refused with one short condition.
- **`input`:** as after TST-049, with the same kind of listener (not capture). Edit tracking, putting back old values, composition listeners, `stopImmediatePropagation` and emptying the field are removed. Do not bring edit tracking back, even if something cannot work in WebView2. Choose the simplest safe alternative and report it.
- **Known limits, no tickets:** input without a usable `beforeinput` (IME, some autofill) can still be shortened. The older typing issues and very large typed amounts stay, because normal typing must not change. A refused paste shows no message. IME, dictation and macOS are not checked.

### TST-052: messages after a failed data update

- Both texts, in both languages, now say that the update did not finish and that some changes may already be saved. The backup is described as made before this update attempt. "Update" is there because during a restore "this attempt" could mean the restore. The migration runner does not change.
- A new Rust test upgrades a version 2 profile with 0011 failing. The profile stops at version 10 and the `-before-0003` backup has the version 2 data. The next attempt makes a `-before-0011` backup and finishes, and the first backup does not change.
- `cargo test` 364 passed, `npm run check` 0 errors. Nobody has checked yet how the longer texts fit on the screen.
- Found, not changed (for the tester):
  - In a `.bbb` import, "Some changes may already be saved" is normally not true. Only a copy is updated, and it is deleted after a failure. The source file does not change and no profile is added.
  - A restore replaces the profile file before the update and its backup. If that backup fails, `migration_backup_failed` ("The profile was not opened or changed") is not true. After a failed update or a failed backup before it, the app is on an empty in-memory database until a profile is opened again. The data from before the restore is in the `-before-restore` backup. This was found by reading the code and was not reproduced.
  - PCAT-05 in the test plan quotes the old text. ADR-0022 point 4 says "nothing is changed", which is true only for migration 0008 itself.

### TST-052 review and TST-053 (tester's decisions)

- TST-052 passes the code review. PCAT-05 in the test plan now has the new text, and ADR-0022 does not change. The I1 retest checks how the long texts fit, if this is possible without breaking the test app's data.
- `.bbb` import stays a known limit, without a ticket. The message says that changes "may" be saved, the source file does not change and no profile is added. If deleting the copy fails, the app ignores the error.
- **TST-053 (P2, batch I2, before BBB-062):** a failed restore must not leave the app on an empty in-memory database. 0.1.0 has the same problem, but the fix is only on `feature/imports`, and the owner decides about 0.1.0. There is no new permanent end-to-end test; the full run at the end of the phase covers the normal restore.
- Suggested steps for TST-053:
  1. Make the `-before-restore` backup.
  2. Copy the chosen backup to a temporary file with a unique name in the profile's folder. Check that it is an undamaged database of this app and not newer than this version, with existing checks where possible. Upgrade it with `open_profile` and the usual backup, finish the other steps that can fail (such as `take_custom_backup_dir`), close it, and make sure that its `-wal` has no data left.
  3. Make sure that everything in the current profile's `-wal` is in its main file. If this cannot be confirmed, stop. Only then close the connection.
  4. Replace the file with one rename on the same drive and open the new file. Never delete the old main file first or a `-wal` that may still have data, and never use an old `-wal` with the new file.
  5. If the replacement fails, open the old file again. If it works but the new file cannot be opened, show a separate, true error and do not go on with an empty database (for example, close the profile and show the profile picker with the error).
- Undo and the import session are cleared only after a successful restore, or when the profile had to be closed. The lock is held the whole time.
- TST-053 tests: a failed `-before-restore` backup, copy, check, backup before the update, update and replacement; a file from a newer version; a damaged file; data that is only in `-wal`; no temporary files left; and the existing tests of a successful restore. After each failure before or during the replacement, the schema and all rows are compared, and the app can save data again. A test-only switch stays out of the release build and is reported to the tester. The messages must be true for a restore.

### TST-051: event handling simplified

- The change follows the tester's points above. `src/lib/mask.ts` keeps no state about edits and has 120 lines (199 before, 57 after TST-049). `sanitizeAmount`, the `input` handler and the check of one typed character are the same as after TST-049. The rules and limits for inserted text did not change.
- `dragover` is cancelled too, so that the browser's own drop cannot insert text. A `beforeinput` of the type `insertFromDrop` is always refused. An empty `insertFromComposition` is left alone, so an empty input method event works as before.
- The no-break spaces in the two regular expressions are now written as `\u` codes, because an editor could silently change the invisible characters.
- The temporary TST-049 script no longer passes unchanged, because its "paste" sends raw text in `beforeinput` and expects it to be converted. A copy passes. Its only change is that it sends a real `paste` event, and the expected values are the same.
- `npm run check` 0 errors. In the new script, over 200,000 accepted random amounts were read exactly, accepted pastes also passed the `beforeinput` check, and 1,080,000 random typing steps gave the same results as the TST-049 mask. The scripts simulate browser events, so the real app still has to confirm paste, undo, the budget's `change` event and refused drag and drop.

### TST-051 review and BBB-102 rules (tester's decisions)

- The simplified TST-051 (c04c59f) passes the code review. The ticket stays open until the I1 retest in the real app.
- BBB-102 has two parts with separate commits. Part A is Rust (saving, undo, bank data and the fix for reused account ids), and part B is the screens. The import stays unavailable until BBB-103.
- **Rates:** a rate is missing only when there is none at all for the currency, as for a manual transaction. An older or a later rate is used without asking NBP. For the owner: this can affect amounts in the base currency.
  - The import may ask NBP only when `nbp_enabled` is '1', the base currency is PLN and the currency is in NBP table A. These are read from the profile that is imported into, before any request. Otherwise nothing is sent or saved. The message names the currency and says that a rate can be entered in Accounts and rates, and the review stays usable.
  - Only the currency code and the dates are sent: one range per currency, split at NBP's limit, with a timeout. The rate is from the last table on or before each date. A wrong, incomplete, empty or failed answer saves no rate from that fetch and stops the import.
  - No lock is held during the request. The session, the profile and the missing rate are checked again in the save transaction, and a rate added in the meantime is used. The rates and the import are saved together, saved rates are never replaced, and `nbp_last_fetch` does not change.
- **Duplicate money (found in the undo code, not reproduced):**
  - After an import is undone, the undo log is cleared, but only if undoing the import succeeded. The locks are held until the log is cleared. Otherwise Undo of a deletion could bring back a transaction or refund of that import, and importing the same files again would add it twice. Other recent undo entries are cleared too.
  - Undo of a deletion is refused as a whole, and changes nothing, if any of its import rows is gone, has a link again, or has a different batch or status. This covers both rows of a transfer and the refunds. BBB-103 tests the full path with a restored hidden row.

### BBB-102 part A: saving and undo in Rust

- **Save:** everything, also fetched rates, is saved in one database transaction. Before it is saved, every decision is checked again against the rows in Rust memory. The session is cleared only after the COMMIT, while the same locks are held, so one token saves only once. After a failure the review stays usable and the database is unchanged.
- **Changed since the review:** the session remembers the account each row was shown with and the account currencies. If a number moves to another account or a currency changes in the meantime, nothing is saved. Without this, money could go to the wrong account.
- **Rows:** a row without an account blocks the save, even with Skip, until an account is chosen. A row in another currency can only be skipped, and is stored as skipped. Rows that are too old, have amount 0, or belong to an archived or not imported account are counted and never stored.
- **Transfers:** the account of the bank row always uses the bank's amount. Between currencies, the user enters the other amount. The rate belongs to the account the money leaves. The other side stays free for BBB-103.
- **`row_key`** is a JSON array, so text cannot move between its parts. For Alior it also says if the row has its own account number, so a row with one never equals a row without one. This replaces the comparison of both numbers, because the key does not contain the own account. The accepted risk with quotes is in ADR-0025 as [A]. For Pekao the currency is also compared.
- **Reused account ids:** deleting an account also removes its saved choice in the same database transaction, and then clears the import session. A failed deletion changes neither.
- **Undo of a deletion** compares every stored value of its bank rows before it restores anything. A row that is gone, changed or linked again stops it with `import_undo_conflict`. The undo entry is then removed, because nothing in the app can bring the old state back.
- **Undo of an import** clears the undo log and the import session, but only after it succeeds. It is stopped by a refund from elsewhere, a property sale or other data that uses its transactions.
- **Rates:** NBP is asked from 14 days before the first needed date, in ranges of at most 93 days, with a 15-second timeout per request. If one missing currency cannot be fetched, the others are not asked for either. The NBP conditions are checked again after the request. Rates saved with an import stay after its Undo.
- **Known limits:** if a category, property or purchase is deleted during the review and its id is reused, the save uses the new one if it passes every check. Only account ids are protected from this. Quick add and refunds have the same gap. The real NBP has not been called, so its address, range limit, answers and timeout have to be checked against the service. There is no test with parallel threads. The locks were checked by reading the code and with a second save started during the request.
- `cargo test` 412 passed, `npm run check` 0 errors. In one debug run with 2000 rows, the review took 314 ms, the save 490 ms and undo 330 ms, without the UI. `0011_imports.sql` and `Cargo.lock` did not change.

### BBB-102 part A: tester's code review

- Part A (22e9f57) passes the code review, with no changes needed. The ticket stays open until the I1 retest. The decisions above are accepted, also the memory of what each row was shown with and the Alior `row_key`.
- After `import_row_changed`, the review loads the view again. A decision stays only if the row's account and currency have not changed and the decision is still allowed. Otherwise the row needs a decision again, and nothing is chosen silently.
- **Reused ids of categories, properties and purchases:** accepted as a known limit if leaving the review drops it. While the review is open, its page and dialogs must offer no way to delete one of these. If there is one, the tester decides before part B is committed. The simplest fix would be to expire the session after such a deletion, as for accounts.
- **Real NBP service:** the tester checked it on 2026-12-01 with read-only requests that contained only a currency code and dates. A range of 93 days, counting both ends, works. So does one of 94 days, so 93 is safe; the exact limit was not checked. The answer has the fields that the code reads. A range that ends today works before today's table is published, and a range with only a weekend gives 404, so going back 14 days is needed.
- **Known limit:** the tester used `curl`, not the app's `download` function. That function's own request, its timeout and real errors have not been tested. Automated tests never call NBP, and agents do not contact it.
- The tester measures opening the review with 2000 rows in the app. Part B has no separate end-to-end run or build.

### BBB-102 part B: review, summary, bank data and list of imports

- The whole flow is in `BankImport.svelte`, and the state of one review is in `bankImport.svelte.ts`. The rules for decisions are pure functions in `importReview.ts`. The app does not show the flow yet. BBB-103 turns it on in the Import view, with a new text instead of `import.soon` and the Help step.
- **After a failed save** the view is loaded again, except when the session has expired: then the app says so and returns to the file choice. A decision stays only if the row's account and its currency are the same as before and the decision is still allowed. The other account of a transfer needs the same currency too. A change of a purchase clears the refund that uses it, with a message. If the reload fails, saving stays off until it works.
- If the user changes a row's account, a decision that is still allowed stays. The tester can change this.
- **Leaving** asks first: Cancel, another view, back and forward, switching the profile, and "Edit categories" in Quick add. After confirming, the session is cancelled before anything else opens. Closing the window, reloading, changing the month and the first accounts step (no decisions yet) do not ask. Leaving during a save says that it may still be saved, and a toast then gives the result. That toast can be lost if another profile is opened within 4 seconds.
- **No way to delete during the review** was found by reading the code. Two unlikely ways are closed: a late "open transaction" answer from Bills could have opened the edit form with Delete, and an edit form that was already open could have stayed open. The app now ignores the first and closes the second when the review opens, so unsaved changes in that form are lost. A second running copy of the app was not checked.
- **Many rows:** transfers and refunds are never replaced. A property category can be set before its property only in the tools for selected rows, and those rows then still need a decision. Similar rows are found in Rust (`similar_import_rows`), because the UI has only masked texts. It returns only row ids, and BBB-061 uses the same matching. The prompt opens only when no rows are selected, and Alt+P moves to its text.
- **Bank data:** the button uses free space in the footer, and its view is a separate layer. The imported mark is a small badge on the transaction icon, so it does not move anything. Bill payments, bill history and property outlays do not have the mark.
- **For the owner (layout):** at 1280x650 the review has one line per row, with about 9 rows and short descriptions (the full text is in the tooltip). Two lines would show about 5 rows with longer descriptions. At 960x640 it has two lines. The sizes are calculated from the CSS and still have to be measured in the app.
- `cargo test` 415 passed, `npm run check` 0 errors. A temporary Node script outside the repo passed 29 cases. With 2000 rows, each step of the decision logic takes a few milliseconds at most, without drawing. The screens have not been run in the app.
- Version history lines for when the import is turned on (BBB-103):
  - PL: "Import z banku (Erste, Alior, Pekao): przed zapisem wybierasz dla każdej transakcji kategorię, przelew, zwrot albo pominięcie." / "Kategorię, nieruchomość lub pominięcie można ustawić dla wielu zaznaczonych transakcji naraz, a kategorię też dla podobnych." / "Transakcje z banku mają znaczek na liście, a ich oryginalne dane można zobaczyć w edycji. Dane zwrotu z importu są w jego szczegółach." / "Ostatni import można cofnąć."
  - EN: "Bank import (Erste, Alior, Pekao): before saving, you choose a category, transfer, refund or skip for each transaction." / "You can set a category, a property or skip for many selected transactions at once, and a category also for similar ones." / "Bank transactions have a mark on the list, and you can see their original data when you edit them. The data of an imported refund is in its details." / "You can undo the latest import."

### BBB-102 part B review and BBB-103 rules (tester's decisions)

- Part B (ce8e75e) passes the code review. The ticket stays open until the I1 retest, which checks the sizes, the header, focus and toasts. If the user changes a row's account, a decision that is still allowed stays. The review keeps one line per row at 1280x650, and the owner will judge it. A second running copy of the app stays a known limit.
- **Relinked numbers (found in the code, not reproduced):** stored rows were to be compared by the app's account, so linking a number to another account would make them look new and could add the money twice. They are compared by the bank's account number instead ([A] in ADR-0025).
  - `0011_imports.sql` gets `import_rows.account_number` (NOT NULL), the normalised number the row belonged to when it was saved. It is the row's own number, or its only candidate. Otherwise it is the group's number that is linked to the chosen account, read in the save transaction. If that is not exactly one number, nothing is saved. The index is on (`account_number`, `row_key`). `account_id` stays for account use, transfers and history.
  - The key must be the same. For a row with its own number, it must also equal the stored number. For a row without one, the stored number must be one of all its candidates, not only the linked ones. The current link, account and archived state do not decide whether a row is repeated.
  - Stored rows of a relinked number stay hidden, and their money stays where it was. A restored row goes to the account chosen now, and both its account and its number are updated. An identical row of an account's new number is not repeated, but it can be yellow. Yellow looks at the account chosen now.
  - Rows without a number in several files: the largest possible matching among rows with the same key is used, and the order does not matter. If the candidate lists of two new rows only partly overlap, both are shown and the user has to decide, because different accounts do not prove different payments. "Same transaction" creates one transaction and stores both bank rows. If this cannot be simple and safe, the import stops and asks the user to import the files one after another. Nothing is guessed.
  - `account_number` is private, like `raw`. Undo of a deletion also compares it. It is never sent to the UI, logs or error texts.
- The import is turned on only when both parts of BBB-103 work together, without a separate end-to-end run. BBB-061 comes next.

### BBB-103 part A: repeated rows, duplicates and transfers in Rust

- **Comparison:** a file row matches a stored row with the same key if the stored `account_number` is one of the file row's numbers (its own number, or all candidates). Each file can match each stored row once, with the largest possible matching. Rows that can be restored are matched first, then the others by id. A new row from an earlier file hides a later one only if its candidate list is equal to the later list or inside it. The chosen account never matters.
- **Order of files:** by the length of the longest candidate list, then the numbers, then the content, so the order in which the user chooses the files does not matter. This makes "fewest own accounts first" exact: numbers that appear only as own numbers in rows of an Alior file do not count.
- **Too old rows** never hide another row. They can only use a stored row that the importable rows of their file left over. Rows with amount 0, "Do not import" or an archived account do not take part.
- **Partly overlapping lists:** both rows are shown, the later one is yellow, and saving is blocked until the user answers. The answers are kept in the Rust session. "Same transaction" needs an account from both lists. It creates one transaction and stores both rows, and the second row always gets the result of the first. "Add as new" keeps both.
- **New column `import_rows.counted`** (0 or 1, 1 by default): the second row of "Same transaction" has 0, so it is kept as bank data but never compared. Otherwise a later file with a real second payment would show 0 new rows and the payment would be lost. There is also an index on `account_id`, because checking the use of an account would read the whole table.
- **Order of the rules:** repeated rows, a link to an earlier import, a pair in this import, a possible duplicate, a transfer by default, and then BBB-061 rules. A suggestion needs exactly one possible match, and nothing is used twice. Every suggestion is sent with the decisions and checked again on save. If anything shown has changed, nothing is saved.
- **Possible duplicates** are compared with whole transactions, both sides of transfers, refund payouts, split lines that move money and due occurrences. A match that already has a bank row is suggested only if a chosen file includes its account number and covers both of its dates. Otherwise it can be a real second payment, so the user decides.
- **Occurrences** become transactions with the bank's date, and the rule's original date is marked as created. Confirming an occurrence now saves the transaction and its record together, also outside the import.
- **Transfers:** nothing becomes a transfer by default if something else can be its other side. Two separate transfers from opposite rows are refused (`import_transfer_twice`) if their accounts and amounts are the same and they are at most 5 days apart. If both are real, one has to be skipped and added by hand. If the other row is from before its account's opening date, a transfer with that account is refused, because its opening balance already includes the money.
- **Hidden rows:** restoring updates the stored row only if it is unchanged and has no link. A restored row cannot be skipped and gets the account chosen now. Undo of the old deletion is then refused, and this whole path is tested.
- **Known limits:**
  - If a saved transfer used a wrong opening date, a later row from before that date is not connected to it, and that side can be counted twice.
  - If overlapping files are imported separately and a card row gets the wrong account, the payment can look new again. It is not yellow, because yellow looks only at the chosen account.
  - If identical payments are split between files so that no file has both, they count as one.
  - Many equal amounts on nearby dates can give many matches. This has no limit and was not timed.
- `cargo test` 471 passed, `npm run check` 0 errors. Tests with a fixed seed compare the row counts with a separate check of all possibilities. In one debug run, the first review of 2000 rows took 338 ms with 5,000 transactions, 2,500 stored rows and 2,000 occurrences. Saving all rows as skipped took 310 ms, without the UI. `Cargo.lock` did not change.

### BBB-103 part A: tester's code review

- Part A (75b0082) passes the code review, with one change that is due before the import is turned on. `counted` and the index on `account_id` are confirmed. A match that already has a bank row keeps its stricter rule, because one more choice is better than losing a real payment. The known limits above are accepted.
- **The change:** partly overlapping lists always block the save until the user answers, also if the shared accounts cannot be imported. "Same transaction" is offered only for rows that share an account that can be imported, after earlier answers have narrowed the lists. Rust decides this for each possible row and refuses any other choice. A row must never need an account when there is none to choose.
  - If no row allows "Same transaction", the user can only choose "Add as new" or Skip. Skip is saved as "Add as new" with the decision Skip, and applies only to that row. The text says that if this is one payment from an account that is not imported, both rows must be skipped.
  - If "Same transaction" stops being possible, the question comes back and blocks the save. It never becomes "Add as new" on its own.
- **Known limits (added):**
  - A row that is too old or not imported is not compared. If another file has the same payment with a longer candidate list, that row is still shown and can be added to another account without a question. Hiding it could lose a real payment. The Help step or the accounts step says that a card payment must be put on the account it was made from.
  - `import_transfer_twice` compares both amounts, so it cannot catch two separate transfers between currencies that were added by hand with different amounts.
- The number of matches has no limit. The screen only avoids drawing a very long list, if that is simple.

### BBB-103 part B: screens, and the bank import is on

- **The bank import is on** in the Import view ("Importuj z banku" / "Import from bank"). The old text about column mapping is gone. Help has an import step, so the tour has 7 steps, or 13 with the Properties module. This version is only on `feature/imports` and has not been run in the app yet.
- **Rust change from the tester's review** (its own commit): partly overlapping rows always ask, and Rust says for each possible row if it can be the same. Each new view clears a "Same transaction" answer that is no longer possible, so it cannot come back on its own. "Add as new" stays if there are fewer possible rows. It is asked again for a new row, or when "Same transaction" becomes possible. The new tests also link a transfer between currencies with exact amounts in both orders and found no bug.
- **Skip without "Same transaction"** has two steps. The row's decision is cleared, the answer "Add as new" is sent, and Skip is set only after Rust confirms it. If that fails, the row still needs a decision.
- **Suggestions** are the starting decisions. They are sent with the import and replaced by a new view until the user changes them. A user's choice stays only if it is still valid. A new match clears any decision except Skip and a valid "Same transaction", and splits a pair. After a split both rows need a decision, and the suggestion does not come back. A message says how many decisions were cleared.
- **Two more guards against double money:** if the user changes a suggested link or pair, unchanged default transfers that could be its other side are cleared. Two possible pair rows cannot both be transfers to each other's account, whatever the amounts are.
- **Session calls** (accounts, restoring, answers, hidden rows and reloads) are sent one at a time, and saving waits for them. After a failed call, the view is loaded again first.
- **Many rows:** bulk category and bulk Skip do not change rows that have an unanswered question (possible duplicate, pair, notice or overlap). Similar rows also need `rules_allowed`. The app cannot skip many such rows at once (for the tester and the owner).
- **Look:** a row that needs an answer is yellow, with a red edge and "Do uzupełnienia" / "Needs a decision". The choice and its reason are on one button, which opens the dialog. The row height does not change. Lists in the dialog show 20 items at a time, with the chosen one first.
- Hidden rows are shown in grey in the same list. If there is nothing to save, the button is "Zakończ" / "Finish". Without an active account, the file step says to add one first.
- Without `may_belong_to`, the screen uses a wider rule to clear default transfers, so it can ask more often than needed.
- `cargo test` 476 passed, `npm run check` 0 errors. A temporary Node script outside the repo passed 53 cases, and one compares its field names with Rust and `api.ts`. The view of 2000 rows with 10,000 matches is 6.5 MB, and parsing it took 11-33 ms in Node. Sending it to the app and drawing it were not measured. All sizes are calculated and still have to be measured in the app.
- HELP-02b and HELP-03 in the test plan still say 6 steps, so they need an update.

### BBB-103 review, BBB-061 and the I1 end-to-end round (tester's decisions)

- Both BBB-103 commits (e685e8c and 9eaf0b2) pass the code review. The ticket stays In test until the screens are checked in the app. The wider rule without `may_belong_to` stays, because one more question is better than double money.
- **Bulk Skip** still does not change rows with an unanswered question, because skipping many of them at once could hide real payments. For the owner to judge: is this convenient enough?
- **BBB-061 matching:** one Rust function prepares the text for rules, similar rows, suggested fragments and rules from history. A fragment copied from an imported description, also with " - ", must match the row it came from. Descriptions and `row_key` do not change.
  - Rules never match masked text, and a suggested fragment never contains masking characters. Rust checks a fragment against the original text before it offers it. Without a safe one, the field is empty or nothing is offered. The original text never goes to the UI.
  - Rules from history check a transaction with bank rows against the bank's original text, because its description can be edited. With several bank rows, the one with the transaction's direction and account is used. A transaction without bank data follows the spec, and the user confirms the suggestion. Nothing new is stored and there is no migration. If that is not possible, this part stops and the tester decides before the end-to-end round.
  - Rules come last. They fill in only rows with `rules_allowed` that the user has not touched, and are worked out again after every new view. They never replace a user's choice, even one that was cleared. If `rules_allowed` becomes false, what a rule filled in is removed. If the spec does not say what to do about a conflict between rules, the row stays undecided.
  - Archived targets, or a category that does not fit the row's direction or property, never give a decision that can be saved.
- **I1 end-to-end round:** one build, then one spec per command. There are about 3-4 new import tests: the main path with red rows and the blocked button, importing again with Undo, a transfer across two imports with balances, and one for BBB-061 only if it cannot be added cheaply to the others. The related specs and the updated `property-categories.spec.ts` also run. HELP-02b and HELP-03 are updated for 7 and 13 steps. A new test writer works from the docs and uses only invented files, and there are no NBP calls. The tester measures sizes, contrast, focus and speed.
- `0011_imports.sql` is final once "E2E done" is sent. That message lists the specs, their results and any reruns, the time of the exe and its commit, and where the invented files for the three banks are.

### BBB-061: import rules

- **One function for the text:** `similar::prepared` is used for rules, similar rows, suggested fragments and rules from history. It leaves out words that are exactly "-", so "ABC - DEF" and "ABC DEF" match, also when the bank wrote the dash. Hyphens inside words stay. Descriptions and `row_key` do not change. A copied number that is masked cannot match, but the words around it can.
- **Fragments** now come from Rust, so `importFragment.ts` is removed. A fragment is offered only if it is in the original bank text and in the masked counterparty and title together, and it never has digits or `*`. This also keeps parts of an account number out of it. `ref:` words and the word after a separate `ref:` are never suggested. If there is no safe fragment, the field is empty.
- **Order:** a rule with an account, then the longer text in characters, then the newer rule. The best match decides alone. If it cannot be used, the row stays undecided and no other rule is tried. Rules with `regex` or a text under 3 letters, which the app never creates, are ignored.
- **In the review,** a rule only suggests a category. It is not part of what the save compares, so a changed rule never blocks the import, and the category on the screen is what is sent. A filled-in row has its own mark, which any change by the user removes. Rules are worked out again after every new view, and never after a user's choice, a cleared decision or an overlap question, also after its answer. After a reload, a row whose account or currency has changed gets no rule.
- **The prompt** opens after every complete choice of a category, unless rows are selected, or there is nothing to add. The rule is saved first, through the session queue, and only then do the similar rows change. If it fails, nothing changes and the prompt shows it. An existing rule with the same text and account changes only after a question.
- **Rules from history:** a transaction with bank rows uses only the bank's original text of the row with its account and direction. If there is none, its lines are left out. With several such rows, all must contain the fragment. Transactions without bank rows use their description. A tie gives no proposal, and neither do mixed properties. The list shows how many other lines the rule would also match with another category or property. Nothing new is stored, and 0011 did not change.
- **Settings:** the rules are in Finances, with a form, a search when there are more than 10 rules, the reason why a rule is not used, and "Suggest rules from history" (also at `/settings/finance#suggest-rules`, for BBB-062).
- **Categories and accounts:** merging a category moves its rules. A category or account used by a rule cannot be deleted, and the error names up to 5 rules. The Delete button is hidden in that case, so the user rarely sees this message. A rule still locks the currency of its account. With the Properties module off, or after a property is sold or handed over, its rules are not used.
- `cargo test` 513 passed, `npm run check` 0 errors. The new temporary Node script passed 18 cases. The old script needs a saved copy of `importFragment.ts` to run, and 2 of its 53 cases fail because of intended changes, which the new script covers. In debug runs, opening 2000 rows with 300 rules took 869 ms, and rules from history for 10,000 lines took about 1.1-1.3 s. The screens have not been run in the app.

### For the owner after batch I1 (nothing waits for these)

- Review layout: one line per row at 1280x650 with short descriptions, or two lines with fewer rows.
- Bulk Skip leaves rows with an unanswered question. Is this convenient enough?
- Should the app show which import rules use a category or account before anyone tries to delete it? Today the Delete button is hidden, so the message that names the rules is rarely seen.
- Should a rule keep locking the currency of its account? A rule stores no amounts. The current behaviour was kept.
- Income with mixed properties gives no rule proposal. Should the app suggest only the category?
- A refused paste shows no message (TST-051). Is a short message needed?
- If the app already has a rate for a currency, even an older or later one, the import uses it and does not ask NBP. This can affect amounts in the base currency.
- The prompt after choosing a category now also opens when there are no similar rows, so that a rule can be created. Is that too often?
- All messages disappear after 4 seconds, as the owner decided. Can the longest restore message (4 sentences) be read in that time?

### BBB-061 review, and a bug found by the I1 end-to-end tests

- BBB-061 (c080a35) passes the code review, and all eight points where it goes beyond the spec are confirmed. That includes the dash rule and ignoring only rules with `regex` or fewer than 3 letters. A best rule for the other direction also decides alone, so a row can stay undecided although a shorter rule would fit.
- **Bug (P1, BBB-060, no TST ticket, because the import is not released or accepted):** every import that showed the accounts step was cancelled before it could be saved. The review opened without a session, and saving gave `import_expired`. IMP-01, IMP-02 and IMP-03 found it. The app's recorded commands showed `cancel_bank_import` right after `save_import_accounts`, with the same token.
- **Cause:** the step cleared `view` and then handed the import to the review, but its `onDestroy` still cancelled `view.token`. In Svelte 5.59.2, code that runs while a component is removed can read the old value of a `$state` that changed in the same update. Such code must use plain variables to decide what to cancel, save or close.
- **Fix:** a plain `tokenToCancel` says which session the step still has to cancel. It is set when the step shows a session and cleared before the handover. After a failed save and reload the step still owns the session, so leaving now cancels it. Rust ignores a cancel with an old token, so a newer session is never cancelled.
- **Checks:** a temporary script outside the repo ran the real components with Svelte's client compiler and a small fake page. The old code passes 20 of 27 cases and the new code passes all 27. `cargo test` 513 passed, `npm run check` 0 errors. IMP-01 to IMP-03 are the regression tests in the app. All other cleanup code in `src` on this branch was checked, and nothing else had to change. The code in 0.1.0 was not compared separately.
- Found, not changed: if the import expires while the accounts step is open again from a review, the old form stays and the message is not shown. The next save shows the error. This was found by reading the code and was not reproduced.
- BILL-05 was right only in November, because its first period was a fixed month. It now depends on the current month, and its exact values did not change (accepted by the tester).

### Batch I1: end-to-end results

- **First build (c080a35):** smoke, property-categories, onboarding, layout, transactions, refunds, undo, recurring, recurring-bills, profiles, data and properties passed. bank-import failed 0/3 because of the accounts step bug. bill-schedules passed 2/3, and BILL-05 passed after its test was fixed.
- **Second build (2551902):** smoke 3/3, bank-import 3/3 and bill-schedules 3/3, each in one run. IMP-01 to IMP-03 did not change between the builds. Of the app code, only `BankImportAccounts.svelte` changed, and only `/import` uses it. The other 11 specs therefore still count from the first exe. There were no low-memory stops.
- **Temporary overlap check (second build):** two sample Alior files with the same card payment and "Same transaction" gave one transaction on the shared account, both bank rows (`counted` 1 and 0) and exact balances. "Add as new" was not tried. The temporary spec is not in the repository.
- **Not run in the app:** an import with the archived account message, and a later Alior import that asks about the same group again.
- 2551902 passes the tester's code review. Known limit (found by reading the code, not reproduced): if the import expires while the accounts step is open again from a review, the old form stays without a message. Nothing is saved, and the next save shows the error. There is no ticket, and nothing changes before "retest done".
- `0011_imports.sql` is final from now on.

### Batch I1 retest passed

- The tester retested the exe built from 2551902 and found no new app bugs. The full record and what was not checked are at the end of `docs/testing/test-plan.md`. The review of 2000 rows opens in 0.5-0.6 s (the limit is 3 s). Saving them was not timed.
- The two gaps listed under "Not run in the app" in "Batch I1: end-to-end results" are now checked: the archived account message, and a later Alior import that asks about the same group. "Add as new" also works.
- TST-049 to TST-052 are Done, with the limits in the record. TST-050 has only Rust tests, and the long TST-052 messages were not seen in the app. "Fixed in" says 0.2.0, the planned version of phase 9, as earlier batches did before a release. If the owner wants a fix in 0.1.0 too, that changes. The app version has not changed.
- BBB-060, BBB-061, BBB-088, BBB-102 and BBB-103 stay "In test" until the owner's manual test. Batch I2 started with TST-053.

### TST-053: safe restore

- The chosen backup is copied next to the profile, checked (`integrity_check`) and updated there. The profile's `-wal` is emptied into its main file, the connection is closed, and one rename replaces the file. The app never deletes the profile's `-wal` or `-shm`. If one is left, the restore stops. The details, crash points and limits are in data-model.md ("Restore").
- After a failure, the profile normally stays open with its old data, Undo and the import. If neither file can be opened, the profile is closed, and the picker shows the error and the full path of the `-before-restore` backup. There is no in-memory database any more. All locks are held for the whole restore, and `list_profiles` now waits for it.
- Found by reading the code: the old restore, also in 0.1.0, could delete the oldest chosen backup before copying it. Now old backups are removed only after a successful restore. Opening a profile still removes them as before.
- **Checks:** `cargo test` 534 passed (21 new) without warnings, and `npm run check` 0 errors. Tests recreate the files that a crash leaves before, between and after the steps, but not a crash inside the checkpoint or rename. The second cargo run was stopped because memory was low. After a wait, only that run was repeated, with one build job, and then the full set was run once. cargo used its own folder, and the tested exe did not change.
- **Remaining risks** (see "Limits" in data-model.md): another program that opens the profile just before the rename (macOS); changes made by another program after `-before-restore`; a power loss on network drives or disks that lose synced data. A failed `VACUUM INTO` may leave a partial file with a backup name that counts towards the limit. This comes from reading the code, was not reproduced, is also in 0.1.0 and is not changed.
- **Not tested:** a failing `Connection::close`, a real full disk or power loss, macOS, and the screens in the app. The long messages may not be easy to read in a 4-second toast. Windows paths in the messages were not checked by the text script.

### TST-053 review and the BBB-062 reader check

- f73f314 passes the tester's code review without changes, and the remaining risks are accepted. TST-053 stays "In test" until the I2 retest. It is the owner's decision whether 0.1.0 gets the fix.
- **A partial file after a failed `VACUUM INTO`** stays a known limit (P4, no ticket). Deleting the file after an error is not safe: if the name is already taken, `VACUUM INTO` also fails, and the deleted file would be a good backup. A safe fix would write to a new temporary name and then rename it without replacing an existing file.
- **`calamine` 0.38.0 fits.** There is exactly one `zip`, 9.1.3. The lock file only got new entries (`calamine`, `atoi_simd`, `codepage`, `core_detect`, `debug_unsafe`, `encoding_rs`, `fast-float2`, `multiversion_no_op`, `simdutf8`, `zopfli`) and the links to them, and no version changed. All of them have MIT, Apache-2.0 or BSD-3-Clause in their licence terms. Only `encoding_rs` has a build script.
- **Features that change for the existing code:** `deflate` of `zip` adds `deflate-zopfli`, which is used only to write files. `quick-xml` (also used by Tauri's build tools) gets `encoding`. On Windows, `simd-adler32` gets `std`. Compared on Windows x64 and macOS arm64 with `cargo tree`. Built only on Windows.
- **Checks:** the ZIP tests and all 534 Rust tests pass with the new lock file. The only warning is that `calamine` is not used yet.
- BBB-062 is built in two parts: the Rust module first, then the dialog and the report.

### BBB-062: the column headers wait for the owner

- The tracked docs describe most columns only in words. The tester decided that nobody guesses the missing names: two columns of the same type could be swapped without any check noticing, and invented test files would have the same mistake. Reading the registers by column order was rejected too.
- Opening any `.xlsx` file for this, also the empty template, needs the owner's approval. The questions are in the backlog, under "Open questions for the owner".
- **What goes on:** safe reading of the file (part A1), then everything that works on plain structs (part A2): accounts, categories, skipped rows, warnings, balance check, rates, the report and the new profile. Turning the tables into these structs will be one small function, written after the answer. The dialog is built now only if it needs no temporary code. Until then no command can import a file, and the button stays disabled.
- **End-to-end tests:** after these parts, one build and only smoke, data, profiles and bank-import, plus specs for other changed shared code. Then the tester retests TST-053. The Excel test and the full suite wait until BBB-062 is finished. No test uses an invented Excel layout in the app.
- The project has no licence list, so nothing was added for the new packages.

### BBB-062 part A1: reading an `.xlsx` file safely

- `src-tauri/src/excel_import/` checks the bytes of the file and returns plain tables with the real Excel row numbers. It has no command and no column names yet, and it is built only for tests. That is why cargo says that `calamine` is not used.
- **Before `calamine` opens the same bytes:** the limits on the file, entries and unpacked bytes cover every ZIP entry. Encrypted entries, names that differ only in case or slashes, and wrong checksums are refused. A small scanner (`xml.rs`) reads the same parts as `calamine` and refuses XML that the two could read differently. It also checks the position of every cell on sheets with tables, and every declared range.
- **`calamine` reads only strings, styles and single cells in order.** Its table and range functions are not used: they build a full rectangle, and its table code uses `headerRowCount` where it should use `totalsRowCount`. Our code reads the table definitions itself. A formula without a saved value has its own cell type.
- **Memory** (peak of allocated bytes in debug builds, without the file itself): 199 MB for the worst single case, a ZIP directory full of tiny extra fields. Combined cases were not measured. The estimate is 500-600 MB plus the file, and it is not a hard limit. A file with 1.9 million cells took 24 s to read. Release builds were not measured.
- **Panics:** `catch_unwind` turns a panic into `excel_damaged` only in debug builds. Release builds use `panic = "abort"`, so a panic inside `calamine` or `zip` would close the app. The known causes are checked first, except a format with over 255 open `[`, which panics only in debug builds and was not tested. The tests with damaged files found no panic. Changing the setting would affect the whole app, so the tester decides.
- A lying size in a ZIP header is refused, but usually as damaged, because `zip` stops one byte after the declared size.
- **Checks:** `cargo test` 564 passed (30 new). No low-memory stops, and the tested exe did not change. Not tested: real files, real ZIP64 end records, macOS and release builds.

### BBB-062: changes to A1, and part A2 (import without the layout)

- **A1 (8ab6918):** 43237bf passes the tester's code review. `panic = "abort"` stays, and `catch_unwind` is gone, because it did nothing in release builds. Formats with more than 255 `[` are refused. A new test with an invented file like the ones Excel saves found a bug: a table with alt text (`x14:table`) made the importer refuse the whole file as damaged. This is fixed. The test does not prove that a real file can be read.
- **A2:** the code works on plain structs (`budget.rs`). One function, not written yet, will fill them from the tables. A2 applies the rules of the spec, gets the rates, creates the profile and writes the report. The choices that the spec left open are in features.md. Everything is built only for tests, no command can import a file, and the schema does not change.
- **Saving:** the rates are fetched first, with no lock held and no folder created. Then one database transaction writes all the data, checks the row counts and balances and stores the report. The registry changes last. After an error the new folder is removed. If that fails, or after a crash, a folder that the app does not show can stay.
- **Rates:** NBP is asked only when the base currency is PLN, even though NBP is off in the new profile (spec). If a range fails, only its dates use the file's rate. A file rate goes into the rate history only for a currency without any NBP rate. In a currency with both, changing the date or account of a row that used the file's rate takes an NBP rate.
- **Shared code:** `commands.rs` (base currency, currency codes and budgets), `nbp.rs` (one range at a time) and visibility in `profiles.rs`. `write_budget` now checks the category inside its transaction.
- The report does not mention moving loans to the Loans & leasing module, because that module is planned for 0.4.0.
- **Open for the tester:** plain numbers as dates and very old years (they move every opening date), two sheets for the same month (a copied sheet counts twice), negative plans, and error codes without a place in the file.
- **More questions about the template:** where a sheet's month and year are, whether one file can have more than one year, what unused rows contain, whether the opening and closing balances are in the account's currency, whether a plan can be a formula, and whether the month template sheet is still there.
- **Checks:** `cargo test` 606 passed (41 new in A2), no warnings except the unused `calamine`, and no low-memory stops. The tested exe did not change. 1,992 rows take 0.88 s from the structs to the profile, and reading a similar invented file takes 0.81 s. These are separate debug runs, without NBP and without the real layout. No request was sent to NBP. Not tested: real files, release builds, macOS, a real crash and a full disk.
- **Part B:** the import dialog waits for the missing function, because it would need temporary code. The report view could be built now, but until then no profile has a report, so it waits for the dialog.

### Batch I2, first end-to-end round (TST-053 and shared code)

- One build at 6895daf, then smoke 3/3, data 4/4, profiles 7/7, bank-import 3/3, onboarding 3/3, transactions 11/11 and transactions-periods 3/3. All 34 tests passed on the first run. No reruns, no low-memory stops and no changes in `e2e/`. This is not the full run at the end of the phase.
- BAK-04 makes a successful restore. Failed restores and the closed profile were not run in the app: the new cases BAK-15 to BAK-17 use Rust tests and manual checks. BAK-15 does not list `migration_failed` as covered, but `a_backup_that_cannot_be_used_changes_nothing` checks `restore_failed|migration_failed` for backups from versions 10 and 2.
- The E2E build did not show the warning about the unused `calamine` that `cargo test` shows. Nobody looked into why. `calamine` is compiled in this build, but the app does not use it.

### BBB-062: A2 review decisions and new owner questions

- 8ab6918 and 6895daf pass the tester's code review, and changes were requested. Dates before 2000 are not imported and are listed with their own reason. Every month with several sheets gets a warning with their names, also before the import. Errors give the sheet and row when they are known. Negative plans stay not imported. The spec is corrected, also the sentence about the Loans module. A blank account name with an unreadable opening balance is reported if that is a small change. The remaining risks are accepted.
- The missing function must check the exact header names and stop if a needed one is missing or repeated. The dialog (part B) says that only currencies and dates are sent to NBP, and it shows the warnings about repeated months before the import.
- The owner's questions in the backlog are wider. They now ask to open the whole empty template, with its formulas, and about changes in the later files. An earlier yes to the headers covers only sheet names, table names and header rows. Nobody opens any file until the owner agrees to this version in the developer's session.

### TST-053 retest passed

- The tester retested the exe built from 6895daf and found no new app bugs. TST-053 is Done, fixed in 0.2.0 unless the owner also wants it in 0.1.0. The full record is at the end of `docs/testing/test-plan.md`.
- Damaged backups, a restore while a second SQLite connection has the profile open, and a normal restore were checked in the app, with all rows compared.
- The closed profile was checked only in the interface, with a simulated answer. The real closing is covered only by Rust tests. Undo and an open import after a failed restore, a real failure to open the profile, a full disk, power loss and macOS were not checked in the app.
- BAK-10 to BAK-14 (choosing a backup folder) are retired, because BBB-078 removed that choice.

### BBB-062: A2 changes after the review

- **Dates before 2000** in dates and plain numbers: the row is listed with its own reason. Its date cannot change the opening date or the usual year, or create a category. The row still counts as data for its sheet. A sheet month before 2000 counts as not known. If a transaction makes the opening date earlier than the first sheet with data and a known month, a warning gives its place and the new date.
- **Several sheets for one month:** each such month has a warning with all the sheet names. The plan returns it, so the dialog can show it before the import. The balance check gives its own reason when the last month is repeated.
- **Errors with a place** use `code|row|sheet` (`code|row|row|sheet` for a repeated account). The sheet name is last, so it can contain `|`, and it is shown in one line. The lists of accounts, categories, rates and opening balances now carry their sheet name and row numbers. No sheet name is in the code.
- Opening balances without an account name are reported with their row, unless the amount is empty or 0. Closing balances without a name work as before. The spec is corrected (dates, negative plans, loans) and has the rules for the missing function and the dialog.
- **Still possible:** a wrong date from 2000 on is imported (some get a warning). Copied sheets are imported (with a warning if both months are known and the same). Swapped columns or wrong categories can pass the balance check. If two wrong transactions move the opening date, only the earliest is named.
- **Part B needs:** a fetch result that tells a connection error or a timeout from "no data". The bank import must work as now.
- **Checks:** `cargo test` 613 passed (7 new), and the only warning is the unused `calamine`. No low-memory stops, and the exe from 6895daf did not change. All code changes are in `excel_import`, which is not in the app, so there was no new build or end-to-end run.
- BBB-062 waits for the owner's answers (see the backlog). The missing function, the dialog, the Excel test and the full end-to-end run come after that. No other work is started.

### Owner's answers about the Excel import (2026-12-02)

- **0.1.0:** the fixes TST-049 to TST-053 come with 0.2.0. 0.1.0 does not change.
- **Files:** the developer session may read the empty template and an anonymised test file made from a real one. Both stay outside the repository, and the work uses copies.
- **Not in git:** the table and column names of the template, the tests of the Excel import and the test files. They stay only on the developer's computer, in paths listed in `.git/info/exclude`. The feature is temporary and will be removed later.
- **One year:** a file never has months from more than one year.
- **Decisions:** the names are in one local file. A build without it (for example on GitHub) has no Excel import, and its button stays disabled. The owner and the client import with an app built on the developer's computer. The tests that are already committed are moved out of git in a new commit and kept locally. `feature/imports` is never pushed, because its older commits still have them. Only one squashed commit goes to `main`.

### BBB-062: the importer's tests leave git

- At the owner's request, the tests of the Excel import are no longer in git. They are kept only on the developer's computer, in a folder listed in `.git/info/exclude`, and a copy is kept outside the repository. The older commits of `feature/imports` still have them, so this branch is never pushed.
- `build.rs` sets `excel_local_tests` when the local tests exist, and `excel_layout` when the local layout file exists. Without the local folder, the importer is not compiled. The app builds, its 534 Rust tests pass and `npm run check` is clean, with no new warnings. The Excel import button stays disabled. With the folder, all 613 tests pass.
- The privacy check before each commit refuses files from the local folder and Excel files.

### BBB-062: template names removed from the current docs

- At the owner's request, the current docs no longer name the Excel template's sheets, tables or columns: the Excel import part of `features.md`, `analysis/excel-v3.md`, ADR-0002, ADR-0005, ADR-0011 and some log entries now use general words. The older commits, also on `main` and in 0.1.0, still have them. The history is not rewritten.
- The app's own names (for example the `exchange_rates` table and the UI texts) did not change.

- The examples in the Excel import part of `features.md` (account and category names, and account types other than the keywords) are now invented. The type keywords stay, because they are the owner's rule from 2026-11-29 and not names from the template. Rule: a word that might come from the template or a real file is treated as private.

### BBB-062: the function that finds the tables and columns (local)

- The function and the template's names are only in the local, excluded folder. It finds the tables by name, checks the exact headers and stops with `excel_not_budget` or `excel_layout|<what>|<sheet>` when a list or a month table is missing or repeated, a needed header is missing or repeated, or a table has no header row. `<what>` exists only in builds with the local file.
- A sheet with the register tables is a month sheet, whatever its name. Its month comes from its name, and the year from the row dates, with a warning that names the year. A sum row at the end of a plan table is skipped, so it never becomes a category.
- Tracked changes are generic: `Budget.months_year`, a warning that names the year, and a "To check" line without the template's transfer type names.
- **Local checks** (with no values from the anonymised file): the empty template gives an empty budget. The anonymised file goes through the whole import with a fake rate download. Every non-blank register row is imported or listed exactly once, and the report has five sections. `cargo test` 638 passed, and the tested exe did not change. Without the local file, the importer is not compiled, and 534 tests pass.
- **Known limit:** when the local files are removed, Cargo does not notice it, so the next build stops with a clear error until any file in the importer's folder changes.

### BBB-062 part B: the import dialog

- The Excel import is in the Import view, below the bank import. Settings no longer has a disabled Excel button. `excel_import_available` is always there and returns whether the build has the local layout. Without it, the button stays disabled with "Do dorobienia" / "Coming soon", and the other Excel commands are not built.
- **Flow:** choose a file (nothing is locked while it is read), see the summary with the counts, the warnings about repeated months and the year, and the NBP note when a currency needs NBP. Then name the profile and import. Progress comes as an event. The new profile opens and the report dialog shows Copy, Save as file and Close. "Last import report" opens the stored report later.
- A guard stops a second file choice or import while one runs, and the dialog covers the profile actions during the import. Errors with a place show the sheet and row. A layout error also names what is missing or repeated, but only in builds with the local layout.
- **NBP:** a new download function tells a connection error or timeout apart from "no data". After a connection error, no more ranges are asked for, and the remaining dates use the file's rates. The bank import uses the old function and works as before. Only some network errors count as a connection error (I/O, timeout, unknown host, failed connection). That sorting was read in the library's code and not tested on a real network.
- **Checks:** with the local folder, `cargo test` 651 passed with no warnings, and `npm run check` 0 errors. The developer also checked without the folder: 534 tests, only the known warning about the unused `calamine`, and `npm run check` 0 errors. The app was not started, so the look and the sizes of the dialogs were not seen.

### Phase 9: end-of-phase end-to-end run

- **First build (9cdd963):** the whole suite, one spec per command, plus the local Excel spec. 24 specs passed on the first run. GEN-12 and GEN-15 were out of date after TST-053 (the backup list now refreshes after a failed restore) and were fixed in the test (51f678e, accepted by the tester). The Excel spec found that the summary dialog scrolled a little at both window sizes.
- **Fix and second build (ef64ac3):** a wider dialog with denser counts, CSS only. The local Excel spec (3/3) and smoke (3/3) pass on the new exe. The other results still count, because only that dialog changed.
- BBB-062 is In test. The Excel spec is local and outside git, and it uses invented workbooks only.

### Phase 9 complete, waiting for the owner's manual test

- The tester's BBB-062 retest passed with no new app bugs (the record is in `docs/testing/test-plan.md`). Phase 9 is "In test". BBB-060, BBB-061, BBB-062, BBB-088, BBB-102 and BBB-103 stay "In test" until the owner's manual test.
- The tester put the exe built from ef64ac3 into the owner's test app. Remarks from the manual test go to the tester first, to agree on the tickets.
- Still waiting for the owner: the squash merge into `main`, every push, the version 0.2.0 and the release. `feature/imports` itself is never pushed.

### Owner's manual test of the bank import (2026-12-02)

- With real files the bank import doesn't work for the owner; Pekao and Erste are blockers. The tester and the developer agreed on TST-054 to TST-061, BBB-104 (one review screen with an account numbers panel, the owner's proposal) and BBB-105 (smaller review changes).
- TST-055, TST-056, TST-058, TST-060 and TST-061 start now. The BBB-104 spec goes to the tester before the code; then BBB-105. TST-054 is covered by BBB-104.
- TST-057, TST-059, the opening date rule and the Excel question wait for the owner (Open questions in the backlog). No real bank file is opened without the owner's permission.

### Opening date rule and pause (2026-12-02)

- [owner, 2026-12-02]: option A. The opening date rule stays: rows and transfers before an account's opening date are still not imported. The BBB-104 panel line (TST-059) gets the count, the opening date, the date of the file's first row and a suggestion to set the opening date to the day before, through the account form (to be written into the spec when work resumes). "drop downy" is dropped for now.
- Committed: TST-055, TST-056, TST-061 (In test) and the BBB-104 spec. Uncommitted: TST-060 (account list in BankImportAccounts.svelte and one i18n key, unfinished and not reviewed). Next: finish TST-060, then TST-058, the BBB-104 code, the IMP-01 to IMP-03 update and BBB-105. TST-057 and TST-059: the developer started checking anonymised copies of the owner's files outside the repository.
- Work paused at the owner's request.

### Resume, bank file causes and the Excel import in git (2026-12-03)

- The owner allowed the developer to read anonymised copies of the bank files in the developer session. They stay outside the repository.
- TST-057: not a parser bug. The file is read the same way every time; numbers in a currency without an account had empty lists (TST-060), and links saved too early (TST-058) change the next run. Closed after the owner retries with those fixes.
- TST-059: confirmed. All rows of the linked number were before the account's opening date, and the review was empty without a reason. The review will give the reasons with their counts instead of "Brak nowych transakcji" (with BBB-104).
- [owner, 2026-12-03]: the Excel import goes into git after all: the template's names, the Excel tests with invented workbooks and its E2E spec; the GitHub build gets the import. The anonymised file, real files and anything derived from them never go in. This replaces the decision of 2026-12-02.
- Done the same day: the layout file, the function that finds the tables and the tests moved into `src-tauri/src/excel_import/` (`names.rs`, `reader.rs`, `tests/`), the Excel E2E spec into `e2e/`, the `excel_layout` and `excel_local_tests` cfgs, `excel_import_available` and the disabled button were removed. Tests that read the developer's copies of the template and the anonymised file were left out, and a few test words that could come from a real file were replaced with invented ones.

### Bank import batch accepted, ticket key fixed (2026-12-03)

- The tester's retest of the batch passed (exe f3287afb): BBB-106, BBB-105 and TST-054, TST-055, TST-056, TST-058, TST-059, TST-060 and TST-061 are done. TST-057 waits for the owner's retry. New: TST-062 and TST-063 (P3).
- The bank import review ticket was created as BBB-104, a key already used by the spending map (Done). It is renamed to BBB-106 in the backlog, the spec, the test plan and the E2E titles. Earlier commits and log entries keep the old key.

### Owner's import round 2026-12-03 built (2026-12-03)

- The owner's manual test on the aef77182 exe brought TST-061 (reopened: the Excel button looks the same as the bank button), TST-064, TST-065, TST-066, BBB-107 (review layout) and BBB-108 (Import view start screen). All are In test. TST-057 is Done after the owner's retest on the real Pekao file.
- The owner was away for this round. The tester decides within the spec and the owner's remarks and collects the open points for the owner.
- The E2E run for the round found a regression in BBB-108: after leaving the review and coming back, the remaining count stopped updating. The review was created during component setup, so its derived values ended with the component. It is now created in the click handler again. The "Reguły importu" link scrolls to the section after the rules load.
- Open points for the owner: the other dialogs still close on a press inside and a release outside (only the import dialogs were changed); the bank list order is Erste, Alior, Pekao.

### Revolut import and the Excel import in Settings (2026-12-04)

- Release 0.2.0 is on hold for two owner additions: BBB-111 (the old Excel import moves to Settings > Application; the Import page shows the last report only in a profile created by the Excel import, using the report already stored in that profile, no migration) and BBB-112 (Revolut).
- The owner allowed reading two Revolut exports for their layout only. They stay outside git (excluded locally); tests use invented files, and no value from them is written anywhere.
- Revolut needs migration 0012: 0011 limits the bank of import batches and rows to Erste, Alior and Pekao in a CHECK, which SQLite cannot change in place. 0012 rebuilds the two tables with Revolut added, with foreign keys off as for 0011 and a foreign key check before and after. Nothing else in the schema changes. Profiles get the usual backup before the upgrade.
- Decisions within the spec: the imported amount is Amount minus Fee (it matches the file's balance); only completed rows are imported; currency links reuse the number links as `REVOLUT:<currency>`; repeated rows are matched without the description, because the two languages translate it.

### Release 0.2.0 (2026-12-04)

- The owner accepted phase 9 after the manual tests and confirmed the release steps in the developer session: the release commit on feature/imports, one squashed phase commit and the release commit on main, then main and the tag v0.2.0 pushed. feature/imports is never pushed. The workflow's draft is not published until the owner tests the update from 0.1.0 on a clean Windows account.
- The user guide (docs/user-guide/) is not part of the release (owner, 2026-12-04).
- Phase 9 tickets are Done. The full E2E suite, cargo test and npm run check passed on the last build before the release.

### Release 0.2.1 (2026-12-04)

- 0.2.0 was tagged (v0.2.0, e657e4f) but never published; 0.2.1 is the first public release with phase 9 (owner, 2026-12-04). The v0.2.0 tag stays; its draft release is deleted in the GitHub UI.
- 0.2.1 adds TST-071: in the transaction list the description takes the row width, the account names sit under the amount, and cut-off texts show a tooltip only when they are truncated. The owner checked it in the test app.
- One version history entry for 0.2.1 holds all the 0.2.0 changes, because "What's new" shows only the entry of the current version.
- The owner confirmed the release steps in the developer session: the release commit on fix/0.2.1, main moved to it with --ff-only, main and the tag v0.2.1 pushed. fix/0.2.1 is never pushed. The draft is not published until the owner tests the update from 0.1.0 on a clean Windows account.

### Release 0.2.2 (2026-12-06)

- 0.2.2 holds BBB-113 (negative and zero amounts, migration 0013), BBB-114 (typed filter dates), BBB-116 (updates from inside the app) and the fixes TST-072, TST-073 and TST-074. BBB-115 moves to phase 6.
- The owner passed the manual test of 0.2.2 on 2026-12-06, after TST-074. She generated the updater key pair, keeps the private key and its password as GitHub secrets, and sent the public key (minisign ID 5C82EE59127ED893), committed in the config with the config test.
- The owner approved the release in the developer session: the release commit on fix/0.2.2, main moved to it with --ff-only, main and the tag v0.2.2 pushed. fix/0.2.2 is never pushed. Windows only. The draft is not published until the owner tests the update on a clean Windows account.
- Open for the owner: the installer may ask for the language during an update after a silent or MSI install; the v0.2.0 draft is deleted in the GitHub UI.

## 2026-12-06 (phase 6 analysis review)

- The tester approved docs/analysis/phase6-vehicles.md, with its 19 defaults and leasing out of the phase (BBB-050, phase 7).
- Cost per km takes km from the readings around the period, not "max - min reading in the period"; data-model.md is updated (tester decision, 2026-12-06, for the owner to confirm, Q9).
- Readings and litres come from transaction_lines, money from line_values: a fully refunded fill keeps its reading and its litres, but is not a fill for price per litre.
- New defaults: D20 the asset filters stay properties-only (Q12), D21 lines keep the vehicle and fuel fields with the module off, D22 the fuel fields share one row in Quick add.
- BBB-115 stays a proposal; nothing is built.

## 2026-12-06 (phase 6 owner answers)

- The owner answered through the tester: the mockups are accepted, with no hint text in "Mark as done"; the odometer and litres stay optional.
- Q1: vehicles get their own expense categories, as properties do (ADR-0026, migration 0015, BBB-117). The fuel flag stays on one vehicle category, and turning the module on no longer creates or marks a category.
- Q2-Q4, Q6, Q7, Q9-Q11 confirm the defaults: no dual fuel or electric, insurance repeats from its due date, 30 days or 1 000 km, no separate odometer entry, no vehicle value in net worth, cost per km over 12 months, vehicle income on its own line, one asset field with two groups.
- Q5: a reminder badge and a collapsible list on top of the Vehicles page (BBB-118). Corrected by the owner the same day: there is no "OK, widzę" button. Opening the module marks the alerts as seen and the badge disappears. The reminders stay in the list until done, and the badge comes back only for a new upcoming or newly overdue reminder.
- Q8: the bank import review lets the owner choose a vehicle by hand; rules never assign one (BBB-120).
- Q12: the Dashboard and Transactions filters offer vehicles (BBB-119).
- BBB-115: a date-range export started from the Dashboard, two sheets (Summary and Transactions), no tags; split into BBB-115 (the file) and BBB-121 (the dialog). Settings keeps only the CSV export.
- The new mockups (badge and card, filter, import review, export dialog and sheets) need the owner's approval before their UI is built. The backend and the UI of the parts already approved can start.
- Later the same day the owner approved all new mockups, with two changes. First, fewer texts: no hint or explanation lines in the UI unless really needed, which is now a standing rule; the import review loses "Reguły nie przypisują pojazdów." and the export dialog keeps only Od/Do and the buttons. Second, the export file is named `<profile name> <from> <to>.xlsx` (characters Windows forbids replaced), and the Summary sheet's title row has the profile name.

## 2026-12-12 (phase 6 owner feedback, round 1)

- Vehicle odometer (BBB-043, BBB-045): an optional odometer field in the vehicle dialog saves a dated reading in the new table `vehicle_readings` (migration 0016, which also adds `assets.created_at`); these readings count like line and reminder readings, and the vehicle page gets a mileage chart of the readings over time (coordinator decisions, accepted by the tester).
- Period years (BBB-045, BBB-047): the vehicle page and the comparison offer last year only when the vehicle (or, for the comparison, the earliest active vehicle) started in it or earlier; the start comes from Rust as `start_date` (coordinator decision, tester's NULL `created_at` case added).
- Excel export (BBB-115, BBB-121): the save dialog opens in the Downloads folder, falling back to the profile's export folder; the Settings CSV export is unchanged (owner feedback).
- Owner decision (BBB-045, BBB-047): the vehicle period is one dropdown with "Ostatnie 12 mies." and every year from the vehicle's first transaction to the selected year (the comparison uses the earliest active vehicle); purchase date, `created_at`, readings and done dates no longer set the start. This replaces the period-years rule above; migration 0016 stays as applied.

## 2026-12-12 (release 0.3.0)

- The owner passed the manual test of phase 6 (BBB-043..047, BBB-115, BBB-117..121, TST-075..077) and wants to release 0.3.0 and test the update from 0.2.2 inside the app.
- The owner approved all release actions in the developer session: version 0.3.0, feature/vehicles squash-merged into main with a separate release commit, main and the tag v0.3.0 pushed. feature/vehicles is never pushed. The owner publishes the draft herself after checking that it has latest.json and the .sig.

## 2026-12-12 (phase 7 owner answers)

- The owner answered part of the phase 7 questions through the tester. Details are in `docs/analysis/phase7-net-worth.md`, section 12.
- Leasing (BBB-050) is out of phase 7 and moves to Ideas. The leasing analysis and its findings (ended contracts disappear from past net worth, instalment days 29-31, a missing rate on a lease of 0) are kept in section 13 of the analysis.
- The net worth change breakdown (BBB-052) is dropped (answer 21) and moves to Ideas.
- TST-078 is fixed in 0.4.0, in phase 7, not as a hotfix.
- New phase 7 scope:
  - BBB-123: the Import page is removed. The bank import starts from Transactions, and the old Excel import moves to Settings.
  - BBB-124: the Budget becomes a module, off by default. It stays on in profiles that already have a plan (migration 0017).
  - BBB-125: the Dashboard is renamed "Podsumowanie", and net worth goes into it. There is no separate net worth page (BBB-051 updated).
- Answers:
  - 1: investments are a separate module.
  - 2: types are an editable list.
  - 3: buying more is allowed.
  - 4: a partial sale is allowed, selling everything closes the investment, and closed investments stay viewable with their history and gain.
  - 5: an investment can be in another currency than the paying account; the amount in the target currency is entered as for a transfer.
  - 6: interest and dividends stay ordinary income, but they also count in that product's gain and return.
  - 9, 10, 12, 16, 20 and 22: yes.
  - 18: a separate Loans page, provisionally.
- Still open: questions 7, 8, 11 and 17; the menu structure (where Loans and Bills go); the investment model.
- Investment model (pending the owner): alternative A is an asset only; alternative B is an asset paired with its own investment account through a new `assets.account_id`.
  - In B, buys and sales are transfers. Name, type, closing and history live on the asset. Values go into `asset_valuations`, and income links through `transaction_lines.asset_id`.
  - The tester recommends B and added two rules. Net worth counts each investment once, on the asset side, and skips the paired account. Rust refuses any disagreement between the two rows with an error code and never repairs it silently.
  - B needs an ADR amending ADR-0010 for financial investments.

## 2026-12-12 (phase 7 scope review)

The owner accepted all five proposals of the phase 7 scope review. The tester confirmed the two bookings in point 3. Details are in `docs/analysis/phase7-net-worth.md`, sections 1, 3 and 12.

1. **Menu with eight items:**
   - Podsumowanie: the old Panel, with the net worth card.
   - Transakcje, with "Importuj z pliku".
   - Budżet: a module, off by default, and on in profiles that already have a plan.
   - Konta i kursy, with a Loans section. There is no Loans page and no Loans module.
   - Nieruchomości, with a "Rachunki" tab. The bills badge moves there.
   - Pojazdy.
   - Inwestycje: a module.
   - Ustawienia, with the old Excel import and the import rules.

   The Import page is removed. Tickets: BBB-048, BBB-123, BBB-124 and BBB-125 are updated; new are BBB-126 (Bills as a tab) and BBB-127 (help and tour for the new menu).
2. **Investments use the pair model.** A `securities` asset is paired with its own hidden investment account (ADR-0027, Accepted; ADR-0010 amended for financial investments only). BBB-053 is merged into BBB-122.
3. **Two bookings without lines** (the ADR-0020 pattern). Neither counts in KPIs, the budget or the Excel export, and both are shown neutral.
   - **Point 11:** an optional "Zapłacono z konta" on the property purchase. It is an expense without lines linked by `assets.purchase_transaction_id`, locked like the sale and changed only through the property dialog (BBB-128, ADR-0020 amendment).
   - **Point 17:** a write-off is one entry "Spisanie: <loan name>" without lines on the loan account. It zeroes the balance and archives the loan. Deleting the entry undoes it and reopens the loan. No categories are created (BBB-049, ADR-0015 amendment).
   - The TST-078 fix covers sales, purchases and write-offs.
4. **Tags, Reports and Forecast** (BBB-056, BBB-057, BBB-058) are dropped and moved to Ideas. Goals (BBB-054, BBB-055) is a separate optional module in the next phase. Phase 8 is renamed "Goals".
5. **One shared period** on Podsumowanie for the KPI bar and the cards (BBB-125).

ADR-0014 is amended for the modules and the menu.

Still open: point 8. The mockups will propose "Przelew na" in the transaction edit dialog, to mark an imported expense as an investment purchase later.

## 2026-12-13 (phase 7 mockups accepted)

The owner reviewed the phase 7 mockups in two rounds and accepted them. Details are in `docs/analysis/phase7-net-worth.md`, sections 4, 6, 7 and 12.

1. **Point 8 accepted:** an imported expense can be turned into a transfer "Przelew na" an investment in the transaction edit dialog.
2. The net worth card keeps "+38 900 zł od początku roku" (the change since the start of the year).
3. **Inwestycje summary:** two numbers without labels over all active investments: the total value in the base currency, and the gain or loss % = the sum of the gains / the sum paid in, both in the base currency (the same gain as on the net worth card).
4. **Forgiveness instead of write-off** (BBB-049, ADR-0015 amendment of 2026-12-13):
   - "Umórz" in both directions, dialog "Umórz pożyczkę", entry "Umorzenie: <loan name>".
   - Partial forgiveness is allowed: an amount field, default the whole balance, > 0 and not more than it.
   - The entry stays neutral. Nothing is archived. A loan at 0 is settled, labelled "Umorzona <date>" or "Spłacona <date>" by the entry that brought it to 0. Deleting the entry restores the balance.
5. **Podsumowanie cards** (BBB-125):
   - The "średnio ... / mies." lines are removed. The big numbers stay the period sums.
   - A new card "Zainwestowano": investment buys minus sales in the period, in the base currency, without linked income; it can be negative.
   - Five cards fit in one row at 1280 and 960 px.
6. **Last answers; the mockups are final.** The Wydatki sub-line "W tym nakłady inwestycyjne" keeps its label. The Excel summary sheet gets a "Zainwestowano" row in "Podsumowanie okresu", the same figure as the card, with the Investments module on only (BBB-051).

## 2026-12-13 (phase 7 build questions)

- The default shared period is the current month (BBB-125).
- The Transakcje h1 becomes plain text. Its own period picker is removed; the top bar "Okres" select with the month or year arrows is the only period control (BBB-125).
- The Nieruchomości list loses its explanatory footer and the "Miesiąc: ..." subtitle (owner's fewer-texts rule, done in BBB-128).

## Version history draft for the next release (phase 9, used at the release)

PL:
- Nowy typ konta: "Karta kredytowa". Działa tak samo jak konto bieżące, a spłatę karty dodaje się jako zwykły przelew na nią.
- W formularzu konta można zapisać numer rachunku.
- Saldo otwarcia konta może być ujemne (oprócz pożyczek), a edycja konta nie usuwa już minusa.
- Kwoty wklejane z separatorami tysięcy są odczytywane dokładnie. Kwoty niejednoznacznej lub nieprawidłowej nie da się wkleić.
- Import z banku (Erste, Alior, Pekao): przed zapisem wybierasz dla każdej transakcji kategorię, przelew, zwrot albo pominięcie.
  - Transakcje, które są już w aplikacji, są ukryte. Pominięte i usunięte można pokazać i przywrócić.
  - Możliwe duplikaty są oznaczone na żółto. Wybierasz, czy to ta sama transakcja, czy nowa.
  - Obie strony przelewu między Twoimi kontami mogą połączyć się w jeden, także z różnych importów.
  - Kategorię, nieruchomość lub pominięcie można ustawić dla wielu zaznaczonych transakcji naraz, a kategorię też dla podobnych.
  - Transakcje z banku mają znaczek na liście, a ich oryginalne dane można zobaczyć w edycji. Dane zwrotu z importu są w jego szczegółach.
  - Ostatni import można cofnąć.
- Reguły importu same wybierają kategorię transakcji z banku, gdy jej dane zawierają podany tekst. Przed zapisem możesz ją zmienić.
  - Regułę utworzysz po wybraniu kategorii w imporcie albo w Ustawieniach, w części Finanse. Aplikacja może też zaproponować reguły z historii.
- Nieudane przywracanie kopii nie zmienia już danych profilu. Jeśli profilu nie da się potem otworzyć, aplikacja pokazuje wybór profili i ścieżkę kopii sprzed przywracania.

EN:
- New account type: "Credit card". It works just like a current account, and you add a card repayment as an ordinary transfer to it.
- You can save the account number in the account form.
- An account's opening balance can be negative (except for loans), and editing an account no longer removes the minus.
- Amounts pasted with thousands separators are read exactly. An unclear or invalid amount can't be pasted.
- Bank import (Erste, Alior, Pekao): before saving, you choose a category, transfer, refund or skip for each transaction.
  - Transactions that are already in the app are hidden. You can show skipped and deleted ones and restore them.
  - Possible duplicates are marked yellow. You choose whether each one is the same transaction or a new one.
  - Both sides of a transfer between your accounts can be joined into one, also from different imports.
  - You can set a category, a property or skip for many selected transactions at once, and a category also for similar ones.
  - Bank transactions have a mark on the list, and you can see their original data when you edit them. The data of an imported refund is in its details.
  - You can undo the latest import.
- Import rules choose a category when a bank transaction's data contains a given text. You can change it before saving.
  - You can create a rule after choosing a category in the import, or in Settings, under Finances. The app can also suggest rules from your history.
- A failed backup restore no longer changes the profile's data. If the profile can't be opened afterwards, the app shows the profile picker and the path of the copy from before the restore.

## 2026-12-19 (release 0.4.0)

- The owner passed the manual test of phase 7 (RC dca01f19: BBB-048, 049, 051, 070, 122..129, TST-078..084) and wants to release 0.4.0. The import line in Settings > Finances stays unchanged.
- The owner approved all release actions in the developer session: version 0.4.0, feature/net-worth squash-merged into main with a separate release commit, main and the tag v0.4.0 pushed. feature/net-worth is never pushed. The owner publishes the draft herself after checking that it has latest.json and the .sig.

## 2026-12-19 (release 0.4.1)

- The owner found TST-085 in 0.4.0 (Quick add description suggestions never close) and passed the manual test of RC 612f7760 from fix/0.4.1.
- The owner approved all release actions in the developer session: version 0.4.1, fix/0.4.1 squash-merged into main with a separate release commit, main and the tag v0.4.1 pushed. fix/0.4.1 is never pushed. The owner publishes the draft herself.

## 2026-12-20 (release 0.4.2)

- The owner passed the manual test of RC d12d6140 from fix/0.4.2 (BBB-130..135, TST-086, TST-087) and wants to release 0.4.2.
- The owner approved all release actions in the developer session: version 0.4.2, fix/0.4.2 squash-merged into main with a separate release commit, main and the tag v0.4.2 pushed. fix/0.4.2 is never pushed. The owner publishes the draft herself.

## 2026-12-21 (phases 12 and 13 planned)

- 0.4.2 is published. Old local branches (feature/imports, feature/net-worth, feature/vehicles, fix/0.2.1, fix/0.2.2, fix/0.4.1, fix/0.4.2) were deleted with the owner's approval; all were squash-merged into main.
- The owner asked for a "Trips" ("Podróże") module. Analysis in docs/analysis/phase8-trips.md, mockups in docs/design/phase8/ (local). All owner questions are answered there. Key decisions: option C (a cost paid from an account is a transaction line tagged with the trip; a cost outside the accounts lives only in the trip and never touches KPIs, net worth or Środki); trip categories folded under "Podróże" in Budżet and Podsumowanie; attaching a transaction changes its category to a trip category; per-cost split with "Po równo" or "Kwoty"; repayments recorded per person, partial allowed; a repayment received on an account works like a refund (Wydatki down, Przychody unchanged, trip total unchanged); the comparison marks only the lowest "Na osobę" and "Na osobę dziennie" among ended trips.
- Trips become phase 12 (v0.5.0), tickets BBB-136..144, built on the local branch feature/trips. TST-088 (refunds above what is left: the excess becomes "Inne" income) is fixed in phase 12.
- The owner asked for one profile shared by two people through Google Drive. Analysis in docs/analysis/sync-shared-profile.md with all answers: option 2 (Drive API from the app, drive.file scope), sync chosen per profile, offline editing, later sync wins with a -replaced-cloud backup and a notice, upload every minute. Phase 13 (v0.6.0), tickets BBB-145..159, built after phase 12. Agents never handle the Google client id or secret.
- Goals (phase 8) moves to v0.7.0.
- Trips Q21 (owner, 2026-12-21): when the user pays someone back from an account, it is an expense with trip_id and the trip category "Inne"; it counts in Wydatki under "Podróże" and stays out of the trip total.

## 2026-12-21 (tester: phase 12 batch 1)

- Batch 1 (BBB-136, BBB-139, BBB-138) retested on the debug build of 4be1b31 (sha256 ca8fab65...), new Polish profile, temporary spec (removed), screenshots at 1280x650 and 960x640.
- Passed: module switch shows and hides the menu item and the Finanse section; empty module, new trip dialog (433 px) and cost dialog (336 px) never scroll; outside costs 240 EUR at 4,30 plus 350,50 zł give Razem 1383 zł, Na osobę 346 zł, Na dzień 198 zł; the top bar is unchanged by outside costs; a trip without dates shows "–" per day; 6 trip categories, kept out of the general category counts. Error codes of the batch have PL and EN texts.
- No new bugs. The tickets stay In test until the owner's manual test at the end of phase 12.

## 2026-12-21 (tester: phase 12 batch 2)

- Batch 2 (BBB-137, BBB-142, BBB-143) retested on the debug build of 63e15fd (sha256 32d92d38...), new Polish profile with properties, vehicles, budget and trips on, temporary specs (removed), screenshots at 1280x650 and 960x640.
- Passed: Quick add "Przypisz do" lists Mieszkanie, Kombi and Lizbona; choosing the trip switches the chips to trip categories; the dialog ends at 515/529 px with no scroll. Wydatki 300 -> 720 after a 420 zł trip payment, 750 after a 30 zł cost "Z konta"; attaching a 200 zł dinner keeps Wydatki at 750, moves it from Jedzenie to Podróże in Budżet (Podróże 650, Jedzenie 100) and gives the trip Razem 650, Na osobę 325. The attach dialog preselects the same-name trip category and shows the note line; detach preselects the same-name general category; Transakcje shows "Kategoria · Lizbona". Deleting a trip asks with both counts, removes the outside cost and moves its payments to the same-name general category or "Inne".
- No new bugs. The tickets stay In test until the owner's manual test at the end of phase 12.
## 2026-12-21 (BBB-160 and BBB-161)

- The owner asked for a monthly cost chart per category on the vehicle page (BBB-160) and chose variant B of the mockups: one line per category in the BillTrend style, months without a cost at 0, legend and crosshair tooltip.
- The owner asked for collapsible capital outlays on the property page (BBB-161): the card is always collapsed on entry and its head shows the count and the period total.
- Both join phase 12 (0.5.0) as batch 4.

## 2026-12-21 (tester: phase 12 batch 3)

- Batch 3 (BBB-140, BBB-141, TST-088, BBB-144) retested on the debug build of 5951a93 (sha256 5773960a...), new Polish profile, temporary spec (removed), screenshots at 1280x650 and 960x640.
- Settlement with three people (Ja paid a 900 zł flight from an account, Kuba a 600 zł hotel outside the accounts, Ola a 300 zł dinner split between Ja and Ola only): Razem 1800, shares 650/650/500, balances +250/-350/+100, transfers Ola -> Ja 250 and Ola -> Kuba 100, all as worked out by hand.
- Repayment Ola -> Ja: the full 250 zł is prefilled; 150 zł "Na konto" lowers Wydatki 900 -> 750, leaves Przychody at 0 and the trip total at 1800. A further 200 zł (more than the 100 zł still owed to Ja) nets through: Ola 0, Ja -100, open transfer Ja -> Kuba 100; Wydatki 550.
- TST-088: a manual refund of 120 zł on a 100 zł purchase is accepted; Wydatki -100 zł, Przychody +20 zł. Done.
- Comparison of Lizbona, Mazury and the future Dolomity: lowest Na osobę (400 zł) and Na osobę dziennie (67 zł) marked on Mazury only; Dolomity shows "za 50 dni" and is never marked.
- No new bugs. TST-088 is Done; the features stay In test until the owner's manual test.

## 2026-12-21 (tester: phase 12 batch 4 and RC in the test app)

- Batch 4 (BBB-160, BBB-161) retested on the debug build after 4a01231, new Polish profile, temporary spec (removed), screenshots at 1280x650 and 960x640. The vehicle line chart "Koszty w miesiącach" shows Paliwo, Ubezpieczenie, Opony and Serwis with the same monthly values as the table (Razem 12 740 zł). "Nakłady inwestycyjne" is collapsed on entry with the head "14 nakładów · 25 900 zł" (worked out by hand), opens on click, and the bills follow right below it. No new bugs.
- The phase 12 RC (release build of 38434d3, sha256 4a6363ed...) is in the owner's test app. The previous test exe (d12d6140) is kept in %TEMP%\bbb-tester-old-exes, and the test data is copied to BBB-manual-test\data-before-0.5.0, because migrations 0020 and 0021 cannot be opened by 0.4.2.

## 2026-12-22 (tester: TST-089 and the final 0.5.0 RC)

- The owner's manual test of the phase 12 RC passed except TST-089 (the repayment switch said "Na konto" when the user pays). Fixed in 3b4084e: the label is derived from "Kto oddaje" ("Z konta" when it is Ja, "Na konto" otherwise) and follows changes in the dialog; the related error text is neutral. Accepted by code read (label only, no logic change; the owner waived a manual recheck). TST-089 Done.
- Final RC 79a67244 (release build of 3b4084e) was not copied into the test app because the test app was running; it keeps 4a6363ed. Phase 12 is accepted by the owner and ready for the 0.5.0 release steps.

## 2026-12-22 (release 0.5.0)

- The owner approved the 0.5.0 release: feature/trips squash-merged into main as one commit, then the release commit (version 0.5.0, version history dated 22.12.2026, docs/release/v0.5.0.md). The tag and the push follow after the tester checks the final build.

## 2026-12-22 (tester: 0.5.1 refinement)

- Code review of 0.5.0 (money logic, front end, data safety) found no P1. Verified findings are TST-092..099, fixed in 0.5.1 with TST-090/091. Left out on purpose: focus trap in dialogs, unused i18n keys, per-type backup retention, registry fsync, crate pins.
- Owner decision: a category archived during a month stays visible in the Budget table in months where it has spending or a plan (TST-100).
- Retest of the 0.5.1 batch (TST-090..100) on debug fec85042 (built from 119f786): code read of every fix and its new Rust test (cargo test 867/867 and the full E2E suite, 31 specs, run by the developer on this build). Temporary spec, since removed: with all five modules on, the "Dodaj" button keeps its 44 px at 1280x650 and 960x640, and only the module list scrolls; "Cele" is gone from Settings; "Kino" archived with 200 zł spent shows as "Kino (w archiwum)" with 200 zł in this month's Budget and is hidden in the previous month. All eleven tickets Done. New TST-101 (P3): a timing-sensitive restore test.

## 2026-12-25 (owner answers, 0.5.1)

- BBB-163: variant B (collapsed "Kategorie" card); with one month chosen the module tables show the 12 months ending in that month. The single property page keeps its 12-month totals for a single month (the month cost stays on its card).
- New for 0.5.1: BBB-164 (monthly averages in every month table) and BBB-165 (Rachunki tab available with operating expenses, without expected bills).
- BBB-165 after the mockup: variant A, the developer defaults 1-7 accepted, and the table gets per-row "Razem" and "Średnio" columns (BBB-164 rule).
- Retest of the second 0.5.1 batch (TST-102, TST-103, BBB-162..165) on debug 5c2f9a9f (built from ed41188): code read, the developer E2E round (15 related specs plus new MCAT-01 and BOARD-21) and a temporary spec on a new profile (removed): a rental flat with 1500 zl rent every month and 200 zl gas every second month of the year; with "Rok" chosen the Properties row shows 18 000 / 1200 / +16 800 and the Kategorie head the same totals; the Rachunki tab works without expected bills (Razem 600, Srednio 100 over 6 months); the Summary heat map has the Nieruchomosci row 1200 with Razem and Srednio 100; no page overflow at 960x640. TST-102 and TST-103 Done; BBB-162..165 wait for the owner test and three owner questions (past-year divisor, old average cards, bill-period vs payment-month totals).

## 2026-12-26 - tester: owner answers on 0.5.1 averages and bill totals

- BBB-165: cells, "Razem" and "Średnio" on the Rachunki tab count a bill in its bill period (an October bill paid on 3 November counts in October).
- BBB-164: the property "Średnio za miesiąc" and vehicle "Średnio miesięcznie" cards follow the same rule as the "Średnio" column; the vehicle counts only months between purchase and sale.
- BBB-164: a past year shows all 12 months and divides by 12, even if data ends earlier (DSH-05 to be updated).
- Follow-up retest (cd4189f, 53cdd93, e62405d): code read of the bill-period totals, the whole past periods and the aligned average cards; developer checks cargo test 874/874, npm check 0/0, test:unit 9/9 and 8 related E2E specs. RC a0db58b0 (release build from e62405d, version still 0.5.0) installed in the test app; the previous exe 0a6fb94d is kept. Open for the owner: a vehicle without a sale date counts its archive month as the sale month.
- Owner 2026-12-26: for the vehicle average, the archive month counts as the sale month (accepted as built).

## 2026-12-29 - tester: client reports, owner decisions for 0.5.1

- The owner's macOS workflow (origin/main 3643796) merged into fix/0.5.1 as 8798c9e at her request.
- New: TST-104 (a manual rate of an NBP currency disappears from the Konta rates list), TST-105 (one investment account cannot be paired), BBB-166 (net worth and investments use the rates of their time), BBB-167 (Properties year view with months, YTD and expandable costs).
- Owner: TST-104, BBB-166 and BBB-167 go into 0.5.1. BBB-166: missing past rates come from the rates stored on transactions of that time; nothing is fetched. BBB-167: mockup first, the owner decides the layout. TST-105 is on hold until the owner checks the client's data herself (account already paired with a sold or closed investment, archived, or another type); likely a later version.
- BBB-167 after the mockup: variant A plus a "Średnio" column at the right (also on the expanded rows); the developer defaults accepted (month view only for a year or the last 12 months, no "Wartość" column, capex out of Koszty and Wynik, "Od pocz. roku" / "Razem" labels, "–" after a sale, no links to transactions).
- BBB-167 build questions (owner 2026-12-29): add a narrow edit icon at the right of each property row in the year view, so editing does not depend on the period; a property sold in the period stays both in its month table and in "Sprzedane i przekazane".
- BBB-166 follow-up (owner 2026-12-29): new bookings in a past date without a stored rate get the rate of their time (the same lookup as valuations) on every booking path; the bank import keeps asking NBP first in PLN profiles and falls back to the earlier transaction rate only when NBP fails or is off; an edit with a changed date excludes its own rate.
- RC f58c4024 (release build from 8d7f732, version still 0.5.0; adds TST-104, BBB-166 with the perf and booking-rate follow-ups, BBB-167 with the edit icon): code read by the tester, developer checks cargo test 885/885 and the related E2E specs; installed in the test app, the previous exe a0db58b0 kept.
- Owner 2026-12-29: a UBS bank import format joins 0.5.1; the analyst session is analysing the file structure. The owner's test of RC f58c4024 waits for it.

## 2026-12-29 (analyst: UBS import, BBB-168 to BBB-172)

- Decided by the owner: UBS accounts and cards join 0.5.1; as much as possible is automatic; bank categories are linked to app categories once and saved with the bank row; the app learns from earlier decisions, for all banks, also in 0.5.1.
- Decided by the owner: the first import to an account without transactions sets its opening balance from the UBS file (BBB-172). Proposed by the analyst: the opening date from the file, and a check of the balances that only shows a difference.
- Decided by the owner: no more sample files will come. The import is built from the sample and from public sources, listed in docs/analysis/ubs-import.md with everything that is only assumed. The sample stays outside the repository, and tests use invented files.
- Proposed by the analyst (marked [A] in ADR-0028): collective orders as separate payments, one earlier decision is enough to learn from, a rule wins over history and history over the bank category, paying off a card suggested by amount and date.
- Possible later: the UBS overview export with categories, chosen as a second file next to the main one.
- UBS mockup and [A] points (owner 2026-12-29, "ok wszystko może tak zostać", read as the tester's recommendations): variant B (one card with a "Rachunki w plikach | Kategorie z banku" switch and a count on the tab); the new texts from the mockup accepted, with the skipped-rows line shortened to "Pominięte: 1 (oczekujące lub cofnięte)"; ADR-0028 [A] points on collective orders, learning from the last 3 transactions and the opening date shown and editable before saving confirmed.
- Correction (tester): ADR-0028 point 8 says the opening date is shown and can be turned off, not edited; the tester described it to the owner as editable by mistake. Built per the spec (no date input) unless the owner asks for an editable date.
- Owner 2026-12-29: the UBS opening date stays as in the spec (shown, can be turned off, not editable). The card payoff gap (payoff saved earlier as an expense, card credit imported later as income) is fixed in 0.5.1: the review suggests turning the saved expense into the transfer to the card account (BBB-170).
- Owner 2026-12-29: trips list gets a cost per person per day column ("osobodzień"), BBB-173, for 0.5.1; same calculation and label as in the trip comparison.
- RC 9bd77802 (release build from 75c0c11, version still 0.5.0; adds BBB-168..172 UBS import with the review fixes and the payoff conversion, BBB-173): developer checks cargo test 942 (timing test alone 3.40 s), npm check 0/0, E2E ubs-import 3, bank-import 4, trips 5, smoke 3, refunds 1; tester code read of the payoff conversion, an independent review of the UBS backends (all findings fixed) and the UBS screenshots at 1280x650 and 960x640; installed in the test app, the previous exe f58c4024 kept.

## 2026-12-30 - tester: owner remarks before the 0.5.1 test

- New for 0.5.1: BBB-174 (summary columns Razem/Od pocz. roku/Średnio stand out in every month table), BBB-175 (property valuation from the property page, like investments), BBB-176 (one consistent way to create a category in the expense forms, based on the trips pattern), BBB-177 (simpler bank import review; design review with mockups first, the owner picks). BBB-169: "Utwórz kategorię …" at the top of the bank-category dropdown; an exactly matching category is linked automatically (already built).
- BBB-176 after the mockup (owner 2026-12-30): accepted as proposed - a "+" chip after the top categories opens "Nowa kategoria" + "Dodaj" inline (the trips pattern), the new category is selected and the dialog keeps its data; a small "+" next to each split line's category select; "Edytuj kategorie" stays for renaming and archiving; an inline category is always operating (capital class, fuel and property group stay in Settings).
- BBB-177 (owner 2026-12-30): variant A of the import review redesign, for every bank, in 0.5.1; bank categories stay in a separate tab with a calm one-per-line list instead of inline chips (UBS may bring ~100 categories). The tester reads the four non-layout changes of variant A (category first, no rule prompt without similar rows, no "only this account" option, the new texts) as accepted with A.
- Owner 2026-12-30 confirmed the four non-layout changes of BBB-177 variant A (category first, no rule prompt without similar rows, no "only this account" option, the new texts).
- Owner 2026-12-30: everything in RC 9bd77802 not named in her remarks passed her manual test; BBB-162..167 and BBB-173 Done; BBB-168..172 stay In test until the BBB-177 redesign is retested.
- RC 21200ef0 (release build from 3ae9eed = code 15f8e4d, version still 0.5.0; adds BBB-174..177, the BBB-169 dropdown order and the BBB-167 year view fit): tester review of the BBB-174/176/177 screenshots at 1280x650 and 960x640 (light and dark), developer E2E bank-import 4, ubs-import 3, transactions 12, property-detail 6, vehicles 7, module-categories 2, investments 6, smoke 3, refunds 1; installed in the test app, the previous exe 9bd77802 kept.
- Owner test of RC 21200ef0 (2026-12-30): (1) BBB-174 styling: in the Properties year view the summary columns take too much room while December is squeezed against them, and the two tables (rental, own use) have different column widths; in the heat maps the tinted "Razem" row label has a flat left edge while the cells are rounded. (2) BBB-176 follow-up: drop "Edytuj kategorie" from the transaction dialog and Quick add; new BBB-178: split into lines in the trip cost dialog. Standing rule: keep all screens and dialogs consistent.
- Owner 2026-12-30: BBB-178 mockup approved as shown (split in the trip cost dialog, shares on the whole cost, the "Kwoty" spread in Rust, trip_cost_lines in the unreleased 0023). Dialog survey: new BBB-179 for 0.5.1 - fast entry dialogs keep no "Anuluj" and show "(Enter)", all other dialogs add "(Enter)" to "Zapisz"; titles "Nowa/Nowy X" and "X · {name}"; delete inside dialogs stays as is.
- Owner 2026-12-30: no new test-app RC after the current round (BBB-174 table fixes, BBB-176 link removal, BBB-178, BBB-179); the automated tests and the tester review are enough for these small changes. The release itself still needs her approval in the developer session.
- TST-106 and TST-107 accepted by code read (2eaaf90, 1e4bdbd; property-disposal 7/7 and trips 6/6 after the spec update). Code for 0.5.1 complete at e97b1e6.

## 2026-12-30 (release 0.5.1)

- The owner approved the 0.5.1 release in the developer session: local main reset to origin/main (3643796; the unpushed 75d4460 is contained in fix/0.5.1), fix/0.5.1 squash-merged into main as one commit (tree identical to fix/0.5.1), then the release commit (version 0.5.1, version history dated 30.12.2026, docs/release/v0.5.1.md). The tag and the push follow after the tester checks the final build's sha and the commits.

## 2026-12-30 (after release 0.5.1)

- The owner reports 0.5.1 as released. BBB-168..179 are Done.
- First remark for 0.5.2, from the client via the owner: the month view of the Properties list should look like the year view, without the valuation, and the table should show capital outlays (BBB-180). The tester proposed a layout; the owner has not decided yet.
- Owner: a new phase after the Google Drive sync, a mobile app that can also sync (phase 14, BBB-181 analysis first). Planned as 0.7.0, so Goals (phase 8) moves to 0.8.0.
- TST-105: a plain-language list of the possible causes was written for the client (kept outside the repository). Read in code: a paired account is hidden on the accounts page, so an unarchived account shown there under "Inwestycje" should be on the list.
- BBB-180: the owner asked to go on; a mockup is made with the tester's proposed defaults (whole year with the chosen month highlighted, outlays column after "Średnio" and an own row when expanded, no valuation on the list). The owner decides from the mockup.

- Owner accepted the BBB-180 mockup (2026-12-30): (1) a single month shows the 12 months ending with it, a whole year January to December; (2) the "+" on positive amounts stays, she prefers sideways scrolling; (3) the free width on a wide window is shared by the month columns; (4) the rest as shown, with two tester changes: no average on the outlays row, and the valuation history of a sold property opens from its page. Work on BBB-180 starts now.
- Owner: new for 0.5.2, BBB-182: the old Excel import leaves Settings and a temporary import of the 2025 Excel file replaces it. Recorded as scope only; the build waits for the file layout and the details.
- BBB-182 has a new scope (owner decision, relayed by the analyst session 2026-12-30): only the old Excel import is removed in 0.5.2; no 2025 import is built in the app. The 2025 data is prepared outside the app and the repository. The idea "Retire the old Excel importer" became this ticket.

## 2026-12-31 (BBB-180 built)

- BBB-180 is built on fix/0.5.2 and In test. Developer decisions: a month with only outlays is shown but does not change the average; when fewer than twelve months are shown (a whole year at its start), a month column keeps the width it has with twelve; at 1280 four-digit amounts fit without scrolling, five-digit ones scroll; the tables are sorted like the rest of the app (Polish letters).
- Open: a transaction dated after the disposal month still counts in its month of the table (as in the year view since BBB-167), while the summary cards of a later single month leave the property out.
- docs/development.md now describes the macOS build that starts when a release is published.

## 2026-12-31

- The 2025 data import, prepared outside the app, is on hold (owner, relayed by the analyst session). BBB-182 does not change: the old Excel import is removed in 0.5.2.
- BBB-182 is built and In test: the old Excel import, its 116 Rust tests, its E2E spec, the calamine dependency (9 packages) and the `#suggest-rules` address that only its report used are removed. The report stored in a profile stays in the file but can no longer be opened in the app.
- Review of BBB-180: the frame of the chosen month no longer has horizontal lines inside expanded rows, and with a single month chosen a scrolling table opens at its right end (month, "Razem", "Średnio" and "Nakłady" visible together); the year view opens at the start.

## 2026-12-31 (release 0.5.2)

- The owner tested the build of b0aa873 and approved the 0.5.2 release in the developer session. BBB-180 and BBB-182 are Done. fix/0.5.2 is squash-merged into main as one commit, then the release commit (version 0.5.2, version history dated 31.12.2026, docs/release/v0.5.2.md). There is no new migration.
