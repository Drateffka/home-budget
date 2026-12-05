use super::sample::*;
use super::*;
use crate::excel_import::budget::{AccountAmount, AccountRow, Budget, EntryRow, MonthSheet, PlanRow, RateRow, TransferRow};
use crate::excel_import::fields::MAX_AMOUNT;
use crate::excel_import::plan::{
    self, AmountProblem, BalanceCheck, Details, Kind, Place, Plan, PlannedBudget, Reason, Register, RepeatedMonth, Summary, Warning,
};

const SHEET: &str = "Sheet A";
const MONTH: &str = "2030-01";
const DATE: &str = "2030-01-15";

fn place(row: u32, register: Register) -> Place {
    Place { sheet: SHEET.into(), row, register }
}

fn good() -> EntryRow {
    entry(7, DATE, "Account A", "Expense A", 10.0)
}

fn with_expenses(expenses: Vec<EntryRow>) -> Budget {
    budget(MonthSheet { expenses, ..month_sheet(SHEET, MONTH) })
}

fn with_transfers(transfers: Vec<TransferRow>) -> Budget {
    budget(MonthSheet { transfers, ..month_sheet(SHEET, MONTH) })
}

fn expense_plan(row: EntryRow) -> Plan {
    made(&with_expenses(vec![row]))
}

fn error(change: impl Fn(&mut Budget)) -> Option<String> {
    let mut budget = with_expenses(vec![good()]);
    change(&mut budget);
    plan::make(&budget, TODAY).err()
}

#[test]
fn account_types_come_from_the_first_keyword_without_case_and_diacritics() {
    let mut file = with_expenses(vec![]);
    let types = [
        ("KARTA KREDYTOWA oszczędnościowa", "credit_card", false),
        ("Konto OSZCZĘDNOŚCIOWE gotówka", "savings", false),
        (" GOTÓWKA inwestycje", "cash", false),
        ("gotowka", "cash", false),
        ("Konto Inwestycyjne", "investment", false),
        ("karta", "current", true),
        ("inny typ", "current", true),
        ("Nieznany", "current", true),
        (" ", "current", true),
    ];
    file.accounts.rows = types.iter().enumerate().map(|(index, (file_type, ..))| account(&format!("Account {index}"), file_type, "PLN")).collect();
    file.accounts.rows.push(AccountRow { account_type: Cell::Error, ..account("Broken", "", "PLN") });
    let plan = made(&file);
    let expected: Vec<&str> = types.iter().map(|(_, expected, _)| *expected).chain(["current"]).collect();
    assert_eq!(plan.accounts.iter().map(|account| account.account_type).collect::<Vec<_>>(), expected);
    let guessed: Vec<String> = plan
        .warnings
        .iter()
        .filter_map(|warning| if let Warning::GuessedType { account, .. } = warning { Some(account.clone()) } else { None })
        .collect();
    assert_eq!(guessed, ["Account 5", "Account 6", "Account 7", "Account 8", "Broken"]);
}

#[test]
fn accounts_keep_their_trimmed_names_notes_order_and_opening_balances() {
    let mut file = with_expenses(vec![entry(3, DATE, " ACCOUNT ż ", "Expense A", 1.0)]);
    file.accounts.rows = ["Account Ż ", "Two", "Three", "Four", "Five", "Six"].map(|name| account(name, "gotówka", "pln ")).into();
    file.accounts.rows[0].notes = word(" A note ");
    file.accounts.rows[1].notes = Cell::Error;
    file.accounts.rows[2].name = num(3.0);
    let blank = AccountRow { number: 1, name: Cell::Empty, account_type: word(" "), currency: Cell::Empty, notes: Cell::Empty };
    file.accounts.rows.insert(0, blank);
    file.accounts.rows.push(AccountRow { name: Cell::Empty, ..account("", "gotówka", "PLN") });
    file.accounts.rows.push(AccountRow { name: Cell::Boolean(true), ..account("", "gotówka", "PLN") });
    file.opening_balances.rows = vec![
        account_amount(" account ż", -12.345),
        AccountAmount { number: 2, account: word("Two"), amount: Cell::Empty },
        AccountAmount { number: 3, account: num(3.0), amount: word("100") },
        account_amount("Four", 1.0),
        account_amount("four ", 1.0),
        account_amount("Five", 1e15),
        AccountAmount { number: 8, account: word("Six"), amount: Cell::Error },
        account_amount("Unknown", 5.0),
        account_amount("Unknown too", 0.0),
        AccountAmount { number: 11, account: Cell::Empty, amount: num(7.0) },
        AccountAmount { number: 12, account: Cell::Empty, amount: Cell::Error },
        AccountAmount { number: 13, account: word(" "), amount: num(0.0) },
    ];
    let plan = made(&file);
    let accounts: Vec<_> = plan.accounts.iter().map(|a| (a.name.as_str(), a.notes.as_str(), a.opening_balance, a.currency.as_str())).collect();
    assert_eq!(accounts, [
        ("Account Ż", "A note", -1235, "PLN"),
        ("Two", "", 0, "PLN"),
        ("3", "", 0, "PLN"),
        ("Four", "", 0, "PLN"),
        ("Five", "", 0, "PLN"),
        ("Six", "", 0, "PLN"),
    ]);
    assert_eq!(plan.transactions[0].movement.account, 0);
    let problem = |account: &str, problem| Warning::OpeningBalance { account: account.into(), problem };
    assert_eq!(plan.warnings, [
        problem("Two", AmountProblem::Missing),
        Warning::NotesUnreadable("Two".into()),
        problem("3", AmountProblem::Invalid),
        problem("Four", AmountProblem::Repeated),
        problem("Five", AmountProblem::Invalid),
        problem("Six", AmountProblem::Invalid),
        Warning::AccountWithoutName,
        Warning::AccountWithoutName,
        Warning::UnknownOpeningBalance(account_amount("Unknown", 5.0)),
        Warning::OpeningBalanceWithoutName { sheet: "Lists".into(), row: 11, amount: num(7.0) },
        Warning::OpeningBalanceWithoutName { sheet: "Lists".into(), row: 12, amount: Cell::Error },
    ]);
}

