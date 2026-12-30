use super::household::*;
use super::*;
use crate::bank_import::batches;
use crate::bank_import::numbers::{last_four, masked_number, saved_number};
use crate::bank_import::session::{ImportView, Review};
use crate::bank_import::ubs::Balances;
use rusqlite::types::Value as SqlValue;
use serde_json::{Value, json};

pub(super) const OWN: &str = "CH28 0099 9000 0000 0001 1T";
const OWN_NUMBER: &str = "CH2800999000000000011T";
pub(super) const OTHER: &str = "CH32 0099 9000 0000 0000 25";
const OTHER_NUMBER: &str = "CH32009990000000000025";
const CARD_KEY: &str = "UBSCARD:000000000001";

const LANGUAGES: [([&str; 8], &str); 4] = [
    (
        ["Account number:", "IBAN:", "From:", "Until:", "Opening balance:", "Closing balance:", "Valued in:", "Numbers of transactions in this period:"],
        "Trade date;Trade time;Booking date;Value date;Currency;Debit;Credit;Individual amount;Balance;Transaction no.;Description1;Description2;Description3;Footnotes;",
    ),
    (
        ["Kontonummer:", "IBAN:", "Von:", "Bis:", "Anfangssaldo:", "Schlusssaldo:", "Bewertet in:", "Anzahl Transaktionen in diesem Zeitraum:"],
        "Abschlussdatum;Abschlusszeit;Buchungsdatum;Valutadatum;Währung;Belastung;Gutschrift;Einzelbetrag;Saldo;Transaktions-Nr.;Beschreibung1;Beschreibung2;Beschreibung3;Fussnoten;",
    ),
    (
        ["Numéro de compte:", "IBAN:", "Du:", "Au:", "Solde initial:", "Solde final:", "Evalué en:", "Nombre de transactions:"],
        "Date de transaction;Heure de transaction;Date de comptabilisation;Date de valeur;Monnaie;Débit;Crédit;Sous-montant;Solde;N° de transaction;Description1;Description2;Description3;Notes;",
    ),
    (
        ["Numero di conto:", "IBAN:", "Dal:", "Al:", "Saldo iniziale:", "Saldo finale:", "Valutato in:", "Numero di transazioni:"],
        "Data dell'operazione;Ora dell'operazione;Data di registrazione;Data di valuta;Moneta;Addebito;Accredito;Importo singolo;Saldo;N. di transazione;Descrizione1;Descrizione2;Descrizione3;Note;",
    ),
];

fn account_file_in(language: usize, rows: &[String]) -> String {
    let (labels, names) = LANGUAGES[language];
    let values = ["0999 00000001.01M", OWN, "2030-02-01", "2030-02-28", "1000.00", "979.50", "CHF", "2"];
    let header: String = labels.iter().zip(values).map(|(label, value)| format!("{label};{value};\n")).collect();
    format!("{header}\n{names}\n{}", rows.concat())
}

pub(super) fn account_file(rows: &[String]) -> String {
    account_file_in(0, rows)
}

pub(super) fn account_line(trade: &str, booked: &str, debit: &str, credit: &str, number: &str, name: &str, kind: &str, details: &str) -> String {
    format!("{trade};;{booked};{booked};CHF;{debit};{credit};;;{number};{name};{kind};{details};;\n")
}

pub(super) fn payment(amount: &str, number: &str, name: &str) -> String {
    format!(";;;;;;;{amount};;{number};{name};e-banking payment;\"Account no. IBAN: {OTHER}; Transaction no. {number}\";;\n")
}

fn expense(day: &str, amount: &str, number: &str) -> String {
    account_line(&format!("2030-02-{day}"), &format!("2030-02-{day}"), amount, "", number, "Test Shop", "Debit card payment", "Transaction no. x")
}

pub(super) fn card_file(rows: &[String]) -> String {
    let names = "Account number;Card number;Account/Cardholder;Purchase date;Booking text;Sector;Amount;Original currency;Rate;Currency;Debit;Credit;Booked\n";
    format!("sep=;\n{names}{}\n;;;;Total per currency;;;;;CHF;0;;\n;;;;Total card bookings;;;;;;0;;\n", rows.concat())
}

