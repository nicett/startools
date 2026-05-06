import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";

import { normalizeLocale } from "../i18n/locale";
import { formatUnixTimestamp } from "../lib/formatters";
import type { JobCenterItem, JobCenterPayload, JobStatus } from "../types";

export type JobCenterPageFilter = "all" | "running" | "failed";

interface JobCenterPageProps {
  filter: JobCenterPageFilter;
  payload: JobCenterPayload | null;
  onFilterChange: (filter: JobCenterPageFilter) => void;
}

const filterButtonClassName =
  "inline-flex min-h-8 items-center rounded-md border px-3 text-sm font-medium transition-colors hover:bg-muted";

export function JobCenterPage({ filter, payload, onFilterChange }: JobCenterPageProps) {
  const { i18n, t } = useTranslation();
  const currentLocale = normalizeLocale(i18n.language);
  const filteredItems = filterJobItems(payload?.items ?? [], filter);

  return (
    <section className="grid gap-4">
      {payload ? (
        <dl className="grid gap-3 md:grid-cols-3">
          <Metric label={t("jobs.overview.running")} value={payload.overview.running_count} />
          <Metric label={t("jobs.overview.failed")} value={payload.overview.failed_count} />
          <Metric
            label={t("jobs.overview.completed")}
            value={payload.overview.completed_recent_count}
          />
        </dl>
      ) : null}

      <div className="flex flex-wrap items-center gap-2">
        {(["all", "running", "failed"] as const).map((option) => (
          <button
            key={option}
            aria-pressed={filter === option}
            className={`${filterButtonClassName} ${
              filter === option ? "border-foreground bg-muted" : "bg-background"
            }`}
            onClick={() => onFilterChange(option)}
            type="button"
          >
            {t(`jobs.filters.${option}`)}
          </button>
        ))}
      </div>

      {payload ? (
        filteredItems.length > 0 ? (
          <div className="overflow-x-auto rounded-md border">
            <table className="min-w-[1040px] w-full border-separate border-spacing-0 text-sm">
              <thead>
                <tr className="border-b bg-muted/30 text-left text-xs uppercase tracking-wide text-muted-foreground">
                  <Th className="min-w-[220px]">{t("jobs.job")}</Th>
                  <Th className="min-w-[150px]">{t("jobs.kind")}</Th>
                  <Th className="min-w-[130px]">{t("jobs.status")}</Th>
                  <Th className="min-w-[260px]">{t("jobs.message")}</Th>
                  <Th className="min-w-[160px]">{t("jobs.progress")}</Th>
                  <Th className="min-w-[180px]">{t("jobs.updatedAt")}</Th>
                  <Th className="min-w-[240px]">{t("jobs.error")}</Th>
                </tr>
              </thead>
              <tbody>
                {filteredItems.map((item) => (
                  <tr key={item.job_id} className="align-top">
                    <Td className="min-w-[220px]">
                      <div className="grid gap-1">
                        <div className="font-medium text-foreground">{item.title}</div>
                        <div className="text-xs text-muted-foreground">{item.stage}</div>
                      </div>
                    </Td>
                    <Td className="min-w-[150px]">
                      {t(`activity.kind.${item.kind}`, { defaultValue: item.kind })}
                    </Td>
                    <Td className="min-w-[130px]">{statusLabel(item.status, t)}</Td>
                    <Td className="min-w-[260px]">
                      <span className="text-muted-foreground">{item.message ?? t("jobs.noMessage")}</span>
                    </Td>
                    <Td className="min-w-[160px]">{item.progress?.label ?? t("jobs.noProgress")}</Td>
                    <Td className="min-w-[180px]">
                      {formatUnixTimestamp(item.updated_at_ts, currentLocale)}
                    </Td>
                    <Td className="min-w-[240px]">
                      <span className={item.error ? "text-destructive" : "text-muted-foreground"}>
                        {item.error ?? t("jobs.noError")}
                      </span>
                    </Td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        ) : (
          <div className="rounded-md border border-dashed bg-muted/20 px-4 py-8 text-center">
            <p className="text-base font-medium text-foreground">{t("jobs.emptyTitle")}</p>
            <p className="mt-1 text-sm text-muted-foreground">{t("jobs.emptyDescription")}</p>
          </div>
        )
      ) : (
        <p className="text-sm text-muted-foreground">{t("jobs.loading")}</p>
      )}
    </section>
  );
}

function filterJobItems(items: JobCenterItem[], filter: JobCenterPageFilter): JobCenterItem[] {
  if (filter === "failed") {
    return items.filter((item) => item.status === "failed");
  }
  if (filter === "running") {
    return items.filter((item) =>
      item.status === "pending" || item.status === "running" || item.status === "waiting"
    );
  }
  return items;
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

function statusLabel(status: JobStatus, t: (key: string, values?: Record<string, string>) => string) {
  return t(`activity.status.${status}`, { defaultValue: status });
}
