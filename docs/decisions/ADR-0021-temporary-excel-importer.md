# ADR-0021: Temporary importer for the old Excel files

- **Date:** 2026-11-29
- **Status:** Accepted (2026-11-29); retired in 0.5.2 (BBB-182, owner 2026-12-30): the importer is removed

## Context

Two people (the owner and the client) keep their budgets in Excel files made from the template (v3 and later versions). They need to move them into the app once. Nobody else will use the importer. Such files can have irregular data (amounts as formulas, inconsistent rates, rows dated outside their month).

## Decision

- BBB-062 is a **temporary** feature. It is retired in one of the next versions, after both migrations.
- It is **general for the template layout**, not for particular names: it finds the data by table names and headers and copies it as it is. It does not try to fix irregular bookings; the user fixes them by hand.
- It **always creates a new profile**; it never writes into an existing one. A failed import removes that profile.
- At the end it shows a **plain-text report** (copy, save as `.txt`) of what was not imported, warnings and a balance check against the file. No report module or screen beyond that.
- Rates: **NBP rate of the transaction date**, the file's rate only as a fallback (ADR-0003).
- Everything is imported: no account or category is archived or skipped.
- The code is **isolated** (one Rust module, one dialog component, its i18n keys, the spreadsheet-reading dependency) so it can be deleted in one commit. No other feature depends on it; the "rules from history" proposal (BBB-061) works on the profile's transactions and does not depend on the importer.
- No real file goes into the repository; tests use small synthetic workbooks in the same layout.

## Consequences

- Little code to maintain and nothing to migrate when it is removed (the stored report is a single setting).
- Imports need a manual review afterwards; the report says where to look.

## Alternatives

- A permanent, configurable spreadsheet importer: not needed for two one-off migrations. Rejected.
- Converting irregular bookings automatically: error-prone. Rejected (owner, 2026-11-29).
