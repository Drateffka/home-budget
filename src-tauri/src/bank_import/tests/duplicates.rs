use super::household::*;
use super::*;
use crate::assets::{DisposalInput, dispose_asset, undo_disposal};
use crate::bank_import::batches::undo_import;
use crate::bank_import::restore_row;
use crate::bank_import::session::ImportView;
use crate::recurring;
use crate::refunds::{RefundInput, RefundPayoutInput, add_refund};
use serde_json::{Value, json};
use std::time::Instant;

pub fn shown(view: &ImportView, id: usize) -> Value {
    let rows = &view.review.as_ref().unwrap().rows;
    serde_json::to_value(rows.iter().find(|row| row.id == id).unwrap()).unwrap()
}

pub fn ids(row: &Value) -> Vec<i64> {
    row["matches"].as_array().unwrap().iter().filter_map(|found| found["transaction_id"].as_i64()).collect()
}

pub fn same(row_id: usize, transaction_id: i64) -> Value {
    json!({ "row_id": row_id, "decision": "same_transaction", "transaction_id": transaction_id })
}

fn same_refund(row_id: usize, refund_id: i64) -> Value {
    json!({ "row_id": row_id, "decision": "same_refund", "refund_id": refund_id })
}

pub fn same_occurrence(row_id: usize, rule_id: i64, date: &str) -> Value {
    json!({ "row_id": row_id, "decision": "same_occurrence", "rule_id": rule_id, "occurrence_date": date })
}

pub fn error(row_id: usize, code: &str) -> String {
    format!("import_row|{row_id}|{code}")
}

impl Household {
    pub fn open(&self, rows: &[String]) -> ImportView {
        self.start(Bank::Pekao, &[pekao(&rows.concat())])
    }

    pub fn rule(&self, template: Value, auto_confirm: bool) -> i64 {
        let id = self.number("SELECT COALESCE(MAX(id), 0) + 1 FROM recurring_rules");
        self.run(&format!(
            "INSERT INTO recurring_rules (id, template, frequency, interval, day, start_date, last_generated, auto_confirm)
             VALUES ({id}, '{template}', 'monthly', 1, 12, '2030-01-12', '2030-01-12', {auto_confirm})"
        ));
        id
    }

    fn expense_rule(&self, auto_confirm: bool) -> i64 {
        let lines = json!([{ "amount": 700, "category_id": self.food, "asset_id": null }, { "amount": 300, "category_id": self.power, "asset_id": 1 }]);
        self.rule(
            json!({ "kind": "expense", "date": "2030-01-12", "description": "Gym", "account_id": self.main, "to_account_id": null, "amount": 1000, "amount_to": null, "lines": lines }),
            auto_confirm,
        )
    }

    fn occurrences(&self) -> Vec<String> {
        self.texts("SELECT concat_ws(' ', rule_id, date, status, COALESCE(transaction_id, '-')) FROM recurring_occurrences")
    }
}

#[test]
fn only_the_same_account_direction_amount_and_three_days_are_a_possible_duplicate() {
    let home = Household::new("yellow");
    let (manual, _) = home.purchase(home.main, "2030-02-10", &[600, 400]);
    let cases = [("13", "-10,00", true), ("07", "-10,00", true), ("14", "-10,00", false), ("06", "-10,00", false), ("10", "10,00", false), ("10", "-10,01", false)];
    for (date, amount, expected) in cases {
        let view = home.open(&[main_line(date, amount, "A")]);
        let row = shown(&view, 0);
        assert_eq!(ids(&row), if expected { vec![manual] } else { vec![] }, "{date} {amount}");
        assert_eq!(row["state"], if expected { "possible_duplicate" } else { "new" });
        assert_eq!(row["suggestion"], if expected { json!({ "decision": "same_transaction", "transaction_id": manual }) } else { Value::Null });
        assert_eq!((&row["rules_allowed"], row["allowed"].as_array().unwrap().contains(&json!("same"))), (&json!(!expected), expected));
    }
    home.run(&format!("UPDATE transactions SET account_id = {}, description = 'Na {PEKAO_OTHER}'", home.cash));
    assert!(ids(&shown(&home.open(&[main_line("10", "-10,00", "A")]), 0)).is_empty());
    home.run(&format!("UPDATE transactions SET account_id = {}", home.main));
    home.run(&format!("UPDATE accounts SET opening_date = '2030-02-11' WHERE id = {}", home.main));
    let found = shown(&home.open(&[main_line("11", "-10,00", "A")]), 0)["matches"][0].clone();
    assert_eq!(found, json!({
        "decision": "same_transaction", "transaction_id": manual, "kind": "expense", "date": "2030-02-10", "description": "Na ****0001",
        "account_id": home.main, "account_name": "Main", "other_account_id": null, "other_account_name": null,
        "amount": -1000, "currency": "PLN", "difference": 0, "has_bank_data": false, "automatic": false, "blocked": null
    }));
}

