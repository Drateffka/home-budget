use crate::commands::TransactionInput;
use rusqlite::{Connection, OptionalExtension, params};
use std::collections::HashMap;

pub const MIGRATION_VERSION: usize = 8;

const GROUP_PL: &str = "Nieruchomości";
const GROUP_EN: &str = "Properties";

const DEFAULTS_PL: &[(&str, &str)] = &[
    ("Czynsz", "operating"),
    ("Ogrzewanie", "operating"),
    ("Prąd", "operating"),
    ("Gaz", "operating"),
    ("Woda", "operating"),
    ("Internet", "operating"),
    ("Wyposażenie", "capital"),
    ("Remonty", "capital"),
    ("Ubezpieczenie", "operating"),
    ("Podatek od nieruchomości", "operating"),
];

const DEFAULTS_EN: &[(&str, &str)] = &[
    ("Rent and service charge", "operating"),
    ("Heating", "operating"),
    ("Electricity", "operating"),
    ("Gas", "operating"),
    ("Water", "operating"),
    ("Internet", "operating"),
    ("Equipment", "capital"),
    ("Repairs", "capital"),
    ("Insurance", "operating"),
    ("Property tax", "operating"),
];

pub const IS_PROPERTY_ASSET: &str = "kind IN ('real_estate', 'other') AND role IN ('rental', 'own_use')";

pub fn seed(conn: &Connection, locale: &str) -> rusqlite::Result<()> {
    let (group, defaults) = if locale == "en" { (GROUP_EN, DEFAULTS_EN) } else { (GROUP_PL, DEFAULTS_PL) };
    conn.execute(
        "INSERT INTO categories (kind, expense_class, name, sort_order, scope) VALUES ('expense', NULL, ?1, -1, 'property_group')",
        params![group],
    )?;
    for (order, (name, class)) in defaults.iter().enumerate() {
        conn.execute(
            "INSERT INTO categories (kind, expense_class, name, sort_order, scope) VALUES ('expense', ?1, ?2, ?3, 'property')",
            params![class, name, order as i64],
        )?;
    }
    Ok(())
}

pub fn is_property(conn: &Connection, asset_id: i64) -> rusqlite::Result<bool> {
    conn.query_row(&format!("SELECT EXISTS (SELECT 1 FROM assets WHERE id = ?1 AND {IS_PROPERTY_ASSET})"), params![asset_id], |r| r.get(0))
}

pub(crate) fn folded(name: &str) -> String {
    name.trim()
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'ą' => 'a',
            'ć' => 'c',
            'ę' => 'e',
            'ł' => 'l',
            'ń' => 'n',
            'ó' => 'o',
            'ś' => 's',
            'ź' | 'ż' => 'z',
            other => other,
        })
        .collect()
}

pub(crate) fn unplaced(what: &str) -> rusqlite::Error {
    rusqlite::Error::InvalidParameterName(format!("migration_unplaced:{what}"))
}

pub fn unplaced_detail(error: &rusqlite::Error) -> Option<String> {
    match error {
        rusqlite::Error::InvalidParameterName(text) => text.strip_prefix("migration_unplaced:").map(str::to_string),
        _ => None,
    }
}

pub(crate) struct Mover<'a> {
    conn: &'a Connection,
    scope: &'static str,
    moved: HashMap<i64, i64>,
}

impl<'a> Mover<'a> {
    pub(crate) fn new(conn: &'a Connection, scope: &'static str) -> Mover<'a> {
        Mover { conn, scope, moved: HashMap::new() }
    }

    fn target(&mut self, category_id: Option<i64>, what: &str) -> rusqlite::Result<i64> {
        let category_id = category_id.ok_or_else(|| unplaced(what))?;
        if let Some(target) = self.moved.get(&category_id) {
            return Ok(*target);
        }
        let found: Option<(String, String, Option<String>)> = self
            .conn
            .query_row("SELECT name, kind, expense_class FROM categories WHERE id = ?1", params![category_id], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })
            .optional()?;
        let Some((name, _, class)) = found.filter(|f| f.1 == "expense") else {
            return Err(unplaced(what));
        };
        let class = class.unwrap_or_else(|| "operating".into());
        let mut stmt = self.conn.prepare("SELECT id, name FROM categories WHERE scope = ?2 AND expense_class = ?1 ORDER BY sort_order, id")?;
        let candidates: Vec<(i64, String)> = stmt.query_map(params![class, self.scope], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        let wanted = folded(&name);
        let target = match candidates.into_iter().find(|(_, n)| folded(n) == wanted) {
            Some((id, _)) => id,
            None => {
                self.conn.execute(
                    "INSERT INTO categories (kind, expense_class, name, sort_order, scope)
                     VALUES ('expense', ?1, ?2, (SELECT COALESCE(MAX(sort_order), 0) + 1 FROM categories WHERE scope = ?3), ?3)",
                    params![class, name.trim(), self.scope],
                )?;
                self.conn.last_insert_rowid()
            }
        };
        self.moved.insert(category_id, target);
        Ok(target)
    }
}

