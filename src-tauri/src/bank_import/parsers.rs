use super::csv::{self, Record, Records};
use super::numbers::normalize;
use super::revolut;
use super::ubs::{self, Balances};
use super::values::{DateFormat, parse_amount, parse_currency, parse_date};
use super::{Bank, Reject};
use crate::property_categories::folded;

const ERSTE_COLUMNS: usize = 9;
const ERSTE_LAST_COLUMN: usize = ERSTE_COLUMNS - 1;
const ERSTE_DATE: DateFormat = DateFormat::DayFirst('-');
const ALIOR_CRITERIA: &str = "kryteria transakcji";
const ALIOR_PRODUCTS: &str = "produkty";
const ALIOR_DATE: DateFormat = DateFormat::DayFirst('-');
const ALIOR_COLUMNS: [&str; 11] = [
    "Data transakcji",
    "Data księgowania",
    "Nazwa nadawcy",
    "Nazwa odbiorcy",
    "Szczegóły transakcji",
    "Kwota operacji",
    "Waluta operacji",
    "Kwota w walucie rachunku",
    "Waluta rachunku",
    "Numer rachunku nadawcy",
    "Numer rachunku odbiorcy",
];
const PEKAO_DATE: DateFormat = DateFormat::DayFirst('.');
const PEKAO_COLUMNS: [&str; 11] = [
    "Data księgowania",
    "Data waluty",
    "Nadawca / Odbiorca",
    "Adres nadawcy / odbiorcy",
    "Rachunek źródłowy",
    "Rachunek docelowy",
    "Tytułem",
    "Kwota operacji",
    "Waluta",
    "Numer referencyjny",
    "Typ operacji",
];

#[derive(Debug, Clone, PartialEq)]
pub struct Operation {
    pub amount: i64,
    pub currency: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BankRow {
    pub line: usize,
    pub booking_date: String,
    pub transaction_date: String,
    pub amount: i64,
    pub currency: String,
    pub own_number: Option<String>,
    pub candidates: Vec<String>,
    pub counterparty: String,
    pub counterparty_number: String,
    pub title: String,
    pub reference: Option<String>,
    pub operation: Option<Operation>,
    pub fields: Vec<String>,
}

#[derive(Debug, PartialEq)]
pub struct ParsedFile {
    pub numbers: Vec<String>,
    pub account_currency: Option<String>,
    pub rows: Vec<BankRow>,
    pub left_out: Vec<String>,
    pub balances: Option<Balances>,
}

pub fn parse(bank: Bank, text: &str) -> Result<ParsedFile, Reject> {
    if text.trim().is_empty() {
        return Err(Reject::file("bank_file_empty"));
    }
    if !looks_like(bank, text) {
        return Err(match Bank::ALL.into_iter().find(|other| looks_like(*other, text)) {
            Some(other) => Reject::other_bank(other),
            None => Reject::file("bank_file_mismatch"),
        });
    }
    match bank {
        Bank::Erste => parse_erste(text),
        Bank::Alior => parse_alior(text),
        Bank::Pekao => parse_pekao(text),
        Bank::Revolut => revolut::parse(text),
        Bank::Ubs => ubs::parse(text),
    }
}

pub fn number_columns(bank: Bank, fields: &[String]) -> &'static [usize] {
    match bank {
        Bank::Ubs => ubs::number_columns(fields),
        Bank::Erste => &[4],
        Bank::Alior => &[9, 10],
        Bank::Pekao => &[4, 5],
        Bank::Revolut => &[],
    }
}

pub fn column_names(bank: Bank, fields: &[String]) -> &'static [&'static str] {
    match bank {
        Bank::Ubs => ubs::column_names(fields),
        Bank::Erste => &[],
        Bank::Alior => &ALIOR_COLUMNS,
        Bank::Pekao => &PEKAO_COLUMNS,
        Bank::Revolut => &revolut::POLISH_COLUMNS,
    }
}

