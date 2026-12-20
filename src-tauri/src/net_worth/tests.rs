use super::*;
use crate::commands::net_worth;

const TODAY: &str = "2026-12-31";

struct World {
    conn: Connection,
    main: i64,
}

fn account(conn: &Connection, name: &str, kind: &str, currency: &str, opening: i64) -> i64 {
    conn.execute(
        "INSERT INTO accounts (name, type, currency, opening_balance, opening_date) VALUES (?1, ?2, ?3, ?4, '2026-01-01')",
        params![name, kind, currency, opening],
    )
    .unwrap();
    conn.last_insert_rowid()
}

fn loan(conn: &mut Connection, direction: &str, counterparty: &str, amount: i64, date: &str, account_id: i64) -> i64 {
    let input: crate::loans::LoanInput = serde_json::from_value(serde_json::json!({
        "direction": direction, "counterparty": counterparty, "amount": amount, "date": date, "account_id": account_id
    }))
    .unwrap();
    crate::loans::create_loan_in(conn, &input, TODAY).unwrap()
}

fn world() -> World {
    let mut conn = db::open(std::path::Path::new(":memory:")).unwrap();
    db::seed_categories(&conn, "pl").unwrap();
    let main = account(&conn, "Main", "current", "PLN", 5_000_000);
    account(&conn, "Card", "credit_card", "PLN", -50_000);
    account(&conn, "Euro", "savings", "EUR", 10_000);
    conn.execute_batch("INSERT INTO exchange_rates (currency, date, rate) VALUES ('EUR', '2026-01-01', 4.0), ('EUR', '2026-06-01', 4.5);").unwrap();
    conn.execute(
        "INSERT INTO assets (kind, role, name, currency, purchase_date, purchase_price, property_type_id) VALUES ('real_estate', 'rental', 'Flat', 'PLN', '2026-02-01', 30000000, 1)",
        [],
    )
    .unwrap();
    let flat = conn.last_insert_rowid();
    crate::assets::write_valuation(&mut conn, flat, None, "2026-07-01", 32_000_000, TODAY).unwrap();
    conn.execute("INSERT INTO assets (kind, role, name, currency) VALUES ('vehicle', 'vehicle', 'Car', 'PLN')", []).unwrap();
    let car = conn.last_insert_rowid();
    crate::assets::write_valuation(&mut conn, car, None, "2026-05-01", 4_000_000, TODAY).unwrap();
    let type_id: i64 = conn.query_row("SELECT id FROM investment_types ORDER BY sort_order LIMIT 1", [], |r| r.get(0)).unwrap();
    let input = crate::investments::InvestmentInput {
        name: "Bonds".into(),
        investment_type_id: Some(type_id),
        currency: "PLN".into(),
        notes: String::new(),
        account_id: Some(main),
        pair_account_id: None,
        date: Some("2026-03-01".into()),
        amount: Some(500_000),
        amount_to: None,
    };
    let bonds = crate::investments::create_investment_in(&mut conn, &input, TODAY).unwrap();
    crate::assets::write_valuation(&mut conn, bonds, None, "2026-08-01", 520_000, TODAY).unwrap();
    let lent = loan(&mut conn, "lent", "Friend A", 100_000, "2026-02-15", main);
    loan(&mut conn, "borrowed", "Friend B", 200_000, "2026-04-01", main);
    crate::loans::forgive(&mut conn, lent, 100_000, "2026-09-01", TODAY).unwrap();
    World { conn, main }
}

fn kinds(parts: &NetWorthParts) -> Vec<String> {
    parts.parts.iter().map(|p| match &p.account_type {
        Some(account_type) => format!("{}:{account_type}", p.kind),
        None => p.kind.clone(),
    }).collect()
}

fn find<'a>(parts: &'a NetWorthParts, kind: &str) -> &'a NetWorthPart {
    parts.parts.iter().find(|p| p.kind == kind || p.account_type.as_deref() == Some(kind)).unwrap()
}

#[test]
fn the_parts_add_up_to_net_worth_on_every_date() {
    let w = world();
    for date in ["2025-12-31", "2026-01-31", "2026-02-20", "2026-03-31", "2026-06-30", "2026-08-31", "2026-09-30", TODAY] {
        let parts = query_parts(&w.conn, date).unwrap();
        let (worth, missing) = net_worth(&w.conn, date).unwrap();
        assert_eq!((parts.total, parts.missing_rate), (worth, missing), "{date}");
        assert_eq!(parts.parts.iter().map(|p| p.amount).sum::<i64>(), worth, "{date}");
    }
}

