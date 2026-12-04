use super::*;
use crate::bank_import::row_key::row_key;

fn keys(bank: Bank, text: &str) -> Vec<String> {
    parsed(bank, text).rows.iter().map(|row| row_key(bank, row)).collect()
}

fn same(bank: Bank, file: &dyn Fn(&str) -> String, row: &str, changes: &[(&str, &str)]) {
    compare(bank, file, row, changes, true);
}

fn different(bank: Bank, file: &dyn Fn(&str) -> String, row: &str, changes: &[(&str, &str)]) {
    compare(bank, file, row, changes, false);
}

fn compare(bank: Bank, file: &dyn Fn(&str) -> String, row: &str, changes: &[(&str, &str)], equal: bool) {
    let key = keys(bank, &file(row));
    for (from, to) in changes {
        assert!(row.contains(from), "{from}");
        let changed = keys(bank, &file(&row.replacen(from, to, 1)));
        assert_eq!(key == changed, equal, "{bank:?}: {from} -> {to}");
    }
}

#[test]
fn the_format_of_every_key_is_stable() {
    let erste_text = erste("15-02-2030,14-02-2030,\"  ŻABKA,  \"\"Ala\"\" \",Sklep \u{a0}Test,PL 13 1090 0000 0000 0000 0000 0002,\"-40,50\",\"939,50\",1,\n");
    assert_eq!(keys(Bank::Erste, &erste_text), [
        r#"["erste","2030-02-15","2030-02-14",-4050,"PLN","żabka, \"ala\"","sklep test","13109000000000000000000002"]"#,
    ]);
    let alior_text = alior(
        ALIOR_FIRST,
        &format!("14-02-2030;15-02-2030;Jan \"T\" Testowy;Sklep;Zakup ŁÓDŹ;-5,00;EUR;-25,00;PLN;{ALIOR_FIRST};\n14-02-2030;15-02-2030;;;Karta;3;PLN;3;PLN;;\n"),
    );
    assert_eq!(keys(Bank::Alior, &alior_text), [
        r#"["alior","2030-02-15","2030-02-14",-2500,"PLN",[-500,"EUR"],"jan t testowy","sklep","zakup łódź","",true]"#,
        r#"["alior","2030-02-15","2030-02-14",300,"PLN",[300,"PLN"],"","","karta","",false]"#,
    ]);
    let with_reference = pekao_row("11.02.2030", "-30,00", "PLN", PEKAO_FIRST, PEKAO_OTHER);
    let without_reference = with_reference.replace("'TEST0000000001", "'").replace("Anna", "\"Anna\"");
    assert_eq!(keys(Bank::Pekao, &pekao(&(with_reference + &without_reference))), [
        r#"["pekao","reference",-3000,"PLN","TEST0000000001"]"#,
        r#"["pekao","columns","2030-02-12","2030-02-11",-3000,"PLN","anna przykladowa","","przelew testowy","przelew internet","42114000000000000000000001"]"#,
    ]);
}

#[test]
fn erste_keeps_quotes_and_ignores_only_case_spaces_balance_and_row_number() {
    let row = "15-02-2030,14-02-2030,Zakup Łódź,Sklep Test,13109000000000000000000002,\"-40,50\",\"939,50\",1,\n";
    let file = |row: &str| erste(row);
    same(Bank::Erste, &file, row, &[
        ("Zakup", "  ZAKUP  "),
        ("13109000000000000000000002", "PL 13 1090 0000 0000 0000 0000 0002"),
        ("-40,50", "-40.5"),
        ("939,50", "1,00"),
        (",1,\n", ",7,\n"),
    ]);
    different(Bank::Erste, &file, row, &[
        ("15-02", "16-02"),
        ("14-02", "13-02"),
        ("Łódź", "Lodz"),
        ("Zakup Łódź", "\"Zakup \"\"Łódź\"\"\""),
        ("Sklep", "Inny"),
        ("13109000000000000000000002", ""),
        ("-40,50", "40,50"),
        ("Zakup Łódź,Sklep Test", "Zakup,Łódź Sklep Test"),
    ]);
    assert_ne!(keys(Bank::Erste, &erste(row)), keys(Bank::Erste, &erste(row).replacen(",PLN,", ",EUR,", 1)));
}

