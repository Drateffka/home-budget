CREATE TABLE refunds (
    id INTEGER PRIMARY KEY,
    transaction_id INTEGER NOT NULL REFERENCES transactions(id) ON DELETE CASCADE,
    date TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE refund_lines (
    refund_id INTEGER NOT NULL REFERENCES refunds(id) ON DELETE CASCADE,
    line_id INTEGER NOT NULL REFERENCES transaction_lines(id),
    amount INTEGER NOT NULL CHECK (amount > 0),
    PRIMARY KEY (refund_id, line_id)
);

CREATE TABLE refund_payouts (
    refund_id INTEGER NOT NULL REFERENCES refunds(id) ON DELETE CASCADE,
    account_id INTEGER NOT NULL REFERENCES accounts(id),
    amount INTEGER NOT NULL CHECK (amount > 0),
    received INTEGER NOT NULL CHECK (received > 0),
    PRIMARY KEY (refund_id, account_id)
);

DROP VIEW account_movements;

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

DROP VIEW line_values;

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

CREATE INDEX idx_refunds_transaction ON refunds(transaction_id);
CREATE INDEX idx_refunds_date ON refunds(date);
CREATE INDEX idx_refund_lines_line ON refund_lines(line_id);
CREATE INDEX idx_refund_payouts_account ON refund_payouts(account_id);
