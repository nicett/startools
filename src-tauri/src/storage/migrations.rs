use sqlx::SqlitePool;

use crate::error::{AppError, AppResult};

pub async fn run(pool: &SqlitePool) -> AppResult<()> {
    let statements = [
        r#"CREATE TABLE IF NOT EXISTS accounts (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            github_login TEXT NOT NULL UNIQUE,
            github_token TEXT NOT NULL,
            last_synced_at TEXT,
            last_synced_at_ts INTEGER,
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
        r#"CREATE TABLE IF NOT EXISTS vector_documents (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            entity_type TEXT NOT NULL,
            entity_id INTEGER NOT NULL,
            document_kind TEXT NOT NULL,
            embedding_provider TEXT NOT NULL DEFAULT 'legacy',
            embedding_model TEXT NOT NULL DEFAULT 'legacy',
            vector_doc_id TEXT NOT NULL UNIQUE,
            source_text TEXT NOT NULL,
            indexed_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            UNIQUE(entity_type, entity_id, document_kind, embedding_provider, embedding_model)
        )"#,
        r#"CREATE TABLE IF NOT EXISTS vector_indexes (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            embedding_provider TEXT NOT NULL,
            embedding_model TEXT NOT NULL,
            status TEXT NOT NULL CHECK (status IN ('missing', 'ready', 'rebuilding', 'failed')),
            total_repositories INTEGER NOT NULL DEFAULT 0,
            indexed_repositories INTEGER NOT NULL DEFAULT 0,
            last_error TEXT,
            started_at_ts INTEGER,
            completed_at_ts INTEGER,
            updated_at_ts INTEGER,
            UNIQUE(embedding_provider, embedding_model)
        )"#,
        r#"CREATE TABLE IF NOT EXISTS embedding_index_jobs (
            id TEXT PRIMARY KEY,
            embedding_provider TEXT NOT NULL,
            embedding_model TEXT NOT NULL,
            embedding_dim INTEGER,
            status TEXT NOT NULL CHECK (status IN ('pending', 'running', 'completed', 'failed')),
            total_count INTEGER NOT NULL DEFAULT 0,
            completed_count INTEGER NOT NULL DEFAULT 0,
            failed_count INTEGER NOT NULL DEFAULT 0,
            started_at TEXT,
            finished_at TEXT,
            error_message TEXT
        )"#,
        r#"CREATE TABLE IF NOT EXISTS repo_embedding_status (
            repo_id INTEGER NOT NULL,
            embedding_provider TEXT NOT NULL,
            embedding_model TEXT NOT NULL,
            embedding_dim INTEGER,
            embedding_text_hash TEXT NOT NULL,
            status TEXT NOT NULL CHECK (status IN ('pending', 'embedded', 'failed', 'stale')),
            embedded_at TEXT,
            error_message TEXT,
            PRIMARY KEY (repo_id, embedding_provider, embedding_model)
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
        r#"CREATE TABLE IF NOT EXISTS sync_runs (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            account_id INTEGER,
            trigger_source TEXT NOT NULL CHECK (trigger_source IN ('startup', 'manual')),
            status TEXT NOT NULL CHECK (status IN ('pending', 'running', 'succeeded', 'failed', 'interrupted')),
            stage TEXT NOT NULL CHECK (stage IN (
                'preparing',
                'fetching_user',
                'fetching_stars',
                'reconciling',
                'queueing_analysis',
                'completed',
                'failed'
            )),
            pages_fetched INTEGER NOT NULL DEFAULT 0,
            starred_seen INTEGER NOT NULL DEFAULT 0,
            repositories_upserted INTEGER NOT NULL DEFAULT 0,
            repositories_unstarred INTEGER NOT NULL DEFAULT 0,
            repositories_metadata_updated INTEGER NOT NULL DEFAULT 0,
            analysis_tasks_enqueued INTEGER NOT NULL DEFAULT 0,
            summary_json TEXT,
            error_message TEXT,
            started_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            started_at_ts INTEGER,
            finished_at TEXT,
            finished_at_ts INTEGER,
            updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            updated_at_ts INTEGER
        )"#,
        r#"CREATE TABLE IF NOT EXISTS sync_run_changes (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            sync_run_id INTEGER NOT NULL,
            repository_id INTEGER,
            github_id INTEGER NOT NULL,
            repository_full_name TEXT NOT NULL,
            change_kind TEXT NOT NULL CHECK (change_kind IN (
                'starred_added',
                'starred_removed',
                'metadata_updated'
            )),
            change_summary TEXT NOT NULL,
            before_json TEXT,
            after_json TEXT,
            created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            FOREIGN KEY(sync_run_id) REFERENCES sync_runs(id) ON DELETE CASCADE
        )"#,
        r#"CREATE INDEX IF NOT EXISTS idx_sync_runs_status_id ON sync_runs(status, id)"#,
        r#"CREATE INDEX IF NOT EXISTS idx_sync_run_changes_run_id ON sync_run_changes(sync_run_id)"#,
        r#"CREATE TABLE IF NOT EXISTS tasks (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            kind TEXT NOT NULL CHECK (kind IN (
                'sync_stars',
                'fetch_repo_context',
                'analyze_repo',
                'build_repo_vector_index',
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
            updated_at_ts INTEGER,
            started_at TEXT,
            completed_at TEXT
        )"#,
        r#"CREATE INDEX IF NOT EXISTS idx_tasks_status_id ON tasks(status, id)"#,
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

    ensure_column(pool, "accounts", "last_synced_at", "TEXT").await?;
    ensure_column(pool, "accounts", "last_synced_at_ts", "INTEGER").await?;
    ensure_column(pool, "accounts", "github_user_id", "INTEGER").await?;
    ensure_column(pool, "accounts", "storage_key", "TEXT").await?;
    ensure_unique_index(
        pool,
        "idx_accounts_github_user_id_unique",
        "accounts(github_user_id)",
        None,
    )
    .await?;
    ensure_unique_index(
        pool,
        "idx_accounts_storage_key_unique",
        "accounts(storage_key)",
        None,
    )
    .await?;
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
    ensure_column(pool, "app_settings", "active_account_id", "INTEGER").await?;
    ensure_column(pool, "app_settings", "active_embedding_provider", "TEXT").await?;
    ensure_column(pool, "app_settings", "active_embedding_model", "TEXT").await?;
    ensure_column(pool, "sync_runs", "account_id", "INTEGER").await?;
    ensure_column(pool, "sync_runs", "started_at_ts", "INTEGER").await?;
    ensure_column(pool, "sync_runs", "finished_at_ts", "INTEGER").await?;
    ensure_column(pool, "sync_runs", "updated_at_ts", "INTEGER").await?;
    ensure_column(pool, "tasks", "updated_at_ts", "INTEGER").await?;
    ensure_column(
        pool,
        "job_items",
        "attempt_count",
        "INTEGER NOT NULL DEFAULT 0",
    )
    .await?;
    ensure_task_kind_constraint(pool).await?;
    ensure_vector_documents_model_scope(pool).await?;
    ensure_common_lookup_indexes(pool).await?;
    backfill_active_account_id(pool).await?;
    backfill_account_identity_columns(pool).await?;
    backfill_repository_metadata(pool).await?;
    backfill_internal_timestamp_columns(pool).await?;

    Ok(())
}

