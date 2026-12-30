use crate::assets::valid_date;
use crate::commands::{Res, err, read_settings};
use crate::{dates, db};
use rusqlite::{Connection, params};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

const MAX_REQUEST_DAYS: i64 = 93;
const DAYS_BEFORE_NEEDED_DATE: i64 = 14;
pub(crate) const TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Debug, Clone, PartialEq)]
pub struct RateRequest {
    pub currency: String,
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PublishedRate {
    pub date: String,
    pub rate: f64,
}

pub type RatesByDate = BTreeMap<String, PublishedRate>;

#[derive(Deserialize)]
struct Answer {
    table: String,
    code: String,
    rates: Vec<AnswerRate>,
}

#[derive(Deserialize)]
struct AnswerRate {
    #[serde(rename = "effectiveDate")]
    effective_date: String,
    mid: f64,
}

pub fn may_fetch(conn: &Connection, currency: &str) -> Res<bool> {
    let enabled = read_settings(conn).map_err(err)?.get("nbp_enabled").is_some_and(|value| value == "1");
    Ok(enabled && db::base_currency(conn).map_err(err)? == "PLN" && db::is_nbp_currency(currency))
}

#[derive(Debug, PartialEq)]
pub struct Unreachable;

pub fn download(request: &RateRequest) -> Option<String> {
    try_download(request).ok().flatten()
}

pub fn try_download(request: &RateRequest) -> Result<Option<String>, Unreachable> {
    let RateRequest { currency, from, to } = request;
    let call = ureq::get(format!("https://api.nbp.pl/api/exchangerates/rates/a/{currency}/{from}/{to}/?format=json"))
        .header("Accept", "application/json")
        .config()
        .timeout_global(Some(TIMEOUT))
        .build()
        .call();
    let body = call.and_then(|mut response| response.body_mut().read_to_string());
    match body {
        Ok(body) => Ok(Some(body)),
        Err(error) if is_unreachable(&error) => Err(Unreachable),
        Err(_) => Ok(None),
    }
}

fn is_unreachable(error: &ureq::Error) -> bool {
    matches!(error, ureq::Error::Io(_) | ureq::Error::Timeout(_) | ureq::Error::HostNotFound | ureq::Error::ConnectionFailed)
}

pub fn fetch_rates(currency: &str, needed: &BTreeSet<String>, today: &str, fetch: impl Fn(&RateRequest) -> Option<String>) -> Option<RatesByDate> {
    let mut found = RatesByDate::new();
    for (request, covered) in requests(currency, needed, today) {
        let rates = fetch_range(&request, &covered, today, &fetch)?;
        if rates.len() < covered.len() {
            return None;
        }
        found.extend(rates);
    }
    Some(found)
}

pub(crate) fn fetch_range(
    request: &RateRequest,
    covered: &[String],
    today: &str,
    fetch: impl Fn(&RateRequest) -> Option<String>,
) -> Option<RatesByDate> {
    let tables = read_answer(request, &fetch(request)?)?;
    let published = |date: &String| {
        let latest = date.as_str().min(today).to_string();
        let earliest = dates::add_days(&latest, -DAYS_BEFORE_NEEDED_DATE);
        let (table, rate) = tables.range(earliest..=latest).next_back()?;
        Some((date.clone(), PublishedRate { date: table.clone(), rate: *rate }))
    };
    Some(covered.iter().filter_map(published).collect())
}

pub(crate) fn requests(currency: &str, needed: &BTreeSet<String>, today: &str) -> Vec<(RateRequest, Vec<String>)> {
    let mut requests: Vec<(RateRequest, Vec<String>)> = Vec::new();
    for date in needed {
        let latest = date.as_str().min(today);
        match requests.last_mut() {
            Some((request, covered)) if latest <= dates::add_days(&request.from, MAX_REQUEST_DAYS - 1).as_str() => {
                request.to = latest.to_string();
                covered.push(date.clone());
            }
            _ => {
                let from = dates::add_days(latest, -DAYS_BEFORE_NEEDED_DATE);
                requests.push((RateRequest { currency: currency.to_string(), from, to: latest.to_string() }, vec![date.clone()]));
            }
        }
    }
    requests
}

fn read_answer(request: &RateRequest, body: &str) -> Option<BTreeMap<String, f64>> {
    let answer: Answer = serde_json::from_str(body).ok()?;
    if answer.table != "A" || answer.code != request.currency {
        return None;
    }
    let mut tables = BTreeMap::new();
    for AnswerRate { effective_date: date, mid } in answer.rates {
        let usable = valid_date(&date) && date >= request.from && date <= request.to && mid.is_finite() && mid > 0.0;
        if !usable || tables.insert(date, mid).is_some() {
            return None;
        }
    }
    Some(tables)
}

pub fn save_rates(conn: &Connection, currency: &str, rates: &RatesByDate) -> Res<()> {
    let published: BTreeMap<&str, f64> = rates.values().map(|published| (published.date.as_str(), published.rate)).collect();
    for (date, rate) in published {
        conn.execute("INSERT INTO exchange_rates (currency, date, rate, source) VALUES (?1, ?2, ?3, 'nbp')", params![currency, date, rate])
            .map_err(err)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