pub(super) fn card_line(purchase: &str, text: &str, sector: &str, debit: &str, credit: &str, booked: &str) -> String {
    format!("0000 0000 0001;0000 00XX XXXX 0002;ANNA MUSTER;{purchase};{text};{sector};{debit}{credit};EUR;0.95;CHF;{debit};{credit};{booked}\n")
}

fn shop(name: &str, place: &str, country: &str) -> String {
    format!("{name:<25}{place:<13}{country}")
}

fn summary(read: &ParsedFile) -> Vec<(i64, String, String, String, String, String)> {
    read.rows
        .iter()
        .map(|row| (row.amount, row.transaction_date.clone(), row.booking_date.clone(), row.counterparty.clone(), row.title.clone(), row.counterparty_number.clone()))
        .collect()
}

fn texts(row: (i64, &str, &str, &str, &str, &str)) -> (i64, String, String, String, String, String) {
    (row.0, row.1.into(), row.2.into(), row.3.into(), row.4.into(), row.5.into())
}

fn two_rows() -> Vec<String> {
    vec![
        account_line(
            "2030-02-14",
            "2030-02-15",
            "-40.50",
            "",
            "0000001TO0000001",
            "\"Anna Muster;Teststrasse 1; 9999 Testdorf; CH\"",
            "e-banking payment order",
            &format!("\"Account no. IBAN: {OTHER}; Costs: E-Banking domestic; Transaction no. 0000001TO0000001\""),
        ),
        account_line(
            "",
            "2030-02-11",
            "",
            "20.00",
            "0000001GK0000002",
            "Test Shop",
            "\"00000000-0 02/30; Debit card payment\"",
            "\"Zahlungsgrund: Test refund; Transaction no. 0000001GK0000002\"",
        ),
    ]
}

#[test]
fn account_files_in_four_languages_and_a_card_file_are_read_by_structure() {
    let expected = vec![
        texts((-4050, "2030-02-14", "2030-02-15", "Anna Muster", "e-banking payment order", OTHER_NUMBER)),
        texts((2000, "2030-02-11", "2030-02-11", "Test Shop", "Debit card payment, Test refund", "")),
    ];
    for language in 0..LANGUAGES.len() {
        let read = parsed(Bank::Ubs, &account_file_in(language, &two_rows()));
        assert_eq!(summary(&read), expected, "{language}");
        assert_eq!((read.numbers.clone(), read.account_currency.clone(), read.left_out.len()), (vec![OWN_NUMBER.to_string()], None, 0));
        assert!(read.rows.iter().all(|row| row.currency == "CHF" && row.own_number.as_deref() == Some(OWN_NUMBER)));
        let balances = Balances { from: Some("2030-02-01".into()), until: Some("2030-02-28".into()), opening: Some(100000), closing: Some(97950), movements: -2050, not_booked: 0 };
        assert_eq!(read.balances, Some(balances));
    }

    let card = card_file(&[
        card_line("4.2.2030", &shop("TEST BAR", "ZUERICH", "CHE"), "Restaurants", "18.50", "", "5.2.2030"),
        card_line("14.02.2030", "1.50% CHF SURCHARGE  ABROAD", "", "0.28", "", "15.02.2030"),
        card_line("16.02.2030", &shop("TEST SHOP", "BERN", "CHE"), "Duty free shop", "", "5.00", "17.02.2030"),
    ]);
    let read = parsed(Bank::Ubs, &card);
    assert_eq!(read.numbers, [CARD_KEY]);
    assert_eq!(
        summary(&read),
        [
            texts((-1850, "2030-02-04", "2030-02-05", "TEST BAR", "ZUERICH CHE", "")),
            texts((-28, "2030-02-14", "2030-02-15", "1.50% CHF SURCHARGE ABROAD", "", "")),
            texts((500, "2030-02-16", "2030-02-17", "TEST SHOP", "BERN CHE", "")),
        ]
    );
    let operations: Vec<(i64, String)> = read.rows.iter().map(|row| row.operation.clone().map(|o| (o.amount, o.currency)).unwrap()).collect();
    assert_eq!(operations, [(-1850, "EUR".to_string()), (-28, "EUR".to_string()), (500, "EUR".to_string())]);
    assert_eq!(crate::bank_import::ubs::bank_category(&read.rows[0]), "Restaurants");
    assert_eq!((last_four(CARD_KEY), masked_number(CARD_KEY)), ("0001".to_string(), "****0001".to_string()));

    let home = Household::new("ubs-both-files");
    home.run("INSERT INTO exchange_rates (currency, date, rate) VALUES ('CHF', '2030-01-01', 4.5)");
    let account = home.account("UBS", "CHF", "2030-01-01", OWN);
    let card_account = home.account("UBS card", "CHF", "2030-01-01", "");
    let view = home.start(Bank::Ubs, &[account_file_in(2, &two_rows()), card]);
    assert_eq!(view.numbers.iter().map(|number| number.last_four.as_str()).collect::<Vec<_>>(), ["011T", "0001"]);
    let view = ready(&home, view, &[(1, Some(card_account))]);
    let rows: Vec<(i64, Option<i64>)> = review(&view).rows.iter().map(|row| (row.amount, row.account_id)).collect();
    assert_eq!(rows, [(-4050, Some(account)), (2000, Some(account)), (-1850, Some(card_account)), (-28, Some(card_account)), (500, Some(card_account))]);
    decide_all(&home, &view);
    assert_eq!(home.texts("SELECT number || '=' || account_id FROM bank_accounts WHERE number LIKE 'UBSCARD:%'"), [format!("{CARD_KEY}={card_account}")]);
    assert_eq!(home.with(|conn| saved_number(conn, card_account)).unwrap(), None);
    assert_eq!(home.texts("SELECT bank_category FROM import_rows ORDER BY id"), ["", "", "Restaurants", "", "Duty free shop"]);
    assert_eq!(home.texts("SELECT DISTINCT bank FROM import_batches"), ["ubs"]);
}

