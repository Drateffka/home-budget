use super::household::*;
use super::*;
use crate::assets::{DisposalInput, dispose_asset, undo_disposal};
use crate::bank_import::batches::{self, undo_import};
use crate::commands::{delete_account_and_import, merge, remove_category};
use crate::recurring;
use crate::refunds::{RefundInput, RefundPayoutInput, add_refund};

const CONFLICT: &str = "import_undo_conflict";
const EXPIRED: &str = "undo_expired";
const COUNTS: &str = "SELECT (SELECT COUNT(*) FROM transactions) || ' ' || (SELECT COUNT(*) FROM refunds) || ' ' || (SELECT COUNT(*) FROM import_rows)";

fn add_manual_refund(home: &Household, transaction_id: i64, line_id: i64) -> i64 {
    let payouts = vec![RefundPayoutInput { account_id: home.main, amount: 100, received: None }];
    let input = RefundInput { transaction_id, line_id, date: "2030-02-25".into(), payouts };
    home.with(|conn| add_refund(conn, &input, TODAY)).unwrap()
}

fn link_second_side(home: &Household, transaction: i64) {
    home.run(&format!(
        "INSERT INTO import_rows (batch_id, bank, account_id, account_number, row_key, booking_date, transaction_date, amount, currency, raw, status, transaction_id)
         SELECT batch_id, bank, {}, 'other number', 'other side', booking_date, transaction_date, -amount, currency, raw, 'linked', transaction_id
         FROM import_rows WHERE transaction_id = {transaction}",
        home.cash
    ));
}

#[test]
fn undoing_an_import_restores_everything_and_the_same_files_can_be_imported_again() {
    let home = Household::new("undo-import");
    let (bought, lines) = home.purchase(home.main, "2030-02-01", &[3000]);
    let before = (home.balances(), home.everything());
    let rows = [
        main_line("11", "-10,00", "A"),
        main_line("12", "5,00", "B"),
        main_line("13", "6,00", "C"),
        main_line("14", "-9,00", "D"),
        line("15", "-7,00", "EUR", PEKAO_EURO, "", "E"),
        main_line("16", "-1,00", "F"),
    ];
    let decisions = [
        category(0, home.food),
        refund_of_row(1, 0),
        refund(2, (bought, lines[0])),
        transfer(3, home.euro, Some(200)),
        category(4, home.food),
        skip(5),
    ];
    let batch = home.import(&rows, &decisions);
    let after = home.balances();
    assert_ne!(after, before.0);
    let created = home.number("SELECT MIN(transaction_id) FROM import_rows");
    home.run(&format!(
        "UPDATE transactions SET description = 'Edited', date = '2030-02-10' WHERE id = {created};
         INSERT INTO tags (id, name) VALUES (1, 'trip');
         INSERT INTO transaction_tags (transaction_id, tag_id) VALUES ({created}, 1);
         INSERT INTO bill_schedules (id, asset_id, category_id, frequency, due_day, active_from) VALUES (1, 1, {}, 'monthly', 10, '2030-01-01');
         INSERT INTO bill_payment_overrides (transaction_id, schedule_id, period) VALUES ({created}, 1, '2030-02');",
        home.power
    ));
    let session = home.pekao(&rows);
    undo_import(&home.db, batch).unwrap();
    assert_eq!(home.view(session).unwrap_err(), "import_expired");
    home.run("DELETE FROM tags; DELETE FROM bill_schedules");
    assert_eq!(home.balances(), before.0);
    let without_sequence = |mut found: Everything| {
        found.retain(|(name, _)| name != "sqlite_sequence");
        found
    };
    assert!(without_sequence(home.everything()) == without_sequence(before.1));

    let again = home.start(Bank::Pekao, &[pekao(&rows.concat())]);
    assert_eq!(again.review.as_ref().unwrap().rows.len(), 6);
    assert_eq!(home.decide(again.token, &decisions).unwrap().batch_id, Some(batch + 1));
    assert_eq!((home.balances(), home.texts(COUNTS)), (after, vec!["4 2 6".to_string()]));
}

