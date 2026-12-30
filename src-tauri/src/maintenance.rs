use crate::commands::{Active, Db, LINE_REFUNDED, Res, err, read_settings, with_conn, with_db};
use crate::db;
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_opener::OpenerExt;

mod restore;

pub(crate) use restore::restore_active;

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

pub(crate) fn active_folder(app: &AppHandle, state: &State<Db>, name: &str) -> Res<PathBuf> {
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

pub fn create_backup(conn: &Connection, dir: &Path, suffix: &str) -> Res<PathBuf> {
    let path = dir.join(format!("{BACKUP_PREFIX}{}{suffix}.db", timestamp(conn).map_err(err)?));
    conn.execute("VACUUM INTO ?1", params![path.to_string_lossy()]).map_err(err)?;
    Ok(path)
}

pub fn backups_to_keep(conn: &Connection) -> usize {
    read_settings(conn).ok().and_then(|s| s.get("backup_keep").and_then(|v| v.parse().ok())).unwrap_or(DEFAULT_KEEP)
}

pub fn remove_old_backups(dir: &Path, keep: usize) {
    for old in backup_files(dir).into_iter().skip(keep) {
        let _ = fs::remove_file(old);
    }
}

pub fn write_backup(conn: &Connection, dir: &Path, suffix: &str) -> Res<PathBuf> {
    let path = create_backup(conn, dir, suffix)?;
    remove_old_backups(dir, backups_to_keep(conn));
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
    restore_active(&state, &files_root(&app)?, &name)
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

pub(crate) fn transactions_csv(conn: &Connection, year: Option<i32>) -> rusqlite::Result<String> {
    let polish = read_settings(conn)?.get("locale").map(String::as_str) != Some("en");
    let header = if polish {
        ["Data", "Rodzaj", "Opis", "Konto", "Konto docelowe", "Kategoria", "Podróż", "Kwota", "Waluta", "Kwota docelowa", "Waluta docelowa", "Kwota w walucie głównej", "Zwrócono", "Kwota po zwrotach w walucie głównej"]
    } else {
        ["Date", "Kind", "Description", "Account", "Target account", "Category", "Trip", "Amount", "Currency", "Target amount", "Target currency", "Amount in base currency", "Refunded", "Amount after refunds in base currency"]
    };
    let filter = year.map(|y| y.to_string()).unwrap_or_default();
    let mut stmt = conn.prepare(&format!(
        "SELECT t.date AS date, t.kind, t.description, a.name, b.name,
                COALESCE(c.name, ''), COALESCE(l.amount, t.amount), a.currency, t.amount_to, b.currency,
                CAST(ROUND(COALESCE(l.amount, t.amount) * t.rate_to_base) AS INTEGER),
                NULLIF({LINE_REFUNDED}, 0),
                CAST(ROUND((COALESCE(l.amount, t.amount) - {LINE_REFUNDED}) * t.rate_to_base) AS INTEGER),
                0 AS is_refund, t.id AS row_id, l.id AS part_id, COALESCE(p.name, '')
         FROM transactions t
         JOIN accounts a ON a.id = t.account_id
         LEFT JOIN accounts b ON b.id = t.to_account_id
         LEFT JOIN transaction_lines l ON l.transaction_id = t.id
         LEFT JOIN categories c ON c.id = l.category_id
         LEFT JOIN trips p ON p.id = l.trip_id
         WHERE ?1 = '' OR substr(t.date, 1, 4) = ?1
         UNION ALL
         SELECT r.date, 'refund', t.description, a.name, NULL, '', p.received, a.currency, NULL, NULL, NULL, NULL, NULL, 1, r.id, a.id, ''
         FROM refund_payouts p
         JOIN refunds r ON r.id = p.refund_id
         JOIN transactions t ON t.id = r.transaction_id
         JOIN accounts a ON a.id = p.account_id
         WHERE ?1 = '' OR substr(r.date, 1, 4) = ?1
         ORDER BY date, is_refund, row_id, part_id"
    ))?;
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
            r.get::<_, String>(16)?,
            csv_amount(Some(sign * r.get::<_, i64>(6)?)),
            r.get::<_, String>(7)?,
            csv_amount(r.get::<_, Option<i64>>(8)?),
            r.get::<_, Option<String>>(9)?.unwrap_or_default(),
            csv_amount(r.get::<_, Option<i64>>(10)?.map(|base| sign * base)),
            csv_amount(r.get::<_, Option<i64>>(11)?),
            csv_amount(r.get::<_, Option<i64>>(12)?.map(|net| sign * net)),
        ];
        out.push_str(&fields.iter().map(|f| csv_field(f)).collect::<Vec<_>>().join(CSV_SEPARATOR));
        out.push_str("\r\n");
    }
    Ok(out)
}

