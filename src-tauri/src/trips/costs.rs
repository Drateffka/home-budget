use crate::assets::valid_date;
use crate::commands::{Db, Res, err, with_conn};
use crate::db;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use tauri::State;

pub(crate) const LINKED_ROWS: &str = "
    SELECT l.id, t.id, t.date, t.description, l.category_id, c.name, a.currency,
           (CASE WHEN t.kind = 'income' THEN -1 ELSE 1 END) * (l.amount - COALESCE(r.refunded, 0)),
           (CASE WHEN t.kind = 'income' THEN -1 ELSE 1 END) * CAST(ROUND((l.amount - COALESCE(r.refunded, 0)) * t.rate_to_base) AS INTEGER) AS base_amount
    FROM transaction_lines l
    JOIN transactions t ON t.id = l.transaction_id
    JOIN accounts a ON a.id = t.account_id
    LEFT JOIN categories c ON c.id = l.category_id
    LEFT JOIN (SELECT rl.line_id, SUM(rl.amount) AS refunded FROM refund_lines rl JOIN refunds f ON f.id = rl.refund_id
               WHERE f.trip_settlement_id IS NULL GROUP BY rl.line_id) r ON r.line_id = l.id
    WHERE l.trip_id = ?1 AND t.kind IN ('income', 'expense') AND l.to_account_id IS NULL
      AND l.amount <> COALESCE(r.refunded, 0)
      AND t.id NOT IN (SELECT payment_transaction_id FROM trip_settlements WHERE payment_transaction_id IS NOT NULL)";

#[derive(Deserialize, Serialize, Debug, Clone, PartialEq)]
pub struct ShareInput {
    pub participant_id: i64,
    pub amount: Option<i64>,
}

