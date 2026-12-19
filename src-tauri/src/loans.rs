use crate::assets::valid_date;
use crate::commands::{AccountInput, Db, Res, TransactionInput, account_balance, err, save_transaction_in, with_conn, write_account};
use crate::db;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use tauri::State;

#[derive(Serialize, Debug, PartialEq)]
pub struct Repayment {
    date: String,
    amount: i64,
}

#[derive(Serialize, Debug)]
pub struct Loan {
    id: i64,
    name: String,
    direction: String,
    counterparty: Option<String>,
    currency: String,
    remaining: i64,
    base_remaining: Option<i64>,
    last_repayment: Option<Repayment>,
    due_date: Option<String>,
    overdue: bool,
    settled: bool,
    settled_on: Option<String>,
    settled_by: Option<String>,
}

struct Movement {
    date: String,
    delta: i64,
    transfer: bool,
    forgiveness: bool,
}

fn movements(conn: &Connection, account_id: i64) -> rusqlite::Result<Vec<Movement>> {
    let mut stmt = conn.prepare(
        "SELECT date, delta, transfer, forgiveness FROM (
             SELECT t.date, t.id AS seq, CASE t.kind WHEN 'income' THEN t.amount ELSE -t.amount END AS delta, t.kind = 'transfer' AS transfer,
                    t.kind <> 'transfer' AND NOT EXISTS (SELECT 1 FROM transaction_lines l WHERE l.transaction_id = t.id) AS forgiveness
             FROM transactions t WHERE t.account_id = ?1
             UNION ALL
             SELECT t.date, t.id, t.amount_to, 1, 0 FROM transactions t WHERE t.kind = 'transfer' AND t.to_account_id = ?1
             UNION ALL
             SELECT t.date, t.id, SUM(l.amount), 1, 0 FROM transaction_lines l JOIN transactions t ON t.id = l.transaction_id
             WHERE l.to_account_id = ?1 GROUP BY t.id
             UNION ALL
             SELECT r.date, 0, p.received, 0, 0 FROM refund_payouts p JOIN refunds r ON r.id = p.refund_id WHERE p.account_id = ?1
         ) ORDER BY date, seq",
    )?;
    stmt.query_map(params![account_id], |r| Ok(Movement { date: r.get(0)?, delta: r.get(1)?, transfer: r.get(2)?, forgiveness: r.get(3)? }))?
        .collect()
}

pub(crate) fn query_loans(conn: &Connection, today: &str) -> rusqlite::Result<Vec<Loan>> {
    let mut stmt = conn.prepare(
        "SELECT a.id, a.name, a.loan_direction, a.counterparty, a.currency, a.opening_balance, a.due_date FROM accounts a
         WHERE a.type = 'loan' AND a.archived_at IS NULL AND NOT EXISTS (SELECT 1 FROM assets s WHERE s.account_id = a.id)
         ORDER BY a.sort_order, a.name",
    )?;
    let accounts: Vec<(i64, String, Option<String>, Option<String>, String, i64, Option<String>)> =
        stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)))?.collect::<rusqlite::Result<_>>()?;
    let mut loans = Vec::new();
    for (id, name, direction, counterparty, currency, opening, due_date) in accounts {
        let found = movements(conn, id)?;
        let mut balance = opening;
        let mut last_repayment = None;
        for movement in &found {
            let after = balance + movement.delta;
            if movement.transfer && after.abs() < balance.abs() {
                last_repayment = Some(Repayment { date: movement.date.clone(), amount: movement.delta.abs() });
            }
            balance = after;
        }
        let remaining = balance.abs();
        let settled = remaining == 0 && (opening != 0 || !found.is_empty());
        let last = found.last().filter(|_| settled);
        let base_remaining = db::rate_to_base(conn, &currency, today)?.map(|rate| (remaining as f64 * rate).round() as i64);
        loans.push(Loan {
            id,
            name,
            direction: direction.unwrap_or_else(|| "lent".into()),
            counterparty,
            overdue: remaining > 0 && due_date.as_deref().is_some_and(|due| due < today),
            due_date,
            currency,
            remaining,
            base_remaining,
            last_repayment,
            settled,
            settled_on: last.map(|m| m.date.clone()),
            settled_by: last.map(|m| if m.forgiveness { "forgiveness".into() } else { "repayment".into() }),
        });
    }
    Ok(loans)
}

#[tauri::command]
pub fn list_loans(state: State<Db>, today: String) -> Res<Vec<Loan>> {
    with_conn(&state, |conn| query_loans(conn, &today).map_err(err))
}

#[derive(Deserialize)]
pub struct LoanInput {
    direction: String,
    counterparty: String,
    amount: i64,
    #[serde(default)]
    date: Option<String>,
    account_id: Option<i64>,
    #[serde(default)]
    due_date: Option<String>,
}

