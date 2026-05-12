use std::collections::HashSet;

use crate::{
    activity_events::now_ts,
    error::AppResult,
    job_events::{JobEventPayload, JobEventSink},
    storage::{
        Db, JobEventInput, JobInput, JobItemInput, JobItemUpdateInput, JobKind, JobStatus,
        JobUpdateInput,
    },
};

const ANALYSIS_PENDING_STAGE: &str = "analysis_pending";
const ANALYSIS_RUNNING_STAGE: &str = "analysis_running_llm";
const ANALYSIS_READY_STAGE: &str = "analysis_ready";
const ANALYSIS_FAILED_STAGE: &str = "analysis_failed";

pub fn repository_analysis_job_id(account_id: i64) -> String {
    format!("repository-analysis:{account_id}")
}

fn repository_analysis_item_id(account_id: i64, repository_id: i64) -> String {
    format!(
        "{}:repo:{repository_id}",
        repository_analysis_job_id(account_id)
    )
}

pub async fn ensure_repository_analysis_job_item(
    db: &Db,
    account_id: i64,
    repository_id: i64,
) -> AppResult<()> {
    if has_unfinished_repository_analysis_job_item(db, account_id, repository_id).await? {
        return Ok(());
    }

    let job_id = repository_analysis_job_id(account_id);
    db.upsert_job(JobInput {
        id: job_id.clone(),
        account_id: Some(account_id),
        kind: JobKind::RepositoryAnalysis,
        status: JobStatus::Running,
        stage: ANALYSIS_PENDING_STAGE.to_string(),
        title: "Repository analysis".to_string(),
        message: Some("Analyzing repositories".to_string()),
        current_count: 0,
        total_count: 0,
        failed_count: 0,
        payload_json: serde_json::json!({ "account_id": account_id }),
        result_json: None,
        error_message: None,
    })
    .await?;

    let target_label = db
        .get_repository(repository_id)
        .await?
        .map(|repository| repository.full_name);
    db.upsert_job_item(JobItemInput {
        id: repository_analysis_item_id(account_id, repository_id),
        job_id: job_id.clone(),
        account_id: Some(account_id),
        kind: JobKind::RepositoryAnalysis,
        target_type: "repository".to_string(),
        target_id: repository_id.to_string(),
        target_label,
        status: JobStatus::Pending,
        stage: ANALYSIS_PENDING_STAGE.to_string(),
        payload_json: serde_json::json!({ "repository_id": repository_id }),
        result_json: None,
        error_message: None,
    })
    .await?;

    refresh_repository_analysis_job_counts(db, &job_id, None).await
}

pub async fn enqueue_missing_repository_analysis_jobs(
    db: &Db,
    account_id: i64,
    repository_ids: &[i64],
) -> AppResult<u64> {
    let repository_ids = unique_repository_ids(repository_ids);
    if repository_ids.is_empty() {
        return Ok(0);
    }

    let analyzed = db.repository_ids_with_analysis(&repository_ids).await?;
    let already_queued = db
        .repository_ids_with_unfinished_analysis_jobs(account_id, &repository_ids)
        .await?;
    let missing = repository_ids
        .into_iter()
        .filter(|repository_id| {
            !analyzed.contains(repository_id) && !already_queued.contains(repository_id)
        })
        .collect::<Vec<_>>();

    ensure_repository_analysis_job_items_batch(db, account_id, &missing).await
}

