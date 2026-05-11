import { Fragment, type ReactNode, useEffect, useState } from "react";
import { ChevronDown, ChevronRight } from "lucide-react";
import { useTranslation } from "react-i18next";

import type { AppLocale } from "../i18n/locale";
import { formatUnixTimestamp } from "../lib/formatters";
import { filterJobItems, jobStageLabelKey } from "../lib/jobs";
import type { JobCenterItem, JobCenterPageFilter, JobStatus } from "../types";

interface JobItemsTableProps {
  currentLocale: AppLocale;
  emptyDescription?: string;
  emptyTitle?: string;
  filter: JobCenterPageFilter;
  items: JobCenterItem[];
}

export function JobItemsTable({
  currentLocale,
  emptyDescription,
  emptyTitle,
  filter,
  items,
}: JobItemsTableProps) {
  const { t } = useTranslation();
  const [expandedIds, setExpandedIds] = useState<string[]>([]);
  const filteredItems = filterJobItems(items, filter);

  useEffect(() => {
    setExpandedIds((current) => {
      const defaults = items
        .filter((item) => item.details.some((detail) => detail.status === "failed"))
        .map((item) => item.job_id);
      return Array.from(new Set([...current, ...defaults]));
    });
  }, [items]);

  function toggleExpanded(jobId: string) {
    setExpandedIds((current) =>
      current.includes(jobId) ? current.filter((id) => id !== jobId) : [...current, jobId],
    );
  }

  if (filteredItems.length === 0) {
    return (
      <div className="rounded-md border border-dashed bg-muted/20 px-4 py-8 text-center">
        <p className="text-base font-medium text-foreground">
          {emptyTitle ?? t("jobs.emptyTitle")}
        </p>
        <p className="mt-1 text-sm text-muted-foreground">
          {emptyDescription ?? t("jobs.emptyDescription")}
        </p>
      </div>
    );
  }

  return (
    <div className="overflow-x-auto rounded-md border">
      <table className="min-w-[1120px] w-full border-separate border-spacing-0 text-sm">
        <thead>
          <tr className="border-b bg-muted/30 text-left text-xs uppercase text-muted-foreground">
            <Th className="w-12">{t("jobs.expand")}</Th>
            <Th className="min-w-[220px]">{t("jobs.job")}</Th>
            <Th className="min-w-[140px]">{t("jobs.kind")}</Th>
            <Th className="min-w-[120px]">{t("jobs.status")}</Th>
            <Th className="min-w-[240px]">{t("jobs.message")}</Th>
            <Th className="min-w-[160px]">{t("jobs.progress")}</Th>
            <Th className="min-w-[170px]">{t("jobs.updatedAt")}</Th>
            <Th className="min-w-[220px]">{t("jobs.error")}</Th>
          </tr>
        </thead>
        <tbody>
          {filteredItems.map((item) => {
            const expanded = expandedIds.includes(item.job_id);
            return (
              <Fragment key={item.job_id}>
                <tr className="align-top">
                  <Td className="w-12">
                    <button
                      aria-label={expanded ? t("jobs.collapse") : t("jobs.expand")}
                      className="rounded p-1 hover:bg-muted"
                      onClick={() => toggleExpanded(item.job_id)}
                      type="button"
                    >
                      {expanded ? (
                        <ChevronDown className="h-4 w-4" />
                      ) : (
                        <ChevronRight className="h-4 w-4" />
                      )}
                    </button>
                  </Td>
                  <Td>
                    <div className="grid gap-1">
                      <div className="font-medium text-foreground">{item.title}</div>
                      <div className="text-xs text-muted-foreground">
                        {t(jobStageLabelKey(item.stage), { defaultValue: item.stage })}
                      </div>
                    </div>
                  </Td>
                  <Td>{t(`activity.kind.${item.kind}`, { defaultValue: item.kind })}</Td>
                  <Td>{statusLabel(item.status, t)}</Td>
                  <Td>
                    <span className="text-muted-foreground">
                      {item.message ?? t("jobs.noMessage")}
                    </span>
                  </Td>
                  <Td>
                    <div className="grid gap-2">
                      <span>{item.progress?.label ?? t("jobs.noProgress")}</span>
                      <JobCounts item={item} />
                    </div>
                  </Td>
                  <Td>{formatUnixTimestamp(item.updated_at_ts, currentLocale)}</Td>
                  <Td>
                    <span className={item.error ? "text-destructive" : "text-muted-foreground"}>
                      {item.error ?? t("jobs.noError")}
                    </span>
                  </Td>
                </tr>
                {expanded ? (
                  <tr>
                    <td className="border-b bg-muted/20 px-3 py-3" colSpan={8}>
                      <ExpandedJob currentLocale={currentLocale} item={item} />
                    </td>
                  </tr>
                ) : null}
              </Fragment>
            );
          })}
        </tbody>
      </table>
    </div>
  );
}

