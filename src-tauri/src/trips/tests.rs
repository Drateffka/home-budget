use super::*;
use crate::db;

const TODAY: &str = "2026-12-21";

fn setup() -> Connection {
    let conn = db::open(std::path::Path::new(":memory:")).unwrap();
    db::seed_categories(&conn, "pl").unwrap();
    conn.execute_batch(
        "INSERT INTO accounts (id, name, type, currency, opening_balance, opening_date) VALUES (1, 'Main', 'current', 'PLN', 1000000, '2026-01-01');
         INSERT INTO exchange_rates (currency, date, rate) VALUES ('EUR', '2026-01-01', 4.25);",
    )
    .unwrap();
    conn
}

fn input(name: &str, start: Option<&str>, end: Option<&str>, people: i64) -> TripInput {
    TripInput {
        name: name.into(),
        destination: "Somewhere".into(),
        description: String::new(),
        start_date: start.map(String::from),
        end_date: end.map(String::from),
        people,
        participants: None,
    }
}

fn trip_category(conn: &Connection, name: &str) -> i64 {
    conn.query_row("SELECT id FROM categories WHERE scope = 'trip' AND name = ?1", params![name], |r| r.get(0)).unwrap()
}

fn linked(conn: &Connection, trip: i64, kind: &str, amount: i64, rate: f64) -> (i64, i64) {
    conn.execute(
        "INSERT INTO transactions (kind, date, description, account_id, amount, rate_to_base) VALUES (?1, '2026-05-12', 'Card', 1, ?2, ?3)",
        params![kind, amount, rate],
    )
    .unwrap();
    let transaction = conn.last_insert_rowid();
    conn.execute(
        "INSERT INTO transaction_lines (transaction_id, amount, category_id, trip_id) VALUES (?1, ?2, ?3, ?4)",
        params![transaction, amount, trip_category(conn, "Transport"), trip],
    )
    .unwrap();
    (transaction, conn.last_insert_rowid())
}

fn outside(conn: &Connection, trip: i64, amount: i64, currency: &str, rate: f64) -> i64 {
    conn.execute(
        "INSERT INTO trip_costs (trip_id, date, description, category_id, amount, currency, rate_to_base) VALUES (?1, '2026-05-13', 'Dinner', ?2, ?3, ?4, ?5)",
        params![trip, trip_category(conn, "Jedzenie"), amount, currency, rate],
    )
    .unwrap();
    conn.last_insert_rowid()
}

fn count(conn: &Connection, sql: &str) -> i64 {
    conn.query_row(sql, [], |r| r.get(0)).unwrap()
}

#[test]
fn a_trip_needs_a_name_ordered_dates_and_at_least_one_person() {
    let conn = setup();
    assert_eq!(insert_trip(&conn, &input("  ", None, None, 1)).unwrap_err(), "trip_name_required");
    assert_eq!(insert_trip(&conn, &input("Lisbon", Some("2026-05-17"), Some("2026-05-11"), 1)).unwrap_err(), "trip_dates_invalid");
    assert_eq!(insert_trip(&conn, &input("Lisbon", Some("2026-02-30"), None, 1)).unwrap_err(), "trip_dates_invalid");
    assert_eq!(insert_trip(&conn, &input("Lisbon", None, None, 0)).unwrap_err(), "trip_people_invalid");
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM trips"), 0);

    let id = insert_trip(&conn, &input(" Lisbon ", Some("2026-05-11"), Some(""), 4)).unwrap();
    let trip = query_trip(&conn, id).unwrap();
    assert_eq!((trip.name.as_str(), trip.start_date.as_deref(), trip.end_date.as_deref(), trip.people), ("Lisbon", Some("2026-05-11"), None, 4));
    assert_eq!((trip.days, trip.per_day), (None, None));

    assert_eq!(edit_trip(&conn, id, &input("Lisbon", Some("2026-05-11"), Some("2026-05-17"), 0)).unwrap_err(), "trip_people_invalid");
    edit_trip(&conn, id, &input("Lisbon 2026", Some("2026-05-11"), Some("2026-05-17"), 2)).unwrap();
    let trip = query_trip(&conn, id).unwrap();
    assert_eq!((trip.name.as_str(), trip.days, trip.people), ("Lisbon 2026", Some(7), 2));
    assert_eq!(edit_trip(&conn, 999, &input("X", None, None, 1)).unwrap_err(), "trip_not_found");
    assert_eq!(query_trip(&conn, 999).unwrap_err(), "trip_not_found");
}

