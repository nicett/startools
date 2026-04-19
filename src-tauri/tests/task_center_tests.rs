use serde_json::json;
use startools_lib::commands::{get_task_center_payload, load_dashboard_payload, TaskCenterInput};
use startools_lib::domain::{TaskKind, TaskStatus};
use startools_lib::storage::{Db, NewTask, RepositoryInput};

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
        owner_type: Some("Organization".to_string()),
        description: Some("Task center test repository".to_string()),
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
        starred_at: Some("2026-04-01T00:00:00Z".to_string()),
        created_at: Some("2020-01-01T00:00:00Z".to_string()),
        updated_at: Some("2026-04-18T00:00:00Z".to_string()),
        pushed_at: None,
        has_issues: Some(true),
        has_discussions: Some(false),
        has_wiki: Some(true),
        has_pages: Some(false),
        html_url: format!("https://github.com/{owner_login}/{name}"),
        is_starred: true,
    }
}

#[tokio::test]
async fn dashboard_repository_counts_use_repository_scoped_tasks() {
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

    let running_task_id = db
        .enqueue_task(NewTask {
            kind: TaskKind::AnalyzeRepo,
            payload: json!({ "repository_id": repository_id }),
        })
        .await
        .unwrap();
    db.claim_task(running_task_id).await.unwrap();

    db.enqueue_task(NewTask {
        kind: TaskKind::BuildRepoVectorIndex,
        payload: json!({ "repository_id": repository_id }),
    })
    .await
    .unwrap();

    let failed_repo_task_id = db
        .enqueue_task(NewTask {
            kind: TaskKind::AnalyzeRepo,
            payload: json!({ "repository_id": repository_id }),
        })
        .await
        .unwrap();
    db.claim_task(failed_repo_task_id).await.unwrap();
    db.mark_task_failed(failed_repo_task_id, "repo analysis failed")
        .await
        .unwrap();

    let failed_sync_task_id = db
        .enqueue_task(NewTask {
            kind: TaskKind::SyncStars,
            payload: json!({}),
        })
        .await
        .unwrap();
    db.claim_task(failed_sync_task_id).await.unwrap();
    db.mark_task_failed(failed_sync_task_id, "sync failed")
        .await
        .unwrap();

    let payload = load_dashboard_payload(&db).await.unwrap();

    assert_eq!(payload.running_repositories_count, 1);
    assert_eq!(payload.pending_repositories_count, 1);
    assert_eq!(payload.failed_repositories_count, 1);
    assert_eq!(payload.failed_tasks_count, 2);
    assert_eq!(payload.recent_completed_tasks_count, 0);

    let pending_task = db.get_task(running_task_id).await.unwrap().unwrap();
    assert_eq!(pending_task.status, TaskStatus::Running);
}

#[tokio::test]
async fn dashboard_repository_counts_deduplicate_multiple_active_tasks_for_same_repository() {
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

    let first_task_id = db
        .enqueue_task(NewTask {
            kind: TaskKind::AnalyzeRepo,
            payload: json!({ "repository_id": repository_id }),
        })
        .await
        .unwrap();
    db.claim_task(first_task_id).await.unwrap();

    let second_task_id = db
        .enqueue_task(NewTask {
            kind: TaskKind::BuildRepoVectorIndex,
            payload: json!({ "repository_id": repository_id }),
        })
        .await
        .unwrap();
    db.claim_task(second_task_id).await.unwrap();

    let payload = load_dashboard_payload(&db).await.unwrap();

    assert_eq!(payload.running_repositories_count, 1);
    assert_eq!(payload.pending_repositories_count, 0);
    assert_eq!(payload.failed_repositories_count, 0);
}

