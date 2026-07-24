use startools_lib::error::{AppError, AppResult};
use startools_lib::storage::secrets::{
    account_secret_key, secret_key_for, InMemorySecretStore, SecretKind, SecretStore,
};
use startools_lib::storage::{Db, SettingsInput};
use std::sync::{
    atomic::{AtomicBool, AtomicU8, Ordering},
    Arc, Mutex,
};

#[derive(Default)]
struct ToggleFailSecretStore {
    inner: InMemorySecretStore,
    fail_set: AtomicBool,
    fail_delete: AtomicBool,
}

impl SecretStore for ToggleFailSecretStore {
    fn set_secret(&self, key: &str, value: &str) -> AppResult<()> {
        if self.fail_set.load(Ordering::SeqCst) {
            return Err(AppError::Storage("injected secret set failure".to_string()));
        }
        self.inner.set_secret(key, value)
    }

    fn get_secret(&self, key: &str) -> AppResult<Option<String>> {
        self.inner.get_secret(key)
    }

    fn delete_secret(&self, key: &str) -> AppResult<()> {
        if self.fail_delete.load(Ordering::SeqCst) {
            return Err(AppError::Storage(
                "injected secret delete failure".to_string(),
            ));
        }
        self.inner.delete_secret(key)
    }
}

#[derive(Default)]
struct ReadBackSecretStore {
    inner: InMemorySecretStore,
    read_back_mode: AtomicU8,
    write_seen: AtomicBool,
}

#[derive(Default)]
struct RejectClientSecretAccessStore {
    inner: InMemorySecretStore,
}

#[derive(Default)]
struct InitialAccountReadFailSecretStore {
    inner: InMemorySecretStore,
}

#[derive(Default)]
struct FailActiveHydrateSecretStore {
    written_values: Mutex<Vec<String>>,
}

impl SecretStore for RejectClientSecretAccessStore {
    fn set_secret(&self, key: &str, value: &str) -> AppResult<()> {
        if key == secret_key_for(None, "github_client_secret") {
            return Err(AppError::Storage(
                "unexpected legacy client-secret access".to_string(),
            ));
        }
        self.inner.set_secret(key, value)
    }

    fn get_secret(&self, key: &str) -> AppResult<Option<String>> {
        if key == secret_key_for(None, "github_client_secret") {
            return Err(AppError::Storage(
                "unexpected legacy client-secret access".to_string(),
            ));
        }
        self.inner.get_secret(key)
    }

    fn delete_secret(&self, key: &str) -> AppResult<()> {
        if key == secret_key_for(None, "github_client_secret") {
            return Err(AppError::Storage(
                "unexpected legacy client-secret access".to_string(),
            ));
        }
        self.inner.delete_secret(key)
    }
}

impl SecretStore for InitialAccountReadFailSecretStore {
    fn set_secret(&self, key: &str, value: &str) -> AppResult<()> {
        self.inner.set_secret(key, value)
    }

    fn get_secret(&self, key: &str) -> AppResult<Option<String>> {
        if key.starts_with("startools:account:") && key.ends_with(":github_token") {
            return Err(AppError::Storage(
                "raw initial read failure containing candidate-account-token".to_string(),
            ));
        }
        self.inner.get_secret(key)
    }

    fn delete_secret(&self, key: &str) -> AppResult<()> {
        self.inner.delete_secret(key)
    }
}

impl SecretStore for FailActiveHydrateSecretStore {
    fn set_secret(&self, _key: &str, value: &str) -> AppResult<()> {
        self.written_values.lock().unwrap().push(value.to_string());
        Ok(())
    }

    fn get_secret(&self, key: &str) -> AppResult<Option<String>> {
        if key == secret_key_for(None, "github_token") {
            return Err(AppError::Storage(
                "injected active secret hydrate failure".to_string(),
            ));
        }
        Ok(None)
    }

    fn delete_secret(&self, _key: &str) -> AppResult<()> {
        Ok(())
    }
}

impl ReadBackSecretStore {
    fn set_read_back_mode(&self, mode: u8) {
        self.write_seen.store(false, Ordering::SeqCst);
        self.read_back_mode.store(mode, Ordering::SeqCst);
    }
}

