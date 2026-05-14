use crate::storage::search::{VectorIndexStatus, VectorIndexStatusRow};

use super::{EmbeddingSearchPayload, VectorIndexPayload};

impl VectorIndexPayload {
    pub(super) fn missing(
        embedding_provider: Option<String>,
        embedding_model: Option<String>,
    ) -> Self {
        Self {
            status: VectorIndexStatus::Missing.as_str().to_string(),
            embedding_provider,
            embedding_model,
            indexed_repositories: 0,
            total_repositories: 0,
            last_error: None,
        }
    }
}

impl EmbeddingSearchPayload {
    pub(super) fn empty() -> Self {
        Self {
            desired_provider: None,
            desired_model: None,
            active_provider: None,
            active_model: None,
            desired_index: VectorIndexPayload::missing(None, None),
            active_index: VectorIndexPayload::missing(None, None),
            active_search_available: false,
            search_provider: None,
            search_model: None,
            search_unavailable_reason: Some("no_active_embedding_model".to_string()),
            pending_promotion: false,
        }
    }
}

impl From<VectorIndexStatusRow> for VectorIndexPayload {
    fn from(row: VectorIndexStatusRow) -> Self {
        Self {
            status: row.status.as_str().to_string(),
            embedding_provider: Some(row.embedding_provider),
            embedding_model: Some(row.embedding_model),
            indexed_repositories: row.indexed_repositories,
            total_repositories: row.total_repositories,
            last_error: row.last_error,
        }
    }
}
