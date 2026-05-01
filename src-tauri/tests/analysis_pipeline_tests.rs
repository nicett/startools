use async_trait::async_trait;
use serde_json::json;
use startools_lib::ai::{AiResponse, RepoAnalysisInput, RepoAnalysisOutput, RepoAnalyzer};
use startools_lib::analysis::{
    analyze_repository, analyze_repository_with_embedding_index_options,
};
use startools_lib::domain::{TaskKind, TaskStatus, UsageRecord};
use startools_lib::error::AppError;
use startools_lib::storage::search::{RepoEmbeddingStatusInput, RepoEmbeddingStatusKind};
use startools_lib::storage::{Db, JobKind, JobStatus, RepositoryInput};
use startools_lib::tasks::runner::{
    claim_repository_tasks_up_to_limit, RepositoryTaskClaimBatch, REPOSITORY_TASK_CONCURRENCY,
};
use std::sync::{Arc, Mutex};

fn sample_repository_input(account_id: i64, github_id: i64) -> RepositoryInput {
    RepositoryInput {
        account_id,
        github_id,
        name: "tauri".to_string(),
        full_name: "tauri-apps/tauri".to_string(),
        owner_login: "tauri-apps".to_string(),
        owner_type: Some("Organization".to_string()),
        description: Some("Desktop apps".to_string()),
        topics: vec!["desktop".to_string()],
        language: Some("Rust".to_string()),
        license: Some("MIT".to_string()),
        visibility: Some("public".to_string()),
        archived: Some(false),
        disabled: Some(false),
        is_fork: Some(false),
        default_branch: Some("main".to_string()),
        homepage: Some("https://tauri.app".to_string()),
        stargazers_count: 100,
        watchers_count: 100,
        forks_count: 10,
        open_issues_count: Some(7),
        size: Some(1234),
        starred_at: Some("2026-04-01T10:00:00Z".to_string()),
        created_at: Some("2020-01-01T00:00:00Z".to_string()),
        updated_at: Some("2026-01-01T00:00:00Z".to_string()),
        pushed_at: Some("2026-01-02T00:00:00Z".to_string()),
        has_issues: Some(true),
        has_discussions: Some(false),
        has_wiki: Some(true),
        has_pages: Some(false),
        html_url: "https://github.com/tauri-apps/tauri".to_string(),
        is_starred: true,
    }
}

fn sample_output(summary: &str, quality_score: i64) -> RepoAnalysisOutput {
    RepoAnalysisOutput {
        summary: summary.to_string(),
        domains: vec!["desktop".to_string()],
        tech_stack: vec!["Rust".to_string()],
        use_cases: vec!["desktop apps".to_string()],
        maturity: "mature".to_string(),
        maintenance_status: "active".to_string(),
        learning_value: "high".to_string(),
        quality_score,
        activity_score: 88,
        risk_level: "low".to_string(),
        risk_notes: vec!["watch release notes".to_string()],
        adoption_suggestion: "Use for Rust desktop apps".to_string(),
        alternatives_or_related: vec!["Electron".to_string()],
        recommended_for: vec!["Rust teams".to_string()],
        not_recommended_for: vec!["No-Rust teams".to_string()],
    }
}

fn sample_usage() -> UsageRecord {
    UsageRecord {
        input_tokens: Some(100),
        output_tokens: Some(50),
        total_tokens: Some(150),
        input_price_per_million: Some(1.0),
        output_price_per_million: Some(3.0),
    }
}

struct MockAnalyzer {
    output: RepoAnalysisOutput,
    usage: Option<UsageRecord>,
    provider: &'static str,
    model: &'static str,
}

#[async_trait]
impl RepoAnalyzer for MockAnalyzer {
    fn provider(&self) -> &str {
        self.provider
    }

    fn model(&self) -> &str {
        self.model
    }

