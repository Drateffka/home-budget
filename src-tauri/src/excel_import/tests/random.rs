use super::sample::*;
use super::*;
use crate::commands::account_balance;
use crate::excel_import::budget::{Budget, EntryRow, MonthSheet, PlanRow, TransferRow};
use crate::excel_import::plan::{self, Details, Kind, Reason, Register};
use crate::excel_import::save;
use std::collections::BTreeMap;
use std::time::Instant;

const FILES: usize = 300;
const SAVED_FILES: usize = 5;
const ROWS: u32 = 12;
const LARGE_ROWS: u32 = 2_000;

struct Random(u64);

impl Random {
    fn pick<T: Clone>(&mut self, values: &[T]) -> T {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        values[(self.0 >> 33) as usize % values.len()].clone()
    }

    fn value(&mut self, good: &[Cell], bad: &[Cell]) -> Cell {
        if self.pick(&[true, true, true, false]) { self.pick(good) } else { self.pick(bad) }
    }

    fn name(&mut self, names: &[&str]) -> Cell {
        let names: Vec<Cell> = names.iter().map(|name| word(name)).collect();
        self.value(&names, &[Cell::Empty, word(" "), Cell::Error, Cell::Boolean(true), word("Unknown"), num(5.0)])
    }

    fn date(&mut self) -> Cell {
        let good = [day("2030-01-01"), day("2028-02-29"), num(47_498.0), day("2031-12-31")];
        let bad = [Cell::Empty, word("2030-01-01"), day("2030-02-29"), Cell::UnreadableDate, num(60.0), Cell::Error];
        let too_old = [day("1999-12-31"), day("1900-01-15"), num(15.0)];
        self.value(&good, &[bad.as_slice(), &too_old].concat())
    }

    fn amount(&mut self) -> Cell {
        let bad = [Cell::Empty, word(""), word("12"), num(0.0), num(0.001), num(-5.0), num(1e20), Cell::Error, Cell::Boolean(false)];
        self.value(&[num(0.01), num(10.005), num(1234.5)], &bad)
    }

    fn entry(&mut self, number: u32, category: &str) -> EntryRow {
        EntryRow {
            number,
            description: self.name(&["Row", "Other row"]),
            category: self.name(&[category, "New"]),
            date: self.date(),
            account: self.name(&["Account A", "account b", "Account E"]),
            amount: self.amount(),
        }
    }

    fn transfer(&mut self, number: u32) -> TransferRow {
        TransferRow {
            number,
            description: self.name(&["Move"]),
            date: self.date(),
            from: self.name(&["Account A", "Account B", "Account E"]),
            to: self.name(&["Account A", "Account B", "Account E"]),
            amount: self.amount(),
            amount_to: self.amount(),
        }
    }

    fn plan(&mut self, number: u32) -> PlanRow {
        PlanRow { number, category: self.name(&["Expense A", "Income A", "New"]), amount: self.amount() }
    }

    fn sheet(&mut self, name: &str) -> MonthSheet {
        let month = self.pick(&[Some("2030-01"), Some("2030-02"), None]).map(String::from);
        let mut sheet = MonthSheet { name: name.into(), month, ..MonthSheet::default() };
        for number in 1..=ROWS {
            if self.pick(&[true, false]) {
                sheet.income.push(self.entry(number, "Income A"));
                sheet.expenses.push(self.entry(number, "Expense A"));
            } else {
                sheet.transfers.push(self.transfer(number));
            }
            sheet.income_plans.push(self.plan(number));
            sheet.expense_plans.push(self.plan(number));
        }
        let blank = EntryRow { number: ROWS + 1, description: word(" "), category: Cell::Empty, date: Cell::Empty, account: word(""), amount: Cell::Empty };
        sheet.income.push(blank.clone());
        sheet.expenses.push(blank);
        sheet
    }

    fn file(&mut self) -> Budget {
        let mut file = budget(self.sheet("Sheet A"));
        file.sheets.push(self.sheet("Sheet B"));
        file
    }
}

