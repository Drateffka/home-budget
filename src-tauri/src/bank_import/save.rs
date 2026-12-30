use super::conversions;
use super::matching::{self, OpenRow, RowStatus};
use super::parsers::BankRow;
use super::session::{Account, AccountOption, Import, Link, Outcome, Shown, Summary, account_options};
use super::transfers::OTHER_IMPORT_DAYS;
use super::opening::{self, BankBalanceCheck, OpeningView};
use super::{Bank, ubs, with_import};
use crate::assets::valid_date;
use crate::commands::{Db, LineInput, Res, TransactionInput, err, line_ids, save_transaction_in};
use crate::{dates, db, recurring};
use crate::nbp::{self, RateRequest, RatesByDate};
use crate::refunds::{self, RefundInput, RefundPayoutInput};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};

const ROW_CHANGED: &str = "import_row_changed";
const INVALID_DECISION: &str = "import_decision_invalid";
const INVALID_PAIR: &str = "import_pair_invalid";
const MATCH_USED: &str = "import_match_used";

#[derive(Deserialize, Clone, Debug)]
pub struct RowDecision {
    pub row_id: usize,
    #[serde(default)]
    pub description: String,
    #[serde(flatten)]
    pub choice: Choice,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[serde(tag = "decision", rename_all = "snake_case")]
pub enum Choice {
    Category { category_id: i64, asset_id: Option<i64> },
    Transfer { other_account_id: i64, other_amount: Option<i64> },
    Pair { pair_row_id: usize },
    Refund { transaction_id: i64, line_id: i64 },
    RefundOfRow { purchase_row_id: usize },
    SameTransaction { transaction_id: i64 },
    SameRefund { refund_id: i64 },
    SameOccurrence { rule_id: i64, occurrence_date: String },
    ConvertExpense { transaction_id: i64 },
    Skip,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct SavedImport {
    pub batch_id: Option<i64>,
    pub expenses: usize,
    pub income: usize,
    pub transfers: usize,
    pub refunds: usize,
    pub linked: usize,
    pub skipped: usize,
    pub numbers_linked: usize,
    pub summary: Summary,
    pub balance_checks: Vec<BankBalanceCheck>,
}

enum Source {
    Category,
    Transfer,
    Pair,
    Occurrence { rule_id: i64, date: String },
}

enum Action {
    Create { input: TransactionInput, currency: String, source: Source },
    OtherSideOf { row_id: usize },
    SameRowAs { row_id: usize },
    LinkTransaction(i64),
    LinkRefund(i64),
    ConvertExpense(i64),
    Refund { transaction_id: i64, line_id: i64 },
    RefundOfRow { purchase_row_id: usize },
    Skip,
}

struct Step<'a> {
    row_id: usize,
    row: &'a BankRow,
    key: &'a str,
    account: Account,
    account_number: String,
    restores: Option<i64>,
    action: Action,
}

struct Plan<'a> {
    steps: Vec<Step<'a>>,
    summary: Summary,
    openings: Vec<OpeningView>,
    links: Vec<Link>,
}

#[derive(Clone, Copy)]
enum Stored {
    Created(i64),
    LinkedTransaction(i64),
    LinkedRefund(i64),
    Refunded(i64),
    Skipped,
}

struct Review<'a> {
    conn: &'a Connection,
    import: &'a Import,
    links: Vec<Link>,
    accounts: Vec<AccountOption>,
    statuses: Vec<RowStatus>,
    chosen: HashMap<usize, &'a RowDecision>,
    paired: HashMap<usize, usize>,
}

struct MissingRate {
    row_id: usize,
    dates: BTreeSet<String>,
    covered: bool,
}

type MissingRates = BTreeMap<String, MissingRate>;
type FetchedRates = BTreeMap<String, RatesByDate>;

fn row_error(row_id: usize, error: impl std::fmt::Display) -> String {
    format!("import_row|{row_id}|{error}")
}

impl MissingRate {
    fn error(&self, currency: &str) -> String {
        row_error(self.row_id, format!("import_missing_rate|{currency}"))
    }
}

