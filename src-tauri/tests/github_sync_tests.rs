use std::{
    io::{Read, Write},
    net::TcpListener,
    thread,
};

use serde_json::json;
use startools_lib::{
    ai::RepoAnalysisOutput,
    github::{sync_starred_repositories, GitHubClient},
    storage::{Db, JobInput, JobItemInput, JobKind, JobStatus, RepositoryInput, SettingsInput},
    tasks::repository_analysis_job::enqueue_missing_repository_analysis_jobs,
};
use url::Url;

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
        description: None,
        topics: vec![],
        language: None,
        license: None,
        visibility: None,
        archived: None,
        disabled: None,
        is_fork: None,
        default_branch: None,
        homepage: None,
        stargazers_count: 1,
        watchers_count: 1,
        forks_count: 0,
        open_issues_count: None,
        size: None,
        starred_at: None,
        created_at: None,
        updated_at: None,
        pushed_at: None,
        has_issues: None,
        has_discussions: None,
        has_wiki: None,
        has_pages: None,
        html_url: format!("https://github.com/{owner_login}/{name}"),
        is_starred: true,
    }
}

fn sample_output(summary: &str) -> RepoAnalysisOutput {
    RepoAnalysisOutput {
        summary: summary.to_string(),
        domains: vec!["tooling".to_string()],
        tech_stack: vec!["Rust".to_string()],
        use_cases: vec!["analysis".to_string()],
        maturity: "stable".to_string(),
        maintenance_status: "active".to_string(),
        learning_value: "high".to_string(),
        quality_score: 80,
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
async fn enqueue_missing_repository_analysis_jobs_skips_existing_analysis_unfinished_jobs_and_duplicates(
) {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token-123").await.unwrap();
    let analyzed_repo = db
        .upsert_repository(sample_repository_input(account_id, 901, "octo", "analyzed"))
        .await
        .unwrap();
    let pending_repo = db
        .upsert_repository(sample_repository_input(account_id, 902, "octo", "pending"))
        .await
        .unwrap();
    let missing_repo = db
        .upsert_repository(sample_repository_input(account_id, 903, "octo", "missing"))
        .await
        .unwrap();

    db.upsert_repo_analysis(analyzed_repo, &sample_output("Already analyzed"))
        .await
        .unwrap();
    startools_lib::tasks::repository_analysis_job::ensure_repository_analysis_job_item(
        &db,
        account_id,
        pending_repo,
    )
    .await
    .unwrap();

    let enqueued = enqueue_missing_repository_analysis_jobs(
        &db,
        account_id,
        &[analyzed_repo, pending_repo, missing_repo, missing_repo],
    )
    .await
    .unwrap();

    assert_eq!(enqueued, 1);
    let job_id = format!("repository-analysis:{account_id}");
    let items = db.job_items_for_job(&job_id).await.unwrap();
    assert_eq!(items.len(), 2);
    assert_eq!(
        items
            .iter()
            .filter(|item| item.target_id == missing_repo.to_string())
            .count(),
        1
    );
    assert!(!items
        .iter()
        .any(|item| item.target_id == analyzed_repo.to_string()));
}

#[tokio::test]
async fn sync_starred_repositories_paginates_upserts_and_marks_missing_starred_state() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token-123").await.unwrap();
    db.upsert_repository(sample_repository_input(account_id, 999, "old", "stale"))
        .await
        .unwrap();

    let server = MultiRequestServer::spawn(vec![
        ResponseSpec::json(200, json!({ "id": 1, "login": "octo" })),
        ResponseSpec::json(
            200,
            json!([
                {
                    "starred_at": "2026-04-01T10:00:00Z",
                    "repo": {
                        "id": 101,
                        "name": "tauri",
                        "full_name": "tauri-apps/tauri",
                        "owner": { "login": "tauri-apps", "type": "Organization" },
                        "description": "Desktop apps",
                        "language": "Rust",
                        "stargazers_count": 100,
                        "forks_count": 10,
                        "watchers_count": 100,
                        "html_url": "https://github.com/tauri-apps/tauri",
                        "visibility": "public",
                        "archived": false,
                        "disabled": false,
                        "fork": false,
                        "default_branch": "main",
                        "homepage": "https://tauri.app",
                        "open_issues_count": 7,
                        "size": 1234,
                        "has_issues": true,
                        "has_discussions": false,
                        "has_wiki": true,
                        "has_pages": false,
                        "topics": ["desktop"],
                        "license": { "spdx_id": "MIT" },
                        "created_at": "2020-01-01T00:00:00Z",
                        "updated_at": "2026-01-01T00:00:00Z",
                        "pushed_at": "2026-01-02T00:00:00Z"
                    }
                }
            ]),
        ),
        ResponseSpec::json(200, json!([])),
    ]);
    let client = GitHubClient::with_base_url("token-123".to_string(), server.url());

    let result = sync_starred_repositories(&db, &client).await.unwrap();

    assert_eq!(result.pages_fetched, 2);
    assert_eq!(result.starred_seen, 1);
    assert_eq!(result.repositories_upserted, 1);
    assert_eq!(result.repositories_unstarred, 1);
    assert_eq!(result.repositories_added, 1);
    assert_eq!(result.analysis_tasks_enqueued, 1);

    let active: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM repositories WHERE account_id = ?1 AND github_id = 101 AND is_starred = 1",
    )
    .bind(account_id)
    .fetch_one(db.pool())
    .await
    .unwrap();
    assert_eq!(active.0, 1);

    let stale: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM repositories WHERE account_id = ?1 AND github_id = 999 AND is_starred = 0",
    )
    .bind(account_id)
    .fetch_one(db.pool())
    .await
    .unwrap();
    assert_eq!(stale.0, 1);

    let analyze_tasks: (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM tasks WHERE kind = 'analyze_repo'")
            .fetch_one(db.pool())
            .await
            .unwrap();
    assert_eq!(analyze_tasks.0, 0);

    let repository_id: i64 =
        sqlx::query_scalar("SELECT id FROM repositories WHERE github_id = 101")
            .fetch_one(db.pool())
            .await
            .unwrap();
    let job_id = format!("repository-analysis:{account_id}");
    let items = db.job_items_for_job(&job_id).await.unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].kind, JobKind::RepositoryAnalysis);
    assert_eq!(items[0].target_id, repository_id.to_string());
    assert_eq!(items[0].status, JobStatus::Pending);

    let synced_repo = db
        .get_repository(
            sqlx::query_as::<_, (i64,)>("SELECT id FROM repositories WHERE github_id = 101")
                .fetch_one(db.pool())
                .await
                .unwrap()
                .0,
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!(synced_repo.full_name, "tauri-apps/tauri");
    assert_eq!(synced_repo.owner_login, "tauri-apps");
    assert_eq!(synced_repo.owner_type.as_deref(), Some("Organization"));
    assert_eq!(synced_repo.language.as_deref(), Some("Rust"));
    assert_eq!(synced_repo.license.as_deref(), Some("MIT"));
    assert_eq!(synced_repo.visibility.as_deref(), Some("public"));
    assert_eq!(synced_repo.archived, Some(false));
    assert_eq!(synced_repo.disabled, Some(false));
    assert_eq!(synced_repo.is_fork, Some(false));
    assert_eq!(synced_repo.default_branch.as_deref(), Some("main"));
    assert_eq!(synced_repo.homepage.as_deref(), Some("https://tauri.app"));
    assert_eq!(synced_repo.stargazers_count, 100);
    assert_eq!(synced_repo.watchers_count, 100);
    assert_eq!(synced_repo.forks_count, 10);
    assert_eq!(synced_repo.open_issues_count, Some(7));
    assert_eq!(synced_repo.size, Some(1234));
    assert_eq!(
        synced_repo.starred_at.as_deref(),
        Some("2026-04-01T10:00:00Z")
    );
    assert_eq!(
        synced_repo.created_at.as_deref(),
        Some("2020-01-01T00:00:00Z")
    );
    assert_eq!(
        synced_repo.updated_at.as_deref(),
        Some("2026-01-01T00:00:00Z")
    );
    assert_eq!(
        synced_repo.pushed_at.as_deref(),
        Some("2026-01-02T00:00:00Z")
    );
    assert_eq!(synced_repo.has_issues, Some(true));
    assert_eq!(synced_repo.has_discussions, Some(false));
    assert_eq!(synced_repo.has_wiki, Some(true));
    assert_eq!(synced_repo.has_pages, Some(false));
    assert_eq!(synced_repo.topics, vec!["desktop".to_string()]);

    let requests = server.requests();
    assert!(requests[0].starts_with("GET /user HTTP/1.1"));
    assert!(requests[1].starts_with("GET /user/starred?per_page=100&page=1 HTTP/1.1"));
    assert!(requests[2].starts_with("GET /user/starred?per_page=100&page=2 HTTP/1.1"));
    assert!(requests[1].contains("accept: application/vnd.github.star+json"));
}

