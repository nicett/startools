use async_trait::async_trait;
use serde_json::json;
use startools_lib::ai::RepoAnalysisOutput;
use startools_lib::domain::TaskKind;
use startools_lib::error::{AppError, AppResult};
use startools_lib::job_events::{JobEventPayload, JobEventSink};
use startools_lib::search::embedding_index_job::{
    run_next_unified_embedding_index_item, start_or_resume_unified_embedding_index_job,
};
use startools_lib::search::embedding_index_readiness::embedding_index_readiness;
use startools_lib::search::{
    VectorDocumentInput, VectorDocumentKind, VectorDocumentRow, VectorSearchHit, VectorStore,
    VectorUpsert,
};
use startools_lib::storage::search::{
    EmbeddingIndexJobInput, EmbeddingIndexJobRow, EmbeddingIndexJobStatus,
    RepoEmbeddingStatusInput, RepoEmbeddingStatusKind, VectorIndexStateInput, VectorIndexStatus,
    VectorIndexStatusRow,
};
use startools_lib::storage::{
    Db, JobInput, JobItemInput, JobKind, JobStage, JobStatus, NewTask, RepositoryInput,
};
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct RecordingJobSink {
    events: Mutex<Vec<JobEventPayload>>,
}

impl RecordingJobSink {
    fn events(&self) -> Vec<JobEventPayload> {
        self.events.lock().unwrap().clone()
    }
}

impl JobEventSink for RecordingJobSink {
    fn emit_job_event(&self, payload: JobEventPayload) {
        self.events.lock().unwrap().push(payload);
    }
}

#[derive(Clone, Default)]
struct FakeVectorStore {
    upserts: Arc<Mutex<Vec<VectorUpsert>>>,
    fail_upsert: bool,
}

