DROP VIEW line_values;

CREATE TABLE categories_new (
    id INTEGER PRIMARY KEY,
    kind TEXT NOT NULL CHECK (kind IN ('income', 'expense')),
    expense_class TEXT CHECK (expense_class IN ('operating', 'capital')),
    name TEXT NOT NULL,
    parent_id INTEGER REFERENCES categories(id),
    sort_order INTEGER NOT NULL DEFAULT 0,
    archived_at TEXT,
    scope TEXT NOT NULL DEFAULT 'general' CHECK (scope IN ('general', 'property', 'property_group', 'vehicle', 'vehicle_group')),
    fuel INTEGER NOT NULL DEFAULT 0 CHECK (fuel IN (0, 1))
);

INSERT INTO categories_new (id, kind, expense_class, name, parent_id, sort_order, archived_at, scope, fuel)
SELECT id, kind, expense_class, name, parent_id, sort_order, archived_at, scope, fuel
FROM categories ORDER BY id;

DROP TABLE categories;
ALTER TABLE categories_new RENAME TO categories;

CREATE UNIQUE INDEX idx_categories_fuel ON categories(fuel) WHERE fuel = 1;

ALTER TABLE vehicle_reminders ADD COLUMN acknowledged_status TEXT CHECK (acknowledged_status IN ('upcoming', 'overdue'));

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
