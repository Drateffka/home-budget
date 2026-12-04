use super::duplicates::{same, shown};
use super::household::*;
use super::repeats::{Cards, card_file};
use super::*;
use crate::bank_import::batches::undo_import;
use crate::bank_import::repeats::OverlapAnswer;
use crate::bank_import::session::{ImportView, RowRule};
use crate::bank_import::similar::matched_text;
use crate::bank_import::{answer_overlap, change_row_account, restore_row, save_rule, with_import};
use crate::import_rules::history::suggest;
use crate::import_rules::{RuleInput, save_and};
use serde_json::{Value, json};
use std::time::Instant;

const SAVINGS: &str = PEKAO_OTHER;
const STRANGER: &str = ERSTE_OTHER;

fn rule(pattern: &str, category_id: i64) -> RuleInput {
    RuleInput { pattern: pattern.into(), account_id: None, category_id, asset_id: None }
}

fn add(home: &Household, rules: &[RuleInput]) {
    home.with(|conn| save_and(conn, None, rules, |_| Ok(()))).unwrap();
}

fn categories(view: &ImportView) -> Vec<Option<i64>> {
    view.review.as_ref().unwrap().rows.iter().map(|row| row.rule.as_ref().map(|rule| rule.category_id)).collect()
}

fn transfer_line(date: &str, amount: &str, own: &str, other: &str) -> String {
    let (source, target) = if amount.starts_with('-') { (own, other) } else { (other, own) };
    format!("28.02.2030;{date}.02.2030;;;'{source};'{target};Przelew;{amount};PLN;;PRZELEW\n")
}

#[test]
fn a_rule_is_in_the_view_with_nothing_from_the_bank_text() {
    let home = Household::new("rule-view");
    home.run("UPDATE settings SET value = '1' WHERE key = 'module_properties'");
    let power = RuleInput { asset_id: Some(1), ..rule("Prąd", home.power) };
    let on_euro = RuleInput { account_id: Some(home.euro), ..rule("Sklep", home.power) };
    add(&home, &[rule("SKLEP ", home.food), power, rule("pensja", home.salary), RuleInput { asset_id: Some(1), ..on_euro }]);
    let rows = [
        main_line("11", "-10,00", &format!("Sklep {PEKAO_OTHER}")),
        main_line("11", "10,00", "SKLEP zwrot"),
        main_line("11", "-20,00", "PRĄD 02/2030"),
        main_line("11", "30,00", "Pensja"),
        main_line("11", "-30,00", "pensja"),
        line("11", "-5,00", "EUR", PEKAO_EURO, "sklep", "x"),
        line("11", "-5,00", "EUR", PEKAO_FIRST, "sklep", "x"),
    ];
    let view = home.open(&rows);
    assert_eq!(categories(&view), [Some(home.food), None, Some(home.power), Some(home.salary), None, Some(home.power), None]);
    assert_eq!(shown(&view, 0)["rule"], json!({ "id": 1, "pattern": "sklep", "category_id": home.food, "asset_id": null }));
    assert_eq!(shown(&view, 2)["rule"]["asset_id"], 1);
    assert_eq!((&shown(&view, 0)["suggested_fragment"], &shown(&view, 2)["suggested_fragment"]), (&json!("sklep"), &json!("prad")));
    let text = serde_json::to_string(&view).unwrap();
    assert!(!text.contains(PEKAO_OTHER) && !text.contains("matched_text"));
    home.run("UPDATE settings SET value = '0' WHERE key = 'module_properties'");
    assert_eq!(categories(&home.view(view.token).unwrap()), [Some(home.food), None, None, Some(home.salary), None, None, None]);
}

