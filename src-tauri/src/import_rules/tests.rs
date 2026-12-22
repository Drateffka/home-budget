use super::history::{Proposal, suggest};
use super::*;
use crate::assets::{DisposalInput, dispose_asset, undo_disposal};
use crate::commands::{UndoLog, archive_category, merge, query_accounts, query_categories, remove_account, remove_category};
use crate::db;
use rusqlite::params;
use std::path::Path;
use std::time::Instant;

const MAIN: i64 = 1;
const CARD: i64 = 2;
const OLD: i64 = 3;
const FLAT: i64 = 1;
const HOUSE: i64 = 2;
const CAR: i64 = 3;

struct Home {
    conn: Connection,
    food: i64,
    home: i64,
    salary: i64,
    power: i64,
    gas: i64,
    group: i64,
}

fn category(conn: &Connection, name: &str) -> i64 {
    conn.query_row("SELECT id FROM categories WHERE name = ?1", params![name], |r| r.get(0)).unwrap()
}

fn rule(pattern: &str, category_id: i64) -> RuleInput {
    RuleInput { pattern: pattern.into(), account_id: None, category_id, asset_id: None }
}

fn on(account_id: i64, rule: RuleInput) -> RuleInput {
    RuleInput { account_id: Some(account_id), ..rule }
}

fn with_asset(asset_id: i64, rule: RuleInput) -> RuleInput {
    RuleInput { asset_id: Some(asset_id), ..rule }
}

fn exists(id: i64, pattern: &str, category: &str) -> String {
    format!("import_rule_exists|[{id},\"{pattern}\",\"{category}\"]")
}

impl Home {
    fn scoped(&self, scope: &str) -> i64 {
        self.conn.query_row("SELECT MIN(id) FROM categories WHERE scope = ?1", params![scope], |r| r.get(0)).unwrap()
    }

    fn new() -> Home {
        let conn = db::open(Path::new(":memory:")).unwrap();
        db::seed_categories(&conn, "pl").unwrap();
        conn.execute_batch(
            "INSERT INTO accounts (id, name, type, currency, opening_balance, opening_date, archived_at) VALUES
                (1, 'Main', 'current', 'PLN', 0, '2030-01-01', NULL), (2, 'Card', 'credit_card', 'PLN', 0, '2030-01-01', NULL),
                (3, 'Old', 'current', 'PLN', 0, '2030-01-01', '2030-02-01');
             INSERT INTO assets (id, kind, role, name, currency) VALUES
                (1, 'real_estate', 'rental', 'Flat', 'PLN'), (2, 'other', 'own_use', 'House', 'PLN'), (3, 'vehicle', 'vehicle', 'Car', 'PLN');
             UPDATE settings SET value = '1' WHERE key = 'module_properties';",
        )
        .unwrap();
        let [food, home, salary, power, gas, group] =
            ["Jedzenie", "Mieszkanie", "Wynagrodzenie", "Prąd", "Gaz", "Nieruchomości"].map(|name| category(&conn, name));
        Home { conn, food, home, salary, power, gas, group }
    }

    fn run(&self, sql: &str) {
        self.conn.execute_batch(sql).unwrap();
    }

    fn create(&mut self, rules: &[RuleInput]) -> Res<()> {
        save(&mut self.conn, None, rules)
    }

    fn update(&mut self, id: i64, rule: RuleInput) -> Res<()> {
        save(&mut self.conn, Some(id), &[rule])
    }

    fn views(&self) -> Vec<RuleView> {
        Rules::load(&self.conn).unwrap().views()
    }

    fn problem(&self, id: i64) -> Option<Problem> {
        self.views().into_iter().find(|rule| rule.id == id).unwrap().problem
    }

    fn texts(&self, sql: &str) -> Vec<String> {
        self.conn.prepare(sql).unwrap().query_map([], |r| r.get(0)).unwrap().collect::<rusqlite::Result<_>>().unwrap()
    }

    fn stored(&self) -> Vec<String> {
        self.texts(
            "SELECT concat_ws(' ', id, pattern, match_type, COALESCE(account_id, '-'), category_id, COALESCE(asset_id, '-'), COALESCE(tag_ids, '-'), priority)
             FROM import_rules ORDER BY id",
        )
    }

    fn applied(&self, text: &str, account_id: i64, amount: i64) -> Option<i64> {
        Rules::load(&self.conn).unwrap().apply(&prepared(text), account_id, amount).map(|rule| rule.id)
    }

