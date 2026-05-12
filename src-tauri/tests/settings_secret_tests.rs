use startools_lib::storage::secrets::{
    account_secret_key, secret_key_for, InMemorySecretStore, SecretKind, SecretStore,
};
use startools_lib::storage::{Db, SettingsInput};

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

    assert_eq!(settings.github_client_secret.as_deref(), Some("ghs_plain"));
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
            .unwrap()
            .as_deref(),
        Some("ghs_plain")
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
