use super::upgrade_tests::version;
use super::*;

fn version_sixteen(locale: &str) -> Connection {
    let conn = connect(Path::new(":memory:")).unwrap();
    run_migrations(&conn, &MIGRATIONS[..16]).unwrap();
    seed_defaults(&conn).unwrap();
    conn.execute("UPDATE settings SET value = ?1 WHERE key = 'locale'", params![locale]).unwrap();
    seed_categories_before_vehicles(&conn, locale).unwrap();
    crate::vehicles::categories::seed(&conn, locale).unwrap();
    conn
}

fn setting(conn: &Connection, key: &str) -> Option<String> {
    conn.query_row("SELECT value FROM settings WHERE key = ?1", params![key], |r| r.get(0)).optional().unwrap()
}

fn type_names(conn: &Connection) -> Vec<String> {
    conn.prepare("SELECT name FROM investment_types ORDER BY sort_order, id").unwrap().query_map([], |r| r.get(0)).unwrap().collect::<rusqlite::Result<_>>().unwrap()
}

fn plan(conn: &Connection, planned: i64) {
    conn.execute("INSERT INTO budgets (month, category_id, planned) SELECT '2026-03', id, ?1 FROM categories WHERE kind = 'expense' LIMIT 1", params![planned]).unwrap();
}

#[test]
fn a_new_database_gets_the_default_investment_types_and_the_budget_module_off() {
    let conn = open(Path::new(":memory:")).unwrap();
    assert_eq!(version(&conn), schema_version());
    assert_eq!(type_names(&conn), ["Obligacje", "Akcje", "ETF", "Fundusze", "Inne"]);
    assert_eq!(setting(&conn, "module_budget").as_deref(), Some("0"));
    seed_categories(&conn, "en").unwrap();
    assert_eq!(type_names(&conn), ["Bonds", "Shares", "ETF", "Funds", "Other"]);
}

#[test]
fn a_profile_with_a_budget_plan_gets_the_budget_module_on() {
    let conn = version_sixteen("pl");
    plan(&conn, 50000);
    assert_eq!(setting(&conn, "module_budget").as_deref(), Some("0"));
    migrate(&conn).unwrap();
    assert_eq!(version(&conn), schema_version());
    assert_eq!(setting(&conn, "module_budget").as_deref(), Some("1"));
}

#[test]
fn a_profile_without_a_budget_plan_keeps_the_budget_module_off() {
    let conn = version_sixteen("en");
    plan(&conn, 0);
    migrate(&conn).unwrap();
    assert_eq!(setting(&conn, "module_budget").as_deref(), Some("0"));
    assert_eq!(type_names(&conn), ["Bonds", "Shares", "ETF", "Funds", "Other"]);

    let bare = connect(Path::new(":memory:")).unwrap();
    run_migrations(&bare, &MIGRATIONS[..16]).unwrap();
    migrate(&bare).unwrap();
    assert_eq!(setting(&bare, "module_budget"), None);
    seed_defaults(&bare).unwrap();
    assert_eq!(setting(&bare, "module_budget").as_deref(), Some("0"));
}

#[test]
fn an_account_can_be_paired_with_one_asset_only() {
    let conn = version_sixteen("pl");
    migrate(&conn).unwrap();
    conn.execute_batch(
        "INSERT INTO accounts (id, name, type, currency, opening_balance, opening_date) VALUES (1, 'Bonds account', 'investment', 'PLN', 0, '2026-01-01');
         INSERT INTO assets (id, kind, role, name, currency, investment_type_id, account_id) VALUES (1, 'securities', 'own_use', 'Bonds', 'PLN', 1, 1);
         INSERT INTO assets (id, kind, role, name, currency) VALUES (2, 'real_estate', 'rental', 'Flat', 'PLN'), (3, 'real_estate', 'rental', 'Studio', 'PLN');",
    )
    .unwrap();
    let clash = conn.execute("INSERT INTO assets (kind, role, name, currency, account_id) VALUES ('securities', 'own_use', 'Shares', 'PLN', 1)", []).unwrap_err();
    assert_eq!(clash.sqlite_error_code(), Some(rusqlite::ErrorCode::ConstraintViolation));
    let unpaired: i64 = conn.query_row("SELECT COUNT(*) FROM assets WHERE account_id IS NULL AND purchase_transaction_id IS NULL", [], |r| r.get(0)).unwrap();
    assert_eq!(unpaired, 2);
}
