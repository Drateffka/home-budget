use crate::commands::{Db, Res, err, with_conn, with_db};
use crate::dates;
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use tauri::State;

const KINDS: &[&str] = &["real_estate", "vehicle", "precious_metal", "securities", "other"];
const ROLES: &[&str] = &["own_use", "rental", "vehicle"];

#[derive(Serialize, Debug)]
pub struct Asset {
    id: i64,
    kind: String,
    role: String,
    name: String,
    purchase_date: Option<String>,
    purchase_price: Option<i64>,
    currency: String,
    notes: String,
    archived: bool,
}

#[derive(Deserialize)]
pub struct AssetInput {
    kind: String,
    role: String,
    name: String,
    purchase_date: Option<String>,
    purchase_price: Option<i64>,
    currency: String,
    notes: String,
}

fn query_assets(conn: &Connection, include_archived: bool) -> rusqlite::Result<Vec<Asset>> {
    let mut stmt = conn.prepare(
        "SELECT id, kind, role, name, purchase_date, purchase_price, currency, notes, archived_at IS NOT NULL
         FROM assets WHERE ?1 OR archived_at IS NULL ORDER BY archived_at IS NOT NULL, name, id",
    )?;
    let rows = stmt.query_map(params![include_archived], |r| {
        Ok(Asset {
            id: r.get(0)?,
            kind: r.get(1)?,
            role: r.get(2)?,
            name: r.get(3)?,
            purchase_date: r.get(4)?,
            purchase_price: r.get(5)?,
            currency: r.get(6)?,
            notes: r.get(7)?,
            archived: r.get(8)?,
        })
    })?;
    rows.collect()
}

fn valid_date(date: &str) -> bool {
    let bytes = date.as_bytes();
    let shape = bytes.len() == 10
        && bytes.iter().enumerate().all(|(i, b)| if i == 4 || i == 7 { *b == b'-' } else { b.is_ascii_digit() });
    if !shape {
        return false;
    }
    let (year, month, day) = dates::parse(date);
    year >= 1000 && (1..=12).contains(&month) && day >= 1 && day <= dates::days_in_month(year, month)
}

fn validate_asset(conn: &Connection, id: Option<i64>, input: &AssetInput) -> Res<()> {
    if input.name.trim().is_empty() {
        return Err("name_required".into());
    }
    if !KINDS.contains(&input.kind.as_str()) {
        return Err("invalid_asset_kind".into());
    }
    if !ROLES.contains(&input.role.as_str()) || (input.kind == "vehicle") != (input.role == "vehicle") {
        return Err("invalid_asset_role".into());
    }
    if input.purchase_date.as_deref().is_some_and(|date| !valid_date(date)) {
        return Err("invalid_date".into());
    }
    if input.purchase_price.is_some_and(|price| price < 0) {
        return Err("invalid_purchase_price".into());
    }
    let currency_known: bool = conn
        .query_row("SELECT EXISTS (SELECT 1 FROM currencies WHERE code = ?1)", params![input.currency], |r| r.get(0))
        .map_err(err)?;
    if !currency_known {
        return Err("unknown_currency".into());
    }
    let wanted = input.name.trim().to_lowercase();
    let mut stmt = conn.prepare("SELECT id, name FROM assets").map_err(err)?;
    let rows = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))).map_err(err)?;
    for row in rows {
        let (other_id, other_name) = row.map_err(err)?;
        if Some(other_id) != id && other_name.trim().to_lowercase() == wanted {
            return Err("asset_name_taken".into());
        }
    }
    Ok(())
}

fn blank_to_none(value: &Option<String>) -> Option<&str> {
    value.as_deref().map(str::trim).filter(|v| !v.is_empty())
}

fn write_asset(conn: &Connection, id: Option<i64>, input: &AssetInput) -> Res<i64> {
    let input = AssetInput {
        kind: input.kind.clone(),
        role: input.role.clone(),
        name: input.name.trim().to_string(),
        purchase_date: blank_to_none(&input.purchase_date).map(String::from),
        purchase_price: input.purchase_price,
        currency: input.currency.clone(),
        notes: input.notes.trim().to_string(),
    };
    validate_asset(conn, id, &input)?;
    let asset = &input;
    match id {
        Some(id) => {
            let changed = conn
                .execute(
                    "UPDATE assets SET kind = ?2, role = ?3, name = ?4, purchase_date = ?5, purchase_price = ?6, currency = ?7, notes = ?8
                     WHERE id = ?1",
                    params![id, asset.kind, asset.role, asset.name, asset.purchase_date, asset.purchase_price, asset.currency, asset.notes],
                )
                .map_err(err)?;
            if changed == 0 {
                return Err("not_found".into());
            }
            Ok(id)
        }
        None => {
            conn.execute(
                "INSERT INTO assets (kind, role, name, purchase_date, purchase_price, currency, notes) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![asset.kind, asset.role, asset.name, asset.purchase_date, asset.purchase_price, asset.currency, asset.notes],
            )
            .map_err(err)?;
            Ok(conn.last_insert_rowid())
        }
    }
}

