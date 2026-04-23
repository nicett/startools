use startools_lib::commands::{
    analyze_repository_payload, get_repository_detail_payload, get_task_center_payload,
    list_repositories_payload, load_dashboard_payload, load_settings_payload,
    load_settings_payload_with_storage_paths, AiFinderCandidatePayload, AiFinderInput,
    AiFinderPayload, AiFinderReasonGroupPayload, AnalyzeRepositoryPayload, ChatTestPayload,
    DashboardPayload, RepositoryDetailPayload, RepositoryListInput, RepositoryListItemPayload,
    RepositoryListPayload, SettingsPayload, SyncCenterPayload, SyncRequestPayload, TaskCenterInput,
    TaskCenterItemPayload, TaskCenterOverviewPayload, TaskCenterPayload,
};
use startools_lib::domain::TaskKind;
use startools_lib::search::ai_finder::run_ai_finder_payload;
use startools_lib::storage::{
    sync_runs::{SyncRunChangePayload, SyncRunPayload},
    Db, NewTask, RepositoryInput, SettingsInput, UsageInput,
};
use std::{fs, path::PathBuf};
use uuid::Uuid;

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

fn unique_temp_path(label: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "startools-task4-contract-{label}-{}",
        Uuid::new_v4()
    ))
}

fn sample_output(summary: &str, quality_score: i64) -> startools_lib::ai::RepoAnalysisOutput {
    startools_lib::ai::RepoAnalysisOutput {
        summary: summary.to_string(),
        domains: vec!["desktop".to_string()],
        tech_stack: vec!["Rust".to_string()],
        use_cases: vec!["desktop apps".to_string()],
        maturity: "mature".to_string(),
        maintenance_status: "active".to_string(),
        learning_value: "high".to_string(),
        quality_score,
        activity_score: 91,
        risk_level: "low".to_string(),
        risk_notes: vec!["watch release notes".to_string()],
        adoption_suggestion: "Use for Rust desktop apps".to_string(),
        alternatives_or_related: vec!["Electron".to_string()],
        recommended_for: vec!["Rust teams".to_string()],
        not_recommended_for: vec!["No-Rust teams".to_string()],
    }
}

#[test]
fn dashboard_payload_serializes_with_all_frontend_keys() {
    let payload = DashboardPayload {
        collections_count: 2,
        repositories_count: 10,
        failed_tasks_count: 1,
        running_repositories_count: 3,
        pending_repositories_count: 4,
        failed_repositories_count: 5,
        recent_completed_tasks_count: 6,
        total_tokens: 1500,
        estimated_cost_usd: 0.006,
        github_login: Some("octo".to_string()),
        last_synced_at_ts: Some(1_776_506_400),
    };

    let json = serde_json::to_value(payload).unwrap();
    let object = json.as_object().unwrap();
    let keys: std::collections::BTreeSet<_> = object.keys().map(String::as_str).collect();

    assert_eq!(
        keys,
        std::collections::BTreeSet::from([
            "collections_count",
            "failed_repositories_count",
            "repositories_count",
            "failed_tasks_count",
            "github_login",
            "pending_repositories_count",
            "recent_completed_tasks_count",
            "last_synced_at_ts",
            "running_repositories_count",
            "total_tokens",
            "estimated_cost_usd",
        ])
    );
    assert_eq!(json["collections_count"], 2);
    assert_eq!(json["repositories_count"], 10);
    assert_eq!(json["failed_tasks_count"], 1);
    assert_eq!(json["running_repositories_count"], 3);
    assert_eq!(json["pending_repositories_count"], 4);
    assert_eq!(json["failed_repositories_count"], 5);
    assert_eq!(json["recent_completed_tasks_count"], 6);
    assert_eq!(json["total_tokens"], 1500);
    assert_eq!(json["estimated_cost_usd"], 0.006);
    assert_eq!(json["github_login"], "octo");
    assert_eq!(json["last_synced_at_ts"], 1_776_506_400);
}

