import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";

import { normalizeLocale } from "../i18n/locale";
import { hasFailedJobItem } from "../lib/jobs";
import type { JobCenterPageFilter as JobCenterPageFilterType } from "../types";
import type { JobCenterDetail, JobCenterItem, JobCenterPayload } from "../types";
import { JobFailurePanel } from "./JobFailurePanel";
import { JobItemsTable } from "./JobItemsTable";
import { JobPipelineSummary, type JobPipelineItem } from "./JobPipelineSummary";
import { JobWorkerLane } from "./JobWorkerLane";

export type JobCenterPageFilter = JobCenterPageFilterType;

interface JobCenterPageProps {
  filter: JobCenterPageFilter;
  payload: JobCenterPayload | null;
  onFilterChange: (filter: JobCenterPageFilter) => void;
  onRetryFailedJobs?: () => void | Promise<void>;
  onRetrySelectedJobItems?: (itemIds: string[]) => void | Promise<void>;
  isRetryingFailedJobs?: boolean;
  emptyDescription?: string;
  emptyTitle?: string;
}

const filterButtonClassName =
  "inline-flex min-h-8 items-center rounded-md border px-3 text-sm font-medium transition-colors hover:bg-muted disabled:opacity-60";

export function JobCenterPage({
  filter,
  payload,
  onFilterChange,
  onRetryFailedJobs,
  onRetrySelectedJobItems,
  isRetryingFailedJobs = false,
  emptyDescription,
  emptyTitle,
}: JobCenterPageProps) {
  const { i18n, t } = useTranslation();
  const currentLocale = normalizeLocale(i18n.language);
  const [selectedFailedItemIds, setSelectedFailedItemIds] = useState<string[]>([]);
  const workers = payload?.workers ?? [];
  const failedItems = useMemo(() => effectiveFailedItems(payload), [payload]);
  const pipelineItems = useMemo(() => buildPipelineItems(payload?.items ?? [], t), [payload, t]);
  const canRetryFailedJobs = Boolean(onRetryFailedJobs) && hasRetryableFailures(payload);

  useEffect(() => {
    const validIds = new Set(failedItems.map((item) => item.item_id));
    setSelectedFailedItemIds((current) => current.filter((itemId) => validIds.has(itemId)));
  }, [failedItems]);

  if (!payload) {
    return <p className="text-sm text-muted-foreground">{t("jobs.loading")}</p>;
  }

  return (
    <section className="grid gap-4">
      <dl className="grid gap-3 md:grid-cols-3">
        <Metric label={t("jobs.overview.running")} value={payload.overview.running_count} />
        <Metric label={t("jobs.overview.failed")} value={payload.overview.failed_count} />
        <Metric
          label={t("jobs.overview.completed")}
          value={payload.overview.completed_recent_count}
        />
      </dl>

      <JobPipelineSummary ariaLabel={t("jobs.pipeline.title")} items={pipelineItems} />

      {workers.length > 0 ? (
        <div className="grid gap-3 xl:grid-cols-2">
          {workers.map((worker) => (
            <JobWorkerLane currentLocale={currentLocale} key={worker.kind} worker={worker} />
          ))}
        </div>
      ) : null}

      {onRetryFailedJobs || onRetrySelectedJobItems ? (
        <JobFailurePanel
          failedItems={failedItems}
          isRetryingFailedJobs={isRetryingFailedJobs}
          selectedItemIds={selectedFailedItemIds}
          onRetryFailedJobs={onRetryFailedJobs}
          onRetrySelectedJobItems={onRetrySelectedJobItems}
          onSelectedItemIdsChange={setSelectedFailedItemIds}
        />
      ) : null}

      <div className="flex flex-wrap items-center gap-2">
        {(["all", "running", "waiting", "failed", "completed"] as const).map((option) => (
          <button
            aria-pressed={filter === option}
            className={`${filterButtonClassName} ${
              filter === option ? "border-foreground bg-muted" : "bg-background"
            }`}
            key={option}
            onClick={() => onFilterChange(option)}
            type="button"
          >
            {t(`jobs.filters.${option}`)}
          </button>
        ))}
        {canRetryFailedJobs && failedItems.length === 0 ? (
          <button
            className={filterButtonClassName}
            disabled={isRetryingFailedJobs}
            onClick={() => void onRetryFailedJobs?.()}
            type="button"
          >
            {isRetryingFailedJobs ? t("jobs.retryingFailed") : t("jobs.retryFailed")}
          </button>
        ) : null}
      </div>

      <JobItemsTable
        currentLocale={currentLocale}
        emptyDescription={emptyDescription}
        emptyTitle={emptyTitle}
        filter={filter}
        items={payload.items}
      />
    </section>
  );
}

