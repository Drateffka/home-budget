use super::*;
use crate::commands::{LineFilter, LineInput, TransactionInput, UndoLog, budget_rows, query_category_months, read_transactions, remove_transaction, suggestions, save_transaction};
use crate::db;
use crate::trips::costs::ShareInput;
use crate::trips::{TripInput, insert_trip, query_trip};
use serde_json::{Value, json};

fn setup() -> (Connection, i64, i64) {
    let conn = db::open(std::path::Path::new(":memory:")).unwrap();
    db::seed_categories(&conn, "pl").unwrap();
    conn.execute_batch(
        "INSERT INTO accounts (id, name, type, currency, opening_balance, opening_date) VALUES (1, 'Main', 'current', 'PLN', 1000000, '2026-01-01');
         UPDATE settings SET value = '1' WHERE key = 'module_trips';",
    )
    .unwrap();
    let trip = |name: &str, start: &str, end: &str| TripInput {
        name: name.into(),
        destination: String::new(),
        description: String::new(),
        start_date: Some(start.into()),
        end_date: Some(end.into()),
        people: 3,
        participants: None,
    };
    let lisbon = insert_trip(&conn, &trip("Lisbon", "2026-05-10", "2026-05-17")).unwrap();
    let alps = insert_trip(&conn, &trip("Alps", "2026-08-01", "2026-08-07")).unwrap();
    conn.execute_batch(&format!(
        "INSERT INTO trip_participants (id, trip_id, name, is_me, sort_order) VALUES (11, {lisbon}, 'Me', 1, 0), (12, {lisbon}, 'Ana', 0, 1), (13, {lisbon}, 'Kai', 0, 2);"
    ))
    .unwrap();
    (conn, lisbon, alps)
}

fn category(conn: &Connection, scope: &str, kind: &str, name: &str) -> i64 {
    conn.query_row("SELECT id FROM categories WHERE scope = ?1 AND kind = ?2 AND name = ?3", params![scope, kind, name], |r| r.get(0)).unwrap()
}

fn group(conn: &Connection) -> i64 {
    conn.query_row("SELECT id FROM categories WHERE scope = 'trip_group'", [], |r| r.get(0)).unwrap()
}

fn entry(amount: i64, category_id: i64, trip_id: Option<i64>) -> LineInput {
    LineInput { amount, category_id: Some(category_id), trip_id, ..Default::default() }
}

fn spend(kind: &str, date: &str, description: &str, lines: Vec<LineInput>) -> TransactionInput {
    TransactionInput {
        kind: kind.into(),
        date: date.into(),
        description: description.into(),
        account_id: 1,
        to_account_id: None,
        amount: lines.iter().map(|l| l.amount).sum(),
        amount_to: None,
        lines,
    }
}

fn line_id(conn: &Connection, transaction_id: i64) -> i64 {
    conn.query_row("SELECT MIN(id) FROM transaction_lines WHERE transaction_id = ?1", params![transaction_id], |r| r.get(0)).unwrap()
}

