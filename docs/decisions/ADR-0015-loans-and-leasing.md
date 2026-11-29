# ADR-0015: Personal loans and leasing

- **Date:** 2026-11-27
- **Status:** Accepted (2026-11-27)

## Context

The owner does not need bank credits or mortgages. She does need:

- **Personal loans in both directions.**
  - Money she lent: so far modelled in Excel as a separate account holding the lent amount, with repayments recorded as transfers.
  - Money she owes: not recorded anywhere today.
- **Leasing**, mainly of vehicles (the client has two cars).

ADR-0010 left the scope of liabilities in v1 open.

## Decision

### Personal loans

- New account type `loan`. Each loan account has:
  - **direction:**
    - `lent`: a receivable, i.e. an asset (someone owes me);
    - `borrowed`: a payable, i.e. a liability (I owe someone);
  - **counterparty name;**
  - optional **due date** and **notes**.
- **Operations:**
  - lending money = transfer from a bank account to the loan account;
  - each repayment = transfer back;
  - interest received or paid = an ordinary income or expense;
  - writing off a loan that will not be repaid = expense in category "Loan write-off".
- **Balance** = how much is still owed. It counts towards net worth: plus for `lent`, minus for `borrowed`.
- **Loans view:**
  - open loans in both directions;
  - remaining amount, last repayment and due date for each.
  - A loan is archived automatically when its balance reaches zero.

### Leasing

- A leasing contract is attached to a vehicle (asset with role `vehicle`). Fields:
  - monthly instalment;
  - number of instalments;
  - start date;
  - buyout amount.
- **Instalments** are ordinary vehicle expenses in category "Leasing". They can come from a recurring transaction, and no splitting is needed.
- **Remaining obligation** = remaining instalments x instalment + buyout. It is shown as a liability in net worth and on the vehicle page.

### Out of scope for v1

- Bank credits and mortgages.

## Consequences

- ADR-0010 is amended: in v1, liabilities are `borrowed` loans and leasing only.
- The owner's existing practice (a separate "lent money" account) maps directly to a `lent` loan account. Migration is trivial.
- Loans are part of the "Loans and leasing" module in Settings, off by default (ADR-0014).

## Alternatives

- Loans as plain accounts with no direction: cannot tell receivables from payables, and net worth is wrong for money owed. Rejected.
- A full amortisation schedule for leasing (principal and interest split): more precise but needs splits on every instalment. Users only care about cost and remaining obligation. Rejected for v1.
- Generic liability accounts for everything (bank credit included): not needed now. Can be added later on top of the same account type.

## Amendments (2026-11-29)

- **Writing off a borrowed loan is income.** "Write off" on a `lent` loan stays an expense in category "Loan write-off". On a `borrowed` loan (the lender forgives part or all of the debt) it is an income in category "Umorzenie pożyczki" / "Loan forgiven": the loan balance moves towards 0 and the result of the month rises.
