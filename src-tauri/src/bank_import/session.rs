use super::Bank;
use super::categories::{self, BankCategoryChoice, StoredLink, name_key};
use super::ubs;
use super::bank_data::masked_fields;
use super::files::ImportFile;
use super::history::{History, Past};
use super::save::Choice;
use super::matching::{self, OpenRow, RowStatus};
use super::numbers::{self, last_four, masked_number, masked_text};
use super::opening::{self, BalanceFile, FileCheck, OpeningView};
use super::parsers::BankRow;
use super::repeats::{Answers, ComparedRow, Overlap, OverlapAnswer, StoredRow};
use super::row_key::row_key;
use super::similar;
use super::text::masked_description;
use super::ubs::Balances;
use crate::assets::valid_date;
use crate::commands::{Res, err};
use crate::import_rules::{AppliedRule, Rules};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

pub const ROW_ACCOUNTS_KEY: &str = "alior_row_accounts";

#[derive(Default)]
pub struct ImportSessions {
    current: u64,
    session: Option<Session>,
}

struct Session {
    profile: String,
    import: Import,
}

impl ImportSessions {
    pub fn begin(&mut self) -> u64 {
        self.clear();
        self.current
    }

    pub fn clear(&mut self) {
        self.current += 1;
        self.session = None;
    }

    pub fn cancel(&mut self, token: u64) {
        if token == self.current {
            self.clear();
        }
    }

    pub fn store(&mut self, profile: &str, token: u64, import: Import) -> Res<&mut Import> {
        if token != self.current {
            return Err("import_expired".into());
        }
        let session = self.session.insert(Session { profile: profile.to_string(), import });
        Ok(&mut session.import)
    }

    pub fn get(&mut self, profile: &str, token: u64) -> Res<&mut Import> {
        let current = self.current;
        let session = self.session.as_mut().filter(|session| token == current && session.profile == profile);
        Ok(&mut session.ok_or("import_expired")?.import)
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Owner {
    Nobody,
    Number(usize),
    Group(usize),
}

struct ImportRow {
    file: usize,
    owner: Owner,
    number_ids: Vec<usize>,
    key: String,
    matched_text: String,
    suggested_fragment: Option<String>,
    bank_row: BankRow,
}

struct SourceFile {
    name: String,
    number_ids: Vec<usize>,
    account_currency: Option<String>,
    booked: Option<Period>,
    made: Option<Period>,
    balances: Option<Balances>,
}

struct Period {
    first: String,
    last: String,
}

impl Period {
    fn of<'a>(dates: impl Iterator<Item = &'a String> + Clone) -> Option<Period> {
        Some(Period { first: dates.clone().min()?.clone(), last: dates.max()?.clone() })
    }

    fn has(&self, date: &str) -> bool {
        self.first.as_str() <= date && date <= self.last.as_str()
    }
}

pub struct Import {
    bank: Bank,
    files: Vec<SourceFile>,
    numbers: Vec<String>,
    groups: Vec<Vec<usize>>,
    rows: Vec<ImportRow>,
    number_links: HashMap<usize, Option<i64>>,
    group_accounts: HashMap<usize, i64>,
    row_accounts: HashMap<usize, i64>,
    restored: HashMap<usize, StoredRow>,
    overlap_answers: Answers,
    shown: Shown,
    left_out: HashSet<String>,
    opening_choices: HashMap<i64, bool>,
    shown_openings: Vec<OpeningView>,
    asked_categories: BTreeSet<String>,
    history: Option<History>,
}

#[derive(Default, Clone, PartialEq)]
pub struct Shown {
    row_accounts: HashMap<usize, i64>,
    currencies: HashMap<i64, String>,
    statuses: Vec<RowStatus>,
}

impl Shown {
    pub fn has_row(&self, row_id: usize, account: &Account) -> bool {
        self.row_accounts.get(&row_id) == Some(&account.id) && self.has_account(account.id, &account.currency)
    }

    pub fn has_account(&self, account_id: i64, currency: &str) -> bool {
        self.currencies.get(&account_id).is_some_and(|shown| shown == currency)
    }

    pub fn status(&self, row_id: usize) -> Option<&RowStatus> {
        self.statuses.get(row_id)
    }

    pub fn statuses(&self) -> &[RowStatus] {
        &self.statuses
    }
}

struct Current {
    links: Vec<Link>,
    accounts: Vec<AccountOption>,
    shown: Shown,
    openings: Vec<OpeningView>,
}

#[derive(Clone, Debug)]
pub struct Account {
    pub id: i64,
    pub name: String,
    pub currency: String,
    pub opening_date: String,
}

#[derive(Debug)]
pub enum Link {
    New,
    Skipped,
    Archived(Account),
    Active(Account),
}

impl Link {
    fn account(&self) -> Option<&Account> {
        match self {
            Link::Active(account) | Link::Archived(account) => Some(account),
            Link::New | Link::Skipped => None,
        }
    }