    async fn analyze_repo(
        &self,
        _input: RepoAnalysisInput,
    ) -> startools_lib::error::AppResult<AiResponse<RepoAnalysisOutput>> {
        Ok(AiResponse {
            output: self.output.clone(),
            usage: self.usage.clone(),
            raw_usage_json: Some(serde_json::json!({ "total_tokens": 150 })),
        })
    }
}

struct CapturingAnalyzer {
    observed_input: Arc<Mutex<Option<RepoAnalysisInput>>>,
}

#[async_trait]
impl RepoAnalyzer for CapturingAnalyzer {
    fn provider(&self) -> &str {
        "mock"
    }

    fn model(&self) -> &str {
        "mock"
    }

    async fn analyze_repo(
        &self,
        input: RepoAnalysisInput,
    ) -> startools_lib::error::AppResult<AiResponse<RepoAnalysisOutput>> {
        *self.observed_input.lock().unwrap() = Some(input);
        Ok(AiResponse {
            output: sample_output("Captured metadata", 90),
            usage: None,
            raw_usage_json: None,
        })
    }
}

async fn seed_repo(db: &Db) -> i64 {
    let account_id = db.upsert_account("octo", "token").await.unwrap();
    db.upsert_repository(sample_repository_input(account_id, 42))
        .await
        .unwrap()
}

#[tokio::test]
async fn repository_analysis_uses_enriched_repository_metadata_as_analyzer_input() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token").await.unwrap();
    let mut repository = sample_repository_input(account_id, 42);
    repository.topics = vec![" Desktop ".to_string(), "AI".to_string()];
    repository.license = Some("Apache-2.0".to_string());
    repository.language = Some("Rust".to_string());
    repository.stargazers_count = 123;
    repository.forks_count = 45;
    let repo_id = db.upsert_repository(repository).await.unwrap();
    let observed_input = Arc::new(Mutex::new(None));

    analyze_repository(
        &db,
        &CapturingAnalyzer {
            observed_input: Arc::clone(&observed_input),
        },
        repo_id,
    )
    .await
    .unwrap();

    let captured = observed_input.lock().unwrap().clone().unwrap();
    assert_eq!(captured.owner, "tauri-apps");
    assert_eq!(captured.name, "tauri");
    assert_eq!(captured.description.as_deref(), Some("Desktop apps"));
    assert_eq!(
        captured.topics,
        vec!["ai".to_string(), "desktop".to_string()]
    );
    assert_eq!(captured.primary_language.as_deref(), Some("Rust"));
    assert_eq!(captured.license.as_deref(), Some("Apache-2.0"));
    assert_eq!(captured.stars, 123);
    assert_eq!(captured.forks, 45);
}

#[tokio::test]
async fn repository_analysis_persists_output_and_usage() {
    let db = Db::in_memory().await.unwrap();
    let repo_id = seed_repo(&db).await;

    analyze_repository(
        &db,
        &MockAnalyzer {
            output: sample_output("Desktop app framework", 92),
            usage: Some(sample_usage()),
            provider: "mock",
            model: "mock",
        },
        repo_id,
    )
    .await
    .unwrap();

    let analysis = db.get_repo_analysis(repo_id).await.unwrap().unwrap();
    assert_eq!(analysis.quality_score, 92);
    assert_eq!(analysis.summary, "Desktop app framework");

    let usage = db.usage_totals().await.unwrap();
    assert_eq!(usage.total_tokens, 150);
}

