use crate::commands::{Db, Res, err, read_settings, with_conn, with_db};
use crate::{db, profiles};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_opener::OpenerExt;

const BACKUP_PREFIX: &str = "backup-";
const DEFAULT_KEEP: usize = 30;
pub const BACKUP_DIR_KEY: &str = "backup_dir";
const WRITE_PROBE: &str = ".bbb-write-test";

pub fn folder_in(root: &Path, profile: &str, name: &str) -> PathBuf {
    root.join("Bad Boy Budget").join(name).join(profile)
}

pub fn files_root(app: &AppHandle) -> Res<PathBuf> {
    match db::data_dir_override() {
        Some(dir) => Ok(dir),
        None => app.path().document_dir().or_else(|_| app.path().app_data_dir()).map_err(err),
    }
}

pub fn app_folder(app: &AppHandle, profile: &str, name: &str) -> Res<PathBuf> {
    let dir = folder_in(&files_root(app)?, profile, name);
    fs::create_dir_all(&dir).map_err(err)?;
    Ok(dir)
}

pub fn custom_backup_dir(conn: &Connection) -> Option<PathBuf> {
    read_settings(conn).ok()?.get(BACKUP_DIR_KEY).map(|v| v.trim().to_string()).filter(|v| !v.is_empty()).map(PathBuf::from)
}

pub fn backup_target(root: &Path, profile: &str, custom: Option<&Path>) -> PathBuf {
    custom.map(|c| c.join(profile)).unwrap_or_else(|| folder_in(root, profile, "backups"))
}

pub fn backup_folder_in(root: &Path, profile: &str, conn: &Connection) -> Res<PathBuf> {
    let dir = backup_target(root, profile, custom_backup_dir(conn).as_deref());
    fs::create_dir_all(&dir).map_err(err)?;
    Ok(dir)
}

pub fn ensure_writable(dir: &Path) -> Res<()> {
    let refused = |_| "backup_folder_not_writable".to_string();
    fs::create_dir_all(dir).map_err(refused)?;
    let probe = dir.join(WRITE_PROBE);
    fs::write(&probe, b"").map_err(refused)?;
    fs::remove_file(&probe).map_err(refused)
}

pub fn copy_backups(from: &Path, to: &Path) -> Res<usize> {
    if from == to {
        return Ok(0);
    }
    let mut copied = 0;
    for file in backup_files(from) {
        let Some(name) = file.file_name() else { continue };
        let target = to.join(name);
        if !target.exists() {
            fs::copy(&file, &target).map_err(err)?;
            copied += 1;
        }
    }
    Ok(copied)
}

pub fn change_backup_folder(conn: &Connection, root: &Path, profile: &str, folder: Option<&Path>, copy_existing: bool) -> Res<usize> {
    let current = backup_folder_in(root, profile, conn)?;
    if folder.is_some_and(|f| !f.is_absolute()) {
        return Err("backup_folder_not_writable".into());
    }
    let target = backup_target(root, profile, folder);
    ensure_writable(&target)?;
    let copied = if copy_existing { copy_backups(&current, &target)? } else { 0 };
    store_backup_dir(conn, folder)?;
    Ok(copied)
}

fn store_backup_dir(conn: &Connection, folder: Option<&Path>) -> Res<()> {
    match folder {
        Some(path) => conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![BACKUP_DIR_KEY, path.to_string_lossy()],
        ),
        None => conn.execute("DELETE FROM settings WHERE key = ?1", params![BACKUP_DIR_KEY]),
    }
    .map_err(err)?;
    Ok(())
}

fn active_backup_folder(app: &AppHandle, state: &State<Db>) -> Res<PathBuf> {
    let root = files_root(app)?;
    let guard = state.active.lock().map_err(err)?;
    let active = guard.as_ref().ok_or("no_profile")?;
    backup_folder_in(&root, &active.id, &active.conn)
}

fn active_folder(app: &AppHandle, state: &State<Db>, name: &str) -> Res<PathBuf> {
    let id = state.active.lock().map_err(err)?.as_ref().map(|a| a.id.clone()).ok_or("no_profile")?;
    app_folder(app, &id, name)
}

