use super::Reject;
use super::csv::{self, Record, Records};
use super::numbers::{normalize, ubs_card_key};
use super::parsers::{BankRow, Operation, ParsedFile};
use super::row_key::without_quotes;
use super::text::single_spaces;
use super::values::{DateFormat, parse_amount, parse_currency, parse_date};
use crate::commands::{Res, err};
use rusqlite::{Connection, params};
use serde_json::{Value, json};
use std::collections::HashMap;

const HEADER_LINES: usize = 15;
const IBAN_LABEL: &str = "IBAN:";
const CARD_START: &str = "sep=;";
const DESCRIPTION_NAMES: [&str; 3] = ["description", "beschreibung", "descrizione"];
const REASON_LABELS: [&str; 4] = ["reason for payment", "zahlungsgrund", "motif du paiement", "motivo del pagamento"];
const THOUSANDS: [char; 2] = ['\'', '\u{2019}'];
const SHOP_CHARS: usize = 25;
const PLACE_CHARS: usize = 13;
const COUNTRY_CHARS: usize = 3;
const EXPIRY_CHARS: usize = 5;

const ACCOUNT_NAMES: [&str; 14] = [
    "Trade date",
    "Trade time",
    "Booking date",
    "Value date",
    "Currency",
    "Debit",
    "Credit",
    "Individual amount",
    "Balance",
    "Transaction no.",
    "Description1",
    "Description2",
    "Description3",
    "Footnotes",
];
const TRADE_DATE: usize = 0;
const BOOKING_DATE: usize = 2;
const VALUE_DATE: usize = 3;
const CURRENCY: usize = 4;
const DEBIT: usize = 5;
const CREDIT: usize = 6;
const INDIVIDUAL_AMOUNT: usize = 7;
const BALANCE: usize = 8;
const TRANSACTION: usize = 9;
const DESCRIPTIONS: [usize; 3] = [10, 11, 12];

const CARD_NAMES: [&str; 13] = [
    "Account number",
    "Card number",
    "Account/Cardholder",
    "Purchase date",
    "Booking text",
    "Sector",
    "Amount",
    "Original currency",
    "Rate",
    "Currency",
    "Debit",
    "Credit",
    "Booked",
];
const CARD_ACCOUNT: usize = 0;
const CARD_NUMBER: usize = 1;
const PURCHASE_DATE: usize = 3;
const BOOKING_TEXT: usize = 4;
const SECTOR: usize = 5;
const ORIGINAL_AMOUNT: usize = 6;
const ORIGINAL_CURRENCY: usize = 7;
const CARD_CURRENCY: usize = 9;
const CARD_DEBIT: usize = 10;
const CARD_CREDIT: usize = 11;
const BOOKED: usize = 12;

#[derive(Debug, Clone, PartialEq)]
pub struct Balances {
    pub from: Option<String>,
    pub until: Option<String>,
    pub opening: Option<i64>,
    pub closing: Option<i64>,
    pub movements: i64,
    pub not_booked: i64,
}

fn cells(line: &str) -> Vec<String> {
    let mut cells: Vec<String> = line.split(';').map(|cell| cell.trim().trim_matches('"').trim().to_string()).collect();
    while cells.last().is_some_and(String::is_empty) {
        cells.pop();
    }
    cells
}

fn is_iban_line(line: &str) -> bool {
    line.trim_start_matches(['\u{feff}', '"']).starts_with(IBAN_LABEL)
}

fn is_account_names(line: &str) -> bool {
    let names = cells(line);
    names.len() == ACCOUNT_NAMES.len()
        && DESCRIPTIONS.iter().zip(['1', '2', '3']).all(|(&column, digit)| {
            let name = names[column].to_lowercase();
            name.ends_with(digit) && DESCRIPTION_NAMES.iter().any(|start| name.starts_with(start))
        })
}

fn account_names_line(text: &str) -> Option<usize> {
    let lines: Vec<&str> = text.lines().take(HEADER_LINES).collect();
    let names = lines.iter().position(|line| is_account_names(line))?;
    lines[..names].iter().any(|line| is_iban_line(line)).then_some(names)
}

fn is_card(text: &str) -> bool {
    let mut lines = text.lines();
    let first = lines.next().unwrap_or_default().trim_start_matches('\u{feff}').trim().trim_matches('"');
    first == CARD_START && lines.next().is_some_and(|names| cells(names).len() == CARD_NAMES.len())
}

pub fn looks_like(text: &str) -> bool {
    account_names_line(text).is_some() || is_card(text)
}

pub fn parse(text: &str) -> Result<ParsedFile, Reject> {
    match account_names_line(text) {
        Some(names) => parse_account(text, names),
        None => parse_card(text),
    }
}