#[test]
fn files_of_other_banks_are_refused_both_ways() {
    let account = account_file(&two_rows());
    let card = card_file(&[card_line("4.2.2030", "TEST", "", "1.00", "", "5.2.2030")]);
    for bank in [Bank::Erste, Bank::Alior, Bank::Pekao, Bank::Revolut] {
        assert_eq!(rejected(bank, &account), Reject::other_bank(Bank::Ubs));
        assert_eq!(rejected(bank, &card), Reject::other_bank(Bank::Ubs));
    }
    assert_eq!(rejected(Bank::Ubs, &pekao("")), Reject::other_bank(Bank::Pekao));
    assert_eq!(rejected(Bank::Ubs, &erste(&erste_row("Zakup", "-1,00"))), Reject::other_bank(Bank::Erste));
    assert_eq!(rejected(Bank::Ubs, &account.replace("IBAN:", "Konto:")), Reject::file("bank_file_mismatch"));
    assert_eq!(rejected(Bank::Ubs, &account.replace("Description3", "Text3")), Reject::file("bank_file_mismatch"));
    assert_eq!(rejected(Bank::Ubs, &account.replace("-40.50", "abc")), Reject::row("bank_row_amount", 11));
    assert_eq!(rejected(Bank::Ubs, &card.replace("4.2.2030", "2030/2/4")), Reject::row("bank_row_date", 3));
}

fn windows_1252(text: &str) -> Vec<u8> {
    let byte = |c| match c {
        'é' => 0xe9,
        'ü' => 0xfc,
        'à' => 0xe0,
        '’' => 0x92,
        c => u8::try_from(c).ok().filter(u8::is_ascii).unwrap(),
    };
    text.chars().map(byte).collect()
}

#[test]
fn windows_1252_a_bom_thousands_and_extra_semicolons_are_read() {
    let rows = [
        account_line("2030-02-03", "2030-02-03", "-1'234.50", "", "0000001TO0000003", "Café Zürich", "Gebühr à part", "Transaction no. 3"),
        account_line("2030-02-04", "2030-02-04", "", "2’000.00", "0000001TO0000004", "Test Shop", "Credit", "Transaction no. 4"),
    ];
    let text = account_file(&rows)
        .replace("Opening balance:;1000.00;", "Opening balance:;1'000.00;;;;")
        .replace("Numbers of transactions in this period:;2;", "Numbers of transactions in this period:;99;;;");
    let decoded = csv::decode_for(Bank::Ubs, &windows_1252(&text)).unwrap();
    let read = parse(Bank::Ubs, &decoded).unwrap();
    assert_eq!(read.rows.iter().map(|row| (row.amount, row.counterparty.as_str(), row.title.as_str())).collect::<Vec<_>>(), [
        (-123450, "Café Zürich", "Gebühr à part"),
        (200000, "Test Shop", "Credit")
    ]);
    assert_eq!(read.balances.unwrap().opening, Some(100000));
    assert_ne!(csv::decode(&windows_1252(&text)).unwrap(), decoded);

    let with_bom = [b"\xef\xbb\xbf".as_slice(), text.as_bytes()].concat();
    let read = parse(Bank::Ubs, &csv::decode_for(Bank::Ubs, &with_bom).unwrap()).unwrap();
    assert_eq!(read.rows.len(), 2);
    let card = card_file(&[card_line("4.2.2030", "TEST", "", "1’234.50", "", "5.2.2030")]);
    let read = parse(Bank::Ubs, &csv::decode_for(Bank::Ubs, &[b"\xef\xbb\xbf".as_slice(), card.as_bytes()].concat()).unwrap()).unwrap();
    assert_eq!(read.rows[0].amount, -123450);
}

