use super::layout::{self, Area, Position, SheetLayout, TableLayout};
use super::package::Package;
use super::values::{date_from_iso, date_from_serial};
use super::{Cell, Code, DAMAGED, Limits, Row, Sheet, TOO_LARGE, Table, Workbook};
use calamine::{DataRef, Reader, Xlsx, XlsxError};
use std::collections::HashMap;
use std::io::Cursor;

pub fn read(bytes: &[u8], limits: &Limits) -> Result<Workbook, Code> {
    let layouts = layout::read(&mut Package::open(bytes, limits)?, limits)?;
    let mut source = Xlsx::new(Cursor::new(bytes)).map_err(|_| DAMAGED)?;
    if !source.sheet_names().iter().eq(layouts.iter().map(|layout| &layout.name)) {
        return Err(DAMAGED);
    }
    let mut text_left = limits.text_bytes;
    let sheets = layouts
        .into_iter()
        .map(|layout| read_sheet(&mut source, layout, &mut text_left))
        .collect::<Result<_, _>>()?;
    Ok(Workbook { uses_1904_dates: source.has_1904_epoch(), sheets })
}

fn read_sheet(
    source: &mut Xlsx<Cursor<&[u8]>>,
    layout: SheetLayout,
    text_left: &mut usize,
) -> Result<Sheet, Code> {
    if layout.tables.is_empty() {
        return Ok(Sheet { name: layout.name, tables: Vec::new() });
    }
    let mut cells = read_cells(source, &layout, text_left)?;
    let tables = layout.tables.into_iter().map(|table| build_table(table, &mut cells)).collect();
    Ok(Sheet { name: layout.name, tables })
}

fn read_cells(
    source: &mut Xlsx<Cursor<&[u8]>>,
    layout: &SheetLayout,
    text_left: &mut usize,
) -> Result<HashMap<Position, Cell>, Code> {
    let uses_1904_dates = source.has_1904_epoch();
    let mut reader = source.worksheet_cells_reader(&layout.name).map_err(|_| DAMAGED)?;
    let mut cells = HashMap::new();
    loop {
        let record = match reader.next_cell_with_formula_metadata() {
            Ok(Some(record)) => record,
            Ok(None) => break,
            Err(XlsxError::CellError(_)) => continue,
            Err(_) => return Err(DAMAGED),
        };
        if !layout.tables.iter().any(|table| table.area.contains(record.pos)) {
            continue;
        }
        let text_bytes = match &record.value {
            DataRef::String(text) => text.len(),
            DataRef::SharedString(text) => text.len(),
            _ => 0,
        };
        *text_left = text_left.checked_sub(text_bytes).ok_or(TOO_LARGE)?;
        let cell = to_cell(record.value, record.formula.is_some(), uses_1904_dates);
        if cells.insert(record.pos, cell).is_some() {
            return Err(DAMAGED);
        }
    }
    for position in &layout.error_cells {
        cells.entry(*position).or_insert(Cell::Error);
    }
    Ok(cells)
}

fn to_cell(value: DataRef, has_formula: bool, uses_1904_dates: bool) -> Cell {
    match value {
        DataRef::Empty if has_formula => Cell::FormulaWithoutValue,
        DataRef::Empty => Cell::Empty,
        DataRef::String(text) | DataRef::DurationIso(text) => Cell::Text(text),
        DataRef::SharedString(text) => Cell::Text(text.to_string()),
        DataRef::Int(number) => Cell::Number(number as f64),
        DataRef::Float(number) => number_cell(number),
        DataRef::DateTime(date) if date.is_duration() => number_cell(date.as_f64()),
        DataRef::DateTime(date) => date_cell(date_from_serial(date.as_f64(), uses_1904_dates)),
        DataRef::DateTimeIso(text) => date_cell(date_from_iso(&text)),
        DataRef::Bool(value) => Cell::Boolean(value),
        DataRef::Error(_) => Cell::Error,
    }
}

fn number_cell(number: f64) -> Cell {
    if number.is_finite() { Cell::Number(number) } else { Cell::Error }
}

fn date_cell(date: Option<String>) -> Cell {
    date.map_or(Cell::UnreadableDate, Cell::Date)
}

fn build_table(layout: TableLayout, cells: &mut HashMap<Position, Cell>) -> Table {
    let area = layout.area;
    Table {
        name: layout.name,
        header: layout.has_header.then(|| build_row(area, area.first.0, cells)),
        rows: layout.data_rows.map(|row| build_row(area, row, cells)).collect(),
    }
}

fn build_row(area: Area, row: u32, cells: &mut HashMap<Position, Cell>) -> Row {
    let columns = area.first.1..=area.last.1;
    Row { number: row + 1, cells: columns.map(|column| cells.remove(&(row, column)).unwrap_or(Cell::Empty)).collect() }
}
