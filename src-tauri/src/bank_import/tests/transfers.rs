use super::duplicates::{error, ids, same, shown};
use super::household::*;
use super::repeats::Random;
use super::*;
use crate::bank_import::batches::{self, undo_import};
use crate::bank_import::session::ImportView;
use crate::bank_import::{change_row_account, restore_row};
use serde_json::{Value, json};

fn bank_line(date: &str, amount: &str, currency: &str, own: &str, other: &str, title: &str) -> String {
    let (source, target) = if amount.starts_with('-') { (own, other) } else { (other, own) };
    format!("28.02.2030;{date}.02.2030;;;'{source};'{target};{title};{amount};{currency};;PRZELEW\n")
}

fn pln(date: &str, amount: &str, own: &str, other: &str) -> String {
    bank_line(date, amount, "PLN", own, other, "Przelew")
}

fn pair(row_id: usize, pair_row_id: usize) -> Value {
    json!({ "row_id": row_id, "description": " Both ", "decision": "pair", "pair_row_id": pair_row_id })
}

struct Bank2 {
    home: Household,
    savings: i64,
}

const SAVINGS: &str = PEKAO_OTHER;
const STRANGER: &str = ERSTE_OTHER;

impl std::ops::Deref for Bank2 {
    type Target = Household;

    fn deref(&self) -> &Household {
        &self.home
    }
}

impl Bank2 {
    fn new(name: &str) -> Bank2 {
        let home = Household::new(name);
        let savings = home.account("Savings", "PLN", "2030-01-01", SAVINGS);
        Bank2 { home, savings }
    }
}

fn states(view: &ImportView) -> Vec<String> {
    let rows = serde_json::to_value(&view.review.as_ref().unwrap().rows).unwrap();
    rows.as_array().unwrap().iter().map(|row| row["state"].as_str().unwrap().to_string()).collect()
}

#[test]
fn a_pair_in_one_import_is_one_transfer_with_both_bank_rows() {
    let home = Bank2::new("pair");
    let before = home.balances();
    let out = pln("11", "-50,00", PEKAO_FIRST, SAVINGS);
    let incoming = pln("14", "50,00", SAVINGS, PEKAO_FIRST);
    for (rows, outgoing_id, incoming_id) in [([out.clone(), incoming.clone()], 0, 1), ([incoming.clone(), out.clone()], 1, 0)] {
        let view = home.open(&rows);
        assert_eq!(states(&view), ["paired", "paired"]);
        assert_eq!(shown(&view, incoming_id)["suggestion"], json!({ "decision": "pair", "pair_row_id": outgoing_id }));
        for decisions in [
            vec![pair(outgoing_id, incoming_id), skip(incoming_id)],
            vec![pair(incoming_id, outgoing_id)],
            vec![pair(outgoing_id, 99)],
            vec![pair(outgoing_id, outgoing_id)],
        ] {
            assert!(home.decide(view.token, &decisions).is_err(), "{decisions:?}");
        }
        let saved = home.decide(view.token, &[pair(outgoing_id, incoming_id)]).unwrap();
        assert_eq!((saved.transfers, saved.linked, saved.skipped), (1, 0, 0));
        assert_eq!(home.transactions(), [format!("transfer 2030-02-11 {} 5000 {} 5000 1.0 Both", home.main, home.savings)]);
        assert_eq!(home.links(), ["1 created 1 -", "2 created 1 -"]);
        let stored = home.texts("SELECT concat_ws(' ', account_id, account_number, amount) FROM import_rows ORDER BY amount");
        assert_eq!(stored, [format!("{} {PEKAO_FIRST} -5000", home.main), format!("{} {SAVINGS} 5000", home.savings)]);
        assert_eq!(home.with(|conn| batches::list(conn)).unwrap()[0].created, 1);
        assert_eq!(home.open(&rows).review.unwrap().rows.len(), 0);

        let after = home.everything();
        let deleted = home.delete_transaction(1);
        assert_eq!(home.open(&rows).review.unwrap().hidden, 2);
        home.undo_deletion(deleted).unwrap();
        assert!(home.everything() == after);
        undo_import(&home.db, saved.batch_id.unwrap()).unwrap();
        assert_eq!((home.balances(), home.number("SELECT COUNT(*) FROM import_rows")), (before.clone(), 0));
    }
}

