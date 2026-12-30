use super::household::*;
use super::ubs::{card_file, card_line};
use super::*;
use crate::bank_import::categories::{self, BankCategoryChoice};
use crate::bank_import::save::Choice;
use crate::bank_import::session::{FillSource, ImportView};
use crate::import_rules::{RuleInput, save_and};
use serde_json::{Value, json};
use std::time::Instant;

const SHOP: &str = "Sklep Zielony";
const REVOLUT_HEADER: &str = "Type,Product,Started Date,Completed Date,Description,Amount,Fee,Currency,State,Balance\n";

fn shop(day: &str, amount: &str, name: &str) -> String {
    line(day, amount, "PLN", PEKAO_FIRST, name, "Zakup")
}

fn fills(view: &ImportView) -> Vec<Option<(FillSource, Choice)>> {
    view.review.as_ref().unwrap().rows.iter().map(|row| row.filled.as_ref().map(|filled| (filled.source, filled.choice.clone()))).collect()
}

fn learned(category_id: i64) -> Option<(FillSource, Choice)> {
    Some((FillSource::History, Choice::Category { category_id, asset_id: None }))
}

fn transfer(row_id: usize, other: i64, other_amount: Option<i64>) -> Value {
    json!({ "row_id": row_id, "description": "Move", "decision": "transfer", "other_account_id": other, "other_amount": other_amount })
}

fn new_category(home: &Household, name: &str, scope: &str) -> i64 {
    home.with(|conn| crate::commands::insert_category(conn, "expense", name, None, scope)).unwrap()
}

fn later(home: &Household, rows: &[String]) -> Vec<Option<(FillSource, Choice)>> {
    fills(&home.view(home.pekao(rows)).unwrap())
}

fn linked(home: &Household, view: ImportView, account: i64) -> ImportView {
    let unsaved: Vec<Value> =
        view.numbers.iter().filter(|number| !number.saved).map(|number| json!({ "number_id": number.id, "account_id": account })).collect();
    if unsaved.is_empty() { view } else { home.save(view.token, json!({ "numbers": unsaved, "groups": [] })).unwrap() }
}

fn bank_file(bank: Bank, cents: i64, name: &str) -> String {
    let amount = format!("-{},{:02}", cents / 100, cents % 100);
    let dotted = amount.replace(',', ".");
    match bank {
        Bank::Erste => erste(&format!("15-02-2030,14-02-2030,Zakup {cents},{name},13 1090 0000 0000 0000 0000 0002,\"{amount}\",\"939,50\",1,\n")),
        Bank::Alior => alior(ALIOR_FIRST, &format!("14-02-2030;15-02-2030;Jan Testowy;{name};Zakup;{amount};PLN;{amount};PLN;{ALIOR_FIRST};{PEKAO_OTHER}\n")),
        Bank::Pekao => pekao(&shop("12", &amount, name)),
        Bank::Revolut => format!("{REVOLUT_HEADER}Card Payment,Current,2030-02-03 10:00:00,2030-02-04 09:00:00,{name},{dotted},0.00,PLN,COMPLETED,89.50\n"),
        Bank::Ubs => card_file(&[card_line("10.02.2030", name, "", &dotted[1..], "", "10.02.2030")]),
    }
}

#[test]
fn a_shop_decided_once_is_filled_in_by_the_next_import_for_every_bank() {
    for bank in Bank::ALL {
        let home = Household::new(&format!("history-{bank:?}"));
        home.run("INSERT INTO exchange_rates (currency, date, rate) VALUES ('CHF', '2030-01-01', 4.5)");
        let account = match bank {
            Bank::Ubs => home.account("Card", "CHF", "2030-01-01", ""),
            Bank::Pekao => home.main,
            _ => home.account("Other", "PLN", "2030-01-01", ""),
        };
        let shops = new_category(&home, "Shops", "general");
        let first = linked(&home, home.start(bank, &[bank_file(bank, 1200, SHOP)]), account);
        let rows = &first.review.as_ref().unwrap().rows;
        assert_eq!((rows.len(), fills(&first)), (1, vec![None]), "{bank:?}");
        home.decide(first.token, &[category(rows[0].id, shops)]).unwrap();
        let next = linked(&home, home.start(bank, &[bank_file(bank, 1350, SHOP)]), account);
        assert_eq!(fills(&next), [learned(shops)], "{bank:?}");
        let other = linked(&home, home.start(bank, &[bank_file(bank, 1400, "Kiosk Niebieski")]), account);
        assert_eq!(fills(&other), [None], "{bank:?}");
    }
}

