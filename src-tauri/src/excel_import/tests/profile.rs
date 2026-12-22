use super::sample::*;
use super::*;
use crate::commands::{Db, account_balance, needs_onboarding};
use crate::db::upgrade_tests::{foreign_keys_on, snapshot};
use crate::excel_import::plan::Plan;
use crate::excel_import::rates::{self, Rates};
use crate::excel_import::report::Language;
use crate::excel_import::save::{self, NewProfile};
use crate::profiles;
use rusqlite::Connection;
use std::cell::RefCell;
use std::fs;
use std::path::PathBuf;

const PHOTO: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 1];
const GENERAL_CATEGORIES: &str = "SELECT concat_ws('/', kind, expense_class, name) FROM categories WHERE scope = 'general' ORDER BY id";

struct ExistingProfiles {
    home: Home,
    db: Db,
    other: PathBuf,
}

impl ExistingProfiles {
    fn new(name: &str) -> ExistingProfiles {
        let home = Home::new(name);
        let db = Db::new(home.base.clone());
        let open = profiles::create(&db.base, "Anna", "odi-sage", "pl", None).unwrap();
        let other = profiles::create(&db.base, "Jan", "odi-blue", "en", None).unwrap();
        profiles::open_active(&db, &home.root, &open.id).unwrap();
        let existing = ExistingProfiles { other: profiles::profile_db_path(&db.base, &other.id), home, db };
        existing.run("INSERT INTO accounts (name, type, currency, opening_date) VALUES ('Mine', 'cash', 'PLN', '2030-01-01')");
        existing
    }

    fn run(&self, sql: &str) {
        self.db.active.lock().unwrap().as_ref().unwrap().conn.execute_batch(sql).unwrap();
    }

    fn open_id(&self) -> String {
        self.db.active.lock().unwrap().as_ref().unwrap().id.clone()
    }

    fn state(&self) -> impl PartialEq + use<> {
        let open = snapshot(&self.db.active.lock().unwrap().as_ref().unwrap().conn);
        let other = snapshot(&Connection::open(&self.other).unwrap());
        (open, other, fs::read(profiles::registry_path(&self.db.base)).unwrap(), self.home.files(), self.open_id())
    }
}

impl Drop for ExistingProfiles {
    fn drop(&mut self) {
        *self.db.active.lock().unwrap_or_else(|error| error.into_inner()) = None;
    }
}

fn planned() -> (Plan, Rates) {
    let plan = made(&example());
    let rates = rates::fetch(&plan, TODAY, reached(example_rates), no_progress).unwrap();
    (plan, rates)
}

#[test]
fn the_new_profile_has_exactly_the_data_of_the_file() {
    let home = Home::new("data");
    let plan = made(&example());
    let conn = home.imported(&example(), example_rates);
    assert_eq!(
        texts(&conn, "SELECT concat_ws('|', name, type, currency, opening_balance, opening_date, notes, archived_at) FROM accounts ORDER BY id"),
        [
            "Account A|cash|PLN|100000|2029-01-01|A note",
            "Account B|current|PLN|0|2029-01-01|",
            "Account E|savings|EUR|20000|2029-01-01|",
        ]
    );
    assert_eq!(texts(&conn, GENERAL_CATEGORIES), ["income/Income A", "expense/operating/Expense A", "expense/operating/New category"]);
    assert_eq!(
        texts(
            &conn,
            "SELECT concat_ws('|', t.kind, t.date, t.description, a.name, b.name, t.amount, t.amount_to, t.rate_to_base, l.amount, c.name)
             FROM transactions t JOIN accounts a ON a.id = t.account_id LEFT JOIN accounts b ON b.id = t.to_account_id
             LEFT JOIN transaction_lines l ON l.transaction_id = t.id LEFT JOIN categories c ON c.id = l.category_id ORDER BY t.id"
        ),
        [
            "expense|2030-07-01|Row 5|Account B|500|1.0|500|Expense A",
            "expense|2030-02-15|Row 6|Account E|2000|4.5|2000|Expense A",
            "income|2030-01-10|Row 5|Account A|50000|1.0|50000|Income A",
            "expense|2030-01-12|Row 5|Account A|10026|1.0|10026|Expense A",
            "expense|2030-02-02|Row 6|Account E|1000|4.2|1000|Expense A",
            "expense|2030-01-13|Line
break|Account A|-250|1.0|-250|Expense A",
            "expense|2029-01-15|Row 8|Account A|100|1.0|100|New category",
            "transfer|2030-01-20|Row 5|Account A|Account B|20000|20000|1.0",
            "transfer|2030-01-21|Row 6|Account A|Account E|4500|1000|1.0",
        ]
    );
    assert_eq!(
        texts(&conn, "SELECT concat_ws('|', b.month, c.name, b.planned) FROM budgets b JOIN categories c ON c.id = b.category_id ORDER BY b.id"),
        ["2030-01|Income A|1234550", "2030-01|Expense A|30000"]
    );
    let balances_on = |date| [1, 2, 3].map(|id| account_balance(&conn, id, date).unwrap());
    assert_eq!(balances_on("2028-12-31"), [100_000, 0, 20_000]);
    assert_eq!(balances_on("2030-02-28"), [115_624, 20_000, 18_000]);
    assert_eq!(balances_on("9999-12-31"), [115_624, 19_500, 18_000]);
    let spent = "SELECT CAST(SUM(base_amount) AS TEXT) FROM line_values WHERE kind = 'expense'";
    assert_eq!(texts(&conn, spent), ["23576"]);
    let summary = plan.summary();
    assert_eq!((summary.accounts, summary.categories, summary.currencies, summary.months), (3, 3, 2, 2));
    assert_eq!((summary.income, summary.expenses, summary.transfers, summary.plans), (1, 6, 2, 2));
    assert!(foreign_keys_on(&conn));
    assert!(texts(&conn, "SELECT \"table\" FROM pragma_foreign_key_check").is_empty());
    let settings = "SELECT key || '=' || value FROM settings WHERE key <> 'excel_import_report' ORDER BY key";
    assert_eq!(
        texts(&conn, settings),
        [
            "locale=pl",
            "module_budget=1",
            "module_goals=0",
            "module_investments=0",
            "module_properties=0",
            "module_trips=0",
            "module_vehicles=0",
            "nbp_enabled=0",
            "onboarding_done=1",
            "theme=system",
        ]
    );
    assert!(!needs_onboarding(&conn).unwrap());
}

