use crate::commands::{Db, Res, err, with_conn};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use tauri::State;

pub const CANDIDATE_DAYS_BEFORE: i64 = 14;

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Candidate {
    pub(crate) line_id: i64,
    pub(crate) transaction_id: i64,
    pub(crate) date: String,
    pub(crate) description: String,
    pub(crate) account_name: String,
    pub(crate) amount: i64,
    pub(crate) currency: String,
    pub(crate) category_id: Option<i64>,
    pub(crate) category_name: Option<String>,
}

#[derive(Deserialize, Debug, Clone)]
pub struct AttachInput {
    pub line_id: i64,
    pub category_id: Option<i64>,
}

pub(crate) fn candidates(conn: &Connection, trip_id: i64) -> Res<Vec<Candidate>> {
    let (start, end): (Option<String>, Option<String>) =
        conn.query_row("SELECT start_date, end_date FROM trips WHERE id = ?1", params![trip_id], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()
            .map_err(err)?
            .ok_or("trip_not_found")?;
    let first = start.clone().or_else(|| end.clone());
    let last = end.or(start);
    let mut stmt = conn
        .prepare(
            "SELECT l.id, t.id, t.date, t.description, a.name, l.amount, a.currency, l.category_id, c.name
             FROM transaction_lines l
             JOIN transactions t ON t.id = l.transaction_id
             JOIN accounts a ON a.id = t.account_id
             LEFT JOIN categories c ON c.id = l.category_id
             WHERE t.kind = 'expense' AND l.to_account_id IS NULL AND l.trip_id IS NULL AND l.asset_id IS NULL
               AND (?1 IS NULL OR t.date >= date(?1, ?3))
               AND (?2 IS NULL OR t.date <= ?2)
             ORDER BY t.date, t.id, l.id",
        )
        .map_err(err)?;
    let offset = format!("-{CANDIDATE_DAYS_BEFORE} days");
    let rows = stmt
        .query_map(params![first, last, offset], |r| {
            Ok(Candidate {
                line_id: r.get(0)?,
                transaction_id: r.get(1)?,
                date: r.get(2)?,
                description: r.get(3)?,
                account_name: r.get(4)?,
                amount: r.get(5)?,
                currency: r.get(6)?,
                category_id: r.get(7)?,
                category_name: r.get(8)?,
            })
        })
        .map_err(err)?;
    rows.collect::<rusqlite::Result<_>>().map_err(err)
}

fn category_scope(conn: &Connection, id: Option<i64>, kind: &str) -> Res<Option<String>> {
    let Some(id) = id else { return Ok(None) };
    conn.query_row(
        "SELECT scope FROM categories WHERE id = ?1 AND kind = ?2 AND archived_at IS NULL",
        params![id, kind],
        |r| r.get(0),
    )
    .optional()
    .map_err(err)
}

pub(crate) fn attach(conn: &mut Connection, trip_id: i64, lines: &[AttachInput]) -> Res<usize> {
    let tx = conn.transaction().map_err(err)?;
    super::ensure_exists(&tx, trip_id)?;
    for line in lines {
        let free: Option<bool> = tx
            .query_row(
                "SELECT l.trip_id IS NULL AND l.asset_id IS NULL AND l.to_account_id IS NULL AND t.kind = 'expense'
                 FROM transaction_lines l JOIN transactions t ON t.id = l.transaction_id WHERE l.id = ?1",
                params![line.line_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(err)?;
        match free {
            None => return Err("line_not_found".into()),
            Some(false) => return Err("line_not_attachable".into()),
            Some(true) => {}
        }
        if category_scope(&tx, line.category_id, "expense")?.as_deref() != Some("trip") {
            return Err("trip_category_required".into());
        }
        tx.execute(
            "UPDATE transaction_lines SET trip_id = ?2, category_id = ?3 WHERE id = ?1",
            params![line.line_id, trip_id, line.category_id],
        )
        .map_err(err)?;
    }
    tx.commit().map_err(err)?;
    Ok(lines.len())
}

pub(crate) fn detach(conn: &mut Connection, line_id: i64, category_id: Option<i64>) -> Res<()> {
    let tx = conn.transaction().map_err(err)?;
    let found: Option<(String, bool, i64)> = tx
        .query_row(
            "SELECT t.kind, l.trip_id IS NOT NULL, t.id FROM transaction_lines l JOIN transactions t ON t.id = l.transaction_id WHERE l.id = ?1",
            params![line_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .map_err(err)?;
    let (kind, transaction_id) = match found {
        Some((kind, true, transaction_id)) => (kind, transaction_id),
        _ => return Err("line_not_found".into()),
    };
    if super::settlement::line_has_repayment(&tx, line_id)? || super::settlement::booked_transaction(&tx, transaction_id)? {
        return Err("repayment_locked".into());
    }
    if category_scope(&tx, category_id, &kind)?.as_deref() != Some("general") {
        return Err("category_required".into());
    }
    tx.execute("DELETE FROM trip_cost_shares WHERE line_id = ?1", params![line_id]).map_err(err)?;
    tx.execute("UPDATE transaction_lines SET trip_id = NULL, category_id = ?2 WHERE id = ?1", params![line_id, category_id]).map_err(err)?;
    tx.commit().map_err(err)
}

#[tauri::command]
pub fn trip_candidates(state: State<Db>, trip_id: i64) -> Res<Vec<Candidate>> {
    with_conn(&state, |conn| candidates(conn, trip_id))
}

#[tauri::command]
pub fn attach_trip_lines(state: State<Db>, trip_id: i64, lines: Vec<AttachInput>) -> Res<usize> {
    with_conn(&state, |conn| attach(conn, trip_id, &lines))
}

#[tauri::command]
pub fn detach_trip_line(state: State<Db>, line_id: i64, category_id: Option<i64>) -> Res<()> {
    with_conn(&state, |conn| detach(conn, line_id, category_id))
}

#[cfg(test)]
mod tests;