#[test]
fn the_same_transaction_is_linked_unchanged_and_undo_keeps_it() {
    let home = Household::new("link-manual");
    let (manual, _) = home.purchase(home.main, "2030-02-10", &[1000]);
    home.run("UPDATE transactions SET rate_to_base = 9.5; DELETE FROM exchange_rates");
    let rows = [main_line("11", "-10,00", "A")];
    let before = (home.balances(), home.transactions());
    let token = home.pekao(&rows);
    let saved = home.decide(token, &[same(0, manual)]).unwrap();
    assert_eq!((saved.linked, saved.expenses, saved.summary.repeated), (1, 0, 0));
    assert_eq!((home.balances(), home.transactions()), before);
    assert_eq!((home.links(), home.number("SELECT COUNT(*) FROM transactions WHERE import_batch_id IS NOT NULL")), (vec![format!("1 linked {manual} -")], 0));
    assert_eq!(home.open(&rows).review.unwrap().rows.len(), 0);

    let deleted = home.delete_transaction(manual);
    let hidden = home.open(&rows).review.unwrap();
    assert_eq!((hidden.rows.len(), hidden.hidden), (0, 1));
    home.undo_deletion(deleted).unwrap();
    assert_eq!((home.links(), home.open(&rows).review.unwrap().hidden), (vec![format!("1 linked {manual} -")], 0));

    undo_import(&home.db, saved.batch_id.unwrap()).unwrap();
    assert_eq!((home.balances(), home.transactions(), home.links().len()), (before.0, before.1, 0));
    assert_eq!(ids(&shown(&home.open(&rows), 0)), [manual]);
}

#[test]
fn one_transaction_is_never_used_for_two_rows() {
    let home = Household::new("used-once");
    let (manual, _) = home.purchase(home.main, "2030-02-10", &[1000]);
    let rows = [main_line("11", "-10,00", "A"), main_line("11", "-10,00", "A"), main_line("11", "-10,00", "B")];
    for order in [[0, 1, 2], [2, 1, 0], [1, 2, 0]] {
        let view = home.open(&order.map(|index: usize| rows[index].clone()));
        for id in 0..3 {
            let row = shown(&view, id);
            assert_eq!((ids(&row), &row["suggestion"], &row["state"]), (vec![manual], &Value::Null, &json!("possible_duplicate")));
        }
    }
    let token = home.pekao(&rows);
    let before = home.everything();
    assert_eq!(home.decide(token, &[same(0, manual), category(1, home.food), same(2, manual)]).unwrap_err(), error(2, "import_match_used"));
    assert_eq!(home.decide(token, &[same(0, 999), skip(1), skip(2)]).unwrap_err(), error(0, "import_match_unavailable"));
    assert!(home.everything() == before);
    home.decide(token, &[same(0, manual), category(1, home.food), skip(2)]).unwrap();

    let (second, _) = home.purchase(home.main, "2030-02-10", &[1000]);
    let view = home.open(&[rows.concat(), main_line("11", "-10,00", "C")]);
    let row = shown(&view, 3);
    assert_eq!((ids(&row), &row["suggestion"]["transaction_id"]), (vec![second], &json!(second)));
    home.purchase(home.main, "2030-02-12", &[1000]);
    let row = shown(&home.open(&[main_line("11", "-10,00", "C")]), 0);
    assert_eq!((ids(&row).len(), &row["suggestion"]), (4, &Value::Null));
}

#[test]
fn a_row_changed_at_the_bank_is_yellow_and_the_old_row_stays() {
    let home = Household::new("changed-row");
    let bus = |date: &str, title: &str| main_line(date, "-4,40", title);
    home.import(&[bus("10", "Ticket"), bus("01", "Old")], &[category(0, home.food), category(1, home.food)]);
    let changed = home.open(&[bus("10", "Ticket changed")]);
    assert_eq!(shown(&changed, 0)["suggestion"]["transaction_id"], 1);
    assert_eq!(shown(&changed, 0)["matches"][0]["has_bank_data"], true);
    let later = home.open(&[bus("12", "Ticket"), main_line("20", "-1,00", "Other")]);
    assert_eq!((ids(&shown(&later, 0)), &shown(&later, 0)["suggestion"]), (vec![1], &Value::Null));
    let both = home.open(&[bus("10", "Ticket"), bus("11", "Second")]);
    assert_eq!(shown(&both, 1)["state"], "new");

    let token = home.pekao(&[bus("10", "Ticket changed")]);
    home.decide(token, &[same(0, 1)]).unwrap();
    assert_eq!(home.links(), ["1 created 1 -", "2 created 2 -", "3 linked 1 -"]);
    for title in ["Ticket", "Ticket changed"] {
        assert_eq!(home.open(&[bus("10", title)]).review.unwrap().rows.len(), 0);
    }
    let before = home.everything();
    let deleted = home.delete_transaction(1);
    assert_eq!(home.links(), ["1 created - -", "2 created 2 -", "3 linked - -"]);
    home.undo_deletion(deleted).unwrap();
    assert!(home.everything() == before);
    undo_import(&home.db, 2).unwrap();
    assert_eq!(home.links(), ["1 created 1 -", "2 created 2 -"]);
}

