use super::numbers::masked_text;
use super::session::Import;
use crate::commands::Res;
use crate::property_categories::folded;

const MIN_LETTERS: usize = 3;
const JOINING_WORD: &str = "-";
const NUMBER_LABEL: &str = "ref:";

pub(crate) fn prepared(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().filter(|word| *word != JOINING_WORD).collect();
    folded(&words.join(" "))
}

pub(crate) fn matched_text(counterparty: &str, title: &str) -> String {
    prepared(&format!("{counterparty} {title}"))
}

pub(crate) fn fragment(text: &str) -> Option<String> {
    let fragment = prepared(text);
    let letters = fragment.chars().filter(|c| c.is_alphabetic()).count();
    (letters >= MIN_LETTERS).then_some(fragment)
}

pub(crate) fn suggested_fragment(counterparty: &str, title: &str) -> Option<String> {
    let source = prepared(&masked_text(if counterparty.trim().is_empty() { title } else { counterparty }));
    let words: Vec<&str> = source.split(' ').collect();
    let original = matched_text(counterparty, title);
    let visible = prepared(&masked_text(&format!("{counterparty} {title}")));
    let is_safe = |text: &String| fragment(text).as_ref() == Some(text) && original.contains(text) && visible.contains(text);
    parts_without_numbers(without_bank_phrases(&words)).into_iter().find(is_safe)
}

fn parts_without_numbers(words: &[&str]) -> Vec<String> {
    let mut parts: Vec<Vec<&str>> = vec![Vec::new()];
    let mut is_after_label = false;
    for word in words {
        let may_change = is_after_label || word.starts_with(NUMBER_LABEL) || word.contains(|c: char| c.is_numeric() || c == '*');
        is_after_label = *word == NUMBER_LABEL;
        match parts.last_mut() {
            Some(part) if !may_change => part.push(word),
            _ => parts.push(Vec::new()),
        }
    }
    let trimmed = |part: Vec<&str>| {
        let text = part.join(" ");
        let text = text.trim_start_matches(|c: char| !c.is_alphabetic());
        text.trim_end_matches(|c: char| !c.is_alphabetic() && !matches!(c, '.' | ')')).to_string()
    };
    parts.into_iter().map(trimmed).collect()
}

fn without_bank_phrases<'a, 'b>(words: &'a [&'b str]) -> &'a [&'b str] {
    match words {
        ["dop." | "dop", "mc" | "visa", rest @ ..] => {
            let card = rest.iter().take_while(|word| is_card_number(word)).count();
            without_bank_phrases(&rest[card..])
        }
        ["platnosc", "karta", rest @ ..] => without_bank_phrases(without_amount(rest)),
        ["platnosc", "blik", "w", "internecie", rest @ ..] | ["zakup" | "platnosc", "blik", rest @ ..] => without_bank_phrases(rest),
        _ => words,
    }
}

fn is_card_number(word: &str) -> bool {
    word.contains(|c: char| c.is_ascii_digit() || c == '*') && word.chars().all(|c| c.is_ascii_digit() || matches!(c, '*' | 'x'))
}

fn without_amount<'a, 'b>(words: &'a [&'b str]) -> &'a [&'b str] {
    let is_number = |word: &str| word.starts_with(|c: char| c.is_ascii_digit()) && word.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | ','));
    let numbers = words.iter().take_while(|word| is_number(word)).count();
    let has_currency = words.get(numbers).is_some_and(|word| word.len() == 3 && word.chars().all(|c| c.is_ascii_alphabetic()));
    if numbers > 0 && has_currency { &words[numbers + 1..] } else { words }
}

pub fn find(import: &Import, row_id: usize, text: &str) -> Res<Option<Vec<usize>>> {
    if row_id >= import.row_count() {
        return Err("import_choice_invalid".into());
    }
    let Some(fragment) = fragment(text) else { return Ok(None) };
    let sign = import.bank_row(row_id).amount.signum();
    let is_similar = |id: &usize| *id != row_id && import.bank_row(*id).amount.signum() == sign && import.matched_text(*id).contains(&fragment);
    Ok(Some((0..import.row_count()).filter(is_similar).collect()))
}
