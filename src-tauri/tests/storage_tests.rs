use std::fs;

use sqlx::{
    sqlite::{SqliteConnectOptions, SqlitePoolOptions},
    Row,
};
use startools_lib::storage::repositories::RepositoryListInput;
use startools_lib::storage::secrets::{
    account_secret_key, controller_secret_key, secret_key_for, SecretKind,
};
use startools_lib::storage::{AppSettings, Db, RepositoryInput, SettingsInput, UsageInput};

fn remove_sqlite_file_set(path: &std::path::Path) {
    let _ = fs::remove_file(path);
    let _ = fs::remove_file(path.with_extension("sqlite-wal"));
    let _ = fs::remove_file(path.with_extension("sqlite-shm"));
}

fn sample_repository_input(account_id: i64, github_id: i64) -> RepositoryInput {
    RepositoryInput {
        account_id,
        github_id,
        name: "tauri".to_string(),
        full_name: "tauri-apps/tauri".to_string(),
        owner_login: "tauri-apps".to_string(),
        owner_type: Some("Organization".to_string()),
        description: Some("Desktop apps".to_string()),
        topics: vec![
            " Desktop ".to_string(),
            "RUST".to_string(),
            "desktop".to_string(),
        ],
        language: Some("Rust".to_string()),
        license: Some("MIT".to_string()),
        visibility: Some("public".to_string()),
        archived: Some(false),
        disabled: Some(false),
        is_fork: Some(false),
        default_branch: Some("main".to_string()),
        homepage: Some("https://tauri.app".to_string()),
        stargazers_count: 100,
        watchers_count: 100,
        forks_count: 10,
        open_issues_count: Some(7),
        size: Some(1234),
        starred_at: Some("2026-04-01T10:00:00Z".to_string()),
        created_at: Some("2020-01-01T00:00:00Z".to_string()),
        updated_at: Some("2026-01-01T00:00:00Z".to_string()),
        pushed_at: Some("2026-01-02T00:00:00Z".to_string()),
        has_issues: Some(true),
        has_discussions: Some(false),
        has_wiki: Some(true),
        has_pages: Some(false),
        html_url: "https://github.com/tauri-apps/tauri".to_string(),
        is_starred: true,
    }
}

fn sample_output(summary: &str, quality_score: i64) -> startools_lib::ai::RepoAnalysisOutput {
    startools_lib::ai::RepoAnalysisOutput {
        summary: summary.to_string(),
        domains: vec!["tooling".to_string()],
        tech_stack: vec!["Rust".to_string()],
        use_cases: vec!["analysis".to_string()],
        maturity: "stable".to_string(),
        maintenance_status: "active".to_string(),
        learning_value: "high".to_string(),
        quality_score,
        activity_score: 70,
        risk_level: "low".to_string(),
        risk_notes: vec![],
        adoption_suggestion: "Use when relevant".to_string(),
        alternatives_or_related: vec![],
        recommended_for: vec!["developers".to_string()],
        not_recommended_for: vec![],
    }
}

#[tokio::test]
async fn file_database_uses_wal_and_long_busy_timeout() {
    let db_path = std::env::temp_dir().join(format!(
        "startools-db-config-{}.sqlite",
        uuid::Uuid::new_v4()
    ));

    let db = Db::connect(&db_path).await.unwrap();

    let journal_mode: String = sqlx::query_scalar("PRAGMA journal_mode")
        .fetch_one(db.pool())
        .await
        .unwrap();
    let busy_timeout_ms: i64 = sqlx::query_scalar("PRAGMA busy_timeout")
        .fetch_one(db.pool())
        .await
        .unwrap();
    let synchronous: i64 = sqlx::query_scalar("PRAGMA synchronous")
        .fetch_one(db.pool())
        .await
        .unwrap();

    assert_eq!(journal_mode.to_ascii_lowercase(), "wal");
    assert_eq!(busy_timeout_ms, 30_000);
    assert_eq!(synchronous, 1);

    drop(db);
    remove_sqlite_file_set(&db_path);
}