#[derive(Deserialize, Debug, Clone)]
pub struct TripCostInput {
    pub trip_id: i64,
    pub date: String,
    #[serde(default)]
    pub description: String,
    pub category_id: Option<i64>,
    pub amount: i64,
    pub currency: String,
    #[serde(default)]
    pub paid_by: Option<i64>,
    #[serde(default)]
    pub split: Option<Vec<ShareInput>>,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct TripCost {
    pub(crate) kind: &'static str,
    pub(crate) id: i64,
    pub(crate) transaction_id: Option<i64>,
    pub(crate) date: String,
    pub(crate) description: String,
    pub(crate) category_id: Option<i64>,
    pub(crate) category_name: Option<String>,
    pub(crate) amount: i64,
    pub(crate) currency: String,
    pub(crate) base_amount: i64,
    pub(crate) paid_by: Option<i64>,
    pub(crate) shares: Vec<ShareInput>,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Participant {
    pub(crate) id: i64,
    pub(crate) name: String,
    pub(crate) is_me: bool,
}

pub(crate) fn participants(conn: &Connection, trip_id: i64) -> rusqlite::Result<Vec<Participant>> {
    conn.prepare("SELECT id, name, is_me = 1 FROM trip_participants WHERE trip_id = ?1 ORDER BY sort_order, id")?
        .query_map(params![trip_id], |r| Ok(Participant { id: r.get(0)?, name: r.get(1)?, is_me: r.get(2)? }))?
        .collect()
}

pub(crate) fn linked_total(conn: &Connection, trip_id: i64) -> rusqlite::Result<i64> {
    conn.query_row(&format!("SELECT COALESCE(SUM(base_amount), 0) FROM ({LINKED_ROWS})"), params![trip_id], |r| r.get(0))
}

fn shares_of(conn: &Connection, column: &str, id: i64) -> rusqlite::Result<Vec<ShareInput>> {
    conn.prepare(&format!(
        "SELECT s.participant_id, s.amount FROM trip_cost_shares s JOIN trip_participants p ON p.id = s.participant_id
         WHERE s.{column} = ?1 ORDER BY p.sort_order, p.id"
    ))?
    .query_map(params![id], |r| Ok(ShareInput { participant_id: r.get(0)?, amount: r.get(1)? }))?
    .collect()
}

pub(crate) fn trip_costs(conn: &Connection, trip_id: i64) -> rusqlite::Result<Vec<TripCost>> {
    let mut costs: Vec<TripCost> = conn
        .prepare(LINKED_ROWS)?
        .query_map(params![trip_id], |r| {
            Ok(TripCost {
                kind: "linked",
                id: r.get(0)?,
                transaction_id: Some(r.get(1)?),
                date: r.get(2)?,
                description: r.get(3)?,
                category_id: r.get(4)?,
                category_name: r.get(5)?,
                currency: r.get(6)?,
                amount: r.get(7)?,
                base_amount: r.get(8)?,
                paid_by: None,
                shares: Vec::new(),
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    for cost in costs.iter_mut() {
        cost.shares = shares_of(conn, "line_id", cost.id)?;
    }
    let mut outside: Vec<TripCost> = conn
        .prepare(
            "SELECT k.id, k.date, k.description, k.category_id, c.name, k.currency, k.amount, CAST(ROUND(k.amount * k.rate_to_base) AS INTEGER), k.paid_by
             FROM trip_costs k LEFT JOIN categories c ON c.id = k.category_id WHERE k.trip_id = ?1",
        )?
        .query_map(params![trip_id], |r| {
            Ok(TripCost {
                kind: "outside",
                id: r.get(0)?,
                transaction_id: None,
                date: r.get(1)?,
                description: r.get(2)?,
                category_id: r.get(3)?,
                category_name: r.get(4)?,
                currency: r.get(5)?,
                amount: r.get(6)?,
                base_amount: r.get(7)?,
                paid_by: r.get(8)?,
                shares: Vec::new(),
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    for cost in outside.iter_mut() {
        cost.shares = shares_of(conn, "trip_cost_id", cost.id)?;
    }
    costs.append(&mut outside);
    costs.sort_by(|a, b| a.date.cmp(&b.date).then_with(|| a.kind.cmp(b.kind)).then_with(|| a.id.cmp(&b.id)));
    Ok(costs)
}

pub(crate) fn checked_split(conn: &Connection, trip_id: i64, amount: i64, split: &Option<Vec<ShareInput>>) -> Res<Vec<ShareInput>> {
    let Some(split) = split else {
        return Ok(Vec::new());
    };
    if split.is_empty() {
        return Err("split_empty".into());
    }
    let people: Vec<i64> = participants(conn, trip_id).map_err(err)?.into_iter().map(|p| p.id).collect();
    let mut seen = Vec::new();
    for share in split {
        if !people.contains(&share.participant_id) || seen.contains(&share.participant_id) {
            return Err("invalid_participant".into());
        }
        seen.push(share.participant_id);
    }
    if split.iter().all(|share| share.amount.is_none()) {
        return Ok(if people.iter().all(|id| seen.contains(id)) { Vec::new() } else { split.clone() });
    }
    let amounts: Option<Vec<i64>> = split.iter().map(|share| share.amount).collect();
    match amounts {
        Some(amounts) if amounts.iter().all(|a| *a >= 0) && amounts.iter().sum::<i64>() == amount => Ok(split.clone()),
        _ => Err("split_sum_mismatch".into()),
    }
}

fn check_category(conn: &Connection, category_id: Option<i64>, current: Option<i64>) -> Res<i64> {
    let id = category_id.ok_or("trip_category_required")?;
    let found: Option<(String, bool)> = conn
        .query_row("SELECT scope, archived_at IS NOT NULL FROM categories WHERE id = ?1", params![id], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()
        .map_err(err)?;
    match found {
        Some((scope, archived)) if scope == "trip" && (!archived || current == Some(id)) => Ok(id),
        _ => Err("trip_category_required".into()),
    }
}

struct Checked {
    date: String,
    description: String,
    category_id: i64,
    currency: String,
    paid_by: Option<i64>,
    shares: Vec<ShareInput>,
}

fn check(conn: &Connection, trip_id: i64, input: &TripCostInput, current_category: Option<i64>) -> Res<Checked> {
    let date = input.date.trim().to_string();
    if !valid_date(&date) {
        return Err("invalid_date".into());
    }
    if input.amount <= 0 {
        return Err("trip_cost_amount_positive".into());
    }
    let category_id = check_category(conn, input.category_id, current_category)?;
    let currency_known: bool =
        conn.query_row("SELECT EXISTS (SELECT 1 FROM currencies WHERE code = ?1)", params![input.currency], |r| r.get(0)).map_err(err)?;
    if !currency_known {
        return Err("unknown_currency".into());
    }
    if let Some(payer) = input.paid_by {
        let known: bool = conn
            .query_row("SELECT EXISTS (SELECT 1 FROM trip_participants WHERE id = ?1 AND trip_id = ?2)", params![payer, trip_id], |r| r.get(0))
            .map_err(err)?;
        if !known {
            return Err("invalid_participant".into());
        }
    }
    let shares = checked_split(conn, trip_id, input.amount, &input.split)?;
    Ok(Checked { date, description: input.description.trim().to_string(), category_id, currency: input.currency.clone(), paid_by: input.paid_by, shares })
}

fn write_shares(conn: &Connection, cost_id: i64, shares: &[ShareInput]) -> Res<()> {
    conn.execute("DELETE FROM trip_cost_shares WHERE trip_cost_id = ?1", params![cost_id]).map_err(err)?;
    for share in shares {
        conn.execute(
            "INSERT INTO trip_cost_shares (trip_cost_id, participant_id, amount) VALUES (?1, ?2, ?3)",
            params![cost_id, share.participant_id, share.amount],
        )
        .map_err(err)?;
    }
    Ok(())
}

pub(crate) fn update_line_shares(conn: &Connection, line_id: i64, line: &crate::commands::LineInput, before: Option<(Option<i64>, i64)>) -> Res<()> {
    if let Some((old_trip, old_amount)) = before {
        if old_trip != line.trip_id {
            conn.execute("DELETE FROM trip_cost_shares WHERE line_id = ?1", params![line_id]).map_err(err)?;
        } else if old_amount != line.amount {
            conn.execute("UPDATE trip_cost_shares SET amount = NULL WHERE line_id = ?1", params![line_id]).map_err(err)?;
        }
    }
    if let (Some(trip_id), Some(split)) = (line.trip_id, &line.trip_shares) {
        let shares = checked_split(conn, trip_id, line.amount, split)?;
        conn.execute("DELETE FROM trip_cost_shares WHERE line_id = ?1", params![line_id]).map_err(err)?;
        for share in shares {
            conn.execute(
                "INSERT INTO trip_cost_shares (line_id, participant_id, amount) VALUES (?1, ?2, ?3)",
                params![line_id, share.participant_id, share.amount],
            )
            .map_err(err)?;
        }
    }
    Ok(())
}

fn rate_at(conn: &Connection, currency: &str, date: &str) -> Res<f64> {
    db::rate_to_base(conn, currency, date).map_err(err)?.ok_or_else(|| "missing_rate".into())
}

pub(crate) fn insert_cost(conn: &mut Connection, input: &TripCostInput) -> Res<i64> {
    let tx = conn.transaction().map_err(err)?;
    super::ensure_exists(&tx, input.trip_id)?;
    let cost = check(&tx, input.trip_id, input, None)?;
    let rate = rate_at(&tx, &cost.currency, &cost.date)?;
    tx.execute(
        "INSERT INTO trip_costs (trip_id, date, description, category_id, amount, currency, rate_to_base, paid_by) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![input.trip_id, cost.date, cost.description, cost.category_id, input.amount, cost.currency, rate, cost.paid_by],
    )
    .map_err(err)?;
    let id = tx.last_insert_rowid();
    write_shares(&tx, id, &cost.shares)?;
    tx.commit().map_err(err)?;
    Ok(id)
}

pub(crate) fn edit_cost(conn: &mut Connection, id: i64, input: &TripCostInput) -> Res<()> {
    let tx = conn.transaction().map_err(err)?;
    let current: Option<(i64, String, String, i64, f64)> = tx
        .query_row("SELECT trip_id, date, currency, category_id, rate_to_base FROM trip_costs WHERE id = ?1", params![id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
        })
        .optional()
        .map_err(err)?;
    let (trip_id, old_date, old_currency, old_category, old_rate) = current.ok_or("trip_cost_not_found")?;
    let cost = check(&tx, trip_id, input, Some(old_category))?;
    let rate = if cost.date == old_date && cost.currency == old_currency { old_rate } else { rate_at(&tx, &cost.currency, &cost.date)? };
    tx.execute(
        "UPDATE trip_costs SET date = ?2, description = ?3, category_id = ?4, amount = ?5, currency = ?6, rate_to_base = ?7, paid_by = ?8 WHERE id = ?1",
        params![id, cost.date, cost.description, cost.category_id, input.amount, cost.currency, rate, cost.paid_by],
    )
    .map_err(err)?;
    write_shares(&tx, id, &cost.shares)?;
    tx.commit().map_err(err)
}

pub(crate) fn remove_cost(conn: &Connection, id: i64) -> Res<()> {
    let deleted = conn.execute("DELETE FROM trip_costs WHERE id = ?1", params![id]).map_err(err)?;
    if deleted == 0 { Err("trip_cost_not_found".into()) } else { Ok(()) }
}

#[tauri::command]
pub fn create_trip_cost(state: State<Db>, input: TripCostInput) -> Res<i64> {
    with_conn(&state, |conn| insert_cost(conn, &input))
}

#[tauri::command]
pub fn update_trip_cost(state: State<Db>, id: i64, input: TripCostInput) -> Res<()> {
    with_conn(&state, |conn| edit_cost(conn, id, &input))
}

#[tauri::command]
pub fn delete_trip_cost(state: State<Db>, id: i64) -> Res<()> {
    with_conn(&state, |conn| remove_cost(conn, id))
}

#[cfg(test)]
mod tests;
