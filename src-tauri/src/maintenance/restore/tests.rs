use super::*;
use crate::bank_import::tests::household::{Household, category, main_line};
use crate::db::upgrade_tests::{foreign_keys_on, schema, snapshot, version, version_ten, version_two};
use crate::maintenance::write_backup;
use rusqlite::params;
use std::time::Duration;

const CHOSEN: &str = "backup-2020-01-01-080000.db";

pub(crate) fn restored(profile: Active, source: &Path, dir: &Path) -> Connection {
    let mut active = Some(profile);
    restore_file(&mut active, source, dir, replace_file, db::open_upgraded).unwrap();
    active.unwrap().conn
}

type State = (Vec<(String, String, String, Option<String>)>, Vec<(String, Vec<Vec<rusqlite::types::Value>>)>);

fn state(conn: &Connection) -> State {
    (schema(conn), snapshot(conn))
}

fn opened_state(path: &Path) -> State {
    let conn = db::open_profile(path, None).unwrap();
    assert!(foreign_keys_on(&conn));
    state(&conn)
}

fn names(dir: &Path) -> Vec<String> {
    let mut found: Vec<String> = fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    found.sort();
    found
}

fn copy_files(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for name in names(from) {
        fs::copy(from.join(&name), to.join(&name)).unwrap();
    }
}

fn no_replacement(_: &Path, _: &Path) -> Res<()> {
    panic!("the profile must not be replaced")
}

fn blocked_replacement(_: &Path, _: &Path) -> Res<()> {
    Err("replace_failed|blocked".into())
}

fn blocked_open(_: &Path) -> Res<Connection> {
    Err("blocked|twice".into())
}

struct Home {
    house: Household,
    path: PathBuf,
    backups: PathBuf,
    import: u64,
    undo: u64,
    before: State,
}

