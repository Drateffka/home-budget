use crate::commands::{Active, Db, ONBOARDING_KEY, Res, err, read_settings};
use crate::{db, maintenance};
use rusqlite::{Connection, OpenFlags, params};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Manager, State};
use std::future::Future;
use std::pin::Pin;

pub const AVATARS: &[&str] = &["odi-sage", "odi-blue", "odi-plum", "odi-terracotta", "odi-graphite", "odi-mustard", "initials"];
const REGISTRY_FILE: &str = "profiles.json";
const DB_FILE: &str = "budget.db";
const EXPORT_EXTENSION: &str = "bbb";
const EXPECTED_TABLES: &[&str] = &["settings", "currencies", "accounts", "categories", "transactions", "transaction_lines"];
const STORED_NAME: &str = "profile_name";
const STORED_AVATAR: &str = "profile_avatar";

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub avatar: String,
    pub created: String,
}

fn show_picker_default() -> bool {
    true
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct Registry {
    #[serde(default)]
    pub profiles: Vec<Profile>,
    #[serde(default)]
    pub last_profile: Option<String>,
    #[serde(default = "show_picker_default")]
    pub show_picker: bool,
}

impl Default for Registry {
    fn default() -> Self {
        Registry { profiles: Vec::new(), last_profile: None, show_picker: true }
    }
}

pub fn registry_path(base: &Path) -> PathBuf {
    base.join(REGISTRY_FILE)
}

pub fn profile_db_path(base: &Path, id: &str) -> PathBuf {
    base.join("profiles").join(id).join(DB_FILE)
}

pub fn load_registry(base: &Path) -> Res<Registry> {
    match fs::read_to_string(registry_path(base)) {
        Ok(text) => serde_json::from_str(&text).map_err(err),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Registry::default()),
        Err(e) => Err(err(e)),
    }
}

pub fn save_registry(base: &Path, registry: &Registry) -> Res<()> {
    fs::create_dir_all(base).map_err(err)?;
    let target = registry_path(base);
    let temp = base.join(format!("{REGISTRY_FILE}.tmp"));
    fs::write(&temp, serde_json::to_string_pretty(registry).map_err(err)?).map_err(err)?;
    fs::rename(&temp, &target).map_err(err)
}

fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.to_lowercase().chars() {
        let mapped = match c {
            'ą' => 'a',
            'ć' => 'c',
            'ę' => 'e',
            'ł' => 'l',
            'ń' => 'n',
            'ó' => 'o',
            'ś' => 's',
            'ź' | 'ż' => 'z',
            c if c.is_ascii_alphanumeric() => c,
            _ => '-',
        };
        if mapped != '-' || !out.ends_with('-') {
            out.push(mapped);
        }
        if out.len() >= 20 {
            break;
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() { "profile".into() } else { trimmed }
}

fn base36(mut value: u128) -> String {
    const DIGITS: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut out = Vec::new();
    while value > 0 {
        out.push(DIGITS[(value % 36) as usize]);
        value /= 36;
    }
    out.reverse();
    String::from_utf8(out).unwrap_or_default()
}

fn new_id(base: &Path, registry: &Registry, name: &str) -> String {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let mut counter: u128 = 0;
    loop {
        let suffix = base36(nanos + counter);
        let id = format!("{}-{}", slug(name), &suffix[suffix.len().saturating_sub(8)..]);
        let taken = registry.profiles.iter().any(|p| p.id == id) || base.join("profiles").join(&id).exists();
        if !taken {
            return id;
        }
        counter += 1;
    }
}

fn now(conn: &Connection) -> rusqlite::Result<String> {
    conn.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%S', 'now', 'localtime')", [], |r| r.get(0))
}

fn default_name(locale: &str) -> &'static str {
    if locale == "en" { "My budget" } else { "Mój budżet" }
}

fn check(name: &str, avatar: &str) -> Res<String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("name_required".into());
    }
    if !AVATARS.contains(&avatar) {
        return Err("invalid_avatar".into());
    }
    Ok(name.to_string())
}

fn move_legacy_backups(root: &Path, id: &str) {
    let legacy = root.join("Bad Boy Budget").join("backups");
    let Ok(entries) = fs::read_dir(&legacy) else {
        return;
    };
    let files: Vec<PathBuf> =
        entries.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.is_file() && p.extension().is_some_and(|x| x == "db")).collect();
    if files.is_empty() {
        return;
    }
    let target = maintenance::folder_in(root, id, "backups");
    if fs::create_dir_all(&target).is_err() {
        return;
    }
    for file in files {
        if let Some(name) = file.file_name() {
            let _ = fs::rename(&file, target.join(name));
        }
    }
}