fn archive_asset(conn: &Connection, id: i64, archived: bool) -> Res<()> {
    let changed = conn
        .execute(
            "UPDATE assets SET archived_at = CASE WHEN ?2 THEN COALESCE(archived_at, datetime('now')) ELSE NULL END WHERE id = ?1",
            params![id, archived],
        )
        .map_err(err)?;
    if changed == 0 {
        return Err("not_found".into());
    }
    Ok(())
}

#[tauri::command]
pub fn list_assets(state: State<Db>, include_archived: bool) -> Res<Vec<Asset>> {
    with_db(&state, |conn| query_assets(conn, include_archived))
}

#[tauri::command]
pub fn create_asset(state: State<Db>, input: AssetInput) -> Res<i64> {
    with_conn(&state, |conn| write_asset(conn, None, &input))
}

#[tauri::command]
pub fn update_asset(state: State<Db>, id: i64, input: AssetInput) -> Res<()> {
    with_conn(&state, |conn| write_asset(conn, Some(id), &input).map(|_| ()))
}

#[tauri::command]
pub fn set_asset_archived(state: State<Db>, id: i64, archived: bool) -> Res<()> {
    with_conn(&state, |conn| archive_asset(conn, id, archived))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    fn setup() -> Connection {
        db::open(std::path::Path::new(":memory:")).unwrap()
    }

    fn flat(name: &str) -> AssetInput {
        AssetInput {
            kind: "real_estate".into(),
            role: "rental".into(),
            name: name.into(),
            purchase_date: Some("2021-06-15".into()),
            purchase_price: Some(62500000),
            currency: "PLN".into(),
            notes: "54 m2".into(),
        }
    }

    #[test]
    fn creates_updates_and_lists_assets() {
        let conn = setup();
        let id = write_asset(&conn, None, &AssetInput { name: "  Flat by the park ".into(), ..flat("") }).unwrap();
        let listed = query_assets(&conn, false).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].name, "Flat by the park");
        assert_eq!(listed[0].purchase_price, Some(62500000));
        assert_eq!(listed[0].purchase_date.as_deref(), Some("2021-06-15"));

        let edited = AssetInput { role: "own_use".into(), purchase_date: Some(" ".into()), purchase_price: None, notes: String::new(), ..flat("Home") };
        write_asset(&conn, Some(id), &edited).unwrap();
        let asset = &query_assets(&conn, false).unwrap()[0];
        assert_eq!((asset.name.as_str(), asset.role.as_str()), ("Home", "own_use"));
        assert_eq!((asset.purchase_date.clone(), asset.purchase_price), (None, None));
        assert_eq!(write_asset(&conn, Some(999), &flat("Ghost")).unwrap_err(), "not_found");
    }

    #[test]
    fn validates_asset_input() {
        let conn = setup();
        let check = |input: AssetInput| write_asset(&conn, None, &input).unwrap_err();
        assert_eq!(check(flat("  ")), "name_required");
        assert_eq!(check(AssetInput { kind: "boat".into(), ..flat("A") }), "invalid_asset_kind");
        assert_eq!(check(AssetInput { role: "hobby".into(), ..flat("A") }), "invalid_asset_role");
        assert_eq!(check(AssetInput { role: "vehicle".into(), ..flat("A") }), "invalid_asset_role");
        assert_eq!(check(AssetInput { kind: "vehicle".into(), ..flat("A") }), "invalid_asset_role");
        assert_eq!(check(AssetInput { purchase_price: Some(-1), ..flat("A") }), "invalid_purchase_price");
        assert_eq!(check(AssetInput { currency: "XYZ".into(), ..flat("A") }), "unknown_currency");
        for date in ["2021-02-30", "2021-13-01", "21-06-15", "2021/06/15", "2021-6-15", "abcd-ef-gh"] {
            assert_eq!(check(AssetInput { purchase_date: Some(date.into()), ..flat("A") }), "invalid_date", "{date}");
        }
        write_asset(&conn, None, &AssetInput { purchase_date: Some("2024-02-29".into()), purchase_price: Some(0), ..flat("Plot") }).unwrap();
        assert_eq!(check(flat("plot ")), "asset_name_taken");
        assert!(write_asset(&conn, None, &AssetInput { kind: "other".into(), role: "own_use".into(), ..flat("Garage") }).is_ok());
    }

    #[test]
    fn archives_and_restores_assets() {
        let conn = setup();
        let id = write_asset(&conn, None, &flat("Studio")).unwrap();
        write_asset(&conn, None, &flat("House")).unwrap();
        archive_asset(&conn, id, true).unwrap();
        let active = query_assets(&conn, false).unwrap();
        assert_eq!(active.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), vec!["House"]);
        let all = query_assets(&conn, true).unwrap();
        assert_eq!(all.iter().map(|a| (a.name.as_str(), a.archived)).collect::<Vec<_>>(), vec![("House", false), ("Studio", true)]);
        assert_eq!(write_asset(&conn, None, &flat("studio")).unwrap_err(), "asset_name_taken");

        archive_asset(&conn, id, false).unwrap();
        assert_eq!(query_assets(&conn, false).unwrap().len(), 2);
        assert_eq!(archive_asset(&conn, 999, true).unwrap_err(), "not_found");
    }
}
