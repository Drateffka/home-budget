use super::*;
use crate::commands::{LineInput, TransactionInput, UndoLog, merge, query_categories, remove_category, remove_transaction};
use crate::trips::{TripInput, insert_trip, query_trip};

fn setup() -> (Connection, i64, [i64; 3]) {
    let conn = db::open(std::path::Path::new(":memory:")).unwrap();
    db::seed_categories(&conn, "pl").unwrap();
    conn.execute_batch(
        "INSERT INTO accounts (id, name, type, currency, opening_balance, opening_date) VALUES (1, 'Main', 'current', 'PLN', 1000000, '2026-01-01');
         INSERT INTO exchange_rates (currency, date, rate) VALUES ('EUR', '2026-01-01', 4.3);
         UPDATE settings SET value = '1' WHERE key = 'module_trips';",
    )
    .unwrap();
    let trip = TripInput { name: "Porto".into(), destination: String::new(), description: String::new(), start_date: None, end_date: None, people: 3, participants: None };
    let id = insert_trip(&conn, &trip).unwrap();
    conn.execute_batch(&format!(
        "INSERT INTO trip_participants (id, trip_id, name, is_me, sort_order) VALUES (21, {id}, 'Me', 1, 0), (22, {id}, 'Ana', 0, 1), (23, {id}, 'Kai', 0, 2);"
    ))
    .unwrap();
    (conn, id, [21, 22, 23])
}

fn category(conn: &Connection, name: &str) -> i64 {
    conn.query_row("SELECT id FROM categories WHERE scope = 'trip' AND name = ?1", params![name], |r| r.get(0)).unwrap()
}

fn line(category_id: i64, amount: i64) -> CostLineInput {
    CostLineInput { category_id: Some(category_id), amount }
}

fn split_cost(trip_id: i64, amount: i64, currency: &str, lines: Vec<CostLineInput>, paid_by: Option<i64>, split: Option<Vec<ShareInput>>) -> TripCostInput {
    TripCostInput { trip_id, date: "2027-05-14".into(), description: "Hotel".into(), category_id: None, amount, currency: currency.into(), paid_by, split, lines }
}

fn share(participant_id: i64, amount: Option<i64>) -> ShareInput {
    ShareInput { participant_id, amount }
}

