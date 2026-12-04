use super::*;
use crate::bank_import::numbers::{last_four, masked_number, masked_text, normalize, safe_file_name, saved_number};
use crate::commands::{AccountInput, Res, UndoLog, read_app_state, remove_account, save_account};
use crate::db;
use rusqlite::{Connection, params};
use serde_json::json;
use std::path::Path;

const INVALID: &str = "invalid_account_number";

fn database() -> Connection {
    db::open(Path::new(":memory:")).unwrap()
}

fn input(name: &str, number: Option<&str>) -> AccountInput {
    input_in("PLN", name, number)
}

fn input_in(currency: &str, name: &str, number: Option<&str>) -> AccountInput {
    let mut fields = json!({ "name": name, "type": "current", "currency": currency, "opening_balance": 0, "opening_date": "2030-01-01", "notes": "" });
    if let Some(number) = number {
        fields["number"] = number.into();
    }
    serde_json::from_value(fields).unwrap()
}

fn add(conn: &mut Connection, name: &str, number: Option<&str>) -> Res<i64> {
    save_account(conn, None, &input(name, number))
}

fn saved(conn: &Connection) -> Vec<(String, Option<i64>)> {
    let mut stmt = conn.prepare("SELECT number, account_id FROM bank_accounts ORDER BY number").unwrap();
    stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().collect::<rusqlite::Result<_>>().unwrap()
}

fn names(conn: &Connection) -> Vec<String> {
    let mut stmt = conn.prepare("SELECT name FROM accounts ORDER BY name").unwrap();
    stmt.query_map([], |r| r.get(0)).unwrap().collect::<rusqlite::Result<_>>().unwrap()
}

#[test]
fn the_same_number_written_differently_has_one_key() {
    for text in [
        "40109000000000000000000001",
        "40 1090 0000 0000 0000 0000 0001",
        "'40 1090 0000 0000 0000 0000 0001",
        "PL40109000000000000000000001",
        "pl 40 1090 0000 0000 0000 0000 0001 ",
        "PL40\u{a0}1090\u{a0}0000 0000 0000\t0000\n0001",
    ] {
        assert_eq!(normalize(text).as_deref(), Ok(ERSTE_OWN), "{text}");
    }
    assert_eq!(normalize("de09 0000 0000 0000 0000 01").as_deref(), Ok(GERMAN));
    assert_eq!(normalize("NL69 test 0000 0000 01").as_deref(), Ok(DUTCH));
    for number in [ERSTE_OTHER, ALIOR_FIRST, ALIOR_SECOND, PEKAO_FIRST, PEKAO_OTHER] {
        assert_eq!(normalize(number).as_deref(), Ok(number));
    }
}

#[test]
fn wrong_numbers_and_second_spellings_of_check_digits_are_refused() {
    for text in [
        "",
        "PL",
        "41109000000000000000000001",
        "4010900000000000000000001",
        "401090000000000000000000010",
        "PL4010900000000000000000001",
        "PL4010900000000000000000000A",
        "40-1090-0000-0000-0000-0000-0001",
        "DE08000000000000000001",
        "DE",
        "D109000000000000000001",
        "1234",
        "111111******3333",
        "４０109000000000000000000001",
        "żółć",
    ] {
        assert_eq!(normalize(text).unwrap_err(), INVALID, "{text}");
    }
    for (valid, alias) in [
        ("97000000000000000000000072", "00000000000000000000000072"),
        ("98000000000000000000000054", "01000000000000000000000054"),
        ("02000000000000000000000036", "99000000000000000000000036"),
    ] {
        assert_eq!(normalize(valid).as_deref(), Ok(valid));
        assert_eq!(normalize(alias).unwrap_err(), INVALID);
    }
}

