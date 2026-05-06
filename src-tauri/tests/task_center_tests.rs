use serde_json::json;
use startools_lib::commands::load_dashboard_payload;
use startools_lib::domain::{TaskKind, TaskStatus};
use startools_lib::storage::tasks::TaskCenterFilter;
use startools_lib::storage::{
    Db, JobInput, JobItemInput, JobKind, JobStatus, NewTask, RepositoryInput, SettingsInput,
};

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

async fn set_active_account(db: &Db, account_id: i64, token: &str) {
    db.upsert_settings(SettingsInput {
        github_client_id: None,
        github_client_secret: None,
        github_token: Some(token.to_string()),
        active_account_id: Some(account_id),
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
    })
    .await
    .unwrap();
}

async fn upsert_repository_job_item(
    db: &Db,
    account_id: i64,
    repository_id: i64,
    job_suffix: &str,
    status: JobStatus,
) {
    let job_id = format!("repository-analysis:{account_id}:{job_suffix}");
    db.upsert_job(JobInput {
        id: job_id.clone(),
        account_id: Some(account_id),
        kind: JobKind::RepositoryAnalysis,
        status,
        stage: "analysis_pending".to_string(),
        title: "Repository analysis".to_string(),
        message: Some("Analyzing repositories".to_string()),
        current_count: if status == JobStatus::Succeeded { 1 } else { 0 },
        total_count: 1,
        failed_count: if status == JobStatus::Failed { 1 } else { 0 },
        payload_json: json!({ "account_id": account_id }),
        result_json: None,
        error_message: if status == JobStatus::Failed {
            Some("repo analysis failed".to_string())
        } else {
            None
        },
    })
    .await
    .unwrap();
    db.upsert_job_item(JobItemInput {
        id: format!("{job_id}:repo:{repository_id}"),
        job_id,
        account_id: Some(account_id),
        kind: JobKind::RepositoryAnalysis,
        target_type: "repository".to_string(),
        target_id: repository_id.to_string(),
        target_label: Some("octo/startools".to_string()),
        status,
        stage: "analysis_pending".to_string(),
        payload_json: json!({ "repository_id": repository_id }),
        result_json: None,
        error_message: if status == JobStatus::Failed {
            Some("repo analysis failed".to_string())
        } else {
            None
        },
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn dashboard_repository_counts_use_repository_scoped_tasks() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token").await.unwrap();
    set_active_account(&db, account_id, "token").await;
    let repository_id = db
        .upsert_repository(sample_repository_input(
            account_id,
            101,
            "octo",
            "startools",
        ))
        .await
        .unwrap();
    let pending_repository_id = db
        .upsert_repository(sample_repository_input(account_id, 102, "octo", "pending"))
        .await
        .unwrap();
    let failed_repository_id = db
        .upsert_repository(sample_repository_input(account_id, 103, "octo", "failed"))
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
    upsert_repository_job_item(
        &db,
        account_id,
        repository_id,
        "running",
        JobStatus::Running,
    )
    .await;
    upsert_repository_job_item(
        &db,
        account_id,
        pending_repository_id,
        "pending",
        JobStatus::Pending,
    )
    .await;
    upsert_repository_job_item(
        &db,
        account_id,
        failed_repository_id,
        "failed",
        JobStatus::Failed,
    )
    .await;

    let payload = load_dashboard_payload(&db).await.unwrap();

    assert_eq!(payload.running_repositories_count, 1);
    assert_eq!(payload.pending_repositories_count, 1);
    assert_eq!(payload.failed_repositories_count, 1);
    assert_eq!(payload.failed_tasks_count, 1);
    assert_eq!(payload.recent_completed_tasks_count, 0);

    let pending_task = db.get_task(running_task_id).await.unwrap().unwrap();
    assert_eq!(pending_task.status, TaskStatus::Running);
}

#[tokio::test]
async fn dashboard_repository_counts_deduplicate_multiple_active_tasks_for_same_repository() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token").await.unwrap();
    set_active_account(&db, account_id, "token").await;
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
    upsert_repository_job_item(
        &db,
        account_id,
        repository_id,
        "running",
        JobStatus::Running,
    )
    .await;
    upsert_repository_job_item(
        &db,
        account_id,
        repository_id,
        "pending",
        JobStatus::Pending,
    )
    .await;

    let payload = load_dashboard_payload(&db).await.unwrap();

    assert_eq!(payload.running_repositories_count, 1);
    assert_eq!(payload.pending_repositories_count, 0);
    assert_eq!(payload.failed_repositories_count, 0);
}

#[tokio::test]
async fn task_center_failed_filter_returns_failed_items_and_labels() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token").await.unwrap();
    set_active_account(&db, account_id, "token").await;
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

    let overview = db
        .task_center_overview_counts(Some(account_id))
        .await
        .unwrap();
    let items = db
        .task_center_rows(Some(account_id), TaskCenterFilter::Failed)
        .await
        .unwrap();

    assert_eq!(overview.running_count, 1);
    assert_eq!(overview.pending_count, 1);
    assert_eq!(overview.failed_count, 1);
    assert_eq!(overview.completed_recent_count, 1);
    assert_eq!(items.len(), 1);

    let repo_item = items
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
    assert_eq!(
        repo_item.last_error.as_deref(),
        Some("repo analysis failed")
    );
    assert!(repo_item.updated_at_ts > 0);

    assert!(items.iter().all(|item| item.task_kind != "sync_stars"));
}

