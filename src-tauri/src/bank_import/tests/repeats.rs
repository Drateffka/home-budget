use super::household::*;
use super::*;
use crate::bank_import::batches::undo_import;
use crate::bank_import::repeats::{Answers, ComparedRow, Comparison, Original, Overlap, OverlapAnswer, PossibleRow, StoredKey, compare, maximum_matching};
use crate::bank_import::session::{ImportView, NumberStatus, RowProblem, RowView};
use crate::bank_import::{answer_overlap, change_row_account, restore_row};
use serde_json::{Value, json};
use std::collections::BTreeSet;

pub struct Random(pub u64);

impl Random {
    pub fn below(&mut self, limit: usize) -> usize {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 33) as usize % limit
    }
}

type TestFile = (Vec<usize>, usize);

fn orders(count: usize) -> Vec<Vec<usize>> {
    let Some(last) = count.checked_sub(1) else { return vec![Vec::new()] };
    let insert = |order: Vec<usize>| {
        (0..=order.len()).map(move |place| {
            let mut longer = order.clone();
            longer.insert(place, last);
            longer
        })
    };
    orders(last).into_iter().flat_map(insert).collect()
}

fn possible(row_id: usize, can_be_same: bool) -> PossibleRow {
    PossibleRow { row_id, can_be_same }
}

fn compare_counts(files: &[TestFile], stored: &[usize], answers: &Answers) -> Comparison {
    compare_imported(files, stored, answers, &[0, 1, 2, 3])
}

fn compare_imported(files: &[TestFile], stored: &[usize], answers: &Answers, imported: &[usize]) -> Comparison {
    let mut id = 0;
    let rows = |(numbers, count): &TestFile| {
        let row = |id: usize| ComparedRow { id, key: "key", numbers: numbers.clone(), too_old: false };
        let found = (id..id + count).map(row).collect();
        id += count;
        found
    };
    let files: Vec<Vec<ComparedRow>> = files.iter().map(rows).collect();
    let stored: Vec<StoredKey> = stored.iter().map(|number| StoredKey { key: "key", number: *number }).collect();
    compare(&files, &stored, answers, |numbers| numbers.iter().any(|number| imported.contains(number)))
}

fn new_rows(files: &[TestFile], found: &Comparison) -> usize {
    let same = found.overlaps.values().filter(|overlap| overlap.same_row().is_some()).count();
    files.iter().map(|(_, count)| count).sum::<usize>() - found.repeated.len() - same
}

fn fewest_possible(files: &[TestFile], stored: &[usize], numbers: usize, most: usize) -> usize {
    let mut best = usize::MAX;
    for code in 0..(most + 1).pow(numbers as u32) {
        let payments: Vec<usize> = (0..numbers).map(|number| code / (most + 1).pow(number as u32) % (most + 1)).collect();
        let has_stored = (0..numbers).all(|number| payments[number] >= stored.iter().filter(|found| **found == number).count());
        let has_files = files.iter().all(|(possible, count)| possible.iter().map(|number| payments[*number]).sum::<usize>() >= *count);
        if has_stored && has_files {
            best = best.min(payments.iter().sum());
        }
    }
    best - stored.len()
}

fn partly_overlap(a: &[usize], b: &[usize]) -> bool {
    let within = |a: &[usize], b: &[usize]| a.iter().all(|number| b.contains(number));
    a.iter().any(|number| b.contains(number)) && !within(a, b) && !within(b, a)
}

#[test]
fn a_matching_is_the_largest_one_and_prefers_the_first_stored_rows() {
    let fits = |known: usize, row: usize| [(0, 0), (0, 1), (1, 0)].contains(&(known, row));
    assert_eq!(maximum_matching(2, 2, 2, fits), [Some(1), Some(0)]);
    assert_eq!(maximum_matching(1, 1, 2, |_, row| row == 1), [None, Some(0)]);
    assert_eq!(maximum_matching(1, 1, 2, |_, _| true), [Some(0), None]);

    let mut random = Random(7);
    for _ in 0..2000 {
        let (known, rows) = (random.below(5), random.below(5));
        let edges: Vec<bool> = (0..known * rows).map(|_| random.below(3) > 0).collect();
        let fits = |k: usize, r: usize| edges[k * rows + r];
        let matched = maximum_matching(known, rows, rows, fits);
        let used: BTreeSet<usize> = matched.iter().flatten().copied().collect();
        assert_eq!(used.len(), matched.iter().flatten().count());
        assert!(matched.iter().enumerate().all(|(row, known)| known.is_none_or(|known| fits(known, row))));
        let mut best: BTreeSet<usize> = BTreeSet::new();
        for order in orders(rows) {
            for chosen in 0..1usize << known {
                let set: BTreeSet<usize> = (0..known).filter(|k| chosen >> k & 1 == 1).collect();
                let works = set.len() <= rows && set.iter().zip(&order).all(|(k, r)| fits(*k, *r));
                if works && (set.len() > best.len() || set.len() == best.len() && set < best) {
                    best = set;
                }
            }
        }
        assert_eq!(used, best);
    }
}

#[test]
fn candidate_lists_decide_what_one_new_row_says_about_another() {
    let no_answers = Answers::new();
    let count = |files: &[TestFile], stored: &[usize]| {
        let found = compare_counts(files, stored, &no_answers);
        (new_rows(files, &found), found.overlaps.len())
    };
    assert_eq!(count(&[(vec![0, 1], 1), (vec![0, 1], 2)], &[]), (2, 0));
    assert_eq!(count(&[(vec![0], 1), (vec![0, 1], 1)], &[]), (1, 0));
    assert_eq!(count(&[(vec![0], 1), (vec![1], 1), (vec![0, 1], 1)], &[]), (2, 0));
    assert_eq!(count(&[(vec![0], 1), (vec![1], 1), (vec![0, 1], 3)], &[]), (3, 0));
    assert_eq!(count(&[(vec![0, 1], 1), (vec![2, 3], 1)], &[]), (2, 0));
    assert_eq!(count(&[(vec![0, 1], 1), (vec![1, 2], 1)], &[]), (2, 1));
    assert_eq!(count(&[(vec![1], 1), (vec![0, 1], 1), (vec![1, 2], 1)], &[]), (1, 0));
    assert_eq!(count(&[(vec![0, 1], 1), (vec![1, 2], 1)], &[1]), (0, 0));
    assert_eq!(count(&[(vec![0, 1], 1), (vec![1, 2], 1)], &[0]), (1, 0));
    assert_eq!(count(&[(vec![0, 1], 1), (vec![0, 2], 1), (vec![1, 2], 1)], &[]), (3, 2));
}

