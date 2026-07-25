import { act, cleanup, renderHook, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";

import type { GitHubLoginPayload, SettingsPayload } from "../types";
import { useGithubAccountActions } from "./useGithubAccountActions";

const apiMocks = vi.hoisted(() => ({
  purgeCurrentAccountAndSignOut: vi.fn(),
  requestGitHubStarSync: vi.fn(),
  signOutCurrentAccount: vi.fn(),
  startGitHubLogin: vi.fn(),
}));

vi.mock("../lib/api", () => apiMocks);

const settings: SettingsPayload = {
  github_configured: false,
  github_authorization_state: "disconnected",
  chat_provider: null,
  chat_model: null,
  chat_api_key_set: false,
  embedding_api_key_set: false,
  chat_configured: true,
  chat_base_url: null,
  embedding_provider: null,
  embedding_model: null,
  embedding_configured: true,
  local_embedding_ready: false,
  embedding_base_url: null,
  active_embedding_provider: null,
  active_embedding_model: null,
  input_price_per_million: null,
  output_price_per_million: null,
  local_credentials_notice: "Stored locally",
  storage_usage: {
    sqlite_bytes: 0,
    vector_bytes: 0,
    total_bytes: 0,
    calculated_at: 0,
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

function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (reason?: unknown) => void;
  const promise = new Promise<T>((resolvePromise, rejectPromise) => {
    resolve = resolvePromise;
    reject = rejectPromise;
  });
  return { promise, reject, resolve };
}

function makeInput(overrides: Partial<SettingsPayload> = {}) {
  return {
    onActiveView: vi.fn(),
    onCurrentStage: vi.fn(),
    onRefreshActivityCenter: vi.fn().mockResolvedValue(undefined),
    onRefreshJobCenter: vi.fn().mockResolvedValue(undefined),
    onRefreshLocalState: vi.fn().mockResolvedValue({ ...settings, ...overrides }),
    onReloadBrowseResults: vi.fn(),
    onSignedOut: vi.fn(),
    onStatusMessage: vi.fn(),
    settings,
    tauriRuntime: true,
  };
}

beforeEach(() => {
  apiMocks.startGitHubLogin.mockResolvedValue({ github_login: "octo" });
});

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

test("starts one browser login while in flight and refreshes state after success", async () => {
  const login = deferred<GitHubLoginPayload>();
  apiMocks.startGitHubLogin.mockReturnValue(login.promise);
  const input = makeInput();
  const { result } = renderHook(() => useGithubAccountActions(input));

  act(() => {
    void result.current.handleGitHubLogin();
    void result.current.handleGitHubLogin();
  });

  expect(apiMocks.startGitHubLogin).toHaveBeenCalledTimes(1);
  expect(result.current.isSigningIn).toBe(true);
  expect(input.onCurrentStage).toHaveBeenCalledWith({ key: "app.waitingForGithubSignIn" });
  expect(input.onStatusMessage).toHaveBeenCalledWith({ key: "app.openingGithubBrowser" });

  login.resolve({ github_login: "octo" });
  await waitFor(() => expect(result.current.isSigningIn).toBe(false));
  expect(input.onRefreshLocalState).toHaveBeenCalledTimes(1);
  expect(input.onRefreshJobCenter).toHaveBeenCalledTimes(1);
  expect(input.onRefreshActivityCenter).toHaveBeenCalledTimes(1);
  expect(input.onCurrentStage).toHaveBeenLastCalledWith({
    key: "app.githubConnected",
    values: { login: "octo" },
  });
  expect(input.onReloadBrowseResults).toHaveBeenCalledTimes(1);
});

test("routes to AI settings after a successful login when configuration is incomplete", async () => {
  const input = makeInput({ chat_configured: false });
  const { result } = renderHook(() => useGithubAccountActions(input));

  await act(async () => result.current.handleGitHubLogin());

  expect(input.onActiveView).toHaveBeenCalledWith("settings");
  expect(input.onStatusMessage).toHaveBeenLastCalledWith({
    key: "app.configureAiBeforeSync",
  });
});

test("keeps a successful login when the best-effort activity refresh fails", async () => {
  const input = makeInput();
  const activityRefresh = Promise.reject(new Error("activity refresh failed"));
  const activityRefreshCatch = vi.spyOn(activityRefresh, "catch");
  input.onRefreshActivityCenter.mockReturnValue(activityRefresh);
  const { result } = renderHook(() => useGithubAccountActions(input));
  const unhandledRejection = vi.fn();
  window.addEventListener("unhandledrejection", unhandledRejection);

  try {
    await act(async () => result.current.handleGitHubLogin());
    await waitFor(() => expect(result.current.isSigningIn).toBe(false));
    await new Promise((resolve) => setTimeout(resolve, 0));

    expect(activityRefreshCatch).toHaveBeenCalled();
    expect(unhandledRejection).not.toHaveBeenCalled();
    expect(input.onCurrentStage).toHaveBeenLastCalledWith({
      key: "app.githubConnected",
      values: { login: "octo" },
    });
    expect(input.onStatusMessage).toHaveBeenLastCalledWith({ key: "app.githubConnectedReady" });
    expect(input.onReloadBrowseResults).toHaveBeenCalledTimes(1);
  } finally {
    window.removeEventListener("unhandledrejection", unhandledRejection);
  }
});

describe.each([
  ["github_login_unavailable", "login.oauth.failure.unavailable"],
  ["github_login_in_progress", "login.oauth.failure.inProgress"],
  ["github_login_browser", "login.oauth.failure.browser"],
  ["github_login_callback", "login.oauth.failure.callback"],
  ["github_login_timeout", "login.oauth.failure.timeout"],
  ["github_login_denied", "login.oauth.failure.denied"],
  ["github_login_network", "login.oauth.failure.network"],
  ["github_login_storage", "login.oauth.failure.storage"],
  ["github_login_failed", "login.oauth.failure.generic"],
  ["unknown", "login.oauth.failure.generic"],
] as const)("browser login failure %s", (kind, key) => {
  test("uses the localized error key without backend English", async () => {
    apiMocks.startGitHubLogin.mockRejectedValue({ kind, message: "backend English error" });
    const input = makeInput();
    const { result } = renderHook(() => useGithubAccountActions(input));

    await act(async () => result.current.handleGitHubLogin());

    expect(input.onStatusMessage).toHaveBeenLastCalledWith({ key });
    expect(input.onStatusMessage).not.toHaveBeenCalledWith("backend English error");
    expect(result.current.isSigningIn).toBe(false);
  });
});

test("does not call the API outside the Tauri runtime", async () => {
  const input = { ...makeInput(), tauriRuntime: false };
  const { result } = renderHook(() => useGithubAccountActions(input));

  await act(async () => result.current.handleGitHubLogin());

  expect(apiMocks.startGitHubLogin).not.toHaveBeenCalled();
  expect(input.onStatusMessage).toHaveBeenCalledWith({ key: "app.githubDesktopOnly" });
});

test("releases the login lock after failure so a later click can retry", async () => {
  apiMocks.startGitHubLogin.mockRejectedValueOnce({
    kind: "github_login_network",
    message: "backend English error",
  });
  apiMocks.startGitHubLogin.mockResolvedValueOnce({ github_login: "octo" });
  const input = makeInput();
  const { result } = renderHook(() => useGithubAccountActions(input));

  await act(async () => result.current.handleGitHubLogin());
  expect(result.current.isSigningIn).toBe(false);

  await act(async () => result.current.handleGitHubLogin());
  expect(apiMocks.startGitHubLogin).toHaveBeenCalledTimes(2);
  expect(input.onReloadBrowseResults).toHaveBeenCalledTimes(1);
});
