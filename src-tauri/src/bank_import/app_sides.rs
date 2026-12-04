use super::save::Choice;
use crate::commands::{Res, err};
use crate::{dates, recurring};
use rusqlite::{Connection, params};
use std::collections::{HashMap, HashSet};

pub struct AccountInfo {
    pub name: String,
    pub currency: String,
    pub opening_date: String,
    pub archived: bool,
}

pub type Accounts = HashMap<i64, AccountInfo>;

pub struct BankRowLink {
    pub id: i64,
    pub account_number: String,
    pub booking_date: String,
    pub transaction_date: String,
    counterparty_number: String,
}

pub struct AppSide {
    pub choice: Choice,
    pub kind: String,
    pub date: String,
    pub day: i64,
    pub description: String,
    pub account_id: i64,
    pub other_account_id: Option<i64>,
    pub amount: i64,
    pub template: Option<String>,
    pub bank_rows: Vec<BankRowLink>,
    pub free_transfer_numbers: Option<Vec<String>>,
}

pub fn load_accounts(conn: &Connection) -> Res<Accounts> {
    conn.prepare("SELECT id, name, currency, opening_date, archived_at IS NOT NULL FROM accounts")
        .and_then(|mut stmt| {
            stmt.query_map([], |r| {
                Ok((r.get(0)?, AccountInfo { name: r.get(1)?, currency: r.get(2)?, opening_date: r.get(3)?, archived: r.get(4)? }))
            })?
            .collect()
        })
        .map_err(err)
}

pub fn load(conn: &Connection, accounts: &Accounts, from: &str, until: &str, today: &str) -> Res<Vec<AppSide>> {
    let mut sides = Vec::new();
    let mut imported = HashSet::new();
    let mut stmt = conn
        .prepare(
            "WITH found AS (SELECT * FROM transactions WHERE date BETWEEN ?1 AND ?2)
             SELECT id, NULL, kind, date, description, account_id, to_account_id,
                    CASE kind WHEN 'income' THEN amount ELSE -amount END, import_batch_id IS NOT NULL
             FROM found
             UNION ALL
             SELECT id, NULL, kind, date, description, to_account_id, account_id, amount_to, import_batch_id IS NOT NULL
             FROM found WHERE kind = 'transfer'
             UNION ALL
             SELECT t.id, NULL, t.kind, t.date, t.description, l.to_account_id, t.account_id, SUM(l.amount), t.import_batch_id IS NOT NULL
             FROM found t JOIN transaction_lines l ON l.transaction_id = t.id WHERE l.to_account_id IS NOT NULL
             GROUP BY t.id, l.to_account_id
             UNION ALL
             SELECT t.id, f.id, 'refund', f.date, t.description, p.account_id, NULL, p.received, 0
             FROM refunds f JOIN transactions t ON t.id = f.transaction_id JOIN refund_payouts p ON p.refund_id = f.id
             WHERE f.date BETWEEN ?1 AND ?2",
        )
        .map_err(err)?;
    let mut rows = stmt.query(params![from, until]).map_err(err)?;
    while let Some(row) = rows.next().map_err(err)? {
        let transaction_id = row.get(0).map_err(err)?;
        let refund_id: Option<i64> = row.get(1).map_err(err)?;
        let choice = refund_id.map_or(Choice::SameTransaction { transaction_id }, |refund_id| Choice::SameRefund { refund_id });
        if row.get(8).map_err(err)? {
            imported.insert(choice.clone());
        }
        let date: String = row.get(3).map_err(err)?;
        sides.push(AppSide {
            choice,
            kind: row.get(2).map_err(err)?,
            day: dates::day_number(&date),
            date,
            description: row.get(4).map_err(err)?,
            account_id: row.get(5).map_err(err)?,
            other_account_id: row.get(6).map_err(err)?,
            amount: row.get(7).map_err(err)?,
            template: None,
            bank_rows: Vec::new(),
            free_transfer_numbers: None,
        });
    }
    let edited = add_bank_rows(conn, &mut sides, from, until)?;
    find_free_transfer_sides(&mut sides, &imported, &edited);
    for occurrence in recurring::due_occurrences(conn, from, until, today)? {
        add_occurrence(&mut sides, accounts, &occurrence)?;
    }
    sides.sort_by(|a, b| (&a.date, &a.choice, a.account_id).cmp(&(&b.date, &b.choice, b.account_id)));
    Ok(sides)
}