#[tokio::test]
async fn sync_starred_repositories_reports_added_removed_and_metadata_updated_changes() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token-123").await.unwrap();

    db.upsert_repository(sample_repository_input(account_id, 201, "octo", "existing"))
        .await
        .unwrap();
    db.upsert_repository(sample_repository_input(account_id, 202, "octo", "removed"))
        .await
        .unwrap();

    let server = MultiRequestServer::spawn(vec![
        ResponseSpec::json(200, json!({ "id": 1, "login": "octo" })),
        ResponseSpec::json(
            200,
            json!([
                {
                    "starred_at": "2026-04-01T10:00:00Z",
                    "repo": {
                        "id": 201,
                        "name": "existing",
                        "full_name": "octo/existing",
                        "owner": { "login": "octo", "type": "User" },
                        "description": "Updated description",
                        "language": "Rust",
                        "stargazers_count": 999,
                        "forks_count": 10,
                        "watchers_count": 999,
                        "html_url": "https://github.com/octo/existing",
                        "topics": ["desktop"],
                        "created_at": "2025-01-01T00:00:00Z",
                        "updated_at": "2026-01-01T00:00:00Z"
                    }
                },
                {
                    "starred_at": "2026-04-01T10:00:00Z",
                    "repo": {
                        "id": 203,
                        "name": "new",
                        "full_name": "octo/new",
                        "owner": { "login": "octo", "type": "User" },
                        "description": "New repository",
                        "language": "TypeScript",
                        "stargazers_count": 5,
                        "forks_count": 1,
                        "watchers_count": 5,
                        "html_url": "https://github.com/octo/new",
                        "topics": ["ui"],
                        "created_at": "2025-01-02T00:00:00Z",
                        "updated_at": "2026-01-02T00:00:00Z"
                    }
                }
            ]),
        ),
        ResponseSpec::json(200, json!([])),
    ]);
    let client = GitHubClient::with_base_url("token-123".to_string(), server.url());

    let result = sync_starred_repositories(&db, &client).await.unwrap();

    assert_eq!(result.repositories_added, 1);
    assert_eq!(result.repositories_unstarred, 1);
    assert_eq!(result.repositories_metadata_updated, 1);
}

