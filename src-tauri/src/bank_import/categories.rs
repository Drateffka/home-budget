use super::Bank;
use super::text::single_spaces;
use crate::commands::{Res, err, insert_category};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

const USABLE_CATEGORY: &str = "c.archived_at IS NULL AND c.kind = 'expense' AND c.scope IN ('general', 'property', 'vehicle')";

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StoredLink {
    pub category_id: Option<i64>,
    pub usable: bool,
    pub needs_asset: bool,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(tag = "choice", rename_all = "snake_case")]
pub enum BankCategoryChoice {
    Category { category_id: i64 },
    Create,
    Each,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct BankCategoryLink {
    pub bank: Bank,
    pub name: String,
    pub name_key: String,
    pub category_id: Option<i64>,
    pub category_name: Option<String>,
    pub usable: bool,
}

fn plain(c: char) -> &'static str {
    match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ą' => "a",
        'ç' | 'ć' | 'č' => "c",
        'è' | 'é' | 'ê' | 'ë' | 'ę' | 'ě' => "e",
        'ì' | 'í' | 'î' | 'ï' => "i",
        'ł' => "l",
        'ñ' | 'ń' => "n",
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' => "o",
        'ś' | 'š' => "s",
        'ù' | 'ú' | 'û' | 'ü' => "u",
        'ý' | 'ÿ' => "y",
        'ź' | 'ż' | 'ž' => "z",
        'ß' => "ss",
        'æ' => "ae",
        'œ' => "oe",
        _ => "",
    }
}

pub fn name_key(name: &str) -> String {
    let lower = single_spaces(name).to_lowercase();
    lower.chars().map(|c| match plain(c) { "" => c.to_string(), replaced => replaced.to_string() }).collect()
}

pub fn load(conn: &Connection, bank: Bank) -> Res<HashMap<String, StoredLink>> {
    let sql = format!(
        "SELECT b.name_key, b.category_id, b.category_id IS NULL OR COALESCE({USABLE_CATEGORY}, 0), COALESCE(c.scope IN ('property', 'vehicle'), 0)
         FROM bank_categories b LEFT JOIN categories c ON c.id = b.category_id WHERE b.bank = ?1"
    );
    let mut stmt = conn.prepare(&sql).map_err(err)?;
    let rows = stmt
        .query_map(params![bank.code()], |r| Ok((r.get(0)?, StoredLink { category_id: r.get(1)?, usable: r.get(2)?, needs_asset: r.get(3)? })))
        .map_err(err)?;
    rows.collect::<rusqlite::Result<_>>().map_err(err)
}

fn same_named_category(conn: &Connection, name: &str) -> Res<Option<i64>> {
    let key = name_key(name);
    let mut stmt = conn
        .prepare("SELECT id, name FROM categories WHERE kind = 'expense' AND scope = 'general' AND archived_at IS NULL ORDER BY id")
        .map_err(err)?;
    let categories: Vec<(i64, String)> = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).and_then(|rows| rows.collect()).map_err(err)?;
    let found: Vec<i64> = categories.into_iter().filter(|(_, name)| name_key(name) == key).map(|(id, _)| id).collect();
    Ok(if let [only] = found[..] { Some(only) } else { None })
}

fn store(conn: &Connection, bank: Bank, name: &str, category_id: Option<i64>) -> Res<()> {
    conn.execute(
        "INSERT INTO bank_categories (bank, name, name_key, category_id) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(bank, name_key) DO UPDATE SET name = excluded.name, category_id = excluded.category_id",
        params![bank.code(), single_spaces(name), name_key(name), category_id],
    )
    .map_err(err)?;
    Ok(())
}

pub fn link_same_names<'a>(conn: &Connection, bank: Bank, names: impl Iterator<Item = &'a str>, stored: &HashMap<String, StoredLink>) -> Res<()> {
    for name in names {
        if stored.contains_key(&name_key(name)) {
            continue;
        }
        if let Some(category_id) = same_named_category(conn, name)? {
            store(conn, bank, name, Some(category_id))?;
        }
    }
    Ok(())
}

fn ensure_usable(conn: &Connection, category_id: i64) -> Res<()> {
    let usable: Option<bool> = conn
        .query_row(&format!("SELECT {USABLE_CATEGORY} FROM categories c WHERE c.id = ?1"), params![category_id], |r| r.get(0))
        .optional()
        .map_err(err)?;
    if usable == Some(true) { Ok(()) } else { Err("import_category_unavailable".into()) }
}

pub fn choose(conn: &Connection, bank: Bank, name: &str, choice: BankCategoryChoice) -> Res<()> {
    if name_key(name).is_empty() {
        return Err("import_choice_invalid".into());
    }
    let category_id = match choice {
        BankCategoryChoice::Category { category_id } => {
            ensure_usable(conn, category_id)?;
            Some(category_id)
        }
        BankCategoryChoice::Create => match same_named_category(conn, name)? {
            Some(category_id) => Some(category_id),
            None => Some(insert_category(conn, "expense", &single_spaces(name), None, "general")?),
        },
        BankCategoryChoice::Each => None,
    };
    store(conn, bank, name, category_id)
}

pub fn list(conn: &Connection) -> Res<Vec<BankCategoryLink>> {
    let sql = format!(
        "SELECT b.bank, b.name, b.name_key, b.category_id, c.name, b.category_id IS NULL OR COALESCE({USABLE_CATEGORY}, 0)
         FROM bank_categories b LEFT JOIN categories c ON c.id = b.category_id ORDER BY b.bank, b.name_key"
    );
    let mut stmt = conn.prepare(&sql).map_err(err)?;
    let mut rows = stmt.query([]).map_err(err)?;
    let mut found = Vec::new();
    while let Some(row) = rows.next().map_err(err)? {
        found.push(BankCategoryLink {
            bank: Bank::from_code(&row.get::<_, String>(0).map_err(err)?)?,
            name: row.get(1).map_err(err)?,
            name_key: row.get(2).map_err(err)?,
            category_id: row.get(3).map_err(err)?,
            category_name: row.get(4).map_err(err)?,
            usable: row.get(5).map_err(err)?,
        });
    }
    Ok(found)
}

pub fn update(conn: &Connection, bank: Bank, name_key: &str, category_id: Option<i64>) -> Res<()> {
    if let Some(category_id) = category_id {
        ensure_usable(conn, category_id)?;
    }
    let changed = conn
        .execute("UPDATE bank_categories SET category_id = ?3 WHERE bank = ?1 AND name_key = ?2", params![bank.code(), name_key, category_id])
        .map_err(err)?;
    if changed == 1 { Ok(()) } else { Err("not_found".into()) }
}

pub fn delete(conn: &Connection, bank: Bank, name_key: &str) -> Res<()> {
    let deleted = conn.execute("DELETE FROM bank_categories WHERE bank = ?1 AND name_key = ?2", params![bank.code(), name_key]).map_err(err)?;
    if deleted == 1 { Ok(()) } else { Err("not_found".into()) }
}
