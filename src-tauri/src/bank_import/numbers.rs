use crate::commands::{Res, err};
use rusqlite::{Connection, OptionalExtension, params};
use std::ops::RangeInclusive;

const POLISH_DIGITS: usize = 26;
const IBAN_LENGTHS: RangeInclusive<usize> = 15..=34;
const MASK: &str = "****";
const SHOWN_CHARS: usize = 4;
const GROUPED_DIGITS: usize = 20;
const TEXT_DIGITS: usize = 12;
const FILE_NAME_DIGITS: usize = 8;
const FILE_NAME_LENGTH: usize = 100;
const REVOLUT_PREFIX: &str = "REVOLUT:";
const UBS_CARD_PREFIX: &str = "UBSCARD:";

pub fn revolut_key(currency: &str) -> String {
    format!("{REVOLUT_PREFIX}{currency}")
}

fn revolut_currency(number: &str) -> Option<&str> {
    number.trim().strip_prefix(REVOLUT_PREFIX)
}

pub fn ubs_card_key(account_number: &str) -> String {
    let digits: String = account_number.chars().filter(char::is_ascii_digit).collect();
    format!("{UBS_CARD_PREFIX}{digits}")
}

pub fn is_ubs_card(number: &str) -> bool {
    number.trim().starts_with(UBS_CARD_PREFIX)
}

pub fn link_key(text: &str) -> Res<String> {
    if revolut_currency(text).is_some() || is_ubs_card(text) { Ok(text.trim().to_string()) } else { normalize(text) }
}

fn compact(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace() && *c != '\'').map(|c| c.to_ascii_uppercase()).collect()
}

pub fn comparable(text: &str) -> String {
    let compact = compact(text);
    compact.strip_prefix("PL").unwrap_or(&compact).to_string()
}

pub fn normalize(text: &str) -> Res<String> {
    let compact = compact(text);
    let polish = compact.strip_prefix("PL").unwrap_or(&compact);
    if polish.len() == POLISH_DIGITS && polish.bytes().all(|b| b.is_ascii_digit()) && valid_checksum("PL", polish) {
        return Ok(polish.to_string());
    }
    if !compact.starts_with("PL") && valid_iban(&compact) { Ok(compact) } else { Err("invalid_account_number".into()) }
}

fn valid_iban(iban: &str) -> bool {
    IBAN_LENGTHS.contains(&iban.len())
        && iban.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
        && iban.bytes().take(2).all(|b| b.is_ascii_uppercase())
        && valid_checksum(&iban[..2], &iban[2..])
}

fn valid_checksum(country: &str, rest: &str) -> bool {
    let (check, account) = rest.split_at(2);
    if !check.bytes().all(|b| b.is_ascii_digit()) || !("02"..="98").contains(&check) {
        return false;
    }
    let rearranged = account.chars().chain(country.chars()).chain(check.chars());
    let remainder = rearranged.filter_map(|c| c.to_digit(36)).fold(0, |sum, value| (if value < 10 { sum * 10 } else { sum * 100 } + value) % 97);
    remainder == 1
}

pub fn last_four(number: &str) -> String {
    if let Some(currency) = revolut_currency(number) {
        return currency.to_string();
    }
    let start = number.char_indices().rev().nth(SHOWN_CHARS - 1).map_or(0, |(index, _)| index);
    number[start..].to_string()
}

fn letters_and_digits<'a>(text: impl Iterator<Item = &'a char>) -> String {
    text.filter(|c| c.is_ascii_alphanumeric()).collect()
}

pub fn masked_number(cell: &str) -> String {
    if let Some(currency) = revolut_currency(cell) {
        return currency.to_string();
    }
    let chars: Vec<char> = cell.chars().collect();
    let compact = letters_and_digits(chars.iter());
    if compact.is_empty() { String::new() } else { format!("{MASK}{}", last_four(&compact)) }
}

pub fn masked_text(text: &str) -> String {
    mask(text, TEXT_DIGITS, MASK)
}

pub fn safe_file_name(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or_default();
    let printable: String = base.chars().filter(|c| !c.is_control()).collect();
    mask(&printable, FILE_NAME_DIGITS, "").chars().take(FILE_NAME_LENGTH).collect()
}

