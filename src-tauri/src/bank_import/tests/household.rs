use super::session::World;
use super::*;
use crate::bank_import::save::{RowDecision, SavedImport, save_import};
use crate::commands::{Res, remove_transaction};
use crate::db::upgrade_tests::snapshot;
use crate::nbp::RateRequest;
use crate::refunds;
use rusqlite::params;
use rusqlite::types::Value as SqlValue;
use serde_json::{Value, json};
use std::ops::Deref;

pub const TODAY: &str = "2030-03-01";
pub const PEKAO_EURO: &str = "19124000000000000000000002";

pub type Everything = Vec<(String, Vec<Vec<SqlValue>>)>;

pub struct Household {
    world: World,
    pub main: i64,
    pub euro: i64,
    pub cash: i64,
    pub food: i64,
    pub salary: i64,
    pub power: i64,
}

impl Deref for Household {
    type Target = World;

    fn deref(&self) -> &World {
        &self.world
    }
}

pub fn no_fetch(_: &RateRequest) -> Option<String> {
    panic!("no request is allowed")
}

pub fn line(date: &str, amount: &str, currency: &str, own: &str, name: &str, title: &str) -> String {
    let (source, target) = if amount.starts_with('-') { (own, PEKAO_OTHER) } else { (PEKAO_OTHER, own) };
    format!("28.02.2030;{date}.02.2030;{name};;'{source};'{target};{title};{amount};{currency};;PRZELEW\n")
}

pub fn main_line(date: &str, amount: &str, title: &str) -> String {
    line(date, amount, "PLN", PEKAO_FIRST, "", title)
}

pub fn skip(row_id: usize) -> Value {
    json!({ "row_id": row_id, "decision": "skip" })
}

pub fn transfer(row_id: usize, other: i64, amount: Option<i64>) -> Value {
    json!({ "row_id": row_id, "description": " Move ", "decision": "transfer", "other_account_id": other, "other_amount": amount })
}

pub fn refund_of_row(row_id: usize, purchase: usize) -> Value {
    json!({ "row_id": row_id, "decision": "refund_of_row", "purchase_row_id": purchase })
}

pub fn refund(row_id: usize, (transaction, line): (i64, i64)) -> Value {
    json!({ "row_id": row_id, "decision": "refund", "transaction_id": transaction, "line_id": line })
}

pub fn category(row_id: usize, category: i64) -> Value {
    json!({ "row_id": row_id, "description": format!("Row {row_id}"), "decision": "category", "category_id": category, "asset_id": null })
}

pub fn on_property(row_id: usize, category: i64, asset: i64) -> Value {
    json!({ "row_id": row_id, "decision": "category", "category_id": category, "asset_id": asset })
}

impl Household {
    pub fn new(name: &str) -> Household {
        let world = World::new(name);
        let main = world.account("Main", "PLN", "2030-01-01", PEKAO_FIRST);
        let euro = world.account("Euro", "EUR", "2030-01-01", PEKAO_EURO);
        let cash = world.account("Cash", "PLN", "2030-02-05", "");
        world.run("INSERT INTO exchange_rates (currency, date, rate) VALUES ('EUR', '2030-01-01', 4.0), ('EUR', '2030-02-10', 4.5)");
        world.run("INSERT INTO assets (id, kind, role, name, currency) VALUES (1, 'real_estate', 'rental', 'Flat', 'PLN')");
        let [food, salary, power] = ["Jedzenie", "Wynagrodzenie", "Prąd"]
            .map(|name| world.with(|conn| conn.query_row("SELECT id FROM categories WHERE name = ?1", params![name], |r| r.get(0)).unwrap()));
        Household { world, main, euro, cash, food, salary, power }
    }

    pub fn pekao(&self, rows: &[String]) -> u64 {
        self.start(Bank::Pekao, &[pekao(&rows.concat())]).token
    }

    pub fn decide_with(&self, token: u64, decisions: &[Value], fetch: impl Fn(&RateRequest) -> Option<String>) -> Res<SavedImport> {
        let decisions: Vec<RowDecision> = decisions.iter().map(|decision| serde_json::from_value(decision.clone()).unwrap()).collect();
        save_import(&self.db, token, &decisions, TODAY, fetch)
    }

    pub fn decide(&self, token: u64, decisions: &[Value]) -> Res<SavedImport> {
        self.decide_with(token, decisions, no_fetch)
    }

    pub fn import(&self, rows: &[String], decisions: &[Value]) -> i64 {
        self.decide(self.pekao(rows), decisions).unwrap().batch_id.unwrap()
    }

    pub fn everything(&self) -> Everything {
        self.with(|conn| {
            let mut found = snapshot(conn);
            let sequence = conn
                .prepare("SELECT name, seq FROM sqlite_sequence ORDER BY name")
                .and_then(|mut stmt| stmt.query_map([], |r| Ok(vec![r.get(0)?, r.get(1)?]))?.collect())
                .unwrap();
            found.push(("sqlite_sequence".into(), sequence));
            found
        })
    }

    pub fn number(&self, sql: &str) -> i64 {
        self.with(|conn| conn.query_row(sql, [], |r| r.get(0)).unwrap())
    }

    pub fn balances(&self) -> Vec<String> {
        self.texts(
            "SELECT a.name || ' ' || (a.opening_balance + COALESCE((SELECT SUM(delta) FROM account_movements m WHERE m.account_id = a.id), 0))
             FROM accounts a ORDER BY a.id",
        )
    }

    pub fn transactions(&self) -> Vec<String> {
        self.texts(
            "SELECT concat_ws(' ', kind, date, account_id, amount, COALESCE(to_account_id, '-'), COALESCE(amount_to, '-'), rate_to_base, description)
             FROM transactions ORDER BY id",
        )
    }

    pub fn links(&self) -> Vec<String> {
        self.texts("SELECT concat_ws(' ', id, status, COALESCE(transaction_id, '-'), COALESCE(refund_id, '-')) FROM import_rows ORDER BY id")
    }

    pub fn purchase(&self, account: i64, date: &str, amounts: &[i64]) -> (i64, Vec<i64>) {
        let id = self.number("SELECT COALESCE(MAX(id), 0) + 1 FROM transactions");
        let total: i64 = amounts.iter().sum();
        self.run(&format!(
            "INSERT INTO transactions (id, kind, date, description, account_id, amount, rate_to_base) VALUES ({id}, 'expense', '{date}', 'Manual', {account}, {total}, 1)"
        ));
        for amount in amounts {
            self.run(&format!("INSERT INTO transaction_lines (transaction_id, amount, category_id) VALUES ({id}, {amount}, {})", self.food));
        }
        (id, self.with(|conn| crate::commands::line_ids(conn, id).unwrap()))
    }

    pub fn delete_transaction(&self, id: i64) -> u64 {
        let deleted = self.with(|conn| remove_transaction(conn, id)).unwrap();
        self.db.undo.lock().unwrap().push(&self.profile(), deleted)
    }

    pub fn delete_refund(&self, id: i64) -> u64 {
        let deleted = self.with(|conn| refunds::remove_refund(conn, id)).unwrap();
        self.db.undo.lock().unwrap().push(&self.profile(), deleted)
    }

    pub fn undo_deletion(&self, token: u64) -> Res<&'static str> {
        let profile = self.profile();
        self.with(|conn| self.db.undo.lock().unwrap().undo(conn, &profile, token))
    }
}