#[test]
fn task_center_payload_serializes_expected_keys() {
    let payload = TaskCenterPayload {
        overview: TaskCenterOverviewPayload {
            running_count: 1,
            pending_count: 2,
            failed_count: 3,
            completed_recent_count: 4,
            active_stage_label: "Running".to_string(),
        },
        items: vec![TaskCenterItemPayload {
            task_id: 99,
            task_kind: "analyze_repo".to_string(),
            task_label: "Analyze Repository".to_string(),
            task_detail: "octo/startools".to_string(),
            repository_id: Some(7),
            repository_full_name: Some("octo/startools".to_string()),
            status: "failed".to_string(),
            updated_at_ts: 1_776_679_200,
            last_error: Some("boom".to_string()),
        }],
    };

    let json = serde_json::to_value(payload).unwrap();
    let object = json.as_object().unwrap();
    let keys: std::collections::BTreeSet<_> = object.keys().map(String::as_str).collect();
    let overview = json["overview"].as_object().unwrap();
    let overview_keys: std::collections::BTreeSet<_> =
        overview.keys().map(String::as_str).collect();
    let item = json["items"][0].as_object().unwrap();
    let item_keys: std::collections::BTreeSet<_> = item.keys().map(String::as_str).collect();

    assert_eq!(
        keys,
        std::collections::BTreeSet::from(["items", "overview"])
    );
    assert_eq!(
        overview_keys,
        std::collections::BTreeSet::from([
            "active_stage_label",
            "completed_recent_count",
            "failed_count",
            "pending_count",
            "running_count",
        ])
    );
    assert_eq!(
        item_keys,
        std::collections::BTreeSet::from([
            "last_error",
            "repository_full_name",
            "repository_id",
            "status",
            "task_detail",
            "task_id",
            "task_kind",
            "task_label",
            "updated_at_ts",
        ])
    );
    assert_eq!(json["overview"]["active_stage_label"], "Running");
    assert_eq!(json["items"][0]["task_label"], "Analyze Repository");
    assert_eq!(json["items"][0]["updated_at_ts"], 1_776_679_200);
}

#[tokio::test]
async fn task_center_excludes_sync_tasks_and_includes_details() {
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

    db.enqueue_task(NewTask {
        kind: TaskKind::SyncStars,
        payload: serde_json::json!({}),
    })
    .await
    .unwrap();

    let analyze_task_id = db
        .enqueue_task(NewTask {
            kind: TaskKind::AnalyzeRepo,
            payload: serde_json::json!({ "repository_id": repository_id }),
        })
        .await
        .unwrap();

    let payload = get_task_center_payload(
        &db,
        TaskCenterInput {
            filter: "all".to_string(),
        },
    )
    .await
    .unwrap();

    assert_eq!(payload.overview.running_count, 0);
    assert_eq!(payload.overview.pending_count, 1);
    assert_eq!(payload.overview.failed_count, 0);
    assert_eq!(payload.items.len(), 1);

    let item = payload
        .items
        .iter()
        .find(|item| item.task_id == analyze_task_id)
        .unwrap();
    assert_eq!(item.task_kind, "analyze_repo");
    assert_eq!(item.task_detail, "Analyze repository: octo/startools");

    let json = serde_json::to_value(item).unwrap();
    let item_keys: std::collections::BTreeSet<_> = json
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();

    assert_eq!(
        item_keys,
        std::collections::BTreeSet::from([
            "last_error",
            "repository_full_name",
            "repository_id",
            "status",
            "task_detail",
            "task_id",
            "task_kind",
            "task_label",
            "updated_at_ts",
        ])
    );
    assert_eq!(json["task_detail"], "Analyze repository: octo/startools");
    assert!(json["updated_at_ts"]
        .as_i64()
        .is_some_and(|value| value > 0));
}

#[test]
fn sync_center_payload_serializes_expected_keys() {
    let payload = SyncCenterPayload {
        current: Some(SyncRunPayload {
            id: 42,
            trigger_source: "manual".to_string(),
            status: "succeeded".to_string(),
            stage: "completed".to_string(),
            pages_fetched: 2,
            starred_seen: 100,
            repositories_upserted: 90,
            repositories_unstarred: 1,
            repositories_metadata_updated: 3,
            analysis_tasks_enqueued: 8,
            starred_added: 5,
            error_message: None,
            started_at_ts: 1_776_796_200,
            finished_at_ts: Some(1_776_797_100),
            changes: vec![SyncRunChangePayload {
                repository_id: Some(7),
                github_id: 101,
                repository_full_name: "octo/startools".to_string(),
                change_kind: "starred_added".to_string(),
                change_summary: "Newly starred repository".to_string(),
            }],
        }),
        latest: None,
        history: vec![],
    };

    let json = serde_json::to_value(payload).unwrap();
    let keys: std::collections::BTreeSet<_> = json
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();

    assert_eq!(
        keys,
        std::collections::BTreeSet::from(["current", "history", "latest"])
    );
    let current = json["current"].as_object().unwrap();
    let current_keys: std::collections::BTreeSet<_> = current.keys().map(String::as_str).collect();
    assert_eq!(
        current_keys,
        std::collections::BTreeSet::from([
            "analysis_tasks_enqueued",
            "changes",
            "error_message",
            "finished_at_ts",
            "id",
            "pages_fetched",
            "repositories_metadata_updated",
            "repositories_unstarred",
            "repositories_upserted",
            "stage",
            "starred_added",
            "starred_seen",
            "started_at_ts",
            "status",
            "trigger_source",
        ])
    );
    assert_eq!(json["current"]["started_at_ts"], 1_776_796_200);
    assert_eq!(json["current"]["finished_at_ts"], 1_776_797_100);
}