#[tokio::test]
async fn settings_round_trip_ignores_retired_github_client_secret() {
    let db = Db::in_memory().await.unwrap();
    db.upsert_settings(SettingsInput {
        github_client_id: Some("Iv1.local".to_string()),
        github_client_secret: Some("ghs_local".to_string()),
        github_token: Some("gho_local".to_string()),
        active_account_id: None,
        chat_provider: Some("openai-compatible".to_string()),
        chat_base_url: Some("https://api.example.test/v1".to_string()),
        chat_api_key: Some("sk-local".to_string()),
        chat_model: Some("gpt-test".to_string()),
        embedding_provider: Some("openai-compatible".to_string()),
        embedding_base_url: Some("https://api.example.test/v1".to_string()),
        embedding_api_key: Some("emb-local".to_string()),
        embedding_model: Some("text-embedding-test".to_string()),
        active_embedding_provider: Some("openai-compatible".to_string()),
        active_embedding_model: Some("text-embedding-active".to_string()),
        input_price_per_million: Some(1.0),
        output_price_per_million: Some(3.0),
    })
    .await
    .unwrap();

    let settings = db.get_settings().await.unwrap().unwrap();
    assert_eq!(settings.github_client_id.as_deref(), Some("Iv1.local"));
    assert_eq!(settings.github_client_secret, None);
    assert_eq!(settings.github_token.as_deref(), Some("gho_local"));
    assert_eq!(settings.chat_model.as_deref(), Some("gpt-test"));
    assert_eq!(
        settings.embedding_model.as_deref(),
        Some("text-embedding-test")
    );
    assert_eq!(
        settings.active_embedding_model.as_deref(),
        Some("text-embedding-active")
    );
    let sqlite_client_secret: Option<String> =
        sqlx::query_scalar("SELECT github_client_secret FROM app_settings WHERE id = 1")
            .fetch_one(db.pool())
            .await
            .unwrap();
    assert_eq!(sqlite_client_secret, None);
    assert_eq!(
        db.secret_store()
            .get(&secret_key_for(None, "github_client_secret"))
            .unwrap(),
        None
    );

    db.set_active_embedding_model("local-fastembed", "intfloat/multilingual-e5-base")
        .await
        .unwrap();

    let settings = db.get_settings().await.unwrap().unwrap();
    assert_eq!(
        settings.embedding_provider.as_deref(),
        Some("openai-compatible")
    );
    assert_eq!(
        settings.embedding_model.as_deref(),
        Some("text-embedding-test")
    );
    assert_eq!(
        settings.active_embedding_provider.as_deref(),
        Some("local-fastembed")
    );
    assert_eq!(
        settings.active_embedding_model.as_deref(),
        Some("intfloat/multilingual-e5-base")
    );
}

#[test]
fn secret_store_keys_are_scoped_by_account_and_kind() {
    assert_eq!(
        controller_secret_key(SecretKind::GithubToken),
        "startools:controller:github_token"
    );
    assert_eq!(
        account_secret_key(42, SecretKind::GithubToken),
        "startools:account:42:github_token"
    );
    assert_ne!(
        controller_secret_key(SecretKind::GithubToken),
        account_secret_key(42, SecretKind::GithubToken)
    );
    assert_ne!(
        account_secret_key(42, SecretKind::GithubToken),
        account_secret_key(7, SecretKind::GithubToken)
    );
    assert_ne!(
        controller_secret_key(SecretKind::ChatApiKey),
        controller_secret_key(SecretKind::EmbeddingApiKey)
    );
}

#[tokio::test]
async fn settings_secret_migration_clears_retired_client_secret_without_migrating_it() {
    let db = Db::in_memory().await.unwrap();
    sqlx::query(
        r#"INSERT INTO app_settings (
            id, github_client_id, github_client_secret, github_token, chat_api_key, embedding_api_key
        ) VALUES (1, 'Iv1.local', 'ghs_plain', 'gho_plain', 'sk_plain', 'emb_plain')"#,
    )
    .execute(db.pool())
    .await
    .unwrap();

    let settings = db.get_settings().await.unwrap().unwrap();

    assert_eq!(settings.github_client_secret, None);
    assert_eq!(settings.github_token.as_deref(), Some("gho_plain"));
    assert_eq!(settings.chat_api_key.as_deref(), Some("sk_plain"));
    assert_eq!(settings.embedding_api_key.as_deref(), Some("emb_plain"));

    let sqlite_plaintext: (Option<String>, Option<String>, Option<String>, Option<String>) =
        sqlx::query_as(
            "SELECT github_client_secret, github_token, chat_api_key, embedding_api_key FROM app_settings WHERE id = 1",
        )
        .fetch_one(db.pool())
        .await
        .unwrap();
    assert_eq!(sqlite_plaintext, (None, None, None, None));

    let store = db.secret_store();
    assert_eq!(
        store
            .get(&secret_key_for(None, "github_client_secret"))
            .unwrap(),
        None
    );
    assert_eq!(
        store
            .get(&controller_secret_key(SecretKind::GithubToken))
            .unwrap()
            .as_deref(),
        Some("gho_plain")
    );
}

