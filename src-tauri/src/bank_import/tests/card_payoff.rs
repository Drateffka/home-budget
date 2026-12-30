use super::household::*;
use super::ubs::{OTHER, OWN, account_file, account_line, card_file, card_line, ready, review};
use super::*;
use crate::bank_import::batches;
use crate::bank_import::matching::RowState;
use crate::bank_import::save::Choice;
use crate::bank_import::session::{ImportView, RowView};
use serde_json::{Value, json};

struct Cards {
    home: Household,
    ubs: i64,
    card: i64,
}

impl Cards {
    fn new(name: &str) -> Cards {
        Cards::with_card_currency(name, "CHF")
    }

    fn with_card_currency(name: &str, currency: &str) -> Cards {
        let home = Household::new(name);
        home.run("INSERT INTO exchange_rates (currency, date, rate) VALUES ('CHF', '2030-01-01', 4.5)");
        let ubs = home.account("UBS", "CHF", "2030-01-01", OWN);
        let card = home.account("Card", currency, "2030-01-01", "");
        Cards { home, ubs, card }
    }

    fn both(&self, account_rows: &[String], card_rows: &[String]) -> ImportView {
        let view = self.home.start(Bank::Ubs, &[account_file(account_rows), card_file(card_rows)]);
        ready(&self.home, view, &[(1, Some(self.card))])
    }

    fn cards_only(&self, card_rows: &[String]) -> ImportView {
        let view = self.home.start(Bank::Ubs, &[card_file(card_rows)]);
        let links = if view.numbers.iter().all(|number| number.saved) { vec![] } else { vec![(0, Some(self.card))] };
        ready(&self.home, view, &links)
    }

    fn account_only(&self, account_rows: &[String]) -> ImportView {
        ready(&self.home, self.home.start(Bank::Ubs, &[account_file(account_rows)]), &[])
    }
}

fn bill(day: &str, amount: &str) -> String {
    account_line(&format!("2030-02-{day}"), &format!("2030-02-{day}"), amount, "", &format!("0000001TO00000{day}"), "UBS Card Services", "e-banking payment", "")
}

fn payoff(day: &str, amount: &str, sector: &str) -> String {
    card_line(&format!("{day}.02.2030"), "PAYMENT RECEIVED", sector, "", amount, &format!("{day}.02.2030"))
}

fn purchase(day: &str, amount: &str) -> String {
    card_line(&format!("{day}.02.2030"), "TEST SHOP", "Retail stores", amount, "", &format!("{day}.02.2030"))
}

fn row(view: &ImportView, amount: i64) -> &RowView {
    review(view).rows.iter().find(|row| row.amount == amount).unwrap()
}

fn state(view: &ImportView, amount: i64) -> (RowState, usize, Option<Choice>) {
    let matching = &row(view, amount).matching;
    (matching.state, matching.pairs.len(), matching.suggestion.clone())
}

fn decision(row: &RowView, home: &Household) -> Value {
    let choice = row.matching.suggestion.clone().unwrap_or(Choice::Category { category_id: home.food, asset_id: None });
    let mut decision = serde_json::to_value(choice).unwrap();
    decision["row_id"] = json!(row.id);
    decision["description"] = json!("Card");
    decision
}

fn decide(cards: &Cards, view: &ImportView, rows: &[i64]) -> crate::bank_import::save::SavedImport {
    let decisions: Vec<Value> = rows.iter().map(|amount| decision(row(view, *amount), &cards.home)).collect();
    cards.home.decide(view.token, &decisions).unwrap()
}

#[test]
fn a_card_bill_paid_from_the_account_in_one_import_is_one_transfer() {
    let cards = Cards::new("card-payoff-one-import");
    let view = cards.both(&[bill("12", "-200.00")], &[purchase("05", "50.00"), payoff("14", "200.00", "")]);
    let (bill_row, payoff_row) = (row(&view, -20000).id, row(&view, 20000).id);
    assert_eq!(state(&view, -20000), (RowState::Paired, 1, Some(Choice::Pair { pair_row_id: payoff_row })));
    assert_eq!(state(&view, 20000), (RowState::Paired, 1, Some(Choice::Pair { pair_row_id: bill_row })));
    let saved = decide(&cards, &view, &[-20000, -5000]);
    assert_eq!((saved.expenses, saved.income, saved.transfers), (1, 0, 1));
    let transfers = "SELECT COUNT(*) FROM transactions WHERE kind = 'transfer' AND account_id = {} AND to_account_id = {}";
    assert_eq!(cards.home.number(&transfers.replacen("{}", &cards.ubs.to_string(), 1).replacen("{}", &cards.card.to_string(), 1)), 1);
}

