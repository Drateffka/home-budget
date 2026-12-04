use super::*;
use crate::bank_import::parsers::{BankRow, Operation};
use crate::bank_import::values::{DateFormat, parse_amount, parse_currency, parse_date};
use std::time::Instant;

const ALIOR_ONE: &str = "96249000000000000000000001";
const ALIOR_TWO: &str = "96249000000000000000000001, 69249000000000000000000002, 111111******3333";

fn row(code: &'static str, line: usize) -> Reject {
    Reject::row(code, line)
}

fn texts<const N: usize>(values: [&str; N]) -> Vec<String> {
    values.map(String::from).to_vec()
}

#[test]
fn amounts_are_read_exactly_or_refused() {
    for (text, minor) in [
        ("-40,50", -4050),
        ("40.50", 4050),
        ("\u{2212}0,05", -5),
        ("+7,5", 750),
        (" 12 ", 1200),
        ("1000,00", 100000),
        ("1 000,00", 100000),
        ("-1 234 567,89", -123456789),
        ("1\u{a0}234.56", 123456),
        ("1\u{202f}234,5", 123450),
        ("1.234,56", 123456),
        ("1.234.567,89", 123456789),
        ("1.234.567", 123456700),
        ("1 234", 123400),
        ("0,00", 0),
        ("-0", 0),
        ("90071992547409,91", 9007199254740991),
        ("-90071992547409,91", -9007199254740991),
    ] {
        assert_eq!(parse_amount(text), Some(minor), "{text}");
    }
    for text in [
        "", "-", "--1,00", "- 1,00", "1,", ",50", ".50", "1,234", "1.234", "1,234.56", "1,2,3", "1.23.456", "1.234.56", "12 34,00", "1  234,00",
        "1234 567,00", "1 234.567,00", "1.234 567,00", "1e3", "NaN", "10 PLN", "1'000,00", "１,00", "(5,00)", "5,00-", "0x10", "90071992547409,92",
        "92233720368547758,08", "99999999999999999999999999,00",
    ] {
        assert_eq!(parse_amount(text), None, "{text}");
    }
}

#[test]
fn only_real_dates_in_the_expected_format_are_read() {
    let day_first = DateFormat::DayFirst('-');
    assert_eq!(parse_date("29-02-2028", day_first).as_deref(), Some("2028-02-29"));
    assert_eq!(parse_date(" 31.12.2030 ", DateFormat::DayFirst('.')).as_deref(), Some("2030-12-31"));
    assert_eq!(parse_date("2030-02-15", DateFormat::YearFirst).as_deref(), Some("2030-02-15"));
    for text in ["29-02-2030", "31-04-2030", "00-01-2030", "01-00-2030", "01-13-2030", "01-01-0000", "1-1-2030", "01-01-30", "01.01.2030", "2030-01-01", "+1-01-2030", "01-01-2030 10:00", ""] {
        assert_eq!(parse_date(text, day_first), None, "{text}");
    }
    assert_eq!(parse_currency(" eur ").as_deref(), Some("EUR"));
    for text in ["", "PL", "PLNX", "P1N", "zł"] {
        assert_eq!(parse_currency(text), None, "{text}");
    }
}

#[test]
fn erste_rows_use_the_account_and_currency_of_the_first_line() {
    let card = "12-02-2030,10-02-2030,\"DOP. MC 111111******2222 \"\"SKLEP\"\", TEST\",,,\"-20,00\",\"980,00\",2,\n";
    let file = parsed(Bank::Erste, &erste(&format!("{}{card}{}", erste_row("Zakup BLIK ref:10000000001", "-40,50"), erste_row("Zwrot", "0,00"))));
    assert_eq!(file.numbers, [ERSTE_OWN]);
    assert_eq!(
        file.rows[0],
        BankRow {
            line: 2,
            booking_date: "2030-02-15".into(),
            transaction_date: "2030-02-14".into(),
            amount: -4050,
            currency: "PLN".into(),
            own_number: Some(ERSTE_OWN.into()),
            candidates: Vec::new(),
            counterparty: "sklep.example".into(),
            counterparty_number: "13 1090 0000 0000 0000 0000 0002".into(),
            title: "Zakup BLIK ref:10000000001".into(),
            reference: None,
            operation: None,
            fields: texts(["15-02-2030", "14-02-2030", "Zakup BLIK ref:10000000001", "sklep.example", "13 1090 0000 0000 0000 0000 0002", "-40,50", "939,50", "1", ""]),
        }
    );
    assert_eq!((file.rows[1].title.as_str(), file.rows[1].amount), ("DOP. MC 111111******2222 \"SKLEP\", TEST", -2000));
    assert_eq!((file.rows[1].counterparty.as_str(), file.rows[1].counterparty_number.as_str()), ("", ""));
    assert_eq!((file.rows[2].amount, file.rows.len()), (0, 3));

    let income = parsed(Bank::Erste, &erste(&erste_row("Przelew", "1 250.75")).replace(",PLN,", ",EUR,"));
    assert_eq!((income.rows[0].amount, income.rows[0].currency.as_str()), (125075, "EUR"));
    assert_eq!(income.rows[0].own_number.as_deref(), Some(ERSTE_OWN));
}