#[tokio::test]
async fn clearing_optional_settings_deletes_secret_values() {
    let db = Db::in_memory().await.unwrap();
    db.upsert_settings(SettingsInput {
        github_client_id: Some("Iv1.local".to_string()),
        github_client_secret: Some("ghs_local".to_string()),
        github_token: Some("gho_local".to_string()),
        active_account_id: None,
        chat_provider: Some("openai-compatible".to_string()),
        chat_base_url: Some("https://api.example.test/v1".to_string()),
        chat_api_key: Some("sk-local".to_string()),
        chat_model: Some("gpt-test".to_string()),
        embedding_provider: Some("openai-compatible".to_string()),
        embedding_base_url: Some("https://api.example.test/v1".to_string()),
        embedding_api_key: Some("emb-local".to_string()),
        embedding_model: Some("text-embedding-test".to_string()),
        active_embedding_provider: None,
        active_embedding_model: None,
        input_price_per_million: None,
        output_price_per_million: None,
    })
    .await
    .unwrap();

    db.upsert_settings(SettingsInput {
        github_client_id: Some("Iv1.local".to_string()),
        github_client_secret: Some("ghs_local".to_string()),
        github_token: Some("gho_local".to_string()),
        active_account_id: None,
        chat_provider: Some("openai-compatible".to_string()),
        chat_base_url: Some("https://api.example.test/v1".to_string()),
        chat_api_key: None,
        chat_model: Some("gpt-test".to_string()),
        embedding_provider: Some("openai-compatible".to_string()),
        embedding_base_url: Some("https://api.example.test/v1".to_string()),
        embedding_api_key: None,
        embedding_model: Some("text-embedding-test".to_string()),
        active_embedding_provider: None,
        active_embedding_model: None,
        input_price_per_million: None,
        output_price_per_million: None,
    })
    .await
    .unwrap();

    let settings = db.get_settings().await.unwrap().unwrap();
    assert_eq!(settings.chat_api_key, None);
    assert_eq!(settings.embedding_api_key, None);
    let store = db.secret_store();
    assert_eq!(
        store
            .get(&controller_secret_key(SecretKind::ChatApiKey))
            .unwrap(),
        None
    );
    assert_eq!(
        store
            .get(&controller_secret_key(SecretKind::EmbeddingApiKey))
            .unwrap(),
        None
    );
}

#[tokio::test]
async fn set_active_embedding_model_creates_singleton_settings_row() {
    let db = Db::in_memory().await.unwrap();

    db.set_active_embedding_model("local-fastembed", "intfloat/multilingual-e5-base")
        .await
        .unwrap();

    let settings = db.get_settings().await.unwrap().unwrap();
    assert_eq!(
        settings.active_embedding_provider.as_deref(),
        Some("local-fastembed")
    );
    assert_eq!(
        settings.active_embedding_model.as_deref(),
        Some("intfloat/multilingual-e5-base")
    );
    assert_eq!(settings.embedding_provider, None);
    assert_eq!(settings.embedding_model, None);
}

#[tokio::test]
async fn repository_upsert_uses_account_and_github_id_identity() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token").await.unwrap();

    let id = db
        .upsert_repository(sample_repository_input(account_id, 42))
        .await
        .unwrap();

    let mut updated = sample_repository_input(account_id, 42);
    updated.description = Some("Desktop apps with web UIs".to_string());
    updated.topics = vec!["WebView".to_string()];
    updated.watchers_count = 101;
    updated.forks_count = 11;
    updated.is_starred = false;

    let id2 = db.upsert_repository(updated).await.unwrap();

    assert_eq!(id, id2);
    let repo = db.get_repository(id).await.unwrap().unwrap();
    assert_eq!(repo.watchers_count, 101);
    assert_eq!(repo.topics, vec!["webview".to_string()]);
    assert!(!repo.is_starred);
}

