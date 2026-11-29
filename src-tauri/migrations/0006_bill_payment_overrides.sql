CREATE TABLE bill_payment_overrides (
    transaction_id INTEGER NOT NULL REFERENCES transactions(id) ON DELETE CASCADE,
    schedule_id INTEGER NOT NULL REFERENCES bill_schedules(id) ON DELETE CASCADE,
    period TEXT NOT NULL,
    PRIMARY KEY (transaction_id, schedule_id)
);