#[test]
fn unclear_accounts_and_currencies_stop_the_import() {
    assert_eq!(error(|_| ()), None);
    assert_eq!(error(|file| file.accounts.rows.clear()).as_deref(), Some(NOT_BUDGET));
    let repeated = error(|file| {
        file.accounts.sheet = "A|B".into();
        file.accounts.rows[0].number = 4;
        file.accounts.rows.insert(0, AccountRow { name: Cell::Empty, number: 3, ..account("", "", "PLN") });
        file.accounts.rows.push(AccountRow { number: 12, currency: Cell::Error, ..account(" account a", "", "EUR") });
    });
    assert_eq!(repeated.as_deref(), Some("excel_repeated_account|4|12|A|B"));
    for currency in [Cell::Empty, word("zł"), word("PLNN"), word("P1N"), num(1.0), Cell::Error] {
        let in_accounts = error(|file| file.accounts.rows[1] = AccountRow { number: 6, currency: currency.clone(), ..account("Account B", "", "") });
        assert_eq!(in_accounts.as_deref(), Some("excel_invalid_currency|6|Lists"), "{currency:?}");
        let in_rates = error(|file| {
            file.rates.sheet = "Rates".into();
            file.rates.rows[0] = RateRow { number: 8, currency: currency.clone(), rate: num(1.0) };
        });
        assert_eq!(in_rates.as_deref(), Some("excel_invalid_currency|8|Rates"), "{currency:?}");
    }
    assert_eq!(error(|file| file.rates.rows.clear()).as_deref(), Some(NO_BASE_CURRENCY));
    for rate in [Cell::Empty, word("1"), num(0.0), num(-1.0), num(1.01), Cell::Boolean(true), Cell::Error] {
        assert_eq!(error(|file| file.rates.rows[0].rate = rate.clone()).as_deref(), Some(NO_BASE_CURRENCY), "{rate:?}");
    }
}

#[test]
fn the_base_currency_is_the_first_one_with_rate_1_and_each_currency_is_used_once() {
    let mut file = with_expenses(vec![]);
    file.accounts.rows = vec![account("Account A", "gotówka", "qqq")];
    file.rates.rows = vec![
        rate("PLN", 0.25),
        RateRow { number: 2, currency: Cell::Empty, rate: word(" ") },
        rate(" eur ", 1.0),
        rate("USD", 1.0),
        rate("PLN", 9.0),
        rate("EUR", 4.0),
        rate("zł", 2.0),
        RateRow { number: 3, currency: word("CHF"), rate: word("4.5") },
        rate("GBP", 999_999_999.9),
        rate("CZK", 1_000_000_000.0),
        rate("SEK", -0.5),
        rate("NOK", 0.0),
    ];
    file.opening_balances.rows = vec![account_amount("Account A", 1.0)];
    let plan = made(&file);
    assert_eq!(plan.base_currency, "EUR");
    assert_eq!(plan.currencies, ["PLN", "EUR", "USD", "CHF", "GBP", "CZK", "SEK", "NOK", "QQQ"]);
    let rates: Vec<_> = plan.file_rates.iter().map(|(code, rate)| (code.as_str(), *rate)).collect();
    assert_eq!(rates, [("GBP", 999_999_999.9), ("PLN", 0.25), ("USD", 1.0)]);
    assert_eq!(plan.warnings, [
        Warning::RepeatedCurrency("PLN".into()),
        Warning::RepeatedCurrency("EUR".into()),
        Warning::CurrencyUnreadable(word("zł")),
        Warning::InvalidRate("CHF".into()),
        Warning::InvalidRate("CZK".into()),
        Warning::InvalidRate("SEK".into()),
        Warning::InvalidRate("NOK".into()),
    ]);
}

#[test]
fn categories_are_matched_within_their_kind_and_missing_ones_are_created_once() {
    let rows = ["HOBBY ", "Nowa", " nowa", "Prąd"];
    let expenses = rows.iter().zip(1..).map(|(category, number)| entry(number, DATE, "Account A", category, 1.0)).collect();
    let mut file = with_expenses(expenses);
    file.sheets[0].income = vec![entry(1, DATE, "Account A", "Hobby", 1.0), entry(2, DATE, "Account A", "NOWA", 1.0)];
    file.sheets[0].expenses.push(entry(9, DATE, "Unknown", "Not created", 1.0));
    file.income_categories.rows = [word(" hobby "), Cell::Empty, word("Unused")].map(category).into();
    file.expense_categories.rows = [word("Hobby"), word("hobby "), Cell::Error, num(5.0)].map(category).into();
    let plan = made(&file);
    let categories: Vec<_> = plan.categories.iter().map(|category| (category.kind, category.name.as_str())).collect();
    assert_eq!(categories, [
        (Kind::Income, "hobby"),
        (Kind::Income, "Unused"),
        (Kind::Expense, "Hobby"),
        (Kind::Expense, "5"),
        (Kind::Income, "NOWA"),
        (Kind::Expense, "Nowa"),
        (Kind::Expense, "Prąd"),
    ]);
    let used: Vec<_> = plan.transactions.iter().map(|t| t.movement.details.clone()).collect();
    let entry = |kind, category| Details::Entry { kind, category };
    assert_eq!(used, [
        entry(Kind::Income, 0),
        entry(Kind::Income, 4),
        entry(Kind::Expense, 2),
        entry(Kind::Expense, 5),
        entry(Kind::Expense, 5),
        entry(Kind::Expense, 6),
    ]);
    let created = |kind, name: &str| Warning::CreatedCategory { kind, name: name.into() };
    assert_eq!(plan.warnings, [
        Warning::RepeatedCategory { kind: Kind::Expense, name: "hobby".into() },
        Warning::CategoryUnreadable(Kind::Expense),
        created(Kind::Income, "NOWA"),
        created(Kind::Expense, "Nowa"),
        created(Kind::Expense, "Prąd"),
    ]);
}

