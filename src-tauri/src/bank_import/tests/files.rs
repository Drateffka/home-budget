use super::*;
use crate::bank_import::files::{MAX_BYTES, load, unzip};
use std::io::{Cursor, Write};
use std::path::Path;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

const LOCAL_HEADER: &[u8] = b"PK\x03\x04";
const CENTRAL_HEADER: &[u8] = b"PK\x01\x02";

fn zipped(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, content) in entries {
        writer.start_file(*name, SimpleFileOptions::default()).unwrap();
        writer.write_all(content).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn positions(bytes: &[u8], signature: &[u8]) -> Vec<usize> {
    bytes.windows(signature.len()).enumerate().filter(|(_, window)| *window == signature).map(|(position, _)| position).collect()
}

fn change_headers(bytes: &mut [u8], local_offset: usize, central_offset: usize, value: &[u8]) {
    for (signature, offset) in [(LOCAL_HEADER, local_offset), (CENTRAL_HEADER, central_offset)] {
        for position in positions(bytes, signature) {
            bytes[position + offset..position + offset + value.len()].copy_from_slice(value);
        }
    }
}

fn declare_size(bytes: &mut [u8], size: u32) {
    change_headers(bytes, 22, 24, &size.to_le_bytes());
}

fn write(dir: &Path, name: &str, content: &[u8]) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, content).unwrap();
    path
}

fn code(bytes: &[u8]) -> &'static str {
    unzip(bytes).unwrap_err().code
}

