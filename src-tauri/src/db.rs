use crate::maintenance;
use rusqlite::{Connection, MAIN_DB, OpenFlags, OptionalExtension, ffi, params};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const MIGRATIONS: &[&str] = &[
    include_str!("../migrations/0001_initial.sql"),
    include_str!("../migrations/0002_recurring_occurrences.sql"),
    include_str!("../migrations/0003_profile_photo.sql"),
    include_str!("../migrations/0004_bill_skips.sql"),
    include_str!("../migrations/0005_asset_disposal.sql"),
    include_str!("../migrations/0006_bill_payment_overrides.sql"),
    include_str!("../migrations/0007_property_types.sql"),
    include_str!("../migrations/0008_property_categories.sql"),
    include_str!("../migrations/0009_bill_acknowledgements.sql"),
    include_str!("../migrations/0010_refunds.sql"),
    include_str!("../migrations/0011_imports.sql"),
    include_str!("../migrations/0012_revolut_bank.sql"),
    include_str!("../migrations/0013_signed_amounts.sql"),
    include_str!("../migrations/0014_vehicles.sql"),
    include_str!("../migrations/0015_vehicle_categories.sql"),
    include_str!("../migrations/0016_vehicle_readings.sql"),
    include_str!("../migrations/0017_net_worth.sql"),
    include_str!("../migrations/0018_dividends_category.sql"),
    include_str!("../migrations/0019_valuation_same_day_moves.sql"),
    include_str!("../migrations/0020_trips.sql"),
    include_str!("../migrations/0021_refund_excess.sql"),
    include_str!("../migrations/0022_indexes.sql"),
    include_str!("../migrations/0023_ubs.sql"),
];

const REBUILD_MIGRATION_VERSIONS: [usize; 6] = [11, 12, 13, 15, 20, 23];

const DEFAULT_SETTINGS: &[(&str, &str)] = &[
    ("locale", "pl"),
    ("theme", "system"),
    ("module_properties", "0"),
    ("module_vehicles", "0"),
    ("module_budget", "0"),
    ("module_investments", "0"),
    ("module_trips", "0"),
    ("module_goals", "0"),
    ("nbp_enabled", "0"),
];

const CURRENCIES: &[(&str, &str, bool)] = &[
    ("PLN", "złoty", true),
    ("EUR", "euro", false),
    ("USD", "US dollar", false),
    ("GBP", "pound sterling", false),
    ("CHF", "Swiss franc", false),
    ("AUD", "Australian dollar", false),
    ("BRL", "Brazilian real", false),
    ("CAD", "Canadian dollar", false),
    ("CLP", "Chilean peso", false),
    ("CNY", "Chinese yuan", false),
    ("CZK", "Czech koruna", false),
    ("DKK", "Danish krone", false),
    ("HKD", "Hong Kong dollar", false),
    ("HUF", "Hungarian forint", false),
    ("IDR", "Indonesian rupiah", false),
    ("ILS", "Israeli new shekel", false),
    ("INR", "Indian rupee", false),
    ("ISK", "Icelandic krona", false),
    ("JPY", "Japanese yen", false),
    ("KRW", "South Korean won", false),
    ("MXN", "Mexican peso", false),
    ("MYR", "Malaysian ringgit", false),
    ("NOK", "Norwegian krone", false),
    ("NZD", "New Zealand dollar", false),
    ("PHP", "Philippine peso", false),
    ("RON", "Romanian leu", false),
    ("SEK", "Swedish krona", false),
    ("SGD", "Singapore dollar", false),
    ("THB", "Thai baht", false),
    ("TRY", "Turkish lira", false),
    ("UAH", "Ukrainian hryvnia", false),
    ("XDR", "SDR (IMF)", false),
    ("ZAR", "South African rand", false),
];

pub fn is_nbp_currency(code: &str) -> bool {
    CURRENCIES.iter().any(|(known, _, _)| *known == code)
}

const EXPENSE_CATEGORIES_PL: &[&str] = &[
    "Mieszkanie", "Rachunki", "Jedzenie", "Transport", "Zdrowie", "Rozrywka", "Ubrania", "Prezenty", "Nieregularne", "Inne",
];
const INCOME_CATEGORIES_PL: &[&str] = &["Wynagrodzenie", "Odsetki", "Dywidendy", "Zwroty", "Inne przychody"];
const EXPENSE_CATEGORIES_EN: &[&str] = &[
    "Housing", "Bills", "Food", "Transport", "Health", "Entertainment", "Clothes", "Gifts", "Irregular", "Other",
];
const INCOME_CATEGORIES_EN: &[&str] = &["Salary", "Interest", "Dividends", "Refunds", "Other income"];

pub fn schema_version() -> i64 {
    MIGRATIONS.len() as i64
}

