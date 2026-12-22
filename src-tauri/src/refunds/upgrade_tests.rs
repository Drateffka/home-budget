use crate::db::upgrade_tests::upgraded;
use crate::commands::{LineFilter, account_balance, budget_rows, net_worth, query_category_months, query_year_months, read_transactions, summary, year_budget_rows, year_summary_total};
use crate::{assets, bills, db, maintenance, property_categories};
use rusqlite::types::Value as SqlValue;
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const VERSION_NINE: &[&str] = &[
    include_str!("../../migrations/0001_initial.sql"),
    include_str!("../../migrations/0002_recurring_occurrences.sql"),
    include_str!("../../migrations/0003_profile_photo.sql"),
    include_str!("../../migrations/0004_bill_skips.sql"),
    include_str!("../../migrations/0005_asset_disposal.sql"),
    include_str!("../../migrations/0006_bill_payment_overrides.sql"),
    include_str!("../../migrations/0007_property_types.sql"),
    include_str!("../../migrations/0008_property_categories.sql"),
    include_str!("../../migrations/0009_bill_acknowledgements.sql"),
];

const TODAY: &str = "2026-11-30";
const MAIN: i64 = 1;
const FLAT: i64 = 1;
const VILLA: i64 = 2;
const DATES: &[&str] = &["2024-12-31", "2025-12-31", "2026-01-31", "2026-03-09", "2026-03-10", "2026-03-31", "2026-05-04", "2026-05-05", "2026-12-31"];

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let dir = std::env::temp_dir().join(format!("bbb-refunds-{name}-{nanos}"));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn category(conn: &Connection, name: &str) -> i64 {
    conn.query_row("SELECT id FROM categories WHERE name = ?1", params![name], |r| r.get(0)).unwrap()
}

