use crate::excel_import::names::*;
use crate::excel_import::reader::{LAYOUT, budget_of, month_number, refusal};
use super::sample::{Home, NEW, TODAY, report_of};
use super::*;
use crate::dates;
use crate::property_categories::folded;
use crate::excel_import::budget::{AccountAmount, AccountRow, Budget, CategoryRow, EntryRow, MonthSheet, PlanRow, RateRow, TransferRow};
use crate::excel_import::plan::{self, Warning};
use crate::excel_import::report::Language;
use crate::excel_import::save;
use std::collections::BTreeMap;

pub(super) const META: &str = "Meta";
const SUMMARY: &str = "Podsumowanie";
pub(super) const JANUARY: &str = "Styczeń";
const FEBRUARY: &str = "Luty";
const MARCH: &str = "Marzec";

#[derive(Clone, Debug)]
pub(super) enum V {
    Text(String),
    Number(f64),
    Date(String),
    Error,
    Blank,
}

pub(super) fn t(text: &str) -> V {
    V::Text(text.into())
}

pub(super) fn n(number: f64) -> V {
    V::Number(number)
}

pub(super) fn d(date: &str) -> V {
    V::Date(date.into())
}

#[derive(Clone)]
pub(super) struct TestTable {
    pub(super) name: String,
    headers: Vec<String>,
    pub(super) rows: Vec<Vec<V>>,
    has_header: bool,
    has_totals: bool,
}

pub(super) fn tbl(name: &str, headers: &[&str], rows: Vec<Vec<V>>) -> TestTable {
    TestTable { name: name.into(), headers: headers.iter().map(|header| header.to_string()).collect(), rows, has_header: true, has_totals: false }
}

impl TestTable {
    fn totals(self) -> Self {
        TestTable { has_totals: true, ..self }
    }
}

#[derive(Clone)]
pub(super) struct Book {
    uses_1904_dates: bool,
    pub(super) sheets: Vec<(String, Vec<TestTable>)>,
}

impl Book {
    pub(super) fn sheet(&mut self, name: &str) -> &mut Vec<TestTable> {
        &mut self.sheets.iter_mut().find(|(sheet, _)| sheet == name).unwrap().1
    }

    pub(super) fn table(&mut self, sheet: &str, prefix: &str) -> &mut TestTable {
        self.sheet(sheet).iter_mut().find(|table| table.name.starts_with(prefix)).unwrap()
    }

    pub(super) fn with_month(mut self, name: &str, date: &str) -> Self {
        let index = self.sheets.len();
        self.sheets.push((name.into(), month_tables(index, date)));
        self
    }