function ExpandedJob({ currentLocale, item }: { currentLocale: AppLocale; item: JobCenterItem }) {
  const { t } = useTranslation();
  const events = [...(item.events ?? [])].sort(
    (left, right) => right.created_at_ts - left.created_at_ts || right.id - left.id,
  );
  return (
    <div className="grid gap-3">
      <div className="grid gap-1 text-xs text-muted-foreground">
        <div>
          <span className="font-medium text-foreground">{t("jobs.jobId")}:</span> {item.job_id}
        </div>
        <div>
          <span className="font-medium text-foreground">{t("jobs.rawStage")}:</span> {item.stage}
        </div>
      </div>
      {events.length > 0 ? (
        <div className="grid gap-2">
          <div className="text-xs font-medium uppercase text-muted-foreground">
            {t("jobs.recentEvents")}
          </div>
          <div className="grid gap-2">
            {events.map((event) => (
              <div className="rounded-md border bg-background px-3 py-2 text-xs" key={event.id}>
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <span className="font-medium text-foreground">
                    {t(jobStageLabelKey(event.stage), { defaultValue: event.stage })}
                  </span>
                  <span className="text-muted-foreground">
                    {formatUnixTimestamp(event.created_at_ts, currentLocale)}
                  </span>
                </div>
                <div className="mt-1 flex flex-wrap items-center gap-2 text-muted-foreground">
                  <span>{statusLabel(event.status, t)}</span>
                  {event.current_count !== null && event.total_count !== null ? (
                    <span>
                      {event.current_count} / {event.total_count}
                    </span>
                  ) : null}
                  {event.item_id ? <span>{event.item_id}</span> : null}
                </div>
                {event.message ? <div className="mt-1 text-foreground">{event.message}</div> : null}
                {event.error ? <div className="mt-1 text-destructive">{event.error}</div> : null}
              </div>
            ))}
          </div>
        </div>
      ) : null}
      {item.details.length > 0 ? (
        <div className="grid gap-2">
          <div className="text-xs font-medium uppercase text-muted-foreground">
            {t("jobs.details")}
          </div>
          {item.details.map((detail) => (
            <div className="grid gap-2 rounded-md border bg-background px-3 py-2 text-xs" key={detail.item_id}>
              <div className="flex flex-wrap items-center justify-between gap-2">
                <span className="font-medium text-foreground">
                  {detail.target_label ?? detail.target_id}
                </span>
                <span className={detail.status === "failed" ? "text-destructive" : "text-muted-foreground"}>
                  {statusLabel(detail.status, t)}
                </span>
              </div>
              <div className="text-muted-foreground">
                {t(jobStageLabelKey(detail.stage), { defaultValue: detail.stage })}
              </div>
              {detail.error ? <div className="text-destructive">{detail.error}</div> : null}
              <div className="grid gap-2 md:grid-cols-2">
                <JsonBlock label={t("jobs.payload")} value={detail.payload_json} />
                <JsonBlock label={t("jobs.result")} value={detail.result_json} />
              </div>
            </div>
          ))}
        </div>
      ) : null}
    </div>
  );
}

function JsonBlock({ label, value }: { label: string; value: unknown }) {
  return (
    <div className="min-w-0">
      <div className="mb-1 font-medium text-muted-foreground">{label}</div>
      <pre className="max-h-40 overflow-auto rounded border bg-muted/30 p-2 text-[0.6875rem] leading-4">
        {JSON.stringify(value, null, 2)}
      </pre>
    </div>
  );
}

function JobCounts({ item }: { item: JobCenterItem }) {
  const { t } = useTranslation();
  const counts = [
    { key: "succeeded", value: item.succeeded_count },
    { key: "failed", value: item.failed_count },
    { key: "running", value: item.running_count },
    { key: "pending", value: item.pending_count },
  ];

  return (
    <div className="flex flex-wrap gap-1.5">
      {counts.map((entry) => (
        <span className="rounded-md border bg-background px-1.5 py-0.5 text-xs text-muted-foreground" key={entry.key}>
          {t(`jobs.counts.${entry.key}`, { count: entry.value })}
        </span>
      ))}
    </div>
  );
}

function Th({ children, className }: { children: string; className?: string }) {
  return <th className={`border-b px-3 py-2 font-medium ${className ?? ""}`.trim()}>{children}</th>;
}

function Td({ children, className }: { children: ReactNode; className?: string }) {
  return (
    <td className={`border-b px-3 py-3 align-top ${className ?? ""}`.trim()}>{children}</td>
  );
}

function statusLabel(status: JobStatus | "idle", t: (key: string, values?: Record<string, string>) => string) {
  return t(`activity.status.${status}`, { defaultValue: status });
}