#[test]
fn the_trade_date_falls_back_to_the_booking_date() {
    let rows = [
        account_line("2030-02-01", "2030-02-03", "-1.00", "", "0000001TO0000005", "Test Shop", "Debit", ""),
        account_line("", "2030-02-04", "-2.00", "", "0000001TO0000006", "Test Shop", "Debit", ""),
    ];
    let read = parsed(Bank::Ubs, &account_file(&rows));
    let dates: Vec<(&str, &str)> = read.rows.iter().map(|row| (row.transaction_date.as_str(), row.booking_date.as_str())).collect();
    assert_eq!(dates, [("2030-02-01", "2030-02-03"), ("2030-02-04", "2030-02-04")]);
    let card = card_file(&[card_line("", "TEST", "", "1.00", "", "5.2.2030")]);
    assert_eq!(parsed(Bank::Ubs, &card).rows[0].transaction_date, "2030-02-05");
}

pub(super) fn review(view: &ImportView) -> &Review {
    view.review.as_ref().unwrap()
}

pub(super) fn ready(home: &Household, view: ImportView, links: &[(usize, Option<i64>)]) -> ImportView {
    if links.is_empty() {
        return view;
    }
    let choices: Vec<Value> = links.iter().map(|(number, account)| json!({ "number_id": number, "account_id": account })).collect();
    home.save(view.token, json!({ "numbers": choices, "groups": [] })).unwrap()
}

pub(super) fn decide_all(home: &Household, view: &ImportView) -> Option<i64> {
    let decisions: Vec<Value> = review(view).rows.iter().map(|row| category(row.id, if row.amount < 0 { home.food } else { home.salary })).collect();
    home.decide(view.token, &decisions).unwrap().batch_id
}

struct Ubs {
    home: Household,
}

impl Ubs {
    fn new(name: &str) -> Ubs {
        let home = Household::new(name);
        home.run("INSERT INTO exchange_rates (currency, date, rate) VALUES ('CHF', '2030-01-01', 4.5)");
        home.account("UBS", "CHF", "2030-01-01", OWN);
        Ubs { home }
    }

    fn view(&self, files: &[String]) -> ImportView {
        ready(&self.home, self.home.start(Bank::Ubs, files), &[])
    }

    fn amounts(&self, files: &[String]) -> (Vec<i64>, usize, usize) {
        let view = self.view(files);
        let review = review(&view);
        (review.rows.iter().map(|row| row.amount).collect(), review.summary.repeated, review.summary.not_completed)
    }

    fn import(&self, files: &[String]) -> Option<i64> {
        decide_all(&self.home, &self.view(files))
    }

    fn balance(&self) -> String {
        self.home.balances().into_iter().find(|line| line.starts_with("UBS ")).unwrap()
    }
}

fn order(total: &str, payments: &[&str]) -> Vec<String> {
    let mut rows = vec![account_line("2030-02-10", "2030-02-12", total, "", "0000001SO0000009", "Collective order", "e-banking collective order", "")];
    rows.extend(payments.iter().enumerate().map(|(index, amount)| payment(amount, "0000001SO0000009", &format!("Receiver {index}"))));
    rows.push(expense("13", "-1.00", "0000001TO0000010"));
    rows
}