impl Home {
    fn new(name: &str) -> Home {
        let house = Household::new(&format!("restore-{name}"));
        house.purchase(house.main, "2030-02-03", &[700]);
        let (deleted, _) = house.purchase(house.main, "2030-02-04", &[800, 900]);
        let undo = house.delete_transaction(deleted);
        let import = house.pekao(&[main_line("10", "-12,00", "Shop")]);
        assert_eq!(house.with(|conn| conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |r| r.get::<_, i64>(0)).unwrap()), 0);
        house.run("INSERT INTO settings (key, value) VALUES ('test_note', 'only in the write-ahead log')");
        house.with(|conn| conn.busy_timeout(Duration::ZERO)).unwrap();
        let path = house.db.active.lock().unwrap().as_ref().unwrap().path.clone();
        let backups = backup_folder_in(&house.root, &house.profile()).unwrap();
        let before = house.with(|conn| state(conn));
        let home = Home { house, path, backups, import, undo, before };
        assert!(may_have_data(&side_file(&home.path, "-wal")));
        home
    }

    fn folder(&self) -> &Path {
        self.path.parent().unwrap()
    }

    fn chosen(&self) -> PathBuf {
        self.backups.join(CHOSEN)
    }

    fn restore(&self) -> Res<()> {
        restore_active(&self.house.db, &self.house.root, CHOSEN)
    }

    fn restore_with(&self, replace: impl FnOnce(&Path, &Path) -> Res<()>, open: impl FnOnce(&Path) -> Res<Connection>) -> Res<()> {
        restore_with(&self.house.db, &self.house.root, CHOSEN, replace, open)
    }

    fn current_backup(&self) -> PathBuf {
        let found: Vec<String> = names(&self.backups).into_iter().filter(|name| name.ends_with("-before-restore.db")).collect();
        assert_eq!(found.len(), 1);
        self.backups.join(&found[0])
    }

    fn reopen(&self) {
        let profile = names(&self.house.db.base.join("profiles"));
        assert_eq!(profile.len(), 1);
        profiles::open_active(&self.house.db, &self.house.root, &profile[0]).unwrap();
    }

    fn assert_no_temporary_files(&self) {
        assert!(names(self.folder()).iter().all(|name| !name.contains("restore")), "{:?}", names(self.folder()));
    }

    fn assert_saves(&self) {
        let count = |conn: &mut Connection| conn.query_row("SELECT COUNT(*) FROM goals", [], |r| r.get::<_, i64>(0)).unwrap();
        let goals = self.house.with(count);
        self.house.run("INSERT INTO goals (name, target_amount) VALUES ('Saved after the restore', 1)");
        let saved = self.house.with(|conn| state(conn));
        profiles::close_active(&self.house.db).unwrap();
        self.reopen();
        assert_eq!(self.house.with(|conn| state(conn)), saved);
        assert_eq!(self.house.with(count), goals + 1);
    }

    fn assert_not_restored(&self) {
        self.assert_no_temporary_files();
        self.house.with(|conn| {
            assert_eq!(state(conn), self.before);
            assert!(foreign_keys_on(conn));
            assert!(conn.execute("INSERT INTO goals (name, target_amount, account_id) VALUES ('Lost', 1, 999)", []).is_err());
        });
        assert!(self.house.view(self.import).is_ok());
        assert_eq!(self.house.undo_deletion(self.undo).unwrap(), "transaction");
        let saved = self.house.decide(self.import, &[category(0, self.house.food)]).unwrap();
        assert_eq!(saved.expenses, 1);
        assert_eq!(self.house.number("SELECT COUNT(*) FROM transactions"), 3);
        self.assert_saves();
    }

    fn assert_profile_closed(&self, error: &str, code: &str) {
        let backup = self.current_backup();
        assert_eq!(state(&Connection::open(&backup).unwrap()), self.before);
        assert!(error.starts_with(&format!("{code}|{}|", backup.display())), "{error}");
        assert!(self.house.db.active.lock().unwrap().is_none());
        assert_eq!(self.house.view(self.import).unwrap_err(), "no_profile");
        let profile = self.folder().file_name().unwrap().to_string_lossy();
        assert!(self.house.db.import.lock().unwrap().get(&profile, self.import).is_err());
        let mut unused = Connection::open_in_memory().unwrap();
        assert_eq!(self.house.db.undo.lock().unwrap().undo(&mut unused, &profile, self.undo).unwrap_err(), "undo_expired");
        self.assert_no_temporary_files();
    }

    fn assert_undo_and_import_cleared(&self) {
        assert_eq!(self.house.undo_deletion(self.undo).unwrap_err(), "undo_expired");
        assert_eq!(self.house.view(self.import).unwrap_err(), "import_expired");
    }
}

fn block_backup_names(home: &Home, suffix: &str) {
    home.house.with(|conn| {
        for second in 0..120 {
            let stamp: String =
                conn.query_row("SELECT strftime('%Y-%m-%d-%H%M%S', 'now', 'localtime', ?1 || ' seconds')", params![second], |r| r.get(0)).unwrap();
            fs::write(home.backups.join(format!("backup-{stamp}{suffix}.db")), "taken").unwrap();
        }
    });
}

fn write_current_version(path: &Path) {
    drop(version_ten(path));
    drop(db::open_profile(path, None).unwrap());
}

fn change(path: &Path, sql: &str) {
    Connection::open(path).unwrap().execute_batch(sql).unwrap();
}

fn damage_page_of(path: &Path, table: &str) {
    let conn = Connection::open(path).unwrap();
    let size: i64 = conn.query_row("PRAGMA page_size", [], |r| r.get(0)).unwrap();
    let page: i64 = conn.query_row("SELECT rootpage FROM sqlite_master WHERE name = ?1", params![table], |r| r.get(0)).unwrap();
    drop(conn);
    let mut bytes = fs::read(path).unwrap();
    bytes[((page - 1) * size) as usize..(page * size) as usize].fill(0xa5);
    fs::write(path, bytes).unwrap();
}