#[test]
fn sync_request_payload_serializes_singleton_response() {
    let payload = SyncRequestPayload {
        accepted: false,
        current_run_id: Some(42),
        message: "Sync is already running".to_string(),
    };

    let json = serde_json::to_value(payload).unwrap();
    assert_eq!(json["accepted"], false);
    assert_eq!(json["current_run_id"], 42);
    assert_eq!(json["message"], "Sync is already running");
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
            "storage_usage",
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
    assert_eq!(json["storage_usage"]["sqlite_bytes"], 0);
    assert_eq!(json["storage_usage"]["vector_bytes"], 0);
    assert_eq!(json["storage_usage"]["total_bytes"], 0);
    assert!(json["storage_usage"]["calculated_at"].is_number());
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
        storage_usage: startools_lib::commands::StorageUsagePayload {
            sqlite_bytes: 128,
            vector_bytes: 256,
            total_bytes: 384,
            calculated_at: 1_745_413_696,
        },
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
    assert_eq!(json["storage_usage"]["total_bytes"], 384);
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
            running_repositories_count: 0,
            pending_repositories_count: 0,
            failed_repositories_count: 0,
            recent_completed_tasks_count: 0,
            total_tokens: 0,
            estimated_cost_usd: 0.0,
            github_login: None,
            last_synced_at_ts: None,
        },
        message: "No unanalyzed starred repositories.".to_string(),
    };

    let json = serde_json::to_value(payload).unwrap();
    assert_eq!(json["analyzed"], false);
    assert!(json["repository_id"].is_null());
    assert_eq!(json["message"], "No unanalyzed starred repositories.");
}

#[test]
fn repository_list_payload_serializes_expected_keys() {
    let payload = RepositoryListPayload {
        total: 1,
        repositories: vec![RepositoryListItemPayload {
            id: 7,
            full_name: "tauri-apps/tauri".to_string(),
            description: Some("Desktop apps".to_string()),
            primary_language: Some("Rust".to_string()),
            topics: vec!["desktop".to_string()],
            starred_at: Some("2026-04-01T00:00:00Z".to_string()),
            pushed_at: Some("2026-04-11T00:00:00Z".to_string()),
            archived: false,
            analysis_status: "ready".to_string(),
            quality_score: Some(8),
            risk_level: Some("low".to_string()),
            ai_summary_snippet: Some("Rust desktop framework".to_string()),
        }],
    };

    let json = serde_json::to_value(payload).unwrap();
    let object = json.as_object().unwrap();
    let keys: std::collections::BTreeSet<_> = object.keys().map(String::as_str).collect();
    let item = json["repositories"][0].as_object().unwrap();
    let item_keys: std::collections::BTreeSet<_> = item.keys().map(String::as_str).collect();

    assert_eq!(
        keys,
        std::collections::BTreeSet::from(["repositories", "total"])
    );
    assert_eq!(
        item_keys,
        std::collections::BTreeSet::from([
            "ai_summary_snippet",
            "analysis_status",
            "archived",
            "description",
            "full_name",
            "id",
            "primary_language",
            "pushed_at",
            "quality_score",
            "risk_level",
            "starred_at",
            "topics",
        ])
    );
    assert_eq!(json["total"], 1);
    assert_eq!(json["repositories"][0]["full_name"], "tauri-apps/tauri");
    assert_eq!(json["repositories"][0]["analysis_status"], "ready");
    assert_eq!(json["repositories"][0]["topics"][0], "desktop");
}

#[test]
fn ai_finder_input_deserializes_frontend_payload_shape() {
    let input: AiFinderInput = serde_json::from_value(serde_json::json!({
        "query": "ui library",
        "clarificationAnswer": "framework-agnostic",
        "locale": "zh-HK"
    }))
    .unwrap();

    assert_eq!(input.query, "ui library");
    assert_eq!(
        input.clarification_answer.as_deref(),
        Some("framework-agnostic")
    );
    assert_eq!(input.locale.as_deref(), Some("zh-HK"));
}

