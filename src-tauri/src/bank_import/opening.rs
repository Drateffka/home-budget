use super::session::Link;
use super::ubs::Balances;
use crate::commands::{Res, account_balance, err};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

const CONFLICT: &str = "import_opening_conflict";
const NOT_EMPTY: &str = "import_opening_not_empty";

pub struct BalanceFile<'a> {
    pub name: &'a str,
    pub number_id: usize,
    pub balances: &'a Balances,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct OpeningView {
    pub account_id: i64,
    pub account_name: String,
    pub currency: String,
    pub balance: Option<i64>,
    pub date: Option<String>,
    pub current_balance: i64,
    pub current_date: String,
    pub chosen: bool,
    pub problem: Option<&'static str>,
    pub conflict_balances: Vec<i64>,
}

impl OpeningView {
    pub fn chosen_date(&self) -> Option<&str> {
        self.date.as_deref().filter(|_| self.chosen && self.balance.is_some())
    }
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct FileCheck {
    pub file: String,
    pub number_id: usize,
    pub account_id: Option<i64>,
    pub difference: i64,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct BankBalanceCheck {
    pub account_id: i64,
    pub account_name: String,
    pub currency: String,
    pub date: String,
    pub bank_balance: i64,
    pub app_balance: i64,
    pub difference: i64,
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
struct OpeningChange {
    account_id: i64,
    balance_before: i64,
    date_before: String,
    balance_after: i64,
    date_after: String,
}

#[derive(Serialize, Debug, PartialEq, Default)]
pub struct UndoneImport {
    pub opening_kept: Vec<i64>,
}

fn active_id(links: &[Link], number_id: usize) -> Option<i64> {
    match &links[number_id] {
        Link::Active(account) => Some(account.id),
        _ => None,
    }
}

pub fn file_checks(files: &[BalanceFile], links: &[Link]) -> Vec<FileCheck> {
    let check = |file: &BalanceFile| {
        let balances = file.balances;
        let difference = balances.opening? + balances.movements - balances.closing?;
        Some(FileCheck { file: file.name.to_string(), number_id: file.number_id, account_id: active_id(links, file.number_id), difference })
    };
    files.iter().filter_map(check).collect()
}

fn is_empty_account(conn: &Connection, account_id: i64) -> Res<bool> {
    conn.query_row(
        "SELECT a.type <> 'loan'
                AND NOT EXISTS (SELECT 1 FROM assets s WHERE s.account_id = a.id)
                AND NOT EXISTS (SELECT 1 FROM account_movements m WHERE m.account_id = a.id)
                AND NOT EXISTS (SELECT 1 FROM account_valuations v WHERE v.account_id = a.id)
                AND NOT EXISTS (SELECT 1 FROM import_rows r WHERE r.account_id = a.id)
         FROM accounts a WHERE a.id = ?1",
        params![account_id],
        |r| r.get(0),
    )
    .map_err(err)
}

fn current_opening(conn: &Connection, account_id: i64) -> Res<(i64, String)> {
    conn.query_row("SELECT opening_balance, opening_date FROM accounts WHERE id = ?1", params![account_id], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(err)
}

pub fn proposals(
    conn: &Connection,
    files: &[BalanceFile],
    links: &[Link],
    earliest: &HashMap<usize, String>,
    choices: &HashMap<i64, bool>,
) -> Res<Vec<OpeningView>> {
    let checks = file_checks(files, links);
    let mut found = Vec::new();
    for (number_id, link) in links.iter().enumerate() {
        let Link::Active(account) = link else { continue };
        let starts: Vec<(&str, i64)> = files
            .iter()
            .filter(|file| file.number_id == number_id)
            .filter_map(|file| Some((file.balances.from.as_deref()?, file.balances.opening?)))
            .collect();
        let Some(from) = starts.iter().map(|(from, _)| *from).min() else { continue };
        if !is_empty_account(conn, account.id)? {
            continue;
        }
        let mut openings: Vec<i64> = starts.iter().filter(|(start, _)| *start == from).map(|(_, opening)| *opening).collect();
        openings.sort_unstable();
        openings.dedup();
        let (current_balance, current_date) = current_opening(conn, account.id)?;
        let mut view = OpeningView {
            account_id: account.id,
            account_name: account.name.clone(),
            currency: account.currency.clone(),
            balance: None,
            date: Some(from.to_string()),
            current_balance,
            current_date,
            chosen: false,
            problem: Some(CONFLICT),
            conflict_balances: openings.clone(),
        };
        if let [balance] = openings[..] {
            let first_row = earliest.get(&number_id).map(String::as_str).filter(|first| *first < from);
            let checked = checks.iter().filter(|check| check.number_id == number_id).all(|check| check.difference == 0);
            view.balance = Some(balance);
            view.date = Some(first_row.unwrap_or(from).to_string());
            view.chosen = choices.get(&account.id).copied().unwrap_or(checked);
            view.problem = None;
            view.conflict_balances = Vec::new();
        }
        found.push(view);
    }
    Ok(found)
}

pub fn ensure_still_empty(shown: &[OpeningView], current: &[OpeningView]) -> Res<()> {
    match shown.iter().find(|opening| opening.chosen_date().is_some() && !current.contains(opening)) {
        Some(opening) => Err(format!("{NOT_EMPTY}|{}", opening.account_name)),
        None => Ok(()),
    }
}

pub fn apply(conn: &Connection, batch_id: i64, openings: &[OpeningView]) -> Res<()> {
    let mut changes = Vec::new();
    for opening in openings {
        let (Some(date), Some(balance)) = (opening.chosen_date(), opening.balance) else { continue };
        conn.execute("UPDATE accounts SET opening_balance = ?2, opening_date = ?3 WHERE id = ?1", params![opening.account_id, balance, date])
            .map_err(err)?;
        changes.push(OpeningChange {
            account_id: opening.account_id,
            balance_before: opening.current_balance,
            date_before: opening.current_date.clone(),
            balance_after: balance,
            date_after: date.to_string(),
        });
    }
    let changes = serde_json::to_string(&changes).map_err(err)?;
    conn.execute("UPDATE import_batches SET opening_changes = ?2 WHERE id = ?1", params![batch_id, changes]).map_err(err)?;
    Ok(())
}

pub fn undo(conn: &Connection, batch_id: i64) -> Res<UndoneImport> {
    let text: String = conn.query_row("SELECT opening_changes FROM import_batches WHERE id = ?1", params![batch_id], |r| r.get(0)).map_err(err)?;
    let changes: Vec<OpeningChange> = serde_json::from_str(&text).map_err(|_| "bank_data_unreadable")?;
    let mut undone = UndoneImport::default();
    for change in changes {
        let restored = conn
            .execute(
                "UPDATE accounts SET opening_balance = ?2, opening_date = ?3 WHERE id = ?1 AND opening_balance = ?4 AND opening_date = ?5",
                params![change.account_id, change.balance_before, change.date_before, change.balance_after, change.date_after],
            )
            .map_err(err)?;
        if restored == 0 {
            undone.opening_kept.push(change.account_id);
        }
    }
    Ok(undone)
}

pub fn bank_checks(conn: &Connection, files: &[BalanceFile], links: &[Link]) -> Res<Vec<BankBalanceCheck>> {
    let mut latest: HashMap<usize, (&str, i64, i64)> = HashMap::new();
    for file in files {
        let (Some(until), Some(closing)) = (file.balances.until.as_deref(), file.balances.closing) else { continue };
        let entry = latest.entry(file.number_id).or_insert((until, closing, file.balances.not_booked));
        if until > entry.0 {
            *entry = (until, closing, file.balances.not_booked);
        }
    }
    let mut checks = Vec::new();
    for (number_id, link) in links.iter().enumerate() {
        let (Link::Active(account), Some((until, closing, not_booked))) = (link, latest.get(&number_id)) else { continue };
        let booked_later: i64 = conn
            .query_row(
                "SELECT COALESCE(SUM(amount), 0) FROM import_rows
                 WHERE account_id = ?1 AND counted = 1 AND transaction_id IS NOT NULL AND booking_date > ?2 AND transaction_date <= ?2",
                params![account.id, until],
                |r| r.get(0),
            )
            .map_err(err)?;
        let app_balance = account_balance(conn, account.id, until).map_err(err)? - booked_later + not_booked;
        checks.push(BankBalanceCheck {
            account_id: account.id,
            account_name: account.name.clone(),
            currency: account.currency.clone(),
            date: until.to_string(),
            bank_balance: *closing,
            app_balance,
            difference: closing - app_balance,
        });
    }
    Ok(checks)
}
