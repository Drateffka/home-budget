use crate::bank_import::links::RowLinks;
use crate::bank_import::numbers;
use crate::bank_import::session::{ImportSessions, ROW_ACCOUNTS_KEY, forget_row_account};
use crate::db;
use crate::import_rules;
use crate::property_categories;
use crate::refunds::{self, UndoCheck};
use rusqlite::types::Value;
use rusqlite::{Connection, OptionalExtension, named_params, params};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use tauri::State;

pub struct Active {
    pub id: String,
    pub path: std::path::PathBuf,
    pub conn: Connection,
}

pub struct Db {
    pub base: std::path::PathBuf,
    pub active: Mutex<Option<Active>>,
    pub undo: Mutex<UndoLog>,
    pub import: Mutex<ImportSessions>,
}

impl Db {
    pub fn new(base: std::path::PathBuf) -> Db {
        Db { base, active: Mutex::default(), undo: Mutex::default(), import: Mutex::default() }
    }

    pub fn clear_undo_and_import(&self) -> Res<()> {
        self.undo.lock().map_err(err)?.clear();
        self.import.lock().map_err(err)?.clear();
        Ok(())
    }
}

pub type Res<T> = Result<T, String>;

pub fn err<E: ToString>(error: E) -> String {
    error.to_string()
}

const UNDO_LIMIT: usize = 10;
const KEPT_AFTER_UNDO_ERROR: &[&str] = &["undo_blocked", "refund_undo_conflict", "account_number_undo_conflict"];

#[derive(Debug)]
pub(crate) struct Rows {
    table: &'static str,
    columns: Vec<String>,
    values: Vec<Vec<Value>>,
}

#[derive(Debug)]
pub struct Deleted {
    kind: &'static str,
    rows: Vec<Rows>,
    occurrences: Vec<(i64, String, i64)>,
    check: Option<UndoCheck>,
    pub(crate) import_links: RowLinks,
}

struct UndoEntry {
    token: u64,
    profile: String,
    deleted: Deleted,
}

#[derive(Default)]
pub struct UndoLog {
    next: u64,
    entries: Vec<UndoEntry>,
}

impl UndoLog {
    pub(crate) fn push(&mut self, profile: &str, deleted: Deleted) -> u64 {
        self.next += 1;
        self.entries.push(UndoEntry { token: self.next, profile: profile.to_string(), deleted });
        if self.entries.len() > UNDO_LIMIT {
            self.entries.remove(0);
        }
        self.next
    }

    fn position(&self, profile: &str, token: u64) -> Res<usize> {
        Ok(self.entries.iter().position(|e| e.token == token && e.profile == profile).ok_or("undo_expired")?)
    }

    pub(crate) fn undo(&mut self, conn: &mut Connection, profile: &str, token: u64) -> Res<&'static str> {
        let index = self.position(profile, token)?;
        let result = restore(conn, &self.entries[index].deleted);
        if !matches!(&result, Err(e) if KEPT_AFTER_UNDO_ERROR.contains(&e.as_str())) {
            self.entries.remove(index);
        }
        result
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }
}

pub(crate) fn rows_of(conn: &Connection, table: &'static str, key: &str, id: i64) -> Res<Rows> {
    rows_where(conn, table, &format!("{key} = ?1"), id)
}

pub(crate) fn rows_where(conn: &Connection, table: &'static str, condition: &str, id: i64) -> Res<Rows> {
    let mut stmt = conn.prepare(&format!("SELECT * FROM {table} WHERE {condition}")).map_err(err)?;
    let columns: Vec<String> = stmt.column_names().map(|c| c.to_string()).collect();
    let count = columns.len();
    let values = stmt
        .query_map(params![id], |r| (0..count).map(|i| r.get::<_, Value>(i)).collect())
        .map_err(err)?
        .collect::<rusqlite::Result<_>>()
        .map_err(err)?;
    Ok(Rows { table, columns, values })
}

fn undo_error(error: rusqlite::Error) -> String {
    match error.sqlite_error_code() {
        Some(rusqlite::ErrorCode::ConstraintViolation) if error.sqlite_extended_error_code() == Some(rusqlite::ffi::SQLITE_CONSTRAINT_FOREIGNKEY) => "undo_blocked".into(),
        Some(rusqlite::ErrorCode::ConstraintViolation) => "undo_expired".into(),
        _ => err(error),
    }
}

fn restore(conn: &mut Connection, deleted: &Deleted) -> Res<&'static str> {
    let tx = conn.transaction().map_err(err)?;
    deleted.import_links.ensure_unchanged(&tx)?;
    if let Some(check) = &deleted.check {
        check.ensure_restorable(&tx)?;
    }
    ensure_numbers_free(&tx, deleted)?;
    for rows in deleted.rows.iter().filter(|r| r.table == "accounts") {
        let name = rows.columns.iter().position(|c| c == "name").ok_or("undo_expired")?;
        for values in &rows.values {
            if let Value::Text(text) = &values[name] {
                ensure_account_name_free(&tx, None, text).map_err(|_| "undo_expired")?;
            }
        }
    }
    for rows in &deleted.rows {
        let columns: Vec<String> = rows.columns.iter().map(|c| format!("\"{c}\"")).collect();
        let sql = format!("INSERT INTO {} ({}) VALUES ({})", rows.table, columns.join(", "), vec!["?"; columns.len()].join(", "));
        for values in &rows.values {
            tx.execute(&sql, rusqlite::params_from_iter(values)).map_err(undo_error)?;
        }
    }
    for (rule, date, transaction) in &deleted.occurrences {
        tx.execute(
            "UPDATE recurring_occurrences SET transaction_id = ?3 WHERE rule_id = ?1 AND date = ?2 AND transaction_id IS NULL",
            params![rule, date, transaction],
        )
        .map_err(err)?;
    }
    deleted.import_links.restore(&tx)?;
    tx.commit().map_err(err)?;
    Ok(deleted.kind)
}

fn ensure_numbers_free(conn: &Connection, deleted: &Deleted) -> Res<()> {
    for rows in deleted.rows.iter().filter(|r| r.table == "bank_accounts") {
        let column = rows.columns.iter().position(|c| c == "number").ok_or("undo_expired")?;
        for values in &rows.values {
            if let Value::Text(number) = &values[column]
                && numbers::is_saved(conn, number)?
            {
                return Err("account_number_undo_conflict".into());
            }
        }
    }
    Ok(())
}

pub(crate) fn deleted_rows(kind: &'static str, table: &'static str, columns: &[&str], values: Vec<Vec<Value>>) -> Deleted {
    let rows = Rows { table, columns: columns.iter().map(|c| c.to_string()).collect(), values };
    deleted(kind, vec![rows], None)
}

pub(crate) fn deleted(kind: &'static str, rows: Vec<Rows>, check: Option<UndoCheck>) -> Deleted {
    Deleted { kind, rows, occurrences: Vec::new(), check, import_links: RowLinks::default() }
}

pub(crate) fn deleted_transactions(kind: &'static str, rows: Vec<Rows>, occurrences: Vec<(i64, String, i64)>, import_links: RowLinks) -> Deleted {
    Deleted { kind, rows, occurrences, check: None, import_links }
}

pub(crate) fn delete_with_undo(state: &State<Db>, remove: impl FnOnce(&mut Connection) -> Res<Deleted>) -> Res<u64> {
    let mut active = state.active.lock().map_err(err)?;
    let active = active.as_mut().ok_or("no_profile")?;
    let deleted = remove(&mut active.conn)?;
    Ok(state.undo.lock().map_err(err)?.push(&active.id, deleted))
}

#[tauri::command]
pub fn undo_delete(state: State<Db>, token: u64) -> Res<String> {
    let mut active = state.active.lock().map_err(err)?;
    let active = active.as_mut().ok_or("no_profile")?;
    state.undo.lock().map_err(err)?.undo(&mut active.conn, &active.id, token).map(String::from)
}

pub fn with_conn<T>(state: &State<Db>, f: impl FnOnce(&mut Connection) -> Res<T>) -> Res<T> {
    let mut active = state.active.lock().map_err(err)?;
    let active = active.as_mut().ok_or("no_profile")?;
    f(&mut active.conn)
}

pub fn with_db<T>(state: &State<Db>, f: impl FnOnce(&mut Connection) -> rusqlite::Result<T>) -> Res<T> {
    with_conn(state, |conn| f(conn).map_err(err))
}

pub(crate) fn month_end(month: &str) -> String {
    let (year, mon) = parse_month(month);
    let days = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let last = if mon == 2 && leap { 29 } else { days[(mon - 1) as usize] };
    format!("{year:04}-{mon:02}-{last:02}")
}

fn parse_month(month: &str) -> (i32, i32) {
    let year = month.get(0..4).and_then(|s| s.parse().ok()).unwrap_or(1970);
    let mon = month.get(5..7).and_then(|s| s.parse().ok()).unwrap_or(1);
    (year, mon)
}

pub(crate) fn shift_month(month: &str, delta: i32) -> String {
    let (year, mon) = parse_month(month);
    let index = year * 12 + (mon - 1) + delta;
    format!("{:04}-{:02}", index.div_euclid(12), index.rem_euclid(12) + 1)
}

#[derive(Serialize)]
pub struct AppState {
    initialized: bool,
    settings: HashMap<String, String>,
    base_currency: String,
    onboarding: bool,
}

pub const ONBOARDING_KEY: &str = "onboarding_done";

pub fn read_settings(conn: &Connection) -> rusqlite::Result<HashMap<String, String>> {
    let mut stmt = conn.prepare("SELECT key, value FROM settings")?;
    let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
    rows.collect()
}

#[tauri::command]
pub fn app_state(state: State<Db>) -> Res<AppState> {
    with_db(&state, |conn| read_app_state(conn))
}

pub(crate) fn read_app_state(conn: &Connection) -> rusqlite::Result<AppState> {
    let count: i64 = conn.query_row("SELECT COUNT(*) FROM categories", [], |r| r.get(0))?;
    let mut settings = read_settings(conn)?;
    settings.remove(ROW_ACCOUNTS_KEY);
    Ok(AppState { initialized: count > 0, settings, base_currency: db::base_currency(conn)?, onboarding: needs_onboarding(conn)? })
}

pub fn needs_onboarding(conn: &Connection) -> rusqlite::Result<bool> {
    let pending: Option<String> =
        conn.query_row("SELECT value FROM settings WHERE key = ?1", params![ONBOARDING_KEY], |r| r.get(0)).optional()?;
    if pending.as_deref() != Some("0") {
        return Ok(false);
    }
    let accounts: i64 = conn.query_row("SELECT COUNT(*) FROM accounts", [], |r| r.get(0))?;
    Ok(accounts == 0)
}

#[tauri::command]
pub fn set_base_currency(state: State<Db>, code: String) -> Res<()> {
    with_conn(&state, |conn| change_base_currency(conn, &code))
}

fn change_base_currency(conn: &mut Connection, code: &str) -> Res<()> {
    let known: i64 = conn.query_row("SELECT COUNT(*) FROM currencies WHERE code = ?1", params![code], |r| r.get(0)).map_err(err)?;
    if known == 0 {
        return Err("not_found".into());
    }
    if db::base_currency(conn).map_err(err)? == code {
        return Ok(());
    }
    let transactions: i64 = conn.query_row("SELECT COUNT(*) FROM transactions", [], |r| r.get(0)).map_err(err)?;
    if transactions > 0 {
        return Err("base_currency_locked".into());
    }
    let tx = conn.transaction().map_err(err)?;
    write_base_currency_in(&tx, code)?;
    tx.commit().map_err(err)
}

pub(crate) fn write_base_currency_in(tx: &Connection, code: &str) -> Res<()> {
    tx.execute("UPDATE currencies SET is_base = CASE WHEN code = ?1 THEN 1 ELSE 0 END", params![code]).map_err(err)?;
    tx.execute("DELETE FROM exchange_rates", []).map_err(err)?;
    if code != "PLN" {
        tx.execute("UPDATE settings SET value = '0' WHERE key = 'nbp_enabled'", []).map_err(err)?;
    }
    Ok(())
}

#[tauri::command]
pub fn complete_onboarding(state: State<Db>, accounts: Vec<AccountInput>) -> Res<()> {
    with_conn(&state, |conn| finish_onboarding(conn, &accounts))
}

fn finish_onboarding(conn: &mut Connection, accounts: &[AccountInput]) -> Res<()> {
    let tx = conn.transaction().map_err(err)?;
    for account in accounts {
        write_account(&tx, None, account)?;
    }
    tx.execute(
        "INSERT INTO settings (key, value) VALUES (?1, '1') ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![ONBOARDING_KEY],
    )
    .map_err(err)?;
    tx.commit().map_err(err)
}

#[tauri::command]
pub fn set_setting(state: State<Db>, key: String, value: String) -> Res<()> {
    with_conn(&state, |conn| write_setting(conn, &key, &value))
}

pub(crate) fn write_setting(conn: &Connection, key: &str, value: &str) -> Res<()> {
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )
    .map_err(err)?;
    Ok(())
}

const GROUP_SCOPES: [&str; 3] = ["property_group", "vehicle_group", "trip_group"];
const ASSET_SCOPES: [&str; 3] = ["property", "vehicle", "trip"];

#[derive(Serialize, Debug)]
pub struct Currency {
    code: String,
    name: String,
    is_base: bool,
    rate: Option<f64>,
    rate_date: Option<String>,
    nbp: bool,
    in_use: bool,
    manual_rate: bool,
}

#[tauri::command]
pub fn list_currencies(state: State<Db>) -> Res<Vec<Currency>> {
    with_db(&state, |conn| currencies(conn))
}

fn currencies(conn: &Connection) -> rusqlite::Result<Vec<Currency>> {
    let mut stmt = conn.prepare(
        "SELECT c.code, c.name, c.is_base,
                (SELECT rate FROM exchange_rates r WHERE r.currency = c.code ORDER BY date DESC LIMIT 1),
                (SELECT date FROM exchange_rates r WHERE r.currency = c.code ORDER BY date DESC LIMIT 1),
                EXISTS (SELECT 1 FROM exchange_rates r WHERE r.currency = c.code AND r.source = 'nbp'),
                EXISTS (SELECT 1 FROM accounts a WHERE a.currency = c.code)
                    OR EXISTS (SELECT 1 FROM assets a WHERE a.currency = c.code)
                    OR EXISTS (SELECT 1 FROM leasing_contracts l WHERE l.currency = c.code)
                    OR EXISTS (SELECT 1 FROM trip_costs tc WHERE tc.currency = c.code)
                    OR EXISTS (SELECT 1 FROM trip_settlements ts WHERE ts.currency = c.code),
                EXISTS (SELECT 1 FROM exchange_rates r WHERE r.currency = c.code AND r.source <> 'nbp')
         FROM currencies c ORDER BY c.is_base DESC, c.code",
    )?;
    let rows = stmt.query_map([], |r| {
        let code: String = r.get(0)?;
        let fetched: bool = r.get(5)?;
        Ok(Currency {
            nbp: fetched || db::is_nbp_currency(&code),
            code,
            name: r.get(1)?,
            is_base: r.get(2)?,
            rate: r.get(3)?,
            rate_date: r.get(4)?,
            in_use: r.get(6)?,
            manual_rate: r.get(7)?,
        })
    })?;
    rows.collect()
}

#[tauri::command]
pub fn add_currency(state: State<Db>, code: String, name: String) -> Res<String> {
    with_conn(&state, |conn| insert_currency(conn, &code, &name))
}

pub(crate) fn currency_code(text: &str) -> Option<String> {
    let code = text.trim().to_uppercase();
    (code.len() == 3 && code.chars().all(|c| c.is_ascii_uppercase())).then_some(code)
}

pub(crate) fn insert_currency(conn: &Connection, code: &str, name: &str) -> Res<String> {
    let code = currency_code(code).ok_or("invalid_currency_code")?;
    let name = name.trim();
    if name.is_empty() {
        return Err("name_required".into());
    }
    let exists: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM currencies WHERE code = ?1)", params![code], |r| r.get(0)).map_err(err)?;
    if exists || db::is_nbp_currency(&code) {
        return Err("currency_exists".into());
    }
    conn.execute("INSERT INTO currencies (code, name, is_base) VALUES (?1, ?2, 0)", params![code, name]).map_err(err)?;
    Ok(code)
}

#[tauri::command]
pub fn delete_currency(state: State<Db>, code: String) -> Res<()> {
    with_conn(&state, |conn| remove_currency(conn, &code))
}

fn remove_currency(conn: &mut Connection, code: &str) -> Res<()> {
    let currency = currencies(conn).map_err(err)?.into_iter().find(|c| c.code == code).ok_or("not_found")?;
    if currency.nbp || currency.is_base {
        return Err("currency_not_custom".into());
    }
    if currency.in_use {
        return Err("currency_in_use".into());
    }
    let tx = conn.transaction().map_err(err)?;
    tx.execute("DELETE FROM exchange_rates WHERE currency = ?1", params![code]).map_err(err)?;
    tx.execute("DELETE FROM currencies WHERE code = ?1", params![code]).map_err(err)?;
    tx.commit().map_err(err)
}

#[tauri::command]
pub fn set_rate(state: State<Db>, currency: String, date: String, rate: f64) -> Res<()> {
    if rate <= 0.0 {
        return Err("invalid_rate".into());
    }
    with_db(&state, |conn| {
        conn.execute(
            "INSERT INTO exchange_rates (currency, date, rate, source) VALUES (?1, ?2, ?3, 'manual')
             ON CONFLICT(currency, date) DO UPDATE SET rate = excluded.rate, source = 'manual'",
            params![currency, date, rate],
        )?;
        Ok(())
    })
}

#[derive(Serialize)]
pub struct Account {
    id: i64,
    name: String,
    #[serde(rename = "type")]
    account_type: String,
    loan_direction: Option<String>,
    counterparty: Option<String>,
    due_date: Option<String>,
    currency: String,
    opening_balance: i64,
    opening_date: String,
    notes: String,
    archived: bool,
    balance: i64,
    current_balance: i64,
    base_balance: Option<i64>,
    month_change: i64,
    in_use: bool,
    paired: bool,
    investment_name: Option<String>,
}

#[derive(Deserialize)]
pub struct AccountInput {
    pub(crate) name: String,
    #[serde(rename = "type")]
    pub(crate) account_type: String,
    pub(crate) loan_direction: Option<String>,
    pub(crate) counterparty: Option<String>,
    pub(crate) due_date: Option<String>,
    pub(crate) currency: String,
    pub(crate) opening_balance: i64,
    pub(crate) opening_date: String,
    pub(crate) notes: String,
    pub(crate) number: Option<String>,
}

pub(crate) fn account_balance(conn: &Connection, id: i64, until: &str) -> rusqlite::Result<i64> {
    conn.query_row(
        "SELECT a.opening_balance + COALESCE((SELECT SUM(delta) FROM account_movements m WHERE m.account_id = ?1 AND m.date <= ?2), 0)
         FROM accounts a WHERE a.id = ?1",
        params![id, until],
        |r| r.get(0),
    )
}

const ACCOUNT_USES: &str = "(SELECT COUNT(*) FROM transactions WHERE account_id = a.id OR to_account_id = a.id)
     + (SELECT COUNT(*) FROM transaction_lines WHERE to_account_id = a.id)
     + (SELECT COUNT(*) FROM refund_payouts WHERE account_id = a.id)
     + (SELECT COUNT(*) FROM goals WHERE account_id = a.id)
     + (SELECT COUNT(*) FROM import_rows WHERE account_id = a.id)
     + (SELECT COUNT(*) FROM import_rules WHERE account_id = a.id)
     + (SELECT COUNT(*) FROM recurring_rules r WHERE json_extract(r.template, '$.account_id') = a.id OR json_extract(r.template, '$.to_account_id') = a.id)";

#[tauri::command]
pub fn list_accounts(state: State<Db>, month: String, from_month: Option<String>) -> Res<Vec<Account>> {
    with_db(&state, |conn| query_accounts(conn, &month, from_month.as_deref()))
}

pub(crate) fn query_accounts(conn: &Connection, month: &str, from_month: Option<&str>) -> rusqlite::Result<Vec<Account>> {
    let end = month_end(month);
    let prev_end = month_end(&shift_month(from_month.unwrap_or(month), -1));
    let mut stmt = conn.prepare(&format!(
        "SELECT id, name, type, loan_direction, counterparty, due_date, currency, opening_balance, opening_date, notes, archived_at IS NOT NULL,
                {ACCOUNT_USES} > 0, EXISTS (SELECT 1 FROM assets s WHERE s.account_id = a.id),
                (SELECT s.name FROM assets s WHERE s.account_id = a.id)
         FROM accounts a ORDER BY archived_at IS NOT NULL, sort_order, name"
    ))?;
    let rows = stmt.query_map([], |r| {
        Ok(Account {
            id: r.get(0)?,
            name: r.get(1)?,
            account_type: r.get(2)?,
            loan_direction: r.get(3)?,
            counterparty: r.get(4)?,
            due_date: r.get(5)?,
            currency: r.get(6)?,
            opening_balance: r.get(7)?,
            opening_date: r.get(8)?,
            notes: r.get(9)?,
            archived: r.get(10)?,
            balance: 0,
            current_balance: 0,
            base_balance: None,
            month_change: 0,
            in_use: r.get(11)?,
            paired: r.get(12)?,
            investment_name: r.get(13)?,
        })
    })?;
    let mut accounts: Vec<Account> = rows.collect::<rusqlite::Result<_>>()?;
    for account in accounts.iter_mut() {
        account.balance = account_balance(conn, account.id, &end)?;
        account.month_change = account.balance - account_balance(conn, account.id, &prev_end)?;
        account.current_balance = account_balance(conn, account.id, "9999-12-31")?;
        account.base_balance = db::value_rate(conn, &account.currency, &end)?
            .map(|rate| (account.balance as f64 * rate).round() as i64);
    }
    Ok(accounts)
}

fn validate_account(input: &AccountInput) -> Res<()> {
    if input.name.trim().is_empty() {
        return Err("name_required".into());
    }
    if input.account_type == "loan" && input.loan_direction.is_none() {
        return Err("loan_direction_required".into());
    }
    Ok(())
}

fn ensure_account_name_free(conn: &Connection, id: Option<i64>, name: &str) -> Res<()> {
    let wanted = name.trim().to_lowercase();
    let mut stmt = conn.prepare("SELECT id, name FROM accounts").map_err(err)?;
    let rows = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))).map_err(err)?;
    for row in rows {
        let (other_id, other_name) = row.map_err(err)?;
        if Some(other_id) != id && other_name.trim().to_lowercase() == wanted {
            return Err("account_name_taken".into());
        }
    }
    Ok(())
}

fn account_error(error: rusqlite::Error) -> String {
    let text = error.to_string();
    if text.contains("UNIQUE constraint failed: accounts.name") { "account_name_taken".into() } else { text }
}

fn ensure_account_currency_kept(conn: &Connection, id: i64, currency: &str) -> Res<()> {
    let changed_in_use: bool = conn
        .query_row(&format!("SELECT a.currency <> ?2 AND {ACCOUNT_USES} > 0 FROM accounts a WHERE a.id = ?1"), params![id, currency], |r| r.get(0))
        .optional()
        .map_err(err)?
        .ok_or("not_found")?;
    if changed_in_use { Err("account_currency_locked".into()) } else { Ok(()) }
}

pub(crate) fn write_account(conn: &Connection, id: Option<i64>, input: &AccountInput) -> Res<i64> {
    validate_account(input)?;
    ensure_account_name_free(conn, id, &input.name)?;
    if let Some(id) = id {
        crate::investments::ensure_account_keeps_pair(conn, id, input)?;
        ensure_account_currency_kept(conn, id, &input.currency)?;
    }
    let id = match id {
        Some(id) => {
            conn.execute(
                "UPDATE accounts SET name = ?2, type = ?3, loan_direction = ?4, counterparty = ?5, due_date = ?6, currency = ?7,
                        opening_balance = ?8, opening_date = ?9, notes = ?10 WHERE id = ?1",
                params![
                    id, input.name.trim(), input.account_type, input.loan_direction, input.counterparty, input.due_date,
                    input.currency, input.opening_balance, input.opening_date, input.notes
                ],
            )
            .map_err(account_error)?;
            id
        }
        None => {
            conn.execute(
                "INSERT INTO accounts (name, type, loan_direction, counterparty, due_date, currency, opening_balance, opening_date, notes, sort_order)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, (SELECT COALESCE(MAX(sort_order), 0) + 1 FROM accounts))",
                params![
                    input.name.trim(), input.account_type, input.loan_direction, input.counterparty, input.due_date,
                    input.currency, input.opening_balance, input.opening_date, input.notes
                ],
            )
            .map_err(account_error)?;
            conn.last_insert_rowid()
        }
    };
    if let Some(number) = &input.number {
        numbers::save_number(conn, id, number)?;
    }
    Ok(id)
}

pub(crate) fn save_account(conn: &mut Connection, id: Option<i64>, input: &AccountInput) -> Res<i64> {
    let tx = conn.transaction().map_err(err)?;
    let id = write_account(&tx, id, input)?;
    tx.commit().map_err(err)?;
    Ok(id)
}

#[tauri::command]
pub fn create_account(state: State<Db>, input: AccountInput) -> Res<i64> {
    with_conn(&state, |conn| save_account(conn, None, &input))
}

#[tauri::command]
pub fn update_account(state: State<Db>, id: i64, input: AccountInput) -> Res<()> {
    with_conn(&state, |conn| save_account(conn, Some(id), &input).map(|_| ()))
}

#[tauri::command]
pub fn set_account_archived(state: State<Db>, id: i64, archived: bool) -> Res<()> {
    with_conn(&state, |conn| archive_account(conn, id, archived))
}

pub(crate) fn archive_account(conn: &Connection, id: i64, archived: bool) -> Res<()> {
    crate::investments::ensure_account_unpaired(conn, id, "investment_archive_mismatch")?;
    conn.execute(
        "UPDATE accounts SET archived_at = CASE WHEN ?2 THEN datetime('now') ELSE NULL END WHERE id = ?1",
        params![id, archived],
    )
    .map_err(err)?;
    Ok(())
}

#[tauri::command]
pub fn delete_account(state: State<Db>, id: i64) -> Res<u64> {
    delete_account_and_import(&state, id)
}

pub(crate) fn delete_account_and_import(db: &Db, id: i64) -> Res<u64> {
    let mut active = db.active.lock().map_err(err)?;
    let active = active.as_mut().ok_or("no_profile")?;
    let mut sessions = db.import.lock().map_err(err)?;
    let mut undo = db.undo.lock().map_err(err)?;
    let deleted = remove_account(&mut active.conn, id)?;
    sessions.clear();
    Ok(undo.push(&active.id, deleted))
}

pub(crate) fn remove_account(conn: &mut Connection, id: i64) -> Res<Deleted> {
    let used: i64 = conn
        .query_row(&format!("SELECT {ACCOUNT_USES} FROM accounts a WHERE a.id = ?1"), params![id], |r| r.get(0))
        .optional()
        .map_err(err)?
        .ok_or("not_found")?;
    import_rules::ensure_account_has_no_rules(conn, id)?;
    crate::investments::ensure_account_unpaired(conn, id, "investment_account_taken")?;
    if used > 0 {
        return Err("account_in_use".into());
    }
    let tx = conn.transaction().map_err(err)?;
    let rows = vec![
        rows_of(&tx, "accounts", "id", id)?,
        rows_of(&tx, "account_valuations", "account_id", id)?,
        rows_of(&tx, "bank_accounts", "account_id", id)?,
    ];
    forget_row_account(&tx, id)?;
    tx.execute("DELETE FROM bank_accounts WHERE account_id = ?1", params![id]).map_err(err)?;
    tx.execute("DELETE FROM account_valuations WHERE account_id = ?1", params![id]).map_err(err)?;
    tx.execute("DELETE FROM accounts WHERE id = ?1", params![id]).map_err(err)?;
    tx.commit().map_err(err)?;
    Ok(deleted("account", rows, None))
}

#[derive(Serialize)]
pub struct Category {
    id: i64,
    kind: String,
    expense_class: Option<String>,
    name: String,
    parent_id: Option<i64>,
    sort_order: i64,
    scope: String,
    archived: bool,
    fuel: bool,
    usage: i64,
    plans: i64,
    rules: i64,
    bills: i64,
    import_rules: i64,
}

const RULES_USING_CATEGORY: &str =
    "(SELECT COUNT(DISTINCT r.id) FROM recurring_rules r, json_each(r.template, '$.lines') j WHERE json_extract(j.value, '$.category_id') = c.id)";

#[tauri::command]
pub fn list_categories(state: State<Db>) -> Res<Vec<Category>> {
    with_db(&state, |conn| query_categories(conn))
}

