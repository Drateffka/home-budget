use super::links::CONTENT;
use crate::commands::{Res, err};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Clone, PartialEq)]
pub struct StoredRow {
    pub id: i64,
    pub key: String,
    pub number: String,
    pub skipped: bool,
    pub restorable: Option<String>,
}

pub fn load_stored(conn: &Connection, numbers: &[String], keys: &[&str]) -> Res<Vec<StoredRow>> {
    let mut stmt = conn
        .prepare(&format!(
            "SELECT r.id, row_key, account_number, status = 'skipped', CASE WHEN transaction_id IS NULL AND refund_id IS NULL THEN {CONTENT} END
             FROM json_each(?1) n CROSS JOIN json_each(?2) k CROSS JOIN import_rows r ON r.account_number = n.value AND r.row_key = k.value
             WHERE r.counted = 1"
        ))
        .map_err(err)?;
    let (numbers, keys) = (serde_json::to_string(numbers).map_err(err)?, serde_json::to_string(keys).map_err(err)?);
    let mut stored: Vec<StoredRow> = stmt
        .query_map(params![numbers, keys], |r| {
            Ok(StoredRow { id: r.get(0)?, key: r.get(1)?, number: r.get(2)?, skipped: r.get(3)?, restorable: r.get(4)? })
        })
        .and_then(|rows| rows.collect())
        .map_err(err)?;
    stored.sort_by_key(|row| (row.restorable.is_none(), row.id));
    Ok(stored)
}

#[derive(Clone, Debug)]
pub struct ComparedRow<'a> {
    pub id: usize,
    pub key: &'a str,
    pub numbers: Vec<usize>,
    pub too_old: bool,
}

#[derive(Clone, Debug)]
pub struct StoredKey<'a> {
    pub key: &'a str,
    pub number: usize,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "answer", rename_all = "snake_case")]
pub enum OverlapAnswer {
    SameTransaction { row_id: usize },
    AddAsNew,
}

#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
pub struct PossibleRow {
    pub row_id: usize,
    pub can_be_same: bool,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Overlap {
    pub rows: Vec<PossibleRow>,
    pub answer: Option<OverlapAnswer>,
}

impl Overlap {
    pub fn same_row(&self) -> Option<usize> {
        match self.answer {
            Some(OverlapAnswer::SameTransaction { row_id }) => Some(row_id),
            _ => None,
        }
    }

    pub fn allows_same(&self, row_id: usize) -> bool {
        self.rows.contains(&PossibleRow { row_id, can_be_same: true })
    }

    pub fn ask_again(&mut self) {
        if let Some(OverlapAnswer::SameTransaction { row_id }) = self.answer.take() {
            self.rows = vec![PossibleRow { row_id, can_be_same: false }];
        }
    }