pub fn number_columns(fields: &[String]) -> &'static [usize] {
    if is_card_row(fields) { &[CARD_ACCOUNT, CARD_NUMBER] } else { &[] }
}

pub fn column_names(fields: &[String]) -> &'static [&'static str] {
    if is_card_row(fields) { &CARD_NAMES } else { &ACCOUNT_NAMES }
}

pub fn bank_category(row: &BankRow) -> String {
    if is_card_row(&row.fields) { single_spaces(&row.fields[SECTOR]) } else { String::new() }
}

fn is_card_row(fields: &[String]) -> bool {
    fields.len() == CARD_NAMES.len()
}

fn after_lines(text: &str, count: usize) -> &str {
    let start: usize = text.split_inclusive('\n').take(count).map(str::len).sum();
    &text[start..]
}

fn amount(cell: &str) -> Option<i64> {
    parse_amount(&cell.replace(THOUSANDS, ""))
}

fn date(cell: &str) -> Option<String> {
    let cell = cell.trim();
    let parts: Vec<String> = cell.split('.').map(|part| format!("{part:0>2}")).collect();
    parse_date(cell, DateFormat::YearFirst).or_else(|| parse_date(&parts.join("."), DateFormat::DayFirst('.')))
}

fn info_value(line: &str) -> String {
    line.split(';').nth(1).unwrap_or_default().trim().trim_matches('"').trim().to_string()
}

fn balances(lines: &[&str]) -> Balances {
    let value = |index: usize| lines.get(index).map(|line| info_value(line)).unwrap_or_default();
    Balances { from: date(&value(0)), until: date(&value(1)), opening: amount(&value(2)), closing: amount(&value(3)), movements: 0, not_booked: 0 }
}

fn text_in(record: &Record, column: usize) -> &str {
    record.fields[column].trim()
}

fn date_in(record: &Record, column: usize) -> Result<String, Reject> {
    date(text_in(record, column)).ok_or_else(|| Reject::row("bank_row_date", record.line))
}

fn amount_in(record: &Record, column: usize) -> Result<i64, Reject> {
    amount(text_in(record, column)).ok_or_else(|| Reject::row("bank_row_amount", record.line))
}

fn currency_in(record: &Record, column: usize) -> Result<String, Reject> {
    parse_currency(text_in(record, column)).ok_or_else(|| Reject::row("bank_row_currency", record.line))
}

fn signed_amount(record: &Record, debit: usize, credit: usize, size: fn(i64) -> i64) -> Result<i64, Reject> {
    match (text_in(record, debit).is_empty(), text_in(record, credit).is_empty()) {
        (false, true) => Ok(-size(amount_in(record, debit)?)),
        (true, false) => Ok(size(amount_in(record, credit)?)),
        _ => Err(Reject::row("bank_row_amount", record.line)),
    }
}

fn parse_account(text: &str, names: usize) -> Result<ParsedFile, Reject> {
    let info: Vec<&str> = text.lines().take(names).collect();
    let iban = info.iter().position(|line| is_iban_line(line)).ok_or_else(|| Reject::file("bank_file_mismatch"))?;
    let own = normalize(&info_value(info[iban])).map_err(|_| Reject::row("bank_row_account", iban + 1))?;
    let columns = text.lines().nth(names).unwrap_or_default().split(';').count();
    let records = csv::read_with_optional_quotes(after_lines(text, names + 1), names + 2, ';', columns)?;
    let mut parsed = ParsedFile {
        numbers: vec![own.clone()],
        account_currency: None,
        rows: Vec::new(),
        left_out: Vec::new(),
        balances: Some(balances(&info[iban + 1..])),
    };
    let mut records = records.into_iter().filter(|record| record.fields.len() >= ACCOUNT_NAMES.len()).peekable();
    while let Some(total) = records.next() {
        let mut payments = Vec::new();
        while let Some(payment) = records.next_if(|next| is_payment_of(next, &total)) {
            payments.push(payment);
        }
        add_account_rows(&mut parsed, total, payments, &own)?;
    }
    Ok(parsed)
}

fn is_payment_of(record: &Record, total: &Record) -> bool {
    let empty = |column: usize| text_in(record, column).is_empty();
    [TRADE_DATE, BOOKING_DATE, VALUE_DATE, DEBIT, CREDIT].into_iter().all(empty)
        && !empty(INDIVIDUAL_AMOUNT)
        && !empty(TRANSACTION)
        && text_in(record, TRANSACTION) == text_in(total, TRANSACTION)
}

fn pending_key(fields: &[String]) -> String {
    let kept: Vec<&str> = fields.iter().enumerate().filter(|(column, _)| *column != BALANCE).map(|(_, field)| field.trim()).collect();
    json!(["ubs", "pending", kept]).to_string()
}

