use super::budget::{AccountAmount, Budget, EntryRow, MonthSheet, PlanRow, TransferRow};
use super::fields::{self, Amount, FIRST_DATE, Field, is_blank, key};
use super::{Cell, NO_VALUES, error_at};
use crate::assets::valid_date;
use crate::commands::Res;
use serde::Serialize;
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Income,
    Expense,
}

impl Kind {
    pub fn code(self) -> &'static str {
        match self {
            Kind::Income => "income",
            Kind::Expense => "expense",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Register {
    Entries(Kind),
    Transfers,
    Plans(Kind),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub sheet: String,
    pub row: u32,
    pub register: Register,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Reason {
    AmountMissing,
    AmountUnreadable,
    AmountTooLarge,
    AmountZero,
    AmountNegative,
    DateMissing,
    DateUnreadable,
    DateTooOld,
    AccountMissing,
    AccountUnreadable,
    AccountUnknown,
    ToAccountMissing,
    ToAccountUnreadable,
    ToAccountUnknown,
    CategoryMissing,
    CategoryUnreadable,
    SameAccount,
    ToAmount,
    PlanMonthUnknown,
    PlanRepeated,
}

const FROM_ACCOUNT: [Reason; 3] = [Reason::AccountMissing, Reason::AccountUnreadable, Reason::AccountUnknown];
const TO_ACCOUNT: [Reason; 3] = [Reason::ToAccountMissing, Reason::ToAccountUnreadable, Reason::ToAccountUnknown];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AmountProblem {
    Missing,
    Invalid,
    Repeated,
    NoValue,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Warning {
    DateOutsideMonth { place: Place, date: String },
    DateInOtherYear { place: Place, date: String },
    DateInFuture { place: Place, date: String },
    EarlierOpeningDate { place: Place, opening_date: String },
    GuessedType { account: String, file_type: Cell },
    CreatedCategory { kind: Kind, name: String },
    TransferAmounts { place: Place, amount: i64, amount_to: Cell },
    PlanNotNumber { place: Place, category: Cell, value: Cell },
    OpeningBalance { account: String, problem: AmountProblem },
    UnknownOpeningBalance(AccountAmount),
    OpeningBalanceWithoutName { sheet: String, row: u32, amount: Cell },
    AccountWithoutName,
    CategoryUnreadable(Kind),
    RepeatedCategory { kind: Kind, name: String },
    CurrencyUnreadable(Cell),
    RepeatedCurrency(String),
    InvalidRate(String),
    NotesUnreadable(String),
    DescriptionUnreadable(Place),
    UnknownMonth(String),
    MonthsYear(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlannedAccount {
    pub name: String,
    pub account_type: &'static str,
    pub currency: String,
    pub notes: String,
    pub opening_balance: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlannedCategory {
    pub kind: Kind,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Details {
    Entry { kind: Kind, category: usize },
    Transfer { to: usize, amount_to: i64 },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Movement {
    pub date: String,
    pub account: usize,
    pub amount: i64,
    pub details: Details,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlannedTransaction {
    pub place: Place,
    pub description: String,
    pub movement: Movement,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlannedBudget {
    pub month: String,
    pub category: usize,
    pub planned: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SkippedRow {
    pub place: Place,
    pub description: Cell,
    pub amount: Cell,
    pub reason: Reason,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RepeatedMonth {
    pub month: String,
    pub sheets: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum BalanceCheck {
    #[default]
    UnknownLastMonth,
    RepeatedLastMonth(String),
    Compare(ClosingBalances),
}

#[derive(Clone, Debug, PartialEq)]
pub struct ClosingBalances {
    pub sheet: String,
    pub month: String,
    pub balances: Vec<Result<i64, AmountProblem>>,
    pub unknown: Vec<AccountAmount>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Summary {
    pub accounts: usize,
    pub categories: usize,
    pub currencies: usize,
    pub months: usize,
    pub income: usize,
    pub expenses: usize,
    pub transfers: usize,
    pub plans: usize,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    pub base_currency: String,
    pub currencies: Vec<String>,
    pub file_rates: BTreeMap<String, f64>,
    pub opening_date: String,
    pub accounts: Vec<PlannedAccount>,
    pub categories: Vec<PlannedCategory>,
    pub transactions: Vec<PlannedTransaction>,
    pub budgets: Vec<PlannedBudget>,
    pub skipped: Vec<SkippedRow>,
    pub warnings: Vec<Warning>,
    pub months: usize,
    pub repeated_months: Vec<RepeatedMonth>,
    pub balance_check: BalanceCheck,
    pub ignored_sheets: Vec<String>,
}

impl Plan {
    pub fn summary(&self) -> Summary {
        let count = |register| self.transactions.iter().filter(|transaction| transaction.place.register == register).count();
        Summary {
            accounts: self.accounts.len(),
            categories: self.categories.len(),
            currencies: self.currencies.len(),
            months: self.months,
            income: count(Register::Entries(Kind::Income)),
            expenses: count(Register::Entries(Kind::Expense)),
            transfers: count(Register::Transfers),
            plans: self.budgets.len(),
        }
    }
}

#[derive(Default)]
pub struct Planner {
    pub plan: Plan,
    pub account_ids: HashMap<String, usize>,
    pub category_ids: HashMap<(Kind, String), usize>,
    uses_1904_dates: bool,
    planned_budgets: HashSet<(String, usize)>,
}

pub fn make(budget: &Budget, today: &str) -> Res<Plan> {
    if let Some((sheet, row)) = budget.row_without_value() {
        return Err(error_at(NO_VALUES, &[row], sheet));
    }
    let mut planner = Planner { uses_1904_dates: budget.uses_1904_dates, ..Planner::default() };
    if let Some(year) = &budget.months_year {
        planner.warn(Warning::MonthsYear(year.clone()));
    }
    planner.add_currencies(&budget.rates)?;
    planner.add_accounts(&budget.accounts, &budget.opening_balances)?;
    planner.add_categories(Kind::Income, &budget.income_categories.rows);
    planner.add_categories(Kind::Expense, &budget.expense_categories.rows);
    planner.plan.ignored_sheets = budget.ignored_sheets.clone();
    let mut sheets_with_data = Vec::new();
    for sheet in &budget.sheets {
        if planner.add_sheet(sheet) {
            sheets_with_data.push(sheet);
        } else {
            planner.plan.ignored_sheets.push(sheet.name.clone());
        }
    }
    Ok(planner.finish(&sheets_with_data, today))
}

impl Planner {
    fn add_sheet(&mut self, sheet: &MonthSheet) -> bool {
        let mut has_data = false;
        for (kind, rows) in [(Kind::Income, &sheet.income), (Kind::Expense, &sheet.expenses)] {
            for row in rows.iter().filter(|row| !row.cells().into_iter().all(is_blank)) {
                let place = Place { sheet: sheet.name.clone(), row: row.number, register: Register::Entries(kind) };
                let movement = self.entry(kind, row);
                self.add_row(sheet, place, &row.description, &row.amount, movement);
                has_data = true;
            }
        }
        for row in sheet.transfers.iter().filter(|row| !is_blank_transfer(row)) {
            let place = Place { sheet: sheet.name.clone(), row: row.number, register: Register::Transfers };
            let movement = self.transfer(&place, row);
            self.add_row(sheet, place, &row.description, &row.amount, movement);
            has_data = true;
        }
        for (kind, rows) in [(Kind::Income, &sheet.income_plans), (Kind::Expense, &sheet.expense_plans)] {
            for row in rows {
                has_data |= self.add_budget(sheet, kind, row);
            }
        }
        has_data
    }

    fn add_row(&mut self, sheet: &MonthSheet, place: Place, description: &Cell, amount: &Cell, movement: Result<Movement, Reason>) {
        let movement = match movement {
            Ok(movement) => movement,
            Err(reason) => return self.plan.skipped.push(SkippedRow { place, description: description.clone(), amount: amount.clone(), reason }),
        };
        if month_of(sheet).is_some_and(|month| !movement.date.starts_with(month)) {
            self.warn(Warning::DateOutsideMonth { place: place.clone(), date: movement.date.clone() });
        }
        let description = match fields::text(description) {
            Field::Value(text) => text,
            Field::Empty => String::new(),
            Field::Unreadable => {
                self.warn(Warning::DescriptionUnreadable(place.clone()));
                String::new()
            }
        };
        self.plan.transactions.push(PlannedTransaction { place, description, movement });
    }

    fn entry(&mut self, kind: Kind, row: &EntryRow) -> Result<Movement, Reason> {
        let amount = signed(&row.amount)?;
        let date = self.date(&row.date)?;
        let account = self.account(&row.account, FROM_ACCOUNT)?;
        let category = self.category(kind, &row.category)?;
        Ok(Movement { date, account, amount, details: Details::Entry { kind, category } })
    }

    fn transfer(&mut self, place: &Place, row: &TransferRow) -> Result<Movement, Reason> {
        let amount = positive(&row.amount)?;
        let date = self.date(&row.date)?;
        let account = self.account(&row.from, FROM_ACCOUNT)?;
        let to = self.account(&row.to, TO_ACCOUNT)?;
        if account == to {
            return Err(Reason::SameAccount);
        }
        if self.plan.accounts[account].currency != self.plan.accounts[to].currency {
            let amount_to = positive(&row.amount_to).map_err(|_| Reason::ToAmount)?;
            return Ok(Movement { date, account, amount, details: Details::Transfer { to, amount_to } });
        }
        if !matches!(fields::amount(&row.amount_to), Amount::Empty) && fields::amount(&row.amount_to) != Amount::Value(amount) {
            self.warn(Warning::TransferAmounts { place: place.clone(), amount, amount_to: row.amount_to.clone() });
        }
        Ok(Movement { date, account, amount, details: Details::Transfer { to, amount_to: amount } })
    }

    fn date(&self, cell: &Cell) -> Result<String, Reason> {
        match fields::date(cell, self.uses_1904_dates) {
            Field::Value(date) if date.as_str() < FIRST_DATE => Err(Reason::DateTooOld),
            Field::Value(date) => Ok(date),
            Field::Empty => Err(Reason::DateMissing),
            Field::Unreadable => Err(Reason::DateUnreadable),
        }
    }

    fn account(&self, cell: &Cell, [missing, unreadable, unknown]: [Reason; 3]) -> Result<usize, Reason> {
        match fields::text(cell) {
            Field::Value(name) => self.account_ids.get(&key(&name)).copied().ok_or(unknown),
            Field::Empty => Err(missing),
            Field::Unreadable => Err(unreadable),
        }
    }

    fn category(&mut self, kind: Kind, cell: &Cell) -> Result<usize, Reason> {
        let name = match fields::text(cell) {
            Field::Value(name) => name,
            Field::Empty => return Err(Reason::CategoryMissing),
            Field::Unreadable => return Err(Reason::CategoryUnreadable),
        };
        if let Some(id) = self.category_ids.get(&(kind, key(&name))) {
            return Ok(*id);
        }
        self.warn(Warning::CreatedCategory { kind, name: name.clone() });
        Ok(self.create_category(kind, name))
    }

    pub fn create_category(&mut self, kind: Kind, name: String) -> usize {
        let id = self.plan.categories.len();
        self.category_ids.insert((kind, key(&name)), id);
        self.plan.categories.push(PlannedCategory { kind, name });
        id
    }

    fn add_budget(&mut self, sheet: &MonthSheet, kind: Kind, row: &PlanRow) -> bool {
        let place = Place { sheet: sheet.name.clone(), row: row.number, register: Register::Plans(kind) };
        let planned = match fields::amount(&row.amount) {
            Amount::Empty => return false,
            Amount::Unreadable => {
                self.warn(Warning::PlanNotNumber { place, category: row.category.clone(), value: row.amount.clone() });
                return false;
            }
            Amount::TooLarge => Err(Reason::AmountTooLarge),
            Amount::Value(amount) if amount < 0 => Err(Reason::AmountNegative),
            Amount::Value(amount) => self.budget(sheet, kind, &row.category, amount),
        };
        let is_planned = planned.is_ok();
        match planned {
            Ok(planned) => self.plan.budgets.push(planned),
            Err(reason) => {
                self.plan.skipped.push(SkippedRow { place, description: row.category.clone(), amount: row.amount.clone(), reason });
            }
        }
        is_planned
    }

    fn budget(&mut self, sheet: &MonthSheet, kind: Kind, category: &Cell, planned: i64) -> Result<PlannedBudget, Reason> {
        let month = month_of(sheet).ok_or(Reason::PlanMonthUnknown)?.to_string();
        let category = self.category(kind, category)?;
        if !self.planned_budgets.insert((month.clone(), category)) {
            return Err(Reason::PlanRepeated);
        }
        Ok(PlannedBudget { month, category, planned })
    }

    pub fn warn(&mut self, warning: Warning) {
        self.plan.warnings.push(warning);
    }

    fn finish(mut self, sheets: &[&MonthSheet], today: &str) -> Plan {
        self.warn_about_years(today);
        for sheet in sheets.iter().filter(|sheet| month_of(sheet).is_none()) {
            self.warn(Warning::UnknownMonth(sheet.name.clone()));
        }
        self.set_opening_date(sheets, today);
        self.plan.months = sheets.len();
        self.plan.repeated_months = repeated_months(sheets);
        self.plan.balance_check = self.balance_check(sheets);
        self.plan
    }

    fn set_opening_date(&mut self, sheets: &[&MonthSheet], today: &str) {
        let first_sheet_month = sheets.iter().filter_map(|sheet| month_of(sheet)).min();
        let first_transaction = self.plan.transactions.iter().min_by(|a, b| a.movement.date.cmp(&b.movement.date));
        let first_transaction_month = first_transaction.map(|transaction| &transaction.movement.date[..7]);
        let first_month = first_sheet_month.into_iter().chain(first_transaction_month).min().unwrap_or(&today[..7]);
        let opening_date = format!("{first_month}-01");
        let is_earlier_than_sheets = first_sheet_month.is_some_and(|month| first_month < month);
        let cause = first_transaction.filter(|_| is_earlier_than_sheets).map(|transaction| transaction.place.clone());
        if let Some(place) = cause {
            self.warn(Warning::EarlierOpeningDate { place, opening_date: opening_date.clone() });
        }
        self.plan.opening_date = opening_date;
    }

    fn warn_about_years(&mut self, today: &str) {
        let mut rows_by_year: BTreeMap<&str, usize> = BTreeMap::new();
        for transaction in &self.plan.transactions {
            *rows_by_year.entry(&transaction.movement.date[..4]).or_default() += 1;
        }
        let Some((main_year, _)) = rows_by_year.into_iter().max_by_key(|(_, rows)| *rows) else { return };
        let unusual = self.plan.transactions.iter().filter_map(|PlannedTransaction { place, movement, .. }| {
            let (place, date) = (place.clone(), movement.date.clone());
            if date.as_str() > today {
                Some(Warning::DateInFuture { place, date })
            } else {
                (!date.starts_with(main_year)).then_some(Warning::DateInOtherYear { place, date })
            }
        });
        let unusual: Vec<Warning> = unusual.collect();
        self.plan.warnings.extend(unusual);
    }

    fn balance_check(&self, sheets: &[&MonthSheet]) -> BalanceCheck {
        let months: Option<Vec<(&str, &MonthSheet)>> = sheets.iter().map(|sheet| Some((month_of(sheet)?, *sheet))).collect();
        let Some((month, sheet)) = months.and_then(|months| months.into_iter().max_by_key(|(month, _)| *month)) else {
            return BalanceCheck::UnknownLastMonth;
        };
        if self.plan.repeated_months.iter().any(|repeated| repeated.month == month) {
            return BalanceCheck::RepeatedLastMonth(month.to_string());
        }
        let rows = &sheet.closing_balances;
        let mut unknown = self.amounts_of_unknown_accounts(rows);
        unknown.retain(|row| !is_blank(&row.account) || fields::amount(&row.amount) != Amount::Unreadable);
        BalanceCheck::Compare(ClosingBalances {
            sheet: sheet.name.clone(),
            month: month.to_string(),
            balances: self.plan.accounts.iter().map(|account| amount_of(rows, &account.name)).collect(),
            unknown,
        })
    }

    pub fn amounts_of_unknown_accounts(&self, rows: &[AccountAmount]) -> Vec<AccountAmount> {
        let is_unknown = |row: &&AccountAmount| match (fields::text(&row.account), fields::amount(&row.amount)) {
            (_, Amount::Empty | Amount::Value(0)) => false,
            (Field::Value(name), _) => !self.account_ids.contains_key(&key(&name)),
            (Field::Empty | Field::Unreadable, _) => true,
        };
        rows.iter().filter(is_unknown).cloned().collect()
    }
}

fn month_of(sheet: &MonthSheet) -> Option<&str> {
    sheet.month.as_deref().filter(|month| valid_date(&format!("{month}-01")) && *month >= &FIRST_DATE[..7])
}

fn repeated_months(sheets: &[&MonthSheet]) -> Vec<RepeatedMonth> {
    let mut sheets_by_month: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for sheet in sheets {
        if let Some(month) = month_of(sheet) {
            sheets_by_month.entry(month).or_default().push(sheet.name.clone());
        }
    }
    let repeated = sheets_by_month.into_iter().filter(|(_, sheets)| sheets.len() > 1);
    repeated.map(|(month, sheets)| RepeatedMonth { month: month.to_string(), sheets }).collect()
}

fn is_blank_transfer(row: &TransferRow) -> bool {
    let has_no_amount_to = is_blank(&row.amount_to) || row.amount_to == Cell::Number(0.0);
    has_no_amount_to && [&row.description, &row.date, &row.from, &row.to, &row.amount].into_iter().all(is_blank)
}

fn signed(cell: &Cell) -> Result<i64, Reason> {
    match fields::amount(cell) {
        Amount::Empty => Err(Reason::AmountMissing),
        Amount::Unreadable => Err(Reason::AmountUnreadable),
        Amount::TooLarge => Err(Reason::AmountTooLarge),
        Amount::Value(amount) => Ok(amount),
    }
}

fn positive(cell: &Cell) -> Result<i64, Reason> {
    match signed(cell)? {
        0 => Err(Reason::AmountZero),
        amount if amount < 0 => Err(Reason::AmountNegative),
        amount => Ok(amount),
    }
}

pub fn amount_of(rows: &[AccountAmount], account: &str) -> Result<i64, AmountProblem> {
    let is_of_account = |row: &&AccountAmount| matches!(fields::text(&row.account), Field::Value(name) if key(&name) == key(account));
    let mut amounts = rows.iter().filter(is_of_account).map(|row| &row.amount).filter(|amount| !is_blank(amount));
    let amount = amounts.next().ok_or(AmountProblem::Missing)?;
    if amounts.next().is_some() {
        return Err(AmountProblem::Repeated);
    }
    match fields::amount(amount) {
        Amount::Value(value) => Ok(value),
        _ if *amount == Cell::FormulaWithoutValue => Err(AmountProblem::NoValue),
        _ => Err(AmountProblem::Invalid),
    }
}