#[test]
fn texts_never_show_a_full_number() {
    assert_eq!(last_four(ERSTE_OWN), "0001");
    assert_eq!(last_four("ab"), "ab");
    for (text, masked) in [
        ("Na 40109000000000000000000001 za czynsz", "Na ****0001 za czynsz"),
        ("Na 40 1090 0000 0000 0000 0000 0001.", "Na ****0001."),
        ("Na PL40\u{a0}1090\u{a0}0000\u{a0}0000\u{a0}0000\u{a0}0000\u{a0}0001", "Na ****0001"),
        ("40-1090-0000-0000-0000-0000-0001", "****0001"),
        ("40.1090.0000.0000.0000.0000.0001", "****0001"),
        ("40 1090 0000 0000\n0000 0000 0001", "****0001"),
        ("IBAN:DE09 0000 0000 0000 0000 01", "IBAN:****0001"),
        ("xNL69TEST0000000001x", "x****0001x"),
        ("nl69 test 0000 0000 01, dziękuję", "****0001, dziękuję"),
        ("1109000000000002", "****0002"),
        ("Zakup BLIK sklep.example ref:10000000001", "Zakup BLIK sklep.example ref:10000000001"),
        ("20.00 PLN 12-02-2030 10-02-2030", "20.00 PLN 12-02-2030 10-02-2030"),
        ("Żółw 12", "Żółw 12"),
        ("", ""),
    ] {
        assert_eq!(masked_text(text), masked, "{text}");
    }
    let two = format!("{ERSTE_OWN} {ERSTE_OTHER}");
    assert!(!masked_text(&two).contains("1090"));
    assert_eq!(masked_number("'40 1090 0000 0000 0000 0000 0001"), "****0001");
    assert_eq!(masked_number("12345678"), "****5678");
    assert_eq!(masked_number(" "), "");
}

#[test]
fn file_names_are_cut_and_carry_no_folder() {
    for (name, safe) in [
        ("historia.csv", "historia.csv"),
        ("historia_40109000000000000000000001.csv", "historia_0001.csv"),
        ("12345678.csv", "5678.csv"),
        ("1234567.csv", "1234567.csv"),
        ("40 1090 0000 0000 0000 0000 0001.csv", "0001.csv"),
        ("40_1090_0000_0000_0000_0000_0001.csv", "0001.csv"),
        ("2030-02-15_2030-03-15.csv", "2030-02-15_2030-03-15.csv"),
        (r"C:\Users\Someone\bank\a.csv", "a.csv"),
        ("../../folder/b.csv", "b.csv"),
        ("a\u{0}\nb.csv", "ab.csv"),
    ] {
        assert_eq!(safe_file_name(name), safe, "{name}");
    }
    assert_eq!(safe_file_name(&"ż".repeat(300)).chars().count(), 100);
}

#[test]
fn an_account_form_adds_keeps_changes_and_removes_the_number() {
    let mut conn = database();
    let id = add(&mut conn, "Main", Some("PL40 1090 0000 0000 0000 0000 0001")).unwrap();
    assert_eq!(saved_number(&conn, id).unwrap().as_deref(), Some(ERSTE_OWN));

    for unchanged in [None, Some("'40109000000000000000000001")] {
        save_account(&mut conn, Some(id), &input("Renamed", unchanged)).unwrap();
        assert_eq!(saved(&conn), [(ERSTE_OWN.to_string(), Some(id))]);
    }
    save_account(&mut conn, Some(id), &input("Main", Some(GERMAN))).unwrap();
    assert_eq!(saved(&conn), [(GERMAN.to_string(), Some(id))]);
    save_account(&mut conn, Some(id), &input("Main", Some("  "))).unwrap();
    assert!(saved(&conn).is_empty());
    assert_eq!(saved_number(&conn, id).unwrap(), None);
    add(&mut conn, "Empty", Some("")).unwrap();
    add(&mut conn, "None", None).unwrap();
    assert!(saved(&conn).is_empty());
}

