use serde::{Deserialize, Serialize};

use crate::{
    app_state::AppState,
    error::AppResult,
    storage::{
        tasks::{TaskCenterFilter, TaskCenterOverviewCounts},
        Db,
    },
};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ActivityCenterPayload {
    pub summary: ActivitySummaryPayload,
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
    if overview.running_count == 0 && overview.pending_count == 0 && overview.failed_count == 0 {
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

fn activity_status_from_sync_status(status: &str) -> &str {
    match status {
        "succeeded" => "completed",
        "failed" | "interrupted" => "failed",
        "pending" => "pending",
        _ => "running",
    }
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
