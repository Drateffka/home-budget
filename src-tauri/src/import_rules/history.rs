use super::{Rules, Targets};
use crate::bank_import::similar::{fragment, matched_text, suggested_fragment};
use crate::commands::{Res, err};
use rusqlite::Connection;
use serde::Serialize;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, HashMap};

const MIN_LINES: usize = 3;
const MIN_SHARE_PERCENT: usize = 80;

#[derive(Serialize, Debug, PartialEq)]
pub struct Proposal {
    pub pattern: String,
    pub account_id: Option<i64>,
    pub account_name: Option<String>,
    pub category_id: i64,
    pub category_name: String,
    pub asset_id: Option<i64>,
    pub asset_name: Option<String>,
    pub lines: usize,
    pub different: usize,
    pub has_other_kind: bool,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct Suggestions {
    pub proposals: Vec<Proposal>,
    pub unclear_kinds: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Target {
    account_id: i64,
    is_expense: bool,
    category_id: i64,
    asset_id: Option<i64>,
}

struct Line {
    pattern: String,
    text: String,
    target: Target,
}

#[derive(Default)]
struct BankTexts(Vec<(String, Option<String>)>);

impl BankTexts {
    fn pattern_and_text(&self) -> Option<(String, String)> {
        let (text, pattern) = self.0.first()?;
        let pattern = pattern.as_ref().filter(|pattern| self.0.iter().all(|(text, _)| text.contains(pattern.as_str())))?;
        Some((pattern.clone(), text.clone()))
    }
}

pub fn suggest(conn: &Connection) -> Res<Suggestions> {
    let rules = Rules::load(conn)?;
    let lines = read_lines(conn, &rules.targets)?;
    let mut groups: BTreeMap<&str, Vec<&Line>> = BTreeMap::new();
    let mut texts: HashMap<(&str, Target), usize> = HashMap::new();
    for line in &lines {
        groups.entry(&line.pattern).or_default().push(line);
        *texts.entry((&line.text, line.target)).or_default() += 1;
    }
    let mut found = Suggestions { proposals: Vec::new(), unclear_kinds: 0 };
    for (pattern, lines) in groups.into_iter().filter(|(_, lines)| lines.len() >= MIN_LINES) {
        let Some(proposals) = proposals(&rules, pattern, &lines) else { continue };
        let has_clear_kind = || [true, false].into_iter().any(|is_expense| clear_category(&of_kind(&lines, is_expense)).is_some());
        if proposals.is_empty() && has_kind(&lines, true) && has_kind(&lines, false) && has_clear_kind() {
            found.unclear_kinds += 1;
        }
        found.proposals.extend(proposals);
    }
    for proposal in &mut found.proposals {
        let is_expense = rules.targets.kind(proposal.category_id) == Some("expense");
        let is_different = |text: &str, target: &Target| {
            target.is_expense == is_expense
                && (target.category_id, target.asset_id) != (proposal.category_id, proposal.asset_id)
                && proposal.account_id.is_none_or(|id| id == target.account_id)
                && text.contains(&proposal.pattern)
        };
        proposal.different = texts.iter().filter(|((text, target), _)| is_different(text, target)).map(|(_, lines)| lines).sum();
    }
    found.proposals.sort_by(|a, b| (Reverse(a.lines), &a.pattern, a.account_id).cmp(&(Reverse(b.lines), &b.pattern, b.account_id)));
    Ok(found)
}

fn read_bank_texts(conn: &Connection) -> Res<HashMap<i64, BankTexts>> {
    let mut stmt = conn
        .prepare(
            "SELECT t.id, r.counterparty, r.title, r.account_id = t.account_id AND (r.amount < 0) = (t.kind = 'expense')
             FROM import_rows r JOIN transactions t ON t.id = r.transaction_id WHERE t.kind IN ('income', 'expense') ORDER BY r.id",
        )
        .map_err(err)?;
    let rows = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, bool>(3)?)))
        .map_err(err)?;
    let mut texts: HashMap<i64, BankTexts> = HashMap::new();
    for row in rows {
        let (id, counterparty, title, is_its_row) = row.map_err(err)?;
        let found = texts.entry(id).or_default();
        if is_its_row {
            found.0.push((matched_text(&counterparty, &title), suggested_fragment(&counterparty, &title)));
        }
    }
    Ok(texts)
}