#[async_trait]
impl VectorStore for FakeVectorStore {
    async fn upsert_text(&self, input: VectorUpsert) -> AppResult<()> {
        if self.fail_upsert {
            return Err(AppError::Search("vector write failed".to_string()));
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

fn doc(
    entity_type: &str,
    entity_id: i64,
    document_kind: VectorDocumentKind,
    vector_doc_id: &str,
    source_text: &str,
) -> VectorDocumentInput {
    VectorDocumentInput {
        entity_type: entity_type.to_string(),
        entity_id,
        document_kind,
        vector_doc_id: vector_doc_id.to_string(),
        source_text: source_text.to_string(),
        embedding_provider: "legacy".to_string(),
        embedding_model: "legacy".to_string(),
    }
}

fn model_doc(
    entity_type: &str,
    entity_id: i64,
    document_kind: VectorDocumentKind,
    vector_doc_id: &str,
    source_text: &str,
    provider: &str,
    model: &str,
) -> VectorDocumentInput {
    VectorDocumentInput {
        entity_type: entity_type.to_string(),
        entity_id,
        document_kind,
        vector_doc_id: vector_doc_id.to_string(),
        source_text: source_text.to_string(),
        embedding_provider: provider.to_string(),
        embedding_model: model.to_string(),
    }
}

fn sample_repository_input(account_id: i64, github_id: i64, is_starred: bool) -> RepositoryInput {
    RepositoryInput {
        account_id,
        github_id,
        name: format!("repo-{github_id}"),
        full_name: format!("owner/repo-{github_id}"),
        owner_login: "owner".to_string(),
        owner_type: Some("User".to_string()),
        description: Some("Test repository".to_string()),
        topics: vec!["rust".to_string()],
        language: Some("Rust".to_string()),
        license: Some("MIT".to_string()),
        visibility: Some("public".to_string()),
        archived: Some(false),
        disabled: Some(false),
        is_fork: Some(false),
        default_branch: Some("main".to_string()),
        homepage: None,
        stargazers_count: 10,
        watchers_count: 10,
        forks_count: 1,
        open_issues_count: Some(0),
        size: Some(123),
        starred_at: Some("2026-04-01T10:00:00Z".to_string()),
        created_at: Some("2020-01-01T00:00:00Z".to_string()),
        updated_at: Some("2026-01-01T00:00:00Z".to_string()),
        pushed_at: Some("2026-01-02T00:00:00Z".to_string()),
        has_issues: Some(true),
        has_discussions: Some(false),
        has_wiki: Some(true),
        has_pages: Some(false),
        html_url: format!("https://github.com/owner/repo-{github_id}"),
        is_starred,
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
        recommended_for: vec!["Rust teams".to_string()],
        not_recommended_for: vec![],
    }
}

async fn seed_analyzed_repository(db: &Db, github_id: i64, is_starred: bool) -> i64 {
    let repo_id = db
        .upsert_repository(sample_repository_input(1, github_id, is_starred))
        .await
        .unwrap();
    db.upsert_repo_analysis(repo_id, &sample_output(&format!("summary {github_id}")))
        .await
        .unwrap();
    repo_id
}

#[tokio::test]
async fn embedding_dependency_counts_distinguish_ready_waiting_and_failed_repos() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token").await.unwrap();

    let analyzed_id = db
        .upsert_repository(sample_repository_input(account_id, 101, true))
        .await
        .unwrap();
    db.upsert_repo_analysis(analyzed_id, &sample_output("Analyzed"))
        .await
        .unwrap();

    let waiting_id = db
        .upsert_repository(sample_repository_input(account_id, 102, true))
        .await
        .unwrap();

    let embedded_id = db
        .upsert_repository(sample_repository_input(account_id, 103, true))
        .await
        .unwrap();
    db.upsert_repo_analysis(embedded_id, &sample_output("Embedded"))
        .await
        .unwrap();
    db.upsert_repo_embedding_status(RepoEmbeddingStatusInput {
        repo_id: embedded_id,
        embedding_provider: "local-fastembed".to_string(),
        embedding_model: "intfloat/multilingual-e5-base".to_string(),
        embedding_dim: Some(768),
        embedding_text_hash: "hash".to_string(),
        status: RepoEmbeddingStatusKind::Embedded,
        error_message: None,
    })
    .await
    .unwrap();

    let failed_id = db
        .upsert_repository(sample_repository_input(account_id, 104, true))
        .await
        .unwrap();
    db.upsert_repo_analysis(failed_id, &sample_output("Failed"))
        .await
        .unwrap();
    db.upsert_repo_embedding_status(RepoEmbeddingStatusInput {
        repo_id: failed_id,
        embedding_provider: "local-fastembed".to_string(),
        embedding_model: "intfloat/multilingual-e5-base".to_string(),
        embedding_dim: Some(768),
        embedding_text_hash: "old-hash".to_string(),
        status: RepoEmbeddingStatusKind::Failed,
        error_message: Some("embed failed".to_string()),
    })
    .await
    .unwrap();

    let counts = db
        .embedding_dependency_counts("local-fastembed", "intfloat/multilingual-e5-base")
        .await
        .unwrap();

    assert_eq!(counts.starred_total, 4);
    assert_eq!(counts.embedded_count, 1);
    assert_eq!(counts.ready_to_index_count, 2);
    assert_eq!(counts.waiting_for_analysis_count, 1);
    assert_eq!(counts.failed_count, 1);
    assert!(waiting_id > 0);
}

#[tokio::test]
async fn vector_document_mapping_round_trips_full_row() {
    let db = Db::in_memory().await.unwrap();
    db.upsert_vector_document(doc(
        "repository",
        7,
        VectorDocumentKind::RepoAnalysisSummary,
        "repo-analysis-7",
        "Rust desktop application framework",
    ))
    .await
    .unwrap();

    let docs = db
        .vector_documents_for_entity("repository", 7)
        .await
        .unwrap();
    assert_eq!(
        docs,
        vec![VectorDocumentRow {
            entity_type: "repository".to_string(),
            entity_id: 7,
            document_kind: VectorDocumentKind::RepoAnalysisSummary,
            vector_doc_id: "repo-analysis-7".to_string(),
            source_text: "Rust desktop application framework".to_string(),
            embedding_provider: "legacy".to_string(),
            embedding_model: "legacy".to_string(),
        }]
    );
}

#[tokio::test]
async fn same_natural_key_updates_vector_doc_id_and_source_text() {
    let db = Db::in_memory().await.unwrap();
    db.upsert_vector_document(doc(
        "repository",
        7,
        VectorDocumentKind::RepoAnalysisSummary,
        "repo-analysis-7-v1",
        "First summary",
    ))
    .await
    .unwrap();

    db.upsert_vector_document(doc(
        "repository",
        7,
        VectorDocumentKind::RepoAnalysisSummary,
        "repo-analysis-7-v2",
        "Updated summary",
    ))
    .await
    .unwrap();

    let docs = db
        .vector_documents_for_entity("repository", 7)
        .await
        .unwrap();
    assert_eq!(docs.len(), 1);
    assert_eq!(
        docs[0].document_kind,
        VectorDocumentKind::RepoAnalysisSummary
    );
    assert_eq!(docs[0].vector_doc_id, "repo-analysis-7-v2");
    assert_eq!(docs[0].source_text, "Updated summary");
}

#[tokio::test]
async fn duplicate_vector_doc_id_is_reassigned_across_natural_keys_without_duplicates() {
    let db = Db::in_memory().await.unwrap();
    db.upsert_vector_document(doc(
        "repository",
        7,
        VectorDocumentKind::RepoAnalysisSummary,
        "shared-doc",
        "Repository summary",
    ))
    .await
    .unwrap();

    db.upsert_vector_document(doc(
        "collection",
        99,
        VectorDocumentKind::CollectionSummary,
        "shared-doc",
        "Collection summary",
    ))
    .await
    .unwrap();

    let repository_docs = db
        .vector_documents_for_entity("repository", 7)
        .await
        .unwrap();
    assert!(repository_docs.is_empty());

    let collection_docs = db
        .vector_documents_for_entity("collection", 99)
        .await
        .unwrap();
    assert_eq!(
        collection_docs,
        vec![VectorDocumentRow {
            entity_type: "collection".to_string(),
            entity_id: 99,
            document_kind: VectorDocumentKind::CollectionSummary,
            vector_doc_id: "shared-doc".to_string(),
            source_text: "Collection summary".to_string(),
            embedding_provider: "legacy".to_string(),
            embedding_model: "legacy".to_string(),
        }]
    );

    let (count,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM vector_documents WHERE vector_doc_id = ?1")
            .bind("shared-doc")
            .fetch_one(db.pool())
            .await
            .unwrap();
    assert_eq!(count, 1);
}

#[tokio::test]
async fn vector_documents_for_entity_returns_all_kinds_in_document_kind_order() {
    let db = Db::in_memory().await.unwrap();
    db.upsert_vector_document(doc(
        "repository",
        7,
        VectorDocumentKind::RepoReadmeSummary,
        "repo-readme-7",
        "README summary",
    ))
    .await
    .unwrap();
    db.upsert_vector_document(doc(
        "repository",
        7,
        VectorDocumentKind::RepoAnalysisSummary,
        "repo-analysis-7",
        "Analysis summary",
    ))
    .await
    .unwrap();

    let docs = db
        .vector_documents_for_entity("repository", 7)
        .await
        .unwrap();
    let kinds: Vec<_> = docs.iter().map(|doc| doc.document_kind).collect();
    assert_eq!(
        kinds,
        vec![
            VectorDocumentKind::RepoAnalysisSummary,
            VectorDocumentKind::RepoReadmeSummary,
        ]
    );
    assert_eq!(docs[0].source_text, "Analysis summary");
    assert_eq!(docs[1].source_text, "README summary");
}

#[tokio::test]
async fn vector_documents_are_scoped_by_embedding_provider_and_model() {
    let db = Db::in_memory().await.unwrap();
    db.upsert_vector_document(model_doc(
        "repository",
        7,
        VectorDocumentKind::RepoAnalysisSummary,
        "small-doc",
        "Small source text",
        "local-fastembed",
        "intfloat/multilingual-e5-small",
    ))
    .await
    .unwrap();
    db.upsert_vector_document(model_doc(
        "repository",
        7,
        VectorDocumentKind::RepoAnalysisSummary,
        "base-doc",
        "Base source text",
        "local-fastembed",
        "intfloat/multilingual-e5-base",
    ))
    .await
    .unwrap();

    let small = db
        .vector_documents_for_entity_and_model(
            "repository",
            7,
            "local-fastembed",
            "intfloat/multilingual-e5-small",
        )
        .await
        .unwrap();
    let base = db
        .vector_documents_for_entity_and_model(
            "repository",
            7,
            "local-fastembed",
            "intfloat/multilingual-e5-base",
        )
        .await
        .unwrap();

    assert_eq!(small.len(), 1);
    assert_eq!(small[0].vector_doc_id, "small-doc");
    assert_eq!(small[0].source_text, "Small source text");
    assert_eq!(base.len(), 1);
    assert_eq!(base[0].vector_doc_id, "base-doc");
    assert_eq!(base[0].source_text, "Base source text");
}

#[tokio::test]
async fn vector_index_state_tracks_rebuild_progress() {
    let db = Db::in_memory().await.unwrap();
    db.upsert_vector_index_state(VectorIndexStateInput {
        embedding_provider: "local-fastembed".to_string(),
        embedding_model: "intfloat/multilingual-e5-base".to_string(),
        status: VectorIndexStatus::Rebuilding,
        total_repositories: 10,
        indexed_repositories: 2,
        last_error: None,
    })
    .await
    .unwrap();

    let state = db
        .vector_index_state("local-fastembed", "intfloat/multilingual-e5-base")
        .await
        .unwrap()
        .unwrap();

    assert_eq!(
        state,
        VectorIndexStatusRow {
            embedding_provider: "local-fastembed".to_string(),
            embedding_model: "intfloat/multilingual-e5-base".to_string(),
            status: VectorIndexStatus::Rebuilding,
            total_repositories: 10,
            indexed_repositories: 2,
            last_error: None,
        }
    );
}

#[tokio::test]
async fn embedding_index_job_round_trips_progress() {
    let db = Db::in_memory().await.unwrap();

    db.upsert_embedding_index_job(EmbeddingIndexJobInput {
        id: "local-fastembed:intfloat__multilingual-e5-base".to_string(),
        embedding_provider: "local-fastembed".to_string(),
        embedding_model: "intfloat/multilingual-e5-base".to_string(),
        embedding_dim: Some(768),
        status: EmbeddingIndexJobStatus::Running,
        total_count: 10,
        completed_count: 3,
        failed_count: 1,
        error_message: None,
    })
    .await
    .unwrap();

    let job = db
        .embedding_index_job("local-fastembed:intfloat__multilingual-e5-base")
        .await
        .unwrap()
        .unwrap();

    assert_eq!(
        job,
        EmbeddingIndexJobRow {
            id: "local-fastembed:intfloat__multilingual-e5-base".to_string(),
            embedding_provider: "local-fastembed".to_string(),
            embedding_model: "intfloat/multilingual-e5-base".to_string(),
            embedding_dim: Some(768),
            status: EmbeddingIndexJobStatus::Running,
            total_count: 10,
            completed_count: 3,
            failed_count: 1,
            error_message: None,
        }
    );
}

#[tokio::test]
async fn unified_embedding_index_job_creates_items_for_repositories() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token").await.unwrap();
    let first_repo = db
        .upsert_repository(sample_repository_input(account_id, 201, true))
        .await
        .unwrap();
    db.upsert_repo_analysis(first_repo, &sample_output("First indexed repo"))
        .await
        .unwrap();
    let second_repo = db
        .upsert_repository(sample_repository_input(account_id, 202, true))
        .await
        .unwrap();
    db.upsert_repo_analysis(second_repo, &sample_output("Second indexed repo"))
        .await
        .unwrap();
    let sink = Arc::new(RecordingJobSink::default());

    let completed = start_or_resume_unified_embedding_index_job(
        &db,
        account_id,
        "local-fastembed",
        "intfloat/multilingual-e5-base",
        Some(768),
        Some(sink.clone() as Arc<dyn JobEventSink>),
    )
    .await
    .unwrap();

    assert!(!completed);
    let job_id = "embedding-index:1:local-fastembed:intfloat__multilingual-e5-base";
    let job = db.job_by_id(job_id).await.unwrap().unwrap();
    assert_eq!(job.kind, JobKind::EmbeddingIndex);
    assert_eq!(job.status, JobStatus::Running);
    assert_eq!(job.total_count, 2);

    let items = db.job_items_for_job(job_id).await.unwrap();
    assert_eq!(items.len(), 2);
    assert!(items
        .iter()
        .all(|item| item.kind == JobKind::EmbeddingIndex));
    assert!(items.iter().all(|item| item.status == JobStatus::Pending));
    assert!(items
        .iter()
        .any(|item| item.target_id == first_repo.to_string()));
    assert!(items
        .iter()
        .any(|item| item.target_id == second_repo.to_string()));
    let events = sink.events();
    assert!(events.iter().any(|event| {
        event.kind == JobKind::EmbeddingIndex.as_str()
            && event.stage == JobStage::EmbeddingPreparing.as_str()
            && event.total == Some(2)
            && event.embedding_model.as_deref() == Some("intfloat/multilingual-e5-base")
    }));

    start_or_resume_unified_embedding_index_job(
        &db,
        account_id,
        "local-fastembed",
        "intfloat/multilingual-e5-base",
        Some(768),
        None,
    )
    .await
    .unwrap();

    let items = db.job_items_for_job(job_id).await.unwrap();
    assert_eq!(items.len(), 2);
}

#[tokio::test]
async fn run_next_unified_embedding_index_item_indexes_repository_and_completes_job() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token").await.unwrap();
    let repository_id = db
        .upsert_repository(sample_repository_input(account_id, 301, true))
        .await
        .unwrap();
    db.upsert_repo_analysis(repository_id, &sample_output("Unified job item"))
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
    start_or_resume_unified_embedding_index_job(
        &db,
        account_id,
        "local-fastembed",
        "intfloat/multilingual-e5-base",
        Some(768),
        None,
    )
    .await
    .unwrap();
    let vector_store = FakeVectorStore::default();
    let sink = Arc::new(RecordingJobSink::default());

    let processed = run_next_unified_embedding_index_item(
        &db,
        &vector_store,
        account_id,
        "local-fastembed",
        "intfloat/multilingual-e5-base",
        Some(sink.clone() as Arc<dyn JobEventSink>),
    )
    .await
    .unwrap();

    assert!(processed);
    assert_eq!(vector_store.upserts.lock().unwrap().len(), 1);
    let job_id = "embedding-index:1:local-fastembed:intfloat__multilingual-e5-base";
    let job = db.job_by_id(job_id).await.unwrap().unwrap();
    assert_eq!(job.status, JobStatus::Succeeded);
    assert_eq!(job.current_count, 1);
    assert_eq!(job.total_count, 1);
    let items = db.job_items_for_job(job_id).await.unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].status, JobStatus::Succeeded);
    let state = db
        .vector_index_state("local-fastembed", "intfloat/multilingual-e5-base")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(state.status, VectorIndexStatus::Ready);
    assert_eq!(state.indexed_repositories, 1);
    let events = sink.events();
    assert!(events.iter().any(|event| {
        event.status == JobStatus::Running.as_str()
            && event.stage == JobStage::EmbeddingGenerating.as_str()
            && event.target_id.as_deref() == Some(&repository_id.to_string())
    }));
    assert!(events.iter().any(|event| {
        event.status == JobStatus::Succeeded.as_str()
            && event.stage == JobStage::EmbeddingReady.as_str()
            && event.current == Some(1)
            && event.total == Some(1)
    }));
}

