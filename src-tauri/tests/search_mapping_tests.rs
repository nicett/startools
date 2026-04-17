use startools_lib::search::{VectorDocumentInput, VectorDocumentKind};
use startools_lib::storage::Db;

#[tokio::test]
async fn vector_document_mapping_round_trips() {
    let db = Db::in_memory().await.unwrap();
    db.upsert_vector_document(VectorDocumentInput {
        entity_type: "repository".to_string(),
        entity_id: 7,
        document_kind: VectorDocumentKind::RepoAnalysisSummary,
        vector_doc_id: "repo-analysis-7".to_string(),
        source_text: "Rust desktop application framework".to_string(),
    })
    .await
    .unwrap();

    let docs = db
        .vector_documents_for_entity("repository", 7)
        .await
        .unwrap();
    assert_eq!(docs.len(), 1);
    assert_eq!(docs[0].vector_doc_id, "repo-analysis-7");
}
