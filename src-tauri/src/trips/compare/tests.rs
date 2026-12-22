use super::*;
use crate::db;
use crate::trips::{TripInput, insert_trip};

const TODAY: &str = "2026-12-21";

fn setup() -> Connection {
    let conn = db::open(std::path::Path::new(":memory:")).unwrap();
    db::seed_categories(&conn, "pl").unwrap();
    conn.execute_batch("INSERT INTO accounts (id, name, type, currency, opening_balance, opening_date) VALUES (1, 'Main', 'current', 'PLN', 1000000, '2026-01-01');").unwrap();
    conn
}

fn trip(conn: &Connection, name: &str, start: &str, end: &str, people: i64) -> i64 {
    let input = TripInput {
        name: name.into(),
        destination: String::new(),
        description: String::new(),
        start_date: Some(start.into()),
        end_date: Some(end.into()),
        people,
        participants: None,
    };
    insert_trip(conn, &input).unwrap()
}

fn category(conn: &Connection, name: &str) -> i64 {
    conn.query_row("SELECT id FROM categories WHERE scope = 'trip' AND name = ?1", params![name], |r| r.get(0)).unwrap()
}

fn outside(conn: &Connection, trip: i64, name: &str, amount: i64) {
    conn.execute(
        "INSERT INTO trip_costs (trip_id, date, category_id, amount, currency, rate_to_base) VALUES (?1, '2026-05-13', ?2, ?3, 'PLN', 1.0)",
        params![trip, category(conn, name), amount],
    )
    .unwrap();
}

fn linked(conn: &Connection, trip: i64, name: &str, amount: i64) {
    conn.execute("INSERT INTO transactions (kind, date, description, account_id, amount, rate_to_base) VALUES ('expense', '2026-05-12', 'Card', 1, ?1, 1.0)", params![amount]).unwrap();
    let transaction = conn.last_insert_rowid();
    conn.execute(
        "INSERT INTO transaction_lines (transaction_id, amount, category_id, trip_id) VALUES (?1, ?2, ?3, ?4)",
        params![transaction, amount, category(conn, name), trip],
    )
    .unwrap();
}

#[test]
fn the_comparison_needs_two_to_five_different_trips() {
    let conn = setup();
    let ids: Vec<i64> = (0..6).map(|i| trip(&conn, &format!("Trip {i}"), "2026-05-10", "2026-05-12", 1)).collect();
    assert_eq!(compare(&conn, &ids[..1], TODAY).unwrap_err(), "compare_count");
    assert_eq!(compare(&conn, &[ids[0], ids[0]], TODAY).unwrap_err(), "compare_count");
    assert_eq!(compare(&conn, &ids, TODAY).unwrap_err(), "compare_count");
    assert_eq!(compare(&conn, &ids[..5], TODAY).unwrap().trips.len(), 5);
    assert_eq!(compare(&conn, &[ids[0], 999], TODAY).unwrap_err(), "trip_not_found");
}

#[test]
fn each_trip_has_its_totals_and_the_categories_are_the_union() {
    let conn = setup();
    let lisbon = trip(&conn, "Lisbon", "2026-05-11", "2026-05-17", 4);
    let lakes = trip(&conn, "Lakes", "2026-07-18", "2026-07-25", 3);
    linked(&conn, lisbon, "Transport", 368_600);
    outside(&conn, lisbon, "Jedzenie", 119_500);
    outside(&conn, lakes, "Noclegi", 360_000);
    let found = compare(&conn, &[lisbon, lakes], TODAY).unwrap();
    let first = &found.trips[0];
    assert_eq!((first.days, first.people, first.total, first.per_person, first.per_day, first.per_person_day), (Some(7), 4, 488_100, 122_025, Some(69_729), Some(17_432)));
    assert_eq!((first.outside_total, found.trips[1].outside_total), (119_500, 360_000));
    let rows: Vec<(&str, Vec<Option<i64>>)> = found.categories.iter().map(|c| (c.name.as_str(), c.amounts.clone())).collect();
    assert_eq!(rows, vec![("Transport", vec![Some(368_600), None]), ("Noclegi", vec![None, Some(360_000)]), ("Jedzenie", vec![Some(119_500), None])]);
}

#[test]
fn the_lowest_value_is_marked_only_among_ended_trips() {
    let conn = setup();
    let lisbon = trip(&conn, "Lisbon", "2026-05-11", "2026-05-17", 4);
    let lakes = trip(&conn, "Lakes", "2026-07-18", "2026-07-25", 3);
    let alps = trip(&conn, "Alps", "2027-02-13", "2027-02-20", 4);
    outside(&conn, lisbon, "Noclegi", 1_168_000);
    outside(&conn, lakes, "Noclegi", 684_000);
    outside(&conn, alps, "Noclegi", 100_000);
    let found = compare(&conn, &[lisbon, lakes, alps], TODAY).unwrap();
    assert!(!found.trips[2].ended);
    assert_eq!((found.lowest_per_person, found.lowest_per_person_day), (Some(lakes), Some(lakes)));
    let one_ended = compare(&conn, &[lisbon, alps], TODAY).unwrap();
    assert_eq!((one_ended.lowest_per_person, one_ended.lowest_per_person_day), (None, None));
}

#[test]
fn a_trip_without_dates_has_no_daily_values_and_is_never_marked() {
    let conn = setup();
    let dated = trip(&conn, "Dated", "2026-05-11", "2026-05-12", 1);
    let other = trip(&conn, "Other", "2026-06-11", "2026-06-12", 1);
    let open = insert_trip(&conn, &TripInput { name: "Open".into(), destination: String::new(), description: String::new(), start_date: None, end_date: None, people: 2, participants: None }).unwrap();
    outside(&conn, dated, "Inne", 1_000);
    outside(&conn, other, "Inne", 3_000);
    outside(&conn, open, "Inne", 100);
    let found = compare(&conn, &[dated, other, open], TODAY).unwrap();
    assert_eq!((found.trips[2].per_day, found.trips[2].per_person_day, found.trips[2].ended), (None, None, false));
    assert_eq!((found.lowest_per_person, found.lowest_per_person_day), (Some(dated), Some(dated)));
}
