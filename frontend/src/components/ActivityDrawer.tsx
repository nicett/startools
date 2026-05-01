import { X } from "lucide-react";
import { useTranslation } from "react-i18next";

import type {
  ActivityActionTarget,
  ActivityCenterPayload,
  ActivityItem,
  JobCenterItem,
  JobCenterPayload,
  JobStatus,
} from "../types";

interface ActivityDrawerProps {
  open: boolean;
  jobPayload?: JobCenterPayload | null;
  payload: ActivityCenterPayload | null;
  onClose: () => void;
  onNavigate: (target: ActivityActionTarget, filter: string | null) => void;
}

export function ActivityDrawer({
  open,
  jobPayload,
  payload,
  onClose,
  onNavigate,
}: ActivityDrawerProps) {
  const { t } = useTranslation();

  if (!open) {
    return null;
  }
  const jobItems = visibleJobItems(jobPayload);
  const hasLoadedJobCenter = jobPayload !== undefined && jobPayload !== null;
  const shouldShowLegacyItems = !hasLoadedJobCenter && jobItems.length === 0;
  const updatedAt = jobPayload?.items[0]?.updated_at_ts ?? payload?.updated_at_ts ?? null;

  return (
    <aside
      aria-label={t("activity.drawerTitle")}
      className="fixed inset-y-0 right-0 z-40 grid w-full max-w-md grid-rows-[auto_1fr] border-l bg-background shadow-2xl"
      role="dialog"
    >
      <header className="flex items-center justify-between border-b px-4 py-3">
        <div>
          <h2 className="text-base font-semibold">{t("activity.drawerTitle")}</h2>
          <p className="text-xs text-muted-foreground">
            {updatedAt !== null
              ? t("activity.updated", { timestamp: updatedAt })
              : t("activity.loading")}
          </p>
        </div>
        <button className="rounded-md border px-2 py-1 text-sm" onClick={onClose} type="button">
          <X className="h-4 w-4" />
          <span className="sr-only">{t("activity.close")}</span>
        </button>
      </header>

      <div className="overflow-y-auto p-4">
        {jobItems.length === 0 && payload?.embedding ? (
          <section className="mb-3 rounded-md border bg-muted/30 p-3 text-sm">
            <h3 className="font-semibold">{t("activity.embedding.title")}</h3>
            <p className="mt-1 text-muted-foreground">
              {t("activity.embedding.current", {
                model: payload.embedding.search_model ?? t("settings.notConfigured"),
              })}
            </p>
            {payload.embedding.pending_promotion ? (
              <p className="mt-1 text-muted-foreground">
                {t("activity.embedding.switching", {
                  model: payload.embedding.desired_model ?? t("settings.notConfigured"),
                })}
              </p>
            ) : null}
            {payload.embedding.progress ? (
              <p className="mt-1 text-muted-foreground">{payload.embedding.progress.label}</p>
            ) : null}
          </section>
        ) : null}
        {jobItems.length > 0 ? (
          <div className="grid gap-3">
            {jobItems.map((item) => (
              <JobCard key={item.job_id} item={item} />
            ))}
          </div>
        ) : null}
        {shouldShowLegacyItems && payload && payload.items.length > 0 ? (
          <div className="grid gap-3">
            {payload.items.map((item) => (
              <ActivityCard key={item.id} item={item} onNavigate={onNavigate} />
            ))}
          </div>
        ) : null}
        {jobItems.length === 0 && (!payload || payload.items.length === 0) ? (
          <p className="rounded-md border border-dashed p-4 text-sm text-muted-foreground">
            {t("activity.empty")}
          </p>
        ) : null}
      </div>
    </aside>
  );
}

