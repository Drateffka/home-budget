use super::plan::{BalanceCheck, Details, Plan, PlannedTransaction, Summary};
use super::rates::{self, Rates};
use super::report::{self, Language};
use super::{NOT_SAVED, REPORT_KEY};
use crate::assets::valid_date;
use crate::commands::{
    AccountInput, LineInput, ONBOARDING_KEY, Res, TransactionInput, account_balance, err, insert_category, insert_currency, month_end,
    save_transaction_in, write_account, write_base_currency_in, write_budget_in, write_setting,
};
use crate::nbp::{self, RateRequest, Unreachable};
use crate::profiles::{self, Profile};
use crate::{db, property_categories, property_types};
use rusqlite::{Connection, params};
use std::fs;
use std::path::Path;

pub struct NewProfile<'a> {
    pub name: &'a str,
    pub avatar: &'a str,
    pub photo: Option<&'a [u8]>,
    pub language: Language,
    pub file_name: &'a str,
}

impl NewProfile<'_> {
    fn photo(&self) -> Option<&[u8]> {
        profiles::shown_photo(self.avatar, self.photo)
    }

    fn checked_name(&self) -> Res<String> {
        profiles::check(self.name, self.avatar, self.photo())
    }
}

pub fn import(
    base: &Path,
    plan: &Plan,
    new: &NewProfile,
    today: &str,
    fetch: impl Fn(&RateRequest) -> Result<Option<String>, Unreachable>,
    progress: impl Fn(usize, usize),
) -> Res<Profile> {
    if !valid_date(today) {
        return Err("invalid_date".into());
    }
    new.checked_name()?;
    let rates = rates::fetch(plan, today, fetch, progress)?;
    create_profile(base, new, |conn| write(conn, plan, &rates, new, today))
}

pub fn create_profile(base: &Path, new: &NewProfile, fill: impl FnOnce(&mut Connection) -> Res<()>) -> Res<Profile> {
    let name = new.checked_name()?;
    let id = profiles::new_id(base, &profiles::load_registry(base)?, &name);
    let path = profiles::profile_db_path(base, &id);
    let folder = path.parent().ok_or("not_found")?;
    fs::create_dir_all(folder.parent().ok_or("not_found")?).map_err(err)?;
    fs::create_dir(folder).map_err(err)?;
    let created = fill_database(&path, fill)
        .and_then(|created| add_to_registry(base, Profile { id, name, avatar: new.avatar.into(), created }));
    if created.is_err() {
        let _ = fs::remove_dir_all(folder);
    }
    created
}

fn fill_database(path: &Path, fill: impl FnOnce(&mut Connection) -> Res<()>) -> Res<String> {
    let mut conn = db::open(path).map_err(err)?;
    fill(&mut conn)?;
    profiles::now(&conn).map_err(err)
}

fn add_to_registry(base: &Path, profile: Profile) -> Res<Profile> {
    let mut registry = profiles::load_registry(base)?;
    registry.profiles.push(profile.clone());
    profiles::save_registry(base, &registry)?;
    Ok(profile)
}

pub fn write(conn: &mut Connection, plan: &Plan, rates: &Rates, new: &NewProfile, today: &str) -> Res<()> {
    let tx = conn.transaction().map_err(err)?;
    let has_foreign_keys_on: bool = tx.query_row("PRAGMA foreign_keys", [], |r| r.get(0)).map_err(err)?;
    if !has_foreign_keys_on {
        return Err(NOT_SAVED.into());
    }
    write_settings(&tx, new)?;
    write_currencies(&tx, plan, rates)?;
    let accounts = write_accounts(&tx, plan)?;
    let categories = write_categories(&tx, plan)?;
    for transaction in &plan.transactions {
        let rate = rates.of_transaction(plan, transaction)?.value;
        let id = save_transaction_in(&tx, None, &transaction_input(transaction, &accounts, &categories))?;
        tx.execute("UPDATE transactions SET rate_to_base = ?2 WHERE id = ?1", params![id, rate]).map_err(err)?;
    }
    for budget in &plan.budgets {
        write_budget_in(&tx, &budget.month, categories[budget.category], Some(budget.planned))?;
    }
    if plan.budgets.iter().any(|budget| budget.planned != 0) {
        write_setting(&tx, "module_budget", "1")?;
    }
    if !has_everything(&tx, &plan.summary()).map_err(err)? {
        return Err(NOT_SAVED.into());
    }
    let balances = balances(&tx, plan, &accounts).map_err(err)?;
    let report = report::text(plan, rates, &balances, new.file_name, today, new.language)?;
    tx.execute("INSERT INTO settings (key, value) VALUES (?1, ?2)", params![REPORT_KEY, report]).map_err(err)?;
    tx.commit().map_err(err)
}