#[test]
fn an_answer_about_one_row_changes_what_the_others_can_be() {
    let same = |row_id: usize| Overlap { rows: vec![possible(row_id, true)], answer: Some(OverlapAnswer::SameTransaction { row_id }) };
    let triangle = [(vec![0, 1], 1), (vec![0, 2], 1), (vec![1, 2], 1)];
    let found = compare_counts(&triangle, &[], &Answers::from([(1, same(0))]));
    assert_eq!((new_rows(&triangle, &found), found.common_numbers[&0].clone(), found.overlaps.len()), (2, vec![0], 1));
    let impossible = compare_counts(&triangle, &[], &Answers::from([(1, same(0)), (2, same(0))]));
    assert_eq!((new_rows(&triangle, &impossible), &impossible.overlaps[&2]), (2, &Overlap { rows: vec![possible(0, false)], answer: None }));
    let mut lost = same(0);
    lost.ask_again();
    let alone = compare_counts(&triangle[..1], &[], &Answers::from([(0, lost.clone())]));
    assert_eq!(alone.overlaps[&0], Overlap { rows: vec![possible(0, false)], answer: None });
    let back = compare_counts(&triangle[..2], &[], &Answers::from([(1, lost)]));
    assert_eq!(back.overlaps[&1], Overlap { rows: vec![possible(0, true)], answer: None });

    let wide = [(vec![0, 1, 2], 1), (vec![0, 1, 3], 1), (vec![0, 2, 3], 1)];
    let found = |answers: &Answers| compare_imported(&wide, &[], answers, &[1, 2]);
    assert_eq!(found(&Answers::new()).overlaps[&2].rows, [possible(0, true), possible(1, false)]);
    let after_one = found(&Answers::from([(1, same(0))]));
    assert_eq!((after_one.overlaps[&1].same_row(), &after_one.overlaps[&2]), (Some(0), &Overlap { rows: vec![possible(0, false)], answer: None }));
    assert_eq!(found(&Answers::from([(1, same(0)), (2, same(0))])).overlaps[&2], after_one.overlaps[&2]);

    let with_all = [(vec![0, 1], 1), (vec![1, 2], 1), (vec![0, 1, 2], 2)];
    assert_eq!(new_rows(&with_all, &compare_counts(&with_all, &[], &Answers::new())), 2);
    let found = compare_counts(&with_all, &[], &Answers::from([(1, same(0))]));
    assert_eq!((new_rows(&with_all, &found), found.repeated.get(&2), found.repeated.get(&3)), (2, Some(&Original::OtherFile), None));

    let two = [(vec![0, 1], 2), (vec![1, 2], 2)];
    let found = compare_counts(&two, &[], &Answers::from([(2, same(0)), (3, same(0))]));
    assert_eq!((found.overlaps[&2].same_row(), found.overlaps[&3].same_row(), found.overlaps[&3].rows.clone()), (Some(0), None, vec![possible(1, true), possible(0, false)]));

    let answer = |saved: &[(usize, bool)], imported: &[usize]| {
        let rows = saved.iter().map(|(row_id, can_be_same)| possible(*row_id, *can_be_same)).collect();
        let separate = Overlap { rows, answer: Some(OverlapAnswer::AddAsNew) };
        compare_imported(&triangle, &[], &Answers::from([(2, separate)]), imported).overlaps[&2].answer.clone()
    };
    let add_as_new = Some(OverlapAnswer::AddAsNew);
    assert_eq!((answer(&[(0, true), (1, true)], &[0, 1, 2]), answer(&[(0, true)], &[0, 1, 2])), (add_as_new.clone(), None));
    assert_eq!((answer(&[(0, true), (1, true)], &[0]), answer(&[(0, false), (1, false)], &[0])), (add_as_new.clone(), add_as_new));
    assert_eq!(answer(&[(0, false), (1, true)], &[0, 1, 2]), None);
}

#[test]
fn random_candidate_lists_give_the_fewest_possible_payments() {
    let lists: Vec<Vec<usize>> = vec![vec![0], vec![1], vec![2], vec![0, 1], vec![0, 2], vec![1, 2], vec![0, 1, 2]];
    let (mut random, mut random_accounts) = (Random(11), Random(12));
    let (mut clear_cases, mut refused) = (0, 0);
    for _ in 0..4000 {
        let mut files: Vec<TestFile> = (0..1 + random.below(4)).map(|_| (lists[random.below(lists.len())].clone(), random.below(3))).collect();
        files.sort_by_key(|(numbers, _)| (numbers.len(), numbers.clone()));
        let stored: Vec<usize> = (0..random.below(3)).map(|_| random.below(3)).collect();
        let found = compare_counts(&files, &stored, &Answers::new());
        let expected = fewest_possible(&files, &stored, 3, 5);
        let is_clear = files.iter().all(|(a, _)| files.iter().all(|(b, _)| !partly_overlap(a, b)));
        if is_clear {
            clear_cases += 1;
            assert_eq!((new_rows(&files, &found), found.overlaps.len()), (expected, 0), "{files:?} {stored:?}");
        } else {
            assert!(new_rows(&files, &found) >= expected, "{files:?} {stored:?}");
        }
        let imported: Vec<usize> = (0..3).filter(|_| random_accounts.below(2) == 1).collect();
        let found = compare_imported(&files, &stored, &Answers::new(), &imported);
        assert_eq!(new_rows(&files, &found), new_rows(&files, &compare_counts(&files, &stored, &Answers::new())));
        let rows: Vec<(usize, &Vec<usize>)> =
            files.iter().enumerate().flat_map(|(file, (numbers, count))| std::iter::repeat_n((file, numbers), *count)).collect();
        let new_ids: Vec<usize> = (0..rows.len()).filter(|id| !found.repeated.contains_key(id)).collect();
        for id in &new_ids {
            let (file, numbers) = rows[*id];
            let earlier = new_ids.iter().filter(|other| rows[**other].0 < file && partly_overlap(rows[**other].1, numbers));
            let can_be_same = |other: usize| imported.iter().any(|number| numbers.contains(number) && rows[other].1.contains(number));
            let expected: Vec<PossibleRow> = earlier.map(|other| possible(*other, can_be_same(*other))).collect();
            let asked = found.overlaps.get(id).map_or(&[][..], |overlap| &overlap.rows);
            assert_eq!(asked, expected, "{files:?} {stored:?} {imported:?}");
            refused += asked.iter().filter(|row| !row.can_be_same).count();
        }
    }
    assert!(clear_cases > 500 && refused > 100, "{clear_cases} {refused}");
}

fn card(title: &str) -> String {
    alior_row("11-02-2030", "-10,00", "", "").replace("Zakup", title)
}

pub fn card_file(numbers: &[&str], cards: &[&str]) -> String {
    alior(&numbers.join(", "), &cards.iter().map(|title| card(title)).collect::<String>())
}

pub struct Cards {
    pub home: Household,
    pub accounts: [i64; 3],
}

const NUMBERS: [&str; 3] = [ALIOR_FIRST, ALIOR_SECOND, ALIOR_THIRD];

impl Cards {
    pub fn new(name: &str) -> Cards {
        let home = Household::new(name);
        let accounts = [0, 1, 2].map(|index| home.account(&format!("Card {index}"), "PLN", "2030-01-01", NUMBERS[index]));
        Cards { home, accounts }
    }

    pub fn open(&self, files: &[String], preferred: &[usize]) -> ImportView {
        let view = self.home.start(Bank::Alior, files);
        let choice = |group: &crate::bank_import::session::GroupView| {
            let linked = group.number_ids.iter().map(|id| &view.numbers[*id]).filter(|number| number.status == NumberStatus::Linked);
            let possible: Vec<i64> = linked.filter_map(|number| number.account_id).collect();
            let account = preferred.iter().map(|index| self.accounts[*index]).find(|id| possible.contains(id)).or(possible.first().copied())?;
            Some(json!({ "group_id": group.id, "account_id": account }))
        };
        let groups: Vec<Value> = view.groups.iter().filter_map(choice).collect();
        if groups.is_empty() {
            return view;
        }
        self.home.save(view.token, json!({ "numbers": [], "groups": groups })).unwrap()
    }

    fn answer_all(&self, mut view: ImportView, same: bool) -> ImportView {
        loop {
            let rows = &view.review.as_ref().unwrap().rows;
            let undecided = rows.iter().find(|row| row.matching.is_undecided());
            let without_account = rows.iter().find(|row| row.problem == Some(RowProblem::AccountRequired));
            view = match (undecided, without_account) {
                (Some(row), _) => {
                    let first = row.matching.overlap.as_ref().unwrap().rows.iter().find(|first| same && first.can_be_same);
                    let answer = first.map_or(OverlapAnswer::AddAsNew, |first| OverlapAnswer::SameTransaction { row_id: first.row_id });
                    answer_overlap(&self.home.db, view.token, row.id, Some(answer), TODAY).unwrap()
                }
                (None, Some(row)) => change_row_account(&self.home.db, view.token, row.id, row.account_choices[0], TODAY).unwrap(),
                (None, None) => return view,
            };
        }
    }

