use crate::commands::{Db, LineInput, Res, TransactionInput, ensure_category_scopes, ensure_value_increases_allowed, err, validate_transaction, with_conn, with_db, write_transaction_in};
use crate::dates;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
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
    handled: HashSet<String>,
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
        if is_open(rule, &date) {
            result.push(date);
        }
    }
    result
}

fn is_open(rule: &Rule, date: &str) -> bool {
    rule.last_generated.as_deref().is_none_or(|last| date > last) && !rule.handled.contains(date)
}

fn next_date(rule: &Rule) -> Option<String> {
    (0..1000)
        .map(|k| occurrence(rule, k))
        .filter(|d| d.as_str() >= rule.start_date.as_str())
        .find(|d| is_open(rule, d))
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
            handled: HashSet::new(),
        })
    })?;
    let mut rules: Vec<Rule> = rows.collect::<rusqlite::Result<_>>()?;
    let mut stmt = conn.prepare("SELECT date FROM recurring_occurrences WHERE rule_id = ?1")?;
    for rule in rules.iter_mut() {
        rule.handled = stmt.query_map(params![rule.id], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    }
    Ok(rules)
}

fn watermark(rule: &Rule) -> Option<String> {
    let mut mark = rule.last_generated.clone();
    for k in 0..1000 {
        let date = occurrence(rule, k);
        if date.as_str() < rule.start_date.as_str() || mark.as_deref().is_some_and(|m| date.as_str() <= m) {
            continue;
        }
        if !rule.handled.contains(&date) {
            break;
        }
        mark = Some(date);
    }
    mark
}

fn record(conn: &Connection, rule: &mut Rule, date: &str, status: &str, transaction_id: Option<i64>) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO recurring_occurrences (rule_id, date, status, transaction_id) VALUES (?1, ?2, ?3, ?4)",
        params![rule.id, date, status, transaction_id],
    )?;
    rule.handled.insert(date.to_string());
    rule.last_generated = watermark(rule);
    conn.execute("UPDATE recurring_rules SET last_generated = ?2 WHERE id = ?1", params![rule.id, rule.last_generated])?;
    Ok(())
}

fn generate(conn: &mut Connection, rule: &mut Rule, date: &str) -> Res<i64> {
    let mut input = rule.template.clone();
    input.date = date.to_string();
    let tx = conn.transaction().map_err(err)?;
    let id = create_occurrence(&tx, rule, date, &input)?;
    tx.commit().map_err(err)?;
    Ok(id)
}

fn create_occurrence(tx: &Connection, rule: &mut Rule, date: &str, input: &TransactionInput) -> Res<i64> {
    let id = write_transaction_in(tx, None, input)?;
    tx.execute("UPDATE transactions SET recurring_id = ?1 WHERE id = ?2", params![rule.id, id]).map_err(err)?;
    record(tx, rule, date, "created", Some(id)).map_err(err)?;
    Ok(id)
}

pub(crate) fn confirm_in(tx: &Connection, rule_id: i64, date: &str, input: &TransactionInput) -> Res<i64> {
    if handled(tx, rule_id, date)?.is_some() {
        return Err("already_handled".into());
    }
    create_occurrence(tx, &mut find_rule(tx, rule_id)?, date, input)
}

pub(crate) struct DueOccurrence {
    pub rule_id: i64,
    pub date: String,
    pub template: TransactionInput,
}