#[test]
fn ai_finder_payload_serializes_expected_keys() {
    let payload = AiFinderPayload {
        search_mode: "basic".to_string(),
        primary_path_locale: Some("zh-CN".to_string()),
        query_expansion_used: true,
        expanded_query: Some("framework agnostic ui primitives components".to_string()),
        candidates: vec![AiFinderCandidatePayload {
            id: 7,
            full_name: "tauri-apps/tauri".to_string(),
            description: Some("Desktop apps".to_string()),
            primary_language: Some("Rust".to_string()),
            topics: vec!["desktop".to_string()],
            starred_at: Some("2026-04-01T00:00:00Z".to_string()),
            pushed_at: Some("2026-04-11T00:00:00Z".to_string()),
            archived: false,
            analysis_status: "ready".to_string(),
            quality_score: Some(8),
            risk_level: Some("low".to_string()),
            ai_summary_snippet: Some("Rust desktop framework".to_string()),
            primary_reason: "Description match: desktop framework".to_string(),
            reason_groups: vec![AiFinderReasonGroupPayload {
                kind: "metadata".to_string(),
                reasons: vec!["description mentions 'desktop'".to_string()],
            }],
            score: 17,
        }],
    };

    let json = serde_json::to_value(payload).unwrap();
    let object = json.as_object().unwrap();
    let keys: std::collections::BTreeSet<_> = object.keys().map(String::as_str).collect();
    let candidate = json["candidates"][0].as_object().unwrap();
    let candidate_keys: std::collections::BTreeSet<_> =
        candidate.keys().map(String::as_str).collect();

    assert_eq!(
        keys,
        std::collections::BTreeSet::from([
            "candidates",
            "expanded_query",
            "primary_path_locale",
            "query_expansion_used",
            "search_mode",
        ])
    );
    assert_eq!(json["primary_path_locale"], "zh-CN");
    assert_eq!(
        candidate_keys,
        std::collections::BTreeSet::from([
            "ai_summary_snippet",
            "analysis_status",
            "archived",
            "description",
            "full_name",
            "id",
            "primary_reason",
            "primary_language",
            "pushed_at",
            "quality_score",
            "reason_groups",
            "risk_level",
            "score",
            "starred_at",
            "topics",
        ])
    );
    assert_eq!(json["query_expansion_used"], true);
    assert_eq!(
        json["expanded_query"],
        "framework agnostic ui primitives components"
    );
    assert_eq!(json["search_mode"], "basic");
    assert_eq!(json["candidates"][0]["full_name"], "tauri-apps/tauri");
    assert_eq!(
        json["candidates"][0]["primary_reason"],
        "Description match: desktop framework"
    );
    assert_eq!(
        json["candidates"][0]["reason_groups"][0]["kind"],
        "metadata"
    );
    assert_eq!(json["candidates"][0]["score"], 17);
}

#[test]
fn ai_finder_payload_deserializes_missing_optional_fields_with_defaults() {
    let payload: AiFinderPayload = serde_json::from_value(serde_json::json!({
        "search_mode": "basic",
        "candidates": []
    }))
    .unwrap();

    assert_eq!(payload.search_mode, "basic");
    assert!(payload.candidates.is_empty());
    assert_eq!(payload.primary_path_locale, None);
    assert!(!payload.query_expansion_used);
    assert_eq!(payload.expanded_query, None);
}

#[test]
fn repository_list_input_deserializes_partial_frontend_payload() {
    let input: RepositoryListInput = serde_json::from_value(serde_json::json!({
        "query": "tauri",
        "analysis_status": "ready"
    }))
    .unwrap();

    assert_eq!(input.query.as_deref(), Some("tauri"));
    assert_eq!(input.analysis_status.as_deref(), Some("ready"));
    assert!(input.languages.is_empty());
    assert!(input.topics.is_empty());
    assert_eq!(input.sort, None);
}