pub fn save_import(
    db: &Db,
    token: u64,
    decisions: &[RowDecision],
    today: &str,
    fetch: impl Fn(&RateRequest) -> Option<String>,
) -> Res<SavedImport> {
    if !valid_date(today) {
        return Err("invalid_date".into());
    }
    let (missing, shown) = with_import(db, token, |conn, import| Ok((rates_to_fetch(conn, import, decisions, today)?, import.shown().clone())))?;
    let fetched = fetch_missing(&missing, today, fetch)?;
    save_once(db, token, &shown, |conn, import| save_in_one_transaction(conn, import, decisions, today, &fetched))
}

fn save_once(db: &Db, token: u64, shown: &Shown, save: impl FnOnce(&mut Connection, &Import) -> Res<SavedImport>) -> Res<SavedImport> {
    let mut active = db.active.lock().map_err(err)?;
    let active = active.as_mut().ok_or("no_profile")?;
    let mut sessions = db.import.lock().map_err(err)?;
    let import = sessions.get(&active.id, token)?;
    if import.shown() != shown {
        return Err(ROW_CHANGED.into());
    }
    let saved = save(&mut active.conn, import)?;
    if saved.batch_id.is_some() {
        sessions.clear();
    }
    Ok(saved)
}

fn rates_to_fetch(conn: &Connection, import: &Import, decisions: &[RowDecision], today: &str) -> Res<MissingRates> {
    let mut missing = missing_rates(conn, &plan(conn, import, decisions, today)?.steps)?;
    for (currency, rate) in &missing {
        if !rate.covered && !nbp::may_fetch(conn, currency)? {
            return Err(rate.error(currency));
        }
    }
    let mut fetchable = MissingRates::new();
    while let Some((currency, rate)) = missing.pop_first() {
        if nbp::may_fetch(conn, &currency)? {
            fetchable.insert(currency, rate);
        }
    }
    Ok(fetchable)
}

fn fetch_missing(missing: &MissingRates, today: &str, fetch: impl Fn(&RateRequest) -> Option<String>) -> Res<FetchedRates> {
    let mut fetched = FetchedRates::new();
    for (currency, rate) in missing {
        match nbp::fetch_rates(currency, &rate.dates, today, &fetch) {
            Some(rates) => {
                fetched.insert(currency.clone(), rates);
            }
            None if rate.covered => {}
            None => return Err(rate.error(currency)),
        }
    }
    Ok(fetched)
}

fn save_in_one_transaction(
    conn: &mut Connection,
    import: &Import,
    decisions: &[RowDecision],
    today: &str,
    fetched: &FetchedRates,
) -> Res<SavedImport> {
    let tx = conn.transaction().map_err(err)?;
    let Plan { steps, summary, openings, links } = plan(&tx, import, decisions, today)?;
    save_missing_rates(&tx, &missing_rates(&tx, &steps)?, fetched)?;
    let numbers_linked = import.save_links(&tx)?;
    let mut saved = SavedImport {
        batch_id: None,
        expenses: 0,
        income: 0,
        transfers: 0,
        refunds: 0,
        linked: 0,
        skipped: 0,
        numbers_linked,
        summary,
        balance_checks: Vec::new(),
    };
    let sets_opening = openings.iter().any(|opening| opening.chosen_date().is_some());
    if steps.is_empty() && !sets_opening {
        tx.commit().map_err(err)?;
        return Ok(saved);
    }
    let batch_id = insert_batch(&tx, import)?;
    opening::apply(&tx, batch_id, &openings)?;
    let stored = run_steps(&tx, &steps, batch_id, today)?;
    for (step, stored) in steps.iter().zip(&stored) {
        store_row(&tx, batch_id, import.bank().code(), step, stored).map_err(|error| row_error(step.row_id, error))?;
        match &step.action {
            Action::Create { input, .. } if input.kind == "expense" => saved.expenses += 1,
            Action::Create { input, .. } if input.kind == "income" => saved.income += 1,
            Action::Create { .. } => saved.transfers += 1,
            Action::Refund { .. } | Action::RefundOfRow { .. } => saved.refunds += 1,
            Action::LinkTransaction(_) | Action::LinkRefund(_) | Action::ConvertExpense(_) => saved.linked += 1,
            Action::OtherSideOf { .. } | Action::SameRowAs { .. } => {}
            Action::Skip => saved.skipped += 1,
        }
    }
    saved.balance_checks = import.bank_checks(&tx, &links)?;
    tx.commit().map_err(err)?;
    saved.batch_id = Some(batch_id);
    Ok(saved)
}

