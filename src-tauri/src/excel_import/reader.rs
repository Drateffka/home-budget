use super::names::*;
use crate::commands::Res;
use crate::excel_import::budget::{
    AccountAmount, AccountRow, Budget, CategoryRow, EntryRow, MonthSheet, PlanRow, RateRow, SheetRows, TransferRow,
};
use crate::excel_import::fields::{self, FIRST_DATE, Field, single_line};
use crate::excel_import::{Cell, Code, NOT_BUDGET, Sheet, Table, Workbook};
use crate::property_categories::folded;
use std::collections::BTreeMap;

pub const LAYOUT: Code = "excel_layout";

const LIST_TABLES: [&str; 5] = [ACCOUNTS, INCOME_CATEGORIES, EXPENSE_CATEGORIES, RATES, OPENING_BALANCES];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Income,
    Expenses,
    Transfers,
    ClosingBalances,
    IncomePlans,
    ExpensePlans,
}

const KINDS: [Kind; 6] = [Kind::Income, Kind::Expenses, Kind::Transfers, Kind::ClosingBalances, Kind::IncomePlans, Kind::ExpensePlans];

impl Kind {
    fn of(table: &str) -> Option<Kind> {
        let name = table.to_lowercase();
        if LIST_TABLES.iter().any(|list| list.to_lowercase() == name) {
            return None;
        }
        let is_plan = name.trim_end_matches(|c: char| c.is_ascii_digit()).ends_with(PLANS_SUFFIX);
        KINDS.into_iter().find(|kind| match kind {
            Kind::IncomePlans => is_plan && name.starts_with(INCOME_PLANS),
            Kind::ExpensePlans => is_plan && name.starts_with(EXPENSE_PLANS),
            _ => name.starts_with(&kind.label()),
        })
    }

    fn label(self) -> String {
        match self {
            Kind::Income => INCOME.into(),
            Kind::Expenses => EXPENSES.into(),
            Kind::Transfers => TRANSFERS.into(),
            Kind::ClosingBalances => CLOSING_BALANCES.into(),
            Kind::IncomePlans => format!("{INCOME_PLANS}*{PLANS_SUFFIX}"),
            Kind::ExpensePlans => format!("{EXPENSE_PLANS}*{PLANS_SUFFIX}"),
        }
    }
}

pub fn refusal(what: &str, sheet: &str) -> String {
    format!("{LAYOUT}|{}|{}", single_line(what), single_line(sheet))
}

pub fn budget_of(workbook: &Workbook) -> Res<Budget> {
    let month_sheets: Vec<&Sheet> = workbook.sheets.iter().filter(|sheet| is_month_sheet(sheet)).collect();
    if month_sheets.is_empty() {
        return Err(NOT_BUDGET.into());
    }
    let mut budget = Budget {
        uses_1904_dates: workbook.uses_1904_dates,
        accounts: list(workbook, ACCOUNTS, ACCOUNT_HEADERS, |number, [name, account_type, currency, notes]| AccountRow {
            number,
            name,
            account_type,
            currency,
            notes,
        })?,
        income_categories: list(workbook, INCOME_CATEGORIES, INCOME_CATEGORY_HEADERS, |number, [name]| CategoryRow { number, name })?,
        expense_categories: list(workbook, EXPENSE_CATEGORIES, EXPENSE_CATEGORY_HEADERS, |number, [name]| CategoryRow { number, name })?,
        rates: list(workbook, RATES, RATE_HEADERS, |number, [currency, rate]| RateRow { number, currency, rate })?,
        opening_balances: list(workbook, OPENING_BALANCES, OPENING_BALANCE_HEADERS, |number, [account, amount]| AccountAmount {
            number,
            account,
            amount,
        })?,
        sheets: month_sheets.into_iter().map(month_sheet).collect::<Res<_>>()?,
        ignored_sheets: workbook.sheets.iter().filter(|sheet| !is_read(sheet)).map(|sheet| sheet.name.clone()).collect(),
        months_year: None,
    };
    set_months(&mut budget);
    Ok(budget)
}

fn is_month_sheet(sheet: &Sheet) -> bool {
    sheet.tables.iter().any(|table| Kind::of(&table.name).is_some())
}

fn is_list(table: &Table) -> bool {
    LIST_TABLES.iter().any(|list| list.to_lowercase() == table.name.to_lowercase())
}

fn is_read(sheet: &Sheet) -> bool {
    is_month_sheet(sheet) || sheet.tables.iter().any(is_list)
}

fn list<T, const N: usize>(
    workbook: &Workbook,
    name: &str,
    headers: [&str; N],
    make: impl Fn(u32, [Cell; N]) -> T,
) -> Res<SheetRows<T>> {
    let mut found = workbook.sheets.iter().flat_map(|sheet| {
        sheet.tables.iter().filter(|table| table.name.to_lowercase() == name.to_lowercase()).map(move |table| (sheet, table))
    });
    let (sheet, table) = found.next().ok_or_else(|| refusal(name, ""))?;
    if let Some((repeated, _)) = found.next() {
        return Err(refusal(name, &repeated.name));
    }
    Ok(SheetRows { sheet: sheet.name.clone(), rows: rows(table, &sheet.name, headers, make)? })
}

