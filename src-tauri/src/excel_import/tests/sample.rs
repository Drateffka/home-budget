use super::*;
use crate::commands::Res;
use crate::excel_import::budget::{
    AccountAmount, AccountRow, Budget, CategoryRow, EntryRow, MonthSheet, PlanRow, RateRow, SheetRows, TransferRow,
};
use crate::excel_import::plan::{self, BalanceCheck, ClosingBalances, Plan, Reason};
use crate::excel_import::report::Language;
use crate::excel_import::save::{self, NewProfile};
use crate::nbp::{RateRequest, Unreachable};
use crate::profiles::{self, Profile};
use crate::{dates, db, maintenance};
use rusqlite::Connection;
use serde_json::json;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const TODAY: &str = "2030-06-30";
pub const NEW: NewProfile =
    NewProfile { name: " Imported ", avatar: "odi-plum", photo: None, language: Language::Polish, file_name: "example.xlsx" };

pub fn word(text: &str) -> Cell {
    Cell::Text(text.to_string())
}

pub fn num(number: f64) -> Cell {
    Cell::Number(number)
}

pub fn day(date: &str) -> Cell {
    Cell::Date(date.to_string())
}

pub fn listed<T>(rows: Vec<T>) -> SheetRows<T> {
    SheetRows { sheet: "Lists".into(), rows }
}

pub fn category(name: Cell) -> CategoryRow {
    CategoryRow { number: 1, name }
}

pub fn account(name: &str, account_type: &str, currency: &str) -> AccountRow {
    AccountRow { number: 1, name: word(name), account_type: word(account_type), currency: word(currency), notes: Cell::Empty }
}

pub fn rate(currency: &str, rate: f64) -> RateRow {
    RateRow { number: 1, currency: word(currency), rate: num(rate) }
}

pub fn account_amount(account: &str, amount: f64) -> AccountAmount {
    AccountAmount { number: 1, account: word(account), amount: num(amount) }
}

pub fn entry(number: u32, date: &str, account: &str, category: &str, amount: f64) -> EntryRow {
    let description = word(&format!("Row {number}"));
    EntryRow { number, description, category: word(category), date: day(date), account: word(account), amount: num(amount) }
}

pub fn transfer(number: u32, date: &str, from: &str, to: &str, amount: f64, amount_to: Cell) -> TransferRow {
    let description = word(&format!("Row {number}"));
    TransferRow { number, description, date: day(date), from: word(from), to: word(to), amount: num(amount), amount_to }
}

pub fn month_sheet(name: &str, month: &str) -> MonthSheet {
    MonthSheet { name: name.into(), month: Some(month.into()), ..MonthSheet::default() }
}

pub fn budget(sheet: MonthSheet) -> Budget {
    Budget {
        accounts: listed(vec![
            account("Account A", "gotówka", "PLN"),
            account("Account B", "oszczędności", "PLN"),
            account("Account E", "inwestycje", "EUR"),
        ]),
        income_categories: listed(vec![category(word("Income A"))]),
        expense_categories: listed(vec![category(word("Expense A"))]),
        rates: listed(vec![rate("PLN", 1.0), rate("EUR", 5.0)]),
        opening_balances: listed(vec![
            account_amount("Account A", 1000.0),
            account_amount("Account B", 0.0),
            account_amount("Account E", 0.0),
        ]),
        sheets: vec![sheet],
        ..Budget::default()
    }
}

pub fn plan_row(number: u32, category: &str, amount: Cell) -> PlanRow {
    PlanRow { number, category: word(category), amount }
}