function JobCard({ item }: { item: JobCenterItem }) {
  const { t } = useTranslation();
  const progressPercent = item.progress
    ? Math.min(100, Math.floor((item.progress.completed / Math.max(item.progress.total, 1)) * 100))
    : 0;

  return (
    <article className="grid gap-2 rounded-md border bg-card p-3 text-sm">
      <div className="flex items-start justify-between gap-3">
        <div>
          <h3 className="font-semibold">{item.title}</h3>
          <p className="mt-1 text-xs text-muted-foreground">
            {t(`activity.status.${item.status}`, { defaultValue: item.status })}
          </p>
        </div>
        <span
          className={`rounded-full border px-2 py-0.5 text-xs ${jobStatusClassName(item.status)}`}
        >
          {t(`activity.kind.${item.kind}`, { defaultValue: item.kind })}
        </span>
      </div>
      <p className="text-sm text-muted-foreground">{item.error ?? item.message}</p>
      {item.progress ? (
        <div className="grid gap-1">
          <div className="flex justify-between text-xs text-muted-foreground">
            <span>{item.progress.label}</span>
            <span>{progressPercent}%</span>
          </div>
          <div className="h-1.5 overflow-hidden rounded-full bg-muted">
            <div className="h-1.5 rounded-full bg-primary" style={{ width: `${progressPercent}%` }} />
          </div>
        </div>
      ) : null}
    </article>
  );
}

function ActivityCard({
  item,
  onNavigate,
}: {
  item: ActivityItem;
  onNavigate: (target: ActivityActionTarget, filter: string | null) => void;
}) {
  const { t } = useTranslation();
  const progressPercent = item.progress
    ? Math.min(100, Math.floor((item.progress.completed / Math.max(item.progress.total, 1)) * 100))
    : 0;

  return (
    <article className="grid gap-2 rounded-md border bg-card p-3 text-sm">
      <div className="flex items-start justify-between gap-3">
        <div>
          <h3 className="font-semibold">{item.title}</h3>
          <p className="mt-1 text-xs text-muted-foreground">
            {t(`activity.status.${item.status}`, { defaultValue: item.status })}
          </p>
        </div>
        <span className={`rounded-full border px-2 py-0.5 text-xs ${severityClassName(item.severity)}`}>
          {t(`activity.kind.${item.kind}`, { defaultValue: item.kind })}
        </span>
      </div>
      <p className="text-sm text-muted-foreground">{item.detail}</p>
      {item.progress ? (
        <div className="grid gap-1">
          <div className="flex justify-between text-xs text-muted-foreground">
            <span>{item.progress.label}</span>
            <span>{progressPercent}%</span>
          </div>
          <div className="h-1.5 overflow-hidden rounded-full bg-muted">
            <div className="h-1.5 rounded-full bg-primary" style={{ width: `${progressPercent}%` }} />
          </div>
        </div>
      ) : null}
      {item.action ? (
        <button
          className="justify-self-start rounded-md border px-3 py-1.5 text-sm hover:bg-muted"
          onClick={() => onNavigate(item.action!.target, item.action!.filter)}
          type="button"
        >
          {item.action.label}
        </button>
      ) : null}
    </article>
  );
}

function severityClassName(severity: ActivityItem["severity"]) {
  if (severity === "error") return "border-red-300 bg-red-50 text-red-700";
  if (severity === "warning") return "border-amber-300 bg-amber-50 text-amber-700";
  if (severity === "success") return "border-emerald-300 bg-emerald-50 text-emerald-700";
  return "border-muted-foreground/20 bg-muted/40 text-muted-foreground";
}

function visibleJobItems(payload?: JobCenterPayload | null): JobCenterItem[] {
  if (!payload || (payload.overview.running_count === 0 && payload.overview.failed_count === 0)) {
    return [];
  }

  return payload.items.filter(
    (item) =>
      item.status === "running" ||
      item.status === "pending" ||
      item.status === "waiting" ||
      item.status === "failed",
  );
}

function jobStatusClassName(status: JobStatus) {
  if (status === "failed") return "border-red-300 bg-red-50 text-red-700";
  if (status === "pending" || status === "waiting") {
    return "border-amber-300 bg-amber-50 text-amber-700";
  }
  if (status === "succeeded") return "border-emerald-300 bg-emerald-50 text-emerald-700";
  return "border-muted-foreground/20 bg-muted/40 text-muted-foreground";
}
