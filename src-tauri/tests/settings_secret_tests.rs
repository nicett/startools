use startools_lib::storage::secrets::{secret_key_for, InMemorySecretStore, SecretStore};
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