pub async fn ensure_repository_analysis_job_items_batch(
    db: &Db,
    account_id: i64,
    repository_ids: &[i64],
) -> AppResult<u64> {
    let repository_ids = unique_repository_ids(repository_ids);
    if repository_ids.is_empty() {
        return Ok(0);
    }

    let job_id = repository_analysis_job_id(account_id);
    db.upsert_job(JobInput {
        id: job_id.clone(),
        account_id: Some(account_id),
        kind: JobKind::RepositoryAnalysis,
        status: JobStatus::Running,
        stage: ANALYSIS_PENDING_STAGE.to_string(),
        title: "Repository analysis".to_string(),
        message: Some("Analyzing repositories".to_string()),
        current_count: 0,
        total_count: 0,
        failed_count: 0,
        payload_json: serde_json::json!({ "account_id": account_id }),
        result_json: None,
        error_message: None,
    })
    .await?;

    let labels = db
        .repository_full_names_by_ids(account_id, &repository_ids)
        .await?;
    let items = repository_ids
        .iter()
        .map(|repository_id| JobItemInput {
            id: repository_analysis_item_id(account_id, *repository_id),
            job_id: job_id.clone(),
            account_id: Some(account_id),
            kind: JobKind::RepositoryAnalysis,
            target_type: "repository".to_string(),
            target_id: repository_id.to_string(),
            target_label: labels.get(repository_id).cloned(),
            status: JobStatus::Pending,
            stage: ANALYSIS_PENDING_STAGE.to_string(),
            payload_json: serde_json::json!({ "repository_id": repository_id }),
            result_json: None,
            error_message: None,
        })
        .collect::<Vec<_>>();

    let enqueued = db.upsert_job_items_batch(&items).await?;
    refresh_repository_analysis_job_counts(db, &job_id, None).await?;
    Ok(enqueued)
}

fn unique_repository_ids(repository_ids: &[i64]) -> Vec<i64> {
    let mut seen = HashSet::new();
    repository_ids
        .iter()
        .copied()
        .filter(|repository_id| seen.insert(*repository_id))
        .collect()
}

pub async fn has_active_repository_analysis_job_item(
    db: &Db,
    account_id: i64,
    repository_id: i64,
) -> AppResult<bool> {
    has_repository_analysis_job_item_matching(db, account_id, repository_id, |status| {
        matches!(status, JobStatus::Pending | JobStatus::Running)
    })
    .await
}

pub async fn has_unfinished_repository_analysis_job_item(
    db: &Db,
    account_id: i64,
    repository_id: i64,
) -> AppResult<bool> {
    has_repository_analysis_job_item_matching(db, account_id, repository_id, |status| {
        matches!(
            status,
            JobStatus::Pending | JobStatus::Running | JobStatus::Waiting | JobStatus::Failed
        )
    })
    .await
}

async fn has_repository_analysis_job_item_matching(
    db: &Db,
    account_id: i64,
    repository_id: i64,
    matches_status: impl Fn(JobStatus) -> bool,
) -> AppResult<bool> {
    let job_id = repository_analysis_job_id(account_id);
    let target_id = repository_id.to_string();
    let exists = db
        .job_items_for_job(&job_id)
        .await?
        .into_iter()
        .any(|item| {
            item.target_type == "repository"
                && item.target_id == target_id
                && matches_status(item.status)
        });

    Ok(exists)
}

pub async fn mark_repository_analysis_job_item_running(
    db: &Db,
    account_id: i64,
    repository_id: i64,
) -> AppResult<()> {
    update_repository_analysis_job_item(
        db,
        account_id,
        repository_id,
        JobStatus::Running,
        ANALYSIS_RUNNING_STAGE,
        None,
    )
    .await
}

pub async fn mark_repository_analysis_job_item_succeeded(
    db: &Db,
    account_id: i64,
    repository_id: i64,
) -> AppResult<()> {
    update_repository_analysis_job_item(
        db,
        account_id,
        repository_id,
        JobStatus::Succeeded,
        ANALYSIS_READY_STAGE,
        None,
    )
    .await
}

pub async fn mark_repository_analysis_job_item_failed(
    db: &Db,
    account_id: i64,
    repository_id: i64,
    error_message: &str,
) -> AppResult<()> {
    update_repository_analysis_job_item(
        db,
        account_id,
        repository_id,
        JobStatus::Failed,
        ANALYSIS_FAILED_STAGE,
        Some(error_message.to_string()),
    )
    .await
}