#[tokio::test]
async fn run_next_unified_embedding_index_item_marks_failures() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token").await.unwrap();
    let repository_id = db
        .upsert_repository(sample_repository_input(account_id, 302, true))
        .await
        .unwrap();
    db.upsert_repo_analysis(repository_id, &sample_output("Unified failed item"))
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
    start_or_resume_unified_embedding_index_job(
        &db,
        account_id,
        "local-fastembed",
        "intfloat/multilingual-e5-base",
        Some(768),
        None,
    )
    .await
    .unwrap();
    let vector_store = FakeVectorStore {
        fail_upsert: true,
        ..Default::default()
    };
    let sink = Arc::new(RecordingJobSink::default());

    let error = run_next_unified_embedding_index_item(
        &db,
        &vector_store,
        account_id,
        "local-fastembed",
        "intfloat/multilingual-e5-base",
        Some(sink.clone() as Arc<dyn JobEventSink>),
    )
    .await
    .unwrap_err();

    assert!(error.to_string().contains("vector write failed"));
    let job_id = "embedding-index:1:local-fastembed:intfloat__multilingual-e5-base";
    let job = db.job_by_id(job_id).await.unwrap().unwrap();
    assert_eq!(job.status, JobStatus::Failed);
    assert_eq!(job.failed_count, 1);
    assert!(job
        .error_message
        .as_deref()
        .unwrap_or("")
        .contains("vector write failed"));
    let items = db.job_items_for_job(job_id).await.unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].status, JobStatus::Failed);
    let state = db
        .vector_index_state("local-fastembed", "intfloat/multilingual-e5-base")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(state.status, VectorIndexStatus::Failed);
    assert!(state
        .last_error
        .as_deref()
        .unwrap_or("")
        .contains("vector write failed"));
    let events = sink.events();
    assert!(events.iter().any(|event| {
        event.status == JobStatus::Failed.as_str()
            && event.stage == JobStage::EmbeddingWritingIndex.as_str()
            && event
                .error
                .as_deref()
                .is_some_and(|error| error.contains("vector write failed"))
    }));
}

