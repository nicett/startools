use async_trait::async_trait;
use serde_json::json;
use startools_lib::activity_events::NoopActivityEventSink;
use startools_lib::ai::{AiResponse, RepoAnalysisInput, RepoAnalysisOutput, RepoAnalyzer};
use startools_lib::app_state::AppState;
use startools_lib::domain::UsageRecord;
use startools_lib::error::{AppError, AppResult};
use startools_lib::github::{GitHubLicense, GitHubOwner, GitHubRepository};
use startools_lib::job_events::{JobEventPayload, JobEventSink, NoopJobEventSink};
use startools_lib::search::{VectorSearchHit, VectorStore, VectorUpsert};
use startools_lib::storage::search::{
    EmbeddingIndexJobInput, EmbeddingIndexJobStatus, RepoEmbeddingStatusKind,
    VectorIndexStateInput, VectorIndexStatus,
};
use startools_lib::storage::{
    Db, JobInput, JobItemInput, JobKind, JobStatus, RepositoryInput, SettingsInput,
};
use startools_lib::tasks::runner::{
    recover_repository_job_items, run_next_repository_analysis_job_item,
    run_next_repository_analysis_job_item_with_timeout, run_next_vector_index_job,
    RepositoryMetadataRefresher,
};
use std::sync::{Arc, Mutex};
use tokio::time::Duration;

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

struct FailingAnalyzer {
    message: &'static str,
}

#[async_trait]
impl RepoAnalyzer for FailingAnalyzer {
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
        Err(AppError::Ai(self.message.to_string()))
    }
}

struct HangingAnalyzer;

#[async_trait]
impl RepoAnalyzer for HangingAnalyzer {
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
        tokio::time::sleep(Duration::from_secs(60)).await;
        Ok(AiResponse {
            output: sample_output("Late result", 50),
            usage: None,
            raw_usage_json: None,
        })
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
async fn no_active_account_leaves_account_storage_unmounted() {
    let controller_db = Db::controller_in_memory().await.unwrap();
    let state = AppState::controller_only(controller_db, "controller.sqlite");

    assert!(state.mounted_account().is_none());
}

#[tokio::test]
async fn repository_analysis_job_item_executes_without_legacy_task_queue() {
    let db = Db::in_memory().await.unwrap();
    let repository_id = seed_repo(&db, 241).await;
    startools_lib::tasks::repository_analysis_job::ensure_repository_analysis_job_item(
        &db,
        1,
        repository_id,
    )
    .await
    .unwrap();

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
    let job = db
        .job_by_id("repository-analysis:1")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(job.status, JobStatus::Succeeded);
    assert_eq!(job.current_count, 1);
}

#[tokio::test]
async fn repository_analysis_job_item_does_not_enqueue_embedding_index_when_model_is_configured() {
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
        active_embedding_provider: None,
        active_embedding_model: None,
        input_price_per_million: None,
        output_price_per_million: None,
    })
    .await
    .unwrap();
    let repository_id = seed_repo(&db, 249).await;
    startools_lib::tasks::repository_analysis_job::ensure_repository_analysis_job_item(
        &db,
        1,
        repository_id,
    )
    .await
    .unwrap();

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
    assert!(db.get_repo_analysis(repository_id).await.unwrap().is_some());
    assert!(db
        .job_by_id("embedding-index:1:local-fastembed:intfloat__multilingual-e5-base")
        .await
        .unwrap()
        .is_none());
}

#[tokio::test]
async fn repository_analysis_job_item_emits_repository_analysis_job_events() {
    let db = Db::in_memory().await.unwrap();
    let repository_id = seed_repo(&db, 243).await;
    startools_lib::tasks::repository_analysis_job::ensure_repository_analysis_job_item(
        &db,
        1,
        repository_id,
    )
    .await
    .unwrap();
    let sink = Arc::new(RecordingJobSink::default());

    let ran = run_next_repository_analysis_job_item(
        &db,
        &db,
        Some(&MockAnalyzer),
        None,
        Arc::new(NoopActivityEventSink),
        sink.clone() as Arc<dyn JobEventSink>,
    )
    .await
    .unwrap();

    assert!(ran);
    let events = sink.events();
    assert_eq!(events.len(), 2);
    assert!(events
        .iter()
        .any(|event| event.stage == "analysis_running_llm"));
    assert!(events.iter().any(|event| event.stage == "analysis_ready"));
}

