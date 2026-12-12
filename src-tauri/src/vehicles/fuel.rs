use crate::commands::{Db, Res, err, with_conn};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use std::collections::{BTreeMap, HashSet};
use tauri::State;

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Fill {
    pub line_id: i64,
    pub transaction_id: i64,
    pub date: String,
    pub litres: Option<f64>,
    pub odometer_km: Option<i64>,
    pub full_tank: bool,
    pub base_amount: Option<i64>,
    pub price_per_litre: Option<i64>,
    pub lower_reading: bool,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Segment {
    pub start_line_id: i64,
    pub end_line_id: i64,
    pub start_date: String,
    pub end_date: String,
    pub litres: f64,
    pub km: i64,
    pub consumption: Option<f64>,
    pub skipped: Option<&'static str>,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct MonthPrice {
    pub month: String,
    pub litres: f64,
    pub base_amount: i64,
    pub price_per_litre: i64,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Reading {
    pub date: String,
    pub odometer_km: i64,
    pub line_id: Option<i64>,
    pub reminder_id: Option<i64>,
    pub reading_id: Option<i64>,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct FuelLog {
    pub fills: Vec<Fill>,
    pub segments: Vec<Segment>,
    pub litres: f64,
    pub km: i64,
    pub consumption: Option<f64>,
    pub price_per_litre: Option<i64>,
    pub months: Vec<MonthPrice>,
    pub lower_readings: Vec<Reading>,
}

#[tauri::command]
pub fn fuel_log(state: State<Db>, asset_id: i64, from_month: String, to_month: String) -> Res<FuelLog> {
    with_conn(&state, |conn| query_fuel_log(conn, asset_id, &from_month, &to_month))
}

pub(crate) fn ensure_vehicle(conn: &Connection, asset_id: i64) -> Res<()> {
    let role: String = conn
        .query_row("SELECT role FROM assets WHERE id = ?1", params![asset_id], |r| r.get(0))
        .optional()
        .map_err(err)?
        .ok_or("not_found")?;
    if role == "vehicle" { Ok(()) } else { Err("invalid_asset_kind".into()) }
}

fn rounded(litres: f64) -> f64 {
    (litres * 100.0).round() / 100.0
}

fn per_litre(base_amount: i64, litres: f64) -> i64 {
    (base_amount as f64 / litres).round() as i64
}

pub(crate) fn readings(conn: &Connection, asset_id: i64) -> rusqlite::Result<Vec<(Reading, bool)>> {
    let mut found: Vec<Reading> = conn
        .prepare(
            "SELECT t.date, l.odometer_km, l.id, NULL, NULL FROM transaction_lines l JOIN transactions t ON t.id = l.transaction_id
             WHERE l.asset_id = ?1 AND t.kind = 'expense' AND l.odometer_km IS NOT NULL
             UNION ALL
             SELECT done_at, done_odometer_km, NULL, id, NULL FROM vehicle_reminders
             WHERE asset_id = ?1 AND done_at IS NOT NULL AND done_odometer_km IS NOT NULL
             UNION ALL
             SELECT date, odometer_km, NULL, NULL, id FROM vehicle_readings WHERE asset_id = ?1",
        )?
        .query_map(params![asset_id], |r| {
            Ok(Reading { date: r.get(0)?, odometer_km: r.get(1)?, line_id: r.get(2)?, reminder_id: r.get(3)?, reading_id: r.get(4)? })
        })?
        .collect::<rusqlite::Result<_>>()?;
    found.sort_by(|a, b| {
        (&a.date, a.odometer_km, a.line_id.is_none(), a.reminder_id.is_none(), a.line_id.or(a.reminder_id).or(a.reading_id))
            .cmp(&(&b.date, b.odometer_km, b.line_id.is_none(), b.reminder_id.is_none(), b.line_id.or(b.reminder_id).or(b.reading_id)))
    });
    let mut highest: Option<i64> = None;
    Ok(found
        .into_iter()
        .map(|reading| {
            let lower = highest.is_some_and(|top| reading.odometer_km < top);
            highest = Some(highest.map_or(reading.odometer_km, |top| top.max(reading.odometer_km)));
            (reading, lower)
        })
        .collect())
}

fn fuel_lines(conn: &Connection, asset_id: i64, lower: &HashSet<i64>) -> rusqlite::Result<Vec<Fill>> {
    let mut fills: Vec<Fill> = conn
        .prepare(
            "SELECT l.id, t.id, t.date, l.fuel_litres, l.odometer_km, COALESCE(l.full_tank, 0) = 1, v.base_amount
             FROM transaction_lines l
             JOIN transactions t ON t.id = l.transaction_id
             LEFT JOIN categories c ON c.id = l.category_id
             LEFT JOIN line_values v ON v.line_id = l.id
             WHERE l.asset_id = ?1 AND t.kind = 'expense' AND (l.fuel_litres IS NOT NULL OR c.fuel = 1)",
        )?
        .query_map(params![asset_id], |r| {
            let line_id: i64 = r.get(0)?;
            let litres: Option<f64> = r.get(3)?;
            let base_amount: Option<i64> = r.get(6)?;
            Ok(Fill {
                line_id,
                transaction_id: r.get(1)?,
                date: r.get(2)?,
                litres,
                odometer_km: r.get(4)?,
                full_tank: r.get(5)?,
                base_amount,
                price_per_litre: match (base_amount, litres) {
                    (Some(base_amount), Some(litres)) if litres > 0.0 => Some(per_litre(base_amount, litres)),
                    _ => None,
                },
                lower_reading: lower.contains(&line_id),
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    fills.sort_by(|a, b| (&a.date, a.odometer_km.is_none(), a.odometer_km, a.line_id).cmp(&(&b.date, b.odometer_km.is_none(), b.odometer_km, b.line_id)));
    Ok(fills)
}

pub(crate) fn segments(fills: &[Fill]) -> Vec<Segment> {
    let mut found = Vec::new();
    let mut start: Option<&Fill> = None;
    let (mut litres, mut missing) = (0.0, false);
    for fill in fills {
        let closes = fill.full_tank && fill.odometer_km.is_some();
        let Some(first) = start else {
            if closes {
                start = Some(fill);
            }
            continue;
        };
        match fill.litres {
            Some(value) => litres += value,
            None => missing = true,
        }
        if !closes {
            continue;
        }
        let km = fill.odometer_km.unwrap_or(0) - first.odometer_km.unwrap_or(0);
        let skipped = if first.lower_reading || fill.lower_reading {
            Some("lower_reading")
        } else if missing {
            Some("missing_litres")
        } else if km <= 0 {
            Some("no_distance")
        } else {
            None
        };
        let litres_total = rounded(litres);
        found.push(Segment {
            start_line_id: first.line_id,
            end_line_id: fill.line_id,
            start_date: first.date.clone(),
            end_date: fill.date.clone(),
            litres: litres_total,
            km,
            consumption: skipped.is_none().then(|| litres_total / km as f64 * 100.0),
            skipped,
        });
        start = Some(fill);
        (litres, missing) = (0.0, false);
    }
    found
}

fn in_period(date: &str, from_month: &str, to_month: &str) -> bool {
    let month = &date[..date.len().min(7)];
    month >= from_month && month <= to_month
}

pub(crate) fn fuel_between(conn: &Connection, asset_id: i64, from: &str, to: &str) -> rusqlite::Result<(f64, Option<f64>)> {
    let lower: HashSet<i64> = readings(conn, asset_id)?.into_iter().filter(|(_, lower)| *lower).filter_map(|(reading, _)| reading.line_id).collect();
    let fills = fuel_lines(conn, asset_id, &lower)?;
    let valid = segments(&fills).into_iter().filter(|s| s.skipped.is_none() && s.end_date.as_str() >= from && s.end_date.as_str() <= to);
    let (litres, km) = valid.fold((0.0, 0), |(litres, km), s| (litres + s.litres, km + s.km));
    let litres = rounded(litres);
    Ok((litres, (km > 0).then(|| litres / km as f64 * 100.0)))
}

pub(crate) fn query_fuel_log(conn: &Connection, asset_id: i64, from_month: &str, to_month: &str) -> Res<FuelLog> {
    ensure_vehicle(conn, asset_id)?;
    let all_readings = readings(conn, asset_id).map_err(err)?;
    let lower: HashSet<i64> = all_readings.iter().filter(|(_, lower)| *lower).filter_map(|(reading, _)| reading.line_id).collect();
    let all_fills = fuel_lines(conn, asset_id, &lower).map_err(err)?;
    let segments: Vec<Segment> = segments(&all_fills).into_iter().filter(|s| in_period(&s.end_date, from_month, to_month)).collect();
    let fills: Vec<Fill> = all_fills.into_iter().filter(|f| in_period(&f.date, from_month, to_month)).collect();

    let valid = segments.iter().filter(|s| s.skipped.is_none());
    let (litres, km) = valid.fold((0.0, 0), |(litres, km), s| (litres + s.litres, km + s.km));
    let litres = rounded(litres);
    let consumption = (km > 0).then(|| litres / km as f64 * 100.0);

    let mut by_month: BTreeMap<String, (f64, i64)> = BTreeMap::new();
    for fill in fills.iter().filter(|f| f.price_per_litre.is_some()) {
        let entry = by_month.entry(fill.date[..7].to_string()).or_insert((0.0, 0));
        entry.0 += fill.litres.unwrap_or(0.0);
        entry.1 += fill.base_amount.unwrap_or(0);
    }
    let months: Vec<MonthPrice> = by_month
        .into_iter()
        .map(|(month, (litres, base_amount))| MonthPrice { month, litres: rounded(litres), base_amount, price_per_litre: per_litre(base_amount, litres) })
        .collect();
    let (price_litres, price_amount) = months.iter().fold((0.0, 0), |(l, a), m| (l + m.litres, a + m.base_amount));
    let price_per_litre = (price_litres > 0.0).then(|| per_litre(price_amount, price_litres));

    let lower_readings = all_readings.into_iter().filter(|(reading, lower)| *lower && in_period(&reading.date, from_month, to_month)).map(|(reading, _)| reading).collect();
    Ok(FuelLog { fills, segments, litres, km, consumption, price_per_litre, months, lower_readings })
}