fn add_bank_rows(conn: &Connection, sides: &mut [AppSide], from: &str, until: &str) -> Res<HashSet<Choice>> {
    let mut indexes_by_choice: HashMap<Choice, Vec<usize>> = HashMap::new();
    for (index, side) in sides.iter().enumerate() {
        indexes_by_choice.entry(side.choice.clone()).or_default().push(index);
    }
    let mut edited = HashSet::new();
    let mut stmt = conn
        .prepare(
            "SELECT id, account_number, booking_date, transaction_date, counterparty_number, account_id, amount, transaction_id, refund_id
             FROM import_rows
             WHERE transaction_id IN (SELECT id FROM transactions WHERE date BETWEEN ?1 AND ?2)
                OR refund_id IN (SELECT id FROM refunds WHERE date BETWEEN ?1 AND ?2)
             ORDER BY id",
        )
        .map_err(err)?;
    let mut rows = stmt.query(params![from, until]).map_err(err)?;
    while let Some(row) = rows.next().map_err(err)? {
        let (account_id, amount): (i64, i64) = (row.get(5).map_err(err)?, row.get(6).map_err(err)?);
        let transaction_id: Option<i64> = row.get(7).map_err(err)?;
        let choice = match transaction_id {
            Some(transaction_id) => Choice::SameTransaction { transaction_id },
            None => Choice::SameRefund { refund_id: row.get(8).map_err(err)? },
        };
        let Some(indexes) = indexes_by_choice.get(&choice) else { continue };
        let same_account = |index: usize| sides[index].account_id == account_id;
        let same_direction = |index: usize| sides[index].amount.signum() == amount.signum();
        let find = |fits: &dyn Fn(usize) -> bool| indexes.iter().copied().find(|index| fits(*index));
        let index = find(&|index| same_account(index) && same_direction(index))
            .or_else(|| find(&same_account))
            .or_else(|| find(&same_direction))
            .unwrap_or(indexes[0]);
        if !same_account(index) || sides[index].amount != amount {
            edited.insert(choice);
        }
        sides[index].bank_rows.push(BankRowLink {
            id: row.get(0).map_err(err)?,
            account_number: row.get(1).map_err(err)?,
            booking_date: row.get(2).map_err(err)?,
            transaction_date: row.get(3).map_err(err)?,
            counterparty_number: row.get(4).map_err(err)?,
        });
    }
    Ok(edited)
}

fn find_free_transfer_sides(sides: &mut [AppSide], imported: &HashSet<Choice>, edited: &HashSet<Choice>) {
    let mut numbers: HashMap<(Choice, i64), Vec<String>> = HashMap::new();
    for side in sides.iter().filter(|side| !side.bank_rows.is_empty()) {
        let numbers_of_side = side.bank_rows.iter().map(|row| row.counterparty_number.clone()).collect();
        numbers.insert((side.choice.clone(), side.account_id), numbers_of_side);
    }
    for side in sides {
        let is_free = side.kind == "transfer" && side.bank_rows.is_empty();
        if is_free && imported.contains(&side.choice) && !edited.contains(&side.choice) {
            side.free_transfer_numbers = side.other_account_id.and_then(|other| numbers.get(&(side.choice.clone(), other)).cloned());
        }
    }
}

fn add_occurrence(sides: &mut Vec<AppSide>, accounts: &Accounts, occurrence: &recurring::DueOccurrence) -> Res<()> {
    let template = &occurrence.template;
    let currency = |id: i64| accounts.get(&id).map(|account| &account.currency);
    let mut amounts = Vec::new();
    match template.to_account_id.filter(|_| template.kind == "transfer") {
        Some(to) => {
            let same_currency = currency(template.account_id) == currency(to);
            amounts.push((template.account_id, Some(to), Some(-template.amount)));
            amounts.push((to, Some(template.account_id), if same_currency { Some(template.amount) } else { template.amount_to }));
        }
        None => amounts.push((template.account_id, None, Some(if template.kind == "income" { template.amount } else { -template.amount }))),
    }
    let json = serde_json::to_string(template).map_err(err)?;
    for (account_id, other_account_id, amount) in amounts {
        let Some(amount) = amount else { continue };
        sides.push(AppSide {
            choice: Choice::SameOccurrence { rule_id: occurrence.rule_id, occurrence_date: occurrence.date.clone() },
            kind: template.kind.clone(),
            date: occurrence.date.clone(),
            day: dates::day_number(&occurrence.date),
            description: template.description.clone(),
            account_id,
            other_account_id,
            amount,
            template: Some(json.clone()),
            bank_rows: Vec::new(),
            free_transfer_numbers: None,
        });
    }
    Ok(())
}
