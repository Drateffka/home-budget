use crate::assets::valid_date;
use crate::commands::{Db, Deleted, Res, delete_with_undo, deleted_rows, err, shift_month, with_conn};
use crate::dates;
use rusqlite::types::Value;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use tauri::State;

const AVERAGE_MONTHS: i64 = 12;
const MAX_GRACE_DAYS: i64 = 60;

fn step_months(frequency: &str) -> Option<i64> {
    match frequency {
        "monthly" => Some(1),
        "bimonthly" => Some(2),
        "quarterly" => Some(3),
        "yearly" => Some(12),
        _ => None,
    }
}

fn month_index(month: &str) -> i64 {
    let (year, mon, _) = dates::parse(month);
    year * 12 + mon - 1
}

pub fn due_date(active_from: &str, frequency: &str, due_day: i64, month: &str) -> Option<String> {
    let step = step_months(frequency)?;
    let offset = month_index(month) - month_index(active_from);
    if offset < 0 || offset % step != 0 {
        return None;
    }
    let (year, mon, _) = dates::parse(month);
    Some(dates::format(year, mon, due_day.clamp(1, dates::days_in_month(year, mon))))
}

pub fn twelve_month_average(conn: &Connection, asset_id: i64, category_id: i64, frequency: &str, month: &str) -> Res<i64> {
    let step = step_months(frequency).ok_or("invalid_frequency")?;
    let from = shift_month(month, -(AVERAGE_MONTHS as i32 - 1));
    let to = shift_month(month, 0);
    let total: i64 = conn
        .query_row(
            "SELECT COALESCE(SUM(base_amount), 0) FROM line_values
             WHERE asset_id = ?1 AND category_id = ?2 AND category_kind = 'expense' AND expense_class = 'operating'
               AND month BETWEEN ?3 AND ?4",
            params![asset_id, category_id, from, to],
            |r| r.get(0),
        )
        .map_err(err)?;
    let periods = AVERAGE_MONTHS / step;
    Ok((total as f64 / periods as f64).round() as i64)
}

#[derive(Serialize, Debug)]
pub struct BillSchedule {
    id: i64,
    asset_id: i64,
    asset_name: String,
    category_id: i64,
    category_name: String,
    frequency: String,
    due_day: i64,
    expected_amount: Option<i64>,
    grace_days: i64,
    active_from: String,
    active_to: Option<String>,
    average: i64,
    expected: i64,
    in_use: bool,
}

#[derive(Deserialize)]
pub struct BillScheduleInput {
    asset_id: i64,
    category_id: i64,
    frequency: String,
    due_day: i64,
    expected_amount: Option<i64>,
    grace_days: i64,
    active_from: String,
}

fn query_schedules(conn: &Connection, asset_id: Option<i64>, month: &str, today: &str) -> Res<Vec<BillSchedule>> {
    let mut stmt = conn
        .prepare(
            "SELECT b.id, b.asset_id, a.name, b.category_id, c.name, b.frequency, b.due_day, b.expected_amount, b.grace_days,
                    b.active_from, b.active_to
             FROM bill_schedules b JOIN assets a ON a.id = b.asset_id JOIN categories c ON c.id = b.category_id
             WHERE ?1 IS NULL OR b.asset_id = ?1
             ORDER BY a.name COLLATE NOCASE, c.name COLLATE NOCASE, b.active_from, b.id",
        )
        .map_err(err)?;
    let rows: Vec<BillSchedule> = stmt
        .query_map(params![asset_id], |r| {
            Ok(BillSchedule {
                id: r.get(0)?,
                asset_id: r.get(1)?,
                asset_name: r.get(2)?,
                category_id: r.get(3)?,
                category_name: r.get(4)?,
                frequency: r.get(5)?,
                due_day: r.get(6)?,
                expected_amount: r.get(7)?,
                grace_days: r.get(8)?,
                active_from: r.get(9)?,
                active_to: r.get(10)?,
                average: 0,
                expected: 0,
                in_use: false,
            })
        })
        .map_err(err)?
        .collect::<rusqlite::Result<_>>()
        .map_err(err)?;
    rows.into_iter()
        .map(|mut schedule| {
            schedule.average = twelve_month_average(conn, schedule.asset_id, schedule.category_id, &schedule.frequency, month)?;
            schedule.expected = schedule.expected_amount.unwrap_or(schedule.average);
            schedule.in_use = in_use(&schedule.active_from, &schedule.frequency, schedule.due_day, today);
            Ok(schedule)
        })
        .collect()
}