#[test]
fn repository_list_input_deserializes_frontend_camel_case_payload() {
    let input: RepositoryListInput = serde_json::from_value(serde_json::json!({
        "query": "tauri",
        "analysisStatus": "ready",
        "starredFrom": "2026-04-01T00:00:00Z",
        "starredTo": "2026-04-30T00:00:00Z",
        "pushedAfter": "2026-04-10T00:00:00Z",
        "languages": ["Rust"],
        "topics": ["desktop"],
        "archived": false,
        "sort": "recently_active"
    }))
    .unwrap();

    assert_eq!(input.analysis_status.as_deref(), Some("ready"));
    assert_eq!(input.starred_from.as_deref(), Some("2026-04-01T00:00:00Z"));
    assert_eq!(input.starred_to.as_deref(), Some("2026-04-30T00:00:00Z"));
    assert_eq!(input.pushed_after.as_deref(), Some("2026-04-10T00:00:00Z"));
    assert_eq!(input.languages, vec!["Rust"]);
    assert_eq!(input.topics, vec!["desktop"]);
    assert_eq!(input.archived, Some(false));
    assert_eq!(input.sort.as_deref(), Some("recently_active"));
}

#[test]
fn repository_detail_payload_serializes_expected_keys() {
    let payload = RepositoryDetailPayload {
        id: 7,
        github_id: 123456,
        name: "tauri".to_string(),
        full_name: "tauri-apps/tauri".to_string(),
        owner_login: "tauri-apps".to_string(),
        description: Some("Desktop apps".to_string()),
        topics: vec!["desktop".to_string()],
        primary_language: Some("Rust".to_string()),
        license: Some("MIT".to_string()),
        visibility: Some("public".to_string()),
        archived: false,
        disabled: false,
        is_fork: false,
        default_branch: Some("dev".to_string()),
        homepage: Some("https://tauri.app".to_string()),
        html_url: "https://github.com/tauri-apps/tauri".to_string(),
        stars: 1000,
        watchers: 900,
        forks: 80,
        open_issues_count: 12,
        size: Some(42),
        starred_at: Some("2026-04-01T00:00:00Z".to_string()),
        created_at: Some("2020-01-01T00:00:00Z".to_string()),
        updated_at: Some("2026-04-10T00:00:00Z".to_string()),
        pushed_at: Some("2026-04-11T00:00:00Z".to_string()),
        has_issues: true,
        has_discussions: true,
        has_wiki: false,
        has_pages: true,
        analysis_status: "ready".to_string(),
        ai_summary: Some("Rust desktop framework".to_string()),
        quality_score: Some(8),
        activity_score: Some(9),
        risk_level: Some("low".to_string()),
    };

    let json = serde_json::to_value(payload).unwrap();
    let object = json.as_object().unwrap();
    let keys: std::collections::BTreeSet<_> = object.keys().map(String::as_str).collect();

    assert_eq!(
        keys,
        std::collections::BTreeSet::from([
            "activity_score",
            "ai_summary",
            "analysis_status",
            "archived",
            "created_at",
            "default_branch",
            "description",
            "disabled",
            "forks",
            "full_name",
            "github_id",
            "has_discussions",
            "has_issues",
            "has_pages",
            "has_wiki",
            "homepage",
            "html_url",
            "id",
            "is_fork",
            "license",
            "name",
            "open_issues_count",
            "owner_login",
            "primary_language",
            "pushed_at",
            "quality_score",
            "risk_level",
            "size",
            "starred_at",
            "stars",
            "topics",
            "updated_at",
            "visibility",
            "watchers",
        ])
    );
    assert_eq!(json["full_name"], "tauri-apps/tauri");
    assert_eq!(json["analysis_status"], "ready");
    assert_eq!(json["ai_summary"], "Rust desktop framework");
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
    sqlx::query("UPDATE repositories SET synced_at = ?1 WHERE id = ?2")
        .bind("2026-04-18 12:34:56")
        .bind(repository_id)
        .execute(db.pool())
        .await
        .unwrap();
    sqlx::query("UPDATE accounts SET last_synced_at = ?1 WHERE id = ?2")
        .bind("2026-04-18 12:34:56")
        .bind(account_id)
        .execute(db.pool())
        .await
        .unwrap();

    let payload = load_dashboard_payload(&db).await.unwrap();

    assert_eq!(payload.collections_count, 0);
    assert_eq!(payload.repositories_count, 1);
    assert_eq!(payload.failed_tasks_count, 1);
    assert_eq!(payload.total_tokens, 1500);
    assert_eq!(payload.estimated_cost_usd, 0.006);
    assert_eq!(payload.github_login.as_deref(), Some("octo"));
    assert_eq!(payload.last_synced_at_ts, Some(1_776_515_696));
}

