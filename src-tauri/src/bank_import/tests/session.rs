use super::household::{TODAY, no_fetch};
use super::*;
use crate::bank_import::save::{RowDecision, SavedImport, save_import};
use crate::bank_import::session::{AccountChoices, ImportSessions, ImportView, NumberStatus, NumberView, Review, RowProblem, RowView, Summary};
use crate::bank_import::{begin, change_row_account, load, save_accounts, with_import};
use crate::commands::{AccountInput, Db, Res, save_account};
use crate::{maintenance, profiles};
use rusqlite::{Connection, params};
use serde_json::{Value, json};
use std::time::Instant;

const EXPIRED: &str = "import_expired";
const INVALID_CHOICE: &str = "import_choice_invalid";
const MISSING_CHOICE: &str = "import_choice_missing";

pub struct World {
    pub(crate) db: Db,
    pub(crate) root: PathBuf,
}

impl World {
    pub(super) fn new(name: &str) -> World {
        let root = temp_dir(name);
        let db = Db::new(root.join("data"));
        let profile = profiles::create(&db.base, "Anna", "odi-sage", "pl", None).unwrap();
        profiles::open_active(&db, &root, &profile.id).unwrap();
        World { db, root }
    }

    pub(crate) fn profile(&self) -> String {
        self.db.active.lock().unwrap().as_ref().unwrap().id.clone()
    }

    pub(crate) fn with<T>(&self, run: impl FnOnce(&mut Connection) -> T) -> T {
        run(&mut self.db.active.lock().unwrap().as_mut().unwrap().conn)
    }

    pub(super) fn account(&self, name: &str, currency: &str, opening_date: &str, number: &str) -> i64 {
        let input: AccountInput = serde_json::from_value(
            json!({ "name": name, "type": "current", "currency": currency, "opening_balance": 100, "opening_date": opening_date, "notes": "", "number": number }),
        )
        .unwrap();
        self.with(|conn| save_account(conn, None, &input)).unwrap()
    }

    pub(crate) fn run(&self, sql: &str) {
        self.with(|conn| conn.execute_batch(sql)).unwrap();
    }

    pub(super) fn skip_number(&self, number: &str) {
        self.with(|conn| conn.execute("INSERT INTO bank_accounts VALUES (?1, NULL)", params![number])).unwrap();
    }

    pub(super) fn texts(&self, sql: &str) -> Vec<String> {
        self.with(|conn| conn.prepare(sql).unwrap().query_map([], |r| r.get(0)).unwrap().collect::<rusqlite::Result<_>>().unwrap())
    }

    fn saved(&self) -> Vec<String> {
        self.texts("SELECT number || '=' || COALESCE(account_id, 'skip') FROM bank_accounts ORDER BY number")
    }

    pub(super) fn remembered(&self) -> Vec<String> {
        self.texts("SELECT value FROM settings WHERE key = 'alior_row_accounts'")
    }

    fn files(&self, contents: &[String]) -> Vec<PathBuf> {
        let write = |(index, content): (usize, &String)| {
            let path = self.root.join(format!("file{index}.csv"));
            std::fs::write(&path, content).unwrap();
            path
        };
        contents.iter().enumerate().map(write).collect()
    }

    pub(super) fn start(&self, bank: Bank, contents: &[String]) -> ImportView {
        let (profile, token) = begin(&self.db).unwrap();
        load(&self.db, &profile, token, bank, &self.files(contents), TODAY).unwrap()
    }

    pub(crate) fn view(&self, token: u64) -> Res<ImportView> {
        with_import(&self.db, token, |conn, import| import.view(conn, token, TODAY))
    }

    pub(super) fn save(&self, token: u64, choices: Value) -> Res<ImportView> {
        save_accounts(&self.db, token, &serde_json::from_value::<AccountChoices>(choices).unwrap(), TODAY)
    }

    fn finish(&self, token: u64, decisions: &[Value]) -> Res<SavedImport> {
        let decisions: Vec<RowDecision> = decisions.iter().map(|decision| serde_json::from_value(decision.clone()).unwrap()).collect();
        save_import(&self.db, token, &decisions, TODAY, no_fetch)
    }
}

