ALTER TABLE categories ADD COLUMN scope TEXT NOT NULL DEFAULT 'general' CHECK (scope IN ('general', 'property', 'property_group'));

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
    l.amount,
    CAST(ROUND(l.amount * t.rate_to_base) AS INTEGER) AS base_amount
FROM transaction_lines l
JOIN transactions t ON t.id = l.transaction_id
LEFT JOIN categories c ON c.id = l.category_id
WHERE t.kind IN ('income', 'expense') AND l.to_account_id IS NULL;