function buildPipelineItems(
  items: JobCenterItem[],
  t: (key: string, values?: Record<string, string | number>) => string,
): JobPipelineItem[] {
  const analysisItems = items.filter((item) => item.kind === "repository_analysis");
  const vectorItems = items.filter((item) => item.kind === "embedding_index");
  const analysisWaiting = sumJobCounts(analysisItems, "pending_count");
  const analyzing = sumJobCounts(analysisItems, "running_count");
  const vectorWaiting = sumJobCounts(vectorItems, "pending_count");
  const searchable = sumJobCounts(vectorItems, "succeeded_count");
  const failed = sumFailures(analysisItems) + sumFailures(vectorItems);

  return [
    {
      key: "analysis-waiting",
      label: t("jobs.pipeline.analysisWaiting"),
      value: analysisWaiting,
      description: t("jobs.pipeline.analysisWaitingDescription"),
      tone: "neutral",
    },
    {
      key: "analyzing",
      label: t("jobs.pipeline.analyzing"),
      value: analyzing,
      description: t("jobs.pipeline.analyzingDescription"),
      tone: "blue",
    },
    {
      key: "vector-waiting",
      label: t("jobs.pipeline.vectorWaiting"),
      value: vectorWaiting,
      description: t("jobs.pipeline.vectorWaitingDescription"),
      tone: "amber",
    },
    {
      key: "searchable",
      label: t("jobs.pipeline.searchable"),
      value: searchable,
      description: t("jobs.pipeline.searchableDescription"),
      tone: "green",
    },
    {
      key: "failed",
      label: t("jobs.pipeline.failed"),
      value: failed,
      description: t("jobs.pipeline.failedDescription"),
      tone: "red",
    },
  ];
}

function sumJobCounts(items: JobCenterItem[], key: keyof Pick<JobCenterItem, "pending_count" | "running_count" | "succeeded_count" | "failed_count">) {
  return items.reduce((total, item) => total + item[key], 0);
}

function sumFailures(items: JobCenterItem[]) {
  return items.reduce((total, item) => {
    if (item.failed_count > 0) {
      return total + item.failed_count;
    }
    return total + item.details.filter((detail) => detail.status === "failed").length;
  }, 0);
}

function effectiveFailedItems(payload: JobCenterPayload | null): JobCenterDetail[] {
  if (!payload) {
    return [];
  }
  if (payload.failed_items?.length > 0) {
    return payload.failed_items;
  }
  return payload.items.flatMap((item) =>
    item.details.filter((detail) => detail.status === "failed"),
  );
}

function hasRetryableFailures(payload: JobCenterPayload | null): boolean {
  if (!payload) {
    return false;
  }
  return payload.items.some(hasFailedJobItem) || (payload.failed_items?.length ?? 0) > 0;
}

function Metric({ label, value }: { label: string; value: number }) {
  return (
    <div className="grid gap-1 rounded-md border bg-card px-3 py-2">
      <dt className="text-xs uppercase text-muted-foreground">{label}</dt>
      <dd className="text-lg font-semibold">{value}</dd>
    </div>
  );
}