fn add_account_rows(parsed: &mut ParsedFile, total: Record, payments: Vec<Record>, own: &str) -> Result<(), Reject> {
    let amount = signed_amount(&total, DEBIT, CREDIT, i64::abs)?;
    let is_booked = !text_in(&total, BOOKING_DATE).is_empty();
    if let Some(balances) = parsed.balances.as_mut() {
        balances.movements += amount;
        balances.not_booked += if is_booked { 0 } else { amount };
    }
    if !is_booked {
        parsed.left_out.push(pending_key(&total.fields));
        return Ok(());
    }
    let booked = date_in(&total, BOOKING_DATE)?;
    let made = if text_in(&total, TRADE_DATE).is_empty() { booked.clone() } else { date_in(&total, TRADE_DATE)? };
    let currency = currency_in(&total, CURRENCY)?;
    let parts = payments.iter().map(|payment| amount_in(payment, INDIVIDUAL_AMOUNT).map(i64::abs)).collect::<Result<Vec<_>, _>>()?;
    let dated = |record: Record, amount: i64| account_row(record, &booked, &made, amount, &currency, own);
    if !payments.is_empty() && parts.iter().sum::<i64>() == amount.abs() {
        let sign = if amount < 0 { -1 } else { 1 };
        parsed.rows.extend(payments.into_iter().zip(parts).map(|(payment, part)| dated(payment, sign * part)));
    } else {
        let mut row = dated(total, amount);
        row.fields.extend(payments.into_iter().flat_map(|payment| payment.fields));
        parsed.rows.push(row);
    }
    Ok(())
}

fn unquoted(cell: &str) -> &str {
    let text = cell.trim();
    text.strip_prefix('"').and_then(|inner| inner.strip_suffix('"')).unwrap_or(text).trim()
}

fn is_card_number(word: &str) -> bool {
    word.bytes().any(|b| b.is_ascii_digit()) && word.bytes().all(|b| b.is_ascii_digit() || matches!(b, b'-' | b'X' | b'x' | b'*'))
}

fn is_expiry(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.len() == EXPIRY_CHARS && bytes[2] == b'/' && [0, 1, 3, 4].iter().all(|&index| bytes[index].is_ascii_digit())
}

fn without_card(text: &str) -> &str {
    let Some((number, rest)) = text.split_once(' ') else { return text };
    let rest = rest.trim_start();
    match rest.get(..EXPIRY_CHARS) {
        Some(expiry) if is_card_number(number) && is_expiry(expiry) => rest[EXPIRY_CHARS..].trim_start_matches([';', ',', ' ']).trim(),
        _ => text,
    }
}

fn reason(details: &str) -> Option<String> {
    unquoted(details).split(';').find_map(|part| {
        let (label, value) = part.split_once(':')?;
        let value = value.trim();
        (REASON_LABELS.contains(&label.trim().to_lowercase().as_str()) && value.chars().any(char::is_alphabetic)).then(|| value.to_string())
    })
}

fn title(kind: &str, details: &str) -> String {
    let kind = without_card(unquoted(kind));
    match reason(details) {
        Some(reason) if !kind.is_empty() => format!("{kind}, {reason}"),
        Some(reason) => reason,
        None => kind.to_string(),
    }
}

fn other_number(details: &str, own: &str) -> String {
    details
        .split(IBAN_LABEL)
        .skip(1)
        .filter_map(|after| normalize(after.split(';').next().unwrap_or_default().trim_end_matches('"')).ok())
        .find(|number| number != own)
        .unwrap_or_default()
}

fn account_row(record: Record, booked: &str, made: &str, amount: i64, currency: &str, own: &str) -> BankRow {
    let [name, kind, details] = DESCRIPTIONS.map(|column| record.fields[column].as_str());
    let transaction = text_in(&record, TRANSACTION);
    BankRow {
        line: record.line,
        booking_date: booked.to_string(),
        transaction_date: made.to_string(),
        amount,
        currency: currency.to_string(),
        own_number: Some(own.to_string()),
        candidates: Vec::new(),
        counterparty: unquoted(name).split(';').next().unwrap_or_default().trim().to_string(),
        counterparty_number: other_number(details, own),
        title: title(kind, details),
        reference: (!transaction.is_empty()).then(|| transaction.to_string()),
        operation: None,
        fields: record.fields,
    }
}

