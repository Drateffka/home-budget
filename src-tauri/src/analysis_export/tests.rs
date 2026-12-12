use super::xlsx::{AMOUNT, Cell, DATE};
use super::*;
use crate::commands::{query_year_months, write_setting};
use std::io::{Cursor, Read};

const FOOD: i64 = 901;
const FURNITURE: i64 = 902;
const SALARY: i64 = 903;
const RENT: i64 = 904;
const FLAT: i64 = 1;
const CAR: i64 = 2;

fn setup() -> Connection {
    let conn = db::open(Path::new(":memory:")).unwrap();
    db::seed_categories(&conn, "pl").unwrap();
    conn.execute_batch(
        "INSERT INTO accounts (id, name, type, currency, opening_balance, opening_date) VALUES
            (1, 'Main', 'current', 'PLN', 100000, '2026-01-01'),
            (2, 'Travel', 'current', 'EUR', 0, '2026-01-01'),
            (3, 'Savings', 'savings', 'PLN', 0, '2026-01-01');
         INSERT INTO exchange_rates (currency, date, rate) VALUES ('EUR', '2026-01-01', 4.0);
         INSERT INTO categories (id, kind, expense_class, name, sort_order, scope) VALUES
            (901, 'expense', 'operating', 'Food', 1, 'general'),
            (902, 'expense', 'capital', 'Furniture', 2, 'general'),
            (903, 'income', NULL, 'Salary', 1, 'general'),
            (904, 'expense', 'operating', 'Rent', 1, 'property');
         INSERT INTO assets (id, kind, role, name, currency) VALUES (1, 'real_estate', 'rental', 'Flat', 'PLN'), (2, 'vehicle', 'vehicle', 'Car', 'PLN');",
    )
    .unwrap();
    conn
}

fn add(conn: &Connection, kind: &str, date: &str, account: i64, rate: f64, lines: &[(i64, i64, Option<i64>)]) -> i64 {
    let total: i64 = lines.iter().map(|l| l.1).sum();
    conn.execute(
        "INSERT INTO transactions (kind, date, description, account_id, amount, rate_to_base) VALUES (?1, ?2, 'Invented', ?3, ?4, ?5)",
        params![kind, date, account, total, rate],
    )
    .unwrap();
    let id = conn.last_insert_rowid();
    for (category, value, asset) in lines {
        conn.execute(
            "INSERT INTO transaction_lines (transaction_id, amount, category_id, asset_id) VALUES (?1, ?2, ?3, ?4)",
            params![id, value, category, asset],
        )
        .unwrap();
    }
    id
}

fn fill(conn: &Connection, date: &str, amount: i64, litres: f64, odometer: i64) {
    let fuel = crate::vehicles::fuel_category(conn).unwrap().unwrap();
    let id = add(conn, "expense", date, 1, 1.0, &[(fuel, amount, Some(CAR))]);
    conn.execute("UPDATE transaction_lines SET fuel_litres = ?1, odometer_km = ?2, full_tank = 1 WHERE transaction_id = ?3", params![litres, odometer, id]).unwrap();
}

fn year_of_data(conn: &Connection) {
    add(conn, "income", "2026-01-05", 1, 1.0, &[(SALARY, 900000, None)]);
    add(conn, "expense", "2026-01-12", 1, 1.0, &[(FOOD, 120050, None), (RENT, 64000, Some(FLAT))]);
    add(conn, "expense", "2026-02-15", 2, 4.0, &[(FOOD, 4800, None)]);
    add(conn, "expense", "2026-06-20", 1, 1.0, &[(FURNITURE, 145000, None)]);
    add(conn, "income", "2026-06-05", 1, 1.0, &[(SALARY, 910000, None)]);
    add(conn, "expense", "2026-11-30", 1, 1.0, &[(RENT, 64000, Some(FLAT))]);
}

