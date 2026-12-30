use super::household::*;
use super::*;
use crate::bank_import::batches;
use crate::bank_import::session::{ImportView, NumberStatus, Review, RowView};
use serde_json::{Value, json};

const ENGLISH_HEADER: &str = "Type,Product,Started Date,Completed Date,Description,Amount,Fee,Currency,State,Balance\n";
const POLISH_HEADER: &str = "Rodzaj,Produkt,Data rozpoczęcia,Data zrealizowania,Opis,Kwota,Opłata,Waluta,State,Saldo\n";
const INVALID_CHOICE: &str = "import_choice_invalid";

fn english() -> String {
    [
        ENGLISH_HEADER,
        "Card Payment,Current,2030-02-03 10:00:00,2030-02-04 09:00:00,Shop Example,-10.00,0.50,PLN,COMPLETED,89.50\n",
        "Exchange,Current,2030-02-05 12:00:00,2030-02-05 12:00:01,Exchanged to EUR,-45.00,0.00,PLN,COMPLETED,44.50\n",
        "Exchange,Current,2030-02-05 12:00:00,2030-02-05 12:00:01,Exchanged to EUR,10.00,0.00,EUR,COMPLETED,10.00\n",
        "Card Payment,Current,2030-02-06 08:00:00,,\"Cafe, Example\",-3.00,0.00,EUR,REVERTED,\n",
        "Topup,Current,2030-02-07 08:00:00,2030-02-07 08:00:00,Top-up by card,20.00,0.00,PLN,COMPLETED,64.50\n",
        "Exchange,Current,2030-02-08 09:00:00,2030-02-08 09:00:00,Exchanged to USD,-5.00,0.10,EUR,COMPLETED,4.90\n",
    ]
    .concat()
}

fn polish() -> String {
    [
        POLISH_HEADER,
        "Płatność kartą,Bieżące,2030-02-03 10:00:00,2030-02-04 09:00:00,Shop Example,-10.00,0.50,PLN,ZAKOŃCZONO,89.50\n",
        "Wymiana,Bieżące,2030-02-05 12:00:00,2030-02-05 12:00:01,Wymieniono na EUR,-45.00,0.00,PLN,ZAKOŃCZONO,44.50\n",
        "Zasilenie,Bieżące,2030-02-07 08:00:00,2030-02-07 08:00:00,Zasilenie kartą,20.00,0.00,PLN,ZAKOŃCZONO,64.50\n",
        "Płatność kartą,Bieżące,2030-02-09 08:00:00,,Kiosk,-2.00,0.00,PLN,COFNIĘTO,\n",
        "Opłata,Bieżące,2030-02-10 08:00:00,2030-02-10 08:00:00,Opłata za plan,-1.00,0.00,PLN,ZAKOŃCZONO,63.50\n",
    ]
    .concat()
}

fn numbers(choices: &[(usize, Option<i64>)]) -> Value {
    let choices: Vec<Value> = choices.iter().map(|(number, account)| json!({ "number_id": number, "account_id": account })).collect();
    json!({ "numbers": choices, "groups": [] })
}

fn review(view: &ImportView) -> &Review {
    view.review.as_ref().unwrap()
}

fn row(view: &ImportView, amount: i64, currency: &str) -> Value {
    let found: Vec<&RowView> = review(view).rows.iter().filter(|row| row.amount == amount && row.currency == currency).collect();
    assert_eq!(found.len(), 1, "{amount} {currency}");
    serde_json::to_value(found[0]).unwrap()
}

fn id(row: &Value) -> usize {
    row["id"].as_u64().unwrap() as usize
}

fn saved_links(home: &Household) -> Vec<String> {
    home.texts("SELECT number || '=' || COALESCE(account_id, 'skip') FROM bank_accounts WHERE number LIKE 'REVOLUT:%' ORDER BY number")
}

struct Revolut {
    home: Household,
    pln: i64,
    eur: i64,
}

impl Revolut {
    fn new(name: &str) -> Revolut {
        let home = Household::new(name);
        let pln = home.account("Revolut PLN", "PLN", "2030-01-01", "");
        let eur = home.account("Revolut EUR", "EUR", "2030-01-01", "");
        Revolut { home, pln, eur }
    }
}

impl std::ops::Deref for Revolut {
    type Target = Household;

    fn deref(&self) -> &Household {
        &self.home
    }
}