pub(crate) fn query_categories(conn: &Connection) -> rusqlite::Result<Vec<Category>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT c.id, c.kind, c.expense_class, c.name, c.parent_id, c.sort_order, c.scope, c.archived_at IS NOT NULL, c.fuel = 1,
                (SELECT COUNT(*) FROM transaction_lines l WHERE l.category_id = c.id) + (SELECT COUNT(*) FROM trip_costs tc WHERE tc.category_id = c.id)
                    + (SELECT COUNT(*) FROM trip_cost_lines tl WHERE tl.category_id = c.id),
                (SELECT COUNT(*) FROM budgets b WHERE b.category_id = c.id), {RULES_USING_CATEGORY},
                (SELECT COUNT(*) FROM bill_schedules s WHERE s.category_id = c.id),
                (SELECT COUNT(*) FROM import_rules i WHERE i.category_id = c.id)
         FROM categories c ORDER BY c.scope, c.kind, c.archived_at IS NOT NULL, c.sort_order, c.name"
    ))?;
    let rows = stmt.query_map([], |r| {
        Ok(Category {
            id: r.get(0)?,
            kind: r.get(1)?,
            expense_class: r.get(2)?,
            name: r.get(3)?,
            parent_id: r.get(4)?,
            sort_order: r.get(5)?,
            scope: r.get(6)?,
            archived: r.get(7)?,
            fuel: r.get(8)?,
            usage: r.get(9)?,
            plans: r.get(10)?,
            rules: r.get(11)?,
            bills: r.get(12)?,
            import_rules: r.get(13)?,
        })
    })?;
    rows.collect()
}

#[tauri::command]
pub fn create_category(state: State<Db>, kind: String, name: String, expense_class: Option<String>, scope: Option<String>) -> Res<i64> {
    with_conn(&state, |conn| insert_category(conn, &kind, &name, expense_class, scope.as_deref().unwrap_or("general")))
}

pub(crate) fn insert_category(conn: &Connection, kind: &str, name: &str, expense_class: Option<String>, scope: &str) -> Res<i64> {
    if name.trim().is_empty() {
        return Err("name_required".into());
    }
    if !["general", "property", "vehicle", "trip"].contains(&scope) || (ASSET_SCOPES.contains(&scope) && kind != "expense") || !["income", "expense"].contains(&kind) {
        return Err("invalid_category".into());
    }
    let class = if scope == "trip" { Some("operating".into()) } else if kind == "expense" { Some(expense_class.unwrap_or_else(|| "operating".into())) } else { None };
    conn.execute(
        "INSERT INTO categories (kind, expense_class, name, scope, sort_order)
         VALUES (?1, ?2, ?3, ?4, (SELECT COALESCE(MAX(sort_order), 0) + 1 FROM categories WHERE kind = ?1 AND scope = ?4))",
        params![kind, class, name.trim(), scope],
    )
    .map_err(err)?;
    Ok(conn.last_insert_rowid())
}

fn category_scope(conn: &Connection, id: i64) -> Res<String> {
    conn.query_row("SELECT scope FROM categories WHERE id = ?1", params![id], |r| r.get(0)).optional().map_err(err)?.ok_or_else(|| "not_found".into())
}

#[tauri::command]
pub fn update_category(state: State<Db>, id: i64, name: String, expense_class: Option<String>) -> Res<()> {
    with_conn(&state, |conn| change_category(conn, id, &name, expense_class))
}

pub(crate) fn change_category(conn: &Connection, id: i64, name: &str, expense_class: Option<String>) -> Res<()> {
    if name.trim().is_empty() {
        return Err("name_required".into());
    }
    category_scope(conn, id)?;
    conn.execute(
        "UPDATE categories SET name = ?2,
                expense_class = CASE WHEN scope IN ('property_group', 'vehicle_group', 'trip_group') OR kind <> 'expense' THEN NULL WHEN scope = 'trip' THEN 'operating' ELSE COALESCE(?3, expense_class) END
         WHERE id = ?1",
        params![id, name.trim(), expense_class],
    )
    .map_err(err)?;
    Ok(())
}

#[tauri::command]
pub fn set_category_archived(state: State<Db>, id: i64, archived: bool) -> Res<()> {
    with_conn(&state, |conn| archive_category(conn, id, archived))
}

pub(crate) fn archive_category(conn: &Connection, id: i64, archived: bool) -> Res<()> {
    if GROUP_SCOPES.contains(&category_scope(conn, id)?.as_str()) {
        return Err("category_group_locked".into());
    }
    if archived {
        crate::vehicles::ensure_not_fuel(conn, id)?;
    }
    conn.execute(
        "UPDATE categories SET archived_at = CASE WHEN ?2 THEN datetime('now') ELSE NULL END WHERE id = ?1",
        params![id, archived],
    )
    .map_err(err)?;
    Ok(())
}

#[tauri::command]
pub fn delete_category(state: State<Db>, id: i64) -> Res<u64> {
    delete_with_undo(&state, |conn| remove_category(conn, id))
}

pub(crate) fn remove_category(conn: &mut Connection, id: i64) -> Res<Deleted> {
    let used: i64 = conn
        .query_row(
            &format!(
                "SELECT (SELECT COUNT(*) FROM transaction_lines WHERE category_id = c.id) + (SELECT COUNT(*) FROM budgets WHERE category_id = c.id) + {RULES_USING_CATEGORY}
                    + (SELECT COUNT(*) FROM bill_schedules WHERE category_id = c.id) + (SELECT COUNT(*) FROM trip_costs WHERE category_id = c.id)
                    + (SELECT COUNT(*) FROM trip_cost_lines WHERE category_id = c.id)
                 FROM categories c WHERE c.id = ?1"
            ),
            params![id],
            |r| r.get(0),
        )
        .optional()
        .map_err(err)?
        .ok_or("not_found")?;
    if GROUP_SCOPES.contains(&category_scope(conn, id)?.as_str()) {
        return Err("category_group_locked".into());
    }
    crate::vehicles::ensure_not_fuel(conn, id)?;
    import_rules::ensure_category_has_no_rules(conn, id)?;
    if used > 0 {
        return Err("category_in_use".into());
    }
    let rows = vec![rows_of(conn, "categories", "id", id)?];
    conn.execute("DELETE FROM categories WHERE id = ?1", params![id]).map_err(err)?;
    Ok(deleted("category", rows, None))
}

#[tauri::command]
pub fn merge_category(state: State<Db>, from_id: i64, into_id: i64) -> Res<()> {
    with_conn(&state, |conn| merge(conn, from_id, into_id))
}

const MERGE_BILL_CONFLICT: &str = "SELECT EXISTS (SELECT 1 FROM bill_schedules s JOIN bill_schedules t ON t.asset_id = s.asset_id
     WHERE s.category_id = ?1 AND t.category_id = ?2
       AND (s.active_to IS NULL OR s.active_to >= t.active_from) AND (t.active_to IS NULL OR t.active_to >= s.active_from))";

pub(crate) fn merge(conn: &mut Connection, from_id: i64, into_id: i64) -> Res<()> {
    let (from_scope, into_scope) = (category_scope(conn, from_id)?, category_scope(conn, into_id)?);
    if from_scope != into_scope || GROUP_SCOPES.contains(&from_scope.as_str()) || from_id == into_id {
        return Err("merge_scope_mismatch".into());
    }
    let conflict: bool = conn.query_row(MERGE_BILL_CONFLICT, params![from_id, into_id], |r| r.get(0)).map_err(err)?;
    if conflict {
        return Err("merge_bill_conflict".into());
    }
    move_category(conn, from_id, into_id).map_err(err)
}

fn move_category(conn: &mut Connection, from_id: i64, into_id: i64) -> rusqlite::Result<()> {
    let tx = conn.transaction()?;
    tx.execute("UPDATE transaction_lines SET category_id = ?2 WHERE category_id = ?1", params![from_id, into_id])?;
    tx.execute("DELETE FROM budgets WHERE category_id = ?1", params![from_id])?;
    tx.execute("UPDATE bill_schedules SET category_id = ?2 WHERE category_id = ?1", params![from_id, into_id])?;
    tx.execute("UPDATE import_rules SET category_id = ?2 WHERE category_id = ?1", params![from_id, into_id])?;
    tx.execute("UPDATE bank_categories SET category_id = ?2 WHERE category_id = ?1", params![from_id, into_id])?;
    tx.execute("UPDATE trip_costs SET category_id = ?2 WHERE category_id = ?1", params![from_id, into_id])?;
    tx.execute("UPDATE trip_cost_lines SET category_id = ?2 WHERE category_id = ?1", params![from_id, into_id])?;
    let rules: Vec<(i64, String)> =
        tx.prepare("SELECT id, template FROM recurring_rules")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
    for (rule_id, json) in rules {
        let mut template: TransactionInput = serde_json::from_str(&json).map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
        if !template.lines.iter().any(|l| l.category_id == Some(from_id)) {
            continue;
        }
        for line in template.lines.iter_mut().filter(|l| l.category_id == Some(from_id)) {
            line.category_id = Some(into_id);
        }
        let json = serde_json::to_string(&template).map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
        tx.execute("UPDATE recurring_rules SET template = ?2 WHERE id = ?1", params![rule_id, json])?;
    }
    crate::vehicles::move_fuel_flag(&tx, from_id, into_id)?;
    tx.execute("UPDATE categories SET archived_at = datetime('now') WHERE id = ?1", params![from_id])?;
    tx.commit()
}

#[derive(Serialize)]
pub struct TransactionRow {
    id: i64,
    kind: String,
    date: String,
    description: String,
    account_id: i64,
    account_name: String,
    currency: String,
    to_account_id: Option<i64>,
    to_account_name: Option<String>,
    to_currency: Option<String>,
    amount: i64,
    amount_to: Option<i64>,
    base_amount: i64,
    refunded: i64,
    net_base_amount: i64,
    recurring_id: Option<i64>,
    sale_asset_id: Option<i64>,
    booking: Option<String>,
    booking_asset_id: Option<i64>,
    repayment_booking: bool,
    imported: bool,
    lines: Vec<LineRow>,
}

