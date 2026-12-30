use super::detail::query_vehicle_detail;
use super::fuel_tests::{CAR_A, CAR_B, FLAT, Fuel, Home, close, full, fuel_line, input, partial};
use super::*;
use crate::commands::{LineInput, insert_category, save_transaction};

fn add(home: &mut Home, kind: &str, date: &str, category_id: i64, asset_id: i64, amount: i64, odometer: Option<i64>) -> i64 {
    let line = fuel_line(category_id, Some(asset_id), amount, Fuel { odometer, ..Fuel::default() });
    let line = LineInput { fuel_litres: None, full_tank: None, ..line };
    let id = save_transaction(&mut home.conn, None, &input(kind, date, vec![line])).unwrap();
    home.line_of(id)
}

#[test]
fn the_matrix_keeps_operating_costs_by_category_and_lists_capital_and_income_apart() {
    let mut home = Home::new();
    let (fuel, service) = (home.fuel, home.service);
    let insurance = insert_category(&home.conn, "expense", "Ubezpieczenie OC", None, "vehicle").unwrap();
    let purchase = insert_category(&home.conn, "expense", "Zakup auta", Some("capital".into()), "vehicle").unwrap();
    let parts = insert_category(&home.conn, "income", "Sprzedaż części", None, "general").unwrap();

    home.fill(CAR_A, "2025-06-20", 25000, full(40.0, 10000));
    let repair = add(&mut home, "expense", "2025-08-10", service, CAR_A, 50000, Some(12000));
    home.refund(repair, 5000);
    add(&mut home, "expense", "2025-09-05", insurance, CAR_A, 120000, None);
    home.fill(CAR_A, "2026-02-10", 18000, full(30.0, 16000));
    home.fill(CAR_A, "2026-06-30", 12000, partial(20.0));
    add(&mut home, "expense", "2026-03-01", purchase, CAR_A, 3000000, None);
    add(&mut home, "income", "2026-04-01", parts, CAR_A, 20000, None);
    add(&mut home, "expense", "2026-07-05", service, CAR_A, 10000, Some(18000));
    add(&mut home, "expense", "2026-01-15", insurance, CAR_B, 90000, None);

    let detail = query_vehicle_detail(&home.conn, CAR_A, "2026-06", "2099-12-31").unwrap();
    assert_eq!((detail.months.first().unwrap().as_str(), detail.months.last().unwrap().as_str(), detail.months.len()), ("2025-07", "2026-06", 12));
    let rows: Vec<(i64, i64)> = detail.rows.iter().map(|r| (r.category_id, r.total)).collect();
    assert_eq!(rows, [(insurance, 120000), (service, 45000), (fuel, 30000)]);
    assert_eq!(detail.rows[2].values[7], 18000);
    assert_eq!(detail.rows[2].values[11], 12000);
    assert_eq!(detail.costs, [0, 45000, 120000, 0, 0, 0, 0, 18000, 0, 0, 0, 12000]);
    assert_eq!((detail.total_costs, detail.average_costs, detail.avg_months), (195000, 16250, 12));
    assert_eq!(detail.capital_lines.iter().map(|l| (l.category.as_str(), l.amount)).collect::<Vec<_>>(), [("Zakup auta", 3000000)]);
    assert_eq!(detail.total_capital, 3000000);
    assert_eq!(detail.income_lines.iter().map(|l| (l.date.as_str(), l.amount)).collect::<Vec<_>>(), [("2026-04-01", 20000)]);
    assert_eq!((detail.income[9], detail.total_income), (20000, 20000));

    assert_eq!((detail.distance.start.as_ref().unwrap().odometer_km, detail.distance.end.as_ref().unwrap().odometer_km, detail.distance.km), (10000, 16000, Some(6000)));
    assert!(close(detail.cost_per_km.unwrap(), 32.5));
    assert_eq!(detail.fuel.segments.len(), 1);
    assert_eq!(detail.fuel.fills.iter().map(|f| f.date.as_str()).collect::<Vec<_>>(), ["2026-02-10", "2026-06-30"]);
    assert!(close(detail.fuel.consumption.unwrap(), 0.5));
}

#[test]
fn km_come_from_the_first_reading_in_the_period_when_none_is_before_it() {
    let mut home = Home::new();
    let service = home.service;
    home.fill(CAR_B, "2026-02-10", 10000, full(40.0, 5000));
    let empty = query_vehicle_detail(&home.conn, CAR_B, "2026-06", "2099-12-31").unwrap();
    assert_eq!((empty.distance.km, empty.cost_per_km), (None, None));
    assert_eq!(empty.total_costs, 10000);

    let refunded = add(&mut home, "expense", "2026-05-03", service, CAR_B, 30000, Some(5600));
    home.refund(refunded, 30000);
    let detail = query_vehicle_detail(&home.conn, CAR_B, "2026-06", "2099-12-31").unwrap();
    assert_eq!((detail.distance.km, detail.total_costs), (Some(600), 10000));
    assert_eq!(detail.distance.end.as_ref().unwrap().line_id, Some(refunded));
    assert!(close(detail.cost_per_km.unwrap(), 10000.0 / 600.0));

    home.conn
        .execute(
            "INSERT INTO vehicle_reminders (asset_id, kind, title, due_odometer_km, done_at, done_odometer_km) VALUES (?1, 'tyres', 'Tyres', 6000, '2026-06-20', 6000)",
            params![CAR_B],
        )
        .unwrap();
    let with_reminder = query_vehicle_detail(&home.conn, CAR_B, "2026-06", "2099-12-31").unwrap();
    assert_eq!(with_reminder.distance.km, Some(1000));
    assert!(with_reminder.distance.end.as_ref().unwrap().reminder_id.is_some());

    let later = query_vehicle_detail(&home.conn, CAR_B, "2027-03", "2099-12-31").unwrap();
    assert_eq!((later.distance.km, later.cost_per_km, later.total_costs), (Some(1000), Some(0.0), 0));
    let before_any = query_vehicle_detail(&home.conn, CAR_B, "2025-12", "2099-12-31").unwrap();
    assert_eq!((before_any.distance.start.clone(), before_any.distance.km), (None, None));
}