pub fn data_dir_override() -> Option<PathBuf> {
    std::env::var_os("BBB_DATA_DIR").filter(|dir| !dir.is_empty()).map(PathBuf::from)
}

pub fn open(path: &Path) -> rusqlite::Result<Connection> {
    let conn = connect(path)?;
    migrate(&conn)?;
    seed_defaults(&conn)?;
    Ok(conn)
}

fn connect(path: &Path) -> rusqlite::Result<Connection> {
    let conn = Connection::open(path)?;
    set_modes(&conn)?;
    Ok(conn)
}

fn set_modes(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch("PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL;")
}

pub fn open_upgraded(path: &Path) -> Result<Connection, String> {
    let open = || -> rusqlite::Result<(Connection, bool)> {
        let conn = Connection::open_with_flags(path, OpenFlags::default() - OpenFlags::SQLITE_OPEN_CREATE)?;
        let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        let usable = version == schema_version() && !conn.is_readonly(MAIN_DB)?;
        if usable {
            set_modes(&conn)?;
        }
        Ok((conn, usable))
    };
    match open() {
        Ok((conn, true)) => Ok(conn),
        Ok((_, false)) => Err("wrong database version or read-only file".into()),
        Err(error) => Err(error.to_string()),
    }
}

pub fn open_profile(path: &Path, backups: Option<&Path>) -> Result<Connection, String> {
    open_and_upgrade(path, backups, true)
}

pub fn upgrade_restored_copy(path: &Path, backups: &Path) -> Result<Connection, String> {
    open_and_upgrade(path, Some(backups), false)
}

fn open_and_upgrade(path: &Path, backups: Option<&Path>, remove_old: bool) -> Result<Connection, String> {
    let conn = connect(path).map_err(|e| e.to_string())?;
    let backup = match backups {
        Some(dir) => backup_before_migration(&conn, dir)?,
        None => None,
    };
    if let (true, Some(dir), Some(_)) = (remove_old, backups, &backup) {
        maintenance::remove_old_backups(dir, maintenance::backups_to_keep(&conn));
    }
    if let Err(error) = migrate(&conn) {
        let detail = crate::property_categories::unplaced_detail(&error).unwrap_or_else(|| error.to_string());
        let shown = backup.map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
        return Err(format!("migration_failed|{shown}|{detail}"));
    }
    seed_defaults(&conn).map_err(|e| e.to_string())?;
    Ok(conn)
}

fn backup_before_migration(conn: &Connection, dir: &Path) -> Result<Option<PathBuf>, String> {
    let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).map_err(|e| e.to_string())?;
    if version < 1 || version >= schema_version() {
        return Ok(None);
    }
    let accounts: i64 = conn.query_row("SELECT COUNT(*) FROM accounts", [], |r| r.get(0)).map_err(|e| e.to_string())?;
    if accounts == 0 {
        return Ok(None);
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("migration_backup_failed|{e}"))?;
    let suffix = format!("-before-{:04}", version + 1);
    maintenance::create_backup(conn, dir, &suffix).map(Some).map_err(|e| format!("migration_backup_failed|{e}"))
}

pub fn migrate(conn: &Connection) -> rusqlite::Result<()> {
    run_migrations(conn, MIGRATIONS)
}

fn run_migrations(conn: &Connection, migrations: &[&str]) -> rusqlite::Result<()> {
    let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    for (index, sql) in migrations.iter().enumerate().skip(version as usize) {
        let number = index + 1;
        if REBUILD_MIGRATION_VERSIONS.contains(&number) {
            without_foreign_keys(conn, || in_transaction(conn, number, || run_checking_foreign_keys(conn, sql)))?;
        } else {
            in_transaction(conn, number, || conn.execute_batch(sql))?;
        }
    }
    Ok(())
}

fn in_transaction(conn: &Connection, number: usize, apply: impl FnOnce() -> rusqlite::Result<()>) -> rusqlite::Result<()> {
    conn.execute_batch("BEGIN;")?;
    let applied = apply().and_then(|_| {
        if number == crate::property_categories::MIGRATION_VERSION {
            crate::property_categories::migrate_existing(conn)?;
        }
        if number == crate::vehicles::categories::MIGRATION_VERSION {
            crate::vehicles::categories::migrate_existing(conn)?;
        }
        if number == crate::trips::MIGRATION_VERSION {
            crate::trips::migrate_existing(conn)?;
        }
        conn.execute_batch(&format!("PRAGMA user_version = {number}; COMMIT;"))
    });
    if let Err(error) = applied {
        let _ = conn.execute_batch("ROLLBACK;");
        return Err(error);
    }
    Ok(())
}