fn in_use(active_from: &str, frequency: &str, due_day: i64, today: &str) -> bool {
    due_date(active_from, frequency, due_day, active_from).is_some_and(|first| first.as_str() < today)
}

fn start_of_month(text: &str) -> Res<String> {
    let text = text.trim();
    let date = if text.len() == 7 { format!("{text}-01") } else { text.to_string() };
    if !valid_date(&date) {
        return Err("invalid_date".into());
    }
    Ok(format!("{}-01", &date[0..7]))
}

fn validate(conn: &Connection, id: Option<i64>, input: &BillScheduleInput, active_from: &str, active_to: Option<&str>) -> Res<()> {
    let asset: (String, String, bool) = conn
        .query_row("SELECT kind, role, archived_at IS NOT NULL FROM assets WHERE id = ?1", params![input.asset_id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })
        .optional()
        .map_err(err)?
        .ok_or("not_found")?;
    if !matches!(asset.0.as_str(), "real_estate" | "other") || asset.1 == "vehicle" {
        return Err("bill_asset_invalid".into());
    }
    if asset.2 && id.is_none() {
        return Err("asset_archived".into());
    }
    let current_category: Option<i64> = match id {
        Some(id) => Some(
            conn.query_row("SELECT category_id FROM bill_schedules WHERE id = ?1", params![id], |r| r.get(0))
                .optional()
                .map_err(err)?
                .ok_or("not_found")?,
        ),
        None => None,
    };
    let category: Option<(String, Option<String>, bool)> = conn
        .query_row("SELECT kind, expense_class, archived_at IS NOT NULL FROM categories WHERE id = ?1", params![input.category_id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })
        .optional()
        .map_err(err)?;
    let usable = category.is_some_and(|(kind, class, archived)| {
        kind == "expense" && class.as_deref().unwrap_or("operating") == "operating" && (!archived || current_category == Some(input.category_id))
    });
    if !usable {
        return Err("bill_category_invalid".into());
    }
    if step_months(&input.frequency).is_none() {
        return Err("invalid_frequency".into());
    }
    if !(1..=31).contains(&input.due_day) {
        return Err("invalid_due_day".into());
    }
    if input.expected_amount.is_some_and(|amount| amount < 0) {
        return Err("invalid_expected_amount".into());
    }
    if !(0..=MAX_GRACE_DAYS).contains(&input.grace_days) {
        return Err("invalid_grace_days".into());
    }
    let overlapping: bool = conn
        .query_row(
            "SELECT EXISTS (SELECT 1 FROM bill_schedules
             WHERE asset_id = ?1 AND category_id = ?2 AND id IS NOT ?3
               AND (active_to IS NULL OR active_to >= ?4) AND (?5 IS NULL OR active_from <= ?5))",
            params![input.asset_id, input.category_id, id, active_from, active_to],
            |r| r.get(0),
        )
        .map_err(err)?;
    if overlapping {
        return Err("bill_schedule_exists".into());
    }
    Ok(())
}

fn write_schedule(conn: &Connection, id: Option<i64>, input: &BillScheduleInput) -> Res<i64> {
    let active_from = start_of_month(&input.active_from)?;
    let active_to: Option<String> = match id {
        Some(id) => {
            let (asset_id, active_to): (i64, Option<String>) = conn
                .query_row("SELECT asset_id, active_to FROM bill_schedules WHERE id = ?1", params![id], |r| Ok((r.get(0)?, r.get(1)?)))
                .optional()
                .map_err(err)?
                .ok_or("not_found")?;
            if asset_id != input.asset_id {
                return Err("bill_asset_mismatch".into());
            }
            active_to
        }
        None => None,
    };
    validate(conn, id, input, &active_from, active_to.as_deref())?;
    match id {
        Some(id) => {
            let changed = conn
                .execute(
                    "UPDATE bill_schedules SET category_id = ?3, frequency = ?4, due_day = ?5, expected_amount = ?6, grace_days = ?7, active_from = ?8
                     WHERE id = ?1 AND asset_id = ?2",
                    params![id, input.asset_id, input.category_id, input.frequency, input.due_day, input.expected_amount, input.grace_days, active_from],
                )
                .map_err(err)?;
            if changed == 0 {
                return Err("not_found".into());
            }
            Ok(id)
        }
        None => {
            conn.execute(
                "INSERT INTO bill_schedules (asset_id, category_id, frequency, due_day, expected_amount, grace_days, active_from)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![input.asset_id, input.category_id, input.frequency, input.due_day, input.expected_amount, input.grace_days, active_from],
            )
            .map_err(err)?;
            Ok(conn.last_insert_rowid())
        }
    }
}

