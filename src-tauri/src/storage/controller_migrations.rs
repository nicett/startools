use sqlx::SqlitePool;

use crate::error::{AppError, AppResult};

pub async fn run(pool: &SqlitePool) -> AppResult<()> {
    let statements = [
        r#"CREATE TABLE IF NOT EXISTS controller_metadata (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL,
            updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
        )"#,
        r#"CREATE TABLE IF NOT EXISTS accounts (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            github_user_id INTEGER NOT NULL UNIQUE,
            storage_key TEXT NOT NULL UNIQUE,
            github_login TEXT NOT NULL,
            github_token TEXT NOT NULL,
            last_synced_at TEXT,
            last_synced_at_ts INTEGER,
            created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
        )"#,
        r#"CREATE TABLE IF NOT EXISTS app_settings (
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
        )"#,
        r#"CREATE TABLE IF NOT EXISTS jobs (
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
        )"#,
        r#"CREATE TABLE IF NOT EXISTS job_items (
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
        )"#,
        r#"CREATE TABLE IF NOT EXISTS job_locks (
            lock_key TEXT PRIMARY KEY,
            job_id TEXT NOT NULL,
            acquired_at_ts INTEGER NOT NULL DEFAULT (unixepoch()),
            expires_at_ts INTEGER,
            FOREIGN KEY(job_id) REFERENCES jobs(id) ON DELETE CASCADE
        )"#,
        r#"CREATE TABLE IF NOT EXISTS job_events (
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
        )"#,
        r#"CREATE INDEX IF NOT EXISTS idx_jobs_status_updated ON jobs(status, updated_at_ts)"#,
        r#"CREATE INDEX IF NOT EXISTS idx_jobs_account_status ON jobs(account_id, status)"#,
        r#"CREATE INDEX IF NOT EXISTS idx_job_items_job_status ON job_items(job_id, status)"#,
        r#"CREATE INDEX IF NOT EXISTS idx_job_events_job_created ON job_events(job_id, created_at_ts)"#,
    ];

    for statement in statements {
        sqlx::query(statement)
            .execute(pool)
            .await
            .map_err(|err| AppError::Storage(err.to_string()))?;
    }

    ensure_column(
        pool,
        "job_items",
        "attempt_count",
        "INTEGER NOT NULL DEFAULT 0",
    )
    .await?;
    ensure_column(pool, "app_settings", "active_embedding_provider", "TEXT").await?;
    ensure_column(pool, "app_settings", "active_embedding_model", "TEXT").await?;

    Ok(())
}

async fn ensure_column(
    pool: &SqlitePool,
    table_name: &str,
    column_name: &str,
    column_def: &str,
) -> AppResult<()> {
    let pragma = format!("PRAGMA table_info({table_name})");
    let columns = sqlx::query_as::<_, (i64, String, String, i64, Option<String>, i64)>(&pragma)
        .fetch_all(pool)
        .await
        .map_err(|err| AppError::Storage(err.to_string()))?;

    if columns
        .iter()
        .any(|(_, name, _, _, _, _)| name == column_name)
    {
        return Ok(());
    }

    let alter = format!("ALTER TABLE {table_name} ADD COLUMN {column_name} {column_def}");
    sqlx::query(&alter)
        .execute(pool)
        .await
        .map_err(|err| AppError::Storage(err.to_string()))?;

    Ok(())
}
