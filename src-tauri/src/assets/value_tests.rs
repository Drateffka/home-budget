use super::*;
use crate::commands::{LineInput, TransactionInput, save_transaction};
use crate::refunds::{RefundInput, RefundPayoutInput, add_refund};

const TODAY: &str = "2026-12-12";

struct Flat {
    conn: Connection,
    flat: i64,
    pln: i64,
    eur: i64,
}

fn account(conn: &Connection, name: &str, currency: &str) -> i64 {
    conn.execute(
        "INSERT INTO accounts (name, type, currency, opening_balance, opening_date) VALUES (?1, 'current', ?2, 0, '2019-01-01')",
        params![name, currency],
    )
    .unwrap();
    conn.last_insert_rowid()
}

fn property(name: &str, price: Option<i64>) -> AssetInput {
    AssetInput {
        kind: "real_estate".into(),
        role: "rental".into(),
        name: name.into(),
        purchase_date: Some("2019-05-15".into()),
        purchase_price: price,
        currency: "PLN".into(),
        notes: String::new(),
        property_type_id: None,
        purchase_account_id: None,
        purchase_amount: None,
    }
}

fn flat_with_history() -> Flat {
    let mut conn = crate::db::open(std::path::Path::new(":memory:")).unwrap();
    let pln = account(&conn, "Main", "PLN");
    let eur = account(&conn, "Euro", "EUR");
    conn.execute_batch("INSERT INTO exchange_rates (currency, date, rate) VALUES ('EUR', '2019-01-01', 4.0), ('EUR', '2026-10-01', 4.25);").unwrap();
    let flat = write_asset(&conn, None, &property("Park flat", Some(45_500_000))).unwrap();
    conn.execute("INSERT INTO categories (kind, expense_class, name, scope) VALUES ('expense', 'capital', 'Renovation', 'property')", []).unwrap();
    let renovation = conn.last_insert_rowid();
    let outlay = |conn: &mut Connection, date: &str, amount: i64, flag: bool| {
        let line = LineInput { id: None, amount, category_id: Some(renovation), asset_id: Some(flat), increases_asset_value: flag, ..Default::default() };
        let input = TransactionInput {
            kind: "expense".into(),
            date: date.into(),
            description: "Kitchen".into(),
            account_id: pln,
            to_account_id: None,
            amount,
            amount_to: None,
            lines: vec![line],
        };
        save_transaction(conn, None, &input).unwrap()
    };
    let kitchen = outlay(&mut conn, "2021-11-10", 2_500_000, true);
    outlay(&mut conn, "2022-01-20", 300_000, false);
    let line_id = conn.query_row("SELECT id FROM transaction_lines WHERE transaction_id = ?1", params![kitchen], |r| r.get(0)).unwrap();
    let refund = RefundInput {
        transaction_id: kitchen,
        line_id,
        date: "2022-03-01".into(),
        payouts: vec![RefundPayoutInput { account_id: pln, amount: 500_000, received: None }],
    };
    add_refund(&mut conn, &refund, TODAY).unwrap();
    write_valuation(&mut conn, flat, None, "2023-06-30", 50_000_000, TODAY).unwrap();
    write_valuation(&mut conn, flat, None, "2024-06-30", 50_000_000, TODAY).unwrap();
    Flat { conn, flat, pln, eur }
}

fn points(conn: &Connection, asset_id: i64) -> Vec<(String, i64)> {
    value_series(conn, asset_id, TODAY).unwrap().into_iter().map(|p| (p.date, p.value)).collect()
}

fn pair(date: &str, value: i64) -> (String, i64) {
    (date.into(), value)
}

