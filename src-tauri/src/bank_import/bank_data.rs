use super::Bank;
use super::numbers::{masked_number, masked_text};
use super::parsers::{column_names, number_columns};
use crate::commands::{Res, err};
use rusqlite::{Connection, params};
use serde::Serialize;

#[derive(Clone, Copy)]
pub enum Source {
    Transaction,
    Refund,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct BankColumn {
    pub name: Option<&'static str>,
    pub value: String,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct BankData {
    pub bank: Bank,
    pub imported_on: String,
    pub account_name: String,
    pub booking_date: String,
    pub transaction_date: String,
    pub amount: i64,
    pub currency: String,
    pub counterparty: String,
    pub counterparty_number: String,
    pub title: String,
    pub columns: Vec<BankColumn>,
}

pub fn masked_fields(bank: Bank, fields: &[String]) -> Vec<String> {
    let numbers = number_columns(bank, fields);
    let mask = |(column, field): (usize, &String)| if numbers.contains(&column) { masked_number(field) } else { masked_text(field) };
    fields.iter().enumerate().map(mask).collect()
}

fn named_columns(bank: Bank, raw: &str) -> Res<Vec<BankColumn>> {
    let fields: Vec<String> = serde_json::from_str(raw).map_err(|_| "bank_data_unreadable")?;
    let names = column_names(bank, &fields);
    let values = masked_fields(bank, &fields).into_iter().enumerate();
    Ok(values.map(|(column, value)| BankColumn { name: names.get(column).copied(), value }).collect())
}

pub fn read(conn: &Connection, source: Source, id: i64) -> Res<Vec<BankData>> {
    let link = match source {
        Source::Transaction => "transaction_id",
        Source::Refund => "refund_id",
    };
    let mut stmt = conn
        .prepare(&format!(
            "SELECT r.bank, date(b.created_at, 'localtime'), a.name, r.booking_date, r.transaction_date, r.amount, r.currency,
                    r.counterparty, r.counterparty_number, r.title, r.raw
             FROM import_rows r JOIN import_batches b ON b.id = r.batch_id JOIN accounts a ON a.id = r.account_id
             WHERE r.{link} = ?1 ORDER BY r.amount, r.id"
        ))
        .map_err(err)?;
    let mut rows = stmt.query(params![id]).map_err(err)?;
    let mut found = Vec::new();
    while let Some(row) = rows.next().map_err(err)? {
        let text = |column: usize| row.get::<_, String>(column).map_err(err);
        let bank = Bank::from_code(&text(0)?)?;
        found.push(BankData {
            bank,
            imported_on: text(1)?,
            account_name: text(2)?,
            booking_date: text(3)?,
            transaction_date: text(4)?,
            amount: row.get(5).map_err(err)?,
            currency: text(6)?,
            counterparty: masked_text(&text(7)?),
            counterparty_number: masked_number(&text(8)?),
            title: masked_text(&text(9)?),
            columns: named_columns(bank, &text(10)?)?,
        });
    }
    Ok(found)
}
