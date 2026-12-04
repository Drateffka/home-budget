use super::*;

fn cells(values: &[&str]) -> Vec<Cell> {
    values.iter().map(|value| Cell::Text(value.to_string())).collect()
}

fn numbers(table: &Table) -> Vec<u32> {
    table.rows.iter().map(|row| row.number).collect()
}

#[test]
fn sheets_and_tables_keep_their_order_headers_and_excel_row_numbers() {
    let first = row(2, &(text("A2", "outside") + &text("C2", "Column 1") + &text("D2", "Column 2")))
        + &row(3, &(text("C3", "x") + &number("D3", "1") + &text("E3", "outside")))
        + &row(5, &(number("D5", "2") + &number("AA5", "5")))
        + &row(6, &text("C6", "outside"))
        + &row(9, &text("AA9", "Column 3"));
    let parts = Parts::of(&[
        TestSheet::new("Żółty &amp; A", &first, &[
            table("TableA", "C2:D5", r#"totalsRowShown="0""#, &["Column 1", "Column 2"]),
            table("Table&#322;", "AA9:AA10", "", &["Column 3"]),
        ]),
        TestSheet::new("Empty sheet", "", &[]),
        TestSheet::new("Sheet B", &row(1, &text("A1", "Column 1")), &[table("TableA", "A1:A2", "", &["Column 1"])]),
    ]);
    let workbook = read(&parts).unwrap();
    assert_eq!(workbook.sheets.iter().map(|sheet| sheet.name.as_str()).collect::<Vec<_>>(), ["Żółty & A", "Empty sheet", "Sheet B"]);
    assert_eq!(workbook.sheets.iter().map(|sheet| sheet.tables.len()).collect::<Vec<_>>(), [2, 0, 1]);
    assert_eq!(
        first_table(&workbook),
        &Table {
            name: "TableA".into(),
            header: Some(Row { number: 2, cells: cells(&["Column 1", "Column 2"]) }),
            rows: vec![
                Row { number: 3, cells: vec![Cell::Text("x".into()), Cell::Number(1.0)] },
                Row { number: 4, cells: vec![Cell::Empty, Cell::Empty] },
                Row { number: 5, cells: vec![Cell::Empty, Cell::Number(2.0)] },
            ],
        }
    );
    let second = &workbook.sheets[0].tables[1];
    assert_eq!((second.name.as_str(), &second.header), ("Tableł", &Some(Row { number: 9, cells: cells(&["Column 3"]) })));
    assert_eq!(second.rows, [Row { number: 10, cells: vec![Cell::Empty] }]);
    assert_eq!(workbook.sheets[2].tables[0].name, "TableA");
    assert_eq!(read_workbook(&parts.zip()).unwrap(), workbook);
}

#[test]
fn totals_and_missing_headers_never_change_which_rows_are_data() {
    let rows: String = (1..=4).map(|number| row(number, &text(&format!("A{number}"), &format!("row {number}")))).collect();
    for (reference, attributes, header, data) in [
        ("A1:A4", "", Some(1), vec![2, 3, 4]),
        ("A1:A4", r#"totalsRowCount="1""#, Some(1), vec![2, 3]),
        ("A1:A4", r#"headerRowCount="0""#, None, vec![1, 2, 3, 4]),
        ("A1:A4", r#"headerRowCount="0" totalsRowCount="1""#, None, vec![1, 2, 3]),
        ("A2:A2", "", Some(2), vec![]),
        ("A2", "", Some(2), vec![]),
        ("A2:A3", r#"totalsRowCount="1""#, Some(2), vec![]),
        ("A2:A2", r#"headerRowCount="0" totalsRowCount="1""#, None, vec![]),
        ("A4:A6", "", Some(4), vec![5, 6]),
    ] {
        let workbook = read(&single_table(reference, attributes, &["Column 1"], &rows)).unwrap();
        let table = first_table(&workbook);
        assert_eq!(table.header.as_ref().map(|row| row.number), header, "{reference} {attributes}");
        assert_eq!(numbers(table), data, "{reference} {attributes}");
        for row in table.header.iter().chain(&table.rows).filter(|row| row.number <= 4) {
            assert_eq!(row.cells, cells(&[&format!("row {}", row.number)]));
        }
    }
    let empty = read(&single_table("A1:B2", "", &["Column 1", "Column 2"], "")).unwrap();
    assert_eq!(first_table(&empty).header, Some(Row { number: 1, cells: vec![Cell::Empty; 2] }));
    assert_eq!(first_table(&empty).rows, [Row { number: 2, cells: vec![Cell::Empty; 2] }]);
}

#[test]
fn damaged_table_definitions_are_refused() {
    let columns: &[&str] = &["Column 1", "Column 2"];
    for (reference, attributes) in [
        ("B2:A1", ""),
        ("A2:B1", ""),
        ("A1:C2", ""),
        ("A1:A2", ""),
        ("A1:B0", ""),
        ("1:2", ""),
        ("A:B", ""),
        ("$A$1:$B$2", ""),
        ("A1:B2:B3", ""),
        ("A1:B12345678", ""),
        ("A1:AAAA2", ""),
        ("A1:B+2", ""),
        ("", ""),
        ("A1:B1", r#"totalsRowCount="1""#),
        ("A1:B4", r#"totalsRowCount="2""#),
        ("A1:B4", r#"headerRowCount="4294967295""#),
        ("A1:B4", r#"totalsRowCount="-1""#),
        ("A1:B4", r#"headerRowCount="1" headerRowCount="0""#),
    ] {
        let error = read(&single_table(reference, attributes, columns, "")).unwrap_err();
        assert_eq!(error, DAMAGED, "{reference} {attributes}");
    }
    for reference in ["A1048576:B1048577", "XFD1:XFE2"] {
        assert_eq!(read(&single_table(reference, "", columns, "")).unwrap_err(), TOO_LARGE, "{reference}");
    }

    let valid = simple();
    for (from, to) in [
        (r#" ref="A1:A2""#, ""),
        ("displayName", "otherName"),
        ("<tableColumns>", "<tableColumns"),
        ("</table>", ""),
        ("</table>", r#"<table displayName="B" ref="B1:B2"/></table>"#),
        ("<table ", "<other "),
        ("TableA", "&unknown;"),
    ] {
        assert!(read(&valid.replacing(FIRST_TABLE, from, to)).is_err(), "{to}");
    }
    let mut missing = valid.clone();
    missing.remove(FIRST_TABLE);
    assert_eq!(read(&missing).unwrap_err(), DAMAGED);
    let mut missing = valid;
    missing.remove(FIRST_SHEET);
    assert_eq!(read(&missing).unwrap_err(), DAMAGED);
}

#[test]
fn overlapping_tables_shared_parts_and_repeated_cells_are_refused() {
    let one = table("TableA", "A1:B3", "", &["Column 1", "Column 2"]);
    let two = |reference| Parts::of(&[TestSheet::new("Sheet A", "", &[one.clone(), table("TableB", reference, "", &["Column 1"])])]);
    for (reference, overlaps) in [("B3:B4", true), ("A2:A2", true), ("C1:C3", false), ("A4:A5", false)] {
        assert_eq!(read(&two(reference)).err(), overlaps.then_some(DAMAGED), "{reference}");
    }

    let sheets = [TestSheet::new("Sheet A", "", &[one.clone()]), TestSheet::new("Sheet B", "", &[one])];
    let parts = Parts::of(&sheets);
    assert!(read(&parts).is_ok());
    let second_links = "xl/worksheets/_rels/sheet2.xml.rels";
    assert_eq!(read(&parts.replacing(second_links, "../tables/table2.xml", "/xl/tables/TABLE1.xml")).unwrap_err(), DAMAGED);
    assert_eq!(read(&parts.replacing(WORKBOOK_LINKS, "sheet2.xml", "SHEET1.xml")).unwrap_err(), DAMAGED);
    assert_eq!(read(&parts.replacing(WORKBOOK, "Sheet B", "Sheet A")).unwrap_err(), DAMAGED);

    let repeated = row(2, &(number("A2", "1") + &number("A2", "2")));
    assert_eq!(read(&single_table("A1:A2", "", &["Column 1"], &repeated)).unwrap_err(), DAMAGED);
}

#[test]
fn unusual_but_valid_files_are_read() {
    let parts = simple();
    let expected = read(&parts).unwrap();
    for (path, from, to) in [
        (FIRST_SHEET_LINKS, "../tables/table1.xml", "/xl/tables/table1.xml"),
        (FIRST_SHEET_LINKS, "../tables/table1.xml", "./.././tables/table&#49;.xml"),
        (ROOT_LINKS, "xl/workbook.xml", "/XL/workbook.xml"),
        (WORKBOOK_LINKS, "worksheets/sheet1.xml", "/xl/worksheets/Sheet1.xml"),
        (WORKBOOK, r#" r:id="rId1"/>"#, r#" state="veryHidden" r:id="rId1"/>"#),
        (WORKBOOK, "<sheets>", "<!-- a > b --><?other text?><![CDATA[<sheet]]><sheets>"),
        (FIRST_SHEET, "<sheetData>", r#"<dimension ref="A1:XFD1048576"/><sheetData>"#),
    ] {
        assert_eq!(read(&parts.replacing(path, from, to)).as_ref(), Ok(&expected), "{to}");
    }
    let mut with_byte_order_mark = parts.clone();
    with_byte_order_mark.set(FIRST_SHEET, &format!("\u{feff}{}", parts.text(FIRST_SHEET)));
    assert_eq!(read(&with_byte_order_mark), Ok(expected));
}

#[test]
fn chart_sheets_macros_and_sheets_without_tables_are_never_parsed() {
    let broken = "<<< not XML";
    let mut parts = Parts::of(&[
        TestSheet::new("Chart", "", &[table("TableA", "A1:A2", "", &["Column 1"])]),
        TestSheet::new("Notes", "", &[]),
    ])
    .replacing(WORKBOOK_LINKS, "/worksheet\" Target=\"worksheets/sheet1.xml", "/chartsheet\" Target=\"chartsheets/sheet1.xml");
    parts.set(FIRST_SHEET, broken);
    parts.set("xl/worksheets/sheet2.xml", broken);
    parts.set("xl/vbaProject.bin", broken);
    parts.set("xl/connections.xml", broken);
    parts.set("xl/charts/chart1.xml", broken);
    let workbook = read(&parts).unwrap();
    assert_eq!(workbook.sheets.iter().map(|sheet| (sheet.name.as_str(), sheet.tables.len())).collect::<Vec<_>>(), [("Chart", 0), ("Notes", 0)]);
}
