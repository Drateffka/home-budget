use super::household::{Household, line};
use super::repeats::Random;
use super::*;
use crate::bank_import::similar::{find, fragment, matched_text, suggested_fragment};
use crate::bank_import::text::{description, masked_description};
use crate::bank_import::with_import;

fn expense(name: &str, title: &str) -> String {
    line("11", "-10,00", "PLN", PEKAO_FIRST, name, title)
}

#[test]
fn text_ignores_case_polish_letters_and_extra_spaces() {
    assert_eq!(matched_text("  ŻABKA \t Łódź ", " ZAŻÓŁĆ  gęślą "), "zabka lodz zazolc gesla");
    assert_eq!(matched_text("", " Opłata "), "oplata");
    for same in ["ZABKA  ", " żabka", "Żabka"] {
        assert_eq!(fragment(same).as_deref(), Some("zabka"), "{same}");
    }
    assert_eq!(fragment(" Żabka \u{a0}  Łódź").as_deref(), Some("zabka lodz"));
}

#[test]
fn a_fragment_needs_three_letters() {
    for too_short in ["", "   ", "ab", "a 1 2 b 3", "12345"] {
        assert_eq!(fragment(too_short), None, "{too_short}");
    }
    assert_eq!(fragment("a b c").as_deref(), Some("a b c"));
    assert_eq!(fragment("łąż").as_deref(), Some("laz"));
}

#[test]
fn similar_rows_have_the_same_sign_and_the_text_in_the_counterparty_and_title() {
    let home = Household::new("similar");
    let token = home.pekao(&[
        expense("Żabka", "Zakup 1"),
        expense("", "ZABKA  2"),
        line("12", "10,00", "PLN", PEKAO_FIRST, "Zabka", "Zwrot"),
        expense("Sklep", "Zakup"),
        line("12", "0,00", "PLN", PEKAO_FIRST, "Zabka", "Zero"),
        expense("Sklep", &format!("Zakup {PEKAO_OTHER} koniec")),
    ]);
    let similar = |row_id: usize, text: &str| with_import(&home.db, token, |_, import| find(import, row_id, text));
    assert_eq!(similar(0, "zabka").unwrap(), Some(vec![1]));
    assert_eq!(similar(3, " ŻABKA ").unwrap(), Some(vec![0, 1]));
    assert_eq!(similar(2, "zabka").unwrap(), Some(vec![]));
    assert_eq!(similar(0, "sklep  zakup").unwrap(), Some(vec![3, 5]));
    assert_eq!(similar(0, "za").unwrap(), None);
    assert_eq!(similar(3, &format!("zakup {PEKAO_OTHER} kon")).unwrap(), Some(vec![5]));
    assert_eq!(similar(3, "zakup ****0001 koniec").unwrap(), Some(vec![]));
    assert_eq!(similar(6, "zabka").unwrap_err(), "import_choice_invalid");
}

#[test]
fn every_part_of_a_copied_description_matches_its_own_row() {
    let cases = [
        ("Sklep Żółty", "Zakup nr 1", "Sklep Żółty - Zakup nr 1"),
        ("Sklep", "Zakup w SKLEP  Testowy", "Zakup w SKLEP Testowy"),
        ("ŻABKA", "zakup żabka 5", "zakup żabka 5"),
        ("", "Opłata - prowizja", "Opłata - prowizja"),
        ("Anna Testowa-Nowa", "", "Anna Testowa-Nowa"),
        ("Anna - Testowa -", "- Przelew", "Anna - Testowa - - - Przelew"),
    ];
    for (counterparty, title, expected) in cases {
        let copied = masked_description(counterparty, title);
        assert_eq!((copied.as_str(), description(counterparty, title).as_str()), (expected, expected));
        let text = matched_text(counterparty, title);
        let letters: Vec<char> = copied.chars().collect();
        for start in 0..letters.len() {
            for end in start..letters.len() {
                let part: String = letters[start..=end].iter().collect();
                assert!(fragment(&part).is_none_or(|part| text.contains(&part)), "{part:?} in {text:?}");
            }
        }
        for same in [copied.to_uppercase(), copied.to_lowercase(), copied.replace(' ', " \u{a0} ")] {
            assert!(text.contains(&fragment(&same).unwrap()), "{same}");
        }
    }
}

