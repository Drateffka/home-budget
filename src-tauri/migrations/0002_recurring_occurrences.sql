CREATE TABLE recurring_occurrences (
    rule_id INTEGER NOT NULL REFERENCES recurring_rules(id) ON DELETE CASCADE,
    date TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('created', 'skipped')),
    transaction_id INTEGER REFERENCES transactions(id) ON DELETE SET NULL,
    PRIMARY KEY (rule_id, date)
);
