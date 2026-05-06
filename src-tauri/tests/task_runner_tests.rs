use async_trait::async_trait;
use serde_json::json;
use startools_lib::activity_events::{
    ActivityEventKind, ActivityEventPayload, ActivityEventSink, ActivityEventStage,
    ActivityEventStatus, NoopActivityEventSink,
};
use startools_lib::ai::{AiResponse, RepoAnalysisInput, RepoAnalysisOutput, RepoAnalyzer};
use startools_lib::app_state::AppState;
use startools_lib::domain::{TaskKind, TaskStatus, UsageRecord};
use startools_lib::error::{AppError, AppResult};
use startools_lib::github::{GitHubLicense, GitHubOwner, GitHubRepository};
use startools_lib::job_events::{JobEventPayload, JobEventSink, NoopJobEventSink};
use startools_lib::search::embedding_index_job::start_or_resume_unified_embedding_index_job;
use startools_lib::search::{VectorDocumentKind, VectorSearchHit, VectorStore, VectorUpsert};
use startools_lib::storage::search::{
    EmbeddingIndexJobInput, EmbeddingIndexJobStatus, RepoEmbeddingStatusKind,
    VectorIndexStateInput, VectorIndexStatus,
};
use startools_lib::storage::{
    Db, JobInput, JobItemInput, JobKind, JobStatus, NewTask, RepositoryInput, SettingsInput,
};
use startools_lib::tasks::runner::{
    convert_legacy_repository_tasks_to_job_items, recover_repository_job_items,
    run_next_repository_analysis_job_item, run_next_repository_job, run_next_repository_task,
    run_next_repository_task_with_activity_and_job_events, run_next_repository_task_with_events,
    run_next_repository_task_with_refresher, RepositoryMetadataRefresher,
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
struct RecordingActivitySink {
    events: Arc<Mutex<Vec<ActivityEventPayload>>>,
}

impl RecordingActivitySink {
    fn events(&self) -> Vec<ActivityEventPayload> {
        self.events
            .lock()
            .expect("activity event lock poisoned")
            .clone()
    }
}

impl ActivityEventSink for RecordingActivitySink {
    fn emit_activity_event(&self, payload: ActivityEventPayload) {
        self.events
            .lock()
            .expect("activity event lock poisoned")
            .push(payload);
    }
}

#[derive(Clone, Default)]
struct RecordingJobSink {
    events: Arc<Mutex<Vec<JobEventPayload>>>,
}

impl RecordingJobSink {
    fn events(&self) -> Vec<JobEventPayload> {
        self.events.lock().expect("job event lock poisoned").clone()
    }
}

impl JobEventSink for RecordingJobSink {
    fn emit_job_event(&self, payload: JobEventPayload) {
        self.events
            .lock()
            .expect("job event lock poisoned")
            .push(payload);
    }
}

#[derive(Clone, Default)]
struct RecordingAnalyzer {
    inputs: Arc<Mutex<Vec<RepoAnalysisInput>>>,
}

#[async_trait]
impl RepoAnalyzer for RecordingAnalyzer {
    fn provider(&self) -> &str {
        "mock"
    }

    fn model(&self) -> &str {
        "mock"
    }

    async fn analyze_repo(
        &self,
        input: RepoAnalysisInput,
    ) -> AppResult<AiResponse<RepoAnalysisOutput>> {
        self.inputs
            .lock()
            .map_err(|err| AppError::Ai(format!("capture analysis input: {err}")))?
            .push(input);
        Ok(AiResponse {
            output: sample_output("Fresh desktop app framework", 95),
            usage: Some(sample_usage()),
            raw_usage_json: Some(json!({ "total_tokens": 150 })),
        })
    }
}

#[derive(Clone)]
struct FakeRepositoryRefresher {
    repository: GitHubRepository,
}

#[async_trait]
impl RepositoryMetadataRefresher for FakeRepositoryRefresher {
    async fn refresh_repository(&self, _full_name: &str) -> AppResult<GitHubRepository> {
        Ok(self.repository.clone())
    }
}

struct FailingRepositoryRefresher;

#[async_trait]
impl RepositoryMetadataRefresher for FailingRepositoryRefresher {
    async fn refresh_repository(&self, _full_name: &str) -> AppResult<GitHubRepository> {
        Err(AppError::GitHub("forced refresh failure".to_string()))
    }
}

#[derive(Clone, Default)]
struct FakeVectorStore {
    upserts: Arc<Mutex<Vec<VectorUpsert>>>,
    fail_entity_ids: Arc<Mutex<Vec<i64>>>,
}

#[async_trait]
impl VectorStore for FakeVectorStore {
    async fn upsert_text(&self, input: VectorUpsert) -> AppResult<()> {
        if self
            .fail_entity_ids
            .lock()
            .map_err(|err| AppError::Search(format!("read failing vector ids: {err}")))?
            .contains(&input.entity_id)
        {
            return Err(AppError::Search(format!(
                "forced vector failure for {}",
                input.entity_id
            )));
        }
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

fn refreshed_github_repository(github_id: i64) -> GitHubRepository {
    GitHubRepository {
        id: github_id,
        name: "tauri".to_string(),
        full_name: "tauri-apps/tauri".to_string(),
        owner: GitHubOwner {
            login: "tauri-apps".to_string(),
            owner_type: Some("Organization".to_string()),
        },
        description: Some("Fresh GitHub metadata before analysis".to_string()),
        language: Some("Rust".to_string()),
        stargazers_count: 999,
        forks_count: 25,
        watchers_count: 999,
        html_url: "https://github.com/tauri-apps/tauri".to_string(),
        visibility: Some("public".to_string()),
        archived: Some(false),
        disabled: Some(false),
        fork: Some(false),
        default_branch: Some("dev".to_string()),
        homepage: Some("https://tauri.app".to_string()),
        open_issues_count: Some(11),
        size: Some(4567),
        has_issues: Some(true),
        has_discussions: Some(true),
        has_wiki: Some(false),
        has_pages: Some(true),
        topics: vec!["desktop".to_string(), "fresh".to_string()],
        license: Some(GitHubLicense {
            spdx_id: "Apache-2.0".to_string(),
        }),
        created_at: "2020-01-01T00:00:00Z".to_string(),
        updated_at: "2026-04-20T12:00:00Z".to_string(),
        pushed_at: Some("2026-04-21T12:00:00Z".to_string()),
    }
}

#[tokio::test]
async fn analysis_task_emits_activity_stage_events() {
    let db = Db::in_memory().await.unwrap();
    let repository_id = seed_repo(&db, 777).await;
    db.enqueue_task(NewTask {
        kind: TaskKind::AnalyzeRepo,
        payload: json!({
            "repository_id": repository_id,
            "repository_full_name": "tauri-apps/tauri",
            "force_vector_reindex": false
        }),
    })
    .await
    .unwrap();
    let sink = Arc::new(RecordingActivitySink::default());

    let outcome =
        run_next_repository_task_with_events(&db, Some(&MockAnalyzer), None, None, sink.clone())
            .await
            .unwrap()
            .unwrap();

    assert_eq!(outcome.status, TaskStatus::Succeeded);
    let events = sink.events();
    assert_eq!(events.len(), 3);
    assert_eq!(events[0].job_id, format!("repo-task:{}", outcome.task_id));
    assert_eq!(events[0].kind, ActivityEventKind::RepositoryAnalysis);
    assert_eq!(events[0].repository_id, Some(repository_id));
    assert_eq!(
        events[0].repository_full_name.as_deref(),
        Some("tauri-apps/tauri")
    );
    assert_eq!(events[0].status, ActivityEventStatus::Running);
    assert_eq!(events[0].stage, ActivityEventStage::AnalysisFetchingReadme);
    assert_eq!(events[1].status, ActivityEventStatus::Running);
    assert_eq!(events[1].stage, ActivityEventStage::AnalysisRunningLlm);
    assert_eq!(events[2].status, ActivityEventStatus::Completed);
    assert_eq!(events[2].stage, ActivityEventStage::AnalysisSavingResult);
    assert!(events[2].message.contains("Repository analysis completed"));
}

#[tokio::test]
async fn analysis_task_emits_failed_event_when_refresh_fails() {
    let db = Db::in_memory().await.unwrap();
    let repository_id = seed_repo(&db, 778).await;
    db.enqueue_task(NewTask {
        kind: TaskKind::AnalyzeRepo,
        payload: json!({
            "repository_id": repository_id,
            "repository_full_name": "tauri-apps/tauri",
            "refresh_repository_metadata": true
        }),
    })
    .await
    .unwrap();
    let sink = Arc::new(RecordingActivitySink::default());

    let outcome = run_next_repository_task_with_events(
        &db,
        Some(&MockAnalyzer),
        None,
        Some(&FailingRepositoryRefresher),
        sink.clone(),
    )
    .await
    .unwrap()
    .unwrap();

    assert_eq!(outcome.status, TaskStatus::Failed);
    assert!(outcome
        .error
        .as_deref()
        .is_some_and(|error| error.contains("forced refresh failure")));
    let events = sink.events();
    let failed = events.last().expect("failed event should be emitted");
    assert_eq!(failed.status, ActivityEventStatus::Failed);
    assert_eq!(failed.stage, ActivityEventStage::AnalysisRunningLlm);
    assert_eq!(failed.message, "Repository task failed");
    assert!(failed
        .error
        .as_deref()
        .is_some_and(|error| error.contains("forced refresh failure")));
}

#[tokio::test]
async fn no_active_account_leaves_account_storage_unmounted() {
    let controller_db = Db::controller_in_memory().await.unwrap();
    let state = AppState::controller_only(controller_db, "controller.sqlite");

    assert!(state.mounted_account().is_none());
}

#[tokio::test]
async fn run_next_repository_task_processes_analysis_without_legacy_vector_task_when_model_missing()
{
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
    assert!(!db
        .has_active_repository_task(TaskKind::BuildRepoVectorIndex, repository_id)
        .await
        .unwrap());

    let task = db.get_task(task_id).await.unwrap().unwrap();
    assert_eq!(task.status, TaskStatus::Succeeded);
}

#[tokio::test]
async fn repository_analysis_job_item_executes_without_legacy_task() {
    let db = Db::in_memory().await.unwrap();
    let repository_id = seed_repo(&db, 241).await;
    startools_lib::tasks::repository_analysis_job::ensure_repository_analysis_job_item(
        &db,
        1,
        repository_id,
    )
    .await
    .unwrap();

    let legacy_task_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM tasks")
        .fetch_one(db.pool())
        .await
        .unwrap();
    assert_eq!(legacy_task_count, 0);

    let ran = run_next_repository_analysis_job_item(
        &db,
        &db,
        Some(&MockAnalyzer),
        None,
        Arc::new(NoopActivityEventSink),
        Arc::new(NoopJobEventSink),
    )
    .await
    .unwrap();

    assert!(ran);
    let analysis = db.get_repo_analysis(repository_id).await.unwrap().unwrap();
    assert_eq!(analysis.summary, "Desktop app framework");
    let job_id = "repository-analysis:1";
    let items = db.job_items_for_job(job_id).await.unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].status, JobStatus::Succeeded);
    let job = db.job_by_id(job_id).await.unwrap().unwrap();
    assert_eq!(job.status, JobStatus::Succeeded);
    assert_eq!(job.current_count, 1);
}

#[tokio::test]
async fn legacy_tasks_are_converted_to_job_items_idempotently() {
    let db = Db::in_memory().await.unwrap();
    let analysis_repo_id = seed_repo(&db, 245).await;
    let embedding_repo_id = seed_repo_with_analysis(&db, 246).await;

    let analysis_task_id = db
        .enqueue_task(NewTask {
            kind: TaskKind::AnalyzeRepo,
            payload: json!({ "repository_id": analysis_repo_id }),
        })
        .await
        .unwrap();
    db.claim_task(analysis_task_id).await.unwrap();

    let embedding_task_id = db
        .enqueue_task(NewTask {
            kind: TaskKind::BuildRepoVectorIndex,
            payload: json!({
                "repository_id": embedding_repo_id,
                "embedding_provider": "local-fastembed",
                "embedding_model": "intfloat/multilingual-e5-small"
            }),
        })
        .await
        .unwrap();

    let first_count = convert_legacy_repository_tasks_to_job_items(&db)
        .await
        .unwrap();
    let second_count = convert_legacy_repository_tasks_to_job_items(&db)
        .await
        .unwrap();

    assert_eq!(first_count, 2);
    assert_eq!(second_count, 0);

    let analysis_job_id = "repository-analysis:1";
    let analysis_items = db.job_items_for_job(analysis_job_id).await.unwrap();
    assert_eq!(analysis_items.len(), 1);
    assert_eq!(analysis_items[0].kind, JobKind::RepositoryAnalysis);
    assert_eq!(analysis_items[0].target_id, analysis_repo_id.to_string());
    assert_eq!(analysis_items[0].status, JobStatus::Pending);

    let embedding_job_id = "embedding-index:1:local-fastembed:intfloat__multilingual-e5-small";
    let embedding_items = db.job_items_for_job(embedding_job_id).await.unwrap();
    assert_eq!(embedding_items.len(), 1);
    assert_eq!(embedding_items[0].kind, JobKind::EmbeddingIndex);
    assert_eq!(embedding_items[0].target_id, embedding_repo_id.to_string());
    assert_eq!(embedding_items[0].status, JobStatus::Pending);

    let analysis_task = db.get_task(analysis_task_id).await.unwrap().unwrap();
    let embedding_task = db.get_task(embedding_task_id).await.unwrap().unwrap();
    assert_eq!(analysis_task.status, TaskStatus::Succeeded);
    assert_eq!(embedding_task.status, TaskStatus::Succeeded);
}

#[tokio::test]
async fn repository_job_runtime_tick_runs_analysis_job_item_without_legacy_task_claim() {
    let db = Db::in_memory().await.unwrap();
    let repository_id = seed_repo(&db, 247).await;
    startools_lib::tasks::repository_analysis_job::ensure_repository_analysis_job_item(
        &db,
        1,
        repository_id,
    )
    .await
    .unwrap();

    let ran = run_next_repository_job(
        &db,
        &db,
        1,
        Some(&MockAnalyzer),
        None,
        None,
        Arc::new(NoopActivityEventSink),
        Arc::new(NoopJobEventSink),
    )
    .await
    .unwrap();

    assert!(ran);
    assert!(db.get_repo_analysis(repository_id).await.unwrap().is_some());
    let remaining_legacy_tasks: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM tasks")
        .fetch_one(db.pool())
        .await
        .unwrap();
    assert_eq!(remaining_legacy_tasks, 0);
}

#[tokio::test]
async fn run_next_repository_task_updates_repository_analysis_job_item() {
    let db = Db::in_memory().await.unwrap();
    let repository_id = seed_repo(&db, 242).await;
    let job_id = "repository-analysis:1";
    db.upsert_job(JobInput {
        id: job_id.to_string(),
        account_id: Some(1),
        kind: JobKind::RepositoryAnalysis,
        status: JobStatus::Running,
        stage: "analysis_pending".to_string(),
        title: "Repository analysis".to_string(),
        message: Some("Analyzing repositories".to_string()),
        current_count: 0,
        total_count: 1,
        failed_count: 0,
        payload_json: json!({ "account_id": 1 }),
        result_json: None,
        error_message: None,
    })
    .await
    .unwrap();
    db.upsert_job_item(JobItemInput {
        id: format!("{job_id}:repo:{repository_id}"),
        job_id: job_id.to_string(),
        account_id: Some(1),
        kind: JobKind::RepositoryAnalysis,
        target_type: "repository".to_string(),
        target_id: repository_id.to_string(),
        target_label: Some("tauri-apps/tauri".to_string()),
        status: JobStatus::Pending,
        stage: "analysis_pending".to_string(),
        payload_json: json!({ "repository_id": repository_id }),
        result_json: None,
        error_message: None,
    })
    .await
    .unwrap();
    db.enqueue_task(NewTask {
        kind: TaskKind::AnalyzeRepo,
        payload: json!({ "repository_id": repository_id }),
    })
    .await
    .unwrap();

    let outcome = run_next_repository_task(&db, Some(&MockAnalyzer), None)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(outcome.status, TaskStatus::Succeeded);
    let items = db.job_items_for_job(job_id).await.unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].status, JobStatus::Succeeded);
    let job = db.job_by_id(job_id).await.unwrap().unwrap();
    assert_eq!(job.status, JobStatus::Succeeded);
    assert_eq!(job.current_count, 1);
    assert_eq!(job.total_count, 1);
}

