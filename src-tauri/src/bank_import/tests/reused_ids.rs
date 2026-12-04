use super::household::TODAY;
use super::session::World;
use super::*;
use crate::bank_import::change_row_account;
use crate::commands::delete_account_and_import;
use serde_json::json;

const GROUP_TEXT: &str = "SELECT COUNT(*) || '' FROM settings WHERE key = 'alior_row_accounts'";

fn two_accounts_and_a_card_row() -> String {
    alior(&format!("{ALIOR_FIRST}, {ALIOR_SECOND}"), &alior_row("10-02-2030", "-1,00", "", ""))
}

fn choose(account: i64) -> serde_json::Value {
    json!({ "numbers": [], "groups": [{ "group_id": 0, "account_id": account }] })
}

#[test]
fn a_new_account_with_a_reused_id_and_number_never_gets_the_old_choices() {
    for changed_row in [false, true] {
        let world = World::new("reused");
        let first = world.account("First", "PLN", "2030-01-01", ALIOR_FIRST);
        let second = world.account("Second", "PLN", "2030-01-01", ALIOR_SECOND);
        let token = world.start(Bank::Alior, &[two_accounts_and_a_card_row()]).token;
        world.save(token, choose(if changed_row { first } else { second })).unwrap();
        if changed_row {
            change_row_account(&world.db, token, 0, second, TODAY).unwrap();
        }
        let remembered = world.remembered();

        delete_account_and_import(&world.db, second).unwrap();
        assert_eq!(world.view(token).unwrap_err(), "import_expired");
        assert_eq!(world.remembered(), if changed_row { remembered } else { vec!["{}".to_string()] });
        assert_eq!(world.account("New", "PLN", "2030-01-01", ALIOR_SECOND), second);
        assert_eq!(world.view(token).unwrap_err(), "import_expired");
        let again = world.start(Bank::Alior, &[two_accounts_and_a_card_row()]);
        let row_account = again.review.unwrap().rows[0].account_id;
        assert_eq!((again.groups[0].account_id, row_account), (changed_row.then_some(first), changed_row.then_some(first)));
    }
}

#[test]
fn a_refused_or_failed_deletion_keeps_the_choice_and_the_session() {
    let world = World::new("reused-refused");
    world.account("First", "PLN", "2030-01-01", ALIOR_FIRST);
    let second = world.account("Second", "PLN", "2030-01-01", ALIOR_SECOND);
    let token = world.start(Bank::Alior, &[two_accounts_and_a_card_row()]).token;
    world.save(token, choose(second)).unwrap();
    let remembered = world.remembered();
    world.run(&format!("INSERT INTO goals (id, name, target_amount, account_id) VALUES (1, 'Trip', 1, {second})"));
    assert_eq!(delete_account_and_import(&world.db, second).unwrap_err(), "account_in_use");
    assert_eq!(delete_account_and_import(&world.db, 999).unwrap_err(), "not_found");
    world.run("DELETE FROM goals; CREATE TRIGGER broken BEFORE DELETE ON accounts BEGIN SELECT RAISE(ABORT, 'broken'); END");
    assert!(delete_account_and_import(&world.db, second).unwrap_err().contains("broken"));
    assert_eq!(world.remembered(), remembered);
    assert_eq!(world.view(token).unwrap().review.unwrap().rows[0].account_id, Some(second));
    world.run("DROP TRIGGER broken");
    delete_account_and_import(&world.db, second).unwrap();
}

#[test]
fn unreadable_choices_are_removed_and_undo_never_brings_a_choice_back() {
    for broken in ["broken", "[1]", "{\"a\":\"b\"}"] {
        let world = World::new("reused-broken");
        let account = world.account("First", "PLN", "2030-01-01", ALIOR_FIRST);
        world.run(&format!("INSERT INTO settings (key, value) VALUES ('alior_row_accounts', '{broken}')"));
        delete_account_and_import(&world.db, account).unwrap();
        assert_eq!(world.texts(GROUP_TEXT), ["0"]);
    }

    let world = World::new("reused-undo");
    let first = world.account("First", "PLN", "2030-01-01", ALIOR_FIRST);
    let second = world.account("Second", "PLN", "2030-01-01", ALIOR_SECOND);
    let text = [two_accounts_and_a_card_row()];
    let token = world.start(Bank::Alior, &text).token;
    world.save(token, choose(second)).unwrap();
    let undo = delete_account_and_import(&world.db, second).unwrap();
    world.run(&format!("UPDATE settings SET value = '{{\"{ALIOR_SECOND},{ALIOR_FIRST}\":{first}}}' WHERE key = 'alior_row_accounts'"));
    let replaced = world.remembered();
    let profile = world.profile();
    world.with(|conn| world.db.undo.lock().unwrap().undo(conn, &profile, undo)).unwrap();
    assert_eq!(world.remembered(), replaced);
    assert_eq!(world.start(Bank::Alior, &text).groups[0].account_id, Some(first));
}
