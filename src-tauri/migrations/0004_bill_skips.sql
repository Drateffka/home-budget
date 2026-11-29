CREATE TABLE bill_skips (
    schedule_id INTEGER NOT NULL REFERENCES bill_schedules(id) ON DELETE CASCADE,
    period TEXT NOT NULL,
    PRIMARY KEY (schedule_id, period)
);