const COLUMNS: [&str; 9] = ["id", "asset_id", "category_id", "frequency", "due_day", "expected_amount", "grace_days", "active_from", "active_to"];

fn stored_row(conn: &Connection, id: i64) -> Res<Vec<Value>> {
    conn.query_row(&format!("SELECT {} FROM bill_schedules WHERE id = ?1", COLUMNS.join(", ")), params![id], |r| {
        (0..COLUMNS.len()).map(|i| r.get::<_, Value>(i)).collect()
    })
    .optional()
    .map_err(err)?
    .ok_or_else(|| "not_found".into())
}

fn end_if_used(conn: &Connection, id: i64, today: &str) -> Res<Option<String>> {
    let (active_from, frequency, due_day, active_to): (String, String, i64, Option<String>) = conn
        .query_row("SELECT active_from, frequency, due_day, active_to FROM bill_schedules WHERE id = ?1", params![id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })
        .optional()
        .map_err(err)?
        .ok_or("not_found")?;
    if !in_use(&active_from, &frequency, due_day, today) {
        return Ok(None);
    }
    if let Some(ended) = active_to {
        return Ok(Some(ended));
    }
    conn.execute("UPDATE bill_schedules SET active_to = ?2 WHERE id = ?1", params![id, today]).map_err(err)?;
    Ok(Some(today.to_string()))
}

fn delete_schedule(conn: &Connection, id: i64) -> Res<Deleted> {
    let row = stored_row(conn, id)?;
    conn.execute("DELETE FROM bill_schedules WHERE id = ?1", params![id]).map_err(err)?;
    Ok(deleted_rows("bill_schedule", "bill_schedules", &COLUMNS, vec![row]))
}

#[derive(Serialize, Debug)]
pub struct RemovedSchedule {
    token: Option<u64>,
    ended: Option<String>,
}

#[tauri::command]
pub fn list_bill_schedules(state: State<Db>, asset_id: Option<i64>, month: String, today: String) -> Res<Vec<BillSchedule>> {
    with_conn(&state, |conn| query_schedules(conn, asset_id, &month, &today))
}

#[tauri::command]
pub fn bill_average(state: State<Db>, asset_id: i64, category_id: i64, frequency: String, month: String) -> Res<i64> {
    with_conn(&state, |conn| twelve_month_average(conn, asset_id, category_id, &frequency, &month))
}

#[tauri::command]
pub fn create_bill_schedule(state: State<Db>, input: BillScheduleInput) -> Res<i64> {
    with_conn(&state, |conn| write_schedule(conn, None, &input))
}

#[tauri::command]
pub fn update_bill_schedule(state: State<Db>, id: i64, input: BillScheduleInput) -> Res<()> {
    with_conn(&state, |conn| write_schedule(conn, Some(id), &input).map(|_| ()))
}