#[tokio::test]
async fn dashboard_helper_scopes_account_fields_to_current_account() {
    let db = Db::in_memory().await.unwrap();
    let first_account_id = db.upsert_account("first", "token-1").await.unwrap();
    let second_account_id = db.upsert_account("second", "token-2").await.unwrap();

    let first_repository_id = db
        .upsert_repository(sample_repository_input(
            first_account_id,
            101,
            "first",
            "legacy-repo",
        ))
        .await
        .unwrap();
    let second_repository_id = db
        .upsert_repository(sample_repository_input(
            second_account_id,
            201,
            "second",
            "current-repo",
        ))
        .await
        .unwrap();
    let second_repository_two_id = db
        .upsert_repository(sample_repository_input(
            second_account_id,
            202,
            "second",
            "current-repo-two",
        ))
        .await
        .unwrap();

    sqlx::query("UPDATE accounts SET updated_at = ?1 WHERE id = ?2")
        .bind("2026-04-18 01:00:00")
        .bind(first_account_id)
        .execute(db.pool())
        .await
        .unwrap();
    sqlx::query("UPDATE accounts SET updated_at = ?1 WHERE id = ?2")
        .bind("2026-04-19 01:00:00")
        .bind(second_account_id)
        .execute(db.pool())
        .await
        .unwrap();
    sqlx::query("UPDATE repositories SET synced_at = ?1 WHERE id = ?2")
        .bind("2026-04-20 09:10:11")
        .bind(first_repository_id)
        .execute(db.pool())
        .await
        .unwrap();
    sqlx::query("UPDATE repositories SET synced_at = ?1 WHERE id = ?2")
        .bind("2026-04-18 12:34:56")
        .bind(second_repository_id)
        .execute(db.pool())
        .await
        .unwrap();
    sqlx::query("UPDATE repositories SET synced_at = ?1 WHERE id = ?2")
        .bind("2026-04-17 08:09:10")
        .bind(second_repository_two_id)
        .execute(db.pool())
        .await
        .unwrap();
    sqlx::query("UPDATE accounts SET last_synced_at = ?1 WHERE id = ?2")
        .bind("2026-04-20 09:10:11")
        .bind(first_account_id)
        .execute(db.pool())
        .await
        .unwrap();
    sqlx::query("UPDATE accounts SET last_synced_at = ?1 WHERE id = ?2")
        .bind("2026-04-18 12:34:56")
        .bind(second_account_id)
        .execute(db.pool())
        .await
        .unwrap();

    let payload = load_dashboard_payload(&db).await.unwrap();

    assert_eq!(payload.github_login.as_deref(), Some("second"));
    assert_eq!(payload.repositories_count, 2);
    assert_eq!(payload.last_synced_at_ts, Some(1_776_515_696));
}

#[tokio::test]
async fn dashboard_reports_last_sync_even_when_current_account_has_zero_stars() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token").await.unwrap();
    let repository_id = db
        .upsert_repository(sample_repository_input(account_id, 101, "octo", "old-star"))
        .await
        .unwrap();

    sqlx::query("UPDATE repositories SET is_starred = 0 WHERE id = ?1")
        .bind(repository_id)
        .execute(db.pool())
        .await
        .unwrap();
    sqlx::query("UPDATE accounts SET last_synced_at = ?1 WHERE id = ?2")
        .bind("2026-04-19 08:09:10")
        .bind(account_id)
        .execute(db.pool())
        .await
        .unwrap();

    let payload = load_dashboard_payload(&db).await.unwrap();

    assert_eq!(payload.github_login.as_deref(), Some("octo"));
    assert_eq!(payload.repositories_count, 0);
    assert_eq!(payload.last_synced_at_ts, Some(1_776_586_150));
}

