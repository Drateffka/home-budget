use super::*;
use zip::CompressionMethod;
use zip::write::SimpleFileOptions;

const SECRET: &str = "SecretValue";
const DAMAGED_COPIES: usize = 400;

struct Random(u64);

impl Random {
    fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % limit as u64) as usize
    }

    fn damage(&mut self, bytes: &mut Vec<u8>) {
        let position = self.below(bytes.len());
        let end = (position + self.below(20)).min(bytes.len());
        match self.below(5) {
            0 => bytes[position] = self.below(256) as u8,
            1 => bytes[position] = b"<>&\"'/=:09AZ#!?-"[self.below(16)],
            2 => drop(bytes.drain(position..end)),
            3 => bytes.extend_from_within(position..end),
            _ => {
                let copied = bytes[position..end].to_vec();
                let target = self.below(bytes.len());
                bytes.splice(target..target, copied);
            }
        }
    }
}

fn secret_workbook() -> Parts {
    let rows = row(1, &(text("A1", SECRET) + &text("B1", "Column 2")))
        + &row(2, &(cell("A2", r#"t="s""#, "<v>0</v>") + &cell("B2", r#"s="1""#, "<f>1+1</f><v>46023</v>")))
        + &row(3, &(cell("A3", r#"t="e""#, "<v>#SPILL!</v>") + &cell("B3", "", r#"<f t="shared" si="0" ref="B3:B4">A1</f>"#)));
    let mut sheet = TestSheet::new(SECRET, &rows, &[table(SECRET, "A1:B3", r#"totalsRowCount="1""#, &[SECRET, "Column 2"])]);
    sheet.dimension = Some("A1:B3".to_string());
    Parts::of(&[sheet]).shared_strings(&format!("<si><t>{SECRET}</t></si>"))
}

#[test]
fn randomly_damaged_copies_give_a_result_or_a_code_without_any_panic() {
    let parts = secret_workbook();
    let zip = parts.zip();
    let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    let mut random = Random(0x5EED);
    let mut results = [0, 0];
    for _ in 0..DAMAGED_COPIES {
        let mut damaged_zip = zip.clone();
        let mut damaged_parts = parts.clone();
        for _ in 0..=random.below(3) {
            random.damage(&mut damaged_zip);
            let part = random.below(damaged_parts.0.len());
            random.damage(&mut damaged_parts.0[part].1);
        }
        for bytes in [damaged_zip, damaged_parts.zip_with(stored)] {
            match workbook::read(&bytes, &LIMITS) {
                Ok(_) => results[0] += 1,
                Err(code) => {
                    assert!(CODES.contains(&code));
                    results[1] += 1;
                }
            }
        }
    }
    assert!(results.iter().all(|count| *count > DAMAGED_COPIES / 10), "{results:?}");
}

#[test]
fn a_number_format_with_more_brackets_than_the_reader_can_count_is_refused() {
    for bracket in ["[", "&#91;", "&#x5B;", "&#x05b;"] {
        let with_brackets = |count| {
            let format = format!("formatCode=\"{}\"", bracket.repeat(count));
            read(&simple().replacing(STYLES, r#"formatCode="yyyy\-mm\-dd;@""#, &format))
        };
        assert_eq!(with_brackets(255), read(&simple()), "{bracket}");
        assert_eq!(with_brackets(256), Err(DAMAGED), "{bracket}");
    }
}

#[test]
fn codes_never_contain_anything_from_the_file() {
    let parts = secret_workbook();
    assert_eq!(first_table(&read(&parts).unwrap()).name, SECRET);
    let mut errors = 0;
    for (path, _) in &parts.0 {
        for (from, to) in [
            ("</", "<"),
            ("\"", ""),
            ("UTF-8", "UTF-16"),
            (SECRET, "&SecretValue;"),
            ("</si>", ""),
            ("<v>0", "<v>SecretValue"),
            ("<v>46023", "<v>SecretValue"),
            ("t=\"e\"", "t=\"SecretValue\""),
            ("Target=\"", "Target=\"SecretValue"),
            ("rId1", "SecretValue"),
        ] {
            if !parts.text(path).contains(from) {
                continue;
            }
            if let Err(code) = read_workbook(&parts.replacing(path, from, to).zip()) {
                errors += 1;
                assert!(CODES.contains(&code) && !code.contains(SECRET), "{code}");
            }
        }
    }
    assert!(errors > 20, "{errors}");
}

#[test]
fn xml_that_the_two_parsers_could_read_differently_is_refused() {
    for (from, to) in [
        ("UTF-8", "windows-1250"),
        ("encoding=\"UTF-8\"", "encoding=\"UTF-8\" encoding=\"UTF-16\""),
        ("encoding=\"UTF-8\"", "encoding = \"UTF-7\""),
        ("<sheetData>", "<!DOCTYPE x [<!ENTITY a \"b\">]><sheetData>"),
        ("<sheetData>", "<!--><sheetData>"),
        ("<sheetData>", "<!---><sheetData>"),
        ("<sheetData>", "<?><sheetData>"),
        ("<sheetData>", "<![CDATA[<sheetData>"),
        ("<sheetData>", "\0<sheetData>"),
        ("<sheetData>", "< sheetData>"),
        ("<sheetData>", "<sheetData x=\"<\">"),
        ("<sheetData>", "<sheetData></other>"),
        ("</worksheet>", ""),
        ("r=\"A2\"", "r=\"A2\" r=\"A3\""),
        ("r=\"A2\"", "r=A2"),
        ("r=\"A2\"", "r"),
        ("r=\"A2\"", "x r=\"A2\""),
        ("r=\"A2\"", ""),
        ("r=\"A2\"", "r=\"2A\""),
        ("r=\"A2\"", "r=\"A0\""),
        ("r=\"A2\"", "r=\"A4294967298\""),
        ("r=\"A2\"", "r=\"AAAAAAAA2\""),
        ("<row r=\"2\">", "<row r=\"4294967298\">"),
        ("<sheetData>", "<dimension ref=\"B2:A1\"/><sheetData>"),
        ("<v>12.5", "<f t=\"shared\" si=\"0\" ref=\"B2:A1\"/><v>12.5"),
    ] {
        assert_eq!(read(&simple().replacing(FIRST_SHEET, from, to)).unwrap_err(), DAMAGED, "{to}");
    }
    let nested = |depth| format!("{}{}<sheetData>", "<x>".repeat(depth), "</x>".repeat(depth));
    assert!(read(&simple().replacing(FIRST_SHEET, "<sheetData>", &nested(99))).is_ok());
    assert_eq!(read(&simple().replacing(FIRST_SHEET, "<sheetData>", &nested(100))).unwrap_err(), DAMAGED);
    let mut utf16 = simple();
    let text = utf16.text(FIRST_SHEET);
    utf16.remove(FIRST_SHEET);
    utf16.0.push((FIRST_SHEET.to_string(), [0xFEFF].into_iter().chain(text.encode_utf16()).flat_map(u16::to_le_bytes).collect()));
    assert_eq!(read(&utf16).unwrap_err(), DAMAGED);
}