fn version_nine(path: &Path) -> Connection {
    let conn = Connection::open(path).unwrap();
    conn.execute_batch("PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL;").unwrap();
    for sql in VERSION_NINE {
        conn.execute_batch(sql).unwrap();
    }
    property_categories::migrate_existing(&conn).unwrap();
    conn.execute_batch("PRAGMA user_version = 9;").unwrap();
    db::seed_defaults(&conn).unwrap();
    db::seed_categories_before_vehicles(&conn, "pl").unwrap();
    let [food, health, salary, power, repairs] = ["Jedzenie", "Zdrowie", "Wynagrodzenie", "Prąd", "Remonty"].map(|name| category(&conn, name));
    conn.execute_batch(&format!(
        "UPDATE settings SET value = '1' WHERE key = 'module_properties';
         INSERT INTO exchange_rates (currency, date, rate) VALUES ('EUR', '2025-01-01', 4.0), ('EUR', '2026-03-01', 4.2537), ('USD', '2025-01-01', 3.5);
         INSERT INTO accounts (id, name, type, currency, opening_balance, opening_date) VALUES
            (1, 'Main', 'current', 'PLN', 1000000, '2025-01-01'), (2, 'Euro', 'current', 'EUR', 50000, '2025-01-01'),
            (3, 'Savings', 'savings', 'PLN', 0, '2025-01-01'), (4, 'Dollar', 'cash', 'USD', 100, '2026-01-01');
         INSERT INTO account_valuations (account_id, date, value) VALUES (3, '2026-01-01', 700);
         INSERT INTO assets (id, kind, role, name, purchase_date, purchase_price, currency, property_type_id) VALUES
            (1, 'real_estate', 'rental', 'Flat', '2025-01-10', 50000000, 'PLN', 1),
            (2, 'real_estate', 'own_use', 'Villa', NULL, NULL, 'EUR', 2),
            (3, 'real_estate', 'rental', 'Studio', '2025-02-01', 25000000, 'PLN', 1);
         INSERT INTO asset_valuations (asset_id, date, value, source) VALUES
            (1, '2026-02-01', 52000000, 'manual'), (1, '2026-04-01', 700, 'capitalised');
         INSERT INTO goals (id, name, target_amount) VALUES (1, 'Trip', 100000);
         INSERT INTO recurring_rules (id, template, frequency, interval, day, start_date, last_generated) VALUES
            (1, '{{\"kind\":\"expense\",\"date\":\"2026-01-08\",\"description\":\"Power\",\"account_id\":1,\"to_account_id\":null,\"amount\":3000,\"amount_to\":null,\"lines\":[{{\"amount\":3000,\"category_id\":{power},\"asset_id\":1,\"increases_asset_value\":false}}]}}', 'monthly', 1, 8, '2026-01-08', '2026-04-08');
         INSERT INTO transactions (id, kind, date, description, account_id, to_account_id, amount, amount_to, rate_to_base, recurring_id) VALUES
            (1, 'income', '2026-01-10', 'Pay', 1, NULL, 900000, NULL, 1.0, NULL),
            (2, 'expense', '2026-01-15', 'Shop', 1, NULL, 10000, NULL, 1.0, NULL),
            (3, 'expense', '2026-03-15', 'Abroad', 2, NULL, 303, NULL, 4.2537, NULL),
            (4, 'transfer', '2026-02-01', '', 1, 3, 50000, 50000, 1.0, NULL),
            (5, 'transfer', '2026-03-20', '', 1, 2, 42537, 10000, 1.0, NULL),
            (6, 'expense', '2026-03-10', 'Roof', 1, NULL, 1000000, NULL, 1.0, NULL),
            (7, 'expense', '2026-03-20', 'Pool', 1, NULL, 425370, NULL, 1.0, NULL),
            (8, 'expense', '2026-04-04', 'Loan', 1, NULL, 20000, NULL, 1.0, NULL),
            (10, 'expense', '2026-01-08', 'Power', 1, NULL, 3000, NULL, 1.0, 1),
            (11, 'expense', '2026-02-08', 'Power', 1, NULL, 3000, NULL, 1.0, 1),
            (12, 'expense', '2026-02-20', 'Power', 1, NULL, 3900, NULL, 1.0, NULL),
            (13, 'expense', '2026-04-08', 'Power', 1, NULL, 3000, NULL, 1.0, 1),
            (14, 'expense', '2025-12-31', 'Last year', 4, NULL, 33, NULL, 3.5, NULL),
            (20, 'income', '2026-05-05', 'Sale', 1, NULL, 30000000, NULL, 1.0, NULL);
         INSERT INTO transaction_lines (transaction_id, amount, category_id, asset_id, to_account_id, increases_asset_value, goal_id, fuel_litres, odometer_km, full_tank) VALUES
            (1, 900000, {salary}, NULL, NULL, 0, NULL, NULL, NULL, NULL),
            (2, 6000, {food}, NULL, NULL, 0, 1, NULL, NULL, NULL), (2, 4000, {health}, NULL, NULL, 0, NULL, 40.5, 1000, 1),
            (3, 101, {food}, NULL, NULL, 0, NULL, NULL, NULL, NULL), (3, 101, {food}, NULL, NULL, 0, NULL, NULL, NULL, NULL), (3, 101, {food}, NULL, NULL, 0, NULL, NULL, NULL, NULL),
            (6, 1000000, {repairs}, 1, NULL, 1, NULL, NULL, NULL, NULL), (7, 425370, {repairs}, 2, NULL, 1, NULL, NULL, NULL, NULL),
            (8, 5000, {food}, NULL, NULL, 0, NULL, NULL, NULL, NULL), (8, 15000, NULL, NULL, 3, 0, NULL, NULL, NULL, NULL),
            (10, 3000, {power}, 1, NULL, 0, NULL, NULL, NULL, NULL), (11, 3000, {power}, 1, NULL, 0, NULL, NULL, NULL, NULL),
            (12, 3900, {power}, 1, NULL, 0, NULL, NULL, NULL, NULL), (13, 3000, {power}, 1, NULL, 0, NULL, NULL, NULL, NULL),
            (14, 33, {food}, NULL, NULL, 0, NULL, NULL, NULL, NULL);
         UPDATE assets SET disposal = 'sold', archived_at = '2026-05-05', sale_price = 30000000, sale_account_id = 1, sale_transaction_id = 20 WHERE id = 3;
         INSERT INTO recurring_occurrences (rule_id, date, status, transaction_id) VALUES (1, '2026-02-08', 'created', 11), (1, '2026-03-08', 'skipped', NULL);
         INSERT INTO tags (id, name) VALUES (1, 'trip');
         INSERT INTO transaction_tags (transaction_id, tag_id) VALUES (3, 1);
         INSERT INTO budgets (month, category_id, planned) VALUES ('2026-01', {food}, 8000), ('2026-03', {food}, 9000);
         INSERT INTO bill_schedules (id, asset_id, category_id, frequency, due_day, expected_amount, grace_days, active_from) VALUES
            (1, 1, {power}, 'monthly', 10, NULL, 7, '2026-01-01'), (2, 2, {power}, 'quarterly', 5, 4000, 7, '2026-01-01');
         INSERT INTO bill_payment_overrides (transaction_id, schedule_id, period) VALUES (12, 1, '2026-03');
         INSERT INTO bill_skips (schedule_id, period) VALUES (1, '2026-06');
         INSERT INTO bill_acknowledgements (schedule_id, period, status) VALUES (1, '2026-05', 'missing');"
    ))
    .unwrap();
    conn
}