fn looks_like(bank: Bank, text: &str) -> bool {
    let (first, rest) = split_first_line(text);
    match bank {
        Bank::Erste => matches!(Records::new(text, 1, ',', true).next(), Some(Ok(record)) if is_erste_header(&record)),
        Bank::Alior => {
            let (second, _) = split_first_line(rest);
            folded(first.trim_start_matches('"')).starts_with(ALIOR_CRITERIA) && alior_products(first).is_some() && has_columns(second, &ALIOR_COLUMNS)
        }
        Bank::Pekao => has_columns(first, &PEKAO_COLUMNS),
        Bank::Revolut => revolut::is_header(first),
        Bank::Ubs => ubs::looks_like(text),
    }
}

fn split_first_line(text: &str) -> (&str, &str) {
    let (line, rest) = text.split_once('\n').unwrap_or((text, ""));
    (line.strip_suffix('\r').unwrap_or(line), rest)
}

fn has_columns(line: &str, names: &[&str]) -> bool {
    let found = line.split(';').map(|cell| folded(cell.trim().trim_matches('"')));
    found.eq(names.iter().map(|name| folded(name)))
}

fn is_erste_header(record: &Record) -> bool {
    let fields = &record.fields;
    fields.len() == ERSTE_COLUMNS
        && parse_date(&fields[0], DateFormat::YearFirst).is_some()
        && parse_date(&fields[1], ERSTE_DATE).is_some()
        && parse_currency(&fields[4]).is_some()
        && fields[ERSTE_LAST_COLUMN].trim().is_empty()
}

fn date_in(record: &Record, column: usize, format: DateFormat) -> Result<String, Reject> {
    parse_date(&record.fields[column], format).ok_or_else(|| Reject::row("bank_row_date", record.line))
}

fn amount_in(record: &Record, column: usize) -> Result<i64, Reject> {
    parse_amount(&record.fields[column]).ok_or_else(|| Reject::row("bank_row_amount", record.line))
}

fn currency_in(record: &Record, column: usize) -> Result<String, Reject> {
    parse_currency(&record.fields[column]).ok_or_else(|| Reject::row("bank_row_currency", record.line))
}

fn number_from(text: &str, line: usize) -> Result<String, Reject> {
    normalize(text).map_err(|_| Reject::row("bank_row_account", line))
}

fn without_apostrophe(cell: &str) -> &str {
    let text = cell.trim();
    text.strip_prefix('\'').unwrap_or(text).trim()
}

fn own_number_in(record: &Record, column: usize) -> Result<Option<String>, Reject> {
    let cell = without_apostrophe(&record.fields[column]);
    if cell.is_empty() { Ok(None) } else { number_from(cell, record.line).map(Some) }
}

fn add_once(numbers: &mut Vec<String>, number: &str) {
    if !numbers.iter().any(|known| known == number) {
        numbers.push(number.to_string());
    }
}

fn with_own_numbers(mut numbers: Vec<String>, rows: Vec<BankRow>) -> ParsedFile {
    for number in rows.iter().filter_map(|row| row.own_number.as_deref()) {
        add_once(&mut numbers, number);
    }
    ParsedFile { numbers, account_currency: None, rows, left_out: Vec::new(), balances: None }
}

fn parse_erste(text: &str) -> Result<ParsedFile, Reject> {
    let mut records = csv::read_quoted(text, ',', ERSTE_COLUMNS)?.into_iter();
    let header = records.next().ok_or_else(|| Reject::file("bank_file_empty"))?;
    let own = number_from(&header.fields[2], header.line)?;
    let currency = currency_in(&header, 4)?;
    let rows = records.map(|record| erste_row(record, &own, &currency)).collect::<Result<_, _>>()?;
    Ok(ParsedFile { numbers: vec![own], account_currency: Some(currency), rows, left_out: Vec::new(), balances: None })
}

fn erste_row(record: Record, own: &str, currency: &str) -> Result<BankRow, Reject> {
    if !record.fields[ERSTE_LAST_COLUMN].trim().is_empty() {
        return Err(Reject::row("bank_row_columns", record.line));
    }
    Ok(BankRow {
        line: record.line,
        booking_date: date_in(&record, 0, ERSTE_DATE)?,
        transaction_date: date_in(&record, 1, ERSTE_DATE)?,
        amount: amount_in(&record, 5)?,
        currency: currency.to_string(),
        own_number: Some(own.to_string()),
        candidates: Vec::new(),
        counterparty: record.fields[3].clone(),
        counterparty_number: record.fields[4].clone(),
        title: record.fields[2].clone(),
        reference: None,
        operation: None,
        fields: record.fields,
    })
}

