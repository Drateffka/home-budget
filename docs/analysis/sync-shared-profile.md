# Analysis: a shared profile synced through Google Drive

Sources: ADR-0019 (profiles, with its amendments), `src-tauri/src/lib.rs`, `profiles.rs`, `db.rs`, `maintenance.rs` and `maintenance/restore.rs`, `Cargo.toml`, `docs/development.md` (`BBB_DATA_DIR`, backups, the updater), the owner's goal of 2026-12-21 and the two owner answers of the same day (section 1), and Google's and SQLite's public documentation (section 10). Analysis only: no code, no Google project, no API calls. All people and files are invented ("Osoba A", "Osoba B", "Budżet wspólny").

**Owner's goal (2026-12-21), the build comes in a later phase:**
- Variant A: one profile shared by two people on two Windows laptops, edited by one person at a time. No simultaneous editing.
- Storage: Google Drive, free.
- Sync is automatic. Nobody downloads or copies files by hand.
- No manual work for the owner, setup and invitation included. Everything is done from inside the app.
- Offline, the app says so clearly.

**Hard rules for every option:**
1. Never auto-merge two copies.
2. Never overwrite a copy silently.
3. Make a backup before every download.
4. The user always sees which copy is newer.

## 0. What exists today

**Profiles (ADR-0019)**
- One SQLite file per profile: `<app data dir>/profiles/<id>/budget.db`. The registry `<app data dir>/profiles.json` holds `profiles` (`id`, `name`, `avatar`, `created`), `last_profile` and `show_picker` (`profiles.rs:24-50`).
- `save_registry` writes a temp file and renames it (`profiles.rs:68-74`), so the registry is replaced atomically.
- Every profile database runs in WAL mode (`db.rs:112`, `PRAGMA journal_mode = WAL`). The live data is therefore spread over `budget.db`, `budget.db-wal` and `budget.db-shm` while the profile is open.
- `open` runs the migrations through `db::open_profile`, which backs up the file before a migration (`-before-NNNN`, `db.rs:140-170`). Opening a profile always writes when its schema is older.
- `open_active` closes the old connection, opens the new one and runs the daily backup (`profiles.rs:584-592`). `close_active` drops the connection (`profiles.rs:669-673`).

**Backups**
- `create_backup` is `VACUUM INTO` a timestamped file in `Documents/Bad Boy Budget/backups/<profile id>/` (`maintenance.rs:87-91`). It is a consistent copy even while the profile is open. 30 are kept by default.
- The restore (`maintenance/restore.rs`) already does what a download needs: it backs up the current file (`-before-restore`), prepares a temporary copy, checks it, moves the WAL into the file, and replaces the file by rename.
- Export and import of `.bbb` use the same `VACUUM INTO` and `check_database` (tables present, `user_version` not newer than the app, `profiles.rs:387-403`).

**Network and paths**
- The app already talks to the network with `ureq` (NBP rates) and the Tauri updater, which reads `latest.json` from GitHub releases. Neither runs with `BBB_DATA_DIR` set or in debug builds (updater only, `development.md`).
- `BBB_DATA_DIR` moves the registry, databases, backups and exports under one folder. Tests use it, so a sync feature must also stay off (or be faked) under it.
- There is no sign-in, no token storage, no lock and no read-only mode. Every command assumes it may write.

**What this means for sync**
- The unit to sync is one file per profile. That fits ADR-0019 well: no row-level sync is needed.
- A consistent snapshot for upload already exists (`VACUUM INTO`), and so does a safe file swap with a backup (restore).
- The missing pieces are: a remote copy, a lock, conflict detection, a read-only mode, and a per-profile sync setting.

## 1. Owner answers of 2026-12-21

1. **The one-time Google "unverified app" screen at the first sign-in is accepted.** Section 4 says what it means for the user cap and for Testing compared with Production.
2. **Sync is a choice per profile.** Each profile is either synced through the cloud or local only. A local profile keeps working exactly as today, with no network calls for sync at all (section 6).
3. **Answers to the questions of section 12** are written there after each question, with a summary at the top of the section. Two changed the design: offline editing with the later-sync rule (question 3) and uploads every minute (question 5); section 3, option 2, follows them.

## 2. Google facts checked against the documentation

Each point names its source; the URLs are in section 10.

**2.1 Drive scopes**
- Non-sensitive (recommended): `drive.file`, `drive.appdata`, `drive.install` [S1].
- Restricted: `drive`, `drive.readonly`, `drive.metadata`, `drive.metadata.readonly` and others [S1].
- `drive.file` covers files the app creates and files "that the user shares with an app while using the Google Picker API or the app's file picker" [S1]. It is per-file access [S2].

**2.2 Which scope lets Osoba B's app open the file Osoba A shared**
- **Finding:** `drive.file` together with the Google Picker. Osoba A's app creates the file (covered by `drive.file`) and shares it with Osoba B through the Drive API. Osoba B's app then asks Osoba B to pick that file in the Google Picker; picking it grants the app per-file access for Osoba B [S1, S3].
- The Picker works for desktop apps: the app opens the normal OAuth URL with `prompt=consent` and `trigger_onepick=true` in the default browser; after the pick, the browser is redirected to the app's `redirect_uri` with `picked_file_ids` and an authorization `code` [S3, S4]. Only `drive.file` may be requested in that flow, and it "can't be combined with any other scope" [S4]. The Google Cloud project must enable the Google Picker API [S4].
- Being a "shared with me" file of another account does not by itself give Osoba B's app access: the docs tie `drive.file` access to files the app created for that user, or that the user opened or shared with the app through a picker [S1, S2]. The docs do not say that access granted to Osoba A extends to Osoba B [S2].
- **Not confirmed by the docs:** the desktop Picker page does not say whether "Shared with me" files are offered [S4]. This must be checked in a short spike before the build (section 9, step 1). The "open with" Drive UI integration needs `drive.install` and an app that Drive can launch from its web UI; it is not a fit for a desktop app without a web front, so the Picker is the route.
- **The broad alternative:** `drive` or `drive.readonly` would read the shared file without a Picker, but both are restricted [S1]. Restricted scopes need verification and an annual security assessment (CASA, levels AL1/AL2, revalidated every year) [S5, S6]. Google's pages give no price; the assessment is done by an external lab, so it is not free. This breaks the "free" goal and is rejected.

**2.3 The "unverified app" screen, the user cap and verification**
- The screen appears for an app that asks for sensitive or restricted scopes and is not verified; such an app is limited to "100 new users in total" after the screen [S7].
- Apps with only non-sensitive scopes need no verification; a lighter "brand verification" is optional if the app wants its name and logo shown [S8].
- Verification is not mandatory for "Limited Audience" apps meant for fewer than 100 users; their users see the unverified app warning, and growing past 100 needs verification [S9]. "Personal mode" is limited to the creator's own account, so it cannot serve two people [S9].
- Google's pages name no fee for verification or brand verification [S7, S8]; the paid part is only the CASA assessment for restricted scopes [S6].
- With `drive.file` only, the app needs no verification. Whether Google shows the unverified screen anyway (for example because the app has no brand verification) is accepted by the owner either way (section 4).

**2.4 Token expiry: Testing and Production**
- An External app in "Testing" status gets refresh tokens "expiring in 7 days", unless it asks only for name, email and profile [S10]. `drive.file` is more than that, so in Testing both people would have to sign in again every week.
- Testing also needs every user listed as a test user in the Cloud console by hand, which breaks "no manual work" (and the cap of 100 test users applies) [S9].
- In Production, a refresh token stays valid until the user revokes it, it is unused for six months, or it is pushed out by the limit of 100 refresh tokens per account per client id (the oldest is dropped "without warning") [S10, S11].
- **Conclusion:** the app's OAuth client must be published to Production. With `drive.file` only, Production needs no verification.

