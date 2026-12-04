use super::{Cell, date_from_serial, to_minor_units};
use crate::assets::valid_date;

pub const FIRST_DATE: &str = "2000-01-01";
pub const MAX_AMOUNT: i64 = 999_999_999_999_999;
const MAX_RATE: f64 = 999_999_999.999_999;

#[derive(Clone, Debug, PartialEq)]
pub enum Field<T> {
    Empty,
    Value(T),
    Unreadable,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Amount {
    Empty,
    Value(i64),
    TooLarge,
    Unreadable,
}

pub fn is_blank(cell: &Cell) -> bool {
    match cell {
        Cell::Empty => true,
        Cell::Text(text) => text.trim().is_empty(),
        _ => false,
    }
}

pub fn text(cell: &Cell) -> Field<String> {
    match cell {
        _ if is_blank(cell) => Field::Empty,
        Cell::Text(text) => Field::Value(text.trim().to_string()),
        Cell::Number(number) => Field::Value(number.to_string()),
        Cell::Date(date) => Field::Value(date.clone()),
        _ => Field::Unreadable,
    }
}

pub fn amount(cell: &Cell) -> Amount {
    match cell {
        _ if is_blank(cell) => Amount::Empty,
        Cell::Number(number) => {
            to_minor_units(*number).filter(|units| (-MAX_AMOUNT..=MAX_AMOUNT).contains(units)).map_or(Amount::TooLarge, Amount::Value)
        }
        _ => Amount::Unreadable,
    }
}

pub fn date(cell: &Cell, uses_1904_dates: bool) -> Field<String> {
    let date = match cell {
        _ if is_blank(cell) => return Field::Empty,
        Cell::Date(date) => Some(date.clone()).filter(|date| valid_date(date)),
        Cell::Number(serial) => date_from_serial(*serial, uses_1904_dates),
        _ => None,
    };
    date.map_or(Field::Unreadable, Field::Value)
}

pub fn rate(cell: &Cell) -> Option<f64> {
    match cell {
        Cell::Number(rate) if *rate > 0.0 && *rate <= MAX_RATE => Some(*rate),
        _ => None,
    }
}

pub fn key(name: &str) -> String {
    name.trim().to_lowercase()
}

pub fn single_line(text: &str) -> String {
    let can_change_lines = |c: char| c.is_control() || matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
    text.replace(can_change_lines, " ").split_whitespace().collect::<Vec<_>>().join(" ")
}