pub(crate) fn due_occurrences(conn: &Connection, from: &str, until: &str, today: &str) -> Res<Vec<DueOccurrence>> {
    let mut found = Vec::new();
    for rule in load_rules(conn).map_err(err)? {
        for date in due_dates(&rule, today).into_iter().filter(|date| date.as_str() >= from && date.as_str() <= until) {
            found.push(DueOccurrence { rule_id: rule.id, date, template: rule.template.clone() });
        }
    }
    Ok(found)
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct BillLink {
    schedule_id: i64,
    asset_name: String,
    category_name: String,
}

fn bill_targets(template: &TransactionInput) -> Vec<(i64, i64)> {
    if template.kind != "expense" {
        return Vec::new();
    }
    let mut targets: Vec<(i64, i64)> = template.lines.iter().filter_map(|l| Some((l.asset_id?, l.category_id?))).collect();
    targets.sort();
    targets.dedup();
    targets
}

fn bill_links(conn: &Connection, template: &TransactionInput) -> rusqlite::Result<Vec<BillLink>> {
    let mut stmt = conn.prepare(
        "SELECT b.id, a.name, c.name FROM bill_schedules b JOIN assets a ON a.id = b.asset_id JOIN categories c ON c.id = b.category_id
         WHERE b.asset_id = ?1 AND b.category_id = ?2 AND b.active_to IS NULL ORDER BY b.id",
    )?;
    let mut links: Vec<BillLink> = Vec::new();
    for (asset_id, category_id) in bill_targets(template) {
        for link in stmt.query_map(params![asset_id, category_id], |r| {
            Ok(BillLink { schedule_id: r.get(0)?, asset_name: r.get(1)?, category_name: r.get(2)? })
        })? {
            let link = link?;
            if !links.iter().any(|l| l.schedule_id == link.schedule_id) {
                links.push(link);
            }
        }
    }
    Ok(links)
}

pub struct BillRule {
    pub rule_id: i64,
    pub description: String,
    pub targets: Vec<(i64, i64)>,
    pub due: Vec<String>,
}

pub fn bill_rules(conn: &Connection, today: &str) -> Res<Vec<BillRule>> {
    Ok(load_rules(conn)
        .map_err(err)?
        .iter()
        .filter(|rule| next_date(rule).is_some())
        .filter_map(|rule| {
            let targets = bill_targets(&rule.template);
            (!targets.is_empty()).then(|| BillRule {
                rule_id: rule.id,
                description: rule.template.description.clone(),
                targets,
                due: if rule.auto_confirm { Vec::new() } else { due_dates(rule, today) },
            })
        })
        .collect())
}

#[derive(Serialize)]
pub struct RecurringRow {
    id: i64,
    frequency: String,
    interval: i64,
    auto_confirm: bool,
    start_date: String,
    end_date: Option<String>,
    next_date: Option<String>,
    template: TransactionInput,
    kind: String,
    description: String,
    amount: i64,
    currency: String,
    account_name: Option<String>,
    category_name: Option<String>,
    bills: Vec<BillLink>,
}

#[derive(Serialize)]
pub struct PendingRow {
    rule_id: i64,
    date: String,
    kind: String,
    description: String,
    amount: i64,
    currency: String,
    account_name: Option<String>,
    category_name: Option<String>,
    bills: Vec<BillLink>,
}

fn describe(conn: &Connection, template: &TransactionInput) -> rusqlite::Result<(Option<String>, String, Option<String>)> {
    let account: Option<(String, String)> = conn
        .query_row("SELECT name, currency FROM accounts WHERE id = ?1", params![template.account_id], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?;
    let category = match template.lines.first().and_then(|l| l.category_id) {
        Some(id) => conn.query_row("SELECT name FROM categories WHERE id = ?1", params![id], |r| r.get(0)).optional()?,
        None => None,
    };
    match account {
        Some((name, currency)) => Ok((Some(name), currency, category)),
        None => Ok((None, crate::db::base_currency(conn)?, category)),
    }
}

#[tauri::command]
pub fn list_recurring(state: State<Db>) -> Res<Vec<RecurringRow>> {
    with_db(&state, |conn| recurring_rows(conn))
}

fn recurring_rows(conn: &Connection) -> rusqlite::Result<Vec<RecurringRow>> {
    load_rules(conn)?
        .iter()
        .map(|rule| {
            let (account_name, currency, category_name) = describe(conn, &rule.template)?;
            let next_date = next_date(rule);
            let bills = if next_date.is_some() { bill_links(conn, &rule.template)? } else { Vec::new() };
            Ok(RecurringRow {
                id: rule.id,
                frequency: rule.frequency.clone(),
                interval: rule.interval,
                auto_confirm: rule.auto_confirm,
                start_date: rule.start_date.clone(),
                end_date: rule.end_date.clone(),
                next_date,
                template: rule.template.clone(),
                kind: rule.template.kind.clone(),
                description: rule.template.description.clone(),
                amount: rule.template.amount,
                currency,
                account_name,
                category_name,
                bills,
            })
        })
        .collect()
}

#[tauri::command]
pub fn pending_recurring(state: State<Db>, today: String) -> Res<Vec<PendingRow>> {
    with_db(&state, |conn| pending(conn, &today))
}

pub(crate) fn pending(conn: &Connection, today: &str) -> rusqlite::Result<Vec<PendingRow>> {
    let mut result = Vec::new();
    for rule in load_rules(conn)?.iter().filter(|r| !r.auto_confirm) {
        let (account_name, currency, category_name) = describe(conn, &rule.template)?;
        let bills = bill_links(conn, &rule.template)?;
        for date in due_dates(rule, today) {
            result.push(PendingRow {
                rule_id: rule.id,
                date,
                kind: rule.template.kind.clone(),
                description: rule.template.description.clone(),
                amount: rule.template.amount,
                currency: currency.clone(),
                account_name: account_name.clone(),
                category_name: category_name.clone(),
                bills: bills.clone(),
            });
        }
    }
    result.sort_by(|a, b| a.date.cmp(&b.date));
    Ok(result)
}

#[tauri::command]
pub fn run_auto_recurring(state: State<Db>, today: String) -> Res<i64> {
    with_conn(&state, |conn| run_auto(conn, &today))
}

pub(crate) fn run_auto(conn: &mut Connection, today: &str) -> Res<i64> {
    let rules = load_rules(conn).map_err(err)?;
    let mut created = 0;
    for mut rule in rules.into_iter().filter(|r| r.auto_confirm) {
        created += generate_due(conn, &mut rule, today)?;
    }
    Ok(created)
}

fn generate_due(conn: &mut Connection, rule: &mut Rule, today: &str) -> Res<i64> {
    let mut created = 0;
    for date in due_dates(rule, today) {
        generate(conn, rule, &date)?;
        created += 1;
    }
    Ok(created)
}

#[derive(Serialize, Debug, Default, PartialEq)]
pub struct CatchUp {
    created: i64,
    pending: i64,
}

fn catch_up(conn: &mut Connection, rule_id: i64, today: Option<&str>) -> Res<CatchUp> {
    let Some(today) = today else { return Ok(CatchUp::default()) };
    let mut rule = find_rule(conn, rule_id)?;
    if rule.auto_confirm {
        Ok(CatchUp { created: generate_due(conn, &mut rule, today)?, pending: 0 })
    } else {
        Ok(CatchUp { created: 0, pending: due_dates(&rule, today).len() as i64 })
    }
}

#[tauri::command]
pub fn catch_up_recurring(state: State<Db>, id: i64, today: String) -> Res<CatchUp> {
    with_conn(&state, |conn| catch_up(conn, id, Some(&today)))
}

#[tauri::command]
pub fn confirm_recurring(state: State<Db>, rule_id: i64, date: String) -> Res<i64> {
    with_conn(&state, |conn| confirm(conn, rule_id, &date))
}

pub(crate) fn confirm(conn: &mut Connection, rule_id: i64, date: &str) -> Res<i64> {
    if let Some(existing) = handled(conn, rule_id, date)? {
        return existing.ok_or_else(|| "already_handled".into());
    }
    let mut rule = find_rule(conn, rule_id)?;
    generate(conn, &mut rule, date)
}

fn handled(conn: &Connection, rule_id: i64, date: &str) -> Res<Option<Option<i64>>> {
    conn.query_row(
        "SELECT transaction_id FROM recurring_occurrences WHERE rule_id = ?1 AND date = ?2",
        params![rule_id, date],
        |r| r.get(0),
    )
    .optional()
    .map_err(err)
}

#[tauri::command]
pub fn skip_recurring(state: State<Db>, rule_id: i64, date: String) -> Res<()> {
    with_conn(&state, |conn| skip(conn, rule_id, &date))
}

pub(crate) fn skip(conn: &Connection, rule_id: i64, date: &str) -> Res<()> {
    if handled(conn, rule_id, date)?.is_some() {
        return Err("already_handled".into());
    }
    let mut rule = find_rule(conn, rule_id)?;
    record(conn, &mut rule, date, "skipped", None).map_err(err)
}

fn find_rule(conn: &Connection, rule_id: i64) -> Res<Rule> {
    Ok(load_rules(conn).map_err(err)?.into_iter().find(|r| r.id == rule_id).ok_or("not_found")?)
}

fn template_of(conn: &Connection, transaction_id: i64) -> rusqlite::Result<TransactionInput> {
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
    let mut stmt = conn.prepare("SELECT amount, category_id, asset_id, increases_asset_value, trip_id FROM transaction_lines WHERE transaction_id = ?1 ORDER BY id")?;
    template.lines = stmt
        .query_map(params![transaction_id], |r| Ok(LineInput { id: None, amount: r.get(0)?, category_id: r.get(1)?, asset_id: r.get(2)?, increases_asset_value: r.get(3)?, trip_id: r.get(4)?, ..Default::default() }))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(template)
}

#[tauri::command]
pub fn create_recurring(
    state: State<Db>,
    transaction_id: i64,
    frequency: String,
    interval: i64,
    auto_confirm: bool,
    end_date: Option<String>,
) -> Res<i64> {
    with_conn(&state, |conn| create(conn, transaction_id, &frequency, interval, auto_confirm, end_date))
}

fn check_schedule(frequency: &str, interval: i64, start_date: &str, end_date: Option<&str>) -> Res<()> {
    if !["weekly", "monthly", "yearly"].contains(&frequency) || interval < 1 {
        return Err("invalid_frequency".into());
    }
    if start_date.len() != 10 {
        return Err("date_required".into());
    }
    if end_date.is_some_and(|end| end < start_date) {
        return Err("end_before_start".into());
    }
    Ok(())
}

fn ensure_no_trip(template: &TransactionInput) -> Res<()> {
    if template.lines.iter().any(|line| line.trip_id.is_some()) { Err("trip_recurring".into()) } else { Ok(()) }
}

fn ensure_positive(template: &TransactionInput) -> Res<()> {
    if template.amount <= 0 || template.lines.iter().any(|line| line.amount <= 0) { Err("amount_positive".into()) } else { Ok(()) }
}

pub(crate) fn create(conn: &Connection, transaction_id: i64, frequency: &str, interval: i64, auto_confirm: bool, end_date: Option<String>) -> Res<i64> {
    let template = template_of(conn, transaction_id).map_err(err)?;
    ensure_positive(&template)?;
    let end_date = end_date.filter(|d| !d.is_empty());
    check_schedule(frequency, interval, &template.date, end_date.as_deref())?;
    ensure_no_trip(&template)?;
    ensure_category_scopes(conn, &template)?;
    insert_rule(conn, transaction_id, &template, frequency, interval, auto_confirm, end_date).map_err(err)
}

fn to_json(template: &TransactionInput) -> rusqlite::Result<String> {
    serde_json::to_string(template).map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))
}