#[test]
fn alior_takes_the_account_by_the_sign_and_the_amount_in_its_currency() {
    let rows = "14-02-2030;15-02-2030;Jan Testowy;Sklep Test;Zakup;-10,00;EUR;-43,21;PLN;96 2490 0000 0000 0000 0000 0001;PL42114000000000000000000001\n\
                13-02-2030;14-02-2030;Anna Testowa;Jan Testowy;Przelew;5,00;PLN;5,00;PLN;PL42114000000000000000000001;69 2490 0000 0000 0000 0000 0002\n\
                10-02-2030;12-02-2030;;;SKLEP TEST 123 MIASTO PL;-15,00;PLN;-15,00;PLN;;\n\
                10-02-2030;12-02-2030;;;SKLEP TEST 123 MIASTO PL;15,00;PLN;15,00;PLN;;\n\
                10-02-2030;12-02-2030;;;Prowizja;0,00;PLN;0,00;PLN;;\n";
    let file = parsed(Bank::Alior, &alior(ALIOR_TWO, rows));
    assert_eq!(file.numbers, [ALIOR_FIRST, ALIOR_SECOND]);
    let [outgoing, incoming, card, card_refund, zero] = &file.rows[..] else { panic!() };
    assert_eq!(
        *outgoing,
        BankRow {
            line: 3,
            booking_date: "2030-02-15".into(),
            transaction_date: "2030-02-14".into(),
            amount: -4321,
            currency: "PLN".into(),
            own_number: Some(ALIOR_FIRST.into()),
            candidates: Vec::new(),
            counterparty: "Sklep Test".into(),
            counterparty_number: "PL42114000000000000000000001".into(),
            title: "Zakup".into(),
            reference: None,
            operation: Some(Operation { amount: -1000, currency: "EUR".into() }),
            fields: rows.lines().next().unwrap().split(';').map(String::from).collect(),
        }
    );
    assert_eq!((incoming.amount, incoming.own_number.as_deref()), (500, Some(ALIOR_SECOND)));
    assert_eq!((incoming.counterparty.as_str(), incoming.counterparty_number.as_str()), ("Anna Testowa", "PL42114000000000000000000001"));
    for (found, amount) in [(card, -1500), (card_refund, 1500)] {
        assert_eq!((found.amount, &found.own_number), (amount, &None));
        assert_eq!(found.candidates, [ALIOR_FIRST, ALIOR_SECOND]);
    }
    assert_eq!((zero.amount, &zero.own_number, zero.candidates.len()), (0, &None, 0));
}

#[test]
fn alior_lists_only_full_numbers_and_needs_one_for_rows_without_a_number() {
    let card = alior_row("10-02-2030", "-15,00", "", "");
    let one = parsed(Bank::Alior, &alior(&format!("111111******3333, {ALIOR_ONE}, PL{ALIOR_ONE}"), &card));
    assert_eq!((one.numbers, &one.rows[0].candidates), (texts([ALIOR_FIRST]), &texts([ALIOR_FIRST])));
    assert_eq!(rejected(Bank::Alior, &alior("111111******3333", &card)), row("bank_row_no_account", 3));
    assert_eq!(rejected(Bank::Alior, &alior("96249000000000000000000002", &card)), row("bank_row_account", 1));
    assert_eq!(rejected(Bank::Alior, &alior("Konto", "")), row("bank_row_account", 1));
    let with_number = parsed(Bank::Alior, &alior("111111******3333", &alior_row("10-02-2030", "-15,00", ALIOR_ONE, "")));
    assert_eq!(with_number.numbers, [ALIOR_FIRST]);
    assert_eq!(rejected(Bank::Alior, &alior(ALIOR_ONE, "").replace("Produkty", "Inne")), Reject::file("bank_file_mismatch"));
}

