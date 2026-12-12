use std::io::{Seek, Write};
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

pub const PLAIN: u32 = 0;
pub const BOLD: u32 = 1;
pub const HEADER: u32 = 2;
pub const AMOUNT: u32 = 3;
pub const BOLD_AMOUNT: u32 = 4;
pub const DATE: u32 = 5;
pub const PERCENT: u32 = 6;
pub const DECIMAL: u32 = 7;
pub const WHOLE: u32 = 8;
pub const RATE: u32 = 9;
pub const ONE_DECIMAL: u32 = 10;

const EXCEL_EPOCH_OFFSET: i64 = 25569;

#[derive(Debug, Clone, PartialEq)]
pub enum Cell {
    Empty,
    Text(String, u32),
    Number(f64, u32),
}

pub fn text(value: impl Into<String>) -> Cell {
    Cell::Text(value.into(), PLAIN)
}

pub fn bold(value: impl Into<String>) -> Cell {
    Cell::Text(value.into(), BOLD)
}

pub fn header(value: impl Into<String>) -> Cell {
    Cell::Text(value.into(), HEADER)
}

pub fn amount(minor: i64) -> Cell {
    Cell::Number(minor as f64 / 100.0, AMOUNT)
}

pub fn bold_amount(minor: i64) -> Cell {
    Cell::Number(minor as f64 / 100.0, BOLD_AMOUNT)
}

pub fn date(iso: &str) -> Cell {
    Cell::Number((crate::dates::day_number(iso) + EXCEL_EPOCH_OFFSET) as f64, DATE)
}

pub fn number(value: Option<f64>, style: u32) -> Cell {
    match value {
        Some(v) if v.is_finite() => Cell::Number(v, style),
        _ => Cell::Empty,
    }
}

pub struct Sheet {
    pub name: String,
    pub widths: Vec<f64>,
    pub rows: Vec<Vec<Cell>>,
    pub table: bool,
}

fn column_name(index: usize) -> String {
    let mut n = index + 1;
    let mut name = String::new();
    while n > 0 {
        let rest = (n - 1) % 26;
        name.insert(0, (b'A' + rest as u8) as char);
        n = (n - 1) / 26;
    }
    name
}

fn escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\t' | '\n' | '\r' => out.push(c),
            c if (c as u32) < 0x20 => {}
            c => out.push(c),
        }
    }
    out
}

fn cell_xml(reference: &str, cell: &Cell) -> String {
    match cell {
        Cell::Empty => String::new(),
        Cell::Text(value, style) => {
            format!("<c r=\"{reference}\" s=\"{style}\" t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>", escape(value))
        }
        Cell::Number(value, style) => format!("<c r=\"{reference}\" s=\"{style}\" t=\"n\"><v>{value}</v></c>"),
    }
}

pub fn sheet_xml(sheet: &Sheet) -> String {
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\">",
    );
    if sheet.table {
        out.push_str("<sheetViews><sheetView workbookViewId=\"0\"><pane ySplit=\"1\" topLeftCell=\"A2\" activePane=\"bottomLeft\" state=\"frozen\"/></sheetView></sheetViews>");
    }
    if !sheet.widths.is_empty() {
        out.push_str("<cols>");
        for (i, width) in sheet.widths.iter().enumerate() {
            out.push_str(&format!("<col min=\"{0}\" max=\"{0}\" width=\"{width}\" customWidth=\"1\"/>", i + 1));
        }
        out.push_str("</cols>");
    }
    out.push_str("<sheetData>");
    for (r, row) in sheet.rows.iter().enumerate() {
        out.push_str(&format!("<row r=\"{}\">", r + 1));
        for (c, cell) in row.iter().enumerate() {
            out.push_str(&cell_xml(&format!("{}{}", column_name(c), r + 1), cell));
        }
        out.push_str("</row>");
    }
    out.push_str("</sheetData>");
    if let Some(range) = filter_range(sheet) {
        out.push_str(&format!("<autoFilter ref=\"{range}\"/>"));
    }
    out.push_str("</worksheet>");
    out
}

fn filter_range(sheet: &Sheet) -> Option<String> {
    let columns = sheet.rows.first().map(Vec::len).filter(|n| sheet.table && *n > 0)?;
    Some(format!("A1:{}{}", column_name(columns - 1), sheet.rows.len()))
}

