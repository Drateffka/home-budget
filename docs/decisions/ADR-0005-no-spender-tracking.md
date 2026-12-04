# ADR-0005: No spender tracking

- **Date:** 2026-11-27
- **Status:** Accepted

## Context

Template v3 had a person column on expenses (only in the month template sheet, and its list was empty). The owner confirmed the idea did not work out and was removed in later fixes to the Excel file.

## Decision

The data model has no people and no "person" field on transactions.

## Consequences

- Simpler transaction form.
- If splitting expenses by person is ever needed, tags can do it (e.g. `#Ania`) without a schema change.
- The Excel importer skips the person column if present.

## Alternatives

- A `people` table with a person per transaction. Rejected as unused.