#[tokio::test]
async fn rerunning_analysis_updates_existing_row() {
    let db = Db::in_memory().await.unwrap();
    let repo_id = seed_repo(&db).await;

    analyze_repository(
        &db,
        &MockAnalyzer {
            output: sample_output("Desktop app framework", 92),
            usage: Some(sample_usage()),
            provider: "mock",
            model: "mock",
        },
        repo_id,
    )
    .await
    .unwrap();

    analyze_repository(
        &db,
        &MockAnalyzer {
            output: sample_output("Updated summary", 75),
            usage: Some(sample_usage()),
            provider: "mock",
            model: "mock",
        },
        repo_id,
    )
    .await
    .unwrap();

    let analysis = db.get_repo_analysis(repo_id).await.unwrap().unwrap();
    assert_eq!(analysis.summary, "Updated summary");
    assert_eq!(analysis.quality_score, 75);

    let (count,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM repo_analyses WHERE repository_id = ?1")
            .bind(repo_id)
            .fetch_one(db.pool())
            .await
            .unwrap();
    assert_eq!(count, 1);
}

#[tokio::test]
async fn nonexistent_repository_id_returns_error() {
    let db = Db::in_memory().await.unwrap();

    let err = analyze_repository(
        &db,
        &MockAnalyzer {
            output: sample_output("irrelevant", 10),
            usage: Some(sample_usage()),
            provider: "mock",
            model: "mock",
        },
        999,
    )
    .await
    .unwrap_err();

    assert!(matches!(err, AppError::Storage(_)));
    assert!(err.to_string().contains("repository 999 not found"));
}

#[tokio::test]
async fn usage_none_does_not_create_usage_record() {
    let db = Db::in_memory().await.unwrap();
    let repo_id = seed_repo(&db).await;

    analyze_repository(
        &db,
        &MockAnalyzer {
            output: sample_output("No usage output", 80),
            usage: None,
            provider: "mock",
            model: "mock",
        },
        repo_id,
    )
    .await
    .unwrap();

    let usage = db.usage_totals().await.unwrap();
    assert_eq!(usage.total_tokens, 0);
}

#[tokio::test]
async fn usage_insert_failure_rolls_back_analysis_write() {
    let db = Db::in_memory().await.unwrap();
    let repo_id = seed_repo(&db).await;

    sqlx::query(
        r#"CREATE TRIGGER fail_usage_insert
        BEFORE INSERT ON usage_records
        BEGIN
            SELECT RAISE(FAIL, 'forced usage insert failure');
        END;"#,
    )
    .execute(db.pool())
    .await
    .unwrap();

    let err = analyze_repository(
        &db,
        &MockAnalyzer {
            output: sample_output("Should roll back", 55),
            usage: Some(sample_usage()),
            provider: "mock",
            model: "mock",
        },
        repo_id,
    )
    .await
    .unwrap_err();

    assert!(matches!(err, AppError::Storage(_)));
    assert!(db.get_repo_analysis(repo_id).await.unwrap().is_none());
}

#[tokio::test]
async fn invalid_analysis_json_schema_returns_storage_error_with_repository_context() {
    let db = Db::in_memory().await.unwrap();
    let repo_id = seed_repo(&db).await;

    analyze_repository(
        &db,
        &MockAnalyzer {
            output: sample_output("Valid first pass", 92),
            usage: Some(sample_usage()),
            provider: "mock",
            model: "mock",
        },
        repo_id,
    )
    .await
    .unwrap();

    sqlx::query("UPDATE repo_analyses SET analysis_json = ?1 WHERE repository_id = ?2")
        .bind(r#"{"summary":"broken"}"#)
        .bind(repo_id)
        .execute(db.pool())
        .await
        .unwrap();

    let err = db.get_repo_analysis(repo_id).await.unwrap_err();
    assert!(matches!(err, AppError::Storage(_)));
    assert!(err.to_string().contains(&format!("repository {repo_id}")));
    assert!(err.to_string().contains("get repo analysis"));
}

#[tokio::test]
async fn repository_analysis_records_provider_and_model_from_analyzer() {
    let db = Db::in_memory().await.unwrap();
    let repo_id = seed_repo(&db).await;

    analyze_repository(
        &db,
        &MockAnalyzer {
            output: sample_output("Provider metadata", 90),
            usage: Some(sample_usage()),
            provider: "anthropic",
            model: "claude-test",
        },
        repo_id,
    )
    .await
    .unwrap();

    let row: (String, String) =
        sqlx::query_as("SELECT provider, model FROM usage_records ORDER BY id DESC LIMIT 1")
            .fetch_one(db.pool())
            .await
            .unwrap();

    assert_eq!(row.0, "anthropic");
    assert_eq!(row.1, "claude-test");
}

#[tokio::test]
async fn repository_analysis_creates_embedding_index_job_item_after_success() {
    let db = Db::in_memory().await.unwrap();
    let repo_id = seed_repo(&db).await;

    analyze_repository_with_embedding_index_options(
        &db,
        &MockAnalyzer {
            output: sample_output("Desktop app framework", 92),
            usage: Some(sample_usage()),
            provider: "mock",
            model: "mock",
        },
        repo_id,
        false,
        Some("local-fastembed"),
        Some("intfloat/multilingual-e5-base"),
    )
    .await
    .unwrap();

    let old_task_count: (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM tasks WHERE kind = 'build_repo_vector_index'")
            .fetch_one(db.pool())
            .await
            .unwrap();
    assert_eq!(old_task_count.0, 0);

    let job_id = "embedding-index:1:local-fastembed:intfloat__multilingual-e5-base";
    let job = db.job_by_id(job_id).await.unwrap().unwrap();
    assert_eq!(job.kind, JobKind::EmbeddingIndex);
    assert_eq!(job.status, JobStatus::Running);

    let items = db.job_items_for_job(job_id).await.unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].target_id, repo_id.to_string());
    assert_eq!(items[0].status, JobStatus::Pending);
}

#[tokio::test]
async fn repository_analysis_marks_existing_embedding_stale_before_creating_job_item() {
    let db = Db::in_memory().await.unwrap();
    let repo_id = seed_repo(&db).await;
    db.upsert_repo_embedding_status(RepoEmbeddingStatusInput {
        repo_id,
        embedding_provider: "local-fastembed".to_string(),
        embedding_model: "intfloat/multilingual-e5-base".to_string(),
        embedding_dim: Some(768),
        embedding_text_hash: "previous-hash".to_string(),
        status: RepoEmbeddingStatusKind::Embedded,
        error_message: None,
    })
    .await
    .unwrap();

    analyze_repository_with_embedding_index_options(
        &db,
        &MockAnalyzer {
            output: sample_output("Updated desktop app framework", 94),
            usage: Some(sample_usage()),
            provider: "mock",
            model: "mock",
        },
        repo_id,
        false,
        Some("local-fastembed"),
        Some("intfloat/multilingual-e5-base"),
    )
    .await
    .unwrap();

    let status = db
        .repo_embedding_status(repo_id, "local-fastembed", "intfloat/multilingual-e5-base")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(status.status, RepoEmbeddingStatusKind::Stale);

    let items = db
        .job_items_for_job("embedding-index:1:local-fastembed:intfloat__multilingual-e5-base")
        .await
        .unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].target_id, repo_id.to_string());
}