#[test]
fn the_other_side_in_a_later_import_is_a_possible_duplicate_of_the_saved_transfer() {
    let cards = Cards::new("card-payoff-card-later");
    let view = cards.account_only(&[bill("10", "-200.00")]);
    let transfer = json!({ "row_id": row(&view, -20000).id, "description": "Card", "decision": "transfer", "other_account_id": cards.card });
    cards.home.decide(view.token, &[transfer]).unwrap();
    let view = cards.cards_only(&[payoff("15", "200.00", "")]);
    let matching = &row(&view, 20000).matching;
    assert_eq!((matching.state, matching.matches.len()), (RowState::PossibleDuplicate, 1));
    assert_eq!(matching.matches[0].other_account_id, Some(cards.ubs));
    let before = cards.home.number("SELECT COUNT(*) FROM transactions");
    let saved = decide(&cards, &view, &[20000]);
    assert_eq!((saved.linked, saved.income, cards.home.number("SELECT COUNT(*) FROM transactions")), (1, 0, before));

    let cards = Cards::new("card-payoff-account-later");
    let view = cards.cards_only(&[payoff("15", "200.00", "")]);
    let transfer = json!({ "row_id": row(&view, 20000).id, "description": "Card", "decision": "transfer", "other_account_id": cards.ubs });
    cards.home.decide(view.token, &[transfer]).unwrap();
    let view = cards.account_only(&[bill("10", "-200.00")]);
    let matching = &row(&view, -20000).matching;
    assert_eq!((matching.state, matching.matches.len()), (RowState::PossibleDuplicate, 1));
    assert_eq!(matching.matches[0].other_account_id, Some(cards.card));
    let saved = decide(&cards, &view, &[-20000]);
    assert_eq!((saved.linked, saved.expenses), (1, 0));
}

#[test]
fn two_equal_amounts_are_suggested_but_not_preselected() {
    let cards = Cards::new("card-payoff-two");
    let view = cards.both(&[bill("12", "-200.00"), bill("13", "-200.00")], &[payoff("14", "200.00", "")]);
    assert_eq!(state(&view, 20000), (RowState::PossiblePair, 2, None));
    assert!(review(&view).rows.iter().all(|row| row.matching.suggestion.is_none()));
}

#[test]
fn a_card_row_with_a_bank_category_is_suggested_but_not_preselected() {
    let cards = Cards::new("card-payoff-sector");
    let view = cards.both(&[bill("12", "-200.00")], &[payoff("14", "200.00", "Refunds")]);
    assert_eq!(state(&view, 20000), (RowState::PossiblePair, 1, None));
    assert_eq!(state(&view, -20000), (RowState::PossiblePair, 1, None));
}

#[test]
fn dates_six_days_apart_give_no_suggestion() {
    let cards = Cards::new("card-payoff-days");
    let view = cards.both(&[bill("10", "-200.00")], &[payoff("16", "200.00", "")]);
    assert_eq!(state(&view, 20000), (RowState::New, 0, None));
    let view = cards.both(&[bill("10", "-200.00")], &[payoff("15", "200.00", "")]);
    assert_eq!(state(&view, 20000).1, 1);
}

#[test]
fn a_different_currency_gives_no_suggestion() {
    let cards = Cards::with_card_currency("card-payoff-currency", "EUR");
    let euro_payoff = payoff("14", "200.00", "").replace(";EUR;0.95;CHF;", ";CHF;1.05;EUR;");
    let view = cards.both(&[bill("12", "-200.00")], &[euro_payoff]);
    assert_eq!((state(&view, 20000).1, state(&view, -20000).1), (0, 0));
}

#[test]
fn a_counterparty_number_of_another_own_account_gives_no_suggestion() {
    let cards = Cards::new("card-payoff-own-number");
    cards.home.account("Savings", "CHF", "2030-01-01", OTHER);
    let details = format!("Account no. IBAN: {OTHER}; Transaction no. 1");
    let to_savings = account_line("2030-02-12", "2030-02-12", "-200.00", "", "0000001TO0000012", "Savings", "e-banking payment", &format!("\"{details}\""));
    let view = cards.both(&[to_savings], &[payoff("14", "200.00", "")]);
    assert_eq!(state(&view, 20000).1, 0);
    assert!(row(&view, -20000).matching.pairs.is_empty());
}

#[test]
fn a_purchase_on_another_card_is_not_a_payoff() {
    let cards = Cards::new("card-payoff-two-cards");
    let other = cards.home.account("Card B", "CHF", "2030-01-01", "");
    let second = purchase("12", "50.00").replace("0000 0000 0001;", "0000 0000 0002;");
    let view = cards.home.start(Bank::Ubs, &[card_file(&[payoff("14", "50.00", "")]), card_file(&[second])]);
    let view = ready(&cards.home, view, &[(0, Some(cards.card)), (1, Some(other))]);
    assert_eq!((state(&view, 5000).1, state(&view, -5000).1), (0, 0));
}

