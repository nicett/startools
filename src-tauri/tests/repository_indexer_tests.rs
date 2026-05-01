use async_trait::async_trait;
use startools_lib::ai::RepoAnalysisOutput;
use startools_lib::error::{AppError, AppResult};
use startools_lib::search::repository_indexer::{
    build_repository_vector_index, build_repository_vector_index_for_model,
    repository_embedding_text_hash, repository_scope_from_vector_doc_id,
    repository_vector_doc_id_for_model, repository_vector_source_text,
};
use startools_lib::search::{
    VectorDocumentInput, VectorDocumentKind, VectorSearchHit, VectorStore, VectorUpsert,
};
use startools_lib::storage::search::{RepoEmbeddingStatusInput, RepoEmbeddingStatusKind};
use startools_lib::storage::{Db, RepositoryInput};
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

async fn seeded_db_with_analysis() -> (Db, i64) {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token").await.unwrap();
    let repository_id = db
        .upsert_repository(sample_repository_input(account_id, 42))
        .await
        .unwrap();
    db.upsert_repo_analysis(repository_id, &sample_output("Desktop app framework", 92))
        .await
        .unwrap();
    (db, repository_id)
}

#[tokio::test]
async fn build_repository_vector_index_upserts_vector_document_metadata_once() {
    let (db, repository_id) = seeded_db_with_analysis().await;
    let vector_store = FakeVectorStore::default();

    build_repository_vector_index(&db, &vector_store, repository_id)
        .await
        .unwrap();
    build_repository_vector_index(&db, &vector_store, repository_id)
        .await
        .unwrap();

    let docs = db
        .vector_documents_for_entity("repository", repository_id)
        .await
        .unwrap();
    assert_eq!(docs.len(), 1);
    assert_eq!(vector_store.upserts.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn build_repository_vector_index_uses_account_prefixed_vector_doc_id() {
    let (db, repository_id) = seeded_db_with_analysis().await;
    let vector_store = FakeVectorStore::default();

    build_repository_vector_index(&db, &vector_store, repository_id)
        .await
        .unwrap();

    let upsert = vector_store.upserts.lock().unwrap()[0].clone();
    assert_eq!(
        upsert.vector_doc_id,
        "account:1:repository:1:repo_analysis_summary"
    );
}

#[tokio::test]
async fn repository_vector_index_upserts_when_model_changes() {
    let (db, repository_id) = seeded_db_with_analysis().await;
    let repository = db.get_repository(repository_id).await.unwrap().unwrap();
    let analysis = db.get_repo_analysis(repository_id).await.unwrap().unwrap();
    let source_text = startools_lib::search::repository_indexer::repository_vector_source_text(
        &repository,
        &analysis.summary,
    );

    db.upsert_vector_document(VectorDocumentInput {
        entity_type: "repository".to_string(),
        entity_id: repository_id,
        document_kind: VectorDocumentKind::RepoAnalysisSummary,
        vector_doc_id: repository_vector_doc_id_for_model(
            repository.account_id,
            repository_id,
            "local-fastembed",
            "intfloat/multilingual-e5-small",
        ),
        source_text,
        embedding_provider: "local-fastembed".to_string(),
        embedding_model: "intfloat/multilingual-e5-small".to_string(),
    })
    .await
    .unwrap();
    let vector_store = FakeVectorStore::default();

    build_repository_vector_index_for_model(
        &db,
        &vector_store,
        repository_id,
        "local-fastembed",
        "intfloat/multilingual-e5-base",
        false,
    )
    .await
    .unwrap();

    assert_eq!(vector_store.upserts.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn repository_vector_index_skips_when_embedding_hash_is_current_for_model() {
    let (db, repository_id) = seeded_db_with_analysis().await;
    let repository = db.get_repository(repository_id).await.unwrap().unwrap();
    let analysis = db.get_repo_analysis(repository_id).await.unwrap().unwrap();
    let source_text = repository_vector_source_text(&repository, &analysis.summary);
    let hash = repository_embedding_text_hash(&source_text);
    db.upsert_repo_embedding_status(RepoEmbeddingStatusInput {
        repo_id: repository_id,
        embedding_provider: "local-fastembed".to_string(),
        embedding_model: "intfloat/multilingual-e5-base".to_string(),
        embedding_dim: Some(768),
        embedding_text_hash: hash,
        status: RepoEmbeddingStatusKind::Embedded,
        error_message: None,
    })
    .await
    .unwrap();
    let vector_store = FakeVectorStore::default();

    startools_lib::search::repository_indexer::build_repository_vector_index_for_model(
        &db,
        &vector_store,
        repository_id,
        "local-fastembed",
        "intfloat/multilingual-e5-base",
        false,
    )
    .await
    .unwrap();

    assert_eq!(vector_store.upserts.lock().unwrap().len(), 0);
}

#[tokio::test]
async fn repository_vector_index_backfills_status_for_current_vector_document() {
    let (db, repository_id) = seeded_db_with_analysis().await;
    let repository = db.get_repository(repository_id).await.unwrap().unwrap();
    let analysis = db.get_repo_analysis(repository_id).await.unwrap().unwrap();
    let source_text = repository_vector_source_text(&repository, &analysis.summary);
    db.upsert_vector_document(VectorDocumentInput {
        entity_type: "repository".to_string(),
        entity_id: repository_id,
        document_kind: VectorDocumentKind::RepoAnalysisSummary,
        vector_doc_id: repository_vector_doc_id_for_model(
            repository.account_id,
            repository_id,
            "local-fastembed",
            "intfloat/multilingual-e5-base",
        ),
        source_text,
        embedding_provider: "local-fastembed".to_string(),
        embedding_model: "intfloat/multilingual-e5-base".to_string(),
    })
    .await
    .unwrap();

    let vector_store = FakeVectorStore::default();

    build_repository_vector_index_for_model(
        &db,
        &vector_store,
        repository_id,
        "local-fastembed",
        "intfloat/multilingual-e5-base",
        false,
    )
    .await
    .unwrap();

    assert_eq!(vector_store.upserts.lock().unwrap().len(), 0);
    let status = db
        .repo_embedding_status(
            repository_id,
            "local-fastembed",
            "intfloat/multilingual-e5-base",
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!(status.status, RepoEmbeddingStatusKind::Embedded);
}

#[test]
fn repository_vector_doc_id_parser_supports_legacy_and_account_scoped_formats() {
    assert_eq!(
        repository_scope_from_vector_doc_id("account:7:repository:42:repo_analysis_summary"),
        Some((Some(7), 42))
    );
    assert_eq!(
        repository_scope_from_vector_doc_id("repository:42:repo_analysis_summary"),
        Some((None, 42))
    );
    assert_eq!(
        repository_scope_from_vector_doc_id(
            "local-fastembed:intfloat__multilingual-e5-base:account:7:repository:42:repo_analysis_summary"
        ),
        Some((Some(7), 42))
    );
}