#[tokio::test]
async fn run_next_repository_task_emits_repository_analysis_job_events() {
    let db = Db::in_memory().await.unwrap();
    let repository_id = seed_repo(&db, 243).await;
    let job_id = "repository-analysis:1";
    let item_id = format!("{job_id}:repo:{repository_id}");
    db.upsert_job(JobInput {
        id: job_id.to_string(),
        account_id: Some(1),
        kind: JobKind::RepositoryAnalysis,
        status: JobStatus::Running,
        stage: "analysis_pending".to_string(),
        title: "Repository analysis".to_string(),
        message: Some("Analyzing repositories".to_string()),
        current_count: 0,
        total_count: 1,
        failed_count: 0,
        payload_json: json!({ "account_id": 1 }),
        result_json: None,
        error_message: None,
    })
    .await
    .unwrap();
    db.upsert_job_item(JobItemInput {
        id: item_id.clone(),
        job_id: job_id.to_string(),
        account_id: Some(1),
        kind: JobKind::RepositoryAnalysis,
        target_type: "repository".to_string(),
        target_id: repository_id.to_string(),
        target_label: Some("tauri-apps/tauri".to_string()),
        status: JobStatus::Pending,
        stage: "analysis_pending".to_string(),
        payload_json: json!({ "repository_id": repository_id }),
        result_json: None,
        error_message: None,
    })
    .await
    .unwrap();
    db.enqueue_task(NewTask {
        kind: TaskKind::AnalyzeRepo,
        payload: json!({ "repository_id": repository_id }),
    })
    .await
    .unwrap();

    let job_sink = Arc::new(RecordingJobSink::default());
    let outcome = run_next_repository_task_with_activity_and_job_events(
        &db,
        Some(&MockAnalyzer),
        None,
        None,
        Arc::new(RecordingActivitySink::default()),
        job_sink.clone(),
    )
    .await
    .unwrap()
    .unwrap();

    assert_eq!(outcome.status, TaskStatus::Succeeded);
    let events = job_sink.events();
    assert_eq!(events.len(), 2);
    assert_eq!(events[0].job_id, job_id);
    assert_eq!(events[0].item_id.as_deref(), Some(item_id.as_str()));
    assert_eq!(events[0].kind, "repository_analysis");
    assert_eq!(events[0].status, "running");
    assert_eq!(events[0].stage, "analysis_running_llm");
    assert_eq!(events[0].target_label.as_deref(), Some("tauri-apps/tauri"));
    assert_eq!(events[1].job_id, job_id);
    assert_eq!(events[1].item_id.as_deref(), Some(item_id.as_str()));
    assert_eq!(events[1].status, "succeeded");
    assert_eq!(events[1].stage, "analysis_ready");
    assert_eq!(events[1].current, Some(1));
    assert_eq!(events[1].total, Some(1));
}