    fn status(&self) -> NumberStatus {
        match self {
            Link::New => NumberStatus::New,
            Link::Skipped => NumberStatus::Skipped,
            Link::Archived(_) => NumberStatus::Archived,
            Link::Active(_) => NumberStatus::Linked,
        }
    }
}

pub enum Outcome<'a> {
    Zero,
    New,
    NotImported(Vec<usize>),
    BeforeOpening(&'a Account),
    Review(Option<&'a Account>),
}

#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum NumberStatus {
    New,
    Linked,
    Skipped,
    Archived,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct AccountOption {
    pub id: i64,
    pub name: String,
    pub currency: String,
    pub opening_date: String,
    pub last_four: Option<String>,
    pub investment_name: Option<String>,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct NumberView {
    pub id: usize,
    pub last_four: String,
    pub files: Vec<String>,
    pub currencies: Vec<String>,
    pub rows: usize,
    pub status: NumberStatus,
    pub account_id: Option<i64>,
    pub account_name: Option<String>,
    pub saved: bool,
    pub locked: bool,
    pub pending: bool,
    pub lost: bool,
    pub first_date: Option<String>,
    pub before_opening: usize,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct GroupView {
    pub id: usize,
    pub number_ids: Vec<usize>,
    pub rows: usize,
    pub account_id: Option<i64>,
}

#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum RowProblem {
    NumberRequired,
    AccountRequired,
    BeforeOpening,
    OtherCurrency,
}

#[derive(Serialize, Debug, Clone, Copy, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum AllowedDecision {
    Category,
    Transfer,
    Refund,
    Same,
    Pair,
    Skip,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct RowView {
    pub id: usize,
    pub file: String,
    pub line: usize,
    pub booking_date: String,
    pub transaction_date: String,
    pub amount: i64,
    pub currency: String,
    pub counterparty: String,
    pub counterparty_number: String,
    pub title: String,
    pub description: String,
    pub reference: Option<String>,
    pub operation_amount: Option<i64>,
    pub operation_currency: Option<String>,
    pub fields: Vec<String>,
    pub account_id: Option<i64>,
    pub account_choices: Vec<i64>,
    pub number_id: Option<usize>,
    pub group_id: Option<usize>,
    pub problem: Option<RowProblem>,
    pub category_kind: &'static str,
    pub allowed: Vec<AllowedDecision>,
    pub restored: bool,
    pub suggested_fragment: Option<String>,
    pub bank_category: String,
    pub rule: Option<AppliedRule>,
    pub filled: Option<FilledCategory>,
    #[serde(flatten)]
    pub matching: OpenRow,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct RowRule {
    pub row_id: usize,
    pub rule: AppliedRule,
}

#[derive(Serialize, Debug, Clone, Copy, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum HiddenReason {
    Skipped,
    Deleted,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct HiddenRow {
    pub reason: HiddenReason,
    pub can_restore: bool,
    pub row: RowView,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct NotImported {
    pub number_ids: Vec<usize>,
    pub rows: usize,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct BeforeOpening {
    pub account_id: i64,
    pub account_name: String,
    pub rows: usize,
}

#[derive(Serialize, Debug, PartialEq, Default)]
pub struct Summary {
    pub zero_amount: usize,
    pub not_completed: usize,
    pub repeated: usize,
    pub not_imported: Vec<NotImported>,
    pub before_opening: Vec<BeforeOpening>,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct Review {
    pub rows: Vec<RowView>,
    pub hidden: usize,
    pub summary: Summary,
    pub openings: Vec<OpeningView>,
    pub file_checks: Vec<FileCheck>,
    pub bank_categories: Vec<BankCategoryView>,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct BankCategoryView {
    pub name: String,
    pub name_key: String,
    pub rows: usize,
    pub choice: Option<BankCategoryChoice>,
}

#[derive(Serialize, Debug, Clone, Copy, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum FillSource {
    History,
    Bank,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct FilledCategory {
    pub source: FillSource,
    #[serde(flatten)]
    pub choice: Choice,
    pub needs_asset: bool,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct ImportView {
    pub token: u64,
    pub bank: Bank,
    pub files: Vec<String>,
    pub accounts: Vec<AccountOption>,
    pub numbers: Vec<NumberView>,
    pub groups: Vec<GroupView>,
    pub review: Option<Review>,
}

#[derive(Deserialize)]
pub struct NumberChoice {
    pub number_id: usize,
    pub account_id: Option<i64>,
}

#[derive(Deserialize)]
pub struct GroupChoice {
    pub group_id: usize,
    pub account_id: i64,
}

#[derive(Deserialize)]
pub struct AccountChoices {
    pub numbers: Vec<NumberChoice>,
    pub groups: Vec<GroupChoice>,
}

fn invalid_choice() -> String {
    "import_choice_invalid".into()
}

fn read_row_accounts(conn: &Connection) -> Res<BTreeMap<String, i64>> {
    let saved: Option<String> =
        conn.query_row("SELECT value FROM settings WHERE key = ?1", params![ROW_ACCOUNTS_KEY], |r| r.get(0)).optional().map_err(err)?;
    Ok(saved.and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default())
}

fn save_row_accounts(conn: &Connection, accounts: &BTreeMap<String, i64>) -> Res<()> {
    let text = serde_json::to_string(accounts).map_err(err)?;
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![ROW_ACCOUNTS_KEY, text],
    )
    .map_err(err)?;
    Ok(())
}

pub(crate) fn forget_row_account(conn: &Connection, account_id: i64) -> Res<()> {
    let saved: Option<String> =
        conn.query_row("SELECT value FROM settings WHERE key = ?1", params![ROW_ACCOUNTS_KEY], |r| r.get(0)).optional().map_err(err)?;
    let Some(text) = saved else { return Ok(()) };
    match serde_json::from_str::<BTreeMap<String, i64>>(&text) {
        Ok(mut accounts) => {
            accounts.retain(|_, saved_id| *saved_id != account_id);
            save_row_accounts(conn, &accounts)
        }
        Err(_) => {
            conn.execute("DELETE FROM settings WHERE key = ?1", params![ROW_ACCOUNTS_KEY]).map_err(err)?;
            Ok(())
        }
    }
}

fn find_link(conn: &Connection, number: &str) -> Res<Link> {
    let saved = conn
        .query_row(
            "SELECT a.id, a.name, a.currency, a.opening_date, a.archived_at IS NOT NULL
             FROM bank_accounts b LEFT JOIN accounts a ON a.id = b.account_id WHERE b.number = ?1",
            params![number],
            |r| {
                let Some(id) = r.get(0)? else { return Ok(Link::Skipped) };
                let account = Account { id, name: r.get(1)?, currency: r.get(2)?, opening_date: r.get(3)? };
                Ok(if r.get(4)? { Link::Archived(account) } else { Link::Active(account) })
            },
        )
        .optional()
        .map_err(err)?;
    Ok(saved.unwrap_or(Link::New))
}

fn is_locked(saved: &Link) -> bool {
    matches!(saved, Link::Active(_) | Link::Archived(_))
}

fn is_pending(saved: &Link, account_id: Option<i64>) -> bool {
    match saved {
        Link::New => true,
        Link::Skipped => account_id.is_some(),
        _ => false,
    }
}

fn free_account(conn: &Connection, account_id: i64) -> Res<Option<Account>> {
    conn.query_row(
        "SELECT id, name, currency, opening_date FROM accounts a
         WHERE id = ?1 AND archived_at IS NULL AND NOT EXISTS (SELECT 1 FROM bank_accounts b WHERE b.account_id = a.id)",
        params![account_id],
        |r| Ok(Account { id: r.get(0)?, name: r.get(1)?, currency: r.get(2)?, opening_date: r.get(3)? }),
    )
    .optional()
    .map_err(err)
}

fn is_linked(number_ids: &[usize], links: &[Link], account_id: i64) -> bool {
    number_ids.iter().any(|id| matches!(&links[*id], Link::Active(account) if account.id == account_id))
}

pub fn account_options(conn: &Connection) -> Res<Vec<AccountOption>> {
    let mut stmt = conn
        .prepare(
            "SELECT a.id, a.name, a.currency, a.opening_date, b.number, (SELECT s.name FROM assets s WHERE s.account_id = a.id)
             FROM accounts a LEFT JOIN bank_accounts b ON b.account_id = a.id
             WHERE a.archived_at IS NULL ORDER BY a.sort_order, a.name",
        )
        .map_err(err)?;
    let options = stmt
        .query_map([], |r| {
            let number: Option<String> = r.get(4)?;
            Ok(AccountOption {
                id: r.get(0)?,
                name: r.get(1)?,
                currency: r.get(2)?,
                opening_date: r.get(3)?,
                last_four: number.map(|number| last_four(&number)),
                investment_name: r.get(5)?,
            })
        })
        .map_err(err)?;
    options.collect::<rusqlite::Result<_>>().map_err(err)
}

impl Import {
    pub fn new(bank: Bank, loaded: Vec<ImportFile>) -> Import {
        let mut import = Import {
            bank,
            files: Vec::new(),
            numbers: Vec::new(),
            groups: Vec::new(),
            rows: Vec::new(),
            number_links: HashMap::new(),
            group_accounts: HashMap::new(),
            row_accounts: HashMap::new(),
            restored: HashMap::new(),
            overlap_answers: Answers::new(),
            shown: Shown::default(),
            left_out: HashSet::new(),
            opening_choices: HashMap::new(),
            shown_openings: Vec::new(),
            asked_categories: BTreeSet::new(),
            history: None,
        };
        let mut ids: HashMap<String, usize> = HashMap::new();
        for loaded_file in loaded {
            import.left_out.extend(loaded_file.left_out);
            let mut number_ids = Vec::new();
            for number in loaded_file.numbers {
                let id = *ids.entry(number).or_insert_with_key(|number| {
                    import.numbers.push(number.clone());
                    import.numbers.len() - 1
                });
                number_ids.push(id);
            }
            let file = import.files.len();
            import.files.push(SourceFile {
                name: loaded_file.name,
                number_ids,
                account_currency: loaded_file.account_currency,
                booked: Period::of(loaded_file.rows.iter().map(|row| &row.booking_date)),
                made: Period::of(loaded_file.rows.iter().map(|row| &row.transaction_date)),
                balances: loaded_file.balances,
            });
            for bank_row in loaded_file.rows {
                let possible = bank_row.own_number.as_slice().iter().chain(&bank_row.candidates);
                let number_ids: Vec<usize> = possible.filter_map(|number| ids.get(number).copied()).collect();
                let owner = import.owner_of(&bank_row, &number_ids);
                let key = row_key(bank, &bank_row);
                let matched_text = similar::matched_text(&bank_row.counterparty, &bank_row.title);
                let suggested_fragment = similar::suggested_fragment(&bank_row.counterparty, &bank_row.title);
                import.rows.push(ImportRow { file, owner, number_ids, key, matched_text, suggested_fragment, bank_row });
            }
        }
        import
    }

    pub fn bank(&self) -> Bank {
        self.bank
    }

    pub fn file_names(&self) -> Vec<&str> {
        self.files.iter().map(|file| file.name.as_str()).collect()
    }

    pub fn row_count(&self) -> usize {
        self.rows.len()
    }

    pub fn row_file(&self, id: usize) -> usize {
        self.rows[id].file
    }

    pub fn bank_row(&self, id: usize) -> &BankRow {
        &self.rows[id].bank_row
    }

    pub fn row_key(&self, id: usize) -> &str {
        &self.rows[id].key
    }

    pub fn matched_text(&self, id: usize) -> &str {
        &self.rows[id].matched_text
    }

    pub fn numbers(&self) -> &[String] {
        &self.numbers
    }

    pub fn restored(&self, id: usize) -> Option<&StoredRow> {
        self.restored.get(&id)
    }

    pub fn overlap_answers(&self) -> &Answers {
        &self.overlap_answers
    }

    pub fn shown(&self) -> &Shown {
        &self.shown
    }

    #[cfg(test)]
    pub fn bank_rows(&self) -> impl Iterator<Item = &BankRow> {
        self.rows.iter().map(|row| &row.bank_row)
    }

    fn owner_of(&mut self, row: &BankRow, number_ids: &[usize]) -> Owner {
        if row.amount == 0 {
            return Owner::Nobody;
        }
        if let [only] = number_ids {
            return Owner::Number(*only);
        }
        let mut number_ids = number_ids.to_vec();
        number_ids.sort_by_key(|id| &self.numbers[*id]);
        let known = self.groups.iter().position(|group| *group == number_ids);
        Owner::Group(known.unwrap_or_else(|| {
            self.groups.push(number_ids);
            self.groups.len() - 1
        }))
    }

    fn group_key(&self, group: usize) -> String {
        let numbers: Vec<&str> = self.groups[group].iter().map(|id| self.numbers[*id].as_str()).collect();
        numbers.join(",")
    }

    pub fn links(&self, conn: &Connection) -> Res<Vec<Link>> {
        let mut links = self.saved_links(conn)?;
        for chosen in self.openings(conn, &links)? {
            let Some(date) = chosen.chosen_date() else { continue };
            for link in &mut links {
                if let Link::Active(account) = link
                    && account.id == chosen.account_id
                {
                    account.opening_date = date.to_string();
                }
            }
        }
        Ok(links)
    }

    fn balance_files(&self) -> Vec<BalanceFile<'_>> {
        self.files
            .iter()
            .filter_map(|file| {
                let balances = file.balances.as_ref()?;
                let [number_id] = file.number_ids[..] else { return None };
                Some(BalanceFile { name: &file.name, number_id, balances })
            })
            .collect()
    }

    fn earliest_dates(&self) -> HashMap<usize, String> {
        let mut earliest: HashMap<usize, String> = HashMap::new();
        for row in &self.rows {
            let Owner::Number(number_id) = row.owner else { continue };
            let date = &row.bank_row.transaction_date;
            let first = earliest.entry(number_id).or_insert_with(|| date.clone());
            if date < first {
                *first = date.clone();
            }
        }
        earliest
    }

    pub fn openings(&self, conn: &Connection, links: &[Link]) -> Res<Vec<OpeningView>> {
        let files = self.balance_files();
        if files.is_empty() {
            return Ok(Vec::new());
        }
        opening::proposals(conn, &files, links, &self.earliest_dates(), &self.opening_choices)
    }

    pub fn checked_openings(&self, conn: &Connection) -> Res<Vec<OpeningView>> {
        let current = self.openings(conn, &self.saved_links(conn)?)?;
        opening::ensure_still_empty(&self.shown_openings, &current)?;
        Ok(current)
    }

    pub fn bank_checks(&self, conn: &Connection, links: &[Link]) -> Res<Vec<opening::BankBalanceCheck>> {
        opening::bank_checks(conn, &self.balance_files(), links)
    }

    pub fn choose_opening(&mut self, conn: &Connection, account_id: i64, chosen: bool) -> Res<()> {
        let openings = self.openings(conn, &self.saved_links(conn)?)?;
        if !openings.iter().any(|opening| opening.account_id == account_id && opening.balance.is_some()) {
            return Err(invalid_choice());
        }
        self.opening_choices.insert(account_id, chosen);
        Ok(())
    }

    fn saved_links(&self, conn: &Connection) -> Res<Vec<Link>> {
        let link = |(id, number): (usize, &String)| match find_link(conn, number)? {
            Link::New => self.session_link(conn, id),
            Link::Skipped if self.number_links.contains_key(&id) => self.session_link(conn, id),
            saved => Ok(saved),
        };
        self.numbers.iter().enumerate().map(link).collect()
    }

    fn session_link(&self, conn: &Connection, number_id: usize) -> Res<Link> {
        match self.number_links.get(&number_id) {
            None => Ok(Link::New),
            Some(None) => Ok(Link::Skipped),
            Some(Some(account_id)) => Ok(free_account(conn, *account_id)?.map_or(Link::New, Link::Active)),
        }
    }

    fn accounts(&self, conn: &Connection) -> Res<Vec<AccountOption>> {
        self.accounts_with(conn, &self.number_links)
    }

    fn accounts_with(&self, conn: &Connection, number_links: &HashMap<usize, Option<i64>>) -> Res<Vec<AccountOption>> {
        let mut accounts = account_options(conn)?;
        for (number_id, account_id) in number_links {
            let chosen = accounts.iter_mut().find(|account| Some(account.id) == *account_id && account.last_four.is_none());
            if let Some(account) = chosen {
                account.last_four = Some(last_four(&self.numbers[*number_id]));
            }
        }
        Ok(accounts)
    }

    pub fn save_links(&self, conn: &Connection) -> Res<usize> {
        let mut linked = 0;
        for (number_id, account_id) in &self.number_links {
            let number = &self.numbers[*number_id];
            if is_pending(&find_link(conn, number)?, *account_id) {
                numbers::link_number(conn, number, *account_id)?;
                linked += usize::from(account_id.is_some());
            }
        }
        Ok(linked)
    }

    pub fn lost_choice(&self, links: &[Link]) -> Option<usize> {
        (0..self.numbers.len()).find(|id| matches!(self.number_links.get(id), Some(Some(_))) && matches!(links[*id], Link::New))
    }

    fn group_choices<'a>(&self, group: usize, links: &'a [Link]) -> Vec<&'a Account> {
        let links = self.groups[group].iter().map(|id| &links[*id]);
        links.filter_map(|link| if let Link::Active(account) = link { Some(account) } else { None }).collect()
    }

    pub fn outcome<'a>(&self, id: usize, links: &'a [Link]) -> Outcome<'a> {
        let row = &self.rows[id];
        let account = match row.owner {
            Owner::Nobody => return Outcome::Zero,
            Owner::Number(number_id) => match &links[number_id] {
                Link::New => return Outcome::New,
                Link::Skipped | Link::Archived(_) => return Outcome::NotImported(vec![number_id]),
                Link::Active(account) => Some(account),
            },
            Owner::Group(group) => {
                if self.groups[group].iter().any(|number_id| matches!(links[*number_id], Link::New)) {
                    return Outcome::New;
                }
                let choices = self.group_choices(group, links);
                if choices.is_empty() {
                    return Outcome::NotImported(self.groups[group].clone());
                }
                let chosen = self.row_accounts.get(&id).or_else(|| self.group_accounts.get(&group));
                choices.into_iter().find(|account| chosen == Some(&account.id))
            }
        };
        match account {
            Some(account) if row.bank_row.transaction_date < account.opening_date => Outcome::BeforeOpening(account),
            account => Outcome::Review(account),
        }
    }

    pub fn placed<'a>(&self, id: usize, links: &'a [Link], statuses: &[RowStatus]) -> Outcome<'a> {
        let open = statuses.get(id).and_then(RowStatus::open);
        if let Some(same_row) = open.and_then(OpenRow::same_row) {
            return self.placed(same_row, links, statuses);
        }
        let common = open.and_then(|open| open.common_numbers.as_ref());
        match (self.outcome(id, links), common) {
            (Outcome::Review(Some(account)), Some(common)) if !is_linked(common, links, account.id) => Outcome::Review(None),
            (outcome, _) => outcome,
        }
    }

    pub fn account_number(&self, id: usize, links: &[Link], account_id: i64) -> Option<&str> {
        let number_ids = &self.rows[id].number_ids;
        if let [only] = number_ids[..] {
            return Some(&self.numbers[only]);
        }
        let mut linked = number_ids.iter().filter(|number_id| is_linked(&[**number_id], links, account_id));
        linked.next().filter(|_| linked.next().is_none()).map(|number_id| self.numbers[*number_id].as_str())
    }

    pub fn covers(&self, number: &str, booking_date: &str, transaction_date: &str) -> bool {
        let Some(number_id) = self.numbers.iter().position(|known| known == number) else { return false };
        let has = |period: &Option<Period>, date: &str| period.as_ref().is_some_and(|period| period.has(date));
        self.files.iter().any(|file| file.number_ids.contains(&number_id) && has(&file.booked, booking_date) && has(&file.made, transaction_date))
    }

    pub fn compared_files(&self, links: &[Link]) -> Vec<Vec<ComparedRow<'_>>> {
        let mut rows_by_file: Vec<Vec<usize>> = vec![Vec::new(); self.files.len()];
        for (id, row) in self.rows.iter().enumerate() {
            rows_by_file[row.file].push(id);
        }
        let mut order: Vec<usize> = (0..self.files.len()).collect();
        order.sort_by_cached_key(|file| {
            let longest = rows_by_file[*file].iter().map(|id| &self.rows[*id].number_ids).max_by_key(|numbers| numbers.len());
            let mut numbers: Vec<&str> = longest.into_iter().flatten().map(|id| self.numbers[*id].as_str()).collect();
            numbers.sort_unstable();
            let content: Vec<&Vec<String>> = rows_by_file[*file].iter().map(|id| &self.rows[*id].bank_row.fields).collect();
            (numbers.len(), numbers, content)
        });
        let compared = |id: &usize| {
            let too_old = match self.outcome(*id, links) {
                Outcome::Review(_) => false,
                Outcome::BeforeOpening(_) => true,
                _ => return None,
            };
            let row = &self.rows[*id];
            Some(ComparedRow { id: *id, key: &row.key, numbers: row.number_ids.clone(), too_old })
        };
        order.into_iter().map(|file| rows_by_file[file].iter().filter_map(compared).collect()).collect()
    }

