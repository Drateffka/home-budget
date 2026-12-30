use super::costs::{Participant, TripCost};
use crate::assets::valid_date;
use crate::commands::{Db, LINE_REFUNDED, LineInput, Res, TransactionInput, delete_with_refunds, err, with_conn, write_transaction_in};
use crate::db;
use crate::refunds::{RefundInput, RefundPayoutInput, add_refund_in};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use tauri::State;

const SETTLED_BELOW: i64 = 100;
const OTHER_TRIP: [&str; 2] = ["Inne", "Other"];

#[derive(Deserialize, Debug, Clone)]
pub struct ParticipantInput {
    #[serde(default)]
    pub id: Option<i64>,
    pub name: String,
    #[serde(default)]
    pub is_me: bool,
}

#[derive(Deserialize, Debug, Clone)]
pub struct RepaymentInput {
    pub trip_id: i64,
    pub from_participant: i64,
    pub to_participant: i64,
    pub date: String,
    pub amount: i64,
    pub currency: String,
    #[serde(default)]
    pub account_id: Option<i64>,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Balance {
    pub(crate) participant_id: i64,
    pub(crate) paid: i64,
    pub(crate) share: i64,
    pub(crate) balance: i64,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Transfer {
    pub(crate) from: i64,
    pub(crate) to: i64,
    pub(crate) amount: i64,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Repayment {
    pub(crate) id: i64,
    pub(crate) from_participant: i64,
    pub(crate) to_participant: i64,
    pub(crate) date: String,
    pub(crate) amount: i64,
    pub(crate) currency: String,
    pub(crate) base_amount: i64,
    pub(crate) account_id: Option<i64>,
    pub(crate) account_name: Option<String>,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Settlement {
    pub(crate) balances: Vec<Balance>,
    pub(crate) transfers: Vec<Transfer>,
    pub(crate) repayments: Vec<Repayment>,
}

pub(crate) fn save_participants(conn: &Connection, trip_id: i64, list: &[ParticipantInput]) -> Res<()> {
    let names: Vec<String> = list.iter().map(|p| p.name.trim().to_string()).collect();
    if !list.is_empty() && (list.len() < 2 || list.iter().filter(|p| p.is_me).count() != 1) {
        return Err("participants_invalid".into());
    }
    if names.iter().any(String::is_empty) {
        return Err("participant_name_required".into());
    }
    let mut seen: Vec<String> = Vec::new();
    for name in &names {
        let key = name.to_lowercase();
        if seen.contains(&key) {
            return Err("participant_name_repeated".into());
        }
        seen.push(key);
    }
    let existing: Vec<i64> = super::costs::participants(conn, trip_id).map_err(err)?.into_iter().map(|p| p.id).collect();
    if list.iter().filter_map(|p| p.id).any(|id| !existing.contains(&id)) {
        return Err("invalid_participant".into());
    }
    for removed in existing.iter().filter(|id| !list.iter().any(|p| p.id == Some(**id))) {
        let repayments: bool = conn
            .query_row("SELECT EXISTS (SELECT 1 FROM trip_settlements WHERE from_participant = ?1 OR to_participant = ?1)", params![removed], |r| r.get(0))
            .map_err(err)?;
        if repayments {
            return Err("participant_has_repayments".into());
        }
        let paid: bool = conn
            .query_row(
                "SELECT EXISTS (SELECT 1 FROM trip_costs k JOIN trip_participants p ON p.id = k.paid_by WHERE k.paid_by = ?1 AND p.is_me = 0)",
                params![removed],
                |r| r.get(0),
            )
            .map_err(err)?;
        if paid {
            return Err("participant_has_costs".into());
        }
        let shared: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM trip_cost_shares WHERE participant_id = ?1)", params![removed], |r| r.get(0)).map_err(err)?;
        if shared {
            return Err("participant_has_shares".into());
        }
    }
    for removed in existing.iter().filter(|id| !list.iter().any(|p| p.id == Some(**id))) {
        conn.execute("DELETE FROM trip_participants WHERE id = ?1", params![removed]).map_err(err)?;
    }
    conn.execute("UPDATE trip_participants SET is_me = 0 WHERE trip_id = ?1", params![trip_id]).map_err(err)?;
    for (order, (person, name)) in list.iter().zip(&names).enumerate() {
        match person.id {
            Some(id) => conn.execute(
                "UPDATE trip_participants SET name = ?2, is_me = ?3, sort_order = ?4 WHERE id = ?1",
                params![id, name, person.is_me, order as i64],
            ),
            None => conn.execute(
                "INSERT INTO trip_participants (trip_id, name, is_me, sort_order) VALUES (?1, ?2, ?3, ?4)",
                params![trip_id, name, person.is_me, order as i64],
            ),
        }
        .map_err(err)?;
    }
    Ok(())
}

fn split_value(value: i64, weights: &[(i64, i64)]) -> Vec<(i64, i64)> {
    let total: i64 = weights.iter().map(|(_, w)| w).sum();
    if total == 0 {
        return Vec::new();
    }
    let mut parts: Vec<(i64, i64)> =
        weights.iter().map(|(id, w)| (*id, (value as f64 * *w as f64 / total as f64).round() as i64)).collect();
    let largest = weights.iter().enumerate().max_by_key(|(i, (_, w))| (*w, -(*i as i64))).map_or(0, |(i, _)| i);
    let others: i64 = parts.iter().enumerate().filter(|(i, _)| *i != largest).map(|(_, (_, v))| v).sum();
    parts[largest].1 = value - others;
    parts
}

pub(crate) fn cost_shares(cost: &TripCost, people: &[Participant]) -> Vec<(i64, i64)> {
    let weights: Vec<(i64, i64)> = if cost.shares.is_empty() {
        people.iter().map(|p| (p.id, 1)).collect()
    } else if cost.shares.iter().all(|s| s.amount.is_none()) {
        cost.shares.iter().map(|s| (s.participant_id, 1)).collect()
    } else {
        cost.shares.iter().map(|s| (s.participant_id, s.amount.unwrap_or(0))).collect()
    };
    split_value(cost.base_amount, &weights)
}

fn transfers(balances: &[Balance]) -> Vec<Transfer> {
    let mut open: Vec<(i64, i64)> = balances.iter().map(|b| (b.participant_id, b.balance)).collect();
    let mut found = Vec::new();
    while found.len() < balances.len() {
        let Some(debtor) = open.iter().enumerate().min_by_key(|(i, (_, b))| (*b, *i)).map(|(i, _)| i) else { break };
        let Some(creditor) = open.iter().enumerate().max_by_key(|(i, (_, b))| (*b, -(*i as i64))).map(|(i, _)| i) else { break };
        let amount = (-open[debtor].1).min(open[creditor].1);
        if -open[debtor].1 < SETTLED_BELOW || open[creditor].1 < SETTLED_BELOW || amount <= 0 {
            break;
        }
        found.push(Transfer { from: open[debtor].0, to: open[creditor].0, amount });
        open[debtor].1 += amount;
        open[creditor].1 -= amount;
    }
    found
}

pub(crate) fn repayments(conn: &Connection, trip_id: i64) -> rusqlite::Result<Vec<Repayment>> {
    conn.prepare(
        "SELECT s.id, s.from_participant, s.to_participant, s.date, s.amount, s.currency, CAST(ROUND(s.amount * s.rate_to_base) AS INTEGER),
                COALESCE((SELECT x.account_id FROM transactions x WHERE x.id = s.payment_transaction_id),
                         (SELECT y.account_id FROM refunds r JOIN refund_payouts y ON y.refund_id = r.id WHERE r.trip_settlement_id = s.id ORDER BY r.id LIMIT 1),
                         (SELECT x.account_id FROM transactions x WHERE x.id = s.excess_transaction_id)) AS account_id
         FROM trip_settlements s WHERE s.trip_id = ?1 ORDER BY s.date, s.id",
    )?
    .query_map(params![trip_id], |r| {
        Ok(Repayment {
            id: r.get(0)?,
            from_participant: r.get(1)?,
            to_participant: r.get(2)?,
            date: r.get(3)?,
            amount: r.get(4)?,
            currency: r.get(5)?,
            base_amount: r.get(6)?,
            account_id: r.get(7)?,
            account_name: None,
        })
    })?
    .collect::<rusqlite::Result<Vec<_>>>()?
    .into_iter()
    .map(|mut repayment| {
        repayment.account_name = match repayment.account_id {
            Some(id) => conn.query_row("SELECT name FROM accounts WHERE id = ?1", params![id], |r| r.get(0)).optional()?,
            None => None,
        };
        Ok(repayment)
    })
    .collect()
}

pub(crate) fn settlement(conn: &Connection, trip_id: i64, people: &[Participant], costs: &[TripCost]) -> rusqlite::Result<Option<Settlement>> {
    if people.len() < 2 {
        return Ok(None);
    }
    let me = people.iter().find(|p| p.is_me).unwrap_or(&people[0]).id;
    let mut paid: HashMap<i64, i64> = HashMap::new();
    let mut share: HashMap<i64, i64> = HashMap::new();
    for cost in costs {
        let payer = if cost.kind == "linked" { me } else { cost.paid_by.unwrap_or(me) };
        *paid.entry(payer).or_default() += cost.base_amount;
        for (id, part) in cost_shares(cost, people) {
            *share.entry(id).or_default() += part;
        }
    }
    let repayments = repayments(conn, trip_id)?;
    let mut moved: HashMap<i64, i64> = HashMap::new();
    for repayment in &repayments {
        *moved.entry(repayment.from_participant).or_default() += repayment.base_amount;
        *moved.entry(repayment.to_participant).or_default() -= repayment.base_amount;
    }
    let balances: Vec<Balance> = people
        .iter()
        .map(|p| {
            let paid = paid.get(&p.id).copied().unwrap_or(0);
            let share = share.get(&p.id).copied().unwrap_or(0);
            Balance { participant_id: p.id, paid, share, balance: paid - share + moved.get(&p.id).copied().unwrap_or(0) }
        })
        .collect();
    Ok(Some(Settlement { transfers: transfers(&balances), balances, repayments }))
}

fn rate_at(conn: &Connection, currency: &str, date: &str) -> Res<f64> {
    db::value_rate(conn, currency, date).map_err(err)?.ok_or_else(|| "missing_rate".into())
}

fn is_me(conn: &Connection, trip_id: i64, id: i64) -> Res<bool> {
    conn.query_row("SELECT is_me = 1 FROM trip_participants WHERE id = ?1 AND trip_id = ?2", params![id, trip_id], |r| r.get(0))
        .optional()
        .map_err(err)?
        .ok_or_else(|| "invalid_participant".into())
}

fn check(conn: &Connection, trip_id: i64, input: &RepaymentInput) -> Res<(bool, bool)> {
    super::ensure_exists(conn, trip_id)?;
    let from_me = is_me(conn, trip_id, input.from_participant)?;
    let to_me = is_me(conn, trip_id, input.to_participant)?;
    if input.from_participant == input.to_participant {
        return Err("repayment_same_person".into());
    }
    if input.amount <= 0 {
        return Err("repayment_amount_positive".into());
    }
    if !valid_date(input.date.trim()) {
        return Err("invalid_date".into());
    }
    let known: bool =
        conn.query_row("SELECT EXISTS (SELECT 1 FROM currencies WHERE code = ?1)", params![input.currency], |r| r.get(0)).map_err(err)?;
    if !known {
        return Err("unknown_currency".into());
    }
    if input.account_id.is_some() && !from_me && !to_me {
        return Err("repayment_account_needs_me".into());
    }
    Ok((from_me, to_me))
}

pub(crate) fn category_named(conn: &Connection, kind: &str, scope: &str, names: &[&str]) -> Res<Option<i64>> {
    for name in names {
        let found: Option<i64> = conn
            .query_row(
                "SELECT id FROM categories WHERE kind = ?1 AND scope = ?2 AND archived_at IS NULL AND lower(trim(name)) = lower(?3) ORDER BY sort_order, id LIMIT 1",
                params![kind, scope, name],
                |r| r.get(0),
            )
            .optional()
            .map_err(err)?;
        if found.is_some() {
            return Ok(found);
        }
    }
    Ok(None)
}

fn other_trip_category(conn: &Connection) -> Res<i64> {
    if let Some(id) = category_named(conn, "expense", "trip", &OTHER_TRIP)? {
        return Ok(id);
    }
    conn.query_row("SELECT id FROM categories WHERE scope = 'trip' AND archived_at IS NULL ORDER BY sort_order, id LIMIT 1", [], |r| r.get(0))
        .optional()
        .map_err(err)?
        .ok_or_else(|| "trip_category_required".into())
}

fn booking_transaction(conn: &Connection, kind: &str, date: &str, description: &str, account_id: i64, amount: i64, line: LineInput) -> Res<i64> {
    let input = TransactionInput {
        kind: kind.into(),
        date: date.into(),
        description: description.into(),
        account_id,
        to_account_id: None,
        amount,
        amount_to: None,
        lines: vec![line],
    };
    write_transaction_in(conn, None, &input)
}

fn line(amount: i64, category_id: i64, trip_id: Option<i64>) -> LineInput {
    LineInput { amount, category_id: Some(category_id), trip_id, ..Default::default() }
}

struct CardPayment {
    line_id: i64,
    transaction_id: i64,
    currency: String,
    left: i64,
}

fn card_payments(conn: &Connection, trip_id: i64, date: &str) -> Res<Vec<CardPayment>> {
    conn.prepare(&format!(
        "SELECT l.id, t.id, a.currency, l.amount - {LINE_REFUNDED}
         FROM transaction_lines l JOIN transactions t ON t.id = l.transaction_id JOIN accounts a ON a.id = t.account_id
         WHERE l.trip_id = ?1 AND t.kind = 'expense' AND t.amount > 0 AND l.to_account_id IS NULL AND t.date <= ?2
           AND t.id NOT IN (SELECT payment_transaction_id FROM trip_settlements WHERE payment_transaction_id IS NOT NULL)
         ORDER BY t.date, t.id, l.id"
    ))
    .and_then(|mut stmt| {
        stmt.query_map(params![trip_id, date], |r| Ok(CardPayment { line_id: r.get(0)?, transaction_id: r.get(1)?, currency: r.get(2)?, left: r.get(3)? }))?
            .collect()
    })
    .map_err(err)
}

fn book(conn: &Connection, id: i64, trip_id: i64, input: &RepaymentInput, to_me: bool, today: &str) -> Res<()> {
    let Some(account_id) = input.account_id else { return Ok(()) };
    let account: Option<(String, bool)> = conn
        .query_row("SELECT currency, archived_at IS NOT NULL FROM accounts WHERE id = ?1", params![account_id], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()
        .map_err(err)?;
    let (account_currency, archived) = account.ok_or("account_required")?;
    if archived {
        return Err("account_archived".into());
    }
    if input.date.as_str() > today {
        return Err("date_in_future".into());
    }
    let account_rate = rate_at(conn, &account_currency, &input.date)?;
    let in_account = if input.currency == account_currency {
        input.amount
    } else {
        (input.amount as f64 * rate_at(conn, &input.currency, &input.date)? / account_rate).round() as i64
    };
    if in_account <= 0 {
        return Err("repayment_amount_positive".into());
    }
    let trip_name: String = conn.query_row("SELECT name FROM trips WHERE id = ?1", params![trip_id], |r| r.get(0)).map_err(err)?;
    if !to_me {
        let payment = booking_transaction(conn, "expense", &input.date, &trip_name, account_id, in_account, line(in_account, other_trip_category(conn)?, Some(trip_id)))?;
        conn.execute("UPDATE trip_settlements SET payment_transaction_id = ?2 WHERE id = ?1", params![id, payment]).map_err(err)?;
        return Ok(());
    }
    let mut remaining = in_account;
    for payment in card_payments(conn, trip_id, &input.date)? {
        if remaining <= 0 {
            break;
        }
        if payment.left <= 0 {
            continue;
        }
        let (refund, received) = if payment.currency == account_currency {
            let take = payment.left.min(remaining);
            (take, take)
        } else {
            let line_rate = rate_at(conn, &payment.currency, &input.date)?;
            let left_in_account = (payment.left as f64 * line_rate / account_rate).round() as i64;
            if remaining >= left_in_account {
                (payment.left, left_in_account)
            } else {
                (((remaining as f64 * account_rate / line_rate).round() as i64).clamp(1, payment.left), remaining)
            }
        };
        if received <= 0 {
            continue;
        }
        let payouts = vec![RefundPayoutInput { account_id, amount: refund, received: Some(received) }];
        let refund_id = add_refund_in(conn, &RefundInput { transaction_id: payment.transaction_id, line_id: payment.line_id, date: input.date.clone(), payouts }, today)?;
        conn.execute("UPDATE refunds SET trip_settlement_id = ?2 WHERE id = ?1", params![refund_id, id]).map_err(err)?;
        remaining -= received;
    }
    if remaining > 0 {
        let excess = crate::refunds::excess_income(conn, &input.date, &trip_name, account_id, remaining)?;
        conn.execute("UPDATE trip_settlements SET excess_transaction_id = ?2 WHERE id = ?1", params![id, excess]).map_err(err)?;
    }
    Ok(())
}

pub(crate) fn unbook(conn: &Connection, id: i64) -> Res<()> {
    let (payment, excess): (Option<i64>, Option<i64>) = conn
        .query_row("SELECT payment_transaction_id, excess_transaction_id FROM trip_settlements WHERE id = ?1", params![id], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()
        .map_err(err)?
        .ok_or("repayment_not_found")?;
    conn.execute("DELETE FROM refunds WHERE trip_settlement_id = ?1", params![id]).map_err(err)?;
    conn.execute("UPDATE trip_settlements SET payment_transaction_id = NULL, excess_transaction_id = NULL WHERE id = ?1", params![id]).map_err(err)?;
    for transaction in [payment, excess].into_iter().flatten() {
        delete_with_refunds(conn, transaction).map_err(err)?;
    }
    Ok(())
}

pub(crate) fn insert_repayment(conn: &mut Connection, input: &RepaymentInput, today: &str) -> Res<i64> {
    let tx = conn.transaction().map_err(err)?;
    let (_, to_me) = check(&tx, input.trip_id, input)?;
    let rate = rate_at(&tx, &input.currency, &input.date)?;
    tx.execute(
        "INSERT INTO trip_settlements (trip_id, from_participant, to_participant, date, amount, currency, rate_to_base) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![input.trip_id, input.from_participant, input.to_participant, input.date, input.amount, input.currency, rate],
    )
    .map_err(err)?;
    let id = tx.last_insert_rowid();
    book(&tx, id, input.trip_id, input, to_me, today)?;
    tx.commit().map_err(err)?;
    Ok(id)
}

pub(crate) fn edit_repayment(conn: &mut Connection, id: i64, input: &RepaymentInput, today: &str) -> Res<()> {
    let tx = conn.transaction().map_err(err)?;
    let current: Option<(i64, String, String, f64)> = tx
        .query_row("SELECT trip_id, date, currency, rate_to_base FROM trip_settlements WHERE id = ?1", params![id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })
        .optional()
        .map_err(err)?;
    let (trip_id, old_date, old_currency, old_rate) = current.ok_or("repayment_not_found")?;
    let (_, to_me) = check(&tx, trip_id, input)?;
    unbook(&tx, id)?;
    let rate = if input.date == old_date && input.currency == old_currency { old_rate } else { rate_at(&tx, &input.currency, &input.date)? };
    tx.execute(
        "UPDATE trip_settlements SET from_participant = ?2, to_participant = ?3, date = ?4, amount = ?5, currency = ?6, rate_to_base = ?7 WHERE id = ?1",
        params![id, input.from_participant, input.to_participant, input.date, input.amount, input.currency, rate],
    )
    .map_err(err)?;
    book(&tx, id, trip_id, input, to_me, today)?;
    tx.commit().map_err(err)
}

pub(crate) fn remove_repayment(conn: &mut Connection, id: i64) -> Res<()> {
    let tx = conn.transaction().map_err(err)?;
    unbook(&tx, id)?;
    tx.execute("DELETE FROM trip_settlements WHERE id = ?1", params![id]).map_err(err)?;
    tx.commit().map_err(err)
}

pub(crate) fn transaction_locked(conn: &Connection, transaction_id: i64) -> Res<bool> {
    conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM trip_settlements WHERE payment_transaction_id = ?1 OR excess_transaction_id = ?1)
             OR EXISTS (SELECT 1 FROM refunds WHERE transaction_id = ?1 AND trip_settlement_id IS NOT NULL)",
        params![transaction_id],
        |r| r.get(0),
    )
    .map_err(err)
}

pub(crate) fn booked_transaction(conn: &Connection, transaction_id: i64) -> Res<bool> {
    conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM trip_settlements WHERE payment_transaction_id = ?1 OR excess_transaction_id = ?1)",
        params![transaction_id],
        |r| r.get(0),
    )
    .map_err(err)
}

pub(crate) fn line_has_repayment(conn: &Connection, line_id: i64) -> Res<bool> {
    conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM refund_lines x JOIN refunds r ON r.id = x.refund_id WHERE x.line_id = ?1 AND r.trip_settlement_id IS NOT NULL)",
        params![line_id],
        |r| r.get(0),
    )
    .map_err(err)
}

pub(crate) fn refund_locked(conn: &Connection, refund_id: i64) -> Res<bool> {
    conn.query_row("SELECT EXISTS (SELECT 1 FROM refunds WHERE id = ?1 AND trip_settlement_id IS NOT NULL)", params![refund_id], |r| r.get(0)).map_err(err)
}

#[tauri::command]
pub fn create_trip_repayment(state: State<Db>, input: RepaymentInput, today: String) -> Res<i64> {
    with_conn(&state, |conn| insert_repayment(conn, &input, &today))
}

#[tauri::command]
pub fn update_trip_repayment(state: State<Db>, id: i64, input: RepaymentInput, today: String) -> Res<()> {
    with_conn(&state, |conn| edit_repayment(conn, id, &input, &today))
}

#[tauri::command]
pub fn delete_trip_repayment(state: State<Db>, id: i64) -> Res<()> {
    with_conn(&state, |conn| remove_repayment(conn, id))
}

#[cfg(test)]
mod tests;