#[tokio::test]
async fn failed_repository_tasks_can_be_cleared_for_current_account_only() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token").await.unwrap();
    let other_account_id = db.upsert_account("other", "token").await.unwrap();
    let repository_id = db
        .upsert_repository(sample_repository_input(
            account_id,
            101,
            "octo",
            "startools",
        ))
        .await
        .unwrap();
    let other_repository_id = db
        .upsert_repository(sample_repository_input(
            other_account_id,
            202,
            "other",
            "repo",
        ))
        .await
        .unwrap();

    let failed_task_id = db
        .enqueue_task(NewTask {
            kind: TaskKind::AnalyzeRepo,
            payload: json!({ "repository_id": repository_id }),
        })
        .await
        .unwrap();
    db.claim_task(failed_task_id).await.unwrap();
    db.mark_task_failed(failed_task_id, "repo analysis failed")
        .await
        .unwrap();

    let other_failed_task_id = db
        .enqueue_task(NewTask {
            kind: TaskKind::BuildRepoVectorIndex,
            payload: json!({ "repository_id": other_repository_id }),
        })
        .await
        .unwrap();
    db.claim_task(other_failed_task_id).await.unwrap();
    db.mark_task_failed(other_failed_task_id, "other repo index failed")
        .await
        .unwrap();

    let sync_failed_task_id = db
        .enqueue_task(NewTask {
            kind: TaskKind::SyncStars,
            payload: json!({}),
        })
        .await
        .unwrap();
    db.claim_task(sync_failed_task_id).await.unwrap();
    db.mark_task_failed(sync_failed_task_id, "sync failed")
        .await
        .unwrap();

    let affected = db.clear_failed_repository_tasks(account_id).await.unwrap();

    assert_eq!(affected, 1);
    assert!(db.get_task(failed_task_id).await.unwrap().is_none());
    assert!(db.get_task(other_failed_task_id).await.unwrap().is_some());
    assert!(db.get_task(sync_failed_task_id).await.unwrap().is_some());
}

#[tokio::test]
async fn failed_repository_tasks_can_be_retried_for_current_account_only() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token").await.unwrap();
    let other_account_id = db.upsert_account("other", "token").await.unwrap();
    let repository_id = db
        .upsert_repository(sample_repository_input(
            account_id,
            101,
            "octo",
            "startools",
        ))
        .await
        .unwrap();
    let other_repository_id = db
        .upsert_repository(sample_repository_input(
            other_account_id,
            202,
            "other",
            "repo",
        ))
        .await
        .unwrap();

    let failed_task_id = db
        .enqueue_task(NewTask {
            kind: TaskKind::BuildRepoVectorIndex,
            payload: json!({ "repository_id": repository_id }),
        })
        .await
        .unwrap();
    db.claim_task(failed_task_id).await.unwrap();
    db.mark_task_failed(failed_task_id, "repo index failed")
        .await
        .unwrap();

    let other_failed_task_id = db
        .enqueue_task(NewTask {
            kind: TaskKind::AnalyzeRepo,
            payload: json!({ "repository_id": other_repository_id }),
        })
        .await
        .unwrap();
    db.claim_task(other_failed_task_id).await.unwrap();
    db.mark_task_failed(other_failed_task_id, "other repo analysis failed")
        .await
        .unwrap();

    let affected = db.retry_failed_repository_tasks(account_id).await.unwrap();

    assert_eq!(affected, 1);
    let retried = db.get_task(failed_task_id).await.unwrap().unwrap();
    assert_eq!(retried.status, TaskStatus::Pending);
    assert_eq!(retried.retry_count, 1);
    assert_eq!(retried.last_error, None);
    let other = db.get_task(other_failed_task_id).await.unwrap().unwrap();
    assert_eq!(other.status, TaskStatus::Failed);
    assert_eq!(
        other.last_error.as_deref(),
        Some("other repo analysis failed")
    );
}

