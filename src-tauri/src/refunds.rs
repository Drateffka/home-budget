use crate::assets::valid_date;
use crate::bank_import::links::RowLinks;
use crate::commands::{
    Db, Deleted, LINE_REFUNDED, LineInput, Res, SearchText, TransactionInput, delete_with_undo, deleted, err, properties_on, rows_of, rows_where, with_conn, with_db,
    write_transaction_in,
};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use tauri::State;

const MAX_ACCOUNTS: usize = 4;
const OTHER_INCOME: [&str; 4] = ["Inne przychody", "Other income", "Inne", "Other"];

#[derive(Deserialize, Clone)]
pub struct RefundInput {
    pub transaction_id: i64,
    pub line_id: i64,
    pub date: String,
    pub payouts: Vec<RefundPayoutInput>,
}

#[derive(Deserialize, Clone)]
pub struct RefundPayoutInput {
    pub account_id: i64,
    pub amount: i64,
    pub received: Option<i64>,
}

struct Purchase {
    kind: String,
    amount: i64,
    date: String,
    currency: String,
    description: String,
}

struct PurchaseLine {
    id: i64,
    amount: i64,
    refunded: i64,
    category: String,
}

fn purchase(conn: &Connection, id: i64) -> Res<Option<Purchase>> {
    conn.query_row(
        "SELECT t.kind, t.amount, t.date, a.currency, t.description FROM transactions t JOIN accounts a ON a.id = t.account_id WHERE t.id = ?1",
        params![id],
        |r| Ok(Purchase { kind: r.get(0)?, amount: r.get(1)?, date: r.get(2)?, currency: r.get(3)?, description: r.get(4)? }),
    )
    .optional()
    .map_err(err)
}

pub(crate) fn purchase_currency(conn: &Connection, id: i64) -> Res<Option<String>> {
    Ok(purchase(conn, id)?.map(|purchase| purchase.currency))
}

fn refundable_lines(conn: &Connection, transaction_id: i64) -> Res<Vec<PurchaseLine>> {
    conn.prepare(&format!(
        "SELECT l.id, l.amount, {LINE_REFUNDED}, COALESCE(c.name, '')
         FROM transaction_lines l LEFT JOIN categories c ON c.id = l.category_id
         WHERE l.transaction_id = ?1 AND l.to_account_id IS NULL ORDER BY l.id"
    ))
    .and_then(|mut stmt| {
        stmt.query_map(params![transaction_id], |r| Ok(PurchaseLine { id: r.get(0)?, amount: r.get(1)?, refunded: r.get(2)?, category: r.get(3)? }))?
            .collect()
    })
    .map_err(err)
}

fn account_currency(conn: &Connection, account_id: i64) -> Res<Option<String>> {
    conn.query_row("SELECT currency FROM accounts WHERE id = ?1", params![account_id], |r| r.get(0)).optional().map_err(err)
}

fn line_to_refund(conn: &Connection, input: &RefundInput) -> Res<PurchaseLine> {
    let mut left = refundable_lines(conn, input.transaction_id)?;
    left.retain(|line| line.refunded < line.amount);
    if left.is_empty() {
        return Err("refund_nothing_left".into());
    }
    left.into_iter().find(|line| line.id == input.line_id).ok_or_else(|| "refund_line_invalid".into())
}

