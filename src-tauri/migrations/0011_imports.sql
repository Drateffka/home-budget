DROP VIEW account_movements;
DROP VIEW line_values;
DROP TABLE import_profiles;

CREATE TABLE accounts_new (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    type TEXT NOT NULL CHECK (type IN ('current', 'credit_card', 'savings', 'cash', 'investment', 'loan')),
    loan_direction TEXT CHECK (loan_direction IN ('lent', 'borrowed')),
    counterparty TEXT,
    due_date TEXT,
    currency TEXT NOT NULL REFERENCES currencies(code),
    opening_balance INTEGER NOT NULL DEFAULT 0,
    opening_date TEXT NOT NULL,
    notes TEXT NOT NULL DEFAULT '',
    sort_order INTEGER NOT NULL DEFAULT 0,
    archived_at TEXT
);

INSERT INTO accounts_new (id, name, type, loan_direction, counterparty, due_date, currency, opening_balance, opening_date, notes, sort_order, archived_at)
SELECT id, name, type, loan_direction, counterparty, due_date, currency, opening_balance, opening_date, notes, sort_order, archived_at
FROM accounts ORDER BY id;

DROP TABLE accounts;

ALTER TABLE accounts_new RENAME TO accounts;

CREATE VIEW account_movements AS
SELECT account_id, date, amount AS delta FROM transactions WHERE kind = 'income'
UNION ALL
SELECT account_id, date, -amount FROM transactions WHERE kind IN ('expense', 'transfer')
UNION ALL
SELECT to_account_id, date, amount_to FROM transactions WHERE kind = 'transfer'
UNION ALL
SELECT l.to_account_id, t.date, l.amount
FROM transaction_lines l JOIN transactions t ON t.id = l.transaction_id
WHERE l.to_account_id IS NOT NULL
UNION ALL
SELECT p.account_id, r.date, p.received
FROM refund_payouts p JOIN refunds r ON r.id = p.refund_id;

CREATE VIEW line_values AS
SELECT
    l.id AS line_id,
    t.id AS transaction_id,
    t.date,
    substr(t.date, 1, 7) AS month,
    t.kind,
    l.category_id,
    c.kind AS category_kind,
    COALESCE(c.expense_class, 'operating') AS expense_class,
    c.scope AS category_scope,
    l.asset_id,
    l.increases_asset_value,
    l.amount - COALESCE(r.refunded, 0) AS amount,
    CAST(ROUND((l.amount - COALESCE(r.refunded, 0)) * t.rate_to_base) AS INTEGER) AS base_amount
FROM transaction_lines l
JOIN transactions t ON t.id = l.transaction_id
LEFT JOIN categories c ON c.id = l.category_id
LEFT JOIN (SELECT line_id, SUM(amount) AS refunded FROM refund_lines GROUP BY line_id) r ON r.line_id = l.id
WHERE t.kind IN ('income', 'expense') AND l.to_account_id IS NULL
  AND l.amount > COALESCE(r.refunded, 0);

CREATE TABLE bank_accounts (
    number TEXT PRIMARY KEY NOT NULL,
    account_id INTEGER UNIQUE REFERENCES accounts(id) ON DELETE CASCADE
);

CREATE TABLE import_batches (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    bank TEXT NOT NULL CHECK (bank IN ('erste', 'alior', 'pekao')),
    files TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE import_rows (
    id INTEGER PRIMARY KEY,
    batch_id INTEGER NOT NULL REFERENCES import_batches(id),
    bank TEXT NOT NULL CHECK (bank IN ('erste', 'alior', 'pekao')),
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

CREATE INDEX idx_import_rows_account ON import_rows(account_id);
CREATE INDEX idx_import_rows_key ON import_rows(account_number, row_key);
CREATE INDEX idx_import_rows_batch ON import_rows(batch_id);
CREATE INDEX idx_import_rows_transaction ON import_rows(transaction_id);
CREATE INDEX idx_import_rows_refund ON import_rows(refund_id);
