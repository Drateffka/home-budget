DROP VIEW line_values;

CREATE TABLE categories_new (
    id INTEGER PRIMARY KEY,
    kind TEXT NOT NULL CHECK (kind IN ('income', 'expense')),
    expense_class TEXT CHECK (expense_class IN ('operating', 'capital')),
    name TEXT NOT NULL,
    parent_id INTEGER REFERENCES categories(id),
    sort_order INTEGER NOT NULL DEFAULT 0,
    archived_at TEXT,
    scope TEXT NOT NULL DEFAULT 'general' CHECK (scope IN ('general', 'property', 'property_group', 'vehicle', 'vehicle_group', 'trip', 'trip_group')),
    fuel INTEGER NOT NULL DEFAULT 0 CHECK (fuel IN (0, 1))
);

INSERT INTO categories_new (id, kind, expense_class, name, parent_id, sort_order, archived_at, scope, fuel)
SELECT id, kind, expense_class, name, parent_id, sort_order, archived_at, scope, fuel
FROM categories ORDER BY id;

DROP TABLE categories;
ALTER TABLE categories_new RENAME TO categories;

CREATE UNIQUE INDEX idx_categories_fuel ON categories(fuel) WHERE fuel = 1;

CREATE TABLE trips (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    destination TEXT NOT NULL DEFAULT '',
    description TEXT NOT NULL DEFAULT '',
    start_date TEXT,
    end_date TEXT,
    people INTEGER NOT NULL DEFAULT 1 CHECK (people >= 1),
    note TEXT NOT NULL DEFAULT '',
    archived_at TEXT,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%d %H:%M:%f', 'now')),
    CHECK (end_date IS NULL OR start_date IS NULL OR end_date >= start_date)
);

CREATE TABLE trip_participants (
    id INTEGER PRIMARY KEY,
    trip_id INTEGER NOT NULL REFERENCES trips(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    is_me INTEGER NOT NULL DEFAULT 0 CHECK (is_me IN (0, 1)),
    sort_order INTEGER NOT NULL DEFAULT 0
);
CREATE UNIQUE INDEX trip_participants_one_me ON trip_participants(trip_id) WHERE is_me = 1;

CREATE TABLE trip_costs (
    id INTEGER PRIMARY KEY,
    trip_id INTEGER NOT NULL REFERENCES trips(id) ON DELETE CASCADE,
    date TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    category_id INTEGER NOT NULL REFERENCES categories(id),
    amount INTEGER NOT NULL CHECK (amount > 0),
    currency TEXT NOT NULL REFERENCES currencies(code),
    rate_to_base REAL NOT NULL,
    paid_by INTEGER REFERENCES trip_participants(id) ON DELETE SET NULL
);
CREATE INDEX trip_costs_trip ON trip_costs(trip_id);

ALTER TABLE transaction_lines ADD COLUMN trip_id INTEGER REFERENCES trips(id) ON DELETE SET NULL;
CREATE INDEX transaction_lines_trip ON transaction_lines(trip_id);

CREATE TABLE trip_cost_shares (
    id INTEGER PRIMARY KEY,
    line_id INTEGER REFERENCES transaction_lines(id) ON DELETE CASCADE,
    trip_cost_id INTEGER REFERENCES trip_costs(id) ON DELETE CASCADE,
    participant_id INTEGER NOT NULL REFERENCES trip_participants(id) ON DELETE CASCADE,
    amount INTEGER CHECK (amount IS NULL OR amount >= 0),
    CHECK ((line_id IS NULL) <> (trip_cost_id IS NULL))
);
CREATE UNIQUE INDEX trip_cost_shares_line ON trip_cost_shares(line_id, participant_id) WHERE line_id IS NOT NULL;
CREATE UNIQUE INDEX trip_cost_shares_cost ON trip_cost_shares(trip_cost_id, participant_id) WHERE trip_cost_id IS NOT NULL;

CREATE TABLE trip_settlements (
    id INTEGER PRIMARY KEY,
    trip_id INTEGER NOT NULL REFERENCES trips(id) ON DELETE CASCADE,
    from_participant INTEGER NOT NULL REFERENCES trip_participants(id) ON DELETE RESTRICT,
    to_participant INTEGER NOT NULL REFERENCES trip_participants(id) ON DELETE RESTRICT,
    date TEXT NOT NULL,
    amount INTEGER NOT NULL CHECK (amount > 0),
    currency TEXT NOT NULL REFERENCES currencies(code),
    rate_to_base REAL NOT NULL,
    payment_transaction_id INTEGER REFERENCES transactions(id) ON DELETE SET NULL,
    excess_transaction_id INTEGER REFERENCES transactions(id) ON DELETE SET NULL,
    CHECK (from_participant <> to_participant)
);
CREATE INDEX trip_settlements_trip ON trip_settlements(trip_id);

ALTER TABLE refunds ADD COLUMN trip_settlement_id INTEGER REFERENCES trip_settlements(id) ON DELETE CASCADE;

CREATE VIEW line_values AS
SELECT
    l.id AS line_id,
    t.id AS transaction_id,
    t.date,
    substr(t.date, 1, 7) AS month,
    t.kind,
    l.category_id,
    c.kind AS category_kind,
    COALESCE(c.expense_class, 'operating') AS expense_class,
    c.scope AS category_scope,
    l.asset_id,
    l.increases_asset_value,
    l.amount - COALESCE(r.refunded, 0) AS amount,
    CAST(ROUND((l.amount - COALESCE(r.refunded, 0)) * t.rate_to_base) AS INTEGER) AS base_amount,
    l.trip_id
FROM transaction_lines l
JOIN transactions t ON t.id = l.transaction_id
LEFT JOIN categories c ON c.id = l.category_id
LEFT JOIN (SELECT line_id, SUM(amount) AS refunded FROM refund_lines GROUP BY line_id) r ON r.line_id = l.id
WHERE t.kind IN ('income', 'expense') AND l.to_account_id IS NULL
  AND l.amount <> COALESCE(r.refunded, 0);

INSERT INTO settings (key, value) VALUES ('module_trips', '0') ON CONFLICT(key) DO NOTHING;