#[test]
fn only_a_hyphen_between_spaces_is_ignored() {
    let matches = |text: &str, pattern: &str| matched_text("", text).contains(&fragment(pattern).unwrap());
    assert!(matches("ABC - DEF", "abc def") && matches("ABC DEF", "abc - def") && matches("Nowak-Testowa", "nowak-testowa"));
    for (text, pattern) in [
        ("Nowak-Testowa", "nowak testowa"),
        ("Nowak Testowa", "nowak-testowa"),
        ("Nowak-Testowa", "nowak - testowa"),
        ("ABC \u{2013} DEF", "abc def"),
        ("ABC -- DEF", "abc def"),
        ("ABC -DEF", "abc def"),
    ] {
        assert!(!matches(text, pattern), "{text} {pattern}");
    }
}

#[test]
fn a_copied_number_that_is_masked_never_matches_but_the_rest_does() {
    let rows = [
        ("Sklep 13 1090 0000 0000 0000 0000 0002", "Zakup"),
        ("Sklep 1090 0000 00", "00 0000 0000 0002 Zakup"),
        ("", "Sklep DE09000000000000000001 Zakup"),
    ];
    for (counterparty, title) in rows {
        let copied = masked_description(counterparty, title);
        let text = matched_text(counterparty, title);
        assert!(copied.contains("****"), "{copied}");
        assert!(!text.contains(&fragment(&copied).unwrap()) && !text.contains('*'));
        for part in ["Sklep", "Zakup"] {
            assert!(copied.contains(part) && text.contains(&fragment(part).unwrap()));
        }
        assert_eq!(suggested_fragment(counterparty, title).as_deref(), Some("sklep"));
    }
}

#[test]
fn the_suggested_fragment_is_the_first_safe_part_without_numbers() {
    let cases = [
        ("", "AUCHAN 123 MIASTO PL", Some("auchan")),
        ("", "DOP. MC 111111******2222 PŁATNOŚĆ KARTĄ 20.00 PLN SKLEP TEST", Some("sklep test")),
        ("", "dop visa 1111 11** **** 2222 płatność kartą 1 234,50 EUR Sklep Test 7", Some("sklep test")),
        ("", "PŁATNOŚĆ KARTĄ SKLEP TEST 7", Some("sklep test")),
        ("", "Zakup BLIK sklep.example ref:10000000001", Some("sklep.example")),
        ("", "Zakup BLIK sklep.example ref:abcdef", Some("sklep.example")),
        ("", "Zakup BLIK sklep.example ref: abcdef", Some("sklep.example")),
        ("sklep.example", "Zakup BLIK sklep.example ref:10000000001", Some("sklep.example")),
        ("", "Płatność BLIK w internecie Sklep Test", Some("sklep test")),
        ("  Żabka \t Łódź  Z123 ", "x", Some("zabka lodz")),
        ("", "Zakup BLIKowy", Some("zakup blikowy")),
        ("", "- SKLEP, 12", Some("sklep")),
        ("", "ab 12 KAWA", Some("kawa")),
        ("", "Firma Z O.O. (Oddział)", Some("firma z o.o. (oddzial)")),
        ("", "****AB12 KAWA ****ABCD bar", Some("kawa")),
        ("Jan - Testowy", "x", Some("jan testowy")),
        ("", "Zakup BLIK", None),
        ("", "123 ab 45 c", None),
        ("12", "Sklep", None),
        ("", "", None),
        ("", "NL69TEST0000000001", None),
        ("NL 69 TEST 0000 0000 01", "x", None),
        ("NL 69 TEST", "0000 0000 01", None),
        ("Sklep 40 1090 0000", "0000 0000 0000 0001", Some("sklep")),
    ];
    for (counterparty, title, expected) in cases {
        assert_eq!(suggested_fragment(counterparty, title).as_deref(), expected, "{counterparty}|{title}");
    }
}

