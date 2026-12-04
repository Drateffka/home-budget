use super::reader;
use super::plan::{self, Plan, Summary};
use super::rates;
use super::report::Language;
use super::save::{self, NewProfile};
use super::{REPORT_KEY, read_file, read_workbook};
use crate::commands::{Db, Res, err, with_conn};
use crate::maintenance::{self, DailyBackup};
use crate::nbp::{self, RateRequest, Unreachable};
use crate::profiles::{self, FileChoice, Profile};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Emitter, State};

const RUNNING: &str = "excel_import_running";
const EXPIRED: &str = "excel_import_expired";
const PROGRESS_EVENT: &str = "excel-import-progress";
const NAME_LENGTH: usize = 40;
const EXCEL_FILTER: (&str, &[&str]) = ("Excel", &["xlsx"]);
const TEXT_FILTER: (&str, &[&str]) = ("Text", &["txt"]);
const REPORT_FILE: &str = "excel-import-report.txt";

#[derive(Default)]
pub struct ExcelImport {
    chosen: Mutex<Chosen>,
    is_running: AtomicBool,
}

#[derive(Default)]
struct Chosen {
    last_token: u64,
    file: Option<ChosenFile>,
}

struct ChosenFile {
    token: u64,
    file_name: String,
    plan: Plan,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct ExcelSummary {
    pub token: u64,
    pub name: String,
    pub counts: Summary,
    pub warnings: Vec<String>,
    pub asks_nbp: bool,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct ExcelImported {
    pub profile: Profile,
    pub report: Option<String>,
    pub backup: Option<DailyBackup>,
    pub open_error: Option<String>,
}

pub struct ProfileChoice<'a> {
    pub name: &'a str,
    pub avatar: &'a str,
    pub photo: Option<&'a [u8]>,
    pub language: Language,
}

struct Running<'a>(&'a AtomicBool);

impl Drop for Running<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

impl ExcelImport {
    fn start(&self) -> Res<Running<'_>> {
        if self.is_running.swap(true, Ordering::SeqCst) {
            return Err(RUNNING.into());
        }
        Ok(Running(&self.is_running))
    }

    pub fn choose(&self, path: &Path, language: Language, today: &str) -> Res<ExcelSummary> {
        let _running = self.start()?;
        self.chosen.lock().map_err(err)?.file = None;
        let plan = plan_of(path, today)?;
        let file_name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        let name = path.file_stem().map(|stem| stem.to_string_lossy().chars().take(NAME_LENGTH).collect()).unwrap_or_default();
        let mut chosen = self.chosen.lock().map_err(err)?;
        chosen.last_token += 1;
        let token = chosen.last_token;
        let summary = ExcelSummary { token, name, counts: plan.summary(), warnings: language.before_import(&plan), asks_nbp: rates::asks_nbp(&plan) };
        chosen.file = Some(ChosenFile { token, file_name, plan });
        Ok(summary)
    }

    pub fn import(
        &self,
        db: &Db,
        root: &Path,
        token: u64,
        choice: &ProfileChoice,
        today: &str,
        fetch: impl Fn(&RateRequest) -> Result<Option<String>, Unreachable>,
        progress: impl Fn(usize, usize),
    ) -> Res<ExcelImported> {
        let _running = self.start()?;
        let file = self.take(token)?;
        let ProfileChoice { name, avatar, photo, language } = *choice;
        let new = NewProfile { name, avatar, photo, language, file_name: &file.file_name };
        let profile = match save::import(&db.base, &file.plan, &new, today, fetch, progress) {
            Ok(profile) => profile,
            Err(code) => {
                self.chosen.lock().map_err(err)?.file = Some(file);
                return Err(code);
            }
        };
        let report = profiles::read_only(&profiles::profile_db_path(&db.base, &profile.id)).and_then(|conn| stored_report(&conn));
        let opened = profiles::open_active(db, root, &profile.id);
        let (backup, open_error) = match opened {
            Ok(backup) => (Some(backup), None),
            Err(code) => (None, Some(code)),
        };
        Ok(ExcelImported { profile, report: report.ok().flatten(), backup, open_error })
    }

    fn take(&self, token: u64) -> Res<ChosenFile> {
        let mut chosen = self.chosen.lock().map_err(err)?;
        match chosen.file.take() {
            Some(file) if file.token == token => Ok(file),
            other => {
                chosen.file = other;
                Err(EXPIRED.into())
            }
        }
    }

    pub fn cancel(&self, token: u64) -> Res<()> {
        let mut chosen = self.chosen.lock().map_err(err)?;
        if chosen.file.as_ref().is_some_and(|file| file.token == token) {
            chosen.file = None;
        }
        Ok(())
    }

    #[cfg(test)]
    pub fn has_plan(&self) -> bool {
        self.chosen.lock().unwrap().file.is_some()
    }
}

