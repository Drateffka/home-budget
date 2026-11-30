use rusqlite::{Connection, OptionalExtension, params};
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
];

const DEFAULT_SETTINGS: &[(&str, &str)] = &[
    ("locale", "pl"),
    ("theme", "system"),
    ("module_properties", "0"),
    ("module_vehicles", "0"),
    ("module_loans", "0"),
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
const INCOME_CATEGORIES_PL: &[&str] = &["Wynagrodzenie", "Odsetki", "Zwroty", "Inne przychody"];
const EXPENSE_CATEGORIES_EN: &[&str] = &[
    "Housing", "Bills", "Food", "Transport", "Health", "Entertainment", "Clothes", "Gifts", "Irregular", "Other",
];
const INCOME_CATEGORIES_EN: &[&str] = &["Salary", "Interest", "Refunds", "Other income"];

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
    conn.execute_batch("PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL;")?;
    Ok(conn)
}

pub fn open_profile(path: &Path, backups: Option<&Path>) -> Result<Connection, String> {
    let conn = connect(path).map_err(|e| e.to_string())?;
    let backup = match backups {
        Some(dir) => backup_before_migration(&conn, dir)?,
        None => None,
    };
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
    let transactions: i64 = conn.query_row("SELECT COUNT(*) FROM transactions", [], |r| r.get(0)).map_err(|e| e.to_string())?;
    if transactions == 0 {
        return Ok(None);
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("migration_backup_failed|{e}"))?;
    let suffix = format!("-before-{:04}", version + 1);
    crate::maintenance::write_backup(conn, dir, &suffix).map(Some).map_err(|e| format!("migration_backup_failed|{e}"))
}

pub fn migrate(conn: &Connection) -> rusqlite::Result<()> {
    let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    for (index, sql) in MIGRATIONS.iter().enumerate().skip(version as usize) {
        let number = index + 1;
        conn.execute_batch("BEGIN;")?;
        let applied = conn.execute_batch(sql).and_then(|_| {
            if number == crate::property_categories::MIGRATION_VERSION {
                crate::property_categories::migrate_existing(conn)?;
            }
            conn.execute_batch(&format!("PRAGMA user_version = {number}; COMMIT;"))
        });
        if let Err(error) = applied {
            let _ = conn.execute_batch("ROLLBACK;");
            return Err(error);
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
    let count: i64 = conn.query_row("SELECT COUNT(*) FROM categories", [], |r| r.get(0))?;
    if count > 0 {
        return Ok(());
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
    Ok(())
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