impl SecretStore for ReadBackSecretStore {
    fn set_secret(&self, key: &str, value: &str) -> AppResult<()> {
        self.inner.set_secret(key, value)?;
        let mode = self.read_back_mode.load(Ordering::SeqCst);
        if mode != 0 {
            self.write_seen.store(true, Ordering::SeqCst);
        }
        if mode == 4 {
            self.read_back_mode.store(0, Ordering::SeqCst);
            return Err(AppError::Storage(format!(
                "injected partial write failure for {value}"
            )));
        }
        Ok(())
    }

    fn get_secret(&self, key: &str) -> AppResult<Option<String>> {
        if self.write_seen.load(Ordering::SeqCst) {
            return match self.read_back_mode.load(Ordering::SeqCst) {
                1 => Ok(None),
                2 => Ok(Some("different-value".to_string())),
                3 => Err(AppError::Storage("injected read-back failure".to_string())),
                _ => self.inner.get_secret(key),
            };
        }
        self.inner.get_secret(key)
    }

    fn delete_secret(&self, key: &str) -> AppResult<()> {
        self.inner.delete_secret(key)
    }
}

#[test]
fn secret_store_keys_are_scoped_by_account_and_kind() {
    assert_eq!(
        secret_key_for(None, "chat_api_key"),
        "startools:controller:chat_api_key"
    );
    assert_eq!(
        secret_key_for(Some(42), "github_token"),
        "startools:account:42:github_token"
    );
    assert_ne!(
        secret_key_for(None, "github_token"),
        secret_key_for(Some(42), "github_token")
    );
    assert_ne!(
        secret_key_for(Some(42), "github_token"),
        secret_key_for(Some(7), "github_token")
    );
    assert_ne!(
        secret_key_for(None, "chat_api_key"),
        secret_key_for(None, "embedding_api_key")
    );
}

#[tokio::test]
async fn settings_secret_migration_clears_sqlite_plaintext_and_hydrates_returned_settings() {
    let db = Db::controller_in_memory().await.unwrap();
    let store = InMemorySecretStore::default();
    sqlx::query(
        r#"INSERT INTO app_settings (
            id, github_client_id, github_client_secret, github_token, chat_api_key, embedding_api_key
        ) VALUES (1, 'Iv1.local', 'ghs_plain', 'gho_plain', 'sk_plain', 'emb_plain')"#,
    )
    .execute(db.pool())
    .await
    .unwrap();

    let settings = db.get_settings_with_secrets(&store).await.unwrap().unwrap();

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

    assert_eq!(
        store
            .get_secret(&secret_key_for(None, "github_client_secret"))
            .unwrap(),
        None
    );
    assert_eq!(
        store
            .get_secret(&secret_key_for(None, "github_token"))
            .unwrap()
            .as_deref(),
        Some("gho_plain")
    );
}

#[tokio::test]
async fn settings_secret_clear_deletes_secret_store_values() {
    let db = Db::controller_in_memory().await.unwrap();
    let store = InMemorySecretStore::default();

    db.upsert_settings_with_secrets(
        SettingsInput {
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
        },
        &store,
    )
    .await
    .unwrap();

    db.upsert_settings_with_secrets(
        SettingsInput {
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
        },
        &store,
    )
    .await
    .unwrap();

    let settings = db.get_settings_with_secrets(&store).await.unwrap().unwrap();
    assert_eq!(settings.chat_api_key, None);
    assert_eq!(settings.embedding_api_key, None);
    assert_eq!(
        store
            .get_secret(&secret_key_for(None, "chat_api_key"))
            .unwrap(),
        None
    );
    assert_eq!(
        store
            .get_secret(&secret_key_for(None, "embedding_api_key"))
            .unwrap(),
        None
    );
}

#[tokio::test]
async fn github_token_for_account_migrates_plaintext_and_hydrates_secret() {
    let db = Db::controller_in_memory().await.unwrap();
    sqlx::query(
        r#"INSERT INTO accounts (id, github_user_id, storage_key, github_login, github_token)
        VALUES (7, 700, '700', 'octo', 'gho_plain')"#,
    )
    .execute(db.pool())
    .await
    .unwrap();

    assert_eq!(
        db.github_token_for_account(7).await.unwrap().as_deref(),
        Some("gho_plain")
    );

    let sqlite_token: String = sqlx::query_scalar("SELECT github_token FROM accounts WHERE id = 7")
        .fetch_one(db.pool())
        .await
        .unwrap();
    assert_eq!(sqlite_token, "");

    assert_eq!(
        db.secret_store()
            .get_secret(&account_secret_key(7, SecretKind::GithubToken))
            .unwrap()
            .as_deref(),
        Some("gho_plain")
    );
    assert_eq!(
        db.github_token_for_account(7).await.unwrap().as_deref(),
        Some("gho_plain")
    );
}