fn has_data(cell: &Cell) -> bool {
    !matches!(cell, Cell::Empty) && *cell != word("") && *cell != word(" ")
}

fn places_with_data(file: &Budget) -> Vec<String> {
    let mut places = Vec::new();
    for sheet in &file.sheets {
        let mut add = |register, number: u32| places.push(format!("{} {register:?} {number}", sheet.name));
        for (kind, rows) in [(Kind::Income, &sheet.income), (Kind::Expense, &sheet.expenses)] {
            for row in rows.iter().filter(|row| row.cells().into_iter().any(has_data)) {
                add(Register::Entries(kind), row.number);
            }
        }
        for row in sheet.transfers.iter() {
            let is_only_zero = row.amount_to == num(0.0) && !row.cells()[..5].iter().any(|cell| has_data(cell));
            if row.cells().into_iter().any(has_data) && !is_only_zero {
                add(Register::Transfers, row.number);
            }
        }
        for (kind, rows) in [(Kind::Income, &sheet.income_plans), (Kind::Expense, &sheet.expense_plans)] {
            for row in rows.iter().filter(|row| has_data(&row.amount)) {
                add(Register::Plans(kind), row.number);
            }
        }
    }
    places.sort();
    places
}

fn large_budget() -> Budget {
    let mut file = budget(MonthSheet::default());
    file.sheets = (1..=12)
        .map(|month| {
            let month = format!("2029-{month:02}");
            let mut sheet = month_sheet(&format!("Sheet {month}"), &month);
            sheet.expense_plans = vec![plan_row(1, "Expense A", num(100.0))];
            for number in 1..=LARGE_ROWS / 12 {
                let date = format!("{month}-{:02}", number % 28 + 1);
                let account = ["Account A", "Account B", "Account E"][number as usize % 3];
                match number % 10 {
                    0 => sheet.income.push(entry(number, &date, account, "Income A", 1000.0)),
                    1 => sheet.transfers.push(transfer(number, &date, account, "Account A", 10.0, num(40.0))),
                    _ => sheet.expenses.push(entry(number, &date, account, "Expense A", 12.34)),
                }
            }
            sheet
        })
        .collect();
    file
}

#[test]
fn every_row_with_data_is_imported_or_listed_exactly_once() {
    let mut random = Random(0x5EED);
    let mut counts = [0, 0, 0, 0];
    for index in 0..FILES {
        let file = random.file();
        let plan = made(&file);
        let imported = plan.transactions.iter().map(|transaction| &transaction.place);
        let not_numbers = plan.warnings.iter().filter_map(|warning| match warning {
            plan::Warning::PlanNotNumber { place, .. } => Some(place),
            _ => None,
        });
        let listed = plan.skipped.iter().map(|skipped| &skipped.place).chain(not_numbers);
        let mut places: Vec<String> = imported.chain(listed).map(|p| format!("{} {:?} {}", p.sheet, p.register, p.row)).collect();
        let mut expected = places_with_data(&file);
        let budgets: Vec<String> = expected.iter().filter(|place| place.contains("Plans") && !places.contains(place)).cloned().collect();
        assert_eq!(budgets.len(), plan.budgets.len());
        places.extend(budgets);
        places.sort();
        assert_eq!(places, expected, "file {index}");
        expected.dedup();
        assert_eq!(places.len(), expected.len());
        assert!(plan.transactions.iter().all(|transaction| transaction.movement.date.as_str() >= "2000-01-01"));
        assert!(plan.opening_date.as_str() >= "2000-01-01");
        let too_old = plan.skipped.iter().filter(|skipped| skipped.reason == Reason::DateTooOld).count();
        let found = [plan.transactions.len(), plan.skipped.len(), plan.budgets.len(), too_old];
        counts = std::array::from_fn(|index| counts[index] + found[index]);

        if index < SAVED_FILES {
            let home = Home::new("random");
            let conn = home.imported(&file, working_days);
            let saved = texts(&conn, "SELECT CAST(COUNT(*) AS TEXT) FROM transactions UNION ALL SELECT CAST(COUNT(*) AS TEXT) FROM budgets");
            assert_eq!(saved, [plan.transactions.len().to_string(), plan.budgets.len().to_string()]);
            let mut balances = BTreeMap::from([(0, 100_000), (1, 0), (2, 0)]);
            for movement in plan.transactions.iter().map(|transaction| &transaction.movement) {
                match movement.details {
                    Details::Entry { kind: Kind::Income, .. } => *balances.get_mut(&movement.account).unwrap() += movement.amount,
                    Details::Entry { kind: Kind::Expense, .. } => *balances.get_mut(&movement.account).unwrap() -= movement.amount,
                    Details::Transfer { to, amount_to } => {
                        *balances.get_mut(&movement.account).unwrap() -= movement.amount;
                        *balances.get_mut(&to).unwrap() += amount_to;
                    }
                }
            }
            for (account, balance) in balances {
                assert_eq!(account_balance(&conn, account as i64 + 1, "9999-12-31").unwrap(), balance);
            }
            assert_app_rates_match(&conn);
            let report = report_of(&conn);
            assert_eq!(report.split("\n\n").nth(2).unwrap().lines().count(), plan.skipped.len().max(1) + 1);
        }
    }
    assert!(counts.iter().all(|count| *count > FILES), "{counts:?}");
}

