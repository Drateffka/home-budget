use super::package::Package;
use super::xml::{self, Tag};
use super::{Code, DAMAGED, Limits, NOT_BUDGET, TOO_LARGE};
use std::collections::HashSet;
use std::ops::Range;

const SETUP_PARTS: [&str; 3] = ["sharedStrings.xml", "styles.xml", "theme/theme1.xml"];
const MAX_FORMAT_BRACKETS: usize = u8::MAX as usize;
const MAX_COLUMN_LETTERS: usize = 3;
const MAX_ROW_DIGITS: usize = 7;

pub type Position = (u32, u32);

pub struct SheetLayout {
    pub name: String,
    pub tables: Vec<TableLayout>,
    pub error_cells: Vec<Position>,
}

pub struct TableLayout {
    pub name: String,
    pub area: Area,
    pub has_header: bool,
    pub data_rows: Range<u32>,
}

#[derive(Clone, Copy)]
pub struct Area {
    pub first: Position,
    pub last: Position,
}

impl Area {
    pub fn contains(&self, (row, column): Position) -> bool {
        (self.first.0..=self.last.0).contains(&row) && (self.first.1..=self.last.1).contains(&column)
    }

    fn overlaps(&self, other: &Area) -> bool {
        self.first.0 <= other.last.0
            && other.first.0 <= self.last.0
            && self.first.1 <= other.last.1
            && other.first.1 <= self.last.1
    }

    fn rows(&self) -> u32 {
        self.last.0 - self.first.0 + 1
    }

    fn columns(&self) -> u32 {
        self.last.1 - self.first.1 + 1
    }
}

struct Relationship<'a> {
    id: &'a str,
    kind: &'a str,
    target: &'a str,
}

struct SheetEntry<'a> {
    name: String,
    relationship: &'a str,
}

struct LayoutReader<'p, 'b> {
    package: &'p mut Package<'b>,
    limits: &'p Limits,
    used_parts: HashSet<String>,
    tables: usize,
    table_cells: u64,
    cells: usize,
}

pub fn read(package: &mut Package, limits: &Limits) -> Result<Vec<SheetLayout>, Code> {
    LayoutReader { package, limits, used_parts: HashSet::new(), tables: 0, table_cells: 0, cells: 0 }.sheets()
}

impl LayoutReader<'_, '_> {
    fn sheets(&mut self) -> Result<Vec<SheetLayout>, Code> {
        let package_links = self.package.text("_rels/.rels")?.ok_or(NOT_BUDGET)?;
        let workbook_path = workbook_path(&package_links, self.limits)?;
        let (folder, file) = split_path(&workbook_path);
        let workbook = self.package.text(&workbook_path)?.ok_or(NOT_BUDGET)?;
        let entries = sheet_entries(&workbook, self.limits)?;
        for part in SETUP_PARTS {
            if let Some(text) = self.package.text(&format!("{folder}{part}"))? {
                check_setup_part(&text, self.limits)?;
            }
        }
        let links = self.package.text(&format!("{folder}_rels/{file}.rels"))?.ok_or(DAMAGED)?;
        let links = relationships(&links, self.limits)?;
        entries.into_iter().map(|entry| self.sheet(entry, folder, &links)).collect()
    }

    fn sheet(&mut self, entry: SheetEntry, folder: &str, links: &[Relationship]) -> Result<SheetLayout, Code> {
        let link = only(links.iter().filter(|link| link.id == entry.relationship), DAMAGED)?;
        let mut sheet = SheetLayout { name: entry.name, tables: Vec::new(), error_cells: Vec::new() };
        if !link.kind.ends_with("/worksheet") {
            return Ok(sheet);
        }
        let path = link.target.strip_prefix('/').map_or_else(|| format!("{folder}{}", link.target), String::from);
        self.use_part_once(&path)?;
        sheet.tables = self.tables(&path)?;
        if !sheet.tables.is_empty() {
            let text = self.package.text(&path)?.ok_or(DAMAGED)?;
            sheet.error_cells = self.check_cells(&text, &sheet.tables)?;
        }
        Ok(sheet)
    }

    fn use_part_once(&mut self, path: &str) -> Result<(), Code> {
        if self.used_parts.insert(path.to_ascii_lowercase()) { Ok(()) } else { Err(DAMAGED) }
    }