#[tokio::test]
async fn sync_starred_repositories_counts_watchers_count_changes_as_metadata_updates() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token-123").await.unwrap();

    let mut existing = sample_repository_input(account_id, 204, "octo", "watched");
    existing.watchers_count = 7;
    db.upsert_repository(existing).await.unwrap();

    let server = MultiRequestServer::spawn(vec![
        ResponseSpec::json(200, json!({ "id": 1, "login": "octo" })),
        ResponseSpec::json(
            200,
            json!([
                {
                    "starred_at": "2026-04-02T10:00:00Z",
                    "repo": {
                        "id": 204,
                        "name": "watched",
                        "full_name": "octo/watched",
                        "owner": { "login": "octo", "type": "User" },
                        "description": null,
                        "language": null,
                        "stargazers_count": 1,
                        "forks_count": 0,
                        "watchers_count": 42,
                        "html_url": "https://github.com/octo/watched",
                        "created_at": "2025-01-03T00:00:00Z",
                        "updated_at": "2026-01-03T00:00:00Z"
                    }
                }
            ]),
        ),
        ResponseSpec::json(200, json!([])),
    ]);
    let client = GitHubClient::with_base_url("token-123".to_string(), server.url());

    let result = sync_starred_repositories(&db, &client).await.unwrap();

    assert_eq!(result.repositories_added, 0);
    assert_eq!(result.repositories_metadata_updated, 1);
}