#[test]
fn the_profile_gets_its_name_avatar_photo_language_and_property_lists_but_no_default_categories() {
    let home = Home::new("settings");
    let new = NewProfile { avatar: "photo", photo: Some(PHOTO), language: Language::English, ..NEW };
    let profile = home.import_as(&new, &example(), example_rates).unwrap();
    assert_eq!((profile.name.as_str(), profile.avatar.as_str()), ("Imported", "photo"));
    let conn = home.open(&profile);
    assert!(profiles::read_photo(&conn).is_some());
    assert_eq!(texts(&conn, "SELECT value FROM settings WHERE key = 'locale'"), ["en"]);
    let lists = "SELECT scope || ' ' || COUNT(*) FROM categories GROUP BY scope ORDER BY scope";
    assert_eq!(texts(&conn, lists), ["general 3", "property 10", "property_group 1"]);
    assert_eq!(texts(&conn, "SELECT name FROM categories WHERE scope = 'property_group'"), ["Properties"]);
    assert_eq!(texts(&conn, "SELECT name FROM property_types WHERE id = 1"), ["Apartment"]);
    assert_eq!(texts(&conn, "SELECT name FROM investment_types ORDER BY sort_order"), ["Bonds", "Shares", "ETF", "Funds", "Other"]);
    assert!(report_of(&conn).starts_with("Old Excel file import report\n"));
    drop(conn);

    let second = home.import_as(&NewProfile { photo: Some(PHOTO), ..NEW }, &example(), example_rates).unwrap();
    assert_eq!(second.name, profile.name);
    assert_ne!(second.id, profile.id);
    assert!(profiles::read_photo(&home.open(&second)).is_none());
    let registry = profiles::load_registry(&home.base).unwrap();
    assert_eq!(registry.profiles, [profile, second]);
}

#[test]
fn accounts_alone_make_a_profile_that_starts_this_month_without_onboarding() {
    let home = Home::new("accounts");
    let mut file = example();
    file.sheets.clear();
    file.income_categories.rows.clear();
    file.expense_categories.rows.clear();
    let conn = home.imported(&file, no_fetch);
    assert_eq!(texts(&conn, "SELECT DISTINCT opening_date FROM accounts"), ["2030-06-01"]);
    assert!(texts(&conn, GENERAL_CATEGORIES).is_empty());
    assert!(!needs_onboarding(&conn).unwrap());
    assert_eq!(texts(&conn, "SELECT value FROM settings WHERE key = 'module_budget'"), ["0"]);
}

