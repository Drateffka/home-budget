use super::household::*;
use super::*;
use crate::bank_import::change_row_account;
use crate::bank_import::save::SavedImport;
use crate::commands::Res;
use crate::nbp::RateRequest;
use crate::profiles;
use serde_json::{Value, json};
use std::cell::RefCell;

const MISSING_EUR: &str = "import_row|0|import_missing_rate|EUR";
const RATES: &str = "SELECT concat_ws(' ', currency, date, rate, source) FROM exchange_rates ORDER BY currency, date";
const DOLLAR_NUMBER: &str = "42249000000000000000000003";

fn without_rates(name: &str) -> Household {
    let home = Household::new(name);
    home.run("DELETE FROM exchange_rates; UPDATE settings SET value = '1' WHERE key = 'nbp_enabled'");
    home.run("INSERT INTO settings (key, value) VALUES ('nbp_last_fetch', '2030-01-15')");
    home
}

fn euro_line(date: &str) -> String {
    line(date, "-10,00", "EUR", PEKAO_EURO, "", "A")
}

fn answer(request: &RateRequest, tables: &[(&str, f64)]) -> Option<String> {
    let rates: Vec<Value> = tables.iter().map(|(date, mid)| json!({ "effectiveDate": date, "mid": mid })).collect();
    Some(json!({ "table": "A", "code": request.currency, "rates": rates }).to_string())
}

fn friday(request: &RateRequest) -> Option<String> {
    answer(request, &[("2030-02-08", 4.25)])
}

fn save_during(home: &Household, token: u64, during: impl Fn()) -> Res<SavedImport> {
    home.decide_with(token, &[category(0, home.food)], |request| {
        during();
        friday(request)
    })
}

#[test]
fn nothing_is_asked_unless_the_setting_the_base_currency_and_the_currency_allow_it() {
    for (name, sql) in [
        ("nbp-off", "UPDATE settings SET value = '0' WHERE key = 'nbp_enabled'"),
        ("nbp-unset", "DELETE FROM settings WHERE key = 'nbp_enabled'"),
        ("nbp-base", "UPDATE currencies SET is_base = (code = 'USD')"),
    ] {
        let home = without_rates(name);
        home.run(sql);
        let token = home.pekao(&[euro_line("11")]);
        let before = home.everything();
        assert_eq!(home.decide(token, &[category(0, home.food)]).unwrap_err(), MISSING_EUR, "{name}");
        assert!(home.everything() == before, "{name}");
        home.run("INSERT INTO exchange_rates (currency, date, rate) VALUES ('EUR', '2030-02-01', 4.0)");
        assert!(home.decide(token, &[category(0, home.food)]).is_ok(), "{name}");
    }

    let home = without_rates("nbp-custom");
    home.run("INSERT INTO currencies (code, name, is_base) VALUES ('QQQ', 'Custom', 0)");
    home.account("Custom", "QQQ", "2030-01-01", DOLLAR_NUMBER);
    let token = home.pekao(&[euro_line("11"), line("11", "-1,00", "QQQ", DOLLAR_NUMBER, "", "B")]);
    let before = home.everything();
    let decisions = [category(0, home.food), category(1, home.food)];
    assert_eq!(home.decide(token, &decisions).unwrap_err(), "import_row|1|import_missing_rate|QQQ");
    assert!(home.everything() == before);
    assert!(home.view(token).is_ok());
}

#[test]
fn an_older_or_a_later_saved_rate_is_used_without_a_request() {
    for (name, date, expected) in [("nbp-older", "2020-01-01", "4.1"), ("nbp-later", "2031-01-01", "4.1")] {
        let home = without_rates(name);
        home.run(&format!("INSERT INTO exchange_rates (currency, date, rate) VALUES ('EUR', '{date}', 4.1)"));
        home.import(&[euro_line("11")], &[category(0, home.food)]);
        assert_eq!(home.texts("SELECT CAST(rate_to_base AS TEXT) FROM transactions"), [expected]);
        assert_eq!(home.texts(RATES), [format!("EUR {date} 4.1 manual")]);
    }
}

