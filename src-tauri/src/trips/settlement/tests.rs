use super::*;
use crate::commands::{LineFilter, query_year_months, remove_transaction, save_transaction};
use crate::trips::costs::{ShareInput, TripCostInput, insert_cost};
use crate::trips::{TripInput, edit_trip, insert_trip, query_trip, remove_trip};

const TODAY: &str = "2026-12-21";
const ME: i64 = 0;
const OLA: i64 = 1;
const KUBA: i64 = 2;
const MARTA: i64 = 3;

struct Trip {
    id: i64,
    people: Vec<i64>,
}

fn names(list: &[&str]) -> Vec<ParticipantInput> {
    list.iter().enumerate().map(|(i, name)| ParticipantInput { id: None, name: (*name).into(), is_me: i == 0 }).collect()
}

fn trip_input(participants: Option<Vec<ParticipantInput>>) -> TripInput {
    TripInput {
        name: "Lisbon".into(),
        destination: String::new(),
        description: String::new(),
        start_date: Some("2026-05-10".into()),
        end_date: Some("2026-05-17".into()),
        people: 1,
        participants,
    }
}

fn setup(people: &[&str]) -> (Connection, Trip) {
    let conn = db::open(std::path::Path::new(":memory:")).unwrap();
    db::seed_categories(&conn, "pl").unwrap();
    conn.execute_batch(
        "INSERT INTO accounts (id, name, type, currency, opening_balance, opening_date) VALUES
            (1, 'Main', 'current', 'PLN', 1000000, '2026-01-01'), (2, 'Euro', 'current', 'EUR', 0, '2026-01-01');
         INSERT INTO exchange_rates (currency, date, rate) VALUES ('EUR', '2026-01-01', 4.0);
         UPDATE settings SET value = '1' WHERE key = 'module_trips';",
    )
    .unwrap();
    let id = insert_trip(&conn, &trip_input(Some(names(people)))).unwrap();
    let people = super::super::costs::participants(&conn, id).unwrap().into_iter().map(|p| p.id).collect();
    (conn, Trip { id, people })
}

fn trip_category(conn: &Connection, name: &str) -> i64 {
    conn.query_row("SELECT id FROM categories WHERE scope = 'trip' AND name = ?1", params![name], |r| r.get(0)).unwrap()
}

fn card(conn: &mut Connection, trip: i64, date: &str, account: i64, amount: i64) -> i64 {
    let category = trip_category(conn, "Transport");
    let input = TransactionInput {
        kind: "expense".into(),
        date: date.into(),
        description: "Card".into(),
        account_id: account,
        to_account_id: None,
        amount,
        amount_to: None,
        lines: vec![LineInput { amount, category_id: Some(category), trip_id: Some(trip), ..Default::default() }],
    };
    save_transaction(conn, None, &input).unwrap()
}

fn outside(conn: &mut Connection, trip: i64, amount: i64, currency: &str, paid_by: Option<i64>, split: Option<Vec<ShareInput>>) -> i64 {
    let input = TripCostInput {
        trip_id: trip,
        date: "2026-05-13".into(),
        description: "Dinner".into(),
        category_id: Some(trip_category(conn, "Jedzenie")),
        amount,
        currency: currency.into(),
        paid_by,
        split,
        lines: Vec::new(),
    };
    insert_cost(conn, &input).unwrap()
}

fn repayment(trip: &Trip, from: i64, to: i64, amount: i64, account: Option<i64>) -> RepaymentInput {
    RepaymentInput {
        trip_id: trip.id,
        from_participant: trip.people[from as usize],
        to_participant: trip.people[to as usize],
        date: "2026-05-20".into(),
        amount,
        currency: "PLN".into(),
        account_id: account,
    }
}

fn settled(conn: &Connection, trip: i64) -> Settlement {
    query_settlement(conn, trip).unwrap()
}

