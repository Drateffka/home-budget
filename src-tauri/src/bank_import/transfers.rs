use super::parsers::BankRow;
use super::session::Account;
use super::{Bank, numbers, revolut, row_key, text};
use crate::dates;
use std::collections::HashMap;

pub const SAME_IMPORT_DAYS: i64 = 3;
pub const OTHER_IMPORT_DAYS: i64 = 5;

pub type LinkedNumbers = HashMap<String, i64>;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PointsTo {
    Nothing,
    Account(i64),
    Elsewhere,
}

impl PointsTo {
    pub fn new(counterparty_number: &str, linked: &LinkedNumbers) -> PointsTo {
        if numbers::comparable(counterparty_number).is_empty() {
            return PointsTo::Nothing;
        }
        let account = numbers::link_key(counterparty_number).ok().and_then(|number| linked.get(&number));
        account.map_or(PointsTo::Elsewhere, |id| PointsTo::Account(*id))
    }

    pub fn together(all: impl Iterator<Item = PointsTo>) -> PointsTo {
        let mut known = all.filter(|points_to| *points_to != PointsTo::Nothing);
        let Some(first) = known.next() else { return PointsTo::Nothing };
        if known.all(|points_to| points_to == first) { first } else { PointsTo::Elsewhere }
    }

    pub fn is_other_account(self, account_id: i64) -> bool {
        matches!(self, PointsTo::Account(id) if id != account_id)
    }

    fn allows(self, account_id: i64) -> bool {
        self == PointsTo::Nothing || self == PointsTo::Account(account_id)
    }
}

pub fn numbers_confirm((first, first_account): (PointsTo, i64), (second, second_account): (PointsTo, i64)) -> bool {
    first.allows(second_account) && second.allows(first_account) && (first, second) != (PointsTo::Nothing, PointsTo::Nothing)
}

pub struct BankSide<'a> {
    pub id: usize,
    pub account: &'a Account,
    pub date: &'a str,
    pub day: i64,
    pub amount: i64,
    pub points_to: PointsTo,
    title: String,
}

impl<'a> BankSide<'a> {
    pub fn new(id: usize, bank: Bank, row: &'a BankRow, account: &'a Account, linked: &LinkedNumbers) -> BankSide<'a> {
        BankSide {
            id,
            account,
            date: &row.transaction_date,
            day: dates::day_number(&row.transaction_date),
            amount: row.amount,
            points_to: PointsTo::new(&row.counterparty_number, linked),
            title: match bank {
                Bank::Erste => text::comparable(&row.title),
                Bank::Revolut => revolut::started(row),
                Bank::Alior | Bank::Pekao | Bank::Ubs => row_key::without_quotes(&row.title),
            },
        }
    }

    fn is_opposite(&self, other: &BankSide, days: i64) -> bool {
        self.account.id != other.account.id
            && self.amount.signum() == -other.amount.signum()
            && (self.day - other.day).abs() <= days
            && numbers_confirm((self.points_to, self.account.id), (other.points_to, other.account.id))
    }

    fn amounts_fit(&self, other: &BankSide) -> bool {
        if self.account.currency == other.account.currency {
            self.amount == -other.amount
        } else {
            !self.title.is_empty() && self.title == other.title
        }
    }

    pub fn fits(&self, other: &BankSide, days: i64) -> bool {
        self.is_opposite(other, days) && self.amounts_fit(other)
    }

    pub fn pays_off_card(&self, other: &BankSide) -> bool {
        self.amount > 0
            && self.account.id != other.account.id
            && self.account.currency == other.account.currency
            && self.amount == -other.amount
            && (self.day - other.day).abs() <= OTHER_IMPORT_DAYS
            && !self.points_to.is_other_account(other.account.id)
            && !other.points_to.is_other_account(self.account.id)
    }

    pub fn may_belong_together(&self, other: &BankSide) -> bool {
        let both_have_numbers = self.points_to != PointsTo::Nothing && other.points_to != PointsTo::Nothing;
        self.is_opposite(other, OTHER_IMPORT_DAYS) && (both_have_numbers || self.amounts_fit(other))
    }
}
