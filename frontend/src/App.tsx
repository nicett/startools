import { useCallback, useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { ArrowLeft } from "lucide-react";

import { AiFinderPanel } from "./components/AiFinderPanel";
import { HomeModeSwitch } from "./components/HomeModeSwitch";
import { HomeTopBar } from "./components/HomeTopBar";
import { HomeWorkspaceSummary } from "./components/HomeWorkspaceSummary";
import { RepositoryBrowser } from "./components/RepositoryBrowser";
import { RepositoryDetailPage } from "./components/RepositoryDetailPage";
import { SettingsPage } from "./components/SettingsPage";
import { normalizeLocale, persistLocale, type AppLocale } from "./i18n/locale";
import {
  analyzeFirstStar,
  analyzeRepository,
  getDashboard,
  getRepositoryDetail,
  getSettings,
  hasTauriRuntime,
  listRepositories,
  runAiFinder,
  saveSettings,
  startGitHubLogin,
  syncGitHubStars,
  testChatModel,
} from "./lib/api";
import type {
  DashboardPayload,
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
type AppView = "home" | "settings";

const emptyDashboard: DashboardPayload = {
  collections_count: 0,
  repositories_count: 0,
  failed_tasks_count: 0,
  total_tokens: 0,
  estimated_cost_usd: 0,
  github_login: null,
  last_synced_at: null,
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
};

export function App() {
  const { t, i18n } = useTranslation();
  const [settings, setSettings] = useState<SettingsPayload>(demoSettings);
  const [dashboard, setDashboard] = useState<DashboardPayload>(emptyDashboard);
  const [activeView, setActiveView] = useState<AppView>("home");
  const [homeMode, setHomeMode] = useState<HomeMode>("ai");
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
  const [isSyncing, setIsSyncing] = useState(false);
  const [isSavingAiSettings, setIsSavingAiSettings] = useState(false);
  const [isTestingChat, setIsTestingChat] = useState(false);
  const [isAnalyzingFirstStar, setIsAnalyzingFirstStar] = useState(false);
  const [isAnalyzingRepository, setIsAnalyzingRepository] = useState(false);
  const tauriRuntime = useMemo(() => hasTauriRuntime(), []);
  const currentLocale = normalizeLocale(i18n.resolvedLanguage ?? i18n.language);
  const formattedStatusMessage = formatMessage(t, statusMessage);
  const formattedCurrentStage = t(currentStage.key, currentStage.values);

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
      await refreshLocalState();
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

    setIsSyncing(true);
    setCurrentStage({ key: "app.syncingGithubStars" });
    setStatusMessage(null);
    try {
      const result = await syncGitHubStars();
      await refreshLocalState();
      setCurrentStage({ key: "app.githubSyncComplete" });
      setStatusMessage({
        key: "app.githubSyncQueued",
        values: {
          repositoriesUpserted: result.repositories_upserted,
          analysisTasksEnqueued: result.analysis_tasks_enqueued,
        },
      });
      reloadBrowseResultsIfActive();
    } catch (error) {
      setStatusMessage(getErrorMessage(error));
      setCurrentStage({ key: "app.githubSyncFailed" });
    } finally {
      setIsSyncing(false);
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

  const gitHubActionLabel = settings.github_configured
    ? isSyncing
      ? t("settings.syncing")
      : t("settings.syncStars")
    : isSigningIn
      ? t("settings.waitingForBrowser")
      : t("settings.connectGitHub");

  const isGitHubActionDisabled = settings.github_configured ? isSyncing : isSigningIn;
  const isGitHubActionPending = settings.github_configured ? isSyncing : isSigningIn;
  const handleGitHubAction = settings.github_configured ? handleSyncStars : handleGitHubLogin;
  const isSettingsOpen = activeView === "settings";

  return (
    <main className="min-h-screen bg-background text-foreground">
      <section className="mx-auto flex min-h-screen max-w-7xl flex-col gap-6 px-6 py-8">
        <HomeTopBar
          currentLocale={currentLocale}
          gitHubActionLabel={gitHubActionLabel}
          isGitHubActionDisabled={isGitHubActionDisabled}
          isGitHubActionPending={isGitHubActionPending}
          isSettingsOpen={isSettingsOpen}
          onGitHubAction={handleGitHubAction}
          onLocaleChange={handleLocaleChange}
          onOpenSettings={() => setActiveView("settings")}
        />

        {isSettingsOpen ? (
          <section className="grid min-w-0 gap-4" id="settings-panel">
            <button
              className="inline-flex min-h-10 w-fit items-center gap-2 rounded-md border px-3 text-sm font-medium hover:bg-muted"
              onClick={() => setActiveView("home")}
              type="button"
            >
              <ArrowLeft className="h-4 w-4" />
              <span>{t("settings.backToHome")}</span>
            </button>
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
        ) : (
          <section className="grid gap-6">
            <div className="flex min-w-0 flex-col gap-6">
              <section className="grid gap-3 xl:grid-cols-[minmax(260px,360px)_minmax(0,1fr)] xl:items-stretch">
                <HomeModeSwitch mode={homeMode} onModeChange={setHomeMode} />
                <HomeWorkspaceSummary
                  currentLocale={currentLocale}
                  currentStage={formattedCurrentStage}
                  estimatedCostUsd={dashboard.estimated_cost_usd}
                  failedTasksCount={dashboard.failed_tasks_count}
                  githubConfigured={settings.github_configured}
                  githubLogin={dashboard.github_login}
                  lastSyncedAt={dashboard.last_synced_at}
                  repositoriesCount={dashboard.repositories_count}
                  statusMessage={formattedStatusMessage}
                  totalTokens={dashboard.total_tokens}
                />
              </section>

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
                    isRuntimeAvailable={tauriRuntime}
                    onRunFinder={runAiFinder}
                    onSelectCandidate={handleOpenRepository}
                  />
                )}
              </section>
            </div>
          </section>
        )}
      </section>
    </main>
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
