use startools_lib::commands::{
    load_dashboard_payload, load_settings_payload, AnalyzeRepositoryPayload, ChatTestPayload,
    DashboardPayload, SettingsPayload,
};
use startools_lib::domain::TaskKind;
use startools_lib::storage::{Db, NewTask, RepositoryInput, SettingsInput, UsageInput};

fn sample_repository_input(
    account_id: i64,
    github_id: i64,
    owner_login: &str,
    name: &str,
) -> RepositoryInput {
    RepositoryInput {
        account_id,
        github_id,
        name: name.to_string(),
        full_name: format!("{owner_login}/{name}"),
        owner_login: owner_login.to_string(),
        owner_type: None,
        description: Some("Star sync dashboard test".to_string()),
        topics: vec!["rust".to_string()],
        language: Some("Rust".to_string()),
        license: None,
        visibility: Some("public".to_string()),
        archived: Some(false),
        disabled: Some(false),
        is_fork: Some(false),
        default_branch: Some("main".to_string()),
        homepage: None,
        stargazers_count: 42,
        watchers_count: 42,
        forks_count: 7,
        open_issues_count: None,
        size: None,
        starred_at: None,
        created_at: Some("2020-01-01T00:00:00Z".to_string()),
        updated_at: Some("2026-01-01T00:00:00Z".to_string()),
        pushed_at: None,
        has_issues: Some(true),
        has_discussions: Some(false),
        has_wiki: Some(true),
        has_pages: Some(false),
        html_url: format!("https://github.com/{owner_login}/{name}"),
        is_starred: true,
    }
}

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
            "chat_base_url",
            "chat_configured",
            "chat_model",
            "chat_provider",
            "embedding_base_url",
            "embedding_configured",
            "embedding_model",
            "embedding_provider",
            "github_configured",
            "input_price_per_million",
            "local_credentials_notice",
            "output_price_per_million",
        ])
    );
    assert_eq!(json["github_configured"], false);
    assert_eq!(json["chat_provider"], serde_json::Value::Null);
    assert_eq!(json["chat_model"], serde_json::Value::Null);
    assert_eq!(json["chat_configured"], false);
    assert_eq!(json["chat_base_url"], serde_json::Value::Null);
    assert_eq!(json["embedding_provider"], serde_json::Value::Null);
    assert_eq!(json["embedding_model"], serde_json::Value::Null);
    assert_eq!(json["embedding_configured"], false);
    assert_eq!(json["embedding_base_url"], serde_json::Value::Null);
    assert_eq!(json["input_price_per_million"], serde_json::Value::Null);
    assert_eq!(json["output_price_per_million"], serde_json::Value::Null);
    assert!(json["local_credentials_notice"]
        .as_str()
        .unwrap()
        .contains("stored locally"));
}

#[test]
fn settings_payload_serializes_ai_status_without_secrets() {
    let payload = SettingsPayload {
        github_configured: true,
        chat_provider: Some("openai-compatible".to_string()),
        chat_model: Some("gpt-4o-mini".to_string()),
        chat_configured: true,
        chat_base_url: Some("https://api.example.test/v1".to_string()),
        embedding_provider: Some("openai-compatible".to_string()),
        embedding_model: Some("text-embedding-3-small".to_string()),
        embedding_configured: true,
        embedding_base_url: Some("https://api.example.test/v1".to_string()),
        input_price_per_million: Some(0.15),
        output_price_per_million: Some(0.60),
        local_credentials_notice: "Credentials are stored locally on this machine.".to_string(),
    };

    let json = serde_json::to_value(payload).unwrap();
    let object = json.as_object().unwrap();

    assert_eq!(json["github_configured"], true);
    assert_eq!(json["chat_provider"], "openai-compatible");
    assert_eq!(json["chat_model"], "gpt-4o-mini");
    assert_eq!(json["chat_configured"], true);
    assert_eq!(json["chat_base_url"], "https://api.example.test/v1");
    assert_eq!(json["embedding_provider"], "openai-compatible");
    assert_eq!(json["embedding_configured"], true);
    assert_eq!(json["embedding_base_url"], "https://api.example.test/v1");
    assert_eq!(json["input_price_per_million"], 0.15);
    assert_eq!(json["output_price_per_million"], 0.60);
    assert_eq!(
        json["local_credentials_notice"],
        "Credentials are stored locally on this machine."
    );
    assert!(object.get("chat_api_key").is_none());
    assert!(object.get("embedding_api_key").is_none());
}

#[test]
fn chat_test_payload_serializes_expected_keys() {
    let payload = ChatTestPayload {
        provider: "openai-compatible".to_string(),
        model: "gpt-test".to_string(),
        message: "ok".to_string(),
    };

    let json = serde_json::to_value(payload).unwrap();
    assert_eq!(json["provider"], "openai-compatible");
    assert_eq!(json["model"], "gpt-test");
    assert_eq!(json["message"], "ok");
}

#[test]
fn analyze_repository_payload_serializes_no_work_state() {
    let payload = AnalyzeRepositoryPayload {
        analyzed: false,
        repository_id: None,
        repository_full_name: None,
        summary: None,
        quality_score: None,
        risk_level: None,
        dashboard: DashboardPayload {
            collections_count: 0,
            repositories_count: 0,
            failed_tasks_count: 0,
            total_tokens: 0,
            estimated_cost_usd: 0.0,
        },
        message: "No unanalyzed starred repositories.".to_string(),
    };

    let json = serde_json::to_value(payload).unwrap();
    assert_eq!(json["analyzed"], false);
    assert!(json["repository_id"].is_null());
    assert_eq!(json["message"], "No unanalyzed starred repositories.");
}

#[tokio::test]
async fn dashboard_helper_returns_usage_totals_from_storage() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token").await.unwrap();
    let repository_id = db
        .upsert_repository(sample_repository_input(
            account_id,
            101,
            "octo",
            "startools",
        ))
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
    db.mark_task_failed(task_id, "analysis failed")
        .await
        .unwrap();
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
    assert_eq!(payload.chat_provider.as_deref(), Some("openai-compatible"));
    assert!(!payload.chat_configured);
    assert_eq!(payload.chat_model.as_deref(), Some("gpt-4.1-mini"));
    assert_eq!(
        payload.embedding_provider.as_deref(),
        Some("openai-compatible")
    );
    assert!(!payload.embedding_configured);
    assert_eq!(
        payload.embedding_model.as_deref(),
        Some("text-embedding-3-small")
    );
    assert!(payload.local_credentials_notice.contains("stored locally"));
}