fn timestamp(conn: &Connection) -> rusqlite::Result<String> {
    conn.query_row("SELECT strftime('%Y-%m-%d-%H%M%S', 'now', 'localtime')", [], |r| r.get(0))
}

fn is_backup_name(name: &str) -> bool {
    let Some(rest) = name.strip_prefix(BACKUP_PREFIX).and_then(|n| n.strip_suffix(".db")) else { return false };
    let stamp: Vec<char> = rest.chars().take(17).collect();
    let shape_ok = stamp.len() == 17
        && stamp.iter().enumerate().all(|(i, c)| if [4, 7, 10].contains(&i) { *c == '-' } else { c.is_ascii_digit() });
    let suffix: String = rest.chars().skip(17).collect();
    shape_ok && (suffix.is_empty() || (suffix.starts_with('-') && suffix[1..].chars().all(|c| c.is_ascii_lowercase() || c == '-')))
}

fn backup_files(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .map(|entries| {
            entries
                .filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| p.is_file() && p.file_name().and_then(|n| n.to_str()).is_some_and(is_backup_name))
                .collect()
        })
        .unwrap_or_default();
    files.sort();
    files.reverse();
    files
}

pub fn write_backup(conn: &Connection, dir: &Path, suffix: &str) -> Res<PathBuf> {
    let path = dir.join(format!("{BACKUP_PREFIX}{}{suffix}.db", timestamp(conn).map_err(err)?));
    conn.execute("VACUUM INTO ?1", params![path.to_string_lossy()]).map_err(err)?;
    let keep = read_settings(conn)
        .ok()
        .and_then(|s| s.get("backup_keep").and_then(|v| v.parse().ok()))
        .unwrap_or(DEFAULT_KEEP);
    for old in backup_files(dir).into_iter().skip(keep) {
        let _ = fs::remove_file(old);
    }
    Ok(path)
}

#[derive(Serialize, Debug, PartialEq)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum DailyBackup {
    Ok,
    Fallback { custom: String, used: String },
    Error { code: String },
}

fn backup_once_today(conn: &Connection, dir: &Path, today: &str) -> Res<()> {
    fs::create_dir_all(dir).map_err(err)?;
    let has_today = backup_files(dir)
        .iter()
        .any(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(&format!("{BACKUP_PREFIX}{today}"))));
    if !has_today {
        write_backup(conn, dir, "")?;
    }
    Ok(())
}

pub fn daily_backup_in(root: &Path, profile: &str, conn: &Connection) -> DailyBackup {
    let prepared = conn
        .query_row("SELECT date('now', 'localtime'), (SELECT COUNT(*) FROM accounts)", [], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))
        .map_err(err);
    let today = match prepared {
        Ok((_, 0)) => return DailyBackup::Ok,
        Ok((today, _)) => today,
        Err(code) => return DailyBackup::Error { code },
    };
    let default = folder_in(root, profile, "backups");
    let Some(custom) = custom_backup_dir(conn).map(|c| c.join(profile)) else {
        return match backup_once_today(conn, &default, &today) {
            Ok(()) => DailyBackup::Ok,
            Err(code) => DailyBackup::Error { code },
        };
    };
    if backup_once_today(conn, &custom, &today).is_ok() {
        return DailyBackup::Ok;
    }
    match backup_once_today(conn, &default, &today) {
        Ok(()) => DailyBackup::Fallback { custom: custom.to_string_lossy().into_owned(), used: default.to_string_lossy().into_owned() },
        Err(code) => DailyBackup::Error { code },
    }
}

pub fn daily_backup(app: &AppHandle, profile: &str, conn: &Connection) -> DailyBackup {
    match files_root(app) {
        Ok(root) => daily_backup_in(&root, profile, conn),
        Err(code) => DailyBackup::Error { code },
    }
}

#[derive(Serialize)]
pub struct BackupFile {
    name: String,
    size: u64,
}

#[tauri::command]
pub fn backup_now(app: AppHandle, state: State<Db>) -> Res<String> {
    let dir = active_backup_folder(&app, &state)?;
    with_conn(&state, |conn| Ok(write_backup(conn, &dir, "")?.to_string_lossy().into_owned()))
}