fn read_lines(conn: &Connection, targets: &Targets) -> Res<Vec<Line>> {
    let bank_texts = read_bank_texts(conn)?;
    let mut stmt = conn
        .prepare(
            "SELECT t.id, t.description, t.account_id, t.kind, l.category_id, l.asset_id
             FROM transaction_lines l JOIN transactions t ON t.id = l.transaction_id
             WHERE t.kind IN ('income', 'expense') AND l.to_account_id IS NULL AND l.category_id IS NOT NULL ORDER BY l.id",
        )
        .map_err(err)?;
    let rows = stmt
        .query_map([], |r| {
            let target = Target {
                account_id: r.get(2)?,
                is_expense: r.get::<_, String>(3)? == "expense",
                category_id: r.get(4)?,
                asset_id: r.get(5)?,
            };
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, target))
        })
        .map_err(err)?;
    let mut lines = Vec::new();
    for row in rows {
        let (id, description, target) = row.map_err(err)?;
        let found = match bank_texts.get(&id) {
            Some(texts) => texts.pattern_and_text(),
            None => fragment(&description).map(|pattern| (pattern.clone(), pattern)),
        };
        if let Some((pattern, text)) = found
            && targets.kind(target.category_id) == Some(if target.is_expense { "expense" } else { "income" })
        {
            lines.push(Line { pattern, text, target });
        }
    }
    Ok(lines)
}

fn proposals(rules: &Rules, pattern: &str, lines: &[&Line]) -> Option<Vec<Proposal>> {
    let mut covered = BTreeSet::new();
    for rule in rules.rules.iter().filter(|rule| rule.can_match()) {
        let mut its_lines = lines.iter().filter(|line| rule.account_id.is_none_or(|id| id == line.target.account_id)).peekable();
        if its_lines.peek().is_some() && its_lines.all(|line| line.text.contains(&rule.pattern)) {
            covered.insert(rule.account_id);
        }
    }
    if covered.contains(&None) {
        return None;
    }
    let mut by_account: BTreeMap<i64, Vec<&Line>> = BTreeMap::new();
    for line in lines {
        by_account.entry(line.target.account_id).or_default().push(line);
    }
    let main = |lines: &[&Line]| main_category(lines).map(|(category_id, _)| category_id);
    let has_one_category = by_account.values().all(|account_lines| main(account_lines) == main(lines));
    if covered.is_empty() && has_one_category {
        return Some(proposal(&rules.targets, pattern, None, lines).into_iter().collect());
    }
    let uncovered = by_account.into_iter().filter(|(id, _)| !covered.contains(&Some(*id)));
    Some(uncovered.filter_map(|(id, lines)| proposal(&rules.targets, pattern, Some(id), &lines)).collect())
}

fn proposal(targets: &Targets, pattern: &str, account_id: Option<i64>, lines: &[&Line]) -> Option<Proposal> {
    let category_id = clear_category(lines)?;
    let chosen: Vec<&Line> = lines.iter().copied().filter(|line| line.target.category_id == category_id).collect();
    let asset_id = chosen.first()?.target.asset_id;
    if chosen.iter().any(|line| line.target.asset_id != asset_id) || !targets.problems(account_id, category_id, asset_id).is_empty() {
        return None;
    }
    Some(Proposal {
        pattern: pattern.to_string(),
        account_id,
        account_name: targets.account_name(account_id),
        category_id,
        category_name: targets.category_name(category_id),
        asset_id,
        asset_name: targets.asset_name(asset_id),
        lines: chosen.len(),
        different: 0,
        has_other_kind: has_kind(lines, !chosen[0].target.is_expense),
    })
}

fn has_kind(lines: &[&Line], is_expense: bool) -> bool {
    lines.iter().any(|line| line.target.is_expense == is_expense)
}

fn of_kind<'a>(lines: &[&'a Line], is_expense: bool) -> Vec<&'a Line> {
    lines.iter().copied().filter(|line| line.target.is_expense == is_expense).collect()
}

fn main_category(lines: &[&Line]) -> Option<(i64, usize)> {
    let mut counts: BTreeMap<i64, usize> = BTreeMap::new();
    for line in lines {
        *counts.entry(line.target.category_id).or_default() += 1;
    }
    let (category_id, count) = counts.iter().max_by_key(|(_, count)| **count)?;
    let is_alone = counts.values().filter(|other| *other == count).count() == 1;
    is_alone.then_some((*category_id, *count))
}

fn clear_category(lines: &[&Line]) -> Option<i64> {
    let (category_id, count) = main_category(lines)?;
    (lines.len() >= MIN_LINES && count * 100 >= lines.len() * MIN_SHARE_PERCENT).then_some(category_id)
}