#[test]
fn alior_ignores_quotes_in_texts_and_compares_everything_else() {
    let row = format!("14-02-2030;15-02-2030;Jan;Sklep \"Test\";Zakup;-5,00;EUR;-25,00;PLN;{ALIOR_FIRST};{ERSTE_OTHER}\n");
    let file = |row: &str| alior(&format!("{ALIOR_FIRST}, {ALIOR_SECOND}"), row);
    same(Bank::Alior, &file, &row, &[("\"Test\"", " TEST"), ("\"Test\"", "Te\"st"), ("Zakup", "\"Zakup\""), ("-25,00", "-25"), (ALIOR_FIRST, ALIOR_SECOND), (ERSTE_OTHER, "PL13 1090 0000 0000 0000 0000 0002")]);
    different(Bank::Alior, &file, &row, &[
        ("14-02", "13-02"),
        ("15-02", "16-02"),
        ("Jan", "Anna"),
        ("Jan;Sklep", "Jan Sklep;"),
        ("Sklep", "Inny"),
        ("Zakup", "Zakup ą"),
        ("-5,00", "-6,00"),
        ("EUR", "USD"),
        ("-25,00", "-26,00"),
        ("PLN", "CHF"),
        (ERSTE_OTHER, ""),
        (ALIOR_FIRST, ""),
    ]);
    let opposite = row.replace("-5,00", "5,00").replace("-25,00", "25,00").replace(ERSTE_OTHER, ALIOR_SECOND);
    assert_ne!(keys(Bank::Alior, &file(&row)), keys(Bank::Alior, &file(&opposite)));
}

#[test]
fn an_alior_card_row_has_one_key_whatever_its_accounts_are() {
    let card = alior_row("10-02-2030", "-15,00", "", "");
    let one = keys(Bank::Alior, &alior(ALIOR_FIRST, &card));
    assert_eq!(one, keys(Bank::Alior, &alior(&format!("{ALIOR_SECOND}, {ALIOR_FIRST}"), &card)));
    assert!(!one[0].contains(ALIOR_FIRST));
}

#[test]
fn pekao_uses_the_reference_or_all_columns() {
    let row = pekao_row("11.02.2030", "-30,00", "PLN", PEKAO_FIRST, PEKAO_OTHER);
    let file = |row: &str| pekao(row);
    same(Bank::Pekao, &file, &row, &[("Anna", "Ewa"), ("12.02", "13.02"), ("'TEST0000000001", " TEST0000000001 "), (PEKAO_FIRST, "19124000000000000000000002")]);
    different(Bank::Pekao, &file, &row, &[("TEST0000000001", "TEST0000000002"), ("TEST0000000001", "test0000000001"), ("-30,00", "-31,00"), ("PLN", "EUR"), ("'TEST0000000001", "")]);
    let plain = row.replace("'TEST0000000001", "").replace(";;'", ";ul. Testowa;'");
    same(Bank::Pekao, &file, &plain, &[("Anna", " \"ANNA\" "), ("Testowa", "\"Testowa\""), ("PRZELEW INTERNET", "przelew  \"internet\""), (PEKAO_FIRST, "19124000000000000000000002")]);
    different(Bank::Pekao, &file, &plain, &[
        ("12.02", "13.02"),
        ("11.02", "10.02"),
        ("Anna", "Ewa"),
        ("Testowa", "Inna"),
        ("Przelew testowy", "Inny"),
        ("PRZELEW INTERNET", "KARTA"),
        (PEKAO_OTHER, ""),
        ("-30,00", "-31,00"),
    ]);
}