#[test]
fn a_collective_order_that_adds_up_gives_only_its_payments_and_once() {
    let ubs = Ubs::new("ubs-order-adds-up");
    let file = account_file(&order("-100.00", &["60.00", "40.00"]));
    let read = parsed(Bank::Ubs, &file);
    let rows: Vec<(i64, &str, &str, &str, &str)> = read
        .rows
        .iter()
        .map(|row| (row.amount, row.transaction_date.as_str(), row.booking_date.as_str(), row.counterparty.as_str(), row.counterparty_number.as_str()))
        .collect();
    assert_eq!(rows, [
        (-6000, "2030-02-10", "2030-02-12", "Receiver 0", OTHER_NUMBER),
        (-4000, "2030-02-10", "2030-02-12", "Receiver 1", OTHER_NUMBER),
        (-100, "2030-02-13", "2030-02-13", "Test Shop", "")
    ]);
    assert_eq!(ubs.amounts(&[file.clone()]), (vec![-6000, -4000, -100], 0, 0));
    ubs.import(&[file.clone()]);
    assert_eq!(ubs.balance(), "UBS -10000");
    assert_eq!(ubs.amounts(&[file]), (vec![], 3, 0));
    assert_eq!(ubs.amounts(&[account_file(&order("-100.00", &["70.00", "30.00"]))]), (vec![], 3, 0));
    assert_eq!(ubs.amounts(&[account_file(&order("-100.00", &["60.00", "30.00"]))]), (vec![], 2, 0));
    assert_eq!(ubs.amounts(&[account_file(&order("-100.00", &["100.00"]))]), (vec![], 2, 0));
}

#[test]
fn a_collective_order_that_does_not_add_up_gives_only_its_total_and_once() {
    let ubs = Ubs::new("ubs-order-differs");
    let file = account_file(&order("-100.00", &["60.00", "30.00"]));
    let read = parsed(Bank::Ubs, &file);
    assert_eq!(read.rows.iter().map(|row| row.amount).collect::<Vec<_>>(), [-10000, -100]);
    assert_eq!(read.rows[0].fields.len(), 45);
    assert_eq!(read.rows[0].fields[15 + 7], "60.00");
    assert_eq!(read.rows[0].fields[30 + 10], "Receiver 1");
    ubs.import(&[file.clone()]);
    assert_eq!(ubs.balance(), "UBS -10000");
    assert_eq!(ubs.amounts(&[file]), (vec![], 2, 0));
    assert_eq!(ubs.amounts(&[account_file(&order("-100.00", &["60.00", "40.00"]))]), (vec![], 3, 0));
    let mut other = order("-100.00", &["60.00", "40.00"]);
    other.push(expense("14", "-2.00", "0000001TO0000011"));
    assert_eq!(ubs.amounts(&[account_file(&other)]), (vec![-200], 3, 0));
}

#[test]
fn unbooked_rows_and_card_summary_lines_are_left_out_until_booked() {
    let ubs = Ubs::new("ubs-unbooked");
    let card_account = ubs.home.account("UBS card", "CHF", "2030-01-01", "");
    let pending = account_line("2030-02-20", "", "-5.00", "", "0000001TO0000020", "Test Shop", "Debit", "");
    let booked = account_line("2030-02-20", "2030-02-21", "-5.00", "", "0000001TO0000020", "Test Shop", "Debit", "");
    let dateless = account_line("", "", "-7.00", "", "0000001TO0000021", "Test Shop", "Debit", "");
    let card_pending = card_line("19.02.2030", "TEST", "", "", "", "");
    let card_booked = card_line("19.02.2030", "TEST", "", "3.00", "", "20.02.2030");
    let first = [account_file(&[expense("10", "-1.00", "0000001TO0000001"), pending, dateless.clone()]), card_file(&[card_pending])];
    let view = ubs.view(&first);
    assert_eq!(view.numbers.len(), 1);
    assert_eq!(review(&view).rows.iter().map(|row| row.amount).collect::<Vec<_>>(), [-100]);
    assert_eq!(review(&view).summary.not_completed, 3);
    decide_all(&ubs.home, &view);

    let second = [account_file(&[expense("10", "-1.00", "0000001TO0000001"), booked.clone()]), card_file(&[card_booked.clone()])];
    let view = ready(&ubs.home, ubs.home.start(Bank::Ubs, &second), &[(1, Some(card_account))]);
    assert_eq!(review(&view).rows.iter().map(|row| row.amount).collect::<Vec<_>>(), [-500, -300]);
    assert_eq!((review(&view).summary.repeated, review(&view).summary.not_completed), (1, 0));
    decide_all(&ubs.home, &view);
    assert_eq!(ubs.amounts(&second), (vec![], 3, 0));
}

