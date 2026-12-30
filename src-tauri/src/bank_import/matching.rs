use super::app_sides::{self, Accounts, AppSide};
use super::conversions::{self, Expense};
use super::numbers::{is_ubs_card, masked_text};
use super::repeats::{self, Comparison, Original, Overlap, StoredKey, StoredRow};
use super::save::Choice;
use super::session::{Import, Link, Outcome};
use super::ubs;
use super::transfers::{BankSide, LinkedNumbers, OTHER_IMPORT_DAYS, PointsTo, SAME_IMPORT_DAYS, numbers_confirm};
use super::Bank;
use crate::commands::{Res, err};
use crate::dates;
use rusqlite::Connection;
use serde::Serialize;
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Serialize, Clone, Copy, Debug, Default, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum RowState {
    #[default]
    New,
    PossibleDuplicate,
    PossiblePair,
    Paired,
    Linked,
}

#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Notice {
    OtherSideBeforeOpening,
    TransferBeforeOpening,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Match {
    #[serde(flatten)]
    pub choice: Choice,
    pub kind: String,
    pub date: String,
    pub description: String,
    pub account_id: i64,
    pub account_name: String,
    pub other_account_id: Option<i64>,
    pub other_account_name: Option<String>,
    pub amount: i64,
    pub currency: String,
    pub difference: i64,
    pub has_bank_data: bool,
    pub automatic: bool,
    pub blocked: Option<&'static str>,
    #[serde(skip)]
    pub template: Option<String>,
    #[serde(skip)]
    can_be_suggested: bool,
}

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct OpenRow {
    pub state: RowState,
    pub matches: Vec<Match>,
    pub pairs: Vec<usize>,
    pub suggestion: Option<Choice>,
    pub notice: Option<Notice>,
    pub closed_transfer_accounts: Vec<i64>,
    pub overlap: Option<Overlap>,
    pub rules_allowed: bool,
    #[serde(skip)]
    pub common_numbers: Option<Vec<usize>>,
    #[serde(skip)]
    points_to_own_account: bool,
    #[serde(skip)]
    transfer_to: Option<i64>,
    #[serde(skip)]
    may_belong_to: Vec<usize>,
    #[serde(skip)]
    pair_not_preselected: bool,
}

impl OpenRow {
    pub fn same_row(&self) -> Option<usize> {
        self.overlap.as_ref().and_then(Overlap::same_row)
    }

    pub fn is_undecided(&self) -> bool {
        self.overlap.as_ref().is_some_and(|overlap| overlap.answer.is_none())
    }

    fn only_match(&self) -> Option<&Match> {
        if let [only] = &self.matches[..] { Some(only).filter(|found| found.can_be_suggested) } else { None }
    }
}

#[derive(Clone, PartialEq)]
pub enum RowStatus {
    Repeated(Option<StoredRow>),
    Open { restores: Option<StoredRow>, row: OpenRow },
}

impl RowStatus {
    pub fn open(&self) -> Option<&OpenRow> {
        if let RowStatus::Open { row, .. } = self { Some(row) } else { None }
    }

    pub fn restores(&self) -> Option<&StoredRow> {
        if let RowStatus::Open { restores, .. } = self { restores.as_ref() } else { None }
    }
}

type Rows = BTreeMap<usize, OpenRow>;

pub fn find(import: &Import, conn: &Connection, links: &[Link], today: &str) -> Res<Vec<RowStatus>> {
    let keys: HashSet<&str> = (0..import.row_count()).map(|id| import.row_key(id)).collect();
    let keys: Vec<&str> = keys.into_iter().collect();
    let stored = repeats::load_stored(conn, import.numbers(), &keys)?;
    let comparison = compare(import, links, &stored);
    let mut statuses = statuses(import, &stored, &comparison);
    if import.bank() == Bank::Ubs {
        repeat_split_orders(conn, import, &mut statuses)?;
    }
    let kept: HashSet<i64> = comparison
        .repeated
        .values()
        .filter_map(|original| if let Original::Stored(index) = original { Some(stored[*index].id) } else { None })
        .collect();
    let found = find_matches(import, conn, links, today, &statuses, &kept)?;
    for (id, status) in statuses.iter_mut().enumerate() {
        if let (RowStatus::Open { row, .. }, Some(found)) = (status, found.get(&id)) {
            *row = OpenRow { overlap: row.overlap.take(), common_numbers: row.common_numbers.take(), ..found.clone() };
            if row.is_undecided() {
                (row.state, row.suggestion, row.rules_allowed) = (RowState::PossibleDuplicate, None, false);
            }
        }
    }
    Ok(statuses)
}

