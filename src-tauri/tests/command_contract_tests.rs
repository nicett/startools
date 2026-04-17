use startools_lib::commands::{
    load_dashboard_payload, load_settings_payload, DashboardPayload, SettingsPayload,
};
use startools_lib::domain::TaskKind;
use startools_lib::storage::{Db, NewTask, RepositoryInput, SettingsInput, UsageInput};

#[test]
fn dashboard_payload_serializes_with_all_frontend_keys() {
    let payload = DashboardPayload {
        collections_count: 2,
        repositories_count: 10,
        failed_tasks_count: 1,
        total_tokens: 1500,
        estimated_cost_usd: 0.006,
    };

    let json = serde_json::to_value(payload).unwrap();
    let object = json.as_object().unwrap();
    let keys: std::collections::BTreeSet<_> = object.keys().map(String::as_str).collect();

    assert_eq!(
        keys,
        std::collections::BTreeSet::from([
            "collections_count",
            "repositories_count",
            "failed_tasks_count",
            "total_tokens",
            "estimated_cost_usd",
        ])
    );
    assert_eq!(json["collections_count"], 2);
    assert_eq!(json["repositories_count"], 10);
    assert_eq!(json["failed_tasks_count"], 1);
    assert_eq!(json["total_tokens"], 1500);
    assert_eq!(json["estimated_cost_usd"], 0.006);
}

#[test]
fn empty_settings_payload_serializes_with_all_frontend_keys() {
    let payload = SettingsPayload::empty();

    let json = serde_json::to_value(payload).unwrap();
    let object = json.as_object().unwrap();
    let keys: std::collections::BTreeSet<_> = object.keys().map(String::as_str).collect();

    assert_eq!(
        keys,
        std::collections::BTreeSet::from([
            "chat_model",
            "embedding_model",
            "github_configured",
            "local_credentials_notice",
        ])
    );
    assert_eq!(json["github_configured"], false);
    assert_eq!(json["chat_model"], serde_json::Value::Null);
    assert_eq!(json["embedding_model"], serde_json::Value::Null);
    assert!(json["local_credentials_notice"]
        .as_str()
        .unwrap()
        .contains("stored locally"));
}

#[tokio::test]
async fn dashboard_helper_returns_usage_totals_from_storage() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token").await.unwrap();
    let repository_id = db
        .upsert_repository(RepositoryInput {
            account_id,
            github_id: 101,
            owner: "octo".to_string(),
            name: "startools".to_string(),
            description: Some("Star sync dashboard test".to_string()),
            primary_language: Some("Rust".to_string()),
            stars: 42,
            forks: 7,
            html_url: "https://github.com/octo/startools".to_string(),
            is_starred: true,
        })
        .await
        .unwrap();
    let task_id = db
        .enqueue_task(NewTask {
            kind: TaskKind::AnalyzeRepo,
            payload: serde_json::json!({ "repository_id": repository_id }),
        })
        .await
        .unwrap();
    db.claim_task(task_id).await.unwrap();
    db.mark_task_failed(task_id, "analysis failed").await.unwrap();
    db.insert_usage(UsageInput {
        task_id: None,
        provider: "openai-compatible".to_string(),
        model: "gpt-test".to_string(),
        input_tokens: Some(1000),
        output_tokens: Some(500),
        total_tokens: Some(1500),
        raw_usage_json: None,
        input_price_per_million: Some(2.0),
        output_price_per_million: Some(8.0),
    })
    .await
    .unwrap();

    let payload = load_dashboard_payload(&db).await.unwrap();

    assert_eq!(payload.collections_count, 0);
    assert_eq!(payload.repositories_count, 1);
    assert_eq!(payload.failed_tasks_count, 1);
    assert_eq!(payload.total_tokens, 1500);
    assert_eq!(payload.estimated_cost_usd, 0.006);
}

#[tokio::test]
async fn settings_helper_ignores_blank_token_and_preserves_models() {
    let db = Db::in_memory().await.unwrap();
    db.upsert_settings(SettingsInput {
        github_client_id: None,
        github_client_secret: None,
        github_token: Some("   ".to_string()),
        chat_provider: Some("openai-compatible".to_string()),
        chat_base_url: None,
        chat_api_key: None,
        chat_model: Some("gpt-4.1-mini".to_string()),
        embedding_provider: Some("openai-compatible".to_string()),
        embedding_base_url: None,
        embedding_api_key: None,
        embedding_model: Some("text-embedding-3-small".to_string()),
        input_price_per_million: None,
        output_price_per_million: None,
    })
    .await
    .unwrap();

    let payload = load_settings_payload(&db).await.unwrap();

    assert!(!payload.github_configured);
    assert_eq!(payload.chat_model.as_deref(), Some("gpt-4.1-mini"));
    assert_eq!(
        payload.embedding_model.as_deref(),
        Some("text-embedding-3-small")
    );
    assert!(payload.local_credentials_notice.contains("stored locally"));
}