    fn row_view(&self, id: usize, links: &[Link], statuses: &[RowStatus]) -> RowView {
        let ImportRow { file, owner, suggested_fragment, bank_row: row, .. } = &self.rows[id];
        let status = &statuses[id];
        let matching = status.open().cloned().unwrap_or_default();
        let placed = self.placed(id, links, statuses);
        let number_required = matches!(placed, Outcome::New);
        let (account, before_opening) = match placed {
            Outcome::Review(account) => (account, false),
            Outcome::BeforeOpening(account) => (Some(account), true),
            _ => (None, false),
        };
        let problem = match account {
            None if number_required => Some(RowProblem::NumberRequired),
            None => Some(RowProblem::AccountRequired),
            Some(_) if before_opening => Some(RowProblem::BeforeOpening),
            Some(account) if account.currency != row.currency => Some(RowProblem::OtherCurrency),
            Some(_) => None,
        };
        let mut choices = match owner {
            Owner::Group(group) if matching.same_row().is_none() && !number_required => self.group_choices(*group, links),
            _ => Vec::new(),
        };
        if let Some(common) = &matching.common_numbers {
            choices.retain(|account| is_linked(common, links, account.id));
        }
        let restored = status.restores().is_some();
        let allowed = match problem {
            _ if matching.same_row().is_some() || status.open().is_none() => Vec::new(),
            None => {
                let choices = [
                    (AllowedDecision::Category, true),
                    (AllowedDecision::Transfer, true),
                    (AllowedDecision::Refund, row.amount > 0),
                    (AllowedDecision::Same, matching.matches.iter().any(|found| found.blocked.is_none())),
                    (AllowedDecision::Pair, !matching.pairs.is_empty()),
                    (AllowedDecision::Skip, !restored),
                ];
                choices.into_iter().filter(|(_, is_allowed)| *is_allowed).map(|(decision, _)| decision).collect()
            }
            Some(RowProblem::OtherCurrency) if !restored => vec![AllowedDecision::Skip],
            Some(_) => Vec::new(),
        };
        RowView {
            id,
            file: self.files[*file].name.clone(),
            line: row.line,
            booking_date: row.booking_date.clone(),
            transaction_date: row.transaction_date.clone(),
            amount: row.amount,
            currency: row.currency.clone(),
            counterparty: masked_text(&row.counterparty),
            counterparty_number: masked_number(&row.counterparty_number),
            title: masked_text(&row.title),
            description: masked_description(&row.counterparty, &row.title),
            reference: row.reference.as_deref().map(masked_text),
            operation_amount: row.operation.as_ref().map(|operation| operation.amount),
            operation_currency: row.operation.as_ref().map(|operation| operation.currency.clone()),
            fields: masked_fields(self.bank, &row.fields),
            account_id: account.map(|account| account.id),
            account_choices: choices.into_iter().map(|account| account.id).collect(),
            number_id: if let Owner::Number(number_id) = owner { Some(*number_id) } else { None },
            group_id: if let Owner::Group(group_id) = owner { Some(*group_id) } else { None },
            problem,
            category_kind: if row.amount < 0 { "expense" } else { "income" },
            allowed,
            restored,
            suggested_fragment: suggested_fragment.clone(),
            bank_category: self.bank_category(id),
            rule: None,
            filled: None,
            matching,
        }
    }

