use super::household::*;
use super::*;
use crate::bank_import::bank_data::{self, Source};
use crate::bank_import::{change_row_account, refund_options, with_import};
use crate::commands::{LineInput, TransactionInput, find_transactions, read_transactions, save_transaction, single_transaction};
use rusqlite::Connection;
use serde_json::{Value, json};
use std::time::{Duration, Instant};

const EXPIRED: &str = "import_expired";

fn row(id: usize, error: &str) -> String {
    format!("import_row|{id}|{error}")
}

fn details(conn: &mut Connection, id: i64) -> Value {
    serde_json::to_value(single_transaction(conn, id).unwrap()).unwrap()
}

#[test]
fn every_kind_of_decision_is_saved_with_the_original_bank_row() {
    let home = Household::new("save-all");
    let (bought, lines) = home.purchase(home.main, "2030-02-01", &[3000, 5000]);
    let rows = [
        line("11", "-10,00", "PLN", PEKAO_FIRST, "\"Sklep\"  Test", "Zakup  na 42 1140 0000 0000 0000 0000 0001"),
        main_line("12", "200,00", "Pensja"),
        main_line("13", "-30,00", "Bankomat"),
        main_line("14", "40,00", "Wpłata"),
        main_line("15", "4,00", "Zwrot za nowy"),
        main_line("16", "50,00", "Zwrot za stary"),
        main_line("17", "-1,00", "Pomijam"),
        line("18", "-2,00", "EUR", PEKAO_FIRST, "", "Inna waluta"),
        main_line("19", "0,00", "Zero"),
    ];
    let token = home.start(Bank::Pekao, &[pekao(&rows.concat())]).token;
    let before = home.balances();
    let decisions = [
        category(0, home.food),
        category(1, home.salary),
        transfer(2, home.cash, None),
        transfer(3, home.cash, Some(999)),
        refund_of_row(4, 0),
        refund(5, (bought, lines[1])),
        skip(6),
        skip(7),
    ];
    let saved = home.decide(token, &decisions).unwrap();
    assert_eq!((saved.batch_id, saved.expenses, saved.income, saved.transfers, saved.refunds, saved.skipped), (Some(1), 1, 1, 2, 2, 2));
    assert_eq!((saved.summary.zero_amount, saved.summary.not_imported.len(), saved.summary.before_opening.len()), (1, 0, 0));
    let Household { main, cash, .. } = home;
    assert_eq!(home.transactions()[1..], [
        format!("expense 2030-02-11 {main} 1000 - - 1.0 Row 0"),
        format!("income 2030-02-12 {main} 20000 - - 1.0 Row 1"),
        format!("transfer 2030-02-13 {main} 3000 {cash} 3000 1.0 Move"),
        format!("transfer 2030-02-14 {cash} 4000 {main} 4000 1.0 Move"),
    ]);
    assert_eq!(before, ["Main -7900", "Euro 100", "Cash 100"]);
    assert_eq!(home.balances(), ["Main 17500", "Euro 100", "Cash -900"]);
    assert_eq!(home.texts("SELECT concat_ws(' ', transaction_id, date) FROM refunds ORDER BY id"), ["1 2030-02-16", "2 2030-02-15"]);
    assert_eq!(home.texts("SELECT concat_ws(' ', line_id, amount) FROM refund_lines ORDER BY refund_id"), [format!("{} 5000", lines[1]), "3 400".into()]);
    assert_eq!(home.links(), [
        "1 created 2 -", "2 created 3 -", "3 created 4 -", "4 created 5 -", "5 refund - 2", "6 refund - 1", "7 skipped - -", "8 skipped - -",
    ]);
    assert_eq!(home.texts("SELECT concat_ws(' ', account_id, booking_date, transaction_date, amount, currency) FROM import_rows WHERE id IN (1, 4, 8) ORDER BY id"), [
        format!("{main} 2030-02-28 2030-02-11 -1000 PLN"),
        format!("{main} 2030-02-28 2030-02-14 4000 PLN"),
        format!("{main} 2030-02-28 2030-02-18 -200 EUR"),
    ]);
    let stored: Vec<String> = serde_json::from_str(&home.texts("SELECT raw FROM import_rows WHERE id = 1")[0]).unwrap();
    assert_eq!(stored, parsed(Bank::Pekao, &pekao(&rows[0])).rows[0].fields);
    assert_eq!(home.texts("SELECT counterparty || '|' || counterparty_number || '|' || title FROM import_rows WHERE id = 1"), [
        "\"Sklep\"  Test|'42114000000000000000000001|Zakup  na 42 1140 0000 0000 0000 0000 0001",
    ]);
    assert_eq!(home.number("SELECT COUNT(*) FROM transactions WHERE import_batch_id = 1"), 4);
    assert_eq!(home.view(token).unwrap_err(), EXPIRED);
}

