use startools_lib::storage::{AppSettings, Db, RepositoryInput, SettingsInput, UsageInput};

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
async fn settings_round_trip_stores_local_plaintext_credentials() {
    let db = Db::in_memory().await.unwrap();
    db.upsert_settings(SettingsInput {
        github_client_id: Some("Iv1.local".to_string()),
        github_client_secret: Some("ghs_local".to_string()),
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
    assert_eq!(settings.github_client_id.as_deref(), Some("Iv1.local"));
    assert_eq!(settings.github_client_secret.as_deref(), Some("ghs_local"));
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
        is_starred: true,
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
        is_starred: false,
    })
    .await
    .unwrap();

    assert_eq!(id, id2);
    let repo = db.get_repository(id).await.unwrap().unwrap();
    assert_eq!(repo.stars, 101);
    assert!(!repo.is_starred);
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
    let first = db
        .upsert_repository(RepositoryInput {
            account_id,
            github_id: 1,
            owner: "octo".to_string(),
            name: "analyzed".to_string(),
            description: None,
            primary_language: Some("Rust".to_string()),
            stars: 10,
            forks: 1,
            html_url: "https://github.com/octo/analyzed".to_string(),
            is_starred: true,
        })
        .await
        .unwrap();
    let second = db
        .upsert_repository(RepositoryInput {
            account_id,
            github_id: 2,
            owner: "octo".to_string(),
            name: "candidate".to_string(),
            description: None,
            primary_language: Some("TypeScript".to_string()),
            stars: 20,
            forks: 2,
            html_url: "https://github.com/octo/candidate".to_string(),
            is_starred: true,
        })
        .await
        .unwrap();
    db.upsert_repository(RepositoryInput {
        account_id,
        github_id: 3,
        owner: "octo".to_string(),
        name: "unstarred".to_string(),
        description: None,
        primary_language: None,
        stars: 30,
        forks: 3,
        html_url: "https://github.com/octo/unstarred".to_string(),
        is_starred: false,
    })
    .await
    .unwrap();
    db.upsert_repo_analysis(first, &sample_output("Already analyzed", 80))
        .await
        .unwrap();

    let repo = db
        .first_unanalyzed_starred_repository()
        .await
        .unwrap()
        .unwrap();

    assert_eq!(repo.id, second);
    assert_eq!(repo.name, "candidate");
}
