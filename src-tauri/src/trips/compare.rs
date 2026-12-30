use super::{CategoryTotal, category_totals, divided, ended, per_person_day, trip_days, trip_totals};
use crate::commands::{Db, Res, err, with_conn};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use tauri::State;

const MIN_TRIPS: usize = 2;
const MAX_TRIPS: usize = 5;

#[derive(Serialize, Debug, PartialEq)]
pub struct ComparedTrip {
    pub(crate) id: i64,
    pub(crate) name: String,
    pub(crate) start_date: Option<String>,
    pub(crate) end_date: Option<String>,
    pub(crate) days: Option<i64>,
    pub(crate) people: i64,
    pub(crate) total: i64,
    pub(crate) per_person: i64,
    pub(crate) per_day: Option<i64>,
    pub(crate) per_person_day: Option<i64>,
    pub(crate) outside_total: i64,
    pub(crate) ended: bool,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct ComparedCategory {
    pub(crate) name: String,
    pub(crate) amounts: Vec<Option<i64>>,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct Comparison {
    pub(crate) trips: Vec<ComparedTrip>,
    pub(crate) categories: Vec<ComparedCategory>,
    pub(crate) lowest_per_person: Option<i64>,
    pub(crate) lowest_per_person_day: Option<i64>,
}

fn lowest(trips: &[ComparedTrip], value: impl Fn(&ComparedTrip) -> Option<i64>) -> Option<i64> {
    let candidates: Vec<(i64, i64)> = trips.iter().filter(|trip| trip.ended).filter_map(|trip| value(trip).map(|v| (v, trip.id))).collect();
    if candidates.len() < MIN_TRIPS {
        return None;
    }
    candidates.iter().min_by_key(|(v, _)| *v).map(|(_, id)| *id)
}

pub(crate) fn compare(conn: &Connection, ids: &[i64], today: &str) -> Res<Comparison> {
    let mut unique: Vec<i64> = Vec::new();
    for id in ids {
        if !unique.contains(id) {
            unique.push(*id);
        }
    }
    if !(MIN_TRIPS..=MAX_TRIPS).contains(&unique.len()) {
        return Err("compare_count".into());
    }
    let mut trips = Vec::new();
    let mut per_trip: Vec<Vec<(i64, CategoryTotal)>> = Vec::new();
    for id in &unique {
        let header: Option<(String, Option<String>, Option<String>, i64)> = conn
            .query_row("SELECT name, start_date, end_date, people FROM trips WHERE id = ?1", params![id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
            .optional()
            .map_err(err)?;
        let (name, start_date, end_date, people) = header.ok_or("trip_not_found")?;
        let totals = trip_totals(conn, *id).map_err(err)?;
        let total = totals.total();
        let days = trip_days(start_date.as_deref(), end_date.as_deref());
        let costs = super::costs::trip_costs(conn, *id).map_err(err)?;
        let mut categories = Vec::new();
        for category in category_totals(conn, &costs).map_err(err)? {
            let order: i64 = match category.category_id {
                Some(cid) => conn.query_row("SELECT sort_order FROM categories WHERE id = ?1", params![cid], |r| r.get(0)).optional().map_err(err)?.unwrap_or(i64::MAX),
                None => i64::MAX,
            };
            categories.push((order, category));
        }
        per_trip.push(categories);
        trips.push(ComparedTrip {
            id: *id,
            ended: ended(start_date.as_deref(), end_date.as_deref(), today),
            name,
            start_date,
            end_date,
            days,
            people,
            total,
            per_person: divided(total, people),
            per_day: days.map(|d| divided(total, d)),
            per_person_day: per_person_day(total, people, days),
            outside_total: totals.outside,
        });
    }
    let mut names: Vec<(i64, String)> = Vec::new();
    for (order, category) in per_trip.iter().flatten() {
        let name = category.name.clone().unwrap_or_default();
        if !names.iter().any(|(_, known)| *known == name) {
            names.push((*order, name));
        }
    }
    names.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    let categories = names
        .into_iter()
        .map(|(_, name)| ComparedCategory {
            amounts: per_trip
                .iter()
                .map(|list| {
                    let sum: i64 = list.iter().filter(|(_, c)| c.name.clone().unwrap_or_default() == name).map(|(_, c)| c.amount).sum();
                    list.iter().any(|(_, c)| c.name.clone().unwrap_or_default() == name).then_some(sum)
                })
                .collect(),
            name,
        })
        .collect();
    Ok(Comparison {
        lowest_per_person: lowest(&trips, |trip| Some(trip.per_person)),
        lowest_per_person_day: lowest(&trips, |trip| trip.per_person_day),
        trips,
        categories,
    })
}

#[tauri::command]
pub fn compare_trips(state: State<Db>, ids: Vec<i64>, today: String) -> Res<Comparison> {
    with_conn(&state, |conn| compare(conn, &ids, &today))
}

#[cfg(test)]
mod tests;