#[test]
fn batch_file_names_keep_only_four_digits_of_long_numbers() {
    let home = Household::new("save-files");
    let path = home.root.join(format!("history_{PEKAO_FIRST}.csv"));
    std::fs::write(&path, pekao(&main_line("11", "-1,00", "A"))).unwrap();
    let (profile, token) = crate::bank_import::begin(&home.db).unwrap();
    crate::bank_import::load(&home.db, &profile, token, Bank::Pekao, &[path], TODAY).unwrap();
    home.decide(token, &[skip(0)]).unwrap();
    assert_eq!(home.texts("SELECT files FROM import_batches"), ["[\"history_0001.csv\"]"]);
}

#[test]
fn transfers_between_currencies_take_the_bank_amount_and_the_entered_amount() {
    let home = Household::new("save-currencies");
    let euro_line = |date: &str, amount: &str| line(date, amount, "EUR", PEKAO_EURO, "", "Wymiana");
    let token = home.pekao(&[euro_line("09", "-10,00"), euro_line("11", "20,00"), main_line("12", "-90,00", "A"), main_line("13", "45,00", "B")]);
    home.decide(token, &[
        transfer(0, home.main, Some(4100)),
        transfer(1, home.main, Some(8800)),
        transfer(2, home.euro, Some(2000)),
        transfer(3, home.euro, Some(1000)),
    ])
    .unwrap();
    let Household { main, euro, .. } = home;
    assert_eq!(home.transactions(), [
        format!("transfer 2030-02-09 {euro} 1000 {main} 4100 4.0 Move"),
        format!("transfer 2030-02-11 {main} 8800 {euro} 2000 1.0 Move"),
        format!("transfer 2030-02-12 {main} 9000 {euro} 2000 1.0 Move"),
        format!("transfer 2030-02-13 {euro} 1000 {main} 4500 4.5 Move"),
    ]);
    assert_eq!(home.texts("SELECT concat_ws(' ', account_id, amount, currency, transaction_id) FROM import_rows ORDER BY id"), [
        format!("{euro} -1000 EUR 1"),
        format!("{euro} 2000 EUR 2"),
        format!("{main} -9000 PLN 3"),
        format!("{main} 4500 PLN 4"),
    ]);
    assert_eq!(home.balances(), ["Main -9100", "Euro 2100", "Cash 100"]);
}