#[test]
fn a_rule_never_fills_in_a_row_that_matching_has_something_to_say_about() {
    let out = |amount: &str, other: &str| transfer_line("11", amount, PEKAO_FIRST, other);
    let check = |name: &str, view: &ImportView, id: usize| {
        let row = shown(view, id);
        assert_eq!((&row["rules_allowed"], &row["rule"]), (&json!(false), &Value::Null), "{name}");
    };
    let start = |name: &str| {
        let home = Household::new(name);
        home.account("Savings", "PLN", "2030-01-01", SAVINGS);
        add(&home, &[rule("Przelew", home.food)]);
        assert_eq!(categories(&home.open(&[out("-50,00", STRANGER)])), [Some(home.food)], "{name}");
        home
    };

    let home = start("rule-pair");
    let incoming = transfer_line("12", "50,00", SAVINGS, PEKAO_FIRST);
    let paired = home.open(&[out("-50,00", SAVINGS), incoming.clone()]);
    assert_eq!(shown(&paired, 0)["state"], "paired");
    check("pair", &paired, 0);
    check("incoming row", &paired, 1);
    let possible = home.open(&[out("-50,00", SAVINGS), incoming.clone(), incoming.replace("12.02", "13.02")]);
    assert_eq!(shown(&possible, 0)["state"], "possible_pair");
    check("possible pair", &possible, 0);
    let transfer_by_default = home.open(&[out("-50,00", SAVINGS)]);
    assert_eq!(shown(&transfer_by_default, 0)["suggestion"]["decision"], "transfer");
    check("transfer by default", &transfer_by_default, 0);

    home.run("UPDATE accounts SET opening_date = '2030-02-12' WHERE name = 'Savings'");
    let closed = home.open(&[out("-50,00", SAVINGS), transfer_line("11", "50,00", SAVINGS, PEKAO_FIRST)]);
    assert_eq!(shown(&closed, 0)["notice"], "other_side_before_opening");
    check("notice", &closed, 0);

    let home = start("rule-link");
    let other_side = [transfer_line("12", "50,00", SAVINGS, PEKAO_FIRST)];
    home.import(&other_side, &[transfer(0, home.main, None)]);
    let linked = home.open(&[out("-50,00", SAVINGS)]);
    assert_eq!(shown(&linked, 0)["state"], "linked");
    check("link", &linked, 0);
    let unclear = home.open(&[out("-51,00", SAVINGS)]);
    check("possible side of a saved transfer", &unclear, 0);

    let home = start("rule-duplicate");
    let (manual, _) = home.purchase(home.main, "2030-02-10", &[5000]);
    let one = home.open(&[out("-50,00", STRANGER)]);
    assert_eq!((&shown(&one, 0)["state"], &shown(&one, 0)["suggestion"]["transaction_id"]), (&json!("possible_duplicate"), &json!(manual)));
    check("preselected duplicate", &one, 0);
    let two = home.open(&[out("-50,00", STRANGER), out("-50,00", STRANGER)]);
    assert!(shown(&two, 0)["suggestion"].is_null());
    check("unclear duplicate", &two, 0);
}

#[test]
fn a_refund_of_an_imported_purchase_is_never_changed_by_a_rule() {
    let home = Household::new("rule-refund");
    add(&home, &[rule("sklep", home.food), rule("zwrot", home.salary)]);
    let rows = [main_line("11", "-10,00", "Sklep"), main_line("12", "10,00", "Zwrot")];
    let view = home.open(&rows);
    assert_eq!(categories(&view), [Some(home.food), Some(home.salary)]);
    home.decide(view.token, &[category(0, home.food), refund_of_row(1, 0)]).unwrap();
    assert_eq!((home.number("SELECT COUNT(*) FROM refunds"), home.balances()[0].as_str()), (1, "Main 100"));
}

#[test]
fn rows_with_partly_overlapping_lists_get_no_rule_also_after_an_answer() {
    let cards = Cards::new("rule-overlap");
    let home = &cards.home;
    add(home, &[rule("kawiarnia", home.food)]);
    let files = [card_file(&[ALIOR_FIRST, ALIOR_SECOND], &["Kawiarnia"]), card_file(&[ALIOR_SECOND, ALIOR_THIRD], &["Kawiarnia"])];
    let view = cards.open(&files, &[0, 2]);
    let asked = view.review.as_ref().unwrap().rows.iter().find(|row| row.matching.is_undecided()).unwrap().id;
    let first = 1 - asked;
    assert_eq!((shown(&view, asked)["rule"].is_null(), &shown(&view, first)["rule"]["pattern"]), (true, &json!("kawiarnia")));
    let answer = |answer: Option<OverlapAnswer>| answer_overlap(&home.db, view.token, asked, answer, TODAY).unwrap();
    let added = answer(Some(OverlapAnswer::AddAsNew));
    assert_eq!((&shown(&added, asked)["rules_allowed"], &shown(&added, asked)["rule"]), (&json!(true), &Value::Null));
    assert!(answer(Some(OverlapAnswer::SameTransaction { row_id: first })).review.unwrap().rows.iter().all(|row| row.id == first || row.rule.is_none()));
    assert!(answer(None).review.unwrap().rows.iter().all(|row| row.id == first || row.rule.is_none()));
}

