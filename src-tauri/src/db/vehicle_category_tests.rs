use super::upgrade_tests::{foreign_keys_on, version};
use super::*;
use crate::commands::TransactionInput;
use std::time::{SystemTime, UNIX_EPOCH};

const CAR: i64 = 1;
const FLAT: i64 = 2;

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let dir = std::env::temp_dir().join(format!("bbb-vehicle-categories-{name}-{nanos}"));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn version_fourteen(path: &Path, locale: &str) -> Connection {
    let conn = connect(path).unwrap();
    run_migrations(&conn, &MIGRATIONS[..14]).unwrap();
    seed_defaults(&conn).unwrap();
    conn.execute("UPDATE settings SET value = ?1 WHERE key = 'locale'", params![locale]).unwrap();
    seed_categories_before_vehicles(&conn, locale).unwrap();
    conn.execute_batch(
        "INSERT INTO accounts (id, name, type, currency, opening_balance, opening_date) VALUES (1, 'Main', 'current', 'PLN', 100000, '2026-01-01');
         INSERT INTO assets (id, kind, role, name, currency) VALUES (1, 'vehicle', 'vehicle', 'Car A', 'PLN'), (2, 'real_estate', 'rental', 'Flat', 'PLN');",
    )
    .unwrap();
    conn
}

fn category(conn: &Connection, scope: &str, name: &str) -> i64 {
    conn.query_row("SELECT id FROM categories WHERE scope = ?1 AND name = ?2", params![scope, name], |r| r.get(0)).unwrap()
}

fn general(conn: &Connection, kind: &str, class: Option<&str>, name: &str) -> i64 {
    conn.execute("INSERT INTO categories (kind, expense_class, name) VALUES (?1, ?2, ?3)", params![kind, class, name]).unwrap();
    conn.last_insert_rowid()
}

fn post(conn: &Connection, kind: &str, date: &str, lines: &[(i64, Option<i64>, Option<i64>)]) -> Vec<i64> {
    let total: i64 = lines.iter().map(|l| l.0).sum();
    conn.execute("INSERT INTO transactions (kind, date, description, account_id, amount, rate_to_base) VALUES (?1, ?2, '', 1, ?3, 1.0)", params![kind, date, total])
        .unwrap();
    let id = conn.last_insert_rowid();
    lines
        .iter()
        .map(|(amount, category, asset)| {
            conn.execute("INSERT INTO transaction_lines (transaction_id, amount, category_id, asset_id) VALUES (?1, ?2, ?3, ?4)", params![id, amount, category, asset])
                .unwrap();
            conn.last_insert_rowid()
        })
        .collect()
}

fn line_category(conn: &Connection, line_id: i64) -> Option<i64> {
    conn.query_row("SELECT category_id FROM transaction_lines WHERE id = ?1", params![line_id], |r| r.get(0)).unwrap()
}

fn vehicle_rows(conn: &Connection) -> Vec<(String, String, Option<String>, bool)> {
    conn.prepare("SELECT scope, name, expense_class, fuel = 1 FROM categories WHERE scope IN ('vehicle', 'vehicle_group') ORDER BY scope DESC, sort_order, id")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap()
}

fn monthly_totals(conn: &Connection) -> Vec<(String, String, String, i64)> {
    conn.prepare("SELECT month, category_kind, expense_class, SUM(base_amount) FROM line_values GROUP BY 1, 2, 3 ORDER BY 1, 2, 3")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap()
}

fn count(conn: &Connection, sql: &str) -> i64 {
    conn.query_row(sql, [], |r| r.get(0)).unwrap()
}

fn expected_defaults(group: &str, names: [&str; 6]) -> Vec<(String, String, Option<String>, bool)> {
    let mut rows = vec![("vehicle_group".to_string(), group.to_string(), None, false)];
    rows.extend(names.iter().enumerate().map(|(i, name)| ("vehicle".to_string(), name.to_string(), Some("operating".to_string()), i == 0)));
    rows
}

