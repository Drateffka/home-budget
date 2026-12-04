use super::*;

fn two_tables() -> Parts {
    let first = row(1, &(text("A1", "ab") + &text("B1", "cd"))) + &row(2, &number("A2", "1")) + &row(4, &number("D4", "1"));
    let second = row(1, &text("A1", "efg")) + &row(2, "") + &row(3, &number("A3", "1"));
    Parts::of(&[
        TestSheet::new("Sheet A", &first, &[table("TableA", "A1:B2", "", &["Column 1", "Column 2"])]),
        TestSheet::new("Sheet B", &second, &[table("TableB", "A1:A3", "", &["Column 1"])]),
    ])
}

fn start_tags(text: &str) -> usize {
    positions(text.as_bytes(), b"<").len() - positions(text.as_bytes(), b"</").len() - positions(text.as_bytes(), b"<?").len()
}

#[test]
fn every_limit_accepts_its_edge_and_refuses_one_more() {
    let parts = two_tables();
    let zip = parts.zip();
    let unpacked: usize = parts.0.iter().map(|(_, content)| content.len()).sum();
    let most_tags = parts.0.iter().filter(|(name, _)| !name.contains("sheet")).map(|(name, _)| start_tags(&parts.text(name))).max().unwrap();
    let copied_styles = 5 * CUSTOM_DATE_FORMAT.len();
    let checks: [(&str, usize, fn(&mut Limits, usize)); 15] = [
        ("file_bytes", zip.len(), |limits, value| limits.file_bytes = value),
        ("entries", parts.0.len(), |limits, value| limits.entries = value),
        ("unpacked_bytes", unpacked, |limits, value| limits.unpacked_bytes = value as u64),
        ("setup_tags", most_tags, |limits, value| limits.setup_tags = value),
        ("style_text_bytes", copied_styles, |limits, value| limits.style_text_bytes = value),
        ("sheets", 2, |limits, value| limits.sheets = value),
        ("sheet_rows", 4, |limits, value| limits.sheet_rows = value as u32),
        ("sheet_columns", 4, |limits, value| limits.sheet_columns = value as u32),
        ("sheet_cells", 4, |limits, value| limits.sheet_cells = value),
        ("total_cells", 6, |limits, value| limits.total_cells = value),
        ("tables", 2, |limits, value| limits.tables = value),
        ("table_rows", 3, |limits, value| limits.table_rows = value as u32),
        ("table_columns", 2, |limits, value| limits.table_columns = value as u32),
        ("total_table_cells", 7, |limits, value| limits.total_table_cells = value as u64),
        ("text_bytes", 7, |limits, value| limits.text_bytes = value),
    ];
    let expected = read(&parts).unwrap();
    for (name, edge, set) in checks {
        let mut limits = LIMITS;
        set(&mut limits, edge);
        assert_eq!(workbook::read(&zip, &limits).as_ref(), Ok(&expected), "{name}");
        set(&mut limits, edge - 1);
        assert_eq!(workbook::read(&zip, &limits).unwrap_err(), TOO_LARGE, "{name}");
    }
}

#[test]
fn the_real_limits_do_not_change_by_accident() {
    assert_eq!((LIMITS.file_bytes, LIMITS.unpacked_bytes, LIMITS.entries), (20 << 20, 64 << 20, 2_000));
    assert_eq!((LIMITS.setup_tags, LIMITS.style_text_bytes, LIMITS.text_bytes), (300_000, 32 << 20, 20 << 20));
    assert_eq!((LIMITS.sheets, LIMITS.sheet_cells, LIMITS.total_cells), (200, 500_000, 2_000_000));
    assert_eq!((LIMITS.sheet_rows, LIMITS.sheet_columns), (1_048_576, 16_384));
    assert_eq!((LIMITS.tables, LIMITS.table_rows, LIMITS.table_columns, LIMITS.total_table_cells), (500, 20_000, 100, 500_000));
}