#[tokio::test]
async fn repository_browse_detail_and_finder_scope_to_current_account() {
    let db = Db::in_memory().await.unwrap();
    let first_account_id = db.upsert_account("first", "token-1").await.unwrap();
    let second_account_id = db.upsert_account("second", "token-2").await.unwrap();

    let mut legacy_repo = sample_repository_input(first_account_id, 101, "first", "legacy-ui");
    legacy_repo.description = Some("React UI component library from the old account".to_string());
    legacy_repo.topics = vec!["react".to_string(), "ui".to_string()];
    let legacy_repository_id = db.upsert_repository(legacy_repo).await.unwrap();

    let mut current_repo = sample_repository_input(second_account_id, 201, "second", "current-ui");
    current_repo.description =
        Some("React UI component library from the current account".to_string());
    current_repo.topics = vec!["react".to_string(), "ui".to_string()];
    let current_repository_id = db.upsert_repository(current_repo).await.unwrap();

    sqlx::query("UPDATE accounts SET updated_at = ?1 WHERE id = ?2")
        .bind("2026-04-18 01:00:00")
        .bind(first_account_id)
        .execute(db.pool())
        .await
        .unwrap();
    sqlx::query("UPDATE accounts SET updated_at = ?1 WHERE id = ?2")
        .bind("2026-04-19 01:00:00")
        .bind(second_account_id)
        .execute(db.pool())
        .await
        .unwrap();

    let list = list_repositories_payload(&db, RepositoryListInput::default())
        .await
        .unwrap();
    assert_eq!(list.total, 1);
    assert_eq!(list.repositories[0].id, current_repository_id);
    assert_eq!(list.repositories[0].full_name, "second/current-ui");

    let legacy_detail = get_repository_detail_payload(&db, legacy_repository_id)
        .await
        .unwrap_err();
    assert!(legacy_detail
        .to_string()
        .contains(&format!("repository {legacy_repository_id} not found")));

    let current_detail = get_repository_detail_payload(&db, current_repository_id)
        .await
        .unwrap();
    assert_eq!(current_detail.full_name, "second/current-ui");

    let finder = run_ai_finder_payload(
        &db,
        AiFinderInput {
            query: "react component".to_string(),
            clarification_answer: None,
            locale: None,
        },
    )
    .await
    .unwrap();
    assert_eq!(
        finder
            .candidates
            .iter()
            .map(|candidate| candidate.id)
            .collect::<Vec<_>>(),
        vec![current_repository_id]
    );
}

#[tokio::test]
async fn repository_detail_helper_hydrates_repository_and_analysis_metadata() {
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
    db.upsert_repo_analysis(
        repository_id,
        &sample_output("Repository browser backend", 89),
    )
    .await
    .unwrap();

    let payload = get_repository_detail_payload(&db, repository_id)
        .await
        .unwrap();

    assert_eq!(payload.id, repository_id);
    assert_eq!(payload.github_id, 101);
    assert_eq!(payload.full_name, "octo/startools");
    assert_eq!(payload.analysis_status, "ready");
    assert_eq!(
        payload.ai_summary.as_deref(),
        Some("Repository browser backend")
    );
    assert_eq!(payload.quality_score, Some(89));
    assert_eq!(payload.activity_score, Some(91));
    assert_eq!(payload.risk_level.as_deref(), Some("low"));
}

