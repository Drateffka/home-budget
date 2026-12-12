use super::fuel_tests::{CAR_A, CAR_B, FLAT, Home, full};
use super::reminders::*;
use super::*;
use crate::commands::{UndoLog, write_setting};

const TODAY: &str = "2026-06-15";

fn by_date(kind: &str, due: &str, repeat_months: Option<i64>) -> ReminderInput {
    ReminderInput { asset_id: CAR_A, kind: kind.into(), title: "Policy".into(), due_date: Some(due.into()), repeat_months, ..Default::default() }
}

fn by_km(due: i64, repeat_km: Option<i64>) -> ReminderInput {
    ReminderInput { asset_id: CAR_A, kind: "oil_service".into(), title: "Oil".into(), due_odometer_km: Some(due), repeat_km, ..Default::default() }
}

fn saved(home: &Home, input: ReminderInput) -> i64 {
    save_reminder(&home.conn, None, &input).unwrap()
}

fn statuses(home: &Home, asset_id: i64) -> Vec<(i64, Option<&'static str>)> {
    query_reminders(&home.conn, asset_id, TODAY).unwrap().reminders.iter().map(|r| (r.id, r.status)).collect()
}

fn get(home: &Home, id: i64) -> Reminder {
    query_reminders(&home.conn, CAR_A, TODAY).unwrap().reminders.into_iter().find(|r| r.id == id).unwrap()
}

#[test]
fn reminders_are_validated() {
    let home = Home::new();
    let refused = |input: ReminderInput| save_reminder(&home.conn, None, &input).unwrap_err();
    assert_eq!(refused(ReminderInput { asset_id: FLAT, ..by_km(1000, None) }), "invalid_asset_kind");
    assert_eq!(refused(ReminderInput { asset_id: 99, ..by_km(1000, None) }), "not_found");
    assert_eq!(refused(ReminderInput { kind: "wash".into(), ..by_km(1000, None) }), "invalid_reminder_kind");
    assert_eq!(refused(ReminderInput { title: "  ".into(), ..by_km(1000, None) }), "name_required");
    assert_eq!(refused(ReminderInput { due_odometer_km: None, ..by_km(1000, None) }), "reminder_trigger_required");
    assert_eq!(refused(by_date("insurance", "2026-02-30", None)), "invalid_date");
    assert_eq!(refused(by_km(-1, None)), "odometer_invalid");
    assert_eq!(refused(by_km(2_000_001, None)), "odometer_invalid");
    for months in [0, 121] {
        assert_eq!(refused(by_date("insurance", "2026-07-01", Some(months))), "invalid_repeat");
    }
    assert_eq!(refused(by_km(1000, Some(0))), "invalid_repeat");
    assert_eq!(refused(ReminderInput { repeat_months: Some(12), ..by_km(1000, None) }), "repeat_needs_trigger");
    assert_eq!(refused(ReminderInput { repeat_km: Some(1000), ..by_date("insurance", "2026-07-01", None) }), "repeat_needs_trigger");
    assert_eq!(save_reminder(&home.conn, Some(99), &by_km(1000, None)).unwrap_err(), "not_found");

    let id = saved(&home, ReminderInput { title: " Oil ".into(), notes: " 5W30 ".into(), ..by_km(0, Some(15000)) });
    let both = saved(&home, ReminderInput { due_odometer_km: Some(30000), repeat_km: Some(30000), ..by_date("inspection", "2027-01-10", Some(12)) });
    assert_eq!((get(&home, id).title, get(&home, id).notes), ("Oil".to_string(), "5W30".to_string()));
    save_reminder(&home.conn, Some(both), &ReminderInput { title: "Inspection".into(), ..by_date("inspection", "2027-02-10", None) }).unwrap();
    let edited = get(&home, both);
    assert_eq!((edited.title.as_str(), edited.due_date.as_deref(), edited.due_odometer_km, edited.repeat_months), ("Inspection", Some("2027-02-10"), None, None));

    home.conn.execute("UPDATE assets SET archived_at = datetime('now') WHERE id = ?1", params![CAR_A]).unwrap();
    assert_eq!(refused(by_km(1000, None)), "vehicle_archived");
    save_reminder(&home.conn, Some(id), &by_km(2000, None)).unwrap();
    assert_eq!(save_reminder(&home.conn, Some(id), &ReminderInput { asset_id: CAR_B, ..by_km(2000, None) }).unwrap(), id);
}

