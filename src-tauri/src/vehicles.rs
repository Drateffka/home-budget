use crate::commands::{Db, Res, TransactionInput, err};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Deserializer};
use categories::is_vehicle;
use tauri::State;

pub mod categories;
pub mod comparison;
pub mod detail;
pub mod fuel;
pub mod reminders;

pub const MODULE_KEY: &str = "module_vehicles";

pub(crate) fn fuel_category(conn: &Connection) -> rusqlite::Result<Option<i64>> {
    conn.query_row("SELECT id FROM categories WHERE fuel = 1", [], |r| r.get(0)).optional()
}

#[tauri::command]
pub fn set_fuel_category(state: State<Db>, category_id: i64) -> Res<()> {
    crate::commands::with_conn(&state, |conn| mark_fuel_category(conn, category_id))
}

#[tauri::command]
pub fn set_vehicle_archived(state: State<Db>, id: i64, archived: bool) -> Res<()> {
    crate::commands::with_conn(&state, |conn| archive_vehicle(conn, id, archived))
}

#[tauri::command]
pub fn vehicle_odometer(state: State<Db>, asset_id: i64, today: String) -> Res<Option<i64>> {
    crate::commands::with_conn(&state, |conn| reminders::latest_odometer(conn, asset_id, &today).map_err(err))
}

pub(crate) fn check_odometer(odometer_km: Option<i64>) -> Res<()> {
    if odometer_km.is_some_and(|km| !(0..=MAX_ODOMETER_KM).contains(&km)) {
        return Err("odometer_invalid".into());
    }
    Ok(())
}

pub(crate) fn save_reading(conn: &Connection, asset_id: i64, odometer_km: Option<i64>, today: &str) -> Res<()> {
    let Some(km) = odometer_km else { return Ok(()) };
    check_odometer(odometer_km)?;
    fuel::ensure_vehicle(conn, asset_id)?;
    if reminders::latest_odometer(conn, asset_id, today).map_err(err)? == Some(km) {
        return Ok(());
    }
    conn.execute(
        "INSERT INTO vehicle_readings (asset_id, date, odometer_km) VALUES (?1, ?2, ?3)
         ON CONFLICT (asset_id, date) DO UPDATE SET odometer_km = excluded.odometer_km",
        params![asset_id, today, km],
    )
    .map_err(err)?;
    Ok(())
}

pub(crate) fn archive_vehicle(conn: &Connection, id: i64, archived: bool) -> Res<()> {
    fuel::ensure_vehicle(conn, id)?;
    let sql = if archived {
        "UPDATE assets SET archived_at = datetime('now') WHERE id = ?1 AND archived_at IS NULL"
    } else {
        "UPDATE assets SET archived_at = NULL WHERE id = ?1"
    };
    conn.execute(sql, params![id]).map_err(err)?;
    Ok(())
}

pub(crate) fn mark_fuel_category(conn: &mut Connection, category_id: i64) -> Res<()> {
    let usable: bool = conn
        .query_row(
            "SELECT kind = 'expense' AND scope = 'vehicle' AND archived_at IS NULL FROM categories WHERE id = ?1",
            params![category_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(err)?
        .ok_or("not_found")?;
    if !usable {
        return Err("invalid_fuel_category".into());
    }
    let tx = conn.transaction().map_err(err)?;
    tx.execute("UPDATE categories SET fuel = 0 WHERE fuel = 1 AND id <> ?1", params![category_id]).map_err(err)?;
    tx.execute("UPDATE categories SET fuel = 1 WHERE id = ?1", params![category_id]).map_err(err)?;
    tx.commit().map_err(err)
}

pub(crate) fn ensure_not_fuel(conn: &Connection, category_id: i64) -> Res<()> {
    if fuel_category(conn).map_err(err)? == Some(category_id) { Err("fuel_category_locked".into()) } else { Ok(()) }
}

pub(crate) fn move_fuel_flag(conn: &Connection, from_id: i64, into_id: i64) -> rusqlite::Result<()> {
    let moves: bool = conn.query_row(
        "SELECT (SELECT fuel FROM categories WHERE id = ?1) = 1 AND (SELECT kind FROM categories WHERE id = ?2) = 'expense'",
        params![from_id, into_id],
        |r| r.get(0),
    )?;
    if moves {
        conn.execute("UPDATE categories SET fuel = 0 WHERE id = ?1", params![from_id])?;
        conn.execute("UPDATE categories SET fuel = 1 WHERE id = ?1", params![into_id])?;
    }
    Ok(())
}

pub(crate) fn present<'de, D: Deserializer<'de>, T: Deserialize<'de>>(deserializer: D) -> Result<Option<T>, D::Error> {
    T::deserialize(deserializer).map(Some)
}

pub(crate) const MAX_LITRES: f64 = 500.0;
pub(crate) const MAX_ODOMETER_KM: i64 = 2_000_000;


fn stored_fuel(conn: &Connection, transaction_id: i64, line_id: i64) -> rusqlite::Result<(Option<f64>, Option<i64>, bool)> {
    conn.query_row(
        "SELECT fuel_litres, odometer_km, COALESCE(full_tank, 0) = 1 FROM transaction_lines WHERE id = ?1 AND transaction_id = ?2",
        params![line_id, transaction_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )
    .optional()
    .map(|found| found.unwrap_or((None, None, false)))
}

fn valid_litres(litres: f64) -> bool {
    let hundredths = litres * 100.0;
    litres > 0.0 && litres <= MAX_LITRES && (hundredths - hundredths.round()).abs() < 1e-6
}

pub(crate) fn ensure_fuel_fields(conn: &Connection, transaction_id: Option<i64>, input: &TransactionInput) -> Res<()> {
    if input.kind == "transfer" {
        return Ok(());
    }
    let fuel = fuel_category(conn).map_err(err)?;
    for line in &input.lines {
        let stored = match (transaction_id, line.id) {
            (Some(transaction_id), Some(line_id)) => stored_fuel(conn, transaction_id, line_id).map_err(err)?,
            _ => (None, None, false),
        };
        let litres = line.fuel_litres.unwrap_or(stored.0);
        let odometer = line.odometer_km.unwrap_or(stored.1);
        let full_tank = line.full_tank.unwrap_or(stored.2);
        if litres.is_none() && odometer.is_none() && !full_tank {
            continue;
        }
        let vehicle = match line.asset_id {
            Some(asset_id) if input.kind == "expense" => is_vehicle(conn, asset_id).map_err(err)?,
            _ => false,
        };
        if !vehicle {
            return Err("fuel_needs_vehicle".into());
        }
        if (litres.is_some() || full_tank) && (fuel.is_none() || line.category_id != fuel) {
            return Err("fuel_needs_fuel_category".into());
        }
        if litres.is_some_and(|litres| !valid_litres(litres)) {
            return Err("fuel_litres_invalid".into());
        }
        if odometer.is_some_and(|km| !(0..=MAX_ODOMETER_KM).contains(&km)) {
            return Err("odometer_invalid".into());
        }
        if full_tank && litres.is_none() {
            return Err("full_tank_needs_litres".into());
        }
        if line.amount <= 0 {
            return Err("fuel_amount_positive".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod fuel_tests;
#[cfg(test)]
mod detail_tests;
#[cfg(test)]
mod reminder_tests;
#[cfg(test)]
mod comparison_tests;
#[cfg(test)]
mod reading_tests;