fn rows(conn: &Connection, sql: &str) -> Vec<Vec<SqlValue>> {
    let mut stmt = conn.prepare(sql).unwrap();
    let count = stmt.column_count();
    stmt.query_map([], |r| (0..count).map(|i| r.get(i)).collect()).unwrap().collect::<rusqlite::Result<_>>().unwrap()
}

fn version(conn: &Connection) -> i64 {
    conn.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap()
}

fn tables(conn: &Connection) -> Vec<String> {
    let mut stmt = conn.prepare("SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'refund%' AND name NOT LIKE 'sqlite_%' ORDER BY name").unwrap();
    stmt.query_map([], |r| r.get(0)).unwrap().collect::<rusqlite::Result<_>>().unwrap()
}

fn all_rows(conn: &Connection) -> Vec<(String, Vec<Vec<SqlValue>>)> {
    let sorted = |source: &str| {
        let mut found = rows(conn, &format!("SELECT * FROM {source}"));
        found.sort_by_key(|row| format!("{row:?}"));
        (source.to_string(), found)
    };
    let mut found: Vec<_> = tables(conn).iter().map(|table| sorted(table)).collect();
    found.push(sorted("line_values"));
    found.push(sorted("account_movements"));
    found
}

fn figure(value: &impl Serialize) -> Value {
    serde_json::to_value(value).unwrap()
}

fn months() -> Vec<String> {
    ["2025-12", "2026-01", "2026-02", "2026-03", "2026-04", "2026-05", "2026-06"].map(String::from).to_vec()
}

fn view_figures(conn: &Connection) -> Value {
    let any_date: LineFilter = serde_json::from_value(json!({ "from": "2000-01-01" })).unwrap();
    let on_properties: LineFilter = serde_json::from_value(json!({ "asset_id": 0, "account_ids": [MAIN] })).unwrap();
    json!({
        "flows": ([2025, 2026].map(|year| figure(&query_year_months(conn, year, &any_date).unwrap()))),
        "property flows": figure(&query_year_months(conn, 2026, &on_properties).unwrap()),
        "categories": figure(&query_category_months(conn, "2025-01", "2026-12", &any_date).unwrap()),
        "budgets": months().iter().map(|m| figure(&budget_rows(conn, m).unwrap())).collect::<Vec<_>>(),
        "year budget": figure(&year_budget_rows(conn, 2026).unwrap()),
        "properties": months().iter().map(|m| figure(&assets::query_property_month(conn, m).unwrap())).collect::<Vec<_>>(),
        "balances": DATES.iter().map(|date| [1, 2, 3, 4].map(|id| account_balance(conn, id, date).unwrap())).collect::<Vec<_>>(),
        "bills": figure(&bills::board(conn, "2026-06", 6, TODAY, None).unwrap()),
        "bill trend": figure(&bills::trend(conn, "2026-06", 6).unwrap()),
        "bill history": figure(&bills::history(conn, FLAT, category(conn, "Prąd"), TODAY).unwrap()),
    })
}