#[test]
fn pekao_uses_the_value_date_and_removes_the_apostrophes() {
    let rows = pekao_row("11.02.2030", "-30,00", "PLN", PEKAO_FIRST, PEKAO_OTHER) + &pekao_row("10.02.2030", "1.234,56", "EUR", PEKAO_OTHER, PEKAO_FIRST);
    let file = parsed(Bank::Pekao, &pekao(&rows));
    assert_eq!(file.numbers, [PEKAO_FIRST]);
    assert_eq!(
        file.rows[0],
        BankRow {
            line: 2,
            booking_date: "2030-02-12".into(),
            transaction_date: "2030-02-11".into(),
            amount: -3000,
            currency: "PLN".into(),
            own_number: Some(PEKAO_FIRST.into()),
            candidates: Vec::new(),
            counterparty: "Anna Przykladowa".into(),
            counterparty_number: format!("'{PEKAO_OTHER}"),
            title: "Przelew testowy".into(),
            reference: Some("TEST0000000001".into()),
            operation: None,
            fields: rows.lines().next().unwrap().split(';').map(String::from).collect(),
        }
    );
    let income = &file.rows[1];
    assert_eq!((income.amount, income.currency.as_str(), income.own_number.as_deref()), (123456, "EUR", Some(PEKAO_FIRST)));
    assert_eq!(income.counterparty_number, format!("'{PEKAO_OTHER}"));

    let other = pekao_row("10.02.2030", "-1,00", "PLN", PEKAO_OTHER, "").replace("'TEST0000000001", "'");
    let several = parsed(Bank::Pekao, &pekao(&(rows + &other)));
    assert_eq!(several.numbers, [PEKAO_FIRST, PEKAO_OTHER]);
    assert_eq!((&several.rows[2].reference, several.rows[2].counterparty_number.as_str()), (&None, "'"));

    let zero = parsed(Bank::Pekao, &pekao(&pekao_row("10.02.2030", "0,00", "PLN", "", "")));
    assert_eq!((zero.rows[0].amount, zero.numbers.len()), (0, 0));
    assert_eq!(rejected(Bank::Pekao, &pekao(&pekao_row("10.02.2030", "1,00", "PLN", PEKAO_FIRST, ""))), row("bank_row_no_account", 2));
    assert_eq!(rejected(Bank::Pekao, &pekao(&pekao_row("10.02.2030", "1,00", "PLN", "", "123"))), row("bank_row_account", 2));
}

#[test]
fn encodings_and_line_endings_give_the_same_rows() {
    let rows = alior_row("14-02-2030", "-1\u{a0}025,00", ALIOR_ONE, "").replace("Zakup", "Żółta łódź, ŚWIĘTO".replace('Ż', "ż").replace('Ę', "ę").as_str());
    let text = alior(ALIOR_ONE, &rows);
    let expected = parsed(Bank::Alior, &text);
    assert_eq!((expected.rows[0].title.as_str(), expected.rows[0].amount), ("żółta łódź, ŚWIęTO", -102500));
    let crlf = text.replace('\n', "\r\n");
    for version in [text.clone(), crlf.clone(), text.trim_end().to_string(), format!("{text}\n\n \n"), format!("{crlf}\r\n\r\n")] {
        for bytes in [version.clone().into_bytes(), [b"\xef\xbb\xbf", version.as_bytes()].concat(), windows_1250(&version)] {
            assert_eq!(parse(Bank::Alior, &csv::decode(&bytes).unwrap()).unwrap(), expected);
        }
    }
    let crlf_erste = erste(&erste_row("Zakup", "-1,00")).replace('\n', "\r\n");
    assert_eq!(parsed(Bank::Erste, &crlf_erste), parsed(Bank::Erste, &erste(&erste_row("Zakup", "-1,00"))));
    assert_eq!(csv::decode(b"\xef\xbb\xbfa\xff"), Err(Reject::file("bank_file_encoding")));
    assert_eq!(csv::decode(b"a\x81"), Err(Reject::file("bank_file_encoding")));
    assert_eq!(csv::decode(b"\x80\xa5\xff").as_deref(), Ok("€Ą˙"));
}