    fn tables(&mut self, sheet_path: &str) -> Result<Vec<TableLayout>, Code> {
        let (folder, file) = split_path(sheet_path);
        let Some(links) = self.package.text(&format!("{folder}_rels/{file}.rels"))? else { return Ok(Vec::new()) };
        let mut tables: Vec<TableLayout> = Vec::new();
        for link in relationships(&links, self.limits)? {
            if !link.kind.ends_with("/relationships/table") {
                continue;
            }
            self.tables += 1;
            if self.tables > self.limits.tables {
                return Err(TOO_LARGE);
            }
            let path = resolve(folder, &xml::decode(link.target)?)?;
            self.use_part_once(&path)?;
            let table = table_layout(&self.package.text(&path)?.ok_or(DAMAGED)?, self.limits)?;
            self.table_cells += u64::from(table.area.rows()) * u64::from(table.area.columns());
            if self.table_cells > self.limits.total_table_cells {
                return Err(TOO_LARGE);
            }
            if tables.iter().any(|other| other.area.overlaps(&table.area)) {
                return Err(DAMAGED);
            }
            tables.push(table);
        }
        Ok(tables)
    }

    fn check_cells(&mut self, text: &str, tables: &[TableLayout]) -> Result<Vec<Position>, Code> {
        let limits = self.limits;
        let mut error_cells = Vec::new();
        let mut sheet_cells = 0;
        xml::scan(text, |tag| {
            match tag.name {
                "dimension" | "f" => {
                    if let Some(reference) = tag.attribute("ref")? {
                        parse_area(reference, limits)?;
                    }
                }
                "row" => {
                    if let Some(number) = tag.attribute("r")? {
                        check_position((parse_row(number)?, 0), limits)?;
                    }
                }
                "c" => {
                    sheet_cells += 1;
                    self.cells += 1;
                    if sheet_cells > limits.sheet_cells || self.cells > limits.total_cells {
                        return Err(TOO_LARGE);
                    }
                    let position = parse_position(tag.attribute("r")?.ok_or(DAMAGED)?)?;
                    check_position(position, limits)?;
                    if tag.attribute("t")? == Some("e") && tables.iter().any(|table| table.area.contains(position)) {
                        error_cells.push(position);
                    }
                }
                _ => {}
            }
            Ok(())
        })?;
        Ok(error_cells)
    }
}

fn only<T>(mut items: impl Iterator<Item = T>, missing: Code) -> Result<T, Code> {
    let item = items.next().ok_or(missing)?;
    if items.next().is_some() { Err(DAMAGED) } else { Ok(item) }
}

fn scan_setup<'a>(
    text: &'a str,
    limits: &Limits,
    mut on_start: impl FnMut(Tag<'a>) -> Result<(), Code>,
) -> Result<(), Code> {
    let mut tags = 0;
    xml::scan(text, |tag| {
        tags += 1;
        if tags > limits.setup_tags { Err(TOO_LARGE) } else { on_start(tag) }
    })
}

fn relationships<'a>(text: &'a str, limits: &Limits) -> Result<Vec<Relationship<'a>>, Code> {
    let mut links = Vec::new();
    scan_setup(text, limits, |tag| {
        if tag.name == "Relationship" {
            links.push(Relationship {
                id: tag.attribute("Id")?.unwrap_or_default(),
                kind: tag.attribute("Type")?.unwrap_or_default(),
                target: tag.attribute("Target")?.unwrap_or_default(),
            });
        }
        Ok(())
    })?;
    Ok(links)
}

fn workbook_path(package_links: &str, limits: &Limits) -> Result<String, Code> {
    let links = relationships(package_links, limits)?;
    let link = only(links.iter().filter(|link| link.kind.ends_with("/relationships/officeDocument")), NOT_BUDGET)?;
    let path = xml::decode(link.target)?;
    if !path.to_ascii_lowercase().ends_with(".xml") {
        return Err(NOT_BUDGET);
    }
    Ok(path.strip_prefix('/').map(String::from).unwrap_or(path))
}

fn sheet_entries<'a>(workbook: &'a str, limits: &Limits) -> Result<Vec<SheetEntry<'a>>, Code> {
    let mut entries = Vec::new();
    let mut names = HashSet::new();
    let mut is_first_tag = true;
    scan_setup(workbook, limits, |tag| {
        if std::mem::take(&mut is_first_tag) && tag.name != "workbook" {
            return Err(NOT_BUDGET);
        }
        if tag.name == "sheet" {
            let name = xml::decode(tag.attribute("name")?.ok_or(DAMAGED)?)?;
            if !names.insert(name.clone()) {
                return Err(DAMAGED);
            }
            entries.push(SheetEntry { name, relationship: tag.attribute_with_any_prefix("id")?.ok_or(DAMAGED)? });
            if entries.len() > limits.sheets {
                return Err(TOO_LARGE);
            }
        }
        Ok(())
    })?;
    if entries.is_empty() { Err(NOT_BUDGET) } else { Ok(entries) }
}