fn v9_asset_value(conn: &Connection, asset_id: i64, date: &str) -> Option<(i64, String)> {
    let base: Option<(i64, String)> = conn
        .query_row(
            "SELECT value, date FROM (
                SELECT value, date, 0 AS priority FROM asset_valuations WHERE asset_id = ?1 AND source = 'manual'
                UNION ALL SELECT purchase_price, purchase_date, 1 FROM assets WHERE id = ?1 AND purchase_price IS NOT NULL AND purchase_date IS NOT NULL
             ) WHERE date <= ?2 ORDER BY date DESC, priority LIMIT 1",
            params![asset_id, date],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .unwrap();
    let after = base.as_ref().map_or("", |b| b.1.as_str());
    let (added, last): (i64, Option<String>) = conn
        .query_row(
            "SELECT COALESCE(SUM(value), 0), MAX(date) FROM (
                SELECT value, date FROM asset_valuations WHERE asset_id = ?1 AND source = 'capitalised'
                UNION ALL
                SELECT CASE WHEN acc.currency = a.currency THEN l.amount
                            ELSE CAST(ROUND(l.amount * t.rate_to_base / (SELECT rate FROM exchange_rates e WHERE e.currency = a.currency AND e.date <= t.date ORDER BY e.date DESC LIMIT 1)) AS INTEGER) END,
                       t.date
                FROM transaction_lines l JOIN transactions t ON t.id = l.transaction_id JOIN accounts acc ON acc.id = t.account_id
                JOIN categories c ON c.id = l.category_id JOIN assets a ON a.id = l.asset_id
                WHERE l.asset_id = ?1 AND l.increases_asset_value = 1 AND l.to_account_id IS NULL AND t.kind = 'expense' AND c.kind = 'expense' AND c.expense_class = 'capital'
             ) WHERE date <= ?2 AND date >= ?3",
            params![asset_id, date, after],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    match (base, last) {
        (Some((value, base_date)), last) => Some((value + added, last.unwrap_or(base_date))),
        (None, Some(last)) => Some((added, last)),
        (None, None) => None,
    }
}

fn v9_net_worth(conn: &Connection, date: &str) -> i64 {
    let mut total = 0;
    for (id, currency) in [(1, "PLN"), (2, "EUR"), (3, "PLN"), (4, "USD")] {
        let opened: bool = conn.query_row("SELECT opening_date <= ?2 FROM accounts WHERE id = ?1", params![id, date], |r| r.get(0)).unwrap();
        if opened {
            let balance = account_balance(conn, id, date).unwrap();
            total += (balance as f64 * db::rate_to_base(conn, currency, date).unwrap().unwrap()).round() as i64;
        }
    }
    for (id, currency) in [(1, "PLN"), (2, "EUR"), (3, "PLN")] {
        let sold: bool = conn.query_row("SELECT COALESCE(archived_at, '9999') <= ?2 FROM assets WHERE id = ?1", params![id, date], |r| r.get(0)).unwrap();
        if let Some((value, _)) = v9_asset_value(conn, id, date).filter(|_| !sold) {
            total += (value as f64 * db::rate_to_base(conn, currency, date).unwrap().unwrap()).round() as i64;
        }
    }
    total
}

fn v9_property_lines(conn: &Connection, asset_id: i64) -> (Vec<Vec<SqlValue>>, Vec<Vec<SqlValue>>) {
    let matrix = rows(
        conn,
        &format!(
            "SELECT v.category_id, SUM(v.base_amount) FROM line_values v WHERE v.asset_id = {asset_id} AND v.month BETWEEN '2025-07' AND '2026-06'
               AND (v.category_kind = 'income' OR v.expense_class = 'operating') GROUP BY v.category_id ORDER BY v.category_id"
        ),
    );
    let outlays = rows(
        conn,
        &format!(
            "SELECT v.transaction_id, v.base_amount FROM line_values v WHERE v.asset_id = {asset_id} AND v.month BETWEEN '2025-07' AND '2026-06'
               AND v.category_kind = 'expense' AND v.expense_class = 'capital' ORDER BY v.date DESC, v.line_id DESC"
        ),
    );
    (matrix, outlays)
}

fn v9_csv(conn: &Connection) -> Vec<String> {
    let decimal = |minor: i64| format!("{}{}.{:02}", if minor < 0 { "-" } else { "" }, minor.abs() / 100, minor.abs() % 100);
    let mut stmt = conn
        .prepare(
            "SELECT t.date, t.kind, t.description, a.name, b.name, COALESCE(c.name, ''), COALESCE(l.amount, t.amount), a.currency, t.amount_to, b.currency,
                    CAST(ROUND(COALESCE(l.amount, t.amount) * t.rate_to_base) AS INTEGER)
             FROM transactions t JOIN accounts a ON a.id = t.account_id LEFT JOIN accounts b ON b.id = t.to_account_id
             LEFT JOIN transaction_lines l ON l.transaction_id = t.id LEFT JOIN categories c ON c.id = l.category_id
             ORDER BY t.date, t.id, l.id",
        )
        .unwrap();
    stmt.query_map([], |r| {
        let kind: String = r.get(1)?;
        let sign = if kind == "expense" { -1 } else { 1 };
        let text = |i: usize| r.get::<_, Option<String>>(i).map(Option::unwrap_or_default);
        let amount = |i: usize, sign: i64| r.get::<_, Option<i64>>(i).map(|v| v.map(|v| decimal(sign * v)).unwrap_or_default());
        Ok([text(0)?, kind.clone(), text(2)?, text(3)?, text(4)?, text(5)?, amount(6, sign)?, text(7)?, amount(8, 1)?, text(9)?, amount(10, sign)?].join(","))
    })
    .unwrap()
    .collect::<rusqlite::Result<_>>()
    .unwrap()
}