#[tokio::test]
async fn repository_upsert_round_trips_enriched_metadata_and_replaces_normalized_topics() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token").await.unwrap();

    let repository_id = db
        .upsert_repository(sample_repository_input(account_id, 42))
        .await
        .unwrap();

    let repo = db.get_repository(repository_id).await.unwrap().unwrap();
    assert_eq!(repo.full_name, "tauri-apps/tauri");
    assert_eq!(repo.owner_login, "tauri-apps");
    assert_eq!(repo.owner_type.as_deref(), Some("Organization"));
    assert_eq!(repo.language.as_deref(), Some("Rust"));
    assert_eq!(repo.license.as_deref(), Some("MIT"));
    assert_eq!(repo.visibility.as_deref(), Some("public"));
    assert_eq!(repo.archived, Some(false));
    assert_eq!(repo.disabled, Some(false));
    assert_eq!(repo.is_fork, Some(false));
    assert_eq!(repo.default_branch.as_deref(), Some("main"));
    assert_eq!(repo.homepage.as_deref(), Some("https://tauri.app"));
    assert_eq!(repo.stargazers_count, 100);
    assert_eq!(repo.watchers_count, 100);
    assert_eq!(repo.forks_count, 10);
    assert_eq!(repo.open_issues_count, Some(7));
    assert_eq!(repo.size, Some(1234));
    assert_eq!(repo.starred_at.as_deref(), Some("2026-04-01T10:00:00Z"));
    assert_eq!(repo.created_at.as_deref(), Some("2020-01-01T00:00:00Z"));
    assert_eq!(repo.updated_at.as_deref(), Some("2026-01-01T00:00:00Z"));
    assert_eq!(repo.pushed_at.as_deref(), Some("2026-01-02T00:00:00Z"));
    assert_eq!(repo.has_issues, Some(true));
    assert_eq!(repo.has_discussions, Some(false));
    assert_eq!(repo.has_wiki, Some(true));
    assert_eq!(repo.has_pages, Some(false));
    assert_eq!(repo.topics, vec!["desktop".to_string(), "rust".to_string()]);

    let topic_rows = sqlx::query(
        "SELECT topic FROM repository_topics WHERE repository_id = ?1 ORDER BY topic ASC",
    )
    .bind(repository_id)
    .fetch_all(db.pool())
    .await
    .unwrap();
    let topics = topic_rows
        .into_iter()
        .map(|row| row.get::<String, _>("topic"))
        .collect::<Vec<_>>();
    assert_eq!(topics, vec!["desktop".to_string(), "rust".to_string()]);

    let mut replacement = sample_repository_input(account_id, 42);
    replacement.topics = vec!["CLI".to_string(), "cli".to_string(), "  ".to_string()];
    replacement.license = None;
    replacement.homepage = None;

    db.upsert_repository(replacement).await.unwrap();

    let repo = db.get_repository(repository_id).await.unwrap().unwrap();
    assert_eq!(repo.topics, vec!["cli".to_string()]);
    assert_eq!(repo.license, None);
    assert_eq!(repo.homepage, None);

    let topic_count: (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM repository_topics WHERE repository_id = ?1")
            .bind(repository_id)
            .fetch_one(db.pool())
            .await
            .unwrap();
    assert_eq!(topic_count.0, 1);
}

#[tokio::test]
async fn repository_upsert_rolls_back_row_and_topic_changes_when_topic_replace_fails() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token").await.unwrap();
    let repository_id = db
        .upsert_repository(sample_repository_input(account_id, 42))
        .await
        .unwrap();

    sqlx::query(
        r#"CREATE TRIGGER fail_topic_replace
        BEFORE INSERT ON repository_topics
        WHEN NEW.topic = 'cli'
        BEGIN
            SELECT RAISE(FAIL, 'forced topic replace failure');
        END;"#,
    )
    .execute(db.pool())
    .await
    .unwrap();

    let mut replacement = sample_repository_input(account_id, 42);
    replacement.description = Some("This update must roll back".to_string());
    replacement.topics = vec!["cli".to_string()];
    replacement.stargazers_count = 999;

    let err = db.upsert_repository(replacement).await.unwrap_err();
    assert!(err.to_string().contains("forced topic replace failure"));

    let repo = db.get_repository(repository_id).await.unwrap().unwrap();
    assert_eq!(repo.description.as_deref(), Some("Desktop apps"));
    assert_eq!(repo.stargazers_count, 100);
    assert_eq!(repo.topics, vec!["desktop".to_string(), "rust".to_string()]);
}

