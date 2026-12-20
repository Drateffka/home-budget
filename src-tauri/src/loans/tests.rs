use super::*;
use crate::commands::{account_balance, net_worth, save_transaction};

const TODAY: &str = "2026-06-01";

fn setup() -> (Connection, i64) {
    let conn = db::open(std::path::Path::new(":memory:")).unwrap();
    conn.execute("INSERT INTO accounts (name, type, currency, opening_balance, opening_date) VALUES ('Main', 'current', 'PLN', 1000000, '2026-01-01')", [])
        .unwrap();
    let main = conn.last_insert_rowid();
    (conn, main)
}

fn input(direction: &str, counterparty: &str, amount: i64, date: &str, account_id: Option<i64>, due_date: Option<&str>) -> LoanInput {
    LoanInput {
        direction: direction.into(),
        counterparty: counterparty.into(),
        amount,
        date: Some(date.into()),
        account_id,
        due_date: due_date.map(String::from),
    }
}

fn transfer(conn: &mut Connection, from: i64, to: i64, amount: i64, date: &str) {
    let input = TransactionInput {
        kind: "transfer".into(),
        date: date.into(),
        description: String::new(),
        account_id: from,
        to_account_id: Some(to),
        amount,
        amount_to: None,
        lines: Vec::new(),
    };
    save_transaction(conn, None, &input).unwrap();
}

fn loan(conn: &Connection, id: i64) -> Loan {
    query_loans(conn, TODAY).unwrap().into_iter().find(|l| l.id == id).unwrap()
}

fn account(conn: &Connection, id: i64) -> (String, String, Option<String>, Option<String>, Option<String>, String, i64, String) {
    conn.query_row(
        "SELECT name, type, loan_direction, counterparty, due_date, currency, opening_balance, opening_date FROM accounts WHERE id = ?1",
        params![id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?)),
    )
    .unwrap()
}

#[test]
fn a_loan_given_from_an_account_creates_the_loan_and_its_transfer() {
    let (mut conn, main) = setup();
    let worth = net_worth(&conn, "2026-03-31").unwrap();
    let id = create_loan_in(&mut conn, &input("lent", " Colleague ", 150000, "2026-03-10", Some(main), Some("2027-03-31")), TODAY).unwrap();
    assert_eq!(
        account(&conn, id),
        ("Colleague".into(), "loan".into(), Some("lent".into()), Some("Colleague".into()), Some("2027-03-31".into()), "PLN".into(), 0, "2026-03-10".into())
    );
    assert_eq!(account_balance(&conn, id, "2026-03-10").unwrap(), 150000);
    assert_eq!(account_balance(&conn, main, "2026-03-10").unwrap(), 850000);
    assert_eq!(net_worth(&conn, "2026-03-31").unwrap(), worth);
    let listed = loan(&conn, id);
    assert_eq!((listed.direction.as_str(), listed.remaining, listed.base_remaining, listed.last_repayment, listed.overdue, listed.settled), ("lent", 150000, Some(150000), None, false, false));
}

#[test]
fn a_loan_received_moves_money_to_the_account_and_has_a_negative_balance() {
    let (mut conn, main) = setup();
    let worth = net_worth(&conn, "2026-03-31").unwrap();
    let id = create_loan_in(&mut conn, &input("borrowed", "Parents", 1200000, "2026-02-01", Some(main), None), TODAY).unwrap();
    assert_eq!(account_balance(&conn, id, TODAY).unwrap(), -1200000);
    assert_eq!(account_balance(&conn, main, TODAY).unwrap(), 2200000);
    assert_eq!(net_worth(&conn, "2026-03-31").unwrap(), worth);
    transfer(&mut conn, main, id, 100000, "2026-03-01");
    assert_eq!(net_worth(&conn, "2026-03-31").unwrap(), worth);
    let listed = loan(&conn, id);
    assert_eq!((listed.direction.as_str(), listed.remaining), ("borrowed", 1100000));
    assert_eq!(listed.last_repayment, Some(Repayment { date: "2026-03-01".into(), amount: 100000 }));
}