fn without_foreign_keys(conn: &Connection, run: impl FnOnce() -> rusqlite::Result<()>) -> rusqlite::Result<()> {
    let enabled = foreign_keys_enabled(conn)?;
    let result = set_foreign_keys(conn, false).and_then(|_| run());
    let restored = set_foreign_keys(conn, enabled);
    result.and(restored)
}

fn foreign_keys_enabled(conn: &Connection) -> rusqlite::Result<bool> {
    conn.query_row("PRAGMA foreign_keys", [], |r| r.get(0))
}

fn set_foreign_keys(conn: &Connection, enabled: bool) -> rusqlite::Result<()> {
    conn.execute_batch(&format!("PRAGMA foreign_keys = {};", i32::from(enabled)))?;
    if foreign_keys_enabled(conn)? == enabled {
        return Ok(());
    }
    Err(migration_error(ffi::SQLITE_ERROR, format!("foreign_keys could not be set to {}", i32::from(enabled))))
}

fn migration_error(code: i32, message: String) -> rusqlite::Error {
    rusqlite::Error::SqliteFailure(ffi::Error::new(code), Some(message))
}

type Violation = (String, Option<i64>, String, i64);

fn foreign_key_violations(conn: &Connection) -> rusqlite::Result<Vec<Violation>> {
    let mut stmt = conn.prepare("PRAGMA foreign_key_check")?;
    let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?;
    rows.collect()
}

fn run_checking_foreign_keys(conn: &Connection, sql: &str) -> rusqlite::Result<()> {
    let mut known: HashMap<Violation, usize> = HashMap::new();
    for violation in foreign_key_violations(conn)? {
        *known.entry(violation).or_default() += 1;
    }
    conn.execute_batch(sql)?;
    for violation in foreign_key_violations(conn)? {
        match known.get_mut(&violation) {
            Some(count) if *count > 0 => *count -= 1,
            _ => {
                let (table, _, parent, _) = violation;
                return Err(migration_error(ffi::SQLITE_CONSTRAINT_FOREIGNKEY, format!("foreign_key_check: {table} -> {parent}")));
            }
        }
    }
    Ok(())
}

pub(crate) fn seed_defaults(conn: &Connection) -> rusqlite::Result<()> {
    for (key, value) in DEFAULT_SETTINGS {
        conn.execute("INSERT OR IGNORE INTO settings (key, value) VALUES (?1, ?2)", params![key, value])?;
    }
    for (code, name, is_base) in CURRENCIES {
        conn.execute(
            "INSERT OR IGNORE INTO currencies (code, name, is_base) VALUES (?1, ?2, ?3)",
            params![code, name, is_base],
        )?;
    }
    Ok(())
}

pub fn seed_categories(conn: &Connection, locale: &str) -> rusqlite::Result<()> {
    if seed_categories_before_vehicles(conn, locale)? {
        crate::vehicles::categories::seed(conn, locale)?;
        crate::trips::seed(conn, locale)?;
        localize_investment_types(conn, locale)?;
    }
    Ok(())
}

const INVESTMENT_TYPES_PL: [&str; 5] = ["Obligacje", "Akcje", "ETF", "Fundusze", "Inne"];
const INVESTMENT_TYPES_EN: [&str; 5] = ["Bonds", "Shares", "ETF", "Funds", "Other"];

pub(crate) fn localize_investment_types(conn: &Connection, locale: &str) -> rusqlite::Result<()> {
    let used: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM assets WHERE investment_type_id IS NOT NULL)", [], |r| r.get(0))?;
    if used {
        return Ok(());
    }
    conn.execute("DELETE FROM investment_types", [])?;
    let names = if locale == "en" { INVESTMENT_TYPES_EN } else { INVESTMENT_TYPES_PL };
    for (index, name) in names.iter().enumerate() {
        conn.execute("INSERT INTO investment_types (id, name, sort_order) VALUES (?1, ?2, ?1)", params![index as i64 + 1, name])?;
    }
    Ok(())
}

pub(crate) fn seed_categories_before_vehicles(conn: &Connection, locale: &str) -> rusqlite::Result<bool> {
    let count: i64 = conn.query_row("SELECT COUNT(*) FROM categories", [], |r| r.get(0))?;
    if count > 0 {
        return Ok(false);
    }
    crate::property_types::localize_defaults(conn, locale)?;
    let (expenses, incomes) = if locale == "en" {
        (EXPENSE_CATEGORIES_EN, INCOME_CATEGORIES_EN)
    } else {
        (EXPENSE_CATEGORIES_PL, INCOME_CATEGORIES_PL)
    };
    for (order, name) in expenses.iter().enumerate() {
        conn.execute(
            "INSERT INTO categories (kind, expense_class, name, sort_order) VALUES ('expense', 'operating', ?1, ?2)",
            params![name, order as i64],
        )?;
    }
    for (order, name) in incomes.iter().enumerate() {
        conn.execute(
            "INSERT INTO categories (kind, name, sort_order) VALUES ('income', ?1, ?2)",
            params![name, order as i64],
        )?;
    }
    crate::property_categories::seed(conn, locale)?;
    Ok(true)
}

