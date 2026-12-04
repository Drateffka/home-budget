use super::sample::*;
use super::*;
use crate::excel_import::budget::{Budget, MonthSheet, RateRow};
use crate::excel_import::{rates, save};
use crate::nbp::{RateRequest, Unreachable};
use std::cell::RefCell;

const RATES: &str = "SELECT concat_ws(' ', currency, date, rate, source) FROM exchange_rates ORDER BY currency, date";
const ROWS: &str = "SELECT concat_ws(' ', date, rate_to_base) FROM transactions ORDER BY id";

fn with_dates(dates: &[&str]) -> Budget {
    let expenses = dates.iter().zip(1..).map(|(date, number)| entry(number, date, "Account E", "Expense A", 10.0)).collect();
    budget(MonthSheet { expenses, ..month_sheet("Sheet A", "2030-01") })
}

#[test]
fn each_row_uses_the_last_table_on_or_before_its_date() {
    let home = Home::new("rates-days");
    let file = with_dates(&["2030-01-04", "2030-01-06", "2030-01-07", "2030-01-01", "2030-01-02", "2030-07-05"]);
    let tables = [("2029-12-31", 4.0), ("2030-01-02", 4.1), ("2030-01-04", 4.2), ("2030-01-07", 4.3), ("2030-06-28", 4.4)];
    let fetch = |request: &RateRequest| {
        let published = tables.iter().filter(|(date, _)| *date >= request.from.as_str() && *date <= request.to.as_str());
        answer(request, &published.map(|(date, rate)| (date.to_string(), *rate)).collect::<Vec<_>>())
    };
    let conn = home.imported(&file, fetch);
    assert_eq!(
        texts(&conn, ROWS),
        ["2030-01-04 4.2", "2030-01-06 4.2", "2030-01-07 4.3", "2030-01-01 4.0", "2030-01-02 4.1", "2030-07-05 4.4"]
    );
    assert_eq!(
        texts(&conn, RATES),
        ["EUR 2029-12-31 4.0 nbp", "EUR 2030-01-02 4.1 nbp", "EUR 2030-01-04 4.2 nbp", "EUR 2030-01-07 4.3 nbp", "EUR 2030-06-28 4.4 nbp"]
    );
    assert_app_rates_match(&conn);
    assert_eq!(texts(&conn, "SELECT CAST(base_amount AS TEXT) FROM line_values ORDER BY line_id")[..3], ["4200", "4200", "4300"]);
    assert_eq!(texts(&conn, "SELECT value FROM settings WHERE key IN ('nbp_enabled', 'nbp_last_fetch')"), ["0"]);
    assert!(!report_of(&conn).contains("użyto kursu z pliku"));
}

#[test]
fn rates_are_asked_once_per_currency_and_range_and_the_progress_is_reported() {
    let mut file = with_dates(&["2030-01-20", "2030-01-20", "2030-04-08", "2030-04-09", "2030-12-31"]);
    file.accounts.rows.push(account("Dollar", "gotówka", "USD"));
    file.accounts.rows.push(account("Unused", "gotówka", "CHF"));
    file.rates.rows.push(rate("USD", 4.0));
    file.sheets[0].expenses.push(entry(9, "2030-02-01", "Dollar", "Expense A", 1.0));
    file.sheets[0].transfers = vec![
        transfer(1, "2030-03-01", "Dollar", "Account E", 1.0, num(1.0)),
        transfer(2, "2030-05-01", "Account A", "Account E", 1.0, num(1.0)),
    ];
    let plan = made(&file);
    let calls = RefCell::new(Vec::new());
    let progress = RefCell::new(Vec::new());
    let fetch = |request: &RateRequest| {
        calls.borrow_mut().push(format!("{} {} {}", request.currency, request.from, request.to));
        working_days(request)
    };
    rates::fetch(&plan, TODAY, reached(fetch), |done, all| progress.borrow_mut().push((done, all))).unwrap();
    assert_eq!(
        calls.take(),
        ["EUR 2030-01-06 2030-04-08", "EUR 2030-03-26 2030-04-09", "EUR 2030-06-16 2030-06-30", "USD 2030-01-18 2030-03-01"]
    );
    assert_eq!(progress.take(), [(1, 4), (2, 4), (3, 4), (4, 4)]);
}

