use super::*;
use crate::assets;
use crate::commands::{
    LineFilter, LineInput, UndoLog, account_balance, budget_rows, find_transactions, merge, net_worth, query_accounts, query_categories, query_category_months,
    query_year_months, read_transactions, remove_account, remove_category, remove_transaction, save_transaction, single_transaction, suggestions, summary,
    write_account, write_transaction, year_budget_rows, year_summary_total,
};
use crate::{bills, db, maintenance, recurring};
use rusqlite::types::Value as SqlValue;
use serde::Serialize;
use serde_json::{Value, json};

const TODAY: &str = "2026-11-30";
const PKO: i64 = 1;
const REVOLUT: i64 = 2;
const CASH: i64 = 3;
const WISE: i64 = 4;
const MONZO: i64 = 5;
const CLOSED: i64 = 6;
const FLAT: i64 = 1;
const HOUSE: i64 = 2;

struct World {
    conn: Connection,
    food: i64,
    health: i64,
    capital: i64,
    salary: i64,
    power: i64,
    repairs: i64,
}

fn category(conn: &Connection, name: &str) -> i64 {
    conn.query_row("SELECT id FROM categories WHERE name = ?1", params![name], |r| r.get(0)).unwrap()
}

fn setup() -> World {
    let conn = db::open(std::path::Path::new(":memory:")).unwrap();
    db::seed_categories(&conn, "pl").unwrap();
    conn.execute_batch(
        "INSERT INTO accounts (id, name, type, currency, opening_balance, opening_date, archived_at) VALUES
            (1, 'PKO', 'current', 'PLN', 100000, '2025-01-01', NULL),
            (2, 'Revolut', 'current', 'EUR', 0, '2025-01-01', NULL),
            (3, 'Gotówka Łódź', 'cash', 'PLN', 0, '2025-01-01', NULL),
            (4, 'Wise', 'savings', 'USD', 0, '2025-01-01', NULL),
            (5, 'Monzo', 'current', 'GBP', 0, '2025-01-01', NULL),
            (6, 'Closed', 'current', 'PLN', 0, '2025-01-01', '2026-01-01');
         INSERT INTO exchange_rates (currency, date, rate) VALUES
            ('EUR', '2025-01-01', 4.0), ('EUR', '2026-03-01', 4.5), ('EUR', '2026-04-01', 4.2537), ('USD', '2025-01-01', 3.5);
         INSERT INTO assets (id, kind, role, name, currency) VALUES
            (1, 'real_estate', 'rental', 'Flat', 'PLN'), (2, 'real_estate', 'own_use', 'House', 'PLN');
         UPDATE categories SET expense_class = 'capital' WHERE name = 'Nieregularne';",
    )
    .unwrap();
    World {
        food: category(&conn, "Jedzenie"),
        health: category(&conn, "Zdrowie"),
        capital: category(&conn, "Nieregularne"),
        salary: category(&conn, "Wynagrodzenie"),
        power: category(&conn, "Prąd"),
        repairs: category(&conn, "Remonty"),
        conn,
    }
}

fn line(amount: i64, category_id: i64) -> LineInput {
    LineInput { id: None, amount, category_id: Some(category_id), asset_id: None, increases_asset_value: false, ..Default::default() }
}

fn transaction(kind: &str, date: &str, account_id: i64, lines: Vec<LineInput>) -> TransactionInput {
    TransactionInput {
        kind: kind.into(),
        date: date.into(),
        description: String::new(),
        account_id,
        to_account_id: None,
        amount: lines.iter().map(|l| l.amount).sum(),
        amount_to: None,
        lines,
    }
}

fn save(conn: &mut Connection, input: &TransactionInput) -> (i64, Vec<i64>) {
    let id = save_transaction(conn, None, input).unwrap();
    (id, saved_lines(conn, id))
}

fn buy(conn: &mut Connection, date: &str, account_id: i64, lines: &[(i64, i64)]) -> (i64, Vec<i64>) {
    save(conn, &transaction("expense", date, account_id, lines.iter().map(|(amount, category)| line(*amount, *category)).collect()))
}

fn saved_lines(conn: &Connection, id: i64) -> Vec<i64> {
    let mut stmt = conn.prepare("SELECT id FROM transaction_lines WHERE transaction_id = ?1 ORDER BY id").unwrap();
    stmt.query_map(params![id], |r| r.get(0)).unwrap().collect::<rusqlite::Result<_>>().unwrap()
}

fn request(transaction_id: i64, date: &str, line_id: i64, payouts: &[(i64, i64, Option<i64>)]) -> RefundInput {
    RefundInput {
        transaction_id,
        line_id,
        date: date.into(),
        payouts: payouts.iter().map(|(account_id, amount, received)| RefundPayoutInput { account_id: *account_id, amount: *amount, received: *received }).collect(),
    }
}

pub(crate) fn insert_older_refund(conn: &Connection, transaction_id: i64, date: &str, lines: &[(i64, i64)], payouts: &[(i64, i64, i64)]) -> i64 {
    assert!(lines.len() > 1);
    assert_eq!(lines.iter().map(|l| l.1).sum::<i64>(), payouts.iter().map(|p| p.1).sum::<i64>());
    conn.execute("INSERT INTO refunds (transaction_id, date) VALUES (?1, ?2)", params![transaction_id, date]).unwrap();
    let id = conn.last_insert_rowid();
    for (line_id, amount) in lines {
        let left: i64 = conn
            .query_row(&format!("SELECT l.amount - {LINE_REFUNDED} FROM transaction_lines l WHERE l.id = ?1 AND l.transaction_id = ?2"), params![line_id, transaction_id], |r| r.get(0))
            .unwrap();
        assert!(*amount <= left);
        conn.execute("INSERT INTO refund_lines (refund_id, line_id, amount) VALUES (?1, ?2, ?3)", params![id, line_id, amount]).unwrap();
    }
    for (account_id, amount, received) in payouts {
        conn.execute("INSERT INTO refund_payouts (refund_id, account_id, amount, received) VALUES (?1, ?2, ?3, ?4)", params![id, account_id, amount, received]).unwrap();
    }
    id
}

fn refund(conn: &mut Connection, transaction_id: i64, date: &str, line_id: i64, amount: i64, account_id: i64) -> i64 {
    add_refund(conn, &request(transaction_id, date, line_id, &[(account_id, amount, None)]), TODAY).unwrap()
}

fn figure(value: &impl Serialize) -> Value {
    serde_json::to_value(value).unwrap()
}

fn month(conn: &Connection, month: &str) -> Value {
    figure(&summary(conn, month).unwrap())
}

fn expenses(conn: &Connection, label: &str) -> (i64, i64, i64) {
    let found = month(conn, label);
    let number = |key: &str| found[key].as_i64().unwrap();
    (number("income"), number("operating_expenses"), number("capital_expenses"))
}

fn balance(conn: &Connection, account_id: i64, date: &str) -> i64 {
    account_balance(conn, account_id, date).unwrap()
}

fn rows(conn: &Connection, sql: &str) -> Vec<Vec<SqlValue>> {
    let mut stmt = conn.prepare(sql).unwrap();
    let count = stmt.column_count();
    stmt.query_map([], |r| (0..count).map(|i| r.get(i)).collect()).unwrap().collect::<rusqlite::Result<_>>().unwrap()
}

fn stored(conn: &Connection) -> Vec<Vec<Vec<SqlValue>>> {
    [
        "SELECT * FROM transactions ORDER BY id",
        "SELECT * FROM transaction_lines ORDER BY id",
        "SELECT * FROM transaction_tags ORDER BY 1, 2",
        "SELECT * FROM bill_payment_overrides ORDER BY 1, 2",
        "SELECT * FROM refunds ORDER BY id",
        "SELECT * FROM refund_lines ORDER BY 1, 2",
        "SELECT * FROM refund_payouts ORDER BY 1, 2",
        "SELECT id, currency, archived_at FROM accounts ORDER BY id",
    ]
    .iter()
    .map(|sql| rows(conn, sql))
    .collect()
}

fn count(conn: &Connection, table: &str) -> i64 {
    conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0)).unwrap()
}

fn shown(conn: &Connection, id: i64) -> Value {
    figure(&single_transaction(conn, id).unwrap())
}

fn edit_of(conn: &Connection, id: i64) -> TransactionInput {
    let mut found = shown(conn, id);
    for line in found["lines"].as_array_mut().unwrap() {
        line.as_object_mut().unwrap().retain(|key, _| ["id", "amount", "category_id", "asset_id", "increases_asset_value"].contains(&key.as_str()));
    }
    serde_json::from_value(found).unwrap()
}

#[test]
fn a_refund_lowers_the_original_month_and_year_and_pays_on_its_own_date() {
    let World { mut conn, food, .. } = setup();
    let (purchase, lines) = buy(&mut conn, "2025-11-10", PKO, &[(10000, food)]);
    assert_eq!(expenses(&conn, "2025-11"), (0, 10000, 0));

    refund(&mut conn, purchase, "2026-01-20", lines[0], 4000, CASH);
    assert_eq!(expenses(&conn, "2025-11"), (0, 6000, 0));
    assert_eq!(expenses(&conn, "2026-01"), (0, 0, 0));
    assert_eq!(figure(&year_summary_total(&conn, 2025).unwrap())["operating_expenses"], 6000);
    let next_year = figure(&year_summary_total(&conn, 2026).unwrap());
    assert_eq!((&next_year["income"], &next_year["operating_expenses"], &next_year["net_worth_change"]), (&json!(0), &json!(0), &json!(4000)));
    assert_eq!(["2026-01-19", "2026-01-20", "2026-01-21"].map(|date| balance(&conn, CASH, date)), [0, 4000, 4000]);
    assert_eq!(balance(&conn, PKO, "2026-12-31"), 90000);
    assert_eq!(["2025-11-09", "2025-11-10", "2026-01-19", "2026-01-20"].map(|date| net_worth(&conn, date).unwrap().0), [100000, 90000, 90000, 94000]);

    refund(&mut conn, purchase, "2026-02-01", lines[0], 6000, PKO);
    assert_eq!(expenses(&conn, "2025-11"), (0, 0, 0));
    assert_eq!(expenses(&conn, "2026-02"), (0, 0, 0));
    assert_eq!(figure(&year_summary_total(&conn, 2025).unwrap())["operating_expenses"], 0);
    assert!(query_category_months(&conn, "2025-01", "2026-12", &LineFilter::default()).unwrap().is_empty());
    assert_eq!(count(&conn, "line_values"), 0);
    assert_eq!(["2026-01-31", "2026-02-01"].map(|date| balance(&conn, PKO, date)), [90000, 96000]);
    assert_eq!(net_worth(&conn, "2026-02-01").unwrap().0, 100000);

    let february = figure(&query_accounts(&conn, "2026-02", None).unwrap());
    let changes: Vec<(i64, i64)> =
        february.as_array().unwrap().iter().filter(|a| a["currency"] == "PLN").map(|a| (a["balance"].as_i64().unwrap(), a["month_change"].as_i64().unwrap())).collect();
    assert_eq!(changes, vec![(4000, 0), (96000, 6000), (0, 0)]);
}