#[test]
fn only_the_same_direction_and_agreeing_latest_decisions_are_used() {
    let home = Household::new("history-agree");
    let shops = new_category(&home, "Shops", "general");
    home.import(&[shop("10", "-12,00", SHOP)], &[category(0, home.food)]);
    assert_eq!(later(&home, &[shop("20", "-13,00", SHOP), shop("20", "14,00", SHOP)]), [learned(home.food), None]);
    home.import(&[shop("11", "-15,00", SHOP)], &[category(0, shops)]);
    assert_eq!(later(&home, &[shop("20", "-13,00", SHOP)]), [None]);
    for day in ["12", "13", "14"] {
        home.import(&[shop(day, &format!("-{day},50"), SHOP)], &[category(0, shops)]);
    }
    assert_eq!(later(&home, &[shop("20", "-13,00", SHOP)]), [learned(shops)]);
}

#[test]
fn a_later_correction_of_the_saved_category_is_learned() {
    let home = Household::new("history-correction");
    let shops = new_category(&home, "Shops", "general");
    home.import(&[shop("10", "-12,00", SHOP)], &[category(0, home.food)]);
    home.run(&format!("UPDATE transaction_lines SET category_id = {shops}"));
    assert_eq!(later(&home, &[shop("20", "-13,00", SHOP)]), [learned(shops)]);
}

#[test]
fn a_rule_wins_over_history_and_an_unusable_best_rule_blocks_it() {
    let home = Household::new("history-rule");
    let bars = new_category(&home, "Bars", "general");
    home.import(&[shop("10", "-12,00", SHOP)], &[category(0, home.food)]);
    let rule = RuleInput { pattern: SHOP.into(), account_id: None, category_id: bars, asset_id: None };
    home.with(|conn| save_and(conn, None, &[rule], |_| Ok(()))).unwrap();
    let view = home.view(home.pekao(&[shop("20", "-13,00", SHOP)])).unwrap();
    assert_eq!((view.review.as_ref().unwrap().rows[0].rule.as_ref().map(|rule| rule.category_id), fills(&view)), (Some(bars), vec![None]));
    home.run(&format!("UPDATE categories SET archived_at = '2030-02-01' WHERE id = {bars}"));
    let view = home.view(home.pekao(&[shop("20", "-13,00", SHOP)])).unwrap();
    assert!(view.review.as_ref().unwrap().rows[0].rule.is_none());
    assert_eq!(fills(&view), [None]);
}

#[test]
fn history_wins_over_the_bank_category() {
    let home = Household::new("history-bank");
    home.run("INSERT INTO exchange_rates (currency, date, rate) VALUES ('CHF', '2030-01-01', 4.5)");
    let card = home.account("Card", "CHF", "2030-01-01", "");
    let shops = new_category(&home, "Shops", "general");
    home.with(|conn| categories::choose(conn, Bank::Ubs, "Duty free", BankCategoryChoice::Category { category_id: home.food })).unwrap();
    let file = |day: &str, name: &str| card_file(&[card_line(&format!("{day}.02.2030"), name, "Duty free", &format!("1{day}.00"), "", &format!("{day}.02.2030"))]);
    let first = linked(&home, home.start(Bank::Ubs, &[file("10", SHOP)]), card);
    let bank_filled = Some((FillSource::Bank, Choice::Category { category_id: home.food, asset_id: None }));
    assert_eq!(fills(&first), [bank_filled.clone()]);
    home.decide(first.token, &[category(first.review.as_ref().unwrap().rows[0].id, shops)]).unwrap();
    let next = linked(&home, home.start(Bank::Ubs, &[file("12", SHOP), file("13", "Kiosk Niebieski")]), card);
    assert_eq!(fills(&next), [learned(shops), bank_filled]);
}

#[test]
fn transfers_to_one_account_are_learned_but_not_across_currencies() {
    let home = Household::new("history-transfer");
    home.import(&[shop("10", "-12,00", SHOP)], &[transfer(0, home.cash, None)]);
    let to_cash = Some((FillSource::History, Choice::Transfer { other_account_id: home.cash, other_amount: None }));
    assert_eq!(later(&home, &[shop("20", "-13,00", SHOP)]), [to_cash]);
    home.import(&[shop("10", "-12,00", "Kantor Testowy")], &[transfer(0, home.euro, Some(300))]);
    assert_eq!(later(&home, &[shop("20", "-13,00", "Kantor Testowy")]), [None]);
}

