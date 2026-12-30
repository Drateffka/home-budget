use super::fuel::{FuelLog, Reading, ensure_vehicle, query_fuel_log, readings};
use crate::commands::{Db, Res, err, month_end, shift_month, with_conn};
use crate::dates;
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use tauri::State;

const DETAIL_MONTHS: i32 = 12;

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct CategoryRow {
    pub category_id: i64,
    pub name: String,
    pub values: Vec<i64>,
    pub total: i64,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct VehicleLine {
    pub transaction_id: i64,
    pub line_id: i64,
    pub date: String,
    pub description: String,
    pub category: String,
    pub amount: i64,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Distance {
    pub start: Option<Reading>,
    pub end: Option<Reading>,
    pub km: Option<i64>,
}

#[derive(Serialize, Debug)]
pub struct VehicleDetail {
    pub asset_id: i64,
    pub month: String,
    pub months: Vec<String>,
    pub rows: Vec<CategoryRow>,
    pub costs: Vec<i64>,
    pub total_costs: i64,
    pub average_costs: i64,
    pub avg_months: i64,
    pub active_from: Option<String>,
    pub active_to: Option<String>,
    pub capital_lines: Vec<VehicleLine>,
    pub total_capital: i64,
    pub income_lines: Vec<VehicleLine>,
    pub income: Vec<i64>,
    pub total_income: i64,
    pub distance: Distance,
    pub cost_per_km: Option<f64>,
    pub fuel: FuelLog,
    pub readings: Vec<Reading>,
    pub start_date: Option<String>,
}

#[tauri::command]
pub fn vehicle_detail(state: State<Db>, asset_id: i64, month: String, today: String) -> Res<VehicleDetail> {
    with_conn(&state, |conn| query_vehicle_detail(conn, asset_id, &month, &today))
}

pub(crate) fn distance(conn: &Connection, asset_id: i64, from_month: &str, to_month: &str) -> rusqlite::Result<Distance> {
    distance_between(conn, asset_id, &format!("{from_month}-01"), &month_end(to_month))
}

pub(crate) fn distance_between(conn: &Connection, asset_id: i64, first_day: &str, last_day: &str) -> rusqlite::Result<Distance> {
    let all: Vec<Reading> = readings(conn, asset_id)?.into_iter().map(|(reading, _)| reading).collect();
    let start = all.iter().rev().find(|r| r.date.as_str() <= first_day).or_else(|| all.iter().find(|r| r.date.as_str() >= first_day && r.date.as_str() <= last_day)).cloned();
    let end = all.iter().rev().find(|r| r.date.as_str() <= last_day).cloned();
    let km = match (&start, &end) {
        (Some(start), Some(end)) if start != end => Some(end.odometer_km - start.odometer_km),
        _ => None,
    };
    Ok(Distance { start, end, km })
}

fn month_index(month: &str) -> i64 {
    let (year, number, _) = dates::parse(&format!("{month}-01"));
    year * 12 + number
}

pub(crate) fn start_month(conn: &Connection, asset_id: i64) -> rusqlite::Result<Option<String>> {
    let purchase: Option<String> = conn.query_row("SELECT purchase_date FROM assets WHERE id = ?1", params![asset_id], |r| r.get(0)).optional()?.flatten();
    if let Some(date) = purchase.filter(|d| d.len() >= 7) {
        return Ok(Some(date[..7].to_string()));
    }
    conn.query_row(
        "SELECT MIN(substr(t.date, 1, 7)) FROM transaction_lines l JOIN transactions t ON t.id = l.transaction_id WHERE l.asset_id = ?1",
        params![asset_id],
        |r| r.get(0),
    )
}

pub(crate) fn start_date(conn: &Connection, asset_id: i64) -> rusqlite::Result<Option<String>> {
    conn.query_row(
        "SELECT MIN(t.date) FROM transaction_lines l JOIN transactions t ON t.id = l.transaction_id WHERE l.asset_id = ?1",
        params![asset_id],
        |r| r.get(0),
    )
}

pub(crate) fn end_month(conn: &Connection, asset_id: i64) -> rusqlite::Result<Option<String>> {
    conn.query_row("SELECT substr(archived_at, 1, 7) FROM assets WHERE id = ?1", params![asset_id], |r| r.get(0)).optional().map(Option::flatten)
}

pub(crate) fn counted_months(start: Option<&str>, end: Option<&str>, from_month: &str, to_month: &str, current_month: &str) -> i64 {
    let first = start.map_or(from_month, |start| start.max(from_month));
    let last = end.map_or(to_month, |end| end.min(to_month)).min(current_month);
    (month_index(last) - month_index(first) + 1).max(0)
}

pub(crate) fn average_months(conn: &Connection, asset_id: i64, from_month: &str, to_month: &str, today: &str) -> rusqlite::Result<i64> {
    let (start, end) = (start_month(conn, asset_id)?, end_month(conn, asset_id)?);
    Ok(counted_months(start.as_deref(), end.as_deref(), from_month, to_month, &today[..7]))
}

pub(crate) fn monthly_average(total: i64, months: i64) -> i64 {
    if months == 0 {
        return 0;
    }
    (total as f64 / months as f64).round() as i64
}

pub(crate) fn cost_per_km(costs: i64, distance: &Distance) -> Option<f64> {
    distance.km.filter(|km| *km > 0).map(|km| costs as f64 / km as f64)
}

fn lines(conn: &Connection, asset_id: i64, from_month: &str, to_month: &str, condition: &str) -> rusqlite::Result<Vec<(VehicleLine, String)>> {
    conn.prepare(&format!(
        "SELECT v.transaction_id, v.line_id, v.date, t.description, c.name, v.base_amount, v.month
         FROM line_values v JOIN transactions t ON t.id = v.transaction_id JOIN categories c ON c.id = v.category_id
         WHERE v.asset_id = ?1 AND v.month BETWEEN ?2 AND ?3 AND {condition}
         ORDER BY v.date DESC, v.line_id DESC"
    ))?
    .query_map(params![asset_id, from_month, to_month], |r| {
        Ok((
            VehicleLine { transaction_id: r.get(0)?, line_id: r.get(1)?, date: r.get(2)?, description: r.get(3)?, category: r.get(4)?, amount: r.get(5)? },
            r.get(6)?,
        ))
    })?
    .collect()
}

pub(crate) fn query_vehicle_detail(conn: &Connection, asset_id: i64, month: &str, today: &str) -> Res<VehicleDetail> {
    ensure_vehicle(conn, asset_id)?;
    let months: Vec<String> = (0..DETAIL_MONTHS).map(|i| shift_month(month, i - DETAIL_MONTHS + 1)).collect();
    let (from, to) = (months[0].clone(), months[months.len() - 1].clone());
    let index = |m: &str| months.iter().position(|x| x == m);
    let size = months.len();

    let cells: Vec<(i64, String, String, i64)> = conn
        .prepare(
            "SELECT v.category_id, c.name, v.month, SUM(v.base_amount)
             FROM line_values v JOIN categories c ON c.id = v.category_id
             WHERE v.asset_id = ?1 AND v.month BETWEEN ?2 AND ?3 AND v.category_kind = 'expense' AND v.expense_class = 'operating'
             GROUP BY v.category_id, v.month",
        )
        .and_then(|mut stmt| stmt.query_map(params![asset_id, from, to], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect())
        .map_err(err)?;
    let mut rows: Vec<CategoryRow> = Vec::new();
    let mut costs = vec![0; size];
    for (category_id, name, cell_month, amount) in cells {
        let Some(i) = index(&cell_month) else { continue };
        costs[i] += amount;
        let position = rows.iter().position(|r| r.category_id == category_id).unwrap_or_else(|| {
            rows.push(CategoryRow { category_id, name, values: vec![0; size], total: 0 });
            rows.len() - 1
        });
        rows[position].values[i] += amount;
        rows[position].total += amount;
    }
    rows.sort_by(|a, b| b.total.cmp(&a.total).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())).then(a.category_id.cmp(&b.category_id)));

    let capital_lines: Vec<VehicleLine> =
        lines(conn, asset_id, &from, &to, "v.category_kind = 'expense' AND v.expense_class = 'capital'").map_err(err)?.into_iter().map(|(line, _)| line).collect();
    let mut income = vec![0; size];
    let mut income_lines = Vec::new();
    for (line, line_month) in lines(conn, asset_id, &from, &to, "v.category_kind = 'income'").map_err(err)? {
        if let Some(i) = index(&line_month) {
            income[i] += line.amount;
        }
        income_lines.push(line);
    }

    let total_costs: i64 = costs.iter().sum();
    let avg_months = average_months(conn, asset_id, &from, &to, today).map_err(err)?;
    let distance = distance(conn, asset_id, &from, &to).map_err(err)?;
    let (first_day, last_day) = (format!("{from}-01"), month_end(&to));
    let period_readings = readings(conn, asset_id)
        .map_err(err)?
        .into_iter()
        .map(|(reading, _)| reading)
        .filter(|r| r.date >= first_day && r.date <= last_day)
        .collect();
    Ok(VehicleDetail {
        asset_id,
        month: month.to_string(),
        months,
        rows,
        total_costs,
        average_costs: monthly_average(total_costs, avg_months),
        avg_months,
        active_from: start_month(conn, asset_id).map_err(err)?,
        active_to: end_month(conn, asset_id).map_err(err)?,
        costs,
        total_capital: capital_lines.iter().map(|l| l.amount).sum(),
        capital_lines,
        total_income: income.iter().sum(),
        income,
        income_lines,
        cost_per_km: cost_per_km(total_costs, &distance),
        distance,
        readings: period_readings,
        start_date: start_date(conn, asset_id).map_err(err)?,
        fuel: query_fuel_log(conn, asset_id, &from, &to)?,
    })
}
