use std::sync::Arc;

use crate::{
    activity_events::now_ts,
    error::AppResult,
    job_events::{JobEventPayload, JobEventSink, NoopJobEventSink},
    search::{repository_indexer::build_repository_vector_index_for_model, VectorStore},
    storage::{
        search::{
            EmbeddingIndexJobInput, EmbeddingIndexJobStatus, VectorIndexStateInput,
            VectorIndexStatus,
        },
        Db, JobInput, JobItemInput, JobItemUpdateInput, JobKind, JobStage, JobStatus,
        JobUpdateInput,
    },
};

pub fn embedding_index_job_id(provider: &str, model: &str) -> String {
    format!(
        "embedding-index-{}-{}",
        sanitized_job_id_part(provider),
        sanitized_job_id_part(model)
    )
}

pub fn unified_embedding_index_job_id(account_id: i64, provider: &str, model: &str) -> String {
    format!(
        "embedding-index:{account_id}:{}:{}",
        provider.trim().replace('/', "__").replace('\\', "__"),
        model.trim().replace('/', "__").replace('\\', "__")
    )
}

fn unified_embedding_index_item_id(job_id: &str, repo_id: i64) -> String {
    format!("{job_id}:repo:{repo_id}")
}

pub async fn run_next_unified_embedding_index_item<V: VectorStore + ?Sized>(
    db: &Db,
    vector_store: &V,
    account_id: i64,
    provider: &str,
    model: &str,
    event_sink: Option<Arc<dyn JobEventSink>>,
) -> AppResult<bool> {
    let event_sink: Arc<dyn JobEventSink> =
        event_sink.unwrap_or_else(|| Arc::new(NoopJobEventSink));
    let job_id = unified_embedding_index_job_id(account_id, provider, model);
    let Some(item) = db.claim_next_job_item(&job_id).await? else {
        refresh_unified_embedding_index_job_counts(db, &job_id, model, None).await?;
        return Ok(false);
    };
    let item_id = item.id.clone();
    let target_id = item.target_id.clone();
    let target_label = item.target_label.clone();

    db.update_job(JobUpdateInput {
        id: job_id.clone(),
        status: JobStatus::Running,
        stage: JobStage::EmbeddingGenerating.as_str().to_string(),
        message: item
            .target_label
            .as_ref()
            .map(|label| format!("Generating embedding for {label}"))
            .or_else(|| {
                Some(format!(
                    "Generating embedding for repository {}",
                    item.target_id
                ))
            }),
        current_count: None,
        total_count: None,
        failed_count: None,
        result_json: None,
        error_message: None,
    })
    .await?;
    emit_embedding_index_job_event(
        event_sink.as_ref(),
        db,
        &job_id,
        provider,
        model,
        Some(("repository", target_id.as_str(), target_label.as_deref())),
        None,
    )
    .await?;

    let repo_id = item.target_id.parse::<i64>().map_err(|err| {
        crate::error::AppError::Storage(format!(
            "parse embedding job item target id '{}': {err}",
            item.target_id
        ))
    })?;
    let result =
        build_repository_vector_index_for_model(db, vector_store, repo_id, provider, model, false)
            .await;

    match result {
        Ok(()) => {
            db.update_job_item(JobItemUpdateInput {
                id: item_id,
                status: JobStatus::Succeeded,
                stage: JobStage::EmbeddingReady.as_str().to_string(),
                result_json: Some(serde_json::json!({ "repository_id": repo_id })),
                error_message: None,
            })
            .await?;
            db.increment_vector_index_progress(provider, model).await?;
            db.increment_embedding_index_job_completed(provider, model)
                .await?;
            if db
                .repo_ids_requiring_embedding(provider, model)
                .await?
                .is_empty()
            {
                let counts = db.job_item_counts(&job_id).await?;
                if counts.pending_count == 0
                    && counts.running_count == 0
                    && counts.failed_count == 0
                {
                    db.mark_vector_index_ready(provider, model).await?;
                    db.mark_embedding_index_job_completed(provider, model)
                        .await?;
                }
            }
            refresh_unified_embedding_index_job_counts(db, &job_id, model, None).await?;
            emit_embedding_index_job_event(
                event_sink.as_ref(),
                db,
                &job_id,
                provider,
                model,
                None,
                None,
            )
            .await?;
            Ok(true)
        }
        Err(error) => {
            let message = error.to_string();
            db.update_job_item(JobItemUpdateInput {
                id: item_id,
                status: JobStatus::Failed,
                stage: JobStage::EmbeddingWritingIndex.as_str().to_string(),
                result_json: None,
                error_message: Some(message.clone()),
            })
            .await?;
            db.mark_vector_index_failed(provider, model, &message)
                .await?;
            db.mark_embedding_index_job_failed(provider, model, &message)
                .await?;
            refresh_unified_embedding_index_job_counts(db, &job_id, model, Some(message)).await?;
            emit_embedding_index_job_event(
                event_sink.as_ref(),
                db,
                &job_id,
                provider,
                model,
                None,
                Some(error.to_string()),
            )
            .await?;
            Err(error)
        }
    }
}