#[tokio::test]
async fn embedding_readiness_blocks_search_when_unified_job_is_still_running() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token").await.unwrap();
    let repo_id = db
        .upsert_repository(sample_repository_input(account_id, 401, true))
        .await
        .unwrap();
    db.upsert_repo_analysis(repo_id, &sample_output("Ready in facts but job running"))
        .await
        .unwrap();
    db.upsert_repo_embedding_status(RepoEmbeddingStatusInput {
        repo_id,
        embedding_provider: "local-fastembed".to_string(),
        embedding_model: "intfloat/multilingual-e5-base".to_string(),
        embedding_dim: Some(768),
        embedding_text_hash: "current-hash".to_string(),
        status: RepoEmbeddingStatusKind::Embedded,
        error_message: None,
    })
    .await
    .unwrap();
    db.upsert_vector_index_state(VectorIndexStateInput {
        embedding_provider: "local-fastembed".to_string(),
        embedding_model: "intfloat/multilingual-e5-base".to_string(),
        status: VectorIndexStatus::Ready,
        total_repositories: 1,
        indexed_repositories: 1,
        last_error: None,
    })
    .await
    .unwrap();
    let job_id = "embedding-index:1:local-fastembed:intfloat__multilingual-e5-base";
    db.upsert_job(JobInput {
        id: job_id.to_string(),
        account_id: Some(account_id),
        kind: JobKind::EmbeddingIndex,
        status: JobStatus::Running,
        stage: JobStage::EmbeddingGenerating.as_str().to_string(),
        title: "Vector index".to_string(),
        message: Some("Building vector index for intfloat/multilingual-e5-base".to_string()),
        current_count: 0,
        total_count: 1,
        failed_count: 0,
        payload_json: json!({
            "embedding_provider": "local-fastembed",
            "embedding_model": "intfloat/multilingual-e5-base"
        }),
        result_json: None,
        error_message: None,
    })
    .await
    .unwrap();
    db.upsert_job_item(JobItemInput {
        id: format!("{job_id}:repo:{repo_id}"),
        job_id: job_id.to_string(),
        account_id: Some(account_id),
        kind: JobKind::EmbeddingIndex,
        target_type: "repository".to_string(),
        target_id: repo_id.to_string(),
        target_label: Some("owner/repo-401".to_string()),
        status: JobStatus::Running,
        stage: JobStage::EmbeddingGenerating.as_str().to_string(),
        payload_json: json!({
            "repository_id": repo_id,
            "embedding_provider": "local-fastembed",
            "embedding_model": "intfloat/multilingual-e5-base"
        }),
        result_json: None,
        error_message: None,
    })
    .await
    .unwrap();
    db.upsert_embedding_index_job(EmbeddingIndexJobInput {
        id: "legacy-completed".to_string(),
        embedding_provider: "local-fastembed".to_string(),
        embedding_model: "intfloat/multilingual-e5-base".to_string(),
        embedding_dim: Some(768),
        status: EmbeddingIndexJobStatus::Completed,
        total_count: 1,
        completed_count: 1,
        failed_count: 0,
        error_message: None,
    })
    .await
    .unwrap();

    let readiness =
        embedding_index_readiness(&db, "local-fastembed", "intfloat/multilingual-e5-base")
            .await
            .unwrap();

    assert!(!readiness.job_completed);
    assert!(readiness.has_pending_or_running_tasks);
    assert!(!readiness.is_strictly_ready());
}

