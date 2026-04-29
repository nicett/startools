use std::sync::Arc;

use crate::{
    activity_events::{
        embedding_index_job_id as activity_embedding_index_job_id, now_ts, ActivityEventKind,
        ActivityEventPayload, ActivityEventSink, ActivityEventStage, ActivityEventStatus,
        NoopActivityEventSink,
    },
    error::AppResult,
    search::repository_indexer::enqueue_repository_vector_index_for_model,
    storage::{
        search::{EmbeddingIndexJobInput, EmbeddingIndexJobStatus},
        Db,
    },
};

pub fn embedding_index_job_id(provider: &str, model: &str) -> String {
    format!(
        "embedding-index-{}-{}",
        sanitized_job_id_part(provider),
        sanitized_job_id_part(model)
    )
}

pub async fn start_or_resume_embedding_index_job(
    db: &Db,
    provider: &str,
    model: &str,
    embedding_dim: Option<i64>,
    event_sink: Option<Arc<dyn ActivityEventSink>>,
) -> AppResult<bool> {
    let event_sink: Arc<dyn ActivityEventSink> =
        event_sink.unwrap_or_else(|| Arc::new(NoopActivityEventSink));
    let repo_ids = db.repo_ids_requiring_embedding(provider, model).await?;
    let existing = db.embedding_index_job_for_model(provider, model).await?;
    let completed_count = existing
        .as_ref()
        .map(|job| job.completed_count)
        .unwrap_or_default();
    let failed_count = existing
        .as_ref()
        .map(|job| job.failed_count)
        .unwrap_or_default();
    let total_count = existing
        .as_ref()
        .map(|job| job.total_count)
        .unwrap_or_default()
        .max(completed_count + repo_ids.len() as i64);
    let status = if repo_ids.is_empty() {
        EmbeddingIndexJobStatus::Completed
    } else {
        EmbeddingIndexJobStatus::Running
    };
    db.upsert_embedding_index_job(EmbeddingIndexJobInput {
        id: embedding_index_job_id(provider, model),
        embedding_provider: provider.to_string(),
        embedding_model: model.to_string(),
        embedding_dim,
        status,
        total_count,
        completed_count,
        failed_count,
        error_message: None,
    })
    .await?;

    event_sink.emit_activity_event(ActivityEventPayload {
        job_id: activity_embedding_index_job_id(provider, model),
        kind: ActivityEventKind::EmbeddingIndex,
        status: if status == EmbeddingIndexJobStatus::Completed {
            ActivityEventStatus::Completed
        } else {
            ActivityEventStatus::Running
        },
        stage: ActivityEventStage::EmbeddingGenerating,
        title: "Vector index".to_string(),
        message: format!("Preparing vector index for {model}"),
        current: Some(completed_count),
        total: Some(total_count),
        repository_id: None,
        repository_full_name: None,
        embedding_provider: Some(provider.to_string()),
        embedding_model: Some(model.to_string()),
        error: None,
        updated_at_ts: now_ts(),
    });

    for repo_id in repo_ids {
        if db
            .has_pending_repository_vector_index_task_for_model(repo_id, provider, model)
            .await?
        {
            continue;
        }
        enqueue_repository_vector_index_for_model(db, repo_id, provider, model, false).await?;
    }

    if status == EmbeddingIndexJobStatus::Running
        && db
            .repo_ids_requiring_embedding(provider, model)
            .await?
            .is_empty()
        && !db
            .has_pending_or_running_vector_index_tasks(provider, model)
            .await?
    {
        db.mark_embedding_index_job_completed(provider, model)
            .await?;
        return Ok(true);
    }

    Ok(status == EmbeddingIndexJobStatus::Completed)
}

fn sanitized_job_id_part(value: &str) -> String {
    let mut sanitized = String::new();
    let mut previous_was_separator = false;
    for ch in value.trim().chars().flat_map(char::to_lowercase) {
        if ch.is_ascii_alphanumeric() {
            sanitized.push(ch);
            previous_was_separator = false;
        } else if !previous_was_separator {
            sanitized.push('-');
            previous_was_separator = true;
        }
    }

    sanitized.trim_matches('-').to_string()
}
