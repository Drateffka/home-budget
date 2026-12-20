use super::*;
use crate::commands::{
    LineInput, UndoLog, account_balance, archive_account, net_worth, remove_account, remove_transaction, save_account, save_transaction, summary,
};

const TODAY: &str = "2026-12-01";

struct Setup {
    conn: Connection,
    main: i64,
    savings: i64,
}

fn setup() -> Setup {
    let conn = db::open(std::path::Path::new(":memory:")).unwrap();
    let account = |name: &str, currency: &str, opening: i64| {
        conn.execute(
            "INSERT INTO accounts (name, type, currency, opening_balance, opening_date) VALUES (?1, 'current', ?2, ?3, '2026-01-01')",
            params![name, currency, opening],
        )
        .unwrap();
        conn.last_insert_rowid()
    };
    let main = account("Main", "PLN", 10_000_000);
    let savings = account("Savings", "PLN", 0);
    Setup { conn, main, savings }
}

fn bonds_type(conn: &Connection) -> i64 {
    conn.query_row("SELECT id FROM investment_types ORDER BY id LIMIT 1", [], |r| r.get(0)).unwrap()
}

fn new_input(conn: &Connection, name: &str, currency: &str, account_id: Option<i64>, date: &str, amount: i64) -> InvestmentInput {
    InvestmentInput {
        name: name.into(),
        investment_type_id: Some(bonds_type(conn)),
        currency: currency.into(),
        notes: String::new(),
        account_id,
        pair_account_id: None,
        date: Some(date.into()),
        amount: Some(amount),
        amount_to: None,
    }
}

fn create(s: &mut Setup, name: &str, date: &str, amount: i64) -> i64 {
    let input = new_input(&s.conn, name, "PLN", Some(s.main), date, amount);
    create_investment_in(&mut s.conn, &input, TODAY).unwrap()
}

fn trade(account_id: i64, date: &str, amount: i64, all: bool) -> TradeInput {
    TradeInput { account_id, date: date.into(), amount, amount_to: None, all }
}

fn account_of(conn: &Connection, asset_id: i64) -> i64 {
    conn.query_row("SELECT account_id FROM assets WHERE id = ?1", params![asset_id], |r| r.get(0)).unwrap()
}

fn find(conn: &Connection, id: i64, today: &str) -> Investment {
    query_investments(conn, today).unwrap().investments.into_iter().find(|i| i.id == id).unwrap()
}

fn category(conn: &Connection, kind: &str, name: &str) -> i64 {
    conn.execute(
        "INSERT INTO categories (kind, expense_class, name, scope) VALUES (?1, CASE ?1 WHEN 'expense' THEN 'operating' END, ?2, 'general')",
        params![kind, name],
    )
    .unwrap();
    conn.last_insert_rowid()
}

fn booking(kind: &str, account_id: i64, date: &str, amount: i64, category_id: i64, asset_id: Option<i64>) -> TransactionInput {
    TransactionInput {
        kind: kind.into(),
        date: date.into(),
        description: String::new(),
        account_id,
        to_account_id: None,
        amount,
        amount_to: None,
        lines: vec![LineInput { amount, category_id: Some(category_id), asset_id, ..Default::default() }],
    }
}

fn snapshot(conn: &Connection) -> Vec<String> {
    let mut rows = Vec::new();
    for sql in [
        "SELECT json_group_array(json_array(id, name, type, currency, opening_balance, archived_at)) FROM accounts",
        "SELECT json_group_array(json_array(id, name, kind, currency, account_id, archived_at, investment_type_id)) FROM assets",
        "SELECT json_group_array(json_array(id, kind, date, account_id, to_account_id, amount, amount_to)) FROM transactions",
        "SELECT json_group_array(json_array(asset_id, date, value)) FROM asset_valuations",
    ] {
        rows.push(conn.query_row(sql, [], |r| r.get(0)).unwrap());
    }
    rows
}

#[test]
fn creating_an_investment_moves_money_but_not_net_worth_or_month_figures() {
    let mut s = setup();
    let before = net_worth(&s.conn, "2026-01-31").unwrap();
    let month_before = summary(&s.conn, "2026-01").unwrap();
    let id = create(&mut s, "Bonds A", "2026-01-10", 1_000_000);
    let account = account_of(&s.conn, id);
    assert_eq!(account_balance(&s.conn, s.main, "2026-01-31").unwrap(), 9_000_000);
    assert_eq!(account_balance(&s.conn, account, "2026-01-31").unwrap(), 1_000_000);
    assert_eq!(crate::assets::asset_value(&s.conn, id, "2026-01-31").unwrap(), Some((1_000_000, "2026-01-10".into())));
    assert_eq!(net_worth(&s.conn, "2026-01-31").unwrap(), before);
    let mut month_after = serde_json::to_value(summary(&s.conn, "2026-01").unwrap()).unwrap();
    let mut month_before = serde_json::to_value(&month_before).unwrap();
    assert_eq!(month_after["funds"].as_i64().unwrap(), month_before["funds"].as_i64().unwrap() - 1_000_000);
    for key in ["funds", "funds_change"] {
        month_after[key] = serde_json::Value::Null;
        month_before[key] = serde_json::Value::Null;
    }
    assert_eq!(month_after, month_before);
    let (kind, role, type_id, name): (String, String, i64, String) = s
        .conn
        .query_row("SELECT kind, role, investment_type_id, (SELECT name FROM accounts WHERE id = ?2) FROM assets WHERE id = ?1", params![id, account], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })
        .unwrap();
    assert_eq!((kind.as_str(), role.as_str(), type_id, name.as_str()), ("securities", "own_use", bonds_type(&s.conn), "Bonds A"));
    assert_eq!(crate::assets::asset_value(&s.conn, id, "2026-01-09").unwrap(), None);
}