#[test]
fn every_csv_of_a_zip_is_read_and_other_files_are_ignored() {
    let dir = temp_dir("zip");
    let first = erste(&erste_row("Zakup", "-1,00"));
    let second = first.replace("'40 1090 0000 0000 0000 0000 0001", "13 1090 0000 0000 0000 0000 0002");
    let long_name = format!("{}.CSV", "x".repeat(150));
    let zip = zipped(&[
        ("../../outside_40109000000000000000000001.csv", first.as_bytes()),
        ("readme.txt", b"not a bank file"),
        ("folder.csv/", b""),
        (&long_name, &windows_1250(&second)),
    ]);
    let path = write(&dir, "historia_12345678.zip", &zip);
    let files = load(Bank::Erste, &[path.clone()]).unwrap();
    assert_eq!(files.iter().map(|file| file.numbers[0].as_str()).collect::<Vec<_>>(), [ERSTE_OWN, ERSTE_OTHER]);
    assert_eq!(files[0].name, "historia_5678.zip/outside_0001.csv");
    assert_eq!(files[0].rows, parsed(Bank::Erste, &first).rows);
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
    assert!(!dir.parent().unwrap().parent().unwrap().join("outside_40109000000000000000000001.csv").exists());

    for bank in [Bank::Alior, Bank::Pekao] {
        assert_eq!(load(bank, &[path.clone()]).unwrap_err(), "bank_file_type|historia_5678.zip");
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn bad_zips_have_separate_errors() {
    let csv = erste(&erste_row("Zakup", "-1,00"));
    let zip = zipped(&[("a.csv", csv.as_bytes())]);
    assert_eq!(unzip(&zip).unwrap(), [("a.csv".to_string(), csv.clone().into_bytes())]);

    assert_eq!(code(b""), "bank_zip_damaged");
    assert_eq!(code(csv.as_bytes()), "bank_zip_damaged");
    assert_eq!(code(&zip[..zip.len() / 2]), "bank_zip_damaged");
    let mut flipped = zip.clone();
    let data = LOCAL_HEADER.len() + 26 + "a.csv".len() + 20;
    flipped[data] ^= 0xff;
    assert_eq!(code(&flipped), "bank_zip_damaged");

    let mut locked = zip.clone();
    change_headers(&mut locked, 6, 8, &[1, 0]);
    assert_eq!(code(&locked), "bank_zip_password");

    assert_eq!(code(&zipped(&[])), "bank_zip_no_csv");
    assert_eq!(code(&zipped(&[("a.txt", b"x"), ("a.csv.txt", b"x")])), "bank_zip_no_csv");
}

#[test]
fn two_entries_with_one_name_are_refused_instead_of_losing_one() {
    let mut zip = zipped(&[("a.csv", b"first"), ("b.csv", b"second")]);
    change_headers(&mut zip, 30, 46, b"a.csv");
    assert_eq!(code(&zip), "bank_zip_damaged");
}

#[test]
fn only_the_macos_metadata_folder_is_skipped() {
    let dir = temp_dir("macos");
    let csv = erste(&erste_row("Zakup", "-1,00"));
    let metadata = b"macOS metadata";
    let with_metadata = zipped(&[("a.csv", csv.as_bytes()), ("__MACOSX/._a.csv", metadata)]);
    let path = write(&dir, "mac.zip", &with_metadata);
    let files = load(Bank::Erste, &[path]).unwrap();
    assert_eq!(files.iter().map(|file| file.name.as_str()).collect::<Vec<_>>(), ["mac.zip/a.csv"]);
    assert_eq!(files[0].rows, parsed(Bank::Erste, &csv).rows);
    assert_eq!(code(&zipped(&[("__MACOSX/._a.csv", metadata), ("__MACOSX/Export/b.csv", csv.as_bytes())])), "bank_zip_no_csv");

    for (name, shown) in [
        ("._a.csv", "._a.csv"),
        ("Export/._a.csv", "._a.csv"),
        ("Export/__MACOSX/a.csv", "a.csv"),
        ("__macosx/a.csv", "a.csv"),
        ("__MACOSX.csv", "__MACOSX.csv"),
        ("__MACOSX2/a.csv", "a.csv"),
        ("/__MACOSX/a.csv", "a.csv"),
        ("__MACOSX\\a.csv", "a.csv"),
    ] {
        let valid = zipped(&[("valid.csv", csv.as_bytes()), (name, csv.as_bytes())]);
        assert_eq!(load(Bank::Erste, &[write(&dir, "mac.zip", &valid)]).unwrap().len(), 2, "{name}");
        let invalid = zipped(&[("valid.csv", csv.as_bytes()), (name, metadata)]);
        let error = load(Bank::Erste, &[write(&dir, "mac.zip", &invalid)]).unwrap_err();
        assert_eq!(error, format!("bank_file_mismatch|mac.zip/{shown}"), "{name}");
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn two_skipped_entries_with_one_name_are_still_refused() {
    let csv = erste(&erste_row("Zakup", "-1,00"));
    let mut zip = zipped(&[("__MACOSX/a.csv", b"first"), ("__MACOSX/b.csv", b"second"), ("long-valid.csv", csv.as_bytes())]);
    for signature in [LOCAL_HEADER, CENTRAL_HEADER] {
        let offset = if signature == LOCAL_HEADER { 30 } else { 46 };
        for position in positions(&zip, signature).into_iter().take(2) {
            zip[position + offset..position + offset + 14].copy_from_slice(b"__MACOSX/a.csv");
        }
    }
    assert_eq!(code(&zip), "bank_zip_damaged");
}

#[test]
fn the_limit_counts_the_unpacked_bytes_of_the_whole_zip() {
    let part = vec![b'a'; MAX_BYTES / 2];
    let exact = zipped(&[("a.csv", &part), ("ignored.txt", &part), ("b.csv", &part)]);
    assert!(exact.len() < MAX_BYTES / 10);
    assert_eq!(unzip(&exact).unwrap().iter().map(|(_, bytes)| bytes.len()).sum::<usize>(), MAX_BYTES);
    assert_eq!(code(&zipped(&[("a.csv", &part), ("b.csv", &part), ("c.csv", b"x")])), "bank_zip_too_large");
}

#[test]
fn sizes_in_the_zip_headers_are_not_trusted() {
    let csv = erste(&erste_row("Zakup", "-1,00"));
    let mut small = zipped(&[("a.csv", csv.as_bytes())]);
    declare_size(&mut small, u32::MAX - 1);
    assert_eq!(unzip(&small).unwrap()[0].1, csv.as_bytes());
    declare_size(&mut small, 10);
    assert_eq!(code(&small), "bank_zip_damaged");

    let mut huge = zipped(&[("a.csv", &vec![b'a'; MAX_BYTES + 1])]);
    declare_size(&mut huge, u32::MAX - 1);
    assert_eq!(code(&huge), "bank_zip_too_large");
    declare_size(&mut huge, 10);
    assert_eq!(code(&huge), "bank_zip_damaged");
}

#[test]
fn plain_files_are_limited_too() {
    let dir = temp_dir("limit");
    let padded = |size: usize| {
        let mut text = erste("").into_bytes();
        text.resize(size, b'\n');
        text
    };
    let large = write(&dir, "large.csv", &padded(MAX_BYTES + 1));
    let half = write(&dir, "half.csv", &padded(MAX_BYTES / 2));
    let full = write(&dir, "full.csv", &padded(MAX_BYTES));
    assert_eq!(load(Bank::Erste, &[large]).unwrap_err(), "bank_file_too_large|large.csv");
    assert_eq!(load(Bank::Erste, &[half.clone(), half.clone()]).unwrap().len(), 2);
    assert_eq!(load(Bank::Erste, &[half, full]).unwrap_err(), "bank_files_too_large");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn one_wrong_file_stops_the_import_without_leaking_its_path_or_content() {
    let dir = temp_dir("secret-folder");
    let good = write(&dir, "good.csv", erste(&erste_row("Zakup", "-1,00")).as_bytes());
    let broken = write(&dir, "40109000000000000000000001.csv", erste(&erste_row("Tajny tytul", "secret-value")).as_bytes());
    let other = write(&dir, "other.CSV", alior(ALIOR_FIRST, "").as_bytes());
    let bad_zip = write(&dir, "bad.zip", b"secret-value");
    let inner = write(&dir, "inner.zip", &zipped(&[("secret-folder/a.csv", pekao("").as_bytes())]));
    let text = write(&dir, "a.txt", b"");
    let missing = dir.join("missing.csv");
    let folder = dir.join("folder.csv");
    std::fs::create_dir(&folder).unwrap();
    for (path, error) in [
        (broken, "bank_row_amount|2|0001.csv"),
        (other, "bank_file_other_bank|alior|other.CSV"),
        (bad_zip, "bank_zip_damaged|bad.zip"),
        (inner, "bank_file_other_bank|pekao|inner.zip/a.csv"),
        (text, "bank_file_type|a.txt"),
        (missing, "bank_file_unreadable|missing.csv"),
        (folder, "bank_file_unreadable|folder.csv"),
    ] {
        for paths in [[good.clone(), path.clone()], [path.clone(), good.clone()]] {
            assert_eq!(load(Bank::Erste, &paths).unwrap_err(), error);
        }
    }
    std::fs::remove_dir_all(dir).unwrap();
}