fn shares(conn: &Connection, line: i64) -> Vec<(i64, Option<i64>)> {
    let mut stmt = conn.prepare("SELECT participant_id, amount FROM trip_cost_shares WHERE line_id = ?1 ORDER BY participant_id").unwrap();
    stmt.query_map(params![line], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().collect::<rusqlite::Result<_>>().unwrap()
}

#[test]
fn a_trip_line_needs_a_trip_category_and_a_trip_category_needs_a_trip() {
    let (mut conn, lisbon, _) = setup();
    let trip_food = category(&conn, "trip", "expense", "Jedzenie");
    let food = category(&conn, "general", "expense", "Jedzenie");
    let salary = category(&conn, "general", "income", "Wynagrodzenie");
    let attempt = |conn: &mut Connection, line: LineInput| save_transaction(conn, None, &spend("expense", "2026-05-12", "Dinner", vec![line]));
    assert_eq!(attempt(&mut conn, entry(5_000, food, Some(lisbon))).unwrap_err(), "trip_category_required");
    assert_eq!(attempt(&mut conn, entry(5_000, trip_food, None)).unwrap_err(), "trip_required");
    assert_eq!(attempt(&mut conn, entry(5_000, trip_food, Some(9_999))).unwrap_err(), "trip_not_found");
    conn.execute("INSERT INTO assets (id, name, kind, role, currency) VALUES (5, 'Flat', 'real_estate', 'own_use', 'PLN')", []).unwrap();
    let with_asset = LineInput { asset_id: Some(5), ..entry(5_000, trip_food, Some(lisbon)) };
    assert_eq!(attempt(&mut conn, with_asset).unwrap_err(), "trip_asset_conflict");
    attempt(&mut conn, entry(5_000, trip_food, Some(lisbon))).unwrap();
    save_transaction(&mut conn, None, &spend("income", "2026-05-12", "Refund from friend", vec![entry(1_000, salary, Some(lisbon))])).unwrap();
    let detail = query_trip(&conn, lisbon).unwrap();
    assert_eq!((detail.linked_total, detail.linked_count), (4_000, 2));
}

#[test]
fn a_trip_line_shows_the_trip_name_and_folds_under_the_trip_group() {
    let (mut conn, lisbon, _) = setup();
    let trip_food = category(&conn, "trip", "expense", "Jedzenie");
    let id = save_transaction(&mut conn, None, &spend("expense", "2026-05-12", "Dinner", vec![entry(5_000, trip_food, Some(lisbon))])).unwrap();
    let rows = serde_json::to_value(read_transactions(&conn, Some("2026-05"), None).unwrap()).unwrap();
    let line = &rows[0]["lines"][0];
    assert_eq!((rows[0]["id"].as_i64(), &line["trip_id"], &line["trip_name"]), (Some(id), &json!(lisbon), &json!("Lisbon")));

    let budget = serde_json::to_value(budget_rows(&conn, "2026-05").unwrap()).unwrap();
    let rows = budget.as_array().unwrap();
    let group_row = rows.iter().find(|r| r["scope"] == "trip_group").unwrap();
    assert_eq!((&group_row["category_id"], &group_row["actual"]), (&json!(group(&conn)), &json!(5_000)));
    assert!(rows.iter().all(|r| r["scope"] != "trip"));

    let months = query_category_months(&conn, "2026-05", "2026-05", &LineFilter::default()).unwrap();
    assert_eq!(months.iter().map(|m| (m.category_id, m.total)).collect::<Vec<_>>(), vec![(group(&conn), 5_000)]);
}

#[test]
fn the_trip_group_row_is_hidden_with_the_module_off_unless_it_has_spending() {
    let (conn, _, _) = setup();
    conn.execute("UPDATE settings SET value = '0' WHERE key = 'module_trips'", []).unwrap();
    let budget = serde_json::to_value(budget_rows(&conn, "2026-05").unwrap()).unwrap();
    assert!(budget.as_array().unwrap().iter().all(|r| r["scope"] != "trip_group"));
    conn.execute("UPDATE settings SET value = '1' WHERE key = 'module_trips'", []).unwrap();
    let budget = serde_json::to_value(budget_rows(&conn, "2026-05").unwrap()).unwrap();
    assert!(budget.as_array().unwrap().iter().any(|r| r["scope"] == "trip_group"));
}

#[test]
fn line_shares_follow_amount_edits_moves_and_undo() {
    let (mut conn, lisbon, alps) = setup();
    let trip_food = category(&conn, "trip", "expense", "Jedzenie");
    let split = vec![ShareInput { participant_id: 11, amount: Some(2_000) }, ShareInput { participant_id: 12, amount: Some(1_000) }];
    let with_split = LineInput { trip_shares: Some(Some(split)), ..entry(3_000, trip_food, Some(lisbon)) };
    let id = save_transaction(&mut conn, None, &spend("expense", "2026-05-12", "Dinner", vec![with_split.clone()])).unwrap();
    let line = line_id(&conn, id);
    assert_eq!(shares(&conn, line), vec![(11, Some(2_000)), (12, Some(1_000))]);

    let wrong = LineInput { trip_shares: Some(Some(vec![ShareInput { participant_id: 11, amount: Some(1) }])), ..entry(3_000, trip_food, Some(lisbon)) };
    assert_eq!(save_transaction(&mut conn, Some(id), &spend("expense", "2026-05-12", "Dinner", vec![LineInput { id: Some(line), ..wrong }])).unwrap_err(), "split_sum_mismatch");

    let same = LineInput { id: Some(line), ..entry(3_000, trip_food, Some(lisbon)) };
    save_transaction(&mut conn, Some(id), &spend("expense", "2026-05-12", "Dinner out", vec![same])).unwrap();
    assert_eq!(shares(&conn, line), vec![(11, Some(2_000)), (12, Some(1_000))]);

    let more = LineInput { id: Some(line), ..entry(4_000, trip_food, Some(lisbon)) };
    save_transaction(&mut conn, Some(id), &spend("expense", "2026-05-12", "Dinner", vec![more])).unwrap();
    assert_eq!(shares(&conn, line), vec![(11, None), (12, None)]);

    let mut log = UndoLog::default();
    let token = log.push("p", remove_transaction(&mut conn, id).unwrap());
    assert_eq!(conn.query_row("SELECT COUNT(*) FROM trip_cost_shares", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
    log.undo(&mut conn, "p", token).unwrap();
    assert_eq!(shares(&conn, line), vec![(11, None), (12, None)]);

    let moved = LineInput { id: Some(line), ..entry(4_000, trip_food, Some(alps)) };
    save_transaction(&mut conn, Some(id), &spend("expense", "2026-05-12", "Dinner", vec![moved])).unwrap();
    assert_eq!(shares(&conn, line), vec![]);
}

#[test]
fn candidates_are_free_expense_lines_from_two_weeks_before_the_trip_to_its_end() {
    let (mut conn, lisbon, _) = setup();
    let food = category(&conn, "general", "expense", "Jedzenie");
    let trip_food = category(&conn, "trip", "expense", "Jedzenie");
    let early = save_transaction(&mut conn, None, &spend("expense", "2026-04-25", "Too early", vec![entry(1_000, food, None)])).unwrap();
    let flight = save_transaction(&mut conn, None, &spend("expense", "2026-04-26", "Flight", vec![entry(90_000, food, None)])).unwrap();
    let dinner = save_transaction(&mut conn, None, &spend("expense", "2026-05-17", "Dinner", vec![entry(5_000, food, None)])).unwrap();
    save_transaction(&mut conn, None, &spend("expense", "2026-05-18", "Too late", vec![entry(1_000, food, None)])).unwrap();
    save_transaction(&mut conn, None, &spend("expense", "2026-05-12", "Tagged", vec![entry(1_000, trip_food, Some(lisbon))])).unwrap();
    let found = candidates(&conn, lisbon).unwrap();
    assert_eq!(found.iter().map(|c| (c.transaction_id, c.category_name.as_deref())).collect::<Vec<_>>(), vec![(flight, Some("Jedzenie")), (dinner, Some("Jedzenie"))]);
    assert!(found.iter().all(|c| c.transaction_id != early));
    assert_eq!(candidates(&conn, 9_999).unwrap_err(), "trip_not_found");
}

#[test]
fn attaching_changes_the_category_and_detaching_restores_a_general_one() {
    let (mut conn, lisbon, _) = setup();
    let food = category(&conn, "general", "expense", "Jedzenie");
    let trip_food = category(&conn, "trip", "expense", "Jedzenie");
    let dinner = save_transaction(&mut conn, None, &spend("expense", "2026-05-12", "Dinner", vec![entry(5_000, food, None)])).unwrap();
    let line = line_id(&conn, dinner);
    assert_eq!(attach(&mut conn, lisbon, &[AttachInput { line_id: line, category_id: Some(food) }]).unwrap_err(), "trip_category_required");
    assert_eq!(attach(&mut conn, lisbon, &[AttachInput { line_id: line, category_id: None }]).unwrap_err(), "trip_category_required");
    assert_eq!(attach(&mut conn, lisbon, &[AttachInput { line_id: 9_999, category_id: Some(trip_food) }]).unwrap_err(), "line_not_found");
    assert_eq!(attach(&mut conn, lisbon, &[AttachInput { line_id: line, category_id: Some(trip_food) }]).unwrap(), 1);
    let stored = |conn: &Connection| -> (Option<i64>, i64) {
        conn.query_row("SELECT trip_id, category_id FROM transaction_lines WHERE id = ?1", params![line], |r| Ok((r.get(0)?, r.get(1)?))).unwrap()
    };
    assert_eq!(stored(&conn), (Some(lisbon), trip_food));
    assert_eq!(query_trip(&conn, lisbon).unwrap().linked_total, 5_000);
    assert_eq!(attach(&mut conn, lisbon, &[AttachInput { line_id: line, category_id: Some(trip_food) }]).unwrap_err(), "line_not_attachable");

    conn.execute("INSERT INTO trip_cost_shares (line_id, participant_id, amount) VALUES (?1, 11, NULL)", params![line]).unwrap();
    assert_eq!(detach(&mut conn, line, Some(trip_food)).unwrap_err(), "category_required");
    assert_eq!(detach(&mut conn, line, None).unwrap_err(), "category_required");
    detach(&mut conn, line, Some(food)).unwrap();
    assert_eq!(stored(&conn), (None, food));
    assert_eq!(shares(&conn, line), vec![]);
    assert_eq!(detach(&mut conn, line, Some(food)).unwrap_err(), "line_not_found");
}

#[test]
fn suggestions_drop_a_trip_category_and_trip_lines_cannot_repeat() {
    let (mut conn, lisbon, _) = setup();
    let trip_food = category(&conn, "trip", "expense", "Jedzenie");
    let id = save_transaction(&mut conn, None, &spend("expense", "2026-05-12", "Oceanarium", vec![entry(4_200, trip_food, Some(lisbon))])).unwrap();
    let found = serde_json::to_value(suggestions(&conn, "Ocean").unwrap()).unwrap();
    assert_eq!((&found[0]["description"], &found[0]["category_id"], &found[0]["amount"]), (&json!("Oceanarium"), &Value::Null, &json!(4_200)));
    assert_eq!(crate::recurring::create(&conn, id, "monthly", 1, false, None).unwrap_err(), "trip_recurring");
}

fn category_of(conn: &Connection, line: i64) -> (Option<i64>, i64) {
    conn.query_row("SELECT trip_id, category_id FROM transaction_lines WHERE id = ?1", params![line], |r| Ok((r.get(0)?, r.get(1)?))).unwrap()
}

#[test]
fn deleting_a_trip_moves_its_lines_to_the_general_category_of_the_same_name_or_other() {
    let (mut conn, lisbon, _) = setup();
    let trip_food = category(&conn, "trip", "expense", "Jedzenie");
    let trip_stay = category(&conn, "trip", "expense", "Noclegi");
    let food = category(&conn, "general", "expense", "Jedzenie");
    let other = category(&conn, "general", "expense", "Inne");
    let salary = category(&conn, "general", "income", "Wynagrodzenie");
    let dinner = save_transaction(&mut conn, None, &spend("expense", "2026-05-12", "Dinner", vec![entry(5_000, trip_food, Some(lisbon)), entry(9_000, trip_stay, Some(lisbon))])).unwrap();
    let back = save_transaction(&mut conn, None, &spend("income", "2026-05-13", "From Ana", vec![entry(1_000, salary, Some(lisbon))])).unwrap();
    let first = line_id(&conn, dinner);
    crate::trips::remove_trip(&mut conn, lisbon).unwrap();
    assert_eq!(category_of(&conn, first), (None, food));
    assert_eq!(category_of(&conn, first + 1), (None, other));
    assert_eq!(category_of(&conn, line_id(&conn, back)), (None, salary));
    let kept = vec![LineInput { id: Some(first), ..entry(5_000, food, None) }, LineInput { id: Some(first + 1), ..entry(9_000, other, None) }];
    save_transaction(&mut conn, Some(dinner), &spend("expense", "2026-05-12", "Dinner", kept)).unwrap();
}

#[test]
fn deleting_a_trip_is_refused_when_no_general_category_can_take_its_lines() {
    let (mut conn, lisbon, _) = setup();
    let trip_stay = category(&conn, "trip", "expense", "Noclegi");
    let id = save_transaction(&mut conn, None, &spend("expense", "2026-05-12", "Hotel", vec![entry(9_000, trip_stay, Some(lisbon))])).unwrap();
    conn.execute("UPDATE categories SET archived_at = '2026-01-01' WHERE scope = 'general' AND name IN ('Inne', 'Other')", []).unwrap();
    assert_eq!(crate::trips::remove_trip(&mut conn, lisbon).unwrap_err(), "trip_delete_no_general_category");
    assert_eq!(category_of(&conn, line_id(&conn, id)), (Some(lisbon), trip_stay));
    assert!(query_trip(&conn, lisbon).is_ok());
}

#[test]
fn a_trip_line_can_still_be_edited_with_the_module_off() {
    let (mut conn, lisbon, _) = setup();
    let trip_food = category(&conn, "trip", "expense", "Jedzenie");
    let id = save_transaction(&mut conn, None, &spend("expense", "2026-05-12", "Dinner", vec![entry(5_000, trip_food, Some(lisbon))])).unwrap();
    conn.execute("UPDATE settings SET value = '0' WHERE key = 'module_trips'", []).unwrap();
    let line = line_id(&conn, id);
    save_transaction(&mut conn, Some(id), &spend("expense", "2026-05-14", "Dinner out", vec![LineInput { id: Some(line), ..entry(6_000, trip_food, Some(lisbon)) }])).unwrap();
    assert_eq!(category_of(&conn, line), (Some(lisbon), trip_food));
}

fn trip_filter(value: Value) -> LineFilter {
    serde_json::from_value(value).unwrap()
}

fn year_operating(conn: &Connection, filter: &LineFilter) -> i64 {
    crate::commands::query_year_months(conn, 2026, filter).unwrap().iter().map(|m| serde_json::to_value(m).unwrap()["operating_expenses"].as_i64().unwrap()).sum()
}

#[test]
fn the_trip_filter_sums_one_trip_or_every_trip_and_shows_trip_categories_unfolded() {
    let (mut conn, lisbon, alps) = setup();
    let trip_food = category(&conn, "trip", "expense", "Jedzenie");
    let trip_stay = category(&conn, "trip", "expense", "Noclegi");
    let food = category(&conn, "general", "expense", "Jedzenie");
    save_transaction(&mut conn, None, &spend("expense", "2026-05-12", "Dinner", vec![entry(5_000, trip_food, Some(lisbon)), entry(1_000, food, None)])).unwrap();
    save_transaction(&mut conn, None, &spend("expense", "2026-08-02", "Hut", vec![entry(2_000, trip_stay, Some(alps))])).unwrap();
    assert_eq!(year_operating(&conn, &LineFilter::default()), 8_000);
    assert_eq!(year_operating(&conn, &trip_filter(json!({ "trip_id": 0 }))), 7_000);
    assert_eq!(year_operating(&conn, &trip_filter(json!({ "trip_id": lisbon }))), 5_000);
    assert_eq!(year_operating(&conn, &trip_filter(json!({ "trip_id": alps }))), 2_000);
    assert_eq!(year_operating(&conn, &trip_filter(json!({ "trip_id": lisbon, "category_ids": [trip_stay] }))), 0);
    let by_category = |filter: &LineFilter| -> Vec<(i64, i64)> {
        let mut rows: Vec<(i64, i64)> = query_category_months(&conn, "2026-01", "2026-12", filter).unwrap().iter().map(|m| (m.category_id, m.total)).collect();
        rows.sort();
        rows
    };
    let mut both = vec![(trip_food, 5_000), (trip_stay, 2_000)];
    both.sort();
    assert_eq!(by_category(&trip_filter(json!({ "trip_id": 0 }))), both);
    assert_eq!(by_category(&trip_filter(json!({ "trip_id": alps }))), vec![(trip_stay, 2_000)]);
    let all = by_category(&LineFilter::default());
    let mut expected = vec![(food, 1_000), (group(&conn), 5_000), (group(&conn), 2_000)];
    expected.sort();
    assert_eq!(all, expected);
}

#[test]
fn search_matches_trip_names_only_with_the_module_on() {
    let (mut conn, lisbon, _) = setup();
    let trip_food = category(&conn, "trip", "expense", "Jedzenie");
    let id = save_transaction(&mut conn, None, &spend("expense", "2026-05-12", "Dinner", vec![entry(5_000, trip_food, Some(lisbon))])).unwrap();
    let found = |conn: &Connection| -> Vec<i64> {
        serde_json::to_value(crate::commands::find_transactions(conn, "lisb", 50, None).unwrap()).unwrap().as_array().unwrap().iter().map(|r| r["id"].as_i64().unwrap()).collect()
    };
    assert_eq!(found(&conn), vec![id]);
    conn.execute("UPDATE settings SET value = '0' WHERE key = 'module_trips'", []).unwrap();
    assert!(found(&conn).is_empty());
}