#[tokio::test]
async fn embedding_readiness_accepts_completed_unified_job_without_legacy_job_row() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token").await.unwrap();
    let repo_id = db
        .upsert_repository(sample_repository_input(account_id, 402, true))
        .await
        .unwrap();
    db.upsert_repo_analysis(repo_id, &sample_output("Unified completed"))
        .await
        .unwrap();
    db.upsert_repo_embedding_status(RepoEmbeddingStatusInput {
        repo_id,
        embedding_provider: "local-fastembed".to_string(),
        embedding_model: "intfloat/multilingual-e5-base".to_string(),
        embedding_dim: Some(768),
        embedding_text_hash: "current-hash".to_string(),
        status: RepoEmbeddingStatusKind::Embedded,
        error_message: None,
    })
    .await
    .unwrap();
    db.upsert_vector_index_state(VectorIndexStateInput {
        embedding_provider: "local-fastembed".to_string(),
        embedding_model: "intfloat/multilingual-e5-base".to_string(),
        status: VectorIndexStatus::Ready,
        total_repositories: 1,
        indexed_repositories: 1,
        last_error: None,
    })
    .await
    .unwrap();
    let job_id = "embedding-index:1:local-fastembed:intfloat__multilingual-e5-base";
    db.upsert_job(JobInput {
        id: job_id.to_string(),
        account_id: Some(account_id),
        kind: JobKind::EmbeddingIndex,
        status: JobStatus::Succeeded,
        stage: JobStage::EmbeddingReady.as_str().to_string(),
        title: "Vector index".to_string(),
        message: Some("Vector index is ready.".to_string()),
        current_count: 1,
        total_count: 1,
        failed_count: 0,
        payload_json: json!({
            "embedding_provider": "local-fastembed",
            "embedding_model": "intfloat/multilingual-e5-base"
        }),
        result_json: None,
        error_message: None,
    })
    .await
    .unwrap();
    db.upsert_job_item(JobItemInput {
        id: format!("{job_id}:repo:{repo_id}"),
        job_id: job_id.to_string(),
        account_id: Some(account_id),
        kind: JobKind::EmbeddingIndex,
        target_type: "repository".to_string(),
        target_id: repo_id.to_string(),
        target_label: Some("owner/repo-402".to_string()),
        status: JobStatus::Succeeded,
        stage: JobStage::EmbeddingReady.as_str().to_string(),
        payload_json: json!({
            "repository_id": repo_id,
            "embedding_provider": "local-fastembed",
            "embedding_model": "intfloat/multilingual-e5-base"
        }),
        result_json: None,
        error_message: None,
    })
    .await
    .unwrap();

    let readiness =
        embedding_index_readiness(&db, "local-fastembed", "intfloat/multilingual-e5-base")
            .await
            .unwrap();

    assert!(readiness.job_completed);
    assert!(!readiness.has_pending_or_running_tasks);
    assert!(readiness.is_strictly_ready());
}

