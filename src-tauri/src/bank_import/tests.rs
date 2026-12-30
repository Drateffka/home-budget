mod card_payoff;
mod categories;
mod duplicates;
mod files;
mod history;
pub(crate) mod household;
mod numbers;
mod opening;
mod parsers;
mod rates;
mod repeats;
mod reused_ids;
mod revolut;
mod row_key;
mod rules;
mod save;
pub(crate) mod session;
mod similar;
mod transfers;
mod ubs;
mod undo;

use super::parsers::{ParsedFile, parse};
use super::{Bank, Reject, csv};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

const ERSTE_OWN: &str = "40109000000000000000000001";
const ERSTE_OTHER: &str = "13109000000000000000000002";
const ALIOR_FIRST: &str = "96249000000000000000000001";
const ALIOR_SECOND: &str = "69249000000000000000000002";
const ALIOR_THIRD: &str = "42249000000000000000000003";
const PEKAO_FIRST: &str = "46124000000000000000000001";
const PEKAO_OTHER: &str = "42114000000000000000000001";
const GERMAN: &str = "DE09000000000000000001";
const DUTCH: &str = "NL69TEST0000000001";

const ERSTE_HEADER: &str =
    "2030-02-15,16-01-2030,'40 1090 0000 0000 0000 0000 0001,JAN TESTOWY UL. PRZYKLADOWA 1,PLN,\"1000,00\",\"939,50\",2,\n";
const ALIOR_HEADER: &str = "Data transakcji;Data księgowania;Nazwa nadawcy;Nazwa odbiorcy;Szczegóły transakcji;Kwota operacji;Waluta operacji;Kwota w walucie rachunku;Waluta rachunku;Numer rachunku nadawcy;Numer rachunku odbiorcy\n";
const PEKAO_HEADER: &str = "Data księgowania;Data waluty;Nadawca / Odbiorca;Adres nadawcy / odbiorcy;Rachunek źródłowy;Rachunek docelowy;Tytułem;Kwota operacji;Waluta;Numer referencyjny;Typ operacji\n";

fn erste(rows: &str) -> String {
    format!("{ERSTE_HEADER}{rows}")
}

fn alior(products: &str, rows: &str) -> String {
    format!("Kryteria transakcji: Okres: 01-02-2030 - 15-02-2030;Typ transakcji: Uznania/Obciążenia;Produkty: {products}\n{ALIOR_HEADER}{rows}")
}

fn pekao(rows: &str) -> String {
    format!("{PEKAO_HEADER}{rows}")
}

fn erste_row(title: &str, amount: &str) -> String {
    format!("15-02-2030,14-02-2030,{title},sklep.example,13 1090 0000 0000 0000 0000 0002,\"{amount}\",\"939,50\",1,\n")
}

fn alior_row(date: &str, amount: &str, sender: &str, recipient: &str) -> String {
    format!("{date};16-02-2030;Jan Testowy;Sklep Test;Zakup;{amount};PLN;{amount};PLN;{sender};{recipient}\n")
}

fn pekao_row(date: &str, amount: &str, currency: &str, source: &str, target: &str) -> String {
    format!("12.02.2030;{date};Anna Przykladowa;;'{source};'{target};Przelew testowy;{amount};{currency};'TEST0000000001;PRZELEW INTERNET\n")
}

fn parsed(bank: Bank, text: &str) -> ParsedFile {
    parse(bank, &csv::decode(text.as_bytes()).unwrap()).unwrap()
}

fn rejected(bank: Bank, text: &str) -> Reject {
    parse(bank, &csv::decode(text.as_bytes()).unwrap()).unwrap_err()
}

fn windows_1250(text: &str) -> Vec<u8> {
    let byte = |c| match c {
        'ą' => 0xb9,
        'ć' => 0xe6,
        'ę' => 0xea,
        'ł' => 0xb3,
        'Ł' => 0xa3,
        'ó' => 0xf3,
        'ś' => 0x9c,
        'ź' => 0x9f,
        'ż' => 0xbf,
        'Ś' => 0x8c,
        '\u{a0}' => 0xa0,
        c => u8::try_from(c).ok().filter(u8::is_ascii).unwrap(),
    };
    text.chars().map(byte).collect()
}

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let dir = std::env::temp_dir().join(format!("bbb-bank-import-{name}-{nanos}"));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}
