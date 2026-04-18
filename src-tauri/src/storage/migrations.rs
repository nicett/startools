use sqlx::SqlitePool;

use crate::error::{AppError, AppResult};

pub async fn run(pool: &SqlitePool) -> AppResult<()> {
    let statements = [
        r#"CREATE TABLE IF NOT EXISTS accounts (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            github_login TEXT NOT NULL UNIQUE,
            github_token TEXT NOT NULL,
            created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
        )"#,
        r#"CREATE TABLE IF NOT EXISTS repositories (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            account_id INTEGER NOT NULL,
            github_id INTEGER NOT NULL,
            owner TEXT NOT NULL,
            name TEXT NOT NULL,
            full_name TEXT,
            owner_login TEXT,
            owner_type TEXT,
            description TEXT,
            primary_language TEXT,
            language TEXT,
            license TEXT,
            visibility TEXT,
            archived INTEGER,
            disabled INTEGER,
            is_fork INTEGER,
            default_branch TEXT,
            homepage TEXT,
            stars INTEGER NOT NULL DEFAULT 0,
            stargazers_count INTEGER NOT NULL DEFAULT 0,
            watchers_count INTEGER NOT NULL DEFAULT 0,
            forks INTEGER NOT NULL DEFAULT 0,
            forks_count INTEGER NOT NULL DEFAULT 0,
            open_issues_count INTEGER,
            size INTEGER,
            starred_at TEXT,
            created_at TEXT,
            updated_at TEXT,
            pushed_at TEXT,
            has_issues INTEGER,
            has_discussions INTEGER,
            has_wiki INTEGER,
            has_pages INTEGER,
            html_url TEXT NOT NULL,
            is_starred INTEGER NOT NULL DEFAULT 1,
            synced_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            UNIQUE(account_id, github_id)
        )"#,
        r#"CREATE TABLE IF NOT EXISTS repository_topics (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            repository_id INTEGER NOT NULL,
            topic TEXT NOT NULL,
            UNIQUE(repository_id, topic)
        )"#,
        r#"CREATE TABLE IF NOT EXISTS github_star_lists (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            account_id INTEGER NOT NULL,
            github_list_id INTEGER,
            name TEXT NOT NULL,
            description TEXT,
            created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            UNIQUE(account_id, github_list_id)
        )"#,
        r#"CREATE TABLE IF NOT EXISTS github_star_list_items (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            github_star_list_id INTEGER NOT NULL,
            repository_id INTEGER NOT NULL,
            position INTEGER,
            created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            UNIQUE(github_star_list_id, repository_id)
        )"#,
        r#"CREATE TABLE IF NOT EXISTS repo_contexts (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            repository_id INTEGER NOT NULL UNIQUE,
            readme_summary TEXT,
            open_issues INTEGER,
            open_pull_requests INTEGER,
            latest_release TEXT,
            recent_activity_summary TEXT,
            fetched_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
        )"#,
        r#"CREATE TABLE IF NOT EXISTS repo_analyses (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            repository_id INTEGER NOT NULL UNIQUE,
            summary TEXT NOT NULL,
            analysis_json TEXT NOT NULL,
            quality_score INTEGER NOT NULL,
            activity_score INTEGER NOT NULL,
            risk_level TEXT NOT NULL,
            created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
        )"#,
        r#"CREATE TABLE IF NOT EXISTS app_settings (
            id INTEGER PRIMARY KEY CHECK (id = 1),
            github_client_id TEXT,
            github_client_secret TEXT,
            github_token TEXT,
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
        r#"CREATE TABLE IF NOT EXISTS vector_documents (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            entity_type TEXT NOT NULL,
            entity_id INTEGER NOT NULL,
            document_kind TEXT NOT NULL,
            vector_doc_id TEXT NOT NULL UNIQUE,
            source_text TEXT NOT NULL,
            indexed_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            UNIQUE(entity_type, entity_id, document_kind)
        )"#,
        r#"CREATE TABLE IF NOT EXISTS collections (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            title TEXT NOT NULL UNIQUE,
            description TEXT NOT NULL,
            summary_json TEXT NOT NULL,
            created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
        )"#,
        r#"CREATE TABLE IF NOT EXISTS collection_items (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            collection_id INTEGER NOT NULL,
            repository_id INTEGER NOT NULL,
            reason TEXT NOT NULL,
            UNIQUE(collection_id, repository_id)
        )"#,
        r#"CREATE TABLE IF NOT EXISTS usage_records (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            task_id INTEGER,
            provider TEXT NOT NULL,
            model TEXT NOT NULL,
            input_tokens INTEGER,
            output_tokens INTEGER,
            total_tokens INTEGER,
            raw_usage_json TEXT,
            input_price_per_million REAL,
            output_price_per_million REAL,
            created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
        )"#,
        r#"CREATE TABLE IF NOT EXISTS tasks (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            kind TEXT NOT NULL CHECK (kind IN (
                'sync_stars',
                'fetch_repo_context',
                'analyze_repo',
                'embed_repo_analysis',
                'embed_readme_summary',
                'generate_collections',
                'summarize_collection',
                'embed_collection_summary'
            )),
            status TEXT NOT NULL CHECK (status IN (
                'pending',
                'running',
                'succeeded',
                'failed',
                'paused'
            )),
            payload_json TEXT NOT NULL,
            retry_count INTEGER NOT NULL DEFAULT 0,
            last_error TEXT,
            created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            started_at TEXT,
            completed_at TEXT
        )"#,
        r#"CREATE INDEX IF NOT EXISTS idx_tasks_status_id ON tasks(status, id)"#,
    ];

    for statement in statements {
        sqlx::query(statement)
            .execute(pool)
            .await
            .map_err(|err| AppError::Storage(err.to_string()))?;
    }

    ensure_column(
        pool,
        "repositories",
        "is_starred",
        "INTEGER NOT NULL DEFAULT 1",
    )
    .await?;
    ensure_column(pool, "repositories", "full_name", "TEXT").await?;
    ensure_column(pool, "repositories", "owner_login", "TEXT").await?;
    ensure_column(pool, "repositories", "owner_type", "TEXT").await?;
    ensure_column(pool, "repositories", "language", "TEXT").await?;
    ensure_column(pool, "repositories", "license", "TEXT").await?;
    ensure_column(pool, "repositories", "visibility", "TEXT").await?;
    ensure_column(pool, "repositories", "archived", "INTEGER").await?;
    ensure_column(pool, "repositories", "disabled", "INTEGER").await?;
    ensure_column(pool, "repositories", "is_fork", "INTEGER").await?;
    ensure_column(pool, "repositories", "default_branch", "TEXT").await?;
    ensure_column(pool, "repositories", "homepage", "TEXT").await?;
    ensure_column(
        pool,
        "repositories",
        "stargazers_count",
        "INTEGER NOT NULL DEFAULT 0",
    )
    .await?;
    ensure_column(
        pool,
        "repositories",
        "watchers_count",
        "INTEGER NOT NULL DEFAULT 0",
    )
    .await?;
    ensure_column(
        pool,
        "repositories",
        "forks_count",
        "INTEGER NOT NULL DEFAULT 0",
    )
    .await?;
    ensure_column(pool, "repositories", "open_issues_count", "INTEGER").await?;
    ensure_column(pool, "repositories", "size", "INTEGER").await?;
    ensure_column(pool, "repositories", "starred_at", "TEXT").await?;
    ensure_column(pool, "repositories", "created_at", "TEXT").await?;
    ensure_column(pool, "repositories", "updated_at", "TEXT").await?;
    ensure_column(pool, "repositories", "pushed_at", "TEXT").await?;
    ensure_column(pool, "repositories", "has_issues", "INTEGER").await?;
    ensure_column(pool, "repositories", "has_discussions", "INTEGER").await?;
    ensure_column(pool, "repositories", "has_wiki", "INTEGER").await?;
    ensure_column(pool, "repositories", "has_pages", "INTEGER").await?;
    ensure_column(pool, "app_settings", "github_client_id", "TEXT").await?;
    ensure_column(pool, "app_settings", "github_client_secret", "TEXT").await?;
    backfill_repository_metadata(pool).await?;

    Ok(())
}