pub fn migrate_legacy(base: &Path, root: &Path) -> Res<Option<String>> {
    let legacy = base.join(DB_FILE);
    if !legacy.is_file() || registry_path(base).exists() {
        return Ok(None);
    }
    let (locale, created) = {
        let conn = db::open(&legacy).map_err(err)?;
        let locale = read_settings(&conn).map_err(err)?.get("locale").cloned().unwrap_or_else(|| "pl".into());
        db::seed_categories(&conn, &locale).map_err(err)?;
        conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);").map_err(err)?;
        (locale, now(&conn).map_err(err)?)
    };
    let mut registry = Registry::default();
    let name = default_name(&locale);
    let id = new_id(base, &registry, name);
    let target = profile_db_path(base, &id);
    fs::create_dir_all(target.parent().ok_or("not_found")?).map_err(err)?;
    fs::rename(&legacy, &target).map_err(err)?;
    for suffix in ["-wal", "-shm"] {
        let from = PathBuf::from(format!("{}{suffix}", legacy.to_string_lossy()));
        if from.exists() {
            fs::rename(&from, PathBuf::from(format!("{}{suffix}", target.to_string_lossy()))).map_err(err)?;
        }
    }
    registry.profiles.push(Profile { id: id.clone(), name: name.into(), avatar: "odi-sage".into(), created });
    registry.last_profile = Some(id.clone());
    save_registry(base, &registry)?;
    move_legacy_backups(root, &id);
    Ok(Some(id))
}

pub fn create(base: &Path, name: &str, avatar: &str, locale: &str) -> Res<Profile> {
    let name = check(name, avatar)?;
    let locale = if locale == "en" { "en" } else { "pl" };
    let mut registry = load_registry(base)?;
    let id = new_id(base, &registry, &name);
    let path = profile_db_path(base, &id);
    fs::create_dir_all(path.parent().ok_or("not_found")?).map_err(err)?;
    let conn = db::open(&path).map_err(err)?;
    conn.execute("UPDATE settings SET value = ?1 WHERE key = 'locale'", params![locale]).map_err(err)?;
    conn.execute("INSERT OR REPLACE INTO settings (key, value) VALUES (?1, '0')", params![ONBOARDING_KEY]).map_err(err)?;
    db::seed_categories(&conn, locale).map_err(err)?;
    let profile = Profile { id, name, avatar: avatar.into(), created: now(&conn).map_err(err)? };
    registry.profiles.push(profile.clone());
    save_registry(base, &registry)?;
    Ok(profile)
}

pub fn open(base: &Path, id: &str) -> Res<Active> {
    let mut registry = load_registry(base)?;
    if !registry.profiles.iter().any(|p| p.id == id) {
        return Err("not_found".into());
    }
    let path = profile_db_path(base, id);
    if !path.is_file() {
        return Err("profile_missing".into());
    }
    let conn = db::open(&path).map_err(err)?;
    registry.last_profile = Some(id.to_string());
    save_registry(base, &registry)?;
    Ok(Active { id: id.to_string(), path, conn })
}

pub fn rename(base: &Path, id: &str, name: &str, avatar: &str) -> Res<Profile> {
    let name = check(name, avatar)?;
    let mut registry = load_registry(base)?;
    let profile = registry.profiles.iter_mut().find(|p| p.id == id).ok_or("not_found")?;
    profile.name = name;
    profile.avatar = avatar.into();
    let updated = profile.clone();
    save_registry(base, &registry)?;
    Ok(updated)
}

fn profile_locale(base: &Path, id: &str) -> Option<String> {
    let conn = Connection::open_with_flags(profile_db_path(base, id), OpenFlags::SQLITE_OPEN_READ_ONLY).ok()?;
    read_settings(&conn).ok()?.get("locale").cloned()
}

fn invalid_file() -> String {
    "invalid_profile_file".into()
}

fn read_only(path: &Path) -> Res<Connection> {
    Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(err)
}

pub fn export_to(source: &Connection, target: &Path, profile: &Profile) -> Res<()> {
    let temp = PathBuf::from(format!("{}.part", target.to_string_lossy()));
    let _ = fs::remove_file(&temp);
    let written = (|| -> rusqlite::Result<()> {
        source.execute("VACUUM INTO ?1", params![temp.to_string_lossy()])?;
        let copy = Connection::open(&temp)?;
        for (key, value) in [(STORED_NAME, &profile.name), (STORED_AVATAR, &profile.avatar)] {
            copy.execute(
                "INSERT INTO settings (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![key, value],
            )?;
        }
        Ok(())
    })();
    if let Err(e) = written {
        let _ = fs::remove_file(&temp);
        return Err(err(e));
    }
    fs::rename(&temp, target).map_err(err)
}

pub fn export(base: &Path, id: &str, active: Option<&Active>, target: &Path) -> Res<()> {
    let registry = load_registry(base)?;
    let profile = registry.profiles.iter().find(|p| p.id == id).ok_or("not_found")?;
    match active.filter(|a| a.id == id) {
        Some(active) => export_to(&active.conn, target, profile),
        None => {
            let path = profile_db_path(base, id);
            if !path.is_file() {
                return Err("profile_missing".into());
            }
            export_to(&read_only(&path)?, target, profile)
        }
    }
}