#[test]
fn a_large_budget_is_saved_completely_and_its_time_is_shown() {
    let home = Home::new("large");
    let file = large_budget();
    let start = Instant::now();
    let plan = made(&file);
    let profile = save::import(&home.base, &plan, &NEW, TODAY, reached(working_days), no_progress).unwrap();
    println!("timing: {} rows to a profile in {:?}", plan.transactions.len() + plan.skipped.len(), start.elapsed());
    let conn = home.open(&profile);
    let expected = file.sheets.iter().map(|sheet| sheet.income.len() + sheet.expenses.len() + sheet.transfers.len()).sum::<usize>();
    assert_eq!(plan.transactions.len() + plan.skipped.len(), expected);
    assert_eq!(texts(&conn, "SELECT CAST(COUNT(*) AS TEXT) FROM transactions"), [plan.transactions.len().to_string()]);
    assert_app_rates_match(&conn);
}

#[test]
fn a_large_workbook_is_read_completely_and_its_time_is_shown() {
    let columns: Vec<String> = (1..=8).map(|number| format!("Column {number}")).collect();
    let columns: Vec<&str> = columns.iter().map(String::as_str).collect();
    let rows_per_sheet = LARGE_ROWS / 12;
    let sheet = |index: usize| {
        let rows: String = (2..=rows_per_sheet + 1)
            .map(|line| {
                let cells = text(&format!("A{line}"), &format!("Text {line}"))
                    + &cell(&format!("B{line}"), r#"s="1""#, "<v>46023</v>")
                    + &cell(&format!("C{line}"), "", "<f>1+1</f><v>2</v>")
                    + &["D", "E", "F", "G", "H"].map(|column| number(&format!("{column}{line}"), "12.34")).concat();
                row(line, &cells)
            })
            .collect();
        let reference = format!("A1:H{}", rows_per_sheet + 1);
        TestSheet::new(&format!("Sheet {index}"), &rows, &[table(&format!("Table{index}"), &reference, "", &columns)])
    };
    let bytes = Parts::of(&(1..=12).map(sheet).collect::<Vec<_>>()).zip();
    let start = Instant::now();
    let workbook = read_workbook(&bytes).unwrap();
    let rows: usize = workbook.sheets.iter().flat_map(|sheet| &sheet.tables).map(|table| table.rows.len()).sum();
    println!("timing: {rows} rows of a workbook read in {:?}", start.elapsed());
    assert_eq!(rows, (rows_per_sheet * 12) as usize);
    assert_eq!(workbook.sheets[11].tables[0].rows[165].cells[1], day("2026-01-01"));
}