#[test]
fn only_the_latest_import_can_be_undone_and_the_list_says_so() {
    let home = Household::new("undo-latest");
    let first = home.import(&[main_line("11", "-10,00", "A"), main_line("11", "-9,00", "B")], &[category(0, home.food), transfer(1, home.cash, None)]);
    let second = home.import(&[main_line("12", "-5,00", "C")], &[skip(0)]);
    let listed = || home.with(|conn| batches::list(conn)).unwrap().iter().map(|b| (b.id, b.created, b.can_undo)).collect::<Vec<_>>();
    assert_eq!(listed(), [(second, 0, true), (first, 2, false)]);
    let batch = &home.with(|conn| batches::list(conn)).unwrap()[0];
    assert_eq!((batch.bank, batch.files.clone(), batch.date.len()), (Bank::Pekao, vec!["file0.csv".to_string()], 10));
    let before = home.everything();
    for id in [first, 0, 99] {
        assert_eq!(undo_import(&home.db, id).unwrap_err(), "import_not_latest");
    }
    assert!(home.everything() == before);
    undo_import(&home.db, second).unwrap();
    assert_eq!(listed(), [(first, 2, true)]);
    undo_import(&home.db, first).unwrap();
    assert!(listed().is_empty());
    assert_eq!(undo_import(&home.db, first).unwrap_err(), "import_not_latest");
}

#[test]
fn a_refund_from_elsewhere_stops_the_undo_and_names_the_purchase() {
    let home = Household::new("undo-refund");
    let batch = home.import(&[main_line("11", "-10,00", "A"), main_line("12", "2,00", "B")], &[category(0, home.food), refund_of_row(1, 0)]);
    home.run("UPDATE transactions SET description = 'Shop | one'");
    let kept = home.delete_transaction(home.purchase(home.main, "2030-02-01", &[100]).0);
    let manual = add_manual_refund(&home, 1, 1);
    let before = home.everything();
    assert_eq!(undo_import(&home.db, batch).unwrap_err(), "import_undo_refund|2030-02-11|Shop | one");
    assert!(home.everything() == before);
    home.undo_deletion(kept).unwrap();
    home.delete_refund(manual);
    undo_import(&home.db, batch).unwrap();
    assert_eq!(home.texts(COUNTS), ["1 0 0"]);

    let purchase_batch = home.import(&[main_line("11", "-10,00", "A")], &[category(0, home.food)]);
    let purchase = home.number(&format!("SELECT id FROM transactions WHERE import_batch_id = {purchase_batch}"));
    let line = home.with(|conn| crate::commands::line_ids(conn, purchase)).unwrap()[0];
    let refund_batch = home.import(&[main_line("12", "2,00", "B")], &[refund(0, (purchase, line))]);
    assert_eq!(undo_import(&home.db, purchase_batch).unwrap_err(), "import_not_latest");
    undo_import(&home.db, refund_batch).unwrap();
    undo_import(&home.db, purchase_batch).unwrap();
    assert_eq!(home.texts(COUNTS), ["1 0 0"]);
}

