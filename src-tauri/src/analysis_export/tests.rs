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
    assert!(transactions.contains("<autoFilter ref=\"A1:S2\"/>"));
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

fn no_line_row<'a>(sheets: &'a [Sheet], description: &str) -> &'a Vec<Cell> {
    sheets[1].rows.iter().find(|row| row[2] == xlsx::text(description)).expect("the booking is listed")
}

fn period_totals(conn: &Connection) -> (i64, i64) {
    let found = analysis(conn, "2026-01-01", "2026-12-31").unwrap();
    (found.months.iter().map(|m| m.income).sum(), found.months.iter().map(|m| m.operating + m.capital).sum())
}

#[test]
fn a_property_sale_is_listed_without_a_net_amount() {
    let mut conn = setup();
    add(&conn, "income", "2026-02-01", 1, 1.0, &[(SALARY, 500000, None)]);
    let before = period_totals(&conn);
    let sale = crate::assets::DisposalInput { disposal: "sold".into(), date: "2026-03-10".into(), price: Some(30000000), account_id: Some(1), note: String::new() };
    crate::assets::dispose_asset(&mut conn, FLAT, &sale, "2026-03-10").unwrap();
    let description: String = conn.query_row("SELECT t.description FROM transactions t JOIN assets a ON a.sale_transaction_id = t.id WHERE a.id = ?1", params![FLAT], |r| r.get(0)).unwrap();
    let sheets = workbook(&conn, "Invented", "2026-01-01", "2026-12-31").unwrap();
    let row = no_line_row(&sheets, &description);
    assert_eq!(row[1], xlsx::text("Sprzedaż nieruchomości"));
    assert_eq!(row[7], Cell::Number(300000.0, AMOUNT));
    assert_eq!(row[9], Cell::Empty);
    assert_eq!(period_totals(&conn), before);
}

#[test]
fn a_no_line_expense_on_a_normal_account_is_listed_without_a_net_amount() {
    let conn = setup();
    let before = period_totals(&conn);
    conn.execute("INSERT INTO transactions (kind, date, description, account_id, amount, rate_to_base) VALUES ('expense', '2026-04-01', 'Purchase: Flat', 1, 25000000, 1.0)", []).unwrap();
    let sheets = workbook(&conn, "Invented", "2026-01-01", "2026-12-31").unwrap();
    let row = no_line_row(&sheets, "Purchase: Flat");
    assert_eq!(row[7], Cell::Number(-250000.0, AMOUNT));
    assert_eq!(row[9], Cell::Empty);
    assert_eq!(period_totals(&conn), before);
}

#[test]
fn a_property_purchase_paid_from_an_account_is_listed_with_its_own_kind() {
    let mut conn = setup();
    add(&conn, "income", "2026-02-01", 1, 1.0, &[(SALARY, 500000, None)]);
    let before = period_totals(&conn);
    let input: crate::assets::AssetInput = serde_json::from_value(serde_json::json!({
        "kind": "real_estate", "role": "own_use", "name": "Plot", "purchase_date": "2026-04-01", "purchase_price": 25000000,
        "currency": "PLN", "notes": "", "purchase_account_id": 3
    }))
    .unwrap();
    crate::assets::save_asset(&mut conn, None, &input, None, None).unwrap();
    let sheets = workbook(&conn, "Invented", "2026-01-01", "2026-12-31").unwrap();
    let row = no_line_row(&sheets, "Zakup: Plot");
    assert_eq!((row[1].clone(), row[7].clone(), row[9].clone()), (xlsx::text("Zakup nieruchomości"), Cell::Number(-250000.0, AMOUNT), Cell::Empty));
    assert_eq!(no_line_row(&sheets, "Invented")[1], xlsx::text("Przychód"));
    assert_eq!(period_totals(&conn), before);
}

