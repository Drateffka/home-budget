use crate::commands::{Db, Deleted, Res, delete_with_undo, deleted_rows, err, with_conn, with_db};
use rusqlite::types::Value;
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use tauri::State;

const DEFAULTS_PL: &[&str] = &["Mieszkanie", "Dom", "Bliźniak", "Działka"];
const DEFAULTS_EN: &[&str] = &["Apartment", "House", "Semi-detached house", "Plot"];

#[derive(Serialize, Debug)]
pub struct PropertyType {
    id: i64,
    name: String,
    sort_order: i64,
    usage: i64,
}

pub fn localize_defaults(conn: &Connection, locale: &str) -> rusqlite::Result<()> {
    let used: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM assets WHERE property_type_id IS NOT NULL)", [], |r| r.get(0))?;
    if used {
        return Ok(());
    }
    conn.execute("DELETE FROM property_types", [])?;
    let names = if locale == "en" { DEFAULTS_EN } else { DEFAULTS_PL };
    for (index, name) in names.iter().enumerate() {
        conn.execute("INSERT INTO property_types (id, name, sort_order) VALUES (?1, ?2, ?1)", params![index as i64 + 1, name])?;
    }
    Ok(())
}

pub(crate) fn default_type(conn: &Connection) -> rusqlite::Result<Option<i64>> {
    conn.query_row("SELECT id FROM property_types ORDER BY sort_order, id LIMIT 1", [], |r| r.get(0)).optional()
}

pub(crate) fn type_exists(conn: &Connection, id: i64) -> rusqlite::Result<bool> {
    conn.query_row("SELECT EXISTS (SELECT 1 FROM property_types WHERE id = ?1)", params![id], |r| r.get(0))
}

fn query_types(conn: &Connection) -> rusqlite::Result<Vec<PropertyType>> {
    let mut stmt = conn.prepare(
        "SELECT t.id, t.name, t.sort_order, (SELECT COUNT(*) FROM assets a WHERE a.property_type_id = t.id)
         FROM property_types t ORDER BY t.sort_order, t.id",
    )?;
    let rows = stmt.query_map([], |r| Ok(PropertyType { id: r.get(0)?, name: r.get(1)?, sort_order: r.get(2)?, usage: r.get(3)? }))?;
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
        return Err("property_type_name_taken".into());
    }
    Ok(name.to_string())
}

fn create_type(conn: &Connection, name: &str) -> Res<i64> {
    let name = checked_name(conn, None, name)?;
    conn.execute(
        "INSERT INTO property_types (name, sort_order) VALUES (?1, (SELECT COALESCE(MAX(sort_order), 0) + 1 FROM property_types))",
        params![name],
    )
    .map_err(err)?;
    Ok(conn.last_insert_rowid())
}

fn rename_type(conn: &Connection, id: i64, name: &str) -> Res<()> {
    let name = checked_name(conn, Some(id), name)?;
    let changed = conn.execute("UPDATE property_types SET name = ?2 WHERE id = ?1", params![id, name]).map_err(err)?;
    if changed == 0 {
        return Err("not_found".into());
    }
    Ok(())
}