async fn backfill_repository_metadata(pool: &SqlitePool) -> AppResult<()> {
    let columns = table_columns(pool, "repositories").await?;

    let mut updates = Vec::new();
    if columns.contains("owner") && columns.contains("owner_login") {
        updates.push(
            "UPDATE repositories SET owner_login = owner WHERE owner_login IS NULL AND owner IS NOT NULL"
                .to_string(),
        );
    }
    if columns.contains("owner") && columns.contains("name") && columns.contains("full_name") {
        updates.push(
            "UPDATE repositories SET full_name = owner || '/' || name WHERE full_name IS NULL AND owner IS NOT NULL AND name IS NOT NULL"
                .to_string(),
        );
    }
    if columns.contains("primary_language") && columns.contains("language") {
        updates.push(
            "UPDATE repositories SET language = primary_language WHERE language IS NULL AND primary_language IS NOT NULL"
                .to_string(),
        );
    }
    if columns.contains("stars") && columns.contains("stargazers_count") {
        updates.push(
            "UPDATE repositories SET stargazers_count = stars WHERE (stargazers_count IS NULL OR stargazers_count = 0) AND stars IS NOT NULL"
                .to_string(),
        );
    }
    if columns.contains("stars") && columns.contains("watchers_count") {
        updates.push(
            "UPDATE repositories SET watchers_count = stars WHERE (watchers_count IS NULL OR watchers_count = 0) AND stars IS NOT NULL"
                .to_string(),
        );
    }
    if columns.contains("forks") && columns.contains("forks_count") {
        updates.push(
            "UPDATE repositories SET forks_count = forks WHERE (forks_count IS NULL OR forks_count = 0) AND forks IS NOT NULL"
                .to_string(),
        );
    }

    if !columns.contains("is_starred") {
        updates.push("UPDATE repositories SET is_starred = 1 WHERE is_starred IS NULL".to_string());
    }

    for statement in updates {
        sqlx::query(&statement)
            .execute(pool)
            .await
            .map_err(|err| AppError::Storage(format!("backfill repository metadata: {err}")))?;
    }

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

async fn table_columns(
    pool: &SqlitePool,
    table_name: &str,
) -> AppResult<std::collections::HashSet<String>> {
    let pragma = format!("PRAGMA table_info({table_name})");
    let columns = sqlx::query_as::<_, (i64, String, String, i64, Option<String>, i64)>(&pragma)
        .fetch_all(pool)
        .await
        .map_err(|err| AppError::Storage(err.to_string()))?;

    Ok(columns
        .into_iter()
        .map(|(_, name, _, _, _, _)| name)
        .collect())
}