#[test]
fn a_rule_follows_the_account_of_the_row_and_goes_when_it_is_no_longer_allowed() {
    let cards = Cards::new("rule-account");
    let home = &cards.home;
    let [first, second, _] = cards.accounts;
    let housing = home.number("SELECT id FROM categories WHERE name = 'Mieszkanie'");
    add(home, &[rule("kawiarnia", home.food), RuleInput { account_id: Some(second), ..rule("kawiarnia", housing) }]);
    let view = cards.open(&[card_file(&[ALIOR_FIRST, ALIOR_SECOND], &["Kawiarnia 5"])], &[0]);
    assert_eq!(categories(&view), [Some(home.food)]);
    let change = |account: i64| change_row_account(&home.db, view.token, 0, account, TODAY).unwrap();
    assert_eq!(categories(&change(second)), [Some(housing)]);
    home.purchase(first, "2030-02-11", &[1000]);
    home.run(&format!("UPDATE transactions SET account_id = {first}"));
    home.view(view.token).unwrap();
    let moved = change(first);
    assert_eq!((&shown(&moved, 0)["state"], &shown(&moved, 0)["rules_allowed"], categories(&moved)), (&json!("possible_duplicate"), &json!(false), vec![None]));
    assert_eq!(categories(&change(second)), [Some(housing)]);

    home.run(&format!("UPDATE accounts SET archived_at = 'x' WHERE id = {second}"));
    let archived = home.view(view.token).unwrap();
    assert_eq!((shown(&archived, 0)["account_id"].is_null(), categories(&archived)), (true, vec![None]));
}

#[test]
fn a_restored_row_gets_a_rule_like_a_new_one_and_hidden_rows_get_none() {
    let home = Household::new("rule-restored");
    let rows = [main_line("11", "-10,00", "Sklep")];
    home.import(&rows, &[skip(0)]);
    add(&home, &[rule("sklep", home.food)]);
    let token = home.pekao(&rows);
    let hidden = with_import(&home.db, token, |conn, import| import.hidden_rows(conn)).unwrap();
    assert!(hidden[0].row.rule.is_none());
    assert_eq!(with_import(&home.db, token, |conn, import| import.row_rules(conn)).unwrap(), []);
    assert_eq!(categories(&restore_row(&home.db, token, 0, true, TODAY).unwrap()), [Some(home.food)]);
    assert_eq!(categories(&restore_row(&home.db, token, 0, false, TODAY).unwrap()), []);
}

#[test]
fn rules_changed_during_the_review_are_worked_out_again_and_never_block_the_save() {
    let home = Household::new("rule-changes");
    let rows = [main_line("11", "-10,00", "Sklep 1"), main_line("12", "-20,00", "Sklep 2"), main_line("13", "5,00", "Sklep zwrot")];
    let view = home.open(&rows);
    assert_eq!(categories(&view), [None, None, None]);
    let found = |rows: Vec<RowRule>| rows.into_iter().map(|row| (row.row_id, row.rule.id, row.rule.category_id)).collect::<Vec<_>>();
    let (food, housing) = (home.food, home.number("SELECT id FROM categories WHERE name = 'Mieszkanie'"));
    let saved = save_rule(&home.db, view.token, None, rule("SKLEP", food)).unwrap();
    assert_eq!(found(saved), [(0, 1, food), (1, 1, food)]);
    assert_eq!(save_rule(&home.db, view.token, None, rule("sklep", housing)).unwrap_err(), "import_rule_exists|[1,\"sklep\",\"Jedzenie\"]");
    assert_eq!(found(save_rule(&home.db, view.token, Some(1), rule("sklep", housing)).unwrap()), [(0, 1, housing), (1, 1, housing)]);
    assert_eq!(found(save_rule(&home.db, view.token, None, rule("sklep 2", food)).unwrap()), [(0, 1, housing), (1, 2, food)]);
    let rules = home.texts("SELECT pattern FROM import_rules ORDER BY id");
    assert_eq!(save_rule(&home.db, view.token + 1, None, rule("late", food)).unwrap_err(), "import_expired");
    assert_eq!(save_rule(&home.db, view.token, None, rule("ab", food)).unwrap_err(), "import_rule_too_short");
    assert_eq!(home.texts("SELECT pattern FROM import_rules ORDER BY id"), rules);

    home.run("DELETE FROM import_rules WHERE id = 2");
    let batch = home.decide(view.token, &[category(0, housing), category(1, food), category(2, home.salary)]).unwrap().batch_id.unwrap();
    assert_eq!(home.texts("SELECT category_id || '' FROM transaction_lines ORDER BY id"), [housing, food, home.salary].map(|id| id.to_string()));
    undo_import(&home.db, batch).unwrap();
    assert_eq!(home.texts("SELECT pattern FROM import_rules"), ["sklep"]);
}