    fn rule_for(&self, id: usize, shown: &Shown, rules: &Rules) -> Option<AppliedRule> {
        let open = shown.status(id)?.open()?;
        let account_id = shown.row_accounts.get(&id)?;
        let can_be_filled_in = open.rules_allowed && open.overlap.is_none();
        if can_be_filled_in { rules.apply(self.matched_text(id), *account_id, self.rows[id].bank_row.amount) } else { None }
    }

    pub fn row_rules(&self, conn: &Connection) -> Res<Vec<RowRule>> {
        let rules = Rules::load(conn)?;
        let row_rule = |row_id: usize| Some(RowRule { row_id, rule: self.rule_for(row_id, &self.shown, &rules)? });
        Ok((0..self.rows.len()).filter_map(row_rule).collect())
    }

    pub fn summary(&self, links: &[Link], statuses: &[RowStatus]) -> Summary {
        let mut summary = Summary { not_completed: self.left_out.len(), ..Summary::default() };
        let mut not_imported: BTreeMap<Vec<usize>, usize> = BTreeMap::new();
        let mut before_opening: BTreeMap<i64, BeforeOpening> = BTreeMap::new();
        for (id, status) in statuses.iter().enumerate() {
            if status.open().is_none_or(|open| open.same_row().is_some()) {
                summary.repeated += 1;
                continue;
            }
            match self.outcome(id, links) {
                Outcome::Zero => summary.zero_amount += 1,
                Outcome::NotImported(number_ids) => *not_imported.entry(number_ids).or_default() += 1,
                Outcome::BeforeOpening(account) => {
                    let entry = before_opening.entry(account.id);
                    entry.or_insert_with(|| BeforeOpening { account_id: account.id, account_name: account.name.clone(), rows: 0 }).rows += 1;
                }
                Outcome::New | Outcome::Review(_) => {}
            }
        }
        summary.not_imported = not_imported.into_iter().map(|(number_ids, rows)| NotImported { number_ids, rows }).collect();
        summary.before_opening = before_opening.into_values().collect();
        summary
    }

