import { useState } from "react";

import {
  purgeCurrentAccountAndSignOut,
  requestGitHubStarSync,
  signOutCurrentAccount,
  startGitHubLogin,
} from "../lib/api";
import { getErrorMessage } from "../lib/errors";
import type { SettingsPayload } from "../types";

type MessageDescriptor = {
  key: string;
  values?: Record<string, number | string>;
};

type StatusMessage = MessageDescriptor | string | null;
type AppView = "home" | "settings" | "jobs";

type UseGithubAccountActionsInput = {
  onActiveView: (view: AppView) => void;
  onCurrentStage: (message: MessageDescriptor) => void;
  onRefreshActivityCenter: () => Promise<unknown>;
  onRefreshJobCenter: () => Promise<unknown>;
  onRefreshLocalState: () => Promise<SettingsPayload | null>;
  onReloadBrowseResults: () => void;
  onSignedOut: (settings: SettingsPayload, message: MessageDescriptor | string) => void;
  onStatusMessage: (message: StatusMessage) => void;
  settings: SettingsPayload;
  tauriRuntime: boolean;
};

export function useGithubAccountActions({
  onActiveView,
  onCurrentStage,
  onRefreshActivityCenter,
  onRefreshJobCenter,
  onRefreshLocalState,
  onReloadBrowseResults,
  onSignedOut,
  onStatusMessage,
  settings,
  tauriRuntime,
}: UseGithubAccountActionsInput) {
  const [isSigningIn, setIsSigningIn] = useState(false);
  const [isPurgingCurrentAccount, setIsPurgingCurrentAccount] = useState(false);
  const [purgeAccountStatusMessage, setPurgeAccountStatusMessage] = useState<string | null>(null);

  async function handleGitHubLogin() {
    if (!tauriRuntime) {
      onStatusMessage({ key: "app.githubDesktopOnly" });
      return;
    }

    setIsSigningIn(true);
    onCurrentStage({ key: "app.waitingForGithubSignIn" });
    onStatusMessage({ key: "app.openingGithubBrowser" });
    try {
      const result = await startGitHubLogin();
      const [nextSettings] = await Promise.all([onRefreshLocalState(), onRefreshJobCenter()]);
      void onRefreshActivityCenter();
      onCurrentStage({ key: "app.githubConnected", values: { login: result.github_login } });
      if (nextSettings && (!nextSettings.chat_configured || !nextSettings.embedding_configured)) {
        onActiveView("settings");
        onStatusMessage({ key: "app.configureAiBeforeSync" });
      } else {
        onStatusMessage({ key: "app.githubConnectedReady" });
      }
      onReloadBrowseResults();
    } catch (error) {
      onStatusMessage(getErrorMessage(error));
      onCurrentStage({ key: "app.githubSignInFailed" });
    } finally {
      setIsSigningIn(false);
    }
  }

  async function handleSyncStars() {
    if (!tauriRuntime) {
      onStatusMessage({ key: "app.syncDesktopOnly" });
      return;
    }

    if (!settings.chat_configured || !settings.embedding_configured) {
      onActiveView("settings");
      onCurrentStage({ key: "app.githubConnected" });
      onStatusMessage({ key: "app.configureAiBeforeSync" });
      return;
    }

    onCurrentStage({ key: "app.syncingGithubStars" });
    onStatusMessage(null);
    try {
      const result = await requestGitHubStarSync();
      await Promise.all([onRefreshLocalState(), onRefreshJobCenter()]);
      void onRefreshActivityCenter();
      onCurrentStage({ key: "app.syncingGithubStars" });
      onStatusMessage(result.message);
      onReloadBrowseResults();
    } catch (error) {
      onStatusMessage(getErrorMessage(error));
      onCurrentStage({ key: "app.githubSyncFailed" });
    }
  }

  async function handleDisconnectGitHub() {
    if (!tauriRuntime) {
      onStatusMessage({ key: "app.githubDesktopOnly" });
      return;
    }

    try {
      const nextSettings = await signOutCurrentAccount();
      await Promise.all([onRefreshLocalState(), onRefreshJobCenter()]);
      onSignedOut(nextSettings, { key: "app.signedOut" });
    } catch (error) {
      onStatusMessage(getErrorMessage(error));
    }
  }

  async function handlePurgeCurrentAccountAndSignOut() {
    if (!tauriRuntime) {
      onStatusMessage({ key: "app.githubDesktopOnly" });
      return;
    }

    if (isPurgingCurrentAccount) {
      return;
    }

    setIsPurgingCurrentAccount(true);
    onStatusMessage(null);
    setPurgeAccountStatusMessage(null);
    try {
      const nextSettings = await purgeCurrentAccountAndSignOut();
      await Promise.all([onRefreshLocalState(), onRefreshJobCenter()]);
      onSignedOut(nextSettings, { key: "app.purgedAndSignedOut" });
    } catch (error) {
      const message = getErrorMessage(error);
      onStatusMessage(message);
      setPurgeAccountStatusMessage(message);
    } finally {
      setIsPurgingCurrentAccount(false);
    }
  }

  return {
    handleDisconnectGitHub,
    handleGitHubLogin,
    handlePurgeCurrentAccountAndSignOut,
    handleSyncStars,
    isPurgingCurrentAccount,
    isSigningIn,
    purgeAccountStatusMessage,
  };
}
