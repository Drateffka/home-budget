use super::{Code, DAMAGED};

const MAX_DEPTH: usize = 100;
const SPACES: [char; 4] = [' ', '\t', '\r', '\n'];
const QUOTES: [char; 2] = ['"', '\''];

#[derive(Clone, Copy)]
pub struct Tag<'a> {
    pub name: &'a str,
    pub attributes: &'a str,
}

impl<'a> Tag<'a> {
    pub fn attribute(&self, name: &str) -> Result<Option<&'a str>, Code> {
        self.find(|key| key == name)
    }

    pub fn attribute_with_any_prefix(&self, name: &str) -> Result<Option<&'a str>, Code> {
        self.find(|key| key == name || key.strip_suffix(name).is_some_and(|prefix| prefix.ends_with(':')))
    }

    fn find(&self, is_wanted: impl Fn(&str) -> bool) -> Result<Option<&'a str>, Code> {
        let mut found = None;
        let mut rest = self.attributes.trim_start_matches(SPACES);
        while !rest.is_empty() {
            let (key, after_key) = split(rest, "=")?;
            let key = key.trim_end_matches(SPACES);
            let quoted = after_key.trim_start_matches(SPACES);
            let quote = quoted.chars().next().filter(|first| QUOTES.contains(first)).ok_or(DAMAGED)?;
            let (value, after_value) = quoted[1..].split_once(quote).ok_or(DAMAGED)?;
            if key.is_empty() || key.contains(SPACES) || key.contains(QUOTES) {
                return Err(DAMAGED);
            }
            if is_wanted(key) && found.replace(value).is_some() {
                return Err(DAMAGED);
            }
            rest = after_value.trim_start_matches(SPACES);
        }
        Ok(found)
    }
}

pub fn scan<'a>(text: &'a str, mut on_start: impl FnMut(Tag<'a>) -> Result<(), Code>) -> Result<(), Code> {
    if text.chars().any(|char| char < ' ' && !SPACES.contains(&char)) {
        return Err(DAMAGED);
    }
    let mut open = Vec::new();
    let mut rest = text;
    while let Some((_, markup)) = rest.split_once('<') {
        if let Some(comment) = markup.strip_prefix("!--") {
            if comment.starts_with('>') || comment.starts_with("->") {
                return Err(DAMAGED);
            }
            rest = split(comment, "-->")?.1;
        } else if let Some(data) = markup.strip_prefix("![CDATA[") {
            rest = split(data, "]]>")?.1;
        } else if let Some(instruction) = markup.strip_prefix('?') {
            let (instruction, after) = split(instruction, "?>")?;
            check_instruction(instruction)?;
            rest = after;
        } else {
            let (tag, after) = split_tag(markup)?;
            rest = after;
            if let Some(name) = tag.strip_prefix('/') {
                if open.pop() != Some(name.trim_end_matches(SPACES)) {
                    return Err(DAMAGED);
                }
                continue;
            }
            let content = tag.strip_suffix('/');
            let is_closed = content.is_some();
            let content = content.unwrap_or(tag);
            let (name, attributes) = content.split_at(content.find(SPACES).unwrap_or(content.len()));
            if name.is_empty() || name.contains(['!', '/', '=']) || name.contains(QUOTES) || open.len() == MAX_DEPTH {
                return Err(DAMAGED);
            }
            on_start(Tag { name: name.split_once(':').map_or(name, |(_, local)| local), attributes })?;
            if !is_closed {
                open.push(name);
            }
        }
    }
    if open.is_empty() { Ok(()) } else { Err(DAMAGED) }
}

pub fn decode(value: &str) -> Result<String, Code> {
    let mut decoded = String::new();
    let mut rest = value;
    while let Some((before, reference)) = rest.split_once('&') {
        let (entity, after) = split(reference, ";")?;
        decoded.push_str(before);
        decoded.push(match entity {
            "amp" => '&',
            "lt" => '<',
            "gt" => '>',
            "quot" => '"',
            "apos" => '\'',
            _ => numbered_char(entity).ok_or(DAMAGED)?,
        });
        rest = after;
    }
    decoded.push_str(rest);
    Ok(decoded)
}

fn numbered_char(entity: &str) -> Option<char> {
    let number = entity.strip_prefix('#')?;
    let code = match number.strip_prefix('x') {
        Some(hex) => u32::from_str_radix(hex, 16),
        None => number.parse(),
    };
    char::from_u32(code.ok()?)
}

fn split<'a>(text: &'a str, end: &str) -> Result<(&'a str, &'a str), Code> {
    text.split_once(end).ok_or(DAMAGED)
}

fn split_tag(markup: &str) -> Result<(&str, &str), Code> {
    let mut open_quote = None;
    for (index, byte) in markup.bytes().enumerate() {
        match (open_quote, byte) {
            (_, b'<') => return Err(DAMAGED),
            (None, b'>') => return Ok((&markup[..index], &markup[index + 1..])),
            (None, b'"' | b'\'') => open_quote = Some(byte),
            (Some(quote), _) if quote == byte => open_quote = None,
            _ => {}
        }
    }
    Err(DAMAGED)
}

fn check_instruction(instruction: &str) -> Result<(), Code> {
    let instruction = instruction.to_ascii_lowercase();
    let is_utf8 = match instruction.matches("encoding").count() {
        0 => true,
        1 => instruction.contains("encoding=\"utf-8\"") || instruction.contains("encoding='utf-8'"),
        _ => false,
    };
    if is_utf8 && !instruction.starts_with('>') { Ok(()) } else { Err(DAMAGED) }
}
