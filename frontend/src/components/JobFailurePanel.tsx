import { useTranslation } from "react-i18next";

import { jobStageLabelKey } from "../lib/jobs";
import type { JobCenterDetail } from "../types";

interface JobFailurePanelProps {
  failedItems: JobCenterDetail[];
  selectedItemIds: string[];
  isRetryingFailedJobs: boolean;
  onSelectedItemIdsChange: (itemIds: string[]) => void;
  onRetrySelectedJobItems?: (itemIds: string[]) => void | Promise<void>;
  onRetryFailedJobs?: () => void | Promise<void>;
}

export function JobFailurePanel({
  failedItems,
  selectedItemIds,
  isRetryingFailedJobs,
  onSelectedItemIdsChange,
  onRetrySelectedJobItems,
  onRetryFailedJobs,
}: JobFailurePanelProps) {
  const { t } = useTranslation();
  if (failedItems.length === 0) {
    return null;
  }

  const selectedSet = new Set(selectedItemIds);
  const allSelected =
    failedItems.length > 0 && failedItems.every((item) => selectedSet.has(item.item_id));

  function toggleItem(itemId: string) {
    if (selectedSet.has(itemId)) {
      onSelectedItemIdsChange(selectedItemIds.filter((id) => id !== itemId));
      return;
    }
    onSelectedItemIdsChange([...selectedItemIds, itemId]);
  }

  function toggleAll() {
    onSelectedItemIdsChange(allSelected ? [] : failedItems.map((item) => item.item_id));
  }

  return (
    <section className="grid gap-3 rounded-md border border-destructive/30 bg-destructive/5 px-4 py-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h2 className="text-sm font-semibold">{t("jobs.failurePanel.title")}</h2>
          <p className="text-sm text-muted-foreground">
            {t("jobs.failurePanel.description", { count: failedItems.length })}
          </p>
        </div>
        <div className="flex flex-wrap gap-2">
          <button
            className="min-h-9 rounded-md border bg-background px-3 text-sm font-medium disabled:opacity-60"
            disabled={isRetryingFailedJobs || selectedItemIds.length === 0}
            onClick={() => void onRetrySelectedJobItems?.(selectedItemIds)}
            type="button"
          >
            {t("jobs.retrySelected")}
          </button>
          <button
            className="min-h-9 rounded-md border bg-background px-3 text-sm font-medium disabled:opacity-60"
            disabled={isRetryingFailedJobs}
            onClick={() => void onRetryFailedJobs?.()}
            type="button"
          >
            {t("jobs.retryFailed")}
          </button>
        </div>
      </div>

      <div className="overflow-x-auto rounded-md border bg-background">
        <table className="min-w-[760px] w-full border-separate border-spacing-0 text-sm">
          <thead>
            <tr className="bg-muted/30 text-left text-xs uppercase text-muted-foreground">
              <th className="w-10 border-b px-3 py-2">
                <input
                  aria-label={t("jobs.selectAllFailed")}
                  checked={allSelected}
                  onChange={toggleAll}
                  type="checkbox"
                />
              </th>
              <th className="border-b px-3 py-2">{t("jobs.job")}</th>
              <th className="border-b px-3 py-2">{t("jobs.stage")}</th>
              <th className="border-b px-3 py-2">{t("jobs.attemptsHeader")}</th>
              <th className="border-b px-3 py-2">{t("jobs.error")}</th>
            </tr>
          </thead>
          <tbody>
            {failedItems.map((item) => (
              <tr key={item.item_id}>
                <td className="border-b px-3 py-2">
                  <input
                    aria-label={item.target_label ?? item.target_id}
                    checked={selectedSet.has(item.item_id)}
                    onChange={() => toggleItem(item.item_id)}
                    type="checkbox"
                  />
                </td>
                <td className="border-b px-3 py-2 font-medium">
                  {item.target_label ?? item.target_id}
                </td>
                <td className="border-b px-3 py-2 text-muted-foreground">
                  {t(jobStageLabelKey(item.stage), { defaultValue: item.stage })}
                </td>
                <td className="border-b px-3 py-2">{item.attempt_count}</td>
                <td className="border-b px-3 py-2 text-destructive">
                  {item.error ?? t("jobs.noError")}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </section>
  );
}