#[tokio::test]
async fn task_center_labels_non_core_task_kinds_without_leaking_internal_names() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token").await.unwrap();
    set_active_account(&db, account_id, "token").await;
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
            kind: TaskKind::BuildRepoVectorIndex,
            payload: json!({ "repository_id": repository_id }),
        })
        .await
        .unwrap();

    let items = db
        .task_center_rows(Some(account_id), TaskCenterFilter::All)
        .await
        .unwrap();

    let item = items.iter().find(|item| item.task_id == task_id).unwrap();

    assert_eq!(item.task_kind, "build_repo_vector_index");
    assert_eq!(item.task_label, "Build Index");
    assert_ne!(item.task_label, item.task_kind);
    assert_eq!(item.task_detail, "Build index for: octo/startools");
}

#[tokio::test]
async fn dashboard_recent_completed_tasks_counts_successes_within_24_hours() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token").await.unwrap();
    set_active_account(&db, account_id, "token").await;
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
    upsert_repository_job_item(
        &db,
        account_id,
        repository_id,
        "recent",
        JobStatus::Succeeded,
    )
    .await;

    let payload = load_dashboard_payload(&db).await.unwrap();

    assert_eq!(payload.recent_completed_tasks_count, 1);
}

#[tokio::test]
async fn task_center_only_returns_tasks_for_active_account_repositories() {
    let db = Db::in_memory().await.unwrap();
    let alpha_id = db.upsert_account("alpha", "token-alpha").await.unwrap();
    let beta_id = db.upsert_account("beta", "token-beta").await.unwrap();
    set_active_account(&db, alpha_id, "token-alpha").await;

    let alpha_repository_id = db
        .upsert_repository(sample_repository_input(alpha_id, 101, "alpha", "one"))
        .await
        .unwrap();
    let beta_repository_id = db
        .upsert_repository(sample_repository_input(beta_id, 202, "beta", "two"))
        .await
        .unwrap();

    let alpha_task_id = db
        .enqueue_task(NewTask {
            kind: TaskKind::AnalyzeRepo,
            payload: json!({ "repository_id": alpha_repository_id }),
        })
        .await
        .unwrap();
    let beta_task_id = db
        .enqueue_task(NewTask {
            kind: TaskKind::AnalyzeRepo,
            payload: json!({ "repository_id": beta_repository_id }),
        })
        .await
        .unwrap();

    let items = db
        .task_center_rows(Some(alpha_id), TaskCenterFilter::All)
        .await
        .unwrap();

    assert_eq!(items.len(), 1);
    assert_eq!(items[0].task_id, alpha_task_id);
    assert_eq!(items[0].repository_id, Some(alpha_repository_id));
    assert!(items.iter().all(|item| item.task_id != beta_task_id));
}

