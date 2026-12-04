# ADR-0011: Editable names of categories, accounts and assets

- **Date:** 2026-11-27
- **Status:** Accepted (2026-11-27)

## Context

In Excel, the drop-down lists stored category and account names as text in each row. Renaming a category on the list sheet broke the history. The owner asked whether names can be changed while the app is in use, and whether income categories are editable in Settings.

## Decision

- Categories, accounts and assets are referenced by **id**, never by name. Renaming takes effect immediately in all history and reports.
- Deletion is allowed only for unused items. Used items are archived: hidden from pickers, kept in history and reports.
- **Merge category:** move all lines to the target category, then archive the source. Budgets and import rules are moved too.
- Recurring transaction rules count as use (2026-11-28, TST-004): a category referenced by a rule template cannot be deleted, and merging rewrites the rule templates to the target category.
- Settings has editable lists for both **income and expense categories** (add, rename, reorder, set parent, set expense class, archive, merge), plus accounts and assets.

## Consequences

- No data repair after renames.
- Archived items need a "show archived" toggle in Settings and in report filters.

## Alternatives

- Free-text categories as in Excel: renames break history. Rejected.
