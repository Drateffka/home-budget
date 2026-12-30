use super::*;
use crate::commands::{account_balance, net_worth};
use rusqlite::types::Value;
use std::time::{SystemTime, UNIX_EPOCH};

const END: &str = "9999-12-31";
const DATES: &[&str] = &["2025-12-31", "2026-02-15", "2026-03-31", "2026-05-31", END];
const ACCOUNT_IDS: [i64; 8] = [1, 2, 3, 4, 5, 6, 7, 40];
const FINAL_BALANCES: [i64; 8] = [31775813, 59947, 50000, 400, 40000, -70000, 0, 123456];
const DROPPED_TABLE: &str = "import_profiles";
const NEW_TABLES: [&str; 3] = ["bank_accounts", "import_batches", "import_rows"];
const VEHICLE_TABLES: [&str; 5] = ["assets", "categories", "investment_types", "vehicle_readings", "vehicle_reminders"];

type Rows = Vec<Vec<Value>>;
type Snapshot = Vec<(String, Rows)>;
type Schema = Vec<(String, String, String, Option<String>)>;

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let dir = std::env::temp_dir().join(format!("bbb-imports-{name}-{nanos}"));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn category(conn: &Connection, name: &str) -> i64 {
    conn.query_row("SELECT id FROM categories WHERE name = ?1", params![name], |r| r.get(0)).unwrap()
}

pub(crate) fn version_ten(path: &Path) -> Connection {
    let conn = connect(path).unwrap();
    run_migrations(&conn, &MIGRATIONS[..10]).unwrap();
    seed_defaults(&conn).unwrap();
    seed_categories_before_vehicles(&conn, "pl").unwrap();
    let [food, salary, power] = ["Jedzenie", "Wynagrodzenie", "Prąd"].map(|name| category(&conn, name));
    conn.execute_batch(&format!(
        "INSERT INTO exchange_rates (currency, date, rate) VALUES ('EUR', '2025-01-01', 4.0), ('EUR', '2026-03-01', 4.2537), ('USD', '2025-01-01', 3.5);
         INSERT INTO accounts (id, name, type, loan_direction, counterparty, due_date, currency, opening_balance, opening_date, notes, sort_order, archived_at) VALUES
            (40, 'Fund', 'investment', NULL, NULL, NULL, 'PLN', 123456, '2025-06-01', 'long term', 1, NULL),
            (1, 'Main', 'current', NULL, NULL, NULL, 'PLN', 1000000, '2025-01-01', '', 8, NULL),
            (2, 'Euro', 'current', NULL, NULL, NULL, 'EUR', 50000, '2025-01-01', 'travel', 2, NULL),
            (3, 'Savings', 'savings', NULL, NULL, NULL, 'PLN', 0, '2025-01-01', '', 3, NULL),
            (4, 'Old wallet', 'cash', NULL, NULL, NULL, 'USD', 500, '2025-01-01', '', 4, '2026-06-01 10:11:12'),
            (5, 'Lent', 'loan', 'lent', 'Person A', '2027-01-31', 'PLN', 25000, '2025-01-01', '', 5, NULL),
            (6, 'Borrowed', 'loan', 'borrowed', 'Person B', NULL, 'PLN', -70000, '2025-01-01', '', 6, NULL),
            (7, 'Rule only', 'current', NULL, NULL, NULL, 'PLN', 0, '2025-01-01', '', 7, NULL);
         INSERT INTO account_valuations (account_id, date, value) VALUES (40, '2026-01-01', 130000);
         INSERT INTO assets (id, kind, role, name, purchase_date, purchase_price, currency, property_type_id) VALUES
            (1, 'real_estate', 'rental', 'Flat', '2025-01-10', 50000000, 'PLN', 1),
            (2, 'real_estate', 'rental', 'Studio', '2025-02-01', 25000000, 'PLN', 1),
            (3, 'vehicle', 'vehicle', 'Car', NULL, NULL, 'PLN', NULL);
         INSERT INTO asset_valuations (asset_id, date, value) VALUES (1, '2026-02-01', 52000000);
         INSERT INTO goals (id, name, target_amount, account_id) VALUES (1, 'Trip', 100000, 3);
         INSERT INTO goal_allocations (goal_id, date, amount) VALUES (1, '2026-02-01', 5000);
         INSERT INTO recurring_rules (id, template, frequency, day, start_date, last_generated) VALUES
            (1, '{{\"kind\":\"expense\",\"date\":\"2026-01-08\",\"description\":\"Power\",\"account_id\":1,\"to_account_id\":null,\"amount\":3000,\"amount_to\":null,\"lines\":[{{\"amount\":3000,\"category_id\":{power},\"asset_id\":1,\"increases_asset_value\":false}}]}}', 'monthly', 8, '2026-01-08', '2026-01-08');
         INSERT INTO transactions (id, kind, date, description, account_id, to_account_id, amount, amount_to, rate_to_base, recurring_id) VALUES
            (1, 'income', '2026-01-10', 'Pay', 1, NULL, 900000, NULL, 1.0, NULL),
            (2, 'expense', '2026-01-15', 'Shop', 1, NULL, 10000, NULL, 1.0, NULL),
            (3, 'expense', '2026-03-15', 'Abroad', 2, NULL, 303, NULL, 4.2537, NULL),
            (4, 'transfer', '2026-02-01', '', 1, 3, 50000, 50000, 1.0, NULL),
            (5, 'transfer', '2026-03-20', '', 1, 2, 42537, 10000, 1.0, NULL),
            (6, 'transfer', '2026-03-21', '', 4, 1, 100, 350, 3.5, NULL),
            (7, 'expense', '2026-04-04', 'Shop and loan', 1, NULL, 20000, NULL, 1.0, NULL),
            (8, 'expense', '2026-01-08', 'Power', 1, NULL, 3000, NULL, 1.0, 1),
            (9, 'income', '2026-05-05', 'Sale', 1, NULL, 30000000, NULL, 1.0, NULL);
         INSERT INTO transaction_lines (id, transaction_id, amount, category_id, asset_id, to_account_id, goal_id) VALUES
            (1, 1, 900000, {salary}, NULL, NULL, NULL), (2, 2, 6000, {food}, NULL, NULL, 1), (3, 2, 4000, {food}, NULL, NULL, NULL),
            (4, 3, 303, {food}, NULL, NULL, NULL), (5, 7, 5000, {food}, NULL, NULL, NULL), (6, 7, 15000, NULL, NULL, 5, NULL),
            (7, 8, 3000, {power}, 1, NULL, NULL);
         UPDATE assets SET disposal = 'sold', archived_at = '2026-05-05', sale_price = 30000000, sale_account_id = 1, sale_transaction_id = 9 WHERE id = 2;
         INSERT INTO refunds (id, transaction_id, date) VALUES (1, 2, '2026-02-10');
         INSERT INTO refund_lines (refund_id, line_id, amount) VALUES (1, 2, 2000);
         INSERT INTO refund_payouts (refund_id, account_id, amount, received) VALUES (1, 1, 1000, 1000), (1, 2, 1000, 250);
         INSERT INTO recurring_occurrences (rule_id, date, status, transaction_id) VALUES (1, '2026-01-08', 'created', 8), (1, '2026-02-08', 'skipped', NULL);
         INSERT INTO tags (id, name) VALUES (1, 'trip');
         INSERT INTO transaction_tags (transaction_id, tag_id) VALUES (3, 1);
         INSERT INTO budgets (month, category_id, planned) VALUES ('2026-01', {food}, 8000);
         INSERT INTO bill_schedules (id, asset_id, category_id, frequency, due_day, active_from) VALUES (1, 1, {power}, 'monthly', 10, '2026-01-01');
         INSERT INTO bill_payment_overrides (transaction_id, schedule_id, period) VALUES (8, 1, '2026-02');
         INSERT INTO bill_skips (schedule_id, period) VALUES (1, '2026-06');
         INSERT INTO bill_acknowledgements (schedule_id, period, status) VALUES (1, '2026-05', 'missing');
         INSERT INTO leasing_contracts (asset_id, instalment, instalments_total, start_date, currency, ended_at) VALUES (3, 1000, 12, '2025-01-01', 'PLN', '2025-12-31');
         INSERT INTO vehicle_reminders (asset_id, kind, title, due_date) VALUES (3, 'insurance', 'Policy', '2027-01-01');
         INSERT INTO import_profiles (name, account_id, column_map) VALUES ('Sample', 2, '{{}}');
         INSERT INTO import_rules (pattern, account_id, category_id) VALUES ('sample shop', 7, {food});
         INSERT INTO profile_photo (id, mime, data) VALUES (1, 'image/png', x'89504e47');"
    ))
    .unwrap();
    conn
}