#[test]
fn every_condition_of_a_pair_is_needed() {
    let home = Bank2::new("pair-conditions");
    let out = || pln("11", "-50,00", PEKAO_FIRST, SAVINGS);
    for (name, rows, paired) in [
        ("one number, incoming", [pln("11", "-50,00", PEKAO_FIRST, ""), pln("08", "50,00", SAVINGS, PEKAO_FIRST)], true),
        ("one number, outgoing", [out(), pln("11", "50,00", SAVINGS, "")], true),
        ("no numbers", [pln("11", "-50,00", PEKAO_FIRST, ""), pln("11", "50,00", SAVINGS, "")], false),
        ("another account", [out(), pln("11", "50,00", SAVINGS, STRANGER)], false),
        ("invalid number", [out(), pln("11", "50,00", SAVINGS, "123")], false),
        ("four days", [out(), pln("15", "50,00", SAVINGS, PEKAO_FIRST)], false),
        ("another amount", [out(), pln("11", "50,01", SAVINGS, PEKAO_FIRST)], false),
        ("same direction", [out(), pln("11", "-50,00", SAVINGS, PEKAO_FIRST)], false),
        ("same account", [out(), pln("11", "50,00", PEKAO_FIRST, SAVINGS)], false),
    ] {
        let view = home.open(&rows);
        assert_eq!(states(&view) == ["paired", "paired"], paired, "{name}");
        assert_eq!(home.decide(view.token, &[pair(0, 1)]).is_ok(), paired, "{name}");
        home.run("DELETE FROM import_rows; DELETE FROM transactions");
    }
    for (title, date, paired) in [("wymiana  EUR", "12", true), ("\"Wymiana\" EUR", "12", true), ("Inna", "12", false), ("Wymiana EUR", "15", false)] {
        let rows = [
            bank_line("11", "-90,00", "PLN", PEKAO_FIRST, PEKAO_EURO, "Wymiana EUR"),
            bank_line(date, "20,00", "EUR", PEKAO_EURO, "", title),
        ];
        assert_eq!(states(&home.open(&rows)) == ["paired", "paired"], paired, "{title}");
    }
    let empty = ["PLN", "EUR"].map(|currency| if currency == "PLN" { bank_line("11", "-90,00", currency, PEKAO_FIRST, PEKAO_EURO, "") } else { bank_line("11", "20,00", currency, PEKAO_EURO, "", "") });
    assert_ne!(states(&home.open(&empty)), ["paired", "paired"]);
    let rows = [bank_line("12", "20,00", "EUR", PEKAO_EURO, "", "Wymiana"), bank_line("11", "-90,00", "PLN", PEKAO_FIRST, PEKAO_EURO, "Wymiana")];
    home.decide(home.pekao(&rows), &[pair(1, 0)]).unwrap();
    assert_eq!(home.transactions(), [format!("transfer 2030-02-11 {} 9000 {} 2000 1.0 Both", home.main, home.euro)]);
}

#[test]
fn several_pairs_need_a_choice_and_a_pair_can_be_split() {
    let home = Bank2::new("several-pairs");
    let out = |date: &str| pln(date, "-50,00", PEKAO_FIRST, SAVINGS);
    let incoming = |date: &str| pln(date, "50,00", SAVINGS, PEKAO_FIRST);
    let rows = [out("10"), out("11"), incoming("12")];
    for order in [[0, 1, 2], [2, 1, 0], [1, 2, 0]] {
        let view = home.open(&order.map(|index: usize| rows[index].clone()));
        assert_eq!(states(&view), ["possible_pair"; 3]);
        assert!((0..3).all(|id| shown(&view, id)["suggestion"].is_null() && shown(&view, id)["rules_allowed"] == false));
    }
    let token = home.pekao(&rows);
    assert_eq!(home.decide(token, &[pair(0, 2), pair(1, 2)]).unwrap_err().split('|').next_back(), Some("import_pair_invalid"));
    let plain = [transfer(0, home.savings, None), skip(1), transfer(2, home.main, None)];
    let before = home.everything();
    assert_eq!(home.decide(token, &plain).unwrap_err(), error(2, "import_transfer_twice"));
    assert!(home.everything() == before);
    home.decide(token, &[pair(1, 2), transfer(0, home.savings, None)]).unwrap();
    assert_eq!(home.balances()[0], "Main -9900");
    assert_eq!(home.links(), ["1 created 1 -", "2 created 2 -", "3 created 2 -"]);
    undo_import(&home.db, 1).unwrap();

    let split = [out("11"), incoming("11")];
    let saved = home.decide(home.pekao(&split), &[category(0, home.food), category(1, home.salary)]).unwrap();
    assert_eq!((saved.expenses, saved.income, saved.transfers), (1, 1, 0));
}

#[test]
fn a_row_with_an_own_account_number_is_a_transfer_by_default() {
    let home = Bank2::new("default-transfer");
    let old = home.account("Old", "PLN", "2030-01-01", ALIOR_FIRST);
    home.account("Later", "PLN", "2030-02-20", ALIOR_SECOND);
    home.run(&format!("UPDATE accounts SET archived_at = '2030-02-01' WHERE id = {old}"));
    home.skip_number(STRANGER);
    let cases = [
        (SAVINGS, json!({ "decision": "transfer", "other_account_id": home.savings, "other_amount": null })),
        (PEKAO_EURO, json!({ "decision": "transfer", "other_account_id": home.euro, "other_amount": null })),
        (ALIOR_FIRST, Value::Null),
        (ALIOR_SECOND, Value::Null),
        (STRANGER, Value::Null),
        (PEKAO_FIRST, Value::Null),
        ("123", Value::Null),
        ("", Value::Null),
    ];
    for (number, suggestion) in cases {
        for amount in ["-50,00", "50,00"] {
            let row = shown(&home.open(&[pln("11", amount, PEKAO_FIRST, number)]), 0);
            assert_eq!((&row["suggestion"], &row["state"]), (&suggestion, &json!("new")), "{number}");
            assert_eq!(row["rules_allowed"], ["", "123", STRANGER].contains(&number), "{number}");
        }
    }
    let token = home.pekao(&[pln("11", "-90,00", PEKAO_FIRST, PEKAO_EURO)]);
    assert_eq!(home.decide(token, &[transfer(0, home.euro, None)]).unwrap_err(), error(0, "import_other_amount_required"));
    let cash = home.pekao(&[pln("11", "-30,00", PEKAO_FIRST, "")]);
    home.decide(cash, &[transfer(0, home.cash, None)]).unwrap();
    assert_eq!(home.balances()[2], "Cash 3100");

    let late = [pln("11", "-50,00", PEKAO_FIRST, SAVINGS), pln("15", "50,00", SAVINGS, PEKAO_FIRST)];
    let view = home.open(&late);
    assert!((0..2).all(|id| shown(&view, id)["suggestion"].is_null() && shown(&view, id)["rules_allowed"] == false));
    let both = [transfer(0, home.savings, None), transfer(1, home.main, None)];
    assert_eq!(home.decide(view.token, &both).unwrap_err(), error(1, "import_transfer_twice"));
}