#[test]
fn an_existing_profile_gets_the_vehicle_group_and_six_defaults_in_its_language() {
    for (locale, group, names) in [
        ("pl", "Pojazdy", ["Paliwo", "Ubezpieczenie", "Serwis", "Opony", "Parkingi", "Autostrady"]),
        ("en", "Vehicles", ["Fuel", "Insurance", "Service", "Tyres", "Parking", "Motorways"]),
    ] {
        let dir = temp_dir(locale);
        let path = dir.join("budget.db");
        let before_ids: Vec<i64> = {
            let conn = version_fourteen(&path, locale);
            conn.prepare("SELECT id FROM categories ORDER BY id").unwrap().query_map([], |r| r.get(0)).unwrap().collect::<rusqlite::Result<_>>().unwrap()
        };
        let conn = open_profile(&path, None).unwrap();
        assert_eq!(version(&conn), schema_version());
        assert_eq!(vehicle_rows(&conn), expected_defaults(group, names));
        let kept: Vec<i64> = conn
            .prepare("SELECT id FROM categories WHERE scope NOT IN ('vehicle', 'vehicle_group', 'trip', 'trip_group') ORDER BY id")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        assert_eq!(kept, before_ids);
        drop(conn);
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn a_fuel_flag_on_a_general_category_moves_to_the_seeded_fuel_category() {
    let dir = temp_dir("flag");
    let path = dir.join("budget.db");
    let old_fuel = {
        let conn = version_fourteen(&path, "pl");
        let id = general(&conn, "expense", Some("operating"), "Paliwo");
        conn.execute("UPDATE categories SET fuel = 1 WHERE id = ?1", params![id]).unwrap();
        id
    };
    let conn = open_profile(&path, None).unwrap();
    let flagged: Vec<i64> = conn.prepare("SELECT id FROM categories WHERE fuel = 1").unwrap().query_map([], |r| r.get(0)).unwrap().collect::<rusqlite::Result<_>>().unwrap();
    assert_eq!(flagged, [category(&conn, "vehicle", "Paliwo")]);
    let old: (String, String, i64) = conn.query_row("SELECT scope, name, fuel FROM categories WHERE id = ?1", params![old_fuel], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).unwrap();
    assert_eq!(old, ("general".to_string(), "Paliwo".to_string(), 0));
    drop(conn);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn dev_build_vehicle_data_moves_to_vehicle_categories_with_unchanged_totals_and_references() {
    let dir = temp_dir("move");
    let path = dir.join("budget.db");
    let backups = dir.join("backups");
    let (fuel, wash, purchase, food, salary, rent, lines, rule, import_rule, before) = {
        let conn = version_fourteen(&path, "pl");
        let fuel = general(&conn, "expense", Some("operating"), " PALIWO ");
        conn.execute("UPDATE categories SET fuel = 1 WHERE id = ?1", params![fuel]).unwrap();
        let wash = general(&conn, "expense", Some("operating"), "Myjnia");
        let purchase = general(&conn, "expense", Some("capital"), "Zakup auta");
        let food: i64 = conn.query_row("SELECT id FROM categories WHERE name = 'Jedzenie'", [], |r| r.get(0)).unwrap();
        let salary: i64 = conn.query_row("SELECT id FROM categories WHERE name = 'Wynagrodzenie'", [], |r| r.get(0)).unwrap();
        let rent: i64 = conn.query_row("SELECT id FROM categories WHERE scope = 'property' AND name = 'Czynsz'", [], |r| r.get(0)).unwrap();
        let mut lines = post(&conn, "expense", "2026-03-05", &[(25000, Some(fuel), Some(CAR)), (4000, Some(wash), Some(CAR)), (3000, Some(wash), None), (6000, Some(food), None)]);
        lines.extend(post(&conn, "expense", "2026-04-01", &[(4000000, Some(purchase), Some(CAR)), (90000, Some(rent), Some(FLAT))]));
        lines.extend(post(&conn, "income", "2026-04-02", &[(20000, Some(salary), Some(CAR))]));
        let template = format!(
            r#"{{"kind":"expense","date":"2026-03-10","description":"Car wash","account_id":1,"to_account_id":null,"amount":7000,"amount_to":null,
                "lines":[{{"amount":4000,"category_id":{wash},"asset_id":{CAR},"increases_asset_value":false}},{{"amount":3000,"category_id":{food},"asset_id":null,"increases_asset_value":false}}]}}"#
        );
        conn.execute("INSERT INTO recurring_rules (template, frequency, day, start_date) VALUES (?1, 'monthly', 10, '2026-03-10')", params![template]).unwrap();
        let rule = conn.last_insert_rowid();
        conn.execute("INSERT INTO import_rules (pattern, category_id, asset_id) VALUES ('STATION', ?1, ?2)", params![fuel, CAR]).unwrap();
        let import_rule = conn.last_insert_rowid();
        conn.execute("INSERT INTO import_rules (pattern, category_id, asset_id) VALUES ('SHOP', ?1, NULL)", params![food]).unwrap();
        conn.execute("INSERT INTO budgets (month, category_id, planned) VALUES ('2026-03', ?1, 50000), ('2026-03', ?2, 9000)", params![food, wash]).unwrap();
        conn.execute("INSERT INTO bill_schedules (asset_id, category_id, frequency, due_day, active_from) VALUES (?1, ?2, 'monthly', 10, '2026-01-01')", params![FLAT, rent]).unwrap();
        (fuel, wash, purchase, food, salary, rent, lines, rule, import_rule, monthly_totals(&conn))
    };

    let conn = open_profile(&path, Some(&backups)).unwrap();
    assert_eq!(version(&conn), schema_version());
    assert!(foreign_keys_on(&conn));
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM pragma_foreign_key_check"), 0);
    assert_eq!(monthly_totals(&conn), before);

    let vehicle_fuel = category(&conn, "vehicle", "Paliwo");
    let vehicle_wash = category(&conn, "vehicle", "Myjnia");
    let vehicle_purchase = category(&conn, "vehicle", "Zakup auta");
    let class: Option<String> = conn.query_row("SELECT expense_class FROM categories WHERE id = ?1", params![vehicle_purchase], |r| r.get(0)).unwrap();
    assert_eq!(class.as_deref(), Some("capital"));
    assert_eq!(count(&conn, &format!("SELECT COUNT(*) FROM categories WHERE id = {purchase} AND scope = 'general'")), 1);
    let placed: Vec<Option<i64>> = lines.iter().map(|line| line_category(&conn, *line)).collect();
    assert_eq!(placed, [Some(vehicle_fuel), Some(vehicle_wash), Some(wash), Some(food), Some(vehicle_purchase), Some(rent), Some(salary)]);
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM categories WHERE scope = 'vehicle'"), 8);
    assert_eq!(count(&conn, &format!("SELECT fuel FROM categories WHERE id = {fuel}")), 0);
    assert_eq!(count(&conn, &format!("SELECT fuel FROM categories WHERE id = {vehicle_fuel}")), 1);

    let stored: String = conn.query_row("SELECT template FROM recurring_rules WHERE id = ?1", params![rule], |r| r.get(0)).unwrap();
    let template: TransactionInput = serde_json::from_str(&stored).unwrap();
    assert_eq!(template.lines.iter().map(|l| l.category_id).collect::<Vec<_>>(), [Some(vehicle_wash), Some(food)]);
    assert_eq!(count(&conn, &format!("SELECT category_id FROM import_rules WHERE id = {import_rule}")), vehicle_fuel);
    assert_eq!(count(&conn, "SELECT category_id FROM import_rules WHERE pattern = 'SHOP'"), food);
    assert_eq!(count(&conn, "SELECT category_id FROM budgets WHERE planned = 50000"), food);
    assert_eq!(count(&conn, "SELECT category_id FROM budgets WHERE planned = 9000"), wash);
    assert_eq!(count(&conn, "SELECT category_id FROM bill_schedules"), rent);

    let names: Vec<String> = std::fs::read_dir(&backups).unwrap().map(|f| f.unwrap().file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(names.len(), 1, "{names:?}");
    assert!(names[0].ends_with("-before-0015.db"), "{names:?}");
    drop(conn);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_vehicle_line_that_cannot_be_placed_stops_the_whole_migration() {
    let dir = temp_dir("abort");
    let path = dir.join("budget.db");
    let backups = dir.join("backups");
    let (line, categories) = {
        let conn = version_fourteen(&path, "pl");
        let food: i64 = conn.query_row("SELECT id FROM categories WHERE name = 'Jedzenie'", [], |r| r.get(0)).unwrap();
        post(&conn, "expense", "2026-03-05", &[(5000, Some(food), Some(CAR))]);
        let line = post(&conn, "expense", "2026-03-06", &[(4000, None, Some(CAR))])[0];
        (line, count(&conn, "SELECT COUNT(*) FROM categories"))
    };
    let error = open_profile(&path, Some(&backups)).unwrap_err();
    let parts: Vec<&str> = error.split('|').collect();
    assert_eq!(parts[0], "migration_failed");
    assert!(parts[1].ends_with("-before-0015.db"), "{error}");
    assert_eq!(parts[2], format!("transaction_line {line}"));

    let conn = Connection::open(&path).unwrap();
    assert_eq!(version(&conn), 14);
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM categories"), categories);
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM categories WHERE scope LIKE 'vehicle%'"), 0);
    let scope_check: String = conn.query_row("SELECT sql FROM sqlite_master WHERE name = 'categories'", [], |r| r.get(0)).unwrap();
    assert!(!scope_check.contains("vehicle_group"));
    assert!(foreign_keys_on(&conn));
    drop(conn);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_fresh_profile_gets_each_vehicle_seed_once() {
    let conn = open(Path::new(":memory:")).unwrap();
    seed_categories(&conn, "pl").unwrap();
    let once = vehicle_rows(&conn);
    assert_eq!(once, expected_defaults("Pojazdy", ["Paliwo", "Ubezpieczenie", "Serwis", "Opony", "Parkingi", "Autostrady"]));
    migrate(&conn).unwrap();
    crate::vehicles::categories::migrate_existing(&conn).unwrap();
    seed_categories(&conn, "pl").unwrap();
    assert_eq!(vehicle_rows(&conn), once);
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM categories WHERE scope = 'vehicle_group'"), 1);
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM categories WHERE fuel = 1"), 1);
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM categories WHERE scope = 'property_group'"), 1);
}

#[test]
fn the_new_scope_check_and_reminder_column_refuse_bad_values() {
    let conn = open(Path::new(":memory:")).unwrap();
    seed_categories(&conn, "pl").unwrap();
    let bad_scope = conn.execute("INSERT INTO categories (kind, name, scope) VALUES ('expense', 'Boat', 'boat')", []).unwrap_err();
    assert_eq!(bad_scope.sqlite_extended_error_code(), Some(rusqlite::ffi::SQLITE_CONSTRAINT_CHECK));
    conn.execute("INSERT INTO assets (id, kind, role, name, currency) VALUES (1, 'vehicle', 'vehicle', 'Car A', 'PLN')", []).unwrap();
    conn.execute("INSERT INTO vehicle_reminders (asset_id, kind, title, due_date, acknowledged_status) VALUES (1, 'other', 'Seen', '2027-01-01', 'overdue')", []).unwrap();
    let bad_status =
        conn.execute("INSERT INTO vehicle_reminders (asset_id, kind, title, due_date, acknowledged_status) VALUES (1, 'other', 'Bad', '2027-01-01', 'scheduled')", []).unwrap_err();
    assert_eq!(bad_status.sqlite_extended_error_code(), Some(rusqlite::ffi::SQLITE_CONSTRAINT_CHECK));
}
