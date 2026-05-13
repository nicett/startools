import { type ComponentProps, type ReactNode, useCallback, useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { FolderKanban, ListTodo, Settings2, Sparkles } from "lucide-react";

import { AiFinderPanel } from "./components/AiFinderPanel";
import { ActivityDrawer } from "./components/ActivityDrawer";
import { BackgroundJobsDrawer } from "./components/BackgroundJobsDrawer";
import { RepositoryBrowser } from "./components/RepositoryBrowser";
import { RepositoryDetailPage } from "./components/RepositoryDetailPage";
import { JobCenterPage, type JobCenterPageFilter } from "./components/JobCenterPage";
import { LoginPage } from "./components/LoginPage";
import { SettingsPage } from "./components/SettingsPage";
import { WorkspaceToolbarStatus } from "./components/WorkspaceToolbarStatus";
import { normalizeLocale, persistLocale, type AppLocale } from "./i18n/locale";
import {
  analyzeRepository,
  getActivityCenter,
  getDashboard,
  getJobCenter,
  getLocalEmbeddingModelInstallProgress,
  getLocalEmbeddingModels,
  getRepositoryDetail,
  getSettings,
  hasTauriRuntime,
  listRepositories,
  openExternalUrl,
  purgeCurrentAccountAndSignOut,
  requestGitHubStarSync,
  retryFailedJobs,
  retryJobItems,
  runAiFinder,
  saveSettings,
  signOutCurrentAccount,
  startModelDownload,
  startGitHubLogin,
  testChatModel,
  deleteLocalEmbeddingModel,
} from "./lib/api";
import { listenToActivityEvents } from "./lib/activityEvents";
import { getErrorMessage } from "./lib/errors";
import { listenToJobEvents } from "./lib/jobEvents";
import type {
  ActivityCenterPayload,
  DashboardPayload,
  JobCenterPayload,
  LocalEmbeddingModelInstallProgressPayload,
  LocalEmbeddingModelsPayload,
  RepositoryDetailPayload,
  RepositoryListInput,
  RepositoryListItem,
  SaveSettingsInput,
  SettingsPayload,
} from "./types";

type MessageDescriptor = {
  key: string;
  values?: Record<string, number | string>;
};

type HomeMode = "ai" | "browse";
type AppView = "home" | "settings" | "jobs";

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

const defaultBrowseInput: RepositoryListInput = {
  query: null,
  analysis_status: "all",
  languages: [],
  topics: [],
  archived: null,
  sort: "default",
};

const demoSettings: SettingsPayload = {
  github_configured: false,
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

type SettingsPageAccountActionProps = ComponentProps<typeof SettingsPage> & {
  onPurgeCurrentAccountAndSignOut?: () => void | Promise<void>;
  onSignOutCurrentAccount?: () => void | Promise<void>;
};

const SettingsPageWithAccountActions =
  SettingsPage as unknown as (props: SettingsPageAccountActionProps) => ReactNode;

export function App() {
  const { t, i18n } = useTranslation();
  const [settings, setSettings] = useState<SettingsPayload>(demoSettings);
  const [dashboard, setDashboard] = useState<DashboardPayload>(emptyDashboard);
  const [activeView, setActiveView] = useState<AppView>("home");
  const [homeMode, setHomeMode] = useState<HomeMode>("ai");
  const [jobCenterFilter, setJobCenterFilter] = useState<JobCenterPageFilter>("all");
  const [activityPayload, setActivityPayload] = useState<ActivityCenterPayload | null>(null);
  const [jobCenterPayload, setJobCenterPayload] = useState<JobCenterPayload | null>(null);
  const [isRetryingFailedJobs, setIsRetryingFailedJobs] = useState(false);
  const [isActivityDrawerOpen, setIsActivityDrawerOpen] = useState(false);
  const [isBackgroundJobsDrawerOpen, setIsBackgroundJobsDrawerOpen] = useState(false);
  const [browseInput, setBrowseInput] = useState<RepositoryListInput>(defaultBrowseInput);
  const [browseRepositories, setBrowseRepositories] = useState<RepositoryListItem[]>([]);
  const [browseTotal, setBrowseTotal] = useState(0);
  const [browseReloadVersion, setBrowseReloadVersion] = useState(0);
  const [isBrowseLoading, setIsBrowseLoading] = useState(false);
  const [browseErrorMessage, setBrowseErrorMessage] = useState<string | null>(null);
  const [detailRepository, setDetailRepository] = useState<RepositoryDetailPayload | null>(null);
  const [isDetailOpen, setIsDetailOpen] = useState(false);
  const [isDetailLoading, setIsDetailLoading] = useState(false);
  const [detailErrorMessage, setDetailErrorMessage] = useState<string | null>(null);
  const [currentStage, setCurrentStage] = useState<MessageDescriptor>({
    key: "app.homeShellReady",
  });
  const [statusMessage, setStatusMessage] = useState<MessageDescriptor | string | null>({
    key: "app.homeShellStatus",
  });
  const [isInitialSessionLoading, setIsInitialSessionLoading] = useState(true);
  const [isSigningIn, setIsSigningIn] = useState(false);
  const [isPurgingCurrentAccount, setIsPurgingCurrentAccount] = useState(false);
  const [purgeAccountStatusMessage, setPurgeAccountStatusMessage] = useState<string | null>(null);
  const [isSavingAiSettings, setIsSavingAiSettings] = useState(false);
  const [isTestingChat, setIsTestingChat] = useState(false);
  const [isAnalyzingRepository, setIsAnalyzingRepository] = useState(false);
  const [localEmbeddingModels, setLocalEmbeddingModels] =
    useState<LocalEmbeddingModelsPayload | null>(null);
  const [isInstallingLocalEmbeddingModel, setIsInstallingLocalEmbeddingModel] = useState(false);
  const [installingLocalEmbeddingModelId, setInstallingLocalEmbeddingModelId] = useState<
    string | null
  >(null);
  const [deletingLocalEmbeddingModelId, setDeletingLocalEmbeddingModelId] = useState<
    string | null
  >(null);
  const [localEmbeddingInstallProgress, setLocalEmbeddingInstallProgress] =
    useState<LocalEmbeddingModelInstallProgressPayload | null>(null);
  const [
    localEmbeddingInstallSpeedBytesPerSecond,
    setLocalEmbeddingInstallSpeedBytesPerSecond,
  ] = useState<number | null>(null);
  const [isDocumentVisible, setIsDocumentVisible] = useState(currentDocumentVisible);
  const tauriRuntime = useMemo(() => hasTauriRuntime(), []);
  const currentLocale = normalizeLocale(i18n.resolvedLanguage ?? i18n.language);
  const formattedStatusMessage = formatMessage(t, statusMessage);
  const formattedCurrentStage = t(currentStage.key, currentStage.values);
  const shouldHideToolbarStage =
    currentStage.key === "app.homeShellReady" ||
    currentStage.key === "app.githubConnected" ||
    currentStage.key === "app.connectGithubPrompt";
  const shouldHideToolbarStatusMessage =
    typeof statusMessage === "object" &&
    statusMessage !== null &&
    "key" in statusMessage &&
    statusMessage.key === "app.homeShellStatus";
  const toolbarCurrentStage =
    shouldHideToolbarStage ? null : formattedCurrentStage;
  const toolbarStatusMessage = shouldHideToolbarStatusMessage ? null : formattedStatusMessage;
  const isSyncing =
    jobCenterPayload?.items.some(
      (item) =>
        item.kind === "sync_stars" &&
        (item.status === "pending" || item.status === "running" || item.status === "waiting"),
    ) ?? false;

  useEffect(() => {
    function handleVisibilityChange() {
      setIsDocumentVisible(currentDocumentVisible());
    }

    document.addEventListener("visibilitychange", handleVisibilityChange);
    return () => {
      document.removeEventListener("visibilitychange", handleVisibilityChange);
    };
  }, []);

  useEffect(() => {
    if (activeView !== "settings") {
      return;
    }

    if (!tauriRuntime) {
      setLocalEmbeddingModels(null);
      setIsInstallingLocalEmbeddingModel(false);
      setInstallingLocalEmbeddingModelId(null);
      setLocalEmbeddingInstallProgress(null);
      setLocalEmbeddingInstallSpeedBytesPerSecond(null);
      return;
    }

    let cancelled = false;

    void (async () => {
      try {
        const payload = await getLocalEmbeddingModels();
        if (!cancelled) {
          setLocalEmbeddingModels(payload);
        }
      } catch {
        if (!cancelled) {
          setLocalEmbeddingModels(null);
        }
      }
    })();

    return () => {
      cancelled = true;
    };
  }, [activeView, tauriRuntime]);

  useEffect(() => {
    if (!tauriRuntime || !installingLocalEmbeddingModelId || !isDocumentVisible) {
      return;
    }

    let cancelled = false;
    const modelId = installingLocalEmbeddingModelId;
    let lastSample: { bytes: number; timestamp: number } | null = null;

    async function pollInstallProgress() {
      try {
        const progress = await getLocalEmbeddingModelInstallProgress(modelId);
        if (cancelled) {
          return;
        }

        const now = Date.now();
        if (lastSample) {
          const elapsedSeconds = Math.max((now - lastSample.timestamp) / 1000, 0.001);
          setLocalEmbeddingInstallSpeedBytesPerSecond(
            Math.max(0, (progress.downloaded_bytes - lastSample.bytes) / elapsedSeconds),
          );
        }
        lastSample = {
          bytes: progress.downloaded_bytes,
          timestamp: now,
        };

        setLocalEmbeddingInstallProgress(progress);
        setLocalEmbeddingModels((current) =>
          current
            ? {
                ...current,
                models: current.models.map((model) =>
                  model.id === progress.model_id
                    ? {
                        ...model,
                        downloaded_bytes: progress.downloaded_bytes,
                        total_bytes: progress.total_bytes,
                        installed: progress.installed,
                      }
                    : model,
                ),
              }
            : current,
        );

        if (progress.installed) {
          const modelsPayload = await getLocalEmbeddingModels();
          await saveSettings({
            embedding_provider: "local-fastembed",
            embedding_model: progress.model_id,
          });
          const nextSettings = await getSettings();
          if (cancelled) {
            return;
          }
          setLocalEmbeddingModels(modelsPayload);
          setSettings(nextSettings);
          setIsInstallingLocalEmbeddingModel(false);
          setInstallingLocalEmbeddingModelId(null);
          setLocalEmbeddingInstallProgress(null);
          setLocalEmbeddingInstallSpeedBytesPerSecond(null);
        }
      } catch {
        if (!cancelled) {
          setLocalEmbeddingInstallSpeedBytesPerSecond(null);
        }
      }
    }

    void pollInstallProgress();
    const intervalId = window.setInterval(() => {
      void pollInstallProgress();
    }, 1000);

    return () => {
      cancelled = true;
      window.clearInterval(intervalId);
    };
  }, [installingLocalEmbeddingModelId, isDocumentVisible, tauriRuntime]);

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
        const [nextSettings, nextDashboard] = await Promise.all([
          getSettings(),
          getDashboard(),
        ]);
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

  useEffect(() => {
    if (!tauriRuntime) {
      setBrowseRepositories([]);
      setBrowseTotal(0);
      setBrowseErrorMessage(null);
      return;
    }

    if (homeMode !== "browse") {
      return;
    }

    let cancelled = false;
    setIsBrowseLoading(true);
    setBrowseErrorMessage(null);

    void (async () => {
      try {
        const payload = await listRepositories(browseInput);
        if (cancelled) {
          return;
        }
        setBrowseRepositories(payload.repositories);
        setBrowseTotal(payload.total);
      } catch (error) {
        if (cancelled) {
          return;
        }
        setBrowseRepositories([]);
        setBrowseTotal(0);
        setBrowseErrorMessage(getErrorMessage(error));
      } finally {
        if (!cancelled) {
          setIsBrowseLoading(false);
        }
      }
    })();

    return () => {
      cancelled = true;
    };
  }, [browseInput, browseReloadVersion, homeMode, tauriRuntime]);

  async function refreshLocalState() {
    if (!tauriRuntime) {
      return null;
    }

    const [nextSettings, nextDashboard] = await Promise.all([
      getSettings(),
      getDashboard(),
    ]);
    setSettings(nextSettings);
    setDashboard(nextDashboard);
    return nextSettings;
  }

  const refreshActivityCenter = useCallback(async () => {
    if (!tauriRuntime) {
      setActivityPayload(null);
      return null;
    }

    const payload = await getActivityCenter();
    setActivityPayload(payload);
    return payload;
  }, [tauriRuntime]);

  const refreshJobCenter = useCallback(async () => {
    if (!tauriRuntime) {
      setJobCenterPayload(null);
      return null;
    }

    const payload = await getJobCenter();
    setJobCenterPayload(payload);
    return payload;
  }, [tauriRuntime]);

  useEffect(() => {
    if (!tauriRuntime) {
      setJobCenterPayload(null);
      return;
    }
    if (!isDocumentVisible) {
      return;
    }

    let cancelled = false;
    let timeoutId: number | null = null;

    async function poll() {
      try {
        const payload = await refreshJobCenter();
        if (cancelled) {
          return;
        }
        const hasActiveJobs = (payload?.overview.running_count ?? 0) > 0;
        timeoutId = window.setTimeout(poll, hasActiveJobs ? 2000 : 12000);
      } catch {
        if (!cancelled) {
          timeoutId = window.setTimeout(poll, 12000);
        }
      }
    }

    void poll();

    return () => {
      cancelled = true;
      if (timeoutId !== null) {
        window.clearTimeout(timeoutId);
      }
    };
  }, [isDocumentVisible, refreshJobCenter, tauriRuntime]);

  useEffect(() => {
    if (!tauriRuntime) {
      return;
    }

    let cancelled = false;
    let unlisten: (() => void) | null = null;
    let refreshTimer: number | null = null;

    function scheduleRefresh() {
      if (!isDocumentVisible) {
        return;
      }

      if (refreshTimer !== null) {
        window.clearTimeout(refreshTimer);
      }

      refreshTimer = window.setTimeout(() => {
        refreshTimer = null;
        void refreshActivityCenter().catch(() => {
          // Polling remains the fallback when an event-triggered refresh fails.
        });
      }, 150);
    }

    void listenToActivityEvents(() => {
      if (!cancelled) {
        scheduleRefresh();
      }
    })
      .then((cleanup) => {
        if (cancelled) {
          cleanup();
        } else {
          unlisten = cleanup;
        }
      })
      .catch(() => {});

    return () => {
      cancelled = true;
      if (refreshTimer !== null) {
        window.clearTimeout(refreshTimer);
      }
      unlisten?.();
    };
  }, [isDocumentVisible, refreshActivityCenter, tauriRuntime]);

  useEffect(() => {
    if (!tauriRuntime) {
      return;
    }

    let cancelled = false;
    let unlisten: (() => void) | null = null;
    let refreshTimer: number | null = null;

    function scheduleRefresh() {
      if (!isDocumentVisible) {
        return;
      }

      if (refreshTimer !== null) {
        window.clearTimeout(refreshTimer);
      }

      refreshTimer = window.setTimeout(() => {
        refreshTimer = null;
        void refreshJobCenter().catch(() => {
          // Job Center is durable; the next event or poll can recover failed refreshes.
        });
      }, 150);
    }

    void listenToJobEvents(() => {
      if (!cancelled) {
        scheduleRefresh();
      }
    })
      .then((cleanup) => {
        if (cancelled) {
          cleanup();
        } else {
          unlisten = cleanup;
        }
      })
      .catch(() => {});

    return () => {
      cancelled = true;
      if (refreshTimer !== null) {
        window.clearTimeout(refreshTimer);
      }
      unlisten?.();
    };
  }, [isDocumentVisible, refreshJobCenter, tauriRuntime]);

  useEffect(() => {
    if (!tauriRuntime) {
      setActivityPayload(null);
      return;
    }
    if (!isDocumentVisible) {
      return;
    }

    let cancelled = false;
    let timeoutId: number | null = null;

    async function poll() {
      try {
        const payload = await getActivityCenter();
        if (cancelled) {
          return;
        }
        setActivityPayload(payload);
        const hasActiveWork = payload.summary.active_count > 0 || payload.summary.failed_count > 0;
        timeoutId = window.setTimeout(poll, hasActiveWork ? 2000 : 12000);
      } catch {
        if (!cancelled) {
          timeoutId = window.setTimeout(poll, 12000);
        }
      }
    }

    void poll();

    return () => {
      cancelled = true;
      if (timeoutId !== null) {
        window.clearTimeout(timeoutId);
      }
    };
  }, [isDocumentVisible, tauriRuntime]);

  async function handleLocaleChange(locale: AppLocale) {
    persistLocale(locale);
    await i18n.changeLanguage(locale);
  }

  function reloadBrowseResultsIfActive() {
    if (homeMode === "browse") {
      setBrowseReloadVersion((version) => version + 1);
    }
  }

  function clearSignedInViewState() {
    setBrowseRepositories([]);
    setBrowseTotal(0);
    setBrowseErrorMessage(null);
    setJobCenterPayload(null);
    setDetailRepository(null);
    setDetailErrorMessage(null);
    setIsDetailOpen(false);
  }

  function applySignedOutState(nextSettings: SettingsPayload, message: string) {
    setSettings(nextSettings);
    setDashboard(emptyDashboard);
    clearSignedInViewState();
    setActiveView("home");
    setHomeMode("ai");
    setCurrentStage({ key: "app.connectGithubPrompt" });
    setStatusMessage(message);
  }

  const loadRepositoryDetail = useCallback(
    async (repositoryId: number) => {
      setIsDetailOpen(true);
      setIsDetailLoading(true);
      setDetailErrorMessage(null);

      if (!tauriRuntime) {
        setDetailRepository(null);
        setDetailErrorMessage(t("detail.runtimeUnavailable"));
        setIsDetailLoading(false);
        return;
      }

      try {
        const repository = await getRepositoryDetail(repositoryId);
        setDetailRepository(repository);
      } catch (error) {
        setDetailRepository(null);
        setDetailErrorMessage(getErrorMessage(error));
      } finally {
        setIsDetailLoading(false);
      }
    },
    [tauriRuntime, t],
  );

  async function handleGitHubLogin() {
    if (!tauriRuntime) {
      setStatusMessage({ key: "app.githubDesktopOnly" });
      return;
    }

    setIsSigningIn(true);
    setCurrentStage({ key: "app.waitingForGithubSignIn" });
    setStatusMessage({ key: "app.openingGithubBrowser" });
    try {
      const result = await startGitHubLogin();
      const [nextSettings] = await Promise.all([refreshLocalState(), refreshJobCenter()]);
      void refreshActivityCenter();
      setCurrentStage({ key: "app.githubConnected", values: { login: result.github_login } });
      if (nextSettings && (!nextSettings.chat_configured || !nextSettings.embedding_configured)) {
        setActiveView("settings");
        setStatusMessage({ key: "app.configureAiBeforeSync" });
      } else {
        setStatusMessage({ key: "app.githubConnectedReady" });
      }
      reloadBrowseResultsIfActive();
    } catch (error) {
      setStatusMessage(getErrorMessage(error));
      setCurrentStage({ key: "app.githubSignInFailed" });
    } finally {
      setIsSigningIn(false);
    }
  }

  async function handleSyncStars() {
    if (!tauriRuntime) {
      setStatusMessage({ key: "app.syncDesktopOnly" });
      return;
    }

    if (!settings.chat_configured || !settings.embedding_configured) {
      setActiveView("settings");
      setCurrentStage({ key: "app.githubConnected" });
      setStatusMessage({ key: "app.configureAiBeforeSync" });
      return;
    }

    setCurrentStage({ key: "app.syncingGithubStars" });
    setStatusMessage(null);
    try {
      const result = await requestGitHubStarSync();
      await Promise.all([refreshLocalState(), refreshJobCenter()]);
      void refreshActivityCenter();
      setCurrentStage({ key: "app.syncingGithubStars" });
      setStatusMessage(result.message);
      reloadBrowseResultsIfActive();
    } catch (error) {
      setStatusMessage(getErrorMessage(error));
      setCurrentStage({ key: "app.githubSyncFailed" });
    }
  }

  async function handleRetryFailedJobs() {
    if (!tauriRuntime || isRetryingFailedJobs) {
      return;
    }

    setIsRetryingFailedJobs(true);
    setStatusMessage(null);
    try {
      const result = await retryFailedJobs();
      await Promise.all([refreshJobCenter(), refreshLocalState()]);
      void refreshActivityCenter();
      setStatusMessage(
        currentLocale === "zh-CN"
          ? `\u5df2\u91cd\u65b0\u6392\u961f ${result.affected_count} \u4e2a\u5931\u8d25\u4f5c\u4e1a\u3002`
          : `Requeued ${result.affected_count} failed jobs.`,
      );
    } catch (error) {
      setStatusMessage(getErrorMessage(error));
    } finally {
      setIsRetryingFailedJobs(false);
    }
  }

  async function handleRetrySelectedJobItems(itemIds: string[]) {
    if (!tauriRuntime || isRetryingFailedJobs || itemIds.length === 0) {
      return;
    }

    setIsRetryingFailedJobs(true);
    setStatusMessage(null);
    try {
      const result = await retryJobItems({ item_ids: itemIds });
      await Promise.all([refreshJobCenter(), refreshLocalState()]);
      void refreshActivityCenter();
      setStatusMessage(
        currentLocale === "zh-CN"
          ? `\u5df2\u91cd\u65b0\u6392\u961f ${result.affected_count} \u4e2a\u9009\u4e2d\u4f5c\u4e1a\u3002`
          : `Requeued ${result.affected_count} selected jobs.`,
      );
    } catch (error) {
      setStatusMessage(getErrorMessage(error));
    } finally {
      setIsRetryingFailedJobs(false);
    }
  }

  async function handleDisconnectGitHub() {
    if (!tauriRuntime) {
      setStatusMessage({ key: "app.githubDesktopOnly" });
      return;
    }

    try {
      const nextSettings = await signOutCurrentAccount();
      await Promise.all([refreshLocalState(), refreshJobCenter()]);
      applySignedOutState(
        nextSettings,
        currentLocale === "zh-CN" ? "\u5df2\u9000\u51fa\u767b\u5f55" : "Signed out",
      );
    } catch (error) {
      setStatusMessage(getErrorMessage(error));
    }
  }

  async function handlePurgeCurrentAccountAndSignOut() {
    if (!tauriRuntime) {
      setStatusMessage({ key: "app.githubDesktopOnly" });
      return;
    }

    if (isPurgingCurrentAccount) {
      return;
    }

    setIsPurgingCurrentAccount(true);
    setStatusMessage(null);
    setPurgeAccountStatusMessage(null);
    try {
      const nextSettings = await purgeCurrentAccountAndSignOut();
      await Promise.all([refreshLocalState(), refreshJobCenter()]);
      applySignedOutState(
        nextSettings,
        currentLocale === "zh-CN"
          ? "\u5df2\u6e05\u7406\u5f53\u524d\u8d26\u53f7\u672c\u5730\u6570\u636e\u5e76\u9000\u51fa\u767b\u5f55\u3002"
          : "Purged local data for the current account and signed out.",
      );
    } catch (error) {
      const message = getErrorMessage(error);
      setStatusMessage(message);
      setPurgeAccountStatusMessage(message);
    } finally {
      setIsPurgingCurrentAccount(false);
    }
  }

  async function handleSaveAiSettings(input: SaveSettingsInput) {
    if (!tauriRuntime) {
      setStatusMessage({ key: "app.syncDesktopOnly" });
      return;
    }

    setIsSavingAiSettings(true);
    setCurrentStage({ key: "app.savingAiSettings" });
    setStatusMessage(null);
    try {
      const nextSettings = await saveSettings(input);
      setSettings(nextSettings);
      void refreshActivityCenter();
      setCurrentStage({ key: "app.aiSettingsSaved" });
    } catch (error) {
      setStatusMessage(getErrorMessage(error));
    } finally {
      setIsSavingAiSettings(false);
    }
  }

  async function handleTestChatConnection() {
    if (!tauriRuntime) {
      setStatusMessage({ key: "app.syncDesktopOnly" });
      return;
    }

    setIsTestingChat(true);
    setCurrentStage({ key: "app.testingChatConnection" });
    setStatusMessage(null);
    try {
      const result = await testChatModel();
      setCurrentStage({
        key: "app.chatConnectionSucceeded",
        values: {
          provider: result.provider,
          model: result.model,
        },
      });
    } catch (error) {
      setCurrentStage({ key: "app.chatConnectionFailed" });
      setStatusMessage(getErrorMessage(error));
    } finally {
      setIsTestingChat(false);
    }
  }

  const handleBrowseInputChange = useCallback((input: RepositoryListInput) => {
    setBrowseInput(input);
  }, []);

  const handleOpenRepository = useCallback(
    (repositoryId: number) => {
      void loadRepositoryDetail(repositoryId);
    },
    [loadRepositoryDetail],
  );

  function handleBackToResults() {
    setIsDetailOpen(false);
    setDetailRepository(null);
    setDetailErrorMessage(null);
  }

  async function handleOpenExternalUrl(url: string) {
    if (!tauriRuntime) {
      window.open(url, "_blank", "noopener,noreferrer");
      return;
    }

    try {
      await openExternalUrl(url);
    } catch (error) {
      setStatusMessage(getErrorMessage(error));
    }
  }

  async function handleInstallLocalEmbeddingModel(modelId: string) {
    if (!tauriRuntime) {
      return;
    }

    setIsInstallingLocalEmbeddingModel(true);
    setInstallingLocalEmbeddingModelId(modelId);
    setLocalEmbeddingInstallProgress({
      model_id: modelId,
      installed: false,
      total_bytes: localEmbeddingModels?.models.find((model) => model.id === modelId)?.total_bytes ?? null,
      downloaded_bytes:
        localEmbeddingModels?.models.find((model) => model.id === modelId)?.downloaded_bytes ?? 0,
    });
    setLocalEmbeddingInstallSpeedBytesPerSecond(null);
    try {
      await startModelDownload(modelId);
      await Promise.all([refreshJobCenter(), refreshActivityCenter()]);
    } catch (error) {
      setStatusMessage(getErrorMessage(error));
      setIsInstallingLocalEmbeddingModel(false);
      setInstallingLocalEmbeddingModelId(null);
      setLocalEmbeddingInstallProgress(null);
      setLocalEmbeddingInstallSpeedBytesPerSecond(null);
    }
  }

  async function handleDeleteLocalEmbeddingModel(modelId: string) {
    if (!tauriRuntime) {
      return;
    }

    setDeletingLocalEmbeddingModelId(modelId);
    setLocalEmbeddingInstallProgress(null);
    setLocalEmbeddingInstallSpeedBytesPerSecond(null);
    try {
      const modelsPayload = await deleteLocalEmbeddingModel(modelId);
      const nextSettings = await getSettings();
      setLocalEmbeddingModels(modelsPayload);
      setSettings(nextSettings);
    } catch (error) {
      setStatusMessage(getErrorMessage(error));
    } finally {
      setDeletingLocalEmbeddingModelId(null);
    }
  }

  async function handleAnalyzeRepository() {
    if (!detailRepository) {
      return;
    }

    if (!tauriRuntime) {
      setStatusMessage({ key: "app.syncDesktopOnly" });
      return;
    }

    const repositoryId = detailRepository.id;
    setIsAnalyzingRepository(true);
    setCurrentStage({
      key: "app.queueingRepositoryAnalysis",
      values: { name: detailRepository.full_name },
    });
    setStatusMessage(null);

    try {
      const result = await analyzeRepository(repositoryId);
      setDashboard(result.dashboard);
      void refreshActivityCenter();
      if (result.repository_full_name) {
        setCurrentStage({
          key: result.analyzed ? "app.repositoryAnalysisComplete" : "app.repositoryAnalysisQueued",
          values: { name: result.repository_full_name },
        });
        setStatusMessage(result.summary ?? result.message);
      } else {
        setCurrentStage({ key: "app.noRepositoriesToAnalyze" });
        setStatusMessage(result.message);
      }
      reloadBrowseResultsIfActive();
    } catch (error) {
      setCurrentStage({ key: "app.repositoryAnalysisFailed" });
      setStatusMessage(getErrorMessage(error));
    } finally {
      setIsAnalyzingRepository(false);
    }
  }

  const isSettingsOpen = activeView === "settings";
  const isJobCenterOpen = activeView === "jobs";
  const workspaceTitle = isJobCenterOpen
    ? t("jobs.title")
    : isSettingsOpen
    ? t("settings.title")
    : isDetailOpen && detailRepository
      ? detailRepository.full_name
      : homeMode === "browse"
        ? t("home.mode.browse")
        : t("home.mode.ai");

  function switchToHomeMode(mode: HomeMode) {
    setActiveView("home");
    setHomeMode(mode);
  }

  if (!settings.github_configured) {
    return (
      <LoginPage
        currentLocale={currentLocale}
        isLoadingSession={isInitialSessionLoading}
        isSigningIn={isSigningIn}
        statusMessage={formattedStatusMessage}
        onLocaleChange={handleLocaleChange}
        onSignInWithGitHub={handleGitHubLogin}
      />
    );
  }

  return (
    <main className="h-dvh overflow-hidden bg-background text-foreground">
      <section className="grid h-full min-h-0 grid-rows-[auto_minmax(0,1fr)] md:grid-cols-[220px_minmax(0,1fr)] md:grid-rows-1">
        <aside className="flex min-h-0 flex-col border-b bg-muted/20 md:border-b-0 md:border-r">
          <div className="flex items-center justify-between gap-3 border-b px-4 py-3 md:block md:px-5 md:py-5">
            <div className="min-w-0">
              <p className="truncate text-xs text-muted-foreground">{t("app.subtitle")}</p>
              <h1 className="truncate text-xl font-semibold tracking-normal">{t("app.title")}</h1>
            </div>
          </div>

          <nav
            aria-label="Primary"
            className="flex gap-2 overflow-x-auto p-3 md:flex-1 md:flex-col md:overflow-x-visible md:overflow-y-auto md:p-4"
          >
            <ShellNavButton
              active={activeView === "home" && homeMode === "ai"}
              icon={<Sparkles className="h-4 w-4" />}
              label={t("home.mode.ai")}
              onClick={() => switchToHomeMode("ai")}
            />
            <ShellNavButton
              active={activeView === "home" && homeMode === "browse"}
              icon={<FolderKanban className="h-4 w-4" />}
              label={t("home.mode.browse")}
              onClick={() => switchToHomeMode("browse")}
            />
            <ShellNavButton
              active={isJobCenterOpen}
              icon={<ListTodo className="h-4 w-4" />}
              label={t("jobs.title")}
              onClick={() => {
                setJobCenterFilter("all");
                setActiveView("jobs");
              }}
            />
            <ShellNavButton
              active={isSettingsOpen}
              ariaControls="settings-panel"
              ariaExpanded={isSettingsOpen}
              icon={<Settings2 className="h-4 w-4" />}
              label={t("home.topBar.settings")}
              onClick={() => setActiveView("settings")}
            />
          </nav>
        </aside>

        <section className="flex min-h-0 min-w-0 flex-col">
          <header
            aria-label="Workspace toolbar"
            className="border-b bg-background"
          >
            <div className="grid w-full gap-3 px-4 py-3 lg:px-6">
              <div className="min-w-0">
                <p className="truncate text-lg font-semibold">{workspaceTitle}</p>
              </div>

              <div className="min-w-0">
                <WorkspaceToolbarStatus
                  activityPayload={activityPayload}
                  jobCenterPayload={jobCenterPayload}
                  currentLocale={currentLocale}
                  currentStage={toolbarCurrentStage}
                  failedRepositoriesCount={dashboard.failed_repositories_count}
                  githubConfigured={settings.github_configured}
                  githubLogin={dashboard.github_login}
                  isSigningIn={isSigningIn}
                  isSyncing={isSyncing}
                  lastSyncedAt={dashboard.last_synced_at_ts}
                  onConnectGitHub={handleGitHubLogin}
                  onOpenFailedJobs={() => {
                    setJobCenterFilter("failed");
                    setActiveView("jobs");
                    setIsBackgroundJobsDrawerOpen(false);
                  }}
                  onOpenJobCenter={() => {
                    setJobCenterFilter("all");
                    setActiveView("jobs");
                    setIsBackgroundJobsDrawerOpen(false);
                  }}
                  onOpenActivityCenter={() => setIsActivityDrawerOpen(true)}
                  onOpenBackgroundJobsDrawer={() => setIsBackgroundJobsDrawerOpen(true)}
                  onSyncStars={handleSyncStars}
                  pendingRepositoriesCount={dashboard.pending_repositories_count}
                  repositoriesCount={dashboard.repositories_count}
                  runningRepositoriesCount={dashboard.running_repositories_count}
                  statusMessage={toolbarStatusMessage}
                />
              </div>
            </div>
          </header>

          <section
            aria-label="Workspace content"
            className="min-h-0 flex-1 overflow-y-auto px-4 py-4 lg:px-6"
          >
            <div className="grid w-full gap-6">
              {isSettingsOpen ? (
                <section className="grid min-w-0 gap-4" id="settings-panel">
                  <SettingsPageWithAccountActions
                    settings={settings}
                    localEmbeddingModels={localEmbeddingModels}
                    currentLocale={currentLocale}
                    isSigningIn={isSigningIn}
                    isSyncing={isSyncing}
                    isSavingAiSettings={isSavingAiSettings}
                    isTestingChat={isTestingChat}
                    isPurgingCurrentAccount={isPurgingCurrentAccount}
                    isInstallingLocalEmbeddingModel={isInstallingLocalEmbeddingModel}
                    installingLocalEmbeddingModelId={installingLocalEmbeddingModelId}
                    deletingLocalEmbeddingModelId={deletingLocalEmbeddingModelId}
                    localEmbeddingInstallProgress={localEmbeddingInstallProgress}
                    localEmbeddingInstallSpeedBytesPerSecond={
                      localEmbeddingInstallSpeedBytesPerSecond
                    }
                    statusMessage={formattedStatusMessage}
                    purgeStatusMessage={purgeAccountStatusMessage}
                    onLocaleChange={handleLocaleChange}
                    onSignInWithGitHub={handleGitHubLogin}
                    onSyncStars={handleSyncStars}
                    onSaveAiSettings={handleSaveAiSettings}
                    onSignOutCurrentAccount={handleDisconnectGitHub}
                    onPurgeCurrentAccountAndSignOut={handlePurgeCurrentAccountAndSignOut}
                    onInstallLocalEmbeddingModel={handleInstallLocalEmbeddingModel}
                    onDeleteLocalEmbeddingModel={handleDeleteLocalEmbeddingModel}
                    onOpenActivityCenter={() => setIsActivityDrawerOpen(true)}
                    onTestChatConnection={handleTestChatConnection}
                  />
                </section>
              ) : isJobCenterOpen ? (
                <section className="min-h-[520px]">
                  <JobCenterPage
                    emptyDescription={
                      !settings.chat_configured || !settings.embedding_configured
                        ? t("jobs.empty.configureAiDescription")
                        : dashboard.repositories_count === 0
                          ? t("jobs.empty.syncStarsDescription")
                          : undefined
                    }
                    emptyTitle={
                      !settings.chat_configured || !settings.embedding_configured
                        ? t("jobs.empty.configureAiTitle")
                        : dashboard.repositories_count === 0
                          ? t("jobs.empty.syncStarsTitle")
                          : undefined
                    }
                    filter={jobCenterFilter}
                    isRetryingFailedJobs={isRetryingFailedJobs}
                    payload={jobCenterPayload}
                    onFilterChange={setJobCenterFilter}
                    onRetryFailedJobs={handleRetryFailedJobs}
                    onRetrySelectedJobItems={handleRetrySelectedJobItems}
                  />
                </section>
              ) : (
                <section className="min-h-[520px]">
                  {isDetailOpen ? (
                    <RepositoryDetailPage
                      errorMessage={detailErrorMessage}
                      isAnalyzing={isAnalyzingRepository}
                      isLoading={isDetailLoading}
                      repository={detailRepository}
                      onAnalyze={handleAnalyzeRepository}
                      onBack={handleBackToResults}
                      onOpenExternalUrl={handleOpenExternalUrl}
                    />
                  ) : homeMode === "browse" ? (
                    <RepositoryBrowser
                      errorMessage={browseErrorMessage}
                      isLoading={isBrowseLoading}
                      repositories={browseRepositories}
                      total={browseTotal}
                      onInputChange={handleBrowseInputChange}
                      onOpenRepository={handleOpenRepository}
                    />
                  ) : (
                    <AiFinderPanel
                      embeddingConfigured={settings.embedding_configured}
                      localEmbeddingReady={settings.local_embedding_ready}
                      localEmbeddingSelected={
                        settings.embedding_provider === "local-fastembed" ||
                        settings.embedding_provider === "local_fastembed"
                      }
                      activeEmbeddingModel={settings.active_embedding_model}
                      embeddingSearch={settings.embedding_search}
                      vectorIndexStatus={settings.vector_index.status}
                      vectorIndexLabel={`${settings.vector_index.indexed_repositories} / ${settings.vector_index.total_repositories}`}
                      isRuntimeAvailable={tauriRuntime}
                      onRunFinder={runAiFinder}
                      onSelectCandidate={handleOpenRepository}
                      repositoryCount={dashboard.repositories_count}
                    />
                  )}
                </section>
              )}
            </div>
          </section>
        </section>
      </section>
      <ActivityDrawer
        open={isActivityDrawerOpen}
        jobPayload={jobCenterPayload}
        payload={activityPayload}
        onClose={() => setIsActivityDrawerOpen(false)}
      />
      <BackgroundJobsDrawer
        currentLocale={currentLocale}
        isOpen={isBackgroundJobsDrawerOpen}
        payload={jobCenterPayload}
        onClose={() => setIsBackgroundJobsDrawerOpen(false)}
        onOpenJobCenter={() => {
          setJobCenterFilter("all");
          setActiveView("jobs");
          setIsBackgroundJobsDrawerOpen(false);
        }}
      />
    </main>
  );
}

interface ShellNavButtonProps {
  active: boolean;
  icon: ReactNode;
  label: string;
  onClick: () => void;
  ariaControls?: string;
  ariaExpanded?: boolean;
}

function ShellNavButton({
  active,
  icon,
  label,
  onClick,
  ariaControls,
  ariaExpanded,
}: ShellNavButtonProps) {
  return (
    <button
      aria-controls={ariaControls}
      aria-expanded={ariaExpanded}
      aria-pressed={active}
      className={`inline-flex min-h-10 shrink-0 items-center gap-2 rounded-md px-3 text-sm font-medium transition-colors md:w-full ${
        active ? "bg-background shadow-sm" : "text-muted-foreground hover:bg-muted/60"
      }`}
      onClick={onClick}
      type="button"
    >
      {icon}
      <span>{label}</span>
    </button>
  );
}

export default App;

function currentDocumentVisible(): boolean {
  return document.visibilityState !== "hidden";
}

function formatMessage(
  t: (key: string, values?: Record<string, number | string>) => string,
  message: MessageDescriptor | string | null,
): string | null {
  if (message === null) {
    return null;
  }

  if (typeof message === "string") {
    return message;
  }

  return t(message.key, message.values);
}