#[test]
fn the_parts_are_accounts_by_type_loans_properties_investments_and_other_assets() {
    let w = world();
    let march = query_parts(&w.conn, "2026-03-31").unwrap();
    assert_eq!(
        kinds(&march),
        ["accounts:current", "accounts:credit_card", "accounts:savings", "lent", "properties", "investments"]
    );
    assert_eq!(find(&march, "lent").amount, 100_000);
    assert_eq!(find(&march, "savings").amount, 40_000);

    let september = query_parts(&w.conn, "2026-09-30").unwrap();
    assert_eq!(
        kinds(&september),
        ["accounts:current", "accounts:credit_card", "accounts:savings", "properties", "investments", "other_assets", "borrowed"]
    );
    let main = crate::commands::account_balance(&w.conn, w.main, "2026-09-30").unwrap();
    assert_eq!(find(&september, "current").amount, main);
    assert_eq!(find(&september, "savings").amount, 45_000);
    let card = find(&september, "credit_card");
    assert_eq!((card.amount, card.share), (-50_000, None));
    let borrowed = find(&september, "borrowed");
    assert_eq!((borrowed.amount, borrowed.share), (-200_000, None));
    let flat = find(&september, "properties");
    assert_eq!((flat.amount, flat.gain), (32_000_000, Some(2_000_000)));
    let bonds = find(&september, "investments");
    assert_eq!((bonds.amount, bonds.gain), (520_000, Some(20_000)));
    assert_eq!(bonds.types, vec![TypePart { name: "Obligacje".into(), amount: 520_000 }]);
    assert_eq!(find(&september, "other_assets").amount, 4_000_000);
    let positive: i64 = september.parts.iter().filter(|p| p.share.is_some()).map(|p| p.amount).sum();
    assert_eq!(positive, main + 45_000 + 32_000_000 + 520_000 + 4_000_000);
    let shares: f64 = september.parts.iter().filter_map(|p| p.share).sum();
    assert!((shares - 1.0).abs() < 1e-9);
    assert!((flat.share.unwrap() - 32_000_000.0 / positive as f64).abs() < 1e-9);
}

#[test]
fn a_missing_rate_is_reported_like_net_worth() {
    let w = world();
    w.conn.execute("DELETE FROM exchange_rates WHERE currency = 'EUR'", []).unwrap();
    let parts = query_parts(&w.conn, "2026-09-30").unwrap();
    assert!(parts.missing_rate);
    assert_eq!((parts.total, parts.missing_rate), net_worth(&w.conn, "2026-09-30").unwrap());
    assert!(!kinds(&parts).contains(&"accounts:savings".to_string()));
}

#[test]
fn funds_are_the_accounts_and_loans_without_investments() {
    let w = world();
    account(&w.conn, "Broker", "investment", "PLN", 300_000);
    w.conn
        .execute("INSERT INTO accounts (name, type, currency, opening_balance, opening_date) VALUES ('Wallet', 'cash', 'PLN', 20000, '2026-07-01')", [])
        .unwrap();
    let main = |date: &str| crate::commands::account_balance(&w.conn, w.main, date).unwrap();

    let march = main("2026-03-31") - 50_000 + 40_000 + 100_000;
    assert_eq!(funds(&w.conn, "2026-03-31").unwrap(), (march, false));
    assert_eq!(query_parts(&w.conn, "2026-03-31").unwrap().funds, march);

    let september = main("2026-09-30") - 50_000 + 45_000 + 20_000 - 200_000;
    assert_eq!(funds(&w.conn, "2026-09-30").unwrap(), (september, false));
    assert_eq!(query_parts(&w.conn, "2026-09-30").unwrap().funds, september);
    assert!(query_parts(&w.conn, "2026-09-30").unwrap().parts.iter().any(|p| p.account_type.as_deref() == Some("investment")));
}

#[test]
fn funds_report_a_missing_rate_and_count_nothing_before_any_account_opens() {
    let w = world();
    assert_eq!(funds(&w.conn, "2025-12-31").unwrap(), (0, false));
    w.conn.execute("DELETE FROM exchange_rates WHERE currency = 'EUR'", []).unwrap();
    let (amount, missing) = funds(&w.conn, "2026-09-30").unwrap();
    assert!(missing);
    assert_eq!(amount, query_parts(&w.conn, "2026-09-30").unwrap().funds);
}
