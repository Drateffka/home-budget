use super::upgrade_tests::version;
use super::*;
use std::time::{SystemTime, UNIX_EPOCH};

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let dir = std::env::temp_dir().join(format!("bbb-trip-migration-{name}-{nanos}"));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn version_nineteen(path: &Path, locale: &str) -> Connection {
    let conn = connect(path).unwrap();
    run_migrations(&conn, &MIGRATIONS[..19]).unwrap();
    seed_defaults(&conn).unwrap();
    conn.execute("UPDATE settings SET value = ?1 WHERE key = 'locale'", params![locale]).unwrap();
    conn.execute("DELETE FROM settings WHERE key = 'module_trips'", []).unwrap();
    seed_categories_before_vehicles(&conn, locale).unwrap();
    crate::vehicles::categories::seed(&conn, locale).unwrap();
    conn.execute_batch(
        "INSERT INTO accounts (id, name, type, currency, opening_balance, opening_date) VALUES (1, 'Main', 'current', 'PLN', 100000, '2026-01-01');
         INSERT INTO transactions (id, kind, date, description, account_id, amount, rate_to_base) VALUES (1, 'expense', '2026-03-02', 'Shop', 1, 2500, 1.0);",
    )
    .unwrap();
    let food: i64 = conn.query_row("SELECT id FROM categories WHERE scope = 'general' AND kind = 'expense' ORDER BY id LIMIT 1", [], |r| r.get(0)).unwrap();
    conn.execute("INSERT INTO transaction_lines (id, transaction_id, amount, category_id) VALUES (1, 1, 2500, ?1)", params![food]).unwrap();
    conn
}

fn ids(conn: &Connection, sql: &str) -> Vec<i64> {
    conn.prepare(sql).unwrap().query_map([], |r| r.get(0)).unwrap().collect::<rusqlite::Result<_>>().unwrap()
}

fn trip_rows(conn: &Connection) -> Vec<(String, String, Option<String>)> {
    conn.prepare("SELECT scope, name, expense_class FROM categories WHERE scope IN ('trip', 'trip_group') ORDER BY scope DESC, sort_order, id")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap()
}

fn expected(group: &str, names: [&str; 6]) -> Vec<(String, String, Option<String>)> {
    let mut rows = vec![("trip_group".to_string(), group.to_string(), None)];
    rows.extend(names.iter().map(|name| ("trip".to_string(), name.to_string(), Some("operating".to_string()))));
    rows
}

#[test]
fn a_version_nineteen_profile_keeps_its_data_and_gets_trip_categories_in_its_language() {
    for (locale, group, names) in [
        ("pl", "Podróże", ["Transport", "Noclegi", "Jedzenie", "Atrakcje", "Ubezpieczenie", "Inne"]),
        ("en", "Trips", ["Transport", "Accommodation", "Food", "Attractions", "Insurance", "Other"]),
    ] {
        let dir = temp_dir(locale);
        let path = dir.join("budget.db");
        let (categories, values) = {
            let conn = version_nineteen(&path, locale);
            (ids(&conn, "SELECT id FROM categories ORDER BY id"), ids(&conn, "SELECT base_amount FROM line_values ORDER BY line_id"))
        };
        let conn = open_profile(&path, None).unwrap();
        assert_eq!(version(&conn), schema_version());
        assert_eq!(ids(&conn, "SELECT id FROM categories WHERE scope NOT IN ('trip', 'trip_group') ORDER BY id"), categories);
        assert_eq!(trip_rows(&conn), expected(group, names));
        assert_eq!(ids(&conn, "SELECT base_amount FROM line_values ORDER BY line_id"), values);
        let tagged: Option<i64> = conn.query_row("SELECT trip_id FROM line_values WHERE line_id = 1", [], |r| r.get(0)).unwrap();
        assert_eq!(tagged, None);
        let module: String = conn.query_row("SELECT value FROM settings WHERE key = 'module_trips'", [], |r| r.get(0)).unwrap();
        assert_eq!(module, "0");
        let empty: i64 = conn.query_row("SELECT COUNT(*) FROM trips", [], |r| r.get(0)).unwrap();
        assert_eq!(empty, 0);
        drop(conn);
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn a_new_profile_is_seeded_with_trip_categories_once() {
    let conn = open(Path::new(":memory:")).unwrap();
    seed_categories(&conn, "pl").unwrap();
    assert_eq!(trip_rows(&conn), expected("Podróże", ["Transport", "Noclegi", "Jedzenie", "Atrakcje", "Ubezpieczenie", "Inne"]));
    crate::trips::migrate_existing(&conn).unwrap();
    assert_eq!(trip_rows(&conn).len(), 7);
}
