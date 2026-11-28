# Bad Boy Budget

A lightweight desktop app for running a household budget: multi-currency accounts, income, expenses, transfers, budget planning, loans and leasing, tracked properties and vehicles, and an analytics dashboard. All data is stored locally in a single SQLite file, with no cloud and no user accounts. The interface is available in Polish and English.

The logo is Odi, a Jack Russell terrier in sunglasses (`assets/logo/`).

## Stack

- **Tauri 2**: desktop shell (Rust), installers for Windows (`.msi`/`.exe`) and macOS (`.dmg`)
- **Svelte 5 + SvelteKit + TypeScript**: user interface
- **SQLite** via `rusqlite`: local database (`budget.db` in the app data folder)

## Status

- Milestone 1 (foundation): database schema, accounts and exchange rates, categories, transactions with quick add, month view, budget, dashboard, settings, Polish/English switch.
- Milestone 2 (everyday use): recurring transactions, split lines, NBP exchange rates, daily backups with restore, CSV export, release workflow for Windows and macOS.

See [docs/spec/features.md](docs/spec/features.md#implementation-status) for the detailed status and [docs/log.md](docs/log.md) for what is next.

## Releases

Push a version tag (for example `git tag v0.2.0 && git push origin v0.2.0`) and GitHub Actions builds the Windows and macOS installers into a draft release.

## Development

```
npm install
npm run tauri dev
```

| Command | Purpose |
|---|---|
| `npm run tauri dev` | run the app with hot reload |
| `npm run check` | type-check the front end |
| `cargo test` (in `src-tauri/`) | run back-end tests |
| `npm run tauri build` | build the installers into `src-tauri/target/release/bundle/` |

## Project layout

| Path | Contents |
|---|---|
| `src/routes/` | screens: dashboard, month, budget, accounts, import, settings |
| `src/lib/components/` | shared UI: sidebar, KPI bar, quick add dialog, logo |
| `src/lib/i18n/` | `pl.json` and `en.json` UI strings |
| `src-tauri/migrations/` | SQL schema migrations |
| `src-tauri/src/commands.rs` | commands called by the UI, with the calculations |
| `docs/` | log, decisions, specification, design |

## Documentation

| Document | Contents |
|---|---|
| [docs/README.md](docs/README.md) | Documentation layout and conventions |
| [docs/backlog.md](docs/backlog.md) | Development plan: phases, BBB/TST tickets |
| [docs/version-history.txt](docs/version-history.txt) | Version history (in Polish) |
| [docs/log.md](docs/log.md) | Chronological log of agreements |
| [docs/decisions/](docs/decisions/) | Architecture decision records (ADR) |
| [docs/analysis/excel-v3.md](docs/analysis/excel-v3.md) | Analysis of the original Excel template |
| [docs/spec/features.md](docs/spec/features.md) | Functional specification v1 |
| [docs/spec/data-model.md](docs/spec/data-model.md) | Data model |
| [docs/design/mockups.md](docs/design/mockups.md) | Mockups and visual direction |

## Build requirements

| Tool | Purpose |
|---|---|
| Git | version control |
| Node.js LTS (with npm) | front end, Tauri CLI |
| Rust (`rustup`, stable MSVC toolchain on Windows) | Tauri back end |
| Microsoft C++ Build Tools ("Desktop development with C++") | compiling Rust on Windows |
| WebView2 Runtime | app window engine, preinstalled on Windows 10/11 |

Guide: https://v2.tauri.app/start/prerequisites/

## End users

End users install nothing besides the app itself. On Windows, WebView2 ships with the system (the installer downloads it if missing). On macOS the system WebKit is used. Unsigned builds show a one-time warning: Windows SmartScreen ("More info", "Run anyway") or macOS Gatekeeper (System Settings, Privacy & Security, "Open anyway").
