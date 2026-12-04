use super::budget::AccountAmount;
use super::fields::{self, Field, single_line};
use super::plan::{AmountProblem, BalanceCheck, ClosingBalances, Kind, Place, Plan, Reason, Register, RepeatedMonth, SkippedRow, Warning};
use super::rates::Rates;
use super::{Cell, to_minor_units};
use crate::commands::{Res, month_end};
use crate::dates;
use std::collections::BTreeMap;

const LARGEST_IGNORED_DIFFERENCE: i64 = 1;
const NO_BREAK_SPACE: &str = "\u{a0}";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Language {
    Polish,
    English,
}

pub fn text(plan: &Plan, rates: &Rates, balances: &[i64], file_name: &str, today: &str, language: Language) -> Res<String> {
    let sections = [
        language.summary(plan, file_name, today),
        language.skipped_rows(plan),
        language.warnings(plan, rates)?,
        language.balance_check(plan, balances),
        language.to_check(plan),
    ];
    let title = language.pick("Raport importu starego pliku Excel", "Old Excel file import report");
    Ok(format!("{title}\n\n{}\n", sections.map(|lines| lines.join("\n")).join("\n\n")))
}

impl Language {
    pub fn locale(self) -> &'static str {
        self.pick("pl", "en")
    }

    fn pick(self, polish: &'static str, english: &'static str) -> &'static str {
        match self {
            Language::Polish => polish,
            Language::English => english,
        }
    }

    fn summary(self, plan: &Plan, file_name: &str, today: &str) -> Vec<String> {
        let counts = plan.summary();
        let mut lines = vec![
            self.pick("1. Podsumowanie", "1. Summary").to_string(),
            format!("- {}: {}", self.pick("Plik", "File"), single_line(file_name)),
            format!("- {}: {}", self.pick("Data importu", "Import date"), self.date(today)),
        ];
        for (polish, english, count) in [
            ("Konta", "Accounts", counts.accounts),
            ("Kategorie", "Categories", counts.categories),
            ("Waluty", "Currencies", counts.currencies),
            ("Miesiące", "Months", counts.months),
            ("Przychody", "Income", counts.income),
            ("Wydatki", "Expenses", counts.expenses),
            ("Przelewy", "Transfers", counts.transfers),
            ("Plany w budżecie", "Budget plans", counts.plans),
        ] {
            lines.push(format!("- {}: {count}", self.pick(polish, english)));
        }
        lines
    }

    fn skipped_rows(self, plan: &Plan) -> Vec<String> {
        let mut lines = vec![self.pick("2. Nie zaimportowano", "2. Not imported").to_string()];
        for SkippedRow { place, description, amount, reason } in &plan.skipped {
            let fields = [self.place(place), self.name(description), self.value(amount), self.reason(*reason).to_string()];
            lines.push(format!("- {}", fields.join(" | ")));
        }
        self.or_none(lines, "Brak.", "None.")
    }

    pub fn of_locale(locale: &str) -> Language {
        if locale == "en" { Language::English } else { Language::Polish }
    }

    pub fn before_import(self, plan: &Plan) -> Vec<String> {
        let years = plan.warnings.iter().filter(|warning| matches!(warning, Warning::MonthsYear(_)));
        self.repeated_months(plan).into_iter().chain(years.map(|warning| self.warning(warning))).collect()
    }

    pub fn repeated_months(self, plan: &Plan) -> Vec<String> {
        let repeated = self.pick("Kilka arkuszy z tego samego miesiąca", "Several sheets are for the same month");
        let effect = self.pick(
            "Import obejmuje je wszystkie, więc skopiowany arkusz liczy się podwójnie.",
            "The import includes all of them, so a copied sheet counts twice.",
        );
        let line = |RepeatedMonth { month, sheets }: &RepeatedMonth| {
            let quoted = |sheet: &String| match self {
                Language::Polish => format!("„{}”", single_line(sheet)),
                Language::English => format!("\"{}\"", single_line(sheet)),
            };
            let sheets = sheets.iter().map(quoted).collect::<Vec<_>>().join(", ");
            format!("{repeated} ({}): {sheets}. {effect}", self.month(month))
        };
        plan.repeated_months.iter().map(line).collect()
    }

    fn warnings(self, plan: &Plan, rates: &Rates) -> Res<Vec<String>> {
        let mut warnings: Vec<(u8, String)> = plan.warnings.iter().map(|warning| (group(warning), self.warning(warning))).collect();
        warnings.extend(self.file_rates(plan, rates)?.into_iter().map(|line| (FILE_RATES_GROUP, line)));
        warnings.sort_by_key(|(group, _)| *group);
        let mut lines = vec![self.pick("3. Ostrzeżenia", "3. Warnings").to_string()];
        let warnings = warnings.into_iter().map(|(_, line)| line);
        lines.extend(self.repeated_months(plan).into_iter().chain(warnings).map(|line| format!("- {line}")));
        Ok(self.or_none(lines, "Brak ostrzeżeń.", "No warnings."))
    }

    fn file_rates(self, plan: &Plan, rates: &Rates) -> Res<Vec<String>> {
        let mut dates_by_currency: BTreeMap<&str, (f64, Vec<&str>)> = BTreeMap::new();
        for transaction in &plan.transactions {
            let rate = rates.of_transaction(plan, transaction)?;
            if rate.is_from_file {
                let currency = &plan.accounts[transaction.movement.account].currency;
                let (_, dates) = dates_by_currency.entry(currency).or_insert((rate.value, Vec::new()));
                dates.push(&transaction.movement.date);
            }
        }
        let mut lines = Vec::new();
        for (currency, (rate, mut dates)) in dates_by_currency {
            let rows = dates.len();
            dates.sort_unstable();
            dates.dedup();
            let rate = self.number(rate);
            let dates = dates.into_iter().map(|date| self.date(date)).collect::<Vec<_>>().join(", ");
            lines.push(match self {
                Language::Polish => format!("{currency}: użyto kursu z pliku ({rate}) zamiast kursu NBP. Liczba wierszy: {rows}, daty: {dates}"),
                Language::English => format!("{currency}: the rate from the file ({rate}) was used instead of the NBP rate. Rows: {rows}, dates: {dates}"),
            });
        }
        Ok(lines)
    }

    fn balance_check(self, plan: &Plan, balances: &[i64]) -> Vec<String> {
        let title = self.pick("4. Sprawdzenie sald", "4. Balance check").to_string();
        let check = match &plan.balance_check {
            BalanceCheck::Compare(check) => check,
            BalanceCheck::UnknownLastMonth => {
                let reason = self.pick(
                    "- Nie można porównać sald, bo nie da się ustalić, który arkusz jest ostatnim miesiącem.",
                    "- Balances can't be compared, because it isn't clear which sheet is the last month.",
                );
                return vec![title, reason.to_string()];
            }
            BalanceCheck::RepeatedLastMonth(month) => {
                let reason = self.pick(
                    "- Nie można porównać sald, bo kilka arkuszy dotyczy ostatniego miesiąca",
                    "- Balances can't be compared, because several sheets are for the last month",
                );
                return vec![title, format!("{reason} ({}).", self.month(month))];
            }
        };
        let compared = self.pick("Salda na dzień", "Balances on");
        let sheet = self.pick("arkusz", "sheet");
        let mut lines = vec![format!("{title}\n{compared} {} ({sheet}: {})", self.date(&month_end(&check.month)), single_line(&check.sheet))];
        lines.extend(self.balance_lines(plan, check, balances));
        if lines.len() > 1 {
            let causes = self.pick(
                "Różnice mogą wynikać z pominiętych wierszy, późniejszych dat lub przelewów z różnymi kwotami.",
                "Differences can come from skipped rows, later dates or transfers with different amounts.",
            );
            lines.push(causes.to_string());
        }
        self.or_none(lines, "Brak różnic większych niż 0,01.", "No differences larger than 0.01.")
    }

    fn balance_lines(self, plan: &Plan, check: &ClosingBalances, balances: &[i64]) -> Vec<String> {
        let in_app = self.pick("w aplikacji", "in the app");
        let in_file = self.pick("w pliku", "in the file");
        let difference = self.pick("różnica", "difference");
        let mut lines = Vec::new();
        for ((account, in_file_balance), balance) in plan.accounts.iter().zip(&check.balances).zip(balances) {
            let (name, currency) = (single_line(&account.name), &account.currency);
            let money = |amount| format!("{} {currency}", self.money(amount));
            match in_file_balance {
                Ok(expected) if (balance - expected).abs() <= LARGEST_IGNORED_DIFFERENCE => {}
                Ok(expected) => lines.push(format!(
                    "- {name} | {in_app}: {} | {in_file}: {} | {difference}: {}",
                    money(*balance),
                    money(*expected),
                    money(balance - expected)
                )),
                Err(problem) => {
                    let not_compared = self.pick("nie porównano", "not compared");
                    lines.push(format!("- {name} | {in_app}: {} | {not_compared}: {}", money(*balance), self.amount_problem(*problem)));
                }
            }
        }
        for AccountAmount { account, amount, .. } in &check.unknown {
            let unknown = self.pick("konta nie ma na liście kont", "the account isn't on the account list");
            lines.push(format!("- {} | {in_file}: {} | {unknown}", self.name(account), self.value(amount)));
        }
        lines
    }

    fn to_check(self, plan: &Plan) -> Vec<String> {
        let sheets: Vec<String> = plan.ignored_sheets.iter().map(|sheet| single_line(sheet)).collect();
        let sheets = if sheets.is_empty() { self.pick("brak", "none").to_string() } else { sheets.join(", ") };
        let mut lines = vec![
            self.pick("5. Do sprawdzenia", "5. To check").to_string(),
            format!("- {}: {sheets}", self.pick("Pominięte arkusze", "Ignored sheets")),
        ];
        for (polish, english) in [
            (
                "Pożyczki: konta i kategorie są takie jak w pliku. Sprawdź je.",
                "Loans: the accounts and categories are the same as in the file. Check them.",
            ),
            ("Duże zakupy zapisane jako wydatki pozostały wydatkami.", "Large purchases entered as expenses are still expenses."),
            (
                "Przelewy oszczędnościowe i inwestycyjne są zwykłymi przelewami.",
                "Saving and investment transfers are ordinary transfers.",
            ),
            ("Arkusze z projektami nie zostały zaimportowane.", "Project sheets were not imported."),
            (
                "Reguły importu z banku: użyj „Zaproponuj reguły z historii” w Ustawieniach, w części Finanse.",
                "Bank import rules: use \"Suggest rules from history\" in Settings, under Finances.",
            ),
        ] {
            lines.push(format!("- {}", self.pick(polish, english)));
        }
        lines
    }

    fn or_none(self, mut lines: Vec<String>, polish: &'static str, english: &'static str) -> Vec<String> {
        if lines.len() == 1 {
            lines.push(format!("- {}", self.pick(polish, english)));
        }
        lines
    }

    fn warning(self, warning: &Warning) -> String {
        let is_polish = self == Language::Polish;
        match warning {
            Warning::DateOutsideMonth { place, date } => {
                let text = self.pick("data spoza miesiąca arkusza", "date outside the sheet's month");
                format!("{} | {text}: {}", self.place(place), self.date(date))
            }
            Warning::DateInOtherYear { place, date } => {
                let text = self.pick("inny rok niż w większości wierszy", "another year than in most rows");
                format!("{} | {text}: {}", self.place(place), self.date(date))
            }
            Warning::DateInFuture { place, date } => {
                format!("{} | {}: {}", self.place(place), self.pick("data w przyszłości", "date in the future"), self.date(date))
            }
            Warning::EarlierOpeningDate { place, opening_date } => {
                let text = self.pick(
                    "przez datę tej transakcji data otwarcia wszystkich kont to",
                    "because of this transaction's date, the opening date of all accounts is",
                );
                format!("{} | {text}: {}", self.place(place), self.date(opening_date))
            }
            Warning::GuessedType { account, file_type } => {
                let (account, file_type) = (single_line(account), self.name(file_type));
                if is_polish {
                    format!("Konto {account}: sprawdź typ. W pliku: {file_type}, w aplikacji: konto bieżące")
                } else {
                    format!("Account {account}: check the type. In the file: {file_type}, in the app: current account")
                }
            }
            Warning::CreatedCategory { kind, name } => {
                let text = self.pick("Dodano kategorię, której nie było na liście", "Added a category that wasn't on the list");
                format!("{text} ({}): {}", self.kind(*kind), single_line(name))
            }
            Warning::TransferAmounts { place, amount, amount_to } => {
                let (place, amount, amount_to) = (self.place(place), self.money(*amount), self.value(amount_to));
                if is_polish {
                    format!("{place} | różne kwoty w tej samej walucie: użyto kwoty {amount}, a nie kwoty docelowej {amount_to}")
                } else {
                    format!("{place} | different amounts in the same currency: the amount {amount} was used, not the target amount {amount_to}")
                }
            }
            Warning::PlanNotNumber { place, category, value } => {
                let text = self.pick("pominięto plan, który nie jest liczbą", "skipped a plan that isn't a number");
                format!("{} | {} | {text}: {}", self.place(place), self.name(category), self.value(value))
            }
            Warning::OpeningBalance { account, problem } => {
                let (account, problem) = (single_line(account), self.amount_problem(*problem));
                if is_polish {
                    format!("Konto {account}: saldo otwarcia to 0 ({problem})")
                } else {
                    format!("Account {account}: the opening balance is 0 ({problem})")
                }
            }
            Warning::UnknownOpeningBalance(AccountAmount { account, amount, .. }) => {
                let text = self.pick("Pominięto saldo otwarcia konta, którego nie ma na liście kont", "Skipped the opening balance of an account that isn't on the account list");
                format!("{text}: {} | {}", self.name(account), self.value(amount))
            }
            Warning::OpeningBalanceWithoutName { sheet, row, amount } => {
                let text = self.pick("pominięto saldo otwarcia bez nazwy konta", "skipped an opening balance without an account name");
                format!("{}, {} {row} | {text}: {}", single_line(sheet), self.pick("wiersz", "row"), self.value(amount))
            }
            Warning::AccountWithoutName => {
                let text = self.pick(
                    "Pominięto wiersz listy kont bez nazwy lub z nazwą, której nie da się odczytać",
                    "Skipped a row of the account list whose name is missing or can't be read",
                );
                text.to_string()
            }
            Warning::CategoryUnreadable(kind) => {
                let text = self.pick("Pominięto kategorię, której nazwy nie da się odczytać", "Skipped a category whose name can't be read");
                format!("{text} ({})", self.kind(*kind))
            }
            Warning::RepeatedCategory { kind, name } => {
                let text = self.pick("Kategoria powtarza się na liście, dodano ją raz", "The category is repeated on the list and was added once");
                format!("{text} ({}): {}", self.kind(*kind), single_line(name))
            }
            Warning::CurrencyUnreadable(code) => {
                let text = self.pick("Pominięto kurs, bo kod waluty jest nieprawidłowy", "Skipped a rate, because the currency code isn't valid");
                format!("{text}: {}", self.name(code))
            }
            Warning::RepeatedCurrency(code) => {
                let text = self.pick("Waluta powtarza się na liście kursów, użyto pierwszego wiersza", "The currency is repeated on the rate list and its first row was used");
                format!("{text}: {code}")
            }
            Warning::InvalidRate(code) => {
                format!("{}: {code}", self.pick("W pliku nie ma prawidłowego kursu waluty", "The file has no valid rate for the currency"))
            }
            Warning::NotesUnreadable(account) => {
                let text = self.pick("Nie da się odczytać notatki konta", "The account's note can't be read");
                format!("{text}: {}", single_line(account))
            }
            Warning::DescriptionUnreadable(place) => {
                let text = self.pick("nie da się odczytać opisu, zapisano bez niego", "the description can't be read, so it was left empty");
                format!("{} | {text}", self.place(place))
            }
            Warning::UnknownMonth(sheet) => {
                let text = self.pick(
                    "Nie wiadomo, którego miesiąca dotyczy arkusz, więc nie sprawdzono, czy daty do niego pasują",
                    "The month of the sheet isn't known, so its dates weren't checked against it",
                );
                format!("{text}: {}", single_line(sheet))
            }
            Warning::MonthsYear(year) => {
                let text = self.pick(
                    "Rok miesięcy z nazw arkuszy ustalono na podstawie dat w wierszach",
                    "The year of the months in the sheet names was taken from the row dates",
                );
                format!("{text}: {}", single_line(year))
            }
        }
    }

    fn reason(self, reason: Reason) -> &'static str {
        let (polish, english) = match reason {
            Reason::AmountMissing => ("brak kwoty", "no amount"),
            Reason::AmountUnreadable => ("kwota nie jest liczbą", "the amount isn't a number"),
            Reason::AmountTooLarge => ("kwota jest za duża", "the amount is too large"),
            Reason::AmountZero => ("kwota po zaokrągleniu to 0", "the rounded amount is 0"),
            Reason::AmountNegative => ("kwota jest ujemna", "the amount is negative"),
            Reason::DateMissing => ("brak daty", "no date"),
            Reason::DateUnreadable => ("nie da się odczytać daty", "the date can't be read"),
            Reason::DateTooOld => ("data jest sprzed 2000 roku", "the date is before 2000"),
            Reason::AccountMissing => ("brak konta", "no account"),
            Reason::AccountUnreadable => ("nie da się odczytać konta", "the account can't be read"),
            Reason::AccountUnknown => ("konta nie ma na liście kont", "the account isn't on the account list"),
            Reason::ToAccountMissing => ("brak konta docelowego", "no target account"),
            Reason::ToAccountUnreadable => ("nie da się odczytać konta docelowego", "the target account can't be read"),
            Reason::ToAccountUnknown => ("konta docelowego nie ma na liście kont", "the target account isn't on the account list"),
            Reason::CategoryMissing => ("brak kategorii", "no category"),
            Reason::CategoryUnreadable => ("nie da się odczytać kategorii", "the category can't be read"),
            Reason::SameAccount => ("przelew na to samo konto", "a transfer to the same account"),
            Reason::ToAmount => ("brak prawidłowej kwoty docelowej", "no valid target amount"),
            Reason::PlanMonthUnknown => ("nie wiadomo, którego miesiąca dotyczy plan", "the month of the plan isn't known"),
            Reason::PlanRepeated => ("ta kategoria ma już plan w tym miesiącu", "this category already has a plan in this month"),
        };
        self.pick(polish, english)
    }

    fn amount_problem(self, problem: AmountProblem) -> &'static str {
        match problem {
            AmountProblem::Missing => self.pick("brak kwoty w pliku", "no amount in the file"),
            AmountProblem::Invalid => self.pick("nieprawidłowa kwota w pliku", "the amount in the file isn't valid"),
            AmountProblem::Repeated => self.pick("kilka kwot w pliku", "several amounts in the file"),
            AmountProblem::NoValue => self.pick("formuła w pliku nie ma zapisanego wyniku", "the formula in the file has no saved value"),
        }
    }

    fn place(self, place: &Place) -> String {
        let row = self.pick("wiersz", "row");
        let register = match place.register {
            Register::Entries(Kind::Income) => self.pick("przychód", "income"),
            Register::Entries(Kind::Expense) => self.pick("wydatek", "expense"),
            Register::Transfers => self.pick("przelew", "transfer"),
            Register::Plans(Kind::Income) => self.pick("plan przychodów", "income plan"),
            Register::Plans(Kind::Expense) => self.pick("plan wydatków", "expense plan"),
        };
        format!("{}, {row} {}, {register}", single_line(&place.sheet), place.row)
    }

    fn kind(self, kind: Kind) -> &'static str {
        match kind {
            Kind::Income => self.pick("przychody", "income"),
            Kind::Expense => self.pick("wydatki", "expenses"),
        }
    }

    fn name(self, cell: &Cell) -> String {
        match fields::text(cell) {
            Field::Value(text) => single_line(&text),
            Field::Empty => "-".to_string(),
            Field::Unreadable => self.value(cell),
        }
    }

    fn value(self, cell: &Cell) -> String {
        match cell {
            _ if fields::is_blank(cell) => "-".to_string(),
            Cell::Number(number) => to_minor_units(*number).map_or_else(|| format!("{number:e}"), |amount| self.money(amount)),
            Cell::Text(text) => single_line(text),
            Cell::Date(date) => self.date(date),
            Cell::Boolean(true) => self.pick("PRAWDA", "TRUE").to_string(),
            Cell::Boolean(false) => self.pick("FAŁSZ", "FALSE").to_string(),
            Cell::UnreadableDate => self.pick("nieprawidłowa data", "invalid date").to_string(),
            Cell::FormulaWithoutValue => self.amount_problem(AmountProblem::NoValue).to_string(),
            Cell::Error | Cell::Empty => self.pick("błąd w komórce", "cell error").to_string(),
        }
    }

    fn date(self, date: &str) -> String {
        let (year, month, day) = dates::parse(date);
        match self {
            Language::Polish => format!("{day:02}.{month:02}.{year:04}"),
            Language::English => format!("{day:02}/{month:02}/{year:04}"),
        }
    }

    fn month(self, month: &str) -> String {
        let (year, month, _) = dates::parse(month);
        format!("{month:02}{}{year:04}", self.pick(".", "/"))
    }

    fn number(self, number: f64) -> String {
        number.to_string().replace('.', self.pick(",", "."))
    }

    fn money(self, amount: i64) -> String {
        let units = amount.unsigned_abs();
        let (whole, cents) = ((units / 100).to_string(), units % 100);
        let shortest_grouped = if self == Language::Polish { 5 } else { 4 };
        let separator = self.pick(NO_BREAK_SPACE, ",");
        let mut grouped = String::new();
        for (index, digit) in whole.char_indices() {
            if index > 0 && (whole.len() - index).is_multiple_of(3) && whole.len() >= shortest_grouped {
                grouped.push_str(separator);
            }
            grouped.push(digit);
        }
        let sign = if amount < 0 { "-" } else { "" };
        format!("{sign}{grouped}{}{cents:02}", self.pick(",", "."))
    }
}

const FILE_RATES_GROUP: u8 = 4;

fn group(warning: &Warning) -> u8 {
    match warning {
        Warning::MonthsYear(_) => 0,
        Warning::DateOutsideMonth { .. } => 1,
        Warning::DateInOtherYear { .. } | Warning::DateInFuture { .. } => 2,
        Warning::EarlierOpeningDate { .. } => 3,
        Warning::GuessedType { .. } => FILE_RATES_GROUP + 1,
        Warning::CreatedCategory { .. } => FILE_RATES_GROUP + 2,
        Warning::TransferAmounts { .. } => FILE_RATES_GROUP + 3,
        Warning::PlanNotNumber { .. } => FILE_RATES_GROUP + 4,
        _ => FILE_RATES_GROUP + 5,
    }
}
