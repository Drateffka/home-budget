use super::similar::suggested_fragment;
use crate::commands::{Res, err};
use rusqlite::Connection;
use std::collections::HashMap;

const LATEST: usize = 3;

const PAST_ROWS: &str = "SELECT r.counterparty, r.title, r.amount < 0, r.account_id, t.id, t.kind, t.account_id, t.to_account_id,
            COALESCE(l.lines, 0), l.category_id, l.asset_id, l.to_account_id
     FROM import_rows r
     JOIN transactions t ON t.id = r.transaction_id
     LEFT JOIN (SELECT transaction_id, COUNT(*) AS lines, MIN(category_id) AS category_id, MIN(asset_id) AS asset_id, MIN(to_account_id) AS to_account_id
                FROM transaction_lines GROUP BY transaction_id) l ON l.transaction_id = t.id
     WHERE r.status IN ('created', 'linked')
     ORDER BY t.date DESC, t.id DESC";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Past {
    Category { category_id: i64, asset_id: Option<i64> },
    Transfer { other_account_id: i64 },
}

#[derive(Default)]
pub struct History {
    by_direction: [HashMap<String, Vec<(i64, Past)>>; 2],
}

struct PastRow {
    counterparty: String,
    title: String,
    is_expense: bool,
    row_account_id: i64,
    transaction_id: i64,
    kind: String,
    account_id: i64,
    to_account_id: Option<i64>,
    lines: i64,
    category_id: Option<i64>,
    asset_id: Option<i64>,
    line_to_account_id: Option<i64>,
}

impl PastRow {
    fn past(&self) -> Option<Past> {
        match self.kind.as_str() {
            "transfer" => {
                let other = if self.account_id == self.row_account_id { self.to_account_id? } else { self.account_id };
                Some(Past::Transfer { other_account_id: other })
            }
            _ if self.lines == 1 && self.line_to_account_id.is_none() && self.account_id == self.row_account_id => {
                Some(Past::Category { category_id: self.category_id?, asset_id: self.asset_id })
            }
            _ => None,
        }
    }
}

impl History {
    pub fn load(conn: &Connection) -> Res<History> {
        let mut stmt = conn.prepare(PAST_ROWS).map_err(err)?;
        let rows = stmt
            .query_map([], |r| {
                Ok(PastRow {
                    counterparty: r.get(0)?,
                    title: r.get(1)?,
                    is_expense: r.get(2)?,
                    row_account_id: r.get(3)?,
                    transaction_id: r.get(4)?,
                    kind: r.get(5)?,
                    account_id: r.get(6)?,
                    to_account_id: r.get(7)?,
                    lines: r.get(8)?,
                    category_id: r.get(9)?,
                    asset_id: r.get(10)?,
                    line_to_account_id: r.get(11)?,
                })
            })
            .map_err(err)?;
        let mut history = History::default();
        for row in rows {
            let row = row.map_err(err)?;
            let Some(past) = row.past() else { continue };
            let Some(fragment) = suggested_fragment(&row.counterparty, &row.title) else { continue };
            let latest = history.by_direction[usize::from(row.is_expense)].entry(fragment).or_default();
            if latest.len() < LATEST && !latest.iter().any(|(id, _)| *id == row.transaction_id) {
                latest.push((row.transaction_id, past));
            }
        }
        Ok(history)
    }

    pub fn agreed(&self, is_expense: bool, fragment: &str) -> Option<Past> {
        let latest = self.by_direction[usize::from(is_expense)].get(fragment)?;
        let (_, first) = latest.first()?;
        latest.iter().all(|(_, past)| past == first).then_some(*first)
    }
}