fn to_sql_error(error: serde_json::Error) -> rusqlite::Error {
    rusqlite::Error::ToSqlConversionFailure(Box::new(error))
}

pub fn migrate_existing(conn: &Connection) -> rusqlite::Result<()> {
    let categories: i64 = conn.query_row("SELECT COUNT(*) FROM categories", [], |r| r.get(0))?;
    if categories == 0 {
        return Ok(());
    }
    let locale: Option<String> = conn.query_row("SELECT value FROM settings WHERE key = 'locale'", [], |r| r.get(0)).optional()?;
    seed(conn, locale.as_deref().unwrap_or("pl"))?;
    let mut mover = Mover::new(conn, "property");
    move_expenses(conn, &mut mover, IS_PROPERTY_ASSET)?;

    let schedules: Vec<(i64, i64)> =
        conn.prepare("SELECT id, category_id FROM bill_schedules ORDER BY id")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
    for (schedule_id, category_id) in schedules {
        let target = mover.target(Some(category_id), &format!("bill_schedule {schedule_id}"))?;
        conn.execute("UPDATE bill_schedules SET category_id = ?2 WHERE id = ?1", params![schedule_id, target])?;
    }
    Ok(())
}

pub(crate) fn move_expenses(conn: &Connection, mover: &mut Mover, asset_filter: &str) -> rusqlite::Result<()> {
    let lines: Vec<(i64, Option<i64>)> = conn
        .prepare(&format!(
            "SELECT l.id, l.category_id FROM transaction_lines l JOIN transactions t ON t.id = l.transaction_id
             WHERE t.kind = 'expense' AND l.to_account_id IS NULL AND l.asset_id IN (SELECT id FROM assets WHERE {asset_filter})
             ORDER BY l.id"
        ))?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (line_id, category_id) in lines {
        let target = mover.target(category_id, &format!("transaction_line {line_id}"))?;
        conn.execute("UPDATE transaction_lines SET category_id = ?2 WHERE id = ?1", params![line_id, target])?;
    }

    let rules: Vec<(i64, String)> =
        conn.prepare("SELECT id, template FROM recurring_rules ORDER BY id")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
    for (rule_id, json) in rules {
        let mut template: TransactionInput = serde_json::from_str(&json).map_err(to_sql_error)?;
        if template.kind != "expense" {
            continue;
        }
        let mut changed = false;
        for line in template.lines.iter_mut() {
            let Some(asset_id) = line.asset_id else { continue };
            let matches: bool =
                conn.query_row(&format!("SELECT EXISTS (SELECT 1 FROM assets WHERE id = ?1 AND {asset_filter})"), params![asset_id], |r| r.get(0))?;
            if !matches {
                continue;
            }
            line.category_id = Some(mover.target(line.category_id, &format!("recurring_rule {rule_id}"))?);
            changed = true;
        }
        if changed {
            let json = serde_json::to_string(&template).map_err(to_sql_error)?;
            conn.execute("UPDATE recurring_rules SET template = ?2 WHERE id = ?1", params![rule_id, json])?;
        }
    }

    let import_rules: Vec<(i64, i64)> = conn
        .prepare(&format!(
            "SELECT r.id, r.category_id FROM import_rules r JOIN categories c ON c.id = r.category_id
             WHERE c.kind = 'expense' AND r.asset_id IN (SELECT id FROM assets WHERE {asset_filter}) ORDER BY r.id"
        ))?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (rule_id, category_id) in import_rules {
        let target = mover.target(Some(category_id), &format!("import_rule {rule_id}"))?;
        conn.execute("UPDATE import_rules SET category_id = ?2 WHERE id = ?1", params![rule_id, target])?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use std::path::{Path, PathBuf};
    use std::time::{SystemTime, UNIX_EPOCH};

    const OLD_MIGRATIONS: &[&str] = &[
        include_str!("../migrations/0001_initial.sql"),
        include_str!("../migrations/0002_recurring_occurrences.sql"),
        include_str!("../migrations/0003_profile_photo.sql"),
        include_str!("../migrations/0004_bill_skips.sql"),
        include_str!("../migrations/0005_asset_disposal.sql"),
        include_str!("../migrations/0006_bill_payment_overrides.sql"),
        include_str!("../migrations/0007_property_types.sql"),
    ];

    fn version_seven(conn: &Connection, locale: Option<&str>) {
        for sql in OLD_MIGRATIONS {
            conn.execute_batch(sql).unwrap();
        }
        conn.execute_batch(
            "PRAGMA user_version = 7;
             INSERT INTO currencies (code, name, is_base) VALUES ('PLN', 'zloty', 1);
             INSERT INTO accounts (id, name, type, currency, opening_balance, opening_date) VALUES (1, 'Bank', 'current', 'PLN', 0, '2026-01-01');
             INSERT INTO assets (id, kind, role, name, currency) VALUES (1, 'real_estate', 'rental', 'Flat', 'PLN'), (2, 'other', 'own_use', 'Cabin', 'PLN'),
                 (3, 'vehicle', 'vehicle', 'Car', 'PLN');",
        )
        .unwrap();
        if let Some(locale) = locale {
            conn.execute("INSERT INTO settings (key, value) VALUES ('locale', ?1)", params![locale]).unwrap();
        }
    }

    fn old_category(conn: &Connection, kind: &str, class: Option<&str>, name: &str) -> i64 {
        conn.execute("INSERT INTO categories (kind, expense_class, name) VALUES (?1, ?2, ?3)", params![kind, class, name]).unwrap();
        conn.last_insert_rowid()
    }

    fn post(conn: &Connection, kind: &str, date: &str, lines: &[(i64, i64, Option<i64>)]) -> i64 {
        let total: i64 = lines.iter().map(|l| l.0).sum();
        conn.execute(
            "INSERT INTO transactions (kind, date, description, account_id, amount, rate_to_base) VALUES (?1, ?2, '', 1, ?3, 1.0)",
            params![kind, date, total],
        )
        .unwrap();
        let id = conn.last_insert_rowid();
        for (amount, category, asset) in lines {
            conn.execute(
                "INSERT INTO transaction_lines (transaction_id, amount, category_id, asset_id) VALUES (?1, ?2, ?3, ?4)",
                params![id, amount, category, asset],
            )
            .unwrap();
        }
        id
    }

    fn line_categories(conn: &Connection, transaction_id: i64) -> Vec<i64> {
        conn.prepare("SELECT category_id FROM transaction_lines WHERE transaction_id = ?1 ORDER BY id")
            .unwrap()
            .query_map(params![transaction_id], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap()
    }

    fn named(conn: &Connection, scope: &str, name: &str) -> (i64, Option<String>) {
        conn.query_row("SELECT id, expense_class FROM categories WHERE scope = ?1 AND name = ?2", params![scope, name], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
    }

    fn monthly_totals(conn: &Connection) -> Vec<(String, String, String, i64)> {
        conn.prepare(
            "SELECT month, category_kind, expense_class, SUM(base_amount) FROM line_values GROUP BY month, category_kind, expense_class ORDER BY 1, 2, 3",
        )
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap()
    }

    fn version(conn: &Connection) -> i64 {
        conn.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap()
    }

    #[test]
    fn dev_build_data_moves_to_property_categories_with_unchanged_totals() {
        let conn = Connection::open_in_memory().unwrap();
        version_seven(&conn, Some("en"));
        let gas = old_category(&conn, "expense", Some("operating"), "gas ");
        let renovation = old_category(&conn, "expense", Some("capital"), "Renovation");
        let repairs = old_category(&conn, "expense", Some("capital"), "Repairs");
        let food = old_category(&conn, "expense", Some("operating"), "Food");
        let rent = old_category(&conn, "income", None, "Rent");
        let mixed = post(&conn, "expense", "2026-10-05", &[(5000, gas, Some(1)), (3000, food, None), (2000, gas, Some(3))]);
        let capex = post(&conn, "expense", "2026-10-06", &[(90000, renovation, Some(2)), (10000, repairs, Some(1))]);
        let income = post(&conn, "income", "2026-10-07", &[(300000, rent, Some(1))]);
        let template = format!(
            r#"{{"kind":"expense","date":"2026-10-10","description":"Gas","account_id":1,"to_account_id":null,"amount":7000,"amount_to":null,
                "lines":[{{"amount":5000,"category_id":{gas},"asset_id":1,"increases_asset_value":false}},{{"amount":2000,"category_id":{food},"asset_id":null,"increases_asset_value":false}}]}}"#
        );
        conn.execute("INSERT INTO recurring_rules (template, frequency, day, start_date) VALUES (?1, 'monthly', 10, '2026-10-10')", params![template]).unwrap();
        conn.execute("INSERT INTO import_rules (pattern, category_id, asset_id) VALUES ('GAS', ?1, 1), ('SHOP', ?2, NULL)", params![gas, food]).unwrap();
        conn.execute(
            "INSERT INTO bill_schedules (asset_id, category_id, frequency, due_day, grace_days, active_from) VALUES (1, ?1, 'monthly', 10, 7, '2026-01')",
            params![gas],
        )
        .unwrap();
        let before = monthly_totals(&conn);

        db::migrate(&conn).unwrap();

        assert_eq!(version(&conn), db::schema_version());
        assert_eq!(monthly_totals(&conn), before);
        let property_gas = named(&conn, "property", "Gas");
        assert_eq!(property_gas.1.as_deref(), Some("operating"));
        let property_renovation = named(&conn, "property", "Renovation");
        assert_eq!(property_renovation.1.as_deref(), Some("capital"));
        let property_repairs = named(&conn, "property", "Repairs");
        assert_eq!(line_categories(&conn, mixed), vec![property_gas.0, food, named(&conn, "vehicle", "gas").0]);
        assert_eq!(line_categories(&conn, capex), vec![property_renovation.0, property_repairs.0]);
        assert_eq!(line_categories(&conn, income), vec![rent]);
        let stored: String = conn.query_row("SELECT template FROM recurring_rules", [], |r| r.get(0)).unwrap();
        let parsed: TransactionInput = serde_json::from_str(&stored).unwrap();
        assert_eq!(parsed.lines.iter().map(|l| l.category_id).collect::<Vec<_>>(), vec![Some(property_gas.0), Some(food)]);
        let rules: Vec<i64> =
            conn.prepare("SELECT category_id FROM import_rules ORDER BY id").unwrap().query_map([], |r| r.get(0)).unwrap().collect::<rusqlite::Result<_>>().unwrap();
        assert_eq!(rules, vec![property_gas.0, food]);
        let schedule: i64 = conn.query_row("SELECT category_id FROM bill_schedules", [], |r| r.get(0)).unwrap();
        assert_eq!(schedule, property_gas.0);
        let group: (String, Option<String>) =
            conn.query_row("SELECT name, expense_class FROM categories WHERE scope = 'property_group'", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        assert_eq!(group, ("Properties".to_string(), None));
        let general: i64 = conn.query_row("SELECT COUNT(*) FROM categories WHERE scope = 'general'", [], |r| r.get(0)).unwrap();
        assert_eq!(general, 6);
        let property: i64 = conn.query_row("SELECT COUNT(*) FROM categories WHERE scope = 'property'", [], |r| r.get(0)).unwrap();
        assert_eq!(property, 11);
    }

    #[test]
    fn polish_names_match_without_case_and_diacritics_and_keep_the_class() {
        let conn = Connection::open_in_memory().unwrap();
        version_seven(&conn, None);
        let power = old_category(&conn, "expense", Some("operating"), "PRAD");
        let repairs = old_category(&conn, "expense", Some("operating"), "Remonty");
        let paid = post(&conn, "expense", "2026-10-05", &[(5000, power, Some(1)), (7000, repairs, Some(1))]);
        db::migrate(&conn).unwrap();
        let default_power = named(&conn, "property", "Prąd");
        let rows: Vec<(i64, Option<String>)> = conn
            .prepare("SELECT id, expense_class FROM categories WHERE scope = 'property' AND name = 'Remonty' ORDER BY id")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        assert_eq!(rows.iter().map(|r| r.1.as_deref()).collect::<Vec<_>>(), vec![Some("capital"), Some("operating")]);
        assert_eq!(line_categories(&conn, paid), vec![default_power.0, rows[1].0]);
        assert_eq!(named(&conn, "property_group", "Nieruchomości").1, None);
    }

    #[test]
    fn an_empty_database_gets_only_the_schema() {
        let conn = db::open(Path::new(":memory:")).unwrap();
        let count: i64 = conn.query_row("SELECT COUNT(*) FROM categories", [], |r| r.get(0)).unwrap();
        assert_eq!(count, 0);
    }

    fn scoped_names(conn: &Connection, scope: &str) -> Vec<(String, Option<String>)> {
        conn.prepare("SELECT name, expense_class FROM categories WHERE scope = ?1 ORDER BY sort_order, id")
            .unwrap()
            .query_map(params![scope], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap()
    }

    #[test]
    fn new_profiles_get_the_group_and_ten_defaults_next_to_the_general_list() {
        for (locale, group, equipment, first_general) in [("pl", "Nieruchomości", "Wyposażenie", "Mieszkanie"), ("en", "Properties", "Equipment", "Housing")] {
            let conn = db::open(Path::new(":memory:")).unwrap();
            db::seed_categories(&conn, locale).unwrap();
            assert_eq!(scoped_names(&conn, "property_group"), vec![(group.to_string(), None)]);
            let property = scoped_names(&conn, "property");
            assert_eq!(property.len(), 10);
            let capital: Vec<&str> = property.iter().filter(|p| p.1.as_deref() == Some("capital")).map(|p| p.0.as_str()).collect();
            assert_eq!(capital[0], equipment);
            assert_eq!(capital.len(), 2);
            let general = scoped_names(&conn, "general");
            assert_eq!(general.len(), 15);
            assert_eq!(general[0].0, first_general);
        }
    }

    fn temp_dir(name: &str) -> PathBuf {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("bbb-property-categories-{name}-{nanos}"));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn backups_in(dir: &Path) -> Vec<String> {
        std::fs::read_dir(dir).map(|e| e.filter_map(|f| f.ok()).map(|f| f.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default()
    }

    #[test]
    fn a_backup_is_written_before_the_migration_only_when_there_are_transactions() {
        let dir = temp_dir("backup");
        let empty = dir.join("empty.db");
        version_seven(&Connection::open(&empty).unwrap(), Some("pl"));
        db::open_profile(&empty, Some(&dir.join("empty-backups"))).unwrap();
        assert!(backups_in(&dir.join("empty-backups")).is_empty());

        let used = dir.join("used.db");
        {
            let conn = Connection::open(&used).unwrap();
            version_seven(&conn, Some("pl"));
            let food = old_category(&conn, "expense", Some("operating"), "Jedzenie");
            post(&conn, "expense", "2026-10-05", &[(5000, food, None)]);
        }
        let conn = db::open_profile(&used, Some(&dir.join("used-backups"))).unwrap();
        assert_eq!(version(&conn), db::schema_version());
        let names = backups_in(&dir.join("used-backups"));
        assert_eq!(names.len(), 1);
        assert!(names[0].starts_with("backup-") && names[0].ends_with("-before-0008.db"), "{}", names[0]);
        let copy = Connection::open(dir.join("used-backups").join(&names[0])).unwrap();
        assert_eq!(version(&copy), 7);
        drop(copy);
        drop(conn);
        db::open_profile(&used, Some(&dir.join("used-backups"))).unwrap();
        assert_eq!(backups_in(&dir.join("used-backups")).len(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn anything_that_cannot_be_placed_aborts_and_names_the_backup() {
        let dir = temp_dir("abort");
        let path = dir.join("budget.db");
        let schedule = {
            let conn = Connection::open(&path).unwrap();
            version_seven(&conn, Some("en"));
            let gas = old_category(&conn, "expense", Some("operating"), "Gas");
            let salary = old_category(&conn, "income", None, "Salary");
            post(&conn, "expense", "2026-10-05", &[(5000, gas, Some(1))]);
            conn.execute(
                "INSERT INTO bill_schedules (asset_id, category_id, frequency, due_day, grace_days, active_from) VALUES (1, ?1, 'monthly', 10, 7, '2026-01')",
                params![salary],
            )
            .unwrap();
            conn.last_insert_rowid()
        };
        let backups = dir.join("backups");
        let error = db::open_profile(&path, Some(&backups)).err().unwrap();
        let names = backups_in(&backups);
        assert_eq!(names.len(), 1);
        let shown = backups.join(&names[0]).to_string_lossy().into_owned();
        assert_eq!(error, format!("migration_failed|{shown}|bill_schedule {schedule}"));
        let conn = Connection::open(&path).unwrap();
        assert_eq!(version(&conn), 7);
        let has_scope: i64 = conn.query_row("SELECT COUNT(*) FROM pragma_table_info('categories') WHERE name = 'scope'", [], |r| r.get(0)).unwrap();
        assert_eq!(has_scope, 0);
        let gas_lines: i64 = conn.query_row("SELECT COUNT(*) FROM transaction_lines WHERE category_id = 1", [], |r| r.get(0)).unwrap();
        assert_eq!(gas_lines, 1);
        drop(conn);
        let _ = std::fs::remove_dir_all(dir);
    }
}
