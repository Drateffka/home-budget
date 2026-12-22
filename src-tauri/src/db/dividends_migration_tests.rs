use super::upgrade_tests::version;
use super::*;

fn version_seventeen(locale: &str) -> Connection {
    let conn = connect(Path::new(":memory:")).unwrap();
    run_migrations(&conn, &MIGRATIONS[..17]).unwrap();
    seed_defaults(&conn).unwrap();
    conn.execute("UPDATE settings SET value = ?1 WHERE key = 'locale'", params![locale]).unwrap();
    seed_categories_before_vehicles(&conn, locale).unwrap();
    crate::vehicles::categories::seed(&conn, locale).unwrap();
    conn.execute("DELETE FROM categories WHERE name IN ('Dywidendy', 'Dividends')", []).unwrap();
    conn
}

fn income_names(conn: &Connection) -> Vec<String> {
    conn.prepare("SELECT name FROM categories WHERE kind = 'income' AND scope = 'general' ORDER BY sort_order, name")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap()
}

fn count_named(conn: &Connection, name: &str) -> i64 {
    conn.query_row("SELECT COUNT(*) FROM categories WHERE lower(name) = lower(?1)", params![name], |r| r.get(0)).unwrap()
}

#[test]
fn a_new_profile_gets_dividends_after_interest() {
    let conn = open(Path::new(":memory:")).unwrap();
    assert_eq!(version(&conn), schema_version());
    assert_eq!(count_named(&conn, "Dywidendy"), 0);
    seed_categories(&conn, "pl").unwrap();
    assert_eq!(income_names(&conn), ["Wynagrodzenie", "Odsetki", "Dywidendy", "Zwroty", "Inne przychody"]);

    let english = open(Path::new(":memory:")).unwrap();
    seed_categories(&english, "en").unwrap();
    assert_eq!(income_names(&english), ["Salary", "Interest", "Dividends", "Refunds", "Other income"]);
}

#[test]
fn the_migration_adds_dividends_once_after_interest_in_the_profile_language() {
    let conn = version_seventeen("pl");
    conn.execute("INSERT INTO categories (kind, name, sort_order) VALUES ('income', 'Najem', 9)", []).unwrap();
    assert_eq!(income_names(&conn), ["Wynagrodzenie", "Odsetki", "Zwroty", "Inne przychody", "Najem"]);
    migrate(&conn).unwrap();
    assert_eq!(version(&conn), schema_version());
    assert_eq!(income_names(&conn), ["Wynagrodzenie", "Odsetki", "Dywidendy", "Zwroty", "Inne przychody", "Najem"]);
    conn.execute_batch(MIGRATIONS[17]).unwrap();
    assert_eq!(count_named(&conn, "Dywidendy"), 1);

    let english = version_seventeen("en");
    migrate(&english).unwrap();
    assert_eq!(income_names(&english), ["Salary", "Interest", "Dividends", "Refunds", "Other income"]);

    let renamed = version_seventeen("pl");
    renamed.execute("UPDATE categories SET name = 'Lokaty' WHERE name = 'Odsetki'", []).unwrap();
    migrate(&renamed).unwrap();
    assert_eq!(income_names(&renamed), ["Wynagrodzenie", "Lokaty", "Zwroty", "Inne przychody", "Dywidendy"]);
}

#[test]
fn the_migration_skips_dividends_when_the_name_is_taken_in_either_language() {
    let polish = version_seventeen("pl");
    polish.execute("INSERT INTO categories (kind, name, sort_order) VALUES ('income', 'Dividends', 7)", []).unwrap();
    migrate(&polish).unwrap();
    assert_eq!((count_named(&polish, "Dywidendy"), count_named(&polish, "Dividends")), (0, 1));

    let english = version_seventeen("en");
    english.execute("INSERT INTO categories (kind, name, sort_order, archived_at) VALUES ('income', ' dywidendy ', 7, '2026-01-01')", []).unwrap();
    migrate(&english).unwrap();
    assert_eq!(count_named(&english, "Dividends"), 0);

    let bare = connect(Path::new(":memory:")).unwrap();
    run_migrations(&bare, &MIGRATIONS[..17]).unwrap();
    migrate(&bare).unwrap();
    assert_eq!(bare.query_row("SELECT COUNT(*) FROM categories", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
}