#[test]
fn every_refused_decision_changes_nothing_and_the_review_stays_usable() {
    let home = Household::new("save-refused");
    let old = home.account("Old", "PLN", "2030-01-01", "");
    home.run(&format!(
        "UPDATE accounts SET archived_at = '2030-02-01' WHERE id = {old};
         INSERT INTO categories (id, kind, expense_class, name, archived_at) VALUES (900, 'expense', 'operating', 'Closed', '2030-02-01');
         INSERT INTO assets (id, kind, role, name, currency, archived_at) VALUES (2, 'real_estate', 'rental', 'Sold', 'PLN', '2030-02-01')"
    ));
    let (bought, lines) = home.purchase(home.main, "2030-02-01", &[3000, 5000]);
    let (later, later_lines) = home.purchase(home.main, "2030-02-20", &[5000]);
    let (foreign, foreign_lines) = home.purchase(home.euro, "2030-02-01", &[5000]);
    home.run(&format!("INSERT INTO transactions (id, kind, date, account_id, amount, rate_to_base) VALUES (90, 'income', '2030-02-01', {}, 5000, 1)", home.main));
    let group = home.number("SELECT id FROM categories WHERE scope = 'property_group'");
    let token = home.pekao(&[
        main_line("04", "-10,00", "A"),
        main_line("12", "40,00", "B"),
        line("13", "-5,00", "EUR", PEKAO_FIRST, "", "C"),
    ]);
    let before = home.everything();
    let expense = category(0, home.food);
    let cases: Vec<([Value; 2], usize, &str)> = vec![
        ([category(0, home.salary), category(1, home.salary)], 0, "category_kind_mismatch"),
        ([expense.clone(), category(1, home.food)], 1, "category_kind_mismatch"),
        ([category(0, 900), skip(1)], 0, "import_category_unavailable"),
        ([category(0, 999), skip(1)], 0, "import_category_unavailable"),
        ([category(0, group), skip(1)], 0, "invalid_category"),
        ([category(0, home.power), skip(1)], 0, "property_required"),
        ([on_property(0, home.food, 1), skip(1)], 0, "property_category_required"),
        ([on_property(0, home.power, 2), skip(1)], 0, "asset_archived"),
        ([on_property(0, home.power, 77), skip(1)], 0, "unknown_asset"),
        ([transfer(0, home.main, None), skip(1)], 0, "same_account"),
        ([transfer(0, old, None), skip(1)], 0, "import_account_unavailable"),
        ([transfer(0, 999, None), skip(1)], 0, "import_account_unavailable"),
        ([transfer(0, home.cash, None), skip(1)], 0, "import_transfer_before_opening"),
        ([transfer(0, home.euro, None), skip(1)], 0, "import_other_amount_required"),
        ([expense.clone(), transfer(1, home.euro, Some(0))], 1, "import_other_amount_required"),
        ([expense.clone(), transfer(1, home.euro, Some(-1))], 1, "import_other_amount_required"),
        ([refund(0, (bought, lines[0])), skip(1)], 0, "import_refund_not_allowed"),
        ([refund_of_row(0, 1), skip(1)], 0, "import_refund_not_allowed"),
        ([expense.clone(), refund(1, (bought, 999))], 1, "refund_line_invalid"),
        ([expense.clone(), refund(1, (999, lines[0]))], 1, "not_found"),
        ([expense.clone(), refund(1, (90, lines[0]))], 1, "refund_only_expenses"),
        ([expense.clone(), refund(1, (later, later_lines[0]))], 1, "refund_before_purchase"),
        ([expense.clone(), refund(1, (foreign, foreign_lines[0]))], 1, "import_refund_currency"),
        ([skip(0), refund_of_row(1, 0)], 1, "import_refund_row_invalid"),
        ([expense.clone(), refund_of_row(1, 1)], 1, "import_refund_row_invalid"),
        ([expense.clone(), refund_of_row(1, 99)], 1, "import_refund_row_invalid"),
    ];
    for (decisions, id, error) in cases {
        let [first, second] = decisions;
        let decisions = [first, second, skip(2)];
        assert_eq!(home.decide(token, &decisions).unwrap_err(), row(id, error), "{decisions:?}");
        assert!(home.everything() == before, "{error}");
    }
    let currency = [expense.clone(), skip(1), category(2, home.food)];
    assert_eq!(home.decide(token, &currency).unwrap_err(), row(2, "import_row_other_currency"));
    for (decisions, id, error) in [
        (vec![expense.clone(), skip(2)], 1, "import_decision_missing"),
        (vec![expense.clone(), skip(1), skip(1), skip(2)], 1, "import_decision_invalid"),
        (vec![expense.clone(), skip(1), skip(2), skip(3)], 3, "import_decision_invalid"),
    ] {
        assert_eq!(home.decide(token, &decisions).unwrap_err(), row(id, error));
    }
    assert!(home.everything() == before);
    let saved = home.decide(token, &[on_property(0, home.power, 1), refund(1, (bought, lines[1])), skip(2)]).unwrap();
    assert_eq!((saved.expenses, saved.refunds, saved.skipped), (1, 1, 1));
    assert_eq!(home.texts("SELECT concat_ws(' ', category_id, asset_id) FROM transaction_lines ORDER BY id DESC LIMIT 1"), [format!("{} 1", home.power)]);
}

#[test]
fn refunds_above_what_is_left_book_the_excess_as_other_income_until_the_undo() {
    let home = Household::new("save-refunds");
    let (bought, lines) = home.purchase(home.main, "2030-02-01", &[3000, 5000]);
    let token = home.pekao(&[
        main_line("13", "6,00", "Zwrot"),
        main_line("13", "5,00", "Zwrot"),
        main_line("11", "-10,00", "Zakup"),
        main_line("14", "20,00", "Zwrot"),
        main_line("14", "15,00", "Zwrot"),
    ]);
    let counts = || home.number("SELECT (SELECT COUNT(*) FROM transactions) * 100 + (SELECT COUNT(*) FROM refunds)");
    let before = counts();
    let line = (bought, lines[0]);
    let saved = home.decide(token, &[refund_of_row(0, 2), refund_of_row(1, 2), category(2, home.food), refund(3, line), refund(4, line)]).unwrap();
    assert_eq!((saved.expenses, saved.refunds), (1, 4));
    assert_eq!(home.texts("SELECT concat_ws(' ', transaction_id, date) FROM refunds ORDER BY id"), ["1 2030-02-14", "1 2030-02-14", "3 2030-02-13", "3 2030-02-13"]);
    assert_eq!(home.texts("SELECT CAST(amount AS TEXT) FROM refund_lines ORDER BY refund_id"), ["2000", "1000", "600", "400"]);
    let excess = "SELECT concat_ws(' ', t.amount, c.name, t.date) FROM refunds r
                  JOIN transactions t ON t.id = r.excess_transaction_id JOIN transaction_lines l ON l.transaction_id = t.id JOIN categories c ON c.id = l.category_id ORDER BY r.id";
    assert_eq!(home.texts(excess), ["500 Inne przychody 2030-02-14", "100 Inne przychody 2030-02-13"]);
    assert_eq!(home.number("SELECT COUNT(*) FROM transactions WHERE kind = 'income' AND account_id = (SELECT account_id FROM transactions WHERE id = 1)"), 2);
    assert_eq!(home.number("SELECT SUM(amount) FROM line_values WHERE kind = 'expense'"), 8000 + 1000 - 3000 - 1000);
    assert_eq!(home.number("SELECT SUM(amount) FROM line_values WHERE kind = 'income'"), 600);
    let excess_id = home.number("SELECT excess_transaction_id FROM refunds WHERE id = 2");
    assert_eq!(home.with(|conn| crate::commands::remove_transaction(conn, excess_id)).unwrap_err(), "refund_excess_locked");
    crate::bank_import::batches::undo_import(&home.db, saved.batch_id.unwrap()).unwrap();
    assert_eq!(counts(), before);
    assert_eq!(home.number("SELECT COUNT(*) FROM transactions WHERE kind = 'income'"), 0);
}

