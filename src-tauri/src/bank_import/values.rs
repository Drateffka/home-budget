use crate::dates;

const MAX_AMOUNT: i64 = 9_007_199_254_740_991;
const MINUS_SIGNS: [char; 2] = ['-', '\u{2212}'];
const WIDE_SPACES: [char; 2] = ['\u{a0}', '\u{202f}'];

#[derive(Clone, Copy)]
pub enum DateFormat {
    YearFirst,
    DayFirst(char),
}

pub fn parse_amount(cell: &str) -> Option<i64> {
    let text = cell.trim();
    let negative = text.strip_prefix(MINUS_SIGNS);
    let body = negative.or_else(|| text.strip_prefix('+')).unwrap_or(text).replace(WIDE_SPACES, " ");
    let (whole, cents) = split_decimals(&body)?;
    let minor = parse_whole(whole)?.checked_mul(100)?.checked_add(cents)?;
    if minor > MAX_AMOUNT {
        return None;
    }
    Some(if negative.is_some() { -minor } else { minor })
}

fn split_decimals(body: &str) -> Option<(&str, i64)> {
    let separator = if body.contains(',') { ',' } else { '.' };
    let separators = body.matches(separator).count();
    if separators == 0 || (separators > 1 && separator == '.') {
        return Some((body, 0));
    }
    let (whole, decimals) = body.split_once(separator)?;
    if !only_digits(decimals) {
        return None;
    }
    match decimals.len() {
        1 => Some((whole, decimals.parse::<i64>().ok()? * 10)),
        2 => Some((whole, decimals.parse().ok()?)),
        _ => None,
    }
}

fn parse_whole(text: &str) -> Option<i64> {
    let separator = if text.contains('.') { '.' } else { ' ' };
    let mut groups = text.split(separator);
    let first = groups.next()?;
    let others: Vec<&str> = groups.collect();
    let grouped_well = others.is_empty() || (first.len() <= 3 && others.iter().all(|group| group.len() == 3 && only_digits(group)));
    if !grouped_well || !only_digits(first) {
        return None;
    }
    format!("{first}{}", others.concat()).parse().ok()
}

fn only_digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}

pub fn parse_date(cell: &str, format: DateFormat) -> Option<String> {
    let separator = match format {
        DateFormat::YearFirst => '-',
        DateFormat::DayFirst(separator) => separator,
    };
    let parts: Vec<&str> = cell.trim().split(separator).collect();
    let [first, month, last] = parts[..] else { return None };
    let (year, day) = match format {
        DateFormat::YearFirst => (first, last),
        DateFormat::DayFirst(_) => (last, first),
    };
    if [(year, 4), (month, 2), (day, 2)].iter().any(|(part, length)| part.len() != *length || !only_digits(part)) {
        return None;
    }
    let (year, month, day): (i64, i64, i64) = (year.parse().ok()?, month.parse().ok()?, day.parse().ok()?);
    let exists = year > 0 && (1..=12).contains(&month) && (1..=dates::days_in_month(year, month)).contains(&day);
    exists.then(|| dates::format(year, month, day))
}

pub fn parse_currency(cell: &str) -> Option<String> {
    let code = cell.trim();
    (code.len() == 3 && code.bytes().all(|b| b.is_ascii_alphabetic())).then(|| code.to_ascii_uppercase())
}
