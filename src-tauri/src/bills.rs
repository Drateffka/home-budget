use crate::assets::valid_date;
use crate::commands::{Db, Deleted, Res, delete_with_undo, deleted_rows, err, shift_month, with_conn};
use crate::dates;
use crate::recurring::{self, BillRule};
use rusqlite::types::Value;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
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
    Some(clamped_due(month, due_day))
}

fn clamped_due(month: &str, due_day: i64) -> String {
    let (year, mon, _) = dates::parse(month);
    dates::format(year, mon, due_day.clamp(1, dates::days_in_month(year, mon)))
}

fn period_average(conn: &Connection, schedule: &BoardSchedule, month: &str, today: &str) -> Res<i64> {
    let months = [start_of_month(month)?[0..7].to_string()];
    Ok(ledger(conn, schedule, &months, today)?.average(schedule, &months[0]))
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
    recurring: Vec<PayingRule>,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct PayingRule {
    rule_id: i64,
    description: String,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct DueOccurrence {
    rule_id: i64,
    date: String,
    description: String,
}

fn paying_rules(rules: &[BillRule], asset_id: i64, category_id: i64) -> Vec<PayingRule> {
    rules
        .iter()
        .filter(|rule| rule.targets.contains(&(asset_id, category_id)))
        .map(|rule| PayingRule { rule_id: rule.rule_id, description: rule.description.clone() })
        .collect()
}

fn due_occurrence(rules: &[BillRule], asset_id: i64, category_id: i64, from: &str, to: &str) -> Option<DueOccurrence> {
    rules
        .iter()
        .filter(|rule| rule.targets.contains(&(asset_id, category_id)))
        .flat_map(|rule| {
            rule.due.iter().filter(|date| date.as_str() >= from && date.as_str() <= to).map(|date| DueOccurrence {
                rule_id: rule.rule_id,
                date: date.clone(),
                description: rule.description.clone(),
            })
        })
        .min_by(|a, b| a.date.cmp(&b.date).then(a.rule_id.cmp(&b.rule_id)))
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
                recurring: Vec::new(),
            })
        })
        .map_err(err)?
        .collect::<rusqlite::Result<_>>()
        .map_err(err)?;
    let rules = recurring::bill_rules(conn, today)?;
    rows.into_iter()
        .map(|mut schedule| {
            if schedule.active_to.is_none() {
                schedule.recurring = paying_rules(&rules, schedule.asset_id, schedule.category_id);
            }
            let reference = BoardSchedule {
                id: schedule.id,
                asset_id: schedule.asset_id,
                asset_name: String::new(),
                category_id: schedule.category_id,
                category_name: String::new(),
                frequency: schedule.frequency.clone(),
                due_day: schedule.due_day,
                expected_amount: schedule.expected_amount,
                grace_days: schedule.grace_days,
                active_from: schedule.active_from.clone(),
                active_to: schedule.active_to.clone(),
            };
            schedule.average = period_average(conn, &reference, month, today)?;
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
        .query_row("SELECT kind, expense_class, archived_at IS NOT NULL FROM categories WHERE id = ?1 AND scope = 'property'", params![input.category_id], |r| {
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
pub fn bill_average(state: State<Db>, schedule_id: Option<i64>, input: BillScheduleInput, month: String, today: String) -> Res<i64> {
    with_conn(&state, |conn| draft_average(conn, schedule_id, &input, &month, &today))
}

fn draft_average(conn: &Connection, schedule_id: Option<i64>, input: &BillScheduleInput, month: &str, today: &str) -> Res<i64> {
    step_months(&input.frequency).ok_or("invalid_frequency")?;
    if !(1..=31).contains(&input.due_day) {
        return Err("invalid_due_day".into());
    }
    if !(0..=MAX_GRACE_DAYS).contains(&input.grace_days) {
        return Err("invalid_grace_days".into());
    }
    let draft = BoardSchedule {
        id: schedule_id.unwrap_or(0),
        asset_id: input.asset_id,
        asset_name: String::new(),
        category_id: input.category_id,
        category_name: String::new(),
        frequency: input.frequency.clone(),
        due_day: input.due_day,
        expected_amount: None,
        grace_days: input.grace_days,
        active_from: start_of_month(&input.active_from)?,
        active_to: None,
    };
    period_average(conn, &draft, month, today)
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

const UNUSUAL_PERCENT: i64 = 20;
const MAX_BOARD_PERIODS: i64 = 24;

struct BoardSchedule {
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
}

#[derive(Serialize, Debug)]
pub struct BillCell {
    month: String,
    status: &'static str,
    due_date: Option<String>,
    deadline: Option<String>,
    window_start: Option<String>,
    window_end: Option<String>,
    paid: Option<i64>,
    expected: i64,
    recurring: Option<DueOccurrence>,
    payments: Vec<BillPayment>,
    move_to: Vec<String>,
    acknowledged: bool,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct BillPayment {
    transaction_id: i64,
    date: String,
    description: String,
    amount: i64,
    manual: bool,
}

#[derive(Serialize, Debug)]
pub struct BoardRow {
    schedule_id: i64,
    asset_id: i64,
    asset_name: String,
    category_id: i64,
    category_name: String,
    frequency: String,
    due_day: i64,
    grace_days: i64,
    expected_amount: Option<i64>,
    active_to: Option<String>,
    cells: Vec<BillCell>,
    amounts: Vec<i64>,
}

#[derive(Serialize, Debug)]
pub struct PaidRow {
    asset_id: i64,
    asset_name: String,
    category_id: i64,
    category_name: String,
    amounts: Vec<i64>,
}

#[derive(Serialize, Debug)]
pub struct BillsBoard {
    schedules: i64,
    months: Vec<String>,
    rows: Vec<BoardRow>,
    paid: Vec<PaidRow>,
    problems: Vec<BillProblem>,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct BillProblem {
    schedule_id: i64,
    asset_id: i64,
    asset_name: String,
    category_name: String,
    month: String,
    status: &'static str,
}

#[derive(Deserialize, Debug)]
pub struct BillProblemKey {
    schedule_id: i64,
    month: String,
    status: String,
}

fn is_problem(status: &str) -> bool {
    status == "missing" || status == "unusual"
}

fn is_unusual(paid: i64, expected: i64) -> bool {
    expected > 0 && (paid - expected).abs() * 100 > expected * UNUSUAL_PERCENT
}

fn due_in(schedule: &BoardSchedule, month: &str) -> Option<String> {
    let due = due_date(&schedule.active_from, &schedule.frequency, schedule.due_day, month)?;
    match &schedule.active_to {
        Some(end) if due.as_str() > end.as_str() => None,
        _ => Some(due),
    }
}

struct Payment {
    transaction_id: i64,
    date: String,
    description: String,
    amount: i64,
    period: Option<String>,
}

fn schedule_payments(conn: &Connection, schedule: &BoardSchedule, from: &str, to: &str) -> Res<Vec<Payment>> {
    let mut stmt = conn
        .prepare(
            "SELECT v.transaction_id, MIN(v.date), t.description, SUM(v.base_amount)
             FROM line_values v JOIN transactions t ON t.id = v.transaction_id
             WHERE v.asset_id = ?1 AND v.category_id = ?2 AND v.category_kind = 'expense' AND v.expense_class = 'operating'
               AND (v.date BETWEEN ?3 AND ?4 OR v.transaction_id IN (SELECT transaction_id FROM bill_payment_overrides WHERE schedule_id = ?5))
             GROUP BY v.transaction_id
             HAVING SUM(v.base_amount) > 0
             ORDER BY MIN(v.date), v.transaction_id",
        )
        .map_err(err)?;
    stmt.query_map(params![schedule.asset_id, schedule.category_id, from, to, schedule.id], |r| {
        Ok(Payment { transaction_id: r.get(0)?, date: r.get(1)?, description: r.get(2)?, amount: r.get(3)?, period: None })
    })
    .map_err(err)?
    .collect::<rusqlite::Result<_>>()
    .map_err(err)
}

fn deadline_of(month: &str, due_day: i64, grace_days: i64) -> String {
    dates::add_days(&clamped_due(month, due_day), grace_days)
}

fn window_end_of(month: &str, due_day: i64, grace_days: i64) -> String {
    let deadline = deadline_of(month, due_day, grace_days);
    let month_end = clamped_due(month, 31);
    deadline.max(month_end)
}

fn window_start_of(month: &str, step: i64, due_day: i64, grace_days: i64) -> String {
    dates::add_days(&window_end_of(&shift_month(month, -(step as i32)), due_day, grace_days), 1)
}

struct Period {
    month: String,
    due: String,
    window_start: String,
    window_end: String,
    expected: i64,
    skipped: bool,
    paid: i64,
    assigned: Vec<(usize, bool)>,
}

impl Period {
    fn settled(&self) -> bool {
        !self.assigned.is_empty() && (self.expected == 0 || self.paid * 100 >= self.expected * (100 - UNUSUAL_PERCENT))
    }

    fn assign(&mut self, index: usize, amount: i64, manual: bool) {
        self.assigned.push((index, manual));
        self.paid += amount;
    }
}

struct Ledger {
    step: i64,
    payments: Vec<Payment>,
    periods: Vec<Period>,
    skips: Vec<String>,
    today: String,
}

impl Ledger {
    fn expected(&self, schedule: &BoardSchedule, month: &str) -> i64 {
        schedule.expected_amount.unwrap_or_else(|| self.average(schedule, month))
    }

    fn average(&self, schedule: &BoardSchedule, month: &str) -> i64 {
        let (due_day, grace_days) = (schedule.due_day, schedule.grace_days);
        let (mut total, mut counted) = (0, 0);
        for back in 1..=AVERAGE_MONTHS {
            let earlier = shift_month(month, -(back as i32));
            if due_in(schedule, &earlier).is_none() {
                continue;
            }
            let start = window_start_of(&earlier, self.step, due_day, grace_days);
            let end = window_end_of(&earlier, due_day, grace_days);
            let paid: Vec<i64> = self.payments.iter().filter(|p| p.date >= start && p.date <= end).map(|p| p.amount).collect();
            let overdue = self.today > deadline_of(&earlier, due_day, grace_days);
            if !paid.is_empty() || (overdue && !self.skips.contains(&earlier)) {
                total += paid.iter().sum::<i64>();
                counted += 1;
            }
        }
        if counted == 0 {
            return 0;
        }
        (total as f64 / counted as f64).round() as i64
    }
}

fn ledger(conn: &Connection, schedule: &BoardSchedule, months: &[String], today: &str) -> Res<Ledger> {
    let step = step_months(&schedule.frequency).ok_or("invalid_frequency")?;
    let (due_day, grace_days) = (schedule.due_day, schedule.grace_days);
    let first_month = schedule.active_from[0..7].to_string();
    let end = shift_month(&months[months.len() - 1], step as i32);
    let earliest_month = months[0].as_str().min(first_month.as_str());
    let from = window_start_of(&shift_month(earliest_month, -(AVERAGE_MONTHS as i32)), step, due_day, grace_days);
    let to = window_end_of(&end, due_day, grace_days);
    let payments = schedule_payments(conn, schedule, &from, &to)?;
    let skips: Vec<String> = conn
        .prepare("SELECT period FROM bill_skips WHERE schedule_id = ?1")
        .and_then(|mut stmt| stmt.query_map(params![schedule.id], |r| r.get(0))?.collect())
        .map_err(err)?;
    let overrides: Vec<(i64, String)> = conn
        .prepare("SELECT transaction_id, period FROM bill_payment_overrides WHERE schedule_id = ?1")
        .and_then(|mut stmt| stmt.query_map(params![schedule.id], |r| Ok((r.get(0)?, r.get(1)?)))?.collect())
        .map_err(err)?;
    let mut ledger = Ledger { step, payments, periods: Vec::new(), skips, today: today.to_string() };
    let mut month = first_month;
    while month <= end {
        let Some(due) = due_in(schedule, &month) else { break };
        let expected = ledger.expected(schedule, &month);
        ledger.periods.push(Period {
            window_start: window_start_of(&month, step, due_day, grace_days),
            window_end: window_end_of(&month, due_day, grace_days),
            skipped: ledger.skips.contains(&month),
            month: month.clone(),
            due,
            expected,
            paid: 0,
            assigned: Vec::new(),
        });
        month = shift_month(&month, step as i32);
    }
    let mut manual = Vec::new();
    for index in 0..ledger.payments.len() {
        let (transaction_id, amount) = (ledger.payments[index].transaction_id, ledger.payments[index].amount);
        if let Some((_, period)) = overrides.iter().find(|(id, period)| *id == transaction_id && due_in(schedule, period).is_some()) {
            ledger.payments[index].period = Some(period.clone());
            manual.push((index, period.clone()));
            continue;
        }
        let date = ledger.payments[index].date.as_str();
        let Some(home) = ledger.periods.iter().position(|p| p.window_start.as_str() <= date && date <= p.window_end.as_str()) else { continue };
        let periods = &ledger.periods;
        let ahead = home + 1 < periods.len() && !periods[home].skipped && periods[home].settled() && !periods[home + 1].skipped && !periods[home + 1].settled();
        let target = if ahead { home + 1 } else { home };
        ledger.payments[index].period = Some(ledger.periods[target].month.clone());
        ledger.periods[target].assign(index, amount, false);
    }
    for (index, period) in manual {
        let amount = ledger.payments[index].amount;
        if let Some(target) = ledger.periods.iter_mut().find(|p| p.month == period) {
            target.assign(index, amount, true);
        }
    }
    Ok(ledger)
}

fn period_cell(schedule: &BoardSchedule, ledger: &Ledger, rules: &[BillRule], month: &str, today: &str) -> BillCell {
    let Some(period) = ledger.periods.iter().find(|p| p.month == month) else {
        return BillCell {
            month: month.to_string(),
            status: "none",
            due_date: None,
            deadline: None,
            window_start: None,
            window_end: None,
            paid: None,
            expected: ledger.expected(schedule, month),
            recurring: None,
            payments: Vec::new(),
            move_to: Vec::new(),
            acknowledged: false,
        };
    };
    let deadline = deadline_of(month, schedule.due_day, schedule.grace_days);
    let mut payments: Vec<BillPayment> = period
        .assigned
        .iter()
        .map(|&(index, manual)| {
            let payment = &ledger.payments[index];
            BillPayment {
                transaction_id: payment.transaction_id,
                date: payment.date.clone(),
                description: payment.description.clone(),
                amount: payment.amount,
                manual,
            }
        })
        .collect();
    payments.sort_by(|a, b| a.date.cmp(&b.date).then(a.transaction_id.cmp(&b.transaction_id)));
    let paid = !payments.is_empty();
    let late = payments.first().is_some_and(|first| first.date > deadline);
    let status = if period.skipped {
        "skipped"
    } else if paid && is_unusual(period.paid, period.expected) {
        "unusual"
    } else if late {
        "late"
    } else if paid {
        "paid"
    } else if today > deadline.as_str() {
        "missing"
    } else {
        "pending"
    };
    let recurring = match status {
        "missing" | "pending" if schedule.active_to.is_none() => due_occurrence(rules, schedule.asset_id, schedule.category_id, &period.window_start, &period.window_end),
        _ => None,
    };
    let move_to = if paid {
        [-2, -1, 1, 2].iter().map(|k| shift_month(month, (k * ledger.step) as i32)).filter(|m| due_in(schedule, m).is_some()).collect()
    } else {
        Vec::new()
    };
    BillCell {
        month: month.to_string(),
        status,
        due_date: Some(period.due.clone()),
        deadline: Some(deadline),
        window_start: Some(period.window_start.clone()),
        window_end: Some(period.window_end.clone()),
        paid: paid.then_some(period.paid),
        expected: period.expected,
        recurring,
        payments,
        move_to,
        acknowledged: false,
    }
}

fn board_schedules(conn: &Connection, first: &str, last: &str, asset_id: Option<i64>) -> Res<Vec<BoardSchedule>> {
    let mut stmt = conn
        .prepare(
            "SELECT b.id, b.asset_id, a.name, b.category_id, c.name, b.frequency, b.due_day, b.expected_amount, b.grace_days,
                    b.active_from, b.active_to
             FROM bill_schedules b JOIN assets a ON a.id = b.asset_id JOIN categories c ON c.id = b.category_id
             WHERE (CASE WHEN ?3 IS NULL THEN a.archived_at IS NULL ELSE b.asset_id = ?3 END) AND substr(b.active_from, 1, 7) <= ?2
               AND (b.active_to IS NULL OR substr(b.active_to, 1, 7) >= ?1)
             ORDER BY a.name COLLATE NOCASE, c.name COLLATE NOCASE, b.active_from, b.id",
        )
        .map_err(err)?;
    stmt.query_map(params![first, last, asset_id], |r| {
        Ok(BoardSchedule {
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
        })
    })
    .map_err(err)?
    .collect::<rusqlite::Result<_>>()
    .map_err(err)
}

fn unclaimed_costs(conn: &Connection, months: &[String], asset_id: Option<i64>, claimed: &BTreeSet<(i64, i64, i64)>) -> Res<Vec<PaidRow>> {
    let mut stmt = conn
        .prepare(
            "SELECT v.asset_id, a.name, v.category_id, c.name, v.month, SUM(v.base_amount), v.transaction_id
             FROM line_values v JOIN assets a ON a.id = v.asset_id JOIN categories c ON c.id = v.category_id
             WHERE v.month BETWEEN ?1 AND ?2 AND v.category_kind = 'expense' AND v.expense_class = 'operating'
               AND a.kind IN ('real_estate', 'other') AND a.role IN ('rental', 'own_use')
               AND (CASE WHEN ?3 IS NULL THEN a.archived_at IS NULL OR substr(a.archived_at, 1, 7) >= v.month ELSE a.id = ?3 END)
             GROUP BY v.asset_id, v.category_id, v.transaction_id
             HAVING SUM(v.base_amount) <> 0
             ORDER BY a.name COLLATE NOCASE, a.id, c.name COLLATE NOCASE, c.id",
        )
        .map_err(err)?;
    let lines = stmt
        .query_map(params![months[0], months[months.len() - 1], asset_id], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?, r.get::<_, String>(3)?, r.get::<_, String>(4)?, r.get::<_, i64>(5)?, r.get::<_, i64>(6)?))
        })
        .map_err(err)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(err)?;
    let mut rows: Vec<PaidRow> = Vec::new();
    for (asset_id, asset_name, category_id, category_name, month, amount, transaction_id) in lines {
        if claimed.contains(&(asset_id, category_id, transaction_id)) {
            continue;
        }
        if rows.last().is_none_or(|row| row.asset_id != asset_id || row.category_id != category_id) {
            rows.push(PaidRow { asset_id, asset_name, category_id, category_name, amounts: vec![0; months.len()] });
        }
        if let (Some(row), Some(index)) = (rows.last_mut(), months.iter().position(|m| *m == month)) {
            row.amounts[index] += amount;
        }
    }
    rows.retain(|row| row.amounts.iter().any(|&amount| amount != 0));
    Ok(rows)
}

fn covers(row: &BoardRow, active_from: &str, month: &str) -> bool {
    active_from[0..7] <= *month && row.active_to.as_ref().is_none_or(|end| end[0..7] >= *month)
}

fn share_costs(rows: &mut [BoardRow], starts: &[String], costs: Vec<PaidRow>, months: &[String]) -> Vec<PaidRow> {
    let mut rest = Vec::new();
    for line in costs {
        let owners: Vec<usize> = (0..rows.len()).filter(|&i| rows[i].asset_id == line.asset_id && rows[i].category_id == line.category_id).collect();
        let Some(&latest) = owners.last() else {
            rest.push(line);
            continue;
        };
        for (index, month) in months.iter().enumerate() {
            let owner = owners.iter().rev().copied().find(|&i| covers(&rows[i], &starts[i], month)).unwrap_or(latest);
            rows[owner].amounts[index] += line.amounts[index];
        }
    }
    rest
}

pub fn board(conn: &Connection, month: &str, periods: i64, today: &str, asset_id: Option<i64>) -> Res<BillsBoard> {
    let month = start_of_month(month)?[0..7].to_string();
    let periods = periods.clamp(1, MAX_BOARD_PERIODS);
    let months: Vec<String> = (0..periods).rev().map(|back| shift_month(&month, -(back as i32))).collect();
    let schedules: i64 = conn.query_row("SELECT COUNT(*) FROM bill_schedules", [], |r| r.get(0)).map_err(err)?;
    let rules = recurring::bill_rules(conn, today)?;
    let schedules_shown = board_schedules(conn, &months[0], &month, asset_id)?;
    let starts: Vec<String> = schedules_shown.iter().map(|s| s.active_from.clone()).collect();
    let mut claimed = BTreeSet::new();
    let mut rows = schedules_shown
        .into_iter()
        .map(|schedule| {
            let ledger = ledger(conn, &schedule, &months, today)?;
            claimed.extend(ledger.payments.iter().filter(|p| p.period.is_some()).map(|p| (schedule.asset_id, schedule.category_id, p.transaction_id)));
            let acknowledged = acknowledgements(conn, schedule.id)?;
            let cells = months
                .iter()
                .map(|m| {
                    let mut cell = period_cell(&schedule, &ledger, &rules, m, today);
                    cell.acknowledged = is_problem(cell.status) && acknowledged.iter().any(|(period, status)| *period == cell.month && status == cell.status);
                    cell
                })
                .collect::<Vec<BillCell>>();
            let amounts = cells.iter().map(|cell| cell.paid.unwrap_or(0)).collect();
            Ok(BoardRow {
                schedule_id: schedule.id,
                asset_id: schedule.asset_id,
                asset_name: schedule.asset_name,
                category_id: schedule.category_id,
                category_name: schedule.category_name,
                frequency: schedule.frequency,
                due_day: schedule.due_day,
                grace_days: schedule.grace_days,
                expected_amount: schedule.expected_amount,
                active_to: schedule.active_to,
                cells,
                amounts,
            })
        })
        .collect::<Res<Vec<_>>>()?;
    let costs = unclaimed_costs(conn, &months, asset_id, &claimed)?;
    let paid = share_costs(&mut rows, &starts, costs, &months);
    let problems = open_problems(&rows);
    Ok(BillsBoard { schedules, months, rows, paid, problems })
}

fn acknowledgements(conn: &Connection, schedule_id: i64) -> Res<Vec<(String, String)>> {
    conn.prepare("SELECT period, status FROM bill_acknowledgements WHERE schedule_id = ?1")
        .and_then(|mut stmt| stmt.query_map(params![schedule_id], |r| Ok((r.get(0)?, r.get(1)?)))?.collect())
        .map_err(err)
}

fn open_problems(rows: &[BoardRow]) -> Vec<BillProblem> {
    let mut problems: Vec<BillProblem> = rows
        .iter()
        .flat_map(|row| {
            row.cells.iter().filter(|cell| is_problem(cell.status) && !cell.acknowledged).map(move |cell| BillProblem {
                schedule_id: row.schedule_id,
                asset_id: row.asset_id,
                asset_name: row.asset_name.clone(),
                category_name: row.category_name.clone(),
                month: cell.month.clone(),
                status: cell.status,
            })
        })
        .collect();
    problems.sort_by(|a, b| b.month.cmp(&a.month));
    problems
}

fn acknowledge(conn: &mut Connection, problems: &[BillProblemKey]) -> Res<()> {
    let tx = conn.transaction().map_err(err)?;
    for problem in problems {
        if !is_problem(&problem.status) {
            return Err("invalid_bill_problem".into());
        }
        let month = start_of_month(&problem.month)?[0..7].to_string();
        schedule_range(&tx, problem.schedule_id)?;
        tx.execute(
            "INSERT OR IGNORE INTO bill_acknowledgements (schedule_id, period, status) VALUES (?1, ?2, ?3)",
            params![problem.schedule_id, month, problem.status],
        )
        .map_err(err)?;
    }
    tx.commit().map_err(err)
}

struct ScheduleRange {
    asset_id: i64,
    category_id: i64,
    active_from: String,
    frequency: String,
    due_day: i64,
    active_to: Option<String>,
}

impl ScheduleRange {
    fn is_due(&self, month: &str) -> bool {
        due_date(&self.active_from, &self.frequency, self.due_day, month).is_some_and(|due| self.active_to.as_ref().is_none_or(|end| due <= *end))
    }
}

fn schedule_range(conn: &Connection, schedule_id: i64) -> Res<ScheduleRange> {
    conn.query_row(
        "SELECT asset_id, category_id, active_from, frequency, due_day, active_to FROM bill_schedules WHERE id = ?1",
        params![schedule_id],
        |r| {
            Ok(ScheduleRange {
                asset_id: r.get(0)?,
                category_id: r.get(1)?,
                active_from: r.get(2)?,
                frequency: r.get(3)?,
                due_day: r.get(4)?,
                active_to: r.get(5)?,
            })
        },
    )
    .optional()
    .map_err(err)?
    .ok_or_else(|| "not_found".into())
}

fn set_skip(conn: &Connection, schedule_id: i64, month: &str, skipped: bool) -> Res<()> {
    let month = start_of_month(month)?[0..7].to_string();
    let schedule = schedule_range(conn, schedule_id)?;
    if skipped && !schedule.is_due(&month) {
        return Err("bill_not_due".into());
    }
    let sql = if skipped {
        "INSERT OR IGNORE INTO bill_skips (schedule_id, period) VALUES (?1, ?2)"
    } else {
        "DELETE FROM bill_skips WHERE schedule_id = ?1 AND period = ?2"
    };
    conn.execute(sql, params![schedule_id, month]).map_err(err)?;
    Ok(())
}

fn set_payment_period(conn: &Connection, schedule_id: i64, transaction_id: i64, period: Option<&str>) -> Res<()> {
    let schedule = schedule_range(conn, schedule_id)?;
    let Some(period) = period else {
        conn.execute("DELETE FROM bill_payment_overrides WHERE schedule_id = ?1 AND transaction_id = ?2", params![schedule_id, transaction_id])
            .map_err(err)?;
        return Ok(());
    };
    let month = start_of_month(period)?[0..7].to_string();
    let pays: bool = conn
        .query_row(
            "SELECT COALESCE(SUM(base_amount), 0) > 0 FROM line_values WHERE transaction_id = ?1 AND asset_id = ?2 AND category_id = ?3
               AND category_kind = 'expense' AND expense_class = 'operating'",
            params![transaction_id, schedule.asset_id, schedule.category_id],
            |r| r.get(0),
        )
        .map_err(err)?;
    if !pays {
        return Err("bill_payment_invalid".into());
    }
    if !schedule.is_due(&month) {
        return Err("bill_not_due".into());
    }
    conn.execute(
        "INSERT INTO bill_payment_overrides (transaction_id, schedule_id, period) VALUES (?1, ?2, ?3)
         ON CONFLICT (transaction_id, schedule_id) DO UPDATE SET period = excluded.period",
        params![transaction_id, schedule_id, month],
    )
    .map_err(err)?;
    Ok(())
}

#[tauri::command]
pub fn bills_board(state: State<Db>, month: String, periods: i64, today: String, asset_id: Option<i64>) -> Res<BillsBoard> {
    with_conn(&state, |conn| board(conn, &month, periods, &today, asset_id))
}

#[derive(Serialize, Debug, PartialEq)]
pub struct BillsBadge {
    schedules: i64,
    attention: usize,
    property_costs: bool,
}

fn has_property_costs(conn: &Connection) -> Res<bool> {
    conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM line_values v JOIN assets a ON a.id = v.asset_id
           WHERE v.category_kind = 'expense' AND v.expense_class = 'operating'
             AND a.kind IN ('real_estate', 'other') AND a.role IN ('rental', 'own_use'))",
        [],
        |r| r.get(0),
    )
    .map_err(err)
}

pub(crate) fn badge_counts(conn: &Connection, month: &str, today: &str) -> Res<BillsBadge> {
    let schedules: i64 = conn.query_row("SELECT COUNT(*) FROM bill_schedules", [], |r| r.get(0)).map_err(err)?;
    let property_costs = has_property_costs(conn)?;
    if schedules == 0 {
        return Ok(BillsBadge { schedules, attention: 0, property_costs });
    }
    let shown = board(conn, month, 1, today, None)?;
    Ok(BillsBadge { schedules, attention: shown.problems.len(), property_costs })
}

#[tauri::command]
pub fn bills_badge(state: State<Db>, month: String, today: String) -> Res<BillsBadge> {
    with_conn(&state, |conn| badge_counts(conn, &month, &today))
}

#[tauri::command]
pub fn acknowledge_bill_problems(state: State<Db>, problems: Vec<BillProblemKey>) -> Res<()> {
    with_conn(&state, |conn| acknowledge(conn, &problems))
}

#[tauri::command]
pub fn set_bill_skip(state: State<Db>, schedule_id: i64, month: String, skipped: bool) -> Res<()> {
    with_conn(&state, |conn| set_skip(conn, schedule_id, &month, skipped))
}

#[tauri::command]
pub fn set_bill_payment_period(state: State<Db>, schedule_id: i64, transaction_id: i64, period: Option<String>) -> Res<()> {
    with_conn(&state, |conn| set_payment_period(conn, schedule_id, transaction_id, period.as_deref()))
}

const MAX_TREND_MONTHS: i64 = 24;

#[derive(Serialize, Debug, PartialEq)]
pub struct TrendCategory {
    category_id: i64,
    category_name: String,
}

#[derive(Serialize, Debug)]
pub struct TrendSeries {
    category_id: i64,
    asset_id: i64,
    asset_name: String,
    values: Vec<Option<i64>>,
}

#[derive(Serialize, Debug)]
pub struct BillTrend {
    months: Vec<String>,
    categories: Vec<TrendCategory>,
    series: Vec<TrendSeries>,
}

pub fn trend(conn: &Connection, month: &str, count: i64) -> Res<BillTrend> {
    let month = start_of_month(month)?[0..7].to_string();
    let count = count.clamp(1, MAX_TREND_MONTHS);
    let months: Vec<String> = (0..count).rev().map(|back| shift_month(&month, -(back as i32))).collect();
    let mut stmt = conn
        .prepare(
            "SELECT DISTINCT b.category_id, c.name, b.asset_id, a.name
             FROM bill_schedules b JOIN assets a ON a.id = b.asset_id JOIN categories c ON c.id = b.category_id
             WHERE a.archived_at IS NULL AND substr(b.active_from, 1, 7) <= ?2
               AND (b.active_to IS NULL OR substr(b.active_to, 1, 7) >= ?1)
             ORDER BY c.name COLLATE NOCASE, c.id, a.name COLLATE NOCASE, a.id",
        )
        .map_err(err)?;
    let pairs: Vec<(i64, String, i64, String)> = stmt
        .query_map(params![months[0], month], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
        .map_err(err)?
        .collect::<rusqlite::Result<_>>()
        .map_err(err)?;
    let schedules = board_schedules(conn, "0000-01", "9999-12", None)?;
    let as_of = clamped_due(&month, 31);
    let mut categories: Vec<TrendCategory> = Vec::new();
    let mut series = Vec::new();
    for (category_id, category_name, asset_id, asset_name) in pairs {
        if categories.last().is_none_or(|c| c.category_id != category_id) {
            categories.push(TrendCategory { category_id, category_name });
        }
        let mut payments: BTreeMap<i64, Payment> = BTreeMap::new();
        for schedule in schedules.iter().filter(|s| s.asset_id == asset_id && s.category_id == category_id) {
            for payment in ledger(conn, schedule, &months, &as_of)?.payments {
                let known = payments.get(&payment.transaction_id).is_some_and(|p| p.period.is_some());
                if !known {
                    payments.insert(payment.transaction_id, payment);
                }
            }
        }
        let mut totals: BTreeMap<String, i64> = BTreeMap::new();
        for payment in payments.into_values() {
            let shown_in = payment.period.unwrap_or_else(|| payment.date[0..7].to_string());
            *totals.entry(shown_in).or_default() += payment.amount;
        }
        let values = months.iter().map(|m| totals.get(m).copied()).collect();
        series.push(TrendSeries { category_id, asset_id, asset_name, values });
    }
    Ok(BillTrend { months, categories, series })
}

#[tauri::command]
pub fn bill_trend(state: State<Db>, month: String, months: i64) -> Res<BillTrend> {
    with_conn(&state, |conn| trend(conn, &month, months))
}

#[derive(Serialize, Debug, PartialEq)]
pub struct BillHistoryPayment {
    transaction_id: i64,
    date: String,
    description: String,
    amount: i64,
    period: Option<String>,
    manual: bool,
}

pub fn history(conn: &Connection, asset_id: i64, category_id: i64, today: &str) -> Res<Vec<BillHistoryPayment>> {
    let mut stmt = conn
        .prepare(
            "SELECT v.transaction_id, MIN(v.date), t.description, SUM(v.base_amount)
             FROM line_values v JOIN transactions t ON t.id = v.transaction_id
             WHERE v.asset_id = ?1 AND v.category_id = ?2 AND v.category_kind = 'expense' AND v.expense_class = 'operating'
             GROUP BY v.transaction_id
             HAVING SUM(v.base_amount) > 0
             ORDER BY MIN(v.date) DESC, v.transaction_id DESC",
        )
        .map_err(err)?;
    let mut entries: Vec<BillHistoryPayment> = stmt
        .query_map(params![asset_id, category_id], |r| {
            Ok(BillHistoryPayment { transaction_id: r.get(0)?, date: r.get(1)?, description: r.get(2)?, amount: r.get(3)?, period: None, manual: false })
        })
        .map_err(err)?
        .collect::<rusqlite::Result<_>>()
        .map_err(err)?;
    let latest = entries.first().map_or(today, |e| e.date.as_str().max(today))[0..7].to_string();
    let schedules = board_schedules(conn, "0000-01", "9999-12", Some(asset_id))?;
    for schedule in schedules.iter().filter(|s| s.category_id == category_id) {
        let ledger = ledger(conn, schedule, std::slice::from_ref(&latest), today)?;
        for period in &ledger.periods {
            for &(index, manual) in &period.assigned {
                let transaction_id = ledger.payments[index].transaction_id;
                if let Some(entry) = entries.iter_mut().find(|e| e.transaction_id == transaction_id && e.period.is_none()) {
                    entry.period = Some(period.month.clone());
                    entry.manual = manual;
                }
            }
        }
    }
    Ok(entries)
}

#[tauri::command]
pub fn bill_history(state: State<Db>, asset_id: i64, category_id: i64, today: String) -> Res<Vec<BillHistoryPayment>> {
    with_conn(&state, |conn| history(conn, asset_id, category_id, &today))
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
        let scope = if kind == "expense" { "property" } else { "general" };
        conn.execute("INSERT INTO categories (kind, expense_class, name, scope) VALUES (?1, ?2, ?3, ?4)", params![kind, class, name, scope]).unwrap();
        conn.last_insert_rowid()
    }

    fn old_category(conn: &Connection, name: &str) -> i64 {
        conn.execute("INSERT INTO categories (kind, expense_class, name) VALUES ('expense', 'operating', ?1)", params![name]).unwrap();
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

    fn spend(conn: &Connection, date: &str, account: i64, rate: f64, amount: i64, category: i64, asset: Option<i64>) -> i64 {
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
        id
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
        conn.execute("INSERT INTO categories (kind, expense_class, name) VALUES ('expense', 'operating', 'General gas')", []).unwrap();
        let general = conn.last_insert_rowid();
        conn.execute("INSERT INTO categories (kind, name, scope) VALUES ('expense', 'Properties', 'property_group')", []).unwrap();
        let group = conn.last_insert_rowid();
        let check = |input: BillScheduleInput| write_schedule(&conn, None, &input).unwrap_err();
        assert_eq!(check(bill(999, gas)), "not_found");
        assert_eq!(check(bill(car, gas)), "bill_asset_invalid");
        assert_eq!(check(bill(gold, gas)), "bill_asset_invalid");
        for category_id in [roof, rent, old, general, group, 999] {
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

    fn expected_in(conn: &Connection, schedule_id: i64, month: &str, today: &str) -> i64 {
        cell(&board(conn, month, 1, today, None).unwrap(), schedule_id, month).expected
    }

    fn listed_average(conn: &Connection, schedule_id: i64, month: &str, today: &str) -> (i64, i64) {
        let found = query_schedules(conn, None, month, today).unwrap().into_iter().find(|s| s.id == schedule_id).unwrap();
        (found.average, found.expected)
    }

    #[test]
    fn a_new_schedule_averages_over_the_periods_since_its_first_period() {
        let conn = setup();
        let flat = asset(&conn, "Flat", "real_estate", "rental");
        let gas = category(&conn, "expense", Some("operating"), "Gas");
        let pln = account(&conn, "PLN");
        let id = schedule(&conn, BillScheduleInput { expected_amount: None, active_from: "2026-08".into(), ..bill(flat, gas) });
        spend(&conn, "2026-05-05", pln, 1.0, 99999, gas, Some(flat));
        spend(&conn, "2026-08-05", pln, 1.0, 30000, gas, Some(flat));
        spend(&conn, "2026-09-05", pln, 1.0, 33000, gas, Some(flat));
        spend(&conn, "2026-10-05", pln, 1.0, 36000, gas, Some(flat));
        spend(&conn, "2026-11-05", pln, 1.0, 34000, gas, Some(flat));

        let november = board(&conn, "2026-11", 1, "2026-11-29", None).unwrap();
        assert_eq!((cell(&november, id, "2026-11").status, cell(&november, id, "2026-11").expected), ("paid", 33000));
        assert_eq!(listed_average(&conn, id, "2026-11", "2026-11-29"), (33000, 33000));
        let draft = BillScheduleInput { expected_amount: None, active_from: "2026-08".into(), ..bill(flat, gas) };
        assert_eq!(draft_average(&conn, Some(id), &draft, "2026-11", "2026-11-29").unwrap(), 33000);
        assert_eq!(draft_average(&conn, None, &draft, "2026-11", "2026-11-29").unwrap(), 33000);
        assert_eq!(expected_in(&conn, id, "2026-08", "2026-11-29"), 0);
        assert_eq!(listed_average(&conn, id, "2026-08", "2026-11-29"), (0, 0));
        assert_eq!(draft_average(&conn, None, &BillScheduleInput { frequency: "weekly".into(), ..draft }, "2026-11", "2026-11-29").unwrap_err(), "invalid_frequency");
    }

    #[test]
    fn a_period_not_yet_due_counts_only_once_paid() {
        let conn = setup();
        let flat = asset(&conn, "Flat", "real_estate", "rental");
        let gas = category(&conn, "expense", Some("operating"), "Gas");
        let pln = account(&conn, "PLN");
        let id = schedule(&conn, BillScheduleInput { expected_amount: None, active_from: "2026-08".into(), ..bill(flat, gas) });
        spend(&conn, "2026-08-05", pln, 1.0, 30000, gas, Some(flat));
        spend(&conn, "2026-09-05", pln, 1.0, 33000, gas, Some(flat));
        spend(&conn, "2026-10-05", pln, 1.0, 36000, gas, Some(flat));
        assert_eq!(expected_in(&conn, id, "2026-12", "2026-11-12"), 33000);
        assert_eq!(expected_in(&conn, id, "2026-12", "2026-11-18"), 24750);
        spend(&conn, "2026-11-06", pln, 1.0, 37000, gas, Some(flat));
        assert_eq!(expected_in(&conn, id, "2026-12", "2026-11-12"), 34000);
    }

    #[test]
    fn a_quarterly_average_divides_by_the_quarters_since_the_first_period() {
        let conn = setup();
        let flat = asset(&conn, "Flat", "real_estate", "rental");
        let waste = category(&conn, "expense", Some("operating"), "Waste");
        let pln = account(&conn, "PLN");
        let id = schedule(&conn, BillScheduleInput { frequency: "quarterly".into(), due_day: 15, grace_days: 0, expected_amount: None, active_from: "2026-02".into(), ..bill(flat, waste) });
        spend(&conn, "2026-02-10", pln, 1.0, 60000, waste, Some(flat));
        spend(&conn, "2026-05-12", pln, 1.0, 66000, waste, Some(flat));
        spend(&conn, "2026-08-14", pln, 1.0, 70000, waste, Some(flat));
        let august = board(&conn, "2026-08", 1, "2026-08-20", None).unwrap();
        assert_eq!((cell(&august, id, "2026-08").status, cell(&august, id, "2026-08").expected), ("paid", 63000));
        assert_eq!(listed_average(&conn, id, "2026-08", "2026-08-20"), (63000, 63000));
        assert_eq!(expected_in(&conn, id, "2026-09", "2026-09-20"), (60000 + 66000 + 70000) / 3);
    }

    #[test]
    fn a_period_marked_not_applicable_counts_only_with_a_payment() {
        let conn = setup();
        let flat = asset(&conn, "Flat", "real_estate", "rental");
        let gas = category(&conn, "expense", Some("operating"), "Gas");
        let pln = account(&conn, "PLN");
        let id = schedule(&conn, BillScheduleInput { expected_amount: None, active_from: "2026-07".into(), ..bill(flat, gas) });
        spend(&conn, "2026-07-05", pln, 1.0, 30000, gas, Some(flat));
        spend(&conn, "2026-09-05", pln, 1.0, 36000, gas, Some(flat));
        assert_eq!(expected_in(&conn, id, "2026-11", "2026-11-29"), 16500);
        set_skip(&conn, id, "2026-08", true).unwrap();
        assert_eq!(expected_in(&conn, id, "2026-11", "2026-11-29"), 22000);
        assert_eq!(listed_average(&conn, id, "2026-11", "2026-11-29"), (22000, 22000));
        set_skip(&conn, id, "2026-09", true).unwrap();
        assert_eq!(expected_in(&conn, id, "2026-11", "2026-11-29"), 22000);
    }

    #[test]
    fn a_long_running_monthly_schedule_still_averages_over_twelve_periods() {
        let conn = setup();
        let flat = asset(&conn, "Flat", "real_estate", "rental");
        let other = asset(&conn, "Studio", "real_estate", "rental");
        let gas = category(&conn, "expense", Some("operating"), "Gas");
        let power = category(&conn, "expense", Some("operating"), "Electricity");
        let pln = account(&conn, "PLN");
        let eur = account(&conn, "EUR");
        let id = schedule(&conn, BillScheduleInput { expected_amount: None, active_from: "2024-01".into(), ..bill(flat, gas) });
        spend(&conn, "2025-10-31", pln, 1.0, 99999, gas, Some(flat));
        for month in ["2025-11", "2025-12", "2026-01", "2026-02", "2026-04", "2026-05", "2026-07", "2026-08", "2026-09", "2026-10"] {
            spend(&conn, &format!("{month}-05"), pln, 1.0, 12000, gas, Some(flat));
        }
        spend(&conn, "2026-06-05", eur, 4.0, 3000, gas, Some(flat));
        spend(&conn, "2026-05-05", pln, 1.0, 50000, gas, Some(other));
        spend(&conn, "2026-05-05", pln, 1.0, 40000, power, Some(flat));
        spend(&conn, "2026-05-05", pln, 1.0, 30000, gas, None);
        assert_eq!(expected_in(&conn, id, "2026-11", "2026-11-29"), 11000);
        assert_eq!(listed_average(&conn, id, "2026-11", "2026-11-29"), (11000, 11000));
        conn.execute("UPDATE bill_schedules SET expected_amount = 54000 WHERE id = ?1", params![id]).unwrap();
        assert_eq!(listed_average(&conn, id, "2026-11", "2026-11-29"), (11000, 54000));
        assert_eq!(expected_in(&conn, id, "2026-11", "2026-11-29"), 54000);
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

    fn statuses(board: &BillsBoard, schedule_id: i64) -> Vec<&'static str> {
        board.rows.iter().find(|r| r.schedule_id == schedule_id).unwrap().cells.iter().map(|c| c.status).collect()
    }

    fn cell<'a>(board: &'a BillsBoard, schedule_id: i64, month: &str) -> &'a BillCell {
        board.rows.iter().find(|r| r.schedule_id == schedule_id).unwrap().cells.iter().find(|c| c.month == month).unwrap()
    }

    fn schedule(conn: &Connection, input: BillScheduleInput) -> i64 {
        write_schedule(conn, None, &input).unwrap()
    }

    #[test]
    fn monthly_status_covers_paid_unusual_missing_and_pending() {
        let conn = setup();
        let flat = asset(&conn, "Flat", "real_estate", "rental");
        let gas = category(&conn, "expense", Some("operating"), "Gas");
        let pln = account(&conn, "PLN");
        let id = schedule(&conn, BillScheduleInput { expected_amount: Some(10000), ..bill(flat, gas) });
        spend(&conn, "2026-06-03", pln, 1.0, 12001, gas, Some(flat));
        spend(&conn, "2026-07-17", pln, 1.0, 12000, gas, Some(flat));
        spend(&conn, "2026-08-05", pln, 1.0, 5000, gas, Some(flat));
        spend(&conn, "2026-08-17", pln, 1.0, 3000, gas, Some(flat));
        spend(&conn, "2026-09-09", pln, 1.0, 7999, gas, Some(flat));

        let shown = board(&conn, "2026-11", 6, "2026-11-17", None).unwrap();
        assert_eq!(shown.months, vec!["2026-06", "2026-07", "2026-08", "2026-09", "2026-10", "2026-11"]);
        assert_eq!(shown.schedules, 1);
        assert_eq!(statuses(&shown, id), vec!["unusual", "paid", "paid", "unusual", "missing", "pending"]);
        let august = cell(&shown, id, "2026-08");
        assert_eq!((august.paid, august.expected), (Some(8000), 10000));
        let october = cell(&shown, id, "2026-10");
        assert_eq!((october.due_date.as_deref(), october.deadline.as_deref(), october.paid), (Some("2026-10-10"), Some("2026-10-17"), None));
        assert_eq!((october.window_start.as_deref(), october.window_end.as_deref()), (Some("2026-10-01"), Some("2026-10-31")));
        assert_eq!(statuses(&board(&conn, "2026-11", 1, "2026-11-18", None).unwrap(), id), vec!["missing"]);
        assert_eq!(statuses(&board(&conn, "2026-11", 1, "2026-11-10", None).unwrap(), id), vec!["pending"]);
        assert_eq!(board(&conn, "2026-11", 0, "2026-11-10", None).unwrap().months, vec!["2026-11"]);
        assert_eq!(board(&conn, "2026-11", 99, "2026-11-10", None).unwrap().months.len(), 24);
        assert_eq!(board(&conn, "2026-13", 6, "2026-11-10", None).unwrap_err(), "invalid_date");
    }

    #[test]
    fn unusual_boundary_is_exactly_twenty_percent() {
        assert!(!is_unusual(12000, 10000));
        assert!(!is_unusual(8000, 10000));
        assert!(is_unusual(12001, 10000));
        assert!(is_unusual(7999, 10000));
        assert!(!is_unusual(50000, 0));
    }

    #[test]
    fn longer_frequencies_count_the_months_since_the_previous_due_month() {
        let conn = setup();
        let flat = asset(&conn, "Flat", "real_estate", "rental");
        let gas = category(&conn, "expense", Some("operating"), "Gas");
        let waste = category(&conn, "expense", Some("operating"), "Waste");
        let tax = category(&conn, "expense", Some("operating"), "Property tax");
        let pln = account(&conn, "PLN");
        let bimonthly = schedule(&conn, BillScheduleInput { frequency: "bimonthly".into(), due_day: 20, ..bill(flat, gas) });
        let quarterly = schedule(&conn, BillScheduleInput { frequency: "quarterly".into(), due_day: 15, active_from: "2025-11".into(), expected_amount: Some(8400), ..bill(flat, waste) });
        let yearly = schedule(&conn, BillScheduleInput { frequency: "yearly".into(), due_day: 15, active_from: "2025-03".into(), expected_amount: Some(41000), ..bill(flat, tax) });
        spend(&conn, "2026-06-25", pln, 1.0, 54000, gas, Some(flat));
        spend(&conn, "2026-10-02", pln, 1.0, 54000, gas, Some(flat));
        spend(&conn, "2026-05-10", pln, 1.0, 8400, waste, Some(flat));
        spend(&conn, "2026-09-30", pln, 1.0, 8400, waste, Some(flat));
        spend(&conn, "2025-04-01", pln, 1.0, 41000, tax, Some(flat));

        let shown = board(&conn, "2026-11", 6, "2026-11-29", None).unwrap();
        assert_eq!(statuses(&shown, bimonthly), vec!["none", "paid", "none", "missing", "none", "paid"]);
        assert_eq!(statuses(&shown, quarterly), vec!["none", "none", "missing", "none", "none", "paid"]);
        assert_eq!(statuses(&shown, yearly), vec!["none"; 6]);
        assert_eq!(cell(&shown, quarterly, "2026-08").due_date.as_deref(), Some("2026-08-15"));
        assert_eq!(cell(&shown, bimonthly, "2026-10").due_date, None);
        let march = board(&conn, "2026-03", 1, "2026-11-29", None).unwrap();
        assert_eq!(statuses(&march, yearly), vec!["paid"]);
        assert_eq!(cell(&march, yearly, "2026-03").paid, Some(41000));
        assert_eq!(statuses(&board(&conn, "2027-03", 1, "2027-03-31", None).unwrap(), yearly), vec!["missing"]);
    }

    #[test]
    fn a_payment_within_grace_counts_for_its_own_period_and_extra_ones_prepay_the_next() {
        let conn = setup();
        let flat = asset(&conn, "Flat", "real_estate", "rental");
        let gas = category(&conn, "expense", Some("operating"), "Gas");
        let water = category(&conn, "expense", Some("operating"), "Water");
        let pln = account(&conn, "PLN");
        let id = schedule(&conn, BillScheduleInput { due_day: 28, grace_days: 7, expected_amount: Some(10000), ..bill(flat, gas) });
        let late = schedule(&conn, BillScheduleInput { due_day: 28, grace_days: 7, expected_amount: Some(10000), ..bill(flat, water) });
        spend(&conn, "2026-11-03", pln, 1.0, 10000, gas, Some(flat));
        spend(&conn, "2026-10-06", pln, 1.0, 10000, water, Some(flat));
        let shown = board(&conn, "2026-11", 3, "2026-12-10", None).unwrap();
        assert_eq!(statuses(&shown, id), vec!["missing", "paid", "missing"]);
        assert_eq!(cell(&shown, id, "2026-10").deadline.as_deref(), Some("2026-11-04"));
        assert_eq!(cell(&shown, id, "2026-10").paid, Some(10000));
        assert_eq!(cell(&shown, id, "2026-11").paid, None);
        assert_eq!(statuses(&shown, late), vec!["missing", "paid", "missing"]);
        assert_eq!(cell(&shown, late, "2026-10").paid, Some(10000));
        spend(&conn, "2026-11-04", pln, 1.0, 10000, water, Some(flat));
        spend(&conn, "2026-11-05", pln, 1.0, 10000, water, Some(flat));
        let shown = board(&conn, "2026-11", 3, "2026-12-10", None).unwrap();
        assert_eq!((cell(&shown, late, "2026-10").paid, cell(&shown, late, "2026-11").paid), (Some(10000), Some(10000)));
        assert_eq!(statuses(&board(&conn, "2026-12", 1, "2026-12-10", None).unwrap(), late), vec!["paid"]);
    }

    #[test]
    fn grace_counts_from_the_clamped_due_date() {
        let conn = setup();
        let flat = asset(&conn, "Flat", "real_estate", "rental");
        let power = category(&conn, "expense", Some("operating"), "Electricity");
        let id = schedule(&conn, BillScheduleInput { due_day: 31, grace_days: 0, ..bill(flat, power) });
        let february = |today: &str| board(&conn, "2026-02", 1, today, None).unwrap();
        assert_eq!(cell(&february("2026-02-28"), id, "2026-02").due_date.as_deref(), Some("2026-02-28"));
        assert_eq!(statuses(&february("2026-02-28"), id), vec!["pending"]);
        assert_eq!(statuses(&february("2026-03-01"), id), vec!["missing"]);
        let graced = schedule(&conn, BillScheduleInput { due_day: 31, grace_days: 3, ..bill(flat, category(&conn, "expense", None, "Water")) });
        let april = board(&conn, "2026-04", 1, "2026-05-03", None).unwrap();
        assert_eq!(cell(&april, graced, "2026-04").deadline.as_deref(), Some("2026-05-03"));
        assert_eq!(statuses(&april, graced), vec!["pending"]);
        assert_eq!(statuses(&board(&conn, "2026-04", 1, "2026-05-04", None).unwrap(), graced), vec!["missing"]);
    }

    fn window(board: &BillsBoard, schedule_id: i64, month: &str) -> (Option<String>, Option<String>, Option<String>) {
        let found = cell(board, schedule_id, month);
        (found.deadline.clone(), found.window_start.clone(), found.window_end.clone())
    }

    fn dated(deadline: &str, start: &str, end: &str) -> (Option<String>, Option<String>, Option<String>) {
        (Some(deadline.into()), Some(start.into()), Some(end.into()))
    }

    #[test]
    fn a_payment_after_the_deadline_but_in_the_due_month_is_paid_late() {
        let conn = setup();
        let flat = asset(&conn, "Flat", "real_estate", "rental");
        let gas = category(&conn, "expense", Some("operating"), "Gas");
        let water = category(&conn, "expense", Some("operating"), "Water");
        let power = category(&conn, "expense", Some("operating"), "Electricity");
        let pln = account(&conn, "PLN");
        let ticket = schedule(&conn, bill(flat, gas));
        let on_deadline = schedule(&conn, bill(flat, water));
        let day_after = schedule(&conn, bill(flat, power));
        spend(&conn, "2026-10-29", pln, 1.0, 54000, gas, Some(flat));
        spend(&conn, "2026-10-17", pln, 1.0, 54000, water, Some(flat));
        spend(&conn, "2026-10-18", pln, 1.0, 54000, power, Some(flat));
        let shown = board(&conn, "2026-11", 2, "2026-11-29", None).unwrap();
        assert_eq!(statuses(&shown, ticket), vec!["late", "missing"]);
        assert_eq!(cell(&shown, ticket, "2026-10").paid, Some(54000));
        assert_eq!(window(&shown, ticket, "2026-10"), dated("2026-10-17", "2026-10-01", "2026-10-31"));
        assert_eq!(window(&shown, ticket, "2026-11"), dated("2026-11-17", "2026-11-01", "2026-11-30"));
        assert_eq!(statuses(&shown, on_deadline), vec!["paid", "missing"]);
        assert_eq!(statuses(&shown, day_after), vec!["late", "missing"]);
    }

    #[test]
    fn the_last_day_of_the_window_counts_and_the_next_day_belongs_to_the_next_period() {
        let conn = setup();
        let flat = asset(&conn, "Flat", "real_estate", "rental");
        let gas = category(&conn, "expense", Some("operating"), "Gas");
        let water = category(&conn, "expense", Some("operating"), "Water");
        let pln = account(&conn, "PLN");
        let month_end = schedule(&conn, bill(flat, gas));
        let next_month = schedule(&conn, bill(flat, water));
        spend(&conn, "2026-10-31", pln, 1.0, 54000, gas, Some(flat));
        spend(&conn, "2026-11-01", pln, 1.0, 54000, water, Some(flat));
        let shown = board(&conn, "2026-11", 2, "2026-11-29", None).unwrap();
        assert_eq!(statuses(&shown, month_end), vec!["late", "missing"]);
        assert_eq!(statuses(&shown, next_month), vec!["missing", "paid"]);
        assert_eq!(cell(&shown, next_month, "2026-11").paid, Some(54000));
    }

    #[test]
    fn grace_into_the_next_month_extends_the_window_and_is_never_late() {
        let conn = setup();
        let flat = asset(&conn, "Flat", "real_estate", "rental");
        let gas = category(&conn, "expense", Some("operating"), "Gas");
        let pln = account(&conn, "PLN");
        let id = schedule(&conn, BillScheduleInput { due_day: 28, grace_days: 7, expected_amount: Some(10000), ..bill(flat, gas) });
        spend(&conn, "2026-11-04", pln, 1.0, 10000, gas, Some(flat));
        let shown = board(&conn, "2026-11", 2, "2026-12-10", None).unwrap();
        assert_eq!(statuses(&shown, id), vec!["paid", "missing"]);
        assert_eq!(window(&shown, id, "2026-10"), dated("2026-11-04", "2026-10-06", "2026-11-04"));
        assert_eq!(window(&shown, id, "2026-11"), dated("2026-12-05", "2026-11-05", "2026-12-05"));
    }

    #[test]
    fn windows_follow_the_clamped_due_date_at_the_month_end() {
        let conn = setup();
        let flat = asset(&conn, "Flat", "real_estate", "rental");
        let power = category(&conn, "expense", Some("operating"), "Electricity");
        let water = category(&conn, "expense", Some("operating"), "Water");
        let pln = account(&conn, "PLN");
        let day30 = schedule(&conn, BillScheduleInput { due_day: 30, grace_days: 0, ..bill(flat, power) });
        let day31 = schedule(&conn, BillScheduleInput { due_day: 31, grace_days: 3, ..bill(flat, water) });
        spend(&conn, "2026-03-31", pln, 1.0, 54000, power, Some(flat));
        spend(&conn, "2026-03-03", pln, 1.0, 54000, water, Some(flat));
        let shown = board(&conn, "2026-03", 2, "2026-04-10", None).unwrap();
        assert_eq!(window(&shown, day30, "2026-02"), dated("2026-02-28", "2026-02-01", "2026-02-28"));
        assert_eq!(window(&shown, day30, "2026-03"), dated("2026-03-30", "2026-03-01", "2026-03-31"));
        assert_eq!(statuses(&shown, day30), vec!["missing", "late"]);
        assert_eq!(window(&shown, day31, "2026-02"), dated("2026-03-03", "2026-02-04", "2026-03-03"));
        assert_eq!(window(&shown, day31, "2026-03"), dated("2026-04-03", "2026-03-04", "2026-04-03"));
        assert_eq!(statuses(&shown, day31), vec!["paid", "missing"]);
    }

    #[test]
    fn longer_frequencies_run_the_window_over_the_cycle_months() {
        let conn = setup();
        let flat = asset(&conn, "Flat", "real_estate", "rental");
        let power = category(&conn, "expense", Some("operating"), "Electricity");
        let water = category(&conn, "expense", Some("operating"), "Water");
        let pln = account(&conn, "PLN");
        let bimonthly = schedule(&conn, BillScheduleInput { frequency: "bimonthly".into(), grace_days: 5, ..bill(flat, power) });
        let quarterly = schedule(&conn, BillScheduleInput { frequency: "quarterly".into(), due_day: 5, grace_days: 0, ..bill(flat, water) });
        spend(&conn, "2026-02-20", pln, 1.0, 54000, power, Some(flat));
        spend(&conn, "2026-05-16", pln, 1.0, 54000, power, Some(flat));
        spend(&conn, "2025-12-20", pln, 1.0, 54000, water, Some(flat));
        spend(&conn, "2026-04-06", pln, 1.0, 54000, water, Some(flat));
        let shown = board(&conn, "2026-07", 7, "2026-07-29", None).unwrap();
        assert_eq!(statuses(&shown, bimonthly), vec!["missing", "none", "paid", "none", "late", "none", "missing"]);
        assert_eq!(window(&shown, bimonthly, "2026-03"), dated("2026-03-15", "2026-02-01", "2026-03-31"));
        assert_eq!(statuses(&shown, quarterly), vec!["paid", "none", "none", "late", "none", "none", "missing"]);
        assert_eq!(window(&shown, quarterly, "2026-04"), dated("2026-04-05", "2026-02-01", "2026-04-30"));
        assert_eq!(window(&shown, quarterly, "2026-01"), dated("2026-01-05", "2025-11-01", "2026-01-31"));
    }

    #[test]
    fn an_unusual_amount_wins_over_a_late_payment() {
        let conn = setup();
        let flat = asset(&conn, "Flat", "real_estate", "rental");
        let gas = category(&conn, "expense", Some("operating"), "Gas");
        let pln = account(&conn, "PLN");
        let id = schedule(&conn, bill(flat, gas));
        spend(&conn, "2026-10-29", pln, 1.0, 99000, gas, Some(flat));
        assert_eq!(statuses(&board(&conn, "2026-10", 1, "2026-11-29", None).unwrap(), id), vec!["unusual"]);
    }

    #[test]
    fn the_average_reference_leaves_out_the_period_itself() {
        let conn = setup();
        let flat = asset(&conn, "Flat", "real_estate", "rental");
        let gas = category(&conn, "expense", Some("operating"), "Gas");
        let pln = account(&conn, "PLN");
        let id = schedule(&conn, BillScheduleInput { expected_amount: None, active_from: "2025-11".into(), ..bill(flat, gas) });
        for month in 1..=10 {
            spend(&conn, &format!("2026-{month:02}-05"), pln, 1.0, 12000, gas, Some(flat));
        }
        spend(&conn, "2026-11-05", pln, 1.0, 20000, gas, Some(flat));
        let shown = board(&conn, "2026-11", 1, "2026-11-29", None).unwrap();
        let november = cell(&shown, id, "2026-11");
        assert_eq!((november.status, november.expected, november.paid), ("unusual", 10000, Some(20000)));
        let january = board(&conn, "2026-01", 1, "2026-11-29", None).unwrap();
        assert_eq!((cell(&january, id, "2026-01").status, cell(&january, id, "2026-01").expected), ("paid", 0));
        assert_eq!(statuses(&board(&conn, "2025-11", 1, "2026-11-29", None).unwrap(), id), vec!["missing"]);
    }

    #[test]
    fn only_operating_lines_of_the_property_and_category_count_in_base_currency() {
        let conn = setup();
        let flat = asset(&conn, "Flat", "real_estate", "rental");
        let studio = asset(&conn, "Studio", "real_estate", "rental");
        let gas = category(&conn, "expense", Some("operating"), "Gas");
        let power = category(&conn, "expense", Some("operating"), "Electricity");
        let pln = account(&conn, "PLN");
        let eur = account(&conn, "EUR");
        let id = schedule(&conn, BillScheduleInput { expected_amount: Some(17000), ..bill(flat, gas) });
        let other = schedule(&conn, BillScheduleInput { expected_amount: Some(10000), ..bill(flat, power) });
        spend(&conn, "2026-10-04", eur, 4.25, 4000, gas, Some(flat));
        spend(&conn, "2026-11-04", pln, 1.0, 10000, gas, Some(studio));
        spend(&conn, "2026-11-04", pln, 1.0, 10000, power, Some(studio));
        spend(&conn, "2026-11-04", pln, 1.0, 10000, gas, None);
        conn.execute(
            "INSERT INTO transactions (kind, date, description, account_id, amount, rate_to_base, to_account_id, amount_to) VALUES ('transfer', '2026-11-04', 'move', ?1, 10000, 1.0, ?2, 10000)",
            params![pln, eur],
        )
        .unwrap();
        let transfer = conn.last_insert_rowid();
        conn.execute("INSERT INTO transaction_lines (transaction_id, amount, category_id, asset_id) VALUES (?1, 10000, ?2, ?3)", params![transfer, gas, flat]).unwrap();
        let shown = board(&conn, "2026-11", 2, "2026-11-29", None).unwrap();
        assert_eq!(statuses(&shown, id), vec!["paid", "missing"]);
        assert_eq!(cell(&shown, id, "2026-10").paid, Some(17000));
        assert_eq!(statuses(&shown, other), vec!["missing", "missing"]);

        spend(&conn, "2026-11-06", pln, 1.0, 10000, power, Some(flat));
        conn.execute("UPDATE categories SET expense_class = 'capital' WHERE id = ?1", params![power]).unwrap();
        assert_eq!(statuses(&board(&conn, "2026-11", 1, "2026-11-29", None).unwrap(), other), vec!["missing"]);
        conn.execute("UPDATE categories SET expense_class = 'operating' WHERE id = ?1", params![power]).unwrap();
        assert_eq!(statuses(&board(&conn, "2026-11", 1, "2026-11-29", None).unwrap(), other), vec!["paid"]);
    }

    #[test]
    fn marking_a_period_not_applicable_removes_the_alert_and_can_be_undone() {
        let mut conn = setup();
        let flat = asset(&conn, "Flat", "real_estate", "rental");
        let gas = category(&conn, "expense", Some("operating"), "Gas");
        let pln = account(&conn, "PLN");
        let id = schedule(&conn, BillScheduleInput { frequency: "bimonthly".into(), ..bill(flat, gas) });
        spend(&conn, "2026-09-03", pln, 1.0, 54000, gas, Some(flat));
        set_skip(&conn, id, "2026-11", true).unwrap();
        set_skip(&conn, id, "2026-11", true).unwrap();
        set_skip(&conn, id, "2026-09-15", true).unwrap();
        let shown = board(&conn, "2026-11", 3, "2026-11-29", None).unwrap();
        assert_eq!(statuses(&shown, id), vec!["skipped", "none", "skipped"]);
        assert_eq!(cell(&shown, id, "2026-11").due_date.as_deref(), Some("2026-11-10"));
        set_skip(&conn, id, "2026-11", false).unwrap();
        set_skip(&conn, id, "2026-09", false).unwrap();
        set_skip(&conn, id, "2026-09", false).unwrap();
        assert_eq!(statuses(&board(&conn, "2026-11", 3, "2026-11-29", None).unwrap(), id), vec!["paid", "none", "missing"]);

        assert_eq!(set_skip(&conn, id, "2026-10", true).unwrap_err(), "bill_not_due");
        assert_eq!(set_skip(&conn, id, "2025-11", true).unwrap_err(), "bill_not_due");
        assert_eq!(set_skip(&conn, 999, "2026-11", true).unwrap_err(), "not_found");
        assert_eq!(set_skip(&conn, id, "2026-14", true).unwrap_err(), "invalid_date");

        set_skip(&conn, id, "2027-01", true).unwrap();
        end_if_used(&conn, id, "2026-11-29").unwrap();
        assert_eq!(set_skip(&conn, id, "2027-03", true).unwrap_err(), "bill_not_due");
        assert!(set_skip(&conn, id, "2027-01", false).is_ok());
        let fresh = schedule(&conn, BillScheduleInput { active_from: "2027-01".into(), ..bill(flat, category(&conn, "expense", None, "Water")) });
        set_skip(&conn, fresh, "2027-01", true).unwrap();
        let deleted = delete_schedule(&conn, fresh).unwrap();
        let left: i64 = conn.query_row("SELECT COUNT(*) FROM bill_skips WHERE schedule_id = ?1", params![fresh], |r| r.get(0)).unwrap();
        assert_eq!(left, 0);
        let mut log = crate::commands::UndoLog::default();
        let token = log.push("p", deleted);
        log.undo(&mut conn, "p", token).unwrap();
        assert_eq!(statuses(&board(&conn, "2027-01", 1, "2027-01-05", None).unwrap(), fresh), vec!["pending"]);
    }

    #[test]
    fn ended_future_and_archived_schedules_follow_their_range() {
        let conn = setup();
        let flat = asset(&conn, "Flat", "real_estate", "rental");
        let sold = asset(&conn, "Sold", "real_estate", "rental");
        let gas = category(&conn, "expense", Some("operating"), "Gas");
        let water = category(&conn, "expense", Some("operating"), "Water");
        let power = category(&conn, "expense", Some("operating"), "Electricity");
        let ended = schedule(&conn, bill(flat, gas));
        conn.execute("UPDATE bill_schedules SET active_to = '2026-09-05' WHERE id = ?1", params![ended]).unwrap();
        let old = schedule(&conn, bill(flat, power));
        conn.execute("UPDATE bill_schedules SET active_to = '2026-03-31' WHERE id = ?1", params![old]).unwrap();
        let later = schedule(&conn, BillScheduleInput { active_from: "2026-10".into(), ..bill(flat, water) });
        let archived = schedule(&conn, bill(sold, gas));
        conn.execute("UPDATE assets SET archived_at = datetime('now') WHERE id = ?1", params![sold]).unwrap();

        let shown = board(&conn, "2026-11", 6, "2026-11-29", None).unwrap();
        assert_eq!(shown.schedules, 4);
        assert_eq!(shown.rows.iter().map(|r| r.schedule_id).collect::<Vec<_>>(), vec![ended, later]);
        assert_eq!(statuses(&shown, ended), vec!["missing", "missing", "missing", "none", "none", "none"]);
        assert_eq!(statuses(&shown, later), vec!["none", "none", "none", "none", "missing", "missing"]);
        assert!(!shown.rows.iter().any(|r| r.schedule_id == archived || r.schedule_id == old));
        let own = board(&conn, "2026-11", 1, "2026-11-29", Some(sold)).unwrap();
        assert_eq!(own.rows.iter().map(|r| r.schedule_id).collect::<Vec<_>>(), vec![archived]);
        assert_eq!(statuses(&own, archived), vec!["missing"]);
        let flat_only = board(&conn, "2026-11", 6, "2026-11-29", Some(flat)).unwrap();
        assert_eq!(flat_only.rows.iter().map(|r| r.schedule_id).collect::<Vec<_>>(), vec![ended, later]);
        assert_eq!(set_skip(&conn, ended, "2026-09", true).unwrap_err(), "bill_not_due");
        assert!(set_skip(&conn, ended, "2026-08", true).is_ok());
        assert!(board(&conn, "2026-11", 1, "2026-11-29", None).unwrap().rows.iter().all(|r| r.schedule_id == later));
    }

    fn repeat(conn: &Connection, kind: &str, asset_id: i64, category_id: i64, auto_confirm: bool) -> i64 {
        let account_id: i64 = conn.query_row("SELECT MIN(id) FROM accounts", [], |r| r.get(0)).unwrap();
        let template = crate::commands::TransactionInput {
            kind: kind.into(),
            date: "2026-09-10".into(),
            description: "Gas monthly".into(),
            account_id,
            to_account_id: None,
            amount: 54000,
            amount_to: None,
            lines: vec![crate::commands::LineInput { id: None, amount: 54000, category_id: Some(category_id), asset_id: Some(asset_id), increases_asset_value: false, ..Default::default() }],
        };
        conn.execute(
            "INSERT INTO recurring_rules (template, frequency, interval, day, start_date, auto_confirm, last_generated)
             VALUES (?1, 'monthly', 1, 10, '2026-09-10', ?2, '2026-09-10')",
            params![serde_json::to_string(&template).unwrap(), auto_confirm],
        )
        .unwrap();
        conn.last_insert_rowid()
    }

    fn recurring_setup() -> (Connection, i64, i64, i64) {
        let conn = setup();
        let flat = asset(&conn, "Flat", "real_estate", "rental");
        let gas = category(&conn, "expense", Some("operating"), "Gas");
        let pln = account(&conn, "PLN");
        let id = schedule(&conn, BillScheduleInput { active_from: "2026-09".into(), ..bill(flat, gas) });
        spend(&conn, "2026-09-10", pln, 1.0, 54000, gas, Some(flat));
        (conn, flat, gas, id)
    }

    fn due(conn: &Connection, id: i64, month: &str, today: &str) -> (&'static str, Option<(i64, String)>) {
        let board = board(conn, "2026-11", 3, today, None).unwrap();
        let cell = cell(&board, id, month);
        (cell.status, cell.recurring.as_ref().map(|r| (r.rule_id, r.date.clone())))
    }

    #[test]
    fn confirming_a_linked_recurring_occurrence_pays_the_bill_and_skipping_does_not() {
        let (mut conn, flat, gas, id) = recurring_setup();
        let rule = repeat(&conn, "expense", flat, gas, false);
        let today = "2026-11-29";
        let listed = query_schedules(&conn, Some(flat), "2026-11", today).unwrap();
        assert_eq!(listed[0].recurring, vec![PayingRule { rule_id: rule, description: "Gas monthly".into() }]);
        assert_eq!(due(&conn, id, "2026-09", today), ("paid", None));
        assert_eq!(due(&conn, id, "2026-10", today), ("missing", Some((rule, "2026-10-10".into()))));
        assert_eq!(due(&conn, id, "2026-11", today), ("missing", Some((rule, "2026-11-10".into()))));

        recurring::confirm(&mut conn, rule, "2026-10-10").unwrap();
        assert_eq!(due(&conn, id, "2026-10", today), ("paid", None));
        recurring::skip(&conn, rule, "2026-11-10").unwrap();
        assert_eq!(due(&conn, id, "2026-11", today), ("missing", None));
        assert_eq!(cell(&board(&conn, "2026-11", 3, today, None).unwrap(), id, "2026-11").paid, None);
    }

    #[test]
    fn a_due_occurrence_is_offered_while_the_period_is_not_yet_due() {
        let (conn, flat, gas, id) = recurring_setup();
        let rule = repeat(&conn, "expense", flat, gas, false);
        assert_eq!(due(&conn, id, "2026-11", "2026-11-12"), ("pending", Some((rule, "2026-11-10".into()))));
        assert_eq!(due(&conn, id, "2026-11", "2026-11-09"), ("pending", None));
    }

    #[test]
    fn a_recurring_occurrence_after_the_deadline_is_offered_for_its_own_month() {
        let (mut conn, flat, gas, id) = recurring_setup();
        let rule = repeat(&conn, "expense", flat, gas, false);
        conn.execute("UPDATE bill_schedules SET due_day = 5, grace_days = 0 WHERE id = ?1", params![id]).unwrap();
        let today = "2026-11-29";
        assert_eq!(due(&conn, id, "2026-10", today), ("missing", Some((rule, "2026-10-10".into()))));
        assert_eq!(due(&conn, id, "2026-11", today), ("missing", Some((rule, "2026-11-10".into()))));
        recurring::confirm(&mut conn, rule, "2026-10-10").unwrap();
        assert_eq!(due(&conn, id, "2026-10", today), ("late", None));
        assert_eq!(due(&conn, id, "2026-11", today), ("missing", Some((rule, "2026-11-10".into()))));
    }

    #[test]
    fn an_automatic_linked_rule_pays_the_bill_when_it_runs() {
        let (mut conn, flat, gas, id) = recurring_setup();
        let rule = repeat(&conn, "expense", flat, gas, true);
        let today = "2026-11-29";
        assert_eq!(due(&conn, id, "2026-10", today), ("missing", None));
        assert_eq!(recurring::run_auto(&mut conn, today).unwrap(), 2);
        assert_eq!(due(&conn, id, "2026-10", today), ("paid", None));
        assert_eq!(due(&conn, id, "2026-11", today), ("paid", None));
        let listed = query_schedules(&conn, Some(flat), "2026-11", today).unwrap();
        assert_eq!(listed[0].recurring.iter().map(|r| r.rule_id).collect::<Vec<_>>(), vec![rule]);
    }

    #[test]
    fn a_rule_for_another_property_or_category_is_not_linked() {
        let (mut conn, flat, gas, id) = recurring_setup();
        let other_flat = asset(&conn, "Loft", "real_estate", "rental");
        let power = category(&conn, "expense", Some("operating"), "Power");
        let rent = category(&conn, "income", None, "Rent");
        let rules = [
            repeat(&conn, "expense", other_flat, gas, false),
            repeat(&conn, "expense", flat, power, false),
            repeat(&conn, "income", flat, rent, false),
        ];
        let today = "2026-11-29";
        assert!(query_schedules(&conn, Some(flat), "2026-11", today).unwrap()[0].recurring.is_empty());
        assert_eq!(due(&conn, id, "2026-10", today), ("missing", None));
        for rule in rules {
            recurring::confirm(&mut conn, rule, "2026-10-10").unwrap();
        }
        assert_eq!(due(&conn, id, "2026-10", today), ("missing", None));
    }

    #[test]
    fn an_ended_schedule_offers_no_recurring_payment_and_keeps_its_status() {
        let (conn, flat, gas, id) = recurring_setup();
        repeat(&conn, "expense", flat, gas, false);
        conn.execute("UPDATE bill_schedules SET active_to = '2026-11-20' WHERE id = ?1", params![id]).unwrap();
        let today = "2026-11-29";
        assert_eq!(due(&conn, id, "2026-10", today), ("missing", None));
        assert_eq!(due(&conn, id, "2026-11", today), ("missing", None));
        assert!(query_schedules(&conn, Some(flat), "2026-11", today).unwrap()[0].recurring.is_empty());
    }

    #[test]
    fn an_ended_rule_is_no_longer_listed_as_paying_the_bill() {
        let (conn, flat, gas, _) = recurring_setup();
        let rule = repeat(&conn, "expense", flat, gas, true);
        conn.execute("UPDATE recurring_rules SET end_date = '2026-09-30' WHERE id = ?1", params![rule]).unwrap();
        assert!(query_schedules(&conn, Some(flat), "2026-11", "2026-11-29").unwrap()[0].recurring.is_empty());
    }

    #[test]
    fn the_skips_migration_upgrades_a_database_from_version_three() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(include_str!("../migrations/0001_initial.sql")).unwrap();
        conn.execute_batch(include_str!("../migrations/0002_recurring_occurrences.sql")).unwrap();
        conn.execute_batch(include_str!("../migrations/0003_profile_photo.sql")).unwrap();
        conn.execute_batch("PRAGMA user_version = 3; INSERT INTO currencies (code, name, is_base) VALUES ('PLN', 'zloty', 1);").unwrap();
        let flat = asset(&conn, "Flat", "real_estate", "rental");
        let gas = old_category(&conn, "Gas");
        conn.execute(
            "INSERT INTO bill_schedules (asset_id, category_id, frequency, due_day, expected_amount, grace_days, active_from) VALUES (?1, ?2, 'monthly', 10, NULL, 7, '2026-01-01')",
            params![flat, gas],
        )
        .unwrap();
        let id = conn.last_insert_rowid();
        db::migrate(&conn).unwrap();
        let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert_eq!(version, db::schema_version());
        set_skip(&conn, id, "2026-11", true).unwrap();
        assert_eq!(statuses(&board(&conn, "2026-11", 2, "2026-11-29", None).unwrap(), id), vec!["missing", "skipped"]);
    }

    fn series<'a>(trend: &'a BillTrend, asset_id: i64, category_id: i64) -> &'a [Option<i64>] {
        &trend.series.iter().find(|s| s.asset_id == asset_id && s.category_id == category_id).unwrap().values
    }

    #[test]
    fn the_trend_sums_each_calendar_month_per_property_in_base_currency() {
        let conn = setup();
        let flat2 = asset(&conn, "Flat 2", "real_estate", "rental");
        let flat3 = asset(&conn, "Flat 3", "real_estate", "rental");
        let gas = category(&conn, "expense", Some("operating"), "Gas");
        let pln = account(&conn, "PLN");
        let eur = account(&conn, "EUR");
        schedule(&conn, BillScheduleInput { active_from: "2026-01".into(), ..bill(flat2, gas) });
        schedule(&conn, BillScheduleInput { active_from: "2026-01".into(), ..bill(flat3, gas) });
        spend(&conn, "2026-08-31", pln, 1.0, 99999, gas, Some(flat2));
        spend(&conn, "2026-09-01", pln, 1.0, 10000, gas, Some(flat2));
        spend(&conn, "2026-09-20", pln, 1.0, 2500, gas, Some(flat2));
        spend(&conn, "2026-10-05", eur, 4.25, 4000, gas, Some(flat2));
        spend(&conn, "2026-12-01", pln, 1.0, 77777, gas, Some(flat2));
        spend(&conn, "2026-10-07", pln, 1.0, 20000, gas, Some(flat3));

        let shown = trend(&conn, "2026-11", 3).unwrap();
        assert_eq!(shown.months, vec!["2026-09", "2026-10", "2026-11"]);
        assert_eq!(shown.categories, vec![TrendCategory { category_id: gas, category_name: "Gas".into() }]);
        assert_eq!(shown.series.iter().map(|s| s.asset_name.as_str()).collect::<Vec<_>>(), vec!["Flat 2", "Flat 3"]);
        assert_eq!(series(&shown, flat2, gas), [Some(12500), Some(17000), None]);
        assert_eq!(series(&shown, flat3, gas), [None, Some(20000), None]);
        assert_eq!(trend(&conn, "2026-11-15", 0).unwrap().months, vec!["2026-11"]);
        assert_eq!(trend(&conn, "2026-11", 99).unwrap().months.len(), 24);
        assert_eq!(trend(&conn, "2026-11", 24).unwrap().months[0], "2024-12");
        assert_eq!(trend(&conn, "2026-13", 12).unwrap_err(), "invalid_date");
    }

    #[test]
    fn the_trend_counts_only_operating_expense_lines_of_the_property_and_category() {
        let conn = setup();
        let flat = asset(&conn, "Flat", "real_estate", "rental");
        let studio = asset(&conn, "Studio", "real_estate", "rental");
        let gas = category(&conn, "expense", Some("operating"), "Gas");
        let power = category(&conn, "expense", Some("operating"), "Electricity");
        let pln = account(&conn, "PLN");
        let eur = account(&conn, "EUR");
        schedule(&conn, bill(flat, gas));
        spend(&conn, "2026-11-04", pln, 1.0, 10000, gas, Some(flat));
        spend(&conn, "2026-11-04", pln, 1.0, 30000, gas, Some(studio));
        spend(&conn, "2026-11-04", pln, 1.0, 40000, power, Some(flat));
        spend(&conn, "2026-11-04", pln, 1.0, 50000, gas, None);
        conn.execute(
            "INSERT INTO transactions (kind, date, description, account_id, amount, rate_to_base, to_account_id, amount_to) VALUES ('transfer', '2026-11-04', 'move', ?1, 10000, 1.0, ?2, 10000)",
            params![pln, eur],
        )
        .unwrap();
        let transfer = conn.last_insert_rowid();
        conn.execute("INSERT INTO transaction_lines (transaction_id, amount, category_id, asset_id) VALUES (?1, 10000, ?2, ?3)", params![transfer, gas, flat]).unwrap();
        let shown = trend(&conn, "2026-11", 1).unwrap();
        assert_eq!(shown.series.len(), 1);
        assert_eq!(series(&shown, flat, gas), [Some(10000)]);

        conn.execute("UPDATE categories SET expense_class = 'capital' WHERE id = ?1", params![gas]).unwrap();
        assert_eq!(series(&trend(&conn, "2026-11", 1).unwrap(), flat, gas), [None]);
    }

    #[test]
    fn the_trend_lists_bills_of_active_properties_whose_range_overlaps_the_months() {
        let conn = setup();
        let flat = asset(&conn, "Flat", "real_estate", "rental");
        let sold = asset(&conn, "Sold", "real_estate", "rental");
        let gas = category(&conn, "expense", Some("operating"), "Gas");
        let water = category(&conn, "expense", Some("operating"), "Water");
        let power = category(&conn, "expense", Some("operating"), "Electricity");
        let heat = category(&conn, "expense", Some("operating"), "Heating");
        let old = schedule(&conn, BillScheduleInput { active_from: "2025-01".into(), ..bill(flat, gas) });
        conn.execute("UPDATE bill_schedules SET active_to = '2025-06-30' WHERE id = ?1", params![old]).unwrap();
        schedule(&conn, BillScheduleInput { active_from: "2026-09".into(), ..bill(flat, gas) });
        let ended = schedule(&conn, BillScheduleInput { active_from: "2025-01".into(), ..bill(flat, water) });
        conn.execute("UPDATE bill_schedules SET active_to = '2026-09-05' WHERE id = ?1", params![ended]).unwrap();
        let gone = schedule(&conn, BillScheduleInput { active_from: "2025-01".into(), ..bill(flat, heat) });
        conn.execute("UPDATE bill_schedules SET active_to = '2025-11-30' WHERE id = ?1", params![gone]).unwrap();
        schedule(&conn, BillScheduleInput { active_from: "2027-01".into(), ..bill(flat, power) });
        schedule(&conn, bill(sold, gas));
        conn.execute("UPDATE assets SET archived_at = datetime('now') WHERE id = ?1", params![sold]).unwrap();
        let pln = account(&conn, "PLN");
        spend(&conn, "2026-01-15", pln, 1.0, 9000, gas, Some(flat));

        let shown = trend(&conn, "2026-11", 12).unwrap();
        assert_eq!(shown.categories.iter().map(|c| c.category_name.as_str()).collect::<Vec<_>>(), vec!["Gas", "Water"]);
        assert_eq!(shown.series.iter().map(|s| (s.category_id, s.asset_id)).collect::<Vec<_>>(), vec![(gas, flat), (water, flat)]);
        assert_eq!(series(&shown, flat, gas)[1], Some(9000));
        assert!(trend(&conn, "2026-11", 1).unwrap().series.iter().all(|s| s.category_id == gas));
    }

    #[test]
    fn the_trend_shows_a_payment_made_ahead_in_the_next_period() {
        let conn = setup();
        let flat = asset(&conn, "Flat", "real_estate", "rental");
        let gas = category(&conn, "expense", Some("operating"), "Gas");
        let pln = account(&conn, "PLN");
        schedule(&conn, bill(flat, gas));
        spend(&conn, "2026-10-05", pln, 1.0, 54000, gas, Some(flat));
        spend(&conn, "2026-10-25", pln, 1.0, 53000, gas, Some(flat));
        assert_eq!(series(&trend(&conn, "2026-11", 3).unwrap(), flat, gas), [None, Some(54000), Some(53000)]);
    }

    #[test]
    fn the_trend_shows_a_late_payment_in_the_period_of_its_window() {
        let conn = setup();
        let flat = asset(&conn, "Flat", "real_estate", "rental");
        let gas = category(&conn, "expense", Some("operating"), "Gas");
        let water = category(&conn, "expense", Some("operating"), "Water");
        let pln = account(&conn, "PLN");
        schedule(&conn, BillScheduleInput { due_day: 25, grace_days: 10, ..bill(flat, gas) });
        schedule(&conn, BillScheduleInput { frequency: "quarterly".into(), ..bill(flat, water) });
        spend(&conn, "2026-11-03", pln, 1.0, 54000, gas, Some(flat));
        spend(&conn, "2026-08-20", pln, 1.0, 12000, water, Some(flat));
        let shown = trend(&conn, "2026-11", 4).unwrap();
        assert_eq!(series(&shown, flat, gas), [None, None, Some(54000), None]);
        assert_eq!(series(&shown, flat, water), [None, None, Some(12000), None]);
    }

    #[test]
    fn the_trend_follows_a_manual_override_to_another_period() {
        let conn = setup();
        let flat = asset(&conn, "Flat", "real_estate", "rental");
        let gas = category(&conn, "expense", Some("operating"), "Gas");
        let pln = account(&conn, "PLN");
        let id = schedule(&conn, bill(flat, gas));
        spend(&conn, "2026-10-10", pln, 1.0, 54000, gas, Some(flat));
        let late = spend(&conn, "2026-11-03", pln, 1.0, 50000, gas, Some(flat));
        assert_eq!(series(&trend(&conn, "2026-11", 3).unwrap(), flat, gas), [None, Some(54000), Some(50000)]);
        set_payment_period(&conn, id, late, Some("2026-09")).unwrap();
        assert_eq!(series(&trend(&conn, "2026-11", 3).unwrap(), flat, gas), [Some(50000), Some(54000), None]);
        set_payment_period(&conn, id, late, Some("2027-02")).unwrap();
        assert_eq!(series(&trend(&conn, "2026-11", 3).unwrap(), flat, gas), [None, Some(54000), None]);
    }

    #[test]
    fn the_trend_keeps_a_normal_payment_and_an_unmatched_one_in_their_own_month() {
        let conn = setup();
        let flat = asset(&conn, "Flat", "real_estate", "rental");
        let gas = category(&conn, "expense", Some("operating"), "Gas");
        let pln = account(&conn, "PLN");
        let id = schedule(&conn, BillScheduleInput { active_from: "2026-10".into(), ..bill(flat, gas) });
        spend(&conn, "2026-09-12", pln, 1.0, 30000, gas, Some(flat));
        spend(&conn, "2026-10-08", pln, 1.0, 54000, gas, Some(flat));
        spend(&conn, "2026-11-09", pln, 1.0, 55000, gas, Some(flat));
        assert_eq!(series(&trend(&conn, "2026-11", 3).unwrap(), flat, gas), [Some(30000), Some(54000), Some(55000)]);
        set_skip(&conn, id, "2026-10", true).unwrap();
        assert_eq!(series(&trend(&conn, "2026-11", 3).unwrap(), flat, gas), [Some(30000), Some(54000), Some(55000)]);
    }

    #[test]
    fn the_history_lists_payments_newest_first_with_the_board_periods() {
        let conn = setup();
        let flat = asset(&conn, "Flat", "real_estate", "rental");
        let studio = asset(&conn, "Studio", "real_estate", "rental");
        let gas = category(&conn, "expense", Some("operating"), "Gas");
        let water = category(&conn, "expense", Some("operating"), "Water");
        let pln = account(&conn, "PLN");
        let id = schedule(&conn, bill(flat, gas));
        schedule(&conn, bill(studio, gas));
        let early = spend(&conn, "2025-06-01", pln, 1.0, 40000, gas, Some(flat));
        let moved = spend(&conn, "2026-09-08", pln, 1.0, 54000, gas, Some(flat));
        let on_time = spend(&conn, "2026-10-05", pln, 1.0, 54000, gas, Some(flat));
        let ahead = spend(&conn, "2026-10-25", pln, 1.0, 53000, gas, Some(flat));
        spend(&conn, "2026-10-06", pln, 1.0, 54000, gas, Some(studio));
        spend(&conn, "2026-10-07", pln, 1.0, 9000, water, Some(flat));
        set_payment_period(&conn, id, moved, Some("2026-08")).unwrap();

        let shown = history(&conn, flat, gas, "2026-11-17").unwrap();
        assert_eq!(shown.iter().map(|p| p.transaction_id).collect::<Vec<_>>(), vec![ahead, on_time, moved, early]);
        let periods: Vec<(Option<&str>, bool)> = shown.iter().map(|p| (p.period.as_deref(), p.manual)).collect();
        assert_eq!(periods, vec![(Some("2026-11"), false), (Some("2026-10"), false), (Some("2026-08"), true), (None, false)]);
        assert_eq!((shown[0].amount, shown[0].date.as_str()), (53000, "2026-10-25"));
        let on_board = board(&conn, "2026-11", 4, "2026-11-17", None).unwrap();
        assert_eq!(payments_of(&on_board, id, "2026-11"), vec![(ahead, false)]);
        assert_eq!(payments_of(&on_board, id, "2026-08"), vec![(moved, true)]);
    }

    #[test]
    fn negative_and_zero_expenses_are_never_bill_payments() {
        let conn = setup();
        let flat = asset(&conn, "Flat", "real_estate", "rental");
        let gas = category(&conn, "expense", Some("operating"), "Gas");
        let pln = account(&conn, "PLN");
        let id = schedule(&conn, BillScheduleInput { expected_amount: Some(10000), ..bill(flat, gas) });
        let paid = spend(&conn, "2026-09-05", pln, 1.0, 10000, gas, Some(flat));
        let shown_before = board(&conn, "2026-10", 2, "2026-10-20", None).unwrap();
        let history_before = history(&conn, flat, gas, "2026-10-20").unwrap();

        let returned = spend(&conn, "2026-09-12", pln, 1.0, -4000, gas, Some(flat));
        let zero = spend(&conn, "2026-10-08", pln, 1.0, 0, gas, Some(flat));
        let shown = board(&conn, "2026-10", 2, "2026-10-20", None).unwrap();
        assert_eq!(statuses(&shown, id), statuses(&shown_before, id));
        assert_eq!(statuses(&shown, id), vec!["paid", "missing"]);
        assert_eq!(cell(&shown, id, "2026-09").paid, Some(10000));
        assert_eq!(cell(&shown, id, "2026-10").paid, None);
        assert_eq!(payments_of(&shown, id, "2026-09"), vec![(paid, false)]);
        assert!(payments_of(&shown, id, "2026-10").is_empty());
        let listed: Vec<i64> = history(&conn, flat, gas, "2026-10-20").unwrap().iter().map(|p| p.transaction_id).collect();
        assert_eq!(listed, history_before.iter().map(|p| p.transaction_id).collect::<Vec<_>>());
        assert_eq!(listed, vec![paid]);
        for transaction in [returned, zero] {
            assert_eq!(set_payment_period(&conn, id, transaction, Some("2026-10")).unwrap_err(), "bill_payment_invalid");
        }
        let spent: i64 = conn
            .query_row("SELECT SUM(base_amount) FROM line_values WHERE category_id = ?1 AND asset_id = ?2", params![gas, flat], |r| r.get(0))
            .unwrap();
        assert_eq!(spent, 6000);
    }

    fn payments_of(board: &BillsBoard, schedule_id: i64, month: &str) -> Vec<(i64, bool)> {
        cell(board, schedule_id, month).payments.iter().map(|p| (p.transaction_id, p.manual)).collect()
    }

    #[test]
    fn a_second_payment_in_a_paid_period_prepays_the_next_one() {
        let conn = setup();
        let flat = asset(&conn, "Flat", "real_estate", "rental");
        let gas = category(&conn, "expense", Some("operating"), "Gas");
        let pln = account(&conn, "PLN");
        let id = schedule(&conn, bill(flat, gas));
        let october = spend(&conn, "2026-10-10", pln, 1.0, 54000, gas, Some(flat));
        let november = spend(&conn, "2026-10-25", pln, 1.0, 54000, gas, Some(flat));
        let shown = board(&conn, "2026-11", 2, "2026-11-29", None).unwrap();
        assert_eq!(statuses(&shown, id), vec!["paid", "paid"]);
        assert_eq!((cell(&shown, id, "2026-10").paid, cell(&shown, id, "2026-11").paid), (Some(54000), Some(54000)));
        assert_eq!(payments_of(&shown, id, "2026-10"), vec![(october, false)]);
        assert_eq!(payments_of(&shown, id, "2026-11"), vec![(november, false)]);
        assert_eq!(cell(&shown, id, "2026-11").move_to, vec!["2026-09", "2026-10", "2026-12", "2027-01"]);
        assert_eq!(statuses(&board(&conn, "2026-12", 1, "2026-12-29", None).unwrap(), id), vec!["missing"]);

        let third = spend(&conn, "2026-10-28", pln, 1.0, 54000, gas, Some(flat));
        let shown = board(&conn, "2026-11", 2, "2026-11-29", None).unwrap();
        assert_eq!(statuses(&shown, id), vec!["unusual", "paid"]);
        assert_eq!(payments_of(&shown, id, "2026-10"), vec![(october, false), (third, false)]);
    }

    #[test]
    fn an_early_payment_pays_the_older_period_while_it_is_unpaid() {
        let conn = setup();
        let flat = asset(&conn, "Flat", "real_estate", "rental");
        let gas = category(&conn, "expense", Some("operating"), "Gas");
        let pln = account(&conn, "PLN");
        let id = schedule(&conn, bill(flat, gas));
        let early = spend(&conn, "2026-10-25", pln, 1.0, 54000, gas, Some(flat));
        let shown = board(&conn, "2026-11", 2, "2026-11-29", None).unwrap();
        assert_eq!(statuses(&shown, id), vec!["late", "missing"]);
        assert_eq!(payments_of(&shown, id, "2026-10"), vec![(early, false)]);
        assert!(cell(&shown, id, "2026-11").move_to.is_empty());
    }

    #[test]
    fn partial_payments_in_one_window_add_up_before_any_prepayment() {
        let conn = setup();
        let flat = asset(&conn, "Flat", "real_estate", "rental");
        let gas = category(&conn, "expense", Some("operating"), "Gas");
        let pln = account(&conn, "PLN");
        let id = schedule(&conn, bill(flat, gas));
        spend(&conn, "2026-10-05", pln, 1.0, 30000, gas, Some(flat));
        spend(&conn, "2026-10-08", pln, 1.0, 24000, gas, Some(flat));
        spend(&conn, "2026-10-20", pln, 1.0, 54000, gas, Some(flat));
        let shown = board(&conn, "2026-11", 2, "2026-11-29", None).unwrap();
        assert_eq!(statuses(&shown, id), vec!["paid", "paid"]);
        assert_eq!((cell(&shown, id, "2026-10").paid, cell(&shown, id, "2026-11").paid), (Some(54000), Some(54000)));
    }

    #[test]
    fn a_payment_can_be_moved_to_an_earlier_or_a_later_period_and_back() {
        let conn = setup();
        let flat = asset(&conn, "Flat", "real_estate", "rental");
        let gas = category(&conn, "expense", Some("operating"), "Gas");
        let pln = account(&conn, "PLN");
        let id = schedule(&conn, bill(flat, gas));
        let october = spend(&conn, "2026-10-10", pln, 1.0, 54000, gas, Some(flat));
        let late = spend(&conn, "2026-11-03", pln, 1.0, 54000, gas, Some(flat));
        let shown = |today: &str| board(&conn, "2026-11", 3, today, None).unwrap();
        assert_eq!(statuses(&shown("2026-11-29"), id), vec!["missing", "paid", "paid"]);

        set_payment_period(&conn, id, late, Some("2026-09")).unwrap();
        let moved = shown("2026-11-29");
        assert_eq!(statuses(&moved, id), vec!["late", "paid", "missing"]);
        assert_eq!(payments_of(&moved, id, "2026-09"), vec![(late, true)]);

        set_payment_period(&conn, id, late, None).unwrap();
        set_payment_period(&conn, id, october, Some("2026-12-15")).unwrap();
        let ahead = shown("2026-11-29");
        assert_eq!(statuses(&ahead, id), vec!["missing", "missing", "paid"]);
        assert_eq!(payments_of(&ahead, id, "2026-11"), vec![(late, false)]);
        let december = board(&conn, "2026-12", 1, "2026-12-29", None).unwrap();
        assert_eq!((statuses(&december, id), payments_of(&december, id, "2026-12")), (vec!["paid"], vec![(october, true)]));

        set_payment_period(&conn, id, october, None).unwrap();
        set_payment_period(&conn, id, october, None).unwrap();
        assert_eq!(statuses(&shown("2026-11-29"), id), vec!["missing", "paid", "paid"]);

        let other = category(&conn, "expense", Some("operating"), "Water");
        let water = spend(&conn, "2026-10-10", pln, 1.0, 1000, other, Some(flat));
        assert_eq!(set_payment_period(&conn, id, water, Some("2026-10")).unwrap_err(), "bill_payment_invalid");
        assert_eq!(set_payment_period(&conn, id, 999, Some("2026-10")).unwrap_err(), "bill_payment_invalid");
        assert_eq!(set_payment_period(&conn, 999, late, Some("2026-10")).unwrap_err(), "not_found");
        assert_eq!(set_payment_period(&conn, id, late, Some("2025-12")).unwrap_err(), "bill_not_due");
        assert_eq!(set_payment_period(&conn, id, late, Some("2026-13")).unwrap_err(), "invalid_date");
    }

    #[test]
    fn a_moved_payment_stays_moved_after_an_edit_and_a_deleted_one_comes_back_with_its_period() {
        let mut conn = setup();
        let flat = asset(&conn, "Flat", "real_estate", "rental");
        let gas = category(&conn, "expense", Some("operating"), "Gas");
        let pln = account(&conn, "PLN");
        let id = schedule(&conn, bill(flat, gas));
        let payment = spend(&conn, "2026-10-10", pln, 1.0, 54000, gas, Some(flat));
        set_payment_period(&conn, id, payment, Some("2026-11")).unwrap();
        set_payment_period(&conn, id, payment, Some("2026-09")).unwrap();
        set_payment_period(&conn, id, payment, Some("2026-11")).unwrap();
        assert_eq!(statuses(&board(&conn, "2026-11", 2, "2026-11-29", None).unwrap(), id), vec!["missing", "paid"]);

        let edited = crate::commands::TransactionInput {
            kind: "expense".into(),
            date: "2026-10-12".into(),
            description: "Gas".into(),
            account_id: pln,
            to_account_id: None,
            amount: 50000,
            amount_to: None,
            lines: vec![crate::commands::LineInput { id: None, amount: 50000, category_id: Some(gas), asset_id: Some(flat), increases_asset_value: false, ..Default::default() }],
        };
        crate::commands::save_transaction(&mut conn, Some(payment), &edited).unwrap();
        let rebuilt = board(&conn, "2026-11", 2, "2026-11-29", None).unwrap();
        assert_eq!(statuses(&rebuilt, id), vec!["missing", "paid"]);
        assert_eq!(payments_of(&rebuilt, id, "2026-11"), vec![(payment, true)]);

        let deleted = crate::commands::remove_transaction(&mut conn, payment).unwrap();
        let left: i64 = conn.query_row("SELECT COUNT(*) FROM bill_payment_overrides", [], |r| r.get(0)).unwrap();
        assert_eq!(left, 0);
        assert_eq!(statuses(&board(&conn, "2026-11", 2, "2026-11-29", None).unwrap(), id), vec!["missing", "missing"]);
        let mut log = crate::commands::UndoLog::default();
        let token = log.push("p", deleted);
        log.undo(&mut conn, "p", token).unwrap();
        let restored = board(&conn, "2026-11", 2, "2026-11-29", None).unwrap();
        assert_eq!(payments_of(&restored, id, "2026-11"), vec![(payment, true)]);
    }

    #[test]
    fn an_override_to_a_month_that_is_no_longer_due_falls_back_to_automatic() {
        let conn = setup();
        let flat = asset(&conn, "Flat", "real_estate", "rental");
        let gas = category(&conn, "expense", Some("operating"), "Gas");
        let pln = account(&conn, "PLN");
        let id = schedule(&conn, bill(flat, gas));
        let payment = spend(&conn, "2026-10-10", pln, 1.0, 54000, gas, Some(flat));
        set_payment_period(&conn, id, payment, Some("2026-11")).unwrap();
        conn.execute("UPDATE bill_schedules SET frequency = 'bimonthly', active_from = '2026-10-01' WHERE id = ?1", params![id]).unwrap();
        let shown = board(&conn, "2026-11", 3, "2026-11-29", None).unwrap();
        assert_eq!(statuses(&shown, id), vec!["none", "paid", "none"]);
        assert_eq!(payments_of(&shown, id, "2026-10"), vec![(payment, false)]);
    }

    #[test]
    fn the_overrides_migration_upgrades_a_database_from_version_five() {
        let conn = Connection::open_in_memory().unwrap();
        for sql in [
            include_str!("../migrations/0001_initial.sql"),
            include_str!("../migrations/0002_recurring_occurrences.sql"),
            include_str!("../migrations/0003_profile_photo.sql"),
            include_str!("../migrations/0004_bill_skips.sql"),
            include_str!("../migrations/0005_asset_disposal.sql"),
        ] {
            conn.execute_batch(sql).unwrap();
        }
        conn.execute_batch("PRAGMA user_version = 5; INSERT INTO currencies (code, name, is_base) VALUES ('PLN', 'zloty', 1);").unwrap();
        let flat = asset(&conn, "Flat", "real_estate", "rental");
        let gas = old_category(&conn, "Gas");
        let pln = account(&conn, "PLN");
        conn.execute(
            "INSERT INTO bill_schedules (asset_id, category_id, frequency, due_day, expected_amount, grace_days, active_from) VALUES (?1, ?2, 'monthly', 10, 54000, 7, '2026-01')",
            params![flat, gas],
        )
        .unwrap();
        let id = conn.last_insert_rowid();
        set_skip(&conn, id, "2026-09", true).unwrap();
        let payment = spend(&conn, "2026-10-10", pln, 1.0, 54000, gas, Some(flat));
        db::migrate(&conn).unwrap();
        let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert_eq!(version, db::schema_version());
        assert_eq!(statuses(&board(&conn, "2026-11", 3, "2026-11-29", None).unwrap(), id), vec!["skipped", "paid", "missing"]);
        set_payment_period(&conn, id, payment, Some("2026-11")).unwrap();
        assert_eq!(statuses(&board(&conn, "2026-11", 3, "2026-11-29", None).unwrap(), id), vec!["skipped", "missing", "paid"]);
    }

    #[test]
    fn a_period_marked_not_applicable_keeps_its_own_payment_and_the_next_stays_pending() {
        let conn = setup();
        let flat = asset(&conn, "Flat", "real_estate", "rental");
        let water = category(&conn, "expense", Some("operating"), "Water");
        let pln = account(&conn, "PLN");
        let id = schedule(&conn, BillScheduleInput { expected_amount: Some(10000), active_from: "2026-10".into(), ..bill(flat, water) });
        let payment = spend(&conn, "2026-10-05", pln, 1.0, 20000, water, Some(flat));
        assert_eq!(statuses(&board(&conn, "2026-11", 2, "2026-11-05", None).unwrap(), id), vec!["unusual", "pending"]);
        set_skip(&conn, id, "2026-10", true).unwrap();
        let shown = board(&conn, "2026-11", 2, "2026-11-05", None).unwrap();
        assert_eq!(statuses(&shown, id), vec!["skipped", "pending"]);
        assert_eq!(payments_of(&shown, id, "2026-10"), vec![(payment, false)]);
        assert_eq!(cell(&shown, id, "2026-11").paid, None);
    }

    #[test]
    fn moving_a_payment_into_a_paid_period_leaves_its_payment_in_place() {
        let conn = setup();
        let flat = asset(&conn, "Flat", "real_estate", "rental");
        let gas = category(&conn, "expense", Some("operating"), "Gas");
        let pln = account(&conn, "PLN");
        let id = schedule(&conn, bill(flat, gas));
        let october = spend(&conn, "2026-10-10", pln, 1.0, 54000, gas, Some(flat));
        let second = spend(&conn, "2026-10-25", pln, 1.0, 54000, gas, Some(flat));
        let november = spend(&conn, "2026-11-12", pln, 1.0, 54000, gas, Some(flat));
        let shown = board(&conn, "2026-12", 3, "2026-12-29", None).unwrap();
        assert_eq!(statuses(&shown, id), vec!["paid", "paid", "paid"]);
        assert_eq!(payments_of(&shown, id, "2026-12"), vec![(november, false)]);

        set_payment_period(&conn, id, second, Some("2026-10")).unwrap();
        let moved = board(&conn, "2026-12", 3, "2026-12-29", None).unwrap();
        assert_eq!(statuses(&moved, id), vec!["unusual", "paid", "missing"]);
        assert_eq!(payments_of(&moved, id, "2026-10"), vec![(october, false), (second, true)]);
        assert_eq!(payments_of(&moved, id, "2026-11"), vec![(november, false)]);
        assert_eq!(cell(&moved, id, "2026-10").paid, Some(108000));
    }

    fn key(schedule_id: i64, month: &str, status: &str) -> BillProblemKey {
        BillProblemKey { schedule_id, month: month.into(), status: status.into() }
    }

    fn listed(board: &BillsBoard) -> Vec<(i64, String, &'static str)> {
        board.problems.iter().map(|p| (p.schedule_id, p.month.clone(), p.status)).collect()
    }

    fn badge(conn: &Connection, month: &str, today: &str) -> usize {
        let counts = badge_counts(conn, month, today).unwrap();
        let shown = board(conn, month, 1, today, None).unwrap();
        assert_eq!((counts.schedules, counts.attention), (shown.schedules, shown.problems.len()));
        counts.attention
    }

    fn acknowledge_listed(conn: &mut Connection, board: &BillsBoard) {
        let keys: Vec<BillProblemKey> = board.problems.iter().map(|p| key(p.schedule_id, &p.month, p.status)).collect();
        acknowledge(conn, &keys).unwrap();
    }

    #[test]
    fn board_rows_add_up_by_bill_period_and_match_the_property_operating_costs() {
        let conn = setup();
        let flat = asset(&conn, "Flat", "real_estate", "rental");
        let house = asset(&conn, "House", "real_estate", "own_use");
        let car = asset(&conn, "Car", "vehicle", "vehicle");
        let gas = category(&conn, "expense", Some("operating"), "Gas");
        let internet = category(&conn, "expense", Some("operating"), "Internet");
        let water = category(&conn, "expense", Some("operating"), "Water");
        let tax = category(&conn, "expense", Some("operating"), "Tax");
        let repair = category(&conn, "expense", Some("capital"), "Repair");
        let rent = category(&conn, "income", None, "Rent");
        let pln = account(&conn, "PLN");
        let old = schedule(&conn, BillScheduleInput { active_from: "2026-01".into(), ..bill(flat, gas) });
        conn.execute("UPDATE bill_schedules SET active_to = '2026-09-30' WHERE id = ?1", params![old]).unwrap();
        let new = schedule(&conn, BillScheduleInput { active_from: "2026-10".into(), due_day: 28, expected_amount: Some(60000), ..bill(flat, gas) });
        let net = schedule(&conn, BillScheduleInput { active_from: "2026-10".into(), expected_amount: Some(6000), ..bill(flat, internet) });
        let june_paid_for_july = spend(&conn, "2026-06-28", pln, 1.0, 50000, gas, Some(flat));
        let july_paid_for_june = spend(&conn, "2026-07-03", pln, 1.0, 54000, gas, Some(flat));
        set_payment_period(&conn, old, june_paid_for_july, Some("2026-07")).unwrap();
        set_payment_period(&conn, old, july_paid_for_june, Some("2026-06")).unwrap();
        spend(&conn, "2026-08-09", pln, 1.0, 54000, gas, Some(flat));
        spend(&conn, "2026-09-09", pln, 1.0, 54000, gas, Some(flat));
        let october_bill = spend(&conn, "2026-11-03", pln, 1.0, 60000, gas, Some(flat));
        spend(&conn, "2026-12-03", pln, 1.0, 60000, gas, Some(flat));
        spend(&conn, "2026-08-05", pln, 1.0, 6000, internet, Some(flat));
        spend(&conn, "2026-07-20", pln, 4.0, 2500, water, Some(flat));
        spend(&conn, "2026-11-20", pln, 1.0, 9000, water, Some(house));
        spend(&conn, "2026-03-15", pln, 1.0, 41200, tax, Some(house));
        spend(&conn, "2026-09-15", pln, 1.0, 41200, tax, Some(house));
        spend(&conn, "2026-10-01", pln, 1.0, 500000, repair, Some(house));
        spend(&conn, "2026-10-02", pln, 1.0, 30000, water, Some(car));
        spend(&conn, "2026-10-03", pln, 1.0, 7000, water, None);
        conn.execute("INSERT INTO transactions (kind, date, description, account_id, amount, rate_to_base) VALUES ('income', '2026-10-10', 'rent', ?1, 250000, 1.0)", params![pln]).unwrap();
        let income = conn.last_insert_rowid();
        conn.execute("INSERT INTO transaction_lines (transaction_id, amount, category_id, asset_id) VALUES (?1, 250000, ?2, ?3)", params![income, rent, flat]).unwrap();

        let shown = board(&conn, "2026-12", 6, "2026-12-29", None).unwrap();
        assert_eq!(shown.months, vec!["2026-07", "2026-08", "2026-09", "2026-10", "2026-11", "2026-12"]);
        let row_of = |id: i64| shown.rows.iter().find(|r| r.schedule_id == id).unwrap();
        assert_eq!(row_of(old).amounts, vec![50000, 54000, 54000, 0, 0, 0]);
        assert_eq!(row_of(new).amounts, vec![0, 0, 0, 60000, 60000, 0]);
        assert_eq!(row_of(net).amounts, vec![0, 6000, 0, 0, 0, 0]);
        let october = &row_of(new).cells[3];
        assert_eq!((october.status, october.paid), ("paid", Some(60000)));
        assert_eq!(october.payments.iter().map(|p| p.transaction_id).collect::<Vec<_>>(), vec![october_bill]);
        for row in &shown.rows {
            for (cell, amount) in row.cells.iter().zip(&row.amounts) {
                if cell.status != "none" {
                    assert_eq!(cell.paid.unwrap_or(0), *amount, "{} {}", row.category_name, cell.month);
                }
            }
        }
        let paid: Vec<(i64, i64, Vec<i64>)> = shown.paid.iter().map(|p| (p.asset_id, p.category_id, p.amounts.clone())).collect();
        assert_eq!(paid, vec![(flat, water, vec![10000, 0, 0, 0, 0, 0]), (house, tax, vec![0, 0, 41200, 0, 0, 0]), (house, water, vec![0, 0, 0, 0, 9000, 0])]);

        let visible = |asset: Option<i64>| -> Vec<i64> {
            (0..6)
                .map(|i| {
                    let bills: i64 = shown.rows.iter().filter(|r| asset.is_none_or(|a| r.asset_id == a)).map(|r| r.amounts[i]).sum();
                    let plain: i64 = shown.paid.iter().filter(|p| asset.is_none_or(|a| p.asset_id == a)).map(|p| p.amounts[i]).sum();
                    bills + plain
                })
                .collect()
        };
        assert_eq!(visible(Some(flat)), vec![60000, 60000, 54000, 60000, 60000, 0]);
        assert_eq!(visible(Some(house)), vec![0, 0, 41200, 0, 9000, 0]);
        let razem = visible(None);
        assert_eq!(razem, vec![60000, 60000, 95200, 60000, 69000, 0]);

        let costs: Vec<i64> = shown
            .months
            .iter()
            .map(|month| {
                let figures = serde_json::to_value(crate::assets::query_property_period(&conn, month, month).unwrap()).unwrap();
                figures["totals"]["rental_costs"].as_i64().unwrap() + figures["totals"]["own_use_costs"].as_i64().unwrap()
            })
            .collect();
        assert_eq!(costs, vec![64000, 60000, 95200, 0, 69000, 60000]);
        let window_costs: i64 = costs.iter().sum();
        assert_eq!(razem.iter().sum::<i64>(), window_costs - 54000 + 50000);

        let only_house = board(&conn, "2026-12", 6, "2026-12-29", Some(house)).unwrap();
        assert!(only_house.rows.is_empty());
        assert_eq!(only_house.paid.iter().map(|p| p.category_id).collect::<Vec<_>>(), vec![tax, water]);
    }

    #[test]
    fn the_badge_knows_about_property_costs_without_any_schedule() {
        let conn = setup();
        let car = asset(&conn, "Car", "vehicle", "vehicle");
        let flat = asset(&conn, "Flat", "real_estate", "rental");
        let water = category(&conn, "expense", Some("operating"), "Water");
        let repair = category(&conn, "expense", Some("capital"), "Repair");
        let pln = account(&conn, "PLN");
        spend(&conn, "2026-10-02", pln, 1.0, 30000, water, Some(car));
        spend(&conn, "2026-10-03", pln, 1.0, 500000, repair, Some(flat));
        assert_eq!(badge_counts(&conn, "2026-11", "2026-11-29").unwrap(), BillsBadge { schedules: 0, attention: 0, property_costs: false });
        spend(&conn, "2026-10-04", pln, 1.0, 9000, water, Some(flat));
        assert_eq!(badge_counts(&conn, "2026-11", "2026-11-29").unwrap(), BillsBadge { schedules: 0, attention: 0, property_costs: true });
    }

    #[test]
    fn acknowledging_problems_clears_the_badge_and_the_banner_but_keeps_the_statuses() {
        let mut conn = setup();
        assert_eq!(badge_counts(&conn, "2026-11", "2026-11-29").unwrap(), BillsBadge { schedules: 0, attention: 0, property_costs: false });
        let flat = asset(&conn, "Flat", "real_estate", "rental");
        let water = category(&conn, "expense", Some("operating"), "Water");
        let gas = category(&conn, "expense", Some("operating"), "Gas");
        let pln = account(&conn, "PLN");
        let unusual = schedule(&conn, BillScheduleInput { expected_amount: Some(10000), active_from: "2026-10".into(), ..bill(flat, water) });
        let missing = schedule(&conn, BillScheduleInput { active_from: "2026-10".into(), ..bill(flat, gas) });
        spend(&conn, "2026-10-05", pln, 1.0, 10000, water, Some(flat));
        spend(&conn, "2026-11-05", pln, 1.0, 20000, water, Some(flat));
        spend(&conn, "2026-10-10", pln, 1.0, 54000, gas, Some(flat));
        let today = "2026-11-29";

        let shown = board(&conn, "2026-11", 2, today, None).unwrap();
        assert_eq!(statuses(&shown, unusual), vec!["paid", "unusual"]);
        assert_eq!(statuses(&shown, missing), vec!["paid", "missing"]);
        assert_eq!(listed(&shown), vec![(missing, "2026-11".into(), "missing"), (unusual, "2026-11".into(), "unusual")]);
        assert_eq!(badge(&conn, "2026-11", today), 2);

        acknowledge_listed(&mut conn, &shown);
        let after = board(&conn, "2026-11", 2, today, None).unwrap();
        assert!(after.problems.is_empty());
        assert_eq!(badge(&conn, "2026-11", today), 0);
        assert_eq!(statuses(&after, unusual), vec!["paid", "unusual"]);
        assert_eq!(statuses(&after, missing), vec!["paid", "missing"]);
        assert!(cell(&after, missing, "2026-11").acknowledged);
        assert!(!cell(&after, missing, "2026-10").acknowledged);

        let december = "2026-12-29";
        spend(&conn, "2026-12-05", pln, 1.0, 10000, water, Some(flat));
        assert_eq!(listed(&board(&conn, "2026-12", 2, december, None).unwrap()), vec![(missing, "2026-12".into(), "missing")]);
        assert_eq!(badge(&conn, "2026-12", december), 1);

        let late_gas = spend(&conn, "2026-11-20", pln, 1.0, 90000, gas, Some(flat));
        let changed = board(&conn, "2026-11", 2, today, None).unwrap();
        assert_eq!(statuses(&changed, missing), vec!["paid", "unusual"]);
        assert_eq!(listed(&changed), vec![(missing, "2026-11".into(), "unusual")]);
        assert_eq!(badge(&conn, "2026-11", today), 1);

        conn.execute("DELETE FROM transaction_lines WHERE transaction_id = ?1", params![late_gas]).unwrap();
        conn.execute("DELETE FROM transactions WHERE id = ?1", params![late_gas]).unwrap();
        let back = board(&conn, "2026-11", 2, today, None).unwrap();
        assert_eq!(statuses(&back, missing), vec!["paid", "missing"]);
        assert!(back.problems.is_empty());
    }

    #[test]
    fn acknowledgements_are_validated_and_removed_with_their_schedule() {
        let mut conn = setup();
        let flat = asset(&conn, "Flat", "real_estate", "rental");
        let gas = category(&conn, "expense", Some("operating"), "Gas");
        let id = schedule(&conn, BillScheduleInput { active_from: "2026-10".into(), ..bill(flat, gas) });
        assert_eq!(acknowledge(&mut conn, &[key(id, "2026-11", "paid")]).unwrap_err(), "invalid_bill_problem");
        assert_eq!(acknowledge(&mut conn, &[key(id, "2026-11", "missing"), key(999, "2026-11", "missing")]).unwrap_err(), "not_found");
        let stored = |conn: &Connection| conn.query_row("SELECT COUNT(*) FROM bill_acknowledgements", [], |r| r.get::<_, i64>(0)).unwrap();
        assert_eq!(stored(&conn), 0);
        acknowledge(&mut conn, &[key(id, "2026-11-01", "missing"), key(id, "2026-11", "missing")]).unwrap();
        assert_eq!(stored(&conn), 1);
        assert!(board(&conn, "2026-11", 1, "2026-11-29", None).unwrap().problems.is_empty());
        delete_schedule(&conn, id).unwrap();
        assert_eq!(stored(&conn), 0);
    }

    #[test]
    fn the_acknowledgements_migration_upgrades_a_database_from_version_eight_after_a_backup() {
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("bbb-bill-acknowledgements-{nanos}"));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("budget.db");
        let (id, flat) = {
            let conn = Connection::open(&path).unwrap();
            for sql in [
                include_str!("../migrations/0001_initial.sql"),
                include_str!("../migrations/0002_recurring_occurrences.sql"),
                include_str!("../migrations/0003_profile_photo.sql"),
                include_str!("../migrations/0004_bill_skips.sql"),
                include_str!("../migrations/0005_asset_disposal.sql"),
                include_str!("../migrations/0006_bill_payment_overrides.sql"),
                include_str!("../migrations/0007_property_types.sql"),
                include_str!("../migrations/0008_property_categories.sql"),
            ] {
                conn.execute_batch(sql).unwrap();
            }
            crate::property_categories::migrate_existing(&conn).unwrap();
            conn.execute_batch("PRAGMA user_version = 8; INSERT INTO currencies (code, name, is_base) VALUES ('PLN', 'zloty', 1);").unwrap();
            let flat = asset(&conn, "Flat", "real_estate", "rental");
            let gas = category(&conn, "expense", Some("operating"), "Gas");
            let pln = account(&conn, "PLN");
            conn.execute(
                "INSERT INTO bill_schedules (asset_id, category_id, frequency, due_day, expected_amount, grace_days, active_from) VALUES (?1, ?2, 'monthly', 10, 54000, 7, '2026-09')",
                params![flat, gas],
            )
            .unwrap();
            let id = conn.last_insert_rowid();
            set_skip(&conn, id, "2026-09", true).unwrap();
            spend(&conn, "2026-10-10", pln, 1.0, 54000, gas, Some(flat));
            (id, flat)
        };
        let backups = dir.join("backups");
        let mut conn = db::open_profile(&path, Some(&backups)).unwrap();
        let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert_eq!(version, db::schema_version());
        let table: i64 = conn.query_row("SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'bill_acknowledgements'", [], |r| r.get(0)).unwrap();
        assert_eq!(table, 1);
        let transactions: i64 = conn.query_row("SELECT COUNT(*) FROM transactions", [], |r| r.get(0)).unwrap();
        assert_eq!(transactions, 1);
        let shown = board(&conn, "2026-11", 3, "2026-11-29", None).unwrap();
        assert_eq!(statuses(&shown, id), vec!["skipped", "paid", "missing"]);
        assert_eq!(listed(&shown), vec![(id, "2026-11".into(), "missing")]);
        assert_eq!(shown.rows[0].asset_id, flat);
        acknowledge_listed(&mut conn, &shown);
        assert_eq!(badge(&conn, "2026-11", "2026-11-29"), 0);

        let names: Vec<String> = std::fs::read_dir(&backups).unwrap().filter_map(|f| f.ok()).map(|f| f.file_name().to_string_lossy().into_owned()).collect();
        assert_eq!(names.len(), 1);
        assert!(names[0].starts_with("backup-") && names[0].ends_with("-before-0009.db"), "{}", names[0]);
        let copy = Connection::open(backups.join(&names[0])).unwrap();
        let copied: i64 = copy.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert_eq!(copied, 8);
        let copied_schedules: i64 = copy.query_row("SELECT COUNT(*) FROM bill_schedules", [], |r| r.get(0)).unwrap();
        assert_eq!(copied_schedules, 1);
        drop(copy);
        drop(conn);
        db::open_profile(&path, Some(&backups)).unwrap();
        assert_eq!(std::fs::read_dir(&backups).unwrap().count(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    use crate::refunds::{RefundInput, RefundPayoutInput, add_refund, remove_refund, tests::insert_older_refund};

    fn refund_line(conn: &mut Connection, transaction_id: i64, date: &str, line_id: i64, amount: i64) -> Res<i64> {
        let account_id = conn.query_row("SELECT account_id FROM transactions WHERE id = ?1", params![transaction_id], |r| r.get(0)).unwrap();
        let input = RefundInput {
            transaction_id,
            line_id,
            date: date.into(),
            payouts: vec![RefundPayoutInput { account_id, amount, received: None }],
        };
        add_refund(conn, &input, "2027-12-31")
    }

    fn refund(conn: &mut Connection, transaction_id: i64, date: &str, amount: i64) -> i64 {
        let line_id = conn.query_row("SELECT MIN(id) FROM transaction_lines WHERE transaction_id = ?1", params![transaction_id], |r| r.get(0)).unwrap();
        refund_line(conn, transaction_id, date, line_id, amount).unwrap()
    }

    #[test]
    fn a_full_refund_reassigns_the_later_and_paid_ahead_payments() {
        let mut conn = setup();
        let flat = asset(&conn, "Flat", "real_estate", "rental");
        let gas = category(&conn, "expense", Some("operating"), "Gas");
        let pln = account(&conn, "PLN");
        let id = schedule(&conn, bill(flat, gas));
        let today = "2026-12-29";
        let first = spend(&conn, "2026-10-10", pln, 1.0, 54000, gas, Some(flat));
        let ahead = spend(&conn, "2026-10-25", pln, 1.0, 54000, gas, Some(flat));
        let last = spend(&conn, "2026-11-12", pln, 1.0, 54000, gas, Some(flat));
        let shown = |conn: &Connection| {
            let shown = board(conn, "2026-12", 3, today, None).unwrap();
            let paid = ["2026-10", "2026-11", "2026-12"].map(|m| payments_of(&shown, id, m).iter().map(|p| p.0).collect::<Vec<_>>());
            (statuses(&shown, id), paid)
        };
        let before = shown(&conn);
        assert_eq!(before, (vec!["paid", "paid", "paid"], [vec![first], vec![ahead], vec![last]]));
        assert_eq!(badge(&conn, "2026-12", today), 0);

        let full = refund(&mut conn, first, "2026-12-01", 54000);
        assert_eq!(shown(&conn), (vec!["late", "paid", "missing"], [vec![ahead], vec![last], vec![]]));
        assert_eq!(badge(&conn, "2026-12", today), 1);
        let history_now = history(&conn, flat, gas, today).unwrap();
        assert_eq!(history_now.iter().map(|p| (p.transaction_id, p.period.as_deref())).collect::<Vec<_>>(), vec![(last, Some("2026-11")), (ahead, Some("2026-10"))]);
        remove_refund(&mut conn, full).unwrap();
        assert_eq!(shown(&conn), before);

        let part = refund(&mut conn, first, "2026-12-01", 20000);
        assert_eq!(shown(&conn), (vec!["unusual", "paid", "missing"], [vec![first, ahead], vec![last], vec![]]));
        assert_eq!(cell(&board(&conn, "2026-12", 3, today, None).unwrap(), id, "2026-10").paid, Some(88000));
        remove_refund(&mut conn, part).unwrap();
        assert_eq!(shown(&conn), before);
    }

    #[test]
    fn a_partial_refund_still_pays_until_it_is_unusual_and_each_new_status_brings_the_badge_back() {
        let mut conn = setup();
        let flat = asset(&conn, "Flat", "real_estate", "rental");
        let gas = category(&conn, "expense", Some("operating"), "Gas");
        let pln = account(&conn, "PLN");
        let id = schedule(&conn, BillScheduleInput { active_from: "2026-11".into(), ..bill(flat, gas) });
        let payment = spend(&conn, "2026-11-10", pln, 1.0, 54000, gas, Some(flat));
        let today = "2026-11-29";
        let shown = |conn: &Connection| {
            let shown = board(conn, "2026-11", 1, today, None).unwrap();
            let found = cell(&shown, id, "2026-11");
            (found.status, found.paid, badge(conn, "2026-11", today))
        };
        let acknowledge_all = |conn: &mut Connection| {
            let shown = board(conn, "2026-11", 1, today, None).unwrap();
            acknowledge_listed(conn, &shown);
        };
        refund(&mut conn, payment, "2026-11-20", 10800);
        assert_eq!(shown(&conn), ("paid", Some(43200), 0));
        refund(&mut conn, payment, "2026-11-21", 1);
        assert_eq!(shown(&conn), ("unusual", Some(43199), 1));
        acknowledge_all(&mut conn);
        assert_eq!(shown(&conn), ("unusual", Some(43199), 0));
        let rest = refund(&mut conn, payment, "2026-11-22", 43199);
        assert_eq!(shown(&conn), ("missing", None, 1));
        acknowledge_all(&mut conn);
        assert_eq!(shown(&conn), ("missing", None, 0));
        remove_refund(&mut conn, rest).unwrap();
        assert_eq!(shown(&conn), ("unusual", Some(43199), 0));
    }

    #[test]
    fn an_assignment_by_hand_stops_with_a_full_refund_and_starts_again_without_it() {
        let mut conn = setup();
        let flat = asset(&conn, "Flat", "real_estate", "rental");
        let gas = category(&conn, "expense", Some("operating"), "Gas");
        let pln = account(&conn, "PLN");
        let id = schedule(&conn, BillScheduleInput { active_from: "2026-10".into(), ..bill(flat, gas) });
        let payment = spend(&conn, "2026-10-10", pln, 1.0, 54000, gas, Some(flat));
        set_payment_period(&conn, id, payment, Some("2026-11")).unwrap();
        let shown = |conn: &Connection| {
            let shown = board(conn, "2026-11", 2, "2026-11-29", None).unwrap();
            (statuses(&shown, id), payments_of(&shown, id, "2026-11"))
        };
        assert_eq!(shown(&conn), (vec!["missing", "paid"], vec![(payment, true)]));
        let full = refund(&mut conn, payment, "2026-11-20", 54000);
        assert_eq!(shown(&conn), (vec!["missing", "missing"], vec![]));
        assert_eq!(set_payment_period(&conn, id, payment, Some("2026-10")).unwrap_err(), "bill_payment_invalid");
        let stored: (i64, String) = conn.query_row("SELECT transaction_id, period FROM bill_payment_overrides", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        assert_eq!(stored, (payment, "2026-11".into()));
        remove_refund(&mut conn, full).unwrap();
        assert_eq!(shown(&conn), (vec!["missing", "paid"], vec![(payment, true)]));
        refund(&mut conn, payment, "2026-11-20", 1000);
        assert_eq!(shown(&conn), (vec!["missing", "paid"], vec![(payment, true)]));
        set_payment_period(&conn, id, payment, Some("2026-10")).unwrap();
        assert_eq!(shown(&conn), (vec!["paid", "missing"], vec![]));
    }

    #[test]
    fn a_payment_of_several_lines_counts_until_all_of_them_are_refunded() {
        let mut conn = setup();
        let flat = asset(&conn, "Flat", "real_estate", "rental");
        let gas = category(&conn, "expense", Some("operating"), "Gas");
        let pln = account(&conn, "PLN");
        let id = schedule(&conn, BillScheduleInput { active_from: "2026-11".into(), ..bill(flat, gas) });
        let payment = spend(&conn, "2026-11-10", pln, 1.0, 10000, gas, Some(flat));
        let first = conn.last_insert_rowid();
        conn.execute("INSERT INTO transaction_lines (transaction_id, amount, category_id, asset_id) VALUES (?1, 44000, ?2, ?3)", params![payment, gas, flat]).unwrap();
        let second = conn.last_insert_rowid();
        let shown = |conn: &Connection| {
            let shown = board(conn, "2026-11", 1, "2026-11-29", None).unwrap();
            (cell(&shown, id, "2026-11").status, cell(&shown, id, "2026-11").paid)
        };
        assert_eq!(shown(&conn), ("paid", Some(54000)));
        refund_line(&mut conn, payment, "2026-11-20", first, 10000).unwrap();
        assert_eq!(shown(&conn), ("paid", Some(44000)));
        let most = refund_line(&mut conn, payment, "2026-11-20", second, 43999).unwrap();
        assert_eq!(shown(&conn), ("unusual", Some(1)));
        let rest = refund_line(&mut conn, payment, "2026-11-20", second, 1).unwrap();
        assert_eq!(shown(&conn), ("missing", None));

        for id in [most, rest, conn.query_row("SELECT MIN(id) FROM refunds", [], |r| r.get(0)).unwrap()] {
            remove_refund(&mut conn, id).unwrap();
        }
        assert_eq!(shown(&conn), ("paid", Some(54000)));
        let part = insert_older_refund(&conn, payment, "2026-11-20", &[(first, 10000), (second, 500)], &[(pln, 10500, 10500)]);
        assert_eq!(shown(&conn), ("paid", Some(43500)));
        remove_refund(&mut conn, part).unwrap();
        let full = insert_older_refund(&conn, payment, "2026-11-20", &[(first, 10000), (second, 44000)], &[(pln, 54000, 54000)]);
        assert_eq!(shown(&conn), ("missing", None));
        remove_refund(&mut conn, full).unwrap();
        assert_eq!(shown(&conn), ("paid", Some(54000)));
    }

    #[test]
    fn averages_trend_and_history_use_net_amounts_and_leave_out_full_refunds() {
        let mut conn = setup();
        let flat = asset(&conn, "Flat", "real_estate", "rental");
        let gas = category(&conn, "expense", Some("operating"), "Gas");
        let pln = account(&conn, "PLN");
        let eur = account(&conn, "EUR");
        let id = schedule(&conn, BillScheduleInput { expected_amount: None, active_from: "2026-08".into(), ..bill(flat, gas) });
        let today = "2026-11-12";
        let august = spend(&conn, "2026-08-05", pln, 1.0, 30000, gas, Some(flat));
        let september = spend(&conn, "2026-09-05", pln, 1.0, 33000, gas, Some(flat));
        let october = spend(&conn, "2026-10-05", eur, 4.0, 9000, gas, Some(flat));
        let shown = |conn: &Connection| {
            let trend = trend(conn, "2026-11", 4).unwrap();
            let history = history(conn, flat, gas, today).unwrap();
            assert_eq!(listed_average(conn, id, "2026-11", today).0, expected_in(conn, id, "2026-11", today));
            (expected_in(conn, id, "2026-11", today), series(&trend, flat, gas).to_vec(), history.iter().map(|p| (p.transaction_id, p.amount)).collect::<Vec<_>>())
        };
        let all = vec![(october, 36000), (september, 33000), (august, 30000)];
        assert_eq!(shown(&conn), (33000, vec![Some(30000), Some(33000), Some(36000), None], all));
        let full = refund(&mut conn, september, "2026-11-01", 33000);
        assert_eq!(shown(&conn), (22000, vec![Some(30000), None, Some(36000), None], vec![(october, 36000), (august, 30000)]));
        refund(&mut conn, october, "2027-01-15", 1500);
        assert_eq!(shown(&conn), (20000, vec![Some(30000), None, Some(30000), None], vec![(october, 30000), (august, 30000)]));
        remove_refund(&mut conn, full).unwrap();
        assert_eq!(shown(&conn), (31000, vec![Some(30000), Some(33000), Some(30000), None], vec![(october, 30000), (september, 33000), (august, 30000)]));
    }

    #[test]
    fn a_refund_follows_its_line_to_the_bill_of_another_property_and_category() {
        let mut conn = setup();
        let flat = asset(&conn, "Flat", "real_estate", "rental");
        let studio = asset(&conn, "Studio", "real_estate", "rental");
        let gas = category(&conn, "expense", Some("operating"), "Gas");
        let heating = category(&conn, "expense", Some("operating"), "Heating");
        let pln = account(&conn, "PLN");
        let on_flat = schedule(&conn, BillScheduleInput { active_from: "2026-11".into(), ..bill(flat, gas) });
        let on_studio = schedule(&conn, BillScheduleInput { active_from: "2026-11".into(), ..bill(studio, gas) });
        let payment = spend(&conn, "2026-11-10", pln, 1.0, 54000, gas, Some(flat));
        refund(&mut conn, payment, "2026-11-20", 4000);
        let shown = |conn: &Connection| {
            let shown = board(conn, "2026-11", 1, "2026-11-29", None).unwrap();
            [on_flat, on_studio].map(|id| cell(&shown, id, "2026-11").paid)
        };
        assert_eq!(shown(&conn), [Some(50000), None]);
        let input = crate::commands::TransactionInput {
            kind: "expense".into(),
            date: "2026-11-10".into(),
            description: String::new(),
            account_id: pln,
            to_account_id: None,
            amount: 54000,
            amount_to: None,
            lines: vec![crate::commands::LineInput {
                id: conn.query_row("SELECT id FROM transaction_lines", [], |r| r.get(0)).unwrap(),
                amount: 54000,
                category_id: Some(gas),
                asset_id: Some(studio),
                increases_asset_value: false,
                ..Default::default()
            }],
        };
        crate::commands::save_transaction(&mut conn, Some(payment), &input).unwrap();
        assert_eq!(shown(&conn), [None, Some(50000)]);
        crate::commands::merge(&mut conn, gas, heating).unwrap();
        assert_eq!(shown(&conn), [None, Some(50000)]);
        assert_eq!(history(&conn, studio, heating, "2026-11-29").unwrap()[0].amount, 50000);
    }
}