#[tokio::test]
async fn account_upsert_stores_github_token_outside_sqlite() {
    let db = Db::controller_in_memory().await.unwrap();
    let account_id = db
        .upsert_account_identity(701, "monalisa", "gho_new")
        .await
        .unwrap();

    let sqlite_token: String =
        sqlx::query_scalar("SELECT github_token FROM accounts WHERE id = ?1")
            .bind(account_id)
            .fetch_one(db.pool())
            .await
            .unwrap();
    assert_eq!(sqlite_token, "");

    assert_eq!(
        db.secret_store()
            .get_secret(&account_secret_key(account_id, SecretKind::GithubToken))
            .unwrap()
            .as_deref(),
        Some("gho_new")
    );
    assert_eq!(
        db.github_token_for_account(account_id)
            .await
            .unwrap()
            .as_deref(),
        Some("gho_new")
    );
}

#[tokio::test]
async fn retired_client_secret_plaintext_is_cleared_before_active_secret_hydration() {
    let db = Db::controller_in_memory().await.unwrap();
    let store = FailActiveHydrateSecretStore::default();
    sqlx::query(
        r#"INSERT INTO app_settings (id, github_client_secret)
        VALUES (1, 'legacy-client-plaintext')"#,
    )
    .execute(db.pool())
    .await
    .unwrap();

    let error = db.get_settings_with_secrets(&store).await.unwrap_err();

    assert!(matches!(error, AppError::Storage(_)));
    let sqlite_client_secret: Option<String> =
        sqlx::query_scalar("SELECT github_client_secret FROM app_settings WHERE id = 1")
            .fetch_one(db.pool())
            .await
            .unwrap();
    assert_eq!(sqlite_client_secret, None);
    assert!(!store
        .written_values
        .lock()
        .unwrap()
        .iter()
        .any(|value| value == "legacy-client-plaintext"));
}

#[tokio::test]
async fn account_identity_upsert_clears_matching_legacy_plaintext_token() {
    let db = Db::controller_in_memory().await.unwrap();
    let seeded_account_id = sqlx::query(
        r#"INSERT INTO accounts (github_user_id, storage_key, github_login, github_token)
        VALUES (701, '701', 'matching-login', 'legacy-account-plaintext')"#,
    )
    .execute(db.pool())
    .await
    .unwrap()
    .last_insert_rowid();

    let account_id = db
        .upsert_account_identity(701, "matching-login", "replacement-account-token")
        .await
        .unwrap();

    assert_eq!(account_id, seeded_account_id);
    let sqlite_token: String =
        sqlx::query_scalar("SELECT github_token FROM accounts WHERE id = ?1")
            .bind(account_id)
            .fetch_one(db.pool())
            .await
            .unwrap();
    assert_eq!(sqlite_token, "");
    assert_eq!(
        db.secret_store()
            .get_secret(&account_secret_key(account_id, SecretKind::GithubToken))
            .unwrap()
            .as_deref(),
        Some("replacement-account-token")
    );
}

#[tokio::test]
async fn settings_save_and_read_never_access_legacy_client_secret_key() {
    let db = Db::controller_in_memory().await.unwrap();
    let store = RejectClientSecretAccessStore::default();

    db.upsert_settings_with_secrets(
        SettingsInput {
            github_client_id: Some("legacy-client-id".to_string()),
            github_client_secret: Some("ignored-client-value".to_string()),
            github_token: Some("controller-value".to_string()),
            active_account_id: None,
            chat_provider: None,
            chat_base_url: None,
            chat_api_key: None,
            chat_model: None,
            embedding_provider: None,
            embedding_base_url: None,
            embedding_api_key: None,
            embedding_model: None,
            active_embedding_provider: None,
            active_embedding_model: None,
            input_price_per_million: None,
            output_price_per_million: None,
        },
        &store,
    )
    .await
    .unwrap();

    let settings = db.get_settings_with_secrets(&store).await.unwrap().unwrap();
    assert_eq!(
        settings.github_client_id.as_deref(),
        Some("legacy-client-id")
    );
    assert_eq!(settings.github_client_secret, None);
}