fn remove_type(conn: &mut Connection, id: i64) -> Res<Deleted> {
    let (name, sort_order, usage): (String, i64, i64) = conn
        .query_row(
            "SELECT name, sort_order, (SELECT COUNT(*) FROM assets WHERE property_type_id = ?1) FROM property_types WHERE id = ?1",
            params![id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .map_err(err)?
        .ok_or("not_found")?;
    if usage > 0 {
        return Err("property_type_in_use".into());
    }
    conn.execute("DELETE FROM property_types WHERE id = ?1", params![id]).map_err(err)?;
    let row = vec![Value::Integer(id), Value::Text(name), Value::Integer(sort_order)];
    Ok(deleted_rows("property_type", "property_types", &["id", "name", "sort_order"], vec![row]))
}

#[tauri::command]
pub fn list_property_types(state: State<Db>) -> Res<Vec<PropertyType>> {
    with_db(&state, |conn| query_types(conn))
}

#[tauri::command]
pub fn create_property_type(state: State<Db>, name: String) -> Res<i64> {
    with_conn(&state, |conn| create_type(conn, &name))
}

#[tauri::command]
pub fn rename_property_type(state: State<Db>, id: i64, name: String) -> Res<()> {
    with_conn(&state, |conn| rename_type(conn, id, &name))
}

#[tauri::command]
pub fn delete_property_type(state: State<Db>, id: i64) -> Res<u64> {
    delete_with_undo(&state, |conn| remove_type(conn, id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    fn names(conn: &Connection) -> Vec<String> {
        query_types(conn).unwrap().into_iter().map(|t| t.name).collect()
    }

    fn insert_property(conn: &Connection, name: &str, kind: &str, role: &str, type_id: Option<i64>) -> i64 {
        conn.execute(
            "INSERT INTO assets (kind, role, name, currency, property_type_id) VALUES (?1, ?2, ?3, 'PLN', ?4)",
            params![kind, role, name, type_id],
        )
        .unwrap();
        conn.last_insert_rowid()
    }

    #[test]
    fn a_new_profile_gets_the_defaults_in_its_language() {
        let conn = db::open(std::path::Path::new(":memory:")).unwrap();
        assert_eq!(names(&conn), vec!["Mieszkanie", "Dom", "Bliźniak", "Działka"]);
        db::seed_categories(&conn, "en").unwrap();
        assert_eq!(names(&conn), vec!["Apartment", "House", "Semi-detached house", "Plot"]);
        db::seed_categories(&conn, "pl").unwrap();
        assert_eq!(names(&conn), vec!["Apartment", "House", "Semi-detached house", "Plot"]);
    }

    #[test]
    fn the_migration_gives_existing_properties_the_first_type_in_the_profile_language() {
        let conn = Connection::open_in_memory().unwrap();
        for sql in [
            include_str!("../migrations/0001_initial.sql"),
            include_str!("../migrations/0002_recurring_occurrences.sql"),
            include_str!("../migrations/0003_profile_photo.sql"),
            include_str!("../migrations/0004_bill_skips.sql"),
            include_str!("../migrations/0005_asset_disposal.sql"),
            include_str!("../migrations/0006_bill_payment_overrides.sql"),
        ] {
            conn.execute_batch(sql).unwrap();
        }
        conn.execute_batch(
            "PRAGMA user_version = 6;
             INSERT INTO currencies (code, name, is_base) VALUES ('PLN', 'zloty', 1);
             INSERT INTO settings (key, value) VALUES ('locale', 'en');
             INSERT INTO assets (id, kind, role, name, currency) VALUES
                (1, 'real_estate', 'rental', 'Flat', 'PLN'),
                (2, 'other', 'own_use', 'Garage', 'PLN'),
                (3, 'vehicle', 'vehicle', 'Car', 'PLN');
             INSERT INTO assets (id, kind, role, name, currency, archived_at, disposal) VALUES (4, 'real_estate', 'rental', 'Sold', 'PLN', '2026-01-01', 'sold');",
        )
        .unwrap();
        db::migrate(&conn).unwrap();
        let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert_eq!(version, db::schema_version());
        assert_eq!(names(&conn), vec!["Apartment", "House", "Semi-detached house", "Plot"]);
        let types: Vec<(i64, Option<i64>)> = conn
            .prepare("SELECT id, property_type_id FROM assets ORDER BY id")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        assert_eq!(types, vec![(1, Some(1)), (2, Some(1)), (3, None), (4, Some(1))]);
        db::seed_categories(&conn, "pl").unwrap();
        assert_eq!(names(&conn)[0], "Apartment");
    }

    #[test]
    fn the_migration_uses_polish_without_a_locale() {
        let conn = db::open(std::path::Path::new(":memory:")).unwrap();
        assert_eq!(names(&conn)[3], "Działka");
    }

    #[test]
    fn types_are_added_renamed_and_unused_ones_removed() {
        let mut conn = db::open(std::path::Path::new(":memory:")).unwrap();
        let id = create_type(&conn, "  Lokal usługowy ").unwrap();
        assert_eq!(names(&conn).last().map(String::as_str), Some("Lokal usługowy"));
        assert_eq!(create_type(&conn, "dom").unwrap_err(), "property_type_name_taken");
        assert_eq!(create_type(&conn, " ").unwrap_err(), "name_required");
        rename_type(&conn, id, "Lokal").unwrap();
        rename_type(&conn, id, "lokal").unwrap();
        assert_eq!(rename_type(&conn, id, "Dom").unwrap_err(), "property_type_name_taken");
        assert_eq!(rename_type(&conn, 99, "X").unwrap_err(), "not_found");
        insert_property(&conn, "Shop", "real_estate", "rental", Some(id));
        assert_eq!(query_types(&conn).unwrap().into_iter().find(|t| t.id == id).unwrap().usage, 1);
        assert_eq!(remove_type(&mut conn, id).unwrap_err(), "property_type_in_use");
        remove_type(&mut conn, 4).unwrap();
        assert_eq!(names(&conn), vec!["Mieszkanie", "Dom", "Bliźniak", "lokal"]);
        assert_eq!(remove_type(&mut conn, 4).unwrap_err(), "not_found");
    }
}