#[test]
fn every_payout_of_a_refund_is_matched_on_its_own_account() {
    let home = Household::new("refund-payouts");
    let (bought, lines) = home.purchase(home.main, "2030-02-01", &[5000]);
    let payouts = vec![
        RefundPayoutInput { account_id: home.main, amount: 1000, received: None },
        RefundPayoutInput { account_id: home.euro, amount: 2000, received: Some(450) },
    ];
    let input = RefundInput { transaction_id: bought, line_id: lines[0], date: "2030-02-12".into(), payouts };
    let refund = home.with(|conn| add_refund(conn, &input, TODAY)).unwrap();
    let rows = [
        main_line("13", "10,00", "A"),
        line("11", "4,50", "EUR", PEKAO_EURO, "", "B"),
        line("11", "20,00", "EUR", PEKAO_EURO, "", "C"),
    ];
    let view = home.open(&rows);
    for (id, expected) in [(0, true), (1, true), (2, false)] {
        let suggestion = if expected { json!({ "decision": "same_refund", "refund_id": refund }) } else { Value::Null };
        assert_eq!(shown(&view, id)["suggestion"], suggestion);
    }
    let before = home.balances();
    let batch = home.decide(view.token, &[same_refund(0, refund), same_refund(1, refund), skip(2)]).unwrap();
    assert_eq!((batch.linked, batch.refunds, home.balances()), (2, 0, before.clone()));
    assert_eq!(home.links(), ["1 linked - 1", "2 linked - 1", "3 skipped - -"]);
    let token = home.delete_refund(refund);
    assert_eq!(home.open(&rows).review.unwrap().hidden, 3);
    home.undo_deletion(token).unwrap();
    assert_eq!(home.links(), ["1 linked - 1", "2 linked - 1", "3 skipped - -"]);
    let again = home.open(&[rows.concat(), main_line("12", "10,00", "Second")]);
    assert_eq!(shown(&again, 3)["matches"], json!([]));
    undo_import(&home.db, 1).unwrap();
    assert_eq!((home.balances(), home.number("SELECT COUNT(*) FROM refunds")), (before, 1));
    let twice = home.pekao(&[main_line("13", "10,00", "A"), main_line("13", "10,00", "B")]);
    assert_eq!(home.decide(twice, &[same_refund(0, refund), same_refund(1, refund)]).unwrap_err(), error(1, "import_match_used"));
}

#[test]
fn a_split_matches_as_a_whole_and_its_transfer_line_on_the_other_account() {
    let home = Household::new("split-lines");
    let loan = home.account("Loan", "PLN", "2030-01-01", PEKAO_OTHER);
    let (bought, _) = home.purchase(home.main, "2030-02-10", &[300, 400, 300]);
    home.run(&format!("UPDATE transaction_lines SET to_account_id = {loan}, category_id = NULL WHERE amount = 300"));
    let rows = [line("10", "-10,00", "PLN", PEKAO_FIRST, "", "Rate").replace(PEKAO_OTHER, ""), main_line("10", "-3,00", "Part"), line("10", "6,00", "PLN", PEKAO_OTHER, "", "Principal")];
    let rows = rows.map(|row| row.replace(&format!("'{PEKAO_OTHER};'{PEKAO_OTHER}"), &format!("';'{PEKAO_OTHER}")));
    let view = home.open(&rows);
    assert_eq!([0, 1, 2].map(|id| ids(&shown(&view, id))), [vec![bought], vec![], vec![bought]]);
    let before = home.balances();
    home.decide(view.token, &[same(0, bought), skip(1), same(2, bought)]).unwrap();
    assert_eq!((home.balances(), home.links()), (before, vec!["1 linked 1 -".into(), "2 skipped - -".into(), "3 linked 1 -".into()]));
}

