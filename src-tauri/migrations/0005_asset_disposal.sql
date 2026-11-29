ALTER TABLE assets ADD COLUMN disposal TEXT CHECK (disposal IN ('sold', 'handed_over'));
ALTER TABLE assets ADD COLUMN sale_price INTEGER;
ALTER TABLE assets ADD COLUMN sale_account_id INTEGER REFERENCES accounts(id);
ALTER TABLE assets ADD COLUMN sale_transaction_id INTEGER REFERENCES transactions(id);
ALTER TABLE assets ADD COLUMN disposal_note TEXT NOT NULL DEFAULT '';

UPDATE assets
SET disposal = 'handed_over', archived_at = substr(archived_at, 1, 10)
WHERE archived_at IS NOT NULL AND kind IN ('real_estate', 'other') AND role IN ('rental', 'own_use');