#[test]
fn a_no_line_booking_on_a_loan_account_is_listed_without_a_net_amount() {
    let conn = setup();
    conn.execute_batch(
        "INSERT INTO accounts (id, name, type, loan_direction, counterparty, currency, opening_balance, opening_date) VALUES
            (4, 'Lent to a friend', 'loan', 'lent', 'Friend', 'PLN', 100000, '2026-01-01'),
            (5, 'Borrowed from a friend', 'loan', 'borrowed', 'Friend', 'PLN', -80000, '2026-01-01');
         INSERT INTO transactions (kind, date, description, account_id, amount, rate_to_base) VALUES
            ('expense', '2026-05-01', 'Forgiveness: Lent to a friend', 4, 40000, 1.0),
            ('income', '2026-05-02', 'Forgiveness: Borrowed from a friend', 5, 30000, 1.0);",
    )
    .unwrap();
    let sheets = workbook(&conn, "Invented", "2026-01-01", "2026-12-31").unwrap();
    let lent = no_line_row(&sheets, "Forgiveness: Lent to a friend");
    assert_eq!((lent[1].clone(), lent[7].clone(), lent[9].clone()), (xlsx::text("Umorzenie pożyczki"), Cell::Number(-400.0, AMOUNT), Cell::Empty));
    let borrowed = no_line_row(&sheets, "Forgiveness: Borrowed from a friend");
    assert_eq!((borrowed[7].clone(), borrowed[9].clone()), (Cell::Number(300.0, AMOUNT), Cell::Empty));
    assert_eq!(period_totals(&conn), (0, 0));
}

fn invested_row(sheets: &[Sheet]) -> Option<Cell> {
    sheets[0].rows.iter().find(|row| row.first() == Some(&xlsx::text("Zainwestowano"))).map(|row| row[1].clone())
}

#[test]
fn the_invested_row_equals_the_card_and_shows_only_with_the_module_on() {
    let mut conn = setup();
    let type_id: i64 = conn.query_row("SELECT id FROM investment_types ORDER BY sort_order LIMIT 1", [], |r| r.get(0)).unwrap();
    let input = crate::investments::InvestmentInput {
        name: "Invented bonds".into(),
        investment_type_id: Some(type_id),
        currency: "PLN".into(),
        notes: String::new(),
        account_id: Some(1),
        pair_account_id: None,
        date: Some("2026-02-10".into()),
        amount: Some(50000),
        amount_to: None,
    };
    let id = crate::investments::create_investment_in(&mut conn, &input, "2026-12-31").unwrap();
    let trade = |date: &str, amount: i64| crate::investments::TradeInput { account_id: 1, date: date.into(), amount, amount_to: None, all: false };
    crate::investments::sell_in(&mut conn, id, &trade("2026-05-10", 20000), "2026-12-31").unwrap();
    crate::investments::buy_in(&mut conn, id, &trade("2027-01-05", 10000), "2027-01-05").unwrap();

    let sheets = workbook(&conn, "Invented", "2026-01-01", "2026-12-31").unwrap();
    assert_eq!(invested_row(&sheets), None);
    assert_eq!(analysis(&conn, "2026-01-01", "2026-12-31").unwrap().invested, None);

    write_setting(&conn, "module_investments", "1").unwrap();
    let card = crate::investments::invested_between(&conn, "2026-01-01", "2026-12-31").unwrap();
    assert_eq!(card, 30000);
    let sheets = workbook(&conn, "Invented", "2026-01-01", "2026-12-31").unwrap();
    assert_eq!(invested_row(&sheets), Some(xlsx::amount(card)));
    let titles: Vec<&Cell> = sheets[0].rows.iter().filter_map(|r| r.first()).collect();
    let after = titles.iter().position(|c| **c == xlsx::text("Średnia stopa oszczędności")).unwrap();
    assert_eq!(titles[after + 1], &xlsx::text("Zainwestowano"));

    let may = workbook(&conn, "Invented", "2026-05-01", "2026-05-31").unwrap();
    assert_eq!(invested_row(&may), Some(xlsx::amount(-20000)));
    assert_eq!(crate::investments::invested_between(&conn, "2026-05-01", "2026-05-31").unwrap(), -20000);
}

fn block_after<'a>(sheets: &'a [Sheet], title: &str) -> Vec<&'a Vec<Cell>> {
    let rows = &sheets[0].rows;
    let start = rows.iter().position(|row| row.first() == Some(&xlsx::bold(title))).unwrap();
    rows[start + 1..].iter().take_while(|row| !row.is_empty()).collect()
}

