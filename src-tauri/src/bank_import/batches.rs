use super::Bank;
use super::conversions;
use super::opening::{self, UndoneImport};
use crate::commands::{Db, Res, delete_with_refunds, ensure_not_system_booking, err};
use rusqlite::{Connection, ErrorCode, OptionalExtension, params};
use serde::Serialize;

#[derive(Serialize, Debug, PartialEq)]
pub struct BatchView {
    pub id: i64,
    pub date: String,
    pub bank: Bank,
    pub files: Vec<String>,
    pub created: i64,
    pub can_undo: bool,
}

pub fn list(conn: &Connection) -> Res<Vec<BatchView>> {
    let mut stmt = conn
        .prepare(
            "SELECT b.id, date(b.created_at, 'localtime'), b.bank, b.files, COALESCE(t.created, 0), b.id = (SELECT MAX(id) FROM import_batches)
             FROM import_batches b
             LEFT JOIN (SELECT import_batch_id, COUNT(*) AS created FROM transactions GROUP BY import_batch_id) t ON t.import_batch_id = b.id
             ORDER BY b.id DESC",
        )
        .map_err(err)?;
    let mut rows = stmt.query([]).map_err(err)?;
    let mut batches = Vec::new();
    while let Some(row) = rows.next().map_err(err)? {
        let files: String = row.get(3).map_err(err)?;
        batches.push(BatchView {
            id: row.get(0).map_err(err)?,
            date: row.get(1).map_err(err)?,
            bank: Bank::from_code(&row.get::<_, String>(2).map_err(err)?)?,
            files: serde_json::from_str(&files).map_err(|_| "bank_data_unreadable")?,
            created: row.get(4).map_err(err)?,
            can_undo: row.get(5).map_err(err)?,
        });
    }
    Ok(batches)
}

pub fn undo_import(db: &Db, id: i64) -> Res<UndoneImport> {
    let mut active = db.active.lock().map_err(err)?;
    let active = active.as_mut().ok_or("no_profile")?;
    let mut sessions = db.import.lock().map_err(err)?;
    let mut undo = db.undo.lock().map_err(err)?;
    let undone = remove_batch(&mut active.conn, id)?;
    undo.clear();
    sessions.clear();
    Ok(undone)
}

pub(crate) fn remove_batch(conn: &mut Connection, id: i64) -> Res<UndoneImport> {
    let tx = conn.transaction().map_err(err)?;
    let latest: Option<i64> = tx.query_row("SELECT MAX(id) FROM import_batches", [], |r| r.get(0)).map_err(err)?;
    if latest != Some(id) {
        return Err("import_not_latest".into());
    }
    ensure_no_other_refunds(&tx, id)?;
    let transactions: Vec<i64> = tx
        .prepare("SELECT id FROM transactions WHERE import_batch_id = ?1 ORDER BY id")
        .and_then(|mut stmt| stmt.query_map(params![id], |r| r.get(0))?.collect())
        .map_err(err)?;
    for transaction_id in &transactions {
        ensure_not_system_booking(&tx, *transaction_id)?;
    }
    let excess: Vec<i64> = tx
        .prepare(
            "SELECT excess_transaction_id FROM refunds WHERE excess_transaction_id IS NOT NULL
               AND id IN (SELECT refund_id FROM import_rows WHERE batch_id = ?1 AND status = 'refund')",
        )
        .and_then(|mut stmt| stmt.query_map(params![id], |r| r.get(0))?.collect())
        .map_err(err)?;
    tx.execute("DELETE FROM refunds WHERE id IN (SELECT refund_id FROM import_rows WHERE batch_id = ?1 AND status = 'refund')", params![id])
        .map_err(undo_error)?;
    for transaction_id in excess {
        tx.execute("DELETE FROM transactions WHERE id = ?1", params![transaction_id]).map_err(undo_error)?;
    }
    for transaction_id in transactions {
        delete_with_refunds(&tx, transaction_id).map_err(undo_error)?;
    }
    conversions::undo(&tx, id)?;
    let undone = opening::undo(&tx, id)?;
    tx.execute("DELETE FROM import_rows WHERE batch_id = ?1", params![id]).map_err(undo_error)?;
    tx.execute("DELETE FROM import_batches WHERE id = ?1", params![id]).map_err(undo_error)?;
    tx.commit().map_err(undo_error)?;
    Ok(undone)
}

fn ensure_no_other_refunds(conn: &Connection, id: i64) -> Res<()> {
    let purchase: Option<(String, String)> = conn
        .query_row(
            "SELECT t.date, t.description FROM transactions t JOIN refunds r ON r.transaction_id = t.id
             WHERE t.import_batch_id = ?1
               AND NOT EXISTS (SELECT 1 FROM import_rows i WHERE i.refund_id = r.id AND i.batch_id = ?1 AND i.status = 'refund')
             ORDER BY t.date, t.id LIMIT 1",
            params![id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(err)?;
    match purchase {
        Some((date, description)) => Err(format!("import_undo_refund|{date}|{description}")),
        None => Ok(()),
    }
}

pub(super) fn undo_error(error: rusqlite::Error) -> String {
    if error.sqlite_error_code() == Some(ErrorCode::ConstraintViolation) { "import_undo_blocked".into() } else { err(error) }
}
