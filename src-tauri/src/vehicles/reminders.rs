use super::fuel::{ensure_vehicle, readings};
use super::{MAX_ODOMETER_KM, MODULE_KEY};
use crate::assets::valid_date;
use crate::commands::{Db, Deleted, Res, delete_with_undo, deleted, err, read_settings, rows_of, with_conn};
use crate::dates;
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};
use tauri::State;

const KINDS: [&str; 5] = ["insurance", "inspection", "oil_service", "tyres", "other"];
pub(crate) const UPCOMING_DAYS: i64 = 30;
pub(crate) const UPCOMING_KM: i64 = 1000;
const MAX_REPEAT_MONTHS: i64 = 120;

#[derive(Deserialize, Clone, Debug, Default)]
pub struct ReminderInput {
    pub asset_id: i64,
    pub kind: String,
    pub title: String,
    pub due_date: Option<String>,
    pub due_odometer_km: Option<i64>,
    pub repeat_months: Option<i64>,
    pub repeat_km: Option<i64>,
    #[serde(default)]
    pub notes: String,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Reminder {
    pub id: i64,
    pub asset_id: i64,
    pub asset_name: String,
    pub kind: String,
    pub title: String,
    pub due_date: Option<String>,
    pub due_odometer_km: Option<i64>,
    pub repeat_months: Option<i64>,
    pub repeat_km: Option<i64>,
    pub done_at: Option<String>,
    pub done_odometer_km: Option<i64>,
    pub previous_id: Option<i64>,
    pub notes: String,
    pub status: Option<&'static str>,
    pub latest_odometer_km: Option<i64>,
    pub can_undo: bool,
    #[serde(skip)]
    pub acknowledged_status: Option<String>,
    pub seen: bool,
}

#[derive(Serialize, Debug)]
pub struct ReminderAlerts {
    pub unseen: usize,
    pub reminders: Vec<Reminder>,
}

#[derive(Serialize, Debug)]
pub struct ReminderList {
    pub latest_odometer_km: Option<i64>,
    pub reminders: Vec<Reminder>,
}

const SELECT: &str = "SELECT r.id, r.asset_id, a.name, r.kind, r.title, r.due_date, r.due_odometer_km, r.repeat_months, r.repeat_km,
                             r.done_at, r.done_odometer_km, r.previous_id, r.notes, r.acknowledged_status
                      FROM vehicle_reminders r JOIN assets a ON a.id = r.asset_id";

fn reminder(r: &Row) -> rusqlite::Result<Reminder> {
    Ok(Reminder {
        id: r.get(0)?,
        asset_id: r.get(1)?,
        asset_name: r.get(2)?,
        kind: r.get(3)?,
        title: r.get(4)?,
        due_date: r.get(5)?,
        due_odometer_km: r.get(6)?,
        repeat_months: r.get(7)?,
        repeat_km: r.get(8)?,
        done_at: r.get(9)?,
        done_odometer_km: r.get(10)?,
        previous_id: r.get(11)?,
        notes: r.get(12)?,
        status: None,
        latest_odometer_km: None,
        can_undo: false,
        acknowledged_status: r.get(13)?,
        seen: false,
    })
}

fn find(conn: &Connection, id: i64) -> Res<Reminder> {
    conn.query_row(&format!("{SELECT} WHERE r.id = ?1"), params![id], reminder).optional().map_err(err)?.ok_or_else(|| "not_found".into())
}

pub(crate) fn latest_odometer(conn: &Connection, asset_id: i64, today: &str) -> rusqlite::Result<Option<i64>> {
    Ok(readings(conn, asset_id)?.into_iter().filter(|(r, _)| r.date.as_str() <= today).map(|(r, _)| r.odometer_km).max())
}

fn rank(status: &str) -> u8 {
    match status {
        "overdue" => 2,
        "upcoming" => 1,
        _ => 0,
    }
}

pub(crate) fn status(reminder: &Reminder, latest_odometer_km: Option<i64>, today: &str) -> Option<&'static str> {
    if reminder.done_at.is_some() {
        return None;
    }
    let by_date = reminder.due_date.as_deref().map(|due| {
        if due < today {
            "overdue"
        } else if due <= dates::add_days(today, UPCOMING_DAYS).as_str() {
            "upcoming"
        } else {
            "scheduled"
        }
    });
    let by_km = match (reminder.due_odometer_km, latest_odometer_km) {
        (Some(due), Some(latest)) if latest >= due => Some("overdue"),
        (Some(due), Some(latest)) if latest >= due - UPCOMING_KM => Some("upcoming"),
        (Some(_), _) => Some("scheduled"),
        _ => None,
    };
    [by_date, by_km].into_iter().flatten().max_by_key(|s| rank(s))
}