#[test]
fn the_rate_from_the_file_is_used_when_the_answer_is_missing_or_wrong() {
    let answers: [(&str, fn(&RateRequest) -> Option<String>); 5] = [
        ("rates-offline", |_| None),
        ("rates-wrong", |_| Some("404 NotFound".into())),
        ("rates-empty", |request| answer(request, &[])),
        ("rates-negative", |request| answer(request, &[("2030-01-14".into(), -4.0)])),
        ("rates-currency", |request| Some(working_days(request)?.replace("EUR", "USD"))),
    ];
    for (name, fetch) in answers {
        let home = Home::new(name);
        let conn = home.imported(&with_dates(&["2030-01-15", "2030-02-28", "2030-02-28"]), fetch);
        assert_eq!(texts(&conn, ROWS), ["2030-01-15 5.0", "2030-02-28 5.0", "2030-02-28 5.0"], "{name}");
        assert_eq!(texts(&conn, RATES), ["EUR 2030-01-01 5.0 manual"], "{name}");
        assert_app_rates_match(&conn);
        let line = "- EUR: użyto kursu z pliku (5) zamiast kursu NBP. Liczba wierszy: 3, daty: 15.01.2030, 28.02.2030\n";
        assert!(report_of(&conn).contains(line), "{name}");
    }
}

#[test]
fn other_base_currencies_and_currencies_outside_table_a_never_ask_nbp() {
    let mut other_base = with_dates(&["2030-01-15"]);
    other_base.rates.rows = vec![rate("EUR", 1.0), rate("PLN", 0.25), rate("USD", 0.8)];
    other_base.sheets[0].expenses.push(entry(2, "2030-01-16", "Account A", "Expense A", 1.0));
    let home = Home::new("rates-base");
    let conn = home.imported(&other_base, no_fetch);
    assert_eq!(texts(&conn, "SELECT code FROM currencies WHERE is_base"), ["EUR"]);
    assert_eq!(texts(&conn, ROWS), ["2030-01-15 1.0", "2030-01-16 0.25"]);
    assert_eq!(texts(&conn, RATES), ["PLN 2030-01-01 0.25 manual", "USD 2030-01-01 0.8 manual"]);
    assert_app_rates_match(&conn);

    let mut custom = with_dates(&["2030-01-15"]);
    custom.accounts.rows[2].currency = word("qqq");
    custom.rates.rows[1] = rate("QQQ", 2.5);
    let home = Home::new("rates-custom");
    let conn = home.imported(&custom, no_fetch);
    assert_eq!(texts(&conn, "SELECT concat_ws(' ', code, name, is_base) FROM currencies WHERE code = 'QQQ'"), ["QQQ QQQ 0"]);
    assert_eq!(texts(&conn, ROWS), ["2030-01-15 2.5"]);
    assert_eq!(texts(&conn, RATES), ["QQQ 2030-01-01 2.5 manual"]);

    custom.rates.rows = vec![rate("QQQ", 1.0), rate("PLN", 2.0)];
    let home = Home::new("rates-custom-base");
    let conn = home.imported(&custom, no_fetch);
    assert_eq!(texts(&conn, "SELECT code FROM currencies WHERE is_base"), ["QQQ"]);
    assert_eq!(texts(&conn, ROWS), ["2030-01-15 1.0"]);
    assert_eq!(texts(&conn, RATES), ["PLN 2030-01-01 2.0 manual"]);
}

#[test]
fn a_failed_range_or_a_wrong_year_never_changes_the_rates_of_other_dates() {
    let home = Home::new("rates-mixed");
    let file = with_dates(&["2001-01-15", "2030-01-15", "2030-01-19", "2030-05-11", "2030-05-12", "2030-06-03"]);
    let conn = home.imported(&file, |request| working_days(request).filter(|_| request.from.as_str() > "2030-02"));
    let friday = rate_of_day("2030-05-10");
    let monday = rate_of_day("2030-06-03");
    let rows = [
        "2001-01-15 5.0".to_string(),
        "2030-01-15 5.0".into(),
        "2030-01-19 5.0".into(),
        format!("2030-05-11 {friday}"),
        format!("2030-05-12 {friday}"),
        format!("2030-06-03 {monday}"),
    ];
    assert_eq!(texts(&conn, ROWS), rows);
    assert_eq!(texts(&conn, RATES), [format!("EUR 2030-05-10 {friday} nbp"), format!("EUR 2030-06-03 {monday} nbp")]);
    assert!(report_of(&conn).contains("Liczba wierszy: 3, daty: 15.01.2001, 15.01.2030, 19.01.2030\n"));
}

#[test]
fn a_date_without_a_table_in_its_range_uses_the_file_rate() {
    let plan = made(&with_dates(&["2030-01-10", "2030-02-10"]));
    let rates = rates::fetch(&plan, TODAY, reached(|request| answer(request, &[("2030-01-09".into(), 4.0)])), no_progress).unwrap();
    let values = ["2030-01-10", "2030-02-10"].map(|date| rates.of(&plan, "EUR", date).unwrap());
    assert_eq!(values.map(|rate| (rate.value, rate.is_from_file)), [(4.0, false), (5.0, true)]);
}