#[test]
fn every_problem_of_a_row_has_its_own_reason_and_the_first_one_is_reported() {
    let bad_values = || [Cell::Error, Cell::Boolean(true), Cell::UnreadableDate];
    let amounts = [
        (Cell::Empty, Reason::AmountMissing),
        (word(" "), Reason::AmountMissing),
        (word("10"), Reason::AmountUnreadable),
        (day(DATE), Reason::AmountUnreadable),
        (num(1e15), Reason::AmountTooLarge),
        (num(-1e300), Reason::AmountTooLarge),
    ];
    let amounts = amounts.into_iter().chain(bad_values().map(|cell| (cell, Reason::AmountUnreadable)));
    let days = [(word("2030-01-15"), Reason::DateUnreadable), (num(60.0), Reason::DateUnreadable), (num(0.0), Reason::DateUnreadable)];
    let too_old = [day("1999-12-31"), day("1900-01-15"), num(15.0), num(36_525.0)].map(|cell| (cell, Reason::DateTooOld));
    let days = too_old.into_iter().chain(days).chain([(Cell::Empty, Reason::DateMissing), (day("2030-02-29"), Reason::DateUnreadable)]);
    let days = days.chain(bad_values().map(|cell| (cell, Reason::DateUnreadable)));
    let accounts = [(word(" "), Reason::AccountMissing), (word("Unknown"), Reason::AccountUnknown), (Cell::Error, Reason::AccountUnreadable)];
    let categories = [(Cell::Empty, Reason::CategoryMissing), (Cell::Boolean(false), Reason::CategoryUnreadable)];

    let assert_reason = |row: &EntryRow, reason| {
        let plan = expense_plan(row.clone());
        assert_eq!((reasons(&plan), plan.transactions.len()), (vec![(7, reason)], 0), "{row:?}");
        let skipped = &plan.skipped[0];
        assert_eq!((&skipped.place, &skipped.description, &skipped.amount), (&place(7, Register::Entries(Kind::Expense)), &row.description, &row.amount));
    };
    let mut broken = good();
    for (category, reason) in categories {
        broken.category = category;
        assert_reason(&broken, reason);
    }
    for (account, reason) in accounts {
        broken.account = account.clone();
        assert_reason(&broken, reason);
        assert_reason(&EntryRow { account, ..good() }, reason);
    }
    for (date, reason) in days {
        broken.date = date.clone();
        assert_reason(&broken, reason);
        assert_reason(&EntryRow { date, ..good() }, reason);
    }
    for (amount, reason) in amounts {
        broken.amount = amount.clone();
        assert_reason(&broken, reason);
        assert_reason(&EntryRow { amount, ..good() }, reason);
    }
}

#[test]
fn income_and_expense_rows_keep_a_negative_or_zero_amount_but_transfers_do_not() {
    let mut sheet = month_sheet(SHEET, MONTH);
    sheet.income = vec![entry(3, DATE, "Account A", "Income A", -12.5), entry(4, DATE, "Account B", "Income A", 0.004)];
    sheet.expenses = vec![entry(5, DATE, "Account A", "Expense A", -0.005), entry(6, DATE, "Account B", "Expense A", 0.0)];
    sheet.transfers = vec![
        transfer(7, DATE, "Account A", "Account B", 0.0, Cell::Empty),
        transfer(8, DATE, "Account A", "Account B", -0.004, Cell::Empty),
        transfer(9, DATE, "Account A", "Account B", -1.0, Cell::Empty),
        transfer(10, DATE, "Account A", "Account E", 10.0, num(0.0)),
    ];
    sheet.expense_plans = vec![plan_row(3, "Expense A", num(-1.0))];
    let plan = made(&budget(sheet));
    let imported: Vec<_> = plan.transactions.iter().map(|t| (t.place.row, t.movement.account, t.movement.amount, t.movement.details.clone())).collect();
    let entry = |kind, category| Details::Entry { kind, category };
    assert_eq!(imported, [
        (3, 0, -1250, entry(Kind::Income, 0)),
        (4, 1, 0, entry(Kind::Income, 0)),
        (5, 0, -1, entry(Kind::Expense, 1)),
        (6, 1, 0, entry(Kind::Expense, 1)),
    ]);
    assert_eq!(reasons(&plan), [(7, Reason::AmountZero), (8, Reason::AmountZero), (9, Reason::AmountNegative), (10, Reason::ToAmount), (3, Reason::AmountNegative)]);
    let summary = plan.summary();
    assert_eq!((summary.income, summary.expenses, summary.transfers, summary.plans), (2, 2, 0, 0));
}