#[test]
fn a_refused_number_saves_nothing_of_the_account() {
    let mut conn = database();
    let main = add(&mut conn, "Main | first", Some(ERSTE_OWN)).unwrap();
    let other = add(&mut conn, "Other", Some(ERSTE_OTHER)).unwrap();
    let before = saved(&conn);

    assert_eq!(add(&mut conn, "New", Some(INVALID)).unwrap_err(), INVALID);
    assert_eq!(add(&mut conn, "New", Some("PL 40 1090 0000 0000 0000 0000 0001")).unwrap_err(), "account_number_taken|Main | first");
    assert_eq!(save_account(&mut conn, Some(other), &input("Renamed", Some(ERSTE_OWN))).unwrap_err(), "account_number_taken|Main | first");
    assert_eq!(save_account(&mut conn, Some(main), &input("Renamed", Some("1"))).unwrap_err(), INVALID);
    assert_eq!(names(&conn), ["Main | first", "Other"]);
    assert_eq!(saved(&conn), before);

    conn.execute("UPDATE accounts SET archived_at = '2030-02-01' WHERE id = ?1", params![main]).unwrap();
    assert_eq!(add(&mut conn, "New", Some(ERSTE_OWN)).unwrap_err(), "account_number_taken|Main | first");
    assert_eq!(saved(&conn), before);
}

#[test]
fn a_number_that_was_not_imported_can_be_linked_later() {
    let mut conn = database();
    conn.execute("INSERT INTO bank_accounts VALUES (?1, NULL), (?2, NULL)", params![ERSTE_OWN, ERSTE_OTHER]).unwrap();
    let id = add(&mut conn, "Main", Some(ERSTE_OWN)).unwrap();
    assert_eq!(saved(&conn), [(ERSTE_OTHER.to_string(), None), (ERSTE_OWN.to_string(), Some(id))]);
    save_account(&mut conn, Some(id), &input("Main", Some(ERSTE_OTHER))).unwrap();
    assert_eq!(saved(&conn), [(ERSTE_OTHER.to_string(), Some(id))]);
}

fn account_rows(conn: &Connection) -> Vec<String> {
    let queries = [
        "SELECT json_array(id, name, type, currency, opening_balance, opening_date, notes, sort_order, archived_at) FROM accounts ORDER BY id",
        "SELECT json_array(account_id, date, value) FROM account_valuations",
        "SELECT json_array(number, account_id) FROM bank_accounts ORDER BY number",
    ];
    let read = |sql: &&str| -> Vec<String> { conn.prepare(sql).unwrap().query_map([], |r| r.get(0)).unwrap().collect::<rusqlite::Result<_>>().unwrap() };
    queries.iter().flat_map(read).collect()
}

#[test]
fn undo_of_a_deleted_account_restores_its_number() {
    let mut conn = database();
    let id = add(&mut conn, "Main", Some(ERSTE_OWN)).unwrap();
    add(&mut conn, "Other", Some(ERSTE_OTHER)).unwrap();
    conn.execute("INSERT INTO account_valuations (account_id, date, value) VALUES (?1, '2030-01-01', 5)", params![id]).unwrap();
    let before = account_rows(&conn);
    let mut log = UndoLog::default();
    let token = log.push("anna", remove_account(&mut conn, id).unwrap());
    assert_eq!(saved(&conn).len(), 1);
    assert_eq!(log.undo(&mut conn, "anna", token), Ok("account"));
    assert_eq!(account_rows(&conn), before);
}