fn repeat_split_orders(conn: &Connection, import: &Import, statuses: &mut [RowStatus]) -> Res<()> {
    let orders: Vec<(usize, &str, String)> = (0..import.row_count())
        .filter_map(|id| Some((id, import.bank_row(id).own_number.as_deref()?, ubs::order_number(import.row_key(id))?)))
        .collect();
    if orders.is_empty() {
        return Ok(());
    }
    let mut in_file: HashMap<(&str, &str, usize), usize> = HashMap::new();
    for (id, number, order) in &orders {
        *in_file.entry((number, order.as_str(), import.row_file(*id))).or_default() += 1;
    }
    let mut in_import: HashMap<(&str, &str), usize> = HashMap::new();
    for ((number, order, _), count) in &in_file {
        let most = in_import.entry((number, order)).or_default();
        *most = (*most).max(*count);
    }
    let stored = ubs::stored_orders(conn, import.numbers())?;
    for (id, number, order) in &orders {
        let stored_rows = stored.get(&(number.to_string(), order.clone())).copied().unwrap_or(0);
        let is_order = stored_rows > 1 || in_import[&(*number, order.as_str())] > 1;
        if stored_rows > 0 && is_order && matches!(statuses[*id], RowStatus::Open { restores: None, .. }) {
            statuses[*id] = RowStatus::Repeated(None);
        }
    }
    let mut by_order: BTreeMap<(&str, &str), Vec<(usize, usize)>> = BTreeMap::new();
    for (id, number, order) in &orders {
        by_order.entry((number, order.as_str())).or_default().push((import.row_file(*id), *id));
    }
    let is_open = |status: &RowStatus| matches!(status, RowStatus::Open { restores: None, .. });
    for rows in by_order.values_mut() {
        rows.sort_unstable();
        let Some(&(kept_file, _)) = rows.iter().find(|(_, id)| is_open(&statuses[*id])) else { continue };
        let from_other_files: Vec<usize> = rows.iter().filter(|(file, id)| *file != kept_file && is_open(&statuses[*id])).map(|(_, id)| *id).collect();
        for id in from_other_files {
            statuses[id] = RowStatus::Repeated(None);
        }
    }
    Ok(())
}

fn compare(import: &Import, links: &[Link], stored: &[StoredRow]) -> Comparison {
    let number_ids: HashMap<&str, usize> = import.numbers().iter().enumerate().map(|(id, number)| (number.as_str(), id)).collect();
    let stored: Vec<StoredKey> = stored.iter().map(|row| StoredKey { key: &row.key, number: number_ids[row.number.as_str()] }).collect();
    let can_be_imported = |numbers: &[usize]| numbers.iter().any(|id| matches!(links[*id], Link::Active(_)));
    repeats::compare(&import.compared_files(links), &stored, import.overlap_answers(), can_be_imported)
}

fn statuses(import: &Import, stored: &[StoredRow], comparison: &Comparison) -> Vec<RowStatus> {
    let status = |id: usize| match comparison.repeated.get(&id) {
        Some(Original::Stored(index)) => {
            let shown = stored[*index].restorable.is_some() && comparison.shown_for_stored.get(index) == Some(&id);
            let original = shown.then(|| stored[*index].clone());
            if original.is_some() && import.restored(id) == original.as_ref() {
                let common_numbers = comparison.stored_numbers.get(index).cloned();
                RowStatus::Open { restores: original, row: OpenRow { common_numbers, ..OpenRow::default() } }
            } else {
                RowStatus::Repeated(original)
            }
        }
        Some(Original::OtherFile) => RowStatus::Repeated(None),
        None => {
            let overlap = comparison.overlaps.get(&id).cloned();
            let common_numbers = comparison.common_numbers.get(&id).cloned();
            RowStatus::Open { restores: None, row: OpenRow { overlap, common_numbers, ..OpenRow::default() } }
        }
    };
    (0..import.row_count()).map(status).collect()
}

