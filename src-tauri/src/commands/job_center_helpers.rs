use crate::{
    activity::ActivityProgressPayload,
    app_state::AppState,
    error::AppResult,
    storage::{Db, JobCenterFilter, JobStatus},
};

use super::{
    JobCenterDetailPayload, JobCenterEventPayload, JobCenterInput, JobCenterItemPayload,
    JobCenterOverviewPayload, JobCenterPayload, JobWorkerSummaryPayload,
    JOB_WORKER_STALE_AFTER_SECONDS,
};

struct JobCenterItemsForDb {
    items: Vec<JobCenterItemPayload>,
    failed_items: Vec<JobCenterDetailPayload>,
}

pub async fn get_job_center_payload_for_state(
    state: &AppState,
    input: JobCenterInput,
) -> AppResult<JobCenterPayload> {
    let filter = match input.filter.as_deref() {
        Some("running") => JobCenterFilter::Running,
        Some("failed") => JobCenterFilter::Failed,
        _ => JobCenterFilter::All,
    };
    let controller_items = job_center_payload_items_for_db(&state.controller_db, filter).await?;
    let mut items = controller_items.items;
    let mut failed_items = controller_items.failed_items;
    if let Some(account) = state.mounted_account() {
        let mut account_items = job_center_payload_items_for_db(&account.db, filter).await?;
        items.append(&mut account_items.items);
        failed_items.append(&mut account_items.failed_items);
    }
    items.sort_by(|left, right| {
        job_status_sort_rank_str(&left.status)
            .cmp(&job_status_sort_rank_str(&right.status))
            .then_with(|| right.updated_at_ts.cmp(&left.updated_at_ts))
    });
    let running_count = items
        .iter()
        .filter(|item| matches!(item.status.as_str(), "pending" | "running" | "waiting"))
        .count() as i64;
    let failed_count = items.iter().map(|item| item.failed_count).sum();
    let completed_recent_count = items
        .iter()
        .filter(|item| item.status == "succeeded")
        .count() as i64;
    let workers = job_worker_summaries_from_items(&items);
    failed_items.sort_by(|left, right| right.updated_at_ts.cmp(&left.updated_at_ts));
    failed_items.truncate(100);
    items.truncate(100);

    Ok(JobCenterPayload {
        overview: JobCenterOverviewPayload {
            running_count,
            failed_count,
            completed_recent_count,
        },
        workers,
        failed_items,
        items,
    })
}

async fn job_center_payload_items_for_db(
    db: &Db,
    filter: JobCenterFilter,
) -> AppResult<JobCenterItemsForDb> {
    let rows = db.job_center_rows(filter).await?;
    let mut items = Vec::with_capacity(rows.len());
    let mut failed_items = Vec::new();
    for row in rows {
        let events = db
            .job_events_for_job(&row.id, 50)
            .await?
            .into_iter()
            .map(|event| JobCenterEventPayload {
                id: event.id,
                job_id: event.job_id,
                item_id: event.item_id,
                kind: event.kind.as_str().to_string(),
                status: event.status.as_str().to_string(),
                stage: event.stage,
                message: event.message,
                current_count: event.current_count,
                total_count: event.total_count,
                error: event.error_message,
                created_at_ts: event.created_at_ts,
            })
            .collect::<Vec<_>>();
        let counts = db.job_item_counts(&row.id).await?;
        let has_item_counts = counts.total_count > 0;
        let current_count = if has_item_counts {
            counts.succeeded_count
        } else {
            row.current_count
        };
        let total_count = if has_item_counts {
            counts.total_count
        } else {
            row.total_count
        };
        let failed_count = if has_item_counts {
            counts.failed_count
        } else {
            row.failed_count
        };
        let mut details = db
            .job_items_for_job(&row.id)
            .await?
            .into_iter()
            .filter(|item| item.status != JobStatus::Succeeded)
            .collect::<Vec<_>>();
        details.sort_by(|left, right| {
            job_detail_status_sort_rank(left.status)
                .cmp(&job_detail_status_sort_rank(right.status))
                .then_with(|| right.updated_at_ts.cmp(&left.updated_at_ts))
        });
        let mut details = details
            .into_iter()
            .map(|item| JobCenterDetailPayload {
                item_id: item.id,
                job_id: item.job_id,
                kind: item.kind.as_str().to_string(),
                target_type: item.target_type,
                target_id: item.target_id,
                target_label: item.target_label,
                status: item.status.as_str().to_string(),
                stage: item.stage,
                attempt_count: item.attempt_count,
                payload_json: item.payload_json,
                result_json: item.result_json,
                error: item.error_message,
                updated_at_ts: item.updated_at_ts,
            })
            .collect::<Vec<_>>();
        failed_items.extend(
            details
                .iter()
                .filter(|detail| detail.status == "failed")
                .cloned(),
        );
        let running_detail = details
            .iter()
            .find(|detail| detail.status == "running")
            .cloned();
        details.truncate(50);
        if !details.iter().any(|detail| detail.status == "running") {
            if let Some(running_detail) = running_detail {
                if details.len() == 50 {
                    details.pop();
                }
                details.push(running_detail);
            }
        }

        items.push(JobCenterItemPayload {
            job_id: row.id,
            kind: row.kind.as_str().to_string(),
            status: row.status.as_str().to_string(),
            stage: row.stage,
            title: row.title,
            message: row.message,
            progress: Some(ActivityProgressPayload {
                completed: current_count,
                total: total_count,
                label: format!("{current_count} / {total_count}"),
            }),
            succeeded_count: current_count,
            pending_count: counts.pending_count,
            running_count: counts.running_count,
            failed_count,
            details,
            events,
            error: row.error_message,
            updated_at_ts: row.updated_at_ts,
        });
    }
    Ok(JobCenterItemsForDb {
        items,
        failed_items,
    })
}

