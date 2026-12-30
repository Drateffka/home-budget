use crate::assets::valid_date;
use crate::commands::{Db, Res, err, with_conn, with_db};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use tauri::State;

pub mod compare;
pub mod costs;
pub mod links;
pub mod settlement;

pub const MIGRATION_VERSION: usize = 20;

const GROUP_PL: &str = "Podróże";
const GROUP_EN: &str = "Trips";
const DEFAULTS_PL: [&str; 6] = ["Transport", "Noclegi", "Jedzenie", "Atrakcje", "Ubezpieczenie", "Inne"];
const DEFAULTS_EN: [&str; 6] = ["Transport", "Accommodation", "Food", "Attractions", "Insurance", "Other"];

pub const MODULE_KEY: &str = "module_trips";

pub(crate) fn module_on(conn: &Connection) -> rusqlite::Result<bool> {
    Ok(crate::commands::read_settings(conn)?.get(MODULE_KEY).is_some_and(|v| v == "1"))
}

pub fn seed(conn: &Connection, locale: &str) -> rusqlite::Result<()> {
    let (group, defaults) = if locale == "en" { (GROUP_EN, DEFAULTS_EN) } else { (GROUP_PL, DEFAULTS_PL) };
    conn.execute("INSERT INTO categories (kind, expense_class, name, sort_order, scope) VALUES ('expense', NULL, ?1, -1, 'trip_group')", params![group])?;
    for (order, name) in defaults.iter().enumerate() {
        conn.execute(
            "INSERT INTO categories (kind, expense_class, name, sort_order, scope) VALUES ('expense', 'operating', ?1, ?2, 'trip')",
            params![name, order as i64],
        )?;
    }
    Ok(())
}

pub fn migrate_existing(conn: &Connection) -> rusqlite::Result<()> {
    let categories: i64 = conn.query_row("SELECT COUNT(*) FROM categories", [], |r| r.get(0))?;
    let seeded: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM categories WHERE scope = 'trip_group')", [], |r| r.get(0))?;
    if categories == 0 || seeded {
        return Ok(());
    }
    let locale: Option<String> = conn.query_row("SELECT value FROM settings WHERE key = 'locale'", [], |r| r.get(0)).optional()?;
    seed(conn, locale.as_deref().unwrap_or("pl"))
}

