DROP VIEW account_movements;
DROP VIEW line_values;

CREATE TABLE transactions_new (
    id INTEGER PRIMARY KEY,
    kind TEXT NOT NULL CHECK (kind IN ('income', 'expense', 'transfer')),
    date TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    account_id INTEGER NOT NULL REFERENCES accounts(id),
    to_account_id INTEGER REFERENCES accounts(id),
    amount INTEGER NOT NULL CHECK (kind <> 'transfer' OR amount > 0),
    amount_to INTEGER,
    rate_to_base REAL NOT NULL,
    recurring_id INTEGER REFERENCES recurring_rules(id),
    import_batch_id INTEGER,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now')),
    CHECK ((kind = 'transfer') = (to_account_id IS NOT NULL))
);

INSERT INTO transactions_new (id, kind, date, description, account_id, to_account_id, amount, amount_to, rate_to_base, recurring_id, import_batch_id, created_at, updated_at)
SELECT id, kind, date, description, account_id, to_account_id, amount, amount_to, rate_to_base, recurring_id, import_batch_id, created_at, updated_at
FROM transactions ORDER BY id;

CREATE TABLE transaction_lines_new (
    id INTEGER PRIMARY KEY,
    transaction_id INTEGER NOT NULL REFERENCES transactions(id) ON DELETE CASCADE,
    amount INTEGER NOT NULL,
    category_id INTEGER REFERENCES categories(id),
    asset_id INTEGER REFERENCES assets(id),
    to_account_id INTEGER REFERENCES accounts(id),
    increases_asset_value INTEGER NOT NULL DEFAULT 0,
    goal_id INTEGER REFERENCES goals(id),
    fuel_litres REAL,
    odometer_km INTEGER,
    full_tank INTEGER
);

INSERT INTO transaction_lines_new (id, transaction_id, amount, category_id, asset_id, to_account_id, increases_asset_value, goal_id, fuel_litres, odometer_km, full_tank)
SELECT id, transaction_id, amount, category_id, asset_id, to_account_id, increases_asset_value, goal_id, fuel_litres, odometer_km, full_tank
FROM transaction_lines ORDER BY id;

DROP TABLE transaction_lines;
DROP TABLE transactions;
ALTER TABLE transactions_new RENAME TO transactions;
ALTER TABLE transaction_lines_new RENAME TO transaction_lines;

CREATE INDEX idx_transactions_date ON transactions(date);
CREATE INDEX idx_transactions_account ON transactions(account_id, date);
CREATE INDEX idx_transactions_to_account ON transactions(to_account_id, date);
CREATE INDEX idx_lines_transaction ON transaction_lines(transaction_id);
CREATE INDEX idx_lines_category ON transaction_lines(category_id);
CREATE INDEX idx_lines_asset ON transaction_lines(asset_id);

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
  AND l.amount <> COALESCE(r.refunded, 0);