    fn line(&self, kind: &str, description: &str, account_id: i64, lines: &[(i64, Option<i64>)]) -> i64 {
        self.conn
            .execute(
                "INSERT INTO transactions (kind, date, description, account_id, amount, rate_to_base) VALUES (?1, '2030-02-01', ?2, ?3, ?4, 1)",
                params![kind, description, account_id, 100 * lines.len() as i64],
            )
            .unwrap();
        let id = self.conn.last_insert_rowid();
        for (category_id, asset_id) in lines {
            self.conn
                .execute(
                    "INSERT INTO transaction_lines (transaction_id, amount, category_id, asset_id) VALUES (?1, 100, ?2, ?3)",
                    params![id, category_id, asset_id],
                )
                .unwrap();
        }
        id
    }

    fn expenses(&self, count: usize, description: &str, account_id: i64, category_id: i64) {
        for _ in 0..count {
            self.line("expense", description, account_id, &[(category_id, None)]);
        }
    }

    fn bank_row(&self, transaction_id: i64, account_id: i64, amount: i64, counterparty: &str, title: &str) {
        self.run("INSERT OR IGNORE INTO import_batches (id, bank, files) VALUES (1, 'erste', '[]')");
        self.conn
            .execute(
                "INSERT INTO import_rows (batch_id, bank, account_id, account_number, row_key, booking_date, transaction_date, amount, currency,
                                          counterparty, title, raw, status, transaction_id)
                 VALUES (1, 'erste', ?2, '1', 'key', '2030-02-01', '2030-02-01', ?3, 'PLN', ?4, ?5, '[]', 'created', ?1)",
                params![transaction_id, account_id, amount, counterparty, title],
            )
            .unwrap();
    }

    fn proposals(&self) -> Vec<Proposal> {
        suggest(&self.conn).unwrap().proposals
    }

    fn proposed(&self) -> Vec<(String, Option<i64>, i64, usize)> {
        self.proposals().into_iter().map(|found| (found.pattern, found.account_id, found.category_id, found.lines)).collect()
    }
}

fn inputs(proposals: &[Proposal]) -> Vec<RuleInput> {
    let input = |found: &Proposal| RuleInput {
        pattern: found.pattern.clone(),
        account_id: found.account_id,
        category_id: found.category_id,
        asset_id: found.asset_id,
    };
    proposals.iter().map(input).collect()
}

#[test]
fn a_rule_is_saved_normalised_and_unused_columns_never_change() {
    let mut h = Home::new();
    h.create(&[rule("  ŻABKA \u{a0} - Łódź ", h.food)]).unwrap();
    assert_eq!(h.stored(), [format!("1 zabka lodz contains - {} - - 0", h.food)]);
    h.run("UPDATE import_rules SET tag_ids = '[4]', priority = 7");
    h.update(1, with_asset(FLAT, on(MAIN, rule("Gaz 24", h.gas)))).unwrap();
    assert_eq!(h.stored(), [format!("1 gaz 24 contains 1 {} 1 [4] 7", h.gas)]);
    assert_eq!(
        h.views(),
        [RuleView {
            id: 1,
            pattern: "gaz 24".into(),
            account_id: Some(MAIN),
            account_name: Some("Main".into()),
            category_id: h.gas,
            category_name: "Gaz".into(),
            asset_id: Some(FLAT),
            asset_name: Some("Flat".into()),
            problem: None,
        }]
    );
    delete(&h.conn, 1).unwrap();
    assert_eq!(delete(&h.conn, 1).unwrap_err(), "not_found");
    assert!(h.views().is_empty());
}

#[test]
fn every_wrong_rule_is_refused_and_nothing_is_saved() {
    let mut h = Home::new();
    h.run(&format!("UPDATE categories SET archived_at = '2030-01-01' WHERE id = {}; UPDATE assets SET archived_at = '2030-01-01' WHERE id = {HOUSE}", h.home));
    let cases = [
        (rule("ab 1", h.food), "import_rule_too_short"),
        (rule(" - 12 - ", h.food), "import_rule_too_short"),
        (rule("shop", 999), "import_category_unavailable"),
        (rule("shop", h.group), "import_category_unavailable"),
        (rule("shop", h.scoped("trip")), "import_category_unavailable"),
        (rule("shop", h.scoped("trip_group")), "import_category_unavailable"),
        (rule("shop", h.home), "import_category_unavailable"),
        (on(OLD, rule("shop", h.food)), "import_account_unavailable"),
        (on(99, rule("shop", h.food)), "import_account_unavailable"),
        (rule("shop", h.gas), "property_required"),
        (with_asset(FLAT, rule("shop", h.food)), "property_category_required"),
        (with_asset(CAR, rule("shop", h.salary)), "unknown_asset"),
        (with_asset(99, rule("shop", h.gas)), "unknown_asset"),
        (with_asset(HOUSE, rule("shop", h.gas)), "asset_archived"),
    ];
    for (wrong, error) in cases {
        assert_eq!(h.create(&[rule("first", h.food), wrong.clone()]).unwrap_err(), error, "{wrong:?}");
        assert!(h.stored().is_empty());
    }
    h.create(&[with_asset(FLAT, rule("rent", h.salary))]).unwrap();
    assert_eq!(h.update(9, rule("shop", h.food)).unwrap_err(), "not_found");
    h.run("UPDATE settings SET value = '0' WHERE key = 'module_properties'");
    assert_eq!(h.create(&[with_asset(FLAT, rule("gas bill", h.gas))]).unwrap_err(), "import_rule_properties_off");
    assert_eq!(h.stored().len(), 1);
}