fn plan<'a>(conn: &'a Connection, import: &'a Import, decisions: &'a [RowDecision], today: &str) -> Res<Plan<'a>> {
    let openings = import.checked_openings(conn)?;
    let links = import.links(conn)?;
    if let Some(number_id) = import.lost_choice(&links) {
        return Err(format!("import_number|{number_id}|import_account_unavailable"));
    }
    let statuses = matching::find(import, conn, &links, today)?;
    let chosen = decisions_by_row(import, decisions)?;
    let mut paired = HashMap::new();
    for (row_id, decision) in &chosen {
        if let Choice::Pair { pair_row_id } = decision.choice
            && (import.bank_row(*row_id).amount >= 0 || paired.insert(pair_row_id, *row_id).is_some())
        {
            return Err(row_error(*row_id, INVALID_PAIR));
        }
    }
    let review = Review { conn, import, links, accounts: account_options(conn)?, statuses, chosen, paired };
    let mut steps = Vec::new();
    for row_id in 0..import.row_count() {
        steps.extend(review.step(row_id).map_err(|error| row_error(row_id, error))?);
    }
    if !import.is_ready(&review.links) {
        return Err("import_choice_missing".into());
    }
    share_occurrences(&mut steps)?;
    ensure_same_rows_are_stored(&steps)?;
    ensure_purchase_rows(&steps)?;
    ensure_each_side_once(&steps)?;
    ensure_transfers_once(&steps)?;
    let summary = import.summary(&review.links, &review.statuses);
    Ok(Plan { steps, summary, openings, links: review.links })
}

fn decisions_by_row<'a>(import: &Import, decisions: &'a [RowDecision]) -> Res<HashMap<usize, &'a RowDecision>> {
    let mut chosen = HashMap::new();
    for decision in decisions {
        if decision.row_id >= import.row_count() || chosen.insert(decision.row_id, decision).is_some() {
            return Err(row_error(decision.row_id, INVALID_DECISION));
        }
    }
    Ok(chosen)
}

