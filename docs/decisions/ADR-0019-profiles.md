# ADR-0019: Profiles as separate database files

- **Date:** 2026-11-28
- **Status:** Accepted
- **Backlog:** BBB-068, BBB-069

## Context

Several family members want to use the app on one computer, each with their own budget. At start the app should show a profile picker (tiles with an avatar and a name, similar to Netflix). Each profile must be exportable, importable and deletable on its own.

Two ways to store profiles:

1. One database with a `profile_id` column in every table.
2. One SQLite file per profile.

## Decision

One SQLite file per profile.

- Files: `<app data dir>/profiles/<id>/budget.db`.
- Registry: `<app data dir>/profiles.json` with `id`, `name`, `avatar` and `created` for each profile, plus app-level settings (last opened profile, "show the picker on start"). The registry lives outside the databases.
- Avatars: a small set of built-in SVG avatars (Odi variants in different colours) or initials. No photos.

## Reasons

- Data of different profiles can never mix: there is no query that could forget a `profile_id` filter.
- Export, import and delete are file operations: export = copy of the file (`.bbb`), import = new folder with that file, delete = remove the folder.
- Schema and queries stay unchanged; no migration of existing tables.
- Each family member's data is independent (own backups, own settings, own base currency).

## Consequences

- A profile registry (JSON) is read before any database is opened.
- Migrations run per file when a profile is opened, so an imported older file is upgraded automatically.
- Backups are kept per profile (a folder per profile in the backups directory).
- The Rust state holds the active connection and its path; switching profiles closes the connection and opens the other file.
- The existing single `budget.db` is moved into the first profile on the first start of the version with profiles.
- Reports across profiles (e.g. a whole family's net worth) are not possible without opening several files; not needed now.

## Alternatives

- `profile_id` column: one file to back up, cross-profile reports possible, but every query and index must carry the filter, export/delete become row-level operations, and a bug could show one person's data to another. Rejected.

## Amendments

- **2026-11-28 (BBB-068):** the registry keeps the field names from `docs/spec/data-model.md` (`last_profile`, `show_picker`). Backups and exports live in `Documents/Bad Boy Budget/backups/<profile id>/` and `.../export/<profile id>/` (a profile subfolder inside each existing folder); with `BBB_DATA_DIR` set, the registry, profile databases, backups and exports all stay under that folder. Profile ids are a slug of the first name plus a clock-based suffix and do not change on rename. The daily backup runs when a profile is opened, not at app start. A migrated single database gets its categories seeded if it never finished the welcome screen, so every profile opens straight into the app; the old `initialize` command is removed (the welcome screen now calls `create_profile`).
- **2026-11-28 (BBB-069):** export = `VACUUM INTO` a `.bbb` file (consistent while the profile is open), with the profile's name and avatar stored as `profile_name` / `profile_avatar` settings rows in the copy; import validates the file (SQLite, known tables, `user_version` not newer than the app) and copies it with `VACUUM INTO` into a new profile folder; delete keeps a last backup (`-before-delete`) in the profile's backups folder before removing `profiles/<id>/`. Pre-profile backups (`Bad Boy Budget/backups/*.db`) now move into the migrated profile on the legacy migration. Native file dialogs use the `rfd` crate from Rust (the library behind the official `tauri-plugin-dialog`): the plugin injects a script that replaces `window.confirm` with an async version, which would make every `if (!confirm(...))` in the app proceed without asking and hide the dialogs from E2E tests. With `rfd` there is no npm package and no capability change; BBB-029 (backup folder choice) can reuse the same helper.
- **2026-11-28 (BBB-073):** "No photos" is lifted at the owner's request: a profile may use its own photo (avatar value `photo`). The photo is cropped to a 256x256 JPEG in the app and stored in the profile database (table `profile_photo`, migration 0003), so backups and `.bbb` export/import carry it. The picker reads it read-only from each profile's database without migrating. It is kept only while `photo` is the selected avatar; saving another avatar deletes it.
