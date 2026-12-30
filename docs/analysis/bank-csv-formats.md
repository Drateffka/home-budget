# Bank CSV formats (BBB-059)

The formats and import rules for the banks the app supports. Requirements: [features.md, "Bank import"](../spec/features.md). Decision: [ADR-0025](../decisions/ADR-0025-bank-import.md).

**All data in the examples is invented:** people, shops, dates, amounts, references and account numbers. The account numbers have a valid checksum. This document and the test files must not contain anyone's bank data, even anonymised.

Only what is described as known here should be relied on. A bank can change its format, so a file that does not match its bank's layout is refused with a clear message.

## Common to all three banks

- UTF-8, decimal comma, expenses negative, income positive. Windows-1250, CRLF, BOM and thousands separators are supported in case they appear.
- Account numbers can have spaces, a leading `'` or the `PL` prefix. They are compared without them.
- The bank and branch digits do not show who owns an account. Only numbers linked by the user are own accounts.
- Balances and row numbers in the files are not used, except for the UBS header balances (BBB-172).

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

## UBS

Added 2026-12-29 (BBB-168 to BBB-172, [ADR-0028](../decisions/ADR-0028-ubs-import.md)). Sources and what is only assumed: [ubs-import.md](ubs-import.md). There are two different layouts, one for accounts and one for credit cards. "Seen" below means seen in a small sample that had been opened in a spreadsheet program. "Public" means found in other people's parsers and their example files. No original file from the bank could be checked.

Common: separator `;`, decimal point. Column names depend on the e-banking language (English seen; German, French and Italian public) and changed over time, but the order of the columns is the same. UTF-8 with or without BOM, or Windows-1252 (public).

### Account

```
Account number:;0999 00000001.01M;
IBAN:;CH03 0099 9000 0000 0011 T;
From:;2030-02-01;
Until:;2030-02-28;
Opening balance:;1000.00;
Closing balance:;979.50;
Valued in:;CHF;
Numbers of transactions in this period:;2;

Trade date;Trade time;Booking date;Value date;Currency;Debit;Credit;Individual amount;Balance;Transaction no.;Description1;Description2;Description3;Footnotes;
2030-02-15;;2030-02-15;2030-02-15;CHF;-40.50;;;979.50;0000001TO0000001;"Jan Testowy;Teststrasse 1; 9999 Testdorf; CH";e-banking payment order;"Account no. IBAN: CH33 0099 9000 0000 0025 T; Costs: E-Banking domestic; Transaction no. 0000001TO0000001";;
2030-02-09;;2030-02-11;2030-02-11;CHF;;20.00;;1020.00;0000001GK0000002;Test Shop;Reversal UBS TWINT;"Reason for payment: Test; Transaction no. 0000001GK0000002";;
```

- **Seen:** eight information lines, an empty line, then the column names. 15 columns, the last one empty because of the trailing `;`. Dates are `YYYY-MM-DD`. Text with `;` is in double quotes.
- **Own account:** the IBAN in the second line. The account part of a Swiss IBAN can have letters.
- **Amount:** "Debit" is negative, "Credit" is positive, and only one of them is filled in.
- **Every row has a transaction number.** It is also repeated in Description3.
- **Texts:** Description1 is the other side: the name, then the address after the first `;`. Description2 is the type of payment. Description3 has the details, and for transfers the other side's IBAN after "Account no. IBAN:". TWINT rows have no IBAN and can have phone numbers.
- "Trade date" can be earlier than "Booking date".
- **Balances:** "Opening balance" + all transactions = "Closing balance", also with rows that are not booked yet (public: true for every example that had not been changed by hand). A transaction can have a "Trade date" before "From".
- **There is no category.**
- **Collective orders (public):** the row with the total has the dates and "Debit" or "Credit". Its payments are the rows right below it, with no dates, the amount only in "Individual amount", and **the same transaction number**. In every example checked, their sum equals the total. There can be only one payment.
- **Not booked yet (public):** "Booking date" is empty, while the other dates and the transaction number are there.
- **Other differences (public):** the information lines can end with more `;`, and the balances and dates there can be empty. Description2 of a debit card payment starts with the card's number and expiry date ("00000000-0 02/30; Debit card payment"). Texts can have an extra pair of quotes. Amounts might have `'` between thousands. An older layout has one amount column and 13 names.

### Credit card

```
sep=;
Account number;Card number;Account/Cardholder;Purchase date;Booking text;Sector;Amount;Original currency;Rate;Currency;Debit;Credit;Booked
0000 0000 0001;0000 00XX XXXX 0002;JAN TESTOWY;14.02.2030;TEST BAR                 ZUERICH      CHE;Restaurants;18.50;CHF;;CHF;18.50;;15.02.2030
0000 0000 0001;0000 00XX XXXX 0002;JAN TESTOWY;14.02.2030;1.50% CHF SURCHARGE ABROAD;;0.28;CHF;;CHF;0.28;;15.02.2030
```

- **Seen:** the line `sep=;`, then the column names. 13 columns. Dates are `DD.MM.YYYY` (public: also without leading zeros).
- **Own account:** "Account number", which is not an IBAN. The card number is partly hidden.
- **Amount:** "Debit" is an expense and is **positive**, unlike in the account file. "Amount" is in the original currency, "Debit" and "Credit" in the account's currency.
- **"Sector" is the bank's category of the shop.** It can be empty, for example for a surcharge. Names are detailed ("Duty free shop"; public: "Package stores - beer").
- Booking text is the shop, the place and the country, padded with spaces. There is no transaction number.
- The booking text has fixed places: 25 characters for the shop, 13 for the place and 3 for the country. Fees do not have this form.
- **Public:** the file ends with an empty line and summary lines, which have no account number ("Total per currency", "Total card bookings"). A payment that is not booked yet has no "Debit", "Credit" or "Booked". A balance carried over from before can be a row without a card number and without "Booked".
- **Not known:** the row for paying off the card, and a refund. A refund is assumed to have its amount in "Credit".

### Overview export

**Public, one source only:** a third export with the columns transaction date, account or card number, description, income or expense, amount, currency and **category**. It is comma-separated, with every cell in quotes. It would give categories also for accounts, but it has no transaction numbers and no other side's IBAN, so repeated rows and transfers would be recognised less reliably.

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