#[test]
fn a_needed_rate_that_is_nowhere_stops_the_import_before_a_profile_is_created() {
    let home = Home::new("rates-missing");
    let mut file = with_dates(&["2030-01-15"]);
    file.sheets[0].income = vec![entry(1, "2030-01-15", "Account A", "Income A", 10.0)];
    file.sheets[0].expenses[0].number = 8;
    file.sheets[0].expenses.push(entry(9, "2030-01-14", "Account E", "Expense A", 10.0));
    file.rates.rows.truncate(1);
    assert_eq!(home.import(&file).unwrap_err(), "excel_missing_rate|8|Sheet A");
    file.rates.rows.push(RateRow { number: 5, currency: word("EUR"), rate: Cell::Error });
    assert_eq!(home.import(&file).unwrap_err(), "excel_missing_rate|8|Sheet A");
    file.sheets[0].expenses.pop();
    file.sheets[0].income.clear();
    assert!(home.files().is_empty());
    let conn = home.imported(&file, working_days);
    assert_eq!(texts(&conn, ROWS), [format!("2030-01-15 {}", rate_of_day("2030-01-15"))]);

    let home = Home::new("rates-not-needed");
    file.sheets[0].expenses.clear();
    file.sheets[0].transfers = vec![transfer(1, "2030-01-15", "Account A", "Account E", 10.0, num(2.0))];
    let conn = home.imported(&file, no_fetch);
    assert_eq!(texts(&conn, ROWS), ["2030-01-15 1.0"]);
    assert!(texts(&conn, RATES).is_empty());
    assert!(report_of(&conn).contains("- W pliku nie ma prawidłowego kursu waluty: EUR\n"));
}

const THREE_RANGES: [&str; 3] = ["2030-01-15", "2030-04-10", "2030-06-28"];

fn rows_from_file(fetch: impl Fn(&RateRequest) -> Result<Option<String>, Unreachable>) -> (Vec<bool>, Vec<(usize, usize)>) {
    let plan = made(&with_dates(&THREE_RANGES));
    let progress = RefCell::new(Vec::new());
    let rates = rates::fetch(&plan, TODAY, fetch, |done, all| progress.borrow_mut().push((done, all))).unwrap();
    let from_file = plan.transactions.iter().map(|transaction| rates.of_transaction(&plan, transaction).unwrap().is_from_file).collect();
    (from_file, progress.take())
}

#[test]
fn after_a_connection_error_no_more_ranges_are_asked() {
    let calls = RefCell::new(Vec::new());
    let fetch = |request: &RateRequest| {
        calls.borrow_mut().push(request.to.clone());
        if calls.borrow().len() == 2 { Err(Unreachable) } else { Ok(working_days(request)) }
    };
    assert_eq!(rows_from_file(fetch), (vec![false, true, true], vec![(1, 3)]));
    assert_eq!(calls.take(), ["2030-01-15", "2030-04-10"]);

    let first_fails = |_: &RateRequest| -> Result<Option<String>, Unreachable> {
        calls.borrow_mut().push(String::new());
        Err(Unreachable)
    };
    assert_eq!(rows_from_file(first_fails), (vec![true, true, true], vec![]));
    assert_eq!(calls.take().len(), 1);
}

#[test]
fn no_data_or_a_wrong_answer_affects_only_its_own_range() {
    let calls = RefCell::new(0);
    let fetch = |request: &RateRequest| {
        *calls.borrow_mut() += 1;
        match *calls.borrow() {
            1 => Ok(None),
            2 => Ok(Some("404 NotFound".into())),
            _ => Ok(working_days(request)),
        }
    };
    assert_eq!(rows_from_file(fetch), (vec![true, true, false], vec![(1, 3), (2, 3), (3, 3)]));
    assert_eq!(calls.take(), 3);
}

#[test]
fn rows_after_a_connection_error_are_reported_with_the_file_rate() {
    let home = Home::new("rates-unreachable");
    let plan = made(&with_dates(&THREE_RANGES));
    let calls = RefCell::new(0);
    let fetch = |request: &RateRequest| {
        *calls.borrow_mut() += 1;
        if *calls.borrow() == 1 { Ok(working_days(request)) } else { Err(Unreachable) }
    };
    let profile = save::import(&home.base, &plan, &NEW, TODAY, fetch, no_progress).unwrap();
    let conn = home.open(&profile);
    let tuesday = rate_of_day("2030-01-15");
    assert_eq!(texts(&conn, ROWS), [format!("2030-01-15 {tuesday}"), "2030-04-10 5.0".into(), "2030-06-28 5.0".into()]);
    assert_eq!(texts(&conn, RATES), [format!("EUR 2030-01-15 {tuesday} nbp")]);
    assert!(report_of(&conn).contains("Liczba wierszy: 2, daty: 10.04.2030, 28.06.2030\n"));
    assert_eq!(calls.take(), 2);
}