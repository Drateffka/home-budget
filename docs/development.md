# Development

Technical overview of Bad Boy Budget for developers. End-user installation steps are in the [README](../README.md).

## Stack

- **Tauri 2**: desktop shell (Rust), installers for Windows (`.exe` via NSIS, `.msi` via WiX) and macOS (`.dmg`)
- **Svelte 5 + SvelteKit + TypeScript**: user interface
- **SQLite** via `rusqlite`: local database, one `budget.db` per profile in the app data folder (ADR-0019)

## Status

- Milestone 1 (foundation): database schema, accounts and exchange rates, categories, transactions with quick add, month view, budget, dashboard, settings, Polish/English switch.
- Milestone 2 (everyday use): recurring transactions, split lines, NBP exchange rates, daily backups with restore, CSV export, release workflow for Windows and macOS.
- Version 0.0.3: profiles, profile export/import, onboarding, backup folder choice (removed in 0.1.0), Polish installer.
- Version 0.1.0: properties, bills control, refunds, filters, a whole-year view, in-app help, profile photos.
- Version 0.2.0: tagged but not released; its changes are part of 0.2.1.
- Version 0.2.1: bank import (Erste, Alior, Pekao, Revolut), import rules, old Excel import, credit card accounts, wider descriptions in the transaction list.
- Version 0.2.2: negative and zero income and expense amounts, typed dates in the filters, updates from inside the app.
- Version 0.3.0: vehicles (categories, fuel log, vehicle page with charts, odometer, reminders, comparison), the vehicle filter, vehicles in the import review, Excel export from the dashboard.
- Version 0.4.0: new menu with Summary and one shared period, loans with repayment, interest and forgiveness, investments, net worth parts and history, property valuation charts and gains, fewer explanation texts.
- Version 0.4.1: Quick add closes the description suggestions when you leave the field or press Esc.
- Version 0.4.2: Cash next to net worth, an amount filter in Transactions, all transactions of one account, collapsed sections in Settings > Finance, every version in What's new.
- Version 0.5.0: trips (costs from and outside the accounts, splitting, settlement and repayments, comparison, filter and export), a monthly cost chart on the vehicle page, collapsed capital outlays on the property page, refunds larger than the purchase.
- Version 0.5.1: UBS bank import (accounts, cards, bank categories, opening balance, card payoff), learning from earlier import decisions, a calmer import review, Categories cards on Properties, Vehicles and Trips, totals and averages in the month tables, net worth at the rates of their time, split trip costs, and consistent dialogs.
- Version 0.5.2 (current): month tables on the Properties list for a single month too, capital outlays in those tables, valuations only on the property page, and the old Excel import removed. See [version-history.txt](version-history.txt).