fn rows(conn: &Connection, sql: &str) -> Rows {
    let mut stmt = conn.prepare(sql).unwrap();
    let count = stmt.column_count();
    stmt.query_map([], |r| (0..count).map(|i| r.get(i)).collect()).unwrap().collect::<rusqlite::Result<_>>().unwrap()
}

fn sorted_rows(conn: &Connection, sql: &str) -> Rows {
    let mut found = rows(conn, sql);
    found.sort_by_key(|row| format!("{row:?}"));
    found
}

fn texts(conn: &Connection, sql: &str) -> Vec<String> {
    conn.prepare(sql).unwrap().query_map([], |r| r.get(0)).unwrap().collect::<rusqlite::Result<_>>().unwrap()
}

fn tables(conn: &Connection) -> Vec<String> {
    texts(conn, "SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name")
}

fn tables_and_views(conn: &Connection) -> Vec<String> {
    let mut names = tables(conn);
    names.extend(["account_movements", "line_values"].map(String::from));
    names
}

pub(crate) fn snapshot(conn: &Connection) -> Snapshot {
    let mut found: Snapshot =
        tables_and_views(conn).into_iter().map(|name| (name.clone(), sorted_rows(conn, &format!("SELECT * FROM {name}")))).collect();
    found.push(("accounts by rowid".into(), rows(conn, "SELECT rowid, * FROM accounts ORDER BY rowid")));
    found
}

pub(crate) fn upgraded(old_rows: &Snapshot) -> Snapshot {
    let first_view = old_rows.iter().position(|(name, _)| ["account_movements", "line_values"].contains(&name.as_str())).unwrap();
    let (tables, others) = old_rows.split_at(first_view);
    assert_eq!(tables.iter().filter(|(name, _)| name == DROPPED_TABLE).count(), 1);
    let mut expected: Snapshot = tables.iter().filter(|(name, _)| name != DROPPED_TABLE).cloned().collect();
    expected.extend(NEW_TABLES.map(|name| (name.to_string(), Rows::new())));
    expected.sort_by(|a, b| a.0.cmp(&b.0));
    expected.extend(others.iter().cloned());
    with_vehicle_columns(expected)
}

pub(crate) fn with_vehicle_columns(mut rows: Snapshot) -> Snapshot {
    let english = rows.iter().any(|(name, table)| name == "settings" && table.iter().any(|row| row[0] == Value::Text("locale".into()) && row[1] == Value::Text("en".into())));
    for (name, table) in rows.iter_mut() {
        let added = match name.as_str() {
            "assets" => vec![Value::Null; 4],
            "categories" => vec![Value::Integer(0)],
            "asset_valuations" => vec![Value::Integer(0)],
            "vehicle_reminders" => vec![Value::Null, Value::Null, Value::Text(String::new()), Value::Null],
            "transaction_lines" | "line_values" => vec![Value::Null],
            "refunds" => vec![Value::Null, Value::Null],
            _ => continue,
        };
        for row in table.iter_mut() {
            row.extend(added.iter().cloned());
        }
        if name == "categories" && !table.is_empty() {
            table.extend(seeded_vehicle_categories(table));
            add_dividends(table, english);
            table.extend(seeded_trip_categories(table, english));
            table.sort_by_key(|row| format!("{row:?}"));
        }
    }
    let trip_tables = ["trip_cost_lines", "trip_cost_shares", "trip_costs", "trip_participants", "trip_settlements", "trips"].map(|table| (table, Rows::new()));
    let ubs_tables = [("bank_categories", Rows::new())];
    for (table, added) in [("vehicle_readings", Rows::new()), ("investment_types", default_investment_types())].into_iter().chain(trip_tables).chain(ubs_tables) {
        if !rows.iter().any(|(name, _)| name == table) {
            let at = rows.iter().position(|(name, _)| name.as_str() > table || ["account_movements", "line_values"].contains(&name.as_str())).unwrap_or(rows.len());
            rows.insert(at, (table.to_string(), added));
        }
    }
    with_trips_module(with_budget_module(rows))
}

pub(crate) fn with_trips_module(mut rows: Snapshot) -> Snapshot {
    if let Some((_, settings)) = rows.iter_mut().find(|(name, _)| name == "settings") {
        if !settings.is_empty() && !settings.iter().any(|row| row.first() == Some(&Value::Text("module_trips".into()))) {
            settings.push(vec![Value::Text("module_trips".into()), Value::Text("0".into())]);
            settings.sort_by_key(|row| format!("{row:?}"));
        }
    }
    rows
}

fn seeded_trip_categories(table: &Rows, english: bool) -> Rows {
    let last = table.iter().filter_map(|row| if let Value::Integer(id) = row[0] { Some(id) } else { None }).max().unwrap_or(0);
    let text = |s: &str| Value::Text(s.into());
    let (group, names) = if english {
        ("Trips", ["Transport", "Accommodation", "Food", "Attractions", "Insurance", "Other"])
    } else {
        ("Podróże", ["Transport", "Noclegi", "Jedzenie", "Atrakcje", "Ubezpieczenie", "Inne"])
    };
    let mut seeded = vec![vec![Value::Integer(last + 1), text("expense"), Value::Null, text(group), Value::Null, Value::Integer(-1), Value::Null, text("trip_group"), Value::Integer(0)]];
    for (i, name) in names.iter().enumerate() {
        seeded.push(vec![Value::Integer(last + 2 + i as i64), text("expense"), text("operating"), text(name), Value::Null, Value::Integer(i as i64), Value::Null, text("trip"), Value::Integer(0)]);
    }
    seeded
}

pub(crate) fn add_dividends(table: &mut Rows, english: bool) {
    let text = |s: &str| Value::Text(s.into());
    let lower = |value: &Value| if let Value::Text(s) = value { s.trim().to_lowercase() } else { String::new() };
    let general_income = |row: &Vec<Value>| row[1] == text("income") && row[7] == text("general");
    let sort = |row: &Vec<Value>| if let Value::Integer(order) = row[5] { order } else { 0 };
    if table.iter().any(|row| row[1] == text("income") && ["dywidendy", "dividends"].contains(&lower(&row[3]).as_str())) {
        return;
    }
    let after_interest = table.iter().filter(|row| general_income(row) && ["odsetki", "interest"].contains(&lower(&row[3]).as_str())).map(|row| sort(row) + 1).min();
    let order = after_interest.unwrap_or_else(|| table.iter().filter(|row| general_income(row)).map(|row| sort(row)).max().map_or(0, |max| max + 1));
    for row in table.iter_mut().filter(|row| general_income(row) && sort(row) >= order) {
        row[5] = Value::Integer(sort(row) + 1);
    }
    let last = table.iter().filter_map(|row| if let Value::Integer(id) = row[0] { Some(id) } else { None }).max().unwrap_or(0);
    let name = if english { "Dividends" } else { "Dywidendy" };
    table.push(vec![Value::Integer(last + 1), text("income"), Value::Null, text(name), Value::Null, Value::Integer(order), Value::Null, text("general"), Value::Integer(0)]);
}