#[tokio::test]
async fn repository_analysis_job_item_persists_repository_analysis_job_events() {
    let db = Db::in_memory().await.unwrap();
    let repository_id = seed_repo(&db, 245).await;
    startools_lib::tasks::repository_analysis_job::ensure_repository_analysis_job_item(
        &db,
        1,
        repository_id,
    )
    .await
    .unwrap();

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
    let events = db
        .job_events_for_job("repository-analysis:1", 50)
        .await
        .unwrap();
    assert_eq!(events.len(), 2);
    assert_eq!(events[0].stage, "analysis_running_llm");
    assert_eq!(events[0].status, JobStatus::Running);
    assert_eq!(events[1].stage, "analysis_ready");
    assert_eq!(events[1].status, JobStatus::Succeeded);
}

#[tokio::test]
async fn repository_analysis_timeout_marks_item_failed_and_releases_queue() {
    let db = Db::in_memory().await.unwrap();
    let repository_id = seed_repo(&db, 246).await;
    startools_lib::tasks::repository_analysis_job::ensure_repository_analysis_job_item(
        &db,
        1,
        repository_id,
    )
    .await
    .unwrap();

    let ran = run_next_repository_analysis_job_item_with_timeout(
        &db,
        &db,
        Some(&HangingAnalyzer),
        None,
        Arc::new(NoopActivityEventSink),
        Arc::new(NoopJobEventSink),
        Duration::from_millis(10),
    )
    .await
    .unwrap();

    assert!(ran);
    let items = db.job_items_for_job("repository-analysis:1").await.unwrap();
    assert_eq!(items[0].status, JobStatus::Failed);
    assert_eq!(items[0].stage, "analysis_failed");
    assert!(items[0]
        .error_message
        .as_deref()
        .unwrap()
        .contains("timed out"));
    assert!(items[0]
        .error_message
        .as_deref()
        .unwrap()
        .contains("tauri-apps/tauri"));
    assert!(items[0]
        .error_message
        .as_deref()
        .unwrap()
        .contains("mock/mock"));
    let events = db
        .job_events_for_job("repository-analysis:1", 50)
        .await
        .unwrap();
    let failed_event = events
        .iter()
        .find(|event| event.stage == "analysis_failed" && event.status == JobStatus::Failed)
        .expect("failed event");
    assert!(failed_event
        .message
        .as_deref()
        .unwrap()
        .contains("tauri-apps/tauri"));
    assert!(failed_event
        .error_message
        .as_deref()
        .unwrap()
        .contains("mock/mock"));
}