#[test]
fn rates_are_asked_once_per_currency_and_saved_with_the_import() {
    let home = without_rates("nbp-ranges");
    home.account("Dollar", "USD", "2030-01-01", DOLLAR_NUMBER);
    let dollar_line = |date: &str| line(date, "-1,00", "USD", DOLLAR_NUMBER, "", "B");
    let mut rows: Vec<String> = ["10", "11", "11", "13"].map(euro_line).into();
    rows.extend([dollar_line("12"), main_line("20", "5,00", "C"), euro_line("27")]);
    let token = home.pekao(&rows);
    let calls = RefCell::new(Vec::new());
    let fetch = |request: &RateRequest| {
        calls.borrow_mut().push(format!("{} {} {}", request.currency, request.from, request.to));
        let tables = [("2030-02-08", 4.1), ("2030-02-11", 4.2), ("2030-02-12", 4.3)];
        answer(request, if request.currency == "EUR" { &tables } else { &tables[..1] })
    };
    let mut decisions: Vec<Value> = (0..5).map(|id| category(id, home.food)).collect();
    decisions.extend([transfer(5, home.euro, Some(120)), skip(6)]);
    assert!(home.decide_with(token, &decisions, fetch).is_ok());
    assert_eq!(calls.take(), ["EUR 2030-01-27 2030-02-20", "USD 2030-01-29 2030-02-12"]);
    assert_eq!(home.texts(RATES), ["EUR 2030-02-08 4.1 nbp", "EUR 2030-02-11 4.2 nbp", "EUR 2030-02-12 4.3 nbp", "USD 2030-02-08 4.1 nbp"]);
    assert_eq!(home.texts("SELECT CAST(rate_to_base AS TEXT) FROM transactions ORDER BY id"), ["4.1", "4.2", "4.2", "4.3", "4.1", "4.3"]);
    assert_eq!(home.texts("SELECT value FROM settings WHERE key = 'nbp_last_fetch'"), ["2030-01-15"]);
}

#[test]
fn transfers_need_only_the_rate_of_the_account_the_money_leaves() {
    let home = without_rates("nbp-transfers");
    home.import(&[main_line("11", "-5,00", "A")], &[transfer(0, home.euro, Some(120))]);
    home.import(&[euro_line("12")], &[skip(0)]);
    assert!(home.texts(RATES).is_empty());
}

#[test]
fn a_failed_answer_or_a_failed_save_leaves_no_rates_and_the_review_open() {
    let home = without_rates("nbp-failed");
    home.account("Dollar", "USD", "2030-01-01", DOLLAR_NUMBER);
    let token = home.pekao(&[euro_line("11"), line("12", "-1,00", "USD", DOLLAR_NUMBER, "", "B")]);
    let decisions = [category(0, home.food), category(1, home.food)];
    let before = home.everything();
    let calls = RefCell::new(Vec::new());
    let euro_only = |request: &RateRequest| {
        calls.borrow_mut().push(request.currency.clone());
        (request.currency == "EUR").then(|| friday(request)).flatten()
    };
    assert_eq!(home.decide_with(token, &decisions, euro_only).unwrap_err(), "import_row|1|import_missing_rate|USD");
    assert_eq!(calls.take(), ["EUR", "USD"]);
    assert!(home.everything() == before);
    assert_eq!(home.decide_with(token, &decisions, |_| None).unwrap_err(), MISSING_EUR);
    assert_eq!(home.decide_with(token, &decisions, |_| Some("[]".into())).unwrap_err(), MISSING_EUR);
    assert!(home.everything() == before);

    home.run("CREATE TRIGGER broken BEFORE INSERT ON import_rows WHEN NEW.currency = 'USD' BEGIN SELECT RAISE(ABORT, 'broken'); END");
    let before = home.everything();
    assert!(home.decide_with(token, &decisions, friday).unwrap_err().contains("broken"));
    assert!(home.everything() == before);
    home.run("DROP TRIGGER broken");
    assert!(home.decide_with(token, &decisions, friday).is_ok());
    assert_eq!(home.texts(RATES), ["EUR 2030-02-08 4.25 nbp", "USD 2030-02-08 4.25 nbp"]);
}

#[test]
fn a_rate_added_during_the_request_is_used_and_the_fetched_ones_are_not_saved() {
    let home = without_rates("nbp-added");
    let token = home.pekao(&[euro_line("11")]);
    let saved = save_during(&home, token, || home.run("INSERT INTO exchange_rates (currency, date, rate) VALUES ('EUR', '2031-05-05', 3.9)"));
    assert!(saved.is_ok());
    assert_eq!(home.texts(RATES), ["EUR 2031-05-05 3.9 manual"]);
    assert_eq!(home.texts("SELECT CAST(rate_to_base AS TEXT) FROM transactions"), ["3.9"]);
}

#[test]
fn turning_the_setting_off_or_changing_the_base_currency_during_the_request_stops_the_save() {
    for (name, sql) in [
        ("nbp-turned-off", "UPDATE settings SET value = '0' WHERE key = 'nbp_enabled'"),
        ("nbp-base-changed", "UPDATE currencies SET is_base = (code = 'USD')"),
    ] {
        let home = without_rates(name);
        let token = home.pekao(&[euro_line("11")]);
        assert_eq!(save_during(&home, token, || home.run(sql)).unwrap_err(), MISSING_EUR, "{name}");
        assert_eq!(home.number("SELECT (SELECT COUNT(*) FROM exchange_rates) + (SELECT COUNT(*) FROM transactions)"), 0);
        assert!(home.view(token).is_ok());
    }
}

#[test]
fn a_second_save_during_the_request_saves_once() {
    let home = without_rates("nbp-double");
    let token = home.pekao(&[euro_line("11")]);
    let second = RefCell::new(None);
    let first = save_during(&home, token, || *second.borrow_mut() = Some(home.decide_with(token, &[category(0, home.food)], friday)));
    assert_eq!(first.unwrap_err(), "import_expired");
    assert_eq!(second.take().unwrap().unwrap().batch_id, Some(1));
    assert_eq!(home.number("SELECT (SELECT COUNT(*) FROM transactions) * 10 + (SELECT COUNT(*) FROM import_rows)"), 11);
}