#[tokio::test]
async fn task_center_failed_filter_returns_failed_items_and_labels() {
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

    let running_task_id = db
        .enqueue_task(NewTask {
            kind: TaskKind::AnalyzeRepo,
            payload: json!({ "repository_id": repository_id }),
        })
        .await
        .unwrap();
    db.claim_task(running_task_id).await.unwrap();

    db.enqueue_task(NewTask {
        kind: TaskKind::BuildRepoVectorIndex,
        payload: json!({ "repository_id": repository_id }),
    })
    .await
    .unwrap();

    let failed_repo_task_id = db
        .enqueue_task(NewTask {
            kind: TaskKind::AnalyzeRepo,
            payload: json!({ "repository_id": repository_id }),
        })
        .await
        .unwrap();
    db.claim_task(failed_repo_task_id).await.unwrap();
    db.mark_task_failed(failed_repo_task_id, "repo analysis failed")
        .await
        .unwrap();

    let failed_sync_task_id = db
        .enqueue_task(NewTask {
            kind: TaskKind::SyncStars,
            payload: json!({}),
        })
        .await
        .unwrap();
    db.claim_task(failed_sync_task_id).await.unwrap();
    db.mark_task_failed(failed_sync_task_id, "sync failed")
        .await
        .unwrap();

    let completed_task_id = db
        .enqueue_task(NewTask {
            kind: TaskKind::AnalyzeRepo,
            payload: json!({ "repository_id": repository_id }),
        })
        .await
        .unwrap();
    db.claim_task(completed_task_id).await.unwrap();
    db.mark_task_succeeded(completed_task_id).await.unwrap();

    let old_completed_task_id = db
        .enqueue_task(NewTask {
            kind: TaskKind::AnalyzeRepo,
            payload: json!({ "repository_id": repository_id }),
        })
        .await
        .unwrap();
    db.claim_task(old_completed_task_id).await.unwrap();
    db.mark_task_succeeded(old_completed_task_id).await.unwrap();
    sqlx::query("UPDATE tasks SET completed_at = ?1, updated_at = ?1 WHERE id = ?2")
        .bind("2026-04-15 00:00:00")
        .bind(old_completed_task_id)
        .execute(db.pool())
        .await
        .unwrap();

    let payload = get_task_center_payload(
        &db,
        TaskCenterInput {
            filter: "failed".to_string(),
        },
    )
    .await
    .unwrap();

    assert_eq!(payload.overview.running_count, 1);
    assert_eq!(payload.overview.pending_count, 1);
    assert_eq!(payload.overview.failed_count, 2);
    assert_eq!(payload.overview.completed_recent_count, 1);
    assert!(!payload.overview.active_stage_label.is_empty());
    assert_eq!(payload.items.len(), 2);

    let repo_item = payload
        .items
        .iter()
        .find(|item| item.task_id == failed_repo_task_id)
        .unwrap();
    assert_eq!(repo_item.task_kind, "analyze_repo");
    assert_eq!(repo_item.task_label, "Analyze Repository");
    assert_eq!(repo_item.repository_id, Some(repository_id));
    assert_eq!(
        repo_item.repository_full_name.as_deref(),
        Some("octo/startools")
    );
    assert_eq!(repo_item.status, "failed");
    assert_eq!(repo_item.last_error.as_deref(), Some("repo analysis failed"));
    assert!(!repo_item.updated_at.is_empty());

    let sync_item = payload
        .items
        .iter()
        .find(|item| item.task_id == failed_sync_task_id)
        .unwrap();
    assert_eq!(sync_item.task_label, "Sync Stars");
    assert!(sync_item.repository_id.is_none());
    assert!(sync_item.repository_full_name.is_none());
    assert_eq!(sync_item.last_error.as_deref(), Some("sync failed"));
}

#[tokio::test]
async fn task_center_labels_non_core_task_kinds_without_leaking_internal_names() {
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
            kind: TaskKind::FetchRepoContext,
            payload: json!({ "repository_id": repository_id }),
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

    let item = payload
        .items
        .iter()
        .find(|item| item.task_id == task_id)
        .unwrap();

    assert_eq!(item.task_kind, "fetch_repo_context");
    assert_eq!(item.task_label, "Fetch Repository Context");
    assert_ne!(item.task_label, item.task_kind);
}

#[tokio::test]
async fn dashboard_recent_completed_tasks_counts_successes_within_24_hours() {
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

    let recent_task_id = db
        .enqueue_task(NewTask {
            kind: TaskKind::AnalyzeRepo,
            payload: json!({ "repository_id": repository_id }),
        })
        .await
        .unwrap();
    db.claim_task(recent_task_id).await.unwrap();
    db.mark_task_succeeded(recent_task_id).await.unwrap();
    sqlx::query("UPDATE tasks SET completed_at = datetime('now', '-2 hours'), updated_at = datetime('now', '-2 hours') WHERE id = ?1")
        .bind(recent_task_id)
        .execute(db.pool())
        .await
        .unwrap();

    let old_task_id = db
        .enqueue_task(NewTask {
            kind: TaskKind::SyncStars,
            payload: json!({}),
        })
        .await
        .unwrap();
    db.claim_task(old_task_id).await.unwrap();
    db.mark_task_succeeded(old_task_id).await.unwrap();
    sqlx::query("UPDATE tasks SET completed_at = datetime('now', '-2 days'), updated_at = datetime('now', '-2 days') WHERE id = ?1")
        .bind(old_task_id)
        .execute(db.pool())
        .await
        .unwrap();

    let payload = load_dashboard_payload(&db).await.unwrap();

    assert_eq!(payload.recent_completed_tasks_count, 1);
}

#[tokio::test]
async fn malformed_payload_json_is_skipped_by_dashboard_and_shown_safely_in_task_center() {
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

    let valid_task_id = db
        .enqueue_task(NewTask {
            kind: TaskKind::AnalyzeRepo,
            payload: json!({ "repository_id": repository_id }),
        })
        .await
        .unwrap();
    db.claim_task(valid_task_id).await.unwrap();

    sqlx::query(
        "INSERT INTO tasks (kind, status, payload_json, retry_count, created_at, updated_at) VALUES ('analyze_repo', 'running', '{bad json', 0, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP)",
    )
    .execute(db.pool())
    .await
    .unwrap();

    let dashboard = load_dashboard_payload(&db).await.unwrap();
    assert_eq!(dashboard.running_repositories_count, 1);

    let task_center = get_task_center_payload(
        &db,
        TaskCenterInput {
            filter: "all".to_string(),
        },
    )
    .await
    .unwrap();

    let malformed_item = task_center
        .items
        .iter()
        .find(|item| item.task_id != valid_task_id && item.task_kind == "analyze_repo")
        .unwrap();
    assert_eq!(malformed_item.repository_id, None);
    assert_eq!(malformed_item.repository_full_name, None);
    assert_eq!(malformed_item.task_label, "Analyze Repository");
}
