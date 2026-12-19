# ADR-0027: Investments as an asset paired with an account

- **Date:** 2026-12-12
- **Status:** Accepted (owner decision 2026-12-12, recommended by the tester)
- **Backlog:** BBB-122 (with the old BBB-053), BBB-070
- **Amends:** [ADR-0010](ADR-0010-net-worth.md), for financial investments only

## Context

The owner wants investment products (bonds, shares, ETFs) handled like properties:
- buying takes money from an account and sets the first value;
- the value is updated now and then, with a gain or loss;
- closing ends with the money going back to an account.

Owner answers of 2026-12-12:
- buys can come from an account in another currency, and the user enters the amount in the target currency, as for a transfer;
- interest and dividends are ordinary income, but they also count in that product's gain and return;
- closed investments stay viewable, with their history and gain.

Until now an investment was only an account of type `investment`: a cash balance, with no value, gain or closing. `account_valuations` existed, but nothing used it.

ADR-0010 rejected modelling assets as accounts, because it mixes cash with non-cash value. Two single-sided models were considered:
- **Asset only.** Buys and sales would be transactions without lines, as the property sale is (ADR-0020). This needs a new link column on `transactions` and a new use of `amount_to` for another currency. Purchases already in the bank file could not use the import's "Przelew na".
- **Account only.** A transfer and `account_valuations` would be enough, but income cannot be linked: `transaction_lines.asset_id` is a foreign key to `assets`. There would also be no history or closing on an asset.

## Decision

- **The pair.** Each investment is two rows: an asset of kind `securities`, and its own account of type `investment`. A new nullable column `assets.account_id` joins them, with a unique partial index, so one account belongs to at most one asset. Create, rename and close change both rows in one Rust transaction. The user sees one "investment".
- **What lives on the account: the money flows.**
  - Buys and sales are ordinary transfers. Another currency uses `amount_to`, as in any transfer.
  - The bank import's "Przelew na" can target the paired account.
- **What lives on the asset:**
  - name;
  - type, from an editable list `investment_types` through `assets.investment_type_id`;
  - closing (`archived_at`, as for properties);
  - the history.
- **Value updates** go into `asset_valuations` (source `manual`), so the value chart of BBB-070 works unchanged. `account_valuations` stays unused.
- **Income:** interest and dividend lines link through `transaction_lines.asset_id`. The asset field and the asset filter offer investments on income lines when the Investments module is on. Investments on expense lines are refused.
- **Value on day d** = the latest valuation on or before d, plus the transfers in after it, minus the transfers out after it.
  - A valuation includes the transfers of its own date.
  - Without a valuation, the value is the account balance.
  - The value is never below 0.
- **Closing:** the closing sale is a transfer out. From the asset's archive date, the investment counts 0 and its account is left out of net worth.
- **Gain** = value + withdrawn - paid in + linked income. Return = gain / paid in.
- **Net worth counts each investment exactly once:** the value counts on the asset side, and `net_worth` skips the paired account in its accounts loop.
- **Account lists** hide paired accounts, except as transfer targets and in the import's "Przelew na". The Accounts page does not list them.
- **Consistency.** When the two rows disagree, Rust refuses the change with an error code and never repairs anything silently:
  - `investment_archive_mismatch`;
  - `investment_currency_mismatch`;
  - `investment_account_taken`;
  - `investment_account_invalid`;
  - `investment_account_missing`.
- **Investments is a module** in Settings, off by default (ADR-0014).

## Consequences

- The amendment to ADR-0010 applies only to financial investments. Properties and vehicles stay plain assets.
- Investment accounts that are not paired stay cash accounts, as before. The old BBB-053 (values for a whole brokerage account) is covered by one investment for the portfolio.
- After a sale above the paid-in amount, the paired account has a negative balance. It is never counted, so net worth stays right. A Rust test covers a buy, a value update, a later buy and a full sale.
- Transfers to a closed investment are refused (`investment_closed`).
- The analysis with formulas, commands and tests is in `docs/analysis/phase7-net-worth.md`.

## Alternatives

- Asset only (ADR-0020 pattern): rejected for the reasons in Context.
- Account only with `account_valuations`: rejected for the reasons in Context.
- A full trade ledger with units and prices: more than a household app needs. Rejected.