#[tokio::test]
async fn recover_repository_job_items_resets_interrupted_repository_analysis_items() {
    let db = Db::in_memory().await.unwrap();
    let repository_id = seed_repo(&db, 244).await;
    let job_id = "repository-analysis:1";
    db.upsert_job(JobInput {
        id: job_id.to_string(),
        account_id: Some(1),
        kind: JobKind::RepositoryAnalysis,
        status: JobStatus::Running,
        stage: "analysis_running_llm".to_string(),
        title: "Repository analysis".to_string(),
        message: Some("Analyzing repositories".to_string()),
        current_count: 0,
        total_count: 1,
        failed_count: 0,
        payload_json: json!({ "account_id": 1 }),
        result_json: None,
        error_message: None,
    })
    .await
    .unwrap();
    db.upsert_job_item(JobItemInput {
        id: format!("{job_id}:repo:{repository_id}"),
        job_id: job_id.to_string(),
        account_id: Some(1),
        kind: JobKind::RepositoryAnalysis,
        target_type: "repository".to_string(),
        target_id: repository_id.to_string(),
        target_label: Some("tauri-apps/tauri".to_string()),
        status: JobStatus::Running,
        stage: "analysis_running_llm".to_string(),
        payload_json: json!({ "repository_id": repository_id }),
        result_json: None,
        error_message: None,
    })
    .await
    .unwrap();

    let recovered = recover_repository_job_items(&db).await.unwrap();

    assert_eq!(recovered, 1);
    let items = db.job_items_for_job(job_id).await.unwrap();
    assert_eq!(items[0].status, JobStatus::Pending);
}

