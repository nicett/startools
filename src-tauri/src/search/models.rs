use serde::{Deserialize, Serialize};
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VectorDocumentKind {
    RepoAnalysisSummary,
    RepoReadmeSummary,
    CollectionSummary,
}

impl VectorDocumentKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::RepoAnalysisSummary => "repo_analysis_summary",
            Self::RepoReadmeSummary => "repo_readme_summary",
            Self::CollectionSummary => "collection_summary",
        }
    }
}

impl FromStr for VectorDocumentKind {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "repo_analysis_summary" => Ok(Self::RepoAnalysisSummary),
            "repo_readme_summary" => Ok(Self::RepoReadmeSummary),
            "collection_summary" => Ok(Self::CollectionSummary),
            other => Err(format!("unknown vector document kind: {other}")),
        }
    }
}

#[derive(Debug, Clone)]
pub struct VectorDocumentInput {
    pub entity_type: String,
    pub entity_id: i64,
    pub document_kind: VectorDocumentKind,
    pub vector_doc_id: String,
    pub source_text: String,
    pub embedding_provider: String,
    pub embedding_model: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VectorDocumentRow {
    pub entity_type: String,
    pub entity_id: i64,
    pub document_kind: VectorDocumentKind,
    pub vector_doc_id: String,
    pub source_text: String,
    pub embedding_provider: String,
    pub embedding_model: String,
}
