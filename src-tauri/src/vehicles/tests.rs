use super::*;
use crate::commands::{
    LineFilter, LineInput, TransactionInput, archive_category, budget_rows, change_category, ensure_category_scopes, insert_category, merge, query_categories,
    query_category_months, remove_category, save_transaction, write_budget_in, write_setting,
};
use crate::db;
use serde_json::{Value, json};

fn setup(locale: &str) -> Connection {
    let conn = db::open(std::path::Path::new(":memory:")).unwrap();
    conn.execute("UPDATE settings SET value = ?1 WHERE key = 'locale'", params![locale]).unwrap();
    db::seed_categories(&conn, locale).unwrap();
    conn.execute_batch(
        "INSERT INTO accounts (id, name, type, currency, opening_balance, opening_date) VALUES (1, 'Main', 'current', 'PLN', 100000, '2026-01-01');
         INSERT INTO assets (id, kind, role, name, currency) VALUES (1, 'vehicle', 'vehicle', 'Car A', 'PLN'), (2, 'real_estate', 'rental', 'Flat', 'PLN');",
    )
    .unwrap();
    conn
}

fn id_of(conn: &Connection, scope: &str, name: &str) -> i64 {
    conn.query_row("SELECT id FROM categories WHERE scope = ?1 AND name = ?2", params![scope, name], |r| r.get(0)).unwrap()
}

fn general_expense(conn: &Connection) -> i64 {
    conn.query_row("SELECT id FROM categories WHERE scope = 'general' AND kind = 'expense' ORDER BY sort_order LIMIT 1", [], |r| r.get(0)).unwrap()
}

fn vehicle_rows(conn: &Connection) -> Vec<(String, String, Option<String>, i64, bool)> {
    conn.prepare("SELECT scope, name, expense_class, sort_order, fuel = 1 FROM categories WHERE scope IN ('vehicle', 'vehicle_group') ORDER BY scope DESC, sort_order")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap()
}

fn expense(category_id: i64, asset_id: Option<i64>, line_id: Option<i64>, amount: i64) -> TransactionInput {
    TransactionInput {
        kind: "expense".into(),
        date: "2026-03-10".into(),
        description: "Station".into(),
        account_id: 1,
        to_account_id: None,
        amount,
        amount_to: None,
        lines: vec![LineInput { id: line_id, amount, category_id: Some(category_id), asset_id, ..Default::default() }],
    }
}

#[test]
fn new_profiles_get_the_vehicle_group_and_six_defaults_in_their_language() {
    for (locale, group, names) in [
        ("pl", "Pojazdy", ["Paliwo", "Ubezpieczenie", "Serwis", "Opony", "Parkingi", "Autostrady"]),
        ("en", "Vehicles", ["Fuel", "Insurance", "Service", "Tyres", "Parking", "Motorways"]),
    ] {
        let conn = setup(locale);
        let mut expected = vec![("vehicle_group".to_string(), group.to_string(), None, -1, false)];
        expected.extend(names.iter().enumerate().map(|(i, name)| ("vehicle".to_string(), name.to_string(), Some("operating".to_string()), i as i64, i == 0)));
        assert_eq!(vehicle_rows(&conn), expected);
        assert_eq!(fuel_category(&conn).unwrap(), Some(id_of(&conn, "vehicle", names[0])));
        let listed = serde_json::to_value(query_categories(&conn).unwrap()).unwrap();
        assert_eq!(listed.as_array().unwrap().iter().filter(|c| c["fuel"] == true).count(), 1);
    }
}

#[test]
fn turning_the_module_on_or_off_changes_no_category() {
    let mut conn = setup("pl");
    let before = vehicle_rows(&conn);
    let count: i64 = conn.query_row("SELECT COUNT(*) FROM categories", [], |r| r.get(0)).unwrap();
    for value in ["1", "0", "1"] {
        write_setting(&mut conn, MODULE_KEY, value).unwrap();
    }
    assert_eq!(vehicle_rows(&conn), before);
    assert_eq!(conn.query_row("SELECT COUNT(*) FROM categories", [], |r| r.get::<_, i64>(0)).unwrap(), count);
    assert_eq!(read_settings_value(&conn), "1");
}

fn read_settings_value(conn: &Connection) -> String {
    crate::commands::read_settings(conn).unwrap()[MODULE_KEY].clone()
}

