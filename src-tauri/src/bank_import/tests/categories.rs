use super::household::*;
use super::ubs::{card_file, card_line, decide_all, review};
use super::*;
use crate::bank_import::categories::{self, BankCategoryChoice};
use crate::bank_import::save::Choice;
use crate::bank_import::session::{BankCategoryView, FilledCategory, ImportView};
use crate::bank_import::{batches, choose_bank_category};
use crate::import_rules::{RuleInput, save_and};
use serde_json::json;

const DUTY_FREE: &str = "duty free shop";

struct Cards {
    home: Household,
    card: i64,
}

impl Cards {
    fn new(name: &str) -> Cards {
        let home = Household::new(name);
        home.run("INSERT INTO exchange_rates (currency, date, rate) VALUES ('CHF', '2030-01-01', 4.5)");
        let card = home.account("Card", "CHF", "2030-01-01", "");
        Cards { home, card }
    }

    fn view(&self, rows: &[String]) -> ImportView {
        let view = self.home.start(Bank::Ubs, &[card_file(rows)]);
        if view.numbers.iter().all(|number| number.saved) {
            return view;
        }
        self.home.save(view.token, json!({ "numbers": [{ "number_id": 0, "account_id": self.card }], "groups": [] })).unwrap()
    }

    fn choose(&self, view: &ImportView, key: &str, choice: BankCategoryChoice) -> ImportView {
        choose_bank_category(&self.home.db, view.token, key, choice, TODAY).unwrap()
    }

    fn category(&self, name: &str, scope: &str) -> i64 {
        self.home.with(|conn| crate::commands::insert_category(conn, "expense", name, None, scope)).unwrap()
    }
}

fn purchase(day: &str, shop: &str, sector: &str) -> String {
    card_line(&format!("{day}.02.2030"), shop, sector, "10.00", "", &format!("{day}.02.2030"))
}

fn filled(view: &ImportView) -> Vec<Option<(i64, bool)>> {
    let category = |filled: &FilledCategory| match filled.choice {
        Choice::Category { category_id, .. } => (category_id, filled.needs_asset),
        _ => panic!("not a category"),
    };
    review(view).rows.iter().map(|row| row.filled.as_ref().map(category)).collect()
}

fn asked(view: &ImportView) -> Vec<(String, usize, Option<BankCategoryChoice>)> {
    review(view).bank_categories.iter().map(|BankCategoryView { name, rows, choice, .. }| (name.clone(), *rows, *choice)).collect()
}

fn duty_free(rows: usize, choice: Option<BankCategoryChoice>) -> Vec<(String, usize, Option<BankCategoryChoice>)> {
    vec![("Duty free shop".to_string(), rows, choice)]
}

#[test]
fn a_link_from_the_first_import_fills_the_second_and_the_bank_data_keeps_the_name() {
    let cards = Cards::new("bank-category-link");
    let view = cards.view(&[purchase("10", "SHOP ONE", "Duty free shop"), purchase("11", "SHOP TWO", "duty FREE shop")]);
    assert_eq!((asked(&view), filled(&view)), (duty_free(2, None), vec![None, None]));
    let chosen = BankCategoryChoice::Category { category_id: cards.home.food };
    let view = cards.choose(&view, DUTY_FREE, chosen);
    assert_eq!((asked(&view), filled(&view)), (duty_free(2, Some(chosen)), vec![Some((cards.home.food, false)); 2]));
    decide_all(&cards.home, &view);

    let view = cards.view(&[card_line("12.02.2030", "SHOP THREE", "DUTY FREE SHOP", "12.50", "", "12.02.2030")]);
    assert_eq!((asked(&view), filled(&view)), (vec![], vec![Some((cards.home.food, false))]));
    decide_all(&cards.home, &view);
    assert_eq!(cards.home.texts("SELECT bank_category FROM import_rows ORDER BY id"), ["Duty free shop", "duty FREE shop", "DUTY FREE SHOP"]);
    assert_eq!(cards.home.texts("SELECT name FROM bank_categories"), ["Duty free shop"]);
}