fn default_investment_types() -> Rows {
    ["Obligacje", "Akcje", "ETF", "Fundusze", "Inne"]
        .iter()
        .enumerate()
        .map(|(i, name)| vec![Value::Integer(i as i64 + 1), Value::Text(name.to_string()), Value::Integer(i as i64 + 1)])
        .collect()
}

pub(crate) fn with_budget_module(mut rows: Snapshot) -> Snapshot {
    let planned = rows.iter().any(|(name, table)| name == "budgets" && table.iter().any(|row| row.get(4).is_some_and(|v| *v != Value::Integer(0))));
    if let Some((_, settings)) = rows.iter_mut().find(|(name, _)| name == "settings") {
        let value = Value::Text(if planned { "1" } else { "0" }.into());
        match settings.iter_mut().find(|row| row.first() == Some(&Value::Text("module_budget".into()))) {
            Some(row) if planned => row[1] = value,
            Some(_) => {}
            None if planned => {
                settings.push(vec![Value::Text("module_budget".into()), value]);
                settings.sort_by_key(|row| format!("{row:?}"));
            }
            None => {}
        }
    }
    rows
}

fn seeded_vehicle_categories(table: &Rows) -> Rows {
    let last = table.iter().filter_map(|row| if let Value::Integer(id) = row[0] { Some(id) } else { None }).max().unwrap_or(0);
    let text = |s: &str| Value::Text(s.into());
    let mut seeded = vec![vec![Value::Integer(last + 1), text("expense"), Value::Null, text("Pojazdy"), Value::Null, Value::Integer(-1), Value::Null, text("vehicle_group"), Value::Integer(0)]];
    for (i, name) in ["Paliwo", "Ubezpieczenie", "Serwis", "Opony", "Parkingi", "Autostrady"].iter().enumerate() {
        seeded.push(vec![
            Value::Integer(last + 2 + i as i64),
            text("expense"),
            text("operating"),
            text(name),
            Value::Null,
            Value::Integer(i as i64),
            Value::Null,
            text("vehicle"),
            Value::Integer(i64::from(i == 0)),
        ]);
    }
    seeded
}

pub(crate) fn schema(conn: &Connection) -> Schema {
    conn.prepare("SELECT type, name, tbl_name, sql FROM sqlite_master ORDER BY type, name")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get::<_, Option<String>>(3)?.map(|sql| sql.replace(char::from(13), "")))))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap()
}

fn balances(conn: &Connection) -> Vec<[i64; 8]> {
    DATES.iter().map(|date| ACCOUNT_IDS.map(|id| account_balance(conn, id, date).unwrap())).collect()
}

fn worth(conn: &Connection) -> Vec<(i64, bool)> {
    conn.execute_batch("SAVEPOINT worth").unwrap();
    let paired: bool =
        conn.query_row("SELECT EXISTS (SELECT 1 FROM pragma_table_info('assets') WHERE name = 'account_id')", [], |r| r.get(0)).unwrap();
    if !paired {
        conn.execute_batch("ALTER TABLE assets ADD COLUMN account_id INTEGER").unwrap();
    }
    let found = DATES.iter().map(|date| net_worth(conn, date).unwrap()).collect();
    conn.execute_batch("ROLLBACK TO worth; RELEASE worth").unwrap();
    found
}

pub(crate) fn version(conn: &Connection) -> i64 {
    conn.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap()
}

pub(crate) fn foreign_keys_on(conn: &Connection) -> bool {
    foreign_keys_enabled(conn).unwrap()
}

fn account_references(conn: &Connection) -> Vec<(String, String)> {
    let mut found = Vec::new();
    for table in tables(conn) {
        let columns = texts(conn, &format!("SELECT \"from\" FROM pragma_foreign_key_list('{table}') WHERE \"table\" = 'accounts' ORDER BY \"from\""));
        found.extend(columns.into_iter().map(|column| (table.clone(), column)));
    }
    found
}

fn changed_rebuild(from: &str, to: &str) -> String {
    let changed = MIGRATIONS[10].replace(from, to);
    assert_ne!(changed, MIGRATIONS[10]);
    changed
}

fn with_rebuild(sql: &str) -> Vec<&str> {
    let mut list = MIGRATIONS[..10].to_vec();
    list.push(sql);
    list
}

fn assert_rolled_back(conn: &Connection, old_schema: &Schema, old_rows: &Snapshot) {
    assert!(conn.is_autocommit());
    assert_eq!(version(conn), 10);
    assert_eq!(schema(conn), *old_schema);
    assert_eq!(snapshot(conn), *old_rows);
}

fn files(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir).unwrap().map(|f| f.unwrap().path()).collect()
}