#[test]
fn column_names_ignore_case_diacritics_and_quotes() {
    let rows = pekao_row("11.02.2030", "-30,00", "PLN", PEKAO_FIRST, PEKAO_OTHER);
    let expected = parsed(Bank::Pekao, &pekao(&rows));
    let quoted = format!("\"{}\"\n", PEKAO_HEADER.trim_end().replace(';', "\";\""));
    for header in [PEKAO_HEADER.to_uppercase(), PEKAO_HEADER.replace('ę', "e").replace('ó', "o").replace('ł', "l"), quoted] {
        assert_eq!(parsed(Bank::Pekao, &format!("{header}{rows}")), expected);
    }
    for header in [PEKAO_HEADER.replace("Waluta;", "Waluty;"), PEKAO_HEADER.replace("Tytułem;", ""), PEKAO_HEADER.replace("Data waluty;", "").replace("Data ks", "Data waluty;Data ks")] {
        assert_eq!(rejected(Bank::Pekao, &format!("{header}{rows}")), Reject::file("bank_file_mismatch"));
    }
}

#[test]
fn quotes_quote_only_when_every_row_then_has_all_columns() {
    let row = |title: &str| pekao_row("11.02.2030", "-30,00", "PLN", PEKAO_FIRST, PEKAO_OTHER).replace("Przelew testowy", title);
    let titles = |rows: String| parsed(Bank::Pekao, &pekao(&rows)).rows.iter().map(|row| (row.line, row.title.clone())).collect::<Vec<_>>();
    let owned = |expected: &[(usize, &str)]| expected.iter().map(|(line, title)| (*line, title.to_string())).collect::<Vec<_>>();

    assert_eq!(titles(row("\"a; \"\"b\"\"\"") + &row("c")), owned(&[(2, "a; \"b\""), (3, "c")]));
    assert_eq!(titles(row("\"a\nb\r\nc\"") + &row("d")), owned(&[(2, "a\nb\r\nc"), (5, "d")]));
    assert_eq!(titles(row("\"Sklep\" spółka") + &row("Bar \"U Jana\"")), owned(&[(2, "\"Sklep\" spółka"), (3, "Bar \"U Jana\"")]));
    assert_eq!(titles(row("\"Sklep") + &row("a")), owned(&[(2, "\"Sklep"), (3, "a")]));
    assert_eq!(titles(row("\"Sklep") + &row("Bar\"")), owned(&[(2, "\"Sklep"), (3, "Bar\"")]));
    assert_eq!(titles(row("\"Sklep\"")), owned(&[(2, "Sklep")]));
}

#[test]
fn a_broken_row_stops_the_file_at_its_own_line() {
    let pekao_ok = pekao_row("11.02.2030", "-30,00", "PLN", PEKAO_FIRST, PEKAO_OTHER);
    let quoted = pekao_ok.replace("Przelew testowy", "\"first\nsecond; third\"");
    for (broken, code) in [
        (pekao_ok.replace("-30,00", "-30,001"), "bank_row_amount"),
        (pekao_ok.replace("-30,00", "99999999999999999999,00"), "bank_row_amount"),
        (pekao_ok.replace("11.02.2030", "30.02.2030"), "bank_row_date"),
        (pekao_ok.replace("12.02.2030", ""), "bank_row_date"),
        (pekao_ok.replace("PLN", "zł"), "bank_row_currency"),
        (pekao_ok.replace(PEKAO_FIRST, "46124000000000000000000002"), "bank_row_account"),
        (pekao_ok.replace(PEKAO_FIRST, ""), "bank_row_no_account"),
        (pekao_ok.replace(";PRZELEW", ""), "bank_row_columns"),
        (pekao_ok.replace(";PRZELEW", ";;PRZELEW"), "bank_row_columns"),
        ("\n".to_string(), "bank_row_columns"),
    ] {
        assert_eq!(rejected(Bank::Pekao, &pekao(&format!("{pekao_ok}{broken}{pekao_ok}"))), row(code, 3), "{broken}");
        assert_eq!(rejected(Bank::Pekao, &pekao(&format!("{quoted}{broken}{pekao_ok}"))), row(code, 4), "{broken}");
    }

    let good = erste_row("\"first\nsecond\"", "-1,00");
    for (broken, code) in [
        (erste_row("Zakup", "abc"), "bank_row_amount"),
        (erste_row("Zakup", "-1,00").replace("14-02", "32-02"), "bank_row_date"),
        (erste_row("Zakup", "-1,00").replace(",1,\n", ",1,x\n"), "bank_row_columns"),
        (erste_row("Zakup", "-1,00").replace(",1,\n", ",1\n"), "bank_row_columns"),
        (erste_row("\"Sklep\" test", "-1,00"), "bank_row_columns"),
        (erste_row("\"Sklep", "-1,00"), "bank_row_columns"),
    ] {
        assert_eq!(rejected(Bank::Erste, &erste(&format!("{good}{broken}{good}"))), row(code, 4), "{broken}");
    }
    let wrong_number = ERSTE_HEADER.replace("'40", "'41");
    assert_eq!(rejected(Bank::Erste, &wrong_number), row("bank_row_account", 1));

    let alior_ok = alior_row("14-02-2030", "-25,00", ALIOR_ONE, "");
    for (broken, code) in [
        (alior_ok.replacen("-25,00", "-25,0,0", 1), "bank_row_amount"),
        (alior_ok.replace("14-02-2030", "14.02.2030"), "bank_row_date"),
        (alior_ok.replacen("PLN", "", 1), "bank_row_currency"),
        (alior_ok.replace(ALIOR_ONE, "111111******3333"), "bank_row_account"),
        (alior_ok.replace(";\n", "\n"), "bank_row_columns"),
    ] {
        assert_eq!(rejected(Bank::Alior, &alior(ALIOR_ONE, &format!("{alior_ok}{broken}{alior_ok}"))), row(code, 4), "{broken}");
    }
}