#[test]
fn undo_never_takes_over_a_number_and_can_be_retried() {
    for linked in [true, false] {
        let mut conn = database();
        add(&mut conn, "First", None).unwrap();
        let id = add(&mut conn, "Main", Some(ERSTE_OWN)).unwrap();
        let other = add(&mut conn, "Other", None).unwrap();
        let mut log = UndoLog::default();
        let token = log.push("anna", remove_account(&mut conn, id).unwrap());
        if linked {
            save_account(&mut conn, Some(other), &input("Other", Some(ERSTE_OWN))).unwrap();
        } else {
            conn.execute("INSERT INTO bank_accounts VALUES (?1, NULL)", params![ERSTE_OWN]).unwrap();
        }
        let before = account_rows(&conn);
        for _ in 0..2 {
            assert_eq!(log.undo(&mut conn, "anna", token).unwrap_err(), "account_number_undo_conflict");
            assert_eq!(account_rows(&conn), before);
        }
        if linked {
            save_account(&mut conn, Some(other), &input("Other", Some(""))).unwrap();
        } else {
            conn.execute("DELETE FROM bank_accounts", []).unwrap();
        }
        assert_eq!(log.undo(&mut conn, "anna", token), Ok("account"));
        assert_eq!(saved(&conn), [(ERSTE_OWN.to_string(), Some(id))]);
        assert_eq!(log.undo(&mut conn, "anna", token).unwrap_err(), "undo_expired");
    }
}

#[test]
fn a_number_conflict_is_named_even_when_the_new_account_reused_the_id() {
    let mut conn = database();
    let id = add(&mut conn, "Main", Some(ERSTE_OWN)).unwrap();
    let mut log = UndoLog::default();
    let token = log.push("anna", remove_account(&mut conn, id).unwrap());
    assert_eq!(add(&mut conn, "Main", Some(ERSTE_OWN)).unwrap(), id);
    let before = account_rows(&conn);
    assert_eq!(log.undo(&mut conn, "anna", token).unwrap_err(), "account_number_undo_conflict");
    assert_eq!(account_rows(&conn), before);
    save_account(&mut conn, Some(id), &input("Main", Some(""))).unwrap();
    assert_eq!(log.undo(&mut conn, "anna", token).unwrap_err(), "undo_expired");
    assert!(saved(&conn).is_empty());
}

#[test]
fn bank_rows_block_the_deletion_and_a_number_does_not() {
    let mut conn = database();
    let id = add(&mut conn, "Main", Some(ERSTE_OWN)).unwrap();
    conn.execute_batch(&format!(
        "INSERT INTO import_batches (id, bank, files) VALUES (1, 'erste', '[]');
         INSERT INTO import_rows (batch_id, bank, account_id, account_number, row_key, booking_date, transaction_date, amount, currency, raw, status)
         VALUES (1, 'erste', {id}, '{ERSTE_OWN}', 'key', '2030-02-01', '2030-02-01', -100, 'PLN', '[]', 'skipped');"
    ))
    .unwrap();
    assert_eq!(remove_account(&mut conn, id).unwrap_err(), "account_in_use");
    assert_eq!(save_account(&mut conn, Some(id), &input_in("EUR", "Main", None)).unwrap_err(), "account_currency_locked");
    assert_eq!(saved(&conn), [(ERSTE_OWN.to_string(), Some(id))]);
    conn.execute("DELETE FROM import_rows", []).unwrap();
    remove_account(&mut conn, id).unwrap();
    assert!(saved(&conn).is_empty());
}

#[test]
fn the_app_state_does_not_return_the_saved_numbers() {
    let mut conn = database();
    add(&mut conn, "Main", Some(ALIOR_FIRST)).unwrap();
    let value = format!("{{\"{ALIOR_FIRST},{ALIOR_SECOND}\":1}}");
    conn.execute("INSERT INTO settings (key, value) VALUES ('alior_row_accounts', ?1)", params![value]).unwrap();
    let state = serde_json::to_string(&read_app_state(&conn).unwrap()).unwrap();
    let accounts = serde_json::to_string(&crate::commands::query_accounts(&conn, "2030-02", None).unwrap()).unwrap();
    for text in [state, accounts] {
        assert!(!text.contains(ALIOR_FIRST) && !text.contains(ALIOR_SECOND) && !text.contains("alior_row_accounts"), "{text}");
    }
}