fn query_settlement(conn: &Connection, trip: i64) -> Option<Settlement> {
    let detail = serde_json::to_value(query_trip(conn, trip).unwrap()).unwrap();
    serde_json::from_value::<Option<serde_json::Value>>(detail["settlement"].clone()).unwrap().map(|value| Settlement {
        balances: value["balances"]
            .as_array()
            .unwrap()
            .iter()
            .map(|b| Balance {
                participant_id: b["participant_id"].as_i64().unwrap(),
                paid: b["paid"].as_i64().unwrap(),
                share: b["share"].as_i64().unwrap(),
                balance: b["balance"].as_i64().unwrap(),
            })
            .collect(),
        transfers: value["transfers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| Transfer { from: t["from"].as_i64().unwrap(), to: t["to"].as_i64().unwrap(), amount: t["amount"].as_i64().unwrap() })
            .collect(),
        repayments: repayments(conn, trip).unwrap(),
    })
}

fn total(conn: &Connection, trip: i64) -> (i64, i64) {
    let detail = query_trip(conn, trip).unwrap();
    let value = serde_json::to_value(&detail).unwrap();
    (value["total"].as_i64().unwrap(), value["per_person"].as_i64().unwrap())
}

fn month(conn: &Connection, index: usize) -> (i64, i64) {
    let months = query_year_months(conn, 2026, &LineFilter::default()).unwrap();
    (months[index].income, months[index].operating_expenses)
}

fn count(conn: &Connection, sql: &str) -> i64 {
    conn.query_row(sql, [], |r| r.get(0)).unwrap()
}

#[test]
fn names_set_the_head_count_and_need_one_me_and_two_people() {
    let (conn, trip) = setup(&["Ja", "Ola", "Kuba"]);
    assert_eq!(serde_json::to_value(query_trip(&conn, trip.id).unwrap()).unwrap()["people"], 3);
    let mut list = names(&["Ja", "Ola", "Kuba"]);
    for (person, id) in list.iter_mut().zip(&trip.people) {
        person.id = Some(*id);
    }
    list.push(ParticipantInput { id: None, name: "Marta".into(), is_me: false });
    edit_trip(&conn, trip.id, &trip_input(Some(list.clone()))).unwrap();
    assert_eq!(super::super::costs::participants(&conn, trip.id).unwrap().len(), 4);
    assert_eq!(serde_json::to_value(query_trip(&conn, trip.id).unwrap()).unwrap()["people"], 4);
    assert_eq!(edit_trip(&conn, trip.id, &trip_input(Some(names(&["Ja"])))).unwrap_err(), "participants_invalid");
    let mut two_me = names(&["Ja", "Ola"]);
    two_me[1].is_me = true;
    assert_eq!(edit_trip(&conn, trip.id, &trip_input(Some(two_me))).unwrap_err(), "participants_invalid");
    assert_eq!(edit_trip(&conn, trip.id, &trip_input(Some(names(&["Ja", " ola ", "Ola"])))).unwrap_err(), "participant_name_repeated");
    assert_eq!(edit_trip(&conn, trip.id, &trip_input(Some(names(&["Ja", " "])))).unwrap_err(), "participant_name_required");
    assert_eq!(super::super::costs::participants(&conn, trip.id).unwrap().len(), 4);
    edit_trip(&conn, trip.id, &trip_input(Some(Vec::new()))).unwrap();
    assert!(query_settlement(&conn, trip.id).is_none());
    assert_eq!(serde_json::to_value(query_trip(&conn, trip.id).unwrap()).unwrap()["people"], 1);
}

#[test]
fn a_person_who_paid_a_cost_or_has_repayments_cannot_be_removed() {
    let (mut conn, trip) = setup(&["Ja", "Ola", "Kuba"]);
    outside(&mut conn, trip.id, 3_000, "PLN", Some(trip.people[1]), None);
    let keep = |ids: &[usize]| -> Vec<ParticipantInput> {
        ids.iter().map(|i| ParticipantInput { id: Some(trip.people[*i]), name: ["Ja", "Ola", "Kuba"][*i].into(), is_me: *i == 0 }).collect()
    };
    assert_eq!(edit_trip(&conn, trip.id, &trip_input(Some(keep(&[0, 2])))).unwrap_err(), "participant_has_costs");
    insert_repayment(&mut conn, &repayment(&trip, KUBA, OLA, 500, None), TODAY).unwrap();
    assert_eq!(edit_trip(&conn, trip.id, &trip_input(Some(keep(&[0, 1])))).unwrap_err(), "participant_has_repayments");
}

#[test]
fn a_person_with_a_share_in_a_cost_cannot_be_removed_and_nothing_changes() {
    let (mut conn, trip) = setup(&["Ja", "Ola", "Kuba", "Ewa"]);
    let people = ["Ja", "Ola", "Kuba", "Ewa"];
    let keep = |ids: &[usize]| -> Vec<ParticipantInput> {
        ids.iter().map(|i| ParticipantInput { id: Some(trip.people[*i]), name: people[*i].into(), is_me: *i == 0 }).collect()
    };
    outside(&mut conn, trip.id, 30_000, "PLN", None, Some(vec![ShareInput { participant_id: trip.people[1], amount: None }]));
    let category = trip_category(&conn, "Transport");
    let line = LineInput { amount: 9_000, category_id: Some(category), trip_id: Some(trip.id), trip_shares: Some(Some(vec![ShareInput { participant_id: trip.people[2], amount: None }])), ..Default::default() };
    let input = TransactionInput { kind: "expense".into(), date: "2026-05-12".into(), description: "Bus".into(), account_id: 1, to_account_id: None, amount: 9_000, amount_to: None, lines: vec![line] };
    save_transaction(&mut conn, None, &input).unwrap();
    let shares = |conn: &Connection| conn.query_row("SELECT COUNT(*) FROM trip_cost_shares", [], |r| r.get::<_, i64>(0)).unwrap();
    let split = |conn: &Connection| settled(conn, trip.id).balances.iter().map(|b| b.share).collect::<Vec<_>>();
    assert_eq!(split(&conn), vec![0, 30_000, 9_000, 0]);
    assert_eq!(edit_trip(&conn, trip.id, &trip_input(Some(keep(&[0, 2, 3])))).unwrap_err(), "participant_has_shares");
    assert_eq!(edit_trip(&conn, trip.id, &trip_input(Some(keep(&[0, 1, 3])))).unwrap_err(), "participant_has_shares");
    assert_eq!(edit_trip(&conn, trip.id, &trip_input(Some(Vec::new()))).unwrap_err(), "participant_has_shares");
    assert_eq!((shares(&conn), split(&conn)), (2, vec![0, 30_000, 9_000, 0]));
    assert_eq!(serde_json::to_value(query_trip(&conn, trip.id).unwrap()).unwrap()["people"], 4);
    edit_trip(&conn, trip.id, &trip_input(Some(keep(&[0, 1, 2])))).unwrap();
    assert_eq!((shares(&conn), split(&conn)), (2, vec![0, 30_000, 9_000]));
}

#[test]
fn balances_sum_to_zero_and_need_at_most_n_minus_one_transfers() {
    let (mut conn, trip) = setup(&["Ja", "Ola", "Kuba"]);
    card(&mut conn, trip.id, "2026-05-12", 1, 10_001);
    outside(&mut conn, trip.id, 2_000, "PLN", Some(trip.people[1]), None);
    let found = settled(&conn, trip.id);
    assert_eq!(found.balances.iter().map(|b| b.balance).sum::<i64>(), 0);
    assert_eq!(found.balances.iter().map(|b| b.share).sum::<i64>(), 12_001);
    assert_eq!(found.balances.iter().map(|b| b.paid).collect::<Vec<_>>(), vec![10_001, 2_000, 0]);
    assert_eq!(found.balances.iter().map(|b| b.share).collect::<Vec<_>>(), vec![3_999, 4_001, 4_001]);
    assert_eq!(found.transfers, vec![Transfer { from: trip.people[2], to: trip.people[0], amount: 4_001 }, Transfer { from: trip.people[1], to: trip.people[0], amount: 2_001 }]);
    let (empty, none) = setup(&[]);
    assert!(query_settlement(&empty, none.id).is_none());
}

#[test]
fn shares_follow_the_split_of_each_cost_and_add_up_after_rounding() {
    let (mut conn, trip) = setup(&["Ja", "Ola", "Kuba", "Marta"]);
    let three: Vec<ShareInput> = trip.people[..3].iter().map(|id| ShareInput { participant_id: *id, amount: None }).collect();
    outside(&mut conn, trip.id, 1_000, "PLN", None, Some(three));
    let amounts = vec![ShareInput { participant_id: trip.people[1], amount: Some(700) }, ShareInput { participant_id: trip.people[2], amount: Some(301) }];
    outside(&mut conn, trip.id, 1_001, "EUR", Some(trip.people[2]), Some(amounts));
    let found = settled(&conn, trip.id);
    let share = |i: i64| found.balances[i as usize].share;
    assert_eq!(share(MARTA), 0);
    assert_eq!((share(ME), share(OLA) - 2_800, share(KUBA) - 1_204), (334, 333, 333));
    assert_eq!(found.balances.iter().map(|b| b.share).sum::<i64>(), 1_000 + 4_004);
    assert_eq!(found.balances.iter().map(|b| b.balance).sum::<i64>(), 0);
}

#[test]
fn a_repayment_lowers_the_open_balances_and_never_the_trip_total() {
    let (mut conn, trip) = setup(&["Ja", "Ola", "Kuba"]);
    card(&mut conn, trip.id, "2026-05-12", 1, 30_000);
    let before = total(&conn, trip.id);
    insert_repayment(&mut conn, &repayment(&trip, OLA, ME, 4_000, None), TODAY).unwrap();
    let found = settled(&conn, trip.id);
    assert_eq!(total(&conn, trip.id), before);
    assert_eq!(found.balances[OLA as usize].balance, -6_000);
    assert_eq!(found.balances[ME as usize].balance, 16_000);
    assert!(found.transfers.contains(&Transfer { from: trip.people[1], to: trip.people[0], amount: 6_000 }));
    assert_eq!(found.repayments.len(), 1);
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM refunds"), 0);
}

#[test]
fn a_repayment_to_me_on_an_account_refunds_my_card_payments_oldest_first() {
    let (mut conn, trip) = setup(&["Ja", "Ola", "Kuba"]);
    let march = card(&mut conn, trip.id, "2026-03-02", 1, 3_000);
    let may = card(&mut conn, trip.id, "2026-05-12", 1, 6_000);
    let before = (total(&conn, trip.id), month(&conn, 2), month(&conn, 4));
    let id = insert_repayment(&mut conn, &repayment(&trip, OLA, ME, 5_000, Some(1)), TODAY).unwrap();
    let refunded = |transaction: i64| count(&conn, &format!("SELECT COALESCE(SUM(x.amount), 0) FROM refunds r JOIN refund_lines x ON x.refund_id = r.id WHERE r.transaction_id = {transaction} AND r.trip_settlement_id = {id}"));
    assert_eq!((refunded(march), refunded(may)), (3_000, 2_000));
    assert_eq!(total(&conn, trip.id), before.0);
    assert_eq!(month(&conn, 2), (before.1.0, before.1.1 - 3_000));
    assert_eq!(month(&conn, 4), (before.2.0, before.2.1 - 2_000));
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM transactions WHERE kind = 'income'"), 0);
    let found = settled(&conn, trip.id);
    assert_eq!((found.repayments[0].account_id, found.repayments[0].account_name.as_deref()), (Some(1), Some("Main")));
    assert_eq!(found.balances[OLA as usize].balance, -3_000 + 5_000);
}

#[test]
fn a_repayment_above_what_is_left_books_the_excess_as_other_income_without_a_trip() {
    let (mut conn, trip) = setup(&["Ja", "Ola"]);
    card(&mut conn, trip.id, "2026-05-12", 1, 2_000);
    let before = (total(&conn, trip.id), month(&conn, 4));
    let id = insert_repayment(&mut conn, &repayment(&trip, OLA, ME, 2_500, Some(1)), TODAY).unwrap();
    let excess: (String, i64, Option<i64>, String) = conn
        .query_row(
            "SELECT t.kind, t.amount, l.trip_id, c.name FROM trip_settlements s JOIN transactions t ON t.id = s.excess_transaction_id
             JOIN transaction_lines l ON l.transaction_id = t.id JOIN categories c ON c.id = l.category_id WHERE s.id = ?1",
            params![id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .unwrap();
    assert_eq!(excess, ("income".into(), 500, None, "Inne przychody".into()));
    assert_eq!(total(&conn, trip.id), before.0);
    assert_eq!(month(&conn, 4), (before.1.0 + 500, before.1.1 - 2_000));
}

#[test]
fn a_repayment_into_a_euro_account_converts_to_the_account_and_each_purchase() {
    let (mut conn, trip) = setup(&["Ja", "Ola"]);
    let purchase = card(&mut conn, trip.id, "2026-05-12", 1, 8_000);
    let id = insert_repayment(&mut conn, &RepaymentInput { currency: "EUR".into(), amount: 500, ..repayment(&trip, OLA, ME, 0, Some(2)) }, TODAY).unwrap();
    let (refund, received): (i64, i64) = conn
        .query_row(
            "SELECT x.amount, p.received FROM refunds r JOIN refund_lines x ON x.refund_id = r.id JOIN refund_payouts p ON p.refund_id = r.id
             WHERE r.transaction_id = ?1 AND r.trip_settlement_id = ?2",
            params![purchase, id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!((refund, received), (2_000, 500));
}

#[test]
fn a_repayment_i_pay_is_a_trip_expense_left_out_of_the_trip_total() {
    let (mut conn, trip) = setup(&["Ja", "Ola"]);
    outside(&mut conn, trip.id, 4_000, "PLN", Some(trip.people[1]), None);
    let before = (total(&conn, trip.id), month(&conn, 4));
    let id = insert_repayment(&mut conn, &repayment(&trip, ME, OLA, 2_000, Some(1)), TODAY).unwrap();
    let payment: (String, i64, Option<i64>, String) = conn
        .query_row(
            "SELECT t.kind, t.amount, l.trip_id, c.scope || ':' || c.name FROM trip_settlements s JOIN transactions t ON t.id = s.payment_transaction_id
             JOIN transaction_lines l ON l.transaction_id = t.id JOIN categories c ON c.id = l.category_id WHERE s.id = ?1",
            params![id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .unwrap();
    assert_eq!(payment, ("expense".into(), 2_000, Some(trip.id), "trip:Inne".into()));
    assert_eq!(total(&conn, trip.id), before.0);
    assert_eq!(month(&conn, 4), (before.1.0, before.1.1 + 2_000));
    assert!(settled(&conn, trip.id).transfers.is_empty());
}

#[test]
fn a_repayment_booking_takes_no_refund_and_cannot_be_detached() {
    let (mut conn, trip) = setup(&["Ja", "Ola"]);
    outside(&mut conn, trip.id, 4_000, "PLN", Some(trip.people[1]), None);
    let id = insert_repayment(&mut conn, &repayment(&trip, ME, OLA, 3_000, Some(1)), TODAY).unwrap();
    let (payment, line): (i64, i64) = conn
        .query_row(
            "SELECT s.payment_transaction_id, l.id FROM trip_settlements s JOIN transaction_lines l ON l.transaction_id = s.payment_transaction_id WHERE s.id = ?1",
            params![id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    let payouts = vec![RefundPayoutInput { account_id: 1, amount: 1_000, received: None }];
    let refund = RefundInput { transaction_id: payment, line_id: line, date: TODAY.into(), payouts };
    assert_eq!(serde_json::to_value(crate::commands::single_transaction(&conn, payment).unwrap()).unwrap()["repayment_booking"], true);
    assert_eq!(crate::refunds::add_refund(&mut conn, &refund, TODAY).unwrap_err(), "repayment_locked");
    let general: i64 = conn.query_row("SELECT id FROM categories WHERE scope = 'general' AND kind = 'expense' AND name = 'Inne'", [], |r| r.get(0)).unwrap();
    assert_eq!(super::super::links::detach(&mut conn, line, Some(general)).unwrap_err(), "repayment_locked");
    let state: (i64, Option<i64>) = conn
        .query_row("SELECT (SELECT COUNT(*) FROM refunds), trip_id FROM transaction_lines WHERE id = ?1", params![line], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap();
    assert_eq!(state, (0, Some(trip.id)));
    edit_repayment(&mut conn, id, &repayment(&trip, ME, OLA, 2_000, Some(1)), TODAY).unwrap();
    assert_eq!(conn.query_row("SELECT COUNT(*) FROM refunds", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
}

#[test]
fn a_real_refund_still_lowers_the_trip_total() {
    let (mut conn, trip) = setup(&["Ja", "Ola"]);
    let purchase = card(&mut conn, trip.id, "2026-05-12", 1, 6_000);
    let line: i64 = conn.query_row("SELECT id FROM transaction_lines WHERE transaction_id = ?1", params![purchase], |r| r.get(0)).unwrap();
    insert_repayment(&mut conn, &repayment(&trip, OLA, ME, 1_000, Some(1)), TODAY).unwrap();
    let payouts = vec![RefundPayoutInput { account_id: 1, amount: 1_500, received: None }];
    crate::refunds::add_refund(&mut conn, &RefundInput { transaction_id: purchase, line_id: line, date: "2026-05-25".into(), payouts }, TODAY).unwrap();
    assert_eq!(total(&conn, trip.id).0, 4_500);
}

#[test]
fn deleting_or_editing_a_repayment_rebooks_its_refunds_and_transactions() {
    let (mut conn, trip) = setup(&["Ja", "Ola"]);
    card(&mut conn, trip.id, "2026-05-12", 1, 2_000);
    let id = insert_repayment(&mut conn, &repayment(&trip, OLA, ME, 3_000, Some(1)), TODAY).unwrap();
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM refunds"), 1);
    edit_repayment(&mut conn, id, &repayment(&trip, OLA, ME, 1_000, Some(1)), TODAY).unwrap();
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM transactions WHERE kind = 'income'"), 0);
    assert_eq!(count(&conn, "SELECT SUM(amount) FROM refund_lines"), 1_000);
    edit_repayment(&mut conn, id, &repayment(&trip, OLA, ME, 1_000, None), TODAY).unwrap();
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM refunds"), 0);
    edit_repayment(&mut conn, id, &repayment(&trip, ME, OLA, 700, Some(1)), TODAY).unwrap();
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM transactions"), 2);
    remove_repayment(&mut conn, id).unwrap();
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM transactions"), 1);
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM trip_settlements"), 0);
}

#[test]
fn bookings_of_a_repayment_are_locked_outside_the_trip() {
    let (mut conn, trip) = setup(&["Ja", "Ola"]);
    let purchase = card(&mut conn, trip.id, "2026-05-12", 1, 2_000);
    let line: i64 = conn.query_row("SELECT id FROM transaction_lines WHERE transaction_id = ?1", params![purchase], |r| r.get(0)).unwrap();
    let id = insert_repayment(&mut conn, &repayment(&trip, OLA, ME, 2_500, Some(1)), TODAY).unwrap();
    let excess: i64 = conn.query_row("SELECT excess_transaction_id FROM trip_settlements WHERE id = ?1", params![id], |r| r.get(0)).unwrap();
    let refund: i64 = conn.query_row("SELECT id FROM refunds WHERE trip_settlement_id = ?1", params![id], |r| r.get(0)).unwrap();
    assert_eq!(remove_transaction(&mut conn, excess).unwrap_err(), "repayment_locked");
    assert_eq!(remove_transaction(&mut conn, purchase).unwrap_err(), "repayment_locked");
    assert_eq!(crate::refunds::remove_refund(&mut conn, refund).unwrap_err(), "repayment_locked");
    let edit = TransactionInput {
        kind: "income".into(),
        date: "2026-05-20".into(),
        description: "x".into(),
        account_id: 1,
        to_account_id: None,
        amount: 600,
        amount_to: None,
        lines: vec![LineInput { amount: 600, category_id: Some(crate::refunds::other_income(&conn).unwrap()), ..Default::default() }],
    };
    assert_eq!(save_transaction(&mut conn, Some(excess), &edit).unwrap_err(), "repayment_locked");
    let general: i64 = conn.query_row("SELECT id FROM categories WHERE scope = 'general' AND kind = 'expense' AND name = 'Inne'", [], |r| r.get(0)).unwrap();
    assert_eq!(super::super::links::detach(&mut conn, line, Some(general)).unwrap_err(), "repayment_locked");
}

#[test]
fn a_repayment_is_checked_before_anything_is_saved() {
    let (mut conn, trip) = setup(&["Ja", "Ola", "Kuba"]);
    let attempt = |conn: &mut Connection, input: RepaymentInput| insert_repayment(conn, &input, TODAY).unwrap_err();
    assert_eq!(attempt(&mut conn, repayment(&trip, OLA, OLA, 100, None)), "repayment_same_person");
    assert_eq!(attempt(&mut conn, repayment(&trip, OLA, KUBA, 100, Some(1))), "repayment_account_needs_me");
    assert_eq!(attempt(&mut conn, repayment(&trip, OLA, ME, 0, None)), "repayment_amount_positive");
    assert_eq!(attempt(&mut conn, RepaymentInput { from_participant: 999, ..repayment(&trip, OLA, ME, 100, None) }), "invalid_participant");
    assert_eq!(attempt(&mut conn, RepaymentInput { date: "2027-01-05".into(), ..repayment(&trip, OLA, ME, 100, Some(1)) }), "date_in_future");
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM trip_settlements"), 0);
}

#[test]
fn deleting_a_trip_deletes_its_repayments_and_their_bookings() {
    let (mut conn, trip) = setup(&["Ja", "Ola"]);
    card(&mut conn, trip.id, "2026-05-12", 1, 2_000);
    insert_repayment(&mut conn, &repayment(&trip, OLA, ME, 2_500, Some(1)), TODAY).unwrap();
    insert_repayment(&mut conn, &repayment(&trip, ME, OLA, 300, Some(1)), TODAY).unwrap();
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM transactions"), 3);
    assert_eq!(query_trip(&conn, trip.id).unwrap().linked_count, 1);
    remove_trip(&mut conn, trip.id).unwrap();
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM transactions"), 1);
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM refunds"), 0);
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM trip_settlements"), 0);
}

#[test]
fn the_rounding_remainder_goes_to_the_largest_weight() {
    assert_eq!(split_value(433, &[(1, 0), (2, 50), (3, 50)]), vec![(1, 0), (2, 216), (3, 217)]);
    assert_eq!(split_value(100, &[(1, 1), (2, 1), (3, 1)]), vec![(1, 34), (2, 33), (3, 33)]);
    assert_eq!(split_value(1_000, &[(1, 10), (2, 30), (3, 0)]), vec![(1, 250), (2, 750), (3, 0)]);
    assert_eq!(split_value(101, &[(1, 0), (2, 1), (3, 2)]), vec![(1, 0), (2, 34), (3, 67)]);
    assert!(split_value(100, &[(1, 0), (2, 0)]).is_empty());
}

#[test]
fn the_note_and_the_category_totals_are_part_of_the_trip() {
    let (mut conn, trip) = setup(&[]);
    card(&mut conn, trip.id, "2026-05-12", 1, 2_000);
    outside(&mut conn, trip.id, 100, "EUR", None, None);
    crate::trips::save_note(&conn, trip.id, "Adapter.\nTickets.\n").unwrap();
    let value = serde_json::to_value(query_trip(&conn, trip.id).unwrap()).unwrap();
    assert_eq!(value["note"], "Adapter.\nTickets.");
    let categories: Vec<(String, i64)> =
        value["categories"].as_array().unwrap().iter().map(|c| (c["name"].as_str().unwrap().to_string(), c["amount"].as_i64().unwrap())).collect();
    assert_eq!(categories, vec![("Transport".to_string(), 2_000), ("Jedzenie".to_string(), 400)]);
}

#[test]
fn a_repayment_without_a_stored_rate_takes_the_rate_of_its_time_and_never_its_own() {
    let (mut conn, trip) = setup(&["Ja", "Ola"]);
    conn.execute_batch(
        "DELETE FROM exchange_rates;
         INSERT INTO transactions (kind, date, description, account_id, amount, rate_to_base) VALUES ('income', '2026-05-01', 'x', 2, 100, 4.3);",
    )
    .unwrap();
    let euro = RepaymentInput { currency: "EUR".into(), ..repayment(&trip, ME, OLA, 2_000, Some(2)) };
    let id = insert_repayment(&mut conn, &euro, TODAY).unwrap();
    let rates = |conn: &Connection| -> (f64, f64) {
        conn.query_row(
            "SELECT s.rate_to_base, t.rate_to_base FROM trip_settlements s JOIN transactions t ON t.id = s.payment_transaction_id WHERE s.id = ?1",
            params![id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap()
    };
    assert_eq!(rates(&conn), (4.3, 4.3));
    conn.execute("UPDATE transactions SET rate_to_base = 9.9 WHERE id = (SELECT payment_transaction_id FROM trip_settlements WHERE id = ?1)", params![id]).unwrap();
    edit_repayment(&mut conn, id, &RepaymentInput { date: "2026-05-21".into(), ..euro }, TODAY).unwrap();
    assert_eq!(rates(&conn), (4.3, 4.3));
}