#[tokio::test]
async fn sync_starred_repositories_skips_duplicate_pending_analysis_jobs() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token-123").await.unwrap();
    let repository_id = db
        .upsert_repository(sample_repository_input(
            account_id,
            101,
            "tauri-apps",
            "tauri",
        ))
        .await
        .unwrap();
    startools_lib::tasks::repository_analysis_job::ensure_repository_analysis_job_item(
        &db,
        account_id,
        repository_id,
    )
    .await
    .unwrap();

    let server = MultiRequestServer::spawn(vec![
        ResponseSpec::json(200, json!({ "id": 1, "login": "octo" })),
        ResponseSpec::json(
            200,
            json!([
                {
                    "starred_at": "2026-04-01T10:00:00Z",
                    "repo": {
                        "id": 101,
                        "name": "tauri",
                        "full_name": "tauri-apps/tauri",
                        "owner": { "login": "tauri-apps", "type": "Organization" },
                        "description": "Desktop apps",
                        "language": "Rust",
                        "stargazers_count": 100,
                        "forks_count": 10,
                        "watchers_count": 100,
                        "html_url": "https://github.com/tauri-apps/tauri",
                        "visibility": "public",
                        "archived": false,
                        "disabled": false,
                        "fork": false,
                        "default_branch": "main",
                        "homepage": "https://tauri.app",
                        "open_issues_count": 7,
                        "size": 1234,
                        "has_issues": true,
                        "has_discussions": false,
                        "has_wiki": true,
                        "has_pages": false,
                        "topics": ["desktop"],
                        "license": { "spdx_id": "MIT" },
                        "created_at": "2020-01-01T00:00:00Z",
                        "updated_at": "2026-01-01T00:00:00Z",
                        "pushed_at": "2026-01-02T00:00:00Z"
                    }
                }
            ]),
        ),
        ResponseSpec::json(200, json!([])),
    ]);
    let client = GitHubClient::with_base_url("token-123".to_string(), server.url());

    let result = sync_starred_repositories(&db, &client).await.unwrap();

    assert_eq!(result.analysis_tasks_enqueued, 0);

    let job_id = format!("repository-analysis:{account_id}");
    let job = db.job_by_id(&job_id).await.unwrap().unwrap();
    assert_eq!(job.kind, JobKind::RepositoryAnalysis);
    assert_eq!(job.status, JobStatus::Running);
    assert_eq!(job.total_count, 1);

    let items = db.job_items_for_job(&job_id).await.unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].kind, JobKind::RepositoryAnalysis);
    assert_eq!(items[0].target_id, repository_id.to_string());
    assert_eq!(items[0].status, JobStatus::Pending);

    let analyze_tasks: (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM tasks WHERE kind = 'analyze_repo'")
            .fetch_one(db.pool())
            .await
            .unwrap();
    assert_eq!(analyze_tasks.0, 0);
}

#[tokio::test]
async fn sync_starred_repositories_does_not_auto_requeue_failed_analysis_jobs() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token-123").await.unwrap();
    let repository_id = db
        .upsert_repository(sample_repository_input(
            account_id,
            101,
            "tauri-apps",
            "tauri",
        ))
        .await
        .unwrap();
    let job_id = format!("repository-analysis:{account_id}");
    db.upsert_job(JobInput {
        id: job_id.clone(),
        account_id: Some(account_id),
        kind: JobKind::RepositoryAnalysis,
        status: JobStatus::Failed,
        stage: "analysis_failed".to_string(),
        title: "Repository analysis".to_string(),
        message: Some("Analyzing repositories".to_string()),
        current_count: 0,
        total_count: 1,
        failed_count: 1,
        payload_json: serde_json::json!({"account_id": account_id}),
        result_json: None,
        error_message: Some("repository analysis timed out after 300 seconds".to_string()),
    })
    .await
    .unwrap();
    db.upsert_job_item(JobItemInput {
        id: format!("{job_id}:repo:{repository_id}"),
        job_id: job_id.clone(),
        account_id: Some(account_id),
        kind: JobKind::RepositoryAnalysis,
        target_type: "repository".to_string(),
        target_id: repository_id.to_string(),
        target_label: Some("tauri-apps/tauri".to_string()),
        status: JobStatus::Failed,
        stage: "analysis_failed".to_string(),
        payload_json: serde_json::json!({"repository_id": repository_id}),
        result_json: None,
        error_message: Some("repository analysis timed out after 300 seconds".to_string()),
    })
    .await
    .unwrap();

    let server = MultiRequestServer::spawn(vec![
        ResponseSpec::json(200, json!({ "id": 1, "login": "octo" })),
        ResponseSpec::json(
            200,
            json!([
                {
                    "starred_at": "2026-04-01T10:00:00Z",
                    "repo": {
                        "id": 101,
                        "name": "tauri",
                        "full_name": "tauri-apps/tauri",
                        "owner": { "login": "tauri-apps", "type": "Organization" },
                        "description": "Desktop apps",
                        "language": "Rust",
                        "stargazers_count": 100,
                        "forks_count": 10,
                        "watchers_count": 100,
                        "html_url": "https://github.com/tauri-apps/tauri",
                        "visibility": "public",
                        "archived": false,
                        "disabled": false,
                        "fork": false,
                        "default_branch": "main",
                        "homepage": "https://tauri.app",
                        "open_issues_count": 7,
                        "size": 1234,
                        "has_issues": true,
                        "has_discussions": false,
                        "has_wiki": true,
                        "has_pages": false,
                        "topics": ["desktop"],
                        "license": { "spdx_id": "MIT" },
                        "created_at": "2020-01-01T00:00:00Z",
                        "updated_at": "2026-01-01T00:00:00Z",
                        "pushed_at": "2026-01-02T00:00:00Z"
                    }
                }
            ]),
        ),
        ResponseSpec::json(200, json!([])),
    ]);
    let client = GitHubClient::with_base_url("token-123".to_string(), server.url());

    let result = sync_starred_repositories(&db, &client).await.unwrap();

    assert_eq!(result.analysis_tasks_enqueued, 0);
    let job = db.job_by_id(&job_id).await.unwrap().unwrap();
    assert_eq!(job.status, JobStatus::Failed);
    assert_eq!(job.failed_count, 1);

    let items = db.job_items_for_job(&job_id).await.unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].status, JobStatus::Failed);
    assert_eq!(items[0].stage, "analysis_failed");
}