fn linked_numbers(conn: &Connection, import: &Import, links: &[Link]) -> Res<LinkedNumbers> {
    let mut linked: LinkedNumbers = conn
        .prepare("SELECT number, account_id FROM bank_accounts WHERE account_id IS NOT NULL")
        .and_then(|mut stmt| stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect())
        .map_err(err)?;
    for (number, link) in import.numbers().iter().zip(links) {
        if let Link::Active(account) = link {
            linked.entry(number.clone()).or_insert(account.id);
        }
    }
    Ok(linked)
}

fn find_matches(
    import: &Import,
    conn: &Connection,
    links: &[Link],
    today: &str,
    statuses: &[RowStatus],
    kept: &HashSet<i64>,
) -> Res<Rows> {
    let linked = linked_numbers(conn, import, links)?;
    let mut sides = Vec::new();
    let mut too_old = Vec::new();
    for (id, status) in statuses.iter().enumerate() {
        if status.open().is_none_or(|open| open.same_row().is_some()) {
            continue;
        }
        let row = import.bank_row(id);
        match import.placed(id, links, statuses) {
            Outcome::Review(Some(account)) if account.currency == row.currency => sides.push(BankSide::new(id, import.bank(), row, account, &linked)),
            Outcome::BeforeOpening(account) if account.currency == row.currency => {
                too_old.push(BankSide::new(id, import.bank(), row, account, &linked));
            }
            _ => {}
        }
    }
    let (Some(first), Some(last)) = (sides.iter().map(|side| side.date).min(), sides.iter().map(|side| side.date).max()) else {
        return Ok(Rows::new());
    };
    let accounts = app_sides::load_accounts(conn)?;
    let (from, until) = (dates::add_days(first, -OTHER_IMPORT_DAYS), dates::add_days(last, OTHER_IMPORT_DAYS));
    let mut app_sides = app_sides::load(conn, &accounts, &from, &until, today)?;
    app_sides.retain(|side| !side.bank_rows.iter().any(|row| kept.contains(&row.id)));

    let cards: HashSet<i64> = linked.iter().filter(|(number, _)| is_ubs_card(number)).map(|(_, id)| *id).collect();
    let mut rows: Rows = sides.iter().map(|side| (side.id, OpenRow::default())).collect();
    add_transfers(&mut rows, &sides, &too_old, &accounts);
    add_card_payoffs(&mut rows, import, &sides, &cards);
    add_matches(&mut rows, import, &sides, &app_sides, &accounts, &linked, &cards);
    if sides.iter().any(|side| side.amount > 0 && cards.contains(&side.account.id)) {
        add_conversions(&mut rows, import, &sides, &conversions::load(conn, &cards, &from, &until)?, &accounts, &cards);
    }
    leave_unclear_transfers(&mut rows, &sides, &app_sides);
    suggest(&mut rows);
    Ok(rows)
}

fn add_transfers(rows: &mut Rows, sides: &[BankSide], too_old: &[BankSide], accounts: &Accounts) {
    let mut by_account: HashMap<i64, Vec<&BankSide>> = HashMap::new();
    for side in sides.iter().chain(too_old) {
        by_account.entry(side.account.id).or_default().push(side);
    }
    let too_old: HashSet<usize> = too_old.iter().map(|side| side.id).collect();
    let possible = |side: &BankSide| match side.points_to {
        PointsTo::Account(account_id) => by_account.get(&account_id).map_or(&[][..], Vec::as_slice),
        _ => &[],
    };
    let mut joined = BTreeMap::new();
    for side in by_account.values().flatten() {
        for other in possible(side).iter().filter(|other| side.may_belong_together(other)) {
            let (outgoing, incoming) = if side.amount < 0 { (*side, *other) } else { (*other, *side) };
            joined.insert((outgoing.id, incoming.id), (outgoing, incoming));
        }
    }
    for (outgoing, incoming) in joined.into_values() {
        for (side, other) in [(outgoing, incoming), (incoming, outgoing)] {
            let Some(row) = rows.get_mut(&side.id) else { continue };
            if too_old.contains(&other.id) {
                if side.fits(other, OTHER_IMPORT_DAYS) {
                    row.notice = Some(Notice::OtherSideBeforeOpening);
                    if !row.closed_transfer_accounts.contains(&other.account.id) {
                        row.closed_transfer_accounts.push(other.account.id);
                    }
                }
            } else if !side.fits(other, SAME_IMPORT_DAYS) {
                row.may_belong_to.push(other.id);
            } else if outgoing.date < incoming.account.opening_date.as_str() {
                row.notice.get_or_insert(Notice::TransferBeforeOpening);
            } else {
                row.pairs.push(other.id);
            }
        }
    }
    for side in sides {
        let Some(row) = rows.get_mut(&side.id) else { continue };
        let PointsTo::Account(account_id) = side.points_to else { continue };
        row.points_to_own_account = true;
        let is_open = accounts.get(&account_id).is_some_and(|account| !account.archived && account.opening_date.as_str() <= side.date);
        row.transfer_to = (is_open && account_id != side.account.id).then_some(account_id);
    }
}

