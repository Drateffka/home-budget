# ADR-0018: Implementation architecture

- **Date:** 2026-11-27
- **Status:** Accepted

## Context

ADR-0001 chose Tauri 2 + Svelte + SQLite. Milestone 1 needed concrete choices for the database access, where the calculations live, state, i18n and error handling. The owner is strong in SQL and data, less so in Rust and TypeScript, and the project should stay small and simple.

## Decision

- **Rust is a thin layer; SQL does the calculations.**
  - Business logic lives in readable SQL: the views `account_movements` and `line_values`, plus queries in `src-tauri/src/commands.rs`.
  - Rust validates input, opens transactions and maps rows to JSON.
- **Database access: `rusqlite` with bundled SQLite**, instead of `tauri-plugin-sql`.
  - One connection behind a `Mutex`, managed as Tauri state.
  - Migrations are plain `.sql` files embedded with `include_str!` and applied in order, tracked by `PRAGMA user_version`. An applied migration is never edited; changes go into a new file.
  - No ORM.
  - The database file is `budget.db` in the OS app data folder.
- **No front-end state library.** Shared state uses Svelte 5 runes in `src/lib/app.svelte.ts`: selected month, settings, a refresh counter and the quick-add dialog.
- **Own minimal i18n** instead of a library: two flat JSON files (`src/lib/i18n/pl.json`, `en.json`) and a `t(key, params)` helper (ADR-0012).
- **Errors:** Rust returns short error codes (e.g. `missing_rate`, `category_in_use`); the UI translates them via `error.*` keys.
- **Money:**
  - amounts are integer minor units end to end (DB, Rust `i64`, TypeScript `number`) and are formatted only in the UI;
  - `rate_to_base` is captured when a transaction is saved (ADR-0003), so later rate changes do not alter history.
- **Tests:** Rust unit tests at the bottom of `commands.rs` run against an in-memory database (`cargo test`). The front end is type-checked with `npm run check`.

## Consequences

- The owner can read and verify most of the logic as SQL.
- Fewer dependencies and less configuration. The trade-off is a little hand-written code (migrations runner, i18n helper).
- A single connection is enough for a single-user desktop app. Long operations (imports) must run in one transaction to keep the UI responsive.

## Alternatives considered

- `tauri-plugin-sql` with SQL in TypeScript: rejected; it would split validation between layers and expose raw SQL to the UI.
- An ORM such as Diesel or SeaORM: rejected as too heavy for this size.
- Libraries such as svelte-i18n or a store library: rejected; the built-in features are enough.