#[test]
fn the_same_pattern_and_account_is_refused_with_the_name_of_the_other_rule() {
    let mut h = Home::new();
    h.create(&[rule("żabka", h.food), on(MAIN, rule("Zabka", h.home)), on(CARD, rule("ZABKA ", h.food))]).unwrap();
    let before = h.stored();
    assert_eq!(h.create(&[rule(" ZABKA", h.home)]).unwrap_err(), exists(1, "zabka", "Jedzenie"));
    assert_eq!(h.create(&[on(MAIN, rule("żabka", h.home))]).unwrap_err(), exists(2, "zabka", "Mieszkanie"));
    assert_eq!(h.update(3, on(MAIN, rule("zabka", h.food))).unwrap_err(), exists(2, "zabka", "Mieszkanie"));
    assert_eq!(h.create(&[rule("new | \"shop\"", h.food), rule("NEW | \"shop\"", h.food)]).unwrap_err(), "import_rule_exists|[4,\"new | \\\"shop\\\"\",\"Jedzenie\"]");
    assert_eq!(h.stored(), before);
    h.update(1, rule("zabka", h.home)).unwrap();
    assert_eq!((h.stored().len(), h.applied("zabka", OLD, -1)), (3, Some(1)));
}

#[test]
fn an_edit_may_keep_an_unavailable_target_but_never_choose_one() {
    let mut h = Home::new();
    h.create(&[with_asset(FLAT, on(MAIN, rule("gas bill", h.gas))), rule("shop", h.food)]).unwrap();
    h.run(&format!(
        "UPDATE accounts SET archived_at = 'x' WHERE id = {MAIN}; UPDATE assets SET archived_at = 'x' WHERE id = {FLAT};
         UPDATE categories SET archived_at = 'x' WHERE id = {}",
        h.gas
    ));
    h.update(1, with_asset(FLAT, on(MAIN, rule("gas payment", h.gas)))).unwrap();
    assert_eq!((h.problem(1), h.applied("gas payment", MAIN, -1)), (Some(Problem::AccountArchived), None));
    let power = h.power;
    for (changed, error) in [
        (with_asset(FLAT, on(OLD, rule("gas", h.gas))), "import_account_unavailable"),
        (with_asset(HOUSE, on(MAIN, rule("gas", h.food))), "property_category_required"),
        (on(MAIN, rule("gas", h.gas)), "property_required"),
    ] {
        assert_eq!(h.update(1, changed).unwrap_err(), error);
    }
    assert_eq!(h.update(2, with_asset(FLAT, rule("shop", power))).unwrap_err(), "asset_archived");
    assert_eq!(h.update(2, rule("shop", h.gas)).unwrap_err(), "import_category_unavailable");
    h.update(1, with_asset(HOUSE, rule("gas payment", power))).unwrap();
    assert_eq!((h.problem(1), h.applied("gas payment", MAIN, -1)), (None, Some(1)));
    h.run("UPDATE settings SET value = '0' WHERE key = 'module_properties'");
    h.update(1, with_asset(HOUSE, rule("gas", power))).unwrap();
    assert_eq!((h.problem(1), h.applied("gas", MAIN, -1)), (Some(Problem::PropertiesOff), None));
}