async fn emit_embedding_index_job_event(
    event_sink: &dyn JobEventSink,
    db: &Db,
    job_id: &str,
    provider: &str,
    model: &str,
    target: Option<(&str, &str, Option<&str>)>,
    error: Option<String>,
) -> AppResult<()> {
    let Some(job) = db.job_by_id(job_id).await? else {
        return Ok(());
    };
    let (target_type, target_id, target_label) = target
        .map(|(target_type, target_id, target_label)| {
            (
                Some(target_type.to_string()),
                Some(target_id.to_string()),
                target_label.map(ToString::to_string),
            )
        })
        .unwrap_or((None, None, None));

    event_sink.emit_job_event(JobEventPayload {
        job_id: job.id,
        item_id: None,
        kind: JobKind::EmbeddingIndex.as_str().to_string(),
        status: job.status.as_str().to_string(),
        stage: job.stage,
        title: job.title,
        message: job
            .message
            .unwrap_or_else(|| format!("Building vector index for {model}")),
        current: Some(job.current_count),
        total: Some(job.total_count),
        failed: Some(job.failed_count),
        target_type,
        target_id,
        target_label,
        embedding_provider: Some(provider.to_string()),
        embedding_model: Some(model.to_string()),
        error: error.or(job.error_message),
        updated_at_ts: job.updated_at_ts,
    });

    Ok(())
}

async fn refresh_unified_embedding_index_job_counts(
    db: &Db,
    job_id: &str,
    model: &str,
    error_message: Option<String>,
) -> AppResult<()> {
    let counts = db.job_item_counts(job_id).await?;
    let status =
        if counts.failed_count > 0 && counts.pending_count == 0 && counts.running_count == 0 {
            JobStatus::Failed
        } else if counts.pending_count == 0 && counts.running_count == 0 {
            JobStatus::Succeeded
        } else {
            JobStatus::Running
        };
    let stage = match status {
        JobStatus::Succeeded => JobStage::EmbeddingReady,
        JobStatus::Failed => JobStage::EmbeddingWritingIndex,
        _ => JobStage::EmbeddingGenerating,
    };

    db.update_job(JobUpdateInput {
        id: job_id.to_string(),
        status,
        stage: stage.as_str().to_string(),
        message: Some(format!("Building vector index for {model}")),
        current_count: Some(counts.succeeded_count),
        total_count: Some(counts.total_count),
        failed_count: Some(counts.failed_count),
        result_json: None,
        error_message,
    })
    .await
}

