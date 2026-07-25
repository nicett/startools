import { act, cleanup, renderHook, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";

import type {
  GitHubDeviceLoginStartPayload,
  GitHubLoginPayload,
  SettingsPayload,
} from "../types";
import { useGithubAccountActions } from "./useGithubAccountActions";

const apiMocks = vi.hoisted(() => ({
  cancelGitHubLogin: vi.fn(),
  completeGitHubLogin: vi.fn(),
  purgeCurrentAccountAndSignOut: vi.fn(),
  requestGitHubStarSync: vi.fn(),
  signOutCurrentAccount: vi.fn(),
  startGitHubLogin: vi.fn(),
}));

vi.mock("../lib/api", () => apiMocks);

const deviceSession: GitHubDeviceLoginStartPayload = {
  session_id: "opaque-session-id",
  user_code: "ABCD-EFGH",
  verification_uri: "https://github.com/login/device",
  expires_at_ts: 1_900_000_000,
  interval_seconds: 5,
  browser_opened: true,
};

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
  apiMocks.startGitHubLogin.mockResolvedValue(deviceSession);
  apiMocks.cancelGitHubLogin.mockResolvedValue({ cancelled: true });
});

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

test("starts once, exposes the safe session, and completes login", async () => {
  const completion = deferred<GitHubLoginPayload>();
  apiMocks.completeGitHubLogin.mockReturnValue(completion.promise);
  const input = makeInput();
  const { result } = renderHook(() => useGithubAccountActions(input));

  act(() => {
    void result.current.handleGitHubLogin();
    void result.current.handleGitHubLogin();
  });

  await waitFor(() => expect(result.current.githubDeviceLogin.status).toBe("waiting"));
  expect(apiMocks.startGitHubLogin).toHaveBeenCalledTimes(1);
  expect(apiMocks.completeGitHubLogin).toHaveBeenCalledWith(deviceSession.session_id);
  expect(result.current.githubDeviceLogin).toEqual({ status: "waiting", session: deviceSession });

  completion.resolve({ github_login: "octo" });
  await waitFor(() => expect(result.current.githubDeviceLogin.status).toBe("success"));
  expect(input.onRefreshLocalState).toHaveBeenCalledTimes(1);
  expect(input.onRefreshJobCenter).toHaveBeenCalledTimes(1);
  expect(input.onRefreshActivityCenter).toHaveBeenCalledTimes(1);
  expect(input.onReloadBrowseResults).toHaveBeenCalledTimes(1);
});

test("routes to AI settings after a successful login when configuration is incomplete", async () => {
  apiMocks.completeGitHubLogin.mockResolvedValue({ github_login: "octo" });
  const input = makeInput({ chat_configured: false });
  const { result } = renderHook(() => useGithubAccountActions(input));

  await act(async () => result.current.handleGitHubLogin());

  expect(result.current.githubDeviceLogin.status).toBe("success");
  expect(input.onActiveView).toHaveBeenCalledWith("settings");
  expect(input.onStatusMessage).toHaveBeenLastCalledWith({
    key: "app.configureAiBeforeSync",
  });
});

test("maps a start failure by stable kind instead of displaying backend English", async () => {
  apiMocks.startGitHubLogin.mockRejectedValue({
    kind: "github_login_network",
    message: "backend English",
  });
  const input = makeInput();
  const { result } = renderHook(() => useGithubAccountActions(input));

  await act(async () => result.current.handleGitHubLogin());

  expect(result.current.githubDeviceLogin.status).toBe("idle");
  expect(input.onStatusMessage).toHaveBeenLastCalledWith({
    key: "app.githubLoginFailure.network",
  });
  expect(input.onStatusMessage).not.toHaveBeenCalledWith("backend English");
});

test("cancels the opaque waiting session and ignores a racing completion error", async () => {
  const completion = deferred<GitHubLoginPayload>();
  apiMocks.completeGitHubLogin.mockReturnValue(completion.promise);
  const input = makeInput();
  const { result } = renderHook(() => useGithubAccountActions(input));
  act(() => {
    void result.current.handleGitHubLogin();
  });
  await waitFor(() => expect(result.current.githubDeviceLogin.status).toBe("waiting"));

  await act(async () => result.current.closeGitHubLoginDialog());
  expect(apiMocks.cancelGitHubLogin).toHaveBeenCalledWith(deviceSession.session_id);
  expect(result.current.githubDeviceLogin.status).toBe("cancelled");

  completion.reject({ kind: "github_login_cancelled", message: "cancelled" });
  await act(async () => Promise.resolve());
  expect(result.current.githubDeviceLogin.status).toBe("cancelled");
});

describe.each([
  ["github_login_expired", "expired", null],
  ["github_login_denied", "denied", null],
  ["github_device_flow_disabled", "failed", "device_flow_disabled"],
  ["github_invalid_client", "failed", "invalid_client"],
  ["github_login_network", "failed", "network"],
  ["github_login_storage", "failed", "storage"],
  ["github_login_failed", "failed", "generic"],
] as const)("completion error %s", (kind, expectedStatus, expectedReason) => {
  test("maps to typed device-login state without displaying backend text", async () => {
    apiMocks.completeGitHubLogin.mockRejectedValue({ kind, message: "backend English" });
    const input = makeInput();
    const { result } = renderHook(() => useGithubAccountActions(input));

    await act(async () => result.current.handleGitHubLogin());

    expect(result.current.githubDeviceLogin.status).toBe(expectedStatus);
    if (expectedReason !== null && result.current.githubDeviceLogin.status === "failed") {
      expect(result.current.githubDeviceLogin.reason).toBe(expectedReason);
    }
    expect(input.onStatusMessage).not.toHaveBeenCalledWith("backend English");
  });
});