pub async fn emit_repository_analysis_job_event(
    event_sink: &dyn JobEventSink,
    db: &Db,
    account_id: i64,
    repository_id: i64,
    error: Option<String>,
) -> AppResult<()> {
    let job_id = repository_analysis_job_id(account_id);
    let Some(job) = db.job_by_id(&job_id).await? else {
        return Ok(());
    };
    let target_id = repository_id.to_string();
    let item = db
        .job_items_for_job(&job_id)
        .await?
        .into_iter()
        .find(|item| item.target_id == target_id);

    let stage = item
        .as_ref()
        .map(|item| item.stage.clone())
        .unwrap_or_else(|| job.stage.clone());
    let message = job
        .message
        .clone()
        .unwrap_or_else(|| "Analyzing repositories".to_string());
    let error = error.or_else(|| job.error_message.clone());
    let target_label = item
        .as_ref()
        .and_then(|item| item.target_label.clone())
        .unwrap_or_else(|| format!("repository {target_id}"));
    let message = match stage.as_str() {
        ANALYSIS_RUNNING_STAGE => format!("Analyzing {target_label}"),
        ANALYSIS_READY_STAGE => format!("Analysis completed for {target_label}"),
        ANALYSIS_FAILED_STAGE => format!("Analysis failed for {target_label}"),
        _ => message,
    };

    db.insert_job_event(JobEventInput {
        job_id: job.id.clone(),
        item_id: item.as_ref().map(|item| item.id.clone()),
        kind: JobKind::RepositoryAnalysis,
        status: job.status,
        stage: stage.clone(),
        message: Some(message.clone()),
        current_count: Some(job.current_count),
        total_count: Some(job.total_count),
        error_message: error.clone(),
    })
    .await?;

    event_sink.emit_job_event(JobEventPayload {
        job_id: job.id,
        item_id: item.as_ref().map(|item| item.id.clone()),
        kind: JobKind::RepositoryAnalysis.as_str().to_string(),
        status: job.status.as_str().to_string(),
        stage,
        title: job.title,
        message,
        current: Some(job.current_count),
        total: Some(job.total_count),
        failed: Some(job.failed_count),
        target_type: item.as_ref().map(|item| item.target_type.clone()),
        target_id: Some(target_id),
        target_label: item.and_then(|item| item.target_label),
        embedding_provider: None,
        embedding_model: None,
        error,
        updated_at_ts: job.updated_at_ts.max(now_ts()),
    });

    Ok(())
}

async fn update_repository_analysis_job_item(
    db: &Db,
    account_id: i64,
    repository_id: i64,
    status: JobStatus,
    stage: &str,
    error_message: Option<String>,
) -> AppResult<()> {
    let job_id = repository_analysis_job_id(account_id);
    let item_id = repository_analysis_item_id(account_id, repository_id);
    let result_json = if status == JobStatus::Succeeded {
        Some(serde_json::json!({ "repository_id": repository_id }))
    } else {
        None
    };
    db.update_job_item(JobItemUpdateInput {
        id: item_id,
        status,
        stage: stage.to_string(),
        result_json,
        error_message: error_message.clone(),
    })
    .await?;
    refresh_repository_analysis_job_counts(db, &job_id, error_message).await
}

async fn refresh_repository_analysis_job_counts(
    db: &Db,
    job_id: &str,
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
        JobStatus::Succeeded => ANALYSIS_READY_STAGE,
        JobStatus::Failed => ANALYSIS_FAILED_STAGE,
        JobStatus::Running => ANALYSIS_RUNNING_STAGE,
        _ => ANALYSIS_PENDING_STAGE,
    };

    db.update_job(JobUpdateInput {
        id: job_id.to_string(),
        status,
        stage: stage.to_string(),
        message: Some("Analyzing repositories".to_string()),
        current_count: Some(counts.succeeded_count),
        total_count: Some(counts.total_count),
        failed_count: Some(counts.failed_count),
        result_json: None,
        error_message,
    })
    .await
}