#[test]
fn a_category_that_a_rule_filled_in_is_checked_again_when_saving() {
    let home = Household::new("rule-archived");
    home.run("UPDATE settings SET value = '1' WHERE key = 'module_properties'");
    add(&home, &[rule("sklep", home.food), RuleInput { asset_id: Some(1), ..rule("rachunek", home.power) }]);
    let view = home.open(&[main_line("11", "-10,00", "Sklep"), main_line("11", "-11,00", "Rachunek")]);
    assert_eq!(categories(&view), [Some(home.food), Some(home.power)]);
    let before = home.everything().len();
    let decisions = [category(0, home.food), on_property(1, home.power, 1)];
    for (column, table, id, error) in [("archived_at", "categories", home.food, "import_category_unavailable"), ("archived_at", "assets", 1, "asset_archived")] {
        home.run(&format!("UPDATE {table} SET {column} = 'x' WHERE id = {id}"));
        assert!(categories(&home.view(view.token).unwrap()).contains(&None));
        assert!(home.decide(view.token, &decisions).unwrap_err().ends_with(error));
        home.run(&format!("UPDATE {table} SET {column} = NULL WHERE id = {id}"));
    }
    assert_eq!((home.everything().len(), home.number("SELECT COUNT(*) FROM transactions")), (before, 0));
    home.view(view.token).unwrap();
    home.decide(view.token, &decisions).unwrap();
}

#[test]
fn proposals_from_imported_rows_match_those_rows_and_hide_account_numbers() {
    let home = Household::new("rule-history");
    let titles = ["Sklep Żółty 12 MIASTO ref:1", "SKLEP ŻÓŁTY 7 ref:22", "Sklep  Żółty ref:333"].map(String::from);
    let mut rows: Vec<String> = titles.iter().enumerate().map(|(index, title)| main_line(&format!("1{index}"), "-10,00", title)).collect();
    rows.extend((0..3).map(|index| line(&format!("2{index}"), "-5,00", "PLN", PEKAO_FIRST, &format!("Kawiarnia Testowa {PEKAO_OTHER}"), &format!("Zakup {index}"))));
    rows.extend((0..3).map(|index| line(&format!("2{index}"), "-7,00", "PLN", PEKAO_FIRST, "NL 69 TEST 0000 0000 01", &format!("{index}"))));
    let token = home.pekao(&rows);
    let decisions: Vec<Value> = (0..9).map(|id| category(id, home.food)).collect();
    home.decide(token, &decisions).unwrap();
    let found = home.with(|conn| suggest(conn)).unwrap();
    let patterns: Vec<(&str, usize)> = found.proposals.iter().map(|proposal| (proposal.pattern.as_str(), proposal.lines)).collect();
    assert_eq!(patterns, [("kawiarnia testowa", 3), ("sklep zolty", 3)]);
    let text = serde_json::to_string(&found).unwrap();
    assert!(!text.contains("0001") && !text.contains('*') && !text.to_lowercase().contains("nl"));

    home.run("DELETE FROM import_rows; DELETE FROM transactions");
    let inputs: Vec<RuleInput> = found.proposals.iter().map(|p| rule(&p.pattern, p.category_id)).collect();
    add(&home, &inputs);
    assert_eq!(categories(&home.open(&rows))[..6], [Some(home.food); 6]);
}

#[test]
fn a_linked_manual_transaction_uses_the_bank_text() {
    let home = Household::new("rule-linked");
    for day in ["10", "14", "18"] {
        let (manual, _) = home.purchase(home.main, &format!("2030-02-{day}"), &[1000]);
        let view = home.open(&[main_line(day, "-10,00", &format!("Piekarnia {day}"))]);
        home.decide(view.token, &[same(0, manual)]).unwrap();
    }
    let found = home.with(|conn| suggest(conn)).unwrap();
    assert_eq!(found.proposals.iter().map(|p| p.pattern.as_str()).collect::<Vec<_>>(), ["piekarnia"]);
}

#[test]
fn two_thousand_rows_and_three_hundred_rules() {
    let home = Household::new("rule-timing");
    let rules: Vec<RuleInput> = (0..300).map(|index| rule(&format!("sklep numer {}", if index < 299 { format!("x{index}") } else { String::new() }), home.food)).collect();
    add(&home, &rules);
    let rows: String = (0..2000)
        .map(|index| line(&format!("{:02}", 1 + index % 28), &format!("-{},{:02}", 10 + index / 100, index % 100), "PLN", PEKAO_FIRST, "Sklep numer", &format!("Zakup w sklepie internetowym ref:{index}")))
        .collect();
    let started = Instant::now();
    let view = home.start(Bank::Pekao, &[pekao(&rows)]);
    println!("2000 rows opened with 300 rules in {:?}", started.elapsed());
    assert!(categories(&view).iter().all(|category| *category == Some(home.food)));
    let started = Instant::now();
    let found = with_import(&home.db, view.token, |conn, import| import.row_rules(conn)).unwrap();
    println!("the rules of 2000 rows worked out again in {:?}", started.elapsed());
    assert_eq!(found.len(), 2000);
    let started = Instant::now();
    for index in 0..2000 {
        assert!(!matched_text("Sklep numer", &format!("Zakup w sklepie internetowym ref:{index}")).is_empty());
    }
    println!("2000 texts prepared in {:?}", started.elapsed());
}