**2.5 A desktop client id and "secret" in a public repo**
- "Desktop apps are public clients and cannot keep secrets confidential" [S11]. For installed apps, "the client secret is obviously not treated as a secret" [S10].
- So a desktop client id and its secret may legally sit in a public repo, and Google's design assumes anyone can extract them from the installer anyway. Security comes from PKCE (always use it) and the loopback redirect on a random port, which Google recommends for Windows desktop apps [S11].
- Recommended anyway: keep them out of git and inject them at release build time from GitHub Actions secrets, the same way as `TAURI_SIGNING_PRIVATE_KEY`. Reason: it keeps the repo clean, avoids copies of the app built from the repo using the owner's client and quota, and lets the owner rotate them without a commit. Builds without them (local, E2E) simply have sync switched off. This analysis contains no ids.
- **Agents never see or handle the client id or secret**, exactly as with the updater signing key. The owner creates them in the Google Cloud console and enters them in GitHub Actions secrets personally. No agent asks for them, writes them to a file, prints them in a log or passes them in a prompt. Code reads them only from the build environment, and a build without them is a normal build with sync off.

**2.6 Revisions and concurrency**
- A Drive file has `version` ("a monotonically increasing version number ... reflects every change made to the file on the server"), `headRevisionId`, `md5Checksum`, `modifiedTime`, `lastModifyingUser`, and two key-value maps: `appProperties` (private to the requesting app) and `properties` ("visible to all apps") [S12].
- The v3 File resource has no `etag` field [S12], and the Drive docs give no `If-Match` conditional update for files. So "check then upload" is not atomic on the server. The app must compare `headRevisionId` (or `md5Checksum`) just before the upload and rely on the lock to keep the window small.
- Older revisions are kept about 30 days, or fewer once a file has 100 revisions; the head revision is never purged; up to 200 revisions can be marked `keepForever` [S13]. Drive therefore keeps a free extra history of the shared file, on top of the local backups.

**2.7 appDataFolder**
- It is hidden from the user and other apps, and "You can't share files or folders inside the application data folder" [S14]. It lives in each user's own Drive.
- So Osoba A's appDataFolder can never be read by Osoba B's account. It is useless for a shared profile. It could only hold per-user app state (for example Osoba B's own settings), which is not needed.

**2.8 SQLite and synced folders**
- SQLite's own page: on network filesystems "Rely upon it at your (and your customers') peril"; SQLite "is designed for situations where the data and application coexist on the same machine" [S15]. WAL mode needs shared memory on one host and does not work over a network filesystem [S16].
- A sync client such as Drive for desktop is not a network filesystem, but it is worse in one way: it copies files at its own moment, one by one, so `budget.db`, `-wal` and `-shm` can arrive in different states.

**2.9 Google Drive for desktop**
- Installed once per computer from Google's page; a work account may need an administrator [S17].
- Two modes: streaming (files fetched on demand, almost no disk) and mirroring (a full local copy) [S17]. Offline files are removed when a streaming account is disconnected [S17].
- The page says nothing about conflict handling or about files that are open or locked during sync [S17].

## 3. Options

Four options are compared. Option 2 is the main candidate; 2b is a variant of it.

### Option 1: Google Drive for desktop and a synced folder

The app never talks to Google. The profile's file lives in (or is copied to and from) a folder that Drive for desktop syncs.

**Two ways to use the folder**
- 1a. The profile's `budget.db` lives inside the synced folder. Rejected outright: WAL side files, partial syncs, and SQLite's own warning (section 2.8).
- 1b. The working copy stays in the app data dir as today. On open the app copies `Shared/Budżet wspólny.bbb` in (after a backup); on close it writes a `VACUUM INTO` copy out. A lock file `Budżet wspólny.lock` sits next to it. This is the only sane form and is assumed below.

**Owner's one-time setup**
1. Install Drive for desktop on both laptops and sign in, outside the app.
2. Create a folder in Drive and share it with Osoba B in the Drive web UI.
3. On Osoba B's laptop, add a shortcut to the shared folder in "My Drive" so that Drive for desktop syncs it (as commonly done for "Shared with me" items; not stated on the cited page [S17]), and choose mirroring or mark the folder offline.
4. In the app, choose that folder for the profile.

**Invitation of Osoba B**
- Done in Drive, not in the app (steps 2-3). The app can only show instructions. This breaks "no manual work" and "everything from inside the app".

**Offline**
- The app cannot tell "offline" from "not synced yet". It sees only a local file and its time stamp. It can say "Plik w folderze Google Drive nie zmienił się od 14:02" but not whether a newer copy exists in the cloud. The rule "the user always sees which copy is newer" cannot be met reliably.

**Lock and conflicts**
- The lock file reaches the other laptop only when both sync clients have run. Osoba B may see no lock, or a stale one, for minutes. Two people can both open "first".
- A crash leaves the lock file behind. Takeover works as in option 2 (a time stamp in the lock file), but the time stamp itself arrives late.
- When both write the shared file, Drive for desktop decides what happens; it is not documented on the support page [S17]. The app may find a renamed duplicate or a silently replaced file.

**Data risk:** medium to high. Copy-in/copy-out avoids SQLite corruption, but late locks and the client's own conflict handling can lose a session's work without the app knowing.

**Size: S** (folder setting, copy-in/copy-out with backup, lock file with time stamp, a status line). Cheap to build, but it fails three of the owner's goals (manual setup, manual invitation, offline clarity).

### Option 2: the Drive API from the app (recommended)

The app signs in to Google itself and keeps the profile's file in Osoba A's Drive. The working copy stays local, in `profiles/<id>/budget.db`, exactly as today.

**Google side (one-time, developer, not per user)**
- One Google Cloud project, owned by the owner's developer account: Drive API and Google Picker API enabled, an OAuth consent screen of type External in Production, scopes `drive.file` only, one OAuth client of type Desktop.
- This is done once in the Cloud console by the owner as the app's developer, before the build; no user ever sees it. It cannot be done from inside the app. Free.
- The client id and secret go into GitHub Actions secrets (section 2.5).

**Sign-in (both people)**
- "Połącz z Google Drive" opens the system browser at Google's OAuth page; the app listens on a loopback port (`http://127.0.0.1:<random port>`), with PKCE [S11]. Not a webview: Google's Picker no longer runs in embedded webviews [S3].
- The refresh token is stored per Windows user. Default: Windows Credential Manager (one small crate), not a plain file in the app data dir.
- Who is signed in: from the Drive `about` resource or the file's `lastModifyingUser`, since the Picker flow forbids extra scopes such as `email` [S4]. To check in the spike.

**Owner's (Osoba A's) one-time setup, inside the app**
1. In the profile's settings: "Synchronizuj przez Google Drive" (or the choice at creation, section 6).
2. Sign in to Google in the browser. Accept the consent screen (and the unverified screen if shown, accepted by the owner).
3. The app uploads a consistent copy as `Bad Boy Budget - <profile name>.bbb` into Osoba A's "My Drive" and stores the file id in the registry. Done.