#[test]
fn a_transfer_never_adds_money_that_an_opening_balance_already_has() {
    let rows = [pln("11", "-50,00", PEKAO_FIRST, SAVINGS), pln("13", "50,00", SAVINGS, PEKAO_FIRST)];
    let reversed = [pln("13", "-50,00", PEKAO_FIRST, SAVINGS), pln("11", "50,00", SAVINGS, PEKAO_FIRST)];
    for (name, account, rows, open_row) in [
        ("opening-out", "Main", &rows, 1),
        ("opening-in", "Savings", &reversed, 0),
    ] {
        let home = Bank2::new(name);
        home.run(&format!("UPDATE accounts SET opening_date = '2030-02-12' WHERE name = '{account}'"));
        let view = home.open(rows);
        let row = shown(&view, open_row);
        let other = if account == "Main" { home.main } else { home.savings };
        assert_eq!(view.review.as_ref().unwrap().rows.len(), 1);
        assert_eq!((&row["notice"], &row["suggestion"]), (&json!("other_side_before_opening"), &Value::Null));
        assert_eq!((&row["closed_transfer_accounts"], &row["rules_allowed"]), (&json!([other]), &json!(false)));
        let before = home.everything();
        assert_eq!(home.decide(view.token, &[transfer(open_row, other, None)]).unwrap_err(), error(open_row, "import_other_side_too_old"));
        assert!(home.everything() == before);
        home.decide(view.token, &[skip(open_row)]).unwrap();
        assert_eq!((home.balances()[0].as_str(), home.balances()[3].as_str()), ("Main 100", "Savings 100"));
    }

    let home = Bank2::new("opening-between");
    home.run("UPDATE accounts SET opening_date = '2030-02-12' WHERE name = 'Savings'");
    let view = home.open(&rows);
    for id in 0..2 {
        let row = shown(&view, id);
        assert_eq!((&row["notice"], &row["suggestion"], &row["pairs"]), (&json!("transfer_before_opening"), &Value::Null, &json!([])));
    }
    assert_eq!(home.decide(view.token, &[pair(0, 1)]).unwrap_err(), error(0, "import_pair_invalid"));
    assert_eq!(home.decide(view.token, &[transfer(0, home.savings, None), skip(1)]).unwrap_err(), error(0, "import_transfer_before_opening"));
    home.decide(view.token, &[skip(0), transfer(1, home.main, None)]).unwrap();
    assert_eq!(home.transactions(), [format!("transfer 2030-02-13 {} 5000 {} 5000 1.0 Move", home.main, home.savings)]);

    let home = Bank2::new("opening-day");
    home.run("UPDATE accounts SET opening_date = '2030-02-11'");
    assert_eq!(states(&home.open(&rows)), ["paired", "paired"]);
}

#[test]
fn a_transfer_from_an_earlier_import_is_linked_in_both_orders() {
    let out = pln("11", "-50,00", PEKAO_FIRST, SAVINGS);
    let incoming = pln("16", "50,00", SAVINGS, "");
    for (first, second, other) in [(&out, &incoming, "Savings"), (&incoming, &out, "Main")] {
        let home = Bank2::new("across");
        let other_id = home.number(&format!("SELECT id FROM accounts WHERE name = '{other}'"));
        let first_batch = home.import(std::slice::from_ref(first), &[transfer(0, other_id, None)]);
        let (balances, transactions) = (home.balances(), home.transactions());
        let view = home.open(std::slice::from_ref(second));
        let row = shown(&view, 0);
        assert_eq!((&row["state"], &row["suggestion"]["transaction_id"], &row["matches"][0]["automatic"]), (&json!("linked"), &json!(1), &json!(true)));
        let saved = home.decide(view.token, &[same(0, 1)]).unwrap();
        assert_eq!((saved.linked, saved.transfers, home.balances(), home.transactions()), (1, 0, balances.clone(), transactions.clone()));
        assert_eq!(home.links(), ["1 created 1 -", "2 linked 1 -"]);
        let after = home.everything();
        assert_eq!(home.open(&[first.clone(), second.clone()]).review.unwrap().rows.len(), 0);
        let deleted = home.delete_transaction(1);
        assert_eq!(home.links(), ["1 created - -", "2 linked - -"]);
        home.undo_deletion(deleted).unwrap();
        assert!(home.everything() == after);

        assert_eq!(undo_import(&home.db, first_batch).unwrap_err(), "import_not_latest");
        undo_import(&home.db, saved.batch_id.unwrap()).unwrap();
        assert_eq!((home.balances(), home.transactions(), home.links()), (balances, transactions, vec!["1 created 1 -".to_string()]));
        assert_eq!(states(&home.open(std::slice::from_ref(second))), ["linked"]);
    }
}

