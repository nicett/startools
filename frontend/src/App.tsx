import { type ReactNode, useCallback, useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { FolderKanban, ListTodo, RefreshCw, Settings2, Sparkles } from "lucide-react";

import { AiFinderPanel } from "./components/AiFinderPanel";
import { RepositoryBrowser } from "./components/RepositoryBrowser";
import { RepositoryDetailPage } from "./components/RepositoryDetailPage";
import { TaskCenterPage } from "./components/TaskCenterPage";
import { SettingsPage } from "./components/SettingsPage";
import { SyncCenter } from "./components/SyncCenter";
import { WorkspaceToolbarStatus } from "./components/WorkspaceToolbarStatus";
import { normalizeLocale, persistLocale, type AppLocale } from "./i18n/locale";
import {
  analyzeFirstStar,
  analyzeRepository,
  getDashboard,
  getRepositoryDetail,
  getSyncCenter,
  getTaskCenter,
  getSettings,
  hasTauriRuntime,
  listRepositories,
  requestGitHubStarSync,
  runAiFinder,
  saveSettings,
  startGitHubLogin,
  testChatModel,
} from "./lib/api";
import type {
  DashboardPayload,
  RepositoryDetailPayload,
  RepositoryListInput,
  RepositoryListItem,
  SaveSettingsInput,
  SettingsPayload,
  SyncCenterPayload,
  TaskCenterFilter,
  TaskCenterPayload,
} from "./types";

type MessageDescriptor = {
  key: string;
  values?: Record<string, number | string>;
};

type HomeMode = "ai" | "browse";
type AppView = "home" | "settings" | "tasks" | "sync";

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
  chat_configured: false,
  chat_base_url: null,
  embedding_provider: null,
  embedding_model: null,
  embedding_configured: false,
  embedding_base_url: null,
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
};