#[test]
fn the_net_worth_block_lists_the_parts_at_the_end_of_the_period() {
    let mut conn = setup();
    year_of_data(&conn);
    write_setting(&conn, "module_investments", "1").unwrap();
    conn.execute("UPDATE assets SET purchase_date = '2026-02-01', purchase_price = 30000000 WHERE id = ?1", params![FLAT]).unwrap();
    crate::assets::write_valuation(&mut conn, CAR, None, "2026-05-01", 4000000, "2026-12-31").unwrap();
    let type_id: i64 = conn.query_row("SELECT id FROM investment_types ORDER BY sort_order LIMIT 1", [], |r| r.get(0)).unwrap();
    let type_name: String = conn.query_row("SELECT name FROM investment_types WHERE id = ?1", params![type_id], |r| r.get(0)).unwrap();
    let input = crate::investments::InvestmentInput {
        name: "Invented bonds".into(),
        investment_type_id: Some(type_id),
        currency: "PLN".into(),
        notes: String::new(),
        account_id: Some(1),
        pair_account_id: None,
        date: Some("2026-03-10".into()),
        amount: Some(50000),
        amount_to: None,
    };
    crate::investments::create_investment_in(&mut conn, &input, "2026-12-31").unwrap();
    let loan: crate::loans::LoanInput = serde_json::from_value(serde_json::json!({
        "direction": "borrowed", "counterparty": "Lender", "amount": 200000, "date": "2026-04-01", "account_id": 1
    }))
    .unwrap();
    crate::loans::create_loan_in(&mut conn, &loan, "2026-12-31").unwrap();

    let sheets = workbook(&conn, "Invented", "2026-01-01", "2026-11-30").unwrap();
    let card = crate::net_worth::query_parts(&conn, "2026-11-30").unwrap();
    let block = block_after(&sheets, "Majątek netto na koniec okresu");
    assert_eq!(block[0], &vec![xlsx::header("Część"), xlsx::header("Kwota"), xlsx::header("Udział")]);
    assert_eq!(block[block.len() - 2], &vec![xlsx::bold("Majątek netto"), xlsx::bold_amount(card.total)]);
    assert_eq!(block[block.len() - 1], &vec![xlsx::text("Środki"), xlsx::amount(card.funds)]);
    assert_eq!(card.funds, crate::net_worth::funds(&conn, "2026-11-30").unwrap().0);
    assert_eq!(card.total, net_worth(&conn, "2026-11-30").unwrap().0);
    let labels: Vec<Cell> = block[1..block.len() - 2].iter().map(|row| row[0].clone()).collect();
    assert_eq!(
        labels,
        ["Konta bieżące", "Nieruchomości", &format!("Inwestycje: {type_name}"), "Pozostały majątek", "Pożyczki otrzymane"].map(xlsx::text).to_vec()
    );
    let amounts: Vec<Cell> = block[1..block.len() - 2].iter().map(|row| row[1].clone()).collect();
    let expected: Vec<Cell> = card.parts.iter().map(|p| xlsx::amount(p.amount)).collect();
    assert_eq!(amounts, expected);
    let shares: Vec<Cell> = block[1..block.len() - 2].iter().map(|row| row[2].clone()).collect();
    let expected: Vec<Cell> = card.parts.iter().map(|p| p.share.map_or(Cell::Empty, |s| Cell::Number(s, xlsx::PERCENT))).collect();
    assert_eq!(shares, expected);
    assert_eq!(shares[4], Cell::Empty);

    let titles: Vec<&Cell> = sheets[0].rows.iter().filter_map(|r| r.first()).collect();
    let change = titles.iter().position(|c| **c == xlsx::text("Zmiana majątku netto")).unwrap();
    let block_title = titles.iter().position(|c| **c == xlsx::bold("Majątek netto na koniec okresu")).unwrap();
    let months = titles.iter().position(|c| **c == xlsx::bold("Miesiące")).unwrap();
    assert!(change < block_title && block_title < months);
}