#[test]
fn only_an_active_vehicle_expense_category_can_be_the_fuel_category() {
    let mut conn = setup("pl");
    let fuel = id_of(&conn, "vehicle", "Paliwo");
    let diesel = insert_category(&conn, "expense", "Diesel", None, "vehicle").unwrap();
    mark_fuel_category(&mut conn, diesel).unwrap();
    assert_eq!(fuel_category(&conn).unwrap(), Some(diesel));
    mark_fuel_category(&mut conn, diesel).unwrap();
    assert_eq!(conn.query_row("SELECT COUNT(*) FROM categories WHERE fuel = 1", [], |r| r.get::<_, i64>(0)).unwrap(), 1);

    let income = insert_category(&conn, "income", "Sold tyres", None, "general").unwrap();
    let property = insert_category(&conn, "expense", "Garage", None, "property").unwrap();
    let group = id_of(&conn, "vehicle_group", "Pojazdy");
    let archived = insert_category(&conn, "expense", "Old fuel", None, "vehicle").unwrap();
    archive_category(&conn, archived, true).unwrap();
    for refused in [general_expense(&conn), income, property, group, archived] {
        assert_eq!(mark_fuel_category(&mut conn, refused).unwrap_err(), "invalid_fuel_category");
    }
    assert_eq!(mark_fuel_category(&mut conn, 9999).unwrap_err(), "not_found");
    assert_eq!(fuel_category(&conn).unwrap(), Some(diesel));

    let second = conn.execute("UPDATE categories SET fuel = 1 WHERE id = ?1", params![fuel]).unwrap_err();
    assert_eq!(second.sqlite_extended_error_code(), Some(rusqlite::ffi::SQLITE_CONSTRAINT_UNIQUE));
    let invalid = conn.execute("UPDATE categories SET fuel = 2 WHERE id = ?1", params![fuel]).unwrap_err();
    assert_eq!(invalid.sqlite_extended_error_code(), Some(rusqlite::ffi::SQLITE_CONSTRAINT_CHECK));
}

#[test]
fn the_fuel_category_cannot_be_archived_or_deleted_until_the_flag_moves() {
    let mut conn = setup("pl");
    let fuel = id_of(&conn, "vehicle", "Paliwo");
    assert_eq!(archive_category(&conn, fuel, true).unwrap_err(), "fuel_category_locked");
    assert_eq!(remove_category(&mut conn, fuel).unwrap_err(), "fuel_category_locked");
    change_category(&conn, fuel, "Benzyna", None).unwrap();
    assert_eq!(fuel_category(&conn).unwrap(), Some(fuel));
    let lpg = insert_category(&conn, "expense", "LPG", None, "vehicle").unwrap();
    mark_fuel_category(&mut conn, lpg).unwrap();
    archive_category(&conn, fuel, true).unwrap();
    archive_category(&conn, fuel, false).unwrap();
    remove_category(&mut conn, fuel).unwrap();
}

#[test]
fn merging_the_fuel_category_moves_the_flag_within_the_vehicle_scope() {
    let mut conn = setup("pl");
    let fuel = id_of(&conn, "vehicle", "Paliwo");
    let petrol = insert_category(&conn, "expense", "Benzyna", None, "vehicle").unwrap();
    let parking = id_of(&conn, "vehicle", "Parkingi");
    merge(&mut conn, parking, petrol).unwrap();
    assert_eq!(fuel_category(&conn).unwrap(), Some(fuel));
    let general = general_expense(&conn);
    assert_eq!(merge(&mut conn, fuel, general).unwrap_err(), "merge_scope_mismatch");
    let group = id_of(&conn, "vehicle_group", "Pojazdy");
    assert_eq!(merge(&mut conn, group, petrol).unwrap_err(), "merge_scope_mismatch");
    merge(&mut conn, fuel, petrol).unwrap();
    assert_eq!(fuel_category(&conn).unwrap(), Some(petrol));
}