#[test]
fn an_occurrence_becomes_a_transaction_with_the_bank_date_and_stays_handled() {
    for auto_confirm in [false, true] {
        let home = Household::new(&format!("occurrence-{auto_confirm}"));
        let rule = home.expense_rule(auto_confirm);
        home.run("UPDATE assets SET archived_at = '2030-02-01'; UPDATE recurring_rules SET end_date = '2030-02-12'");
        home.run(&format!("UPDATE categories SET archived_at = '2030-02-01' WHERE id = {}", home.food));
        let rows = [main_line("10", "-10,00", "Bank text")];
        let view = home.open(&rows);
        let row = shown(&view, 0);
        assert_eq!(row["suggestion"], json!({ "decision": "same_occurrence", "rule_id": rule, "occurrence_date": "2030-02-12" }));
        assert_eq!((&row["matches"][0]["date"], &row["matches"][0]["has_bank_data"]), (&json!("2030-02-12"), &json!(false)));
        let saved = home.decide(view.token, &[same_occurrence(0, rule, "2030-02-12")]).unwrap();
        assert_eq!((saved.expenses, saved.linked), (1, 0));
        assert_eq!(home.transactions(), [format!("expense 2030-02-10 {} 1000 - - 1.0 Gym", home.main)]);
        assert_eq!(home.texts("SELECT concat_ws(' ', import_batch_id, recurring_id) FROM transactions"), ["1 1"]);
        assert_eq!(home.texts("SELECT concat_ws(' ', amount, asset_id) FROM transaction_lines ORDER BY id"), ["700", "300 1"]);
        assert_eq!((home.links(), home.occurrences()), (vec!["1 created 1 -".to_string()], vec![format!("{rule} 2030-02-12 created 1")]));
        home.run("UPDATE recurring_rules SET end_date = NULL");
        assert_eq!(home.with(|conn| recurring::run_auto(conn, TODAY)).unwrap(), 0);
        assert!(home.with(|conn| recurring::pending(conn, TODAY)).unwrap().is_empty());
        assert_eq!(home.open(&rows).review.unwrap().rows.len(), 0);

        undo_import(&home.db, 1).unwrap();
        assert_eq!(home.occurrences(), [format!("{rule} 2030-02-12 created -")]);
        assert_eq!(home.with(|conn| recurring::run_auto(conn, TODAY)).unwrap(), 0);
        assert_eq!((home.balances()[0].as_str(), shown(&home.open(&rows), 0)["state"].clone()), ("Main 100", json!("new")));
    }
}

#[test]
fn only_a_due_open_occurrence_with_the_same_amount_matches_and_adding_as_new_keeps_it() {
    let home = Household::new("occurrence-rules");
    let rule = home.expense_rule(false);
    let matches = |row: String| shown(&home.open(&[row]), 0)["matches"].as_array().unwrap().len();
    assert_eq!(matches(main_line("12", "-10,01", "A")), 0);
    assert_eq!(matches(main_line("16", "-10,00", "A")), 0);
    let view = with_today(&home, &main_line("11", "-10,00", "A"), "2030-02-11");
    assert_eq!(shown(&view, 0)["matches"], json!([]));
    home.run("UPDATE recurring_rules SET end_date = '2030-02-11'");
    assert_eq!(matches(main_line("12", "-10,00", "A")), 0);
    home.run("UPDATE recurring_rules SET end_date = NULL");

    let rows = [main_line("12", "-10,00", "A"), main_line("12", "-10,00", "B")];
    let token = home.pekao(&rows);
    let occurrence = |id: usize| same_occurrence(id, rule, "2030-02-12");
    let before = home.everything();
    assert_eq!(home.decide(token, &[occurrence(0), occurrence(1)]).unwrap_err(), error(1, "import_match_used"));
    assert_eq!(home.decide(token, &[same_occurrence(0, rule, "2030-01-12"), skip(1)]).unwrap_err(), error(0, "import_match_unavailable"));
    assert!(home.everything() == before);
    home.decide(token, &[category(0, home.food), skip(1)]).unwrap();
    assert!(home.occurrences().is_empty());
    assert_eq!(home.with(|conn| recurring::pending(conn, TODAY)).unwrap().len(), 1);
}

fn with_today(home: &Household, row: &str, today: &str) -> ImportView {
    let token = home.pekao(&[row.to_string()]);
    crate::bank_import::with_import(&home.db, token, |conn, import| import.view(conn, token, today)).unwrap()
}