#[test]
fn an_account_wins_then_the_longer_pattern_in_characters_then_the_newer_rule() {
    let mut h = Home::new();
    h.create(&[rule("sklep testowy", h.food), on(MAIN, rule("sklep", h.home)), rule("łąka żółta", h.food), rule("日本語日本語日", h.home), rule("kawa abc", h.food), rule("herb abc", h.home)])
        .unwrap();
    assert_eq!(h.applied("SKLEP testowy", MAIN, -1), Some(2));
    assert_eq!(h.applied("SKLEP testowy", CARD, -1), Some(1));
    assert_eq!(h.applied("sklep", CARD, -1), None);
    assert_eq!(h.applied("日本語日本語日 łąka żółta", MAIN, -1), Some(3));
    assert_eq!(h.applied("herb abc kawa abc", MAIN, -1), Some(6));
    h.update(5, rule("KAWA ABC", h.home)).unwrap();
    assert_eq!(h.applied("herb abc kawa abc", MAIN, -1), Some(6));
    h.update(5, rule("kawa abc", h.food)).unwrap();
    delete(&h.conn, 6).unwrap();
    h.create(&[rule("herb abc", h.food)]).unwrap();
    assert_eq!(h.applied("herb abc kawa abc", MAIN, -1), Some(6));
    for text in ["żabka", "Zabka", "ZABKA "] {
        h.run("DELETE FROM import_rules");
        h.create(&[rule("zabka", h.food)]).unwrap();
        assert_eq!(h.applied(text, MAIN, -1), Some(1), "{text}");
    }
}

#[test]
fn the_best_rule_decides_alone_also_when_it_cannot_be_used() {
    let mut h = Home::new();
    h.create(&[rule("shop", h.food), rule("shop one", h.home), with_asset(FLAT, rule("shop two", h.gas)), rule("shop pay", h.salary)]).unwrap();
    assert_eq!([h.applied("shop", MAIN, -1), h.applied("shop", MAIN, 1)], [Some(1), None]);
    assert_eq!([h.applied("shop pay", MAIN, 1), h.applied("shop pay", MAIN, -1)], [Some(4), None]);
    assert_eq!([h.applied("shop one", MAIN, -1), h.applied("shop two", MAIN, -1)], [Some(2), Some(3)]);
    archive_category(&h.conn, h.home, true).unwrap();
    assert_eq!((h.applied("shop one", MAIN, -1), h.problem(2)), (None, Some(Problem::CategoryArchived)));
    archive_category(&h.conn, h.home, false).unwrap();
    assert_eq!(h.applied("shop one", MAIN, -1), Some(2));
    h.run("UPDATE settings SET value = '0' WHERE key = 'module_properties'");
    assert_eq!((h.applied("shop two", MAIN, -1), h.problem(3)), (None, Some(Problem::PropertiesOff)));
    h.run("UPDATE settings SET value = '1' WHERE key = 'module_properties'");
    let sale = DisposalInput { disposal: "handed_over".into(), date: "2030-02-01".into(), price: None, account_id: None, note: String::new() };
    dispose_asset(&mut h.conn, FLAT, &sale, "2030-03-01").unwrap();
    assert_eq!((h.applied("shop two", MAIN, -1), h.problem(3)), (None, Some(Problem::PropertyArchived)));
    undo_disposal(&mut h.conn, FLAT).unwrap();
    assert_eq!((h.applied("shop two", MAIN, -1), h.problem(3)), (Some(3), None));
    h.create(&[on(MAIN, rule("sho", h.salary))]).unwrap();
    assert_eq!([h.applied("shop one", MAIN, -1), h.applied("shop one", CARD, -1)], [None, Some(2)]);
}

#[test]
fn old_rules_that_the_app_never_made_are_kept_marked_and_harmless() {
    let mut h = Home::new();
    h.run(&format!(
        "INSERT INTO import_rules (pattern, match_type, account_id, category_id, asset_id) VALUES
            ('^Sh[op', 'regex', {MAIN}, {food}, NULL), ('', 'contains', {MAIN}, {food}, NULL), ('ab', 'contains', NULL, {food}, NULL),
            ('GAS', 'contains', NULL, {gas}, NULL), ('RENT ', 'contains', NULL, {food}, {FLAT}), ('fuel', 'contains', NULL, {food}, {CAR}),
            ('all', 'contains', NULL, {group}, NULL), ('  SHOP', 'contains', NULL, {food}, NULL), ('shop', 'contains', NULL, {home}, NULL)",
        food = h.food, gas = h.gas, group = h.group, home = h.home
    ));
    let before = h.stored();
    let problems: Vec<Option<Problem>> = (1..=9).map(|id| h.problem(id)).collect();
    assert_eq!(
        problems,
        [
            Some(Problem::Regex),
            Some(Problem::TooShort),
            Some(Problem::TooShort),
            Some(Problem::PropertyRequired),
            Some(Problem::PropertyCategoryRequired),
            Some(Problem::NotAProperty),
            Some(Problem::CategoryNotAllowed),
            None,
            None,
        ]
    );
    assert_eq!(["^sh[op", "ab", "gas", "rent", "fuel", "all"].map(|text| h.applied(text, MAIN, -1)), [None; 6]);
    assert_eq!(h.applied("abc shop", MAIN, -1), Some(9));
    assert_eq!(h.update(1, rule("shop three", h.food)).unwrap_err(), "import_rule_regex");
    assert_eq!(h.create(&[rule("Shop", h.food)]).unwrap_err(), exists(9, "shop", "Mieszkanie"));
    assert_eq!(h.stored(), before);
    h.create(&[rule("^sh[op", h.food)]).unwrap();
    h.update(2, rule("abc", h.food)).unwrap();
    delete(&h.conn, 1).unwrap();
    assert!(suggest(&h.conn).unwrap().proposals.is_empty());
}

