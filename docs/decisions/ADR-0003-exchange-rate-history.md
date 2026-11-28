# ADR-0003: Exchange-rate history and the rate stored on each transaction

- **Date:** 2026-11-27
- **Status:** Accepted

## Context

Excel keeps one current rate per currency and multiplies every base-currency value by it. After updating the EUR rate, historical income and expenses from past months change (bug 1 in the [analysis](../analysis/excel-v3.md)).

## Decision

- The `exchange_rates` table stores dated rates (history).
- Each transaction stores `rate_to_base`, the rate to the base currency on the transaction date. Base value = `amount x rate_to_base`, and it does not change when rates are updated.
- **Balance valuation** (net worth, closing balance in base currency) uses the rate valid on the valuation date: the latest rate dated on or before that day.
- A currency exchange stores both amounts (`amount`, `amount_to`); the rate is their ratio.
- **Optional download of rates from the NBP API** (table A, no key), off by default. Rates can always be entered manually.

## Consequences

- Historical reports are stable.
- Net-worth valuation shows the currency effect, which can be displayed separately.
- If a rate for a given day is missing, the latest earlier one is used. If there is none, the app asks for it.

## Amendments (2026-11-28)

- **Editing a transaction (TST-005):** an update keeps the stored `rate_to_base` unless the date or the account (`account_id`, and therefore its currency) changed. Changing only the description, category, amount, lines or transfer target keeps the original rate. When the date or the account changes, the rate is captured again for the new date and currency, as when creating a transaction; if no rate exists, the save fails with `missing_rate`.

## Alternatives

- Keep a single current rate (Excel behaviour): simpler but rewrites history. Rejected.