#[test]
fn undo_keeps_linked_transactions_numbers_and_handled_occurrences() {
    let home = Household::new("undo-linked");
    let (manual, lines) = home.purchase(home.main, "2030-02-01", &[3000]);
    let manual_refund = add_manual_refund(&home, manual, lines[0]);
    let batch = home.import(&[main_line("11", "-10,00", "A"), main_line("12", "-30,00", "B"), main_line("13", "1,00", "C")], &[category(0, home.food), skip(1), skip(2)]);
    let created = home.number(&format!("SELECT id FROM transactions WHERE import_batch_id = {batch}"));
    home.run(&format!(
        "UPDATE import_rows SET status = 'linked', transaction_id = {manual} WHERE id = 2;
         UPDATE import_rows SET status = 'linked', refund_id = {manual_refund} WHERE id = 3;
         INSERT INTO recurring_rules (id, template, frequency, day, start_date, last_generated)
         SELECT 1, json_object('kind', 'expense', 'date', '2030-01-11', 'description', 'Gym', 'account_id', {main}, 'to_account_id', NULL, 'amount', 1000,
                'amount_to', NULL, 'lines', json('[{{\"amount\":1000,\"category_id\":{food},\"asset_id\":null}}]')), 'monthly', 11, '2030-01-11', '2030-01-11';
         INSERT INTO recurring_occurrences (rule_id, date, status, transaction_id) VALUES (1, '2030-02-11', 'created', {created});",
        main = home.main,
        food = home.food
    ));
    undo_import(&home.db, batch).unwrap();
    assert_eq!(home.texts(COUNTS), ["1 1 0"]);
    assert_eq!(home.texts("SELECT concat_ws(' ', date, status, COALESCE(transaction_id, '-')) FROM recurring_occurrences"), ["2030-02-11 created -"]);
    assert!(home.with(|conn| recurring::pending(conn, TODAY)).unwrap().is_empty());
    assert_eq!(home.with(|conn| recurring::confirm(conn, 1, "2030-02-11")).unwrap_err(), "already_handled");
    assert_eq!(home.number("SELECT COUNT(*) FROM bank_accounts"), 2);
}

#[test]
fn a_blocked_or_failed_import_undo_changes_nothing_and_keeps_the_undo_log() {
    let home = Household::new("undo-failed");
    let batch = home.import(&[main_line("11", "-10,00", "A"), main_line("12", "-9,00", "B")], &[category(0, home.food), category(1, home.food)]);
    let deleted = home.delete_transaction(1);
    let session = home.pekao(&[main_line("13", "-1,00", "C")]);
    home.run("CREATE TABLE note (transaction_id INTEGER REFERENCES transactions(id)); INSERT INTO note VALUES (2)");
    let before = home.everything();
    assert_eq!(undo_import(&home.db, batch).unwrap_err(), "import_undo_blocked");
    assert!(home.everything() == before);
    home.run("DELETE FROM note; UPDATE assets SET sale_transaction_id = 2");
    assert_eq!(undo_import(&home.db, batch).unwrap_err(), "sale_transaction_locked");
    home.run("UPDATE assets SET sale_transaction_id = NULL, purchase_transaction_id = 2");
    assert_eq!(undo_import(&home.db, batch).unwrap_err(), "sale_transaction_locked");
    home.run("UPDATE assets SET purchase_transaction_id = NULL");
    assert!(home.view(session).is_ok());
    home.undo_deletion(deleted).unwrap();
    assert_eq!(home.links(), ["1 created 1 -", "2 created 2 -"]);
    undo_import(&home.db, batch).unwrap();
}

#[test]
fn after_an_import_undo_a_deleted_transaction_or_refund_never_comes_back() {
    let rows = [main_line("11", "-10,00", "A"), main_line("12", "5,00", "B")];
    for delete_the_refund in [false, true] {
        let home = Household::new("undo-no-return");
        let decisions = [category(0, home.food), refund_of_row(1, 0)];
        let batch = home.import(&rows, &decisions);
        let other = home.delete_transaction(home.purchase(home.main, "2030-02-01", &[100]).0);
        let deleted = if delete_the_refund { home.delete_refund(1) } else { home.delete_transaction(1) };
        undo_import(&home.db, batch).unwrap();
        for token in [deleted, other] {
            assert_eq!(home.undo_deletion(token).unwrap_err(), EXPIRED);
        }
        assert_eq!(home.texts(COUNTS), ["0 0 0"]);
        home.import(&rows, &decisions);
        assert_eq!(home.undo_deletion(deleted).unwrap_err(), EXPIRED);
        assert_eq!((home.texts(COUNTS), home.balances()), (vec!["1 1 2".to_string()], vec!["Main -400".into(), "Euro 100".into(), "Cash 100".into()]));
    }
}

