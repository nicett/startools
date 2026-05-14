use crate::{
    error::AppResult,
    storage::{
        search::{VectorIndexStatus, VectorIndexStatusRow},
        Db,
    },
};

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

pub(super) async fn vector_index_payload_for_settings(
    account_db: Option<&Db>,
    embedding_provider: Option<&str>,
    embedding_model: Option<&str>,
) -> AppResult<VectorIndexPayload> {
    let provider = embedding_provider.map(str::to_string);
    let model = embedding_model.map(str::to_string);
    let (Some(db), Some(provider_ref), Some(model_ref)) =
        (account_db, embedding_provider, embedding_model)
    else {
        return Ok(VectorIndexPayload::missing(provider, model));
    };

    match db
        .embedding_index_job_for_model(provider_ref, model_ref)
        .await?
    {
        Some(job) => {
            let (indexed_repositories, total_repositories) = if job.status.as_str() == "completed" {
                let counts = db
                    .embedding_dependency_counts(provider_ref, model_ref)
                    .await?;
                if counts.starred_total > 0 || counts.embedded_count > 0 {
                    (counts.embedded_count, counts.starred_total)
                } else {
                    (job.completed_count, job.total_count)
                }
            } else {
                (job.completed_count, job.total_count)
            };

            Ok(VectorIndexPayload {
                status: job.status.as_str().to_string(),
                embedding_provider: Some(job.embedding_provider),
                embedding_model: Some(job.embedding_model),
                indexed_repositories,
                total_repositories,
                last_error: job.error_message,
            })
        }
        None => Ok(VectorIndexPayload::missing(provider, model)),
    }
}