#[test]
fn the_investments_block_shows_each_investment_held_in_the_period() {
    let mut conn = setup();
    let type_id: i64 = conn.query_row("SELECT id FROM investment_types ORDER BY sort_order LIMIT 1", [], |r| r.get(0)).unwrap();
    let type_name: String = conn.query_row("SELECT name FROM investment_types WHERE id = ?1", params![type_id], |r| r.get(0)).unwrap();
    let investment = |name: &str, date: &str, amount: i64| crate::investments::InvestmentInput {
        name: name.into(),
        investment_type_id: Some(type_id),
        currency: "PLN".into(),
        notes: String::new(),
        account_id: Some(1),
        pair_account_id: None,
        date: Some(date.into()),
        amount: Some(amount),
        amount_to: None,
    };
    let today = "2026-12-31";
    let id = crate::investments::create_investment_in(&mut conn, &investment("Invented bonds", "2026-03-01", 1_000_000), today).unwrap();
    crate::investments::create_investment_in(&mut conn, &investment("Later fund", "2026-10-15", 50_000), today).unwrap();
    let trade = |date: &str, amount: i64| crate::investments::TradeInput { account_id: 1, date: date.into(), amount, amount_to: None, all: false };
    crate::investments::buy_in(&mut conn, id, &trade("2026-04-10", 200_000), today).unwrap();
    crate::assets::write_valuation(&mut conn, id, None, "2026-06-30", 1_300_000, today).unwrap();
    crate::investments::sell_in(&mut conn, id, &trade("2026-08-05", 150_000), today).unwrap();
    add(&conn, "income", "2026-09-01", 1, 1.0, &[(SALARY, 20_000, Some(id))]);

    let sheets = workbook(&conn, "Invented", "2026-04-01", "2026-09-30").unwrap();
    let titles: Vec<&Cell> = sheets[0].rows.iter().filter_map(|r| r.first()).collect();
    assert!(!titles.contains(&&xlsx::bold("Inwestycje")));
    assert!(analysis(&conn, "2026-04-01", "2026-09-30").unwrap().investments.is_empty());

    write_setting(&conn, "module_investments", "1").unwrap();
    let found = analysis(&conn, "2026-04-01", "2026-09-30").unwrap();
    let expected = InvestmentRow {
        name: "Invented bonds".into(),
        type_name: type_name.clone(),
        currency: "PLN".into(),
        value_start: 1_000_000,
        paid_in: 200_000,
        withdrawn: 150_000,
        income: 20_000,
        value_end: 1_150_000,
        gain: 120_000,
    };
    assert_eq!(found.investments, vec![expected]);
    let row = &found.investments[0];
    assert_eq!(row.gain, row.value_end - row.value_start - row.paid_in + row.withdrawn + row.income);

    let sheets = workbook(&conn, "Invented", "2026-04-01", "2026-09-30").unwrap();
    let block = block_after(&sheets, "Inwestycje");
    assert_eq!(
        block[0],
        &["Inwestycja", "Typ", "Waluta", "Wartość na początku", "Wpłacono", "Wypłacono", "Przychody", "Wartość na końcu", "Zysk w okresie"].map(xlsx::header).to_vec()
    );
    assert_eq!(
        block[1],
        &vec![
            xlsx::text("Invented bonds"),
            xlsx::text(type_name),
            xlsx::text("PLN"),
            xlsx::amount(1_000_000),
            xlsx::amount(200_000),
            xlsx::amount(150_000),
            xlsx::amount(20_000),
            xlsx::amount(1_150_000),
            xlsx::amount(120_000),
        ]
    );
    assert_eq!(block.len(), 2);
    let worth = titles_index(&sheets, &xlsx::bold("Majątek netto na koniec okresu"));
    let investments = titles_index(&sheets, &xlsx::bold("Inwestycje"));
    let months = titles_index(&sheets, &xlsx::bold("Miesiące"));
    assert!(worth < investments && investments < months);

    let year = analysis(&conn, "2026-01-01", "2026-12-31").unwrap();
    assert_eq!(year.investments.len(), 2);
    let later = &year.investments[1];
    assert_eq!((later.name.as_str(), later.value_start, later.paid_in, later.value_end, later.gain), ("Later fund", 0, 50_000, 50_000, 0));
}

fn titles_index(sheets: &[Sheet], title: &Cell) -> usize {
    sheets[0].rows.iter().position(|row| row.first() == Some(title)).unwrap()
}

#[test]
fn the_net_worth_at_the_end_is_taken_today_when_the_range_ends_later() {
    let conn = setup();
    year_of_data(&conn);
    let found = analysis_on(&conn, "2026-01-01", "2026-12-31", "2026-11-15").unwrap();
    assert_eq!(found.worth_date, "2026-11-15");
    assert_eq!(found.worth_end, net_worth(&conn, "2026-11-15").unwrap().0);
    assert_ne!(found.worth_end, net_worth(&conn, "2026-12-31").unwrap().0);
    assert_eq!(found.worth_parts.total, found.worth_end);
    let sheets = workbook_on(&conn, "Invented", "2026-01-01", "2026-12-31", "2026-11-15").unwrap();
    let title = sheets[0].rows.iter().find(|row| row.first() == Some(&xlsx::bold("Majątek netto na koniec okresu"))).unwrap();
    assert_eq!(title.get(1), Some(&xlsx::text("15.11.2026")));
    let past = analysis_on(&conn, "2026-01-01", "2026-06-30", "2026-11-15").unwrap();
    assert_eq!(past.worth_date, "2026-06-30");
    let sheets = workbook_on(&conn, "Invented", "2026-01-01", "2026-06-30", "2026-11-15").unwrap();
    let title = sheets[0].rows.iter().find(|row| row.first() == Some(&xlsx::bold("Majątek netto na koniec okresu"))).unwrap();
    assert_eq!(title.len(), 1);
}