#[test]
fn a_merge_moves_rules_and_a_used_category_or_account_names_them() {
    let mut h = Home::new();
    h.run("INSERT INTO accounts (id, name, type, currency, opening_balance, opening_date) VALUES (4, 'Free', 'cash', 'PLN', 0, '2030-01-01')");
    h.create(&[rule("a | shop", h.home), on(4, rule("shop", h.home)), rule("shop", h.food), with_asset(FLAT, rule("gas bill", h.gas)), rule("pay", h.salary)]).unwrap();
    let used = |conn: &Connection, id: i64| query_categories(conn).unwrap().into_iter().find(|c| serde_json::to_value(c).unwrap()["id"] == id).map(|c| serde_json::to_value(c).unwrap()["import_rules"].clone());
    assert_eq!((used(&h.conn, h.home), used(&h.conn, h.power)), (Some(2.into()), Some(0.into())));
    assert_eq!(remove_category(&mut h.conn, h.home).unwrap_err(), "category_used_by_rules|{\"names\":[\"a | shop\",\"shop\"],\"others\":0}");
    assert_eq!(remove_account(&mut h.conn, 4).unwrap_err(), "account_used_by_rules|{\"names\":[\"shop\"],\"others\":0}");
    let account = query_accounts(&h.conn, "2030-02", None).unwrap().into_iter().map(|a| serde_json::to_value(a).unwrap()).find(|a| a["id"] == 4).unwrap();
    assert_eq!(account["in_use"], true);

    let (home, food, gas, power) = (h.home, h.food, h.gas, h.power);
    assert_eq!(merge(&mut h.conn, home, gas).unwrap_err(), "merge_scope_mismatch");
    assert_eq!(merge(&mut h.conn, gas, home).unwrap_err(), "merge_scope_mismatch");
    merge(&mut h.conn, home, food).unwrap();
    merge(&mut h.conn, gas, power).unwrap();
    let moved: Vec<(i64, Option<Problem>)> = h.views().iter().map(|rule| (rule.category_id, rule.problem)).collect();
    assert_eq!(moved, [(food, None), (power, None), (h.salary, None), (food, None), (food, None)]);
    assert_eq!((h.applied("gas bill", MAIN, -1), h.applied("shop", 4, -1)), (Some(4), Some(2)));

    let names: Vec<RuleInput> = (0..6).map(|i| rule(&format!("many {i}"), food)).collect();
    h.create(&names).unwrap();
    let error = remove_category(&mut h.conn, food).unwrap_err();
    assert_eq!(error, "category_used_by_rules|{\"names\":[\"a | shop\",\"many 0\",\"many 1\",\"many 2\",\"many 3\"],\"others\":4}");
}

#[test]
fn undoing_the_deletion_of_a_category_or_account_leaves_rules_alone() {
    let mut h = Home::new();
    h.run("INSERT INTO accounts (id, name, type, currency, opening_balance, opening_date) VALUES (4, 'Free', 'cash', 'PLN', 0, '2030-01-01')");
    h.create(&[on(4, rule("shop", h.home))]).unwrap();
    delete(&h.conn, 1).unwrap();
    h.create(&[rule("other", h.food)]).unwrap();
    let mut undo = UndoLog::default();
    let home = h.home;
    let category = undo.push("profile", remove_category(&mut h.conn, home).unwrap());
    let account = undo.push("profile", remove_account(&mut h.conn, 4).unwrap());
    assert_eq!(h.create(&[rule("shop", home)]).unwrap_err(), "import_category_unavailable");
    assert_eq!(h.create(&[on(4, rule("shop", h.food))]).unwrap_err(), "import_account_unavailable");
    undo.undo(&mut h.conn, "profile", account).unwrap();
    undo.undo(&mut h.conn, "profile", category).unwrap();
    h.create(&[on(4, rule("shop", home))]).unwrap();
    assert_eq!((h.applied("shop", 4, -1), h.applied("other", 4, -1)), (Some(2), Some(1)));
}

