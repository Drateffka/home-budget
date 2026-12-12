ALTER TABLE categories ADD COLUMN fuel INTEGER NOT NULL DEFAULT 0 CHECK (fuel IN (0, 1));

CREATE UNIQUE INDEX idx_categories_fuel ON categories(fuel) WHERE fuel = 1;

CREATE TABLE vehicle_reminders_new (
    id INTEGER PRIMARY KEY,
    asset_id INTEGER NOT NULL REFERENCES assets(id),
    kind TEXT NOT NULL CHECK (kind IN ('insurance', 'inspection', 'oil_service', 'tyres', 'other')),
    title TEXT NOT NULL,
    due_date TEXT,
    due_odometer_km INTEGER CHECK (due_odometer_km >= 0),
    repeat_months INTEGER CHECK (repeat_months BETWEEN 1 AND 120),
    repeat_km INTEGER CHECK (repeat_km > 0),
    done_at TEXT,
    done_odometer_km INTEGER CHECK (done_odometer_km >= 0),
    previous_id INTEGER REFERENCES vehicle_reminders(id) ON DELETE SET NULL,
    notes TEXT NOT NULL DEFAULT '',
    CHECK (due_date IS NOT NULL OR due_odometer_km IS NOT NULL),
    CHECK (repeat_months IS NULL OR due_date IS NOT NULL),
    CHECK (repeat_km IS NULL OR due_odometer_km IS NOT NULL)
);

INSERT INTO vehicle_reminders_new (id, asset_id, kind, title, due_date, due_odometer_km, repeat_months, repeat_km, done_at)
SELECT id, asset_id, kind, title, due_date,
       CASE WHEN due_odometer_km < 0 THEN 0 ELSE due_odometer_km END,
       CASE WHEN due_date IS NOT NULL AND repeat_months BETWEEN 1 AND 120 THEN repeat_months END,
       CASE WHEN due_odometer_km IS NOT NULL AND repeat_km > 0 THEN repeat_km END,
       done_at
FROM vehicle_reminders
ORDER BY id;

DROP TABLE vehicle_reminders;

ALTER TABLE vehicle_reminders_new RENAME TO vehicle_reminders;

CREATE INDEX idx_vehicle_reminders_asset ON vehicle_reminders(asset_id, done_at);
