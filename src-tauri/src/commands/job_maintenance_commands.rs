use crate::{
    app_state::AppState,
    error::{AppError, AppResult},
    storage::{JobKind, JobStage},
};

use super::{state_access::mounted_account, JobMaintenancePayload, RetryJobItemsInput};

pub async fn clear_failed_jobs_payload_for_state(
    state: &AppState,
) -> AppResult<JobMaintenancePayload> {
    let account = mounted_account(state)
        .ok_or_else(|| AppError::Config("GitHub account is not configured".to_string()))?;
    let job_count = account
        .db
        .cancel_failed_jobs("cleared_failed", "Cleared failed background job")
        .await?;
    Ok(JobMaintenancePayload {
        affected_count: job_count,
    })
}

pub async fn retry_failed_jobs_payload_for_state(
    state: &AppState,
) -> AppResult<JobMaintenancePayload> {
    let account = mounted_account(state)
        .ok_or_else(|| AppError::Config("GitHub account is not configured".to_string()))?;
    let analysis_job_count = account
        .db
        .retry_failed_job_items(
            JobKind::RepositoryAnalysis,
            "analysis_pending",
            "analysis_running_llm",
            "Retrying repository analysis",
        )
        .await?;
    let embedding_job_count = account
        .db
        .retry_failed_job_items(
            JobKind::EmbeddingIndex,
            JobStage::EmbeddingPreparing.as_str(),
            JobStage::EmbeddingGenerating.as_str(),
            "Retrying vector index",
        )
        .await?;
    Ok(JobMaintenancePayload {
        affected_count: analysis_job_count + embedding_job_count,
    })
}

pub async fn retry_job_items_payload_for_state(
    state: &AppState,
    input: RetryJobItemsInput,
) -> AppResult<JobMaintenancePayload> {
    let Some(account) = mounted_account(state) else {
        return Ok(JobMaintenancePayload { affected_count: 0 });
    };
    let affected_count = account
        .db
        .retry_failed_job_items_by_ids(
            Some(account.account_id),
            &[JobKind::RepositoryAnalysis, JobKind::EmbeddingIndex],
            &input.item_ids,
        )
        .await?;
    Ok(JobMaintenancePayload { affected_count })
}