fn trip_sheet(sheets: &[Sheet]) -> &Sheet {
    sheets.iter().find(|s| s.name == "Podróże").unwrap()
}

fn base_total(row: &[Cell]) -> i64 {
    match row[7] {
        Cell::Number(value, _) => (value * 100.0).round() as i64,
        _ => panic!("no amount in {row:?}"),
    }
}

#[test]
fn the_trips_sheet_lists_every_cost_and_its_total_equals_the_trip_page() {
    let conn = setup();
    year_of_data(&conn);
    assert!(workbook(&conn, "Invented", "2026-01-01", "2026-12-31").unwrap().iter().all(|s| s.name != "Podróże"));
    let trip = crate::trips::insert_trip(
        &conn,
        &crate::trips::TripInput { name: "Lisbon".into(), destination: String::new(), description: String::new(), start_date: Some("2026-05-10".into()), end_date: Some("2026-05-17".into()), people: 2, participants: None },
    )
    .unwrap();
    let trip_food: i64 = conn.query_row("SELECT id FROM categories WHERE scope = 'trip' AND name = 'Jedzenie'", [], |r| r.get(0)).unwrap();
    let id = add(&conn, "expense", "2026-05-12", 2, 4.0, &[(trip_food, 5_000, None)]);
    conn.execute_batch(&format!(
        "UPDATE transaction_lines SET trip_id = {trip} WHERE transaction_id = {id};
         INSERT INTO trip_participants (id, trip_id, name, is_me, sort_order) VALUES (21, {trip}, 'Me', 1, 0), (22, {trip}, 'Ana', 0, 1);"
    ))
    .unwrap();
    let before = workbook(&conn, "Invented", "2026-01-01", "2026-12-31").unwrap();
    conn.execute_batch(&format!(
        "INSERT INTO trip_costs (id, trip_id, date, description, category_id, amount, currency, rate_to_base, paid_by) VALUES (1, {trip}, '2026-05-13', 'Hotel', {trip_food}, 30000, 'PLN', 1.0, 22);
         INSERT INTO trip_cost_shares (trip_cost_id, participant_id, amount) VALUES (1, 21, 10000), (1, 22, 20000);
         INSERT INTO trip_settlements (trip_id, from_participant, to_participant, date, amount, currency, rate_to_base) VALUES ({trip}, 22, 21, '2026-05-20', 4500, 'PLN', 1.0);"
    ))
    .unwrap();
    let sheets = workbook(&conn, "Invented", "2026-01-01", "2026-12-31").unwrap();
    assert_eq!(sheets[0].rows, before[0].rows);
    assert_eq!(sheets[1].rows, before[1].rows);
    let rows = &trip_sheet(&sheets).rows;
    assert_eq!(rows.len(), 8);
    assert_eq!(rows[5], vec![xlsx::bold("Zwroty")]);
    assert_eq!(rows[7][..5], [xlsx::text("Lisbon"), xlsx::date("2026-05-20"), xlsx::text("Ana"), xlsx::text("Me"), Cell::Number(45.0, AMOUNT)]);
    let detail = serde_json::to_value(crate::trips::query_trip(&conn, trip).unwrap()).unwrap();
    assert_eq!(base_total(&rows[3]), detail["total"].as_i64().unwrap());
    assert_eq!(base_total(&rows[1]) + base_total(&rows[2]), base_total(&rows[3]));
    assert_eq!((&rows[1][4], &rows[1][8], &rows[1][9]), (&xlsx::text("Z konta"), &xlsx::text("tak"), &xlsx::text("Me")));
    assert_eq!((&rows[2][4], &rows[2][8], &rows[2][9], &rows[2][10]), (&xlsx::text("Poza kontami"), &xlsx::text("nie"), &xlsx::text("Ana"), &xlsx::text("Me 100,00; Ana 200,00")));
    assert_eq!(rows[3][0], xlsx::bold("Razem: Lisbon"));
    let transactions = &sheets[1].rows;
    let tagged = transactions.iter().find(|row| row[0] == xlsx::date("2026-05-12")).unwrap();
    assert_eq!((&tagged[12], &tagged[18]), (&xlsx::text("podróż"), &xlsx::text("Lisbon")));
}
