use super::household::*;
use super::ubs::{OWN, account_line, card_file, card_line, decide_all, payment, review};
use super::*;
use crate::bank_import::batches;
use crate::bank_import::opening::{BankBalanceCheck, FileCheck, OpeningView, UndoneImport};
use crate::bank_import::session::ImportView;
use crate::bank_import::{choose_opening, save::RowDecision, save::save_import};
use serde_json::Value;

const NAMES: &str = "Trade date;Trade time;Booking date;Value date;Currency;Debit;Credit;Individual amount;Balance;Transaction no.;Description1;Description2;Description3;Footnotes;";

fn file(from: &str, opening: &str, closing: &str, rows: &[String]) -> String {
    format!(
        "Account number:;0999 00000001.01M;\nIBAN:;{OWN};\nFrom:;{from};\nUntil:;2030-02-28;\nOpening balance:;{opening};\nClosing balance:;{closing};\nValued in:;CHF;\nNumbers of transactions in this period:;3;\n\n{NAMES}\n{}",
        rows.concat()
    )
}

fn row(trade: &str, booked: &str, amount: &str, number: &str) -> String {
    let (debit, credit) = if amount.starts_with('-') { (amount, "") } else { ("", amount) };
    account_line(trade, booked, debit, credit, number, "Test Shop", "Payment", "")
}

fn three_rows() -> Vec<String> {
    vec![
        row("2030-01-30", "2030-02-02", "-10.00", "0000001TO0000001"),
        row("2030-02-10", "2030-02-10", "50.00", "0000001TO0000002"),
        row("2030-02-20", "", "-5.00", "0000001TO0000003"),
    ]
}

fn first_file() -> String {
    file("2030-02-01", "1000.00", "1035.00", &three_rows())
}

struct Empty {
    home: Household,
    account: i64,
}

impl Empty {
    fn new(name: &str) -> Empty {
        let home = Household::new(name);
        home.run("INSERT INTO exchange_rates (currency, date, rate) VALUES ('CHF', '2030-01-01', 4.5)");
        let account = home.account("UBS", "CHF", TODAY, OWN);
        home.run(&format!("UPDATE accounts SET opening_balance = 0 WHERE id = {account}"));
        Empty { home, account }
    }

    fn view(&self, files: &[String]) -> ImportView {
        self.home.start(Bank::Ubs, files)
    }

    fn choose(&self, view: &ImportView, chosen: bool) -> Result<ImportView, String> {
        choose_opening(&self.home.db, view.token, self.account, chosen, TODAY)
    }

    fn opening(&self) -> String {
        self.home.texts(&format!("SELECT opening_balance || ' ' || opening_date FROM accounts WHERE id = {}", self.account)).remove(0)
    }

    fn balance(&self) -> String {
        self.home.balances().into_iter().find(|line| line.starts_with("UBS ")).unwrap()
    }

    fn proposed(&self, balance: Option<i64>, date: Option<&str>, chosen: bool, problem: Option<&'static str>) -> OpeningView {
        OpeningView {
            account_id: self.account,
            account_name: "UBS".into(),
            currency: "CHF".into(),
            balance,
            date: date.map(String::from),
            current_balance: 0,
            current_date: TODAY.into(),
            chosen,
            problem,
            conflict_balances: Vec::new(),
        }
    }

    fn check(&self, name: &str, difference: i64) -> FileCheck {
        FileCheck { file: name.into(), number_id: 0, account_id: Some(self.account), difference }
    }
}

fn amounts(view: &ImportView) -> Vec<i64> {
    review(view).rows.iter().map(|row| row.amount).collect()
}

fn too_old(view: &ImportView) -> Vec<usize> {
    review(view).summary.before_opening.iter().map(|entry| entry.rows).collect()
}

fn decisions(home: &Household, view: &ImportView) -> Vec<RowDecision> {
    let decisions: Vec<Value> = review(view).rows.iter().map(|row| category(row.id, if row.amount < 0 { home.food } else { home.salary })).collect();
    decisions.into_iter().map(|decision| serde_json::from_value(decision).unwrap()).collect()
}

#[test]
fn the_first_import_to_an_empty_account_takes_the_opening_balance_and_date_from_the_file() {
    let empty = Empty::new("opening-first");
    let view = empty.view(&[first_file()]);
    assert_eq!(review(&view).openings, [empty.proposed(Some(100000), Some("2030-01-30"), true, None)]);
    assert_eq!(review(&view).file_checks, [empty.check("file0.csv", 0)]);
    assert_eq!((amounts(&view), too_old(&view), review(&view).summary.not_completed), (vec![-1000, 5000], vec![], 1));
    let saved = save_import(&empty.home.db, view.token, &decisions(&empty.home, &view), TODAY, no_fetch).unwrap();
    assert_eq!(saved.balance_checks, [BankBalanceCheck {
        account_id: empty.account,
        account_name: "UBS".into(),
        currency: "CHF".into(),
        date: "2030-02-28".into(),
        bank_balance: 103500,
        app_balance: 103500,
        difference: 0
    }]);
    assert_eq!(empty.opening(), "100000 2030-01-30");
    assert_eq!(empty.balance(), "UBS 104000");
    let changes = empty.home.texts("SELECT opening_changes FROM import_batches");
    let expected = format!(
        "[{{\"account_id\":{},\"balance_before\":0,\"date_before\":\"{TODAY}\",\"balance_after\":100000,\"date_after\":\"2030-01-30\"}}]",
        empty.account
    );
    assert_eq!(changes, [expected]);
}

