use crate::excel_import::names::*;
use crate::excel_import::reader::refusal;
use super::reading::{Book, JANUARY, META, book, d, n, t};
use super::sample::{Home, TODAY, working_days};
use super::*;
use crate::commands::Db;
use crate::excel_import::commands::{ExcelImport, ExcelImported, ProfileChoice, plan_of, stored_report};
use crate::excel_import::report::Language;
use crate::maintenance::DailyBackup;
use crate::nbp::{RateRequest, Unreachable};
use crate::profiles;
use std::cell::RefCell;
use std::path::{Path, PathBuf};

const CHOICE: ProfileChoice = ProfileChoice { name: " Imported ", avatar: "odi-plum", photo: None, language: Language::Polish };

type Fetched = Result<Option<String>, Unreachable>;

fn write(home: &Home, name: &str, file: &Book) -> PathBuf {
    let path = home.root.join(name);
    std::fs::write(&path, file.bytes()).unwrap();
    path
}

fn with_euro_expense() -> Book {
    let mut file = book();
    file.table(JANUARY, EXPENSES).rows.push(vec![t("Abroad"), t("Expense A"), d("2026-01-11"), t("Account E"), n(20.0)]);
    file
}

fn never(_: &RateRequest) -> Fetched {
    panic!("no request is allowed")
}

fn offline(_: &RateRequest) -> Fetched {
    Err(Unreachable)
}

fn import(state: &ExcelImport, db: &Db, home: &Home, token: u64, fetch: impl Fn(&RateRequest) -> Fetched) -> Result<ExcelImported, String> {
    state.import(db, &home.root, token, &CHOICE, TODAY, fetch, |_, _| {})
}

fn registry_ids(base: &Path) -> Vec<String> {
    profiles::load_registry(base).unwrap().profiles.into_iter().map(|profile| profile.id).collect()
}

fn active_id(db: &Db) -> Option<String> {
    db.active.lock().unwrap().as_ref().map(|active| active.id.clone())
}

#[test]
fn the_summary_counts_the_plan_and_names_the_profile_after_the_file() {
    let home = Home::new("command-summary");
    let state = ExcelImport::default();
    let repeated = with_euro_expense().with_month(&format!(" {}", JANUARY.to_lowercase()), "2026-01-20");
    let path = write(&home, "Budget 2026.xlsx", &repeated);
    let summary = state.choose(&path, Language::Polish, TODAY).unwrap();
    let plan = plan_of(&path, TODAY).unwrap();
    assert_eq!(summary.counts, plan.summary());
    assert_eq!((summary.counts.months, summary.counts.expenses), (2, 3));
    assert_eq!(summary.name, "Budget 2026");
    assert!(summary.asks_nbp);
    assert_eq!(summary.warnings, Language::Polish.before_import(&plan));
    assert_eq!(summary.warnings.len(), 2);
    assert!(summary.warnings[0].starts_with("Kilka arkuszy z tego samego miesiąca"));
    assert!(summary.warnings[1].ends_with(": 2026"));
    let english = state.choose(&path, Language::English, TODAY).unwrap();
    assert!(english.warnings[0].starts_with("Several sheets are for the same month"));
    assert!(english.warnings[1].starts_with("The year of the months in the sheet names was taken from the row dates"));
    assert_eq!(english.token, summary.token + 1);

    let long = format!("{}.xlsx", "ż".repeat(45));
    let summary = state.choose(&write(&home, &long, &book()), Language::Polish, TODAY).unwrap();
    assert_eq!(summary.name, "ż".repeat(40));
    assert!(!summary.asks_nbp);
    assert_eq!(summary.warnings.len(), 1);
}

#[test]
fn reading_and_fetching_hold_no_profile_lock_and_the_new_profile_is_opened() {
    let home = Home::new("command-import");
    let db = Db::new(home.base.clone());
    let existing = profiles::create(&home.base, "Existing", "odi-sage", "pl", None).unwrap();
    profiles::open_active(&db, &home.root, &existing.id).unwrap();
    let state = ExcelImport::default();
    let path = write(&home, "budget.xlsx", &with_euro_expense());
    let summary = {
        let _held = db.active.lock().unwrap();
        state.choose(&path, Language::Polish, TODAY).unwrap()
    };
    let before = home.files();
    let calls = RefCell::new(0);
    let fetch = |request: &RateRequest| {
        *calls.borrow_mut() += 1;
        assert!(db.active.try_lock().is_ok() && db.undo.try_lock().is_ok() && db.import.try_lock().is_ok());
        assert_eq!(home.files(), before);
        Ok(working_days(request))
    };
    let progress = RefCell::new(Vec::new());
    let imported =
        state.import(&db, &home.root, summary.token, &CHOICE, TODAY, fetch, |done, all| progress.borrow_mut().push((done, all))).unwrap();
    assert_eq!(calls.take(), 1);
    assert_eq!(progress.take(), [(1, 1)]);
    assert_eq!(imported.profile.name, "Imported");
    assert_eq!(registry_ids(&home.base), [existing.id.clone(), imported.profile.id.clone()]);
    assert_eq!(active_id(&db), Some(imported.profile.id.clone()));
    assert_eq!((imported.backup, imported.open_error), (Some(DailyBackup::Ok), None));
    let stored = stored_report(&db.active.lock().unwrap().as_ref().unwrap().conn).unwrap();
    assert!(imported.report.as_deref().is_some_and(|report| report.starts_with("Raport importu starego pliku Excel")));
    assert_eq!(imported.report, stored);
    assert!(imported.report.unwrap().contains("- Plik: budget.xlsx\n"));
    assert!(!state.has_plan());
    assert_eq!(import(&state, &db, &home, summary.token, never).unwrap_err(), "excel_import_expired");

    let conn = profiles::read_only(&profiles::profile_db_path(&home.base, &existing.id)).unwrap();
    assert_eq!(stored_report(&conn).unwrap(), None);
}