**Invitation of Osoba B, inside the app**
1. Osoba A: "Zaproś osobę" in the profile settings, types Osoba B's Google address. The app creates a `writer` permission on the file through the Drive API; Google sends Osoba B its standard share e-mail.
2. Osoba B installs the app (from the release page; the only step outside the app, and unavoidable for any option).
3. Osoba B, in the profile picker: "Dołącz do wspólnego profilu". The browser opens Google's sign-in and the Picker, filtered to `.bbb` files. Osoba B picks "Bad Boy Budget - Budżet wspólny.bbb".
4. The app receives the file id, downloads the file, checks it (`check_database`), creates a local profile from it (as the import does) and marks it synced.

**Offline**

Owner's answer to question 3: editing works offline, also when the profile is **opened** offline, and the changes go to the cloud later. Two people editing offline at the same time is not expected; if it happens, the person who syncs later replaces the other's work, with the safeguards of "The later-sync rule" below.

- **Opened offline:** when Drive cannot be reached at open, the profile opens **editable from the last local copy**, with one bar: "Brak połączenia z Google Drive. Kopia z 21.12 14:02. Zmiany zostaną wysłane po powrocie sieci." No lock can be taken. The session is marked as an offline session (`offline_since` in the registry entry). If the local copy is older than 3 days, a warning with the copy's date comes first, with "Edytuj mimo to" and "Tylko podgląd" (owner: question 18). A younger copy gets only the bar.
- **Connection lost while open:** editing simply continues with the same bar. From the first failed heartbeat or upload, the session counts as an offline session (`offline_since` is set), even though this laptop still holds the lock: after 30 minutes without a heartbeat the other person may take the lock over, and the changes made since then are offline changes like any other.
- **Reconnect:** the app tries Drive every minute (the upload tick). When Drive answers, it reads the file's metadata and lock and follows "Lock on reconnect" below.
- **Closed while offline:** the local file keeps the changes and `local_dirty` stays set. The next time the profile is opened online on this laptop, the reconnect steps run first.
- The profile tile shows the offline state, and a "waiting to send" state while `local_dirty` is set and there is no connection (section 6).

**Read-only mode: every automatic write**

After the owner's answer to question 3, offline is no longer read-only. Read-only is needed only when **someone else holds a fresh lock while this laptop is online**, which happens in two places:
- at open: "Otwórz tylko do podglądu" shows the cloud copy (downloaded to a temporary file);
- on reconnect after offline edits: this laptop's own copy, with its unsent changes, waits read-only until the other person closes the profile ("Lock on reconnect", case C).

In both, letting this laptop edit would mean two live editors, which the lock exists to prevent. The only other read-only view is the user's own choice of "Tylko podgląd" in the warning for an offline open of a copy older than 3 days (question 18). The app writes to a profile database not only through edit commands but also on its own. The code today (all reads and writes share one connection through `with_conn`/`with_db`, `commands.rs:204-212`):

| Write | Where | When | Read-only behaviour |
|---|---|---|---|
| `PRAGMA journal_mode = WAL` | `db.rs:112` (`set_modes`) | every open | not run on the read-only copy (it is opened in rollback mode with `SQLITE_OPEN_READ_ONLY`) |
| migrations and their data steps (`property_categories::migrate_existing`, `vehicles::categories::migrate_existing`) | `db.rs:172-205` | open of an older file | run on a temporary copy only, see below |
| `-before-NNNN` backup and old-backup cleanup | `db.rs:140-170` | open of an older file | skipped: the real file is not migrated, so there is nothing to protect |
| `seed_defaults` (`INSERT OR IGNORE` settings and currencies) | `db.rs:256-267` | every open | run on the temporary copy only |
| `last_profile` in `profiles.json` | `profiles.rs:294-295` | every open | allowed: it is the registry, not the database |
| daily backup (`VACUUM INTO`, reads the database, writes a file) | `maintenance.rs:117-146` | every open | skipped: a read-only view adds no data, and a backup of a copy that may be older than the cloud would confuse the restore list |
| `take_custom_backup_dir` deletes the old `backup_dir` setting | `maintenance.rs:41-47` | every open | skipped |
| auto-confirmed recurring transactions (`run_auto_recurring`, `catch_up_recurring`) | `recurring.rs:317-359` | called by the UI after open and after rule changes | not called; the pending list is still shown, without actions. The lock holder generates them at the next edit session; `last_generated` makes this safe |
| NBP rates and `nbp_last_fetch` | `maintenance.rs:297-330` | the UI's automatic fetch and the button | not called; the bar says the copy is read-only, rates are fetched by the next editor |
| settings saved by the UI (`set_setting`, `commands.rs:322-333`): locale, modules, view choices and other preferences | from many pages | on changes and navigation | kept in memory for the session only, not saved |
| `mark_vehicle_reminders_seen` (`vehicles/reminders.rs:338-346`) and `acknowledge_bill_problems` (`bills.rs:914`) | dashboard and badges | after the alerts are shown | not called; the alerts come back next time, which is correct for a copy that is not saved |
| profile photo through `rename_profile` (`profiles.rs:299-328`), onboarding, undo, Excel and bank import, restore, every edit command | user actions | on click | refused with `profile_read_only`; the buttons are hidden or disabled |

- The "When" column for the UI-triggered writes comes from the Rust side; the front end was not searched for this analysis, so the build ticket must list the exact call sites in `src/` before adding the guards.
- **Two guards, not one:** the UI skips the automatic calls and hides editing, and the connection itself refuses writes (`SQLITE_OPEN_READ_ONLY` plus `PRAGMA query_only = ON`). A forgotten call then fails with `profile_read_only` (Rust maps SQLite's read-only error to it) instead of changing a copy that will never be uploaded.
- In case C the file is this laptop's real working copy, already on this app's schema, so no migration or temporary copy is needed; the connection is just switched to `query_only` until the lock is ours.
- **Migrations, decision: migrate a temporary copy.** A newer app that opens an older copy read-only copies it to a temporary file (`VACUUM INTO`), migrates and seeds the copy, and opens the copy read-only. The real local file and the cloud file stay untouched; the copy is deleted on close and is never uploaded or offered as a backup. Reason: after an update, while the other person edits, the user still sees the data, which is the point of read-only mode; refusing would leave the profile blank exactly when the user cannot fix it. The cost is one extra copy per read-only open, which is small for these files. Refusing is kept only for a copy newer than the app (`profile_file_too_new`, as today).

**Lock**
- The lock is stored in the shared file's own `properties` (visible to all apps [S12]): `bbb_lock_device` (a random id per installation), `bbb_lock_name` (the person's display name in the app), `bbb_lock_since`, `bbb_lock_seen`.
- **Times come from Google's clock, never from the laptop's.** A laptop with a wrong clock (a dead CMOS battery, a manual change, a time zone error) would otherwise make a fresh lock look stale, so the other person could take over while someone is still editing, or make a stale lock look fresh for hours. Rule:
  - `bbb_lock_since` and `bbb_lock_seen` are written as the server time of the Drive response just before the write: the standard HTTP `Date` header that every Drive response carries (one-second precision is enough).
  - "Stale" is decided by comparing `bbb_lock_seen` with the `Date` header of the metadata request that reads it, so both sides of the comparison are Google's time. The local clock is used only for the 5-minute heartbeat timer, where an error of minutes does no harm.
  - A cleaner variant is the file's `modifiedTime` after a `properties` write, if Drive updates it for metadata changes. The Files reference does not say ("the last time the file was modified by anyone" [S12]), so this goes into the spike; the `Date` header is the default.
  - Times shown to the user ("Zsynchronizowano 16:12", the replacement notices) are Google's times converted to local time. Which copy is newer is decided by the revision id, never by a clock.