#[tokio::test]
async fn account_token_read_back_failures_roll_back_identity_and_restore_previous_secret() {
    for mode in [1, 2, 3] {
        let store = Arc::new(ReadBackSecretStore::default());
        let db = Db::controller_in_memory()
            .await
            .unwrap()
            .with_secret_store(store.clone());
        let account_id = db
            .upsert_account_identity(701, "previous-login", "previous-value")
            .await
            .unwrap();
        store.set_read_back_mode(mode);

        let error = db
            .upsert_account_identity(701, "updated-login", "replacement-value")
            .await
            .unwrap_err();

        store.set_read_back_mode(0);
        let account = db.account_by_github_user_id(701).await.unwrap().unwrap();
        assert_eq!(account.github_login, "previous-login");
        assert_eq!(account.id, account_id);
        assert_eq!(
            store
                .get_secret(&account_secret_key(account_id, SecretKind::GithubToken))
                .unwrap()
                .as_deref(),
            Some("previous-value")
        );
        let message = error.to_string();
        assert!(!message.contains("replacement-value"));
        assert!(!message.contains("previous-value"));
    }
}

#[tokio::test]
async fn account_initial_secret_read_failure_rolls_back_with_generic_error() {
    let store = Arc::new(InitialAccountReadFailSecretStore::default());
    let db = Db::controller_in_memory()
        .await
        .unwrap()
        .with_secret_store(store);

    let error = db
        .upsert_account_identity(701, "candidate-login", "candidate-account-token")
        .await
        .unwrap_err();

    assert!(db.account_by_github_user_id(701).await.unwrap().is_none());
    assert!(!error.to_string().contains("candidate-account-token"));
    assert!(!error.to_string().contains("raw initial read failure"));
}

#[tokio::test]
async fn account_token_partial_write_failure_restores_identity_and_redacts_error() {
    let store = Arc::new(ReadBackSecretStore::default());
    let db = Db::controller_in_memory()
        .await
        .unwrap()
        .with_secret_store(store.clone());
    let account_id = db
        .upsert_account_identity(701, "previous-login", "previous-value")
        .await
        .unwrap();
    store.set_read_back_mode(4);

    let error = db
        .upsert_account_identity(701, "updated-login", "replacement-value")
        .await
        .unwrap_err();

    store.set_read_back_mode(0);
    let account = db.account_by_github_user_id(701).await.unwrap().unwrap();
    assert_eq!(account.github_login, "previous-login");
    assert_eq!(account.id, account_id);
    assert_eq!(
        store
            .get_secret(&account_secret_key(account_id, SecretKind::GithubToken))
            .unwrap()
            .as_deref(),
        Some("previous-value")
    );
    let message = error.to_string();
    assert!(!message.contains("replacement-value"));
    assert!(!message.contains("previous-value"));
}

#[tokio::test]
async fn github_session_activation_returns_snapshot_and_restore_recovers_settings() {
    let store = Arc::new(InMemorySecretStore::default());
    let db = Db::controller_in_memory()
        .await
        .unwrap()
        .with_secret_store(store.clone());
    let previous_account_id = db
        .upsert_account_identity(701, "previous-login", "previous-account-value")
        .await
        .unwrap();
    let next_account_id = db
        .upsert_account_identity(702, "next-login", "next-account-value")
        .await
        .unwrap();
    db.upsert_settings_with_secrets(
        SettingsInput {
            github_client_id: Some("legacy-client-id".to_string()),
            github_client_secret: None,
            github_token: Some("previous-controller-value".to_string()),
            active_account_id: Some(previous_account_id),
            chat_provider: Some("provider".to_string()),
            chat_base_url: Some("https://example.test/v1".to_string()),
            chat_api_key: Some("chat-value".to_string()),
            chat_model: Some("chat-model".to_string()),
            embedding_provider: Some("embedding-provider".to_string()),
            embedding_base_url: Some("https://example.test/embeddings".to_string()),
            embedding_api_key: Some("embedding-value".to_string()),
            embedding_model: Some("embedding-model".to_string()),
            active_embedding_provider: Some("active-provider".to_string()),
            active_embedding_model: Some("active-model".to_string()),
            input_price_per_million: Some(1.25),
            output_price_per_million: Some(4.5),
        },
        store.as_ref(),
    )
    .await
    .unwrap();
    let before = db
        .get_settings_with_secrets(store.as_ref())
        .await
        .unwrap()
        .unwrap();

    let snapshot = db
        .activate_github_session(next_account_id, "next-controller-value", store.as_ref())
        .await
        .unwrap();

    assert_eq!(snapshot.active_account_id, Some(previous_account_id));
    assert_eq!(
        snapshot.controller_token.as_deref(),
        Some("previous-controller-value")
    );
    let debug = format!("{snapshot:?}");
    assert!(debug.contains("<redacted>"));
    assert!(!debug.contains("previous-controller-value"));
    let mut expected_active = before.clone();
    expected_active.active_account_id = Some(next_account_id);
    expected_active.github_token = Some("next-controller-value".to_string());
    assert_eq!(
        db.get_settings_with_secrets(store.as_ref())
            .await
            .unwrap()
            .unwrap(),
        expected_active
    );

    db.restore_github_session(snapshot, store.as_ref())
        .await
        .unwrap();
    assert_eq!(
        db.get_settings_with_secrets(store.as_ref())
            .await
            .unwrap()
            .unwrap(),
        before
    );
}

