import { type ComponentProps, type ReactNode, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";

import { AiFinderPanel } from "./components/AiFinderPanel";
import { AppShell } from "./components/AppShell";
import { RepositoryBrowser } from "./components/RepositoryBrowser";
import { RepositoryDetailPage } from "./components/RepositoryDetailPage";
import { JobCenterPage } from "./components/JobCenterPage";
import { GitHubDeviceLoginDialog } from "./components/GitHubDeviceLoginDialog";
import { LoginPage } from "./components/LoginPage";
import { SettingsPage } from "./components/SettingsPage";
import { WorkspaceContent } from "./components/WorkspaceContent";
import { WorkspaceDrawers } from "./components/WorkspaceDrawers";
import { WorkspaceToolbarStatus } from "./components/WorkspaceToolbarStatus";
import { useActivityCenterState } from "./hooks/useActivityCenterState";
import { useAdaptivePolling } from "./hooks/useAdaptivePolling";
import { useAiSettingsActions } from "./hooks/useAiSettingsActions";
import { useAppSessionState, type MessageDescriptor } from "./hooks/useAppSessionState";
import { useDocumentVisibility } from "./hooks/useDocumentVisibility";
import { useEventRefresh } from "./hooks/useEventRefresh";
import { useGithubAccountActions } from "./hooks/useGithubAccountActions";
import { useJobCenterState } from "./hooks/useJobCenterState";
import { useLocalEmbeddingModels } from "./hooks/useLocalEmbeddingModels";
import { useRepositoryAnalysisAction } from "./hooks/useRepositoryAnalysisAction";
import { useRepositoryBrowser } from "./hooks/useRepositoryBrowser";
import { normalizeLocale, persistLocale, type AppLocale } from "./i18n/locale";
import {
  hasTauriRuntime,
  openExternalUrl,
  runAiFinder,
} from "./lib/api";
import { listenToActivityEvents } from "./lib/activityEvents";
import { getErrorMessage } from "./lib/errors";
import { listenToJobEvents } from "./lib/jobEvents";
import type { SettingsPayload } from "./types";

type HomeMode = "ai" | "browse";
type AppView = "home" | "settings" | "jobs";

type SettingsPageAccountActionProps = ComponentProps<typeof SettingsPage> & {
  onPurgeCurrentAccountAndSignOut?: () => void | Promise<void>;
  onSignOutCurrentAccount?: () => void | Promise<void>;
};

const SettingsPageWithAccountActions =
  SettingsPage as unknown as (props: SettingsPageAccountActionProps) => ReactNode;

export function App() {
  const { t, i18n } = useTranslation();
  const [activeView, setActiveView] = useState<AppView>("home");
  const [homeMode, setHomeMode] = useState<HomeMode>("ai");
  const [isActivityDrawerOpen, setIsActivityDrawerOpen] = useState(false);
  const [isBackgroundJobsDrawerOpen, setIsBackgroundJobsDrawerOpen] = useState(false);
  const isDocumentVisible = useDocumentVisibility();
  const tauriRuntime = useMemo(() => hasTauriRuntime(), []);
  const {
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
  } = useAppSessionState({ tauriRuntime });
  const repositoryBrowser = useRepositoryBrowser({
    isBrowseActive: homeMode === "browse",
    runtimeUnavailableMessage: t("detail.runtimeUnavailable"),
    tauriRuntime,
  });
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

  const activityCenter = useActivityCenterState({ tauriRuntime });

  const jobCenter = useJobCenterState({
    onRefreshActivityCenter: activityCenter.refreshActivityCenter,
    onRefreshLocalState: refreshLocalState,
    onStatusMessage: setStatusMessage,
    tauriRuntime,
  });
  const githubAccount = useGithubAccountActions({
    onActiveView: setActiveView,
    onCurrentStage: setCurrentStage,
    onRefreshActivityCenter: activityCenter.refreshActivityCenter,
    onRefreshJobCenter: jobCenter.refreshJobCenter,
    onRefreshLocalState: refreshLocalState,
    onReloadBrowseResults: repositoryBrowser.reloadBrowseResultsIfActive,
    onSignedOut: applySignedOutState,
    onStatusMessage: setStatusMessage,
    settings,
    tauriRuntime,
  });
  const aiSettingsActions = useAiSettingsActions({
    onCurrentStage: setCurrentStage,
    onRefreshActivityCenter: activityCenter.refreshActivityCenter,
    onSettingsChanged: setSettings,
    onStatusMessage: setStatusMessage,
    tauriRuntime,
  });

  const localEmbedding = useLocalEmbeddingModels({
    isDocumentVisible,
    isSettingsActive: activeView === "settings",
    onRefreshActivityCenter: activityCenter.refreshActivityCenter,
    onRefreshJobCenter: jobCenter.refreshJobCenter,
    onSettingsChanged: setSettings,
    onStatusMessage: setStatusMessage,
    tauriRuntime,
  });
  const repositoryAnalysis = useRepositoryAnalysisAction({
    detailRepository: repositoryBrowser.detailRepository,
    onCurrentStage: setCurrentStage,
    onDashboardChanged: setDashboard,
    onRefreshActivityCenter: activityCenter.refreshActivityCenter,
    onReloadBrowseResults: repositoryBrowser.reloadBrowseResultsIfActive,
    onStatusMessage: setStatusMessage,
    tauriRuntime,
  });

  useAdaptivePolling(
    tauriRuntime && isDocumentVisible,
    async () => {
      const payload = await jobCenter.refreshJobCenter();
      const hasActiveJobs = (payload?.overview.running_count ?? 0) > 0;
      return hasActiveJobs ? 2000 : 12000;
    },
    12000,
    [isDocumentVisible, jobCenter.refreshJobCenter, tauriRuntime],
  );

  useEventRefresh(
    tauriRuntime && isDocumentVisible,
    listenToActivityEvents,
    activityCenter.refreshActivityCenter,
    150,
    [isDocumentVisible, activityCenter.refreshActivityCenter, tauriRuntime],
  );

  useEventRefresh(
    tauriRuntime && isDocumentVisible,
    listenToJobEvents,
    jobCenter.refreshJobCenter,
    150,
    [isDocumentVisible, jobCenter.refreshJobCenter, tauriRuntime],
  );

  useAdaptivePolling(
    tauriRuntime && isDocumentVisible,
    async () => {
      const payload = await activityCenter.refreshActivityCenter();
      const hasActiveWork =
        (payload?.summary.active_count ?? 0) > 0 || (payload?.summary.failed_count ?? 0) > 0;
      return hasActiveWork ? 2000 : 12000;
    },
    12000,
    [isDocumentVisible, activityCenter.refreshActivityCenter, tauriRuntime],
  );

  async function handleLocaleChange(locale: AppLocale) {
    persistLocale(locale);
    await i18n.changeLanguage(locale);
  }

  function clearSignedInViewState() {
    jobCenter.clearJobCenter();
    repositoryBrowser.clearSignedInViewState();
  }

  function applySignedOutState(
    nextSettings: SettingsPayload,
    message: MessageDescriptor | string,
  ) {
    setSettings(nextSettings);
    resetDashboard();
    clearSignedInViewState();
    setActiveView("home");
    setHomeMode("ai");
    setCurrentStage({ key: "app.connectGithubPrompt" });
    setStatusMessage(message);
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

  const isSettingsOpen = activeView === "settings";
  const isJobCenterOpen = activeView === "jobs";
  const isSyncing =
    jobCenter.jobCenterPayload?.items.some(
      (item) =>
        item.kind === "sync_stars" &&
        (item.status === "pending" || item.status === "running" || item.status === "waiting"),
    ) ?? false;
  const workspaceTitle = isJobCenterOpen
    ? t("jobs.title")
    : isSettingsOpen
      ? t("settings.title")
      : repositoryBrowser.isDetailOpen && repositoryBrowser.detailRepository
        ? repositoryBrowser.detailRepository.full_name
        : homeMode === "browse"
          ? t("home.mode.browse")
          : t("home.mode.ai");

  function switchToHomeMode(mode: HomeMode) {
    setActiveView("home");
    setHomeMode(mode);
  }

  if (!settings.github_configured) {
    return (
      <>
        <LoginPage
          authorizationState={settings.github_authorization_state}
          currentLocale={currentLocale}
          isLoadingSession={isInitialSessionLoading}
          isSigningIn={githubAccount.isSigningIn}
          statusMessage={formattedStatusMessage}
          onLocaleChange={handleLocaleChange}
          onSignInWithGitHub={githubAccount.handleGitHubLogin}
        />
        <GitHubDeviceLoginDialog
          state={githubAccount.githubDeviceLogin}
          onClose={githubAccount.closeGitHubLoginDialog}
          onOpenBrowser={handleOpenExternalUrl}
        />
      </>
    );
  }

  const workspaceToolbar = (
    <WorkspaceToolbarStatus
      activityPayload={activityCenter.activityPayload}
      jobCenterPayload={jobCenter.jobCenterPayload}
      currentLocale={currentLocale}
      currentStage={toolbarCurrentStage}
      failedRepositoriesCount={dashboard.failed_repositories_count}
      githubConfigured={settings.github_configured}
      githubLogin={dashboard.github_login}
      isSigningIn={githubAccount.isSigningIn}
      isSyncing={isSyncing}
      lastSyncedAt={dashboard.last_synced_at_ts}
      onConnectGitHub={githubAccount.handleGitHubLogin}
      onOpenFailedJobs={() => {
        jobCenter.setJobCenterFilter("failed");
        setActiveView("jobs");
        setIsBackgroundJobsDrawerOpen(false);
      }}
      onOpenJobCenter={() => {
        jobCenter.setJobCenterFilter("all");
        setActiveView("jobs");
        setIsBackgroundJobsDrawerOpen(false);
      }}
      onOpenActivityCenter={() => setIsActivityDrawerOpen(true)}
      onOpenBackgroundJobsDrawer={() => setIsBackgroundJobsDrawerOpen(true)}
      onSyncStars={githubAccount.handleSyncStars}
      pendingRepositoriesCount={dashboard.pending_repositories_count}
      repositoriesCount={dashboard.repositories_count}
      runningRepositoriesCount={dashboard.running_repositories_count}
      statusMessage={toolbarStatusMessage}
    />
  );

  const settingsView = (
    <section className="grid min-w-0 gap-4" id="settings-panel">
      <SettingsPageWithAccountActions
        settings={settings}
        localEmbeddingModels={localEmbedding.localEmbeddingModels}
        currentLocale={currentLocale}
        isSigningIn={githubAccount.isSigningIn}
        isSyncing={isSyncing}
        isSavingAiSettings={aiSettingsActions.isSavingAiSettings}
        isTestingChat={aiSettingsActions.isTestingChat}
        isPurgingCurrentAccount={githubAccount.isPurgingCurrentAccount}
        isInstallingLocalEmbeddingModel={localEmbedding.isInstallingLocalEmbeddingModel}
        installingLocalEmbeddingModelId={localEmbedding.installingLocalEmbeddingModelId}
        deletingLocalEmbeddingModelId={localEmbedding.deletingLocalEmbeddingModelId}
        localEmbeddingInstallProgress={localEmbedding.localEmbeddingInstallProgress}
        localEmbeddingInstallSpeedBytesPerSecond={
          localEmbedding.localEmbeddingInstallSpeedBytesPerSecond
        }
        statusMessage={formattedStatusMessage}
        purgeStatusMessage={githubAccount.purgeAccountStatusMessage}
        onLocaleChange={handleLocaleChange}
        onSignInWithGitHub={githubAccount.handleGitHubLogin}
        onSyncStars={githubAccount.handleSyncStars}
        onSaveAiSettings={aiSettingsActions.handleSaveAiSettings}
        onSignOutCurrentAccount={githubAccount.handleDisconnectGitHub}
        onPurgeCurrentAccountAndSignOut={githubAccount.handlePurgeCurrentAccountAndSignOut}
        onInstallLocalEmbeddingModel={localEmbedding.handleInstallLocalEmbeddingModel}
        onDeleteLocalEmbeddingModel={localEmbedding.handleDeleteLocalEmbeddingModel}
        onOpenActivityCenter={() => setIsActivityDrawerOpen(true)}
        onTestChatConnection={aiSettingsActions.handleTestChatConnection}
      />
    </section>
  );

  const jobCenterView = (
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
        filter={jobCenter.jobCenterFilter}
        isRetryingFailedJobs={jobCenter.isRetryingFailedJobs}
        payload={jobCenter.jobCenterPayload}
        onFilterChange={jobCenter.setJobCenterFilter}
        onRetryFailedJobs={jobCenter.handleRetryFailedJobs}
        onRetrySelectedJobItems={jobCenter.handleRetrySelectedJobItems}
      />
    </section>
  );

  const homeView = (
    <WorkspaceContent
      homeMode={homeMode}
      isDetailOpen={repositoryBrowser.isDetailOpen}
      detailView={
        <RepositoryDetailPage
          errorMessage={repositoryBrowser.detailErrorMessage}
          isAnalyzing={repositoryAnalysis.isAnalyzingRepository}
          isLoading={repositoryBrowser.isDetailLoading}
          repository={repositoryBrowser.detailRepository}
          onAnalyze={repositoryAnalysis.handleAnalyzeRepository}
          onBack={repositoryBrowser.handleBackToResults}
          onOpenExternalUrl={handleOpenExternalUrl}
        />
      }
      browseView={
        <RepositoryBrowser
          errorMessage={repositoryBrowser.browseErrorMessage}
          isLoading={repositoryBrowser.isBrowseLoading}
          repositories={repositoryBrowser.browseRepositories}
          total={repositoryBrowser.browseTotal}
          onInputChange={repositoryBrowser.handleBrowseInputChange}
          onOpenRepository={repositoryBrowser.handleOpenRepository}
        />
      }
      finderView={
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
          onSelectCandidate={repositoryBrowser.handleOpenRepository}
          repositoryCount={dashboard.repositories_count}
        />
      }
    />
  );

  const workspaceDrawers = (
    <WorkspaceDrawers
      currentLocale={currentLocale}
      isActivityDrawerOpen={isActivityDrawerOpen}
      isBackgroundJobsDrawerOpen={isBackgroundJobsDrawerOpen}
      activityPayload={activityCenter.activityPayload}
      jobCenterPayload={jobCenter.jobCenterPayload}
      onCloseActivityDrawer={() => setIsActivityDrawerOpen(false)}
      onCloseBackgroundJobsDrawer={() => setIsBackgroundJobsDrawerOpen(false)}
      onOpenJobCenter={() => {
        jobCenter.setJobCenterFilter("all");
        setActiveView("jobs");
        setIsBackgroundJobsDrawerOpen(false);
      }}
    />
  );

  return (
    <>
      <AppShell
        activeView={activeView}
        homeMode={homeMode}
        workspaceTitle={workspaceTitle}
        toolbar={workspaceToolbar}
        drawers={workspaceDrawers}
        onSwitchHomeMode={switchToHomeMode}
        onOpenJobs={() => {
          jobCenter.setJobCenterFilter("all");
          setActiveView("jobs");
        }}
        onOpenSettings={() => setActiveView("settings")}
      >
        {isSettingsOpen ? settingsView : isJobCenterOpen ? jobCenterView : homeView}
      </AppShell>
      <GitHubDeviceLoginDialog
        state={githubAccount.githubDeviceLogin}
        onClose={githubAccount.closeGitHubLoginDialog}
        onOpenBrowser={handleOpenExternalUrl}
      />
    </>
  );
}

export default App;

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