const STYLES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
<numFmts count="3"><numFmt numFmtId="164" formatCode="dd.mm.yyyy"/><numFmt numFmtId="165" formatCode="0.0000"/><numFmt numFmtId="166" formatCode="0.0"/></numFmts>
<fonts count="2"><font><sz val="11"/><name val="Calibri"/></font><font><b/><sz val="11"/><name val="Calibri"/></font></fonts>
<fills count="3"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill><fill><patternFill patternType="solid"><fgColor rgb="FFE8F0EA"/><bgColor indexed="64"/></patternFill></fill></fills>
<borders count="1"><border><left/><right/><top/><bottom/><diagonal/></border></borders>
<cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs>
<cellXfs count="11">
<xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/>
<xf numFmtId="0" fontId="1" fillId="0" borderId="0" xfId="0" applyFont="1"/>
<xf numFmtId="0" fontId="1" fillId="2" borderId="0" xfId="0" applyFont="1" applyFill="1"/>
<xf numFmtId="4" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/>
<xf numFmtId="4" fontId="1" fillId="0" borderId="0" xfId="0" applyNumberFormat="1" applyFont="1"/>
<xf numFmtId="164" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/>
<xf numFmtId="9" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/>
<xf numFmtId="2" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/>
<xf numFmtId="1" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/>
<xf numFmtId="165" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/>
<xf numFmtId="166" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/>
</cellXfs>
<cellStyles count="1"><cellStyle name="Normal" xfId="0" builtinId="0"/></cellStyles>
</styleSheet>"#;

fn content_types(count: usize) -> String {
    let sheets: String = (1..=count)
        .map(|i| format!("<Override PartName=\"/xl/worksheets/sheet{i}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/>"))
        .collect();
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
<Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
<Default Extension=\"xml\" ContentType=\"application/xml\"/>\
<Override PartName=\"/xl/workbook.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/>\
<Override PartName=\"/xl/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml\"/>{sheets}</Types>"
    )
}

const ROOT_RELS: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
<Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"xl/workbook.xml\"/></Relationships>";

fn workbook(sheets: &[Sheet]) -> String {
    let list: String = sheets
        .iter()
        .enumerate()
        .map(|(i, s)| format!("<sheet name=\"{}\" sheetId=\"{}\" r:id=\"rId{}\"/>", escape(&s.name), i + 1, i + 1))
        .collect();
    let names: String = sheets
        .iter()
        .enumerate()
        .filter_map(|(i, s)| {
            filter_range(s).map(|range| {
                let (first, last) = range.split_once(':').unwrap_or((&range, &range));
                let absolute = |r: &str| {
                    let split = r.find(|c: char| c.is_ascii_digit()).unwrap_or(r.len());
                    format!("${}${}", &r[..split], &r[split..])
                };
                format!(
                    "<definedName name=\"_xlnm._FilterDatabase\" localSheetId=\"{i}\" hidden=\"1\">'{}'!{}:{}</definedName>",
                    escape(&s.name.replace('\'', "''")),
                    absolute(first),
                    absolute(last)
                )
            })
        })
        .collect();
    let defined = if names.is_empty() { String::new() } else { format!("<definedNames>{names}</definedNames>") };
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" \
xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><bookViews><workbookView/></bookViews><sheets>{list}</sheets>{defined}</workbook>"
    )
}

fn workbook_rels(count: usize) -> String {
    let sheets: String = (1..=count)
        .map(|i| format!("<Relationship Id=\"rId{i}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet{i}.xml\"/>"))
        .collect();
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">{sheets}\
<Relationship Id=\"rId{}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/></Relationships>",
        count + 1
    )
}

pub fn write<W: Write + Seek>(target: W, sheets: &[Sheet]) -> zip::result::ZipResult<W> {
    let mut zip = ZipWriter::new(target);
    let options = SimpleFileOptions::default();
    let mut parts = vec![
        ("[Content_Types].xml".to_string(), content_types(sheets.len())),
        ("_rels/.rels".to_string(), ROOT_RELS.to_string()),
        ("xl/workbook.xml".to_string(), workbook(sheets)),
        ("xl/_rels/workbook.xml.rels".to_string(), workbook_rels(sheets.len())),
        ("xl/styles.xml".to_string(), STYLES.to_string()),
    ];
    for (i, sheet) in sheets.iter().enumerate() {
        parts.push((format!("xl/worksheets/sheet{}.xml", i + 1), sheet_xml(sheet)));
    }
    for (name, body) in parts {
        zip.start_file(name, options)?;
        zip.write_all(body.as_bytes())?;
    }
    zip.finish()
}
