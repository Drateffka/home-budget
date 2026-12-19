use super::upgrade_tests::version;
use super::*;
use crate::vehicles::fuel::readings;

fn snapshot(conn: &Connection) -> Vec<String> {
    [
        "SELECT id || '|' || kind || '|' || role || '|' || name || '|' || COALESCE(purchase_date, '') || '|' || COALESCE(archived_at, '') FROM assets ORDER BY id",
        "SELECT id || '|' || kind || '|' || date || '|' || amount || '|' || account_id FROM transactions ORDER BY id",
        "SELECT id || '|' || transaction_id || '|' || amount || '|' || COALESCE(asset_id, '') || '|' || COALESCE(odometer_km, '') || '|' || COALESCE(fuel_litres, '') FROM transaction_lines ORDER BY id",
        "SELECT id || '|' || asset_id || '|' || COALESCE(done_at, '') || '|' || COALESCE(done_odometer_km, '') FROM vehicle_reminders ORDER BY id",
        "SELECT line_id || '|' || base_amount FROM line_values ORDER BY line_id",
    ]
    .iter()
    .flat_map(|sql| conn.prepare(sql).unwrap().query_map([], |r| r.get::<_, String>(0)).unwrap().collect::<rusqlite::Result<Vec<_>>>().unwrap())
    .collect()
}

#[test]
fn migration_sixteen_keeps_existing_vehicles_lines_and_readings() {
    let conn = connect(Path::new(":memory:")).unwrap();
    run_migrations(&conn, &MIGRATIONS[..15]).unwrap();
    seed_defaults(&conn).unwrap();
    seed_categories_before_vehicles(&conn, "pl").unwrap();
    crate::vehicles::categories::seed(&conn, "pl").unwrap();
    conn.execute_batch(
        "INSERT INTO accounts (id, name, type, currency, opening_balance, opening_date) VALUES (1, 'Main', 'current', 'PLN', 100000, '2026-01-01');
         INSERT INTO assets (id, kind, role, name, currency, purchase_date) VALUES (1, 'vehicle', 'vehicle', 'Car', 'PLN', '2024-05-01'), (2, 'real_estate', 'rental', 'Flat', 'PLN', NULL);
         INSERT INTO transactions (id, kind, date, description, account_id, amount, rate_to_base) VALUES (1, 'expense', '2026-02-01', 'Fuel', 1, 25000, 1.0);
         INSERT INTO transaction_lines (transaction_id, amount, category_id, asset_id, fuel_litres, odometer_km, full_tank)
         SELECT 1, 25000, id, 1, 40.0, 15000, 1 FROM categories WHERE fuel = 1;
         INSERT INTO vehicle_reminders (asset_id, kind, title, due_odometer_km, done_at, done_odometer_km) VALUES (1, 'oil_service', 'Oil', 16000, '2026-03-01', 16100);",
    )
    .unwrap();
    let before = snapshot(&conn);

    run_migrations(&conn, &MIGRATIONS[..16]).unwrap();

    assert_eq!(version(&conn), 16);
    assert_eq!(snapshot(&conn), before);
    let created: Vec<Option<String>> = conn.prepare("SELECT created_at FROM assets ORDER BY id").unwrap().query_map([], |r| r.get(0)).unwrap().collect::<rusqlite::Result<_>>().unwrap();
    assert_eq!(created, vec![None, None]);
    assert_eq!(conn.query_row("SELECT COUNT(*) FROM vehicle_readings", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
    let found: Vec<(String, i64)> = readings(&conn, 1).unwrap().into_iter().map(|(r, _)| (r.date, r.odometer_km)).collect();
    assert_eq!(found, vec![("2026-02-01".to_string(), 15000), ("2026-03-01".to_string(), 16100)]);
}
