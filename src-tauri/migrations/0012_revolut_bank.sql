CREATE TABLE import_batches_new (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    bank TEXT NOT NULL CHECK (bank IN ('erste', 'alior', 'pekao', 'revolut')),
    files TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

INSERT INTO import_batches_new (id, bank, files, created_at)
SELECT id, bank, files, created_at FROM import_batches ORDER BY id;

DELETE FROM sqlite_sequence WHERE name = 'import_batches_new';
INSERT INTO sqlite_sequence (name, seq) SELECT 'import_batches_new', seq FROM sqlite_sequence WHERE name = 'import_batches';

CREATE TABLE import_rows_new (
    id INTEGER PRIMARY KEY,
    batch_id INTEGER NOT NULL REFERENCES import_batches(id),
    bank TEXT NOT NULL CHECK (bank IN ('erste', 'alior', 'pekao', 'revolut')),
    account_id INTEGER NOT NULL REFERENCES accounts(id),
    account_number TEXT NOT NULL,
    row_key TEXT NOT NULL,
    booking_date TEXT NOT NULL,
    transaction_date TEXT NOT NULL,
    amount INTEGER NOT NULL,
    currency TEXT NOT NULL,
    counterparty TEXT NOT NULL DEFAULT '',
    counterparty_number TEXT NOT NULL DEFAULT '',
    title TEXT NOT NULL DEFAULT '',
    raw TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('created', 'linked', 'refund', 'skipped')),
    counted INTEGER NOT NULL DEFAULT 1 CHECK (counted IN (0, 1)),
    transaction_id INTEGER REFERENCES transactions(id) ON DELETE SET NULL,
    refund_id INTEGER REFERENCES refunds(id) ON DELETE SET NULL
);

INSERT INTO import_rows_new (id, batch_id, bank, account_id, account_number, row_key, booking_date, transaction_date, amount, currency,
                             counterparty, counterparty_number, title, raw, status, counted, transaction_id, refund_id)
SELECT id, batch_id, bank, account_id, account_number, row_key, booking_date, transaction_date, amount, currency,
       counterparty, counterparty_number, title, raw, status, counted, transaction_id, refund_id
FROM import_rows ORDER BY id;

DROP TABLE import_rows;
DROP TABLE import_batches;
ALTER TABLE import_batches_new RENAME TO import_batches;
ALTER TABLE import_rows_new RENAME TO import_rows;

CREATE INDEX idx_import_rows_account ON import_rows(account_id);
CREATE INDEX idx_import_rows_key ON import_rows(account_number, row_key);
CREATE INDEX idx_import_rows_batch ON import_rows(batch_id);
CREATE INDEX idx_import_rows_transaction ON import_rows(transaction_id);
CREATE INDEX idx_import_rows_refund ON import_rows(refund_id);