impl<'a> Review<'a> {
    fn step(&self, row_id: usize) -> Res<Option<Step<'a>>> {
        let status = &self.statuses[row_id];
        let decision = self.chosen.get(&row_id).copied();
        let is_current = self.import.shown().status(row_id) == Some(status);
        let Some(open) = status.open() else {
            return if is_current && decision.is_none() && !self.paired.contains_key(&row_id) { Ok(None) } else { Err(ROW_CHANGED.into()) };
        };
        let account = match self.import.placed(row_id, &self.links, &self.statuses) {
            Outcome::Review(Some(account)) => account,
            Outcome::Review(None) => return Err("import_row_account_required".into()),
            _ if !is_current || decision.is_some() || self.paired.contains_key(&row_id) => return Err(ROW_CHANGED.into()),
            _ => return Ok(None),
        };
        if !is_current || !self.import.shown().has_row(row_id, account) {
            return Err(ROW_CHANGED.into());
        }
        if open.is_undecided() {
            return Err("import_overlap_undecided".into());
        }
        let action = match (open.same_row(), self.paired.get(&row_id)) {
            (Some(_), Some(_)) => return Err(INVALID_PAIR.into()),
            (Some(same), None) if decision.is_none() => Action::SameRowAs { row_id: same },
            (None, Some(outgoing)) if decision.is_none() && open.pairs.contains(outgoing) => Action::OtherSideOf { row_id: *outgoing },
            (None, None) => self.action(row_id, account, open, decision.ok_or("import_decision_missing")?)?,
            _ => return Err(INVALID_DECISION.into()),
        };
        let number_row = open.same_row().unwrap_or(row_id);
        let account_number = self.import.account_number(number_row, &self.links, account.id).ok_or("import_account_number_unclear")?;
        Ok(Some(Step {
            row_id,
            row: self.import.bank_row(row_id),
            key: self.import.row_key(row_id),
            account: account.clone(),
            account_number: account_number.to_string(),
            restores: status.restores().map(|stored| stored.id),
            action,
        }))
    }

    fn action(&self, row_id: usize, account: &Account, open: &OpenRow, decision: &RowDecision) -> Res<Action> {
        let row = self.import.bank_row(row_id);
        let RowDecision { description, choice, .. } = decision;
        if account.currency != row.currency && !matches!(choice, Choice::Skip) {
            return Err("import_row_other_currency".into());
        }
        match choice {
            Choice::Category { category_id, asset_id } => category_action(self.conn, row, account, description, *category_id, *asset_id),
            Choice::Transfer { other_account_id, other_amount } => {
                let other = self.accounts.iter().find(|other| other.id == *other_account_id).ok_or("import_account_unavailable")?;
                if !self.import.shown().has_account(other.id, &other.currency) {
                    return Err(ROW_CHANGED.into());
                }
                if open.closed_transfer_accounts.contains(&other.id) {
                    return Err("import_other_side_too_old".into());
                }
                transfer_action(row, account, description, other, *other_amount)
            }
            Choice::Pair { pair_row_id } => {
                let incoming = open.pairs.iter().find(|id| *id == pair_row_id).ok_or(INVALID_PAIR)?;
                let Outcome::Review(Some(other)) = self.import.placed(*incoming, &self.links, &self.statuses) else {
                    return Err(INVALID_PAIR.into());
                };
                let target = (other.id, self.import.bank_row(*incoming).amount);
                Ok(create_transfer(row, description, (account.id, -row.amount), target, &account.currency, Source::Pair))
            }
            Choice::Refund { .. } | Choice::RefundOfRow { .. } if row.amount < 0 => Err("import_refund_not_allowed".into()),
            Choice::Refund { transaction_id, line_id } => Ok(Action::Refund { transaction_id: *transaction_id, line_id: *line_id }),
            Choice::RefundOfRow { purchase_row_id } => Ok(Action::RefundOfRow { purchase_row_id: *purchase_row_id }),
            Choice::SameTransaction { .. } | Choice::SameRefund { .. } | Choice::SameOccurrence { .. } => same_action(self.conn, row, open, choice),
            Choice::ConvertExpense { transaction_id } => {
                let found = open.matches.iter().find(|found| found.choice == *choice).ok_or("import_match_unavailable")?;
                match found.blocked {
                    Some(reason) => Err(reason.into()),
                    None => Ok(Action::ConvertExpense(*transaction_id)),
                }
            }
            Choice::Skip if self.statuses[row_id].restores().is_some() => Err(INVALID_DECISION.into()),
            Choice::Skip => Ok(Action::Skip),
        }
    }
}

fn same_action(conn: &Connection, row: &BankRow, open: &OpenRow, choice: &Choice) -> Res<Action> {
    let found = open.matches.iter().find(|found| found.choice == *choice).ok_or("import_match_unavailable")?;
    if let Some(reason) = found.blocked {
        return Err(reason.into());
    }
    match (choice, &found.template) {
        (Choice::SameTransaction { transaction_id }, _) => Ok(Action::LinkTransaction(*transaction_id)),
        (Choice::SameRefund { refund_id }, _) => Ok(Action::LinkRefund(*refund_id)),
        (Choice::SameOccurrence { rule_id, occurrence_date }, Some(template)) => {
            let mut input: TransactionInput = serde_json::from_str(template).map_err(err)?;
            input.date = row.transaction_date.clone();
            let currency =
                conn.query_row("SELECT currency FROM accounts WHERE id = ?1", params![input.account_id], |r| r.get(0)).map_err(err)?;
            Ok(Action::Create { input, currency, source: Source::Occurrence { rule_id: *rule_id, date: occurrence_date.clone() } })
        }
        _ => Err("import_match_unavailable".into()),
    }
}

fn create_transfer(row: &BankRow, description: &str, source: (i64, i64), target: (i64, i64), currency: &str, kind: Source) -> Action {
    let input = TransactionInput {
        kind: "transfer".into(),
        date: row.transaction_date.clone(),
        description: description.to_string(),
        account_id: source.0,
        to_account_id: Some(target.0),
        amount: source.1,
        amount_to: Some(target.1),
        lines: Vec::new(),
    };
    Action::Create { input, currency: currency.to_string(), source: kind }
}