#[tauri::command]
pub fn list_backups(app: AppHandle, state: State<Db>) -> Res<Vec<BackupFile>> {
    let dir = active_backup_folder(&app, &state)?;
    Ok(backup_files(&dir)
        .into_iter()
        .map(|p| BackupFile {
            size: fs::metadata(&p).map(|m| m.len()).unwrap_or(0),
            name: p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        })
        .collect())
}

#[tauri::command]
pub fn restore_backup(app: AppHandle, state: State<Db>, name: String) -> Res<()> {
    let mut guard = state.active.lock().map_err(err)?;
    let active = guard.as_mut().ok_or("no_profile")?;
    let dir = backup_folder_in(&files_root(&app)?, &active.id, &active.conn)?;
    let source = dir.join(&name);
    if name.contains(['/', '\\']) || !is_backup_name(&name) || !source.is_file() {
        return Err("not_found".into());
    }
    restore_file(&mut active.conn, &active.path, &source, &dir)?;
    state.undo.lock().map_err(err)?.clear();
    Ok(())
}

pub fn restore_file(conn: &mut Connection, path: &Path, source: &Path, dir: &Path) -> Res<()> {
    write_backup(conn, dir, "-before-restore")?;
    let folder = custom_backup_dir(conn);
    *conn = Connection::open_in_memory().map_err(err)?;
    for suffix in ["-wal", "-shm"] {
        let _ = fs::remove_file(PathBuf::from(format!("{}{suffix}", path.to_string_lossy())));
    }
    fs::copy(source, path).map_err(err)?;
    *conn = db::open(path).map_err(err)?;
    store_backup_dir(conn, folder.as_deref())
}

#[tauri::command]
pub fn open_folder(app: AppHandle, state: State<Db>, name: String) -> Res<()> {
    if name != "backups" && name != "export" {
        return Err("not_found".into());
    }
    let dir = if name == "backups" { active_backup_folder(&app, &state)? } else { active_folder(&app, &state, &name)? };
    app.opener().open_path(dir.to_string_lossy(), None::<&str>).map_err(err)
}

#[derive(Serialize)]
pub struct BackupFolder {
    path: String,
    custom: bool,
    available: bool,
}

#[tauri::command]
pub fn backup_folder(app: AppHandle, state: State<Db>) -> Res<BackupFolder> {
    let root = files_root(&app)?;
    let guard = state.active.lock().map_err(err)?;
    let active = guard.as_ref().ok_or("no_profile")?;
    let custom = custom_backup_dir(&active.conn);
    let target = backup_target(&root, &active.id, custom.as_deref());
    let available = ensure_writable(&target).is_ok();
    Ok(BackupFolder { path: target.to_string_lossy().into_owned(), custom: custom.is_some(), available })
}

#[tauri::command]
pub async fn pick_backup_folder(app: AppHandle, state: State<'_, Db>) -> Res<Option<String>> {
    let path = match profiles::e2e_dialog_path() {
        Some(path) => Some(path),
        None => {
            let current = match with_conn(&state, |conn| Ok(custom_backup_dir(conn)))? {
                Some(custom) => custom,
                None => active_backup_folder(&app, &state)?,
            };
            profiles::folder_dialog(&app, current)?
        }
    };
    Ok(path.map(|p| p.to_string_lossy().into_owned()))
}

#[tauri::command]
pub fn set_backup_folder(app: AppHandle, state: State<Db>, path: Option<String>, copy_existing: bool) -> Res<usize> {
    let root = files_root(&app)?;
    let guard = state.active.lock().map_err(err)?;
    let active = guard.as_ref().ok_or("no_profile")?;
    let folder = path.map(|p| PathBuf::from(p.trim())).filter(|p| !p.as_os_str().is_empty());
    change_backup_folder(&active.conn, &root, &active.id, folder.as_deref(), copy_existing)
}

