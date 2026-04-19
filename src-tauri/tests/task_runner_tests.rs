use async_trait::async_trait;
use serde_json::json;
use startools_lib::ai::{AiResponse, RepoAnalysisInput, RepoAnalysisOutput, RepoAnalyzer};
use startools_lib::domain::{TaskKind, TaskStatus, UsageRecord};
use startools_lib::error::{AppError, AppResult};
use startools_lib::search::{VectorSearchHit, VectorStore, VectorUpsert};
use startools_lib::storage::{Db, NewTask, RepositoryInput};
use startools_lib::tasks::runner::run_next_repository_task;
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
        topics: vec!["desktop".to_string(), "rust".to_string()],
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

struct MockAnalyzer;

#[async_trait]
impl RepoAnalyzer for MockAnalyzer {
    fn provider(&self) -> &str {
        "mock"
    }

    fn model(&self) -> &str {
        "mock"
    }

    async fn analyze_repo(
        &self,
        _input: RepoAnalysisInput,
    ) -> AppResult<AiResponse<RepoAnalysisOutput>> {
        Ok(AiResponse {
            output: sample_output("Desktop app framework", 92),
            usage: Some(sample_usage()),
            raw_usage_json: Some(json!({ "total_tokens": 150 })),
        })
    }
}

#[derive(Clone, Default)]
struct FakeVectorStore {
    upserts: Arc<Mutex<Vec<VectorUpsert>>>,
}

#[async_trait]
impl VectorStore for FakeVectorStore {
    async fn upsert_text(&self, input: VectorUpsert) -> AppResult<()> {
        self.upserts
            .lock()
            .map_err(|err| AppError::Search(format!("capture vector upsert: {err}")))?
            .push(input);
        Ok(())
    }

    async fn search(&self, _query: &str, _limit: usize) -> AppResult<Vec<VectorSearchHit>> {
        Ok(vec![])
    }
}

async fn seed_repo(db: &Db, github_id: i64) -> i64 {
    let account_id = db.upsert_account("octo", "token").await.unwrap();
    db.upsert_repository(sample_repository_input(account_id, github_id))
        .await
        .unwrap()
}

async fn seed_repo_with_analysis(db: &Db, github_id: i64) -> i64 {
    let repository_id = seed_repo(db, github_id).await;
    db.upsert_repo_analysis(repository_id, &sample_output("Desktop app framework", 92))
        .await
        .unwrap();
    repository_id
}

#[tokio::test]
async fn run_next_repository_task_processes_analysis_and_enqueues_vector_index() {
    let db = Db::in_memory().await.unwrap();
    let repository_id = seed_repo(&db, 42).await;
    let task_id = db
        .enqueue_task(NewTask {
            kind: TaskKind::AnalyzeRepo,
            payload: json!({ "repository_id": repository_id }),
        })
        .await
        .unwrap();

    let outcome = run_next_repository_task(&db, Some(&MockAnalyzer), None)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(outcome.kind, TaskKind::AnalyzeRepo);
    assert_eq!(outcome.status, TaskStatus::Succeeded);
    assert!(outcome.error.is_none());
    assert!(db.get_repo_analysis(repository_id).await.unwrap().is_some());
    assert!(
        db.has_active_repository_task(TaskKind::BuildRepoVectorIndex, repository_id)
            .await
            .unwrap()
    );

    let task = db.get_task(task_id).await.unwrap().unwrap();
    assert_eq!(task.status, TaskStatus::Succeeded);
}

#[tokio::test]
async fn run_next_repository_task_leaves_vector_index_pending_without_vector_store() {
    let db = Db::in_memory().await.unwrap();
    let repository_id = seed_repo_with_analysis(&db, 43).await;
    let task_id = db
        .enqueue_task(NewTask {
            kind: TaskKind::BuildRepoVectorIndex,
            payload: json!({ "repository_id": repository_id }),
        })
        .await
        .unwrap();

    let outcome = run_next_repository_task(&db, Some(&MockAnalyzer), None)
        .await
        .unwrap();

    assert!(outcome.is_none());

    let task = db.get_task(task_id).await.unwrap().unwrap();
    assert_eq!(task.status, TaskStatus::Pending);
}

#[tokio::test]
async fn run_next_repository_task_processes_vector_index_when_store_is_available() {
    let db = Db::in_memory().await.unwrap();
    let repository_id = seed_repo_with_analysis(&db, 44).await;
    let task_id = db
        .enqueue_task(NewTask {
            kind: TaskKind::BuildRepoVectorIndex,
            payload: json!({ "repository_id": repository_id }),
        })
        .await
        .unwrap();
    let vector_store = FakeVectorStore::default();

    let outcome = run_next_repository_task(&db, None, Some(&vector_store))
        .await
        .unwrap()
        .unwrap();

    assert_eq!(outcome.kind, TaskKind::BuildRepoVectorIndex);
    assert_eq!(outcome.status, TaskStatus::Succeeded);
    assert!(outcome.error.is_none());
    assert_eq!(vector_store.upserts.lock().unwrap().len(), 1);
    assert_eq!(
        db.vector_documents_for_entity("repository", repository_id)
            .await
            .unwrap()
            .len(),
        1
    );

    let task = db.get_task(task_id).await.unwrap().unwrap();
    assert_eq!(task.status, TaskStatus::Succeeded);
}