#[test]
fn history_needs_three_lines_and_eighty_percent() {
    let h = Home::new();
    h.expenses(2, "Two lines", MAIN, h.food);
    h.expenses(2, "Bułka", MAIN, h.food);
    h.expenses(1, " BUŁKA ", MAIN, h.food);
    h.expenses(8, "Exactly", MAIN, h.food);
    h.expenses(2, "exactly", MAIN, h.home);
    h.expenses(7, "Almost", MAIN, h.food);
    h.expenses(2, "Almost", MAIN, h.home);
    h.expenses(3, "Tied", MAIN, h.food);
    h.expenses(3, "Tied", MAIN, h.home);
    h.expenses(5, "", MAIN, h.food);
    h.expenses(5, "12 ab", MAIN, h.food);
    let long = format!("{} %_'\"|", "długi opis ".repeat(40));
    h.expenses(3, &long, MAIN, h.food);
    assert_eq!(h.proposed(), [("exactly".to_string(), None, h.food, 8), ("bulka".into(), None, h.food, 3), (prepared(&long), None, h.food, 3)]);
    let different: Vec<usize> = h.proposals().iter().map(|found| found.different).collect();
    assert_eq!(different, [2, 0, 0]);
    let again = h.proposals();
    assert_eq!(again, h.proposals());
}

#[test]
fn history_counts_split_lines_and_skips_transfers_refunds_and_moved_money() {
    let h = Home::new();
    let split = h.line("expense", "Market", MAIN, &[(h.food, None), (h.food, None), (h.food, None)]);
    h.run(&format!(
        "INSERT INTO transaction_lines (transaction_id, amount, to_account_id) VALUES ({split}, 100, {CARD});
         INSERT INTO transactions (kind, date, description, account_id, to_account_id, amount, amount_to, rate_to_base)
         SELECT 'transfer', '2030-02-01', 'Move', {MAIN}, {CARD}, 1, 1, 1 FROM categories LIMIT 5;
         INSERT INTO transactions (kind, date, description, account_id, amount, rate_to_base)
         SELECT 'income', '2030-02-01', 'Sale', {MAIN}, 1, 1 FROM categories LIMIT 5;
         INSERT INTO refunds (id, transaction_id, date) VALUES (1, {split}, '2030-02-02');
         INSERT INTO refund_lines (refund_id, line_id, amount) SELECT 1, MIN(id), 100 FROM transaction_lines"
    ));
    assert_eq!(h.proposed(), [("market".to_string(), None, h.food, 3)]);
}

#[test]
fn history_makes_one_rule_per_account_when_the_main_category_differs() {
    let h = Home::new();
    h.expenses(5, "Store", MAIN, h.food);
    h.expenses(4, "Store", CARD, h.home);
    h.expenses(9, "Few", MAIN, h.food);
    h.expenses(1, "Few", CARD, h.home);
    h.expenses(2, "Same", MAIN, h.food);
    h.expenses(2, "Same", CARD, h.food);
    h.expenses(3, "Closed", MAIN, h.food);
    h.expenses(4, "Closed", OLD, h.home);
    h.expenses(8, "Split evenly", MAIN, h.food);
    h.expenses(1, "Split evenly", CARD, h.food);
    h.expenses(1, "Split evenly", CARD, h.home);
    let (food, home) = (h.food, h.home);
    assert_eq!(
        h.proposed(),
        [
            ("few".to_string(), Some(MAIN), food, 9),
            ("split evenly".into(), Some(MAIN), food, 8),
            ("store".into(), Some(MAIN), food, 5),
            ("same".into(), None, food, 4),
            ("store".into(), Some(CARD), home, 4),
            ("closed".into(), Some(MAIN), food, 3),
        ]
    );
}