#[test]
fn a_backup_that_cannot_be_used_changes_nothing() {
    type Write = fn(&Path);
    let cases: [(&str, Write, &str); 12] = [
        ("text", |path| fs::write(path, "not a database ".repeat(1000)).unwrap(), "backup_invalid"),
        ("empty", |path| fs::write(path, "").unwrap(), "backup_invalid"),
        ("other-app", |path| change(path, "CREATE TABLE notes (text TEXT); PRAGMA user_version = 3;"), "backup_invalid"),
        (
            "damaged-page",
            |path| {
                write_current_version(path);
                damage_page_of(path, "transactions");
            },
            "backup_invalid",
        ),
        (
            "damaged-index",
            |path| {
                write_current_version(path);
                damage_page_of(path, "idx_transactions_date");
            },
            "backup_invalid",
        ),
        (
            "cut",
            |path| {
                write_current_version(path);
                File::options().write(true).open(path).unwrap().set_len(8192).unwrap();
            },
            "backup_invalid",
        ),
        (
            "newer",
            |path| {
                write_current_version(path);
                change(path, &format!("PRAGMA user_version = {};", db::schema_version() + 1));
            },
            "backup_too_new",
        ),
        (
            "update-ten",
            |path| {
                drop(version_ten(path));
                change(path, "CREATE TABLE accounts_new (id INTEGER);");
            },
            "migration_failed|",
        ),
        (
            "update-two",
            |path| {
                drop(version_two(path));
                change(path, "CREATE TABLE accounts_new (id INTEGER);");
            },
            "migration_failed|",
        ),
        (
            "custom-folder",
            |path| {
                write_current_version(path);
                change(
                    path,
                    "INSERT INTO settings VALUES ('backup_dir', 'somewhere');
                     CREATE TRIGGER kept BEFORE DELETE ON settings BEGIN SELECT RAISE(ABORT, 'kept'); END;",
                );
            },
            "kept",
        ),
        (
            "defaults",
            |path| {
                write_current_version(path);
                change(path, "CREATE TRIGGER full BEFORE INSERT ON settings BEGIN SELECT RAISE(ABORT, 'full'); END;");
            },
            "full",
        ),
        (
            "unfinished",
            |path| {
                write_current_version(path);
                fs::write(side_file(path, "-journal"), "unfinished").unwrap();
            },
            "backup_unfinished",
        ),
    ];
    for (name, write, reason) in cases {
        let home = Home::new(name);
        write(&home.chosen());
        let bytes = fs::read(home.chosen()).unwrap();
        let error = home.restore_with(no_replacement, |_| panic!("the profile must stay open")).unwrap_err();
        assert!(error.starts_with(&format!("restore_failed|{reason}")), "{name}: {error}");
        assert_eq!(fs::read(home.chosen()).unwrap(), bytes, "{name}");
        assert_eq!(state(&Connection::open(home.current_backup()).unwrap()), home.before, "{name}");
        home.assert_not_restored();
    }
}

#[test]
fn a_backup_with_its_own_write_ahead_log_is_refused_and_not_changed() {
    let home = Home::new("source-wal");
    drop(version_ten(&home.chosen()));
    let other = Connection::open(home.chosen()).unwrap();
    other.execute_batch("UPDATE accounts SET notes = 'only in the log'").unwrap();
    let files = || ["", "-wal"].map(|suffix| fs::read(side_file(&home.chosen(), suffix)).unwrap());
    let bytes = files();
    assert!(!bytes[1].is_empty());
    assert_eq!(home.restore().unwrap_err(), "restore_failed|backup_unfinished");
    assert_eq!(files(), bytes);
    home.assert_not_restored();
    drop(other);
}

#[test]
fn a_failed_backup_stops_the_restore() {
    let home = Home::new("current-backup");
    drop(version_ten(&home.chosen()));
    block_backup_names(&home, "-before-restore");
    let files = names(&home.backups);
    let error = home.restore_with(no_replacement, blocked_open).unwrap_err();
    assert!(error.starts_with("restore_failed|current_backup_failed|"), "{error}");
    assert_eq!(names(&home.backups), files);
    home.assert_not_restored();

    let home = Home::new("update-backup");
    drop(version_ten(&home.chosen()));
    block_backup_names(&home, "-before-0011");
    let error = home.restore_with(no_replacement, blocked_open).unwrap_err();
    assert!(error.starts_with("restore_failed|migration_backup_failed|"), "{error}");
    home.assert_not_restored();
}