fn category_action(
    conn: &Connection,
    row: &BankRow,
    account: &Account,
    description: &str,
    category_id: i64,
    asset_id: Option<i64>,
) -> Res<Action> {
    let active: Option<bool> =
        conn.query_row("SELECT archived_at IS NULL FROM categories WHERE id = ?1", params![category_id], |r| r.get(0)).optional().map_err(err)?;
    if active != Some(true) {
        return Err("import_category_unavailable".into());
    }
    let amount = row.amount.abs();
    let input = TransactionInput {
        kind: if row.amount < 0 { "expense" } else { "income" }.into(),
        date: row.transaction_date.clone(),
        description: description.to_string(),
        account_id: account.id,
        to_account_id: None,
        amount,
        amount_to: None,
        lines: vec![LineInput { id: None, amount, category_id: Some(category_id), asset_id, increases_asset_value: false, ..Default::default() }],
    };
    Ok(Action::Create { input, currency: account.currency.clone(), source: Source::Category })
}

fn transfer_action(row: &BankRow, account: &Account, description: &str, other: &AccountOption, other_amount: Option<i64>) -> Res<Action> {
    if other.id == account.id {
        return Err("same_account".into());
    }
    if row.transaction_date < other.opening_date {
        return Err("import_transfer_before_opening".into());
    }
    let bank_amount = row.amount.abs();
    let other_amount = if other.currency == account.currency {
        bank_amount
    } else {
        other_amount.filter(|amount| *amount > 0).ok_or("import_other_amount_required")?
    };
    let bank_side = ((account.id, bank_amount), &account.currency);
    let other_side = ((other.id, other_amount), &other.currency);
    let (source, target) = if row.amount < 0 { (bank_side, other_side) } else { (other_side, bank_side) };
    Ok(create_transfer(row, description, source.0, target.0, source.1, Source::Transfer))
}

fn share_occurrences(steps: &mut [Step]) -> Res<()> {
    let mut uses: BTreeMap<(i64, String), Vec<usize>> = BTreeMap::new();
    for (index, step) in steps.iter().enumerate() {
        if let Action::Create { source: Source::Occurrence { rule_id, date }, .. } = &step.action {
            uses.entry((*rule_id, date.clone())).or_default().push(index);
        }
    }
    for indexes in uses.into_values().filter(|indexes| indexes.len() > 1) {
        let last = indexes[indexes.len() - 1];
        let (outgoing, incoming) = if steps[indexes[0]].row.amount < 0 { (indexes[0], last) } else { (last, indexes[0]) };
        if indexes.len() > 2 || steps[outgoing].row.amount > 0 || steps[incoming].row.amount < 0 {
            return Err(row_error(steps[last].row_id, MATCH_USED));
        }
        if steps[outgoing].row.transaction_date < steps[incoming].account.opening_date {
            return Err(row_error(steps[outgoing].row_id, "import_transfer_before_opening"));
        }
        steps[incoming].action = Action::OtherSideOf { row_id: steps[outgoing].row_id };
    }
    Ok(())
}

fn ensure_same_rows_are_stored(steps: &[Step]) -> Res<()> {
    let numbers: HashMap<usize, &str> = steps.iter().map(|step| (step.row_id, step.account_number.as_str())).collect();
    for step in steps {
        if let Action::SameRowAs { row_id } = step.action
            && numbers.get(&row_id) != Some(&step.account_number.as_str())
        {
            return Err(row_error(step.row_id, ROW_CHANGED));
        }
    }
    Ok(())
}

fn ensure_each_side_once(steps: &[Step]) -> Res<()> {
    let mut transactions = BTreeSet::new();
    let mut refunds = BTreeSet::new();
    let mut converted = BTreeSet::new();
    for step in steps {
        let is_free = match step.action {
            Action::LinkTransaction(id) => transactions.insert((id, step.account.id)),
            Action::ConvertExpense(id) => converted.insert(id),
            Action::LinkRefund(id) => refunds.insert((id, step.account.id)),
            _ => true,
        };
        if !is_free {
            return Err(row_error(step.row_id, MATCH_USED));
        }
    }
    Ok(())
}