#[test]
fn overlapping_files_give_each_row_once_and_identical_card_rows_both_stay() {
    let ubs = Ubs::new("ubs-overlap");
    let card_account = ubs.home.account("UBS card", "CHF", "2030-01-01", "");
    let early = account_file(&[expense("10", "-1.00", "0000001TO0000001"), expense("11", "-2.00", "0000001TO0000002")]);
    let late = account_file(&[expense("11", "-2.00", "0000001TO0000002"), expense("12", "-3.00", "0000001TO0000003")]);
    let coffee = card_line("14.02.2030", &shop("TEST CAFE", "ZUERICH", "CHE"), "Restaurants", "4.20", "", "15.02.2030");
    let cards = card_file(&[coffee.clone(), coffee.clone()]);
    let view = ready(&ubs.home, ubs.home.start(Bank::Ubs, &[early.clone(), late.clone(), cards.clone()]), &[(1, Some(card_account))]);
    assert_eq!(review(&view).rows.iter().map(|row| row.amount).collect::<Vec<_>>(), [-100, -200, -300, -420, -420]);
    assert_eq!(review(&view).summary.repeated, 1);
    decide_all(&ubs.home, &view);
    assert_eq!(ubs.amounts(&[late, cards]), (vec![], 4, 0));
    let three = card_file(&[coffee.clone(), coffee.clone(), coffee]);
    assert_eq!(ubs.amounts(&[three]), (vec![-420], 2, 0));
}

#[test]
fn a_plain_row_with_a_stored_number_and_another_amount_stays_open() {
    let ubs = Ubs::new("ubs-plain-number");
    ubs.import(&[account_file(&[expense("10", "-1.00", "0000001TO0000001")])]);
    let changed = account_file(&[expense("10", "-1.50", "0000001TO0000001")]);
    assert_eq!(ubs.amounts(&[changed.clone()]), (vec![-150], 0, 0));
    assert_eq!(ubs.amounts(&[changed.clone(), changed]), (vec![-150], 1, 0));
}

fn erste_household(home: &Household) -> (i64, i64, i64) {
    let erste = home.account("Erste", "PLN", "2030-01-01", ERSTE_OWN);
    let alior = home.account("Alior", "PLN", "2030-01-01", ALIOR_FIRST);
    let revolut = home.account("Revolut", "PLN", "2030-01-01", "");
    (erste, alior, revolut)
}

fn import_bank(home: &Household, bank: Bank, file: String, links: &[(usize, Option<i64>)]) -> i64 {
    let view = ready(home, home.start(bank, &[file]), links);
    let decisions: Vec<Value> = review(&view).rows.iter().map(|row| category(row.id, if row.amount < 0 { home.food } else { home.salary })).collect();
    let saved = home.decide(view.token, &decisions);
    saved.unwrap_or_else(|error| panic!("{bank:?} {error} {:?}", review(&view).rows)).batch_id.unwrap()
}

pub(super) fn with_new_columns(before: &Everything) -> Everything {
    let mut expected: Everything = before.clone();
    for (name, rows) in expected.iter_mut() {
        let added = match name.as_str() {
            "import_batches" => vec![SqlValue::Text("[]".into()); 2],
            "import_rows" => vec![SqlValue::Text(String::new())],
            _ => continue,
        };
        rows.iter_mut().for_each(|row| row.extend(added.iter().cloned()));
        rows.sort_by_key(|row| format!("{row:?}"));
    }
    let at = expected.iter().position(|(name, _)| name.as_str() > "bank_categories").unwrap();
    expected.insert(at, ("bank_categories".into(), Vec::new()));
    let at = expected.iter().position(|(name, _)| name.as_str() > "trip_cost_lines").unwrap();
    expected.insert(at, ("trip_cost_lines".into(), Vec::new()));
    expected
}