#[test]
fn history_never_makes_two_rules_for_both_directions_and_says_so() {
    let h = Home::new();
    let income = |count: usize, description: &str, account: i64| {
        for _ in 0..count {
            h.line("income", description, account, &[(h.salary, None)]);
        }
    };
    h.expenses(8, "Mostly out", MAIN, h.food);
    income(2, "Mostly out", MAIN);
    h.expenses(5, "Both", MAIN, h.food);
    income(5, "Both", MAIN);
    h.expenses(3, "By account", MAIN, h.food);
    income(3, "By account", CARD);
    h.expenses(1, "Not clear", MAIN, h.food);
    income(2, "Not clear", MAIN);
    let found = suggest(&h.conn).unwrap();
    assert_eq!(found.unclear_kinds, 1);
    let shown: Vec<(&str, Option<i64>, i64, bool)> =
        found.proposals.iter().map(|p| (p.pattern.as_str(), p.account_id, p.category_id, p.has_other_kind)).collect();
    assert_eq!(
        shown,
        [("mostly out", None, h.food, true), ("by account", Some(MAIN), h.food, false), ("by account", Some(CARD), h.salary, false)]
    );
}

#[test]
fn history_proposes_a_property_only_when_every_line_has_the_same_one() {
    let mut h = Home::new();
    let add = |description: &str, kind: &str, category: i64, assets: &[Option<i64>]| {
        for asset in assets {
            h.line(kind, description, MAIN, &[(category, *asset)]);
        }
    };
    add("Gas flat", "expense", h.gas, &[Some(FLAT); 3]);
    add("Gas both", "expense", h.gas, &[Some(FLAT), Some(FLAT), Some(FLAT), Some(FLAT), Some(HOUSE)]);
    add("Gas none", "expense", h.gas, &[None; 3]);
    add("Gas house", "expense", h.gas, &[Some(HOUSE); 3]);
    add("Rent flat", "income", h.salary, &[Some(FLAT); 3]);
    add("Rent mixed", "income", h.salary, &[Some(FLAT), Some(FLAT), None]);
    add("Car wash", "expense", h.food, &[Some(CAR); 3]);
    h.run(&format!("UPDATE assets SET archived_at = '2030-01-01' WHERE id = {HOUSE}"));
    let found = h.proposals();
    let shown: Vec<(&str, Option<&str>)> = found.iter().map(|p| (p.pattern.as_str(), p.asset_name.as_deref())).collect();
    assert_eq!(shown, [("gas flat", Some("Flat")), ("rent flat", Some("Flat"))]);
    h.create(&inputs(&found)).unwrap();
    assert!(h.proposals().is_empty() && h.views().iter().all(|rule| rule.problem.is_none()));
    h.run("DELETE FROM import_rules; UPDATE settings SET value = '0' WHERE key = 'module_properties'");
    assert!(h.proposals().is_empty());
    h.run("UPDATE settings SET value = '1' WHERE key = 'module_properties'");
    archive_category(&h.conn, h.gas, true).unwrap();
    assert_eq!(h.proposals().len(), 1);
}

#[test]
fn history_skips_descriptions_with_a_rule_also_an_archived_one_and_fills_in_the_other_accounts() {
    let mut h = Home::new();
    h.expenses(3, "Big store one", MAIN, h.food);
    h.expenses(4, "Corner", MAIN, h.food);
    h.expenses(3, "Corner", CARD, h.food);
    h.expenses(2, "Corner", OLD, h.food);
    h.create(&[rule("STORE", h.home), on(MAIN, rule("corner", h.food))]).unwrap();
    assert_eq!(h.proposed(), [("corner".to_string(), Some(CARD), h.food, 3)]);
    archive_category(&h.conn, h.home, true).unwrap();
    assert_eq!(h.proposed().len(), 1);
    h.create(&inputs(&h.proposals())).unwrap();
    assert!(h.proposals().is_empty());
    h.run("UPDATE import_rules SET match_type = 'regex'");
    assert_eq!(h.proposed(), [("corner".to_string(), None, h.food, 9), ("big store one".into(), None, h.food, 3)]);
}

#[test]
fn history_shows_how_many_lines_with_another_category_the_rule_would_match() {
    let h = Home::new();
    h.expenses(4, "Dom", MAIN, h.home);
    h.expenses(2, "Domowa pizza", MAIN, h.food);
    h.expenses(1, "Pizza z domu i dom", CARD, h.food);
    h.expenses(1, "Domek", CARD, h.home);
    h.line("income", "Dom", MAIN, &[(h.salary, None)]);
    let found = h.proposals();
    assert_eq!((found.len(), found[0].pattern.as_str(), found[0].lines, found[0].different, found[0].has_other_kind), (1, "dom", 4, 3, true));
}

