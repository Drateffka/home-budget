pub(crate) mod history;
#[cfg(test)]
mod tests;

use crate::bank_import::similar::{fragment, prepared};
use crate::commands::{Db, Res, err, properties_on, with_conn};
use crate::property_categories::IS_PROPERTY_ASSET;
use history::Suggestions;
use rusqlite::{Connection, Row, params};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::cmp::Reverse;
use std::collections::HashMap;
use tauri::State;

const NAMED_RULES: usize = 5;

#[derive(Deserialize, Clone, Debug)]
pub struct RuleInput {
    pub pattern: String,
    pub account_id: Option<i64>,
    pub category_id: i64,
    pub asset_id: Option<i64>,
}

#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Problem {
    Regex,
    TooShort,
    AccountArchived,
    CategoryArchived,
    CategoryNotAllowed,
    PropertiesOff,
    PropertyArchived,
    NotAProperty,
    PropertyRequired,
    PropertyCategoryRequired,
    VehicleRequired,
}

impl Problem {
    fn error(self) -> &'static str {
        match self {
            Problem::Regex => "import_rule_regex",
            Problem::TooShort => "import_rule_too_short",
            Problem::AccountArchived => "import_account_unavailable",
            Problem::CategoryArchived | Problem::CategoryNotAllowed => "import_category_unavailable",
            Problem::PropertiesOff => "import_rule_properties_off",
            Problem::PropertyArchived => "asset_archived",
            Problem::NotAProperty => "unknown_asset",
            Problem::PropertyRequired => "property_required",
            Problem::PropertyCategoryRequired => "property_category_required",
            Problem::VehicleRequired => "vehicle_required",
        }
    }

    fn may_stay(self, old: &Rule, input: &RuleInput) -> bool {
        match self {
            Problem::AccountArchived => old.account_id == input.account_id,
            Problem::CategoryArchived => old.category_id == input.category_id,
            Problem::PropertiesOff | Problem::PropertyArchived => old.asset_id == input.asset_id,
            _ => false,
        }
    }
}

struct Account {
    name: String,
    archived: bool,
}

struct Category {
    name: String,
    kind: String,
    scope: String,
    archived: bool,
}

struct Asset {
    name: String,
    archived: bool,
    is_property: bool,
}

struct Targets {
    accounts: HashMap<i64, Account>,
    categories: HashMap<i64, Category>,
    assets: HashMap<i64, Asset>,
    properties_on: bool,
}

fn load_by_id<T>(conn: &Connection, sql: &str, read: impl Fn(&Row) -> rusqlite::Result<T>) -> Res<HashMap<i64, T>> {
    conn.prepare(sql).and_then(|mut stmt| stmt.query_map([], |r| Ok((r.get(0)?, read(r)?)))?.collect()).map_err(err)
}

impl Targets {
    fn load(conn: &Connection) -> Res<Targets> {
        Ok(Targets {
            accounts: load_by_id(conn, "SELECT id, name, archived_at IS NOT NULL FROM accounts", |r| {
                Ok(Account { name: r.get(1)?, archived: r.get(2)? })
            })?,
            categories: load_by_id(conn, "SELECT id, name, kind, scope, archived_at IS NOT NULL FROM categories", |r| {
                Ok(Category { name: r.get(1)?, kind: r.get(2)?, scope: r.get(3)?, archived: r.get(4)? })
            })?,
            assets: load_by_id(conn, &format!("SELECT id, name, archived_at IS NOT NULL, {IS_PROPERTY_ASSET} FROM assets"), |r| {
                Ok(Asset { name: r.get(1)?, archived: r.get(2)?, is_property: r.get(3)? })
            })?,
            properties_on: properties_on(conn).map_err(err)?,
        })
    }

    fn problems(&self, account_id: Option<i64>, category_id: i64, asset_id: Option<i64>) -> Vec<Problem> {
        let mut problems = Vec::new();
        if account_id.is_some_and(|id| self.accounts.get(&id).is_none_or(|account| account.archived)) {
            problems.push(Problem::AccountArchived);
        }
        let category = self.categories.get(&category_id).filter(|category| !["property_group", "vehicle_group", "trip", "trip_group"].contains(&category.scope.as_str()));
        match category {
            None => problems.push(Problem::CategoryNotAllowed),
            Some(category) if category.archived => problems.push(Problem::CategoryArchived),
            Some(_) => {}
        }
        if let Some(id) = asset_id {
            match self.assets.get(&id).filter(|asset| asset.is_property) {
                None => problems.push(Problem::NotAProperty),
                Some(_) if !self.properties_on => problems.push(Problem::PropertiesOff),
                Some(asset) if asset.archived => problems.push(Problem::PropertyArchived),
                Some(_) => {}
            }
        }
        match category {
            Some(category) if category.scope == "property" && asset_id.is_none() => problems.push(Problem::PropertyRequired),
            Some(category) if category.scope == "vehicle" => problems.push(Problem::VehicleRequired),
            Some(category) if category.scope == "general" && category.kind == "expense" && asset_id.is_some() => {
                problems.push(Problem::PropertyCategoryRequired);
            }
            _ => {}
        }
        problems
    }

