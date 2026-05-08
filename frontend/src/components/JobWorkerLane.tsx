import { Database, Sparkles } from "lucide-react";
import { useTranslation } from "react-i18next";

import type { AppLocale } from "../i18n/locale";
import { formatUnixTimestamp } from "../lib/formatters";
import { jobStageLabelKey, workerProgressLabel } from "../lib/jobs";
import type { JobWorkerSummary } from "../types";

interface JobWorkerLaneProps {
  currentLocale: AppLocale;
  worker: JobWorkerSummary;
}

export function JobWorkerLane({ currentLocale, worker }: JobWorkerLaneProps) {
  const { t } = useTranslation();
  const Icon = worker.kind === "embedding_index" ? Database : Sparkles;

  return (
    <section className="grid gap-3 rounded-md border bg-card px-4 py-3">
      <div className="flex items-start justify-between gap-3">
        <div className="min-w-0">
          <h2 className="flex items-center gap-2 text-sm font-semibold">
            <Icon className="h-4 w-4" />
            <span>{worker.label}</span>
          </h2>
          <p className="mt-1 truncate text-sm text-muted-foreground">
            {worker.current_item?.target_label ?? t("jobs.worker.noCurrentItem")}
          </p>
        </div>
        <span className="rounded-md border px-2 py-0.5 text-xs">
          {t(`activity.status.${worker.status}`, { defaultValue: worker.status })}
        </span>
      </div>

      <div className="grid gap-1 text-sm">
        <div className="font-medium">{workerProgressLabel(worker)}</div>
        <div className="text-muted-foreground">
          {t(jobStageLabelKey(worker.stage), { defaultValue: worker.stage })}
        </div>
        <div className="text-xs text-muted-foreground">
          {worker.updated_at_ts
            ? t("jobs.worker.lastUpdate", {
                value: formatUnixTimestamp(worker.updated_at_ts, currentLocale),
              })
            : t("jobs.worker.noCurrentItem")}
        </div>
      </div>

      <dl className="grid grid-cols-4 gap-2 text-xs">
        <LaneCount label={t("jobs.countLabels.queued")} value={worker.queued_count} />
        <LaneCount label={t("jobs.countLabels.running")} value={worker.running_count} />
        <LaneCount label={t("jobs.countLabels.failed")} value={worker.failed_count} />
        <LaneCount label={t("jobs.countLabels.done")} value={worker.succeeded_count} />
      </dl>
    </section>
  );
}

function LaneCount({ label, value }: { label: string; value: number }) {
  return (
    <div className="min-w-0 rounded border bg-background/70 px-2 py-1">
      <dt className="truncate text-muted-foreground">{label}</dt>
      <dd className="font-semibold">{value}</dd>
    </div>
  );
}