#[test]
fn a_refund_before_its_new_purchase_or_after_today_is_refused() {
    let home = Household::new("save-refund-dates");
    let token = home.pekao(&[main_line("11", "5,00", "Zwrot"), main_line("12", "-10,00", "Zakup")]);
    assert_eq!(home.decide(token, &[refund_of_row(0, 1), category(1, home.food)]).unwrap_err(), row(0, "refund_before_purchase"));
    let decisions: Vec<_> = [refund_of_row(0, 1), category(1, home.food)].map(|value| serde_json::from_value(value).unwrap()).into();
    let save = |today: &str| crate::bank_import::save::save_import(&home.db, token, &decisions, today, no_fetch);
    assert_eq!(save("2030-02-11").unwrap_err(), row(0, "refund_purchase_in_future"));
    assert_eq!(save("today").unwrap_err(), "invalid_date");
    let (bought, lines) = home.purchase(home.main, "2030-02-01", &[3000]);
    let decisions: Vec<_> = [refund(0, (bought, lines[0])), skip(1)].map(|value| serde_json::from_value(value).unwrap()).into();
    let error = crate::bank_import::save::save_import(&home.db, token, &decisions, "2030-02-10", no_fetch).unwrap_err();
    assert_eq!(error, row(0, "refund_in_future"));
}

#[test]
fn data_changed_after_the_review_stops_the_save_and_names_the_row() {
    let changes: Vec<(&str, Box<dyn Fn(&Household) -> String>, &str)> = vec![
        ("archived", Box::new(|home| format!("UPDATE accounts SET archived_at = '2030-02-01' WHERE id = {}", home.main)), "import_row_changed"),
        ("opening", Box::new(|home| format!("UPDATE accounts SET opening_date = '2030-02-12' WHERE id = {}", home.main)), "import_row_changed"),
        ("currency", Box::new(|home| format!("UPDATE accounts SET currency = 'EUR' WHERE id = {}", home.main)), "import_row_changed"),
        ("unlinked", Box::new(|_| format!("DELETE FROM bank_accounts WHERE number = '{PEKAO_FIRST}'")), "import_row_changed"),
        ("not-imported", Box::new(|_| format!("UPDATE bank_accounts SET account_id = NULL WHERE number = '{PEKAO_FIRST}'")), "import_row_changed"),
        ("relinked", Box::new(|home| format!("UPDATE bank_accounts SET account_id = {} WHERE number = '{PEKAO_FIRST}'", home.cash)), "import_row_changed"),
        ("other-archived", Box::new(|home| format!("UPDATE accounts SET archived_at = '2030-02-01' WHERE id = {}", home.cash)), "import_account_unavailable"),
        ("other-opening", Box::new(|home| format!("UPDATE accounts SET opening_date = '2030-02-12' WHERE id = {}", home.cash)), "import_transfer_before_opening"),
        ("other-currency", Box::new(|home| format!("UPDATE accounts SET currency = 'EUR' WHERE id = {}", home.cash)), "import_row_changed"),
    ];
    for (name, change, error) in changes {
        let home = Household::new(&format!("changed-{name}"));
        let token = home.pekao(&[main_line("11", "-10,00", "A")]);
        home.run(&change(&home));
        let before = home.everything();
        assert_eq!(home.decide(token, &[transfer(0, home.cash, Some(5))]).unwrap_err(), row(0, error), "{name}");
        assert!(home.everything() == before, "{name}");
        assert!(home.view(token).is_ok(), "{name}");
    }

    let home = Household::new("changed-category");
    home.run("INSERT INTO categories (id, kind, expense_class, name) VALUES (901, 'expense', 'operating', 'Short')");
    let token = home.pekao(&[main_line("11", "-10,00", "A")]);
    home.run("DELETE FROM categories WHERE id = 901");
    assert_eq!(home.decide(token, &[category(0, 901)]).unwrap_err(), row(0, "import_category_unavailable"));
    home.run(&format!("UPDATE accounts SET opening_date = '2030-02-11' WHERE id = {}", home.main));
    assert!(home.decide(token, &[category(0, home.food)]).is_ok());
}

