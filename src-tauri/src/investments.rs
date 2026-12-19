use crate::assets::{in_asset_currency, valid_date};
use crate::bank_import::links::RowLinks;
use crate::commands::{
    AccountInput, Db, Deleted, Res, TransactionInput, delete_with_refunds, delete_with_undo, deleted_transactions, err, rows_of, rows_where,
    save_transaction_in, with_conn, write_account,
};
use crate::db;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use tauri::State;

pub(crate) mod types;

#[cfg(test)]
mod tests;

#[derive(Debug, Clone)]
pub(crate) struct Pair {
    pub(crate) asset_id: i64,
    pub(crate) account_id: i64,
    pub(crate) currency: String,
    pub(crate) closed_on: Option<String>,
}

fn day(stamp: Option<String>) -> Option<String> {
    stamp.map(|s| s.chars().take(10).collect())
}

pub(crate) fn pair_of(conn: &Connection, asset_id: i64) -> Res<Pair> {
    let (kind, currency, account_id, archived): (String, String, Option<i64>, Option<String>) = conn
        .query_row("SELECT kind, currency, account_id, archived_at FROM assets WHERE id = ?1", params![asset_id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })
        .optional()
        .map_err(err)?
        .ok_or("not_found")?;
    if kind != "securities" {
        return Err("invalid_asset_kind".into());
    }
    let account_id = account_id.ok_or("investment_account_missing")?;
    let (account_type, account_currency, account_archived): (String, String, Option<String>) = conn
        .query_row("SELECT type, currency, archived_at FROM accounts WHERE id = ?1", params![account_id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })
        .optional()
        .map_err(err)?
        .ok_or("investment_account_missing")?;
    if account_type != "investment" {
        return Err("investment_account_invalid".into());
    }
    if account_currency != currency {
        return Err("investment_currency_mismatch".into());
    }
    let closed_on = day(archived);
    if closed_on != day(account_archived) {
        return Err("investment_archive_mismatch".into());
    }
    Ok(Pair { asset_id, account_id, currency, closed_on })
}

fn open_pair(conn: &Connection, asset_id: i64) -> Res<Pair> {
    let pair = pair_of(conn, asset_id)?;
    if pair.closed_on.is_some() { Err("investment_closed".into()) } else { Ok(pair) }
}

pub(crate) fn ensure_account_keeps_pair(conn: &Connection, account_id: i64, input: &AccountInput) -> Res<()> {
    let asset_currency: Option<String> =
        conn.query_row("SELECT currency FROM assets WHERE account_id = ?1", params![account_id], |r| r.get(0)).optional().map_err(err)?;
    let Some(asset_currency) = asset_currency else { return Ok(()) };
    if input.account_type != "investment" {
        return Err("investment_account_invalid".into());
    }
    if input.currency != asset_currency {
        return Err("investment_currency_mismatch".into());
    }
    Ok(())
}

pub(crate) fn ensure_account_unpaired(conn: &Connection, account_id: i64, code: &str) -> Res<()> {
    let paired: bool =
        conn.query_row("SELECT EXISTS (SELECT 1 FROM assets WHERE account_id = ?1)", params![account_id], |r| r.get(0)).map_err(err)?;
    if paired { Err(code.into()) } else { Ok(()) }
}