fn rows<T, const N: usize>(table: &Table, sheet: &str, headers: [&str; N], make: impl Fn(u32, [Cell; N]) -> T) -> Res<Vec<T>> {
    let columns = columns(table, sheet, headers)?;
    let cell = |cells: &[Cell], column: usize| cells.get(column).cloned().unwrap_or(Cell::Empty);
    Ok(table.rows.iter().map(|row| make(row.number, columns.map(|column| cell(&row.cells, column)))).collect())
}

fn columns<const N: usize>(table: &Table, sheet: &str, headers: [&str; N]) -> Res<[usize; N]> {
    let header = table.header.as_ref().ok_or_else(|| refusal(&table.name, sheet))?;
    let names: Vec<Option<String>> = header
        .cells
        .iter()
        .map(|cell| match fields::text(cell) {
            Field::Value(name) => Some(name),
            _ => None,
        })
        .collect();
    let mut found = [0; N];
    for (column, wanted) in found.iter_mut().zip(headers) {
        let mut matching = names.iter().enumerate().filter(|(_, name)| name.as_deref() == Some(wanted)).map(|(index, _)| index);
        match (matching.next(), matching.next()) {
            (Some(index), None) => *column = index,
            _ => return Err(refusal(&format!("{}.{wanted}", table.name), sheet)),
        }
    }
    Ok(found)
}

fn month_sheet(sheet: &Sheet) -> Res<MonthSheet> {
    let mut tables: Vec<(Kind, &Table)> = Vec::new();
    for table in &sheet.tables {
        if let Some(kind) = Kind::of(&table.name) {
            if tables.iter().any(|(other, _)| *other == kind) {
                return Err(refusal(&kind.label(), &sheet.name));
            }
            tables.push((kind, table));
        }
    }
    let table = |kind: Kind| {
        tables.iter().find(|(other, _)| *other == kind).map(|(_, table)| *table).ok_or_else(|| refusal(&kind.label(), &sheet.name))
    };
    let [income, expenses, transfers, closing, income_plans, expense_plans] = KINDS.map(table);
    let (income, expenses, transfers, closing, income_plans, expense_plans) =
        (income?, expenses?, transfers?, closing?, income_plans?, expense_plans?);
    let name = &sheet.name;
    let entry = |number, [description, category, date, account, amount]: [Cell; 5]| EntryRow {
        number,
        description,
        category,
        date,
        account,
        amount,
    };
    let plan = |number, [category, amount]: [Cell; 2]| PlanRow { number, category, amount };
    Ok(MonthSheet {
        name: name.clone(),
        month: None,
        income: rows(income, name, INCOME_HEADERS, entry)?,
        expenses: rows(expenses, name, EXPENSE_HEADERS, entry)?,
        transfers: rows(transfers, name, TRANSFER_HEADERS, |number, [description, date, from, to, amount, amount_to]| {
            TransferRow { number, description, date, from, to, amount, amount_to }
        })?,
        income_plans: without_sum_row(rows(income_plans, name, PLAN_HEADERS, plan)?),
        expense_plans: without_sum_row(rows(expense_plans, name, PLAN_HEADERS, plan)?),
        closing_balances: rows(closing, name, CLOSING_BALANCE_HEADERS, |number, [account, amount]| AccountAmount {
            number,
            account,
            amount,
        })?,
    })
}

fn without_sum_row(mut rows: Vec<PlanRow>) -> Vec<PlanRow> {
    let is_sum = |row: &PlanRow| matches!(fields::text(&row.category), Field::Value(name) if folded(&name) == folded(SUM_ROW));
    if rows.last().is_some_and(is_sum) {
        rows.pop();
    }
    rows
}

pub fn month_number(sheet: &str) -> Option<usize> {
    let name = folded(sheet);
    MONTHS.iter().position(|month| folded(month) == name).map(|index| index + 1)
}

fn usual_year(budget: &Budget) -> Option<String> {
    let mut rows_by_year: BTreeMap<String, usize> = BTreeMap::new();
    for sheet in &budget.sheets {
        let dates = sheet.income.iter().chain(&sheet.expenses).map(|row| &row.date).chain(sheet.transfers.iter().map(|row| &row.date));
        for cell in dates {
            if let Field::Value(date) = fields::date(cell, budget.uses_1904_dates)
                && date.as_str() >= FIRST_DATE
            {
                *rows_by_year.entry(date[..4].to_string()).or_default() += 1;
            }
        }
    }
    rows_by_year.into_iter().max_by_key(|(_, rows)| *rows).map(|(year, _)| year)
}

fn set_months(budget: &mut Budget) {
    let Some(year) = usual_year(budget) else { return };
    for sheet in &mut budget.sheets {
        sheet.month = month_number(&sheet.name).map(|month| format!("{year}-{month:02}"));
    }
    if budget.sheets.iter().any(|sheet| sheet.month.is_some()) {
        budget.months_year = Some(year);
    }
}
