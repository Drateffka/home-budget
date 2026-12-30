mod app_sides;
mod bank_data;
pub(crate) mod batches;
mod categories;
mod conversions;
mod csv;
mod files;
mod history;
pub(crate) mod links;
mod matching;
pub(crate) mod numbers;
mod opening;
mod parsers;
mod refund_options;
mod repeats;
mod revolut;
mod row_key;
mod save;
pub(crate) mod session;
pub(crate) mod similar;
mod text;
mod transfers;
mod ubs;
mod values;

use crate::commands::{Db, Res, err, with_conn};
use crate::import_rules::{self, RuleInput};
use crate::{maintenance, nbp, profiles};
use bank_data::{BankData, Source};
use categories::{BankCategoryChoice, BankCategoryLink};
use opening::UndoneImport;
use batches::BatchView;
use refund_options::RefundOption;
use repeats::OverlapAnswer;
use rusqlite::Connection;
use save::{RowDecision, SavedImport};
use serde::{Deserialize, Serialize};
use session::{AccountChoices, HiddenRow, Import, ImportView, RowRule};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager, State};

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Bank {
    Erste,
    Alior,
    Pekao,
    Revolut,
    Ubs,
}

impl Bank {
    const ALL: [Bank; 5] = [Bank::Erste, Bank::Alior, Bank::Pekao, Bank::Revolut, Bank::Ubs];

    fn code(self) -> &'static str {
        match self {
            Bank::Erste => "erste",
            Bank::Alior => "alior",
            Bank::Pekao => "pekao",
            Bank::Revolut => "revolut",
            Bank::Ubs => "ubs",
        }
    }

    fn from_code(code: &str) -> Res<Bank> {
        Bank::ALL.into_iter().find(|bank| bank.code() == code).ok_or_else(|| "bank_data_unreadable".into())
    }
}

#[derive(Debug, PartialEq)]
pub struct Reject {
    code: &'static str,
    detail: Option<String>,
}

impl Reject {
    fn file(code: &'static str) -> Reject {
        Reject { code, detail: None }
    }

    fn row(code: &'static str, line: usize) -> Reject {
        Reject { code, detail: Some(line.to_string()) }
    }

    fn other_bank(bank: Bank) -> Reject {
        Reject { code: "bank_file_other_bank", detail: Some(bank.code().to_string()) }
    }

    fn in_file(self, name: &str) -> String {
        match self.detail {
            Some(detail) => format!("{}|{detail}|{name}", self.code),
            None => format!("{}|{name}", self.code),
        }
    }
}

fn begin(db: &Db) -> Res<(String, u64)> {
    let active = db.active.lock().map_err(err)?;
    let profile = active.as_ref().ok_or("no_profile")?.id.clone();
    let token = db.import.lock().map_err(err)?.begin();
    Ok((profile, token))
}

fn load(db: &Db, profile: &str, token: u64, bank: Bank, paths: &[PathBuf], today: &str) -> Res<ImportView> {
    let import = Import::new(bank, files::load(bank, paths)?);
    let active = db.active.lock().map_err(err)?;
    let active = active.as_ref().filter(|active| active.id == profile).ok_or("import_expired")?;
    db.import.lock().map_err(err)?.store(profile, token, import)?.view(&active.conn, token, today)
}

fn with_import<T>(db: &Db, token: u64, run: impl FnOnce(&mut Connection, &mut Import) -> Res<T>) -> Res<T> {
    let mut active = db.active.lock().map_err(err)?;
    let active = active.as_mut().ok_or("no_profile")?;
    let mut sessions = db.import.lock().map_err(err)?;
    run(&mut active.conn, sessions.get(&active.id, token)?)
}

fn change_import(
    db: &Db,
    token: u64,
    today: &str,
    change: impl FnOnce(&mut Connection, &mut Import) -> Res<()>,
) -> Res<ImportView> {
    with_import(db, token, |conn, import| {
        change(conn, import)?;
        import.view(conn, token, today)
    })
}

fn save_accounts(db: &Db, token: u64, choices: &AccountChoices, today: &str) -> Res<ImportView> {
    change_import(db, token, today, |conn, import| import.save_accounts(conn, choices))
}

fn change_row_account(db: &Db, token: u64, row_id: usize, account_id: i64, today: &str) -> Res<ImportView> {
    change_import(db, token, today, |conn, import| import.change_row_account(conn, row_id, account_id, today))
}

fn restore_row(db: &Db, token: u64, row_id: usize, restored: bool, today: &str) -> Res<ImportView> {
    change_import(db, token, today, |conn, import| import.restore_row(conn, row_id, restored, today))
}

fn answer_overlap(db: &Db, token: u64, row_id: usize, answer: Option<OverlapAnswer>, today: &str) -> Res<ImportView> {
    change_import(db, token, today, |conn, import| import.answer_overlap(conn, row_id, answer, today))
}

fn choose_opening(db: &Db, token: u64, account_id: i64, chosen: bool, today: &str) -> Res<ImportView> {
    change_import(db, token, today, |conn, import| import.choose_opening(conn, account_id, chosen))
}

fn choose_bank_category(db: &Db, token: u64, name_key: &str, choice: BankCategoryChoice, today: &str) -> Res<ImportView> {
    change_import(db, token, today, |conn, import| import.choose_bank_category(conn, name_key, choice))
}

fn save_rule(db: &Db, token: u64, id: Option<i64>, rule: RuleInput) -> Res<Vec<RowRule>> {
    with_import(db, token, |conn, import| import_rules::save_and(conn, id, &[rule], |conn| import.row_rules(conn)))
}