    pub fn is_ready(&self, links: &[Link]) -> bool {
        !links.iter().any(|link| matches!(link, Link::New))
    }

    fn is_shown(&self, id: usize, links: &[Link], status: &RowStatus) -> bool {
        let is_open = match self.outcome(id, links) {
            Outcome::Review(_) | Outcome::New => true,
            Outcome::BeforeOpening(_) => matches!(self.rows[id].owner, Owner::Group(_)) || status.restores().is_some(),
            _ => false,
        };
        is_open && status.open().is_some()
    }

    fn bank_category(&self, id: usize) -> String {
        if self.bank == Bank::Ubs { ubs::bank_category(&self.rows[id].bank_row) } else { String::new() }
    }

    fn expense_categories(&self) -> BTreeMap<String, (String, usize)> {
        let mut found: BTreeMap<String, (String, usize)> = BTreeMap::new();
        for id in (0..self.rows.len()).filter(|id| self.rows[*id].bank_row.amount < 0) {
            let name = self.bank_category(id);
            let key = name_key(&name);
            if !key.is_empty() {
                found.entry(key).or_insert((name, 0)).1 += 1;
            }
        }
        found
    }

    fn bank_category_views(&self, stored: &HashMap<String, StoredLink>) -> Vec<BankCategoryView> {
        let view = |(key, (name, rows)): (String, (String, usize))| {
            let link = stored.get(&key).filter(|link| link.usable);
            if link.is_some() && !self.asked_categories.contains(&key) {
                return None;
            }
            let choice = link.map(|link| match link.category_id {
                Some(category_id) => BankCategoryChoice::Category { category_id },
                None => BankCategoryChoice::Each,
            });
            Some(BankCategoryView { name, name_key: key, rows, choice })
        };
        self.expense_categories().into_iter().filter_map(view).collect()
    }