#[test]
fn the_summary_matches_the_dashboard_for_the_same_dates_without_filters() {
    let conn = setup();
    year_of_data(&conn);
    let found = analysis(&conn, "2026-01-01", "2026-12-31").unwrap();
    let dashboard = query_year_months(&conn, 2026, &LineFilter::default()).unwrap();
    assert_eq!(found.months.len(), 12);
    for (mine, theirs) in found.months.iter().zip(&dashboard) {
        assert_eq!(mine.month, theirs.month);
        assert_eq!((mine.income, mine.operating, mine.capital), (theirs.income, theirs.operating_expenses, theirs.capital_expenses));
        assert_eq!(Some(mine.net_worth), theirs.net_worth);
    }
    assert_eq!(found.worth_end, dashboard[11].net_worth.unwrap());
    assert_eq!(found.worth_start, dashboard[0].net_worth.unwrap() - dashboard[0].net_worth_change.unwrap());

    let mut folded: Vec<(String, i64)> = Vec::new();
    for row in query_category_months(&conn, "2026-01", "2026-12", &LineFilter::default()).unwrap().into_iter().filter(|r| r.kind == "expense") {
        match folded.iter_mut().find(|(name, _)| *name == row.name) {
            Some(entry) => entry.1 += row.total,
            None => folded.push((row.name, row.total)),
        }
    }
    folded.sort_by(|a, b| b.1.cmp(&a.1));
    assert_eq!(found.by_category, folded);
    assert_eq!(found.by_category, vec![("Furniture".to_string(), 145000), ("Food".to_string(), 139250), ("Nieruchomości".to_string(), 128000)]);

    let expense_names: Vec<&str> = found.expenses.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(expense_names, ["Food", "Furniture", "Rent (nieruchomości)"]);
    assert_eq!(found.expenses[0].values[1], 19200);
    assert_eq!(found.expenses.iter().map(|r| r.total).sum::<i64>(), found.months.iter().map(|m| m.operating + m.capital).sum::<i64>());
    assert_eq!(found.income[0].total, 1810000);
}

#[test]
fn a_month_cut_by_the_period_counts_only_its_days() {
    let conn = setup();
    add(&conn, "expense", "2026-03-10", 1, 1.0, &[(FOOD, 10000, None)]);
    add(&conn, "expense", "2026-03-20", 1, 1.0, &[(FOOD, 2500, None)]);
    add(&conn, "expense", "2026-04-02", 1, 1.0, &[(FOOD, 700, None)]);
    add(&conn, "expense", "2026-04-28", 1, 1.0, &[(FOOD, 300, None)]);
    let found = analysis(&conn, "2026-03-15", "2026-04-20").unwrap();
    let months: Vec<(&str, i64)> = found.months.iter().map(|m| (m.month.as_str(), m.operating)).collect();
    assert_eq!(months, [("2026-03", 2500), ("2026-04", 700)]);
    assert_eq!(found.expenses[0].values, vec![2500, 700]);
    assert_eq!(found.by_category, vec![("Food".to_string(), 3200)]);
    assert_eq!(found.months[1].net_worth, net_worth(&conn, "2026-04-20").unwrap().0);
    assert_eq!(found.worth_start, net_worth(&conn, "2026-03-14").unwrap().0);
    assert_eq!(found.worth_start - found.worth_end, 3200);
}

#[test]
fn the_module_blocks_appear_only_with_their_modules_on() {
    let conn = setup();
    year_of_data(&conn);
    fill(&conn, "2026-03-01", 20000, 40.0, 10000);
    fill(&conn, "2026-04-01", 25000, 50.0, 11000);
    let off = analysis(&conn, "2026-01-01", "2026-12-31").unwrap();
    assert!(off.properties.is_empty() && off.vehicles.is_empty());
    let sheets = workbook(&conn, "Invented", "2026-01-01", "2026-12-31").unwrap();
    let titles: Vec<&Cell> = sheets[0].rows.iter().filter_map(|r| r.first()).collect();
    assert!(!titles.contains(&&xlsx::bold("Nieruchomości")) && !titles.contains(&&xlsx::bold("Pojazdy")));

    write_setting(&conn, "module_properties", "1").unwrap();
    write_setting(&conn, crate::vehicles::MODULE_KEY, "1").unwrap();
    let on = analysis(&conn, "2026-01-01", "2026-12-31").unwrap();
    assert_eq!(on.properties, vec![PropertyRow { name: "Flat".into(), income: 0, costs: 128000, capital: 0 }]);
    assert_eq!(on.vehicles.len(), 1);
    let car = &on.vehicles[0];
    assert_eq!((car.name.as_str(), car.costs, car.km, car.litres), ("Car", 45000, Some(1000), 50.0));
    assert_eq!(car.consumption, Some(5.0));
    assert_eq!(car.cost_per_km, Some(45.0));
    let sheets = workbook(&conn, "Invented", "2026-01-01", "2026-12-31").unwrap();
    let titles: Vec<&Cell> = sheets[0].rows.iter().filter_map(|r| r.first()).collect();
    assert!(titles.contains(&&xlsx::bold("Nieruchomości")) && titles.contains(&&xlsx::bold("Pojazdy")));
}