#[test]
fn the_month_summary_uses_net_amounts_for_the_result_cash_flow_savings_and_budget() {
    let World { mut conn, food, capital, salary, .. } = setup();
    save(&mut conn, &transaction("income", "2026-08-01", PKO, vec![line(20000, salary)]));
    let (purchase, lines) = buy(&mut conn, "2026-08-02", PKO, &[(9000, food), (5000, capital)]);
    conn.execute("INSERT INTO budgets (month, category_id, planned) VALUES ('2026-08', ?1, 10000)", params![food]).unwrap();
    let figures = |conn: &Connection| {
        let found = month(conn, "2026-08");
        ["income", "operating_expenses", "capital_expenses", "result", "cash_flow", "left_in_budget"].map(|key| found[key].as_i64().unwrap())
    };
    assert_eq!(figures(&conn), [20000, 9000, 5000, 11000, 6000, -4000]);
    insert_older_refund(&conn, purchase, "2026-09-01", &[(lines[0], 4500), (lines[1], 5000)], &[(PKO, 9500, 9500)]);
    assert_eq!(figures(&conn), [20000, 4500, 0, 15500, 15500, 5500]);
    assert_eq!(month(&conn, "2026-08")["savings_rate"], 0.775);
    let months = figure(&query_year_months(&conn, 2026, &LineFilter::default()).unwrap());
    assert_eq!((&months[7]["operating_expenses"], &months[7]["capital_expenses"]), (&json!(4500), &json!(0)));
    assert_eq!((&months[8]["income"], &months[8]["operating_expenses"], &months[8]["net_worth_change"]), (&json!(0), &json!(0), &json!(9500)));
    let cells = figure(&query_category_months(&conn, "2026-08", "2026-09", &LineFilter::default()).unwrap());
    let totals: Vec<(i64, &str, i64)> =
        cells.as_array().unwrap().iter().map(|c| (c["category_id"].as_i64().unwrap(), c["month"].as_str().unwrap(), c["total"].as_i64().unwrap())).collect();
    assert_eq!(totals, vec![(food, "2026-08", 4500), (salary, "2026-08", 20000)]);
}

#[test]
fn the_budget_uses_net_amounts_and_its_average_skips_fully_refunded_months() {
    let World { mut conn, food, .. } = setup();
    buy(&mut conn, "2026-06-10", PKO, &[(3000, food)]);
    let (july, july_lines) = buy(&mut conn, "2026-07-10", PKO, &[(12000, food)]);
    let (august, august_lines) = buy(&mut conn, "2026-08-10", PKO, &[(9000, food)]);
    let budget = |conn: &Connection, label: &str| {
        let found = figure(&budget_rows(conn, label).unwrap());
        let row = found.as_array().unwrap().iter().find(|r| r["category_id"] == food).unwrap();
        ["actual", "previous_actual", "average"].map(|key| row[key].as_i64().unwrap())
    };
    assert_eq!(budget(&conn, "2026-09"), [0, 9000, 8000]);
    let full = refund(&mut conn, july, "2026-10-01", july_lines[0], 12000, PKO);
    assert_eq!(budget(&conn, "2026-09"), [0, 9000, 6000]);
    assert_eq!(budget(&conn, "2026-07"), [0, 3000, 3000]);
    refund(&mut conn, august, "2026-10-01", august_lines[0], 4500, PKO);
    assert_eq!(budget(&conn, "2026-09"), [0, 4500, 3750]);
    assert_eq!(budget(&conn, "2026-08"), [4500, 0, 3000]);
    assert_eq!(budget(&conn, "2026-10"), [0, 0, 3750]);
    let year = figure(&year_budget_rows(&conn, 2026).unwrap());
    assert_eq!(year["rows"].as_array().unwrap().iter().find(|r| r["category_id"] == food).unwrap()["actual"], 7500);
    remove_refund(&mut conn, full).unwrap();
    assert_eq!(budget(&conn, "2026-09"), [0, 4500, 6500]);
}

#[test]
fn property_figures_are_net_and_a_fully_refunded_outlay_is_not_listed() {
    let World { mut conn, salary, power, repairs, .. } = setup();
    conn.execute("INSERT INTO asset_valuations (asset_id, date, value) VALUES (1, '2026-01-01', 100000)", []).unwrap();
    let on = |amount, category, asset| LineInput { asset_id: Some(asset), ..line(amount, category) };
    save(&mut conn, &transaction("income", "2026-03-01", PKO, vec![on(50000, salary, FLAT)]));
    let (purchase, lines) =
        save(&mut conn, &transaction("expense", "2026-03-02", PKO, vec![on(12000, power, FLAT), on(8000, repairs, FLAT), on(2400, power, HOUSE), on(6000, repairs, FLAT)]));
    let month_rows = |conn: &Connection| figure(&assets::query_property_month(conn, "2026-03").unwrap());
    let before = month_rows(&conn);
    assert_eq!(["costs", "capex", "result"].map(|key| before["rows"][0][key].as_i64().unwrap()), [12000, 14000, 38000]);

    insert_older_refund(&conn, purchase, "2026-07-01", &[(lines[0], 3000), (lines[1], 8000), (lines[2], 2400), (lines[3], 1000)], &[(CASH, 14400, 14400)]);
    let after = month_rows(&conn);
    assert_eq!(["income", "costs", "capex", "result"].map(|key| after["rows"][0][key].as_i64().unwrap()), [50000, 9000, 5000, 41000]);
    assert_eq!(["costs", "capex"].map(|key| after["rows"][1][key].as_i64().unwrap()), [0, 0]);
    assert_eq!(
        ["rental_income", "rental_costs", "rental_capex", "rental_result", "own_use_costs"].map(|key| after["totals"][key].as_i64().unwrap()),
        [50000, 9000, 5000, 41000, 0]
    );
    let july = figure(&assets::query_property_month(&conn, "2026-07").unwrap());
    assert!(july["rows"].as_array().unwrap().iter().all(|row| ["income", "costs", "capex"].iter().all(|key| row[*key] == 0)));

    let detail = figure(&assets::query_property_detail(&conn, FLAT, "2026-03").unwrap());
    assert_eq!(["income", "costs", "capex", "result"].map(|key| detail[key][11].as_i64().unwrap()), [50000, 9000, 5000, 41000]);
    assert_eq!(["costs", "capex", "result", "average_costs"].map(|key| detail["totals"][key].as_i64().unwrap()), [9000, 5000, 41000, 750]);
    let outlays: Vec<i64> = detail["capex_lines"].as_array().unwrap().iter().map(|l| l["amount"].as_i64().unwrap()).collect();
    assert_eq!(outlays, vec![5000]);
    let matrix: Vec<(&str, i64)> = detail["rows"].as_array().unwrap().iter().map(|r| (r["name"].as_str().unwrap(), r["total"].as_i64().unwrap())).collect();
    assert_eq!(matrix, vec![("Wynagrodzenie", 50000), ("Prąd", 9000)]);
    assert_eq!((&detail["value"], &detail["yield_rate"]), (&json!(100000), &json!(0.41)));
    let comparison: Vec<(i64, i64)> = detail["comparison"].as_array().unwrap().iter().map(|r| (r["asset_id"].as_i64().unwrap(), r["costs"].as_i64().unwrap())).collect();
    assert_eq!(comparison, vec![(FLAT, 9000), (HOUSE, 0)]);
}

#[test]
fn only_saved_expenses_dated_up_to_today_can_be_refunded() {
    let World { mut conn, food, salary, .. } = setup();
    let (purchase, lines) = buy(&mut conn, "2026-03-10", PKO, &[(10000, food)]);
    let (income, income_lines) = save(&mut conn, &transaction("income", "2026-03-10", PKO, vec![line(500, salary)]));
    let transfer = TransactionInput { to_account_id: Some(CASH), amount: 500, ..transaction("transfer", "2026-03-10", PKO, vec![]) };
    let (transfer, _) = save(&mut conn, &transfer);
    let sale = assets::DisposalInput { disposal: "sold".into(), date: "2026-03-10".into(), price: Some(500), account_id: Some(PKO), note: String::new() };
    assets::dispose_asset(&mut conn, HOUSE, &sale, TODAY).unwrap();
    let sold: i64 = conn.query_row("SELECT sale_transaction_id FROM assets WHERE id = 2", [], |r| r.get(0)).unwrap();
    let (future, future_lines) = buy(&mut conn, "2026-12-01", PKO, &[(700, food)]);
    let check = |conn: &mut Connection, id: i64, date: &str, line_id: i64| {
        add_refund(conn, &request(id, date, line_id, &[(PKO, 500, None)]), TODAY).unwrap_err()
    };
    assert_eq!(check(&mut conn, 999, TODAY, lines[0]), "not_found");
    assert_eq!(check(&mut conn, income, TODAY, income_lines[0]), "refund_only_expenses");
    assert_eq!(check(&mut conn, transfer, TODAY, 1), "refund_only_expenses");
    assert_eq!(check(&mut conn, sold, TODAY, 1), "refund_only_expenses");
    assert_eq!(check(&mut conn, future, "2026-12-01", future_lines[0]), "refund_purchase_in_future");
    assert_eq!(check(&mut conn, purchase, "2026-02-30", lines[0]), "invalid_date");
    assert_eq!(check(&mut conn, purchase, "2026-03-09", lines[0]), "refund_before_purchase");
    assert_eq!(check(&mut conn, purchase, "2026-12-01", lines[0]), "refund_in_future");
    assert_eq!(count(&conn, "refunds"), 0);

    refund(&mut conn, purchase, "2026-03-10", lines[0], 500, PKO);
    refund(&mut conn, purchase, TODAY, lines[0], 500, PKO);
    assert_eq!(expenses(&conn, "2026-03"), (500, 9000, 0));
}

#[test]
fn a_refund_covers_one_line_and_stays_within_what_is_left_on_it() {
    let World { mut conn, food, health, .. } = setup();
    let (purchase, lines) = buy(&mut conn, "2026-03-10", REVOLUT, &[(6000, food), (4000, health)]);
    let (other, other_lines) = buy(&mut conn, "2026-03-10", REVOLUT, &[(1000, food)]);
    let check = |conn: &mut Connection, line_id: i64, amount: i64| add_refund(conn, &request(purchase, TODAY, line_id, &[(REVOLUT, amount, None)]), TODAY);
    for line_id in [0, -1, 999, other_lines[0]] {
        assert_eq!(check(&mut conn, line_id, 100).unwrap_err(), "refund_line_invalid");
    }
    for amount in [0, -100, i64::MIN] {
        assert_eq!(check(&mut conn, lines[0], amount).unwrap_err(), "refund_payout_required");
    }
    assert_eq!((count(&conn, "refunds"), count(&conn, "refund_lines"), count(&conn, "refund_payouts")), (0, 0, 0));

    check(&mut conn, lines[0], 2500).unwrap();
    assert_eq!(rows(&conn, "SELECT line_id, amount FROM refund_lines"), vec![vec![SqlValue::Integer(lines[0]), SqlValue::Integer(2500)]]);
    check(&mut conn, lines[0], 3500).unwrap();
    assert_eq!(check(&mut conn, lines[0], 1).unwrap_err(), "refund_line_invalid");
    check(&mut conn, lines[1], 4000).unwrap();
    assert_eq!(check(&mut conn, lines[0], 1).unwrap_err(), "refund_nothing_left");
    assert_eq!(check(&mut conn, other_lines[0], 1).unwrap_err(), "refund_nothing_left");
    assert_eq!((count(&conn, "refunds"), count(&conn, "refund_lines")), (3, 3));
    assert_eq!(expenses(&conn, "2026-03").1, 4500);

    conn.execute("UPDATE transaction_lines SET to_account_id = 3 WHERE id = ?1", params![other_lines[0]]).unwrap();
    let blocked = request(other, TODAY, other_lines[0], &[(REVOLUT, 100, None)]);
    assert_eq!(add_refund(&mut conn, &blocked, TODAY).unwrap_err(), "refund_nothing_left");
    conn.execute("INSERT INTO transaction_lines (transaction_id, amount, category_id) VALUES (?1, 50, ?2)", params![other, food]).unwrap();
    assert_eq!(add_refund(&mut conn, &blocked, TODAY).unwrap_err(), "refund_line_invalid");
}

