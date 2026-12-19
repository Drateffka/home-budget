# ADR-0010: Net worth and the equity panel

- **Date:** 2026-11-27
- **Status:** Accepted (2026-11-27)

## Context

Excel showed only the sum of account balances. A large part of wealth was not visible: houses, flats, vehicles, gold. Loans that reduce wealth were not visible either. The client also needs to see the value of her properties.

## Decision

- **Net worth** = account balances (in base currency at the current rate) + latest asset valuations (ADR-0008) - liabilities.
- **Liabilities** are accounts of type `liability` (mortgage, car leasing). Their balance is negative, and loan instalments are split into principal (transfer) and interest (expense) (ADR-0007).
- **Investment accounts** (brokerage, IKE) get periodic market-value updates, entered as valuations. Unrealised gains are shown separately from contributions.
- **Monthly decomposition of the net-worth change:**
  monthly result - capital expenses + valuation changes (assets, currency, market) = net-worth change.
  - A capital expense flagged "increases asset value" moves from the capital-expense term to the valuation term.

## Consequences

- New Assets (equity) panel: assets by kind, latest value, change over time, share of net worth.
- The Dashboard explains why net worth changed differently from the monthly result.
- Asset valuations are manual (no external price feeds), apart from optional NBP currency rates.

## Amendments (2026-11-27)

- Liabilities in v1 are limited to `borrowed` personal loans and leasing contracts ([ADR-0015](ADR-0015-loans-and-leasing.md)). Bank credits and mortgages are out of scope, so loan instalments do not need to be split into principal and interest.
- `lent` personal loans are receivables and count towards net worth with a plus sign.

## Amendments (2026-12-12)

- **Financial investments** (bonds, shares, ETFs, funds) are an asset paired with its own investment account: [ADR-0027](ADR-0027-investments-asset-account-pair.md).
  - The market-value updates for investment accounts described above are replaced by valuations on the paired asset.
  - Net worth counts each investment once, on the asset side.
  - "Model each asset as an account" stays rejected for every other asset.
- There is no separate equity panel. Net worth and its structure are a card on "Podsumowanie" (the renamed Dashboard, BBB-051, BBB-125).
- The monthly decomposition of the net worth change is dropped for now (BBB-052, moved to Ideas).

## Alternatives

- Track only cash accounts (Excel behaviour): misses most of the client's wealth. Rejected.
- Model each asset as an account: mixes cash with non-cash value and makes per-asset P&L awkward. Rejected.