#[test]
fn a_link_across_imports_needs_every_condition_and_one_match_on_both_sides() {
    let home = Bank2::new("across-conditions");
    let batch = home.import(&[pln("11", "-50,00", PEKAO_FIRST, SAVINGS)], &[transfer(0, home.savings, None)]);
    let state = |rows: &[String]| states(&home.open(rows));
    assert_eq!(state(&[pln("06", "50,00", SAVINGS, PEKAO_FIRST)]), ["linked"]);
    assert_eq!(state(&[pln("17", "50,00", SAVINGS, PEKAO_FIRST)]), ["new"]);
    assert_eq!(state(&[pln("11", "50,01", SAVINGS, PEKAO_FIRST)]), ["new"]);
    for (row, is_transfer) in [(pln("16", "50,01", SAVINGS, PEKAO_FIRST), false), (pln("17", "50,01", SAVINGS, PEKAO_FIRST), true), (pln("11", "-50,01", SAVINGS, PEKAO_FIRST), true)] {
        let row = shown(&home.open(&[row]), 0);
        assert_eq!((row["suggestion"].is_object(), &row["rules_allowed"]), (is_transfer, &json!(false)));
    }
    assert_eq!(state(&[pln("11", "50,00", SAVINGS, STRANGER)]), ["possible_duplicate"]);
    assert_eq!(state(&[pln("11", "50,00", SAVINGS, "1")]), ["possible_duplicate"]);
    assert_eq!(state(&[pln("11", "50,00", SAVINGS, ""), pln("12", "50,00", SAVINGS, "")]), ["possible_duplicate"; 2]);
    assert_eq!(state(&[pln("11", "50,00", SAVINGS, ""), pln("17", "50,00", SAVINGS, "")]), ["linked", "new"]);

    let manual = format!(
        "INSERT INTO transactions (id, kind, date, account_id, to_account_id, amount, amount_to, rate_to_base)
         VALUES (70, 'transfer', '2030-02-12', {}, {}, 5000, 5000, 1)",
        home.main, home.savings
    );
    home.run(&manual);
    let row = shown(&home.open(&[pln("11", "50,00", SAVINGS, PEKAO_FIRST)]), 0);
    assert_eq!((ids(&row), &row["state"], &row["suggestion"]), (vec![1, 70], &json!("possible_duplicate"), &Value::Null));
    home.run("DELETE FROM transactions WHERE id = 1");
    let row = shown(&home.open(&[pln("11", "50,00", SAVINGS, PEKAO_FIRST)]), 0);
    assert_eq!((ids(&row), &row["state"], &row["matches"][0]["automatic"]), (vec![70], &json!("possible_duplicate"), &json!(false)));
    home.run("DELETE FROM transactions");
    undo_import(&home.db, batch).unwrap();

    home.import(&[pln("11", "-50,00", PEKAO_FIRST, ""), pln("12", "-50,00", PEKAO_FIRST, "")], &[transfer(0, home.savings, None), transfer(1, home.savings, None)]);
    let row = shown(&home.open(&[pln("12", "50,00", SAVINGS, PEKAO_FIRST)]), 0);
    assert_eq!((ids(&row).len(), &row["state"], &row["suggestion"]), (2, &json!("possible_duplicate"), &Value::Null));
    let token = home.pekao(&[pln("12", "50,00", SAVINGS, PEKAO_FIRST), pln("12", "50,00", SAVINGS, "")]);
    assert_eq!(home.decide(token, &[same(0, 1), same(1, 1)]).unwrap_err(), error(1, "import_match_used"));
    home.decide(token, &[same(0, 1), same(1, 2)]).unwrap();
    assert_eq!(home.balances()[3], "Savings 10100");
}

#[test]
fn a_manual_transfer_is_used_by_both_of_its_sides_in_one_import() {
    let home = Bank2::new("manual-both");
    home.run(&format!(
        "INSERT INTO transactions (id, kind, date, account_id, to_account_id, amount, amount_to, rate_to_base)
         VALUES (5, 'transfer', '2030-02-12', {}, {}, 5000, 5000, 1)",
        home.main, home.savings
    ));
    let before = home.balances();
    let rows = [pln("11", "-50,00", PEKAO_FIRST, SAVINGS), pln("12", "50,00", SAVINGS, PEKAO_FIRST)];
    let view = home.open(&rows);
    assert_eq!(states(&view), ["possible_duplicate"; 2]);
    assert!((0..2).all(|id| shown(&view, id)["suggestion"]["transaction_id"] == 5));
    let saved = home.decide(view.token, &[same(0, 5), same(1, 5)]).unwrap();
    assert_eq!((saved.linked, home.links(), home.balances()), (2, vec!["1 linked 5 -".into(), "2 linked 5 -".into()], before));
    undo_import(&home.db, 1).unwrap();

    let (expense, _) = home.purchase(home.main, "2030-02-11", &[5000]);
    let view = home.open(&rows);
    assert_eq!((ids(&shown(&view, 0)).len(), &shown(&view, 0)["suggestion"], &shown(&view, 1)["suggestion"]), (2, &Value::Null, &Value::Null));
    home.run("DELETE FROM transactions WHERE id = 5");
    let view = home.open(&rows);
    assert_eq!((ids(&shown(&view, 0)), &shown(&view, 0)["suggestion"], states(&view)), (vec![expense], &Value::Null, vec!["possible_duplicate".into(), "possible_pair".into()]));
    home.decide(view.token, &[pair(0, 1)]).unwrap();
}