#[tokio::test]
async fn detail_and_analyze_helpers_error_when_repository_is_missing() {
    let db = Db::in_memory().await.unwrap();
    db.upsert_account("octo", "token").await.unwrap();

    let detail_error = get_repository_detail_payload(&db, 999).await.unwrap_err();
    let analyze_error = analyze_repository_payload(&db, 999).await.unwrap_err();

    assert!(detail_error
        .to_string()
        .contains("repository 999 not found"));
    assert!(analyze_error
        .to_string()
        .contains("repository 999 not found"));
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

#[tokio::test]
async fn settings_helper_marks_local_fastembed_as_configured_without_api_key() {
    let db = Db::in_memory().await.unwrap();
    db.upsert_settings(SettingsInput {
        github_client_id: None,
        github_client_secret: None,
        github_token: None,
        chat_provider: Some("openai-compatible".to_string()),
        chat_base_url: None,
        chat_api_key: Some("chat-key".to_string()),
        chat_model: Some("gpt-4.1-mini".to_string()),
        embedding_provider: Some("local-fastembed".to_string()),
        embedding_base_url: None,
        embedding_api_key: None,
        embedding_model: Some("intfloat/multilingual-e5-small".to_string()),
        input_price_per_million: None,
        output_price_per_million: None,
    })
    .await
    .unwrap();

    let payload = load_settings_payload(&db).await.unwrap();

    assert_eq!(
        payload.embedding_provider.as_deref(),
        Some("local-fastembed")
    );
    assert_eq!(
        payload.embedding_model.as_deref(),
        Some("intfloat/multilingual-e5-small")
    );
    assert!(payload.embedding_configured);
}

#[tokio::test]
async fn settings_helper_does_not_mark_unsupported_local_fastembed_model_as_configured() {
    let db = Db::in_memory().await.unwrap();
    db.upsert_settings(SettingsInput {
        github_client_id: None,
        github_client_secret: None,
        github_token: None,
        chat_provider: None,
        chat_base_url: None,
        chat_api_key: None,
        chat_model: None,
        embedding_provider: Some("local-fastembed".to_string()),
        embedding_base_url: None,
        embedding_api_key: None,
        embedding_model: Some("not-a-real-model".to_string()),
        input_price_per_million: None,
        output_price_per_million: None,
    })
    .await
    .unwrap();

    let payload = load_settings_payload(&db).await.unwrap();

    assert_eq!(
        payload.embedding_provider.as_deref(),
        Some("local-fastembed")
    );
    assert_eq!(payload.embedding_model.as_deref(), Some("not-a-real-model"));
    assert!(!payload.embedding_configured);
}

#[tokio::test]
async fn settings_helper_includes_runtime_storage_usage_telemetry() {
    let sqlite_path = unique_temp_path("sqlite");
    let vector_path = unique_temp_path("vector");
    let nested_vector_path = vector_path.join("nested");
    let db = Db::in_memory().await.unwrap();
    db.upsert_settings(SettingsInput {
        github_client_id: None,
        github_client_secret: None,
        github_token: None,
        chat_provider: Some("openai-compatible".to_string()),
        chat_base_url: None,
        chat_api_key: Some("chat-key".to_string()),
        chat_model: Some("gpt-4.1-mini".to_string()),
        embedding_provider: Some("local-fastembed".to_string()),
        embedding_base_url: None,
        embedding_api_key: None,
        embedding_model: Some("intfloat/multilingual-e5-small".to_string()),
        input_price_per_million: None,
        output_price_per_million: None,
    })
    .await
    .unwrap();
    fs::create_dir_all(&nested_vector_path).unwrap();
    fs::write(&sqlite_path, vec![1_u8; 11]).unwrap();
    fs::write(vector_path.join("root.bin"), vec![2_u8; 5]).unwrap();
    fs::write(nested_vector_path.join("segment.bin"), vec![3_u8; 7]).unwrap();

    let payload = load_settings_payload_with_storage_paths(
        &db,
        &sqlite_path.to_string_lossy(),
        &vector_path.to_string_lossy(),
    )
    .await
    .unwrap();
    let json = serde_json::to_value(payload).unwrap();

    assert_eq!(json["chat_model"], "gpt-4.1-mini");
    assert_eq!(json["embedding_model"], "intfloat/multilingual-e5-small");
    assert_eq!(json["storage_usage"]["sqlite_bytes"], 11);
    assert_eq!(json["storage_usage"]["vector_bytes"], 12);
    assert_eq!(json["storage_usage"]["total_bytes"], 23);
    assert!(json["storage_usage"]["calculated_at"]
        .as_i64()
        .is_some_and(|value| value > 0));

    fs::remove_file(sqlite_path).unwrap();
    fs::remove_dir_all(vector_path).unwrap();
}

#[tokio::test]
async fn settings_helper_preserves_sqlite_storage_usage_when_vector_usage_fails() {
    let sqlite_path = unique_temp_path("sqlite");
    let db = Db::in_memory().await.unwrap();
    db.upsert_settings(SettingsInput {
        github_client_id: None,
        github_client_secret: None,
        github_token: None,
        chat_provider: Some("openai-compatible".to_string()),
        chat_base_url: None,
        chat_api_key: Some("chat-key".to_string()),
        chat_model: Some("gpt-4.1-mini".to_string()),
        embedding_provider: Some("local-fastembed".to_string()),
        embedding_base_url: None,
        embedding_api_key: None,
        embedding_model: Some("intfloat/multilingual-e5-small".to_string()),
        input_price_per_million: None,
        output_price_per_million: None,
    })
    .await
    .unwrap();
    fs::write(&sqlite_path, vec![1_u8; 11]).unwrap();

    let payload = load_settings_payload_with_storage_paths(
        &db,
        &sqlite_path.to_string_lossy(),
        "invalid\0vector-path",
    )
    .await
    .unwrap();
    let json = serde_json::to_value(payload).unwrap();

    assert_eq!(json["chat_model"], "gpt-4.1-mini");
    assert_eq!(json["embedding_model"], "intfloat/multilingual-e5-small");
    assert_eq!(json["storage_usage"]["sqlite_bytes"], 11);
    assert_eq!(json["storage_usage"]["vector_bytes"], 0);
    assert_eq!(json["storage_usage"]["total_bytes"], 11);
    assert!(json["storage_usage"]["calculated_at"]
        .as_i64()
        .is_some_and(|value| value > 0));

    fs::remove_file(sqlite_path).unwrap();
}
