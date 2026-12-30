use super::numbers::safe_file_name;
use super::parsers::{BankRow, ParsedFile, parse};
use super::ubs::Balances;
use super::{Bank, Reject, csv, revolut};
use crate::commands::Res;
use std::fs::File;
use std::io::{self, Cursor, Read};
use std::path::{Path, PathBuf};
use zip::ZipArchive;
use zip::result::ZipError;

pub const MAX_BYTES: usize = 20 * 1024 * 1024;
const MACOS_METADATA_FOLDER: &str = "__MACOSX/";

#[derive(Debug)]
pub struct ImportFile {
    pub name: String,
    pub numbers: Vec<String>,
    pub account_currency: Option<String>,
    pub rows: Vec<BankRow>,
    pub left_out: Vec<String>,
    pub balances: Option<Balances>,
}

pub fn extensions(bank: Bank) -> &'static [&'static str] {
    match bank {
        Bank::Erste => &["csv", "zip"],
        Bank::Alior | Bank::Pekao | Bank::Revolut | Bank::Ubs => &["csv"],
    }
}

pub fn load(bank: Bank, paths: &[PathBuf]) -> Res<Vec<ImportFile>> {
    let mut files = Vec::new();
    let mut total = 0;
    for path in paths {
        for (name, bytes) in read_sources(bank, path)? {
            total += bytes.len();
            if total > MAX_BYTES {
                return Err("bank_files_too_large".into());
            }
            let parsed = csv::decode_for(bank, &bytes).and_then(|text| parse(bank, &text)).map_err(|reject| reject.in_file(&name))?;
            let ParsedFile { numbers, account_currency, rows, left_out, balances } = parsed;
            files.push(ImportFile { name, numbers, account_currency, rows, left_out, balances });
        }
    }
    if bank == Bank::Revolut {
        revolut::link_exchanges(files.iter_mut().flat_map(|file| file.rows.iter_mut()));
    }
    Ok(files)
}

fn read_sources(bank: Bank, path: &Path) -> Res<Vec<(String, Vec<u8>)>> {
    let name = safe_file_name(&path.file_name().unwrap_or_default().to_string_lossy());
    let refuse = |code| Reject::file(code).in_file(&name);
    let extension = path.extension().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
    if !extensions(bank).contains(&extension.as_str()) {
        return Err(refuse("bank_file_type"));
    }
    let bytes = File::open(path)
        .and_then(|file| read_at_most(file, MAX_BYTES))
        .map_err(|_| refuse("bank_file_unreadable"))?
        .ok_or_else(|| refuse("bank_file_too_large"))?;
    if extension != "zip" {
        return Ok(vec![(name, bytes)]);
    }
    let entries = unzip(&bytes).map_err(|reject| reject.in_file(&name))?;
    Ok(entries.into_iter().map(|(entry, bytes)| (format!("{name}/{entry}"), bytes)).collect())
}

fn read_at_most(reader: impl Read, limit: usize) -> io::Result<Option<Vec<u8>>> {
    let mut bytes = Vec::new();
    reader.take(limit as u64 + 1).read_to_end(&mut bytes)?;
    Ok((bytes.len() <= limit).then_some(bytes))
}

fn zip_reject(error: ZipError) -> Reject {
    match error {
        ZipError::UnsupportedArchive(ZipError::PASSWORD_REQUIRED) => Reject::file("bank_zip_password"),
        _ => Reject::file("bank_zip_damaged"),
    }
}

pub fn unzip(bytes: &[u8]) -> Result<Vec<(String, Vec<u8>)>, Reject> {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).map_err(zip_reject)?;
    if archive.has_duplicate_names() {
        return Err(Reject::file("bank_zip_damaged"));
    }
    let mut files = Vec::new();
    let mut left = MAX_BYTES;
    for index in 0..archive.len() {
        let Some(name) = archive.name_for_index(index).transpose().map_err(zip_reject)?.map(String::from) else { continue };
        if name.starts_with(MACOS_METADATA_FOLDER) || !name.to_ascii_lowercase().ends_with(".csv") {
            continue;
        }
        let entry = archive.by_index(index).map_err(zip_reject)?;
        let content = read_at_most(entry, left)
            .map_err(|_| Reject::file("bank_zip_damaged"))?
            .ok_or_else(|| Reject::file("bank_zip_too_large"))?;
        left -= content.len();
        files.push((safe_file_name(&name), content));
    }
    if files.is_empty() { Err(Reject::file("bank_zip_no_csv")) } else { Ok(files) }
}