#[test]
fn the_worked_example_gives_value_paid_in_withdrawn_income_and_gain_on_each_date() {
    let mut s = setup();
    let interest = category(&s.conn, "income", "Interest");
    let id = create(&mut s, "Bonds A", "2026-01-10", 1_000_000);
    let account = account_of(&s.conn, id);
    let check = |conn: &Connection, date: &str, value: i64, paid_in: i64, withdrawn: i64, income: i64, gain: i64| {
        let found = find(conn, id, date);
        assert_eq!((found.value, found.paid_in, found.withdrawn, found.income, found.gain), (value, paid_in, withdrawn, income, gain), "{date}");
    };
    check(&s.conn, "2026-01-10", 1_000_000, 1_000_000, 0, 0, 0);
    crate::assets::write_valuation(&mut s.conn, id, None, "2026-03-31", 1_040_000, TODAY).unwrap();
    check(&s.conn, "2026-03-31", 1_040_000, 1_000_000, 0, 0, 40_000);
    buy_in(&mut s.conn, id, &trade(s.main, "2026-05-05", 500_000, false), TODAY).unwrap();
    check(&s.conn, "2026-05-05", 1_540_000, 1_500_000, 0, 0, 40_000);
    sell_in(&mut s.conn, id, &trade(s.savings, "2026-07-01", 300_000, false), TODAY).unwrap();
    check(&s.conn, "2026-07-01", 1_240_000, 1_500_000, 300_000, 0, 40_000);
    save_transaction(&mut s.conn, None, &booking("income", s.main, "2026-08-20", 20_000, interest, Some(id))).unwrap();
    check(&s.conn, "2026-08-20", 1_240_000, 1_500_000, 300_000, 20_000, 60_000);
    crate::assets::write_valuation(&mut s.conn, id, None, "2026-09-30", 1_290_000, TODAY).unwrap();
    check(&s.conn, "2026-09-30", 1_290_000, 1_500_000, 300_000, 20_000, 110_000);
    sell_in(&mut s.conn, id, &trade(s.savings, "2026-11-15", 1_310_000, true), TODAY).unwrap();
    check(&s.conn, "2026-11-15", 0, 1_500_000, 1_610_000, 20_000, 130_000);
    let closed = find(&s.conn, id, TODAY);
    assert!(closed.closed);
    assert_eq!(closed.closed_on.as_deref(), Some("2026-11-15"));
    assert!((closed.return_rate.unwrap() - 130_000.0 / 1_500_000.0).abs() < 1e-9);
    assert_eq!(account_balance(&s.conn, account, TODAY).unwrap(), -110_000);
    let archived: (String, String) = s
        .conn
        .query_row("SELECT a.archived_at, acc.archived_at FROM assets a JOIN accounts acc ON acc.id = a.account_id WHERE a.id = ?1", params![id], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .unwrap();
    assert_eq!(archived, ("2026-11-15".into(), "2026-11-15".into()));
    let detail = query_detail(&s.conn, id, TODAY).unwrap();
    let kinds: Vec<&str> = detail.history.iter().map(|h| h.kind.as_str()).collect();
    assert_eq!(kinds, vec!["sale", "valuation", "income", "sale", "buy", "valuation", "buy"]);
}

#[test]
fn a_value_update_includes_its_own_day_and_the_value_never_drops_below_zero() {
    let mut s = setup();
    let id = create(&mut s, "Fund", "2026-02-01", 100_000);
    crate::assets::write_valuation(&mut s.conn, id, None, "2026-02-01", 120_000, TODAY).unwrap();
    assert_eq!(find(&s.conn, id, "2026-02-01").value, 120_000);
    sell_in(&mut s.conn, id, &trade(s.savings, "2026-02-10", 150_000, false), TODAY).unwrap();
    assert_eq!(find(&s.conn, id, "2026-02-10").value, 0);
}

#[test]
fn net_worth_counts_each_investment_once_and_a_closed_one_as_zero() {
    let mut s = setup();
    let others = |conn: &Connection, date: &str| account_balance(conn, 1, date).unwrap() + account_balance(conn, 2, date).unwrap();
    let id = create(&mut s, "Bonds A", "2026-01-10", 1_000_000);
    let value = |conn: &Connection, date: &str| find(conn, id, date).value;
    let steps: Vec<(&str, Box<dyn Fn(&mut Setup)>)> = vec![
        ("2026-01-10", Box::new(|_: &mut Setup| {})),
        ("2026-03-31", Box::new(move |s: &mut Setup| crate::assets::write_valuation(&mut s.conn, id, None, "2026-03-31", 1_040_000, TODAY).unwrap())),
        ("2026-05-05", Box::new(move |s: &mut Setup| buy_in(&mut s.conn, id, &trade(s.main, "2026-05-05", 500_000, false), TODAY).unwrap())),
        ("2026-11-15", Box::new(move |s: &mut Setup| sell_in(&mut s.conn, id, &trade(s.savings, "2026-11-15", 1_650_000, true), TODAY).unwrap())),
    ];
    for (date, step) in steps {
        step(&mut s);
        assert_eq!(net_worth(&s.conn, date).unwrap(), (others(&s.conn, date) + value(&s.conn, date), false), "{date}");
    }
    assert_eq!(value(&s.conn, "2026-11-15"), 0);
    assert_eq!(account_balance(&s.conn, account_of(&s.conn, id), TODAY).unwrap(), -150_000);
    assert_eq!(net_worth(&s.conn, TODAY).unwrap(), (others(&s.conn, TODAY), false));
}

#[test]
fn a_pln_account_buying_a_euro_investment_stores_both_amounts() {
    let mut s = setup();
    s.conn.execute("INSERT INTO exchange_rates (currency, date, rate) VALUES ('EUR', '2026-01-01', 4.0)", []).unwrap();
    let interest = category(&s.conn, "income", "Dividends");
    let mut input = new_input(&s.conn, "World ETF", "EUR", Some(s.main), "2026-02-01", 400_000);
    let refused = create_investment_in(&mut s.conn, &input, TODAY);
    assert_eq!(refused, Err("amount_to_required".into()));
    input.amount_to = Some(100_000);
    let id = create_investment_in(&mut s.conn, &input, TODAY).unwrap();
    let stored: (i64, i64) =
        s.conn.query_row("SELECT amount, amount_to FROM transactions WHERE to_account_id = ?1", params![account_of(&s.conn, id)], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
    assert_eq!(stored, (400_000, 100_000));
    crate::assets::write_valuation(&mut s.conn, id, None, "2026-03-01", 110_000, TODAY).unwrap();
    save_transaction(&mut s.conn, None, &booking("income", s.main, "2026-03-10", 8_000, interest, Some(id))).unwrap();
    let found = find(&s.conn, id, "2026-03-31");
    assert_eq!((found.currency.as_str(), found.value, found.paid_in, found.income, found.gain), ("EUR", 110_000, 100_000, 2_000, 12_000));
    assert_eq!((found.base_value, found.base_gain), (Some(440_000), Some(48_000)));
    let list = query_investments(&s.conn, "2026-03-31").unwrap();
    assert_eq!(list.total_value, 440_000);
    assert!((list.gain_rate.unwrap() - 0.12).abs() < 1e-9);
    let mut sale = trade(s.savings, "2026-04-01", 50_000, false);
    assert_eq!(sell_in(&mut s.conn, id, &sale, TODAY), Err("amount_to_required".into()));
    sale.amount_to = Some(210_000);
    sell_in(&mut s.conn, id, &sale, TODAY).unwrap();
    assert_eq!(account_balance(&s.conn, s.savings, TODAY).unwrap(), 210_000);
    assert_eq!(find(&s.conn, id, "2026-04-01").value, 60_000);
}

#[test]
fn an_investment_can_start_without_a_transfer_or_on_an_existing_account() {
    let mut s = setup();
    let opening = new_input(&s.conn, "Old fund", "PLN", None, "2026-01-05", 300_000);
    let id = create_investment_in(&mut s.conn, &opening, TODAY).unwrap();
    let found = find(&s.conn, id, TODAY);
    assert_eq!((found.value, found.paid_in, found.gain), (300_000, 300_000, 0));
    assert_eq!(account_balance(&s.conn, s.main, TODAY).unwrap(), 10_000_000);
    s.conn
        .execute("INSERT INTO accounts (name, type, currency, opening_balance, opening_date) VALUES ('Broker', 'investment', 'PLN', 50000, '2026-01-01')", [])
        .unwrap();
    let broker = s.conn.last_insert_rowid();
    let mut paired = new_input(&s.conn, "Broker portfolio", "PLN", None, "2026-02-01", 0);
    paired.pair_account_id = Some(broker);
    let id = create_investment_in(&mut s.conn, &paired, TODAY).unwrap();
    assert_eq!(account_of(&s.conn, id), broker);
    let found = find(&s.conn, id, TODAY);
    assert_eq!((found.value, found.paid_in), (50_000, 50_000));
    let name: String = s.conn.query_row("SELECT name FROM accounts WHERE id = ?1", params![broker], |r| r.get(0)).unwrap();
    assert_eq!(name, "Broker portfolio");
}

#[test]
fn partial_sales_keep_the_investment_open_and_full_sales_close_it_until_undone() {
    let mut s = setup();
    let id = create(&mut s, "Shares", "2026-01-10", 500_000);
    let before_close = snapshot(&s.conn);
    let balances = |conn: &Connection| (account_balance(conn, 1, TODAY).unwrap(), account_balance(conn, 2, TODAY).unwrap());
    let before_balances = balances(&s.conn);
    sell_in(&mut s.conn, id, &trade(s.savings, "2026-06-01", 520_000, true), TODAY).unwrap();
    assert!(find(&s.conn, id, TODAY).closed);
    assert_eq!(buy_in(&mut s.conn, id, &trade(s.main, "2026-07-01", 1, false), TODAY), Err("investment_closed".into()));
    assert_eq!(sell_in(&mut s.conn, id, &trade(s.main, "2026-07-01", 1, false), TODAY), Err("investment_closed".into()));
    undo_close_in(&mut s.conn, id).unwrap();
    assert_eq!(snapshot(&s.conn)[..2], before_close[..2]);
    assert_eq!(balances(&s.conn), before_balances);
    assert_eq!(undo_close_in(&mut s.conn, id), Err("investment_not_closed".into()));
    assert_eq!(find(&s.conn, id, TODAY).value, 500_000);
}

#[test]
fn deleting_an_investment_removes_both_rows_and_undo_restores_them_exactly() {
    let mut s = setup();
    let id = create(&mut s, "Bonds B", "2026-01-10", 400_000);
    crate::assets::write_valuation(&mut s.conn, id, None, "2026-02-01", 410_000, TODAY).unwrap();
    sell_in(&mut s.conn, id, &trade(s.savings, "2026-03-01", 100_000, false), TODAY).unwrap();
    let before = snapshot(&s.conn);
    let worth = net_worth(&s.conn, TODAY).unwrap();
    let mut log = UndoLog::default();
    let token = log.push("anna", remove_investment(&mut s.conn, id).unwrap());
    let empty: i64 = s.conn.query_row("SELECT (SELECT COUNT(*) FROM assets) + (SELECT COUNT(*) FROM transactions)", [], |r| r.get(0)).unwrap();
    assert_eq!(empty, 0);
    assert_eq!(account_balance(&s.conn, s.main, TODAY).unwrap(), 10_000_000);
    assert_eq!(log.undo(&mut s.conn, "anna", token), Ok("investment"));
    assert_eq!(snapshot(&s.conn), before);
    assert_eq!(net_worth(&s.conn, TODAY).unwrap(), worth);
}

#[test]
fn an_investment_with_linked_income_cannot_be_deleted() {
    let mut s = setup();
    let interest = category(&s.conn, "income", "Interest");
    let id = create(&mut s, "Bonds C", "2026-01-10", 400_000);
    save_transaction(&mut s.conn, None, &booking("income", s.main, "2026-02-01", 1_000, interest, Some(id))).unwrap();
    let before = snapshot(&s.conn);
    assert_eq!(remove_investment(&mut s.conn, id).err(), Some("investment_in_use".into()));
    assert_eq!(snapshot(&s.conn), before);
}

#[test]
fn account_lists_carry_the_investment_name_of_a_paired_account() {
    let mut s = setup();
    let id = create(&mut s, "Bonds A", "2026-01-10", 100_000);
    let account = account_of(&s.conn, id);
    s.conn.execute("UPDATE accounts SET name = 'Broker 1' WHERE id = ?1", params![account]).unwrap();
    let listed = crate::commands::query_accounts(&s.conn, "2026-01", None).unwrap();
    let names: Vec<(i64, Option<String>)> = listed
        .iter()
        .map(|a| serde_json::to_value(a).unwrap())
        .map(|v| (v["id"].as_i64().unwrap(), v["investment_name"].as_str().map(String::from)))
        .collect();
    assert!(names.contains(&(account, Some("Bonds A".into()))));
    assert!(names.contains(&(s.main, None)));
    let options = crate::bank_import::session::account_options(&s.conn).unwrap();
    assert_eq!(options.iter().find(|o| o.id == account).unwrap().investment_name.as_deref(), Some("Bonds A"));
    assert_eq!(options.iter().find(|o| o.id == s.main).unwrap().investment_name, None);
}

#[test]
fn update_changes_name_type_and_notes_on_both_rows() {
    let mut s = setup();
    let id = create(&mut s, "Bonds A", "2026-01-10", 100_000);
    create(&mut s, "Bonds B", "2026-01-10", 100_000);
    let etf: i64 = s.conn.query_row("SELECT id FROM investment_types WHERE sort_order = 3", [], |r| r.get(0)).unwrap();
    let change = |name: &str, type_id: Option<i64>| InvestmentUpdate { name: name.into(), investment_type_id: type_id, notes: " note ".into() };
    assert_eq!(update_investment_in(&mut s.conn, id, &change("Bonds B", Some(etf))), Err("asset_name_taken".into()));
    assert_eq!(update_investment_in(&mut s.conn, id, &change("Renamed", None)), Err("investment_type_required".into()));
    s.conn.execute("INSERT INTO accounts (name, type, currency, opening_balance, opening_date) VALUES ('Taken', 'current', 'PLN', 0, '2026-01-01')", []).unwrap();
    assert_eq!(update_investment_in(&mut s.conn, id, &change("Taken", Some(etf))), Err("account_name_taken".into()));
    update_investment_in(&mut s.conn, id, &change("Renamed", Some(etf))).unwrap();
    let row: (String, String, i64, String, String) = s
        .conn
        .query_row(
            "SELECT a.name, a.notes, a.investment_type_id, acc.name, acc.notes FROM assets a JOIN accounts acc ON acc.id = a.account_id WHERE a.id = ?1",
            params![id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .unwrap();
    assert_eq!(row, ("Renamed".into(), "note".into(), etf, "Renamed".into(), "note".into()));
}

#[test]
fn create_refuses_bad_input_with_nothing_changed() {
    let mut s = setup();
    create(&mut s, "Bonds A", "2026-01-10", 100_000);
    let before = snapshot(&s.conn);
    let base = |conn: &Connection| new_input(conn, "New", "PLN", Some(1), "2026-02-01", 100_000);
    let cases: Vec<(Box<dyn Fn(&mut InvestmentInput)>, &str)> = vec![
        (Box::new(|i| i.name = " ".into()), "name_required"),
        (Box::new(|i| i.name = "bonds a".into()), "asset_name_taken"),
        (Box::new(|i| i.name = "Main".into()), "account_name_taken"),
        (Box::new(|i| i.investment_type_id = None), "investment_type_required"),
        (Box::new(|i| i.investment_type_id = Some(999)), "investment_type_required"),
        (Box::new(|i| i.amount = Some(0)), "amount_invalid"),
        (Box::new(|i| i.date = Some("2026-02-30".into())), "invalid_date"),
        (Box::new(|i| i.date = Some("2026-12-02".into())), "date_in_future"),
        (Box::new(|i| i.account_id = Some(999)), "account_required"),
        (Box::new(|i| i.currency = "XXX".into()), "unknown_currency"),
    ];
    for (change, code) in cases {
        let mut input = base(&s.conn);
        change(&mut input);
        assert_eq!(create_investment_in(&mut s.conn, &input, TODAY), Err(code.into()), "{code}");
        assert_eq!(snapshot(&s.conn), before, "{code}");
    }
    s.conn.execute("UPDATE accounts SET archived_at = datetime('now') WHERE id = ?1", params![s.savings]).unwrap();
    let mut input = base(&s.conn);
    input.account_id = Some(s.savings);
    assert_eq!(create_investment_in(&mut s.conn, &input, TODAY), Err("account_archived".into()));
}

#[test]
fn sales_and_value_updates_respect_the_investment_dates() {
    let mut s = setup();
    let id = create(&mut s, "Bonds A", "2026-03-10", 100_000);
    let before = snapshot(&s.conn);
    assert_eq!(sell_in(&mut s.conn, id, &trade(s.savings, "2026-03-09", 10_000, false), TODAY), Err("sale_before_purchase".into()));
    assert_eq!(crate::assets::write_valuation(&mut s.conn, id, None, "2026-03-09", 1, TODAY), Err("valuation_before_purchase".into()));
    assert_eq!(buy_in(&mut s.conn, id, &trade(s.main, "2026-03-11", 0, false), TODAY), Err("amount_invalid".into()));
    assert_eq!(buy_in(&mut s.conn, id, &trade(s.main, "2026-12-05", 10, false), TODAY), Err("date_in_future".into()));
    let own = trade(account_of(&s.conn, id), "2026-03-11", 10, false);
    assert_eq!(buy_in(&mut s.conn, id, &own, TODAY), Err("same_account".into()));
    crate::assets::write_valuation(&mut s.conn, id, None, "2026-05-01", 101_000, TODAY).unwrap();
    assert_eq!(sell_in(&mut s.conn, id, &trade(s.savings, "2026-04-01", 10_000, true), TODAY), Err("valuation_after_sale".into()));
    assert_eq!(snapshot(&s.conn)[2], before[2]);
    sell_in(&mut s.conn, id, &trade(s.savings, "2026-06-01", 101_000, true), TODAY).unwrap();
    assert_eq!(crate::assets::write_valuation(&mut s.conn, id, None, "2026-06-01", 1, TODAY), Err("valuation_after_sale".into()));
    assert_eq!(crate::assets::write_valuation(&mut s.conn, id, None, "2026-07-01", 1, TODAY), Err("valuation_after_sale".into()));
}

#[test]
fn transactions_cannot_touch_a_closed_investment_or_put_one_on_an_expense() {
    let mut s = setup();
    let food = category(&s.conn, "expense", "Food");
    let interest = category(&s.conn, "income", "Interest");
    let id = create(&mut s, "Bonds A", "2026-01-10", 100_000);
    let account = account_of(&s.conn, id);
    assert_eq!(save_transaction(&mut s.conn, None, &booking("expense", s.main, "2026-02-01", 500, food, Some(id))), Err("invalid_asset_kind".into()));
    save_transaction(&mut s.conn, None, &booking("income", s.main, "2026-02-01", 500, interest, Some(id))).unwrap();
    sell_in(&mut s.conn, id, &trade(s.savings, "2026-06-01", 100_000, true), TODAY).unwrap();
    let closing: i64 = s.conn.query_row("SELECT id FROM transactions WHERE account_id = ?1", params![account], |r| r.get(0)).unwrap();
    let to_closed = TransactionInput {
        kind: "transfer".into(),
        date: "2026-07-01".into(),
        description: String::new(),
        account_id: s.main,
        to_account_id: Some(account),
        amount: 1_000,
        amount_to: None,
        lines: Vec::new(),
    };
    assert_eq!(save_transaction(&mut s.conn, None, &to_closed), Err("investment_closed".into()));
    assert_eq!(remove_transaction(&mut s.conn, closing).err(), Some("investment_closed".into()));
    let earlier = TransactionInput { date: "2026-03-01".into(), ..to_closed };
    save_transaction(&mut s.conn, None, &earlier).unwrap();
}

#[test]
fn an_imported_expense_can_become_a_transfer_to_an_investment() {
    let mut s = setup();
    let food = category(&s.conn, "expense", "Other");
    let id = create(&mut s, "Bonds A", "2026-01-10", 100_000);
    let account = account_of(&s.conn, id);
    let expense = save_transaction(&mut s.conn, None, &booking("expense", s.main, "2026-02-01", 50_000, food, None)).unwrap();
    let month_income_before = summary(&s.conn, "2026-02").unwrap();
    assert_eq!(serde_json::to_value(&month_income_before).unwrap()["operating_expenses"], 50_000);
    let transfer = TransactionInput {
        kind: "transfer".into(),
        date: "2026-02-01".into(),
        description: String::new(),
        account_id: s.main,
        to_account_id: Some(account),
        amount: 50_000,
        amount_to: None,
        lines: Vec::new(),
    };
    assert_eq!(save_transaction(&mut s.conn, Some(expense), &transfer), Ok(expense));
    let lines: i64 = s.conn.query_row("SELECT COUNT(*) FROM transaction_lines WHERE transaction_id = ?1", params![expense], |r| r.get(0)).unwrap();
    assert_eq!(lines, 0);
    let found = find(&s.conn, id, TODAY);
    assert_eq!((found.value, found.paid_in), (150_000, 150_000));
    assert_eq!(serde_json::to_value(summary(&s.conn, "2026-02").unwrap()).unwrap()["operating_expenses"], 0);
}

#[test]
fn every_pair_disagreement_is_refused_with_nothing_changed() {
    let mut s = setup();
    let id = create(&mut s, "Bonds A", "2026-01-10", 100_000);
    let account = account_of(&s.conn, id);
    let account_input = |conn: &Connection, account_type: &str, currency: &str| {
        let (name, opening, date): (String, i64, String) = conn
            .query_row("SELECT name, opening_balance, opening_date FROM accounts WHERE id = ?1", params![account], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .unwrap();
        AccountInput {
            name,
            account_type: account_type.into(),
            loan_direction: None,
            counterparty: None,
            due_date: None,
            currency: currency.into(),
            opening_balance: opening,
            opening_date: date,
            notes: String::new(),
            number: None,
        }
    };
    let before = snapshot(&s.conn);
    assert_eq!(archive_account(&s.conn, account, true), Err("investment_archive_mismatch".into()));
    let other_type = account_input(&s.conn, "savings", "PLN");
    assert_eq!(save_account(&mut s.conn, Some(account), &other_type), Err("investment_account_invalid".into()));
    let other_currency = account_input(&s.conn, "investment", "EUR");
    assert_eq!(save_account(&mut s.conn, Some(account), &other_currency), Err("investment_currency_mismatch".into()));
    assert_eq!(remove_account(&mut s.conn, account).err(), Some("investment_account_taken".into()));
    let mut taken = new_input(&s.conn, "Second", "PLN", None, "2026-02-01", 0);
    taken.pair_account_id = Some(account);
    assert_eq!(create_investment_in(&mut s.conn, &taken, TODAY), Err("investment_account_taken".into()));
    taken.pair_account_id = Some(s.main);
    assert_eq!(create_investment_in(&mut s.conn, &taken, TODAY), Err("investment_account_invalid".into()));
    taken.pair_account_id = Some(999);
    assert_eq!(create_investment_in(&mut s.conn, &taken, TODAY), Err("investment_account_missing".into()));
    s.conn.execute("INSERT INTO accounts (name, type, currency, opening_balance, opening_date) VALUES ('Euro broker', 'investment', 'EUR', 0, '2026-01-01')", []).unwrap();
    taken.pair_account_id = Some(s.conn.last_insert_rowid());
    assert_eq!(create_investment_in(&mut s.conn, &taken, TODAY), Err("investment_currency_mismatch".into()));
    s.conn.execute("DELETE FROM accounts WHERE name = 'Euro broker'", []).unwrap();
    assert_eq!(snapshot(&s.conn), before);

    let broken = |conn: &Connection, sql: &str| {
        conn.execute_batch(&format!("PRAGMA foreign_keys = OFF; {sql}; PRAGMA foreign_keys = ON;")).unwrap();
    };
    let restore = |conn: &Connection| {
        broken(
            conn,
            &format!("UPDATE assets SET archived_at = NULL, currency = 'PLN', account_id = {account} WHERE id = {id};
                      UPDATE accounts SET archived_at = NULL, type = 'investment' WHERE id = {account}"),
        )
    };
    let cases = [
        (format!("UPDATE accounts SET archived_at = '2026-05-01' WHERE id = {account}"), "investment_archive_mismatch"),
        (format!("UPDATE assets SET archived_at = '2026-05-01' WHERE id = {id}"), "investment_archive_mismatch"),
        (
            format!("UPDATE assets SET archived_at = '2026-05-01' WHERE id = {id}; UPDATE accounts SET archived_at = '2026-05-02' WHERE id = {account}"),
            "investment_archive_mismatch",
        ),
        (format!("UPDATE assets SET currency = 'EUR' WHERE id = {id}"), "investment_currency_mismatch"),
        (format!("UPDATE accounts SET type = 'savings' WHERE id = {account}"), "investment_account_invalid"),
        (format!("UPDATE assets SET account_id = 999 WHERE id = {id}"), "investment_account_missing"),
        (format!("UPDATE assets SET account_id = NULL WHERE id = {id}"), "investment_account_missing"),
    ];
    for (sql, code) in cases {
        broken(&s.conn, &sql);
        let state = snapshot(&s.conn);
        assert_eq!(buy_in(&mut s.conn, id, &trade(s.main, "2026-02-01", 1_000, false), TODAY), Err(code.into()), "{sql}");
        assert_eq!(sell_in(&mut s.conn, id, &trade(s.main, "2026-02-01", 1_000, true), TODAY), Err(code.into()), "{sql}");
        assert_eq!(update_investment_in(&mut s.conn, id, &InvestmentUpdate { name: "X".into(), investment_type_id: Some(1), notes: String::new() }), Err(code.into()));
        assert_eq!(crate::assets::write_valuation(&mut s.conn, id, None, "2026-02-01", 1, TODAY), Err(code.into()), "{sql}");
        assert_eq!(query_detail(&s.conn, id, TODAY).err(), Some(code.into()));
        assert_eq!(snapshot(&s.conn), state, "{sql}");
        assert!(net_worth(&s.conn, TODAY).is_ok());
        restore(&s.conn);
    }
}

#[test]
fn the_generic_asset_editor_keeps_the_pair() {
    let mut s = setup();
    let id = create(&mut s, "Bonds A", "2026-01-10", 100_000);
    let before = snapshot(&s.conn);
    let input = |currency: &str, kind: &str| {
        serde_json::from_value::<crate::assets::AssetInput>(serde_json::json!({
            "kind": kind, "role": "own_use", "name": "Bonds A", "purchase_date": null, "purchase_price": null, "currency": currency, "notes": ""
        }))
        .unwrap()
    };
    assert_eq!(crate::assets::save_asset(&mut s.conn, Some(id), &input("EUR", "securities"), None, None), Err("investment_currency_mismatch".into()));
    assert_eq!(crate::assets::save_asset(&mut s.conn, Some(id), &input("PLN", "other"), None, None), Err("invalid_asset_kind".into()));
    assert_eq!(snapshot(&s.conn), before);
}

#[test]
fn invested_counts_buys_minus_sales_in_base_without_income_openings_or_moves_between_investments() {
    let mut s = setup();
    s.conn.execute("INSERT INTO exchange_rates (currency, date, rate) VALUES ('EUR', '2026-01-01', 4.0)", []).unwrap();
    let interest = category(&s.conn, "income", "Interest");
    let a = create(&mut s, "Bonds A", "2026-03-01", 100_000);
    let b = create(&mut s, "Bonds B", "2026-03-05", 50_000);
    let opening = new_input(&s.conn, "Old fund", "PLN", None, "2026-03-02", 70_000);
    create_investment_in(&mut s.conn, &opening, TODAY).unwrap();
    s.conn.execute("INSERT INTO accounts (name, type, currency, opening_balance, opening_date) VALUES ('Euro', 'current', 'EUR', 100000, '2026-01-01')", []).unwrap();
    let euro = s.conn.last_insert_rowid();
    buy_in(&mut s.conn, a, &TradeInput { account_id: euro, date: "2026-03-10".into(), amount: 1_000, amount_to: Some(4_000), all: false }, TODAY).unwrap();
    save_transaction(&mut s.conn, None, &booking("income", s.main, "2026-03-15", 9_000, interest, Some(a))).unwrap();
    let to_b = trade(account_of(&s.conn, b), "2026-03-20", 30_000, false);
    sell_in(&mut s.conn, a, &to_b, TODAY).unwrap();
    assert_eq!(invested_between(&s.conn, "2026-03-01", "2026-03-31").unwrap(), 100_000 + 50_000 + 4_000);
    sell_in(&mut s.conn, b, &trade(s.main, "2026-04-02", 200_000, false), TODAY).unwrap();
    assert_eq!(invested_between(&s.conn, "2026-04-01", "2026-04-30").unwrap(), -200_000);
    assert_eq!(invested_between(&s.conn, "2026-05-01", "2026-05-31").unwrap(), 0);
}

#[test]
fn investment_types_are_listed_renamed_reordered_and_kept_while_in_use() {
    let mut s = setup();
    let names = |conn: &Connection| types::query_types(conn).unwrap().into_iter().map(|t| t.name).collect::<Vec<_>>();
    assert_eq!(names(&s.conn), vec!["Obligacje", "Akcje", "ETF", "Fundusze", "Inne"]);
    let crypto = types::save_type(&s.conn, None, "Krypto").unwrap();
    assert_eq!(types::save_type(&s.conn, None, " krypto "), Err("investment_type_name_taken".into()));
    assert_eq!(types::save_type(&s.conn, Some(crypto), " "), Err("name_required".into()));
    types::save_type(&s.conn, Some(crypto), "Kryptowaluty").unwrap();
    let mut ids: Vec<i64> = types::query_types(&s.conn).unwrap().into_iter().map(|t| t.id).collect();
    ids.reverse();
    types::reorder_types(&mut s.conn, &ids).unwrap();
    assert_eq!(names(&s.conn), vec!["Kryptowaluty", "Inne", "Fundusze", "ETF", "Akcje", "Obligacje"]);
    assert_eq!(types::reorder_types(&mut s.conn, &ids[1..]), Err("not_found".into()));
    let id = create(&mut s, "Bonds A", "2026-01-10", 100_000);
    let used: i64 = s.conn.query_row("SELECT investment_type_id FROM assets WHERE id = ?1", params![id], |r| r.get(0)).unwrap();
    assert_eq!(types::query_types(&s.conn).unwrap().iter().find(|t| t.id == used).unwrap().usage, 1);
    assert_eq!(types::remove_type(&mut s.conn, used).err(), Some("investment_type_in_use".into()));
    let mut log = UndoLog::default();
    let token = log.push("anna", types::remove_type(&mut s.conn, crypto).unwrap());
    assert!(!names(&s.conn).contains(&"Kryptowaluty".to_string()));
    log.undo(&mut s.conn, "anna", token).unwrap();
    assert_eq!(names(&s.conn)[0], "Kryptowaluty");
}

#[test]
fn the_value_series_follows_buys_and_value_updates_and_ends_at_the_closing() {
    let mut s = setup();
    let id = create(&mut s, "Bonds", "2026-02-10", 1_000_000);
    crate::assets::write_valuation(&mut s.conn, id, None, "2026-06-30", 1_025_000, TODAY).unwrap();
    buy_in(&mut s.conn, id, &trade(s.main, "2026-07-10", 500_000, false), TODAY).unwrap();
    crate::assets::write_valuation(&mut s.conn, id, None, "2026-11-30", 1_540_000, TODAY).unwrap();
    let series = |conn: &Connection| -> Vec<(String, i64)> {
        crate::assets::value_series(conn, id, TODAY).unwrap().into_iter().map(|p| (p.date, p.value)).collect()
    };
    let point = |date: &str, value: i64| (date.to_string(), value);
    assert_eq!(
        series(&s.conn),
        vec![point("2026-02-10", 1_000_000), point("2026-06-30", 1_025_000), point("2026-07-10", 1_525_000), point("2026-11-30", 1_540_000), point(TODAY, 1_540_000)]
    );
    sell_in(&mut s.conn, id, &trade(s.main, TODAY, 1_600_000, true), TODAY).unwrap();
    assert_eq!(series(&s.conn).last(), Some(&point(TODAY, 0)));
    assert_eq!(series(&s.conn).len(), 5);
}

fn value_today(conn: &Connection, id: i64) -> i64 {
    crate::assets::asset_value(conn, id, TODAY).unwrap().unwrap().0
}

fn worth_today(conn: &Connection) -> i64 {
    net_worth(conn, TODAY).unwrap().0
}

#[test]
fn a_buy_entered_after_a_same_day_valuation_adds_to_it() {
    let mut s = setup();
    let id = create(&mut s, "Bonds", "2026-11-01", 1_000_000);
    crate::assets::write_valuation(&mut s.conn, id, None, TODAY, 1_050_000, TODAY).unwrap();
    let before = worth_today(&s.conn);
    buy_in(&mut s.conn, id, &trade(s.main, TODAY, 100_000, false), TODAY).unwrap();
    assert_eq!(value_today(&s.conn, id), 1_150_000);
    assert_eq!(worth_today(&s.conn), before);
    let listed = find(&s.conn, id, TODAY);
    assert_eq!((listed.value, listed.paid_in, listed.gain), (1_150_000, 1_100_000, 50_000));
    let series = crate::assets::value_series(&s.conn, id, TODAY).unwrap();
    assert_eq!(series.last().map(|p| p.value), Some(1_150_000));
}

#[test]
fn a_buy_entered_before_a_same_day_valuation_is_part_of_it() {
    let mut s = setup();
    let id = create(&mut s, "Bonds", "2026-11-01", 1_000_000);
    buy_in(&mut s.conn, id, &trade(s.main, TODAY, 100_000, false), TODAY).unwrap();
    crate::assets::write_valuation(&mut s.conn, id, None, TODAY, 1_150_000, TODAY).unwrap();
    assert_eq!(value_today(&s.conn, id), 1_150_000);
    assert_eq!(find(&s.conn, id, TODAY).gain, 50_000);
}

#[test]
fn a_sale_entered_after_a_same_day_valuation_is_taken_off_it() {
    let mut s = setup();
    let id = create(&mut s, "Bonds", "2026-11-01", 1_000_000);
    crate::assets::write_valuation(&mut s.conn, id, None, TODAY, 1_050_000, TODAY).unwrap();
    let before = worth_today(&s.conn);
    sell_in(&mut s.conn, id, &trade(s.main, TODAY, 200_000, false), TODAY).unwrap();
    assert_eq!(value_today(&s.conn, id), 850_000);
    assert_eq!(worth_today(&s.conn), before);
}

#[test]
fn an_expense_turned_into_a_buy_after_a_same_day_valuation_counts() {
    let mut s = setup();
    let id = create(&mut s, "Bonds", "2026-11-01", 1_000_000);
    let food = category(&s.conn, "expense", "Food");
    let expense = save_transaction(&mut s.conn, None, &booking("expense", s.main, TODAY, 100_000, food, None)).unwrap();
    crate::assets::write_valuation(&mut s.conn, id, None, TODAY, 1_050_000, TODAY).unwrap();
    let before = worth_today(&s.conn);
    let transfer = TransactionInput {
        kind: "transfer".into(),
        date: TODAY.into(),
        description: String::new(),
        account_id: s.main,
        to_account_id: Some(account_of(&s.conn, id)),
        amount: 100_000,
        amount_to: None,
        lines: Vec::new(),
    };
    save_transaction(&mut s.conn, Some(expense), &transfer).unwrap();
    assert_eq!(value_today(&s.conn, id), 1_150_000);
    assert_eq!(worth_today(&s.conn), before + 100_000);
    crate::assets::write_valuation(&mut s.conn, id, Some(TODAY), TODAY, 1_150_000, TODAY).unwrap();
    assert_eq!(value_today(&s.conn, id), 1_150_000);
}

#[test]
fn the_investments_scope_filters_lines_linked_to_any_investment() {
    let mut s = setup();
    let id = create(&mut s, "Bonds", "2026-03-01", 1_000_000);
    let interest = category(&s.conn, "income", "Interest");
    let food = category(&s.conn, "expense", "Food");
    let linked = save_transaction(&mut s.conn, None, &booking("income", s.main, "2026-04-10", 30_000, interest, Some(id))).unwrap();
    save_transaction(&mut s.conn, None, &booking("income", s.main, "2026-04-11", 50_000, interest, None)).unwrap();
    save_transaction(&mut s.conn, None, &booking("expense", s.main, "2026-04-12", 9_000, food, None)).unwrap();
    let all = crate::commands::ALL_INVESTMENTS;
    let listed: Vec<i64> = crate::commands::read_transactions(&s.conn, Some("2026-04"), Some(all)).unwrap().iter().map(|r| serde_json::to_value(r).unwrap()["id"].as_i64().unwrap()).collect();
    assert_eq!(listed, vec![linked]);
    let one: Vec<i64> = crate::commands::read_transactions(&s.conn, Some("2026-04"), Some(id)).unwrap().iter().map(|r| serde_json::to_value(r).unwrap()["id"].as_i64().unwrap()).collect();
    assert_eq!(one, vec![linked]);
}

fn same_day_buy_then_valuation(s: &mut Setup) -> (i64, i64) {
    let id = create(s, "Bonds", "2026-11-01", 1_000_000);
    buy_in(&mut s.conn, id, &trade(s.main, TODAY, 100_000, false), TODAY).unwrap();
    crate::assets::write_valuation(&mut s.conn, id, None, TODAY, 1_150_000, TODAY).unwrap();
    let account = account_of(&s.conn, id);
    let buy: i64 = s.conn.query_row("SELECT id FROM transactions WHERE to_account_id = ?1 AND date = ?2", params![account, TODAY], |r| r.get(0)).unwrap();
    (id, buy)
}

#[test]
fn changing_a_same_day_buy_entered_before_the_valuation_moves_the_value_by_the_difference() {
    let mut s = setup();
    let (id, buy) = same_day_buy_then_valuation(&mut s);
    assert_eq!(value_today(&s.conn, id), 1_150_000);
    let before = worth_today(&s.conn);
    let bigger = TransactionInput {
        kind: "transfer".into(),
        date: TODAY.into(),
        description: String::new(),
        account_id: s.main,
        to_account_id: Some(account_of(&s.conn, id)),
        amount: 150_000,
        amount_to: None,
        lines: Vec::new(),
    };
    save_transaction(&mut s.conn, Some(buy), &bigger).unwrap();
    assert_eq!(value_today(&s.conn, id), 1_200_000);
    assert_eq!(worth_today(&s.conn), before);
    assert_eq!(find(&s.conn, id, TODAY).gain, 1_200_000 - 1_150_000);
}

#[test]
fn deleting_a_same_day_buy_entered_before_the_valuation_takes_its_amount_off() {
    let mut s = setup();
    let (id, buy) = same_day_buy_then_valuation(&mut s);
    let before = worth_today(&s.conn);
    let main_before = account_balance(&s.conn, s.main, TODAY).unwrap();
    remove_transaction(&mut s.conn, buy).unwrap();
    assert_eq!(value_today(&s.conn, id), 1_050_000);
    assert_eq!(account_balance(&s.conn, s.main, TODAY).unwrap(), main_before + 100_000);
    assert_eq!(worth_today(&s.conn), before);
    assert_eq!(net_worth(&s.conn, TODAY).unwrap().0, account_balance(&s.conn, s.main, TODAY).unwrap() + 1_050_000);
}