fn received_amount(conn: &Connection, payout: &RefundPayoutInput, currency: &str) -> Res<i64> {
    let (account_currency, archived): (String, bool) = conn
        .query_row("SELECT currency, archived_at IS NOT NULL FROM accounts WHERE id = ?1", params![payout.account_id], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()
        .map_err(err)?
        .ok_or("account_required")?;
    if archived {
        return Err("account_archived".into());
    }
    if payout.amount <= 0 {
        return Err("refund_payout_required".into());
    }
    if account_currency == currency {
        return Ok(payout.amount);
    }
    payout.received.filter(|received| *received > 0).ok_or_else(|| "refund_received_required".into())
}

fn check_payouts(conn: &Connection, payouts: &[RefundPayoutInput], currency: &str) -> Res<Vec<i64>> {
    if payouts.is_empty() {
        return Err("account_required".into());
    }
    if payouts.len() > MAX_ACCOUNTS {
        return Err("refund_too_many_accounts".into());
    }
    let accounts: HashSet<i64> = payouts.iter().map(|p| p.account_id).collect();
    if accounts.len() < payouts.len() {
        return Err("refund_account_repeated".into());
    }
    payouts.iter().map(|payout| received_amount(conn, payout, currency)).collect()
}

pub(crate) fn other_income(conn: &Connection) -> Res<i64> {
    if let Some(id) = crate::trips::settlement::category_named(conn, "income", "general", &OTHER_INCOME)? {
        return Ok(id);
    }
    let english = crate::commands::read_settings(conn).map_err(err)?.get("locale").map(String::as_str) == Some("en");
    conn.execute(
        "INSERT INTO categories (kind, expense_class, name, sort_order, scope) VALUES ('income', NULL, ?1, (SELECT COALESCE(MAX(sort_order), 0) + 1 FROM categories WHERE kind = 'income'), 'general')",
        params![if english { OTHER_INCOME[1] } else { OTHER_INCOME[0] }],
    )
    .map_err(err)?;
    Ok(conn.last_insert_rowid())
}

pub(crate) fn excess_income(conn: &Connection, date: &str, description: &str, account_id: i64, amount: i64) -> Res<i64> {
    let line = LineInput { amount, category_id: Some(other_income(conn)?), ..Default::default() };
    let input = TransactionInput {
        kind: "income".into(),
        date: date.into(),
        description: description.into(),
        account_id,
        to_account_id: None,
        amount,
        amount_to: None,
        lines: vec![line],
    };
    write_transaction_in(conn, None, &input)
}

struct Excess {
    account_id: i64,
    received: i64,
}

fn split_excess(conn: &Connection, payouts: &mut Vec<RefundPayoutInput>, received: &mut Vec<i64>, line: &PurchaseLine, currency: &str) -> Res<Option<Excess>> {
    let left = line.amount - line.refunded;
    let above_left = || format!("refund_above_left|{left}|{currency}|{}", line.category);
    let total = payouts.iter().try_fold(0i64, |sum, payout| sum.checked_add(payout.amount)).ok_or_else(above_left)?;
    let excess = total - left;
    if excess <= 0 {
        return Ok(None);
    }
    let last = payouts.len() - 1;
    let account_id = payouts[last].account_id;
    if excess == payouts[last].amount && last > 0 {
        payouts.pop();
        return Ok(received.pop().map(|received| Excess { account_id, received }));
    }
    if excess >= payouts[last].amount {
        return Err(above_left());
    }
    let same_currency = account_currency(conn, account_id)?.as_deref() == Some(currency);
    let cut = if same_currency { excess } else { (received[last] as f64 * excess as f64 / payouts[last].amount as f64).round() as i64 };
    if cut <= 0 || cut >= received[last] {
        return Err(above_left());
    }
    payouts[last].amount -= excess;
    received[last] -= cut;
    Ok(Some(Excess { account_id, received: cut }))
}

pub(crate) fn add_refund(conn: &mut Connection, input: &RefundInput, today: &str) -> Res<i64> {
    let tx = conn.transaction().map_err(err)?;
    let id = add_refund_in(&tx, input, today)?;
    tx.commit().map_err(err)?;
    Ok(id)
}

pub(crate) fn add_refund_in(tx: &Connection, input: &RefundInput, today: &str) -> Res<i64> {
    let purchase = purchase(tx, input.transaction_id)?.ok_or("not_found")?;
    if purchase.kind != "expense" {
        return Err("refund_only_expenses".into());
    }
    if crate::trips::settlement::booked_transaction(tx, input.transaction_id)? {
        return Err("repayment_locked".into());
    }
    if purchase.amount <= 0 {
        return Err("refund_negative_purchase".into());
    }
    if purchase.date.as_str() > today {
        return Err("refund_purchase_in_future".into());
    }
    if !valid_date(&input.date) {
        return Err("invalid_date".into());
    }
    if input.date < purchase.date {
        return Err("refund_before_purchase".into());
    }
    if input.date.as_str() > today {
        return Err("refund_in_future".into());
    }
    let line = line_to_refund(tx, input)?;
    let mut received = check_payouts(tx, &input.payouts, &purchase.currency)?;
    let mut payouts = input.payouts.clone();
    let excess = split_excess(tx, &mut payouts, &mut received, &line, &purchase.currency)?;
    let amount: i64 = payouts.iter().map(|payout| payout.amount).sum();
    let excess_id = match &excess {
        Some(excess) => Some(excess_income(tx, &input.date, &purchase.description, excess.account_id, excess.received)?),
        None => None,
    };
    tx.execute(
        "INSERT INTO refunds (transaction_id, date, excess_transaction_id) VALUES (?1, ?2, ?3)",
        params![input.transaction_id, input.date, excess_id],
    )
    .map_err(err)?;
    let id = tx.last_insert_rowid();
    tx.execute("INSERT INTO refund_lines (refund_id, line_id, amount) VALUES (?1, ?2, ?3)", params![id, line.id, amount]).map_err(err)?;
    for (payout, received) in payouts.iter().zip(received) {
        tx.execute(
            "INSERT INTO refund_payouts (refund_id, account_id, amount, received) VALUES (?1, ?2, ?3, ?4)",
            params![id, payout.account_id, payout.amount, received],
        )
        .map_err(err)?;
    }
    Ok(id)
}

pub(crate) fn ensure_refunds_kept(conn: &Connection, transaction_id: i64, input: &TransactionInput) -> Res<()> {
    let earliest: Option<String> =
        conn.query_row("SELECT MIN(date) FROM refunds WHERE transaction_id = ?1", params![transaction_id], |r| r.get(0)).map_err(err)?;
    let Some(earliest) = earliest else { return Ok(()) };
    if input.kind != "expense" {
        return Err("refund_kind_locked".into());
    }
    if input.amount <= 0 {
        return Err("refunded_amount_positive".into());
    }
    let currency = purchase(conn, transaction_id)?.ok_or("not_found")?.currency;
    if account_currency(conn, input.account_id)?.is_some_and(|chosen| chosen != currency) {
        return Err(format!("refund_currency_locked|{currency}"));
    }
    if input.date > earliest {
        return Err(format!("date_after_refund|{earliest}"));
    }
    for saved in refundable_lines(conn, transaction_id)?.iter().filter(|line| line.refunded > 0) {
        let limit = format!("{}|{currency}|{}", saved.refunded, saved.category);
        match input.lines.iter().find(|line| line.id == Some(saved.id)) {
            None => return Err(format!("refunded_line_removed|{limit}")),
            Some(line) if line.amount < saved.refunded => return Err(format!("amount_below_refund|{limit}")),
            Some(_) => {}
        }
    }
    Ok(())
}

#[derive(Debug)]
struct RemovedRefund {
    transaction_id: i64,
    created_at: String,
    updated_at: String,
    date: String,
    lines: Vec<(i64, i64)>,
}

#[derive(Debug)]
pub struct UndoCheck {
    currencies: Vec<(i64, String)>,
    refund: Option<RemovedRefund>,
}

impl UndoCheck {
    pub(crate) fn ensure_restorable(&self, conn: &Connection) -> Res<()> {
        if let Some(refund) = &self.refund {
            refund.ensure_purchase_unchanged(conn)?;
            refund.ensure_lines_exist(conn)?;
        }
        for (account_id, currency) in &self.currencies {
            if account_currency(conn, *account_id)?.ok_or("undo_blocked")? != *currency {
                return Err("refund_undo_conflict".into());
            }
        }
        match &self.refund {
            Some(refund) => refund.ensure_still_fits(conn),
            None => Ok(()),
        }
    }
}

impl RemovedRefund {
    fn ensure_purchase_unchanged(&self, conn: &Connection) -> Res<()> {
        let (kind, created_at, updated_at): (String, String, String) = conn
            .query_row("SELECT kind, created_at, updated_at FROM transactions WHERE id = ?1", params![self.transaction_id], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })
            .optional()
            .map_err(err)?
            .ok_or("undo_blocked")?;
        if created_at != self.created_at {
            return Err("undo_blocked".into());
        }
        if updated_at != self.updated_at || kind != "expense" {
            return Err("refund_undo_conflict".into());
        }
        Ok(())
    }

    fn ensure_lines_exist(&self, conn: &Connection) -> Res<()> {
        let lines = refundable_lines(conn, self.transaction_id)?;
        if self.lines.iter().all(|(line_id, _)| lines.iter().any(|line| line.id == *line_id)) { Ok(()) } else { Err("undo_blocked".into()) }
    }

    fn ensure_still_fits(&self, conn: &Connection) -> Res<()> {
        let purchase = purchase(conn, self.transaction_id)?.ok_or("undo_blocked")?;
        let lines = refundable_lines(conn, self.transaction_id)?;
        let within_amounts = self.lines.iter().all(|(line_id, amount)| lines.iter().any(|line| line.id == *line_id && line.refunded + amount <= line.amount));
        if purchase.date <= self.date && within_amounts { Ok(()) } else { Err("refund_undo_conflict".into()) }
    }
}