fn ensure_transfers_once(steps: &[Step]) -> Res<()> {
    let transfers = steps.iter().filter_map(|step| match &step.action {
        Action::Create { input, source: Source::Transfer, .. } => Some((step, input, dates::day_number(&input.date))),
        _ => None,
    });
    let mut outgoing: HashMap<(i64, Option<i64>), Vec<(&TransactionInput, i64)>> = HashMap::new();
    let mut incoming = Vec::new();
    for (step, input, day) in transfers {
        if step.row.amount < 0 {
            outgoing.entry((input.account_id, input.to_account_id)).or_default().push((input, day));
        } else {
            incoming.push((step, input, day));
        }
    }
    for (step, input, day) in incoming {
        let others = outgoing.get(&(input.account_id, input.to_account_id)).map_or(&[][..], Vec::as_slice);
        let is_same = |(other, other_day): &(&TransactionInput, i64)| {
            (day - other_day).abs() <= OTHER_IMPORT_DAYS && (input.amount, input.amount_to) == (other.amount, other.amount_to)
        };
        if others.iter().any(is_same) {
            return Err(row_error(step.row_id, "import_transfer_twice"));
        }
    }
    Ok(())
}

fn ensure_purchase_rows(steps: &[Step]) -> Res<()> {
    let is_expense = |action: &Action| matches!(action, Action::Create { input, source: Source::Category, .. } if input.kind == "expense");
    let purchases: BTreeSet<usize> = steps.iter().filter(|step| is_expense(&step.action)).map(|step| step.row_id).collect();
    for step in steps {
        if let Action::RefundOfRow { purchase_row_id } = &step.action
            && !purchases.contains(purchase_row_id)
        {
            return Err(row_error(step.row_id, "import_refund_row_invalid"));
        }
    }
    Ok(())
}

fn missing_rates(conn: &Connection, steps: &[Step]) -> Res<MissingRates> {
    let mut missing = MissingRates::new();
    for step in steps {
        let Action::Create { input, currency, .. } = &step.action else { continue };
        if let Some(rate) = missing.get_mut(currency) {
            rate.dates.insert(input.date.clone());
        } else if db::rate_to_base(conn, currency, &input.date).map_err(err)?.is_none() {
            missing.insert(currency.clone(), MissingRate { row_id: step.row_id, dates: BTreeSet::from([input.date.clone()]), covered: false });
        }
    }
    for (currency, rate) in missing.iter_mut() {
        let mut covered = true;
        for date in &rate.dates {
            covered &= db::value_rate(conn, currency, date).map_err(err)?.is_some();
        }
        rate.covered = covered;
    }
    Ok(missing)
}

fn save_missing_rates(conn: &Connection, missing: &MissingRates, fetched: &FetchedRates) -> Res<()> {
    for (currency, rate) in missing {
        let rates = fetched.get(currency).filter(|rates| rate.dates.iter().all(|date| rates.contains_key(date)));
        match rates {
            Some(rates) if nbp::may_fetch(conn, currency)? => nbp::save_rates(conn, currency, rates)?,
            _ if rate.covered => {}
            _ => return Err(rate.error(currency)),
        }
    }
    Ok(())
}

fn insert_batch(conn: &Connection, import: &Import) -> Res<i64> {
    let files = serde_json::to_string(&import.file_names()).map_err(err)?;
    conn.execute("INSERT INTO import_batches (bank, files) VALUES (?1, ?2)", params![import.bank().code(), files]).map_err(err)?;
    Ok(conn.last_insert_rowid())
}

fn run_steps(conn: &Connection, steps: &[Step], batch_id: i64, today: &str) -> Res<Vec<Stored>> {
    let mut stored: BTreeMap<usize, Stored> = BTreeMap::new();
    for step in steps {
        if let Action::Refund { transaction_id, line_id } = step.action {
            let id = add_refund(conn, step, transaction_id, line_id, today).map_err(|error| row_error(step.row_id, error))?;
            stored.insert(step.row_id, Stored::Refunded(id));
        }
    }
    let mut created: HashMap<usize, i64> = HashMap::new();
    for step in steps {
        if let Action::Create { input, source, .. } = &step.action {
            let id = create(conn, input, source, batch_id).map_err(|error| row_error(step.row_id, error))?;
            created.insert(step.row_id, id);
            stored.insert(step.row_id, Stored::Created(id));
        }
    }
    for step in steps {
        if let Action::RefundOfRow { purchase_row_id } = &step.action {
            let id = refund_created(conn, step, created.get(purchase_row_id).copied(), today).map_err(|error| row_error(step.row_id, error))?;
            stored.insert(step.row_id, Stored::Refunded(id));
        }
    }
    for step in steps {
        let result = match step.action {
            Action::LinkTransaction(id) => Some(Stored::LinkedTransaction(id)),
            Action::LinkRefund(id) => Some(Stored::LinkedRefund(id)),
            Action::ConvertExpense(id) => {
                conversions::convert(conn, batch_id, id, step.account.id, step.row.amount).map_err(|error| row_error(step.row_id, error))?;
                Some(Stored::LinkedTransaction(id))
            }
            Action::OtherSideOf { row_id } => stored.get(&row_id).copied(),
            _ => None,
        };
        stored.extend(result.map(|result| (step.row_id, result)));
    }
    let result_of = |step: &Step| {
        let row_id = if let Action::SameRowAs { row_id } = step.action { row_id } else { step.row_id };
        stored.get(&row_id).copied().unwrap_or(Stored::Skipped)
    };
    Ok(steps.iter().map(result_of).collect())
}