#[cfg(windows)]
fn unreadable(path: &Path) -> File {
    use std::os::windows::fs::OpenOptionsExt;
    File::options().read(true).share_mode(0).open(path).unwrap()
}

#[cfg(unix)]
fn unreadable(path: &Path) -> File {
    use std::os::unix::fs::PermissionsExt;
    let file = File::open(path).unwrap();
    file.set_permissions(fs::Permissions::from_mode(0)).unwrap();
    file
}

#[test]
fn a_failed_copy_changes_nothing() {
    let home = Home::new("unreadable");
    write_current_version(&home.chosen());
    let file = unreadable(&home.chosen());
    let error = home.restore_with(no_replacement, blocked_open).unwrap_err();
    drop(file);
    assert!(error.starts_with("restore_failed|copy_failed|"), "{error}");
    home.assert_not_restored();

    let taken = home.house.root.join("taken");
    fs::write(&taken, "kept").unwrap();
    assert!(copy_to_new_file(&home.path, &taken).is_err());
    assert_eq!(fs::read(&taken).unwrap(), b"kept");
}

#[test]
fn a_wrong_name_is_refused_before_anything_else() {
    let home = Home::new("names");
    let other = profiles::create(&home.house.db.base, "Jan", "odi-blue", "pl", None).unwrap().id;
    let other_backups = backup_folder_in(&home.house.root, &other).unwrap();
    write_current_version(&other_backups.join(CHOSEN));
    write_current_version(&home.backups.join("notes.db"));
    fs::write(home.folder().join("budget.db.restore-1"), "left").unwrap();
    let files = (names(&home.backups), names(home.folder()));
    for name in [CHOSEN, "notes.db", &format!("../{other}/{CHOSEN}"), &format!("..\\{other}\\{CHOSEN}"), ""] {
        assert_eq!(restore_active(&home.house.db, &home.house.root, name).unwrap_err(), "not_found", "{name}");
        assert_eq!((names(&home.backups), names(home.folder())), files);
    }
    fs::remove_file(home.folder().join("budget.db.restore-1")).unwrap();
    assert_eq!(home.house.with(|conn| state(conn)), home.before);
    assert!(home.house.view(home.import).is_ok());
    home.house.undo_deletion(home.undo).unwrap();
    profiles::close_active(&home.house.db).unwrap();
    assert_eq!(home.restore().unwrap_err(), "no_profile");
}

#[test]
fn another_connection_to_the_profile_stops_the_restore() {
    let home = Home::new("reader");
    write_current_version(&home.chosen());
    let reader = Connection::open(&home.path).unwrap();
    reader.execute_batch("BEGIN; SELECT COUNT(*) FROM accounts;").unwrap();
    home.house.run("INSERT INTO settings (key, value) VALUES ('newer_than_the_reader', '1'); DELETE FROM settings WHERE key = 'newer_than_the_reader';");
    assert_eq!(home.restore_with(no_replacement, blocked_open).unwrap_err(), "restore_failed|file_in_use");
    drop(reader);
    home.assert_not_restored();

    let home = Home::new("idle");
    write_current_version(&home.chosen());
    let idle = Connection::open(&home.path).unwrap();
    assert_eq!(snapshot(&idle), home.before.1);
    assert_eq!(home.restore().unwrap_err(), "restore_failed|file_in_use");
    assert_eq!(snapshot(&idle), home.before.1);
    drop(idle);
    home.assert_not_restored();
}

#[test]
fn another_connection_to_the_temporary_file_is_noticed() {
    let home = Home::new("temporary");
    for in_transaction in [true, false] {
        let path = home.house.root.join(format!("copy-{in_transaction}.db"));
        let conn = version_ten(&path);
        conn.busy_timeout(Duration::ZERO).unwrap();
        let reader = Connection::open(&path).unwrap();
        reader.execute_batch("BEGIN; SELECT COUNT(*) FROM accounts;").unwrap();
        conn.execute_batch("UPDATE accounts SET notes = 'changed'").unwrap();
        if !in_transaction {
            reader.execute_batch("COMMIT").unwrap();
        }
        assert_eq!(close_complete_file(conn, &path).unwrap_err(), FILE_IN_USE);
    }
}