#[test]
fn totals_add_linked_and_outside_costs_in_the_base_currency() {
    let conn = setup();
    let id = insert_trip(&conn, &input("Lisbon", Some("2026-05-11"), Some("2026-05-17"), 4)).unwrap();
    let empty = query_trip(&conn, id).unwrap();
    assert_eq!((empty.total, empty.per_person, empty.per_day), (0, 0, Some(0)));

    linked(&conn, id, "expense", 348_000, 1.0);
    linked(&conn, id, "expense", 10_000, 4.3);
    linked(&conn, id, "income", 5_000, 1.0);
    outside(&conn, id, 18_600, "EUR", 4.3);
    outside(&conn, id, 1, "EUR", 4.3);

    let trip = query_trip(&conn, id).unwrap();
    assert_eq!(trip.linked_total, 348_000 + 43_000 - 5_000);
    assert_eq!(trip.outside_total, 79_980 + 4);
    assert_eq!(trip.total, 386_000 + 79_984);
    assert_eq!(trip.per_person, 116_496);
    assert_eq!(trip.per_day, Some(66_569));
    assert_eq!((trip.linked_count, trip.outside_count), (3, 2));
}

#[test]
fn repayments_never_lower_the_trip_total_but_a_real_refund_does() {
    let conn = setup();
    let id = insert_trip(&conn, &input("Lisbon", None, None, 2)).unwrap();
    let (_, line) = linked(&conn, id, "expense", 40_000, 1.0);
    let (payment, _) = linked(&conn, id, "expense", 7_000, 1.0);
    conn.execute_batch(&format!(
        "INSERT INTO trip_participants (id, trip_id, name, is_me) VALUES (1, {id}, 'Me', 1), (2, {id}, 'Ana', 0);
         INSERT INTO trip_settlements (id, trip_id, from_participant, to_participant, date, amount, currency, rate_to_base, payment_transaction_id)
         VALUES (1, {id}, 2, 1, '2026-06-01', 15000, 'PLN', 1.0, NULL), (2, {id}, 1, 2, '2026-06-02', 7000, 'PLN', 1.0, {payment});
         INSERT INTO refunds (id, transaction_id, date, trip_settlement_id) SELECT 1, transaction_id, '2026-06-01', 1 FROM transaction_lines WHERE id = {line};
         INSERT INTO refund_lines (refund_id, line_id, amount) VALUES (1, {line}, 15000);"
    ))
    .unwrap();
    assert_eq!(query_trip(&conn, id).unwrap().total, 40_000);

    conn.execute_batch(&format!(
        "INSERT INTO refunds (id, transaction_id, date) SELECT 2, transaction_id, '2026-06-03' FROM transaction_lines WHERE id = {line};
         INSERT INTO refund_lines (refund_id, line_id, amount) VALUES (2, {line}, 5000);"
    ))
    .unwrap();
    assert_eq!(query_trip(&conn, id).unwrap().total, 35_000);
}

#[test]
fn outside_costs_leave_the_top_bar_net_worth_and_cash_unchanged() {
    let conn = setup();
    let id = insert_trip(&conn, &input("Lisbon", None, None, 1)).unwrap();
    let before = serde_json::to_value(crate::commands::summary(&conn, "2026-05").unwrap()).unwrap();
    let worth = crate::commands::net_worth(&conn, "2026-12-31").unwrap();
    outside(&conn, id, 50_000, "PLN", 1.0);
    assert_eq!(crate::commands::net_worth(&conn, "2026-12-31").unwrap(), worth);
    assert_eq!(serde_json::to_value(crate::commands::summary(&conn, "2026-05").unwrap()).unwrap(), before);
    assert_eq!(query_trip(&conn, id).unwrap().total, 50_000);
}

