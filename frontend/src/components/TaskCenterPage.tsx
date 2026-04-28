import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";

import { normalizeLocale } from "../i18n/locale";
import { formatUnixTimestamp } from "../lib/formatters";
import type { TaskCenterFilter, TaskCenterPayload } from "../types";

interface TaskCenterPageProps {
  filter: TaskCenterFilter;
  isLoading: boolean;
  isActionPending?: boolean;
  errorMessage?: string | null;
  payload: TaskCenterPayload | null;
  onFilterChange: (filter: TaskCenterFilter) => void;
  onRetryFailedTasks?: () => void;
  onClearFailedTasks?: () => void;
}

const filterButtonClassName =
  "inline-flex min-h-8 items-center rounded-md border px-3 text-sm font-medium transition-colors hover:bg-muted";

export function TaskCenterPage({
  filter,
  isLoading,
  isActionPending = false,
  errorMessage = null,
  payload,
  onFilterChange,
  onRetryFailedTasks,
  onClearFailedTasks,
}: TaskCenterPageProps) {
  const { i18n, t } = useTranslation();
  const currentLocale = normalizeLocale(i18n.language);
  const filterOptions: Array<{ value: TaskCenterFilter; label: string }> = [
    { value: "all", label: t("tasks.filters.all") },
    { value: "running", label: t("tasks.filters.running") },
    { value: "failed", label: t("tasks.filters.failed") },
  ];

  return (
    <section className="grid gap-4">
      <header className="grid gap-3">
        {payload ? (
          <div className="flex flex-wrap items-center justify-between gap-3">
            <p className="text-sm text-muted-foreground">
              {t("tasks.activeStage", {
                value: formatActiveStageLabel(payload.overview.active_stage_label, t),
              })}
            </p>
          </div>
        ) : null}
        {payload ? (
          <dl className="grid gap-3 md:grid-cols-4">
            <Metric label={t("tasks.overview.running")} value={payload.overview.running_count} />
            <Metric label={t("tasks.overview.pending")} value={payload.overview.pending_count} />
            <Metric label={t("tasks.overview.failed")} value={payload.overview.failed_count} />
            <Metric
              label={t("tasks.overview.completed")}
              value={payload.overview.completed_recent_count}
            />
          </dl>
        ) : null}
      </header>

      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex flex-wrap items-center gap-2">
          {filterOptions.map((option) => (
            <button
              key={option.value}
              aria-pressed={filter === option.value}
              className={`${filterButtonClassName} ${
                filter === option.value ? "border-foreground bg-muted" : "bg-background"
              }`}
              onClick={() => onFilterChange(option.value)}
              type="button"
            >
              {option.label}
            </button>
          ))}
        </div>
        {filter === "failed" && payload && payload.overview.failed_count > 0 ? (
          <div className="flex flex-wrap items-center gap-2">
            {onRetryFailedTasks ? (
              <button
                className={`${filterButtonClassName} bg-background`}
                disabled={isActionPending}
                onClick={onRetryFailedTasks}
                type="button"
              >
                {t("tasks.retryFailed")}
              </button>
            ) : null}
            {onClearFailedTasks ? (
              <button
                className={`${filterButtonClassName} border-red-200 bg-red-50 text-red-700 hover:bg-red-100`}
                disabled={isActionPending}
                onClick={onClearFailedTasks}
                type="button"
              >
                {t("tasks.clearFailed")}
              </button>
            ) : null}
          </div>
        ) : null}
      </div>

      {isLoading ? <p className="text-sm text-muted-foreground">{t("tasks.loading")}</p> : null}
      {!isLoading && errorMessage ? <p className="text-sm text-destructive">{errorMessage}</p> : null}
      {!isLoading && !errorMessage && payload ? (
        payload.items.length > 0 ? (
          <div className="overflow-x-auto rounded-md border">
            <table className="min-w-[1180px] w-full border-separate border-spacing-0 text-sm">
              <thead>
                <tr className="border-b bg-muted/30 text-left text-xs uppercase tracking-wide text-muted-foreground">
                  <Th className="min-w-[220px]">{t("tasks.task")}</Th>
                  <Th className="min-w-[160px]">{t("tasks.type")}</Th>
                  <Th className="min-w-[140px]">{t("tasks.status")}</Th>
                  <Th className="min-w-[240px]">{t("tasks.details")}</Th>
                  <Th className="min-w-[180px]">{t("tasks.updatedAt")}</Th>
                  <Th className="min-w-[320px]">{t("tasks.lastError")}</Th>
                </tr>
              </thead>
              <tbody>
                {payload.items.map((item) => (
                  <tr key={item.task_id} className="border-b align-top last:border-b-0">
                    <Td className="min-w-[220px]">
                      <div className="grid gap-1">
                        <div className="font-medium text-foreground">{item.repository_full_name ?? t("tasks.repositoryFallback")}</div>
                        <div className="text-xs text-muted-foreground">{item.task_kind}</div>
                      </div>
                    </Td>
                    <Td className="min-w-[160px]">{item.task_label}</Td>
                    <Td className="min-w-[140px]">{statusLabel(item.status, t)}</Td>
                    <Td className="min-w-[240px]">
                      <div className="grid gap-1">
                        <div className="text-xs text-muted-foreground">
                          {item.task_detail}
                        </div>
                      </div>
                    </Td>
                    <Td className="min-w-[180px]">
                      {formatUnixTimestamp(item.updated_at_ts, currentLocale)}
                    </Td>
                    <Td className="min-w-[320px]">
                      <span className={item.last_error ? "text-destructive" : "text-muted-foreground"}>
                        {item.last_error ?? t("tasks.noError")}
                      </span>
                    </Td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        ) : (
          <div className="rounded-md border border-dashed bg-muted/20 px-4 py-8 text-center">
            <div className="grid gap-2">
              <p className="text-base font-medium text-foreground">{t("tasks.emptyTitle")}</p>
              <p className="text-sm text-muted-foreground">{t("tasks.emptyDescription")}</p>
            </div>
          </div>
        )
      ) : null}

      {!isLoading && !errorMessage && !payload ? (
        <p className="text-sm text-muted-foreground">{t("tasks.empty")}</p>
      ) : null}
    </section>
  );
}

function Metric({ label, value }: { label: string; value: number }) {
  return (
    <div className="grid gap-1 rounded-md border bg-card px-3 py-2">
      <dt className="text-xs uppercase tracking-wide text-muted-foreground">{label}</dt>
      <dd className="text-lg font-semibold">{value}</dd>
    </div>
  );
}

function Th({ children, className }: { children: string; className?: string }) {
  return <th className={`border-b px-3 py-2 font-medium ${className ?? ""}`.trim()}>{children}</th>;
}

function Td({ children, className }: { children: ReactNode; className?: string }) {
  return (
    <td className={`border-b px-3 py-3 align-top last:border-b-0 ${className ?? ""}`.trim()}>
      {children}
    </td>
  );
}

function statusLabel(status: TaskCenterPayload["items"][number]["status"], t: (key: string) => string) {
  return t(`tasks.statuses.${status}`);
}

function formatActiveStageLabel(value: string, t: (key: string) => string): string {
  switch (value) {
    case "Running":
      return t("tasks.overview.running");
    case "Pending":
      return t("tasks.overview.pending");
    case "Failed":
      return t("tasks.overview.failed");
    case "Recent Completed":
      return t("tasks.overview.completed");
    case "Idle":
      return t("tasks.activeStages.idle");
    default:
      return value;
  }
}
