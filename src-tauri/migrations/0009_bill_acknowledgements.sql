CREATE TABLE bill_acknowledgements (
    schedule_id INTEGER NOT NULL REFERENCES bill_schedules(id) ON DELETE CASCADE,
    period TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('missing', 'unusual')),
    acknowledged_at TEXT NOT NULL DEFAULT (datetime('now')),
    PRIMARY KEY (schedule_id, period, status)
);
