use crate::commands::{Db, Deleted, Res, delete_with_undo, deleted_rows, err, with_conn, with_db};
use crate::dates;
use rusqlite::types::Value;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use tauri::State;

const KINDS: &[&str] = &["real_estate", "vehicle", "precious_metal", "securities", "other"];
const ROLES: &[&str] = &["own_use", "rental", "vehicle"];

#[derive(Serialize, Debug)]
pub struct Asset {
    id: i64,
    kind: String,
    role: String,
    name: String,
    purchase_date: Option<String>,
    purchase_price: Option<i64>,
    currency: String,
    notes: String,
    archived: bool,
    value: Option<i64>,
    value_date: Option<String>,
    disposal: Option<String>,
    disposed_on: Option<String>,
    sale_price: Option<i64>,
    sale_account_id: Option<i64>,
    sale_account_name: Option<String>,
    sale_currency: Option<String>,
    disposal_note: String,
    property_type_id: Option<i64>,
    property_type_name: Option<String>,
    purchase_account_id: Option<i64>,
    purchase_amount: Option<i64>,
}

#[derive(Deserialize)]
pub struct AssetInput {
    kind: String,
    role: String,
    name: String,
    purchase_date: Option<String>,
    purchase_price: Option<i64>,
    currency: String,
    notes: String,
    #[serde(default)]
    property_type_id: Option<i64>,
    #[serde(default)]
    purchase_account_id: Option<i64>,
    #[serde(default)]
    purchase_amount: Option<i64>,
}

pub(crate) fn query_assets(conn: &Connection, include_archived: bool) -> rusqlite::Result<Vec<Asset>> {
    let mut stmt = conn.prepare(
        "SELECT a.id, a.kind, a.role, a.name, a.purchase_date, a.purchase_price, a.currency, a.notes, a.archived_at IS NOT NULL,
                a.disposal, CASE WHEN a.disposal IS NOT NULL THEN substr(a.archived_at, 1, 10) END, a.sale_price, a.sale_account_id,
                acc.name, acc.currency, a.disposal_note, a.property_type_id, pt.name, pur.account_id, pur.amount
         FROM assets a LEFT JOIN accounts acc ON acc.id = a.sale_account_id LEFT JOIN property_types pt ON pt.id = a.property_type_id
              LEFT JOIN transactions pur ON pur.id = a.purchase_transaction_id
         WHERE ?1 OR a.archived_at IS NULL ORDER BY a.archived_at IS NOT NULL, a.name, a.id",
    )?;
    let rows = stmt.query_map(params![include_archived], |r| {
        Ok(Asset {
            id: r.get(0)?,
            kind: r.get(1)?,
            role: r.get(2)?,
            name: r.get(3)?,
            purchase_date: r.get(4)?,
            purchase_price: r.get(5)?,
            currency: r.get(6)?,
            notes: r.get(7)?,
            archived: r.get(8)?,
            value: None,
            value_date: None,
            disposal: r.get(9)?,
            disposed_on: r.get(10)?,
            sale_price: r.get(11)?,
            sale_account_id: r.get(12)?,
            sale_account_name: r.get(13)?,
            sale_currency: r.get(14)?,
            disposal_note: r.get(15)?,
            property_type_id: r.get(16)?,
            property_type_name: r.get(17)?,
            purchase_account_id: r.get(18)?,
            purchase_amount: r.get(19)?,
        })
    })?;
    let mut assets: Vec<Asset> = rows.collect::<rusqlite::Result<_>>()?;
    for asset in &mut assets {
        if let Some((value, date)) = asset_value(conn, asset.id, LAST_DATE)? {
            asset.value = Some(value);
            asset.value_date = Some(date);
        }
    }
    Ok(assets)
}

const LAST_DATE: &str = "9999-12-31";

fn purchase_valuation(conn: &Connection, asset_id: i64) -> rusqlite::Result<Option<(String, i64)>> {
    conn.query_row(
        "SELECT a.purchase_date, a.purchase_price FROM assets a
         WHERE a.id = ?1 AND a.kind IN ('real_estate', 'other') AND a.role IN ('rental', 'own_use')
           AND a.purchase_date IS NOT NULL AND a.purchase_price IS NOT NULL
           AND NOT EXISTS (SELECT 1 FROM asset_valuations v WHERE v.asset_id = a.id AND v.date = a.purchase_date AND v.source = 'manual')",
        params![asset_id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .optional()
}

pub fn asset_value(conn: &Connection, asset_id: i64, date: &str) -> rusqlite::Result<Option<(i64, String)>> {
    if let Some(value) = crate::investments::value_of_asset(conn, asset_id, date)? {
        return Ok(value);
    }
    let entered: Option<(String, i64)> = conn
        .query_row(
            "SELECT date, value FROM asset_valuations WHERE asset_id = ?1 AND source = 'manual' AND date <= ?2
             ORDER BY date DESC LIMIT 1",
            params![asset_id, date],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let purchase = purchase_valuation(conn, asset_id)?.filter(|(purchase_date, _)| purchase_date.as_str() <= date);
    let manual = match (entered, purchase) {
        (Some(entered), Some(purchase)) => Some(if purchase.0 > entered.0 { purchase } else { entered }),
        (entered, purchase) => entered.or(purchase),
    };
    let after = manual.as_ref().map_or("", |(manual_date, _)| manual_date.as_str());
    let changes: Vec<ValueChange> = value_changes(conn, asset_id, date)?.into_iter().filter(|change| change.counts_after(after)).collect();
    let added: i64 = changes.iter().map(|change| change.row.value).sum();
    let outlays_left: i64 = changes.iter().map(|change| change.outlays).sum();
    let last_change = changes.iter().map(|change| change.row.date.clone()).max();
    Ok(match (manual, last_change) {
        (Some((manual_date, value)), last_change) => Some((value + added, last_change.unwrap_or(manual_date))),
        (None, Some(last_change)) if outlays_left > 0 => Some((added, last_change)),
        (None, _) => None,
    })
}

#[derive(Serialize, Debug)]
pub struct Valuation {
    date: String,
    value: i64,
    source: String,
    line_id: Option<i64>,
    transaction_id: Option<i64>,
    description: Option<String>,
    category: Option<String>,
    refund_id: Option<i64>,
}

struct ValueChange {
    outlay_date: String,
    outlays: i64,
    row: Valuation,
}

impl ValueChange {
    fn counts_after(&self, valuation_date: &str) -> bool {
        self.outlay_date.as_str() >= valuation_date
    }
}

fn stored(date: String, value: i64, source: String) -> Valuation {
    Valuation { date, value, source, line_id: None, transaction_id: None, description: None, category: None, refund_id: None }
}

pub(crate) fn in_asset_currency(conn: &Connection, line: (i64, f64, &str), asset_currency: &str, date: &str) -> rusqlite::Result<Option<i64>> {
    let (amount, rate_to_base, account_currency) = line;
    if account_currency == asset_currency {
        return Ok(Some(amount));
    }
    let rate = crate::db::value_rate(conn, asset_currency, date)?;
    Ok(rate.map(|rate| (amount as f64 * rate_to_base / rate).round() as i64))
}

fn value_changes(conn: &Connection, asset_id: i64, until: &str) -> rusqlite::Result<Vec<ValueChange>> {
    let mut stmt = conn.prepare(
        "SELECT date, value FROM asset_valuations WHERE asset_id = ?1 AND source = 'capitalised' AND date <= ?2 ORDER BY date, value",
    )?;
    let mut found: Vec<ValueChange> = stmt
        .query_map(params![asset_id, until], |r| {
            Ok(ValueChange { outlay_date: r.get(0)?, outlays: 1, row: stored(r.get(0)?, r.get(1)?, "capitalised".into()) })
        })?
        .collect::<rusqlite::Result<_>>()?;
    let mut stmt = conn.prepare(
        "SELECT l.id, t.id, t.date, t.description, c.name, l.amount, t.rate_to_base, acc.currency, a.currency
         FROM transaction_lines l
         JOIN transactions t ON t.id = l.transaction_id
         JOIN accounts acc ON acc.id = t.account_id
         JOIN categories c ON c.id = l.category_id
         JOIN assets a ON a.id = l.asset_id
         WHERE l.asset_id = ?1 AND l.increases_asset_value = 1 AND l.to_account_id IS NULL AND t.kind = 'expense'
           AND c.kind = 'expense' AND c.expense_class = 'capital' AND t.date <= ?2
           AND a.kind IN ('real_estate', 'other') AND a.role IN ('rental', 'own_use')
         ORDER BY t.date, l.id",
    )?;
    let lines: Vec<(i64, i64, String, String, String, i64, f64, String, String)> = stmt
        .query_map(params![asset_id, until], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?))
        })?
        .collect::<rusqlite::Result<_>>()?;
    let mut refund_stmt = conn.prepare(
        "SELECT r.id, r.date, x.amount FROM refund_lines x JOIN refunds r ON r.id = x.refund_id
         WHERE x.line_id = ?1 AND r.date <= ?2 ORDER BY r.date, r.id",
    )?;
    for (line_id, transaction_id, date, description, category, amount, rate, account_currency, asset_currency) in lines {
        let value_of = |amount: i64| in_asset_currency(conn, (amount, rate, &account_currency), &asset_currency, &date);
        let row = |date: String, value: i64, source: &str, refund_id: Option<i64>| Valuation {
            date,
            value,
            source: source.into(),
            line_id: Some(line_id),
            transaction_id: Some(transaction_id),
            description: Some(description.clone()),
            category: Some(category.clone()),
            refund_id,
        };
        let Some(mut value) = value_of(amount)? else { continue };
        let mut left = amount;
        found.push(ValueChange { outlay_date: date.clone(), outlays: 1, row: row(date.clone(), value, "capitalised", None) });
        let refunds: Vec<(i64, String, i64)> =
            refund_stmt.query_map(params![line_id, until], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<_>>()?;
        for (refund_id, refund_date, refunded) in refunds {
            left -= refunded;
            let Some(value_left) = value_of(left)? else { continue };
            let outlays = if left == 0 { -1 } else { 0 };
            found.push(ValueChange { outlay_date: date.clone(), outlays, row: row(refund_date, value_left - value, "refund", Some(refund_id)) });
            value = value_left;
        }
    }
    Ok(found)
}

fn is_full_value(source: &str) -> bool {
    source != "capitalised" && source != "refund"
}

pub(crate) fn query_valuations(conn: &Connection, asset_id: i64) -> rusqlite::Result<Vec<Valuation>> {
    let mut stmt = conn.prepare("SELECT date, value FROM asset_valuations WHERE asset_id = ?1 AND source = 'manual'")?;
    let mut rows: Vec<Valuation> = stmt
        .query_map(params![asset_id], |r| Ok(stored(r.get(0)?, r.get(1)?, "manual".into())))?
        .collect::<rusqlite::Result<_>>()?;
    if let Some((date, value)) = purchase_valuation(conn, asset_id)? {
        rows.push(stored(date, value, "purchase".into()));
    }
    rows.extend(value_changes(conn, asset_id, LAST_DATE)?.into_iter().map(|change| change.row));
    rows.sort_by(|a, b| {
        b.date
            .cmp(&a.date)
            .then_with(|| is_full_value(&a.source).cmp(&is_full_value(&b.source)))
            .then_with(|| b.line_id.cmp(&a.line_id))
            .then_with(|| b.refund_id.cmp(&a.refund_id))
            .then_with(|| b.value.cmp(&a.value))
    });
    Ok(rows)
}

fn ensure_asset(conn: &Connection, asset_id: i64) -> Res<()> {
    let exists: bool = conn
        .query_row("SELECT EXISTS (SELECT 1 FROM assets WHERE id = ?1)", params![asset_id], |r| r.get(0))
        .map_err(err)?;
    if exists { Ok(()) } else { Err("not_found".into()) }
}

fn manual_exists(conn: &Connection, asset_id: i64, date: &str) -> Res<bool> {
    conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM asset_valuations WHERE asset_id = ?1 AND date = ?2 AND source = 'manual')",
        params![asset_id, date],
        |r| r.get(0),
    )
    .map_err(err)
}

pub(crate) fn write_valuation(conn: &mut Connection, asset_id: i64, original_date: Option<&str>, date: &str, value: i64, today: &str) -> Res<()> {
    ensure_asset(conn, asset_id)?;
    if !valid_date(date) {
        return Err("invalid_date".into());
    }
    if date > today {
        return Err("valuation_in_future".into());
    }
    if value < 0 {
        return Err("invalid_valuation_value".into());
    }
    crate::investments::ensure_valuation_allowed(conn, asset_id, date)?;
    if let Some(original) = original_date {
        if !manual_exists(conn, asset_id, original)? {
            return Err("not_found".into());
        }
    }
    if original_date != Some(date) && manual_exists(conn, asset_id, date)? {
        return Err("valuation_date_taken".into());
    }
    let tx = conn.transaction().map_err(err)?;
    if let Some(original) = original_date {
        tx.execute(
            "DELETE FROM asset_valuations WHERE asset_id = ?1 AND date = ?2 AND source = 'manual'",
            params![asset_id, original],
        )
        .map_err(err)?;
    }
    tx.execute(
        "INSERT INTO asset_valuations (asset_id, date, value, source, included_moves)
         VALUES (?1, ?2, ?3, 'manual', (SELECT COALESCE(SUM(m.delta), 0) FROM assets a JOIN account_movements m ON m.account_id = a.account_id AND m.date = ?2 WHERE a.id = ?1))",
        params![asset_id, date, value],
    )
    .map_err(err)?;
    tx.commit().map_err(err)
}

fn remove_valuation(conn: &mut Connection, asset_id: i64, date: &str) -> Res<Deleted> {
    let (value, included): (i64, i64) = conn
        .query_row(
            "SELECT value, included_moves FROM asset_valuations WHERE asset_id = ?1 AND date = ?2 AND source = 'manual'",
            params![asset_id, date],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(err)?
        .ok_or("not_found")?;
    conn.execute(
        "DELETE FROM asset_valuations WHERE asset_id = ?1 AND date = ?2 AND source = 'manual'",
        params![asset_id, date],
    )
    .map_err(err)?;
    let row = vec![Value::Integer(asset_id), Value::Text(date.to_string()), Value::Integer(value), Value::Text("manual".into()), Value::Integer(included)];
    Ok(deleted_rows("valuation", "asset_valuations", &["asset_id", "date", "value", "source", "included_moves"], vec![row]))
}

pub(crate) fn valid_date(date: &str) -> bool {
    let bytes = date.as_bytes();
    let shape = bytes.len() == 10
        && bytes.iter().enumerate().all(|(i, b)| if i == 4 || i == 7 { *b == b'-' } else { b.is_ascii_digit() });
    if !shape {
        return false;
    }
    let (year, month, day) = dates::parse(date);
    year >= 1000 && (1..=12).contains(&month) && day >= 1 && day <= dates::days_in_month(year, month)
}

fn validate_asset(conn: &Connection, id: Option<i64>, input: &AssetInput) -> Res<()> {
    if input.name.trim().is_empty() {
        return Err("name_required".into());
    }
    if !KINDS.contains(&input.kind.as_str()) {
        return Err("invalid_asset_kind".into());
    }
    if !ROLES.contains(&input.role.as_str()) || (input.kind == "vehicle") != (input.role == "vehicle") {
        return Err("invalid_asset_role".into());
    }
    if input.purchase_date.as_deref().is_some_and(|date| !valid_date(date)) {
        return Err("invalid_date".into());
    }
    if input.purchase_price.is_some_and(|price| price < 0) {
        return Err("invalid_purchase_price".into());
    }
    let currency_known: bool = conn
        .query_row("SELECT EXISTS (SELECT 1 FROM currencies WHERE code = ?1)", params![input.currency], |r| r.get(0))
        .map_err(err)?;
    if !currency_known {
        return Err("unknown_currency".into());
    }
    let wanted = input.name.trim().to_lowercase();
    let mut stmt = conn.prepare("SELECT id, name FROM assets").map_err(err)?;
    let rows = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))).map_err(err)?;
    for row in rows {
        let (other_id, other_name) = row.map_err(err)?;
        if Some(other_id) != id && other_name.trim().to_lowercase() == wanted {
            return Err("asset_name_taken".into());
        }
    }
    Ok(())
}

fn blank_to_none(value: &Option<String>) -> Option<&str> {
    value.as_deref().map(str::trim).filter(|v| !v.is_empty())
}

fn is_property(input: &AssetInput) -> bool {
    ["real_estate", "other"].contains(&input.kind.as_str()) && ["rental", "own_use"].contains(&input.role.as_str())
}

fn property_type_for(conn: &Connection, input: &AssetInput) -> Res<Option<i64>> {
    if !is_property(input) {
        return Ok(None);
    }
    match input.property_type_id {
        Some(id) if crate::property_types::type_exists(conn, id).map_err(err)? => Ok(Some(id)),
        Some(_) => Err("unknown_property_type".into()),
        None => Ok(Some(crate::property_types::default_type(conn).map_err(err)?.ok_or("property_type_required")?)),
    }
}

fn write_asset(conn: &Connection, id: Option<i64>, input: &AssetInput) -> Res<i64> {
    let mut input = AssetInput {
        kind: input.kind.clone(),
        role: input.role.clone(),
        name: input.name.trim().to_string(),
        purchase_date: blank_to_none(&input.purchase_date).map(String::from),
        purchase_price: input.purchase_price,
        currency: input.currency.clone(),
        notes: input.notes.trim().to_string(),
        property_type_id: input.property_type_id,
        purchase_account_id: input.purchase_account_id,
        purchase_amount: input.purchase_amount,
    };
    validate_asset(conn, id, &input)?;
    if let Some(id) = id {
        crate::investments::ensure_asset_keeps_pair(conn, id, &input.kind, &input.currency)?;
    }
    input.property_type_id = property_type_for(conn, &input)?;
    let saved = store_asset(conn, id, &input)?;
    write_purchase(conn, saved, &input)?;
    Ok(saved)
}

fn store_asset(conn: &Connection, id: Option<i64>, asset: &AssetInput) -> Res<i64> {
    match id {
        Some(id) => {
            let changed = conn
                .execute(
                    "UPDATE assets SET kind = ?2, role = ?3, name = ?4, purchase_date = ?5, purchase_price = ?6, currency = ?7, notes = ?8,
                            property_type_id = ?9
                     WHERE id = ?1",
                    params![
                        id,
                        asset.kind,
                        asset.role,
                        asset.name,
                        asset.purchase_date,
                        asset.purchase_price,
                        asset.currency,
                        asset.notes,
                        asset.property_type_id
                    ],
                )
                .map_err(err)?;
            if changed == 0 {
                return Err("not_found".into());
            }
            Ok(id)
        }
        None => {
            conn.execute(
                "INSERT INTO assets (kind, role, name, purchase_date, purchase_price, currency, notes, property_type_id, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, date('now', 'localtime'))",
                params![asset.kind, asset.role, asset.name, asset.purchase_date, asset.purchase_price, asset.currency, asset.notes, asset.property_type_id],
            )
            .map_err(err)?;
            Ok(conn.last_insert_rowid())
        }
    }
}

