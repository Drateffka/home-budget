use crate::commands::{Db, Res, err, read_settings, with_conn, with_db};
use crate::db;
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_opener::OpenerExt;

const BACKUP_PREFIX: &str = "backup-";
const DEFAULT_KEEP: usize = 30;
pub const BACKUP_DIR_KEY: &str = "backup_dir";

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

pub fn backup_folder_in(root: &Path, profile: &str) -> Res<PathBuf> {
    let dir = folder_in(root, profile, "backups");
    fs::create_dir_all(&dir).map_err(err)?;
    Ok(dir)
}

pub fn take_custom_backup_dir(conn: &Connection) -> Res<Option<String>> {
    let stored = read_settings(conn).map_err(err)?.get(BACKUP_DIR_KEY).map(|v| v.trim().to_string());
    if stored.is_some() {
        conn.execute("DELETE FROM settings WHERE key = ?1", params![BACKUP_DIR_KEY]).map_err(err)?;
    }
    Ok(stored.filter(|v| !v.is_empty()))
}

fn active_backup_folder(app: &AppHandle, state: &State<Db>) -> Res<PathBuf> {
    let root = files_root(app)?;
    let id = state.active.lock().map_err(err)?.as_ref().map(|a| a.id.clone()).ok_or("no_profile")?;
    backup_folder_in(&root, &id)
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
    shape_ok && (suffix.is_empty() || (suffix.starts_with('-') && suffix[1..].chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')))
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
    Moved { custom: String, used: String },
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
    let used = folder_in(root, profile, "backups");
    let backed_up = match prepared {
        Ok((_, 0)) => Ok(()),
        Ok((today, _)) => backup_once_today(conn, &used, &today),
        Err(code) => Err(code),
    };
    if let Err(code) = backed_up {
        return DailyBackup::Error { code };
    }
    match take_custom_backup_dir(conn) {
        Ok(Some(custom)) => DailyBackup::Moved { custom: Path::new(&custom).join(profile).to_string_lossy().into_owned(), used: used.to_string_lossy().into_owned() },
        Ok(None) => DailyBackup::Ok,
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
    let dir = backup_folder_in(&files_root(&app)?, &active.id)?;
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
    *conn = Connection::open_in_memory().map_err(err)?;
    for suffix in ["-wal", "-shm"] {
        let _ = fs::remove_file(PathBuf::from(format!("{}{suffix}", path.to_string_lossy())));
    }
    fs::copy(source, path).map_err(err)?;
    *conn = db::open_profile(path, Some(dir))?;
    take_custom_backup_dir(conn).map(|_| ())
}

#[tauri::command]
pub fn open_folder(app: AppHandle, state: State<Db>, name: String) -> Res<()> {
    if name != "backups" && name != "export" {
        return Err("not_found".into());
    }
    let dir = if name == "backups" { active_backup_folder(&app, &state)? } else { active_folder(&app, &state, &name)? };
    app.opener().open_path(dir.to_string_lossy(), None::<&str>).map_err(err)
}

#[tauri::command]
pub fn backup_folder(app: AppHandle, state: State<Db>) -> Res<String> {
    Ok(active_backup_folder(&app, &state)?.to_string_lossy().into_owned())
}

const CSV_SEPARATOR: &str = ",";

fn csv_field(value: &str) -> String {
    if value.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

fn csv_amount(minor: Option<i64>) -> String {
    match minor {
        Some(v) => {
            let sign = if v < 0 { "-" } else { "" };
            format!("{sign}{}.{:02}", v.abs() / 100, v.abs() % 100)
        }
        None => String::new(),
    }
}

fn transactions_csv(conn: &Connection, year: Option<i32>) -> rusqlite::Result<String> {
    let polish = read_settings(conn)?.get("locale").map(String::as_str) != Some("en");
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
    out.push_str(&header.map(csv_field).join(CSV_SEPARATOR));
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
            csv_amount(Some(sign * r.get::<_, i64>(6)?)),
            r.get::<_, String>(7)?,
            csv_amount(r.get::<_, Option<i64>>(8)?),
            r.get::<_, Option<String>>(9)?.unwrap_or_default(),
            csv_amount(Some(sign * r.get::<_, i64>(10)?)),
        ];
        out.push_str(&fields.iter().map(|f| csv_field(f)).collect::<Vec<_>>().join(CSV_SEPARATOR));
        out.push_str("\r\n");
    }
    Ok(out)
}

#[tauri::command]
pub fn export_csv(app: AppHandle, state: State<Db>, year: Option<i32>) -> Res<String> {
    let dir = active_folder(&app, &state, "export")?;
    with_db(&state, |conn| {
        let out = transactions_csv(conn, year)?;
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

    fn store_custom_folder(conn: &Connection, folder: &Path) {
        conn.execute("INSERT INTO settings (key, value) VALUES (?1, ?2)", params![BACKUP_DIR_KEY, folder.to_string_lossy()]).unwrap();
    }

    fn stored_custom_folder(conn: &Connection) -> Option<String> {
        read_settings(conn).unwrap().get(BACKUP_DIR_KEY).cloned()
    }

    #[test]
    fn csv_amounts_use_a_dot_and_two_decimals() {
        assert_eq!(csv_amount(Some(123456)), "1234.56");
        assert_eq!(csv_amount(Some(5)), "0.05");
        assert_eq!(csv_amount(Some(-5)), "-0.05");
        assert_eq!(csv_amount(Some(-123400)), "-1234.00");
        assert_eq!(csv_amount(Some(0)), "0.00");
        assert_eq!(csv_amount(None), "");
    }

    #[test]
    fn csv_fields_are_quoted_only_when_needed() {
        assert_eq!(csv_field("Biedronka"), "Biedronka");
        assert_eq!(csv_field("Zakupy; dom"), "Zakupy; dom");
        assert_eq!(csv_field("Chleb, masło"), "\"Chleb, masło\"");
        assert_eq!(csv_field("Sklep \"duży\""), "\"Sklep \"\"duży\"\"\"");
        assert_eq!(csv_field("linia 1\nlinia 2"), "\"linia 1\nlinia 2\"");
        assert_eq!(csv_field("a\r\nb"), "\"a\r\nb\"");
        assert_eq!(csv_field("Żółć ąęśćńź"), "Żółć ąęśćńź");
    }

    #[test]
    fn transactions_csv_uses_commas_dots_and_rfc_4180_quoting_in_both_languages() {
        let root = temp_root("csv");
        let conn = profile_conn(&root);
        with_account(&conn);
        conn.execute("INSERT INTO categories (kind, expense_class, name) VALUES ('expense', 'operating', 'Jedzenie, napoje')", []).unwrap();
        let category = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO transactions (kind, date, description, account_id, amount, rate_to_base) VALUES ('expense', '2026-11-02', 'Żabka \"duża\", róg\nul. Łąkowa', 1, 123456, 1.0)",
            [],
        )
        .unwrap();
        conn.execute("INSERT INTO transaction_lines (transaction_id, amount, category_id) VALUES (1, 123456, ?1)", params![category]).unwrap();
        conn.execute("INSERT INTO transactions (kind, date, description, account_id, amount, rate_to_base) VALUES ('income', '2025-01-05', 'Zwrot', 1, 5, 1.0)", []).unwrap();
        conn.execute("INSERT INTO transaction_lines (transaction_id, amount) VALUES (2, 5)", []).unwrap();
        conn.execute("INSERT INTO settings (key, value) VALUES ('locale', 'pl') ON CONFLICT(key) DO UPDATE SET value = excluded.value", []).unwrap();
        let polish = transactions_csv(&conn, None).unwrap();
        let body = polish.strip_prefix('\u{feff}').unwrap();
        let lines: Vec<&str> = body.split("\r\n").collect();
        assert_eq!(
            lines[0],
            "Data,Rodzaj,Opis,Konto,Konto docelowe,Kategoria,Kwota,Waluta,Kwota docelowa,Waluta docelowa,Kwota w walucie głównej"
        );
        assert_eq!(lines[1], "2025-01-05,income,Zwrot,PKO,,,0.05,PLN,,,0.05");
        assert_eq!(lines[2], "2026-11-02,expense,\"Żabka \"\"duża\"\", róg\nul. Łąkowa\",PKO,,\"Jedzenie, napoje\",-1234.56,PLN,,,-1234.56");
        assert_eq!(lines[3], "");
        assert!(!polish.contains(';'));
        conn.execute("UPDATE settings SET value = 'en' WHERE key = 'locale'", []).unwrap();
        let english = transactions_csv(&conn, Some(2026)).unwrap();
        let lines: Vec<&str> = english.strip_prefix('\u{feff}').unwrap().split("\r\n").collect();
        assert!(lines[0].starts_with("Date,Kind,Description,"));
        assert_eq!(lines.len(), 3);
        assert!(lines[1].ends_with(",-1234.56,PLN,,,-1234.56"));
        drop(conn);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn daily_backup_always_goes_to_the_default_folder_once_a_day() {
        let root = temp_root("daily-ok");
        let conn = profile_conn(&root);
        with_account(&conn);
        let default = folder_in(&root, "anna-1", "backups");
        assert_eq!(daily_backup_in(&root, "anna-1", &conn), DailyBackup::Ok);
        assert_eq!(backup_files(&default).len(), 1);
        assert_eq!(daily_backup_in(&root, "anna-1", &conn), DailyBackup::Ok);
        assert_eq!(backup_files(&default).len(), 1);
        assert_eq!(backup_folder_in(&root, "anna-1").unwrap(), default);
        drop(conn);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn stored_custom_folder_is_ignored_reported_once_and_removed() {
        let root = temp_root("custom-dropped");
        let conn = profile_conn(&root);
        with_account(&conn);
        let custom = root.join("OneDrive").join("Budget");
        fs::create_dir_all(&custom).unwrap();
        store_custom_folder(&conn, &custom);
        let default = folder_in(&root, "anna-1", "backups");
        let expected = DailyBackup::Moved { custom: custom.join("anna-1").to_string_lossy().into_owned(), used: default.to_string_lossy().into_owned() };
        assert_eq!(daily_backup_in(&root, "anna-1", &conn), expected);
        assert_eq!(backup_files(&default).len(), 1);
        assert!(names(&custom).is_empty());
        assert_eq!(stored_custom_folder(&conn), None);
        assert_eq!(daily_backup_in(&root, "anna-1", &conn), DailyBackup::Ok);
        assert_eq!(backup_folder_in(&root, "anna-1").unwrap(), default);
        drop(conn);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn stored_custom_folder_is_reported_also_without_accounts_and_kept_when_the_backup_fails() {
        let root = temp_root("custom-kept");
        let conn = profile_conn(&root);
        store_custom_folder(&conn, &root.join("OneDrive"));
        assert!(matches!(daily_backup_in(&root, "anna-1", &conn), DailyBackup::Moved { .. }));
        assert_eq!(stored_custom_folder(&conn), None);
        with_account(&conn);
        store_custom_folder(&conn, &root.join("OneDrive"));
        fs::write(root.join("Bad Boy Budget"), "x").unwrap();
        assert!(matches!(daily_backup_in(&root, "anna-1", &conn), DailyBackup::Error { .. }));
        assert!(stored_custom_folder(&conn).is_some());
        drop(conn);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn restore_drops_a_custom_folder_stored_in_the_backup() {
        let root = temp_root("restore");
        let path = root.join("budget.db");
        let mut conn = profile_conn(&root);
        let default = backup_folder_in(&root, "anna-1").unwrap();
        store_custom_folder(&conn, &root.join("OneDrive"));
        let old = write_backup(&conn, &default, "").unwrap();
        take_custom_backup_dir(&conn).unwrap();
        restore_file(&mut conn, &path, &old, &default).unwrap();
        assert_eq!(stored_custom_folder(&conn), None);
        assert!(names(&default).iter().any(|n| n.ends_with("-before-restore.db")));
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
}
