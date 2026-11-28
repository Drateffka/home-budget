use crate::commands::{Active, Db, Res, err, read_settings};
use crate::{db, maintenance};
use rusqlite::{Connection, OpenFlags, params};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, State};

pub const AVATARS: &[&str] = &["odi-sage", "odi-blue", "odi-plum", "odi-terracotta", "odi-graphite", "odi-mustard", "initials"];
const REGISTRY_FILE: &str = "profiles.json";
const DB_FILE: &str = "budget.db";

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

pub fn migrate_legacy(base: &Path) -> Res<Option<String>> {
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
pub fn open_profile(app: AppHandle, state: State<Db>, id: String) -> Res<()> {
    let mut active = state.active.lock().map_err(err)?;
    *active = None;
    let opened = open(&state.base, &id)?;
    let _ = maintenance::daily_backup(&app, &opened.id, &opened.conn);
    *active = Some(opened);
    Ok(())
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

#[cfg(test)]
mod tests {
    use super::*;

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
        let id = migrate_legacy(&base).unwrap().unwrap();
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
        assert_eq!(migrate_legacy(&base).unwrap(), None);
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn polish_legacy_database_gets_polish_name() {
        let base = temp_base("legacy-pl");
        db::open(&base.join(DB_FILE)).unwrap();
        migrate_legacy(&base).unwrap().unwrap();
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
}
