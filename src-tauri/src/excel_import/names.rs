pub const ACCOUNTS: &str = "financial_products";
pub const ACCOUNT_HEADERS: [&str; 4] = ["Nazwa", "Typ", "Waluta", "Uwagi"];
pub const INCOME_CATEGORIES: &str = "revenues";
pub const INCOME_CATEGORY_HEADERS: [&str; 1] = ["Przychody"];
pub const EXPENSE_CATEGORIES: &str = "expenses";
pub const EXPENSE_CATEGORY_HEADERS: [&str; 1] = ["Wydatki"];
pub const RATES: &str = "exchange_rates";
pub const RATE_HEADERS: [&str; 2] = ["Waluta", "Kurs"];
pub const OPENING_BALANCES: &str = "Konta_podsumowanie";
pub const OPENING_BALANCE_HEADERS: [&str; 2] = ["Nazwa", "BO"];

pub const INCOME: &str = "przych_szcz";
pub const INCOME_HEADERS: [&str; 5] = ["Opis", "Kategoria", "Data", "Dokąd", "Kwota"];
pub const EXPENSES: &str = "wydatki_szcz";
pub const EXPENSE_HEADERS: [&str; 5] = ["Opis", "Kategoria", "Data", "Skąd", "Kwota"];
pub const TRANSFERS: &str = "transfery";
pub const TRANSFER_HEADERS: [&str; 6] = ["Opis", "Data", "Skąd", "Dokąd", "Kwota", "Kwota - dokąd"];
pub const CLOSING_BALANCES: &str = "konta_";
pub const CLOSING_BALANCE_HEADERS: [&str; 2] = ["Nazwa", "BZ"];
pub const INCOME_PLANS: &str = "przychody_";
pub const EXPENSE_PLANS: &str = "wydatki_";
pub const PLANS_SUFFIX: &str = "_pods";
pub const PLAN_HEADERS: [&str; 2] = ["Kategoria", "Plan"];
pub const SUM_ROW: &str = "Suma";

#[cfg(test)]
pub const TEMPLATE_SHEET: &str = "Miesiąc";
pub const MONTHS: [&str; 12] = [
    "Styczeń",
    "Luty",
    "Marzec",
    "Kwiecień",
    "Maj",
    "Czerwiec",
    "Lipiec",
    "Sierpień",
    "Wrzesień",
    "Październik",
    "Listopad",
    "Grudzień",
];