fn alior_products(criteria: &str) -> Option<&str> {
    criteria.split(';').find_map(|part| {
        let (name, products) = part.split_once(':')?;
        (folded(name.trim().trim_matches('"')) == ALIOR_PRODUCTS).then_some(products)
    })
}

fn alior_product_numbers(criteria: &str) -> Result<Vec<String>, Reject> {
    let mut numbers = Vec::new();
    for product in alior_products(criteria).unwrap_or_default().split(',') {
        let product = product.trim().trim_matches('"');
        if !product.is_empty() && !product.contains('*') {
            add_once(&mut numbers, &number_from(product, 1)?);
        }
    }
    Ok(numbers)
}

fn parse_alior(text: &str) -> Result<ParsedFile, Reject> {
    let (criteria, rest) = split_first_line(text);
    let (_, table) = split_first_line(rest);
    let products = alior_product_numbers(criteria)?;
    let records = csv::read_with_optional_quotes(table, 3, ';', ALIOR_COLUMNS.len())?;
    let rows = records.into_iter().map(|record| alior_row(record, &products)).collect::<Result<_, _>>()?;
    Ok(with_own_numbers(products, rows))
}

fn alior_row(record: Record, products: &[String]) -> Result<BankRow, Reject> {
    let amount = amount_in(&record, 7)?;
    let outgoing = amount < 0;
    let (own_column, other_column) = if outgoing { (9, 10) } else { (10, 9) };
    let own_number = if amount == 0 { None } else { own_number_in(&record, own_column)? };
    let candidates = if amount == 0 || own_number.is_some() { Vec::new() } else { products.to_vec() };
    if amount != 0 && own_number.is_none() && candidates.is_empty() {
        return Err(Reject::row("bank_row_no_account", record.line));
    }
    Ok(BankRow {
        line: record.line,
        booking_date: date_in(&record, 1, ALIOR_DATE)?,
        transaction_date: date_in(&record, 0, ALIOR_DATE)?,
        amount,
        currency: currency_in(&record, 8)?,
        own_number,
        candidates,
        counterparty: record.fields[if outgoing { 3 } else { 2 }].clone(),
        counterparty_number: record.fields[other_column].clone(),
        title: record.fields[4].clone(),
        reference: None,
        operation: Some(Operation { amount: amount_in(&record, 5)?, currency: currency_in(&record, 6)? }),
        fields: record.fields,
    })
}

fn parse_pekao(text: &str) -> Result<ParsedFile, Reject> {
    let (_, table) = split_first_line(text);
    let records = csv::read_with_optional_quotes(table, 2, ';', PEKAO_COLUMNS.len())?;
    let rows = records.into_iter().map(pekao_row).collect::<Result<_, _>>()?;
    Ok(with_own_numbers(Vec::new(), rows))
}

fn pekao_row(record: Record) -> Result<BankRow, Reject> {
    let amount = amount_in(&record, 7)?;
    let (own_column, other_column) = if amount < 0 { (4, 5) } else { (5, 4) };
    let own_number = if amount == 0 { None } else { own_number_in(&record, own_column)? };
    if amount != 0 && own_number.is_none() {
        return Err(Reject::row("bank_row_no_account", record.line));
    }
    let reference = without_apostrophe(&record.fields[9]);
    Ok(BankRow {
        line: record.line,
        booking_date: date_in(&record, 0, PEKAO_DATE)?,
        transaction_date: date_in(&record, 1, PEKAO_DATE)?,
        amount,
        currency: currency_in(&record, 8)?,
        own_number,
        candidates: Vec::new(),
        counterparty: record.fields[2].clone(),
        counterparty_number: record.fields[other_column].clone(),
        title: record.fields[6].clone(),
        reference: (!reference.is_empty()).then(|| reference.to_string()),
        operation: None,
        fields: record.fields,
    })
}