#[test]
fn vehicle_categories_are_expense_only_and_the_group_can_only_be_renamed() {
    let mut conn = setup("pl");
    let added = insert_category(&conn, "expense", " Myjnia ", Some("operating".into()), "vehicle").unwrap();
    assert_eq!(conn.query_row("SELECT name, scope, sort_order FROM categories WHERE id = ?1", params![added], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?))).unwrap(), ("Myjnia".into(), "vehicle".into(), 6));
    assert_eq!(insert_category(&conn, "income", "Sprzedaż", None, "vehicle").unwrap_err(), "invalid_category");
    assert_eq!(insert_category(&conn, "expense", "Grupa", None, "vehicle_group").unwrap_err(), "invalid_category");
    let group = id_of(&conn, "vehicle_group", "Pojazdy");
    change_category(&conn, group, "Auta", Some("capital".into())).unwrap();
    assert_eq!(conn.query_row("SELECT name, expense_class FROM categories WHERE id = ?1", params![group], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?))).unwrap(), ("Auta".into(), None));
    assert_eq!(archive_category(&conn, group, true).unwrap_err(), "category_group_locked");
    assert_eq!(remove_category(&mut conn, group).unwrap_err(), "category_group_locked");

    let tx = conn.transaction().unwrap();
    assert_eq!(write_budget_in(&tx, "2026-03", added, Some(1000)).unwrap_err(), "invalid_category");
    write_budget_in(&tx, "2026-03", group, Some(50000)).unwrap();
    tx.commit().unwrap();
}

#[test]
fn vehicle_lines_need_vehicle_categories_and_vehicle_categories_need_a_vehicle() {
    let conn = setup("pl");
    let fuel = id_of(&conn, "vehicle", "Paliwo");
    let general = general_expense(&conn);
    let rent = id_of(&conn, "property", "Czynsz");
    let group = id_of(&conn, "vehicle_group", "Pojazdy");
    let income: i64 = conn.query_row("SELECT id FROM categories WHERE kind = 'income' AND scope = 'general' LIMIT 1", [], |r| r.get(0)).unwrap();
    let check = |input: TransactionInput| ensure_category_scopes(&conn, &input);
    check(expense(fuel, Some(1), None, 1000)).unwrap();
    assert_eq!(check(expense(general, Some(1), None, 1000)).unwrap_err(), "vehicle_category_required");
    assert_eq!(check(expense(rent, Some(1), None, 1000)).unwrap_err(), "property_required");
    assert_eq!(check(expense(fuel, None, None, 1000)).unwrap_err(), "vehicle_required");
    assert_eq!(check(expense(fuel, Some(2), None, 1000)).unwrap_err(), "property_category_required");
    assert_eq!(check(expense(group, Some(1), None, 1000)).unwrap_err(), "invalid_category");
    check(TransactionInput { kind: "income".into(), ..expense(income, Some(1), None, 1000) }).unwrap();
}

#[test]
fn with_the_module_off_an_edited_vehicle_line_keeps_its_vehicle_and_fuel_fields() {
    let mut conn = setup("pl");
    write_setting(&mut conn, MODULE_KEY, "1").unwrap();
    let fuel = fuel_category(&conn).unwrap().unwrap();
    let id = save_transaction(&mut conn, None, &expense(fuel, Some(1), None, 25000)).unwrap();
    let line: i64 = conn.query_row("SELECT id FROM transaction_lines WHERE transaction_id = ?1", params![id], |r| r.get(0)).unwrap();
    conn.execute("UPDATE transaction_lines SET fuel_litres = 40.5, odometer_km = 0, full_tank = 1 WHERE id = ?1", params![line]).unwrap();
    write_setting(&mut conn, MODULE_KEY, "0").unwrap();

    save_transaction(&mut conn, Some(id), &expense(fuel, Some(1), Some(line), 26000)).unwrap();
    let stored: (i64, Option<i64>, Option<f64>, Option<i64>, Option<i64>) = conn
        .query_row("SELECT amount, asset_id, fuel_litres, odometer_km, full_tank FROM transaction_lines WHERE id = ?1", params![line], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
        })
        .unwrap();
    assert_eq!(stored, (26000, Some(1), Some(40.5), Some(0), Some(1)));
}

fn filter(value: Value) -> LineFilter {
    serde_json::from_value(value).unwrap()
}