    fn add_all(&self, view: &ImportView) -> usize {
        let rows = view.review.as_ref().unwrap().rows.iter().filter(|row| row.matching.same_row().is_none());
        let decisions: Vec<Value> = rows.map(|row| category(row.id, self.home.food)).collect();
        self.home.decide(view.token, &decisions).unwrap();
        decisions.len()
    }

    fn import(&self, files: &[String], preferred: &[usize]) -> usize {
        let view = self.open(files, preferred);
        self.add_all(&self.answer_all(view, false))
    }

    fn count(&self, files: &[String]) -> usize {
        self.open(files, &[]).review.unwrap().rows.len()
    }

    fn stored(&self) -> Vec<String> {
        self.home.texts("SELECT concat_ws(' ', account_id, substr(account_number, -1), status, counted, transaction_id) FROM import_rows ORDER BY id")
    }
}

fn in_order(files: &[String], order: &[usize]) -> Vec<String> {
    order.iter().map(|index| files[*index].clone()).collect()
}

fn shown_lines(view: &ImportView) -> Vec<(i64, String, usize, bool)> {
    let shown = |row: &crate::bank_import::session::RowView| (row.account_id.unwrap_or(0), row.title.clone(), row.line, row.matching.is_undecided());
    let mut lines: Vec<_> = view.review.as_ref().unwrap().rows.iter().map(shown).collect();
    lines.sort();
    lines
}

#[test]
fn the_same_file_has_no_new_rows_after_every_kind_of_edit() {
    let home = Household::new("repeat-edits");
    let rows = [main_line("11", "-10,00", "A"), main_line("12", "-20,00", "B"), main_line("13", "30,00", "C")];
    home.import(&rows, &[category(0, home.food), transfer(1, home.cash, None), category(2, home.salary)]);
    home.run(&format!(
        "UPDATE transactions SET description = 'x', date = '2030-01-20', account_id = {}, amount = 777 WHERE id = 1;
         UPDATE transaction_lines SET amount = 777, category_id = {} WHERE transaction_id = 1;
         UPDATE transactions SET to_account_id = {} WHERE id = 2",
        home.cash, home.power, home.euro
    ));
    let before = home.everything();
    let view = home.start(Bank::Pekao, &[pekao(&rows.concat())]);
    let review = view.review.unwrap();
    assert_eq!((review.rows.len(), review.hidden, review.summary.repeated), (0, 0, 3));
    let saved = home.decide(view.token, &[]).unwrap();
    assert_eq!((saved.batch_id, saved.summary.repeated), (None, 3));
    assert_eq!(home.decide(view.token, &[skip(0)]).unwrap_err(), "import_row|0|import_row_changed");
    assert!(home.everything() == before);
}

#[test]
fn overlapping_files_give_the_same_rows_together_and_one_after_another() {
    let file = |rows: &[&str]| pekao(&rows.iter().map(|title| main_line("11", "-10,00", title)).collect::<String>());
    let files = [file(&["A", "A", "B"]), file(&["A", "B", "B", "C"]), file(&["A", "A", "A", "C"])];
    let expected = ["A", "A", "A", "B", "B", "C"];
    let titles = |home: &Household| home.texts("SELECT title FROM import_rows ORDER BY title");
    for order in orders(files.len()) {
        let ordered = in_order(&files, &order);
        let home = Household::new("overlap");
        let view = home.start(Bank::Pekao, &ordered);
        let review = view.review.unwrap();
        assert_eq!((review.rows.len(), review.summary.repeated), (6, 5));
        let decisions: Vec<Value> = review.rows.iter().map(|row| category(row.id, home.food)).collect();
        home.decide(view.token, &decisions).unwrap();
        assert_eq!(titles(&home), expected);
        assert_eq!(home.start(Bank::Pekao, &files).review.unwrap().rows.len(), 0);

        let home = Household::new("one-by-one");
        for file in &ordered {
            let view = home.start(Bank::Pekao, std::slice::from_ref(file));
            let decisions: Vec<Value> = view.review.unwrap().rows.iter().map(|row| category(row.id, home.food)).collect();
            home.decide(view.token, &decisions).unwrap();
        }
        assert_eq!(titles(&home), expected);
    }
    let home = Household::new("same-file");
    assert_eq!(home.start(Bank::Pekao, &[files[0].clone(), files[0].clone()]).review.unwrap().rows.len(), 3);
}

#[test]
fn one_stored_and_two_in_the_file_is_one_new_and_opposite_or_late_rows_stay() {
    let home = Household::new("one-and-two");
    home.import(&[main_line("11", "-10,00", "A"), main_line("20", "-5,00", "Last")], &[category(0, home.food), skip(1)]);
    let rows = [
        main_line("11", "-10,00", "A"),
        main_line("11", "-10,00", "A"),
        main_line("11", "10,00", "A"),
        main_line("12", "-7,00", "Late card payment"),
        main_line("20", "-5,00", "Last"),
    ];
    let view = home.start(Bank::Pekao, &[pekao(&rows.concat())]);
    let review = view.review.unwrap();
    assert_eq!(review.rows.iter().map(|row| row.id).collect::<Vec<_>>(), [1, 2, 3]);
    assert_eq!((review.hidden, review.summary.repeated), (1, 2));
}

#[test]
fn quotes_never_change_the_number_of_rows() {
    let quoted = |title: &str| alior_row("11-02-2030", "-10,00", ALIOR_FIRST, "").replace("Zakup", title);
    let plain = quoted("Sklep \"Ala\"");
    let escaped = quoted("\"Sklep \"\"Ala\"\"\"");
    for second in [plain.clone(), escaped.clone()] {
        let cards = Cards::new("quotes");
        cards.import(&[alior(ALIOR_FIRST, &plain)], &[]);
        assert_eq!(cards.count(&[alior(ALIOR_FIRST, &second)]), 0);
        assert_eq!(cards.count(&[alior(ALIOR_FIRST, &(quoted("Sklep Ala") + &quoted("\"Sklep Ala\"")))]), 1);
    }
    let home = Household::new("pekao-reference");
    let with_reference = |reference: &str, title: &str| main_line("11", "-10,00", title).replace(";;PRZELEW", &format!(";'{reference};PRZELEW"));
    home.import(&[with_reference("R1", "\"A\""), main_line("11", "-10,00", "B")], &[category(0, home.food), category(1, home.food)]);
    let rows = [with_reference("R1", "Changed"), with_reference("R2", "A"), main_line("11", "-10,00", "\"B\"")];
    let shown = home.start(Bank::Pekao, &[pekao(&rows.concat())]).review.unwrap().rows;
    assert_eq!(shown.iter().map(|row| row.id).collect::<Vec<_>>(), [1]);
}