type AssetValues = Vec<[Option<(i64, String)>; 3]>;

fn v9_figures(conn: &Connection) -> (AssetValues, Vec<i64>, Vec<String>) {
    (
        DATES.iter().map(|date| [1, 2, 3].map(|id| v9_asset_value(conn, id, date))).collect(),
        DATES.iter().map(|date| v9_net_worth(conn, date)).collect(),
        v9_csv(conn),
    )
}

#[test]
fn upgrading_from_version_nine_keeps_every_row_and_figure_and_makes_a_backup() {
    let dir = temp_dir("upgrade");
    let path = dir.join("budget.db");
    let backups = dir.join("backups");
    let (old_rows, old_view_figures, (old_values, old_worth, old_csv), old_lines) = {
        let conn = version_nine(&path);
        assert_eq!(version(&conn), 9);
        assert!(conn.prepare("SELECT * FROM refunds").is_err());
        assert!(rows(&conn, "PRAGMA foreign_key_check").is_empty());
        (all_rows(&conn), view_figures(&conn), v9_figures(&conn), [FLAT, VILLA].map(|id| v9_property_lines(&conn, id)))
    };
    assert_eq!(old_values[8], [Some((53000700, "2026-04-01".into())), Some((100000, "2026-03-20".into())), Some((25000000, "2025-02-01".into()))]);
    assert_eq!(old_worth[1], 1000000 + 200000 + 50000000 + 25000000);
    let main = 1000000 + 900000 - 10000 - 50000 - 42537 - 1000000 - 425370 - 20000 - 12900 + 30000000;
    assert_eq!(old_worth[8], main + 253933 + 65000 + 235 + 53000700 + 425370);
    assert_eq!(old_csv.len(), 18);

    let conn = db::open_profile(&path, Some(&backups)).unwrap();
    assert_eq!(version(&conn), db::schema_version());
    assert!(db::schema_version() >= 10);
    assert!(rows(&conn, "PRAGMA foreign_key_check").is_empty());
    assert_eq!(rows(&conn, "PRAGMA integrity_check"), vec![vec![SqlValue::Text("ok".into())]]);
    for table in ["refunds", "refund_lines", "refund_payouts"] {
        assert!(rows(&conn, &format!("SELECT * FROM {table}")).is_empty());
    }
    let expected_rows = upgraded(&old_rows);
    for (before, after) in expected_rows.iter().zip(all_rows(&conn)) {
        assert_eq!(*before, after, "{}", before.0);
    }
    assert_eq!(all_rows(&conn).len(), expected_rows.len());
    assert_eq!(view_figures(&conn), old_view_figures);

    for (index, date) in DATES.iter().enumerate() {
        assert_eq!([1, 2, 3].map(|id| assets::asset_value(&conn, id, date).unwrap()), old_values[index], "{date}");
        assert_eq!(net_worth(&conn, date).unwrap(), (old_worth[index], false), "{date}");
    }
    assert_eq!(figure(&summary(&conn, "2025-12").unwrap())["net_worth"], old_worth[1]);
    let january = figure(&summary(&conn, "2026-01").unwrap());
    assert_eq!(["income", "operating_expenses", "result", "net_worth", "net_worth_change"].map(|key| january[key].as_i64().unwrap()), [900000, 13000, 887000, old_worth[2], old_worth[2] - old_worth[1]]);
    let year = figure(&year_summary_total(&conn, 2026).unwrap());
    let operating = 10000 + 1290 + 5000 + 12900;
    let keys = ["income", "operating_expenses", "capital_expenses", "planned_expenses", "net_worth", "net_worth_change"];
    assert_eq!(keys.map(|key| year[key].as_i64().unwrap()), [900000, operating, 1425370, 17000, old_worth[8], old_worth[8] - old_worth[1]]);
    for (asset_id, (matrix, outlays)) in [FLAT, VILLA].into_iter().zip(old_lines) {
        let detail = figure(&assets::query_property_detail(&conn, asset_id, "2026-06").unwrap());
        let pairs = |list: &str, id: &str, amount: &str| {
            let mut found: Vec<Vec<SqlValue>> =
                detail[list].as_array().unwrap().iter().map(|row| [id, amount].iter().map(|key| SqlValue::Integer(row[*key].as_i64().unwrap())).collect()).collect();
            if list == "rows" {
                found.sort_by_key(|row| format!("{row:?}"));
            }
            found
        };
        assert_eq!(pairs("rows", "category_id", "total"), matrix);
        assert_eq!(pairs("capex_lines", "transaction_id", "amount"), outlays);
    }
    let csv = maintenance::transactions_csv(&conn, None).unwrap();
    let csv: Vec<Vec<&str>> = csv.lines().skip(1).map(|text| text.rsplitn(3, ',').collect()).collect();
    let without_trip = |prefix: &str| {
        let mut fields: Vec<&str> = prefix.split(',').collect();
        assert_eq!(fields.remove(6), "");
        fields.join(",")
    };
    assert_eq!(csv.iter().map(|parts| without_trip(parts[2])).collect::<Vec<_>>(), old_csv);
    assert!(csv.iter().all(|parts| parts[1].is_empty() && parts[2].ends_with(&format!(",{}", parts[0]))));
    for row in figure(&read_transactions(&conn, None, None).unwrap()).as_array().unwrap() {
        assert_eq!((&row["refunded"], &row["net_base_amount"]), (&json!(0), &row["base_amount"]));
        assert!(row["lines"].as_array().unwrap().iter().all(|l| l["refunded"] == 0 && l["net_base_amount"] == l["base_amount"]));
    }

    let names: Vec<String> = std::fs::read_dir(&backups).unwrap().map(|f| f.unwrap().file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(names.len(), 1);
    assert!(names[0].starts_with("backup-") && names[0].ends_with("-before-0010.db"), "{}", names[0]);
    let copy = Connection::open(backups.join(&names[0])).unwrap();
    assert_eq!(version(&copy), 9);
    assert!(copy.prepare("SELECT * FROM refunds").is_err());
    assert_eq!(all_rows(&copy), old_rows);
    assert_eq!(view_figures(&copy), old_view_figures);
    assert_eq!(v9_figures(&copy), (old_values, old_worth, old_csv));
    drop(copy);
    drop(conn);
    db::open_profile(&path, Some(&backups)).unwrap();
    assert_eq!(std::fs::read_dir(&backups).unwrap().count(), 1);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_failed_refunds_migration_leaves_version_nine_unchanged() {
    let dir = temp_dir("failure");
    let path = dir.join("budget.db");
    let backups = dir.join("backups");
    let schema = |conn: &Connection| rows(conn, "SELECT type, name, sql FROM sqlite_master ORDER BY type, name");
    let (old_schema, old_rows, old_figures) = {
        let conn = version_nine(&path);
        conn.execute_batch("CREATE INDEX idx_refund_payouts_account ON tags(name);").unwrap();
        (schema(&conn), all_rows(&conn), (view_figures(&conn), v9_figures(&conn)))
    };
    let error = db::open_profile(&path, Some(&backups)).err().unwrap();
    let names: Vec<PathBuf> = std::fs::read_dir(&backups).unwrap().map(|f| f.unwrap().path()).collect();
    assert_eq!(names.len(), 1);
    assert!(error.starts_with(&format!("migration_failed|{}|", names[0].to_string_lossy())), "{error}");
    assert!(error.contains("idx_refund_payouts_account"), "{error}");

    let conn = Connection::open(&path).unwrap();
    assert_eq!(version(&conn), 9);
    assert_eq!(schema(&conn), old_schema);
    assert_eq!(all_rows(&conn), old_rows);
    assert_eq!((view_figures(&conn), v9_figures(&conn)), old_figures);
    conn.execute_batch("DROP INDEX idx_refund_payouts_account;").unwrap();
    drop(conn);
    let conn = db::open_profile(&path, Some(&dir.join("second-backups"))).unwrap();
    assert_eq!(version(&conn), db::schema_version());
    assert_eq!(view_figures(&conn), old_figures.0);
    drop(conn);
    let _ = std::fs::remove_dir_all(dir);
}
