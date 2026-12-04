mod builder;
mod cells;
mod commands;
mod excel_features;
mod limits;
mod package;
mod planning;
mod profile;
mod random;
mod reading;
mod reports;
mod row_rates;
mod safety;
mod sample;
mod tables;

use super::*;
use builder::*;

const CODES: [Code; 5] = [UNREADABLE, NOT_BUDGET, ENCRYPTED, TOO_LARGE, DAMAGED];

fn read(parts: &Parts) -> Result<Workbook, Code> {
    workbook::read(&parts.zip(), &LIMITS)
}

fn single_table(reference: &str, attributes: &str, columns: &[&str], rows: &str) -> Parts {
    Parts::of(&[TestSheet::new("Sheet A", rows, &[table("TableA", reference, attributes, columns)])])
}

fn simple() -> Parts {
    let rows = row(1, &text("A1", "Column 1")) + &row(2, &number("A2", "12.5"));
    single_table("A1:A2", "", &["Column 1"], &rows)
}

fn first_table(workbook: &Workbook) -> &Table {
    &workbook.sheets[0].tables[0]
}

fn positions(bytes: &[u8], pattern: &[u8]) -> Vec<usize> {
    bytes.windows(pattern.len()).enumerate().filter(|(_, window)| *window == pattern).map(|(position, _)| position).collect()
}