#[test]
fn turning_the_opening_off_gives_the_normal_opening_date_rule() {
    let empty = Empty::new("opening-off");
    let view = empty.view(&[first_file()]);
    let off = empty.choose(&view, false).unwrap();
    assert_eq!(review(&off).openings, [empty.proposed(Some(100000), Some("2030-01-30"), false, None)]);
    assert_eq!((amounts(&off), too_old(&off)), (vec![], vec![2]));
    let on = empty.choose(&view, true).unwrap();
    assert_eq!(amounts(&on), [-1000, 5000]);
    let off = empty.choose(&view, false).unwrap();
    save_import(&empty.home.db, off.token, &[], TODAY, no_fetch).unwrap();
    assert_eq!(empty.opening(), format!("0 {TODAY}"));
    assert_eq!(empty.home.number("SELECT COUNT(*) FROM import_rows"), 0);
}

#[test]
fn an_account_with_a_transaction_keeps_its_opening_balance() {
    let empty = Empty::new("opening-used");
    empty.home.purchase(empty.account, TODAY, &[100]);
    let view = empty.view(&[first_file()]);
    assert_eq!((review(&view).openings.clone(), too_old(&view)), (vec![], vec![2]));
    assert_eq!(empty.choose(&view, true).unwrap_err(), "import_choice_invalid");
    let valued = Empty::new("opening-valued");
    valued.home.run(&format!("INSERT INTO account_valuations (account_id, date, value) VALUES ({}, '{TODAY}', 5)", valued.account));
    assert_eq!(review(&valued.view(&[first_file()])).openings, []);
}

#[test]
fn a_second_import_never_changes_the_opening_balance() {
    let empty = Empty::new("opening-second");
    decide_all(&empty.home, &empty.view(&[first_file()]));
    let later = file("2030-03-01", "2000.00", "1999.00", &[row("2030-03-02", "2030-03-02", "-1.00", "0000001TO0000009")]);
    let view = empty.view(&[later]);
    assert_eq!((review(&view).openings.clone(), amounts(&view)), (vec![], vec![-100]));
    decide_all(&empty.home, &view);
    assert_eq!(empty.opening(), "100000 2030-01-30");
}

#[test]
fn undo_of_the_first_import_restores_the_old_opening_balance_and_date() {
    let empty = Empty::new("opening-undo");
    let batch = decide_all(&empty.home, &empty.view(&[first_file()])).unwrap();
    assert_eq!(batches::undo_import(&empty.home.db, batch).unwrap(), UndoneImport { opening_kept: vec![] });
    assert_eq!((empty.opening(), empty.balance()), (format!("0 {TODAY}"), "UBS 0".to_string()));
}

#[test]
fn undo_after_the_user_changed_the_opening_balance_keeps_it_and_says_so() {
    let empty = Empty::new("opening-undo-changed");
    let batch = decide_all(&empty.home, &empty.view(&[first_file()])).unwrap();
    empty.home.run(&format!("UPDATE accounts SET opening_balance = 777 WHERE id = {}", empty.account));
    assert_eq!(batches::undo_import(&empty.home.db, batch).unwrap(), UndoneImport { opening_kept: vec![empty.account] });
    assert_eq!(empty.opening(), "777 2030-01-30");
}

#[test]
fn an_account_that_stops_being_empty_before_saving_saves_nothing() {
    let empty = Empty::new("opening-not-empty");
    let view = empty.view(&[first_file()]);
    empty.home.purchase(empty.account, TODAY, &[100]);
    let saved = save_import(&empty.home.db, view.token, &decisions(&empty.home, &view), TODAY, no_fetch);
    assert_eq!(saved.unwrap_err(), "import_opening_not_empty|UBS");
    assert_eq!(empty.opening(), format!("0 {TODAY}"));
    assert_eq!(empty.home.number("SELECT COUNT(*) FROM import_rows") + empty.home.number("SELECT COUNT(*) FROM import_batches"), 0);
    assert_eq!(empty.home.number("SELECT COUNT(*) FROM transactions"), 1);
}

