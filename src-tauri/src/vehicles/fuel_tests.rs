use super::fuel::{FuelLog, query_fuel_log};
use super::*;
use crate::commands::{LineInput, TransactionInput, insert_category, save_transaction, write_setting};
use crate::db;

pub(super) const CAR_A: i64 = 1;
pub(super) const FLAT: i64 = 2;
pub(super) const CAR_B: i64 = 3;

pub(super) struct Home {
    pub(super) conn: Connection,
    pub(super) fuel: i64,
    pub(super) service: i64,
}

#[derive(Clone, Copy, Default)]
pub(super) struct Fuel {
    pub(super) litres: Option<f64>,
    pub(super) odometer: Option<i64>,
    pub(super) full: bool,
}

pub(super) fn full(litres: f64, odometer: i64) -> Fuel {
    Fuel { litres: Some(litres), odometer: Some(odometer), full: true }
}

pub(super) fn partial(litres: f64) -> Fuel {
    Fuel { litres: Some(litres), ..Fuel::default() }
}

pub(super) fn fuel_line(category_id: i64, asset_id: Option<i64>, amount: i64, fuel: Fuel) -> LineInput {
    LineInput {
        amount,
        category_id: Some(category_id),
        asset_id,
        fuel_litres: Some(fuel.litres),
        odometer_km: Some(fuel.odometer),
        full_tank: Some(fuel.full),
        ..Default::default()
    }
}

pub(super) fn input(kind: &str, date: &str, lines: Vec<LineInput>) -> TransactionInput {
    TransactionInput {
        kind: kind.into(),
        date: date.into(),
        description: "Station".into(),
        account_id: 1,
        to_account_id: None,
        amount: lines.iter().map(|l| l.amount).sum(),
        amount_to: None,
        lines,
    }
}

impl Home {
    pub(super) fn new() -> Home {
        let mut conn = db::open(std::path::Path::new(":memory:")).unwrap();
        db::seed_categories(&conn, "pl").unwrap();
        conn.execute_batch(
            "INSERT INTO accounts (id, name, type, currency, opening_balance, opening_date) VALUES (1, 'Main', 'current', 'PLN', 100000, '2026-01-01');
             INSERT INTO assets (id, kind, role, name, currency) VALUES (1, 'vehicle', 'vehicle', 'Car A', 'PLN'), (2, 'real_estate', 'rental', 'Flat', 'PLN'), (3, 'vehicle', 'vehicle', 'Car B', 'PLN');",
        )
        .unwrap();
        write_setting(&mut conn, MODULE_KEY, "1").unwrap();
        let fuel = fuel_category(&conn).unwrap().unwrap();
        let service = conn.query_row("SELECT id FROM categories WHERE scope = 'vehicle' AND name = 'Serwis'", [], |r| r.get(0)).unwrap();
        Home { conn, fuel, service }
    }

    pub(super) fn fill(&mut self, car: i64, date: &str, amount: i64, fuel: Fuel) -> i64 {
        let id = save_transaction(&mut self.conn, None, &input("expense", date, vec![fuel_line(self.fuel, Some(car), amount, fuel)])).unwrap();
        self.line_of(id)
    }

    pub(super) fn line_of(&self, transaction_id: i64) -> i64 {
        self.conn.query_row("SELECT id FROM transaction_lines WHERE transaction_id = ?1", params![transaction_id], |r| r.get(0)).unwrap()
    }

    pub(super) fn saved(&mut self, line: LineInput) -> Res<i64> {
        save_transaction(&mut self.conn, None, &input("expense", "2026-03-01", vec![line]))
    }

