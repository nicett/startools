import { Activity, AlertTriangle } from "lucide-react";
import { useTranslation } from "react-i18next";

import type {
  ActivityCenterPayload,
  ActivityProgress,
  JobCenterItem,
  JobCenterPayload,
} from "../types";

interface ActivityIndicatorProps {
  jobPayload?: JobCenterPayload | null;
  payload: ActivityCenterPayload | null;
  onOpenActivityCenter: () => void;
}

interface IndicatorState {
  activeCount: number;
  failedCount: number;
  primaryLabel: string | null;
  primaryProgress: ActivityProgress | null;
}

export function ActivityIndicator({
  jobPayload,
  payload,
  onOpenActivityCenter,
}: ActivityIndicatorProps) {
  const { t } = useTranslation();
  const indicator =
    jobPayload !== undefined && jobPayload !== null
      ? indicatorStateFromJobCenter(jobPayload)
      : indicatorStateFromActivity(payload);
  if (!indicator || (indicator.activeCount === 0 && indicator.failedCount === 0)) {
    return null;
  }

  const { activeCount, failedCount } = indicator;
  const primaryLabel = indicator.primaryLabel ?? t("activity.idle");
  const primaryProgress = activeCount > 0 ? indicator.primaryProgress : null;
  const hasAttention = activeCount > 0 || failedCount > 0;
  const toneClassName =
    failedCount > 0 && activeCount === 0
      ? "border-destructive/40 bg-destructive/10 text-destructive"
      : failedCount > 0
        ? "border-warning/40 bg-warning/10 text-warning"
        : "bg-background/70";
  const progressPercent = primaryProgress
    ? Math.min(100, Math.floor((primaryProgress.completed / Math.max(primaryProgress.total, 1)) * 100))
    : 0;

  return (
    <button
      aria-label={t("activity.open")}
      className={`grid min-h-9 w-full min-w-[13rem] gap-1 rounded-md border px-3 py-2 text-left text-xs transition-colors hover:bg-background/80 sm:w-auto ${toneClassName}`}
      onClick={onOpenActivityCenter}
      type="button"
    >
      <span className="flex items-center justify-between gap-2">
        <span className="inline-flex min-w-0 items-center gap-1.5">
          {failedCount > 0 ? (
            <AlertTriangle className="h-3.5 w-3.5 shrink-0" />
          ) : (
            <Activity className="h-3.5 w-3.5 shrink-0" />
          )}
          <span className="truncate font-medium">{primaryLabel}</span>
        </span>
        <span className="shrink-0 text-muted-foreground">
          {hasAttention ? (
            <span className="inline-flex items-center gap-2">
              {activeCount > 0 ? (
                <span>{t("activity.activeCount", { count: activeCount })}</span>
              ) : null}
              {failedCount > 0 ? (
                <span>{t("activity.failedCount", { count: failedCount })}</span>
              ) : null}
            </span>
          ) : (
            t("activity.none")
          )}
        </span>
      </span>
      {primaryProgress ? (
        <span className="grid gap-1">
          <span className="text-muted-foreground">{primaryProgress.label}</span>
          <span className="h-1.5 overflow-hidden rounded-full bg-muted">
            <span
              className="block h-1.5 rounded-full bg-primary"
              style={{ width: `${progressPercent}%` }}
            />
          </span>
        </span>
      ) : null}
    </button>
  );
}

function indicatorStateFromJobCenter(payload?: JobCenterPayload | null): IndicatorState | null {
  if (!payload || (payload.overview.running_count === 0 && payload.overview.failed_count === 0)) {
    return null;
  }

  const primaryJob = primaryJobItem(payload.items);
  return {
    activeCount: payload.overview.running_count,
    failedCount: payload.overview.failed_count,
    primaryLabel: primaryJob?.title ?? null,
    primaryProgress: primaryJob?.progress ?? null,
  };
}

function indicatorStateFromActivity(payload: ActivityCenterPayload | null): IndicatorState | null {
  if (!payload) {
    return null;
  }

  return {
    activeCount: payload.summary.active_count,
    failedCount: payload.summary.failed_count,
    primaryLabel: payload.summary.primary_label,
    primaryProgress: payload.summary.primary_progress,
  };
}

function primaryJobItem(items: JobCenterItem[]): JobCenterItem | null {
  return (
    items.find((item) => item.status === "running") ??
    items.find((item) => item.status === "pending" || item.status === "waiting") ??
    items.find((item) => item.status === "failed") ??
    null
  );
}