#[test]
fn rows_that_cannot_be_stored_are_only_counted_and_come_back() {
    let home = Household::new("only-counted");
    let archived = home.account("Archived", "PLN", "2030-01-01", "42249000000000000000000003");
    home.run(&format!("UPDATE accounts SET archived_at = '2030-02-01' WHERE id = {archived}"));
    home.run(&format!("UPDATE accounts SET opening_date = '2030-02-11' WHERE id = {}", home.main));
    home.skip_number(PEKAO_OTHER);
    let rows = [
        main_line("10", "-1,00", "Old"),
        main_line("11", "0,00", "Zero"),
        line("12", "-3,00", "PLN", "42249000000000000000000003", "", "Archived"),
        line("12", "-4,00", "PLN", PEKAO_OTHER, "", "Not imported"),
    ];
    let token = home.pekao(&rows);
    let before = home.everything();
    for id in 0..4 {
        assert_eq!(home.decide(token, &[skip(id)]).unwrap_err(), row(id, "import_row_changed"));
    }
    let saved = home.decide(token, &[]).unwrap();
    assert_eq!((saved.batch_id, saved.skipped, saved.summary.zero_amount), (None, 0, 1));
    assert_eq!(saved.summary.before_opening.iter().map(|entry| entry.rows).collect::<Vec<_>>(), [1]);
    assert_eq!(saved.summary.not_imported.iter().map(|entry| entry.rows).collect::<Vec<_>>(), [1, 1]);
    assert!(home.everything() == before);
    assert!(home.view(token).is_ok());

    home.run("UPDATE accounts SET opening_date = '2030-01-01', archived_at = NULL");
    let again = home.start(Bank::Pekao, &[pekao(&rows.concat())]);
    assert_eq!(again.review.unwrap().rows.iter().map(|row| row.id).collect::<Vec<_>>(), [0, 2]);
}

#[test]
fn alior_rows_are_stored_on_their_chosen_account_and_never_without_one() {
    let home = Household::new("alior-rows");
    let first = home.account("First", "PLN", "2030-01-01", ALIOR_FIRST);
    let late = home.account("Late", "PLN", "2030-02-11", ALIOR_SECOND);
    let card = |date: &str| alior_row(date, "-1,00", "", "");
    let text = alior(&format!("{ALIOR_FIRST}, {ALIOR_SECOND}"), &[card("10-02-2030"), card("12-02-2030"), card("13-02-2030")].concat());
    let view = home.start(Bank::Alior, &[text]);
    assert_eq!(home.decide(view.token, &[]).unwrap_err(), row(0, "import_row_account_required"));
    home.save(view.token, json!({ "numbers": [], "groups": [{ "group_id": 0, "account_id": late }] })).unwrap();
    assert_eq!(home.decide(view.token, &[skip(0), skip(1), skip(2)]).unwrap_err(), row(0, "import_row_changed"));
    change_row_account(&home.db, view.token, 1, first, TODAY).unwrap();
    home.run(&format!("UPDATE accounts SET archived_at = '2030-02-20' WHERE id = {first}"));
    let before = home.everything();
    assert_eq!(home.decide(view.token, &[skip(1), skip(2)]).unwrap_err(), row(1, "import_row_account_required"));
    assert!(home.everything() == before);
    home.run(&format!("UPDATE accounts SET archived_at = NULL WHERE id = {first}"));
    let saved = home.decide(view.token, &[category(1, home.food), skip(2)]).unwrap();
    assert_eq!((saved.expenses, saved.skipped, saved.summary.before_opening[0].rows), (1, 1, 1));
    assert_eq!(home.texts("SELECT concat_ws(' ', account_id, status) FROM import_rows ORDER BY id"), [format!("{first} created"), format!("{late} skipped")]);
}

