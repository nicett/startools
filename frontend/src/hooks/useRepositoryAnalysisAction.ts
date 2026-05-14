import { useState } from "react";

import { analyzeRepository } from "../lib/api";
import { getErrorMessage } from "../lib/errors";
import type { DashboardPayload, RepositoryDetailPayload } from "../types";

type MessageDescriptor = {
  key: string;
  values?: Record<string, number | string>;
};

type StatusMessage = MessageDescriptor | string | null;

type UseRepositoryAnalysisActionInput = {
  detailRepository: RepositoryDetailPayload | null;
  onCurrentStage: (message: MessageDescriptor) => void;
  onDashboardChanged: (dashboard: DashboardPayload) => void;
  onRefreshActivityCenter: () => Promise<unknown>;
  onReloadBrowseResults: () => void;
  onStatusMessage: (message: StatusMessage) => void;
  tauriRuntime: boolean;
};

export function useRepositoryAnalysisAction({
  detailRepository,
  onCurrentStage,
  onDashboardChanged,
  onRefreshActivityCenter,
  onReloadBrowseResults,
  onStatusMessage,
  tauriRuntime,
}: UseRepositoryAnalysisActionInput) {
  const [isAnalyzingRepository, setIsAnalyzingRepository] = useState(false);

  async function handleAnalyzeRepository() {
    if (!detailRepository) {
      return;
    }

    if (!tauriRuntime) {
      onStatusMessage({ key: "app.syncDesktopOnly" });
      return;
    }

    const repositoryId = detailRepository.id;
    setIsAnalyzingRepository(true);
    onCurrentStage({
      key: "app.queueingRepositoryAnalysis",
      values: { name: detailRepository.full_name },
    });
    onStatusMessage(null);

    try {
      const result = await analyzeRepository(repositoryId);
      onDashboardChanged(result.dashboard);
      void onRefreshActivityCenter();
      if (result.repository_full_name) {
        onCurrentStage({
          key: result.analyzed ? "app.repositoryAnalysisComplete" : "app.repositoryAnalysisQueued",
          values: { name: result.repository_full_name },
        });
        onStatusMessage(result.summary ?? result.message);
      } else {
        onCurrentStage({ key: "app.noRepositoriesToAnalyze" });
        onStatusMessage(result.message);
      }
      onReloadBrowseResults();
    } catch (error) {
      onCurrentStage({ key: "app.repositoryAnalysisFailed" });
      onStatusMessage(getErrorMessage(error));
    } finally {
      setIsAnalyzingRepository(false);
    }
  }

  return {
    handleAnalyzeRepository,
    isAnalyzingRepository,
  };
}
