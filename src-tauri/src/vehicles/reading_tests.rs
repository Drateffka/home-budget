use super::comparison::query_comparison;
use super::fuel_tests::{CAR_A, FLAT, Home, full};
use super::reminders::latest_odometer;
use super::*;
use crate::assets::{AssetInput, save_asset};

fn vehicle_input(name: &str) -> AssetInput {
    serde_json::from_value(serde_json::json!({
        "kind": "vehicle", "role": "vehicle", "name": name, "purchase_date": null, "purchase_price": null, "currency": "PLN", "notes": ""
    }))
    .unwrap()
}

fn stored_readings(home: &Home, car: i64) -> Vec<(String, i64)> {
    home.conn
        .prepare("SELECT date, odometer_km FROM vehicle_readings WHERE asset_id = ?1 ORDER BY date")
        .unwrap()
        .query_map(params![car], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap()
}

#[test]
fn a_dialog_reading_counts_in_cost_per_km_and_the_latest_odometer() {
    let mut home = Home::new();
    let service = home.service;
    save_reading(&home.conn, CAR_A, Some(10000), "2026-01-10").unwrap();
    home.saved(crate::commands::LineInput { amount: 50000, category_id: Some(service), asset_id: Some(CAR_A), ..Default::default() }).unwrap();
    save_reading(&home.conn, CAR_A, Some(12000), "2026-05-10").unwrap();
    assert_eq!(latest_odometer(&home.conn, CAR_A, "2026-06-01").unwrap(), Some(12000));
    let car = query_comparison(&home.conn, "2026-01", "2026-12", "2099-12-31").unwrap().into_iter().find(|c| c.asset_id == CAR_A).unwrap();
    assert_eq!(car.km, Some(2000));
    assert_eq!(car.cost_per_km, Some(25.0));
    let detail = super::detail::query_vehicle_detail(&home.conn, CAR_A, "2026-05", "2099-12-31").unwrap();
    let shown: Vec<(&str, i64)> = detail.readings.iter().map(|r| (r.date.as_str(), r.odometer_km)).collect();
    assert_eq!(shown, [("2026-01-10", 10000), ("2026-05-10", 12000)]);
}

#[test]
fn a_newer_fuel_reading_replaces_the_dialog_reading_as_the_latest() {
    let mut home = Home::new();
    save_reading(&home.conn, CAR_A, Some(10000), "2026-02-01").unwrap();
    home.fill(CAR_A, "2026-03-01", 20000, full(40.0, 10800));
    assert_eq!(latest_odometer(&home.conn, CAR_A, "2026-03-02").unwrap(), Some(10800));
}

#[test]
fn a_same_day_edit_updates_the_reading_and_an_unchanged_value_saves_nothing() {
    let home = Home::new();
    save_reading(&home.conn, CAR_A, Some(10000), "2026-02-01").unwrap();
    save_reading(&home.conn, CAR_A, Some(10050), "2026-02-01").unwrap();
    save_reading(&home.conn, CAR_A, Some(10050), "2026-02-03").unwrap();
    save_reading(&home.conn, CAR_A, None, "2026-02-04").unwrap();
    assert_eq!(stored_readings(&home, CAR_A), vec![("2026-02-01".to_string(), 10050)]);
}

#[test]
fn a_lower_dialog_reading_is_kept_and_marked() {
    let mut home = Home::new();
    home.fill(CAR_A, "2026-02-01", 20000, full(40.0, 15000));
    save_reading(&home.conn, CAR_A, Some(14000), "2026-02-10").unwrap();
    let log = home.log(CAR_A, "2026-01", "2026-12");
    assert_eq!(log.lower_readings.len(), 1);
    assert_eq!((log.lower_readings[0].odometer_km, log.lower_readings[0].reading_id.is_some()), (14000, true));
    assert_eq!(stored_readings(&home, CAR_A), vec![("2026-02-10".to_string(), 14000)]);
}

#[test]
fn the_vehicle_dialog_saves_a_checked_reading_only_for_vehicles() {
    let mut home = Home::new();
    let id = save_asset(&mut home.conn, None, &vehicle_input("Van"), Some(5000), Some("2026-03-01")).unwrap();
    assert_eq!(stored_readings(&home, id), vec![("2026-03-01".to_string(), 5000)]);
    let created: Option<String> = home.conn.query_row("SELECT created_at FROM assets WHERE id = ?1", params![id], |r| r.get(0)).unwrap();
    assert!(created.is_some());
    save_asset(&mut home.conn, Some(id), &vehicle_input("Van"), Some(5000), Some("2026-03-05")).unwrap();
    save_asset(&mut home.conn, Some(id), &vehicle_input("Van"), None, Some("2026-03-06")).unwrap();
    assert_eq!(stored_readings(&home, id).len(), 1);
    assert_eq!(save_asset(&mut home.conn, Some(id), &vehicle_input("Van 2"), Some(2_000_001), Some("2026-03-07")).unwrap_err(), "odometer_invalid");
    let name: String = home.conn.query_row("SELECT name FROM assets WHERE id = ?1", params![id], |r| r.get(0)).unwrap();
    assert_eq!(name, "Van");
    assert_eq!(save_reading(&home.conn, FLAT, Some(10), "2026-03-01").unwrap_err(), "invalid_asset_kind");
}

#[test]
fn the_start_date_is_the_date_of_the_first_line_on_the_vehicle() {
    use super::detail::start_date;
    let mut home = Home::new();
    assert_eq!(start_date(&home.conn, CAR_A).unwrap(), None);

    home.conn.execute("UPDATE assets SET created_at = '2024-12-12', purchase_date = '2023-01-15' WHERE id = ?1", params![CAR_A]).unwrap();
    save_reading(&home.conn, CAR_A, Some(9000), "2024-06-01").unwrap();
    home.conn
        .execute(
            "INSERT INTO vehicle_reminders (asset_id, kind, title, due_date, done_at) VALUES (?1, 'insurance', 'Policy', '2024-04-01', '2024-03-20 10:00:00')",
            params![CAR_A],
        )
        .unwrap();
    assert_eq!(start_date(&home.conn, CAR_A).unwrap(), None);

    home.fill(CAR_A, "2026-02-03", 20000, full(40.0, 9800));
    home.fill(CAR_A, "2025-11-03", 20000, full(40.0, 9500));
    assert_eq!(start_date(&home.conn, CAR_A).unwrap().as_deref(), Some("2025-11-03"));
    let detail = super::detail::query_vehicle_detail(&home.conn, CAR_A, "2026-12", "2099-12-31").unwrap();
    assert_eq!(detail.start_date.as_deref(), Some("2025-11-03"));
    let compared = query_comparison(&home.conn, "2026-01", "2026-12", "2099-12-31").unwrap();
    assert_eq!(compared.iter().find(|c| c.asset_id == CAR_A).unwrap().start_date.as_deref(), Some("2025-11-03"));
    assert_eq!(compared.iter().find(|c| c.asset_id != CAR_A).unwrap().start_date, None);
}