    fn account_name(&self, id: Option<i64>) -> Option<String> {
        id.and_then(|id| self.accounts.get(&id)).map(|account| account.name.clone())
    }

    fn category_name(&self, id: i64) -> String {
        self.categories.get(&id).map(|category| category.name.clone()).unwrap_or_default()
    }

    fn asset_name(&self, id: Option<i64>) -> Option<String> {
        id.and_then(|id| self.assets.get(&id)).map(|asset| asset.name.clone())
    }

    fn kind(&self, category_id: i64) -> Option<&str> {
        self.categories.get(&category_id).map(|category| category.kind.as_str())
    }
}

struct Rule {
    id: i64,
    pattern: String,
    account_id: Option<i64>,
    category_id: i64,
    asset_id: Option<i64>,
    problems: Vec<Problem>,
}

impl Rule {
    fn can_match(&self) -> bool {
        !self.problems.iter().any(|problem| matches!(problem, Problem::Regex | Problem::TooShort))
    }

    fn matches(&self, text: &str, account_id: i64) -> bool {
        self.can_match() && self.account_id.is_none_or(|id| id == account_id) && text.contains(&self.pattern)
    }
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct AppliedRule {
    pub id: i64,
    pub pattern: String,
    pub category_id: i64,
    pub asset_id: Option<i64>,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct RuleView {
    pub id: i64,
    pub pattern: String,
    pub account_id: Option<i64>,
    pub account_name: Option<String>,
    pub category_id: i64,
    pub category_name: String,
    pub asset_id: Option<i64>,
    pub asset_name: Option<String>,
    pub problem: Option<Problem>,
}

pub struct Rules {
    targets: Targets,
    rules: Vec<Rule>,
}

impl Rules {
    pub fn load(conn: &Connection) -> Res<Rules> {
        let targets = Targets::load(conn)?;
        let mut stmt = conn.prepare("SELECT id, pattern, match_type, account_id, category_id, asset_id FROM import_rules").map_err(err)?;
        let stored = stmt
            .query_map([], |r| {
                let (stored, match_type): (String, String) = (r.get(1)?, r.get(2)?);
                let (account_id, category_id, asset_id) = (r.get(3)?, r.get(4)?, r.get(5)?);
                let (pattern, text_problem) = match fragment(&stored) {
                    _ if match_type != "contains" => (stored, Some(Problem::Regex)),
                    None => (prepared(&stored), Some(Problem::TooShort)),
                    Some(pattern) => (pattern, None),
                };
                let problems = text_problem.into_iter().chain(targets.problems(account_id, category_id, asset_id)).collect();
                Ok(Rule { id: r.get(0)?, pattern, account_id, category_id, asset_id, problems })
            })
            .map_err(err)?;
        let mut rules: Vec<Rule> = stored.collect::<rusqlite::Result<_>>().map_err(err)?;
        rules.sort_by_cached_key(|rule| Reverse((rule.account_id.is_some(), rule.pattern.chars().count(), rule.id)));
        Ok(Rules { targets, rules })
    }

    pub fn apply(&self, text: &str, account_id: i64, amount: i64) -> Option<AppliedRule> {
        let best = self.rules.iter().find(|rule| rule.matches(text, account_id))?;
        let kind = if amount < 0 { "expense" } else { "income" };
        (best.problems.is_empty() && self.targets.kind(best.category_id) == Some(kind)).then(|| AppliedRule {
            id: best.id,
            pattern: best.pattern.clone(),
            category_id: best.category_id,
            asset_id: best.asset_id,
        })
    }

    pub fn can_fill(&self, category_id: i64, asset_id: Option<i64>, amount: i64) -> bool {
        let kind = if amount < 0 { "expense" } else { "income" };
        self.targets.problems(None, category_id, asset_id).is_empty() && self.targets.kind(category_id) == Some(kind)
    }

    pub fn matches_any(&self, text: &str, account_id: i64) -> bool {
        self.rules.iter().any(|rule| rule.matches(text, account_id))
    }

    fn views(&self) -> Vec<RuleView> {
        let view = |rule: &Rule| RuleView {
            id: rule.id,
            pattern: rule.pattern.clone(),
            account_id: rule.account_id,
            account_name: self.targets.account_name(rule.account_id),
            category_id: rule.category_id,
            category_name: self.targets.category_name(rule.category_id),
            asset_id: rule.asset_id,
            asset_name: self.targets.asset_name(rule.asset_id),
            problem: rule.problems.first().copied(),
        };
        let mut views: Vec<RuleView> = self.rules.iter().map(view).collect();
        views.sort_by(|a, b| (&a.pattern, &a.account_name, a.id).cmp(&(&b.pattern, &b.account_name, b.id)));
        views
    }

    fn save(&mut self, conn: &Connection, id: Option<i64>, input: &RuleInput) -> Res<()> {
        let old = id.map(|id| self.rules.iter().position(|rule| rule.id == id).ok_or("not_found")).transpose()?;
        if old.is_some_and(|old| self.rules[old].problems.contains(&Problem::Regex)) {
            return Err(Problem::Regex.error().into());
        }
        let pattern = fragment(&input.pattern).ok_or(Problem::TooShort.error())?;
        let problems = self.targets.problems(input.account_id, input.category_id, input.asset_id);
        let may_stay = |problem: &Problem| old.is_some_and(|old| problem.may_stay(&self.rules[old], input));
        if let Some(problem) = problems.iter().find(|problem| !may_stay(problem)) {
            return Err(problem.error().into());
        }
        let is_same = |rule: &&Rule| Some(rule.id) != id && rule.can_match() && rule.pattern == pattern && rule.account_id == input.account_id;
        if let Some(other) = self.rules.iter().find(is_same) {
            let details = json!([other.id, other.pattern, self.targets.category_name(other.category_id)]);
            return Err(format!("import_rule_exists|{details}"));
        }
        let saved_id = match id {
            Some(id) => conn
                .execute(
                    "UPDATE import_rules SET pattern = ?2, account_id = ?3, category_id = ?4, asset_id = ?5 WHERE id = ?1",
                    params![id, pattern, input.account_id, input.category_id, input.asset_id],
                )
                .map(|_| id),
            None => conn
                .execute(
                    "INSERT INTO import_rules (pattern, account_id, category_id, asset_id) VALUES (?1, ?2, ?3, ?4)",
                    params![pattern, input.account_id, input.category_id, input.asset_id],
                )
                .map(|_| conn.last_insert_rowid()),
        };
        let (account_id, category_id, asset_id) = (input.account_id, input.category_id, input.asset_id);
        let rule = Rule { id: saved_id.map_err(err)?, pattern, account_id, category_id, asset_id, problems };
        match old {
            Some(old) => self.rules[old] = rule,
            None => self.rules.push(rule),
        }
        Ok(())
    }
}

pub fn save_and<T>(conn: &mut Connection, id: Option<i64>, inputs: &[RuleInput], then: impl FnOnce(&Connection) -> Res<T>) -> Res<T> {
    let tx = conn.transaction().map_err(err)?;
    let mut rules = Rules::load(&tx)?;
    for input in inputs {
        rules.save(&tx, id, input)?;
    }
    let result = then(&tx)?;
    tx.commit().map_err(err)?;
    Ok(result)
}

fn save(conn: &mut Connection, id: Option<i64>, inputs: &[RuleInput]) -> Res<()> {
    save_and(conn, id, inputs, |_| Ok(()))
}

fn delete(conn: &Connection, id: i64) -> Res<()> {
    let deleted = conn.execute("DELETE FROM import_rules WHERE id = ?1", params![id]).map_err(err)?;
    if deleted == 1 { Ok(()) } else { Err("not_found".into()) }
}

fn ensure_no_rules(conn: &Connection, column: &str, id: i64, error: &str) -> Res<()> {
    let sql = format!("SELECT pattern FROM import_rules WHERE {column} = ?1 ORDER BY pattern, id");
    let patterns: Vec<String> =
        conn.prepare(&sql).and_then(|mut stmt| stmt.query_map(params![id], |r| r.get(0))?.collect()).map_err(err)?;
    if patterns.is_empty() {
        return Ok(());
    }
    let named = &patterns[..patterns.len().min(NAMED_RULES)];
    Err(format!("{error}|{}", json!({ "names": named, "others": patterns.len() - named.len() })))
}

pub(crate) fn ensure_account_has_no_rules(conn: &Connection, id: i64) -> Res<()> {
    ensure_no_rules(conn, "account_id", id, "account_used_by_rules")
}

pub(crate) fn ensure_category_has_no_rules(conn: &Connection, id: i64) -> Res<()> {
    ensure_no_rules(conn, "category_id", id, "category_used_by_rules")
}

#[tauri::command]
pub fn list_import_rules(state: State<Db>) -> Res<Vec<RuleView>> {
    with_conn(&state, |conn| Ok(Rules::load(conn)?.views()))
}

#[tauri::command]
pub async fn create_import_rules(state: State<'_, Db>, rules: Vec<RuleInput>) -> Res<()> {
    with_conn(&state, |conn| save(conn, None, &rules))
}

#[tauri::command]
pub fn update_import_rule(state: State<Db>, id: i64, rule: RuleInput) -> Res<()> {
    with_conn(&state, |conn| save(conn, Some(id), &[rule]))
}

#[tauri::command]
pub fn delete_import_rule(state: State<Db>, id: i64) -> Res<()> {
    with_conn(&state, |conn| delete(conn, id))
}

#[tauri::command]
pub async fn suggest_import_rules(state: State<'_, Db>) -> Res<Suggestions> {
    with_conn(&state, |conn| history::suggest(conn))
}