#[tokio::test]
async fn migrations_upgrade_existing_repository_table_and_create_metadata_tables() {
    let db_path =
        std::env::temp_dir().join(format!("startools-task2-{}.sqlite", uuid::Uuid::new_v4()));
    let options = SqliteConnectOptions::new()
        .filename(&db_path)
        .create_if_missing(true);
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(options)
        .await
        .unwrap();

    sqlx::query(
        r#"CREATE TABLE repositories (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            account_id INTEGER NOT NULL,
            github_id INTEGER NOT NULL,
            owner TEXT NOT NULL,
            name TEXT NOT NULL,
            description TEXT,
            primary_language TEXT,
            stars INTEGER NOT NULL DEFAULT 0,
            forks INTEGER NOT NULL DEFAULT 0,
            html_url TEXT NOT NULL,
            synced_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            UNIQUE(account_id, github_id)
        )"#,
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        r#"INSERT INTO repositories (
            id, account_id, github_id, owner, name, description, primary_language, stars, forks, html_url
        ) VALUES (1, 9, 42, 'tauri-apps', 'tauri', 'Desktop apps', 'Rust', 100, 10, 'https://github.com/tauri-apps/tauri')"#,
    )
    .execute(&pool)
    .await
    .unwrap();
    pool.close().await;

    let db = Db::connect(&db_path).await.unwrap();

    let repo = db.get_repository(1).await.unwrap().unwrap();
    assert_eq!(repo.account_id, 9);
    assert_eq!(repo.github_id, 42);
    assert_eq!(repo.full_name, "tauri-apps/tauri");
    assert_eq!(repo.owner_login, "tauri-apps");
    assert_eq!(repo.language.as_deref(), Some("Rust"));
    assert_eq!(repo.stargazers_count, 100);
    assert_eq!(repo.forks_count, 10);
    assert!(repo.is_starred);
    assert!(repo.topics.is_empty());

    for table_name in [
        "repository_topics",
        "github_star_lists",
        "github_star_list_items",
    ] {
        let exists: (i64,) =
            sqlx::query_as("SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1")
                .bind(table_name)
                .fetch_one(db.pool())
                .await
                .unwrap();
        assert_eq!(exists.0, 1, "missing table {table_name}");
    }

    let duplicate_topic = sqlx::query(
        "INSERT INTO repository_topics (repository_id, topic) VALUES (?1, ?2), (?1, ?2)",
    )
    .bind(repo.id)
    .bind("rust")
    .execute(db.pool())
    .await;
    assert!(duplicate_topic.is_err());

    drop(db);
    let _ = fs::remove_file(&db_path);
}

#[tokio::test]
async fn migrations_create_common_lookup_indexes() {
    let db = Db::in_memory().await.unwrap();

    assert_index_columns(db.pool(), "repositories", &["account_id"]).await;
    assert_index_columns(db.pool(), "repository_topics", &["repository_id"]).await;
    assert_index_columns(db.pool(), "collection_items", &["collection_id"]).await;
    assert_index_columns(db.pool(), "vector_documents", &["entity_type", "entity_id"]).await;
}

async fn assert_index_columns(
    pool: &sqlx::SqlitePool,
    table_name: &str,
    expected_columns: &[&str],
) {
    let pragma = format!("PRAGMA index_list({table_name})");
    let index_rows = sqlx::query(&pragma).fetch_all(pool).await.unwrap();

    for row in index_rows {
        let index_name: String = row.try_get("name").unwrap();
        let index_pragma = format!("PRAGMA index_info({index_name})");
        let columns = sqlx::query(&index_pragma)
            .fetch_all(pool)
            .await
            .unwrap()
            .into_iter()
            .map(|row| row.try_get::<String, _>("name").unwrap())
            .collect::<Vec<_>>();

        if columns == expected_columns {
            return;
        }
    }

    panic!(
        "missing index on {table_name}({})",
        expected_columns.join(", ")
    );
}

#[tokio::test]
async fn migration_backfills_active_account_id_only_for_unambiguous_token_match() {
    let unique_db_path = std::env::temp_dir().join(format!(
        "startools-active-account-unique-{}.sqlite",
        uuid::Uuid::new_v4()
    ));
    let unique_options = SqliteConnectOptions::new()
        .filename(&unique_db_path)
        .create_if_missing(true);
    let unique_pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(unique_options)
        .await
        .unwrap();

    sqlx::query(
        r#"CREATE TABLE accounts (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            github_login TEXT NOT NULL UNIQUE,
            github_token TEXT NOT NULL,
            created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
        )"#,
    )
    .execute(&unique_pool)
    .await
    .unwrap();
    sqlx::query(
        r#"CREATE TABLE app_settings (
            id INTEGER PRIMARY KEY CHECK (id = 1),
            github_token TEXT
        )"#,
    )
    .execute(&unique_pool)
    .await
    .unwrap();
    sqlx::query(
        r#"INSERT INTO accounts (id, github_login, github_token)
        VALUES
            (1, 'alpha', 'token-alpha'),
            (2, 'beta', 'token-beta')"#,
    )
    .execute(&unique_pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO app_settings (id, github_token) VALUES (1, 'token-beta')")
        .execute(&unique_pool)
        .await
        .unwrap();
    unique_pool.close().await;

    let unique_db = Db::connect(&unique_db_path).await.unwrap();
    let unique_active_account_id: Option<i64> =
        sqlx::query_scalar("SELECT active_account_id FROM app_settings WHERE id = 1")
            .fetch_one(unique_db.pool())
            .await
            .unwrap();
    assert_eq!(unique_active_account_id, Some(2));
    drop(unique_db);
    remove_sqlite_file_set(&unique_db_path);

    let ambiguous_db_path = std::env::temp_dir().join(format!(
        "startools-active-account-ambiguous-{}.sqlite",
        uuid::Uuid::new_v4()
    ));
    let ambiguous_options = SqliteConnectOptions::new()
        .filename(&ambiguous_db_path)
        .create_if_missing(true);
    let ambiguous_pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(ambiguous_options)
        .await
        .unwrap();

    sqlx::query(
        r#"CREATE TABLE accounts (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            github_login TEXT NOT NULL UNIQUE,
            github_token TEXT NOT NULL,
            created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
        )"#,
    )
    .execute(&ambiguous_pool)
    .await
    .unwrap();
    sqlx::query(
        r#"CREATE TABLE app_settings (
            id INTEGER PRIMARY KEY CHECK (id = 1),
            github_token TEXT
        )"#,
    )
    .execute(&ambiguous_pool)
    .await
    .unwrap();
    sqlx::query(
        r#"INSERT INTO accounts (id, github_login, github_token)
        VALUES
            (1, 'alpha', 'shared-token'),
            (2, 'beta', 'shared-token')"#,
    )
    .execute(&ambiguous_pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO app_settings (id, github_token) VALUES (1, 'shared-token')")
        .execute(&ambiguous_pool)
        .await
        .unwrap();
    ambiguous_pool.close().await;

    let ambiguous_db = Db::connect(&ambiguous_db_path).await.unwrap();
    let ambiguous_active_account_id: Option<i64> =
        sqlx::query_scalar("SELECT active_account_id FROM app_settings WHERE id = 1")
            .fetch_one(ambiguous_db.pool())
            .await
            .unwrap();
    assert_eq!(ambiguous_active_account_id, None);
    drop(ambiguous_db);
    remove_sqlite_file_set(&ambiguous_db_path);
}

