pub(super) const CREATE_APP_SETTINGS_TABLE: &str = r#"CREATE TABLE IF NOT EXISTS app_settings (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    github_client_id TEXT,
    github_client_secret TEXT,
    github_token TEXT,
    active_account_id INTEGER,
    chat_provider TEXT,
    chat_base_url TEXT,
    chat_api_key TEXT,
    chat_model TEXT,
    embedding_provider TEXT,
    embedding_base_url TEXT,
    embedding_api_key TEXT,
    embedding_model TEXT,
    active_embedding_provider TEXT,
    active_embedding_model TEXT,
    input_price_per_million REAL,
    output_price_per_million REAL
)"#;

pub(super) const CREATE_JOBS_TABLE: &str = r#"CREATE TABLE IF NOT EXISTS jobs (
    id TEXT PRIMARY KEY,
    account_id INTEGER,
    kind TEXT NOT NULL CHECK (kind IN (
        'sync_stars',
        'model_download',
        'repository_analysis',
        'embedding_index',
        'maintenance'
    )),
    status TEXT NOT NULL CHECK (status IN (
        'pending',
        'running',
        'waiting',
        'succeeded',
        'failed',
        'cancelled'
    )),
    stage TEXT NOT NULL,
    title TEXT NOT NULL,
    message TEXT,
    current_count INTEGER NOT NULL DEFAULT 0,
    total_count INTEGER NOT NULL DEFAULT 0,
    failed_count INTEGER NOT NULL DEFAULT 0,
    payload_json TEXT NOT NULL DEFAULT '{}',
    result_json TEXT,
    error_message TEXT,
    created_at_ts INTEGER NOT NULL DEFAULT (unixepoch()),
    updated_at_ts INTEGER NOT NULL DEFAULT (unixepoch()),
    started_at_ts INTEGER,
    finished_at_ts INTEGER
)"#;

pub(super) const CREATE_JOB_ITEMS_TABLE: &str = r#"CREATE TABLE IF NOT EXISTS job_items (
    id TEXT PRIMARY KEY,
    job_id TEXT NOT NULL,
    account_id INTEGER,
    kind TEXT NOT NULL,
    target_type TEXT NOT NULL,
    target_id TEXT NOT NULL,
    target_label TEXT,
    status TEXT NOT NULL CHECK (status IN (
        'pending',
        'running',
        'waiting',
        'succeeded',
        'failed',
        'cancelled'
    )),
    stage TEXT NOT NULL,
    payload_json TEXT NOT NULL DEFAULT '{}',
    result_json TEXT,
    error_message TEXT,
    attempt_count INTEGER NOT NULL DEFAULT 0,
    created_at_ts INTEGER NOT NULL DEFAULT (unixepoch()),
    updated_at_ts INTEGER NOT NULL DEFAULT (unixepoch()),
    started_at_ts INTEGER,
    finished_at_ts INTEGER,
    UNIQUE(job_id, target_type, target_id),
    FOREIGN KEY(job_id) REFERENCES jobs(id) ON DELETE CASCADE
)"#;

pub(super) const CREATE_JOB_LOCKS_TABLE: &str = r#"CREATE TABLE IF NOT EXISTS job_locks (
    lock_key TEXT PRIMARY KEY,
    job_id TEXT NOT NULL,
    acquired_at_ts INTEGER NOT NULL DEFAULT (unixepoch()),
    expires_at_ts INTEGER,
    FOREIGN KEY(job_id) REFERENCES jobs(id) ON DELETE CASCADE
)"#;

pub(super) const CREATE_JOB_EVENTS_TABLE: &str = r#"CREATE TABLE IF NOT EXISTS job_events (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    job_id TEXT NOT NULL,
    item_id TEXT,
    kind TEXT NOT NULL,
    status TEXT NOT NULL,
    stage TEXT NOT NULL,
    message TEXT,
    current_count INTEGER,
    total_count INTEGER,
    error_message TEXT,
    created_at_ts INTEGER NOT NULL DEFAULT (unixepoch())
)"#;

pub(super) const CREATE_JOB_INDEXES: [&str; 4] = [
    r#"CREATE INDEX IF NOT EXISTS idx_jobs_status_updated ON jobs(status, updated_at_ts)"#,
    r#"CREATE INDEX IF NOT EXISTS idx_jobs_account_status ON jobs(account_id, status)"#,
    r#"CREATE INDEX IF NOT EXISTS idx_job_items_job_status ON job_items(job_id, status)"#,
    r#"CREATE INDEX IF NOT EXISTS idx_job_events_job_created ON job_events(job_id, created_at_ts)"#,
];