#[test]
fn the_file_is_a_valid_zip_with_numeric_amounts_and_real_dates() {
    let conn = setup();
    add(&conn, "expense", "2026-01-02", 1, 1.0, &[(FOOD, 16420, None)]);
    let sheets = workbook(&conn, "Invented", "2026-01-01", "2026-01-31").unwrap();
    let mut archive = zip::ZipArchive::new(xlsx::write(Cursor::new(Vec::new()), &sheets).unwrap()).unwrap();
    let names: Vec<String> = (0..archive.len()).map(|i| archive.by_index(i).unwrap().name().unwrap().to_string()).collect();
    for part in ["[Content_Types].xml", "_rels/.rels", "xl/workbook.xml", "xl/_rels/workbook.xml.rels", "xl/styles.xml", "xl/worksheets/sheet1.xml", "xl/worksheets/sheet2.xml"] {
        assert!(names.iter().any(|n| n == part), "{part}");
    }
    let mut read = |name: &str| {
        let mut body = String::new();
        archive.by_name(name).unwrap().read_to_string(&mut body).unwrap();
        body
    };
    let workbook_xml = read("xl/workbook.xml");
    assert!(workbook_xml.contains("<sheet name=\"Podsumowanie\"") && workbook_xml.contains("<sheet name=\"Transakcje\""));
    let transactions = read("xl/worksheets/sheet2.xml");
    assert!(transactions.contains("state=\"frozen\""));
    assert!(transactions.contains("<autoFilter ref=\"A1:R2\"/>"));
    assert!(transactions.contains(&format!("<c r=\"A2\" s=\"{DATE}\" t=\"n\"><v>46024</v></c>")));
    assert!(transactions.contains(&format!("<c r=\"F2\" s=\"{AMOUNT}\" t=\"n\"><v>-164.2</v></c>")));
    assert!(transactions.contains("Kwota (PLN)"));
    let styles = read("xl/styles.xml");
    assert!(styles.contains("formatCode=\"dd.mm.yyyy\""));
    let summary = read("xl/worksheets/sheet1.xml");
    assert!(summary.contains(&format!("s=\"{AMOUNT}\" t=\"n\"><v>164.2</v>")));
}

#[test]
fn the_transactions_sheet_signs_lines_like_the_csv_export() {
    let conn = setup();
    let id = add(&conn, "expense", "2026-01-15", 2, 4.265, &[(FOOD, 4800, None)]);
    conn.execute_batch(&format!(
        "INSERT INTO refunds (id, transaction_id, date) VALUES (1, {id}, '2026-01-20');
         INSERT INTO refund_lines (refund_id, line_id, amount) SELECT 1, id, 1463 FROM transaction_lines WHERE transaction_id = {id};"
    ))
    .unwrap();
    conn.execute(
        "INSERT INTO transactions (kind, date, description, account_id, to_account_id, amount, amount_to, rate_to_base) VALUES ('transfer', '2026-01-16', 'Move', 1, 3, 150000, 150000, 1.0)",
        [],
    )
    .unwrap();
    let sheets = workbook(&conn, "Invented", "2026-01-01", "2026-01-31").unwrap();
    let rows = &sheets[1].rows;
    assert_eq!(rows.len(), 3);
    let expense = &rows[1];
    assert_eq!(expense[5], Cell::Number(-48.0, AMOUNT));
    assert_eq!(expense[7], Cell::Number(-204.72, AMOUNT));
    assert_eq!(expense[8], Cell::Number(62.4, AMOUNT));
    assert_eq!(expense[9], Cell::Number(-142.32, AMOUNT));
    assert_eq!(expense[11], xlsx::text("bieżący"));
    assert_eq!(expense[12], xlsx::text("ogólna"));
    let transfer = &rows[2];
    assert_eq!(transfer[1], xlsx::text("Transfer"));
    assert_eq!(transfer[5], Cell::Number(1500.0, AMOUNT));
    assert_eq!(transfer[9], Cell::Empty);
    assert_eq!(transfer[17], xlsx::text("Savings"));
}

#[test]
fn the_file_name_replaces_forbidden_characters_and_trims_the_end() {
    assert_eq!(file_name("Mój budżet", "2026-01-01", "2026-12-31"), "Mój budżet 2026-01-01 2026-12-31.xlsx");
    assert_eq!(file_name("A<b>:c\"d/e\\f|g?h*i\u{7}", "2026-01-01", "2026-01-31"), "A_b__c_d_e_f_g_h_i_ 2026-01-01 2026-01-31.xlsx");
    assert_eq!(file_name("x", "2026-01-01", "2026-01-31. ."), "x 2026-01-01 2026-01-31.xlsx");
}

#[test]
fn a_period_ending_before_it_starts_is_rejected() {
    let conn = setup();
    assert_eq!(workbook(&conn, "Invented", "2026-02-01", "2026-01-31").err().as_deref(), Some("invalid_period"));
    assert_eq!(ensure_period("2026-01-31", "2026-01-31"), Ok(()));
}