#[tokio::test]
async fn usage_records_sum_cost() {
    let db = Db::in_memory().await.unwrap();
    db.insert_usage(UsageInput {
        task_id: None,
        provider: "openai-compatible".to_string(),
        model: "gpt-test".to_string(),
        input_tokens: Some(1_000),
        output_tokens: Some(500),
        total_tokens: Some(1_500),
        raw_usage_json: Some(serde_json::json!({"total_tokens": 1500})),
        input_price_per_million: Some(2.0),
        output_price_per_million: Some(8.0),
    })
    .await
    .unwrap();

    let total = db.usage_totals().await.unwrap();
    assert_eq!(total.total_tokens, 1_500);
    assert_eq!(total.estimated_cost_usd, 0.006);
}

#[tokio::test]
async fn usage_totals_keep_token_sum_when_pricing_or_breakdown_is_missing() {
    let db = Db::in_memory().await.unwrap();
    db.insert_usage(UsageInput {
        task_id: None,
        provider: "openai-compatible".to_string(),
        model: "gpt-test".to_string(),
        input_tokens: None,
        output_tokens: None,
        total_tokens: Some(250),
        raw_usage_json: None,
        input_price_per_million: None,
        output_price_per_million: None,
    })
    .await
    .unwrap();
    db.insert_usage(UsageInput {
        task_id: None,
        provider: "openai-compatible".to_string(),
        model: "gpt-test".to_string(),
        input_tokens: Some(100),
        output_tokens: Some(50),
        total_tokens: Some(125),
        raw_usage_json: None,
        input_price_per_million: None,
        output_price_per_million: None,
    })
    .await
    .unwrap();

    let total = db.usage_totals().await.unwrap();
    assert_eq!(total.total_tokens, 375);
    assert_eq!(total.estimated_cost_usd, 0.0);
}

#[test]
fn app_settings_serialization_omits_secrets_and_debug_redacts_them() {
    let settings = AppSettings {
        github_client_id: Some("Iv1.local".to_string()),
        github_client_secret: Some("ghs_local".to_string()),
        github_token: Some("gho_local".to_string()),
        active_account_id: None,
        chat_provider: Some("openai-compatible".to_string()),
        chat_base_url: Some("https://api.example.test/v1".to_string()),
        chat_api_key: Some("sk-local".to_string()),
        chat_model: Some("gpt-test".to_string()),
        embedding_provider: Some("openai-compatible".to_string()),
        embedding_base_url: Some("https://api.example.test/v1".to_string()),
        embedding_api_key: Some("emb-local".to_string()),
        embedding_model: Some("text-embedding-test".to_string()),
        active_embedding_provider: None,
        active_embedding_model: None,
        input_price_per_million: Some(1.0),
        output_price_per_million: Some(3.0),
    };

    let value = serde_json::to_value(&settings).unwrap();
    assert_eq!(value["chat_model"], "gpt-test");
    assert_eq!(value["github_client_id"], "Iv1.local");
    assert!(value.get("github_client_secret").is_none());
    assert!(value.get("github_token").is_none());
    assert!(value.get("chat_api_key").is_none());
    assert!(value.get("embedding_api_key").is_none());

    let debug = format!("{settings:?}");
    assert!(debug.contains("<redacted>"));
    assert!(!debug.contains("ghs_local"));
    assert!(!debug.contains("gho_local"));
    assert!(!debug.contains("sk-local"));
    assert!(!debug.contains("emb-local"));
}

