CREATE TABLE vehicle_readings (
    id INTEGER PRIMARY KEY,
    asset_id INTEGER NOT NULL REFERENCES assets(id),
    date TEXT NOT NULL,
    odometer_km INTEGER NOT NULL CHECK (odometer_km BETWEEN 0 AND 2000000),
    UNIQUE (asset_id, date)
);

ALTER TABLE assets ADD COLUMN created_at TEXT;