pub fn base_currency(conn: &Connection) -> rusqlite::Result<String> {
    conn.query_row("SELECT code FROM currencies WHERE is_base = 1", [], |r| r.get(0))
}

pub fn rate_to_base(conn: &Connection, currency: &str, date: &str) -> rusqlite::Result<Option<f64>> {
    if currency == base_currency(conn)? {
        return Ok(Some(1.0));
    }
    let before: Option<f64> = conn
        .query_row(
            "SELECT rate FROM exchange_rates WHERE currency = ?1 AND date <= ?2 ORDER BY date DESC LIMIT 1",
            params![currency, date],
            |r| r.get(0),
        )
        .optional()?;
    if before.is_some() {
        return Ok(before);
    }
    conn.query_row(
        "SELECT rate FROM exchange_rates WHERE currency = ?1 ORDER BY date ASC LIMIT 1",
        params![currency],
        |r| r.get(0),
    )
    .optional()
}

pub fn value_rate(conn: &Connection, currency: &str, date: &str) -> rusqlite::Result<Option<f64>> {
    rate_of_time(conn, currency, date, None)
}

pub fn rate_of_time(conn: &Connection, currency: &str, date: &str, except: Option<i64>) -> rusqlite::Result<Option<f64>> {
    if currency == base_currency(conn)? {
        return Ok(Some(1.0));
    }
    let stored: Option<f64> = conn
        .query_row(
            "SELECT rate FROM exchange_rates WHERE currency = ?1 AND date <= ?2 ORDER BY date DESC LIMIT 1",
            params![currency, date],
            |r| r.get(0),
        )
        .optional()?;
    if stored.is_some() {
        return Ok(stored);
    }
    if let Some(rate) = transaction_rate(conn, currency, Some(date), except)? {
        return Ok(Some(rate));
    }
    let earliest: Option<f64> = conn
        .query_row("SELECT rate FROM exchange_rates WHERE currency = ?1 ORDER BY date ASC LIMIT 1", params![currency], |r| r.get(0))
        .optional()?;
    if earliest.is_some() {
        return Ok(earliest);
    }
    transaction_rate(conn, currency, None, except)
}

fn transaction_rate(conn: &Connection, currency: &str, until: Option<&str>, except: Option<i64>) -> rusqlite::Result<Option<f64>> {
    let order = if until.is_some() { "DESC" } else { "ASC" };
    let own: Option<(String, i64, f64)> = conn
        .query_row(
            &format!(
                "SELECT t.date, t.id, t.rate_to_base FROM accounts a
                 JOIN transactions t ON t.id = (
                     SELECT x.id FROM transactions x WHERE x.account_id = a.id AND x.date <= ?2 AND x.id <> ?3
                     ORDER BY x.date {order}, x.id {order} LIMIT 1)
                 WHERE a.currency = ?1
                 ORDER BY t.date {order}, t.id {order} LIMIT 1"
            ),
            params![currency, until.unwrap_or("9999-12-31"), except.unwrap_or(0)],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    let received: Option<(String, i64, f64)> = conn
        .query_row(
            &format!(
                "SELECT t.date, t.id, t.rate_to_base * t.amount / t.amount_to FROM accounts a
                 JOIN transactions t ON t.id = (
                     SELECT x.id FROM transactions x JOIN accounts f ON f.id = x.account_id
                     WHERE x.to_account_id = a.id AND x.kind = 'transfer' AND f.currency <> ?1 AND x.amount_to > 0 AND x.date <= ?2 AND x.id <> ?3
                     ORDER BY x.date {order}, x.id {order} LIMIT 1)
                 WHERE a.currency = ?1
                 ORDER BY t.date {order}, t.id {order} LIMIT 1"
            ),
            params![currency, until.unwrap_or("9999-12-31"), except.unwrap_or(0)],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    let chosen = match (own, received) {
        (Some(a), Some(b)) => {
            let a_first = (a.0.as_str(), a.1) > (b.0.as_str(), b.1);
            if a_first == until.is_some() { Some(a) } else { Some(b) }
        }
        (a, b) => a.or(b),
    };
    Ok(chosen.map(|(_, _, rate)| rate))
}

#[cfg(test)]
pub(crate) mod upgrade_tests;
#[cfg(test)]
mod vehicle_category_tests;
#[cfg(test)]
mod vehicle_reading_tests;
#[cfg(test)]
mod net_worth_migration_tests;
#[cfg(test)]
mod dividends_migration_tests;
#[cfg(test)]
mod trip_migration_tests;
#[cfg(test)]
mod version_21_upgrade_tests;
