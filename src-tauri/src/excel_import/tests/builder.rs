use std::io::{Cursor, Write};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

const MAIN: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const LINKS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const PACKAGE_LINKS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;

pub const ROOT_LINKS: &str = "_rels/.rels";
pub const WORKBOOK: &str = "xl/workbook.xml";
pub const WORKBOOK_LINKS: &str = "xl/_rels/workbook.xml.rels";
pub const SHARED_STRINGS: &str = "xl/sharedStrings.xml";
pub const STYLES: &str = "xl/styles.xml";
pub const FIRST_SHEET: &str = "xl/worksheets/sheet1.xml";
pub const FIRST_SHEET_LINKS: &str = "xl/worksheets/_rels/sheet1.xml.rels";
pub const FIRST_TABLE: &str = "xl/tables/table1.xml";
pub const CUSTOM_DATE_FORMAT: &str = r#" numFmtId="164" formatCode="yyyy\-mm\-dd;@""#;

pub struct TestSheet {
    pub name: String,
    pub dimension: Option<String>,
    pub rows: String,
    pub tables: Vec<String>,
}

impl TestSheet {
    pub fn new(name: &str, rows: &str, tables: &[String]) -> Self {
        TestSheet { name: name.to_string(), dimension: None, rows: rows.to_string(), tables: tables.to_vec() }
    }

    fn xml(&self) -> String {
        let dimension = self.dimension.as_ref().map(|reference| format!(r#"<dimension ref="{reference}"/>"#)).unwrap_or_default();
        format!(r#"{XML}<worksheet xmlns="{MAIN}">{dimension}<sheetData>{}</sheetData></worksheet>"#, self.rows)
    }
}

pub fn table(name: &str, reference: &str, attributes: &str, columns: &[&str]) -> String {
    let columns: String = columns.iter().enumerate().map(|(id, name)| format!(r#"<tableColumn id="{id}" name="{name}"/>"#)).collect();
    format!(
        r#"{XML}<table xmlns="{MAIN}" id="1" name="{name}" displayName="{name}" ref="{reference}" {attributes}><tableColumns>{columns}</tableColumns></table>"#
    )
}

pub fn row(number: u32, cells: &str) -> String {
    format!(r#"<row r="{number}">{cells}</row>"#)
}

pub fn cell(reference: &str, attributes: &str, content: &str) -> String {
    format!(r#"<c r="{reference}" {attributes}>{content}</c>"#)
}

pub fn text(reference: &str, value: &str) -> String {
    cell(reference, r#"t="inlineStr""#, &format!(r#"<is><t xml:space="preserve">{value}</t></is>"#))
}

pub fn number(reference: &str, value: &str) -> String {
    cell(reference, "", &format!("<v>{value}</v>"))
}

#[derive(Clone)]
pub struct Parts(pub Vec<(String, Vec<u8>)>);

impl Parts {
    pub fn of(sheets: &[TestSheet]) -> Self {
        let mut parts = Parts(Vec::new());
        let mut sheet_list = String::new();
        let mut workbook_links = Vec::new();
        let mut table_number = 0;
        for (index, sheet) in sheets.iter().enumerate() {
            let id = index + 1;
            sheet_list += &format!(r#"<sheet name="{}" sheetId="{id}" r:id="rId{id}"/>"#, sheet.name);
            workbook_links.push(("worksheet", format!("worksheets/sheet{id}.xml")));
            parts.set(&format!("xl/worksheets/sheet{id}.xml"), &sheet.xml());
            let mut table_links = Vec::new();
            for table in &sheet.tables {
                table_number += 1;
                parts.set(&format!("xl/tables/table{table_number}.xml"), table);
                table_links.push(("table", format!("../tables/table{table_number}.xml")));
            }
            if !table_links.is_empty() {
                parts.set(&format!("xl/worksheets/_rels/sheet{id}.xml.rels"), &links(&table_links));
            }
        }
        parts.set(ROOT_LINKS, &links(&[("officeDocument", "xl/workbook.xml".to_string())]));
        parts.set(WORKBOOK_LINKS, &links(&workbook_links));
        parts.set(
            WORKBOOK,
            &format!(r#"{XML}<workbook xmlns="{MAIN}" xmlns:r="{LINKS}"><workbookPr/><sheets>{sheet_list}</sheets></workbook>"#),
        );
        parts.set(
            STYLES,
            &format!(
                r#"{XML}<styleSheet xmlns="{MAIN}"><numFmts><numFmt{CUSTOM_DATE_FORMAT}/></numFmts><cellXfs><xf numFmtId="0"/><xf numFmtId="14"/><xf numFmtId="22"/><xf numFmtId="46"/><xf numFmtId="164"/></cellXfs></styleSheet>"#
            ),
        );
        parts
    }

    pub fn shared_strings(mut self, items: &str) -> Self {
        self.set(SHARED_STRINGS, &format!(r#"{XML}<sst xmlns="{MAIN}" count="1" uniqueCount="1">{items}</sst>"#));
        self
    }

    pub fn set(&mut self, path: &str, content: &str) {
        self.remove(path);
        self.0.push((path.to_string(), content.as_bytes().to_vec()));
    }

    pub fn remove(&mut self, path: &str) {
        self.0.retain(|(name, _)| name != path);
    }

    pub fn text(&self, path: &str) -> String {
        String::from_utf8(self.0.iter().find(|(name, _)| name == path).unwrap().1.clone()).unwrap()
    }

    pub fn replacing(&self, path: &str, from: &str, to: &str) -> Self {
        let content = self.text(path);
        assert!(content.contains(from), "{path} has no {from}");
        let mut parts = self.clone();
        parts.set(path, &content.replace(from, to));
        parts
    }

    pub fn zip(&self) -> Vec<u8> {
        self.zip_with(SimpleFileOptions::default().compression_method(CompressionMethod::Deflated))
    }

    pub fn zip_with(&self, options: SimpleFileOptions) -> Vec<u8> {
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        for (path, content) in &self.0 {
            writer.start_file(path.as_str(), options).unwrap();
            writer.write_all(content).unwrap();
        }
        writer.finish().unwrap().into_inner()
    }
}

pub fn links(targets: &[(&str, String)]) -> String {
    let links: String = targets
        .iter()
        .enumerate()
        .map(|(index, (kind, target))| format!(r#"<Relationship Id="rId{}" Type="{LINKS}/{kind}" Target="{target}"/>"#, index + 1))
        .collect();
    format!(r#"{XML}<Relationships xmlns="{PACKAGE_LINKS}">{links}</Relationships>"#)
}