#[test]
fn card_rows_are_compared_with_every_number_of_their_file() {
    let cards = Cards::new("card-numbers");
    let all = card_file(&NUMBERS, &["A"]);
    assert_eq!(cards.import(&[card_file(&NUMBERS[..2], &["A"])], &[1]), 1);
    assert_eq!(cards.stored(), [format!("{} 2 created 1 1", cards.accounts[1])]);
    for chosen in [0, 1, 2] {
        assert_eq!(cards.open(std::slice::from_ref(&all), &[chosen]).review.unwrap().rows.len(), 0);
    }
    assert_eq!(cards.count(&[card_file(&NUMBERS[1..2], &["A"])]), 0);
    assert_eq!(cards.count(&[card_file(&NUMBERS[..1], &["A"])]), 1);
    let with_number = alior(ALIOR_SECOND, &card("A").replace(";PLN;;", &format!(";PLN;{ALIOR_SECOND};")));
    assert_eq!(cards.count(&[with_number]), 1);
    let two = cards.open(&[card_file(&NUMBERS, &["A", "A"])], &[0]);
    let shown = two.review.as_ref().unwrap().rows[0].id;
    for account in [1, 2, 0] {
        let changed = change_row_account(&cards.home.db, two.token, shown, cards.accounts[account], TODAY).unwrap().review.unwrap();
        assert_eq!(changed.rows.iter().map(|row| (row.id, row.account_id)).collect::<Vec<_>>(), [(shown, Some(cards.accounts[account]))]);
    }
}

#[test]
fn a_relinked_unlinked_or_skipped_number_keeps_its_rows_hidden_and_its_money_in_place() {
    for is_card in [false, true] {
        let changes = [
            ("relinked", "UPDATE bank_accounts SET account_id = NULL WHERE number = '{first}'; UPDATE bank_accounts SET account_id = {main} WHERE number = '{first}'"),
            ("removed", "DELETE FROM bank_accounts WHERE number = '{first}'"),
            ("not-imported", "UPDATE bank_accounts SET account_id = NULL WHERE number = '{first}'"),
            ("archived", "UPDATE accounts SET archived_at = '2030-02-20' WHERE id = {account}"),
        ];
        for (name, change) in changes {
            let cards = Cards::new(&format!("relink-{is_card}-{name}"));
            let home = &cards.home;
            let target = home.account("Target", "PLN", "2030-01-01", "");
            let text = if is_card {
                card_file(&NUMBERS[..2], &["A"])
            } else {
                alior(&NUMBERS[..2].join(", "), &alior_row("11-02-2030", "-10,00", ALIOR_FIRST, ""))
            };
            assert_eq!(cards.import(std::slice::from_ref(&text), &[0]), 1);
            let (balances, transactions) = (home.balances(), home.transactions());
            let change = change.replace("{first}", ALIOR_FIRST).replace("{main}", &target.to_string()).replace("{account}", &cards.accounts[0].to_string());
            home.run(&change);
            let mut view = home.start(Bank::Alior, std::slice::from_ref(&text));
            let asks = view.numbers.iter().any(|number| number.status == NumberStatus::New) || view.groups.iter().any(|group| group.account_id.is_none());
            if asks {
                let numbers: Vec<Value> = if name == "removed" { vec![json!({ "number_id": 0, "account_id": null })] } else { Vec::new() };
                let groups: Vec<Value> = view.groups.iter().map(|_| json!({ "group_id": 0, "account_id": cards.accounts[1] })).collect();
                view = home.save(view.token, json!({ "numbers": numbers, "groups": groups })).unwrap();
            }
            let review = view.review.unwrap();
            assert_eq!((review.rows.len(), review.hidden), (0, 0), "{is_card} {name}");
            assert_eq!(home.decide(view.token, &[]).unwrap().batch_id, None);
            assert_eq!((home.balances(), home.transactions()), (balances, transactions));
        }
    }
}

#[test]
fn an_identical_row_of_a_new_number_is_new_and_yellow() {
    let home = Household::new("new-number");
    home.import(&[main_line("11", "-10,00", "Fee")], &[category(0, home.food)]);
    let input = json!({ "name": "Main", "type": "current", "currency": "PLN", "opening_balance": 100, "opening_date": "2030-01-01", "notes": "", "number": PEKAO_OTHER });
    home.with(|conn| crate::commands::save_account(conn, Some(home.main), &serde_json::from_value(input).unwrap())).unwrap();
    let text = pekao(&line("11", "-10,00", "PLN", PEKAO_OTHER, "", "Fee"));
    let view = home.start(Bank::Pekao, std::slice::from_ref(&text));
    let row = &view.review.as_ref().unwrap().rows[0];
    assert_eq!((row.account_id, row.matching.matches.len(), row.matching.suggestion.is_none()), (Some(home.main), 1, true));
    assert_eq!(serde_json::to_value(row).unwrap()["state"], "possible_duplicate");
    home.decide(view.token, &[category(0, home.food)]).unwrap();
    assert_eq!(home.texts("SELECT account_number FROM import_rows ORDER BY id"), [PEKAO_FIRST, PEKAO_OTHER]);
    assert_eq!(home.start(Bank::Pekao, &[text]).review.unwrap().rows.len(), 0);
}

#[test]
fn restoring_after_relinking_uses_the_account_chosen_now() {
    let home = Household::new("restore-relinked");
    let rows = [main_line("11", "-10,00", "A")];
    let first = home.import(&rows, &[category(0, home.food)]);
    let deleted = home.delete_transaction(1);
    home.run(&format!(
        "UPDATE bank_accounts SET account_id = NULL WHERE number = '{PEKAO_FIRST}';
         UPDATE bank_accounts SET account_id = {} WHERE number = '{PEKAO_FIRST}'",
        home.cash
    ));
    let before = home.balances();
    let token = home.pekao(&rows);
    let view = restore_row(&home.db, token, 0, true, TODAY).unwrap();
    assert_eq!(view.review.unwrap().rows[0].account_id, Some(home.cash));
    let second = home.decide(token, &[category(0, home.food)]).unwrap().batch_id.unwrap();
    assert_eq!(home.texts("SELECT concat_ws(' ', batch_id, account_id, account_number, status) FROM import_rows"), [format!("{second} {} {PEKAO_FIRST} created", home.cash)]);
    assert_eq!(home.balances(), ["Main 100", "Euro 100", "Cash -900"]);
    assert_eq!(home.undo_deletion(deleted).unwrap_err(), "import_undo_conflict");
    assert_eq!(home.balances(), ["Main 100", "Euro 100", "Cash -900"]);
    undo_import(&home.db, second).unwrap();
    assert_eq!((home.balances(), home.number("SELECT COUNT(*) FROM import_rows")), (before, 0));
    assert_eq!(home.start(Bank::Pekao, &[pekao(&rows.concat())]).review.unwrap().rows.len(), 1);
    undo_import(&home.db, first).unwrap();

    let cards = Cards::new("restore-card");
    let text = card_file(&NUMBERS, &["A"]);
    let view = cards.open(std::slice::from_ref(&text), &[0]);
    cards.home.decide(view.token, &[skip(0)]).unwrap();
    let view = cards.open(std::slice::from_ref(&text), &[2]);
    restore_row(&cards.home.db, view.token, 0, true, TODAY).unwrap();
    change_row_account(&cards.home.db, view.token, 0, cards.accounts[1], TODAY).unwrap();
    cards.home.decide(view.token, &[category(0, cards.home.food)]).unwrap();
    assert_eq!(cards.stored(), [format!("{} 2 created 1 1", cards.accounts[1])]);
    assert_eq!(cards.count(&[text]), 0);
}