async fn ensure_common_lookup_indexes(pool: &SqlitePool) -> AppResult<()> {
    let statements = [
        r#"CREATE INDEX IF NOT EXISTS idx_repositories_account_id
        ON repositories(account_id)"#,
        r#"CREATE INDEX IF NOT EXISTS idx_repository_topics_repository_id
        ON repository_topics(repository_id)"#,
        r#"CREATE INDEX IF NOT EXISTS idx_collection_items_collection_id
        ON collection_items(collection_id)"#,
        r#"CREATE INDEX IF NOT EXISTS idx_vector_documents_entity
        ON vector_documents(entity_type, entity_id)"#,
    ];

    for statement in statements {
        sqlx::query(statement)
            .execute(pool)
            .await
            .map_err(|err| AppError::Storage(format!("create common lookup index: {err}")))?;
    }

    Ok(())
}

async fn backfill_active_account_id(pool: &SqlitePool) -> AppResult<()> {
    sqlx::query(
        r#"UPDATE app_settings
        SET active_account_id = (
            SELECT id
            FROM accounts
            WHERE github_token = app_settings.github_token
        )
        WHERE active_account_id IS NULL
          AND github_token IS NOT NULL
          AND TRIM(github_token) <> ''
          AND (
              SELECT COUNT(*)
              FROM accounts
              WHERE github_token = app_settings.github_token
          ) = 1"#,
    )
    .execute(pool)
    .await
    .map_err(|err| AppError::Storage(format!("backfill active account id: {err}")))?;

    Ok(())
}