fn csv_text(header: &[&str], rows: &[Vec<String>]) -> String {
    let mut out = String::from("\u{feff}");
    for row in std::iter::once(header.iter().map(|h| h.to_string()).collect::<Vec<_>>()).chain(rows.iter().cloned()) {
        out.push_str(&row.iter().map(|f| csv_field(f)).collect::<Vec<_>>().join(CSV_SEPARATOR));
        out.push_str("\r\n");
    }
    out
}

fn csv_rows(conn: &Connection, sql: &str, year: &str, columns: usize, amounts: &[usize]) -> rusqlite::Result<Vec<Vec<String>>> {
    let mut stmt = conn.prepare(sql)?;
    let mut found = stmt.query(params![year])?;
    let mut rows = Vec::new();
    while let Some(r) = found.next()? {
        let mut row = Vec::with_capacity(columns);
        for i in 0..columns {
            row.push(if amounts.contains(&i) {
                csv_amount(r.get::<_, Option<i64>>(i)?)
            } else {
                match r.get::<_, rusqlite::types::Value>(i)? {
                    rusqlite::types::Value::Text(t) => t,
                    rusqlite::types::Value::Integer(n) => n.to_string(),
                    rusqlite::types::Value::Real(x) => x.to_string(),
                    _ => String::new(),
                }
            });
        }
        rows.push(row);
    }
    Ok(rows)
}

const TRIP_YEAR: &str = "(?1 = '' OR substr(DATE_COLUMN, 1, 4) = ?1)";

