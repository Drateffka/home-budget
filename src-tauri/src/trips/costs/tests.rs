use super::*;
use crate::trips::{TripInput, insert_trip, query_trip};

fn setup() -> (Connection, i64) {
    let conn = db::open(std::path::Path::new(":memory:")).unwrap();
    db::seed_categories(&conn, "pl").unwrap();
    conn.execute_batch(
        "INSERT INTO accounts (id, name, type, currency, opening_balance, opening_date) VALUES (1, 'Main', 'current', 'PLN', 1000000, '2026-01-01');
         INSERT INTO exchange_rates (currency, date, rate) VALUES ('EUR', '2026-01-01', 4.25), ('EUR', '2026-05-10', 4.3);",
    )
    .unwrap();
    let trip = TripInput { name: "Lisbon".into(), destination: String::new(), description: String::new(), start_date: None, end_date: None, people: 4, participants: None };
    let id = insert_trip(&conn, &trip).unwrap();
    (conn, id)
}

fn category(conn: &Connection, scope: &str, name: &str) -> i64 {
    conn.query_row("SELECT id FROM categories WHERE scope = ?1 AND name = ?2", params![scope, name], |r| r.get(0)).unwrap()
}

fn cost(food: i64, trip_id: i64, amount: i64, currency: &str, date: &str) -> TripCostInput {
    TripCostInput {
        trip_id,
        date: date.into(),
        description: " Dinner ".into(),
        category_id: Some(food),
        amount,
        currency: currency.into(),
        paid_by: None,
        split: None,
        lines: Vec::new(),
    }
}

fn participants_for(conn: &Connection, trip: i64) -> [i64; 3] {
    conn.execute_batch(&format!(
        "INSERT INTO trip_participants (id, trip_id, name, is_me, sort_order) VALUES (11, {trip}, 'Me', 1, 0), (12, {trip}, 'Ana', 0, 1), (13, {trip}, 'Kai', 0, 2);"
    ))
    .unwrap();
    [11, 12, 13]
}

fn share(participant_id: i64, amount: Option<i64>) -> ShareInput {
    ShareInput { participant_id, amount }
}

fn stored_rate(conn: &Connection, id: i64) -> f64 {
    conn.query_row("SELECT rate_to_base FROM trip_costs WHERE id = ?1", params![id], |r| r.get(0)).unwrap()
}

#[test]
fn an_outside_cost_takes_the_rate_of_its_date_and_counts_only_in_the_trip() {
    let (mut conn, trip) = setup();
    let food = category(&conn, "trip", "Jedzenie");
    let before = serde_json::to_value(crate::commands::summary(&conn, "2026-05").unwrap()).unwrap();
    let worth = crate::commands::net_worth(&conn, "2026-12-31").unwrap();
    let id = insert_cost(&mut conn, &cost(food, trip, 18_600, "EUR", "2026-05-13")).unwrap();
    assert_eq!(stored_rate(&conn, id), 4.3);
    let early = insert_cost(&mut conn, &cost(food, trip, 1_000, "EUR", "2026-03-01")).unwrap();
    assert_eq!(stored_rate(&conn, early), 4.25);
    let home = insert_cost(&mut conn, &cost(food, trip, 2_000, "PLN", "2026-05-14")).unwrap();
    assert_eq!(stored_rate(&conn, home), 1.0);
    assert_eq!(serde_json::to_value(crate::commands::summary(&conn, "2026-05").unwrap()).unwrap(), before);
    assert_eq!(crate::commands::net_worth(&conn, "2026-12-31").unwrap(), worth);

    let detail = query_trip(&conn, trip).unwrap();
    assert_eq!((detail.outside_total, detail.outside_count), (79_980 + 4_250 + 2_000, 3));
    let rows = trips_rows(&conn, trip);
    assert_eq!(rows.iter().map(|c| (c.id, c.amount, c.base_amount)).collect::<Vec<_>>(), vec![(early, 1_000, 4_250), (id, 18_600, 79_980), (home, 2_000, 2_000)]);
    assert_eq!((rows[1].kind, rows[1].description.as_str(), rows[1].currency.as_str(), rows[1].category_name.as_deref()), ("outside", "Dinner", "EUR", Some("Jedzenie")));
}