async fn backfill_internal_timestamp_columns(pool: &SqlitePool) -> AppResult<()> {
    let statements = [
        r#"UPDATE accounts
        SET last_synced_at_ts = unixepoch(last_synced_at)
        WHERE last_synced_at_ts IS NULL
          AND last_synced_at IS NOT NULL"#,
        r#"UPDATE sync_runs
        SET started_at_ts = COALESCE(started_at_ts, unixepoch(started_at)),
            finished_at_ts = COALESCE(finished_at_ts, unixepoch(finished_at)),
            updated_at_ts = COALESCE(updated_at_ts, unixepoch(updated_at))
        WHERE started_at_ts IS NULL
           OR (finished_at IS NOT NULL AND finished_at_ts IS NULL)
           OR updated_at_ts IS NULL"#,
        r#"UPDATE tasks
        SET updated_at_ts = unixepoch(updated_at)
        WHERE updated_at_ts IS NULL
          AND updated_at IS NOT NULL"#,
    ];

    for statement in statements {
        sqlx::query(statement)
            .execute(pool)
            .await
            .map_err(|err| AppError::Storage(format!("backfill internal timestamps: {err}")))?;
    }

    Ok(())
}

async fn backfill_account_identity_columns(pool: &SqlitePool) -> AppResult<()> {
    sqlx::query(
        r#"UPDATE accounts
        SET storage_key = CAST(github_user_id AS TEXT)
        WHERE github_user_id IS NOT NULL
          AND storage_key IS NULL"#,
    )
    .execute(pool)
    .await
    .map_err(|err| AppError::Storage(format!("backfill account identity columns: {err}")))?;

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

async fn ensure_unique_index(
    pool: &SqlitePool,
    index_name: &str,
    target: &str,
    predicate: Option<&str>,
) -> AppResult<()> {
    let create = match predicate {
        Some(predicate) => {
            format!("CREATE UNIQUE INDEX IF NOT EXISTS {index_name} ON {target} WHERE {predicate}")
        }
        None => format!("CREATE UNIQUE INDEX IF NOT EXISTS {index_name} ON {target}"),
    };

    sqlx::query(&create)
        .execute(pool)
        .await
        .map_err(|err| AppError::Storage(format!("create unique index {index_name}: {err}")))?;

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

async fn ensure_vector_documents_model_scope(pool: &SqlitePool) -> AppResult<()> {
    let create_sql = sqlx::query_as::<_, (Option<String>,)>(
        "SELECT sql FROM sqlite_master WHERE type = 'table' AND name = 'vector_documents'",
    )
    .fetch_optional(pool)
    .await
    .map_err(|err| AppError::Storage(format!("load vector_documents table schema: {err}")))?
    .and_then(|(sql,)| sql);

    let Some(create_sql) = create_sql else {
        return Ok(());
    };

    let has_model_columns =
        create_sql.contains("embedding_provider") && create_sql.contains("embedding_model");
    let has_model_unique = create_sql.contains(
        "UNIQUE(entity_type, entity_id, document_kind, embedding_provider, embedding_model)",
    ) || create_sql.contains(
        "UNIQUE (entity_type, entity_id, document_kind, embedding_provider, embedding_model)",
    );
    if has_model_columns && has_model_unique {
        return Ok(());
    }

    let columns = table_columns(pool, "vector_documents").await?;
    let select_provider = if columns.contains("embedding_provider") {
        "COALESCE(embedding_provider, 'legacy')"
    } else {
        "'legacy'"
    };
    let select_model = if columns.contains("embedding_model") {
        "COALESCE(embedding_model, 'legacy')"
    } else {
        "'legacy'"
    };

    let mut tx = pool.begin().await.map_err(|err| {
        AppError::Storage(format!("begin vector_documents table migration: {err}"))
    })?;

    sqlx::query(
        r#"CREATE TABLE vector_documents__rebuilt (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            entity_type TEXT NOT NULL,
            entity_id INTEGER NOT NULL,
            document_kind TEXT NOT NULL,
            embedding_provider TEXT NOT NULL DEFAULT 'legacy',
            embedding_model TEXT NOT NULL DEFAULT 'legacy',
            vector_doc_id TEXT NOT NULL UNIQUE,
            source_text TEXT NOT NULL,
            indexed_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            UNIQUE(entity_type, entity_id, document_kind, embedding_provider, embedding_model)
        )"#,
    )
    .execute(&mut *tx)
    .await
    .map_err(|err| AppError::Storage(format!("create rebuilt vector_documents table: {err}")))?;

    let copy_sql = format!(
        r#"INSERT OR IGNORE INTO vector_documents__rebuilt (
            id,
            entity_type,
            entity_id,
            document_kind,
            embedding_provider,
            embedding_model,
            vector_doc_id,
            source_text,
            indexed_at
        )
        SELECT
            id,
            entity_type,
            entity_id,
            document_kind,
            {select_provider},
            {select_model},
            vector_doc_id,
            source_text,
            indexed_at
        FROM vector_documents"#
    );
    sqlx::query(&copy_sql)
        .execute(&mut *tx)
        .await
        .map_err(|err| {
            AppError::Storage(format!(
                "copy vector_documents rows into rebuilt table: {err}"
            ))
        })?;

    sqlx::query("DROP TABLE vector_documents")
        .execute(&mut *tx)
        .await
        .map_err(|err| AppError::Storage(format!("drop old vector_documents table: {err}")))?;

    sqlx::query("ALTER TABLE vector_documents__rebuilt RENAME TO vector_documents")
        .execute(&mut *tx)
        .await
        .map_err(|err| {
            AppError::Storage(format!("rename rebuilt vector_documents table: {err}"))
        })?;

    tx.commit().await.map_err(|err| {
        AppError::Storage(format!("commit vector_documents table migration: {err}"))
    })?;

    Ok(())
}