See [spec/features.md](spec/features.md#implementation-status) for the detailed status and [backlog.md](backlog.md) for what is next.

## Development commands

```
npm install
npm run tauri dev
```

| Command | Purpose |
|---|---|
| `npm run tauri dev` | run the app with hot reload |
| `npm run check` | type-check the front end |
| `cargo test` (in `src-tauri/`) | run back-end tests |
| `npm run build:e2e` + `npm run test:e2e` | end-to-end tests (Playwright, `e2e/`) |
| `npm run tauri build` | build the installers into `src-tauri/target/release/bundle/` |

Setting `BBB_DATA_DIR` makes the app keep its registry, profile databases, backups and exports under that folder instead of the standard locations.

## Project layout

| Path | Contents |
|---|---|
| `src/routes/` | screens: dashboard, transactions (`month`), budget, accounts, properties, bills, import, settings |
| `src/lib/components/` | shared UI: sidebar, KPI bar, quick add dialog, logo |
| `src/lib/i18n/` | `pl.json` and `en.json` UI strings |
| `src-tauri/migrations/` | SQL schema migrations |
| `src-tauri/src/commands.rs` | commands called by the UI, with the calculations |
| `src-tauri/nsis/` | Polish strings for the NSIS installer |
| `docs/` | log, decisions, specification, design |

## Releases

Push a version tag (for example `git tag v0.5.2 && git push origin v0.5.2`) and GitHub Actions (`.github/workflows/release.yml`) builds the Windows installers into a draft release. Publishing the release starts `.github/workflows/macos.yml`, which builds a universal ad-hoc signed `.dmg` from the tag and attaches it to the release (it can also be started by hand for a tag). It does not add macOS to `latest.json`, so the updater does not offer the macOS version. The Windows installers are not code-signed (ADR-0013). Release notes and the owner checklist live in `docs/release/`.

### Updates (BBB-116)

The app updates itself with the official Tauri updater (`tauri-plugin-updater`, `@tauri-apps/plugin-updater`). It reads `https://github.com/Drateffka/home-budget/releases/latest/download/latest.json`, so only a published release is offered, never a draft. On Windows the NSIS installer runs with `installMode: "passive"`: a progress window, no questions.

- **Signing:** update files are signed with a minisign key pair made for the updater (not a code-signing certificate). The owner makes it once with `npm run tauri signer generate -- -w <path outside the repo>`, keeps the private key and its password safe, and adds two repository secrets: `TAURI_SIGNING_PRIVATE_KEY` (the content of the private key file) and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. The public key (the content of the `.pub` file) replaces `REPLACE_WITH_UPDATER_PUBLIC_KEY` in `plugins.updater.pubkey` in `src-tauri/tauri.conf.json`. Never commit the private key. Losing it means installed apps can no longer be updated and the next version has to be installed by hand.
- **Placeholder:** while `pubkey` is the placeholder, the `updates_allowed` command returns false, so the app never checks (Settings says updates are off in this build). The release workflow stops at its first step when the placeholder is still there or `TAURI_SIGNING_PRIVATE_KEY` is missing, so no release is built that could never be updated.
- **Release files:** `bundle.createUpdaterArtifacts` is on, so the build signs the installers (`.sig` files) and `tauri-action` uploads them with `latest.json` (`includeUpdaterJson`, the NSIS installer preferred). Publish the draft to make it the update.
- **Local builds:** with `createUpdaterArtifacts` on, `npm run tauri build` needs `TAURI_SIGNING_PRIVATE_KEY` (and the password) in the environment. Without the key, build with `npm run tauri build -- --config "{\"bundle\":{\"createUpdaterArtifacts\":false}}"`. `npm run build:e2e` makes no bundle and is not affected.
- **Never checked:** in debug builds (`cfg!(debug_assertions)`) and when `BBB_DATA_DIR` is set (E2E and the owner's test app), so tests never reach GitHub.

## Build requirements

| Tool | Purpose |
|---|---|
| Git | version control |
| Node.js LTS (with npm) | front end, Tauri CLI |
| Rust (`rustup`, stable MSVC toolchain on Windows) | Tauri back end |
| Microsoft C++ Build Tools ("Desktop development with C++") | compiling Rust on Windows |
| WebView2 Runtime | app window engine, preinstalled on Windows 10/11 |

Guide: https://v2.tauri.app/start/prerequisites/

End users install nothing besides the app itself: WebView2 ships with Windows (the installer downloads it if missing), and macOS uses the system WebKit.

## Documentation

| Document | Contents |
|---|---|
| [README.md](README.md) | Documentation layout and conventions |
| [backlog.md](backlog.md) | Development plan: phases, BBB/TST tickets |
| [backlog.html](backlog.html) | Backlog board (open in a browser; generated by `scripts/backlog_board.py`) |
| [version-history.txt](version-history.txt) | Version history (in Polish) |
| [log.md](log.md) | Chronological log of agreements |
| [decisions/](decisions/) | Architecture decision records (ADR) |
| [process/agents.md](process/agents.md) | Roles and ticket lifecycle |
| [release/](release/) | Release notes and owner checklists |
| [analysis/excel-v3.md](analysis/excel-v3.md) | Analysis of the original Excel template |
| [spec/features.md](spec/features.md) | Functional specification v1 |
| [spec/data-model.md](spec/data-model.md) | Data model |
| [design/mockups.md](design/mockups.md) | Mockups and visual direction |
| [testing/](testing/) | Test plan and test runs |