#[tauri::command]
pub fn remove_bill_schedule(state: State<Db>, id: i64, today: String) -> Res<RemovedSchedule> {
    let ended = with_conn(&state, |conn| end_if_used(conn, id, &today))?;
    if ended.is_some() {
        return Ok(RemovedSchedule { token: None, ended });
    }
    let token = delete_with_undo(&state, |conn| delete_schedule(conn, id))?;
    Ok(RemovedSchedule { token: Some(token), ended: None })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    fn setup() -> Connection {
        db::open(std::path::Path::new(":memory:")).unwrap()
    }

    fn asset(conn: &Connection, name: &str, kind: &str, role: &str) -> i64 {
        conn.execute("INSERT INTO assets (kind, role, name, currency) VALUES (?1, ?2, ?3, 'PLN')", params![kind, role, name]).unwrap();
        conn.last_insert_rowid()
    }

    fn category(conn: &Connection, kind: &str, class: Option<&str>, name: &str) -> i64 {
        conn.execute("INSERT INTO categories (kind, expense_class, name) VALUES (?1, ?2, ?3)", params![kind, class, name]).unwrap();
        conn.last_insert_rowid()
    }

    fn account(conn: &Connection, currency: &str) -> i64 {
        conn.execute(
            "INSERT INTO accounts (name, type, currency, opening_balance, opening_date) VALUES (?1, 'current', ?2, 0, '2025-01-01')",
            params![format!("Account {currency}"), currency],
        )
        .unwrap();
        conn.last_insert_rowid()
    }

    fn spend(conn: &Connection, date: &str, account: i64, rate: f64, amount: i64, category: i64, asset: Option<i64>) {
        conn.execute(
            "INSERT INTO transactions (kind, date, description, account_id, amount, rate_to_base) VALUES ('expense', ?1, 'bill', ?2, ?3, ?4)",
            params![date, account, amount, rate],
        )
        .unwrap();
        let id = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO transaction_lines (transaction_id, amount, category_id, asset_id) VALUES (?1, ?2, ?3, ?4)",
            params![id, amount, category, asset],
        )
        .unwrap();
    }

    fn bill(asset_id: i64, category_id: i64) -> BillScheduleInput {
        BillScheduleInput {
            asset_id,
            category_id,
            frequency: "monthly".into(),
            due_day: 10,
            expected_amount: Some(54000),
            grace_days: 7,
            active_from: "2026-01".into(),
        }
    }

    #[test]
    fn due_dates_follow_the_start_month_and_clamp_the_day() {
        assert_eq!(due_date("2026-01-01", "monthly", 31, "2026-02"), Some("2026-02-28".into()));
        assert_eq!(due_date("2026-01-01", "monthly", 31, "2028-02"), Some("2028-02-29".into()));
        assert_eq!(due_date("2026-01-01", "monthly", 31, "2026-04"), Some("2026-04-30".into()));
        assert_eq!(due_date("2026-01-01", "monthly", 10, "2025-12"), None);
        assert_eq!(due_date("2026-01-01", "bimonthly", 20, "2026-03"), Some("2026-03-20".into()));
        assert_eq!(due_date("2026-01-01", "bimonthly", 20, "2026-04"), None);
        assert_eq!(due_date("2025-11-01", "quarterly", 15, "2026-02"), Some("2026-02-15".into()));
        assert_eq!(due_date("2025-11-01", "quarterly", 15, "2026-03"), None);
        assert_eq!(due_date("2025-03-01", "yearly", 15, "2026-03"), Some("2026-03-15".into()));
        assert_eq!(due_date("2025-03-01", "yearly", 15, "2026-09"), None);
        assert_eq!(due_date("2025-03-01", "weekly", 15, "2026-03"), None);
    }

    #[test]
    fn creates_lists_and_updates_schedules() {
        let conn = setup();
        let flat = asset(&conn, "Flat", "real_estate", "rental");
        let other = asset(&conn, "Garage", "other", "own_use");
        let gas = category(&conn, "expense", Some("operating"), "Gas");
        let power = category(&conn, "expense", Some("operating"), "Electricity");
        let id = write_schedule(&conn, None, &bill(flat, gas)).unwrap();
        write_schedule(&conn, None, &BillScheduleInput { expected_amount: None, ..bill(flat, power) }).unwrap();
        write_schedule(&conn, None, &bill(other, gas)).unwrap();

        let listed = query_schedules(&conn, Some(flat), "2026-11", "2026-11-29").unwrap();
        assert_eq!(listed.iter().map(|s| s.category_name.as_str()).collect::<Vec<_>>(), vec!["Electricity", "Gas"]);
        assert_eq!(listed[1].active_from, "2026-01-01");
        assert_eq!((listed[1].expected_amount, listed[1].expected), (Some(54000), 54000));
        assert_eq!((listed[0].expected_amount, listed[0].expected), (None, 0));
        assert_eq!(query_schedules(&conn, None, "2026-11", "2026-11-29").unwrap().len(), 3);

        let edited = BillScheduleInput { frequency: "quarterly".into(), due_day: 31, expected_amount: None, grace_days: 0, active_from: "2026-02-15".into(), ..bill(flat, gas) };
        write_schedule(&conn, Some(id), &edited).unwrap();
        let schedule = query_schedules(&conn, Some(flat), "2026-11", "2026-11-29").unwrap().into_iter().find(|s| s.id == id).unwrap();
        assert_eq!((schedule.frequency.as_str(), schedule.due_day, schedule.grace_days), ("quarterly", 31, 0));
        assert_eq!((schedule.expected_amount, schedule.active_from.as_str()), (None, "2026-02-01"));
        assert_eq!(write_schedule(&conn, Some(999), &bill(flat, gas)).unwrap_err(), "not_found");
        assert_eq!(write_schedule(&conn, Some(id), &bill(other, gas)).unwrap_err(), "bill_asset_mismatch");
    }

    #[test]
    fn validates_schedule_input() {
        let conn = setup();
        let flat = asset(&conn, "Flat", "real_estate", "rental");
        let car = asset(&conn, "Car", "vehicle", "vehicle");
        let gold = asset(&conn, "Gold", "precious_metal", "own_use");
        let gas = category(&conn, "expense", Some("operating"), "Gas");
        let roof = category(&conn, "expense", Some("capital"), "Roof");
        let rent = category(&conn, "income", None, "Rent");
        let old = category(&conn, "expense", Some("operating"), "Old");
        conn.execute("UPDATE categories SET archived_at = datetime('now') WHERE id = ?1", params![old]).unwrap();
        let check = |input: BillScheduleInput| write_schedule(&conn, None, &input).unwrap_err();
        assert_eq!(check(bill(999, gas)), "not_found");
        assert_eq!(check(bill(car, gas)), "bill_asset_invalid");
        assert_eq!(check(bill(gold, gas)), "bill_asset_invalid");
        for category_id in [roof, rent, old, 999] {
            assert_eq!(check(bill(flat, category_id)), "bill_category_invalid", "{category_id}");
        }
        assert_eq!(check(BillScheduleInput { frequency: "weekly".into(), ..bill(flat, gas) }), "invalid_frequency");
        assert_eq!(check(BillScheduleInput { due_day: 0, ..bill(flat, gas) }), "invalid_due_day");
        assert_eq!(check(BillScheduleInput { due_day: 32, ..bill(flat, gas) }), "invalid_due_day");
        assert_eq!(check(BillScheduleInput { expected_amount: Some(-1), ..bill(flat, gas) }), "invalid_expected_amount");
        assert_eq!(check(BillScheduleInput { grace_days: -1, ..bill(flat, gas) }), "invalid_grace_days");
        assert_eq!(check(BillScheduleInput { grace_days: 61, ..bill(flat, gas) }), "invalid_grace_days");
        for date in ["", "2026-13", "2026/01", "26-01", "2026-02-30"] {
            assert_eq!(check(BillScheduleInput { active_from: date.into(), ..bill(flat, gas) }), "invalid_date", "{date}");
        }
        assert!(write_schedule(&conn, None, &BillScheduleInput { expected_amount: Some(0), due_day: 31, grace_days: 60, ..bill(flat, gas) }).is_ok());
        assert_eq!(check(BillScheduleInput { frequency: "yearly".into(), active_from: "2027-05".into(), ..bill(flat, gas) }), "bill_schedule_exists");

        conn.execute("UPDATE assets SET archived_at = datetime('now') WHERE id = ?1", params![flat]).unwrap();
        let power = category(&conn, "expense", None, "Electricity");
        assert_eq!(check(bill(flat, power)), "asset_archived");
    }

    #[test]
    fn an_archived_category_stays_valid_on_its_own_schedule() {
        let conn = setup();
        let flat = asset(&conn, "Flat", "real_estate", "own_use");
        let gas = category(&conn, "expense", Some("operating"), "Gas");
        let water = category(&conn, "expense", Some("operating"), "Water");
        let id = write_schedule(&conn, None, &bill(flat, gas)).unwrap();
        let other = write_schedule(&conn, None, &bill(flat, water)).unwrap();
        conn.execute("UPDATE categories SET archived_at = datetime('now') WHERE id = ?1", params![gas]).unwrap();
        assert!(write_schedule(&conn, Some(id), &BillScheduleInput { due_day: 5, ..bill(flat, gas) }).is_ok());
        assert_eq!(write_schedule(&conn, Some(other), &bill(flat, gas)).unwrap_err(), "bill_category_invalid");
    }

    #[test]
    fn average_is_the_twelve_month_total_per_due_period() {
        let conn = setup();
        let flat = asset(&conn, "Flat", "real_estate", "rental");
        let other = asset(&conn, "Studio", "real_estate", "rental");
        let gas = category(&conn, "expense", Some("operating"), "Gas");
        let power = category(&conn, "expense", Some("operating"), "Electricity");
        let pln = account(&conn, "PLN");
        let eur = account(&conn, "EUR");
        spend(&conn, "2025-11-30", pln, 1.0, 99999, gas, Some(flat));
        spend(&conn, "2025-12-01", pln, 1.0, 23000, gas, Some(flat));
        spend(&conn, "2026-02-03", pln, 1.0, 21000, gas, Some(flat));
        spend(&conn, "2026-06-10", eur, 4.25, 4000, gas, Some(flat));
        spend(&conn, "2026-11-28", pln, 1.0, 18000, gas, Some(flat));
        spend(&conn, "2026-12-01", pln, 1.0, 77777, gas, Some(flat));
        spend(&conn, "2026-05-05", pln, 1.0, 50000, gas, Some(other));
        spend(&conn, "2026-05-05", pln, 1.0, 40000, power, Some(flat));
        spend(&conn, "2026-05-05", pln, 1.0, 30000, gas, None);
        let total = 23000 + 21000 + 17000 + 18000;
        assert_eq!(twelve_month_average(&conn, flat, gas, "monthly", "2026-11").unwrap(), (total as f64 / 12.0).round() as i64);
        assert_eq!(twelve_month_average(&conn, flat, gas, "bimonthly", "2026-11").unwrap(), (total as f64 / 6.0).round() as i64);
        assert_eq!(twelve_month_average(&conn, flat, gas, "quarterly", "2026-11").unwrap(), (total as f64 / 4.0).round() as i64);
        assert_eq!(twelve_month_average(&conn, flat, gas, "yearly", "2026-11").unwrap(), total);
        assert_eq!(twelve_month_average(&conn, flat, gas, "monthly", "2024-01").unwrap(), 0);
        assert_eq!(twelve_month_average(&conn, flat, gas, "weekly", "2026-11").unwrap_err(), "invalid_frequency");

        write_schedule(&conn, None, &BillScheduleInput { frequency: "quarterly".into(), expected_amount: None, ..bill(flat, gas) }).unwrap();
        let listed = query_schedules(&conn, Some(flat), "2026-11", "2026-11-29").unwrap();
        assert_eq!((listed[0].average, listed[0].expected), (19750, 19750));
    }

    #[test]
    fn removing_deletes_unused_schedules_and_ends_used_ones() {
        let mut conn = setup();
        let flat = asset(&conn, "Flat", "real_estate", "rental");
        let gas = category(&conn, "expense", Some("operating"), "Gas");
        let water = category(&conn, "expense", Some("operating"), "Water");
        let fresh = write_schedule(&conn, None, &BillScheduleInput { active_from: "2026-11".into(), due_day: 30, ..bill(flat, water) }).unwrap();
        let used = write_schedule(&conn, None, &BillScheduleInput { active_from: "2026-11".into(), due_day: 5, ..bill(flat, gas) }).unwrap();
        let listed = query_schedules(&conn, Some(flat), "2026-11", "2026-11-29").unwrap();
        assert_eq!(listed.iter().map(|s| (s.id, s.in_use)).collect::<Vec<_>>(), vec![(used, true), (fresh, false)]);

        assert_eq!(end_if_used(&conn, fresh, "2026-11-29").unwrap(), None);
        let deleted = delete_schedule(&conn, fresh).unwrap();
        assert_eq!(query_schedules(&conn, Some(flat), "2026-11", "2026-11-29").unwrap().len(), 1);
        let mut log = crate::commands::UndoLog::default();
        let token = log.push("p", deleted);
        log.undo(&mut conn, "p", token).unwrap();
        let restored = query_schedules(&conn, Some(flat), "2026-11", "2026-11-29").unwrap();
        assert_eq!(restored.iter().find(|s| s.id == fresh).map(|s| (s.due_day, s.active_from.as_str())), Some((30, "2026-11-01")));

        assert_eq!(end_if_used(&conn, used, "2026-11-29").unwrap(), Some("2026-11-29".into()));
        assert_eq!(end_if_used(&conn, used, "2026-12-03").unwrap(), Some("2026-11-29".into()));
        let ended = query_schedules(&conn, Some(flat), "2026-11", "2026-12-03").unwrap().into_iter().find(|s| s.id == used).unwrap();
        assert_eq!(ended.active_to.as_deref(), Some("2026-11-29"));
        assert_eq!(write_schedule(&conn, None, &bill(flat, gas)).unwrap_err(), "bill_schedule_exists");
        assert_eq!(write_schedule(&conn, None, &BillScheduleInput { active_from: "2026-11".into(), ..bill(flat, gas) }).unwrap_err(), "bill_schedule_exists");
        assert!(write_schedule(&conn, None, &BillScheduleInput { active_from: "2026-12".into(), ..bill(flat, gas) }).is_ok());
        assert!(write_schedule(&conn, Some(used), &BillScheduleInput { due_day: 6, active_from: "2026-10".into(), ..bill(flat, gas) }).is_ok());
        assert_eq!(end_if_used(&conn, 999, "2026-11-29").unwrap_err(), "not_found");
        assert_eq!(delete_schedule(&conn, 999).unwrap_err(), "not_found");
    }

    #[test]
    fn categories_with_schedules_cannot_be_deleted_and_merge_moves_them() {
        let mut conn = setup();
        let flat = asset(&conn, "Flat", "real_estate", "rental");
        let gas = category(&conn, "expense", Some("operating"), "Gas");
        let heating = category(&conn, "expense", Some("operating"), "Heating");
        let id = write_schedule(&conn, None, &bill(flat, gas)).unwrap();
        assert_eq!(crate::commands::remove_category(&mut conn, gas).unwrap_err(), "category_in_use");
        crate::commands::merge(&mut conn, gas, heating).unwrap();
        let moved = query_schedules(&conn, Some(flat), "2026-11", "2026-11-29").unwrap();
        assert_eq!(moved.iter().map(|s| (s.id, s.category_id)).collect::<Vec<_>>(), vec![(id, heating)]);
    }

    #[test]
    fn merge_is_refused_when_both_categories_expect_a_bill_on_one_property_at_the_same_time() {
        let mut conn = setup();
        let flat = asset(&conn, "Flat", "real_estate", "rental");
        let studio = asset(&conn, "Studio", "real_estate", "rental");
        let gas = category(&conn, "expense", Some("operating"), "Gas");
        let heating = category(&conn, "expense", Some("operating"), "Heating");
        let water = category(&conn, "expense", Some("operating"), "Water");
        let old_gas = write_schedule(&conn, None, &bill(flat, gas)).unwrap();
        write_schedule(&conn, None, &BillScheduleInput { active_from: "2026-12".into(), ..bill(flat, heating) }).unwrap();
        write_schedule(&conn, None, &bill(studio, water)).unwrap();
        assert_eq!(crate::commands::merge(&mut conn, gas, heating).unwrap_err(), "merge_bill_conflict");
        assert_eq!(crate::commands::merge(&mut conn, heating, gas).unwrap_err(), "merge_bill_conflict");
        let unchanged = query_schedules(&conn, None, "2026-11", "2026-11-29").unwrap();
        assert_eq!(unchanged.iter().find(|s| s.id == old_gas).map(|s| s.category_id), Some(gas));
        let archived: bool = conn.query_row("SELECT archived_at IS NOT NULL FROM categories WHERE id = ?1", params![gas], |r| r.get(0)).unwrap();
        assert!(!archived);

        end_if_used(&conn, old_gas, "2026-11-29").unwrap();
        crate::commands::merge(&mut conn, gas, heating).unwrap();
        crate::commands::merge(&mut conn, water, heating).unwrap();
        let merged = query_schedules(&conn, None, "2026-11", "2026-11-29").unwrap();
        assert!(merged.iter().all(|s| s.category_id == heating));
        assert_eq!(merged.len(), 3);
    }

    #[test]
    fn updating_cannot_move_a_schedule_to_another_property() {
        let conn = setup();
        let flat = asset(&conn, "Flat", "real_estate", "rental");
        let studio = asset(&conn, "Studio", "real_estate", "rental");
        let gas = category(&conn, "expense", Some("operating"), "Gas");
        let id = write_schedule(&conn, None, &bill(flat, gas)).unwrap();
        assert_eq!(write_schedule(&conn, Some(id), &bill(studio, gas)).unwrap_err(), "bill_asset_mismatch");
    }
}