fn insert_rule(
    conn: &Connection,
    transaction_id: i64,
    template: &TransactionInput,
    frequency: &str,
    interval: i64,
    auto_confirm: bool,
    end_date: Option<String>,
) -> rusqlite::Result<i64> {
    let (_, _, day) = dates::parse(&template.date);
    conn.execute(
        "INSERT INTO recurring_rules (template, frequency, interval, day, start_date, end_date, auto_confirm, last_generated)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?5)",
        params![to_json(template)?, frequency, interval, day, template.date, end_date, auto_confirm],
    )?;
    let id = conn.last_insert_rowid();
    conn.execute("UPDATE transactions SET recurring_id = ?1 WHERE id = ?2", params![id, transaction_id])?;
    Ok(id)
}

#[tauri::command]
pub fn update_recurring(state: State<Db>, id: i64, auto_confirm: bool, end_date: Option<String>, today: Option<String>) -> Res<CatchUp> {
    with_conn(&state, |conn| update(conn, id, auto_confirm, end_date, today.as_deref()))
}

fn update(conn: &mut Connection, id: i64, auto_confirm: bool, end_date: Option<String>, today: Option<&str>) -> Res<CatchUp> {
    conn.execute(
        "UPDATE recurring_rules SET auto_confirm = ?2, end_date = ?3 WHERE id = ?1",
        params![id, auto_confirm, end_date.filter(|d| !d.is_empty())],
    )
    .map_err(err)?;
    catch_up(conn, id, today)
}

#[derive(Deserialize)]
pub struct RuleInput {
    template: TransactionInput,
    frequency: String,
    interval: i64,
    end_date: Option<String>,
    auto_confirm: bool,
}

#[tauri::command]
pub fn update_recurring_rule(state: State<Db>, id: i64, input: RuleInput, today: Option<String>) -> Res<CatchUp> {
    with_conn(&state, |conn| update_rule(conn, id, input, today.as_deref()))
}