#[test]
fn the_request_needs_one_line_and_the_old_shape_is_refused() {
    let request = |line: Value| {
        let mut input = json!({ "transaction_id": 1, "date": TODAY, "payouts": [{ "account_id": 1, "amount": 100, "received": null }] });
        input.as_object_mut().unwrap().extend(line.as_object().unwrap().clone());
        serde_json::from_value::<RefundInput>(input)
    };
    assert_eq!(request(json!({ "line_id": 7 })).unwrap().line_id, 7);
    for line in [json!({}), json!({ "line_id": null }), json!({ "line_id": [7] }), json!({ "lines": [{ "line_id": 7, "amount": 100 }] })] {
        assert!(request(line).is_err());
    }
}

#[test]
fn the_same_request_sent_twice_never_refunds_more_than_what_is_left() {
    let World { mut conn, food, health, .. } = setup();
    let (purchase, lines) = buy(&mut conn, "2026-03-10", PKO, &[(6000, food), (4000, health)]);
    let mut twice = |line_id: i64, payouts: &[(i64, i64, Option<i64>)]| {
        let input = request(purchase, TODAY, line_id, payouts);
        add_refund(&mut conn, &input, TODAY).unwrap();
        let before = stored(&conn);
        let error = add_refund(&mut conn, &input, TODAY).unwrap_err();
        assert_eq!(stored(&conn), before);
        error
    };
    assert_eq!(twice(lines[0], &[(PKO, 4000, None), (CASH, 1000, None)]), "refund_above_left|1000|PLN|Jedzenie");
    assert_eq!(twice(lines[0], &[(PKO, 2500, None)]), "refund_line_invalid");
    assert_eq!(twice(lines[1], &[(CASH, 4000, None)]), "refund_nothing_left");
}

#[test]
fn older_refunds_of_several_lines_limit_the_new_ones() {
    let World { mut conn, food, health, .. } = setup();
    let (purchase, lines) = buy(&mut conn, "2026-03-10", PKO, &[(6000, food), (4000, health), (500, food)]);
    let older = insert_older_refund(&conn, purchase, "2026-04-01", &[(lines[0], 1000), (lines[1], 4000)], &[(PKO, 5000, 5000)]);
    let check = |conn: &mut Connection, line_id: i64, amount: i64| add_refund(conn, &request(purchase, TODAY, line_id, &[(PKO, amount, None)]), TODAY);
    assert_eq!(check(&mut conn, lines[1], 1).unwrap_err(), "refund_line_invalid");
    check(&mut conn, lines[0], 5000).unwrap();
    assert_eq!(expenses(&conn, "2026-03").1, 500);
    let mut log = UndoLog::default();
    let token = log.push("anna", remove_refund(&mut conn, older).unwrap());
    check(&mut conn, lines[1], 1).unwrap();
    assert_eq!(log.undo(&mut conn, "anna", token).unwrap_err(), "refund_undo_conflict");
    assert_eq!(expenses(&conn, "2026-03").1, 1000 + 3999 + 500);
}

#[test]
fn edits_keep_every_line_of_an_older_refund_of_several_lines() {
    let World { mut conn, food, health, .. } = setup();
    let (purchase, lines) = buy(&mut conn, "2026-03-10", PKO, &[(6000, food), (4000, health), (500, food)]);
    insert_older_refund(&conn, purchase, "2026-04-01", &[(lines[0], 1000), (lines[1], 2000)], &[(PKO, 3000, 3000)]);
    let edit = |conn: &mut Connection, change: &dyn Fn(&mut TransactionInput)| {
        let mut input = edit_of(conn, purchase);
        change(&mut input);
        input.amount = input.lines.iter().map(|l| l.amount).sum();
        save_transaction(conn, Some(purchase), &input)
    };
    let before = stored(&conn);
    assert_eq!(edit(&mut conn, &|input| drop(input.lines.remove(0))).unwrap_err(), "refunded_line_removed|1000|PLN|Jedzenie");
    assert_eq!(edit(&mut conn, &|input| drop(input.lines.remove(1))).unwrap_err(), "refunded_line_removed|2000|PLN|Zdrowie");
    assert_eq!(edit(&mut conn, &|input| input.lines[1].amount = 1999).unwrap_err(), "amount_below_refund|2000|PLN|Zdrowie");
    assert_eq!(edit(&mut conn, &|input| input.date = "2026-04-02".into()).unwrap_err(), "date_after_refund|2026-04-01");
    assert_eq!(stored(&conn), before);
    edit(&mut conn, &|input| {
        input.lines.truncate(2);
        input.lines[0].amount = 1000;
        input.lines[1].amount = 2001;
    })
    .unwrap();
    assert_eq!((saved_lines(&conn, purchase), expenses(&conn, "2026-03").1), (lines[..2].to_vec(), 1));
}

#[test]
fn payouts_go_to_one_to_four_active_accounts_and_their_sum_is_the_refund() {
    let World { mut conn, food, .. } = setup();
    let (purchase, lines) = buy(&mut conn, "2026-05-01", PKO, &[(10000, food)]);
    conn.execute("INSERT INTO accounts (id, name, type, currency, opening_date) VALUES (7, 'Card', 'loan', 'PLN', '2025-01-01')", []).unwrap();
    let check = |conn: &mut Connection, payouts: &[(i64, i64, Option<i64>)]| add_refund(conn, &request(purchase, "2026-05-05", lines[0], payouts), TODAY).unwrap_err();
    assert_eq!(check(&mut conn, &[]), "account_required");
    assert_eq!(check(&mut conn, &[(999, 10000, None)]), "account_required");
    assert_eq!(check(&mut conn, &[(CLOSED, 10000, None)]), "account_archived");
    assert_eq!(check(&mut conn, &[(PKO, 5000, None), (PKO, 5000, None)]), "refund_account_repeated");
    let five = [(PKO, 2000, None), (CASH, 2000, None), (7, 2000, None), (REVOLUT, 2000, Some(400)), (WISE, 2000, Some(500))];
    assert_eq!(check(&mut conn, &five), "refund_too_many_accounts");
    assert_eq!(check(&mut conn, &[(PKO, 10000, None), (CASH, 0, None)]), "refund_payout_required");
    assert_eq!(check(&mut conn, &[(PKO, 11000, None), (CASH, -1000, None)]), "refund_payout_required");
    assert_eq!(check(&mut conn, &[(REVOLUT, 10000, None)]), "refund_received_required");
    assert_eq!(check(&mut conn, &[(REVOLUT, 10000, Some(0))]), "refund_received_required");
    let above = "refund_above_left|10000|PLN|Jedzenie";
    assert_eq!(check(&mut conn, &[(PKO, 10500, None), (CASH, 100, None)]), above);
    assert_eq!(check(&mut conn, &[(PKO, i64::MAX, None), (CASH, 1, None)]), above);
    assert_eq!(check(&mut conn, &[(PKO, i64::MAX, None), (CASH, i64::MAX, None), (7, 10002, None)]), above);
    assert_eq!((count(&conn, "refunds"), count(&conn, "refund_lines"), count(&conn, "refund_payouts")), (0, 0, 0));

    let four = [(PKO, 4000, Some(1)), (REVOLUT, 3000, Some(700)), (WISE, 2000, Some(550)), (MONZO, 1000, Some(200))];
    add_refund(&mut conn, &request(purchase, "2026-05-05", lines[0], &four), TODAY).unwrap();
    assert_eq!(rows(&conn, "SELECT line_id, amount FROM refund_lines"), vec![vec![SqlValue::Integer(lines[0]), SqlValue::Integer(10000)]]);
    assert_eq!([PKO, REVOLUT, WISE, MONZO].map(|id| balance(&conn, id, "2026-05-04")), [90000, 0, 0, 0]);
    assert_eq!([PKO, REVOLUT, WISE, MONZO].map(|id| balance(&conn, id, "2026-05-05")), [94000, 700, 550, 200]);
    assert_eq!(expenses(&conn, "2026-05"), (0, 0, 0));
    assert_eq!(net_worth(&conn, "2026-05-04").unwrap(), (90000, false));
    assert_eq!(net_worth(&conn, "2026-05-05").unwrap(), (94000 + 2978 + 1925, true));
}

#[test]
fn a_loan_or_card_account_can_be_paid_and_the_rate_difference_changes_only_net_worth() {
    let World { mut conn, food, .. } = setup();
    conn.execute("INSERT INTO accounts (id, name, type, currency, opening_date) VALUES (7, 'Card', 'loan', 'PLN', '2025-01-01')", []).unwrap();
    let (on_card, card_lines) = buy(&mut conn, "2026-02-01", 7, &[(3000, food)]);
    refund(&mut conn, on_card, "2026-02-02", card_lines[0], 3000, 7);
    assert_eq!([balance(&conn, 7, "2026-02-01"), balance(&conn, 7, "2026-02-02")], [-3000, 0]);

    let (abroad, lines) = buy(&mut conn, "2026-02-10", REVOLUT, &[(1000, food)]);
    assert_eq!(net_worth(&conn, "2026-02-10").unwrap().0, 96000);
    add_refund(&mut conn, &request(abroad, "2026-02-20", lines[0], &[(PKO, 1000, Some(4300))]), TODAY).unwrap();
    assert_eq!(expenses(&conn, "2026-02"), (0, 0, 0));
    assert_eq!(net_worth(&conn, "2026-02-20").unwrap().0, 100300);
    assert_eq!(month(&conn, "2026-02")["net_worth_change"], 300);
}

#[test]
fn rounding_uses_the_net_amount_whatever_the_number_and_order_of_refunds() {
    let World { mut conn, food, .. } = setup();
    let net = |conn: &Connection| expenses(conn, "2026-04").1;
    let (purchase, lines) = buy(&mut conn, "2026-04-15", REVOLUT, &[(101, food)]);
    assert_eq!(net(&conn), 430);
    let second = refund(&mut conn, purchase, "2026-05-02", lines[0], 33, REVOLUT);
    assert_eq!(net(&conn), 289);
    let first = refund(&mut conn, purchase, "2026-05-01", lines[0], 33, REVOLUT);
    assert_eq!(net(&conn), 149);
    remove_refund(&mut conn, second).unwrap();
    assert_eq!(net(&conn), 289);
    remove_refund(&mut conn, first).unwrap();
    assert_eq!(net(&conn), 430);
    refund(&mut conn, purchase, "2026-05-01", lines[0], 66, REVOLUT);
    assert_eq!(net(&conn), 149);
    refund(&mut conn, purchase, "2026-06-01", lines[0], 34, REVOLUT);
    assert_eq!(net(&conn), 4);
    refund(&mut conn, purchase, "2026-06-02", lines[0], 1, REVOLUT);
    assert_eq!(net(&conn), 0);
    assert_eq!(count(&conn, "line_values"), 0);
}