#[test]
fn both_languages_are_read_by_the_header_and_other_files_are_refused() {
    let read = parsed(Bank::Revolut, &english());
    assert_eq!(read.numbers, ["REVOLUT:PLN", "REVOLUT:EUR"]);
    assert_eq!(read.left_out.len(), 1);
    let amounts: Vec<(i64, &str, &str, &str)> =
        read.rows.iter().map(|row| (row.amount, row.currency.as_str(), row.transaction_date.as_str(), row.booking_date.as_str())).collect();
    assert_eq!(
        amounts,
        [
            (-1050, "PLN", "2030-02-03", "2030-02-04"),
            (-4500, "PLN", "2030-02-05", "2030-02-05"),
            (1000, "EUR", "2030-02-05", "2030-02-05"),
            (2000, "PLN", "2030-02-07", "2030-02-07"),
            (-510, "EUR", "2030-02-08", "2030-02-08"),
        ]
    );
    assert_eq!(read.rows[0].fields[5..7], ["-10.00".to_string(), "0.50".to_string()]);
    assert!(read.rows.iter().all(|row| row.own_number.as_deref() == Some(&format!("REVOLUT:{}", row.currency)[..])));

    let read = parsed(Bank::Revolut, &polish());
    assert_eq!((read.numbers, read.left_out.len(), read.rows.len()), (vec!["REVOLUT:PLN".to_string()], 1, 4));
    assert_eq!(read.rows[3].amount, -100);

    assert_eq!(rejected(Bank::Revolut, &pekao("")), Reject::other_bank(Bank::Pekao));
    assert_eq!(rejected(Bank::Pekao, &english()), Reject::other_bank(Bank::Revolut));
    assert_eq!(rejected(Bank::Erste, &polish()), Reject::other_bank(Bank::Revolut));
    assert_eq!(rejected(Bank::Revolut, &english().replace(',', ";")), Reject::file("bank_file_mismatch"));
    assert_eq!(rejected(Bank::Revolut, &english().replace("-10.00", "abc")), Reject::row("bank_row_amount", 2));
    assert_eq!(rejected(Bank::Revolut, &english().replace("2030-02-04 09:00:00", "04.02.2030")), Reject::row("bank_row_date", 2));
    assert_eq!(rejected(Bank::Revolut, &english().replace(",PLN,COMPLETED,89.50", ",PLN,COMPLETED")), Reject::row("bank_row_columns", 2));
}

#[test]
fn an_import_of_both_languages_keeps_each_row_once_and_joins_the_exchange() {
    for (name, files) in [("revolut-english-first", [english(), polish()]), ("revolut-polish-first", [polish(), english()])] {
        import_both_languages(name, &files);
    }
}

fn import_both_languages(name: &str, files: &[String]) {
    let home = Revolut::new(name);
    let view = home.start(Bank::Revolut, files);
    let mut shown: Vec<(&str, NumberStatus, usize)> = view.numbers.iter().map(|number| (number.last_four.as_str(), number.status, number.rows)).collect();
    shown.sort();
    assert_eq!(shown, [("EUR", NumberStatus::New, 2), ("PLN", NumberStatus::New, 7)]);
    let pln_first = view.numbers[0].last_four == "PLN";
    let (pln_number, eur_number) = if pln_first { (0, 1) } else { (1, 0) };
    let accounts: Vec<(&str, Option<&str>)> = view.accounts.iter().map(|account| (account.name.as_str(), account.last_four.as_deref())).collect();
    assert!(accounts.contains(&("Revolut PLN", None)));

    let view = home.save(view.token, numbers(&[(pln_number, Some(home.pln)), (eur_number, Some(home.eur))])).unwrap();
    let summary = &review(&view).summary;
    assert_eq!((summary.repeated, summary.not_completed), (3, 2));
    assert_eq!(review(&view).rows.len(), 6);
    let outgoing = row(&view, -4500, "PLN");
    let incoming = row(&view, 1000, "EUR");
    assert_eq!(outgoing["counterparty_number"], "EUR");
    assert_eq!((outgoing["state"].as_str(), incoming["state"].as_str()), (Some("paired"), Some("paired")));
    assert_eq!(incoming["suggestion"], json!({ "decision": "pair", "pair_row_id": id(&outgoing) }));
    let single = row(&view, -510, "EUR");
    assert_eq!((single["state"].as_str(), single["pairs"].as_array().unwrap().len(), single["counterparty_number"].as_str()), (Some("new"), 0, Some("")));

    let decisions = [
        category(id(&row(&view, -1050, "PLN")), home.food),
        json!({ "row_id": id(&outgoing), "description": "Exchange", "decision": "pair", "pair_row_id": id(&incoming) }),
        category(id(&row(&view, 2000, "PLN")), home.salary),
        category(id(&single), home.food),
        category(id(&row(&view, -100, "PLN")), home.food),
    ];
    let saved = home.decide(view.token, &decisions).unwrap();
    assert_eq!((saved.expenses, saved.income, saved.transfers, saved.numbers_linked), (3, 1, 1, 2));
    assert!(home.transactions().contains(&format!("transfer 2030-02-05 {} 4500 {} 1000 1.0 Exchange", home.pln, home.eur)));
    assert_eq!(saved_links(&home), [format!("REVOLUT:EUR={}", home.eur), format!("REVOLUT:PLN={}", home.pln)]);
    let raw = home.texts("SELECT raw FROM import_rows WHERE amount = -1050");
    assert!(raw[0].contains("\"-10.00\",\"0.50\""));

    for files in [vec![english(), polish()], vec![polish()], vec![polish(), english()]] {
        let again = home.start(Bank::Revolut, &files);
        assert!(again.numbers.iter().all(|number| number.locked));
        assert!(review(&again).rows.is_empty());
        assert_eq!(review(&again).summary.not_completed, if files.len() == 2 { 2 } else { 1 });
    }
}

