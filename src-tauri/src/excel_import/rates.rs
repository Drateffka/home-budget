use super::plan::{Plan, PlannedTransaction};
use super::{MISSING_RATE, error_at};
use crate::commands::Res;
use crate::db;
use crate::nbp::{self, RateRequest, RatesByDate, Unreachable};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Default, PartialEq)]
pub struct Rates {
    pub nbp: BTreeMap<String, RatesByDate>,
}

#[derive(Debug, PartialEq)]
pub struct RowRate {
    pub value: f64,
    pub is_from_file: bool,
}

impl Rates {
    pub fn of_transaction(&self, plan: &Plan, transaction: &PlannedTransaction) -> Res<RowRate> {
        let PlannedTransaction { place, movement, .. } = transaction;
        let currency = &plan.accounts[movement.account].currency;
        self.of(plan, currency, &movement.date).ok_or_else(|| error_at(MISSING_RATE, &[place.row], &place.sheet))
    }

    pub fn of(&self, plan: &Plan, currency: &str, date: &str) -> Option<RowRate> {
        if currency == plan.base_currency {
            return Some(RowRate { value: 1.0, is_from_file: false });
        }
        if let Some(published) = self.nbp.get(currency).and_then(|rates| rates.get(date)) {
            return Some(RowRate { value: published.rate, is_from_file: false });
        }
        let value = *plan.file_rates.get(currency)?;
        Some(RowRate { value, is_from_file: true })
    }
}

pub fn fetch(
    plan: &Plan,
    today: &str,
    fetch: impl Fn(&RateRequest) -> Result<Option<String>, Unreachable>,
    progress: impl Fn(usize, usize),
) -> Res<Rates> {
    let needed = needed_dates(plan);
    let requests: Vec<_> = needed
        .iter()
        .filter(|(currency, _)| is_asked(plan, currency))
        .flat_map(|(currency, dates)| nbp::requests(currency, dates, today))
        .collect();
    let mut rates = Rates::default();
    for (done, (request, covered)) in requests.iter().enumerate() {
        let Ok(answer) = fetch(request) else { break };
        let found = nbp::fetch_range(request, covered, today, |_| answer.clone()).unwrap_or_default();
        rates.nbp.entry(request.currency.clone()).or_default().extend(found);
        progress(done + 1, requests.len());
    }
    for transaction in &plan.transactions {
        rates.of_transaction(plan, transaction)?;
    }
    Ok(rates)
}

pub fn asks_nbp(plan: &Plan) -> bool {
    needed_dates(plan).keys().any(|currency| is_asked(plan, currency))
}

fn is_asked(plan: &Plan, currency: &str) -> bool {
    plan.base_currency == "PLN" && db::is_nbp_currency(currency)
}

fn needed_dates(plan: &Plan) -> BTreeMap<String, BTreeSet<String>> {
    let mut needed: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for transaction in &plan.transactions {
        let currency = &plan.accounts[transaction.movement.account].currency;
        if *currency != plan.base_currency {
            needed.entry(currency.clone()).or_default().insert(transaction.movement.date.clone());
        }
    }
    needed
}