#[test]
fn listed_lines_have_ids_refunds_and_net_amounts_and_a_whole_transaction_is_rounded_once() {
    let World { mut conn, food, .. } = setup();
    let (purchase, lines) = buy(&mut conn, "2026-04-15", REVOLUT, &[(101, food), (101, food), (101, food)]);
    refund(&mut conn, purchase, "2026-05-01", lines[0], 33, REVOLUT);
    let found = figure(&read_transactions(&conn, Some("2026-04"), None).unwrap().pop().unwrap());
    assert_eq!(["amount", "base_amount", "refunded", "net_base_amount"].map(|key| found[key].as_i64().unwrap()), [303, 1289, 33, 1149 - 1]);
    let listed = |key: &str| found["lines"].as_array().unwrap().iter().map(|l| l[key].as_i64().unwrap()).collect::<Vec<_>>();
    assert_eq!(listed("id"), lines);
    assert_eq!(listed("amount"), vec![101, 101, 101]);
    assert_eq!(listed("base_amount"), vec![430, 430, 430]);
    assert_eq!(listed("refunded"), vec![33, 0, 0]);
    assert_eq!(listed("net_base_amount"), vec![289, 430, 430]);
    assert_eq!(expenses(&conn, "2026-04").1, 1149);

    insert_older_refund(&conn, purchase, "2026-06-01", &[(lines[0], 68), (lines[1], 101), (lines[2], 101)], &[(REVOLUT, 270, 270)]);
    let full = shown(&conn, purchase);
    assert_eq!(["amount", "base_amount", "refunded", "net_base_amount"].map(|key| full[key].as_i64().unwrap()), [303, 1289, 303, 0]);
    assert!(read_transactions(&conn, Some("2026-06"), None).unwrap().is_empty());
    assert_eq!(single_transaction(&conn, 999).err().unwrap(), "not_found");
}

#[test]
fn a_fully_refunded_purchase_stays_in_the_property_filter_and_search() {
    let World { mut conn, food, power, salary, .. } = setup();
    let on = |amount, category, asset| LineInput { asset_id: Some(asset), ..line(amount, category) };
    let (purchase, lines) = save(
        &mut conn,
        &TransactionInput { description: "Grid".into(), ..transaction("expense", "2026-03-02", PKO, vec![on(1000, power, FLAT), line(500, food)]) },
    );
    let (income, _) = save(&mut conn, &TransactionInput { description: "Grid rent".into(), ..transaction("income", "2026-03-01", PKO, vec![on(900, salary, FLAT)]) });
    let (part, _) = buy(&mut conn, "2026-03-03", PKO, &[(700, food)]);
    conn.execute("UPDATE transaction_lines SET asset_id = 1, to_account_id = 3 WHERE transaction_id = ?1", params![part]).unwrap();
    let ids = |found: Vec<crate::commands::TransactionRow>| found.iter().map(|row| figure(row)["id"].as_i64().unwrap()).collect::<Vec<_>>();
    let listed = |conn: &Connection, asset: i64| ids(read_transactions(conn, Some("2026-03"), Some(asset)).unwrap());
    let found = |conn: &Connection, asset: i64| ids(find_transactions(conn, "grid", 200, Some(asset)).unwrap());
    for _ in 0..2 {
        assert_eq!((listed(&conn, FLAT), listed(&conn, 0), listed(&conn, HOUSE)), (vec![purchase, income], vec![purchase, income], vec![]));
        assert_eq!((found(&conn, FLAT), found(&conn, 0), found(&conn, HOUSE)), (vec![purchase, income], vec![purchase, income], vec![]));
        if count(&conn, "refunds") == 0 {
            insert_older_refund(&conn, purchase, TODAY, &[(lines[0], 1000), (lines[1], 500)], &[(PKO, 1500, 1500)]);
        }
    }
}

#[test]
fn refunds_are_listed_by_their_own_date_with_their_lines_and_accounts() {
    let World { mut conn, food, power, .. } = setup();
    let input = TransactionInput {
        description: "ŻABKA duża".into(),
        ..transaction("expense", "2025-12-10", PKO, vec![line(6000, food), LineInput { asset_id: Some(FLAT), ..line(4000, power) }])
    };
    let (purchase, lines) = save(&mut conn, &input);
    let (other, other_lines) = buy(&mut conn, "2026-02-01", REVOLUT, &[(2000, food)]);
    let first = insert_older_refund(&conn, purchase, "2026-03-05", &[(lines[0], 1000), (lines[1], 2000)], &[(CASH, 2500, 2500), (REVOLUT, 500, 111)]);
    let second = refund(&mut conn, purchase, "2026-03-05", lines[0], 1250, PKO);
    let third = refund(&mut conn, other, "2026-04-01", other_lines[0], 2000, REVOLUT);
    let ids = |found: Vec<RefundRow>| found.iter().map(|row| row.id).collect::<Vec<_>>();
    let listed = |conn: &Connection, period: &str, asset: Option<i64>| ids(find_refunds(conn, Some(period), None, asset, None).unwrap());
    assert_eq!(listed(&conn, "2026", None), vec![third, second, first]);
    assert_eq!(listed(&conn, "2026-03", None), vec![second, first]);
    assert!(listed(&conn, "2025", None).is_empty());
    assert_eq!(listed(&conn, "2026", Some(FLAT)), vec![first]);
    assert_eq!(listed(&conn, "2026", Some(0)), vec![first]);
    assert!(listed(&conn, "2026", Some(HOUSE)).is_empty());
    assert_eq!(ids(find_refunds(&conn, None, None, None, Some(2)).unwrap()), vec![third, second]);
    assert_eq!(ids(read_refunds(&conn, None, None, Some(purchase)).unwrap()), vec![second, first]);
    assert!(read_refunds(&conn, None, None, Some(999)).unwrap().is_empty());

    let row = figure(&read_refunds(&conn, None, None, Some(purchase)).unwrap().pop().unwrap());
    let expected = json!({
        "id": first, "transaction_id": purchase, "date": "2026-03-05", "amount": 3000, "currency": "PLN", "description": "ŻABKA duża",
        "purchase_date": "2025-12-10", "purchase_amount": 10000, "purchase_refunded": 4250, "rate_to_base": 1.0,
        "lines": [
            { "line_id": lines[0], "category_id": food, "category_name": "Jedzenie", "asset_id": null, "asset_name": null, "amount": 1000, "trip_id": null },
            { "line_id": lines[1], "category_id": power, "category_name": "Prąd", "asset_id": FLAT, "asset_name": "Flat", "amount": 2000, "trip_id": null },
        ],
        "payouts": [
            { "account_id": REVOLUT, "account_name": "Revolut", "currency": "EUR", "amount": 500, "received": 111 },
            { "account_id": CASH, "account_name": "Gotówka Łódź", "currency": "PLN", "amount": 2500, "received": 2500 },
        ],
    });
    assert_eq!(row, expected);
    assert!(query_year_months(&conn, 2026, &LineFilter::default()).unwrap().iter().all(|m| figure(m)["income"] == 0));
}

#[test]
fn refund_search_works_like_transaction_search() {
    let World { mut conn, food, power, .. } = setup();
    let input = TransactionInput {
        description: "ŻABKA Śródmieście".into(),
        ..transaction("expense", "2026-01-10", PKO, vec![line(20000, food), LineInput { asset_id: Some(FLAT), ..line(4000, power) }])
    };
    let (shop, lines) = save(&mut conn, &input);
    let split = insert_older_refund(&conn, shop, "2026-03-05", &[(lines[0], 14640), (lines[1], 4000)], &[(CASH, 18000, 18000), (REVOLUT, 640, 155)]);
    let cash = refund(&mut conn, shop, "2026-04-05", lines[0], 1200, CASH);
    let ids = |conn: &Connection, query: &str, limit: Option<usize>, asset: Option<i64>| {
        find_refunds(conn, None, Some(query), asset, limit).unwrap().iter().map(|r| r.id).collect::<Vec<_>>()
    };
    let found = |conn: &Connection, query: &str| ids(conn, query, Some(200), None);
    assert_eq!(found(&conn, " żabka śródm"), vec![cash, split]);
    assert_eq!(ids(&conn, "żabka", Some(1), None), vec![cash]);
    assert_eq!(found(&conn, "GOTÓWKA łódź"), vec![cash, split]);
    assert_eq!(found(&conn, "revolut"), vec![split]);
    assert!(found(&conn, "pko").is_empty());
    assert_eq!(found(&conn, "prąd"), vec![split]);
    assert_eq!(found(&conn, "186,40"), vec![split]);
    assert_eq!(found(&conn, "186.4"), vec![split]);
    assert_eq!(found(&conn, "1,55"), vec![split]);
    assert_eq!(found(&conn, "12"), vec![cash]);
    assert!(found(&conn, "240,00").is_empty());
    assert!(found(&conn, "  ").is_empty());
    assert!(found(&conn, "flat").is_empty());
    conn.execute("INSERT OR REPLACE INTO settings (key, value) VALUES ('module_properties', '1')", []).unwrap();
    assert_eq!(found(&conn, "flat"), vec![split]);
    assert_eq!(ids(&conn, "żabka", Some(200), Some(FLAT)), vec![split]);
    assert!(find_refunds(&conn, Some("2026-04"), Some("revolut"), None, None).unwrap().is_empty());
}

#[test]
fn edits_without_refunds_keep_line_ids_and_the_columns_the_form_does_not_know() {
    let World { mut conn, food, health, .. } = setup();
    conn.execute_batch("INSERT INTO goals (id, name, target_amount) VALUES (4, 'Trip', 1000);").unwrap();
    let (purchase, lines) = buy(&mut conn, "2026-03-10", PKO, &[(6000, food), (3000, health), (1000, food)]);
    conn.execute("UPDATE transaction_lines SET goal_id = 4", []).unwrap();
    let stored_line = |conn: &Connection, id: i64| rows(conn, &format!("SELECT amount, category_id, goal_id, fuel_litres, odometer_km, full_tank FROM transaction_lines WHERE id = {id}"));
    let hidden = [SqlValue::Integer(4), SqlValue::Null, SqlValue::Null, SqlValue::Null];

    let mut input = edit_of(&conn, purchase);
    input.amount = 9500;
    input.lines[0].amount = 5000;
    input.lines[0].category_id = Some(health);
    input.lines.remove(1);
    input.lines.push(line(3500, food));
    assert_eq!(save_transaction(&mut conn, Some(purchase), &input).unwrap(), purchase);
    let kept = saved_lines(&conn, purchase);
    assert_eq!((kept.len(), kept[0], kept[1]), (3, lines[0], lines[2]));
    assert_eq!(stored_line(&conn, lines[0])[0], [&[SqlValue::Integer(5000), SqlValue::Integer(health)][..], &hidden].concat());
    assert_eq!(stored_line(&conn, lines[2])[0], [&[SqlValue::Integer(1000), SqlValue::Integer(food)][..], &hidden].concat());
    assert_eq!(stored_line(&conn, kept[2])[0], [vec![SqlValue::Integer(3500), SqlValue::Integer(food)], vec![SqlValue::Null; 4]].concat());
    assert_eq!(balance(&conn, PKO, "2026-12-31"), 90500);
    assert_eq!(expenses(&conn, "2026-03"), (0, 9500, 0));
    let updated: String = conn.query_row("SELECT updated_at FROM transactions WHERE id = ?1", params![purchase], |r| r.get(0)).unwrap();
    assert_eq!((updated.len(), &updated[19..20]), ("2026-03-10 10:00:00.000".len(), "."));

    let single = TransactionInput { lines: vec![LineInput { amount: 9500, ..input.lines[0].clone() }], ..input.clone() };
    save_transaction(&mut conn, Some(purchase), &single).unwrap();
    assert_eq!(saved_lines(&conn, purchase), vec![lines[0]]);
    assert_eq!(stored_line(&conn, lines[0])[0][2..], hidden);

    let transfer = TransactionInput { to_account_id: Some(CASH), ..transaction("transfer", "2026-03-10", PKO, vec![]) };
    save_transaction(&mut conn, Some(purchase), &TransactionInput { amount: 9500, ..transfer }).unwrap();
    assert!(saved_lines(&conn, purchase).is_empty());
    assert_eq!((balance(&conn, PKO, "2026-12-31"), balance(&conn, CASH, "2026-12-31")), (90500, 9500));
}

