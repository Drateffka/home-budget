# ADR-0006: Transaction kinds and expense classes

- **Date:** 2026-11-27
- **Status:** Accepted (2026-11-27)

## Context

The Excel template had four transfer types: regular, saving, investment and currency exchange. "Saving" and "Investment" mixed two things: where money sits and why it was moved. This caused problems:

- withdrawing holiday money from a savings account looked like negative saving;
- moving money between own accounts could inflate statistics without any real change in wealth;
- some outlays are neither consumption nor a transfer of wealth, e.g. the client buying a TV for a rented flat. It is not a regular expense, but its value cannot be moved into an asset either.

## Decision

- Three transaction kinds: `income`, `expense`, `transfer`.
- **One transfer kind only**: money moved between own accounts, neutral for net worth. A currency exchange is a transfer between accounts with different currencies. It stores both amounts, and the implied rate is their ratio.
- The transfer types Saving and Investment are removed. Intent is tracked with goals (ADR-0009). Investment accounts are an account type (ADR-0010).
- Expense categories have a **class**:
  - `operating`: consumption (bills, food, fuel);
  - `capital`: outlays for an asset that are not consumption (a TV or furniture for a rented flat, renovation, new tyres).
- A capital expense line can carry the flag **"increases asset value"**. When set, the amount is added to the valuation of the linked asset (ADR-0008).

## Consequences

- Reports separate the monthly result (income - operating expenses) from capital outlays (ADR-0009).
- A simpler quick-add dialog: the transfer type selector disappears.
- The Excel importer maps Saving/Investment transfers to plain transfers, optionally linked to a goal.

## Alternatives

- Keep Saving/Investment as transfer types: keeps the Excel semantics, but the statistics can be distorted. Rejected.
- A separate transaction kind `capex`: duplicates most of `expense`. A category class is simpler.

## Amendments (2026-11-27)

- The expense class is set once on the category (e.g. a category "Rental equipment" marked `capital`) and is never chosen per transaction. The default class is `operating` ([ADR-0014](ADR-0014-simple-by-default.md)).
- Bills of a home you live in (an asset with role `own_use`) are always operating costs, never capital.