fn stored_lines(conn: &Connection, cost_id: i64) -> Vec<(i64, i64)> {
    conn.prepare("SELECT category_id, amount FROM trip_cost_lines WHERE trip_cost_id = ?1 ORDER BY sort_order")
        .unwrap()
        .query_map(params![cost_id], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap()
}

fn line_shares(conn: &Connection, transaction_id: i64) -> Vec<(i64, i64, i64)> {
    conn.prepare(
        "SELECT l.amount, s.participant_id, s.amount FROM trip_cost_shares s JOIN transaction_lines l ON l.id = s.line_id
         WHERE l.transaction_id = ?1 ORDER BY l.id, s.participant_id",
    )
    .unwrap()
    .query_map(params![transaction_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
    .unwrap()
    .collect::<rusqlite::Result<_>>()
    .unwrap()
}

fn card_input(trip_id: i64, lines: &[(i64, i64)]) -> TransactionInput {
    let total = lines.iter().map(|(_, amount)| amount).sum();
    TransactionInput {
        kind: "expense".into(),
        date: "2027-05-14".into(),
        description: "Hotel".into(),
        account_id: 1,
        to_account_id: None,
        amount: total,
        amount_to: None,
        lines: lines.iter().map(|(category_id, amount)| LineInput { amount: *amount, category_id: Some(*category_id), trip_id: Some(trip_id), ..Default::default() }).collect(),
    }
}

fn balances(conn: &Connection, trip: i64) -> Vec<(i64, i64, i64)> {
    let detail = serde_json::to_value(query_trip(conn, trip).unwrap()).unwrap();
    detail["settlement"]["balances"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| (b["paid"].as_i64().unwrap(), b["share"].as_i64().unwrap(), b["balance"].as_i64().unwrap()))
        .collect()
}

fn category_totals(conn: &Connection, trip: i64) -> Vec<(String, i64)> {
    let detail = serde_json::to_value(query_trip(conn, trip).unwrap()).unwrap();
    detail["categories"].as_array().unwrap().iter().map(|c| (c["name"].as_str().unwrap().to_string(), c["amount"].as_i64().unwrap())).collect()
}

#[test]
fn a_split_outside_cost_keeps_one_total_one_split_and_its_category_sums() {
    let (mut conn, trip, [me, ana, kai]) = setup();
    let (sleep, food, fun) = (category(&conn, "Noclegi"), category(&conn, "Jedzenie"), category(&conn, "Atrakcje"));
    let shares = Some(vec![share(me, Some(30_000)), share(ana, Some(20_000)), share(kai, Some(8_000))]);
    let id = insert_cost(&mut conn, &split_cost(trip, 58_000, "EUR", vec![line(sleep, 42_000), line(food, 9_600), line(fun, 6_400)], Some(ana), shares)).unwrap();

    let category_id: Option<i64> = conn.query_row("SELECT category_id FROM trip_costs WHERE id = ?1", params![id], |r| r.get(0)).unwrap();
    assert_eq!(category_id, None);
    assert_eq!(stored_lines(&conn, id), vec![(sleep, 42_000), (food, 9_600), (fun, 6_400)]);
    let row = trip_costs(&conn, trip).unwrap().into_iter().find(|c| c.id == id).unwrap();
    assert_eq!((row.amount, row.base_amount, row.category_id, row.lines.len()), (58_000, 249_400, None, 3));
    assert_eq!(row.lines.iter().map(|l| l.base_amount).sum::<i64>(), row.base_amount);
    assert_eq!(row.category_label().as_deref(), Some("Noclegi, Jedzenie, Atrakcje"));

    let detail = query_trip(&conn, trip).unwrap();
    assert_eq!((detail.outside_total, detail.outside_count), (249_400, 1));
    let mut totals = category_totals(&conn, trip);
    totals.sort();
    assert_eq!(totals, vec![("Atrakcje".to_string(), 27_520), ("Jedzenie".to_string(), 41_280), ("Noclegi".to_string(), 180_600)]);
    assert_eq!(balances(&conn, trip), vec![(0, 129_000, -129_000), (249_400, 86_000, 163_400), (0, 34_400, -34_400)]);
}

#[test]
fn split_lines_must_add_up_and_use_trip_categories() {
    let (mut conn, trip, _) = setup();
    let (sleep, food) = (category(&conn, "Noclegi"), category(&conn, "Jedzenie"));
    let general: i64 = conn.query_row("SELECT id FROM categories WHERE scope = 'general' AND name = 'Jedzenie'", [], |r| r.get(0)).unwrap();
    let cases = [
        (split_cost(trip, 10_000, "PLN", vec![line(sleep, 6_000), line(food, 3_000)], None, None), "lines_sum_mismatch"),
        (split_cost(trip, 10_000, "PLN", vec![line(sleep, 10_000), line(food, 0)], None, None), "lines_sum_mismatch"),
        (split_cost(trip, 10_000, "PLN", vec![line(sleep, 6_000), line(general, 4_000)], None, None), "trip_category_required"),
        (split_cost(trip, 10_000, "PLN", vec![line(sleep, 6_000), CostLineInput { category_id: None, amount: 4_000 }], None, None), "trip_category_required"),
    ];
    for (input, code) in cases {
        assert_eq!(insert_cost(&mut conn, &input).unwrap_err(), code);
    }
    assert_eq!(conn.query_row("SELECT COUNT(*) FROM trip_costs", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
    let single = insert_cost(&mut conn, &split_cost(trip, 10_000, "PLN", vec![line(food, 10_000)], None, None)).unwrap();
    let stored: Option<i64> = conn.query_row("SELECT category_id FROM trip_costs WHERE id = ?1", params![single], |r| r.get(0)).unwrap();
    assert_eq!((stored, stored_lines(&conn, single)), (Some(food), Vec::new()));
}

#[test]
fn editing_turns_one_category_into_lines_and_back() {
    let (mut conn, trip, [me, ana, _]) = setup();
    let (sleep, food) = (category(&conn, "Noclegi"), category(&conn, "Jedzenie"));
    let mut single = split_cost(trip, 9_000, "PLN", Vec::new(), None, Some(vec![share(me, None), share(ana, None)]));
    single.category_id = Some(food);
    let id = insert_cost(&mut conn, &single).unwrap();
    edit_cost(&mut conn, id, &split_cost(trip, 9_000, "PLN", vec![line(sleep, 6_000), line(food, 3_000)], None, Some(vec![share(me, None), share(ana, None)]))).unwrap();
    let category_id: Option<i64> = conn.query_row("SELECT category_id FROM trip_costs WHERE id = ?1", params![id], |r| r.get(0)).unwrap();
    assert_eq!((category_id, stored_lines(&conn, id)), (None, vec![(sleep, 6_000), (food, 3_000)]));
    assert_eq!(trip_costs(&conn, trip).unwrap()[0].shares, vec![share(me, None), share(ana, None)]);

    crate::commands::archive_category(&conn, sleep, true).unwrap();
    edit_cost(&mut conn, id, &split_cost(trip, 9_500, "PLN", vec![line(sleep, 6_500), line(food, 3_000)], None, None)).unwrap();
    edit_cost(&mut conn, id, &single).unwrap();
    let category_id: Option<i64> = conn.query_row("SELECT category_id FROM trip_costs WHERE id = ?1", params![id], |r| r.get(0)).unwrap();
    assert_eq!((category_id, stored_lines(&conn, id)), (Some(food), Vec::new()));
    assert_eq!(edit_cost(&mut conn, id, &split_cost(trip, 9_000, "PLN", vec![line(sleep, 6_000), line(food, 3_000)], None, None)).unwrap_err(), "trip_category_required");
    remove_cost(&conn, id).unwrap();
    assert_eq!(conn.query_row("SELECT COUNT(*) FROM trip_cost_lines", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
}

#[test]
fn spreading_amounts_keeps_each_line_and_each_person_exact_and_never_negative() {
    let people = [share(1, Some(1)), share(2, Some(3_333)), share(3, Some(6_667)), share(4, Some(0))];
    let lines = [3_334, 3_333, 3_334];
    let spread = spread_shares(&lines, &people);
    for (line, shares) in lines.iter().zip(&spread) {
        assert_eq!(shares.iter().map(|s| s.amount.unwrap()).sum::<i64>(), *line);
    }
    for (index, person) in people.iter().enumerate() {
        assert_eq!(spread.iter().map(|shares| shares[index].amount.unwrap()).sum::<i64>(), person.amount.unwrap());
    }
    assert!(spread.iter().flatten().all(|s| s.amount.unwrap() >= 0));

    let awkward = [share(1, Some(1)), share(2, Some(1)), share(3, Some(98))];
    let tiny = spread_shares(&[1, 1, 1, 97], &awkward);
    for (line, shares) in [1, 1, 1, 97].iter().zip(&tiny) {
        assert_eq!(shares.iter().map(|s| s.amount.unwrap()).sum::<i64>(), *line);
    }
    for (index, person) in awkward.iter().enumerate() {
        assert_eq!(tiny.iter().map(|shares| shares[index].amount.unwrap()).sum::<i64>(), person.amount.unwrap());
    }
    assert!(tiny.iter().flatten().all(|s| s.amount.unwrap() >= 0));

    let equal = spread_shares(&[100, 200], &[share(1, None), share(2, None)]);
    assert_eq!(equal, vec![vec![share(1, None), share(2, None)], vec![share(1, None), share(2, None)]]);
}

#[test]
fn a_split_card_payment_in_amounts_writes_exact_shares_on_every_line() {
    let (mut conn, trip, [me, ana, kai]) = setup();
    let (sleep, food, fun) = (category(&conn, "Noclegi"), category(&conn, "Jedzenie"), category(&conn, "Atrakcje"));
    let input = card_input(trip, &[(sleep, 10_001), (food, 3_333), (fun, 1)]);
    let typed = vec![share(me, Some(7_001)), share(ana, Some(6_333)), share(kai, Some(1))];
    let id = insert_trip_transaction(&mut conn, &input, &Some(typed.clone())).unwrap();
    let rows = line_shares(&conn, id);
    assert!(rows.iter().all(|(_, _, amount)| *amount >= 0));
    for line_amount in [10_001, 3_333, 1] {
        assert_eq!(rows.iter().filter(|(amount, _, _)| *amount == line_amount).map(|(_, _, s)| s).sum::<i64>(), line_amount);
    }
    for person in &typed {
        assert_eq!(rows.iter().filter(|(_, id, _)| *id == person.participant_id).map(|(_, _, s)| s).sum::<i64>(), person.amount.unwrap());
    }
    assert_eq!(balances(&conn, trip).iter().map(|(_, share, _)| *share).collect::<Vec<_>>(), vec![7_001, 6_333, 1]);
    let wrong = vec![share(me, Some(7_000)), share(ana, Some(6_333)), share(kai, Some(1))];
    assert_eq!(insert_trip_transaction(&mut conn, &input, &Some(wrong)).unwrap_err(), "split_sum_mismatch");
}

#[test]
fn a_split_card_payment_split_equally_has_the_same_people_on_every_line() {
    let (mut conn, trip, [me, ana, kai]) = setup();
    let (sleep, food) = (category(&conn, "Noclegi"), category(&conn, "Jedzenie"));
    let id = insert_trip_transaction(&mut conn, &card_input(trip, &[(sleep, 6_000), (food, 3_000)]), &Some(vec![share(me, None), share(kai, None)])).unwrap();
    assert_eq!(line_shares_people(&conn, id), vec![(6_000, me), (6_000, kai), (3_000, me), (3_000, kai)]);
    assert_eq!(balances(&conn, trip).iter().map(|(_, share, _)| *share).collect::<Vec<_>>(), vec![4_500, 0, 4_500]);
    let everyone = insert_trip_transaction(&mut conn, &card_input(trip, &[(sleep, 600), (food, 300)]), &Some(vec![share(me, None), share(ana, None), share(kai, None)])).unwrap();
    assert!(line_shares(&conn, everyone).is_empty());
}

fn line_shares_people(conn: &Connection, transaction_id: i64) -> Vec<(i64, i64)> {
    let rows: Vec<(i64, i64, Option<i64>)> = conn
        .prepare(
            "SELECT l.amount, s.participant_id, s.amount FROM trip_cost_shares s JOIN transaction_lines l ON l.id = s.line_id
             WHERE l.transaction_id = ?1 ORDER BY l.id, s.participant_id",
        )
        .unwrap()
        .query_map(params![transaction_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    assert!(rows.iter().all(|(_, _, amount)| amount.is_none()));
    rows.into_iter().map(|(line, person, _)| (line, person)).collect()
}

#[test]
fn undoing_a_deleted_split_card_payment_brings_back_the_shares_of_each_line() {
    let (mut conn, trip, [me, ana, kai]) = setup();
    let (sleep, food) = (category(&conn, "Noclegi"), category(&conn, "Jedzenie"));
    let typed = Some(vec![share(me, Some(5_000)), share(ana, Some(2_500)), share(kai, Some(1_500))]);
    let id = insert_trip_transaction(&mut conn, &card_input(trip, &[(sleep, 6_000), (food, 3_000)]), &typed).unwrap();
    let before = line_shares(&conn, id);
    let deleted = remove_transaction(&mut conn, id).unwrap();
    assert!(line_shares(&conn, id).is_empty());
    let mut log = UndoLog::default();
    let token = log.push("anna", deleted);
    log.undo(&mut conn, "anna", token).unwrap();
    assert_eq!(line_shares(&conn, id), before);
}

#[test]
fn a_category_used_only_in_split_lines_counts_as_used_and_moves_on_merge() {
    let (mut conn, trip, _) = setup();
    let (sleep, food, fun) = (category(&conn, "Noclegi"), category(&conn, "Jedzenie"), category(&conn, "Atrakcje"));
    let id = insert_cost(&mut conn, &split_cost(trip, 9_000, "PLN", vec![line(sleep, 6_000), line(fun, 3_000)], None, None)).unwrap();
    let usage = |conn: &Connection, id: i64| {
        serde_json::to_value(query_categories(conn).unwrap()).unwrap().as_array().unwrap().iter().find(|c| c["id"] == id).unwrap()["usage"].as_i64().unwrap()
    };
    assert_eq!(usage(&conn, fun), 1);
    assert_eq!(remove_category(&mut conn, fun).unwrap_err(), "category_in_use");
    merge(&mut conn, fun, food).unwrap();
    assert_eq!(stored_lines(&conn, id), vec![(sleep, 6_000), (food, 3_000)]);
    assert_eq!((usage(&conn, fun), usage(&conn, food)), (0, 1));
    remove_category(&mut conn, fun).unwrap();
}

#[test]
fn a_person_with_a_share_in_a_split_cost_cannot_be_removed() {
    let (mut conn, trip, [me, ana, kai]) = setup();
    let (sleep, food) = (category(&conn, "Noclegi"), category(&conn, "Jedzenie"));
    insert_cost(&mut conn, &split_cost(trip, 9_000, "PLN", vec![line(sleep, 6_000), line(food, 3_000)], None, Some(vec![share(me, None), share(kai, None)]))).unwrap();
    let keep = vec![
        crate::trips::settlement::ParticipantInput { id: Some(me), name: "Me".into(), is_me: true },
        crate::trips::settlement::ParticipantInput { id: Some(ana), name: "Ana".into(), is_me: false },
    ];
    assert_eq!(crate::trips::settlement::save_participants(&conn, trip, &keep).unwrap_err(), "participant_has_shares");
}