#[test]
fn an_edit_without_ids_still_replaces_every_line() {
    let World { mut conn, food, health, .. } = setup();
    let (purchase, _) = buy(&mut conn, "2026-03-10", PKO, &[(6000, food), (4000, health)]);
    conn.execute_batch("INSERT INTO goals (id, name, target_amount) VALUES (4, 'Trip', 1000); UPDATE transaction_lines SET goal_id = 4;").unwrap();
    let input = transaction("expense", "2026-03-10", PKO, vec![line(2000, health), line(500, food), line(100, food)]);
    save_transaction(&mut conn, Some(purchase), &input).unwrap();
    let expected: Vec<Vec<SqlValue>> =
        [(2000, health), (500, food), (100, food)].iter().map(|(amount, category)| vec![SqlValue::Integer(*amount), SqlValue::Integer(*category), SqlValue::Null]).collect();
    assert_eq!(rows(&conn, "SELECT amount, category_id, goal_id FROM transaction_lines ORDER BY id"), expected);
    assert_eq!(expenses(&conn, "2026-03"), (0, 2600, 0));
}

#[test]
fn unknown_foreign_and_repeated_line_ids_are_refused_and_change_nothing() {
    let World { mut conn, food, .. } = setup();
    let (purchase, lines) = buy(&mut conn, "2026-03-10", PKO, &[(6000, food), (4000, food)]);
    let (_, other_lines) = buy(&mut conn, "2026-03-11", PKO, &[(500, food)]);
    let before = stored(&conn);
    let with_ids = |ids: [Option<i64>; 2]| transaction("expense", "2026-03-10", PKO, ids.iter().map(|id| LineInput { id: *id, ..line(100, food) }).collect());
    let cases = [
        (Some(purchase), [Some(lines[0]), Some(other_lines[0])], "unknown_line"),
        (Some(purchase), [Some(9999), None], "unknown_line"),
        (Some(purchase), [Some(lines[0]), Some(lines[0])], "duplicate_line"),
        (None, [Some(lines[0]), None], "unknown_line"),
        (Some(9999), [Some(lines[0]), None], "unknown_line"),
    ];
    for (id, ids, error) in cases {
        assert_eq!(save_transaction(&mut conn, id, &with_ids(ids)).unwrap_err(), error);
        assert_eq!(write_transaction(&mut conn, id, &with_ids(ids)).unwrap_err(), error);
        assert_eq!(stored(&conn), before);
    }
}

#[test]
fn a_failed_edit_keeps_every_line_and_the_old_transaction() {
    let World { mut conn, food, .. } = setup();
    let (purchase, _) = buy(&mut conn, "2026-03-10", PKO, &[(6000, food), (4000, food)]);
    let before = stored(&conn);
    let mut input = edit_of(&conn, purchase);
    input.description = "Changed".into();
    input.lines[0].amount = 1000;
    assert_eq!(save_transaction(&mut conn, Some(purchase), &input).unwrap_err(), "lines_sum_mismatch");
    input.account_id = MONZO;
    input.amount = 5000;
    assert_eq!(save_transaction(&mut conn, Some(purchase), &input).unwrap_err(), "missing_rate");
    assert_eq!(stored(&conn), before);
}

fn refunded_split() -> (World, i64, Vec<i64>) {
    let mut world = setup();
    let (purchase, lines) = buy(&mut world.conn, "2026-03-10", PKO, &[(6000, world.food), (4000, world.health)]);
    refund(&mut world.conn, purchase, "2026-06-01", lines[0], 500, REFUND_ACCOUNT);
    refund(&mut world.conn, purchase, "2026-05-05", lines[0], 2500, REFUND_ACCOUNT);
    (world, purchase, lines)
}

const REFUND_ACCOUNT: i64 = CASH;

#[test]
fn a_refunded_purchase_allows_the_edits_that_keep_its_refunds() {
    let (World { mut conn, food, health, capital, .. }, purchase, lines) = refunded_split();
    let save = |conn: &mut Connection, change: &dyn Fn(&mut TransactionInput)| {
        let mut input = edit_of(conn, purchase);
        change(&mut input);
        input.amount = input.lines.iter().map(|l| l.amount).sum();
        save_transaction(conn, Some(purchase), &input).unwrap();
    };
    save(&mut conn, &|input| input.description = "Shoes".into());
    assert_eq!(figure(&find_refunds(&conn, None, None, None, None).unwrap())[0]["description"], "Shoes");
    save(&mut conn, &|input| input.lines[0].category_id = Some(capital));
    assert_eq!(expenses(&conn, "2026-03"), (0, 4000, 3000));
    save(&mut conn, &|input| input.lines[0].category_id = Some(food));
    save(&mut conn, &|input| input.lines[0].amount = 3001);
    assert_eq!(expenses(&conn, "2026-03"), (0, 4001, 0));
    save(&mut conn, &|input| input.lines[0].amount = 3000);
    assert_eq!(expenses(&conn, "2026-03"), (0, 4000, 0));
    save(&mut conn, &|input| input.lines.push(line(700, health)));
    assert_eq!(expenses(&conn, "2026-03"), (0, 4700, 0));
    save(&mut conn, &|input| input.lines.truncate(1));
    assert_eq!((saved_lines(&conn, purchase), expenses(&conn, "2026-03")), (vec![lines[0]], (0, 0, 0)));
    save(&mut conn, &|input| input.date = "2026-05-05".into());
    save(&mut conn, &|input| input.date = "2025-12-31".into());
    save(&mut conn, &|input| input.account_id = CASH);
    assert_eq!((balance(&conn, PKO, TODAY), balance(&conn, CASH, TODAY)), (100000, 0));
    assert_eq!(rows(&conn, "SELECT COUNT(*), SUM(amount) FROM refund_lines"), vec![vec![SqlValue::Integer(2), SqlValue::Integer(3000)]]);
}

#[test]
fn a_refunded_purchase_refuses_the_edits_that_would_break_its_refunds() {
    let (World { mut conn, food, health, salary, .. }, purchase, lines) = refunded_split();
    conn.execute("UPDATE categories SET name = 'Food | snacks' WHERE id = ?1", params![food]).unwrap();
    let before = stored(&conn);
    let refused = |conn: &mut Connection, change: &dyn Fn(&mut TransactionInput)| {
        let mut input = edit_of(conn, purchase);
        change(&mut input);
        input.amount = input.lines.iter().map(|l| l.amount).sum::<i64>().max(1);
        let error = save_transaction(conn, Some(purchase), &input).unwrap_err();
        assert_eq!(write_transaction(conn, Some(purchase), &input).unwrap_err(), error);
        assert_eq!(stored(conn), before);
        error
    };
    assert_eq!(refused(&mut conn, &|input| input.lines[0].amount = 2999), "amount_below_refund|3000|PLN|Food | snacks");
    assert_eq!(refused(&mut conn, &|input| input.lines[0].amount = 0), "amount_below_refund|3000|PLN|Food | snacks");
    assert_eq!(refused(&mut conn, &|input| input.lines.truncate(0)), "refunded_line_removed|3000|PLN|Food | snacks");
    assert_eq!(refused(&mut conn, &|input| drop(input.lines.remove(0))), "refunded_line_removed|3000|PLN|Food | snacks");
    assert_eq!(refused(&mut conn, &|input| input.lines.iter_mut().for_each(|l| l.id = None)), "refunded_line_removed|3000|PLN|Food | snacks");
    assert_eq!(refused(&mut conn, &|input| input.date = "2026-05-06".into()), "date_after_refund|2026-05-05");
    assert_eq!(refused(&mut conn, &|input| input.account_id = REVOLUT), "refund_currency_locked|PLN");
    assert_eq!(refused(&mut conn, &|input| input.account_id = MONZO), "refund_currency_locked|PLN");
    let to_income = |input: &mut TransactionInput| {
        input.kind = "income".into();
        input.lines.iter_mut().for_each(|l| l.category_id = Some(salary));
    };
    assert_eq!(refused(&mut conn, &to_income), "refund_kind_locked");
    let to_transfer = |input: &mut TransactionInput| {
        input.kind = "transfer".into();
        input.to_account_id = Some(CASH);
        input.lines.clear();
    };
    assert_eq!(refused(&mut conn, &to_transfer), "refund_kind_locked");
    let mut unknown_account = edit_of(&conn, purchase);
    unknown_account.account_id = 999;
    assert_eq!(save_transaction(&mut conn, Some(purchase), &unknown_account).unwrap_err(), "account_required");

    refund(&mut conn, purchase, "2026-07-01", lines[1], 1000, REFUND_ACCOUNT);
    let mut single = edit_of(&conn, purchase);
    single.lines.truncate(1);
    single.lines[0].amount = 10000;
    assert_eq!(save_transaction(&mut conn, Some(purchase), &single).unwrap_err(), "refunded_line_removed|1000|PLN|Zdrowie");
    assert!(conn.execute("DELETE FROM transaction_lines WHERE id = ?1", params![lines[1]]).is_err());
    assert_eq!(rows(&conn, &format!("SELECT category_id FROM transaction_lines WHERE id = {}", lines[1])), vec![vec![SqlValue::Integer(health)]]);
}

#[test]
fn a_new_date_changes_the_rate_and_the_net_base_amount_follows() {
    let World { mut conn, food, .. } = setup();
    let (purchase, lines) = buy(&mut conn, "2026-02-10", REVOLUT, &[(1000, food)]);
    refund(&mut conn, purchase, "2026-05-01", lines[0], 400, REVOLUT);
    assert_eq!(expenses(&conn, "2026-02").1, 2400);
    let mut input = edit_of(&conn, purchase);
    input.date = "2026-03-05".into();
    save_transaction(&mut conn, Some(purchase), &input).unwrap();
    assert_eq!((expenses(&conn, "2026-02").1, expenses(&conn, "2026-03").1), (0, 2700));
}

