import { AlertTriangle, Database, Sparkles } from "lucide-react";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";

import { workerProgressLabel } from "../lib/jobs";
import type { JobCenterPayload, JobWorkerSummary } from "../types";

interface BackgroundJobSummaryProps {
  payload: JobCenterPayload | null;
  onOpenJobCenter: () => void;
  onOpenFailedJobs: () => void;
}

export function BackgroundJobSummary({
  payload,
  onOpenJobCenter,
  onOpenFailedJobs,
}: BackgroundJobSummaryProps) {
  const { t } = useTranslation();
  const analysis = payload?.workers.find((worker) => worker.kind === "repository_analysis") ?? null;
  const vector = payload?.workers.find((worker) => worker.kind === "embedding_index") ?? null;
  const failedCount = payload?.failed_items.length ?? payload?.overview.failed_count ?? 0;

  return (
    <div className="grid min-w-0 grid-cols-3 gap-1.5">
      <SummaryButton
        icon={<Sparkles className="h-3.5 w-3.5" />}
        label={t("jobs.summary.analysis")}
        value={progressValue(analysis)}
        onClick={onOpenJobCenter}
      />
      <SummaryButton
        icon={<Database className="h-3.5 w-3.5" />}
        label={t("jobs.summary.vector")}
        value={progressValue(vector)}
        onClick={onOpenJobCenter}
      />
      <SummaryButton
        danger={failedCount > 0}
        ariaLabel={t("jobs.openFailed")}
        icon={<AlertTriangle className="h-3.5 w-3.5" />}
        label={t("jobs.summary.failed")}
        value={failedCount.toLocaleString()}
        onClick={onOpenFailedJobs}
      />
    </div>
  );
}

function progressValue(worker: JobWorkerSummary | null): string {
  if (!worker || worker.total_count === 0) {
    return "0 / 0";
  }
  return workerProgressLabel(worker);
}

function SummaryButton({
  danger = false,
  ariaLabel,
  icon,
  label,
  value,
  onClick,
}: {
  danger?: boolean;
  ariaLabel?: string;
  icon: ReactNode;
  label: string;
  value: string;
  onClick: () => void;
}) {
  return (
    <button
      aria-label={ariaLabel ?? `${label} ${value}`}
      className={`min-w-0 rounded border bg-background/70 px-2 py-1 text-left transition-colors hover:bg-background/90 ${
        danger ? "border-destructive/40 text-destructive" : ""
      }`}
      onClick={onClick}
      type="button"
    >
      <span className="flex min-w-0 items-center gap-1.5 text-[0.6875rem] leading-4 text-muted-foreground">
        <span className="shrink-0">{icon}</span>
        <span className="truncate">{label}</span>
      </span>
      <span className="block truncate text-sm font-semibold leading-5">{value}</span>
    </button>
  );
}