#[test]
fn the_list_shows_current_and_upcoming_trips_first_then_past_ones_newest_first() {
    let conn = setup();
    let past_old = insert_trip(&conn, &input("Old", Some("2025-07-01"), Some("2025-07-05"), 1)).unwrap();
    let past_new = insert_trip(&conn, &input("Recent", Some("2026-11-06"), Some("2026-11-09"), 2)).unwrap();
    let later = insert_trip(&conn, &input("Later", Some("2027-02-13"), Some("2027-02-20"), 4)).unwrap();
    let current = insert_trip(&conn, &input("Now", Some("2026-12-20"), Some("2026-12-23"), 1)).unwrap();
    let undated = insert_trip(&conn, &input("Someday", None, None, 1)).unwrap();
    let archived = insert_trip(&conn, &input("Gone", Some("2026-01-01"), Some("2026-01-02"), 1)).unwrap();
    archive_trip(&conn, archived, true).unwrap();
    outside(&conn, later, 10_001, "PLN", 1.0);

    let ids = |all: bool| query_trips(&conn, all, TODAY).unwrap().iter().map(|t| t.id).collect::<Vec<_>>();
    assert_eq!(ids(false), vec![current, later, undated, past_new, past_old]);
    assert_eq!(ids(true), vec![current, later, undated, past_new, archived, past_old]);
    let rows = query_trips(&conn, true, TODAY).unwrap();
    let row = rows.iter().find(|t| t.id == later).unwrap();
    assert_eq!((row.total, row.per_person, row.ended, row.archived), (10_001, 2_500, false, false));
    assert_eq!(row.per_person_day, Some(313));
    assert_eq!(rows.iter().find(|t| t.id == undated).unwrap().per_person_day, None);
    assert!(rows.iter().find(|t| t.id == archived).unwrap().archived);

    archive_trip(&conn, archived, false).unwrap();
    assert!(!query_trip(&conn, archived).unwrap().archived);
}

#[test]
fn deleting_a_trip_keeps_its_card_payments_and_removes_outside_costs_shares_and_repayments() {
    let mut conn = setup();
    let id = insert_trip(&conn, &input("Lisbon", None, None, 2)).unwrap();
    let other = insert_trip(&conn, &input("Vienna", None, None, 1)).unwrap();
    let (transaction, line) = linked(&conn, id, "expense", 40_000, 1.0);
    let cost = outside(&conn, id, 2_000, "PLN", 1.0);
    let kept = outside(&conn, other, 3_000, "PLN", 1.0);
    conn.execute_batch(&format!(
        "INSERT INTO trip_participants (id, trip_id, name, is_me) VALUES (1, {id}, 'Me', 1), (2, {id}, 'Ana', 0);
         INSERT INTO trip_cost_shares (line_id, participant_id) VALUES ({line}, 1);
         INSERT INTO trip_cost_shares (trip_cost_id, participant_id, amount) VALUES ({cost}, 2, 2000);
         INSERT INTO trip_settlements (trip_id, from_participant, to_participant, date, amount, currency, rate_to_base) VALUES ({id}, 2, 1, '2026-06-01', 100, 'PLN', 1.0);"
    ))
    .unwrap();
    let spent = serde_json::to_value(crate::commands::summary(&conn, "2026-05").unwrap()).unwrap();

    remove_trip(&mut conn, id).unwrap();
    assert_eq!(count(&conn, &format!("SELECT COUNT(*) FROM transactions WHERE id = {transaction}")), 1);
    assert_eq!(count(&conn, &format!("SELECT COUNT(*) FROM transaction_lines WHERE id = {line} AND trip_id IS NULL")), 1);
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM trip_cost_shares"), 0);
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM trip_settlements"), 0);
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM trip_participants"), 0);
    assert_eq!(count(&conn, &format!("SELECT id FROM trip_costs WHERE trip_id = {other}")), kept);
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM trip_costs"), 1);
    assert_eq!(serde_json::to_value(crate::commands::summary(&conn, "2026-05").unwrap()).unwrap(), spent);
    assert_eq!(remove_trip(&mut conn, id).unwrap_err(), "trip_not_found");
}

#[test]
fn trip_categories_stay_out_of_the_budget_and_cannot_be_booked_without_a_trip() {
    let mut conn = setup();
    let rows = crate::commands::budget_rows(&conn, "2026-05").unwrap();
    let scopes: Vec<String> = rows.iter().map(|r| serde_json::to_value(r).unwrap()["scope"].as_str().unwrap().to_string()).collect();
    assert!(scopes.iter().all(|s| s != "trip" && s != "trip_group"));
    let input = crate::commands::TransactionInput {
        kind: "expense".into(),
        date: "2026-05-12".into(),
        description: "Train".into(),
        account_id: 1,
        to_account_id: None,
        amount: 1_000,
        amount_to: None,
        lines: vec![crate::commands::LineInput { amount: 1_000, category_id: Some(trip_category(&conn, "Transport")), ..Default::default() }],
    };
    assert_eq!(crate::commands::save_transaction(&mut conn, None, &input).unwrap_err(), "trip_required");
    let group: i64 = conn.query_row("SELECT id FROM categories WHERE scope = 'trip_group'", [], |r| r.get(0)).unwrap();
    let grouped = crate::commands::TransactionInput {
        lines: vec![crate::commands::LineInput { amount: 1_000, category_id: Some(group), ..Default::default() }],
        ..input
    };
    assert_eq!(crate::commands::save_transaction(&mut conn, None, &grouped).unwrap_err(), "invalid_category");
}