#[test]
fn without_a_transfer_the_amount_is_the_opening_balance() {
    let (mut conn, _) = setup();
    let lent = create_loan_in(&mut conn, &input("lent", "Brother", 600000, "2025-11-01", None, None), TODAY).unwrap();
    let borrowed = create_loan_in(&mut conn, &input("borrowed", "Friend", 300000, "2025-12-01", None, None), TODAY).unwrap();
    assert_eq!((account(&conn, lent).6, account(&conn, lent).7.as_str()), (600000, "2025-11-01"));
    assert_eq!(account(&conn, borrowed).6, -300000);
    assert_eq!(conn.query_row("SELECT COUNT(*) FROM transactions", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
    assert_eq!((loan(&conn, lent).remaining, loan(&conn, borrowed).remaining), (600000, 300000));
}

#[test]
fn a_taken_name_gets_a_number_and_the_input_is_validated() {
    let (mut conn, _) = setup();
    let first = create_loan_in(&mut conn, &input("lent", "Main", 100, "2026-01-05", None, None), TODAY).unwrap();
    let second = create_loan_in(&mut conn, &input("lent", "main", 100, "2026-01-05", None, None), TODAY).unwrap();
    assert_eq!((account(&conn, first).0.as_str(), account(&conn, second).0.as_str()), ("Main (2)", "main (3)"));
    let today = create_loan_in(&mut conn, &LoanInput { date: None, ..input("lent", "Today", 100, "", None, None) }, TODAY).unwrap();
    assert_eq!(account(&conn, today).7, TODAY);

    conn.execute("INSERT INTO accounts (name, type, currency, opening_balance, opening_date, archived_at) VALUES ('Old', 'current', 'PLN', 0, '2026-01-01', '2026-02-01')", [])
        .unwrap();
    let old = conn.last_insert_rowid();
    let mut check = |loan: LoanInput| create_loan_in(&mut conn, &loan, TODAY).unwrap_err();
    assert_eq!(check(input("both", "A", 100, "2026-01-05", None, None)), "loan_direction_required");
    assert_eq!(check(input("lent", "  ", 100, "2026-01-05", None, None)), "counterparty_required");
    assert_eq!(check(input("lent", "A", 0, "2026-01-05", None, None)), "amount_invalid");
    assert_eq!(check(input("lent", "A", 100, "2026-02-30", None, None)), "invalid_date");
    assert_eq!(check(input("lent", "A", 100, "2026-01-05", None, Some("soon"))), "invalid_date");
    assert_eq!(check(input("lent", "A", 100, "2026-01-05", Some(9999), None)), "account_required");
    assert_eq!(check(input("lent", "A", 100, "2026-01-05", Some(first), None)), "account_required");
    assert_eq!(check(input("lent", "A", 100, "2026-01-05", Some(old), None)), "account_archived");
    assert_eq!(conn.query_row("SELECT COUNT(*) FROM accounts WHERE name = 'A'", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
}

#[test]
fn remaining_last_repayment_overdue_and_settled_follow_the_movements() {
    let (mut conn, main) = setup();
    let id = create_loan_in(&mut conn, &input("lent", "Neighbour", 100000, "2026-01-10", Some(main), Some("2026-03-01")), TODAY).unwrap();
    transfer(&mut conn, id, main, 30000, "2026-02-01");
    transfer(&mut conn, main, id, 5000, "2026-02-10");
    let open = loan(&conn, id);
    assert_eq!((open.remaining, open.overdue, open.settled), (75000, true, false));
    assert_eq!(open.last_repayment, Some(Repayment { date: "2026-02-01".into(), amount: 30000 }));

    transfer(&mut conn, id, main, 75000, "2026-04-01");
    let settled = loan(&conn, id);
    assert_eq!((settled.remaining, settled.overdue, settled.settled), (0, false, true));
    assert_eq!((settled.settled_on.as_deref(), settled.settled_by.as_deref()), (Some("2026-04-01"), Some("repayment")));

    transfer(&mut conn, main, id, 2000, "2026-05-01");
    let back = loan(&conn, id);
    assert_eq!((back.remaining, back.settled, back.settled_on), (2000, false, None));

    transfer(&mut conn, id, main, 2000, "2026-07-01");
    assert_eq!((loan(&conn, id).settled, loan(&conn, id).settled_on.as_deref()), (true, Some("2026-07-01")));
}

#[test]
fn a_loan_brought_to_zero_by_a_forgiveness_is_settled_as_forgiven() {
    let (mut conn, main) = setup();
    let lent = create_loan_in(&mut conn, &input("lent", "Cousin", 100000, "2026-01-10", Some(main), None), TODAY).unwrap();
    transfer(&mut conn, lent, main, 60000, "2026-02-01");
    conn.execute(
        "INSERT INTO transactions (kind, date, description, account_id, amount, rate_to_base) VALUES ('expense', '2026-03-01', 'Forgiveness: Cousin', ?1, 40000, 1.0)",
        params![lent],
    )
    .unwrap();
    let forgiven = loan(&conn, lent);
    assert_eq!((forgiven.settled, forgiven.settled_on.as_deref(), forgiven.settled_by.as_deref()), (true, Some("2026-03-01"), Some("forgiveness")));
    assert_eq!(forgiven.last_repayment, Some(Repayment { date: "2026-02-01".into(), amount: 60000 }));

    let borrowed = create_loan_in(&mut conn, &input("borrowed", "Lender", 50000, "2026-01-10", None, None), TODAY).unwrap();
    conn.execute(
        "INSERT INTO transactions (kind, date, description, account_id, amount, rate_to_base) VALUES ('income', '2026-02-01', 'Forgiveness: Lender', ?1, 20000, 1.0)",
        params![borrowed],
    )
    .unwrap();
    transfer(&mut conn, main, borrowed, 30000, "2026-03-05");
    let repaid = loan(&conn, borrowed);
    assert_eq!((repaid.settled, repaid.settled_by.as_deref(), repaid.last_repayment), (true, Some("repayment"), Some(Repayment { date: "2026-03-05".into(), amount: 30000 })));
}

#[test]
fn paired_investment_accounts_and_other_types_are_not_loans() {
    let (mut conn, main) = setup();
    let id = create_loan_in(&mut conn, &input("lent", "Pair", 100, "2026-01-10", None, None), TODAY).unwrap();
    conn.execute("INSERT INTO assets (kind, role, name, currency, account_id) VALUES ('securities', 'own_use', 'Fund', 'PLN', ?1)", params![id]).unwrap();
    let ids: Vec<i64> = query_loans(&conn, TODAY).unwrap().iter().map(|l| l.id).collect();
    assert!(!ids.contains(&id) && !ids.contains(&main));
}

fn balance(conn: &Connection, id: i64) -> i64 {
    account_balance(conn, id, "9999-12-31").unwrap()
}

fn worth(conn: &Connection) -> i64 {
    net_worth(conn, TODAY).unwrap().0
}

#[test]
fn a_full_forgiveness_settles_a_given_loan_and_lowers_net_worth() {
    let (mut conn, main) = setup();
    let id = create_loan_in(&mut conn, &input("lent", "Cousin", 100000, "2026-01-10", Some(main), None), TODAY).unwrap();
    let before = worth(&conn);
    let entry = forgive(&mut conn, id, 100000, "2026-05-01", TODAY).unwrap();
    let stored: (String, String, String, i64, i64) = conn
        .query_row("SELECT kind, date, description, account_id, amount FROM transactions WHERE id = ?1", params![entry], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
        })
        .unwrap();
    assert_eq!(stored, ("expense".into(), "2026-05-01".into(), "Umorzenie: Cousin".into(), id, 100000));
    assert_eq!(conn.query_row("SELECT COUNT(*) FROM transaction_lines", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
    assert_eq!(balance(&conn, id), 0);
    assert_eq!(worth(&conn), before - 100000);
    let settled = loan(&conn, id);
    assert_eq!((settled.settled, settled.settled_on.as_deref(), settled.settled_by.as_deref()), (true, Some("2026-05-01"), Some("forgiveness")));
    assert_eq!(conn.query_row("SELECT archived_at IS NULL FROM accounts WHERE id = ?1", params![id], |r| r.get::<_, bool>(0)).unwrap(), true);
    assert_eq!(forgive(&mut conn, id, 1, "2026-05-02", TODAY).unwrap_err(), "loan_settled");
}

#[test]
fn a_forgiveness_of_a_received_loan_is_income_on_the_loan_and_raises_net_worth() {
    let (mut conn, main) = setup();
    conn.execute("INSERT OR REPLACE INTO settings (key, value) VALUES ('locale', 'en')", []).unwrap();
    let id = create_loan_in(&mut conn, &input("borrowed", "Parents", 1200000, "2026-01-10", Some(main), None), TODAY).unwrap();
    transfer(&mut conn, main, id, 100000, "2026-02-01");
    let before = worth(&conn);
    let entry = forgive(&mut conn, id, 300000, "2026-05-01", TODAY).unwrap();
    let (kind, description): (String, String) =
        conn.query_row("SELECT kind, description FROM transactions WHERE id = ?1", params![entry], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
    assert_eq!((kind.as_str(), description.as_str()), ("income", "Forgiveness: Parents"));
    assert_eq!(worth(&conn), before + 300000);
    let partial = loan(&conn, id);
    assert_eq!((partial.remaining, partial.settled), (800000, false));
    assert_eq!(partial.last_repayment, Some(Repayment { date: "2026-02-01".into(), amount: 100000 }));
}

#[test]
fn the_forgiven_amount_must_be_above_zero_and_not_above_the_remaining_amount() {
    let (mut conn, main) = setup();
    let id = create_loan_in(&mut conn, &input("lent", "Friend", 50000, "2026-01-10", Some(main), None), TODAY).unwrap();
    assert_eq!(forgive(&mut conn, id, 0, "2026-05-01", TODAY).unwrap_err(), "forgiveness_amount_invalid");
    assert_eq!(forgive(&mut conn, id, -5, "2026-05-01", TODAY).unwrap_err(), "forgiveness_amount_invalid");
    assert_eq!(forgive(&mut conn, id, 50001, "2026-05-01", TODAY).unwrap_err(), "forgiveness_amount_invalid");
    assert_eq!(forgive(&mut conn, id, 100, "2026-06-02", TODAY).unwrap_err(), "date_in_future");
    assert_eq!(forgive(&mut conn, id, 100, "2026-02-30", TODAY).unwrap_err(), "invalid_date");
    assert_eq!(forgive(&mut conn, main, 100, "2026-05-01", TODAY).unwrap_err(), "account_required");
    assert_eq!(forgive(&mut conn, 9999, 100, "2026-05-01", TODAY).unwrap_err(), "not_found");
    assert_eq!(conn.query_row("SELECT COUNT(*) FROM transactions WHERE kind <> 'transfer'", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
    forgive(&mut conn, id, 50000, TODAY, TODAY).unwrap();
}

#[test]
fn the_settled_label_follows_the_entry_that_brought_the_loan_to_zero() {
    let (mut conn, main) = setup();
    let repaid_then_forgiven = create_loan_in(&mut conn, &input("lent", "A", 100000, "2026-01-10", Some(main), None), TODAY).unwrap();
    transfer(&mut conn, repaid_then_forgiven, main, 70000, "2026-02-01");
    forgive(&mut conn, repaid_then_forgiven, 30000, "2026-03-01", TODAY).unwrap();
    assert_eq!(loan(&conn, repaid_then_forgiven).settled_by.as_deref(), Some("forgiveness"));

    let forgiven_then_repaid = create_loan_in(&mut conn, &input("borrowed", "B", 100000, "2026-01-10", Some(main), None), TODAY).unwrap();
    forgive(&mut conn, forgiven_then_repaid, 30000, "2026-02-01", TODAY).unwrap();
    transfer(&mut conn, main, forgiven_then_repaid, 70000, "2026-03-01");
    let label = loan(&conn, forgiven_then_repaid);
    assert_eq!((label.settled_on.as_deref(), label.settled_by.as_deref()), (Some("2026-03-01"), Some("repayment")));
}

#[test]
fn a_forgiveness_changes_no_figure_is_locked_and_deleting_it_undoes_it() {
    let (mut conn, main) = setup();
    let category = |kind: &str, name: &str| {
        conn.execute("INSERT INTO categories (kind, expense_class, name, scope) VALUES (?1, CASE ?1 WHEN 'expense' THEN 'operating' END, ?2, 'general')", params![kind, name])
            .unwrap();
        conn.last_insert_rowid()
    };
    let salary = category("income", "Invented pay");
    let food = category("expense", "Invented food");
    let line = |amount: i64, category_id: i64| crate::commands::LineInput { id: None, amount, category_id: Some(category_id), ..Default::default() };
    let spend = |kind: &str, account_id: i64, lines: Vec<crate::commands::LineInput>| TransactionInput {
        kind: kind.into(),
        date: "2026-05-03".into(),
        description: "x".into(),
        account_id,
        to_account_id: None,
        amount: lines.iter().map(|l| l.amount).sum(),
        amount_to: None,
        lines,
    };
    save_transaction(&mut conn, None, &spend("income", main, vec![line(500000, salary)])).unwrap();
    save_transaction(&mut conn, None, &spend("expense", main, vec![line(20000, food)])).unwrap();
    conn.execute("INSERT INTO budgets (month, category_id, planned) VALUES ('2026-05', ?1, 50000)", params![food]).unwrap();
    let id = create_loan_in(&mut conn, &input("lent", "Brother", 100000, "2026-01-10", Some(main), None), TODAY).unwrap();
    let summary = serde_json::to_value(crate::commands::summary(&conn, "2026-05").unwrap()).unwrap();
    let budget = serde_json::to_value(crate::commands::budget_rows(&conn, "2026-05").unwrap()).unwrap();
    let analysis = |conn: &Connection| {
        crate::analysis_export::analysis(conn, "2026-05-01", "2026-05-31").unwrap().months.iter().map(|m| (m.income, m.operating, m.capital)).collect::<Vec<_>>()
    };
    let figures = analysis(&conn);

    let entry = forgive(&mut conn, id, 100000, "2026-05-02", TODAY).unwrap();
    let mut after = serde_json::to_value(crate::commands::summary(&conn, "2026-05").unwrap()).unwrap();
    let mut before = summary.clone();
    assert_eq!(after["funds"].as_i64().unwrap(), before["funds"].as_i64().unwrap() - 100000);
    for value in [&mut after, &mut before] {
        value.as_object_mut().unwrap().retain(|key, _| !key.contains("worth") && !key.starts_with("funds"));
    }
    assert_eq!(after, before);
    assert_eq!(serde_json::to_value(crate::commands::budget_rows(&conn, "2026-05").unwrap()).unwrap(), budget);
    assert_eq!(analysis(&conn), figures);
    let rows = serde_json::to_value(crate::commands::read_transactions(&conn, Some("2026-05"), None).unwrap()).unwrap();
    assert!(rows.as_array().unwrap().iter().any(|t| t["id"] == entry && t["booking"] == "forgiveness"));

    let edit = spend("expense", id, vec![line(100000, food)]);
    assert_eq!(save_transaction(&mut conn, Some(entry), &edit).unwrap_err(), "sale_transaction_locked");
    assert!(loan(&conn, id).settled);
    crate::commands::remove_transaction(&mut conn, entry).unwrap();
    assert_eq!(balance(&conn, id), 100000);
    let back = loan(&conn, id);
    assert_eq!((back.settled, back.remaining), (false, 100000));
}

#[test]
fn an_archived_loan_leaves_the_loans_section() {
    let (mut conn, _) = setup();
    let id = create_loan_in(&mut conn, &input("lent", "Old", 100, "2026-01-10", None, None), TODAY).unwrap();
    conn.execute("UPDATE accounts SET archived_at = '2026-02-01' WHERE id = ?1", params![id]).unwrap();
    assert!(query_loans(&conn, TODAY).unwrap().is_empty());
}
