use startools_lib::search::{VectorDocumentInput, VectorDocumentKind, VectorDocumentRow};
use startools_lib::storage::search::{
    EmbeddingIndexJobInput, EmbeddingIndexJobRow, EmbeddingIndexJobStatus,
    RepoEmbeddingStatusInput, RepoEmbeddingStatusKind, VectorIndexStateInput, VectorIndexStatus,
    VectorIndexStatusRow,
};
use startools_lib::storage::Db;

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