    fn was_about(&self, row: &PossibleRow) -> bool {
        self.allows_same(row.row_id) || self.rows.contains(row)
    }
}

pub type Answers = HashMap<usize, Overlap>;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Original {
    Stored(usize),
    OtherFile,
}

#[derive(Default, Debug)]
pub struct Comparison {
    pub repeated: BTreeMap<usize, Original>,
    pub overlaps: BTreeMap<usize, Overlap>,
    pub common_numbers: HashMap<usize, Vec<usize>>,
    pub stored_numbers: HashMap<usize, Vec<usize>>,
    pub shown_for_stored: BTreeMap<usize, usize>,
}

struct Known {
    original: Original,
    row_id: Option<usize>,
    numbers: Vec<usize>,
}

fn is_within(inner: &[usize], outer: &[usize]) -> bool {
    inner.iter().all(|number| outer.contains(number))
}

fn common(first: &[usize], second: &[usize]) -> Vec<usize> {
    first.iter().copied().filter(|number| second.contains(number)).collect()
}

fn partly_overlap(first: &[usize], second: &[usize]) -> bool {
    !common(first, second).is_empty() && !is_within(first, second) && !is_within(second, first)
}

pub fn compare<'a>(
    files: &[Vec<ComparedRow<'a>>],
    stored: &[StoredKey<'a>],
    answers: &Answers,
    can_be_imported: impl Fn(&[usize]) -> bool,
) -> Comparison {
    let mut known_by_key: HashMap<&str, Vec<Known>> = HashMap::new();
    for (index, row) in stored.iter().enumerate() {
        let known = Known { original: Original::Stored(index), row_id: None, numbers: vec![row.number] };
        known_by_key.entry(row.key).or_default().push(known);
    }
    let mut found = Comparison::default();
    let mut too_old_for_stored = Vec::new();
    for file in files {
        let mut rows_by_key: BTreeMap<&str, Vec<&ComparedRow>> = BTreeMap::new();
        for row in file {
            rows_by_key.entry(row.key).or_default().push(row);
        }
        for (key, mut rows) in rows_by_key {
            rows.sort_by_key(|row| row.too_old);
            let known = known_by_key.entry(key).or_default();
            let importable = rows.iter().filter(|row| !row.too_old).count();
            let matched = maximum_matching(known.len(), importable, rows.len(), |k, r| is_within(&known[k].numbers, &rows[r].numbers));
            let mut new_rows = Vec::new();
            for (row, matched) in rows.into_iter().zip(matched) {
                let Some(original) = matched.map(|index| known[index].original) else {
                    if !row.too_old {
                        new_rows.push(row);
                    }
                    continue;
                };
                found.repeated.insert(row.id, original);
                if let Original::Stored(index) = original {
                    found.stored_numbers.entry(index).and_modify(|numbers| *numbers = common(numbers, &row.numbers)).or_insert_with(|| row.numbers.clone());
                    if row.too_old {
                        too_old_for_stored.push((index, row.id));
                    } else {
                        found.shown_for_stored.entry(index).or_insert(row.id);
                    }
                }
            }
            for row in accept(&new_rows, known, answers, &can_be_imported, &mut found) {
                known.push(Known { original: Original::OtherFile, row_id: Some(row.id), numbers: row.numbers.clone() });
            }
        }
    }
    for (index, row_id) in too_old_for_stored {
        found.shown_for_stored.entry(index).or_insert(row_id);
    }
    found
}

fn accept<'r, 'a>(
    rows: &[&'r ComparedRow<'a>],
    known: &mut [Known],
    answers: &Answers,
    can_be_imported: &impl Fn(&[usize]) -> bool,
    found: &mut Comparison,
) -> Vec<&'r ComparedRow<'a>> {
    let possible_row = |known: &Known, row: &ComparedRow| {
        let row_id = known.row_id.filter(|_| partly_overlap(&known.numbers, &row.numbers))?;
        Some(PossibleRow { row_id, can_be_same: can_be_imported(&common(&known.numbers, &row.numbers)) })
    };
    let options: Vec<Vec<PossibleRow>> =
        rows.iter().map(|row| known.iter().filter_map(|known| possible_row(known, row)).collect()).collect();
    let mut taken = HashSet::new();
    let same_rows: Vec<Option<usize>> = rows
        .iter()
        .zip(&options)
        .map(|(row, options)| {
            let same = answers.get(&row.id).and_then(Overlap::same_row);
            same.filter(|id| options.contains(&PossibleRow { row_id: *id, can_be_same: true }) && taken.insert(*id))
        })
        .collect();
    let mut accepted = Vec::new();
    for ((row, mut choices), same_row) in rows.iter().zip(options).zip(same_rows) {
        choices.retain(|choice| same_row == Some(choice.row_id) || !taken.contains(&choice.row_id));
        if let Some(row_id) = same_row {
            for known in known.iter_mut().filter(|known| known.row_id == Some(row_id)) {
                known.numbers = common(&known.numbers, &row.numbers);
                found.common_numbers.insert(row_id, known.numbers.clone());
            }
            found.overlaps.insert(row.id, Overlap { rows: choices, answer: Some(OverlapAnswer::SameTransaction { row_id }) });
            continue;
        }
        accepted.push(*row);
        let saved = answers.get(&row.id);
        if let Some(mut lost) = saved.filter(|saved| saved.answer != Some(OverlapAnswer::AddAsNew)).cloned() {
            lost.ask_again();
            lost.rows.retain(|old| choices.iter().all(|choice| choice.row_id != old.row_id));
            choices.extend(lost.rows.iter().map(|old| PossibleRow { can_be_same: false, ..*old }));
        }
        if !choices.is_empty() {
            let is_new = |saved: &&Overlap| saved.answer == Some(OverlapAnswer::AddAsNew) && choices.iter().all(|choice| saved.was_about(choice));
            let answer = saved.filter(is_new).map(|_| OverlapAnswer::AddAsNew);
            found.overlaps.insert(row.id, Overlap { rows: choices, answer });
        }
    }
    accepted
}

pub fn maximum_matching(known: usize, first_rows: usize, rows: usize, fits: impl Fn(usize, usize) -> bool) -> Vec<Option<usize>> {
    let mut matched: Vec<Option<usize>> = vec![None; rows];
    let mut used = vec![false; known];
    for limit in [first_rows, rows] {
        let mut free = matched[..limit].iter().filter(|row| row.is_none()).count();
        for index in 0..known {
            if free == 0 {
                break;
            }
            if !used[index] && find_place(index, &mut matched[..limit], &mut vec![false; limit], &fits) {
                used[index] = true;
                free -= 1;
            }
        }
    }
    matched
}

fn find_place(index: usize, matched: &mut [Option<usize>], visited: &mut [bool], fits: &impl Fn(usize, usize) -> bool) -> bool {
    if let Some(row) = (0..matched.len()).find(|row| matched[*row].is_none() && fits(index, *row)) {
        matched[row] = Some(index);
        return true;
    }
    for row in 0..matched.len() {
        if visited[row] || !fits(index, row) {
            continue;
        }
        visited[row] = true;
        if matched[row].is_some_and(|other| find_place(other, matched, visited, fits)) {
            matched[row] = Some(index);
            return true;
        }
    }
    false
}
