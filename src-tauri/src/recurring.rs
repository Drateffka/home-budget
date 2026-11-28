use crate::commands::{Db, LineInput, Res, TransactionInput, err, with_db, write_transaction};
use crate::dates;
use rusqlite::{Connection, params};
use serde::Serialize;
use tauri::State;

struct Rule {
    id: i64,
    template: TransactionInput,
    frequency: String,
    interval: i64,
    day: i64,
    start_date: String,
    end_date: Option<String>,
    auto_confirm: bool,
    last_generated: Option<String>,
}

fn occurrence(rule: &Rule, k: i64) -> String {
    match rule.frequency.as_str() {
        "weekly" => dates::add_days(&rule.start_date, 7 * rule.interval * k),
        "yearly" => dates::add_months(&rule.start_date, 12 * rule.interval * k, rule.day),
        _ => dates::add_months(&rule.start_date, rule.interval * k, rule.day),
    }
}

fn due_dates(rule: &Rule, today: &str) -> Vec<String> {
    let mut result = Vec::new();
    for k in 0..1000 {
        let date = occurrence(rule, k);
        if date.as_str() < rule.start_date.as_str() {
            continue;
        }
        if date.as_str() > today || rule.end_date.as_deref().is_some_and(|end| date.as_str() > end) {
            break;
        }
        if rule.last_generated.as_deref().is_none_or(|last| date.as_str() > last) {
            result.push(date);
        }
    }
    result
}

fn next_date(rule: &Rule) -> Option<String> {
    let after = rule.last_generated.clone().unwrap_or_default();
    (0..1000)
        .map(|k| occurrence(rule, k))
        .filter(|d| d.as_str() >= rule.start_date.as_str())
        .find(|d| d.as_str() > after.as_str())
        .filter(|d| rule.end_date.as_deref().is_none_or(|end| d.as_str() <= end))
}

fn load_rules(conn: &Connection) -> rusqlite::Result<Vec<Rule>> {
    let mut stmt = conn.prepare(
        "SELECT id, template, frequency, interval, day, start_date, end_date, auto_confirm, last_generated FROM recurring_rules ORDER BY id",
    )?;
    let rows = stmt.query_map([], |r| {
        let template: String = r.get(1)?;
        Ok(Rule {
            id: r.get(0)?,
            template: serde_json::from_str(&template).map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
            frequency: r.get(2)?,
            interval: r.get(3)?,
            day: r.get(4)?,
            start_date: r.get(5)?,
            end_date: r.get(6)?,
            auto_confirm: r.get(7)?,
            last_generated: r.get(8)?,
        })
    })?;
    rows.collect()
}

fn generate(conn: &mut Connection, rule: &Rule, date: &str) -> Res<i64> {
    let mut input = rule.template.clone();
    input.date = date.to_string();
    let id = write_transaction(conn, None, &input)?;
    conn.execute("UPDATE transactions SET recurring_id = ?1 WHERE id = ?2", params![rule.id, id]).map_err(err)?;
    conn.execute(
        "UPDATE recurring_rules SET last_generated = ?2 WHERE id = ?1 AND (last_generated IS NULL OR last_generated < ?2)",
        params![rule.id, date],
    )
    .map_err(err)?;
    Ok(id)
}

#[derive(Serialize)]
pub struct RecurringRow {
    id: i64,
    frequency: String,
    interval: i64,
    auto_confirm: bool,
    end_date: Option<String>,
    next_date: Option<String>,
    kind: String,
    description: String,
    amount: i64,
    currency: String,
    account_name: String,
    category_name: Option<String>,
}

#[derive(Serialize)]
pub struct PendingRow {
    rule_id: i64,
    date: String,
    kind: String,
    description: String,
    amount: i64,
    currency: String,
    account_name: String,
    category_name: Option<String>,
}

fn describe(conn: &Connection, template: &TransactionInput) -> rusqlite::Result<(String, String, Option<String>)> {
    let (name, currency): (String, String) =
        conn.query_row("SELECT name, currency FROM accounts WHERE id = ?1", params![template.account_id], |r| Ok((r.get(0)?, r.get(1)?)))?;
    let category = match template.lines.first().and_then(|l| l.category_id) {
        Some(id) => Some(conn.query_row("SELECT name FROM categories WHERE id = ?1", params![id], |r| r.get(0))?),
        None => None,
    };
    Ok((name, currency, category))
}

#[tauri::command]
pub fn list_recurring(state: State<Db>) -> Res<Vec<RecurringRow>> {
    with_db(&state, |conn| {
        load_rules(conn)?
            .iter()
            .map(|rule| {
                let (account_name, currency, category_name) = describe(conn, &rule.template)?;
                Ok(RecurringRow {
                    id: rule.id,
                    frequency: rule.frequency.clone(),
                    interval: rule.interval,
                    auto_confirm: rule.auto_confirm,
                    end_date: rule.end_date.clone(),
                    next_date: next_date(rule),
                    kind: rule.template.kind.clone(),
                    description: rule.template.description.clone(),
                    amount: rule.template.amount,
                    currency,
                    account_name,
                    category_name,
                })
            })
            .collect()
    })
}

#[tauri::command]
pub fn pending_recurring(state: State<Db>, today: String) -> Res<Vec<PendingRow>> {
    with_db(&state, |conn| {
        let mut result = Vec::new();
        for rule in load_rules(conn)?.iter().filter(|r| !r.auto_confirm) {
            let (account_name, currency, category_name) = describe(conn, &rule.template)?;
            for date in due_dates(rule, &today) {
                result.push(PendingRow {
                    rule_id: rule.id,
                    date,
                    kind: rule.template.kind.clone(),
                    description: rule.template.description.clone(),
                    amount: rule.template.amount,
                    currency: currency.clone(),
                    account_name: account_name.clone(),
                    category_name: category_name.clone(),
                });
            }
        }
        result.sort_by(|a, b| a.date.cmp(&b.date));
        Ok(result)
    })
}