#[test]
fn cancelling_at_the_summary_drops_the_plan() {
    let home = Home::new("command-cancel");
    let db = Db::new(home.base.clone());
    let state = ExcelImport::default();
    let path = write(&home, "budget.xlsx", &book());
    let summary = state.choose(&path, Language::Polish, TODAY).unwrap();
    state.cancel(summary.token + 1).unwrap();
    assert!(state.has_plan());
    state.cancel(summary.token).unwrap();
    assert!(!state.has_plan());
    assert_eq!(import(&state, &db, &home, summary.token, never).unwrap_err(), "excel_import_expired");
    assert!(registry_ids(&home.base).is_empty());
    assert!(home.files().is_empty());

    let first = state.choose(&path, Language::Polish, TODAY).unwrap();
    let second = state.choose(&path, Language::Polish, TODAY).unwrap();
    assert_eq!(import(&state, &db, &home, first.token, never).unwrap_err(), "excel_import_expired");
    assert!(state.has_plan());
    assert!(import(&state, &db, &home, second.token, never).is_ok());
}

#[test]
fn a_second_import_or_file_is_refused_while_an_import_runs() {
    let home = Home::new("command-guard");
    let db = Db::new(home.base.clone());
    let state = ExcelImport::default();
    let path = write(&home, "budget.xlsx", &with_euro_expense());
    let summary = state.choose(&path, Language::Polish, TODAY).unwrap();
    let fetch = |_: &RateRequest| {
        assert_eq!(state.choose(&path, Language::Polish, TODAY).unwrap_err(), "excel_import_running");
        assert_eq!(import(&state, &db, &home, summary.token, never).unwrap_err(), "excel_import_running");
        Ok(None)
    };
    import(&state, &db, &home, summary.token, fetch).unwrap();
    assert_eq!(registry_ids(&home.base).len(), 1);
    let next = state.choose(&path, Language::Polish, TODAY).unwrap();
    assert!(import(&state, &db, &home, next.token, offline).is_ok());
}

#[test]
fn a_refused_profile_keeps_the_plan_and_creates_nothing() {
    let home = Home::new("command-refused");
    let db = Db::new(home.base.clone());
    let state = ExcelImport::default();
    let summary = state.choose(&write(&home, "budget.xlsx", &book()), Language::Polish, TODAY).unwrap();
    for (name, avatar, error) in [("  ", "odi-plum", "name_required"), ("Name", "unknown", "invalid_avatar")] {
        let choice = ProfileChoice { name, avatar, ..CHOICE };
        assert_eq!(state.import(&db, &home.root, summary.token, &choice, TODAY, never, |_, _| {}).unwrap_err(), error);
        assert!(state.has_plan());
    }
    assert!(home.files().is_empty());
    assert_eq!(active_id(&db), None);
    let imported = import(&state, &db, &home, summary.token, never).unwrap();
    assert_eq!(active_id(&db), Some(imported.profile.id));
}

#[test]
fn a_profile_that_cannot_be_opened_stays_imported_with_its_report() {
    let home = Home::new("command-not-opened");
    let db = Db::new(home.base.clone());
    let state = ExcelImport::default();
    let summary = state.choose(&write(&home, "budget.xlsx", &book()), Language::Polish, TODAY).unwrap();
    let _ = std::thread::scope(|scope| {
        scope
            .spawn(|| {
                let _held = db.active.lock().unwrap();
                panic!("poison the open profile");
            })
            .join()
    });
    let imported = import(&state, &db, &home, summary.token, never).unwrap();
    assert!(imported.open_error.is_some());
    assert_eq!(imported.backup, None);
    assert!(imported.report.is_some());
    assert_eq!(registry_ids(&home.base), [imported.profile.id]);
}

#[test]
fn errors_keep_their_place_and_drop_the_previous_plan() {
    let home = Home::new("command-errors");
    let state = ExcelImport::default();
    let good = write(&home, "budget.xlsx", &book());
    let choose = |path: &Path| {
        state.choose(&good, Language::Polish, TODAY).unwrap();
        let error = state.choose(path, Language::Polish, TODAY).unwrap_err();
        assert!(!state.has_plan(), "{error}");
        error
    };
    assert_eq!(choose(&home.root.join("missing.xlsx")), UNREADABLE);
    std::fs::write(home.root.join("text.xlsx"), "not a workbook").unwrap();
    assert!(CODES.contains(&choose(&home.root.join("text.xlsx")).as_str()));

    let mut no_accounts = book();
    no_accounts.sheet(META).retain(|table| table.name != ACCOUNTS);
    assert_eq!(choose(&write(&home, "no-accounts.xlsx", &no_accounts)), refusal(ACCOUNTS, ""));

    let mut bad_currency = book();
    bad_currency.table(META, ACCOUNTS).rows[1][2] = t("EURO");
    assert_eq!(choose(&write(&home, "currency.xlsx", &bad_currency)), format!("{INVALID_CURRENCY}|7|{META}"));
}