#[derive(Serialize, Debug, PartialEq)]
pub struct ImportCandidate {
    path: String,
    name: String,
    avatar: String,
}

pub fn inspect(path: &Path) -> Res<ImportCandidate> {
    if !path.is_file() {
        return Err(invalid_file());
    }
    let conn = read_only(path).map_err(|_| invalid_file())?;
    let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).map_err(|_| invalid_file())?;
    if version > db::schema_version() {
        return Err("profile_file_too_new".into());
    }
    let mut found = 0;
    for table in EXPECTED_TABLES {
        let exists: i64 = conn
            .query_row("SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1", params![table], |r| r.get(0))
            .map_err(|_| invalid_file())?;
        found += exists;
    }
    if version < 1 || found != EXPECTED_TABLES.len() as i64 {
        return Err(invalid_file());
    }
    let settings = read_settings(&conn).map_err(|_| invalid_file())?;
    let stem = path.file_stem().map(|s| s.to_string_lossy().trim().to_string()).unwrap_or_default();
    let name = settings.get(STORED_NAME).map(|n| n.trim().to_string()).filter(|n| !n.is_empty()).unwrap_or(stem);
    let avatar = settings.get(STORED_AVATAR).filter(|a| AVATARS.contains(&a.as_str())).cloned().unwrap_or_else(|| "odi-sage".into());
    Ok(ImportCandidate { path: path.to_string_lossy().into_owned(), name: name.chars().take(40).collect(), avatar })
}

fn copy_into(source: &Path, target: &Path) -> Res<String> {
    read_only(source)?.execute("VACUUM INTO ?1", params![target.to_string_lossy()]).map_err(err)?;
    let conn = db::open(target).map_err(err)?;
    conn.execute(
        "DELETE FROM settings WHERE key IN (?1, ?2, ?3, ?4)",
        params![STORED_NAME, STORED_AVATAR, ONBOARDING_KEY, maintenance::BACKUP_DIR_KEY],
    )
    .map_err(err)?;
    let locale = read_settings(&conn).map_err(err)?.get("locale").cloned().unwrap_or_else(|| "pl".into());
    db::seed_categories(&conn, &locale).map_err(err)?;
    now(&conn).map_err(err)
}

pub fn import(base: &Path, source: &Path, name: &str, avatar: &str) -> Res<Profile> {
    let name = check(name, avatar)?;
    inspect(source)?;
    let mut registry = load_registry(base)?;
    let id = new_id(base, &registry, &name);
    let target = profile_db_path(base, &id);
    let folder = target.parent().ok_or("not_found")?.to_path_buf();
    fs::create_dir_all(&folder).map_err(err)?;
    let created = match copy_into(source, &target) {
        Ok(created) => created,
        Err(e) => {
            let _ = fs::remove_dir_all(&folder);
            return Err(e);
        }
    };
    let profile = Profile { id, name, avatar: avatar.into(), created };
    registry.profiles.push(profile.clone());
    save_registry(base, &registry)?;
    Ok(profile)
}

pub fn delete(base: &Path, root: &Path, id: &str, active: &mut Option<Active>) -> Res<Option<PathBuf>> {
    let mut registry = load_registry(base)?;
    if !registry.profiles.iter().any(|p| p.id == id) {
        return Err("not_found".into());
    }
    let path = profile_db_path(base, id);
    let last_backup = |conn: &Connection| -> Res<PathBuf> {
        let backups = maintenance::backup_folder_in(root, id, conn)
            .or_else(|_| {
                let fallback = maintenance::folder_in(root, id, "backups");
                fs::create_dir_all(&fallback).map(|_| fallback).map_err(err)
            })?;
        maintenance::write_backup(conn, &backups, "-before-delete")
    };
    let backup = match active.as_ref().filter(|a| a.id == id) {
        Some(open) => Some(last_backup(&open.conn)?),
        None if path.is_file() => Some(last_backup(&Connection::open(&path).map_err(err)?)?),
        None => None,
    };
    if active.as_ref().is_some_and(|a| a.id == id) {
        *active = None;
    }
    let folder = base.join("profiles").join(id);
    if folder.exists() {
        fs::remove_dir_all(&folder).map_err(err)?;
    }
    registry.profiles.retain(|p| p.id != id);
    if registry.last_profile.as_deref() == Some(id) {
        registry.last_profile = None;
    }
    save_registry(base, &registry)?;
    Ok(backup)
}

pub fn e2e_dialog_path() -> Option<PathBuf> {
    db::data_dir_override()?;
    std::env::var_os("BBB_E2E_DIALOG_PATH").filter(|p| !p.is_empty()).map(PathBuf::from)
}

type PickedFile = Pin<Box<dyn Future<Output = Option<rfd::FileHandle>> + Send>>;