#[tokio::test]
async fn repeated_ai_failures_pause_repository_analysis_job_before_draining_queue() {
    let db = Db::in_memory().await.unwrap();
    let analyzer = FailingAnalyzer {
        message: "OpenAI-compatible repository analysis failed: model requires more system memory",
    };
    for github_id in [301, 302, 303, 304] {
        let repository_id = seed_repo(&db, github_id).await;
        startools_lib::tasks::repository_analysis_job::ensure_repository_analysis_job_item(
            &db,
            1,
            repository_id,
        )
        .await
        .unwrap();
    }

    for _ in 0..3 {
        let ran = run_next_repository_analysis_job_item(
            &db,
            &db,
            Some(&analyzer),
            None,
            Arc::new(NoopActivityEventSink),
            Arc::new(NoopJobEventSink),
        )
        .await
        .unwrap();
        assert!(ran);
    }

    let job_id = "repository-analysis:1";
    let job = db.job_by_id(job_id).await.unwrap().unwrap();
    assert_eq!(job.status, JobStatus::Waiting);
    assert_eq!(job.stage, "analysis_waiting");

    let counts = db.job_item_counts(job_id).await.unwrap();
    assert_eq!(counts.failed_count, 3);
    assert_eq!(counts.pending_count, 1);

    let ran = run_next_repository_analysis_job_item(
        &db,
        &db,
        Some(&analyzer),
        None,
        Arc::new(NoopActivityEventSink),
        Arc::new(NoopJobEventSink),
    )
    .await
    .unwrap();
    assert!(!ran);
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
async fn vector_index_job_reconciles_analyzed_repositories_and_processes_one_item() {
    let db = Db::in_memory().await.unwrap();
    let repository_id = seed_repo_with_analysis(&db, 250).await;
    let vector_store = FakeVectorStore::default();

    let ran = run_next_vector_index_job(
        &db,
        &db,
        1,
        &vector_store,
        "local-fastembed",
        "intfloat/multilingual-e5-base",
        Some(768),
        Arc::new(NoopJobEventSink),
    )
    .await
    .unwrap();

    assert!(ran);
    assert_eq!(vector_store.upserts.lock().unwrap().len(), 1);
    let job_id = "embedding-index:1:local-fastembed:intfloat__multilingual-e5-base";
    let job = db.job_by_id(job_id).await.unwrap().unwrap();
    assert_eq!(job.status, JobStatus::Succeeded);
    assert_eq!(job.current_count, 1);
    let items = db.job_items_for_job(job_id).await.unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].target_id, repository_id.to_string());
    assert_eq!(items[0].status, JobStatus::Succeeded);
}

#[tokio::test]
async fn vector_index_job_promotes_desired_model_when_strictly_ready() {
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
    let vector_store = FakeVectorStore::default();

    let ran = run_next_vector_index_job(
        &db,
        &db,
        1,
        &vector_store,
        "local-fastembed",
        "intfloat/multilingual-e5-base",
        Some(768),
        Arc::new(NoopJobEventSink),
    )
    .await
    .unwrap();

    assert!(ran);
    let settings = db.get_settings().await.unwrap().unwrap();
    assert_eq!(
        settings.active_embedding_model.as_deref(),
        Some("intfloat/multilingual-e5-base")
    );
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
async fn vector_index_job_does_not_promote_when_desired_model_changed_before_completion() {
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
        embedding_provider: Some("BAAI/bge-m3".to_string()),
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
    seed_repo_with_analysis(&db, 286).await;
    let vector_store = FakeVectorStore::default();

    let ran = run_next_vector_index_job(
        &db,
        &db,
        1,
        &vector_store,
        "local-fastembed",
        "intfloat/multilingual-e5-base",
        Some(768),
        Arc::new(NoopJobEventSink),
    )
    .await
    .unwrap();

    assert!(ran);
    let settings = db.get_settings().await.unwrap().unwrap();
    assert_eq!(
        settings.active_embedding_model.as_deref(),
        Some("intfloat/multilingual-e5-small")
    );
}

#[tokio::test]
async fn vector_index_job_does_not_promote_when_another_repo_status_failed() {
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
    seed_repo_with_analysis(&db, 347).await;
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
    let vector_store = FakeVectorStore::default();
    vector_store
        .fail_entity_ids
        .lock()
        .unwrap()
        .push(failed_repo_id);

    let failed = run_next_vector_index_job(
        &db,
        &db,
        1,
        &vector_store,
        "local-fastembed",
        "intfloat/multilingual-e5-base",
        Some(768),
        Arc::new(NoopJobEventSink),
    )
    .await;
    assert!(failed.is_err());

    let succeeded = run_next_vector_index_job(
        &db,
        &db,
        1,
        &vector_store,
        "local-fastembed",
        "intfloat/multilingual-e5-base",
        Some(768),
        Arc::new(NoopJobEventSink),
    )
    .await
    .unwrap();
    assert!(succeeded);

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

#[tokio::test]
async fn repository_metadata_refresher_trait_remains_available_for_future_analysis_refresh() {
    let refreshed = refreshed_github_repository(45);
    let refresher = FakeRepositoryRefresher {
        repository: refreshed.clone(),
    };

    let result = refresher
        .refresh_repository("tauri-apps/tauri")
        .await
        .unwrap();

    assert_eq!(result.id, 45);
    assert_eq!(result.description, refreshed.description);
}
