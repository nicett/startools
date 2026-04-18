import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";

import { CollectionGallery } from "./components/CollectionGallery";
import { ProgressPanel } from "./components/ProgressPanel";
import { SearchBox } from "./components/SearchBox";
import { SearchResults } from "./components/SearchResults";
import { SettingsPage } from "./components/SettingsPage";
import { normalizeLocale, persistLocale, type AppLocale } from "./i18n/locale";
import {
  analyzeFirstStar,
  getDashboard,
  getSettings,
  hasTauriRuntime,
  saveSettings,
  startGitHubLogin,
  syncGitHubStars,
  testChatModel,
} from "./lib/api";
import type {
  CollectionSummary,
  DashboardPayload,
  SaveSettingsInput,
  SearchResultItem,
  SettingsPayload,
} from "./types";

const demoCollections: CollectionSummary[] = [];
const demoResults: SearchResultItem[] = [];
const emptyDashboard: DashboardPayload = {
  collections_count: 0,
  repositories_count: 0,
  failed_tasks_count: 0,
  total_tokens: 0,
  estimated_cost_usd: 0,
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

type MessageDescriptor = {
  key: string;
  values?: Record<string, number | string>;
};

export function App() {
  const { t, i18n } = useTranslation();
  const [query, setQuery] = useState("");
  const [settings, setSettings] = useState<SettingsPayload>(demoSettings);
  const [dashboard, setDashboard] = useState<DashboardPayload>(emptyDashboard);
  const [currentStage, setCurrentStage] = useState<MessageDescriptor>({
    key: "app.browserPreviewStage",
  });
  const [statusMessage, setStatusMessage] = useState<MessageDescriptor | string | null>(
    { key: "app.browserPreviewStatus" },
  );
  const [isSigningIn, setIsSigningIn] = useState(false);
  const [isSyncing, setIsSyncing] = useState(false);
  const [isSavingAiSettings, setIsSavingAiSettings] = useState(false);
  const [isTestingChat, setIsTestingChat] = useState(false);
  const [isAnalyzingFirstStar, setIsAnalyzingFirstStar] = useState(false);
  const searchHintId = "semantic-search-hint";
  const tauriRuntime = useMemo(() => hasTauriRuntime(), []);
  const currentLocale = normalizeLocale(i18n.resolvedLanguage ?? i18n.language);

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
    } catch (error) {
      setCurrentStage({ key: "app.repositoryAnalysisFailed" });
      setStatusMessage(getErrorMessage(error));
    } finally {
      setIsAnalyzingFirstStar(false);
    }
  }

  return (
    <main className="min-h-screen bg-background text-foreground">
      <section className="mx-auto grid min-h-screen max-w-7xl gap-6 px-6 py-8 xl:grid-cols-[minmax(0,1.75fr)_minmax(320px,0.9fr)]">
        <div className="flex flex-col gap-6">
          <header className="flex flex-col gap-4 rounded-md border p-6">
            <div>
              <p className="text-sm text-muted-foreground">{t("app.subtitle")}</p>
              <h1 className="text-3xl font-semibold tracking-normal">StarTools</h1>
            </div>
            <SearchBox
              hintId={searchHintId}
              isSubmitDisabled
              query={query}
              onQueryChange={setQuery}
              onSubmit={() => undefined}
            />
          </header>

          <ProgressPanel
            currentStage={t(currentStage.key, currentStage.values)}
            repositoriesCount={dashboard.repositories_count}
            totalTokens={dashboard.total_tokens}
            estimatedCostUsd={dashboard.estimated_cost_usd}
            failedTasksCount={dashboard.failed_tasks_count}
          />

          <section className="grid gap-4 lg:grid-cols-[minmax(0,1.35fr)_minmax(280px,0.85fr)]">
            <CollectionGallery collections={demoCollections} isAnalyzing={false} />
            <section className="rounded-md border p-4">
              <div className="mb-4">
                <h2 className="text-xl font-semibold">{t("search.panelTitle")}</h2>
                <p className="mt-1 text-sm text-muted-foreground">
                  {t("search.panelDescription")}
                </p>
              </div>
              <SearchResults results={demoResults} />
            </section>
          </section>
        </div>

        <aside className="flex flex-col gap-6">
          <SettingsPage
            settings={settings}
            currentLocale={currentLocale}
            isSigningIn={isSigningIn}
            isSyncing={isSyncing}
            isSavingAiSettings={isSavingAiSettings}
            isTestingChat={isTestingChat}
            isAnalyzingFirstStar={isAnalyzingFirstStar}
            statusMessage={formatMessage(t, statusMessage)}
            onLocaleChange={handleLocaleChange}
            onSignInWithGitHub={handleGitHubLogin}
            onSyncStars={handleSyncStars}
            onSaveAiSettings={handleSaveAiSettings}
            onTestChatConnection={handleTestChatConnection}
            onAnalyzeFirstStar={handleAnalyzeFirstStar}
          />
        </aside>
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
