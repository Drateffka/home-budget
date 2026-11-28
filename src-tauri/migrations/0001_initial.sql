CREATE TABLE currencies (
    code TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    is_base INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE exchange_rates (
    currency TEXT NOT NULL REFERENCES currencies(code),
    date TEXT NOT NULL,
    rate REAL NOT NULL CHECK (rate > 0),
    source TEXT NOT NULL DEFAULT 'manual',
    PRIMARY KEY (currency, date)
);

CREATE TABLE accounts (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    type TEXT NOT NULL CHECK (type IN ('current', 'savings', 'cash', 'investment', 'loan')),
    loan_direction TEXT CHECK (loan_direction IN ('lent', 'borrowed')),
    counterparty TEXT,
    due_date TEXT,
    currency TEXT NOT NULL REFERENCES currencies(code),
    opening_balance INTEGER NOT NULL DEFAULT 0,
    opening_date TEXT NOT NULL,
    notes TEXT NOT NULL DEFAULT '',
    sort_order INTEGER NOT NULL DEFAULT 0,
    archived_at TEXT
);

CREATE TABLE account_valuations (
    account_id INTEGER NOT NULL REFERENCES accounts(id),
    date TEXT NOT NULL,
    value INTEGER NOT NULL,
    PRIMARY KEY (account_id, date)
);

CREATE TABLE categories (
    id INTEGER PRIMARY KEY,
    kind TEXT NOT NULL CHECK (kind IN ('income', 'expense')),
    expense_class TEXT CHECK (expense_class IN ('operating', 'capital')),
    name TEXT NOT NULL,
    parent_id INTEGER REFERENCES categories(id),
    sort_order INTEGER NOT NULL DEFAULT 0,
    archived_at TEXT
);

CREATE TABLE assets (
    id INTEGER PRIMARY KEY,
    kind TEXT NOT NULL CHECK (kind IN ('real_estate', 'vehicle', 'precious_metal', 'securities', 'other')),
    role TEXT NOT NULL CHECK (role IN ('own_use', 'rental', 'vehicle')),
    name TEXT NOT NULL,
    purchase_date TEXT,
    purchase_price INTEGER,
    currency TEXT NOT NULL REFERENCES currencies(code),
    notes TEXT NOT NULL DEFAULT '',
    archived_at TEXT
);

CREATE TABLE asset_valuations (
    asset_id INTEGER NOT NULL REFERENCES assets(id),
    date TEXT NOT NULL,
    value INTEGER NOT NULL,
    source TEXT NOT NULL DEFAULT 'manual' CHECK (source IN ('manual', 'capitalised')),
    PRIMARY KEY (asset_id, date, source)
);

CREATE TABLE goals (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    target_amount INTEGER NOT NULL,
    due_date TEXT,
    account_id INTEGER REFERENCES accounts(id),
    archived_at TEXT
);

CREATE TABLE goal_allocations (
    id INTEGER PRIMARY KEY,
    goal_id INTEGER NOT NULL REFERENCES goals(id),
    date TEXT NOT NULL,
    amount INTEGER NOT NULL
);

CREATE TABLE recurring_rules (
    id INTEGER PRIMARY KEY,
    template TEXT NOT NULL,
    frequency TEXT NOT NULL CHECK (frequency IN ('weekly', 'monthly', 'yearly')),
    interval INTEGER NOT NULL DEFAULT 1,
    day INTEGER NOT NULL,
    start_date TEXT NOT NULL,
    end_date TEXT,
    auto_confirm INTEGER NOT NULL DEFAULT 0,
    last_generated TEXT
);

CREATE TABLE transactions (
    id INTEGER PRIMARY KEY,
    kind TEXT NOT NULL CHECK (kind IN ('income', 'expense', 'transfer')),
    date TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    account_id INTEGER NOT NULL REFERENCES accounts(id),
    to_account_id INTEGER REFERENCES accounts(id),
    amount INTEGER NOT NULL CHECK (amount > 0),
    amount_to INTEGER,
    rate_to_base REAL NOT NULL,
    recurring_id INTEGER REFERENCES recurring_rules(id),
    import_batch_id INTEGER,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now')),
    CHECK ((kind = 'transfer') = (to_account_id IS NOT NULL))
);

CREATE TABLE transaction_lines (
    id INTEGER PRIMARY KEY,
    transaction_id INTEGER NOT NULL REFERENCES transactions(id) ON DELETE CASCADE,
    amount INTEGER NOT NULL CHECK (amount > 0),
    category_id INTEGER REFERENCES categories(id),
    asset_id INTEGER REFERENCES assets(id),
    to_account_id INTEGER REFERENCES accounts(id),
    increases_asset_value INTEGER NOT NULL DEFAULT 0,
    goal_id INTEGER REFERENCES goals(id),
    fuel_litres REAL,
    odometer_km INTEGER,
    full_tank INTEGER
);

CREATE INDEX idx_transactions_date ON transactions(date);
CREATE INDEX idx_transactions_account ON transactions(account_id, date);
CREATE INDEX idx_transactions_to_account ON transactions(to_account_id, date);
CREATE INDEX idx_lines_transaction ON transaction_lines(transaction_id);
CREATE INDEX idx_lines_category ON transaction_lines(category_id);
CREATE INDEX idx_lines_asset ON transaction_lines(asset_id);

CREATE TABLE tags (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL UNIQUE
);

CREATE TABLE transaction_tags (
    transaction_id INTEGER NOT NULL REFERENCES transactions(id) ON DELETE CASCADE,
    tag_id INTEGER NOT NULL REFERENCES tags(id),
    PRIMARY KEY (transaction_id, tag_id)
);

CREATE TABLE budgets (
    id INTEGER PRIMARY KEY,
    month TEXT NOT NULL,
    category_id INTEGER REFERENCES categories(id),
    goal_id INTEGER REFERENCES goals(id),
    planned INTEGER NOT NULL,
    CHECK ((category_id IS NULL) <> (goal_id IS NULL))
);

CREATE UNIQUE INDEX ux_budgets_category ON budgets(month, category_id) WHERE category_id IS NOT NULL;
CREATE UNIQUE INDEX ux_budgets_goal ON budgets(month, goal_id) WHERE goal_id IS NOT NULL;

CREATE TABLE bill_schedules (
    id INTEGER PRIMARY KEY,
    asset_id INTEGER NOT NULL REFERENCES assets(id),
    category_id INTEGER NOT NULL REFERENCES categories(id),
    frequency TEXT NOT NULL CHECK (frequency IN ('monthly', 'bimonthly', 'quarterly', 'yearly')),
    due_day INTEGER NOT NULL,
    expected_amount INTEGER,
    grace_days INTEGER NOT NULL DEFAULT 7,
    active_from TEXT NOT NULL,
    active_to TEXT
);

CREATE TABLE leasing_contracts (
    id INTEGER PRIMARY KEY,
    asset_id INTEGER NOT NULL REFERENCES assets(id),
    instalment INTEGER NOT NULL,
    instalments_total INTEGER NOT NULL,
    start_date TEXT NOT NULL,
    buyout_amount INTEGER NOT NULL DEFAULT 0,
    currency TEXT NOT NULL REFERENCES currencies(code),
    recurring_id INTEGER REFERENCES recurring_rules(id),
    notes TEXT NOT NULL DEFAULT '',
    ended_at TEXT
);

CREATE TABLE vehicle_reminders (
    id INTEGER PRIMARY KEY,
    asset_id INTEGER NOT NULL REFERENCES assets(id),
    kind TEXT NOT NULL CHECK (kind IN ('insurance', 'inspection', 'oil_service', 'tyres', 'other')),
    title TEXT NOT NULL,
    due_date TEXT,
    due_odometer_km INTEGER,
    repeat_months INTEGER,
    repeat_km INTEGER,
    done_at TEXT,
    CHECK (due_date IS NOT NULL OR due_odometer_km IS NOT NULL)
);

CREATE TABLE import_profiles (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    account_id INTEGER NOT NULL REFERENCES accounts(id),
    delimiter TEXT NOT NULL DEFAULT ';',
    encoding TEXT NOT NULL DEFAULT 'utf-8',
    date_format TEXT NOT NULL DEFAULT '%Y-%m-%d',
    column_map TEXT NOT NULL
);

CREATE TABLE import_rules (
    id INTEGER PRIMARY KEY,
    pattern TEXT NOT NULL,
    match_type TEXT NOT NULL DEFAULT 'contains' CHECK (match_type IN ('contains', 'regex')),
    account_id INTEGER REFERENCES accounts(id),
    category_id INTEGER NOT NULL REFERENCES categories(id),
    asset_id INTEGER REFERENCES assets(id),
    tag_ids TEXT,
    priority INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE VIEW account_movements AS
SELECT account_id, date, amount AS delta FROM transactions WHERE kind = 'income'
UNION ALL
SELECT account_id, date, -amount FROM transactions WHERE kind IN ('expense', 'transfer')
UNION ALL
SELECT to_account_id, date, amount_to FROM transactions WHERE kind = 'transfer'
UNION ALL
SELECT l.to_account_id, t.date, l.amount
FROM transaction_lines l JOIN transactions t ON t.id = l.transaction_id
WHERE l.to_account_id IS NOT NULL;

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
    l.asset_id,
    l.increases_asset_value,
    l.amount,
    CAST(ROUND(l.amount * t.rate_to_base) AS INTEGER) AS base_amount
FROM transaction_lines l
JOIN transactions t ON t.id = l.transaction_id
LEFT JOIN categories c ON c.id = l.category_id
WHERE t.kind IN ('income', 'expense') AND l.to_account_id IS NULL;
