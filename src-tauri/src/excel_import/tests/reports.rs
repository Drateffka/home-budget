use super::sample::*;
use super::*;
use crate::excel_import::budget::{AccountAmount, Budget, EntryRow, MonthSheet};
use crate::excel_import::fields::single_line;
use crate::excel_import::plan::{AmountProblem, Kind, Place, Plan, Reason, Register, SkippedRow, Warning};
use crate::excel_import::rates::Rates;
use crate::excel_import::report::{self, Language};
use crate::excel_import::save::NewProfile;

const POLISH: &str = "\
Raport importu starego pliku Excel

1. Podsumowanie
- Plik: example.xlsx
- Data importu: 30.06.2030
- Konta: 3
- Kategorie: 3
- Waluty: 2
- Miesiące: 2
- Przychody: 1
- Wydatki: 5
- Przelewy: 2
- Plany w budżecie: 2

2. Nie zaimportowano
- Sheet A, wiersz 7, wydatek | Line break | 0,00 | kwota po zaokrągleniu to 0
- Sheet A, wiersz 7, przelew | Row 7 | 10,00 | przelew na to samo konto

3. Ostrzeżenia
- Sheet B, wiersz 5, wydatek | data spoza miesiąca arkusza: 01.07.2030
- Sheet A, wiersz 6, wydatek | data spoza miesiąca arkusza: 02.02.2030
- Sheet A, wiersz 8, wydatek | data spoza miesiąca arkusza: 15.01.2029
- Sheet B, wiersz 5, wydatek | data w przyszłości: 01.07.2030
- Sheet A, wiersz 8, wydatek | inny rok niż w większości wierszy: 15.01.2029
- Sheet A, wiersz 8, wydatek | przez datę tej transakcji data otwarcia wszystkich kont to: 01.01.2029
- EUR: użyto kursu z pliku (4,5) zamiast kursu NBP. Liczba wierszy: 1, daty: 15.02.2030
- Konto Account B: sprawdź typ. W pliku: inny typ, w aplikacji: konto bieżące
- Dodano kategorię, której nie było na liście (wydatki): New category
- Sheet A, wiersz 5, przelew | różne kwoty w tej samej walucie: użyto kwoty 200,00, a nie kwoty docelowej 250,00
- Sheet A, wiersz 6, plan wydatków | Expense A | pominięto plan, który nie jest liczbą: later
- Konto Account B: saldo otwarcia to 0 (brak kwoty w pliku)

4. Sprawdzenie sald
Salda na dzień 28.02.2030 (arkusz: Sheet B)
- Account B | w aplikacji: 200,00 PLN | w pliku: 12\u{a0}345,00 PLN | różnica: -12\u{a0}145,00 PLN
- Account E | w aplikacji: 180,00 EUR | nie porównano: formuła w pliku nie ma zapisanego wyniku
- Old account | w pliku: 7,00 | konta nie ma na liście kont
Różnice mogą wynikać z pominiętych wierszy, późniejszych dat lub przelewów z różnymi kwotami.

5. Do sprawdzenia
- Pominięte arkusze: Notes
- Pożyczki: konta i kategorie są takie jak w pliku. Sprawdź je.
- Duże zakupy zapisane jako wydatki pozostały wydatkami.
- Przelewy oszczędnościowe i inwestycyjne są zwykłymi przelewami.
- Arkusze z projektami nie zostały zaimportowane.
- Reguły importu z banku: użyj „Zaproponuj reguły z historii” w Ustawieniach, w części Finanse.
";

const ENGLISH: &str = "\
Old Excel file import report

1. Summary
- File: example.xlsx
- Import date: 30/06/2030
- Accounts: 3
- Categories: 3
- Currencies: 2
- Months: 2
- Income: 1
- Expenses: 5
- Transfers: 2
- Budget plans: 2

2. Not imported
- Sheet A, row 7, expense | Line break | 0.00 | the rounded amount is 0
- Sheet A, row 7, transfer | Row 7 | 10.00 | a transfer to the same account