    pub fn choose_bank_category(&mut self, conn: &Connection, key: &str, choice: BankCategoryChoice) -> Res<()> {
        let (name, _) = self.expense_categories().remove(key).ok_or_else(invalid_choice)?;
        categories::choose(conn, self.bank, &name, choice)
    }

    fn fillable_account(&self, id: usize, shown: &Shown, rules: &Rules) -> Option<i64> {
        let open = shown.status(id)?.open()?;
        let account_id = *shown.row_accounts.get(&id)?;
        let can_be_filled_in = open.rules_allowed && open.overlap.is_none() && !rules.matches_any(self.matched_text(id), account_id);
        can_be_filled_in.then_some(account_id)
    }

    fn filled_from_history(&self, id: usize, account_id: i64, accounts: &[AccountOption], rules: &Rules) -> Option<FilledCategory> {
        let row = &self.rows[id];
        let amount = row.bank_row.amount;
        let past = self.history.as_ref()?.agreed(amount < 0, row.suggested_fragment.as_deref()?)?;
        let account = |id: i64| accounts.iter().find(|account| account.id == id);
        let choice = match past {
            Past::Category { category_id, asset_id } if rules.can_fill(category_id, asset_id, amount) => Choice::Category { category_id, asset_id },
            Past::Transfer { other_account_id } => {
                let (this, other) = (account(account_id)?, account(other_account_id)?);
                let usable = other.id != this.id && other.currency == this.currency && other.opening_date <= row.bank_row.transaction_date;
                usable.then_some(Choice::Transfer { other_account_id, other_amount: None })?
            }
            Past::Category { .. } => return None,
        };
        Some(FilledCategory { source: FillSource::History, choice, needs_asset: false })
    }

    fn filled_by_bank(&self, id: usize, stored: &HashMap<String, StoredLink>) -> Option<FilledCategory> {
        if self.rows[id].bank_row.amount >= 0 {
            return None;
        }
        let link = stored.get(&name_key(&self.bank_category(id))).filter(|link| link.usable)?;
        let choice = Choice::Category { category_id: link.category_id?, asset_id: None };
        Some(FilledCategory { source: FillSource::Bank, choice, needs_asset: link.needs_asset })
    }

    fn filled(&self, id: usize, current: &Current, rules: &Rules, stored: &HashMap<String, StoredLink>) -> Option<FilledCategory> {
        let account_id = self.fillable_account(id, &current.shown, rules)?;
        self.filled_from_history(id, account_id, &current.accounts, rules).or_else(|| self.filled_by_bank(id, stored))
    }