#[test]
fn an_exchange_to_a_currency_that_is_not_imported_is_one_row() {
    let home = Revolut::new("revolut-not-imported");
    let view = home.start(Bank::Revolut, &[english()]);
    let view = home.save(view.token, numbers(&[(0, Some(home.pln)), (1, None)])).unwrap();
    let outgoing = row(&view, -4500, "PLN");
    assert_eq!((outgoing["state"].as_str(), outgoing["suggestion"].is_null()), (Some("new"), true));
    assert_eq!(review(&view).summary.not_imported[0].rows, 2);
    assert!(review(&view).rows.iter().all(|row| row.currency == "PLN"));
}

#[test]
fn a_currency_link_is_locked_once_saved_and_a_skipped_one_can_be_changed() {
    let home = Revolut::new("revolut-links");
    let files = [english()];
    let view = home.start(Bank::Revolut, &files);
    let view = home.save(view.token, numbers(&[(0, Some(home.pln)), (1, None)])).unwrap();
    let decisions: Vec<Value> = review(&view).rows.iter().map(|row| skip(row.id)).collect();
    home.decide(view.token, &decisions).unwrap();
    assert_eq!(saved_links(&home), ["REVOLUT:EUR=skip".to_string(), format!("REVOLUT:PLN={}", home.pln)]);
    assert_eq!(home.with(|conn| crate::bank_import::numbers::saved_number(conn, home.pln)).unwrap(), None);

    let again = home.start(Bank::Revolut, &files);
    let flags = |view: &ImportView| view.numbers.iter().map(|number| (number.status, number.locked, number.pending)).collect::<Vec<_>>();
    assert_eq!(flags(&again), [(NumberStatus::Linked, true, false), (NumberStatus::Skipped, false, false)]);
    assert_eq!(home.save(again.token, numbers(&[(0, Some(home.eur))])).unwrap_err(), INVALID_CHOICE);
    let switched = home.save(again.token, numbers(&[(1, Some(home.eur))])).unwrap();
    assert_eq!(flags(&switched)[1], (NumberStatus::Linked, false, true));
    let decisions: Vec<Value> = review(&switched).rows.iter().map(|row| skip(row.id)).collect();
    assert_eq!(decisions.len(), 2);
    home.decide(again.token, &decisions).unwrap();
    assert_eq!(saved_links(&home), [format!("REVOLUT:EUR={}", home.eur), format!("REVOLUT:PLN={}", home.pln)]);
    assert!(home.start(Bank::Revolut, &files).numbers.iter().all(|number| number.locked));
}

fn pekao_line(date: &str, amount: &str, own: &str, other: &str) -> String {
    let (source, target) = if amount.starts_with('-') { (own, other) } else { (other, own) };
    format!("28.02.2030;{date}.02.2030;;;'{source};'{target};Przelew;{amount};PLN;;PRZELEW\n")
}