3. Warnings
- Sheet B, row 5, expense | date outside the sheet's month: 01/07/2030
- Sheet A, row 6, expense | date outside the sheet's month: 02/02/2030
- Sheet A, row 8, expense | date outside the sheet's month: 15/01/2029
- Sheet B, row 5, expense | date in the future: 01/07/2030
- Sheet A, row 8, expense | another year than in most rows: 15/01/2029
- Sheet A, row 8, expense | because of this transaction's date, the opening date of all accounts is: 01/01/2029
- EUR: the rate from the file (4.5) was used instead of the NBP rate. Rows: 1, dates: 15/02/2030
- Account Account B: check the type. In the file: inny typ, in the app: current account
- Added a category that wasn't on the list (expenses): New category
- Sheet A, row 5, transfer | different amounts in the same currency: the amount 200.00 was used, not the target amount 250.00
- Sheet A, row 6, expense plan | Expense A | skipped a plan that isn't a number: later
- Account Account B: the opening balance is 0 (no amount in the file)

4. Balance check
Balances on 28/02/2030 (sheet: Sheet B)
- Account B | in the app: 200.00 PLN | in the file: 12,345.00 PLN | difference: -12,145.00 PLN
- Account E | in the app: 180.00 EUR | not compared: the formula in the file has no saved value
- Old account | in the file: 7.00 | the account isn't on the account list
Differences can come from skipped rows, later dates or transfers with different amounts.

5. To check
- Ignored sheets: Notes
- Loans: the accounts and categories are the same as in the file. Check them.
- Large purchases entered as expenses are still expenses.
- Saving and investment transfers are ordinary transfers.
- Project sheets were not imported.
- Bank import rules: use \"Suggest rules from history\" in Settings, under Finances.
";

fn section(report: &str, number: usize) -> String {
    report.split("\n\n").nth(number).unwrap().to_string()
}

fn text_of(plan: &Plan, language: Language) -> String {
    report::text(plan, &Rates::default(), &[], "a.xlsx", TODAY, language).unwrap()
}

fn with_closing(closing: Vec<AccountAmount>) -> Budget {
    budget(MonthSheet {
        expenses: vec![entry(1, "2030-02-28", "Account A", "Expense A", 10.0)],
        closing_balances: closing,
        ..month_sheet("Sheet A", "2030-02")
    })
}

fn balance_section(file: &Budget) -> String {
    let home = Home::new("balance");
    let conn = home.imported(file, no_fetch);
    section(&report_of(&conn), 4)
}

#[test]
fn the_whole_report_is_exact_in_both_languages() {
    for (language, expected) in [(Language::Polish, POLISH), (Language::English, ENGLISH)] {
        let home = Home::new("report");
        let profile = home.import_as(&NewProfile { language, ..NEW }, &example(), example_rates).unwrap();
        assert_eq!(report_of(&home.open(&profile)), expected);
    }
}

#[test]
fn a_clean_import_says_so_in_every_section() {
    let closing = [("Account A", 990.0), ("Account B", 0.0), ("Account E", 0.0)].map(|(name, amount)| account_amount(name, amount));
    let plan = made(&with_closing(closing.into()));
    let balances = [99_000, 0, 0];
    let polish = report::text(&plan, &Rates::default(), &balances, "a.xlsx", TODAY, Language::Polish).unwrap();
    assert_eq!(section(&polish, 2), "2. Nie zaimportowano\n- Brak.");
    assert_eq!(section(&polish, 3), "3. Ostrzeżenia\n- Brak ostrzeżeń.");
    let no_differences = "4. Sprawdzenie sald\nSalda na dzień 28.02.2030 (arkusz: Sheet A)\n- Brak różnic większych niż 0,01.";
    assert_eq!(section(&polish, 4), no_differences);
    assert!(section(&polish, 5).contains("\n- Pominięte arkusze: brak\n"));
    let english = report::text(&plan, &Rates::default(), &balances, "a.xlsx", TODAY, Language::English).unwrap();
    assert_eq!(section(&english, 2), "2. Not imported\n- None.");
    assert_eq!(section(&english, 3), "3. Warnings\n- No warnings.");
    assert!(section(&english, 4).ends_with("\n- No differences larger than 0.01."));
    assert!(section(&english, 5).contains("\n- Ignored sheets: none\n"));
}