#[tokio::test]
async fn first_unanalyzed_starred_repository_skips_existing_analysis_and_unstarred() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token").await.unwrap();
    let mut analyzed = sample_repository_input(account_id, 1);
    analyzed.name = "analyzed".to_string();
    analyzed.full_name = "octo/analyzed".to_string();
    analyzed.owner_login = "octo".to_string();
    analyzed.owner_type = None;
    analyzed.topics = vec![];
    analyzed.stargazers_count = 10;
    analyzed.watchers_count = 10;
    analyzed.forks_count = 1;
    analyzed.html_url = "https://github.com/octo/analyzed".to_string();
    let first = db.upsert_repository(analyzed).await.unwrap();
    let mut candidate = sample_repository_input(account_id, 2);
    candidate.name = "candidate".to_string();
    candidate.full_name = "octo/candidate".to_string();
    candidate.owner_login = "octo".to_string();
    candidate.owner_type = None;
    candidate.topics = vec![];
    candidate.language = Some("TypeScript".to_string());
    candidate.stargazers_count = 20;
    candidate.watchers_count = 20;
    candidate.forks_count = 2;
    candidate.html_url = "https://github.com/octo/candidate".to_string();
    let second = db.upsert_repository(candidate).await.unwrap();
    let mut unstarred = sample_repository_input(account_id, 3);
    unstarred.name = "unstarred".to_string();
    unstarred.full_name = "octo/unstarred".to_string();
    unstarred.owner_login = "octo".to_string();
    unstarred.owner_type = None;
    unstarred.topics = vec![];
    unstarred.language = None;
    unstarred.stargazers_count = 30;
    unstarred.watchers_count = 30;
    unstarred.forks_count = 3;
    unstarred.html_url = "https://github.com/octo/unstarred".to_string();
    unstarred.is_starred = false;
    db.upsert_repository(unstarred).await.unwrap();
    db.upsert_repo_analysis(first, &sample_output("Already analyzed", 80))
        .await
        .unwrap();

    let repo = db
        .first_unanalyzed_starred_repository(account_id)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(repo.id, second);
    assert_eq!(repo.name, "candidate");
}

#[tokio::test]
async fn list_repositories_default_sort_puts_ready_repositories_first_then_recently_starred() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token").await.unwrap();

    let mut pending_recent = sample_repository_input(account_id, 10);
    pending_recent.name = "pending-recent".to_string();
    pending_recent.full_name = "octo/pending-recent".to_string();
    pending_recent.owner_login = "octo".to_string();
    pending_recent.starred_at = Some("2026-04-18T00:00:00Z".to_string());
    let pending_recent_id = db.upsert_repository(pending_recent).await.unwrap();

    let mut ready_older = sample_repository_input(account_id, 11);
    ready_older.name = "ready-older".to_string();
    ready_older.full_name = "octo/ready-older".to_string();
    ready_older.owner_login = "octo".to_string();
    ready_older.starred_at = Some("2026-04-10T00:00:00Z".to_string());
    let ready_older_id = db.upsert_repository(ready_older).await.unwrap();
    db.upsert_repo_analysis(ready_older_id, &sample_output("Older ready summary", 70))
        .await
        .unwrap();

    let mut ready_recent = sample_repository_input(account_id, 12);
    ready_recent.name = "ready-recent".to_string();
    ready_recent.full_name = "octo/ready-recent".to_string();
    ready_recent.owner_login = "octo".to_string();
    ready_recent.starred_at = Some("2026-04-12T00:00:00Z".to_string());
    let ready_recent_id = db.upsert_repository(ready_recent).await.unwrap();
    db.upsert_repo_analysis(ready_recent_id, &sample_output("Recent ready summary", 90))
        .await
        .unwrap();

    let rows = db
        .list_repositories(account_id, &RepositoryListInput::default())
        .await
        .unwrap();

    assert_eq!(
        rows.iter().map(|row| row.id).collect::<Vec<_>>(),
        vec![ready_recent_id, ready_older_id, pending_recent_id]
    );
    assert_eq!(rows[0].analysis_status, "ready");
    assert_eq!(rows[0].quality_score, Some(90));
    assert_eq!(
        rows[0].ai_summary_snippet.as_deref(),
        Some("Recent ready summary")
    );
}