pub(super) fn job_worker_summaries_from_items(
    items: &[JobCenterItemPayload],
) -> Vec<JobWorkerSummaryPayload> {
    [
        ("repository_analysis", "Analysis Worker"),
        ("embedding_index", "Vector Worker"),
    ]
    .into_iter()
    .filter_map(|(kind, label)| job_worker_summary_from_items(kind, label, items))
    .collect()
}

fn job_worker_summary_from_items(
    kind: &str,
    label: &str,
    items: &[JobCenterItemPayload],
) -> Option<JobWorkerSummaryPayload> {
    let matching_items = items
        .iter()
        .filter(|item| item.kind == kind)
        .collect::<Vec<_>>();
    if matching_items.is_empty() {
        return None;
    }

    let completed_count = matching_items.iter().map(|item| item.succeeded_count).sum();
    let total_count = matching_items
        .iter()
        .filter_map(|item| item.progress.as_ref())
        .map(|progress| progress.total)
        .sum();
    let pending_count = matching_items.iter().map(|item| item.pending_count).sum();
    let running_count = matching_items.iter().map(|item| item.running_count).sum();
    let failed_count = matching_items.iter().map(|item| item.failed_count).sum();
    let succeeded_count = matching_items.iter().map(|item| item.succeeded_count).sum();
    let updated_at_ts = matching_items.iter().map(|item| item.updated_at_ts).max();
    let current_item = matching_items
        .iter()
        .flat_map(|item| item.details.iter())
        .find(|detail| detail.status == "running")
        .cloned();
    let stage = current_item
        .as_ref()
        .map(|detail| detail.stage.clone())
        .or_else(|| {
            matching_items
                .iter()
                .max_by_key(|item| item.updated_at_ts)
                .map(|item| item.stage.clone())
        })
        .unwrap_or_default();
    let status = if matching_items.iter().any(|item| item.status == "running") || running_count > 0
    {
        "running"
    } else if matching_items
        .iter()
        .any(|item| matches!(item.status.as_str(), "pending" | "waiting"))
        || pending_count > 0
    {
        "waiting"
    } else if matching_items.iter().any(|item| item.status == "failed") || failed_count > 0 {
        "failed"
    } else {
        "idle"
    };

    Some(JobWorkerSummaryPayload {
        key: kind.to_string(),
        kind: kind.to_string(),
        label: label.to_string(),
        status: status.to_string(),
        stage,
        current_item,
        completed_count,
        total_count,
        queued_count: pending_count,
        pending_count,
        running_count,
        failed_count,
        succeeded_count,
        last_updated_at: updated_at_ts,
        updated_at_ts,
        stale_after_seconds: JOB_WORKER_STALE_AFTER_SECONDS,
    })
}

pub(super) fn job_status_sort_rank_str(status: &str) -> i32 {
    match status {
        "running" => 0,
        "pending" => 1,
        "waiting" => 2,
        "failed" => 3,
        _ => 4,
    }
}

pub(super) fn job_detail_status_sort_rank(status: JobStatus) -> i32 {
    match status {
        JobStatus::Failed => 0,
        JobStatus::Running => 1,
        JobStatus::Waiting => 2,
        JobStatus::Pending => 3,
        _ => 4,
    }
}