#[tokio::test]
async fn run_next_repository_task_enqueues_desired_embedding_index_model_after_analysis() {
    let db = Db::in_memory().await.unwrap();
    db.upsert_settings(SettingsInput {
        github_client_id: None,
        github_client_secret: None,
        github_token: None,
        active_account_id: None,
        chat_provider: None,
        chat_base_url: None,
        chat_api_key: None,
        chat_model: None,
        embedding_provider: Some("local-fastembed".to_string()),
        embedding_base_url: None,
        embedding_api_key: None,
        embedding_model: Some("intfloat/multilingual-e5-base".to_string()),
        active_embedding_provider: Some("local-fastembed".to_string()),
        active_embedding_model: Some("intfloat/multilingual-e5-small".to_string()),
        input_price_per_million: None,
        output_price_per_million: None,
    })
    .await
    .unwrap();
    let repository_id = seed_repo(&db, 142).await;
    db.enqueue_task(NewTask {
        kind: TaskKind::AnalyzeRepo,
        payload: json!({ "repository_id": repository_id }),
    })
    .await
    .unwrap();

    let outcome = run_next_repository_task(&db, Some(&MockAnalyzer), None)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(outcome.status, TaskStatus::Succeeded);
    let old_task_count: (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM tasks WHERE kind = 'build_repo_vector_index'")
            .fetch_one(db.pool())
            .await
            .unwrap();
    assert_eq!(old_task_count.0, 0);

    let job_id = "embedding-index:1:local-fastembed:intfloat__multilingual-e5-base";
    let job = db.job_by_id(job_id).await.unwrap().unwrap();
    assert_eq!(job.status, JobStatus::Running);
    assert_eq!(job.total_count, 1);

    let items = db.job_items_for_job(job_id).await.unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].target_id, repository_id.to_string());
    assert_eq!(items[0].status, JobStatus::Pending);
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