#[test]
fn an_empty_file_differs_from_a_file_without_transactions() {
    let without_rows = [(Bank::Erste, erste("")), (Bank::Alior, alior(ALIOR_TWO, "")), (Bank::Pekao, pekao(""))];
    for (bank, text) in without_rows {
        for version in [text.clone(), text.trim_end().to_string(), format!("{text}\n\n")] {
            assert!(parsed(bank, &version).rows.is_empty(), "{bank:?}");
        }
        for empty in ["", "\n\r\n ", "\u{feff}"] {
            assert_eq!(rejected(bank, empty), Reject::file("bank_file_empty"), "{bank:?}");
        }
        for other in ["a,b\n", "a;b;c\n1;2;3\n", "\"", "PK\u{3}\u{4}"] {
            assert_eq!(rejected(bank, other), Reject::file("bank_file_mismatch"), "{bank:?}");
        }
    }
    assert_eq!(parsed(Bank::Alior, &alior(ALIOR_TWO, "")).numbers, [ALIOR_FIRST, ALIOR_SECOND]);
}

#[test]
fn a_file_of_another_bank_names_that_bank() {
    let files = [
        (Bank::Erste, erste(&erste_row("Zakup", "-1,00"))),
        (Bank::Alior, alior(ALIOR_TWO, &alior_row("14-02-2030", "-25,00", ALIOR_ONE, ""))),
        (Bank::Pekao, pekao(&pekao_row("11.02.2030", "-30,00", "PLN", PEKAO_FIRST, PEKAO_OTHER))),
    ];
    for (actual, text) in &files {
        for chosen in Bank::ALL {
            if chosen == *actual {
                assert_eq!(parsed(chosen, text).rows.len(), 1);
            } else {
                assert_eq!(rejected(chosen, text), Reject::other_bank(*actual));
            }
        }
    }
    assert_eq!(Reject::other_bank(Bank::Alior).in_file("a|b.csv"), "bank_file_other_bank|alior|a|b.csv");
    assert_eq!(row("bank_row_date", 12).in_file("a.csv"), "bank_row_date|12|a.csv");
    assert_eq!(Reject::file("bank_file_empty").in_file("a.csv"), "bank_file_empty|a.csv");
}

#[test]
fn two_thousand_rows_are_parsed() {
    let files = [
        (Bank::Erste, erste(&erste_row("Zakup BLIK sklep.example ref:10000000001", "-40,50").repeat(2000))),
        (Bank::Alior, alior(ALIOR_TWO, &alior_row("14-02-2030", "-25,00", "", "").repeat(2000))),
        (Bank::Pekao, pekao(&pekao_row("11.02.2030", "-30,00", "PLN", PEKAO_FIRST, PEKAO_OTHER).repeat(2000))),
    ];
    for (bank, text) in files {
        let started = Instant::now();
        let rows = parse(bank, &csv::decode(text.as_bytes()).unwrap()).unwrap().rows.len();
        println!("{bank:?}: {rows} rows parsed in {:?}", started.elapsed());
        assert_eq!(rows, 2000);
    }
}
