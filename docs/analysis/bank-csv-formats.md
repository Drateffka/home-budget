# Bank CSV formats (BBB-059)

The formats and import rules for the banks the app supports. Requirements: [features.md, "Bank import"](../spec/features.md). Decision: [ADR-0025](../decisions/ADR-0025-bank-import.md).

**All data in the examples is invented:** people, shops, dates, amounts, references and account numbers. The account numbers have a valid checksum. This document and the test files must not contain anyone's bank data, even anonymised.

Only what is described as known here should be relied on. A bank can change its format, so a file that does not match its bank's layout is refused with a clear message.

## Common to all three banks

- UTF-8, decimal comma, expenses negative, income positive. Windows-1250, CRLF, BOM and thousands separators are supported in case they appear.
- Account numbers can have spaces, a leading `'` or the `PL` prefix. They are compared without them.
- The bank and branch digits do not show who owns an account. Only numbers linked by the user are own accounts.
- Balances and row numbers in the files are not used.

## Erste

A ZIP with one CSV file per account, or a single CSV file. Separator `,`; fields with a comma are in double quotes. There are 9 columns, and the last one is empty because of the trailing comma. There is no header row.

```
2030-02-15,16-01-2030,'40 1090 0000 0000 0000 0000 0001,JAN TESTOWY UL. PRZYKLADOWA 1,PLN,"1000,00","939,50",2,
15-02-2030,14-02-2030,Zakup BLIK sklep.example ref:10000000001,sklep.example,13 1090 0000 0000 0000 0000 0002,"-40,50","939,50",1,
12-02-2030,10-02-2030,DOP. MC 111111******2222 PŁATNOŚĆ KARTĄ 20.00 PLN SKLEP TEST,,,"-20,00","980,00",2,
```

- **First line:** export date (`YYYY-MM-DD`), start date (`DD-MM-YYYY`), own account number, owner and address, currency, opening balance, closing balance, number of rows. The start date is not always the start of the requested period, so it is not used.
- **Rows:** booking date, transaction date (both `DD-MM-YYYY`), title, counterparty (can include an address), **the counterparty's account number** for both income and expenses, amount, balance, row number. The account number can be empty, for example for card payments, interest and in credit card files.
- Some titles have `ref:`, but there is no identifier in every row.
- Rows can be in a different order from the one used for the balance, and balances in credit card files may not add up.

## Alior

Separator `;`, 11 columns. The first line is the export filter, the second one has the column names.

```
Kryteria transakcji: Okres: 01-02-2030 - 15-02-2030;Typ transakcji: Uznania/Obciążenia;Produkty: 96249000000000000000000001, 69249000000000000000000002, 111111******3333
Data transakcji;Data księgowania;Nazwa nadawcy;Nazwa odbiorcy;Szczegóły transakcji;Kwota operacji;Waluta operacji;Kwota w walucie rachunku;Waluta rachunku;Numer rachunku nadawcy;Numer rachunku odbiorcy
14-02-2030;14-02-2030;Jan Testowy;Sklep Test;Płatność BLIK w internecie;-25,00;PLN;-25,00;PLN;96 2490 0000 0000 0000 0000 0001;
10-02-2030;12-02-2030;;;SKLEP TEST 123 MIASTO PL;-15,00;PLN;-15,00;PLN;;
```

- Dates are `DD-MM-YYYY`. "Produkty" can list full account numbers and masked card numbers.
- **Own account:** the sender's number when the amount is negative, the recipient's when it is positive.
- **Card payments and card refunds have no account number and no card number.** Masked cards in "Produkty" do not help to find the account.
- For BLIK payments the shop is in "Nazwa odbiorcy". It can be only a payment company.
- Double quotes can be ordinary characters.

## Pekao

Separator `;`, 11 columns. The first line has the column names.

```
Data księgowania;Data waluty;Nadawca / Odbiorca;Adres nadawcy / odbiorcy;Rachunek źródłowy;Rachunek docelowy;Tytułem;Kwota operacji;Waluta;Numer referencyjny;Typ operacji
12.02.2030;11.02.2030;Anna Przykladowa;;'46124000000000000000000001;'42114000000000000000000001;Przelew testowy;-30,00;PLN;'TEST0000000001;PRZELEW INTERNET
```

- Dates are `DD.MM.YYYY`. Both account numbers and the reference number start with `'`.
- **Own account:** the source account when the amount is negative, the target account when it is positive. The file has no list of own accounts. One file can have several accounts in different currencies.
- "Nadawca / Odbiorca" is the other side. It can be empty, for example for interest and tax.
- **Not confirmed:** whether reference numbers stay the same between exports, ordinary card payments, transfers between own accounts, thousands in amounts, and "Waluta" when it differs from the account currency.

## What the import must handle

- **Overlapping exports:** in the overlapping Erste and Alior exports that were checked, the compared data of booked rows stayed the same. This was not checked for Pekao. A changed row must still be caught as a possible duplicate.
- **Late rows:** only booked transactions seem to be exported. A card payment can appear later with a date inside a period that was already imported, so rows are never skipped by the date of the last import.
- **Export periods:** Erste selects rows by transaction date, Alior by booking date. Erste periods without an overlap can miss late card payments, so the app asks for the last 30 days each time. This was not checked for Pekao.
- **Identical rows:** two identical rows on one day are both real, so the number of rows is compared. This rule was not checked on bank files and needs invented test data.
- **Opposite rows:** a payment and its refund can have the same date and text, so the sign is part of the comparison. Card refunds are positive rows and can have no account number.
- **Transfers:** the two sides can be in files from different banks and can arrive in different imports. For an exchange between two accounts of one bank, the amounts differ, but the titles can be the same.
- **Credit card repayment:** the current account row can have the card's account number while the card row has no number. Booking dates can differ by several days, so transaction dates are compared.
- **Own accounts without a file** appear only as the other side. Their numbers can be added in the account form.
- **Rules (BBB-061):** depending on the bank and the payment type, the shop is in the title or in the counterparty. Titles can contain numbers that change every time.
- **Opening balance:** the app's balance includes movements before `opening_date`, so importing older rows would count them twice.