fn pick_files(app: &AppHandle, bank: Bank) -> Res<Vec<PathBuf>> {
    if let Some(paths) = profiles::e2e_dialog_paths() {
        return Ok(paths);
    }
    let directory = app.path().download_dir().ok().filter(|dir: &PathBuf| Path::is_dir(dir));
    let directory = directory.map_or_else(|| maintenance::files_root(app), Ok)?;
    profiles::file_dialog(app, directory, (bank.code(), files::extensions(bank)), profiles::FileChoice::OpenMany)
}

#[tauri::command]
pub async fn start_bank_import(app: AppHandle, state: State<'_, Db>, bank: Bank, today: String) -> Res<Option<ImportView>> {
    let (profile, token) = begin(&state)?;
    let paths = pick_files(&app, bank)?;
    if paths.is_empty() {
        return Ok(None);
    }
    load(&state, &profile, token, bank, &paths, &today).map(Some)
}

#[tauri::command]
pub async fn bank_import(state: State<'_, Db>, token: u64, today: String) -> Res<ImportView> {
    with_import(&state, token, |conn, import| import.view(conn, token, &today))
}

#[tauri::command]
pub async fn save_import_accounts(state: State<'_, Db>, token: u64, choices: AccountChoices, today: String) -> Res<ImportView> {
    save_accounts(&state, token, &choices, &today)
}

#[tauri::command]
pub async fn change_import_row_account(
    state: State<'_, Db>,
    token: u64,
    row_id: usize,
    account_id: i64,
    today: String,
) -> Res<ImportView> {
    change_row_account(&state, token, row_id, account_id, &today)
}

#[tauri::command]
pub async fn hidden_import_rows(state: State<'_, Db>, token: u64) -> Res<Vec<HiddenRow>> {
    with_import(&state, token, |conn, import| import.hidden_rows(conn))
}

#[tauri::command]
pub async fn restore_import_row(state: State<'_, Db>, token: u64, row_id: usize, restored: bool, today: String) -> Res<ImportView> {
    restore_row(&state, token, row_id, restored, &today)
}

#[tauri::command]
pub async fn choose_import_opening(state: State<'_, Db>, token: u64, account_id: i64, chosen: bool, today: String) -> Res<ImportView> {
    choose_opening(&state, token, account_id, chosen, &today)
}

#[tauri::command]
pub async fn choose_import_bank_category(
    state: State<'_, Db>,
    token: u64,
    name_key: String,
    choice: BankCategoryChoice,
    today: String,
) -> Res<ImportView> {
    choose_bank_category(&state, token, &name_key, choice, &today)
}

#[tauri::command]
pub fn list_bank_categories(state: State<Db>) -> Res<Vec<BankCategoryLink>> {
    with_conn(&state, |conn| categories::list(conn))
}

#[tauri::command]
pub fn update_bank_category(state: State<Db>, bank: Bank, name_key: String, category_id: Option<i64>) -> Res<()> {
    with_conn(&state, |conn| categories::update(conn, bank, &name_key, category_id))
}

#[tauri::command]
pub fn delete_bank_category(state: State<Db>, bank: Bank, name_key: String) -> Res<()> {
    with_conn(&state, |conn| categories::delete(conn, bank, &name_key))
}

#[tauri::command]
pub async fn answer_import_overlap(
    state: State<'_, Db>,
    token: u64,
    row_id: usize,
    answer: Option<OverlapAnswer>,
    today: String,
) -> Res<ImportView> {
    answer_overlap(&state, token, row_id, answer, &today)
}

#[tauri::command]
pub async fn import_refund_options(
    state: State<'_, Db>,
    token: u64,
    row_id: usize,
    query: String,
    today: String,
    limit: usize,
) -> Res<Vec<RefundOption>> {
    with_import(&state, token, |conn, import| refund_options::find(import, conn, row_id, &query, &today, limit))
}

#[tauri::command]
pub async fn similar_import_rows(state: State<'_, Db>, token: u64, row_id: usize, text: String) -> Res<Option<Vec<usize>>> {
    with_import(&state, token, |_, import| similar::find(import, row_id, &text))
}

#[tauri::command]
pub async fn save_rule_in_import(state: State<'_, Db>, token: u64, id: Option<i64>, rule: RuleInput) -> Res<Vec<RowRule>> {
    save_rule(&state, token, id, rule)
}

#[tauri::command]
pub async fn save_bank_import(state: State<'_, Db>, token: u64, decisions: Vec<RowDecision>, today: String) -> Res<SavedImport> {
    save::save_import(&state, token, &decisions, &today, nbp::download)
}

#[tauri::command]
pub fn list_bank_imports(state: State<Db>) -> Res<Vec<BatchView>> {
    with_conn(&state, |conn| batches::list(conn))
}

#[tauri::command]
pub async fn undo_bank_import(state: State<'_, Db>, id: i64) -> Res<UndoneImport> {
    batches::undo_import(&state, id)
}

#[tauri::command]
pub fn transaction_bank_data(state: State<Db>, transaction_id: i64) -> Res<Vec<BankData>> {
    with_conn(&state, |conn| bank_data::read(conn, Source::Transaction, transaction_id))
}

#[tauri::command]
pub fn refund_bank_data(state: State<Db>, refund_id: i64) -> Res<Vec<BankData>> {
    with_conn(&state, |conn| bank_data::read(conn, Source::Refund, refund_id))
}

#[tauri::command]
pub fn cancel_bank_import(state: State<Db>, token: u64) -> Res<()> {
    state.import.lock().map_err(err)?.cancel(token);
    Ok(())
}

#[tauri::command]
pub fn account_number(state: State<Db>, id: i64) -> Res<Option<String>> {
    with_conn(&state, |conn| numbers::saved_number(conn, id))
}

#[cfg(test)]
pub(crate) mod tests;