#[test]
fn proposals_are_created_together_or_not_at_all() {
    let mut h = Home::new();
    h.expenses(4, "Corner", MAIN, h.food);
    h.expenses(3, "Store", MAIN, h.home);
    let chosen = inputs(&h.proposals());
    assert_eq!(chosen.len(), 2);
    h.create(&[rule("store", h.food)]).unwrap();
    assert_eq!(h.create(&chosen).unwrap_err(), exists(1, "store", "Jedzenie"));
    delete(&h.conn, 1).unwrap();
    archive_category(&h.conn, h.home, true).unwrap();
    assert_eq!(h.create(&chosen).unwrap_err(), "import_category_unavailable");
    assert!(h.stored().is_empty());
    archive_category(&h.conn, h.home, false).unwrap();
    h.create(&chosen).unwrap();
    assert_eq!(h.stored().len(), 2);
}

#[test]
fn history_uses_the_bank_text_whatever_the_description_says() {
    let mut h = Home::new();
    let titles = ["DOP. MC 111111******2222 PŁATNOŚĆ KARTĄ 20.00 PLN Sklep Żółty 123 MIASTO", "Sklep Żółty ref:1", "SKLEP  ŻÓŁTY Z77"];
    for (index, title) in titles.iter().enumerate() {
        let id = h.line("expense", &format!("Edited {index}"), MAIN, &[(h.food, None)]);
        h.bank_row(id, MAIN, -100, "", title);
    }
    for description in ["Same words", "Same words", "Same words"] {
        let id = h.line("expense", description, MAIN, &[(h.food, None)]);
        h.bank_row(id, MAIN, -100, "", &format!("40 1090 0000 0000 0000 0000 000{id} 12"));
    }
    assert_eq!(h.proposed(), [("sklep zolty".to_string(), None, h.food, 3)]);
    h.create(&inputs(&h.proposals())).unwrap();
    for title in titles {
        assert_eq!(h.applied(title, MAIN, -100), Some(1), "{title}");
    }
}

#[test]
fn history_uses_only_bank_rows_of_the_same_direction_and_account() {
    let h = Home::new();
    for index in 0..3 {
        let id = h.line("expense", "x", MAIN, &[(h.food, None)]);
        h.bank_row(id, CARD, -100, "Other account", "");
        h.bank_row(id, MAIN, 100, "Other direction", "");
        h.bank_row(id, MAIN, -100, "Right one", &format!("title {index}"));
        h.bank_row(id, MAIN, -100, "", &format!("Right one, second file {index}"));
        let unclear = h.line("expense", "Unclear", MAIN, &[(h.food, None)]);
        h.bank_row(unclear, MAIN, -100, "First name", "");
        h.bank_row(unclear, MAIN, -100, "Changed name", "");
        let moved = h.line("expense", "Moved", CARD, &[(h.food, None)]);
        h.bank_row(moved, MAIN, -100, "Moved", "");
    }
    assert_eq!(h.proposed(), [("right one".to_string(), None, h.food, 3)]);
}

#[test]
fn ten_thousand_lines_of_history() {
    let mut h = Home::new();
    h.run(&format!(
        "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 10000)
         INSERT INTO transactions (id, kind, date, description, account_id, amount, rate_to_base)
         SELECT i, 'expense', '2030-02-01', 'Shop number ' || (i % 1000) || ' in town', 1 + i % 2, 100, 1 FROM n;
         INSERT INTO transaction_lines (transaction_id, amount, category_id) SELECT id, 100, CASE WHEN id % 10000 < 9000 THEN {} ELSE {} END FROM transactions;
         INSERT INTO import_batches (id, bank, files) VALUES (1, 'erste', '[]');
         INSERT INTO import_rows (batch_id, bank, account_id, account_number, row_key, booking_date, transaction_date, amount, currency, title, raw, status, transaction_id)
         SELECT 1, 'erste', account_id, '1', 'k', date, date, -100, 'PLN',
                'DOP. MC 111111******2222 PLATNOSC KARTA 20.00 PLN SKLEP ' || char(97 + id % 26) || char(97 + id / 26 % 26) || char(97 + id % 7) || ' ' || id || ' MIASTO PL',
                '[]', 'created', id FROM transactions WHERE id > 5000;",
        h.food, h.home
    ));
    let rules: Vec<RuleInput> = (0..300).map(|i| rule(&format!("no such shop {i}"), h.food)).collect();
    h.create(&rules).unwrap();
    let started = Instant::now();
    let found = suggest(&h.conn).unwrap();
    println!("10,000 lines (half from a bank) with 300 rules: {} proposals in {:?}", found.proposals.len(), started.elapsed());
    assert!(found.proposals.len() > 500);
    let started = Instant::now();
    h.create(&inputs(&found.proposals)).unwrap();
    println!("{} proposals created in {:?}", found.proposals.len(), started.elapsed());
    assert!(h.proposals().is_empty());
}