#[test]
fn amounts_are_rounded_like_excel_and_limited() {
    for (number, expected) in [(0.005, 1), (1.005, 101), (0.1 + 0.2, 30), (2.675, 268), (9_999_999_999_999.99, MAX_AMOUNT)] {
        let plan = expense_plan(EntryRow { amount: num(number), ..good() });
        assert_eq!(plan.transactions[0].movement.amount, expected, "{number}");
    }
    let plan = expense_plan(EntryRow { amount: num(10_000_000_000_000.0), ..good() });
    assert_eq!(reasons(&plan), [(7, Reason::AmountTooLarge)]);
}

#[test]
fn descriptions_are_kept_and_unreadable_ones_are_reported() {
    for (description, expected) in [
        (word("  Two\nlines  "), "Two\nlines"),
        (Cell::Empty, ""),
        (num(12.5), "12.5"),
        (day(DATE), DATE),
        (Cell::Error, ""),
        (Cell::Boolean(true), ""),
        (Cell::UnreadableDate, ""),
    ] {
        let is_unreadable = matches!(description, Cell::Error | Cell::Boolean(_) | Cell::UnreadableDate);
        let plan = expense_plan(EntryRow { description, ..good() });
        assert_eq!(plan.transactions[0].description, expected);
        let warnings = if is_unreadable { vec![Warning::DescriptionUnreadable(place(7, Register::Entries(Kind::Expense)))] } else { vec![] };
        assert_eq!(plan.warnings, warnings);
    }
}

#[test]
fn dates_use_the_system_of_the_file_and_plain_numbers_are_read() {
    let dates_of = |cells: &[Cell], uses_1904_dates| {
        let rows = cells.iter().zip(1..).map(|(date, number)| EntryRow { number, date: date.clone(), ..good() }).collect();
        let plan = made(&Budget { uses_1904_dates, ..with_expenses(rows) });
        assert_eq!(plan.transactions.len() + plan.skipped.len(), cells.len());
        let dates: Vec<String> = plan.transactions.iter().map(|transaction| transaction.movement.date.clone()).collect();
        (dates, reasons(&plan))
    };
    let (unreadable, too_old) = (Reason::DateUnreadable, Reason::DateTooOld);
    let cells = [day("2028-02-29"), num(47_498.0), num(47_498.9), num(59.0), num(60.0), num(61.0), num(-1.0), num(2_958_466.0)];
    let (dates, refused) = dates_of(&cells, false);
    assert_eq!(dates, ["2028-02-29", "2030-01-15", "2030-01-15"]);
    assert_eq!(refused, [(4, too_old), (5, unreadable), (6, too_old), (7, unreadable), (8, unreadable)]);
    let (dates, refused) = dates_of(&cells, true);
    assert_eq!(dates, ["2028-02-29", "2034-01-16", "2034-01-16"]);
    assert_eq!(refused, [(4, too_old), (5, too_old), (6, too_old), (7, unreadable), (8, unreadable)]);
    for (uses_1904_dates, first_day) in [(false, 36_526.0), (true, 35_064.0)] {
        let cells = [day("1999-12-31"), day("2000-01-01"), num(first_day - 0.1), num(first_day), num(15.0), day("1900-01-15")];
        let (dates, refused) = dates_of(&cells, uses_1904_dates);
        assert_eq!(dates, ["2000-01-01", "2000-01-01"]);
        assert_eq!(refused, [(1, too_old), (3, too_old), (5, too_old), (6, too_old)]);
    }
}

#[test]
fn unusual_dates_are_imported_and_reported() {
    let rows = ["2030-01-01", "2030-01-31", "2030-02-01", "2029-12-31", "2030-06-30", "2030-07-01", "2031-01-15"];
    let mut file = with_expenses(rows.iter().zip(1..).map(|(date, number)| entry(number, date, "Account A", "Expense A", 1.0)).collect());
    let plan = made(&file);
    assert_eq!(plan.transactions.len(), rows.len());
    let at = |row: u32| (place(row, Register::Entries(Kind::Expense)), rows[row as usize - 1].to_string());
    let outside = |row| {
        let (place, date) = at(row);
        Warning::DateOutsideMonth { place, date }
    };
    let future = |row| {
        let (place, date) = at(row);
        Warning::DateInFuture { place, date }
    };
    let (other_year, date) = at(4);
    let mut expected: Vec<Warning> = (3..=7).map(outside).collect();
    let earlier = Warning::EarlierOpeningDate { place: other_year.clone(), opening_date: "2029-12-01".into() };
    expected.extend([Warning::DateInOtherYear { place: other_year, date }, future(6), future(7), earlier]);
    assert_eq!(plan.warnings, expected);

    for unknown in [None, Some("2030-13".to_string()), Some("January".to_string()), Some("1999-12".to_string())] {
        file.sheets[0].month = unknown;
        let plan = made(&file);
        assert_eq!((&plan.warnings[..3], plan.warnings.len()), (&expected[5..8], 4));
        assert_eq!(plan.warnings[3], Warning::UnknownMonth(SHEET.into()));
        assert_eq!((plan.opening_date.as_str(), plan.balance_check), ("2029-12-01", BalanceCheck::UnknownLastMonth));
    }
    let two_years = ["2029-01-01", "2030-01-01"].map(|date| entry(1, date, "Account A", "Expense A", 1.0));
    let warnings = made(&with_expenses(two_years.into())).warnings;
    assert!(matches!(&warnings[1..], [Warning::DateInOtherYear { date, .. }, Warning::EarlierOpeningDate { .. }] if date == "2029-01-01"));
}