fn parse_card(text: &str) -> Result<ParsedFile, Reject> {
    let mut parsed = ParsedFile { numbers: Vec::new(), account_currency: None, rows: Vec::new(), left_out: Vec::new(), balances: None };
    for record in Records::new(after_lines(text, 2), 3, ';', true) {
        let record = record.map_err(|line| Reject::row("bank_row_columns", line))?;
        if record.fields.first().is_none_or(|account| account.trim().is_empty()) {
            continue;
        }
        if !is_card_row(&record.fields) {
            return Err(Reject::row("bank_row_columns", record.line));
        }
        if text_in(&record, BOOKED).is_empty() {
            let is_carried_over = text_in(&record, CARD_NUMBER).is_empty();
            if !is_carried_over {
                parsed.left_out.push(json!(["ubs", "pending", record.fields.iter().map(|field| field.trim()).collect::<Vec<_>>()]).to_string());
            }
            continue;
        }
        let row = card_row(record)?;
        let own = row.own_number.clone().unwrap_or_default();
        if !parsed.numbers.contains(&own) {
            parsed.numbers.push(own);
        }
        parsed.rows.push(row);
    }
    Ok(parsed)
}

fn shop_and_place(text: &str) -> (String, String) {
    let chars: Vec<char> = text.chars().collect();
    let fixed = chars.len() == SHOP_CHARS + PLACE_CHARS + COUNTRY_CHARS
        && chars[SHOP_CHARS + PLACE_CHARS..].iter().all(char::is_ascii_uppercase);
    if !fixed {
        return (single_spaces(text), String::new());
    }
    let part = |from: usize, to: usize| single_spaces(&chars[from..to].iter().collect::<String>());
    let place = [part(SHOP_CHARS, SHOP_CHARS + PLACE_CHARS), part(SHOP_CHARS + PLACE_CHARS, chars.len())];
    (part(0, SHOP_CHARS), single_spaces(&place.join(" ")))
}

fn card_row(record: Record) -> Result<BankRow, Reject> {
    let booked = date_in(&record, BOOKED)?;
    let made = if text_in(&record, PURCHASE_DATE).is_empty() { booked.clone() } else { date_in(&record, PURCHASE_DATE)? };
    let signed = signed_amount(&record, CARD_DEBIT, CARD_CREDIT, |value| value)?;
    let original = amount(text_in(&record, ORIGINAL_AMOUNT)).zip(parse_currency(text_in(&record, ORIGINAL_CURRENCY)));
    let (counterparty, title) = shop_and_place(&record.fields[BOOKING_TEXT]);
    Ok(BankRow {
        line: record.line,
        booking_date: booked,
        transaction_date: made,
        amount: signed,
        currency: currency_in(&record, CARD_CURRENCY)?,
        own_number: Some(ubs_card_key(text_in(&record, CARD_ACCOUNT))),
        candidates: Vec::new(),
        counterparty,
        counterparty_number: String::new(),
        title,
        reference: None,
        operation: original.map(|(value, currency)| Operation { amount: if signed < 0 { -value.abs() } else { value.abs() }, currency }),
        fields: record.fields,
    })
}

pub fn key(row: &BankRow) -> Value {
    let fields = &row.fields;
    let (booked, made, currency) = (&row.booking_date, &row.transaction_date, &row.currency);
    if is_card_row(fields) {
        let original_currency = fields[ORIGINAL_CURRENCY].trim().to_ascii_uppercase();
        return json!([
            "ubs", "card", single_spaces(&fields[CARD_NUMBER]), booked, made, without_quotes(&fields[BOOKING_TEXT]),
            amount(&fields[ORIGINAL_AMOUNT]), original_currency, row.amount, currency
        ]);
    }
    match fields[TRANSACTION].trim() {
        "" => {
            let [name, kind, details] = DESCRIPTIONS.map(|column| without_quotes(&fields[column]));
            json!(["ubs", "columns", booked, made, row.amount, currency, name, kind, details])
        }
        transaction => json!(["ubs", "account", transaction, row.amount, currency]),
    }
}

pub fn order_number(key: &str) -> Option<String> {
    let parts: Vec<Value> = serde_json::from_str(key).ok()?;
    match &parts[..] {
        [Value::String(bank), Value::String(kind), Value::String(order), ..] if bank == "ubs" && kind == "account" => Some(order.clone()),
        _ => None,
    }
}

pub fn stored_orders(conn: &Connection, numbers: &[String]) -> Res<HashMap<(String, String), i64>> {
    let mut stmt = conn
        .prepare(
            "SELECT r.account_number, json_extract(r.row_key, '$[2]'), COUNT(*)
             FROM json_each(?1) n CROSS JOIN import_rows r ON r.account_number = n.value
             WHERE r.counted = 1 AND r.bank = 'ubs' AND json_extract(r.row_key, '$[1]') = 'account'
             GROUP BY 1, 2",
        )
        .map_err(err)?;
    let numbers = serde_json::to_string(numbers).map_err(err)?;
    stmt.query_map(params![numbers], |r| Ok(((r.get(0)?, r.get(1)?), r.get(2)?))).and_then(|rows| rows.collect()).map_err(err)
}
