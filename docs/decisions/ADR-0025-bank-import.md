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

## Implementation notes

- **ZIP (BBB-060):** the `zip` crate, exactly 9.1.3 (2026-10-27, MIT), with deflate only. The planned 8.6.0 silently keeps only the last of two entries with the same name, and its stable API cannot show this, so a file could be lost. It also ignores the unpacked size in the header. 9.1.3 reports duplicate names, so the app refuses such a ZIP, and it stops when an entry unpacks to more than its header says. It is the last 9.1.x version and over a month old, unlike 9.8.2. The app counts the unpacked bytes itself.
  - The exact version means that an update is always a deliberate change. `calamine` 0.36.1, planned for BBB-062, needs `zip` ^8.6, so it would not share this version, and the app would include both.
  - Entries whose full name starts with exactly `__MACOSX/` are skipped, after the check for duplicate names. `\` does not count as a separator, so a file is read rather than skipped.
- **Archived accounts (BBB-060):** an archived account keeps its number. Its rows are never imported or stored, so they are new again after the account is restored. The accounts step and the summary say so.

- **Quotes in the comparison (BBB-102, BBB-103):** **[A]** for Alior and Pekao, `"` is ignored in the text columns that are compared, because one export can have quotes that another one does not. The accepted risk: if two different rows differ only in their quotes, and one is stored and the other is in the file, the file's row counts as already imported. Erste keeps its quotes. The stored original row never changes. The format of `row_key` is in [data-model.md](../spec/data-model.md).
- **Own account number (BBB-103):** **[A]** rows are compared by the bank's own account number, saved in `import_rows.account_number`, never by the account in the app. Otherwise, linking a number to another account, or setting it to "Do not import", would make its old rows look new, and the money could be added twice. The number is private, like the original row.
- **Rows without a number in several files (BBB-103):** **[A]** for each key, the largest possible matching is used, and its order is fixed. Files with fewer accounts still come first, so a smaller list is always compared before a larger one that includes it. If two lists only partly overlap, the app cannot know whether the rows are the same payment, so it always asks (tester, 2026-12-01), also if the accounts on both lists are not imported. "Same transaction" needs a shared account that can be imported. If it stops being possible, the app asks again. It never adds the payment as a new one by itself. Importing the files one after another would give the right result only if the user chose the right account the first time, so that does not replace the question. "Same transaction" keeps both bank rows, but only one has `counted = 1`. Otherwise, one payment would count twice and could hide a second real one.
- **Restored rows (BBB-103):** **[A]** restoring and answers about overlaps are kept in the import session, because they change how other rows match. Other decisions stay in the UI and never change the matches, so the two cannot give different results.
- **What is preselected (BBB-103):** **[A]** a suggestion needs one clear match from both sides. If there is any doubt, the user decides. This also applies to an earlier import whose period is not in the chosen files, because it may be a second real payment. The order of the rules and the cases with opening dates are in [features.md](../spec/features.md).
- **Rules (BBB-061):** **[A]** a rule is only a suggestion and the last step of matching, so it never changes what matches. If the best matching rule cannot be used, no other rule is tried (tester, 2026-12-01), because a less exact one could give an unexpected category. One Rust function prepares every text that is compared. It leaves out a separate "-", so a copied description matches its row. Suggested fragments are made in Rust and checked against both the original and the masked text. Rules are never compared with masked text.
- **Saving and Undo (BBB-102):** NBP is asked only under the conditions in [features.md](../spec/features.md), with no lock held, and the rates are saved together with the import. After an import is undone, the undo log is cleared. Undo of a deletion checks every bank row it would link again. Without this, the same money could be added twice.

## Alternatives

- **Column mapping:** it cannot describe the own account, the credit card file or Alior card rows. Rejected.
- **Detecting the bank without a list:** the owner wants a list. The check of the files catches a wrong choice.
- **Comparing with transactions in the app:** every edit would break it. Rejected.
- **Using the Erste balance to tell identical rows apart:** it does not always follow the order of the rows, and the card balances do not add up. Rejected.
- **Undoing any import:** a later import can use a transfer or a refund created by an earlier one. Rejected as too complex.