pub(crate) fn ensure_asset_keeps_pair(conn: &Connection, asset_id: i64, kind: &str, currency: &str) -> Res<()> {
    let account: Option<Option<String>> = conn
        .query_row(
            "SELECT acc.currency FROM assets a LEFT JOIN accounts acc ON acc.id = a.account_id WHERE a.id = ?1 AND a.account_id IS NOT NULL",
            params![asset_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(err)?;
    let Some(account_currency) = account else { return Ok(()) };
    if kind != "securities" {
        return Err("invalid_asset_kind".into());
    }
    let account_currency = account_currency.ok_or("investment_account_missing")?;
    if account_currency != currency {
        return Err("investment_currency_mismatch".into());
    }
    Ok(())
}

fn closed_on_account(conn: &Connection, account_id: i64) -> Res<Option<String>> {
    conn.query_row(
        "SELECT substr(archived_at, 1, 10) FROM assets WHERE account_id = ?1 AND archived_at IS NOT NULL",
        params![account_id],
        |r| r.get(0),
    )
    .optional()
    .map_err(err)
}

fn ensure_accounts_open(conn: &Connection, accounts: &[Option<i64>], date: &str) -> Res<()> {
    for account_id in accounts.iter().flatten() {
        if closed_on_account(conn, *account_id)?.is_some_and(|closed| date >= closed.as_str()) {
            return Err("investment_closed".into());
        }
    }
    Ok(())
}

pub(crate) fn ensure_transaction_open(conn: &Connection, id: i64) -> Res<()> {
    let saved: Option<(String, i64, Option<i64>)> = conn
        .query_row("SELECT date, account_id, to_account_id FROM transactions WHERE id = ?1", params![id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })
        .optional()
        .map_err(err)?;
    match saved {
        Some((date, account_id, to_account_id)) => ensure_accounts_open(conn, &[Some(account_id), to_account_id], &date),
        None => Ok(()),
    }
}

pub(crate) fn ensure_transaction_allowed(conn: &Connection, id: Option<i64>, input: &TransactionInput) -> Res<()> {
    if input.kind == "expense" {
        for asset_id in input.lines.iter().filter_map(|l| l.asset_id) {
            let investment: bool = conn
                .query_row("SELECT EXISTS (SELECT 1 FROM assets WHERE id = ?1 AND kind = 'securities')", params![asset_id], |r| r.get(0))
                .map_err(err)?;
            if investment {
                return Err("invalid_asset_kind".into());
            }
        }
    }
    if let Some(id) = id {
        ensure_transaction_open(conn, id)?;
    }
    let to_account = if input.kind == "transfer" { input.to_account_id } else { None };
    ensure_accounts_open(conn, &[Some(input.account_id), to_account], &input.date)
}

fn start_date(conn: &Connection, account_id: i64) -> rusqlite::Result<Option<String>> {
    conn.query_row(
        "SELECT MIN(d) FROM (
            SELECT opening_date AS d FROM accounts WHERE id = ?1 AND opening_balance <> 0
            UNION ALL SELECT date FROM transactions WHERE kind = 'transfer' AND to_account_id = ?1
            UNION ALL SELECT t.date FROM transaction_lines l JOIN transactions t ON t.id = l.transaction_id WHERE l.to_account_id = ?1
         )",
        params![account_id],
        |r| r.get(0),
    )
}

pub(crate) fn ensure_valuation_allowed(conn: &Connection, asset_id: i64, date: &str) -> Res<()> {
    let investment: bool = conn
        .query_row("SELECT EXISTS (SELECT 1 FROM assets WHERE id = ?1 AND kind = 'securities')", params![asset_id], |r| r.get(0))
        .map_err(err)?;
    if !investment {
        return Ok(());
    }
    let pair = pair_of(conn, asset_id)?;
    if start_date(conn, pair.account_id).map_err(err)?.is_none_or(|start| date < start.as_str()) {
        return Err("valuation_before_purchase".into());
    }
    if pair.closed_on.is_some_and(|closed| date >= closed.as_str()) {
        return Err("valuation_after_sale".into());
    }
    Ok(())
}

fn value_on(conn: &Connection, asset_id: i64, account_id: i64, closed_on: Option<&str>, date: &str) -> rusqlite::Result<Option<(i64, String)>> {
    if let Some(closed) = closed_on.filter(|closed| date >= *closed) {
        return Ok(Some((0, closed.to_string())));
    }
    let valuation: Option<(String, i64)> = conn
        .query_row(
            "SELECT v.date, v.value + COALESCE((SELECT SUM(m.delta) FROM account_movements m WHERE m.account_id = ?3 AND m.date = v.date), 0) - v.included_moves
             FROM asset_valuations v WHERE v.asset_id = ?1 AND v.source = 'manual' AND v.date <= ?2 ORDER BY v.date DESC LIMIT 1",
            params![asset_id, date, account_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let opening: Option<(i64, String)> = conn
        .query_row("SELECT opening_balance, opening_date FROM accounts WHERE id = ?1", params![account_id], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?;
    let Some((opening_balance, opening_date)) = opening else { return Ok(None) };
    let after = valuation.as_ref().map_or("", |(valuation_date, _)| valuation_date.as_str());
    let (moved, last_movement): (i64, Option<String>) = conn.query_row(
        "SELECT COALESCE(SUM(delta), 0), MAX(date) FROM account_movements WHERE account_id = ?1 AND date > ?2 AND date <= ?3",
        params![account_id, after, date],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let (value, value_date) = match valuation {
        Some((valuation_date, value)) => (value + moved, last_movement.unwrap_or(valuation_date)),
        None => {
            let opened = opening_balance != 0 && opening_date.as_str() <= date;
            let start = if opened { Some(opening_date) } else { None };
            let Some(value_date) = last_movement.max(start) else { return Ok(None) };
            (if opened { opening_balance } else { 0 } + moved, value_date)
        }
    };
    Ok(Some((value.max(0), value_date)))
}

pub(crate) fn value_of_asset(conn: &Connection, asset_id: i64, date: &str) -> rusqlite::Result<Option<Option<(i64, String)>>> {
    let pair: Option<(i64, Option<String>)> = conn
        .query_row("SELECT account_id, archived_at FROM assets WHERE id = ?1 AND account_id IS NOT NULL", params![asset_id], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .optional()?;
    let Some((account_id, archived)) = pair else { return Ok(None) };
    value_on(conn, asset_id, account_id, day(archived).as_deref(), date).map(Some)
}

struct Flows {
    paid_in: i64,
    withdrawn: i64,
    income: i64,
    missing_rate: bool,
}

fn flows(conn: &Connection, asset_id: i64, account_id: i64, currency: &str, until: &str) -> rusqlite::Result<Flows> {
    let (paid_in, withdrawn): (i64, i64) = conn.query_row(
        "SELECT (SELECT CASE WHEN opening_date <= ?2 THEN opening_balance ELSE 0 END FROM accounts WHERE id = ?1)
              + (SELECT COALESCE(SUM(COALESCE(amount_to, amount)), 0) FROM transactions WHERE kind = 'transfer' AND to_account_id = ?1 AND date <= ?2)
              + (SELECT COALESCE(SUM(l.amount), 0) FROM transaction_lines l JOIN transactions t ON t.id = l.transaction_id
                 WHERE l.to_account_id = ?1 AND t.date <= ?2),
                (SELECT COALESCE(SUM(amount), 0) FROM transactions WHERE kind = 'transfer' AND account_id = ?1 AND date <= ?2)",
        params![account_id, until],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let mut stmt = conn.prepare(
        "SELECT l.amount, t.rate_to_base, acc.currency, t.date FROM transaction_lines l
         JOIN transactions t ON t.id = l.transaction_id JOIN accounts acc ON acc.id = t.account_id
         WHERE l.asset_id = ?1 AND t.kind = 'income' AND t.date <= ?2",
    )?;
    let lines: Vec<(i64, f64, String, String)> =
        stmt.query_map(params![asset_id, until], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<rusqlite::Result<_>>()?;
    let mut income = 0;
    let mut missing_rate = false;
    for (amount, rate, account_currency, date) in lines {
        match in_asset_currency(conn, (amount, rate, &account_currency), currency, &date)? {
            Some(value) => income += value,
            None => missing_rate = true,
        }
    }
    Ok(Flows { paid_in, withdrawn, income, missing_rate })
}

#[derive(Serialize, Debug)]
pub struct Investment {
    pub(crate) id: i64,
    pub(crate) name: String,
    pub(crate) type_id: Option<i64>,
    pub(crate) type_name: Option<String>,
    pub(crate) currency: String,
    pub(crate) notes: String,
    pub(crate) account_id: Option<i64>,
    pub(crate) value: i64,
    pub(crate) value_date: Option<String>,
    pub(crate) paid_in: i64,
    pub(crate) withdrawn: i64,
    pub(crate) income: i64,
    pub(crate) gain: i64,
    pub(crate) return_rate: Option<f64>,
    pub(crate) closed: bool,
    pub(crate) closed_on: Option<String>,
    pub(crate) base_value: Option<i64>,
    pub(crate) base_paid_in: Option<i64>,
    pub(crate) base_gain: Option<i64>,
    pub(crate) missing_rate: bool,
}

#[derive(Serialize, Debug)]
pub struct InvestmentList {
    pub(crate) investments: Vec<Investment>,
    total_value: i64,
    gain_rate: Option<f64>,
    missing_rate: bool,
}

const INVESTMENT_COLUMNS: &str = "SELECT a.id, a.name, a.investment_type_id, it.name, a.currency, a.notes, a.account_id, a.archived_at
     FROM assets a LEFT JOIN investment_types it ON it.id = a.investment_type_id";

fn read_investment(conn: &Connection, row: (i64, String, Option<i64>, Option<String>, String, String, Option<i64>, Option<String>), today: &str) -> rusqlite::Result<Investment> {
    let (id, name, type_id, type_name, currency, notes, account_id, archived) = row;
    let closed_on = day(archived);
    let (value, value_date, flows) = match account_id {
        Some(account_id) => {
            let value = value_on(conn, id, account_id, closed_on.as_deref(), today)?;
            (value.as_ref().map_or(0, |v| v.0), value.map(|v| v.1), flows(conn, id, account_id, &currency, today)?)
        }
        None => (0, None, Flows { paid_in: 0, withdrawn: 0, income: 0, missing_rate: false }),
    };
    let gain = value + flows.withdrawn - flows.paid_in + flows.income;
    let rate = db::rate_to_base(conn, &currency, today)?;
    let base = |amount: i64| rate.map(|rate| (amount as f64 * rate).round() as i64);
    Ok(Investment {
        id,
        name,
        type_id,
        type_name,
        currency,
        notes,
        account_id,
        value,
        value_date,
        paid_in: flows.paid_in,
        withdrawn: flows.withdrawn,
        income: flows.income,
        gain,
        return_rate: (flows.paid_in > 0).then(|| gain as f64 / flows.paid_in as f64),
        closed: closed_on.is_some(),
        closed_on,
        base_value: base(value),
        base_paid_in: base(flows.paid_in),
        base_gain: base(gain),
        missing_rate: flows.missing_rate || rate.is_none(),
    })
}

pub(crate) fn query_investments(conn: &Connection, today: &str) -> rusqlite::Result<InvestmentList> {
    let mut stmt = conn.prepare(&format!(
        "{INVESTMENT_COLUMNS} WHERE a.kind = 'securities' ORDER BY a.archived_at IS NOT NULL, it.sort_order, a.name COLLATE NOCASE, a.id"
    ))?;
    let rows: Vec<_> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let investments: Vec<Investment> = rows.into_iter().map(|row| read_investment(conn, row, today)).collect::<rusqlite::Result<_>>()?;
    let active: Vec<&Investment> = investments.iter().filter(|i| !i.closed).collect();
    let total_value = active.iter().filter_map(|i| i.base_value).sum();
    let gains: i64 = active.iter().filter_map(|i| i.base_gain).sum();
    let paid_in: i64 = active.iter().filter_map(|i| i.base_paid_in).sum();
    let missing_rate = active.iter().any(|i| i.missing_rate);
    Ok(InvestmentList { investments, total_value, gain_rate: (paid_in > 0).then(|| gains as f64 / paid_in as f64), missing_rate })
}

#[derive(Serialize, Debug)]
pub struct HistoryRow {
    date: String,
    kind: String,
    amount: i64,
    account_id: Option<i64>,
    account_name: Option<String>,
    transaction_id: Option<i64>,
    category: Option<String>,
}

#[derive(Serialize, Debug)]
pub struct InvestmentDetail {
    #[serde(flatten)]
    investment: Investment,
    history: Vec<HistoryRow>,
}

fn history(conn: &Connection, pair: &Pair) -> rusqlite::Result<Vec<HistoryRow>> {
    let mut rows = Vec::new();
    let mut stmt = conn.prepare(
        "SELECT t.date, CASE WHEN t.to_account_id = ?1 THEN 'buy' WHEN t.kind = 'transfer' THEN 'sale' ELSE t.kind END,
                CASE WHEN t.to_account_id = ?1 THEN COALESCE(t.amount_to, t.amount) ELSE t.amount END,
                other.id, other.name, t.id
         FROM transactions t LEFT JOIN accounts other ON other.id = CASE WHEN t.to_account_id = ?1 THEN t.account_id ELSE t.to_account_id END
         WHERE t.account_id = ?1 OR t.to_account_id = ?1
         UNION ALL
         SELECT t.date, 'buy', l.amount, t.account_id, acc.name, t.id
         FROM transaction_lines l JOIN transactions t ON t.id = l.transaction_id JOIN accounts acc ON acc.id = t.account_id
         WHERE l.to_account_id = ?1",
    )?;
    let transfers = stmt.query_map(params![pair.account_id], |r| {
        Ok(HistoryRow {
            date: r.get(0)?,
            kind: r.get(1)?,
            amount: r.get(2)?,
            account_id: r.get(3)?,
            account_name: r.get(4)?,
            transaction_id: r.get(5)?,
            category: None,
        })
    })?;
    for row in transfers {
        rows.push(row?);
    }
    let mut stmt = conn.prepare("SELECT date, value FROM asset_valuations WHERE asset_id = ?1 AND source = 'manual'")?;
    let valuations = stmt.query_map(params![pair.asset_id], |r| {
        Ok(HistoryRow { date: r.get(0)?, kind: "valuation".into(), amount: r.get(1)?, account_id: None, account_name: None, transaction_id: None, category: None })
    })?;
    for row in valuations {
        rows.push(row?);
    }
    let mut stmt = conn.prepare(
        "SELECT t.date, l.amount, t.rate_to_base, acc.currency, acc.id, acc.name, t.id, c.name FROM transaction_lines l
         JOIN transactions t ON t.id = l.transaction_id JOIN accounts acc ON acc.id = t.account_id
         LEFT JOIN categories c ON c.id = l.category_id
         WHERE l.asset_id = ?1 AND t.kind = 'income'",
    )?;
    let lines: Vec<(String, i64, f64, String, i64, String, i64, Option<String>)> = stmt
        .query_map(params![pair.asset_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (date, amount, rate, account_currency, account_id, account_name, transaction_id, category) in lines {
        let amount = in_asset_currency(conn, (amount, rate, &account_currency), &pair.currency, &date)?.unwrap_or(amount);
        rows.push(HistoryRow {
            date,
            kind: "income".into(),
            amount,
            account_id: Some(account_id),
            account_name: Some(account_name),
            transaction_id: Some(transaction_id),
            category,
        });
    }
    rows.sort_by(|a, b| b.date.cmp(&a.date).then_with(|| b.transaction_id.cmp(&a.transaction_id)));
    Ok(rows)
}

pub(crate) fn query_detail(conn: &Connection, id: i64, today: &str) -> Res<InvestmentDetail> {
    let pair = pair_of(conn, id)?;
    let row = conn
        .query_row(&format!("{INVESTMENT_COLUMNS} WHERE a.id = ?1"), params![id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?))
        })
        .map_err(err)?;
    let investment = read_investment(conn, row, today).map_err(err)?;
    Ok(InvestmentDetail { investment, history: history(conn, &pair).map_err(err)? })
}

#[derive(Deserialize)]
pub struct InvestmentInput {
    pub(crate) name: String,
    pub(crate) investment_type_id: Option<i64>,
    pub(crate) currency: String,
    #[serde(default)]
    pub(crate) notes: String,
    #[serde(default)]
    pub(crate) account_id: Option<i64>,
    #[serde(default)]
    pub(crate) pair_account_id: Option<i64>,
    #[serde(default)]
    pub(crate) date: Option<String>,
    #[serde(default)]
    pub(crate) amount: Option<i64>,
    #[serde(default)]
    pub(crate) amount_to: Option<i64>,
}

#[derive(Deserialize)]
pub struct InvestmentUpdate {
    pub(crate) name: String,
    pub(crate) investment_type_id: Option<i64>,
    #[serde(default)]
    pub(crate) notes: String,
}

#[derive(Deserialize)]
pub struct TradeInput {
    pub(crate) account_id: i64,
    pub(crate) date: String,
    pub(crate) amount: i64,
    #[serde(default)]
    pub(crate) amount_to: Option<i64>,
    #[serde(default)]
    pub(crate) all: bool,
}

fn checked_name(conn: &Connection, asset_id: Option<i64>, name: &str) -> Res<String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("name_required".into());
    }
    let wanted = name.to_lowercase();
    let mut stmt = conn.prepare("SELECT id, name FROM assets").map_err(err)?;
    let names: Vec<(i64, String)> =
        stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).map_err(err)?.collect::<rusqlite::Result<_>>().map_err(err)?;
    if names.iter().any(|(id, other)| Some(*id) != asset_id && other.trim().to_lowercase() == wanted) {
        return Err("asset_name_taken".into());
    }
    Ok(name.to_string())
}

fn checked_type(conn: &Connection, type_id: Option<i64>) -> Res<i64> {
    let type_id = type_id.ok_or("investment_type_required")?;
    let exists: bool = conn
        .query_row("SELECT EXISTS (SELECT 1 FROM investment_types WHERE id = ?1)", params![type_id], |r| r.get(0))
        .map_err(err)?;
    if exists { Ok(type_id) } else { Err("investment_type_required".into()) }
}

fn checked_date(date: &str, today: &str) -> Res<()> {
    if !valid_date(date) {
        return Err("invalid_date".into());
    }
    if date > today {
        return Err("date_in_future".into());
    }
    Ok(())
}

fn checked_other_account(conn: &Connection, account_id: i64, date: &str) -> Res<()> {
    let (loan, archived): (bool, bool) = conn
        .query_row("SELECT type = 'loan', archived_at IS NOT NULL FROM accounts WHERE id = ?1", params![account_id], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .optional()
        .map_err(err)?
        .ok_or("account_required")?;
    if loan {
        return Err("account_required".into());
    }
    ensure_accounts_open(conn, &[Some(account_id)], date)?;
    if archived {
        return Err("account_archived".into());
    }
    Ok(())
}

fn transfer(conn: &Connection, from: i64, to: i64, date: &str, amount: i64, amount_to: Option<i64>) -> Res<i64> {
    let input = TransactionInput {
        kind: "transfer".into(),
        date: date.to_string(),
        description: String::new(),
        account_id: from,
        to_account_id: Some(to),
        amount,
        amount_to,
        lines: Vec::new(),
    };
    save_transaction_in(conn, None, &input)
}

fn rename_account(conn: &Connection, account_id: i64, name: &str, notes: &str) -> Res<()> {
    let taken: bool = conn
        .query_row(
            "SELECT EXISTS (SELECT 1 FROM accounts WHERE id <> ?1 AND lower(trim(name)) = lower(?2))",
            params![account_id, name],
            |r| r.get(0),
        )
        .map_err(err)?;
    if taken {
        return Err("account_name_taken".into());
    }
    conn.execute("UPDATE accounts SET name = ?2, notes = ?3 WHERE id = ?1", params![account_id, name, notes]).map_err(err)?;
    Ok(())
}

pub(crate) fn create_investment_in(conn: &mut Connection, input: &InvestmentInput, today: &str) -> Res<i64> {
    let name = checked_name(conn, None, &input.name)?;
    let type_id = checked_type(conn, input.investment_type_id)?;
    let currency_known: bool = conn
        .query_row("SELECT EXISTS (SELECT 1 FROM currencies WHERE code = ?1)", params![input.currency], |r| r.get(0))
        .map_err(err)?;
    if !currency_known {
        return Err("unknown_currency".into());
    }
    let date = input.date.as_deref().map(str::trim).filter(|d| !d.is_empty()).unwrap_or(today).to_string();
    checked_date(&date, today)?;
    if let Some(pair_account) = input.pair_account_id {
        let (account_type, currency, archived, paired): (String, String, bool, bool) = conn
            .query_row(
                "SELECT type, currency, archived_at IS NOT NULL, EXISTS (SELECT 1 FROM assets WHERE account_id = a.id) FROM accounts a WHERE id = ?1",
                params![pair_account],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()
            .map_err(err)?
            .ok_or("investment_account_missing")?;
        if account_type != "investment" {
            return Err("investment_account_invalid".into());
        }
        if paired {
            return Err("investment_account_taken".into());
        }
        if archived {
            return Err("account_archived".into());
        }
        if currency != input.currency {
            return Err("investment_currency_mismatch".into());
        }
    }
    if let Some(account_id) = input.account_id {
        checked_other_account(conn, account_id, &date)?;
    }
    let amount = input.amount.unwrap_or(0);
    let needs_amount = input.account_id.is_some() || input.pair_account_id.is_none();
    if needs_amount && amount <= 0 {
        return Err("amount_invalid".into());
    }
    let notes = input.notes.trim();
    let tx = conn.transaction().map_err(err)?;
    let account_id = match input.pair_account_id {
        Some(pair_account) => {
            rename_account(&tx, pair_account, &name, notes)?;
            pair_account
        }
        None => {
            let account = AccountInput {
                name: name.clone(),
                account_type: "investment".into(),
                loan_direction: None,
                counterparty: None,
                due_date: None,
                currency: input.currency.clone(),
                opening_balance: if input.account_id.is_none() { amount } else { 0 },
                opening_date: date.clone(),
                notes: notes.to_string(),
                number: None,
            };
            write_account(&tx, None, &account)?
        }
    };
    tx.execute(
        "INSERT INTO assets (kind, role, name, currency, notes, investment_type_id, account_id, created_at)
         VALUES ('securities', 'own_use', ?1, ?2, ?3, ?4, ?5, date('now', 'localtime'))",
        params![name, input.currency, notes, type_id, account_id],
    )
    .map_err(err)?;
    let asset_id = tx.last_insert_rowid();
    if let Some(source) = input.account_id {
        transfer(&tx, source, account_id, &date, amount, input.amount_to)?;
    }
    tx.commit().map_err(err)?;
    Ok(asset_id)
}

pub(crate) fn update_investment_in(conn: &mut Connection, id: i64, input: &InvestmentUpdate) -> Res<()> {
    let pair = pair_of(conn, id)?;
    let name = checked_name(conn, Some(id), &input.name)?;
    let type_id = checked_type(conn, input.investment_type_id)?;
    let notes = input.notes.trim();
    let tx = conn.transaction().map_err(err)?;
    rename_account(&tx, pair.account_id, &name, notes)?;
    tx.execute("UPDATE assets SET name = ?2, notes = ?3, investment_type_id = ?4 WHERE id = ?1", params![id, name, notes, type_id])
        .map_err(err)?;
    tx.commit().map_err(err)
}

pub(crate) fn buy_in(conn: &mut Connection, id: i64, input: &TradeInput, today: &str) -> Res<()> {
    let pair = open_pair(conn, id)?;
    checked_date(&input.date, today)?;
    if input.amount <= 0 {
        return Err("amount_invalid".into());
    }
    if input.account_id == pair.account_id {
        return Err("same_account".into());
    }
    checked_other_account(conn, input.account_id, &input.date)?;
    let tx = conn.transaction().map_err(err)?;
    transfer(&tx, input.account_id, pair.account_id, &input.date, input.amount, input.amount_to)?;
    tx.commit().map_err(err)
}

pub(crate) fn sell_in(conn: &mut Connection, id: i64, input: &TradeInput, today: &str) -> Res<()> {
    let pair = open_pair(conn, id)?;
    checked_date(&input.date, today)?;
    if input.amount < 0 || (input.amount == 0 && !input.all) {
        return Err("amount_invalid".into());
    }
    if input.account_id == pair.account_id {
        return Err("same_account".into());
    }
    if start_date(conn, pair.account_id).map_err(err)?.is_none_or(|start| input.date < start) {
        return Err("sale_before_purchase".into());
    }
    if input.amount > 0 {
        checked_other_account(conn, input.account_id, &input.date)?;
    }
    if input.all {
        let (valued_later, moved_later): (bool, bool) = conn
            .query_row(
                "SELECT EXISTS (SELECT 1 FROM asset_valuations WHERE asset_id = ?1 AND date > ?3),
                        EXISTS (SELECT 1 FROM account_movements WHERE account_id = ?2 AND date > ?3)",
                params![pair.asset_id, pair.account_id, input.date],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(err)?;
        if valued_later {
            return Err("valuation_after_sale".into());
        }
        if moved_later {
            return Err("invalid_date".into());
        }
    }
    let tx = conn.transaction().map_err(err)?;
    if input.amount > 0 {
        transfer(&tx, pair.account_id, input.account_id, &input.date, input.amount, input.amount_to)?;
    }
    if input.all {
        tx.execute("UPDATE assets SET archived_at = ?2 WHERE id = ?1", params![pair.asset_id, input.date]).map_err(err)?;
        tx.execute("UPDATE accounts SET archived_at = ?2 WHERE id = ?1", params![pair.account_id, input.date]).map_err(err)?;
    }
    tx.commit().map_err(err)
}

pub(crate) fn undo_close_in(conn: &mut Connection, id: i64) -> Res<()> {
    let pair = pair_of(conn, id)?;
    let closed_on = pair.closed_on.ok_or("investment_not_closed")?;
    let closing: Option<i64> = conn
        .query_row(
            "SELECT id FROM transactions WHERE kind = 'transfer' AND account_id = ?1 AND date = ?2 ORDER BY id DESC LIMIT 1",
            params![pair.account_id, closed_on],
            |r| r.get(0),
        )
        .optional()
        .map_err(err)?;
    let tx = conn.transaction().map_err(err)?;
    tx.execute("UPDATE assets SET archived_at = NULL WHERE id = ?1", params![pair.asset_id]).map_err(err)?;
    tx.execute("UPDATE accounts SET archived_at = NULL WHERE id = ?1", params![pair.account_id]).map_err(err)?;
    if let Some(transaction_id) = closing {
        delete_with_refunds(&tx, transaction_id).map_err(err)?;
    }
    tx.commit().map_err(err)
}

const PAIR_TRANSACTIONS: &str = "SELECT id FROM transactions WHERE account_id = ?1 OR to_account_id = ?1";

pub(crate) fn remove_investment(conn: &mut Connection, id: i64) -> Res<Deleted> {
    let pair = pair_of(conn, id)?;
    let in_use: bool = conn
        .query_row(
            "SELECT EXISTS (SELECT 1 FROM transaction_lines WHERE asset_id = ?1)
                 OR EXISTS (SELECT 1 FROM transaction_lines WHERE to_account_id = ?2)
                 OR EXISTS (SELECT 1 FROM refund_payouts WHERE account_id = ?2)
                 OR EXISTS (SELECT 1 FROM goals WHERE account_id = ?2)
                 OR EXISTS (SELECT 1 FROM import_rows WHERE account_id = ?2)
                 OR EXISTS (SELECT 1 FROM import_rules WHERE account_id = ?2)
                 OR EXISTS (SELECT 1 FROM recurring_rules r
                            WHERE json_extract(r.template, '$.account_id') = ?2 OR json_extract(r.template, '$.to_account_id') = ?2)",
            params![pair.asset_id, pair.account_id],
            |r| r.get(0),
        )
        .map_err(err)?;
    if in_use {
        return Err("investment_in_use".into());
    }
    let tx = conn.transaction().map_err(err)?;
    let account = pair.account_id;
    let in_pair = format!("transaction_id IN ({PAIR_TRANSACTIONS})");
    let pair_refunds = format!("refund_id IN (SELECT id FROM refunds WHERE {in_pair})");
    let rows = vec![
        rows_of(&tx, "accounts", "id", account)?,
        rows_of(&tx, "bank_accounts", "account_id", account)?,
        rows_of(&tx, "account_valuations", "account_id", account)?,
        rows_of(&tx, "assets", "id", pair.asset_id)?,
        rows_where(&tx, "transactions", &format!("id IN ({PAIR_TRANSACTIONS})"), account)?,
        rows_where(&tx, "transaction_lines", &in_pair, account)?,
        rows_where(&tx, "transaction_tags", &in_pair, account)?,
        rows_where(&tx, "bill_payment_overrides", &in_pair, account)?,
        rows_where(&tx, "refunds", &in_pair, account)?,
        rows_where(&tx, "refund_lines", &pair_refunds, account)?,
        rows_where(&tx, "refund_payouts", &pair_refunds, account)?,
        rows_of(&tx, "asset_valuations", "asset_id", pair.asset_id)?,
    ];
    let occurrences = tx
        .prepare(&format!("SELECT rule_id, date, transaction_id FROM recurring_occurrences WHERE {in_pair}"))
        .and_then(|mut stmt| stmt.query_map(params![account], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<Vec<_>>>())
        .map_err(err)?;
    let import_links = RowLinks::of_account(&tx, account)?;
    let transactions: Vec<i64> = tx
        .prepare(PAIR_TRANSACTIONS)
        .and_then(|mut stmt| stmt.query_map(params![account], |r| r.get(0))?.collect::<rusqlite::Result<Vec<_>>>())
        .map_err(err)?;
    tx.execute("DELETE FROM asset_valuations WHERE asset_id = ?1", params![pair.asset_id]).map_err(err)?;
    for transaction_id in transactions {
        delete_with_refunds(&tx, transaction_id).map_err(err)?;
    }
    tx.execute("DELETE FROM assets WHERE id = ?1", params![pair.asset_id]).map_err(err)?;
    crate::bank_import::session::forget_row_account(&tx, account)?;
    tx.execute("DELETE FROM bank_accounts WHERE account_id = ?1", params![account]).map_err(err)?;
    tx.execute("DELETE FROM account_valuations WHERE account_id = ?1", params![account]).map_err(err)?;
    tx.execute("DELETE FROM accounts WHERE id = ?1", params![account]).map_err(err)?;
    tx.commit().map_err(err)?;
    Ok(deleted_transactions("investment", rows, occurrences, import_links))
}

pub(crate) fn invested_between(conn: &Connection, from: &str, to: &str) -> rusqlite::Result<i64> {
    let paired = |column: &str| format!("EXISTS (SELECT 1 FROM assets s WHERE s.account_id = {column})");
    let mut stmt = conn.prepare(&format!(
        "SELECT t.amount, t.rate_to_base, {} - {} FROM transactions t WHERE t.kind = 'transfer' AND t.date BETWEEN ?1 AND ?2
         UNION ALL
         SELECT l.amount, t.rate_to_base, 1 FROM transaction_lines l JOIN transactions t ON t.id = l.transaction_id
         WHERE l.to_account_id IS NOT NULL AND {} AND t.date BETWEEN ?1 AND ?2",
        paired("t.to_account_id"),
        paired("t.account_id"),
        paired("l.to_account_id"),
    ))?;
    let flows: Vec<(i64, f64, i64)> =
        stmt.query_map(params![from, to], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<_>>()?;
    Ok(flows.into_iter().map(|(amount, rate, sign)| sign * (amount as f64 * rate).round() as i64).sum())
}

#[tauri::command]
pub fn list_investments(state: State<Db>, today: String) -> Res<InvestmentList> {
    crate::commands::with_db(&state, |conn| query_investments(conn, &today))
}

#[tauri::command]
pub fn investment_detail(state: State<Db>, id: i64, today: String) -> Res<InvestmentDetail> {
    with_conn(&state, |conn| query_detail(conn, id, &today))
}

#[tauri::command]
pub fn create_investment(state: State<Db>, input: InvestmentInput, today: String) -> Res<i64> {
    with_conn(&state, |conn| create_investment_in(conn, &input, &today))
}

#[tauri::command]
pub fn update_investment(state: State<Db>, id: i64, input: InvestmentUpdate) -> Res<()> {
    with_conn(&state, |conn| update_investment_in(conn, id, &input))
}

#[tauri::command]
pub fn buy_investment(state: State<Db>, id: i64, input: TradeInput, today: String) -> Res<()> {
    with_conn(&state, |conn| buy_in(conn, id, &input, &today))
}

#[tauri::command]
pub fn sell_investment(state: State<Db>, id: i64, input: TradeInput, today: String) -> Res<()> {
    with_conn(&state, |conn| sell_in(conn, id, &input, &today))
}

#[tauri::command]
pub fn undo_investment_close(state: State<Db>, id: i64) -> Res<()> {
    with_conn(&state, |conn| undo_close_in(conn, id))
}

#[tauri::command]
pub fn delete_investment(state: State<Db>, id: i64) -> Res<u64> {
    delete_with_undo(&state, |conn| remove_investment(conn, id))
}

#[tauri::command]
pub fn invested_in_period(state: State<Db>, from: String, to: String) -> Res<i64> {
    crate::commands::with_db(&state, |conn| invested_between(conn, &from, &to))
}