#[test]
fn only_differences_over_one_hundredth_are_listed() {
    for (in_file, difference) in [
        (990.0, None),
        (990.01, None),
        (989.99, None),
        (990.0149, None),
        (990.015, Some("-0,02")),
        (990.02, Some("-0,02")),
        (989.98, Some("0,02")),
        (-5.0, Some("995,00")),
    ] {
        let closing = [("account a ", in_file), ("Account B", 0.0), ("Account E", 0.0)].map(|(name, amount)| account_amount(name, amount));
        let section = balance_section(&with_closing(closing.into()));
        match difference {
            Some(difference) => {
                assert!(section.contains("\n- Account A | w aplikacji: 990,00 PLN | w pliku: "), "{section}");
                assert!(section.contains(&format!(" PLN | różnica: {difference} PLN\n")), "{section}");
                assert_eq!(section.matches("\n- ").count(), 1);
            }
            None => assert!(section.ends_with("\n- Brak różnic większych niż 0,01."), "{section}"),
        }
    }
}

#[test]
fn a_balance_that_cannot_be_compared_never_looks_right() {
    for (amount, problem) in [
        (Cell::Empty, "brak kwoty w pliku"),
        (word("990"), "nieprawidłowa kwota w pliku"),
        (Cell::Error, "nieprawidłowa kwota w pliku"),
        (Cell::Boolean(true), "nieprawidłowa kwota w pliku"),
        (num(1e300), "nieprawidłowa kwota w pliku"),
        (Cell::FormulaWithoutValue, "formuła w pliku nie ma zapisanego wyniku"),
    ] {
        let mut closing = vec![account_amount("Account B", 0.0), account_amount("Account E", 0.0)];
        closing.push(AccountAmount { number: 4, account: word("Account A"), amount });
        let section = balance_section(&with_closing(closing));
        assert!(section.contains(&format!("\n- Account A | w aplikacji: 990,00 PLN | nie porównano: {problem}\n")), "{section}");
        assert!(!section.contains("Brak różnic"));
    }
    let repeated = [("Account A", 990.0), ("account a", 990.0), ("Account B", 0.0), ("Account E", 0.0)];
    let text = balance_section(&with_closing(repeated.map(|(name, amount)| account_amount(name, amount)).into()));
    assert!(text.contains("- Account A | w aplikacji: 990,00 PLN | nie porównano: kilka kwot w pliku\n"));
    let missing = balance_section(&with_closing(vec![]));
    assert_eq!(missing.matches("nie porównano: brak kwoty w pliku").count(), 3);

    let mut unknown_month = with_closing(vec![account_amount("Account A", 990.0)]);
    unknown_month.sheets[0].month = None;
    let text = balance_section(&unknown_month);
    assert_eq!(text, "4. Sprawdzenie sald\n- Nie można porównać sald, bo nie da się ustalić, który arkusz jest ostatnim miesiącem.");
    let english = section(&text_of(&made(&unknown_month), Language::English), 4);
    assert_eq!(english, "4. Balance check\n- Balances can't be compared, because it isn't clear which sheet is the last month.");
}