#[tokio::test]
async fn build_vector_index_task_uses_payload_embedding_model_scope() {
    let db = Db::in_memory().await.unwrap();
    let repository_id = seed_repo_with_analysis(&db, 144).await;
    db.enqueue_task(NewTask {
        kind: TaskKind::BuildRepoVectorIndex,
        payload: json!({
            "repository_id": repository_id,
            "force": true,
            "embedding_provider": "local-fastembed",
            "embedding_model": "intfloat/multilingual-e5-base"
        }),
    })
    .await
    .unwrap();
    let vector_store = FakeVectorStore::default();

    let outcome = run_next_repository_task(&db, None, Some(&vector_store))
        .await
        .unwrap()
        .unwrap();

    assert_eq!(outcome.status, TaskStatus::Succeeded);
    let docs = db
        .vector_documents_for_entity_and_model(
            "repository",
            repository_id,
            "local-fastembed",
            "intfloat/multilingual-e5-base",
        )
        .await
        .unwrap();
    assert_eq!(docs.len(), 1);
    assert_eq!(
        docs[0].document_kind,
        VectorDocumentKind::RepoAnalysisSummary
    );
    assert!(docs[0]
        .vector_doc_id
        .starts_with("local-fastembed:intfloat__multilingual-e5-base:"));
}

