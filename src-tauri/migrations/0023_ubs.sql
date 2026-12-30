CREATE TABLE import_batches_new (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    bank TEXT NOT NULL CHECK (bank IN ('erste', 'alior', 'pekao', 'revolut', 'ubs')),
    files TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    opening_changes TEXT NOT NULL DEFAULT '[]',
    converted_expenses TEXT NOT NULL DEFAULT '[]'
);

INSERT INTO import_batches_new (id, bank, files, created_at)
SELECT id, bank, files, created_at FROM import_batches ORDER BY id;

DELETE FROM sqlite_sequence WHERE name = 'import_batches_new';
INSERT INTO sqlite_sequence (name, seq) SELECT 'import_batches_new', seq FROM sqlite_sequence WHERE name = 'import_batches';

CREATE TABLE import_rows_new (
    id INTEGER PRIMARY KEY,
    batch_id INTEGER NOT NULL REFERENCES import_batches(id),
    bank TEXT NOT NULL CHECK (bank IN ('erste', 'alior', 'pekao', 'revolut', 'ubs')),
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
    refund_id INTEGER REFERENCES refunds(id) ON DELETE SET NULL,
    bank_category TEXT NOT NULL DEFAULT ''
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

CREATE TABLE bank_categories (
    bank TEXT NOT NULL,
    name TEXT NOT NULL,
    name_key TEXT NOT NULL,
    category_id INTEGER REFERENCES categories(id) ON DELETE CASCADE,
    PRIMARY KEY (bank, name_key)
);

CREATE TABLE trip_costs_new (
    id INTEGER PRIMARY KEY,
    trip_id INTEGER NOT NULL REFERENCES trips(id) ON DELETE CASCADE,
    date TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    category_id INTEGER REFERENCES categories(id),
    amount INTEGER NOT NULL CHECK (amount > 0),
    currency TEXT NOT NULL REFERENCES currencies(code),
    rate_to_base REAL NOT NULL,
    paid_by INTEGER REFERENCES trip_participants(id) ON DELETE SET NULL
);

INSERT INTO trip_costs_new (id, trip_id, date, description, category_id, amount, currency, rate_to_base, paid_by)
SELECT id, trip_id, date, description, category_id, amount, currency, rate_to_base, paid_by FROM trip_costs ORDER BY id;

DROP TABLE trip_costs;
ALTER TABLE trip_costs_new RENAME TO trip_costs;
CREATE INDEX trip_costs_trip ON trip_costs(trip_id);

CREATE TABLE trip_cost_lines (
    id INTEGER PRIMARY KEY,
    trip_cost_id INTEGER NOT NULL REFERENCES trip_costs(id) ON DELETE CASCADE,
    category_id INTEGER NOT NULL REFERENCES categories(id),
    amount INTEGER NOT NULL CHECK (amount > 0),
    sort_order INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX trip_cost_lines_cost ON trip_cost_lines(trip_cost_id);
CREATE INDEX trip_cost_lines_category ON trip_cost_lines(category_id);