fn category_json(conn: &Connection, id: i64) -> serde_json::Value {
    let all = serde_json::to_value(crate::commands::query_categories(conn).unwrap()).unwrap();
    all.as_array().unwrap().iter().find(|c| c["id"] == id).unwrap().clone()
}

#[test]
fn trip_categories_are_operating_expenses_without_plans() {
    let conn = setup();
    let parking = crate::commands::insert_category(&conn, "expense", " Parking ", Some("capital".into()), "trip").unwrap();
    let created = category_json(&conn, parking);
    assert_eq!((created["name"].as_str(), created["scope"].as_str(), created["expense_class"].as_str()), (Some("Parking"), Some("trip"), Some("operating")));
    assert_eq!(created["sort_order"], 6);
    assert_eq!(crate::commands::insert_category(&conn, "income", "Refund", None, "trip").unwrap_err(), "invalid_category");
    assert_eq!(crate::commands::insert_category(&conn, "expense", "Group", None, "trip_group").unwrap_err(), "invalid_category");
    crate::commands::change_category(&conn, parking, "Parkings", Some("capital".into())).unwrap();
    assert_eq!(category_json(&conn, parking)["expense_class"], "operating");
    let group: i64 = conn.query_row("SELECT id FROM categories WHERE scope = 'trip_group'", [], |r| r.get(0)).unwrap();
    crate::commands::change_category(&conn, group, "Wyjazdy", Some("capital".into())).unwrap();
    assert_eq!(category_json(&conn, group)["expense_class"], serde_json::Value::Null);
    assert_eq!(crate::commands::archive_category(&conn, group, true).unwrap_err(), "category_group_locked");
    assert_eq!(crate::commands::write_budget_in(&conn, "2026-05", parking, Some(100)).unwrap_err(), "invalid_category");
}

#[test]
fn outside_costs_count_as_use_block_delete_and_move_with_a_merge() {
    let mut conn = setup();
    let trip = insert_trip(&conn, &input("Lisbon", None, None, 2)).unwrap();
    let food = trip_category(&conn, "Jedzenie");
    let other = trip_category(&conn, "Inne");
    let general: i64 = conn.query_row("SELECT id FROM categories WHERE scope = 'general' AND kind = 'expense' ORDER BY id LIMIT 1", [], |r| r.get(0)).unwrap();
    outside(&conn, trip, 1_000, "PLN", 1.0);
    outside(&conn, trip, 2_000, "PLN", 1.0);
    linked(&conn, trip, "expense", 3_000, 1.0);
    assert_eq!(category_json(&conn, food)["usage"], 2);
    assert_eq!(crate::commands::remove_category(&mut conn, food).unwrap_err(), "category_in_use");

    assert_eq!(crate::commands::merge(&mut conn, food, general).unwrap_err(), "merge_scope_mismatch");
    assert_eq!(crate::commands::merge(&mut conn, general, food).unwrap_err(), "merge_scope_mismatch");
    let group: i64 = conn.query_row("SELECT id FROM categories WHERE scope = 'trip_group'", [], |r| r.get(0)).unwrap();
    assert_eq!(crate::commands::merge(&mut conn, food, group).unwrap_err(), "merge_scope_mismatch");
    let before = query_trip(&conn, trip).unwrap().total;
    crate::commands::merge(&mut conn, food, other).unwrap();
    assert_eq!(count(&conn, &format!("SELECT COUNT(*) FROM trip_costs WHERE category_id = {other}")), 2);
    assert_eq!(category_json(&conn, food)["usage"], 0);
    assert_eq!(category_json(&conn, food)["archived"], true);
    assert_eq!(category_json(&conn, other)["usage"], 2);
    assert_eq!(query_trip(&conn, trip).unwrap().total, before);
    crate::commands::remove_category(&mut conn, food).unwrap();
}