fn write_settings(tx: &Connection, new: &NewProfile) -> Res<()> {
    let locale = new.language.locale();
    tx.execute("UPDATE settings SET value = ?1 WHERE key = 'locale'", params![locale]).map_err(err)?;
    tx.execute("INSERT INTO settings (key, value) VALUES (?1, '1')", params![ONBOARDING_KEY]).map_err(err)?;
    property_types::localize_defaults(tx, locale).map_err(err)?;
    property_categories::seed(tx, locale).map_err(err)?;
    db::localize_investment_types(tx, locale).map_err(err)?;
    profiles::write_photo(tx, new.photo())
}

fn write_currencies(tx: &Connection, plan: &Plan, rates: &Rates) -> Res<()> {
    for code in plan.currencies.iter().filter(|code| !db::is_nbp_currency(code)) {
        insert_currency(tx, code, code)?;
    }
    write_base_currency_in(tx, &plan.base_currency)?;
    for currency in &plan.currencies {
        let published = rates.nbp.get(currency).filter(|published| !published.is_empty());
        if let Some(published) = published {
            nbp::save_rates(tx, currency, published)?;
        } else if let Some(rate) = plan.file_rates.get(currency) {
            tx.execute(
                "INSERT INTO exchange_rates (currency, date, rate, source) VALUES (?1, ?2, ?3, 'manual')",
                params![currency, plan.opening_date, rate],
            )
            .map_err(err)?;
        }
    }
    Ok(())
}

fn write_accounts(tx: &Connection, plan: &Plan) -> Res<Vec<i64>> {
    let inputs = plan.accounts.iter().map(|account| AccountInput {
        name: account.name.clone(),
        account_type: account.account_type.into(),
        loan_direction: None,
        counterparty: None,
        due_date: None,
        currency: account.currency.clone(),
        opening_balance: account.opening_balance,
        opening_date: plan.opening_date.clone(),
        notes: account.notes.clone(),
        number: None,
    });
    inputs.map(|input| write_account(tx, None, &input)).collect()
}

fn write_categories(tx: &Connection, plan: &Plan) -> Res<Vec<i64>> {
    plan.categories.iter().map(|category| insert_category(tx, category.kind.code(), &category.name, None, "general")).collect()
}

fn transaction_input(transaction: &PlannedTransaction, accounts: &[i64], categories: &[i64]) -> TransactionInput {
    let movement = &transaction.movement;
    let (kind, to_account_id, amount_to, lines) = match movement.details {
        Details::Entry { kind, category } => {
            let category_id = Some(categories[category]);
            let line = LineInput { id: None, amount: movement.amount, category_id, asset_id: None, increases_asset_value: false, ..Default::default() };
            (kind.code(), None, None, vec![line])
        }
        Details::Transfer { to, amount_to } => ("transfer", Some(accounts[to]), Some(amount_to), Vec::new()),
    };
    TransactionInput {
        kind: kind.into(),
        date: movement.date.clone(),
        description: transaction.description.clone(),
        account_id: accounts[movement.account],
        to_account_id,
        amount: movement.amount,
        amount_to,
        lines,
    }
}

fn has_everything(tx: &Connection, planned: &Summary) -> rusqlite::Result<bool> {
    for (rows, expected) in [
        ("accounts", planned.accounts),
        ("categories WHERE scope = 'general'", planned.categories),
        ("transactions WHERE kind = 'income'", planned.income),
        ("transactions WHERE kind = 'expense'", planned.expenses),
        ("transactions WHERE kind = 'transfer'", planned.transfers),
        ("transaction_lines", planned.income + planned.expenses),
        ("budgets", planned.plans),
    ] {
        let saved: i64 = tx.query_row(&format!("SELECT COUNT(*) FROM {rows}"), [], |r| r.get(0))?;
        if saved != expected as i64 {
            return Ok(false);
        }
    }
    Ok(true)
}

fn balances(tx: &Connection, plan: &Plan, accounts: &[i64]) -> rusqlite::Result<Vec<i64>> {
    let BalanceCheck::Compare(closing) = &plan.balance_check else { return Ok(Vec::new()) };
    let last_day = month_end(&closing.month);
    accounts.iter().map(|id| account_balance(tx, *id, &last_day)).collect()
}