pub(crate) fn trip_csvs(conn: &Connection, year: Option<i32>) -> rusqlite::Result<Option<[(&'static str, String); 3]>> {
    let any: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM trips)", [], |r| r.get(0))?;
    if !any {
        return Ok(None);
    }
    let polish = read_settings(conn)?.get("locale").map(String::as_str) != Some("en");
    let year = year.map(|y| y.to_string()).unwrap_or_default();
    let costs_header: [&str; 9] = if polish {
        ["Podróż", "Data", "Opis", "Kategoria", "Kwota", "Waluta", "Kurs", "Kwota w walucie głównej", "Zapłacił"]
    } else {
        ["Trip", "Date", "Description", "Category", "Amount", "Currency", "Rate", "Amount in base currency", "Paid by"]
    };
    let costs = csv_rows(
        conn,
        &format!(
            "SELECT p.name, k.date, k.description,
                    COALESCE(c.name, (SELECT group_concat(name, ', ') FROM (SELECT lc.name FROM trip_cost_lines n JOIN categories lc ON lc.id = n.category_id
                                      WHERE n.trip_cost_id = k.id ORDER BY n.sort_order, n.id)), ''), k.amount, k.currency, k.rate_to_base,
                    CAST(ROUND(k.amount * k.rate_to_base) AS INTEGER), COALESCE(w.name, '')
             FROM trip_costs k JOIN trips p ON p.id = k.trip_id
             LEFT JOIN categories c ON c.id = k.category_id
             LEFT JOIN trip_participants w ON w.id = k.paid_by
             WHERE {} ORDER BY p.name, k.date, k.id",
            TRIP_YEAR.replace("DATE_COLUMN", "k.date")
        ),
        &year,
        9,
        &[4, 7],
    )?;
    let shares_header: [&str; 7] = if polish {
        ["Podróż", "Data", "Opis", "Skąd", "Osoba", "Kwota", "Waluta"]
    } else {
        ["Trip", "Date", "Description", "Source", "Person", "Amount", "Currency"]
    };
    let (linked, outside) = if polish { ("z konta", "poza kontami") } else { ("account", "outside") };
    let shares = csv_rows(
        conn,
        &format!(
            "SELECT p.name, COALESCE(t.date, k.date) AS day, COALESCE(t.description, k.description),
                    CASE WHEN s.line_id IS NULL THEN '{outside}' ELSE '{linked}' END, w.name, s.amount, COALESCE(a.currency, k.currency)
             FROM trip_cost_shares s
             JOIN trip_participants w ON w.id = s.participant_id
             JOIN trips p ON p.id = w.trip_id
             LEFT JOIN trip_costs k ON k.id = s.trip_cost_id
             LEFT JOIN transaction_lines l ON l.id = s.line_id
             LEFT JOIN transactions t ON t.id = l.transaction_id
             LEFT JOIN accounts a ON a.id = t.account_id
             WHERE {} ORDER BY p.name, day, s.id",
            TRIP_YEAR.replace("DATE_COLUMN", "COALESCE(t.date, k.date)")
        ),
        &year,
        7,
        &[5],
    )?;
    let settlements_header: [&str; 7] = if polish {
        ["Podróż", "Data", "Kto oddał", "Komu", "Kwota", "Waluta", "Kurs"]
    } else {
        ["Trip", "Date", "Paid back by", "To", "Amount", "Currency", "Rate"]
    };
    let settlements = csv_rows(
        conn,
        &format!(
            "SELECT p.name, s.date, f.name, o.name, s.amount, s.currency, s.rate_to_base
             FROM trip_settlements s JOIN trips p ON p.id = s.trip_id
             JOIN trip_participants f ON f.id = s.from_participant
             JOIN trip_participants o ON o.id = s.to_participant
             WHERE {} ORDER BY p.name, s.date, s.id",
            TRIP_YEAR.replace("DATE_COLUMN", "s.date")
        ),
        &year,
        7,
        &[4],
    )?;
    Ok(Some([
        ("trip_costs", csv_text(&costs_header, &costs)),
        ("trip_cost_shares", csv_text(&shares_header, &shares)),
        ("trip_settlements", csv_text(&settlements_header, &settlements)),
    ]))
}

#[tauri::command]
pub fn export_csv(app: AppHandle, state: State<Db>, year: Option<i32>) -> Res<String> {
    let dir = active_folder(&app, &state, "export")?;
    with_db(&state, |conn| {
        let write = |path: &Path, body: String| fs::write(path, body).map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)));
        let out = transactions_csv(conn, year)?;
        let stamp = timestamp(conn)?;
        let suffix = format!("{}{stamp}.csv", year.map(|y| format!("{y}-")).unwrap_or_default());
        let path = dir.join(format!("transactions-{suffix}"));
        write(&path, out)?;
        for (name, body) in trip_csvs(conn, year)?.into_iter().flatten() {
            write(&dir.join(format!("{name}-{suffix}")), body)?;
        }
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
    let asked_by = {
        let active = state.active.lock().map_err(err)?;
        let active = active.as_ref().ok_or("no_profile")?;
        require_pln(&active.conn)?;
        active.id.clone()
    };
    let tables: Vec<NbpTable> = ureq::get("https://api.nbp.pl/api/exchangerates/tables/A/?format=json")
        .header("Accept", "application/json")
        .config()
        .timeout_global(Some(crate::nbp::TIMEOUT))
        .build()
        .call()
        .map_err(|_| "nbp_unavailable".to_string())?
        .body_mut()
        .read_json()
        .map_err(|_| "nbp_unavailable".to_string())?;
    let table = tables.into_iter().next().ok_or("nbp_unavailable")?;
    let mut active = state.active.lock().map_err(err)?;
    save_nbp_table(active.as_mut().ok_or("nbp_profile_changed")?, &asked_by, &table)
}

