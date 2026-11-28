# ADR-0013: Target platforms and distribution

- **Date:** 2026-11-27
- **Status:** Accepted

## Context

The owner and the client use Windows. Three other family members use MacBooks. Tauri builds native installers per platform, but it cannot cross-compile a macOS app on Windows.

## Decision

- **Targets:** Windows 10/11 and macOS.
- **Release builds run on GitHub Actions**, triggered by a version tag (e.g. `v1.0.0`):
  - `windows-latest`: `.msi` and `.exe` installers;
  - `macos-latest`: a universal `.dmg` for Apple Silicon and Intel Macs.
- The installers are attached to a GitHub Release, from which family members download them.
- **Builds are unsigned for now.** On first launch:
  - Windows SmartScreen: "More info", then "Run anyway";
  - macOS Gatekeeper: System Settings > Privacy & Security > "Open anyway" (first launch only).
- Code signing and notarisation (Apple Developer Program, 99 USD per year; a Windows code-signing certificate) are out of scope for now.
- **End users install nothing else.** On Windows, WebView2 is built in or bootstrapped by the installer. On macOS, the app uses the built-in WKWebView.
- **Each computer keeps its own local database.** There is no sync between family members. Sync may be a future topic.

## Consequences

- Local development happens on Windows. macOS behaviour is verified on the CI build and by a family member on a Mac.
- UI must not rely on Windows-only fonts or shortcuts. Shortcuts use Ctrl on Windows and Cmd on macOS.
- The database and backup folders use platform-standard locations provided by Tauri.

## Amendments (2026-11-28)

- **Installer languages (BBB-027):** the Windows installers are Polish by default, with English selectable.
  - NSIS (`.exe`): `bundle.windows.nsis.languages = ["Polish", "English"]` with `displayLanguageSelector: true`. A language dialog appears before the installer and the uninstaller, preselecting the Windows display language, or Polish when that is neither Polish nor English. The choice is remembered in `HKCU` under the product key (`Installer Language`), so the uninstaller opens in the same language. Tauri has no Polish translation of its own installer strings (reinstall page, desktop shortcut checkbox, "Delete the application data" in the uninstaller, WebView2 messages), so `src-tauri/nsis/Polish.nsh` supplies them via `customLanguageFiles`. The standard NSIS pages (welcome, folder, progress, finish) use NSIS's built-in Polish texts.
  - WiX (`.msi`): `bundle.windows.wix.language = ["pl-PL", "en-US"]` builds one MSI per language, `..._x64_pl-PL.msi` and `..._x64_en-US.msi`. It compiles once and links twice, so the build gets only a few seconds slower. An MSI has a single language, so to choose, the user picks the file.
  - The NSIS `.exe` is the recommended download for the family; the MSIs stay for completeness.

## Alternatives

- Building macOS releases on a family Mac by hand: works, but depends on someone else's machine. Kept as a fallback.
- Paid signing from the start: removes the first-launch warnings, but costs money for a family app. Postponed.