export function App() {
  const { t, i18n } = useTranslation();
  const [settings, setSettings] = useState<SettingsPayload>(demoSettings);
  const [dashboard, setDashboard] = useState<DashboardPayload>(emptyDashboard);
  const [activeView, setActiveView] = useState<AppView>("home");
  const [homeMode, setHomeMode] = useState<HomeMode>("ai");
  const [taskCenterFilter, setTaskCenterFilter] = useState<TaskCenterFilter>("all");
  const [taskCenterPayload, setTaskCenterPayload] = useState<TaskCenterPayload | null>(null);
  const [isTaskCenterLoading, setIsTaskCenterLoading] = useState(false);
  const [taskCenterErrorMessage, setTaskCenterErrorMessage] = useState<string | null>(null);
  const [syncCenterPayload, setSyncCenterPayload] = useState<SyncCenterPayload | null>(null);
  const [isSyncCenterLoading, setIsSyncCenterLoading] = useState(false);
  const [syncCenterErrorMessage, setSyncCenterErrorMessage] = useState<string | null>(null);
  const [syncCenterReloadVersion, setSyncCenterReloadVersion] = useState(0);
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
  const [isSigningIn, setIsSigningIn] = useState(false);
  const [isSavingAiSettings, setIsSavingAiSettings] = useState(false);
  const [isTestingChat, setIsTestingChat] = useState(false);
  const [isAnalyzingFirstStar, setIsAnalyzingFirstStar] = useState(false);
  const [isAnalyzingRepository, setIsAnalyzingRepository] = useState(false);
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
  const isSyncing = syncCenterPayload?.current?.status === "running";

  useEffect(() => {
    if (!tauriRuntime) {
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

  useEffect(() => {
    if (!tauriRuntime) {
      setSyncCenterPayload(null);
      setSyncCenterErrorMessage(null);
      setIsSyncCenterLoading(false);
      return;
    }

    let cancelled = false;
    let timer: number | null = null;

    setIsSyncCenterLoading(true);
    setSyncCenterErrorMessage(null);

    void (async () => {
      try {
        const payload = await getSyncCenter();
        if (cancelled) {
          return;
        }
        setSyncCenterPayload(payload);
        if (payload.current?.status === "running") {
          timer = window.setTimeout(() => {
            setSyncCenterReloadVersion((version) => version + 1);
          }, 2000);
        }
      } catch (error) {
        if (cancelled) {
          return;
        }
        setSyncCenterPayload(null);
        setSyncCenterErrorMessage(getErrorMessage(error));
      } finally {
        if (!cancelled) {
          setIsSyncCenterLoading(false);
        }
      }
    })();

    return () => {
      cancelled = true;
      if (timer) {
        window.clearTimeout(timer);
      }
    };
  }, [syncCenterReloadVersion, tauriRuntime]);

  useEffect(() => {
    if (activeView !== "tasks") {
      return;
    }

    if (!tauriRuntime) {
      setTaskCenterPayload(null);
      setTaskCenterErrorMessage(t("tasks.runtimeUnavailable"));
      setIsTaskCenterLoading(false);
      return;
    }

    let cancelled = false;
    setIsTaskCenterLoading(true);
    setTaskCenterErrorMessage(null);
    setTaskCenterPayload(null);

    void (async () => {
      try {
        const payload = await getTaskCenter(taskCenterFilter === "all" ? undefined : taskCenterFilter);
        if (cancelled) {
          return;
        }
        setTaskCenterPayload(payload);
      } catch (error) {
        if (cancelled) {
          return;
        }
        setTaskCenterPayload(null);
        setTaskCenterErrorMessage(getErrorMessage(error));
      } finally {
        if (!cancelled) {
          setIsTaskCenterLoading(false);
        }
      }
    })();

    return () => {
      cancelled = true;
    };
  }, [activeView, taskCenterFilter, tauriRuntime]);

  async function refreshLocalState() {
    if (!tauriRuntime) {
      return;
    }

    const [nextSettings, nextDashboard] = await Promise.all([
      getSettings(),
      getDashboard(),
    ]);
    setSettings(nextSettings);
    setDashboard(nextDashboard);
  }

  const refreshSyncCenter = useCallback(async () => {
    if (!tauriRuntime) {
      return null;
    }

    const payload = await getSyncCenter();
    setSyncCenterPayload(payload);
    setSyncCenterErrorMessage(null);
    return payload;
  }, [tauriRuntime]);

  async function handleLocaleChange(locale: AppLocale) {
    persistLocale(locale);
    await i18n.changeLanguage(locale);
  }

  function reloadBrowseResultsIfActive() {
    if (homeMode === "browse") {
      setBrowseReloadVersion((version) => version + 1);
    }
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
      const [, syncPayload] = await Promise.all([refreshLocalState(), refreshSyncCenter()]);
      if (syncPayload?.current?.status === "running") {
        setSyncCenterReloadVersion((version) => version + 1);
      }
      setCurrentStage({ key: "app.githubStarsSynced", values: { login: result.github_login } });
      setStatusMessage({
        key: "app.githubSyncSummary",
        values: {
          starredSeen: result.sync.starred_seen,
          pagesFetched: result.sync.pages_fetched,
        },
      });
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

    setCurrentStage({ key: "app.syncingGithubStars" });
    setStatusMessage(null);
    try {
      const result = await requestGitHubStarSync();
      const [, syncPayload] = await Promise.all([refreshLocalState(), refreshSyncCenter()]);
      if (syncPayload?.current?.status === "running") {
        setSyncCenterReloadVersion((version) => version + 1);
      }
      setCurrentStage({ key: "app.syncingGithubStars" });
      setStatusMessage(result.message);
      reloadBrowseResultsIfActive();
    } catch (error) {
      setStatusMessage(getErrorMessage(error));
      setCurrentStage({ key: "app.githubSyncFailed" });
    }
  }

  async function handleDisconnectGitHub() {
    if (!tauriRuntime) {
      setStatusMessage({ key: "app.githubDesktopOnly" });
      return;
    }

    try {
      const nextSettings = await saveSettings({ github_token: "" });
      setSettings(nextSettings);
      setCurrentStage({ key: "app.connectGithubPrompt" });
      setStatusMessage(
        currentLocale === "zh-CN" ? "\u5df2\u9000\u51fa\u767b\u5f55" : "Signed out",
      );
    } catch (error) {
      setStatusMessage(getErrorMessage(error));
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

  async function handleAnalyzeFirstStar() {
    if (!tauriRuntime) {
      setStatusMessage({ key: "app.syncDesktopOnly" });
      return;
    }

    setIsAnalyzingFirstStar(true);
    setCurrentStage({ key: "app.analyzingFirstStar" });
    setStatusMessage(null);
    try {
      const result = await analyzeFirstStar();
      setDashboard(result.dashboard);
      if (result.analyzed && result.repository_full_name) {
        setCurrentStage({
          key: "app.repositoryAnalysisComplete",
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
      setIsAnalyzingFirstStar(false);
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
      key: "app.analyzingRepository",
      values: { name: detailRepository.full_name },
    });
    setStatusMessage(null);

    try {
      const result = await analyzeRepository(repositoryId);
      setDashboard(result.dashboard);
      if (result.analyzed && result.repository_full_name) {
        setCurrentStage({
          key: "app.repositoryAnalysisComplete",
          values: { name: result.repository_full_name },
        });
        setStatusMessage(result.summary ?? result.message);
      } else {
        setCurrentStage({ key: "app.noRepositoriesToAnalyze" });
        setStatusMessage(result.message);
      }
      const refreshedRepository = await getRepositoryDetail(repositoryId);
      setDetailRepository(refreshedRepository);
      reloadBrowseResultsIfActive();
    } catch (error) {
      setCurrentStage({ key: "app.repositoryAnalysisFailed" });
      setStatusMessage(getErrorMessage(error));
    } finally {
      setIsAnalyzingRepository(false);
    }
  }

  const isSettingsOpen = activeView === "settings";
  const isTaskCenterOpen = activeView === "tasks";
  const isSyncCenterOpen = activeView === "sync";
  const workspaceTitle = isTaskCenterOpen
    ? t("tasks.title")
    : isSyncCenterOpen
    ? t("sync.navTitle")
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
              active={isSyncCenterOpen}
              icon={<RefreshCw className="h-4 w-4" />}
              label={t("sync.navTitle")}
              onClick={() => setActiveView("sync")}
            />
            <ShellNavButton
              active={isTaskCenterOpen}
              icon={<ListTodo className="h-4 w-4" />}
              label={t("tasks.title")}
              onClick={() => setActiveView("tasks")}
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
            <div className="mx-auto grid w-full max-w-7xl gap-3 px-4 py-3 lg:px-6">
              <div className="min-w-0">
                <p className="truncate text-lg font-semibold">{workspaceTitle}</p>
              </div>

              <div className="min-w-0">
                <WorkspaceToolbarStatus
                  currentLocale={currentLocale}
                  currentStage={toolbarCurrentStage}
                  failedRepositoriesCount={dashboard.failed_repositories_count}
                  githubConfigured={settings.github_configured}
                  githubLogin={dashboard.github_login}
                  isSigningIn={isSigningIn}
                  isSyncing={isSyncing}
                  lastSyncedAt={dashboard.last_synced_at_ts}
                  onConnectGitHub={handleGitHubLogin}
                  onDisconnectGitHub={handleDisconnectGitHub}
                  onOpenFailedTasks={() => {
                    setTaskCenterFilter("failed");
                    setActiveView("tasks");
                  }}
                  onOpenTaskCenter={() => {
                    setTaskCenterFilter("all");
                    setActiveView("tasks");
                  }}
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
                  <SettingsPage
                    settings={settings}
                    currentLocale={currentLocale}
                    isSigningIn={isSigningIn}
                    isSyncing={isSyncing}
                    isSavingAiSettings={isSavingAiSettings}
                    isTestingChat={isTestingChat}
                    isAnalyzingFirstStar={isAnalyzingFirstStar}
                    statusMessage={formattedStatusMessage}
                    onLocaleChange={handleLocaleChange}
                    onSignInWithGitHub={handleGitHubLogin}
                    onSyncStars={handleSyncStars}
                    onSaveAiSettings={handleSaveAiSettings}
                    onTestChatConnection={handleTestChatConnection}
                    onAnalyzeFirstStar={handleAnalyzeFirstStar}
                  />
                </section>
              ) : isSyncCenterOpen ? (
                <section className="min-h-[520px]">
                  <SyncCenter
                    errorMessage={syncCenterErrorMessage}
                    isLoading={isSyncCenterLoading}
                    onRequestSync={handleSyncStars}
                    payload={syncCenterPayload}
                  />
                </section>
              ) : isTaskCenterOpen ? (
                <section className="min-h-[520px]">
                  <TaskCenterPage
                    filter={taskCenterFilter}
                    isLoading={isTaskCenterLoading}
                    errorMessage={taskCenterErrorMessage}
                    payload={taskCenterPayload}
                    onFilterChange={setTaskCenterFilter}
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

function getErrorMessage(error: unknown): string {
  if (typeof error === "object" && error !== null && "message" in error) {
    const message = Reflect.get(error, "message");
    if (typeof message === "string" && message.trim().length > 0) {
      return message;
    }
  }

  return "An unexpected error occurred.";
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