fn mask(text: &str, run_length: usize, mark: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut hidden = found_ranges(&chars, grouped_end);
    hidden.extend(found_ranges(&chars, |chars, start| run_end(chars, start, run_length)));
    hidden.extend(found_ranges(&chars, iban_end));
    hidden.sort_unstable();
    let mut masked = String::new();
    let mut copied = 0;
    let mut ranges = hidden.into_iter().peekable();
    while let Some((start, mut end)) = ranges.next() {
        while let Some((_, next_end)) = ranges.next_if(|(next_start, _)| *next_start < end) {
            end = end.max(next_end);
        }
        masked.extend(&chars[copied..start]);
        masked.push_str(mark);
        masked.push_str(&last_four(&letters_and_digits(chars[start..end].iter())));
        copied = end;
    }
    masked.extend(&chars[copied..]);
    masked
}

fn found_ranges(chars: &[char], end_of: impl Fn(&[char], usize) -> Option<usize>) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    let mut start = 0;
    while start < chars.len() {
        match end_of(chars, start) {
            Some(end) => {
                found.push((start, end));
                start = end;
            }
            None => start += 1,
        }
    }
    found
}

fn is_separator(c: char) -> bool {
    c.is_whitespace() || c.is_control() || matches!(c, '\'' | '-' | '_' | '.' | '/' | '\u{200b}' | '\u{feff}')
}

fn run_end(chars: &[char], start: usize, length: usize) -> Option<usize> {
    let digits = chars[start..].iter().take_while(|c| c.is_ascii_digit()).count();
    (digits >= length).then_some(start + digits)
}

fn grouped_end(chars: &[char], start: usize) -> Option<usize> {
    if !chars[start].is_ascii_digit() {
        return None;
    }
    let (mut digits, mut end) = (0, start);
    for (index, c) in chars.iter().enumerate().skip(start) {
        if c.is_ascii_digit() {
            digits += 1;
            end = index + 1;
        } else if !is_separator(*c) {
            break;
        }
    }
    (digits >= GROUPED_DIGITS).then_some(end)
}

fn iban_end(chars: &[char], start: usize) -> Option<usize> {
    let is_part = |index: usize| chars.get(index).is_some_and(|c| c.is_alphanumeric());
    let starts_a_word = start == 0 || !is_part(start - 1);
    let mut iban = String::new();
    let mut found = None;
    for (index, c) in chars.iter().enumerate().skip(start) {
        if !c.is_ascii_alphanumeric() {
            if iban.is_empty() || !is_separator(*c) {
                break;
            }
            continue;
        }
        iban.push(c.to_ascii_uppercase());
        let fits = match iban.len() {
            1 | 2 => c.is_ascii_alphabetic(),
            3 | 4 => c.is_ascii_digit(),
            length => length <= *IBAN_LENGTHS.end(),
        };
        if !fits {
            break;
        }
        let unbroken = index + 1 - start == iban.len();
        if valid_iban(&iban) && (unbroken || starts_a_word && !is_part(index + 1)) {
            found = Some(index + 1);
        }
    }
    found
}

pub fn saved_number(conn: &Connection, account_id: i64) -> Res<Option<String>> {
    let number: Option<String> =
        conn.query_row("SELECT number FROM bank_accounts WHERE account_id = ?1", params![account_id], |r| r.get(0)).optional().map_err(err)?;
    Ok(number.filter(|number| revolut_currency(number).is_none() && !is_ubs_card(number)))
}

pub fn is_saved(conn: &Connection, number: &str) -> Res<bool> {
    conn.query_row("SELECT EXISTS (SELECT 1 FROM bank_accounts WHERE number = ?1)", params![number], |r| r.get(0)).map_err(err)
}

pub fn link_number(conn: &Connection, number: &str, account_id: Option<i64>) -> Res<()> {
    conn.execute(
        "INSERT INTO bank_accounts (number, account_id) VALUES (?1, ?2) ON CONFLICT(number) DO UPDATE SET account_id = excluded.account_id",
        params![number, account_id],
    )
    .map_err(err)?;
    Ok(())
}

pub fn save_number(conn: &Connection, account_id: i64, text: &str) -> Res<()> {
    if text.trim().is_empty() {
        conn.execute("DELETE FROM bank_accounts WHERE account_id = ?1", params![account_id]).map_err(err)?;
        return Ok(());
    }
    let number = normalize(text)?;
    let other_account: Option<String> = conn
        .query_row(
            "SELECT a.name FROM bank_accounts b JOIN accounts a ON a.id = b.account_id WHERE b.number = ?1 AND a.id <> ?2",
            params![number, account_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(err)?;
    if let Some(name) = other_account {
        return Err(format!("account_number_taken|{name}"));
    }
    conn.execute("DELETE FROM bank_accounts WHERE account_id = ?1 AND number <> ?2", params![account_id, number]).map_err(err)?;
    link_number(conn, &number, Some(account_id))
}