pub async fn start_or_resume_unified_embedding_index_job(
    db: &Db,
    account_id: i64,
    provider: &str,
    model: &str,
    embedding_dim: Option<i64>,
    event_sink: Option<Arc<dyn JobEventSink>>,
) -> AppResult<bool> {
    let event_sink: Arc<dyn JobEventSink> =
        event_sink.unwrap_or_else(|| Arc::new(NoopJobEventSink));
    let job_id = unified_embedding_index_job_id(account_id, provider, model);
    let repo_ids = db.repo_ids_requiring_embedding(provider, model).await?;
    let total_count = repo_ids.len() as i64;
    let status = if repo_ids.is_empty() {
        JobStatus::Succeeded
    } else {
        JobStatus::Running
    };

    db.upsert_vector_index_state(VectorIndexStateInput {
        embedding_provider: provider.to_string(),
        embedding_model: model.to_string(),
        status: if repo_ids.is_empty() {
            VectorIndexStatus::Ready
        } else {
            VectorIndexStatus::Rebuilding
        },
        total_repositories: total_count,
        indexed_repositories: 0,
        last_error: None,
    })
    .await?;
    db.upsert_embedding_index_job(EmbeddingIndexJobInput {
        id: embedding_index_job_id(provider, model),
        embedding_provider: provider.to_string(),
        embedding_model: model.to_string(),
        embedding_dim,
        status: if repo_ids.is_empty() {
            EmbeddingIndexJobStatus::Completed
        } else {
            EmbeddingIndexJobStatus::Running
        },
        total_count,
        completed_count: 0,
        failed_count: 0,
        error_message: None,
    })
    .await?;

    db.upsert_job(JobInput {
        id: job_id.clone(),
        account_id: Some(account_id),
        kind: JobKind::EmbeddingIndex,
        status,
        stage: if repo_ids.is_empty() {
            JobStage::EmbeddingReady.as_str().to_string()
        } else {
            JobStage::EmbeddingPreparing.as_str().to_string()
        },
        title: "Vector index".to_string(),
        message: Some(format!("Preparing vector index for {model}")),
        current_count: 0,
        total_count: repo_ids.len() as i64,
        failed_count: 0,
        payload_json: serde_json::json!({
            "embedding_provider": provider,
            "embedding_model": model,
            "embedding_dim": embedding_dim,
        }),
        result_json: None,
        error_message: None,
    })
    .await?;

    let existing_targets = db
        .job_items_for_job(&job_id)
        .await?
        .into_iter()
        .map(|item| item.target_id)
        .collect::<std::collections::HashSet<_>>();

    for repo_id in repo_ids {
        let target_id = repo_id.to_string();
        if existing_targets.contains(&target_id) {
            continue;
        }
        let target_label = db
            .get_repository(repo_id)
            .await?
            .map(|repository| repository.full_name);
        db.upsert_job_item(JobItemInput {
            id: unified_embedding_index_item_id(&job_id, repo_id),
            job_id: job_id.clone(),
            account_id: Some(account_id),
            kind: JobKind::EmbeddingIndex,
            target_type: "repository".to_string(),
            target_id,
            target_label,
            status: JobStatus::Pending,
            stage: JobStage::EmbeddingPreparing.as_str().to_string(),
            payload_json: serde_json::json!({
                "repository_id": repo_id,
                "embedding_provider": provider,
                "embedding_model": model,
                "embedding_dim": embedding_dim,
            }),
            result_json: None,
            error_message: None,
        })
        .await?;
    }

    let counts = db.job_item_counts(&job_id).await?;
    let is_completed = counts.total_count == 0
        || (counts.pending_count == 0 && counts.running_count == 0 && counts.failed_count == 0);
    let status = if is_completed {
        JobStatus::Succeeded
    } else {
        JobStatus::Running
    };
    let stage = if is_completed {
        JobStage::EmbeddingReady
    } else {
        JobStage::EmbeddingPreparing
    };
    db.update_job(JobUpdateInput {
        id: job_id.clone(),
        status,
        stage: stage.as_str().to_string(),
        message: Some(format!("Preparing vector index for {model}")),
        current_count: Some(counts.succeeded_count),
        total_count: Some(counts.total_count),
        failed_count: Some(counts.failed_count),
        result_json: None,
        error_message: None,
    })
    .await?;

    event_sink.emit_job_event(JobEventPayload {
        job_id,
        item_id: None,
        kind: JobKind::EmbeddingIndex.as_str().to_string(),
        status: status.as_str().to_string(),
        stage: stage.as_str().to_string(),
        title: "Vector index".to_string(),
        message: format!("Preparing vector index for {model}"),
        current: Some(counts.succeeded_count),
        total: Some(counts.total_count),
        failed: Some(counts.failed_count),
        target_type: None,
        target_id: None,
        target_label: None,
        embedding_provider: Some(provider.to_string()),
        embedding_model: Some(model.to_string()),
        error: None,
        updated_at_ts: now_ts(),
    });

    Ok(is_completed)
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