fn expense_tables(cards: &Cards) -> Everything {
    let tables = ["transactions", "transaction_lines", "transaction_tags", "import_rows"];
    cards.home.everything().into_iter().filter(|(name, _)| tables.contains(&name.as_str())).collect()
}

fn conversion(view: &ImportView, amount: i64) -> Vec<(Choice, Option<&'static str>)> {
    row(view, amount).matching.matches.iter().map(|found| (found.choice.clone(), found.blocked)).collect()
}

fn imported_bill(cards: &Cards) -> i64 {
    let view = cards.account_only(&[bill("12", "-200.00")]);
    decide(cards, &view, &[-20000]);
    cards.home.number("SELECT id FROM transactions WHERE kind = 'expense'")
}

#[test]
fn a_card_payoff_turns_the_saved_bill_into_the_transfer_and_undo_restores_it() {
    let cards = Cards::new("card-conversion");
    let expense = imported_bill(&cards);
    cards.home.run(&format!("INSERT INTO tags (id, name) VALUES (1, 'Invented'); INSERT INTO transaction_tags VALUES ({expense}, 1)"));
    cards.home.run(&format!("UPDATE transactions SET rate_to_base = 4.4321, updated_at = '2030-02-12 08:00:00.000' WHERE id = {expense}"));
    let before = expense_tables(&cards);
    let balances = cards.home.balances();

    let view = cards.cards_only(&[payoff("14", "200.00", "")]);
    let matching = &row(&view, 20000).matching;
    assert_eq!(conversion(&view, 20000), [(Choice::ConvertExpense { transaction_id: expense }, None)]);
    assert_eq!((matching.state, matching.suggestion.clone()), (RowState::PossibleDuplicate, Some(Choice::ConvertExpense { transaction_id: expense })));
    assert_eq!(matching.matches[0].other_account_id, Some(cards.card));
    let saved = decide(&cards, &view, &[20000]);
    assert_eq!((saved.linked, saved.income, saved.expenses, saved.transfers), (1, 0, 0, 0));
    let converted = format!("SELECT kind || ' ' || account_id || ' ' || to_account_id || ' ' || amount || ' ' || amount_to || ' ' || rate_to_base FROM transactions WHERE id = {expense}");
    assert_eq!(cards.home.texts(&converted), [format!("transfer {} {} 20000 20000 4.4321", cards.ubs, cards.card)]);
    assert_eq!(cards.home.number("SELECT COUNT(*) FROM transactions"), 1);
    assert_eq!(cards.home.number(&format!("SELECT COUNT(*) FROM transaction_lines WHERE transaction_id = {expense}")), 0);
    assert_eq!(cards.home.number(&format!("SELECT COUNT(*) FROM import_rows WHERE status = 'linked' AND transaction_id = {expense} AND account_id = {}", cards.card)), 1);
    assert_eq!(cards.home.number("SELECT COUNT(*) FROM transaction_tags"), 1);
    assert_ne!(cards.home.balances(), balances);

    batches::undo_import(&cards.home.db, saved.batch_id.unwrap()).unwrap();
    assert!(expense_tables(&cards) == before);
    assert_eq!(cards.home.balances(), balances);
}

#[test]
fn a_re_import_after_the_conversion_does_not_count_the_payoff_twice() {
    let cards = Cards::new("card-conversion-again");
    let expense = imported_bill(&cards);
    let view = cards.cards_only(&[payoff("14", "200.00", "")]);
    decide(&cards, &view, &[20000]);
    let (balances, transactions) = (cards.home.balances(), cards.home.transactions());

    let view = cards.home.start(Bank::Ubs, &[account_file(&[bill("12", "-200.00")]), card_file(&[payoff("14", "200.00", "")])]);
    assert!(review(&view).rows.is_empty());
    let saved = cards.home.decide(view.token, &[]).unwrap();
    assert_eq!((saved.batch_id, saved.linked, saved.transfers), (None, 0, 0));
    assert_eq!((cards.home.balances(), cards.home.transactions()), (balances, transactions));
    assert_eq!(cards.home.number(&format!("SELECT COUNT(*) FROM import_rows WHERE transaction_id = {expense}")), 2);
}

