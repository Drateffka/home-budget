CREATE TABLE investment_types (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    sort_order INTEGER NOT NULL DEFAULT 0
);

INSERT INTO investment_types (id, name, sort_order)
SELECT d.id, CASE WHEN (SELECT value FROM settings WHERE key = 'locale') = 'en' THEN d.en ELSE d.pl END, d.id
FROM (
    SELECT 1 AS id, 'Obligacje' AS pl, 'Bonds' AS en
    UNION ALL SELECT 2, 'Akcje', 'Shares'
    UNION ALL SELECT 3, 'ETF', 'ETF'
    UNION ALL SELECT 4, 'Fundusze', 'Funds'
    UNION ALL SELECT 5, 'Inne', 'Other'
) d;

ALTER TABLE assets ADD COLUMN investment_type_id INTEGER REFERENCES investment_types(id);
ALTER TABLE assets ADD COLUMN account_id INTEGER REFERENCES accounts(id);
CREATE UNIQUE INDEX idx_assets_account ON assets(account_id) WHERE account_id IS NOT NULL;
ALTER TABLE assets ADD COLUMN purchase_transaction_id INTEGER REFERENCES transactions(id);

INSERT INTO settings (key, value) SELECT 'module_budget', '1' WHERE EXISTS (SELECT 1 FROM budgets WHERE planned <> 0)
ON CONFLICT(key) DO UPDATE SET value = '1';