#[derive(Serialize)]
pub struct LineRow {
    id: i64,
    amount: i64,
    category_id: Option<i64>,
    category_name: Option<String>,
    asset_id: Option<i64>,
    asset_name: Option<String>,
    increases_asset_value: bool,
    base_amount: i64,
    refunded: i64,
    net_base_amount: i64,
    fuel_litres: Option<f64>,
    odometer_km: Option<i64>,
    full_tank: bool,
    trip_id: Option<i64>,
    trip_name: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct LineInput {
    #[serde(default, skip_serializing)]
    pub id: Option<i64>,
    pub amount: i64,
    pub category_id: Option<i64>,
    pub asset_id: Option<i64>,
    #[serde(default)]
    pub increases_asset_value: bool,
    #[serde(default, skip_serializing, deserialize_with = "crate::vehicles::present")]
    pub fuel_litres: Option<Option<f64>>,
    #[serde(default, skip_serializing, deserialize_with = "crate::vehicles::present")]
    pub odometer_km: Option<Option<i64>>,
    #[serde(default, skip_serializing)]
    pub full_tank: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trip_id: Option<i64>,
    #[serde(default, skip_serializing, deserialize_with = "crate::vehicles::present")]
    pub trip_shares: Option<Option<Vec<crate::trips::costs::ShareInput>>>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct TransactionInput {
    pub kind: String,
    pub date: String,
    pub description: String,
    pub account_id: i64,
    pub to_account_id: Option<i64>,
    pub amount: i64,
    pub amount_to: Option<i64>,
    pub lines: Vec<LineInput>,
}

#[tauri::command]
pub fn list_transactions(state: State<Db>, month: String, asset_id: Option<i64>) -> Res<Vec<TransactionRow>> {
    with_db(&state, |conn| read_transactions(conn, Some(&month), asset_id))
}

#[tauri::command]
pub fn search_transactions(state: State<Db>, query: String, limit: usize, asset_id: Option<i64>) -> Res<Vec<TransactionRow>> {
    with_db(&state, |conn| find_transactions(conn, &query, limit, asset_id))
}

#[derive(Serialize)]
pub struct AccountHistory {
    transactions: Vec<TransactionRow>,
    refunds: Vec<crate::refunds::RefundRow>,
}

#[tauri::command]
pub fn account_history(state: State<Db>, account_id: i64, asset_id: Option<i64>) -> Res<AccountHistory> {
    with_db(&state, |conn| read_account_history(conn, account_id, asset_id))
}

pub(crate) fn read_account_history(conn: &Connection, account_id: i64, asset_id: Option<i64>) -> rusqlite::Result<AccountHistory> {
    let transactions = select_transactions(conn, None, asset_id, None, Some(account_id))?;
    let refunds = crate::refunds::account_refunds(conn, account_id, asset_id)?;
    Ok(AccountHistory { transactions, refunds })
}

#[tauri::command]
pub fn get_transaction(state: State<Db>, id: i64) -> Res<TransactionRow> {
    with_conn(&state, |conn| single_transaction(conn, id))
}

pub(crate) fn single_transaction(conn: &Connection, id: i64) -> Res<TransactionRow> {
    select_transactions(conn, None, None, Some(id), None).map_err(err)?.pop().ok_or_else(|| "not_found".into())
}

pub(crate) struct SearchText {
    needle: String,
    compact: String,
    number: Option<i64>,
}

impl SearchText {
    pub(crate) fn new(query: &str) -> Option<SearchText> {
        let needle = query.trim().to_lowercase();
        if needle.is_empty() {
            return None;
        }
        let compact: String = needle.chars().filter(|c| !c.is_whitespace()).collect();
        let number = compact.replace(',', ".").parse::<f64>().ok().filter(|v| v.is_finite()).map(|v| (v * 100.0).round() as i64);
        Some(SearchText { needle, compact, number })
    }

    pub(crate) fn matches(&self, amounts: &[i64], texts: &[&str]) -> bool {
        if self.number.is_some_and(|n| amounts.contains(&n)) {
            return true;
        }
        let mut haystack: Vec<String> = texts.iter().map(|text| text.to_string()).collect();
        for amount in amounts {
            let sign = if *amount < 0 { "-" } else { "" };
            let text = format!("{sign}{}.{:02}", amount.unsigned_abs() / 100, amount.unsigned_abs() % 100);
            haystack.push(text.replace('.', ","));
            haystack.push(text);
        }
        let haystack = haystack.join("\n").to_lowercase();
        haystack.contains(&self.needle) || (self.number.is_some() && haystack.contains(&self.compact))
    }
}

pub(crate) fn properties_on(conn: &Connection) -> rusqlite::Result<bool> {
    Ok(read_settings(conn)?.get("module_properties").is_some_and(|v| v == "1"))
}

pub(crate) fn investments_on(conn: &Connection) -> rusqlite::Result<bool> {
    Ok(read_settings(conn)?.get("module_investments").is_some_and(|v| v == "1"))
}

pub(crate) fn vehicles_on(conn: &Connection) -> rusqlite::Result<bool> {
    Ok(read_settings(conn)?.get(crate::vehicles::MODULE_KEY).is_some_and(|v| v == "1"))
}

pub(crate) fn find_transactions(conn: &Connection, query: &str, limit: usize, asset_id: Option<i64>) -> rusqlite::Result<Vec<TransactionRow>> {
    let Some(search) = SearchText::new(query) else { return Ok(Vec::new()) };
    let named = searchable_assets(conn)?;
    let trips = crate::trips::module_on(conn)?;
    let mut found = read_transactions(conn, None, asset_id)?;
    found.retain(|row| transaction_matches(row, &search, &named, trips));
    found.truncate(limit);
    Ok(found)
}

fn searchable_assets(conn: &Connection) -> rusqlite::Result<HashSet<i64>> {
    let mut kinds = Vec::new();
    if properties_on(conn)? {
        kinds.push(format!("({})", property_categories::IS_PROPERTY_ASSET));
    }
    if vehicles_on(conn)? {
        kinds.push(format!("({})", crate::vehicles::categories::IS_VEHICLE_ASSET));
    }
    if kinds.is_empty() {
        return Ok(HashSet::new());
    }
    conn.prepare(&format!("SELECT id FROM assets WHERE {}", kinds.join(" OR ")))?.query_map([], |r| r.get(0))?.collect()
}

fn transaction_matches(row: &TransactionRow, search: &SearchText, named: &HashSet<i64>, trips: bool) -> bool {
    let amounts: Vec<i64> = std::iter::once(row.amount).chain(row.amount_to).collect();
    let mut texts = vec![row.description.as_str(), row.account_name.as_str(), row.to_account_name.as_deref().unwrap_or_default()];
    texts.extend(row.lines.iter().filter_map(|l| l.category_name.as_deref()));
    texts.extend(row.lines.iter().filter(|l| l.asset_id.is_some_and(|id| named.contains(&id))).filter_map(|l| l.asset_name.as_deref()));
    if trips {
        texts.extend(row.lines.iter().filter_map(|l| l.trip_name.as_deref()));
    }
    search.matches(&amounts, &texts)
}

pub(crate) const LINE_REFUNDED: &str = "COALESCE((SELECT SUM(r.amount) FROM refund_lines r WHERE r.line_id = l.id), 0)";

pub(crate) fn read_transactions(conn: &Connection, period: Option<&str>, asset_id: Option<i64>) -> rusqlite::Result<Vec<TransactionRow>> {
    select_transactions(conn, period, asset_id, None, None)
}

fn select_transactions(conn: &Connection, period: Option<&str>, asset_id: Option<i64>, id: Option<i64>, account_id: Option<i64>) -> rusqlite::Result<Vec<TransactionRow>> {
    let asset = asset_matches("l.asset_id", "?2");
    let mut stmt = conn.prepare(&format!(
        "SELECT t.id, t.kind, t.date, t.description, t.account_id, a.name, a.currency, t.to_account_id, b.name, b.currency,
                t.amount, t.amount_to, CAST(ROUND(t.amount * t.rate_to_base) AS INTEGER), t.recurring_id,
                (SELECT s.id FROM assets s WHERE s.sale_transaction_id = t.id), t.refunded,
                CAST(ROUND((t.amount - t.refunded) * t.rate_to_base) AS INTEGER), t.import_batch_id IS NOT NULL,
                {BOOKING}, {BOOKING_ASSET}, EXISTS (SELECT 1 FROM trip_settlements ts WHERE ts.payment_transaction_id = t.id)
         FROM (SELECT x.*, COALESCE((SELECT SUM(l.amount) FROM refunds r JOIN refund_lines l ON l.refund_id = r.id WHERE r.transaction_id = x.id), 0) AS refunded
               FROM transactions x) t
         JOIN accounts a ON a.id = t.account_id
         LEFT JOIN accounts b ON b.id = t.to_account_id
         WHERE (?1 IS NULL OR substr(t.date, 1, length(?1)) = ?1)
           AND (?2 IS NULL OR (t.kind IN ('income', 'expense') AND EXISTS (
                SELECT 1 FROM transaction_lines l WHERE l.transaction_id = t.id AND l.to_account_id IS NULL
                  AND {asset})))
           AND (?3 IS NULL OR t.id = ?3)
           AND (?4 IS NULL OR t.account_id = ?4 OR t.to_account_id = ?4)
         ORDER BY t.date DESC, t.id DESC"
    ))?;
    let rows = stmt.query_map(params![period, asset_id, id, account_id], |r| {
        Ok(TransactionRow {
            id: r.get(0)?,
            kind: r.get(1)?,
            date: r.get(2)?,
            description: r.get(3)?,
            account_id: r.get(4)?,
            account_name: r.get(5)?,
            currency: r.get(6)?,
            to_account_id: r.get(7)?,
            to_account_name: r.get(8)?,
            to_currency: r.get(9)?,
            amount: r.get(10)?,
            amount_to: r.get(11)?,
            base_amount: r.get(12)?,
            recurring_id: r.get(13)?,
            sale_asset_id: r.get(14)?,
            refunded: r.get(15)?,
            net_base_amount: r.get(16)?,
            imported: r.get(17)?,
            booking: r.get(18)?,
            booking_asset_id: r.get(19)?,
            repayment_booking: r.get(20)?,
            lines: Vec::new(),
        })
    })?;
    let mut list: Vec<TransactionRow> = rows.collect::<rusqlite::Result<_>>()?;
    let mut line_stmt = conn.prepare(&format!(
        "SELECT l.id, l.amount, l.category_id, c.name, l.asset_id, s.name, l.increases_asset_value, CAST(ROUND(l.amount * t.rate_to_base) AS INTEGER),
                {LINE_REFUNDED}, CAST(ROUND((l.amount - {LINE_REFUNDED}) * t.rate_to_base) AS INTEGER),
                l.fuel_litres, l.odometer_km, COALESCE(l.full_tank, 0) = 1, l.trip_id, p.name, l.transaction_id
         FROM transaction_lines l
         JOIN transactions t ON t.id = l.transaction_id
         LEFT JOIN categories c ON c.id = l.category_id
         LEFT JOIN trips p ON p.id = l.trip_id
         LEFT JOIN assets s ON s.id = l.asset_id
         WHERE (?1 IS NULL OR substr(t.date, 1, length(?1)) = ?1)
           AND (?2 IS NULL OR t.id = ?2)
           AND (?3 IS NULL OR t.account_id = ?3 OR t.to_account_id = ?3)
         ORDER BY l.id"
    ))?;
    let mut lines: HashMap<i64, Vec<LineRow>> = HashMap::new();
    let found = line_stmt.query_map(params![period, id, account_id], |r| {
        Ok((
            r.get::<_, i64>(15)?,
            LineRow {
                id: r.get(0)?,
                amount: r.get(1)?,
                category_id: r.get(2)?,
                category_name: r.get(3)?,
                asset_id: r.get(4)?,
                asset_name: r.get(5)?,
                increases_asset_value: r.get(6)?,
                base_amount: r.get(7)?,
                refunded: r.get(8)?,
                net_base_amount: r.get(9)?,
                fuel_litres: r.get(10)?,
                odometer_km: r.get(11)?,
                full_tank: r.get(12)?,
                trip_id: r.get(13)?,
                trip_name: r.get(14)?,
            },
        ))
    })?;
    for line in found {
        let (transaction_id, line) = line?;
        lines.entry(transaction_id).or_default().push(line);
    }
    for row in list.iter_mut() {
        row.lines = lines.remove(&row.id).unwrap_or_default();
    }
    Ok(list)
}

pub(crate) fn validate_transaction(conn: &Connection, input: &TransactionInput) -> Res<(String, Option<i64>)> {
    let currency: String = conn
        .query_row("SELECT currency FROM accounts WHERE id = ?1", params![input.account_id], |r| r.get(0))
        .map_err(|_| "account_required".to_string())?;
    match input.kind.as_str() {
        "transfer" => {
            if input.amount <= 0 {
                return Err("amount_positive".into());
            }
            let to = input.to_account_id.ok_or("to_account_required")?;
            if to == input.account_id {
                return Err("same_account".into());
            }
            let to_currency: String = conn
                .query_row("SELECT currency FROM accounts WHERE id = ?1", params![to], |r| r.get(0))
                .map_err(|_| "to_account_required".to_string())?;
            let amount_to = if to_currency == currency { input.amount } else { input.amount_to.ok_or("amount_to_required")? };
            if amount_to <= 0 {
                return Err("amount_positive".into());
            }
            Ok((currency, Some(amount_to)))
        }
        "income" | "expense" => {
            if input.lines.is_empty() || input.lines.iter().any(|l| l.category_id.is_none()) {
                return Err("category_required".into());
            }
            if input.lines.iter().map(|l| l.amount).sum::<i64>() != input.amount {
                return Err("lines_sum_mismatch".into());
            }
            for line in &input.lines {
                let kind: Option<String> = conn
                    .query_row("SELECT kind FROM categories WHERE id = ?1", params![line.category_id], |r| r.get(0))
                    .optional()
                    .map_err(err)?;
                if kind.as_deref() != Some(input.kind.as_str()) {
                    return Err("category_kind_mismatch".into());
                }
                if let Some(asset_id) = line.asset_id {
                    let exists: Option<i64> =
                        conn.query_row("SELECT id FROM assets WHERE id = ?1", params![asset_id], |r| r.get(0)).optional().map_err(err)?;
                    if exists.is_none() {
                        return Err("unknown_asset".into());
                    }
                }
            }
            Ok((currency, None))
        }
        _ => Err("invalid_kind".into()),
    }
}

pub(crate) fn line_ids(conn: &Connection, transaction_id: i64) -> Res<Vec<i64>> {
    conn.prepare("SELECT id FROM transaction_lines WHERE transaction_id = ?1 ORDER BY id")
        .and_then(|mut stmt| stmt.query_map(params![transaction_id], |r| r.get(0))?.collect())
        .map_err(err)
}

fn ensure_line_ids(conn: &Connection, id: Option<i64>, input: &TransactionInput) -> Res<()> {
    let saved = match id {
        Some(id) => line_ids(conn, id)?,
        None => Vec::new(),
    };
    let mut used = HashSet::new();
    for line_id in input.lines.iter().filter_map(|l| l.id) {
        if !saved.contains(&line_id) {
            return Err("unknown_line".into());
        }
        if !used.insert(line_id) {
            return Err("duplicate_line".into());
        }
    }
    Ok(())
}

fn ensure_edit_allowed(conn: &Connection, id: Option<i64>, input: &TransactionInput) -> Res<()> {
    ensure_line_ids(conn, id, input)?;
    let Some(id) = id else { return Ok(()) };
    if crate::trips::settlement::booked_transaction(conn, id)? {
        return Err("repayment_locked".into());
    }
    ensure_not_refund_excess(conn, id)?;
    for line in &input.lines {
        if let Some(line_id) = line.id
            && crate::trips::settlement::line_has_repayment(conn, line_id)?
        {
            let trip: Option<i64> = conn.query_row("SELECT trip_id FROM transaction_lines WHERE id = ?1", params![line_id], |r| r.get(0)).map_err(err)?;
            if trip != line.trip_id {
                return Err("repayment_locked".into());
            }
        }
    }
    refunds::ensure_refunds_kept(conn, id, input)
}

#[cfg(test)]
pub fn write_transaction(conn: &mut Connection, id: Option<i64>, input: &TransactionInput) -> Res<i64> {
    let tx = conn.transaction().map_err(err)?;
    let id = write_transaction_in(&tx, id, input)?;
    tx.commit().map_err(err)?;
    Ok(id)
}

pub(crate) fn write_transaction_in(tx: &Connection, id: Option<i64>, input: &TransactionInput) -> Res<i64> {
    ensure_edit_allowed(tx, id, input)?;
    store_transaction(tx, id, input)
}

fn store_transaction(tx: &Connection, id: Option<i64>, input: &TransactionInput) -> Res<i64> {
    let (currency, amount_to) = validate_transaction(tx, input)?;
    let kept_rate: Option<f64> = match id {
        Some(id) => tx
            .query_row(
                "SELECT rate_to_base FROM transactions WHERE id = ?1 AND date = ?2 AND account_id = ?3",
                params![id, input.date, input.account_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(err)?,
        None => None,
    };
    let rate = match kept_rate {
        Some(rate) => rate,
        None => db::rate_of_time(tx, &currency, &input.date, id).map_err(err)?.ok_or("missing_rate")?,
    };
    let to_account = if input.kind == "transfer" { input.to_account_id } else { None };
    let id = match id {
        Some(id) => {
            tx.execute(
                "UPDATE transactions SET kind = ?2, date = ?3, description = ?4, account_id = ?5, to_account_id = ?6,
                        amount = ?7, amount_to = ?8, rate_to_base = ?9, updated_at = strftime('%Y-%m-%d %H:%M:%f', 'now') WHERE id = ?1",
                params![id, input.kind, input.date, input.description.trim(), input.account_id, to_account, input.amount, amount_to, rate],
            )
            .map_err(err)?;
            id
        }
        None => {
            tx.execute(
                "INSERT INTO transactions (kind, date, description, account_id, to_account_id, amount, amount_to, rate_to_base)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![input.kind, input.date, input.description.trim(), input.account_id, to_account, input.amount, amount_to, rate],
            )
            .map_err(err)?;
            tx.last_insert_rowid()
        }
    };
    let lines: &[LineInput] = if input.kind == "transfer" { &[] } else { &input.lines };
    store_lines(tx, id, lines)?;
    Ok(id)
}

fn store_lines(tx: &Connection, transaction_id: i64, lines: &[LineInput]) -> Res<()> {
    let previous: Vec<(i64, Option<i64>, i64)> = tx
        .prepare("SELECT id, trip_id, amount FROM transaction_lines WHERE transaction_id = ?1")
        .and_then(|mut stmt| stmt.query_map(params![transaction_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect())
        .map_err(err)?;
    let kept: HashSet<i64> = lines.iter().filter_map(|l| l.id).collect();
    for removed in line_ids(tx, transaction_id)?.into_iter().filter(|id| !kept.contains(id)) {
        tx.execute("DELETE FROM transaction_lines WHERE id = ?1", params![removed]).map_err(err)?;
    }
    for line in lines {
        match line.id {
            Some(line_id) => tx.execute(
                "UPDATE transaction_lines SET amount = ?3, category_id = ?4, asset_id = ?5, increases_asset_value = ?6,
                        fuel_litres = CASE WHEN ?7 THEN ?8 ELSE fuel_litres END,
                        odometer_km = CASE WHEN ?9 THEN ?10 ELSE odometer_km END,
                        full_tank = CASE WHEN ?11 THEN ?12 ELSE full_tank END,
                        trip_id = ?13
                 WHERE id = ?1 AND transaction_id = ?2",
                params![
                    line_id,
                    transaction_id,
                    line.amount,
                    line.category_id,
                    line.asset_id,
                    line.increases_asset_value,
                    line.fuel_litres.is_some(),
                    line.fuel_litres.flatten(),
                    line.odometer_km.is_some(),
                    line.odometer_km.flatten(),
                    line.full_tank.is_some(),
                    line.full_tank.unwrap_or(false),
                    line.trip_id,
                ],
            ),
            None => tx.execute(
                "INSERT INTO transaction_lines (transaction_id, amount, category_id, asset_id, increases_asset_value, fuel_litres, odometer_km, full_tank, trip_id)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    transaction_id,
                    line.amount,
                    line.category_id,
                    line.asset_id,
                    line.increases_asset_value,
                    line.fuel_litres.flatten(),
                    line.odometer_km.flatten(),
                    line.full_tank,
                    line.trip_id,
                ],
            ),
        }
        .map_err(err)?;
        let line_id = line.id.unwrap_or_else(|| tx.last_insert_rowid());
        let before = line.id.and_then(|id| previous.iter().find(|(old, _, _)| *old == id));
        crate::trips::costs::update_line_shares(tx, line_id, line, before.map(|(_, trip, amount)| (*trip, *amount)))?;
    }
    Ok(())
}

fn ensure_assets_assignable(conn: &Connection, id: Option<i64>, input: &TransactionInput) -> Res<()> {
    if input.kind == "transfer" {
        return Ok(());
    }
    for asset_id in input.lines.iter().filter_map(|l| l.asset_id) {
        let archived: bool = conn
            .query_row("SELECT archived_at IS NOT NULL FROM assets WHERE id = ?1", params![asset_id], |r| r.get(0))
            .optional()
            .map_err(err)?
            .ok_or("unknown_asset")?;
        if !archived {
            continue;
        }
        let kept: bool = conn
            .query_row(
                "SELECT EXISTS (SELECT 1 FROM transaction_lines WHERE transaction_id = ?1 AND asset_id = ?2)",
                params![id, asset_id],
                |r| r.get(0),
            )
            .map_err(err)?;
        if !kept {
            return Err("asset_archived".into());
        }
    }
    Ok(())
}

pub(crate) fn ensure_value_increases_allowed(conn: &Connection, input: &TransactionInput) -> Res<()> {
    if input.kind == "transfer" {
        return Ok(());
    }
    for line in input.lines.iter().filter(|l| l.increases_asset_value) {
        let asset_currency: Option<String> = conn
            .query_row(
                "SELECT a.currency FROM assets a, categories c
                 WHERE a.id = ?1 AND a.kind IN ('real_estate', 'other') AND a.role IN ('rental', 'own_use') AND c.id = ?2 AND c.kind = 'expense' AND c.expense_class = 'capital'",
                params![line.asset_id, line.category_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(err)?;
        let Some(asset_currency) = asset_currency.filter(|_| input.kind == "expense") else {
            return Err("value_increase_not_allowed".into());
        };
        let account_currency: Option<String> = conn
            .query_row("SELECT currency FROM accounts WHERE id = ?1", params![input.account_id], |r| r.get(0))
            .optional()
            .map_err(err)?;
        if account_currency.as_deref() != Some(asset_currency.as_str()) && db::value_rate(conn, &asset_currency, &input.date).map_err(err)?.is_none() {
            return Err("missing_asset_rate".into());
        }
    }
    Ok(())
}

const NO_LINES: &str = "t.kind IN ('income', 'expense') AND NOT EXISTS (SELECT 1 FROM transaction_lines bl WHERE bl.transaction_id = t.id)";

pub(crate) const BOOKING: &str = "CASE WHEN t.kind IN ('income', 'expense') AND NOT EXISTS (SELECT 1 FROM transaction_lines bl WHERE bl.transaction_id = t.id) THEN
         CASE WHEN EXISTS (SELECT 1 FROM assets bs WHERE bs.sale_transaction_id = t.id) THEN 'sale'
              WHEN EXISTS (SELECT 1 FROM assets bp WHERE bp.purchase_transaction_id = t.id) THEN 'purchase'
              WHEN (SELECT ba.type FROM accounts ba WHERE ba.id = t.account_id) = 'loan' THEN 'forgiveness' END END";

const BOOKING_ASSET: &str =
    "COALESCE((SELECT bs.id FROM assets bs WHERE bs.sale_transaction_id = t.id), (SELECT bp.id FROM assets bp WHERE bp.purchase_transaction_id = t.id))";

fn system_booking(conn: &Connection, id: i64) -> Res<(bool, bool)> {
    let linked = "EXISTS (SELECT 1 FROM assets bl WHERE bl.sale_transaction_id = t.id OR bl.purchase_transaction_id = t.id)";
    conn.query_row(&format!("SELECT {NO_LINES}, {linked} FROM transactions t WHERE t.id = ?1"), params![id], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()
        .map_err(err)
        .map(|found| found.unwrap_or((false, false)))
}

pub(crate) fn ensure_not_system_booking(conn: &Connection, id: i64) -> Res<()> {
    let (no_lines, linked) = system_booking(conn, id)?;
    if no_lines || linked { Err("sale_transaction_locked".into()) } else { Ok(()) }
}

fn ensure_not_refund_excess(conn: &Connection, id: i64) -> Res<()> {
    let excess: bool = conn
        .query_row("SELECT EXISTS (SELECT 1 FROM refunds WHERE excess_transaction_id = ?1)", params![id], |r| r.get(0))
        .map_err(err)?;
    if excess { Err("refund_excess_locked".into()) } else { Ok(()) }
}

fn ensure_deletable(conn: &Connection, id: i64) -> Res<()> {
    crate::investments::ensure_transaction_open(conn, id)?;
    if crate::trips::settlement::transaction_locked(conn, id)? {
        return Err("repayment_locked".into());
    }
    ensure_not_refund_excess(conn, id)?;
    if system_booking(conn, id)?.1 { Err("sale_transaction_locked".into()) } else { Ok(()) }
}

pub(crate) fn ensure_category_scopes(conn: &Connection, input: &TransactionInput) -> Res<()> {
    if input.kind == "transfer" {
        return Ok(());
    }
    for line in &input.lines {
        let Some(category_id) = line.category_id else { continue };
        let scope: Option<String> =
            conn.query_row("SELECT scope FROM categories WHERE id = ?1", params![category_id], |r| r.get(0)).optional().map_err(err)?;
        let Some(scope) = scope else { continue };
        if GROUP_SCOPES.contains(&scope.as_str()) {
            return Err("invalid_category".into());
        }
        if let Some(trip_id) = line.trip_id {
            let found: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM trips WHERE id = ?1)", params![trip_id], |r| r.get(0)).map_err(err)?;
            if !found {
                return Err("trip_not_found".into());
            }
            if line.asset_id.is_some() {
                return Err("trip_asset_conflict".into());
            }
            if input.kind == "expense" && scope != "trip" {
                return Err("trip_category_required".into());
            }
        }
        let (property, vehicle) = match line.asset_id {
            Some(asset_id) => (
                property_categories::is_property(conn, asset_id).map_err(err)?,
                crate::vehicles::categories::is_vehicle(conn, asset_id).map_err(err)?,
            ),
            None => (false, false),
        };
        if input.kind == "expense" && property && scope != "property" {
            return Err("property_category_required".into());
        }
        if scope == "property" && !property {
            return Err("property_required".into());
        }
        if input.kind == "expense" && vehicle && scope != "vehicle" {
            return Err("vehicle_category_required".into());
        }
        if scope == "vehicle" && !vehicle {
            return Err("vehicle_required".into());
        }
        if scope == "trip" && line.trip_id.is_none() {
            return Err("trip_required".into());
        }
    }
    Ok(())
}

pub fn save_transaction(conn: &mut Connection, id: Option<i64>, input: &TransactionInput) -> Res<i64> {
    let tx = conn.transaction().map_err(err)?;
    let id = save_transaction_in(&tx, id, input)?;
    tx.commit().map_err(err)?;
    Ok(id)
}

pub(crate) fn save_transaction_in(tx: &Connection, id: Option<i64>, input: &TransactionInput) -> Res<i64> {
    if let Some(id) = id {
        ensure_not_system_booking(tx, id)?;
    }
    ensure_edit_allowed(tx, id, input)?;
    ensure_assets_assignable(tx, id, input)?;
    ensure_value_increases_allowed(tx, input)?;
    validate_transaction(tx, input)?;
    ensure_category_scopes(tx, input)?;
    crate::investments::ensure_transaction_allowed(tx, id, input)?;
    crate::vehicles::ensure_fuel_fields(tx, id, input)?;
    store_transaction(tx, id, input)
}

#[tauri::command]
pub fn create_transaction(state: State<Db>, input: TransactionInput) -> Res<i64> {
    with_conn(&state, |conn| save_transaction(conn, None, &input))
}

#[tauri::command]
pub fn update_transaction(state: State<Db>, id: i64, input: TransactionInput) -> Res<i64> {
    with_conn(&state, |conn| save_transaction(conn, Some(id), &input))
}

#[tauri::command]
pub fn delete_transaction(state: State<Db>, id: i64) -> Res<u64> {
    delete_with_undo(&state, |conn| remove_transaction(conn, id))
}

pub(crate) fn remove_transaction(conn: &mut Connection, id: i64) -> Res<Deleted> {
    ensure_deletable(conn, id)?;
    let tx = conn.transaction().map_err(err)?;
    let rows = vec![
        rows_of(&tx, "transactions", "id", id)?,
        rows_of(&tx, "transaction_lines", "transaction_id", id)?,
        rows_where(&tx, "trip_cost_shares", "line_id IN (SELECT id FROM transaction_lines WHERE transaction_id = ?1)", id)?,
        rows_of(&tx, "transaction_tags", "transaction_id", id)?,
        rows_of(&tx, "bill_payment_overrides", "transaction_id", id)?,
        rows_where(&tx, "transactions", "id IN (SELECT excess_transaction_id FROM refunds WHERE transaction_id = ?1)", id)?,
        rows_where(&tx, "transaction_lines", "transaction_id IN (SELECT excess_transaction_id FROM refunds WHERE transaction_id = ?1)", id)?,
        rows_of(&tx, "refunds", "transaction_id", id)?,
        rows_where(&tx, "refund_lines", "refund_id IN (SELECT id FROM refunds WHERE transaction_id = ?1)", id)?,
        rows_where(&tx, "refund_payouts", "refund_id IN (SELECT id FROM refunds WHERE transaction_id = ?1)", id)?,
    ];
    if rows[0].values.is_empty() {
        return Err("not_found".into());
    }
    let occurrences = tx
        .prepare("SELECT rule_id, date, transaction_id FROM recurring_occurrences WHERE transaction_id = ?1")
        .and_then(|mut stmt| stmt.query_map(params![id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<Vec<_>>>())
        .map_err(err)?;
    let check = refunds::check_for_deleted_purchase(&tx, id)?;
    let import_links = RowLinks::of_transaction(&tx, id)?;
    delete_with_refunds(&tx, id).map_err(err)?;
    tx.commit().map_err(err)?;
    Ok(Deleted { kind: "transaction", rows, occurrences, check, import_links })
}

pub(crate) fn delete_with_refunds(tx: &Connection, transaction_id: i64) -> rusqlite::Result<()> {
    let excess: Vec<i64> = tx
        .prepare("SELECT excess_transaction_id FROM refunds WHERE transaction_id = ?1 AND excess_transaction_id IS NOT NULL")?
        .query_map(params![transaction_id], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    tx.execute("DELETE FROM refunds WHERE transaction_id = ?1", params![transaction_id])?;
    tx.execute("DELETE FROM transactions WHERE id = ?1", params![transaction_id])?;
    for id in excess {
        tx.execute("DELETE FROM transactions WHERE id = ?1", params![id])?;
    }
    Ok(())
}

#[derive(Serialize)]
pub struct Suggestion {
    description: String,
    kind: String,
    category_id: Option<i64>,
    asset_id: Option<i64>,
    account_id: i64,
    amount: i64,
}

#[tauri::command]
pub fn suggest(state: State<Db>, prefix: String) -> Res<Vec<Suggestion>> {
    with_db(&state, |conn| suggestions(conn, &prefix))
}

pub(crate) fn suggestions(conn: &Connection, prefix: &str) -> rusqlite::Result<Vec<Suggestion>> {
    let mut stmt = conn.prepare(
        "SELECT t.description, t.kind,
                (SELECT CASE WHEN c.scope = 'trip' THEN NULL ELSE l.category_id END FROM transaction_lines l LEFT JOIN categories c ON c.id = l.category_id
                 WHERE l.transaction_id = t.id ORDER BY l.id LIMIT 1),
                (SELECT asset_id FROM transaction_lines WHERE transaction_id = t.id ORDER BY id LIMIT 1),
                t.account_id, t.amount
         FROM transactions t
         WHERE t.description <> '' AND t.description LIKE ?1 || '%' COLLATE NOCASE
           AND (t.kind = 'transfer' OR EXISTS (SELECT 1 FROM transaction_lines l WHERE l.transaction_id = t.id))
           AND t.id = (SELECT MAX(u.id) FROM transactions u WHERE u.description = t.description
                         AND (u.kind = 'transfer' OR EXISTS (SELECT 1 FROM transaction_lines l2 WHERE l2.transaction_id = u.id)))
         ORDER BY t.date DESC LIMIT 5",
    )?;
    let rows = stmt.query_map(params![prefix], |r| {
        Ok(Suggestion {
            description: r.get(0)?,
            kind: r.get(1)?,
            category_id: r.get(2)?,
            asset_id: r.get(3)?,
            account_id: r.get(4)?,
            amount: r.get(5)?,
        })
    })?;
    rows.collect()
}

pub(crate) fn net_worth(conn: &Connection, date: &str) -> rusqlite::Result<(i64, bool)> {
    let mut total = 0i64;
    let mut missing_rate = false;
    let mut stmt = conn.prepare(
        "SELECT id, currency FROM accounts a WHERE opening_date <= ?1 AND NOT EXISTS (SELECT 1 FROM assets s WHERE s.account_id = a.id)",
    )?;
    let accounts: Vec<(i64, String)> =
        stmt.query_map(params![date], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
    for (id, currency) in accounts {
        let balance = account_balance(conn, id, date)?;
        match db::value_rate(conn, &currency, date)? {
            Some(rate) => total += (balance as f64 * rate).round() as i64,
            None if balance != 0 => missing_rate = true,
            None => {}
        }
    }
    let mut stmt = conn.prepare("SELECT id, currency FROM assets WHERE archived_at IS NULL OR substr(archived_at, 1, 10) > ?1")?;
    let assets: Vec<(i64, String)> =
        stmt.query_map(params![date], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
    for (id, currency) in assets {
        if let Some((value, _)) = crate::assets::asset_value(conn, id, date)? {
            match db::value_rate(conn, &currency, date)? {
                Some(rate) => total += (value as f64 * rate).round() as i64,
                None => missing_rate = true,
            }
        }
    }
    let (leasing, leasing_missing) = leasing_remaining(conn, date)?;
    Ok((total - leasing, missing_rate || leasing_missing))
}

pub(crate) fn leasing_remaining(conn: &Connection, date: &str) -> rusqlite::Result<(i64, bool)> {
    let mut total = 0i64;
    let mut missing_rate = false;
    let mut stmt = conn.prepare(
        "SELECT instalment, instalments_total, start_date, buyout_amount, currency FROM leasing_contracts
         WHERE ended_at IS NULL AND start_date <= ?1",
    )?;
    let leases: Vec<(i64, i64, String, i64, String)> = stmt
        .query_map(params![date], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (instalment, total_count, start, buyout, currency) in leases {
        let (sy, sm) = parse_month(&start);
        let (dy, dm) = parse_month(date);
        let start_day: i32 = start.get(8..10).and_then(|s| s.parse().ok()).unwrap_or(1);
        let day: i32 = date.get(8..10).and_then(|s| s.parse().ok()).unwrap_or(1);
        let due = ((dy * 12 + dm) - (sy * 12 + sm) + if day >= start_day { 1 } else { 0 }).clamp(0, total_count as i32) as i64;
        let remaining = (total_count - due) * instalment + buyout;
        if let Some(rate) = db::value_rate(conn, &currency, date)? {
            total += (remaining as f64 * rate).round() as i64;
        } else {
            missing_rate = true;
        }
    }
    Ok((total, missing_rate))
}

#[derive(Serialize)]
pub struct MonthSummary {
    month: String,
    income: i64,
    operating_expenses: i64,
    capital_expenses: i64,
    result: i64,
    cash_flow: i64,
    savings_rate: Option<f64>,
    net_worth: i64,
    net_worth_change: i64,
    funds: i64,
    funds_change: i64,
    missing_rate: bool,
    planned_expenses: i64,
    left_in_budget: i64,
}

#[derive(Default)]
struct Flow {
    income: i64,
    operating: i64,
    capital: i64,
    planned: i64,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct LineFilter {
    asset_id: Option<i64>,
    trip_id: Option<i64>,
    category_ids: Vec<i64>,
    account_ids: Vec<i64>,
    from: Option<String>,
    to: Option<String>,
}

impl LineFilter {
    pub(crate) fn dates(from: &str, to: &str) -> LineFilter {
        LineFilter { from: Some(from.to_string()), to: Some(to.to_string()), ..LineFilter::default() }
    }

    fn is_empty(&self) -> bool {
        self.asset_id.is_none() && self.trip_id.is_none() && self.category_ids.is_empty() && self.account_ids.is_empty() && self.from.is_none() && self.to.is_none()
    }
}

fn json_ids(ids: &[i64]) -> Option<String> {
    (!ids.is_empty()).then(|| serde_json::json!(ids).to_string())
}

pub(crate) const ALL_PROPERTIES: i64 = 0;
pub(crate) const ALL_VEHICLES: i64 = -1;
pub(crate) const ALL_INVESTMENTS: i64 = -2;
pub(crate) const ANY_TRIP: i64 = 0;

pub(crate) fn asset_matches(column: &str, param: &str) -> String {
    format!(
        "({param} IS NULL OR {column} = {param}
          OR ({param} = {ALL_PROPERTIES} AND {column} IN (SELECT id FROM assets WHERE {}))
          OR ({param} = {ALL_VEHICLES} AND {column} IN (SELECT id FROM assets WHERE {}))
          OR ({param} = {ALL_INVESTMENTS} AND {column} IN (SELECT id FROM assets WHERE kind = 'securities')))",
        property_categories::IS_PROPERTY_ASSET,
        crate::vehicles::categories::IS_VEHICLE_ASSET
    )
}

fn filtered_lines(filter: &LineFilter) -> String {
    let trip = if filter.trip_id.is_some() { format!("(v.trip_id = :trip OR (:trip = {ANY_TRIP} AND v.trip_id IS NOT NULL))") } else { ":trip IS NULL".to_string() };
    format!("line_values v JOIN transactions t ON t.id = v.transaction_id
         WHERE {}
           AND (:categories IS NULL OR v.category_id IN (SELECT value FROM json_each(:categories)))
           AND (:accounts IS NULL OR t.account_id IN (SELECT value FROM json_each(:accounts)))
           AND (:from IS NULL OR v.date >= :from)
           AND (:to IS NULL OR v.date <= :to)
           AND {trip}", asset_matches("v.asset_id", ":asset"))
}

fn month_flow(conn: &Connection, month: &str, filter: &LineFilter) -> rusqlite::Result<Flow> {
    let (income, operating, capital): (i64, i64, i64) = conn.query_row(
        &format!(
            "SELECT
                COALESCE(SUM(CASE WHEN v.category_kind = 'income' THEN v.base_amount END), 0),
                COALESCE(SUM(CASE WHEN v.category_kind = 'expense' AND v.expense_class = 'operating' THEN v.base_amount END), 0),
                COALESCE(SUM(CASE WHEN v.category_kind = 'expense' AND v.expense_class = 'capital' THEN v.base_amount END), 0)
             FROM {} AND v.month = :month", filtered_lines(filter)
        ),
        named_params! {
            ":month": month,
            ":asset": filter.asset_id,
            ":trip": filter.trip_id,
            ":categories": json_ids(&filter.category_ids),
            ":accounts": json_ids(&filter.account_ids),
            ":from": filter.from,
            ":to": filter.to,
        },
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let planned: i64 = conn.query_row(
        "SELECT COALESCE(SUM(b.planned), 0) FROM budgets b JOIN categories c ON c.id = b.category_id
         WHERE b.month = ?1 AND c.kind = 'expense'",
        params![month],
        |r| r.get(0),
    )?;
    Ok(Flow { income, operating, capital, planned })
}

pub(crate) fn dated_flow(conn: &Connection, month: &str, from: &str, to: &str) -> rusqlite::Result<(i64, i64, i64)> {
    let flow = month_flow(conn, month, &LineFilter::dates(from, to))?;
    Ok((flow.income, flow.operating, flow.capital))
}

fn period_summary(conn: &Connection, label: &str, flow: Flow, end: &str, previous_end: &str) -> rusqlite::Result<MonthSummary> {
    let (worth, missing_now) = net_worth(conn, end)?;
    let (worth_prev, missing_prev) = net_worth(conn, previous_end)?;
    let (funds, _) = crate::net_worth::funds(conn, end)?;
    let (funds_prev, _) = crate::net_worth::funds(conn, previous_end)?;
    let result = flow.income - flow.operating;
    let cash_flow = result - flow.capital;
    Ok(MonthSummary {
        month: label.to_string(),
        income: flow.income,
        operating_expenses: flow.operating,
        capital_expenses: flow.capital,
        result,
        cash_flow,
        savings_rate: if flow.income > 0 { Some(cash_flow as f64 / flow.income as f64) } else { None },
        net_worth: worth,
        net_worth_change: worth - worth_prev,
        funds,
        funds_change: funds - funds_prev,
        missing_rate: missing_now || missing_prev,
        planned_expenses: flow.planned,
        left_in_budget: flow.planned - flow.operating - flow.capital,
    })
}

pub(crate) fn summary(conn: &Connection, month: &str) -> rusqlite::Result<MonthSummary> {
    let flow = month_flow(conn, month, &LineFilter::default())?;
    period_summary(conn, month, flow, &month_end(month), &month_end(&shift_month(month, -1)))
}

fn year_months(year: i32) -> Vec<String> {
    months_between(&format!("{year:04}-01"), &format!("{year:04}-12"))
}

const MAX_PERIOD_MONTHS: i32 = 1200;

pub(crate) fn months_between(from_month: &str, to_month: &str) -> Vec<String> {
    let index = |month: &str| {
        let (year, mon) = parse_month(month);
        year * 12 + mon - 1
    };
    let count = (index(to_month) - index(from_month) + 1).clamp(0, MAX_PERIOD_MONTHS);
    (0..count).map(|offset| shift_month(from_month, offset)).collect()
}

fn months_total(conn: &Connection, label: &str, months: &[String]) -> rusqlite::Result<MonthSummary> {
    let mut total = Flow::default();
    for month in months {
        let flow = month_flow(conn, month, &LineFilter::default())?;
        total.income += flow.income;
        total.operating += flow.operating;
        total.capital += flow.capital;
        total.planned += flow.planned;
    }
    let (first, last) = match (months.first(), months.last()) {
        (Some(first), Some(last)) => (first.as_str(), last.as_str()),
        _ => return period_summary(conn, label, total, "0000-01-01", "0000-01-01"),
    };
    period_summary(conn, label, total, &month_end(last), &month_end(&shift_month(first, -1)))
}

#[cfg(test)]
pub(crate) fn year_summary_total(conn: &Connection, year: i32) -> rusqlite::Result<MonthSummary> {
    months_total(conn, &format!("{year:04}"), &year_months(year))
}

pub(crate) fn range_summary_total(conn: &Connection, from_month: &str, to_month: &str) -> rusqlite::Result<MonthSummary> {
    months_total(conn, to_month, &months_between(from_month, to_month))
}

#[tauri::command]
pub fn month_summary(state: State<Db>, month: String) -> Res<MonthSummary> {
    with_db(&state, |conn| summary(conn, &month))
}

#[derive(Serialize)]
pub struct YearMonth {
    pub(crate) month: String,
    pub(crate) income: i64,
    pub(crate) operating_expenses: i64,
    pub(crate) capital_expenses: i64,
    pub(crate) net_worth: Option<i64>,
    pub(crate) net_worth_change: Option<i64>,
}

#[tauri::command]
pub fn range_months(state: State<Db>, from_month: String, to_month: String, filter: LineFilter) -> Res<Vec<YearMonth>> {
    with_db(&state, |conn| query_months(conn, months_between(&from_month, &to_month), &filter))
}

#[cfg(test)]
pub(crate) fn query_year_months(conn: &Connection, year: i32, filter: &LineFilter) -> rusqlite::Result<Vec<YearMonth>> {
    query_months(conn, year_months(year), filter)
}

fn query_months(conn: &Connection, months: Vec<String>, filter: &LineFilter) -> rusqlite::Result<Vec<YearMonth>> {
    let mut previous_worth: Option<(String, i64)> = None;
    months
        .into_iter()
        .map(|month| {
            let flow = month_flow(conn, &month, filter)?;
            let worth = if filter.is_empty() {
                let previous_month = shift_month(&month, -1);
                let previous = match previous_worth.take() {
                    Some((known, value)) if known == previous_month => value,
                    _ => net_worth(conn, &month_end(&previous_month))?.0,
                };
                let (now, _) = net_worth(conn, &month_end(&month))?;
                previous_worth = Some((month.clone(), now));
                Some((now, now - previous))
            } else {
                None
            };
            Ok(YearMonth {
                month,
                income: flow.income,
                operating_expenses: flow.operating,
                capital_expenses: flow.capital,
                net_worth: worth.map(|w| w.0),
                net_worth_change: worth.map(|w| w.1),
            })
        })
        .collect()
}

#[tauri::command]
pub fn range_total(state: State<Db>, from_month: String, to_month: String) -> Res<MonthSummary> {
    with_db(&state, |conn| range_summary_total(conn, &from_month, &to_month))
}

#[tauri::command]
pub fn first_month(state: State<Db>) -> Res<Option<String>> {
    with_db(&state, |conn| first_transaction_month(conn))
}

pub(crate) fn first_transaction_month(conn: &Connection) -> rusqlite::Result<Option<String>> {
    conn.query_row("SELECT substr(MIN(date), 1, 7) FROM transactions", [], |r| r.get(0))
}

#[derive(Serialize)]
pub struct CategoryMonth {
    pub(crate) category_id: i64,
    pub(crate) name: String,
    pub(crate) kind: String,
    pub(crate) month: String,
    pub(crate) total: i64,
}

#[tauri::command]
pub fn category_months(state: State<Db>, from_month: String, to_month: String, filter: LineFilter) -> Res<Vec<CategoryMonth>> {
    with_db(&state, |conn| query_category_months(conn, &from_month, &to_month, &filter))
}

pub(crate) fn query_category_months(conn: &Connection, from_month: &str, to_month: &str, filter: &LineFilter) -> rusqlite::Result<Vec<CategoryMonth>> {
    let filtered = filtered_lines(filter);
    let mut stmt = conn.prepare(&format!(
        "SELECT c.id, c.name, c.kind, f.month, SUM(f.base_amount)
         FROM (SELECT v.* FROM {filtered} AND v.month BETWEEN :from_month AND :to_month) f
         JOIN categories c ON c.id = CASE WHEN :asset IS NULL AND :categories IS NULL AND f.category_scope = 'property'
                                          THEN COALESCE((SELECT g.id FROM categories g WHERE g.scope = 'property_group' ORDER BY g.id LIMIT 1), f.category_id)
                                          WHEN :asset IS NULL AND :categories IS NULL AND f.category_scope = 'vehicle'
                                          THEN COALESCE((SELECT g.id FROM categories g WHERE g.scope = 'vehicle_group' ORDER BY g.id LIMIT 1), f.category_id)
                                          WHEN :asset IS NULL AND :categories IS NULL AND :trip IS NULL AND f.category_scope = 'trip'
                                          THEN COALESCE((SELECT g.id FROM categories g WHERE g.scope = 'trip_group' ORDER BY g.id LIMIT 1), f.category_id)
                                          ELSE f.category_id END
         GROUP BY c.id, f.month ORDER BY c.kind, c.sort_order, f.month"
    ))?;
    let rows = stmt.query_map(
        named_params! {
            ":from_month": from_month,
            ":to_month": to_month,
            ":asset": filter.asset_id,
            ":trip": filter.trip_id,
            ":categories": json_ids(&filter.category_ids),
            ":accounts": json_ids(&filter.account_ids),
            ":from": filter.from,
            ":to": filter.to,
        },
        |r| Ok(CategoryMonth { category_id: r.get(0)?, name: r.get(1)?, kind: r.get(2)?, month: r.get(3)?, total: r.get(4)? }),
    )?;
    rows.collect()
}

#[derive(Serialize)]
pub struct BudgetRow {
    category_id: i64,
    name: String,
    kind: String,
    scope: String,
    planned: Option<i64>,
    actual: i64,
    previous_actual: i64,
    average: i64,
    archived: bool,
}

#[tauri::command]
pub fn budget(state: State<Db>, month: String) -> Res<Vec<BudgetRow>> {
    with_db(&state, |conn| budget_rows(conn, &month))
}

pub(crate) fn budget_rows(conn: &Connection, month: &str) -> rusqlite::Result<Vec<BudgetRow>> {
    let previous = shift_month(month, -1);
    let six_ago = shift_month(month, -6);
    let with_properties = properties_on(conn)?;
    let mut stmt = conn.prepare(
        "WITH matched AS MATERIALIZED (
             SELECT c.id AS category_id, v.month, v.base_amount
             FROM categories c JOIN line_values v
               ON (c.scope = 'property_group' AND v.category_scope = 'property') OR (c.scope = 'vehicle_group' AND v.category_scope = 'vehicle')
               OR (c.scope = 'trip_group' AND v.category_scope = 'trip')
               OR (c.scope = 'general' AND v.category_id = c.id)
             WHERE v.month BETWEEN ?3 AND ?1
         )
         SELECT c.id, c.name, c.kind, c.scope,
                (SELECT planned FROM budgets b WHERE b.month = ?1 AND b.category_id = c.id),
                COALESCE((SELECT SUM(base_amount) FROM matched m WHERE m.category_id = c.id AND m.month = ?1), 0),
                COALESCE((SELECT SUM(base_amount) FROM matched m WHERE m.category_id = c.id AND m.month = ?2), 0),
                COALESCE((SELECT SUM(base_amount) / NULLIF(COUNT(DISTINCT month), 0) FROM matched m
                          WHERE m.category_id = c.id AND m.month BETWEEN ?3 AND ?2), 0),
                c.archived_at IS NOT NULL
         FROM categories c WHERE c.scope NOT IN ('property', 'vehicle', 'trip') ORDER BY c.kind DESC, c.sort_order, c.name",
    )?;
    let rows = stmt.query_map(params![month, previous, six_ago], |r| {
        Ok(BudgetRow {
            category_id: r.get(0)?,
            name: r.get(1)?,
            kind: r.get(2)?,
            scope: r.get(3)?,
            planned: r.get(4)?,
            actual: r.get(5)?,
            previous_actual: r.get(6)?,
            average: r.get(7)?,
            archived: r.get(8)?,
        })
    })?;
    let mut list: Vec<BudgetRow> = rows.collect::<rusqlite::Result<_>>()?;
    let with_vehicles = vehicles_on(conn)?;
    let with_trips = crate::trips::module_on(conn)?;
    list.retain(|row| {
        if row.archived {
            return row.planned.is_some() || row.actual != 0;
        }
        let shown = match row.scope.as_str() {
            "property_group" => with_properties,
            "vehicle_group" => with_vehicles,
            "trip_group" => with_trips,
            _ => true,
        };
        shown || row.planned.is_some() || row.actual != 0 || row.previous_actual != 0 || row.average != 0
    });
    Ok(list)
}

#[derive(Serialize)]
pub struct YearBudget {
    planned_months: i64,
    rows: Vec<BudgetRow>,
}

#[tauri::command]
pub fn year_budget(state: State<Db>, year: i32) -> Res<YearBudget> {
    with_db(&state, |conn| year_budget_rows(conn, year))
}

pub(crate) fn year_budget_rows(conn: &Connection, year: i32) -> rusqlite::Result<YearBudget> {
    let mut rows: Vec<BudgetRow> = Vec::new();
    let mut planned_months = 0;
    for month in year_months(year) {
        let month_rows = budget_rows(conn, &month)?;
        if month_rows.iter().any(|row| row.kind == "expense" && row.planned.is_some_and(|p| p > 0)) {
            planned_months += 1;
        }
        for row in month_rows {
            match rows.iter_mut().find(|r| r.category_id == row.category_id) {
                Some(total) => {
                    total.actual += row.actual;
                    total.planned = match (total.planned, row.planned) {
                        (None, None) => None,
                        (a, b) => Some(a.unwrap_or(0) + b.unwrap_or(0)),
                    };
                }
                None => rows.push(BudgetRow { previous_actual: 0, average: 0, ..row }),
            }
        }
    }
    Ok(YearBudget { planned_months, rows })
}

#[tauri::command]
pub fn set_budget(state: State<Db>, month: String, category_id: i64, planned: Option<i64>) -> Res<()> {
    with_conn(&state, |conn| write_budget(conn, &month, category_id, planned))
}

fn write_budget(conn: &mut Connection, month: &str, category_id: i64, planned: Option<i64>) -> Res<()> {
    let tx = conn.transaction().map_err(err)?;
    write_budget_in(&tx, month, category_id, planned)?;
    tx.commit().map_err(err)
}

pub(crate) fn write_budget_in(tx: &Connection, month: &str, category_id: i64, planned: Option<i64>) -> Res<()> {
    if ASSET_SCOPES.contains(&category_scope(tx, category_id)?.as_str()) {
        return Err("invalid_category".into());
    }
    tx.execute("DELETE FROM budgets WHERE month = ?1 AND category_id = ?2", params![month, category_id]).map_err(err)?;
    if let Some(value) = planned {
        tx.execute("INSERT INTO budgets (month, category_id, planned) VALUES (?1, ?2, ?3)", params![month, category_id, value]).map_err(err)?;
    }
    Ok(())
}

#[tauri::command]
pub fn copy_budget(state: State<Db>, from_month: String, to_month: String) -> Res<()> {
    with_conn(&state, |conn| copy_budget_plan(conn, &from_month, &to_month))
}

fn copy_budget_plan(conn: &mut Connection, from_month: &str, to_month: &str) -> Res<()> {
    let source: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM budgets b JOIN categories c ON c.id = b.category_id WHERE b.month = ?1 AND c.archived_at IS NULL",
            params![from_month],
            |r| r.get(0),
        )
        .map_err(err)?;
    if source == 0 {
        return Err("nothing_to_copy".into());
    }
    let tx = conn.transaction().map_err(err)?;
    tx.execute("DELETE FROM budgets WHERE month = ?1 AND category_id IS NOT NULL", params![to_month]).map_err(err)?;
    tx.execute(
        "INSERT INTO budgets (month, category_id, planned) SELECT ?2, b.category_id, b.planned FROM budgets b
         JOIN categories c ON c.id = b.category_id WHERE b.month = ?1 AND c.archived_at IS NULL",
        params![from_month, to_month],
    )
    .map_err(err)?;
    tx.commit().map_err(err)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> Connection {
        let conn = db::open(std::path::Path::new(":memory:")).unwrap();
        db::seed_categories(&conn, "pl").unwrap();
        conn.execute_batch(
            "INSERT INTO accounts (id, name, type, currency, opening_balance, opening_date) VALUES
                (1, 'PKO', 'current', 'PLN', 100000, '2026-01-01'),
                (2, 'Revolut', 'current', 'EUR', 0, '2026-01-01'),
                (3, 'Pozyczka dla Ani', 'loan', 'PLN', 0, '2026-01-01');
             INSERT INTO exchange_rates (currency, date, rate) VALUES ('EUR', '2026-01-01', 4.0), ('EUR', '2026-03-01', 4.5);
             UPDATE categories SET expense_class = 'capital' WHERE name = 'Nieregularne';",
        )
        .unwrap();
        conn
    }

    fn category(conn: &Connection, name: &str) -> i64 {
        conn.query_row("SELECT id FROM categories WHERE name = ?1", params![name], |r| r.get(0)).unwrap()
    }

    fn add(conn: &mut Connection, kind: &str, date: &str, account: i64, to: Option<i64>, amount: i64, amount_to: Option<i64>, cat: Option<i64>) -> Res<i64> {
        let lines = cat.map(|c| vec![LineInput { id: None, amount, category_id: Some(c), asset_id: None, increases_asset_value: false, ..Default::default() }]).unwrap_or_default();
        let input = TransactionInput {
            kind: kind.into(),
            date: date.into(),
            description: String::new(),
            account_id: account,
            to_account_id: to,
            amount,
            amount_to,
            lines,
        };
        write_transaction(conn, None, &input)
    }

    fn raw(conn: &Connection, kind: &str, date: &str, account: i64, to: Option<i64>, amount: i64, amount_to: Option<i64>, rate: f64) {
        conn.execute(
            "INSERT INTO transactions (kind, date, account_id, to_account_id, amount, amount_to, rate_to_base) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![kind, date, account, to, amount, amount_to, rate],
        )
        .unwrap();
    }

    #[test]
    fn value_rate_uses_the_rates_of_their_time() {
        let mut conn = db::open(std::path::Path::new(":memory:")).unwrap();
        db::seed_categories(&conn, "pl").unwrap();
        conn.execute_batch(
            "INSERT INTO accounts (id, name, type, currency, opening_balance, opening_date) VALUES
                (1, 'PKO', 'current', 'PLN', 100000, '2026-01-01'),
                (2, 'Revolut', 'current', 'EUR', 0, '2026-01-01'),
                (3, 'Monzo', 'current', 'GBP', 0, '2026-01-01');
             INSERT INTO exchange_rates (currency, date, rate) VALUES ('EUR', '2026-12-01', 4.6);",
        )
        .unwrap();
        raw(&conn, "income", "2026-03-10", 2, None, 10000, None, 4.3);
        assert_eq!(db::value_rate(&conn, "EUR", "2026-03-31").unwrap(), Some(4.3));
        assert_eq!(db::rate_to_base(&conn, "EUR", "2026-03-31").unwrap(), Some(4.6));
        assert_eq!(db::value_rate(&conn, "EUR", "2026-12-31").unwrap(), Some(4.6));
        assert_eq!(db::value_rate(&conn, "PLN", "2026-03-31").unwrap(), Some(1.0));
        assert_eq!(net_worth(&conn, "2026-03-31").unwrap(), (143000, false));
        assert_eq!(net_worth(&conn, "2026-12-31").unwrap(), (146000, false));
        assert_eq!(crate::net_worth::query_parts(&conn, "2026-03-31").unwrap().total, 143000);

        raw(&conn, "transfer", "2026-05-05", 1, Some(3), 52000, Some(10000), 1.0);
        assert_eq!(db::value_rate(&conn, "GBP", "2026-05-31").unwrap(), Some(5.2));
        assert_eq!(db::value_rate(&conn, "GBP", "2026-04-30").unwrap(), Some(5.2));
        assert_eq!(db::rate_to_base(&conn, "GBP", "2026-05-31").unwrap(), None);
        assert_eq!(db::value_rate(&conn, "CHF", "2026-05-31").unwrap(), None);
        assert_eq!(net_worth(&conn, "2026-05-31").unwrap(), (100000 - 52000 + 43000 + 52000, false));

        let food = category(&conn, "Jedzenie");
        let id = add(&mut conn, "expense", "2026-03-20", 2, None, 1000, None, Some(food)).unwrap();
        let stored: f64 = conn.query_row("SELECT rate_to_base FROM transactions WHERE id = ?1", params![id], |r| r.get(0)).unwrap();
        assert_eq!(stored, 4.3);

        conn.execute("INSERT INTO exchange_rates (currency, date, rate) VALUES ('EUR', '2026-03-01', 4.5)", []).unwrap();
        assert_eq!(db::value_rate(&conn, "EUR", "2026-03-15").unwrap(), Some(4.5));
        assert_eq!(db::value_rate(&conn, "EUR", "2026-02-01").unwrap(), Some(4.5));
    }

    #[test]
    fn value_rate_picks_across_every_account_of_the_currency() {
        let conn = db::open(std::path::Path::new(":memory:")).unwrap();
        conn.execute_batch(
            "INSERT INTO accounts (id, name, type, currency, opening_balance, opening_date) VALUES
                (1, 'Main', 'current', 'PLN', 100000, '2026-01-01'),
                (2, 'Euro A', 'current', 'EUR', 0, '2026-01-01'),
                (3, 'Euro B', 'current', 'EUR', 0, '2026-01-01'),
                (4, 'Euro C', 'current', 'EUR', 5000, '2026-01-01'),
                (5, 'Dollars', 'current', 'USD', 7000, '2026-01-01');",
        )
        .unwrap();
        assert_eq!(db::value_rate(&conn, "USD", "2026-06-30").unwrap(), None);
        raw(&conn, "income", "2026-02-10", 2, None, 1000, None, 4.1);
        raw(&conn, "income", "2026-04-10", 3, None, 1000, None, 4.4);
        raw(&conn, "income", "2026-04-10", 2, None, 1000, None, 4.3);
        raw(&conn, "transfer", "2026-03-01", 1, Some(3), 4200, Some(1000), 1.0);
        raw(&conn, "transfer", "2026-01-15", 2, Some(3), 1000, Some(1000), 4.9);
        assert_eq!(db::value_rate(&conn, "EUR", "2026-01-31").unwrap(), Some(4.9));
        assert_eq!(db::value_rate(&conn, "EUR", "2026-02-28").unwrap(), Some(4.1));
        assert_eq!(db::value_rate(&conn, "EUR", "2026-03-31").unwrap(), Some(4.2));
        assert_eq!(db::value_rate(&conn, "EUR", "2026-04-30").unwrap(), Some(4.3));
        assert_eq!(db::value_rate(&conn, "EUR", "2025-12-31").unwrap(), Some(4.9));
        assert_eq!(db::value_rate(&conn, "USD", "2026-06-30").unwrap(), None);
    }

    #[test]
    fn value_rate_matches_rate_to_base_when_every_month_has_a_stored_rate() {
        let mut conn = setup();
        let food = category(&conn, "Jedzenie");
        let salary = category(&conn, "Wynagrodzenie");
        add(&mut conn, "income", "2026-01-15", 2, None, 50000, None, Some(salary)).unwrap();
        add(&mut conn, "expense", "2026-04-15", 2, None, 12000, None, Some(food)).unwrap();
        raw(&conn, "income", "2026-02-10", 2, None, 3000, None, 9.9);
        raw(&conn, "transfer", "2026-06-10", 1, Some(2), 9000, Some(2000), 1.0);
        for month in 1..=12 {
            let end = month_end(&format!("2026-{month:02}"));
            assert_eq!(db::value_rate(&conn, "EUR", &end).unwrap(), db::rate_to_base(&conn, "EUR", &end).unwrap(), "{end}");
            let expected: i64 = [(1, "PLN"), (2, "EUR"), (3, "PLN")]
                .iter()
                .map(|(id, currency)| (account_balance(&conn, *id, &end).unwrap() as f64 * db::rate_to_base(&conn, currency, &end).unwrap().unwrap()).round() as i64)
                .sum();
            assert_eq!(net_worth(&conn, &end).unwrap(), (expected, false), "{end}");
        }
    }

    #[test]
    fn negative_and_zero_amounts_net_in_every_total_and_transfers_stay_positive() {
        let mut conn = setup();
        let food = category(&conn, "Jedzenie");
        let salary = category(&conn, "Wynagrodzenie");
        let bought = add(&mut conn, "expense", "2026-02-10", 1, None, 30000, None, Some(food)).unwrap();
        let returned = add(&mut conn, "expense", "2026-02-12", 1, None, -5000, None, Some(food)).unwrap();
        add(&mut conn, "expense", "2026-02-13", 1, None, 0, None, Some(food)).unwrap();
        add(&mut conn, "income", "2026-02-14", 1, None, -2000, None, Some(salary)).unwrap();
        let split = TransactionInput {
            kind: "expense".into(),
            date: "2026-02-15".into(),
            description: String::new(),
            account_id: 1,
            to_account_id: None,
            amount: 5000,
            amount_to: None,
            lines: [8000, -3000].map(|amount| LineInput { id: None, amount, category_id: Some(food), asset_id: None, increases_asset_value: false, ..Default::default() }).to_vec(),
        };
        write_transaction(&mut conn, None, &split).unwrap();

        assert_eq!(account_balance(&conn, 1, "2026-02-28").unwrap(), 100000 - 30000 + 5000 - 2000 - 5000);
        let month = summary(&conn, "2026-02").unwrap();
        assert_eq!((month.income, month.operating_expenses, month.net_worth_change), (-2000, 30000, -32000));
        let budget = budget_rows(&conn, "2026-02").unwrap();
        let actual = |id: i64| budget.iter().find(|row| row.category_id == id).unwrap().actual;
        assert_eq!((actual(food), actual(salary)), (30000, -2000));
        let totals: Vec<(i64, i64)> =
            query_category_months(&conn, "2026-02", "2026-02", &LineFilter::default()).unwrap().iter().map(|row| (row.category_id, row.total)).collect();
        assert!(totals.contains(&(food, 30000)) && totals.contains(&(salary, -2000)));

        for amount in [0, -100] {
            assert_eq!(add(&mut conn, "transfer", "2026-02-20", 1, Some(3), amount, None, None).unwrap_err(), "amount_positive");
        }
        let refused = conn.execute(
            "INSERT INTO transactions (kind, date, account_id, to_account_id, amount, amount_to, rate_to_base) VALUES ('transfer', '2026-02-20', 1, 3, -100, -100, 1)",
            [],
        );
        assert_eq!(refused.unwrap_err().sqlite_extended_error_code(), Some(rusqlite::ffi::SQLITE_CONSTRAINT_CHECK));

        let refund = |conn: &Connection, transaction_id: i64| refunds::RefundInput {
            transaction_id,
            line_id: line_ids(&conn, transaction_id).unwrap()[0],
            date: "2026-02-20".into(),
            payouts: vec![refunds::RefundPayoutInput { account_id: 1, amount: 1000, received: None }],
        };
        let negative = refund(&conn, returned);
        assert_eq!(refunds::add_refund(&mut conn, &negative, "2026-03-01").unwrap_err(), "refund_negative_purchase");
        let positive = refund(&conn, bought);
        refunds::add_refund(&mut conn, &positive, "2026-03-01").unwrap();
        let mut edited = TransactionInput {
            kind: "expense".into(),
            date: "2026-02-10".into(),
            description: String::new(),
            account_id: 1,
            to_account_id: None,
            amount: -100,
            amount_to: None,
            lines: vec![LineInput { id: Some(positive.line_id), amount: -100, category_id: Some(food), asset_id: None, increases_asset_value: false, ..Default::default() }],
        };
        assert_eq!(save_transaction(&mut conn, Some(bought), &edited).unwrap_err(), "refunded_amount_positive");
        edited.amount = 20000;
        edited.lines[0].amount = 20000;
        save_transaction(&mut conn, Some(bought), &edited).unwrap();
        assert_eq!(crate::recurring::create(&conn, returned, "monthly", 1, false, None).unwrap_err(), "amount_positive");
    }

    #[test]
    fn balances_and_month_summary() {
        let mut conn = setup();
        let salary = category(&conn, "Wynagrodzenie");
        let food = category(&conn, "Jedzenie");
        let irregular = category(&conn, "Nieregularne");
        add(&mut conn, "income", "2026-02-10", 1, None, 920000, None, Some(salary)).unwrap();
        add(&mut conn, "expense", "2026-02-12", 1, None, 18640, None, Some(food)).unwrap();
        add(&mut conn, "expense", "2026-02-20", 1, None, 150000, None, Some(irregular)).unwrap();

        assert_eq!(account_balance(&conn, 1, "2026-02-28").unwrap(), 100000 + 920000 - 18640 - 150000);
        let s = summary(&conn, "2026-02").unwrap();
        assert_eq!(s.income, 920000);
        assert_eq!(s.operating_expenses, 18640);
        assert_eq!(s.capital_expenses, 150000);
        assert_eq!(s.result, 920000 - 18640);
        assert_eq!(s.cash_flow, 920000 - 18640 - 150000);
        assert_eq!(s.net_worth_change, 920000 - 18640 - 150000);
    }

    #[test]
    fn a_credit_card_behaves_like_a_current_account() {
        for account_type in ["current", "credit_card"] {
            let mut conn = setup();
            let food = category(&conn, "Jedzenie");
            let card = write_account(&conn, None, &AccountInput { account_type: account_type.into(), ..account_input("Card") }).unwrap();

            add(&mut conn, "expense", "2026-02-10", card, None, 25000, None, Some(food)).unwrap();
            assert_eq!(account_balance(&conn, card, "2026-02-28").unwrap(), -25000);
            assert_eq!(net_worth(&conn, "2026-02-28").unwrap(), (75000, false));

            add(&mut conn, "transfer", "2026-03-05", 1, Some(card), 10000, None, None).unwrap();
            assert_eq!(account_balance(&conn, card, "2026-03-31").unwrap(), -15000);
            assert_eq!(account_balance(&conn, 1, "2026-03-31").unwrap(), 90000);
            assert_eq!(net_worth(&conn, "2026-03-31").unwrap(), (75000, false));

            let february = summary(&conn, "2026-02").unwrap();
            assert_eq!((february.operating_expenses, february.net_worth_change), (25000, -25000));
            let march = summary(&conn, "2026-03").unwrap();
            assert_eq!((march.income, march.operating_expenses, march.net_worth_change), (0, 0, 0));
            let listed = query_accounts(&conn, "2026-03", None).unwrap().into_iter().find(|a| a.id == card).unwrap();
            assert_eq!((listed.account_type.as_str(), listed.balance, listed.base_balance, listed.month_change), (account_type, -15000, Some(-15000), 10000));
        }
    }

    #[test]
    fn currency_transfer_keeps_historical_rate() {
        let mut conn = setup();
        let food = category(&conn, "Jedzenie");
        add(&mut conn, "transfer", "2026-02-05", 1, Some(2), 43000, Some(10000), None).unwrap();
        add(&mut conn, "expense", "2026-02-06", 2, None, 2400, None, Some(food)).unwrap();
        assert_eq!(account_balance(&conn, 2, "2026-02-28").unwrap(), 7600);
        let s = summary(&conn, "2026-02").unwrap();
        assert_eq!(s.operating_expenses, 9600);
        conn.execute("INSERT INTO exchange_rates (currency, date, rate) VALUES ('EUR', '2026-02-01', 5.0)", []).unwrap();
        assert_eq!(summary(&conn, "2026-02").unwrap().operating_expenses, 9600);
    }

    #[test]
    fn transfers_are_neutral_and_validated() {
        let mut conn = setup();
        add(&mut conn, "transfer", "2026-02-05", 1, Some(3), 50000, None, None).unwrap();
        let s = summary(&conn, "2026-02").unwrap();
        assert_eq!(s.income + s.operating_expenses + s.capital_expenses, 0);
        assert_eq!(s.net_worth_change, 0);
        assert_eq!(account_balance(&conn, 3, "2026-02-28").unwrap(), 50000);
        assert_eq!(add(&mut conn, "transfer", "2026-02-05", 1, Some(1), 100, None, None).unwrap_err(), "same_account");
        assert_eq!(add(&mut conn, "transfer", "2026-02-05", 1, Some(2), 100, None, None).unwrap_err(), "amount_to_required");
        let salary = category(&conn, "Wynagrodzenie");
        assert_eq!(add(&mut conn, "expense", "2026-02-05", 1, None, 100, None, Some(salary)).unwrap_err(), "category_kind_mismatch");
    }

    #[test]
    fn leasing_reduces_net_worth() {
        let conn = setup();
        conn.execute_batch(
            "INSERT INTO assets (id, kind, role, name, currency) VALUES (1, 'vehicle', 'vehicle', 'Toyota', 'PLN');
             INSERT INTO leasing_contracts (asset_id, instalment, instalments_total, start_date, buyout_amount, currency)
             VALUES (1, 100000, 24, '2026-01-15', 500000, 'PLN');",
        )
        .unwrap();
        let (worth, _) = net_worth(&conn, "2026-03-31").unwrap();
        assert_eq!(worth, 100000 - (24 - 3) * 100000 - 500000);
    }

    fn add_rule(conn: &Connection, category_id: i64) {
        let template = TransactionInput {
            kind: "expense".into(),
            date: "2026-02-01".into(),
            description: "Gym pass".into(),
            account_id: 1,
            to_account_id: None,
            amount: 100,
            amount_to: None,
            lines: vec![LineInput { id: None, amount: 100, category_id: Some(category_id), asset_id: None, increases_asset_value: false, ..Default::default() }],
        };
        conn.execute(
            "INSERT INTO recurring_rules (template, frequency, interval, day, start_date, auto_confirm, last_generated)
             VALUES (?1, 'monthly', 1, 1, '2026-02-01', 0, '2026-02-01')",
            params![serde_json::to_string(&template).unwrap()],
        )
        .unwrap();
    }

    fn rule_categories(conn: &Connection) -> Vec<Option<i64>> {
        let json: String = conn.query_row("SELECT template FROM recurring_rules", [], |r| r.get(0)).unwrap();
        let template: TransactionInput = serde_json::from_str(&json).unwrap();
        template.lines.iter().map(|l| l.category_id).collect()
    }

    #[test]
    fn unused_account_can_be_deleted() {
        let mut conn = setup();
        conn.execute("INSERT INTO account_valuations (account_id, date, value) VALUES (2, '2026-02-01', 500)", []).unwrap();
        remove_account(&mut conn, 2).unwrap();
        let left: i64 = conn.query_row("SELECT COUNT(*) FROM accounts WHERE id = 2", [], |r| r.get(0)).unwrap();
        let valuations: i64 = conn.query_row("SELECT COUNT(*) FROM account_valuations", [], |r| r.get(0)).unwrap();
        assert_eq!((left, valuations), (0, 0));
    }

    #[test]
    fn account_used_by_transaction_cannot_be_deleted() {
        let mut conn = setup();
        add(&mut conn, "transfer", "2026-02-01", 1, Some(3), 100, None, None).unwrap();
        assert_eq!(remove_account(&mut conn, 1).unwrap_err(), "account_in_use");
        assert_eq!(remove_account(&mut conn, 3).unwrap_err(), "account_in_use");
        remove_account(&mut conn, 2).unwrap();
    }

    #[test]
    fn account_used_by_recurring_template_cannot_be_deleted() {
        let mut conn = setup();
        let food = category(&conn, "Jedzenie");
        add_rule(&conn, food);
        assert_eq!(remove_account(&mut conn, 1).unwrap_err(), "account_in_use");
        let count: i64 = conn.query_row("SELECT COUNT(*) FROM accounts WHERE id = 1", [], |r| r.get(0)).unwrap();
        assert_eq!(count, 1);
    }

    #[test]
    fn category_used_only_by_rule_template_cannot_be_deleted() {
        let mut conn = setup();
        let food = category(&conn, "Jedzenie");
        add_rule(&conn, food);
        let rules: i64 = conn.query_row(&format!("SELECT {RULES_USING_CATEGORY} FROM categories c WHERE c.id = ?1"), params![food], |r| r.get(0)).unwrap();
        assert_eq!(rules, 1);
        assert_eq!(remove_category(&mut conn, food).unwrap_err(), "category_in_use");
        let unused = category(&conn, "Nieregularne");
        remove_category(&mut conn, unused).unwrap();
    }

    #[test]
    fn category_with_only_budget_plan_reports_plans() {
        let conn = setup();
        let food = category(&conn, "Jedzenie");
        conn.execute("INSERT INTO budgets (month, category_id, planned) VALUES ('2026-03', ?1, 10000)", params![food]).unwrap();
        let listed = query_categories(&conn).unwrap();
        let row = listed.iter().find(|c| c.id == food).unwrap();
        assert_eq!((row.usage, row.plans, row.rules), (0, 1, 0));
        let other = listed.iter().find(|c| c.name == "Nieregularne").unwrap();
        assert_eq!(other.plans, 0);
    }

    #[test]
    fn merge_rewrites_rule_templates() {
        let mut conn = setup();
        let food = category(&conn, "Jedzenie");
        let irregular = category(&conn, "Nieregularne");
        add_rule(&conn, food);
        merge(&mut conn, food, irregular).unwrap();
        assert_eq!(rule_categories(&conn), vec![Some(irregular)]);
        remove_category(&mut conn, food).unwrap();
    }

    fn stored_rate(conn: &Connection, id: i64) -> f64 {
        conn.query_row("SELECT rate_to_base FROM transactions WHERE id = ?1", params![id], |r| r.get(0)).unwrap()
    }

    fn eur_expense(conn: &Connection) -> TransactionInput {
        let food = category(conn, "Jedzenie");
        TransactionInput {
            kind: "expense".into(),
            date: "2026-02-10".into(),
            description: "Lunch".into(),
            account_id: 2,
            to_account_id: None,
            amount: 1000,
            amount_to: None,
            lines: vec![LineInput { id: None, amount: 1000, category_id: Some(food), asset_id: None, increases_asset_value: false, ..Default::default() }],
        }
    }

    #[test]
    fn edit_keeps_rate_unless_date_or_account_changes() {
        let mut conn = setup();
        let mut input = eur_expense(&conn);
        let id = write_transaction(&mut conn, None, &input).unwrap();
        assert_eq!(stored_rate(&conn, id), 4.0);
        conn.execute("INSERT INTO exchange_rates (currency, date, rate) VALUES ('EUR', '2026-02-10', 5.0)", []).unwrap();

        input.description = "Dinner".into();
        write_transaction(&mut conn, Some(id), &input).unwrap();
        assert_eq!(stored_rate(&conn, id), 4.0);

        input.amount = 2000;
        input.lines[0].amount = 2000;
        write_transaction(&mut conn, Some(id), &input).unwrap();
        assert_eq!(stored_rate(&conn, id), 4.0);
        assert_eq!(summary(&conn, "2026-02").unwrap().operating_expenses, 8000);

        input.date = "2026-03-05".into();
        write_transaction(&mut conn, Some(id), &input).unwrap();
        assert_eq!(stored_rate(&conn, id), 4.5);
    }

    #[test]
    fn edit_to_other_currency_account_recaptures_rate() {
        let mut conn = setup();
        let mut input = eur_expense(&conn);
        let id = write_transaction(&mut conn, None, &input).unwrap();
        input.account_id = 1;
        write_transaction(&mut conn, Some(id), &input).unwrap();
        assert_eq!(stored_rate(&conn, id), 1.0);
    }

    #[test]
    fn a_booking_without_a_stored_rate_before_its_date_takes_the_rate_of_its_time() {
        let mut conn = setup();
        conn.execute("DELETE FROM exchange_rates", []).unwrap();
        let mut input = eur_expense(&conn);
        assert_eq!(write_transaction(&mut conn, None, &input).unwrap_err(), "missing_rate");
        raw(&conn, "income", "2026-01-20", 2, None, 5000, None, 4.2);
        raw(&conn, "income", "2026-02-15", 2, None, 5000, None, 4.4);
        let first = write_transaction(&mut conn, None, &input).unwrap();
        assert_eq!(stored_rate(&conn, first), 4.2);
        input.date = "2026-01-05".into();
        let early = write_transaction(&mut conn, None, &input).unwrap();
        assert_eq!(stored_rate(&conn, early), 4.2);
        conn.execute("INSERT INTO exchange_rates (currency, date, rate) VALUES ('EUR', '2026-04-01', 4.6)", []).unwrap();
        input.date = "2026-02-20".into();
        let later = write_transaction(&mut conn, None, &input).unwrap();
        assert_eq!(stored_rate(&conn, later), 4.4);
        input.date = "2026-04-02".into();
        let rated = write_transaction(&mut conn, None, &input).unwrap();
        assert_eq!(stored_rate(&conn, rated), 4.6);
        input.date = "2025-12-01".into();
        let before_all = write_transaction(&mut conn, None, &input).unwrap();
        assert_eq!(stored_rate(&conn, before_all), 4.6);
    }

    #[test]
    fn an_edit_with_a_new_date_never_takes_its_own_rate() {
        let mut conn = setup();
        conn.execute("DELETE FROM exchange_rates", []).unwrap();
        raw(&conn, "income", "2026-01-20", 2, None, 5000, None, 4.2);
        let mut input = eur_expense(&conn);
        let id = write_transaction(&mut conn, None, &input).unwrap();
        conn.execute("UPDATE transactions SET rate_to_base = 4.9 WHERE id = ?1", params![id]).unwrap();
        input.description = "Dinner".into();
        write_transaction(&mut conn, Some(id), &input).unwrap();
        assert_eq!(stored_rate(&conn, id), 4.9);
        input.date = "2026-02-11".into();
        write_transaction(&mut conn, Some(id), &input).unwrap();
        assert_eq!(stored_rate(&conn, id), 4.2);
        conn.execute("DELETE FROM transactions WHERE id <> ?1", params![id]).unwrap();
        input.date = "2026-02-12".into();
        assert_eq!(write_transaction(&mut conn, Some(id), &input).unwrap_err(), "missing_rate");
        assert_eq!(stored_rate(&conn, id), 4.2);
    }

    #[test]
    fn edit_recapture_without_rate_fails() {
        let mut conn = setup();
        let mut input = eur_expense(&conn);
        let id = write_transaction(&mut conn, None, &input).unwrap();
        conn.execute("DELETE FROM exchange_rates WHERE currency = 'EUR'", []).unwrap();
        input.description = "Dinner".into();
        write_transaction(&mut conn, Some(id), &input).unwrap();
        assert_eq!(stored_rate(&conn, id), 4.0);
        input.date = "2026-02-11".into();
        assert_eq!(write_transaction(&mut conn, Some(id), &input).unwrap_err(), "missing_rate");
        assert_eq!(stored_rate(&conn, id), 4.0);
    }

    #[test]
    fn copy_budget_refuses_empty_source_and_copies_otherwise() {
        let mut conn = setup();
        let food = category(&conn, "Jedzenie");
        conn.execute("INSERT INTO budgets (month, category_id, planned) VALUES ('2026-03', ?1, 50000)", params![food]).unwrap();
        assert_eq!(copy_budget_plan(&mut conn, "2026-02", "2026-03").unwrap_err(), "nothing_to_copy");
        let planned = |conn: &Connection, month: &str| -> Option<i64> {
            conn.query_row("SELECT planned FROM budgets WHERE month = ?1 AND category_id = ?2", params![month, food], |r| r.get(0))
                .optional()
                .unwrap()
        };
        assert_eq!(planned(&conn, "2026-03"), Some(50000));
        conn.execute("INSERT INTO budgets (month, category_id, planned) VALUES ('2026-02', ?1, 30000)", params![food]).unwrap();
        copy_budget_plan(&mut conn, "2026-02", "2026-03").unwrap();
        assert_eq!(planned(&conn, "2026-03"), Some(30000));
    }

    #[test]
    fn an_archived_category_stays_in_the_budget_only_in_months_with_amounts() {
        let mut conn = setup();
        let food = category(&conn, "Jedzenie");
        let health = category(&conn, "Zdrowie");
        let gifts = category(&conn, "Prezenty");
        add_described(&mut conn, "2026-03-05", 1, 4999, health, "Apteka");
        add_described(&mut conn, "2026-03-10", 1, 12000, food, "Sklep");
        add_described(&mut conn, "2026-04-10", 1, 3000, food, "Sklep");
        write_budget(&mut conn, "2026-03", food, Some(50000)).unwrap();
        write_budget(&mut conn, "2026-04", gifts, Some(20000)).unwrap();
        archive_category(&conn, health, true).unwrap();
        archive_category(&conn, gifts, true).unwrap();

        let march = budget_rows(&conn, "2026-03").unwrap();
        let shown = march.iter().find(|r| r.category_id == health).unwrap();
        assert!(shown.archived);
        assert_eq!(shown.actual, 4999);
        assert!(!march.iter().any(|r| r.category_id == gifts));
        let flow = month_flow(&conn, "2026-03", &LineFilter::default()).unwrap();
        let expenses = |rows: &[BudgetRow]| -> (i64, i64) {
            let list: Vec<&BudgetRow> = rows.iter().filter(|r| r.kind == "expense").collect();
            (list.iter().map(|r| r.actual).sum(), list.iter().filter_map(|r| r.planned).sum())
        };
        assert_eq!(expenses(&march), (flow.operating + flow.capital, flow.planned));

        let april = budget_rows(&conn, "2026-04").unwrap();
        assert!(!april.iter().any(|r| r.category_id == health));
        assert!(april.iter().find(|r| r.category_id == gifts).unwrap().archived);
        let flow = month_flow(&conn, "2026-04", &LineFilter::default()).unwrap();
        assert_eq!(expenses(&april), (flow.operating + flow.capital, flow.planned));

        let may = budget_rows(&conn, "2026-05").unwrap();
        assert!(!may.iter().any(|r| r.category_id == health || r.category_id == gifts));
        assert!(may.iter().any(|r| r.category_id == food));

        copy_budget_plan(&mut conn, "2026-04", "2026-05").unwrap_err();
        copy_budget_plan(&mut conn, "2026-03", "2026-05").unwrap();
        let copied: Vec<i64> = conn.prepare("SELECT category_id FROM budgets WHERE month = '2026-05'").unwrap().query_map([], |r| r.get(0)).unwrap().map(|r| r.unwrap()).collect();
        assert_eq!(copied, vec![food]);
    }

    fn account_input(name: &str) -> AccountInput {
        AccountInput {
            name: name.into(),
            account_type: "current".into(),
            loan_direction: None,
            counterparty: None,
            due_date: None,
            currency: "PLN".into(),
            opening_balance: 0,
            opening_date: "2026-01-01".into(),
            notes: String::new(),
            number: None,
        }
    }

    #[test]
    fn duplicate_account_name_is_rejected_ignoring_case_and_spaces() {
        let conn = setup();
        assert_eq!(write_account(&conn, None, &account_input("PKO")).unwrap_err(), "account_name_taken");
        assert_eq!(write_account(&conn, None, &account_input(" pko ")).unwrap_err(), "account_name_taken");
        let id = write_account(&conn, None, &account_input("mBank")).unwrap();
        assert!(id > 3);
    }

    #[test]
    fn rename_to_existing_account_name_is_rejected_but_own_name_works() {
        let conn = setup();
        assert_eq!(write_account(&conn, Some(2), &account_input("Pko")).unwrap_err(), "account_name_taken");
        write_account(&conn, Some(1), &account_input(" pko ")).unwrap();
        let name: String = conn.query_row("SELECT name FROM accounts WHERE id = 1", [], |r| r.get(0)).unwrap();
        assert_eq!(name, "pko");
        write_account(&conn, Some(2), &account_input("Revolut")).unwrap();
    }

    fn account_update(conn: &Connection, id: i64, currency: &str) -> Res<i64> {
        write_account(conn, Some(id), &AccountInput { currency: currency.into(), notes: "edited".into(), ..account_input(&format!("Account {id}")) })
    }

    fn account_state(conn: &Connection, id: i64) -> (String, String, String) {
        conn.query_row("SELECT name, currency, notes FROM accounts WHERE id = ?1", params![id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).unwrap()
    }

    fn assert_currency_locked(conn: &Connection, id: i64) {
        let before = account_state(conn, id);
        let (kept, other) = if before.1 == "EUR" { ("EUR", "PLN") } else { ("PLN", "EUR") };
        assert_eq!(account_update(conn, id, other).unwrap_err(), "account_currency_locked");
        assert_eq!(account_state(conn, id), before);
        account_update(conn, id, kept).unwrap();
        assert_eq!(account_state(conn, id), (format!("Account {id}"), kept.into(), "edited".into()));
    }

    #[test]
    fn currency_of_an_account_with_a_transaction_is_locked() {
        let mut conn = setup();
        let food = category(&conn, "Jedzenie");
        add(&mut conn, "expense", "2026-02-01", 1, None, 1000, None, Some(food)).unwrap();
        assert_currency_locked(&conn, 1);
    }

    #[test]
    fn currency_of_a_transfer_target_is_locked() {
        let mut conn = setup();
        add(&mut conn, "transfer", "2026-02-01", 1, Some(2), 4000, Some(1000), None).unwrap();
        assert_currency_locked(&conn, 2);
    }

    #[test]
    fn currency_of_an_account_used_only_by_a_recurring_rule_is_locked() {
        let conn = setup();
        let food = category(&conn, "Jedzenie");
        add_rule(&conn, food);
        assert_currency_locked(&conn, 1);
    }

    #[test]
    fn currency_of_an_unused_account_can_be_changed() {
        let conn = setup();
        account_update(&conn, 2, "PLN").unwrap();
        assert_eq!(account_state(&conn, 2).1, "PLN");
        assert_eq!(account_update(&conn, 999, "PLN").unwrap_err(), "not_found");
    }

    #[test]
    fn unique_violation_on_account_name_maps_to_code() {
        let conn = setup();
        let error = conn.execute("INSERT INTO accounts (name, type, currency, opening_date) VALUES ('PKO', 'current', 'PLN', '2026-01-01')", []).unwrap_err();
        assert_eq!(account_error(error), "account_name_taken");
    }

    fn base(conn: &Connection) -> String {
        db::base_currency(conn).unwrap()
    }

    #[test]
    fn base_currency_switches_while_no_transactions_exist() {
        let mut conn = setup();
        change_base_currency(&mut conn, "EUR").unwrap();
        assert_eq!(base(&conn), "EUR");
        let bases: i64 = conn.query_row("SELECT COUNT(*) FROM currencies WHERE is_base = 1", [], |r| r.get(0)).unwrap();
        assert_eq!(bases, 1);
        let rates: i64 = conn.query_row("SELECT COUNT(*) FROM exchange_rates", [], |r| r.get(0)).unwrap();
        assert_eq!(rates, 0);
        assert_eq!(change_base_currency(&mut conn, "XYZ").unwrap_err(), "not_found");
        change_base_currency(&mut conn, "PLN").unwrap();
        assert_eq!(base(&conn), "PLN");
    }

    #[test]
    fn base_currency_is_locked_once_a_transaction_exists() {
        let mut conn = setup();
        let food = category(&conn, "Jedzenie");
        add(&mut conn, "expense", "2026-02-01", 1, None, 1000, None, Some(food)).unwrap();
        assert_eq!(change_base_currency(&mut conn, "EUR").unwrap_err(), "base_currency_locked");
        assert_eq!(base(&conn), "PLN");
        change_base_currency(&mut conn, "PLN").unwrap();
    }

    #[test]
    fn onboarding_flag_and_completion() {
        let mut conn = db::open(std::path::Path::new(":memory:")).unwrap();
        assert!(!needs_onboarding(&conn).unwrap());
        conn.execute("INSERT INTO settings (key, value) VALUES (?1, '0')", params![ONBOARDING_KEY]).unwrap();
        assert!(needs_onboarding(&conn).unwrap());
        let duplicate = [account_input("PKO"), account_input("pko")];
        assert_eq!(finish_onboarding(&mut conn, &duplicate).unwrap_err(), "account_name_taken");
        let accounts: i64 = conn.query_row("SELECT COUNT(*) FROM accounts", [], |r| r.get(0)).unwrap();
        assert_eq!(accounts, 0);
        assert!(needs_onboarding(&conn).unwrap());
        finish_onboarding(&mut conn, &[account_input("PKO"), account_input("Cash")]).unwrap();
        let accounts: i64 = conn.query_row("SELECT COUNT(*) FROM accounts", [], |r| r.get(0)).unwrap();
        assert_eq!(accounts, 2);
        assert!(!needs_onboarding(&conn).unwrap());
        assert_eq!(read_settings(&conn).unwrap().get(ONBOARDING_KEY).map(String::as_str), Some("1"));
    }

    #[test]
    fn existing_profile_with_accounts_skips_onboarding() {
        let conn = setup();
        conn.execute("INSERT INTO settings (key, value) VALUES (?1, '0')", params![ONBOARDING_KEY]).unwrap();
        assert!(!needs_onboarding(&conn).unwrap());
    }

    fn add_described(conn: &mut Connection, date: &str, account: i64, amount: i64, cat: i64, description: &str) -> i64 {
        let input = TransactionInput {
            kind: "expense".into(),
            date: date.into(),
            description: description.into(),
            account_id: account,
            to_account_id: None,
            amount,
            amount_to: None,
            lines: vec![LineInput { id: None, amount, category_id: Some(cat), asset_id: None, increases_asset_value: false, ..Default::default() }],
        };
        write_transaction(conn, None, &input).unwrap()
    }

    fn found_ids(conn: &Connection, query: &str, limit: usize) -> Vec<i64> {
        find_transactions(conn, query, limit, None).unwrap().iter().map(|r| r.id).collect()
    }

    #[test]
    fn search_transactions_across_months() {
        let mut conn = setup();
        let food = category(&conn, "Jedzenie");
        let health = category(&conn, "Zdrowie");
        conn.execute("UPDATE accounts SET name = 'Gotówka Łódź' WHERE id = 3", []).unwrap();
        let shop = add_described(&mut conn, "2026-01-10", 1, 18640, food, "ŻABKA Śródmieście");
        let pharmacy = add_described(&mut conn, "2026-03-05", 1, 4999, health, "Apteka");
        let cash = add_described(&mut conn, "2026-02-20", 3, 1200, food, "Kiosk");
        let later_shop = add_described(&mut conn, "2026-03-05", 1, 2500, food, "żabka");

        assert_eq!(found_ids(&conn, "żabka", 200), vec![later_shop, shop]);
        assert_eq!(found_ids(&conn, "  ŚRÓDMIEŚCIE ", 200), vec![shop]);
        assert_eq!(found_ids(&conn, "zdrow", 200), vec![pharmacy]);
        assert_eq!(found_ids(&conn, "GOTÓWKA łódź", 200), vec![cash]);
        assert_eq!(found_ids(&conn, "186,40", 200), vec![shop]);
        assert_eq!(found_ids(&conn, "186.4", 200), vec![shop]);
        assert_eq!(found_ids(&conn, "186", 200), vec![shop]);
        assert_eq!(found_ids(&conn, "49,99", 200), vec![pharmacy]);
        assert_eq!(found_ids(&conn, "jedzenie", 200), vec![later_shop, cash, shop]);
        assert_eq!(found_ids(&conn, "jedzenie", 2), vec![later_shop, cash]);
        assert!(found_ids(&conn, "   ", 200).is_empty());
        assert!(found_ids(&conn, "brak", 200).is_empty());
        let row = &find_transactions(&conn, "apteka", 200, None).unwrap()[0];
        assert_eq!((row.date.as_str(), row.account_name.as_str(), row.lines[0].category_name.as_deref()), ("2026-03-05", "PKO", Some("Zdrowie")));
    }

    #[test]
    fn search_finds_negative_amounts_by_their_digits() {
        let found = |query: &str, amount: i64| SearchText::new(query).unwrap().matches(&[amount], &[]);
        assert!(found("1,50", -150));
        assert!(found("-1,50", -150));
        assert!(found("1.5", -150));
        assert!(found("0,05", -5));
        assert!(found("-0,05", -5));
        assert!(found("1234,56", -123456));
        assert!(!found("-1,50", 150));
        assert!(!found("1,05", -150));
    }

    #[test]
    fn account_history_lists_every_year_of_one_account_newest_first() {
        let mut conn = setup();
        let food = category(&conn, "Jedzenie");
        let january = add_described(&mut conn, "2026-01-10", 1, 1000, food, "Sklep");
        let other = add_described(&mut conn, "2026-02-10", 3, 2000, food, "Kiosk");
        let next_year = add_described(&mut conn, "2027-03-05", 1, 3000, food, "Sklep");
        let transfer = TransactionInput {
            kind: "transfer".into(),
            date: "2026-06-01".into(),
            description: String::new(),
            account_id: 3,
            to_account_id: Some(1),
            amount: 500,
            amount_to: None,
            lines: Vec::new(),
        };
        let incoming = save_transaction(&mut conn, None, &transfer).unwrap();

        let ids = |account: i64| read_account_history(&conn, account, None).unwrap().transactions.iter().map(|r| r.id).collect::<Vec<_>>();
        assert_eq!(ids(1), vec![next_year, incoming, january]);
        assert_eq!(ids(3), vec![incoming, other]);
        assert!(ids(2).is_empty());
        assert!(read_account_history(&conn, 1, None).unwrap().refunds.is_empty());
    }

    #[test]
    fn month_helpers() {
        assert_eq!(month_end("2028-02"), "2028-02-29");
        assert_eq!(month_end("2026-11"), "2026-11-30");
        assert_eq!(shift_month("2026-01", -1), "2025-12");
        assert_eq!(shift_month("2026-12", 1), "2027-01");
    }

    fn dump(conn: &Connection, sql: &str) -> Vec<Vec<Value>> {
        let mut stmt = conn.prepare(sql).unwrap();
        let count = stmt.column_count();
        stmt.query_map([], |r| (0..count).map(|i| r.get::<_, Value>(i)).collect()).unwrap().collect::<rusqlite::Result<_>>().unwrap()
    }

    fn undo(conn: &mut Connection, log: &mut UndoLog, profile: &str, token: u64) -> Res<&'static str> {
        log.undo(conn, profile, token)
    }

    #[test]
    fn undo_transaction_restores_rows_ids_and_balances() {
        let mut conn = setup();
        let food = category(&conn, "Jedzenie");
        let health = category(&conn, "Zdrowie");
        add(&mut conn, "expense", "2026-02-01", 1, None, 500, None, Some(food)).unwrap();
        let input = TransactionInput {
            kind: "expense".into(),
            date: "2026-02-12".into(),
            description: "Pharmacy and food".into(),
            account_id: 1,
            to_account_id: None,
            amount: 3000,
            amount_to: None,
            lines: vec![
                LineInput { id: None, amount: 1000, category_id: Some(food), asset_id: None, increases_asset_value: false, ..Default::default() },
                LineInput { id: None, amount: 2000, category_id: Some(health), asset_id: None, increases_asset_value: false, ..Default::default() },
            ],
        };
        let id = write_transaction(&mut conn, None, &input).unwrap();
        add_rule(&conn, food);
        conn.execute_batch(&format!(
            "INSERT INTO tags (id, name) VALUES (7, 'trip');
             INSERT INTO transaction_tags (transaction_id, tag_id) VALUES ({id}, 7);
             INSERT INTO recurring_occurrences (rule_id, date, status, transaction_id) VALUES (1, '2026-02-12', 'created', {id});"
        ))
        .unwrap();
        let tables = [
            "SELECT * FROM transactions ORDER BY id",
            "SELECT * FROM transaction_lines ORDER BY id",
            "SELECT * FROM transaction_tags",
            "SELECT * FROM recurring_occurrences",
        ];
        let before: Vec<_> = tables.iter().map(|sql| dump(&conn, sql)).collect();
        let balance = account_balance(&conn, 1, "2026-02-28").unwrap();

        let mut log = UndoLog::default();
        let token = log.push("anna", remove_transaction(&mut conn, id).unwrap());
        assert_eq!(account_balance(&conn, 1, "2026-02-28").unwrap(), balance + 3000);
        assert_eq!(dump(&conn, &format!("SELECT COUNT(*) FROM transaction_lines WHERE transaction_id = {id}"))[0][0], Value::Integer(0));

        assert_eq!(undo(&mut conn, &mut log, "anna", token).unwrap(), "transaction");
        let after: Vec<_> = tables.iter().map(|sql| dump(&conn, sql)).collect();
        assert_eq!(after, before);
        assert_eq!(account_balance(&conn, 1, "2026-02-28").unwrap(), balance);
        assert_eq!(summary(&conn, "2026-02").unwrap().operating_expenses, 3500);
        assert_eq!(undo(&mut conn, &mut log, "anna", token).unwrap_err(), "undo_expired");
    }

    #[test]
    fn undo_account_restores_valuations() {
        let mut conn = setup();
        conn.execute("INSERT INTO account_valuations (account_id, date, value) VALUES (2, '2026-02-01', 500), (2, '2026-03-01', 700)", []).unwrap();
        let before = (dump(&conn, "SELECT * FROM accounts WHERE id = 2"), dump(&conn, "SELECT * FROM account_valuations ORDER BY date"));
        let mut log = UndoLog::default();
        let token = log.push("anna", remove_account(&mut conn, 2).unwrap());
        assert!(dump(&conn, "SELECT * FROM accounts WHERE id = 2").is_empty());
        assert_eq!(undo(&mut conn, &mut log, "anna", token).unwrap(), "account");
        let after = (dump(&conn, "SELECT * FROM accounts WHERE id = 2"), dump(&conn, "SELECT * FROM account_valuations ORDER BY date"));
        assert_eq!(after, before);
    }

    #[test]
    fn undo_category_restores_the_row() {
        let mut conn = setup();
        let irregular = category(&conn, "Nieregularne");
        let sql = format!("SELECT * FROM categories WHERE id = {irregular}");
        let before = dump(&conn, &sql);
        let mut log = UndoLog::default();
        let token = log.push("anna", remove_category(&mut conn, irregular).unwrap());
        assert!(dump(&conn, &sql).is_empty());
        assert_eq!(undo(&mut conn, &mut log, "anna", token).unwrap(), "category");
        assert_eq!(dump(&conn, &sql), before);
    }

    #[test]
    fn undo_refuses_unknown_tokens_other_profiles_and_taken_ids() {
        let mut conn = setup();
        let mut log = UndoLog::default();
        assert_eq!(undo(&mut conn, &mut log, "anna", 42).unwrap_err(), "undo_expired");

        let token = log.push("anna", remove_account(&mut conn, 2).unwrap());
        assert_eq!(undo(&mut conn, &mut log, "jan", token).unwrap_err(), "undo_expired");
        assert_eq!(undo(&mut conn, &mut log, "anna", token).unwrap(), "account");

        let token = log.push("anna", remove_account(&mut conn, 2).unwrap());
        conn.execute("INSERT INTO accounts (id, name, type, currency, opening_date) VALUES (2, 'Other', 'cash', 'PLN', '2026-01-01')", []).unwrap();
        assert_eq!(undo(&mut conn, &mut log, "anna", token).unwrap_err(), "undo_expired");
        assert_eq!(dump(&conn, "SELECT name FROM accounts WHERE id = 2")[0][0], Value::Text("Other".into()));
    }

    #[test]
    fn undo_of_an_account_respects_the_case_insensitive_name() {
        let mut conn = setup();
        let mut log = UndoLog::default();
        let token = log.push("anna", remove_account(&mut conn, 2).unwrap());
        conn.execute("INSERT INTO accounts (name, type, currency, opening_date) VALUES ('REVOLUT', 'cash', 'PLN', '2026-01-01')", []).unwrap();
        assert_eq!(undo(&mut conn, &mut log, "anna", token).unwrap_err(), "undo_expired");
        assert_eq!(dump(&conn, "SELECT COUNT(*) FROM accounts WHERE lower(name) = 'revolut'")[0][0], Value::Integer(1));
        assert!(dump(&conn, "SELECT * FROM accounts WHERE id = 2").is_empty());
        assert_eq!(log.position("anna", token).unwrap_err(), "undo_expired");

        conn.execute("INSERT INTO accounts (id, name, type, currency, opening_date) VALUES (5, 'Łódź', 'cash', 'PLN', '2026-01-01')", []).unwrap();
        let token = log.push("anna", remove_account(&mut conn, 5).unwrap());
        conn.execute("INSERT INTO accounts (name, type, currency, opening_date) VALUES ('ŁÓDŹ', 'cash', 'PLN', '2026-01-01')", []).unwrap();
        assert_eq!(undo(&mut conn, &mut log, "anna", token).unwrap_err(), "undo_expired");
    }

    #[test]
    fn deleting_a_missing_row_is_not_found_and_records_nothing() {
        let mut conn = setup();
        assert_eq!(remove_transaction(&mut conn, 999).unwrap_err(), "not_found");
        assert_eq!(remove_account(&mut conn, 999).unwrap_err(), "not_found");
        assert_eq!(remove_category(&mut conn, 999).unwrap_err(), "not_found");
    }

    #[test]
    fn blocked_undo_keeps_the_entry_until_the_reference_is_back() {
        let mut conn = setup();
        conn.execute("INSERT INTO categories (name, kind) VALUES ('Kino', 'expense')", []).unwrap();
        let cinema = category(&conn, "Kino");
        let id = add(&mut conn, "expense", "2026-02-10", 1, None, 2500, None, Some(cinema)).unwrap();
        let mut log = UndoLog::default();
        let transaction = log.push("anna", remove_transaction(&mut conn, id).unwrap());
        let category_token = log.push("anna", remove_category(&mut conn, cinema).unwrap());

        assert_eq!(undo(&mut conn, &mut log, "anna", transaction).unwrap_err(), "undo_blocked");
        assert_eq!(undo(&mut conn, &mut log, "anna", transaction).unwrap_err(), "undo_blocked");
        assert!(dump(&conn, &format!("SELECT * FROM transactions WHERE id = {id}")).is_empty());
        assert_eq!(undo(&mut conn, &mut log, "anna", category_token).unwrap(), "category");
        assert_eq!(undo(&mut conn, &mut log, "anna", transaction).unwrap(), "transaction");
        assert_eq!(dump(&conn, &format!("SELECT category_id FROM transaction_lines WHERE transaction_id = {id}"))[0][0], Value::Integer(cinema));
        assert_eq!(undo(&mut conn, &mut log, "anna", transaction).unwrap_err(), "undo_expired");
        assert_eq!(undo(&mut conn, &mut log, "anna", 999).unwrap_err(), "undo_expired");
    }

    #[test]
    fn blocked_undo_of_a_transaction_waits_for_its_account() {
        let mut conn = setup();
        conn.execute("INSERT INTO accounts (id, name, type, currency, opening_date) VALUES (4, 'Cash', 'cash', 'PLN', '2026-01-01')", []).unwrap();
        let food = category(&conn, "Jedzenie");
        let id = add(&mut conn, "expense", "2026-02-10", 4, None, 700, None, Some(food)).unwrap();
        let mut log = UndoLog::default();
        let transaction = log.push("anna", remove_transaction(&mut conn, id).unwrap());
        let account = log.push("anna", remove_account(&mut conn, 4).unwrap());

        assert_eq!(undo(&mut conn, &mut log, "anna", transaction).unwrap_err(), "undo_blocked");
        assert_eq!(undo(&mut conn, &mut log, "jan", transaction).unwrap_err(), "undo_expired");
        assert_eq!(undo(&mut conn, &mut log, "anna", account).unwrap(), "account");
        assert_eq!(undo(&mut conn, &mut log, "anna", transaction).unwrap(), "transaction");
    }

    #[test]
    fn undo_log_keeps_the_last_entries_and_clears() {
        let mut conn = setup();
        let mut log = UndoLog::default();
        let first = log.push("anna", remove_account(&mut conn, 2).unwrap());
        for _ in 0..UNDO_LIMIT {
            log.push("anna", deleted("category", Vec::new(), None));
        }
        assert_eq!(log.position("anna", first).unwrap_err(), "undo_expired");
        let last = log.push("anna", deleted("category", Vec::new(), None));
        log.clear();
        assert_eq!(log.position("anna", last).unwrap_err(), "undo_expired");
    }

    const PROPERTY_TWIN: i64 = 1000;

    fn on_property(category: i64, asset_id: Option<i64>) -> i64 {
        if asset_id.is_some() { category + PROPERTY_TWIN } else { category }
    }

    fn asset_expense(food: i64, description: &str, lines: Vec<(i64, Option<i64>)>) -> TransactionInput {
        TransactionInput {
            kind: "expense".into(),
            date: "2026-02-10".into(),
            description: description.into(),
            account_id: 1,
            to_account_id: None,
            amount: lines.iter().map(|(amount, _)| amount).sum(),
            amount_to: None,
            lines: lines
                .into_iter()
                .map(|(amount, asset_id)| LineInput { id: None, amount, category_id: Some(on_property(food, asset_id)), asset_id, increases_asset_value: false, ..Default::default() })
                .collect(),
        }
    }

    fn line_assets(conn: &Connection, id: i64) -> Vec<Option<i64>> {
        let mut stmt = conn.prepare("SELECT asset_id FROM transaction_lines WHERE transaction_id = ?1 ORDER BY id").unwrap();
        stmt.query_map(params![id], |r| r.get(0)).unwrap().collect::<rusqlite::Result<_>>().unwrap()
    }

    fn setup_assets(conn: &Connection) {
        conn.execute_batch(
            "INSERT INTO assets (id, kind, role, name, currency) VALUES (1, 'real_estate', 'rental', 'Flat', 'PLN');
             INSERT INTO assets (id, kind, role, name, currency, archived_at) VALUES (2, 'real_estate', 'own_use', 'Old house', 'PLN', '2026-01-15 10:00:00');
             INSERT INTO categories (id, kind, expense_class, name, scope)
             SELECT id + 1000, kind, expense_class, name, 'property' FROM categories WHERE scope = 'general' AND kind = 'expense';",
        )
        .unwrap();
    }

    #[test]
    fn lines_store_and_return_their_asset() {
        let mut conn = setup();
        setup_assets(&conn);
        let food = category(&conn, "Jedzenie");
        let id = save_transaction(&mut conn, None, &asset_expense(food, "Rent", vec![(1000, Some(1)), (500, None)])).unwrap();
        assert_eq!(line_assets(&conn, id), vec![Some(1), None]);
        let rows = read_transactions(&conn, Some("2026-02"), None).unwrap();
        let lines = &rows.iter().find(|r| r.id == id).unwrap().lines;
        assert_eq!(lines.iter().map(|l| l.asset_name.clone()).collect::<Vec<_>>(), vec![Some("Flat".to_string()), None]);
    }

    #[test]
    fn unknown_asset_is_rejected() {
        let mut conn = setup();
        setup_assets(&conn);
        let food = category(&conn, "Jedzenie");
        let input = asset_expense(food, "Rent", vec![(1000, Some(99))]);
        assert_eq!(save_transaction(&mut conn, None, &input).unwrap_err(), "unknown_asset");
        assert_eq!(write_transaction(&mut conn, None, &input).unwrap_err(), "unknown_asset");
    }

    #[test]
    fn archived_asset_cannot_be_newly_assigned_but_is_kept_on_edit() {
        let mut conn = setup();
        setup_assets(&conn);
        let food = category(&conn, "Jedzenie");
        assert_eq!(save_transaction(&mut conn, None, &asset_expense(food, "Rent", vec![(1000, Some(2))])).unwrap_err(), "asset_archived");
        let id = save_transaction(&mut conn, None, &asset_expense(food, "Rent", vec![(1000, Some(1))])).unwrap();
        assert_eq!(save_transaction(&mut conn, Some(id), &asset_expense(food, "Rent", vec![(1000, Some(2))])).unwrap_err(), "asset_archived");
        conn.execute("UPDATE assets SET archived_at = '2026-03-01 10:00:00' WHERE id = 1", []).unwrap();
        save_transaction(&mut conn, Some(id), &asset_expense(food, "Rent paid", vec![(600, Some(1)), (400, None)])).unwrap();
        assert_eq!(line_assets(&conn, id), vec![Some(1), None]);
        save_transaction(&mut conn, Some(id), &asset_expense(food, "Rent paid", vec![(1000, None)])).unwrap();
        assert_eq!(line_assets(&conn, id), vec![None]);
    }

    #[test]
    fn archived_asset_does_not_block_recurring_generation() {
        let mut conn = setup();
        setup_assets(&conn);
        let food = category(&conn, "Jedzenie");
        let id = write_transaction(&mut conn, None, &asset_expense(food, "Old house tax", vec![(1000, Some(2))])).unwrap();
        assert_eq!(line_assets(&conn, id), vec![Some(2)]);
    }

    #[test]
    fn transfers_ignore_line_assets() {
        let mut conn = setup();
        setup_assets(&conn);
        let input = TransactionInput {
            kind: "transfer".into(),
            date: "2026-02-10".into(),
            description: String::new(),
            account_id: 1,
            to_account_id: Some(3),
            amount: 500,
            amount_to: None,
            lines: vec![LineInput { id: None, amount: 500, category_id: None, asset_id: Some(2), increases_asset_value: true, ..Default::default() }],
        };
        let id = save_transaction(&mut conn, None, &input).unwrap();
        assert!(line_assets(&conn, id).is_empty());
    }

    #[test]
    fn suggestion_carries_the_asset_of_the_last_transaction_with_that_description() {
        let mut conn = setup();
        setup_assets(&conn);
        let food = category(&conn, "Jedzenie");
        save_transaction(&mut conn, None, &asset_expense(food, "Water", vec![(1000, None)])).unwrap();
        save_transaction(&mut conn, None, &asset_expense(food, "Water", vec![(700, Some(1)), (300, None)])).unwrap();
        save_transaction(&mut conn, None, &asset_expense(food, "Wine", vec![(2000, None)])).unwrap();
        let found = suggestions(&conn, "wa").unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].description.as_str(), found[0].asset_id, found[0].amount), ("Water", Some(1), 1000));
        let wine = suggestions(&conn, "Wi").unwrap();
        assert_eq!(wine[0].asset_id, None);
    }

    const ANY_PROPERTY: i64 = 0;
    const CAR_A: i64 = 4;
    const CAR_B: i64 = 5;

    fn by_property(asset_id: i64) -> LineFilter {
        LineFilter { asset_id: Some(asset_id), ..LineFilter::default() }
    }

    fn filter_setup() -> (Connection, i64, i64, Vec<i64>) {
        let mut conn = setup();
        setup_assets(&conn);
        conn.execute("INSERT INTO assets (id, kind, role, name, currency) VALUES (3, 'real_estate', 'rental', 'Garage', 'PLN')", []).unwrap();
        let food = category(&conn, "Jedzenie");
        let salary = category(&conn, "Wynagrodzenie");
        let irregular = category(&conn, "Nieregularne");
        let rent = save_transaction(&mut conn, None, &asset_expense(food, "Repair", vec![(1000, Some(1))])).unwrap();
        let split = save_transaction(&mut conn, None, &asset_expense(food, "Shop", vec![(600, Some(1)), (400, None), (300, Some(3))])).unwrap();
        let plain = save_transaction(&mut conn, None, &asset_expense(food, "Lunch", vec![(2500, None)])).unwrap();
        let income = save_transaction(
            &mut conn,
            None,
            &TransactionInput {
                kind: "income".into(),
                description: "Tenant".into(),
                lines: vec![LineInput { id: None, amount: 200000, category_id: Some(salary), asset_id: Some(1), increases_asset_value: false, ..Default::default() }],
                amount: 200000,
                ..asset_expense(food, "", vec![(200000, None)])
            },
        )
        .unwrap();
        let capex = save_transaction(&mut conn, None, &asset_expense(irregular, "Boiler", vec![(50000, Some(1))])).unwrap();
        let euro = save_transaction(&mut conn, None, &TransactionInput { account_id: 2, ..asset_expense(food, "Abroad", vec![(1000, Some(1)), (500, None)]) }).unwrap();
        let march = save_transaction(&mut conn, None, &TransactionInput { date: "2026-03-02".into(), ..asset_expense(food, "Repair", vec![(700, Some(1))]) }).unwrap();
        add(&mut conn, "transfer", "2026-02-11", 1, Some(3), 500, None, None).unwrap();
        (conn, food, salary, vec![rent, split, plain, income, capex, euro, march])
    }

    #[test]
    fn month_list_filters_to_transactions_with_a_line_on_the_property() {
        let (conn, _, _, ids) = filter_setup();
        let [rent, split, plain, income, capex, euro, _march] = ids[..] else { panic!() };
        let all = read_transactions(&conn, Some("2026-02"), None).unwrap();
        assert_eq!(all.len(), 7);
        let mut flat: Vec<i64> = read_transactions(&conn, Some("2026-02"), Some(1)).unwrap().iter().map(|r| r.id).collect();
        flat.sort();
        assert_eq!(flat, vec![rent, split, income, capex, euro]);
        assert!(!flat.contains(&plain));
        let garage: Vec<i64> = read_transactions(&conn, Some("2026-02"), Some(3)).unwrap().iter().map(|r| r.id).collect();
        assert_eq!(garage, vec![split]);
        assert!(read_transactions(&conn, Some("2026-02"), Some(2)).unwrap().is_empty());
        let rows = read_transactions(&conn, Some("2026-02"), Some(1)).unwrap();
        let shown = rows.iter().find(|r| r.id == split).unwrap();
        assert_eq!(shown.lines.len(), 3);
        assert_eq!(shown.lines.iter().map(|l| l.base_amount).collect::<Vec<_>>(), vec![600, 400, 300]);
        let abroad = rows.iter().find(|r| r.id == euro).unwrap();
        assert_eq!(abroad.lines.iter().map(|l| l.base_amount).collect::<Vec<_>>(), vec![4000, 2000]);
        assert_eq!(abroad.base_amount, 6000);
    }

    #[test]
    fn dashboard_sums_follow_the_property_filter_line_by_line() {
        let (conn, food, salary, _) = filter_setup();
        let whole = summary(&conn, "2026-02").unwrap();
        assert_eq!(whole.operating_expenses, 1000 + 1300 + 2500 + 6000);
        let flat = month_flow(&conn, "2026-02", &by_property(1)).unwrap();
        assert_eq!((flat.income, flat.operating, flat.capital), (200000, 1000 + 600 + 4000, 50000));
        let garage = month_flow(&conn, "2026-02", &by_property(3)).unwrap();
        assert_eq!((garage.income, garage.operating, garage.capital), (0, 300, 0));
        let months = query_category_months(&conn, "2026-01", "2026-12", &by_property(1)).unwrap();
        let cell = |cat: i64, month: &str| months.iter().find(|m| m.category_id == cat && m.month == month).map(|m| m.total);
        assert_eq!(cell(food + PROPERTY_TWIN, "2026-02"), Some(5600));
        assert_eq!(cell(food + PROPERTY_TWIN, "2026-03"), Some(700));
        assert_eq!(cell(salary, "2026-02"), Some(200000));
        assert_eq!(cell(food, "2026-02"), None);
        let all = query_category_months(&conn, "2026-01", "2026-12", &LineFilter::default()).unwrap();
        let group = category(&conn, "Nieruchomości");
        let total = |cat: i64, month: &str| all.iter().find(|m| m.category_id == cat && m.month == month).map(|m| m.total);
        assert_eq!(total(food, "2026-02"), Some(400 + 2500 + 2000));
        assert_eq!(total(group, "2026-02"), Some(1000 + 600 + 300 + 50000 + 4000));
        assert_eq!(total(group, "2026-03"), Some(700));
        assert_eq!(total(food + PROPERTY_TWIN, "2026-02"), None);
    }

    #[test]
    fn search_finds_property_names_when_the_module_is_on_and_respects_the_filter() {
        let (conn, _, _, ids) = filter_setup();
        let [rent, split, _, _, _, _, march] = ids[..] else { panic!() };
        assert!(found_ids(&conn, "garage", 200).is_empty());
        conn.execute("INSERT OR REPLACE INTO settings (key, value) VALUES ('module_properties', '1')", []).unwrap();
        assert_eq!(found_ids(&conn, "garage", 200), vec![split]);
        let repairs: Vec<i64> = find_transactions(&conn, "repair", 200, Some(1)).unwrap().iter().map(|r| r.id).collect();
        assert_eq!(repairs, vec![march, rent]);
        assert!(find_transactions(&conn, "repair", 200, Some(3)).unwrap().is_empty());
        let garage_shop: Vec<i64> = find_transactions(&conn, "shop", 200, Some(3)).unwrap().iter().map(|r| r.id).collect();
        assert_eq!(garage_shop, vec![split]);
        assert!(find_transactions(&conn, "lunch", 200, Some(1)).unwrap().is_empty());
    }

    #[test]
    fn any_property_lists_transactions_with_a_line_on_some_property() {
        let (conn, _, _, ids) = filter_setup();
        let [rent, split, plain, income, capex, euro, march] = ids[..] else { panic!() };
        let mut any: Vec<i64> = read_transactions(&conn, Some("2026-02"), Some(ANY_PROPERTY)).unwrap().iter().map(|r| r.id).collect();
        any.sort();
        assert_eq!(any, vec![rent, split, income, capex, euro]);
        assert!(!any.contains(&plain));
        assert!(read_transactions(&conn, Some("2026-02"), Some(ANY_PROPERTY)).unwrap().iter().all(|r| r.kind != "transfer"));
        let shops: Vec<i64> = find_transactions(&conn, "shop", 200, Some(ANY_PROPERTY)).unwrap().iter().map(|r| r.id).collect();
        assert_eq!(shops, vec![split]);
        let repairs: Vec<i64> = find_transactions(&conn, "repair", 200, Some(ANY_PROPERTY)).unwrap().iter().map(|r| r.id).collect();
        assert_eq!(repairs, vec![march, rent]);
        assert!(find_transactions(&conn, "lunch", 200, Some(ANY_PROPERTY)).unwrap().is_empty());
    }

    #[test]
    fn any_property_sums_only_lines_on_some_property() {
        let (conn, food, salary, _) = filter_setup();
        let whole = summary(&conn, "2026-02").unwrap();
        let any = month_flow(&conn, "2026-02", &by_property(ANY_PROPERTY)).unwrap();
        assert_eq!((any.income, any.operating, any.capital), (200000, 1000 + 600 + 300 + 4000, 50000));
        let flat = month_flow(&conn, "2026-02", &by_property(1)).unwrap();
        let garage = month_flow(&conn, "2026-02", &by_property(3)).unwrap();
        assert_eq!(any.operating, flat.operating + garage.operating);
        assert_eq!(whole.operating_expenses - any.operating, 400 + 2500 + 2000);
        let months = query_category_months(&conn, "2026-01", "2026-12", &by_property(ANY_PROPERTY)).unwrap();
        let cell = |cat: i64, month: &str| months.iter().find(|m| m.category_id == cat && m.month == month).map(|m| m.total);
        assert_eq!(cell(food + PROPERTY_TWIN, "2026-02"), Some(1000 + 600 + 300 + 4000));
        assert_eq!(cell(food + PROPERTY_TWIN, "2026-03"), Some(700));
        assert_eq!(cell(salary, "2026-02"), Some(200000));
        assert_eq!(cell(food, "2026-02"), None);
        assert_eq!(cell(category(&conn, "Nieruchomości"), "2026-02"), None);
    }

    #[test]
    fn a_property_sale_reaches_the_balance_but_not_the_month_summary() {
        let mut conn = setup();
        setup_assets(&conn);
        let salary = category(&conn, "Wynagrodzenie");
        add(&mut conn, "income", "2026-02-10", 1, None, 920000, None, Some(salary)).unwrap();
        let before = summary(&conn, "2026-02").unwrap();
        let sale = crate::assets::DisposalInput { disposal: "sold".into(), date: "2026-02-20".into(), price: Some(50000000), account_id: Some(1), note: String::new() };
        crate::assets::dispose_asset(&mut conn, 1, &sale, "2026-11-29").unwrap();
        let after = summary(&conn, "2026-02").unwrap();
        assert_eq!((after.income, after.result, after.cash_flow, after.savings_rate), (before.income, before.result, before.cash_flow, before.savings_rate));
        assert_eq!(after.net_worth - before.net_worth, 50000000);
        assert_eq!(account_balance(&conn, 1, "2026-02-20").unwrap(), 100000 + 920000 + 50000000);
        let rows = read_transactions(&conn, Some("2026-02"), None).unwrap();
        let sold = rows.iter().find(|r| r.sale_asset_id == Some(1)).unwrap();
        assert_eq!((sold.kind.as_str(), sold.description.as_str(), sold.amount, sold.lines.len()), ("income", "Sprzedaż: Flat", 50000000, 0));
        assert!(rows.iter().filter(|r| r.id != sold.id).all(|r| r.sale_asset_id.is_none()));
        assert!(read_transactions(&conn, Some("2026-02"), Some(1)).unwrap().is_empty());
        assert!(suggestions(&conn, "Sprze").unwrap().is_empty());
    }

    #[test]
    fn a_sale_does_not_hide_an_older_transaction_with_the_same_description() {
        let mut conn = setup();
        setup_assets(&conn);
        let food = category(&conn, "Jedzenie");
        let input = TransactionInput {
            kind: "expense".into(),
            date: "2026-02-01".into(),
            description: "Sprzedaż: Flat".into(),
            account_id: 1,
            to_account_id: None,
            amount: 1000,
            amount_to: None,
            lines: vec![LineInput { id: None, amount: 1000, category_id: Some(food), asset_id: None, increases_asset_value: false, ..Default::default() }],
        };
        write_transaction(&mut conn, None, &input).unwrap();
        let sale = crate::assets::DisposalInput { disposal: "sold".into(), date: "2026-02-20".into(), price: Some(50000), account_id: Some(1), note: String::new() };
        crate::assets::dispose_asset(&mut conn, 1, &sale, "2026-11-29").unwrap();
        let found: Vec<(String, String)> = suggestions(&conn, "Sprze").unwrap().into_iter().map(|s| (s.description, s.kind)).collect();
        assert_eq!(found, vec![("Sprzedaż: Flat".to_string(), "expense".to_string())]);
    }

    fn currency(conn: &Connection, code: &str) -> Option<Currency> {
        currencies(conn).unwrap().into_iter().find(|c| c.code == code)
    }

    #[test]
    fn every_nbp_currency_is_seeded_for_onboarding() {
        let conn = setup();
        let all = currencies(&conn).unwrap();
        assert_eq!(all[0].code, "PLN");
        assert!(all.len() >= 30);
        assert!(all.iter().all(|c| c.nbp));
        let eur = currency(&conn, "EUR").unwrap();
        assert!(eur.in_use && !eur.is_base);
        assert!(!currency(&conn, "NOK").unwrap().in_use);
    }

    #[test]
    fn a_custom_currency_is_added_with_a_valid_unused_code() {
        let conn = setup();
        assert_eq!(insert_currency(&conn, " vnd ", " dong ").unwrap(), "VND");
        let vnd = currency(&conn, "VND").unwrap();
        assert_eq!((vnd.name.as_str(), vnd.nbp, vnd.in_use, vnd.rate), ("dong", false, false, None));
        assert_eq!(insert_currency(&conn, "VND", "dong").unwrap_err(), "currency_exists");
        assert_eq!(insert_currency(&conn, "eur", "euro").unwrap_err(), "currency_exists");
        for code in ["VN", "VNDD", "V1D", "ŁÓD", ""] {
            assert_eq!(insert_currency(&conn, code, "x").unwrap_err(), "invalid_currency_code", "{code}");
        }
        assert_eq!(insert_currency(&conn, "AED", "  ").unwrap_err(), "name_required");
        assert!(currency(&conn, "AED").is_none());
        set_rate_for(&conn, "VND", "2026-11-01", 0.00016);
        assert_eq!(db::rate_to_base(&conn, "VND", "2026-11-15").unwrap(), Some(0.00016));
        assert!(db::rate_to_base(&conn, "AED", "2026-11-15").unwrap().is_none());
    }

    #[test]
    fn only_a_manually_saved_rate_flags_a_currency() {
        let conn = setup();
        for (code, rate) in [("USD", 4.0), ("CHF", 4.5), ("JPY", 0.027)] {
            conn.execute("INSERT INTO exchange_rates (currency, date, rate, source) VALUES (?1, '2026-12-20', ?2, 'nbp')", params![code, rate]).unwrap();
        }
        let flagged = |code: &str| currency(&conn, code).unwrap().manual_rate;
        assert!(!flagged("USD") && !flagged("CHF") && !flagged("JPY"));
        assert!(currency(&conn, "USD").unwrap().rate_date.is_some());
        set_rate_for(&conn, "CHF", "2026-12-01", 4.4);
        set_rate_for(&conn, "HUF", "2026-12-21", 0.011);
        assert!(flagged("CHF") && flagged("HUF"));
        assert!(!flagged("USD") && !flagged("JPY"));
    }

    fn set_rate_for(conn: &Connection, code: &str, date: &str, rate: f64) {
        conn.execute("INSERT INTO exchange_rates (currency, date, rate, source) VALUES (?1, ?2, ?3, 'manual')", params![code, date, rate]).unwrap();
    }

    #[test]
    fn a_custom_currency_without_a_rate_gives_missing_rate() {
        let mut conn = setup();
        insert_currency(&conn, "VND", "dong").unwrap();
        conn.execute("INSERT INTO accounts (id, name, type, currency, opening_date) VALUES (9, 'Hanoi', 'cash', 'VND', '2026-01-01')", []).unwrap();
        let food = category(&conn, "Jedzenie");
        let input = TransactionInput {
            kind: "expense".into(),
            date: "2026-11-10".into(),
            description: String::new(),
            account_id: 9,
            to_account_id: None,
            amount: 5000,
            amount_to: None,
            lines: vec![LineInput { id: None, amount: 5000, category_id: Some(food), asset_id: None, increases_asset_value: false, ..Default::default() }],
        };
        assert_eq!(save_transaction(&mut conn, None, &input).unwrap_err(), "missing_rate");
        set_rate_for(&conn, "VND", "2026-11-01", 0.00016);
        assert!(save_transaction(&mut conn, None, &input).is_ok());
    }

    #[test]
    fn only_an_unused_custom_currency_can_be_removed() {
        let mut conn = setup();
        insert_currency(&conn, "VND", "dong").unwrap();
        set_rate_for(&conn, "VND", "2026-11-01", 0.00016);
        conn.execute("INSERT INTO accounts (id, name, type, currency, opening_date) VALUES (9, 'Hanoi', 'cash', 'VND', '2026-01-01')", []).unwrap();
        assert_eq!(remove_currency(&mut conn, "VND").unwrap_err(), "currency_in_use");
        conn.execute("DELETE FROM accounts WHERE id = 9", []).unwrap();
        remove_currency(&mut conn, "VND").unwrap();
        assert!(currency(&conn, "VND").is_none());
        let rates: i64 = conn.query_row("SELECT COUNT(*) FROM exchange_rates WHERE currency = 'VND'", [], |r| r.get(0)).unwrap();
        assert_eq!(rates, 0);

        insert_currency(&conn, "VND", "dong").unwrap();
        conn.execute_batch(
            "INSERT INTO trips (id, name) VALUES (5, 'Hanoi');
             INSERT INTO trip_participants (id, trip_id, name, is_me, sort_order) VALUES (1, 5, 'Ja', 1, 0), (2, 5, 'Ola', 0, 1);
             INSERT INTO trip_costs (trip_id, date, description, category_id, amount, currency, rate_to_base)
                 VALUES (5, '2026-11-02', 'Pho', (SELECT MIN(id) FROM categories), 100000, 'VND', 0.00016);",
        )
        .unwrap();
        assert!(currency(&conn, "VND").unwrap().in_use);
        assert_eq!(remove_currency(&mut conn, "VND").unwrap_err(), "currency_in_use");
        conn.execute_batch(
            "DELETE FROM trip_costs;
             INSERT INTO trip_settlements (trip_id, from_participant, to_participant, date, amount, currency, rate_to_base)
                 VALUES (5, 2, 1, '2026-11-03', 50000, 'VND', 0.00016);",
        )
        .unwrap();
        assert_eq!(remove_currency(&mut conn, "VND").unwrap_err(), "currency_in_use");
        conn.execute("DELETE FROM trip_settlements", []).unwrap();
        remove_currency(&mut conn, "VND").unwrap();
        assert_eq!(remove_currency(&mut conn, "NOK").unwrap_err(), "currency_not_custom");
        assert_eq!(remove_currency(&mut conn, "PLN").unwrap_err(), "currency_not_custom");
        assert_eq!(remove_currency(&mut conn, "VND").unwrap_err(), "not_found");
    }

    #[test]
    fn a_custom_currency_with_an_nbp_rate_counts_as_nbp() {
        let conn = setup();
        insert_currency(&conn, "AED", "dirham").unwrap();
        assert!(!currency(&conn, "AED").unwrap().nbp);
        conn.execute("INSERT INTO exchange_rates (currency, date, rate, source) VALUES ('AED', '2026-11-28', 1.1, 'nbp')", []).unwrap();
        assert!(currency(&conn, "AED").unwrap().nbp);
    }

    fn property_setup() -> Connection {
        let conn = setup();
        conn.execute_batch(
            "INSERT INTO assets (id, kind, role, name, currency) VALUES (1, 'real_estate', 'rental', 'Flat', 'PLN'), (2, 'real_estate', 'own_use', 'Home', 'PLN'),
                 (3, 'vehicle', 'vehicle', 'Car', 'PLN');",
        )
        .unwrap();
        conn
    }

    fn lines_expense(kind: &str, date: &str, lines: Vec<(i64, i64, Option<i64>, bool)>) -> TransactionInput {
        TransactionInput {
            kind: kind.into(),
            date: date.into(),
            description: String::new(),
            account_id: 1,
            to_account_id: None,
            amount: lines.iter().map(|l| l.0).sum(),
            amount_to: None,
            lines: lines
                .into_iter()
                .map(|(amount, category, asset_id, increases)| LineInput { id: None, amount, category_id: Some(category), asset_id, increases_asset_value: increases, ..Default::default() })
                .collect(),
        }
    }

    #[test]
    fn property_figures_for_a_year_equal_the_transaction_totals_of_that_year() {
        let mut conn = property_setup();
        let rent = category(&conn, "Inne przychody");
        let fee = category(&conn, "Czynsz");
        let power = category(&conn, "Prąd");
        let repairs = category(&conn, "Remonty");
        let food = category(&conn, "Jedzenie");
        for month in 1..=12 {
            let date = format!("2026-{month:02}-10");
            save_transaction(&mut conn, None, &lines_expense("income", &date, vec![(250000, rent, Some(1), false)])).unwrap();
            save_transaction(&mut conn, None, &lines_expense("expense", &date, vec![(60000, fee, Some(1), false), (15000, power, Some(2), false), (3000, food, None, false)])).unwrap();
        }
        save_transaction(&mut conn, None, &lines_expense("income", "2025-12-10", vec![(250000, rent, Some(1), false)])).unwrap();
        save_transaction(&mut conn, None, &lines_expense("expense", "2027-01-10", vec![(60000, fee, Some(1), false)])).unwrap();
        let outlay = save_transaction(&mut conn, None, &lines_expense("expense", "2026-05-20", vec![(900000, repairs, Some(2), true)])).unwrap();
        let bill = save_transaction(&mut conn, None, &lines_expense("expense", "2026-07-15", vec![(40000, power, Some(1), false)])).unwrap();
        let line: i64 = conn.query_row("SELECT id FROM transaction_lines WHERE transaction_id = ?1", params![bill], |r| r.get(0)).unwrap();
        let refund = crate::refunds::RefundInput {
            transaction_id: bill,
            line_id: line,
            date: "2026-08-01".into(),
            payouts: vec![crate::refunds::RefundPayoutInput { account_id: 1, amount: 10000, received: None }],
        };
        crate::refunds::add_refund_in(&conn, &refund, "2026-12-31").unwrap();
        let transfer = TransactionInput { kind: "transfer".into(), to_account_id: Some(3), amount: 50000, ..lines_expense("transfer", "2026-03-03", vec![]) };
        save_transaction(&mut conn, None, &transfer).unwrap();
        assert!(outlay > 0);

        let year = serde_json::to_value(crate::assets::query_property_period(&conn, "2026-01", "2026-12").unwrap()).unwrap();
        let flow = |asset: i64| {
            let filter = LineFilter { asset_id: Some(asset), ..Default::default() };
            year_months(2026).iter().fold((0, 0, 0), |sum, month| {
                let f = month_flow(&conn, month, &filter).unwrap();
                (sum.0 + f.income, sum.1 + f.operating, sum.2 + f.capital)
            })
        };
        for (index, asset) in [(0, 1), (1, 2)] {
            let row = &year["rows"][index];
            assert_eq!(row["asset_id"], asset);
            let figures = (row["income"].as_i64().unwrap(), row["costs"].as_i64().unwrap(), row["capex"].as_i64().unwrap());
            assert_eq!(figures, flow(asset));
        }
        assert_eq!(flow(1), (3000000, 720000 + 30000, 0));
        assert_eq!(flow(2), (0, 180000, 900000));
        let all = flow(ALL_PROPERTIES);
        let totals = &year["totals"];
        assert_eq!(totals["rental_income"].as_i64().unwrap(), all.0);
        assert_eq!(totals["rental_costs"].as_i64().unwrap() + totals["own_use_costs"].as_i64().unwrap(), all.1);
        assert_eq!(totals["rental_capex"].as_i64().unwrap() + totals["own_use_capex"].as_i64().unwrap(), all.2);
        assert_eq!(totals["rental_result"].as_i64().unwrap(), 3000000 - 750000);
    }

    #[test]
    fn category_months_add_up_to_the_month_income_and_expenses() {
        let mut conn = property_setup();
        conn.execute("INSERT INTO trips (id, name) VALUES (1, 'Lisbon')", []).unwrap();
        let scoped = |conn: &Connection, scope: &str| -> i64 {
            conn.query_row("SELECT id FROM categories WHERE scope = ?1 AND kind = 'expense' ORDER BY id LIMIT 1", params![scope], |r| r.get(0)).unwrap()
        };
        let (fuel, hotel) = (scoped(&conn, "vehicle"), scoped(&conn, "trip"));
        let rent = category(&conn, "Inne przychody");
        let salary = category(&conn, "Wynagrodzenie");
        let fee = category(&conn, "Czynsz");
        let repairs = category(&conn, "Remonty");
        let food = category(&conn, "Jedzenie");
        let health = category(&conn, "Zdrowie");
        for month in 1..=4 {
            let date = format!("2026-{month:02}-10");
            save_transaction(&mut conn, None, &lines_expense("income", &date, vec![(500000, salary, None, false), (250000, rent, Some(1), false)])).unwrap();
            save_transaction(&mut conn, None, &lines_expense("expense", &date, vec![(60000, fee, Some(1), false), (12345, food, None, false), (8000, fuel, Some(3), false)])).unwrap();
        }
        save_transaction(&mut conn, None, &lines_expense("expense", "2026-02-20", vec![(700000, repairs, Some(2), true)])).unwrap();
        save_transaction(&mut conn, None, &lines_expense("expense", "2026-03-05", vec![(-2500, health, None, false)])).unwrap();
        let mut trip = lines_expense("expense", "2026-03-12", vec![(45000, hotel, None, false)]);
        trip.lines[0].trip_id = Some(1);
        save_transaction(&mut conn, None, &trip).unwrap();
        let bill = save_transaction(&mut conn, None, &lines_expense("expense", "2026-04-02", vec![(30000, food, None, false)])).unwrap();
        let line: i64 = conn.query_row("SELECT id FROM transaction_lines WHERE transaction_id = ?1", params![bill], |r| r.get(0)).unwrap();
        let refund = crate::refunds::RefundInput {
            transaction_id: bill,
            line_id: line,
            date: "2026-04-03".into(),
            payouts: vec![crate::refunds::RefundPayoutInput { account_id: 1, amount: 30000, received: None }],
        };
        crate::refunds::add_refund_in(&conn, &refund, "2026-12-31").unwrap();

        let filters = [
            LineFilter::default(),
            LineFilter { asset_id: Some(ALL_PROPERTIES), ..Default::default() },
            LineFilter { trip_id: Some(1), ..Default::default() },
            LineFilter { category_ids: vec![food, fee], ..Default::default() },
        ];
        for filter in &filters {
            let cells = query_category_months(&conn, "2026-01", "2026-04", filter).unwrap();
            for month in months_between("2026-01", "2026-04") {
                let sum = |kind: &str| cells.iter().filter(|c| c.kind == kind && c.month == month).map(|c| c.total).sum::<i64>();
                let flow = month_flow(&conn, &month, filter).unwrap();
                assert_eq!((sum("income"), sum("expense")), (flow.income, flow.operating + flow.capital), "{month}");
            }
        }
        let all = query_category_months(&conn, "2026-01", "2026-04", &LineFilter::default()).unwrap();
        assert!(all.iter().any(|c| c.month == "2026-03" && c.total == -2500));
        assert!(!all.iter().any(|c| [fee, repairs, fuel, hotel].contains(&c.category_id)));
    }

    #[test]
    fn module_category_months_match_the_folded_row_and_the_module_figures() {
        let mut conn = property_setup();
        conn.execute_batch(
            "INSERT INTO trips (id, name) VALUES (1, 'Lisbon'), (2, 'Rome');
             INSERT INTO categories (name, kind, expense_class, scope) VALUES ('Zakup auta', 'expense', 'capital', 'vehicle');",
        )
        .unwrap();
        let scoped = |conn: &Connection, scope: &str, offset: i64| -> i64 {
            conn.query_row("SELECT id FROM categories WHERE scope = ?1 AND kind = 'expense' ORDER BY id LIMIT 1 OFFSET ?2", params![scope, offset], |r| r.get(0)).unwrap()
        };
        let (fuel, service, hotel, tickets) = (scoped(&conn, "vehicle", 0), scoped(&conn, "vehicle", 2), scoped(&conn, "trip", 0), scoped(&conn, "trip", 1));
        let car: i64 = conn.query_row("SELECT id FROM categories WHERE name = 'Zakup auta'", [], |r| r.get(0)).unwrap();
        let rent = category(&conn, "Inne przychody");
        let fee = category(&conn, "Czynsz");
        let power = category(&conn, "Prąd");
        let repairs = category(&conn, "Remonty");
        let food = category(&conn, "Jedzenie");
        let trip_line = |amount: i64, category: i64, trip: i64| LineInput { amount, category_id: Some(category), trip_id: Some(trip), ..Default::default() };
        for month in 1..=4 {
            let date = format!("2026-{month:02}-10");
            save_transaction(&mut conn, None, &lines_expense("income", &date, vec![(250000, rent, Some(1), false)])).unwrap();
            save_transaction(&mut conn, None, &lines_expense("expense", &date, vec![(60000, fee, Some(1), false), (11000 * month, power, Some(2), false), (5000, food, None, false)])).unwrap();
            save_transaction(&mut conn, None, &lines_expense("expense", &date, vec![(20000 + month, fuel, Some(3), false)])).unwrap();
        }
        save_transaction(&mut conn, None, &lines_expense("expense", "2026-02-14", vec![(800000, repairs, Some(2), true), (45000, service, Some(3), false)])).unwrap();
        save_transaction(&mut conn, None, &lines_expense("expense", "2026-03-01", vec![(3500000, car, Some(3), false)])).unwrap();
        let mut trip = lines_expense("expense", "2026-03-12", vec![]);
        trip.lines = vec![trip_line(45000, hotel, 1), trip_line(12000, tickets, 2)];
        trip.amount = 57000;
        save_transaction(&mut conn, None, &trip).unwrap();
        let mut later = lines_expense("expense", "2026-04-02", vec![]);
        later.lines = vec![trip_line(9000, tickets, 1)];
        later.amount = 9000;
        save_transaction(&mut conn, None, &later).unwrap();

        let months = months_between("2026-01", "2026-04");
        let all = query_category_months(&conn, "2026-01", "2026-04", &LineFilter::default()).unwrap();
        let group = |scope: &str| -> i64 { conn.query_row("SELECT id FROM categories WHERE scope = ?1", params![scope], |r| r.get(0)).unwrap() };
        let folded = |id: i64, month: &str| all.iter().filter(|c| c.category_id == id && c.month == month).map(|c| c.total).sum::<i64>();
        let modules = [
            (LineFilter { asset_id: Some(ALL_PROPERTIES), ..Default::default() }, group("property_group")),
            (LineFilter { asset_id: Some(ALL_VEHICLES), ..Default::default() }, group("vehicle_group")),
            (LineFilter { trip_id: Some(ANY_TRIP), ..Default::default() }, group("trip_group")),
        ];
        let mut sums = Vec::new();
        for (filter, group_id) in &modules {
            let cells = query_category_months(&conn, "2026-01", "2026-04", filter).unwrap();
            assert!(!cells.iter().any(|c| c.category_id == *group_id));
            let per_month: Vec<(i64, i64)> = months
                .iter()
                .map(|month| {
                    let sum = |kind: &str| cells.iter().filter(|c| c.kind == kind && &c.month == month).map(|c| c.total).sum::<i64>();
                    (sum("expense"), sum("income"))
                })
                .collect();
            for (month, (expenses, _)) in months.iter().zip(&per_month) {
                assert_eq!(*expenses, folded(*group_id, month), "{month}");
            }
            sums.push(per_month);
        }
        for (i, month) in months.iter().enumerate() {
            let figures = serde_json::to_value(crate::assets::query_property_period(&conn, month, month).unwrap()).unwrap();
            let totals = &figures["totals"];
            let get = |key: &str| totals[key].as_i64().unwrap();
            let income: i64 = figures["rows"].as_array().unwrap().iter().map(|row| row["income"].as_i64().unwrap()).sum();
            assert_eq!(sums[0][i], (get("rental_costs") + get("own_use_costs") + get("rental_capex") + get("own_use_capex"), income), "{month}");

            let operating: i64 = crate::vehicles::comparison::query_comparison(&conn, month, month, "2099-12-31").unwrap().iter().map(|row| row.total_costs).sum();
            let capital = month_flow(&conn, month, &LineFilter { asset_id: Some(ALL_VEHICLES), ..Default::default() }).unwrap().capital;
            assert_eq!(sums[1][i].0, operating + capital, "{month}");
        }
        let trips_total: i64 = sums[2].iter().map(|m| m.0).sum();
        let linked = crate::trips::costs::linked_total(&conn, 1).unwrap() + crate::trips::costs::linked_total(&conn, 2).unwrap();
        assert_eq!(trips_total, linked);
        assert_eq!(sums[1][2].0, 20003 + 3500000);
        assert_eq!(sums[0][1].0, 60000 + 22000 + 800000);
    }

    #[test]
    fn each_line_must_use_the_list_of_its_property() {
        let mut conn = property_setup();
        let food = category(&conn, "Jedzenie");
        let power = category(&conn, "Prąd");
        let group = category(&conn, "Nieruchomości");
        let salary = category(&conn, "Wynagrodzenie");
        let mut check = |kind: &str, lines: Vec<(i64, i64, Option<i64>, bool)>| save_transaction(&mut conn, None, &lines_expense(kind, "2026-02-10", lines));
        assert_eq!(check("expense", vec![(1000, food, Some(1), false)]).unwrap_err(), "property_category_required");
        assert_eq!(check("expense", vec![(1000, power, None, false)]).unwrap_err(), "property_required");
        assert_eq!(check("expense", vec![(1000, power, Some(3), false)]).unwrap_err(), "property_required");
        assert_eq!(check("expense", vec![(1000, group, Some(1), false)]).unwrap_err(), "invalid_category");
        assert_eq!(check("expense", vec![(500, power, Some(1), false), (500, food, Some(2), false)]).unwrap_err(), "property_category_required");
        assert!(check("expense", vec![(500, power, Some(1), false), (300, power, Some(2), false), (200, food, None, false)]).is_ok());
        assert_eq!(check("expense", vec![(1000, food, Some(3), false)]).unwrap_err(), "vehicle_category_required");
        assert!(check("income", vec![(1000, salary, Some(1), false)]).is_ok());
    }

    #[test]
    fn the_value_increase_works_with_a_capital_property_category() {
        let mut conn = property_setup();
        let repairs = category(&conn, "Remonty");
        let power = category(&conn, "Prąd");
        let irregular = category(&conn, "Nieregularne");
        let save = |conn: &mut Connection, lines| save_transaction(conn, None, &lines_expense("expense", "2026-02-10", lines));
        assert!(save(&mut conn, vec![(1000, repairs, Some(1), true)]).is_ok());
        assert_eq!(save(&mut conn, vec![(1000, power, Some(1), true)]).unwrap_err(), "value_increase_not_allowed");
        assert!(save(&mut conn, vec![(1000, repairs, Some(2), true)]).is_ok());
        assert_eq!(save(&mut conn, vec![(1000, irregular, Some(1), true)]).unwrap_err(), "property_category_required");
    }

    #[test]
    fn the_budget_shows_one_properties_row_with_one_plan() {
        let mut conn = property_setup();
        let food = category(&conn, "Jedzenie");
        let power = category(&conn, "Prąd");
        let repairs = category(&conn, "Remonty");
        let group = category(&conn, "Nieruchomości");
        save_transaction(&mut conn, None, &lines_expense("expense", "2026-02-10", vec![(1000, power, Some(1), false), (4000, repairs, Some(2), false), (700, food, None, false)])).unwrap();
        save_transaction(&mut conn, None, &lines_expense("expense", "2026-01-10", vec![(2000, power, Some(1), false)])).unwrap();
        let without_module = budget_rows(&conn, "2026-02").unwrap();
        assert!(without_module.iter().any(|r| r.category_id == group));
        assert!(!without_module.iter().any(|r| r.category_id == power || r.category_id == repairs));
        assert_eq!(write_budget(&mut conn, "2026-02", power, Some(100)).unwrap_err(), "invalid_category");
        write_budget(&mut conn, "2026-02", group, Some(9000)).unwrap();
        let rows = budget_rows(&conn, "2026-02").unwrap();
        let properties = rows.iter().find(|r| r.category_id == group).unwrap();
        assert_eq!((properties.scope.as_str(), properties.planned, properties.actual, properties.previous_actual), ("property_group", Some(9000), 5000, 2000));
        assert_eq!(properties.average, 2000);
        assert_eq!(rows.iter().find(|r| r.category_id == food).unwrap().actual, 700);
        let month = summary(&conn, "2026-02").unwrap();
        assert_eq!((month.operating_expenses, month.capital_expenses, month.planned_expenses), (1700, 4000, 9000));
    }

    #[test]
    fn an_empty_properties_row_shows_only_with_the_module_on() {
        let conn = property_setup();
        let group = category(&conn, "Nieruchomości");
        assert!(!budget_rows(&conn, "2026-02").unwrap().iter().any(|r| r.category_id == group));
        conn.execute("INSERT OR REPLACE INTO settings (key, value) VALUES ('module_properties', '1')", []).unwrap();
        assert!(budget_rows(&conn, "2026-02").unwrap().iter().any(|r| r.category_id == group));
    }

    #[test]
    fn categories_merge_only_within_their_list_and_the_group_row_is_locked() {
        let mut conn = property_setup();
        let food = category(&conn, "Jedzenie");
        let power = category(&conn, "Prąd");
        let gas = category(&conn, "Gaz");
        let group = category(&conn, "Nieruchomości");
        assert_eq!(merge(&mut conn, food, power).unwrap_err(), "merge_scope_mismatch");
        assert_eq!(merge(&mut conn, power, food).unwrap_err(), "merge_scope_mismatch");
        assert_eq!(merge(&mut conn, power, group).unwrap_err(), "merge_scope_mismatch");
        assert_eq!(merge(&mut conn, power, power).unwrap_err(), "merge_scope_mismatch");
        save_transaction(&mut conn, None, &lines_expense("expense", "2026-02-10", vec![(1000, gas, Some(1), false)])).unwrap();
        merge(&mut conn, gas, power).unwrap();
        let moved: i64 = conn.query_row("SELECT category_id FROM transaction_lines", [], |r| r.get(0)).unwrap();
        assert_eq!(moved, power);
        assert_eq!(remove_category(&mut conn, group).unwrap_err(), "category_group_locked");
        assert_eq!(archive_category(&conn, group, true).unwrap_err(), "category_group_locked");
        change_category(&conn, group, "Mieszkania", Some("capital".into())).unwrap();
        let (name, class): (String, Option<String>) =
            conn.query_row("SELECT name, expense_class FROM categories WHERE id = ?1", params![group], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        assert_eq!((name.as_str(), class), ("Mieszkania", None));
    }

    #[test]
    fn property_categories_are_created_as_expenses_in_their_own_list() {
        let conn = property_setup();
        let id = insert_category(&conn, "expense", " Ochrona ", Some("operating".into()), "property").unwrap();
        let (scope, sort): (String, i64) = conn.query_row("SELECT scope, sort_order FROM categories WHERE id = ?1", params![id], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        assert_eq!((scope.as_str(), sort), ("property", 10));
        assert_eq!(insert_category(&conn, "income", "Najem", None, "property").unwrap_err(), "invalid_category");
        assert_eq!(insert_category(&conn, "expense", "Grupa", None, "property_group").unwrap_err(), "invalid_category");
        let listed = query_categories(&conn).unwrap();
        assert_eq!(listed.iter().filter(|c| c.scope == "property").count(), 11);
    }

    fn plan(conn: &Connection, month: &str, category_id: i64, planned: i64) {
        conn.execute("INSERT INTO budgets (month, category_id, planned) VALUES (?1, ?2, ?3)", params![month, category_id, planned]).unwrap();
    }

    #[test]
    fn list_transactions_accepts_a_year_or_a_month() {
        let mut conn = setup();
        let food = category(&conn, "Jedzenie");
        add(&mut conn, "expense", "2025-12-31", 1, None, 100, None, Some(food)).unwrap();
        let january = add(&mut conn, "expense", "2026-01-01", 1, None, 200, None, Some(food)).unwrap();
        let june = add(&mut conn, "expense", "2026-06-15", 1, None, 300, None, Some(food)).unwrap();
        let december = add(&mut conn, "expense", "2026-12-31", 1, None, 400, None, Some(food)).unwrap();
        add(&mut conn, "expense", "2027-01-01", 1, None, 500, None, Some(food)).unwrap();
        let ids = |period: &str| read_transactions(&conn, Some(period), None).unwrap().iter().map(|r| r.id).collect::<Vec<_>>();
        assert_eq!(ids("2026"), vec![december, june, january]);
        assert_eq!(ids("2026-06"), vec![june]);
        assert!(ids("2024").is_empty());
    }

    #[test]
    fn list_accounts_measures_the_change_from_the_first_month() {
        let mut conn = setup();
        let food = category(&conn, "Jedzenie");
        conn.execute("UPDATE accounts SET opening_date = '2025-01-01'", []).unwrap();
        add(&mut conn, "expense", "2025-11-10", 1, None, 1000, None, Some(food)).unwrap();
        add(&mut conn, "expense", "2026-02-10", 1, None, 2000, None, Some(food)).unwrap();
        add(&mut conn, "expense", "2026-11-10", 1, None, 3000, None, Some(food)).unwrap();
        add(&mut conn, "transfer", "2026-05-10", 1, Some(3), 7000, None, None).unwrap();
        add(&mut conn, "expense", "2027-01-10", 1, None, 500, None, Some(food)).unwrap();
        conn.execute("UPDATE accounts SET archived_at = '2026-06-01' WHERE id = 3", []).unwrap();

        let year = query_accounts(&conn, "2026-12", Some("2026-01")).unwrap();
        let pko = year.iter().find(|a| a.id == 1).unwrap();
        assert_eq!(pko.balance, 100000 - 1000 - 2000 - 3000 - 7000);
        assert_eq!(pko.balance - pko.month_change, 100000 - 1000);
        let loan = year.iter().find(|a| a.id == 3).unwrap();
        assert!(loan.archived);
        assert_eq!((loan.balance, loan.month_change), (7000, 7000));

        let december = query_accounts(&conn, "2026-12", None).unwrap();
        assert!(december.iter().all(|a| a.month_change == 0));
        let november = query_accounts(&conn, "2026-11", None).unwrap();
        assert_eq!(november.iter().find(|a| a.id == 1).unwrap().month_change, -3000);
    }

    #[test]
    fn year_total_sums_months_and_measures_net_worth_at_year_ends() {
        let mut conn = setup();
        let salary = category(&conn, "Wynagrodzenie");
        let food = category(&conn, "Jedzenie");
        let irregular = category(&conn, "Nieregularne");
        conn.execute("UPDATE accounts SET opening_date = '2025-01-01'", []).unwrap();
        add(&mut conn, "expense", "2025-12-20", 1, None, 5000, None, Some(food)).unwrap();
        add(&mut conn, "income", "2026-02-10", 1, None, 100000, None, Some(salary)).unwrap();
        add(&mut conn, "expense", "2026-02-12", 1, None, 30000, None, Some(food)).unwrap();
        add(&mut conn, "income", "2026-07-10", 1, None, 50000, None, Some(salary)).unwrap();
        add(&mut conn, "expense", "2026-07-12", 1, None, 20000, None, Some(irregular)).unwrap();
        add(&mut conn, "expense", "2027-01-05", 1, None, 9000, None, Some(food)).unwrap();
        plan(&conn, "2026-02", food, 40000);
        plan(&conn, "2026-03", food, 20000);

        let year = year_summary_total(&conn, 2026).unwrap();
        assert_eq!(year.month, "2026");
        assert_eq!((year.income, year.operating_expenses, year.capital_expenses), (150000, 30000, 20000));
        assert_eq!((year.result, year.cash_flow), (120000, 100000));
        assert!((year.savings_rate.unwrap() - 100000.0 / 150000.0).abs() < 1e-9);
        assert_eq!(year.planned_expenses, 60000);
        assert_eq!(year.left_in_budget, 60000 - 50000);
        assert_eq!(year.net_worth, 100000 - 5000 + 150000 - 50000);
        assert_eq!(year.net_worth_change, 150000 - 50000);
        assert_eq!(year.net_worth, summary(&conn, "2026-12").unwrap().net_worth);

        let empty = year_summary_total(&conn, 2024).unwrap();
        assert_eq!((empty.income, empty.savings_rate, empty.planned_expenses), (0, None, 0));
    }

    #[test]
    fn a_range_across_years_sums_its_months_and_measures_net_worth_at_its_ends() {
        let mut conn = setup();
        assert_eq!(first_transaction_month(&conn).unwrap(), None);
        let salary = category(&conn, "Wynagrodzenie");
        let food = category(&conn, "Jedzenie");
        conn.execute("UPDATE accounts SET opening_date = '2025-01-01'", []).unwrap();
        add(&mut conn, "expense", "2025-03-20", 1, None, 4000, None, Some(food)).unwrap();
        add(&mut conn, "expense", "2025-12-20", 1, None, 5000, None, Some(food)).unwrap();
        add(&mut conn, "income", "2026-02-10", 1, None, 100000, None, Some(salary)).unwrap();
        add(&mut conn, "expense", "2026-12-05", 1, None, 7000, None, Some(food)).unwrap();
        plan(&conn, "2025-12", food, 6000);
        plan(&conn, "2026-01", food, 1000);

        let last_twelve = range_summary_total(&conn, "2025-12", "2026-11").unwrap();
        assert_eq!(last_twelve.month, "2026-11");
        assert_eq!((last_twelve.income, last_twelve.operating_expenses), (100000, 5000));
        assert_eq!((last_twelve.planned_expenses, last_twelve.left_in_budget), (7000, 2000));
        assert_eq!(last_twelve.net_worth, summary(&conn, "2026-11").unwrap().net_worth);
        assert_eq!(last_twelve.net_worth_change, 100000 - 5000);

        let year = range_summary_total(&conn, "2026-01", "2026-12").unwrap();
        let by_year = year_summary_total(&conn, 2026).unwrap();
        assert_eq!((year.income, year.operating_expenses, year.net_worth, year.net_worth_change), (by_year.income, by_year.operating_expenses, by_year.net_worth, by_year.net_worth_change));

        let months = query_months(&conn, months_between("2025-11", "2026-02"), &LineFilter::default()).unwrap();
        assert_eq!(months.iter().map(|m| m.month.as_str()).collect::<Vec<_>>(), ["2025-11", "2025-12", "2026-01", "2026-02"]);
        assert_eq!(months.iter().map(|m| (m.income, m.operating_expenses)).collect::<Vec<_>>(), [(0, 0), (0, 5000), (0, 0), (100000, 0)]);
        assert!(months_between("2026-02", "2026-01").is_empty());
        assert_eq!(first_transaction_month(&conn).unwrap().as_deref(), Some("2025-03"));
    }

    #[test]
    fn year_budget_sums_plans_and_takes_the_whole_years_actuals() {
        let mut conn = setup();
        let food = category(&conn, "Jedzenie");
        let health = category(&conn, "Zdrowie");
        let salary = category(&conn, "Wynagrodzenie");
        plan(&conn, "2026-02", food, 40000);
        plan(&conn, "2026-03", food, 20000);
        plan(&conn, "2026-05", health, 5000);
        plan(&conn, "2026-06", salary, 900000);
        add(&mut conn, "expense", "2026-02-12", 1, None, 30000, None, Some(food)).unwrap();
        add(&mut conn, "expense", "2026-07-12", 1, None, 10000, None, Some(food)).unwrap();
        add(&mut conn, "expense", "2025-12-12", 1, None, 7000, None, Some(food)).unwrap();

        let year = year_budget_rows(&conn, 2026).unwrap();
        assert_eq!(year.planned_months, 3);
        let row = |id: i64| year.rows.iter().find(|r| r.category_id == id).unwrap();
        assert_eq!((row(food).planned, row(food).actual), (Some(60000), 40000));
        assert_eq!((row(food).previous_actual, row(food).average), (0, 0));
        assert_eq!((row(health).planned, row(health).actual), (Some(5000), 0));
        assert_eq!(year.rows.iter().filter(|r| r.category_id == food).count(), 1);
        assert!(year.rows.iter().any(|r| r.planned.is_none()));

        let none = year_budget_rows(&conn, 2027).unwrap();
        assert_eq!(none.planned_months, 0);
        assert!(none.rows.iter().all(|r| r.planned.is_none() && r.actual == 0));
    }

    struct FilterData {
        conn: Connection,
        food: i64,
        health: i64,
        salary: i64,
        property_food: i64,
    }

    fn line(amount: i64, category_id: i64, asset_id: Option<i64>) -> LineInput {
        LineInput { id: None, amount, category_id: Some(category_id), asset_id, increases_asset_value: false, ..Default::default() }
    }

    fn record(conn: &mut Connection, kind: &str, date: &str, account_id: i64, lines: Vec<LineInput>) -> i64 {
        let lines: Vec<LineInput> = lines
            .into_iter()
            .map(|l| {
                let property = l.asset_id.filter(|id| *id < CAR_A);
                LineInput { category_id: l.category_id.map(|c| if kind == "expense" { on_property(c, property) } else { c }), ..l }
            })
            .collect();
        let input = TransactionInput {
            kind: kind.into(),
            date: date.into(),
            description: String::new(),
            account_id,
            to_account_id: None,
            amount: lines.iter().map(|l| l.amount).sum(),
            amount_to: None,
            lines,
        };
        save_transaction(conn, None, &input).unwrap()
    }

    fn filter_data() -> FilterData {
        let mut conn = setup();
        setup_assets(&conn);
        conn.execute("INSERT INTO assets (id, kind, role, name, currency) VALUES (3, 'real_estate', 'rental', 'Garage', 'PLN')", []).unwrap();
        conn.execute("INSERT INTO exchange_rates (currency, date, rate) VALUES ('EUR', '2026-04-01', 4.2537)", []).unwrap();
        let food = category(&conn, "Jedzenie");
        let health = category(&conn, "Zdrowie");
        let salary = category(&conn, "Wynagrodzenie");
        let property_food = food + PROPERTY_TWIN;
        let capital = category(&conn, "Nieregularne");
        record(&mut conn, "expense", "2026-01-01", 1, vec![line(100, food, None)]);
        record(&mut conn, "expense", "2026-02-10", 1, vec![line(600, food, None), line(400, health, None), line(300, food, Some(1))]);
        record(&mut conn, "expense", "2026-02-28", 1, vec![line(7000, capital, None)]);
        record(&mut conn, "income", "2026-03-01", 1, vec![line(200000, salary, Some(1)), line(5000, salary, None)]);
        record(&mut conn, "expense", "2026-04-15", 2, vec![line(101, food, None), line(101, food, None), line(101, food, None)]);
        record(&mut conn, "expense", "2026-04-16", 2, vec![line(101, food, Some(3)), line(103, health, None), line(107, food, None)]);
        record(&mut conn, "income", "2026-05-05", 2, vec![line(333, salary, None), line(337, salary, Some(3))]);
        record(&mut conn, "expense", "2026-12-31", 1, vec![line(900, health, None)]);
        record(&mut conn, "expense", "2025-12-31", 1, vec![line(11111, food, None)]);
        add(&mut conn, "transfer", "2026-02-11", 1, Some(3), 500, None, None).unwrap();
        add(&mut conn, "transfer", "2026-02-12", 1, Some(2), 400, Some(100), None).unwrap();
        conn.execute("INSERT INTO transactions (id, kind, date, description, account_id, amount, rate_to_base) VALUES (900, 'income', '2026-06-01', 'Sale', 1, 60000000, 1.0)", []).unwrap();
        conn.execute("UPDATE assets SET archived_at = '2026-06-01', disposal = 'sold', sale_transaction_id = 900 WHERE id = 3", []).unwrap();
        FilterData { conn, food, health, salary, property_food }
    }

    fn year_totals(conn: &Connection, filter: &LineFilter) -> (i64, i64) {
        let months = query_year_months(conn, 2026, filter).unwrap();
        (months.iter().map(|m| m.income).sum(), months.iter().map(|m| m.operating_expenses + m.capital_expenses).sum())
    }

    fn category_totals(conn: &Connection, filter: &LineFilter) -> (i64, i64) {
        let rows = query_category_months(conn, "2026-01", "2026-12", filter).unwrap();
        let total = |kind: &str| rows.iter().filter(|r| r.kind == kind).map(|r| r.total).sum();
        (total("income"), total("expense"))
    }

    fn line_matches(filter: &LineFilter, line: &LineRow) -> bool {
        let property = match filter.asset_id {
            None => true,
            Some(ANY_PROPERTY) => line.asset_id.is_some_and(|id| id < CAR_A),
            Some(ALL_VEHICLES) => line.asset_id.is_some_and(|id| id >= CAR_A),
            chosen => line.asset_id == chosen,
        };
        property && (filter.category_ids.is_empty() || line.category_id.is_some_and(|id| filter.category_ids.contains(&id)))
    }

    fn visible_rows(conn: &Connection, filter: &LineFilter) -> Vec<TransactionRow> {
        read_transactions(conn, Some("2026"), filter.asset_id)
            .unwrap()
            .into_iter()
            .filter(|tx| filter.category_ids.is_empty() || tx.lines.iter().any(|l| line_matches(filter, l)))
            .filter(|tx| {
                filter.account_ids.is_empty()
                    || filter.account_ids.contains(&tx.account_id)
                    || tx.to_account_id.is_some_and(|id| filter.account_ids.contains(&id))
            })
            .filter(|tx| filter.from.as_ref().is_none_or(|from| tx.date >= *from) && filter.to.as_ref().is_none_or(|to| tx.date <= *to))
            .collect()
    }

    fn visible_totals(conn: &Connection, filter: &LineFilter) -> (i64, i64) {
        let rows = visible_rows(conn, filter);
        let total = |kind: &str| {
            rows.iter()
                .filter(|tx| tx.kind == kind && tx.sale_asset_id.is_none())
                .flat_map(|tx| tx.lines.iter().filter(|l| line_matches(filter, l)))
                .map(|l| l.net_base_amount)
                .sum()
        };
        (total("income"), total("expense"))
    }

    fn shown_base_totals(conn: &Connection, filter: &LineFilter) -> (i64, i64) {
        let by_lines = filter.asset_id.is_some() || !filter.category_ids.is_empty();
        let rows = visible_rows(conn, filter);
        let shown_base = |tx: &TransactionRow| {
            let matched: Vec<&LineRow> = tx.lines.iter().filter(|l| line_matches(filter, l)).collect();
            if by_lines && matched.len() < tx.lines.len() { matched.iter().map(|l| l.net_base_amount).sum() } else { tx.net_base_amount }
        };
        let total = |kind: &str| rows.iter().filter(|tx| tx.kind == kind && tx.sale_asset_id.is_none()).map(&shown_base).sum();
        (total("income"), total("expense"))
    }

    #[test]
    fn category_filter_counts_only_matching_split_parts_and_joins_categories_with_or() {
        let FilterData { conn, food, health, salary, .. } = filter_data();
        let by = |ids: &[i64]| LineFilter { category_ids: ids.to_vec(), ..LineFilter::default() };
        let february = |ids: &[i64]| {
            let flow = month_flow(&conn, "2026-02", &by(ids)).unwrap();
            (flow.income, flow.operating, flow.capital)
        };
        assert_eq!(february(&[food]), (0, 600, 0));
        assert_eq!(february(&[health]), (0, 400, 0));
        assert_eq!(february(&[food, health]), (0, 1000, 0));
        assert_eq!(february(&[salary]), (0, 0, 0));
        let march = month_flow(&conn, "2026-03", &by(&[food, salary])).unwrap();
        assert_eq!((march.income, march.operating), (205000, 0));
        assert_eq!(february(&[999_999]), (0, 0, 0));
    }

    #[test]
    fn filter_groups_are_joined_with_and() {
        let FilterData { conn, food, health, property_food, salary, .. } = filter_data();
        let combined = LineFilter {
            asset_id: Some(1),
            trip_id: None,
            category_ids: vec![property_food, health, salary],
            account_ids: vec![1],
            from: Some("2026-02-10".into()),
            to: Some("2026-03-01".into()),
        };
        assert_eq!(year_totals(&conn, &combined), (200000, 300));
        assert_eq!(year_totals(&conn, &LineFilter { account_ids: vec![2], ..combined.clone() }), (0, 0));
        assert_eq!(year_totals(&conn, &LineFilter { category_ids: vec![food], ..combined.clone() }), (0, 0));
        assert_eq!(year_totals(&conn, &LineFilter { to: Some("2026-02-28".into()), ..combined.clone() }), (0, 300));
        assert_eq!(year_totals(&conn, &LineFilter { asset_id: Some(3), ..combined.clone() }), (0, 0));
        assert_eq!(year_totals(&conn, &LineFilter { asset_id: None, ..combined }), (205000, 700));
    }

    #[test]
    fn account_filter_uses_the_account_of_income_and_expenses_and_ignores_transfer_targets() {
        let FilterData { conn, .. } = filter_data();
        let on = |ids: &[i64]| LineFilter { account_ids: ids.to_vec(), ..LineFilter::default() };
        assert_eq!(year_totals(&conn, &on(&[3])), (0, 0));
        assert!(query_category_months(&conn, "2026-01", "2026-12", &on(&[3])).unwrap().is_empty());
        assert_eq!(visible_rows(&conn, &on(&[3])).len(), 1);
        let (first, second) = (year_totals(&conn, &on(&[1])), year_totals(&conn, &on(&[2])));
        assert_eq!(first, (205000, 100 + 1300 + 7000 + 900));
        assert_eq!(year_totals(&conn, &on(&[1, 2, 3])), (first.0 + second.0, first.1 + second.1));
        assert_eq!(year_totals(&conn, &on(&[1, 2])), year_totals(&conn, &LineFilter::default()));
    }

    #[test]
    fn date_range_includes_both_days_and_cuts_partial_months() {
        let FilterData { conn, .. } = filter_data();
        let expenses = |from: &str, to: &str| year_totals(&conn, &LineFilter { from: Some(from.into()), to: Some(to.into()), ..LineFilter::default() }).1;
        assert_eq!(expenses("2026-02-10", "2026-02-10"), 1300);
        assert_eq!(expenses("2026-02-11", "2026-02-27"), 0);
        assert_eq!(expenses("2026-02-11", "2026-02-28"), 7000);
        assert_eq!(expenses("2026-02-10", "2026-02-28"), 8300);
        assert_eq!(expenses("2026-01-01", "2026-01-01"), 100);
        assert_eq!(expenses("2026-01-02", "2026-02-09"), 0);
        assert_eq!(expenses("2026-12-31", "2026-12-31"), 900);
        assert_eq!(expenses("2026-12-01", "2026-12-30"), 0);
        assert_eq!(expenses("2026-01-01", "2026-12-31"), year_totals(&conn, &LineFilter::default()).1);
        let from_only = LineFilter { from: Some("2026-12-31".into()), ..LineFilter::default() };
        assert_eq!(year_totals(&conn, &from_only), (0, 900));
    }

    #[test]
    fn property_categories_fold_only_without_property_and_category_filters() {
        let FilterData { conn, food, property_food, .. } = filter_data();
        let group = category(&conn, "Nieruchomości");
        let ids = |filter: &LineFilter| {
            let rows = query_category_months(&conn, "2026-02", "2026-02", filter).unwrap();
            let mut ids: Vec<i64> = rows.iter().map(|r| r.category_id).filter(|id| [food, property_food, group].contains(id)).collect();
            ids.sort();
            ids
        };
        let mut folded = vec![food, group];
        folded.sort();
        assert_eq!(ids(&LineFilter::default()), folded);
        assert_eq!(ids(&LineFilter { account_ids: vec![1], ..LineFilter::default() }), folded);
        assert_eq!(ids(&LineFilter { from: Some("2026-02-01".into()), to: Some("2026-02-20".into()), ..LineFilter::default() }), folded);
        assert_eq!(ids(&LineFilter { category_ids: vec![property_food], ..LineFilter::default() }), vec![property_food]);
        assert_eq!(ids(&LineFilter { category_ids: vec![property_food], account_ids: vec![1], ..LineFilter::default() }), vec![property_food]);
        assert_eq!(ids(&by_property(1)), vec![property_food]);
        assert_eq!(ids(&by_property(ANY_PROPERTY)), vec![property_food]);
        assert!(ids(&LineFilter { category_ids: vec![group], ..LineFilter::default() }).is_empty());
    }

    #[test]
    fn unfiltered_year_equals_the_month_summaries_and_only_it_has_net_worth() {
        let FilterData { conn, food, .. } = filter_data();
        let empty: LineFilter = serde_json::from_str("{}").unwrap();
        let whole = query_year_months(&conn, 2026, &empty).unwrap();
        assert_eq!(whole.len(), 12);
        for month in &whole {
            let expected = summary(&conn, &month.month).unwrap();
            assert_eq!((month.income, month.operating_expenses, month.capital_expenses), (expected.income, expected.operating_expenses, expected.capital_expenses));
            assert_eq!((month.net_worth, month.net_worth_change), (Some(expected.net_worth), Some(expected.net_worth_change)));
        }
        let year = year_summary_total(&conn, 2026).unwrap();
        assert_eq!(year_totals(&conn, &empty), (year.income, year.operating_expenses + year.capital_expenses));
        let filters = [
            by_property(1),
            LineFilter { category_ids: vec![food], ..LineFilter::default() },
            LineFilter { account_ids: vec![1], ..LineFilter::default() },
            LineFilter { from: Some("2026-01-02".into()), ..LineFilter::default() },
            LineFilter { to: Some("2026-12-30".into()), ..LineFilter::default() },
        ];
        for filter in &filters {
            assert!(query_year_months(&conn, 2026, filter).unwrap().iter().all(|m| m.net_worth.is_none() && m.net_worth_change.is_none()));
        }
    }

    fn assert_dashboard_agrees_with_transactions(data: &FilterData) {
        let FilterData { conn, food, health, salary, property_food } = data;
        let (food, health, salary, property_food) = (*food, *health, *salary, *property_food);
        let ranges = [(None, None), (Some("2026-02-10"), Some("2026-04-15")), (Some("2026-04-16"), None), (None, Some("2026-04-15"))];
        let mut compared = 0;
        for asset_id in [None, Some(ANY_PROPERTY), Some(1), Some(3), Some(ALL_VEHICLES), Some(CAR_A), Some(CAR_B)] {
            for category_ids in [vec![], vec![food], vec![property_food, salary], vec![food, health, property_food, salary]] {
                for account_ids in [vec![], vec![1], vec![2], vec![3], vec![2, 3]] {
                    for (from, to) in ranges {
                        let filter = LineFilter {
                            asset_id,
                            trip_id: None,
                            category_ids: category_ids.clone(),
                            account_ids: account_ids.clone(),
                            from: from.map(str::to_string),
                            to: to.map(str::to_string),
                        };
                        let dashboard = year_totals(conn, &filter);
                        let label = format!("{asset_id:?} {category_ids:?} {account_ids:?} {from:?} {to:?}");
                        assert_eq!(dashboard, visible_totals(conn, &filter), "{label}");
                        assert_eq!(dashboard, category_totals(conn, &filter), "{label}");
                        compared += 1;
                    }
                }
            }
        }
        assert_eq!(compared, 560);
    }

    struct VehicleData {
        data: FilterData,
        fuel: i64,
        service: i64,
        ids: [i64; 4],
    }

    fn vehicle_category(conn: &Connection, name: &str) -> i64 {
        conn.query_row("SELECT id FROM categories WHERE scope = 'vehicle' AND name = ?1", params![name], |r| r.get(0)).unwrap()
    }

    fn vehicle_data() -> VehicleData {
        let mut data = filter_data();
        let conn = &mut data.conn;
        conn.execute_batch(
            "INSERT INTO assets (id, kind, role, name, currency) VALUES (4, 'vehicle', 'vehicle', 'Car A', 'PLN'), (5, 'vehicle', 'vehicle', 'Car B', 'PLN');",
        )
        .unwrap();
        let (fuel, service) = (vehicle_category(conn, "Paliwo"), vehicle_category(conn, "Serwis"));
        let (food, salary, health) = (data.food, data.salary, data.health);
        let ids = [
            record(conn, "expense", "2026-02-10", 1, vec![line(5000, fuel, Some(CAR_A)), line(2000, food, None), line(300, service, Some(CAR_B)), line(800, food, Some(1))]),
            record(conn, "income", "2026-03-05", 1, vec![line(1000, salary, Some(CAR_A))]),
            record(conn, "expense", "2026-04-15", 2, vec![line(101, fuel, Some(CAR_B)), line(103, health, None)]),
            record(conn, "expense", "2026-04-20", 1, vec![line(4000, service, Some(CAR_A))]),
        ];
        VehicleData { data, fuel, service, ids }
    }

    #[test]
    fn the_vehicle_filter_keeps_transactions_with_a_line_on_the_vehicles_and_all_their_lines() {
        let VehicleData { data, ids: [split, income, euro, service_only], .. } = vehicle_data();
        let listed = |asset_id: i64| {
            let mut found: Vec<i64> = read_transactions(&data.conn, Some("2026"), Some(asset_id)).unwrap().iter().map(|r| r.id).collect();
            found.sort();
            found
        };
        assert_eq!(listed(ALL_VEHICLES), vec![split, income, euro, service_only]);
        assert_eq!(listed(CAR_A), vec![split, income, service_only]);
        assert_eq!(listed(CAR_B), vec![split, euro]);
        assert!(listed(ANY_PROPERTY).contains(&split));
        assert!(![income, euro, service_only].iter().any(|id| listed(ANY_PROPERTY).contains(id)));
        let transfers: Vec<i64> = read_transactions(&data.conn, Some("2026"), None).unwrap().iter().filter(|r| r.kind == "transfer").map(|r| r.id).collect();
        assert_eq!(transfers.len(), 2);
        assert!(!transfers.iter().any(|id| listed(ALL_VEHICLES).contains(id) || listed(CAR_A).contains(id)));
        let rows = read_transactions(&data.conn, Some("2026-02"), Some(CAR_B)).unwrap();
        let shown = rows.iter().find(|r| r.id == split).unwrap();
        assert_eq!(shown.lines.iter().map(|l| l.base_amount).collect::<Vec<_>>(), vec![5000, 2000, 300, 800]);
        let search = |asset_id: i64| {
            let mut found: Vec<i64> = find_transactions(&data.conn, "PKO", 50, Some(asset_id)).unwrap().iter().map(|r| r.id).collect();
            found.sort();
            found
        };
        assert_eq!(search(ALL_VEHICLES), vec![split, income, service_only]);
        assert_eq!(search(CAR_B), vec![split]);
    }

    #[test]
    fn search_finds_vehicle_names_only_with_the_vehicles_module_on() {
        let VehicleData { data, ids: [split, _, euro, _], .. } = vehicle_data();
        let conn = &data.conn;
        let set = |key: &str, value: &str| {
            conn.execute("INSERT OR REPLACE INTO settings (key, value) VALUES (?1, ?2)", params![key, value]).unwrap();
        };
        let found = |query: &str, asset_id: Option<i64>| {
            let mut ids: Vec<i64> = find_transactions(conn, query, 50, asset_id).unwrap().iter().map(|r| r.id).collect();
            ids.sort();
            ids
        };
        set("module_vehicles", "0");
        set("module_properties", "1");
        assert!(found("car b", None).is_empty());
        assert_eq!(found("garage", None), found("garage", Some(ANY_PROPERTY)));
        set("module_vehicles", "1");
        assert_eq!(found("car b", None), vec![split, euro]);
        assert_eq!(found("car b", Some(CAR_A)), vec![split]);
        set("module_properties", "0");
        assert_eq!(found("car b", Some(ALL_VEHICLES)), vec![split, euro]);
        assert!(found("garage", None).is_empty());
    }

    #[test]
    fn refunds_follow_the_vehicle_filter() {
        let VehicleData { mut data, .. } = vehicle_data();
        let on_car = add_filter_refund(&mut data.conn, "2026-05-01", ("2026-04-20", 1), 0, 500, (1, None));
        let on_flat = add_filter_refund(&mut data.conn, "2026-05-02", ("2026-02-10", 1), 2, 100, (1, None));
        let refunds = |asset_id: Option<i64>| -> Vec<i64> { refunds::find_refunds(&data.conn, Some("2026-05"), None, asset_id, None).unwrap().iter().map(|r| r.id).collect() };
        assert_eq!(refunds(Some(ALL_VEHICLES)), vec![on_car]);
        assert_eq!(refunds(Some(CAR_A)), vec![on_car]);
        assert!(refunds(Some(CAR_B)).is_empty());
        assert_eq!(refunds(Some(ANY_PROPERTY)), vec![on_flat]);
        assert_eq!(refunds(None), vec![on_flat, on_car]);
    }

    #[test]
    fn day_totals_and_the_dashboard_follow_the_vehicle_filter_line_by_line() {
        let VehicleData { data, .. } = vehicle_data();
        let conn = &data.conn;
        let by = |asset_id: i64| LineFilter { asset_id: Some(asset_id), ..LineFilter::default() };
        assert_eq!(year_totals(conn, &by(CAR_A)), (1000, 9000));
        assert_eq!(year_totals(conn, &by(CAR_B)), (0, 300 + 430));
        assert_eq!(year_totals(conn, &by(ALL_VEHICLES)), (1000, 9000 + 300 + 430));
        let plain = filter_data();
        assert_eq!(year_totals(conn, &by(ANY_PROPERTY)).0, year_totals(&plain.conn, &by(ANY_PROPERTY)).0);
        assert_eq!(year_totals(conn, &by(ANY_PROPERTY)).1, year_totals(&plain.conn, &by(ANY_PROPERTY)).1 + 800);
        for asset_id in [CAR_A, CAR_B, ALL_VEHICLES] {
            assert_eq!(shown_base_totals(conn, &by(asset_id)), visible_totals(conn, &by(asset_id)), "{asset_id}");
            assert_eq!(visible_totals(conn, &by(asset_id)), year_totals(conn, &by(asset_id)), "{asset_id}");
        }
        assert_dashboard_agrees_with_transactions(&data);
    }

    #[test]
    fn the_dashboard_lists_vehicle_categories_one_by_one_only_with_a_vehicle_filter() {
        let VehicleData { data, fuel, service, .. } = vehicle_data();
        let conn = &data.conn;
        let group = conn.query_row("SELECT id FROM categories WHERE scope = 'vehicle_group'", [], |r| r.get::<_, i64>(0)).unwrap();
        let totals = |filter: LineFilter| {
            let mut found: Vec<(i64, i64)> = Vec::new();
            for row in query_category_months(conn, "2026-01", "2026-12", &filter).unwrap() {
                match found.iter_mut().find(|(id, _)| *id == row.category_id) {
                    Some(item) => item.1 += row.total,
                    None => found.push((row.category_id, row.total)),
                }
            }
            found.retain(|(id, _)| [group, fuel, service].contains(id));
            found.sort();
            found
        };
        assert_eq!(totals(LineFilter::default()), vec![(group, 9730)]);
        let mut one_by_one = vec![(fuel, 5430), (service, 4300)];
        one_by_one.sort();
        assert_eq!(totals(LineFilter { asset_id: Some(ALL_VEHICLES), ..LineFilter::default() }), one_by_one);
        let mut car_a = vec![(fuel, 5000), (service, 4000)];
        car_a.sort();
        assert_eq!(totals(LineFilter { asset_id: Some(CAR_A), ..LineFilter::default() }), car_a);
        assert_eq!(totals(LineFilter { asset_id: Some(ANY_PROPERTY), ..LineFilter::default() }), vec![]);
        assert_eq!(totals(LineFilter { category_ids: vec![fuel], ..LineFilter::default() }), vec![(fuel, 5430)]);
    }

    #[test]
    fn rounding_whole_foreign_splits_once_would_differ_from_the_dashboard() {
        let FilterData { conn, food, .. } = filter_data();
        let euro = LineFilter { account_ids: vec![2], ..LineFilter::default() };
        let food_day = LineFilter { category_ids: vec![food], to: Some("2026-04-15".into()), account_ids: vec![2], ..LineFilter::default() };
        assert_eq!(year_totals(&conn, &euro), (2849, 2613));
        assert_eq!(visible_totals(&conn, &euro), (2849, 2613));
        assert_eq!(shown_base_totals(&conn, &euro), (2850, 2612));
        assert_eq!(year_totals(&conn, &food_day), (0, 3 * 430));
        assert_eq!(visible_totals(&conn, &food_day), (0, 3 * 430));
        assert_eq!(shown_base_totals(&conn, &food_day), (0, 1289));
    }

    fn add_filter_refund(conn: &mut Connection, date: &str, purchase: (&str, i64), line: usize, amount: i64, payout: (i64, Option<i64>)) -> i64 {
        let (purchase_date, account_id) = purchase;
        let line_id: i64 = conn
            .query_row(
                "SELECT l.id FROM transaction_lines l JOIN transactions t ON t.id = l.transaction_id
                 WHERE t.date = ?1 AND t.account_id = ?2 AND t.kind = 'expense' ORDER BY l.id LIMIT 1 OFFSET ?3",
                params![purchase_date, account_id, line as i64],
                |r| r.get(0),
            )
            .unwrap();
        let transaction_id = conn.query_row("SELECT transaction_id FROM transaction_lines WHERE id = ?1", params![line_id], |r| r.get(0)).unwrap();
        let input = refunds::RefundInput {
            transaction_id,
            line_id,
            date: date.into(),
            payouts: vec![refunds::RefundPayoutInput { account_id: payout.0, amount, received: payout.1 }],
        };
        refunds::add_refund(conn, &input, "2027-12-31").unwrap()
    }

    #[test]
    fn filtered_dashboard_totals_agree_with_the_visible_totals_of_transactions() {
        let mut data = filter_data();
        let all = LineFilter::default();
        assert_eq!(year_totals(&data.conn, &all), (205000 + 2849, 100 + 1300 + 7000 + 900 + 2613));
        assert_dashboard_agrees_with_transactions(&data);

        let conn = &mut data.conn;
        let added = [
            add_filter_refund(conn, "2026-01-01", ("2026-01-01", 1), 0, 100, (1, None)),
            add_filter_refund(conn, "2026-05-20", ("2026-02-10", 1), 1, 400, (2, Some(90))),
            add_filter_refund(conn, "2027-01-10", ("2026-02-10", 1), 2, 100, (3, None)),
            add_filter_refund(conn, "2026-04-15", ("2026-04-15", 2), 0, 33, (2, None)),
            add_filter_refund(conn, "2026-04-20", ("2026-04-15", 2), 1, 101, (1, Some(440))),
            add_filter_refund(conn, "2026-06-10", ("2026-04-16", 2), 0, 41, (3, Some(170))),
            add_filter_refund(conn, "2027-02-01", ("2026-12-31", 1), 0, 900, (1, None)),
            add_filter_refund(conn, "2026-03-03", ("2025-12-31", 1), 0, 1000, (1, None)),
        ];
        let net = |filter: &LineFilter| year_totals(&data.conn, filter);
        assert_eq!(net(&all), (205000 + 2849, 800 + 7000 + (289 + 430) + (255 + 438 + 455)));
        assert_eq!(net(&by_property(1)), (200000, 200));
        assert_eq!(net(&by_property(3)), (1433, 255));
        assert_eq!(net(&LineFilter { category_ids: vec![data.health], ..all.clone() }), (0, 438));
        assert_eq!(net(&LineFilter { account_ids: vec![3], ..all.clone() }), (0, 0));
        assert_eq!(net(&LineFilter { account_ids: vec![2], ..all.clone() }), (2849, 719 + 1148));
        assert_eq!(net(&LineFilter { from: Some("2026-03-02".into()), to: Some("2026-04-15".into()), ..all.clone() }), (0, 719));
        assert_eq!(net(&LineFilter { from: Some("2026-05-06".into()), to: Some("2026-12-30".into()), ..all.clone() }), (0, 0));
        assert_dashboard_agrees_with_transactions(&data);

        let (purchase, property_line): (i64, i64) = data
            .conn
            .query_row("SELECT t.id, MIN(l.id) FROM transactions t JOIN transaction_lines l ON l.transaction_id = t.id WHERE t.date = '2026-04-16'", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .unwrap();
        let parts = [(property_line, 60), (property_line + 1, 50), (property_line + 2, 107)];
        let older = refunds::tests::insert_older_refund(&data.conn, purchase, "2027-03-01", &parts, &[(1, 117, 500), (2, 100, 100)]);
        assert_eq!(year_totals(&data.conn, &all), (205000 + 2849, 800 + 7000 + (289 + 430) + 225));
        assert_eq!(year_totals(&data.conn, &by_property(3)), (1433, 0));
        assert_dashboard_agrees_with_transactions(&data);

        for id in added.into_iter().chain([older]) {
            refunds::remove_refund(&mut data.conn, id).unwrap();
        }
        assert_eq!(year_totals(&data.conn, &all), (205000 + 2849, 100 + 1300 + 7000 + 900 + 2613));
    }

    #[test]
    fn the_example_of_the_refunds_decision_holds() {
        let mut conn = setup();
        let food = category(&conn, "Jedzenie");
        record(&mut conn, "expense", "2026-03-10", 1, vec![line(10000, food, None)]);
        add_filter_refund(&mut conn, "2026-05-05", ("2026-03-10", 1), 0, 4000, (2, Some(900)));
        let month = |from: &str, to: &str| LineFilter { from: Some(from.into()), to: Some(to.into()), ..LineFilter::default() };
        let account = |id: i64| LineFilter { account_ids: vec![id], ..LineFilter::default() };
        for (filter, rows, expenses) in [(month("2026-03-01", "2026-03-31"), 1, 6000), (month("2026-05-01", "2026-05-31"), 0, 0), (account(1), 1, 6000), (account(2), 0, 0)] {
            assert_eq!(visible_rows(&conn, &filter).len(), rows);
            assert_eq!((year_totals(&conn, &filter), visible_totals(&conn, &filter), category_totals(&conn, &filter)), ((0, expenses), (0, expenses), (0, expenses)));
        }
        assert_eq!(refunds::find_refunds(&conn, Some("2026-05"), None, None, None).unwrap().len(), 1);
        assert!(refunds::find_refunds(&conn, Some("2026-03"), None, None, None).unwrap().is_empty());
    }
}
