# ADR-0002: One transactions table instead of monthly sheets

- **Date:** 2026-11-27
- **Status:** Accepted

## Context

In Excel each month is a copy of a month template sheet. The opening balance comes from the previous sheet's closing balance via `INDIRECT` and the sheet name. This is fragile:

- a typo in a sheet name breaks the balance,
- only one year is supported,
- there are row and category limits,
- month names depend on Excel's language settings.

## Decision

- All income, expenses and transfers live in one dated `transactions` table.
- **A month is a date filter**, not a separate entity. A period can be any month, year or date range.
- **Opening and closing balances are computed**, not stored:
  - opening balance of an account on day D = initial balance + sum of movements before D,
  - closing balance = opening balance + movements in the period.
- Budget plans live in a separate `budgets` table keyed by (month, target).

## Consequences

- Following years work automatically, with no limits on rows or categories.
- Fixing an old transaction automatically recalculates every later balance.
- Aggregates (month x category, net worth over time) are SQL queries. With many transactions, indexes on `date` and `account_id` are worthwhile.

## Alternatives

- Store a balance snapshot per account per month: faster reads, but every edit of an old transaction would require cascading updates. Rejected; snapshots can be added later as a cache if needed.
