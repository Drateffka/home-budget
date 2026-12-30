use super::numbers::masked_text;
use super::session::{Account, Import, Outcome};
use super::text::{comparable, description, masked_description};
use crate::commands::{LINE_REFUNDED, Res, SearchText, err};
use crate::dates;
use rusqlite::{Connection, params};
use serde::Serialize;
use std::cmp::Reverse;
use std::collections::HashSet;

const SUGGESTED_DAYS: i64 = 90;

#[derive(Serialize, Debug, PartialEq)]
pub struct RefundLineOption {
    pub line_id: i64,
    pub category_name: Option<String>,
    pub asset_name: Option<String>,
    pub amount: i64,
    pub left: i64,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct RefundOption {
    pub transaction_id: Option<i64>,
    pub row_id: Option<usize>,
    pub date: String,
    pub description: String,
    pub account_id: i64,
    pub account_name: String,
    pub amount: i64,
    pub currency: String,
    pub lines: Vec<RefundLineOption>,
    pub suggested: bool,
}

struct WantedPurchase<'a> {
    account: &'a Account,
    until: &'a str,
    suggested_from: String,
    bank_text: String,
    shown_text: String,
}

impl WantedPurchase<'_> {
    fn is_suggested(&self, account_id: i64, date: &str, same_text: bool) -> bool {
        same_text && !self.bank_text.is_empty() && account_id == self.account.id && date >= self.suggested_from.as_str()
    }
}

pub fn find(import: &Import, conn: &Connection, row_id: usize, query: &str, today: &str, limit: usize) -> Res<Vec<RefundOption>> {
    if row_id >= import.row_count() {
        return Err("import_choice_invalid".into());
    }
    let links = import.links(conn)?;
    let row = import.bank_row(row_id);
    let placed = |id: usize| {
        let open = import.shown().status(id)?.open().filter(|open| open.same_row().is_none());
        open.map(|_| import.placed(id, &links, import.shown().statuses()))
    };
    let account = match placed(row_id) {
        Some(Outcome::Review(Some(account))) if row.amount > 0 && account.currency == row.currency => account,
        _ => return Err("import_choice_invalid".into()),
    };
    if row.transaction_date.as_str() > today {
        return Ok(Vec::new());
    }
    let wanted = WantedPurchase {
        account,
        until: &row.transaction_date,
        suggested_from: dates::add_days(&row.transaction_date, -SUGGESTED_DAYS),
        bank_text: comparable(&description(&row.counterparty, &row.title)),
        shown_text: comparable(&masked_description(&row.counterparty, &row.title)),
    };
    let mut options = saved_purchases(conn, &wanted)?;
    for id in 0..import.row_count() {
        let purchase = import.bank_row(id);
        let Some(Outcome::Review(Some(account))) = placed(id) else { continue };
        let same_currency = purchase.currency == wanted.account.currency && account.currency == wanted.account.currency;
        if !same_currency || purchase.transaction_date.as_str() > wanted.until || purchase.amount >= 0 {
            continue;
        }
        let same_text = comparable(&description(&purchase.counterparty, &purchase.title)) == wanted.bank_text;
        options.push(RefundOption {
            transaction_id: None,
            row_id: Some(id),
            date: purchase.transaction_date.clone(),
            description: masked_description(&purchase.counterparty, &purchase.title),
            account_id: account.id,
            account_name: account.name.clone(),
            amount: -purchase.amount,
            currency: purchase.currency.clone(),
            lines: Vec::new(),
            suggested: wanted.is_suggested(account.id, &purchase.transaction_date, same_text),
        });
    }
    if let Some(search) = SearchText::new(query) {
        options.retain(|option| matches(option, &search));
    }
    options.sort_by(|a, b| (!a.suggested, Reverse(&a.date)).cmp(&(!b.suggested, Reverse(&b.date))));
    options.truncate(limit);
    Ok(options)
}

fn matches(option: &RefundOption, search: &SearchText) -> bool {
    let mut texts = vec![option.description.as_str(), option.account_name.as_str(), option.date.as_str()];
    texts.extend(option.lines.iter().filter_map(|line| line.category_name.as_deref()));
    search.matches(&[option.amount], &texts)
}

fn purchases_with_same_bank_text(conn: &Connection, wanted: &WantedPurchase) -> Res<HashSet<i64>> {
    let mut stmt = conn
        .prepare("SELECT transaction_id, counterparty, title FROM import_rows WHERE account_id = ?1 AND amount < 0 AND transaction_id IS NOT NULL")
        .map_err(err)?;
    let mut rows = stmt.query(params![wanted.account.id]).map_err(err)?;
    let mut found = HashSet::new();
    while let Some(row) = rows.next().map_err(err)? {
        let (counterparty, title): (String, String) = (row.get(1).map_err(err)?, row.get(2).map_err(err)?);
        if comparable(&description(&counterparty, &title)) == wanted.bank_text {
            found.insert(row.get(0).map_err(err)?);
        }
    }
    Ok(found)
}

fn saved_purchases(conn: &Connection, wanted: &WantedPurchase) -> Res<Vec<RefundOption>> {
    let same_bank_text = purchases_with_same_bank_text(conn, wanted)?;
    let mut stmt = conn
        .prepare(&format!(
            "SELECT t.id, t.date, t.description, a.id, a.name, t.amount, l.id, c.name, s.name, l.amount, l.amount - {LINE_REFUNDED}
             FROM transactions t
             JOIN accounts a ON a.id = t.account_id
             JOIN transaction_lines l ON l.transaction_id = t.id
             LEFT JOIN categories c ON c.id = l.category_id
             LEFT JOIN assets s ON s.id = l.asset_id
             WHERE t.kind = 'expense' AND t.amount > 0 AND a.currency = ?1 AND t.date <= ?2 AND l.to_account_id IS NULL AND l.amount - {LINE_REFUNDED} > 0
               AND NOT EXISTS (SELECT 1 FROM trip_settlements s WHERE s.payment_transaction_id = t.id)
             ORDER BY t.date DESC, t.id DESC, l.id"
        ))
        .map_err(err)?;
    let mut rows = stmt.query(params![wanted.account.currency, wanted.until]).map_err(err)?;
    let mut options: Vec<RefundOption> = Vec::new();
    while let Some(row) = rows.next().map_err(err)? {
        let id: i64 = row.get(0).map_err(err)?;
        let line = RefundLineOption {
            line_id: row.get(6).map_err(err)?,
            category_name: row.get(7).map_err(err)?,
            asset_name: row.get(8).map_err(err)?,
            amount: row.get(9).map_err(err)?,
            left: row.get(10).map_err(err)?,
        };
        match options.last_mut() {
            Some(option) if option.transaction_id == Some(id) => option.lines.push(line),
            _ => {
                let (date, text): (String, String) = (row.get(1).map_err(err)?, row.get(2).map_err(err)?);
                let account_id = row.get(3).map_err(err)?;
                let same_text = same_bank_text.contains(&id) || comparable(&text) == wanted.shown_text;
                options.push(RefundOption {
                    transaction_id: Some(id),
                    row_id: None,
                    suggested: wanted.is_suggested(account_id, &date, same_text),
                    date,
                    description: masked_text(&text),
                    account_id,
                    account_name: row.get(4).map_err(err)?,
                    amount: row.get(5).map_err(err)?,
                    currency: wanted.account.currency.clone(),
                    lines: vec![line],
                });
            }
        }
    }
    Ok(options)
}
