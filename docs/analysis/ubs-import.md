# UBS import: analysis

- **Date:** 2026-12-29
- **Status:** Analysis finished. Requirements: [features.md, UBS](../spec/features.md). Decision: [ADR-0028](../decisions/ADR-0028-ubs-import.md)
- **Formats:** [bank-csv-formats.md, UBS](bank-csv-formats.md#ubs)

## Sources

- A small sample of an account file and a card file, saved by a spreadsheet program after most rows were removed. The number of transactions in its header is therefore wrong. The sample stays outside the repository.
- Public parsers and example files, read on 2026-12-29:
  - [BananaAccounting/Switzerland](https://github.com/BananaAccounting/Switzerland), folder `ImportApps/ubs_import_bank_statement_csv`: example files in four languages, with collective orders, bookings that are not finished, and one card file. The best source for checking the parser. Do not copy its files into this repository.
  - [rito1998/ubs-transactions-csv-parser](https://github.com/rito1998/ubs-transactions-csv-parser), [m14dch/ubs2ynab](https://github.com/m14dch/ubs2ynab), [tatp22/ubs_transaction_filter](https://github.com/tatp22/ubs_transaction_filter), [marco0704s/abos](https://github.com/marco0704s/abos).
- No more samples will come (owner, 2026-12-29), so the import must work without them.

## What this means for the design

- Files are recognised by their structure, not by column names in one language.
- Anything left out is counted and shown. Nothing is dropped silently.
- What is not known never decides anything alone: the user sees it in the review before saving.

## Assumed, not confirmed

| Assumption | If it is wrong |
|---|---|
| A transaction number stays the same in every export | the row appears again and is yellow as a possible duplicate |
| A booked card row stays the same in every export | as above |
| Paying off the card is a "Credit" row in the card file, with the same amount as in the account file and a date at most 5 days away | the user sets the transfer by hand |
| A card row without "Booked" is not a finished transaction | it is not imported, and the summary shows the number of such rows |
| "Opening balance" is the balance at the start of "From", before the first transaction in the file | the balance check after the import shows a difference |

After the first real import, check the summary and the card's balance against the bank. The account's balance is checked by the app (BBB-172).

## Later

- **Overview export with categories** (one public source): one file for accounts and cards with the bank's category for every row. It has no transaction numbers and no IBAN, so it could only add categories to the main files. The owner may add it in a later version as a second file.
- The older account layout with one amount column.
