use super::*;

fn column(cells: &[(&str, &str)]) -> Parts {
    let rows: String =
        cells.iter().zip(1..).map(|((attributes, content), number)| row(number, &cell(&format!("A{number}"), attributes, content))).collect();
    single_table(&format!("A1:A{}", cells.len()), r#"headerRowCount="0""#, &["Column 1"], &rows)
}

fn values_of(parts: &Parts) -> Vec<Cell> {
    first_table(&read(parts).unwrap()).rows.iter().map(|row| row.cells[0].clone()).collect()
}

fn values(cells: &[(&str, &str)]) -> Vec<Cell> {
    values_of(&column(cells))
}

fn text_cell(value: &str) -> Cell {
    Cell::Text(value.to_string())
}

fn date(value: &str) -> Cell {
    Cell::Date(value.to_string())
}

#[test]
fn shared_inline_and_formula_texts_are_kept_exactly() {
    let parts = column(&[
        (r#"t="s""#, "<v>0</v>"),
        (r#"t="s""#, "<v>1</v>"),
        (r#"t="s""#, "<v>2</v>"),
        (r#"t="inlineStr""#, r#"<is><t xml:space="preserve">  żółć &amp; &#322;ąka  </t></is>"#),
        (r#"t="str""#, "<f>A1</f><v>wynik &lt;ó&gt; </v>"),
        (r#"t="str""#, "<v>a_x000A_b</v>"),
        ("", "<v>not a number</v>"),
    ])
    .shared_strings(
        r#"<si><t xml:space="preserve"> Zażółć gęślą jaźń </t></si><si><r><t>Rich </t></r><r><t xml:space="preserve"> text</t></r></si><si><t>  trimmed  </t></si>"#,
    );
    assert_eq!(
        values_of(&parts),
        [
            text_cell(" Zażółć gęślą jaźń "),
            text_cell("Rich text"),
            text_cell("trimmed"),
            text_cell("  żółć & łąka  "),
            text_cell("wynik <ó> "),
            text_cell("a\nb"),
            text_cell("not a number"),
        ]
    );
    assert_eq!(read(&column(&[(r#"t="s""#, "<v>0</v>")])).unwrap_err(), DAMAGED);
}

#[test]
fn every_other_kind_of_cell_has_its_own_value() {
    assert_eq!(
        values(&[
            ("", "<v>0</v>"),
            (r#"t="n""#, "<v>-12.34</v>"),
            ("", "<v>1.005</v>"),
            ("", "<v>1.5E+3</v>"),
            ("", "<v>1E+999</v>"),
            ("", "<v>NaN</v>"),
            (r#"s="3""#, "<v>1.5</v>"),
            (r#"t="b""#, "<v>1</v>"),
            (r#"t="b""#, "<v>0</v>"),
            (r#"t="e""#, "<v>#N/A</v>"),
            (r#"s="1""#, ""),
            ("", "<v/>"),
        ]),
        [
            Cell::Number(0.0),
            Cell::Number(-12.34),
            Cell::Number(1.005),
            Cell::Number(1500.0),
            Cell::Error,
            Cell::Error,
            Cell::Number(1.5),
            Cell::Boolean(true),
            Cell::Boolean(false),
            Cell::Error,
            Cell::Empty,
            Cell::Empty,
        ]
    );
    for broken in [(r#"t="n""#, "<v>abc</v>"), (r#"t="b""#, "<v>2</v>"), (r#"t="unknown""#, "<v>1</v>")] {
        assert_eq!(read(&column(&[broken])).unwrap_err(), DAMAGED);
    }
}

#[test]
fn errors_unknown_to_calamine_keep_their_place_and_do_not_stop_the_import() {
    assert_eq!(
        values(&[
            ("", "<v>1</v>"),
            (r#"t="e""#, "<f>X</f><v>#SPILL!</v>"),
            ("", "<v>3</v>"),
            (r#"t="e""#, "<v>#CALC!</v>"),
            (r#"t="e""#, "<v>#CALC!</v>"),
            ("", "<v>6</v>"),
        ]),
        [Cell::Number(1.0), Cell::Error, Cell::Number(3.0), Cell::Error, Cell::Error, Cell::Number(6.0)]
    );
}

#[test]
fn only_a_formula_without_a_saved_value_is_marked() {
    assert_eq!(
        values(&[
            ("", "<f>1+1</f><v>2</v>"),
            (r#"t="str""#, r#"<f>"a"</f><v>a</v>"#),
            (r#"t="str""#, r#"<f>""</f><v></v>"#),
            (r#"t="str""#, r#"<f>""</f><v/>"#),
            (r#"t="e""#, "<f>NA()</f><v>#N/A</v>"),
            (r#"t="b""#, "<f>TRUE()</f><v>1</v>"),
            (r#"s="1""#, "<f>TODAY()</f><v>46023</v>"),
            ("", "<f>1+1</f>"),
            ("", "<f>1+1</f><v></v>"),
            (r#"s="1""#, "<f>1+1</f><v/>"),
            ("", r#"<f t="shared" ref="A11:A13" si="4294967295">A1</f><v>7</v>"#),
            ("", r#"<f t="shared" si="4294967295"/><v>8</v>"#),
            ("", r#"<f t="shared" si="4294967295"/>"#),
            ("", "<f>[1]Sheet!A1</f><v>9</v>"),
            (r#"s="1""#, ""),
        ]),
        [
            Cell::Number(2.0),
            text_cell("a"),
            text_cell(""),
            text_cell(""),
            Cell::Error,
            Cell::Boolean(true),
            date("2026-01-01"),
            Cell::FormulaWithoutValue,
            Cell::FormulaWithoutValue,
            Cell::FormulaWithoutValue,
            Cell::Number(7.0),
            Cell::Number(8.0),
            Cell::FormulaWithoutValue,
            Cell::Number(9.0),
            Cell::Empty,
        ]
    );
}

#[test]
fn external_links_are_never_opened() {
    let mut parts = column(&[("", "<f>[1]Sheet!A1</f><v>9</v>"), ("", "<f>[1]Sheet!A1</f>")]);
    let target = std::env::temp_dir().join("bbb-excel-import-missing.xlsx").display().to_string().replace('\\', "/");
    parts.set("xl/externalLinks/externalLink1.xml", "not even XML <<<");
    parts.set("xl/externalLinks/_rels/externalLink1.xml.rels", &links(&[("externalLinkPath", format!("file:///{target}"))]));
    assert_eq!(values_of(&parts), [Cell::Number(9.0), Cell::FormulaWithoutValue]);
}

#[test]
fn dates_use_the_system_of_the_workbook() {
    let parts = column(&[
        (r#"s="1""#, "<v>1</v>"),
        (r#"s="1""#, "<v>59</v>"),
        (r#"s="1""#, "<v>60</v>"),
        (r#"s="1""#, "<v>61</v>"),
        (r#"s="2""#, "<v>46023.999</v>"),
        (r#"s="4""#, "<v>46023</v>"),
        (r#"s="1""#, "<v>0</v>"),
        (r#"s="1""#, "<v>-1</v>"),
        (r#"s="1""#, "<v>2958465.9</v>"),
        (r#"s="1""#, "<v>2958466</v>"),
        (r#"s="1""#, "<v>NaN</v>"),
        ("", "<v>46023</v>"),
        (r#"t="d""#, "<v>2026-02-28T10:00:00</v>"),
        (r#"t="d""#, "<v>2026-02-29</v>"),
    ]);
    assert_eq!(
        values_of(&parts),
        [
            date("1900-01-01"),
            date("1900-02-28"),
            Cell::UnreadableDate,
            date("1900-03-01"),
            date("2026-01-01"),
            date("2026-01-01"),
            Cell::UnreadableDate,
            Cell::UnreadableDate,
            date("9999-12-31"),
            Cell::UnreadableDate,
            Cell::UnreadableDate,
            Cell::Number(46023.0),
            date("2026-02-28"),
            Cell::UnreadableDate,
        ]
    );
    for flag in ["1", "true"] {
        let with_1904 = parts.replacing(WORKBOOK, "<workbookPr/>", &format!(r#"<workbookPr date1904="{flag}"/>"#));
        assert!(read(&with_1904).unwrap().uses_1904_dates);
        let values = values_of(&with_1904);
        assert_eq!(values[..4], [date("1904-01-02"), date("1904-02-29"), date("1904-03-01"), date("1904-03-02")]);
        assert_eq!(values[4..8], [date("2030-01-02"), date("2030-01-02"), date("1904-01-01"), Cell::UnreadableDate]);
        assert_eq!(values[8], Cell::UnreadableDate);
        assert_eq!(values[12..], [date("2026-02-28"), Cell::UnreadableDate]);
    }
    assert!(!read(&parts).unwrap().uses_1904_dates);
    assert_eq!(date_from_serial(2_957_003.5, true), Some("9999-12-31".to_string()));
    assert_eq!(date_from_serial(2_957_004.0, true), None);
    assert_eq!(date_from_serial(f64::INFINITY, false), None);
}

#[test]
fn numbers_round_to_minor_units_like_excel() {
    for (number, units) in [
        (0.0, 0),
        (-0.0, 0),
        (1.005, 101),
        (-1.005, -101),
        (1.004_999_999_999_999_9, 101),
        (1.00499, 100),
        (0.285, 29),
        (2.675, 268),
        (0.1 + 0.2, 30),
        (0.005, 1),
        (0.004_99, 0),
        (1e-300, 0),
        (-0.01, -1),
        (1234.5, 123_450),
        (99_999_999_999.99, 9_999_999_999_999),
        (1e15, 100_000_000_000_000_000),
    ] {
        assert_eq!(to_minor_units(number), Some(units), "{number}");
    }
    for number in [f64::NAN, f64::INFINITY, f64::MAX, 1e17, -1e30] {
        assert_eq!(to_minor_units(number), None, "{number}");
    }
}