#[test]
fn status_by_date_turns_upcoming_at_thirty_days() {
    let home = Home::new();
    let past = saved(&home, by_date("insurance", "2026-06-14", None));
    let today = saved(&home, by_date("insurance", TODAY, None));
    let thirty = saved(&home, by_date("insurance", "2026-07-15", None));
    let thirty_one = saved(&home, by_date("insurance", "2026-07-16", None));
    let list = statuses(&home, CAR_A);
    assert_eq!(list, [(past, Some("overdue")), (today, Some("upcoming")), (thirty, Some("upcoming")), (thirty_one, Some("scheduled"))]);
}

#[test]
fn status_by_mileage_uses_the_latest_reading_up_to_today() {
    let mut home = Home::new();
    let reached = saved(&home, by_km(12000, None));
    let thousand = saved(&home, by_km(13000, None));
    let further = saved(&home, by_km(13001, None));
    assert_eq!(statuses(&home, CAR_A).iter().map(|s| s.1).collect::<Vec<_>>(), [Some("scheduled"); 3]);
    home.fill(CAR_A, "2026-05-01", 20000, full(40.0, 12000));
    home.fill(CAR_A, "2026-06-20", 20000, full(40.0, 20000));
    home.fill(CAR_B, "2026-05-02", 20000, full(40.0, 50000));
    assert_eq!(query_reminders(&home.conn, CAR_A, TODAY).unwrap().latest_odometer_km, Some(12000));
    assert_eq!(statuses(&home, CAR_A), [(reached, Some("overdue")), (thousand, Some("upcoming")), (further, Some("scheduled"))]);
}

#[test]
fn with_both_triggers_the_worse_status_wins_and_a_done_reading_counts() {
    let home = Home::new();
    let both = saved(&home, ReminderInput { due_odometer_km: Some(15000), ..by_date("inspection", "2027-01-01", None) });
    let early = saved(&home, ReminderInput { due_odometer_km: Some(99000), ..by_date("inspection", "2026-06-01", None) });
    assert_eq!(statuses(&home, CAR_A), [(early, Some("overdue")), (both, Some("scheduled"))]);
    home.conn
        .execute("INSERT INTO vehicle_reminders (asset_id, kind, title, due_date, done_at, done_odometer_km) VALUES (?1, 'tyres', 'Tyres', '2026-04-01', '2026-04-02', 14500)", params![CAR_A])
        .unwrap();
    let list = query_reminders(&home.conn, CAR_A, TODAY).unwrap();
    assert_eq!(list.latest_odometer_km, Some(14500));
    assert_eq!(list.reminders.iter().map(|r| (r.id, r.status)).take(2).collect::<Vec<_>>(), [(early, Some("overdue")), (both, Some("upcoming"))]);
    assert_eq!((list.reminders[2].status, list.reminders[2].title.as_str()), (None, "Tyres"));
}

