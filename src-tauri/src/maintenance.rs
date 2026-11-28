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

fn active_folder(app: &AppHandle, state: &State<Db>, name: &str) -> Res<PathBuf> {
    let id = state.active.lock().map_err(err)?.as_ref().map(|a| a.id.clone()).ok_or("no_profile")?;
    app_folder(app, &id, name)
}

fn timestamp(conn: &Connection) -> rusqlite::Result<String> {
    conn.query_row("SELECT strftime('%Y-%m-%d-%H%M%S', 'now', 'localtime')", [], |r| r.get(0))
}

fn backup_files(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .map(|entries| {
            entries
                .filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| {
                    p.extension().is_some_and(|x| x == "db")
                        && p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(BACKUP_PREFIX))
                })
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

pub fn daily_backup(app: &AppHandle, profile: &str, conn: &Connection) -> Res<()> {
    let dir = app_folder(app, profile, "backups")?;
    let today: String = conn.query_row("SELECT date('now', 'localtime')", [], |r| r.get(0)).map_err(err)?;
    let has_today = backup_files(&dir)
        .iter()
        .any(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(&format!("{BACKUP_PREFIX}{today}"))));
    let has_data: i64 = conn.query_row("SELECT COUNT(*) FROM accounts", [], |r| r.get(0)).map_err(err)?;
    if !has_today && has_data > 0 {
        write_backup(conn, &dir, "")?;
    }
    Ok(())
}

#[derive(Serialize)]
pub struct BackupFile {
    name: String,
    size: u64,
}

#[tauri::command]
pub fn backup_now(app: AppHandle, state: State<Db>) -> Res<String> {
    let dir = active_folder(&app, &state, "backups")?;
    with_conn(&state, |conn| Ok(write_backup(conn, &dir, "")?.to_string_lossy().into_owned()))
}

#[tauri::command]
pub fn list_backups(app: AppHandle, state: State<Db>) -> Res<Vec<BackupFile>> {
    let dir = active_folder(&app, &state, "backups")?;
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
    let dir = app_folder(&app, &active.id, "backups")?;
    let source = dir.join(&name);
    if name.contains(['/', '\\']) || !source.is_file() {
        return Err("not_found".into());
    }
    write_backup(&active.conn, &dir, "-before-restore")?;
    active.conn = Connection::open_in_memory().map_err(err)?;
    for suffix in ["-wal", "-shm"] {
        let _ = fs::remove_file(PathBuf::from(format!("{}{suffix}", active.path.to_string_lossy())));
    }
    fs::copy(&source, &active.path).map_err(err)?;
    active.conn = db::open(&active.path).map_err(err)?;
    state.undo.lock().map_err(err)?.clear();
    Ok(())
}

#[tauri::command]
pub fn open_folder(app: AppHandle, state: State<Db>, name: String) -> Res<()> {
    if name != "backups" && name != "export" {
        return Err("not_found".into());
    }
    let dir = active_folder(&app, &state, &name)?;
    app.opener().open_path(dir.to_string_lossy(), None::<&str>).map_err(err)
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