fn check_setup_part(text: &str, limits: &Limits) -> Result<(), Code> {
    let mut cell_formats = 0;
    let mut longest_copied_text = 0;
    scan_setup(text, limits, |tag| {
        if tag.name == "numFmt" {
            let format = xml::decode(tag.attribute("formatCode")?.unwrap_or_default())?;
            if format.matches('[').count() > MAX_FORMAT_BRACKETS {
                return Err(DAMAGED);
            }
        }
        match tag.name {
            "sst" => {
                let declared = tag.attribute("uniqueCount")?.unwrap_or("0");
                if declared.parse::<usize>().map_err(|_| DAMAGED)? > limits.setup_tags {
                    return Err(TOO_LARGE);
                }
            }
            "xf" => cell_formats += 1,
            "name" | "numFmt" => longest_copied_text = longest_copied_text.max(tag.attributes.len()),
            _ => {}
        }
        Ok(())
    })?;
    if cell_formats * longest_copied_text > limits.style_text_bytes { Err(TOO_LARGE) } else { Ok(()) }
}

fn table_layout(text: &str, limits: &Limits) -> Result<TableLayout, Code> {
    let mut tables = Vec::new();
    let mut columns = 0;
    scan_setup(text, limits, |tag| {
        match tag.name {
            "table" if tables.is_empty() || tag.attribute("ref")?.is_some() => tables.push(table_definition(tag, limits)?),
            "tableColumn" => columns += 1,
            _ => {}
        }
        Ok(())
    })?;
    let table = only(tables.into_iter(), DAMAGED)?;
    if table.area.columns() == columns { Ok(table) } else { Err(DAMAGED) }
}

fn table_definition(tag: Tag, limits: &Limits) -> Result<TableLayout, Code> {
    let area = parse_area(tag.attribute("ref")?.ok_or(DAMAGED)?, limits)?;
    if area.rows() > limits.table_rows || area.columns() > limits.table_columns {
        return Err(TOO_LARGE);
    }
    let header_rows = parse_row_count(tag.attribute("headerRowCount")?.unwrap_or("1"))?;
    let totals_rows = parse_row_count(tag.attribute("totalsRowCount")?.unwrap_or("0"))?;
    if header_rows + totals_rows > area.rows() {
        return Err(DAMAGED);
    }
    Ok(TableLayout {
        name: xml::decode(tag.attribute("displayName")?.ok_or(DAMAGED)?)?,
        area,
        has_header: header_rows == 1,
        data_rows: area.first.0 + header_rows..area.last.0 + 1 - totals_rows,
    })
}

fn parse_row_count(value: &str) -> Result<u32, Code> {
    match value {
        "0" => Ok(0),
        "1" => Ok(1),
        _ => Err(DAMAGED),
    }
}

fn parse_area(reference: &str, limits: &Limits) -> Result<Area, Code> {
    let (first, last) = reference.split_once(':').unwrap_or((reference, reference));
    let area = Area { first: parse_position(first)?, last: parse_position(last)? };
    if area.first.0 > area.last.0 || area.first.1 > area.last.1 {
        return Err(DAMAGED);
    }
    check_position(area.last, limits)?;
    Ok(area)
}

fn check_position((row, column): Position, limits: &Limits) -> Result<(), Code> {
    if row < limits.sheet_rows && column < limits.sheet_columns { Ok(()) } else { Err(TOO_LARGE) }
}

fn parse_position(reference: &str) -> Result<Position, Code> {
    let letters = reference.bytes().take_while(u8::is_ascii_alphabetic).count();
    if !(1..=MAX_COLUMN_LETTERS).contains(&letters) {
        return Err(DAMAGED);
    }
    let (column, row) = reference.split_at(letters);
    let column = column.bytes().fold(0, |number, letter| number * 26 + u32::from(letter.to_ascii_uppercase() - b'A') + 1);
    Ok((parse_row(row)?, column - 1))
}

fn parse_row(number: &str) -> Result<u32, Code> {
    if number.len() > MAX_ROW_DIGITS || !number.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(DAMAGED);
    }
    number.parse::<u32>().ok().and_then(|number| number.checked_sub(1)).ok_or(DAMAGED)
}

fn split_path(path: &str) -> (&str, &str) {
    path.split_at(path.rfind('/').map_or(0, |slash| slash + 1))
}

fn resolve(folder: &str, target: &str) -> Result<String, Code> {
    let mut segments = Vec::new();
    if !target.starts_with('/') {
        segments.extend(folder.split('/').filter(|segment| !segment.is_empty()));
    }
    for segment in target.split('/') {
        match segment {
            "" | "." => {}
            ".." => {
                segments.pop().ok_or(DAMAGED)?;
            }
            _ => segments.push(segment),
        }
    }
    Ok(segments.join("/"))
}