impl Drop for World {
    fn drop(&mut self) {
        *self.db.active.lock().unwrap_or_else(|error| error.into_inner()) = None;
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn numbers(choices: &[(usize, Option<i64>)]) -> Value {
    let choices: Vec<Value> = choices.iter().map(|(number, account)| json!({ "number_id": number, "account_id": account })).collect();
    json!({ "numbers": choices, "groups": [] })
}

fn group(account_id: i64) -> Value {
    json!({ "numbers": [], "groups": [{ "group_id": 0, "account_id": account_id }] })
}

fn review(view: &ImportView) -> &Review {
    view.review.as_ref().unwrap()
}

fn statuses(view: &ImportView) -> Vec<NumberStatus> {
    view.numbers.iter().map(|number| number.status).collect()
}

fn accounts(rows: &[RowView]) -> Vec<(Option<i64>, i64)> {
    rows.iter().map(|row| (row.account_id, row.amount)).collect()
}

fn skipped(summary: &Summary) -> Vec<(Vec<usize>, usize)> {
    summary.not_imported.iter().map(|entry| (entry.number_ids.clone(), entry.rows)).collect()
}

fn too_old(summary: &Summary) -> Vec<(&str, usize)> {
    summary.before_opening.iter().map(|entry| (entry.account_name.as_str(), entry.rows)).collect()
}

fn pekao_expense(date: &str, number: &str, currency: &str) -> String {
    pekao_row(date, "-10,00", currency, number, PEKAO_OTHER)
}

fn card(date: &str, amount: &str) -> String {
    alior_row(date, amount, "", "")
}

fn two_products() -> String {
    format!("{ALIOR_SECOND}, {ALIOR_FIRST}, 111111******3333")
}

#[test]
fn unknown_numbers_are_asked_once_and_remembered() {
    let world = World::new("remember");
    let main = world.account("Main", "PLN", "2030-01-01", "");
    let euro = world.account("Euro", "EUR", "2030-01-01", "");
    let second = "19124000000000000000000002";
    let rows = pekao_expense("11.02.2030", PEKAO_FIRST, "PLN") + &pekao_expense("12.02.2030", second, "EUR") + &pekao_expense("13.02.2030", second, "EUR");
    let files = [pekao(&rows), pekao(&pekao_expense("11.02.2030", PEKAO_FIRST, "PLN"))];
    let first = world.start(Bank::Pekao, &files);
    assert_eq!(first.files, ["file0.csv", "file1.csv"]);
    let waiting: Vec<_> = review(&first).rows.iter().map(|row| (row.number_id, row.account_id, row.problem.as_ref(), row.allowed.len())).collect();
    assert_eq!(waiting, [(Some(0), None, Some(&RowProblem::NumberRequired), 0), (Some(1), None, Some(&RowProblem::NumberRequired), 0), (Some(1), None, Some(&RowProblem::NumberRequired), 0), (Some(0), None, Some(&RowProblem::NumberRequired), 0)]);
    assert_eq!(first.accounts.iter().map(|a| (a.id, a.last_four.is_some())).collect::<Vec<_>>(), [(main, false), (euro, false)]);
    let number = |id: usize, last_four: &str, files: &[&str], currency: &str, first_date: &str| NumberView {
        id,
        last_four: last_four.into(),
        files: files.iter().map(|file| file.to_string()).collect(),
        currencies: vec![currency.into()],
        rows: 2,
        status: NumberStatus::New,
        account_id: None,
        account_name: None,
        saved: false,
        locked: false,
        pending: false,
        lost: false,
        first_date: Some(first_date.into()),
        before_opening: 0,
    };
    assert_eq!(first.numbers, [
        number(0, "0001", &["file0.csv", "file1.csv"], "PLN", "2030-02-11"),
        number(1, "0002", &["file0.csv"], "EUR", "2030-02-12")
    ]);

    let saved = world.save(first.token, numbers(&[(0, None), (1, Some(euro))])).unwrap();
    assert_eq!(statuses(&saved), [NumberStatus::Skipped, NumberStatus::Linked]);
    assert_eq!((saved.numbers[1].account_id, saved.numbers[1].account_name.as_deref()), (Some(euro), Some("Euro")));
    assert_eq!(accounts(&review(&saved).rows), [(Some(euro), -1000), (Some(euro), -1000)]);
    assert_eq!(skipped(&review(&saved).summary), [(vec![0], 2)]);
    assert!(world.saved().is_empty());
    let skips: Vec<Value> = review(&saved).rows.iter().map(|row| json!({ "row_id": row.id, "decision": "skip" })).collect();
    world.finish(saved.token, &skips).unwrap();
    assert_eq!(world.saved(), [format!("{second}={euro}"), format!("{PEKAO_FIRST}=skip")]);

    let again = world.start(Bank::Pekao, &files);
    assert_eq!((statuses(&again), review(&again).summary.not_imported.len()), (statuses(&saved), 1));
    assert!(again.numbers.iter().all(|number| number.saved && !number.lost));
    assert_eq!(world.texts("SELECT opening_balance || ' ' || opening_date FROM accounts"), ["100 2030-01-01", "100 2030-01-01"]);
}

#[test]
fn a_chosen_number_is_linked_only_when_the_import_is_saved() {
    let world = World::new("links-on-save");
    let main = world.account("Main", "PLN", "2030-01-01", "");
    let files = [pekao(&pekao_expense("11.02.2030", PEKAO_FIRST, "PLN"))];
    let choose = || {
        let view = world.start(Bank::Pekao, &files);
        assert_eq!(statuses(&view), [NumberStatus::New]);
        let chosen = world.save(view.token, numbers(&[(0, Some(main))])).unwrap();
        assert_eq!((statuses(&chosen), chosen.accounts[0].last_four.as_deref()), (vec![NumberStatus::Linked], Some("0001")));
        assert!(world.saved().is_empty());
        (view.token, review(&chosen).rows[0].id)
    };

    let (cancelled, _) = choose();
    world.db.import.lock().unwrap().cancel(cancelled);
    assert!(world.saved().is_empty());

    let (failed, row) = choose();
    world.run("CREATE TRIGGER broken BEFORE INSERT ON import_batches BEGIN SELECT RAISE(ABORT, 'broken'); END;");
    assert!(world.finish(failed, &[json!({ "row_id": row, "decision": "skip" })]).is_err());
    assert!(world.saved().is_empty());

    world.run("DROP TRIGGER broken");
    assert!(world.finish(failed, &[json!({ "row_id": row, "decision": "skip" })]).unwrap().batch_id.is_some());
    assert_eq!(world.saved(), [format!("{PEKAO_FIRST}={main}")]);
    assert_eq!(statuses(&world.start(Bank::Pekao, &files)), [NumberStatus::Linked]);
}

#[test]
fn every_choice_is_checked_again_and_saved_together() {
    let world = World::new("checks");
    let main = world.account("Main", "PLN", "2030-01-01", "");
    let euro = world.account("Euro", "EUR", "2030-01-01", "");
    let taken = world.account("Taken", "PLN", "2030-01-01", ERSTE_OWN);
    let archived = world.account("Archived", "PLN", "2030-01-01", "");
    world.run(&format!("UPDATE accounts SET archived_at = '2030-01-05' WHERE id = {archived}"));
    let before = world.saved();
    let second = "19124000000000000000000002";
    let rows = pekao_expense("11.02.2030", PEKAO_FIRST, "PLN") + &pekao_expense("12.02.2030", second, "PLN");
    let view = world.start(Bank::Pekao, &[pekao(&rows)]);
    assert!(!view.accounts.iter().any(|account| account.id == archived));
    let taken_option = view.accounts.iter().find(|account| account.id == taken).unwrap();
    assert_eq!(taken_option.last_four.as_deref(), Some("0001"));

    for (choices, error) in [
        (numbers(&[(0, Some(main)), (1, Some(main))]), "import_account_repeated"),
        (numbers(&[(0, Some(main)), (0, None)]), INVALID_CHOICE),
        (numbers(&[(0, Some(main)), (2, None)]), INVALID_CHOICE),
        (numbers(&[(0, Some(main)), (1, Some(taken))]), "account_has_number|Taken"),
        (numbers(&[(0, Some(main)), (1, Some(euro))]), "import_account_currency|Euro"),
        (numbers(&[(0, Some(main)), (1, Some(archived))]), "import_account_unavailable"),
        (numbers(&[(0, Some(main)), (1, Some(999))]), "import_account_unavailable"),
        (json!({ "numbers": [{ "number_id": 0, "account_id": main }, { "number_id": 1, "account_id": null }], "groups": [{ "group_id": 0, "account_id": main }] }), INVALID_CHOICE),
    ] {
        assert_eq!(world.save(view.token, choices.clone()).unwrap_err(), error, "{choices}");
        assert_eq!(world.saved(), before);
    }
    assert_eq!(statuses(&world.view(view.token).unwrap()), [NumberStatus::New, NumberStatus::New]);

    world.skip_number(PEKAO_FIRST);
    let before = world.saved();
    let one = world.save(view.token, numbers(&[(1, Some(main))])).unwrap();
    assert_eq!((statuses(&one), one.numbers[1].saved), (vec![NumberStatus::Skipped, NumberStatus::Linked], false));
    assert_eq!(statuses(&world.save(view.token, numbers(&[(1, None)])).unwrap()), [NumberStatus::Skipped, NumberStatus::Skipped]);
    let again = world.save(view.token, numbers(&[(1, Some(main))])).unwrap();
    assert_eq!((statuses(&again), again.numbers[0].saved), (vec![NumberStatus::Skipped, NumberStatus::Linked], true));
    assert_eq!(world.saved(), before);
}

#[test]
fn a_number_saved_as_not_imported_can_be_linked_in_a_later_import() {
    let world = World::new("skipped-later");
    let main = world.account("Main", "PLN", "2030-01-01", "");
    let other = world.account("Other", "PLN", "2030-01-01", "");
    let second = "19124000000000000000000002";
    let files = [pekao(&(pekao_expense("11.02.2030", PEKAO_FIRST, "PLN") + &pekao_expense("12.02.2030", second, "PLN")))];
    let first = world.start(Bank::Pekao, &files);
    let chosen = world.save(first.token, numbers(&[(0, Some(main)), (1, None)])).unwrap();
    let row = review(&chosen).rows[0].id;
    world.finish(first.token, &[json!({ "row_id": row, "decision": "skip" })]).unwrap();
    assert_eq!(world.saved(), [format!("{second}=skip"), format!("{PEKAO_FIRST}={main}")]);

    let again = world.start(Bank::Pekao, &files);
    let flags = |view: &ImportView| view.numbers.iter().map(|number| (number.status, number.saved, number.locked, number.pending)).collect::<Vec<_>>();
    assert_eq!(flags(&again), [(NumberStatus::Linked, true, true, false), (NumberStatus::Skipped, true, false, false)]);
    assert!(review(&again).rows.is_empty());
    assert_eq!(world.save(again.token, numbers(&[(0, None)])).unwrap_err(), INVALID_CHOICE);
    assert_eq!(flags(&world.save(again.token, numbers(&[(1, None)])).unwrap())[1], (NumberStatus::Skipped, true, false, false));

    let switched = world.save(again.token, numbers(&[(1, Some(other))])).unwrap();
    assert_eq!(flags(&switched)[1], (NumberStatus::Linked, true, false, true));
    assert_eq!(world.saved(), [format!("{second}=skip"), format!("{PEKAO_FIRST}={main}")]);
    let rows: Vec<_> = review(&switched).rows.iter().map(|row| (row.number_id, row.account_id, row.problem.is_none(), row.allowed.is_empty())).collect();
    assert_eq!(rows, [(Some(1), Some(other), true, false)]);
    assert_eq!(review(&switched).summary.repeated, 1);

    let row = review(&switched).rows[0].id;
    let saved = world.finish(again.token, &[json!({ "row_id": row, "decision": "skip" })]).unwrap();
    assert_eq!((saved.batch_id.is_some(), saved.numbers_linked), (true, 1));
    assert_eq!(world.saved(), [format!("{second}={other}"), format!("{PEKAO_FIRST}={main}")]);
    let third = world.start(Bank::Pekao, &files);
    assert_eq!(flags(&third)[1], (NumberStatus::Linked, true, true, false));
    assert_eq!(review(&third).summary.repeated, 2);
}

#[test]
fn numbers_can_be_chosen_one_by_one_and_a_lost_choice_is_asked_again() {
    let world = World::new("one-by-one");
    let main = world.account("Main", "PLN", "2030-01-01", "");
    let other = world.account("Other", "PLN", "2030-01-01", "");
    let second = "19124000000000000000000002";
    let rows = pekao_expense("11.02.2030", PEKAO_FIRST, "PLN") + &pekao_expense("12.02.2030", second, "PLN");
    let view = world.start(Bank::Pekao, &[pekao(&rows)]);
    let first = world.save(view.token, numbers(&[(0, Some(main))])).unwrap();
    assert_eq!(statuses(&first), [NumberStatus::Linked, NumberStatus::New]);
    let problems: Vec<_> = review(&first).rows.iter().map(|row| (row.number_id, row.account_id, row.problem.as_ref())).collect();
    assert_eq!(problems, [(Some(0), Some(main), None), (Some(1), None, Some(&RowProblem::NumberRequired))]);
    let row = review(&first).rows[0].id;
    let skip = [json!({ "row_id": row, "decision": "skip" })];
    assert_eq!(world.finish(view.token, &skip).unwrap_err(), MISSING_CHOICE);
    assert_eq!(world.save(view.token, numbers(&[(1, Some(main))])).unwrap_err(), "account_has_number|Main");

    world.run(&format!("UPDATE accounts SET archived_at = '2030-02-20' WHERE id = {main}"));
    let lost = world.view(view.token).unwrap();
    assert_eq!((statuses(&lost), lost.numbers[0].lost, lost.numbers[1].lost), (vec![NumberStatus::New, NumberStatus::New], true, false));
    assert_eq!(world.finish(view.token, &[]).unwrap_err(), "import_number|0|import_account_unavailable");
    assert!(world.saved().is_empty());

    world.save(view.token, numbers(&[(0, Some(other)), (1, None)])).unwrap();
    let chosen = world.view(view.token).unwrap();
    assert_eq!((statuses(&chosen), chosen.numbers[0].lost), (vec![NumberStatus::Linked, NumberStatus::Skipped], false));
    let saved = world.finish(view.token, &skip).unwrap();
    assert_eq!((saved.batch_id.is_some(), saved.numbers_linked), (true, 1));
    assert_eq!(world.saved(), [format!("{second}=skip"), format!("{PEKAO_FIRST}={other}")]);
}

#[test]
fn rows_before_the_opening_date_and_zero_amounts_are_only_counted() {
    let world = World::new("dates");
    let main = world.account("Main", "PLN", "2030-02-10", PEKAO_FIRST);
    let rows: String = ["09.02.2030", "10.02.2030", "11.02.2030"].map(|date| pekao_expense(date, PEKAO_FIRST, "PLN")).concat();
    let zero = pekao_row("11.02.2030", "0,00", "PLN", PEKAO_FIRST, "");
    let view = world.start(Bank::Pekao, &[pekao(&format!("{rows}{zero}{zero}"))]);
    let Review { rows, summary, .. } = review(&view);
    assert_eq!(rows.iter().map(|row| (row.id, row.line, row.transaction_date.as_str(), row.account_id)).collect::<Vec<_>>(), [
        (1, 3, "2030-02-10", Some(main)),
        (2, 4, "2030-02-11", Some(main)),
    ]);
    assert!(rows.iter().all(|row| row.problem.is_none() && row.account_choices.is_empty()));
    assert_eq!((summary.zero_amount, too_old(summary), skipped(summary)), (2, vec![("Main", 1)], vec![]));
    assert_eq!(view.numbers[0].rows, 3);
    assert_eq!((view.numbers[0].before_opening, view.numbers[0].first_date.as_deref()), (1, Some("2030-02-09")));
}

#[test]
fn a_row_in_another_currency_has_a_reason() {
    let world = World::new("currency");
    let main = world.account("Main", "PLN", "2030-01-01", "");
    let rows = pekao_expense("11.02.2030", PEKAO_FIRST, "EUR") + &pekao_expense("12.02.2030", PEKAO_FIRST, "PLN");
    let view = world.start(Bank::Pekao, &[pekao(&rows)]);
    assert_eq!(view.numbers[0].currencies, ["EUR", "PLN"]);
    let saved = world.save(view.token, numbers(&[(0, Some(main))])).unwrap();
    let problems: Vec<_> = review(&saved).rows.iter().map(|row| (row.currency.as_str(), row.problem.as_ref())).collect();
    assert_eq!(problems, [("EUR", Some(&RowProblem::OtherCurrency)), ("PLN", None)]);
}

#[test]
fn an_erste_file_gives_its_currency_without_transactions_too() {
    for (name, rows, zero_amounts) in [("erste-empty", String::new(), 0), ("erste-zero", erste_row("Prowizja", "0,00"), 1)] {
        let world = World::new(name);
        let main = world.account("Main", "PLN", "2030-01-01", "");
        let euro = world.account("Euro", "EUR", "2030-01-01", "");
        let view = world.start(Bank::Erste, &[erste(&rows)]);
        assert_eq!((view.numbers[0].currencies.clone(), view.numbers[0].rows), (vec!["PLN".to_string()], 0));
        assert_eq!(world.save(view.token, numbers(&[(0, Some(euro))])).unwrap_err(), "import_account_currency|Euro");
        assert!(world.saved().is_empty());
        assert_eq!(statuses(&world.view(view.token).unwrap()), [NumberStatus::New]);
        let saved = world.save(view.token, numbers(&[(0, Some(main))])).unwrap();
        assert_eq!((review(&saved).rows.len(), review(&saved).summary.zero_amount), (0, zero_amounts));
        assert!(world.saved().is_empty());
        assert_eq!(world.finish(saved.token, &[]).unwrap().batch_id, None);
        assert_eq!(world.saved(), [format!("{ERSTE_OWN}={main}")]);
    }
}

#[test]
fn erste_files_of_one_number_keep_all_their_currencies() {
    let world = World::new("erste-currencies");
    let euro = world.account("Euro", "EUR", "2030-01-01", "");
    let dollar = world.account("Dollar", "USD", "2030-01-01", "");
    let files = [erste(""), erste(&erste_row("Zakup", "-1,00")).replace(",PLN,", ",EUR,"), erste(&erste_row("Zakup", "-2,00"))];
    let view = world.start(Bank::Erste, &files);
    assert_eq!((view.numbers.len(), view.numbers[0].currencies.clone(), view.numbers[0].rows), (1, vec!["PLN".to_string(), "EUR".to_string()], 2));
    assert_eq!(world.save(view.token, numbers(&[(0, Some(dollar))])).unwrap_err(), "import_account_currency|Dollar");
    assert!(world.saved().is_empty());
    let saved = world.save(view.token, numbers(&[(0, Some(euro))])).unwrap();
    let problems: Vec<_> = review(&saved).rows.iter().map(|row| (row.currency.as_str(), row.problem.as_ref())).collect();
    assert_eq!(problems, [("EUR", None), ("PLN", Some(&RowProblem::OtherCurrency))]);
}

#[test]
fn an_alior_product_without_rows_has_no_currency_and_accepts_any_active_account() {
    for currency in ["PLN", "EUR"] {
        let world = World::new("alior-no-rows");
        let account = world.account("Account", currency, "2030-01-01", "");
        let view = world.start(Bank::Alior, &[alior(ALIOR_FIRST, "")]);
        assert_eq!((view.numbers[0].currencies.len(), view.numbers[0].rows), (0, 0));
        let saved = world.save(view.token, numbers(&[(0, Some(account))])).unwrap();
        assert!(review(&saved).rows.is_empty());
        world.finish(saved.token, &[]).unwrap();
        assert_eq!(world.saved(), [format!("{ALIOR_FIRST}={account}")]);
    }
}

#[test]
fn an_archived_account_gets_no_rows_and_its_number_is_not_new() {
    let world = World::new("archived");
    let main = world.account("Main", "PLN", "2030-01-01", PEKAO_FIRST);
    let files = [pekao(&pekao_expense("11.02.2030", PEKAO_FIRST, "PLN"))];
    let open = world.start(Bank::Pekao, &files);
    assert_eq!(review(&open).rows.len(), 1);

    world.run("UPDATE accounts SET archived_at = '2030-02-20'");
    for view in [world.view(open.token).unwrap(), world.start(Bank::Pekao, &files)] {
        assert_eq!(statuses(&view), [NumberStatus::Archived]);
        assert_eq!((view.numbers[0].account_id, view.numbers[0].account_name.as_deref(), view.accounts.len()), (Some(main), Some("Main"), 0));
        assert_eq!((review(&view).rows.len(), skipped(&review(&view).summary)), (0, vec![(vec![0], 1)]));
    }
    assert_eq!(world.saved(), [format!("{PEKAO_FIRST}={main}")]);

    world.run("UPDATE accounts SET archived_at = NULL");
    let restored = world.start(Bank::Pekao, &files);
    assert_eq!((statuses(&restored), review(&restored).rows.len()), (vec![NumberStatus::Linked], 1));
}

#[test]
fn one_alior_account_takes_its_card_rows_without_a_question() {
    let world = World::new("alior-one");
    let main = world.account("Main", "PLN", "2030-01-01", "");
    let files = [alior(&format!("111111******3333, {ALIOR_FIRST}"), &(card("10-02-2030", "-15,00") + &card("11-02-2030", "15,00")))];
    let view = world.start(Bank::Alior, &files);
    assert_eq!((view.groups.len(), view.numbers[0].rows, view.numbers[0].currencies.clone()), (0, 2, vec!["PLN".to_string()]));
    let saved = world.save(view.token, numbers(&[(0, Some(main))])).unwrap();
    assert_eq!(accounts(&review(&saved).rows), [(Some(main), -1500), (Some(main), 1500)]);
    assert_eq!(change_row_account(&world.db, view.token, 0, main, TODAY).unwrap_err(), INVALID_CHOICE);

    world.skip_number(ALIOR_FIRST);
    let not_imported = world.start(Bank::Alior, &files);
    assert_eq!((review(&not_imported).rows.len(), skipped(&review(&not_imported).summary)), (0, vec![(vec![0], 2)]));
}

#[test]
fn several_alior_accounts_need_one_choice_per_group_of_files() {
    let world = World::new("alior-several");
    let first = world.account("First", "PLN", "2030-01-01", ALIOR_FIRST);
    let second = world.account("Second", "PLN", "2030-01-01", ALIOR_SECOND);
    let outside = world.account("Outside", "PLN", "2030-01-01", ERSTE_OWN);
    let with_number = alior_row("12-02-2030", "-9,00", ALIOR_FIRST, "");
    let files = [
        alior(&two_products(), &(card("10-02-2030", "-1,00") + &with_number)),
        alior(&format!("{ALIOR_FIRST}, {ALIOR_SECOND}"), &card("11-02-2030", "2,00")),
        alior(ALIOR_SECOND, &card("11-02-2030", "-3,00")),
    ];
    let view = world.start(Bank::Alior, &files);
    let card_rows: Vec<_> = review(&view).rows.iter().filter(|row| row.number_id.is_none()).map(|row| (row.account_id, row.problem.as_ref())).collect();
    assert_eq!(card_rows, [(None, Some(&RowProblem::AccountRequired)), (None, Some(&RowProblem::AccountRequired))]);
    assert_eq!(view.groups.len(), 1);
    let asked = &view.groups[0];
    let last_fours: Vec<&str> = asked.number_ids.iter().map(|id| view.numbers[*id].last_four.as_str()).collect();
    assert_eq!((last_fours, asked.rows, asked.account_id), (vec!["0002", "0001"], 2, None));

    for (choices, error) in [
        (group(outside), INVALID_CHOICE),
        (json!({ "numbers": [], "groups": [{ "group_id": 0, "account_id": first }, { "group_id": 0, "account_id": second }] }), INVALID_CHOICE),
        (json!({ "numbers": [], "groups": [{ "group_id": 1, "account_id": first }] }), INVALID_CHOICE),
    ] {
        assert_eq!(world.save(view.token, choices).unwrap_err(), error);
        assert!(world.remembered().is_empty());
    }
    let saved = world.save(view.token, group(first)).unwrap();
    let rows = &review(&saved).rows;
    assert_eq!(accounts(rows), [(Some(first), -100), (Some(first), -900), (Some(first), 200), (Some(second), -300)]);
    let choices: Vec<_> = rows.iter().map(|row| row.account_choices.clone()).collect();
    assert_eq!(choices, [vec![second, first], vec![], vec![second, first], vec![]]);
    assert_eq!(world.remembered(), [format!("{{\"{ALIOR_SECOND},{ALIOR_FIRST}\":{first}}}")]);

    let again = world.start(Bank::Alior, &files[1..2]);
    assert_eq!((again.groups[0].account_id, review(&again).rows[0].account_id), (Some(first), Some(first)));
    world.run(&format!("UPDATE accounts SET archived_at = '2030-02-20' WHERE id = {first}"));
    let without_first = world.view(again.token).unwrap();
    assert_eq!((without_first.groups[0].account_id, review(&without_first).rows[0].account_id), (None, None));
    assert_eq!(world.save(again.token, group(first)).unwrap_err(), INVALID_CHOICE);
    assert_eq!(world.finish(again.token, &[]).unwrap_err(), "import_row|0|import_row_account_required");
    world.run("INSERT OR REPLACE INTO settings (key, value) VALUES ('alior_row_accounts', 'broken')");
    assert_eq!(world.view(again.token).unwrap().groups[0].account_id, None);
    let chosen = world.save(again.token, group(second)).unwrap();
    assert_eq!(accounts(&review(&chosen).rows), [(Some(second), 200)]);
    assert_eq!(world.remembered(), [format!("{{\"{ALIOR_SECOND},{ALIOR_FIRST}\":{second}}}")]);
}

#[test]
fn numbers_and_the_group_are_saved_in_one_step_or_not_at_all() {
    let world = World::new("alior-together");
    let first = world.account("First", "PLN", "2030-01-01", "");
    let euro = world.account("Euro", "EUR", "2030-01-01", "");
    let view = world.start(Bank::Alior, &[alior(&two_products(), &card("10-02-2030", "-1,00"))]);
    assert_eq!(view.numbers.iter().map(|number| (number.currencies.len(), number.rows)).collect::<Vec<_>>(), [(0, 0), (0, 0)]);
    let choices = |account_id: Option<i64>| {
        let groups: Vec<Value> = account_id.iter().map(|id| json!({ "group_id": 0, "account_id": id })).collect();
        json!({ "numbers": [{ "number_id": 0, "account_id": first }, { "number_id": 1, "account_id": euro }], "groups": groups })
    };
    assert_eq!(world.save(view.token, choices(Some(999))).unwrap_err(), INVALID_CHOICE);
    assert!(world.saved().is_empty() && world.remembered().is_empty());
    assert_eq!(statuses(&world.view(view.token).unwrap()), [NumberStatus::New, NumberStatus::New]);
    let saved = world.save(view.token, choices(Some(first))).unwrap();
    assert_eq!(accounts(&review(&saved).rows), [(Some(first), -100)]);
    let changed = change_row_account(&world.db, view.token, 0, euro, TODAY).unwrap();
    let row = &review(&changed).rows[0];
    assert_eq!((row.account_id, row.problem.as_ref()), (Some(euro), Some(&RowProblem::OtherCurrency)));
}

#[test]
fn a_skipped_alior_account_never_decides_and_never_loses_rows() {
    let world = World::new("alior-skipped");
    let first = world.account("First", "PLN", "2030-01-01", ALIOR_FIRST);
    world.skip_number(ALIOR_SECOND);
    let files = [alior(&two_products(), &(card("10-02-2030", "-1,00") + &alior_row("11-02-2030", "-2,00", ALIOR_SECOND, "")))];
    let some = world.start(Bank::Alior, &files);
    assert_eq!((some.groups[0].account_id, review(&some).rows[0].account_id), (None, None));
    let saved = world.save(some.token, group(first)).unwrap();
    assert_eq!(accounts(&review(&saved).rows), [(Some(first), -100)]);
    assert_eq!(review(&saved).rows[0].account_choices, [first]);
    assert_eq!(skipped(&review(&saved).summary), [(vec![0], 1)]);

    for sql in ["UPDATE accounts SET archived_at = '2030-02-20'", "UPDATE bank_accounts SET account_id = NULL"] {
        world.run(sql);
        let none = world.start(Bank::Alior, &files);
        assert_eq!(review(&none).rows.len(), 0);
        assert_eq!(skipped(&review(&none).summary), [(vec![0], 1), (vec![0, 1], 1)]);
        assert_eq!(world.save(none.token, group(first)).unwrap_err(), INVALID_CHOICE);
    }
}

#[test]
fn changing_the_account_of_a_row_recalculates_it() {
    let world = World::new("row-account");
    let early = world.account("Early", "PLN", "2030-01-01", ALIOR_FIRST);
    let late = world.account("Late", "PLN", "2030-02-11", ALIOR_SECOND);
    let rows = ["10-02-2030", "11-02-2030"].map(|date| card(date, "-1,00")).concat() + &card("11-02-2030", "0,00");
    let view = world.start(Bank::Alior, &[alior(&two_products(), &rows)]);
    let saved = world.save(view.token, group(late)).unwrap();
    let Review { rows, summary, .. } = review(&saved);
    let problems: Vec<_> = rows.iter().map(|row| (row.id, row.account_id, row.problem.as_ref())).collect();
    assert_eq!(problems, [(0, Some(late), Some(&RowProblem::BeforeOpening)), (1, Some(late), None)]);
    assert_eq!((too_old(summary), summary.zero_amount), (vec![("Late", 1)], 1));

    let moved = change_row_account(&world.db, view.token, 0, early, TODAY).unwrap();
    let moved = review(&moved);
    assert_eq!((moved.rows[0].account_id, moved.rows[0].problem.as_ref(), too_old(&moved.summary)), (Some(early), None, vec![]));
    let back = change_row_account(&world.db, view.token, 0, late, TODAY).unwrap();
    let back = review(&back);
    assert_eq!((back.rows[0].problem.as_ref(), too_old(&back.summary)), (Some(&RowProblem::BeforeOpening), vec![("Late", 1)]));
    change_row_account(&world.db, view.token, 1, early, TODAY).unwrap();
    assert_eq!(review(&world.view(view.token).unwrap()).rows[1].account_id, Some(early));

    for (row, account) in [(0, 999), (2, early), (99, early)] {
        assert_eq!(change_row_account(&world.db, view.token, row, account, TODAY).unwrap_err(), INVALID_CHOICE);
    }
    world.run(&format!("UPDATE accounts SET archived_at = '2030-02-20' WHERE id = {early}"));
    let archived = world.view(view.token).unwrap();
    let row = review(&archived).rows.iter().find(|row| row.id == 1).unwrap();
    assert_eq!((row.account_id, row.problem.as_ref(), row.account_choices.clone()), (None, Some(&RowProblem::AccountRequired), vec![late]));
}

#[test]
fn groups_of_different_accounts_are_asked_separately() {
    let world = World::new("alior-groups");
    let first = world.account("First", "PLN", "2030-01-01", ALIOR_FIRST);
    let third = world.account("Third", "PLN", "2030-01-01", ALIOR_THIRD);
    world.skip_number(ALIOR_SECOND);
    let files = [
        alior(&two_products(), &card("10-02-2030", "-1,00")),
        alior(&format!("{ALIOR_THIRD}, {ALIOR_SECOND}"), &card("10-02-2030", "-2,00")),
    ];
    let view = world.start(Bank::Alior, &files);
    assert_eq!(view.groups.len(), 2);
    let choose = |one: i64, two: i64| json!({ "numbers": [], "groups": [{ "group_id": 0, "account_id": one }, { "group_id": 1, "account_id": two }] });
    assert_eq!(accounts(&review(&world.save(view.token, group(first)).unwrap()).rows), [(Some(first), -100), (None, -200)]);
    assert_eq!(world.save(view.token, choose(third, first)).unwrap_err(), INVALID_CHOICE);
    let saved = world.save(view.token, choose(first, third)).unwrap();
    assert_eq!(accounts(&review(&saved).rows), [(Some(first), -100), (Some(third), -200)]);
}

#[test]
fn the_view_never_contains_a_full_number_and_the_import_keeps_it() {
    let world = World::new("masked");
    for (index, (bank, number)) in [(Bank::Erste, ERSTE_OWN), (Bank::Alior, ALIOR_FIRST), (Bank::Pekao, PEKAO_FIRST)].into_iter().enumerate() {
        world.account(&format!("Account {index}"), "PLN", "2030-01-01", number);
        let text = match bank {
            Bank::Erste => erste(&erste_row("Na 42 1140 0000 0000 0000 0000 0001 albo PL42114000000000000000000001", "-1,00"))
                .replace("sklep.example", "Anna DE09 0000 0000 0000 0000 01"),
            Bank::Alior => alior(ALIOR_FIRST, &alior_row("10-02-2030", "-1,00", ALIOR_FIRST, DUTCH)).replace("Zakup", "Na 42\u{a0}1140\u{a0}0000 0000 0000 0000 0001"),
            Bank::Pekao => pekao(&pekao_row("10.02.2030", "-1,00", "PLN", PEKAO_FIRST, "12345678")).replace("Przelew testowy", GERMAN).replace("TEST0000000001", PEKAO_OTHER),
            Bank::Revolut | Bank::Ubs => unreachable!(),
        };
        let loaded = parsed(bank, &text).rows;
        let view = world.start(bank, std::slice::from_ref(&text));
        let row = &review(&view).rows[0];
        assert_eq!((row.amount, row.fields.len()), (-100, loaded[0].fields.len()));
        assert!(row.counterparty_number.starts_with("****"));
        let shown = serde_json::to_string(&view).unwrap();
        let compact: String = shown.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
        for secret in [ERSTE_OWN, ERSTE_OTHER, ALIOR_FIRST, PEKAO_FIRST, PEKAO_OTHER, GERMAN, DUTCH, "12345678"] {
            assert!(!compact.contains(secret), "{bank:?} {secret}");
        }
        with_import(&world.db, view.token, |_, import| {
            assert_eq!(import.bank_rows().cloned().collect::<Vec<_>>(), loaded);
            Ok(())
        })
        .unwrap();
    }
}

#[test]
fn only_the_current_token_of_the_open_profile_works() {
    let world = World::new("tokens");
    let files = [pekao("")];
    let first = world.start(Bank::Pekao, &files).token;
    assert!(world.view(first).is_ok());
    let second = world.start(Bank::Pekao, &files).token;
    assert_eq!(world.view(first).unwrap_err(), EXPIRED);
    assert_eq!(world.save(first, numbers(&[])).unwrap_err(), EXPIRED);
    assert_eq!(change_row_account(&world.db, first, 0, 1, TODAY).unwrap_err(), EXPIRED);
    world.db.import.lock().unwrap().cancel(first);
    assert!(world.view(second).is_ok());
    world.db.import.lock().unwrap().cancel(second);
    assert_eq!(world.view(second).unwrap_err(), EXPIRED);
    assert_eq!(world.view(0).unwrap_err(), EXPIRED);

    let mut sessions = ImportSessions::default();
    let token = sessions.begin();
    sessions.store("anna", token, crate::bank_import::session::Import::new(Bank::Pekao, Vec::new())).unwrap();
    assert!(sessions.get("anna", token).is_ok());
    assert_eq!(sessions.get("jan", token).err().as_deref(), Some(EXPIRED));
}

#[test]
fn a_failed_or_interrupted_start_leaves_no_session() {
    let world = World::new("interrupted");
    let good = [pekao("")];
    let token = world.start(Bank::Pekao, &good).token;
    let (profile, failed) = begin(&world.db).unwrap();
    assert_eq!(world.view(token).unwrap_err(), EXPIRED);
    assert_eq!(load(&world.db, &profile, failed, Bank::Pekao, &world.files(&["x".to_string()]), TODAY).unwrap_err(), "bank_file_mismatch|file0.csv");
    assert_eq!(world.view(failed).unwrap_err(), EXPIRED);

    let paths = world.files(&good);
    let (_, slow) = begin(&world.db).unwrap();
    let (_, newer) = begin(&world.db).unwrap();
    assert_eq!(load(&world.db, &profile, slow, Bank::Pekao, &paths, TODAY).unwrap_err(), EXPIRED);
    assert!(load(&world.db, &profile, newer, Bank::Pekao, &paths, TODAY).is_ok());
    assert!(world.view(newer).is_ok());

    let (_, reopened) = begin(&world.db).unwrap();
    profiles::open_active(&world.db, &world.root, &profile).unwrap();
    assert_eq!(load(&world.db, &profile, reopened, Bank::Pekao, &paths, TODAY).unwrap_err(), EXPIRED);
    let (_, closed) = begin(&world.db).unwrap();
    profiles::close_active(&world.db).unwrap();
    assert_eq!(load(&world.db, &profile, closed, Bank::Pekao, &paths, TODAY).unwrap_err(), EXPIRED);
    assert_eq!(begin(&world.db).unwrap_err(), "no_profile");
}

#[test]
fn every_profile_change_clears_the_session() {
    let world = World::new("profile-change");
    let anna = world.profile();
    let jan = profiles::create(&world.db.base, "Jan", "odi-blue", "pl", None).unwrap().id;
    let has_session = |token: u64| world.db.import.lock().unwrap().get(&anna, token).is_ok();
    let start = || {
        profiles::open_active(&world.db, &world.root, &anna).unwrap();
        let token = world.start(Bank::Pekao, &[pekao("")]).token;
        assert!(has_session(token));
        token
    };

    let token = start();
    profiles::open_active(&world.db, &world.root, &anna).unwrap();
    assert!(!has_session(token));
    let token = start();
    profiles::open_active(&world.db, &world.root, &jan).unwrap();
    assert!(!has_session(token));
    assert_eq!(world.view(token).unwrap_err(), EXPIRED);
    let token = start();
    assert!(profiles::open_active(&world.db, &world.root, "nobody").is_err());
    assert!(!has_session(token));
    let token = start();
    profiles::close_active(&world.db).unwrap();
    assert!(!has_session(token));
    assert_eq!(world.view(token).unwrap_err(), "no_profile");

    let token = start();
    let backups = maintenance::backup_folder_in(&world.root, &anna).unwrap();
    let backup = world.with(|conn| maintenance::write_backup(conn, &backups, "")).unwrap();
    maintenance::restore_active(&world.db, &world.root, &backup.file_name().unwrap().to_string_lossy()).unwrap();
    assert!(!has_session(token));
    let token = start();
    profiles::delete_active(&world.db, &world.root, &jan).unwrap();
    assert!(!has_session(token));
    let token = start();
    profiles::delete_active(&world.db, &world.root, &anna).unwrap();
    assert!(!has_session(token));
}

const BANK_DATA: &str = "SELECT json_array(number, account_id) FROM bank_accounts UNION ALL SELECT json_array(id, bank, files, created_at) FROM import_batches
     UNION ALL SELECT json_array(id, batch_id, bank, account_id, account_number, row_key, booking_date, transaction_date, amount, currency, counterparty, counterparty_number, title, raw, status, counted, transaction_id, refund_id) FROM import_rows
     UNION ALL SELECT json_array(id, pattern, account_id, category_id) FROM import_rules
     UNION ALL SELECT value FROM settings WHERE key = 'alior_row_accounts'";

#[test]
fn backups_exports_and_deleted_profiles_carry_the_bank_tables() {
    let world = World::new("bank-data");
    let anna = world.profile();
    let main = world.account("Main", "PLN", "2030-01-01", ERSTE_OWN);
    world.skip_number(ALIOR_FIRST);
    world.run(&format!(
        "INSERT INTO settings (key, value) VALUES ('alior_row_accounts', '{{}}');
         INSERT INTO import_batches (id, bank, files) VALUES (3, 'erste', '[\"a.csv\"]');
         INSERT INTO import_rows (id, batch_id, bank, account_id, account_number, row_key, booking_date, transaction_date, amount, currency, counterparty, title, raw, status)
         VALUES (5, 3, 'erste', {main}, '{ERSTE_OWN}', 'key', '2030-02-02', '2030-02-01', -100, 'PLN', 'Anna Testowa', 'Zakup', '[\"raw\"]', 'skipped');
         INSERT INTO import_rules (pattern, account_id, category_id) SELECT 'sklep', {main}, MIN(id) FROM categories;"
    ));
    let before = world.texts(BANK_DATA);
    assert_eq!(before.len(), 6);

    let backups = maintenance::backup_folder_in(&world.root, &anna).unwrap();
    let backup = world.with(|conn| maintenance::write_backup(conn, &backups, "-bank")).unwrap();
    world.run("DELETE FROM import_rules; DELETE FROM import_rows; DELETE FROM import_batches; DELETE FROM bank_accounts; DELETE FROM settings WHERE key = 'alior_row_accounts';");
    assert!(world.texts(BANK_DATA).is_empty());
    maintenance::restore_active(&world.db, &world.root, &backup.file_name().unwrap().to_string_lossy()).unwrap();
    assert_eq!(world.texts(BANK_DATA), before);

    let file = world.root.join("anna.bbb");
    profiles::export(&world.db.base, &anna, world.db.active.lock().unwrap().as_ref(), &file).unwrap();
    let copy = profiles::import(&world.db.base, &file, "Copy", "odi-sage", None).unwrap();
    profiles::open_active(&world.db, &world.root, &copy.id).unwrap();
    assert_eq!(world.texts(BANK_DATA), before);

    let last = profiles::delete_active(&world.db, &world.root, &copy.id).unwrap().unwrap();
    assert!(!world.db.base.join("profiles").join(&copy.id).exists());
    let saved = Connection::open(last).unwrap();
    let rows: i64 = saved.query_row("SELECT (SELECT COUNT(*) FROM import_rows) + (SELECT COUNT(*) FROM bank_accounts)", [], |r| r.get(0)).unwrap();
    assert_eq!(rows, 3);
}

#[test]
fn two_thousand_rows_reach_the_review() {
    let world = World::new("timing");
    world.account("Main", "PLN", "2030-01-01", PEKAO_FIRST);
    let text = pekao(&pekao_expense("11.02.2030", PEKAO_FIRST, "PLN").repeat(2000));
    let started = Instant::now();
    let view = world.start(Bank::Pekao, &[text]);
    let sent = serde_json::to_string(&view).unwrap().len();
    println!("2000 rows read, parsed, masked and serialised ({sent} bytes) in {:?}", started.elapsed());
    assert_eq!(review(&view).rows.len(), 2000);
}
