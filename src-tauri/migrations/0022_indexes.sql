CREATE INDEX IF NOT EXISTS idx_lines_to_account ON transaction_lines(to_account_id) WHERE to_account_id IS NOT NULL;
CREATE INDEX IF NOT EXISTS idx_refunds_excess ON refunds(excess_transaction_id);
CREATE INDEX IF NOT EXISTS idx_refunds_trip_settlement ON refunds(trip_settlement_id);
CREATE INDEX IF NOT EXISTS idx_trip_settlements_payment ON trip_settlements(payment_transaction_id);
CREATE INDEX IF NOT EXISTS idx_trip_settlements_excess ON trip_settlements(excess_transaction_id);