#[test]
fn marking_done_repeats_from_the_done_date_or_the_insurance_due_date() {
    let mut home = Home::new();
    let service = saved(&home, ReminderInput { kind: "inspection".into(), notes: "Station".into(), ..by_date("inspection", "2026-01-31", Some(1)) });
    let next = complete_reminder(&mut home.conn, service, Some("2026-01-31"), Some(12000), TODAY).unwrap().unwrap();
    let created = get(&home, next);
    assert_eq!((created.due_date.as_deref(), created.previous_id, created.repeat_months, created.notes.as_str()), (Some("2026-02-28"), Some(service), Some(1), "Station"));
    let done = get(&home, service);
    assert_eq!((done.done_at.as_deref(), done.done_odometer_km, done.status), (Some("2026-01-31"), Some(12000), None));

    let policy = saved(&home, by_date("insurance", "2026-03-31", Some(12)));
    let renewed = complete_reminder(&mut home.conn, policy, Some("2026-03-10"), None, TODAY).unwrap().unwrap();
    assert_eq!(get(&home, renewed).due_date.as_deref(), Some("2027-03-31"));
    let late = saved(&home, by_date("inspection", "2026-03-31", Some(12)));
    let late_next = complete_reminder(&mut home.conn, late, None, None, TODAY).unwrap().unwrap();
    assert_eq!(get(&home, late_next).due_date.as_deref(), Some("2027-06-15"));

    let oil = saved(&home, by_km(15000, Some(15000)));
    let oil_next = complete_reminder(&mut home.conn, oil, Some("2026-05-01"), Some(14200), TODAY).unwrap().unwrap();
    assert_eq!((get(&home, oil_next).due_odometer_km, get(&home, oil_next).due_date.clone()), (Some(29200), None));
    let oil_unknown = complete_reminder(&mut home.conn, oil_next, Some("2026-06-01"), None, TODAY).unwrap().unwrap();
    assert_eq!(get(&home, oil_unknown).due_odometer_km, Some(44200));

    let once = saved(&home, by_km(50000, None));
    assert_eq!(complete_reminder(&mut home.conn, once, None, Some(50100), TODAY).unwrap(), None);
    assert_eq!(complete_reminder(&mut home.conn, once, None, None, TODAY).unwrap_err(), "reminder_done");
    let other = saved(&home, by_km(60000, None));
    assert_eq!(complete_reminder(&mut home.conn, other, Some("2026-06-16"), None, TODAY).unwrap_err(), "reminder_done_in_future");
    assert_eq!(complete_reminder(&mut home.conn, other, Some("2026-13-01"), None, TODAY).unwrap_err(), "invalid_date");
    assert_eq!(complete_reminder(&mut home.conn, other, None, Some(-5), TODAY).unwrap_err(), "odometer_invalid");
    assert_eq!(complete_reminder(&mut home.conn, 999, None, None, TODAY).unwrap_err(), "not_found");
}

#[test]
fn undo_of_done_restores_and_removes_the_next_one_unless_it_was_edited() {
    let mut home = Home::new();
    let oil = saved(&home, ReminderInput { due_date: Some("2026-06-01".into()), repeat_months: Some(12), ..by_km(15000, Some(15000)) });
    let next = complete_reminder(&mut home.conn, oil, Some("2026-06-10"), Some(14800), TODAY).unwrap().unwrap();
    undo_done(&mut home.conn, oil).unwrap();
    let restored = get(&home, oil);
    assert_eq!((restored.done_at, restored.done_odometer_km, restored.status), (None, None, Some("overdue")));
    assert_eq!(home.conn.query_row("SELECT COUNT(*) FROM vehicle_reminders WHERE id = ?1", params![next], |r| r.get::<_, i64>(0)).unwrap(), 0);
    assert_eq!(undo_done(&mut home.conn, oil).unwrap_err(), "reminder_not_done");

    let next = complete_reminder(&mut home.conn, oil, Some("2026-06-10"), Some(14800), TODAY).unwrap().unwrap();
    save_reminder(&home.conn, Some(next), &ReminderInput { title: "Oil and filters".into(), due_date: Some("2027-06-10".into()), repeat_months: Some(12), ..by_km(29800, Some(15000)) }).unwrap();
    assert_eq!(undo_done(&mut home.conn, oil).unwrap_err(), "reminder_changed");
    assert!(get(&home, oil).done_at.is_some());

    let once = saved(&home, by_km(40000, None));
    complete_reminder(&mut home.conn, once, None, None, TODAY).unwrap();
    undo_done(&mut home.conn, once).unwrap();
    assert!(get(&home, once).done_at.is_none());
}