fn used_currencies(conn: &Connection, transaction_id: i64, refund_id: Option<i64>) -> Res<Vec<(i64, String)>> {
    conn.prepare(
        "SELECT id, currency FROM accounts
         WHERE id = (SELECT account_id FROM transactions WHERE id = ?1)
            OR id IN (SELECT p.account_id FROM refund_payouts p JOIN refunds r ON r.id = p.refund_id
                      WHERE r.transaction_id = ?1 AND (?2 IS NULL OR r.id = ?2))
         ORDER BY id",
    )
    .and_then(|mut stmt| stmt.query_map(params![transaction_id, refund_id], |r| Ok((r.get(0)?, r.get(1)?)))?.collect())
    .map_err(err)
}

pub(crate) fn check_for_deleted_purchase(conn: &Connection, transaction_id: i64) -> Res<Option<UndoCheck>> {
    let refunded: bool =
        conn.query_row("SELECT EXISTS (SELECT 1 FROM refunds WHERE transaction_id = ?1)", params![transaction_id], |r| r.get(0)).map_err(err)?;
    if !refunded {
        return Ok(None);
    }
    Ok(Some(UndoCheck { currencies: used_currencies(conn, transaction_id, None)?, refund: None }))
}

pub(crate) fn remove_refund(conn: &mut Connection, id: i64) -> Res<Deleted> {
    if crate::trips::settlement::refund_locked(conn, id)? {
        return Err("repayment_locked".into());
    }
    let tx = conn.transaction().map_err(err)?;
    let mut refund = tx
        .query_row(
            "SELECT t.id, t.created_at, t.updated_at, r.date FROM refunds r JOIN transactions t ON t.id = r.transaction_id WHERE r.id = ?1",
            params![id],
            |r| Ok(RemovedRefund { transaction_id: r.get(0)?, created_at: r.get(1)?, updated_at: r.get(2)?, date: r.get(3)?, lines: Vec::new() }),
        )
        .optional()
        .map_err(err)?
        .ok_or("not_found")?;
    refund.lines = tx
        .prepare("SELECT line_id, amount FROM refund_lines WHERE refund_id = ?1")
        .and_then(|mut stmt| stmt.query_map(params![id], |r| Ok((r.get(0)?, r.get(1)?)))?.collect())
        .map_err(err)?;
    let check = UndoCheck { currencies: used_currencies(&tx, refund.transaction_id, Some(id))?, refund: Some(refund) };
    let excess = "id = (SELECT excess_transaction_id FROM refunds WHERE id = ?1)";
    let excess_lines = "transaction_id = (SELECT excess_transaction_id FROM refunds WHERE id = ?1)";
    let rows = vec![
        rows_where(&tx, "transactions", excess, id)?,
        rows_where(&tx, "transaction_lines", excess_lines, id)?,
        rows_of(&tx, "refunds", "id", id)?,
        rows_of(&tx, "refund_lines", "refund_id", id)?,
        rows_of(&tx, "refund_payouts", "refund_id", id)?,
    ];
    let import_links = RowLinks::of_refund(&tx, id)?;
    let excess_id: Option<i64> = tx.query_row("SELECT excess_transaction_id FROM refunds WHERE id = ?1", params![id], |r| r.get(0)).map_err(err)?;
    tx.execute("DELETE FROM refunds WHERE id = ?1", params![id]).map_err(err)?;
    if let Some(excess_id) = excess_id {
        tx.execute("DELETE FROM transactions WHERE id = ?1", params![excess_id]).map_err(err)?;
    }
    tx.commit().map_err(err)?;
    let mut removed = deleted("refund", rows, Some(check));
    removed.import_links = import_links;
    Ok(removed)
}

