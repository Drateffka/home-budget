use super::budget::{AccountAmount, AccountRow, CategoryRow, RateRow, SheetRows};
use super::fields::{self, Field, is_blank, key};
use super::plan::{Kind, PlannedAccount, Planner, Warning, amount_of};
use super::{Cell, INVALID_CURRENCY, NO_BASE_CURRENCY, NOT_BUDGET, REPEATED_ACCOUNT, error_at};
use crate::commands::{Res, currency_code};
use crate::property_categories::folded;

const BASE_RATE: f64 = 1.0;
const TYPE_KEYWORDS: [(&str, &str); 4] =
    [("karta kredytowa", "credit_card"), ("oszcz", "savings"), ("gotowka", "cash"), ("inwest", "investment")];
const DEFAULT_TYPE: &str = "current";

impl Planner {
    pub fn add_currencies(&mut self, rates: &SheetRows<RateRow>) -> Res<()> {
        for row in rates.rows.iter().filter(|row| !row.cells().into_iter().all(is_blank)) {
            let rate = fields::rate(&row.rate);
            let can_be_base = rate == Some(BASE_RATE) && self.plan.base_currency.is_empty();
            let Some(code) = currency_of(&row.currency) else {
                if can_be_base {
                    return Err(error_at(INVALID_CURRENCY, &[row.number], &rates.sheet));
                }
                self.warn(Warning::CurrencyUnreadable(row.currency.clone()));
                continue;
            };
            if self.plan.currencies.contains(&code) {
                self.warn(Warning::RepeatedCurrency(code));
                continue;
            }
            self.plan.currencies.push(code.clone());
            match rate {
                _ if can_be_base => self.plan.base_currency = code,
                Some(rate) => drop(self.plan.file_rates.insert(code, rate)),
                None => self.warn(Warning::InvalidRate(code)),
            }
        }
        if self.plan.base_currency.is_empty() { Err(NO_BASE_CURRENCY.into()) } else { Ok(()) }
    }

    pub fn add_accounts(&mut self, accounts: &SheetRows<AccountRow>, opening_balances: &SheetRows<AccountAmount>) -> Res<()> {
        let mut added_rows = Vec::new();
        for row in accounts.rows.iter().filter(|row| !row.cells().into_iter().all(is_blank)) {
            match fields::text(&row.name) {
                Field::Value(name) => {
                    if let Some(first) = self.account_ids.get(&key(&name)) {
                        return Err(error_at(REPEATED_ACCOUNT, &[added_rows[*first], row.number], &accounts.sheet));
                    }
                    let currency = currency_of(&row.currency).ok_or_else(|| error_at(INVALID_CURRENCY, &[row.number], &accounts.sheet))?;
                    self.add_account(name, currency, row, &opening_balances.rows);
                    added_rows.push(row.number);
                }
                _ => self.warn(Warning::AccountWithoutName),
            }
        }
        if self.plan.accounts.is_empty() {
            return Err(NOT_BUDGET.into());
        }
        for unknown in self.amounts_of_unknown_accounts(&opening_balances.rows) {
            self.warn(if is_blank(&unknown.account) {
                Warning::OpeningBalanceWithoutName { sheet: opening_balances.sheet.clone(), row: unknown.number, amount: unknown.amount }
            } else {
                Warning::UnknownOpeningBalance(unknown)
            });
        }
        Ok(())
    }

    fn add_account(&mut self, name: String, currency: String, row: &AccountRow, opening_balances: &[AccountAmount]) {
        self.account_ids.insert(key(&name), self.plan.accounts.len());
        if !self.plan.currencies.contains(&currency) {
            self.plan.currencies.push(currency.clone());
        }
        let account_type = type_by_keyword(&row.account_type).unwrap_or_else(|| {
            self.warn(Warning::GuessedType { account: name.clone(), file_type: row.account_type.clone() });
            DEFAULT_TYPE
        });
        let opening_balance = amount_of(opening_balances, &name).unwrap_or_else(|problem| {
            self.warn(Warning::OpeningBalance { account: name.clone(), problem });
            0
        });
        let notes = match fields::text(&row.notes) {
            Field::Value(notes) => notes,
            Field::Empty => String::new(),
            Field::Unreadable => {
                self.warn(Warning::NotesUnreadable(name.clone()));
                String::new()
            }
        };
        self.plan.accounts.push(PlannedAccount { name, account_type, currency, notes, opening_balance });
    }

    pub fn add_categories(&mut self, kind: Kind, rows: &[CategoryRow]) {
        for row in rows {
            match fields::text(&row.name) {
                Field::Value(name) if self.category_ids.contains_key(&(kind, key(&name))) => {
                    self.warn(Warning::RepeatedCategory { kind, name });
                }
                Field::Value(name) => drop(self.create_category(kind, name)),
                Field::Empty => {}
                Field::Unreadable => self.warn(Warning::CategoryUnreadable(kind)),
            }
        }
    }
}

fn currency_of(cell: &Cell) -> Option<String> {
    match fields::text(cell) {
        Field::Value(text) => currency_code(&text),
        _ => None,
    }
}

fn type_by_keyword(cell: &Cell) -> Option<&'static str> {
    let Field::Value(text) = fields::text(cell) else { return None };
    let text = folded(&text);
    TYPE_KEYWORDS.iter().find(|(keyword, _)| text.contains(keyword)).map(|(_, account_type)| *account_type)
}