    fn review(&self, current: &Current, rules: &Rules, stored: &HashMap<String, StoredLink>) -> Review {
        let Current { links, shown, openings, .. } = current;
        let statuses = || shown.statuses.iter().enumerate();
        let row_view = |id: usize| {
            let rule = self.rule_for(id, shown, rules);
            let filled = if rule.is_none() { self.filled(id, current, rules, stored) } else { None };
            RowView { rule, filled, ..self.row_view(id, links, &shown.statuses) }
        };
        let rows = statuses().filter(|(id, status)| self.is_shown(*id, links, status)).map(|(id, _)| row_view(id));
        let hidden = statuses().filter(|(_, status)| matches!(status, RowStatus::Repeated(Some(_)))).count();
        Review {
            rows: rows.collect(),
            hidden,
            summary: self.summary(links, &shown.statuses),
            openings: openings.clone(),
            file_checks: opening::file_checks(&self.balance_files(), links),
            bank_categories: self.bank_category_views(stored),
        }
    }

    fn current(&self, conn: &Connection, today: &str) -> Res<Current> {
        let links = self.links(conn)?;
        let accounts = self.accounts(conn)?;
        let statuses = matching::find(self, conn, &links, today)?;
        let row_account = |(id, status): (usize, &RowStatus)| match self.placed(id, &links, &statuses) {
            Outcome::Review(Some(account)) | Outcome::BeforeOpening(account) if self.is_shown(id, &links, status) => Some((id, account.id)),
            _ => None,
        };
        let shown = Shown {
            row_accounts: statuses.iter().enumerate().filter_map(row_account).collect(),
            currencies: accounts.iter().map(|account| (account.id, account.currency.clone())).collect(),
            statuses,
        };
        let openings = self.openings(conn, &links)?;
        Ok(Current { links, accounts, shown, openings })
    }

    fn ensure_current(&self, conn: &Connection, today: &str) -> Res<()> {
        let current = self.current(conn, today)?;
        if current.shown == self.shown { Ok(()) } else { Err("import_row_changed".into()) }
    }

    fn fill_remembered_groups(&mut self, conn: &Connection) -> Res<()> {
        let links = self.links(conn)?;
        let remembered = read_row_accounts(conn)?;
        for group in 0..self.groups.len() {
            let all_imported = self.groups[group].iter().all(|id| matches!(links[*id], Link::Active(_)));
            let Some(saved) = remembered.get(&self.group_key(group)) else { continue };
            let available = self.group_choices(group, &links).iter().any(|account| account.id == *saved);
            if all_imported && available && !self.group_accounts.contains_key(&group) {
                self.group_accounts.insert(group, *saved);
            }
        }
        Ok(())
    }

    fn number_views(&self, links: &[Link]) -> Vec<NumberView> {
        let new_view = |(id, (number, link)): (usize, (&String, &Link))| NumberView {
            id,
            last_four: last_four(number),
            files: self.files.iter().filter(|file| file.number_ids.contains(&id)).map(|file| file.name.clone()).collect(),
            currencies: Vec::new(),
            rows: 0,
            status: link.status(),
            account_id: link.account().map(|account| account.id),
            account_name: link.account().map(|account| account.name.clone()),
            saved: false,
            locked: false,
            pending: false,
            lost: false,
            first_date: None,
            before_opening: 0,
        };
        let mut views: Vec<NumberView> = self.numbers.iter().zip(links).enumerate().map(new_view).collect();
        let mut add_currency = |id: usize, currency: &String, rows: usize| {
            views[id].rows += rows;
            if !views[id].currencies.contains(currency) {
                views[id].currencies.push(currency.clone());
            }
        };
        for file in &self.files {
            if let Some(currency) = &file.account_currency {
                file.number_ids.iter().for_each(|id| add_currency(*id, currency, 0));
            }
        }
        for row in &self.rows {
            if let Owner::Number(id) = row.owner {
                add_currency(id, &row.bank_row.currency, 1);
            }
        }
        views
    }

    pub fn view(&mut self, conn: &Connection, token: u64, today: &str) -> Res<ImportView> {
        if !valid_date(today) {
            return Err("invalid_date".into());
        }
        self.fill_remembered_groups(conn)?;
        if self.history.is_none() {
            self.history = Some(History::load(conn)?);
        }
        let categories = self.expense_categories();
        let mut stored = categories::load(conn, self.bank)?;
        if !categories.is_empty() {
            categories::link_same_names(conn, self.bank, categories.values().map(|(name, _)| name.as_str()), &stored)?;
            stored = categories::load(conn, self.bank)?;
        }
        let current = self.current(conn, today)?;
        let review = self.review(&current, &Rules::load(conn)?, &stored);
        let asked = review.bank_categories.iter().map(|category| category.name_key.clone()).collect::<Vec<_>>();
        self.asked_categories.extend(asked);
        let Current { links, accounts, shown, openings } = current;
        let groups = (0..self.groups.len())
            .map(|id| {
                let choices = self.group_choices(id, &links);
                let chosen = self.group_accounts.get(&id);
                GroupView {
                    id,
                    number_ids: self.groups[id].clone(),
                    rows: self.rows.iter().filter(|row| row.owner == Owner::Group(id)).count(),
                    account_id: choices.into_iter().map(|account| account.id).find(|account_id| chosen == Some(account_id)),
                }
            })
            .collect();
        let mut numbers = self.number_views(&links);
        for number in &mut numbers {
            let saved = find_link(conn, &self.numbers[number.id])?;
            number.saved = !matches!(saved, Link::New);
            number.locked = is_locked(&saved);
            number.pending = self.number_links.get(&number.id).is_some_and(|account_id| is_pending(&saved, *account_id));
            number.lost = matches!(self.number_links.get(&number.id), Some(Some(_))) && number.status == NumberStatus::New;
        }
        for (id, row) in self.rows.iter().enumerate() {
            let Owner::Number(number_id) = row.owner else { continue };
            let number = &mut numbers[number_id];
            if number.first_date.as_ref().is_none_or(|first| row.bank_row.transaction_date < *first) {
                number.first_date = Some(row.bank_row.transaction_date.clone());
            }
            let is_new = shown.statuses[id].open().is_some_and(|open| open.same_row().is_none());
            if is_new && matches!(self.outcome(id, &links), Outcome::BeforeOpening(_)) {
                number.before_opening += 1;
            }
        }
        let view = ImportView {
            token,
            bank: self.bank,
            files: self.files.iter().map(|file| file.name.clone()).collect(),
            accounts,
            numbers,
            groups,
            review: Some(review),
        };
        self.shown = shown;
        self.shown_openings = openings;
        self.forget_lost_answers();
        Ok(view)
    }

