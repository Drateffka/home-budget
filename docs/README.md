# Documentation: layout and conventions

```
docs/
├── backlog.md     development plan: phases and BBB/TST tickets
├── development.md stack, development commands, project layout, releases
├── release/       release notes and owner checklists
├── process/       how agents work on the repository (roles, ticket lifecycle)
├── version-history.txt  version history for users (in Polish)
├── log.md         chronological log of agreements (newest at the bottom)
├── decisions/     architecture decision records (ADR), one decision per file
├── analysis/      analyses of input material (Excel etc.)
├── spec/          what the app must do: features, data model
├── testing/       test plan, test runs
└── design/        mockups, visual direction, UI
```

## Conventions

- **Language:** English for all files and code. Polish appears only in quoted UI strings or Excel sheet names.
- **Dates:** always `YYYY-MM-DD`.
- **Log** (`log.md`): every agreement is a short entry under a dated heading. Entries are never deleted. When something changes, add a new entry that links to the old one.
- **ADR** (`decisions/ADR-NNNN-short-title.md`): sequential numbering. Fields: title, date, status, context, decision, consequences, alternatives.
  - Statuses: `Proposed`, `Accepted`, `Superseded by ADR-XXXX`, `Rejected`.
  - An accepted ADR is not edited in substance. Changing a decision means writing a new ADR that supersedes the old one.
- **Specs** are living documents, updated together with changes. Each has the last-change date at the top and unresolved matters under "Open questions".
- An important spec change should have a log entry or an ADR.