#[derive(Deserialize, Debug, Clone)]
pub struct TripInput {
    pub name: String,
    #[serde(default)]
    pub destination: String,
    #[serde(default)]
    pub description: String,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
    pub people: i64,
    #[serde(default)]
    pub participants: Option<Vec<settlement::ParticipantInput>>,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct CategoryTotal {
    category_id: Option<i64>,
    name: Option<String>,
    amount: i64,
}

#[derive(Serialize, Debug)]
pub struct TripRow {
    id: i64,
    name: String,
    destination: String,
    start_date: Option<String>,
    end_date: Option<String>,
    people: i64,
    total: i64,
    per_person: i64,
    per_person_day: Option<i64>,
    archived: bool,
    ended: bool,
}

#[derive(Serialize, Debug)]
pub struct TripDetail {
    id: i64,
    name: String,
    destination: String,
    description: String,
    note: String,
    start_date: Option<String>,
    end_date: Option<String>,
    people: i64,
    archived: bool,
    days: Option<i64>,
    total: i64,
    linked_total: i64,
    outside_total: i64,
    per_person: i64,
    per_day: Option<i64>,
    linked_count: i64,
    outside_count: i64,
    participants: Vec<costs::Participant>,
    costs: Vec<costs::TripCost>,
    categories: Vec<CategoryTotal>,
    settlement: Option<settlement::Settlement>,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub(crate) struct Totals {
    pub(crate) linked: i64,
    pub(crate) outside: i64,
}

impl Totals {
    pub(crate) fn total(self) -> i64 {
        self.linked + self.outside
    }
}

pub(crate) fn trip_totals(conn: &Connection, trip_id: i64) -> rusqlite::Result<Totals> {
    let outside: i64 = conn.query_row(
        "SELECT COALESCE(SUM(CAST(ROUND(amount * rate_to_base) AS INTEGER)), 0) FROM trip_costs WHERE trip_id = ?1",
        params![trip_id],
        |r| r.get(0),
    )?;
    Ok(Totals { linked: costs::linked_total(conn, trip_id)?, outside })
}

pub(crate) fn trip_days(start: Option<&str>, end: Option<&str>) -> Option<i64> {
    match (start, end) {
        (Some(start), Some(end)) => Some(crate::dates::day_number(end) - crate::dates::day_number(start) + 1),
        _ => None,
    }
}

fn divided(total: i64, by: i64) -> i64 {
    (total as f64 / by as f64).round() as i64
}

fn per_person_day(total: i64, people: i64, days: Option<i64>) -> Option<i64> {
    days.filter(|_| people > 0).map(|days| divided(total, people * days))
}

fn ended(start: Option<&str>, end: Option<&str>, today: &str) -> bool {
    match (start, end) {
        (_, Some(end)) => end < today,
        (Some(start), None) => start < today,
        (None, None) => false,
    }
}

fn clean(input: &TripInput) -> Res<TripInput> {
    let name = input.name.trim().to_string();
    if name.is_empty() {
        return Err("trip_name_required".into());
    }
    let date = |value: &Option<String>| -> Res<Option<String>> {
        match value.as_deref().map(str::trim).filter(|v| !v.is_empty()) {
            None => Ok(None),
            Some(v) if valid_date(v) => Ok(Some(v.to_string())),
            Some(_) => Err("trip_dates_invalid".into()),
        }
    };
    let start_date = date(&input.start_date)?;
    let end_date = date(&input.end_date)?;
    if let (Some(start), Some(end)) = (&start_date, &end_date)
        && end < start
    {
        return Err("trip_dates_invalid".into());
    }
    let people = match &input.participants {
        Some(list) if !list.is_empty() => list.len() as i64,
        _ => input.people,
    };
    if !(1..=999).contains(&people) {
        return Err("trip_people_invalid".into());
    }
    Ok(TripInput {
        name,
        destination: input.destination.trim().to_string(),
        description: input.description.trim().to_string(),
        start_date,
        end_date,
        people,
        participants: input.participants.clone(),
    })
}

fn ensure_exists(conn: &Connection, id: i64) -> Res<()> {
    let found: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM trips WHERE id = ?1)", params![id], |r| r.get(0)).map_err(err)?;
    if found { Ok(()) } else { Err("trip_not_found".into()) }
}

pub(crate) fn insert_trip(conn: &Connection, input: &TripInput) -> Res<i64> {
    let trip = clean(input)?;
    let tx = conn.unchecked_transaction().map_err(err)?;
    tx.execute(
        "INSERT INTO trips (name, destination, description, start_date, end_date, people) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![trip.name, trip.destination, trip.description, trip.start_date, trip.end_date, trip.people],
    )
    .map_err(err)?;
    let id = tx.last_insert_rowid();
    if let Some(list) = &trip.participants {
        settlement::save_participants(&tx, id, list)?;
    }
    tx.commit().map_err(err)?;
    Ok(id)
}

pub(crate) fn edit_trip(conn: &Connection, id: i64, input: &TripInput) -> Res<()> {
    ensure_exists(conn, id)?;
    let trip = clean(input)?;
    let tx = conn.unchecked_transaction().map_err(err)?;
    tx.execute(
        "UPDATE trips SET name = ?2, destination = ?3, description = ?4, start_date = ?5, end_date = ?6, people = ?7 WHERE id = ?1",
        params![id, trip.name, trip.destination, trip.description, trip.start_date, trip.end_date, trip.people],
    )
    .map_err(err)?;
    if let Some(list) = &trip.participants {
        settlement::save_participants(&tx, id, list)?;
    }
    tx.commit().map_err(err)
}

pub(crate) fn save_note(conn: &Connection, id: i64, note: &str) -> Res<()> {
    ensure_exists(conn, id)?;
    conn.execute("UPDATE trips SET note = ?2 WHERE id = ?1", params![id, note.trim_end()]).map_err(err)?;
    Ok(())
}

pub(crate) fn archive_trip(conn: &Connection, id: i64, archived: bool) -> Res<()> {
    ensure_exists(conn, id)?;
    conn.execute(
        "UPDATE trips SET archived_at = CASE WHEN ?2 THEN COALESCE(archived_at, strftime('%Y-%m-%d %H:%M:%f', 'now')) END WHERE id = ?1",
        params![id, archived],
    )
    .map_err(err)?;
    Ok(())
}

pub(crate) fn remove_trip(conn: &mut Connection, id: i64) -> Res<()> {
    let tx = conn.transaction().map_err(err)?;
    ensure_exists(&tx, id)?;
    let repayments: Vec<i64> = tx
        .prepare("SELECT id FROM trip_settlements WHERE trip_id = ?1")
        .and_then(|mut stmt| stmt.query_map(params![id], |r| r.get(0))?.collect())
        .map_err(err)?;
    for repayment in repayments {
        settlement::unbook(&tx, repayment)?;
    }
    tx.execute(
        "DELETE FROM trip_cost_shares WHERE line_id IN (SELECT id FROM transaction_lines WHERE trip_id = ?1)",
        params![id],
    )
    .map_err(err)?;
    tx.execute("DELETE FROM trip_settlements WHERE trip_id = ?1", params![id]).map_err(err)?;
    move_to_general_categories(&tx, id)?;
    tx.execute("DELETE FROM trips WHERE id = ?1", params![id]).map_err(err)?;
    tx.commit().map_err(err)
}

const GENERAL_FALLBACK: [&str; 2] = ["Inne", "Other"];

fn move_to_general_categories(conn: &Connection, trip_id: i64) -> Res<()> {
    let mut stmt = conn
        .prepare(
            "SELECT l.id, c.name FROM transaction_lines l JOIN categories c ON c.id = l.category_id
             WHERE l.trip_id = ?1 AND c.scope = 'trip'",
        )
        .map_err(err)?;
    let lines: Vec<(i64, String)> =
        stmt.query_map(params![trip_id], |r| Ok((r.get(0)?, r.get(1)?))).map_err(err)?.collect::<rusqlite::Result<_>>().map_err(err)?;
    let general = |name: &str| -> Res<Option<i64>> {
        conn.query_row(
            "SELECT id FROM categories WHERE scope = 'general' AND kind = 'expense' AND archived_at IS NULL
               AND lower(trim(name)) = lower(trim(?1)) ORDER BY sort_order, id LIMIT 1",
            params![name],
            |r| r.get(0),
        )
        .optional()
        .map_err(err)
    };
    let mut fallback = None;
    for name in GENERAL_FALLBACK {
        if fallback.is_none() {
            fallback = general(name)?;
        }
    }
    for (line_id, name) in lines {
        let target = general(&name)?.or(fallback).ok_or("trip_delete_no_general_category")?;
        conn.execute("UPDATE transaction_lines SET category_id = ?2 WHERE id = ?1", params![line_id, target]).map_err(err)?;
    }
    Ok(())
}

pub(crate) fn query_trips(conn: &Connection, include_archived: bool, today: &str) -> rusqlite::Result<Vec<TripRow>> {
    let mut stmt = conn.prepare(
        "SELECT id, name, destination, start_date, end_date, people, archived_at IS NOT NULL FROM trips
         WHERE ?1 OR archived_at IS NULL",
    )?;
    let rows = stmt.query_map(params![include_archived], |r| {
        Ok((r.get::<_, i64>(0)?, r.get(1)?, r.get(2)?, r.get::<_, Option<String>>(3)?, r.get::<_, Option<String>>(4)?, r.get::<_, i64>(5)?, r.get(6)?))
    })?;
    let mut trips = Vec::new();
    for row in rows {
        let (id, name, destination, start_date, end_date, people, archived) = row?;
        let total = trip_totals(conn, id)?.total();
        let ended = ended(start_date.as_deref(), end_date.as_deref(), today);
        let days = trip_days(start_date.as_deref(), end_date.as_deref());
        let per_person_day = per_person_day(total, people, days);
        trips.push(TripRow { id, name, destination, start_date, end_date, people, total, per_person: divided(total, people), per_person_day, archived, ended });
    }
    trips.sort_by(|a, b| {
        a.ended.cmp(&b.ended).then_with(|| {
            if a.ended {
                b.start_date.cmp(&a.start_date)
            } else {
                a.start_date.is_none().cmp(&b.start_date.is_none()).then_with(|| a.start_date.cmp(&b.start_date))
            }
        })
        .then_with(|| a.name.cmp(&b.name))
    });
    Ok(trips)
}

pub(crate) fn query_trip(conn: &Connection, id: i64) -> Res<TripDetail> {
    type Header = (String, String, String, String, Option<String>, Option<String>, i64, bool);
    let row: Option<Header> = conn
        .query_row(
            "SELECT name, destination, description, note, start_date, end_date, people, archived_at IS NOT NULL FROM trips WHERE id = ?1",
            params![id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?)),
        )
        .optional()
        .map_err(err)?;
    let (name, destination, description, note, start_date, end_date, people, archived) = row.ok_or("trip_not_found")?;
    let totals = trip_totals(conn, id).map_err(err)?;
    let total = totals.total();
    let days = trip_days(start_date.as_deref(), end_date.as_deref());
    let linked_count: i64 = conn
        .query_row(
            "SELECT COUNT(DISTINCT transaction_id) FROM transaction_lines
             WHERE trip_id = ?1 AND transaction_id NOT IN (SELECT payment_transaction_id FROM trip_settlements WHERE payment_transaction_id IS NOT NULL)",
            params![id],
            |r| r.get(0),
        )
        .map_err(err)?;
    let outside_count: i64 = conn.query_row("SELECT COUNT(*) FROM trip_costs WHERE trip_id = ?1", params![id], |r| r.get(0)).map_err(err)?;
    let participants = costs::participants(conn, id).map_err(err)?;
    let costs = costs::trip_costs(conn, id).map_err(err)?;
    let settlement = settlement::settlement(conn, id, &participants, &costs).map_err(err)?;
    Ok(TripDetail {
        id,
        name,
        destination,
        description,
        note,
        start_date,
        end_date,
        people,
        archived,
        days,
        total,
        linked_total: totals.linked,
        outside_total: totals.outside,
        per_person: divided(total, people),
        per_day: days.map(|d| divided(total, d)),
        linked_count,
        outside_count,
        categories: category_totals(conn, &costs).map_err(err)?,
        participants,
        costs,
        settlement,
    })
}