#[test]
fn different_amounts_between_currencies_are_yellow_and_keep_the_saved_amount() {
    let out = bank_line("11", "-91,30", "PLN", PEKAO_FIRST, PEKAO_EURO, "Out");
    let incoming = |amount: &str| bank_line("14", amount, "EUR", PEKAO_EURO, PEKAO_FIRST, "In");
    let home = Bank2::new("difference");
    home.import(std::slice::from_ref(&out), &[transfer(0, home.euro, Some(2000))]);
    let before = (home.balances(), home.transactions());
    assert_eq!(states(&home.open(&[incoming("20,00")])), ["linked"]);
    let view = home.open(&[incoming("20,13")]);
    let row = shown(&view, 0);
    let found = &row["matches"][0];
    assert_eq!((&row["state"], &row["suggestion"]["transaction_id"]), (&json!("possible_duplicate"), &json!(1)));
    assert_eq!((&found["amount"], &found["difference"], &found["currency"], &found["automatic"]), (&json!(2000), &json!(13), &json!("EUR"), &json!(false)));
    let exact_wins = home.open(&[incoming("20,13"), incoming("20,00")]);
    assert_eq!(states(&exact_wins), ["new", "linked"]);
    assert_eq!(ids(&shown(&home.open(&[incoming("-20,13")]), 0)), Vec::<i64>::new());
    home.decide(home.pekao(&[incoming("20,13")]), &[same(0, 1)]).unwrap();
    assert_eq!((home.balances(), home.transactions()), before);

    let home = Bank2::new("difference-reverse");
    home.import(&[incoming("20,00")], &[transfer(0, home.main, Some(9000))]);
    let view = home.open(&[out]);
    assert_eq!((states(&view), &shown(&view, 0)["matches"][0]["difference"]), (vec!["possible_duplicate".to_string()], &json!(-130)));
    home.decide(view.token, &[same(0, 1)]).unwrap();
    assert_eq!(home.balances()[..2], ["Main -8900".to_string(), "Euro 2100".into()]);
}

#[test]
fn a_transfer_between_currencies_with_exact_amounts_is_linked_in_both_orders() {
    let out = bank_line("11", "-91,30", "PLN", PEKAO_FIRST, PEKAO_EURO, "Out");
    let incoming = bank_line("14", "20,00", "EUR", PEKAO_EURO, PEKAO_FIRST, "In");
    for (first, second, other, other_amount) in [(&out, &incoming, "Euro", 2000), (&incoming, &out, "Main", 9130)] {
        let home = Bank2::new("across-currencies");
        let other_id = home.number(&format!("SELECT id FROM accounts WHERE name = '{other}'"));
        home.import(std::slice::from_ref(first), &[transfer(0, other_id, Some(other_amount))]);
        let before = (home.balances(), home.transactions());
        assert_eq!(before.0[..2], ["Main -9030".to_string(), "Euro 2100".into()]);
        let view = home.open(std::slice::from_ref(second));
        let row = shown(&view, 0);
        assert_eq!((&row["state"], &row["suggestion"]), (&json!("linked"), &json!({ "decision": "same_transaction", "transaction_id": 1 })));
        assert_eq!((ids(&row), &row["matches"][0]["difference"], &row["matches"][0]["automatic"]), (vec![1], &json!(0), &json!(true)));
        let saved = home.decide(view.token, &[same(0, 1)]).unwrap();
        assert_eq!((saved.linked, saved.transfers, (home.balances(), home.transactions())), (1, 0, before.clone()));
        assert_eq!(home.links(), ["1 created 1 -", "2 linked 1 -"]);
        for rows in [[first.clone(), second.clone()], [second.clone(), first.clone()]] {
            assert_eq!(home.open(&rows).review.unwrap().rows.len(), 0);
        }
        undo_import(&home.db, saved.batch_id.unwrap()).unwrap();
        assert_eq!((home.balances(), home.transactions(), home.links()), (before.0, before.1, vec!["1 created 1 -".to_string()]));
        let again = shown(&home.open(std::slice::from_ref(second)), 0);
        assert_eq!((&again["state"], &again["suggestion"]["transaction_id"]), (&json!("linked"), &json!(1)));
    }
}

#[test]
fn an_edited_transfer_uses_its_current_data_and_a_changed_side_is_never_linked() {
    for (change, state) in [
        ("UPDATE transactions SET date = '2030-02-20'", "new"),
        ("UPDATE transactions SET date = '2030-02-15'", "linked"),
        ("UPDATE transactions SET amount = 6000, amount_to = 6000", "new"),
        ("UPDATE transactions SET to_account_id = {cash}", "new"),
        ("UPDATE transactions SET account_id = {cash}", "possible_duplicate"),
        ("UPDATE transactions SET kind = 'expense', to_account_id = NULL, amount_to = NULL", "new"),
        ("UPDATE transactions SET account_id = {savings}, to_account_id = {main}", "new"),
        ("UPDATE import_rows SET amount = -4000", "possible_duplicate"),
        ("UPDATE transactions SET import_batch_id = NULL", "possible_duplicate"),
    ] {
        let home = Bank2::new("edited");
        home.import(&[pln("11", "-50,00", PEKAO_FIRST, SAVINGS)], &[transfer(0, home.savings, None)]);
        let change = change.replace("{cash}", &home.cash.to_string()).replace("{main}", &home.main.to_string());
        home.run(&change.replace("{savings}", &home.savings.to_string()));
        assert_eq!(states(&home.open(&[pln("12", "50,00", SAVINGS, PEKAO_FIRST)])), [state], "{change}");
    }
    let home = Bank2::new("edited-target");
    home.import(&[pln("11", "-50,00", PEKAO_FIRST, "")], &[transfer(0, home.cash, None)]);
    home.run(&format!("UPDATE transactions SET to_account_id = {}", home.savings));
    assert_eq!(states(&home.open(&[pln("12", "50,00", SAVINGS, PEKAO_FIRST)])), ["linked"]);
    home.run(&format!("UPDATE transactions SET account_id = {}, to_account_id = {}", home.savings, home.main));
    let row = shown(&home.open(&[pln("12", "-50,00", SAVINGS, PEKAO_FIRST)]), 0);
    assert_eq!((&row["state"], &row["matches"][0]["automatic"]), (&json!("possible_duplicate"), &json!(false)));
}