#[tokio::test]
async fn resumable_embedding_index_jobs_only_returns_pending_and_running_jobs() {
    let db = Db::in_memory().await.unwrap();

    for (id, status) in [
        ("pending-job", EmbeddingIndexJobStatus::Pending),
        ("running-job", EmbeddingIndexJobStatus::Running),
        ("completed-job", EmbeddingIndexJobStatus::Completed),
        ("failed-job", EmbeddingIndexJobStatus::Failed),
    ] {
        db.upsert_embedding_index_job(EmbeddingIndexJobInput {
            id: id.to_string(),
            embedding_provider: "local-fastembed".to_string(),
            embedding_model: id.to_string(),
            embedding_dim: Some(384),
            status,
            total_count: 10,
            completed_count: 0,
            failed_count: 0,
            error_message: None,
        })
        .await
        .unwrap();
    }

    let jobs = db.resumable_embedding_index_jobs().await.unwrap();
    let ids = jobs.into_iter().map(|job| job.id).collect::<Vec<_>>();

    assert_eq!(
        ids,
        vec!["pending-job".to_string(), "running-job".to_string()]
    );
}

#[tokio::test]
async fn repo_embedding_status_tracks_hash_per_model() {
    let db = Db::in_memory().await.unwrap();

    db.upsert_repo_embedding_status(RepoEmbeddingStatusInput {
        repo_id: 7,
        embedding_provider: "local-fastembed".to_string(),
        embedding_model: "intfloat/multilingual-e5-base".to_string(),
        embedding_dim: Some(768),
        embedding_text_hash: "hash-v1".to_string(),
        status: RepoEmbeddingStatusKind::Embedded,
        error_message: None,
    })
    .await
    .unwrap();

    let status = db
        .repo_embedding_status(7, "local-fastembed", "intfloat/multilingual-e5-base")
        .await
        .unwrap()
        .unwrap();

    assert_eq!(status.embedding_text_hash, "hash-v1");
    assert_eq!(status.status, RepoEmbeddingStatusKind::Embedded);
}

