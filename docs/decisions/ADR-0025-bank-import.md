# ADR-0025: Bank import

- **Date:** 2026-11-30
- **Status:** Accepted (2026-11-30). The owner confirmed the rules marked [O]. The rules marked [A] are the analyst's proposals; the owner can still change them
- **Backlog:** BBB-060, BBB-102, BBB-103

## Context

The old plan was a wizard with column mapping, where duplicates were found by date, amount, description and account of the app's transactions. The bank formats ([bank-csv-formats.md](../analysis/bank-csv-formats.md)) show three problems with it:

- Each bank has its own structure, not just its own column names. The own account is in the first line, depends on the sign, or is missing.
- Users edit descriptions, dates and categories. Comparing with edited transactions would bring old rows back.
- Two identical purchases on one day are both real.

## Decision

1. The app supports Erste, Alior and Pekao, and Erste's ZIP can be read without unpacking it. **[O]** The user chooses a bank from a list, and only CSV data is supported. **[A]** Each bank has its own parser and there is no column mapping. The app checks that the files match the chosen bank.
2. **[O]** The user links each account number to an account in the app. **[A]** One number belongs to one account and one account has one number. Own accounts are never guessed from the bank digits.
3. **[O]** Rows that were already imported are not shown. **[A]** The original bank row is stored in `import_rows`, separately from the transaction, and only this data is used to recognise repeated rows. The comparison counts rows: if one is stored and the file has two, one is new. The date of the last import and the balances are never used.
4. **[A]** A similarity to other transactions (manual, recurring, or imported earlier but missing from the file) never hides a row. The user decides.
5. **[A]** A transfer between own accounts is one transaction with up to two bank rows. The second row can arrive in a later import.
6. **[O]** The date in the app is the transaction date. **[A]** The booking date is stored with the row. For Pekao, the transaction date is "Data waluty".
7. **[O]** Every row needs a decision before the import can be saved. Skipped rows, and rows whose transaction was deleted, stay hidden until "Show hidden" is on.
8. **[O]** A refund without a purchase in the app becomes income with a category chosen by the user, or is skipped. **[A]** With a purchase it becomes a refund (ADR-0024).
9. **[A]** Rows dated before the account's `opening_date` are not imported. Rows on that day are, because the opening balance is the balance at the start of that day. This matches how balances are calculated today, and the import asks for no balance.
10. **[A]** The import is saved in one database transaction. Only the latest import can be undone, so no later import can depend on the removed data.

## Consequences

- A new bank needs a new parser, which is acceptable for three banks.
- If a bank changes a booked row, the new version appears again. The check from point 4 marks it yellow when the account and amount are the same and the date is close. This is most important for Pekao, where it is not confirmed that reference numbers stay the same between exports.
- Original bank rows, with names and account numbers, are stored in the profile database, its backups and `.bbb` files. They never leave the computer on their own.
- `import_profiles` is no longer needed.
- BBB-060, BBB-102 and BBB-103 are released together. Without BBB-103, an import would create duplicates.

## Alternatives

- **Column mapping:** it cannot describe the own account, the credit card file or Alior card rows. Rejected.
- **Detecting the bank without a list:** the owner wants a list. The check of the files catches a wrong choice.
- **Comparing with transactions in the app:** every edit would break it. Rejected.
- **Using the Erste balance to tell identical rows apart:** it does not always follow the order of the rows, and the card balances do not add up. Rejected.
- **Undoing any import:** a later import can use a transfer or a refund created by an earlier one. Rejected as too complex.