fn require_pln(conn: &Connection) -> Res<()> {
    if db::base_currency(conn).map_err(err)? != "PLN" { Err("nbp_requires_pln".into()) } else { Ok(()) }
}

fn save_nbp_table(active: &mut Active, asked_by: &str, table: &NbpTable) -> Res<String> {
    if active.id != asked_by {
        return Err("nbp_profile_changed".into());
    }
    require_pln(&active.conn)?;
    let tx = active.conn.transaction().map_err(err)?;
    {
        let conn = &tx;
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
    }
    tx.commit().map_err(err)?;
    Ok(table.effective_date.clone())
}

#[cfg(test)]
mod tests {
    use super::restore::tests::restored;
    use super::*;
    use crate::commands::Active;
    use crate::db::upgrade_tests::{foreign_keys_on, snapshot, upgraded, version, version_ten};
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
    fn nbp_rates_are_saved_only_into_the_profile_that_asked_with_a_pln_base() {
        let root = temp_root("nbp");
        let mut active = Active { id: "home-1".into(), path: root.join("budget.db"), conn: profile_conn(&root) };
        let table = NbpTable {
            effective_date: "2026-03-02".into(),
            rates: vec![
                NbpRate { currency: "euro".into(), code: "EUR".into(), mid: 4.2512 },
                NbpRate { currency: "dolar amerykański".into(), code: "USD".into(), mid: 3.9821 },
            ],
        };
        let stored = |conn: &Connection| -> (i64, Option<String>) {
            let rates = conn.query_row("SELECT COUNT(*) FROM exchange_rates WHERE source = 'nbp'", [], |r| r.get(0)).unwrap();
            (rates, read_settings(conn).unwrap().get("nbp_last_fetch").cloned())
        };

        assert_eq!(save_nbp_table(&mut active, "other-2", &table).unwrap_err(), "nbp_profile_changed");
        assert_eq!(stored(&active.conn), (0, None));

        active.conn.execute("INSERT OR IGNORE INTO currencies (code, name, is_base) VALUES ('EUR', 'euro', 0)", []).unwrap();
        active.conn.execute("UPDATE currencies SET is_base = (code = 'EUR')", []).unwrap();
        assert_eq!(save_nbp_table(&mut active, "home-1", &table).unwrap_err(), "nbp_requires_pln");
        assert_eq!(stored(&active.conn), (0, None));

        active.conn.execute("UPDATE currencies SET is_base = (code = 'PLN')", []).unwrap();
        assert_eq!(save_nbp_table(&mut active, "home-1", &table).unwrap(), "2026-03-02");
        let (count, last) = stored(&active.conn);
        assert_eq!(count, 2);
        assert!(last.is_some());
        let eur: f64 = active.conn.query_row("SELECT rate FROM exchange_rates WHERE currency = 'EUR' AND date = '2026-03-02'", [], |r| r.get(0)).unwrap();
        assert_eq!(eur, 4.2512);
        drop(active);
        fs::remove_dir_all(&root).ok();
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
            "Data,Rodzaj,Opis,Konto,Konto docelowe,Kategoria,Podróż,Kwota,Waluta,Kwota docelowa,Waluta docelowa,Kwota w walucie głównej,Zwrócono,Kwota po zwrotach w walucie głównej"
        );
        assert_eq!(lines[1], "2025-01-05,income,Zwrot,PKO,,,,0.05,PLN,,,0.05,,0.05");
        assert_eq!(lines[2], "2026-11-02,expense,\"Żabka \"\"duża\"\", róg\nul. Łąkowa\",PKO,,\"Jedzenie, napoje\",,-1234.56,PLN,,,-1234.56,,-1234.56");
        assert_eq!(lines[3], "");
        assert!(!polish.contains(';'));
        conn.execute("UPDATE settings SET value = 'en' WHERE key = 'locale'", []).unwrap();
        let english = transactions_csv(&conn, Some(2026)).unwrap();
        let lines: Vec<&str> = english.strip_prefix('\u{feff}').unwrap().split("\r\n").collect();
        assert!(lines[0].starts_with("Date,Kind,Description,"));
        assert_eq!(lines.len(), 3);
        assert!(lines[1].ends_with(",-1234.56,PLN,,,-1234.56,,-1234.56"));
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
        let conn = profile_conn(&root);
        let default = backup_folder_in(&root, "anna-1").unwrap();
        store_custom_folder(&conn, &root.join("OneDrive"));
        let old = write_backup(&conn, &default, "").unwrap();
        take_custom_backup_dir(&conn).unwrap();
        let conn = restored(Active { id: "anna-1".into(), path, conn }, &old, &default);
        assert_eq!(stored_custom_folder(&conn), None);
        assert!(names(&default).iter().any(|n| n.ends_with("-before-restore.db")));
        drop(conn);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn restoring_a_version_ten_backup_upgrades_it_with_its_data() {
        let root = temp_root("restore-ten");
        let path = root.join("budget.db");
        let source = root.join("backup-2026-11-30-080000.db");
        let old_rows = snapshot(&version_ten(&source));
        let source_bytes = fs::read(&source).unwrap();
        let conn = profile_conn(&root);
        let backups = backup_folder_in(&root, "anna-1").unwrap();
        let conn = restored(Active { id: "anna-1".into(), path, conn }, &source, &backups);
        assert_eq!(version(&conn), db::schema_version());
        assert!(foreign_keys_on(&conn));
        assert_eq!(snapshot(&conn), upgraded(&old_rows));
        assert!(names(&backups).iter().any(|n| n.ends_with("-before-0011.db")));
        assert_eq!(fs::read(&source).unwrap(), source_bytes);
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

    #[test]
    fn transactions_csv_lists_refunds_and_its_net_column_adds_up_to_the_expenses_of_the_app() {
        use crate::refunds::{RefundInput, RefundPayoutInput, add_refund, tests::insert_older_refund};
        let mut conn = db::open(Path::new(":memory:")).unwrap();
        conn.execute_batch(
            "INSERT INTO accounts (id, name, type, currency, opening_date) VALUES (1, 'PKO', 'current', 'PLN', '2025-01-01'), (2, 'Euro', 'current', 'EUR', '2025-01-01');
             INSERT INTO categories (id, kind, expense_class, name) VALUES (1, 'expense', 'operating', 'Food'), (2, 'expense', 'capital', 'Boots'), (3, 'income', NULL, 'Pay');
             INSERT INTO transactions (id, kind, date, description, account_id, to_account_id, amount, amount_to, rate_to_base) VALUES
                (1, 'expense', '2025-12-10', 'Buty, zimowe', 1, NULL, 15000, NULL, 1.0), (2, 'expense', '2026-04-15', '', 2, NULL, 101, NULL, 4.2537),
                (3, 'income', '2026-06-01', '', 1, NULL, 900, NULL, 1.0), (4, 'transfer', '2026-06-02', '', 1, 2, 500, 110, 1.0);
             INSERT INTO transaction_lines (id, transaction_id, amount, category_id) VALUES (1, 1, 10000, 1), (2, 1, 5000, 2), (3, 2, 101, 1), (4, 3, 900, 3);",
        )
        .unwrap();
        let mut refund = |transaction_id: i64, date: &str, line_id: i64, payouts: &[(i64, i64, Option<i64>)]| {
            let payouts = payouts.iter().map(|p| RefundPayoutInput { account_id: p.0, amount: p.1, received: p.2 }).collect();
            add_refund(&mut conn, &RefundInput { transaction_id, line_id, date: date.into(), payouts }, "2026-11-30").unwrap();
        };
        refund(1, "2026-02-01", 2, &[(1, 5000, None)]);
        refund(1, "2026-01-05", 1, &[(2, 1000, Some(230)), (1, 3000, None)]);
        refund(2, "2026-06-01", 3, &[(2, 33, None)]);
        let body = |year: Option<i32>| transactions_csv(&conn, year).unwrap().lines().skip(1).map(String::from).collect::<Vec<_>>();
        let expected = [
            "2025-12-10,expense,\"Buty, zimowe\",PKO,,Food,,-100.00,PLN,,,-100.00,40.00,-60.00",
            "2025-12-10,expense,\"Buty, zimowe\",PKO,,Boots,,-50.00,PLN,,,-50.00,50.00,0.00",
            "2026-01-05,refund,\"Buty, zimowe\",PKO,,,,30.00,PLN,,,,,",
            "2026-01-05,refund,\"Buty, zimowe\",Euro,,,,2.30,EUR,,,,,",
            "2026-02-01,refund,\"Buty, zimowe\",PKO,,,,50.00,PLN,,,,,",
            "2026-04-15,expense,,Euro,,Food,,-1.01,EUR,,,-4.30,0.33,-2.89",
            "2026-06-01,income,,PKO,,Pay,,9.00,PLN,,,9.00,,9.00",
            "2026-06-01,refund,,Euro,,,,0.33,EUR,,,,,",
            "2026-06-02,transfer,,PKO,Euro,,,5.00,PLN,1.10,EUR,5.00,,5.00",
        ];
        assert_eq!(body(None), expected);
        assert_eq!(body(Some(2025)), expected[..2]);
        assert_eq!(body(Some(2026)), expected[2..]);
        for (year, expenses) in [(2025, 6000), (2026, 289)] {
            let net: f64 = body(Some(year)).iter().filter(|row| row.contains(",expense,")).map(|row| row.rsplit(',').next().unwrap().parse::<f64>().unwrap()).sum();
            let app = serde_json::to_value(crate::commands::year_summary_total(&conn, year).unwrap()).unwrap();
            let shown = app["operating_expenses"].as_i64().unwrap() + app["capital_expenses"].as_i64().unwrap();
            assert_eq!(((-net * 100.0).round() as i64, shown), (expenses, expenses));
        }
        assert_eq!(crate::commands::account_balance(&conn, 1, "2026-12-31").unwrap(), -10000 - 5000 + 3000 + 5000 + 900 - 500);
        assert_eq!(crate::commands::account_balance(&conn, 2, "2026-12-31").unwrap(), 230 - 101 + 33 + 110);
        conn.execute_batch(
            "INSERT INTO transactions (id, kind, date, description, account_id, amount, rate_to_base) VALUES (5, 'expense', '2027-01-10', 'Split', 1, 3000, 1.0);
             INSERT INTO transaction_lines (id, transaction_id, amount, category_id) VALUES (5, 5, 1000, 1), (6, 5, 2000, 2);",
        )
        .unwrap();
        insert_older_refund(&conn, 5, "2027-02-01", &[(5, 400), (6, 2000)], &[(2, 400, 90), (1, 2000, 2000)]);
        let older = [
            "2027-01-10,expense,Split,PKO,,Food,,-10.00,PLN,,,-10.00,4.00,-6.00",
            "2027-01-10,expense,Split,PKO,,Boots,,-20.00,PLN,,,-20.00,20.00,0.00",
            "2027-02-01,refund,Split,PKO,,,,20.00,PLN,,,,,",
            "2027-02-01,refund,Split,Euro,,,,0.90,EUR,,,,,",
        ];
        assert_eq!(body(Some(2027)), older);
        conn.execute("UPDATE settings SET value = 'en' WHERE key = 'locale'", []).unwrap();
        assert!(transactions_csv(&conn, None).unwrap().lines().next().unwrap().ends_with(",Amount in base currency,Refunded,Amount after refunds in base currency"));
    }

    #[test]
    fn the_csv_export_names_the_trip_and_lists_outside_costs_shares_and_repayments_separately() {
        let conn = db::open(Path::new(":memory:")).unwrap();
        assert!(trip_csvs(&conn, None).unwrap().is_none());
        conn.execute_batch(
            "INSERT INTO accounts (id, name, type, currency, opening_date) VALUES (1, 'PKO', 'current', 'PLN', '2026-01-01');
             INSERT INTO categories (id, kind, expense_class, name, scope) VALUES (1, 'expense', 'operating', 'Meals', 'trip');
             INSERT INTO trips (id, name, people) VALUES (5, 'Lisbon', 2);
             INSERT INTO trip_participants (id, trip_id, name, is_me, sort_order) VALUES (21, 5, 'Me', 1, 0), (22, 5, 'Ana', 0, 1);
             INSERT INTO transactions (id, kind, date, description, account_id, amount, rate_to_base) VALUES (1, 'expense', '2026-05-12', 'Dinner', 1, 8000, 1.0);
             INSERT INTO transaction_lines (id, transaction_id, amount, category_id, trip_id) VALUES (1, 1, 8000, 1, 5);
             INSERT INTO trip_costs (id, trip_id, date, description, category_id, amount, currency, rate_to_base, paid_by) VALUES (1, 5, '2026-05-13', 'Hotel', 1, 30000, 'PLN', 1.0, 22);
             INSERT INTO trip_cost_shares (line_id, trip_cost_id, participant_id, amount) VALUES (1, NULL, 21, NULL), (1, NULL, 22, NULL), (NULL, 1, 21, 10000), (NULL, 1, 22, 20000);
             INSERT INTO trip_settlements (trip_id, from_participant, to_participant, date, amount, currency, rate_to_base) VALUES (5, 22, 21, '2026-05-20', 4000, 'PLN', 1.0);
             INSERT INTO settings (key, value) VALUES ('locale', 'en') ON CONFLICT(key) DO UPDATE SET value = excluded.value;",
        )
        .unwrap();
        let rows = transactions_csv(&conn, None).unwrap();
        assert!(rows.lines().next().unwrap().contains(",Category,Trip,Amount,"));
        assert_eq!(rows.lines().nth(1).unwrap(), "2026-05-12,expense,Dinner,PKO,,Meals,Lisbon,-80.00,PLN,,,-80.00,,-80.00");
        let [costs, shares, settlements] = trip_csvs(&conn, Some(2026)).unwrap().unwrap();
        assert_eq!(
            costs.1.strip_prefix('\u{feff}').unwrap(),
            "Trip,Date,Description,Category,Amount,Currency,Rate,Amount in base currency,Paid by\r\nLisbon,2026-05-13,Hotel,Meals,300.00,PLN,1,300.00,Ana\r\n"
        );
        assert_eq!(
            shares.1.lines().skip(1).collect::<Vec<_>>(),
            ["Lisbon,2026-05-12,Dinner,account,Me,,PLN", "Lisbon,2026-05-12,Dinner,account,Ana,,PLN", "Lisbon,2026-05-13,Hotel,outside,Me,100.00,PLN", "Lisbon,2026-05-13,Hotel,outside,Ana,200.00,PLN"]
        );
        assert_eq!(settlements.1.lines().nth(1).unwrap(), "Lisbon,2026-05-20,Ana,Me,40.00,PLN,1");
        assert_eq!((costs.0, shares.0, settlements.0), ("trip_costs", "trip_cost_shares", "trip_settlements"));
        assert_eq!(trip_csvs(&conn, Some(2025)).unwrap().unwrap()[0].1.lines().count(), 1);
    }
}
