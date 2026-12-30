use super::comparison::query_comparison;
use super::detail::query_vehicle_detail;
use super::fuel_tests::{CAR_A, CAR_B, Fuel, Home, close, full, fuel_line, input, partial};
use super::*;
use crate::commands::{LineInput, insert_category, save_transaction};

fn cost(home: &mut Home, date: &str, category_id: i64, asset_id: i64, amount: i64, odometer: Option<i64>) {
    let line = LineInput { fuel_litres: None, full_tank: None, ..fuel_line(category_id, Some(asset_id), amount, Fuel { odometer, ..Fuel::default() }) };
    save_transaction(&mut home.conn, None, &input("expense", date, vec![line])).unwrap();
}

fn two_cars() -> Home {
    let mut home = Home::new();
    let service = home.service;
    let purchase = insert_category(&home.conn, "expense", "Zakup auta", Some("capital".into()), "vehicle").unwrap();
    home.fill(CAR_A, "2025-12-20", 25000, full(40.0, 10000));
    home.fill(CAR_A, "2026-02-10", 30000, full(50.0, 11000));
    home.fill(CAR_A, "2026-03-10", 6000, partial(10.0));
    cost(&mut home, "2026-03-15", service, CAR_A, 60000, None);
    home.fill(CAR_A, "2026-04-05", 24000, full(30.0, 11800));
    cost(&mut home, "2026-05-01", purchase, CAR_A, 4000000, None);
    home.fill(CAR_A, "2026-07-01", 30000, full(40.0, 12500));
    home.fill(CAR_B, "2026-02-01", 12000, partial(20.0));
    cost(&mut home, "2026-03-01", service, CAR_B, 18000, None);
    home.conn.execute("INSERT INTO assets (id, kind, role, name, currency) VALUES (4, 'vehicle', 'vehicle', 'Old car', 'PLN')", []).unwrap();
    cost(&mut home, "2026-02-01", service, 4, 5000, Some(90000));
    home.conn.execute("UPDATE assets SET archived_at = '2026-03-01' WHERE id = 4", []).unwrap();
    home
}

#[test]
fn each_active_vehicle_gets_its_own_figures() {
    let home = two_cars();
    let rows = query_comparison(&home.conn, "2026-01", "2026-06", "2099-12-31").unwrap();
    assert_eq!(rows.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["Car A", "Car B"]);
    let (a, b) = (&rows[0], &rows[1]);
    assert_eq!((a.total_costs, a.average_monthly_cost, a.avg_months, a.km, a.litres), (120000, 20000, 6, Some(1800), 90.0));
    assert_eq!((a.fuel_costs, b.fuel_costs), (60000, 12000));
    assert!(close(a.cost_per_km.unwrap(), 120000.0 / 1800.0));
    assert!(close(a.consumption.unwrap(), 90.0 / 1800.0 * 100.0));
    assert_eq!((b.total_costs, b.average_monthly_cost, b.avg_months, b.km, b.cost_per_km, b.consumption, b.litres), (30000, 6000, 5, None, None, None, 0.0));
}

#[test]
fn the_period_limits_match_the_vehicle_page() {
    let home = two_cars();
    for car in [CAR_A, CAR_B] {
        let detail = query_vehicle_detail(&home.conn, car, "2026-06", "2099-12-31").unwrap();
        let row = query_comparison(&home.conn, "2025-07", "2026-06", "2099-12-31").unwrap().into_iter().find(|r| r.asset_id == car).unwrap();
        assert_eq!((row.total_costs, row.average_monthly_cost, row.avg_months, row.km, row.cost_per_km), (detail.total_costs, detail.average_costs, detail.avg_months, detail.distance.km, detail.cost_per_km));
        assert_eq!((row.litres, row.consumption), (detail.fuel.litres, detail.fuel.consumption));
    }
    let short = query_comparison(&home.conn, "2026-03", "2026-04", "2099-12-31").unwrap();
    let a = &short[0];
    assert_eq!((a.total_costs, a.average_monthly_cost, a.km, a.litres), (90000, 45000, Some(800), 40.0));
    assert!(close(a.consumption.unwrap(), 5.0));
}

#[test]
fn the_period_must_be_valid_months_in_order() {
    let home = two_cars();
    for (from, to) in [("2026-06", "2026-01"), ("2026-13", "2026-12"), ("2026", "2026-02"), ("", "")] {
        assert_eq!(query_comparison(&home.conn, from, to, "2099-12-31").unwrap_err(), "invalid_period", "{from} {to}");
    }
    assert_eq!(query_comparison(&home.conn, "2026-02", "2026-02", "2099-12-31").unwrap()[0].total_costs, 30000);
}

#[test]
fn a_car_bought_within_the_period_is_averaged_over_its_own_months() {
    let mut home = Home::new();
    let service = home.service;
    home.conn.execute("UPDATE assets SET purchase_date = '2026-04-20' WHERE id = ?1", params![CAR_A]).unwrap();
    cost(&mut home, "2026-04-25", service, CAR_A, 30000, None);
    cost(&mut home, "2026-06-10", service, CAR_A, 60000, None);
    cost(&mut home, "2026-03-01", service, CAR_B, 12000, None);
    let rows = query_comparison(&home.conn, "2026-01", "2026-06", "2099-12-31").unwrap();
    let figures: Vec<(i64, i64, i64)> = rows.iter().map(|r| (r.total_costs, r.avg_months, r.average_monthly_cost)).collect();
    assert_eq!(figures, [(90000, 3, 30000), (12000, 4, 3000)]);
    let detail = query_vehicle_detail(&home.conn, CAR_A, "2026-06", "2099-12-31").unwrap();
    assert_eq!((detail.avg_months, detail.average_costs), (3, 30000));
    let before_purchase = query_comparison(&home.conn, "2026-01", "2026-02", "2099-12-31").unwrap();
    assert_eq!((before_purchase[0].avg_months, before_purchase[0].average_monthly_cost), (0, 0));
    let later = query_comparison(&home.conn, "2026-05", "2026-06", "2099-12-31").unwrap();
    assert_eq!((later[0].avg_months, later[0].average_monthly_cost, later[1].avg_months), (2, 30000, 2));
}