#[test]
fn a_conversion_that_is_not_unique_or_has_a_sector_is_not_preselected() {
    let cards = Cards::new("card-conversion-two-bills");
    let (first, _) = cards.home.purchase(cards.ubs, "2030-02-12", &[20000]);
    let (second, _) = cards.home.purchase(cards.ubs, "2030-02-13", &[20000]);
    let view = cards.cards_only(&[payoff("14", "200.00", "")]);
    let both = [first, second].map(|transaction_id| (Choice::ConvertExpense { transaction_id }, None));
    assert_eq!(conversion(&view, 20000), both);
    assert_eq!(state(&view, 20000), (RowState::PossibleDuplicate, 0, None));

    let cards = Cards::new("card-conversion-two-payoffs");
    let (expense, _) = cards.home.purchase(cards.ubs, "2030-02-12", &[20000]);
    let view = cards.cards_only(&[payoff("14", "200.00", ""), payoff("15", "200.00", "")]);
    assert!(review(&view).rows.iter().all(|row| row.matching.suggestion.is_none()));
    assert!(review(&view).rows.iter().all(|row| row.matching.matches.len() == 1 && row.matching.matches[0].choice == Choice::ConvertExpense { transaction_id: expense }));

    let cards = Cards::new("card-conversion-sector");
    let (expense, _) = cards.home.purchase(cards.ubs, "2030-02-12", &[20000]);
    let view = cards.cards_only(&[payoff("14", "200.00", "Refunds")]);
    assert_eq!(conversion(&view, 20000), [(Choice::ConvertExpense { transaction_id: expense }, None)]);
    assert_eq!(state(&view, 20000), (RowState::PossibleDuplicate, 0, None));
    let saved = cards.home.decide(view.token, &[category(row(&view, 20000).id, cards.home.salary)]).unwrap();
    assert_eq!((saved.income, saved.expenses), (1, 0));

    let cards = Cards::new("card-conversion-far");
    cards.home.purchase(cards.ubs, "2030-02-08", &[20000]);
    cards.home.purchase(cards.ubs, "2030-02-14", &[20001]);
    let view = cards.cards_only(&[payoff("14", "200.00", "")]);
    assert!(conversion(&view, 20000).is_empty());
}

#[test]
fn a_bill_with_links_is_offered_blocked_and_cannot_be_converted() {
    let linked: [(&str, fn(&Cards, i64, i64)); 6] = [
        ("split", |_, _, _| {}),
        ("refund", |cards, expense, line| {
            cards.home.run(&format!(
                "INSERT INTO refunds (id, transaction_id, date) VALUES (1, {expense}, '2030-02-13'); INSERT INTO refund_lines VALUES (1, {line}, 100)"
            ))
        }),
        ("trip", |cards, _, line| {
            cards.home.run(&format!("INSERT INTO trips (id, name) VALUES (1, 'Trip'); UPDATE transaction_lines SET trip_id = 1 WHERE id = {line}"))
        }),
        ("capex", |cards, _, line| cards.home.run(&format!("UPDATE transaction_lines SET asset_id = 1, increases_asset_value = 1 WHERE id = {line}"))),
        ("sale", |cards, expense, _| cards.home.run(&format!("UPDATE assets SET sale_transaction_id = {expense} WHERE id = 1"))),
        ("recurring", |cards, expense, _| {
            let template = json!({ "kind": "expense", "date": "2029-01-01", "description": "Rent", "account_id": cards.ubs,
                                   "to_account_id": null, "amount": 100, "amount_to": null, "lines": [] });
            cards.home.run(&format!(
                "INSERT INTO recurring_rules (id, template, frequency, day, start_date, end_date) VALUES (1, '{template}', 'monthly', 1, '2029-01-01', '2029-02-01');
                 INSERT INTO recurring_occurrences VALUES (1, '2029-01-01', 'created', {expense})"
            ))
        }),
    ];
    for (name, link) in linked {
        let cards = Cards::new(&format!("card-conversion-{name}"));
        let amounts: &[i64] = if name == "split" { &[15000, 5000] } else { &[20000] };
        let (expense, lines) = cards.home.purchase(cards.ubs, "2030-02-12", amounts);
        link(&cards, expense, lines[0]);
        let before = cards.home.transactions();
        let view = cards.cards_only(&[payoff("14", "200.00", "")]);
        assert_eq!(conversion(&view, 20000), [(Choice::ConvertExpense { transaction_id: expense }, Some("import_expense_linked"))], "{name}");
        assert_eq!(state(&view, 20000), (RowState::PossibleDuplicate, 0, None), "{name}");
        assert!(review(&view).rows[0].filled.is_none(), "{name}");
        let forced = json!({ "row_id": row(&view, 20000).id, "description": "Card", "decision": "convert_expense", "transaction_id": expense });
        assert_eq!(cards.home.decide(view.token, &[forced]).unwrap_err(), format!("import_row|{}|import_expense_linked", row(&view, 20000).id), "{name}");
        assert_eq!(cards.home.transactions(), before, "{name}");
    }
}
