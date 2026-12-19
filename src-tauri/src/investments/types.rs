use crate::commands::{Db, Deleted, Res, delete_with_undo, deleted_rows, err, with_conn, with_db};
use rusqlite::types::Value;
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use tauri::State;

#[derive(Serialize, Debug)]
pub struct InvestmentType {
    pub(crate) id: i64,
    pub(crate) name: String,
    pub(crate) sort_order: i64,
    pub(crate) usage: i64,
}

pub(crate) fn query_types(conn: &Connection) -> rusqlite::Result<Vec<InvestmentType>> {
    let mut stmt = conn.prepare(
        "SELECT t.id, t.name, t.sort_order, (SELECT COUNT(*) FROM assets a WHERE a.investment_type_id = t.id)
         FROM investment_types t ORDER BY t.sort_order, t.id",
    )?;
    let rows = stmt.query_map([], |r| Ok(InvestmentType { id: r.get(0)?, name: r.get(1)?, sort_order: r.get(2)?, usage: r.get(3)? }))?;
    rows.collect()
}

fn checked_name(conn: &Connection, id: Option<i64>, name: &str) -> Res<String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("name_required".into());
    }
    let wanted = name.to_lowercase();
    let taken = query_types(conn).map_err(err)?.into_iter().any(|t| Some(t.id) != id && t.name.trim().to_lowercase() == wanted);
    if taken {
        return Err("investment_type_name_taken".into());
    }
    Ok(name.to_string())
}

pub(crate) fn save_type(conn: &Connection, id: Option<i64>, name: &str) -> Res<i64> {
    let name = checked_name(conn, id, name)?;
    match id {
        Some(id) => {
            let changed = conn.execute("UPDATE investment_types SET name = ?2 WHERE id = ?1", params![id, name]).map_err(err)?;
            if changed == 0 {
                return Err("not_found".into());
            }
            Ok(id)
        }
        None => {
            conn.execute(
                "INSERT INTO investment_types (name, sort_order) VALUES (?1, (SELECT COALESCE(MAX(sort_order), 0) + 1 FROM investment_types))",
                params![name],
            )
            .map_err(err)?;
            Ok(conn.last_insert_rowid())
        }
    }
}

pub(crate) fn remove_type(conn: &mut Connection, id: i64) -> Res<Deleted> {
    let (name, sort_order, usage): (String, i64, i64) = conn
        .query_row(
            "SELECT name, sort_order, (SELECT COUNT(*) FROM assets WHERE investment_type_id = ?1) FROM investment_types WHERE id = ?1",
            params![id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .map_err(err)?
        .ok_or("not_found")?;
    if usage > 0 {
        return Err("investment_type_in_use".into());
    }
    conn.execute("DELETE FROM investment_types WHERE id = ?1", params![id]).map_err(err)?;
    let row = vec![Value::Integer(id), Value::Text(name), Value::Integer(sort_order)];
    Ok(deleted_rows("investment_type", "investment_types", &["id", "name", "sort_order"], vec![row]))
}

pub(crate) fn reorder_types(conn: &mut Connection, ids: &[i64]) -> Res<()> {
    let known: Vec<i64> = query_types(conn).map_err(err)?.into_iter().map(|t| t.id).collect();
    let mut sorted = ids.to_vec();
    sorted.sort();
    let mut expected = known.clone();
    expected.sort();
    if sorted != expected {
        return Err("not_found".into());
    }
    let tx = conn.transaction().map_err(err)?;
    for (index, id) in ids.iter().enumerate() {
        tx.execute("UPDATE investment_types SET sort_order = ?2 WHERE id = ?1", params![id, index as i64 + 1]).map_err(err)?;
    }
    tx.commit().map_err(err)
}

#[tauri::command]
pub fn list_investment_types(state: State<Db>) -> Res<Vec<InvestmentType>> {
    with_db(&state, |conn| query_types(conn))
}

#[tauri::command]
pub fn save_investment_type(state: State<Db>, id: Option<i64>, name: String) -> Res<i64> {
    with_conn(&state, |conn| save_type(conn, id, &name))
}

#[tauri::command]
pub fn delete_investment_type(state: State<Db>, id: i64) -> Res<u64> {
    delete_with_undo(&state, |conn| remove_type(conn, id))
}

#[tauri::command]
pub fn reorder_investment_types(state: State<Db>, ids: Vec<i64>) -> Res<()> {
    with_conn(&state, |conn| reorder_types(conn, &ids))
}