#[derive(Deserialize)]
pub struct DisposalInput {
    pub(crate) disposal: String,
    pub(crate) date: String,
    pub(crate) price: Option<i64>,
    pub(crate) account_id: Option<i64>,
    #[serde(default)]
    pub(crate) note: String,
}

pub(crate) fn booking_description(conn: &Connection, polish: &str, english: &str, name: &str) -> rusqlite::Result<String> {
    let in_english = crate::commands::read_settings(conn)?.get("locale").is_some_and(|v| v == "en");
    Ok(format!("{}: {name}", if in_english { english } else { polish }))
}

fn write_purchase(conn: &Connection, id: i64, asset: &AssetInput) -> Res<()> {
    let linked: Option<i64> =
        conn.query_row("SELECT purchase_transaction_id FROM assets WHERE id = ?1", params![id], |r| r.get(0)).map_err(err)?;
    let Some(account_id) = asset.purchase_account_id else {
        if let Some(transaction_id) = linked {
            conn.execute("UPDATE assets SET purchase_transaction_id = NULL WHERE id = ?1", params![id]).map_err(err)?;
            conn.execute("DELETE FROM transactions WHERE id = ?1", params![transaction_id]).map_err(err)?;
        }
        return Ok(());
    };
    if !is_property(asset) {
        return Err("invalid_asset_kind".into());
    }
    let date = asset.purchase_date.as_deref().ok_or("date_required")?;
    let price = asset.purchase_price.filter(|p| *p > 0).ok_or("purchase_price_required")?;
    let (currency, loan, archived): (String, bool, bool) = conn
        .query_row("SELECT currency, type = 'loan', archived_at IS NOT NULL FROM accounts WHERE id = ?1", params![account_id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })
        .optional()
        .map_err(err)?
        .ok_or("account_required")?;
    if loan {
        return Err("account_required".into());
    }
    let previous: Option<(i64, String, f64)> = match linked {
        Some(transaction_id) => conn
            .query_row("SELECT account_id, date, rate_to_base FROM transactions WHERE id = ?1", params![transaction_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .optional()
            .map_err(err)?,
        None => None,
    };
    let previous_account = previous.as_ref().map(|p| p.0);
    if archived && previous_account != Some(account_id) {
        return Err("account_archived".into());
    }
    let amount = if currency == asset.currency { price } else { asset.purchase_amount.filter(|a| *a > 0).ok_or("purchase_amount_required")? };
    let rate = match previous {
        Some((account, ref old_date, old_rate)) if account == account_id && old_date == date => old_rate,
        _ => crate::db::rate_of_time(conn, &currency, date, linked).map_err(err)?.ok_or("missing_rate")?,
    };
    let description = booking_description(conn, "Zakup", "Purchase", &asset.name).map_err(err)?;
    match linked {
        Some(transaction_id) => {
            conn.execute(
                "UPDATE transactions SET date = ?2, description = ?3, account_id = ?4, amount = ?5, rate_to_base = ?6, updated_at = datetime('now')
                 WHERE id = ?1",
                params![transaction_id, date, description, account_id, amount, rate],
            )
            .map_err(err)?;
        }
        None => {
            conn.execute(
                "INSERT INTO transactions (kind, date, description, account_id, amount, rate_to_base) VALUES ('expense', ?1, ?2, ?3, ?4, ?5)",
                params![date, description, account_id, amount, rate],
            )
            .map_err(err)?;
            conn.execute("UPDATE assets SET purchase_transaction_id = ?2 WHERE id = ?1", params![id, conn.last_insert_rowid()]).map_err(err)?;
        }
    }
    Ok(())
}

pub(crate) fn dispose_asset(conn: &mut Connection, id: i64, input: &DisposalInput, today: &str) -> Res<()> {
    let (name, property, archived): (String, bool, bool) = conn
        .query_row(
            "SELECT name, kind IN ('real_estate', 'other') AND role IN ('rental', 'own_use'), archived_at IS NOT NULL FROM assets WHERE id = ?1",
            params![id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .map_err(err)?
        .ok_or("not_found")?;
    if !property {
        return Err("invalid_asset_kind".into());
    }
    if archived {
        return Err("asset_disposed".into());
    }
    let sold = match input.disposal.as_str() {
        "sold" => true,
        "handed_over" => false,
        _ => return Err("invalid_disposal".into()),
    };
    if !valid_date(&input.date) {
        return Err("invalid_date".into());
    }
    if input.date.as_str() > today {
        return Err("disposal_in_future".into());
    }
    let mut sale = None;
    if sold {
        let price = input.price.filter(|p| *p >= 0).ok_or("invalid_sale_price")?;
        let account_id = input.account_id.ok_or("account_required")?;
        let (currency, account_archived): (String, bool) = conn
            .query_row("SELECT currency, archived_at IS NOT NULL FROM accounts WHERE id = ?1", params![account_id], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()
            .map_err(err)?
            .ok_or("account_required")?;
        if account_archived {
            return Err("account_archived".into());
        }
        let rate = if price > 0 { Some(crate::db::value_rate(conn, &currency, &input.date).map_err(err)?.ok_or("missing_rate")?) } else { None };
        sale = Some((price, account_id, rate));
    }
    let description = booking_description(conn, "Sprzedaż", "Sale", &name).map_err(err)?;
    let tx = conn.transaction().map_err(err)?;
    let mut transaction_id = None;
    if let Some((price, account_id, Some(rate))) = sale {
        tx.execute(
            "INSERT INTO transactions (kind, date, description, account_id, amount, rate_to_base) VALUES ('income', ?1, ?2, ?3, ?4, ?5)",
            params![input.date, description, account_id, price, rate],
        )
        .map_err(err)?;
        transaction_id = Some(tx.last_insert_rowid());
    }
    tx.execute(
        "UPDATE assets SET disposal = ?2, archived_at = ?3, sale_price = ?4, sale_account_id = ?5, sale_transaction_id = ?6, disposal_note = ?7
         WHERE id = ?1",
        params![id, input.disposal, input.date, sale.map(|s| s.0), sale.map(|s| s.1), transaction_id, input.note.trim()],
    )
    .map_err(err)?;
    tx.commit().map_err(err)
}

pub(crate) fn undo_disposal(conn: &mut Connection, id: i64) -> Res<()> {
    let (disposal, transaction_id): (Option<String>, Option<i64>) = conn
        .query_row("SELECT disposal, sale_transaction_id FROM assets WHERE id = ?1", params![id], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()
        .map_err(err)?
        .ok_or("not_found")?;
    if disposal.is_none() {
        return Err("asset_not_disposed".into());
    }
    let tx = conn.transaction().map_err(err)?;
    tx.execute(
        "UPDATE assets SET disposal = NULL, archived_at = NULL, sale_price = NULL, sale_account_id = NULL, sale_transaction_id = NULL, disposal_note = ''
         WHERE id = ?1",
        params![id],
    )
    .map_err(err)?;
    if let Some(transaction_id) = transaction_id {
        tx.execute("DELETE FROM transactions WHERE id = ?1", params![transaction_id]).map_err(err)?;
    }
    tx.commit().map_err(err)
}

#[tauri::command]
pub fn list_assets(state: State<Db>, include_archived: bool) -> Res<Vec<Asset>> {
    with_db(&state, |conn| query_assets(conn, include_archived))
}

#[tauri::command]
pub fn create_asset(state: State<Db>, input: AssetInput, odometer_km: Option<i64>, today: Option<String>) -> Res<i64> {
    with_conn(&state, |conn| save_asset(conn, None, &input, odometer_km, today.as_deref()))
}

#[tauri::command]
pub fn update_asset(state: State<Db>, id: i64, input: AssetInput, odometer_km: Option<i64>, today: Option<String>) -> Res<()> {
    with_conn(&state, |conn| save_asset(conn, Some(id), &input, odometer_km, today.as_deref()).map(|_| ()))
}

pub(crate) fn save_asset(conn: &mut Connection, id: Option<i64>, input: &AssetInput, odometer_km: Option<i64>, today: Option<&str>) -> Res<i64> {
    crate::vehicles::check_odometer(odometer_km)?;
    let tx = conn.transaction().map_err(err)?;
    let saved = write_asset(&tx, id, input)?;
    if let (Some(today), true) = (today, input.role == "vehicle") {
        crate::vehicles::save_reading(&tx, saved, odometer_km, today)?;
    }
    tx.commit().map_err(err)?;
    Ok(saved)
}

#[tauri::command]
pub fn dispose_property(state: State<Db>, id: i64, input: DisposalInput, today: String) -> Res<()> {
    with_conn(&state, |conn| dispose_asset(conn, id, &input, &today))
}

#[tauri::command]
pub fn undo_property_disposal(state: State<Db>, id: i64) -> Res<()> {
    with_conn(&state, |conn| undo_disposal(conn, id))
}

#[tauri::command]
pub fn list_asset_valuations(state: State<Db>, asset_id: i64) -> Res<Vec<Valuation>> {
    with_db(&state, |conn| query_valuations(conn, asset_id))
}

#[tauri::command]
pub fn save_asset_valuation(state: State<Db>, asset_id: i64, original_date: Option<String>, date: String, value: i64, today: String) -> Res<()> {
    with_conn(&state, |conn| write_valuation(conn, asset_id, original_date.as_deref(), &date, value, &today))
}

#[tauri::command]
pub fn delete_asset_valuation(state: State<Db>, asset_id: i64, date: String) -> Res<u64> {
    delete_with_undo(&state, |conn| remove_valuation(conn, asset_id, &date))
}

#[derive(Serialize, Debug, PartialEq)]
pub struct PropertyMonthRow {
    asset_id: i64,
    role: String,
    income: i64,
    costs: i64,
    capex: i64,
    result: i64,
}

#[derive(Serialize, Debug, Default, PartialEq)]
pub struct PropertyMonthTotals {
    rental_income: i64,
    rental_costs: i64,
    rental_capex: i64,
    rental_result: i64,
    own_use_costs: i64,
    own_use_capex: i64,
}

#[derive(Serialize, Debug)]
pub struct PropertyMonth {
    from: String,
    to: String,
    rows: Vec<PropertyMonthRow>,
    totals: PropertyMonthTotals,
}

#[cfg(test)]
pub(crate) fn query_property_month(conn: &Connection, month: &str) -> rusqlite::Result<PropertyMonth> {
    query_property_period(conn, month, month)
}

pub(crate) fn query_property_period(conn: &Connection, from: &str, to: &str) -> rusqlite::Result<PropertyMonth> {
    let mut stmt = conn.prepare(
        "SELECT a.id, a.role,
            COALESCE(SUM(CASE WHEN v.category_kind = 'income' THEN v.base_amount END), 0),
            COALESCE(SUM(CASE WHEN v.category_kind = 'expense' AND v.expense_class = 'operating' THEN v.base_amount END), 0),
            COALESCE(SUM(CASE WHEN v.category_kind = 'expense' AND v.expense_class = 'capital' THEN v.base_amount END), 0)
         FROM assets a
         LEFT JOIN line_values v ON v.asset_id = a.id AND v.month BETWEEN ?1 AND ?2
         WHERE (a.archived_at IS NULL OR substr(a.archived_at, 1, 7) >= ?1)
           AND a.kind IN ('real_estate', 'other') AND a.role IN ('rental', 'own_use')
         GROUP BY a.id
         ORDER BY a.name, a.id",
    )?;
    let rows = stmt.query_map(params![from, to], |r| {
        let income: i64 = r.get(2)?;
        let costs: i64 = r.get(3)?;
        Ok(PropertyMonthRow { asset_id: r.get(0)?, role: r.get(1)?, income, costs, capex: r.get(4)?, result: income - costs })
    })?;
    let rows: Vec<PropertyMonthRow> = rows.collect::<rusqlite::Result<_>>()?;
    let mut totals = PropertyMonthTotals::default();
    for row in &rows {
        if row.role == "rental" {
            totals.rental_income += row.income;
            totals.rental_costs += row.costs;
            totals.rental_capex += row.capex;
            totals.rental_result += row.result;
        } else {
            totals.own_use_costs += row.costs;
            totals.own_use_capex += row.capex;
        }
    }
    Ok(PropertyMonth { from: from.to_string(), to: to.to_string(), rows, totals })
}

#[tauri::command]
pub fn property_month(state: State<Db>, from_month: String, to_month: String) -> Res<PropertyMonth> {
    with_db(&state, |conn| query_property_period(conn, &from_month, &to_month))
}

#[derive(Serialize, Debug, PartialEq)]
pub struct PropertyMonthsCategory {
    category_id: i64,
    name: String,
    values: Vec<i64>,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct PropertyMonthsRow {
    asset_id: i64,
    role: String,
    last_month: Option<String>,
    income: Vec<i64>,
    costs: Vec<i64>,
    capex: Vec<i64>,
    result: Vec<i64>,
    categories: Vec<PropertyMonthsCategory>,
}

#[derive(Serialize, Debug)]
pub struct PropertyMonths {
    from: String,
    to: String,
    months: Vec<String>,
    rows: Vec<PropertyMonthsRow>,
}

pub(crate) fn query_property_months(conn: &Connection, from: &str, to: &str) -> rusqlite::Result<PropertyMonths> {
    let mut months = vec![from.to_string()];
    while months.len() < 120 && months[months.len() - 1].as_str() < to {
        months.push(crate::commands::shift_month(&months[months.len() - 1], 1));
    }
    let size = months.len();
    let mut stmt = conn.prepare(
        "SELECT a.id, a.role, substr(a.archived_at, 1, 7)
         FROM assets a
         WHERE (a.archived_at IS NULL OR substr(a.archived_at, 1, 7) >= ?1)
           AND a.kind IN ('real_estate', 'other') AND a.role IN ('rental', 'own_use')
         ORDER BY a.name, a.id",
    )?;
    let mut rows: Vec<PropertyMonthsRow> = stmt
        .query_map(params![from], |r| {
            Ok(PropertyMonthsRow {
                asset_id: r.get(0)?,
                role: r.get(1)?,
                last_month: r.get(2)?,
                income: vec![0; size],
                costs: vec![0; size],
                capex: vec![0; size],
                result: vec![0; size],
                categories: Vec::new(),
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    let mut stmt = conn.prepare(
        "SELECT v.asset_id, v.category_id, c.name, CASE WHEN v.expense_class = 'capital' THEN 'capital' ELSE v.category_kind END, v.month, SUM(v.base_amount)
         FROM line_values v JOIN categories c ON c.id = v.category_id
         WHERE v.asset_id IS NOT NULL AND v.month BETWEEN ?1 AND ?2
           AND (v.category_kind = 'income' OR (v.category_kind = 'expense' AND v.expense_class IN ('operating', 'capital')))
         GROUP BY v.asset_id, v.category_id, v.month",
    )?;
    let cells: Vec<(i64, i64, String, String, String, i64)> = stmt
        .query_map(params![from, to], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (asset_id, category_id, name, kind, cell_month, amount) in cells {
        let Some(row) = rows.iter_mut().find(|r| r.asset_id == asset_id) else { continue };
        let Some(i) = months.iter().position(|m| *m == cell_month) else { continue };
        if kind == "income" {
            row.income[i] += amount;
            continue;
        }
        if kind == "capital" {
            row.capex[i] += amount;
            continue;
        }
        row.costs[i] += amount;
        let category = match row.categories.iter().position(|c| c.category_id == category_id) {
            Some(position) => &mut row.categories[position],
            None => {
                row.categories.push(PropertyMonthsCategory { category_id, name, values: vec![0; size] });
                row.categories.last_mut().unwrap()
            }
        };
        category.values[i] += amount;
    }
    for row in &mut rows {
        row.result = row.income.iter().zip(&row.costs).map(|(i, c)| i - c).collect();
        row.categories.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then(a.category_id.cmp(&b.category_id)));
    }
    Ok(PropertyMonths { from: from.to_string(), to: to.to_string(), months, rows })
}

#[tauri::command]
pub fn property_months(state: State<Db>, from_month: String, to_month: String) -> Res<PropertyMonths> {
    with_db(&state, |conn| query_property_months(conn, &from_month, &to_month))
}

const DETAIL_MONTHS: i32 = 12;

#[derive(Serialize, Debug, PartialEq)]
pub struct DetailRow {
    category_id: i64,
    name: String,
    kind: String,
    values: Vec<i64>,
    total: i64,
}

#[derive(Serialize, Debug, Default, PartialEq)]
pub struct DetailTotals {
    income: i64,
    costs: i64,
    capex: i64,
    result: i64,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct CapexLine {
    transaction_id: i64,
    date: String,
    description: String,
    category: String,
    amount: i64,
    increases_value: bool,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct ComparisonRow {
    asset_id: i64,
    name: String,
    role: String,
    costs: i64,
    average: i64,
}

#[derive(Serialize, Debug)]
pub struct PropertyDetail {
    asset_id: i64,
    month: String,
    months: Vec<String>,
    rows: Vec<DetailRow>,
    income: Vec<i64>,
    costs: Vec<i64>,
    capex: Vec<i64>,
    result: Vec<i64>,
    totals: DetailTotals,
    capex_lines: Vec<CapexLine>,
    value: Option<i64>,
    value_date: Option<String>,
    value_base: Option<i64>,
    yield_rate: Option<f64>,
    comparison: Vec<ComparisonRow>,
    gain: Option<PropertyGain>,
}

fn average(total: i64) -> i64 {
    (total as f64 / DETAIL_MONTHS as f64).round() as i64
}

pub(crate) fn query_property_detail(conn: &Connection, asset_id: i64, month: &str) -> Res<PropertyDetail> {
    ensure_asset(conn, asset_id)?;
    let currency: String = conn.query_row("SELECT currency FROM assets WHERE id = ?1", params![asset_id], |r| r.get(0)).map_err(err)?;
    let months: Vec<String> = (0..DETAIL_MONTHS).map(|i| crate::commands::shift_month(month, i - DETAIL_MONTHS + 1)).collect();
    let (from, to) = (months[0].clone(), months[months.len() - 1].clone());
    let index = |m: &str| months.iter().position(|x| x == m);
    let size = months.len();

    let mut stmt = conn
        .prepare(
            "SELECT v.category_id, c.name, v.category_kind, v.month, SUM(v.base_amount)
             FROM line_values v JOIN categories c ON c.id = v.category_id
             WHERE v.asset_id = ?1 AND v.month BETWEEN ?2 AND ?3
               AND (v.category_kind = 'income' OR (v.category_kind = 'expense' AND v.expense_class = 'operating'))
             GROUP BY v.category_id, v.month",
        )
        .map_err(err)?;
    let cells: Vec<(i64, String, String, String, i64)> = stmt
        .query_map(params![asset_id, from, to], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))
        .map_err(err)?
        .collect::<rusqlite::Result<_>>()
        .map_err(err)?;
    let mut rows: Vec<DetailRow> = Vec::new();
    let mut income = vec![0; size];
    let mut costs = vec![0; size];
    for (category_id, name, kind, cell_month, amount) in cells {
        let Some(i) = index(&cell_month) else { continue };
        if kind == "income" { income[i] += amount } else { costs[i] += amount }
        let row = match rows.iter_mut().position(|r| r.category_id == category_id) {
            Some(position) => &mut rows[position],
            None => {
                rows.push(DetailRow { category_id, name, kind, values: vec![0; size], total: 0 });
                rows.last_mut().unwrap()
            }
        };
        row.values[i] += amount;
        row.total += amount;
    }
    rows.sort_by(|a, b| (a.kind != "income").cmp(&(b.kind != "income")).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())).then(a.category_id.cmp(&b.category_id)));

    let mut stmt = conn
        .prepare(
            "SELECT v.transaction_id, v.date, t.description, c.name, v.month, v.base_amount, v.increases_asset_value
             FROM line_values v JOIN transactions t ON t.id = v.transaction_id JOIN categories c ON c.id = v.category_id
             WHERE v.asset_id = ?1 AND v.month BETWEEN ?2 AND ?3 AND v.category_kind = 'expense' AND v.expense_class = 'capital'
             ORDER BY v.date DESC, v.line_id DESC",
        )
        .map_err(err)?;
    let mut capex = vec![0; size];
    let mut capex_lines = Vec::new();
    let found: Vec<(i64, String, String, String, String, i64, bool)> = stmt
        .query_map(params![asset_id, from, to], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)))
        .map_err(err)?
        .collect::<rusqlite::Result<_>>()
        .map_err(err)?;
    for (transaction_id, date, description, category, line_month, amount, flagged) in found {
        if let Some(i) = index(&line_month) {
            capex[i] += amount;
        }
        capex_lines.push(CapexLine { transaction_id, date, description, category, amount, increases_value: flagged });
    }

    let result: Vec<i64> = income.iter().zip(&costs).map(|(i, c)| i - c).collect();
    let totals = DetailTotals {
        income: income.iter().sum(),
        costs: costs.iter().sum(),
        capex: capex.iter().sum(),
        result: result.iter().sum(),
    };

    let end = crate::commands::month_end(&to);
    let valued = asset_value(conn, asset_id, &end).map_err(err)?;
    let value_base = match &valued {
        Some((value, _)) => crate::db::value_rate(conn, &currency, &end).map_err(err)?.map(|rate| (*value as f64 * rate).round() as i64),
        None => None,
    };
    let yield_rate = value_base.filter(|v| *v > 0).map(|v| totals.result as f64 / v as f64);

    let mut stmt = conn
        .prepare(
            "SELECT a.id, a.name, a.role,
                COALESCE(SUM(CASE WHEN v.category_kind = 'expense' AND v.expense_class = 'operating' THEN v.base_amount END), 0)
             FROM assets a
             LEFT JOIN line_values v ON v.asset_id = a.id AND v.month BETWEEN ?2 AND ?3
             WHERE a.id = ?1 OR (a.archived_at IS NULL AND a.kind IN ('real_estate', 'other') AND a.role IN ('rental', 'own_use'))
             GROUP BY a.id",
        )
        .map_err(err)?;
    let mut comparison: Vec<ComparisonRow> = stmt
        .query_map(params![asset_id, from, to], |r| {
            let costs: i64 = r.get(3)?;
            Ok(ComparisonRow { asset_id: r.get(0)?, name: r.get(1)?, role: r.get(2)?, costs, average: average(costs) })
        })
        .map_err(err)?
        .collect::<rusqlite::Result<_>>()
        .map_err(err)?;
    comparison.sort_by(|a, b| b.costs.cmp(&a.costs).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));

    Ok(PropertyDetail {
        asset_id,
        month: month.to_string(),
        months,
        rows,
        income,
        costs,
        capex,
        result,
        totals,
        capex_lines,
        value: valued.as_ref().map(|v| v.0),
        value_date: valued.map(|v| v.1),
        value_base,
        yield_rate,
        comparison,
        gain: property_gain(conn, asset_id).map_err(err)?,
    })
}

#[derive(Serialize, Debug, PartialEq)]
pub struct PropertyGain {
    pub(crate) purchase_price: i64,
    pub(crate) outlays: i64,
    pub(crate) cost_basis: i64,
    pub(crate) value: i64,
    pub(crate) gain: i64,
    pub(crate) gain_rate: Option<f64>,
    pub(crate) realised: bool,
}

pub(crate) fn property_gain(conn: &Connection, asset_id: i64) -> rusqlite::Result<Option<PropertyGain>> {
    property_gain_until(conn, asset_id, LAST_DATE)
}

pub(crate) fn property_gain_until(conn: &Connection, asset_id: i64, until: &str) -> rusqlite::Result<Option<PropertyGain>> {
    let found: Option<(i64, String, Option<String>, Option<String>, Option<i64>, Option<String>)> = conn
        .query_row(
            "SELECT a.purchase_price, a.currency, a.disposal, substr(a.archived_at, 1, 10), a.sale_price, acc.currency
             FROM assets a LEFT JOIN accounts acc ON acc.id = a.sale_account_id
             WHERE a.id = ?1 AND a.kind IN ('real_estate', 'other') AND a.role IN ('rental', 'own_use') AND a.purchase_price IS NOT NULL",
            params![asset_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
        )
        .optional()?;
    let Some((purchase_price, currency, disposal, disposed_on, sale_price, sale_currency)) = found else { return Ok(None) };
    let disposal = disposal.filter(|_| disposed_on.as_deref().is_some_and(|day| day <= until));
    let outlays: i64 = value_changes(conn, asset_id, until)?.iter().map(|change| change.row.value).sum();
    let cost_basis = purchase_price + outlays;
    let value = match disposal.as_deref() {
        Some("handed_over") => None,
        Some(_) => match (sale_price, sale_currency, disposed_on) {
            (Some(0), _, _) => Some(0),
            (Some(price), Some(sale_currency), Some(date)) => converted(conn, price, &sale_currency, &currency, &date)?,
            _ => None,
        },
        None => asset_value(conn, asset_id, until)?.map(|v| v.0),
    };
    Ok(value.map(|value| {
        let gain = value - cost_basis;
        PropertyGain {
            purchase_price,
            outlays,
            cost_basis,
            value,
            gain,
            gain_rate: (cost_basis > 0).then(|| gain as f64 / cost_basis as f64),
            realised: disposal.is_some(),
        }
    }))
}

fn converted(conn: &Connection, amount: i64, from: &str, to: &str, date: &str) -> rusqlite::Result<Option<i64>> {
    if from == to {
        return Ok(Some(amount));
    }
    let (Some(from_rate), Some(to_rate)) = (crate::db::value_rate(conn, from, date)?, crate::db::value_rate(conn, to, date)?) else {
        return Ok(None);
    };
    Ok(Some((amount as f64 * from_rate / to_rate).round() as i64))
}

#[derive(Serialize, Debug, PartialEq)]
pub struct ValuePoint {
    pub(crate) date: String,
    pub(crate) value: i64,
}

pub(crate) fn value_series(conn: &Connection, asset_id: i64, today: &str) -> Res<Vec<ValuePoint>> {
    let (kind, role, account_id, archived): (String, String, Option<i64>, Option<String>) = conn
        .query_row("SELECT kind, role, account_id, substr(archived_at, 1, 10) FROM assets WHERE id = ?1", params![asset_id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })
        .optional()
        .map_err(err)?
        .ok_or("not_found")?;
    let property = matches!(kind.as_str(), "real_estate" | "other") && matches!(role.as_str(), "rental" | "own_use");
    let investment = kind == "securities" && account_id.is_some();
    if !property && !investment {
        return Ok(Vec::new());
    }
    let mut dates: Vec<String> = if let Some(account_id) = account_id.filter(|_| investment) {
        let mut stmt = conn
            .prepare(
                "SELECT date FROM asset_valuations WHERE asset_id = ?1 AND source = 'manual'
                 UNION SELECT date FROM account_movements WHERE account_id = ?2
                 UNION SELECT opening_date FROM accounts WHERE id = ?2 AND opening_balance <> 0",
            )
            .map_err(err)?;
        stmt.query_map(params![asset_id, account_id], |r| r.get(0)).map_err(err)?.collect::<rusqlite::Result<_>>().map_err(err)?
    } else {
        query_valuations(conn, asset_id).map_err(err)?.into_iter().map(|row| row.date).collect()
    };
    let last = archived.clone().unwrap_or_else(|| today.to_string());
    dates.push(last.clone());
    dates.retain(|date| date.as_str() <= last.as_str());
    dates.sort();
    dates.dedup();
    let mut points: Vec<ValuePoint> = Vec::new();
    for date in dates {
        let value = if archived.as_deref().is_some_and(|end| date.as_str() >= end) {
            if points.is_empty() { None } else { Some(0) }
        } else {
            asset_value(conn, asset_id, &date).map_err(err)?.map(|v| v.0)
        };
        let Some(value) = value else { continue };
        let is_last = date == last;
        if is_last || points.last().is_none_or(|previous| previous.value != value) {
            points.push(ValuePoint { date, value });
        }
    }
    Ok(points)
}

#[tauri::command]
pub fn asset_value_series(state: State<Db>, asset_id: i64, today: String) -> Res<Vec<ValuePoint>> {
    with_conn(&state, |conn| value_series(conn, asset_id, &today))
}

#[tauri::command]
pub fn property_detail(state: State<Db>, asset_id: i64, month: String) -> Res<PropertyDetail> {
    with_conn(&state, |conn| query_property_detail(conn, asset_id, &month))
}

#[cfg(test)]
mod value_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    const TODAY: &str = "2026-12-31";

    fn setup() -> Connection {
        db::open(std::path::Path::new(":memory:")).unwrap()
    }

    fn flat(name: &str) -> AssetInput {
        AssetInput {
            kind: "real_estate".into(),
            role: "rental".into(),
            name: name.into(),
            purchase_date: Some("2021-06-15".into()),
            purchase_price: None,
            currency: "PLN".into(),
            notes: "54 m2".into(),
            property_type_id: None,
            purchase_account_id: None,
            purchase_amount: None,
        }
    }

    #[test]
    fn a_property_gets_a_type_and_a_vehicle_none() {
        let conn = setup();
        let flat_id = write_asset(&conn, None, &flat("Flat")).unwrap();
        let house = write_asset(&conn, None, &AssetInput { property_type_id: Some(2), ..flat("House") }).unwrap();
        let car = write_asset(
            &conn,
            None,
            &AssetInput { kind: "vehicle".into(), role: "vehicle".into(), property_type_id: Some(2), ..flat("Car") },
        )
        .unwrap();
        let listed = query_assets(&conn, false).unwrap();
        let type_of = |id: i64| {
            let asset = listed.iter().find(|a| a.id == id).unwrap();
            (asset.property_type_id, asset.property_type_name.clone())
        };
        assert_eq!(type_of(flat_id), (Some(1), Some("Mieszkanie".into())));
        assert_eq!(type_of(house), (Some(2), Some("Dom".into())));
        assert_eq!(type_of(car), (None, None));
        assert_eq!(write_asset(&conn, None, &AssetInput { property_type_id: Some(99), ..flat("Ghost") }).unwrap_err(), "unknown_property_type");
        write_asset(&conn, Some(house), &AssetInput { property_type_id: Some(4), ..flat("House") }).unwrap();
        assert_eq!(query_assets(&conn, false).unwrap().iter().find(|a| a.id == house).unwrap().property_type_id, Some(4));
        conn.execute_batch("UPDATE assets SET property_type_id = NULL; DELETE FROM property_types;").unwrap();
        assert_eq!(write_asset(&conn, None, &flat("Empty")).unwrap_err(), "property_type_required");
    }

    #[test]
    fn creates_updates_and_lists_assets() {
        let conn = setup();
        let id = write_asset(&conn, None, &AssetInput { name: "  Flat by the park ".into(), purchase_price: Some(62500000), ..flat("") }).unwrap();
        let listed = query_assets(&conn, false).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].name, "Flat by the park");
        assert_eq!(listed[0].purchase_price, Some(62500000));
        assert_eq!(listed[0].purchase_date.as_deref(), Some("2021-06-15"));

        let edited = AssetInput { role: "own_use".into(), purchase_date: Some(" ".into()), purchase_price: None, notes: String::new(), ..flat("Home") };
        write_asset(&conn, Some(id), &edited).unwrap();
        let asset = &query_assets(&conn, false).unwrap()[0];
        assert_eq!((asset.name.as_str(), asset.role.as_str()), ("Home", "own_use"));
        assert_eq!((asset.purchase_date.clone(), asset.purchase_price), (None, None));
        assert_eq!(write_asset(&conn, Some(999), &flat("Ghost")).unwrap_err(), "not_found");
    }

    #[test]
    fn validates_asset_input() {
        let conn = setup();
        let check = |input: AssetInput| write_asset(&conn, None, &input).unwrap_err();
        assert_eq!(check(flat("  ")), "name_required");
        assert_eq!(check(AssetInput { kind: "boat".into(), ..flat("A") }), "invalid_asset_kind");
        assert_eq!(check(AssetInput { role: "hobby".into(), ..flat("A") }), "invalid_asset_role");
        assert_eq!(check(AssetInput { role: "vehicle".into(), ..flat("A") }), "invalid_asset_role");
        assert_eq!(check(AssetInput { kind: "vehicle".into(), ..flat("A") }), "invalid_asset_role");
        assert_eq!(check(AssetInput { purchase_price: Some(-1), ..flat("A") }), "invalid_purchase_price");
        assert_eq!(check(AssetInput { currency: "XYZ".into(), ..flat("A") }), "unknown_currency");
        for date in ["2021-02-30", "2021-13-01", "21-06-15", "2021/06/15", "2021-6-15", "abcd-ef-gh"] {
            assert_eq!(check(AssetInput { purchase_date: Some(date.into()), ..flat("A") }), "invalid_date", "{date}");
        }
        write_asset(&conn, None, &AssetInput { purchase_date: Some("2024-02-29".into()), purchase_price: Some(0), ..flat("Plot") }).unwrap();
        assert_eq!(check(flat("plot ")), "asset_name_taken");
        assert!(write_asset(&conn, None, &AssetInput { kind: "other".into(), role: "own_use".into(), ..flat("Garage") }).is_ok());
    }

    fn hand_over(conn: &mut Connection, id: i64, date: &str) {
        dispose_asset(conn, id, &DisposalInput { disposal: "handed_over".into(), date: date.into(), price: None, account_id: None, note: String::new() }, TODAY).unwrap();
    }

    #[test]
    fn handed_over_properties_leave_the_active_list_and_can_be_undone() {
        let mut conn = setup();
        let id = write_asset(&conn, None, &flat("Studio")).unwrap();
        write_asset(&conn, None, &flat("House")).unwrap();
        dispose_asset(&mut conn, id, &DisposalInput { disposal: "handed_over".into(), date: "2026-10-05".into(), price: None, account_id: None, note: " gift ".into() }, TODAY).unwrap();
        let active = query_assets(&conn, false).unwrap();
        assert_eq!(active.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), vec!["House"]);
        let all = query_assets(&conn, true).unwrap();
        assert_eq!(all.iter().map(|a| (a.name.as_str(), a.archived)).collect::<Vec<_>>(), vec![("House", false), ("Studio", true)]);
        let studio = &all[1];
        assert_eq!((studio.disposal.as_deref(), studio.disposed_on.as_deref(), studio.sale_price, studio.disposal_note.as_str()), (Some("handed_over"), Some("2026-10-05"), None, "gift"));
        assert_eq!(conn.query_row("SELECT COUNT(*) FROM transactions", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
        assert_eq!(write_asset(&conn, None, &flat("studio")).unwrap_err(), "asset_name_taken");

        undo_disposal(&mut conn, id).unwrap();
        let restored = query_assets(&conn, false).unwrap();
        assert_eq!(restored.len(), 2);
        assert!(restored.iter().all(|a| a.disposal.is_none() && a.disposed_on.is_none() && a.disposal_note.is_empty()));
        assert_eq!(undo_disposal(&mut conn, id).unwrap_err(), "asset_not_disposed");
        assert_eq!(undo_disposal(&mut conn, 999).unwrap_err(), "not_found");
    }

    fn values(conn: &Connection, asset_id: i64) -> Vec<(String, i64, String)> {
        query_valuations(conn, asset_id).unwrap().into_iter().map(|v| (v.date, v.value, v.source)).collect()
    }

    #[test]
    fn adds_edits_and_deletes_manual_valuations() {
        let mut conn = setup();
        let id = write_asset(&conn, None, &flat("Studio")).unwrap();
        write_valuation(&mut conn, id, None, "2024-06-30", 66000000, TODAY).unwrap();
        write_valuation(&mut conn, id, None, "2026-06-30", 72000000, TODAY).unwrap();
        assert_eq!(values(&conn, id), vec![("2026-06-30".into(), 72000000, "manual".into()), ("2024-06-30".into(), 66000000, "manual".into())]);

        write_valuation(&mut conn, id, Some("2024-06-30"), "2024-06-30", 65000000, TODAY).unwrap();
        write_valuation(&mut conn, id, Some("2024-06-30"), "2023-06-30", 0, TODAY).unwrap();
        assert_eq!(values(&conn, id).iter().map(|v| (v.0.as_str(), v.1)).collect::<Vec<_>>(), vec![("2026-06-30", 72000000), ("2023-06-30", 0)]);

        assert_eq!(write_valuation(&mut conn, id, None, "2026-06-30", 1, TODAY).unwrap_err(), "valuation_date_taken");
        assert_eq!(write_valuation(&mut conn, id, Some("2023-06-30"), "2026-06-30", 1, TODAY).unwrap_err(), "valuation_date_taken");
        assert_eq!(write_valuation(&mut conn, id, Some("2020-01-01"), "2020-01-02", 1, TODAY).unwrap_err(), "not_found");
        assert_eq!(write_valuation(&mut conn, id, None, "2026-02-30", 1, TODAY).unwrap_err(), "invalid_date");
        assert_eq!(write_valuation(&mut conn, id, None, "30.06.2026", 1, TODAY).unwrap_err(), "invalid_date");
        assert_eq!(write_valuation(&mut conn, id, None, "2026-07-31", -1, TODAY).unwrap_err(), "invalid_valuation_value");
        assert_eq!(write_valuation(&mut conn, 999, None, "2026-07-31", 1, TODAY).unwrap_err(), "not_found");

        let before = values(&conn, id);
        let mut log = crate::commands::UndoLog::default();
        let token = log.push("anna", remove_valuation(&mut conn, id, "2026-06-30").unwrap());
        assert_eq!(values(&conn, id).len(), 1);
        assert_eq!(remove_valuation(&mut conn, id, "2026-06-30").unwrap_err(), "not_found");
        assert_eq!(log.undo(&mut conn, "anna", token).unwrap(), "valuation");
        assert_eq!(values(&conn, id), before);

        let token = log.push("anna", remove_valuation(&mut conn, id, "2026-06-30").unwrap());
        write_valuation(&mut conn, id, None, "2026-06-30", 5, TODAY).unwrap();
        assert_eq!(log.undo(&mut conn, "anna", token).unwrap_err(), "undo_expired");
    }

    #[test]
    fn refuses_manual_valuations_dated_after_today() {
        let mut conn = setup();
        let id = write_asset(&conn, None, &flat("Studio")).unwrap();
        let today = "2026-11-29";
        assert_eq!(write_valuation(&mut conn, id, None, "2026-11-30", 1, today).unwrap_err(), "valuation_in_future");
        write_valuation(&mut conn, id, None, today, 70000000, today).unwrap();
        assert_eq!(write_valuation(&mut conn, id, Some(today), "2027-01-01", 1, today).unwrap_err(), "valuation_in_future");

        conn.execute("INSERT INTO asset_valuations (asset_id, date, value, source) VALUES (?1, '2027-03-01', 80000000, 'manual')", params![id]).unwrap();
        assert_eq!(values(&conn, id)[0], ("2027-03-01".into(), 80000000, "manual".into()));
        assert_eq!(write_valuation(&mut conn, id, Some("2027-03-01"), "2027-03-01", 81000000, today).unwrap_err(), "valuation_in_future");
        write_valuation(&mut conn, id, Some("2027-03-01"), "2026-11-01", 81000000, today).unwrap();
        assert_eq!(values(&conn, id).iter().map(|v| (v.0.as_str(), v.1)).collect::<Vec<_>>(), vec![("2026-11-29", 70000000), ("2026-11-01", 81000000)]);
    }

    #[test]
    fn capitalised_amounts_add_to_the_latest_manual_valuation() {
        let mut conn = setup();
        let id = write_asset(&conn, None, &flat("Flat")).unwrap();
        assert_eq!(asset_value(&conn, id, "2026-12-31").unwrap(), None);
        conn.execute_batch(&format!(
            "INSERT INTO asset_valuations (asset_id, date, value, source) VALUES
                ({id}, '2023-01-10', 500000, 'capitalised'),
                ({id}, '2024-06-30', 300000, 'capitalised'),
                ({id}, '2026-03-15', 1850000, 'capitalised');"
        ))
        .unwrap();
        assert_eq!(asset_value(&conn, id, "2023-12-31").unwrap(), Some((500000, "2023-01-10".into())));
        write_valuation(&mut conn, id, None, "2024-06-30", 66000000, TODAY).unwrap();
        assert_eq!(asset_value(&conn, id, "2024-06-30").unwrap(), Some((66300000, "2024-06-30".into())));
        assert_eq!(asset_value(&conn, id, "2026-03-31").unwrap(), Some((68150000, "2026-03-15".into())));
        write_valuation(&mut conn, id, None, "2026-06-30", 72000000, TODAY).unwrap();
        assert_eq!(asset_value(&conn, id, "2026-12-31").unwrap(), Some((72000000, "2026-06-30".into())));
        assert_eq!(asset_value(&conn, id, "2022-12-31").unwrap(), None);
        assert_eq!(values(&conn, id)[2..4], [("2024-06-30".into(), 300000, "capitalised".into()), ("2024-06-30".into(), 66000000, "manual".into())]);

        let listed = &query_assets(&conn, false).unwrap()[0];
        assert_eq!((listed.value, listed.value_date.as_deref()), (Some(72000000), Some("2026-06-30")));
    }

    #[test]
    fn latest_valuations_count_into_net_worth() {
        let mut conn = setup();
        conn.execute_batch("INSERT INTO exchange_rates (currency, date, rate) VALUES ('EUR', '2026-01-01', 4.0), ('EUR', '2026-06-01', 4.5);").unwrap();
        let worth = |conn: &Connection, date: &str| crate::commands::net_worth(conn, date).unwrap();
        let flat_id = write_asset(&conn, None, &flat("Flat")).unwrap();
        let villa = write_asset(&conn, None, &AssetInput { currency: "EUR".into(), ..flat("Villa") }).unwrap();
        let empty = write_asset(&conn, None, &flat("Plot")).unwrap();
        assert_eq!(worth(&conn, "2026-12-31"), (0, false));

        write_valuation(&mut conn, flat_id, None, "2026-02-01", 50000000, TODAY).unwrap();
        write_valuation(&mut conn, flat_id, None, "2026-05-01", 55000000, TODAY).unwrap();
        write_valuation(&mut conn, villa, None, "2026-03-01", 10000000, TODAY).unwrap();
        assert_eq!(worth(&conn, "2026-01-31"), (0, false));
        assert_eq!(worth(&conn, "2026-02-28"), (50000000, false));
        assert_eq!(worth(&conn, "2026-04-30"), (50000000 + 40000000, false));
        assert_eq!(worth(&conn, "2026-06-30"), (55000000 + 45000000, false));

        hand_over(&mut conn, villa, "2026-06-15");
        assert_eq!(worth(&conn, "2026-06-14"), (55000000 + 45000000, false));
        assert_eq!(worth(&conn, "2026-06-15"), (55000000, false));
        hand_over(&mut conn, empty, "2026-06-30");
        assert_eq!(worth(&conn, "2026-06-30"), (55000000, false));
    }

    fn category_of(conn: &Connection, kind: &str, class: Option<&str>, name: &str) -> i64 {
        let scope = if kind == "expense" { "property" } else { "general" };
        conn.execute("INSERT INTO categories (kind, expense_class, name, scope) VALUES (?1, ?2, ?3, ?4)", params![kind, class, name, scope]).unwrap();
        conn.last_insert_rowid()
    }

    fn account_in(conn: &Connection, name: &str, currency: &str) -> i64 {
        conn.execute(
            "INSERT INTO accounts (name, type, currency, opening_balance, opening_date) VALUES (?1, 'current', ?2, 0, '2026-01-01')",
            params![name, currency],
        )
        .unwrap();
        conn.last_insert_rowid()
    }

    fn post(conn: &Connection, kind: &str, date: &str, account: i64, rate: f64, lines: &[(i64, Option<i64>, Option<i64>)]) -> i64 {
        let total: i64 = lines.iter().map(|l| l.0).sum();
        conn.execute(
            "INSERT INTO transactions (kind, date, description, account_id, amount, rate_to_base) VALUES (?1, ?2, 'x', ?3, ?4, ?5)",
            params![kind, date, account, total, rate],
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

    fn figures(month: &PropertyMonth, asset_id: i64) -> (i64, i64, i64, i64) {
        let row = month.rows.iter().find(|r| r.asset_id == asset_id).unwrap();
        (row.income, row.costs, row.capex, row.result)
    }

    #[test]
    fn property_month_sums_lines_per_property_in_base_currency() {
        let mut conn = setup();
        let rental = write_asset(&conn, None, &flat("Flat")).unwrap();
        let studio = write_asset(&conn, None, &flat("Studio")).unwrap();
        let home = write_asset(&conn, None, &AssetInput { role: "own_use".into(), ..flat("Home") }).unwrap();
        let old = write_asset(&conn, None, &flat("Old flat")).unwrap();
        let rent = category_of(&conn, "income", None, "Rent");
        let gas = category_of(&conn, "expense", Some("operating"), "Gas");
        let power = category_of(&conn, "expense", None, "Power");
        let repair = category_of(&conn, "expense", Some("capital"), "Renovation");
        let pln = account_in(&conn, "Main", "PLN");
        let eur = account_in(&conn, "Euro", "EUR");

        post(&conn, "income", "2026-11-01", pln, 1.0, &[(420000, Some(rent), Some(rental))]);
        post(&conn, "income", "2026-11-10", eur, 4.25, &[(10000, Some(rent), Some(studio))]);
        post(&conn, "expense", "2026-11-30", pln, 1.0, &[(15000, Some(gas), Some(rental)), (8000, Some(power), Some(home)), (5000, Some(gas), None)]);
        post(&conn, "expense", "2026-11-15", eur, 4.3, &[(1000, Some(power), Some(studio)), (20000, Some(repair), Some(studio))]);
        post(&conn, "expense", "2026-11-20", pln, 1.0, &[(300000, Some(repair), Some(home))]);
        post(&conn, "expense", "2026-10-31", pln, 1.0, &[(99900, Some(gas), Some(rental))]);
        post(&conn, "expense", "2026-12-01", pln, 1.0, &[(77700, Some(gas), Some(rental))]);
        post(&conn, "expense", "2026-11-05", pln, 1.0, &[(12300, Some(gas), Some(old))]);
        let principal = post(&conn, "expense", "2026-11-25", pln, 1.0, &[(40000, Some(gas), Some(rental))]);
        conn.execute(
            "INSERT INTO transaction_lines (transaction_id, amount, to_account_id, asset_id) VALUES (?1, 60000, ?2, ?3)",
            params![principal, eur, rental],
        )
        .unwrap();
        conn.execute("UPDATE transactions SET amount = 100000 WHERE id = ?1", params![principal]).unwrap();
        conn.execute(
            "INSERT INTO transactions (kind, date, description, account_id, to_account_id, amount, amount_to, rate_to_base)
             VALUES ('transfer', '2026-11-12', 'move', ?1, ?2, 50000, 12000, 1.0)",
            params![pln, eur],
        )
        .unwrap();
        hand_over(&mut conn, old, "2026-10-20");

        let month = query_property_month(&conn, "2026-11").unwrap();
        assert_eq!((month.from.as_str(), month.to.as_str()), ("2026-11", "2026-11"));
        assert_eq!(month.rows.iter().map(|r| r.asset_id).collect::<Vec<_>>(), vec![rental, home, studio]);
        assert_eq!(figures(&month, rental), (420000, 55000, 0, 365000));
        assert_eq!(figures(&month, studio), (42500, 4300, 86000, 38200));
        assert_eq!(figures(&month, home), (0, 8000, 300000, -8000));
        assert_eq!(
            month.totals,
            PropertyMonthTotals {
                rental_income: 462500,
                rental_costs: 59300,
                rental_capex: 86000,
                rental_result: 403200,
                own_use_costs: 8000,
                own_use_capex: 300000,
            }
        );

        let october = query_property_month(&conn, "2026-10").unwrap();
        assert_eq!(figures(&october, rental), (0, 99900, 0, -99900));
        assert_eq!(figures(&october, home), (0, 0, 0, 0));
        assert_eq!(figures(&october, old), (0, 0, 0, 0));
        let december = query_property_month(&conn, "2026-12").unwrap();
        assert_eq!(december.totals.rental_costs, 77700);
        assert_eq!(december.totals.own_use_costs, 0);

        undo_disposal(&mut conn, old).unwrap();
        assert_eq!(figures(&query_property_month(&conn, "2026-11").unwrap(), old), (0, 12300, 0, -12300));
    }

    #[test]
    fn property_months_add_up_to_the_period_figures_and_keep_capex_out() {
        let mut conn = setup();
        let rental = write_asset(&conn, None, &flat("Flat")).unwrap();
        let home = write_asset(&conn, None, &AssetInput { role: "own_use".into(), ..flat("Home") }).unwrap();
        let sold = write_asset(&conn, None, &flat("Studio")).unwrap();
        let rent = category_of(&conn, "income", None, "Rent");
        let gas = category_of(&conn, "expense", Some("operating"), "Gas");
        let power = category_of(&conn, "expense", None, "Power");
        let repair = category_of(&conn, "expense", Some("capital"), "Renovation");
        let pln = account_in(&conn, "Main", "PLN");
        let eur = account_in(&conn, "Euro", "EUR");

        post(&conn, "income", "2026-01-05", pln, 1.0, &[(250000, Some(rent), Some(rental))]);
        post(&conn, "income", "2026-03-05", eur, 4.2, &[(60000, Some(rent), Some(rental))]);
        post(&conn, "expense", "2026-01-20", pln, 1.0, &[(18000, Some(gas), Some(rental)), (9000, Some(power), Some(rental)), (7000, Some(gas), Some(home))]);
        post(&conn, "expense", "2026-03-31", pln, 1.0, &[(11000, Some(power), Some(rental)), (500000, Some(repair), Some(rental))]);
        post(&conn, "expense", "2026-07-15", eur, 4.3, &[(2000, Some(power), Some(home)), (30000, Some(repair), Some(home))]);
        post(&conn, "income", "2026-02-01", pln, 1.0, &[(180000, Some(rent), Some(sold))]);
        post(&conn, "expense", "2026-02-10", pln, 1.0, &[(6000, Some(gas), Some(sold))]);
        post(&conn, "expense", "2026-06-10", pln, 1.0, &[(4000, Some(gas), Some(sold))]);
        post(&conn, "expense", "2025-12-31", pln, 1.0, &[(99900, Some(gas), Some(rental))]);
        post(&conn, "expense", "2027-01-01", pln, 1.0, &[(77700, Some(gas), Some(rental))]);
        hand_over(&mut conn, sold, "2026-04-20");

        let months = query_property_months(&conn, "2026-01", "2026-12").unwrap();
        assert_eq!(months.months.len(), 12);
        assert_eq!((months.months[0].as_str(), months.months[11].as_str()), ("2026-01", "2026-12"));
        let year = query_property_period(&conn, "2026-01", "2026-12").unwrap();
        assert_eq!(months.rows.iter().map(|r| r.asset_id).collect::<Vec<_>>(), year.rows.iter().map(|r| r.asset_id).collect::<Vec<_>>());
        for row in &months.rows {
            let (income, costs, capex, result) = figures(&year, row.asset_id);
            assert_eq!(row.income.iter().sum::<i64>(), income);
            assert_eq!(row.costs.iter().sum::<i64>(), costs);
            assert_eq!(row.result.iter().sum::<i64>(), result);
            assert_eq!(row.capex.iter().sum::<i64>(), capex);
            for i in 0..12 {
                assert_eq!(row.categories.iter().map(|c| c.values[i]).sum::<i64>(), row.costs[i]);
                assert_eq!(row.result[i], row.income[i] - row.costs[i]);
            }
            assert!(row.categories.iter().all(|c| c.category_id != repair));
            if row.asset_id != sold {
                assert!(capex > 0);
            }
        }

        let flat_row = months.rows.iter().find(|r| r.asset_id == rental).unwrap();
        assert_eq!(&flat_row.income[..3], &[250000, 0, 252000]);
        assert_eq!(&flat_row.costs[..3], &[27000, 0, 11000]);
        assert_eq!(flat_row.categories.iter().map(|c| (c.name.as_str(), c.values.iter().sum::<i64>())).collect::<Vec<_>>(), vec![("Gas", 18000), ("Power", 20000)]);
        let home_row = months.rows.iter().find(|r| r.asset_id == home).unwrap();
        assert_eq!(home_row.costs[6], 8600);
        assert_eq!(home_row.last_month, None);
        let sold_row = months.rows.iter().find(|r| r.asset_id == sold).unwrap();
        assert_eq!(sold_row.last_month.as_deref(), Some("2026-04"));
        assert_eq!((sold_row.costs[1], sold_row.costs[5]), (6000, 4000));

        let later = query_property_months(&conn, "2026-05", "2026-05").unwrap();
        assert_eq!(later.months, vec!["2026-05".to_string()]);
        assert!(later.rows.iter().all(|r| r.asset_id != sold));
    }

    #[test]
    fn property_months_list_capital_outlays_per_month_net_of_refunds_and_at_the_stored_rate() {
        let mut conn = setup();
        let rental = write_asset(&conn, None, &flat("Flat")).unwrap();
        let home = write_asset(&conn, None, &AssetInput { role: "own_use".into(), ..flat("Home") }).unwrap();
        let sold = write_asset(&conn, None, &flat("Studio")).unwrap();
        let rent = category_of(&conn, "income", None, "Rent");
        let gas = category_of(&conn, "expense", Some("operating"), "Gas");
        let repair = category_of(&conn, "expense", Some("capital"), "Renovation");
        let pln = account_in(&conn, "Main", "PLN");
        let eur = account_in(&conn, "Euro", "EUR");

        post(&conn, "income", "2026-01-05", pln, 1.0, &[(250000, Some(rent), Some(rental))]);
        post(&conn, "expense", "2026-01-20", pln, 1.0, &[(18000, Some(gas), Some(rental)), (70000, Some(repair), Some(rental)), (30000, Some(repair), None)]);
        let renovation = post(&conn, "expense", "2026-03-10", pln, 1.0, &[(500000, Some(repair), Some(rental))]);
        post(&conn, "expense", "2026-03-15", eur, 4.3, &[(10000, Some(repair), Some(home))]);
        post(&conn, "expense", "2026-05-15", eur, 4.1, &[(10000, Some(repair), Some(home))]);
        post(&conn, "expense", "2026-02-10", pln, 1.0, &[(40000, Some(repair), Some(sold))]);
        hand_over(&mut conn, sold, "2026-04-20");
        refund(&mut conn, renovation, "2026-05-02", 120000, pln);

        let months = query_property_months(&conn, "2026-01", "2026-06").unwrap();
        let row = |id: i64| months.rows.iter().find(|r| r.asset_id == id).unwrap();
        assert_eq!(row(rental).capex, vec![70000, 0, 380000, 0, 0, 0]);
        assert_eq!(row(home).capex, vec![0, 0, 43000, 0, 41000, 0]);
        assert_eq!(row(sold).capex, vec![0, 40000, 0, 0, 0, 0]);
        assert_eq!(row(rental).costs, vec![18000, 0, 0, 0, 0, 0]);
        assert_eq!(row(rental).result, vec![232000, 0, 0, 0, 0, 0]);
        assert_eq!(row(home).result, vec![0; 6]);
        assert!(row(home).categories.is_empty());
        assert_eq!(row(sold).last_month.as_deref(), Some("2026-04"));

        let period = query_property_period(&conn, "2026-01", "2026-06").unwrap();
        for id in [rental, home, sold] {
            assert_eq!(row(id).capex.iter().sum::<i64>(), figures(&period, id).2);
        }
    }

    #[test]
    fn property_month_skips_vehicles_and_is_empty_without_active_properties() {
        let mut conn = setup();
        let id = write_asset(&conn, None, &flat("Flat")).unwrap();
        write_asset(&conn, None, &AssetInput { kind: "vehicle".into(), role: "vehicle".into(), ..flat("Car") }).unwrap();
        hand_over(&mut conn, id, "2026-10-31");
        let month = query_property_month(&conn, "2026-11").unwrap();
        assert!(month.rows.is_empty());
        assert_eq!(month.totals, PropertyMonthTotals::default());
    }

    fn described(conn: &Connection, id: i64, description: &str) {
        conn.execute("UPDATE transactions SET description = ?2 WHERE id = ?1", params![id, description]).unwrap();
    }

    #[test]
    fn property_detail_builds_the_category_month_matrix() {
        let mut conn = setup();
        let rental = write_asset(&conn, None, &flat("Flat")).unwrap();
        let studio = write_asset(&conn, None, &flat("Studio")).unwrap();
        let home = write_asset(&conn, None, &AssetInput { role: "own_use".into(), ..flat("Home") }).unwrap();
        let old = write_asset(&conn, None, &flat("Old flat")).unwrap();
        write_asset(&conn, None, &AssetInput { kind: "vehicle".into(), role: "vehicle".into(), ..flat("Car") }).unwrap();
        let rent = category_of(&conn, "income", None, "Rent");
        let gas = category_of(&conn, "expense", Some("operating"), "Gas");
        let power = category_of(&conn, "expense", None, "Power");
        let repair = category_of(&conn, "expense", Some("capital"), "Renovation");
        let pln = account_in(&conn, "Main", "PLN");
        let eur = account_in(&conn, "Euro", "EUR");

        post(&conn, "income", "2026-11-01", pln, 1.0, &[(420000, Some(rent), Some(rental))]);
        post(&conn, "income", "2025-12-01", pln, 1.0, &[(400000, Some(rent), Some(rental))]);
        post(&conn, "income", "2025-11-30", pln, 1.0, &[(390000, Some(rent), Some(rental))]);
        post(&conn, "income", "2026-05-10", eur, 4.25, &[(10000, Some(rent), Some(rental))]);
        post(&conn, "expense", "2026-11-30", pln, 1.0, &[(15000, Some(gas), Some(rental)), (8000, Some(power), Some(home)), (5000, Some(gas), None)]);
        post(&conn, "expense", "2026-03-15", eur, 4.3, &[(1000, Some(power), Some(rental)), (2000, Some(gas), Some(studio))]);
        post(&conn, "expense", "2026-12-01", pln, 1.0, &[(77700, Some(gas), Some(rental))]);
        let renovation = post(&conn, "expense", "2026-06-20", pln, 1.0, &[(300000, Some(repair), Some(rental)), (12000, Some(gas), Some(rental))]);
        described(&conn, renovation, "Bathroom");
        let fridge = post(&conn, "expense", "2026-08-02", eur, 4.0, &[(50000, Some(repair), Some(rental))]);
        described(&conn, fridge, "Fridge");
        post(&conn, "expense", "2026-04-04", pln, 1.0, &[(12300, Some(gas), Some(old))]);
        let principal = post(&conn, "expense", "2026-11-25", pln, 1.0, &[(40000, Some(gas), Some(rental))]);
        conn.execute(
            "INSERT INTO transaction_lines (transaction_id, amount, to_account_id, asset_id) VALUES (?1, 60000, ?2, ?3)",
            params![principal, eur, rental],
        )
        .unwrap();
        conn.execute("UPDATE transactions SET amount = 100000 WHERE id = ?1", params![principal]).unwrap();
        hand_over(&mut conn, old, "2026-10-01");

        let detail = query_property_detail(&conn, rental, "2026-11").unwrap();
        assert_eq!(detail.months.first().map(String::as_str), Some("2025-12"));
        assert_eq!(detail.months.last().map(String::as_str), Some("2026-11"));
        assert_eq!(detail.months.len(), 12);
        let at = |m: &str| detail.months.iter().position(|x| x == m).unwrap();
        let names: Vec<(&str, &str, i64)> = detail.rows.iter().map(|r| (r.name.as_str(), r.kind.as_str(), r.total)).collect();
        assert_eq!(names, vec![("Rent", "income", 862500), ("Gas", "expense", 67000), ("Power", "expense", 4300)]);
        let rent_row = &detail.rows[0];
        assert_eq!((rent_row.values[at("2025-12")], rent_row.values[at("2026-05")], rent_row.values[at("2026-11")]), (400000, 42500, 420000));
        assert_eq!(rent_row.values.iter().filter(|v| **v != 0).count(), 3);
        let gas_row = &detail.rows[1];
        assert_eq!((gas_row.values[at("2026-06")], gas_row.values[at("2026-11")]), (12000, 55000));
        assert_eq!(detail.income[at("2026-11")], 420000);
        assert_eq!(detail.costs[at("2026-11")], 55000);
        assert_eq!(detail.result[at("2026-11")], 365000);
        assert_eq!(detail.result[at("2026-06")], -12000);
        assert_eq!(detail.capex[at("2026-06")], 300000);
        assert_eq!(detail.capex[at("2026-08")], 200000);
        assert_eq!(detail.totals, DetailTotals { income: 862500, costs: 71300, capex: 500000, result: 791200 });
        assert_eq!(
            detail.capex_lines.iter().map(|l| (l.date.as_str(), l.description.as_str(), l.category.as_str(), l.amount)).collect::<Vec<_>>(),
            vec![("2026-08-02", "Fridge", "Renovation", 200000), ("2026-06-20", "Bathroom", "Renovation", 300000)]
        );
        assert_eq!(detail.capex_lines[1].transaction_id, renovation);
        assert_eq!((detail.value, detail.value_base, detail.yield_rate), (None, None, None));

        let compared: Vec<(i64, i64, i64)> = detail.comparison.iter().map(|c| (c.asset_id, c.costs, c.average)).collect();
        assert_eq!(compared, vec![(rental, 71300, 5942), (studio, 8600, 717), (home, 8000, 667)]);
        for row in &detail.comparison {
            let summed: i64 = detail.months.iter().map(|m| figures(&query_property_month(&conn, m).unwrap(), row.asset_id).1).sum();
            assert_eq!(summed, row.costs, "{}", row.name);
        }

        write_valuation(&mut conn, rental, None, "2026-06-30", 40000000, TODAY).unwrap();
        write_valuation(&mut conn, rental, None, "2026-12-15", 99000000, TODAY).unwrap();
        let detail = query_property_detail(&conn, rental, "2026-11").unwrap();
        assert_eq!((detail.value, detail.value_date.as_deref(), detail.value_base), (Some(40000000), Some("2026-06-30"), Some(40000000)));
        assert!((detail.yield_rate.unwrap() - 791200.0 / 40000000.0).abs() < 1e-12);

        let home_detail = query_property_detail(&conn, home, "2026-11").unwrap();
        assert_eq!(home_detail.rows.iter().map(|r| (r.name.as_str(), r.total)).collect::<Vec<_>>(), vec![("Power", 8000)]);
        assert_eq!((home_detail.totals.costs, home_detail.totals.capex), (8000, 0));
        assert!(home_detail.capex_lines.is_empty());

        let old_detail = query_property_detail(&conn, old, "2026-11").unwrap();
        assert_eq!(old_detail.totals.costs, 12300);
        assert!(old_detail.comparison.iter().any(|c| c.asset_id == old));
        assert_eq!(detail.comparison.iter().filter(|c| c.asset_id == old).count(), 0);

        let earlier = query_property_detail(&conn, rental, "2026-01").unwrap();
        assert_eq!(earlier.months.first().map(String::as_str), Some("2025-02"));
        assert_eq!(earlier.totals.income, 790000);
        assert_eq!((earlier.value, earlier.yield_rate), (None, None));
        assert_eq!(query_property_detail(&conn, 999, "2026-11").unwrap_err(), "not_found");
    }

    #[test]
    fn property_detail_values_foreign_currency_properties_at_the_period_end() {
        let mut conn = setup();
        conn.execute_batch("INSERT INTO exchange_rates (currency, date, rate) VALUES ('EUR', '2026-01-01', 4.0), ('EUR', '2026-12-01', 5.0);").unwrap();
        let villa = write_asset(&conn, None, &AssetInput { currency: "EUR".into(), ..flat("Villa") }).unwrap();
        let rent = category_of(&conn, "income", None, "Rent");
        let pln = account_in(&conn, "Main", "PLN");
        post(&conn, "income", "2026-10-01", pln, 1.0, &[(1200000, Some(rent), Some(villa))]);
        write_valuation(&mut conn, villa, None, "2026-02-01", 10000000, TODAY).unwrap();
        let detail = query_property_detail(&conn, villa, "2026-11").unwrap();
        assert_eq!((detail.value, detail.value_base), (Some(10000000), Some(40000000)));
        assert!((detail.yield_rate.unwrap() - 0.03).abs() < 1e-12);
        write_valuation(&mut conn, villa, Some("2026-02-01"), "2026-02-01", 0, TODAY).unwrap();
        let detail = query_property_detail(&conn, villa, "2026-11").unwrap();
        assert_eq!((detail.value_base, detail.yield_rate), (Some(0), None));
    }

    use crate::commands::{LineInput, TransactionInput, remove_transaction, save_transaction};

    struct Capex {
        rental: i64,
        home: i64,
        repair: i64,
        gas: i64,
        rent: i64,
        pln: i64,
    }

    fn capex_setup(conn: &Connection) -> Capex {
        Capex {
            rental: write_asset(conn, None, &flat("Flat")).unwrap(),
            home: write_asset(conn, None, &AssetInput { role: "own_use".into(), ..flat("Home") }).unwrap(),
            repair: category_of(conn, "expense", Some("capital"), "Renovation"),
            gas: category_of(conn, "expense", Some("operating"), "Gas"),
            rent: category_of(conn, "income", None, "Rent"),
            pln: account_in(conn, "Main", "PLN"),
        }
    }

    fn line(amount: i64, category: i64, asset: Option<i64>, flag: bool) -> LineInput {
        LineInput { id: None, amount, category_id: Some(category), asset_id: asset, increases_asset_value: flag, ..Default::default() }
    }

    fn spend(kind: &str, date: &str, account: i64, lines: Vec<LineInput>) -> TransactionInput {
        TransactionInput {
            kind: kind.into(),
            date: date.into(),
            description: "Bathroom".into(),
            account_id: account,
            to_account_id: None,
            amount: lines.iter().map(|l| l.amount).sum(),
            amount_to: None,
            lines,
        }
    }

    fn increments(conn: &Connection, asset_id: i64) -> Vec<(String, i64, Option<String>)> {
        query_valuations(conn, asset_id)
            .unwrap()
            .into_iter()
            .filter(|v| v.source == "capitalised")
            .map(|v| (v.date, v.value, v.description))
            .collect()
    }

    fn line_flags(conn: &Connection, transaction_id: i64) -> Vec<bool> {
        let mut stmt = conn.prepare("SELECT increases_asset_value FROM transaction_lines WHERE transaction_id = ?1 ORDER BY id").unwrap();
        stmt.query_map(params![transaction_id], |r| r.get(0)).unwrap().collect::<rusqlite::Result<_>>().unwrap()
    }

    #[test]
    fn value_increase_is_allowed_only_on_capital_lines_of_properties() {
        let mut conn = setup();
        let c = capex_setup(&conn);
        let refused = |conn: &mut Connection, input: TransactionInput| save_transaction(conn, None, &input).unwrap_err();
        let not_allowed = "value_increase_not_allowed";
        assert_eq!(refused(&mut conn, spend("expense", "2026-03-15", c.pln, vec![line(100, c.gas, Some(c.rental), true)])), not_allowed);
        assert_eq!(refused(&mut conn, spend("expense", "2026-03-15", c.pln, vec![line(100, c.repair, None, true)])), not_allowed);
        let gold = write_asset(&conn, None, &AssetInput { kind: "precious_metal".into(), role: "own_use".into(), ..flat("Gold") }).unwrap();
        assert_eq!(refused(&mut conn, spend("expense", "2026-03-15", c.pln, vec![line(100, c.repair, Some(gold), true)])), not_allowed);
        assert_eq!(refused(&mut conn, spend("income", "2026-03-15", c.pln, vec![line(100, c.rent, Some(c.rental), true)])), not_allowed);
        let mixed = vec![line(100, c.repair, Some(c.rental), false), line(50, c.gas, Some(c.rental), true)];
        assert_eq!(refused(&mut conn, spend("expense", "2026-03-15", c.pln, mixed)), not_allowed);
        assert_eq!(conn.query_row("SELECT COUNT(*) FROM transactions", [], |r| r.get::<_, i64>(0)).unwrap(), 0);

        let lines = vec![line(1850000, c.repair, Some(c.rental), true), line(5000, c.gas, Some(c.rental), false)];
        let id = save_transaction(&mut conn, None, &spend("expense", "2026-03-15", c.pln, lines)).unwrap();
        assert_eq!(line_flags(&conn, id), vec![true, false]);
        assert_eq!(increments(&conn, c.rental), vec![("2026-03-15".into(), 1850000, Some("Bathroom".into()))]);
    }

    #[test]
    fn flagged_lines_raise_the_value_from_their_date() {
        let mut conn = setup();
        let c = capex_setup(&conn);
        write_valuation(&mut conn, c.rental, None, "2026-01-31", 66000000, TODAY).unwrap();
        save_transaction(&mut conn, None, &spend("expense", "2026-03-15", c.pln, vec![line(1850000, c.repair, Some(c.rental), true)])).unwrap();
        save_transaction(&mut conn, None, &spend("expense", "2026-04-02", c.pln, vec![line(210000, c.repair, Some(c.rental), false)])).unwrap();
        assert_eq!(asset_value(&conn, c.rental, "2026-03-14").unwrap(), Some((66000000, "2026-01-31".into())));
        assert_eq!(asset_value(&conn, c.rental, "2026-03-15").unwrap(), Some((67850000, "2026-03-15".into())));
        assert_eq!(asset_value(&conn, c.rental, "2026-12-31").unwrap(), Some((67850000, "2026-03-15".into())));
        let listed = query_assets(&conn, false).unwrap().into_iter().find(|a| a.id == c.rental).unwrap();
        assert_eq!((listed.value, listed.value_date.as_deref()), (Some(67850000), Some("2026-03-15")));
        assert_eq!(crate::commands::net_worth(&conn, "2026-02-28").unwrap().0, 66000000);
        assert_eq!(crate::commands::net_worth(&conn, "2026-03-31").unwrap().0, 66000000);
        assert_eq!(crate::commands::net_worth(&conn, "2026-04-30").unwrap().0, 66000000 - 210000);

        let detail = query_property_detail(&conn, c.rental, "2026-04").unwrap();
        let marked: Vec<(i64, bool)> = detail.capex_lines.iter().map(|l| (l.amount, l.increases_value)).collect();
        assert_eq!(marked, vec![(210000, false), (1850000, true)]);
        assert_eq!((detail.value, detail.totals.capex, detail.totals.costs), (Some(67850000), 2060000, 0));
        assert_eq!(query_property_month(&conn, "2026-03").unwrap().totals.rental_capex, 1850000);

        write_valuation(&mut conn, c.rental, None, "2026-03-15", 70000000, TODAY).unwrap();
        assert_eq!(asset_value(&conn, c.rental, "2026-03-31").unwrap(), Some((71850000, "2026-03-15".into())));
        write_valuation(&mut conn, c.rental, Some("2026-03-15"), "2026-06-30", 72000000, TODAY).unwrap();
        assert_eq!(asset_value(&conn, c.rental, "2026-05-31").unwrap(), Some((67850000, "2026-03-15".into())));
        assert_eq!(asset_value(&conn, c.rental, "2026-06-30").unwrap(), Some((72000000, "2026-06-30".into())));
        assert_eq!(increments(&conn, c.rental).len(), 1);
    }

    #[test]
    fn a_flagged_line_raises_the_value_of_an_own_use_home() {
        let mut conn = setup();
        let c = capex_setup(&conn);
        write_valuation(&mut conn, c.home, None, "2026-01-31", 80000000, TODAY).unwrap();
        let lines = vec![line(2500000, c.repair, Some(c.home), true), line(400000, c.repair, Some(c.home), false), line(30000, c.gas, Some(c.home), false)];
        let id = save_transaction(&mut conn, None, &spend("expense", "2026-03-15", c.pln, lines)).unwrap();
        assert_eq!(line_flags(&conn, id), vec![true, false, false]);
        assert_eq!(asset_value(&conn, c.home, "2026-03-14").unwrap(), Some((80000000, "2026-01-31".into())));
        assert_eq!(asset_value(&conn, c.home, "2026-03-15").unwrap(), Some((82500000, "2026-03-15".into())));
        assert_eq!(increments(&conn, c.home), vec![("2026-03-15".into(), 2500000, Some("Bathroom".into()))]);
        let listed = query_assets(&conn, false).unwrap().into_iter().find(|a| a.id == c.home).unwrap();
        assert_eq!((listed.value, listed.value_date.as_deref()), (Some(82500000), Some("2026-03-15")));
        assert_eq!(crate::commands::net_worth(&conn, "2026-03-31").unwrap().0, 80000000 - 400000 - 30000);

        let detail = query_property_detail(&conn, c.home, "2026-03").unwrap();
        let marked: Vec<(i64, bool)> = detail.capex_lines.iter().map(|l| (l.amount, l.increases_value)).collect();
        assert_eq!(marked.len(), 2);
        assert!(marked.contains(&(2500000, true)) && marked.contains(&(400000, false)));
        assert_eq!((detail.value, detail.totals.capex, detail.totals.costs), (Some(82500000), 2900000, 30000));
        let totals = query_property_month(&conn, "2026-03").unwrap().totals;
        assert_eq!((totals.own_use_costs, totals.own_use_capex, totals.rental_capex), (30000, 2900000, 0));

        write_valuation(&mut conn, c.home, None, "2026-03-15", 81000000, TODAY).unwrap();
        assert_eq!(asset_value(&conn, c.home, "2026-03-31").unwrap(), Some((83500000, "2026-03-15".into())));
    }

    #[test]
    fn a_flagged_line_without_a_manual_valuation_is_the_value() {
        let mut conn = setup();
        let c = capex_setup(&conn);
        save_transaction(&mut conn, None, &spend("expense", "2026-03-15", c.pln, vec![line(1850000, c.repair, Some(c.rental), true)])).unwrap();
        assert_eq!(asset_value(&conn, c.rental, "2026-03-14").unwrap(), None);
        assert_eq!(asset_value(&conn, c.rental, "2026-03-15").unwrap(), Some((1850000, "2026-03-15".into())));
    }

    #[test]
    fn two_flagged_lines_on_one_day_both_count() {
        let mut conn = setup();
        let c = capex_setup(&conn);
        write_valuation(&mut conn, c.rental, None, "2026-01-31", 1000000, TODAY).unwrap();
        let split = vec![line(30000, c.repair, Some(c.rental), true), line(20000, c.repair, Some(c.rental), true), line(5000, c.repair, Some(c.rental), false)];
        save_transaction(&mut conn, None, &spend("expense", "2026-03-15", c.pln, split)).unwrap();
        save_transaction(&mut conn, None, &spend("expense", "2026-03-15", c.pln, vec![line(7000, c.repair, Some(c.rental), true)])).unwrap();
        assert_eq!(asset_value(&conn, c.rental, "2026-03-15").unwrap(), Some((1057000, "2026-03-15".into())));
        let listed: Vec<i64> = increments(&conn, c.rental).into_iter().map(|v| v.1).collect();
        assert_eq!(listed, vec![7000, 20000, 30000]);
        let all = query_valuations(&conn, c.rental).unwrap();
        assert_eq!(all.last().map(|v| v.source.as_str()), Some("manual"));
        assert!(all.iter().filter(|v| v.source == "capitalised").all(|v| v.line_id.is_some() && v.transaction_id.is_some()));
    }

    #[test]
    fn editing_deleting_and_undoing_the_transaction_moves_the_increase() {
        let mut conn = setup();
        let c = capex_setup(&conn);
        let input = spend("expense", "2026-03-15", c.pln, vec![line(1850000, c.repair, Some(c.rental), true)]);
        let id = save_transaction(&mut conn, None, &input).unwrap();
        assert_eq!(increments(&conn, c.rental).len(), 1);

        save_transaction(&mut conn, Some(id), &spend("expense", "2026-03-20", c.pln, vec![line(900000, c.repair, Some(c.rental), true)])).unwrap();
        assert_eq!(increments(&conn, c.rental), vec![("2026-03-20".into(), 900000, Some("Bathroom".into()))]);
        save_transaction(&mut conn, Some(id), &spend("expense", "2026-03-20", c.pln, vec![line(900000, c.repair, Some(c.rental), false)])).unwrap();
        assert!(increments(&conn, c.rental).is_empty());
        assert_eq!(asset_value(&conn, c.rental, "2026-12-31").unwrap(), None);

        save_transaction(&mut conn, Some(id), &input).unwrap();
        let mut log = crate::commands::UndoLog::default();
        let token = log.push("anna", remove_transaction(&mut conn, id).unwrap());
        assert!(increments(&conn, c.rental).is_empty());
        log.undo(&mut conn, "anna", token).unwrap();
        assert_eq!(line_flags(&conn, id), vec![true]);
        assert_eq!(asset_value(&conn, c.rental, "2026-12-31").unwrap(), Some((1850000, "2026-03-15".into())));

        conn.execute("UPDATE categories SET expense_class = 'operating' WHERE id = ?1", params![c.repair]).unwrap();
        assert!(increments(&conn, c.rental).is_empty());
        conn.execute("UPDATE categories SET expense_class = 'capital' WHERE id = ?1", params![c.repair]).unwrap();
        conn.execute("UPDATE assets SET role = 'own_use' WHERE id = ?1", params![c.rental]).unwrap();
        assert_eq!(increments(&conn, c.rental).len(), 1);
        assert!(query_property_detail(&conn, c.rental, "2026-03").unwrap().capex_lines[0].increases_value);
        conn.execute("UPDATE assets SET kind = 'vehicle', role = 'vehicle' WHERE id = ?1", params![c.rental]).unwrap();
        assert!(increments(&conn, c.rental).is_empty());
    }

    #[test]
    fn foreign_currency_increases_are_converted_to_the_property_currency() {
        let mut conn = setup();
        let c = capex_setup(&conn);
        conn.execute_batch("INSERT INTO exchange_rates (currency, date, rate) VALUES ('EUR', '2026-01-01', 4.0), ('EUR', '2026-03-01', 4.25);").unwrap();
        let villa = write_asset(&conn, None, &AssetInput { currency: "EUR".into(), ..flat("Villa") }).unwrap();
        let loft = write_asset(&conn, None, &AssetInput { currency: "USD".into(), ..flat("Loft") }).unwrap();
        let eur = account_in(&conn, "Euro", "EUR");

        save_transaction(&mut conn, None, &spend("expense", "2026-03-15", c.pln, vec![line(850000, c.repair, Some(villa), true)])).unwrap();
        save_transaction(&mut conn, None, &spend("expense", "2026-02-10", eur, vec![line(12345, c.repair, Some(villa), true)])).unwrap();
        save_transaction(&mut conn, None, &spend("expense", "2026-02-10", eur, vec![line(10000, c.repair, Some(c.rental), true)])).unwrap();
        let villa_rows: Vec<(String, i64)> = increments(&conn, villa).into_iter().map(|v| (v.0, v.1)).collect();
        assert_eq!(villa_rows, vec![("2026-03-15".into(), 200000), ("2026-02-10".into(), 12345)]);
        assert_eq!(increments(&conn, c.rental).into_iter().map(|v| v.1).collect::<Vec<_>>(), vec![40000]);
        assert_eq!(asset_value(&conn, villa, "2026-03-31").unwrap(), Some((212345, "2026-03-15".into())));

        let refused = save_transaction(&mut conn, None, &spend("expense", "2026-03-15", c.pln, vec![line(1000, c.repair, Some(loft), true)]));
        assert_eq!(refused.unwrap_err(), "missing_asset_rate");
        save_transaction(&mut conn, None, &spend("expense", "2026-03-15", c.pln, vec![line(1000, c.repair, Some(loft), false)])).unwrap();
    }

    #[test]
    fn archived_properties_keep_their_increases() {
        let mut conn = setup();
        let c = capex_setup(&conn);
        let input = spend("expense", "2026-03-15", c.pln, vec![line(1850000, c.repair, Some(c.rental), true)]);
        let id = save_transaction(&mut conn, None, &input).unwrap();
        hand_over(&mut conn, c.rental, "2026-06-15");
        assert_eq!(save_transaction(&mut conn, None, &input).unwrap_err(), "asset_archived");
        save_transaction(&mut conn, Some(id), &spend("expense", "2026-03-16", c.pln, vec![line(1850000, c.repair, Some(c.rental), true)])).unwrap();
        assert_eq!(increments(&conn, c.rental).len(), 1);
        let archived = query_assets(&conn, true).unwrap().into_iter().find(|a| a.id == c.rental).unwrap();
        assert_eq!(archived.value, Some(1850000));
        assert_eq!(crate::commands::net_worth(&conn, "2026-06-14").unwrap().0, 0);
        assert_eq!(crate::commands::net_worth(&conn, "2026-06-15").unwrap().0, -1850000);
    }

    fn sell(price: Option<i64>, account_id: Option<i64>, date: &str) -> DisposalInput {
        DisposalInput { disposal: "sold".into(), date: date.into(), price, account_id, note: String::new() }
    }

    fn count(conn: &Connection, sql: &str) -> i64 {
        conn.query_row(sql, [], |r| r.get(0)).unwrap()
    }

    #[test]
    fn a_sale_books_the_price_on_the_account_and_leaves_operating_figures_alone() {
        let mut conn = setup();
        let c = capex_setup(&conn);
        write_valuation(&mut conn, c.rental, None, "2026-01-10", 60000000, TODAY).unwrap();
        save_transaction(&mut conn, None, &spend("income", "2026-11-02", c.pln, vec![line(300000, c.rent, Some(c.rental), false)])).unwrap();
        save_transaction(&mut conn, None, &spend("expense", "2026-11-05", c.pln, vec![line(20000, c.gas, Some(c.rental), false)])).unwrap();
        let before = query_property_month(&conn, "2026-11").unwrap();

        dispose_asset(&mut conn, c.rental, &sell(Some(65000000), Some(c.pln), "2026-11-20"), TODAY).unwrap();

        let (transaction_id, kind, date, description, amount): (i64, String, String, String, i64) = conn
            .query_row(
                "SELECT id, kind, date, description, amount FROM transactions WHERE id = (SELECT sale_transaction_id FROM assets WHERE id = ?1)",
                params![c.rental],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .unwrap();
        assert_eq!((kind.as_str(), date.as_str(), description.as_str(), amount), ("income", "2026-11-20", "Sprzedaż: Flat", 65000000));
        assert_eq!(count(&conn, &format!("SELECT COUNT(*) FROM transaction_lines WHERE transaction_id = {transaction_id}")), 0);
        assert_eq!(count(&conn, "SELECT SUM(base_amount) FROM line_values WHERE category_kind = 'income'"), 300000);
        let after = query_property_month(&conn, "2026-11").unwrap();
        assert_eq!(after.totals, before.totals);
        assert_eq!(figures(&after, c.rental), (300000, 20000, 0, 280000));
        assert!(query_property_month(&conn, "2026-12").unwrap().rows.iter().all(|r| r.asset_id != c.rental));

        let worth = |conn: &Connection, date: &str| crate::commands::net_worth(conn, date).unwrap().0;
        assert_eq!(worth(&conn, "2026-11-19"), 60000000 + 300000 - 20000);
        assert_eq!(worth(&conn, "2026-11-20"), 65000000 + 300000 - 20000);

        let sold = query_assets(&conn, true).unwrap().into_iter().find(|a| a.id == c.rental).unwrap();
        assert_eq!(
            (sold.disposal.as_deref(), sold.disposed_on.as_deref(), sold.sale_price, sold.sale_account_name.as_deref(), sold.sale_currency.as_deref()),
            (Some("sold"), Some("2026-11-20"), Some(65000000), Some("Main"), Some("PLN"))
        );
        let detail = query_property_detail(&conn, c.rental, "2026-12").unwrap();
        assert_eq!((detail.totals.income, detail.totals.costs), (300000, 20000));

        assert_eq!(crate::commands::remove_transaction(&mut conn, transaction_id).unwrap_err(), "sale_transaction_locked");
        let edit = spend("income", "2026-11-20", c.pln, vec![line(65000000, c.rent, None, false)]);
        assert_eq!(save_transaction(&mut conn, Some(transaction_id), &edit).unwrap_err(), "sale_transaction_locked");

        undo_disposal(&mut conn, c.rental).unwrap();
        assert_eq!(count(&conn, &format!("SELECT COUNT(*) FROM transactions WHERE id = {transaction_id}")), 0);
        assert_eq!(worth(&conn, "2026-11-20"), 60000000 + 300000 - 20000);
        assert!(query_assets(&conn, false).unwrap().iter().any(|a| a.id == c.rental && a.sale_price.is_none()));
    }

    #[test]
    fn a_sale_in_english_and_a_sale_for_nothing() {
        let mut conn = setup();
        let c = capex_setup(&conn);
        conn.execute("INSERT OR REPLACE INTO settings (key, value) VALUES ('locale', 'en')", []).unwrap();
        dispose_asset(&mut conn, c.rental, &sell(Some(100), Some(c.pln), "2026-05-01"), TODAY).unwrap();
        assert_eq!(conn.query_row("SELECT description FROM transactions", [], |r| r.get::<_, String>(0)).unwrap(), "Sale: Flat");
        dispose_asset(&mut conn, c.home, &sell(Some(0), Some(c.pln), "2026-05-01"), TODAY).unwrap();
        let home = query_assets(&conn, true).unwrap().into_iter().find(|a| a.id == c.home).unwrap();
        assert_eq!((home.disposal.as_deref(), home.sale_price), (Some("sold"), Some(0)));
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM transactions"), 1);
        undo_disposal(&mut conn, c.home).unwrap();
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM transactions"), 1);
    }

    #[test]
    fn a_hand_over_moves_no_money_and_counts_until_the_day_before() {
        let mut conn = setup();
        let c = capex_setup(&conn);
        write_valuation(&mut conn, c.home, None, "2026-01-10", 40000000, TODAY).unwrap();
        save_transaction(&mut conn, None, &spend("expense", "2026-09-05", c.pln, vec![line(15000, c.gas, Some(c.home), false)])).unwrap();
        hand_over(&mut conn, c.home, "2026-09-15");
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM transactions"), 1);
        assert_eq!(crate::commands::net_worth(&conn, "2026-09-14").unwrap().0, 40000000 - 15000);
        assert_eq!(crate::commands::net_worth(&conn, "2026-09-15").unwrap().0, -15000);
        assert_eq!(figures(&query_property_month(&conn, "2026-09").unwrap(), c.home), (0, 15000, 0, -15000));
        assert!(query_property_month(&conn, "2026-10").unwrap().rows.iter().all(|r| r.asset_id != c.home));
        let input = spend("expense", "2026-09-20", c.pln, vec![line(100, c.gas, Some(c.home), false)]);
        assert_eq!(save_transaction(&mut conn, None, &input).unwrap_err(), "asset_archived");
    }

    #[test]
    fn disposal_input_is_validated() {
        let mut conn = setup();
        let c = capex_setup(&conn);
        let car = write_asset(&conn, None, &AssetInput { kind: "vehicle".into(), role: "vehicle".into(), ..flat("Car") }).unwrap();
        let eur = account_in(&conn, "Euro", "EUR");
        let closed = account_in(&conn, "Closed", "PLN");
        conn.execute("UPDATE accounts SET archived_at = datetime('now') WHERE id = ?1", params![closed]).unwrap();
        let mut refused = |id: i64, input: DisposalInput| dispose_asset(&mut conn, id, &input, TODAY).unwrap_err();
        assert_eq!(refused(999, sell(Some(1), Some(c.pln), "2026-05-01")), "not_found");
        assert_eq!(refused(car, sell(Some(1), Some(c.pln), "2026-05-01")), "invalid_asset_kind");
        assert_eq!(refused(c.rental, DisposalInput { disposal: "lost".into(), ..sell(None, None, "2026-05-01") }), "invalid_disposal");
        assert_eq!(refused(c.rental, sell(Some(1), Some(c.pln), "2026-02-30")), "invalid_date");
        assert_eq!(refused(c.rental, sell(Some(1), Some(c.pln), "2027-01-01")), "disposal_in_future");
        assert_eq!(refused(c.rental, sell(None, Some(c.pln), "2026-05-01")), "invalid_sale_price");
        assert_eq!(refused(c.rental, sell(Some(-1), Some(c.pln), "2026-05-01")), "invalid_sale_price");
        assert_eq!(refused(c.rental, sell(Some(1), None, "2026-05-01")), "account_required");
        assert_eq!(refused(c.rental, sell(Some(1), Some(999), "2026-05-01")), "account_required");
        assert_eq!(refused(c.rental, sell(Some(1), Some(closed), "2026-05-01")), "account_archived");
        assert_eq!(refused(c.rental, sell(Some(1), Some(eur), "2026-05-01")), "missing_rate");
        dispose_asset(&mut conn, c.rental, &sell(Some(1), Some(c.pln), "2026-12-31"), TODAY).unwrap();
        assert_eq!(dispose_asset(&mut conn, c.rental, &sell(Some(1), Some(c.pln), "2026-12-31"), TODAY).unwrap_err(), "asset_disposed");
        let again = DisposalInput { disposal: "handed_over".into(), ..sell(None, None, "2026-12-31") };
        assert_eq!(dispose_asset(&mut conn, c.rental, &again, TODAY).unwrap_err(), "asset_disposed");
    }

    #[test]
    fn the_disposal_migration_marks_archived_properties_as_handed_over() {
        let conn = Connection::open_in_memory().unwrap();
        for sql in [
            include_str!("../migrations/0001_initial.sql"),
            include_str!("../migrations/0002_recurring_occurrences.sql"),
            include_str!("../migrations/0003_profile_photo.sql"),
            include_str!("../migrations/0004_bill_skips.sql"),
        ] {
            conn.execute_batch(sql).unwrap();
        }
        conn.execute_batch(
            "PRAGMA user_version = 4;
             INSERT INTO currencies (code, name, is_base) VALUES ('PLN', 'zloty', 1);
             INSERT INTO assets (id, kind, role, name, currency, archived_at) VALUES
                (1, 'real_estate', 'rental', 'Old flat', 'PLN', '2026-03-04 21:15:00'),
                (2, 'real_estate', 'own_use', 'Home', 'PLN', NULL),
                (3, 'vehicle', 'vehicle', 'Old car', 'PLN', '2026-02-01 08:00:00'),
                (4, 'other', 'own_use', 'Garage', 'PLN', '2025-12-31 23:59:59');",
        )
        .unwrap();
        db::migrate(&conn).unwrap();
        assert_eq!(count(&conn, "PRAGMA user_version"), db::schema_version());
        let mut stmt = conn.prepare("SELECT id, disposal, archived_at FROM assets ORDER BY id").unwrap();
        let rows: Vec<(i64, Option<String>, Option<String>)> =
            stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).unwrap().collect::<rusqlite::Result<_>>().unwrap();
        assert_eq!(
            rows,
            vec![
                (1, Some("handed_over".into()), Some("2026-03-04".into())),
                (2, None, None),
                (3, None, Some("2026-02-01 08:00:00".into())),
                (4, Some("handed_over".into()), Some("2025-12-31".into())),
            ]
        );
        let listed = query_assets(&conn, true).unwrap();
        let old = listed.iter().find(|a| a.id == 1).unwrap();
        assert_eq!((old.disposed_on.as_deref(), old.sale_price, old.disposal_note.as_str()), (Some("2026-03-04"), None, ""));
    }

    fn bought(name: &str, date: Option<&str>, price: Option<i64>) -> AssetInput {
        AssetInput { purchase_date: date.map(String::from), purchase_price: price, ..flat(name) }
    }

    #[test]
    fn the_purchase_price_is_the_first_valuation_from_the_purchase_date() {
        let mut conn = setup();
        let id = write_asset(&conn, None, &bought("Flat", Some("2021-06-15"), Some(62500000))).unwrap();
        assert_eq!(values(&conn, id), vec![("2021-06-15".into(), 62500000, "purchase".into())]);
        assert_eq!(asset_value(&conn, id, "2021-06-14").unwrap(), None);
        assert_eq!(asset_value(&conn, id, "2021-06-15").unwrap(), Some((62500000, "2021-06-15".into())));
        let listed = &query_assets(&conn, false).unwrap()[0];
        assert_eq!((listed.value, listed.value_date.as_deref()), (Some(62500000), Some("2021-06-15")));

        write_valuation(&mut conn, id, None, "2024-06-30", 70000000, TODAY).unwrap();
        assert_eq!(asset_value(&conn, id, "2024-06-29").unwrap(), Some((62500000, "2021-06-15".into())));
        assert_eq!(asset_value(&conn, id, "2026-12-31").unwrap(), Some((70000000, "2024-06-30".into())));
        assert_eq!(values(&conn, id).iter().map(|v| v.2.as_str()).collect::<Vec<_>>(), vec!["manual", "purchase"]);

        write_asset(&conn, Some(id), &bought("Flat", Some("2020-01-10"), Some(55000000))).unwrap();
        assert_eq!(values(&conn, id)[1], ("2020-01-10".into(), 55000000, "purchase".into()));
        assert_eq!(asset_value(&conn, id, "2021-01-01").unwrap(), Some((55000000, "2020-01-10".into())));

        write_asset(&conn, Some(id), &bought("Flat", Some("2020-01-10"), None)).unwrap();
        assert_eq!(asset_value(&conn, id, "2021-01-01").unwrap(), None);
        write_asset(&conn, Some(id), &bought("Flat", None, Some(55000000))).unwrap();
        assert_eq!(asset_value(&conn, id, "2021-01-01").unwrap(), None);
        assert_eq!(values(&conn, id).len(), 1);
    }

    #[test]
    fn a_manual_valuation_on_the_purchase_date_replaces_the_purchase_price() {
        let mut conn = setup();
        let id = write_asset(&conn, None, &bought("Flat", Some("2021-06-15"), Some(62500000))).unwrap();
        write_valuation(&mut conn, id, None, "2021-06-15", 64000000, TODAY).unwrap();
        assert_eq!(values(&conn, id), vec![("2021-06-15".into(), 64000000, "manual".into())]);
        assert_eq!(asset_value(&conn, id, "2022-01-01").unwrap(), Some((64000000, "2021-06-15".into())));
        remove_valuation(&mut conn, id, "2021-06-15").unwrap();
        assert_eq!(asset_value(&conn, id, "2022-01-01").unwrap(), Some((62500000, "2021-06-15".into())));
        write_valuation(&mut conn, id, None, "2020-01-01", 50000000, TODAY).unwrap();
        assert_eq!(asset_value(&conn, id, "2022-01-01").unwrap(), Some((62500000, "2021-06-15".into())));
    }

    #[test]
    fn capital_increases_add_to_the_purchase_price_and_a_future_purchase_counts_from_its_date() {
        let conn = setup();
        let id = write_asset(&conn, None, &bought("Flat", Some("2021-06-15"), Some(62500000))).unwrap();
        conn.execute_batch(&format!(
            "INSERT INTO asset_valuations (asset_id, date, value, source) VALUES ({id}, '2021-06-15', 100000, 'capitalised'), ({id}, '2023-01-10', 500000, 'capitalised');"
        ))
        .unwrap();
        assert_eq!(asset_value(&conn, id, "2023-12-31").unwrap(), Some((63100000, "2023-01-10".into())));
        let later = write_asset(&conn, None, &bought("New", Some("2027-02-01"), Some(40000000))).unwrap();
        assert_eq!(asset_value(&conn, later, TODAY).unwrap(), None);
        assert_eq!(asset_value(&conn, later, "2027-02-01").unwrap(), Some((40000000, "2027-02-01".into())));
    }

    #[test]
    fn only_properties_get_a_purchase_valuation_and_it_counts_into_net_worth() {
        let conn = setup();
        let car = write_asset(&conn, None, &AssetInput { kind: "vehicle".into(), role: "vehicle".into(), ..bought("Car", Some("2022-01-01"), Some(9000000)) }).unwrap();
        assert_eq!(asset_value(&conn, car, "2026-01-01").unwrap(), None);
        let flat_id = write_asset(&conn, None, &bought("Flat", Some("2022-01-01"), Some(50000000))).unwrap();
        let other = write_asset(&conn, None, &AssetInput { kind: "other".into(), role: "own_use".into(), ..bought("Garage", Some("2022-01-01"), Some(3000000)) }).unwrap();
        assert_eq!(asset_value(&conn, flat_id, "2026-01-01").unwrap(), Some((50000000, "2022-01-01".into())));
        assert_eq!(asset_value(&conn, other, "2026-01-01").unwrap(), Some((3000000, "2022-01-01".into())));
        assert_eq!(crate::commands::net_worth(&conn, "2021-12-31").unwrap(), (0, false));
        assert_eq!(crate::commands::net_worth(&conn, "2022-01-01").unwrap(), (53000000, false));
    }

    #[test]
    fn a_flagged_line_on_the_valuation_day_adds_to_it() {
        let mut conn = setup();
        let c = capex_setup(&conn);
        write_valuation(&mut conn, c.rental, None, "2026-03-15", 66000000, TODAY).unwrap();
        save_transaction(&mut conn, None, &spend("expense", "2026-03-10", c.pln, vec![line(100000, c.repair, Some(c.rental), true)])).unwrap();
        save_transaction(&mut conn, None, &spend("expense", "2026-03-15", c.pln, vec![line(1850000, c.repair, Some(c.rental), true)])).unwrap();
        save_transaction(&mut conn, None, &spend("expense", "2026-04-02", c.pln, vec![line(50000, c.repair, Some(c.rental), true)])).unwrap();
        assert_eq!(asset_value(&conn, c.rental, "2026-03-14").unwrap(), Some((100000, "2026-03-10".into())));
        assert_eq!(asset_value(&conn, c.rental, "2026-03-15").unwrap(), Some((67850000, "2026-03-15".into())));
        assert_eq!(asset_value(&conn, c.rental, "2026-04-01").unwrap(), Some((67850000, "2026-03-15".into())));
        assert_eq!(asset_value(&conn, c.rental, "2026-04-02").unwrap(), Some((67900000, "2026-04-02".into())));
        assert_eq!(crate::commands::net_worth(&conn, "2026-03-31").unwrap().0, 67850000 - 1950000);
        assert_eq!(query_property_detail(&conn, c.rental, "2026-03").unwrap().value, Some(67850000));
        let listed = query_assets(&conn, false).unwrap().into_iter().find(|a| a.id == c.rental).unwrap();
        assert_eq!((listed.value, listed.value_date.as_deref()), (Some(67900000), Some("2026-04-02")));
        let history: Vec<(String, i64, String)> = values(&conn, c.rental);
        assert_eq!(
            history,
            vec![
                ("2026-04-02".into(), 50000, "capitalised".into()),
                ("2026-03-15".into(), 1850000, "capitalised".into()),
                ("2026-03-15".into(), 66000000, "manual".into()),
                ("2026-03-10".into(), 100000, "capitalised".into()),
            ]
        );
    }

    #[test]
    fn a_flagged_line_on_the_purchase_date_adds_to_the_purchase_price() {
        let mut conn = setup();
        let c = capex_setup(&conn);
        write_asset(&conn, Some(c.rental), &bought("Flat", Some("2026-03-15"), Some(62500000))).unwrap();
        save_transaction(&mut conn, None, &spend("expense", "2026-03-10", c.pln, vec![line(100000, c.repair, Some(c.rental), true)])).unwrap();
        save_transaction(&mut conn, None, &spend("expense", "2026-03-15", c.pln, vec![line(1850000, c.repair, Some(c.rental), true)])).unwrap();
        save_transaction(&mut conn, None, &spend("expense", "2026-04-02", c.pln, vec![line(50000, c.repair, Some(c.rental), true)])).unwrap();
        assert_eq!(asset_value(&conn, c.rental, "2026-03-15").unwrap(), Some((64350000, "2026-03-15".into())));
        assert_eq!(asset_value(&conn, c.rental, "2026-04-02").unwrap(), Some((64400000, "2026-04-02".into())));
        assert_eq!(query_property_detail(&conn, c.rental, "2026-03").unwrap().value, Some(64350000));
        let sources: Vec<(String, String)> = values(&conn, c.rental).into_iter().map(|v| (v.0, v.2)).collect();
        assert_eq!(sources[1..3], [("2026-03-15".into(), "capitalised".into()), ("2026-03-15".into(), "purchase".into())]);

        write_valuation(&mut conn, c.rental, None, "2026-03-15", 64000000, TODAY).unwrap();
        assert_eq!(asset_value(&conn, c.rental, "2026-03-15").unwrap(), Some((65850000, "2026-03-15".into())));
        assert_eq!(values(&conn, c.rental).iter().filter(|v| v.0 == "2026-03-15").count(), 2);
    }

    use crate::refunds::{RefundInput, RefundPayoutInput, add_refund, remove_refund, tests::insert_older_refund};

    fn refund(conn: &mut Connection, transaction_id: i64, date: &str, amount: i64, account_id: i64) -> i64 {
        let line_id = conn.query_row("SELECT MIN(id) FROM transaction_lines WHERE transaction_id = ?1", params![transaction_id], |r| r.get(0)).unwrap();
        let input = RefundInput {
            transaction_id,
            line_id,
            date: date.into(),
            payouts: vec![RefundPayoutInput { account_id, amount, received: None }],
        };
        add_refund(conn, &input, TODAY).unwrap()
    }

    fn outlay(conn: &mut Connection, c: &Capex, date: &str, amount: i64) -> i64 {
        save_transaction(conn, None, &spend("expense", date, c.pln, vec![line(amount, c.repair, Some(c.rental), true)])).unwrap()
    }

    fn value_on(conn: &Connection, asset_id: i64, date: &str) -> Option<(i64, String)> {
        asset_value(conn, asset_id, date).unwrap()
    }

    fn valued(value: i64, date: &str) -> Option<(i64, String)> {
        Some((value, date.into()))
    }

    #[test]
    fn an_older_refund_of_several_outlays_lowers_the_value_by_each_line() {
        let mut conn = setup();
        let c = capex_setup(&conn);
        write_valuation(&mut conn, c.rental, None, "2026-01-01", 50000000, TODAY).unwrap();
        let lines = vec![line(300000, c.repair, Some(c.rental), true), line(200000, c.repair, Some(c.rental), true), line(70000, c.repair, Some(c.rental), false)];
        let purchase = save_transaction(&mut conn, None, &spend("expense", "2026-02-01", c.pln, lines)).unwrap();
        let first: i64 = conn.query_row("SELECT MIN(id) FROM transaction_lines WHERE transaction_id = ?1", params![purchase], |r| r.get(0)).unwrap();
        assert_eq!(value_on(&conn, c.rental, "2026-03-01"), valued(50500000, "2026-02-01"));
        let parts = [(first, 300000), (first + 1, 50000), (first + 2, 70000)];
        let older = insert_older_refund(&conn, purchase, "2026-03-01", &parts, &[(c.pln, 420000, 420000)]);
        assert_eq!(value_on(&conn, c.rental, "2026-02-28"), valued(50500000, "2026-02-01"));
        assert_eq!(value_on(&conn, c.rental, "2026-03-01"), valued(50150000, "2026-03-01"));
        remove_refund(&mut conn, older).unwrap();
        assert_eq!(value_on(&conn, c.rental, "2026-03-01"), valued(50500000, "2026-02-01"));
    }

    #[test]
    fn refunds_lower_the_value_from_their_own_dates_so_net_worth_does_not_dip() {
        let mut conn = setup();
        let c = capex_setup(&conn);
        write_valuation(&mut conn, c.rental, None, "2026-01-01", 50000000, TODAY).unwrap();
        let roof = outlay(&mut conn, &c, "2026-02-10", 1000000);
        refund(&mut conn, roof, "2026-05-06", 600000, c.pln);
        refund(&mut conn, roof, "2026-04-05", 400000, c.pln);
        for (date, value, value_date) in [
            ("2026-02-09", 50000000, "2026-01-01"),
            ("2026-02-10", 51000000, "2026-02-10"),
            ("2026-04-04", 51000000, "2026-02-10"),
            ("2026-04-05", 50600000, "2026-04-05"),
            ("2026-05-05", 50600000, "2026-04-05"),
            ("2026-05-06", 50000000, "2026-05-06"),
            ("2026-12-31", 50000000, "2026-05-06"),
        ] {
            assert_eq!(value_on(&conn, c.rental, date), valued(value, value_date), "{date}");
            assert_eq!(crate::commands::net_worth(&conn, date).unwrap(), (50000000, false), "{date}");
        }
        let listed = query_assets(&conn, false).unwrap().into_iter().find(|a| a.id == c.rental).unwrap();
        assert_eq!((listed.value, listed.value_date.as_deref()), (Some(50000000), Some("2026-05-06")));
        let detail = query_property_detail(&conn, c.rental, "2026-04").unwrap();
        assert_eq!((detail.value, detail.value_date.as_deref(), detail.totals.capex, detail.capex_lines.len()), (Some(50600000), Some("2026-04-05"), 0, 0));
    }

    #[test]
    fn a_refund_counts_only_while_its_outlay_is_still_added() {
        let with_valuation = |date: &str| {
            let mut conn = setup();
            let c = capex_setup(&conn);
            write_valuation(&mut conn, c.rental, None, "2026-01-01", 50000000, TODAY).unwrap();
            let roof = outlay(&mut conn, &c, "2026-02-10", 1000000);
            refund(&mut conn, roof, "2026-04-05", 1000000, c.pln);
            write_valuation(&mut conn, c.rental, None, date, 52000000, TODAY).unwrap();
            let shown = ["2026-02-10", "2026-04-04", "2026-04-05", "2026-12-31"].map(|day| value_on(&conn, c.rental, day).unwrap());
            let worth = ["2026-04-04", "2026-04-05"].map(|day| crate::commands::net_worth(&conn, day).unwrap().0);
            (shown.map(|(value, day)| format!("{} {day}", value / 10000)), worth)
        };
        let between = with_valuation("2026-03-01");
        assert_eq!(between, (["5100 2026-02-10", "5200 2026-03-01", "5200 2026-03-01", "5200 2026-03-01"].map(String::from), [51000000, 52000000]));
        let after = with_valuation("2026-05-01");
        assert_eq!(after, (["5100 2026-02-10", "5100 2026-02-10", "5000 2026-04-05", "5200 2026-05-01"].map(String::from), [50000000, 50000000]));
        let before = with_valuation("2026-02-09");
        assert_eq!(before, (["5300 2026-02-10", "5300 2026-02-10", "5200 2026-04-05", "5200 2026-04-05"].map(String::from), [52000000, 52000000]));
        assert_eq!(with_valuation("2026-02-10"), before);
        let on_the_refund_date = with_valuation("2026-04-05");
        assert_eq!(on_the_refund_date, (["5100 2026-02-10", "5100 2026-02-10", "5200 2026-04-05", "5200 2026-04-05"].map(String::from), [50000000, 52000000]));
    }

    #[test]
    fn without_a_base_a_property_has_a_value_only_while_an_outlay_is_left() {
        let mut conn = setup();
        let c = capex_setup(&conn);
        let first = outlay(&mut conn, &c, "2026-02-10", 1000);
        let second = outlay(&mut conn, &c, "2026-02-12", 500);
        refund(&mut conn, first, "2026-03-01", 400, c.pln);
        assert_eq!(value_on(&conn, c.rental, "2026-03-01"), valued(1100, "2026-03-01"));
        refund(&mut conn, first, "2026-03-05", 600, c.pln);
        assert_eq!(value_on(&conn, c.rental, "2026-03-05"), valued(500, "2026-03-05"));
        let last = refund(&mut conn, second, "2026-04-01", 500, c.pln);
        assert_eq!(value_on(&conn, c.rental, "2026-03-31"), valued(500, "2026-03-05"));
        assert_eq!(value_on(&conn, c.rental, "2026-04-01"), None);
        assert_eq!(crate::commands::net_worth(&conn, "2026-04-01").unwrap().0, 0);
        assert_eq!(query_assets(&conn, false).unwrap().iter().find(|a| a.id == c.rental).unwrap().value, None);
        outlay(&mut conn, &c, "2026-05-01", 700);
        assert_eq!(value_on(&conn, c.rental, "2026-04-30"), None);
        assert_eq!(value_on(&conn, c.rental, "2026-05-01"), valued(700, "2026-05-01"));
        remove_refund(&mut conn, last).unwrap();
        assert_eq!(value_on(&conn, c.rental, "2026-04-30"), valued(500, "2026-03-05"));

        let same_day = save_transaction(&mut conn, None, &spend("expense", "2026-06-01", c.pln, vec![line(900, c.repair, Some(c.home), true)])).unwrap();
        refund(&mut conn, same_day, "2026-06-01", 900, c.pln);
        assert_eq!(value_on(&conn, c.home, "2026-06-01"), None);
    }

    #[test]
    fn a_base_of_zero_is_still_a_value_after_a_full_refund() {
        let mut conn = setup();
        let c = capex_setup(&conn);
        write_asset(&conn, Some(c.rental), &bought("Flat", Some("2026-02-10"), Some(0))).unwrap();
        write_valuation(&mut conn, c.home, None, "2026-02-01", 0, TODAY).unwrap();
        for asset_id in [c.rental, c.home] {
            let roof = save_transaction(&mut conn, None, &spend("expense", "2026-02-10", c.pln, vec![line(1000, c.repair, Some(asset_id), true)])).unwrap();
            assert_eq!(value_on(&conn, asset_id, "2026-02-10"), valued(1000, "2026-02-10"));
            refund(&mut conn, roof, "2026-03-01", 1000, c.pln);
            assert_eq!(value_on(&conn, asset_id, "2026-03-01"), valued(0, "2026-03-01"));
        }
    }

    #[test]
    fn foreign_currency_refund_steps_add_up_to_exactly_what_the_outlay_added() {
        let mut conn = setup();
        let c = capex_setup(&conn);
        conn.execute_batch("INSERT INTO exchange_rates (currency, date, rate) VALUES ('EUR', '2026-01-01', 4.2537), ('EUR', '2026-03-01', 5.0);").unwrap();
        let villa = write_asset(&conn, None, &AssetInput { currency: "EUR".into(), ..flat("Villa") }).unwrap();
        let pool = save_transaction(&mut conn, None, &spend("expense", "2026-02-10", c.pln, vec![line(10001, c.repair, Some(villa), true)])).unwrap();
        refund(&mut conn, pool, "2026-06-01", 3335, c.pln);
        refund(&mut conn, pool, "2026-04-01", 3333, c.pln);
        refund(&mut conn, pool, "2026-04-01", 3333, c.pln);
        let steps: Vec<(String, i64)> = query_valuations(&conn, villa).unwrap().into_iter().map(|v| (v.date, v.value)).collect();
        let expected = [("2026-06-01", -784), ("2026-04-01", -784), ("2026-04-01", -783), ("2026-02-10", 2351)];
        assert_eq!(steps, expected.map(|(date, value)| (date.to_string(), value)));
        assert_eq!(["2026-03-31", "2026-04-01", "2026-06-01"].map(|date| value_on(&conn, villa, date).map(|v| v.0)), [Some(2351), Some(784), None]);

        let tiny = save_transaction(&mut conn, None, &spend("expense", "2026-02-20", c.pln, vec![line(101, c.repair, Some(villa), true)])).unwrap();
        refund(&mut conn, tiny, "2026-07-01", 100, c.pln);
        assert_eq!(value_on(&conn, villa, "2026-07-01"), valued(0, "2026-07-01"));
        refund(&mut conn, tiny, "2026-07-02", 1, c.pln);
        assert_eq!(value_on(&conn, villa, "2026-07-02"), None);
    }

    #[test]
    fn the_history_keeps_the_full_outlay_and_lists_each_refund_as_a_negative_row() {
        let mut conn = setup();
        let c = capex_setup(&conn);
        write_valuation(&mut conn, c.rental, None, "2026-04-05", 50000000, TODAY).unwrap();
        let roof = outlay(&mut conn, &c, "2026-04-05", 1000);
        let first = refund(&mut conn, roof, "2026-04-05", 300, c.pln);
        let second = refund(&mut conn, roof, "2026-04-05", 200, c.pln);
        let third = refund(&mut conn, roof, "2026-06-01", 500, c.pln);
        let history = |conn: &Connection| query_valuations(conn, c.rental).unwrap().into_iter().map(|v| (v.date, v.value, v.source, v.refund_id)).collect::<Vec<_>>();
        let row = |date: &str, value: i64, source: &str, refund_id: Option<i64>| (date.to_string(), value, source.to_string(), refund_id);
        let manual = row("2026-04-05", 50000000, "manual", None);
        assert_eq!(
            history(&conn),
            vec![
                row("2026-06-01", -500, "refund", Some(third)),
                row("2026-04-05", -200, "refund", Some(second)),
                row("2026-04-05", -300, "refund", Some(first)),
                row("2026-04-05", 1000, "capitalised", None),
                manual.clone(),
            ]
        );
        let shown = &query_valuations(&conn, c.rental).unwrap()[0];
        assert_eq!((shown.transaction_id, shown.description.as_deref(), shown.category.as_deref()), (Some(roof), Some("Bathroom"), Some("Renovation")));
        assert_eq!(remove_valuation(&mut conn, c.rental, "2026-06-01").unwrap_err(), "not_found");
        assert_eq!(write_valuation(&mut conn, c.rental, Some("2026-06-01"), "2026-06-02", 1, TODAY).unwrap_err(), "not_found");

        for (off, on) in [
            ("UPDATE transaction_lines SET increases_asset_value = 0", "UPDATE transaction_lines SET increases_asset_value = 1"),
            ("UPDATE categories SET expense_class = 'operating' WHERE name = 'Renovation'", "UPDATE categories SET expense_class = 'capital' WHERE name = 'Renovation'"),
            ("UPDATE assets SET role = 'vehicle'", "UPDATE assets SET role = 'rental'"),
        ] {
            conn.execute(off, []).unwrap();
            assert_eq!(history(&conn), vec![manual.clone()], "{off}");
            assert_eq!(value_on(&conn, c.rental, "2026-12-31"), valued(50000000, "2026-04-05"), "{off}");
            conn.execute(on, []).unwrap();
            assert_eq!(history(&conn).len(), 5, "{on}");
        }
    }

    #[test]
    fn an_outlay_on_a_sold_property_can_be_refunded_to_the_account_only() {
        let mut conn = setup();
        let c = capex_setup(&conn);
        write_valuation(&mut conn, c.rental, None, "2026-01-01", 50000000, TODAY).unwrap();
        let roof = outlay(&mut conn, &c, "2026-02-10", 1000);
        let sale = DisposalInput { disposal: "sold".into(), date: "2026-03-01".into(), price: Some(60000000), account_id: Some(c.pln), note: String::new() };
        dispose_asset(&mut conn, c.rental, &sale, TODAY).unwrap();
        refund(&mut conn, roof, "2026-04-01", 1000, c.pln);
        assert_eq!(["2026-03-31", "2026-04-01"].map(|date| crate::commands::net_worth(&conn, date).unwrap().0), [59999000, 60000000]);
        undo_disposal(&mut conn, c.rental).unwrap();
        assert_eq!(crate::commands::net_worth(&conn, "2026-04-01").unwrap().0, 50000000);
        assert_eq!(conn.query_row("SELECT COUNT(*) FROM refund_lines", [], |r| r.get::<_, i64>(0)).unwrap(), 1);
    }

    fn paid(name: &str, date: Option<&str>, price: Option<i64>, account: Option<i64>) -> AssetInput {
        AssetInput { role: "own_use".into(), purchase_account_id: account, ..bought(name, date, price) }
    }

    fn purchase_of(conn: &Connection, asset_id: i64) -> Option<(i64, String, String, String, i64, i64, f64)> {
        conn.query_row(
            "SELECT t.id, t.kind, t.date, t.description, t.account_id, t.amount, t.rate_to_base
             FROM assets a JOIN transactions t ON t.id = a.purchase_transaction_id WHERE a.id = ?1",
            params![asset_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)),
        )
        .optional()
        .unwrap()
    }

    fn orphans(conn: &Connection) -> i64 {
        count(
            conn,
            "SELECT COUNT(*) FROM transactions t WHERE t.kind <> 'transfer'
               AND NOT EXISTS (SELECT 1 FROM transaction_lines l WHERE l.transaction_id = t.id)
               AND NOT EXISTS (SELECT 1 FROM assets a WHERE a.purchase_transaction_id = t.id OR a.sale_transaction_id = t.id)",
        )
    }

    #[test]
    fn a_purchase_paid_from_an_account_moves_the_balance_and_nothing_else() {
        let mut conn = setup();
        let c = capex_setup(&conn);
        save_transaction(&mut conn, None, &spend("income", "2026-04-02", c.pln, vec![line(900000, c.rent, None, false)])).unwrap();
        save_transaction(&mut conn, None, &spend("expense", "2026-04-03", c.pln, vec![line(20000, c.gas, Some(c.rental), false)])).unwrap();
        conn.execute("INSERT INTO budgets (month, category_id, planned) VALUES ('2026-04', ?1, 50000)", params![c.gas]).unwrap();
        let summary_before = serde_json::to_value(crate::commands::summary(&conn, "2026-04").unwrap()).unwrap();
        let budget_before = serde_json::to_value(crate::commands::budget_rows(&conn, "2026-04").unwrap()).unwrap();
        let worth = |conn: &Connection, date: &str| crate::commands::net_worth(conn, date).unwrap().0;
        let worth_before = worth(&conn, "2026-04-30");

        let plot = save_asset(&mut conn, None, &paid("Plot", Some("2026-04-10"), Some(5000000), Some(c.pln)), None, None).unwrap();

        let (transaction_id, kind, date, description, account, amount, rate) = purchase_of(&conn, plot).unwrap();
        assert_eq!((kind.as_str(), date.as_str(), description.as_str(), account, amount, rate), ("expense", "2026-04-10", "Zakup: Plot", c.pln, 5000000, 1.0));
        assert_eq!(count(&conn, &format!("SELECT COUNT(*) FROM transaction_lines WHERE transaction_id = {transaction_id}")), 0);
        let balance = |date: &str| crate::commands::account_balance(&conn, c.pln, date).unwrap();
        assert_eq!(balance("2026-04-09") - balance("2026-04-10"), 5000000);
        assert_eq!(worth(&conn, "2026-04-09"), worth(&conn, "2026-04-10"));
        assert_eq!(worth(&conn, "2026-04-30"), worth_before);
        let mut summary_after = serde_json::to_value(crate::commands::summary(&conn, "2026-04").unwrap()).unwrap();
        let mut summary_before = summary_before;
        assert_eq!(summary_after["funds"].as_i64().unwrap(), summary_before["funds"].as_i64().unwrap() - 5000000);
        for value in [&mut summary_after, &mut summary_before] {
            value.as_object_mut().unwrap().retain(|key, _| !key.starts_with("funds"));
        }
        assert_eq!(summary_after, summary_before);
        assert_eq!(serde_json::to_value(crate::commands::budget_rows(&conn, "2026-04").unwrap()).unwrap(), budget_before);
        let exported = crate::analysis_export::analysis(&conn, "2026-04-01", "2026-04-30").unwrap();
        assert_eq!(exported.months.iter().map(|m| (m.income, m.operating + m.capital)).collect::<Vec<_>>(), vec![(900000, 20000)]);

        let listed = query_assets(&conn, false).unwrap().into_iter().find(|a| a.id == plot).unwrap();
        assert_eq!((listed.purchase_account_id, listed.purchase_amount, listed.value), (Some(c.pln), Some(5000000), Some(5000000)));
        let row = serde_json::to_value(crate::commands::read_transactions(&conn, Some("2026-04"), None).unwrap()).unwrap();
        let booked = row.as_array().unwrap().iter().find(|t| t["id"] == transaction_id).unwrap();
        assert_eq!((booked["booking"].as_str(), booked["booking_asset_id"].as_i64()), (Some("purchase"), Some(plot)));
        assert!(row.as_array().unwrap().iter().filter(|t| t["id"] != transaction_id).all(|t| t["booking"].is_null()));
        assert!(crate::commands::suggestions(&conn, "Zakup").unwrap().is_empty());

        assert_eq!(remove_transaction(&mut conn, transaction_id).unwrap_err(), "sale_transaction_locked");
        let edit = spend("expense", "2026-04-10", c.pln, vec![line(5000000, c.gas, Some(plot), false)]);
        assert_eq!(save_transaction(&mut conn, Some(transaction_id), &edit).unwrap_err(), "sale_transaction_locked");
        assert_eq!(purchase_of(&conn, plot).unwrap().5, 5000000);
    }

    #[test]
    fn the_property_dialog_updates_and_removes_its_purchase_in_place() {
        let mut conn = setup();
        let c = capex_setup(&conn);
        let savings = account_in(&conn, "Savings", "PLN");
        let plot = save_asset(&mut conn, None, &paid("Plot", Some("2026-04-10"), Some(5000000), Some(c.pln)), None, None).unwrap();
        let first = purchase_of(&conn, plot).unwrap().0;

        save_asset(&mut conn, Some(plot), &paid("Garden plot", Some("2026-05-02"), Some(6000000), Some(savings)), None, None).unwrap();
        let moved = purchase_of(&conn, plot).unwrap();
        assert_eq!((moved.0, moved.2.as_str(), moved.3.as_str(), moved.4, moved.5), (first, "2026-05-02", "Zakup: Garden plot", savings, 6000000));
        assert_eq!((count(&conn, "SELECT COUNT(*) FROM transactions"), orphans(&conn)), (1, 0));

        save_asset(&mut conn, Some(plot), &paid("Garden plot", Some("2026-05-02"), Some(6000000), None), None, None).unwrap();
        assert_eq!(purchase_of(&conn, plot), None);
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM transactions"), 0);
        assert_eq!(count(&conn, &format!("SELECT COUNT(*) FROM assets WHERE id = {plot} AND purchase_transaction_id IS NULL")), 1);

        save_asset(&mut conn, Some(plot), &paid("Garden plot", Some("2026-05-02"), Some(6000000), Some(c.pln)), None, None).unwrap();
        let again = purchase_of(&conn, plot).unwrap().0;
        dispose_asset(&mut conn, plot, &sell(Some(7000000), Some(savings), "2026-06-01"), TODAY).unwrap();
        undo_disposal(&mut conn, plot).unwrap();
        assert_eq!(purchase_of(&conn, plot).map(|p| p.0), Some(again));
        assert_eq!((count(&conn, "SELECT COUNT(*) FROM transactions"), orphans(&conn)), (1, 0));
    }

    #[test]
    fn purchase_sale_and_forgiveness_without_a_stored_rate_take_the_rate_of_their_time() {
        let mut conn = setup();
        let c = capex_setup(&conn);
        let euro = account_in(&conn, "Euro", "EUR");
        conn.execute_batch(&format!(
            "INSERT INTO transactions (kind, date, description, account_id, amount, rate_to_base) VALUES ('income', '2026-02-01', 'x', {euro}, 100, 4.4), ('income', '2026-05-01', 'y', {euro}, 100, 4.5);
             INSERT INTO accounts (name, type, loan_direction, counterparty, currency, opening_balance, opening_date) VALUES ('Lent euro', 'loan', 'lent', 'Friend', 'EUR', 50000, '2026-01-01');"
        ))
        .unwrap();
        let lent = conn.last_insert_rowid();
        let home = |name: &str, date: &str| AssetInput { purchase_amount: Some(9300000), ..paid(name, Some(date), Some(40000000), Some(euro)) };
        let id = save_asset(&mut conn, None, &home("Villa", "2026-03-01"), None, None).unwrap();
        assert_eq!(purchase_of(&conn, id).unwrap().6, 4.4);
        conn.execute("UPDATE transactions SET rate_to_base = 4.9 WHERE id = (SELECT purchase_transaction_id FROM assets WHERE id = ?1)", params![id]).unwrap();
        save_asset(&mut conn, Some(id), &home("Villa renamed", "2026-03-01"), None, None).unwrap();
        assert_eq!(purchase_of(&conn, id).unwrap().6, 4.9);
        save_asset(&mut conn, Some(id), &home("Villa renamed", "2026-03-02"), None, None).unwrap();
        assert_eq!(purchase_of(&conn, id).unwrap().6, 4.4);

        dispose_asset(&mut conn, c.rental, &sell(Some(100000), Some(euro), "2026-06-01"), TODAY).unwrap();
        let sale: f64 = conn.query_row("SELECT t.rate_to_base FROM assets a JOIN transactions t ON t.id = a.sale_transaction_id WHERE a.id = ?1", params![c.rental], |r| r.get(0)).unwrap();
        assert_eq!(sale, 4.5);

        let forgiven = crate::loans::forgive(&mut conn, lent, 10000, "2026-04-01", TODAY).unwrap();
        let rate: f64 = conn.query_row("SELECT rate_to_base FROM transactions WHERE id = ?1", params![forgiven], |r| r.get(0)).unwrap();
        assert_eq!(rate, 4.4);
    }

    #[test]
    fn a_purchase_from_an_account_in_another_currency_takes_the_amount_entered() {
        let mut conn = setup();
        let c = capex_setup(&conn);
        let euro = account_in(&conn, "Euro", "EUR");
        conn.execute("INSERT INTO exchange_rates (currency, date, rate) VALUES ('EUR', '2025-01-01', 4.3)", []).unwrap();
        let abroad = AssetInput { currency: "EUR".into(), ..paid("Abroad", Some("2025-05-15"), Some(12000000), Some(c.pln)) };
        assert_eq!(save_asset(&mut conn, None, &abroad, None, None).unwrap_err(), "purchase_amount_required");
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM assets WHERE name = 'Abroad'"), 0);
        let abroad = AssetInput { purchase_amount: Some(51600000), ..abroad };
        let id = save_asset(&mut conn, None, &abroad, None, None).unwrap();
        let booked = purchase_of(&conn, id).unwrap();
        assert_eq!((booked.4, booked.5, booked.6), (c.pln, 51600000, 1.0));
        assert_eq!(query_assets(&conn, false).unwrap().into_iter().find(|a| a.id == id).unwrap().purchase_amount, Some(51600000));

        let home = paid("Home abroad", Some("2025-05-15"), Some(40000000), Some(euro));
        let home = AssetInput { purchase_amount: Some(9300000), ..home };
        let home_id = save_asset(&mut conn, None, &home, None, None).unwrap();
        let booked = purchase_of(&conn, home_id).unwrap();
        assert_eq!((booked.4, booked.5, booked.6), (euro, 9300000, 4.3));
        let same = AssetInput { purchase_amount: Some(1), ..paid("Plot", Some("2025-05-15"), Some(300000), Some(c.pln)) };
        let plot = save_asset(&mut conn, None, &same, None, None).unwrap();
        assert_eq!(purchase_of(&conn, plot).unwrap().5, 300000);
    }

    #[test]
    fn a_purchase_from_an_account_is_validated_and_a_failure_saves_nothing() {
        let mut conn = setup();
        let c = capex_setup(&conn);
        conn.execute(
            "INSERT INTO accounts (name, type, loan_direction, counterparty, currency, opening_balance, opening_date) VALUES ('Lent', 'loan', 'lent', 'Friend', 'PLN', 0, '2026-01-01')",
            [],
        )
        .unwrap();
        let lent = conn.last_insert_rowid();
        let closed = account_in(&conn, "Closed", "PLN");
        conn.execute("UPDATE accounts SET archived_at = '2026-02-01' WHERE id = ?1", params![closed]).unwrap();
        let usd = account_in(&conn, "Dollars", "USD");
        let mut check = |input: AssetInput| save_asset(&mut conn, None, &input, None, None).unwrap_err();
        assert_eq!(check(paid("A", None, Some(100), Some(c.pln))), "date_required");
        assert_eq!(check(paid("A", Some("2026-03-01"), None, Some(c.pln))), "purchase_price_required");
        assert_eq!(check(paid("A", Some("2026-03-01"), Some(0), Some(c.pln))), "purchase_price_required");
        assert_eq!(check(paid("A", Some("2026-03-01"), Some(100), Some(lent))), "account_required");
        assert_eq!(check(paid("A", Some("2026-03-01"), Some(100), Some(9999))), "account_required");
        assert_eq!(check(paid("A", Some("2026-03-01"), Some(100), Some(closed))), "account_archived");
        assert_eq!(check(AssetInput { purchase_amount: Some(50), ..paid("A", Some("2026-03-01"), Some(100), Some(usd)) }), "missing_rate");
        let car = AssetInput { kind: "vehicle".into(), role: "vehicle".into(), ..paid("Car", Some("2026-03-01"), Some(100), Some(c.pln)) };
        assert_eq!(check(car), "invalid_asset_kind");
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM assets"), 2);
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM transactions"), 0);

        save_asset(&mut conn, Some(c.home), &paid("Home", Some("2026-03-01"), Some(100), Some(c.pln)), None, None).unwrap();
        conn.execute("UPDATE accounts SET archived_at = '2026-04-01' WHERE id = ?1", params![c.pln]).unwrap();
        save_asset(&mut conn, Some(c.home), &paid("Home", Some("2026-03-02"), Some(200), Some(c.pln)), None, None).unwrap();
        assert_eq!(purchase_of(&conn, c.home).unwrap().5, 200);
        let before = purchase_of(&conn, c.home);
        assert_eq!(save_asset(&mut conn, Some(c.home), &paid("Home", None, Some(200), Some(c.pln)), None, None).unwrap_err(), "date_required");
        assert_eq!(purchase_of(&conn, c.home), before);
    }

    #[test]
    fn no_line_bookings_are_locked_and_a_loan_one_can_still_be_deleted() {
        let mut conn = setup();
        let c = capex_setup(&conn);
        conn.execute(
            "INSERT INTO accounts (name, type, loan_direction, counterparty, currency, opening_balance, opening_date) VALUES ('Lent', 'loan', 'lent', 'Friend', 'PLN', 100000, '2026-01-01')",
            [],
        )
        .unwrap();
        let lent = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO transactions (kind, date, description, account_id, amount, rate_to_base) VALUES ('expense', '2026-05-01', 'Forgiveness: Lent', ?1, 40000, 1.0)",
            params![lent],
        )
        .unwrap();
        let forgiven = conn.last_insert_rowid();
        let rows = serde_json::to_value(crate::commands::read_transactions(&conn, Some("2026-05"), None).unwrap()).unwrap();
        assert_eq!((rows[0]["booking"].as_str(), rows[0]["booking_asset_id"].is_null()), (Some("forgiveness"), true));
        let edit = spend("expense", "2026-05-01", lent, vec![line(40000, c.gas, None, false)]);
        assert_eq!(save_transaction(&mut conn, Some(forgiven), &edit).unwrap_err(), "sale_transaction_locked");
        assert!(crate::commands::suggestions(&conn, "Forgiveness").unwrap().is_empty());
        remove_transaction(&mut conn, forgiven).unwrap();
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM transactions"), 0);
    }
}