#[derive(Serialize, Debug, PartialEq)]
pub struct RefundLine {
    line_id: i64,
    category_id: Option<i64>,
    category_name: Option<String>,
    asset_id: Option<i64>,
    asset_name: Option<String>,
    amount: i64,
    trip_id: Option<i64>,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct RefundPayout {
    account_id: i64,
    account_name: String,
    currency: String,
    amount: i64,
    received: i64,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct RefundRow {
    pub(crate) id: i64,
    transaction_id: i64,
    date: String,
    amount: i64,
    currency: String,
    description: String,
    purchase_date: String,
    purchase_amount: i64,
    purchase_refunded: i64,
    rate_to_base: f64,
    lines: Vec<RefundLine>,
    payouts: Vec<RefundPayout>,
}

fn read_refunds(conn: &Connection, period: Option<&str>, asset_id: Option<i64>, transaction_id: Option<i64>) -> rusqlite::Result<Vec<RefundRow>> {
    let asset = crate::commands::asset_matches("l.asset_id", "?2");
    let mut stmt = conn.prepare(&format!(
        "SELECT r.id, r.transaction_id, r.date, (SELECT SUM(amount) FROM refund_lines WHERE refund_id = r.id), a.currency, t.description, t.date, t.amount,
                (SELECT SUM(l.amount) FROM refunds o JOIN refund_lines l ON l.refund_id = o.id WHERE o.transaction_id = t.id), t.rate_to_base
         FROM refunds r
         JOIN transactions t ON t.id = r.transaction_id
         JOIN accounts a ON a.id = t.account_id
         WHERE (?1 IS NULL OR substr(r.date, 1, length(?1)) = ?1)
           AND (?2 IS NULL OR EXISTS (
                SELECT 1 FROM refund_lines x JOIN transaction_lines l ON l.id = x.line_id
                WHERE x.refund_id = r.id AND {asset}))
           AND (?3 IS NULL OR r.transaction_id = ?3)
         ORDER BY r.date DESC, r.id DESC"
    ))?;
    let mut refunds: Vec<RefundRow> = stmt
        .query_map(params![period, asset_id, transaction_id], |r| {
            Ok(RefundRow {
                id: r.get(0)?,
                transaction_id: r.get(1)?,
                date: r.get(2)?,
                amount: r.get(3)?,
                currency: r.get(4)?,
                description: r.get(5)?,
                purchase_date: r.get(6)?,
                purchase_amount: r.get(7)?,
                purchase_refunded: r.get(8)?,
                rate_to_base: r.get(9)?,
                lines: Vec::new(),
                payouts: Vec::new(),
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    let chosen = "SELECT r.id FROM refunds r WHERE (?1 IS NULL OR substr(r.date, 1, length(?1)) = ?1) AND (?2 IS NULL OR r.transaction_id = ?2)";
    let mut lines: HashMap<i64, Vec<RefundLine>> = HashMap::new();
    let mut stmt = conn.prepare(&format!(
        "SELECT x.refund_id, l.id, l.category_id, c.name, l.asset_id, s.name, x.amount, l.trip_id
         FROM refund_lines x
         JOIN transaction_lines l ON l.id = x.line_id
         LEFT JOIN categories c ON c.id = l.category_id
         LEFT JOIN assets s ON s.id = l.asset_id
         WHERE x.refund_id IN ({chosen}) ORDER BY l.id"
    ))?;
    let found = stmt.query_map(params![period, transaction_id], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            RefundLine {
                line_id: r.get(1)?,
                category_id: r.get(2)?,
                category_name: r.get(3)?,
                asset_id: r.get(4)?,
                asset_name: r.get(5)?,
                amount: r.get(6)?,
                trip_id: r.get(7)?,
            },
        ))
    })?;
    for line in found {
        let (refund_id, line) = line?;
        lines.entry(refund_id).or_default().push(line);
    }
    let mut payouts: HashMap<i64, Vec<RefundPayout>> = HashMap::new();
    let mut stmt = conn.prepare(&format!(
        "SELECT p.refund_id, a.id, a.name, a.currency, p.amount, p.received FROM refund_payouts p JOIN accounts a ON a.id = p.account_id
         WHERE p.refund_id IN ({chosen}) ORDER BY a.id"
    ))?;
    let found = stmt.query_map(params![period, transaction_id], |r| {
        Ok((r.get::<_, i64>(0)?, RefundPayout { account_id: r.get(1)?, account_name: r.get(2)?, currency: r.get(3)?, amount: r.get(4)?, received: r.get(5)? }))
    })?;
    for payout in found {
        let (refund_id, payout) = payout?;
        payouts.entry(refund_id).or_default().push(payout);
    }
    for refund in refunds.iter_mut() {
        refund.lines = lines.remove(&refund.id).unwrap_or_default();
        refund.payouts = payouts.remove(&refund.id).unwrap_or_default();
    }
    Ok(refunds)
}

fn refund_matches(refund: &RefundRow, search: &SearchText, with_assets: bool) -> bool {
    let mut amounts = vec![refund.amount];
    amounts.extend(refund.payouts.iter().flat_map(|p| [p.amount, p.received]));
    let mut texts = vec![refund.description.as_str()];
    texts.extend(refund.payouts.iter().map(|p| p.account_name.as_str()));
    texts.extend(refund.lines.iter().filter_map(|l| l.category_name.as_deref()));
    if with_assets {
        texts.extend(refund.lines.iter().filter_map(|l| l.asset_name.as_deref()));
    }
    search.matches(&amounts, &texts)
}

pub(crate) fn account_refunds(conn: &Connection, account_id: i64, asset_id: Option<i64>) -> rusqlite::Result<Vec<RefundRow>> {
    let mut found = read_refunds(conn, None, asset_id, None)?;
    found.retain(|refund| refund.payouts.iter().any(|payout| payout.account_id == account_id));
    Ok(found)
}

pub(crate) fn find_refunds(conn: &Connection, period: Option<&str>, query: Option<&str>, asset_id: Option<i64>, limit: Option<usize>) -> rusqlite::Result<Vec<RefundRow>> {
    let mut found = read_refunds(conn, period, asset_id, None)?;
    if let Some(query) = query {
        let Some(search) = SearchText::new(query) else { return Ok(Vec::new()) };
        let with_assets = properties_on(conn)?;
        found.retain(|refund| refund_matches(refund, &search, with_assets));
    }
    found.truncate(limit.unwrap_or(usize::MAX));
    Ok(found)
}

#[tauri::command]
pub fn create_refund(state: State<Db>, input: RefundInput, today: String) -> Res<i64> {
    with_conn(&state, |conn| add_refund(conn, &input, &today))
}

#[tauri::command]
pub fn delete_refund(state: State<Db>, id: i64) -> Res<u64> {
    delete_with_undo(&state, |conn| remove_refund(conn, id))
}

#[tauri::command]
pub fn list_refunds(state: State<Db>, period: Option<String>, query: Option<String>, asset_id: Option<i64>, limit: Option<usize>) -> Res<Vec<RefundRow>> {
    with_db(&state, |conn| find_refunds(conn, period.as_deref(), query.as_deref(), asset_id, limit))
}

#[tauri::command]
pub fn purchase_refunds(state: State<Db>, transaction_id: i64) -> Res<Vec<RefundRow>> {
    with_db(&state, |conn| read_refunds(conn, None, None, Some(transaction_id)))
}

#[cfg(test)]
pub(crate) mod tests;

#[cfg(test)]
mod upgrade_tests;
