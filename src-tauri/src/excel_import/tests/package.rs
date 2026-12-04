use super::*;
use calamine::{Reader, Xlsx};
use std::io::Cursor;
use std::time::{SystemTime, UNIX_EPOCH};
use zip::CompressionMethod;
use zip::write::SimpleFileOptions;

const LOCAL_HEADER: &[u8] = b"PK\x03\x04";
const CENTRAL_HEADER: &[u8] = b"PK\x01\x02";
const EMPTY_ZIP: &[u8] = b"PK\x05\x06\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0";
const PHOTO: &str = "xl/media/photo.bin";

fn code(bytes: &[u8]) -> Code {
    workbook::read(bytes, &LIMITS).unwrap_err()
}

fn change_headers(bytes: &mut [u8], name: &str, local_offset: usize, central_offset: usize, value: &[u8]) {
    for position in positions(bytes, name.as_bytes()) {
        for (signature, name_offset, offset) in [(LOCAL_HEADER, 30, local_offset), (CENTRAL_HEADER, 46, central_offset)] {
            let Some(start) = position.checked_sub(name_offset) else { continue };
            if bytes[start..].starts_with(signature) {
                bytes[start + offset..start + offset + value.len()].copy_from_slice(value);
            }
        }
    }
}

fn rename(bytes: &mut [u8], from: &str, to: &str) {
    assert_eq!(from.len(), to.len());
    change_headers(bytes, from, 30, 46, to.as_bytes());
}

fn with_photo(size: usize) -> Parts {
    let mut parts = simple();
    parts.0.push((PHOTO.to_string(), vec![b'a'; size]));
    parts
}

fn unpacked_size(parts: &Parts) -> u64 {
    parts.0.iter().map(|(_, content)| content.len() as u64).sum()
}

#[test]
fn files_that_are_not_a_workbook_have_their_own_code() {
    for bytes in [b"".as_slice(), b"PK", b"just some text", EMPTY_ZIP] {
        assert_eq!(code(bytes), NOT_BUDGET);
    }
    let mut no_links = simple();
    no_links.remove(ROOT_LINKS);
    let mut no_workbook = simple();
    no_workbook.remove(WORKBOOK);
    let mut binary = simple().replacing(ROOT_LINKS, "workbook.xml", "workbook.bin");
    binary.set("xl/workbook.bin", "\u{1}\u{2}");
    for parts in [
        no_links,
        no_workbook,
        binary,
        simple().replacing(ROOT_LINKS, "/officeDocument\"", "/other\""),
        simple().replacing(WORKBOOK, "workbook", "document"),
        Parts::of(&[]),
    ] {
        assert_eq!(code(&parts.zip()), NOT_BUDGET);
    }
}

#[test]
fn password_protected_files_differ_from_old_xls_files() {
    let ole = |entry: &str| {
        let mut bytes = b"\xD0\xCF\x11\xE0\xA1\xB1\x1A\xE1".to_vec();
        bytes.resize(1024, 0);
        bytes.extend(entry.encode_utf16().flat_map(u16::to_le_bytes));
        bytes.resize(2048, 0);
        bytes
    };
    assert_eq!(code(&ole("EncryptedPackage")), ENCRYPTED);
    assert_eq!(code(&ole("Workbook")), NOT_BUDGET);
    assert_eq!(code(&ole("EncryptedPackage")[..8]), NOT_BUDGET);

    for name in [WORKBOOK, PHOTO] {
        let mut locked = with_photo(10).zip();
        change_headers(&mut locked, name, 6, 8, &[1, 0]);
        assert_eq!(code(&locked), ENCRYPTED);
    }
}

#[test]
fn damaged_zips_are_refused_even_when_the_entry_is_not_needed() {
    let valid = with_photo(1000).zip();
    for length in [4, 30, valid.len() / 2, valid.len() - 1] {
        assert_eq!(code(&valid[..length]), DAMAGED, "{length}");
    }
    assert_eq!(code(b"PK\x03\x04 and some text"), DAMAGED);
    for name in [FIRST_SHEET, PHOTO] {
        let mut wrong_checksum = valid.clone();
        change_headers(&mut wrong_checksum, name, 14, 16, &[1, 2, 3, 4]);
        assert_eq!(code(&wrong_checksum), DAMAGED, "{name}");
        for method in [9, 12, 14, 93, 99] {
            let mut unsupported = valid.clone();
            change_headers(&mut unsupported, name, 8, 10, &[method, 0]);
            assert_eq!(code(&unsupported), DAMAGED, "{name} {method}");
        }
    }
    let mut stored = with_photo(1000).zip_with(SimpleFileOptions::default().compression_method(CompressionMethod::Stored));
    assert!(workbook::read(&stored, &LIMITS).is_ok());
    let photo = positions(&stored, &[b'a'; 1000])[0];
    stored[photo] = b'b';
    assert_eq!(code(&stored), DAMAGED);
    assert!(workbook::read(&simple().zip_with(SimpleFileOptions::default().large_file(true)), &LIMITS).is_ok());
}

#[test]
fn names_that_calamine_could_mix_up_are_refused() {
    for (temporary, duplicate) in [
        ("xl/workbooX.xml", "xl/workbook.xml"),
        ("xl/workbooX.xml", "XL/Workbook.XML"),
        ("xl/workbooX.xml", "xl\\workbook.xml"),
        ("xl/media/photX.bin", "xl\\MEDIA/photo.bin"),
    ] {
        let mut parts = with_photo(10);
        parts.set(temporary, "<x/>");
        let mut zip = parts.zip();
        assert!(workbook::read(&zip, &LIMITS).is_ok());
        rename(&mut zip, temporary, duplicate);
        assert_eq!(code(&zip), DAMAGED, "{duplicate}");
    }
    let mut backslashes = simple().zip();
    rename(&mut backslashes, WORKBOOK, "xl\\workbook.xml");
    assert!(workbook::read(&backslashes, &LIMITS).is_ok());
    assert_eq!(code(&simple().replacing(ROOT_LINKS, "xl/workbook.xml", "xl\\workbook.xml").zip()), DAMAGED);
}

