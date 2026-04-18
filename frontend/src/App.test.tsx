import { cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import App from "./App";
import i18n from "./i18n";
import type { DashboardPayload, RepositoryListItem, SettingsPayload } from "./types";

const apiMocks = vi.hoisted(() => ({
  analyzeFirstStar: vi.fn(),
  getDashboard: vi.fn(),
  getSettings: vi.fn(),
  hasTauriRuntime: vi.fn(),
  listRepositories: vi.fn(),
  saveSettings: vi.fn(),
  startGitHubLogin: vi.fn(),
  syncGitHubStars: vi.fn(),
  testChatModel: vi.fn(),
}));

vi.mock("./lib/api", () => apiMocks);

const disconnectedSettings: SettingsPayload = {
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

const connectedSettings: SettingsPayload = {
  ...disconnectedSettings,
  github_configured: true,
};

const emptyDashboard: DashboardPayload = {
  collections_count: 0,
  repositories_count: 0,
  failed_tasks_count: 0,
  total_tokens: 0,
  estimated_cost_usd: 0,
  github_login: null,
  last_synced_at: null,
};

const connectedDashboard: DashboardPayload = {
  ...emptyDashboard,
  repositories_count: 12,
  github_login: "octo",
  last_synced_at: "2026-04-18T10:00:00Z",
};

const browseRepository: RepositoryListItem = {
  id: 42,
  full_name: "tauri-apps/tauri",
  description: "Desktop apps",
  primary_language: "Rust",
  topics: ["desktop"],
  starred_at: "2026-04-01T09:00:00Z",
  pushed_at: "2026-04-15T10:00:00Z",
  archived: false,
  analysis_status: "ready",
  quality_score: 91,
  risk_level: "low",
  ai_summary_snippet: "Desktop framework",
};

const syncedBrowseRepository: RepositoryListItem = {
  ...browseRepository,
  id: 43,
  full_name: "vitejs/vite",
  description: "Frontend tooling",
  primary_language: "TypeScript",
  topics: ["frontend"],
  analysis_status: "pending",
  quality_score: null,
  risk_level: null,
  ai_summary_snippet: null,
};

describe("App home shell", () => {
  afterEach(() => {
    cleanup();
  });

  beforeEach(async () => {
    vi.resetAllMocks();
    apiMocks.hasTauriRuntime.mockReturnValue(false);
    apiMocks.getSettings.mockResolvedValue(disconnectedSettings);
    apiMocks.getDashboard.mockResolvedValue(emptyDashboard);
    apiMocks.listRepositories.mockResolvedValue({ total: 0, repositories: [] });
    apiMocks.saveSettings.mockResolvedValue(disconnectedSettings);
    apiMocks.startGitHubLogin.mockResolvedValue({
      github_login: "octo",
      sync: {
        pages_fetched: 1,
        starred_seen: 12,
        repositories_upserted: 12,
        repositories_unstarred: 0,
        analysis_tasks_enqueued: 12,
      },
    });
    apiMocks.syncGitHubStars.mockResolvedValue({
      pages_fetched: 1,
      starred_seen: 12,
      repositories_upserted: 12,
      repositories_unstarred: 0,
      analysis_tasks_enqueued: 3,
    });
    apiMocks.testChatModel.mockResolvedValue({
      provider: "openai-compatible",
      model: "gpt-4o-mini",
      message: "ok",
    });
    apiMocks.analyzeFirstStar.mockResolvedValue({
      analyzed: false,
      repository_id: null,
      repository_full_name: null,
      summary: null,
      quality_score: null,
      risk_level: null,
      dashboard: emptyDashboard,
      message: "No repositories to analyze.",
    });

    window.localStorage.setItem("startools.locale", "en");
    await i18n.changeLanguage("en");
  });

  it("defaults to AI mode on the home shell", () => {
    render(<App />);

    expect(
      screen.getByRole("button", { name: "AI Find Project" }),
    ).toHaveAttribute("aria-pressed", "true");
    expect(screen.getByText("AI finder is coming next.")).toBeInTheDocument();
    expect(
      screen.getByText("This shell keeps the home screen ready for the guided finder flow."),
    ).toBeInTheDocument();
  });

  it("keeps settings hidden until opened from the shell", async () => {
    const user = userEvent.setup();

    render(<App />);

    expect(screen.queryByRole("heading", { name: "Settings" })).not.toBeInTheDocument();

    const settingsButton = screen.getByRole("button", { name: "Settings" });
    expect(settingsButton).toHaveAttribute("aria-expanded", "false");
    expect(settingsButton).toHaveAttribute("aria-controls", "settings-panel");

    await user.click(settingsButton);

    expect(screen.getByRole("heading", { name: "Settings" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Save AI Settings" })).toBeInTheDocument();
    expect(settingsButton).toHaveAttribute("aria-expanded", "true");
  });

  it("switches to browse mode without calling Tauri in browser preview", async () => {
    const user = userEvent.setup();

    render(<App />);

    const aiButton = screen.getByRole("button", { name: "AI Find Project" });
    const browseButton = screen.getByRole("button", { name: "Browse" });

    await user.click(browseButton);

    expect(aiButton).toHaveAttribute("aria-pressed", "false");
    expect(browseButton).toHaveAttribute("aria-pressed", "true");
    expect(screen.getByRole("searchbox", { name: "Search repositories" })).toBeInTheDocument();
    expect(screen.getByText("No repositories match these filters")).toBeInTheDocument();
    expect(apiMocks.listRepositories).not.toHaveBeenCalled();
  });

  it("loads browse repositories through Tauri when browse mode is active", async () => {
    const user = userEvent.setup();
    apiMocks.hasTauriRuntime.mockReturnValue(true);
    apiMocks.listRepositories.mockResolvedValue({
      total: 1,
      repositories: [browseRepository],
    });

    render(<App />);

    await user.click(screen.getByRole("button", { name: "Browse" }));

    await waitFor(() =>
      expect(apiMocks.listRepositories).toHaveBeenCalledWith({
        query: null,
        analysis_status: "all",
        languages: [],
        topics: [],
        archived: null,
        sort: "default",
      }),
    );
    expect(await screen.findByText("tauri-apps/tauri")).toBeInTheDocument();
  });

  it("routes the top-bar GitHub action to login when disconnected in Tauri mode", async () => {
    const user = userEvent.setup();
    apiMocks.hasTauriRuntime.mockReturnValue(true);

    render(<App />);

    await user.click(await screen.findByRole("button", { name: "Connect GitHub" }));

    await waitFor(() => expect(apiMocks.startGitHubLogin).toHaveBeenCalledTimes(1));
    expect(apiMocks.syncGitHubStars).not.toHaveBeenCalled();
  });

  it("routes the top-bar GitHub action to sync when connected in Tauri mode", async () => {
    const user = userEvent.setup();
    apiMocks.hasTauriRuntime.mockReturnValue(true);
    apiMocks.getSettings.mockResolvedValue(connectedSettings);
    apiMocks.getDashboard.mockResolvedValue(connectedDashboard);

    render(<App />);

    await user.click(await screen.findByRole("button", { name: "Sync Stars" }));

    await waitFor(() => expect(apiMocks.syncGitHubStars).toHaveBeenCalledTimes(1));
    expect(apiMocks.startGitHubLogin).not.toHaveBeenCalled();
  });

  it("reloads browse repositories after sync while browse mode is active", async () => {
    const user = userEvent.setup();
    apiMocks.hasTauriRuntime.mockReturnValue(true);
    apiMocks.getSettings.mockResolvedValue(connectedSettings);
    apiMocks.getDashboard.mockResolvedValue(connectedDashboard);
    apiMocks.listRepositories
      .mockResolvedValueOnce({ total: 1, repositories: [browseRepository] })
      .mockResolvedValueOnce({ total: 1, repositories: [syncedBrowseRepository] });

    render(<App />);

    await screen.findByRole("button", { name: "Sync Stars" });
    await user.click(screen.getByRole("button", { name: "Browse" }));

    expect(await screen.findByText("tauri-apps/tauri")).toBeInTheDocument();
    await waitFor(() => expect(apiMocks.listRepositories).toHaveBeenCalledTimes(1));

    await user.click(screen.getByRole("button", { name: "Sync Stars" }));

    await waitFor(() => expect(apiMocks.syncGitHubStars).toHaveBeenCalledTimes(1));
    await waitFor(() => expect(apiMocks.listRepositories).toHaveBeenCalledTimes(2));
    expect(await screen.findByText("vitejs/vite")).toBeInTheDocument();
  });

  it("still allows locale switching from the top bar and settings view", async () => {
    const user = userEvent.setup();

    render(<App />);

    await user.click(screen.getByRole("button", { name: "\u7b80\u4f53\u4e2d\u6587" }));
    await user.click(screen.getByRole("button", { name: "\u8bbe\u7f6e" }));

    expect(
      screen.getByRole("heading", { name: "\u8bbe\u7f6e" }),
    ).toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: "AI \u627e\u9879\u76ee" }),
    ).toHaveAttribute("aria-pressed", "true");
    expect(
      screen.getByText("AI \u627e\u9879\u76ee\u529f\u80fd\u5373\u5c06\u63a5\u5165\u3002"),
    ).toBeInTheDocument();
  });
});
