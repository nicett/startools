use crate::storage::JobStatus;

use super::{JobCenterItemPayload, JobWorkerSummaryPayload, JOB_WORKER_STALE_AFTER_SECONDS};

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
