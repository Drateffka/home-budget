use super::csv::{self, Record};
use super::numbers::revolut_key;
use super::parsers::{BankRow, ParsedFile};
use super::values::{DateFormat, parse_amount, parse_currency, parse_date};
use super::Reject;
use crate::property_categories::folded;
use serde_json::{Value, json};
use std::collections::HashMap;

pub const ENGLISH_COLUMNS: [&str; COLUMNS] =
    ["Type", "Product", "Started Date", "Completed Date", "Description", "Amount", "Fee", "Currency", "State", "Balance"];
pub const POLISH_COLUMNS: [&str; COLUMNS] =
    ["Rodzaj", "Produkt", "Data rozpoczęcia", "Data zrealizowania", "Opis", "Kwota", "Opłata", "Waluta", "State", "Saldo"];
const COLUMNS: usize = 10;
const TYPE: usize = 0;
const STARTED: usize = 2;
const COMPLETED: usize = 3;
const DESCRIPTION: usize = 4;
const AMOUNT: usize = 5;
const FEE: usize = 6;
const CURRENCY: usize = 7;
const STATE: usize = 8;
const BALANCE: usize = 9;
const COMPLETED_STATES: [&str; 2] = ["completed", "zakonczono"];
const EXCHANGE_TYPES: [&str; 2] = ["exchange", "wymiana"];

pub fn is_header(line: &str) -> bool {
    let cells: Vec<String> = line.split(',').map(|cell| folded(cell.trim().trim_matches('"'))).collect();
    [ENGLISH_COLUMNS, POLISH_COLUMNS].iter().any(|names| cells.iter().eq(names.map(folded).iter()))
}

pub fn parse(text: &str) -> Result<ParsedFile, Reject> {
    let records = csv::read_quoted(text, ',', COLUMNS)?.into_iter().skip(1);
    let mut parsed = ParsedFile { numbers: Vec::new(), account_currency: None, rows: Vec::new(), left_out: Vec::new(), balances: None };
    for record in records {
        if !COMPLETED_STATES.contains(&folded(&record.fields[STATE]).as_str()) {
            parsed.left_out.push(key(&record.fields).to_string());
            continue;
        }
        let row = row(record)?;
        let own = row.own_number.clone().unwrap_or_default();
        if !parsed.numbers.contains(&own) {
            parsed.numbers.push(own);
        }
        parsed.rows.push(row);
    }
    Ok(parsed)
}

fn row(record: Record) -> Result<BankRow, Reject> {
    let line = record.line;
    let amount_in = |column: usize| parse_amount(&record.fields[column]).ok_or_else(|| Reject::row("bank_row_amount", line));
    let date_in = |column: usize| {
        let (date, _) = record.fields[column].trim().split_once(' ').unwrap_or((record.fields[column].trim(), ""));
        parse_date(date, DateFormat::YearFirst).ok_or_else(|| Reject::row("bank_row_date", line))
    };
    let (amount, fee) = (amount_in(AMOUNT)?, amount_in(FEE)?);
    amount_in(BALANCE)?;
    let currency = parse_currency(&record.fields[CURRENCY]).ok_or_else(|| Reject::row("bank_row_currency", line))?;
    Ok(BankRow {
        line,
        booking_date: date_in(COMPLETED)?,
        transaction_date: date_in(STARTED)?,
        amount: amount.checked_sub(fee).ok_or_else(|| Reject::row("bank_row_amount", line))?,
        own_number: Some(revolut_key(&currency)),
        currency,
        candidates: Vec::new(),
        counterparty: record.fields[DESCRIPTION].clone(),
        counterparty_number: String::new(),
        title: String::new(),
        reference: None,
        operation: None,
        fields: record.fields,
    })
}

pub fn key(fields: &[String]) -> Value {
    let text = |column: usize| fields[column].trim().to_string();
    let amount = |column: usize| parse_amount(&fields[column]);
    json!([text(STARTED), text(COMPLETED), amount(AMOUNT), amount(FEE), text(CURRENCY).to_ascii_uppercase(), amount(BALANCE)])
}

pub fn started(row: &BankRow) -> String {
    row.fields[STARTED].trim().to_string()
}

fn is_exchange(row: &BankRow) -> bool {
    EXCHANGE_TYPES.contains(&folded(&row.fields[TYPE]).as_str())
}

pub fn link_exchanges<'a>(rows: impl Iterator<Item = &'a mut BankRow>) {
    let mut exchanges: Vec<&mut BankRow> = rows.filter(|row| is_exchange(row)).collect();
    let mut currencies: HashMap<(String, bool), Vec<String>> = HashMap::new();
    for row in &exchanges {
        let found = currencies.entry((started(row), row.amount < 0)).or_default();
        if !found.contains(&row.currency) {
            found.push(row.currency.clone());
        }
    }
    for row in &mut exchanges {
        let others = currencies.get(&(started(row), row.amount >= 0)).map_or(&[][..], Vec::as_slice);
        let others: Vec<&String> = others.iter().filter(|currency| **currency != row.currency).collect();
        if let [only] = others[..] {
            row.counterparty_number = revolut_key(only);
        }
    }
}