pub fn plan_of(path: &Path, today: &str) -> Res<Plan> {
    let workbook = read_workbook(&read_file(path)?)?;
    plan::make(&reader::budget_of(&workbook)?, today)
}

pub fn stored_report(conn: &Connection) -> Res<Option<String>> {
    conn.query_row("SELECT value FROM settings WHERE key = ?1", params![REPORT_KEY], |r| r.get(0)).optional().map_err(err)
}

fn with_text_extension(path: PathBuf) -> PathBuf {
    if path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("txt")) {
        path
    } else {
        PathBuf::from(format!("{}.txt", path.to_string_lossy()))
    }
}

#[tauri::command]
pub async fn choose_excel_file(app: AppHandle, state: State<'_, ExcelImport>, locale: String, today: String) -> Res<Option<ExcelSummary>> {
    let path = match profiles::e2e_dialog_path() {
        Some(path) => path,
        None => match profiles::file_dialog(&app, maintenance::files_root(&app)?, EXCEL_FILTER, FileChoice::Open)?.pop() {
            Some(path) => path,
            None => return Ok(None),
        },
    };
    state.choose(&path, Language::of_locale(&locale), &today).map(Some)
}

#[tauri::command]
pub async fn import_excel_file(
    app: AppHandle,
    db: State<'_, Db>,
    state: State<'_, ExcelImport>,
    token: u64,
    name: String,
    avatar: String,
    photo: Option<Vec<u8>>,
    locale: String,
    today: String,
) -> Res<ExcelImported> {
    let root = maintenance::files_root(&app)?;
    let choice = ProfileChoice { name: &name, avatar: &avatar, photo: photo.as_deref(), language: Language::of_locale(&locale) };
    let progress = |done: usize, all: usize| {
        let _ = app.emit(PROGRESS_EVENT, [done, all]);
    };
    state.import(&db, &root, token, &choice, &today, nbp::try_download, progress)
}

#[tauri::command]
pub fn cancel_excel_import(state: State<ExcelImport>, token: u64) -> Res<()> {
    state.cancel(token)
}

#[tauri::command]
pub fn excel_import_report(db: State<Db>) -> Res<Option<String>> {
    with_conn(&db, |conn| stored_report(conn))
}

#[tauri::command]
pub async fn save_excel_report(app: AppHandle, db: State<'_, Db>, text: String) -> Res<Option<String>> {
    let target = match profiles::e2e_dialog_path() {
        Some(path) => path,
        None => {
            let id = db.active.lock().map_err(err)?.as_ref().map(|active| active.id.clone()).ok_or("no_profile")?;
            let directory = maintenance::app_folder(&app, &id, "export")?;
            match profiles::file_dialog(&app, directory, TEXT_FILTER, FileChoice::Save(REPORT_FILE.into()))?.pop() {
                Some(path) => with_text_extension(path),
                None => return Ok(None),
            }
        }
    };
    fs::write(&target, text).map_err(err)?;
    Ok(Some(target.to_string_lossy().into_owned()))
}
