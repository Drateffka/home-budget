use crate::commands::{Db, Res, account_balance, err, leasing_remaining, with_conn};
use crate::db;
use rusqlite::{Connection, params};
use serde::Serialize;
use tauri::State;

#[cfg(test)]
mod tests;

const ACCOUNT_TYPES: [&str; 5] = ["current", "credit_card", "savings", "cash", "investment"];

#[derive(Serialize, Debug, PartialEq)]
pub struct TypePart {
    pub(crate) name: String,
    pub(crate) amount: i64,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct NetWorthPart {
    pub(crate) kind: String,
    pub(crate) account_type: Option<String>,
    pub(crate) amount: i64,
    pub(crate) share: Option<f64>,
    pub(crate) gain: Option<i64>,
    pub(crate) types: Vec<TypePart>,
}

#[derive(Serialize, Debug)]
pub struct NetWorthParts {
    pub(crate) date: String,
    pub(crate) total: i64,
    pub(crate) funds: i64,
    pub(crate) missing_rate: bool,
    pub(crate) parts: Vec<NetWorthPart>,
}

struct Sum {
    amount: i64,
    counted: bool,
    missing_rate: bool,
}

impl Sum {
    fn new() -> Sum {
        Sum { amount: 0, counted: false, missing_rate: false }
    }

