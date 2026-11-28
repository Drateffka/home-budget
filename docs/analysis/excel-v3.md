# Analysis: szablon_budzet_v3.xlsx

- **Analysis date:** 2026-11-27
- **Source:** the empty template `szablon_budzet_v3.xlsx`, no data.

> **Note:** the owner's real, anonymised file will be provided in a later phase (not in the current one). It fixes some of the bugs described below and may differ in layout. The Excel importer will be designed from it and this document updated.

## Sheets

| Sheet | Role |
|---|---|
| Dokumentacja | Quick start and description |
| Meta | Dictionaries: accounts/products, categories, transfer types, rates |
| Podsumowanie | Yearly statistics, account opening balances, charts. Password-protected except the opening-balance column |
| Styczeń | First month (copy of the template) |
| Miesiąc | Empty month template to copy |

## Meta

- **Accounts/products** (`financial_products`, up to 91 items): name, type, currency, notes.
- **Income categories** (`revenues`) and **expense categories** (`expenses`): up to 23 each.
- **Transfer types** (`transfer`):
  - `Zwykły` (regular),
  - `Oszczędność` (saving) and `Inwestycja` (investment), counted towards the savings and investment plans,
  - `Przewalutowanie` (currency exchange), where target amount = amount x rate.
- **Rates** (`exchange_rates`): currency, rate. The first currency (PLN = 1) is the base currency. Example: EUR = 4.3.

## Month sheet

- **Month name:** `B2` = sheet name (`CELL("filename")`).
- **Accounts**, for each account:
  - Opening balance: for January from Podsumowanie, otherwise the closing balance from the previous month's sheet (`INDIRECT(TEXT(DATE(2020, MONTH(B2&1)-1, 1), "MMMM") & "!E…")`).
  - `Kwota` (movement) = incoming transfers (target amount) - outgoing transfers (amount) + income to the account - expenses from the account.
  - Closing balance = opening balance + movement.
  - Base-currency values = value x current rate of the account currency.
- **Income detail:** description, category, date, target account, amount, base amount (amount x rate of the target account currency).
- **Expense detail:** description, category, (person, template only), date, source account, amount, base amount.
- **Transfers:** description, type, date, from, to, amount, rate (entered only for currency exchange, "-" otherwise), target amount.
- Drop-down lists: categories, accounts and transfer types from Meta.
- **Income and expense budget:** for each category Plan, Real (base sum), Offset = Plan - Real.
- **Savings and investments:**
  - Plan entered manually.
  - Real = sum of transfers of type Saving / Investment.
  - Offset = Real - Plan.
- **Header:**
  - income, expenses, balance (income - expenses),
  - total base opening and closing balance of all accounts, difference,
  - "To budget" = sum of planned income,
  - "Zostało" (left) = planned income - planned expenses - planned savings - planned investments.
- **Chart:** treemap of expenses by category.

## Podsumowanie (year)

- Year hard-coded ("Rok 2026").
- **Header:** income (year), expenses (year), net, total = sum of base closing balances of all accounts.
- **Accounts:**
  - opening balance entered manually,
  - closing balance = closing balance from the latest existing month sheet (cascade `IFERROR(INDIRECT("Grudzień!…"), …"Styczeń")`),
  - base values and the closing - opening difference in base currency.
- **Category x month matrices** for income and expenses:
  - values taken from the Real column of the month sheets,
  - sum, and an average computed only over months with data,
  - conditional colour scale (heat map).
- **Yearly category tables:** monthly average and yearly sum.
- **Savings and investments:** Real per month, total.
- **Monthly state:** closing balance per month (opening base balance + cumulative income - expenses) and the difference vs the previous month.
- **Charts:**
  1. monthly income by category (line),
  2. monthly expenses by category (line),
  3. yearly income by category (bar),
  4. yearly expenses by category (bar),
  5. investments per month (line),
  6. balance per month (line).

## Bugs and limitations

1. **One current rate recalculates all history.** Changing a rate changes past base-currency income and expenses.
2. **Wrong "RÓŻNICA (PLN)" formula.** The month sheet has `=Q2-G2`, and `Q2` is empty. It should be `G3-G2`.
3. **Savings and investments summed in the source currency** (`Kwota`), not in base currency. Wrong with foreign-currency accounts.
4. **Inconsistent "Osoba" column.** Only in the Miesiąc template, not in Styczeń, and the list `Meta!P10:P14` does not exist. The feature was later dropped (ADR-0005).
5. **Test leftover.** The income Plan column has the formula `105*45` in its table definition.
6. **Inconsistent Offset sign.** Plan - Real means opposite things for income and for expenses.
7. **Fragility:**
   - only one year supported,
   - `INDIRECT` on sheet names,
   - month names depend on language settings,
   - limits: 23 categories, 91 accounts, 364 rows per month.
8. **"Monthly state" ignores currency effects** and differences on currency exchanges.

Minor: chart 3 skips row 12 of the income table (ranges `T7:T11, T13:T17`).

## Excel to app mapping

| Excel | App |
|---|---|
| Meta > Accounts/products | `accounts` (+ initial balance and opening date instead of the opening balance in Podsumowanie) |
| Meta > Income/expense categories | `categories` (kind, expense class, optional parent) |
| Meta > Transfer types | one transfer kind; Saving/Investment replaced by goals and capital expenses (ADR-0006, ADR-0009) |
| Meta > Rates | `currencies` + dated `exchange_rates` |
| Month sheet registers | `transactions` + `transaction_lines` (date filter) |
| Month sheet Plan | `budgets` (month x category / goal contribution) |
| Opening / closing balance / movement | computed by query (ADR-0002) |
| Base amount | `amount x rate_to_base` stored on the transaction (ADR-0003) |
| Podsumowanie | Dashboard view + KPI bar |
| Month treemap, yearly charts, heat map | Dashboard charts |