#[test]
fn only_the_latest_done_reminder_of_a_chain_with_an_unchanged_follow_up_can_be_undone() {
    let mut home = Home::new();
    let can_undo = |home: &Home| query_reminders(&home.conn, CAR_A, TODAY).unwrap().reminders.iter().map(|r| (r.id, r.can_undo)).collect::<Vec<_>>();
    let first = saved(&home, by_date("inspection", "2026-03-01", Some(12)));
    let second = complete_reminder(&mut home.conn, first, Some("2026-03-05"), None, TODAY).unwrap().unwrap();
    assert_eq!(can_undo(&home), [(second, false), (first, true)]);
    let third = complete_reminder(&mut home.conn, second, Some("2026-06-01"), None, TODAY).unwrap().unwrap();
    assert_eq!(can_undo(&home), [(third, false), (second, true), (first, false)]);
    save_reminder(&home.conn, Some(third), &ReminderInput { notes: "changed".into(), ..by_date("inspection", "2027-06-01", Some(12)) }).unwrap();
    assert_eq!(can_undo(&home), [(third, false), (second, false), (first, false)]);
    let once = saved(&home, by_km(40000, None));
    complete_reminder(&mut home.conn, once, None, None, TODAY).unwrap();
    assert!(can_undo(&home).contains(&(once, true)));
}

#[test]
fn a_deleted_reminder_comes_back_with_undo() {
    let mut home = Home::new();
    let first = saved(&home, by_date("insurance", "2026-03-31", Some(12)));
    let next = complete_reminder(&mut home.conn, first, None, None, TODAY).unwrap().unwrap();
    let before = get(&home, first);
    let mut log = UndoLog::default();
    let deleted = remove_reminder(&mut home.conn, first).unwrap();
    let token = log.push("profile", deleted);
    assert_eq!(get(&home, next).previous_id, None);
    assert_eq!(log.undo(&mut home.conn, "profile", token).unwrap(), "vehicle_reminder");
    assert_eq!(get(&home, first), before);
    assert_eq!(remove_reminder(&mut home.conn, 999).unwrap_err(), "not_found");
}

#[test]
fn alerts_list_upcoming_and_overdue_reminders_of_active_vehicles_with_the_module_on() {
    let mut home = Home::new();
    let overdue = saved(&home, by_date("insurance", "2026-06-01", None));
    saved(&home, by_date("inspection", "2026-12-01", None));
    let upcoming_b = saved(&home, ReminderInput { asset_id: CAR_B, ..by_km(50500, None) });
    home.fill(CAR_B, "2026-06-01", 20000, full(40.0, 50000));
    let done = saved(&home, by_date("tyres", "2026-06-01", None));
    complete_reminder(&mut home.conn, done, None, None, TODAY).unwrap();
    home.conn.execute("INSERT INTO assets (id, kind, role, name, currency, archived_at) VALUES (4, 'vehicle', 'vehicle', 'Old car', 'PLN', '2026-01-01')", []).unwrap();
    home.conn.execute("INSERT INTO vehicle_reminders (asset_id, kind, title, due_date) VALUES (4, 'insurance', 'Old policy', '2026-01-01')", []).unwrap();

    let alerts = query_alerts(&home.conn, TODAY).unwrap();
    assert_eq!(alerts.unseen, 2);
    assert_eq!(alerts.reminders.iter().map(|a| (a.id, a.asset_name.as_str(), a.status)).collect::<Vec<_>>(), [(overdue, "Car A", Some("overdue")), (upcoming_b, "Car B", Some("upcoming"))]);
    assert_eq!(alerts.reminders.iter().map(|a| a.latest_odometer_km).collect::<Vec<_>>(), [None, Some(50000)]);
    write_setting(&mut home.conn, MODULE_KEY, "0").unwrap();
    let off = query_alerts(&home.conn, TODAY).unwrap();
    assert!(off.reminders.is_empty());
    assert_eq!(off.unseen, 0);
}