#[test]
fn a_hidden_row_never_restores_one_that_still_has_a_transaction() {
    let home = Household::new("hidden-identical");
    let rows = vec![main_line("11", "-10,00", "A"); 3];
    home.import(&rows, &[category(0, home.food), skip(1), category(2, home.food)]);
    home.delete_transaction(2);
    for (count, stored) in [(1, vec![2]), (2, vec![2, 3]), (3, vec![2, 3])] {
        let files = [pekao(&rows[..count].concat()), pekao(&rows[..1].concat())];
        for order in orders(2) {
            let view = home.start(Bank::Pekao, &in_order(&files, &order));
            let review = view.review.unwrap();
            assert_eq!((review.rows.len(), review.hidden, review.summary.repeated), (0, stored.len(), count + 1));
            let hidden = crate::bank_import::with_import(&home.db, view.token, |conn, import| import.hidden_rows(conn)).unwrap();
            assert!(hidden.iter().all(|found| found.can_restore && found.row.allowed.is_empty()));
            let reasons: Vec<Value> = hidden.iter().map(|found| json!(found.reason)).collect();
            assert!(reasons.contains(&json!("skipped")) && reasons.len() == stored.len());
        }
    }
    let token = home.pekao(&rows);
    let hidden = crate::bank_import::with_import(&home.db, token, |conn, import| import.hidden_rows(conn)).unwrap();
    for found in &hidden {
        restore_row(&home.db, token, found.row.id, true, TODAY).unwrap();
    }
    let decisions: Vec<Value> = hidden.iter().map(|found| category(found.row.id, home.food)).collect();
    let saved = home.decide(token, &decisions).unwrap();
    assert_eq!((saved.expenses, saved.summary.repeated), (2, 1));
    assert_eq!(home.links(), ["1 created 1 -", "2 created 2 -", "3 created 3 -"]);
    assert_eq!(home.texts("SELECT concat(batch_id) FROM import_rows ORDER BY id"), ["1", "2", "2"]);
    undo_import(&home.db, 2).unwrap();
    assert_eq!(home.start(Bank::Pekao, &[pekao(&rows.concat())]).review.unwrap().rows.len(), 2);
    undo_import(&home.db, 1).unwrap();
    assert_eq!((home.balances()[0].as_str(), home.start(Bank::Pekao, &[pekao(&rows.concat())]).review.unwrap().rows.len()), ("Main 100", 3));
}

#[test]
fn rows_that_are_not_stored_never_hide_another_row() {
    let cards = Cards::new("not-stored");
    let home = &cards.home;
    home.run(&format!("UPDATE accounts SET opening_date = '2030-02-12' WHERE id = {}", cards.accounts[0]));
    let files = [card_file(&NUMBERS[..1], &["A"]), card_file(&NUMBERS[..2], &["A"])];
    for order in orders(2) {
        let view = cards.open(&in_order(&files, &order), &[1]);
        let review = view.review.as_ref().unwrap();
        assert_eq!(review.rows.iter().map(|row| row.account_id).collect::<Vec<_>>(), [Some(cards.accounts[1])]);
        assert_eq!(review.summary.before_opening[0].rows, 1);
        let late = change_row_account(&home.db, view.token, review.rows[0].id, cards.accounts[0], TODAY).unwrap().review.unwrap();
        assert_eq!((late.rows[0].problem.as_ref(), late.rows[0].allowed.len()), (Some(&RowProblem::BeforeOpening), 0));
    }
    let view = cards.open(&[card_file(&NUMBERS[..2], &["B"])], &[1]);
    cards.add_all(&view);
    let again = cards.open(&[card_file(&NUMBERS[..2], &["B"])], &[0]).review.unwrap();
    assert_eq!((again.rows.len(), again.summary.repeated, again.summary.before_opening.len()), (0, 1, 0));
}

#[test]
fn partly_overlapping_lists_are_shown_in_every_order_and_block_the_save() {
    let cards = Cards::new("partial");
    let home = &cards.home;
    let files = [
        card_file(&[ALIOR_FIRST, ALIOR_SECOND], &["A"]),
        card_file(&[ALIOR_THIRD, ALIOR_SECOND], &["A"]),
        card_file(&[ALIOR_FIRST, ALIOR_THIRD], &["A"]),
    ];
    let mut seen: Vec<Vec<(i64, String, usize, bool)>> = Vec::new();
    for order in orders(3) {
        let view = cards.open(&in_order(&files, &order), &[0, 1, 2]);
        let rows = &view.review.as_ref().unwrap().rows;
        let state = |id: usize| serde_json::to_value(&rows[id]).unwrap()["state"].clone();
        assert!((0..3).filter(|id| rows[*id].matching.is_undecided()).all(|id| state(id) == "possible_duplicate"));
        let decisions: Vec<Value> = rows.iter().map(|row| category(row.id, home.food)).collect();
        let before = home.everything();
        assert!(home.decide(view.token, &decisions).unwrap_err().ends_with("|import_overlap_undecided"));
        assert!(home.everything() == before);
        for row in rows {
            let other = row.account_choices.iter().find(|id| row.account_id != Some(**id)).unwrap();
            change_row_account(&home.db, view.token, row.id, *other, TODAY).unwrap();
        }
        assert!(home.decide(view.token, &decisions).unwrap_err().ends_with("|import_overlap_undecided"));
        seen.push(shown_lines(&view));
    }
    assert_eq!((seen[0].len(), seen[0].iter().filter(|line| line.3).count()), (3, 2));
    assert!(seen.iter().all(|lines| *lines == seen[0]));
}

#[test]
fn different_payments_from_partly_overlapping_files_are_both_added() {
    let files = [card_file(&[ALIOR_FIRST, ALIOR_SECOND], &["A"]), card_file(&[ALIOR_SECOND, ALIOR_THIRD], &["A"])];
    for order in orders(2) {
        let ordered = in_order(&files, &order);
        let cards = Cards::new("partial-new");
        assert_eq!(cards.import(&ordered, &[0, 2]), 2);
        assert_eq!((cards.count(&files), cards.home.number("SELECT COUNT(*) FROM transactions")), (0, 2));

        let cards = Cards::new("partial-separately");
        assert_eq!(cards.import(&ordered[..1], &[0, 2]) + cards.import(&ordered[1..], &[0, 2]), 2);
        let cards = Cards::new("partial-shared");
        assert_eq!((cards.import(&ordered[..1], &[1]), cards.import(&ordered[1..], &[1])), (1, 0));
    }
}

#[test]
fn the_same_payment_from_partly_overlapping_files_is_one_transaction_with_both_rows() {
    let files = [card_file(&[ALIOR_FIRST, ALIOR_SECOND], &["A"]), card_file(&[ALIOR_SECOND, ALIOR_THIRD], &["A"])];
    for order in orders(2) {
        let cards = Cards::new("partial-same");
        let home = &cards.home;
        let before = home.balances();
        let view = cards.open(&in_order(&files, &order), &[0, 2]);
        let rows = &view.review.as_ref().unwrap().rows;
        let asked = rows.iter().find(|row| row.matching.is_undecided()).unwrap().id;
        let first = rows.iter().find(|row| row.id != asked).unwrap().id;
        let answer = |answer: Option<OverlapAnswer>| answer_overlap(&home.db, view.token, asked, answer, TODAY);
        assert_eq!(answer(Some(OverlapAnswer::SameTransaction { row_id: asked })).unwrap_err(), "import_choice_invalid");
        assert_eq!(answer_overlap(&home.db, view.token, first, None, TODAY).unwrap_err(), "import_choice_invalid");
        answer(Some(OverlapAnswer::AddAsNew)).unwrap();
        answer(None).unwrap();
        let review = answer(Some(OverlapAnswer::SameTransaction { row_id: first })).unwrap().review.unwrap();
        let row = review.rows.iter().find(|row| row.id == first).unwrap();
        assert_eq!((row.problem.as_ref(), row.account_choices.clone()), (Some(&RowProblem::AccountRequired), vec![cards.accounts[1]]));
        assert_eq!(home.decide(view.token, &[category(first, home.food)]).unwrap_err(), format!("import_row|{}|import_row_account_required", first.min(asked)));
        change_row_account(&home.db, view.token, first, cards.accounts[1], TODAY).unwrap();
        assert_eq!(
            home.decide(view.token, &[category(first, home.food), skip(asked)]).unwrap_err(),
            format!("import_row|{asked}|import_decision_invalid")
        );
        let saved = home.decide(view.token, &[category(first, home.food)]).unwrap();
        assert_eq!((saved.expenses, saved.linked, saved.skipped, saved.summary.repeated), (1, 0, 0, 1));
        let mut stored = cards.stored();
        stored.sort();
        assert_eq!(stored, [0, 1].map(|counted| format!("{} 2 created {counted} 1", cards.accounts[1])));
        assert_eq!(home.with(|conn| crate::bank_import::bank_data::read(conn, crate::bank_import::bank_data::Source::Transaction, 1)).unwrap().len(), 2);

        assert_eq!(cards.count(&files), 0);
        assert_eq!(cards.count(&[files[1].clone(), files[0].clone()]), 0);
        assert_eq!(cards.count(&[card_file(&NUMBERS[1..2], &["A", "A"])]), 1);

        let state = || (home.links(), cards.stored(), home.transactions(), home.balances());
        let after = state();
        let deleted = home.delete_transaction(1);
        assert_eq!(cards.open(&files, &[1]).review.unwrap().hidden, 1);
        home.undo_deletion(deleted).unwrap();
        assert_eq!(state(), after);

        let deleted = home.delete_transaction(1);
        home.run("UPDATE import_rows SET status = 'skipped' WHERE counted = 0");
        assert_eq!(home.undo_deletion(deleted).unwrap_err(), "import_undo_conflict");
        undo_import(&home.db, 1).unwrap();
        assert_eq!((home.balances(), home.number("SELECT COUNT(*) FROM import_rows"), cards.count(&files)), (before, 0, 2));
    }
}