#[test]
fn a_failed_replacement_opens_the_old_file_again() {
    let home = Home::new("replacement");
    write_current_version(&home.chosen());
    let error = home.restore_with(blocked_replacement, db::open_upgraded).unwrap_err();
    assert_eq!(error, "restore_failed|replace_failed|blocked");
    assert_eq!(state(&Connection::open(home.current_backup()).unwrap()), home.before);
    home.assert_not_restored();

    let target = home.house.root.join("folder");
    fs::create_dir_all(target.join("kept")).unwrap();
    let temporary = home.house.root.join("temporary");
    fs::write(&temporary, "new").unwrap();
    let error = replace_file(&temporary, &target).unwrap_err();
    assert!(error.starts_with("replace_failed|"), "{error}");
    assert!(target.join("kept").is_dir());
    assert_eq!(fs::read(&temporary).unwrap(), b"new");
}

#[cfg(windows)]
#[test]
fn a_profile_file_held_by_another_program_is_not_replaced() {
    use std::os::windows::fs::OpenOptionsExt;
    const SHARE_READ_AND_WRITE: u32 = 3;
    let home = Home::new("held");
    write_current_version(&home.chosen());
    let held = File::options().read(true).share_mode(SHARE_READ_AND_WRITE).open(&home.path).unwrap();
    let error = home.restore().unwrap_err();
    assert!(error.starts_with("restore_failed|replace_failed|"), "{error}");
    drop(held);
    home.assert_not_restored();
}

#[test]
fn a_restored_file_that_cannot_be_opened_closes_the_profile() {
    type Break = fn(&Path);
    let cases: [(&str, Break, Break); 3] = [
        ("missing", |path| fs::rename(path, path.with_extension("kept")).unwrap(), |path| {
            assert!(!path.exists());
            fs::rename(path.with_extension("kept"), path).unwrap();
        }),
        (
            "emptied",
            |path| {
                fs::copy(path, path.with_extension("kept")).unwrap();
                fs::write(path, "").unwrap();
            },
            |path| {
                assert_eq!(fs::metadata(path).unwrap().len(), 0);
                fs::rename(path.with_extension("kept"), path).unwrap();
            },
        ),
        ("read-only", |path| set_read_only(path, true), make_writable_with_side_files),
    ];
    for (name, break_file, repair) in cases {
        let home = Home::new(&format!("new-{name}"));
        drop(version_ten(&home.chosen()));
        let reference = home.house.root.join("reference.db");
        fs::copy(home.chosen(), &reference).unwrap();
        let replace = |temporary: &Path, path: &Path| replace_file(temporary, path).map(|_| break_file(path));
        let error = home.restore_with(replace, db::open_upgraded).unwrap_err();
        home.assert_profile_closed(&error, "restore_not_opened");
        repair(&home.path);
        home.reopen();
        assert_eq!(home.house.with(|conn| state(conn)), opened_state(&reference), "{name}");
        home.assert_undo_and_import_cleared();
        home.assert_saves();
    }
}

fn make_writable_with_side_files(path: &Path) {
    set_read_only(path, false);
    for suffix in ["-wal", "-shm"] {
        let side = PathBuf::from(format!("{}{suffix}", path.display()));
        if side.exists() {
            set_read_only(&side, false);
        }
    }
}

fn set_read_only(path: &Path, read_only: bool) {
    let mut permissions = fs::metadata(path).unwrap().permissions();
    #[cfg(windows)]
    permissions.set_readonly(read_only);
    #[cfg(unix)]
    std::os::unix::fs::PermissionsExt::set_mode(&mut permissions, if read_only { 0o444 } else { 0o644 });
    fs::set_permissions(path, permissions).unwrap();
}

