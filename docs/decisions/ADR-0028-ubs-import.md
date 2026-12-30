# ADR-0028: UBS import and automatic categories

- **Date:** 2026-12-29
- **Status:** Accepted (2026-12-29). [O] marks the owner's decisions, [A] the analyst's proposals, which the owner can still change
- **Backlog:** BBB-168, BBB-169, BBB-170, BBB-171, BBB-172
- **Extends:** ADR-0025

## Context

UBS has one file layout for accounts and another for credit cards. Only the card file has the bank's category of a transaction. The user of these files wants as little manual work as possible. No original files are available for tests ([analysis](../analysis/ubs-import.md)).

## Decision

1. **[O]** UBS is supported in version 0.5.1, for accounts and credit cards. **[A]** Both kinds of files can be chosen together. They are recognised by structure, in any e-banking language.
2. **[O]** Bank categories are linked to app categories, not copied one by one. **[A]** Each is asked about once and then used by itself. The original name is stored with the bank row.
3. **[O]** The app learns from earlier decisions, for all banks. **[A]** It uses up to the last 3 transactions with the same text and direction, if they all agree. One is enough.
4. **[A]** Order: the user's choice, a transfer or a duplicate, an import rule, an earlier decision, the bank category. A rule was made on purpose, and an earlier decision is about one shop, while a bank category covers many shops.
5. **[A]** Paying off the card is suggested as a transfer by amount and date, because the card has no IBAN.
6. **[A]** A collective order is imported as its separate payments if their sum equals the total. Otherwise only the total is imported. The two are never added together.
7. **[A]** A card is identified by its account number, stored as `UBSCARD:<number>`, as `REVOLUT:<currency>` is.
8. **[O]** The first import to an empty account sets its opening balance from the file. This changes point 9 of ADR-0025 for UBS only. **[A]** The opening date is the start of the file or the earliest transaction in it. The user sees it before saving and can turn it off.
9. **[A]** The balances in the file are checked against its transactions, and the app's balance against the bank's closing balance. A difference is shown, never corrected.

## Consequences

- Migration 0023 rebuilds the two import tables, as 0012 did, because the list of banks is in a CHECK.
- The first import needs decisions. Later ones need fewer each time.
- A filled-in category can be wrong. It is marked, and it can be changed before saving.
- Bank category names depend on the e-banking language. After a change of language, they are linked again.

## Alternatives

- **An app category for each bank category:** the names are very detailed, so the list would grow by dozens. Rejected by the owner.
- **A built-in dictionary of bank categories:** the full list of names is not known. Rejected.
- **Creating rules by itself:** it would fill the list of rules with entries the user did not make. Rejected.