#[test]
fn the_budget_has_one_vehicles_row_shown_with_the_module_on_or_with_amounts() {
    let mut conn = setup("pl");
    let group = id_of(&conn, "vehicle_group", "Pojazdy");
    let row = |conn: &Connection, month: &str| {
        serde_json::to_value(budget_rows(conn, month).unwrap()).unwrap().as_array().unwrap().iter().find(|r| r["category_id"] == group).cloned()
    };
    let scopes: Vec<String> = serde_json::to_value(budget_rows(&conn, "2026-03").unwrap()).unwrap().as_array().unwrap().iter().map(|r| r["scope"].as_str().unwrap().to_string()).collect();
    assert!(!scopes.contains(&"vehicle".to_string()));
    assert!(row(&conn, "2026-03").is_none());
    write_setting(&mut conn, MODULE_KEY, "1").unwrap();
    assert_eq!(row(&conn, "2026-03").unwrap()["actual"], 0);
    write_setting(&mut conn, MODULE_KEY, "0").unwrap();

    let (fuel, service) = (id_of(&conn, "vehicle", "Paliwo"), id_of(&conn, "vehicle", "Serwis"));
    save_transaction(&mut conn, None, &expense(fuel, Some(1), None, 25000)).unwrap();
    save_transaction(&mut conn, None, &TransactionInput { date: "2026-03-20".into(), ..expense(service, Some(1), None, 40000) }).unwrap();
    let found = row(&conn, "2026-03").unwrap();
    assert_eq!((found["scope"].clone(), found["actual"].clone()), (json!("vehicle_group"), json!(65000)));
    assert_eq!(row(&conn, "2026-04").unwrap()["previous_actual"], 65000);
    assert!(row(&conn, "2027-06").is_none());
}

#[test]
fn the_category_heat_map_folds_vehicle_categories_unless_a_category_filter_is_on() {
    let mut conn = setup("pl");
    let group = id_of(&conn, "vehicle_group", "Pojazdy");
    let (fuel, service) = (id_of(&conn, "vehicle", "Paliwo"), id_of(&conn, "vehicle", "Serwis"));
    let general = general_expense(&conn);
    save_transaction(&mut conn, None, &expense(fuel, Some(1), None, 25000)).unwrap();
    save_transaction(&mut conn, None, &expense(service, Some(1), None, 40000)).unwrap();
    save_transaction(&mut conn, None, &expense(general, None, None, 1000)).unwrap();
    let cells = |value: Value| -> Vec<(i64, i64)> {
        let rows = serde_json::to_value(query_category_months(&conn, "2026-03", "2026-03", &filter(value)).unwrap()).unwrap();
        let mut found: Vec<(i64, i64)> = rows.as_array().unwrap().iter().map(|r| (r["category_id"].as_i64().unwrap(), r["total"].as_i64().unwrap())).collect();
        found.sort();
        found
    };
    let mut folded = vec![(group, 65000), (general, 1000)];
    folded.sort();
    assert_eq!(cells(json!({})), folded);
    assert_eq!(cells(json!({ "account_ids": [1] })), folded);
    let mut listed = vec![(fuel, 25000), (service, 40000)];
    listed.sort();
    assert_eq!(cells(json!({ "category_ids": [fuel, service] })), listed);
    assert_eq!(cells(json!({ "category_ids": [fuel] })), [(fuel, 25000)]);
}

#[test]
fn only_a_vehicle_can_be_archived_and_restored_here() {
    let conn = setup("pl");
    let archived = |id: i64| -> bool { conn.query_row("SELECT archived_at IS NOT NULL FROM assets WHERE id = ?1", params![id], |r| r.get(0)).unwrap() };
    archive_vehicle(&conn, 1, true).unwrap();
    assert!(archived(1));
    conn.execute("UPDATE assets SET archived_at = '2026-01-01 10:00:00' WHERE id = 1", []).unwrap();
    archive_vehicle(&conn, 1, true).unwrap();
    let kept: String = conn.query_row("SELECT archived_at FROM assets WHERE id = 1", [], |r| r.get(0)).unwrap();
    assert_eq!(kept, "2026-01-01 10:00:00");
    archive_vehicle(&conn, 1, false).unwrap();
    assert!(!archived(1));
    assert_eq!(archive_vehicle(&conn, 2, true).unwrap_err(), "invalid_asset_kind");
    assert_eq!(archive_vehicle(&conn, 99, true).unwrap_err(), "not_found");
    assert!(!archived(2));
}