#[tokio::test]
async fn analyze_repo_task_refreshes_github_metadata_before_reanalysis() {
    let db = Db::in_memory().await.unwrap();
    let repository_id = seed_repo(&db, 45).await;
    db.enqueue_task(NewTask {
        kind: TaskKind::AnalyzeRepo,
        payload: json!({
            "repository_id": repository_id,
            "refresh_repository_metadata": true,
            "force_vector_reindex": true
        }),
    })
    .await
    .unwrap();
    let analyzer = RecordingAnalyzer::default();
    let refresher = FakeRepositoryRefresher {
        repository: refreshed_github_repository(45),
    };

    let outcome =
        run_next_repository_task_with_refresher(&db, Some(&analyzer), None, Some(&refresher))
            .await
            .unwrap()
            .unwrap();

    assert_eq!(outcome.kind, TaskKind::AnalyzeRepo);
    assert_eq!(outcome.status, TaskStatus::Succeeded);

    let repository = db.get_repository(repository_id).await.unwrap().unwrap();
    assert_eq!(
        repository.description.as_deref(),
        Some("Fresh GitHub metadata before analysis")
    );
    assert_eq!(repository.stargazers_count, 999);
    assert_eq!(repository.topics, vec!["desktop", "fresh"]);

    let inputs = analyzer.inputs.lock().unwrap();
    assert_eq!(
        inputs[0].description.as_deref(),
        Some("Fresh GitHub metadata before analysis")
    );
}

#[tokio::test]
async fn forced_vector_index_task_upserts_even_when_source_text_is_current() {
    let db = Db::in_memory().await.unwrap();
    let repository_id = seed_repo_with_analysis(&db, 46).await;
    let vector_store = FakeVectorStore::default();

    db.enqueue_task(NewTask {
        kind: TaskKind::BuildRepoVectorIndex,
        payload: json!({ "repository_id": repository_id }),
    })
    .await
    .unwrap();
    run_next_repository_task(&db, None, Some(&vector_store))
        .await
        .unwrap();

    db.enqueue_task(NewTask {
        kind: TaskKind::BuildRepoVectorIndex,
        payload: json!({ "repository_id": repository_id, "force": true }),
    })
    .await
    .unwrap();

    let outcome = run_next_repository_task(&db, None, Some(&vector_store))
        .await
        .unwrap()
        .unwrap();

    assert_eq!(outcome.kind, TaskKind::BuildRepoVectorIndex);
    assert_eq!(outcome.status, TaskStatus::Succeeded);
    assert_eq!(vector_store.upserts.lock().unwrap().len(), 2);
}

#[tokio::test]
async fn vector_index_rebuild_marks_ready_after_last_repository_index_task() {
    let db = Db::in_memory().await.unwrap();
    let repository_id = seed_repo_with_analysis(&db, 146).await;
    db.upsert_vector_index_state(VectorIndexStateInput {
        embedding_provider: "local-fastembed".to_string(),
        embedding_model: "intfloat/multilingual-e5-base".to_string(),
        status: VectorIndexStatus::Rebuilding,
        total_repositories: 1,
        indexed_repositories: 0,
        last_error: None,
    })
    .await
    .unwrap();
    db.enqueue_task(NewTask {
        kind: TaskKind::BuildRepoVectorIndex,
        payload: json!({
            "repository_id": repository_id,
            "force": true,
            "embedding_provider": "local-fastembed",
            "embedding_model": "intfloat/multilingual-e5-base"
        }),
    })
    .await
    .unwrap();
    let vector_store = FakeVectorStore::default();

    let outcome = run_next_repository_task(&db, None, Some(&vector_store))
        .await
        .unwrap()
        .unwrap();

    assert_eq!(outcome.status, TaskStatus::Succeeded);
    let state = db
        .vector_index_state("local-fastembed", "intfloat/multilingual-e5-base")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(state.status, VectorIndexStatus::Ready);
    assert_eq!(state.indexed_repositories, 1);
}