#[test]
fn files_of_all_three_banks_give_one_fragment_for_changing_numbers() {
    let pairs = [
        (
            Bank::Erste,
            erste(&(erste_row("Zakup BLIK sklep.example ref:10000000001", "-40,50") + &erste_row("Zakup BLIK sklep.example ref:20000000002", "-1,00"))),
            "sklep.example",
        ),
        (
            Bank::Erste,
            erste(
                "12-02-2030,10-02-2030,DOP. MC 111111******2222 PŁATNOŚĆ KARTĄ 20.00 PLN SKLEP TEST,,,\"-20,00\",\"980,00\",2,\n\
                 13-02-2030,11-02-2030,DOP. MC 333333******4444 PŁATNOŚĆ KARTĄ 1234.50 PLN SKLEP TEST 88,,,\"-1234,50\",\"980,00\",1,\n",
            ),
            "sklep test",
        ),
        (
            Bank::Alior,
            alior(
                ALIOR_FIRST,
                "10-02-2030;12-02-2030;;;SKLEP TEST 123 MIASTO PL;-15,00;PLN;-15,00;PLN;;\n\
                 11-02-2030;12-02-2030;;;SKLEP TEST 45 INNE PL;-15,00;PLN;-15,00;PLN;;\n",
            ),
            "sklep test",
        ),
        (
            Bank::Pekao,
            pekao(&(line("11", "-1,00", "PLN", PEKAO_FIRST, "Anna Przykladowa", "Przelew 1") + &line("12", "-2,00", "PLN", PEKAO_FIRST, "ANNA  PRZYKLADOWA", "Przelew 2"))),
            "anna przykladowa",
        ),
    ];
    for (bank, text, expected) in pairs {
        let rows = parsed(bank, &text).rows;
        assert_eq!(rows.len(), 2);
        for row in rows {
            let fragment = suggested_fragment(&row.counterparty, &row.title);
            assert_eq!(fragment.as_deref(), Some(expected), "{row:?}");
            assert!(matched_text(&row.counterparty, &row.title).contains(expected));
        }
    }
}

#[test]
fn random_texts_never_give_a_fragment_that_is_masked_or_does_not_match() {
    let pieces = [
        "Sklep", "ŻABKA", "-", " - ", " ", "  ", "\u{a0}", "\u{feff}", "\u{200b}", "ref:", "ref:12", "*", "****", "12", "0000", "NL69TEST", "0000000001", "NL", "69", "TEST",
        "40 1090 0000 0000 0000 0000 0001", "DE09000000000000000001", "DOP. MC", "PŁATNOŚĆ KARTĄ", "20.00 PLN", "Zakup BLIK", "'", "/", ".", "(", ")", "ab", "ΟΔΟΣ", "İstanbul", "x",
    ];
    let mut random = Random(61);
    let mut found = 0;
    for _ in 0..20000 {
        let mut text = || (0..random.below(7)).map(|_| pieces[random.below(pieces.len())]).collect::<Vec<_>>().join(["", " "][random.below(2)]);
        let (counterparty, title) = (text(), text());
        let Some(suggested) = suggested_fragment(&counterparty, &title) else { continue };
        found += 1;
        let visible = matched_text("", &crate::bank_import::numbers::masked_text(&format!("{counterparty} {title}")));
        assert!(matched_text(&counterparty, &title).contains(&suggested) && visible.contains(&suggested), "{suggested}");
        assert!(!suggested.contains(|c: char| c.is_numeric() || c == '*') && fragment(&suggested) == Some(suggested));
    }
    assert!(found > 5000, "{found}");
}