#[test]
fn a_card_repayment_without_a_number_is_one_transfer_in_every_order() {
    let card_rows = || alior(&format!("{ALIOR_FIRST}, {ALIOR_SECOND}"), &alior_row("13-02-2030", "50,00", "", "").replace("Zakup", "Spłata"));
    let repayment = || bank_line("11", "-50,00", "PLN", PEKAO_FIRST, ALIOR_SECOND, "Spłata karty");
    for repayment_first in [true, false] {
        let home = Household::new("repayment");
        home.account("Current", "PLN", "2030-01-01", ALIOR_FIRST);
        let card = home.account("Card", "PLN", "2030-01-01", ALIOR_SECOND);
        let open_card = || {
            let token = home.start(Bank::Alior, &[card_rows()]).token;
            home.save(token, json!({ "numbers": [], "groups": [{ "group_id": 0, "account_id": card }] })).unwrap()
        };
        if repayment_first {
            let view = home.open(&[repayment()]);
            assert_eq!(shown(&view, 0)["suggestion"]["other_account_id"], json!(card));
            home.decide(view.token, &[transfer(0, card, None)]).unwrap();
            let view = open_card();
            assert_eq!(states(&view), ["linked"]);
            let current = view.accounts.iter().find(|account| account.name == "Current").unwrap().id;
            let moved = change_row_account(&home.db, view.token, 0, current, TODAY).unwrap();
            assert_eq!(states(&moved), ["new"]);
            assert_eq!(home.decide(view.token, &[same(0, 1)]).unwrap_err(), error(0, "import_match_unavailable"));
            change_row_account(&home.db, view.token, 0, card, TODAY).unwrap();
            home.decide(view.token, &[same(0, 1)]).unwrap();
        } else {
            home.decide(open_card().token, &[transfer(0, home.main, None)]).unwrap();
            let view = home.open(&[repayment()]);
            assert_eq!(states(&view), ["linked"]);
            home.decide(view.token, &[same(0, 1)]).unwrap();
        }
        assert_eq!((home.balances()[0].as_str(), home.balances()[4].as_str()), ("Main -4900", "Card 5100"));
        assert_eq!(home.number("SELECT COUNT(*) FROM transactions"), 1);
    }

    let home = Household::new("repayment-together");
    let current = home.account("Current", "PLN", "2030-01-01", ALIOR_FIRST);
    let card = home.account("Card", "PLN", "2030-01-01", ALIOR_SECOND);
    let rows = alior_row("11-02-2030", "-50,00", ALIOR_FIRST, ALIOR_SECOND) + &alior_row("13-02-2030", "50,00", "", "");
    let token = home.start(Bank::Alior, &[alior(&format!("{ALIOR_FIRST}, {ALIOR_SECOND}"), &rows)]).token;
    let view = home.save(token, json!({ "numbers": [], "groups": [{ "group_id": 0, "account_id": card }] })).unwrap();
    assert_eq!(states(&view), ["paired", "paired"]);
    let moved = change_row_account(&home.db, token, 1, current, TODAY).unwrap();
    assert_eq!((states(&moved), &shown(&moved, 0)["suggestion"]["decision"]), (vec!["new".to_string(), "new".into()], &json!("transfer")));
    assert_eq!(home.decide(token, &[pair(0, 1)]).unwrap_err(), error(0, "import_pair_invalid"));
    change_row_account(&home.db, token, 1, card, TODAY).unwrap();
    home.decide(token, &[pair(0, 1)]).unwrap();
    assert_eq!(home.transactions(), [format!("transfer 2030-02-11 {current} 5000 {card} 5000 1.0 Both")]);
}

#[test]
fn a_restored_row_can_be_paired_or_linked_and_then_the_old_deletion_is_refused() {
    let home = Bank2::new("restored-transfer");
    let rows = [pln("11", "-50,00", PEKAO_FIRST, SAVINGS), pln("12", "50,00", SAVINGS, PEKAO_FIRST)];
    home.import(&rows, &[pair(0, 1)]);
    let deleted = home.delete_transaction(1);
    let token = home.pekao(&rows);
    let half = restore_row(&home.db, token, 1, true, TODAY).unwrap();
    assert_eq!((states(&half), &shown(&half, 1)["suggestion"]["decision"]), (vec!["new".to_string()], &json!("transfer")));
    let both = restore_row(&home.db, token, 0, true, TODAY).unwrap();
    assert_eq!(states(&both), ["paired", "paired"]);
    let batch = home.decide(token, &[pair(0, 1)]).unwrap().batch_id.unwrap();
    assert_eq!((home.links(), home.balances()[3].as_str()), (vec!["1 created 1 -".to_string(), "2 created 1 -".into()], "Savings 5100"));
    home.delete_transaction(1);
    assert_eq!(home.undo_deletion(deleted).unwrap_err(), "import_undo_conflict");
    assert_eq!(home.balances()[3], "Savings 100");
    undo_import(&home.db, batch).unwrap();

    let first = home.import(&rows[..1], &[transfer(0, home.savings, None)]);
    home.import(&rows[1..], &[skip(0)]);
    let token = home.pekao(&rows);
    let linked = restore_row(&home.db, token, 1, true, TODAY).unwrap();
    assert_eq!(states(&linked), ["linked"]);
    let latest = home.decide(token, &[same(1, 1)]).unwrap().batch_id.unwrap();
    assert_eq!(home.links(), ["1 created 1 -", "2 linked 1 -"]);
    undo_import(&home.db, latest).unwrap();
    assert_eq!(home.links(), ["1 created 1 -"]);
    assert_eq!(undo_import(&home.db, first).unwrap_err(), "import_not_latest");
}

