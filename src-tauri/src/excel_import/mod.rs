mod budget;
pub mod commands;
mod fields;
mod layout;
mod names;
mod package;
mod plan;
mod reader;
mod rates;
mod report;
mod save;
mod setup;
mod values;
mod workbook;
mod xml;

#[cfg(test)]
mod tests;

pub use values::{date_from_serial, to_minor_units};

use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

pub type Code = &'static str;

pub const UNREADABLE: Code = "excel_unreadable";
pub const NOT_BUDGET: Code = "excel_not_budget";
pub const ENCRYPTED: Code = "excel_encrypted";
pub const TOO_LARGE: Code = "excel_too_large";
pub const DAMAGED: Code = "excel_damaged";
pub const NO_VALUES: Code = "excel_no_values";
pub const NO_BASE_CURRENCY: Code = "excel_no_base_currency";
pub const INVALID_CURRENCY: Code = "excel_invalid_currency";
pub const REPEATED_ACCOUNT: Code = "excel_repeated_account";
pub const MISSING_RATE: Code = "excel_missing_rate";
pub const NOT_SAVED: Code = "excel_not_saved";

pub const REPORT_KEY: &str = "excel_import_report";

#[derive(Clone, Copy)]
struct Limits {
    file_bytes: usize,
    entries: usize,
    unpacked_bytes: u64,
    setup_tags: usize,
    style_text_bytes: usize,
    sheets: usize,
    sheet_rows: u32,
    sheet_columns: u32,
    sheet_cells: usize,
    total_cells: usize,
    tables: usize,
    table_rows: u32,
    table_columns: u32,
    total_table_cells: u64,
    text_bytes: usize,
}

const MEGABYTE: usize = 1024 * 1024;

const LIMITS: Limits = Limits {
    file_bytes: 20 * MEGABYTE,
    entries: 2_000,
    unpacked_bytes: 64 * MEGABYTE as u64,
    setup_tags: 300_000,
    style_text_bytes: 32 * MEGABYTE,
    sheets: 200,
    sheet_rows: 1_048_576,
    sheet_columns: 16_384,
    sheet_cells: 500_000,
    total_cells: 2_000_000,
    tables: 500,
    table_rows: 20_000,
    table_columns: 100,
    total_table_cells: 500_000,
    text_bytes: 20 * MEGABYTE,
};

#[derive(Clone, Debug, PartialEq)]
pub struct Workbook {
    pub uses_1904_dates: bool,
    pub sheets: Vec<Sheet>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sheet {
    pub name: String,
    pub tables: Vec<Table>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    pub name: String,
    pub header: Option<Row>,
    pub rows: Vec<Row>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub number: u32,
    pub cells: Vec<Cell>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Cell {
    Empty,
    Text(String),
    Number(f64),
    Date(String),
    UnreadableDate,
    Boolean(bool),
    Error,
    FormulaWithoutValue,
}

pub fn read_file(path: &Path) -> Result<Vec<u8>, Code> {
    File::open(path).and_then(|file| read_at_most(file, LIMITS.file_bytes)).map_err(|_| UNREADABLE)?.ok_or(TOO_LARGE)
}

fn read_at_most(reader: impl Read, limit: usize) -> io::Result<Option<Vec<u8>>> {
    let mut bytes = Vec::new();
    reader.take(limit as u64 + 1).read_to_end(&mut bytes)?;
    Ok((bytes.len() <= limit).then_some(bytes))
}

pub fn read_workbook(bytes: &[u8]) -> Result<Workbook, Code> {
    workbook::read(bytes, &LIMITS)
}

fn error_at(code: Code, rows: &[u32], sheet: &str) -> String {
    let rows: String = rows.iter().map(|row| format!("{row}|")).collect();
    format!("{code}|{rows}{}", fields::single_line(sheet))
}
