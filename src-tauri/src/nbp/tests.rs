use super::*;
use serde_json::json;
use std::cell::RefCell;

const TODAY: &str = "2030-12-31";

fn dates_of(dates: &[&str]) -> BTreeSet<String> {
    dates.iter().map(|date| date.to_string()).collect()
}

fn request(from: &str, to: &str) -> RateRequest {
    RateRequest { currency: "EUR".into(), from: from.into(), to: to.into() }
}

fn answer(tables: &[(&str, f64)]) -> String {
    let rates: Vec<_> = tables.iter().map(|(date, mid)| json!({ "no": "1/A/NBP/2030", "effectiveDate": date, "mid": mid })).collect();
    json!({ "table": "A", "currency": "euro", "code": "EUR", "rates": rates }).to_string()
}

fn fetched(needed: &[&str], body: &str) -> Option<Vec<(String, String, f64)>> {
    let rates = fetch_rates("EUR", &dates_of(needed), TODAY, |_| Some(body.to_string()))?;
    Some(rates.into_iter().map(|(date, published)| (date, published.date, published.rate)).collect())
}

#[test]
fn the_last_table_on_or_before_each_date_is_used() {
    let friday_and_monday = answer(&[("2030-02-08", 4.1), ("2030-02-11", 4.2)]);
    let rate = |date: &str, table: &str, rate: f64| (date.to_string(), table.to_string(), rate);
    assert_eq!(fetched(&["2030-02-08", "2030-02-10", "2030-02-11"], &friday_and_monday).unwrap(), [
        rate("2030-02-08", "2030-02-08", 4.1),
        rate("2030-02-10", "2030-02-08", 4.1),
        rate("2030-02-11", "2030-02-11", 4.2),
    ]);
    let before_holidays = answer(&[("2030-12-17", 4.3)]);
    assert_eq!(fetched(&["2030-12-31"], &before_holidays).unwrap(), [rate("2030-12-31", "2030-12-17", 4.3)]);
    assert!(fetched(&["2030-12-31", "2030-12-16"], &before_holidays).is_none());
}

#[test]
fn dates_are_asked_in_ranges_that_always_reach_back_to_an_earlier_table() {
    let calls = RefCell::new(Vec::new());
    let needed = ["2030-01-20", "2030-01-21", "2030-04-08", "2030-04-09", "2030-04-10", "2030-11-30"];
    let fetch = |request: &RateRequest| {
        calls.borrow_mut().push(request.clone());
        let days: Vec<String> = (0..MAX_REQUEST_DAYS).map(|day| dates::add_days(&request.from, day)).filter(|day| *day <= request.to).collect();
        Some(answer(&days.iter().map(|day| (day.as_str(), 4.0)).collect::<Vec<_>>()))
    };
    let found = fetch_rates("EUR", &dates_of(&needed[..3]), TODAY, fetch).unwrap();
    assert_eq!(calls.take(), [request("2030-01-06", "2030-04-08")]);
    assert_eq!(found["2030-04-08"].date, "2030-04-08");
    let found = fetch_rates("EUR", &dates_of(&needed), TODAY, fetch).unwrap();
    assert_eq!(calls.take(), [request("2030-01-06", "2030-04-08"), request("2030-03-26", "2030-04-10"), request("2030-11-16", "2030-11-30")]);
    assert_eq!(found.len(), 6);
}

#[test]
fn a_range_has_at_most_93_days_and_never_ends_after_today() {
    let last_day = dates::add_days("2030-01-06", MAX_REQUEST_DAYS - 1);
    assert_eq!(last_day, "2030-04-08");
    assert_eq!(requests("EUR", &dates_of(&["2030-01-20", "2030-04-09"]), TODAY).len(), 2);
    let future = requests("EUR", &dates_of(&["2030-02-10", "2030-03-05"]), "2030-02-12");
    assert_eq!(future, [(request("2030-01-27", "2030-02-12"), vec!["2030-02-10".to_string(), "2030-03-05".to_string()])]);
}

#[test]
fn every_wrong_incomplete_or_failed_answer_gives_no_rates() {
    let good = answer(&[("2030-02-08", 4.1)]);
    assert!(fetched(&["2030-02-10"], &good).is_some());
    let wrong = [
        String::new(),
        "{}".into(),
        "404 NotFound".into(),
        good.replace("EUR", "USD"),
        good.replace("\"A\"", "\"B\""),
        good.replace("2030-02-08", "2030-02-30"),
        good.replace("2030-02-08", "2030-02-11"),
        good.replace("2030-02-08", "2030-01-26"),
        good.replace("4.1", "0"),
        good.replace("4.1", "-4.1"),
        good.replace("4.1", "1e999"),
        good.replace("4.1", "null"),
        good.replace("4.1", "\"4.1\""),
        answer(&[]),
        answer(&[("2030-02-08", 4.1), ("2030-02-08", 4.1)]),
    ];
    for body in wrong {
        assert!(fetched(&["2030-02-10"], &body).is_none(), "{body}");
    }
    assert!(fetched(&["2030-02-01", "2030-02-10"], &good).is_none());
    assert!(fetched(&["2030-01-20", "2030-02-28"], &answer(&[("2030-01-18", 4.0)])).is_none());
    assert!(fetch_rates("EUR", &dates_of(&["2030-02-10"]), TODAY, |_| None).is_none());

    let calls = RefCell::new(0);
    let second_fails = |request: &RateRequest| {
        *calls.borrow_mut() += 1;
        (*calls.borrow() == 1).then(|| answer(&[(&request.from, 4.0)]))
    };
    assert!(fetch_rates("EUR", &dates_of(&["2030-01-20", "2030-11-30"]), TODAY, second_fails).is_none());
    assert_eq!(calls.take(), 2);
}