#[tokio::test]
async fn repository_task_worker_claims_multiple_supported_tasks_up_to_limit() {
    let db = Db::in_memory().await.unwrap();
    let repo_id = seed_repo(&db).await;

    let unsupported_task_id = db
        .enqueue_task(startools_lib::storage::NewTask {
            kind: TaskKind::SyncStars,
            payload: json!({ "repository_id": repo_id }),
        })
        .await
        .unwrap();
    let first_supported_task_id = db
        .enqueue_task(startools_lib::storage::NewTask {
            kind: TaskKind::AnalyzeRepo,
            payload: json!({ "repository_id": repo_id }),
        })
        .await
        .unwrap();
    let second_supported_task_id = db
        .enqueue_task(startools_lib::storage::NewTask {
            kind: TaskKind::BuildRepoVectorIndex,
            payload: json!({ "repository_id": repo_id }),
        })
        .await
        .unwrap();
    let third_supported_task_id = db
        .enqueue_task(startools_lib::storage::NewTask {
            kind: TaskKind::AnalyzeRepo,
            payload: json!({ "repository_id": repo_id }),
        })
        .await
        .unwrap();

    let claimed = claim_repository_tasks_up_to_limit(
        &db,
        &[TaskKind::AnalyzeRepo, TaskKind::BuildRepoVectorIndex],
        REPOSITORY_TASK_CONCURRENCY,
    )
    .await
    .unwrap();

    assert_eq!(claimed.tasks.len(), REPOSITORY_TASK_CONCURRENCY);
    assert_eq!(claimed.tasks[0].id, first_supported_task_id);
    assert_eq!(claimed.tasks[0].kind, TaskKind::AnalyzeRepo);
    assert_eq!(claimed.tasks[1].id, second_supported_task_id);
    assert_eq!(claimed.tasks[1].kind, TaskKind::BuildRepoVectorIndex);
    assert!(claimed.claim_error.is_none());

    let unsupported_task = db.get_task(unsupported_task_id).await.unwrap().unwrap();
    assert_eq!(unsupported_task.status, TaskStatus::Pending);

    let third_supported_task = db.get_task(third_supported_task_id).await.unwrap().unwrap();
    assert_eq!(third_supported_task.status, TaskStatus::Pending);
}