    pub(super) fn stored(&self, line_id: i64) -> (Option<f64>, Option<i64>, Option<i64>) {
        self.conn.query_row("SELECT fuel_litres, odometer_km, full_tank FROM transaction_lines WHERE id = ?1", params![line_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).unwrap()
    }

    pub(super) fn refund(&self, line_id: i64, amount: i64) {
        let transaction_id: i64 = self.conn.query_row("SELECT transaction_id FROM transaction_lines WHERE id = ?1", params![line_id], |r| r.get(0)).unwrap();
        self.conn.execute("INSERT INTO refunds (transaction_id, date) VALUES (?1, '2026-04-01')", params![transaction_id]).unwrap();
        let refund = self.conn.last_insert_rowid();
        self.conn.execute("INSERT INTO refund_lines (refund_id, line_id, amount) VALUES (?1, ?2, ?3)", params![refund, line_id, amount]).unwrap();
        self.conn.execute("INSERT INTO refund_payouts (refund_id, account_id, amount, received) VALUES (?1, 1, ?2, ?2)", params![refund, amount]).unwrap();
    }

    pub(super) fn log(&self, car: i64, from: &str, to: &str) -> FuelLog {
        query_fuel_log(&self.conn, car, from, to).unwrap()
    }
}

pub(super) fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

#[test]
fn fuel_fields_are_checked_in_order() {
    let mut home = Home::new();
    let (fuel, service) = (home.fuel, home.service);
    let refused = |home: &mut Home, line: LineInput| home.saved(line).unwrap_err();

    let general: i64 = home.conn.query_row("SELECT id FROM categories WHERE scope = 'general' AND kind = 'expense' LIMIT 1", [], |r| r.get(0)).unwrap();
    assert_eq!(refused(&mut home, fuel_line(general, None, 1000, full(-1.0, -1))), "fuel_needs_vehicle");
    assert_eq!(refused(&mut home, fuel_line(fuel, None, 1000, full(-1.0, -1))), "vehicle_required");
    let garage = insert_category(&home.conn, "expense", "Garaż", None, "property").unwrap();
    assert_eq!(refused(&mut home, fuel_line(garage, Some(FLAT), 1000, partial(10.0))), "fuel_needs_vehicle");
    let income: i64 = home.conn.query_row("SELECT id FROM categories WHERE kind = 'income' LIMIT 1", [], |r| r.get(0)).unwrap();
    let sold = save_transaction(&mut home.conn, None, &input("income", "2026-03-01", vec![fuel_line(income, Some(CAR_A), 1000, Fuel { odometer: Some(5), ..Fuel::default() })]));
    assert_eq!(sold.unwrap_err(), "fuel_needs_vehicle");

    assert_eq!(refused(&mut home, fuel_line(service, Some(CAR_A), 1000, full(-1.0, -1))), "fuel_needs_fuel_category");
    assert_eq!(refused(&mut home, fuel_line(service, Some(CAR_A), 1000, Fuel { full: true, ..Fuel::default() })), "fuel_needs_fuel_category");
    for litres in [0.0, -5.0, 500.01, 10.005] {
        assert_eq!(refused(&mut home, fuel_line(fuel, Some(CAR_A), 1000, full(litres, -1))), "fuel_litres_invalid", "{litres}");
    }
    for km in [-1, 2_000_001] {
        assert_eq!(refused(&mut home, fuel_line(fuel, Some(CAR_A), 0, full(10.0, km))), "odometer_invalid", "{km}");
    }
    assert_eq!(refused(&mut home, fuel_line(fuel, Some(CAR_A), 0, Fuel { full: true, odometer: Some(10), ..Fuel::default() })), "full_tank_needs_litres");
    for amount in [0, -1000] {
        assert_eq!(refused(&mut home, fuel_line(fuel, Some(CAR_A), amount, partial(10.0))), "fuel_amount_positive");
        assert_eq!(refused(&mut home, fuel_line(service, Some(CAR_A), amount, Fuel { odometer: Some(10), ..Fuel::default() })), "fuel_amount_positive");
    }
    assert_eq!(home.conn.query_row("SELECT COUNT(*) FROM transactions", [], |r| r.get::<_, i64>(0)).unwrap(), 0);

    let zero = home.fill(CAR_A, "2026-03-01", 30000, full(500.0, 0));
    assert_eq!(home.stored(zero), (Some(500.0), Some(0), Some(1)));
    let top = home.saved(fuel_line(service, Some(CAR_A), 1000, Fuel { odometer: Some(2_000_000), ..Fuel::default() })).unwrap();
    assert_eq!(home.stored(home.line_of(top)), (None, Some(2_000_000), Some(0)));
    let plain = home.saved(fuel_line(service, Some(CAR_A), -500, Fuel::default())).unwrap();
    assert_eq!(home.stored(home.line_of(plain)), (None, None, Some(0)));
    home.fill(CAR_A, "2026-03-02", 1000, partial(0.01));
}

#[test]
fn an_edit_writes_given_fuel_fields_and_keeps_those_left_out() {
    let mut home = Home::new();
    let (fuel, service) = (home.fuel, home.service);
    let line = home.fill(CAR_A, "2026-03-01", 25000, full(40.5, 10000));
    let transaction: i64 = home.conn.query_row("SELECT transaction_id FROM transaction_lines WHERE id = ?1", params![line], |r| r.get(0)).unwrap();
    let edit = |home: &mut Home, line_input: LineInput| save_transaction(&mut home.conn, Some(transaction), &input("expense", "2026-03-01", vec![line_input]));

    let left_out = LineInput { id: Some(line), amount: 26000, category_id: Some(fuel), asset_id: Some(CAR_A), ..Default::default() };
    edit(&mut home, left_out.clone()).unwrap();
    assert_eq!(home.stored(line), (Some(40.5), Some(10000), Some(1)));

    let json = serde_json::json!({ "id": line, "amount": 26000, "category_id": fuel, "asset_id": CAR_A, "fuel_litres": 41.25, "odometer_km": null, "full_tank": false });
    let parsed: LineInput = serde_json::from_value(json).unwrap();
    edit(&mut home, parsed).unwrap();
    assert_eq!(home.stored(line), (Some(41.25), None, Some(0)));
    let missing: LineInput = serde_json::from_value(serde_json::json!({ "id": line, "amount": 26000, "category_id": fuel, "asset_id": CAR_A })).unwrap();
    assert!(missing.fuel_litres.is_none() && missing.odometer_km.is_none() && missing.full_tank.is_none());
    edit(&mut home, missing).unwrap();
    assert_eq!(home.stored(line), (Some(41.25), None, Some(0)));

    assert_eq!(edit(&mut home, LineInput { amount: 0, ..left_out.clone() }).unwrap_err(), "fuel_amount_positive");
    assert_eq!(edit(&mut home, LineInput { category_id: Some(service), ..left_out.clone() }).unwrap_err(), "fuel_needs_fuel_category");
    let general: i64 = home.conn.query_row("SELECT id FROM categories WHERE scope = 'general' AND kind = 'expense' LIMIT 1", [], |r| r.get(0)).unwrap();
    assert_eq!(edit(&mut home, LineInput { asset_id: None, category_id: Some(general), ..left_out.clone() }).unwrap_err(), "fuel_needs_vehicle");
    let cleared = LineInput { asset_id: None, category_id: Some(general), fuel_litres: Some(None), odometer_km: Some(None), full_tank: Some(false), ..left_out };
    edit(&mut home, cleared).unwrap();
    assert_eq!(home.stored(line), (None, None, Some(0)));
}

#[test]
fn recurring_templates_drop_the_fuel_fields() {
    let mut home = Home::new();
    let line = home.fill(CAR_A, "2026-03-01", 25000, full(40.0, 10000));
    let transaction: i64 = home.conn.query_row("SELECT transaction_id FROM transaction_lines WHERE id = ?1", params![line], |r| r.get(0)).unwrap();
    let template = input("expense", "2026-03-01", vec![fuel_line(home.fuel, Some(CAR_A), 25000, full(40.0, 10000))]);
    let json = serde_json::to_value(&template).unwrap();
    let mut keys: Vec<String> = json["lines"][0].as_object().unwrap().keys().cloned().collect();
    keys.sort();
    assert_eq!(keys, ["amount", "asset_id", "category_id", "increases_asset_value"]);
    let rule = crate::recurring::create(&home.conn, transaction, "monthly", 1, true, None).unwrap();
    let stored: String = home.conn.query_row("SELECT template FROM recurring_rules WHERE id = ?1", params![rule], |r| r.get(0)).unwrap();
    assert!(!stored.contains("fuel") && !stored.contains("odometer") && !stored.contains("full_tank"), "{stored}");
    let copy: TransactionInput = serde_json::from_str(&stored).unwrap();
    let id = save_transaction(&mut home.conn, None, &copy).unwrap();
    assert_eq!(home.stored(home.line_of(id)), (None, None, None));
}

#[test]
fn consumption_counts_partial_fills_into_the_segment_between_full_tanks() {
    let mut home = Home::new();
    home.fill(CAR_A, "2026-01-05", 20000, partial(30.0));
    let start = home.fill(CAR_A, "2026-02-01", 25000, full(40.0, 10000));
    home.fill(CAR_A, "2026-02-10", 12000, partial(20.0));
    let end = home.fill(CAR_A, "2026-02-20", 18000, full(30.0, 10800));
    let log = home.log(CAR_A, "2026-01", "2026-12");
    assert_eq!(log.segments.len(), 1);
    let segment = &log.segments[0];
    assert_eq!((segment.start_line_id, segment.end_line_id, segment.litres, segment.km, segment.skipped), (start, end, 50.0, 800, None));
    assert!(close(segment.consumption.unwrap(), 6.25));
    assert!(close(log.consumption.unwrap(), 6.25));
    assert_eq!(log.fills.len(), 4);
    assert_eq!(log.fills[0].date, "2026-01-05");
}

#[test]
fn a_full_tank_without_a_reading_extends_the_segment_and_a_fill_without_litres_skips_it() {
    let mut home = Home::new();
    home.fill(CAR_A, "2026-02-01", 25000, full(40.0, 10000));
    home.fill(CAR_A, "2026-02-10", 12000, Fuel { litres: Some(20.0), full: true, odometer: None });
    home.fill(CAR_A, "2026-02-20", 18000, full(30.0, 11000));
    home.fill(CAR_A, "2026-03-05", 9000, Fuel::default());
    home.fill(CAR_A, "2026-03-20", 20000, full(35.0, 11500));
    let log = home.log(CAR_A, "2026-01", "2026-12");
    let summary: Vec<(f64, i64, Option<&str>)> = log.segments.iter().map(|s| (s.litres, s.km, s.skipped)).collect();
    assert_eq!(summary, [(50.0, 1000, None), (35.0, 500, Some("missing_litres"))]);
    assert!(close(log.consumption.unwrap(), 5.0));
}

#[test]
fn the_average_is_weighted_by_km_and_limited_to_segments_ending_in_the_period() {
    let mut home = Home::new();
    home.fill(CAR_A, "2026-01-01", 25000, full(40.0, 10000));
    home.fill(CAR_A, "2026-01-31", 5000, full(10.0, 10100));
    home.fill(CAR_A, "2026-02-28", 30000, full(54.0, 11000));
    let log = home.log(CAR_A, "2026-01", "2026-02");
    let values: Vec<f64> = log.segments.iter().map(|s| s.consumption.unwrap()).collect();
    assert!(close(values[0], 10.0) && close(values[1], 6.0));
    assert_eq!((log.litres, log.km), (64.0, 1000));
    assert!(close(log.consumption.unwrap(), 6.4));
    let february = home.log(CAR_A, "2026-02", "2026-02");
    assert_eq!((february.segments.len(), february.litres, february.km), (1, 54.0, 900));
    assert_eq!(february.fills.len(), 1);
    let january_only_start = home.log(CAR_A, "2025-12", "2025-12");
    assert!(january_only_start.segments.is_empty() && january_only_start.consumption.is_none());
}

#[test]
fn one_full_fill_only_starts_a_segment() {
    let mut home = Home::new();
    home.fill(CAR_A, "2026-02-01", 25000, full(40.0, 10000));
    home.fill(CAR_A, "2026-02-10", 12000, partial(20.0));
    let log = home.log(CAR_A, "2026-01", "2026-12");
    assert!(log.segments.is_empty());
    assert_eq!((log.consumption, log.km), (None, 0));
}

#[test]
fn price_per_litre_is_weighted_by_litres_and_net_of_refunds() {
    let mut home = Home::new();
    let small = home.fill(CAR_A, "2026-02-01", 7000, partial(10.0));
    let big = home.fill(CAR_A, "2026-02-15", 30000, partial(50.0));
    let refunded_part = home.fill(CAR_A, "2026-03-01", 30000, partial(50.0));
    home.refund(refunded_part, 5000);
    let log = home.log(CAR_A, "2026-01", "2026-12");
    let prices: Vec<(i64, Option<i64>)> = log.fills.iter().map(|f| (f.line_id, f.price_per_litre)).collect();
    assert_eq!(prices, [(small, Some(700)), (big, Some(600)), (refunded_part, Some(500))]);
    let months: Vec<(String, f64, i64, i64)> = log.months.iter().map(|m| (m.month.clone(), m.litres, m.base_amount, m.price_per_litre)).collect();
    assert_eq!(months, [("2026-02".to_string(), 60.0, 37000, 617), ("2026-03".to_string(), 50.0, 25000, 500)]);
    assert_eq!(log.price_per_litre, Some(564));
}

#[test]
fn a_fully_refunded_fill_keeps_its_reading_and_litres_but_has_no_price() {
    let mut home = Home::new();
    home.fill(CAR_A, "2026-02-01", 25000, full(40.0, 10000));
    let refunded = home.fill(CAR_A, "2026-02-10", 12000, partial(20.0));
    let end = home.fill(CAR_A, "2026-02-20", 18000, full(30.0, 10800));
    let refunded_end = home.fill(CAR_A, "2026-03-20", 20000, full(40.0, 11600));
    home.refund(refunded, 12000);
    home.refund(refunded_end, 20000);
    let in_view: i64 = home.conn.query_row("SELECT COUNT(*) FROM line_values WHERE line_id IN (?1, ?2)", params![refunded, refunded_end], |r| r.get(0)).unwrap();
    assert_eq!(in_view, 0);

    let log = home.log(CAR_A, "2026-01", "2026-12");
    let summary: Vec<(i64, f64, i64, Option<&str>)> = log.segments.iter().map(|s| (s.end_line_id, s.litres, s.km, s.skipped)).collect();
    assert_eq!(summary, [(end, 50.0, 800, None), (refunded_end, 40.0, 800, None)]);
    assert!(close(log.consumption.unwrap(), 5.625));
    let refunded_fills: Vec<(Option<f64>, Option<i64>, Option<i64>)> =
        log.fills.iter().filter(|f| f.line_id == refunded || f.line_id == refunded_end).map(|f| (f.litres, f.base_amount, f.price_per_litre)).collect();
    assert_eq!(refunded_fills, [(Some(20.0), None, None), (Some(40.0), None, None)]);
    let litres_priced: f64 = log.months.iter().map(|m| m.litres).sum();
    assert_eq!(litres_priced, 70.0);
    assert_eq!(log.months.iter().map(|m| m.month.as_str()).collect::<Vec<_>>(), ["2026-02"]);
}

#[test]
fn a_lower_reading_is_marked_against_the_same_vehicle_only_and_skips_its_segments() {
    let mut home = Home::new();
    home.fill(CAR_B, "2026-01-15", 25000, full(40.0, 90000));
    home.fill(CAR_A, "2026-02-01", 25000, full(40.0, 0));
    let typo = home.fill(CAR_A, "2026-02-10", 25000, full(40.0, 1000));
    let wrong = home.fill(CAR_A, "2026-02-20", 25000, full(40.0, 100));
    let after = home.fill(CAR_A, "2026-03-01", 25000, full(40.0, 1600));
    let next = home.fill(CAR_A, "2026-03-15", 25000, full(30.0, 2100));
    let log = home.log(CAR_A, "2026-01", "2026-12");
    let lower: Vec<i64> = log.fills.iter().filter(|f| f.lower_reading).map(|f| f.line_id).collect();
    assert_eq!(lower, [wrong]);
    assert_eq!(log.lower_readings.iter().map(|r| (r.line_id, r.odometer_km)).collect::<Vec<_>>(), [(Some(wrong), 100)]);
    let summary: Vec<(i64, Option<&str>)> = log.segments.iter().map(|s| (s.end_line_id, s.skipped)).collect();
    assert_eq!(summary, [(typo, None), (wrong, Some("lower_reading")), (after, Some("lower_reading")), (next, None)]);
    assert_eq!(log.km, 1500);
    assert!(log.fills.iter().any(|f| f.odometer_km == Some(0) && !f.lower_reading));
    assert!(home.log(CAR_B, "2026-01", "2026-12").lower_readings.is_empty());
}

#[test]
fn a_done_reminder_reading_counts_for_lower_readings() {
    let mut home = Home::new();
    home.conn
        .execute(
            "INSERT INTO vehicle_reminders (asset_id, kind, title, due_odometer_km, done_at, done_odometer_km) VALUES (?1, 'oil_service', 'Oil', 15000, '2026-02-05', 15000)",
            params![CAR_A],
        )
        .unwrap();
    let below = home.fill(CAR_A, "2026-02-10", 25000, full(40.0, 14000));
    let log = home.log(CAR_A, "2026-01", "2026-12");
    assert_eq!(log.fills.iter().find(|f| f.line_id == below).unwrap().lower_reading, true);
}

#[test]
fn the_fuel_log_is_only_for_vehicles() {
    let home = Home::new();
    assert_eq!(query_fuel_log(&home.conn, FLAT, "2026-01", "2026-12").unwrap_err(), "invalid_asset_kind");
    assert_eq!(query_fuel_log(&home.conn, 99, "2026-01", "2026-12").unwrap_err(), "not_found");
    let empty = home.log(CAR_A, "2026-01", "2026-12");
    assert!(empty.fills.is_empty() && empty.segments.is_empty() && empty.consumption.is_none() && empty.price_per_litre.is_none());
}