- Why on the file and not a separate lock file: with `drive.file`, Osoba B's app can see only the file Osoba B picked. A separate lock file created by Osoba A's app would be invisible to it (section 2.2).
- **Open online:** read metadata; if there is no lock, or the lock is ours, or it is stale, write ours, read back after a short pause and check that ours stuck (no server-side compare-and-set exists, section 2.6). Then compare the copies (below). Taking a stale lock at open asks for a confirmation first ("Przejmij edycję", see "Crash").
- **While open:** `bbb_lock_seen` is refreshed every 5 minutes, and on every upload. Writing `properties` adds no content revision (checked in the spike).
- **Close:** upload if changed, then clear the lock.
- **Someone else holds a fresh lock at an online open:** "Profil jest otwarty przez Osobę A od 14:02." Choices: "Otwórz tylko do podglądu" (the cloud copy, read-only) or "Anuluj". Opening it editable "as if offline" is not offered: that would create two live editors on purpose.

**Lock on reconnect (after an offline session)**

When Drive answers again, the app reads the lock and acts on one of three cases:
- **A. No lock, a stale lock, or our own lock:** take the lock (stale: no confirmation needed here, because this laptop has unsent work and the other session is dead), then compare the copies (below), which uploads the offline changes. Editing continues without interruption.
- **B. Our own lock, still fresh** (the connection dropped while we held it): nothing to take; upload as usual.
- **C. Someone else holds a fresh lock** (Osoba B is online and editing right now):
  1. This laptop does not upload and does not take the lock. Uploading now would replace Osoba B's file under Osoba B's live session, and Osoba B's next minute upload would replace it back.
  2. The profile switches to read-only on this laptop, on its own local copy with the unsent changes. Nothing is lost: the changes are in the local file and `local_dirty` stays set. The bar says: "Osoba B edytuje teraz ten profil. Twoje zmiany offline są zapisane i zostaną wysłane, gdy Osoba B skończy."
  3. The app checks the lock every minute. When the lock is cleared or goes stale, it takes the lock and the copies are compared: the cloud is newer and the local copy is dirty, so the later-sync rule applies, and this laptop's offline changes replace Osoba B's session (with the safeguards). Editing is enabled again.
  4. If the app is closed while waiting, the same steps run at the next online open.
  - This is the owner's rule applied literally (the later sync wins), accepted by the owner on 2026-12-21 (question 17). The other reading, where the live online session wins and the offline changes are set aside, was rejected.

**Crash with the lock still held**
- The lock is stale when `bbb_lock_seen` is older than 30 minutes (owner: question 4). Then the other person sees "Osoba A otworzyła profil o 14:02, ostatni znak życia 2 godziny temu" with "Przejmij edycję" (after a confirmation) next to "Tylko podgląd".
- Taking over is allowed for either person, and only for a stale lock. It never deletes anything: it writes the new lock and works from the cloud copy.
- **The crashed laptop's unsent changes:** with uploads every minute, at most about one minute of work. At its next online open, it finds its lock replaced by someone else's, or cleared after that person's session. Its unsent changes were made **online, under a lock that was later taken over**, not in an offline session (`offline_since` is not set, because Drive was reachable until the crash), so the later-sync rule does not apply: the local copy is saved as a backup (`-unsent-local`), the cloud copy is downloaded, and one line says "Niewysłane zmiany z 21.12 14:01 są w kopiach zapasowych." Reason: otherwise one minute of a crashed session would replace hours of the taker's legitimate work.
- **The same laptop after its own crash, lock not taken over:** the lock is still its own, so it resumes and uploads its unsent changes.

**Comparing the copies and the later-sync rule**
- The registry entry stores `remote_revision` (the `headRevisionId` of the last download or upload), `local_dirty` (set on the first write after a sync), `offline_since` (set when Drive cannot be reached during a session, cleared after a successful upload) and `lock_lost` (set when this laptop finds its lock taken over).
- On open online, on reconnect and before every upload, with the lock ours:

| cloud vs `remote_revision` | local | action |
|---|---|---|
| same | clean | nothing; open the local copy |
| same | dirty | upload |
| newer | clean | back up the local copy (`-before-download`), download, swap in (a running session reloads its screens) |
| newer | dirty, offline session | **later-sync rule**: upload the local copy over the cloud, with the safeguards below |
| newer | dirty, `lock_lost` and no offline session (a crash while online) | set the local copy aside (`-unsent-local`), download (see "Crash") |
| newer | dirty, any other case (should not happen under the lock, e.g. the seconds-long check-then-upload race) | as `lock_lost`: set aside, download, one-line notice |