fn trips_rows(conn: &Connection, trip: i64) -> Vec<TripCost> {
    trip_costs(conn, trip).unwrap()
}

#[test]
fn a_cost_needs_a_date_a_positive_amount_a_trip_category_a_known_currency_and_a_rate() {
    let (mut conn, trip) = setup();
    let food = category(&conn, "trip", "Jedzenie");
    let base = cost(food, trip, 1_000, "PLN", "2026-05-13");
    let general = category(&conn, "general", "Jedzenie");
    let group: i64 = conn.query_row("SELECT id FROM categories WHERE scope = 'trip_group'", [], |r| r.get(0)).unwrap();
    let cases = [
        (TripCostInput { trip_id: 999, ..base.clone() }, "trip_not_found"),
        (TripCostInput { date: "2026-02-30".into(), ..base.clone() }, "invalid_date"),
        (TripCostInput { amount: 0, ..base.clone() }, "trip_cost_amount_positive"),
        (TripCostInput { category_id: None, ..base.clone() }, "trip_category_required"),
        (TripCostInput { category_id: Some(general), ..base.clone() }, "trip_category_required"),
        (TripCostInput { category_id: Some(group), ..base.clone() }, "trip_category_required"),
        (TripCostInput { currency: "XYZ".into(), ..base.clone() }, "unknown_currency"),
        (TripCostInput { currency: "USD".into(), ..base.clone() }, "missing_rate"),
        (TripCostInput { paid_by: Some(99), ..base.clone() }, "invalid_participant"),
    ];
    for (input, code) in cases {
        assert_eq!(insert_cost(&mut conn, &input).unwrap_err(), code);
    }
    let archived = category(&conn, "trip", "Inne");
    crate::commands::archive_category(&conn, archived, true).unwrap();
    assert_eq!(insert_cost(&mut conn, &TripCostInput { category_id: Some(archived), ..base }).unwrap_err(), "trip_category_required");
    assert_eq!(conn.query_row("SELECT COUNT(*) FROM trip_costs", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
}

#[test]
fn editing_keeps_the_rate_unless_the_date_or_currency_changes() {
    let (mut conn, trip) = setup();
    let food = category(&conn, "trip", "Jedzenie");
    let id = insert_cost(&mut conn, &cost(food, trip, 10_000, "EUR", "2026-05-13")).unwrap();
    conn.execute("UPDATE trip_costs SET rate_to_base = 4.4 WHERE id = ?1", params![id]).unwrap();
    edit_cost(&mut conn, id, &TripCostInput { description: "Lunch".into(), amount: 12_000, ..cost(food, trip, 0, "EUR", "2026-05-13") }).unwrap();
    assert_eq!(stored_rate(&conn, id), 4.4);
    assert_eq!(query_trip(&conn, trip).unwrap().outside_total, 52_800);
    edit_cost(&mut conn, id, &cost(food, trip, 12_000, "EUR", "2026-03-01")).unwrap();
    assert_eq!(stored_rate(&conn, id), 4.25);
    edit_cost(&mut conn, id, &cost(food, trip, 12_000, "PLN", "2026-03-01")).unwrap();
    assert_eq!(stored_rate(&conn, id), 1.0);

    let inne = category(&conn, "trip", "Inne");
    edit_cost(&mut conn, id, &TripCostInput { category_id: Some(inne), ..cost(food, trip, 12_000, "PLN", "2026-03-01") }).unwrap();
    crate::commands::archive_category(&conn, inne, true).unwrap();
    edit_cost(&mut conn, id, &TripCostInput { category_id: Some(inne), amount: 13_000, ..cost(food, trip, 0, "PLN", "2026-03-01") }).unwrap();
    assert_eq!(edit_cost(&mut conn, 999, &cost(food, trip, 1, "PLN", "2026-03-01")).unwrap_err(), "trip_cost_not_found");
    assert_eq!(edit_cost(&mut conn, id, &cost(food, trip, 1, "USD", "2026-03-01")).unwrap_err(), "missing_rate");

    remove_cost(&conn, id).unwrap();
    assert_eq!(remove_cost(&conn, id).unwrap_err(), "trip_cost_not_found");
    assert_eq!(query_trip(&conn, trip).unwrap().outside_total, 0);
}

#[test]
fn a_split_is_everyone_equal_some_people_equal_or_amounts_that_add_up() {
    let (mut conn, trip) = setup();
    let food = category(&conn, "trip", "Jedzenie");
    let [me, ana, kai] = participants_for(&conn, trip);
    let base = cost(food, trip, 9_000, "PLN", "2026-05-13");
    let with = |split: Option<Vec<ShareInput>>| TripCostInput { split, paid_by: Some(ana), ..base.clone() };
    let shares = |conn: &Connection, id: i64| conn.prepare("SELECT participant_id, amount FROM trip_cost_shares WHERE trip_cost_id = ?1 ORDER BY participant_id").unwrap().query_map(params![id], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, Option<i64>>(1)?))).unwrap().collect::<rusqlite::Result<Vec<_>>>().unwrap();

    let everyone = insert_cost(&mut conn, &with(Some(vec![share(me, None), share(ana, None), share(kai, None)]))).unwrap();
    assert!(shares(&conn, everyone).is_empty());
    let two = insert_cost(&mut conn, &with(Some(vec![share(me, None), share(kai, None)]))).unwrap();
    assert_eq!(shares(&conn, two), vec![(me, None), (kai, None)]);
    let amounts = insert_cost(&mut conn, &with(Some(vec![share(me, Some(5_000)), share(ana, Some(4_000)), share(kai, Some(0))]))).unwrap();
    assert_eq!(shares(&conn, amounts), vec![(me, Some(5_000)), (ana, Some(4_000)), (kai, Some(0))]);

    let failures = [
        (Some(vec![]), "split_empty"),
        (Some(vec![share(me, Some(5_000)), share(ana, Some(3_000))]), "split_sum_mismatch"),
        (Some(vec![share(me, Some(9_000)), share(ana, None)]), "split_sum_mismatch"),
        (Some(vec![share(me, Some(10_000)), share(ana, Some(-1_000))]), "split_sum_mismatch"),
        (Some(vec![share(me, None), share(me, None)]), "invalid_participant"),
        (Some(vec![share(99, None)]), "invalid_participant"),
    ];
    for (split, code) in failures {
        assert_eq!(insert_cost(&mut conn, &with(split)).unwrap_err(), code);
    }

    edit_cost(&mut conn, amounts, &with(Some(vec![share(ana, None), share(kai, None)]))).unwrap();
    assert_eq!(shares(&conn, amounts), vec![(ana, None), (kai, None)]);
    edit_cost(&mut conn, amounts, &with(None)).unwrap();
    assert!(shares(&conn, amounts).is_empty());

    let row = trips_rows(&conn, trip).into_iter().find(|c| c.id == two).unwrap();
    assert_eq!((row.paid_by, row.shares.clone()), (Some(ana), vec![share(me, None), share(kai, None)]));
    let detail = query_trip(&conn, trip).unwrap();
    assert_eq!(detail.participants.iter().map(|p| (p.name.as_str(), p.is_me)).collect::<Vec<_>>(), vec![("Me", true), ("Ana", false), ("Kai", false)]);
    remove_cost(&conn, two).unwrap();
    assert_eq!(conn.query_row("SELECT COUNT(*) FROM trip_cost_shares WHERE trip_cost_id = ?1", params![two], |r| r.get::<_, i64>(0)).unwrap(), 0);
}