#[test]
fn both_readers_use_the_same_directory_when_there_is_extra_data() {
    let first = simple().zip();
    let second = simple().replacing(FIRST_SHEET, "12.5", "99").zip();
    let expected = workbook::read(&second, &LIMITS).unwrap();

    let after = [second.as_slice(), b"extra data after the ZIP"].concat();
    assert_eq!(workbook::read(&after, &LIMITS).as_ref(), Ok(&expected));
    let joined = [first.as_slice(), &second].concat();
    assert_eq!(workbook::read(&joined, &LIMITS).as_ref(), Ok(&expected));
    let parts_in_second = simple().0.len();
    assert_eq!(workbook::read(&joined, &Limits { entries: parts_in_second, ..LIMITS }).unwrap_err(), TOO_LARGE);

    assert_eq!(code(&[b"extra data before ".as_slice(), &second].concat()), NOT_BUDGET);
    assert_eq!(code(&[second.as_slice(), EMPTY_ZIP].concat()), NOT_BUDGET);
}

#[test]
fn unpacked_bytes_of_every_entry_are_counted_up_to_the_exact_limit() {
    let parts = with_photo(100_000);
    let zip = parts.zip();
    let exact = unpacked_size(&parts);
    assert!((zip.len() as u64) < exact / 10);
    let read_up_to = |bytes: &[u8], unpacked_bytes| workbook::read(bytes, &Limits { unpacked_bytes, ..LIMITS });
    assert!(read_up_to(&zip, exact).is_ok());
    assert_eq!(read_up_to(&zip, exact - 1).unwrap_err(), TOO_LARGE);
    assert_eq!(read_up_to(&zip, 0).unwrap_err(), TOO_LARGE);

    let mut declared_huge = zip.clone();
    change_headers(&mut declared_huge, PHOTO, 22, 24, &(u32::MAX - 1).to_le_bytes());
    assert!(read_up_to(&declared_huge, exact).is_ok());
    assert_eq!(read_up_to(&declared_huge, exact - 1).unwrap_err(), TOO_LARGE);
}

#[test]
fn an_unused_entry_that_lies_about_its_size_cannot_pass_the_limit() {
    let zip = with_photo(100_000).zip();
    let limits = Limits { unpacked_bytes: 50_000, ..LIMITS };
    assert_eq!(workbook::read(&zip, &limits).unwrap_err(), TOO_LARGE);
    for declared in [0_u32, 10, 40_000, 99_999] {
        let mut lying = zip.clone();
        change_headers(&mut lying, PHOTO, 22, 24, &declared.to_le_bytes());
        assert!(Xlsx::new(Cursor::new(lying.as_slice())).is_ok());
        let code = workbook::read(&lying, &limits).unwrap_err();
        assert!([TOO_LARGE, DAMAGED].contains(&code), "{declared}: {code}");
        assert_eq!(workbook::read(&lying, &LIMITS).unwrap_err(), DAMAGED);
    }
}

#[test]
fn entries_that_share_the_same_data_are_counted_separately() {
    let mut parts = with_photo(1000);
    parts.0.push(("xl/media/other.bin".to_string(), vec![b'a'; 1000]));
    let exact = unpacked_size(&parts);
    let mut zip = parts.zip();
    let photo_header = positions(&zip, PHOTO.as_bytes())[0] - 30;
    change_headers(&mut zip, "xl/media/other.bin", 30, 42, &(photo_header as u32).to_le_bytes());
    assert!(workbook::read(&zip, &Limits { unpacked_bytes: exact, ..LIMITS }).is_ok());
    assert_eq!(workbook::read(&zip, &Limits { unpacked_bytes: exact - 1, ..LIMITS }).unwrap_err(), TOO_LARGE);
}

#[test]
fn the_file_is_read_once_and_never_past_the_limit() {
    assert_eq!(read_at_most([1; 10].as_slice(), 10).unwrap().unwrap().len(), 10);
    assert_eq!(read_at_most([1; 11].as_slice(), 10).unwrap(), None);
    assert_eq!(read_at_most(io::repeat(1), 1000).unwrap(), None);

    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let dir = std::env::temp_dir().join(format!("bbb-excel-import-{nanos}"));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("secret-name.xlsx");
    std::fs::write(&path, simple().zip()).unwrap();
    let bytes = read_file(&path).unwrap();
    std::fs::write(&path, "changed").unwrap();
    std::fs::remove_file(&path).unwrap();
    assert_eq!(read_workbook(&bytes), read(&simple()));
    assert_eq!(read_file(&path).unwrap_err(), UNREADABLE);
    assert_eq!(read_file(&dir).unwrap_err(), UNREADABLE);

    let file = File::create(&path).unwrap();
    file.set_len(LIMITS.file_bytes as u64).unwrap();
    assert_eq!(read_file(&path).unwrap().len(), LIMITS.file_bytes);
    file.set_len(LIMITS.file_bytes as u64 + 1).unwrap();
    assert_eq!(read_file(&path).unwrap_err(), TOO_LARGE);
    drop(file);
    std::fs::remove_dir_all(dir).unwrap();
}