#[test]
fn a_file_whose_plans_are_all_zero_leaves_the_budget_module_off() {
    let home = Home::new("zero-plans");
    let (mut plan, rates) = planned();
    plan.budgets.iter_mut().for_each(|budget| budget.planned = 0);
    let profile = save::create_profile(&home.base, &NEW, |conn| save::write(conn, &plan, &rates, &NEW, TODAY)).unwrap();
    let conn = home.open(&profile);
    assert_eq!(texts(&conn, "SELECT CAST(COUNT(*) AS TEXT) FROM budgets WHERE planned = 0"), ["2"]);
    assert_eq!(texts(&conn, "SELECT value FROM settings WHERE key = 'module_budget'"), ["0"]);
}

#[test]
fn no_lock_or_profile_exists_while_rates_are_fetched_and_other_changes_are_kept() {
    let existing = ExistingProfiles::new("fetch");
    let before = existing.home.files();
    let added = RefCell::new(None);
    let fetch = |request: &crate::nbp::RateRequest| {
        assert!(existing.db.active.try_lock().is_ok() && existing.db.undo.try_lock().is_ok() && existing.db.import.try_lock().is_ok());
        assert_eq!(existing.home.files(), before);
        existing.run("UPDATE accounts SET name = 'Changed'");
        *added.borrow_mut() = Some(profiles::create(&existing.db.base, "Added", "odi-sage", "pl", None).unwrap());
        example_rates(request)
    };
    let imported = existing.home.import_as(&NEW, &example(), fetch).unwrap();
    let (plan, rates) = planned();
    let late = RefCell::new(None);
    let second = save::create_profile(&existing.db.base, &NEW, |conn| {
        *late.borrow_mut() = Some(profiles::create(&existing.db.base, "Late", "odi-sage", "pl", None)?);
        save::write(conn, &plan, &rates, &NEW, TODAY)
    });
    let registry = profiles::load_registry(&existing.db.base).unwrap();
    assert_eq!(registry.profiles[2..], [added.take().unwrap(), imported, late.take().unwrap(), second.unwrap()]);
    assert_eq!(registry.last_profile, Some(existing.open_id()));
    assert_eq!(texts(&existing.db.active.lock().unwrap().as_ref().unwrap().conn, "SELECT name FROM accounts"), ["Changed"]);
}

#[test]
fn a_failure_at_any_write_leaves_no_profile_and_changes_nothing_else() {
    let existing = ExistingProfiles::new("failures");
    let before = existing.state();
    let (mut plan, rates) = planned();
    plan.currencies.push("QQQ".into());
    let failing = |setup: &str| {
        save::create_profile(&existing.db.base, &NEW, |conn| {
            conn.execute_batch(setup).unwrap();
            save::write(conn, &plan, &rates, &NEW, TODAY)
        })
        .unwrap_err()
    };
    for event in [
        "UPDATE ON settings",
        "INSERT ON settings WHEN NEW.key = 'onboarding_done'",
        "INSERT ON settings WHEN NEW.key = 'excel_import_report'",
        "INSERT ON property_types",
        "INSERT ON categories WHEN NEW.scope = 'property'",
        "INSERT ON categories WHEN NEW.name = 'New category'",
        "DELETE ON profile_photo",
        "INSERT ON currencies",
        "UPDATE ON currencies",
        "INSERT ON exchange_rates",
        "INSERT ON accounts WHEN NEW.name = 'Account E'",
        "INSERT ON transactions WHEN NEW.kind = 'income'",
        "INSERT ON transactions WHEN NEW.kind = 'transfer' AND NEW.amount = 4500",
        "UPDATE ON transactions WHEN NEW.kind = 'transfer'",
        "INSERT ON transaction_lines WHEN NEW.amount = 100",
        "INSERT ON budgets WHEN NEW.planned = 30000",
    ] {
        let seed_photo = "INSERT INTO profile_photo VALUES (1, 'image/png', x'00');";
        let error = failing(&format!("{seed_photo} CREATE TRIGGER broken BEFORE {event} BEGIN SELECT RAISE(ABORT, 'broken here'); END"));
        assert_eq!(error, "broken here", "{event}");
        assert!(existing.state() == before, "{event}");
    }
    for setup in [
        "PRAGMA foreign_keys = OFF",
        "CREATE TRIGGER lost AFTER INSERT ON budgets WHEN NEW.planned = 30000 BEGIN DELETE FROM budgets WHERE id = NEW.id; END",
        "CREATE TRIGGER lost AFTER INSERT ON transaction_lines WHEN NEW.amount = 100 BEGIN DELETE FROM transaction_lines WHERE id = NEW.id; END",
        "CREATE TRIGGER lost AFTER UPDATE ON transactions WHEN NEW.amount = 4500 BEGIN DELETE FROM transactions WHERE id = NEW.id; END",
        "CREATE TRIGGER extra AFTER INSERT ON budgets WHEN NEW.planned = 30000
         BEGIN INSERT INTO categories (kind, name) VALUES ('income', 'Extra'); END",
    ] {
        assert_eq!(failing(setup), NOT_SAVED, "{setup}");
        assert!(existing.state() == before, "{setup}");
    }
    let error = failing(
        "CREATE TABLE late (id INTEGER REFERENCES accounts(id) DEFERRABLE INITIALLY DEFERRED);
         CREATE TRIGGER commit_fails AFTER INSERT ON settings WHEN NEW.key = 'excel_import_report' BEGIN INSERT INTO late VALUES (999); END",
    );
    assert!(error.contains("FOREIGN KEY") && existing.state() == before, "{error}");
    assert_eq!(save::create_profile(&existing.db.base, &NEW, |_| Err("stopped".into())).unwrap_err(), "stopped");
    assert!(existing.state() == before);

    let without_rate = Plan { file_rates: Default::default(), ..plan.clone() };
    let failed = save::create_profile(&existing.db.base, &NEW, |conn| save::write(conn, &without_rate, &rates, &NEW, TODAY));
    assert_eq!(failed.unwrap_err(), "excel_missing_rate|6|Sheet B");
    assert!(existing.state() == before);
    assert!(save::create_profile(&existing.db.base, &NEW, |conn| save::write(conn, &plan, &rates, &NEW, TODAY)).is_ok());
}

