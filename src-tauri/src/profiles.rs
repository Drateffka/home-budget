use crate::commands::{Active, Db, ONBOARDING_KEY, Res, err, read_settings};
use crate::{db, maintenance};
use rusqlite::{Connection, OpenFlags, params};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::ffi::OsString;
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
pub const PHOTO_AVATAR: &str = "photo";
const PHOTO_MAX_BYTES: usize = 512 * 1024;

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

pub(crate) fn new_id(base: &Path, registry: &Registry, name: &str) -> String {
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

pub(crate) fn now(conn: &Connection) -> rusqlite::Result<String> {
    conn.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%S', 'now', 'localtime')", [], |r| r.get(0))
}

fn default_name(locale: &str) -> &'static str {
    if locale == "en" { "My budget" } else { "Mój budżet" }
}

pub(crate) fn check(name: &str, avatar: &str, photo: Option<&[u8]>) -> Res<String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("name_required".into());
    }
    if let Some(data) = photo {
        photo_mime(data)?;
    }
    if !valid_avatar(avatar, photo.is_some()) {
        return Err("invalid_avatar".into());
    }
    Ok(name.to_string())
}

pub(crate) fn shown_photo<'a>(avatar: &str, photo: Option<&'a [u8]>) -> Option<&'a [u8]> {
    photo.filter(|_| avatar == PHOTO_AVATAR)
}

fn valid_avatar(avatar: &str, has_photo: bool) -> bool {
    AVATARS.contains(&avatar) || (avatar == PHOTO_AVATAR && has_photo)
}

pub fn photo_mime(data: &[u8]) -> Res<&'static str> {
    if data.len() > PHOTO_MAX_BYTES {
        return Err("photo_too_large".into());
    }
    if data.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        Ok("image/png")
    } else if data.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Ok("image/jpeg")
    } else if data.len() >= 12 && data.starts_with(b"RIFF") && &data[8..12] == b"WEBP" {
        Ok("image/webp")
    } else {
        Err("photo_invalid".into())
    }
}

pub fn write_photo(conn: &Connection, photo: Option<&[u8]>) -> Res<()> {
    match photo {
        Some(data) => {
            let mime = photo_mime(data)?;
            conn.execute("INSERT OR REPLACE INTO profile_photo (id, mime, data) VALUES (1, ?1, ?2)", params![mime, data]).map_err(err)?;
        }
        None => {
            conn.execute("DELETE FROM profile_photo", []).map_err(err)?;
        }
    }
    Ok(())
}

pub fn read_photo(conn: &Connection) -> Option<String> {
    let data: Vec<u8> = conn.query_row("SELECT data FROM profile_photo WHERE id = 1", [], |r| r.get(0)).ok()?;
    let mime = photo_mime(&data).ok()?;
    Some(format!("data:{mime};base64,{}", base64(&data)))
}

fn stored_photo(base: &Path, id: &str) -> Option<String> {
    let conn = Connection::open_with_flags(profile_db_path(base, id), OpenFlags::SQLITE_OPEN_READ_ONLY).ok()?;
    read_photo(&conn)
}