#[test]
fn only_rows_without_any_data_are_left_out_silently() {
    let blank = EntryRow { number: 1, description: word(" "), category: Cell::Empty, date: word(""), account: Cell::Empty, amount: word("\u{a0}\n") };
    let changes: [fn(&mut EntryRow); 7] = [
        |row| row.description = word("x"),
        |row| row.category = num(0.0),
        |row| row.date = Cell::UnreadableDate,
        |row| row.account = Cell::Error,
        |row| row.amount = num(0.0),
        |row| row.amount = Cell::Boolean(false),
        |row| row.description = Cell::Boolean(false),
    ];
    for change in changes {
        let mut row = blank.clone();
        change(&mut row);
        assert_eq!(expense_plan(row).skipped.len(), 1);
    }
    let plan = expense_plan(blank);
    assert_eq!((plan.skipped.len(), plan.transactions.len(), plan.months), (0, 0, 0));
    assert_eq!((plan.ignored_sheets, plan.opening_date.as_str()), (vec![SHEET.to_string()], "2030-06-01"));

    let blank = TransferRow {
        number: 1,
        description: Cell::Empty,
        date: Cell::Empty,
        from: word(" "),
        to: Cell::Empty,
        amount: Cell::Empty,
        amount_to: Cell::Empty,
    };
    let left_out = |amount_to: Cell| made(&with_transfers(vec![TransferRow { amount_to, ..blank.clone() }])).skipped.is_empty();
    assert!(left_out(Cell::Empty) && left_out(word(" ")) && left_out(num(0.0)));
    assert!(!left_out(num(0.001)) && !left_out(word("-")) && !left_out(Cell::Error));
    assert!(!made(&with_transfers(vec![TransferRow { amount: num(0.0), ..blank.clone() }])).skipped.is_empty());
}

#[test]
fn transfers_never_make_up_an_amount() {
    let to_euro = |amount_to| transfer(1, DATE, "Account A", "Account E", 10.0, amount_to);
    let plan = made(&with_transfers(vec![to_euro(num(2.345))]));
    assert_eq!(plan.transactions[0].movement.amount, 1000);
    assert_eq!(plan.transactions[0].movement.details, Details::Transfer { to: 2, amount_to: 235 });
    for amount_to in [Cell::Empty, num(0.0), num(0.004), num(-2.0), num(1e15), word("2"), word("-"), Cell::Error, Cell::Boolean(true), day(DATE)] {
        assert_eq!(reasons(&made(&with_transfers(vec![to_euro(amount_to)]))), [(1, Reason::ToAmount)]);
    }

    let same_currency = |amount_to| transfer(1, DATE, "Account A", " account b", 10.0, amount_to);
    for (amount_to, is_reported) in [
        (Cell::Empty, false),
        (word(" "), false),
        (num(10.0), false),
        (num(10.004), false),
        (num(10.005), true),
        (num(0.0), true),
        (num(-10.0), true),
        (word("-"), true),
        (Cell::Error, true),
        (num(1e300), true),
    ] {
        let plan = made(&with_transfers(vec![same_currency(amount_to.clone())]));
        assert_eq!(plan.transactions[0].movement.details, Details::Transfer { to: 1, amount_to: 1000 });
        let warning = Warning::TransferAmounts { place: place(1, Register::Transfers), amount: 1000, amount_to };
        assert_eq!(plan.warnings, if is_reported { vec![warning] } else { vec![] });
    }
}

#[test]
fn transfer_problems_are_reported_in_a_fixed_order() {
    let mut row = transfer(4, DATE, "Account A", "Account E", 10.0, Cell::Empty);
    let steps: [(fn(&mut TransferRow), Reason); 13] = [
        (|_| (), Reason::ToAmount),
        (|row| row.to = word("account a "), Reason::SameAccount),
        (|row| row.to = word("Unknown"), Reason::ToAccountUnknown),
        (|row| row.to = Cell::Error, Reason::ToAccountUnreadable),
        (|row| row.to = Cell::Empty, Reason::ToAccountMissing),
        (|row| row.from = word("Unknown"), Reason::AccountUnknown),
        (|row| row.from = Cell::Empty, Reason::AccountMissing),
        (|row| row.date = day("1999-12-31"), Reason::DateTooOld),
        (|row| row.date = num(15.0), Reason::DateTooOld),
        (|row| row.date = Cell::Error, Reason::DateUnreadable),
        (|row| row.date = Cell::Empty, Reason::DateMissing),
        (|row| row.amount = num(-1.0), Reason::AmountNegative),
        (|row| row.amount = Cell::Empty, Reason::AmountMissing),
    ];
    for (change, reason) in steps {
        change(&mut row);
        assert_eq!(reasons(&made(&with_transfers(vec![row.clone()]))), [(4, reason)]);
    }
}

