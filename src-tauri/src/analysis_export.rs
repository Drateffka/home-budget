use crate::assets::valid_date;
use crate::commands::{
    BOOKING, Db, LineFilter, Res, dated_flow, err, month_end, net_worth, investments_on, properties_on, query_category_months, read_settings, shift_month, vehicles_on,
    with_conn,
};
use crate::profiles::{FileChoice, e2e_dialog_path, file_dialog, load_registry};
use crate::vehicles::detail::{average_months, cost_per_km, distance_between, monthly_average};
use crate::vehicles::fuel::fuel_between;
use crate::net_worth::{NetWorthPart, NetWorthParts};
use crate::{dates, db, maintenance};
use rusqlite::{Connection, params};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager, State};
use xlsx::{Cell, Sheet, amount, bold, bold_amount, date, header, number, text};

mod trips_sheet;
pub mod xlsx;

const EXTENSION: &str = "xlsx";

#[derive(Debug, Clone, PartialEq)]
pub struct MonthRow {
    pub month: String,
    pub income: i64,
    pub operating: i64,
    pub capital: i64,
    pub net_worth: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GridRow {
    pub name: String,
    pub values: Vec<i64>,
    pub total: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PropertyRow {
    pub name: String,
    pub income: i64,
    pub costs: i64,
    pub capital: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VehicleRow {
    pub name: String,
    pub costs: i64,
    pub average: i64,
    pub km: Option<i64>,
    pub cost_per_km: Option<f64>,
    pub litres: f64,
    pub consumption: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct InvestmentRow {
    pub name: String,
    pub type_name: String,
    pub currency: String,
    pub value_start: i64,
    pub paid_in: i64,
    pub withdrawn: i64,
    pub income: i64,
    pub value_end: i64,
    pub gain: i64,
}

#[derive(Debug)]
pub struct Analysis {
    pub from: String,
    pub to: String,
    pub months: Vec<MonthRow>,
    pub worth_start: i64,
    pub worth_end: i64,
    pub worth_date: String,
    pub invested: Option<i64>,
    pub worth_parts: NetWorthParts,
    pub investments: Vec<InvestmentRow>,
    pub by_category: Vec<(String, i64)>,
    pub expenses: Vec<GridRow>,
    pub income: Vec<GridRow>,
    pub properties: Vec<PropertyRow>,
    pub vehicles: Vec<VehicleRow>,
}

struct Texts {
    period: &'static str,
    base_currency: &'static str,
    totals: &'static str,
    income: &'static str,
    expenses: &'static str,
    operating: &'static str,
    capital: &'static str,
    result: &'static str,
    average_savings_rate: &'static str,
    invested: &'static str,
    worth_start: &'static str,
    worth_end: &'static str,
    worth_change: &'static str,
    worth_parts: &'static str,
    part: &'static str,
    net_worth: &'static str,
    funds: &'static str,
    account_types: [&'static str; 5],
    lent: &'static str,
    borrowed: &'static str,
    investments: &'static str,
    other_assets: &'static str,
    leasing: &'static str,
    no_type: &'static str,
    investment_columns: [&'static str; 9],
    months: &'static str,
    month: &'static str,
    savings_rate: &'static str,
    worth_month_end: &'static str,
    by_category: &'static str,
    category: &'static str,
    amount: &'static str,
    share: &'static str,
    expense_grid: &'static str,
    income_grid: &'static str,
    total: &'static str,
    properties: &'static str,
    property: &'static str,
    operating_costs: &'static str,
    vehicles: &'static str,
    vehicle: &'static str,
    costs: &'static str,
    average: &'static str,
    km: &'static str,
    cost_per_km: &'static str,
    litres: &'static str,
    consumption: &'static str,
    property_suffix: &'static str,
    vehicle_suffix: &'static str,
    summary_sheet: &'static str,
    transactions_sheet: &'static str,
    columns: [&'static str; 19],
    kinds: [&'static str; 6],
    classes: [&'static str; 2],
    lists: [&'static str; 4],
    yes_no: [&'static str; 2],
    month_names: [&'static str; 12],
    trips_sheet: &'static str,
    trip_columns: [&'static str; 11],
    trip_kinds: [&'static str; 2],
    trip_total: &'static str,
    trip_me: &'static str,
    trip_split_people: &'static str,
    trip_repayments: &'static str,
    repayment_columns: [&'static str; 7],
}

const PL: Texts = Texts {
    period: "Okres",
    base_currency: "Waluta bazowa",
    totals: "Podsumowanie okresu",
    income: "Przychody",
    expenses: "Wydatki",
    operating: "Wydatki (bieżące)",
    capital: "Nakłady inwestycyjne",
    result: "Bilans",
    average_savings_rate: "Średnia stopa oszczędności",
    invested: "Zainwestowano",
    worth_start: "Majątek netto na początku",
    worth_end: "Majątek netto na końcu",
    worth_change: "Zmiana majątku netto",
    worth_parts: "Majątek netto na koniec okresu",
    part: "Część",
    net_worth: "Majątek netto",
    funds: "Środki",
    account_types: ["Konta bieżące", "Karty kredytowe", "Oszczędności", "Gotówka", "Konta inwestycyjne"],
    lent: "Pożyczki udzielone",
    borrowed: "Pożyczki otrzymane",
    investments: "Inwestycje",
    other_assets: "Pozostały majątek",
    leasing: "Leasing do spłaty",
    no_type: "Bez typu",
    investment_columns: ["Inwestycja", "Typ", "Waluta", "Wartość na początku", "Wpłacono", "Wypłacono", "Przychody", "Wartość na końcu", "Zysk w okresie"],
    months: "Miesiące",
    month: "Miesiąc",
    savings_rate: "Stopa oszczędności",
    worth_month_end: "Majątek netto na koniec",
    by_category: "Wydatki według kategorii",
    category: "Kategoria",
    amount: "Kwota",
    share: "Udział",
    expense_grid: "Wydatki: kategoria × miesiąc",
    income_grid: "Przychody: kategoria × miesiąc",
    total: "Razem",
    properties: "Nieruchomości",
    property: "Nieruchomość",
    operating_costs: "Koszty bieżące",
    vehicles: "Pojazdy",
    vehicle: "Pojazd",
    costs: "Koszty",
    average: "Średnio / mies.",
    km: "Przejechane km",
    cost_per_km: "Koszt / km",
    litres: "Litry",
    consumption: "Spalanie / 100 km",
    property_suffix: "nieruchomości",
    vehicle_suffix: "pojazdy",
    summary_sheet: "Podsumowanie",
    transactions_sheet: "Transakcje",
    columns: [
        "Data",
        "Rodzaj",
        "Opis",
        "Konto",
        "Waluta konta",
        "Kwota w walucie konta",
        "Kurs",
        "Kwota ({base})",
        "Zwrócono ({base})",
        "Kwota netto ({base})",
        "Kategoria",
        "Klasa",
        "Lista",
        "Nieruchomość lub pojazd",
        "Litry",
        "Przebieg",
        "Do pełna",
        "Konto docelowe",
        "Podróż",
    ],
    kinds: ["Wydatek", "Przychód", "Transfer", "Zakup nieruchomości", "Sprzedaż nieruchomości", "Umorzenie pożyczki"],
    classes: ["bieżący", "inwestycyjny"],
    lists: ["ogólna", "nieruchomość", "pojazd", "podróż"],
    yes_no: ["tak", "nie"],
    month_names: ["sty", "lut", "mar", "kwi", "maj", "cze", "lip", "sie", "wrz", "paź", "lis", "gru"],
    trips_sheet: "Podróże",
    trip_columns: ["Podróż", "Data", "Opis", "Kategoria", "Skąd", "Kwota", "Waluta", "Kwota ({base})", "Liczone w wydatkach", "Zapłacił", "Podział"],
    trip_kinds: ["Z konta", "Poza kontami"],
    trip_total: "Razem: {name}",
    trip_me: "Ja",
    trip_split_people: "{n} z {total} osób",
    trip_repayments: "Zwroty",
    repayment_columns: ["Podróż", "Data", "Kto oddał", "Komu", "Kwota", "Waluta", "Konto"],
};

const EN: Texts = Texts {
    period: "Period",
    base_currency: "Base currency",
    totals: "Period summary",
    income: "Income",
    expenses: "Expenses",
    operating: "Expenses (operating)",
    capital: "Capital outlays",
    result: "Result",
    average_savings_rate: "Average savings rate",
    invested: "Invested",
    worth_start: "Net worth at the start",
    worth_end: "Net worth at the end",
    worth_change: "Net worth change",
    worth_parts: "Net worth at the end of the period",
    part: "Part",
    net_worth: "Net worth",
    funds: "Cash",
    account_types: ["Current accounts", "Credit cards", "Savings", "Cash", "Investment accounts"],
    lent: "Loans given",
    borrowed: "Loans received",
    investments: "Investments",
    other_assets: "Other assets",
    leasing: "Leasing still owed",
    no_type: "No type",
    investment_columns: ["Investment", "Type", "Currency", "Value at start", "Paid in", "Withdrawn", "Income", "Value at end", "Gain in period"],
    months: "Months",
    month: "Month",
    savings_rate: "Savings rate",
    worth_month_end: "Net worth at month end",
    by_category: "Expenses by category",
    category: "Category",
    amount: "Amount",
    share: "Share",
    expense_grid: "Expenses: category × month",
    income_grid: "Income: category × month",
    total: "Total",
    properties: "Properties",
    property: "Property",
    operating_costs: "Operating costs",
    vehicles: "Vehicles",
    vehicle: "Vehicle",
    costs: "Costs",
    average: "Average / month",
    km: "Distance km",
    cost_per_km: "Cost / km",
    litres: "Litres",
    consumption: "Consumption / 100 km",
    property_suffix: "property",
    vehicle_suffix: "vehicles",
    summary_sheet: "Summary",
    transactions_sheet: "Transactions",
    columns: [
        "Date",
        "Kind",
        "Description",
        "Account",
        "Account currency",
        "Amount in account currency",
        "Rate",
        "Amount ({base})",
        "Refunded ({base})",
        "Net amount ({base})",
        "Category",
        "Class",
        "List",
        "Property or vehicle",
        "Litres",
        "Odometer",
        "Full tank",
        "Target account",
        "Trip",
    ],
    kinds: ["Expense", "Income", "Transfer", "Property purchase", "Property sale", "Loan forgiveness"],
    classes: ["operating", "capital"],
    lists: ["general", "property", "vehicle", "trip"],
    yes_no: ["yes", "no"],
    month_names: ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"],
    trips_sheet: "Trips",
    trip_columns: ["Trip", "Date", "Description", "Category", "Source", "Amount", "Currency", "Amount ({base})", "Counted in expenses", "Paid by", "Split"],
    trip_kinds: ["From an account", "Outside accounts"],
    trip_total: "Total: {name}",
    trip_me: "Me",
    trip_split_people: "{n} of {total} people",
    trip_repayments: "Repayments",
    repayment_columns: ["Trip", "Date", "Paid back by", "To", "Amount", "Currency", "Account"],
};

pub(crate) fn file_name(profile: &str, from: &str, to: &str) -> String {
    let cleaned: String = format!("{profile} {from} {to}").chars().map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { '_' } else { c }).collect();
    format!("{}.{EXTENSION}", cleaned.trim_end_matches(['.', ' ']))
}

pub(crate) fn ensure_period(from: &str, to: &str) -> Res<()> {
    if !valid_date(from) || !valid_date(to) || to < from {
        return Err("invalid_period".into());
    }
    Ok(())
}

fn period_months(from: &str, to: &str) -> Vec<String> {
    let mut months = vec![from[..7].to_string()];
    while months[months.len() - 1].as_str() < &to[..7] {
        let next = shift_month(&months[months.len() - 1], 1);
        months.push(next);
    }
    months
}

fn grid(conn: &Connection, from: &str, to: &str, months: &[String], kind: &str, suffixes: (&str, &str)) -> rusqlite::Result<Vec<GridRow>> {
    let mut stmt = conn.prepare(
        "SELECT c.id, c.name, c.scope, v.month, SUM(v.base_amount)
         FROM line_values v JOIN categories c ON c.id = v.category_id
         WHERE v.date BETWEEN ?1 AND ?2 AND c.kind = ?3
         GROUP BY c.id, v.month
         ORDER BY CASE c.scope WHEN 'general' THEN 0 WHEN 'property' THEN 1 ELSE 2 END, c.sort_order, c.id, v.month",
    )?;
    let cells: Vec<(i64, String, String, String, i64)> =
        stmt.query_map(params![from, to, kind], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?.collect::<rusqlite::Result<_>>()?;
    let mut rows: Vec<(i64, GridRow)> = Vec::new();
    for (id, name, scope, month, total) in cells {
        if rows.last().is_none_or(|(last, _)| *last != id) {
            let name = match scope.as_str() {
                "property" => format!("{name} ({})", suffixes.0),
                "vehicle" => format!("{name} ({})", suffixes.1),
                _ => name,
            };
            rows.push((id, GridRow { name, values: vec![0; months.len()], total: 0 }));
        }
        let (_, row) = rows.last_mut().expect("row pushed above");
        if let Some(index) = months.iter().position(|m| *m == month) {
            row.values[index] += total;
        }
        row.total += total;
    }
    Ok(rows.into_iter().map(|(_, row)| row).collect())
}

fn property_rows(conn: &Connection, from: &str, to: &str) -> rusqlite::Result<Vec<PropertyRow>> {
    conn.prepare(&format!(
        "SELECT a.name,
            COALESCE(SUM(CASE WHEN v.category_kind = 'income' THEN v.base_amount END), 0),
            COALESCE(SUM(CASE WHEN v.category_kind = 'expense' AND v.expense_class = 'operating' THEN v.base_amount END), 0),
            COALESCE(SUM(CASE WHEN v.category_kind = 'expense' AND v.expense_class = 'capital' THEN v.base_amount END), 0)
         FROM assets a
         LEFT JOIN line_values v ON v.asset_id = a.id AND v.date BETWEEN ?1 AND ?2
         WHERE a.id IN (SELECT id FROM assets WHERE {}) AND (a.archived_at IS NULL OR substr(a.archived_at, 1, 10) >= ?1)
         GROUP BY a.id
         ORDER BY a.name, a.id",
        crate::property_categories::IS_PROPERTY_ASSET
    ))?
    .query_map(params![from, to], |r| Ok(PropertyRow { name: r.get(0)?, income: r.get(1)?, costs: r.get(2)?, capital: r.get(3)? }))?
    .collect()
}

fn vehicle_rows(conn: &Connection, from: &str, to: &str, today: &str) -> rusqlite::Result<Vec<VehicleRow>> {
    let vehicles: Vec<(i64, String)> = conn
        .prepare(&format!(
            "SELECT id, name FROM assets WHERE {} AND (archived_at IS NULL OR substr(archived_at, 1, 10) >= ?1) ORDER BY name, id",
            crate::vehicles::categories::IS_VEHICLE_ASSET
        ))?
        .query_map(params![from], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut rows = Vec::new();
    for (asset_id, name) in vehicles {
        let costs: i64 = conn.query_row(
            "SELECT COALESCE(SUM(base_amount), 0) FROM line_values
             WHERE asset_id = ?1 AND date BETWEEN ?2 AND ?3 AND category_kind = 'expense' AND expense_class = 'operating'",
            params![asset_id, from, to],
            |r| r.get(0),
        )?;
        let months = average_months(conn, asset_id, &from[..7], &to[..7], today)?;
        let distance = distance_between(conn, asset_id, from, to)?;
        let (litres, consumption) = fuel_between(conn, asset_id, from, to)?;
        rows.push(VehicleRow {
            name,
            costs,
            average: monthly_average(costs, months),
            km: distance.km,
            cost_per_km: cost_per_km(costs, &distance),
            litres,
            consumption,
        });
    }
    Ok(rows)
}

#[cfg(test)]
pub(crate) fn analysis(conn: &Connection, from: &str, to: &str) -> rusqlite::Result<Analysis> {
    analysis_on(conn, from, to, to)
}

pub(crate) fn analysis_on(conn: &Connection, from: &str, to: &str, today: &str) -> rusqlite::Result<Analysis> {
    let worth_date = to.min(today).max(from).to_string();
    let months = period_months(from, to);
    let mut month_rows = Vec::new();
    for month in &months {
        let (income, operating, capital) = dated_flow(conn, month, from, to)?;
        let end = month_end(month).min(to.to_string());
        month_rows.push(MonthRow { month: month.clone(), income, operating, capital, net_worth: net_worth(conn, &end)?.0 });
    }
    let mut by_category: Vec<(i64, String, i64)> = Vec::new();
    for row in query_category_months(conn, &months[0], &months[months.len() - 1], &LineFilter::dates(from, to))? {
        if row.kind != "expense" {
            continue;
        }
        match by_category.iter_mut().find(|(id, _, _)| *id == row.category_id) {
            Some(entry) => entry.2 += row.total,
            None => by_category.push((row.category_id, row.name, row.total)),
        }
    }
    by_category.retain(|(_, _, total)| *total > 0);
    by_category.sort_by(|a, b| b.2.cmp(&a.2).then(a.0.cmp(&b.0)));
    let polish = read_settings(conn)?.get("locale").map(String::as_str) != Some("en");
    let texts = if polish { &PL } else { &EN };
    let suffixes = (texts.property_suffix, texts.vehicle_suffix);
    Ok(Analysis {
        from: from.to_string(),
        to: to.to_string(),
        worth_start: net_worth(conn, &dates::add_days(from, -1))?.0,
        worth_end: net_worth(conn, &worth_date)?.0,
        worth_parts: crate::net_worth::query_parts(conn, &worth_date)?,
        worth_date,
        investments: if investments_on(conn)? { investment_rows(conn, from, to)? } else { Vec::new() },
        invested: if investments_on(conn)? { Some(crate::investments::invested_between(conn, from, to)?) } else { None },
        by_category: by_category.into_iter().map(|(_, name, total)| (name, total)).collect(),
        expenses: grid(conn, from, to, &months, "expense", suffixes)?,
        income: grid(conn, from, to, &months, "income", suffixes)?,
        properties: if properties_on(conn)? { property_rows(conn, from, to)? } else { Vec::new() },
        vehicles: if vehicles_on(conn)? { vehicle_rows(conn, from, to, today)? } else { Vec::new() },
        months: month_rows,
    })
}

fn investment_rows(conn: &Connection, from: &str, to: &str) -> rusqlite::Result<Vec<InvestmentRow>> {
    let before = crate::investments::query_investments(conn, &dates::add_days(from, -1))?.investments;
    let after = crate::investments::query_investments(conn, to)?.investments;
    let mut rows = Vec::new();
    for end in after {
        let start = before.iter().find(|i| i.id == end.id);
        let at_start = |pick: fn(&crate::investments::Investment) -> i64| start.map_or(0, pick);
        let row = InvestmentRow {
            name: end.name.clone(),
            type_name: end.type_name.clone().unwrap_or_default(),
            currency: end.currency.clone(),
            value_start: at_start(|i| i.value),
            paid_in: end.paid_in - at_start(|i| i.paid_in),
            withdrawn: end.withdrawn - at_start(|i| i.withdrawn),
            income: end.income - at_start(|i| i.income),
            value_end: end.value,
            gain: 0,
        };
        let gain = row.value_end - row.value_start - row.paid_in + row.withdrawn + row.income;
        if [row.value_start, row.paid_in, row.withdrawn, row.income, row.value_end].iter().any(|v| *v != 0) {
            rows.push(InvestmentRow { gain, ..row });
        }
    }
    Ok(rows)
}

fn ratio(part: i64, whole: i64) -> Option<f64> {
    (whole > 0).then(|| part as f64 / whole as f64)
}

fn amount_or_empty(minor: i64) -> Cell {
    if minor == 0 { Cell::Empty } else { amount(minor) }
}

fn display_date(iso: &str, polish: bool) -> String {
    if polish { format!("{}.{}.{}", &iso[8..10], &iso[5..7], &iso[..4]) } else { iso.to_string() }
}

fn grid_rows(rows: &mut Vec<Vec<Cell>>, title: &str, grid: &[GridRow], labels: &[String], texts: &Texts) {
    rows.push(vec![bold(title)]);
    let mut head = vec![header(texts.category)];
    head.extend(labels.iter().map(|l| header(l.as_str())));
    head.push(header(texts.total));
    rows.push(head);
    let mut totals = vec![0i64; labels.len()];
    for row in grid {
        let mut cells = vec![text(row.name.as_str())];
        for (i, value) in row.values.iter().enumerate() {
            totals[i] += value;
            cells.push(amount_or_empty(*value));
        }
        cells.push(amount(row.total));
        rows.push(cells);
    }
    let mut sum = vec![bold(texts.total)];
    sum.extend(totals.iter().map(|v| bold_amount(*v)));
    sum.push(bold_amount(totals.iter().sum()));
    rows.push(sum);
    rows.push(Vec::new());
}

fn part_label(part: &NetWorthPart, texts: &Texts) -> String {
    match part.kind.as_str() {
        "accounts" => {
            let account_type = part.account_type.as_deref().unwrap_or_default();
            match ["current", "credit_card", "savings", "cash", "investment"].iter().position(|t| *t == account_type) {
                Some(i) => texts.account_types[i].to_string(),
                None => account_type.to_string(),
            }
        }
        "lent" => texts.lent.into(),
        "properties" => texts.properties.into(),
        "investments" => texts.investments.into(),
        "other_assets" => texts.other_assets.into(),
        "borrowed" => texts.borrowed.into(),
        _ => texts.leasing.into(),
    }
}

fn worth_part_rows(rows: &mut Vec<Vec<Cell>>, worth: &NetWorthParts, date: Option<String>, texts: &Texts) {
    rows.push(match date {
        Some(date) => vec![bold(texts.worth_parts), text(date)],
        None => vec![bold(texts.worth_parts)],
    });
    rows.push(vec![header(texts.part), header(texts.amount), header(texts.share)]);
    let positive: i64 = worth.parts.iter().filter(|p| p.share.is_some()).map(|p| p.amount).sum();
    let share = |value: i64| if value > 0 && positive > 0 { number(Some(value as f64 / positive as f64), xlsx::PERCENT) } else { Cell::Empty };
    for part in &worth.parts {
        if part.kind == "investments" && !part.types.is_empty() {
            for t in &part.types {
                let name = if t.name.is_empty() { texts.no_type } else { t.name.as_str() };
                rows.push(vec![text(format!("{}: {name}", texts.investments)), amount(t.amount), share(t.amount)]);
            }
            continue;
        }
        let part_share = match part.share {
            Some(value) => number(Some(value), xlsx::PERCENT),
            None => Cell::Empty,
        };
        rows.push(vec![text(part_label(part, texts)), amount(part.amount), part_share]);
    }
    rows.push(vec![bold(texts.net_worth), bold_amount(worth.total)]);
    rows.push(vec![text(texts.funds), amount(worth.funds)]);
    rows.push(Vec::new());
}

fn summary_sheet(analysis: &Analysis, profile: &str, base: &str, texts: &Texts, polish: bool) -> Sheet {
    let a = analysis;
    let income: i64 = a.months.iter().map(|m| m.income).sum();
    let operating: i64 = a.months.iter().map(|m| m.operating).sum();
    let capital: i64 = a.months.iter().map(|m| m.capital).sum();
    let result = income - operating - capital;
    let single_year = a.from[..4] == a.to[..4];
    let short = |month: &str| {
        let name = texts.month_names[month[5..7].parse::<usize>().unwrap_or(1) - 1];
        if single_year { name.to_string() } else { format!("{name} {}", &month[..4]) }
    };
    let long = |month: &str| format!("{} {}", texts.month_names[month[5..7].parse::<usize>().unwrap_or(1) - 1], &month[..4]);

    let mut rows: Vec<Vec<Cell>> = vec![
        vec![bold(profile)],
        vec![text(texts.period), text(format!("{} – {}", display_date(&a.from, polish), display_date(&a.to, polish)))],
        vec![text(texts.base_currency), text(base)],
        Vec::new(),
        vec![bold(texts.totals)],
        vec![text(texts.income), amount(income)],
        vec![text(texts.operating), amount(operating)],
        vec![text(texts.capital), amount(capital)],
        vec![text(texts.result), amount(result)],
        vec![text(texts.average_savings_rate), number(ratio(result, income), xlsx::PERCENT)],
    ];
    if let Some(invested) = a.invested {
        rows.push(vec![text(texts.invested), amount(invested)]);
    }
    rows.extend([
        vec![text(texts.worth_start), amount(a.worth_start)],
        vec![text(texts.worth_end), amount(a.worth_end)],
        vec![text(texts.worth_change), amount(a.worth_end - a.worth_start)],
        Vec::new(),
    ]);
    worth_part_rows(&mut rows, &a.worth_parts, (a.worth_date != a.to).then(|| display_date(&a.worth_date, polish)), texts);
    if !a.investments.is_empty() {
        rows.push(vec![bold(texts.investments)]);
        rows.push(texts.investment_columns.map(header).to_vec());
        for i in &a.investments {
            let type_name = if i.type_name.is_empty() { texts.no_type } else { i.type_name.as_str() };
            rows.push(vec![
                text(i.name.as_str()),
                text(type_name),
                text(i.currency.as_str()),
                amount(i.value_start),
                amount(i.paid_in),
                amount(i.withdrawn),
                amount(i.income),
                amount(i.value_end),
                amount(i.gain),
            ]);
        }
        rows.push(Vec::new());
    }
    rows.extend([
        vec![bold(texts.months)],
        [texts.month, texts.income, texts.expenses, texts.capital, texts.result, texts.savings_rate, texts.worth_month_end].map(header).to_vec(),
    ]);
    for m in &a.months {
        let result = m.income - m.operating - m.capital;
        rows.push(vec![
            text(long(&m.month)),
            amount(m.income),
            amount(m.operating),
            amount(m.capital),
            amount(result),
            number(ratio(result, m.income), xlsx::PERCENT),
            amount(m.net_worth),
        ]);
    }
    rows.push(Vec::new());
    rows.push(vec![bold(texts.by_category)]);
    rows.push(vec![header(texts.category), header(texts.amount), header(texts.share)]);
    let category_sum: i64 = a.by_category.iter().map(|(_, total)| total).sum();
    for (name, total) in &a.by_category {
        rows.push(vec![text(name.as_str()), amount(*total), number(ratio(*total, category_sum), xlsx::PERCENT)]);
    }
    rows.push(Vec::new());
    let labels: Vec<String> = a.months.iter().map(|m| short(&m.month)).collect();
    grid_rows(&mut rows, texts.expense_grid, &a.expenses, &labels, texts);
    grid_rows(&mut rows, texts.income_grid, &a.income, &labels, texts);
    if !a.properties.is_empty() {
        rows.push(vec![bold(texts.properties)]);
        rows.push([texts.property, texts.income, texts.operating_costs, texts.result, texts.capital].map(header).to_vec());
        for p in &a.properties {
            rows.push(vec![text(p.name.as_str()), amount(p.income), amount(p.costs), amount(p.income - p.costs), amount(p.capital)]);
        }
        rows.push(Vec::new());
    }
    if !a.vehicles.is_empty() {
        rows.push(vec![bold(texts.vehicles)]);
        rows.push([texts.vehicle, texts.costs, texts.average, texts.km, texts.cost_per_km, texts.litres, texts.consumption].map(header).to_vec());
        for v in &a.vehicles {
            rows.push(vec![
                text(v.name.as_str()),
                amount(v.costs),
                amount(v.average),
                number(v.km.map(|km| km as f64), xlsx::WHOLE),
                number(v.cost_per_km.map(|c| c / 100.0), xlsx::DECIMAL),
                number(Some(v.litres), xlsx::DECIMAL),
                number(v.consumption, xlsx::ONE_DECIMAL),
            ]);
        }
    }
    while rows.last().is_some_and(Vec::is_empty) {
        rows.pop();
    }
    let mut widths = vec![34.0];
    widths.extend(std::iter::repeat_n(14.0, labels.len().max(8) + 1));
    Sheet { name: texts.summary_sheet.to_string(), widths, rows, table: false }
}

fn transactions_sheet(conn: &Connection, from: &str, to: &str, base: &str, texts: &Texts) -> rusqlite::Result<Sheet> {
    let mut rows = vec![texts.columns.map(|c| header(c.replace("{base}", base))).to_vec()];
    let mut stmt = conn.prepare(&format!(
        "SELECT t.date, t.kind, t.description, a.name, a.currency, COALESCE(l.amount, t.amount), t.rate_to_base,
                COALESCE((SELECT SUM(r.amount) FROM refund_lines r WHERE r.line_id = l.id), 0),
                c.name, c.kind, COALESCE(c.expense_class, 'operating'), c.scope, s.name,
                l.fuel_litres, l.odometer_km, l.full_tank, b.name,
                t.kind <> 'transfer' AND l.id IS NOT NULL AND l.to_account_id IS NULL,
                {BOOKING}, p.name
         FROM transactions t
         JOIN accounts a ON a.id = t.account_id
         LEFT JOIN transaction_lines l ON l.transaction_id = t.id
         LEFT JOIN categories c ON c.id = l.category_id
         LEFT JOIN assets s ON s.id = l.asset_id
         LEFT JOIN accounts b ON b.id = COALESCE(l.to_account_id, t.to_account_id)
         LEFT JOIN trips p ON p.id = l.trip_id
         WHERE t.date BETWEEN ?1 AND ?2
         ORDER BY t.date, t.id, l.id"
    ))?;
    let mut found = stmt.query(params![from, to])?;
    while let Some(r) = found.next()? {
        let kind: String = r.get(1)?;
        let sign = if kind == "expense" { -1 } else { 1 };
        let value: i64 = r.get(5)?;
        let rate: f64 = r.get(6)?;
        let refunded: i64 = r.get(7)?;
        let base_of = |minor: i64| (minor as f64 * rate).round() as i64;
        let category_kind: Option<String> = r.get(9)?;
        let class: String = r.get(10)?;
        let scope: Option<String> = r.get(11)?;
        let litres: Option<f64> = r.get(13)?;
        let odometer: Option<i64> = r.get(14)?;
        let full_tank: Option<bool> = r.get(15)?;
        let counted: bool = r.get(17)?;
        let booking: Option<String> = r.get(18)?;
        let fuel_line = litres.is_some() || odometer.is_some();
        rows.push(vec![
            date(&r.get::<_, String>(0)?),
            text(match kind.as_str() {
                _ if booking.as_deref() == Some("purchase") => texts.kinds[3],
                _ if booking.as_deref() == Some("sale") => texts.kinds[4],
                _ if booking.as_deref() == Some("forgiveness") => texts.kinds[5],
                "expense" => texts.kinds[0],
                "income" => texts.kinds[1],
                _ => texts.kinds[2],
            }),
            text(r.get::<_, String>(2)?),
            text(r.get::<_, String>(3)?),
            text(r.get::<_, String>(4)?),
            amount(sign * value),
            number(Some(rate), xlsx::RATE),
            amount(sign * base_of(value)),
            if refunded == 0 { Cell::Empty } else { amount(base_of(refunded)) },
            if counted { amount(sign * base_of(value - refunded)) } else { Cell::Empty },
            r.get::<_, Option<String>>(8)?.map(text).unwrap_or(Cell::Empty),
            match category_kind.as_deref() {
                Some("expense") => text(if class == "capital" { texts.classes[1] } else { texts.classes[0] }),
                _ => Cell::Empty,
            },
            match scope.as_deref() {
                Some("property") => text(texts.lists[1]),
                Some("vehicle") => text(texts.lists[2]),
                Some("trip") => text(texts.lists[3]),
                Some(_) => text(texts.lists[0]),
                None => Cell::Empty,
            },
            r.get::<_, Option<String>>(12)?.map(text).unwrap_or(Cell::Empty),
            number(litres, xlsx::DECIMAL),
            number(odometer.map(|km| km as f64), xlsx::WHOLE),
            if fuel_line { text(if full_tank == Some(true) { texts.yes_no[0] } else { texts.yes_no[1] }) } else { Cell::Empty },
            r.get::<_, Option<String>>(16)?.map(text).unwrap_or(Cell::Empty),
            r.get::<_, Option<String>>(19)?.map(text).unwrap_or(Cell::Empty),
        ]);
    }
    let widths = vec![12.0, 11.0, 28.0, 18.0, 10.0, 16.0, 9.0, 14.0, 14.0, 14.0, 18.0, 12.0, 12.0, 22.0, 9.0, 10.0, 9.0, 18.0, 18.0];
    Ok(Sheet { name: texts.transactions_sheet.to_string(), widths, rows, table: true })
}

#[cfg(test)]
pub(crate) fn workbook(conn: &Connection, profile: &str, from: &str, to: &str) -> Res<Vec<Sheet>> {
    workbook_on(conn, profile, from, to, to)
}

pub(crate) fn workbook_on(conn: &Connection, profile: &str, from: &str, to: &str, today: &str) -> Res<Vec<Sheet>> {
    ensure_period(from, to)?;
    let polish = read_settings(conn).map_err(err)?.get("locale").map(String::as_str) != Some("en");
    let texts = if polish { &PL } else { &EN };
    let base = db::base_currency(conn).map_err(err)?;
    let found = analysis_on(conn, from, to, today).map_err(err)?;
    let mut sheets = vec![summary_sheet(&found, profile, &base, texts, polish), transactions_sheet(conn, from, to, &base, texts).map_err(err)?];
    sheets.extend(trips_sheet::trips_sheet(conn, &base, texts, polish).map_err(err)?);
    Ok(sheets)
}

pub(crate) fn write_file(path: &Path, sheets: &[Sheet]) -> Res<()> {
    let file = std::fs::File::create(path).map_err(|e| format!("export_write_failed|{e}"))?;
    xlsx::write(file, sheets).map_err(|e| format!("export_write_failed|{e}"))?;
    Ok(())
}

fn active_profile_name(state: &State<'_, Db>) -> Res<String> {
    let id = state.active.lock().map_err(err)?.as_ref().map(|a| a.id.clone()).ok_or("no_profile")?;
    let registry = load_registry(&state.base)?;
    Ok(registry.profiles.into_iter().find(|p| p.id == id).map(|p| p.name).unwrap_or_default())
}

fn with_extension(path: PathBuf) -> PathBuf {
    if path.extension().is_some_and(|x| x.eq_ignore_ascii_case(EXTENSION)) { path } else { PathBuf::from(format!("{}.{EXTENSION}", path.to_string_lossy())) }
}

#[tauri::command]
pub async fn pick_analysis_path(app: AppHandle, state: State<'_, Db>, from: String, to: String) -> Res<Option<String>> {
    ensure_period(&from, &to)?;
    if let Some(path) = e2e_dialog_path() {
        return Ok(Some(path.to_string_lossy().into_owned()));
    }
    let name = file_name(&active_profile_name(&state)?, &from, &to);
    let directory = match app.path().download_dir() {
        Ok(downloads) if downloads.is_dir() => downloads,
        _ => maintenance::active_folder(&app, &state, "export")?,
    };
    let picked = file_dialog(&app, directory, ("Excel", &[EXTENSION]), FileChoice::Save(name))?.pop();
    Ok(picked.map(|path| with_extension(path).to_string_lossy().into_owned()))
}

#[tauri::command]
pub fn export_analysis(state: State<'_, Db>, from: String, to: String, path: String, today: String) -> Res<String> {
    let profile = active_profile_name(&state)?;
    let sheets = with_conn(&state, |conn| workbook_on(conn, &profile, &from, &to, &today))?;
    write_file(Path::new(&path), &sheets)?;
    Ok(path)
}

#[cfg(test)]
mod tests;