#[test]
fn undo_of_a_deletion_restores_exactly_the_same_links() {
    let home = Household::new("undo-links");
    home.import(
        &[main_line("10", "-9,00", "A"), main_line("11", "-10,00", "B"), main_line("12", "5,00", "C"), main_line("13", "1,00", "D")],
        &[transfer(0, home.cash, None), category(1, home.food), refund_of_row(2, 1), refund_of_row(3, 1)],
    );
    link_second_side(&home, 1);
    let linked = ["1 created 1 -", "2 created 2 -", "3 refund - 1", "4 refund - 2", "5 linked 1 -"];
    assert_eq!(home.links(), linked);
    let before = home.everything();

    let token = home.delete_transaction(1);
    assert_eq!(home.links(), ["1 created - -", "2 created 2 -", "3 refund - 1", "4 refund - 2", "5 linked - -"]);
    home.undo_deletion(token).unwrap();
    assert!(home.everything() == before);

    let token = home.delete_transaction(2);
    assert_eq!(home.links(), ["1 created 1 -", "2 created - -", "3 refund - -", "4 refund - -", "5 linked 1 -"]);
    home.undo_deletion(token).unwrap();
    assert!(home.everything() == before);

    let refund = home.delete_refund(1);
    assert_eq!(home.links()[2..4], ["3 refund - -", "4 refund - 2"]);
    let purchase = home.delete_transaction(2);
    assert_eq!(home.undo_deletion(refund).unwrap_err(), "undo_blocked");
    home.undo_deletion(purchase).unwrap();
    home.undo_deletion(refund).unwrap();
    assert!(home.everything() == before);
}

#[test]
fn undo_of_a_deletion_is_refused_whole_when_any_of_its_rows_has_changed() {
    let changes = [
        "DELETE FROM import_rows WHERE id = {row}",
        "UPDATE import_rows SET transaction_id = 90 WHERE id = {row}",
        "UPDATE import_rows SET refund_id = 90 WHERE id = {row}",
        "UPDATE import_rows SET batch_id = 90 WHERE id = {row}",
        "UPDATE import_rows SET status = 'skipped' WHERE id = {row}",
        "UPDATE import_rows SET account_number = 'changed' WHERE id = {row}",
        "UPDATE import_rows SET counted = 0 WHERE id = {row}",
        "UPDATE import_rows SET batch_id = 90, status = 'created', transaction_id = 90 WHERE id = {row}",
        "DELETE FROM import_rows WHERE id = {row};
         INSERT INTO import_rows (id, batch_id, bank, account_id, account_number, row_key, booking_date, transaction_date, amount, currency, raw, status)
         SELECT {row}, batch_id, bank, account_id, account_number, 'other', booking_date, transaction_date, amount, currency, raw, 'created' FROM import_rows LIMIT 1",
    ];
    for (kind, row) in [("transfer", 1), ("transfer", 5), ("purchase", 2), ("purchase", 3), ("purchase", 4), ("refund", 3)] {
        for change in changes {
            let home = Household::new("undo-changed");
            home.import(
                &[main_line("10", "-9,00", "A"), main_line("11", "-10,00", "B"), main_line("12", "5,00", "C"), main_line("13", "1,00", "D")],
                &[transfer(0, home.cash, None), category(1, home.food), refund_of_row(2, 1), refund_of_row(3, 1)],
            );
            link_second_side(&home, 1);
            home.run(&format!(
                "INSERT INTO import_batches (id, bank, files) VALUES (90, 'pekao', '[]');
                 INSERT INTO transactions (id, kind, date, account_id, amount, rate_to_base) VALUES (90, 'expense', '2030-02-01', {}, 500, 1);
                 INSERT INTO refunds (id, transaction_id, date) VALUES (90, 90, '2030-02-02');",
                home.main
            ));
            let token = match kind {
                "transfer" => home.delete_transaction(1),
                "purchase" => home.delete_transaction(2),
                _ => home.delete_refund(1),
            };
            home.run(&change.replace("{row}", &row.to_string()));
            let changed = home.everything();
            assert_eq!(home.undo_deletion(token).unwrap_err(), CONFLICT, "{kind} {row}: {change}");
            assert!(home.everything() == changed, "{kind} {row}: {change}");
            assert_eq!(home.undo_deletion(token).unwrap_err(), EXPIRED);
        }
    }
}

