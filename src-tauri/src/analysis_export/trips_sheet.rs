use super::Texts;
use super::xlsx::{Cell, Sheet, amount, bold, bold_amount, date, header, text};
use crate::trips::costs::{Participant, TripCost, participants, trip_costs};
use crate::trips::trip_totals;
use rusqlite::Connection;

struct Repayment {
    trip: String,
    date: String,
    from: String,
    to: String,
    amount: i64,
    currency: String,
    account: Option<String>,
}

fn trips(conn: &Connection) -> rusqlite::Result<Vec<(i64, String)>> {
    conn.prepare("SELECT id, name FROM trips ORDER BY COALESCE(start_date, end_date, '9999'), name, id")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect()
}

fn repayments(conn: &Connection) -> rusqlite::Result<Vec<Repayment>> {
    conn.prepare(
        "SELECT p.name, s.date, f.name, o.name, s.amount, s.currency,
                COALESCE((SELECT a.name FROM transactions x JOIN accounts a ON a.id = x.account_id WHERE x.id = s.payment_transaction_id),
                         (SELECT a.name FROM refunds r JOIN refund_payouts y ON y.refund_id = r.id JOIN accounts a ON a.id = y.account_id
                          WHERE r.trip_settlement_id = s.id ORDER BY r.id LIMIT 1),
                         (SELECT a.name FROM transactions x JOIN accounts a ON a.id = x.account_id WHERE x.id = s.excess_transaction_id))
         FROM trip_settlements s
         JOIN trips p ON p.id = s.trip_id
         JOIN trip_participants f ON f.id = s.from_participant
         JOIN trip_participants o ON o.id = s.to_participant
         ORDER BY COALESCE(p.start_date, p.end_date, '9999'), p.name, s.date, s.id",
    )?
    .query_map([], |r| {
        Ok(Repayment { trip: r.get(0)?, date: r.get(1)?, from: r.get(2)?, to: r.get(3)?, amount: r.get(4)?, currency: r.get(5)?, account: r.get(6)? })
    })?
    .collect()
}

fn decimal(minor: i64, polish: bool) -> String {
    let sign = if minor < 0 { "-" } else { "" };
    let separator = if polish { "," } else { "." };
    format!("{sign}{}{separator}{:02}", minor.abs() / 100, minor.abs() % 100)
}

fn split_text(cost: &TripCost, people: &[Participant], texts: &Texts, polish: bool) -> String {
    if cost.shares.is_empty() {
        return String::new();
    }
    if cost.shares.iter().all(|share| share.amount.is_none()) {
        return texts.trip_split_people.replace("{n}", &cost.shares.len().to_string()).replace("{total}", &people.len().to_string());
    }
    cost.shares
        .iter()
        .map(|share| {
            let name = people.iter().find(|p| p.id == share.participant_id).map(|p| p.name.as_str()).unwrap_or_default();
            format!("{name} {}", decimal(share.amount.unwrap_or(0), polish))
        })
        .collect::<Vec<_>>()
        .join("; ")
}

fn payer(cost: &TripCost, people: &[Participant], texts: &Texts) -> String {
    let me = people.iter().find(|p| p.is_me).map(|p| p.name.clone()).unwrap_or_else(|| texts.trip_me.to_string());
    cost.paid_by.and_then(|id| people.iter().find(|p| p.id == id)).map(|p| p.name.clone()).unwrap_or(me)
}

pub(super) fn trips_sheet(conn: &Connection, base: &str, texts: &Texts, polish: bool) -> rusqlite::Result<Option<Sheet>> {
    let found = trips(conn)?;
    if found.is_empty() {
        return Ok(None);
    }
    let mut rows = vec![texts.trip_columns.map(|c| header(c.replace("{base}", base))).to_vec()];
    for (id, name) in found {
        let people = participants(conn, id)?;
        for cost in trip_costs(conn, id)? {
            let linked = cost.kind == "linked";
            rows.push(vec![
                text(name.clone()),
                date(&cost.date),
                text(cost.description.clone()),
                cost.category_name.clone().map(text).unwrap_or(Cell::Empty),
                text(if linked { texts.trip_kinds[0] } else { texts.trip_kinds[1] }),
                amount(cost.amount),
                text(cost.currency.clone()),
                amount(cost.base_amount),
                text(if linked { texts.yes_no[0] } else { texts.yes_no[1] }),
                text(payer(&cost, &people, texts)),
                text(split_text(&cost, &people, texts, polish)),
            ]);
        }
        let mut total = vec![bold(texts.trip_total.replace("{name}", &name))];
        total.extend((0..6).map(|_| Cell::Empty));
        total.push(bold_amount(trip_totals(conn, id)?.total()));
        rows.push(total);
    }
    let paid = repayments(conn)?;
    if !paid.is_empty() {
        rows.push(Vec::new());
        rows.push(vec![bold(texts.trip_repayments)]);
        rows.push(texts.repayment_columns.map(header).to_vec());
        for repayment in paid {
            rows.push(vec![
                text(repayment.trip),
                date(&repayment.date),
                text(repayment.from),
                text(repayment.to),
                amount(repayment.amount),
                text(repayment.currency),
                repayment.account.map(text).unwrap_or(Cell::Empty),
            ]);
        }
    }
    let widths = vec![20.0, 12.0, 28.0, 18.0, 14.0, 14.0, 9.0, 14.0, 12.0, 16.0, 24.0];
    Ok(Some(Sheet { name: texts.trips_sheet.to_string(), widths, rows, table: false }))
}
