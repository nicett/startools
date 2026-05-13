import { X } from "lucide-react";
import { useRef } from "react";
import { useTranslation } from "react-i18next";

import type { AppLocale } from "../i18n/locale";
import { formatUnixTimestamp } from "../lib/formatters";
import { jobStageLabelKey, workerProgressLabel } from "../lib/jobs";
import { useDrawerA11y } from "../lib/useDrawerA11y";
import type { JobCenterPayload, JobWorkerSummary } from "../types";

interface BackgroundJobsDrawerProps {
  currentLocale: AppLocale;
  isOpen: boolean;
  payload: JobCenterPayload | null;
  onClose: () => void;
  onOpenJobCenter: () => void;
}

export function BackgroundJobsDrawer({
  currentLocale,
  isOpen,
  payload,
  onClose,
  onOpenJobCenter,
}: BackgroundJobsDrawerProps) {
  const { t } = useTranslation();
  const drawerRef = useRef<HTMLElement>(null);
  useDrawerA11y(drawerRef, isOpen, onClose);

  if (!isOpen) {
    return null;
  }

  return (
    <aside
      aria-label={t("jobs.drawer.title")}
      aria-modal="true"
      className="fixed inset-y-0 right-0 z-40 flex w-full max-w-md flex-col border-l bg-background shadow-xl"
      ref={drawerRef}
      role="dialog"
      tabIndex={-1}
    >
      <div className="flex items-center justify-between border-b px-4 py-3">
        <h2 className="text-sm font-semibold">{t("jobs.drawer.title")}</h2>
        <button
          aria-label={t("common.close", { defaultValue: "Close" })}
          className="rounded p-1 hover:bg-muted"
          onClick={onClose}
          type="button"
        >
          <X className="h-4 w-4" />
        </button>
      </div>
      <div className="grid gap-4 overflow-y-auto p-4">
        {(payload?.workers ?? []).map((worker) => (
          <DrawerWorker currentLocale={currentLocale} key={worker.kind} worker={worker} />
        ))}

        <section className="grid gap-2">
          <h3 className="text-xs font-semibold uppercase text-muted-foreground">
            {t("jobs.drawer.recentFailures")}
          </h3>
          {(payload?.failed_items ?? []).slice(0, 5).map((item) => (
            <div className="rounded-md border px-3 py-2 text-sm" key={item.item_id}>
              <div className="font-medium">{item.target_label ?? item.target_id}</div>
              <div className="text-xs text-muted-foreground">
                {t(jobStageLabelKey(item.stage), { defaultValue: item.stage })}
              </div>
              <div className="mt-1 text-xs text-destructive">
                {item.error ?? t("jobs.noError")}
              </div>
            </div>
          ))}
          {(payload?.failed_items.length ?? 0) === 0 ? (
            <p className="text-sm text-muted-foreground">{t("jobs.drawer.noFailures")}</p>
          ) : null}
        </section>

        <button
          className="min-h-9 rounded-md border px-3 text-sm font-medium hover:bg-muted"
          onClick={onOpenJobCenter}
          type="button"
        >
          {t("jobs.openCenter")}
        </button>
      </div>
    </aside>
  );
}

function DrawerWorker({
  currentLocale,
  worker,
}: {
  currentLocale: AppLocale;
  worker: JobWorkerSummary;
}) {
  const { t } = useTranslation();
  return (
    <section className="grid gap-1 rounded-md border px-3 py-2">
      <div className="flex items-center justify-between gap-3">
        <h3 className="text-sm font-semibold">{worker.label}</h3>
        <span className="text-xs text-muted-foreground">{workerProgressLabel(worker)}</span>
      </div>
      <div className="truncate text-sm">
        {worker.current_item?.target_label ?? t("jobs.worker.noCurrentItem")}
      </div>
      <div className="text-xs text-muted-foreground">
        {t(jobStageLabelKey(worker.stage), { defaultValue: worker.stage })}
      </div>
      {worker.updated_at_ts ? (
        <div className="text-xs text-muted-foreground">
          {formatUnixTimestamp(worker.updated_at_ts, currentLocale)}
        </div>
      ) : null}
    </section>
  );
}
