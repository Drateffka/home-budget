use super::Bank;
use super::numbers;
use super::revolut;
use super::ubs;
use super::parsers::BankRow;
use super::text;
use serde_json::json;

const ALIOR_SENDER: usize = 2;
const ALIOR_RECIPIENT: usize = 3;
const PEKAO_ADDRESS: usize = 3;
const PEKAO_OPERATION_TYPE: usize = 10;

pub fn without_quotes(field: &str) -> String {
    text::comparable(&field.replace('"', ""))
}

pub fn row_key(bank: Bank, row: &BankRow) -> String {
    let (code, booked, made, currency) = (bank.code(), &row.booking_date, &row.transaction_date, &row.currency);
    let other_number = numbers::comparable(&row.counterparty_number);
    let key = match bank {
        Bank::Erste => json!([
            code, booked, made, row.amount, currency,
            text::comparable(&row.title), text::comparable(&row.counterparty), other_number
        ]),
        Bank::Alior => {
            let operation = row.operation.as_ref().map(|operation| (operation.amount, &operation.currency));
            json!([
                code, booked, made, row.amount, currency, operation,
                without_quotes(&row.fields[ALIOR_SENDER]), without_quotes(&row.fields[ALIOR_RECIPIENT]), without_quotes(&row.title),
                other_number, row.own_number.is_some()
            ])
        }
        Bank::Pekao => match &row.reference {
            Some(reference) => json!([code, "reference", row.amount, currency, reference]),
            None => json!([
                code, "columns", booked, made, row.amount, currency,
                without_quotes(&row.counterparty), without_quotes(&row.fields[PEKAO_ADDRESS]), without_quotes(&row.title),
                without_quotes(&row.fields[PEKAO_OPERATION_TYPE]), other_number
            ]),
        },
        Bank::Revolut => json!([code, revolut::key(&row.fields)]),
        Bank::Ubs => ubs::key(row),
    };
    key.to_string()
}