#[test]
fn a_failed_registry_or_folder_leaves_no_profile() {
    let existing = ExistingProfiles::new("registry");
    let blocker = existing.db.base.join("profiles.json.tmp");
    fs::create_dir(&blocker).unwrap();
    let before = existing.state();
    let written = RefCell::new(false);
    let (plan, rates) = planned();
    let failed = save::create_profile(&existing.db.base, &NEW, |conn| {
        save::write(conn, &plan, &rates, &NEW, TODAY)?;
        *written.borrow_mut() = !report_of(conn).is_empty();
        Ok(())
    });
    assert!(failed.is_err() && written.take());
    assert!(existing.state() == before);
    fs::remove_dir(&blocker).unwrap();

    let registry = profiles::registry_path(&existing.db.base);
    let good = fs::read(&registry).unwrap();
    fs::write(&registry, "{").unwrap();
    let before = existing.state();
    assert!(existing.home.import_as(&NEW, &example(), example_rates).is_err());
    assert!(existing.state() == before);
    fs::write(&registry, good).unwrap();
    assert!(existing.home.import_as(&NEW, &example(), example_rates).is_ok());

    let home = Home::new("folder");
    fs::write(home.base.join("profiles"), "a file").unwrap();
    assert!(home.import(&example()).is_err());
    assert_eq!(home.files(), [home.base.join("profiles")]);
    assert_eq!(fs::read(home.base.join("profiles")).unwrap(), b"a file");
}

#[test]
fn wrong_profile_data_is_refused_before_any_request() {
    let home = Home::new("refused");
    let plan = made(&example());
    for (new, today, error) in [
        (NewProfile { name: "  ", ..NEW }, TODAY, "name_required"),
        (NewProfile { avatar: "other", ..NEW }, TODAY, "invalid_avatar"),
        (NewProfile { avatar: "photo", ..NEW }, TODAY, "invalid_avatar"),
        (NewProfile { avatar: "photo", photo: Some(b"text"), ..NEW }, TODAY, "photo_invalid"),
        (NEW, "2030-02-30", "invalid_date"),
    ] {
        assert_eq!(save::import(&home.base, &plan, &new, today, reached(no_fetch), no_progress).unwrap_err(), error);
    }
    assert!(home.files().is_empty());
}

#[test]
fn opening_the_new_profile_later_clears_undo_and_the_bank_import_of_the_old_one() {
    let existing = ExistingProfiles::new("opening");
    let token = existing.db.import.lock().unwrap().begin();
    let profile = existing.home.import_as(&NEW, &example(), example_rates).unwrap();
    assert_ne!(existing.open_id(), profile.id);
    profiles::open_active(&existing.db, &existing.home.root, &profile.id).unwrap();
    assert_eq!(existing.open_id(), profile.id);
    assert!(existing.db.import.lock().unwrap().get(&profile.id, token).is_err());
}