#[tokio::test]
async fn github_session_secret_failures_restore_previous_token_and_active_account() {
    for mode in [1, 2, 3, 4] {
        let store = Arc::new(ReadBackSecretStore::default());
        let db = Db::controller_in_memory()
            .await
            .unwrap()
            .with_secret_store(store.clone());
        let previous_account_id = db
            .upsert_account_identity(701, "previous-login", "previous-account-value")
            .await
            .unwrap();
        let next_account_id = db
            .upsert_account_identity(702, "next-login", "next-account-value")
            .await
            .unwrap();
        sqlx::query("INSERT INTO app_settings (id, active_account_id) VALUES (1, ?1)")
            .bind(previous_account_id)
            .execute(db.pool())
            .await
            .unwrap();
        store
            .set_secret(
                &secret_key_for(None, "github_token"),
                "previous-controller-value",
            )
            .unwrap();
        store.set_read_back_mode(mode);

        let error = db
            .activate_github_session(
                next_account_id,
                "replacement-controller-value",
                store.as_ref(),
            )
            .await
            .unwrap_err();

        store.set_read_back_mode(0);
        assert_eq!(
            db.github_session_snapshot(store.as_ref()).await.unwrap(),
            startools_lib::storage::repositories::GitHubSessionSnapshot {
                active_account_id: Some(previous_account_id),
                controller_token: Some("previous-controller-value".to_string()),
            }
        );
        let message = error.to_string();
        assert!(!message.contains("replacement-controller-value"));
        assert!(!message.contains("previous-controller-value"));
    }
}

#[tokio::test]
async fn github_session_sql_failure_restores_previous_token_and_active_account() {
    let store = Arc::new(InMemorySecretStore::default());
    let db = Db::controller_in_memory()
        .await
        .unwrap()
        .with_secret_store(store.clone());
    let previous_account_id = db
        .upsert_account_identity(701, "previous-login", "previous-account-value")
        .await
        .unwrap();
    let next_account_id = db
        .upsert_account_identity(702, "next-login", "next-account-value")
        .await
        .unwrap();
    sqlx::query("INSERT INTO app_settings (id, active_account_id) VALUES (1, ?1)")
        .bind(previous_account_id)
        .execute(db.pool())
        .await
        .unwrap();
    store
        .set_secret(
            &secret_key_for(None, "github_token"),
            "previous-controller-value",
        )
        .unwrap();
    sqlx::query(
        "CREATE TRIGGER fail_session_activation BEFORE UPDATE ON app_settings BEGIN SELECT RAISE(ABORT, 'injected'); END",
    )
    .execute(db.pool())
    .await
    .unwrap();

    let error = db
        .activate_github_session(
            next_account_id,
            "replacement-controller-value",
            store.as_ref(),
        )
        .await
        .unwrap_err();

    assert_eq!(
        db.github_session_snapshot(store.as_ref()).await.unwrap(),
        startools_lib::storage::repositories::GitHubSessionSnapshot {
            active_account_id: Some(previous_account_id),
            controller_token: Some("previous-controller-value".to_string()),
        }
    );
    let message = error.to_string();
    assert!(!message.contains("replacement-controller-value"));
    assert!(!message.contains("previous-controller-value"));
}