fn with_status(mut reminder: Reminder, latest: Option<i64>, today: &str) -> Reminder {
    reminder.status = status(&reminder, latest, today);
    reminder.latest_odometer_km = latest;
    reminder.seen = reminder.status.is_some() && reminder.status == reminder.acknowledged_status.as_deref();
    reminder
}

fn order(a: &Reminder, b: &Reminder) -> std::cmp::Ordering {
    let key = |r: &Reminder| (r.done_at.is_some(), std::cmp::Reverse(r.status.map(rank)), r.due_date.clone().unwrap_or_else(|| "9999".into()), r.due_odometer_km, r.id);
    match (&a.done_at, &b.done_at) {
        (Some(x), Some(y)) => y.cmp(x).then(b.id.cmp(&a.id)),
        _ => key(a).cmp(&key(b)),
    }
}

#[tauri::command]
pub fn list_vehicle_reminders(state: State<Db>, asset_id: i64, today: String) -> Res<ReminderList> {
    with_conn(&state, |conn| query_reminders(conn, asset_id, &today))
}

pub(crate) fn query_reminders(conn: &Connection, asset_id: i64, today: &str) -> Res<ReminderList> {
    ensure_vehicle(conn, asset_id)?;
    let latest = latest_odometer(conn, asset_id, today).map_err(err)?;
    let mut reminders: Vec<Reminder> = conn
        .prepare(&format!("{SELECT} WHERE r.asset_id = ?1"))
        .and_then(|mut stmt| stmt.query_map(params![asset_id], reminder)?.collect::<rusqlite::Result<Vec<_>>>())
        .map_err(err)?
        .into_iter()
        .map(|r| with_status(r, latest, today))
        .collect();
    for item in reminders.iter_mut().filter(|r| r.done_at.is_some()) {
        item.can_undo = follow_ups_unchanged(conn, item)?;
    }
    reminders.sort_by(order);
    Ok(ReminderList { latest_odometer_km: latest, reminders })
}

fn validate(conn: &Connection, id: Option<i64>, input: &ReminderInput) -> Res<()> {
    ensure_vehicle(conn, input.asset_id)?;
    let archived: bool = conn.query_row("SELECT archived_at IS NOT NULL FROM assets WHERE id = ?1", params![input.asset_id], |r| r.get(0)).map_err(err)?;
    let same_vehicle = match id {
        Some(id) => find(conn, id)?.asset_id == input.asset_id,
        None => false,
    };
    if archived && !same_vehicle {
        return Err("vehicle_archived".into());
    }
    if !KINDS.contains(&input.kind.as_str()) {
        return Err("invalid_reminder_kind".into());
    }
    if input.title.trim().is_empty() {
        return Err("name_required".into());
    }
    if input.due_date.is_none() && input.due_odometer_km.is_none() {
        return Err("reminder_trigger_required".into());
    }
    if input.due_date.as_deref().is_some_and(|date| !valid_date(date)) {
        return Err("invalid_date".into());
    }
    if input.due_odometer_km.is_some_and(|km| !(0..=MAX_ODOMETER_KM).contains(&km)) {
        return Err("odometer_invalid".into());
    }
    if input.repeat_months.is_some_and(|months| !(1..=MAX_REPEAT_MONTHS).contains(&months)) || input.repeat_km.is_some_and(|km| !(1..=MAX_ODOMETER_KM).contains(&km)) {
        return Err("invalid_repeat".into());
    }
    if (input.repeat_months.is_some() && input.due_date.is_none()) || (input.repeat_km.is_some() && input.due_odometer_km.is_none()) {
        return Err("repeat_needs_trigger".into());
    }
    Ok(())
}