#[test]
fn texts_from_the_file_never_break_the_lines_of_the_report() {
    let tricky = "a\r\nb\tc\u{0}d\u{85}e\u{2028}f\u{2029}g\u{202e}h\u{2066}i  j\u{a0}k";
    assert_eq!(single_line(tricky), "a b c d e f g h i j k");
    let mut sheet = month_sheet(&format!("Sheet {tricky}"), "2030-01");
    sheet.closing_balances = vec![account_amount(&format!("Other {tricky}"), 1.0)];
    sheet.expenses = vec![
        EntryRow { description: word(tricky), amount: word(tricky), ..entry(1, "2030-01-01", "", "", 1.0) },
        entry(2, "2029-01-01", tricky, tricky, 1.0),
        EntryRow { description: Cell::Error, ..entry(3, "2030-01-01", tricky, tricky, 1.0) },
    ];
    sheet.transfers = vec![transfer(3, "2030-01-01", tricky, "Account A", 1.0, word(tricky))];
    sheet.expense_plans = vec![plan_row(4, tricky, word(tricky))];
    let mut file = budget(sheet);
    file.accounts.rows.push(account(tricky, tricky, "PLN"));
    file.accounts.rows.last_mut().unwrap().notes = Cell::Error;
    file.expense_categories.rows.extend([format!("x{tricky}"), format!("X{tricky}")].map(|name| category(word(&name))));
    file.opening_balances.sheet = tricky.into();
    file.opening_balances.rows.push(AccountAmount { number: 4, account: word(&format!("Other {tricky}")), amount: word(tricky) });
    file.opening_balances.rows.push(AccountAmount { number: 5, account: Cell::Empty, amount: word(tricky) });
    file.rates.rows.push(rate(tricky, 2.0));
    file.ignored_sheets = vec![tricky.into()];
    let copy = MonthSheet { closing_balances: vec![], ..file.sheets[0].clone() };
    let next = MonthSheet {
        name: "Next".into(),
        month: Some("2030-02".into()),
        expenses: vec![],
        transfers: vec![],
        expense_plans: vec![plan_row(1, tricky, num(1.0))],
        ..file.sheets[0].clone()
    };
    file.sheets.extend([copy, next]);
    let home = Home::new("lines");
    let profile = home.import_as(&NewProfile { file_name: tricky, ..NEW }, &file, no_fetch).unwrap();
    let report = report_of(&home.open(&profile));
    assert!(!report.chars().any(|c| (c.is_control() && c != '\n') || matches!(c, '\u{2028}' | '\u{2029}' | '\u{202e}' | '\u{2066}')));
    assert_eq!(report.split("\n\n").count(), 6);
    for line in report.lines().filter(|line| line.contains("a b")) {
        assert!(line.contains("a b c d e f g h i j k"), "{line}");
    }
    for title in ["Raport importu", "Salda na dzień", "Różnice mogą", "1. ", "2. ", "3. ", "4. ", "5. "] {
        assert_eq!(report.lines().filter(|line| line.starts_with(title)).count(), 1, "{title}");
    }
    assert_eq!(report.lines().filter(|line| !line.is_empty() && !line.starts_with("- ")).count(), 8);
}