#[tokio::test]
async fn sync_starred_repositories_handles_missing_optional_metadata() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token-123").await.unwrap();
    db.upsert_settings(SettingsInput {
        github_client_id: None,
        github_client_secret: None,
        github_token: Some("token-123".to_string()),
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
    let server = MultiRequestServer::spawn(vec![
        ResponseSpec::json(200, json!({ "id": 1, "login": "octo" })),
        ResponseSpec::json(
            200,
            json!([
                {
                    "starred_at": "2026-04-05T10:00:00Z",
                    "repo": {
                        "id": 202,
                        "name": "minimal",
                        "full_name": "octo/minimal",
                        "owner": { "login": "octo" },
                        "description": null,
                        "language": null,
                        "stargazers_count": 5,
                        "forks_count": 1,
                        "watchers_count": 5,
                        "html_url": "https://github.com/octo/minimal",
                        "created_at": "2024-01-01T00:00:00Z",
                        "updated_at": "2026-04-01T00:00:00Z"
                    }
                }
            ]),
        ),
        ResponseSpec::json(200, json!([])),
    ]);
    let client = GitHubClient::with_base_url("token-123".to_string(), server.url());

    let result = sync_starred_repositories(&db, &client).await.unwrap();

    assert_eq!(result.repositories_added, 1);
    assert_eq!(result.repositories_upserted, 1);
    let account_id = db.current_account().await.unwrap().unwrap().id;
    let repo = db
        .first_unanalyzed_starred_repository(account_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(repo.github_id, 202);
    assert_eq!(repo.full_name, "octo/minimal");
    assert_eq!(repo.owner_login, "octo");
    assert_eq!(repo.owner_type, None);
    assert_eq!(repo.topics, Vec::<String>::new());
    assert_eq!(repo.visibility, None);
    assert_eq!(repo.archived, None);
    assert_eq!(repo.disabled, None);
    assert_eq!(repo.is_fork, None);
    assert_eq!(repo.default_branch, None);
    assert_eq!(repo.homepage, None);
    assert_eq!(repo.open_issues_count, None);
    assert_eq!(repo.size, None);
    assert_eq!(repo.starred_at.as_deref(), Some("2026-04-05T10:00:00Z"));
    assert_eq!(repo.created_at.as_deref(), Some("2024-01-01T00:00:00Z"));
    assert_eq!(repo.updated_at.as_deref(), Some("2026-04-01T00:00:00Z"));
    assert_eq!(repo.pushed_at, None);

    let requests = server.requests();
    assert_eq!(requests.len(), 3);
}

#[tokio::test]
async fn sync_starred_repositories_uses_github_user_id_identity_when_login_changes() {
    let db = Db::controller_in_memory().await.unwrap();
    startools_lib::storage::migrations::run(db.pool())
        .await
        .unwrap();

    let account_id = db
        .upsert_account_identity(777, "old-login", "token-123")
        .await
        .unwrap();

    let server = MultiRequestServer::spawn(vec![
        ResponseSpec::json(200, json!({ "id": 777, "login": "renamed-user" })),
        ResponseSpec::json(200, json!([])),
    ]);
    let client = GitHubClient::with_base_url("token-123".to_string(), server.url());

    let result = sync_starred_repositories(&db, &client).await.unwrap();

    assert_eq!(result.pages_fetched, 1);
    assert_eq!(result.starred_seen, 0);
    assert_eq!(result.repositories_upserted, 0);

    let current = db.account_by_github_user_id(777).await.unwrap().unwrap();
    assert_eq!(current.id, account_id);
    assert_eq!(current.github_login, "renamed-user");

    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM accounts")
        .fetch_one(db.pool())
        .await
        .unwrap();
    assert_eq!(count, 1);
}

#[tokio::test]
async fn sync_starred_repositories_adopts_active_legacy_account_row_when_login_changes() {
    let db = Db::in_memory().await.unwrap();
    let legacy_account_id = db.upsert_account("old-login", "token-123").await.unwrap();
    db.upsert_settings(SettingsInput {
        github_client_id: None,
        github_client_secret: None,
        github_token: Some("token-123".to_string()),
        active_account_id: Some(legacy_account_id),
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

    let server = MultiRequestServer::spawn(vec![
        ResponseSpec::json(200, json!({ "id": 777, "login": "renamed-user" })),
        ResponseSpec::json(200, json!([])),
    ]);
    let client = GitHubClient::with_base_url("token-123".to_string(), server.url());

    let result = sync_starred_repositories(&db, &client).await.unwrap();

    assert_eq!(result.pages_fetched, 1);
    assert_eq!(result.starred_seen, 0);

    let current_account = db.current_account().await.unwrap().unwrap();
    assert_eq!(current_account.id, legacy_account_id);
    assert_eq!(current_account.github_user_id, 777);
    assert_eq!(current_account.github_login, "renamed-user");

    let account_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM accounts")
        .fetch_one(db.pool())
        .await
        .unwrap();
    assert_eq!(account_count, 1);

    let storage_key: String = sqlx::query_scalar("SELECT storage_key FROM accounts WHERE id = ?1")
        .bind(legacy_account_id)
        .fetch_one(db.pool())
        .await
        .unwrap();
    assert_eq!(storage_key, "777");
}

struct ResponseSpec {
    status: u16,
    content_type: String,
    body: String,
}

impl ResponseSpec {
    fn json(status: u16, body: serde_json::Value) -> Self {
        Self {
            status,
            content_type: "application/json".to_string(),
            body: body.to_string(),
        }
    }
}

struct MultiRequestServer {
    base_url: Url,
    handle: thread::JoinHandle<Vec<String>>,
}

impl MultiRequestServer {
    fn spawn(responses: Vec<ResponseSpec>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base_url = Url::parse(&format!("http://{}", listener.local_addr().unwrap())).unwrap();
        let handle = thread::spawn(move || {
            let mut requests = Vec::with_capacity(responses.len());
            for response in responses {
                let (mut stream, _) = listener.accept().unwrap();
                let mut buffer = [0; 8192];
                let bytes = stream.read(&mut buffer).unwrap();
                let request = String::from_utf8_lossy(&buffer[..bytes]).to_string();
                requests.push(request);
                let reason = match response.status {
                    200 => "OK",
                    401 => "Unauthorized",
                    500 => "Internal Server Error",
                    _ => "Test Status",
                };
                let payload = format!(
                    "HTTP/1.1 {} {}\r\ncontent-type: {}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{}",
                    response.status,
                    reason,
                    response.content_type,
                    response.body.len(),
                    response.body
                );
                stream.write_all(payload.as_bytes()).unwrap();
            }
            requests
        });

        Self { base_url, handle }
    }

    fn url(&self) -> Url {
        self.base_url.clone()
    }

    fn requests(self) -> Vec<String> {
        self.handle.join().unwrap()
    }
}