#[tokio::test]
async fn repo_ids_requiring_embedding_includes_incomplete_statuses_and_excludes_embedded() {
    let db = Db::in_memory().await.unwrap();
    let missing_id = seed_analyzed_repository(&db, 101, true).await;
    let pending_id = seed_analyzed_repository(&db, 102, true).await;
    let failed_id = seed_analyzed_repository(&db, 103, true).await;
    let stale_id = seed_analyzed_repository(&db, 104, true).await;
    let embedded_id = seed_analyzed_repository(&db, 105, true).await;

    for (repo_id, status, hash) in [
        (pending_id, RepoEmbeddingStatusKind::Pending, "pending-hash"),
        (failed_id, RepoEmbeddingStatusKind::Failed, "failed-hash"),
        (stale_id, RepoEmbeddingStatusKind::Stale, "stale-hash"),
        (
            embedded_id,
            RepoEmbeddingStatusKind::Embedded,
            "embedded-hash",
        ),
    ] {
        db.upsert_repo_embedding_status(RepoEmbeddingStatusInput {
            repo_id,
            embedding_provider: "local-fastembed".to_string(),
            embedding_model: "intfloat/multilingual-e5-base".to_string(),
            embedding_dim: Some(768),
            embedding_text_hash: hash.to_string(),
            status,
            error_message: None,
        })
        .await
        .unwrap();
    }

    let repo_ids = db
        .repo_ids_requiring_embedding("local-fastembed", "intfloat/multilingual-e5-base")
        .await
        .unwrap();

    assert_eq!(repo_ids, vec![missing_id, pending_id, failed_id, stale_id]);
}