fn add_card_payoffs(rows: &mut Rows, import: &Import, sides: &[BankSide], cards: &HashSet<i64>) {
    for card in sides.iter().filter(|side| cards.contains(&side.account.id)) {
        let has_bank_category = !ubs::bank_category(import.bank_row(card.id)).is_empty();
        for other in sides.iter().filter(|other| !cards.contains(&other.account.id) && card.pays_off_card(other)) {
            let before_opening = other.date < card.account.opening_date.as_str();
            for (id, pair) in [(card.id, other.id), (other.id, card.id)] {
                let Some(row) = rows.get_mut(&id) else { continue };
                if before_opening {
                    row.notice.get_or_insert(Notice::TransferBeforeOpening);
                } else if !row.pairs.contains(&pair) {
                    row.pairs.push(pair);
                    row.pair_not_preselected |= has_bank_category;
                }
            }
        }
    }
}

struct Candidate<'a> {
    row_id: usize,
    side: usize,
    bank: &'a BankSide<'a>,
    automatic: bool,
}

fn add_matches(
    rows: &mut Rows,
    import: &Import,
    sides: &[BankSide],
    app_sides: &[AppSide],
    accounts: &Accounts,
    linked: &LinkedNumbers,
    cards: &HashSet<i64>,
) {
    let mut by_account: HashMap<i64, Vec<usize>> = HashMap::new();
    let mut by_amount: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for (index, app) in app_sides.iter().enumerate() {
        by_amount.entry((app.account_id, app.amount)).or_default().push(index);
        if app.free_transfer_numbers.is_some() {
            by_account.entry(app.account_id).or_default().push(index);
        }
    }
    let currency = |account_id: Option<i64>| account_id.and_then(|id| accounts.get(&id)).map(|account| account.currency.as_str());
    let is_confirmed = |bank: &BankSide, app: &AppSide| match (&app.free_transfer_numbers, app.other_account_id) {
        (Some(numbers), Some(other)) if (bank.day - app.day).abs() <= OTHER_IMPORT_DAYS => {
            let stored = PointsTo::together(numbers.iter().map(|number| PointsTo::new(number, linked)));
            numbers_confirm((bank.points_to, bank.account.id), (stored, other))
        }
        _ => false,
    };
    let mut candidates = Vec::new();
    for bank in sides {
        for side in by_amount.get(&(bank.account.id, bank.amount)).into_iter().flatten().copied() {
            let app = &app_sides[side];
            let automatic = is_confirmed(bank, app);
            let pays_off_card = app.other_account_id.is_some_and(|other| cards.contains(&other) || cards.contains(&app.account_id));
            let days = if pays_off_card { OTHER_IMPORT_DAYS } else { SAME_IMPORT_DAYS };
            if automatic || (bank.day - app.day).abs() <= days {
                candidates.push(Candidate { row_id: bank.id, side, bank, automatic });
            }
        }
    }
    let exact: Vec<&Candidate> = candidates.iter().filter(|candidate| candidate.automatic).collect();
    let exact_rows: HashSet<usize> = exact.iter().map(|candidate| candidate.row_id).collect();
    let exact_sides: HashSet<usize> = exact.iter().map(|candidate| candidate.side).collect();
    for bank in sides.iter().filter(|bank| !exact_rows.contains(&bank.id)) {
        for side in by_account.get(&bank.account.id).into_iter().flatten().copied().filter(|side| !exact_sides.contains(side)) {
            let app = &app_sides[side];
            let other_currency = currency(Some(app.account_id)) != currency(app.other_account_id);
            let other_amount = app.amount != bank.amount && app.amount.signum() == bank.amount.signum();
            if other_currency && other_amount && is_confirmed(bank, app) {
                candidates.push(Candidate { row_id: bank.id, side, bank, automatic: false });
            }
        }
    }
    let mut uses: HashMap<usize, usize> = HashMap::new();
    for candidate in &candidates {
        *uses.entry(candidate.side).or_default() += 1;
    }
    candidates.sort_by_key(|candidate| (candidate.row_id, candidate.side));
    for Candidate { row_id, side, bank, automatic } in candidates {
        let (app, Some(row)) = (&app_sides[side], rows.get_mut(&row_id)) else { continue };
        let blocked = blocked_occurrence(app, bank, row, accounts);
        let is_in_exported_period = |row: &app_sides::BankRowLink| import.covers(&row.account_number, &row.booking_date, &row.transaction_date);
        let name = |id: i64| accounts.get(&id).map(|account| account.name.clone());
        row.matches.push(Match {
            choice: app.choice.clone(),
            kind: app.kind.clone(),
            date: app.date.clone(),
            description: masked_text(&app.description),
            account_id: app.account_id,
            account_name: name(app.account_id).unwrap_or_default(),
            other_account_id: app.other_account_id,
            other_account_name: app.other_account_id.and_then(name),
            amount: app.amount,
            currency: bank.account.currency.clone(),
            difference: bank.amount - app.amount,
            has_bank_data: !app.bank_rows.is_empty(),
            automatic,
            blocked,
            template: app.template.clone(),
            can_be_suggested: blocked.is_none() && uses[&side] == 1 && app.bank_rows.iter().all(is_in_exported_period),
        });
    }
}