- **Later-sync rule, the safeguards (owner's rule of question 3; the tester's safeguards confirmed by the owner on 2026-12-21):**
  1. Before the upload, the cloud copy is downloaded and saved as a local backup with the suffix `-replaced-cloud`.
  2. The replaced revision also stays in Drive's revision history [S13] (see "Upload" for how long).
  3. The person who synced sees one line: "Nadpisano zmiany Osoby B z 21.12 14:30 — kopia w kopiach zapasowych." (the name and time come from the replaced revision's `lastModifyingUser` and `modifiedTime`).
  4. The file's `properties` get `bbb_replaced_by` and `bbb_replaced_at`. When Osoba B's app next syncs and downloads (its local copy is clean, because Osoba B uploaded on close), it backs up its own copy first (`-before-download`, as always) and shows one line: "Twoje zmiany z 21.12 14:30 zostały zastąpione kopią Osoby A — Twoja kopia jest w kopiach zapasowych."
  - No conflict screen, no merge. Both versions exist as backup files the restore can open, so nothing is overwritten **silently**: the hard rule is kept by the backup and the two notices.
  - The conflict screen of the first draft (question 6) is no longer used.
- **Schema guard:** each upload writes `bbb_schema` (the file's `user_version`) into the file's `properties`. An app never uploads over a cloud copy with a newer schema than its own; it says "Zaktualizuj aplikację, aby wysłać zmiany" and keeps the changes local. After the update, the local copy is migrated and the normal steps run.
- **Which copy is newer** is always shown: the profile tile and the profile settings show "Zsynchronizowano 21.12 16:12" or "Zmiany czekają na wysłanie", and the notices name the replaced copy's author and time.

**Upload and download**
- Upload: `VACUUM INTO` a temporary file (consistent while open), upload it as a new revision of the same file id, store the new `headRevisionId`, clear `local_dirty`.
- When (owner: question 5): **every minute while there are unsent changes**, on close and on app exit. A dead laptop loses at most about a minute. Every upload still comes from the lock holder only.
- **Revision history with minute uploads:** Drive keeps purgeable revisions "typically ... for 30 days, but can be purged earlier if a file has 100 revisions" [S13]. With an upload a minute, 100 revisions are about 100 minutes of active editing, so the Drive history may cover only the last session or two.
  - Option 1, `keepForever` on one revision a day (the first upload of each day): up to 200 kept revisions per file, and they count towards the file owner's storage [S13]. Once set, such a revision "can only be downloaded or deleted" [S13], so the app would also have to delete the oldest kept revisions itself before the limit. More Drive calls and one more failure mode, for a history that only Osoba A's account holds.
  - Option 2, rely on local backups: each laptop keeps its daily backups (30 by default), `-before-download`, `-replaced-cloud`, `-unsent-local` and the migration backups; Drive's short history is a bonus for the last hour or two.
  - **Recommendation: option 2, no `keepForever`.** Every case where the cloud copy is replaced already leaves a local backup on the laptop that replaced it, and every download leaves one on the laptop that receives it. The daily backups give a day-by-day history on both laptops, without any Drive storage, limits or cleanup code. `keepForever` can be added later if a real need shows up.
- Download: back up the current local file (`-before-download`), download to a temporary file, check it (`check_database`), and swap it in with the restore's code (WAL folded in, rename). Then open normally, which runs migrations with their own `-before-NNNN` backup.
- **Different app versions:** a newer app migrates the file and uploads it; the older app then gets `profile_file_too_new` and says "Zaktualizuj aplikację, aby otworzyć ten profil" (the updater is one click). The older app must never upload over a newer schema: it cannot, because it refuses to open the file.

**Data risk:** low for the files, accepted for the work. The working copy is always a local SQLite file used as today, and the cloud only ever receives whole consistent snapshots. Every replacement of a local file is preceded by a backup, and every replacement of the cloud file is checked against the last known revision. The accepted risk is the owner's later-sync rule: when two people edit offline (or one offline while the other is online), one person's session is replaced in the shared copy. It is never lost (a `-replaced-cloud` backup on one laptop, a `-before-download` backup on the other, and two notices), but bringing it back means a manual restore and re-entering the transactions. The largest exposure, an offline open of a local copy that is days old, gets a warning with a "Tylko podgląd" choice for copies older than 3 days (owner: question 18).

**Size: L.** Main pieces:
- OAuth for installed apps: loopback listener, PKCE, token refresh, token storage (M);
- Drive calls over the existing `ureq`: metadata, create, upload, download, permissions, properties (M);
- the Picker flow for joining (S, after the spike);
- lock with heartbeat, stale takeover, the reconnect cases, the copy comparison with the later-sync rule and its notices (M);
- offline editing with the minute upload tick and reconnect checks (S);
- read-only mode in Rust and the UI, for a fresh foreign lock only (M: every write must refuse, the UI must hide edits);
- per-profile sync in the registry, the profile settings, the picker badge, local/synced switching (S-M);
- tests with a fake Drive (no real calls in tests or E2E).

### Option 2b: the Drive API with a shared folder

As option 2, but Osoba A's app creates a folder "Bad Boy Budget - Budżet wspólny" and shares the folder. Osoba B picks the folder in the Picker (`allow_folder_selection=true` [S4]).
- **Gain:** a separate lock file, and a place for cloud backups next to the file.
- **Unknown:** the docs do not say whether picking a folder gives `drive.file` access to the files inside it, including files created later by another user's app. If not, Osoba B's app cannot see the database at all.
- Same setup, invitation, offline and conflict handling as option 2. Size L+.
- Kept as a fallback only if the spike shows the single-file share cannot work.

### Option 3: the broad `drive` scope

As option 2 without the Picker: Osoba B's app searches "Shared with me" for the file.
- **Blocker:** restricted scope, verification and an annual paid CASA assessment (section 2.2). Not free. Rejected.

### Option 4: appDataFolder

- Hidden, per user, cannot be shared (section 2.7). Two accounts can never see the same file. Rejected.

## 4. The accepted "unverified app" screen

- **What the owner accepted:** at the first sign-in each person may see Google's warning that the app is not verified, and clicks through it once.
- **User cap:** the 100-new-user cap applies to unverified apps that show this screen [S7]. Two people (plus the owner's own test accounts) are far below it. It never needs raising for this goal.
- **Testing is not an option** despite accepting the screen: 7-day refresh tokens (everyone signs in again weekly) and test users added by hand in the console [S9, S10].
- **Production:** published once by the owner as the developer; no verification needed for `drive.file`; refresh tokens last until revoked or six months unused [S10]. If the app sits unused for more than six months, the person signs in again, and the app says so ("Zaloguj się ponownie do Google Drive").
- **If the app ever grew** past 100 users, brand verification (free on Google's side) would remove the screen [S8]. Not needed now.

## 5. Option comparison

| | 1. Drive for desktop (1b) | 2. Drive API, file + Picker | 2b. Drive API, folder | 3. `drive` scope | 4. appDataFolder |
|---|---|---|---|---|---|
| free | yes | yes | yes | no (CASA) | yes |
| setup inside the app | no | yes (one Cloud project by the developer) | yes | yes | - |
| invitation inside the app | no | yes | yes | yes | impossible |
| knows when it is offline | no | yes | yes | yes | - |
| knows which copy is newer | no | yes (revision id) | yes | yes | - |
| lock reliable | late | yes (file properties, small race) | yes | yes | - |
| data risk | medium-high | low | low | low | - |
| documented today | yes | yes, except "Shared with me" in the desktop Picker | folder access unclear | yes | - |
| size | S | L | L+ | L | - |

## 6. Sync as a per-profile choice

**Where the choice is made**
- **At creation:** the create-profile dialog gets one switch, "Synchronizuj przez Google Drive", off by default. On: after the profile is created, the sign-in opens (if this laptop is not signed in yet) and the first upload runs. If sign-in is cancelled, the profile stays local and nothing is lost.
- **Later:** in the profile's settings (Ustawienia, profile part), a "Synchronizacja" block: the switch, the Google account, "Zsynchronizowano <time>", "Zaproś osobę" and the list of people with access (with "Usuń dostęp").
- **Joining:** "Dołącz do wspólnego profilu" in the profile picker, next to "Nowy profil" and "Importuj" (section 3, invitation).

**Local profiles stay exactly as today**
- The sync code runs only for a registry entry that has a `sync` block. A local profile never loads tokens, never refreshes them and never calls Google, also at app start.
- The existing NBP rates and the updater check are not sync calls and are not changed by this (question 2).
- With `BBB_DATA_DIR` set (E2E, the owner's test app), sync is off unless a test fake is configured, so tests never reach Google. Only the owner's manual release check turns real sync on there, with `BBB_SYNC_TEST=1` (section 7).

**Registry entry (profiles.json)**
- A synced profile's entry gets an optional `sync` object; local profiles have none, so old registries read unchanged (`#[serde(default)]`):
  - `provider`: `google_drive`;
  - `file_id`: the Drive file id;
  - `owner`: true for the person who created the cloud copy (only they can invite or remove access);
  - `remote_revision`, `last_sync`, `local_dirty`, `offline_since`, `lock_lost` (section 3, "Comparing the copies").
- Tokens are not in the registry; they are per Windows user (Credential Manager), shared by all synced profiles of that user.
- Why the registry and not the profile database: the picker shows the sync state without opening each database, the state must survive the database file being replaced by a download, and an exported `.bbb` must not carry a link to someone's Drive.

**Local to synced**
- The local file stays the working copy, in the same folder, with the same id; nothing moves.
- A backup is made first (`-before-sync`). Then a `VACUUM INTO` copy is uploaded as a new Drive file, and the `sync` block is written.
- Local backups stay where they are and keep working as today (daily, before migrations, before downloads). They are not uploaded.

**Synced to local**
- **For the owner of the cloud copy:** "Wyłącz synchronizację". The app first syncs with the normal rules (download if the cloud is newer, with a backup; upload if local is newer; the later-sync rule or a set-aside if both; it needs the lock, so it waits while someone else holds a fresh one). Then it clears the lock and removes the `sync` block. The local file becomes the only working copy.
  - The cloud file is **not deleted** and other people keep access, but nobody can edit it any more through this owner's app. A second choice "Usuń też z Google Drive" deletes it after a confirmation, and the other people's apps then show "Profil nie jest już udostępniany" and keep their copy as a local profile.
- **For an invited person:** "Odłącz od wspólnego profilu". The same sync first, then the `sync` block is removed. The copy becomes a separate local profile with its own future; the shared profile continues without them. The app says this in one line in the confirmation.
- In both directions, local backups are untouched, and the profile keeps its id, so its backups folder stays its own.
- Switching back to synced later creates a **new** cloud file. It is never matched with the old one, so two histories can never be joined by accident.

**Other profile actions on a synced profile**
- **Delete on one laptop:** "Usuń profil" removes only this laptop's copy: the `-before-delete` backup is made as today, then the folder `profiles/<id>/` and the registry entry go. The app first releases the lock if this laptop holds it. The cloud file, its sharing and the other person are untouched; the other person's app sees no change. The confirmation says so in one line ("Kopia w Google Drive i dostęp innych osób zostają."). Deleting the cloud file is only the explicit choice of section 6, "Synced to local", for the file's owner.
- **Restore of a local backup:** a restore is a change like any other. It needs the lock (no restore in read-only mode), it replaces the local file as today (with `-before-restore`), and it sets `local_dirty`. With the lock held, the cloud cannot have moved on, so the next upload sends the restored copy as an ordinary change. If the cloud did move on (the lock was lost), the comparison table applies: an online session's restore is set aside and the cloud copy downloaded, with a notice; an offline restore follows the later-sync rule, with its `-replaced-cloud` backup and notices. Either way an old backup never replaces a newer cloud copy silently. The restore list shows the sync backups (`-before-download`, `-replaced-cloud`, `-unsent-local`, `-before-sync`) with their suffix, so the user can tell them apart.
- **Import of a `.bbb` exported from a synced profile:** creates a plain local profile with a new id and no `sync` block, exactly as today. The export itself carries no sync data (the `sync` block lives in the registry, not in the database). To share it, the user turns sync on for the new profile, which creates a new cloud file.

**The profile list**
- A synced profile's tile shows a small cloud icon. Its tooltip: "Synchronizowany przez Google Drive · <time>". Local tiles have no icon (fewer texts).
- States on the icon: synced; locked by someone else ("Otwarty przez Osobę B"); offline (icon crossed); changes waiting to be sent ("Zmiany czekają na wysłanie"). No extra lines under the tiles.

## 7. Planned pieces (for the later build)

| Area | Piece |
|---|---|
| Google project | Cloud project, Drive API and Picker API, External consent screen in Production, Desktop client; id and secret as CI secrets |
| Rust: auth | loopback listener on a random port, PKCE, code exchange, token refresh, Credential Manager storage, sign-out |
| Rust: Drive | `files.get` (metadata and `properties`), `files.create`, upload as a new revision, download, `permissions.create`/`list`/`delete`, `about.get` |
| Rust: sync | open/close hooks around `open_active` and `close_active`; lock with heartbeat; the minute upload tick; the reconnect cases A-C; the copy comparison with the later-sync rule; `bbb_replaced_*` and `bbb_schema` properties; `-before-download`, `-replaced-cloud`, `-unsent-local`, `-before-sync` backups; download reuses the restore's swap |
| Rust: read-only | a flag on `Active` plus `query_only`; every write refuses with `profile_read_only`; used only under a fresh foreign lock |
| Registry | the optional `sync` object; old files keep working |
| UI | create dialog switch; Synchronizacja block in settings; join flow in the picker; cloud icon states on tiles; offline bar; "someone is editing" bar and lock dialog; the two one-line replacement notices; PL and EN strings |
| Tests | Rust unit tests against a fake Drive (lock, stale takeover, each row of the comparison table, reconnect cases A-C, the schema guard, version mismatch); E2E with the fake under `BBB_DATA_DIR`; no real Google calls anywhere in tests |
| Docs | a new ADR (sync per profile through Google Drive), an amendment to ADR-0019 (registry `sync` block), `development.md` (CI secrets, the fake) |

### New dependencies (need the owner's approval; none is added now)

The project rule is no dependencies "for later". Today the app has `ureq` (HTTP, already used for NBP), `serde_json` and `rusqlite`, which cover the Drive calls themselves. Names and versions checked on docs.rs on 2026-12-21:

| Need | Crate | Proposal |
|---|---|---|
| token storage in the Windows credential store | `keyring` (4.2.0, https://docs.rs/keyring/latest/keyring/) | **add**. Its page says it stores secrets on Windows, macOS and Linux; the exact Windows backend of its `v1` mode is not named on the front page and is checked in the spike. The alternative, a token file in the app data dir, needs no crate but leaves a long-lived Google token readable by anything running as the user |
| PKCE verifier, the lock's device id | `getrandom` (0.4.4, https://docs.rs/getrandom/latest/getrandom/) | **add** (very small; uses `ProcessPrng` on Windows 10+). Often already in the tree through other crates |
| PKCE challenge (SHA-256) | `sha2` (0.11.3, https://docs.rs/sha2/latest/sha2/) | **add** (small) |
| OAuth flow | `oauth2` (5.0.0, https://docs.rs/oauth2/latest/oauth2/) | **do not add**. It supports PKCE and can use `ureq` instead of its default `reqwest`, but the flow for one provider is a handful of requests; written by hand over `ureq` it is short and has no extra surface |
| loopback listener | none | **do not add** a server crate: one `std::net::TcpListener` on `127.0.0.1:0` that reads one GET request and answers one page is enough |
| URL-safe base64 for PKCE | none | `profiles.rs` already has a hand-written base64; a URL-safe variant is a few lines |

So the proposal is three small crates (`keyring`, `getrandom`, `sha2`) and nothing for OAuth or the listener (question 16).

### Testing real sync before a release

- E2E and the owner's test app run with `BBB_DATA_DIR`, so sync is off there (section 6), and no agent ever makes a real Google call. Unit tests and E2E use a fake Drive.
- Real sync is tested by the owner only, before the release, on a release-candidate build from GitHub Actions (the only builds that contain the client id, section 2.5):
  - two test Google accounts of the owner's own (for example "test.a" and "test.b"), never the real accounts of Osoba A and Osoba B;
  - two Windows user accounts on one laptop, or the two laptops, so each side has its own app data and its own Credential Manager;
  - a test profile with invented data only.
- So that this does not touch the real profiles, the candidate runs with `BBB_DATA_DIR` pointing to a test folder plus one extra variable, `BBB_SYNC_TEST=1`, which allows sync under `BBB_DATA_DIR` (without it, sync stays off there). The updater stays off under `BBB_DATA_DIR`, as today.
- A short checklist for the owner goes into `docs/testing/` through the tester: create and share, join through the Picker, edit and close, open on the other side, offline open and edit, reconnect while the other side is editing (case C), two offline sessions with the later-sync replacement and both notices, stale lock takeover (pull the network cable or kill the app), a schema-version mismatch, turning sync off. Question 15.

## 8. Default decisions

1. Option 2, the Drive API with `drive.file`, a single shared file and the Picker for joining. Reason: the only option that meets every goal for free.
2. The working copy is always the local SQLite file; the cloud only holds whole snapshots. Reason: SQLite's rules (section 2.8) and no change to the rest of the app.
3. Published to Production, never Testing. Reason: 7-day tokens and hand-added test users in Testing.
4. The lock lives in the file's `properties`. Reason: with `drive.file` a separate lock file would be invisible to the other person.
5. Stale after 30 minutes without a heartbeat; either person may take over a stale lock, never a fresh one (owner: question 4).
6. Offline is editable, also when the profile is opened offline; the lock is taken when the connection returns (owner: question 3). Opening offline a local copy older than 3 days first shows a warning with the copy's date and "Edytuj mimo to" / "Tylko podgląd"; a younger copy shows only the bar (owner: question 18).
7. Two offline sessions: the later sync wins automatically, with a `-replaced-cloud` backup, Drive's revision history and a one-line notice to both people; no conflict screen, no merge (owner's rule of question 3; the safeguards confirmed by the owner on 2026-12-21).
8. On reconnect while someone else holds a fresh lock: read-only on the own copy, changes kept, sent with the later-sync rule after the other person closes (owner: question 17).
9. Unsent changes of a session that crashed online, whose lock was then taken over, are set aside (`-unsent-local`) and the cloud copy is downloaded. Reason: a minute of a dead session must not replace the taker's work.
10. Read-only only under a fresh foreign lock while online, or when the user picks "Tylko podgląd" for an old offline copy.
11. Upload every minute while there are changes, on close and on exit (owner: question 5). No `keepForever`: local backups are the history; Drive's short revision history is a bonus.
12. Every download, replacement, set-aside and switch is preceded by a local backup with its own suffix. An app never uploads over a cloud copy with a newer schema.
13. Sync is per profile, off by default; local profiles make no sync calls (owner: questions 2 and 10).
14. Turning sync off never deletes the cloud copy unless explicitly chosen; turning it on again makes a new cloud file (owner: questions 8 and 9).
15. Client id and secret out of git, injected at release build time; agents never see or handle them (owner: question 13).
16. Lock times are Google's server times (HTTP `Date` header); the local clock never decides whether a lock is stale.
17. Read-only of the cloud copy opens a temporary migrated copy, with writes refused at the connection; every automatic write is skipped or kept in memory (section 3, "Read-only mode").
18. Deleting a synced profile, restoring a backup and importing a `.bbb` never touch the cloud file silently (section 6).
19. Three small new crates: `keyring`, `getrandom`, `sha2`; no `oauth2` (owner: question 16).

## 9. Build order (later phase)

1. **Spike (no app code merged):** with a private test project and two test accounts, confirm that the desktop Picker shows "Shared with me" and that picking the shared file gives `drive.file` access to Osoba B's client; confirm that writing `properties` adds no content revision; check whether a `properties` write updates `modifiedTime` (if yes, it can replace the `Date` header as the lock clock); confirm who-am-I without extra scopes; confirm the Windows backend of `keyring`. The spike is run by the owner with the owner's own test project and test accounts; agents prepare the steps but make no Google calls. If the Picker step fails, switch to option 2b and repeat.
2. ADR and the ADR-0019 amendment.
3. Registry `sync` block and read-only mode (useful and testable without Google).
4. Auth and Drive client with a fake for tests.
5. Lock, open/close sync, the minute upload, offline editing, the reconnect cases, the later-sync rule and its notices.
6. Settings block, create switch, join flow, picker icons.
7. E2E with the fake; then the owner's real test on two laptops.

## 10. Sources

- [S1] Choose Google Drive API scopes: https://developers.google.com/workspace/drive/api/guides/api-specific-auth
- [S2] About authentication and authorization (Drive): https://developers.google.com/workspace/drive/api/guides/about-auth
- [S3] Google Picker overview: https://developers.google.com/workspace/drive/picker/guides/overview
- [S4] Google Picker for desktop and mobile apps: https://developers.google.com/workspace/drive/picker/guides/overview-desktop
- [S5] Restricted scopes: https://support.google.com/cloud/answer/13464325
- [S6] Security assessment (CASA): https://support.google.com/cloud/answer/13465431
- [S7] Unverified apps: https://support.google.com/cloud/answer/7454865
- [S8] OAuth App Verification Help Center: https://support.google.com/cloud/answer/13463073
- [S9] When is verification not needed: https://support.google.com/cloud/answer/13464323
- [S10] Using OAuth 2.0 to access Google APIs (refresh token expiration, installed apps): https://developers.google.com/identity/protocols/oauth2
- [S11] OAuth 2.0 for iOS and desktop apps (public clients, PKCE, loopback): https://developers.google.com/identity/protocols/oauth2/native-app
- [S12] Drive API v3 Files resource: https://developers.google.com/workspace/drive/api/reference/rest/v3/files
- [S13] Manage file revisions: https://developers.google.com/workspace/drive/api/guides/manage-revisions
- [S14] Store application-specific data (appDataFolder): https://developers.google.com/workspace/drive/api/guides/appdata
- [S15] SQLite over a network: https://www.sqlite.org/useovernet.html
- [S16] SQLite write-ahead logging: https://www.sqlite.org/wal.html
- [S17] Use Google Drive for desktop: https://support.google.com/drive/answer/10838124

Checked on 2026-12-21.

## 11. Recommendation

Build option 2: the app signs in to Google Drive itself (installed-app OAuth with PKCE and a loopback redirect, `drive.file` only, published to Production), keeps the working copy as a local SQLite file, and syncs whole snapshots of one Drive file per synced profile, with the lock in the file's properties, offline editing, uploads every minute, and the owner's later-sync rule (with a backup and a notice) when two copies diverge. It is the only option that is free, needs no manual setup or invitation outside the app, and can always tell the user whether they are offline and which copy is newer. Drive for desktop is simpler to code but fails the owner's goals on setup, invitation and offline clarity, the broad `drive` scope is not free, and appDataFolder cannot be shared. Before any build, a one-day spike must confirm that the desktop Picker lets Osoba B pick the file Osoba A shared; if it does not, the folder variant (2b) is the fallback.

## 12. Questions for the owner

**Odpowiedzi właściciela 2026-12-21**
- Przyjęte zgodnie z propozycją: 1, 2, 4, 6-16 (pytanie 6 o ekran konfliktu jest już nieaktualne — patrz pytanie 3).
- Pytanie 3, inaczej niż w propozycji: edycja działa bez internetu, także gdy profil został otwarty bez internetu; zmiany idą do chmury później. Gdy dwie osoby edytowały w tym samym czasie, wygrywa ta, która synchronizuje się później — z kopią zastąpionej wersji w kopiach zapasowych, w historii Google Drive i z jednolinijkowym komunikatem (propozycja testera, potwierdzona przez właściciela 2026-12-21). Bez ekranu konfliktu.
- Pytanie 5, inaczej niż w propozycji: wysyłka co minutę, gdy są zmiany, oraz przy zamknięciu i wyjściu. Historia wersji w Google Drive będzie przez to krótka; za historię odpowiadają kopie zapasowe na obu laptopach (bez `keepForever`).
- Pytania 17 i 18: przyjęte zgodnie z propozycją (2026-12-21). Po powrocie sieci, gdy ktoś inny edytuje, aplikacja czeka w trybie tylko do podglądu, a potem wygrywa późniejsza synchronizacja; kopia starsza niż 3 dni otwierana bez internetu daje ostrzeżenie z wyborem „Edytuj mimo to” / „Tylko podgląd”.
- Wszystkie pytania mają odpowiedź; nic nie zostaje otwarte.

1. **Jednorazowa konfiguracja Google Cloud.** Projekt Google Cloud (klient OAuth, włączenie Drive API i Picker API, publikacja w trybie Production) musi raz założyć właściciel jako twórca aplikacji, w konsoli Google, poza aplikacją. Użytkownicy nigdy tego nie widzą. Można to rozumieć jako „praca ręczna właściciela” (zakazana) albo jako jednorazowy krok programisty przed wydaniem. Proponuję: to drugie — akceptujesz ten jeden krok? - tak.
2. **„Bez żadnych połączeń sieciowych” dla profili lokalnych.** Czy chodzi tylko o połączenia synchronizacji (Google), czy też o pobieranie kursów NBP i sprawdzanie aktualizacji, które działają już dziś? Proponuję: tylko synchronizacja; NBP i aktualizacje zostają jak teraz. - tak.
3. **Praca bez internetu.** Przy otwieraniu profilu bez sieci aplikacja pokazuje ostatnią kopię tylko do podglądu. Jeśli sieć zniknie w trakcie pracy, a profil jest otwarty na tym komputerze, można dalej edytować i wysłać zmiany później — czy wolisz, żeby wtedy też przechodziła w tryb tylko do podglądu? Proponuję: edycja dalej, wysyłka po powrocie sieci. - wolałabym żeby w trybie offline móc edytować i później żeby się wysłało dopiero na chmurę. Konfliktów z inną osobą która w tym samym czasie offline by edytowała ten sam profil nie zakładam, dobrze by było wtedy jakoś to obsłużyć bez konfliktów (np. osoba która później się synchronizuje nadpisuje pracę tej wcześniejszej).
4. **Przejęcie po awarii.** Jeśli laptop Osoby A się zawiesi z otwartym profilem, Osoba B może przejąć edycję, gdy od ostatniego „znaku życia” minęło ponad 30 minut. Czy 30 minut to dobry czas? I czy przejąć może każda z osób, czy tylko właściciel? Proponuję: 30 minut, każda z osób, zawsze z potwierdzeniem. - ok
5. **Kiedy wysyłać zmiany.** Tylko przy zamknięciu profilu, czy też w trakcie pracy? Proponuję: przy zamknięciu, przy wyjściu z aplikacji i po 2 minutach bez zmian. - chciałabym też w trakcie pracy żeby nie zniknęło, np. co minutę.
6. **Konflikt.** Gdy obie kopie się zmieniły, aplikacja pokazuje obie (czas, autor, liczba transakcji) i pyta, którą zachować; druga trafia do kopii zapasowych. Nic nie jest łączone. Czy to wystarczy, czy chcesz w tym oknie widzieć więcej (np. listę ostatnich transakcji z obu kopii)? Proponuję: tylko czas, autor i liczba transakcji. - ok 
7. **Kto może zapraszać i usuwać dostęp.** Tylko osoba, która włączyła synchronizację (plik jest na jej Dysku), czy każda osoba z dostępem? Proponuję: tylko właściciel pliku. - tylko właściciel
8. **Wyłączenie synchronizacji przez właściciela.** Czy plik w Google Drive ma zostać, czy zostać usunięty? Proponuję: zostaje, a usunięcie jest osobną opcją z potwierdzeniem. - ok 
9. **Ponowne włączenie synchronizacji.** Profil, który przestał być synchronizowany, po ponownym włączeniu dostaje nowy plik w chmurze, a nie wraca do starego (żeby nie pomieszać dwóch historii). Czy tak może być? Proponuję: tak, zawsze nowy plik. - ok 
10. **Wybór przy tworzeniu profilu.** Przełącznik „Synchronizuj przez Google Drive” w oknie tworzenia profilu, domyślnie wyłączony, i ten sam przełącznik później w ustawieniach profilu. Czy domyślnie ma być wyłączony? Proponuję: wyłączony. - ok 
11. **Oznaczenie na liście profili.** Mała ikona chmury na kafelku profilu synchronizowanego, z podpowiedzią po najechaniu (czas synchronizacji, kto ma otwarty profil, brak sieci). Bez dodatkowych linii tekstu. Czy to wystarczy? Proponuję: tak. - ok 
12. **Nazwa pliku w Google Drive.** „Bad Boy Budget - <nazwa profilu>.bbb” w „Mój dysk” Osoby A. Czy po zmianie nazwy profilu plik w chmurze też ma zmienić nazwę? Proponuję: tak, automatycznie. - ok 
13. **Klucze klienta Google.** Google uznaje identyfikator i „sekret” aplikacji desktopowej za niepoufne, więc mogłyby być w publicznym repozytorium. Proponuję mimo to trzymać je w sekretach GitHub Actions i wstawiać przy budowaniu wydania (jak klucz podpisu aktualizacji); wersje bez nich mają synchronizację wyłączoną. Agenci nigdy ich nie widzą ani nie dotykają — wpisujesz je osobiście w GitHub Actions, tak jak klucz podpisu. Zgoda? - ok 
14. **Różne wersje aplikacji na dwóch laptopach.** Jeśli nowsza wersja zaktualizuje bazę, starsza nie otworzy profilu i poprosi o aktualizację (jedno kliknięcie). Czy to akceptowalne, czy aplikacja ma przy synchronizowanym profilu aktualizować się wcześniej, sama? Proponuję: komunikat z przyciskiem aktualizacji, bez wymuszania. - ok 
15. **Testowanie prawdziwej synchronizacji.** Testy automatyczne i Twoja aplikacja testowa działają z `BBB_DATA_DIR`, więc synchronizacja jest tam wyłączona, a agenci nie łączą się z Google. Prawdziwą synchronizację przed wydaniem testujesz osobiście: wersja kandydująca z GitHub Actions, uruchomiona z `BBB_DATA_DIR` i dodatkową zmienną `BBB_SYNC_TEST=1`, na dwóch kontach Windows (albo dwóch laptopach), z dwoma Twoimi testowymi kontami Google i profilem z wymyślonymi danymi, według krótkiej listy kroków od testera. Można to też rozumieć jako test na prawdziwych kontach i prawdziwym profilu. Proponuję: tylko konta testowe i profil testowy; prawdziwe konta dopiero po wydaniu. - o k
16. **Nowe biblioteki (crates).** Synchronizacja potrzebuje trzech małych bibliotek: `keyring` (przechowanie tokenu Google w menedżerze poświadczeń Windows), `getrandom` (losowe wartości do logowania i identyfikator urządzenia) i `sha2` (skrót wymagany przy logowaniu PKCE). Logowanie OAuth i odbiór odpowiedzi z przeglądarki można napisać w aplikacji na istniejącym `ureq`, bez `oauth2` i bez serwera HTTP. Bez `keyring` token leżałby w zwykłym pliku. Proponuję: zgoda na te trzy, bez `oauth2`. - ok
17. **Powrót sieci, gdy ktoś inny właśnie edytuje.** Osoba A pracowała bez internetu. Gdy sieć wraca, Osoba B ma akurat profil otwarty i edytuje go online. Są dwie możliwości: (a) aplikacja Osoby A czeka w trybie tylko do podglądu (zmiany offline są bezpieczne na laptopie), a gdy Osoba B zamknie profil, zmiany Osoby A zastępują pracę Osoby B — dokładnie według zasady „później synchronizowany wygrywa”, z kopią zapasową i komunikatem; (b) wygrywa osoba, która pracuje online: zmiany offline Osoby A trafiają do kopii zapasowych, a Osoba A dostaje aktualną kopię z chmury i komunikat. Proponuję: (a), bo tak brzmi przyjęta zasada. Odpowiedź: przyjęte (2026-12-21).
18. **Otwieranie bez internetu bardzo starej kopii.** Jeśli ktoś długo nie otwierał profilu na swoim laptopie (np. tydzień) i otworzy go bez internetu, edytuje kopię sprzed tygodnia — a po powrocie sieci zastąpi nią cały tydzień pracy drugiej osoby (z kopią zapasową i komunikatem). Czy przy otwieraniu bez internetu kopii starszej niż np. 3 dni aplikacja ma wyraźnie ostrzec i zaproponować tylko podgląd? Proponuję: tak — ostrzeżenie z datą kopii i dwoma przyciskami „Edytuj mimo to” i „Tylko podgląd”; dla kopii młodszych niż 3 dni bez ostrzeżenia, tylko zwykły pasek. Odpowiedź: przyjęte (2026-12-21).