fn stop_importing(home: &Household, account: i64, number: &str, by_archiving: bool) {
    if by_archiving {
        home.run(&format!("UPDATE accounts SET archived_at = '2030-02-01' WHERE id = {account}"));
    } else {
        home.run(&format!("UPDATE bank_accounts SET account_id = NULL WHERE number = '{number}'"));
    }
}

fn row_of(view: &ImportView, id: usize) -> &RowView {
    view.review.as_ref().unwrap().rows.iter().find(|row| row.id == id).unwrap()
}

fn overlap_of(view: &ImportView, id: usize) -> &Overlap {
    row_of(view, id).matching.overlap.as_ref().unwrap()
}

#[test]
fn rows_that_share_only_an_account_that_is_not_imported_are_asked_about_too() {
    let files = [card_file(&[ALIOR_FIRST, ALIOR_SECOND], &["A"]), card_file(&[ALIOR_SECOND, ALIOR_THIRD], &["A"])];
    for (by_archiving, both_skipped) in [(false, false), (false, true), (true, false), (true, true)] {
        for order in orders(2) {
            let cards = Cards::new("shared-not-imported");
            let home = &cards.home;
            stop_importing(home, cards.accounts[1], ALIOR_SECOND, by_archiving);
            let view = cards.open(&in_order(&files, &order), &[0, 2]);
            let rows = &view.review.as_ref().unwrap().rows;
            let asked = rows.iter().find(|row| row.matching.is_undecided()).unwrap().id;
            let first = rows.iter().find(|row| row.id != asked).unwrap().id;
            assert_eq!((rows.len(), &overlap_of(&view, asked).rows), (2, &vec![possible(first, false)]));
            let decisions = [first, asked].map(|id| if both_skipped { skip(id) } else { category(id, home.food) });
            let before = home.everything();
            let undecided = || home.decide(view.token, &decisions).unwrap_err() == format!("import_row|{asked}|import_overlap_undecided");
            assert!(undecided());
            let same = Some(OverlapAnswer::SameTransaction { row_id: first });
            assert_eq!(answer_overlap(&home.db, view.token, asked, same, TODAY).unwrap_err(), "import_choice_invalid");
            assert!(undecided() && home.everything() == before);
            let answered = answer_overlap(&home.db, view.token, asked, Some(OverlapAnswer::AddAsNew), TODAY).unwrap();
            assert_eq!(overlap_of(&answered, asked).answer, Some(OverlapAnswer::AddAsNew));
            let saved = home.decide(view.token, &decisions).unwrap();
            assert_eq!((saved.expenses, saved.skipped), if both_skipped { (0, 2) } else { (2, 0) });
            assert_eq!((home.number("SELECT SUM(counted) FROM import_rows"), cards.count(&files)), (2, 0));
        }
    }
}

#[test]
fn only_a_row_that_shares_an_imported_account_can_be_the_same() {
    let files = [
        card_file(&[ALIOR_FIRST, ALIOR_SECOND], &["A"]),
        card_file(&[ALIOR_FIRST, ALIOR_THIRD], &["A"]),
        card_file(&[ALIOR_SECOND, ALIOR_THIRD], &["A"]),
    ];
    let mut checked = 0;
    for by_archiving in [false, true] {
        for stopped in 0..3 {
            for order in orders(3) {
                let cards = Cards::new("one-of-two");
                let home = &cards.home;
                stop_importing(home, cards.accounts[stopped], NUMBERS[stopped], by_archiving);
                let view = cards.open(&in_order(&files, &order), &[0, 1, 2]);
                let rows = &view.review.as_ref().unwrap().rows;
                let two_rows = |row: &&RowView| row.matching.overlap.as_ref().is_some_and(|overlap| overlap.rows.len() == 2);
                let asked = rows.iter().find(two_rows).unwrap().id;
                let (allowed, refused): (Vec<PossibleRow>, Vec<PossibleRow>) = overlap_of(&view, asked).rows.iter().partition(|row| row.can_be_same);
                if refused.is_empty() {
                    continue;
                }
                assert_eq!((allowed.len(), refused.len()), (1, 1));
                let answer = |row_id: usize| answer_overlap(&home.db, view.token, asked, Some(OverlapAnswer::SameTransaction { row_id }), TODAY);
                assert_eq!(answer(refused[0].row_id).unwrap_err(), "import_choice_invalid");
                let answered = answer(allowed[0].row_id).unwrap();
                assert_eq!(row_of(&answered, allowed[0].row_id).account_choices.len(), 1);
                cards.add_all(&cards.answer_all(answered, false));
                assert_eq!((home.number("SELECT SUM(counted) FROM import_rows"), home.number("SELECT COUNT(*) FROM import_rows")), (2, 3));
                assert_eq!(cards.count(&files), 0);
                checked += 1;
            }
        }
    }
    assert_eq!(checked, 24);
}