#[test]
fn every_reason_has_its_own_text_in_both_languages() {
    let all = [
        (Reason::AmountMissing, "brak kwoty", "no amount"),
        (Reason::AmountUnreadable, "kwota nie jest liczbą", "the amount isn't a number"),
        (Reason::AmountTooLarge, "kwota jest za duża", "the amount is too large"),
        (Reason::AmountZero, "kwota po zaokrągleniu to 0", "the rounded amount is 0"),
        (Reason::AmountNegative, "kwota jest ujemna", "the amount is negative"),
        (Reason::DateMissing, "brak daty", "no date"),
        (Reason::DateUnreadable, "nie da się odczytać daty", "the date can't be read"),
        (Reason::DateTooOld, "data jest sprzed 2000 roku", "the date is before 2000"),
        (Reason::AccountMissing, "brak konta", "no account"),
        (Reason::AccountUnreadable, "nie da się odczytać konta", "the account can't be read"),
        (Reason::AccountUnknown, "konta nie ma na liście kont", "the account isn't on the account list"),
        (Reason::ToAccountMissing, "brak konta docelowego", "no target account"),
        (Reason::ToAccountUnreadable, "nie da się odczytać konta docelowego", "the target account can't be read"),
        (Reason::ToAccountUnknown, "konta docelowego nie ma na liście kont", "the target account isn't on the account list"),
        (Reason::CategoryMissing, "brak kategorii", "no category"),
        (Reason::CategoryUnreadable, "nie da się odczytać kategorii", "the category can't be read"),
        (Reason::SameAccount, "przelew na to samo konto", "a transfer to the same account"),
        (Reason::ToAmount, "brak prawidłowej kwoty docelowej", "no valid target amount"),
        (Reason::PlanMonthUnknown, "nie wiadomo, którego miesiąca dotyczy plan", "the month of the plan isn't known"),
        (Reason::PlanRepeated, "ta kategoria ma już plan w tym miesiącu", "this category already has a plan in this month"),
    ];
    let place = Place { sheet: "Sheet A".into(), row: 3, register: Register::Entries(Kind::Income) };
    let skipped = |reason, amount| SkippedRow { place: place.clone(), description: Cell::Empty, amount, reason };
    let plan = Plan { skipped: all.iter().map(|(reason, ..)| skipped(*reason, num(1234.5))).collect(), ..made(&with_closing(vec![])) };
    let lines = |language, start: &str, reason: fn(&(Reason, &'static str, &'static str)) -> &'static str| {
        let expected: Vec<String> = all.iter().map(|row| format!("{start} | {}", reason(row))).collect();
        assert_eq!(section(&text_of(&plan, language), 2).lines().skip(1).collect::<Vec<_>>(), expected);
    };
    lines(Language::Polish, "- Sheet A, wiersz 3, przychód | - | 1234,50", |row| row.1);
    lines(Language::English, "- Sheet A, row 3, income | - | 1,234.50", |row| row.2);

    let values = [
        (Cell::Empty, "-", "-"),
        (num(-1_234_567.005), "-1\u{a0}234\u{a0}567,01", "-1,234,567.01"),
        (num(12_345.0), "12\u{a0}345,00", "12,345.00"),
        (num(1e300), "1e300", "1e300"),
        (day("2030-02-28"), "28.02.2030", "28/02/2030"),
        (Cell::UnreadableDate, "nieprawidłowa data", "invalid date"),
        (Cell::Boolean(true), "PRAWDA", "TRUE"),
        (Cell::Boolean(false), "FAŁSZ", "FALSE"),
        (Cell::Error, "błąd w komórce", "cell error"),
    ];
    let plan = Plan { skipped: values.iter().map(|(cell, ..)| skipped(Reason::DateMissing, cell.clone())).collect(), ..plan };
    let shown = |language| {
        let section = section(&text_of(&plan, language), 2);
        section.lines().skip(1).map(|line| line.split(" | ").nth(2).unwrap().to_string()).collect::<Vec<_>>()
    };
    assert_eq!(shown(Language::Polish), values.iter().map(|value| value.1).collect::<Vec<_>>());
    assert_eq!(shown(Language::English), values.iter().map(|value| value.2).collect::<Vec<_>>());
}

#[test]
fn other_problems_are_listed_after_the_usual_warnings() {
    let place = Place { sheet: "Sheet A".into(), row: 3, register: Register::Plans(Kind::Income) };
    let unknown = AccountAmount { number: 2, account: word("Old"), amount: word("x") };
    let warnings = vec![
        Warning::UnknownMonth("Sheet A".into()),
        Warning::DescriptionUnreadable(place),
        Warning::NotesUnreadable("A".into()),
        Warning::InvalidRate("EUR".into()),
        Warning::RepeatedCurrency("EUR".into()),
        Warning::CurrencyUnreadable(word("zł")),
        Warning::RepeatedCategory { kind: Kind::Income, name: "A".into() },
        Warning::CategoryUnreadable(Kind::Expense),
        Warning::AccountWithoutName,
        Warning::UnknownOpeningBalance(unknown),
        Warning::OpeningBalanceWithoutName { sheet: "Lists".into(), row: 9, amount: Cell::Error },
        Warning::OpeningBalance { account: "A".into(), problem: AmountProblem::Repeated },
        Warning::CreatedCategory { kind: Kind::Income, name: "B".into() },
    ];
    let plan = Plan { warnings, ..made(&with_closing(vec![])) };
    assert_eq!(
        section(&text_of(&plan, Language::Polish), 3),
        "3. Ostrzeżenia
- Dodano kategorię, której nie było na liście (przychody): B
- Nie wiadomo, którego miesiąca dotyczy arkusz, więc nie sprawdzono, czy daty do niego pasują: Sheet A
- Sheet A, wiersz 3, plan przychodów | nie da się odczytać opisu, zapisano bez niego
- Nie da się odczytać notatki konta: A
- W pliku nie ma prawidłowego kursu waluty: EUR
- Waluta powtarza się na liście kursów, użyto pierwszego wiersza: EUR
- Pominięto kurs, bo kod waluty jest nieprawidłowy: zł
- Kategoria powtarza się na liście, dodano ją raz (przychody): A
- Pominięto kategorię, której nazwy nie da się odczytać (wydatki)
- Pominięto wiersz listy kont bez nazwy lub z nazwą, której nie da się odczytać
- Pominięto saldo otwarcia konta, którego nie ma na liście kont: Old | x
- Lists, wiersz 9 | pominięto saldo otwarcia bez nazwy konta: błąd w komórce
- Konto A: saldo otwarcia to 0 (kilka kwot w pliku)"
    );
    assert_eq!(
        section(&text_of(&plan, Language::English), 3),
        "3. Warnings
- Added a category that wasn't on the list (income): B
- The month of the sheet isn't known, so its dates weren't checked against it: Sheet A
- Sheet A, row 3, income plan | the description can't be read, so it was left empty
- The account's note can't be read: A
- The file has no valid rate for the currency: EUR
- The currency is repeated on the rate list and its first row was used: EUR
- Skipped a rate, because the currency code isn't valid: zł
- The category is repeated on the list and was added once (income): A
- Skipped a category whose name can't be read (expenses)
- Skipped a row of the account list whose name is missing or can't be read
- Skipped the opening balance of an account that isn't on the account list: Old | x
- Lists, row 9 | skipped an opening balance without an account name: cell error
- Account A: the opening balance is 0 (several amounts in the file)"
    );
}

