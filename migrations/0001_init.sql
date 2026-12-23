-- cw-rust-ledger 0001_init.sql
-- 相容 SQLite 與 Cloudflare D1（單租戶架構，遵循只新增不原地修改欄位原則）
-- 所有金額以整數最小單位 (minor unit) 儲存，匯率以 exchange_rate_e6 (放大 10^6 倍整數) 儲存。

-- 1. 帳本（單租戶：個人帳本或家庭共享帳本）
CREATE TABLE IF NOT EXISTS ledgers (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    base_currency TEXT NOT NULL DEFAULT 'TWD',
    is_shared INTEGER NOT NULL DEFAULT 0,
    updated_at INTEGER NOT NULL,
    deleted_at INTEGER
);

-- 2. 帳戶（保留 investment 類型佔位，暫不實作持股/損益模組）
-- 語意約定：
--   is_hidden = 1            -> UI 列表預設摺疊/隱藏
--   include_in_net_worth = 0 -> 不計入總資產/淨資產估算
CREATE TABLE IF NOT EXISTS accounts (
    id TEXT PRIMARY KEY,
    ledger_id TEXT NOT NULL REFERENCES ledgers(id),
    name TEXT NOT NULL,
    type TEXT NOT NULL CHECK (type IN ('cash','bank','credit_card','stored_value','investment','liability')),
    currency TEXT NOT NULL DEFAULT 'TWD',
    initial_balance_minor INTEGER NOT NULL DEFAULT 0,
    credit_limit_minor INTEGER,
    billing_day INTEGER,
    payment_due_day INTEGER,
    is_hidden INTEGER NOT NULL DEFAULT 0,
    include_in_net_worth INTEGER NOT NULL DEFAULT 1,
    color TEXT,
    icon TEXT,
    sort_order INTEGER NOT NULL DEFAULT 0,
    updated_at INTEGER NOT NULL,
    deleted_at INTEGER
);

-- 3. 主分類與子分類（兩層結構）
CREATE TABLE IF NOT EXISTS categories (
    id TEXT PRIMARY KEY,
    ledger_id TEXT NOT NULL REFERENCES ledgers(id),
    parent_id TEXT REFERENCES categories(id),
    kind TEXT NOT NULL CHECK (kind IN ('expense','income')),
    name TEXT NOT NULL,
    icon TEXT,
    color TEXT,
    sort_order INTEGER NOT NULL DEFAULT 0,
    updated_at INTEGER NOT NULL,
    deleted_at INTEGER
);

-- 4. 專案管理
CREATE TABLE IF NOT EXISTS projects (
    id TEXT PRIMARY KEY,
    ledger_id TEXT NOT NULL REFERENCES ledgers(id),
    name TEXT NOT NULL,
    budget_minor INTEGER,
    start_date TEXT,
    end_date TEXT,
    status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active','archived')),
    updated_at INTEGER NOT NULL,
    deleted_at INTEGER
);

-- 5. 記帳明細（支援收支、轉帳、手續費與跨幣別實際入帳金額）
-- 跨幣別轉帳由使用者填入 amount_minor（轉出）與 to_amount_minor（實際入帳），
-- exchange_rate_e6 記錄該筆反算出的實際匯率（不依賴即時匯率）。
CREATE TABLE IF NOT EXISTS transactions (
    id TEXT PRIMARY KEY,
    ledger_id TEXT NOT NULL REFERENCES ledgers(id),
    tx_type TEXT NOT NULL CHECK (tx_type IN ('expense','income','transfer')),
    amount_minor INTEGER NOT NULL,
    currency TEXT NOT NULL DEFAULT 'TWD',
    exchange_rate_e6 INTEGER NOT NULL DEFAULT 1000000,
    account_id TEXT NOT NULL REFERENCES accounts(id),
    to_account_id TEXT REFERENCES accounts(id),
    to_amount_minor INTEGER,
    fee_minor INTEGER NOT NULL DEFAULT 0,
    category_id TEXT REFERENCES categories(id),
    project_id TEXT REFERENCES projects(id),
    recurring_id TEXT,
    occurred_date TEXT NOT NULL,
    occurred_time TEXT,
    note TEXT,
    tags_json TEXT,
    location_name TEXT,
    latitude REAL,
    longitude REAL,
    invoice_number TEXT,
    author_id TEXT,
    updated_at INTEGER NOT NULL,
    deleted_at INTEGER
);