#[test]
fn a_lost_same_transaction_answer_is_asked_again_and_never_comes_back() {
    let files = [card_file(&[ALIOR_FIRST, ALIOR_SECOND], &["A"]), card_file(&[ALIOR_SECOND, ALIOR_THIRD], &["A"])];
    for by_archiving in [false, true] {
        for order in orders(2) {
            let cards = Cards::new("lost-answer");
            let home = &cards.home;
            let view = cards.open(&in_order(&files, &order), &[0, 2]);
            let rows = &view.review.as_ref().unwrap().rows;
            let asked = rows.iter().find(|row| row.matching.is_undecided()).unwrap().id;
            let first = rows.iter().find(|row| row.id != asked).unwrap().id;
            let answer = |answer: OverlapAnswer| answer_overlap(&home.db, view.token, asked, Some(answer), TODAY).unwrap();
            let same = || OverlapAnswer::SameTransaction { row_id: first };
            let undecided = |error: String| error == format!("import_row|{asked}|import_overlap_undecided");
            answer(same());
            change_row_account(&home.db, view.token, first, cards.accounts[1], TODAY).unwrap();
            let before = home.everything();

            for last_step in ["nothing", "add_as_new"] {
                stop_importing(home, cards.accounts[1], ALIOR_SECOND, by_archiving);
                let refused = home.decide(view.token, &[category(first, home.food)]).unwrap_err();
                assert!(["import_row_changed", "import_row_account_required"].iter().any(|code| refused.ends_with(code)), "{refused}");
                let changed = home.view(view.token).unwrap();
                assert_eq!(overlap_of(&changed, asked), &Overlap { rows: vec![possible(first, false)], answer: None });
                assert!(changed.review.as_ref().unwrap().rows.iter().all(|row| row.account_choices.len() == 1));
                let own = row_of(&changed, first).account_choices[0];
                change_row_account(&home.db, view.token, first, own, TODAY).unwrap();
                let both = [category(first, home.food), category(asked, home.food)];
                assert!(undecided(home.decide(view.token, &both).unwrap_err()));
                if last_step == "add_as_new" {
                    assert_eq!(overlap_of(&answer(OverlapAnswer::AddAsNew), asked).answer, Some(OverlapAnswer::AddAsNew));
                }

                home.run("UPDATE accounts SET archived_at = NULL");
                home.run(&format!("UPDATE bank_accounts SET account_id = {} WHERE number = '{ALIOR_SECOND}'", cards.accounts[1]));
                let back = home.view(view.token).unwrap();
                assert_eq!(overlap_of(&back, asked), &Overlap { rows: vec![possible(first, true)], answer: None });
                assert!(undecided(home.decide(view.token, &both).unwrap_err()) && home.everything() == before);
                assert_eq!(overlap_of(&answer(same()), asked).same_row(), Some(first));
                change_row_account(&home.db, view.token, first, cards.accounts[1], TODAY).unwrap();
            }
            home.decide(view.token, &[category(first, home.food)]).unwrap();
            assert_eq!(home.number("SELECT COUNT(*) FROM transactions"), 1);
        }
    }
}

#[test]
fn a_lost_answer_is_asked_again_when_its_row_is_gone_or_its_list_has_changed() {
    let cards = Cards::new("lost-rows");
    let home = &cards.home;
    let files = [card_file(&[ALIOR_FIRST, ALIOR_SECOND], &["A"]), card_file(&[ALIOR_SECOND, ALIOR_THIRD], &["A"])];
    let view = cards.open(&files, &[0, 2]);
    let same = |id: usize, row_id: usize| answer_overlap(&home.db, view.token, id, Some(OverlapAnswer::SameTransaction { row_id }), TODAY).unwrap();
    let asked = view.review.as_ref().unwrap().rows.iter().find(|row| row.matching.is_undecided()).unwrap().id;
    let first = overlap_of(&view, asked).rows[0].row_id;
    same(asked, first);
    let other = [0, 2].into_iter().find(|index| row_of(&view, first).account_choices.contains(&cards.accounts[*index])).unwrap();
    for index in [1, other] {
        stop_importing(home, cards.accounts[index], NUMBERS[index], true);
    }
    let gone = home.view(view.token).unwrap();
    assert_eq!((gone.review.as_ref().unwrap().rows.len(), overlap_of(&gone, asked)), (1, &Overlap { rows: vec![possible(first, false)], answer: None }));
    assert!(home.decide(view.token, &[category(asked, home.food)]).unwrap_err().ends_with("|import_overlap_undecided"));
    answer_overlap(&home.db, view.token, asked, Some(OverlapAnswer::AddAsNew), TODAY).unwrap();
    home.decide(view.token, &[category(asked, home.food)]).unwrap();

    let cards = Cards::new("narrowed-answer");
    let home = &cards.home;
    let files = [&[0, 1], &[0, 2], &[1, 2]].map(|numbers: &[usize; 2]| card_file(&numbers.map(|index| NUMBERS[index]), &["A"]));
    let view = cards.open(&files, &[0, 1, 2]);
    let answer = |id: usize, answer: OverlapAnswer| answer_overlap(&home.db, view.token, id, Some(answer), TODAY).unwrap();
    let undecided = || view.review.as_ref().unwrap().rows.iter().filter(|row| row.matching.is_undecided());
    let last = undecided().find(|row| overlap_of(&view, row.id).rows.len() == 2).unwrap().id;
    let middle = undecided().find(|row| row.id != last).unwrap().id;
    let first = overlap_of(&view, middle).rows[0].row_id;
    let same = || OverlapAnswer::SameTransaction { row_id: first };
    assert_eq!(overlap_of(&answer(last, same()), last).same_row(), Some(first));
    let narrowed = answer(middle, same());
    assert_eq!(overlap_of(&narrowed, middle).same_row(), Some(first));
    assert_eq!(overlap_of(&narrowed, last), &Overlap { rows: vec![possible(first, false)], answer: None });
    assert_eq!(row_of(&narrowed, first).account_choices.len(), 1);
    let widened = answer(middle, OverlapAnswer::AddAsNew);
    assert!(overlap_of(&widened, last).answer.is_none() && overlap_of(&widened, last).allows_same(first));
}

#[test]
fn the_shared_row_follows_every_decision_of_the_same_payment() {
    let files = [card_file(&[ALIOR_FIRST, ALIOR_SECOND], &["A"]), card_file(&[ALIOR_SECOND, ALIOR_THIRD], &["A"])];
    for decision in ["skip", "transfer", "same"] {
        let cards = Cards::new(&format!("shared-{decision}"));
        let home = &cards.home;
        let manual = (decision == "same").then(|| home.purchase(cards.accounts[1], "2030-02-11", &[1000]).0);
        let view = cards.answer_all(cards.open(&files, &[1]), true);
        let rows = &view.review.as_ref().unwrap().rows;
        let first = rows.iter().find(|row| row.matching.same_row().is_none()).unwrap();
        let decision = match decision {
            "skip" => skip(first.id),
            "transfer" => transfer(first.id, home.cash, None),
            _ => json!({ "row_id": first.id, "decision": "same_transaction", "transaction_id": manual }),
        };
        home.decide(view.token, &[decision]).unwrap();
        let stored = home.texts("SELECT concat_ws(' ', status, COALESCE(transaction_id, '-'), account_number) FROM import_rows ORDER BY id");
        assert_eq!(stored[0], stored[1]);
        assert_eq!((home.number("SELECT SUM(counted) FROM import_rows"), home.number("SELECT COUNT(*) FROM transactions") <= 1), (1, true));
        assert_eq!(cards.count(&files), 0);
    }
}

#[test]
fn only_the_possible_numbers_of_card_rows_decide_which_file_comes_first() {
    let own = |number: &str| alior_row("12-02-2030", "-7,00", number, "");
    let small = alior(ALIOR_FIRST, &(card("A") + &own(ALIOR_SECOND) + &own(ALIOR_THIRD)));
    let files = [small, card_file(&NUMBERS[..2], &["A"])];
    for order in orders(2) {
        let cards = Cards::new("file-order");
        let view = cards.open(&in_order(&files, &order), &[1]);
        let rows = &view.review.as_ref().unwrap().rows;
        let found: Vec<_> = rows.iter().filter(|row| row.amount == -1000).map(|row| (row.account_id, row.matching.overlap.is_none())).collect();
        assert_eq!((rows.len(), found), (3, vec![(Some(cards.accounts[0]), true)]));
        cards.add_all(&view);
        assert_eq!(cards.count(&files), 0);
    }
}

