use super::{Bank, Reject};

const WINDOWS_1250: &str = concat!(
    "€\u{fffd}‚\u{fffd}„…†‡\u{fffd}‰Š‹ŚŤŽŹ\u{fffd}‘’“”•–—\u{fffd}™š›śťžź",
    "\u{a0}ˇ˘Ł¤Ą¦§¨©Ş«¬\u{ad}®Ż°±˛ł´µ¶·¸ąş»Ľ˝ľż",
    "ŔÁÂĂÄĹĆÇČÉĘËĚÍÎĎĐŃŇÓÔŐÖ×ŘŮÚŰÜÝŢß",
    "ŕáâăäĺćçčéęëěíîďđńňóôőö÷řůúűüýţ˙"
);
const WINDOWS_1252_CONTROLS: &str = "€\u{fffd}‚ƒ„…†‡ˆ‰Š‹Œ\u{fffd}Ž\u{fffd}\u{fffd}‘’“”•–—˜™š›œ\u{fffd}žŸ";
const UNDEFINED: char = '\u{fffd}';

pub fn decode(bytes: &[u8]) -> Result<String, Reject> {
    decode_with(bytes, WINDOWS_1250.chars().collect())
}

pub fn decode_for(bank: Bank, bytes: &[u8]) -> Result<String, Reject> {
    match bank {
        Bank::Ubs => decode_with(bytes, WINDOWS_1252_CONTROLS.chars().chain((0xa0..=0xff).map(char::from)).collect()),
        _ => decode(bytes),
    }
}

fn decode_with(bytes: &[u8], upper_half: Vec<char>) -> Result<String, Reject> {
    if let Some(rest) = bytes.strip_prefix(b"\xef\xbb\xbf") {
        return std::str::from_utf8(rest).map(String::from).map_err(|_| Reject::file("bank_file_encoding"));
    }
    if let Ok(text) = std::str::from_utf8(bytes) {
        return Ok(text.to_string());
    }
    let text: String = bytes.iter().map(|&b| if b.is_ascii() { b as char } else { upper_half[usize::from(b) - 128] }).collect();
    if text.contains(UNDEFINED) { Err(Reject::file("bank_file_encoding")) } else { Ok(text) }
}

#[derive(Debug, PartialEq)]
pub struct Record {
    pub line: usize,
    pub fields: Vec<String>,
}

pub struct Records<'a> {
    rest: &'a str,
    line: usize,
    separator: char,
    quoting: bool,
}

impl<'a> Records<'a> {
    pub fn new(text: &'a str, first_line: usize, separator: char, quoting: bool) -> Records<'a> {
        Records { rest: text, line: first_line, separator, quoting }
    }

    fn field(&mut self) -> Option<String> {
        match self.rest.strip_prefix('"').filter(|_| self.quoting) {
            Some(rest) => {
                self.rest = rest;
                self.quoted_field()
            }
            None => Some(self.plain_field()),
        }
    }

    fn quoted_field(&mut self) -> Option<String> {
        let mut field = String::new();
        loop {
            let (part, rest) = self.rest.split_once('"')?;
            field.push_str(part);
            match rest.strip_prefix('"') {
                Some(rest) => {
                    field.push('"');
                    self.rest = rest;
                }
                None => {
                    self.rest = rest;
                    break;
                }
            }
        }
        self.line += field.matches('\n').count();
        let complete = self.rest.is_empty() || self.rest.starts_with([self.separator, '\n']) || self.rest.starts_with("\r\n");
        complete.then_some(field)
    }

    fn plain_field(&mut self) -> String {
        let end = self.rest.find([self.separator, '\n']).unwrap_or(self.rest.len());
        let (field, rest) = self.rest.split_at(end);
        self.rest = rest;
        if rest.starts_with('\n') { field.strip_suffix('\r').unwrap_or(field).to_string() } else { field.to_string() }
    }

    fn skip_line_end(&mut self) {
        if !self.rest.is_empty() {
            self.rest = self.rest.strip_prefix('\r').unwrap_or(self.rest);
            self.rest = self.rest.strip_prefix('\n').unwrap_or(self.rest);
            self.line += 1;
        }
    }
}

impl Iterator for Records<'_> {
    type Item = Result<Record, usize>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.rest.is_empty() {
            return None;
        }
        let line = self.line;
        let mut fields = Vec::new();
        loop {
            let Some(field) = self.field() else {
                self.rest = "";
                return Some(Err(line));
            };
            fields.push(field);
            match self.rest.strip_prefix(self.separator) {
                Some(rest) => self.rest = rest,
                None => break,
            }
        }
        self.skip_line_end();
        Some(Ok(Record { line, fields }))
    }
}

fn without_empty_lines_at_the_end(mut text: &str) -> &str {
    while let Some((before, last)) = text.rsplit_once('\n') {
        if !last.trim().is_empty() {
            return text;
        }
        text = before.strip_suffix('\r').unwrap_or(before);
    }
    if text.trim().is_empty() { "" } else { text }
}

fn read(text: &str, first_line: usize, separator: char, quoting: bool, columns: usize) -> Result<Vec<Record>, usize> {
    let mut records = Vec::new();
    for record in Records::new(without_empty_lines_at_the_end(text), first_line, separator, quoting) {
        let record = record?;
        if record.fields.len() != columns {
            return Err(record.line);
        }
        records.push(record);
    }
    Ok(records)
}

pub fn read_quoted(text: &str, separator: char, columns: usize) -> Result<Vec<Record>, Reject> {
    read(text, 1, separator, true, columns).map_err(|line| Reject::row("bank_row_columns", line))
}

pub fn read_with_optional_quotes(text: &str, first_line: usize, separator: char, columns: usize) -> Result<Vec<Record>, Reject> {
    let quoted = read(text, first_line, separator, true, columns);
    let plain = read(text, first_line, separator, false, columns);
    match (quoted, plain) {
        (Ok(quoted), Ok(plain)) => Ok(if quoted.len() == plain.len() { quoted } else { plain }),
        (Ok(records), Err(_)) | (Err(_), Ok(records)) => Ok(records),
        (Err(quoted_line), Err(plain_line)) => Err(Reject::row("bank_row_columns", quoted_line.max(plain_line))),
    }
}