fn add_conversions(rows: &mut Rows, import: &Import, sides: &[BankSide], expenses: &[Expense], accounts: &Accounts, cards: &HashSet<i64>) {
    let fits = |card: &BankSide, expense: &Expense| {
        card.account.currency == expense.currency
            && card.amount == expense.amount
            && (card.day - expense.day).abs() <= OTHER_IMPORT_DAYS
            && card.account.opening_date.as_str() <= expense.date.as_str()
    };
    let found: Vec<(&BankSide, &Expense)> = sides
        .iter()
        .filter(|side| side.amount > 0 && cards.contains(&side.account.id))
        .flat_map(|card| expenses.iter().filter(move |expense| fits(card, expense)).map(move |expense| (card, expense)))
        .collect();
    let mut uses: HashMap<i64, usize> = HashMap::new();
    for (_, expense) in &found {
        *uses.entry(expense.id).or_default() += 1;
    }
    let name = |id: i64| accounts.get(&id).map(|account| account.name.clone()).unwrap_or_default();
    for (card, expense) in found {
        let Some(row) = rows.get_mut(&card.id) else { continue };
        let blocked = expense.linked.then_some(conversions::LINKED);
        let has_bank_category = !ubs::bank_category(import.bank_row(card.id)).is_empty();
        row.matches.push(Match {
            choice: Choice::ConvertExpense { transaction_id: expense.id },
            kind: "expense".into(),
            date: expense.date.clone(),
            description: masked_text(&expense.description),
            account_id: expense.account_id,
            account_name: name(expense.account_id),
            other_account_id: Some(card.account.id),
            other_account_name: Some(name(card.account.id)),
            amount: -expense.amount,
            currency: card.account.currency.clone(),
            difference: 0,
            has_bank_data: expense.has_bank_data,
            automatic: false,
            blocked,
            template: None,
            can_be_suggested: blocked.is_none() && uses[&expense.id] == 1 && !has_bank_category,
        });
    }
}

fn leave_unclear_transfers(rows: &mut Rows, sides: &[BankSide], app_sides: &[AppSide]) {
    let mut free: HashMap<(i64, i64), Vec<&AppSide>> = HashMap::new();
    for app in app_sides.iter().filter(|app| app.bank_rows.is_empty()) {
        if let Some(other) = app.other_account_id {
            free.entry((app.account_id, other)).or_default().push(app);
        }
    }
    for bank in sides {
        let Some(row) = rows.get_mut(&bank.id) else { continue };
        let may_be_the_same = |app: &&AppSide| app.amount.signum() == bank.amount.signum() && (bank.day - app.day).abs() <= OTHER_IMPORT_DAYS;
        row.transfer_to = row.transfer_to.filter(|other| !free.get(&(bank.account.id, *other)).into_iter().flatten().any(may_be_the_same));
    }
}