fn free_name(conn: &Connection, wanted: &str) -> rusqlite::Result<String> {
    let names: Vec<String> = conn.prepare("SELECT lower(trim(name)) FROM accounts")?.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    let taken = |name: &str| names.iter().any(|other| *other == name.to_lowercase());
    let mut name = wanted.to_string();
    let mut number = 2;
    while taken(&name) {
        name = format!("{wanted} ({number})");
        number += 1;
    }
    Ok(name)
}

pub(crate) fn create_loan_in(conn: &mut Connection, input: &LoanInput, today: &str) -> Res<i64> {
    let lent = match input.direction.as_str() {
        "lent" => true,
        "borrowed" => false,
        _ => return Err("loan_direction_required".into()),
    };
    let counterparty = input.counterparty.trim();
    if counterparty.is_empty() {
        return Err("counterparty_required".into());
    }
    if input.amount <= 0 {
        return Err("amount_invalid".into());
    }
    let date = input.date.as_deref().map(str::trim).filter(|d| !d.is_empty()).unwrap_or(today);
    if !valid_date(date) {
        return Err("invalid_date".into());
    }
    let due_date = input.due_date.as_deref().map(str::trim).filter(|d| !d.is_empty());
    if due_date.is_some_and(|due| !valid_date(due)) {
        return Err("invalid_date".into());
    }
    let currency = match input.account_id {
        Some(account_id) => {
            let (currency, loan, archived): (String, bool, bool) = conn
                .query_row("SELECT currency, type = 'loan', archived_at IS NOT NULL FROM accounts WHERE id = ?1", params![account_id], |r| {
                    Ok((r.get(0)?, r.get(1)?, r.get(2)?))
                })
                .optional()
                .map_err(err)?
                .ok_or("account_required")?;
            if loan {
                return Err("account_required".into());
            }
            if archived {
                return Err("account_archived".into());
            }
            currency
        }
        None => db::base_currency(conn).map_err(err)?,
    };
    let opening = match (input.account_id, lent) {
        (Some(_), _) => 0,
        (None, true) => input.amount,
        (None, false) => -input.amount,
    };
    let tx = conn.transaction().map_err(err)?;
    let account = AccountInput {
        name: free_name(&tx, counterparty).map_err(err)?,
        account_type: "loan".into(),
        loan_direction: Some(input.direction.clone()),
        counterparty: Some(counterparty.to_string()),
        due_date: due_date.map(String::from),
        currency,
        opening_balance: opening,
        opening_date: date.to_string(),
        notes: String::new(),
        number: None,
    };
    let loan_id = write_account(&tx, None, &account)?;
    if let Some(account_id) = input.account_id {
        let (from, to) = if lent { (account_id, loan_id) } else { (loan_id, account_id) };
        let transfer = TransactionInput {
            kind: "transfer".into(),
            date: date.to_string(),
            description: String::new(),
            account_id: from,
            to_account_id: Some(to),
            amount: input.amount,
            amount_to: None,
            lines: Vec::new(),
        };
        save_transaction_in(&tx, None, &transfer)?;
    }
    tx.commit().map_err(err)?;
    Ok(loan_id)
}

#[tauri::command]
pub fn create_loan(state: State<Db>, input: LoanInput, today: String) -> Res<i64> {
    with_conn(&state, |conn| create_loan_in(conn, &input, &today))
}

pub(crate) fn forgive(conn: &mut Connection, account_id: i64, amount: i64, date: &str, today: &str) -> Res<i64> {
    let (name, currency, loan): (String, String, bool) = conn
        .query_row("SELECT name, currency, type = 'loan' FROM accounts WHERE id = ?1", params![account_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .optional()
        .map_err(err)?
        .ok_or("not_found")?;
    if !loan {
        return Err("account_required".into());
    }
    if !valid_date(date) {
        return Err("invalid_date".into());
    }
    if date > today {
        return Err("date_in_future".into());
    }
    let balance = account_balance(conn, account_id, "9999-12-31").map_err(err)?;
    if balance == 0 {
        return Err("loan_settled".into());
    }
    if amount <= 0 || amount > balance.abs() {
        return Err("forgiveness_amount_invalid".into());
    }
    let rate = db::rate_to_base(conn, &currency, date).map_err(err)?.ok_or("missing_rate")?;
    let kind = if balance > 0 { "expense" } else { "income" };
    let description = crate::assets::booking_description(conn, "Umorzenie", "Forgiveness", &name).map_err(err)?;
    conn.execute(
        "INSERT INTO transactions (kind, date, description, account_id, amount, rate_to_base) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![kind, date, description, account_id, amount, rate],
    )
    .map_err(err)?;
    Ok(conn.last_insert_rowid())
}

#[tauri::command]
pub fn forgive_loan(state: State<Db>, account_id: i64, amount: i64, date: String, today: String) -> Res<i64> {
    with_conn(&state, |conn| forgive(conn, account_id, amount, &date, &today))
}

#[cfg(test)]
mod tests;
