import type { JobCenterItem, JobCenterPageFilter, JobWorkerSummary } from "../types";

export function jobStageLabelKey(stage: string): string {
  return `jobs.stages.${stage}`;
}

export function workerProgressLabel(worker: JobWorkerSummary): string {
  return `${worker.completed_count} / ${worker.total_count}`;
}

export function formatJobUpdateAge(
  updatedAtTs: number | null,
  nowSeconds = Math.floor(Date.now() / 1000),
): string | null {
  if (!updatedAtTs) {
    return null;
  }
  const elapsed = Math.max(0, nowSeconds - updatedAtTs);
  if (elapsed < 60) {
    return `${elapsed}s`;
  }
  const minutes = Math.floor(elapsed / 60);
  if (minutes < 60) {
    return `${minutes}m`;
  }
  return `${Math.floor(minutes / 60)}h`;
}

export function filterJobItems(
  items: JobCenterItem[],
  filter: JobCenterPageFilter,
): JobCenterItem[] {
  if (filter === "failed") {
    return items.filter(hasFailedJobItem);
  }
  if (filter === "running") {
    return items.filter(
      (item) => item.status === "running" || item.running_count > 0,
    );
  }
  if (filter === "waiting") {
    return items.filter(
      (item) =>
        item.status === "pending" ||
        item.status === "waiting" ||
        item.pending_count > 0,
    );
  }
  if (filter === "completed") {
    return items.filter((item) => item.status === "succeeded");
  }
  return items;
}

export function hasFailedJobItem(item: JobCenterItem): boolean {
  return (
    item.status === "failed" ||
    item.failed_count > 0 ||
    item.details.some((detail) => detail.status === "failed")
  );
}