#[test]
fn cancel_and_undo_keep_the_link() {
    let cards = Cards::new("bank-category-undo");
    let view = cards.view(&[purchase("10", "SHOP ONE", "Duty free shop")]);
    cards.choose(&view, DUTY_FREE, BankCategoryChoice::Category { category_id: cards.home.food });
    let view = cards.view(&[purchase("10", "SHOP ONE", "Duty free shop")]);
    assert_eq!((asked(&view), filled(&view)), (vec![], vec![Some((cards.home.food, false))]));
    let batch = decide_all(&cards.home, &view).unwrap();
    batches::undo_import(&cards.home.db, batch).unwrap();
    let view = cards.view(&[purchase("10", "SHOP ONE", "Duty free shop")]);
    assert_eq!((asked(&view), filled(&view)), (vec![], vec![Some((cards.home.food, false))]));
}

#[test]
fn a_bank_category_with_the_same_folded_name_links_itself_and_an_empty_one_never() {
    let cards = Cards::new("bank-category-same-name");
    let view = cards.view(&[purchase("10", "SHOP ONE", "JÉDZENIE"), purchase("11", "SHOP TWO", "")]);
    assert_eq!((asked(&view), filled(&view)), (vec![], vec![Some((cards.home.food, false)), None]));
    assert_eq!(cards.home.texts("SELECT name || '=' || category_id FROM bank_categories"), [format!("JÉDZENIE={}", cards.home.food)]);
}

#[test]
fn a_link_to_an_archived_category_is_asked_again() {
    let cards = Cards::new("bank-category-archived");
    let old = cards.category("Old shops", "general");
    let view = cards.view(&[purchase("10", "SHOP ONE", "Duty free shop")]);
    cards.choose(&view, DUTY_FREE, BankCategoryChoice::Category { category_id: old });
    cards.home.run(&format!("UPDATE categories SET archived_at = '2030-02-01' WHERE id = {old}"));
    let view = cards.view(&[purchase("10", "SHOP ONE", "Duty free shop")]);
    assert_eq!((asked(&view), filled(&view)), (duty_free(1, None), vec![None]));
}

#[test]
fn each_leaves_the_rows_undecided_and_is_not_asked_again() {
    let cards = Cards::new("bank-category-each");
    let view = cards.view(&[purchase("10", "SHOP ONE", "Duty free shop")]);
    let view = cards.choose(&view, DUTY_FREE, BankCategoryChoice::Each);
    assert_eq!((asked(&view), filled(&view)), (duty_free(1, Some(BankCategoryChoice::Each)), vec![None]));
    let view = cards.view(&[purchase("10", "SHOP ONE", "Duty free shop")]);
    assert_eq!((asked(&view), filled(&view)), (vec![], vec![None]));
}

#[test]
fn create_makes_the_category_and_links_it() {
    let cards = Cards::new("bank-category-create");
    let view = cards.view(&[purchase("10", "SHOP ONE", "Duty free shop")]);
    let view = cards.choose(&view, DUTY_FREE, BankCategoryChoice::Create);
    let created = cards.home.number("SELECT id FROM categories WHERE name = 'Duty free shop' AND kind = 'expense' AND scope = 'general'");
    assert_eq!(filled(&view), [Some((created, false))]);
    assert_eq!(asked(&view), duty_free(1, Some(BankCategoryChoice::Category { category_id: created })));
}

#[test]
fn income_rows_are_not_filled_or_asked_about() {
    let cards = Cards::new("bank-category-income");
    let refund = card_line("10.02.2030", "SHOP ONE", "Duty free shop", "", "10.00", "10.02.2030");
    let view = cards.view(&[refund.clone()]);
    assert_eq!(asked(&view), []);
    cards.home.with(|conn| categories::choose(conn, Bank::Ubs, "Duty free shop", BankCategoryChoice::Category { category_id: cards.home.food })).unwrap();
    assert_eq!(filled(&cards.view(&[refund])), [None]);
}