fn csv_field(value: &str, separator: char) -> String {
    if value.contains([separator, '"', '\n', '\r']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

fn csv_amount(minor: Option<i64>, decimal: char) -> String {
    match minor {
        Some(v) => {
            let sign = if v < 0 { "-" } else { "" };
            format!("{sign}{}{decimal}{:02}", v.abs() / 100, v.abs() % 100)
        }
        None => String::new(),
    }
}

#[tauri::command]
pub fn export_csv(app: AppHandle, state: State<Db>, year: Option<i32>) -> Res<String> {
    let dir = active_folder(&app, &state, "export")?;
    with_db(&state, |conn| {
        let polish = read_settings(conn)?.get("locale").map(String::as_str) != Some("en");
        let (separator, decimal) = if polish { (';', ',') } else { (',', '.') };
        let header = if polish {
            ["Data", "Rodzaj", "Opis", "Konto", "Konto docelowe", "Kategoria", "Kwota", "Waluta", "Kwota docelowa", "Waluta docelowa", "Kwota w walucie głównej"]
        } else {
            ["Date", "Kind", "Description", "Account", "Target account", "Category", "Amount", "Currency", "Target amount", "Target currency", "Amount in base currency"]
        };
        let filter = year.map(|y| y.to_string()).unwrap_or_default();
        let mut stmt = conn.prepare(
            "SELECT t.date, t.kind, t.description, a.name, b.name,
                    COALESCE(c.name, ''), COALESCE(l.amount, t.amount), a.currency, t.amount_to, b.currency,
                    CAST(ROUND(COALESCE(l.amount, t.amount) * t.rate_to_base) AS INTEGER)
             FROM transactions t
             JOIN accounts a ON a.id = t.account_id
             LEFT JOIN accounts b ON b.id = t.to_account_id
             LEFT JOIN transaction_lines l ON l.transaction_id = t.id
             LEFT JOIN categories c ON c.id = l.category_id
             WHERE ?1 = '' OR substr(t.date, 1, 4) = ?1
             ORDER BY t.date, t.id, l.id",
        )?;
        let mut out = String::from("\u{feff}");
        out.push_str(&header.join(&separator.to_string()));
        out.push_str("\r\n");
        let mut rows = stmt.query(params![filter])?;
        while let Some(r) = rows.next()? {
            let kind: String = r.get(1)?;
            let sign = if kind == "expense" { -1 } else { 1 };
            let fields = [
                r.get::<_, String>(0)?,
                kind.clone(),
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, Option<String>>(4)?.unwrap_or_default(),
                r.get::<_, String>(5)?,
                csv_amount(Some(sign * r.get::<_, i64>(6)?), decimal),
                r.get::<_, String>(7)?,
                csv_amount(r.get::<_, Option<i64>>(8)?, decimal),
                r.get::<_, Option<String>>(9)?.unwrap_or_default(),
                csv_amount(Some(sign * r.get::<_, i64>(10)?), decimal),
            ];
            out.push_str(&fields.iter().map(|f| csv_field(f, separator)).collect::<Vec<_>>().join(&separator.to_string()));
            out.push_str("\r\n");
        }
        let stamp = timestamp(conn)?;
        let name = format!("transactions-{}{stamp}.csv", year.map(|y| format!("{y}-")).unwrap_or_default());
        let path = dir.join(name);
        fs::write(&path, out).map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
        Ok(path.to_string_lossy().into_owned())
    })
}

#[derive(Deserialize)]
struct NbpTable {
    #[serde(rename = "effectiveDate")]
    effective_date: String,
    rates: Vec<NbpRate>,
}

#[derive(Deserialize)]
struct NbpRate {
    currency: String,
    code: String,
    mid: f64,
}

#[tauri::command]
pub async fn fetch_nbp_rates(state: State<'_, Db>) -> Res<String> {
    with_conn(&state, |conn| if db::base_currency(conn).map_err(err)? != "PLN" { Err("nbp_requires_pln".into()) } else { Ok(()) })?;
    let tables: Vec<NbpTable> = ureq::get("https://api.nbp.pl/api/exchangerates/tables/A/?format=json")
        .header("Accept", "application/json")
        .call()
        .map_err(|_| "nbp_unavailable".to_string())?
        .body_mut()
        .read_json()
        .map_err(|_| "nbp_unavailable".to_string())?;
    let table = tables.into_iter().next().ok_or("nbp_unavailable")?;
    with_conn(&state, |conn| {
        for rate in &table.rates {
            conn.execute(
                "INSERT OR IGNORE INTO currencies (code, name, is_base) VALUES (?1, ?2, 0)",
                params![rate.code, rate.currency],
            )
            .map_err(err)?;
            conn.execute(
                "INSERT INTO exchange_rates (currency, date, rate, source)
                 SELECT ?1, ?2, ?3, 'nbp' WHERE EXISTS (SELECT 1 FROM currencies WHERE code = ?1 AND is_base = 0)
                 ON CONFLICT(currency, date) DO UPDATE SET rate = excluded.rate, source = 'nbp'",
                params![rate.code, table.effective_date, rate.mid],
            )
            .map_err(err)?;
        }
        conn.execute(
            "INSERT INTO settings (key, value) VALUES ('nbp_last_fetch', date('now', 'localtime'))
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [],
        )
        .map_err(err)?;
        Ok(table.effective_date)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_root(name: &str) -> PathBuf {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("bbb-backups-{name}-{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn profile_conn(root: &Path) -> Connection {
        db::open(&root.join("budget.db")).unwrap()
    }

    fn names(dir: &Path) -> Vec<String> {
        let mut found: Vec<String> = fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        found.sort();
        found
    }

    fn with_account(conn: &Connection) {
        conn.execute("INSERT INTO accounts (name, type, currency, opening_date) VALUES ('PKO', 'current', 'PLN', '2026-01-01')", []).unwrap();
    }

    #[test]
    fn daily_backup_uses_an_available_custom_folder() {
        let root = temp_root("daily-ok");
        let conn = profile_conn(&root);
        with_account(&conn);
        let custom = root.join("OneDrive");
        change_backup_folder(&conn, &root, "anna-1", Some(&custom), false).unwrap();
        assert_eq!(daily_backup_in(&root, "anna-1", &conn), DailyBackup::Ok);
        assert_eq!(backup_files(&custom.join("anna-1")).len(), 1);
        assert!(backup_files(&folder_in(&root, "anna-1", "backups")).is_empty());
        assert_eq!(daily_backup_in(&root, "anna-1", &conn), DailyBackup::Ok);
        assert_eq!(backup_files(&custom.join("anna-1")).len(), 1);
        drop(conn);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn daily_backup_falls_back_to_the_default_folder_when_the_custom_one_is_unavailable() {
        let root = temp_root("daily-fallback");
        let conn = profile_conn(&root);
        with_account(&conn);
        let blocker = root.join("offline-drive");
        fs::write(&blocker, "x").unwrap();
        let custom = blocker.join("Budget");
        store_backup_dir(&conn, Some(&custom)).unwrap();
        let default = folder_in(&root, "anna-1", "backups");
        let expected = DailyBackup::Fallback {
            custom: custom.join("anna-1").to_string_lossy().into_owned(),
            used: default.to_string_lossy().into_owned(),
        };
        assert_eq!(daily_backup_in(&root, "anna-1", &conn), expected);
        assert_eq!(backup_files(&default).len(), 1);
        assert_eq!(custom_backup_dir(&conn), Some(custom.clone()));
        assert_eq!(daily_backup_in(&root, "anna-1", &conn), expected);
        assert_eq!(backup_files(&default).len(), 1);
        drop(conn);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn daily_backup_reports_an_error_when_no_folder_works() {
        let root = temp_root("daily-error");
        let conn = profile_conn(&root);
        with_account(&conn);
        let blocker = root.join("Bad Boy Budget");
        fs::write(&blocker, "x").unwrap();
        assert!(matches!(daily_backup_in(&root, "anna-1", &conn), DailyBackup::Error { .. }));
        drop(conn);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn effective_folder_is_default_until_a_custom_one_is_chosen() {
        let root = temp_root("effective");
        let conn = profile_conn(&root);
        let default = folder_in(&root, "anna-1", "backups");
        assert_eq!(backup_folder_in(&root, "anna-1", &conn).unwrap(), default);
        assert!(default.is_dir());
        let custom = root.join("OneDrive").join("Budget");
        change_backup_folder(&conn, &root, "anna-1", Some(&custom), false).unwrap();
        assert_eq!(custom_backup_dir(&conn), Some(custom.clone()));
        let effective = custom.join("anna-1");
        assert_eq!(backup_folder_in(&root, "anna-1", &conn).unwrap(), effective);
        let written = write_backup(&conn, &backup_folder_in(&root, "anna-1", &conn).unwrap(), "").unwrap();
        assert_eq!(written.parent().unwrap(), effective.as_path());
        change_backup_folder(&conn, &root, "anna-1", None, false).unwrap();
        assert_eq!(custom_backup_dir(&conn), None);
        assert_eq!(backup_folder_in(&root, "anna-1", &conn).unwrap(), default);
        drop(conn);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn unwritable_folder_is_refused_and_setting_kept() {
        let root = temp_root("unwritable");
        let conn = profile_conn(&root);
        let blocker = root.join("plain-file");
        fs::write(&blocker, "x").unwrap();
        let refused = change_backup_folder(&conn, &root, "anna-1", Some(&blocker.join("backups")), false);
        assert_eq!(refused.err().as_deref(), Some("backup_folder_not_writable"));
        assert_eq!(custom_backup_dir(&conn), None);
        let relative = change_backup_folder(&conn, &root, "anna-1", Some(Path::new("relative")), false);
        assert_eq!(relative.err().as_deref(), Some("backup_folder_not_writable"));
        let good = root.join("good");
        ensure_writable(&good).unwrap();
        assert!(names(&good).is_empty());
        drop(conn);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn pruning_touches_only_app_backup_files() {
        let root = temp_root("prune");
        let conn = profile_conn(&root);
        conn.execute("INSERT INTO settings (key, value) VALUES ('backup_keep', '2') ON CONFLICT(key) DO UPDATE SET value = excluded.value", []).unwrap();
        let dir = root.join("shared");
        fs::create_dir_all(&dir).unwrap();
        for name in ["backup-2020-01-01-080000.db", "backup-2020-01-02-080000-before-restore.db", "backup-notes.db", "backup-2020-01-01.db", "holiday.db", "backup-2020-01-03-080000.txt"] {
            fs::write(dir.join(name), "x").unwrap();
        }
        write_backup(&conn, &dir, "").unwrap();
        let left = names(&dir);
        assert!(!left.contains(&"backup-2020-01-01-080000.db".to_string()));
        assert!(left.contains(&"backup-2020-01-02-080000-before-restore.db".to_string()));
        for kept in ["backup-notes.db", "backup-2020-01-01.db", "holiday.db", "backup-2020-01-03-080000.txt"] {
            assert!(left.contains(&kept.to_string()), "{kept}");
        }
        assert_eq!(backup_files(&dir).len(), 2);
        drop(conn);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn copying_existing_backups_keeps_the_originals() {
        let root = temp_root("copy");
        let conn = profile_conn(&root);
        let default = backup_folder_in(&root, "anna-1", &conn).unwrap();
        fs::write(default.join("backup-2026-11-01-080000.db"), "a").unwrap();
        fs::write(default.join("backup-2026-11-02-080000.db"), "b").unwrap();
        fs::write(default.join("notes.txt"), "n").unwrap();
        let custom = root.join("OneDrive");
        let effective = custom.join("anna-1");
        fs::create_dir_all(&effective).unwrap();
        fs::write(effective.join("backup-2026-11-02-080000.db"), "existing").unwrap();
        assert_eq!(change_backup_folder(&conn, &root, "anna-1", Some(&custom), true).unwrap(), 1);
        assert_eq!(fs::read_to_string(effective.join("backup-2026-11-01-080000.db")).unwrap(), "a");
        assert_eq!(fs::read_to_string(effective.join("backup-2026-11-02-080000.db")).unwrap(), "existing");
        assert!(!effective.join("notes.txt").exists());
        assert_eq!(names(&custom), vec!["anna-1".to_string()]);
        assert_eq!(names(&default).len(), 3);
        let other = root.join("Other");
        assert_eq!(change_backup_folder(&conn, &root, "anna-1", Some(&other), false).unwrap(), 0);
        assert!(names(&other.join("anna-1")).is_empty());
        drop(conn);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn restore_keeps_the_current_backup_folder() {
        let root = temp_root("restore");
        let path = root.join("budget.db");
        let mut conn = profile_conn(&root);
        let default = backup_folder_in(&root, "anna-1", &conn).unwrap();
        let old = write_backup(&conn, &default, "").unwrap();
        let custom = root.join("OneDrive");
        let effective = custom.join("anna-1");
        change_backup_folder(&conn, &root, "anna-1", Some(&custom), true).unwrap();
        let source = effective.join(old.file_name().unwrap());
        restore_file(&mut conn, &path, &source, &effective).unwrap();
        assert_eq!(custom_backup_dir(&conn), Some(custom.clone()));
        assert!(names(&effective).iter().any(|n| n.ends_with("-before-restore.db")));
        let later = write_backup(&conn, &backup_folder_in(&root, "anna-1", &conn).unwrap(), "-later").unwrap();
        assert_eq!(later.parent().unwrap(), effective.as_path());
        let other = root.join("Other");
        change_backup_folder(&conn, &root, "anna-1", Some(&other), false).unwrap();
        let newer = write_backup(&conn, &other.join("anna-1"), "-x").unwrap();
        change_backup_folder(&conn, &root, "anna-1", None, false).unwrap();
        restore_file(&mut conn, &path, &newer, &default).unwrap();
        assert_eq!(custom_backup_dir(&conn), None);
        drop(conn);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn profiles_sharing_a_custom_folder_keep_their_backups_apart() {
        let root = temp_root("shared");
        let anna_home = root.join("anna");
        let jan_home = root.join("jan");
        fs::create_dir_all(&anna_home).unwrap();
        fs::create_dir_all(&jan_home).unwrap();
        let mut anna = profile_conn(&anna_home);
        let jan = profile_conn(&jan_home);
        let shared = root.join("OneDrive").join("Budget");
        change_backup_folder(&anna, &root, "anna-1", Some(&shared), false).unwrap();
        change_backup_folder(&jan, &root, "jan-2", Some(&shared), false).unwrap();
        let anna_dir = backup_folder_in(&root, "anna-1", &anna).unwrap();
        let jan_dir = backup_folder_in(&root, "jan-2", &jan).unwrap();
        assert_eq!(anna_dir, shared.join("anna-1"));
        assert_eq!(jan_dir, shared.join("jan-2"));
        anna.execute("INSERT INTO settings (key, value) VALUES ('backup_keep', '2') ON CONFLICT(key) DO UPDATE SET value = excluded.value", []).unwrap();
        fs::write(anna_dir.join("backup-2020-01-01-080000.db"), "a").unwrap();
        fs::write(anna_dir.join("backup-2020-01-02-080000-before-delete.db"), "a").unwrap();
        for day in 1..=5 {
            fs::write(jan_dir.join(format!("backup-2020-02-0{day}-080000.db")), "j").unwrap();
        }
        write_backup(&anna, &anna_dir, "").unwrap();
        assert_eq!(backup_files(&jan_dir).len(), 5);
        let anna_files: Vec<String> = backup_files(&anna_dir).iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(anna_files.len(), 2);
        assert!(anna_files.contains(&"backup-2020-01-02-080000-before-delete.db".to_string()));
        assert!(anna_files.iter().all(|n| !n.starts_with("backup-2020-02")));
        let jan_backup = write_backup(&jan, &jan_dir, "-jan").unwrap();
        assert_eq!(jan_backup.parent().unwrap(), jan_dir.as_path());
        assert_eq!(backup_files(&anna_dir).len(), 2);
        assert!(!anna_dir.join(jan_backup.file_name().unwrap()).exists());
        anna.execute("DELETE FROM settings WHERE key = 'backup_keep'", []).unwrap();
        let own = write_backup(&anna, &anna_dir, "-own").unwrap();
        restore_file(&mut anna, &anna_home.join("budget.db"), &own, &anna_dir).unwrap();
        assert!(backup_files(&jan_dir).iter().all(|p| !p.to_string_lossy().ends_with("-before-restore.db")));
        assert!(backup_files(&anna_dir).iter().any(|p| p.to_string_lossy().ends_with("-before-restore.db")));
        drop(anna);
        drop(jan);
        fs::remove_dir_all(root).unwrap();
    }
}