fn blocked_occurrence(app: &AppSide, bank: &BankSide, row: &OpenRow, accounts: &Accounts) -> Option<&'static str> {
    let other = app.other_account_id.filter(|_| app.template.is_some())?;
    match accounts.get(&other).filter(|account| !account.archived) {
        None => Some("import_account_unavailable"),
        Some(_) if row.closed_transfer_accounts.contains(&other) => Some("import_other_side_too_old"),
        Some(account) if bank.date < account.opening_date.as_str() => Some("import_transfer_before_opening"),
        Some(_) => None,
    }
}

fn suggest(rows: &mut Rows) {
    for rule in [suggest_link, suggest_pair, suggest_same, suggest_transfer] {
        let undecided = rows.iter().filter(|(_, row)| row.suggestion.is_none());
        let found: Vec<(usize, Choice)> = undecided.filter_map(|(id, row)| Some((*id, rule(rows, *id, row)?))).collect();
        for (id, choice) in found {
            rows.entry(id).and_modify(|row| row.suggestion = Some(choice));
        }
    }
    let states: Vec<(usize, RowState, bool)> = rows
        .iter()
        .map(|(id, row)| {
            let state = state(rows, row);
            let may_be_transfer = row.points_to_own_account || row.notice.is_some() || !row.pairs.is_empty() || !row.may_belong_to.is_empty();
            (*id, state, state == RowState::New && row.suggestion.is_none() && !may_be_transfer)
        })
        .collect();
    for (id, state, rules_allowed) in states {
        rows.entry(id).and_modify(|row| (row.state, row.rules_allowed) = (state, rules_allowed));
    }
}

fn open_pairs(rows: &Rows, row: &OpenRow) -> Vec<usize> {
    row.pairs.iter().copied().filter(|id| rows[id].suggestion.is_none()).collect()
}

fn suggest_link(_: &Rows, _: usize, row: &OpenRow) -> Option<Choice> {
    row.only_match().filter(|found| found.automatic).map(|found| found.choice.clone())
}

fn suggest_pair(rows: &Rows, id: usize, row: &OpenRow) -> Option<Choice> {
    let can_be_paired = |row: &OpenRow| row.matches.is_empty() && row.notice.is_none() && !row.pair_not_preselected;
    let [pair_row_id] = open_pairs(rows, row)[..] else { return None };
    let other = &rows[&pair_row_id];
    (can_be_paired(row) && can_be_paired(other) && open_pairs(rows, other) == [id]).then_some(Choice::Pair { pair_row_id })
}

fn suggest_same(rows: &Rows, id: usize, row: &OpenRow) -> Option<Choice> {
    let choice = &row.only_match()?.choice;
    let both_sides_fit = match open_pairs(rows, row)[..] {
        [] => true,
        [other] => open_pairs(rows, &rows[&other]) == [id] && rows[&other].only_match().is_some_and(|found| found.choice == *choice),
        _ => false,
    };
    both_sides_fit.then(|| choice.clone())
}

fn suggest_transfer(rows: &Rows, _: usize, row: &OpenRow) -> Option<Choice> {
    let is_alone = row.matches.is_empty() && row.notice.is_none() && open_pairs(rows, row).is_empty();
    let others_are_explained = row.may_belong_to.iter().all(|id| rows[id].suggestion.is_some());
    let other_account_id = row.transfer_to.filter(|_| is_alone && others_are_explained)?;
    Some(Choice::Transfer { other_account_id, other_amount: None })
}

fn state(rows: &Rows, row: &OpenRow) -> RowState {
    match &row.suggestion {
        Some(Choice::Pair { .. }) => RowState::Paired,
        Some(choice) if row.matches.iter().any(|found| found.automatic && found.choice == *choice) => RowState::Linked,
        _ if !row.matches.is_empty() => RowState::PossibleDuplicate,
        None if !open_pairs(rows, row).is_empty() => RowState::PossiblePair,
        _ => RowState::New,
    }
}
