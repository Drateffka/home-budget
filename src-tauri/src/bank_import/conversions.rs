use super::batches::undo_error;
use crate::commands::{Res, TransactionInput, err, save_transaction_in};
use crate::dates;
use rusqlite::types::Value;
use rusqlite::{Connection, OptionalExtension, params, params_from_iter};
use serde_json::{Map, Value as Json};
use std::collections::HashSet;

pub const LINKED: &str = "import_expense_linked";

const HAS_LINKS: &str = "(SELECT COUNT(*) FROM transaction_lines l WHERE l.transaction_id = t.id) <> 1
    OR EXISTS (SELECT 1 FROM transaction_lines l LEFT JOIN categories c ON c.id = l.category_id
               WHERE l.transaction_id = t.id
                 AND (l.asset_id IS NOT NULL OR l.to_account_id IS NOT NULL OR l.increases_asset_value <> 0 OR l.goal_id IS NOT NULL
                      OR l.trip_id IS NOT NULL OR l.fuel_litres IS NOT NULL OR l.odometer_km IS NOT NULL OR l.full_tank IS NOT NULL
                      OR COALESCE(c.scope, 'general') <> 'general'
                      OR EXISTS (SELECT 1 FROM trip_cost_shares s WHERE s.line_id = l.id)))
    OR EXISTS (SELECT 1 FROM refunds r WHERE t.id IN (r.transaction_id, r.excess_transaction_id))
    OR EXISTS (SELECT 1 FROM trip_settlements s WHERE t.id IN (s.payment_transaction_id, s.excess_transaction_id))
    OR t.recurring_id IS NOT NULL
    OR EXISTS (SELECT 1 FROM recurring_occurrences o WHERE o.transaction_id = t.id)
    OR EXISTS (SELECT 1 FROM assets s WHERE t.id IN (s.purchase_transaction_id, s.sale_transaction_id))
    OR EXISTS (SELECT 1 FROM bill_payment_overrides b WHERE b.transaction_id = t.id)
    OR a.type IN ('loan', 'investment')";

pub struct Expense {
    pub id: i64,
    pub account_id: i64,
    pub currency: String,
    pub date: String,
    pub day: i64,
    pub description: String,
    pub amount: i64,
    pub has_bank_data: bool,
    pub linked: bool,
}

pub fn load(conn: &Connection, cards: &HashSet<i64>, from: &str, until: &str) -> Res<Vec<Expense>> {
    let sql = format!(
        "SELECT t.id, t.account_id, a.currency, t.date, t.description, t.amount,
                EXISTS (SELECT 1 FROM import_rows i WHERE i.transaction_id = t.id), {HAS_LINKS}
         FROM transactions t JOIN accounts a ON a.id = t.account_id
         WHERE t.kind = 'expense' AND t.date BETWEEN ?1 AND ?2 AND t.amount > 0
         ORDER BY t.date, t.id"
    );
    let mut stmt = conn.prepare(&sql).map_err(err)?;
    let found = stmt
        .query_map(params![from, until], |r| {
            let date: String = r.get(3)?;
            Ok(Expense {
                id: r.get(0)?,
                account_id: r.get(1)?,
                currency: r.get(2)?,
                day: dates::day_number(&date),
                date,
                description: r.get(4)?,
                amount: r.get(5)?,
                has_bank_data: r.get(6)?,
                linked: r.get(7)?,
            })
        })
        .and_then(|rows| rows.collect::<rusqlite::Result<Vec<_>>>())
        .map_err(err)?;
    Ok(found.into_iter().filter(|expense| !cards.contains(&expense.account_id)).collect())
}

pub fn convert(conn: &Connection, batch_id: i64, transaction_id: i64, card_account_id: i64, amount: i64) -> Res<()> {
    let sql = format!(
        "SELECT t.date, t.description, t.account_id, {HAS_LINKS}
         FROM transactions t JOIN accounts a ON a.id = t.account_id
         WHERE t.id = ?1 AND t.kind = 'expense' AND t.amount = ?2"
    );
    let found: Option<(String, String, i64, bool)> =
        conn.query_row(&sql, params![transaction_id, amount], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))).optional().map_err(err)?;
    let Some((date, description, account_id, linked)) = found else { return Err("import_match_unavailable".into()) };
    if linked {
        return Err(LINKED.into());
    }
    let snapshot = Json::Object(Map::from_iter([
        ("transaction".to_string(), Json::Array(rows(conn, "SELECT * FROM transactions WHERE id = ?1", transaction_id)?)),
        ("lines".to_string(), Json::Array(rows(conn, "SELECT * FROM transaction_lines WHERE transaction_id = ?1 ORDER BY id", transaction_id)?)),
    ]));
    let input = TransactionInput {
        kind: "transfer".into(),
        date,
        description,
        account_id,
        to_account_id: Some(card_account_id),
        amount,
        amount_to: Some(amount),
        lines: Vec::new(),
    };
    save_transaction_in(conn, Some(transaction_id), &input)?;
    let mut converted = stored(conn, batch_id)?;
    converted.push(snapshot);
    conn.execute("UPDATE import_batches SET converted_expenses = ?2 WHERE id = ?1", params![batch_id, Json::Array(converted).to_string()])
        .map_err(err)?;
    Ok(())
}