#[test]
fn the_value_series_steps_on_each_change_and_ends_today() {
    let f = flat_with_history();
    let series = points(&f.conn, f.flat);
    assert_eq!(
        series,
        vec![
            pair("2019-05-15", 45_500_000),
            pair("2021-11-10", 48_000_000),
            pair("2022-03-01", 47_500_000),
            pair("2023-06-30", 50_000_000),
            pair(TODAY, 50_000_000),
        ]
    );
    let history: Vec<String> = query_valuations(&f.conn, f.flat).unwrap().into_iter().map(|v| v.date).collect();
    assert!(series[..series.len() - 1].iter().all(|(date, _)| history.contains(date)));
    for (date, value) in &series {
        assert_eq!(asset_value(&f.conn, f.flat, date).unwrap().map(|v| v.0), Some(*value), "{date}");
    }
}

#[test]
fn the_series_ends_at_zero_on_the_disposal_date_and_is_empty_for_vehicles() {
    let mut f = flat_with_history();
    let sale = DisposalInput { disposal: "sold".into(), date: "2026-10-01".into(), price: Some(54_000_000), account_id: Some(f.pln), note: String::new() };
    dispose_asset(&mut f.conn, f.flat, &sale, TODAY).unwrap();
    let series = points(&f.conn, f.flat);
    assert_eq!(&series[series.len() - 2..], &[pair("2023-06-30", 50_000_000), pair("2026-10-01", 0)]);

    let empty = write_asset(&f.conn, None, &property("Plot", None)).unwrap();
    assert_eq!(points(&f.conn, empty), Vec::<(String, i64)>::new());
    let car = write_asset(&f.conn, None, &AssetInput { kind: "vehicle".into(), role: "vehicle".into(), ..property("Car", Some(9_000_000)) }).unwrap();
    assert_eq!(points(&f.conn, car), Vec::<(String, i64)>::new());
    assert_eq!(value_series(&f.conn, 999, TODAY).unwrap_err(), "not_found");
}

#[test]
fn the_property_gain_uses_the_purchase_price_and_net_outlays() {
    let mut f = flat_with_history();
    let gain = property_gain(&f.conn, f.flat).unwrap().unwrap();
    assert_eq!(
        (gain.purchase_price, gain.outlays, gain.cost_basis, gain.value, gain.gain, gain.realised),
        (45_500_000, 2_000_000, 47_500_000, 50_000_000, 2_500_000, false)
    );
    assert!((gain.gain_rate.unwrap() - 2_500_000.0 / 47_500_000.0).abs() < 1e-9);
    assert_eq!(query_property_detail(&f.conn, f.flat, "2026-12").unwrap().gain, Some(gain));

    let sale = DisposalInput { disposal: "sold".into(), date: "2026-10-01".into(), price: Some(12_000_000), account_id: Some(f.eur), note: String::new() };
    dispose_asset(&mut f.conn, f.flat, &sale, TODAY).unwrap();
    let sold = property_gain(&f.conn, f.flat).unwrap().unwrap();
    assert_eq!((sold.value, sold.gain, sold.realised), (51_000_000, 3_500_000, true));

    undo_disposal(&mut f.conn, f.flat).unwrap();
    let loss = DisposalInput { disposal: "sold".into(), date: "2026-10-01".into(), price: Some(46_000_000), account_id: Some(f.pln), note: String::new() };
    dispose_asset(&mut f.conn, f.flat, &loss, TODAY).unwrap();
    assert_eq!(property_gain(&f.conn, f.flat).unwrap().map(|g| g.gain), Some(-1_500_000));
}

#[test]
fn no_gain_without_a_purchase_price_or_after_a_hand_over() {
    let mut f = flat_with_history();
    let unpriced = write_asset(&f.conn, None, &property("Studio", None)).unwrap();
    write_valuation(&mut f.conn, unpriced, None, "2025-01-01", 30_000_000, TODAY).unwrap();
    assert_eq!(property_gain(&f.conn, unpriced).unwrap(), None);
    assert_eq!(query_property_detail(&f.conn, unpriced, "2026-12").unwrap().gain, None);

    let hand_over = DisposalInput { disposal: "handed_over".into(), date: "2026-10-01".into(), price: None, account_id: None, note: String::new() };
    dispose_asset(&mut f.conn, f.flat, &hand_over, TODAY).unwrap();
    assert_eq!(property_gain(&f.conn, f.flat).unwrap(), None);
}