#[tokio::test]
async fn embedding_job_completion_promotes_desired_model_to_active() {
    let db = Db::in_memory().await.unwrap();
    db.upsert_settings(SettingsInput {
        github_client_id: None,
        github_client_secret: None,
        github_token: None,
        active_account_id: None,
        chat_provider: None,
        chat_base_url: None,
        chat_api_key: None,
        chat_model: None,
        embedding_provider: Some("local-fastembed".to_string()),
        embedding_base_url: None,
        embedding_api_key: None,
        embedding_model: Some("intfloat/multilingual-e5-base".to_string()),
        active_embedding_provider: Some("local-fastembed".to_string()),
        active_embedding_model: Some("intfloat/multilingual-e5-small".to_string()),
        input_price_per_million: None,
        output_price_per_million: None,
    })
    .await
    .unwrap();
    let repository_id = seed_repo_with_analysis(&db, 246).await;
    start_or_resume_unified_embedding_index_job(
        &db,
        1,
        "local-fastembed",
        "intfloat/multilingual-e5-base",
        Some(768),
        None,
    )
    .await
    .unwrap();
    db.upsert_vector_index_state(VectorIndexStateInput {
        embedding_provider: "local-fastembed".to_string(),
        embedding_model: "intfloat/multilingual-e5-base".to_string(),
        status: VectorIndexStatus::Rebuilding,
        total_repositories: 1,
        indexed_repositories: 0,
        last_error: None,
    })
    .await
    .unwrap();
    db.upsert_embedding_index_job(EmbeddingIndexJobInput {
        id: "embedding-index-local-fastembed-intfloat-multilingual-e5-base".to_string(),
        embedding_provider: "local-fastembed".to_string(),
        embedding_model: "intfloat/multilingual-e5-base".to_string(),
        embedding_dim: Some(768),
        status: EmbeddingIndexJobStatus::Running,
        total_count: 1,
        completed_count: 0,
        failed_count: 0,
        error_message: None,
    })
    .await
    .unwrap();
    db.enqueue_task(NewTask {
        kind: TaskKind::BuildRepoVectorIndex,
        payload: json!({
            "repository_id": repository_id,
            "embedding_provider": "local-fastembed",
            "embedding_model": "intfloat/multilingual-e5-base"
        }),
    })
    .await
    .unwrap();
    let vector_store = FakeVectorStore::default();

    let outcome = run_next_repository_task(&db, None, Some(&vector_store))
        .await
        .unwrap()
        .unwrap();

    assert_eq!(outcome.status, TaskStatus::Succeeded);
    let settings = db.get_settings().await.unwrap().unwrap();
    assert_eq!(
        settings.active_embedding_model.as_deref(),
        Some("intfloat/multilingual-e5-base")
    );
    let job = db
        .embedding_index_job_for_model("local-fastembed", "intfloat/multilingual-e5-base")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(job.status, EmbeddingIndexJobStatus::Completed);
    assert_eq!(job.completed_count, 1);
    let unified_job = db
        .job_by_id("embedding-index:1:local-fastembed:intfloat__multilingual-e5-base")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(unified_job.status, JobStatus::Succeeded);
    assert_eq!(unified_job.current_count, 1);
    assert_eq!(unified_job.total_count, 1);
    let unified_items = db
        .job_items_for_job("embedding-index:1:local-fastembed:intfloat__multilingual-e5-base")
        .await
        .unwrap();
    assert_eq!(unified_items.len(), 1);
    assert_eq!(unified_items[0].status, JobStatus::Succeeded);
    let repo_status = db
        .repo_embedding_status(
            repository_id,
            "local-fastembed",
            "intfloat/multilingual-e5-base",
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!(repo_status.status, RepoEmbeddingStatusKind::Embedded);
}

#[tokio::test]
async fn embedding_job_completion_does_not_promote_when_desired_model_changed_before_completion() {
    let db = Db::in_memory().await.unwrap();
    db.upsert_settings(SettingsInput {
        github_client_id: None,
        github_client_secret: None,
        github_token: None,
        active_account_id: None,
        chat_provider: None,
        chat_base_url: None,
        chat_api_key: None,
        chat_model: None,
        embedding_provider: Some("local-fastembed".to_string()),
        embedding_base_url: None,
        embedding_api_key: None,
        embedding_model: Some("BAAI/bge-m3".to_string()),
        active_embedding_provider: Some("local-fastembed".to_string()),
        active_embedding_model: Some("intfloat/multilingual-e5-small".to_string()),
        input_price_per_million: None,
        output_price_per_million: None,
    })
    .await
    .unwrap();
    let repository_id = seed_repo_with_analysis(&db, 286).await;
    db.upsert_vector_index_state(VectorIndexStateInput {
        embedding_provider: "local-fastembed".to_string(),
        embedding_model: "intfloat/multilingual-e5-base".to_string(),
        status: VectorIndexStatus::Rebuilding,
        total_repositories: 1,
        indexed_repositories: 0,
        last_error: None,
    })
    .await
    .unwrap();
    db.upsert_embedding_index_job(EmbeddingIndexJobInput {
        id: "embedding-index-local-fastembed-intfloat-multilingual-e5-base".to_string(),
        embedding_provider: "local-fastembed".to_string(),
        embedding_model: "intfloat/multilingual-e5-base".to_string(),
        embedding_dim: Some(768),
        status: EmbeddingIndexJobStatus::Running,
        total_count: 1,
        completed_count: 0,
        failed_count: 0,
        error_message: None,
    })
    .await
    .unwrap();
    db.enqueue_task(NewTask {
        kind: TaskKind::BuildRepoVectorIndex,
        payload: json!({
            "repository_id": repository_id,
            "embedding_provider": "local-fastembed",
            "embedding_model": "intfloat/multilingual-e5-base"
        }),
    })
    .await
    .unwrap();
    let vector_store = FakeVectorStore::default();

    let outcome = run_next_repository_task(&db, None, Some(&vector_store))
        .await
        .unwrap()
        .unwrap();

    assert_eq!(outcome.status, TaskStatus::Succeeded);
    let settings = db.get_settings().await.unwrap().unwrap();
    assert_eq!(
        settings.active_embedding_model.as_deref(),
        Some("intfloat/multilingual-e5-small")
    );
    let job = db
        .embedding_index_job_for_model("local-fastembed", "intfloat/multilingual-e5-base")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(job.status, EmbeddingIndexJobStatus::Completed);
}

#[tokio::test]
async fn embedding_job_does_not_promote_when_another_repo_status_failed() {
    let db = Db::in_memory().await.unwrap();
    db.upsert_settings(SettingsInput {
        github_client_id: None,
        github_client_secret: None,
        github_token: None,
        active_account_id: None,
        chat_provider: None,
        chat_base_url: None,
        chat_api_key: None,
        chat_model: None,
        embedding_provider: Some("local-fastembed".to_string()),
        embedding_base_url: None,
        embedding_api_key: None,
        embedding_model: Some("intfloat/multilingual-e5-base".to_string()),
        active_embedding_provider: Some("local-fastembed".to_string()),
        active_embedding_model: Some("intfloat/multilingual-e5-small".to_string()),
        input_price_per_million: None,
        output_price_per_million: None,
    })
    .await
    .unwrap();
    let failed_repo_id = seed_repo_with_analysis(&db, 346).await;
    let successful_repo_id = seed_repo_with_analysis(&db, 347).await;
    db.upsert_vector_index_state(VectorIndexStateInput {
        embedding_provider: "local-fastembed".to_string(),
        embedding_model: "intfloat/multilingual-e5-base".to_string(),
        status: VectorIndexStatus::Rebuilding,
        total_repositories: 2,
        indexed_repositories: 0,
        last_error: None,
    })
    .await
    .unwrap();
    db.upsert_embedding_index_job(EmbeddingIndexJobInput {
        id: "embedding-index-local-fastembed-intfloat-multilingual-e5-base".to_string(),
        embedding_provider: "local-fastembed".to_string(),
        embedding_model: "intfloat/multilingual-e5-base".to_string(),
        embedding_dim: Some(768),
        status: EmbeddingIndexJobStatus::Running,
        total_count: 2,
        completed_count: 0,
        failed_count: 0,
        error_message: None,
    })
    .await
    .unwrap();
    for repository_id in [failed_repo_id, successful_repo_id] {
        db.enqueue_task(NewTask {
            kind: TaskKind::BuildRepoVectorIndex,
            payload: json!({
                "repository_id": repository_id,
                "embedding_provider": "local-fastembed",
                "embedding_model": "intfloat/multilingual-e5-base"
            }),
        })
        .await
        .unwrap();
    }
    let vector_store = FakeVectorStore::default();
    vector_store
        .fail_entity_ids
        .lock()
        .unwrap()
        .push(failed_repo_id);

    let failed = run_next_repository_task(&db, None, Some(&vector_store))
        .await
        .unwrap()
        .unwrap();
    let succeeded = run_next_repository_task(&db, None, Some(&vector_store))
        .await
        .unwrap()
        .unwrap();

    assert_eq!(failed.status, TaskStatus::Failed);
    assert_eq!(succeeded.status, TaskStatus::Succeeded);
    let settings = db.get_settings().await.unwrap().unwrap();
    assert_eq!(
        settings.active_embedding_model.as_deref(),
        Some("intfloat/multilingual-e5-small")
    );
    let job = db
        .embedding_index_job_for_model("local-fastembed", "intfloat/multilingual-e5-base")
        .await
        .unwrap()
        .unwrap();
    assert_ne!(job.status, EmbeddingIndexJobStatus::Completed);
}
