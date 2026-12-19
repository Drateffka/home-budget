use crate::commands::{Res, err};
use rusqlite::{Connection, OptionalExtension, params};

pub const CONTENT: &str = "json_array(batch_id, bank, account_id, account_number, counted, row_key, booking_date, transaction_date, amount, currency,
     counterparty, counterparty_number, title, raw, status)";

#[derive(Debug, Default)]
pub struct RowLinks(Vec<RowLink>);

#[derive(Debug)]
struct RowLink {
    id: i64,
    transaction_id: Option<i64>,
    refund_id: Option<i64>,
    content: String,
}

impl RowLinks {
    pub fn of_transaction(conn: &Connection, id: i64) -> Res<RowLinks> {
        RowLinks::read(conn, "transaction_id = ?1 OR refund_id IN (SELECT id FROM refunds WHERE transaction_id = ?1)", id)
    }

    pub fn of_account(conn: &Connection, account_id: i64) -> Res<RowLinks> {
        RowLinks::read(
            conn,
            "transaction_id IN (SELECT id FROM transactions WHERE account_id = ?1 OR to_account_id = ?1)
             OR refund_id IN (SELECT r.id FROM refunds r JOIN transactions t ON t.id = r.transaction_id WHERE t.account_id = ?1 OR t.to_account_id = ?1)",
            account_id,
        )
    }

    pub fn of_refund(conn: &Connection, id: i64) -> Res<RowLinks> {
        RowLinks::read(conn, "refund_id = ?1", id)
    }

    fn read(conn: &Connection, condition: &str, id: i64) -> Res<RowLinks> {
        conn.prepare(&format!("SELECT id, transaction_id, refund_id, {CONTENT} FROM import_rows WHERE {condition}"))
            .and_then(|mut stmt| {
                stmt.query_map(params![id], |r| Ok(RowLink { id: r.get(0)?, transaction_id: r.get(1)?, refund_id: r.get(2)?, content: r.get(3)? }))?
                    .collect::<rusqlite::Result<_>>()
            })
            .map(RowLinks)
            .map_err(err)
    }

    pub fn ensure_unchanged(&self, conn: &Connection) -> Res<()> {
        for link in &self.0 {
            let unlinked: Option<String> = conn
                .query_row(
                    &format!("SELECT {CONTENT} FROM import_rows WHERE id = ?1 AND transaction_id IS NULL AND refund_id IS NULL"),
                    params![link.id],
                    |r| r.get(0),
                )
                .optional()
                .map_err(err)?;
            if unlinked.as_ref() != Some(&link.content) {
                return Err("import_undo_conflict".into());
            }
        }
        Ok(())
    }

    pub fn restore(&self, conn: &Connection) -> Res<()> {
        for link in &self.0 {
            conn.execute(
                "UPDATE import_rows SET transaction_id = ?2, refund_id = ?3 WHERE id = ?1",
                params![link.id, link.transaction_id, link.refund_id],
            )
            .map_err(err)?;
        }
        Ok(())
    }
}