#[test]
fn a_transfer_occurrence_matches_on_both_sides_but_never_breaks_an_opening_date() {
    let home = Household::new("occurrence-transfer");
    let template = json!({ "kind": "transfer", "date": "2030-01-12", "description": "Exchange", "account_id": home.main, "to_account_id": home.euro, "amount": 9000, "amount_to": 2000, "lines": [] });
    let rule = home.rule(template, false);
    let rows = [main_line("11", "-90,00", "A"), line("13", "20,00", "EUR", PEKAO_EURO, "", "B")];
    let view = home.open(&rows);
    assert!((0..2).all(|id| shown(&view, id)["suggestion"]["rule_id"] == json!(rule)));
    let decisions = [same_occurrence(0, rule, "2030-02-12"), same_occurrence(1, rule, "2030-02-12")];
    let saved = home.decide(view.token, &decisions).unwrap();
    assert_eq!((saved.transfers, saved.linked), (1, 0));
    assert_eq!(home.transactions(), [format!("transfer 2030-02-11 {} 9000 {} 2000 1.0 Exchange", home.main, home.euro)]);
    assert_eq!((home.links(), home.balances()), (vec!["1 created 1 -".to_string(), "2 created 1 -".into()], vec!["Main -8900".into(), "Euro 2100".into(), "Cash 100".into()]));
    undo_import(&home.db, 1).unwrap();
    assert_eq!(home.balances(), ["Main 100", "Euro 100", "Cash 100"]);

    for (change, code) in [
        ("UPDATE accounts SET opening_date = '2030-02-14' WHERE name = 'Main'", "import_transfer_before_opening"),
        ("UPDATE accounts SET archived_at = '2030-02-01' WHERE name = 'Main'", "import_account_unavailable"),
    ] {
        home.run("DELETE FROM recurring_occurrences; UPDATE recurring_rules SET last_generated = '2030-01-12'");
        home.run(change);
        let view = home.open(&rows[1..]);
        let row = shown(&view, 0);
        assert_eq!((&row["matches"][0]["blocked"], &row["suggestion"], &row["state"]), (&json!(code), &Value::Null, &json!("possible_duplicate")));
        assert_eq!(home.decide(view.token, &[same_occurrence(0, rule, "2030-02-12")]).unwrap_err(), error(0, code));
        home.run("UPDATE accounts SET opening_date = '2030-01-01', archived_at = NULL");
    }
    home.run("UPDATE accounts SET opening_date = '2030-02-12' WHERE name = 'Euro'");
    let token = home.pekao(&rows);
    assert_eq!(home.decide(token, &decisions).unwrap_err(), error(0, "import_transfer_before_opening"));
    home.decide(token, &[skip(0), same_occurrence(1, rule, "2030-02-12")]).unwrap();
    assert_eq!(home.transactions(), [format!("transfer 2030-02-13 {} 9000 {} 2000 1.0 Exchange", home.main, home.euro)]);
}

#[test]
fn an_occurrence_without_a_rate_needs_one_and_a_linked_transaction_does_not() {
    let home = Household::new("occurrence-rate");
    let lines = json!([{ "amount": 1000, "category_id": home.food, "asset_id": null }]);
    let rule = home.rule(
        json!({ "kind": "expense", "date": "2030-01-12", "description": "Euro", "account_id": home.euro, "to_account_id": null, "amount": 1000, "amount_to": null, "lines": lines }),
        false,
    );
    let euro = |date: &str, amount: &str| line(date, amount, "EUR", PEKAO_EURO, "", "A");
    home.run("DELETE FROM exchange_rates");
    let token = home.pekao(&[euro("12", "-10,00")]);
    let before = home.everything();
    assert_eq!(home.decide(token, &[same_occurrence(0, rule, "2030-02-12")]).unwrap_err(), error(0, "import_missing_rate|EUR"));
    assert!(home.everything() == before);
    let (manual, _) = home.purchase(home.euro, "2030-02-20", &[500]);
    home.decide(home.pekao(&[euro("20", "-5,00")]), &[same(0, manual)]).unwrap();
    home.decide(home.pekao(&[euro("12", "-10,00")]), &[same_occurrence(0, rule, "2030-02-12")]).unwrap();
    assert_eq!(home.texts(&format!("SELECT concat_ws(' ', date, CAST(rate_to_base AS TEXT)) FROM transactions WHERE account_id = {} ORDER BY id", home.euro)), ["2030-02-20 1.0", "2030-02-12 1.0"]);
}