#[test]
fn plans_become_budgets_or_are_reported() {
    let mut sheet = month_sheet(SHEET, MONTH);
    sheet.income_plans = vec![plan_row(3, " income a ", num(100.005)), plan_row(4, "New", num(0.0))];
    sheet.expense_plans = vec![
        plan_row(3, "Expense A", num(50.0)),
        plan_row(4, "expense a", num(50.0)),
        plan_row(5, "Expense A", num(-1.0)),
        plan_row(6, "Expense A", num(1e15)),
        PlanRow { number: 7, category: Cell::Empty, amount: num(0.0) },
        PlanRow { number: 8, category: Cell::Error, amount: num(1.0) },
        plan_row(9, "Expense A", word(" ")),
        plan_row(10, "Not created", Cell::Empty),
        plan_row(11, "Not created", word("later")),
        plan_row(12, "Not created", Cell::Error),
        plan_row(13, "Not created", Cell::Boolean(true)),
        plan_row(14, "Not created", day(DATE)),
    ];
    let mut file = budget(sheet);
    let mut other = month_sheet("Sheet B", "2030-02");
    other.expense_plans = vec![plan_row(3, "Expense A", num(60.0))];
    file.sheets.push(other);
    let plan = made(&file);
    let planned = |month: &str, category, planned| PlannedBudget { month: month.into(), category, planned };
    assert_eq!(plan.budgets, [planned(MONTH, 0, 10_001), planned(MONTH, 2, 0), planned(MONTH, 1, 5000), planned("2030-02", 1, 6000)]);
    assert_eq!(reasons(&plan), [
        (4, Reason::PlanRepeated),
        (5, Reason::AmountNegative),
        (6, Reason::AmountTooLarge),
        (7, Reason::CategoryMissing),
        (8, Reason::CategoryUnreadable),
    ]);
    assert_eq!(plan.categories.len(), 3);
    assert_eq!(plan.warnings[0], Warning::CreatedCategory { kind: Kind::Income, name: "New".into() });
    let not_numbers: Vec<u32> =
        plan.warnings[1..].iter().filter_map(|w| if let Warning::PlanNotNumber { place, .. } = w { Some(place.row) } else { None }).collect();
    assert_eq!((not_numbers, plan.warnings.len()), (vec![11, 12, 13, 14], 5));
    assert_eq!((plan.months, plan.opening_date.as_str()), (2, "2030-01-01"));

    file.sheets[0].month = None;
    file.sheets[0].expense_plans.clear();
    let plan = made(&file);
    assert_eq!(reasons(&plan), [(3, Reason::PlanMonthUnknown), (4, Reason::PlanMonthUnknown)]);
    assert_eq!((plan.budgets.len(), plan.months, plan.ignored_sheets.clone()), (1, 1, vec![SHEET.to_string()]));
    assert_eq!(closing_balances(&plan).month, "2030-02");
}

#[test]
fn a_formula_without_a_saved_value_stops_the_import_unless_it_is_a_closing_balance() {
    let mut full = with_expenses(vec![good()]);
    full.sheets[0].income = vec![entry(1, DATE, "Account A", "Income A", 1.0)];
    full.sheets[0].transfers = vec![transfer(2, DATE, "Account A", "Account B", 1.0, Cell::Empty)];
    full.sheets[0].income_plans = vec![plan_row(3, "Income A", num(1.0))];
    full.sheets[0].expense_plans = vec![plan_row(4, "Expense A", num(1.0))];
    full.sheets[0].closing_balances = vec![account_amount("Account A", 1.0)];
    assert!(plan::make(&full, TODAY).is_ok());
    full.accounts.sheet = "Accounts".into();
    full.accounts.rows[0].number = 11;
    full.income_categories.sheet = "Income".into();
    full.income_categories.rows[0].number = 12;
    full.expense_categories.sheet = "Expenses".into();
    full.expense_categories.rows[0].number = 13;
    full.rates.sheet = "Rates".into();
    full.rates.rows[1].number = 14;
    full.opening_balances.sheet = "Balances".into();
    full.opening_balances.rows[0].number = 15;
    let cells: [(fn(&mut Budget) -> &mut Cell, &str); 28] = [
        (|file| &mut file.accounts.rows[0].name, "excel_no_values|11|Accounts"),
        (|file| &mut file.accounts.rows[0].account_type, "excel_no_values|11|Accounts"),
        (|file| &mut file.accounts.rows[0].currency, "excel_no_values|11|Accounts"),
        (|file| &mut file.accounts.rows[0].notes, "excel_no_values|11|Accounts"),
        (|file| &mut file.income_categories.rows[0].name, "excel_no_values|12|Income"),
        (|file| &mut file.expense_categories.rows[0].name, "excel_no_values|13|Expenses"),
        (|file| &mut file.rates.rows[1].currency, "excel_no_values|14|Rates"),
        (|file| &mut file.rates.rows[1].rate, "excel_no_values|14|Rates"),
        (|file| &mut file.opening_balances.rows[0].account, "excel_no_values|15|Balances"),
        (|file| &mut file.opening_balances.rows[0].amount, "excel_no_values|15|Balances"),
        (|file| &mut file.sheets[0].income[0].amount, "excel_no_values|1|Sheet A"),
        (|file| &mut file.sheets[0].expenses[0].description, "excel_no_values|7|Sheet A"),
        (|file| &mut file.sheets[0].expenses[0].category, "excel_no_values|7|Sheet A"),
        (|file| &mut file.sheets[0].expenses[0].date, "excel_no_values|7|Sheet A"),
        (|file| &mut file.sheets[0].expenses[0].account, "excel_no_values|7|Sheet A"),
        (|file| &mut file.sheets[0].expenses[0].amount, "excel_no_values|7|Sheet A"),
        (|file| &mut file.sheets[0].transfers[0].description, "excel_no_values|2|Sheet A"),
        (|file| &mut file.sheets[0].transfers[0].date, "excel_no_values|2|Sheet A"),
        (|file| &mut file.sheets[0].transfers[0].from, "excel_no_values|2|Sheet A"),
        (|file| &mut file.sheets[0].transfers[0].to, "excel_no_values|2|Sheet A"),
        (|file| &mut file.sheets[0].transfers[0].amount, "excel_no_values|2|Sheet A"),
        (|file| &mut file.sheets[0].transfers[0].amount_to, "excel_no_values|2|Sheet A"),
        (|file| &mut file.sheets[0].income_plans[0].category, "excel_no_values|3|Sheet A"),
        (|file| &mut file.sheets[0].income_plans[0].amount, "excel_no_values|3|Sheet A"),
        (|file| &mut file.sheets[0].expense_plans[0].category, "excel_no_values|4|Sheet A"),
        (|file| &mut file.sheets[0].expense_plans[0].amount, "excel_no_values|4|Sheet A"),
        (|file| &mut file.sheets[0].income[0].date, "excel_no_values|1|Sheet A"),
        (|file| &mut file.sheets[0].income[0].account, "excel_no_values|1|Sheet A"),
    ];
    for (cell, error) in cells {
        let mut file = full.clone();
        *cell(&mut file) = Cell::FormulaWithoutValue;
        assert_eq!(plan::make(&file, TODAY), Err(error.to_string()));
    }
    let in_order = [0, 4, 5, 6, 8, 10, 11, 16, 22, 24].map(|index| cells[index]);
    let mut file = full.clone();
    for (cell, error) in in_order.into_iter().rev() {
        *cell(&mut file) = Cell::FormulaWithoutValue;
        assert_eq!(plan::make(&file, TODAY), Err(error.to_string()));
    }
    full.sheets[0].closing_balances[0].amount = Cell::FormulaWithoutValue;
    assert_eq!(closing_balances(&made(&full)).balances[0], Err(AmountProblem::NoValue));
}

