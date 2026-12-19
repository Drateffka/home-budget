ALTER TABLE asset_valuations ADD COLUMN included_moves INTEGER NOT NULL DEFAULT 0;

UPDATE asset_valuations SET included_moves = (
    SELECT COALESCE(SUM(m.delta), 0) FROM assets a JOIN account_movements m ON m.account_id = a.account_id AND m.date = asset_valuations.date
    WHERE a.id = asset_valuations.asset_id
)
WHERE source = 'manual' AND asset_id IN (SELECT id FROM assets WHERE account_id IS NOT NULL);