fn create(conn: &Connection, input: &TransactionInput, source: &Source, batch_id: i64) -> Res<i64> {
    let id = match source {
        Source::Occurrence { rule_id, date } => recurring::confirm_in(conn, *rule_id, date, input)?,
        _ => save_transaction_in(conn, None, input)?,
    };
    conn.execute("UPDATE transactions SET import_batch_id = ?2 WHERE id = ?1", params![id, batch_id]).map_err(err)?;
    Ok(id)
}

fn refund_created(conn: &Connection, step: &Step, purchase_id: Option<i64>, today: &str) -> Res<i64> {
    let purchase_id = purchase_id.ok_or("import_refund_row_invalid")?;
    let line_id = line_ids(conn, purchase_id)?.into_iter().next().ok_or("import_refund_row_invalid")?;
    add_refund(conn, step, purchase_id, line_id, today)
}

fn add_refund(conn: &Connection, step: &Step, transaction_id: i64, line_id: i64, today: &str) -> Res<i64> {
    if refunds::purchase_currency(conn, transaction_id)?.is_some_and(|currency| currency != step.row.currency) {
        return Err("import_refund_currency".into());
    }
    let payouts = vec![RefundPayoutInput { account_id: step.account.id, amount: step.row.amount, received: None }];
    let input = RefundInput { transaction_id, line_id, date: step.row.transaction_date.clone(), payouts };
    refunds::add_refund_in(conn, &input, today)
}

fn store_row(conn: &Connection, batch_id: i64, bank: &str, step: &Step, stored: &Stored) -> Res<()> {
    let (status, transaction_id, refund_id) = match *stored {
        Stored::Created(id) => ("created", Some(id), None),
        Stored::LinkedTransaction(id) => ("linked", Some(id), None),
        Stored::LinkedRefund(id) => ("linked", None, Some(id)),
        Stored::Refunded(id) => ("refund", None, Some(id)),
        Stored::Skipped => ("skipped", None, None),
    };
    let row = step.row;
    if let Some(id) = step.restores {
        let restored = conn
            .execute(
                "UPDATE import_rows SET batch_id = ?2, account_id = ?3, account_number = ?4, status = ?5, transaction_id = ?6, refund_id = ?7
                 WHERE id = ?1 AND transaction_id IS NULL AND refund_id IS NULL",
                params![id, batch_id, step.account.id, step.account_number, status, transaction_id, refund_id],
            )
            .map_err(err)?;
        return if restored == 1 { Ok(()) } else { Err(ROW_CHANGED.into()) };
    }
    let raw = serde_json::to_string(&row.fields).map_err(err)?;
    let is_counted = !matches!(step.action, Action::SameRowAs { .. });
    let bank_category = if bank == Bank::Ubs.code() { ubs::bank_category(row) } else { String::new() };
    conn.execute(
        "INSERT INTO import_rows (batch_id, bank, account_id, account_number, row_key, booking_date, transaction_date, amount, currency,
                                  counterparty, counterparty_number, title, raw, status, counted, transaction_id, refund_id, bank_category)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)",
        params![
            batch_id, bank, step.account.id, step.account_number, step.key, row.booking_date, row.transaction_date, row.amount, row.currency,
            row.counterparty, row.counterparty_number, row.title, raw, status, is_counted, transaction_id, refund_id, bank_category
        ],
    )
    .map_err(err)?;
    Ok(())
}
