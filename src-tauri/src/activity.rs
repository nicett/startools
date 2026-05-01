use serde::{Deserialize, Serialize};

use crate::{
    app_state::AppState,
    error::AppResult,
    search::{
        embedding_index_job::unified_embedding_index_job_id,
        embedding_index_readiness::{embedding_index_readiness, EmbeddingIndexReadiness},
        fastembed_store::recognize_local_embedding_provider,
        local_embedding_runtime::local_embedding_cache_dir_from_data_dir,
        local_model_manager::local_model_statuses_for_app_data_dir,
    },
    storage::{
        tasks::{TaskCenterFilter, TaskCenterOverviewCounts},
        Db, JobRow, JobStatus,
    },
};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ActivityCenterPayload {
    pub summary: ActivitySummaryPayload,
    pub embedding: Option<ActivityEmbeddingSummaryPayload>,
    pub items: Vec<ActivityItemPayload>,
    pub updated_at_ts: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ActivitySummaryPayload {
    pub active_count: i64,
    pub failed_count: i64,
    pub primary_label: Option<String>,
    pub primary_progress: Option<ActivityProgressPayload>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ActivityItemPayload {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub status: String,
    pub detail: String,
    pub progress: Option<ActivityProgressPayload>,
    pub severity: String,
    pub action: Option<ActivityActionPayload>,
    pub updated_at_ts: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ActivityProgressPayload {
    pub completed: i64,
    pub total: i64,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ActivityEmbeddingSummaryPayload {
    pub desired_model: Option<String>,
    pub active_model: Option<String>,
    pub search_model: Option<String>,
    pub active_search_available: bool,
    pub search_unavailable_reason: Option<String>,
    pub pending_promotion: bool,
    pub progress: Option<ActivityProgressPayload>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ActivityActionPayload {
    pub label: String,
    pub target: String,
    pub filter: Option<String>,
}

pub async fn load_activity_center_payload_for_state(
    state: &AppState,
) -> AppResult<ActivityCenterPayload> {
    let Some(account) = state.mounted_account() else {
        return Ok(empty_activity_center());
    };

    let mut items = Vec::new();
    append_sync_item(&account.db, account.account_id, &mut items).await?;
    append_task_item(&account.db, account.account_id, &mut items).await?;
    append_embedding_index_item(state, &account.db, &mut items).await?;

    let embedding = embedding_summary_for_state(state, &account.db, &items).await?;
    items.sort_by_key(activity_sort_key);

    let active_count = items
        .iter()
        .filter(|item| matches!(item.status.as_str(), "pending" | "running" | "waiting"))
        .count() as i64;
    let failed_count = items.iter().filter(|item| item.status == "failed").count() as i64;
    let primary = items.first();

    Ok(ActivityCenterPayload {
        summary: ActivitySummaryPayload {
            active_count,
            failed_count,
            primary_label: primary.map(|item| item.title.clone()),
            primary_progress: primary.and_then(|item| item.progress.clone()),
        },
        embedding,
        items,
        updated_at_ts: chrono::Utc::now().timestamp(),
    })
}

fn empty_activity_center() -> ActivityCenterPayload {
    ActivityCenterPayload {
        summary: ActivitySummaryPayload {
            active_count: 0,
            failed_count: 0,
            primary_label: None,
            primary_progress: None,
        },
        embedding: None,
        items: Vec::new(),
        updated_at_ts: chrono::Utc::now().timestamp(),
    }
}

async fn append_sync_item(
    db: &Db,
    account_id: i64,
    items: &mut Vec<ActivityItemPayload>,
) -> AppResult<()> {
    let snapshot = db.sync_center_snapshot_for_account(account_id).await?;
    let Some(sync_run) = snapshot.current.or_else(|| {
        snapshot
            .latest
            .filter(|sync_run| matches!(sync_run.status.as_str(), "failed" | "interrupted"))
    }) else {
        return Ok(());
    };

    let severity = match sync_run.status.as_str() {
        "failed" | "interrupted" => "error",
        "succeeded" => "success",
        _ => "info",
    };
    let detail = sync_run.error_message.clone().unwrap_or_else(|| {
        format!(
            "Stage: {}. Repositories seen: {}.",
            sync_run.stage, sync_run.starred_seen
        )
    });

    items.push(ActivityItemPayload {
        id: format!("sync:{}", sync_run.id),
        kind: "sync".to_string(),
        title: "Star sync".to_string(),
        status: activity_status_from_sync_status(&sync_run.status).to_string(),
        detail,
        progress: Some(ActivityProgressPayload {
            completed: sync_run.repositories_upserted + sync_run.repositories_metadata_updated,
            total: sync_run.starred_seen,
            label: format!(
                "{} / {}",
                sync_run.repositories_upserted + sync_run.repositories_metadata_updated,
                sync_run.starred_seen
            ),
        }),
        severity: severity.to_string(),
        action: Some(ActivityActionPayload {
            label: "Open sync center".to_string(),
            target: "sync_center".to_string(),
            filter: None,
        }),
        updated_at_ts: Some(sync_run.finished_at_ts.unwrap_or(sync_run.started_at_ts)),
    });

    Ok(())
}

async fn append_task_item(
    db: &Db,
    account_id: i64,
    items: &mut Vec<ActivityItemPayload>,
) -> AppResult<()> {
    let overview = db.task_center_overview_counts(Some(account_id)).await?;
    if overview.running_count == 0 && overview.pending_count == 0 {
        return Ok(());
    }

    let recent_rows = db
        .task_center_rows(Some(account_id), TaskCenterFilter::All)
        .await?;
    let updated_at_ts = recent_rows.iter().map(|row| row.updated_at_ts).max();
    let (status, severity) = activity_status_from_task_overview(&overview);
    let active_total = overview.running_count + overview.pending_count;

    items.push(ActivityItemPayload {
        id: "repository-analysis".to_string(),
        kind: "analysis".to_string(),
        title: "Repository analysis".to_string(),
        status: status.to_string(),
        detail: format!(
            "{} running, {} pending, {} failed.",
            overview.running_count, overview.pending_count, overview.failed_count
        ),
        progress: Some(ActivityProgressPayload {
            completed: overview.completed_recent_count,
            total: overview.completed_recent_count + active_total,
            label: format!(
                "{} recent completed, {} active",
                overview.completed_recent_count, active_total
            ),
        }),
        severity: severity.to_string(),
        action: Some(ActivityActionPayload {
            label: "Open task center".to_string(),
            target: "task_center".to_string(),
            filter: None,
        }),
        updated_at_ts,
    });

    Ok(())
}

async fn append_embedding_index_item(
    state: &AppState,
    db: &Db,
    items: &mut Vec<ActivityItemPayload>,
) -> AppResult<()> {
    let Some(settings) = state.controller_db.get_settings().await? else {
        return Ok(());
    };
    let Some(provider) = settings
        .embedding_provider
        .as_deref()
        .filter(|value| !value.trim().is_empty())
    else {
        return Ok(());
    };
    let Some(model) = settings
        .embedding_model
        .as_deref()
        .filter(|value| !value.trim().is_empty())
    else {
        return Ok(());
    };

    let Some(account) = state.mounted_account() else {
        return Ok(());
    };
    if let Some(item) =
        embedding_index_item_from_unified_job(db, account.account_id, provider, model).await?
    {
        items.push(item);
        return Ok(());
    }

    let job = db.embedding_index_job_for_model(provider, model).await?;
    let counts = db.embedding_dependency_counts(provider, model).await?;
    let pending_tasks = db
        .has_pending_or_running_vector_index_tasks(provider, model)
        .await?;
    if job.is_none() && counts.starred_total == 0 {
        return Ok(());
    }

    let completed = job
        .as_ref()
        .map(|job| job.completed_count)
        .unwrap_or(counts.embedded_count);
    let total = job
        .as_ref()
        .map(|job| job.total_count)
        .unwrap_or(counts.starred_total);
    let job_failed = job
        .as_ref()
        .is_some_and(|job| job.status.as_str() == "failed");
    let job_completed = job
        .as_ref()
        .is_some_and(|job| job.status.as_str() == "completed");

    let has_active_indexing = pending_tasks
        || job
            .as_ref()
            .is_some_and(|job| matches!(job.status.as_str(), "pending" | "running"));

    let (status, severity, detail) = if counts.waiting_for_analysis_count > 0
        && counts.ready_to_index_count == 0
        && !pending_tasks
    {
        (
            "waiting",
            "warning",
            format!(
                "Waiting for repository analysis. {} repositories will be indexed automatically as analysis finishes.",
                counts.waiting_for_analysis_count
            ),
        )
    } else if has_active_indexing {
        let severity = if job_failed || counts.failed_count > 0 {
            "warning"
        } else {
            "info"
        };
        let detail = if counts.failed_count > 0 {
            format!(
                "Indexing repositories for {model}. {} previously failed repositories will be retried.",
                counts.failed_count
            )
        } else {
            format!("Indexing repositories for {model}.")
        };
        ("running", severity, detail)
    } else if job_failed || counts.failed_count > 0 {
        (
            "failed",
            "error",
            format!(
                "{} repositories failed while building the vector index.",
                counts.failed_count
            ),
        )
    } else if job_completed {
        (
            "completed",
            "success",
            format!("Vector index is ready for {model}."),
        )
    } else {
        (
            "pending",
            "info",
            format!("Vector index is queued for {model}."),
        )
    };

    items.push(ActivityItemPayload {
        id: format!("embedding-index:{provider}:{model}"),
        kind: "embedding_index".to_string(),
        title: "Vector index".to_string(),
        status: status.to_string(),
        detail,
        progress: Some(ActivityProgressPayload {
            completed,
            total,
            label: format!("{completed} / {total}"),
        }),
        severity: severity.to_string(),
        action: Some(ActivityActionPayload {
            label: "Open settings".to_string(),
            target: "settings".to_string(),
            filter: None,
        }),
        updated_at_ts: None,
    });

    Ok(())
}

async fn embedding_index_item_from_unified_job(
    db: &Db,
    account_id: i64,
    provider: &str,
    model: &str,
) -> AppResult<Option<ActivityItemPayload>> {
    let job_id = unified_embedding_index_job_id(account_id, provider, model);
    let Some(job) = db.job_by_id(&job_id).await? else {
        return Ok(None);
    };
    let counts = db.job_item_counts(&job_id).await?;
    let completed = counts.succeeded_count;
    let total = if counts.total_count > 0 {
        counts.total_count
    } else {
        job.total_count
    };

    Ok(Some(ActivityItemPayload {
        id: job.id.clone(),
        kind: "embedding_index".to_string(),
        title: job.title.clone(),
        status: activity_status_from_job_status(job.status).to_string(),
        detail: embedding_index_detail_from_job(&job, model),
        progress: Some(ActivityProgressPayload {
            completed,
            total,
            label: format!("{completed} / {total}"),
        }),
        severity: activity_severity_from_job_status(job.status, counts.failed_count).to_string(),
        action: Some(ActivityActionPayload {
            label: "Open settings".to_string(),
            target: "settings".to_string(),
            filter: None,
        }),
        updated_at_ts: Some(job.updated_at_ts),
    }))
}

async fn embedding_summary_for_state(
    state: &AppState,
    db: &Db,
    items: &[ActivityItemPayload],
) -> AppResult<Option<ActivityEmbeddingSummaryPayload>> {
    let Some(settings) = state.controller_db.get_settings().await? else {
        return Ok(None);
    };
    let desired_provider = settings
        .embedding_provider
        .as_deref()
        .filter(|value| !value.trim().is_empty());
    let desired_model = settings
        .embedding_model
        .as_deref()
        .filter(|value| !value.trim().is_empty());
    let active_provider = settings
        .active_embedding_provider
        .as_deref()
        .filter(|value| !value.trim().is_empty());
    let active_model = settings
        .active_embedding_model
        .as_deref()
        .filter(|value| !value.trim().is_empty());

    let pending_promotion = desired_provider.is_some()
        && desired_model.is_some()
        && active_provider.is_some()
        && active_model.is_some()
        && (desired_provider != active_provider || desired_model != active_model);
    let embedding_item = items.iter().find(|item| item.kind == "embedding_index");
    if !pending_promotion && embedding_item.is_none() {
        return Ok(None);
    }

    let active_readiness = match (active_provider, active_model) {
        (Some(provider), Some(model)) => {
            Some(embedding_index_readiness(db, provider, model).await?)
        }
        _ => None,
    };
    let local_embedding_data_dir = state.local_embedding_data_dir();
    let active_configuration_reason = active_embedding_configuration_unavailable_reason(
        &settings,
        local_embedding_data_dir.as_path(),
        active_provider,
        active_model,
    )
    .await?;
    let active_index_ready = active_readiness
        .as_ref()
        .is_some_and(|readiness| readiness.is_strictly_ready());
    let active_search_available = active_configuration_reason.is_none() && active_index_ready;
    let search_unavailable_reason = if active_provider.is_none() || active_model.is_none() {
        Some("no_active_embedding_model".to_string())
    } else if active_search_available {
        None
    } else if let Some(reason) = active_configuration_reason {
        Some(reason.to_string())
    } else {
        Some(active_index_unavailable_reason(active_readiness).to_string())
    };
    let search_model = if active_search_available {
        active_model.map(str::to_string)
    } else {
        None
    };
    Ok(Some(ActivityEmbeddingSummaryPayload {
        desired_model: desired_model.map(str::to_string),
        active_model: active_model.map(str::to_string),
        search_model,
        active_search_available,
        search_unavailable_reason,
        pending_promotion,
        progress: embedding_item.and_then(|item| item.progress.clone()),
    }))
}

async fn active_embedding_configuration_unavailable_reason(
    settings: &crate::storage::AppSettings,
    local_embedding_data_dir: &std::path::Path,
    active_provider: Option<&str>,
    active_model: Option<&str>,
) -> AppResult<Option<&'static str>> {
    let (Some(provider), Some(model)) = (active_provider, active_model) else {
        return Ok(Some("no_active_embedding_model"));
    };

    if recognize_local_embedding_provider(provider).is_some() {
        let cache_dir = local_embedding_cache_dir_from_data_dir(local_embedding_data_dir);
        let installed = local_model_statuses_for_app_data_dir(local_embedding_data_dir, &cache_dir)
            .await?
            .into_iter()
            .any(|status| status.id == model && status.installed);
        return Ok(if installed {
            None
        } else {
            Some("active_model_not_installed")
        });
    }

    if matches!(
        provider.trim(),
        "openai" | "openai-compatible" | "openai_compatible"
    ) {
        let has_api_key = settings
            .embedding_api_key
            .as_deref()
            .map(str::trim)
            .is_some_and(|value| !value.is_empty());
        return Ok(if has_api_key {
            None
        } else {
            Some("active_index_unavailable")
        });
    }

    Ok(Some("active_index_unavailable"))
}

fn active_index_unavailable_reason(readiness: Option<EmbeddingIndexReadiness>) -> &'static str {
    let Some(readiness) = readiness else {
        return "active_index_missing";
    };
    if !readiness.job_completed {
        return if readiness.has_pending_or_running_tasks || readiness.ready_to_index_count > 0 {
            "active_index_building"
        } else {
            "active_index_missing"
        };
    }
    match readiness.vector_index_status {
        Some(crate::storage::search::VectorIndexStatus::Ready) => "active_index_unavailable",
        Some(crate::storage::search::VectorIndexStatus::Rebuilding) => "active_index_building",
        Some(crate::storage::search::VectorIndexStatus::Failed) => "active_index_failed",
        Some(crate::storage::search::VectorIndexStatus::Missing) | None => {
            if readiness.has_pending_or_running_tasks || readiness.ready_to_index_count > 0 {
                "active_index_building"
            } else {
                "active_index_missing"
            }
        }
    }
}

fn activity_status_from_sync_status(status: &str) -> &str {
    match status {
        "succeeded" => "completed",
        "failed" | "interrupted" => "failed",
        "pending" => "pending",
        _ => "running",
    }
}

fn activity_status_from_job_status(status: JobStatus) -> &'static str {
    match status {
        JobStatus::Succeeded => "completed",
        JobStatus::Failed => "failed",
        JobStatus::Pending => "pending",
        JobStatus::Waiting => "waiting",
        JobStatus::Running => "running",
        JobStatus::Cancelled => "failed",
    }
}

fn activity_severity_from_job_status(status: JobStatus, failed_count: i64) -> &'static str {
    match status {
        JobStatus::Succeeded => "success",
        JobStatus::Failed | JobStatus::Cancelled => "error",
        JobStatus::Pending | JobStatus::Waiting => "warning",
        JobStatus::Running if failed_count > 0 => "warning",
        JobStatus::Running => "info",
    }
}

fn embedding_index_detail_from_job(job: &JobRow, model: &str) -> String {
    job.error_message
        .clone()
        .or_else(|| job.message.clone())
        .unwrap_or_else(|| format!("Building vector index for {model}."))
}

fn activity_status_from_task_overview(
    overview: &TaskCenterOverviewCounts,
) -> (&'static str, &'static str) {
    if overview.running_count > 0 {
        let severity = if overview.failed_count > 0 {
            "warning"
        } else {
            "info"
        };
        ("running", severity)
    } else if overview.pending_count > 0 {
        let severity = if overview.failed_count > 0 {
            "warning"
        } else {
            "info"
        };
        ("pending", severity)
    } else if overview.failed_count > 0 {
        ("failed", "error")
    } else {
        ("pending", "info")
    }
}

fn activity_sort_key(item: &ActivityItemPayload) -> (i64, i64) {
    let priority = match item.status.as_str() {
        "failed" => 0,
        "running" => 1,
        "waiting" => 2,
        "pending" => 3,
        "completed" => 4,
        _ => 5,
    };
    (priority, -item.updated_at_ts.unwrap_or(0))
}
