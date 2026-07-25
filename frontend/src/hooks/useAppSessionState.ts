import { useCallback, useEffect, useState } from "react";

import { getDashboard, getSettings } from "../lib/api";
import { getErrorMessage } from "../lib/errors";
import type { DashboardPayload, SettingsPayload } from "../types";

export type MessageDescriptor = {
  key: string;
  values?: Record<string, number | string>;
};

const emptyDashboard: DashboardPayload = {
  collections_count: 0,
  repositories_count: 0,
  failed_tasks_count: 0,
  running_repositories_count: 0,
  pending_repositories_count: 0,
  failed_repositories_count: 0,
  recent_completed_tasks_count: 0,
  total_tokens: 0,
  estimated_cost_usd: 0,
  github_login: null,
  last_synced_at_ts: null,
};

const demoSettings: SettingsPayload = {
  github_configured: false,
  github_authorization_state: "disconnected",
  chat_provider: null,
  chat_model: null,
  chat_api_key_set: false,
  embedding_api_key_set: false,
  chat_configured: false,
  chat_base_url: null,
  embedding_provider: null,
  embedding_model: null,
  embedding_configured: false,
  local_embedding_ready: false,
  embedding_base_url: null,
  active_embedding_provider: null,
  active_embedding_model: null,
  input_price_per_million: null,
  output_price_per_million: null,
  local_credentials_notice:
    "Credentials are stored locally on this machine and are not uploaded to an application backend.",
  storage_usage: {
    sqlite_bytes: 0,
    vector_bytes: 0,
    total_bytes: 0,
    calculated_at: 1_745_366_400,
  },
  vector_index: {
    status: "missing",
    embedding_provider: null,
    embedding_model: null,
    indexed_repositories: 0,
    total_repositories: 0,
    last_error: null,
  },
  embedding_search: {
    desired_provider: null,
    desired_model: null,
    active_provider: null,
    active_model: null,
    desired_index: {
      status: "missing",
      embedding_provider: null,
      embedding_model: null,
      indexed_repositories: 0,
      total_repositories: 0,
      last_error: null,
    },
    active_index: {
      status: "missing",
      embedding_provider: null,
      embedding_model: null,
      indexed_repositories: 0,
      total_repositories: 0,
      last_error: null,
    },
    active_search_available: false,
    search_provider: null,
    search_model: null,
    search_unavailable_reason: "no_active_embedding_model",
    pending_promotion: false,
  },
};

interface UseAppSessionStateOptions {
  tauriRuntime: boolean;
}

export function useAppSessionState({ tauriRuntime }: UseAppSessionStateOptions) {
  const [settings, setSettings] = useState<SettingsPayload>(demoSettings);
  const [dashboard, setDashboard] = useState<DashboardPayload>(emptyDashboard);
  const [currentStage, setCurrentStage] = useState<MessageDescriptor>({
    key: "app.homeShellReady",
  });
  const [statusMessage, setStatusMessage] = useState<MessageDescriptor | string | null>({
    key: "app.homeShellStatus",
  });
  const [isInitialSessionLoading, setIsInitialSessionLoading] = useState(true);

  useEffect(() => {
    if (!tauriRuntime) {
      setCurrentStage({ key: "app.connectGithubPrompt" });
      setStatusMessage(null);
      setIsInitialSessionLoading(false);
      return;
    }

    let cancelled = false;

    void (async () => {
      try {
        const [nextSettings, nextDashboard] = await Promise.all([getSettings(), getDashboard()]);
        if (cancelled) {
          return;
        }
        setSettings(nextSettings);
        setDashboard(nextDashboard);
        setCurrentStage(
          nextSettings.github_configured
            ? { key: "app.githubConnected" }
            : { key: "app.connectGithubPrompt" },
        );
        setStatusMessage(null);
      } catch (error) {
        if (cancelled) {
          return;
        }
        setCurrentStage({ key: "app.failedToLoadSettings" });
        setStatusMessage(getErrorMessage(error));
      } finally {
        if (!cancelled) {
          setIsInitialSessionLoading(false);
        }
      }
    })();

    return () => {
      cancelled = true;
    };
  }, [tauriRuntime]);

  const refreshLocalState = useCallback(async () => {
    if (!tauriRuntime) {
      return null;
    }

    const [nextSettings, nextDashboard] = await Promise.all([getSettings(), getDashboard()]);
    setSettings(nextSettings);
    setDashboard(nextDashboard);
    return nextSettings;
  }, [tauriRuntime]);

  const resetDashboard = useCallback(() => {
    setDashboard(emptyDashboard);
  }, []);

  return {
    currentStage,
    dashboard,
    isInitialSessionLoading,
    refreshLocalState,
    resetDashboard,
    setCurrentStage,
    setDashboard,
    setSettings,
    setStatusMessage,
    settings,
    statusMessage,
  };
}
