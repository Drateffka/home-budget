# ADR-0007: Transaction splits

- **Date:** 2026-11-27
- **Status:** Accepted (2026-11-27)

## Context

One payment often covers several things:

- one insurance policy for two cars;
- one shop receipt with food and household items;
- a loan instalment that is partly principal (reduces a liability) and partly interest (an expense).

With one category per transaction, such payments are either recorded inaccurately or must be entered several times.

## Decision

- A transaction is a header (date, description, account, total amount, rate) with **1..n lines**.
- Each line has an amount, a category and an optional tracked asset (ADR-0008).
- A line can also be a transfer to another account. This is how the principal part of a loan instalment moves to the liability account.
- The sum of the lines equals the transaction amount.
- The typical transaction has one line, and the UI shows splitting only on demand ("Split").

## Consequences

- Reports aggregate over lines, not over transactions.
- The data model gets a `transaction_lines` table. Simple transactions cost one extra row.
- The import and quick-add flows create one line by default.

## Alternatives

- Separate transactions with a shared group id: harder to keep consistent with the bank statement. Rejected.

## Amendments (2026-11-27)

- Splitting is hidden behind a "Split" link in the quick-add dialog. Most transactions have exactly one line, and the user never sees the line concept unless she splits ([ADR-0014](ADR-0014-simple-by-default.md)).
