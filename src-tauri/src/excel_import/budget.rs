use super::Cell;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Budget {
    pub uses_1904_dates: bool,
    pub accounts: SheetRows<AccountRow>,
    pub income_categories: SheetRows<CategoryRow>,
    pub expense_categories: SheetRows<CategoryRow>,
    pub rates: SheetRows<RateRow>,
    pub opening_balances: SheetRows<AccountAmount>,
    pub sheets: Vec<MonthSheet>,
    pub ignored_sheets: Vec<String>,
    pub months_year: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SheetRows<T> {
    pub sheet: String,
    pub rows: Vec<T>,
}

impl<T> Default for SheetRows<T> {
    fn default() -> Self {
        SheetRows { sheet: String::new(), rows: Vec::new() }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct AccountRow {
    pub number: u32,
    pub name: Cell,
    pub account_type: Cell,
    pub currency: Cell,
    pub notes: Cell,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CategoryRow {
    pub number: u32,
    pub name: Cell,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RateRow {
    pub number: u32,
    pub currency: Cell,
    pub rate: Cell,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AccountAmount {
    pub number: u32,
    pub account: Cell,
    pub amount: Cell,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MonthSheet {
    pub name: String,
    pub month: Option<String>,
    pub income: Vec<EntryRow>,
    pub expenses: Vec<EntryRow>,
    pub transfers: Vec<TransferRow>,
    pub income_plans: Vec<PlanRow>,
    pub expense_plans: Vec<PlanRow>,
    pub closing_balances: Vec<AccountAmount>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EntryRow {
    pub number: u32,
    pub description: Cell,
    pub category: Cell,
    pub date: Cell,
    pub account: Cell,
    pub amount: Cell,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TransferRow {
    pub number: u32,
    pub description: Cell,
    pub date: Cell,
    pub from: Cell,
    pub to: Cell,
    pub amount: Cell,
    pub amount_to: Cell,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlanRow {
    pub number: u32,
    pub category: Cell,
    pub amount: Cell,
}

impl AccountRow {
    pub fn cells(&self) -> [&Cell; 4] {
        [&self.name, &self.account_type, &self.currency, &self.notes]
    }
}

impl RateRow {
    pub fn cells(&self) -> [&Cell; 2] {
        [&self.currency, &self.rate]
    }
}

impl AccountAmount {
    fn cells(&self) -> [&Cell; 2] {
        [&self.account, &self.amount]
    }
}

impl EntryRow {
    pub fn cells(&self) -> [&Cell; 5] {
        [&self.description, &self.category, &self.date, &self.account, &self.amount]
    }
}

impl TransferRow {
    pub fn cells(&self) -> [&Cell; 6] {
        [&self.description, &self.date, &self.from, &self.to, &self.amount, &self.amount_to]
    }
}

impl PlanRow {
    fn cells(&self) -> [&Cell; 2] {
        [&self.category, &self.amount]
    }
}

impl MonthSheet {
    fn row_without_value(&self) -> Option<(&str, u32)> {
        row_in(&self.name, &self.income, |row| (row.number, row.cells()))
            .or_else(|| row_in(&self.name, &self.expenses, |row| (row.number, row.cells())))
            .or_else(|| row_in(&self.name, &self.transfers, |row| (row.number, row.cells())))
            .or_else(|| row_in(&self.name, &self.income_plans, |row| (row.number, row.cells())))
            .or_else(|| row_in(&self.name, &self.expense_plans, |row| (row.number, row.cells())))
    }
}

impl Budget {
    pub fn row_without_value(&self) -> Option<(&str, u32)> {
        let Budget { accounts, income_categories, expense_categories, rates, opening_balances, .. } = self;
        row_in(&accounts.sheet, &accounts.rows, |row| (row.number, row.cells()))
            .or_else(|| row_in(&income_categories.sheet, &income_categories.rows, |row| (row.number, [&row.name])))
            .or_else(|| row_in(&expense_categories.sheet, &expense_categories.rows, |row| (row.number, [&row.name])))
            .or_else(|| row_in(&rates.sheet, &rates.rows, |row| (row.number, row.cells())))
            .or_else(|| row_in(&opening_balances.sheet, &opening_balances.rows, |row| (row.number, row.cells())))
            .or_else(|| self.sheets.iter().find_map(MonthSheet::row_without_value))
    }
}

fn row_in<'a, T, const CELLS: usize>(
    sheet: &'a str,
    rows: &'a [T],
    read: impl Fn(&'a T) -> (u32, [&'a Cell; CELLS]),
) -> Option<(&'a str, u32)> {
    let mut rows = rows.iter().map(read);
    let (number, _) = rows.find(|(_, cells)| cells.contains(&&Cell::FormulaWithoutValue))?;
    Some((sheet, number))
}