    fn forget_lost_answers(&mut self) {
        for (row_id, saved) in &mut self.overlap_answers {
            let shown = self.shown.status(*row_id).and_then(RowStatus::open).and_then(OpenRow::same_row);
            if saved.same_row() != shown {
                saved.ask_again();
            }
        }
    }

    pub fn save_accounts(&mut self, conn: &mut Connection, choices: &AccountChoices) -> Res<()> {
        let before = self.number_links.clone();
        let saved = self.choose_accounts(conn, choices);
        if saved.is_err() {
            self.number_links = before;
        }
        saved
    }

    fn choose_accounts(&mut self, conn: &mut Connection, choices: &AccountChoices) -> Res<()> {
        let chosen = self.number_choices(conn, &choices.numbers)?;
        self.number_links.extend(chosen);
        let tx = conn.transaction().map_err(err)?;
        let group_accounts = self.save_group_choices(&tx, &choices.groups)?;
        tx.commit().map_err(err)?;
        self.group_accounts.extend(group_accounts);
        Ok(())
    }

    fn number_choices(&self, conn: &Connection, choices: &[NumberChoice]) -> Res<Vec<(usize, Option<i64>)>> {
        let links = self.links(conn)?;
        let numbers = self.number_views(&links);
        let mut others = self.number_links.clone();
        others.retain(|number_id, _| !choices.iter().any(|choice| choice.number_id == *number_id));
        let accounts = self.accounts_with(conn, &others)?;
        let mut chosen_numbers = HashSet::new();
        let mut chosen_accounts = HashSet::new();
        for choice in choices {
            let number = numbers.get(choice.number_id).ok_or_else(invalid_choice)?;
            if is_locked(&find_link(conn, &self.numbers[number.id])?) || !chosen_numbers.insert(choice.number_id) {
                return Err(invalid_choice());
            }
            if let Some(account_id) = choice.account_id {
                let account = accounts.iter().find(|account| account.id == account_id).ok_or("import_account_unavailable")?;
                if account.last_four.is_some() {
                    return Err(format!("account_has_number|{}", account.name));
                }
                if !number.currencies.is_empty() && !number.currencies.contains(&account.currency) {
                    return Err(format!("import_account_currency|{}", account.name));
                }
                if !chosen_accounts.insert(account_id) {
                    return Err("import_account_repeated".into());
                }
            }
        }
        Ok(choices.iter().map(|choice| (choice.number_id, choice.account_id)).collect())
    }

    fn save_group_choices(&self, conn: &Connection, choices: &[GroupChoice]) -> Res<HashMap<usize, i64>> {
        let links = self.links(conn)?;
        let mut accounts = HashMap::new();
        for choice in choices {
            if choice.group_id >= self.groups.len() || accounts.insert(choice.group_id, choice.account_id).is_some() {
                return Err(invalid_choice());
            }
        }
        let mut remembered = read_row_accounts(conn)?;
        for (group, account_id) in &accounts {
            if !self.group_choices(*group, &links).iter().any(|account| account.id == *account_id) {
                return Err(invalid_choice());
            }
            remembered.insert(self.group_key(*group), *account_id);
        }
        if !accounts.is_empty() {
            save_row_accounts(conn, &remembered)?;
        }
        Ok(accounts)
    }

    pub fn hidden_rows(&self, conn: &Connection) -> Res<Vec<HiddenRow>> {
        let links = self.links(conn)?;
        let hidden = self.shown.statuses.iter().enumerate().filter_map(|(id, status)| match status {
            RowStatus::Repeated(Some(stored)) => Some((id, stored)),
            _ => None,
        });
        let view = |(id, stored): (usize, &StoredRow)| {
            let row = self.row_view(id, &links, &self.shown.statuses);
            let reason = if stored.skipped { HiddenReason::Skipped } else { HiddenReason::Deleted };
            HiddenRow { reason, can_restore: row.problem.is_none(), row }
        };
        Ok(hidden.map(view).collect())
    }

    pub fn restore_row(&mut self, conn: &Connection, row_id: usize, restored: bool, today: &str) -> Res<()> {
        match (self.shown.status(row_id), restored) {
            (Some(RowStatus::Repeated(Some(stored))), true) => {
                let stored = stored.clone();
                let can_restore = self.row_view(row_id, &self.links(conn)?, &self.shown.statuses).problem.is_none();
                self.ensure_current(conn, today)?;
                if !can_restore {
                    return Err(invalid_choice());
                }
                self.restored.insert(row_id, stored);
            }
            (Some(RowStatus::Open { restores: Some(_), .. }), false) => {
                self.ensure_current(conn, today)?;
                self.restored.remove(&row_id);
            }
            _ => return Err(invalid_choice()),
        }
        Ok(())
    }

    pub fn answer_overlap(&mut self, conn: &Connection, row_id: usize, answer: Option<OverlapAnswer>, today: &str) -> Res<()> {
        let overlap = self.shown.status(row_id).and_then(RowStatus::open).and_then(|open| open.overlap.as_ref()).ok_or_else(invalid_choice)?;
        let rows = overlap.rows.clone();
        if matches!(answer, Some(OverlapAnswer::SameTransaction { row_id }) if !overlap.allows_same(row_id)) {
            return Err(invalid_choice());
        }
        self.ensure_current(conn, today)?;
        self.overlap_answers.insert(row_id, Overlap { rows, answer });
        Ok(())
    }

    pub fn change_row_account(&mut self, conn: &Connection, row_id: usize, account_id: i64, today: &str) -> Res<()> {
        let links = self.links(conn)?;
        let Some(Owner::Group(group)) = self.rows.get(row_id).map(|row| row.owner) else { return Err(invalid_choice()) };
        if !self.group_choices(group, &links).iter().any(|account| account.id == account_id) {
            return Err(invalid_choice());
        }
        self.ensure_current(conn, today)?;
        self.row_accounts.insert(row_id, account_id);
        Ok(())
    }
}