#[test]
fn a_refund_follows_its_line_to_another_property() {
    let World { mut conn, repairs, .. } = setup();
    let flagged = LineInput { asset_id: Some(FLAT), increases_asset_value: true, ..line(50000, repairs) };
    let (purchase, lines) = save(&mut conn, &transaction("expense", "2026-03-10", PKO, vec![flagged]));
    refund(&mut conn, purchase, "2026-05-05", lines[0], 20000, PKO);
    let value = |conn: &Connection, asset: i64| assets::asset_value(conn, asset, TODAY).unwrap().map(|v| v.0);
    let capex = |conn: &Connection, row: usize| figure(&assets::query_property_month(conn, "2026-03").unwrap())["rows"][row]["capex"].as_i64().unwrap();
    assert_eq!((value(&conn, FLAT), value(&conn, HOUSE), capex(&conn, 0), capex(&conn, 1)), (Some(30000), None, 30000, 0));
    let mut input = edit_of(&conn, purchase);
    input.lines[0].asset_id = Some(HOUSE);
    save_transaction(&mut conn, Some(purchase), &input).unwrap();
    assert_eq!((value(&conn, FLAT), value(&conn, HOUSE), capex(&conn, 0), capex(&conn, 1)), (None, Some(30000), 0, 30000));
    let mut input = edit_of(&conn, purchase);
    input.lines[0].increases_asset_value = false;
    save_transaction(&mut conn, Some(purchase), &input).unwrap();
    assert_eq!((value(&conn, FLAT), value(&conn, HOUSE), capex(&conn, 0), capex(&conn, 1)), (None, None, 0, 30000));
}