#[test]
fn the_same_reading_at_both_ends_or_a_lower_end_gives_no_cost_per_km() {
    let mut home = Home::new();
    home.fill(CAR_A, "2025-12-10", 10000, full(40.0, 8000));
    let same = query_vehicle_detail(&home.conn, CAR_A, "2026-12", "2099-12-31").unwrap();
    assert_eq!((same.distance.km, same.cost_per_km), (None, None));
    home.fill(CAR_A, "2026-03-10", 10000, full(40.0, 7000));
    let lower = query_vehicle_detail(&home.conn, CAR_A, "2026-12", "2099-12-31").unwrap();
    assert_eq!((lower.distance.km, lower.cost_per_km), (Some(-1000), None));
}

#[test]
fn the_vehicle_page_is_only_for_vehicles() {
    let home = Home::new();
    assert_eq!(query_vehicle_detail(&home.conn, FLAT, "2026-06", "2099-12-31").unwrap_err(), "invalid_asset_kind");
    assert_eq!(query_vehicle_detail(&home.conn, 99, "2026-06", "2099-12-31").unwrap_err(), "not_found");
}

#[test]
fn the_monthly_average_starts_at_the_purchase_or_the_first_line() {
    let mut home = Home::new();
    let service = home.service;
    home.conn.execute("UPDATE assets SET purchase_date = '2026-04-20' WHERE id = ?1", params![CAR_A]).unwrap();
    add(&mut home, "expense", "2026-05-02", service, CAR_A, 90000, None);
    let bought = query_vehicle_detail(&home.conn, CAR_A, "2026-06", "2099-12-31").unwrap();
    assert_eq!((bought.total_costs, bought.avg_months, bought.average_costs), (90000, 3, 30000));
    assert_eq!(query_vehicle_detail(&home.conn, CAR_A, "2027-12", "2099-12-31").unwrap().avg_months, 12);
    assert_eq!(query_vehicle_detail(&home.conn, CAR_A, "2026-02", "2099-12-31").unwrap().avg_months, 0);

    add(&mut home, "expense", "2026-02-14", service, CAR_B, 40000, None);
    let first_line = query_vehicle_detail(&home.conn, CAR_B, "2026-06", "2099-12-31").unwrap();
    assert_eq!((first_line.avg_months, first_line.average_costs), (5, 8000));
    let unused = query_vehicle_detail(&home.conn, 1, "2025-01", "2099-12-31").unwrap();
    assert_eq!((unused.avg_months, unused.average_costs), (0, 0));
}

#[test]
fn counted_months_keep_only_started_months_between_purchase_and_sale() {
    use super::detail::counted_months;
    assert_eq!(counted_months(None, None, "2025-01", "2025-12", "2026-12"), 12);
    assert_eq!(counted_months(None, None, "2026-01", "2026-12", "2026-05"), 5);
    assert_eq!(counted_months(None, None, "2026-01", "2026-12", "2025-12"), 0);
    assert_eq!(counted_months(Some("2025-04"), None, "2025-01", "2025-12", "2026-12"), 9);
    assert_eq!(counted_months(None, Some("2025-06"), "2025-01", "2025-12", "2026-12"), 6);
    assert_eq!(counted_months(Some("2025-04"), Some("2025-06"), "2025-01", "2025-12", "2026-12"), 3);
    assert_eq!(counted_months(Some("2026-04"), None, "2026-01", "2026-12", "2026-05"), 2);
    assert_eq!(counted_months(Some("2027-01"), None, "2026-01", "2026-12", "2027-05"), 0);
    assert_eq!(counted_months(None, Some("2024-12"), "2025-01", "2025-12", "2026-12"), 0);
}

#[test]
fn the_vehicle_average_counts_months_from_purchase_to_sale_up_to_today() {
    let mut home = Home::new();
    let service = home.service;
    home.conn.execute("UPDATE assets SET purchase_date = '2025-04-20' WHERE id = ?1", params![CAR_A]).unwrap();
    add(&mut home, "expense", "2025-05-02", service, CAR_A, 90000, None);
    let bought = query_vehicle_detail(&home.conn, CAR_A, "2025-12", "2026-12-26").unwrap();
    assert_eq!((bought.avg_months, bought.average_costs, bought.active_from.as_deref(), bought.active_to.as_deref()), (9, 10000, Some("2025-04"), None));
    let this_year = query_vehicle_detail(&home.conn, CAR_A, "2025-12", "2025-07-15").unwrap();
    assert_eq!((this_year.avg_months, this_year.average_costs), (4, 22500));

    add(&mut home, "expense", "2025-02-10", service, CAR_B, 60000, None);
    home.conn.execute("UPDATE assets SET archived_at = '2025-06-15 10:00:00' WHERE id = ?1", params![CAR_B]).unwrap();
    let sold = query_vehicle_detail(&home.conn, CAR_B, "2025-12", "2026-12-26").unwrap();
    assert_eq!((sold.avg_months, sold.average_costs, sold.active_from.as_deref(), sold.active_to.as_deref()), (5, 12000, Some("2025-02"), Some("2025-06")));
    let future = query_vehicle_detail(&home.conn, CAR_A, "2027-12", "2026-12-26").unwrap();
    assert_eq!((future.avg_months, future.average_costs), (0, 0));
}