fn file_dialog(app: &AppHandle, directory: PathBuf, save_as: Option<String>) -> Res<Option<PathBuf>> {
    let (sender, receiver) = std::sync::mpsc::channel();
    let window = app.get_webview_window("main");
    app.run_on_main_thread(move || {
        let mut dialog = rfd::AsyncFileDialog::new().set_directory(&directory).add_filter("Bad Boy Budget", &[EXPORT_EXTENSION]);
        if let Some(window) = &window {
            dialog = dialog.set_parent(window);
        }
        let picked: PickedFile = match save_as {
            Some(name) => Box::pin(dialog.set_file_name(name).save_file()),
            None => Box::pin(dialog.pick_file()),
        };
        std::thread::spawn(move || {
            let _ = sender.send(tauri::async_runtime::block_on(picked).map(|file| file.path().to_path_buf()));
        });
    })
    .map_err(err)?;
    receiver.recv().map_err(err)
}

pub fn folder_dialog(app: &AppHandle, directory: PathBuf) -> Res<Option<PathBuf>> {
    let (sender, receiver) = std::sync::mpsc::channel();
    let window = app.get_webview_window("main");
    app.run_on_main_thread(move || {
        let mut dialog = rfd::AsyncFileDialog::new().set_directory(&directory);
        if let Some(window) = &window {
            dialog = dialog.set_parent(window);
        }
        let picked: PickedFile = Box::pin(dialog.pick_folder());
        std::thread::spawn(move || {
            let _ = sender.send(tauri::async_runtime::block_on(picked).map(|folder| folder.path().to_path_buf()));
        });
    })
    .map_err(err)?;
    receiver.recv().map_err(err)
}

fn file_name_for(name: &str) -> String {
    let cleaned: String = name.chars().map(|c| if c.is_control() || "\\/:*?\"<>|".contains(c) { '-' } else { c }).collect();
    let cleaned = cleaned.trim().trim_matches('.').to_string();
    format!("{}.{EXPORT_EXTENSION}", if cleaned.is_empty() { "profile" } else { &cleaned })
}

fn with_extension(path: PathBuf) -> PathBuf {
    if path.extension().is_some_and(|x| x.eq_ignore_ascii_case(EXPORT_EXTENSION)) {
        path
    } else {
        PathBuf::from(format!("{}.{EXPORT_EXTENSION}", path.to_string_lossy()))
    }
}

#[derive(Serialize)]
pub struct ProfilesState {
    profiles: Vec<Profile>,
    last_profile: Option<String>,
    show_picker: bool,
    active: Option<String>,
    last_locale: Option<String>,
}

#[tauri::command]
pub fn list_profiles(state: State<Db>) -> Res<ProfilesState> {
    let registry = load_registry(&state.base)?;
    let last_profile = registry.last_profile.filter(|id| registry.profiles.iter().any(|p| &p.id == id));
    let active = state.active.lock().map_err(err)?.as_ref().map(|a| a.id.clone());
    let last_locale = last_profile.as_deref().and_then(|id| profile_locale(&state.base, id));
    Ok(ProfilesState { profiles: registry.profiles, last_profile, show_picker: registry.show_picker, active, last_locale })
}

#[tauri::command]
pub fn create_profile(state: State<Db>, name: String, avatar: String, locale: String) -> Res<Profile> {
    create(&state.base, &name, &avatar, &locale)
}

#[tauri::command]
pub fn open_profile(app: AppHandle, state: State<Db>, id: String) -> Res<maintenance::DailyBackup> {
    let mut active = state.active.lock().map_err(err)?;
    *active = None;
    state.undo.lock().map_err(err)?.clear();
    let opened = open(&state.base, &id)?;
    let backup = maintenance::daily_backup(&app, &opened.id, &opened.conn);
    *active = Some(opened);
    Ok(backup)
}

#[tauri::command]
pub fn rename_profile(state: State<Db>, id: String, name: String, avatar: String) -> Res<Profile> {
    rename(&state.base, &id, &name, &avatar)
}

#[tauri::command]
pub fn set_show_picker(state: State<Db>, show: bool) -> Res<()> {
    let mut registry = load_registry(&state.base)?;
    registry.show_picker = show;
    save_registry(&state.base, &registry)
}

#[tauri::command]
pub async fn export_profile(app: AppHandle, state: State<'_, Db>, id: String) -> Res<Option<String>> {
    let registry = load_registry(&state.base)?;
    let profile = registry.profiles.iter().find(|p| p.id == id).ok_or("not_found")?;
    let target = match e2e_dialog_path() {
        Some(path) => path,
        None => {
            let directory = maintenance::app_folder(&app, &id, "export")?;
            match file_dialog(&app, directory, Some(file_name_for(&profile.name)))? {
                Some(path) => with_extension(path),
                None => return Ok(None),
            }
        }
    };
    let active = state.active.lock().map_err(err)?;
    export(&state.base, &id, active.as_ref(), &target)?;
    Ok(Some(target.to_string_lossy().into_owned()))
}