fn category_totals(conn: &Connection, costs: &[costs::TripCost]) -> rusqlite::Result<Vec<CategoryTotal>> {
    let mut totals: Vec<(i64, CategoryTotal)> = Vec::new();
    for (category_id, name, amount) in costs.iter().flat_map(|cost| cost.category_parts()) {
        match totals.iter_mut().find(|(_, total)| total.category_id == category_id) {
            Some((_, total)) => total.amount += amount,
            None => {
                let order = match category_id {
                    Some(id) => conn.query_row("SELECT sort_order FROM categories WHERE id = ?1", params![id], |r| r.get(0)).optional()?.unwrap_or(i64::MAX),
                    None => i64::MAX,
                };
                totals.push((order, CategoryTotal { category_id, name, amount }));
            }
        }
    }
    totals.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.name.cmp(&b.1.name)));
    Ok(totals.into_iter().map(|(_, total)| total).filter(|total| total.amount != 0).collect())
}

#[tauri::command]
pub fn list_trips(state: State<Db>, include_archived: bool, today: String) -> Res<Vec<TripRow>> {
    with_db(&state, |conn| query_trips(conn, include_archived, &today))
}

#[tauri::command]
pub fn get_trip(state: State<Db>, id: i64) -> Res<TripDetail> {
    with_conn(&state, |conn| query_trip(conn, id))
}

#[tauri::command]
pub fn create_trip(state: State<Db>, input: TripInput) -> Res<i64> {
    with_conn(&state, |conn| insert_trip(conn, &input))
}

#[tauri::command]
pub fn update_trip(state: State<Db>, id: i64, input: TripInput) -> Res<()> {
    with_conn(&state, |conn| edit_trip(conn, id, &input))
}

#[tauri::command]
pub fn set_trip_note(state: State<Db>, id: i64, note: String) -> Res<()> {
    with_conn(&state, |conn| save_note(conn, id, &note))
}

#[tauri::command]
pub fn set_trip_archived(state: State<Db>, id: i64, archived: bool) -> Res<()> {
    with_conn(&state, |conn| archive_trip(conn, id, archived))
}

#[tauri::command]
pub fn delete_trip(state: State<Db>, id: i64) -> Res<()> {
    with_conn(&state, |conn| remove_trip(conn, id))
}

#[cfg(test)]
mod tests;