async fn ensure_task_kind_constraint(pool: &SqlitePool) -> AppResult<()> {
    let create_sql = sqlx::query_as::<_, (Option<String>,)>(
        "SELECT sql FROM sqlite_master WHERE type = 'table' AND name = 'tasks'",
    )
    .fetch_optional(pool)
    .await
    .map_err(|err| AppError::Storage(format!("load tasks table schema: {err}")))?
    .and_then(|(sql,)| sql);

    let Some(create_sql) = create_sql else {
        return Ok(());
    };

    if create_sql.contains("'build_repo_vector_index'") {
        return Ok(());
    }

    let mut tx = pool.begin().await.map_err(|err| {
        AppError::Storage(format!("begin tasks table constraint migration: {err}"))
    })?;

    sqlx::query(
        r#"CREATE TABLE tasks__rebuilt (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            kind TEXT NOT NULL CHECK (kind IN (
                'sync_stars',
                'fetch_repo_context',
                'analyze_repo',
                'build_repo_vector_index',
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
            updated_at_ts INTEGER,
            started_at TEXT,
            completed_at TEXT
        )"#,
    )
    .execute(&mut *tx)
    .await
    .map_err(|err| AppError::Storage(format!("create rebuilt tasks table: {err}")))?;

    sqlx::query(
        r#"INSERT INTO tasks__rebuilt (
            id,
            kind,
            status,
            payload_json,
            retry_count,
            last_error,
            created_at,
            updated_at,
            updated_at_ts,
            started_at,
            completed_at
        )
        SELECT
            id,
            kind,
            status,
            payload_json,
            retry_count,
            last_error,
            created_at,
            updated_at,
            updated_at_ts,
            started_at,
            completed_at
        FROM tasks"#,
    )
    .execute(&mut *tx)
    .await
    .map_err(|err| AppError::Storage(format!("copy tasks rows into rebuilt table: {err}")))?;

    sqlx::query("DROP TABLE tasks")
        .execute(&mut *tx)
        .await
        .map_err(|err| AppError::Storage(format!("drop old tasks table: {err}")))?;

    sqlx::query("ALTER TABLE tasks__rebuilt RENAME TO tasks")
        .execute(&mut *tx)
        .await
        .map_err(|err| AppError::Storage(format!("rename rebuilt tasks table: {err}")))?;

    sqlx::query("CREATE INDEX IF NOT EXISTS idx_tasks_status_id ON tasks(status, id)")
        .execute(&mut *tx)
        .await
        .map_err(|err| AppError::Storage(format!("recreate tasks status index: {err}")))?;

    tx.commit().await.map_err(|err| {
        AppError::Storage(format!("commit tasks table constraint migration: {err}"))
    })?;

    Ok(())
}