#[test]
fn a_pair_never_hides_the_question_about_the_same_payment() {
    let home = Household::new("pair-overlap");
    let current = home.account("Current", "PLN", "2030-01-01", ALIOR_FIRST);
    let card = home.account("Card", "PLN", "2030-01-01", ALIOR_SECOND);
    home.account("Third", "PLN", "2030-01-01", ALIOR_THIRD);
    let incoming = alior_row("13-02-2030", "50,00", "", "");
    let outgoing = alior_row("11-02-2030", "-50,00", ALIOR_FIRST, ALIOR_SECOND);
    let files = [alior(&format!("{ALIOR_FIRST}, {ALIOR_SECOND}"), &(outgoing + &incoming)), alior(&format!("{ALIOR_SECOND}, {ALIOR_THIRD}"), &incoming)];
    for order in [[0, 1], [1, 0]] {
        let token = home.start(Bank::Alior, &order.map(|index: usize| files[index].clone())).token;
        let groups = json!([{ "group_id": 0, "account_id": card }, { "group_id": 1, "account_id": card }]);
        let view = home.save(token, json!({ "numbers": [], "groups": groups })).unwrap();
        let rows = &view.review.as_ref().unwrap().rows;
        let out = rows.iter().find(|row| row.amount < 0).unwrap().id;
        let asked = rows.iter().find(|row| row.matching.is_undecided()).unwrap().id;
        let first = rows.iter().find(|row| row.amount > 0 && row.id != asked).unwrap().id;
        assert_eq!(shown(&view, out)["pairs"].as_array().unwrap().len(), 2);
        let decisions = [pair(out, asked), category(first, home.salary)];
        let before = home.everything();
        assert_eq!(home.decide(token, &decisions).unwrap_err(), error(asked, "import_overlap_undecided"));
        assert!(home.everything() == before);
        let answer = crate::bank_import::repeats::OverlapAnswer::SameTransaction { row_id: first };
        let view = crate::bank_import::answer_overlap(&home.db, token, asked, Some(answer), TODAY).unwrap();
        assert_eq!((&shown(&view, out)["suggestion"], &shown(&view, asked)["allowed"]), (&json!({ "decision": "pair", "pair_row_id": first }), &json!([])));
        let saved = home.decide(token, &[pair(out, first)]).unwrap();
        assert_eq!((saved.transfers, saved.linked, saved.summary.repeated), (1, 0, 1));
        assert_eq!(home.transactions(), [format!("transfer 2030-02-11 {current} 5000 {card} 5000 1.0 Both")]);
        let stored = home.texts("SELECT concat_ws(' ', amount, status, transaction_id, counted) FROM import_rows ORDER BY amount, counted");
        assert_eq!(stored, ["-5000 created 1 1", "5000 created 1 0", "5000 created 1 1"]);
        undo_import(&home.db, saved.batch_id.unwrap()).unwrap();
        assert_eq!(home.number("SELECT (SELECT COUNT(*) FROM transactions) + (SELECT COUNT(*) FROM import_rows)"), 0);
    }
}

