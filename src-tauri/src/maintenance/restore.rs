use super::{backup_folder_in, backups_to_keep, create_backup, is_backup_name, remove_old_backups, take_custom_backup_dir};
use crate::commands::{Active, Db, Res, err};
use crate::{db, profiles};
use rusqlite::Connection;
use std::fs::{self, File};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const TEMPORARY_PREFIX: &str = "budget.db.restore-";
const SIDE_FILES: [&str; 3] = ["-wal", "-shm", "-journal"];
const FILE_IN_USE: &str = "file_in_use";

pub(crate) fn restore_active(state: &Db, root: &Path, name: &str) -> Res<()> {
    restore_with(state, root, name, replace_file, db::open_upgraded)
}

fn restore_with(
    state: &Db,
    root: &Path,
    name: &str,
    replace: impl FnOnce(&Path, &Path) -> Res<()>,
    open: impl FnOnce(&Path) -> Res<Connection>,
) -> Res<()> {
    let mut active = state.active.lock().map_err(err)?;
    let mut import = state.import.lock().map_err(err)?;
    let mut undo = state.undo.lock().map_err(err)?;
    let current = active.as_ref().ok_or("no_profile")?;
    let dir = backup_folder_in(root, &current.id)?;
    let source = dir.join(name);
    if name.contains(['/', '\\']) || !is_backup_name(name) || !source.is_file() {
        return Err("not_found".into());
    }
    let folder = current.path.parent().ok_or("not_found")?.to_path_buf();
    let keep = backups_to_keep(&current.conn);
    remove_temporary_files(&folder);
    let result = restore_file(&mut active, &source, &dir, replace, open);
    remove_temporary_files(&folder);
    if result.is_ok() {
        remove_old_backups(&dir, keep);
    }
    if result.is_ok() || active.is_none() {
        import.clear();
        undo.clear();
    }
    result
}

fn restore_file(
    active: &mut Option<Active>,
    source: &Path,
    dir: &Path,
    replace: impl FnOnce(&Path, &Path) -> Res<()>,
    open: impl FnOnce(&Path) -> Res<Connection>,
) -> Res<()> {
    let current = active.as_ref().ok_or("no_profile")?;
    let temporary = temporary_file(&current.path);
    let before = prepare(current, source, &temporary, dir).map_err(not_restored)?;
    let Active { id, path, conn } = active.take().ok_or("no_profile")?;
    if let Err((conn, error)) = conn.close() {
        *active = Some(Active { id, path, conn });
        return Err(not_restored(err(error)));
    }
    let replaced = replace(&temporary, &path);
    let opened = open(&path).map(|conn| *active = Some(Active { id, path, conn }));
    match (replaced, opened) {
        (Ok(()), Ok(())) => Ok(()),
        (Err(reason), Ok(())) => Err(not_restored(reason)),
        (Ok(()), Err(detail)) => Err(format!("restore_not_opened|{}|{detail}", before.display())),
        (Err(_), Err(detail)) => Err(format!("restore_profile_closed|{}|{detail}", before.display())),
    }
}

fn not_restored(reason: String) -> String {
    format!("restore_failed|{reason}")
}

fn prepare(current: &Active, source: &Path, temporary: &Path, dir: &Path) -> Res<PathBuf> {
    let before = create_backup(&current.conn, dir, "-before-restore").map_err(current_backup_failed)?;
    sync_file(&before).map_err(current_backup_failed)?;
    prepare_copy(source, temporary, dir)?;
    move_wal_into_file(&current.conn, &current.path)?;
    Ok(before)
}

fn current_backup_failed(error: impl ToString) -> String {
    format!("current_backup_failed|{}", error.to_string())
}

fn prepare_copy(source: &Path, temporary: &Path, dir: &Path) -> Res<()> {
    if ["-wal", "-journal"].iter().any(|suffix| may_have_data(&side_file(source, suffix))) {
        return Err("backup_unfinished".into());
    }
    copy_to_new_file(source, temporary).map_err(|e| format!("copy_failed|{e}"))?;
    check_copy(temporary)?;
    let conn = db::upgrade_restored_copy(temporary, dir)?;
    take_custom_backup_dir(&conn)?;
    close_complete_file(conn, temporary)
}

fn check_copy(path: &Path) -> Res<()> {
    let conn = profiles::read_only(path)?;
    profiles::check_database(&conn).map_err(|code| if code == "profile_file_too_new" { "backup_too_new" } else { "backup_invalid" })?;
    let result: rusqlite::Result<String> = conn.query_row("PRAGMA integrity_check(1)", [], |r| r.get(0));
    if result.is_ok_and(|text| text == "ok") { Ok(()) } else { Err("backup_invalid".into()) }
}

fn close_complete_file(conn: Connection, path: &Path) -> Res<()> {
    move_wal_into_file(&conn, path)?;
    conn.close().map_err(|(_, error)| err(error))?;
    ensure_no_side_files(path)?;
    sync_file(path).map_err(err)
}

fn move_wal_into_file(conn: &Connection, path: &Path) -> Res<()> {
    let result: (i64, i64, i64) =
        conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).map_err(err)?;
    let (wal_is_empty, no_wal_mode) = ((0, 0, 0), (0, -1, -1));
    if result != wal_is_empty && result != no_wal_mode {
        return Err(FILE_IN_USE.into());
    }
    match sync_file(&side_file(path, "-wal")) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(err(error)),
        _ => Ok(()),
    }
}

fn replace_file(temporary: &Path, path: &Path) -> Res<()> {
    ensure_no_side_files(path)?;
    fs::rename(temporary, path).map_err(|e| format!("replace_failed|{e}"))?;
    let _ = sync_file(path);
    Ok(())
}

fn ensure_no_side_files(path: &Path) -> Res<()> {
    let all_missing = SIDE_FILES.iter().all(|suffix| matches!(side_file(path, suffix).try_exists(), Ok(false)));
    if all_missing { Ok(()) } else { Err(FILE_IN_USE.into()) }
}

fn may_have_data(path: &Path) -> bool {
    fs::metadata(path).map_or_else(|error| error.kind() != ErrorKind::NotFound, |found| found.len() > 0)
}

fn side_file(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    name.into()
}

fn copy_to_new_file(source: &Path, target: &Path) -> io::Result<()> {
    io::copy(&mut File::open(source)?, &mut File::create_new(target)?).map(|_| ())
}

fn sync_file(path: &Path) -> io::Result<()> {
    File::options().write(true).open(path)?.sync_all()
}

fn temporary_file(path: &Path) -> PathBuf {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    path.with_file_name(format!("{TEMPORARY_PREFIX}{nanos}"))
}

fn is_temporary_name(name: &str) -> bool {
    let Some(rest) = name.strip_prefix(TEMPORARY_PREFIX) else { return false };
    let suffix = rest.trim_start_matches(|c: char| c.is_ascii_digit());
    suffix.len() < rest.len() && (suffix.is_empty() || SIDE_FILES.contains(&suffix))
}

fn remove_temporary_files(folder: &Path) {
    let Ok(entries) = fs::read_dir(folder) else { return };
    for entry in entries.flatten().filter(|entry| entry.file_name().to_str().is_some_and(is_temporary_name)) {
        let _ = fs::remove_file(entry.path());
    }
}

#[cfg(test)]
pub(super) mod tests;
