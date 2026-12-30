use super::detail::{average_months, cost_per_km, distance, monthly_average, start_date};
use super::fuel::query_fuel_log;
use crate::assets::valid_date;
use crate::commands::{Db, Res, err, with_conn};
use rusqlite::{Connection, params};
use serde::Serialize;
use tauri::State;

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct VehicleComparison {
    pub asset_id: i64,
    pub name: String,
    pub total_costs: i64,
    pub fuel_costs: i64,
    pub average_monthly_cost: i64,
    pub avg_months: i64,
    pub km: Option<i64>,
    pub cost_per_km: Option<f64>,
    pub litres: f64,
    pub consumption: Option<f64>,
    pub start_date: Option<String>,
}

#[tauri::command]
pub fn vehicle_comparison(state: State<Db>, from_month: String, to_month: String, today: String) -> Res<Vec<VehicleComparison>> {
    with_conn(&state, |conn| query_comparison(conn, &from_month, &to_month, &today))
}

fn ensure_period(from_month: &str, to_month: &str) -> Res<()> {
    if !valid_date(&format!("{from_month}-01")) || !valid_date(&format!("{to_month}-01")) || from_month > to_month {
        return Err("invalid_period".into());
    }
    Ok(())
}

pub(crate) fn operating_costs(conn: &Connection, asset_id: i64, from_month: &str, to_month: &str) -> rusqlite::Result<i64> {
    conn.query_row(
        "SELECT COALESCE(SUM(base_amount), 0) FROM line_values
         WHERE asset_id = ?1 AND month BETWEEN ?2 AND ?3 AND category_kind = 'expense' AND expense_class = 'operating'",
        params![asset_id, from_month, to_month],
        |r| r.get(0),
    )
}

fn fuel_costs(conn: &Connection, asset_id: i64, from_month: &str, to_month: &str) -> rusqlite::Result<i64> {
    conn.query_row(
        "SELECT COALESCE(SUM(v.base_amount), 0) FROM line_values v JOIN categories c ON c.id = v.category_id
         WHERE v.asset_id = ?1 AND v.month BETWEEN ?2 AND ?3 AND c.fuel = 1",
        params![asset_id, from_month, to_month],
        |r| r.get(0),
    )
}

pub(crate) fn query_comparison(conn: &Connection, from_month: &str, to_month: &str, today: &str) -> Res<Vec<VehicleComparison>> {
    ensure_period(from_month, to_month)?;
    let vehicles: Vec<(i64, String)> = conn
        .prepare("SELECT id, name FROM assets WHERE role = 'vehicle' AND archived_at IS NULL")
        .and_then(|mut stmt| stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect())
        .map_err(err)?;
    let mut rows = Vec::new();
    for (asset_id, name) in vehicles {
        let total_costs = operating_costs(conn, asset_id, from_month, to_month).map_err(err)?;
        let distance = distance(conn, asset_id, from_month, to_month).map_err(err)?;
        let fuel = query_fuel_log(conn, asset_id, from_month, to_month)?;
        let avg_months = average_months(conn, asset_id, from_month, to_month, today).map_err(err)?;
        rows.push(VehicleComparison {
            asset_id,
            name,
            total_costs,
            fuel_costs: fuel_costs(conn, asset_id, from_month, to_month).map_err(err)?,
            average_monthly_cost: monthly_average(total_costs, avg_months),
            avg_months,
            km: distance.km,
            cost_per_km: cost_per_km(total_costs, &distance),
            litres: fuel.litres,
            consumption: fuel.consumption,
            start_date: start_date(conn, asset_id).map_err(err)?,
        });
    }
    rows.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then(a.asset_id.cmp(&b.asset_id)));
    Ok(rows)
}