#[test]
fn upgrading_from_version_ten_keeps_everything_and_allows_credit_cards() {
    let dir = temp_dir("upgrade");
    let path = dir.join("budget.db");
    let backups = dir.join("backups");
    let (old_schema, old_rows, old_balances, old_worth, references) = {
        let conn = version_ten(&path);
        assert_eq!(version(&conn), 10);
        assert!(rows(&conn, "PRAGMA foreign_key_check").is_empty());
        (schema(&conn), snapshot(&conn), balances(&conn), worth(&conn), account_references(&conn))
    };
    for (name, found) in &old_rows {
        assert!(!found.is_empty(), "{name}");
    }
    assert_eq!(*old_balances.last().unwrap(), FINAL_BALANCES);
    let expected_references = [
        ("account_valuations", "account_id"),
        ("assets", "sale_account_id"),
        ("goals", "account_id"),
        ("import_profiles", "account_id"),
        ("import_rules", "account_id"),
        ("refund_payouts", "account_id"),
        ("transaction_lines", "to_account_id"),
        ("transactions", "account_id"),
        ("transactions", "to_account_id"),
    ];
    assert_eq!(references, expected_references.map(|(table, column)| (table.to_string(), column.to_string())));

    let conn = open_profile(&path, Some(&backups)).unwrap();
    assert_eq!(version(&conn), schema_version());
    assert!(schema_version() >= 11);
    assert!(foreign_keys_on(&conn));
    assert!(conn.is_autocommit());
    assert!(rows(&conn, "PRAGMA foreign_key_check").is_empty());
    assert_eq!(rows(&conn, "PRAGMA integrity_check"), vec![vec![Value::Text("ok".into())]]);
    assert_eq!(snapshot(&conn), upgraded(&old_rows));
    assert_eq!(balances(&conn), old_balances);
    assert_eq!(worth(&conn), old_worth);
    let kept_references: Vec<_> = references.into_iter().filter(|(table, _)| table != DROPPED_TABLE).collect();
    let mut new_references = kept_references.clone();
    new_references.extend(["assets", "bank_accounts", "import_rows"].map(|table| (table.to_string(), "account_id".to_string())));
    new_references.sort();
    assert_eq!(account_references(&conn), new_references);
    for (table, column) in &kept_references {
        let used: i64 = conn.query_row(&format!("SELECT COUNT(*) FROM {table} WHERE {column} IS NOT NULL"), [], |r| r.get(0)).unwrap();
        assert!(used > 0, "{table}.{column}");
    }

    let mut expected_schema: Schema =
        old_schema.into_iter().filter(|(_, _, table, _)| table != DROPPED_TABLE && !VEHICLE_TABLES.contains(&table.as_str())).collect();
    for (kind, name, _, sql) in expected_schema.iter_mut() {
        if kind == "table" && name == "accounts" {
            let text = sql.as_ref().unwrap();
            *sql = Some(text.replace("CREATE TABLE accounts", "CREATE TABLE \"accounts\"").replace("('current', ", "('current', 'credit_card', "));
        }
        if kind == "table" && name == "transactions" {
            let text = sql.as_ref().unwrap();
            *sql = Some(text.replace("CREATE TABLE transactions", "CREATE TABLE \"transactions\"").replace("CHECK (amount > 0)", "CHECK (kind <> 'transfer' OR amount > 0)"));
        }
        if kind == "table" && name == "transaction_lines" {
            let text = sql.as_ref().unwrap();
            *sql = Some(text.replace("CREATE TABLE transaction_lines", "CREATE TABLE \"transaction_lines\"").replace(" CHECK (amount > 0)", ""));
        }
        if kind == "view" && name == "line_values" {
            let text = sql.as_ref().unwrap();
            *sql = Some(text.replace("l.amount > COALESCE(r.refunded, 0)", "l.amount <> COALESCE(r.refunded, 0)"));
        }
    }
    let (vehicle_schema, current_schema): (Schema, Schema) = schema(&conn).into_iter().partition(|(_, _, table, _)| VEHICLE_TABLES.contains(&table.as_str()));
    let fresh = Connection::open_in_memory().unwrap();
    migrate(&fresh).unwrap();
    let fresh_valuations = schema(&fresh).into_iter().find(|(kind, name, _, _)| kind == "table" && name == "asset_valuations").unwrap();
    for entry in expected_schema.iter_mut().filter(|(kind, name, _, _)| kind == "table" && name == "asset_valuations") {
        *entry = fresh_valuations.clone();
    }
    let fresh_schema = schema(&fresh);
    for entry in expected_schema.iter_mut() {
        if entry.0 == "table" && ["transaction_lines", "refunds"].contains(&entry.1.as_str()) {
            let text = entry.3.as_ref().unwrap();
            let column = if entry.1 == "refunds" {
                "trip_settlement_id INTEGER REFERENCES trip_settlements(id) ON DELETE CASCADE, excess_transaction_id INTEGER REFERENCES transactions(id) ON DELETE SET NULL"
            } else { "trip_id INTEGER REFERENCES trips(id) ON DELETE SET NULL" };
            entry.3 = Some(format!("{}\n, {column})", text.strip_suffix("\n)").unwrap()));
        }
        if entry.0 == "view" && entry.1 == "line_values" {
            *entry = fresh_schema.iter().find(|(kind, name, _, _)| kind == "view" && name == "line_values").unwrap().clone();
        }
    }
    let later_indexes = ["transaction_lines_trip", "idx_lines_to_account", "idx_refunds_excess", "idx_refunds_trip_settlement"];
    expected_schema.extend(fresh_schema.iter().filter(|(_, name, table, _)| table.starts_with("trip") || table == "bank_categories" || later_indexes.contains(&name.as_str())).cloned());
    expected_schema.sort_by(|a, b| (&a.0, &a.1).cmp(&(&b.0, &b.1)));
    let fresh_vehicle_schema: Schema = schema(&fresh).into_iter().filter(|(_, _, table, _)| VEHICLE_TABLES.contains(&table.as_str())).collect();
    assert_eq!(vehicle_schema, fresh_vehicle_schema);
    let (added, kept): (Schema, Schema) =
        current_schema.into_iter().partition(|(_, _, table, _)| NEW_TABLES.contains(&table.as_str()) || table == "sqlite_sequence");
    assert_eq!(kept, expected_schema);
    let added: Vec<(&str, &str)> = added.iter().filter(|(_, _, _, sql)| sql.is_some()).map(|(_, name, table, _)| (name.as_str(), table.as_str())).collect();
    let expected_added = [
        ("idx_import_rows_account", "import_rows"),
        ("idx_import_rows_batch", "import_rows"),
        ("idx_import_rows_key", "import_rows"),
        ("idx_import_rows_refund", "import_rows"),
        ("idx_import_rows_transaction", "import_rows"),
        ("bank_accounts", "bank_accounts"),
        ("import_batches", "import_batches"),
        ("import_rows", "import_rows"),
        ("sqlite_sequence", "sqlite_sequence"),
    ];
    assert_eq!(added, expected_added);

    let names = files(&backups);
    assert_eq!(names.len(), 1);
    assert!(names[0].to_string_lossy().ends_with("-before-0011.db"), "{}", names[0].display());
    let copy = Connection::open(&names[0]).unwrap();
    assert_eq!(version(&copy), 10);
    assert_eq!(snapshot(&copy), old_rows);
    drop(copy);

    let add = |name: &str, kind: &str, direction: Option<&str>, currency: &str| {
        conn.execute(
            "INSERT INTO accounts (name, type, loan_direction, currency, opening_date) VALUES (?1, ?2, ?3, ?4, '2026-01-01')",
            params![name, kind, direction, currency],
        )
    };
    let failure = |result: rusqlite::Result<usize>| result.unwrap_err().sqlite_extended_error_code().unwrap();
    add("Card", "credit_card", None, "PLN").unwrap();
    assert_eq!(conn.last_insert_rowid(), 41);
    assert_eq!(failure(add("Other", "unknown", None, "PLN")), ffi::SQLITE_CONSTRAINT_CHECK);
    assert_eq!(failure(add("Other", "loan", Some("unknown"), "PLN")), ffi::SQLITE_CONSTRAINT_CHECK);
    assert_eq!(failure(add("Main", "current", None, "PLN")), ffi::SQLITE_CONSTRAINT_UNIQUE);
    assert_eq!(failure(add("Other", "current", None, "QQQ")), ffi::SQLITE_CONSTRAINT_FOREIGNKEY);
    assert_eq!(failure(conn.execute("DELETE FROM accounts WHERE id = 7", [])), ffi::SQLITE_CONSTRAINT_FOREIGNKEY);
    drop(conn);

    open_profile(&path, Some(&backups)).unwrap();
    assert_eq!(files(&backups).len(), 1);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_profile_with_accounts_but_no_transactions_is_backed_up_before_a_migration() {
    let dir = temp_dir("accounts-only");
    let backups = dir.join("backups");
    let conn = open(&dir.join("budget.db")).unwrap();
    let pending = schema_version() - 1;
    conn.pragma_update(None, "user_version", pending).unwrap();
    assert_eq!(backup_before_migration(&conn, &backups).unwrap(), None);
    assert!(!backups.exists());

    conn.execute("INSERT INTO accounts (name, type, currency, opening_date) VALUES ('Main', 'current', 'PLN', '2026-01-01')", []).unwrap();
    let count: i64 = conn.query_row("SELECT COUNT(*) FROM transactions", [], |r| r.get(0)).unwrap();
    assert_eq!(count, 0);
    let backup = backup_before_migration(&conn, &backups).unwrap().unwrap();
    assert!(backup.to_string_lossy().ends_with(&format!("-before-{:04}.db", pending + 1)), "{}", backup.display());
    assert_eq!(files(&backups), [backup]);
    drop(conn);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_failed_rebuild_leaves_version_ten_and_restores_the_foreign_keys_setting() {
    let dir = temp_dir("failure");
    let conn = version_ten(&dir.join("budget.db"));
    let (old_schema, old_rows) = (schema(&conn), snapshot(&conn));
    let backup = backup_before_migration(&conn, &dir.join("backups")).unwrap().unwrap();
    let backup_bytes = std::fs::read(&backup).unwrap();
    let failures = [
        (changed_rebuild("DROP TABLE accounts;", "INSERT INTO missing VALUES (1); DROP TABLE accounts;"), "missing"),
        (changed_rebuild("DROP TABLE accounts;", "DROP TABLE accounts; INSERT INTO missing VALUES (1);"), "missing"),
        (format!("{} INSERT INTO missing VALUES (1);", MIGRATIONS[10]), "missing"),
        (changed_rebuild("FROM accounts ORDER BY id", "FROM accounts WHERE id <> 7 ORDER BY id"), "foreign_key_check: import_rules -> accounts"),
        (changed_rebuild("DROP TABLE import_profiles;", "DROP TABLE import_profiles; INSERT INTO missing VALUES (1);"), "missing"),
        (changed_rebuild("CREATE TABLE bank_accounts", "INSERT INTO missing VALUES (1); CREATE TABLE bank_accounts"), "missing"),
        (changed_rebuild("CREATE TABLE import_rows", "INSERT INTO import_batches (bank, files) VALUES ('other', '[]'); CREATE TABLE import_rows"), "CHECK constraint failed"),
        (changed_rebuild("ON import_rows(refund_id)", "ON import_rows(missing)"), "missing"),
        (format!("{} INSERT INTO bank_accounts VALUES ('1', 999);", MIGRATIONS[10]), "foreign_key_check: bank_accounts -> accounts"),
    ];
    for enabled in [true, false] {
        set_foreign_keys(&conn, enabled).unwrap();
        for (sql, message) in &failures {
            let error = run_migrations(&conn, &with_rebuild(sql)).unwrap_err();
            assert!(error.to_string().contains(message), "{error}");
            assert_eq!(foreign_keys_on(&conn), enabled);
            assert_rolled_back(&conn, &old_schema, &old_rows);
        }
    }
    assert_eq!(std::fs::read(&backup).unwrap(), backup_bytes);
    migrate(&conn).unwrap();
    assert!(!foreign_keys_on(&conn));
    assert_eq!(version(&conn), schema_version());
    assert_eq!(snapshot(&conn), upgraded(&old_rows));
    drop(conn);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn the_bank_tables_check_their_values_and_references() {
    let dir = temp_dir("bank-tables");
    let path = dir.join("budget.db");
    drop(version_ten(&path));
    let conn = open_profile(&path, None).unwrap();
    let failure = |sql: &str| conn.execute(sql, []).unwrap_err().sqlite_extended_error_code().unwrap();
    let run = |sql: &str| conn.execute(sql, []).unwrap();

    run("INSERT INTO bank_accounts VALUES ('1', 7)");
    run("INSERT INTO bank_accounts VALUES ('2', NULL), ('3', NULL)");
    assert_eq!(failure("INSERT INTO bank_accounts VALUES ('1', NULL)"), ffi::SQLITE_CONSTRAINT_PRIMARYKEY);
    assert_eq!(failure("INSERT INTO bank_accounts VALUES (NULL, NULL)"), ffi::SQLITE_CONSTRAINT_NOTNULL);
    assert_eq!(failure("INSERT INTO bank_accounts VALUES ('4', 7)"), ffi::SQLITE_CONSTRAINT_UNIQUE);
    assert_eq!(failure("INSERT INTO bank_accounts VALUES ('4', 999)"), ffi::SQLITE_CONSTRAINT_FOREIGNKEY);

    assert_eq!(failure("INSERT INTO import_batches (bank, files) VALUES ('other', '[]')"), ffi::SQLITE_CONSTRAINT_CHECK);
    run("INSERT INTO import_batches (bank, files) VALUES ('erste', '[]')");
    run("DELETE FROM import_batches");
    run("INSERT INTO import_batches (bank, files) VALUES ('alior', '[]')");
    assert_eq!(rows(&conn, "SELECT id FROM import_batches"), vec![vec![Value::Integer(2)]]);

    let row = |batch: i64, bank: &str, account: i64, status: &str, transaction: &str, refund: &str| {
        format!(
            "INSERT INTO import_rows (batch_id, bank, account_id, account_number, row_key, booking_date, transaction_date, amount, currency, raw, status, transaction_id, refund_id)
             VALUES ({batch}, '{bank}', {account}, '1', 'key', '2026-02-01', '2026-02-01', -100, 'PLN', '[]', '{status}', {transaction}, {refund})"
        )
    };
    assert_eq!(failure(&row(2, "other", 40, "created", "NULL", "NULL")), ffi::SQLITE_CONSTRAINT_CHECK);
    assert_eq!(failure(&row(2, "alior", 40, "other", "NULL", "NULL")), ffi::SQLITE_CONSTRAINT_CHECK);
    assert_eq!(failure(&row(1, "alior", 40, "created", "NULL", "NULL")), ffi::SQLITE_CONSTRAINT_FOREIGNKEY);
    assert_eq!(failure(&row(2, "alior", 999, "created", "NULL", "NULL")), ffi::SQLITE_CONSTRAINT_FOREIGNKEY);
    let valid = row(2, "alior", 40, "created", "3", "NULL");
    assert_eq!(failure(&valid.replace("40, '1', 'key'", "40, NULL, 'key'")), ffi::SQLITE_CONSTRAINT_NOTNULL);
    assert_eq!(failure(&valid.replace("account_number, ", "").replace("40, '1', 'key'", "40, 'key'")), ffi::SQLITE_CONSTRAINT_NOTNULL);
    assert_eq!(failure(&valid.replace("status, ", "counted, status, ").replace("'created'", "2, 'created'")), ffi::SQLITE_CONSTRAINT_CHECK);
    run(&valid);
    assert_eq!(rows(&conn, "SELECT account_number, counted FROM import_rows"), vec![vec![Value::Text("1".into()), Value::Integer(1)]]);
    let indexed = |index: &str| texts(&conn, &format!("SELECT name FROM pragma_index_info('{index}') ORDER BY seqno"));
    assert_eq!(indexed("idx_import_rows_key"), ["account_number", "row_key"]);
    assert_eq!(indexed("idx_import_rows_account"), ["account_id"]);
    run(&row(2, "alior", 40, "refund", "NULL", "1"));
    run(&row(2, "alior", 40, "skipped", "NULL", "NULL"));
    run(&row(2, "alior", 40, "linked", "NULL", "NULL"));
    conn.execute_batch("DELETE FROM transaction_tags WHERE transaction_id = 3; DELETE FROM transactions WHERE id = 3; DELETE FROM refunds WHERE id = 1;").unwrap();
    let links = rows(&conn, "SELECT status, transaction_id, refund_id FROM import_rows ORDER BY id");
    let cleared = |status: &str| vec![Value::Text(status.into()), Value::Null, Value::Null];
    assert_eq!(links, ["created", "refund", "skipped", "linked"].map(cleared));
    assert_eq!(failure("DELETE FROM import_batches"), ffi::SQLITE_CONSTRAINT_FOREIGNKEY);

    run("DELETE FROM import_rules");
    run("DELETE FROM accounts WHERE id = 7");
    assert_eq!(rows(&conn, "SELECT number FROM bank_accounts ORDER BY number"), ["2", "3"].map(|number| vec![Value::Text(number.into())]));
    drop(conn);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_failed_commit_is_rolled_back_and_foreign_keys_are_on_again() {
    let dir = temp_dir("commit");
    let path = dir.join("budget.db");
    let conn = version_ten(&path);
    conn.execute_batch("PRAGMA journal_mode = DELETE;").unwrap();
    conn.busy_timeout(std::time::Duration::ZERO).unwrap();
    let (old_schema, old_rows) = (schema(&conn), snapshot(&conn));
    let reader = Connection::open(&path).unwrap();
    reader.execute_batch("BEGIN; SELECT COUNT(*) FROM accounts;").unwrap();

    without_foreign_keys(&conn, || conn.execute_batch(&format!("BEGIN; {} PRAGMA user_version = 11; ROLLBACK;", MIGRATIONS[10]))).unwrap();
    let error = run_migrations(&conn, &MIGRATIONS[..11]).unwrap_err();
    assert_eq!(error.sqlite_error_code(), Some(rusqlite::ErrorCode::DatabaseBusy));
    assert!(foreign_keys_on(&conn));
    assert_rolled_back(&conn, &old_schema, &old_rows);

    reader.execute_batch("COMMIT;").unwrap();
    run_migrations(&conn, &MIGRATIONS[..11]).unwrap();
    assert_eq!(version(&conn), 11);
    assert!(foreign_keys_on(&conn));
    drop((conn, reader));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_foreign_keys_setting_that_does_not_change_is_an_error() {
    let conn = version_ten(Path::new(":memory:"));
    let (old_schema, old_rows) = (schema(&conn), snapshot(&conn));
    conn.execute_batch("BEGIN;").unwrap();
    let error = migrate(&conn).unwrap_err();
    assert!(error.to_string().contains("foreign_keys could not be set to 0"), "{error}");
    conn.execute_batch("ROLLBACK;").unwrap();
    assert!(foreign_keys_on(&conn));
    assert_rolled_back(&conn, &old_schema, &old_rows);

    let error = without_foreign_keys(&conn, || conn.execute_batch("BEGIN;")).unwrap_err();
    assert!(error.to_string().contains("foreign_keys could not be set to 1"), "{error}");
}

#[test]
fn a_rebuild_that_fails_on_open_names_the_backup_and_can_be_retried() {
    let dir = temp_dir("open");
    let path = dir.join("budget.db");
    let backups = dir.join("backups");
    let (old_schema, old_rows) = {
        let conn = version_ten(&path);
        conn.execute_batch("CREATE TABLE accounts_new (id INTEGER); INSERT INTO accounts_new VALUES (1);").unwrap();
        (schema(&conn), snapshot(&conn))
    };
    let error = open_profile(&path, Some(&backups)).err().unwrap();
    let names = files(&backups);
    assert_eq!(names.len(), 1);
    assert!(error.starts_with(&format!("migration_failed|{}|", names[0].to_string_lossy())), "{error}");
    assert!(error.contains("accounts_new"), "{error}");
    assert!(open(&path).is_err());
    let conn = connect(&path).unwrap();
    assert_rolled_back(&conn, &old_schema, &old_rows);
    conn.execute_batch("DROP TABLE accounts_new;").unwrap();
    drop(conn);
    let conn = open_profile(&path, None).unwrap();
    assert_eq!(version(&conn), schema_version());
    assert!(foreign_keys_on(&conn));
    drop(conn);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn old_foreign_key_violations_stay_and_do_not_block_the_upgrade() {
    let dir = temp_dir("old-violations");
    let path = dir.join("budget.db");
    let (old_rows, old_violations) = {
        let conn = version_ten(&path);
        set_foreign_keys(&conn, false).unwrap();
        conn.execute_batch(
            "INSERT INTO goals (id, name, target_amount, account_id) VALUES (9, 'Lost', 1, 999);
             UPDATE accounts SET currency = 'QQQ' WHERE id = 7;
             CREATE TABLE labels (code TEXT PRIMARY KEY, account_id INTEGER REFERENCES accounts(id)) WITHOUT ROWID;
             INSERT INTO labels VALUES ('a', 999), ('b', 999);",
        )
        .unwrap();
        (snapshot(&conn), sorted_rows(&conn, "PRAGMA foreign_key_check"))
    };
    assert_eq!(old_violations.len(), 4);
    let conn = open_profile(&path, None).unwrap();
    assert_eq!(version(&conn), schema_version());
    assert!(foreign_keys_on(&conn));
    assert_eq!(sorted_rows(&conn, "PRAGMA foreign_key_check"), old_violations);
    assert_eq!(snapshot(&conn), upgraded(&old_rows));
    drop(conn);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_new_foreign_key_violation_is_found_next_to_old_ones() {
    let dir = temp_dir("new-violation");
    let conn = version_ten(&dir.join("budget.db"));
    set_foreign_keys(&conn, false).unwrap();
    conn.execute_batch(
        "INSERT INTO goals (id, name, target_amount, account_id) VALUES (9, 'Lost', 1, 999);
         CREATE TABLE labels (code TEXT PRIMARY KEY, account_id INTEGER REFERENCES accounts(id)) WITHOUT ROWID;
         INSERT INTO labels VALUES ('a', 999);",
    )
    .unwrap();
    set_foreign_keys(&conn, true).unwrap();
    let (old_schema, old_rows) = (schema(&conn), snapshot(&conn));
    let backup = backup_before_migration(&conn, &dir.join("backups")).unwrap().unwrap();
    let backup_bytes = std::fs::read(&backup).unwrap();
    let failures = [
        ("DELETE FROM goals WHERE id = 9; INSERT INTO goals (id, name, target_amount, account_id) VALUES (10, 'New', 1, 999);", "goals"),
        ("INSERT INTO labels VALUES ('b', 999);", "labels"),
    ];
    for (change, table) in failures {
        let error = run_migrations(&conn, &with_rebuild(&format!("{} {change}", MIGRATIONS[10]))).unwrap_err();
        assert!(error.to_string().contains(&format!("foreign_key_check: {table} -> accounts")), "{error}");
        assert!(foreign_keys_on(&conn));
        assert_rolled_back(&conn, &old_schema, &old_rows);
    }
    assert_eq!(std::fs::read(&backup).unwrap(), backup_bytes);
    drop(conn);
    std::fs::remove_dir_all(dir).unwrap();
}

pub(crate) fn version_two(path: &Path) -> Connection {
    let conn = connect(path).unwrap();
    run_migrations(&conn, &MIGRATIONS[..2]).unwrap();
    seed_defaults(&conn).unwrap();
    conn.execute_batch(
        "INSERT INTO exchange_rates (currency, date, rate) VALUES ('EUR', '2026-01-01', 4.0);
         INSERT INTO categories (id, kind, expense_class, name) VALUES (1, 'expense', 'operating', 'Food'), (2, 'income', NULL, 'Salary');
         INSERT INTO accounts (id, name, type, loan_direction, currency, opening_balance, opening_date, sort_order, archived_at) VALUES
            (1, 'Main', 'current', NULL, 'PLN', 500000, '2026-01-01', 3, NULL), (2, 'Euro', 'cash', NULL, 'EUR', 1000, '2026-01-01', 1, NULL),
            (3, 'Savings', 'savings', NULL, 'PLN', 0, '2026-01-01', 2, '2026-06-01 08:00:00'), (4, 'Debt', 'loan', 'borrowed', 'PLN', -20000, '2026-01-01', 4, NULL);
         INSERT INTO recurring_rules (id, template, frequency, day, start_date, last_generated) VALUES
            (1, '{\"kind\":\"expense\",\"date\":\"2026-02-08\",\"description\":\"Box\",\"account_id\":1,\"to_account_id\":null,\"amount\":3000,\"amount_to\":null,\"lines\":[{\"amount\":3000,\"category_id\":1,\"asset_id\":null,\"increases_asset_value\":false}]}', 'monthly', 8, '2026-02-08', '2026-02-08');
         INSERT INTO transactions (id, kind, date, description, account_id, to_account_id, amount, amount_to, rate_to_base, recurring_id) VALUES
            (1, 'income', '2026-01-10', 'Pay', 1, NULL, 400000, NULL, 1.0, NULL), (2, 'expense', '2026-01-12', 'Split', 1, NULL, 12000, NULL, 1.0, NULL),
            (3, 'transfer', '2026-01-20', '', 1, 2, 40000, 10000, 1.0, NULL), (4, 'expense', '2026-01-25', 'Abroad', 2, NULL, 250, NULL, 4.0, NULL),
            (5, 'expense', '2026-02-08', 'Box', 1, NULL, 3000, NULL, 1.0, 1);
         INSERT INTO transaction_lines (transaction_id, amount, category_id, to_account_id) VALUES
            (1, 400000, 2, NULL), (2, 7000, 1, NULL), (2, 5000, NULL, 3), (4, 250, 1, NULL), (5, 3000, 1, NULL);
         INSERT INTO recurring_occurrences (rule_id, date, status, transaction_id) VALUES (1, '2026-02-08', 'created', 5);
         INSERT INTO budgets (month, category_id, planned) VALUES ('2026-01', 1, 9000);",
    )
    .unwrap();
    conn
}

fn version_two_rows(conn: &Connection, columns: &[(String, String)]) -> Snapshot {
    let has_scope = !texts(conn, "SELECT name FROM pragma_table_info('categories') WHERE name = 'scope'").is_empty();
    columns
        .iter()
        .map(|(name, list)| {
            let general = if name == "categories" && has_scope { " WHERE scope = 'general'" } else { "" };
            (name.clone(), sorted_rows(conn, &format!("SELECT {list} FROM {name}{general}")))
        })
        .collect()
}

#[test]
fn a_version_two_profile_upgrades_to_the_latest_version_with_its_data() {
    let dir = temp_dir("version-two");
    let path = dir.join("budget.db");
    let backups = dir.join("backups");
    let final_balances = |conn: &Connection| [1, 2, 3, 4].map(|id| account_balance(conn, id, END).unwrap());
    let (columns, old_rows) = {
        let conn = version_two(&path);
        assert_eq!(version(&conn), 2);
        assert!(rows(&conn, &format!("SELECT * FROM {DROPPED_TABLE}")).is_empty());
        let columns: Vec<(String, String)> = tables_and_views(&conn)
            .into_iter()
            .filter(|name| name != DROPPED_TABLE)
            .map(|name| (name.clone(), texts(&conn, &format!("SELECT '\"' || name || '\"' FROM pragma_table_info('{name}')")).join(", ")))
            .collect();
        assert_eq!(final_balances(&conn), [845000, 10750, 5000, -20000]);
        let old_rows = version_two_rows(&conn, &columns);
        (columns, old_rows)
    };
    let conn = open_profile(&path, Some(&backups)).unwrap();
    assert_eq!(version(&conn), schema_version());
    assert!(foreign_keys_on(&conn));
    assert!(rows(&conn, "PRAGMA foreign_key_check").is_empty());
    let dividends = texts(&conn, "SELECT name || ' ' || sort_order FROM categories WHERE kind = 'income' ORDER BY sort_order");
    assert_eq!(dividends, ["Salary 0", "Dywidendy 1"]);
    conn.execute("DELETE FROM categories WHERE name = 'Dywidendy'", []).unwrap();
    assert_eq!(version_two_rows(&conn, &columns), with_budget_module(old_rows.clone()));
    assert_eq!(final_balances(&conn), [845000, 10750, 5000, -20000]);
    assert_eq!(net_worth(&conn, "2026-12-31").unwrap(), (845000 + 43000 + 5000 - 20000, false));
    let names = files(&backups);
    assert_eq!(names.len(), 1);
    assert!(names[0].to_string_lossy().ends_with("-before-0003.db"), "{}", names[0].display());
    let copy = Connection::open(&names[0]).unwrap();
    assert_eq!(version(&copy), 2);
    assert_eq!(version_two_rows(&copy, &columns), old_rows);
    drop((conn, copy));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_version_two_upgrade_that_fails_at_the_rebuild_goes_on_from_version_ten() {
    let dir = temp_dir("version-two-failure");
    let path = dir.join("budget.db");
    let backups = dir.join("backups");
    let (columns, old_schema, old_rows) = {
        let conn = version_two(&path);
        conn.execute_batch("CREATE TABLE accounts_new (id INTEGER); INSERT INTO accounts_new VALUES (1);").unwrap();
        let columns: Vec<(String, String)> = tables_and_views(&conn)
            .into_iter()
            .filter(|name| name != "accounts_new")
            .map(|name| (name.clone(), texts(&conn, &format!("SELECT '\"' || name || '\"' FROM pragma_table_info('{name}')")).join(", ")))
            .collect();
        (columns, schema(&conn), snapshot(&conn))
    };
    let (ten_schema, ten_rows, old_data) = {
        let reference = dir.join("reference.db");
        std::fs::copy(&path, &reference).unwrap();
        let conn = connect(&reference).unwrap();
        assert_eq!(snapshot(&conn), old_rows);
        let old_data = version_two_rows(&conn, &columns);
        run_migrations(&conn, &MIGRATIONS[..10]).unwrap();
        (schema(&conn), snapshot(&conn), old_data)
    };

    let error = open_profile(&path, Some(&backups)).err().unwrap();
    let names = files(&backups);
    assert_eq!(names.len(), 1);
    let first = &names[0];
    assert!(first.to_string_lossy().ends_with("-before-0003.db"), "{}", first.display());
    assert!(error.starts_with(&format!("migration_failed|{}|", first.to_string_lossy())), "{error}");
    assert!(error.contains("accounts_new"), "{error}");
    let first_bytes = std::fs::read(first).unwrap();
    let copy = Connection::open(first).unwrap();
    assert_eq!(version(&copy), 2);
    assert_eq!(schema(&copy), old_schema);
    assert_eq!(snapshot(&copy), old_rows);
    drop(copy);

    let conn = connect(&path).unwrap();
    assert!(foreign_keys_on(&conn));
    assert_rolled_back(&conn, &ten_schema, &ten_rows);
    assert_eq!(version_two_rows(&conn, &columns), old_data);
    conn.execute_batch("DROP TABLE accounts_new;").unwrap();
    let (fixed_schema, fixed_rows) = (schema(&conn), snapshot(&conn));
    drop(conn);

    let conn = open_profile(&path, Some(&backups)).unwrap();
    assert_eq!(version(&conn), schema_version());
    assert!(foreign_keys_on(&conn));
    assert!(conn.is_autocommit());
    assert!(rows(&conn, "PRAGMA foreign_key_check").is_empty());
    assert_eq!(snapshot(&conn), upgraded(&fixed_rows));
    let names = files(&backups);
    assert_eq!(names.len(), 2);
    let second = names.iter().find(|name| *name != first).unwrap();
    assert!(second.to_string_lossy().ends_with("-before-0011.db"), "{}", second.display());
    let copy = Connection::open(second).unwrap();
    assert_eq!(version(&copy), 10);
    assert_eq!(schema(&copy), fixed_schema);
    assert_eq!(snapshot(&copy), fixed_rows);
    assert_eq!(std::fs::read(first).unwrap(), first_bytes);
    drop((conn, copy));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn foreign_keys_are_off_only_during_the_rebuild() {
    let conn = version_two(Path::new(":memory:"));
    conn.execute_batch("CREATE TABLE seen (migration INTEGER, enabled INTEGER);").unwrap();
    let mut scripts: Vec<String> = MIGRATIONS.iter().map(|sql| sql.to_string()).collect();
    scripts.push(String::new());
    for (index, script) in scripts.iter_mut().enumerate() {
        script.push_str(&format!("\nINSERT INTO seen SELECT {}, foreign_keys FROM pragma_foreign_keys;", index + 1));
    }
    let list: Vec<&str> = scripts.iter().map(String::as_str).collect();
    run_migrations(&conn, &list).unwrap();
    let seen: Vec<(i64, bool)> = conn
        .prepare("SELECT migration, enabled FROM seen ORDER BY migration")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    let expected: Vec<(i64, bool)> = (3..=list.len() as i64).map(|number| (number, !REBUILD_MIGRATION_VERSIONS.contains(&(number as usize)))).collect();
    assert_eq!(seen, expected);
    assert!(foreign_keys_on(&conn));
}

#[test]
fn the_signed_amounts_migration_keeps_every_row_and_allows_negative_income_and_expense() {
    let dir = temp_dir("signed-amounts");
    let path = dir.join("budget.db");
    let backups = dir.join("backups");
    let (old_rows, old_balances, old_worth) = {
        let conn = version_ten(&path);
        run_migrations(&conn, &MIGRATIONS[..12]).unwrap();
        assert_eq!(version(&conn), 12);
        (snapshot(&conn), balances(&conn), worth(&conn))
    };
    let conn = open_profile(&path, Some(&backups)).unwrap();
    assert_eq!(version(&conn), schema_version());
    assert!(foreign_keys_on(&conn));
    assert!(rows(&conn, "PRAGMA foreign_key_check").is_empty());
    assert_eq!(rows(&conn, "PRAGMA integrity_check"), vec![vec![Value::Text("ok".into())]]);
    assert_eq!(snapshot(&conn), with_vehicle_columns(old_rows));
    assert_eq!((balances(&conn), worth(&conn)), (old_balances.clone(), old_worth));
    let names = files(&backups);
    assert_eq!(names.len(), 1);
    assert!(names[0].to_string_lossy().ends_with("-before-0013.db"), "{}", names[0].display());

    let food = category(&conn, "Jedzenie");
    conn.execute_batch(&format!(
        "INSERT INTO transactions (id, kind, date, account_id, amount, rate_to_base) VALUES (50, 'expense', '2026-05-10', 1, -2500, 1.0), (51, 'income', '2026-05-11', 1, 0, 1.0);
         INSERT INTO transaction_lines (transaction_id, amount, category_id) VALUES (50, -2500, {food}), (51, 0, {food});"
    ))
    .unwrap();
    assert_eq!(balances(&conn).last().unwrap()[0], old_balances.last().unwrap()[0] + 2500);
    let refused = conn.execute(
        "INSERT INTO transactions (kind, date, account_id, to_account_id, amount, amount_to, rate_to_base) VALUES ('transfer', '2026-05-12', 1, 3, -100, -100, 1.0)",
        [],
    );
    assert_eq!(refused.unwrap_err().sqlite_extended_error_code(), Some(ffi::SQLITE_CONSTRAINT_CHECK));
    drop(conn);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn the_vehicles_migration_copies_reminders_clears_broken_repeats_and_checks_new_rows() {
    let dir = temp_dir("vehicles");
    let path = dir.join("budget.db");
    {
        let conn = connect(&path).unwrap();
        run_migrations(&conn, &MIGRATIONS[..13]).unwrap();
        conn.execute_batch(
            "INSERT OR IGNORE INTO currencies (code, name, is_base) VALUES ('PLN', 'zloty', 1);
             INSERT INTO assets (id, kind, role, name, currency) VALUES (1, 'vehicle', 'vehicle', 'Car A', 'PLN');
             INSERT INTO categories (id, kind, expense_class, name) VALUES (1, 'expense', 'operating', 'Fuel'), (2, 'expense', 'operating', 'Diesel');
             INSERT INTO vehicle_reminders (id, asset_id, kind, title, due_date, due_odometer_km, repeat_months, repeat_km, done_at) VALUES
                (1, 1, 'insurance', 'Policy', '2027-01-31', NULL, 12, NULL, NULL),
                (2, 1, 'oil_service', 'Oil', NULL, 15000, NULL, 15000, '2026-05-01'),
                (3, 1, 'inspection', 'Inspection', NULL, 20000, 12, 0, NULL),
                (4, 1, 'tyres', 'Tyres', '2026-10-01', NULL, 0, 5000, NULL),
                (5, 1, 'other', 'Both', '2026-11-01', 30000, 240, 10000, NULL),
                (6, 1, 'other', 'Below zero', NULL, -5, NULL, NULL, NULL);",
        )
        .unwrap();
    }
    let conn = open_profile(&path, None).unwrap();
    assert_eq!(version(&conn), schema_version());
    assert!(foreign_keys_on(&conn));
    assert!(rows(&conn, "PRAGMA foreign_key_check").is_empty());
    let int = Value::Integer;
    let text = |s: &str| Value::Text(s.into());
    let empty = text("");
    assert_eq!(
        rows(&conn, "SELECT id, asset_id, kind, title, due_date, due_odometer_km, repeat_months, repeat_km, done_at, done_odometer_km, previous_id, notes FROM vehicle_reminders ORDER BY id"),
        vec![
            vec![int(1), int(1), text("insurance"), text("Policy"), text("2027-01-31"), Value::Null, int(12), Value::Null, Value::Null, Value::Null, Value::Null, empty.clone()],
            vec![int(2), int(1), text("oil_service"), text("Oil"), Value::Null, int(15000), Value::Null, int(15000), text("2026-05-01"), Value::Null, Value::Null, empty.clone()],
            vec![int(3), int(1), text("inspection"), text("Inspection"), Value::Null, int(20000), Value::Null, Value::Null, Value::Null, Value::Null, Value::Null, empty.clone()],
            vec![int(4), int(1), text("tyres"), text("Tyres"), text("2026-10-01"), Value::Null, Value::Null, Value::Null, Value::Null, Value::Null, Value::Null, empty.clone()],
            vec![int(5), int(1), text("other"), text("Both"), text("2026-11-01"), int(30000), Value::Null, int(10000), Value::Null, Value::Null, Value::Null, empty.clone()],
            vec![int(6), int(1), text("other"), text("Below zero"), Value::Null, int(0), Value::Null, Value::Null, Value::Null, Value::Null, Value::Null, empty],
        ]
    );
    assert_eq!(texts(&conn, "SELECT name FROM sqlite_master WHERE type = 'index' AND tbl_name = 'vehicle_reminders'"), ["idx_vehicle_reminders_asset"]);
    assert_eq!(rows(&conn, "SELECT fuel FROM categories WHERE id IN (1, 2) ORDER BY id"), vec![vec![int(0)], vec![int(0)]]);

    let refused = [
        "INSERT INTO vehicle_reminders (asset_id, kind, title) VALUES (1, 'other', 'No trigger')",
        "INSERT INTO vehicle_reminders (asset_id, kind, title, due_date) VALUES (1, 'wash', 'Wash', '2027-01-01')",
        "INSERT INTO vehicle_reminders (asset_id, kind, title, due_odometer_km) VALUES (1, 'other', 'Negative', -1)",
        "INSERT INTO vehicle_reminders (asset_id, kind, title, due_date, repeat_months) VALUES (1, 'other', 'Zero months', '2027-01-01', 0)",
        "INSERT INTO vehicle_reminders (asset_id, kind, title, due_date, repeat_months) VALUES (1, 'other', 'Too many months', '2027-01-01', 121)",
        "INSERT INTO vehicle_reminders (asset_id, kind, title, due_odometer_km, repeat_km) VALUES (1, 'other', 'Zero km', 1000, 0)",
        "INSERT INTO vehicle_reminders (asset_id, kind, title, due_odometer_km, repeat_months) VALUES (1, 'other', 'Months without date', 1000, 6)",
        "INSERT INTO vehicle_reminders (asset_id, kind, title, due_date, repeat_km) VALUES (1, 'other', 'Km without odometer', '2027-01-01', 1000)",
        "INSERT INTO vehicle_reminders (asset_id, kind, title, due_date, done_odometer_km) VALUES (1, 'other', 'Negative done', '2027-01-01', -1)",
    ];
    for sql in refused {
        let error = conn.execute(sql, []).unwrap_err();
        assert_eq!(error.sqlite_extended_error_code(), Some(rusqlite::ffi::SQLITE_CONSTRAINT_CHECK), "{sql}");
    }
    let missing_vehicle = conn.execute("INSERT INTO vehicle_reminders (asset_id, kind, title, due_date) VALUES (99, 'other', 'Ghost', '2027-01-01')", []).unwrap_err();
    assert_eq!(missing_vehicle.sqlite_extended_error_code(), Some(rusqlite::ffi::SQLITE_CONSTRAINT_FOREIGNKEY));

    conn.execute(
        "INSERT INTO vehicle_reminders (id, asset_id, kind, title, due_date, repeat_months, previous_id, notes) VALUES (7, 1, 'insurance', 'Policy', '2028-01-31', 12, 1, 'Renewed')",
        [],
    )
    .unwrap();
    conn.execute("DELETE FROM vehicle_reminders WHERE id = 1", []).unwrap();
    assert_eq!(rows(&conn, "SELECT previous_id, notes FROM vehicle_reminders WHERE id = 7"), vec![vec![Value::Null, text("Renewed")]]);

    conn.execute("UPDATE categories SET fuel = 0", []).unwrap();
    conn.execute("UPDATE categories SET fuel = 1 WHERE id = 1", []).unwrap();
    let second = conn.execute("UPDATE categories SET fuel = 1 WHERE id = 2", []).unwrap_err();
    assert_eq!(second.sqlite_extended_error_code(), Some(rusqlite::ffi::SQLITE_CONSTRAINT_UNIQUE));
    drop(conn);
    let _ = std::fs::remove_dir_all(dir);
}