pub(crate) fn update_rule(conn: &mut Connection, id: i64, input: RuleInput, today: Option<&str>) -> Res<CatchUp> {
    let old = find_rule(conn, id)?;
    let mut template = input.template;
    if template.kind != old.template.kind {
        return Err("kind_locked".into());
    }
    if template.kind == "transfer" {
        template.lines.clear();
    }
    let end_date = input.end_date.filter(|d| !d.is_empty());
    check_schedule(&input.frequency, input.interval, &template.date, end_date.as_deref())?;
    ensure_positive(&template)?;
    validate_transaction(conn, &template)?;
    ensure_no_trip(&template)?;
    ensure_category_scopes(conn, &template)?;
    ensure_kept_assets(conn, &old.template, &template)?;
    ensure_value_increases_allowed(conn, &template)?;
    let (_, _, day) = dates::parse(&template.date);
    conn.execute(
        "UPDATE recurring_rules SET template = ?2, frequency = ?3, interval = ?4, day = ?5, start_date = ?6, end_date = ?7, auto_confirm = ?8
         WHERE id = ?1",
        params![id, to_json(&template).map_err(err)?, input.frequency, input.interval, day, template.date, end_date, input.auto_confirm],
    )
    .map_err(err)?;
    catch_up(conn, id, today)
}