#[test]
fn random_suggestions_do_not_depend_on_the_order_and_use_nothing_twice() {
    let mut random = Random(77);
    let mut seen: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    let home = Bank2::new("random-suggestions");
    for round in 0..60 {
        let amount = |random: &mut Random| format!("{}0,00", 1 + random.below(2));
        for _ in 0..random.below(3) {
            let (day, size) = (10 + random.below(6), 1000 * (1 + random.below(2)));
            if random.below(2) == 0 {
                home.purchase(home.main, &format!("2030-02-{day}"), &[size as i64]);
            } else {
                home.run(&format!(
                    "INSERT INTO transactions (kind, date, account_id, to_account_id, amount, amount_to, rate_to_base)
                     VALUES ('transfer', '2030-02-{day}', {}, {}, {size}, {size}, 1)",
                    home.main, home.savings
                ));
            }
        }
        for step in 0..2 {
            let mut rows: Vec<String> = (0..1 + random.below(5))
                .map(|index| {
                    let is_main = random.below(2) == 0;
                    let (own, other) = if is_main { (PEKAO_FIRST, SAVINGS) } else { (SAVINGS, PEKAO_FIRST) };
                    let sign = if is_main == (random.below(4) > 0) { "-" } else { "" };
                    let number = [other, other, ""][random.below(3)];
                    let date = (10 + random.below(6)).to_string();
                    bank_line(&date, &format!("{sign}{}", amount(&mut random)), "PLN", own, number, &format!("T{round}.{step}.{index}"))
                })
                .collect();
            let found = |view: &ImportView| {
                let rows = serde_json::to_value(&view.review.as_ref().unwrap().rows).unwrap();
                let rows = rows.as_array().unwrap().clone();
                let title = |id: &Value| rows.iter().find(|row| row["id"] == *id).unwrap()["title"].clone();
                let describe = |row: &Value| {
                    let mut suggestion = row["suggestion"].clone();
                    if suggestion["decision"] == "pair" {
                        suggestion["pair_row_id"] = title(&suggestion["pair_row_id"]);
                    }
                    format!("{} {} {suggestion} {} {}", row["title"], row["state"], row["matches"], row["rules_allowed"])
                };
                let mut lines: Vec<String> = rows.iter().map(describe).collect();
                lines.sort();
                lines
            };
            let expected = found(&home.open(&rows));
            for _ in 0..3 {
                let place = random.below(rows.len());
                rows.rotate_left(place);
                rows.reverse();
                assert_eq!(found(&home.open(&rows)), expected);
            }
            let view = home.open(&rows);
            let shown = serde_json::to_value(&view.review.as_ref().unwrap().rows).unwrap();
            let mut decisions = Vec::new();
            for row in shown.as_array().unwrap() {
                let mut decision = row["suggestion"].clone();
                seen.insert(format!("{} {}", row["state"], decision["decision"]));
                if decision["decision"] == "pair" && row["amount"].as_i64().unwrap() > 0 {
                    continue;
                }
                if decision.is_null() {
                    decision = json!({ "decision": "skip" });
                }
                decision["row_id"] = row["id"].clone();
                decisions.push(decision);
            }
            home.decide(view.token, &decisions).unwrap();
            assert_eq!(home.open(&rows).review.unwrap().rows.len(), 0);
        }
        let used_twice = "SELECT COUNT(*) FROM (SELECT 1 FROM import_rows WHERE transaction_id IS NOT NULL AND batch_id > (SELECT MAX(id) - 2 FROM import_batches)
                          GROUP BY transaction_id, account_id, batch_id HAVING COUNT(*) > 1)";
        assert_eq!(home.number(used_twice), 0);
        home.run("DELETE FROM import_rows; DELETE FROM transactions");
    }
    for kind in ["\"new\" null", "\"new\" \"transfer\"", "\"paired\" \"pair\"", "\"linked\" \"same_transaction\"", "\"possible_duplicate\" \"same_transaction\"", "\"possible_duplicate\" null", "\"possible_pair\" null"] {
        assert!(seen.contains(kind), "{kind}: {seen:?}");
    }
}

#[test]
fn changed_transfers_stop_the_save() {
    for change in [
        "INSERT INTO transactions (kind, date, account_id, to_account_id, amount, amount_to, rate_to_base) SELECT 'transfer', '2030-02-12', account_id, to_account_id, 5000, 5000, 1 FROM transactions WHERE id = 1",
        "UPDATE transactions SET amount = 1, amount_to = 1",
        "UPDATE bank_accounts SET account_id = NULL WHERE account_id = {main}",
        "INSERT INTO import_rows (batch_id, bank, account_id, account_number, row_key, booking_date, transaction_date, amount, currency, raw, status, transaction_id) SELECT batch_id, bank, {savings}, 'x', 'x', booking_date, transaction_date, 5000, currency, raw, 'linked', 1 FROM import_rows",
    ] {
        let home = Bank2::new("stale-transfer");
        home.import(&[pln("11", "-50,00", PEKAO_FIRST, SAVINGS)], &[transfer(0, home.savings, None)]);
        let view = home.open(&[pln("12", "50,00", SAVINGS, PEKAO_FIRST)]);
        assert_eq!(states(&view), ["linked"]);
        home.run(&change.replace("{main}", &home.main.to_string()).replace("{savings}", &home.savings.to_string()));
        let before = home.everything();
        assert_eq!(home.decide(view.token, &[same(0, 1)]).unwrap_err(), error(0, "import_row_changed"), "{change}");
        assert!(home.everything() == before);
        home.view(view.token).unwrap();
        home.decide(view.token, &[category(0, home.salary)]).unwrap();
    }

    let home = Bank2::new("stale-pair");
    let rows = [pln("11", "-50,00", PEKAO_FIRST, SAVINGS), pln("12", "50,00", SAVINGS, "")];
    let view = home.open(&rows);
    home.run(&format!("DELETE FROM bank_accounts WHERE account_id = {}; UPDATE accounts SET opening_date = '2030-02-12' WHERE id = {}", home.euro, home.savings));
    let before = home.everything();
    assert_eq!(home.decide(view.token, &[pair(0, 1)]).unwrap_err(), error(0, "import_row_changed"));
    assert!(home.everything() == before);
    home.run("CREATE TRIGGER broken BEFORE INSERT ON import_rows WHEN NEW.amount > 0 BEGIN SELECT RAISE(ABORT, 'broken'); END");
    home.run("UPDATE accounts SET opening_date = '2030-01-01'");
    let view = home.view(view.token).unwrap();
    let before = home.everything();
    assert!(home.decide(view.token, &[pair(0, 1)]).unwrap_err().contains("broken"));
    assert!(home.everything() == before);
    home.run("DROP TRIGGER broken");
    home.decide(view.token, &[pair(0, 1)]).unwrap();
}