#[test]
fn new_or_changed_matches_after_the_review_stop_the_save() {
    let changes: Vec<(&str, &str)> = vec![
        ("new-manual", "INSERT INTO transactions (id, kind, date, account_id, amount, rate_to_base) VALUES (80, 'expense', '2030-02-12', {main}, 1000, 1)"),
        ("edited", "UPDATE transactions SET description = 'Other' WHERE id = 1"),
        ("moved", "UPDATE transactions SET date = '2030-02-25' WHERE id = 1"),
        ("deleted", "DELETE FROM transactions WHERE id = 1"),
        ("template", "UPDATE recurring_rules SET template = json_set(template, '$.description', 'Other')"),
        ("handled", "INSERT INTO recurring_occurrences (rule_id, date, status) VALUES (1, '2030-02-12', 'skipped')"),
        ("rule-deleted", "DELETE FROM recurring_rules"),
    ];
    for (name, change) in changes {
        let home = Household::new(&format!("stale-{name}"));
        let (manual, _) = home.purchase(home.main, "2030-02-12", &[1000]);
        let rule = home.expense_rule(false);
        let view = home.open(&[main_line("12", "-10,00", "A")]);
        assert_eq!(shown(&view, 0)["matches"].as_array().unwrap().len(), 2);
        home.run(&change.replace("{main}", &home.main.to_string()));
        let before = home.everything();
        for decision in [same(0, manual), same_occurrence(0, rule, "2030-02-12"), category(0, home.food)] {
            assert_eq!(home.decide(view.token, &[decision]).unwrap_err(), error(0, "import_row_changed"), "{name}");
        }
        assert!(home.everything() == before, "{name}");
        home.view(view.token).unwrap();
        home.decide(view.token, &[category(0, home.food)]).unwrap();
    }
}

#[test]
fn changed_stored_rows_stop_the_save_and_every_change_of_the_review() {
    for change in [
        "DELETE FROM import_rows WHERE id = 1",
        "UPDATE import_rows SET transaction_id = 90 WHERE id = 2",
        "UPDATE import_rows SET status = 'linked' WHERE id = 2",
        "UPDATE import_rows SET account_number = 'other' WHERE id = 1",
    ] {
        let home = Household::new("stale-stored");
        let rows = [main_line("10", "-1,00", "A"), main_line("11", "-2,00", "B")];
        home.import(&rows, &[category(0, home.food), skip(1)]);
        home.run(&format!("INSERT INTO transactions (id, kind, date, account_id, amount, rate_to_base) VALUES (90, 'expense', '2030-01-01', {}, 5, 1)", home.main));
        let view = home.open(&[rows.concat(), main_line("20", "-3,00", "C")]);
        restore_row(&home.db, view.token, 1, true, TODAY).unwrap();
        home.run(change);
        let before = home.everything();
        let decisions = [category(1, home.food), skip(2)];
        assert!(home.decide(view.token, &decisions).unwrap_err().ends_with("import_row_changed"), "{change}");
        assert_eq!(restore_row(&home.db, view.token, 1, false, TODAY).unwrap_err(), "import_row_changed");
        assert!(home.everything() == before, "{change}");
        let review = home.view(view.token).unwrap().review.unwrap();
        assert!(review.rows.iter().all(|row| !row.restored) || change.contains("id = 1"));
        let decisions: Vec<Value> = review.rows.iter().map(|row| category(row.id, home.food)).collect();
        home.decide(view.token, &decisions).unwrap();
    }
}

#[test]
fn a_restored_row_takes_every_decision_except_skip() {
    let rows = [main_line("11", "-10,00", "A"), main_line("12", "4,00", "B"), main_line("13", "-7,00", "C")];
    let home = Household::new("restore-decisions");
    home.import(&rows, &[skip(0), skip(1), skip(2)]);
    let (bought, lines) = home.purchase(home.main, "2030-02-01", &[3000]);
    let (manual, _) = home.purchase(home.main, "2030-02-14", &[700]);
    let before = home.balances();
    for (decisions, after) in [
        (vec![category(0, home.food), refund_of_row(1, 0), same(2, manual)], "Main -4200"),
        (vec![transfer(0, home.cash, None), refund(1, (bought, lines[0])), category(2, home.food)], "Main -4900"),
        (vec![category(1, home.salary)], "Main -3200"),
    ] {
        let view = home.open(&rows);
        let restored: Vec<usize> = decisions.iter().map(|decision| decision["row_id"].as_u64().unwrap() as usize).collect();
        let mut last = None;
        for id in &restored {
            last = Some(restore_row(&home.db, view.token, *id, true, TODAY).unwrap());
        }
        let review = last.unwrap().review.unwrap();
        assert!(review.rows.len() == restored.len() && review.rows.iter().all(|row| row.restored));
        assert_eq!(home.decide(view.token, &[skip(restored[0])]).unwrap_err(), error(restored[0], "import_decision_invalid"));
        let saved = home.decide(view.token, &decisions).unwrap();
        assert_eq!((home.balances()[0].as_str(), home.number("SELECT COUNT(*) FROM import_rows")), (after, 3));
        assert_eq!(home.open(&rows).review.unwrap().rows.len(), 0);
        undo_import(&home.db, saved.batch_id.unwrap()).unwrap();
        assert_eq!((home.balances(), home.number("SELECT COUNT(*) FROM import_rows")), (before.clone(), 3 - restored.len() as i64));
        undo_import(&home.db, 1).unwrap();
        assert_eq!(home.open(&rows).review.unwrap().rows.len(), 3);
        home.run("DELETE FROM sqlite_sequence WHERE name = 'import_batches'");
        home.import(&rows, &[skip(0), skip(1), skip(2)]);
    }
    let view = home.open(&rows);
    for id in [0, 1] {
        assert_eq!(restore_row(&home.db, view.token, id, false, TODAY).unwrap_err(), "import_choice_invalid");
    }
    restore_row(&home.db, view.token, 0, true, TODAY).unwrap();
    let back = restore_row(&home.db, view.token, 0, false, TODAY).unwrap().review.unwrap();
    assert_eq!((back.rows.len(), back.hidden, home.decide(view.token, &[]).unwrap().batch_id), (0, 3, None));
}