#[test]
fn a_restored_row_keeps_to_the_accounts_of_every_file_that_has_it() {
    let files = [card_file(&[ALIOR_FIRST, ALIOR_SECOND], &["A"]), card_file(&[ALIOR_SECOND, ALIOR_THIRD], &["A"])];
    for order in orders(2) {
        let cards = Cards::new("restore-partial");
        let home = &cards.home;
        let view = cards.open(&files[..1], &[1]);
        home.decide(view.token, &[skip(0)]).unwrap();
        let view = cards.open(&in_order(&files, &order), &[0, 2]);
        assert_eq!((view.review.as_ref().unwrap().rows.len(), view.review.as_ref().unwrap().hidden), (0, 1));
        let hidden = crate::bank_import::with_import(&home.db, view.token, |conn, import| import.hidden_rows(conn)).unwrap();
        let id = hidden[0].row.id;
        let restored = restore_row(&home.db, view.token, id, true, TODAY).unwrap().review.unwrap();
        assert_eq!((restored.rows[0].problem.as_ref(), restored.rows[0].account_choices.clone()), (Some(&RowProblem::AccountRequired), vec![cards.accounts[1]]));
        assert!(home.decide(view.token, &[category(id, home.food)]).unwrap_err().ends_with("|import_row_account_required"));
        change_row_account(&home.db, view.token, id, cards.accounts[1], TODAY).unwrap();
        home.decide(view.token, &[category(id, home.food)]).unwrap();
        assert_eq!((cards.stored(), cards.count(&files)), (vec![format!("{} 2 created 1 1", cards.accounts[1])], 0));
    }
}

#[test]
fn a_chosen_account_must_have_exactly_one_number_of_the_group() {
    let cards = Cards::new("unclear-number");
    let home = &cards.home;
    home.run(
        "PRAGMA foreign_keys = OFF;
         ALTER TABLE bank_accounts RENAME TO old_numbers;
         CREATE TABLE bank_accounts (number TEXT PRIMARY KEY NOT NULL, account_id INTEGER);
         INSERT INTO bank_accounts SELECT * FROM old_numbers;
         DROP TABLE old_numbers;
         PRAGMA foreign_keys = ON;",
    );
    let view = cards.open(&[card_file(&NUMBERS[..2], &["A"])], &[0]);
    home.run(&format!("UPDATE bank_accounts SET account_id = {} WHERE number = '{ALIOR_SECOND}'", cards.accounts[0]));
    let before = home.everything();
    assert_eq!(home.decide(view.token, &[category(0, home.food)]).unwrap_err(), "import_row|0|import_account_number_unclear");
    assert!(home.everything() == before);
    home.run(&format!("UPDATE bank_accounts SET account_id = {} WHERE number = '{ALIOR_SECOND}'", cards.accounts[1]));
    home.run(&format!("UPDATE bank_accounts SET account_id = NULL WHERE number = '{ALIOR_FIRST}'"));
    assert!(home.decide(view.token, &[category(0, home.food)]).is_err());
    assert_eq!(home.number("SELECT COUNT(*) FROM import_rows"), 0);
}

#[test]
fn account_numbers_never_reach_the_review_or_the_bank_data() {
    let cards = Cards::new("private-number");
    let home = &cards.home;
    let text = card_file(&NUMBERS[..2], &["A", "B"]);
    let view = cards.open(std::slice::from_ref(&text), &[1]);
    home.decide(view.token, &[category(0, home.food), skip(1)]).unwrap();
    let view = cards.open(&[text], &[1]);
    let hidden = crate::bank_import::with_import(&home.db, view.token, |conn, import| import.hidden_rows(conn)).unwrap();
    let data = home.with(|conn| crate::bank_import::bank_data::read(conn, crate::bank_import::bank_data::Source::Transaction, 1)).unwrap();
    let view = cards.open(&[alior(ALIOR_SECOND, &card("C"))], &[1]);
    let batches = home.with(|conn| crate::bank_import::batches::list(conn)).unwrap();
    assert_eq!((hidden.len(), data.len(), view.review.as_ref().unwrap().rows[0].matching.matches.len()), (1, 1, 1));
    let shown = format!("{}{}{}{}", json!(view), json!(hidden), json!(data), json!(batches));
    let compact: String = shown.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    assert!(NUMBERS.iter().all(|number| !compact.contains(number)) && !shown.contains("account_number"));
    assert_eq!(home.texts("SELECT DISTINCT account_number FROM import_rows"), [ALIOR_SECOND]);
}

#[test]
fn random_files_never_lose_or_repeat_a_row_in_any_order() {
    let cards = Cards::new("random");
    let home = &cards.home;
    let mut random = Random(2030);
    for round in 0..14 {
        let title = format!("Round {round}");
        let mut imported = 0;
        for _ in 0..2 {
            let count = 1 + random.below(3);
            let files: Vec<String> = (0..count)
                .map(|_| {
                    let chosen = 1 + random.below(7);
                    let numbers: Vec<&str> = (0..3).filter(|index| chosen >> index & 1 == 1).map(|index| NUMBERS[index]).collect();
                    card_file(&numbers, &vec![title.as_str(); random.below(3)])
                })
                .collect();
            let preferred = [random.below(3), random.below(3)];
            let views: Vec<_> = orders(count).iter().map(|order| shown_lines(&cards.open(&in_order(&files, order), &preferred))).collect();
            assert!(views.iter().all(|lines| *lines == views[0]), "{round}: {files:?}");
            let same = random.below(2) == 1;
            let ready = cards.answer_all(cards.open(&files, &preferred), same);
            imported += cards.add_all(&ready);
            for order in orders(count) {
                let review = cards.open(&in_order(&files, &order), &[]).review.unwrap();
                assert_eq!((review.rows.len(), review.hidden), (0, 0), "{round}: {files:?}");
            }
        }
        let counted = format!("SELECT COUNT(*) FROM import_rows WHERE counted = 1 AND title = '{title}'");
        assert_eq!(home.number(&counted), imported as i64);
    }
    let repeated = "SELECT COUNT(*) FROM (SELECT 1 FROM import_rows WHERE counted = 1 AND transaction_id IS NOT NULL GROUP BY transaction_id HAVING COUNT(*) > 1)";
    assert_eq!(home.number(repeated), 0);
    assert_eq!(home.number("SELECT COUNT(*) FROM transactions"), home.number("SELECT SUM(counted) FROM import_rows"));
}

#[test]
fn random_numbered_files_add_the_largest_count_minus_what_is_stored() {
    let home = Household::new("random-numbered");
    let mut random = Random(41);
    for round in 0..14 {
        let mut stored = [0usize; 2];
        for _ in 0..2 {
            let counts: Vec<[usize; 2]> = (0..1 + random.below(3)).map(|_| [random.below(4), random.below(4)]).collect();
            let file = |counts: &[usize; 2]| {
                let rows: String = (0..2).map(|key| main_line("11", "-1,00", &format!("Round {round} {key}")).repeat(counts[key])).collect();
                pekao(&rows)
            };
            let files: Vec<String> = counts.iter().map(file).collect();
            let expected: Vec<usize> = (0..2).map(|key| counts.iter().map(|count| count[key]).max().unwrap().saturating_sub(stored[key])).collect();
            for order in orders(files.len()) {
                let rows = home.start(Bank::Pekao, &in_order(&files, &order)).review.unwrap().rows;
                let found: Vec<usize> = (0..2).map(|key| rows.iter().filter(|row| row.title.ends_with(&key.to_string())).count()).collect();
                assert_eq!(found, expected, "{counts:?}");
            }
            let view = home.start(Bank::Pekao, &files);
            let decisions: Vec<Value> = view.review.unwrap().rows.iter().map(|row| skip(row.id)).collect();
            home.decide(view.token, &decisions).unwrap();
            (0..2).for_each(|key| stored[key] += expected[key]);
            assert_eq!(home.start(Bank::Pekao, &files).review.unwrap().rows.len(), 0);
        }
    }
}