#[tokio::test]
async fn dashboard_and_task_center_recent_counts_scope_to_active_account() {
    let db = Db::in_memory().await.unwrap();
    let alpha_id = db.upsert_account("alpha", "token-alpha").await.unwrap();
    let beta_id = db.upsert_account("beta", "token-beta").await.unwrap();
    set_active_account(&db, alpha_id, "token-alpha").await;

    let alpha_repository_id = db
        .upsert_repository(sample_repository_input(alpha_id, 101, "alpha", "one"))
        .await
        .unwrap();
    let beta_repository_id = db
        .upsert_repository(sample_repository_input(beta_id, 202, "beta", "two"))
        .await
        .unwrap();

    let alpha_running_task_id = db
        .enqueue_task(NewTask {
            kind: TaskKind::AnalyzeRepo,
            payload: json!({ "repository_id": alpha_repository_id }),
        })
        .await
        .unwrap();
    db.claim_task(alpha_running_task_id).await.unwrap();

    let alpha_recent_task_id = db
        .enqueue_task(NewTask {
            kind: TaskKind::BuildRepoVectorIndex,
            payload: json!({ "repository_id": alpha_repository_id }),
        })
        .await
        .unwrap();
    db.claim_task(alpha_recent_task_id).await.unwrap();
    db.mark_task_succeeded(alpha_recent_task_id).await.unwrap();
    sqlx::query(
        "UPDATE tasks SET completed_at = datetime('now', '-2 hours'), updated_at = datetime('now', '-2 hours') WHERE id = ?1",
    )
    .bind(alpha_recent_task_id)
    .execute(db.pool())
    .await
    .unwrap();

    let beta_running_task_id = db
        .enqueue_task(NewTask {
            kind: TaskKind::AnalyzeRepo,
            payload: json!({ "repository_id": beta_repository_id }),
        })
        .await
        .unwrap();
    db.claim_task(beta_running_task_id).await.unwrap();

    let beta_recent_task_id = db
        .enqueue_task(NewTask {
            kind: TaskKind::BuildRepoVectorIndex,
            payload: json!({ "repository_id": beta_repository_id }),
        })
        .await
        .unwrap();
    db.claim_task(beta_recent_task_id).await.unwrap();
    db.mark_task_succeeded(beta_recent_task_id).await.unwrap();
    sqlx::query(
        "UPDATE tasks SET completed_at = datetime('now', '-2 hours'), updated_at = datetime('now', '-2 hours') WHERE id = ?1",
    )
    .bind(beta_recent_task_id)
    .execute(db.pool())
    .await
    .unwrap();
    upsert_repository_job_item(
        &db,
        alpha_id,
        alpha_repository_id,
        "running",
        JobStatus::Running,
    )
    .await;
    upsert_repository_job_item(
        &db,
        alpha_id,
        alpha_repository_id,
        "recent",
        JobStatus::Succeeded,
    )
    .await;
    upsert_repository_job_item(
        &db,
        beta_id,
        beta_repository_id,
        "running",
        JobStatus::Running,
    )
    .await;
    upsert_repository_job_item(
        &db,
        beta_id,
        beta_repository_id,
        "recent",
        JobStatus::Succeeded,
    )
    .await;

    let dashboard = load_dashboard_payload(&db).await.unwrap();
    let overview = db
        .task_center_overview_counts(Some(alpha_id))
        .await
        .unwrap();
    let items = db
        .task_center_rows(Some(alpha_id), TaskCenterFilter::All)
        .await
        .unwrap();

    assert_eq!(dashboard.running_repositories_count, 1);
    assert_eq!(dashboard.pending_repositories_count, 0);
    assert_eq!(dashboard.failed_repositories_count, 0);
    assert_eq!(dashboard.recent_completed_tasks_count, 1);

    assert_eq!(overview.running_count, 1);
    assert_eq!(overview.pending_count, 0);
    assert_eq!(overview.failed_count, 0);
    assert_eq!(overview.completed_recent_count, 1);
    assert_eq!(items.len(), 2);
    assert!(items
        .iter()
        .all(|item| item.repository_id == Some(alpha_repository_id)));
}

#[tokio::test]
async fn malformed_payload_json_is_skipped_by_dashboard_and_excluded_from_task_center() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token").await.unwrap();
    set_active_account(&db, account_id, "token").await;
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
    upsert_repository_job_item(
        &db,
        account_id,
        repository_id,
        "running",
        JobStatus::Running,
    )
    .await;

    let dashboard = load_dashboard_payload(&db).await.unwrap();
    assert_eq!(dashboard.running_repositories_count, 1);

    let items = db
        .task_center_rows(Some(account_id), TaskCenterFilter::All)
        .await
        .unwrap();

    assert_eq!(items.len(), 1);
    assert_eq!(items[0].task_id, valid_task_id);
}