#[tokio::test]
async fn repo_ids_requiring_embedding_excludes_unstarred_analyzed_repos() {
    let db = Db::in_memory().await.unwrap();
    let starred_id = seed_analyzed_repository(&db, 201, true).await;
    let unstarred_id = seed_analyzed_repository(&db, 202, false).await;

    let repo_ids = db
        .repo_ids_requiring_embedding("local-fastembed", "intfloat/multilingual-e5-base")
        .await
        .unwrap();

    assert_eq!(repo_ids, vec![starred_id]);
    assert!(!repo_ids.contains(&unstarred_id));
}

#[tokio::test]
async fn pending_repository_vector_index_task_matches_repo_provider_and_model() {
    let db = Db::in_memory().await.unwrap();
    db.enqueue_task(NewTask {
        kind: TaskKind::BuildRepoVectorIndex,
        payload: json!({
            "repository_id": 7,
            "embedding_provider": "local-fastembed",
            "embedding_model": "intfloat/multilingual-e5-base"
        }),
    })
    .await
    .unwrap();
    db.enqueue_task(NewTask {
        kind: TaskKind::BuildRepoVectorIndex,
        payload: json!({
            "repository_id": 8,
            "embedding_provider": "other-provider",
            "embedding_model": "other-model"
        }),
    })
    .await
    .unwrap();
    let succeeded_id = db
        .enqueue_task(NewTask {
            kind: TaskKind::BuildRepoVectorIndex,
            payload: json!({
                "repository_id": 9,
                "embedding_provider": "local-fastembed",
                "embedding_model": "intfloat/multilingual-e5-base"
            }),
        })
        .await
        .unwrap();
    sqlx::query("UPDATE tasks SET status = 'succeeded' WHERE id = ?1")
        .bind(succeeded_id)
        .execute(db.pool())
        .await
        .unwrap();

    assert!(db
        .has_pending_repository_vector_index_task_for_model(
            7,
            "local-fastembed",
            "intfloat/multilingual-e5-base"
        )
        .await
        .unwrap());
    assert!(!db
        .has_pending_repository_vector_index_task_for_model(
            8,
            "local-fastembed",
            "intfloat/multilingual-e5-base"
        )
        .await
        .unwrap());
    assert!(!db
        .has_pending_repository_vector_index_task_for_model(
            7,
            "other-provider",
            "intfloat/multilingual-e5-base"
        )
        .await
        .unwrap());
    assert!(!db
        .has_pending_repository_vector_index_task_for_model(7, "local-fastembed", "other-model")
        .await
        .unwrap());
    assert!(!db
        .has_pending_repository_vector_index_task_for_model(
            9,
            "local-fastembed",
            "intfloat/multilingual-e5-base"
        )
        .await
        .unwrap());
}

#[tokio::test]
async fn embedding_index_job_for_model_returns_pending_job_with_null_started_at() {
    let db = Db::in_memory().await.unwrap();
    db.upsert_embedding_index_job(EmbeddingIndexJobInput {
        id: "z-old-completed".to_string(),
        embedding_provider: "local-fastembed".to_string(),
        embedding_model: "intfloat/multilingual-e5-base".to_string(),
        embedding_dim: Some(768),
        status: EmbeddingIndexJobStatus::Completed,
        total_count: 10,
        completed_count: 10,
        failed_count: 0,
        error_message: None,
    })
    .await
    .unwrap();
    db.upsert_embedding_index_job(EmbeddingIndexJobInput {
        id: "a-current-pending".to_string(),
        embedding_provider: "local-fastembed".to_string(),
        embedding_model: "intfloat/multilingual-e5-base".to_string(),
        embedding_dim: Some(768),
        status: EmbeddingIndexJobStatus::Pending,
        total_count: 10,
        completed_count: 0,
        failed_count: 0,
        error_message: None,
    })
    .await
    .unwrap();

    let job = db
        .embedding_index_job_for_model("local-fastembed", "intfloat/multilingual-e5-base")
        .await
        .unwrap()
        .unwrap();

    assert_eq!(job.id, "a-current-pending");
    assert_eq!(job.status, EmbeddingIndexJobStatus::Pending);
}