fn base64(data: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let bytes = [chunk[0], chunk.get(1).copied().unwrap_or(0), chunk.get(2).copied().unwrap_or(0)];
        let triple = (bytes[0] as u32) << 16 | (bytes[1] as u32) << 8 | bytes[2] as u32;
        for position in 0..4 {
            if position <= chunk.len() {
                out.push(ALPHABET[(triple >> (18 - 6 * position) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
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
        let conn = db::open_profile(&legacy, Some(&root.join("Bad Boy Budget").join("backups")))?;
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

pub fn create(base: &Path, name: &str, avatar: &str, locale: &str, photo: Option<&[u8]>) -> Res<Profile> {
    let photo = shown_photo(avatar, photo);
    let name = check(name, avatar, photo)?;
    let locale = if locale == "en" { "en" } else { "pl" };
    let mut registry = load_registry(base)?;
    let id = new_id(base, &registry, &name);
    let path = profile_db_path(base, &id);
    fs::create_dir_all(path.parent().ok_or("not_found")?).map_err(err)?;
    let conn = db::open(&path).map_err(err)?;
    conn.execute("UPDATE settings SET value = ?1 WHERE key = 'locale'", params![locale]).map_err(err)?;
    conn.execute("INSERT OR REPLACE INTO settings (key, value) VALUES (?1, '0')", params![ONBOARDING_KEY]).map_err(err)?;
    db::seed_categories(&conn, locale).map_err(err)?;
    write_photo(&conn, photo)?;
    let profile = Profile { id, name, avatar: avatar.into(), created: now(&conn).map_err(err)? };
    registry.profiles.push(profile.clone());
    save_registry(base, &registry)?;
    Ok(profile)
}

pub fn open(base: &Path, id: &str, backups: Option<&Path>) -> Res<Active> {
    let mut registry = load_registry(base)?;
    if !registry.profiles.iter().any(|p| p.id == id) {
        return Err("not_found".into());
    }
    let path = profile_db_path(base, id);
    if !path.is_file() {
        return Err("profile_missing".into());
    }
    let conn = db::open_profile(&path, backups)?;
    registry.last_profile = Some(id.to_string());
    save_registry(base, &registry)?;
    Ok(Active { id: id.to_string(), path, conn })
}

pub fn rename(
    base: &Path,
    root: Res<PathBuf>,
    id: &str,
    name: &str,
    avatar: &str,
    photo: Option<&[u8]>,
    active: Option<&Active>,
) -> Res<Profile> {
    let photo = shown_photo(avatar, photo);
    let name = check(name, avatar, photo)?;
    let mut registry = load_registry(base)?;
    let profile = registry.profiles.iter_mut().find(|p| p.id == id).ok_or("not_found")?;
    match active.filter(|a| a.id == id) {
        Some(active) => write_photo(&active.conn, photo)?,
        None => {
            let path = profile_db_path(base, id);
            if !path.is_file() {
                return Err("profile_missing".into());
            }
            let backups = maintenance::folder_in(&root?, id, "backups");
            write_photo(&db::open_profile(&path, Some(&backups))?, photo)?;
        }
    }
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

pub(crate) fn read_only(path: &Path) -> Res<Connection> {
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
    photo: Option<String>,
}

pub(crate) fn check_database(conn: &Connection) -> Res<()> {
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
    Ok(())
}

pub fn inspect(path: &Path) -> Res<ImportCandidate> {
    if !path.is_file() {
        return Err(invalid_file());
    }
    let conn = read_only(path).map_err(|_| invalid_file())?;
    check_database(&conn)?;
    let settings = read_settings(&conn).map_err(|_| invalid_file())?;
    let stem = path.file_stem().map(|s| s.to_string_lossy().trim().to_string()).unwrap_or_default();
    let name = settings.get(STORED_NAME).map(|n| n.trim().to_string()).filter(|n| !n.is_empty()).unwrap_or(stem);
    let photo = read_photo(&conn);
    let avatar = settings.get(STORED_AVATAR).filter(|a| valid_avatar(a, photo.is_some())).cloned().unwrap_or_else(|| "odi-sage".into());
    Ok(ImportCandidate { path: path.to_string_lossy().into_owned(), name: name.chars().take(40).collect(), avatar, photo })
}

fn copy_into(source: &Path, target: &Path, photo: Option<&[u8]>) -> Res<String> {
    read_only(source)?.execute("VACUUM INTO ?1", params![target.to_string_lossy()]).map_err(err)?;
    let conn = db::open_profile(target, None)?;
    conn.execute(
        "DELETE FROM settings WHERE key IN (?1, ?2, ?3, ?4)",
        params![STORED_NAME, STORED_AVATAR, ONBOARDING_KEY, maintenance::BACKUP_DIR_KEY],
    )
    .map_err(err)?;
    let locale = read_settings(&conn).map_err(err)?.get("locale").cloned().unwrap_or_else(|| "pl".into());
    db::seed_categories(&conn, &locale).map_err(err)?;
    write_photo(&conn, photo)?;
    now(&conn).map_err(err)
}

pub fn import(base: &Path, source: &Path, name: &str, avatar: &str, photo: Option<&[u8]>) -> Res<Profile> {
    let photo = shown_photo(avatar, photo);
    let name = check(name, avatar, photo)?;
    inspect(source)?;
    let mut registry = load_registry(base)?;
    let id = new_id(base, &registry, &name);
    let target = profile_db_path(base, &id);
    let folder = target.parent().ok_or("not_found")?.to_path_buf();
    fs::create_dir_all(&folder).map_err(err)?;
    let created = match copy_into(source, &target, photo) {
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
        let backups = maintenance::backup_folder_in(root, id)?;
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

fn e2e_dialog_value() -> Option<OsString> {
    db::data_dir_override()?;
    std::env::var_os("BBB_E2E_DIALOG_PATH").filter(|p| !p.is_empty())
}

pub fn e2e_dialog_path() -> Option<PathBuf> {
    e2e_dialog_value().map(PathBuf::from)
}

pub fn e2e_dialog_paths() -> Option<Vec<PathBuf>> {
    e2e_dialog_value().map(|value| std::env::split_paths(&value).collect())
}

pub enum FileChoice {
    Save(String),
    Open,
    OpenMany,
}

type FileFilter = (&'static str, &'static [&'static str]);
type PickedFiles = Pin<Box<dyn Future<Output = Option<Vec<rfd::FileHandle>>> + Send>>;

const PROFILE_FILTER: FileFilter = ("Bad Boy Budget", &[EXPORT_EXTENSION]);

fn one_file(picked: impl Future<Output = Option<rfd::FileHandle>> + Send + 'static) -> PickedFiles {
    Box::pin(async move { picked.await.map(|file| vec![file]) })
}

pub fn file_dialog(app: &AppHandle, directory: PathBuf, (filter, extensions): FileFilter, choice: FileChoice) -> Res<Vec<PathBuf>> {
    let (sender, receiver) = std::sync::mpsc::channel();
    let window = app.get_webview_window("main");
    app.run_on_main_thread(move || {
        let mut dialog = rfd::AsyncFileDialog::new().set_directory(&directory).add_filter(filter, extensions);
        if let Some(window) = &window {
            dialog = dialog.set_parent(window);
        }
        let picked: PickedFiles = match choice {
            FileChoice::Save(name) => one_file(dialog.set_file_name(name).save_file()),
            FileChoice::Open => one_file(dialog.pick_file()),
            FileChoice::OpenMany => Box::pin(dialog.pick_files()),
        };
        std::thread::spawn(move || {
            let files = tauri::async_runtime::block_on(picked).unwrap_or_default();
            let _ = sender.send(files.iter().map(|file| file.path().to_path_buf()).collect());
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
    photos: HashMap<String, String>,
}

fn photos(base: &Path, profiles: &[Profile]) -> HashMap<String, String> {
    profiles.iter().filter_map(|p| stored_photo(base, &p.id).map(|photo| (p.id.clone(), photo))).collect()
}

#[tauri::command]
pub fn list_profiles(state: State<Db>) -> Res<ProfilesState> {
    let registry = load_registry(&state.base)?;
    let last_profile = registry.last_profile.filter(|id| registry.profiles.iter().any(|p| &p.id == id));
    let open_profile = state.active.lock().map_err(err)?;
    let active = open_profile.as_ref().map(|a| a.id.clone());
    let last_locale = last_profile.as_deref().and_then(|id| profile_locale(&state.base, id));
    let photos = photos(&state.base, &registry.profiles);
    Ok(ProfilesState { profiles: registry.profiles, last_profile, show_picker: registry.show_picker, active, last_locale, photos })
}

#[tauri::command]
pub fn create_profile(state: State<Db>, name: String, avatar: String, locale: String, photo: Option<Vec<u8>>) -> Res<Profile> {
    create(&state.base, &name, &avatar, &locale, photo.as_deref())
}

#[tauri::command]
pub fn open_profile(app: AppHandle, state: State<Db>, id: String) -> Res<maintenance::DailyBackup> {
    open_active(&state, &maintenance::files_root(&app)?, &id)
}

pub(crate) fn open_active(db: &Db, root: &Path, id: &str) -> Res<maintenance::DailyBackup> {
    let mut active = db.active.lock().map_err(err)?;
    *active = None;
    db.clear_undo_and_import()?;
    let opened = open(&db.base, id, Some(&maintenance::folder_in(root, id, "backups")))?;
    let backup = maintenance::daily_backup_in(root, &opened.id, &opened.conn);
    *active = Some(opened);
    Ok(backup)
}

#[tauri::command]
pub fn rename_profile(app: AppHandle, state: State<Db>, id: String, name: String, avatar: String, photo: Option<Vec<u8>>) -> Res<Profile> {
    let root = maintenance::files_root(&app);
    let active = state.active.lock().map_err(err)?;
    rename(&state.base, root, &id, &name, &avatar, photo.as_deref(), active.as_ref())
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
            match file_dialog(&app, directory, PROFILE_FILTER, FileChoice::Save(file_name_for(&profile.name)))?.pop() {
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
            match file_dialog(&app, directory, PROFILE_FILTER, FileChoice::Open)?.pop() {
                Some(path) => path,
                None => return Ok(None),
            }
        }
    };
    inspect(&path).map(Some)
}

#[tauri::command]
pub fn import_profile(state: State<Db>, path: String, name: String, avatar: String, photo: Option<Vec<u8>>) -> Res<Profile> {
    import(&state.base, Path::new(&path), &name, &avatar, photo.as_deref())
}

#[tauri::command]
pub fn delete_profile(app: AppHandle, state: State<Db>, id: String) -> Res<Option<String>> {
    delete_active(&state, &maintenance::files_root(&app)?, &id)
}

pub(crate) fn delete_active(db: &Db, root: &Path, id: &str) -> Res<Option<String>> {
    let mut active = db.active.lock().map_err(err)?;
    db.import.lock().map_err(err)?.clear();
    let backup = delete(&db.base, root, id, &mut active)?;
    if active.is_none() {
        db.undo.lock().map_err(err)?.clear();
    }
    Ok(backup.map(|p| p.to_string_lossy().into_owned()))
}

#[tauri::command]
pub fn close_profile(state: State<Db>) -> Res<()> {
    close_active(&state)
}

pub(crate) fn close_active(db: &Db) -> Res<()> {
    let mut active = db.active.lock().map_err(err)?;
    *active = None;
    db.clear_undo_and_import()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::needs_onboarding;
    use crate::db::upgrade_tests::{foreign_keys_on, schema, snapshot, upgraded, version, version_ten};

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
        let active = open(&base, &id, None).unwrap();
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
        let categories: i64 = conn.query_row("SELECT COUNT(*) FROM categories WHERE name = 'Jedzenie' AND scope = 'general'", [], |r| r.get(0)).unwrap();
        assert_eq!(categories, 1);
        drop(conn);
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn profiles_keep_data_separate() {
        let base = temp_base("separate");
        let anna = create(&base, " Anna ", "odi-blue", "en", None).unwrap();
        let jan = create(&base, "Jan", "initials", "pl", None).unwrap();
        assert_eq!(anna.name, "Anna");
        assert_ne!(anna.id, jan.id);
        {
            let active = open(&base, &anna.id, None).unwrap();
            active
                .conn
                .execute(
                    "INSERT INTO accounts (name, type, currency, opening_balance, opening_date) VALUES ('Anna PKO', 'current', 'PLN', 100, '2026-01-01')",
                    [],
                )
                .unwrap();
            let food: i64 = active.conn.query_row("SELECT COUNT(*) FROM categories WHERE name = 'Food' AND scope = 'general'", [], |r| r.get(0)).unwrap();
            assert_eq!(food, 1);
        }
        let active = open(&base, &jan.id, None).unwrap();
        let accounts: i64 = active.conn.query_row("SELECT COUNT(*) FROM accounts", [], |r| r.get(0)).unwrap();
        assert_eq!(accounts, 0);
        let locale = read_settings(&active.conn).unwrap().get("locale").cloned();
        assert_eq!(locale.as_deref(), Some("pl"));
        drop(active);
        assert_eq!(profile_locale(&base, &anna.id).as_deref(), Some("en"));
        assert_eq!(load_registry(&base).unwrap().last_profile.as_deref(), Some(jan.id.as_str()));
        assert_eq!(open(&base, &"nobody", None).err().as_deref(), Some("not_found"));
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn only_new_profiles_need_onboarding() {
        let base = temp_base("onboarding");
        let anna = create(&base, "Anna", "odi-sage", "pl", None).unwrap();
        let file = base.join("anna.bbb");
        {
            let active = open(&base, &anna.id, None).unwrap();
            assert!(needs_onboarding(&active.conn).unwrap());
            export(&base, &anna.id, Some(&active), &file).unwrap();
        }
        let copy = import(&base, &file, "Anna copy", "odi-sage", None).unwrap();
        assert!(!needs_onboarding(&open(&base, &copy.id, None).unwrap().conn).unwrap());
        let legacy = temp_base("onboarding-legacy");
        db::open(&legacy.join(DB_FILE)).unwrap();
        let migrated = migrate_legacy(&legacy, &legacy).unwrap().unwrap();
        assert!(!needs_onboarding(&open(&legacy, &migrated, None).unwrap().conn).unwrap());
        fs::remove_dir_all(base).unwrap();
        fs::remove_dir_all(legacy).unwrap();
    }

    #[test]
    fn rename_and_validation() {
        let base = temp_base("rename");
        assert_eq!(create(&base, "  ", "odi-sage", "pl", None).err().as_deref(), Some("name_required"));
        assert_eq!(create(&base, "Ola", "photo", "pl", None).err().as_deref(), Some("invalid_avatar"));
        let ola = create(&base, "Ola", "odi-sage", "pl", None).unwrap();
        let renamed = rename(&base, Ok(base.clone()), &ola.id, "Aleksandra", "odi-mustard", None, None).unwrap();
        assert_eq!(renamed.id, ola.id);
        assert_eq!(load_registry(&base).unwrap().profiles[0].name, "Aleksandra");
        assert_eq!(load_registry(&base).unwrap().profiles[0].avatar, "odi-mustard");
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn all_paths_stay_under_the_base_dir() {
        let base = temp_base("override");
        let profile = create(&base, "Anna", "odi-sage", "pl", None).unwrap();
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
        let anna = create(&base, "Anna", "odi-plum", "en", None).unwrap();
        let active = open(&base, &anna.id, None).unwrap();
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
        let anna = create(&base, "Anna", "odi-blue", "en", None).unwrap();
        let file = base.join("Anna 2026.bbb");
        {
            let active = open(&base, &anna.id, None).unwrap();
            add_account(&active.conn, "PKO", 500);
            export(&base, &anna.id, Some(&active), &file).unwrap();
        }
        assert_eq!(import(&base, &file, " ", "odi-blue", None).err().as_deref(), Some("name_required"));
        let copy = import(&base, &file, "Anna copy", "odi-mustard", None).unwrap();
        assert_ne!(copy.id, anna.id);
        let registry = load_registry(&base).unwrap();
        assert_eq!(registry.profiles.len(), 2);
        assert_eq!(registry.profiles[1].name, "Anna copy");
        let active = open(&base, &copy.id, None).unwrap();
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
        let profile = import(&base, &file, &candidate.name, &candidate.avatar, None).unwrap();
        let conn = Connection::open(profile_db_path(&base, &profile.id)).unwrap();
        let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert_eq!(version, db::schema_version());
        let categories: i64 = conn.query_row("SELECT COUNT(*) FROM categories", [], |r| r.get(0)).unwrap();
        assert!(categories > 0);
        drop(conn);
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn importing_a_version_ten_file_upgrades_it_with_its_data() {
        let base = temp_base("import-ten");
        let file = base.join("Budget.bbb");
        let old_rows = upgraded(&snapshot(&version_ten(&file)));
        let profile = import(&base, &file, "Imported", "odi-sage", None).unwrap();
        let stored = Connection::open(profile_db_path(&base, &profile.id)).unwrap();
        assert_eq!(version(&stored), db::schema_version());
        drop(stored);
        let active = open(&base, &profile.id, None).unwrap();
        assert!(foreign_keys_on(&active.conn));
        for (before, after) in old_rows.iter().zip(snapshot(&active.conn)) {
            if before.0 == "profile_photo" {
                assert!(after.1.is_empty());
            } else {
                assert_eq!(*before, after);
            }
        }
        assert_eq!(old_rows.len(), snapshot(&active.conn).len());
        assert_eq!(version(&Connection::open(&file).unwrap()), 10);
        drop(active);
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
        assert_eq!(import(&base, &other, "Other", "odi-sage", None).err().as_deref(), Some("invalid_profile_file"));
        assert!(load_registry(&base).unwrap().profiles.is_empty());
        assert!(!base.join("profiles").exists());
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn delete_keeps_a_last_backup_and_removes_the_folder() {
        let base = temp_base("delete");
        let root = base.join("documents");
        let anna = create(&base, "Anna", "odi-sage", "pl", None).unwrap();
        let jan = create(&base, "Jan", "odi-blue", "pl", None).unwrap();
        let mut active = Some(open(&base, &anna.id, None).unwrap());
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
        let ola = create(&base, "Ola", "odi-plum", "pl", None).unwrap();
        let mut jan_open = Some(open(&base, &jan.id, None).unwrap());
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

    fn jpeg(size: usize) -> Vec<u8> {
        let mut data = vec![0xFF, 0xD8, 0xFF, 0xE0];
        data.resize(size, 7);
        data
    }

    fn png() -> Vec<u8> {
        let mut data = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
        data.extend_from_slice(&[1, 2, 3, 4]);
        data
    }

    fn data_url(data: &[u8], mime: &str) -> String {
        format!("data:{mime};base64,{}", base64(data))
    }

    #[test]
    fn base64_matches_the_standard_alphabet_and_padding() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
        assert_eq!(base64(&[0xFB, 0xFF]), "+/8=");
    }

    #[test]
    fn photo_accepts_only_small_png_jpeg_or_webp() {
        assert_eq!(photo_mime(&png()), Ok("image/png"));
        assert_eq!(photo_mime(&jpeg(100)), Ok("image/jpeg"));
        assert_eq!(photo_mime(b"RIFF\x10\x00\x00\x00WEBPVP8 "), Ok("image/webp"));
        assert_eq!(photo_mime(b"RIFF\x10\x00\x00\x00WAVEfmt ").err().as_deref(), Some("photo_invalid"));
        assert_eq!(photo_mime(b"GIF89a....").err().as_deref(), Some("photo_invalid"));
        assert_eq!(photo_mime(b"<svg xmlns='http://www.w3.org/2000/svg'/>").err().as_deref(), Some("photo_invalid"));
        assert_eq!(photo_mime(&[]).err().as_deref(), Some("photo_invalid"));
        assert_eq!(photo_mime(&jpeg(PHOTO_MAX_BYTES)), Ok("image/jpeg"));
        assert_eq!(photo_mime(&jpeg(PHOTO_MAX_BYTES + 1)).err().as_deref(), Some("photo_too_large"));
        let base = temp_base("photo-reject");
        assert_eq!(create(&base, "Ola", "photo", "pl", Some(b"not an image")).err().as_deref(), Some("photo_invalid"));
        assert_eq!(create(&base, "Ola", "photo", "pl", Some(&jpeg(PHOTO_MAX_BYTES + 1))).err().as_deref(), Some("photo_too_large"));
        assert!(!base.join("profiles").exists());
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn photo_is_stored_read_and_removed() {
        let base = temp_base("photo");
        let photo = jpeg(2000);
        let anna = create(&base, "Anna", "photo", "pl", Some(&photo)).unwrap();
        assert_eq!(anna.avatar, PHOTO_AVATAR);
        let jan = create(&base, "Jan", "odi-blue", "pl", None).unwrap();
        let registry = load_registry(&base).unwrap();
        let listed = photos(&base, &registry.profiles);
        assert_eq!(listed.len(), 1);
        assert_eq!(listed.get(&anna.id), Some(&data_url(&photo, "image/jpeg")));
        assert_eq!(rename(&base, Ok(base.clone()), &anna.id, "Anna", "photo", None, None).err().as_deref(), Some("invalid_avatar"));
        assert_eq!(rename(&base, Ok(base.clone()), &anna.id, "Anna", "photo", Some(b"text"), None).err().as_deref(), Some("photo_invalid"));
        assert_eq!(stored_photo(&base, &anna.id), Some(data_url(&photo, "image/jpeg")));
        let odi = rename(&base, Ok(base.clone()), &anna.id, "Anna", "odi-plum", Some(&photo), None).unwrap();
        assert_eq!(odi.avatar, "odi-plum");
        assert_eq!(stored_photo(&base, &anna.id), None);
        rename(&base, Ok(base.clone()), &anna.id, "Anna", "photo", Some(&photo), None).unwrap();
        assert!(stored_photo(&base, &anna.id).is_some());
        rename(&base, Ok(base.clone()), &anna.id, "Anna", "initials", None, None).unwrap();
        assert_eq!(stored_photo(&base, &anna.id), None);
        let plain = create(&base, "Ola", "odi-sage", "pl", Some(&photo)).unwrap();
        assert_eq!(stored_photo(&base, &plain.id), None);
        let active = open(&base, &jan.id, None).unwrap();
        let renamed = rename(&base, Ok(base.clone()), &jan.id, "Jan", "photo", Some(&png()), Some(&active)).unwrap();
        assert_eq!(renamed.avatar, PHOTO_AVATAR);
        assert_eq!(read_photo(&active.conn), Some(data_url(&png(), "image/png")));
        assert_eq!(stored_photo(&base, &jan.id), Some(data_url(&png(), "image/png")));
        assert_eq!(load_registry(&base).unwrap().profiles[1].avatar, PHOTO_AVATAR);
        drop(active);
        assert_eq!(rename(&base, Ok(base.clone()), "nobody", "X", "odi-sage", None, None).err().as_deref(), Some("not_found"));
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn picker_reads_no_photo_from_an_unmigrated_profile_and_leaves_it_alone() {
        let base = temp_base("photo-old");
        let id = "old-profile";
        let path = profile_db_path(&base, id);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        {
            let conn = Connection::open(&path).unwrap();
            conn.execute_batch(include_str!("../migrations/0001_initial.sql")).unwrap();
            conn.execute_batch(include_str!("../migrations/0002_recurring_occurrences.sql")).unwrap();
            conn.execute_batch("PRAGMA user_version = 2;").unwrap();
        }
        let profiles = vec![
            Profile { id: id.into(), name: "Old".into(), avatar: "odi-sage".into(), created: String::new() },
            Profile { id: "missing".into(), name: "Missing".into(), avatar: "photo".into(), created: String::new() },
        ];
        assert!(photos(&base, &profiles).is_empty());
        let version: i64 = Connection::open(&path).unwrap().query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert_eq!(version, 2);
        assert!(!profile_db_path(&base, "missing").exists());
        let upgraded = db::open(&path).unwrap();
        let version: i64 = upgraded.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert_eq!(version, db::schema_version());
        assert_eq!(read_photo(&upgraded), None);
        write_photo(&upgraded, Some(&png())).unwrap();
        drop(upgraded);
        assert!(stored_photo(&base, id).is_some());
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn export_and_import_keep_the_photo() {
        let base = temp_base("photo-export");
        let photo = jpeg(3000);
        let anna = create(&base, "Anna", "photo", "en", Some(&photo)).unwrap();
        let file = base.join("Anna.bbb");
        {
            let active = open(&base, &anna.id, None).unwrap();
            export(&base, &anna.id, Some(&active), &file).unwrap();
        }
        let candidate = inspect(&file).unwrap();
        assert_eq!(candidate.avatar, PHOTO_AVATAR);
        assert_eq!(candidate.photo, Some(data_url(&photo, "image/jpeg")));
        let copy = import(&base, &file, "Anna copy", "photo", Some(&photo)).unwrap();
        assert_eq!(copy.avatar, PHOTO_AVATAR);
        assert_eq!(stored_photo(&base, &copy.id), Some(data_url(&photo, "image/jpeg")));
        let replaced = import(&base, &file, "Anna png", "photo", Some(&png())).unwrap();
        assert_eq!(stored_photo(&base, &replaced.id), Some(data_url(&png(), "image/png")));
        let without = import(&base, &file, "Anna odi", "odi-sage", None).unwrap();
        assert_eq!(stored_photo(&base, &without.id), None);
        let dropped = import(&base, &file, "Anna dropped", "odi-sage", Some(&photo)).unwrap();
        assert_eq!(stored_photo(&base, &dropped.id), None);
        assert_eq!(import(&base, &file, "Anna none", "photo", None).err().as_deref(), Some("invalid_avatar"));
        let old = base.join("Old.bbb");
        {
            let conn = Connection::open(&old).unwrap();
            conn.execute_batch(include_str!("../migrations/0001_initial.sql")).unwrap();
            conn.execute_batch("PRAGMA user_version = 1; INSERT INTO settings (key, value) VALUES ('profile_avatar', 'photo');").unwrap();
        }
        let candidate = inspect(&old).unwrap();
        assert_eq!(candidate.photo, None);
        assert_eq!(candidate.avatar, "odi-sage");
        fs::remove_dir_all(base).unwrap();
    }

    fn version_ten_profile(base: &Path) -> (String, PathBuf) {
        let profile = Profile { id: "old-profile".into(), name: "Old".into(), avatar: PHOTO_AVATAR.into(), created: String::new() };
        let id = profile.id.clone();
        let path = profile_db_path(base, &id);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        version_ten(&path);
        save_registry(base, &Registry { profiles: vec![profile], ..Registry::default() }).unwrap();
        (id, path)
    }

    fn backups_of(root: &Path, id: &str) -> Vec<PathBuf> {
        fs::read_dir(maintenance::folder_in(root, id, "backups")).map(|files| files.map(|f| f.unwrap().path()).collect()).unwrap_or_default()
    }

    #[test]
    fn renaming_a_closed_older_profile_backs_it_up_before_the_upgrade() {
        let base = temp_base("rename-old");
        let root = base.join("documents");
        let (id, path) = version_ten_profile(&base);
        let old_rows = snapshot(&Connection::open(&path).unwrap());
        let updated = rename(&base, Ok(root.clone()), &id, " Renamed ", "photo", Some(&png()), None).unwrap();
        assert_eq!((updated.name.as_str(), updated.avatar.as_str()), ("Renamed", PHOTO_AVATAR));
        assert_eq!(load_registry(&base).unwrap().profiles, vec![updated]);
        assert_eq!(stored_photo(&base, &id), Some(data_url(&png(), "image/png")));
        let files = backups_of(&root, &id);
        assert_eq!(files.len(), 1);
        let name = files[0].file_name().unwrap().to_string_lossy();
        assert!(name.starts_with("backup-") && name.ends_with("-before-0011.db"), "{name}");
        let copy = Connection::open(&files[0]).unwrap();
        assert_eq!(version(&copy), 10);
        assert_eq!(snapshot(&copy), old_rows);
        let conn = Connection::open(&path).unwrap();
        assert_eq!(version(&conn), db::schema_version());
        let (mut rows, mut expected) = (snapshot(&conn), upgraded(&old_rows));
        rows.retain(|(table, _)| table != "profile_photo");
        expected.retain(|(table, _)| table != "profile_photo");
        assert_eq!(rows, expected);
        drop((conn, copy));
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn renaming_a_closed_older_profile_without_transactions_makes_no_backup() {
        let base = temp_base("rename-old-empty");
        let root = base.join("documents");
        let (id, path) = version_ten_profile(&base);
        fs::remove_file(&path).unwrap();
        let conn = Connection::open(&path).unwrap();
        conn.execute_batch(include_str!("../migrations/0001_initial.sql")).unwrap();
        conn.execute_batch("PRAGMA user_version = 1;").unwrap();
        drop(conn);
        rename(&base, Ok(root.clone()), &id, "Renamed", "photo", Some(&png()), None).unwrap();
        assert_eq!(version(&Connection::open(&path).unwrap()), db::schema_version());
        assert_eq!(load_registry(&base).unwrap().profiles[0].name, "Renamed");
        assert!(stored_photo(&base, &id).is_some());
        assert!(!root.exists());
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn a_rename_refused_before_the_upgrade_changes_nothing() {
        let base = temp_base("rename-refused");
        let root = base.join("documents");
        let (id, path) = version_ten_profile(&base);
        let state = || {
            let conn = Connection::open(&path).unwrap();
            (fs::read(registry_path(&base)).unwrap(), version(&conn), schema(&conn), snapshot(&conn))
        };
        let before = state();
        assert_eq!(before.1, 10);
        let refused =
            |id: &str, name: &str, avatar: &str, photo: Option<&[u8]>| rename(&base, Ok(root.clone()), id, name, avatar, photo, None).unwrap_err();
        assert_eq!(refused(&id, " ", "odi-blue", None), "name_required");
        assert_eq!(refused(&id, "New", "unknown", None), "invalid_avatar");
        assert_eq!(refused(&id, "New", "photo", None), "invalid_avatar");
        assert_eq!(refused(&id, "New", "photo", Some(b"text")), "photo_invalid");
        assert_eq!(refused(&id, "New", "photo", Some(&jpeg(PHOTO_MAX_BYTES + 1))), "photo_too_large");
        assert_eq!(refused("nobody", "New", "odi-blue", None), "not_found");
        assert_eq!(rename(&base, Err("no_root".into()), &id, "New", "odi-blue", None, None).unwrap_err(), "no_root");
        assert!(!root.exists());
        assert_eq!(state(), before);

        let backups = maintenance::folder_in(&root, &id, "backups");
        fs::create_dir_all(backups.parent().unwrap()).unwrap();
        fs::write(&backups, "not a folder").unwrap();
        for (avatar, photo) in [("photo", Some(png())), ("odi-blue", None)] {
            let error = refused(&id, "New", avatar, photo.as_deref());
            assert!(error.starts_with("migration_backup_failed|"), "{error}");
            assert_eq!(state(), before);
        }

        fs::rename(&path, base.join("moved.db")).unwrap();
        assert_eq!(refused(&id, "New", "odi-blue", None), "profile_missing");
        assert!(!path.exists());
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn a_rename_whose_upgrade_fails_changes_nothing_and_keeps_the_backup() {
        let base = temp_base("rename-failed-upgrade");
        let root = base.join("documents");
        let (id, path) = version_ten_profile(&base);
        Connection::open(&path).unwrap().execute_batch("CREATE TABLE accounts_new (id INTEGER); INSERT INTO accounts_new VALUES (1);").unwrap();
        let state = || {
            let conn = Connection::open(&path).unwrap();
            (fs::read(registry_path(&base)).unwrap(), version(&conn), schema(&conn), snapshot(&conn))
        };
        let before = state();
        let error = rename(&base, Ok(root.clone()), &id, "New", "photo", Some(&png()), None).unwrap_err();
        let files = backups_of(&root, &id);
        assert_eq!(files.len(), 1);
        assert!(error.starts_with(&format!("migration_failed|{}|", files[0].to_string_lossy())), "{error}");
        assert!(error.contains("accounts_new"), "{error}");
        assert_eq!(state(), before);
        let copy = Connection::open(&files[0]).unwrap();
        assert_eq!(version(&copy), 10);
        assert_eq!(snapshot(&copy), before.3);
        drop(copy);
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn renaming_a_profile_on_the_latest_version_makes_no_backup() {
        let base = temp_base("rename-latest");
        let root = base.join("documents");
        let (id, _) = version_ten_profile(&base);
        drop(open(&base, &id, None).unwrap());
        rename(&base, Ok(root.clone()), &id, "Closed", "photo", Some(&png()), None).unwrap();
        assert_eq!(load_registry(&base).unwrap().profiles[0].name, "Closed");
        assert_eq!(stored_photo(&base, &id), Some(data_url(&png(), "image/png")));
        let active = open(&base, &id, None).unwrap();
        rename(&base, Err("no_root".into()), &id, "Open", "photo", Some(&jpeg(100)), Some(&active)).unwrap();
        assert_eq!(load_registry(&base).unwrap().profiles[0].name, "Open");
        assert_eq!(read_photo(&active.conn), Some(data_url(&jpeg(100), "image/jpeg")));
        assert!(!root.exists());
        drop(active);
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn a_photo_that_cannot_be_saved_keeps_the_old_photo_and_name() {
        let base = temp_base("rename-failed-photo");
        let root = base.join("documents");
        let (id, path) = version_ten_profile(&base);
        let conn = db::open_profile(&path, None).unwrap();
        write_photo(&conn, Some(&png())).unwrap();
        conn.execute_batch(
            "CREATE TRIGGER refuse_insert AFTER INSERT ON profile_photo BEGIN SELECT RAISE(ABORT, 'refused'); END;
             CREATE TRIGGER refuse_delete AFTER DELETE ON profile_photo BEGIN SELECT RAISE(ABORT, 'refused'); END;",
        )
        .unwrap();
        drop(conn);
        let registry = load_registry(&base).unwrap();
        for (avatar, photo) in [("photo", Some(jpeg(100))), ("odi-blue", None)] {
            let error = rename(&base, Ok(root.clone()), &id, "New", avatar, photo.as_deref(), None).unwrap_err();
            assert!(error.contains("refused"), "{error}");
            assert_eq!(stored_photo(&base, &id), Some(data_url(&png(), "image/png")));
            assert_eq!(load_registry(&base).unwrap(), registry);
        }
        fs::remove_dir_all(base).unwrap();
    }
}