#[tokio::test]
async fn current_account_does_not_migrate_settings_plaintext_secrets() {
    let db = Db::controller_in_memory().await.unwrap();
    sqlx::query(
        r#"INSERT INTO accounts (id, github_user_id, storage_key, github_login, github_token)
        VALUES (7, 700, '700', 'octo', '')"#,
    )
    .execute(db.pool())
    .await
    .unwrap();
    sqlx::query(
        r#"INSERT INTO app_settings (
            id, active_account_id, github_client_secret, github_token, chat_api_key, embedding_api_key
        ) VALUES (1, 7, 'ghs_plain', 'gho_plain', 'sk_plain', 'emb_plain')"#,
    )
    .execute(db.pool())
    .await
    .unwrap();

    let account = db.current_account().await.unwrap().unwrap();
    assert_eq!(account.id, 7);

    let sqlite_plaintext: (Option<String>, Option<String>, Option<String>, Option<String>) =
        sqlx::query_as(
            "SELECT github_client_secret, github_token, chat_api_key, embedding_api_key FROM app_settings WHERE id = 1",
        )
        .fetch_one(db.pool())
        .await
        .unwrap();
    assert_eq!(
        sqlite_plaintext,
        (
            Some("ghs_plain".to_string()),
            Some("gho_plain".to_string()),
            Some("sk_plain".to_string()),
            Some("emb_plain".to_string())
        )
    );
}

#[tokio::test]
async fn settings_write_failure_restores_previous_secrets() {
    let db = Db::controller_in_memory().await.unwrap();
    let store = InMemorySecretStore::default();
    let input = SettingsInput {
        github_client_id: Some("Iv1.local".to_string()),
        github_client_secret: Some("old-client-secret".to_string()),
        github_token: Some("old-token".to_string()),
        active_account_id: None,
        chat_provider: Some("openai-compatible".to_string()),
        chat_base_url: None,
        chat_api_key: Some("old-chat-key".to_string()),
        chat_model: Some("old-model".to_string()),
        embedding_provider: None,
        embedding_base_url: None,
        embedding_api_key: Some("old-embedding-key".to_string()),
        embedding_model: None,
        active_embedding_provider: None,
        active_embedding_model: None,
        input_price_per_million: None,
        output_price_per_million: None,
    };
    db.upsert_settings_with_secrets(input.clone(), &store)
        .await
        .unwrap();
    sqlx::query(
        "CREATE TRIGGER fail_settings_update BEFORE UPDATE ON app_settings BEGIN SELECT RAISE(ABORT, 'injected'); END",
    )
    .execute(db.pool())
    .await
    .unwrap();

    let mut replacement = input;
    replacement.chat_api_key = Some("new-chat-key".to_string());
    replacement.embedding_api_key = None;
    assert!(db
        .upsert_settings_with_secrets(replacement, &store)
        .await
        .is_err());

    assert_eq!(
        store
            .get_secret(&secret_key_for(None, "chat_api_key"))
            .unwrap()
            .as_deref(),
        Some("old-chat-key")
    );
    assert_eq!(
        store
            .get_secret(&secret_key_for(None, "embedding_api_key"))
            .unwrap()
            .as_deref(),
        Some("old-embedding-key")
    );
}

#[tokio::test]
async fn account_secret_write_failure_does_not_leave_an_account_row() {
    let store = Arc::new(ToggleFailSecretStore::default());
    store.fail_set.store(true, Ordering::SeqCst);
    let db = Db::controller_in_memory()
        .await
        .unwrap()
        .with_secret_store(store);

    assert!(db
        .upsert_account_identity(701, "monalisa", "token")
        .await
        .is_err());
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM accounts")
        .fetch_one(db.pool())
        .await
        .unwrap();
    assert_eq!(count, 0);
}

#[tokio::test]
async fn account_secret_delete_failure_preserves_the_account_row() {
    let store = Arc::new(ToggleFailSecretStore::default());
    let db = Db::controller_in_memory()
        .await
        .unwrap()
        .with_secret_store(store.clone());
    let account_id = db
        .upsert_account_identity(701, "monalisa", "token")
        .await
        .unwrap();
    store.fail_delete.store(true, Ordering::SeqCst);

    assert!(db.delete_account_by_id(account_id).await.is_err());
    assert!(db.account_by_github_user_id(701).await.unwrap().is_some());
}