#[test]
fn an_old_file_that_cannot_be_opened_again_closes_the_profile() {
    let home = Home::new("old-blocked");
    write_current_version(&home.chosen());
    let error = home.restore_with(blocked_replacement, blocked_open).unwrap_err();
    assert!(error.ends_with("|blocked|twice"), "{error}");
    home.assert_profile_closed(&error, "restore_profile_closed");
    home.reopen();
    assert_eq!(home.house.with(|conn| state(conn)), home.before);
    home.assert_undo_and_import_cleared();
    home.assert_saves();

    let home = Home::new("old-missing");
    write_current_version(&home.chosen());
    let moved = home.house.root.join("moved.db");
    let move_away = |_: &Path, path: &Path| {
        fs::rename(path, &moved).unwrap();
        blocked_replacement(path, path)
    };
    let error = home.restore_with(move_away, db::open_upgraded).unwrap_err();
    home.assert_profile_closed(&error, "restore_profile_closed");
    assert!(!home.path.exists());
    fs::rename(&moved, &home.path).unwrap();
    home.reopen();
    assert_eq!(home.house.with(|conn| state(conn)), home.before);
}

#[test]
fn only_a_file_of_this_version_is_opened_again() {
    let home = Home::new("version");
    let path = home.house.root.join("ten.db");
    drop(version_ten(&path));
    assert!(db::open_upgraded(&path).is_err());
    assert_eq!(version(&Connection::open(&path).unwrap()), 10);
    fs::write(&path, "not a database ".repeat(1000)).unwrap();
    assert!(db::open_upgraded(&path).is_err());
}

#[test]
fn no_command_can_use_a_connection_during_the_replacement() {
    let home = Home::new("locks");
    write_current_version(&home.chosen());
    let locked = || {
        let state = &home.house.db;
        assert!(state.active.try_lock().is_err() && state.import.try_lock().is_err() && state.undo.try_lock().is_err());
    };
    let replace = |temporary: &Path, path: &Path| {
        locked();
        assert!(SIDE_FILES.iter().all(|suffix| !side_file(path, suffix).exists()));
        assert!(SIDE_FILES.iter().all(|suffix| !side_file(temporary, suffix).exists()));
        replace_file(temporary, path)
    };
    let open = |path: &Path| {
        locked();
        db::open_upgraded(path)
    };
    home.restore_with(replace, open).unwrap();
    home.assert_undo_and_import_cleared();
}

fn log_of_another_change(source: &Path, folder: &Path) -> Vec<u8> {
    let path = folder.join("changed.db");
    fs::copy(source, &path).unwrap();
    let conn = db::open_upgraded(&path).unwrap();
    conn.execute_batch("UPDATE accounts SET notes = 'from a stale log'").unwrap();
    fs::read(side_file(&path, "-wal")).unwrap()
}

#[test]
fn a_stale_log_never_changes_the_restored_data() {
    let home = Home::new("stale");
    write_current_version(&home.chosen());
    let expected = opened_state(&home.chosen());
    let stale = log_of_another_change(&home.chosen(), &home.house.root);
    let control = home.house.root.join("control.db");
    fs::copy(home.chosen(), &control).unwrap();
    fs::write(side_file(&control, "-wal"), &stale).unwrap();
    assert_ne!(opened_state(&control), expected);

    let with_stale_log = |temporary: &Path, path: &Path| {
        let bytes = fs::read(path).unwrap();
        let log = side_file(path, "-wal");
        fs::write(&log, &stale).unwrap();
        let result = replace_file(temporary, path);
        assert_eq!(fs::read(path).unwrap(), bytes);
        assert_eq!(fs::read(&log).unwrap(), stale);
        fs::remove_file(log).unwrap();
        result
    };
    assert_eq!(home.restore_with(with_stale_log, db::open_upgraded).unwrap_err(), "restore_failed|file_in_use");
    home.assert_not_restored();

    for suffix in SIDE_FILES {
        let path = home.house.root.join("target.db");
        fs::write(&path, "old").unwrap();
        fs::write(side_file(&path, suffix), "").unwrap();
        assert_eq!(replace_file(&home.chosen(), &path).unwrap_err(), FILE_IN_USE);
        assert_eq!(fs::read(&path).unwrap(), b"old");
        fs::remove_file(side_file(&path, suffix)).unwrap();
    }
}