    fn add(&mut self, conn: &Connection, value: i64, currency: &str, date: &str, missing_when_zero: bool) -> rusqlite::Result<Option<i64>> {
        self.counted = true;
        match db::rate_to_base(conn, currency, date)? {
            Some(rate) => {
                let base = (value as f64 * rate).round() as i64;
                self.amount += base;
                Ok(Some(base))
            }
            None => {
                if value != 0 || missing_when_zero {
                    self.missing_rate = true;
                }
                Ok(None)
            }
        }
    }
}

fn part(kind: &str, amount: i64) -> NetWorthPart {
    NetWorthPart { kind: kind.into(), account_type: None, amount, share: None, gain: None, types: Vec::new() }
}

fn base_of(conn: &Connection, value: i64, currency: &str, date: &str) -> rusqlite::Result<Option<i64>> {
    Ok(db::rate_to_base(conn, currency, date)?.map(|rate| (value as f64 * rate).round() as i64))
}

pub(crate) fn query_parts(conn: &Connection, date: &str) -> rusqlite::Result<NetWorthParts> {
    let mut missing_rate = false;
    let mut parts: Vec<NetWorthPart> = Vec::new();

    let mut stmt = conn.prepare(
        "SELECT id, type, COALESCE(loan_direction, 'lent'), currency FROM accounts a
         WHERE opening_date <= ?1 AND NOT EXISTS (SELECT 1 FROM assets s WHERE s.account_id = a.id)",
    )?;
    let accounts: Vec<(i64, String, String, String)> =
        stmt.query_map(params![date], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<rusqlite::Result<_>>()?;
    let sum_accounts = |wanted: &dyn Fn(&str, &str) -> bool| -> rusqlite::Result<Sum> {
        let mut sum = Sum::new();
        for (id, account_type, direction, currency) in &accounts {
            if wanted(account_type, direction) {
                let balance = account_balance(conn, *id, date)?;
                sum.add(conn, balance, currency, date, false)?;
            }
        }
        Ok(sum)
    };
    let mut known_types: Vec<String> = ACCOUNT_TYPES.iter().map(|t| t.to_string()).collect();
    for (_, account_type, _, _) in &accounts {
        if account_type != "loan" && !known_types.contains(account_type) {
            known_types.push(account_type.clone());
        }
    }
    for account_type in &known_types {
        let sum = sum_accounts(&|t, _| t == account_type)?;
        missing_rate |= sum.missing_rate;
        if sum.amount != 0 {
            parts.push(NetWorthPart { account_type: Some(account_type.clone()), ..part("accounts", sum.amount) });
        }
    }
    let lent = sum_accounts(&|t, d| t == "loan" && d != "borrowed")?;
    let borrowed = sum_accounts(&|t, d| t == "loan" && d == "borrowed")?;
    missing_rate |= lent.missing_rate || borrowed.missing_rate;
    if lent.amount != 0 {
        parts.push(part("lent", lent.amount));
    }

    let mut stmt = conn.prepare(
        "SELECT id, kind, role, account_id, currency FROM assets WHERE archived_at IS NULL OR substr(archived_at, 1, 10) > ?1 ORDER BY id",
    )?;
    let assets: Vec<(i64, String, String, Option<i64>, String)> =
        stmt.query_map(params![date], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?.collect::<rusqlite::Result<_>>()?;
    let investments = crate::investments::query_investments(conn, date)?.investments;
    let mut properties = Sum::new();
    let mut property_gain: Option<i64> = None;
    let mut held = Sum::new();
    let mut investment_gain: Option<i64> = None;
    let mut types: Vec<TypePart> = Vec::new();
    let mut others = Sum::new();
    for (id, kind, role, account_id, currency) in assets {
        let Some((value, _)) = crate::assets::asset_value(conn, id, date)? else { continue };
        let property = matches!(kind.as_str(), "real_estate" | "other") && matches!(role.as_str(), "rental" | "own_use");
        if property {
            properties.add(conn, value, &currency, date, true)?;
            if let Some(gain) = crate::assets::property_gain_until(conn, id, date)? {
                if let Some(base) = base_of(conn, gain.gain, &currency, date)? {
                    property_gain = Some(property_gain.unwrap_or(0) + base);
                }
            }
        } else if kind == "securities" && account_id.is_some() {
            let Some(base) = held.add(conn, value, &currency, date, true)? else { continue };
            let investment = investments.iter().find(|i| i.id == id);
            if let Some(gain) = investment.and_then(|i| i.base_gain) {
                investment_gain = Some(investment_gain.unwrap_or(0) + gain);
            }
            let name = investment.and_then(|i| i.type_name.clone()).unwrap_or_default();
            match types.iter_mut().find(|t| t.name == name) {
                Some(found) => found.amount += base,
                None => types.push(TypePart { name, amount: base }),
            }
        } else {
            others.add(conn, value, &currency, date, true)?;
        }
    }
    missing_rate |= properties.missing_rate || held.missing_rate || others.missing_rate;
    let type_rank = |name: &str| investments.iter().position(|i| i.type_name.as_deref().unwrap_or_default() == name).unwrap_or(usize::MAX);
    types.sort_by_key(|t| type_rank(&t.name));
    if properties.counted {
        parts.push(NetWorthPart { gain: property_gain, ..part("properties", properties.amount) });
    }
    if held.counted {
        parts.push(NetWorthPart { gain: investment_gain, types, ..part("investments", held.amount) });
    }
    if others.amount != 0 {
        parts.push(part("other_assets", others.amount));
    }
    if borrowed.amount != 0 {
        parts.push(part("borrowed", borrowed.amount));
    }
    let (leasing, leasing_missing) = leasing_remaining(conn, date)?;
    missing_rate |= leasing_missing;
    if leasing != 0 {
        parts.push(part("leasing", -leasing));
    }

    let assets_total: i64 = parts.iter().filter(|p| p.amount > 0 && !matches!(p.kind.as_str(), "borrowed" | "leasing")).map(|p| p.amount).sum();
    for p in parts.iter_mut().filter(|p| p.amount > 0 && !matches!(p.kind.as_str(), "borrowed" | "leasing")) {
        p.share = (assets_total > 0).then(|| p.amount as f64 / assets_total as f64);
    }
    let total = parts.iter().map(|p| p.amount).sum();
    let funds = parts
        .iter()
        .filter(|p| match p.kind.as_str() {
            "accounts" => p.account_type.as_deref() != Some("investment"),
            "lent" | "borrowed" => true,
            _ => false,
        })
        .map(|p| p.amount)
        .sum();
    Ok(NetWorthParts { date: date.to_string(), total, funds, missing_rate, parts })
}

pub(crate) fn funds(conn: &Connection, date: &str) -> rusqlite::Result<(i64, bool)> {
    let mut stmt = conn.prepare(
        "SELECT id, currency FROM accounts a
         WHERE opening_date <= ?1 AND type <> 'investment' AND NOT EXISTS (SELECT 1 FROM assets s WHERE s.account_id = a.id)",
    )?;
    let accounts: Vec<(i64, String)> = stmt.query_map(params![date], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
    let mut sum = Sum::new();
    for (id, currency) in accounts {
        let balance = account_balance(conn, id, date)?;
        sum.add(conn, balance, &currency, date, false)?;
    }
    Ok((sum.amount, sum.missing_rate))
}

#[tauri::command]
pub fn net_worth_parts(state: State<Db>, date: String) -> Res<NetWorthParts> {
    with_conn(&state, |conn| query_parts(conn, &date).map_err(err))
}