#[test]
fn the_cost_list_joins_card_payments_and_outside_costs_by_date() {
    let (mut conn, trip) = setup();
    let food = category(&conn, "trip", "Jedzenie");
    let transport = category(&conn, "trip", "Transport");
    conn.execute_batch(&format!(
        "INSERT INTO accounts (id, name, type, currency, opening_balance, opening_date) VALUES (2, 'Euro', 'current', 'EUR', 0, '2026-01-01');
         INSERT INTO transactions (id, kind, date, description, account_id, amount, rate_to_base) VALUES
            (1, 'expense', '2026-03-02', 'Flights', 1, 348000, 1.0), (2, 'expense', '2026-03-10', 'Flat', 2, 120000, 4.3),
            (3, 'income', '2026-05-20', 'Deposit back', 1, 20000, 1.0), (4, 'expense', '2026-06-01', 'Payback', 1, 5000, 1.0);
         INSERT INTO transaction_lines (id, transaction_id, amount, category_id, trip_id) VALUES
            (1, 1, 348000, {transport}, {trip}), (2, 2, 120000, {transport}, {trip}), (3, 3, 20000, {transport}, {trip}), (4, 4, 5000, {transport}, {trip});
         INSERT INTO refunds (id, transaction_id, date) VALUES (1, 1, '2026-04-01');
         INSERT INTO refund_lines (refund_id, line_id, amount) VALUES (1, 1, 8000);
         INSERT INTO trip_participants (id, trip_id, name, is_me) VALUES (1, {trip}, 'Me', 1), (2, {trip}, 'Ana', 0);
         INSERT INTO trip_settlements (trip_id, from_participant, to_participant, date, amount, currency, rate_to_base, payment_transaction_id)
            VALUES ({trip}, 1, 2, '2026-06-01', 5000, 'PLN', 1.0, 4);"
    ))
    .unwrap();
    let outside = insert_cost(&mut conn, &cost(food, trip, 4_800, "EUR", "2026-05-12")).unwrap();
    let rows = trips_rows(&conn, trip);
    let summary: Vec<_> = rows.iter().map(|c| (c.kind, c.id, c.transaction_id, c.amount, c.currency.as_str(), c.base_amount)).collect();
    assert_eq!(
        summary,
        vec![
            ("linked", 1, Some(1), 340_000, "PLN", 340_000),
            ("linked", 2, Some(2), 120_000, "EUR", 516_000),
            ("outside", outside, None, 4_800, "EUR", 20_640),
            ("linked", 3, Some(3), -20_000, "PLN", -20_000),
        ]
    );
    assert_eq!(rows[0].description, "Flights");
    let detail = query_trip(&conn, trip).unwrap();
    assert_eq!(detail.linked_total, rows.iter().filter(|c| c.kind == "linked").map(|c| c.base_amount).sum::<i64>());
    assert_eq!(detail.total, rows.iter().map(|c| c.base_amount).sum::<i64>());
}

#[test]
fn a_cost_without_a_stored_rate_takes_the_rate_of_its_time() {
    let (mut conn, trip) = setup();
    let food = category(&conn, "trip", "Jedzenie");
    conn.execute_batch(
        "DELETE FROM exchange_rates;
         INSERT INTO accounts (id, name, type, currency, opening_balance, opening_date) VALUES (2, 'Euro', 'current', 'EUR', 0, '2026-01-01');
         INSERT INTO transactions (kind, date, description, account_id, amount, rate_to_base) VALUES ('income', '2026-03-01', 'x', 2, 100, 4.6), ('income', '2026-05-01', 'y', 2, 100, 4.7);",
    )
    .unwrap();
    let id = insert_cost(&mut conn, &cost(food, trip, 10_000, "EUR", "2026-05-13")).unwrap();
    assert_eq!(stored_rate(&conn, id), 4.7);
    edit_cost(&mut conn, id, &cost(food, trip, 10_000, "EUR", "2026-04-01")).unwrap();
    assert_eq!(stored_rate(&conn, id), 4.6);
    edit_cost(&mut conn, id, &cost(food, trip, 10_000, "EUR", "2026-01-15")).unwrap();
    assert_eq!(stored_rate(&conn, id), 4.6);
}