#[test]
fn a_crash_at_any_step_leaves_all_old_or_all_new_data() {
    let home = Home::new("crash");
    drop(version_ten(&home.chosen()));
    let reference = home.house.root.join("reference.db");
    fs::copy(home.chosen(), &reference).unwrap();
    let new = opened_state(&reference);
    assert_ne!(new, home.before);
    let place = |name: &str| home.house.root.join("crash").join(name);

    for (name, checkpointed) in [("preparing", false), ("checkpointed", true)] {
        if checkpointed {
            home.house.with(|conn| move_wal_into_file(conn, &home.path)).unwrap();
            assert_eq!(fs::metadata(side_file(&home.path, "-wal")).unwrap().len(), 0);
        }
        fs::create_dir_all(place(name)).unwrap();
        for suffix in ["", "-wal"] {
            fs::copy(side_file(&home.path, suffix), side_file(&place(name).join("budget.db"), suffix)).unwrap();
        }
        fs::copy(home.chosen(), place(name).join("budget.db.restore-1")).unwrap();
        fs::write(place(name).join("budget.db.restore-1-wal"), "unfinished").unwrap();
    }
    let without_log = home.house.root.join("without-log.db");
    fs::copy(place("preparing").join("budget.db"), &without_log).unwrap();
    assert_ne!(opened_state(&without_log), home.before);

    let replace = |temporary: &Path, path: &Path| {
        copy_files(home.folder(), &place("closed"));
        replace_file(temporary, path)?;
        copy_files(home.folder(), &place("replaced"));
        Ok(())
    };
    home.restore_with(replace, db::open_upgraded).unwrap();
    assert_eq!(names(&place("closed")).len(), 2);
    assert_eq!(names(&place("replaced")), ["budget.db"]);
    for name in ["closed", "replaced"] {
        copy_files(&place(name), &place(&format!("{name}-empty-log")));
        fs::write(place(&format!("{name}-empty-log")).join("budget.db-wal"), "").unwrap();
    }
    for name in names(&home.house.root.join("crash")) {
        let with_stale_index = place(&format!("{name}-shm"));
        copy_files(&place(&name), &with_stale_index);
        fs::write(with_stale_index.join("budget.db-shm"), vec![0xa5; 32768]).unwrap();
    }
    let folders = names(&home.house.root.join("crash"));
    assert_eq!(folders.len(), 12);
    for name in folders {
        let expected = if name.starts_with("replaced") { &new } else { &home.before };
        assert_eq!(&opened_state(&place(&name).join("budget.db")), expected, "{name}");
    }
}

#[test]
fn files_left_by_a_crash_are_removed_by_the_next_restore_and_never_listed() {
    let home = Home::new("left");
    write_current_version(&home.chosen());
    let left = ["budget.db.restore-12", "budget.db.restore-12-journal", "budget.db.restore-12-shm", "budget.db.restore-12-wal"];
    let kept = ["budget.db.restore-", "budget.db.restore-1.txt", "budget.db.restore-notes", "notes.db"];
    for name in left.iter().chain(&kept) {
        assert!(!is_backup_name(name));
        fs::write(home.folder().join(name), "left").unwrap();
    }
    home.restore().unwrap();
    let files = names(home.folder());
    assert!(left.iter().all(|name| !files.contains(&name.to_string())), "{files:?}");
    assert!(kept.iter().all(|name| files.contains(&name.to_string())), "{files:?}");
    assert_eq!(profiles::load_registry(&home.house.db.base).unwrap().profiles.len(), 1);
    home.assert_undo_and_import_cleared();
}