#[test]
fn a_link_never_goes_to_a_transaction_or_refund_with_a_reused_id() {
    let home = Household::new("undo-reused");
    home.import(&[main_line("11", "-10,00", "A"), main_line("12", "5,00", "B")], &[category(0, home.food), refund_of_row(1, 0)]);
    let refund = home.delete_refund(1);
    assert_eq!(add_manual_refund(&home, 1, 1), 1);
    assert_eq!(home.links(), ["1 created 1 -", "2 refund - -"]);
    assert_eq!(home.undo_deletion(refund).unwrap_err(), EXPIRED);
    assert_eq!(home.links(), ["1 created 1 -", "2 refund - -"]);

    let purchase = home.delete_transaction(1);
    assert_eq!(home.purchase(home.main, "2030-02-01", &[100]).0, 1);
    let before = home.everything();
    assert_eq!(home.undo_deletion(purchase).unwrap_err(), EXPIRED);
    assert!(home.everything() == before);
    assert_eq!(home.links(), ["1 created - -", "2 refund - -"]);
}

#[test]
fn an_account_with_bank_rows_cannot_be_deleted_after_its_transaction_moved_or_was_deleted() {
    let home = Household::new("undo-account");
    home.import(&[main_line("11", "-10,00", "A")], &[category(0, home.food)]);
    home.run(&format!("UPDATE transactions SET account_id = {}", home.cash));
    assert_eq!(delete_account_and_import(&home.db, home.main).unwrap_err(), "account_in_use");
    home.delete_transaction(1);
    assert_eq!(delete_account_and_import(&home.db, home.main).unwrap_err(), "account_in_use");
}

#[test]
fn other_undos_merges_and_a_property_sale_leave_the_bank_rows_alone() {
    let home = Household::new("undo-other");
    home.import(&[main_line("11", "-10,00", "A"), main_line("12", "90,00", "B")], &[category(0, home.food), skip(1)]);
    home.run("INSERT INTO categories (id, kind, expense_class, name) VALUES (950, 'expense', 'operating', 'Target'), (951, 'expense', 'operating', 'Unused')");
    let before = home.links();
    home.with(|conn| merge(conn, home.food, 950)).unwrap();
    let removed = home.with(|conn| remove_category(conn, 951)).unwrap();
    let category_token = home.db.undo.lock().unwrap().push(&home.profile(), removed);
    let account = home.account("Spare", "PLN", "2030-01-01", "");
    let account_token = delete_account_and_import(&home.db, account).unwrap();
    home.undo_deletion(category_token).unwrap();
    home.undo_deletion(account_token).unwrap();
    assert_eq!(home.links(), before);

    let sale = DisposalInput { disposal: "sold".into(), date: "2030-02-12".into(), price: Some(9000), account_id: Some(home.main), note: String::new() };
    home.with(|conn| dispose_asset(conn, 1, &sale, TODAY)).unwrap();
    let sold = home.number("SELECT sale_transaction_id FROM assets WHERE id = 1");
    home.run(&format!("UPDATE import_rows SET status = 'linked', transaction_id = {sold} WHERE id = 2"));
    home.with(|conn| undo_disposal(conn, 1)).unwrap();
    home.with(|conn| dispose_asset(conn, 1, &sale, TODAY)).unwrap();
    assert_eq!(home.number("SELECT sale_transaction_id FROM assets WHERE id = 1"), sold);
    assert_eq!(home.links(), ["1 created 1 -", "2 linked - -"]);
}