#[test]
fn the_earliest_from_wins_and_the_same_from_with_other_balances_gives_no_opening() {
    let empty = Empty::new("opening-files");
    let early = file("2030-01-15", "900.00", "900.00", &[]);
    let view = empty.view(&[first_file(), early.clone()]);
    assert_eq!(review(&view).openings, [empty.proposed(Some(90000), Some("2030-01-15"), true, None)]);

    let other = file("2030-02-01", "999.00", "999.00", &[]);
    let view = empty.view(&[first_file(), other]);
    let conflict = OpeningView { conflict_balances: vec![99900, 100000], ..empty.proposed(None, Some("2030-02-01"), false, Some("import_opening_conflict")) };
    assert_eq!(review(&view).openings, [conflict]);
    assert_eq!((amounts(&view), too_old(&view)), (vec![], vec![2]));
    assert_eq!(empty.choose(&view, true).unwrap_err(), "import_choice_invalid");
    let same = empty.view(&[first_file(), first_file()]);
    assert_eq!(review(&same).openings, [empty.proposed(Some(100000), Some("2030-01-30"), true, None)]);
}

#[test]
fn a_file_with_a_removed_row_gives_the_difference_and_the_opening_off() {
    let empty = Empty::new("opening-removed-row");
    let mut rows = three_rows();
    rows.remove(1);
    let view = empty.view(&[file("2030-02-01", "1000.00", "1035.00", &rows)]);
    assert_eq!(review(&view).file_checks, [empty.check("file0.csv", -5000)]);
    assert_eq!(review(&view).openings, [empty.proposed(Some(100000), Some("2030-01-30"), false, None)]);
    let on = empty.choose(&view, true).unwrap();
    assert!(review(&on).openings[0].chosen);
    assert_eq!(amounts(&on), [-1000]);
}

#[test]
fn a_file_without_balances_and_a_card_file_give_no_checks() {
    let empty = Empty::new("opening-no-balances");
    let text = file("2030-02-01", "1000.00", "1035.00", &three_rows()).replace("Opening balance:;1000.00;", "Opening balance:;;").replace("Closing balance:;1035.00;", "Closing balance:;;");
    let view = empty.view(&[text]);
    assert_eq!((review(&view).file_checks.clone(), review(&view).openings.clone()), (vec![], vec![]));
    let card = card_file(&[card_line("4.2.2030", "TEST", "", "1.00", "", "5.2.2030")]);
    let view = empty.view(&[card]);
    assert_eq!((review(&view).file_checks.clone(), review(&view).openings.clone()), (vec![], vec![]));
}

#[test]
fn a_collective_order_counts_once_in_the_file_check() {
    let mut rows = vec![row("2030-02-05", "2030-02-05", "-100.00", "0000001SO0000001")];
    rows.extend(["60.00", "40.00"].map(|amount| payment(amount, "0000001SO0000001", "Receiver")));
    rows.push(row("2030-02-06", "2030-02-06", "-100.00", "0000001SO0000002"));
    rows.extend(["60.00", "30.00"].map(|amount| payment(amount, "0000001SO0000002", "Receiver")));
    let read = parsed(Bank::Ubs, &file("2030-02-01", "1000.00", "800.00", &rows));
    let balances = read.balances.unwrap();
    assert_eq!((balances.movements, balances.not_booked), (-20000, 0));
    let empty = Empty::new("opening-order");
    let view = empty.view(&[file("2030-02-01", "1000.00", "800.00", &rows)]);
    assert_eq!(review(&view).file_checks, [empty.check("file0.csv", 0)]);
}

#[test]
fn rows_not_booked_yet_count_in_the_file_check() {
    let read = parsed(Bank::Ubs, &first_file());
    let balances = read.balances.unwrap();
    assert_eq!((balances.movements, balances.not_booked, read.rows.len()), (3500, -500, 2));
    let empty = Empty::new("opening-not-booked");
    let without = file("2030-02-01", "1000.00", "1040.00", &three_rows());
    assert_eq!(review(&empty.view(&[without])).file_checks, [empty.check("file0.csv", -500)]);
}

#[test]
fn a_chosen_opening_is_saved_and_undone_when_no_row_is_booked() {
    let empty = Empty::new("opening-no-steps");
    let view = empty.view(&[file("2030-02-01", "1000.00", "995.00", &[row("2030-02-20", "", "-5.00", "0000001TO0000003")])]);
    assert_eq!(review(&view).openings, [empty.proposed(Some(100000), Some("2030-02-01"), true, None)]);
    assert!(review(&view).rows.is_empty());
    let saved = save_import(&empty.home.db, view.token, &[], TODAY, no_fetch).unwrap();
    assert_eq!(empty.opening(), "100000 2030-02-01");
    batches::undo_import(&empty.home.db, saved.batch_id.unwrap()).unwrap();
    assert_eq!(empty.opening(), format!("0 {TODAY}"));
}