#[test]
fn a_failure_in_the_middle_or_at_commit_changes_nothing_and_the_same_token_then_saves() {
    let home = Household::new("save-atomic");
    let (bought, lines) = home.purchase(home.main, "2030-02-01", &[3000]);
    let token = home.pekao(&[main_line("11", "-10,00", "A"), main_line("12", "5,00", "B"), main_line("13", "6,00", "C"), main_line("14", "-7,00", "D")]);
    let decisions = [category(0, home.food), refund_of_row(1, 0), refund(2, (bought, lines[0])), transfer(3, home.cash, None)];
    for trigger in [
        "BEFORE INSERT ON import_rows WHEN NEW.status = 'refund'",
        "BEFORE INSERT ON transactions WHEN NEW.kind = 'transfer'",
        "BEFORE INSERT ON refund_payouts WHEN (SELECT COUNT(*) FROM refund_payouts) = 1",
    ] {
        home.run(&format!("CREATE TRIGGER broken {trigger} BEGIN SELECT RAISE(ABORT, 'broken'); END"));
        let before = home.everything();
        assert!(home.decide(token, &decisions).unwrap_err().contains("broken"), "{trigger}");
        assert!(home.everything() == before, "{trigger}");
        home.run("DROP TRIGGER broken");
    }

    home.with(|conn| {
        conn.execute_batch("PRAGMA journal_mode = DELETE;").unwrap();
        conn.busy_timeout(Duration::ZERO).unwrap();
    });
    let before = home.everything();
    let reader = Connection::open(home.db.active.lock().unwrap().as_ref().unwrap().path.clone()).unwrap();
    reader.execute_batch("BEGIN; SELECT COUNT(*) FROM accounts;").unwrap();
    assert!(home.decide(token, &decisions).unwrap_err().contains("locked"));
    assert!(home.with(|conn| conn.is_autocommit()));
    reader.execute_batch("COMMIT;").unwrap();
    drop(reader);
    assert!(home.everything() == before);

    assert_eq!(home.decide(token, &decisions).unwrap().batch_id, Some(1));
    let after = home.everything();
    assert_eq!(home.decide(token, &decisions).unwrap_err(), EXPIRED);
    assert!(home.everything() == after);
}

#[test]
fn the_mark_stays_after_edits_and_the_bank_data_is_masked_and_complete() {
    let home = Household::new("mark");
    let (manual, lines) = home.purchase(home.main, "2030-02-01", &[3000]);
    let name = "Anna DE09 0000 0000 0000 0000 01";
    home.import(
        &[line("11", "-10,00", "PLN", PEKAO_FIRST, name, "Na 42114000000000000000000001"), main_line("12", "5,00", "Zwrot")],
        &[category(0, home.food), refund(1, (manual, lines[0]))],
    );
    let created = home.number("SELECT transaction_id FROM import_rows WHERE id = 1");
    let refund_id = home.number("SELECT refund_id FROM import_rows WHERE id = 2");
    let mark = |id: i64| home.with(|conn| details(conn, id))["imported"].clone();
    assert_eq!((mark(created), mark(manual)), (json!(true), json!(false)));
    let edit = TransactionInput {
        kind: "expense".into(),
        date: "2030-02-20".into(),
        description: "Edited".into(),
        account_id: home.cash,
        to_account_id: None,
        amount: 700,
        amount_to: None,
        lines: vec![LineInput { id: None, amount: 700, category_id: Some(home.food), asset_id: None, increases_asset_value: false, ..Default::default() }],
    };
    home.with(|conn| save_transaction(conn, Some(created), &edit)).unwrap();
    let marks = |rows: Vec<crate::commands::TransactionRow>| serde_json::to_value(rows).unwrap().as_array().unwrap().iter().map(|row| row["imported"].clone()).collect::<Vec<_>>();
    assert_eq!(marks(home.with(|conn| read_transactions(conn, Some("2030-02"), None)).unwrap()), [json!(true), json!(false)]);
    assert_eq!(marks(home.with(|conn| find_transactions(conn, "Edited", 5, None)).unwrap()), [json!(true)]);

    let data = home.with(|conn| bank_data::read(conn, Source::Transaction, created)).unwrap();
    assert_eq!(data.len(), 1);
    let shown = &data[0];
    assert_eq!((shown.bank, shown.account_name.as_str(), shown.amount, shown.currency.as_str()), (Bank::Pekao, "Main", -1000, "PLN"));
    assert_eq!((shown.booking_date.as_str(), shown.transaction_date.as_str(), shown.imported_on.len()), ("2030-02-28", "2030-02-11", 10));
    assert_eq!((shown.counterparty_number.as_str(), shown.columns.len(), shown.columns[4].name), ("****0001", 11, Some("Rachunek źródłowy")));
    let compact: String = serde_json::to_string(&data).unwrap().chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    for secret in [PEKAO_FIRST, PEKAO_OTHER, GERMAN] {
        assert!(!compact.contains(secret));
        assert!(home.texts("SELECT raw FROM import_rows WHERE id = 1")[0].replace(' ', "").contains(secret));
    }
    let refund_data = home.with(|conn| bank_data::read(conn, Source::Refund, refund_id)).unwrap();
    assert_eq!(refund_data.iter().map(|data| data.amount).collect::<Vec<_>>(), [500]);

    home.run(&format!("UPDATE import_rows SET status = 'linked', transaction_id = {manual}, refund_id = NULL WHERE id = 2"));
    assert_eq!((mark(manual), home.with(|conn| bank_data::read(conn, Source::Transaction, manual)).unwrap().len()), (json!(false), 1));
    home.run(&format!("UPDATE import_rows SET transaction_id = {manual} WHERE id = 1"));
    let both = home.with(|conn| bank_data::read(conn, Source::Transaction, manual)).unwrap();
    assert_eq!(both.iter().map(|data| data.amount).collect::<Vec<_>>(), [-1000, 500]);
}