    fn parts(&self) -> Parts {
        let sheets: Vec<TestSheet> = self.sheets.iter().map(|(name, tables)| test_sheet(name, tables)).collect();
        let parts = Parts::of(&sheets);
        if self.uses_1904_dates { parts.replacing(builder::WORKBOOK, "<workbookPr/>", r#"<workbookPr date1904="1"/>"#) } else { parts }
    }

    pub(super) fn bytes(&self) -> Vec<u8> {
        self.parts().zip()
    }

    fn workbook(&self) -> Workbook {
        read(&self.parts()).unwrap()
    }

    fn budget(&self) -> Result<Budget, String> {
        budget_of(&self.workbook())
    }
}

fn column_letters(column: usize) -> String {
    let mut letters = String::new();
    let mut number = column + 1;
    while number > 0 {
        letters.insert(0, (b'A' + ((number - 1) % 26) as u8) as char);
        number = (number - 1) / 26;
    }
    letters
}

fn serial(date: &str) -> i64 {
    dates::day_number(date) - dates::day_number("1899-12-30")
}

fn cell_xml(reference: &str, value: &V) -> String {
    match value {
        V::Text(text) => builder::text(reference, text),
        V::Number(number) => builder::number(reference, &number.to_string()),
        V::Date(date) => cell(reference, r#"s="1""#, &format!("<v>{}</v>", serial(date))),
        V::Error => cell(reference, r#"t="e""#, "<v>#VALUE!</v>"),
        V::Blank => String::new(),
    }
}

const FIRST_ROW: u32 = 5;

fn test_sheet(name: &str, tables: &[TestTable]) -> TestSheet {
    let mut rows: BTreeMap<u32, String> = BTreeMap::new();
    let mut definitions = Vec::new();
    let mut first_column = 1;
    for table in tables {
        let width = table.headers.len();
        let mut lines: Vec<Vec<V>> = Vec::new();
        if table.has_header {
            lines.push(table.headers.iter().map(|header| t(header)).collect());
        }
        lines.extend(table.rows.iter().cloned());
        if table.has_totals {
            lines.push(vec![t(SUM_ROW)]);
        }
        let last_row = FIRST_ROW + lines.len().max(1) as u32 - 1;
        for (line, number) in lines.iter().zip(FIRST_ROW..) {
            let cells: String = line
                .iter()
                .take(width)
                .enumerate()
                .map(|(offset, value)| cell_xml(&format!("{}{number}", column_letters(first_column + offset)), value))
                .collect();
            rows.entry(number).or_default().push_str(&cells);
        }
        let reference = format!("{}{FIRST_ROW}:{}{last_row}", column_letters(first_column), column_letters(first_column + width - 1));
        let mut attributes = String::new();
        if !table.has_header {
            attributes += r#"headerRowCount="0" "#;
        }
        if table.has_totals {
            attributes += r#"totalsRowCount="1""#;
        }
        let headers: Vec<&str> = table.headers.iter().map(String::as_str).collect();
        definitions.push(builder::table(&table.name, &reference, &attributes, &headers));
        first_column += width + 1;
    }
    let rows: String = rows.into_iter().map(|(number, cells)| row(number, &cells)).collect();
    TestSheet::new(name, &rows, &definitions)
}

fn month_tables(index: usize, date: &str) -> Vec<TestTable> {
    let account_headers = ["Nazwa", "BO", "BO - PLN", "BZ", "BZ - PLN", "Kwota"];
    let plan_headers = ["Kategoria", "Plan", "Real", "Offset"];
    vec![
        tbl(&format!("{TRANSFERS}_{index}1"), &["Opis", "Typ", "Data", "Skąd", "Dokąd", "Kwota", "Kurs", "Kwota - dokąd"], vec![vec![
            t("Move"),
            t("Type"),
            d(date),
            t("Account A"),
            t("Account E"),
            n(45.0),
            n(0.25),
            n(10.0),
        ]]),
        tbl(&format!("{CLOSING_BALANCES}month{index}2"), &account_headers, vec![
            vec![t("Account A"), n(1.0), n(1.0), n(1355.0), n(1.0), n(1.0)],
            vec![t("Account E"), n(2.0), n(2.0), n(110.0), n(2.0), n(2.0)],
        ])
        .totals(),
        tbl(&format!("{EXPENSES}_{index}3"), &["Opis", "Kategoria", "Data", "Skąd", "Kwota", "Kwota - PLN"], vec![
            vec![t("Shop"), t("Expense A"), d(date), t("Account A"), n(100.0), n(1.0)],
            vec![V::Blank],
        ]),
        tbl(&format!("{INCOME}_{index}4"), &["Opis", "Kategoria", "Data", "Dokąd", "Kwota", "Kwota - PLN"], vec![vec![
            t("Salary"),
            t("Income A"),
            d(date),
            t("Account A"),
            n(500.0),
            n(1.0),
        ]]),
        tbl(&format!("{EXPENSE_PLANS}month{PLANS_SUFFIX}{index}5"), &plan_headers, vec![
            vec![t("Expense A"), n(300.0), n(1.0), n(1.0)],
            vec![t(SUM_ROW), n(300.0), n(1.0), n(1.0)],
        ]),
        tbl(&format!("{INCOME_PLANS}month{PLANS_SUFFIX}{index}6"), &plan_headers, vec![vec![t("Income A"), n(600.0), n(1.0), n(1.0)]])
            .totals(),
    ]
}

pub(super) fn lists() -> Book {
    let meta = vec![
        tbl(INCOME_CATEGORIES, &[" Przychody"], vec![vec![t("Income A")]]),
        tbl(ACCOUNTS, &["Nazwa", "Typ", "Waluta", "Uwagi"], vec![
            vec![t("Account A"), t("Gotówka"), t("PLN"), t("Note A")],
            vec![t("Account E"), t("Konto"), t("EUR"), V::Blank],
        ]),
        tbl(RATES, &["Waluta", "Kurs"], vec![vec![t("PLN"), n(1.0)], vec![t("EUR"), n(4.5)]]),
        tbl("transfer", &["Transfer"], vec![vec![t("Type")]]),
        tbl(EXPENSE_CATEGORIES, &["Wydatki"], vec![vec![t("Expense A")]]),
    ];
    let summary = vec![
        tbl("Przychody_podsumowanie", &["Kategoria", "Avg miesiąc", "Rok"], vec![vec![t("Income A")]]).totals(),
        tbl(OPENING_BALANCES, &["Nazwa", "BO", "BO - PLN", "BZ"], vec![
            vec![t("Account A"), n(1000.0), n(1.0), n(1.0)],
            vec![t("Account E"), n(100.0), n(1.0), n(1.0)],
        ])
        .totals(),
        tbl("wydatki_podsumowanie", &["Kategoria", "Avg miesiąc", "Rok"], vec![vec![t("Expense A")]]).totals(),
    ];
    Book {
        uses_1904_dates: false,
        sheets: vec![("Dokumentacja".into(), vec![]), (META.into(), meta), (SUMMARY.into(), summary)],
    }
}

pub(super) fn book() -> Book {
    lists().with_month(JANUARY, "2026-01-10")
}

fn months(budget: &Budget) -> Vec<(&str, Option<&str>)> {
    budget.sheets.iter().map(|sheet| (sheet.name.as_str(), sheet.month.as_deref())).collect()
}

fn layout_error(what: &str, sheet: &str) -> String {
    format!("excel_layout|{what}|{sheet}")
}

fn word(text: &str) -> Cell {
    Cell::Text(text.into())
}

fn num(number: f64) -> Cell {
    Cell::Number(number)
}

fn day(date: &str) -> Cell {
    Cell::Date(date.into())
}

#[test]
fn the_lists_come_from_their_tables_with_sheet_names_and_excel_rows() {
    let budget = book().budget().unwrap();
    let account = |number, name: &str, account_type: &str, currency: &str, notes: Cell| AccountRow {
        number,
        name: word(name),
        account_type: word(account_type),
        currency: word(currency),
        notes,
    };
    assert_eq!(budget.accounts.sheet, META);
    assert_eq!(budget.accounts.rows, [
        account(6, "Account A", "Gotówka", "PLN", word("Note A")),
        account(7, "Account E", "Konto", "EUR", Cell::Empty)
    ]);
    assert_eq!(budget.income_categories.sheet, META);
    assert_eq!(budget.income_categories.rows, [CategoryRow { number: 6, name: word("Income A") }]);
    assert_eq!(budget.expense_categories.sheet, META);
    assert_eq!(budget.expense_categories.rows, [CategoryRow { number: 6, name: word("Expense A") }]);
    assert_eq!(budget.rates.sheet, META);
    assert_eq!(budget.rates.rows, [
        RateRow { number: 6, currency: word("PLN"), rate: num(1.0) },
        RateRow { number: 7, currency: word("EUR"), rate: num(4.5) }
    ]);
    assert_eq!(budget.opening_balances.sheet, SUMMARY);
    assert_eq!(budget.opening_balances.rows, [
        AccountAmount { number: 6, account: word("Account A"), amount: num(1000.0) },
        AccountAmount { number: 7, account: word("Account E"), amount: num(100.0) }
    ]);
    assert_eq!(budget.ignored_sheets, ["Dokumentacja"]);
    assert!(!budget.uses_1904_dates);
}

#[test]
fn a_month_sheet_fills_every_register_from_its_own_columns() {
    let budget = book().budget().unwrap();
    let date = "2026-01-10";
    assert_eq!(budget.sheets, [MonthSheet {
        name: JANUARY.into(),
        month: Some("2026-01".into()),
        income: vec![EntryRow {
            number: 6,
            description: word("Salary"),
            category: word("Income A"),
            date: day(date),
            account: word("Account A"),
            amount: num(500.0)
        }],
        expenses: vec![
            EntryRow {
                number: 6,
                description: word("Shop"),
                category: word("Expense A"),
                date: day(date),
                account: word("Account A"),
                amount: num(100.0)
            },
            EntryRow {
                number: 7,
                description: Cell::Empty,
                category: Cell::Empty,
                date: Cell::Empty,
                account: Cell::Empty,
                amount: Cell::Empty
            },
        ],
        transfers: vec![TransferRow {
            number: 6,
            description: word("Move"),
            date: day(date),
            from: word("Account A"),
            to: word("Account E"),
            amount: num(45.0),
            amount_to: num(10.0)
        }],
        income_plans: vec![PlanRow { number: 6, category: word("Income A"), amount: num(600.0) }],
        expense_plans: vec![PlanRow { number: 6, category: word("Expense A"), amount: num(300.0) }],
        closing_balances: vec![
            AccountAmount { number: 6, account: word("Account A"), amount: num(1355.0) },
            AccountAmount { number: 7, account: word("Account E"), amount: num(110.0) },
        ],
    }]);
    assert_eq!(budget.months_year.as_deref(), Some("2026"));
}

#[test]
fn a_sum_row_is_left_out_only_at_the_end_of_a_plan_table() {
    let mut file = book();
    file.table(JANUARY, INCOME_PLANS).rows.insert(0, vec![t(" suma "), n(5.0)]);
    let budget = file.budget().unwrap();
    let sheet = &budget.sheets[0];
    assert_eq!(sheet.income_plans.iter().map(|row| row.number).collect::<Vec<_>>(), [6, 7]);
    assert_eq!(sheet.expense_plans.iter().map(|row| row.number).collect::<Vec<_>>(), [6]);
}

#[test]
fn a_sum_label_in_a_register_table_is_an_ordinary_row() {
    let mut file = book();
    file.table(JANUARY, EXPENSES).rows.push(vec![t("Lunch"), t(SUM_ROW), d("2026-01-12"), t("Account A"), n(7.0)]);
    let budget = file.budget().unwrap();
    let last = budget.sheets[0].expenses.last().unwrap();
    assert_eq!((last.number, &last.category), (8, &word(SUM_ROW)));
    let plan = plan::make(&budget, TODAY).unwrap();
    let lunch = plan.transactions.iter().find(|transaction| transaction.description == "Lunch").unwrap();
    let plan::Details::Entry { category, .. } = lunch.movement.details else { panic!("not an entry") };
    assert_eq!(plan.categories[category].name, SUM_ROW);
}

#[test]
fn the_last_plan_row_with_the_sum_label_is_skipped_even_with_a_number() {
    let file = book();
    let plan_table = file.sheets.iter().find(|(name, _)| name == JANUARY).unwrap().1.iter().find(|table| table.name.starts_with(EXPENSE_PLANS) && table.name.contains(PLANS_SUFFIX)).unwrap();
    assert!(matches!(&plan_table.rows.last().unwrap()[..2], [V::Text(label), V::Number(_)] if label == SUM_ROW));
    let budget = file.budget().unwrap();
    let plan = plan::make(&budget, TODAY).unwrap();
    let planned: Vec<(&str, i64)> = plan.budgets.iter().map(|budget| (plan.categories[budget.category].name.as_str(), budget.planned)).collect();
    assert_eq!(planned, [("Income A", 60_000), ("Expense A", 30_000)]);
    assert!(!plan.categories.iter().any(|category| folded(&category.name) == folded(SUM_ROW)));
    assert!(plan.skipped.is_empty());
    assert!(!plan.warnings.iter().any(|warning| matches!(warning, Warning::PlanNotNumber { .. } | Warning::CreatedCategory { .. })));
}

#[test]
fn a_file_without_any_month_sheet_is_not_a_budget() {
    assert_eq!(lists().budget(), Err(NOT_BUDGET.to_string()));
    let mut other = lists();
    other.sheets.push(("Projects".into(), vec![tbl("projects", &["Opis"], vec![vec![t("A")]])]));
    assert_eq!(other.budget(), Err(NOT_BUDGET.to_string()));
}

#[test]
fn every_missing_list_is_refused_with_its_name() {
    for (sheet, name) in [
        (META, ACCOUNTS),
        (META, INCOME_CATEGORIES),
        (META, EXPENSE_CATEGORIES),
        (META, RATES),
        (SUMMARY, OPENING_BALANCES),
    ] {
        let mut file = book();
        file.sheet(sheet).retain(|table| table.name != name);
        assert_eq!(file.budget(), Err(layout_error(name, "")), "{name}");
    }
}

#[test]
fn a_repeated_list_is_refused_with_the_sheet_of_its_second_table() {
    let mut file = book();
    file.sheets.push(("Other".into(), vec![tbl(&RATES.to_uppercase(), &["Waluta", "Kurs"], vec![])]));
    assert_eq!(file.budget(), Err(layout_error(RATES, "Other")));
}

#[test]
fn a_month_sheet_needs_every_kind_of_table_once() {
    for prefix in [INCOME, EXPENSES, TRANSFERS, CLOSING_BALANCES, INCOME_PLANS, EXPENSE_PLANS] {
        let mut file = book();
        let table_prefix = match prefix {
            INCOME_PLANS | EXPENSE_PLANS => format!("{prefix}month"),
            _ => prefix.to_string(),
        };
        let missing = file.table(JANUARY, &table_prefix).name.clone();
        file.sheet(JANUARY).retain(|table| table.name != missing);
        let label = match prefix {
            INCOME_PLANS | EXPENSE_PLANS => format!("{prefix}*{PLANS_SUFFIX}"),
            _ => prefix.to_string(),
        };
        assert_eq!(file.budget(), Err(layout_error(&label, JANUARY)), "{prefix}");
    }
    let mut file = book();
    let mut copy = file.table(JANUARY, INCOME).clone();
    copy.name = format!("{INCOME}_copy");
    file.sheet(JANUARY).push(copy);
    assert_eq!(file.budget(), Err(layout_error(INCOME, JANUARY)));
    let mut file = book();
    file.sheets.push(("Lone".into(), vec![tbl(&format!("{TRANSFERS}_9"), &TRANSFER_HEADERS, vec![])]));
    assert_eq!(file.budget(), Err(layout_error(INCOME, "Lone")));
}

#[test]
fn a_missing_or_repeated_header_is_refused_with_its_table() {
    let mut file = book();
    file.table(JANUARY, INCOME).headers[4] = "Kwota PLN".into();
    let name = file.table(JANUARY, INCOME).name.clone();
    assert_eq!(file.budget(), Err(layout_error(&format!("{name}.Kwota"), JANUARY)));

    let mut file = book();
    file.table(JANUARY, TRANSFERS).headers[1] = "Opis".into();
    let name = file.table(JANUARY, TRANSFERS).name.clone();
    assert_eq!(file.budget(), Err(layout_error(&format!("{name}.Opis"), JANUARY)));

    let mut file = book();
    file.table(META, ACCOUNTS).headers[2] = "Currency".into();
    assert_eq!(file.budget(), Err(layout_error(&format!("{ACCOUNTS}.Waluta"), META)));

    let mut file = book();
    file.table(SUMMARY, OPENING_BALANCES).headers[1] = "bo".into();
    assert_eq!(file.budget(), Err(layout_error(&format!("{OPENING_BALANCES}.BO"), SUMMARY)));
}

#[test]
fn headers_are_found_by_name_with_spaces_around_them_and_extra_columns_are_ignored() {
    let mut file = book();
    let expenses = file.table(JANUARY, EXPENSES);
    expenses.headers = ["Kwota", " Data ", "Osoba", "Opis", "Kategoria", "Extra", "Skąd "].map(String::from).to_vec();
    expenses.rows = vec![vec![n(100.0), d("2026-01-10"), t("Person"), t("Shop"), t("Expense A"), t("x"), t("Account A")]];
    let budget = file.budget().unwrap();
    assert_eq!(budget.sheets[0].expenses, [EntryRow {
        number: 6,
        description: word("Shop"),
        category: word("Expense A"),
        date: day("2026-01-10"),
        account: word("Account A"),
        amount: num(100.0)
    }]);
    assert_eq!(budget.income_categories.rows.len(), 1);
}

#[test]
fn a_table_without_a_header_row_is_refused() {
    let mut file = book();
    file.table(JANUARY, CLOSING_BALANCES).has_header = false;
    let name = file.table(JANUARY, CLOSING_BALANCES).name.clone();
    assert_eq!(file.budget(), Err(layout_error(&name, JANUARY)));

    let mut file = book();
    file.table(META, EXPENSE_CATEGORIES).has_header = false;
    assert_eq!(file.budget(), Err(layout_error(EXPENSE_CATEGORIES, META)));
}

#[test]
fn ignored_tables_and_sheets_need_no_headers() {
    let mut file = book();
    file.table(META, "transfer").has_header = false;
    file.sheets.push(("Projects".into(), vec![TestTable { has_header: false, ..tbl("projects", &["Opis"], vec![]) }]));
    assert_eq!(file.budget().unwrap().ignored_sheets, ["Dokumentacja", "Projects"]);
}

#[test]
fn the_month_comes_from_the_folded_sheet_name_or_is_unknown() {
    let file = lists()
        .with_month(" styczen ", "2026-01-10")
        .with_month("LUTY", "2026-02-10")
        .with_month("Luty (2)", "2026-02-11")
        .with_month("Styczeń 2026", "2026-01-12")
        .with_month("Pazdziernik", "2026-10-01")
        .with_month("Month", "2026-03-01");
    let budget = file.budget().unwrap();
    assert_eq!(months(&budget), [
        (" styczen ", Some("2026-01")),
        ("LUTY", Some("2026-02")),
        ("Luty (2)", None),
        ("Styczeń 2026", None),
        ("Pazdziernik", Some("2026-10")),
        ("Month", None),
    ]);
    let plan = plan::make(&budget, TODAY).unwrap();
    let unknown: Vec<&str> = plan
        .warnings
        .iter()
        .filter_map(|warning| match warning {
            Warning::UnknownMonth(sheet) => Some(sheet.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(unknown, ["Luty (2)", "Styczeń 2026", "Month"]);
}

#[test]
fn every_polish_month_name_is_known_with_or_without_polish_letters() {
    let plain = [
        "styczen",
        "luty",
        "marzec",
        "kwiecien",
        "maj",
        "czerwiec",
        "lipiec",
        "sierpien",
        "wrzesien",
        "pazdziernik",
        "listopad",
        "grudzien",
    ];
    for (index, (name, plain)) in MONTHS.iter().zip(plain).enumerate() {
        assert_eq!(month_number(name), Some(index + 1));
        assert_eq!(month_number(&format!(" {} ", name.to_uppercase())), Some(index + 1));
        assert_eq!(month_number(plain), Some(index + 1));
    }
    assert_eq!(month_number(TEMPLATE_SHEET), None);
}

#[test]
fn two_sheets_for_the_same_month_are_both_read() {
    let budget = lists().with_month(FEBRUARY, "2026-02-01").with_month(" luty", "2026-02-02").budget().unwrap();
    assert_eq!(months(&budget), [(FEBRUARY, Some("2026-02")), (" luty", Some("2026-02"))]);
    let plan = plan::make(&budget, TODAY).unwrap();
    assert_eq!(plan.repeated_months.len(), 1);
    assert_eq!(plan.repeated_months[0].sheets, [FEBRUARY, " luty"]);
}

#[test]
fn sheets_can_be_in_any_order_and_between_the_lists() {
    let mut file = lists().with_month(MARCH, "2026-03-05").with_month(JANUARY, "2026-01-05");
    let february = file.sheets.len();
    file.sheets.insert(0, (FEBRUARY.into(), month_tables(february, "2026-02-05")));
    file.sheets.push(("Notes".into(), vec![]));
    let budget = file.budget().unwrap();
    assert_eq!(months(&budget), [(FEBRUARY, Some("2026-02")), (MARCH, Some("2026-03")), (JANUARY, Some("2026-01"))]);
    assert_eq!(budget.ignored_sheets, ["Dokumentacja", "Notes"]);
    let plan = plan::make(&budget, TODAY).unwrap();
    assert_eq!(plan.months, 3);
    assert_eq!(plan.opening_date, "2026-01-01");
}

fn set_dates(file: &mut Book, sheet: &str, dates: &[&str]) {
    file.table(sheet, INCOME).rows = dates.iter().map(|date| vec![t("Row"), t("Income A"), d(date), t("Account A"), n(1.0)]).collect();
    file.table(sheet, EXPENSES).rows = vec![];
    file.table(sheet, TRANSFERS).rows = vec![];
}

#[test]
fn the_year_is_the_most_common_year_of_the_row_dates() {
    let mut file = lists().with_month(JANUARY, "2026-01-01").with_month(FEBRUARY, "2026-02-01");
    set_dates(&mut file, JANUARY, &["2025-01-02", "2025-01-03", "1999-01-01", "1999-01-02", "1999-01-03"]);
    set_dates(&mut file, FEBRUARY, &["2024-02-01", "2024-02-03"]);
    file.table(FEBRUARY, TRANSFERS).rows = vec![vec![t("Move"), t("Type"), d("2024-02-02")]];
    let budget = file.budget().unwrap();
    assert_eq!(months(&budget), [(JANUARY, Some("2024-01")), (FEBRUARY, Some("2024-02"))]);
    assert_eq!(budget.months_year.as_deref(), Some("2024"));
}

#[test]
fn a_tie_between_years_gives_the_later_year() {
    let mut file = lists().with_month(FEBRUARY, "2026-02-01").with_month(JANUARY, "2026-01-01");
    set_dates(&mut file, FEBRUARY, &["2027-02-01"]);
    set_dates(&mut file, JANUARY, &["2025-01-01"]);
    assert_eq!(months(&file.budget().unwrap()), [(FEBRUARY, Some("2027-02")), (JANUARY, Some("2027-01"))]);
}

#[test]
fn a_sheet_without_dates_gets_the_year_of_the_other_sheets() {
    let mut file = lists().with_month(JANUARY, "2026-01-01").with_month(MARCH, "2026-03-01");
    set_dates(&mut file, MARCH, &[]);
    assert_eq!(months(&file.budget().unwrap()), [(JANUARY, Some("2026-01")), (MARCH, Some("2026-03"))]);
}

#[test]
fn without_dates_from_2000_on_every_month_is_unknown() {
    let mut file = lists().with_month(JANUARY, "2026-01-01").with_month(FEBRUARY, "2026-02-01");
    set_dates(&mut file, JANUARY, &["1999-12-31"]);
    set_dates(&mut file, FEBRUARY, &[]);
    file.table(JANUARY, INCOME).rows.push(vec![t("Row"), t("Income A"), t("not a date"), t("Account A"), n(1.0)]);
    let budget = file.budget().unwrap();
    assert_eq!(months(&budget), [(JANUARY, None), (FEBRUARY, None)]);
    assert_eq!(budget.months_year, None);
    let plan = plan::make(&budget, TODAY).unwrap();
    assert!(!plan.warnings.iter().any(|warning| matches!(warning, Warning::MonthsYear(_))));
}

#[test]
fn plain_numbers_as_dates_use_the_date_system_of_the_file() {
    let mut file = lists().with_month(JANUARY, "2026-01-01");
    file.uses_1904_dates = true;
    let in_1904_system = (serial("2026-01-15") - serial("1904-01-01")) as f64;
    file.table(JANUARY, INCOME).rows = vec![vec![t("Row"), t("Income A"), n(in_1904_system), t("Account A"), n(1.0)]];
    file.table(JANUARY, EXPENSES).rows = vec![];
    file.table(JANUARY, TRANSFERS).rows = vec![];
    let budget = file.budget().unwrap();
    assert!(budget.uses_1904_dates);
    assert_eq!(months(&budget), [(JANUARY, Some("2026-01"))]);
}

#[test]
fn the_year_used_is_a_warning_in_both_languages() {
    let budget = book().budget().unwrap();
    let plan = plan::make(&budget, TODAY).unwrap();
    assert_eq!(plan.warnings.first(), Some(&Warning::MonthsYear("2026".into())));
    let home = Home::new("reader-year");
    for (language, line) in [
        (Language::Polish, "- Rok miesięcy z nazw arkuszy ustalono na podstawie dat w wierszach: 2026"),
        (Language::English, "- The year of the months in the sheet names was taken from the row dates: 2026"),
    ] {
        let new = save::NewProfile { language, ..NEW };
        let profile = save::import(&home.base, &plan, &new, TODAY, |_| Ok(None), |_, _| {}).unwrap();
        let report = report_of(&home.open(&profile));
        let warnings = report.split("\n\n").find(|section| section.starts_with("3. ")).unwrap();
        assert_eq!(warnings.lines().nth(1), Some(line), "{warnings}");
    }
}

#[test]
fn a_template_like_month_sheet_with_error_cells_stops_nothing() {
    let mut file = book();
    let mut template = month_tables(9, "2026-01-01");
    for table in &mut template {
        let width = table.headers.len();
        table.rows = if table.name.starts_with(CLOSING_BALANCES) {
            vec![vec![V::Blank, V::Error, V::Blank, V::Error, V::Blank, n(0.0)]; 3]
        } else if table.name.starts_with(TRANSFERS) {
            vec![vec![V::Blank, V::Blank, V::Blank, V::Blank, V::Blank, V::Blank, t("-"), n(0.0)]; 3]
        } else {
            vec![vec![V::Blank; width]; 3]
        };
    }
    template.push(tbl("Table90", &["Miesiąc", "BZ"], vec![vec![t("x"), V::Error]]));
    file.sheets.push((TEMPLATE_SHEET.into(), template));
    let budget = file.budget().unwrap();
    assert_eq!(months(&budget), [(JANUARY, Some("2026-01")), (TEMPLATE_SHEET, None)]);
    assert_eq!(budget.sheets[1].closing_balances[0].amount, Cell::Error);
    let plan = plan::make(&budget, TODAY).unwrap();
    assert_eq!(plan.ignored_sheets, ["Dokumentacja", TEMPLATE_SHEET]);
    assert_eq!(plan.months, 1);
    assert!(plan.skipped.is_empty());
    assert!(!plan.warnings.iter().any(|warning| matches!(warning, Warning::UnknownMonth(_))));
}

#[test]
fn refusals_have_the_safe_shape_of_errors_with_a_place() {
    assert_eq!(refusal("a|b", "Sheet\nwith | bar"), "excel_layout|a|b|Sheet with | bar");
    assert_eq!(LAYOUT, "excel_layout");
}