#[tauri::command]
pub async fn pick_import_file(app: AppHandle) -> Res<Option<ImportCandidate>> {
    let path = match e2e_dialog_path() {
        Some(path) => path,
        None => {
            let root = maintenance::files_root(&app)?;
            let exports = root.join("Bad Boy Budget").join("export");
            let directory = if exports.is_dir() { exports } else { root };
            match file_dialog(&app, directory, None)? {
                Some(path) => path,
                None => return Ok(None),
            }
        }
    };
    inspect(&path).map(Some)
}

#[tauri::command]
pub fn import_profile(state: State<Db>, path: String, name: String, avatar: String) -> Res<Profile> {
    import(&state.base, Path::new(&path), &name, &avatar)
}

#[tauri::command]
pub fn delete_profile(app: AppHandle, state: State<Db>, id: String) -> Res<Option<String>> {
    let root = maintenance::files_root(&app)?;
    let mut active = state.active.lock().map_err(err)?;
    let backup = delete(&state.base, &root, &id, &mut active)?;
    if active.is_none() {
        state.undo.lock().map_err(err)?.clear();
    }
    Ok(backup.map(|p| p.to_string_lossy().into_owned()))
}

#[tauri::command]
pub fn close_profile(state: State<Db>) -> Res<()> {
    let mut active = state.active.lock().map_err(err)?;
    *active = None;
    state.undo.lock().map_err(err)?.clear();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::needs_onboarding;

    fn temp_base(name: &str) -> PathBuf {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("bbb-profiles-{name}-{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn registry_round_trip_and_defaults() {
        let base = temp_base("registry");
        assert_eq!(load_registry(&base).unwrap(), Registry::default());
        let registry = Registry {
            profiles: vec![Profile { id: "anna-1".into(), name: "Anna".into(), avatar: "odi-plum".into(), created: "2026-11-28T10:00:00".into() }],
            last_profile: Some("anna-1".into()),
            show_picker: false,
        };
        save_registry(&base, &registry).unwrap();
        assert_eq!(load_registry(&base).unwrap(), registry);
        fs::write(registry_path(&base), r#"{"profiles":[]}"#).unwrap();
        let partial = load_registry(&base).unwrap();
        assert!(partial.show_picker);
        assert_eq!(partial.last_profile, None);
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn ids_are_filesystem_safe_and_unique() {
        let base = temp_base("ids");
        let mut registry = Registry::default();
        let first = new_id(&base, &registry, "Mój budżet / Żółw?");
        assert!(first.starts_with("moj-budzet-zolw-"));
        assert!(first.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'));
        registry.profiles.push(Profile { id: first.clone(), name: String::new(), avatar: "initials".into(), created: String::new() });
        assert_ne!(new_id(&base, &registry, "Mój budżet / Żółw?"), first);
        assert!(new_id(&base, &registry, "???").starts_with("profile-"));
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn legacy_database_becomes_the_first_profile() {
        let base = temp_base("legacy");
        {
            let conn = db::open(&base.join(DB_FILE)).unwrap();
            conn.execute("UPDATE settings SET value = 'en' WHERE key = 'locale'", []).unwrap();
            db::seed_categories(&conn, "en").unwrap();
            conn.execute(
                "INSERT INTO accounts (name, type, currency, opening_balance, opening_date) VALUES ('PKO', 'current', 'PLN', 5000, '2026-01-01')",
                [],
            )
            .unwrap();
        }
        let id = migrate_legacy(&base, &base).unwrap().unwrap();
        assert!(!base.join(DB_FILE).exists());
        assert!(!base.join("budget.db-wal").exists());
        let registry = load_registry(&base).unwrap();
        assert_eq!(registry.profiles.len(), 1);
        assert_eq!(registry.profiles[0].name, "My budget");
        assert_eq!(registry.last_profile.as_deref(), Some(id.as_str()));
        assert!(registry.show_picker);
        let active = open(&base, &id).unwrap();
        let balance: i64 = active.conn.query_row("SELECT opening_balance FROM accounts WHERE name = 'PKO'", [], |r| r.get(0)).unwrap();
        assert_eq!(balance, 5000);
        drop(active);
        assert_eq!(migrate_legacy(&base, &base).unwrap(), None);
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn polish_legacy_database_gets_polish_name() {
        let base = temp_base("legacy-pl");
        db::open(&base.join(DB_FILE)).unwrap();
        migrate_legacy(&base, &base).unwrap().unwrap();
        let registry = load_registry(&base).unwrap();
        assert_eq!(registry.profiles[0].name, "Mój budżet");
        let conn = Connection::open(profile_db_path(&base, &registry.profiles[0].id)).unwrap();
        let categories: i64 = conn.query_row("SELECT COUNT(*) FROM categories WHERE name = 'Jedzenie'", [], |r| r.get(0)).unwrap();
        assert_eq!(categories, 1);
        drop(conn);
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn profiles_keep_data_separate() {
        let base = temp_base("separate");
        let anna = create(&base, " Anna ", "odi-blue", "en").unwrap();
        let jan = create(&base, "Jan", "initials", "pl").unwrap();
        assert_eq!(anna.name, "Anna");
        assert_ne!(anna.id, jan.id);
        {
            let active = open(&base, &anna.id).unwrap();
            active
                .conn
                .execute(
                    "INSERT INTO accounts (name, type, currency, opening_balance, opening_date) VALUES ('Anna PKO', 'current', 'PLN', 100, '2026-01-01')",
                    [],
                )
                .unwrap();
            let food: i64 = active.conn.query_row("SELECT COUNT(*) FROM categories WHERE name = 'Food'", [], |r| r.get(0)).unwrap();
            assert_eq!(food, 1);
        }
        let active = open(&base, &jan.id).unwrap();
        let accounts: i64 = active.conn.query_row("SELECT COUNT(*) FROM accounts", [], |r| r.get(0)).unwrap();
        assert_eq!(accounts, 0);
        let locale = read_settings(&active.conn).unwrap().get("locale").cloned();
        assert_eq!(locale.as_deref(), Some("pl"));
        drop(active);
        assert_eq!(profile_locale(&base, &anna.id).as_deref(), Some("en"));
        assert_eq!(load_registry(&base).unwrap().last_profile.as_deref(), Some(jan.id.as_str()));
        assert_eq!(open(&base, "nobody").err().as_deref(), Some("not_found"));
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn only_new_profiles_need_onboarding() {
        let base = temp_base("onboarding");
        let anna = create(&base, "Anna", "odi-sage", "pl").unwrap();
        let file = base.join("anna.bbb");
        {
            let active = open(&base, &anna.id).unwrap();
            assert!(needs_onboarding(&active.conn).unwrap());
            export(&base, &anna.id, Some(&active), &file).unwrap();
        }
        let copy = import(&base, &file, "Anna copy", "odi-sage").unwrap();
        assert!(!needs_onboarding(&open(&base, &copy.id).unwrap().conn).unwrap());
        let legacy = temp_base("onboarding-legacy");
        db::open(&legacy.join(DB_FILE)).unwrap();
        let migrated = migrate_legacy(&legacy, &legacy).unwrap().unwrap();
        assert!(!needs_onboarding(&open(&legacy, &migrated).unwrap().conn).unwrap());
        fs::remove_dir_all(base).unwrap();
        fs::remove_dir_all(legacy).unwrap();
    }

    #[test]
    fn rename_and_validation() {
        let base = temp_base("rename");
        assert_eq!(create(&base, "  ", "odi-sage", "pl").err().as_deref(), Some("name_required"));
        assert_eq!(create(&base, "Ola", "photo", "pl").err().as_deref(), Some("invalid_avatar"));
        let ola = create(&base, "Ola", "odi-sage", "pl").unwrap();
        let renamed = rename(&base, &ola.id, "Aleksandra", "odi-mustard").unwrap();
        assert_eq!(renamed.id, ola.id);
        assert_eq!(load_registry(&base).unwrap().profiles[0].name, "Aleksandra");
        assert_eq!(load_registry(&base).unwrap().profiles[0].avatar, "odi-mustard");
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn all_paths_stay_under_the_base_dir() {
        let base = temp_base("override");
        let profile = create(&base, "Anna", "odi-sage", "pl").unwrap();
        assert!(registry_path(&base).starts_with(&base));
        assert!(profile_db_path(&base, &profile.id).starts_with(&base));
        assert!(profile_db_path(&base, &profile.id).is_file());
        for name in ["backups", "export"] {
            let folder = maintenance::folder_in(&base, &profile.id, name);
            assert!(folder.starts_with(&base));
            assert!(folder.ends_with(PathBuf::from(name).join(&profile.id)));
        }
        let entries: Vec<String> = fs::read_dir(&base).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        assert!(entries.iter().all(|e| e == "profiles" || e == REGISTRY_FILE));
        fs::remove_dir_all(base).unwrap();
    }

    fn add_account(conn: &Connection, name: &str, balance: i64) {
        conn.execute(
            "INSERT INTO accounts (name, type, currency, opening_balance, opening_date) VALUES (?1, 'current', 'PLN', ?2, '2026-01-01')",
            params![name, balance],
        )
        .unwrap();
    }

    #[test]
    fn export_writes_a_consistent_copy_of_an_open_or_closed_profile() {
        let base = temp_base("export");
        let anna = create(&base, "Anna", "odi-plum", "en").unwrap();
        let active = open(&base, &anna.id).unwrap();
        add_account(&active.conn, "PKO", 1234);
        let target = base.join("Anna.bbb");
        fs::write(&target, "old").unwrap();
        export(&base, &anna.id, Some(&active), &target).unwrap();
        add_account(&active.conn, "After export", 1);
        let copy = Connection::open(&target).unwrap();
        let balance: i64 = copy.query_row("SELECT opening_balance FROM accounts WHERE name = 'PKO'", [], |r| r.get(0)).unwrap();
        assert_eq!(balance, 1234);
        let later: i64 = copy.query_row("SELECT COUNT(*) FROM accounts WHERE name = 'After export'", [], |r| r.get(0)).unwrap();
        assert_eq!(later, 0);
        drop(copy);
        assert!(!PathBuf::from(format!("{}.part", target.to_string_lossy())).exists());
        let candidate = inspect(&target).unwrap();
        assert_eq!(candidate.name, "Anna");
        assert_eq!(candidate.avatar, "odi-plum");
        drop(active);
        let closed = base.join("closed.bbb");
        export(&base, &anna.id, None, &closed).unwrap();
        let copy = Connection::open(&closed).unwrap();
        let accounts: i64 = copy.query_row("SELECT COUNT(*) FROM accounts", [], |r| r.get(0)).unwrap();
        assert_eq!(accounts, 2);
        drop(copy);
        assert_eq!(export(&base, "nobody", None, &closed).err().as_deref(), Some("not_found"));
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn import_creates_a_new_profile_from_an_export() {
        let base = temp_base("import");
        let anna = create(&base, "Anna", "odi-blue", "en").unwrap();
        let file = base.join("Anna 2026.bbb");
        {
            let active = open(&base, &anna.id).unwrap();
            add_account(&active.conn, "PKO", 500);
            export(&base, &anna.id, Some(&active), &file).unwrap();
        }
        assert_eq!(import(&base, &file, " ", "odi-blue").err().as_deref(), Some("name_required"));
        let copy = import(&base, &file, "Anna copy", "odi-mustard").unwrap();
        assert_ne!(copy.id, anna.id);
        let registry = load_registry(&base).unwrap();
        assert_eq!(registry.profiles.len(), 2);
        assert_eq!(registry.profiles[1].name, "Anna copy");
        let active = open(&base, &copy.id).unwrap();
        let balance: i64 = active.conn.query_row("SELECT opening_balance FROM accounts WHERE name = 'PKO'", [], |r| r.get(0)).unwrap();
        assert_eq!(balance, 500);
        let settings = read_settings(&active.conn).unwrap();
        assert!(!settings.contains_key(STORED_NAME));
        assert_eq!(settings.get("locale").map(String::as_str), Some("en"));
        drop(active);
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn import_upgrades_an_older_file_and_names_it_after_the_file() {
        let base = temp_base("import-old");
        let file = base.join("Old budget.bbb");
        {
            let conn = Connection::open(&file).unwrap();
            conn.execute_batch(include_str!("../migrations/0001_initial.sql")).unwrap();
            conn.execute_batch("PRAGMA user_version = 1;").unwrap();
        }
        let candidate = inspect(&file).unwrap();
        assert_eq!(candidate.name, "Old budget");
        assert_eq!(candidate.avatar, "odi-sage");
        let profile = import(&base, &file, &candidate.name, &candidate.avatar).unwrap();
        let conn = Connection::open(profile_db_path(&base, &profile.id)).unwrap();
        let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert_eq!(version, db::schema_version());
        let categories: i64 = conn.query_row("SELECT COUNT(*) FROM categories", [], |r| r.get(0)).unwrap();
        assert!(categories > 0);
        drop(conn);
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn import_rejects_files_that_are_not_app_profiles() {
        let base = temp_base("import-reject");
        let text = base.join("notes.bbb");
        fs::write(&text, "this is not a database at all, just some text that is long enough").unwrap();
        assert_eq!(inspect(&text).err().as_deref(), Some("invalid_profile_file"));
        let other = base.join("other.bbb");
        Connection::open(&other).unwrap().execute_batch("CREATE TABLE notes (id INTEGER); PRAGMA user_version = 1;").unwrap();
        assert_eq!(inspect(&other).err().as_deref(), Some("invalid_profile_file"));
        let empty = base.join("empty.bbb");
        fs::write(&empty, "").unwrap();
        assert_eq!(inspect(&empty).err().as_deref(), Some("invalid_profile_file"));
        assert_eq!(inspect(&base.join("missing.bbb")).err().as_deref(), Some("invalid_profile_file"));
        let newer = base.join("newer.bbb");
        {
            let conn = db::open(&newer).unwrap();
            conn.execute_batch(&format!("PRAGMA user_version = {};", db::schema_version() + 1)).unwrap();
        }
        assert_eq!(inspect(&newer).err().as_deref(), Some("profile_file_too_new"));
        assert_eq!(import(&base, &other, "Other", "odi-sage").err().as_deref(), Some("invalid_profile_file"));
        assert!(load_registry(&base).unwrap().profiles.is_empty());
        assert!(!base.join("profiles").exists());
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn delete_keeps_a_last_backup_and_removes_the_folder() {
        let base = temp_base("delete");
        let root = base.join("documents");
        let anna = create(&base, "Anna", "odi-sage", "pl").unwrap();
        let jan = create(&base, "Jan", "odi-blue", "pl").unwrap();
        let mut active = Some(open(&base, &anna.id).unwrap());
        add_account(&active.as_ref().unwrap().conn, "PKO", 700);
        let backup = delete(&base, &root, &anna.id, &mut active).unwrap().unwrap();
        assert!(active.is_none());
        assert!(backup.starts_with(maintenance::folder_in(&root, &anna.id, "backups")));
        assert!(backup.file_name().unwrap().to_string_lossy().ends_with("-before-delete.db"));
        let copy = Connection::open(&backup).unwrap();
        let balance: i64 = copy.query_row("SELECT opening_balance FROM accounts WHERE name = 'PKO'", [], |r| r.get(0)).unwrap();
        assert_eq!(balance, 700);
        drop(copy);
        assert!(!base.join("profiles").join(&anna.id).exists());
        let registry = load_registry(&base).unwrap();
        assert_eq!(registry.profiles.len(), 1);
        assert_eq!(registry.last_profile, None);
        let ola = create(&base, "Ola", "odi-plum", "pl").unwrap();
        let mut jan_open = Some(open(&base, &jan.id).unwrap());
        assert_eq!(delete(&base, &root, &anna.id, &mut jan_open).err().as_deref(), Some("not_found"));
        assert!(delete(&base, &root, &ola.id, &mut jan_open).unwrap().is_some());
        assert_eq!(jan_open.as_ref().map(|a| a.id.as_str()), Some(jan.id.as_str()));
        assert!(!base.join("profiles").join(&ola.id).exists());
        delete(&base, &root, &jan.id, &mut jan_open).unwrap();
        assert!(jan_open.is_none());
        assert!(load_registry(&base).unwrap().profiles.is_empty());
        assert_eq!(maintenance::folder_in(&root, &jan.id, "backups").read_dir().unwrap().count(), 1);
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn delete_writes_the_last_backup_into_the_profile_subfolder_of_a_shared_folder() {
        let base = temp_base("delete-shared");
        let root = base.join("documents");
        let shared = base.join("OneDrive");
        let anna = create(&base, "Anna", "odi-sage", "pl").unwrap();
        let jan = create(&base, "Jan", "odi-blue", "pl").unwrap();
        let jan_open = open(&base, &jan.id).unwrap();
        maintenance::change_backup_folder(&jan_open.conn, &root, &jan.id, Some(&shared), false).unwrap();
        let mut active = Some(open(&base, &anna.id).unwrap());
        maintenance::change_backup_folder(&active.as_ref().unwrap().conn, &root, &anna.id, Some(&shared), false).unwrap();
        let backup = delete(&base, &root, &anna.id, &mut active).unwrap().unwrap();
        assert_eq!(backup.parent().unwrap(), shared.join(&anna.id).as_path());
        assert_eq!(shared.join(&jan.id).read_dir().unwrap().count(), 0);
        drop(jan_open);
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn legacy_backups_move_into_the_migrated_profile() {
        let base = temp_base("legacy-backups");
        let legacy = base.join("Bad Boy Budget").join("backups");
        fs::create_dir_all(legacy.join("someone")).unwrap();
        fs::write(legacy.join("backup-2026-11-01-080000.db"), "a").unwrap();
        fs::write(legacy.join("backup-2026-11-02-080000.db"), "b").unwrap();
        fs::write(legacy.join("notes.txt"), "keep").unwrap();
        db::open(&base.join(DB_FILE)).unwrap();
        let id = migrate_legacy(&base, &base).unwrap().unwrap();
        let moved = maintenance::folder_in(&base, &id, "backups");
        assert_eq!(fs::read_to_string(moved.join("backup-2026-11-01-080000.db")).unwrap(), "a");
        assert!(moved.join("backup-2026-11-02-080000.db").is_file());
        assert!(!legacy.join("backup-2026-11-01-080000.db").exists());
        assert!(legacy.join("notes.txt").is_file());
        assert!(legacy.join("someone").is_dir());
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn export_file_names_are_safe() {
        assert_eq!(file_name_for("Mój budżet"), "Mój budżet.bbb");
        assert_eq!(file_name_for("a/b:c?"), "a-b-c-.bbb");
        assert_eq!(file_name_for(" .. "), "profile.bbb");
        assert_eq!(with_extension(PathBuf::from("x")), PathBuf::from("x.bbb"));
        assert_eq!(with_extension(PathBuf::from("x.BBB")), PathBuf::from("x.BBB"));
    }
}