pub fn undo(conn: &Connection, batch_id: i64) -> Res<()> {
    for snapshot in stored(conn, batch_id)?.iter().rev() {
        let [Json::Object(transaction)] = &snapshot["transaction"].as_array().ok_or(BROKEN)?[..] else { return Err(BROKEN.into()) };
        let id = transaction.get("id").and_then(Json::as_i64).ok_or(BROKEN)?;
        let exists: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM transactions WHERE id = ?1)", params![id], |r| r.get(0)).map_err(err)?;
        if exists {
            let columns: Vec<&String> = transaction.keys().filter(|column| *column != "id").collect();
            let set: Vec<String> = columns.iter().enumerate().map(|(index, column)| format!("\"{column}\" = ?{}", index + 2)).collect();
            let mut values = vec![Value::Integer(id)];
            values.extend(columns.iter().map(|column| sql_value(&transaction[*column])));
            conn.execute(&format!("UPDATE transactions SET {} WHERE id = ?1", set.join(", ")), params_from_iter(values)).map_err(undo_error)?;
        } else {
            insert(conn, "transactions", transaction)?;
        }
        conn.execute("DELETE FROM transaction_lines WHERE transaction_id = ?1", params![id]).map_err(undo_error)?;
        for line in snapshot["lines"].as_array().ok_or(BROKEN)? {
            let mut line = line.as_object().ok_or(BROKEN)?.clone();
            let line_id = line.get("id").and_then(Json::as_i64).ok_or(BROKEN)?;
            let taken: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM transaction_lines WHERE id = ?1)", params![line_id], |r| r.get(0)).map_err(err)?;
            if taken {
                line.remove("id");
            }
            insert(conn, "transaction_lines", &line)?;
        }
    }
    Ok(())
}

const BROKEN: &str = "import_undo_blocked";

fn stored(conn: &Connection, batch_id: i64) -> Res<Vec<Json>> {
    let text: String =
        conn.query_row("SELECT converted_expenses FROM import_batches WHERE id = ?1", params![batch_id], |r| r.get(0)).map_err(err)?;
    match serde_json::from_str(&text).map_err(err)? {
        Json::Array(items) => Ok(items),
        _ => Err(BROKEN.into()),
    }
}

fn rows(conn: &Connection, sql: &str, id: i64) -> Res<Vec<Json>> {
    let mut stmt = conn.prepare(sql).map_err(err)?;
    let columns: Vec<String> = stmt.column_names().map(|column| column.to_string()).collect();
    stmt.query_map(params![id], |r| {
        let mut row = Map::new();
        for (index, column) in columns.iter().enumerate() {
            row.insert(column.clone(), json_value(r.get(index)?));
        }
        Ok(Json::Object(row))
    })
    .and_then(|rows| rows.collect())
    .map_err(err)
}

fn insert(conn: &Connection, table: &str, row: &Map<String, Json>) -> Res<()> {
    let columns: Vec<String> = row.keys().map(|column| format!("\"{column}\"")).collect();
    let sql = format!("INSERT INTO {table} ({}) VALUES ({})", columns.join(", "), vec!["?"; columns.len()].join(", "));
    conn.execute(&sql, params_from_iter(row.values().map(sql_value))).map_err(undo_error)?;
    Ok(())
}

fn json_value(value: Value) -> Json {
    match value {
        Value::Null | Value::Blob(_) => Json::Null,
        Value::Integer(number) => Json::from(number),
        Value::Real(number) => Json::from(number),
        Value::Text(text) => Json::String(text),
    }
}

fn sql_value(value: &Json) -> Value {
    match value {
        Json::Number(number) if number.is_i64() => Value::Integer(number.as_i64().unwrap_or_default()),
        Json::Number(number) => Value::Real(number.as_f64().unwrap_or_default()),
        Json::String(text) => Value::Text(text.clone()),
        Json::Bool(flag) => Value::Integer(i64::from(*flag)),
        _ => Value::Null,
    }
}