#[tokio::test]
async fn list_repositories_applies_composable_metadata_filters() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token").await.unwrap();

    let mut matching = sample_repository_input(account_id, 20);
    matching.name = "tauri".to_string();
    matching.full_name = "tauri-apps/tauri".to_string();
    matching.owner_login = "tauri-apps".to_string();
    matching.description = Some("Desktop runtime".to_string());
    matching.topics = vec!["desktop".to_string(), "rust".to_string()];
    matching.language = Some("Rust".to_string());
    matching.archived = Some(false);
    matching.starred_at = Some("2026-04-12T00:00:00Z".to_string());
    matching.pushed_at = Some("2026-04-15T00:00:00Z".to_string());
    let matching_id = db.upsert_repository(matching).await.unwrap();
    db.upsert_repo_analysis(matching_id, &sample_output("Desktop app framework", 88))
        .await
        .unwrap();

    let mut wrong_topic = sample_repository_input(account_id, 21);
    wrong_topic.name = "axum".to_string();
    wrong_topic.full_name = "tokio-rs/axum".to_string();
    wrong_topic.owner_login = "tokio-rs".to_string();
    wrong_topic.description = Some("Web framework".to_string());
    wrong_topic.topics = vec!["web".to_string()];
    wrong_topic.language = Some("Rust".to_string());
    wrong_topic.starred_at = Some("2026-04-13T00:00:00Z".to_string());
    wrong_topic.pushed_at = Some("2026-04-15T00:00:00Z".to_string());
    let wrong_topic_id = db.upsert_repository(wrong_topic).await.unwrap();
    db.upsert_repo_analysis(wrong_topic_id, &sample_output("Web framework", 77))
        .await
        .unwrap();

    let mut pending = sample_repository_input(account_id, 22);
    pending.name = "wry".to_string();
    pending.full_name = "tauri-apps/wry".to_string();
    pending.owner_login = "tauri-apps".to_string();
    pending.description = Some("Desktop webview".to_string());
    pending.topics = vec!["desktop".to_string()];
    pending.language = Some("Rust".to_string());
    pending.starred_at = Some("2026-04-14T00:00:00Z".to_string());
    pending.pushed_at = Some("2026-04-16T00:00:00Z".to_string());
    db.upsert_repository(pending).await.unwrap();

    let rows = db
        .list_repositories(
            account_id,
            &RepositoryListInput {
                query: Some("desktop".to_string()),
                analysis_status: Some("ready".to_string()),
                languages: vec!["rust".to_string()],
                topics: vec!["desktop".to_string()],
                starred_from: Some("2026-04-01T00:00:00Z".to_string()),
                starred_to: Some("2026-04-30T00:00:00Z".to_string()),
                pushed_after: Some("2026-04-10T00:00:00Z".to_string()),
                archived: Some(false),
                sort: Some("default".to_string()),
            },
        )
        .await
        .unwrap();

    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].id, matching_id);
    assert_eq!(rows[0].full_name, "tauri-apps/tauri");
    assert_eq!(rows[0].topics, vec!["desktop", "rust"]);
}

#[tokio::test]
async fn repository_list_and_first_unanalyzed_are_scoped_to_account() {
    let db = Db::in_memory().await.unwrap();
    let first_account_id = db.upsert_account("first", "token-1").await.unwrap();
    let second_account_id = db.upsert_account("second", "token-2").await.unwrap();

    let mut legacy = sample_repository_input(first_account_id, 201);
    legacy.name = "legacy".to_string();
    legacy.full_name = "first/legacy".to_string();
    legacy.owner_login = "first".to_string();
    let legacy_id = db.upsert_repository(legacy).await.unwrap();

    let mut current = sample_repository_input(second_account_id, 301);
    current.name = "current".to_string();
    current.full_name = "second/current".to_string();
    current.owner_login = "second".to_string();
    let current_id = db.upsert_repository(current).await.unwrap();

    let first_rows = db
        .list_repositories(first_account_id, &RepositoryListInput::default())
        .await
        .unwrap();
    let second_rows = db
        .list_repositories(second_account_id, &RepositoryListInput::default())
        .await
        .unwrap();

    assert_eq!(
        first_rows.iter().map(|row| row.id).collect::<Vec<_>>(),
        vec![legacy_id]
    );
    assert_eq!(
        second_rows.iter().map(|row| row.id).collect::<Vec<_>>(),
        vec![current_id]
    );

    assert_eq!(
        db.first_unanalyzed_starred_repository(first_account_id)
            .await
            .unwrap()
            .unwrap()
            .id,
        legacy_id
    );
    assert_eq!(
        db.first_unanalyzed_starred_repository(second_account_id)
            .await
            .unwrap()
            .unwrap()
            .id,
        current_id
    );
}