#[tauri::command]
pub fn save_vehicle_reminder(state: State<Db>, id: Option<i64>, input: ReminderInput) -> Res<i64> {
    with_conn(&state, |conn| save_reminder(conn, id, &input))
}

pub(crate) fn save_reminder(conn: &Connection, id: Option<i64>, input: &ReminderInput) -> Res<i64> {
    validate(conn, id, input)?;
    conn.execute(
        "INSERT INTO vehicle_reminders (id, asset_id, kind, title, due_date, due_odometer_km, repeat_months, repeat_km, notes)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
         ON CONFLICT(id) DO UPDATE SET asset_id = excluded.asset_id, kind = excluded.kind, title = excluded.title, due_date = excluded.due_date,
             due_odometer_km = excluded.due_odometer_km, repeat_months = excluded.repeat_months, repeat_km = excluded.repeat_km, notes = excluded.notes,
             acknowledged_status = NULL",
        params![id, input.asset_id, input.kind, input.title.trim(), input.due_date, input.due_odometer_km, input.repeat_months, input.repeat_km, input.notes.trim()],
    )
    .map_err(err)?;
    Ok(id.unwrap_or_else(|| conn.last_insert_rowid()))
}

#[tauri::command]
pub fn delete_vehicle_reminder(state: State<Db>, id: i64) -> Res<u64> {
    delete_with_undo(&state, |conn| remove_reminder(conn, id))
}

pub(crate) fn remove_reminder(conn: &mut Connection, id: i64) -> Res<Deleted> {
    find(conn, id)?;
    let rows = vec![rows_of(conn, "vehicle_reminders", "id", id)?];
    conn.execute("DELETE FROM vehicle_reminders WHERE id = ?1", params![id]).map_err(err)?;
    Ok(deleted("vehicle_reminder", rows, None))
}

struct Next {
    due_date: Option<String>,
    due_odometer_km: Option<i64>,
}

fn next_of(reminder: &Reminder, done_date: &str, done_odometer_km: Option<i64>) -> Option<Next> {
    if reminder.repeat_months.is_none() && reminder.repeat_km.is_none() {
        return None;
    }
    let due_date = reminder.repeat_months.zip(reminder.due_date.as_deref()).map(|(months, due)| {
        let from = if reminder.kind == "insurance" { due } else { done_date };
        dates::add_months(from, months, dates::parse(from).2)
    });
    let due_odometer_km = reminder.repeat_km.zip(reminder.due_odometer_km).map(|(km, due)| done_odometer_km.unwrap_or(due) + km);
    Some(Next { due_date, due_odometer_km })
}

#[tauri::command]
pub fn complete_vehicle_reminder(state: State<Db>, id: i64, date: Option<String>, odometer_km: Option<i64>, today: String) -> Res<Option<i64>> {
    with_conn(&state, |conn| complete_reminder(conn, id, date.as_deref(), odometer_km, &today))
}

pub(crate) fn complete_reminder(conn: &mut Connection, id: i64, date: Option<&str>, odometer_km: Option<i64>, today: &str) -> Res<Option<i64>> {
    let reminder = find(conn, id)?;
    if reminder.done_at.is_some() {
        return Err("reminder_done".into());
    }
    let date = date.unwrap_or(today);
    if !valid_date(date) {
        return Err("invalid_date".into());
    }
    if date > today {
        return Err("reminder_done_in_future".into());
    }
    if odometer_km.is_some_and(|km| !(0..=MAX_ODOMETER_KM).contains(&km)) {
        return Err("odometer_invalid".into());
    }
    let tx = conn.transaction().map_err(err)?;
    tx.execute("UPDATE vehicle_reminders SET done_at = ?2, done_odometer_km = ?3 WHERE id = ?1", params![id, date, odometer_km]).map_err(err)?;
    let next = match next_of(&reminder, date, odometer_km) {
        Some(next) => {
            tx.execute(
                "INSERT INTO vehicle_reminders (asset_id, kind, title, due_date, due_odometer_km, repeat_months, repeat_km, notes, previous_id)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    reminder.asset_id,
                    reminder.kind,
                    reminder.title,
                    next.due_date,
                    next.due_odometer_km,
                    reminder.repeat_months,
                    reminder.repeat_km,
                    reminder.notes,
                    id
                ],
            )
            .map_err(err)?;
            Some(tx.last_insert_rowid())
        }
        None => None,
    };
    tx.commit().map_err(err)?;
    Ok(next)
}

