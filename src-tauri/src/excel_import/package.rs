use super::{Code, DAMAGED, ENCRYPTED, Limits, NOT_BUDGET, TOO_LARGE};
use std::collections::HashMap;
use std::io::{self, Cursor, Read};
use zip::ZipArchive;
use zip::result::ZipError;

const ZIP_START: &[u8] = b"PK\x03\x04";
const ZIP_DIRECTORY_ENTRY: &[u8] = b"PK\x01\x02";
const OLE_START: &[u8] = b"\xD0\xCF\x11\xE0\xA1\xB1\x1A\xE1";
const OLE_DIRECTORY_ENTRY_BYTES: usize = 128;
const OLE_ENCRYPTED_ENTRY: &str = "EncryptedPackage";

pub struct Package<'a> {
    archive: ZipArchive<Cursor<&'a [u8]>>,
    parts: HashMap<String, usize>,
}

impl<'a> Package<'a> {
    pub fn open(bytes: &'a [u8], limits: &Limits) -> Result<Self, Code> {
        if bytes.len() > limits.file_bytes {
            return Err(TOO_LARGE);
        }
        if bytes.starts_with(OLE_START) && is_encrypted_ole(bytes) {
            return Err(ENCRYPTED);
        }
        if !bytes.starts_with(ZIP_START) {
            return Err(NOT_BUDGET);
        }
        let directory_entries = bytes.windows(ZIP_DIRECTORY_ENTRY.len()).filter(|window| *window == ZIP_DIRECTORY_ENTRY);
        if directory_entries.take(limits.entries + 1).count() > limits.entries {
            return Err(TOO_LARGE);
        }
        let mut archive = ZipArchive::new(Cursor::new(bytes)).map_err(zip_code)?;
        let parts = part_indexes(&archive)?;
        check_unpacked_bytes(&mut archive, limits.unpacked_bytes)?;
        Ok(Package { archive, parts })
    }

    pub fn text(&mut self, path: &str) -> Result<Option<String>, Code> {
        if path.contains('\\') {
            return Err(DAMAGED);
        }
        let Some(&index) = self.parts.get(&path.to_ascii_lowercase()) else { return Ok(None) };
        let mut text = String::new();
        self.archive.by_index(index).map_err(zip_code)?.read_to_string(&mut text).map_err(|_| DAMAGED)?;
        Ok(Some(text))
    }
}

fn is_encrypted_ole(bytes: &[u8]) -> bool {
    let name: Vec<u8> = OLE_ENCRYPTED_ENTRY.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
    bytes.chunks(OLE_DIRECTORY_ENTRY_BYTES).any(|entry| entry.starts_with(&name))
}

fn zip_code(error: ZipError) -> Code {
    match error {
        ZipError::UnsupportedArchive(ZipError::PASSWORD_REQUIRED) => ENCRYPTED,
        _ => DAMAGED,
    }
}

fn part_indexes(archive: &ZipArchive<Cursor<&[u8]>>) -> Result<HashMap<String, usize>, Code> {
    let mut parts = HashMap::new();
    for (index, name) in archive.file_names().enumerate() {
        let name = name.map_err(zip_code)?.replace('\\', "/").to_ascii_lowercase();
        if parts.insert(name, index).is_some() {
            return Err(DAMAGED);
        }
    }
    if archive.has_duplicate_names() { Err(DAMAGED) } else { Ok(parts) }
}

fn check_unpacked_bytes(archive: &mut ZipArchive<Cursor<&[u8]>>, limit: u64) -> Result<(), Code> {
    let mut left = limit;
    for index in 0..archive.len() {
        let entry = archive.by_index(index).map_err(zip_code)?;
        let unpacked = io::copy(&mut entry.take(left + 1), &mut io::sink()).map_err(|_| DAMAGED)?;
        left = left.checked_sub(unpacked).ok_or(TOO_LARGE)?;
    }
    Ok(())
}