#[tauri::command]
pub fn run_auto_recurring(state: State<Db>, today: String) -> Res<i64> {
    let mut conn = state.conn.lock().map_err(err)?;
    let rules = load_rules(&conn).map_err(err)?;
    let mut created = 0;
    for rule in rules.iter().filter(|r| r.auto_confirm) {
        for date in due_dates(rule, &today) {
            generate(&mut conn, rule, &date)?;
            created += 1;
        }
    }
    Ok(created)
}

#[tauri::command]
pub fn confirm_recurring(state: State<Db>, rule_id: i64, date: String) -> Res<i64> {
    let mut conn = state.conn.lock().map_err(err)?;
    let rule = load_rules(&conn).map_err(err)?.into_iter().find(|r| r.id == rule_id).ok_or("not_found")?;
    generate(&mut conn, &rule, &date)
}

#[tauri::command]
pub fn skip_recurring(state: State<Db>, rule_id: i64, date: String) -> Res<()> {
    with_db(&state, |conn| {
        conn.execute(
            "UPDATE recurring_rules SET last_generated = ?2 WHERE id = ?1 AND (last_generated IS NULL OR last_generated < ?2)",
            params![rule_id, date],
        )?;
        Ok(())
    })
}

#[tauri::command]
pub fn create_recurring(state: State<Db>, transaction_id: i64, frequency: String, interval: i64, auto_confirm: bool) -> Res<i64> {
    if !["weekly", "monthly", "yearly"].contains(&frequency.as_str()) || interval < 1 {
        return Err("invalid_frequency".into());
    }
    with_db(&state, |conn| {
        let mut template: TransactionInput = conn.query_row(
            "SELECT kind, date, description, account_id, to_account_id, amount, amount_to FROM transactions WHERE id = ?1",
            params![transaction_id],
            |r| {
                Ok(TransactionInput {
                    kind: r.get(0)?,
                    date: r.get(1)?,
                    description: r.get(2)?,
                    account_id: r.get(3)?,
                    to_account_id: r.get(4)?,
                    amount: r.get(5)?,
                    amount_to: r.get(6)?,
                    lines: Vec::new(),
                })
            },
        )?;
        let mut stmt = conn.prepare("SELECT amount, category_id, asset_id FROM transaction_lines WHERE transaction_id = ?1 ORDER BY id")?;
        template.lines = stmt
            .query_map(params![transaction_id], |r| Ok(LineInput { amount: r.get(0)?, category_id: r.get(1)?, asset_id: r.get(2)? }))?
            .collect::<rusqlite::Result<_>>()?;
        let (_, _, day) = dates::parse(&template.date);
        let json = serde_json::to_string(&template).map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
        conn.execute(
            "INSERT INTO recurring_rules (template, frequency, interval, day, start_date, auto_confirm, last_generated)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?5)",
            params![json, frequency, interval, day, template.date, auto_confirm],
        )?;
        let id = conn.last_insert_rowid();
        conn.execute("UPDATE transactions SET recurring_id = ?1 WHERE id = ?2", params![id, transaction_id])?;
        Ok(id)
    })
}

#[tauri::command]
pub fn update_recurring(state: State<Db>, id: i64, auto_confirm: bool, end_date: Option<String>) -> Res<()> {
    with_db(&state, |conn| {
        conn.execute(
            "UPDATE recurring_rules SET auto_confirm = ?2, end_date = ?3 WHERE id = ?1",
            params![id, auto_confirm, end_date.filter(|d| !d.is_empty())],
        )?;
        Ok(())
    })
}

#[tauri::command]
pub fn delete_recurring(state: State<Db>, id: i64) -> Res<()> {
    with_db(&state, |conn| {
        conn.execute("UPDATE transactions SET recurring_id = NULL WHERE recurring_id = ?1", params![id])?;
        conn.execute("DELETE FROM recurring_rules WHERE id = ?1", params![id])?;
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(frequency: &str, interval: i64, start: &str, last: Option<&str>) -> Rule {
        Rule {
            id: 1,
            template: TransactionInput {
                kind: "expense".into(),
                date: start.into(),
                description: String::new(),
                account_id: 1,
                to_account_id: None,
                amount: 100,
                amount_to: None,
                lines: Vec::new(),
            },
            frequency: frequency.into(),
            interval,
            day: dates::parse(start).2,
            start_date: start.into(),
            end_date: None,
            auto_confirm: false,
            last_generated: last.map(String::from),
        }
    }

    #[test]
    fn monthly_due_dates_clamp_to_month_end() {
        let r = rule("monthly", 1, "2026-01-31", Some("2026-01-31"));
        assert_eq!(due_dates(&r, "2026-04-15"), vec!["2026-02-28", "2026-03-31"]);
        assert_eq!(next_date(&r).as_deref(), Some("2026-02-28"));
    }

    #[test]
    fn weekly_and_yearly() {
        let w = rule("weekly", 2, "2026-11-02", Some("2026-11-02"));
        assert_eq!(due_dates(&w, "2026-11-30"), vec!["2026-11-16", "2026-11-30"]);
        let y = rule("yearly", 1, "2024-02-29", Some("2024-02-29"));
        assert_eq!(due_dates(&y, "2026-03-01"), vec!["2025-02-28", "2026-02-28"]);
    }
}
