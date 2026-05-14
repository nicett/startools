import { useCallback, useState } from "react";

import type { JobCenterPageFilter } from "../components/JobCenterPage";
import { getJobCenter, retryFailedJobs, retryJobItems } from "../lib/api";
import { getErrorMessage } from "../lib/errors";
import type { JobCenterPayload } from "../types";

type StatusMessage = string | {
  key: string;
  values?: Record<string, number | string>;
} | null;

type UseJobCenterStateInput = {
  onRefreshActivityCenter: () => Promise<unknown>;
  onRefreshLocalState: () => Promise<unknown>;
  onStatusMessage: (message: StatusMessage) => void;
  tauriRuntime: boolean;
};

export function useJobCenterState({
  onRefreshActivityCenter,
  onRefreshLocalState,
  onStatusMessage,
  tauriRuntime,
}: UseJobCenterStateInput) {
  const [jobCenterFilter, setJobCenterFilter] = useState<JobCenterPageFilter>("all");
  const [jobCenterPayload, setJobCenterPayload] = useState<JobCenterPayload | null>(null);
  const [isRetryingFailedJobs, setIsRetryingFailedJobs] = useState(false);

  const refreshJobCenter = useCallback(async () => {
    if (!tauriRuntime) {
      setJobCenterPayload(null);
      return null;
    }

    const payload = await getJobCenter();
    setJobCenterPayload(payload);
    return payload;
  }, [tauriRuntime]);

  const handleRetryFailedJobs = useCallback(async () => {
    if (!tauriRuntime || isRetryingFailedJobs) {
      return;
    }

    setIsRetryingFailedJobs(true);
    onStatusMessage(null);
    try {
      const result = await retryFailedJobs();
      await Promise.all([refreshJobCenter(), onRefreshLocalState()]);
      void onRefreshActivityCenter();
      onStatusMessage({
        key: "app.retryFailedJobsStatus",
        values: { count: result.affected_count },
      });
    } catch (error) {
      onStatusMessage(getErrorMessage(error));
    } finally {
      setIsRetryingFailedJobs(false);
    }
  }, [
    isRetryingFailedJobs,
    onRefreshActivityCenter,
    onRefreshLocalState,
    onStatusMessage,
    refreshJobCenter,
    tauriRuntime,
  ]);

  const handleRetrySelectedJobItems = useCallback(
    async (itemIds: string[]) => {
      if (!tauriRuntime || isRetryingFailedJobs || itemIds.length === 0) {
        return;
      }

      setIsRetryingFailedJobs(true);
      onStatusMessage(null);
      try {
        const result = await retryJobItems({ item_ids: itemIds });
        await Promise.all([refreshJobCenter(), onRefreshLocalState()]);
        void onRefreshActivityCenter();
        onStatusMessage({
          key: "app.retrySelectedJobsStatus",
          values: { count: result.affected_count },
        });
      } catch (error) {
        onStatusMessage(getErrorMessage(error));
      } finally {
        setIsRetryingFailedJobs(false);
      }
    },
    [
      isRetryingFailedJobs,
      onRefreshActivityCenter,
      onRefreshLocalState,
      onStatusMessage,
      refreshJobCenter,
      tauriRuntime,
    ],
  );

  const clearJobCenter = useCallback(() => {
    setJobCenterPayload(null);
  }, []);

  return {
    clearJobCenter,
    handleRetryFailedJobs,
    handleRetrySelectedJobItems,
    isRetryingFailedJobs,
    jobCenterFilter,
    jobCenterPayload,
    refreshJobCenter,
    setJobCenterFilter,
  };
}