#[test]
fn a_deleted_and_restored_row_never_gives_the_money_twice() {
    let home = Household::new("double-money");
    let rows = [main_line("11", "-10,00", "A"), main_line("12", "4,00", "Refund")];
    home.import(&rows, &[category(0, home.food), refund_of_row(1, 0)]);
    let deleted = home.delete_transaction(1);
    let view = home.open(&rows);
    assert_eq!(view.review.as_ref().unwrap().hidden, 2);
    restore_row(&home.db, view.token, 0, true, TODAY).unwrap();
    let batch = home.decide(view.token, &[category(0, home.food)]).unwrap().batch_id.unwrap();
    assert_eq!(home.links(), ["1 created 1 -", "2 refund - -"]);
    let before = home.everything();
    let again = home.delete_transaction(1);
    assert_eq!(home.undo_deletion(deleted).unwrap_err(), "import_undo_conflict");
    home.undo_deletion(again).unwrap();
    assert!(home.everything() == before);
    undo_import(&home.db, batch).unwrap();
    assert_eq!((home.links(), home.balances()[0].as_str()), (vec!["2 refund - -".to_string()], "Main 100"));
    let view = home.open(&rows);
    assert_eq!((view.review.as_ref().unwrap().rows.len(), view.review.unwrap().hidden), (1, 1));
}

#[test]
fn a_sold_property_can_be_linked_and_undoing_the_sale_hides_the_row() {
    let home = Household::new("sale-link");
    let sale = DisposalInput { disposal: "sold".into(), date: "2030-02-12".into(), price: Some(9000), account_id: Some(home.main), note: String::new() };
    home.with(|conn| dispose_asset(conn, 1, &sale, TODAY)).unwrap();
    let sold = home.number("SELECT sale_transaction_id FROM assets WHERE id = 1");
    let rows = [main_line("12", "90,00", "Sale")];
    let view = home.open(&rows);
    assert_eq!(shown(&view, 0)["suggestion"]["transaction_id"], json!(sold));
    home.decide(view.token, &[same(0, sold)]).unwrap();
    home.with(|conn| undo_disposal(conn, 1)).unwrap();
    assert_eq!((home.links(), home.open(&rows).review.unwrap().hidden), (vec!["1 linked - -".to_string()], 1));
    undo_import(&home.db, 1).unwrap();
}

#[test]
fn a_property_purchase_paid_from_an_account_is_already_in_the_app() {
    let home = Household::new("purchase-link");
    let input: crate::assets::AssetInput = serde_json::from_value(json!({
        "kind": "real_estate", "role": "own_use", "name": "Plot", "purchase_date": "2030-02-12", "purchase_price": 9000,
        "currency": "PLN", "notes": "", "purchase_account_id": home.main
    }))
    .unwrap();
    let plot = home.with(|conn| crate::assets::save_asset(conn, None, &input, None, None)).unwrap();
    let bought = home.number(&format!("SELECT purchase_transaction_id FROM assets WHERE id = {plot}"));
    let rows = [main_line("12", "-90,00", "Plot")];
    let view = home.open(&rows);
    assert_eq!(shown(&view, 0)["suggestion"]["transaction_id"], json!(bought));
    home.decide(view.token, &[same(0, bought)]).unwrap();
    assert_eq!(home.links(), vec![format!("1 linked {bought} -")]);
}