#[test]
fn far_apart_cells_and_huge_declared_ranges_never_build_a_rectangle() {
    let rows = row(1, &text("A1", "Column 1")) + &row(2, &number("A2", "1")) + &row(1_048_576, &number("XFD1048576", "2"));
    let mut sheet = TestSheet::new("Sheet A", &rows, &[table("TableA", "A1:A2", "", &["Column 1"])]);
    sheet.dimension = Some("A1:XFD1048576".to_string());
    let zip = Parts::of(&[sheet]).zip();
    assert!(zip.len() < 5_000);
    assert_eq!(workbook::read(&zip, &LIMITS).unwrap().sheets[0].tables[0].rows.len(), 1);
    assert!(workbook::read(&zip, &Limits { sheet_cells: 3, ..LIMITS }).is_ok());

    let small = Limits { sheet_rows: 1_000, sheet_columns: 100, ..LIMITS };
    for reference in ["A1001", "CW1"] {
        let far_cell = simple().replacing(FIRST_SHEET, r#"r="A2""#, &format!(r#"r="{reference}""#));
        assert_eq!(workbook::read(&far_cell.zip(), &small).unwrap_err(), TOO_LARGE, "{reference}");
        let dimension = simple().replacing(FIRST_SHEET, "<sheetData>", &format!(r#"<dimension ref="A1:{reference}"/><sheetData>"#));
        assert_eq!(workbook::read(&dimension.zip(), &small).unwrap_err(), TOO_LARGE, "{reference}");
        let formula = simple().replacing(FIRST_SHEET, "<v>12.5", &format!(r#"<f t="shared" si="0" ref="A1:{reference}">1</f><v>12.5"#));
        assert_eq!(workbook::read(&formula.zip(), &small).unwrap_err(), TOO_LARGE, "{reference}");
        let table = simple().replacing(FIRST_TABLE, "A1:A2", &format!("A1:{reference}"));
        assert_eq!(workbook::read(&table.zip(), &small).unwrap_err(), TOO_LARGE, "{reference}");
    }
    let far_row = simple().replacing(FIRST_SHEET, r#"<row r="2">"#, r#"<row r="1001">"#);
    assert_eq!(workbook::read(&far_row.zip(), &small).unwrap_err(), TOO_LARGE);
    for reference in ["A1:XFD1048576", "A1:A1048576", "A1:XFD2"] {
        let huge_table = simple().replacing(FIRST_TABLE, "A1:A2", reference);
        assert_eq!(read(&huge_table).unwrap_err(), TOO_LARGE, "{reference}");
    }
}

#[test]
fn declared_counts_and_copied_styles_are_checked_before_calamine_reserves_memory() {
    let with_strings = simple().shared_strings("<si><t>x</t></si>");
    assert!(read(&with_strings).is_ok());
    let limits = Limits { setup_tags: 30, ..LIMITS };
    for (count, expected) in [("30", Ok(())), ("31", Err(TOO_LARGE)), ("18446744073709551615", Err(TOO_LARGE)), ("99999999999999999999", Err(DAMAGED)), ("-1", Err(DAMAGED))] {
        let parts = with_strings.replacing(SHARED_STRINGS, r#"uniqueCount="1""#, &format!(r#"uniqueCount="{count}""#));
        assert_eq!(workbook::read(&parts.zip(), &limits).map(|_| ()), expected, "{count}");
    }
    let long_font = simple().replacing(STYLES, "<cellXfs>", &format!(r#"<fonts><font><name val="{}"/></font></fonts><cellXfs>"#, "x".repeat(1_000)));
    assert!(read(&long_font).is_ok());
    assert_eq!(workbook::read(&long_font.zip(), &Limits { style_text_bytes: 5_000, ..LIMITS }).unwrap_err(), TOO_LARGE);

    for part in ["xl/theme/theme1.xml", SHARED_STRINGS, STYLES, WORKBOOK] {
        let mut many_tags = with_strings.clone();
        if part.contains("theme") {
            many_tags.set(part, "<theme></theme>");
        }
        let root = many_tags.text(part);
        let end = root.rfind("</").unwrap();
        many_tags.set(part, &format!("{}{}{}", &root[..end], "<x/>".repeat(30), &root[end..]));
        assert!(read(&many_tags).is_ok(), "{part}");
        assert_eq!(workbook::read(&many_tags.zip(), &limits).unwrap_err(), TOO_LARGE, "{part}");
    }
}