#[test]
fn recurring_templates_never_store_line_ids_or_refunds() {
    let World { mut conn, food, health, .. } = setup();
    let (purchase, lines) = buy(&mut conn, "2026-09-10", PKO, &[(6000, food), (4000, health)]);
    refund(&mut conn, purchase, "2026-10-05", lines[0], 6000, PKO);
    let rule = recurring::create(&conn, purchase, "monthly", 1, false, None).unwrap();
    let template = |conn: &Connection| {
        let text: String = conn.query_row("SELECT template FROM recurring_rules WHERE id = ?1", params![rule], |r| r.get(0)).unwrap();
        serde_json::from_str::<Value>(&text).unwrap()
    };
    let plain = |amount: i64, category: i64| json!({ "amount": amount, "category_id": category, "asset_id": null, "increases_asset_value": false });
    assert_eq!((&template(&conn)["amount"], &template(&conn)["lines"]), (&json!(10000), &json!([plain(6000, food), plain(4000, health)])));

    let mut edited = template(&conn);
    edited["lines"][0]["id"] = json!(lines[0]);
    edited["lines"][1]["id"] = json!(9999);
    edited["description"] = json!("Edited");
    let input = json!({ "template": edited, "frequency": "monthly", "interval": 1, "end_date": null, "auto_confirm": false });
    recurring::update_rule(&mut conn, rule, serde_json::from_value(input).unwrap(), Some("2026-11-30")).unwrap();
    assert_eq!((&template(&conn)["description"], &template(&conn)["lines"]), (&json!("Edited"), &json!([plain(6000, food), plain(4000, health)])));
    merge(&mut conn, health, food).unwrap();
    assert_eq!(template(&conn)["lines"], json!([plain(6000, food), plain(4000, food)]));

    let pending = |conn: &Connection| figure(&recurring::pending(conn, TODAY).unwrap()).as_array().unwrap().iter().map(|p| p["date"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!(pending(&conn), vec!["2026-10-10", "2026-11-10"]);
    let october = recurring::confirm(&mut conn, rule, "2026-10-10").unwrap();
    let october_lines = saved_lines(&conn, october);
    assert!(october_lines.iter().all(|id| !lines.contains(id)));
    insert_older_refund(&conn, october, "2026-10-11", &[(october_lines[0], 6000), (october_lines[1], 4000)], &[(PKO, 10000, 10000)]);
    assert_eq!(pending(&conn), vec!["2026-11-10"]);
    assert_eq!(recurring::confirm(&mut conn, rule, "2026-10-10").unwrap(), october);
}

#[test]
fn suggestions_and_category_usage_ignore_refunds() {
    let World { mut conn, food, .. } = setup();
    let (purchase, lines) = save(&mut conn, &TransactionInput { description: "Shoes".into(), ..transaction("expense", "2026-03-10", PKO, vec![line(6000, food)]) });
    let usage = |conn: &Connection| figure(&query_categories(conn).unwrap()).as_array().unwrap().iter().find(|c| c["id"] == food).unwrap()["usage"].clone();
    refund(&mut conn, purchase, TODAY, lines[0], 6000, PKO);
    assert_eq!(figure(&suggestions(&conn, "sho").unwrap())[0]["amount"], 6000);
    assert_eq!(usage(&conn), 1);
    assert_eq!(remove_category(&mut conn, food).unwrap_err(), "category_in_use");
    assert_eq!(count(&conn, "refunds"), 1);
}

fn change_currency(conn: &Connection, id: i64, currency: &str) -> Res<i64> {
    let name = rows(conn, &format!("SELECT name FROM accounts WHERE id = {id}"));
    let SqlValue::Text(name) = &name[0][0] else { panic!() };
    let input = json!({
        "name": name, "type": "current", "loan_direction": null, "counterparty": null, "due_date": null, "currency": currency,
        "opening_balance": 0, "opening_date": "2025-01-01", "notes": "",
    });
    write_account(conn, Some(id), &serde_json::from_value(input).unwrap())
}

#[test]
fn a_payout_counts_as_use_of_its_account() {
    let World { mut conn, food, .. } = setup();
    let (purchase, lines) = buy(&mut conn, "2026-03-10", PKO, &[(6000, food)]);
    let in_use = |conn: &Connection| figure(&query_accounts(conn, "2026-11", None).unwrap()).as_array().unwrap().iter().find(|a| a["id"] == CASH).unwrap()["in_use"].clone();
    assert_eq!(in_use(&conn), false);
    change_currency(&conn, CASH, "EUR").unwrap();
    change_currency(&conn, CASH, "PLN").unwrap();
    let id = refund(&mut conn, purchase, TODAY, lines[0], 1000, CASH);
    assert_eq!(in_use(&conn), true);
    assert_eq!(remove_account(&mut conn, CASH).unwrap_err(), "account_in_use");
    assert_eq!(change_currency(&conn, CASH, "EUR").unwrap_err(), "account_currency_locked");
    conn.execute("UPDATE accounts SET archived_at = '2026-11-30' WHERE id = ?1", params![CASH]).unwrap();
    assert_eq!(balance(&conn, CASH, TODAY), 1000);

    let mut log = UndoLog::default();
    let token = log.push("anna", remove_refund(&mut conn, id).unwrap());
    assert_eq!(in_use(&conn), false);
    assert_eq!(log.undo(&mut conn, "anna", token).unwrap(), "refund");
    assert_eq!((in_use(&conn), balance(&conn, CASH, TODAY)), (json!(true), 1000));
}

fn figures(conn: &Connection) -> Value {
    let flat_only: LineFilter = serde_json::from_value(json!({ "asset_id": FLAT, "from": "2026-02-01" })).unwrap();
    let periods = ["2025-12", "2026-03", "2026-05", "2026-06", "2026-11"];
    json!({
        "months": periods.map(|p| month(conn, p)),
        "years": ([2025, 2026].map(|year| figure(&year_summary_total(conn, year).unwrap()))),
        "dashboard": figure(&query_year_months(conn, 2026, &LineFilter::default()).unwrap()),
        "dashboard filtered": figure(&query_year_months(conn, 2026, &flat_only).unwrap()),
        "categories": figure(&query_category_months(conn, "2025-01", "2026-12", &LineFilter::default()).unwrap()),
        "categories filtered": figure(&query_category_months(conn, "2025-01", "2026-12", &flat_only).unwrap()),
        "budgets": periods.map(|p| figure(&budget_rows(conn, p).unwrap())),
        "year budget": figure(&year_budget_rows(conn, 2026).unwrap()),
        "accounts": periods.map(|p| figure(&query_accounts(conn, p, None).unwrap())),
        "net worth": (["2026-03-09", "2026-03-10", "2026-05-04", "2026-05-05", "2026-06-01", "2026-12-31"].map(|date| net_worth(conn, date).unwrap())),
        "property months": periods.map(|p| figure(&assets::query_property_month(conn, p).unwrap())),
        "property pages": ([FLAT, HOUSE].map(|id| figure(&assets::query_property_detail(conn, id, "2026-11").unwrap()))),
        "assets": figure(&assets::query_assets(conn, true).unwrap()),
        "valuations": ([FLAT, HOUSE].map(|id| figure(&assets::query_valuations(conn, id).unwrap()))),
        "bills": figure(&bills::board(conn, "2026-11", 12, TODAY, None).unwrap()),
        "bill trend": figure(&bills::trend(conn, "2026-11", 12).unwrap()),
        "bill history": figure(&bills::history(conn, FLAT, category(conn, "Prąd"), TODAY).unwrap()),
        "transactions": figure(&read_transactions(conn, None, None).unwrap()),
        "property transactions": figure(&read_transactions(conn, None, Some(0)).unwrap()),
        "search": figure(&find_transactions(conn, "rem", 200, None).unwrap()),
        "refunds": figure(&find_refunds(conn, None, None, None, None).unwrap()),
        "csv": maintenance::transactions_csv(conn, None).unwrap(),
        "categories used": figure(&query_categories(conn).unwrap()),
        "suggestions": figure(&suggestions(conn, "r").unwrap()),
        "recurring": figure(&recurring::pending(conn, TODAY).unwrap()),
        "stored": stored(conn).iter().map(|table| format!("{table:?}")).collect::<Vec<_>>(),
    })
}

struct BusyWorld {
    world: World,
    purchase: i64,
    lines: Vec<i64>,
}

fn busy_world() -> BusyWorld {
    let mut world = setup();
    let World { conn, food, salary, capital, power, repairs, .. } = &mut world;
    let on = |amount, category, asset| LineInput { asset_id: Some(asset), ..line(amount, category) };
    conn.execute_batch(&format!(
        "INSERT INTO asset_valuations (asset_id, date, value) VALUES (1, '2026-01-15', 5000000);
         INSERT INTO budgets (month, category_id, planned) VALUES ('2026-03', {food}, 20000);
         INSERT INTO bill_schedules (id, asset_id, category_id, frequency, due_day, expected_amount, grace_days, active_from) VALUES
            (1, 1, {power}, 'monthly', 10, NULL, 7, '2026-01-01');
         INSERT INTO tags (id, name) VALUES (7, 'trip');"
    ))
    .unwrap();
    save(conn, &transaction("income", "2026-03-01", PKO, vec![line(90000, *salary)]));
    for date in ["2026-01-08", "2026-02-08", "2026-04-08"] {
        save(conn, &transaction("expense", date, PKO, vec![on(3000, *power, FLAT)]));
    }
    buy(conn, "2025-12-10", CASH, &[(700, *food)]);
    let flagged = LineInput { increases_asset_value: true, ..on(50000, *repairs, FLAT) };
    let input = TransactionInput {
        description: "Remont".into(),
        ..transaction("expense", "2026-03-10", REVOLUT, vec![flagged, on(3001, *power, FLAT), line(1999, *food), line(8000, *capital)])
    };
    let (purchase, lines) = save(conn, &input);
    conn.execute_batch(&format!(
        "INSERT INTO transaction_tags (transaction_id, tag_id) VALUES ({purchase}, 7);
         INSERT INTO bill_payment_overrides (transaction_id, schedule_id, period) VALUES ({purchase}, 1, '2026-05');"
    ))
    .unwrap();
    BusyWorld { world, purchase, lines }
}

#[test]
fn removing_refunds_returns_every_figure_and_undo_brings_the_refunds_back() {
    let BusyWorld { world: World { mut conn, .. }, purchase, lines } = busy_world();
    let clean = figures(&conn);
    let full = [(lines[0], 50000), (lines[1], 3001), (lines[2], 1999), (lines[3], 8000)];
    let part = insert_older_refund(&conn, purchase, "2026-05-05", &[(lines[0], 12345), (lines[1], 1001)], &[(PKO, 13000, 58000), (WISE, 346, 400)]);
    let with_part = figures(&conn);
    let mut unchanged: Vec<&String> = clean.as_object().unwrap().iter().filter(|(key, value)| with_part[key.as_str()] == **value).map(|(key, _)| key).collect();
    unchanged.sort();
    assert_eq!(unchanged, ["categories used", "recurring", "suggestions"]);

    let mut log = UndoLog::default();
    let token = log.push("anna", remove_refund(&mut conn, part).unwrap());
    assert_eq!(figures(&conn), clean);
    assert_eq!(log.undo(&mut conn, "anna", token).unwrap(), "refund");
    assert_eq!(figures(&conn), with_part);
    remove_refund(&mut conn, part).unwrap();

    let whole = insert_older_refund(&conn, purchase, "2026-06-01", &full, &[(REVOLUT, 63000, 63000)]);
    assert_ne!(figures(&conn), clean);
    assert_eq!(figures(&conn)["csv"].as_str().unwrap().lines().count(), clean["csv"].as_str().unwrap().lines().count() + 1);
    remove_refund(&mut conn, whole).unwrap();
    assert_eq!(figures(&conn), clean);
    assert_eq!(remove_refund(&mut conn, whole).unwrap_err(), "not_found");
}

#[test]
fn deleting_a_purchase_removes_its_refunds_and_one_undo_restores_everything() {
    let BusyWorld { world: World { mut conn, .. }, purchase, lines } = busy_world();
    insert_older_refund(&conn, purchase, "2026-05-05", &[(lines[0], 12345), (lines[1], 1001)], &[(WISE, 346, 400), (PKO, 13000, 58000)]);
    refund(&mut conn, purchase, "2026-06-01", lines[2], 1999, REVOLUT);
    let before = figures(&conn);
    let mut log = UndoLog::default();
    let token = log.push("anna", remove_transaction(&mut conn, purchase).unwrap());
    assert_eq!((count(&conn, "refunds"), count(&conn, "refund_lines"), count(&conn, "refund_payouts")), (0, 0, 0));
    assert_eq!(balance(&conn, WISE, TODAY), 0);
    assert!(rows(&conn, "PRAGMA foreign_key_check").is_empty());
    assert_eq!(log.undo(&mut conn, "anna", token).unwrap(), "transaction");
    assert_eq!(figures(&conn), before);
    assert_eq!(log.undo(&mut conn, "anna", token).unwrap_err(), "undo_expired");
}

struct Removed {
    world: World,
    purchase: i64,
    lines: Vec<i64>,
    log: UndoLog,
    token: u64,
}

fn removed_refund() -> Removed {
    let mut world = setup();
    let (purchase, lines) = buy(&mut world.conn, "2026-03-10", PKO, &[(10000, world.food), (2000, world.health)]);
    world.conn.execute("UPDATE transactions SET created_at = '2026-03-10 08:00:00', updated_at = '2026-03-10 08:00:00'", []).unwrap();
    let id = insert_older_refund(&world.conn, purchase, "2026-05-05", &[(lines[0], 6000), (lines[1], 500)], &[(CASH, 4000, 4000), (REVOLUT, 2500, 600)]);
    let mut log = UndoLog::default();
    let token = log.push("anna", remove_refund(&mut world.conn, id).unwrap());
    Removed { world, purchase, lines, log, token }
}

impl Removed {
    fn refused(&mut self, error: &str) {
        let before = stored(&self.world.conn);
        for _ in 0..2 {
            assert_eq!(self.log.undo(&mut self.world.conn, "anna", self.token).unwrap_err(), error);
        }
        assert_eq!(stored(&self.world.conn), before);
    }

    fn restored(&mut self) {
        assert_eq!(self.log.undo(&mut self.world.conn, "anna", self.token).unwrap(), "refund");
        assert_eq!((balance(&self.world.conn, CASH, TODAY), balance(&self.world.conn, REVOLUT, TODAY)), (4000, 600));
        assert_eq!(expenses(&self.world.conn, "2026-03").1, 5500);
        assert!(rows(&self.world.conn, "PRAGMA foreign_key_check").is_empty());
    }
}

#[test]
fn undo_of_a_refund_works_after_a_merge_and_to_archived_accounts() {
    let mut removed = removed_refund();
    merge(&mut removed.world.conn, removed.world.food, removed.world.health).unwrap();
    removed.world.conn.execute("UPDATE accounts SET archived_at = '2026-11-30' WHERE id IN (1, 2, 3)", []).unwrap();
    removed.restored();
    let cells = figure(&query_category_months(&removed.world.conn, "2026-03", "2026-03", &LineFilter::default()).unwrap());
    assert_eq!((&cells[0]["category_id"], &cells[0]["total"]), (&json!(removed.world.health), &json!(5500)));
}

#[test]
fn undo_of_a_refund_is_refused_after_an_edit_even_in_the_same_second() {
    let updated = |conn: &Connection, id: i64| conn.query_row("SELECT updated_at FROM transactions WHERE id = ?1", params![id], |r| r.get::<_, String>(0)).unwrap();
    for _ in 0..20 {
        let World { mut conn, food, .. } = setup();
        let (purchase, lines) = buy(&mut conn, "2026-03-10", PKO, &[(10000, food)]);
        let input = edit_of(&conn, purchase);
        save_transaction(&mut conn, Some(purchase), &input).unwrap();
        let first = updated(&conn, purchase);
        let id = refund(&mut conn, purchase, "2026-05-05", lines[0], 6000, PKO);
        let mut log = UndoLog::default();
        let token = log.push("anna", remove_refund(&mut conn, id).unwrap());
        std::thread::sleep(std::time::Duration::from_millis(5));
        save_transaction(&mut conn, Some(purchase), &input).unwrap();
        let second = updated(&conn, purchase);
        assert_ne!(first, second);
        assert_eq!(log.undo(&mut conn, "anna", token).unwrap_err(), "refund_undo_conflict");
        assert_eq!(log.undo(&mut conn, "anna", token).unwrap_err(), "refund_undo_conflict");
        assert_eq!((count(&conn, "refunds"), count(&conn, "refund_lines"), count(&conn, "refund_payouts")), (0, 0, 0));
        if first[..19] == second[..19] {
            return;
        }
    }
    panic!("no two edits fell into the same second");
}

#[test]
fn undo_of_a_refund_checks_the_purchase_its_lines_and_the_amounts() {
    for (sql, error) in [
        ("UPDATE transactions SET kind = 'income' WHERE id = 1", "refund_undo_conflict"),
        ("UPDATE transactions SET updated_at = '2026-03-10 08:00:00.001' WHERE id = 1", "refund_undo_conflict"),
        ("UPDATE transactions SET created_at = '2026-03-10 08:00:01' WHERE id = 1", "undo_blocked"),
        ("UPDATE transactions SET date = '2026-05-06' WHERE id = 1", "refund_undo_conflict"),
        ("UPDATE transaction_lines SET amount = 5999 WHERE id = 1", "refund_undo_conflict"),
        ("UPDATE accounts SET currency = 'EUR' WHERE id = 1", "refund_undo_conflict"),
        ("DELETE FROM transaction_lines WHERE id = 2", "undo_blocked"),
        ("INSERT INTO transactions (id, kind, date, account_id, amount, rate_to_base) VALUES (50, 'expense', '2026-03-10', 1, 2000, 1);
          UPDATE transaction_lines SET transaction_id = 50 WHERE id = 2", "undo_blocked"),
    ] {
        let mut removed = removed_refund();
        assert_eq!((removed.purchase, removed.lines.clone()), (1, vec![1, 2]));
        removed.world.conn.execute_batch(sql).unwrap();
        removed.refused(error);
    }
}

#[test]
fn undo_of_a_refund_that_no_longer_fits_waits_until_it_fits_again() {
    let mut removed = removed_refund();
    let newer = refund(&mut removed.world.conn, removed.purchase, "2026-06-01", removed.lines[0], 4001, PKO);
    removed.refused("refund_undo_conflict");
    remove_refund(&mut removed.world.conn, newer).unwrap();
    removed.restored();

    let mut removed = removed_refund();
    let filler = buy(&mut removed.world.conn, "2026-01-05", PKO, &[(100, removed.world.food)]);
    refund(&mut removed.world.conn, filler.0, "2026-01-06", filler.1[0], 100, PKO);
    let before = stored(&removed.world.conn);
    assert_eq!(removed.log.undo(&mut removed.world.conn, "anna", removed.token).unwrap_err(), "undo_expired");
    assert_eq!(stored(&removed.world.conn), before);
}

#[test]
fn undo_of_a_refund_follows_the_currency_and_the_existence_of_its_accounts() {
    let mut removed = removed_refund();
    change_currency(&removed.world.conn, REVOLUT, "USD").unwrap();
    removed.refused("refund_undo_conflict");
    change_currency(&removed.world.conn, REVOLUT, "EUR").unwrap();
    assert_eq!(change_currency(&removed.world.conn, PKO, "EUR").unwrap_err(), "account_currency_locked");
    let account = removed.log.push("anna", remove_account(&mut removed.world.conn, CASH).unwrap());
    removed.refused("undo_blocked");
    assert_eq!(removed.log.undo(&mut removed.world.conn, "anna", account).unwrap(), "account");
    removed.restored();
}

#[test]
fn undo_never_attaches_a_refund_to_a_purchase_that_reuses_the_ids() {
    let mut removed = removed_refund();
    let purchase = removed.log.push("anna", remove_transaction(&mut removed.world.conn, removed.purchase).unwrap());
    removed.refused("undo_blocked");
    let reused = buy(&mut removed.world.conn, "2026-03-10", PKO, &[(10000, removed.world.food), (2000, removed.world.health)]);
    assert_eq!(reused, (removed.purchase, removed.lines.clone()));
    removed.refused("undo_blocked");
    remove_transaction(&mut removed.world.conn, reused.0).unwrap();
    assert_eq!(removed.log.undo(&mut removed.world.conn, "anna", purchase).unwrap(), "transaction");
    removed.restored();
}

#[test]
fn undo_never_attaches_a_refund_to_a_new_line_that_reuses_the_id() {
    let mut removed = removed_refund();
    let mut input = edit_of(&removed.world.conn, removed.purchase);
    input.lines.remove(1);
    input.lines.push(line(2000, removed.world.food));
    save_transaction(&mut removed.world.conn, Some(removed.purchase), &input).unwrap();
    assert_eq!(saved_lines(&removed.world.conn, removed.purchase), removed.lines);
    removed.refused("refund_undo_conflict");

    let mut removed = removed_refund();
    let mut input = edit_of(&removed.world.conn, removed.purchase);
    input.lines.remove(1);
    input.amount = 10000;
    save_transaction(&mut removed.world.conn, Some(removed.purchase), &input).unwrap();
    removed.refused("refund_undo_conflict");
    let other = buy(&mut removed.world.conn, "2026-03-10", PKO, &[(9000, removed.world.food)]);
    assert_eq!(other.1, vec![removed.lines[1]]);
    removed.refused("refund_undo_conflict");
}

#[test]
fn deletes_and_undos_work_in_any_order() {
    let mut removed = removed_refund();
    let second = refund(&mut removed.world.conn, removed.purchase, "2026-06-01", removed.lines[1], 100, PKO);
    let without_first = stored(&removed.world.conn);
    let second_token = removed.log.push("anna", remove_refund(&mut removed.world.conn, second).unwrap());
    assert_eq!(removed.log.undo(&mut removed.world.conn, "anna", second_token).unwrap(), "refund");
    let purchase = removed.log.push("anna", remove_transaction(&mut removed.world.conn, removed.purchase).unwrap());
    removed.refused("undo_blocked");
    assert_eq!(removed.log.undo(&mut removed.world.conn, "anna", purchase).unwrap(), "transaction");
    assert_eq!(stored(&removed.world.conn), without_first);

    let World { mut conn, food, .. } = setup();
    let (purchase, lines) = buy(&mut conn, "2026-03-10", PKO, &[(10000, food)]);
    let first = refund(&mut conn, purchase, "2026-05-05", lines[0], 1000, CASH);
    let second = refund(&mut conn, purchase, "2026-05-06", lines[0], 2000, PKO);
    let before = stored(&conn);
    for newest_first in [true, false] {
        let mut log = UndoLog::default();
        let first_token = log.push("anna", remove_refund(&mut conn, first).unwrap());
        let second_token = log.push("anna", remove_refund(&mut conn, second).unwrap());
        let purchase_token = log.push("anna", remove_transaction(&mut conn, purchase).unwrap());
        let order = if newest_first { [second_token, first_token] } else { [first_token, second_token] };
        for token in order {
            assert_eq!(log.undo(&mut conn, "anna", token).unwrap_err(), "undo_blocked");
        }
        assert_eq!(log.undo(&mut conn, "anna", purchase_token).unwrap(), "transaction");
        for token in order {
            assert_eq!(log.undo(&mut conn, "anna", token).unwrap(), "refund");
        }
        assert_eq!(stored(&conn), before);
    }
}

#[test]
fn undo_of_a_deleted_purchase_with_refunds_compares_the_currencies() {
    for account in [REVOLUT, CASH] {
        let World { mut conn, food, .. } = setup();
        let (purchase, lines) = buy(&mut conn, "2026-03-10", REVOLUT, &[(10000, food)]);
        add_refund(&mut conn, &request(purchase, "2026-05-05", lines[0], &[(CASH, 1000, Some(4400))]), TODAY).unwrap();
        let before = stored(&conn);
        let mut log = UndoLog::default();
        let token = log.push("anna", remove_transaction(&mut conn, purchase).unwrap());
        let currency = if account == REVOLUT { "EUR" } else { "PLN" };
        change_currency(&conn, account, "USD").unwrap();
        let changed = stored(&conn);
        for _ in 0..2 {
            assert_eq!(log.undo(&mut conn, "anna", token).unwrap_err(), "refund_undo_conflict");
        }
        assert_eq!(stored(&conn), changed);
        change_currency(&conn, account, currency).unwrap();
        let removed = log.push("anna", remove_account(&mut conn, account).unwrap());
        assert_eq!(log.undo(&mut conn, "anna", token).unwrap_err(), "undo_blocked");
        assert_eq!(count(&conn, "transactions"), 0);
        assert_eq!(log.undo(&mut conn, "anna", removed).unwrap(), "account");
        assert_eq!(log.undo(&mut conn, "anna", token).unwrap(), "transaction");
        assert_eq!(stored(&conn), before);
    }
}

#[test]
fn undo_of_a_purchase_without_refunds_still_ignores_the_currency() {
    let World { mut conn, food, .. } = setup();
    let (purchase, lines) = buy(&mut conn, "2026-03-10", REVOLUT, &[(10000, food)]);
    let id = refund(&mut conn, purchase, "2026-05-05", lines[0], 1000, REVOLUT);
    remove_refund(&mut conn, id).unwrap();
    let mut log = UndoLog::default();
    let token = log.push("anna", remove_transaction(&mut conn, purchase).unwrap());
    change_currency(&conn, REVOLUT, "USD").unwrap();
    assert_eq!(log.undo(&mut conn, "anna", token).unwrap(), "transaction");
}

#[test]
fn undo_of_a_purchase_whose_id_or_line_id_is_taken_expires_and_restores_nothing() {
    for shorter in [false, true] {
        let World { mut conn, food, .. } = setup();
        let (purchase, lines) = buy(&mut conn, "2026-03-10", PKO, &[(10000, food)]);
        refund(&mut conn, purchase, "2026-05-05", lines[0], 1000, PKO);
        let mut log = UndoLog::default();
        let token = log.push("anna", remove_transaction(&mut conn, purchase).unwrap());
        if shorter {
            conn.execute("INSERT INTO transactions (id, kind, date, account_id, amount, rate_to_base) VALUES (90, 'expense', '2026-01-01', 1, 5, 1)", []).unwrap();
            conn.execute("INSERT INTO transaction_lines (id, transaction_id, amount, category_id) VALUES (?1, 90, 5, ?2)", params![lines[0], food]).unwrap();
        } else {
            assert_eq!(buy(&mut conn, "2026-04-01", PKO, &[(5, food)]).0, purchase);
        }
        let before = stored(&conn);
        assert_eq!(log.undo(&mut conn, "anna", token).unwrap_err(), "undo_expired");
        assert_eq!(stored(&conn), before);
        assert_eq!(count(&conn, "refunds"), 0);
    }
}

fn excess_of(conn: &Connection, refund_id: i64) -> Vec<Vec<SqlValue>> {
    rows(
        conn,
        &format!(
            "SELECT t.kind, t.date, t.account_id, t.amount, c.name, c.scope FROM refunds r JOIN transactions t ON t.id = r.excess_transaction_id
             JOIN transaction_lines l ON l.transaction_id = t.id JOIN categories c ON c.id = l.category_id WHERE r.id = {refund_id}"
        ),
    )
}

fn texts(values: &[&str]) -> Vec<SqlValue> {
    values.iter().map(|value| SqlValue::Text(value.to_string())).collect()
}

#[test]
fn a_refund_above_what_is_left_lowers_the_expense_and_books_the_rest_as_other_income() {
    let World { mut conn, food, .. } = setup();
    let (purchase, lines) = buy(&mut conn, "2026-03-10", PKO, &[(10000, food)]);
    let before = expenses(&conn, "2026-03");
    let id = refund(&mut conn, purchase, "2026-03-15", lines[0], 12000, PKO);
    assert_eq!(rows(&conn, "SELECT amount FROM refund_lines"), vec![vec![SqlValue::Integer(10000)]]);
    assert_eq!(rows(&conn, "SELECT account_id, amount, received FROM refund_payouts"), vec![vec![SqlValue::Integer(PKO), SqlValue::Integer(10000), SqlValue::Integer(10000)]]);
    let excess = excess_of(&conn, id);
    assert_eq!(excess.len(), 1);
    assert_eq!(excess[0][..2], texts(&["income", "2026-03-15"])[..]);
    assert_eq!(excess[0][2..4], [SqlValue::Integer(PKO), SqlValue::Integer(2000)]);
    assert_eq!(excess[0][4..], texts(&["Inne przychody", "general"])[..]);
    assert_eq!(before, (0, 10000, 0));
    assert_eq!(expenses(&conn, "2026-03"), (2000, 0, 0));
    let march = &query_year_months(&conn, 2026, &LineFilter::default()).unwrap()[2];
    assert_eq!((march.income, march.operating_expenses), (2000, 0));
    assert_eq!(balance(&conn, PKO, "2026-03-15"), 100000 - 10000 + 12000);
}

#[test]
fn the_excess_income_is_locked_and_goes_away_with_its_refund_or_purchase() {
    let World { mut conn, food, .. } = setup();
    let (purchase, lines) = buy(&mut conn, "2026-03-10", PKO, &[(10000, food)]);
    let empty = stored(&conn);
    let id = refund(&mut conn, purchase, "2026-03-15", lines[0], 12000, PKO);
    let excess: i64 = conn.query_row("SELECT excess_transaction_id FROM refunds WHERE id = ?1", params![id], |r| r.get(0)).unwrap();
    let with_refund = stored(&conn);
    assert_eq!(remove_transaction(&mut conn, excess).unwrap_err(), "refund_excess_locked");
    let mut edited = edit_of(&conn, excess);
    edited.description = "Changed".into();
    assert_eq!(save_transaction(&mut conn, Some(excess), &edited).unwrap_err(), "refund_excess_locked");
    assert_eq!(stored(&conn), with_refund);

    let mut log = UndoLog::default();
    let token = log.push("anna", remove_refund(&mut conn, id).unwrap());
    assert_eq!(stored(&conn), empty);
    assert_eq!(expenses(&conn, "2026-03"), (0, 10000, 0));
    log.undo(&mut conn, "anna", token).unwrap();
    assert_eq!(stored(&conn), with_refund);

    let token = log.push("anna", remove_transaction(&mut conn, purchase).unwrap());
    assert_eq!((count(&conn, "transactions"), count(&conn, "refunds")), (0, 0));
    log.undo(&mut conn, "anna", token).unwrap();
    assert_eq!(stored(&conn), with_refund);
}

#[test]
fn the_excess_comes_from_the_last_account_in_its_own_currency() {
    let World { mut conn, food, .. } = setup();
    let (purchase, lines) = buy(&mut conn, "2026-03-10", PKO, &[(10000, food)]);
    let whole = refund(&mut conn, purchase, "2026-03-15", lines[0], 4000, PKO);
    assert!(excess_of(&conn, whole).is_empty());
    let input = request(purchase, "2026-03-16", lines[0], &[(PKO, 6000, None), (CASH, 1500, None)]);
    let dropped = add_refund(&mut conn, &input, TODAY).unwrap();
    assert_eq!(rows(&conn, &format!("SELECT account_id, amount FROM refund_payouts WHERE refund_id = {dropped}")), vec![vec![SqlValue::Integer(PKO), SqlValue::Integer(6000)]]);
    assert_eq!(excess_of(&conn, dropped)[0][2..4], [SqlValue::Integer(CASH), SqlValue::Integer(1500)]);

    let (euro, euro_lines) = buy(&mut conn, "2026-03-10", REVOLUT, &[(5000, food)]);
    let foreign = add_refund(&mut conn, &request(euro, "2026-03-16", euro_lines[0], &[(PKO, 6000, Some(26000))]), TODAY).unwrap();
    assert_eq!(rows(&conn, &format!("SELECT amount, received FROM refund_payouts WHERE refund_id = {foreign}")), vec![vec![SqlValue::Integer(5000), SqlValue::Integer(21667)]]);
    assert_eq!(excess_of(&conn, foreign)[0][2..4], [SqlValue::Integer(PKO), SqlValue::Integer(4333)]);
}