#[test]
fn the_revolut_migration_keeps_every_import_and_then_takes_revolut_rows() {
    let home = Revolut::new("revolut-migration");
    let savings = home.account("Savings", "PLN", "2030-01-01", PEKAO_OTHER);
    let before_import = home.balances();
    let rows = [pekao_line("11", "-10,00", PEKAO_FIRST, ""), pekao_line("12", "-50,00", PEKAO_FIRST, PEKAO_OTHER), pekao_line("12", "50,00", PEKAO_OTHER, PEKAO_FIRST)];
    let pair = json!({ "row_id": 1, "description": "Move", "decision": "pair", "pair_row_id": 2 });
    let batch = home.import(&rows, &[category(0, home.food), pair]);
    assert!(home.transactions().contains(&format!("transfer 2030-02-12 {} 5000 {savings} 5000 1.0 Move", home.main)));
    let before = home.everything();

    let rebuild = include_str!("../../../migrations/0012_revolut_bank.sql");
    let old_rebuild = rebuild.replace(", 'revolut'", "");
    assert_ne!(old_rebuild, rebuild);
    home.run(&format!("PRAGMA foreign_keys = OFF; BEGIN; {old_rebuild} DROP TABLE bank_categories; DROP TABLE trip_cost_lines; PRAGMA user_version = 11; COMMIT; PRAGMA foreign_keys = ON;"));
    let refused = home.with(|conn| conn.execute("INSERT INTO import_batches (bank, files) VALUES ('revolut', '[]')", []).unwrap_err());
    assert_eq!(refused.sqlite_extended_error_code(), Some(rusqlite::ffi::SQLITE_CONSTRAINT_CHECK));
    assert!(super::ubs::with_new_columns(&home.everything()) == before);
    let trips = include_str!("../../../migrations/0020_trips.sql").replace('\r', "");
    let trip_view = &trips[trips.find("CREATE VIEW line_values").unwrap()..trips.find("INSERT INTO settings").unwrap()];
    home.run(&format!(
        "PRAGMA foreign_keys = OFF; BEGIN; DROP VIEW line_values; DROP INDEX transaction_lines_trip; ALTER TABLE transaction_lines DROP COLUMN trip_id; DROP INDEX idx_refunds_excess; DROP INDEX idx_refunds_trip_settlement; ALTER TABLE refunds DROP COLUMN excess_transaction_id; ALTER TABLE refunds DROP COLUMN trip_settlement_id; DROP TABLE trip_settlements; DROP TABLE trip_cost_shares; DROP TABLE trip_costs; DROP TABLE trip_participants; DROP TABLE trips; DELETE FROM categories WHERE scope IN ('trip', 'trip_group'); DELETE FROM settings WHERE key = 'module_trips'; {} COMMIT; PRAGMA foreign_keys = ON;",
        trip_view.replace(",\n    l.trip_id", "")
    ));
    home.run("DROP INDEX idx_categories_fuel; ALTER TABLE categories DROP COLUMN fuel; DROP TABLE vehicle_readings; ALTER TABLE assets DROP COLUMN created_at; DROP INDEX idx_assets_account; ALTER TABLE assets DROP COLUMN account_id; ALTER TABLE assets DROP COLUMN investment_type_id; ALTER TABLE assets DROP COLUMN purchase_transaction_id; DROP TABLE investment_types; ALTER TABLE asset_valuations DROP COLUMN included_moves;");

    let profile = home.profile();
    crate::profiles::open_active(&home.db, &home.root, &profile).unwrap();
    let backups = crate::maintenance::folder_in(&home.root, &profile, "backups");
    let names: Vec<String> = std::fs::read_dir(&backups).unwrap().map(|file| file.unwrap().file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(names.iter().filter(|name| name.ends_with("-before-0012.db")).count(), 1, "{names:?}");
    assert_eq!(home.number("PRAGMA user_version"), crate::db::schema_version());
    assert_eq!(home.number("SELECT COUNT(*) FROM pragma_foreign_key_check"), 0);
    assert_eq!(home.texts("PRAGMA integrity_check"), ["ok"]);
    home.run("UPDATE categories SET fuel = 1 WHERE scope = 'vehicle' AND sort_order = 0;");
    assert!(home.everything() == before);
    let indexes = home.texts("SELECT name FROM sqlite_master WHERE type = 'index' AND tbl_name = 'import_rows' ORDER BY name");
    assert_eq!(indexes, ["idx_import_rows_account", "idx_import_rows_batch", "idx_import_rows_key", "idx_import_rows_refund", "idx_import_rows_transaction"]);

    batches::undo_import(&home.db, batch).unwrap();
    assert_eq!((home.balances(), home.number("SELECT COUNT(*) FROM import_rows")), (before_import, 0));

    let view = home.start(Bank::Revolut, &[english()]);
    let view = home.save(view.token, numbers(&[(0, Some(home.pln)), (1, None)])).unwrap();
    let decisions: Vec<Value> = review(&view).rows.iter().map(|row| category(row.id, if row.amount < 0 { home.food } else { home.salary })).collect();
    let saved = home.decide(view.token, &decisions).unwrap();
    assert_eq!(saved.batch_id, Some(batch + 1));
    assert_eq!(home.texts("SELECT DISTINCT bank FROM import_rows"), ["revolut"]);
    assert_eq!(home.number("SELECT COUNT(*) FROM import_rows"), 3);
}
