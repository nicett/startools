use startools_lib::storage::{Db, RepositoryInput, SettingsInput, UsageInput};

#[tokio::test]
async fn settings_round_trip_stores_local_plaintext_credentials() {
    let db = Db::in_memory().await.unwrap();
    db.upsert_settings(SettingsInput {
        github_token: Some("gho_local".to_string()),
        chat_provider: Some("openai-compatible".to_string()),
        chat_base_url: Some("https://api.example.test/v1".to_string()),
        chat_api_key: Some("sk-local".to_string()),
        chat_model: Some("gpt-test".to_string()),
        embedding_provider: Some("openai-compatible".to_string()),
        embedding_base_url: Some("https://api.example.test/v1".to_string()),
        embedding_api_key: Some("emb-local".to_string()),
        embedding_model: Some("text-embedding-test".to_string()),
        input_price_per_million: Some(1.0),
        output_price_per_million: Some(3.0),
    })
    .await
    .unwrap();

    let settings = db.get_settings().await.unwrap().unwrap();
    assert_eq!(settings.github_token.as_deref(), Some("gho_local"));
    assert_eq!(settings.chat_model.as_deref(), Some("gpt-test"));
}

#[tokio::test]
async fn repository_upsert_uses_account_and_github_id_identity() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token").await.unwrap();

    let id = db.upsert_repository(RepositoryInput {
        account_id,
        github_id: 42,
        owner: "tauri-apps".to_string(),
        name: "tauri".to_string(),
        description: Some("Desktop apps".to_string()),
        primary_language: Some("Rust".to_string()),
        stars: 100,
        forks: 10,
        html_url: "https://github.com/tauri-apps/tauri".to_string(),
    })
    .await
    .unwrap();

    let id2 = db.upsert_repository(RepositoryInput {
        account_id,
        github_id: 42,
        owner: "tauri-apps".to_string(),
        name: "tauri".to_string(),
        description: Some("Desktop apps with web UIs".to_string()),
        primary_language: Some("Rust".to_string()),
        stars: 101,
        forks: 11,
        html_url: "https://github.com/tauri-apps/tauri".to_string(),
    })
    .await
    .unwrap();

    assert_eq!(id, id2);
    let repo = db.get_repository(id).await.unwrap().unwrap();
    assert_eq!(repo.stars, 101);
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