#[test]
fn the_first_and_the_last_month_come_from_sheets_with_data_in_any_order() {
    let with_row = |name: &str, month: &str, date: &str| MonthSheet {
        expenses: vec![entry(1, date, "Account A", "Expense A", 1.0)],
        closing_balances: vec![account_amount("Account A", 1.0)],
        ..month_sheet(name, month)
    };
    let mut file = budget(with_row("Sheet C", "2030-03", "2030-03-31"));
    let only_skipped = MonthSheet { expenses: vec![entry(1, "2030-04-01", "Unknown", "", 1.0)], ..month_sheet("Sheet D", "2030-04") };
    file.sheets.extend([month_sheet("Sheet E", "2030-05"), only_skipped, with_row("Sheet B", "2030-02", "2030-02-28"), month_sheet("Old", "2029-01")]);
    file.ignored_sheets = vec!["Notes".into()];
    let plan = made(&file);
    assert_eq!(plan.ignored_sheets, ["Notes", "Sheet E", "Old"]);
    assert_eq!((plan.opening_date.as_str(), plan.months), ("2030-02-01", 3));
    let check = closing_balances(&plan);
    assert_eq!((check.sheet.as_str(), check.month.as_str()), ("Sheet D", "2030-04"));
    let expected = Summary { accounts: 3, categories: 2, currencies: 2, months: 3, income: 0, expenses: 2, transfers: 0, plans: 0 };
    assert_eq!(plan.summary(), expected);

    file.sheets.push(with_row("Copy", "2030-04", "2030-01-31"));
    let plan = made(&file);
    assert_eq!((plan.opening_date.as_str(), plan.balance_check), ("2030-01-01", BalanceCheck::RepeatedLastMonth("2030-04".into())));
}

#[test]
fn a_row_from_before_2000_changes_nothing_else() {
    let mut file = with_expenses(vec![good()]);
    let before = made(&file);
    for date in [day("1900-01-15"), num(15.0), day("1999-12-31")] {
        let old = |number| EntryRow { number, date: date.clone(), category: word("Not created"), ..good() };
        file.sheets[0].expenses = vec![old(1), good(), old(2), old(3)];
        file.sheets[0].transfers = vec![TransferRow { date: date.clone(), ..transfer(4, DATE, "Account A", "Account B", 1.0, Cell::Empty) }];
        let after = made(&file);
        assert_eq!(reasons(&after), [1, 2, 3, 4].map(|row| (row, Reason::DateTooOld)));
        assert_eq!(after, Plan { skipped: after.skipped.clone(), ..before.clone() });
    }
}

#[test]
fn a_transaction_that_makes_the_opening_date_earlier_is_reported() {
    let earlier = |file: &Budget| {
        let plan = made(file);
        let found = plan.warnings.into_iter().find(|warning| matches!(warning, Warning::EarlierOpeningDate { .. }));
        (plan.opening_date, found)
    };
    let mut file = with_expenses(vec![entry(1, "2030-01-01", "Account A", "Expense A", 1.0)]);
    assert_eq!(earlier(&file), ("2030-01-01".into(), None));
    file.sheets[0].month = Some("2029-12".into());
    assert_eq!(earlier(&file), ("2029-12-01".into(), None));
    file.sheets[0].expenses.push(entry(2, "2000-01-02", "Account A", "Expense A", 1.0));
    file.sheets[0].expenses.push(entry(3, "2000-01-01", "Account A", "Expense A", 1.0));
    file.sheets[0].transfers = vec![transfer(4, "2000-01-01", "Account A", "Account B", 1.0, Cell::Empty)];
    file.sheets.push(month_sheet("Blank", "2000-01"));
    let cause = place(3, Register::Entries(Kind::Expense));
    let expected = Warning::EarlierOpeningDate { place: cause, opening_date: "2000-01-01".into() };
    assert_eq!(earlier(&file), ("2000-01-01".into(), Some(expected)));
    file.sheets[0].expenses.clear();
    let expected = Warning::EarlierOpeningDate { place: place(4, Register::Transfers), opening_date: "2000-01-01".into() };
    assert_eq!(earlier(&file).1, Some(expected));
    file.sheets[0].month = None;
    assert_eq!(earlier(&file), ("2000-01-01".into(), None));
}