#[test]
fn bank_data_without_a_header_has_columns_without_names() {
    let home = Household::new("erste-data");
    home.account("Erste", "PLN", "2030-01-01", ERSTE_OWN);
    let token = home.start(Bank::Erste, &[erste(&erste_row("Zakup", "-1,00"))]).token;
    home.decide(token, &[category(0, home.food)]).unwrap();
    let data = home.with(|conn| bank_data::read(conn, Source::Transaction, 1)).unwrap();
    assert_eq!((data[0].columns.len(), data[0].columns[2].name, data[0].columns[2].value.as_str()), (9, None, "Zakup"));
    assert_eq!(data[0].columns[4].value, "****0002");
}

#[test]
fn review_rows_have_a_masked_description_and_their_allowed_decisions() {
    let home = Household::new("review-rows");
    let cases = [
        ("Sklep", "Zakup", "Sklep - Zakup"),
        ("SKLEP  Test", "Zakup w sklep test", "Zakup w sklep test"),
        ("", "  Sam   tytuł ", "Sam tytuł"),
        ("Sam odbiorca", "", "Sam odbiorca"),
        ("", "", ""),
        ("Anna", "Na 42 1140 0000 0000 0000 0000 0001", "Anna - Na ****0001"),
        ("4211400000", "0000000001", "****0001"),
    ];
    let mut rows: Vec<String> = cases.iter().map(|(name, title, _)| line("11", "-1,00", "PLN", PEKAO_FIRST, name, title)).collect();
    rows.extend([main_line("11", "1,00", "In"), line("11", "1,00", "EUR", PEKAO_FIRST, "", "Other")]);
    let view = home.start(Bank::Pekao, &[pekao(&rows.concat())]);
    let found = serde_json::to_value(&view).unwrap()["review"]["rows"].clone();
    for (index, (_, _, expected)) in cases.iter().enumerate() {
        assert_eq!(found[index]["description"], *expected);
        assert_eq!((&found[index]["category_kind"], &found[index]["allowed"]), (&json!("expense"), &json!(["category", "transfer", "skip"])));
    }
    assert_eq!((&found[7]["category_kind"], &found[7]["allowed"]), (&json!("income"), &json!(["category", "transfer", "refund", "skip"])));
    assert_eq!((&found[8]["problem"], &found[8]["allowed"]), (&json!("other_currency"), &json!(["skip"])));
    assert_eq!(view.accounts.iter().find(|account| account.id == home.cash).unwrap().opening_date, "2030-02-05");
}