#[test]
fn the_ubs_migration_keeps_every_import_of_the_older_banks_with_its_undo() {
    let home = Household::new("ubs-migration");
    let (_, _, revolut) = erste_household(&home);
    let pekao_batch = home.import(&[main_line("11", "-10,00", "Pekao shop"), main_line("12", "20,00", "Pay")], &[category(0, home.food), category(1, home.salary)]);
    let undone = home.import(&[main_line("13", "-3,00", "Undone")], &[category(0, home.food)]);
    batches::undo_import(&home.db, undone).unwrap();
    let erste_batch = import_bank(&home, Bank::Erste, erste(&erste_row("Zakup sklep", "-40,50")), &[]);
    let alior_batch = import_bank(&home, Bank::Alior, alior(ALIOR_FIRST, &alior_row("10-02-2030", "-15,00", ALIOR_FIRST, "")), &[]);
    let card = "Card Payment,Current,2030-02-03 10:00:00,2030-02-04 09:00:00,Shop Example,-10.00,0.50,PLN,COMPLETED,89.50\n";
    let revolut_text = format!("Type,Product,Started Date,Completed Date,Description,Amount,Fee,Currency,State,Balance\n{card}");
    let revolut_batch = import_bank(&home, Bank::Revolut, revolut_text, &[(0, Some(revolut))]);
    assert_eq!(home.texts("SELECT DISTINCT bank FROM import_rows ORDER BY bank"), ["alior", "erste", "pekao", "revolut"]);
    let balances = home.balances();

    let rebuild = include_str!("../../../migrations/0012_revolut_bank.sql");
    home.run(&format!("PRAGMA foreign_keys = OFF; BEGIN; {rebuild} DROP TABLE bank_categories; DROP TABLE trip_cost_lines; PRAGMA user_version = 22; COMMIT; PRAGMA foreign_keys = ON;"));
    let before = home.everything();
    assert!(before.iter().any(|(name, rows)| name == "sqlite_sequence" && rows.iter().any(|row| row[0] == SqlValue::Text("import_batches".into()) && row[1] == SqlValue::Integer(undone + 3))));

    let profile = home.profile();
    crate::profiles::open_active(&home.db, &home.root, &profile).unwrap();
    assert_eq!(home.number("PRAGMA user_version"), crate::db::schema_version());
    assert_eq!(home.number("SELECT COUNT(*) FROM pragma_foreign_key_check"), 0);
    assert_eq!(home.texts("PRAGMA integrity_check"), ["ok"]);
    assert!(home.everything() == with_new_columns(&before));
    let indexes = home.texts("SELECT name FROM sqlite_master WHERE type = 'index' AND tbl_name = 'import_rows' ORDER BY name");
    assert_eq!(indexes, ["idx_import_rows_account", "idx_import_rows_batch", "idx_import_rows_key", "idx_import_rows_refund", "idx_import_rows_transaction"]);
    assert_eq!(home.balances(), balances);

    for batch in [revolut_batch, alior_batch, erste_batch, pekao_batch] {
        batches::undo_import(&home.db, batch).unwrap();
    }
    assert_eq!(home.number("SELECT COUNT(*) FROM import_rows") + home.number("SELECT COUNT(*) FROM transactions"), 0);
    let ubs = home.account("UBS", "CHF", "2030-01-01", OWN);
    home.run("INSERT INTO exchange_rates (currency, date, rate) VALUES ('CHF', '2030-01-01', 4.5)");
    assert_eq!(import_bank(&home, Bank::Ubs, account_file(&two_rows()), &[]), revolut_batch + 1);
    assert_eq!(home.texts("SELECT DISTINCT bank || ' ' || account_id FROM import_rows"), [format!("ubs {ubs}")]);
}

#[test]
fn a_collective_order_in_two_files_gives_its_payments_or_its_total_once() {
    let ubs = Ubs::new("ubs-order-two-files");
    let adds_up = account_file(&order("-100.00", &["30.00", "70.00"]));
    let differs = account_file(&order("-100.00", &["30.00", "60.00"]));
    assert_eq!(ubs.amounts(&[adds_up.clone(), differs.clone()]), (vec![-3000, -7000, -100], 2, 0));
    assert_eq!(ubs.amounts(&[differs, adds_up]), (vec![-10000, -100], 3, 0));
}

#[test]
fn a_card_balance_carried_over_is_ignored_like_the_summary_lines() {
    let carried = "0000 0000 0001;;ANNA MUSTER;;Balance carried over;;;;;CHF;250.00;;\n".to_string();
    let card = card_file(&[carried, card_line("4.2.2030", "TEST", "", "1.00", "", "5.2.2030")]);
    let read = parsed(Bank::Ubs, &card);
    assert_eq!((read.rows.len(), read.left_out.len()), (1, 0));
}
