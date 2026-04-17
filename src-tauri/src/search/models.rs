use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VectorDocumentKind {
    RepoAnalysisSummary,
    RepoReadmeSummary,
    CollectionSummary,
}

#[derive(Debug, Clone)]
pub struct VectorDocumentInput {
    pub entity_type: String,
    pub entity_id: i64,
    pub document_kind: VectorDocumentKind,
    pub vector_doc_id: String,
    pub source_text: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VectorDocumentRow {
    pub entity_type: String,
    pub entity_id: i64,
    pub document_kind: VectorDocumentKind,
    pub vector_doc_id: String,
    pub source_text: String,
}
