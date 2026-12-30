use super::upgrade_tests::version;
use super::*;
use std::time::{SystemTime, UNIX_EPOCH};

fn temp_dir() -> PathBuf {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let dir = std::env::temp_dir().join(format!("bbb-version-21-{nanos}"));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn version_of_release_0_5_0(path: &Path) -> Connection {
    let conn = connect(path).unwrap();
    run_migrations(&conn, &MIGRATIONS[..19]).unwrap();
    seed_defaults(&conn).unwrap();
    seed_categories_before_vehicles(&conn, "pl").unwrap();
    crate::vehicles::categories::seed(&conn, "pl").unwrap();
    run_migrations(&conn, &MIGRATIONS[..21]).unwrap();
    assert_eq!(version(&conn), 21);
    let trip_category = |name: &str| -> i64 { conn.query_row("SELECT id FROM categories WHERE scope = 'trip' AND name = ?1", params![name], |r| r.get(0)).unwrap() };
    let (sleep, food) = (trip_category("Noclegi"), trip_category("Jedzenie"));
    let general: i64 = conn.query_row("SELECT id FROM categories WHERE scope = 'general' AND kind = 'expense' ORDER BY id LIMIT 1", [], |r| r.get(0)).unwrap();
    conn.execute_batch(&format!(
        "UPDATE settings SET value = '1' WHERE key = 'module_trips';
         INSERT INTO accounts (id, name, type, currency, opening_balance, opening_date) VALUES
            (1, 'Main', 'current', 'PLN', 500000, '2026-01-01'), (2, 'Savings', 'savings', 'PLN', 100000, '2026-01-01');
         INSERT INTO trips (id, name, people) VALUES (7, 'Porto', 3);
         INSERT INTO trip_participants (id, trip_id, name, is_me, sort_order) VALUES (31, 7, 'Me', 1, 0), (32, 7, 'Ana', 0, 1), (33, 7, 'Kai', 0, 2);
         INSERT INTO trip_costs (id, trip_id, date, description, category_id, amount, currency, rate_to_base, paid_by) VALUES
            (1, 7, '2026-05-13', 'Hotel', {sleep}, 30000, 'PLN', 1.0, 32), (2, 7, '2026-05-14', 'Dinner', {food}, 9000, 'PLN', 1.0, NULL);
         INSERT INTO transactions (id, kind, date, description, account_id, amount, rate_to_base) VALUES (20, 'expense', '2026-05-15', 'Hostel', 1, 6000, 1.0);
         INSERT INTO transaction_lines (id, transaction_id, amount, category_id, trip_id) VALUES (20, 20, 6000, {sleep}, 7);
         INSERT INTO trip_cost_shares (line_id, trip_cost_id, participant_id, amount) VALUES
            (NULL, 1, 31, 10000), (NULL, 1, 32, 15000), (NULL, 1, 33, 5000), (NULL, 2, 31, NULL), (NULL, 2, 33, NULL), (20, NULL, 32, NULL), (20, NULL, 33, NULL);
         INSERT INTO trip_settlements (id, trip_id, from_participant, to_participant, date, amount, currency, rate_to_base) VALUES (1, 7, 33, 32, '2026-05-20', 2000, 'PLN', 1.0);
         INSERT INTO import_batches (id, bank, files, created_at) VALUES (1, 'erste', '[\"march.csv\"]', '2026-04-01 10:00:00'), (2, 'pekao', '[\"april.csv\"]', '2026-05-01 10:00:00');
         INSERT INTO transactions (id, kind, date, description, account_id, to_account_id, amount, amount_to, rate_to_base, import_batch_id) VALUES
            (30, 'expense', '2026-03-03', 'Shop', 1, NULL, 2500, NULL, 1.0, 1),
            (31, 'expense', '2026-04-03', 'Bakery', 1, NULL, 1200, NULL, 1.0, 2),
            (32, 'transfer', '2026-04-05', 'To savings', 1, 2, 10000, 10000, 1.0, 2);
         INSERT INTO transaction_lines (id, transaction_id, amount, category_id) VALUES (30, 30, 2500, {general}), (31, 31, 1200, {general});
         INSERT INTO import_rows (id, batch_id, bank, account_id, account_number, row_key, booking_date, transaction_date, amount, currency, title, raw, status, counted, transaction_id) VALUES
            (1, 1, 'erste', 1, '11112222', 'k1', '2026-03-03', '2026-03-03', -2500, 'PLN', 'Shop', '{{}}', 'created', 1, 30),
            (2, 2, 'pekao', 1, '11112222', 'k2', '2026-04-03', '2026-04-03', -1200, 'PLN', 'Bakery', '{{}}', 'created', 1, 31),
            (3, 2, 'pekao', 1, '11112222', 'k3', '2026-04-05', '2026-04-05', -10000, 'PLN', 'To savings', '{{}}', 'created', 1, 32),
            (4, 2, 'pekao', 2, '33334444', 'k4', '2026-04-05', '2026-04-05', 10000, 'PLN', 'To savings', '{{}}', 'linked', 1, 32),
            (5, 2, 'pekao', 1, '11112222', 'k5', '2026-04-06', '2026-04-06', -300, 'PLN', 'Pending', '{{}}', 'skipped', 0, NULL);
         INSERT INTO import_batches (bank, files, created_at) VALUES ('pekao', '[\"may.csv\"]', '2026-06-01 10:00:00');
         INSERT INTO transactions (id, kind, date, description, account_id, amount, rate_to_base, import_batch_id) VALUES (33, 'expense', '2026-05-03', 'Market', 1, 4000, 1.0, 3);
         INSERT INTO transaction_lines (id, transaction_id, amount, category_id) VALUES (33, 33, 4000, {general});
         INSERT INTO import_rows (id, batch_id, bank, account_id, account_number, row_key, booking_date, transaction_date, amount, currency, title, raw, status, counted, transaction_id) VALUES
            (6, 3, 'pekao', 1, '11112222', 'k6', '2026-05-03', '2026-05-03', -4000, 'PLN', 'Market', '{{}}', 'created', 1, 33);"
    ))
    .unwrap();
    undo_as_release_0_5_0(&conn, 3);
    conn
}

fn undo_as_release_0_5_0(conn: &Connection, batch: i64) {
    let latest: i64 = conn.query_row("SELECT MAX(id) FROM import_batches", [], |r| r.get(0)).unwrap();
    assert_eq!(latest, batch);
    conn.execute_batch(&format!(
        "BEGIN;
         DELETE FROM refunds WHERE id IN (SELECT refund_id FROM import_rows WHERE batch_id = {batch} AND status = 'refund');
         DELETE FROM transactions WHERE import_batch_id = {batch};
         DELETE FROM import_rows WHERE batch_id = {batch};
         DELETE FROM import_batches WHERE id = {batch};
         COMMIT;"
    ))
    .unwrap();
}

type Rows = Vec<Vec<rusqlite::types::Value>>;

fn rows(conn: &Connection, sql: &str) -> Rows {
    let mut stmt = conn.prepare(sql).unwrap();
    let count = stmt.column_count();
    stmt.query_map([], |r| (0..count).map(|i| r.get(i)).collect()).unwrap().collect::<rusqlite::Result<_>>().unwrap()
}

fn balances(conn: &Connection) -> Vec<(i64, i64)> {
    conn.prepare(
        "SELECT a.id, a.opening_balance + COALESCE((SELECT SUM(delta) FROM account_movements m WHERE m.account_id = a.id), 0) FROM accounts a ORDER BY a.id",
    )
    .unwrap()
    .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
    .unwrap()
    .collect::<rusqlite::Result<_>>()
    .unwrap()
}

const TRIP_COSTS: &str = "SELECT id, trip_id, date, description, category_id, amount, currency, rate_to_base, paid_by FROM trip_costs ORDER BY id";
const SHARES: &str = "SELECT id, line_id, trip_cost_id, participant_id, amount FROM trip_cost_shares ORDER BY id";
const SETTLEMENTS: &str = "SELECT id, trip_id, from_participant, to_participant, date, amount, currency, rate_to_base FROM trip_settlements ORDER BY id";
const BATCHES: &str = "SELECT id, bank, files, created_at FROM import_batches ORDER BY id";
const IMPORT_ROWS: &str = "SELECT id, batch_id, bank, account_id, account_number, row_key, amount, status, counted, transaction_id, refund_id FROM import_rows ORDER BY id";

#[test]
fn a_release_0_5_0_profile_keeps_trip_costs_imports_and_undo_after_the_upgrade() {
    let dir = temp_dir();
    let path = dir.join("budget.db");
    let (costs, shares, settlements, batches, imported, before) = {
        let conn = version_of_release_0_5_0(&path);
        (rows(&conn, TRIP_COSTS), rows(&conn, SHARES), rows(&conn, SETTLEMENTS), rows(&conn, BATCHES), rows(&conn, IMPORT_ROWS), balances(&conn))
    };
    assert_eq!(before, vec![(1, 500_000 - 6_000 - 2_500 - 1_200 - 10_000), (2, 110_000)]);
    assert_eq!(batches.iter().map(|row| row[0].clone()).collect::<Vec<_>>(), vec![1.into(), 2.into()]);
    let mut conn = open_profile(&path, None).unwrap();
    assert_eq!(version(&conn), schema_version());

    assert_eq!(rows(&conn, TRIP_COSTS), costs);
    assert_eq!(rows(&conn, SHARES), shares);
    assert_eq!(rows(&conn, SETTLEMENTS), settlements);
    assert_eq!(rows(&conn, BATCHES), batches);
    assert_eq!(rows(&conn, IMPORT_ROWS), imported);
    assert_eq!(conn.query_row("SELECT COUNT(*) FROM trip_cost_lines", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
    let undone_left: i64 = conn
        .query_row(
            "SELECT (SELECT COUNT(*) FROM import_batches WHERE id = 3) + (SELECT COUNT(*) FROM import_rows WHERE batch_id = 3 OR row_key = 'k6')
                  + (SELECT COUNT(*) FROM transactions WHERE id = 33 OR import_batch_id = 3)",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(undone_left, 0);
    let sequence: i64 = conn.query_row("SELECT seq FROM sqlite_sequence WHERE name = 'import_batches'", [], |r| r.get(0)).unwrap();
    assert_eq!(sequence, 3);
    let fresh: (String, String, String) =
        conn.query_row("SELECT opening_changes, converted_expenses, (SELECT group_concat(DISTINCT bank_category) FROM import_rows) FROM import_batches WHERE id = 2", [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).unwrap();
    assert_eq!(fresh, ("[]".to_string(), "[]".to_string(), String::new()));
    assert_eq!(rows(&conn, "PRAGMA foreign_key_check").len(), 0);
    let indexes: Vec<String> = conn
        .prepare("SELECT name FROM sqlite_master WHERE type = 'index' AND name NOT LIKE 'sqlite_%' ORDER BY name")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    for wanted in [
        "idx_import_rows_account",
        "idx_import_rows_key",
        "idx_import_rows_batch",
        "idx_import_rows_transaction",
        "idx_import_rows_refund",
        "trip_costs_trip",
        "trip_cost_lines_cost",
        "trip_cost_lines_category",
        "trip_cost_shares_line",
        "trip_cost_shares_cost",
    ] {
        assert!(indexes.iter().any(|name| name == wanted), "{wanted}");
    }

    let detail = serde_json::to_value(crate::trips::query_trip(&conn, 7).unwrap()).unwrap();
    let paid_and_share: Vec<(i64, i64)> =
        detail["settlement"]["balances"].as_array().unwrap().iter().map(|b| (b["paid"].as_i64().unwrap(), b["share"].as_i64().unwrap())).collect();
    assert_eq!(paid_and_share, vec![(15_000, 14_500), (30_000, 18_000), (0, 12_500)]);
    assert_eq!(detail["settlement"]["balances"].as_array().unwrap().iter().map(|b| b["balance"].as_i64().unwrap()).sum::<i64>(), 0);
    assert_eq!(detail["settlement"]["repayments"].as_array().unwrap().len(), 1);
    assert_eq!(detail["costs"].as_array().unwrap().iter().map(|c| c["category_name"].as_str().unwrap().to_string()).collect::<Vec<_>>(), vec!["Noclegi", "Jedzenie", "Noclegi"]);

    assert_eq!(crate::bank_import::batches::remove_batch(&mut conn, 1).unwrap_err(), "import_not_latest");
    assert_eq!(crate::bank_import::batches::remove_batch(&mut conn, 3).unwrap_err(), "import_not_latest");
    crate::bank_import::batches::remove_batch(&mut conn, 2).unwrap();
    assert_eq!(balances(&conn), vec![(1, 500_000 - 6_000 - 2_500), (2, 100_000)]);
    assert_eq!(rows(&conn, "SELECT id FROM import_rows ORDER BY id").len(), 1);
    assert_eq!(rows(&conn, "SELECT id FROM transactions WHERE id IN (31, 32)").len(), 0);
    conn.execute("INSERT INTO import_batches (bank, files) VALUES ('ubs', '[]')", []).unwrap();
    assert_eq!(conn.last_insert_rowid(), 4);
    drop(conn);
    let _ = std::fs::remove_dir_all(dir);
}