#[test]
fn a_category_that_needs_a_property_fills_only_the_category() {
    let cards = Cards::new("bank-category-property");
    let repairs = cards.category("Repairs", "property");
    let view = cards.view(&[purchase("10", "SHOP ONE", "Duty free shop")]);
    let view = cards.choose(&view, DUTY_FREE, BankCategoryChoice::Category { category_id: repairs });
    assert_eq!(filled(&view), [Some((repairs, true))]);
    assert!(review(&view).rows[0].rule.is_none());
}

#[test]
fn a_rule_wins_over_the_bank_category_and_an_unusable_best_rule_blocks_it() {
    let cards = Cards::new("bank-category-rule");
    let bars = cards.category("Bars", "general");
    let rule = RuleInput { pattern: "test bar".into(), account_id: None, category_id: bars, asset_id: None };
    cards.home.with(|conn| save_and(conn, None, &[rule], |_| Ok(()))).unwrap();
    cards.home.with(|conn| categories::choose(conn, Bank::Ubs, "Duty free shop", BankCategoryChoice::Category { category_id: cards.home.food })).unwrap();
    let rows = [purchase("10", "TEST BAR", "Duty free shop"), purchase("11", "OTHER SHOP", "Duty free shop")];
    let view = cards.view(&rows);
    let rules: Vec<Option<i64>> = review(&view).rows.iter().map(|row| row.rule.as_ref().map(|rule| rule.category_id)).collect();
    assert_eq!((rules, filled(&view)), (vec![Some(bars), None], vec![None, Some((cards.home.food, false))]));
    cards.home.run(&format!("UPDATE categories SET archived_at = '2030-02-01' WHERE id = {bars}"));
    let view = cards.view(&rows);
    assert!(review(&view).rows.iter().all(|row| row.rule.is_none()));
    assert_eq!(filled(&view), [None, Some((cards.home.food, false))]);
}

#[test]
fn merging_categories_moves_the_link_and_deleting_one_removes_it() {
    let cards = Cards::new("bank-category-merge");
    let shops = cards.category("Shops", "general");
    let bars = cards.category("Bars", "general");
    cards.home.with(|conn| {
        categories::choose(conn, Bank::Ubs, "Duty free shop", BankCategoryChoice::Category { category_id: shops })?;
        categories::choose(conn, Bank::Ubs, "Bars", BankCategoryChoice::Category { category_id: bars })
    })
    .unwrap();
    cards.home.with(|conn| crate::commands::merge(conn, shops, cards.home.food)).unwrap();
    cards.home.run(&format!("DELETE FROM categories WHERE id = {bars}"));
    let links = cards.home.with(|conn| categories::list(conn)).unwrap();
    let found: Vec<(&str, Option<i64>, Option<&str>, bool)> =
        links.iter().map(|link| (link.name.as_str(), link.category_id, link.category_name.as_deref(), link.usable)).collect();
    assert_eq!(found, [("Duty free shop", Some(cards.home.food), Some("Jedzenie"), true)]);
}

#[test]
fn settings_change_and_delete_a_link() {
    let cards = Cards::new("bank-category-settings");
    cards.home.with(|conn| categories::choose(conn, Bank::Ubs, "Duty free shop", BankCategoryChoice::Each)).unwrap();
    cards.home.with(|conn| categories::update(conn, Bank::Ubs, DUTY_FREE, Some(cards.home.food))).unwrap();
    assert_eq!(cards.home.number("SELECT category_id FROM bank_categories"), cards.home.food);
    assert_eq!(cards.home.with(|conn| categories::update(conn, Bank::Ubs, DUTY_FREE, Some(cards.home.salary))).unwrap_err(), "import_category_unavailable");
    cards.home.with(|conn| categories::delete(conn, Bank::Ubs, DUTY_FREE)).unwrap();
    assert_eq!(cards.home.number("SELECT COUNT(*) FROM bank_categories"), 0);
    assert_eq!(cards.home.with(|conn| categories::delete(conn, Bank::Ubs, DUTY_FREE)).unwrap_err(), "not_found");
}