fn ensure_kept_assets(conn: &Connection, old: &TransactionInput, new: &TransactionInput) -> Res<()> {
    for asset_id in new.lines.iter().filter_map(|l| l.asset_id) {
        let archived: bool = conn
            .query_row("SELECT archived_at IS NOT NULL FROM assets WHERE id = ?1", params![asset_id], |r| r.get(0))
            .map_err(|_| "unknown_asset".to_string())?;
        if archived && !old.lines.iter().any(|l| l.asset_id == Some(asset_id)) {
            return Err("asset_archived".into());
        }
    }
    Ok(())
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
            handled: HashSet::new(),
        }
    }

    fn setup(auto_confirm: bool) -> Connection {
        let conn = crate::db::open(std::path::Path::new(":memory:")).unwrap();
        crate::db::seed_categories(&conn, "pl").unwrap();
        let category: i64 = conn.query_row("SELECT id FROM categories WHERE name = 'Rachunki'", [], |r| r.get(0)).unwrap();
        let mut template = rule("monthly", 1, "2026-08-01", None).template;
        template.lines = vec![LineInput { id: None, amount: 100, category_id: Some(category), asset_id: None, increases_asset_value: false, ..Default::default() }];
        conn.execute_batch(
            "INSERT INTO accounts (id, name, type, currency, opening_balance, opening_date) VALUES (1, 'PKO', 'current', 'PLN', 0, '2026-01-01');",
        )
        .unwrap();
        conn.execute(
            "INSERT INTO recurring_rules (id, template, frequency, interval, day, start_date, auto_confirm, last_generated)
             VALUES (1, ?1, 'monthly', 1, 1, '2026-08-01', ?2, '2026-08-01')",
            params![serde_json::to_string(&template).unwrap(), auto_confirm],
        )
        .unwrap();
        conn
    }

    fn load(conn: &Connection) -> Rule {
        find_rule(conn, 1).unwrap()
    }

    const TODAY: &str = "2026-11-15";

    #[test]
    fn skipping_newest_keeps_older_pending() {
        let conn = setup(false);
        assert_eq!(due_dates(&load(&conn), TODAY), vec!["2026-09-01", "2026-10-01", "2026-11-01"]);
        record(&conn, &mut load(&conn), "2026-11-01", "skipped", None).unwrap();
        let r = load(&conn);
        assert_eq!(due_dates(&r, TODAY), vec!["2026-09-01", "2026-10-01"]);
        assert_eq!(r.last_generated.as_deref(), Some("2026-08-01"));
    }

    #[test]
    fn confirming_middle_keeps_others() {
        let mut conn = setup(false);
        let mut r = load(&conn);
        let id = generate(&mut conn, &mut r, "2026-10-01").unwrap();
        assert_eq!(due_dates(&load(&conn), TODAY), vec!["2026-09-01", "2026-11-01"]);
        let (date, recurring_id): (String, i64) =
            conn.query_row("SELECT date, recurring_id FROM transactions WHERE id = ?1", params![id], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        assert_eq!((date.as_str(), recurring_id), ("2026-10-01", 1));
    }

    #[test]
    fn confirming_same_date_twice_creates_one_transaction() {
        let mut conn = setup(false);
        let first = confirm(&mut conn, 1, "2026-10-01").unwrap();
        assert_eq!(confirm(&mut conn, 1, "2026-10-01").unwrap(), first);
        let count: i64 = conn.query_row("SELECT COUNT(*) FROM transactions WHERE recurring_id = 1", [], |r| r.get(0)).unwrap();
        assert_eq!(count, 1);
        record(&conn, &mut load(&conn), "2026-11-01", "skipped", None).unwrap();
        assert_eq!(confirm(&mut conn, 1, "2026-11-01").unwrap_err(), "already_handled");
    }

    #[test]
    fn watermark_advances_over_contiguous_handled_dates() {
        let mut conn = setup(false);
        record(&conn, &mut load(&conn), "2026-10-01", "skipped", None).unwrap();
        assert_eq!(load(&conn).last_generated.as_deref(), Some("2026-08-01"));
        let mut r = load(&conn);
        generate(&mut conn, &mut r, "2026-09-01").unwrap();
        let r = load(&conn);
        assert_eq!(r.last_generated.as_deref(), Some("2026-10-01"));
        assert_eq!(due_dates(&r, TODAY), vec!["2026-11-01"]);
        assert_eq!(next_date(&r).as_deref(), Some("2026-11-01"));
    }

    #[test]
    fn auto_rule_generates_each_missed_date_once() {
        let mut conn = setup(true);
        assert_eq!(run_auto(&mut conn, TODAY).unwrap(), 3);
        assert_eq!(run_auto(&mut conn, TODAY).unwrap(), 0);
        assert_eq!(load(&conn).last_generated.as_deref(), Some("2026-11-01"));
        let count: i64 = conn.query_row("SELECT COUNT(*) FROM transactions WHERE recurring_id = 1", [], |r| r.get(0)).unwrap();
        assert_eq!(count, 3);
    }

    #[test]
    fn deleting_rule_removes_its_occurrences() {
        let conn = setup(false);
        record(&conn, &mut load(&conn), "2026-10-01", "skipped", None).unwrap();
        conn.execute("DELETE FROM recurring_rules WHERE id = 1", []).unwrap();
        let count: i64 = conn.query_row("SELECT COUNT(*) FROM recurring_occurrences", [], |r| r.get(0)).unwrap();
        assert_eq!(count, 0);
    }

    #[test]
    fn rules_survive_missing_category_and_account() {
        let conn = setup(false);
        conn.execute_batch("PRAGMA foreign_keys = OFF; DELETE FROM categories WHERE name = 'Rachunki'; DELETE FROM accounts;").unwrap();
        let rule = load(&conn);
        assert_eq!(describe(&conn, &rule.template).unwrap(), (None, "PLN".to_string(), None));
        assert_eq!(due_dates(&rule, TODAY).len(), 3);
    }

    #[test]
    fn recurring_copies_keep_the_value_increase_flag() {
        let mut conn = setup(false);
        conn.execute_batch(
            "INSERT INTO categories (id, kind, expense_class, name) VALUES (90, 'expense', 'capital', 'Renovation');
             INSERT INTO assets (id, kind, role, name, currency) VALUES (7, 'real_estate', 'rental', 'Flat', 'PLN');
             INSERT INTO transactions (id, kind, date, description, account_id, amount, rate_to_base) VALUES (50, 'expense', '2026-08-01', 'Kitchen', 1, 700, 1.0);
             INSERT INTO transaction_lines (transaction_id, amount, category_id, asset_id, increases_asset_value) VALUES (50, 500, 90, 7, 1), (50, 200, 90, 7, 0);",
        )
        .unwrap();
        let template = template_of(&conn, 50).unwrap();
        assert_eq!(template.lines.iter().map(|l| l.increases_asset_value).collect::<Vec<_>>(), vec![true, false]);
        let mut r = load(&conn);
        r.template = template;
        let id = generate(&mut conn, &mut r, "2026-09-01").unwrap();
        let flags: Vec<bool> = conn
            .prepare("SELECT increases_asset_value FROM transaction_lines WHERE transaction_id = ?1 ORDER BY id")
            .unwrap()
            .query_map(params![id], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        assert_eq!(flags, vec![true, false]);

        let legacy: TransactionInput = serde_json::from_str(
            r#"{"kind":"expense","date":"2026-08-01","description":"","account_id":1,"to_account_id":null,"amount":100,"amount_to":null,"lines":[{"amount":100,"category_id":90,"asset_id":7}]}"#,
        )
        .unwrap();
        assert!(!legacy.lines[0].increases_asset_value);
    }

    #[test]
    fn bill_links_match_the_property_and_category_of_open_schedules() {
        let conn = setup(false);
        conn.execute_batch(
            "INSERT INTO assets (id, kind, role, name, currency) VALUES (7, 'real_estate', 'rental', 'Flat', 'PLN'), (8, 'real_estate', 'rental', 'Loft', 'PLN');
             INSERT INTO categories (id, kind, expense_class, name) VALUES (91, 'expense', 'operating', 'Gas'), (92, 'expense', 'operating', 'Power');
             INSERT INTO bill_schedules (id, asset_id, category_id, frequency, due_day, active_from) VALUES (1, 7, 91, 'monthly', 10, '2026-01-01'), (2, 8, 91, 'monthly', 10, '2026-01-01');
             INSERT INTO bill_schedules (id, asset_id, category_id, frequency, due_day, active_from, active_to) VALUES (3, 7, 92, 'monthly', 10, '2026-01-01', '2026-05-01');",
        )
        .unwrap();
        let mut template = load(&conn).template;
        let line = |amount, category_id, asset_id| LineInput { id: None, amount, category_id: Some(category_id), asset_id: Some(asset_id), increases_asset_value: false, ..Default::default() };
        template.lines = vec![line(60, 91, 7), line(40, 92, 7)];
        let links = bill_links(&conn, &template).unwrap();
        assert_eq!(links, vec![BillLink { schedule_id: 1, asset_name: "Flat".into(), category_name: "Gas".into() }]);
        template.lines = vec![line(100, 92, 8)];
        assert!(bill_links(&conn, &template).unwrap().is_empty());
        template.lines = vec![line(100, 91, 8)];
        template.kind = "income".into();
        assert!(bill_links(&conn, &template).unwrap().is_empty());
    }

    #[test]
    fn an_ended_rule_lists_no_bills() {
        let conn = setup(false);
        conn.execute_batch(
            "INSERT INTO assets (id, kind, role, name, currency) VALUES (7, 'real_estate', 'rental', 'Flat', 'PLN');
             INSERT INTO categories (id, kind, expense_class, name) VALUES (91, 'expense', 'operating', 'Gas');
             INSERT INTO bill_schedules (id, asset_id, category_id, frequency, due_day, active_from) VALUES (1, 7, 91, 'monthly', 10, '2026-01-01');",
        )
        .unwrap();
        let mut template = load(&conn).template;
        template.lines = vec![LineInput { id: None, amount: 100, category_id: Some(91), asset_id: Some(7), increases_asset_value: false, ..Default::default() }];
        conn.execute("UPDATE recurring_rules SET template = ?1, auto_confirm = 1", params![serde_json::to_string(&template).unwrap()]).unwrap();
        assert_eq!(recurring_rows(&conn).unwrap()[0].bills.len(), 1);
        conn.execute("UPDATE recurring_rules SET end_date = '2026-08-15'", []).unwrap();
        let row = &recurring_rows(&conn).unwrap()[0];
        assert_eq!((row.next_date.as_deref(), row.bills.len()), (None, 0));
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

    fn insert_template(conn: &Connection, date: &str) {
        conn.execute(
            "INSERT INTO transactions (id, kind, date, description, account_id, amount, rate_to_base) VALUES (60, 'expense', ?1, 'Gym', 1, 100, 1.0)",
            params![date],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO transaction_lines (transaction_id, amount, category_id) SELECT 60, 100, id FROM categories WHERE name = 'Rachunki'",
            [],
        )
        .unwrap();
    }

    fn past_rule(frequency: &str, interval: i64, start: &str, auto_confirm: bool, today: &str) -> (Connection, i64) {
        let mut conn = setup(false);
        insert_template(&conn, start);
        let id = create(&conn, 60, frequency, interval, auto_confirm, None).unwrap();
        let expected_pending = if auto_confirm { 0 } else { due_dates(&rule_of(&conn, id), today).len() as i64 };
        let result = catch_up(&mut conn, id, Some(today)).unwrap();
        assert_eq!(result.pending, expected_pending);
        (conn, id)
    }

    fn dates_of(conn: &Connection, rule_id: i64) -> Vec<String> {
        conn.prepare("SELECT date FROM transactions WHERE recurring_id = ?1 ORDER BY date")
            .unwrap()
            .query_map(params![rule_id], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap()
    }

    fn rule_of(conn: &Connection, rule_id: i64) -> Rule {
        find_rule(conn, rule_id).unwrap()
    }

    #[test]
    fn automatic_weekly_rule_in_the_past_fills_up_to_today() {
        let (mut conn, id) = past_rule("weekly", 1, "2026-10-10", true, "2026-11-01");
        assert_eq!(dates_of(&conn, id), vec!["2026-10-10", "2026-10-17", "2026-10-24", "2026-10-31"]);
        let occurrences: i64 =
            conn.query_row("SELECT COUNT(*) FROM recurring_occurrences WHERE rule_id = ?1 AND status = 'created'", params![id], |r| r.get(0)).unwrap();
        assert_eq!(occurrences, 3);
        assert_eq!(next_date(&rule_of(&conn, id)).as_deref(), Some("2026-11-07"));
        assert_eq!(run_auto(&mut conn, "2026-11-01").unwrap(), 0);
        assert_eq!(dates_of(&conn, id).len(), 4);
    }

    #[test]
    fn confirm_rule_in_the_past_lists_each_occurrence_as_due() {
        let (conn, id) = past_rule("weekly", 1, "2026-10-10", false, "2026-11-01");
        assert_eq!(dates_of(&conn, id), vec!["2026-10-10"]);
        assert_eq!(due_dates(&rule_of(&conn, id), "2026-11-01"), vec!["2026-10-17", "2026-10-24", "2026-10-31"]);
    }

    #[test]
    fn rule_dated_today_or_later_creates_nothing_more() {
        let (conn, id) = past_rule("monthly", 1, "2026-11-01", true, "2026-11-01");
        assert_eq!(dates_of(&conn, id), vec!["2026-11-01"]);
        assert_eq!(next_date(&rule_of(&conn, id)).as_deref(), Some("2026-12-01"));
        let (conn, id) = past_rule("monthly", 1, "2026-12-05", true, "2026-11-01");
        assert_eq!(dates_of(&conn, id), vec!["2026-12-05"]);
    }

    #[test]
    fn catch_up_reports_created_and_pending_counts() {
        let mut conn = setup(false);
        insert_template(&conn, "2026-10-10");
        let auto = create(&conn, 60, "weekly", 1, true, None).unwrap();
        assert_eq!(catch_up(&mut conn, auto, Some("2026-11-01")).unwrap(), CatchUp { created: 3, pending: 0 });
        assert_eq!(catch_up(&mut conn, auto, Some("2026-11-01")).unwrap(), CatchUp { created: 0, pending: 0 });
        let manual = create(&conn, 60, "weekly", 1, false, None).unwrap();
        assert_eq!(catch_up(&mut conn, manual, Some("2026-11-01")).unwrap(), CatchUp { created: 0, pending: 3 });
        skip(&conn, manual, "2026-10-24").unwrap();
        assert_eq!(update(&mut conn, manual, true, None, Some("2026-11-01")).unwrap(), CatchUp { created: 2, pending: 0 });
    }

    #[test]
    fn creating_without_today_leaves_catch_up_to_app_start() {
        let mut conn = setup(false);
        insert_template(&conn, "2026-10-10");
        let id = create(&conn, 60, "weekly", 1, true, None).unwrap();
        assert_eq!(catch_up(&mut conn, id, None).unwrap(), CatchUp::default());
        assert_eq!(dates_of(&conn, id).len(), 1);
        assert_eq!(run_auto(&mut conn, "2026-11-01").unwrap(), 3);
    }

    #[test]
    fn automatic_monthly_rule_on_the_31st_clamps() {
        let (conn, id) = past_rule("monthly", 1, "2026-01-31", true, "2026-05-15");
        assert_eq!(dates_of(&conn, id), vec!["2026-01-31", "2026-02-28", "2026-03-31", "2026-04-30"]);
        assert_eq!(next_date(&rule_of(&conn, id)).as_deref(), Some("2026-05-31"));
    }

    #[test]
    fn automatic_biweekly_and_multi_month_rules() {
        let (conn, id) = past_rule("weekly", 2, "2026-10-01", true, "2026-11-12");
        assert_eq!(dates_of(&conn, id), vec!["2026-10-01", "2026-10-15", "2026-10-29", "2026-11-12"]);
        assert_eq!(next_date(&rule_of(&conn, id)).as_deref(), Some("2026-11-26"));
        let (conn, id) = past_rule("monthly", 2, "2026-01-15", true, "2026-07-14");
        assert_eq!(dates_of(&conn, id), vec!["2026-01-15", "2026-03-15", "2026-05-15"]);
        assert_eq!(next_date(&rule_of(&conn, id)).as_deref(), Some("2026-07-15"));
        let (conn, id) = past_rule("monthly", 3, "2025-11-30", true, "2026-11-29");
        assert_eq!(dates_of(&conn, id), vec!["2025-11-30", "2026-02-28", "2026-05-30", "2026-08-30"]);
        assert_eq!(next_date(&rule_of(&conn, id)).as_deref(), Some("2026-11-30"));
        let (conn, id) = past_rule("monthly", 6, "2025-08-31", true, "2026-11-29");
        assert_eq!(dates_of(&conn, id), vec!["2025-08-31", "2026-02-28", "2026-08-31"]);
        assert_eq!(next_date(&rule_of(&conn, id)).as_deref(), Some("2027-02-28"));
    }

    #[test]
    fn automatic_yearly_rule_in_the_past() {
        let (conn, id) = past_rule("yearly", 1, "2024-02-29", true, "2026-11-29");
        assert_eq!(dates_of(&conn, id), vec!["2024-02-29", "2025-02-28", "2026-02-28"]);
        assert_eq!(next_date(&rule_of(&conn, id)).as_deref(), Some("2027-02-28"));
    }

    #[test]
    fn end_date_before_today_stops_the_catch_up() {
        let (mut conn, id) = past_rule("weekly", 1, "2026-10-10", false, "2026-11-01");
        update(&mut conn, id, true, Some("2026-10-20".into()), Some("2026-11-01")).unwrap();
        assert_eq!(dates_of(&conn, id), vec!["2026-10-10", "2026-10-17"]);
        assert_eq!(next_date(&rule_of(&conn, id)), None);
    }

    #[test]
    fn switching_to_automatic_creates_the_waiting_occurrences() {
        let (mut conn, id) = past_rule("weekly", 1, "2026-10-10", false, "2026-11-01");
        skip(&conn, id, "2026-10-17").unwrap();
        update(&mut conn, id, true, None, Some("2026-11-01")).unwrap();
        assert_eq!(dates_of(&conn, id), vec!["2026-10-10", "2026-10-24", "2026-10-31"]);
        assert!(due_dates(&rule_of(&conn, id), "2026-11-01").is_empty());
    }

    #[test]
    fn app_start_catches_up_a_rule_that_fell_behind() {
        let (mut conn, id) = past_rule("weekly", 1, "2026-10-10", true, "2026-11-01");
        assert_eq!(run_auto(&mut conn, "2026-11-29").unwrap(), 4);
        assert_eq!(dates_of(&conn, id).last().map(String::as_str), Some("2026-11-28"));
        assert_eq!(next_date(&rule_of(&conn, id)).as_deref(), Some("2026-12-05"));
    }

    fn edit(conn: &Connection, id: i64, change: impl FnOnce(&mut RuleInput)) -> RuleInput {
        let rule = rule_of(conn, id);
        let mut input = RuleInput {
            template: rule.template,
            frequency: rule.frequency,
            interval: rule.interval,
            end_date: rule.end_date,
            auto_confirm: rule.auto_confirm,
        };
        change(&mut input);
        input
    }

    fn set_amount(input: &mut RuleInput, amount: i64) {
        input.template.amount = amount;
        input.template.lines[0].amount = amount;
    }

    fn amounts_of(conn: &Connection, rule_id: i64) -> Vec<i64> {
        conn.prepare("SELECT amount FROM transactions WHERE recurring_id = ?1 ORDER BY date")
            .unwrap()
            .query_map(params![rule_id], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap()
    }

    #[test]
    fn editing_a_rule_changes_only_later_occurrences() {
        let (mut conn, id) = past_rule("weekly", 1, "2026-10-10", true, "2026-11-01");
        let input = edit(&conn, id, |i| {
            set_amount(i, 250);
            i.template.description = "Gym plus".into();
        });
        assert_eq!(update_rule(&mut conn, id, input, Some("2026-11-15")).unwrap(), CatchUp { created: 2, pending: 0 });
        assert_eq!(amounts_of(&conn, id), vec![100, 100, 100, 100, 250, 250]);
        let description: String =
            conn.query_row("SELECT description FROM transactions WHERE recurring_id = ?1 ORDER BY date DESC", params![id], |r| r.get(0)).unwrap();
        assert_eq!(description, "Gym plus");
        assert_eq!(recurring_rows(&conn).unwrap().iter().find(|r| r.id == id).unwrap().amount, 250);
    }

    #[test]
    fn waiting_occurrences_use_the_edited_template_when_confirmed() {
        let (mut conn, id) = past_rule("weekly", 1, "2026-10-10", false, "2026-11-01");
        let input = edit(&conn, id, |i| set_amount(i, 300));
        assert_eq!(update_rule(&mut conn, id, input, Some("2026-11-01")).unwrap(), CatchUp { created: 0, pending: 3 });
        confirm(&mut conn, id, "2026-10-17").unwrap();
        assert_eq!(amounts_of(&conn, id), vec![100, 300]);
    }

    #[test]
    fn a_new_frequency_applies_after_the_last_handled_date() {
        let (mut conn, id) = past_rule("weekly", 1, "2026-10-10", false, "2026-11-01");
        let input = edit(&conn, id, |i| i.frequency = "monthly".into());
        assert_eq!(update_rule(&mut conn, id, input, Some("2026-11-01")).unwrap(), CatchUp { created: 0, pending: 0 });
        let rule = rule_of(&conn, id);
        assert!(due_dates(&rule, "2026-11-01").is_empty());
        assert_eq!(next_date(&rule).as_deref(), Some("2026-11-10"));
        assert_eq!(dates_of(&conn, id), vec!["2026-10-10"]);
    }

    #[test]
    fn a_later_start_date_skips_the_dates_before_it() {
        let (mut conn, id) = past_rule("weekly", 1, "2026-10-10", true, "2026-11-01");
        let input = edit(&conn, id, |i| i.template.date = "2026-11-20".into());
        assert_eq!(update_rule(&mut conn, id, input, Some("2026-11-25")).unwrap(), CatchUp { created: 1, pending: 0 });
        assert_eq!(dates_of(&conn, id), vec!["2026-10-10", "2026-10-17", "2026-10-24", "2026-10-31", "2026-11-20"]);
        assert_eq!(next_date(&rule_of(&conn, id)).as_deref(), Some("2026-11-27"));
    }

    #[test]
    fn an_earlier_start_date_adds_nothing_in_the_past() {
        let (mut conn, id) = past_rule("monthly", 1, "2026-10-10", true, "2026-11-01");
        let input = edit(&conn, id, |i| i.template.date = "2026-01-10".into());
        assert_eq!(update_rule(&mut conn, id, input, Some("2026-11-01")).unwrap(), CatchUp { created: 0, pending: 0 });
        assert_eq!(next_date(&rule_of(&conn, id)).as_deref(), Some("2026-11-10"));
    }

    #[test]
    fn end_date_in_the_edit_stops_the_rule() {
        let (mut conn, id) = past_rule("weekly", 1, "2026-10-10", true, "2026-11-01");
        let input = edit(&conn, id, |i| i.end_date = Some("2026-11-10".into()));
        assert_eq!(update_rule(&mut conn, id, input, Some("2026-11-29")).unwrap(), CatchUp { created: 1, pending: 0 });
        assert_eq!(next_date(&rule_of(&conn, id)), None);
        let input = edit(&conn, id, |i| i.end_date = Some(String::new()));
        assert_eq!(update_rule(&mut conn, id, input, Some("2026-11-29")).unwrap(), CatchUp { created: 3, pending: 0 });
        assert_eq!(rule_of(&conn, id).end_date, None);
    }

    #[test]
    fn invalid_edits_change_nothing() {
        let (mut conn, id) = past_rule("weekly", 1, "2026-10-10", false, "2026-11-01");
        let cases: Vec<(RuleInput, &str)> = vec![
            (edit(&conn, id, |i| i.end_date = Some("2026-10-09".into())), "end_before_start"),
            (edit(&conn, id, |i| set_amount(i, 0)), "amount_positive"),
            (edit(&conn, id, |i| i.template.lines[0].amount = 50), "lines_sum_mismatch"),
            (edit(&conn, id, |i| i.frequency = "daily".into()), "invalid_frequency"),
            (edit(&conn, id, |i| i.interval = 0), "invalid_frequency"),
            (edit(&conn, id, |i| i.template.account_id = 99), "account_required"),
            (edit(&conn, id, |i| i.template.date = String::new()), "date_required"),
            (edit(&conn, id, |i| i.template.kind = "income".into()), "kind_locked"),
        ];
        for (input, code) in cases {
            assert_eq!(update_rule(&mut conn, id, input, Some("2026-11-01")).unwrap_err(), code);
        }
        let input = edit(&conn, id, |_| {});
        assert_eq!(update_rule(&mut conn, 99, input, None).unwrap_err(), "not_found");
        let rule = rule_of(&conn, id);
        assert_eq!((rule.template.amount, rule.frequency.as_str(), rule.end_date), (100, "weekly", None));
    }

    #[test]
    fn an_archived_property_stays_only_when_the_rule_already_had_it() {
        let (mut conn, id) = past_rule("monthly", 1, "2026-10-10", false, "2026-11-01");
        conn.execute_batch(
            "INSERT INTO assets (id, kind, role, name, currency, archived_at) VALUES (7, 'real_estate', 'rental', 'Flat', 'PLN', '2026-10-01');",
        )
        .unwrap();
        let rent: i64 = conn.query_row("SELECT id FROM categories WHERE name = 'Czynsz' AND scope = 'property'", [], |r| r.get(0)).unwrap();
        let input = edit(&conn, id, |i| {
            i.template.lines[0].asset_id = Some(7);
            i.template.lines[0].category_id = Some(rent);
        });
        assert_eq!(update_rule(&mut conn, id, input, None).unwrap_err(), "asset_archived");
        let mut template = rule_of(&conn, id).template;
        template.lines[0].asset_id = Some(7);
        template.lines[0].category_id = Some(rent);
        conn.execute("UPDATE recurring_rules SET template = ?2 WHERE id = ?1", params![id, serde_json::to_string(&template).unwrap()]).unwrap();
        let input = edit(&conn, id, |i| set_amount(i, 120));
        assert!(update_rule(&mut conn, id, input, None).is_ok());
    }

    #[test]
    fn creating_with_an_end_date() {
        let mut conn = setup(false);
        insert_template(&conn, "2026-10-10");
        assert_eq!(create(&conn, 60, "weekly", 1, true, Some("2026-10-01".into())).unwrap_err(), "end_before_start");
        let id = create(&conn, 60, "weekly", 1, true, Some("2026-10-24".into())).unwrap();
        assert_eq!(catch_up(&mut conn, id, Some("2026-11-29")).unwrap(), CatchUp { created: 2, pending: 0 });
        assert_eq!(next_date(&rule_of(&conn, id)), None);
        let row = recurring_rows(&conn).unwrap().into_iter().find(|r| r.id == id).unwrap();
        assert_eq!((row.start_date.as_str(), row.end_date.as_deref()), ("2026-10-10", Some("2026-10-24")));
    }
}
