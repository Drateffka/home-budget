use super::numbers::masked_text;

pub fn single_spaces(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn comparable(text: &str) -> String {
    single_spaces(&text.to_lowercase())
}

pub fn description(counterparty: &str, title: &str) -> String {
    if comparable(title).contains(&comparable(counterparty)) {
        single_spaces(title)
    } else if title.trim().is_empty() {
        single_spaces(counterparty)
    } else {
        format!("{} - {}", single_spaces(counterparty), single_spaces(title))
    }
}

pub fn masked_description(counterparty: &str, title: &str) -> String {
    masked_text(&description(&masked_text(counterparty), &masked_text(title)))
}
