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
            input_price_per_million REAL,
            output_price_per_million REAL
        )"#,
    ];

    for statement in statements {
        sqlx::query(statement)
            .execute(pool)
            .await
            .map_err(|err| AppError::Storage(err.to_string()))?;
    }

    Ok(())
}
