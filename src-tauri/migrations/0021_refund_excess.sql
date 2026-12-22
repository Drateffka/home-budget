ALTER TABLE refunds ADD COLUMN excess_transaction_id INTEGER REFERENCES transactions(id) ON DELETE SET NULL;