#[test]
fn cancelling_starting_again_or_changing_the_profile_during_the_request_saves_nothing() {
    let home = without_rates("nbp-cancelled");
    let anna = home.profile();
    let jan = profiles::create(&home.db.base, "Jan", "odi-blue", "pl", None).unwrap().id;
    let row = || home.pekao(&[euro_line("11")]);
    let open = |id: &str| drop(profiles::open_active(&home.db, &home.root, id).unwrap());
    let empty = || assert_eq!(home.number("SELECT (SELECT COUNT(*) FROM transactions) + (SELECT COUNT(*) FROM exchange_rates) + (SELECT COUNT(*) FROM import_batches)"), 0);

    let token = row();
    assert_eq!(save_during(&home, token, || home.db.import.lock().unwrap().cancel(token)).unwrap_err(), "import_expired");
    empty();
    let token = row();
    assert_eq!(save_during(&home, token, || assert_ne!(row(), token)).unwrap_err(), "import_expired");
    empty();
    let token = row();
    assert_eq!(save_during(&home, token, || open(&jan)).unwrap_err(), "import_expired");
    empty();
    open(&anna);
    empty();
    let token = row();
    assert_eq!(save_during(&home, token, || open(&anna)).unwrap_err(), "import_expired");
    empty();
    let token = row();
    assert_eq!(save_during(&home, token, || profiles::close_active(&home.db).unwrap()).unwrap_err(), "no_profile");
    open(&anna);
    empty();
}

#[test]
fn an_account_changed_during_the_request_stops_the_save() {
    let home = without_rates("nbp-account");
    let first = home.account("First", "EUR", "2030-01-01", ALIOR_FIRST);
    let second = home.account("Second", "EUR", "2030-01-01", ALIOR_SECOND);
    let card = alior_row("11-02-2030", "-1,00", "", "").replace(";PLN;", ";EUR;");
    let token = home.start(Bank::Alior, &[alior(&format!("{ALIOR_FIRST}, {ALIOR_SECOND}"), &card)]).token;
    home.save(token, json!({ "numbers": [], "groups": [{ "group_id": 0, "account_id": first }] })).unwrap();
    let saved = save_during(&home, token, || drop(change_row_account(&home.db, token, 0, second, TODAY).unwrap()));
    assert_eq!(saved.unwrap_err(), "import_row_changed");
    assert_eq!(home.number("SELECT (SELECT COUNT(*) FROM transactions) + (SELECT COUNT(*) FROM exchange_rates)"), 0);
    home.decide_with(token, &[category(0, home.food)], friday).unwrap();
    assert_eq!(home.number("SELECT account_id FROM transactions"), second);
}

#[test]
fn without_nbp_an_earlier_transaction_rate_is_used_and_nbp_is_still_asked_first() {
    let earlier = |name: &str| {
        let home = without_rates(name);
        home.run(&format!("INSERT INTO transactions (kind, date, description, account_id, amount, rate_to_base) VALUES ('income', '2030-02-01', 'x', {}, 100, 4.15)", home.euro));
        home
    };
    let rates_of_import = "SELECT CAST(rate_to_base AS TEXT) FROM transactions WHERE description <> 'x'";

    let home = earlier("nbp-off-fallback");
    home.run("UPDATE settings SET value = '0' WHERE key = 'nbp_enabled'");
    let calls = RefCell::new(0);
    let token = home.pekao(&[euro_line("11")]);
    home.decide_with(token, &[category(0, home.food)], |request| {
        *calls.borrow_mut() += 1;
        friday(request)
    })
    .unwrap();
    assert_eq!(calls.take(), 0);
    assert_eq!(home.texts(rates_of_import), ["4.15"]);
    assert!(home.texts(RATES).is_empty());

    let home = earlier("nbp-failed-fallback");
    let token = home.pekao(&[euro_line("11")]);
    home.decide_with(token, &[category(0, home.food)], |_| None).unwrap();
    assert_eq!(home.texts(rates_of_import), ["4.15"]);
    assert!(home.texts(RATES).is_empty());

    let home = earlier("nbp-first");
    let token = home.pekao(&[euro_line("11")]);
    home.decide_with(token, &[category(0, home.food)], friday).unwrap();
    assert_eq!(home.texts(rates_of_import), ["4.25"]);
    assert_eq!(home.texts(RATES), ["EUR 2030-02-08 4.25 nbp"]);

    let home = earlier("nbp-turned-off-fallback");
    let token = home.pekao(&[euro_line("11")]);
    save_during(&home, token, || home.run("UPDATE settings SET value = '0' WHERE key = 'nbp_enabled'")).unwrap();
    assert_eq!(home.texts(rates_of_import), ["4.15"]);
    assert!(home.texts(RATES).is_empty());
}