#[tokio::test]
async fn repository_task_worker_claim_helper_caps_limit_to_concurrency() {
    let db = Db::in_memory().await.unwrap();
    let repo_id = seed_repo(&db).await;

    for _ in 0..4 {
        db.enqueue_task(startools_lib::storage::NewTask {
            kind: TaskKind::AnalyzeRepo,
            payload: json!({ "repository_id": repo_id }),
        })
        .await
        .unwrap();
    }

    let claimed = claim_repository_tasks_up_to_limit(
        &db,
        &[TaskKind::AnalyzeRepo],
        REPOSITORY_TASK_CONCURRENCY + 10,
    )
    .await
    .unwrap();

    assert_eq!(claimed.tasks.len(), REPOSITORY_TASK_CONCURRENCY);
    assert!(claimed.claim_error.is_none());
    let next_task = db.claim_next_task().await.unwrap().unwrap();
    assert_eq!(next_task.kind, TaskKind::AnalyzeRepo);
}

#[tokio::test]
async fn repository_task_worker_keeps_partially_claimed_tasks_when_later_claim_fails() {
    let db = Db::in_memory().await.unwrap();
    let repo_id = seed_repo(&db).await;

    let first_task_id = db
        .enqueue_task(startools_lib::storage::NewTask {
            kind: TaskKind::AnalyzeRepo,
            payload: json!({ "repository_id": repo_id }),
        })
        .await
        .unwrap();
    let second_task_id = db
        .enqueue_task(startools_lib::storage::NewTask {
            kind: TaskKind::AnalyzeRepo,
            payload: json!({ "repository_id": repo_id }),
        })
        .await
        .unwrap();

    sqlx::query(
        r#"CREATE TRIGGER fail_second_claim
        BEFORE UPDATE ON tasks
        WHEN NEW.status = 'running'
          AND (SELECT COUNT(*) FROM tasks WHERE status = 'running') >= 1
        BEGIN
            SELECT RAISE(FAIL, 'forced claim failure');
        END;"#,
    )
    .execute(db.pool())
    .await
    .unwrap();

    let batch = claim_repository_tasks_up_to_limit(
        &db,
        &[TaskKind::AnalyzeRepo],
        REPOSITORY_TASK_CONCURRENCY,
    )
    .await
    .unwrap();

    assert_eq!(batch.tasks.len(), 1);
    assert_eq!(batch.tasks[0].id, first_task_id);
    assert_eq!(batch.tasks[0].kind, TaskKind::AnalyzeRepo);
    assert!(matches!(
        batch,
        RepositoryTaskClaimBatch {
            claim_error: Some(_),
            ..
        }
    ));

    let first_task = db.get_task(first_task_id).await.unwrap().unwrap();
    assert_eq!(first_task.status, TaskStatus::Running);

    let second_task = db.get_task(second_task_id).await.unwrap().unwrap();
    assert_eq!(second_task.status, TaskStatus::Pending);
}