#[test]
fn refund_options_fit_the_rules_and_suggest_the_same_text_on_the_same_account() {
    let home = Household::new("refund-options");
    let (split, lines) = home.purchase(home.main, "2030-02-01", &[300, 5000, 600]);
    home.purchase(home.main, "2030-02-20", &[5000]);
    home.purchase(home.main, "2030-01-05", &[499]);
    home.purchase(home.euro, "2030-02-01", &[5000]);
    home.import(&[main_line("02", "-50,00", "SKLEP  test")], &[category(0, home.food)]);
    let imported = home.number("SELECT transaction_id FROM import_rows");
    home.run(&format!("UPDATE transactions SET description = 'Edited' WHERE id = {imported}"));
    let token = home.pekao(&[
        main_line("12", "5,00", "Sklep Test"),
        main_line("10", "-9,00", "sklep test"),
        main_line("11", "-9,00", "Other"),
        main_line("13", "-9,00", "Sklep test"),
        main_line("12", "-4,99", "Sklep test"),
    ]);
    let find = |query: &str, limit: usize| with_import(&home.db, token, |conn, import| refund_options::find(import, conn, 0, query, TODAY, limit)).unwrap();
    let ids = |options: &[refund_options::RefundOption]| options.iter().map(|o| (o.transaction_id, o.row_id, o.suggested)).collect::<Vec<_>>();
    let all = find("", 50);
    assert_eq!(ids(&all), [
        (None, Some(4), true),
        (None, Some(1), true),
        (Some(imported), None, true),
        (None, Some(2), false),
        (Some(split), None, false),
        (Some(split + 2), None, false),
    ]);
    assert_eq!(all[4].lines.iter().map(|line| (line.line_id, line.left)).collect::<Vec<_>>(), [(lines[0], 300), (lines[1], 5000), (lines[2], 600)]);
    assert_eq!(ids(&find("", 2)), ids(&all[..2]));
    assert_eq!(ids(&find("edited", 50)), ids(&all[2..3]));
    home.run(&format!("UPDATE transactions SET date = '2029-11-14' WHERE id = {imported}"));
    assert!(find("", 50).iter().any(|option| option.transaction_id == Some(imported) && option.suggested));
    home.run(&format!("UPDATE transactions SET date = '2029-11-13' WHERE id = {imported}"));
    assert!(find("", 50).iter().any(|option| option.transaction_id == Some(imported) && !option.suggested));

    for id in [1, 99] {
        let error = with_import(&home.db, token, |conn, import| refund_options::find(import, conn, id, "", TODAY, 5)).unwrap_err();
        assert_eq!(error, "import_choice_invalid");
    }
    let early = with_import(&home.db, token, |conn, import| refund_options::find(import, conn, 0, "", "2030-02-11", 5)).unwrap();
    assert!(early.is_empty());
}

#[test]
fn two_thousand_rows_are_reviewed_and_saved() {
    let home = Household::new("save-timing");
    let rows: String = (0..2000).map(|index| line("11", if index % 4 == 0 { "1,00" } else { "-10,00" }, "PLN", PEKAO_FIRST, "Sklep", &format!("Zakup {index}"))).collect();
    let started = Instant::now();
    let view = home.start(Bank::Pekao, &[pekao(&rows)]);
    let sent = serde_json::to_string(&view).unwrap().len();
    println!("2000 rows: review ready in {:?} ({sent} bytes)", started.elapsed());
    let decisions: Vec<Value> = (0..2000)
        .map(|id| match id % 4 {
            0 => refund_of_row(id, id + 1),
            1 | 2 => category(id, home.food),
            _ => transfer(id, home.cash, None),
        })
        .collect();
    let started = Instant::now();
    let options = with_import(&home.db, view.token, |conn, import| refund_options::find(import, conn, 0, "zakup", TODAY, 20)).unwrap();
    println!("2000 rows: refund options in {:?}", started.elapsed());
    assert_eq!(options.len(), 20);
    let started = Instant::now();
    let saved = home.decide(view.token, &decisions).unwrap();
    println!("2000 rows: saved in {:?}", started.elapsed());
    assert_eq!((saved.expenses, saved.transfers, saved.refunds), (1000, 500, 500));
    let started = Instant::now();
    crate::bank_import::batches::undo_import(&home.db, 1).unwrap();
    println!("2000 rows: import undone in {:?}", started.elapsed());
    assert_eq!(home.number("SELECT COUNT(*) FROM transactions"), 0);
}

#[test]
fn a_row_is_saved_on_a_vehicle_only_with_a_vehicle_category() {
    let home = Household::new("save-vehicle");
    home.run("INSERT INTO assets (id, kind, role, name, currency) VALUES (50, 'vehicle', 'vehicle', 'Car', 'PLN')");
    let fuel = home.number("SELECT id FROM categories WHERE scope = 'vehicle' ORDER BY sort_order LIMIT 1");
    let token = home.pekao(&[main_line("04", "-10,00", "Fuel station")]);
    assert_eq!(home.decide(token, &[on_property(0, home.food, 50)]).unwrap_err(), row(0, "vehicle_category_required"));
    assert_eq!(home.decide(token, &[category(0, fuel)]).unwrap_err(), row(0, "vehicle_required"));
    assert_eq!(home.decide(token, &[on_property(0, fuel, 50)]).unwrap().expenses, 1);
    assert_eq!(home.texts("SELECT concat_ws(' ', category_id, asset_id) FROM transaction_lines ORDER BY id DESC LIMIT 1"), [format!("{fuel} 50")]);
}