#[test]
fn every_month_with_several_sheets_that_have_data_is_found() {
    let with_row = |name: &str, month: &str| MonthSheet {
        expenses: vec![entry(1, &format!("{month}-01"), "Unknown", "", 1.0)],
        ..month_sheet(name, month)
    };
    let mut file = budget(with_row("C1", "2030-03"));
    file.sheets.extend([with_row("A1", "2030-01"), month_sheet("Blank", "2030-02"), with_row("B1", "2030-02"), with_row("A2", "2030-01")]);
    let repeated = |month: &str, sheets: &[&str]| RepeatedMonth { month: month.into(), sheets: sheets.iter().map(|sheet| sheet.to_string()).collect() };
    let plan = made(&file);
    assert_eq!(plan.repeated_months, [repeated("2030-01", &["A1", "A2"])]);
    assert_eq!((closing_balances(&plan).sheet.as_str(), plan.months), ("C1", 4));

    let plan_only = MonthSheet { expense_plans: vec![plan_row(1, "Expense A", num(1.0))], ..month_sheet("A3", "2030-01") };
    file.sheets.extend([plan_only, with_row("C2", "2030-03")]);
    let expected = [repeated("2030-01", &["A1", "A2", "A3"]), repeated("2030-03", &["C1", "C2"])];
    let plan = made(&file);
    assert_eq!((plan.repeated_months.as_slice(), &plan.balance_check), (expected.as_slice(), &BalanceCheck::RepeatedLastMonth("2030-03".into())));

    file.sheets[0].month = None;
    let plan = made(&file);
    assert_eq!((plan.repeated_months.as_slice(), &plan.balance_check), (&expected[..1], &BalanceCheck::UnknownLastMonth));
}

#[test]
fn opening_balances_without_a_name_are_reported_but_closing_ones_only_with_a_number() {
    let nameless = |amount| AccountAmount { number: 9, account: word(" "), amount };
    for (amount, in_opening, in_closing) in [
        (Cell::Empty, false, false),
        (word(" "), false, false),
        (num(0.0), false, false),
        (num(0.004), false, false),
        (num(5.0), true, true),
        (num(1e300), true, true),
        (word("x"), true, false),
        (Cell::Error, true, false),
        (Cell::Boolean(false), true, false),
        (Cell::UnreadableDate, true, false),
        (day(DATE), true, false),
    ] {
        let mut file = with_expenses(vec![good()]);
        file.opening_balances.sheet = "Balances".into();
        file.opening_balances.rows.push(nameless(amount.clone()));
        let warning = Warning::OpeningBalanceWithoutName { sheet: "Balances".into(), row: 9, amount: amount.clone() };
        assert_eq!(made(&file).warnings, if in_opening { vec![warning] } else { vec![] }, "{amount:?}");

        let mut file = with_expenses(vec![good()]);
        file.sheets[0].closing_balances = vec![nameless(amount.clone())];
        let plan = made(&file);
        assert!(plan.warnings.is_empty());
        assert_eq!(closing_balances(&plan).unknown, if in_closing { vec![nameless(amount)] } else { vec![] });
    }
}

#[test]
fn the_rows_and_the_sheet_of_an_error_are_always_read_back_correctly() {
    for (sheet, shown) in [
        ("Sheet A", "Sheet A"),
        ("A|B", "A|B"),
        ("|5", "|5"),
        ("5|", "5|"),
        ("7|8|9", "7|8|9"),
        ("|", "|"),
        ("", ""),
        (" \n ", ""),
        ("A\r\nB\tC\u{0}D\u{85}E\u{2028}F\u{2029}G\u{202e}H", "A B C D E F G H"),
    ] {
        for rows in [vec![5], vec![5, 1_048_576]] {
            let text = error_at(REPEATED_ACCOUNT, &rows, sheet);
            let mut values = text.splitn(rows.len() + 2, '|');
            assert_eq!(values.next(), Some(REPEATED_ACCOUNT));
            for row in &rows {
                assert_eq!(values.next().unwrap().parse(), Ok(*row), "{text:?}");
            }
            assert_eq!(values.next(), Some(shown), "{text:?}");
            assert_eq!((values.next(), text.lines().count()), (None, 1));
        }
        let mut file = with_expenses(vec![EntryRow { amount: Cell::FormulaWithoutValue, ..good() }]);
        file.sheets[0].name = sheet.into();
        assert_eq!(plan::make(&file, TODAY), Err(format!("excel_no_values|7|{shown}")));
    }
}

#[test]
fn error_texts_never_have_names_or_values_from_the_cells() {
    let secret = "SecretValue";
    let errors = [
        error(|file| file.accounts.rows[0].currency = word(secret)),
        error(|file| file.rates.rows[0].currency = word(secret)),
        error(|file| {
            file.accounts.rows[0].name = word(secret);
            file.accounts.rows[1].name = word(secret);
        }),
        error(|file| {
            file.accounts.rows[0].name = word(secret);
            file.accounts.rows[0].notes = Cell::FormulaWithoutValue;
        }),
        error(|file| file.rates.rows = vec![rate(secret, 2.0)]),
    ];
    for error in errors {
        assert!(!error.unwrap().contains(secret));
    }
}