#[test]
fn skipped_deleted_refund_and_split_transactions_are_not_used() {
    let home = Household::new("history-not-used");
    home.import(&[shop("10", "-12,00", "Sklep Pierwszy")], &[skip(0)]);
    home.import(&[shop("10", "-12,00", "Sklep Drugi")], &[category(0, home.food)]);
    home.delete_transaction(home.number("SELECT MAX(id) FROM transactions"));
    let (bought, lines) = home.purchase(home.main, "2030-02-01", &[500]);
    home.import(&[shop("11", "3,00", "Sklep Trzeci")], &[refund(0, (bought, lines[0]))]);
    home.import(&[shop("10", "-12,00", "Sklep Czwarty")], &[category(0, home.food)]);
    let split = home.number("SELECT MAX(id) FROM transactions");
    home.run(&format!("UPDATE transaction_lines SET amount = 700 WHERE transaction_id = {split}"));
    home.run(&format!("INSERT INTO transaction_lines (transaction_id, amount, category_id) VALUES ({split}, 500, {})", home.power));
    let rows = [shop("20", "-13,00", "Sklep Pierwszy"), shop("20", "-14,00", "Sklep Drugi"), shop("20", "4,00", "Sklep Trzeci"), shop("20", "-15,00", "Sklep Czwarty")];
    assert_eq!(later(&home, &rows), [None, None, None, None]);
}

#[test]
fn an_archived_or_vehicle_category_is_not_used() {
    let home = Household::new("history-unusable");
    let old = new_category(&home, "Old shops", "general");
    let car = new_category(&home, "Car wash", "vehicle");
    home.import(&[shop("10", "-12,00", SHOP)], &[category(0, old)]);
    home.import(&[shop("10", "-12,00", "Myjnia Testowa")], &[category(0, home.food)]);
    home.run(&format!("UPDATE categories SET archived_at = '2030-02-01' WHERE id = {old}"));
    home.run(&format!("UPDATE transaction_lines SET category_id = {car} WHERE category_id = {}", home.food));
    assert_eq!(later(&home, &[shop("20", "-13,00", SHOP), shop("20", "-14,00", "Myjnia Testowa")]), [None, None]);
}

#[test]
fn decisions_from_the_current_review_are_not_used() {
    let home = Household::new("history-current");
    let token = home.pekao(&[shop("10", "-12,00", SHOP), shop("11", "-13,00", SHOP)]);
    assert_eq!(fills(&home.view(token).unwrap()), [None, None]);
    home.decide(token, &[category(0, home.food), category(1, home.food)]).unwrap();
    assert_eq!(later(&home, &[shop("12", "-14,00", SHOP)]), [learned(home.food)]);
}

#[test]
#[ignore = "timing: run alone with cargo test -- --ignored"]
fn a_large_import_with_years_of_history_reaches_the_review_quickly() {
    let home = Household::new("history-timing");
    let main = home.main;
    home.run(&format!(
        "INSERT INTO import_batches (id, bank, files) VALUES (900, 'pekao', '[]');
         WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 5000)
         INSERT INTO transactions (id, kind, date, description, account_id, amount, rate_to_base)
         SELECT 100000 + i, 'expense', date('2025-01-01', '+' || (i % 1800) || ' days'), 'Old', {main}, i, 1 FROM n;
         INSERT INTO transaction_lines (transaction_id, amount, category_id) SELECT id, amount, {} FROM transactions WHERE id > 100000;
         INSERT INTO import_rows (batch_id, bank, account_id, account_number, row_key, booking_date, transaction_date, amount, currency, counterparty, title, raw, status, transaction_id)
         SELECT 900, 'pekao', {main}, '{PEKAO_FIRST}', 'old' || id, date, date, -amount, 'PLN', 'Sklep ' || CASE id % 6 WHEN 0 THEN 'Alfa' WHEN 1 THEN 'Beta' WHEN 2 THEN 'Gamma' WHEN 3 THEN 'Delta' WHEN 4 THEN 'Omega' ELSE 'Numer ' || id END || ' Miasto', 'Zakup karta', '[]', 'created', id
         FROM transactions WHERE id > 100000;",
        home.food
    ));
    let names = ["Alfa", "Beta", "Gamma", "Delta", "Omega"];
    let rows: Vec<String> = (0..2000).map(|i| shop(&format!("{:02}", 1 + i % 28), &format!("-{},{:02}", 1 + i / 100, i % 100), &format!("Sklep {} Miasto", names[i % 5]))).collect();
    let started = Instant::now();
    let view = home.start(Bank::Pekao, &[pekao(&rows.concat())]);
    let elapsed = started.elapsed();
    assert_eq!(view.review.as_ref().unwrap().rows.len(), 2000);
    assert_eq!(fills(&view).iter().filter(|filled| **filled == learned(home.food)).count(), 2000);
    assert!(elapsed.as_secs_f64() < 3.0, "{elapsed:?}");
}