CREATE INDEX IF NOT EXISTS idx_tx_ledger_date ON transactions(ledger_id, occurred_date) WHERE deleted_at IS NULL;
CREATE INDEX IF NOT EXISTS idx_tx_account ON transactions(account_id, occurred_date) WHERE deleted_at IS NULL;
CREATE INDEX IF NOT EXISTS idx_tx_to_account ON transactions(to_account_id, occurred_date) WHERE deleted_at IS NULL AND to_account_id IS NOT NULL;
CREATE INDEX IF NOT EXISTS idx_tx_category ON transactions(category_id, occurred_date) WHERE deleted_at IS NULL;
CREATE INDEX IF NOT EXISTS idx_tx_project ON transactions(project_id) WHERE deleted_at IS NULL;
CREATE INDEX IF NOT EXISTS idx_tx_sync_cursor ON transactions(updated_at, id);

-- 6. 附件（照片/收據，預留 Cloudflare R2）
CREATE TABLE IF NOT EXISTS attachments (
    id TEXT PRIMARY KEY,
    tx_id TEXT NOT NULL REFERENCES transactions(id),
    file_name TEXT NOT NULL,
    mime_type TEXT NOT NULL,
    local_path TEXT,
    r2_object_key TEXT,
    sha256 TEXT,
    updated_at INTEGER NOT NULL,
    deleted_at INTEGER
);

-- 7. 月度預算（YYYY-MM 快照）
-- 使用兩個 Partial Unique Index 修正 SQLite 中 NULL != NULL 導致總預算可重複寫入的問題
CREATE TABLE IF NOT EXISTS budgets (
    id TEXT PRIMARY KEY,
    ledger_id TEXT NOT NULL REFERENCES ledgers(id),
    category_id TEXT REFERENCES categories(id),
    year_month TEXT NOT NULL,
    amount_minor INTEGER NOT NULL,
    alert_threshold_pct INTEGER NOT NULL DEFAULT 70,
    updated_at INTEGER NOT NULL,
    deleted_at INTEGER
);

CREATE UNIQUE INDEX IF NOT EXISTS idx_budget_total
    ON budgets(ledger_id, year_month)
    WHERE category_id IS NULL AND deleted_at IS NULL;

CREATE UNIQUE INDEX IF NOT EXISTS idx_budget_category
    ON budgets(ledger_id, category_id, year_month)
    WHERE category_id IS NOT NULL AND deleted_at IS NULL;

-- 8. 固定收支規則
CREATE TABLE IF NOT EXISTS recurring_rules (
    id TEXT PRIMARY KEY,
    ledger_id TEXT NOT NULL REFERENCES ledgers(id),
    template_json TEXT NOT NULL,
    freq TEXT NOT NULL CHECK (freq IN ('daily','weekly','monthly','bimonthly','yearly')),
    interval_n INTEGER NOT NULL DEFAULT 1,
    start_date TEXT NOT NULL,
    end_date TEXT,
    next_run_date TEXT NOT NULL,
    auto_post INTEGER NOT NULL DEFAULT 0,
    enabled INTEGER NOT NULL DEFAULT 1,
    updated_at INTEGER NOT NULL,
    deleted_at INTEGER
);

-- 9. 估算總資產用匯率快取（不用於換匯記帳強制換算）
CREATE TABLE IF NOT EXISTS exchange_rates (
    base_currency TEXT NOT NULL,
    quote_currency TEXT NOT NULL,
    rate_e6 INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    PRIMARY KEY (base_currency, quote_currency)
);

-- 10. 應用程式偏好設定
CREATE TABLE IF NOT EXISTS app_settings (
    key TEXT PRIMARY KEY,
    value_json TEXT NOT NULL,
    updated_at INTEGER NOT NULL
);

-- 11. 本地先行同步佇列 (Outbox)
CREATE TABLE IF NOT EXISTS sync_outbox (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    entity_type TEXT NOT NULL,
    entity_id TEXT NOT NULL,
    op TEXT NOT NULL CHECK (op IN ('upsert','delete')),
    payload_json TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    synced_at INTEGER
);

CREATE INDEX IF NOT EXISTS idx_sync_outbox_pending ON sync_outbox(seq) WHERE synced_at IS NULL;
