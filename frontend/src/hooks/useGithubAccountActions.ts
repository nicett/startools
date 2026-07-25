import { useRef, useState } from "react";

import {
  cancelGitHubLogin,
  completeGitHubLogin,
  purgeCurrentAccountAndSignOut,
  requestGitHubStarSync,
  signOutCurrentAccount,
  startGitHubLogin,
} from "../lib/api";
import { getErrorKind, getErrorMessage } from "../lib/errors";
import type {
  GitHubDeviceLoginFailureReason,
  GitHubDeviceLoginStartPayload,
  GitHubDeviceLoginState,
  GitHubLoginPayload,
  SettingsPayload,
} from "../types";

type MessageDescriptor = {
  key: string;
  values?: Record<string, number | string>;
};

type StatusMessage = MessageDescriptor | string | null;
type AppView = "home" | "settings" | "jobs";

function githubLoginFailureReason(kind: string | null): GitHubDeviceLoginFailureReason {
  switch (kind) {
    case "github_device_flow_disabled":
      return "device_flow_disabled";
    case "github_invalid_client":
      return "invalid_client";
    case "github_login_network":
      return "network";
    case "github_login_storage":
      return "storage";
    default:
      return "generic";
  }
}

function githubLoginStatusMessage(kind: string): MessageDescriptor {
  if (kind === "github_login_expired") {
    return { key: "login.device.status.expired" };
  }
  if (kind === "github_login_denied") {
    return { key: "login.device.status.denied" };
  }
  return { key: `login.device.failure.${githubLoginFailureReason(kind)}` };
}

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
  const [githubDeviceLogin, setGitHubDeviceLogin] = useState<GitHubDeviceLoginState>({
    status: "idle",
  });
  const [isPurgingCurrentAccount, setIsPurgingCurrentAccount] = useState(false);
  const [purgeAccountStatusMessage, setPurgeAccountStatusMessage] = useState<string | null>(null);
  const githubDeviceLoginRef = useRef<GitHubDeviceLoginState>({ status: "idle" });
  const githubLoginInFlightRef = useRef(false);
  const cancelledGitHubSessionsRef = useRef(new Set<string>());

  function updateGitHubDeviceLogin(next: GitHubDeviceLoginState) {
    githubDeviceLoginRef.current = next;
    setGitHubDeviceLogin(next);
  }

  async function finishSuccessfulGitHubLogin(
    session: GitHubDeviceLoginStartPayload,
    result: GitHubLoginPayload,
  ) {
    const [nextSettings] = await Promise.all([onRefreshLocalState(), onRefreshJobCenter()]);
    void onRefreshActivityCenter();
    if (cancelledGitHubSessionsRef.current.has(session.session_id)) {
      return;
    }
    onCurrentStage({ key: "app.githubConnected", values: { login: result.github_login } });
    if (nextSettings && (!nextSettings.chat_configured || !nextSettings.embedding_configured)) {
      onActiveView("settings");
      onStatusMessage({ key: "app.configureAiBeforeSync" });
    } else {
      onStatusMessage({ key: "app.githubConnectedReady" });
    }
    onReloadBrowseResults();
    updateGitHubDeviceLogin({
      status: "success",
      session,
      github_login: result.github_login,
    });
  }

  function handleGitHubCompletionError(
    session: GitHubDeviceLoginStartPayload,
    error: unknown,
  ) {
    if (cancelledGitHubSessionsRef.current.has(session.session_id)) {
      return;
    }
    const kind = getErrorKind(error);
    if (kind === "github_login_cancelled") {
      updateGitHubDeviceLogin({ status: "cancelled", session });
      return;
    }
    if (kind === "github_login_expired") {
      updateGitHubDeviceLogin({ status: "expired", session });
      onStatusMessage({ key: "login.device.status.expired" });
    } else if (kind === "github_login_denied") {
      updateGitHubDeviceLogin({ status: "denied", session });
      onStatusMessage({ key: "login.device.status.denied" });
    } else {
      const reason = githubLoginFailureReason(kind);
      updateGitHubDeviceLogin({ status: "failed", session, reason });
      onStatusMessage({ key: `login.device.failure.${reason}` });
    }
    onCurrentStage({ key: "app.githubSignInFailed" });
  }

  async function handleGitHubLogin() {
    if (!tauriRuntime) {
      onStatusMessage({ key: "app.githubDesktopOnly" });
      return;
    }

    if (githubLoginInFlightRef.current) {
      return;
    }
    githubLoginInFlightRef.current = true;
    setIsSigningIn(true);
    onCurrentStage({ key: "app.waitingForGithubSignIn" });
    onStatusMessage({ key: "app.openingGithubBrowser" });
    try {
      const session = await startGitHubLogin();
      updateGitHubDeviceLogin({ status: "waiting", session });
      try {
        const result = await completeGitHubLogin(session.session_id);
        await finishSuccessfulGitHubLogin(session, result);
      } catch (error) {
        handleGitHubCompletionError(session, error);
      }
    } catch (error) {
      const kind = getErrorKind(error);
      onStatusMessage(
        kind?.startsWith("github_") ? githubLoginStatusMessage(kind) : getErrorMessage(error),
      );
      onCurrentStage({ key: "app.githubSignInFailed" });
    } finally {
      githubLoginInFlightRef.current = false;
      setIsSigningIn(false);
    }
  }

  async function closeGitHubLoginDialog() {
    const current = githubDeviceLoginRef.current;
    if (current.status !== "waiting") {
      updateGitHubDeviceLogin({ status: "idle" });
      return;
    }

    cancelledGitHubSessionsRef.current.add(current.session.session_id);
    updateGitHubDeviceLogin({ status: "cancelled", session: current.session });
    setIsSigningIn(false);
    try {
      await cancelGitHubLogin(current.session.session_id);
    } catch {
      // Local cancellation wins even if the backend session already became terminal.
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
    closeGitHubLoginDialog,
    githubDeviceLogin,
    handleDisconnectGitHub,
    handleGitHubLogin,
    handlePurgeCurrentAccountAndSignOut,
    handleSyncStars,
    isPurgingCurrentAccount,
    isSigningIn,
    purgeAccountStatusMessage,
  };
}