#[test]
fn repeated_months_have_the_same_text_before_the_import_and_in_the_report() {
    let with_row = |name: &str, month: &str| MonthSheet {
        expenses: vec![entry(1, &format!("{month}-15"), "Account A", "Expense A", 1.0)],
        closing_balances: vec![account_amount("Account A", 996.0)],
        ..month_sheet(name, month)
    };
    let mut file = budget(with_row("Sheet C", "2030-02"));
    file.sheets.extend([with_row("Sheet A", "2030-01"), with_row("Copy\n1", "2030-01"), month_sheet("Blank", "2030-02"), with_row("Copy 2", "2030-01")]);
    let polish = "Kilka arkuszy z tego samego miesiąca (01.2030): „Sheet A”, „Copy 1”, „Copy 2”. \
                  Import obejmuje je wszystkie, więc skopiowany arkusz liczy się podwójnie.";
    let english = "Several sheets are for the same month (01/2030): \"Sheet A\", \"Copy 1\", \"Copy 2\". \
                   The import includes all of them, so a copied sheet counts twice.";
    assert_eq!(Language::Polish.repeated_months(&made(&file)), [polish]);
    assert_eq!(Language::English.repeated_months(&made(&file)), [english]);
    let home = Home::new("repeated");
    let conn = home.imported(&file, no_fetch);
    assert_eq!(section(&report_of(&conn), 3), format!("3. Ostrzeżenia\n- {polish}"));
    assert!(section(&report_of(&conn), 4).contains("Salda na dzień 28.02.2030 (arkusz: Sheet C)"));
    assert!(!section(&report_of(&conn), 4).contains("- Account A"));
    assert_eq!(texts(&conn, "SELECT CAST(SUM(amount) AS TEXT) FROM transactions"), ["400"]);

    file.sheets.push(with_row("Sheet D", "2030-02"));
    let plan = made(&file);
    assert_eq!(Language::Polish.repeated_months(&plan).len(), 2);
    assert!(Language::Polish.repeated_months(&plan)[1].starts_with("Kilka arkuszy z tego samego miesiąca (02.2030): „Sheet C”, „Sheet D”. "));
    let balance = |language| section(&text_of(&plan, language), 4);
    assert_eq!(
        balance(Language::Polish),
        "4. Sprawdzenie sald\n- Nie można porównać sald, bo kilka arkuszy dotyczy ostatniego miesiąca (02.2030)."
    );
    assert_eq!(
        balance(Language::English),
        "4. Balance check\n- Balances can't be compared, because several sheets are for the last month (02/2030)."
    );
}
