# Analysis: the Excel budget template (version 3)

- **Analysis date:** 2026-11-27
- **Source:** the empty template, with no data.
- **Names:** this document describes the layout in general words. The exact names of the template's sheets, tables and columns are in `src-tauri/src/excel_import/names.rs` (in the repository since 2026-12-03, owner's decision).

## Sheets

| Sheet | Role |
|---|---|
| Documentation | Quick start and description |
| Lists | Lists for the drop-downs: accounts and products, income and expense categories, transfer types, exchange rates |
| Year summary | Yearly statistics, opening balances of the accounts, charts. Password-protected, except the opening balance column |
| First month | The first month, a copy of the month template |
| Month template | An empty month sheet to copy |

## Lists

- **Accounts and products** (up to 91 items): name, type, currency, notes.
- **Income and expense categories:** up to 23 of each.
- **Transfer types:**
  - regular;
  - saving and investment, counted towards the savings and investment plans;
  - currency exchange, where the target amount = amount x rate.
- **Exchange rates:** currency and rate. The first currency, with rate 1, is the base currency.

## Month sheet

- **Month name:** a cell shows the sheet's name.
- **Accounts,** for each account:
  - **opening balance:** in the first month, from the year summary; in the other months, the closing balance on the previous month's sheet (found by the month's name);
  - **movement:** incoming transfers (target amount) - outgoing transfers (amount) + income to the account - expenses from the account;
  - **closing balance:** opening balance + movement;
  - **base-currency values:** value x current rate of the account's currency.
- **Income register:** description, category, date, target account, amount, and the amount in the base currency (amount x rate of the account's currency).
- **Expense register:** description, category, (a person, only in the template), date, source account, amount, and the amount in the base currency.
- **Transfer register:** description, type, date, from, to, amount, rate (entered only for a currency exchange) and target amount.
- **Drop-down lists:** categories, accounts and transfer types, from the lists.
- **Income and expense budget:** for each category, the planned amount, the real amount (sum in the base currency) and the difference.
- **Savings and investments:**
  - the planned amount is entered by hand;
  - the real amount is the sum of the saving or investment transfers;
  - the difference is real - planned.
- **Header:**
  - income, expenses and the balance;
  - the total opening and closing balance of all accounts in the base currency, and their difference;
  - "to budget": the sum of the planned income;
  - "left": planned income - planned expenses - planned savings - planned investments.
- **Chart:** a treemap of expenses by category.

## Year summary

- The year is written in a cell by hand.
- **Header:** income and expenses of the year, the net result, and the total of the base closing balances of all accounts.
- **Accounts:**
  - the opening balance is entered by hand;
  - the closing balance comes from the latest month sheet that exists;
  - base values, and the closing - opening difference in the base currency.
- **Category x month matrices** for income and expenses:
  - values from the real amounts on the month sheets;
  - the sum, and an average over the months with data;
  - a colour scale (heat map).
- **Yearly category tables:** monthly average and yearly sum.
- **Savings and investments:** real amount per month, and the total.
- **Monthly state:** the closing balance per month (base opening balance + cumulative income - expenses), and the difference from the previous month.
- **Charts:**
  1. monthly income by category (line);
  2. monthly expenses by category (line);
  3. yearly income by category (bar);
  4. yearly expenses by category (bar);
  5. investments per month (line);
  6. balance per month (line).

## Bugs and limitations

1. **One current rate recalculates all history.** Changing a rate changes past income and expenses in the base currency.
2. **A wrong difference formula** in the header of the month sheet refers to an empty cell.
3. **Savings and investments are summed in the source currency,** not in the base currency. This is wrong with foreign-currency accounts.
4. **An inconsistent person column:** it's only in the month template, not in the first month, and its list doesn't exist. The feature was later dropped (ADR-0005).
5. **A test leftover:** the planned income column has a fixed test formula in its table definition.
6. **An inconsistent sign of the difference:** planned - real means opposite things for income and for expenses.
7. **Fragility:**
   - only one year is supported;
   - other sheets are found by their names;
   - month names depend on the language settings;
   - limits: 23 categories, 91 accounts, 364 rows per month.
8. **The monthly state ignores currency effects** and the differences of currency exchanges.

Minor: one yearly chart skips one category row.

## Excel to app mapping

| Excel | App |
|---|---|
| Accounts and products | `accounts` (+ opening balance and opening date instead of the opening balance in the year summary) |
| Income and expense categories | `categories` (kind, expense class, optional parent) |
| Transfer types | one transfer kind; saving and investment replaced by goals and capital expenses (ADR-0006, ADR-0009) |
| Exchange rates | `currencies` + dated `exchange_rates` |
| Month registers | `transactions` + `transaction_lines` (date filter) |
| Planned amounts of a month | `budgets` (month x category or goal contribution) |
| Opening, closing balance and movement | computed by query (ADR-0002) |
| Amount in the base currency | `amount x rate_to_base` stored on the transaction (ADR-0003) |
| Year summary | Dashboard view + KPI bar |
| Month treemap, yearly charts, heat map | Dashboard charts |