pub fn example() -> Budget {
    let first = MonthSheet {
        income: vec![entry(5, "2030-01-10", "Account A", "Income A", 500.0)],
        expenses: vec![
            entry(5, "2030-01-12", " account a", "Expense A", 100.255),
            entry(6, "2030-02-02", "Account E", "expense a ", 10.0),
            EntryRow { description: word(" Line
break "), ..entry(7, "2030-01-13", "Account A", "Expense A", -2.5) },
            entry(8, "2029-01-15", "Account A", "New category", 1.0),
        ],
        transfers: vec![
            transfer(5, "2030-01-20", "Account A", "Account B", 200.0, num(250.0)),
            transfer(6, "2030-01-21", "Account A", "Account E", 45.0, num(10.0)),
            transfer(7, "2030-01-22", "Account A", "Account A", 10.0, Cell::Empty),
        ],
        income_plans: vec![plan_row(5, "Income A", num(12_345.5))],
        expense_plans: vec![plan_row(5, "Expense A", num(300.0)), plan_row(6, "Expense A", word("later"))],
        ..month_sheet("Sheet A", "2030-01")
    };
    let second = MonthSheet {
        expenses: vec![
            entry(5, "2030-07-01", "Account B", "Expense A", 5.0),
            entry(6, "2030-02-15", "Account E", "Expense A", 20.0),
        ],
        closing_balances: vec![
            account_amount("account a", 1156.23),
            account_amount("Account B", 12_345.0),
            AccountAmount { number: 3, account: word("Account E"), amount: Cell::FormulaWithoutValue },
            account_amount("Old account", 7.0),
        ],
        ..month_sheet("Sheet B", "2030-02")
    };
    Budget {
        accounts: listed(vec![
            AccountRow { notes: word(" A note "), ..account("Account A ", "Gotówka", "PLN") },
            account("Account B", "inny typ", "PLN"),
            account("Account E", "Oszczędności", "EUR"),
        ]),
        rates: listed(vec![rate("PLN", 1.0), rate("EUR", 4.5)]),
        opening_balances: listed(vec![account_amount("Account A", 1000.0), account_amount("Account E", 200.0)]),
        sheets: vec![second, first],
        ignored_sheets: vec!["Notes".into()],
        ..budget(MonthSheet::default())
    }
}

pub fn example_rates(request: &RateRequest) -> Option<String> {
    answer(request, &[("2030-01-31".into(), 4.2)])
}

pub fn made(budget: &Budget) -> Plan {
    plan::make(budget, TODAY).unwrap()
}

pub fn closing_balances(plan: &Plan) -> &ClosingBalances {
    match &plan.balance_check {
        BalanceCheck::Compare(closing) => closing,
        other => panic!("{other:?}"),
    }
}

pub fn reasons(plan: &Plan) -> Vec<(u32, Reason)> {
    plan.skipped.iter().map(|skipped| (skipped.place.row, skipped.reason)).collect()
}

pub fn no_fetch(_: &RateRequest) -> Option<String> {
    panic!("no request is allowed")
}

pub fn no_progress(_: usize, _: usize) {}

pub fn reached(fetch: impl Fn(&RateRequest) -> Option<String>) -> impl Fn(&RateRequest) -> Result<Option<String>, Unreachable> {
    move |request| Ok(fetch(request))
}

pub fn answer(request: &RateRequest, tables: &[(String, f64)]) -> Option<String> {
    let rates: Vec<_> = tables.iter().map(|(date, mid)| json!({ "effectiveDate": date, "mid": mid })).collect();
    Some(json!({ "table": "A", "code": request.currency, "rates": rates }).to_string())
}

pub fn working_days(request: &RateRequest) -> Option<String> {
    let is_working_day = |date: &String| !matches!((dates::day_number(date) + 4).rem_euclid(7), 0 | 6);
    let days = (0..).map(|days| dates::add_days(&request.from, days)).take_while(|date| *date <= request.to);
    answer(request, &days.filter(is_working_day).map(|date| (date.clone(), rate_of_day(&date))).collect::<Vec<_>>())
}

pub fn rate_of_day(date: &str) -> f64 {
    4.0 + dates::day_number(date) as f64 / 100_000.0
}

pub struct Home {
    pub root: PathBuf,
    pub base: PathBuf,
}

impl Home {
    pub fn new(name: &str) -> Home {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("bbb-excel-import-{name}-{nanos}"));
        let base = root.join("data");
        fs::create_dir_all(&base).unwrap();
        Home { root, base }
    }

    pub fn import(&self, budget: &Budget) -> Res<Profile> {
        self.import_as(&NEW, budget, |_| None)
    }

    pub fn import_as(&self, new: &NewProfile, budget: &Budget, fetch: impl Fn(&RateRequest) -> Option<String>) -> Res<Profile> {
        save::import(&self.base, &plan::make(budget, TODAY)?, new, TODAY, reached(fetch), no_progress)
    }

    pub fn open(&self, profile: &Profile) -> Connection {
        let backups = maintenance::folder_in(&self.root, &profile.id, "backups");
        profiles::open(&self.base, &profile.id, Some(&backups)).unwrap().conn
    }

    pub fn imported(&self, budget: &Budget, fetch: impl Fn(&RateRequest) -> Option<String>) -> Connection {
        self.open(&self.import_as(&NEW, budget, fetch).unwrap())
    }

    pub fn files(&self) -> Vec<PathBuf> {
        let mut found = Vec::new();
        list_files(&self.base, &mut found);
        found.sort();
        found
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn list_files(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            list_files(&path, found);
        }
        found.push(path);
    }
}

pub fn texts(conn: &Connection, sql: &str) -> Vec<String> {
    conn.prepare(sql).unwrap().query_map([], |r| r.get(0)).unwrap().collect::<rusqlite::Result<_>>().unwrap()
}

pub fn report_of(conn: &Connection) -> String {
    texts(conn, "SELECT value FROM settings WHERE key = 'excel_import_report'").concat()
}

pub fn assert_app_rates_match(conn: &Connection) {
    let mut stmt = conn.prepare("SELECT a.currency, t.date, t.rate_to_base FROM transactions t JOIN accounts a ON a.id = t.account_id").unwrap();
    let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, f64>(2)?))).unwrap();
    for (currency, date, saved) in rows.map(Result::unwrap) {
        assert_eq!(db::rate_to_base(conn, &currency, &date).unwrap(), Some(saved), "{currency} {date}");
    }
}