#[test]
fn a_failure_in_the_middle_of_the_new_kinds_of_rows_changes_nothing() {
    let home = Household::new("atomic-new");
    let rule = home.expense_rule(false);
    let (manual, _) = home.purchase(home.main, "2030-02-20", &[500]);
    home.import(&[main_line("05", "-3,00", "Hidden")], &[skip(0)]);
    let rows = [main_line("05", "-3,00", "Hidden"), main_line("12", "-10,00", "A"), main_line("20", "-5,00", "B")];
    let view = home.open(&rows);
    restore_row(&home.db, view.token, 0, true, TODAY).unwrap();
    let decisions = [category(0, home.food), same_occurrence(1, rule, "2030-02-12"), same(2, manual)];
    for trigger in [
        "BEFORE UPDATE ON import_rows",
        "BEFORE INSERT ON import_rows WHEN NEW.status = 'linked'",
        "BEFORE INSERT ON recurring_occurrences",
        "BEFORE UPDATE ON recurring_rules",
    ] {
        home.run(&format!("CREATE TRIGGER broken {trigger} BEGIN SELECT RAISE(ABORT, 'broken'); END"));
        let before = home.everything();
        assert!(home.decide(view.token, &decisions).unwrap_err().contains("broken"), "{trigger}");
        assert!(home.everything() == before, "{trigger}");
        home.run("DROP TRIGGER broken");
    }
    home.with(|conn| {
        conn.execute_batch("PRAGMA journal_mode = DELETE;").unwrap();
        conn.busy_timeout(std::time::Duration::ZERO).unwrap();
    });
    let before = home.everything();
    let reader = rusqlite::Connection::open(home.db.active.lock().unwrap().as_ref().unwrap().path.clone()).unwrap();
    reader.execute_batch("BEGIN; SELECT COUNT(*) FROM accounts;").unwrap();
    assert!(home.decide(view.token, &decisions).unwrap_err().contains("locked"));
    reader.execute_batch("COMMIT;").unwrap();
    drop(reader);
    assert!(home.everything() == before);
    let saved = home.decide(view.token, &decisions).unwrap();
    assert_eq!((saved.expenses, saved.linked, home.number("SELECT COUNT(*) FROM import_rows")), (2, 1, 3));
}

#[test]
fn two_thousand_rows_are_matched_against_a_large_profile() {
    let home = Household::new("match-timing");
    home.run(&format!(
        "WITH RECURSIVE n(i) AS (SELECT 0 UNION ALL SELECT i + 1 FROM n WHERE i < 4999)
         INSERT INTO transactions (id, kind, date, description, account_id, amount, rate_to_base)
         SELECT i + 1, 'expense', date('2030-01-25', '+' || (i % 40) || ' days'), 'Saved ' || i, {main}, 1000 + i, 1 FROM n;
         INSERT INTO import_batches (id, bank, files) VALUES (1, 'pekao', '[]');
         INSERT INTO import_rows (batch_id, bank, account_id, account_number, row_key, booking_date, transaction_date, amount, currency, raw, status, transaction_id)
         SELECT 1, 'pekao', {main}, '{PEKAO_FIRST}', 'stored ' || id, date, date, -amount, 'PLN', '[]', 'created', id FROM transactions WHERE id % 2 = 0;",
        main = home.main
    ));
    for _ in 0..20 {
        let rule = home.expense_rule(false);
        home.run(&format!("UPDATE recurring_rules SET frequency = 'weekly', start_date = '2028-01-12', last_generated = '2030-01-12' WHERE id = {rule}"));
        home.run(&format!(
            "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 100)
             INSERT INTO recurring_occurrences (rule_id, date, status) SELECT {rule}, date('2028-01-12', '+' || (i * 7) || ' days'), 'created' FROM n"
        ));
    }
    let rows: String = (0..2000)
        .map(|index| {
            let amount = format!("-{},{:02}", 10 + index / 100, index % 100);
            line(&format!("{:02}", 5 + index % 20), &amount, "PLN", PEKAO_FIRST, "Sklep", &format!("Zakup {index}"))
        })
        .collect();
    let started = Instant::now();
    let view = home.start(Bank::Pekao, &[pekao(&rows)]);
    println!("2000 rows: first review with 5000 transactions, 2500 bank rows and 2000 occurrences in {:?}", started.elapsed());
    let decisions: Vec<Value> = (0..2000).map(skip).collect();
    let started = Instant::now();
    home.decide(view.token, &decisions).unwrap();
    println!("2000 rows: saved against the same profile in {:?}", started.elapsed());
    let started = Instant::now();
    let again = home.start(Bank::Pekao, &[pekao(&rows)]);
    println!("2000 rows: repeated review in {:?}", started.elapsed());
    assert_eq!((again.review.as_ref().unwrap().rows.len(), again.review.as_ref().unwrap().hidden), (0, 2000));
    let started = Instant::now();
    restore_row(&home.db, again.token, 7, true, TODAY).unwrap();
    println!("2000 rows: one row restored in {:?}", started.elapsed());
    let identical = pekao(&main_line("11", "-1,00", "Same").repeat(2000));
    let token = home.start(Bank::Pekao, std::slice::from_ref(&identical)).token;
    home.decide(token, &decisions).unwrap();
    let started = Instant::now();
    assert_eq!(home.start(Bank::Pekao, &[identical]).review.unwrap().rows.len(), 0);
    println!("2000 identical rows: repeated review in {:?}", started.elapsed());
}