#[test]
fn a_restore_gives_exactly_the_data_of_the_backup() {
    type Write = fn(&Path);
    let cases: [(&str, Write, Option<&str>); 3] = [
        ("current", write_current_version, None),
        ("ten", |path| drop(version_ten(path)), Some("-before-0011.db")),
        ("two", |path| drop(version_two(path)), Some("-before-0003.db")),
    ];
    for (name, write, update_backup) in cases {
        let home = Home::new(name);
        write(&home.chosen());
        let bytes = fs::read(home.chosen()).unwrap();
        let reference = home.house.root.join("reference.db");
        fs::copy(home.chosen(), &reference).unwrap();
        let old = state(&Connection::open(&reference).unwrap());
        let expected = opened_state(&reference);

        home.restore().unwrap();
        home.house.with(|conn| {
            assert_eq!(state(conn), expected, "{name}");
            assert_eq!(version(conn), db::schema_version());
            assert!(foreign_keys_on(conn));
        });
        assert_eq!(fs::read(home.chosen()).unwrap(), bytes);
        assert_eq!(state(&Connection::open(home.current_backup()).unwrap()), home.before);
        let update_backups: Vec<String> = names(&home.backups).into_iter().filter(|name| name.contains("-before-0")).collect();
        assert_eq!(update_backups.len(), usize::from(update_backup.is_some()));
        if let Some(suffix) = update_backup {
            assert!(update_backups[0].ends_with(suffix));
            assert_eq!(state(&Connection::open(home.backups.join(&update_backups[0])).unwrap()), old);
        }
        home.assert_no_temporary_files();
        home.assert_undo_and_import_cleared();
        home.assert_saves();
    }
}

#[test]
fn a_read_only_backup_can_be_restored() {
    let home = Home::new("read-only-source");
    write_current_version(&home.chosen());
    let expected = opened_state(&home.chosen());
    set_read_only(&home.chosen(), true);
    let result = home.restore();
    set_read_only(&home.chosen(), false);
    result.unwrap();
    assert_eq!(home.house.with(|conn| state(conn)), expected);
    home.assert_saves();
}

#[test]
fn the_oldest_backup_at_the_limit_is_removed_only_after_a_successful_restore() {
    let home = Home::new("limit");
    drop(version_ten(&home.chosen()));
    let reference = home.house.root.join("reference.db");
    fs::copy(home.chosen(), &reference).unwrap();
    let bytes = fs::read(home.chosen()).unwrap();
    for day in 1..30 {
        fs::write(home.backups.join(format!("backup-2021-01-{day:02}-080000.db")), "newer").unwrap();
    }
    let error = home.restore_with(blocked_replacement, db::open_upgraded).unwrap_err();
    assert_eq!(error, "restore_failed|replace_failed|blocked");
    assert_eq!(names(&home.backups).len(), 32);
    assert_eq!(fs::read(home.chosen()).unwrap(), bytes);

    std::thread::sleep(Duration::from_millis(1100));
    home.restore().unwrap();
    assert_eq!(home.house.with(|conn| state(conn)), opened_state(&reference));
    let files = names(&home.backups);
    assert_eq!(files.len(), 30);
    assert!(!files.contains(&CHOSEN.to_string()));
    assert_eq!(files.iter().filter(|name| name.ends_with("-before-restore.db")).count(), 2);
}

#[test]
fn opening_a_profile_still_removes_old_backups() {
    let home = Home::new("opening");
    let path = home.house.root.join("ten.db");
    drop(version_ten(&path));
    for day in 1..31 {
        fs::write(home.backups.join(format!("backup-2021-01-{day:02}-080000.db")), "old").unwrap();
    }
    drop(db::open_profile(&path, Some(&home.backups)).unwrap());
    let files = names(&home.backups);
    assert_eq!(files.len(), 30);
    assert!(!files.contains(&"backup-2021-01-01-080000.db".to_string()));
    assert!(files.last().unwrap().ends_with("-before-0011.db"));
}

#[test]
fn restores_can_follow_each_other() {
    let home = Home::new("again");
    drop(version_ten(&home.chosen()));
    let reference = home.house.root.join("reference.db");
    fs::copy(home.chosen(), &reference).unwrap();
    let expected = opened_state(&reference);
    let own = home.house.with(|conn| write_backup(conn, &home.backups, "-own")).unwrap();
    home.restore().unwrap();
    assert_eq!(home.house.with(|conn| state(conn)), expected);

    let name = own.file_name().unwrap().to_string_lossy();
    for (name, expected) in [(name.as_ref(), &home.before), (CHOSEN, &expected)] {
        std::thread::sleep(Duration::from_millis(1100));
        restore_active(&home.house.db, &home.house.root, name).unwrap();
        assert_eq!(&home.house.with(|conn| state(conn)), expected);
    }
    home.assert_no_temporary_files();
    home.assert_saves();
}