fn badge(home: &Home, today: &str) -> (usize, Vec<(i64, bool)>) {
    let alerts = query_alerts(&home.conn, today).unwrap();
    (alerts.unseen, alerts.reminders.iter().map(|r| (r.id, r.seen)).collect())
}

#[test]
fn an_upcoming_reminder_counts_until_it_is_seen_and_stays_listed() {
    let home = Home::new();
    let policy = saved(&home, by_date("insurance", "2026-07-01", None));
    saved(&home, by_date("inspection", "2026-12-01", None));
    assert_eq!(badge(&home, TODAY), (1, vec![(policy, false)]));
    mark_seen(&home.conn, TODAY).unwrap();
    assert_eq!(badge(&home, TODAY), (0, vec![(policy, true)]));
    assert_eq!(get(&home, policy).acknowledged_status.as_deref(), Some("upcoming"));
}

#[test]
fn a_seen_upcoming_reminder_counts_again_when_it_becomes_overdue() {
    let mut home = Home::new();
    let policy = saved(&home, by_date("insurance", "2026-07-01", None));
    let oil = saved(&home, by_km(50500, None));
    home.fill(CAR_A, "2026-06-01", 20000, full(40.0, 50000));
    mark_seen(&home.conn, TODAY).unwrap();
    assert_eq!(badge(&home, TODAY).0, 0);
    assert_eq!(badge(&home, "2026-07-02"), (1, vec![(policy, false), (oil, true)]));
    home.fill(CAR_A, "2026-06-10", 20000, full(40.0, 50600));
    assert_eq!(badge(&home, TODAY), (1, vec![(oil, false), (policy, true)]));
    mark_seen(&home.conn, "2026-07-02").unwrap();
    assert_eq!(badge(&home, "2026-07-02").0, 0);
}

#[test]
fn a_save_clears_the_seen_status() {
    let home = Home::new();
    let policy = saved(&home, by_date("insurance", "2026-07-01", None));
    mark_seen(&home.conn, TODAY).unwrap();
    save_reminder(&home.conn, Some(policy), &ReminderInput { title: "New policy".into(), ..by_date("insurance", "2026-07-01", None) }).unwrap();
    assert_eq!(get(&home, policy).acknowledged_status, None);
    assert_eq!(badge(&home, TODAY), (1, vec![(policy, false)]));
    mark_seen(&home.conn, TODAY).unwrap();
    assert_eq!(badge(&home, TODAY).0, 0);
}

#[test]
fn archived_vehicles_done_and_scheduled_reminders_are_never_counted_or_marked() {
    let mut home = Home::new();
    saved(&home, by_date("inspection", "2026-12-01", None));
    let done = saved(&home, by_date("tyres", "2026-06-01", None));
    complete_reminder(&mut home.conn, done, None, None, TODAY).unwrap();
    saved(&home, ReminderInput { asset_id: CAR_B, ..by_date("insurance", "2026-06-01", None) });
    home.conn.execute("UPDATE assets SET archived_at = '2026-06-01' WHERE id = ?1", params![CAR_B]).unwrap();
    assert_eq!(badge(&home, TODAY), (0, vec![]));
    mark_seen(&home.conn, TODAY).unwrap();
    let marked: i64 = home.conn.query_row("SELECT COUNT(*) FROM vehicle_reminders WHERE acknowledged_status IS NOT NULL", [], |r| r.get(0)).unwrap();
    assert_eq!(marked, 0);
}

#[test]
fn the_module_off_gives_no_alerts_and_marks_nothing() {
    let mut home = Home::new();
    saved(&home, by_date("insurance", "2026-07-01", None));
    write_setting(&mut home.conn, MODULE_KEY, "0").unwrap();
    mark_seen(&home.conn, TODAY).unwrap();
    assert_eq!(badge(&home, TODAY), (0, vec![]));
    write_setting(&mut home.conn, MODULE_KEY, "1").unwrap();
    assert_eq!(badge(&home, TODAY).0, 1);
}
