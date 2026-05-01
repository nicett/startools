import { act, cleanup, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import App from "./App";
import i18n from "./i18n";
import type {
  ActivityCenterPayload,
  ActivityEventPayload,
  AiFinderCandidate,
  DashboardPayload,
  JobCenterPayload,
  JobEventPayload,
  LocalEmbeddingModelsPayload,
  RepositoryDetailPayload,
  RepositoryListItem,
  SettingsPayload,
  SyncRequestPayload,
  TaskCenterPayload,
} from "./types";

const apiMocks = vi.hoisted(() => ({
  analyzeRepository: vi.fn(),
  getActivityCenter: vi.fn(),
  getDashboard: vi.fn(),
  getJobCenter: vi.fn(),
  getLocalEmbeddingModelInstallProgress: vi.fn(),
  getLocalEmbeddingModels: vi.fn(),
  getRepositoryDetail: vi.fn(),
  getSyncCenter: vi.fn(),
  getTaskCenter: vi.fn(),
  getSettings: vi.fn(),
  hasTauriRuntime: vi.fn(),
  listRepositories: vi.fn(),
  openExternalUrl: vi.fn(),
  purgeCurrentAccountAndSignOut: vi.fn(),
  requestGitHubStarSync: vi.fn(),
  runAiFinder: vi.fn(),
  saveSettings: vi.fn(),
  signOutCurrentAccount: vi.fn(),
  startModelDownload: vi.fn(),
  startGitHubLogin: vi.fn(),
  testChatModel: vi.fn(),
  deleteLocalEmbeddingModel: vi.fn(),
  installLocalEmbeddingModel: vi.fn(),
}));

vi.mock("./lib/api", () => apiMocks);

const eventMocks = vi.hoisted(() => ({
  listenToActivityEvents: vi.fn(),
}));

vi.mock("./lib/activityEvents", () => eventMocks);

const jobEventMocks = vi.hoisted(() => ({
  listenToJobEvents: vi.fn(),
}));

vi.mock("./lib/jobEvents", () => jobEventMocks);

vi.mock("./components/SettingsPage", async () => {
  const React = await import("react");
  const actual = await vi.importActual<typeof import("./components/SettingsPage")>(
    "./components/SettingsPage",
  );

  return {
    ...actual,
    SettingsPage: (
      props: React.ComponentProps<typeof actual.SettingsPage> & {
        onPurgeCurrentAccountAndSignOut?: () => void | Promise<void>;
        onSignOutCurrentAccount?: () => void | Promise<void>;
      },
    ) => {
      const [purgeInput, setPurgeInput] = React.useState("");

      return (
        <div>
          <actual.SettingsPage {...props} />
          {props.onSignOutCurrentAccount ? (
            <button onClick={props.onSignOutCurrentAccount} type="button">
              Sign out
            </button>
          ) : null}
          {props.onPurgeCurrentAccountAndSignOut ? (
            <>
              <label htmlFor="purge-confirm-input">Type "CONFIRM" to continue</label>
              <input
                id="purge-confirm-input"
                onChange={(event) => setPurgeInput(event.target.value)}
                type="text"
                value={purgeInput}
              />
              <button
                disabled={purgeInput !== "CONFIRM"}
                onClick={props.onPurgeCurrentAccountAndSignOut}
                type="button"
              >
                Purge and Sign out
              </button>
            </>
          ) : null}
        </div>
      );
    },
  };
});

const disconnectedSettings: SettingsPayload = {
  github_configured: false,
  chat_provider: null,
  chat_model: null,
  chat_api_key: null,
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

const connectedSettings: SettingsPayload = {
  ...disconnectedSettings,
  github_configured: true,
};

const searchableSettings: SettingsPayload = {
  ...connectedSettings,
  embedding_provider: "local-fastembed",
  embedding_model: "intfloat/multilingual-e5-small",
  embedding_configured: true,
  local_embedding_ready: true,
  active_embedding_provider: "local-fastembed",
  active_embedding_model: "intfloat/multilingual-e5-small",
  vector_index: {
    status: "completed",
    embedding_provider: "local-fastembed",
    embedding_model: "intfloat/multilingual-e5-small",
    indexed_repositories: 12,
    total_repositories: 12,
    last_error: null,
  },
  embedding_search: {
    desired_provider: "local-fastembed",
    desired_model: "intfloat/multilingual-e5-small",
    active_provider: "local-fastembed",
    active_model: "intfloat/multilingual-e5-small",
    desired_index: {
      status: "completed",
      embedding_provider: "local-fastembed",
      embedding_model: "intfloat/multilingual-e5-small",
      indexed_repositories: 12,
      total_repositories: 12,
      last_error: null,
    },
    active_index: {
      status: "completed",
      embedding_provider: "local-fastembed",
      embedding_model: "intfloat/multilingual-e5-small",
      indexed_repositories: 12,
      total_repositories: 12,
      last_error: null,
    },
    active_search_available: true,
    search_provider: "local-fastembed",
    search_model: "intfloat/multilingual-e5-small",
    search_unavailable_reason: null,
    pending_promotion: false,
  },
};

const localEmbeddingModelsPayload: LocalEmbeddingModelsPayload = {
  provider: "local-fastembed",
  selected_model: "intfloat/multilingual-e5-small",
  cache_dir: "C:/cache/fastembed-cache",
  models: [
    {
      id: "intfloat/multilingual-e5-small",
      label: "Multilingual E5 Small",
      recommended: true,
      installed: true,
      downloaded_bytes: 1024,
      total_bytes: 487_352_505,
      selected: true,
    },
  ],
};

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

const connectedDashboard: DashboardPayload = {
  ...emptyDashboard,
  repositories_count: 12,
  github_login: "octo",
  last_synced_at_ts: 1_776_506_400,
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

const aiCandidate: AiFinderCandidate = {
  ...browseRepository,
  primary_reason: "Semantic match: Rust desktop framework",
  reason_groups: [
    {
      kind: "semantic",
      reasons: ["semantic match from saved repository profile (92%)"],
    },
  ],
  score: 92,
};

const repositoryDetail: RepositoryDetailPayload = {
  id: 42,
  github_id: 123456,
  name: "tauri",
  full_name: "tauri-apps/tauri",
  owner_login: "tauri-apps",
  description: "Desktop apps",
  topics: ["desktop"],
  primary_language: "Rust",
  license: "MIT",
  visibility: "public",
  archived: false,
  disabled: false,
  is_fork: false,
  default_branch: "dev",
  homepage: "https://tauri.app",
  html_url: "https://github.com/tauri-apps/tauri",
  stars: 85000,
  watchers: 86000,
  forks: 2600,
  open_issues_count: 900,
  size: 400000,
  starred_at: "2026-04-01T09:00:00Z",
  created_at: "2019-05-01T09:00:00Z",
  updated_at: "2026-04-10T09:00:00Z",
  pushed_at: "2026-04-15T10:00:00Z",
  has_issues: true,
  has_discussions: true,
  has_wiki: false,
  has_pages: true,
  analysis_status: "ready",
  ai_summary: "Strong fit for desktop application research.",
  analysis_updated_at_ts: 1_776_800_123,
  quality_score: 91,
  activity_score: 88,
  risk_level: "low",
};

const taskCenterPayload: TaskCenterPayload = {
  overview: {
    running_count: 2,
    pending_count: 4,
    failed_count: 1,
    completed_recent_count: 6,
    active_stage_label: "Running",
  },
  items: [
    {
      task_id: 11,
      task_kind: "analyze_repo",
      task_label: "Analyze Repository",
      task_detail: "Analyze repository: tauri-apps/tauri",
      repository_id: 42,
      repository_full_name: "tauri-apps/tauri",
      status: "running",
      updated_at_ts: 1_776_648_600,
      last_error: null,
    },
  ],
};

const emptyActivityCenterPayload: ActivityCenterPayload = {
  summary: {
    active_count: 0,
    failed_count: 0,
    primary_label: null,
    primary_progress: null,
  },
  items: [],
  updated_at_ts: 1_745_366_400,
};

const emptyJobCenterPayload: JobCenterPayload = {
  overview: {
    running_count: 0,
    failed_count: 0,
    completed_recent_count: 0,
  },
  items: [],
};

const syncCenterPayload = {
  current: null,
  latest: null,
  history: [],
};

function expectedLocalTime(timestamp: number) {
  return new Intl.DateTimeFormat("en-US", {
    dateStyle: "medium",
    timeStyle: "short",
  }).format(new Date(timestamp * 1000));
}

describe("App home shell", () => {
  afterEach(() => {
    cleanup();
  });

  beforeEach(async () => {
    vi.resetAllMocks();
    apiMocks.hasTauriRuntime.mockReturnValue(false);
    apiMocks.getSettings.mockResolvedValue(disconnectedSettings);
    apiMocks.getLocalEmbeddingModels.mockResolvedValue(localEmbeddingModelsPayload);
    apiMocks.getDashboard.mockResolvedValue(emptyDashboard);
    apiMocks.getActivityCenter.mockResolvedValue(emptyActivityCenterPayload);
    apiMocks.getJobCenter.mockResolvedValue(emptyJobCenterPayload);
    eventMocks.listenToActivityEvents.mockResolvedValue(vi.fn());
    jobEventMocks.listenToJobEvents.mockResolvedValue(vi.fn());
    apiMocks.getSyncCenter.mockResolvedValue(syncCenterPayload);
    apiMocks.getTaskCenter.mockResolvedValue(taskCenterPayload);
    apiMocks.listRepositories.mockResolvedValue({ total: 0, repositories: [] });
    apiMocks.getRepositoryDetail.mockResolvedValue(repositoryDetail);
    apiMocks.runAiFinder.mockResolvedValue({
      search_mode: "basic",
      candidates: [],
    });
    apiMocks.analyzeRepository.mockResolvedValue({
      analyzed: true,
      repository_id: 42,
      repository_full_name: "tauri-apps/tauri",
      summary: "Strong fit for desktop application research.",
      quality_score: 91,
      risk_level: "low",
      dashboard: emptyDashboard,
      message: "Analyzed.",
    });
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
    apiMocks.requestGitHubStarSync.mockResolvedValue({
      accepted: true,
      current_run_id: 10,
      job_id: "sync:10",
      message: "Sync started",
    } satisfies SyncRequestPayload);
    apiMocks.signOutCurrentAccount.mockResolvedValue(disconnectedSettings);
    apiMocks.purgeCurrentAccountAndSignOut.mockResolvedValue(disconnectedSettings);
    apiMocks.testChatModel.mockResolvedValue({
      provider: "openai-compatible",
      model: "gpt-4o-mini",
      message: "ok",
    });
    apiMocks.installLocalEmbeddingModel.mockResolvedValue(localEmbeddingModelsPayload);
    apiMocks.startModelDownload.mockResolvedValue({
      job_id: "model-download:BAAI__bge-m3",
      accepted: true,
      status: "running",
      message: "Model download started.",
    });
    apiMocks.deleteLocalEmbeddingModel.mockResolvedValue(localEmbeddingModelsPayload);
    window.localStorage.setItem("startools.locale", "en");
    await i18n.changeLanguage("en");
  });

  it("defaults to AI mode on the home shell", () => {
    render(<App />);

    expect(
      screen.getByRole("button", { name: "AI Search" }),
    ).toHaveAttribute("aria-pressed", "true");
    expect(
      screen.getByRole("textbox", { name: "Describe the project you forgot" }),
    ).toBeInTheDocument();
    expect(screen.getByText("AI search is available in the Tauri desktop app.")).toBeInTheDocument();
  });

  it("renders a desktop client shell with persistent navigation and a scrollable content region", () => {
    render(<App />);

    const navigation = screen.getByRole("navigation", { name: "Primary" });
    expect(within(navigation).getByRole("button", { name: "AI Search" })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
    expect(within(navigation).getByRole("button", { name: "Browse" })).toBeInTheDocument();
    expect(within(navigation).getByRole("button", { name: "Sync Tasks" })).toBeInTheDocument();
    expect(within(navigation).getByRole("button", { name: "Settings" })).toBeInTheDocument();

    const contentRegion = screen.getByRole("region", { name: "Workspace content" });
    expect(contentRegion).toHaveClass("overflow-y-auto");
    const toolbar = screen.getByRole("banner", { name: "Workspace toolbar" });
    expect(toolbar).toBeInTheDocument();
    expect(toolbar.firstElementChild).not.toHaveClass("max-w-7xl");
    expect(toolbar.firstElementChild).toHaveClass("w-full");
    const status = within(toolbar).getByRole("region", { name: "Workspace status" });
    expect(status).toBeInTheDocument();
    expect(within(status).getByRole("button", { name: "Connect GitHub" })).toBeInTheDocument();
    expect(within(toolbar).queryByRole("combobox", { name: "Language" })).not.toBeInTheDocument();
    expect(
      within(toolbar).queryByText("GitHub Repository Browser + AI Search"),
    ).not.toBeInTheDocument();
    expect(within(status).queryByText("Home shell ready")).not.toBeInTheDocument();
    expect(within(status).queryByText(/Open settings when/)).not.toBeInTheDocument();
  });

  it("keeps sync center off the home page and opens it from the primary navigation", async () => {
    const user = userEvent.setup();
    apiMocks.hasTauriRuntime.mockReturnValue(true);
    apiMocks.getSettings.mockResolvedValue(connectedSettings);
    apiMocks.getDashboard.mockResolvedValue(connectedDashboard);
    apiMocks.getSyncCenter.mockResolvedValue(syncCenterPayload);

    render(<App />);

    expect(screen.queryByRole("heading", { name: "Sync center" })).not.toBeInTheDocument();

    const navigation = screen.getByRole("navigation", { name: "Primary" });
    await user.click(within(navigation).getByRole("button", { name: "Sync Tasks" }));

    await screen.findByRole("heading", { name: "Sync center" });

    const toolbar = screen.getByRole("banner", { name: "Workspace toolbar" });
    expect(within(toolbar).getByText("Sync Tasks", { selector: "p" })).toBeInTheDocument();
    const workspace = screen.getByRole("region", { name: "Workspace content" });
    expect(within(workspace).getByRole("heading", { name: "Sync center" })).toBeInTheDocument();
  });

  it("opens settings as a standalone view and keeps navigation responsible for returning home", async () => {
    const user = userEvent.setup();

    render(<App />);

    expect(screen.queryByRole("heading", { name: "Settings" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Browse" }));

    const settingsButton = screen.getByRole("button", { name: "Settings" });
    expect(settingsButton).toHaveAttribute("aria-expanded", "false");
    expect(settingsButton).toHaveAttribute("aria-controls", "settings-panel");

    await user.click(settingsButton);

    expect(screen.getByRole("heading", { name: "Settings" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Save AI Settings" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Back to home" })).not.toBeInTheDocument();
    const settingsPanel = screen.getByRole("heading", { name: "Settings" }).closest("section");
    expect(settingsPanel).not.toBeNull();
    expect(within(settingsPanel as HTMLElement).getByRole("combobox", { name: "Language" })).toBeInTheDocument();
    expect(within(settingsPanel as HTMLElement).queryByRole("button", { name: "Connect GitHub" })).not.toBeInTheDocument();
    expect(within(settingsPanel as HTMLElement).queryByRole("button", { name: "Sync Stars" })).not.toBeInTheDocument();
    expect(within(settingsPanel as HTMLElement).queryByRole("button", { name: "English" })).not.toBeInTheDocument();
    expect(screen.queryByRole("searchbox", { name: "Search repositories" })).not.toBeInTheDocument();
    expect(
      screen.queryByRole("textbox", { name: "Describe the project you forgot" }),
    ).not.toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Browse" }));

    expect(screen.queryByRole("heading", { name: "Settings" })).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Browse" })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
    expect(screen.getByRole("searchbox", { name: "Search repositories" })).toBeInTheDocument();
  });

  it("opens analysis tasks from the primary navigation and loads task data", async () => {
    const user = userEvent.setup();
    apiMocks.hasTauriRuntime.mockReturnValue(true);

    render(<App />);

    const navigation = screen.getByRole("navigation", { name: "Primary" });
    await user.click(within(navigation).getByRole("button", { name: "Analysis Tasks" }));

    await waitFor(() => expect(apiMocks.getTaskCenter).toHaveBeenCalledWith(undefined));
    const toolbar = screen.getByRole("banner", { name: "Workspace toolbar" });
    expect(within(toolbar).getByText("Analysis Tasks", { selector: "p" })).toBeInTheDocument();
    expect(screen.queryByRole("heading", { name: "Analysis Tasks" })).not.toBeInTheDocument();
    expect(screen.getByText("Analyze Repository")).toBeInTheDocument();
    expect(screen.getByText("tauri-apps/tauri")).toBeInTheDocument();
  });

  it("opens task center failed filter from the toolbar metric", async () => {
    const user = userEvent.setup();
    apiMocks.hasTauriRuntime.mockReturnValue(true);
    apiMocks.getDashboard.mockResolvedValue({
      ...connectedDashboard,
      failed_repositories_count: 5,
    });

    render(<App />);

    const toolbar = await screen.findByRole("banner", { name: "Workspace toolbar" });
    const status = within(toolbar).getByRole("region", { name: "Workspace status" });
    await user.click(within(status).getByRole("button", { name: /Open failed tasks/i }));

    await waitFor(() => expect(apiMocks.getTaskCenter).toHaveBeenCalledWith("failed"));
    expect(within(toolbar).getByText("Analysis Tasks", { selector: "p" })).toBeInTheDocument();
    expect(screen.queryByRole("heading", { name: "Analysis Tasks" })).not.toBeInTheDocument();
  });

  it("opens analysis tasks all filter from the toolbar metric", async () => {
    const user = userEvent.setup();
    apiMocks.hasTauriRuntime.mockReturnValue(true);

    render(<App />);

    const toolbar = await screen.findByRole("banner", { name: "Workspace toolbar" });
    const status = within(toolbar).getByRole("region", { name: "Workspace status" });
    await user.click(within(status).getByRole("button", { name: /Open Analysis Tasks/i }));

    await waitFor(() => expect(apiMocks.getTaskCenter).toHaveBeenCalledWith(undefined));
    expect(within(toolbar).getByText("Analysis Tasks", { selector: "p" })).toBeInTheDocument();
    expect(screen.queryByRole("heading", { name: "Analysis Tasks" })).not.toBeInTheDocument();
  });

  it("shows a desktop runtime unavailable message for analysis tasks in browser preview", async () => {
    const user = userEvent.setup();

    render(<App />);

    const toolbar = screen.getByRole("banner", { name: "Workspace toolbar" });
    const status = within(toolbar).getByRole("region", { name: "Workspace status" });
    await user.click(within(status).getByRole("button", { name: /Open Analysis Tasks/i }));

    expect(
      await screen.findByText("Analysis tasks are available in the Tauri desktop app."),
    ).toBeInTheDocument();
    expect(apiMocks.getTaskCenter).not.toHaveBeenCalled();
    expect(screen.queryByText("No task data available yet.")).not.toBeInTheDocument();
  });

  it("switches to browse mode without calling Tauri in browser preview", async () => {
    const user = userEvent.setup();

    render(<App />);

    const aiButton = screen.getByRole("button", { name: "AI Search" });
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

  it("opens repository detail from browse results and returns to browse results", async () => {
    const user = userEvent.setup();
    apiMocks.hasTauriRuntime.mockReturnValue(true);
    apiMocks.listRepositories.mockResolvedValue({
      total: 1,
      repositories: [browseRepository],
    });
    apiMocks.getRepositoryDetail.mockResolvedValue(repositoryDetail);

    render(<App />);

    await user.click(screen.getByRole("button", { name: "Browse" }));
    await user.click(await screen.findByRole("button", { name: "tauri-apps/tauri" }));

    await waitFor(() => expect(apiMocks.getRepositoryDetail).toHaveBeenCalledWith(42));
    expect(await screen.findByRole("heading", { name: "tauri-apps/tauri" })).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Back to results" }));

    expect(screen.getByRole("button", { name: "Browse" })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
    expect(screen.getByRole("table", { name: "Repository results" })).toBeInTheDocument();
  });

  it("opens repository detail from AI finder candidates", async () => {
    const user = userEvent.setup();
    apiMocks.hasTauriRuntime.mockReturnValue(true);
    apiMocks.getSettings.mockResolvedValue(searchableSettings);
    apiMocks.runAiFinder.mockResolvedValue({
      search_mode: "semantic",
      candidates: [aiCandidate],
    });
    apiMocks.getRepositoryDetail.mockResolvedValue(repositoryDetail);

    render(<App />);

    await user.type(
      screen.getByRole("textbox", { name: "Describe the project you forgot" }),
      "desktop framework",
    );
    await user.click(screen.getByRole("button", { name: "Find project" }));
    await user.click(await screen.findByRole("button", { name: "Open repository details" }));

    await waitFor(() => expect(apiMocks.getRepositoryDetail).toHaveBeenCalledWith(42));
    expect(await screen.findByRole("heading", { name: "tauri-apps/tauri" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "AI Search" })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
  });

  it("disables AI finder when active embedding index is unavailable", async () => {
    apiMocks.hasTauriRuntime.mockReturnValue(true);
    apiMocks.getSettings.mockResolvedValue({
      ...searchableSettings,
      embedding_search: {
        ...searchableSettings.embedding_search,
        active_search_available: false,
        search_provider: null,
        search_model: null,
        search_unavailable_reason: "active_index_missing",
        active_index: {
          status: "missing",
          embedding_provider: "local-fastembed",
          embedding_model: "intfloat/multilingual-e5-small",
          indexed_repositories: 0,
          total_repositories: 0,
          last_error: null,
        },
      },
    });
    apiMocks.getDashboard.mockResolvedValue({
      ...connectedDashboard,
      repositories_count: 24,
    });

    render(<App />);

    expect(await screen.findByText(/AI search is unavailable/i)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Find project" })).toBeDisabled();
  });

  it("renders runtime-provided local embedding model labels from the backend payload", async () => {
    const user = userEvent.setup();
    apiMocks.hasTauriRuntime.mockReturnValue(true);
    apiMocks.getSettings.mockResolvedValue({
      ...connectedSettings,
      embedding_provider: "local-fastembed",
      embedding_model: "BAAI/bge-m3",
      embedding_configured: true,
      local_embedding_ready: false,
      embedding_base_url: null,
    } satisfies SettingsPayload);
    apiMocks.getLocalEmbeddingModels.mockResolvedValue({
      provider: "local-fastembed",
      selected_model: "BAAI/bge-m3",
      cache_dir: "C:/cache/runtime-fastembed-cache",
      models: [
        {
          id: "BAAI/bge-m3",
          label: "Runtime Catalog BGE M3",
          recommended: true,
          installed: false,
          downloaded_bytes: 0,
          total_bytes: 487_352_505,
          selected: true,
        },
      ],
    } satisfies LocalEmbeddingModelsPayload);

    render(<App />);

    await user.click(screen.getByRole("button", { name: "Settings" }));

    expect(await screen.findByText("Runtime Catalog BGE M3")).toBeInTheDocument();
    expect(screen.getByText(/C:\/cache\/runtime-fastembed-cache/i)).toBeInTheDocument();
  });

  it("starts a model download job instead of blocking on install", async () => {
    const user = userEvent.setup();
    apiMocks.hasTauriRuntime.mockReturnValue(true);
    apiMocks.getSettings.mockResolvedValue({
      ...connectedSettings,
      embedding_provider: "local-fastembed",
      embedding_model: "BAAI/bge-m3",
      embedding_configured: true,
      local_embedding_ready: false,
      embedding_base_url: null,
    } satisfies SettingsPayload);
    apiMocks.getLocalEmbeddingModels.mockResolvedValue({
      provider: "local-fastembed",
      selected_model: "BAAI/bge-m3",
      cache_dir: "C:/cache/runtime-fastembed-cache",
      models: [
        {
          id: "BAAI/bge-m3",
          label: "Runtime Catalog BGE M3",
          recommended: true,
          installed: false,
          downloaded_bytes: 0,
          total_bytes: 487_352_505,
          selected: true,
        },
      ],
    } satisfies LocalEmbeddingModelsPayload);

    render(<App />);

    await user.click(screen.getByRole("button", { name: "Settings" }));
    await user.click(await screen.findByRole("button", { name: "Install" }));

    expect(apiMocks.startModelDownload).toHaveBeenCalledWith("BAAI/bge-m3");
    expect(apiMocks.installLocalEmbeddingModel).not.toHaveBeenCalled();
  });

  it("shows AI Finder unavailable messaging when embeddings are not configured", async () => {
    apiMocks.hasTauriRuntime.mockReturnValue(true);
    apiMocks.getSettings.mockResolvedValue({
      ...connectedSettings,
      embedding_configured: false,
    });
    apiMocks.getDashboard.mockResolvedValue({
      ...connectedDashboard,
      repositories_count: 24,
    });

    render(<App />);

    expect(await screen.findByText(/AI search is unavailable/i)).toBeInTheDocument();
    expect(screen.queryByText("Basic retrieval mode")).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Find project" })).toBeDisabled();
  });

  it("analyzes a repository from detail and refreshes browse results while browse is active", async () => {
    const user = userEvent.setup();
    apiMocks.hasTauriRuntime.mockReturnValue(true);
    apiMocks.getSettings.mockResolvedValue(connectedSettings);
    apiMocks.getDashboard.mockResolvedValue(connectedDashboard);
    apiMocks.listRepositories
      .mockResolvedValueOnce({ total: 1, repositories: [browseRepository] })
      .mockResolvedValueOnce({ total: 1, repositories: [{ ...browseRepository, quality_score: 94 }] });
    apiMocks.getRepositoryDetail
      .mockResolvedValueOnce(repositoryDetail)
      .mockResolvedValueOnce({
        ...repositoryDetail,
        ai_summary: "Updated repository analysis.",
        quality_score: 94,
      });
    apiMocks.analyzeRepository.mockResolvedValue({
      analyzed: false,
      repository_id: 42,
      repository_full_name: "tauri-apps/tauri",
      summary: null,
      quality_score: null,
      risk_level: null,
      dashboard: { ...connectedDashboard, pending_repositories_count: 1 },
      message: "Repository analysis queued.",
    });

    render(<App />);

    await screen.findByRole("button", { name: "Sync Stars" });
    await user.click(screen.getByRole("button", { name: "Browse" }));
    await user.click(await screen.findByRole("button", { name: "tauri-apps/tauri" }));
    await user.click(await screen.findByRole("button", { name: "Analyze repository" }));

    await waitFor(() => expect(apiMocks.analyzeRepository).toHaveBeenCalledWith(42));
    await waitFor(() => expect(apiMocks.getRepositoryDetail).toHaveBeenCalledTimes(1));
    await waitFor(() => expect(apiMocks.listRepositories).toHaveBeenCalledTimes(2));
    await waitFor(() => expect(screen.getByText("Repository analysis queued.")).toBeInTheDocument());
  });

  it("routes the workspace status GitHub action to login when disconnected in Tauri mode", async () => {
    const user = userEvent.setup();
    apiMocks.hasTauriRuntime.mockReturnValue(true);

    render(<App />);

    const status = await screen.findByRole("region", { name: "Workspace status" });
    await user.click(within(status).getByRole("button", { name: "Connect GitHub" }));

    await waitFor(() => expect(apiMocks.startGitHubLogin).toHaveBeenCalledTimes(1));
    expect(apiMocks.requestGitHubStarSync).not.toHaveBeenCalled();
  });

  it("routes the workspace status GitHub action to sync when connected in Tauri mode", async () => {
    const user = userEvent.setup();
    apiMocks.hasTauriRuntime.mockReturnValue(true);
    apiMocks.getSettings.mockResolvedValue(connectedSettings);
    apiMocks.getDashboard.mockResolvedValue(connectedDashboard);

    render(<App />);

    const status = await screen.findByRole("region", { name: "Workspace status" });
    await user.click(within(status).getByRole("button", { name: "Sync Stars" }));

    await waitFor(() => expect(apiMocks.requestGitHubStarSync).toHaveBeenCalledTimes(1));
    expect(apiMocks.startGitHubLogin).not.toHaveBeenCalled();
    await waitFor(() => expect(status).toHaveTextContent("Sync started"));
  });

  it("sign out keeps account data but clears the active session", async () => {
    const user = userEvent.setup();
    apiMocks.hasTauriRuntime.mockReturnValue(true);
    apiMocks.getSettings.mockResolvedValue(connectedSettings);
    apiMocks.getDashboard.mockResolvedValue(connectedDashboard);
    apiMocks.signOutCurrentAccount.mockResolvedValue(disconnectedSettings);

    render(<App />);

    await user.click(screen.getByRole("button", { name: "Settings" }));
    const signOutButtons = screen.getAllByRole("button", { name: "Sign out" });
    await user.click(signOutButtons[signOutButtons.length - 1]);

    await waitFor(() => expect(apiMocks.signOutCurrentAccount).toHaveBeenCalledTimes(1));
    const status = await screen.findByRole("region", { name: "Workspace status" });
    expect(await within(status).findByRole("button", { name: "Connect GitHub" })).toBeInTheDocument();
    expect(within(status).getByText("Signed out")).toBeInTheDocument();
  });

  it("purge command refreshes the app into an unsigned state", async () => {
    const user = userEvent.setup();
    apiMocks.hasTauriRuntime.mockReturnValue(true);
    apiMocks.getSettings.mockResolvedValue(connectedSettings);
    apiMocks.getDashboard.mockResolvedValue(connectedDashboard);
    apiMocks.purgeCurrentAccountAndSignOut.mockResolvedValue(disconnectedSettings);

    render(<App />);

    await user.click(screen.getByRole("button", { name: "Settings" }));
    const confirmInputs = screen.getAllByLabelText(/CONFIRM/i);
    await user.type(confirmInputs[confirmInputs.length - 1], "CONFIRM");
    const purgeButtons = screen.getAllByRole("button", { name: "Purge and Sign out" });
    await user.click(purgeButtons[purgeButtons.length - 1]);

    await waitFor(() => expect(apiMocks.purgeCurrentAccountAndSignOut).toHaveBeenCalledTimes(1));
    const status = await screen.findByRole("region", { name: "Workspace status" });
    expect(await within(status).findByRole("button", { name: "Connect GitHub" })).toBeInTheDocument();
    expect(within(status).getByText("Purged local data for the current account and signed out.")).toBeInTheDocument();
  });

  it("signs out GitHub from workspace status and returns to the disconnected state", async () => {
    const user = userEvent.setup();
    apiMocks.hasTauriRuntime.mockReturnValue(true);
    apiMocks.getSettings
      .mockResolvedValueOnce(connectedSettings)
      .mockResolvedValueOnce(disconnectedSettings);
    apiMocks.getDashboard
      .mockResolvedValueOnce(connectedDashboard)
      .mockResolvedValueOnce(emptyDashboard);
    apiMocks.getSyncCenter
      .mockResolvedValueOnce(syncCenterPayload)
      .mockResolvedValueOnce(syncCenterPayload);
    apiMocks.signOutCurrentAccount.mockResolvedValue(disconnectedSettings);

    render(<App />);

    await user.click(screen.getByRole("button", { name: "Settings" }));
    const signOutButtons = screen.getAllByRole("button", { name: "Sign out" });
    await user.click(signOutButtons[signOutButtons.length - 1]);

    await waitFor(() =>
      expect(apiMocks.signOutCurrentAccount).toHaveBeenCalledTimes(1),
    );
    const status = await screen.findByRole("region", { name: "Workspace status" });
    expect(await within(status).findByText(/^GitHub$/)).toBeInTheDocument();
    expect(within(status).queryByText("GitHub: Not connected")).not.toBeInTheDocument();
    expect(within(status).getByRole("button", { name: "Connect GitHub" })).toBeInTheDocument();
    expect(within(status).queryByRole("button", { name: "Sync Stars" })).not.toBeInTheDocument();
  });

  it("signs out by clearing both token and active account and refreshes disconnected data", async () => {
    const user = userEvent.setup();
    apiMocks.hasTauriRuntime.mockReturnValue(true);
    apiMocks.getSettings
      .mockResolvedValueOnce(connectedSettings)
      .mockResolvedValueOnce(disconnectedSettings);
    apiMocks.getDashboard
      .mockResolvedValueOnce(connectedDashboard)
      .mockResolvedValueOnce(emptyDashboard);
    apiMocks.getSyncCenter
      .mockResolvedValueOnce(syncCenterPayload)
      .mockResolvedValueOnce(syncCenterPayload);
    apiMocks.listRepositories.mockResolvedValue({
      total: 1,
      repositories: [browseRepository],
    });
    apiMocks.signOutCurrentAccount.mockResolvedValue(disconnectedSettings);

    render(<App />);

    await user.click(screen.getByRole("button", { name: "Browse" }));
    expect(await screen.findByText("tauri-apps/tauri")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Settings" }));
    const signOutButtons = screen.getAllByRole("button", { name: "Sign out" });
    await user.click(signOutButtons[signOutButtons.length - 1]);

    await waitFor(() => expect(apiMocks.signOutCurrentAccount).toHaveBeenCalledTimes(1));
    await waitFor(() => expect(apiMocks.getDashboard).toHaveBeenCalledTimes(2));
    await waitFor(() => expect(apiMocks.getSyncCenter).toHaveBeenCalledTimes(2));
    await waitFor(() =>
      expect(screen.queryByText("tauri-apps/tauri")).not.toBeInTheDocument(),
    );
    const status = await screen.findByRole("region", { name: "Workspace status" });
    expect(within(status).getByRole("button", { name: "Connect GitHub" })).toBeInTheDocument();
  });

  it("does not repeat a generic connected stage message in workspace status", async () => {
    apiMocks.hasTauriRuntime.mockReturnValue(true);
    apiMocks.getSettings.mockResolvedValue(connectedSettings);
    apiMocks.getDashboard.mockResolvedValue(connectedDashboard);

    render(<App />);

    const status = await screen.findByRole("region", { name: "Workspace status" });
    expect(within(status).queryByText("GitHub is connected")).not.toBeInTheDocument();
    expect(within(status).queryByText("GitHub 已连接")).not.toBeInTheDocument();
  });

  it("shows workspace status in the top toolbar instead of a separate content card", async () => {
    apiMocks.hasTauriRuntime.mockReturnValue(true);
    apiMocks.getSettings.mockResolvedValue(connectedSettings);
    apiMocks.getDashboard.mockResolvedValue({
      ...connectedDashboard,
      repositories_count: 699,
      running_repositories_count: 3,
      pending_repositories_count: 7,
      failed_repositories_count: 2,
    });

    render(<App />);

    const toolbar = screen.getByRole("banner", { name: "Workspace toolbar" });
    const status = await within(toolbar).findByRole("region", { name: "Workspace status" });
    expect(within(status).getByText("GitHub: octo")).toBeInTheDocument();
    expect(
      within(status).getByText(`Last synced ${expectedLocalTime(1_776_506_400)}`),
    ).toBeInTheDocument();
    expect(within(status).queryByText("2026-04-18T10:00:00Z")).not.toBeInTheDocument();
    expect(within(status).getByRole("button", { name: "Sync Stars" })).toBeInTheDocument();
    expect(within(status).queryByRole("button", { name: "Switch account" })).not.toBeInTheDocument();
    expect(within(status).queryByRole("button", { name: "Sign out" })).not.toBeInTheDocument();
    expect(within(status).getByText("Stars")).toBeInTheDocument();
    expect(within(status).getByText("699")).toBeInTheDocument();
    expect(within(status).getByText("Running")).toBeInTheDocument();
    expect(within(status).getByText("3")).toBeInTheDocument();
    expect(within(status).getByText("Pending")).toBeInTheDocument();
    expect(within(status).getByText("7")).toBeInTheDocument();
    expect(within(status).getByRole("button", { name: /Open failed tasks/i })).toBeInTheDocument();
    expect(within(status).getByText("2")).toBeInTheDocument();
    expect(within(status).getByRole("button", { name: /Open Analysis Tasks/i })).toBeInTheDocument();
    expect(within(status).queryByText("Tokens")).not.toBeInTheDocument();
    expect(within(status).queryByText("Cost")).not.toBeInTheDocument();
    expect(within(status).queryByText("Failures")).not.toBeInTheDocument();

    expect(screen.queryByRole("region", { name: "Workspace" })).not.toBeInTheDocument();
    expect(screen.queryByText("Status")).not.toBeInTheDocument();
    expect(screen.queryByText("Starred repos")).not.toBeInTheDocument();
    expect(screen.queryByText("Signed in as octo")).not.toBeInTheDocument();
  });

  it("shows GitHub identity and connection state without repeating the disconnected label", () => {
    render(<App />);

    const status = screen.getByRole("region", { name: "Workspace status" });
    expect(within(status).getByText(/^GitHub$/)).toBeInTheDocument();
    expect(within(status).queryByText("GitHub: Not connected")).not.toBeInTheDocument();
  });

  it("uses clear simplified chinese labels in the toolbar workspace status", async () => {
    await i18n.changeLanguage("zh-CN");
    apiMocks.hasTauriRuntime.mockReturnValue(true);
    apiMocks.getSettings.mockResolvedValue(connectedSettings);
    apiMocks.getDashboard.mockResolvedValue({
      ...connectedDashboard,
      repositories_count: 699,
      running_repositories_count: 3,
      pending_repositories_count: 7,
      failed_repositories_count: 2,
    });

    render(<App />);

    const toolbar = screen.getByRole("banner", { name: "Workspace toolbar" });
    const status = await within(toolbar).findByRole("region", { name: "Workspace status" });
    expect(within(status).getByText("\u5df2\u6807\u661f")).toBeInTheDocument();
    expect(within(status).getByText("\u8fd0\u884c\u4e2d")).toBeInTheDocument();
    expect(within(status).getByText("\u5f85\u5904\u7406")).toBeInTheDocument();
    expect(within(status).getByRole("button", { name: /\u6253\u5f00\u5931\u8d25\u4efb\u52a1/ })).toBeInTheDocument();
    expect(within(status).getByRole("button", { name: /\u6253\u5f00\u5206\u6790\u4efb\u52a1/ })).toBeInTheDocument();
    expect(within(status).queryByText("Tokens")).not.toBeInTheDocument();
    expect(within(status).queryByText("\u9884\u4f30\u8d39\u7528")).not.toBeInTheDocument();
    expect(within(status).queryByText("\u5931\u8d25\u4efb\u52a1")).not.toBeInTheDocument();
  });

  it("reloads browse repositories after sync while browse mode is active", async () => {
    const user = userEvent.setup();
    apiMocks.hasTauriRuntime.mockReturnValue(true);
    apiMocks.getSettings.mockResolvedValue(connectedSettings);
    apiMocks.getDashboard.mockResolvedValue(connectedDashboard);
    apiMocks.getSyncCenter
      .mockResolvedValueOnce(syncCenterPayload)
      .mockResolvedValueOnce({
        current: {
          id: 10,
          trigger_source: "manual",
          status: "running",
          stage: "fetching_stars",
          pages_fetched: 1,
          starred_seen: 12,
          repositories_upserted: 12,
          repositories_unstarred: 0,
          repositories_metadata_updated: 0,
          analysis_tasks_enqueued: 3,
          starred_added: 1,
          error_message: null,
          started_at_ts: 1_776_852_000,
          finished_at_ts: null,
          changes: [],
        },
        latest: null,
        history: [],
      });
    apiMocks.listRepositories
      .mockResolvedValueOnce({ total: 1, repositories: [browseRepository] })
      .mockResolvedValueOnce({ total: 1, repositories: [syncedBrowseRepository] });

    render(<App />);

    await screen.findByRole("button", { name: "Sync Stars" });
    await user.click(screen.getByRole("button", { name: "Browse" }));

    expect(await screen.findByText("tauri-apps/tauri")).toBeInTheDocument();
    await waitFor(() => expect(apiMocks.listRepositories).toHaveBeenCalledTimes(1));

    await user.click(screen.getByRole("button", { name: "Sync Stars" }));

    await waitFor(() => expect(apiMocks.requestGitHubStarSync).toHaveBeenCalledTimes(1));
    await waitFor(() => expect(apiMocks.listRepositories).toHaveBeenCalledTimes(2));
    expect(await screen.findByText("vitejs/vite")).toBeInTheDocument();
  });

  it("requests manual sync through sync supervisor and refreshes sync center", async () => {
    const user = userEvent.setup();
    apiMocks.hasTauriRuntime.mockReturnValue(true);
    apiMocks.getSettings.mockResolvedValue(connectedSettings);
    apiMocks.getDashboard.mockResolvedValue(connectedDashboard);
    apiMocks.getSyncCenter
      .mockResolvedValueOnce(syncCenterPayload)
      .mockResolvedValueOnce({
        current: {
          id: 10,
          trigger_source: "manual",
          status: "running",
          stage: "fetching_stars",
          pages_fetched: 1,
          starred_seen: 12,
          repositories_upserted: 12,
          repositories_unstarred: 0,
          repositories_metadata_updated: 0,
          analysis_tasks_enqueued: 3,
          starred_added: 1,
          error_message: null,
          started_at_ts: 1_776_852_000,
          finished_at_ts: null,
          changes: [],
        },
        latest: null,
        history: [],
      });
    apiMocks.requestGitHubStarSync.mockResolvedValue({
      accepted: true,
      current_run_id: 10,
      job_id: "sync:10",
      message: "Sync started",
    });

    render(<App />);

    await user.click(screen.getByRole("button", { name: "Sync Tasks" }));
    await user.click(await screen.findByRole("button", { name: "Sync now" }));

    await waitFor(() => expect(apiMocks.requestGitHubStarSync).toHaveBeenCalledTimes(1));
    await waitFor(() => expect(apiMocks.getSyncCenter.mock.calls.length).toBeGreaterThanOrEqual(2));
  });

  it("shows activity indicator and opens activity drawer", async () => {
    const user = userEvent.setup();
    apiMocks.hasTauriRuntime.mockReturnValue(true);
    apiMocks.getSettings.mockResolvedValue(connectedSettings);
    apiMocks.getDashboard.mockResolvedValue(connectedDashboard);
    apiMocks.getJobCenter.mockResolvedValue({
      overview: {
        running_count: 1,
        failed_count: 0,
        completed_recent_count: 0,
      },
      items: [
        {
          job_id: "embedding-index:1:local-fastembed:intfloat__multilingual-e5-base",
          kind: "embedding_index",
          status: "waiting",
          stage: "embedding_preparing",
          title: "Vector index",
          message:
            "Waiting for repository analysis. 706 repositories will be indexed automatically as analysis finishes.",
          progress: { completed: 0, total: 706, label: "0 / 706" },
          failed_count: 0,
          error: null,
          updated_at_ts: 1_745_411_700,
        },
      ],
    } satisfies JobCenterPayload);
    apiMocks.getActivityCenter.mockResolvedValue({
      summary: {
        active_count: 1,
        failed_count: 0,
        primary_label: "Vector index",
        primary_progress: { completed: 0, total: 706, label: "0 / 706" },
      },
      items: [
        {
          id: "embedding-index",
          kind: "embedding_index",
          title: "Vector index",
          status: "waiting",
          detail:
            "Waiting for repository analysis. 706 repositories will be indexed automatically as analysis finishes.",
          progress: { completed: 0, total: 706, label: "0 / 706" },
          severity: "warning",
          action: { label: "Open settings", target: "settings", filter: null },
          updated_at_ts: null,
        },
      ],
      updated_at_ts: 1_745_411_700,
    } satisfies ActivityCenterPayload);

    render(<App />);

    expect(await screen.findByRole("button", { name: /background activity/i })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: /background activity/i }));

    expect(screen.getByRole("dialog", { name: /background activity/i })).toBeInTheDocument();
    expect(screen.getByText(/Waiting for repository analysis/i)).toBeInTheDocument();
  });

  it("shows job center progress in the toolbar activity indicator", async () => {
    apiMocks.hasTauriRuntime.mockReturnValue(true);
    apiMocks.getSettings.mockResolvedValue(connectedSettings);
    apiMocks.getDashboard.mockResolvedValue(connectedDashboard);
    apiMocks.getActivityCenter.mockResolvedValue({
      ...emptyActivityCenterPayload,
      summary: {
        active_count: 1,
        failed_count: 1,
        primary_label: "Repository analysis",
        primary_progress: { completed: 0, total: 706, label: "0 / 706" },
      },
    });
    apiMocks.getJobCenter.mockResolvedValue({
      overview: {
        running_count: 1,
        failed_count: 0,
        completed_recent_count: 12,
      },
      items: [
        {
          job_id: "embedding-index:1:local-fastembed:intfloat__multilingual-e5-base",
          kind: "embedding_index",
          status: "running",
          stage: "embedding_generating",
          title: "Vector index",
          message: "Generating embedding for tauri-apps/tauri",
          progress: { completed: 3, total: 10, label: "3 / 10" },
          failed_count: 0,
          error: null,
          updated_at_ts: 1_776_852_000,
        },
      ],
    } satisfies JobCenterPayload);

    render(<App />);

    expect(await screen.findByText("Vector index")).toBeInTheDocument();
    expect(screen.getByText("1 active")).toBeInTheDocument();
    expect(screen.getByText("3 / 10")).toBeInTheDocument();
    expect(screen.queryByText("0 / 706")).not.toBeInTheDocument();
  });

  it("refreshes activity center when an activity event arrives", async () => {
    const activityListener: {
      handler: ((payload: ActivityEventPayload) => void) | null;
    } = { handler: null };
    apiMocks.hasTauriRuntime.mockReturnValue(true);
    apiMocks.getSettings.mockResolvedValue(connectedSettings);
    apiMocks.getDashboard.mockResolvedValue(connectedDashboard);
    eventMocks.listenToActivityEvents.mockImplementation((handler) => {
      activityListener.handler = handler;
      return Promise.resolve(vi.fn());
    });

    render(<App />);

    await waitFor(() => expect(eventMocks.listenToActivityEvents).toHaveBeenCalledTimes(1));
    if (!activityListener.handler) {
      throw new Error("Activity event listener was not registered.");
    }
    activityListener.handler({
      job_id: "embedding-index",
      kind: "embedding_index",
      status: "running",
      stage: "embedding_generating",
      title: "Vector index",
      message: "Generating embeddings",
      current: 1,
      total: 10,
      repository_id: null,
      repository_full_name: null,
      embedding_provider: "local-fastembed",
      embedding_model: "intfloat/multilingual-e5-small",
      error: null,
      updated_at_ts: 1_776_852_000,
    });

    await waitFor(() => expect(apiMocks.getActivityCenter).toHaveBeenCalledTimes(2));
  });

  it("refreshes job center when a job event arrives", async () => {
    const jobListener: {
      handler: ((payload: JobEventPayload) => void) | null;
    } = { handler: null };
    apiMocks.hasTauriRuntime.mockReturnValue(true);
    apiMocks.getSettings.mockResolvedValue(connectedSettings);
    apiMocks.getDashboard.mockResolvedValue(connectedDashboard);
    jobEventMocks.listenToJobEvents.mockImplementation((handler) => {
      jobListener.handler = handler;
      return Promise.resolve(vi.fn());
    });

    render(<App />);

    await waitFor(() => expect(jobEventMocks.listenToJobEvents).toHaveBeenCalledTimes(1));
    await waitFor(() => expect(apiMocks.getJobCenter).toHaveBeenCalledTimes(1));
    if (!jobListener.handler) {
      throw new Error("Job event listener was not registered.");
    }
    jobListener.handler({
      job_id: "model-download:intfloat__multilingual-e5-small",
      item_id: null,
      kind: "model_download",
      status: "running",
      stage: "model_download_downloading",
      title: "Model download",
      message: "Downloading model",
      current: 50,
      total: 100,
      failed: 0,
      target_type: null,
      target_id: null,
      target_label: null,
      embedding_provider: "local-fastembed",
      embedding_model: "intfloat/multilingual-e5-small",
      error: null,
      updated_at_ts: 1_776_852_000,
    });

    await waitFor(() => expect(apiMocks.getJobCenter).toHaveBeenCalledTimes(2));
  });

  it("does not refresh legacy activity center when a job event arrives", async () => {
    let handler: ((payload: JobEventPayload) => void) | null;
    apiMocks.hasTauriRuntime.mockReturnValue(true);
    apiMocks.getSettings.mockResolvedValue(connectedSettings);
    apiMocks.getDashboard.mockResolvedValue(connectedDashboard);
    jobEventMocks.listenToJobEvents.mockImplementation((nextHandler) => {
      handler = nextHandler;
      return Promise.resolve(vi.fn());
    });

    render(<App />);

    await waitFor(() => expect(jobEventMocks.listenToJobEvents).toHaveBeenCalledTimes(1));
    const activityCallsBeforeEvent = apiMocks.getActivityCenter.mock.calls.length;

    act(() => {
      handler?.({
        job_id: "sync:1",
        item_id: null,
        kind: "sync_stars",
        status: "running",
        stage: "sync_discovering",
        title: "Star sync",
        message: "Syncing starred repositories",
        current: 0,
        total: 0,
        failed: 0,
        target_type: null,
        target_id: null,
        target_label: null,
        embedding_provider: null,
        embedding_model: null,
        error: null,
        updated_at_ts: 1_745_411_703,
      });
    });

    await waitFor(() => expect(apiMocks.getJobCenter).toHaveBeenCalledTimes(2));
    expect(apiMocks.getActivityCenter).toHaveBeenCalledTimes(activityCallsBeforeEvent);
  });

  it("still allows locale switching while settings is a standalone view", async () => {
    const user = userEvent.setup();

    render(<App />);

    await user.click(screen.getByRole("button", { name: "Settings" }));
    await user.selectOptions(screen.getByRole("combobox", { name: "Language" }), "zh-CN");

    expect(
      screen.getByRole("heading", { name: "\u8bbe\u7f6e" }),
    ).toBeInTheDocument();
    expect(
      screen.queryByRole("textbox", { name: "\u63cf\u8ff0\u4f60\u60f3\u6784\u5efa\u6216\u7814\u7a76\u7684\u5185\u5bb9" }),
    ).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "English" })).not.toBeInTheDocument();

    await user.selectOptions(screen.getByRole("combobox", { name: "\u8bed\u8a00" }), "en");

    expect(screen.getByRole("heading", { name: "Settings" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Back to home" })).not.toBeInTheDocument();
    const localeSelect = screen.getByRole("combobox", { name: "Language" });
    expect(within(localeSelect).getByRole("option", { name: "EN" })).toBeInTheDocument();
    expect(within(localeSelect).getByRole("option", { name: "\u4e2d\u6587" })).toBeInTheDocument();
  });
});