#[tauri::command]
pub fn undo_vehicle_reminder_done(state: State<Db>, id: i64) -> Res<()> {
    with_conn(&state, |conn| undo_done(conn, id))
}

fn follow_ups_unchanged(conn: &Connection, done: &Reminder) -> Res<bool> {
    let Some(done_at) = done.done_at.as_deref() else {
        return Ok(false);
    };
    let created: Vec<Reminder> =
        conn.prepare(&format!("{SELECT} WHERE r.previous_id = ?1")).and_then(|mut stmt| stmt.query_map(params![done.id], reminder)?.collect()).map_err(err)?;
    let expected = next_of(done, done_at, done.done_odometer_km);
    Ok(created.iter().all(|next| {
        expected.as_ref().is_some_and(|e| {
            next.done_at.is_none()
                && next.asset_id == done.asset_id
                && (&next.kind, &next.title, &next.notes) == (&done.kind, &done.title, &done.notes)
                && (next.repeat_months, next.repeat_km) == (done.repeat_months, done.repeat_km)
                && (&next.due_date, next.due_odometer_km) == (&e.due_date, e.due_odometer_km)
        })
    }))
}

pub(crate) fn undo_done(conn: &mut Connection, id: i64) -> Res<()> {
    let done = find(conn, id)?;
    if done.done_at.is_none() {
        return Err("reminder_not_done".into());
    }
    if !follow_ups_unchanged(conn, &done)? {
        return Err("reminder_changed".into());
    }
    let tx = conn.transaction().map_err(err)?;
    tx.execute("DELETE FROM vehicle_reminders WHERE previous_id = ?1", params![id]).map_err(err)?;
    tx.execute("UPDATE vehicle_reminders SET done_at = NULL, done_odometer_km = NULL WHERE id = ?1", params![id]).map_err(err)?;
    tx.commit().map_err(err)
}

#[tauri::command]
pub fn reminder_alerts(state: State<Db>, today: String) -> Res<ReminderAlerts> {
    with_conn(&state, |conn| query_alerts(conn, &today))
}

#[tauri::command]
pub fn mark_vehicle_reminders_seen(state: State<Db>, today: String) -> Res<()> {
    with_conn(&state, |conn| mark_seen(conn, &today))
}

pub(crate) fn mark_seen(conn: &Connection, today: &str) -> Res<()> {
    for alert in open_alerts(conn, today)? {
        conn.execute("UPDATE vehicle_reminders SET acknowledged_status = ?1 WHERE id = ?2", params![alert.status, alert.id]).map_err(err)?;
    }
    Ok(())
}

pub(crate) fn query_alerts(conn: &Connection, today: &str) -> Res<ReminderAlerts> {
    let reminders = open_alerts(conn, today)?;
    let unseen = reminders.iter().filter(|r| !r.seen).count();
    Ok(ReminderAlerts { unseen, reminders })
}

fn open_alerts(conn: &Connection, today: &str) -> Res<Vec<Reminder>> {
    if read_settings(conn).map_err(err)?.get(MODULE_KEY).is_none_or(|v| v != "1") {
        return Ok(Vec::new());
    }
    let open: Vec<Reminder> = conn
        .prepare(&format!("{SELECT} WHERE r.done_at IS NULL AND a.archived_at IS NULL AND a.role = 'vehicle'"))
        .and_then(|mut stmt| stmt.query_map([], reminder)?.collect())
        .map_err(err)?;
    let mut alerts = Vec::new();
    for item in open {
        let latest = latest_odometer(conn, item.asset_id, today).map_err(err)?;
        let item = with_status(item, latest, today);
        if item.status.is_some_and(|s| s != "scheduled") {
            alerts.push(item);
        }
    }
    alerts.sort_by(|a, b| order(a, b).then_with(|| a.asset_name.to_lowercase().cmp(&b.asset_name.to_lowercase())));
    Ok(alerts)
}
