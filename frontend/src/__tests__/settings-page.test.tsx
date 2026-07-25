import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { SettingsPage } from "../components/SettingsPage";
import i18n from "../i18n";
import type {
  LocalEmbeddingModelInstallProgressPayload,
  LocalEmbeddingModelsPayload,
  SettingsPayload,
} from "../types";

const configuredSettings: SettingsPayload = {
  github_configured: true,
  github_authorization_state: "connected",
  chat_provider: "openai-compatible",
  chat_model: "gpt-4o-mini",
  chat_api_key_set: true,
  embedding_api_key_set: true,
  chat_configured: true,
  chat_base_url: "https://api.example.test/v1",
  embedding_provider: "openai-compatible",
  embedding_model: "text-embedding-3-small",
  embedding_configured: true,
  local_embedding_ready: true,
  embedding_base_url: "https://api.example.test/v1",
  active_embedding_provider: "openai-compatible",
  active_embedding_model: "text-embedding-3-small",
  input_price_per_million: 0.15,
  output_price_per_million: 0.6,
  local_credentials_notice:
    "Credentials are stored locally on this machine and are not uploaded to an application backend.",
  storage_usage: {
    sqlite_bytes: 1536,
    vector_bytes: 4096,
    total_bytes: 5632,
    calculated_at: 1745411696,
  },
  vector_index: {
    status: "ready",
    embedding_provider: "openai-compatible",
    embedding_model: "text-embedding-3-small",
    indexed_repositories: 12,
    total_repositories: 12,
    last_error: null,
  },
  embedding_search: {
    desired_provider: "openai-compatible",
    desired_model: "text-embedding-3-small",
    active_provider: "openai-compatible",
    active_model: "text-embedding-3-small",
    desired_index: {
      status: "ready",
      embedding_provider: "openai-compatible",
      embedding_model: "text-embedding-3-small",
      indexed_repositories: 12,
      total_repositories: 12,
      last_error: null,
    },
    active_index: {
      status: "ready",
      embedding_provider: "openai-compatible",
      embedding_model: "text-embedding-3-small",
      indexed_repositories: 12,
      total_repositories: 12,
      last_error: null,
    },
    active_search_available: true,
    search_provider: "openai-compatible",
    search_model: "text-embedding-3-small",
    search_unavailable_reason: null,
    pending_promotion: false,
  },
};

const localEmbeddingModels: LocalEmbeddingModelsPayload = {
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
    {
      id: "Alibaba-NLP/gte-base-en-v1.5",
      label: "GTE Base EN v1.5",
      recommended: false,
      installed: false,
      downloaded_bytes: 0,
      total_bytes: 556_569_658,
      selected: false,
    },
  ],
};

function renderSettings(
  overrides: Partial<SettingsPayload> = {},
  locale: "en" | "zh-CN" = "zh-CN",
  onSaveAiSettings = vi.fn(),
  onSignOutCurrentAccount = vi.fn(),
  onPurgeCurrentAccountAndSignOut = vi.fn(),
  models: LocalEmbeddingModelsPayload | null = localEmbeddingModels,
  installProgress: LocalEmbeddingModelInstallProgressPayload | null = null,
  installSpeedBytesPerSecond: number | null = null,
  options: {
    isPurgingCurrentAccount?: boolean;
    deletingLocalEmbeddingModelId?: string | null;
    statusMessage?: string | null;
    purgeStatusMessage?: string | null;
  } = {},
) {
  return render(
    <SettingsPage
      settings={{
        ...configuredSettings,
        ...overrides,
      }}
      localEmbeddingModels={models}
      currentLocale={locale}
      isSigningIn={false}
      isSyncing={false}
      isSavingAiSettings={false}
      isTestingChat={false}
      isPurgingCurrentAccount={options.isPurgingCurrentAccount ?? false}
      isInstallingLocalEmbeddingModel={Boolean(installProgress)}
      installingLocalEmbeddingModelId={installProgress?.model_id ?? null}
      deletingLocalEmbeddingModelId={options.deletingLocalEmbeddingModelId ?? null}
      localEmbeddingInstallProgress={installProgress}
      localEmbeddingInstallSpeedBytesPerSecond={installSpeedBytesPerSecond}
      statusMessage={options.statusMessage ?? null}
      purgeStatusMessage={options.purgeStatusMessage ?? null}
      onLocaleChange={vi.fn()}
      onSignInWithGitHub={vi.fn()}
      onSyncStars={vi.fn()}
      onSaveAiSettings={onSaveAiSettings}
      onSignOutCurrentAccount={onSignOutCurrentAccount}
      onPurgeCurrentAccountAndSignOut={onPurgeCurrentAccountAndSignOut}
      onTestChatConnection={vi.fn()}
    />,
  );
}

function expectedLocalTime(timestamp: number) {
  return new Intl.DateTimeFormat("en-US", {
    dateStyle: "medium",
    timeStyle: "short",
  }).format(new Date(timestamp * 1000));
}

beforeEach(async () => {
  await i18n.changeLanguage("zh-CN");
});

afterEach(() => {
  cleanup();
});

test("renders local credentials notice", () => {
  renderSettings(
    {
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
    },
    "zh-CN",
  );

  expect(screen.getByText(/当前设备本地/)).toBeInTheDocument();
});

test("renders Ollama as an explicit chat provider option", async () => {
  await i18n.changeLanguage("en");

  renderSettings({}, "en");

  const provider = screen.getByRole("combobox", { name: /Chat provider/i });
  const ollamaOption = screen.getByRole("option", { name: "Ollama" });

  expect(provider).toContainElement(ollamaOption);
  expect(ollamaOption).toHaveValue("ollama");
});

test("renders configured model values", () => {
  renderSettings();

  expect(screen.getByText("已连接")).toBeInTheDocument();
  expect(screen.getByText("gpt-4o-mini")).toBeInTheDocument();
  expect(screen.getAllByText("text-embedding-3-small").length).toBeGreaterThan(0);
});

test("renders locale switch in settings while keeping GitHub account controls out", () => {
  renderSettings(
    {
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
    },
    "zh-CN",
  );

  expect(screen.getByRole("combobox", { name: /语言/ })).toBeInTheDocument();
  expect(screen.getByRole("option", { name: "中文" })).toBeInTheDocument();
  expect(screen.getByRole("option", { name: "EN" })).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: /连接 GitHub/ })).not.toBeInTheDocument();
  expect(screen.queryByRole("button", { name: /同步 Star/ })).not.toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "English" })).not.toBeInTheDocument();
});

test("calls locale change from the settings locale switch", async () => {
  const onLocaleChange = vi.fn();
  const user = userEvent.setup();
  await i18n.changeLanguage("en");

  render(
    <SettingsPage
      settings={configuredSettings}
      currentLocale="en"
      isSigningIn={false}
      isSyncing={false}
      isSavingAiSettings={false}
      isTestingChat={false}
      onLocaleChange={onLocaleChange}
      onSignInWithGitHub={vi.fn()}
      onSyncStars={vi.fn()}
      onSaveAiSettings={vi.fn()}
      onSignOutCurrentAccount={vi.fn()}
      onPurgeCurrentAccountAndSignOut={vi.fn()}
      onTestChatConnection={vi.fn()}
    />,
  );

  await user.selectOptions(screen.getByRole("combobox", { name: /Language/ }), "zh-CN");

  expect(onLocaleChange).toHaveBeenCalledWith("zh-CN");
});

test("renders ai settings controls in simplified chinese", () => {
  renderSettings({}, "zh-CN");

  expect(screen.getByText(/对话服务/)).toBeInTheDocument();
  expect(screen.getByLabelText(/对话模型/)).toHaveValue("gpt-4o-mini");
  expect(screen.getByText(/对话 API Key 已配置/)).toBeInTheDocument();
  expect(screen.getByRole("button", { name: /保存 AI 设置/ })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: /测试对话连接/ })).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: /分析第一个 Star/ })).not.toBeInTheDocument();
});

test("does not render the analyze first star maintenance action", async () => {
  await i18n.changeLanguage("en");

  renderSettings({}, "en");

  expect(screen.queryByRole("button", { name: /Analyze First Star/i })).not.toBeInTheDocument();
});

test("keeps persisted chat api key out of the replacement input", async () => {
  await i18n.changeLanguage("en");

  renderSettings({}, "en");

  const apiKey = screen.getByLabelText(/Chat API key/i);
  expect(apiKey).toHaveAttribute("type", "password");
  expect(apiKey).toHaveValue("");
  expect(apiKey).toHaveAttribute("placeholder", "********");
  expect(screen.queryByRole("button", { name: /Show chat API key/i })).not.toBeInTheDocument();
  expect(screen.getByText(/Chat API key configured/i)).toBeInTheDocument();
});

test("preserves dirty AI form fields when refreshed settings arrive", async () => {
  await i18n.changeLanguage("en");
  const user = userEvent.setup();
  const props = {
    settings: configuredSettings,
    localEmbeddingModels,
    currentLocale: "en" as const,
    isSigningIn: false,
    isSyncing: false,
    isSavingAiSettings: false,
    isTestingChat: false,
    onLocaleChange: vi.fn(),
    onSignInWithGitHub: vi.fn(),
    onSyncStars: vi.fn(),
    onSaveAiSettings: vi.fn(),
    onSignOutCurrentAccount: vi.fn(),
    onPurgeCurrentAccountAndSignOut: vi.fn(),
    onTestChatConnection: vi.fn(),
  };

  const view = render(<SettingsPage {...props} />);

  await user.clear(screen.getByRole("textbox", { name: /Chat base URL/i }));
  await user.type(screen.getByRole("textbox", { name: /Chat base URL/i }), "https://draft.test/v1");
  await user.clear(screen.getByRole("textbox", { name: /^Chat model$/i }));
  await user.type(screen.getByRole("textbox", { name: /^Chat model$/i }), "draft-chat-model");
  await user.clear(screen.getByRole("textbox", { name: /^Embedding model$/i }));
  await user.type(
    screen.getByRole("textbox", { name: /^Embedding model$/i }),
    "draft-embedding-model",
  );

  view.rerender(
    <SettingsPage
      {...props}
      settings={{
        ...configuredSettings,
        chat_base_url: "https://server-refresh.test/v1",
        chat_model: "server-chat-model",
        embedding_model: "server-embedding-model",
      }}
    />,
  );

  expect(screen.getByRole("textbox", { name: /Chat base URL/i })).toHaveValue(
    "https://draft.test/v1",
  );
  expect(screen.getByRole("textbox", { name: /^Chat model$/i })).toHaveValue(
    "draft-chat-model",
  );
  expect(screen.getByRole("textbox", { name: /^Embedding model$/i })).toHaveValue(
    "draft-embedding-model",
  );
});

test("shows the local semantic search notice and hides remote embedding credentials in local mode", async () => {
  await i18n.changeLanguage("en");

  renderSettings(
    {
      embedding_provider: null,
      embedding_model: null,
      embedding_configured: false,
      embedding_base_url: null,
    },
    "en",
  );

  expect(screen.getByText(/first use downloads the model and caches it locally/i)).toBeInTheDocument();
  expect(
    screen.getByText(/no cloud embedding API, base URL, or embedding API key is required/i),
  ).toBeInTheDocument();
  expect(screen.getByText(/Cache location: C:\/cache\/fastembed-cache/i)).toBeInTheDocument();
  expect(screen.getByText("Multilingual E5 Small")).toBeInTheDocument();
  expect(screen.getByRole("combobox", { name: /Local embedding model/i })).toHaveValue(
    "intfloat/multilingual-e5-small",
  );
  expect(screen.getByRole("option", { name: "Multilingual E5 Small (Installed)" })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Install" })).toBeDisabled();
  expect(screen.getByRole("button", { name: "Delete" })).toBeEnabled();
  expect(screen.queryByRole("textbox", { name: /Embedding base URL/i })).not.toBeInTheDocument();
  expect(screen.queryByLabelText(/Embedding API key/i)).not.toBeInTheDocument();
});

test("allows choosing another desired model while target index is building", async () => {
  await i18n.changeLanguage("en");

  renderSettings(
    {
      embedding_provider: "local-fastembed",
      embedding_model: "intfloat/multilingual-e5-base",
      embedding_configured: true,
      local_embedding_ready: true,
      embedding_base_url: null,
      vector_index: {
        status: "running",
        embedding_provider: "local-fastembed",
        embedding_model: "intfloat/multilingual-e5-base",
        indexed_repositories: 3,
        total_repositories: 12,
        last_error: null,
      },
      embedding_search: {
        ...configuredSettings.embedding_search,
        desired_provider: "local-fastembed",
        desired_model: "intfloat/multilingual-e5-base",
        active_provider: "local-fastembed",
        active_model: "intfloat/multilingual-e5-small",
        active_search_available: true,
        search_provider: "local-fastembed",
        search_model: "intfloat/multilingual-e5-small",
        search_unavailable_reason: null,
        pending_promotion: true,
        desired_index: {
          status: "running",
          embedding_provider: "local-fastembed",
          embedding_model: "intfloat/multilingual-e5-base",
          indexed_repositories: 3,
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
      },
    },
    "en",
  );

  expect(screen.getByRole("combobox", { name: /Embedding provider/i })).toBeEnabled();
  expect(screen.getByRole("combobox", { name: /Local embedding model/i })).toBeEnabled();
  expect(screen.getByText("Embedding index status")).toBeInTheDocument();
  expect(screen.getByText("Selected embedding model")).toBeInTheDocument();
  expect(screen.getByText("Actual search model")).toBeInTheDocument();
  expect(screen.getByText("Selected model index")).toBeInTheDocument();
  expect(screen.getAllByText("intfloat/multilingual-e5-base").length).toBeGreaterThan(0);
  expect(screen.getAllByText("intfloat/multilingual-e5-small").length).toBeGreaterThan(0);
  expect(screen.getByText(/Building selected index: 3 \/ 12/i)).toBeInTheDocument();
  expect(screen.getByText(/Current search index: intfloat\/multilingual-e5-small/i)).toBeInTheDocument();
});

test("opens activity center from vector index status", async () => {
  await i18n.changeLanguage("en");
  const user = userEvent.setup();
  const onOpenActivityCenter = vi.fn();

  render(
    <SettingsPage
      settings={{
        ...configuredSettings,
        embedding_provider: "local-fastembed",
        embedding_model: "intfloat/multilingual-e5-base",
        embedding_configured: true,
        local_embedding_ready: true,
        embedding_base_url: null,
        vector_index: {
          status: "running",
          embedding_provider: "local-fastembed",
          embedding_model: "intfloat/multilingual-e5-base",
          indexed_repositories: 3,
          total_repositories: 12,
          last_error: null,
        },
        embedding_search: {
          ...configuredSettings.embedding_search,
          desired_provider: "local-fastembed",
          desired_model: "intfloat/multilingual-e5-base",
          desired_index: {
            status: "running",
            embedding_provider: "local-fastembed",
            embedding_model: "intfloat/multilingual-e5-base",
            indexed_repositories: 3,
            total_repositories: 12,
            last_error: null,
          },
        },
      }}
      localEmbeddingModels={localEmbeddingModels}
      currentLocale="en"
      isSigningIn={false}
      isSyncing={false}
      isSavingAiSettings={false}
      isTestingChat={false}
      onLocaleChange={vi.fn()}
      onSignInWithGitHub={vi.fn()}
      onSyncStars={vi.fn()}
      onSaveAiSettings={vi.fn()}
      onSignOutCurrentAccount={vi.fn()}
      onPurgeCurrentAccountAndSignOut={vi.fn()}
      onOpenActivityCenter={onOpenActivityCenter}
      onTestChatConnection={vi.fn()}
    />,
  );

  await user.click(screen.getByRole("button", { name: /Open activity center/i }));

  expect(onOpenActivityCenter).toHaveBeenCalledTimes(1);
});

test("shows local embedding install progress and download speed", async () => {
  await i18n.changeLanguage("en");

  renderSettings(
    {
      embedding_provider: "local-fastembed",
      embedding_model: "Alibaba-NLP/gte-base-en-v1.5",
      embedding_configured: false,
      embedding_base_url: null,
    },
    "en",
    vi.fn(),
    vi.fn(),
    vi.fn(),
    localEmbeddingModels,
    {
      model_id: "Alibaba-NLP/gte-base-en-v1.5",
      installed: false,
      downloaded_bytes: 4096,
      total_bytes: 8192,
    },
    2048,
  );

  await userEvent.selectOptions(
    screen.getByRole("combobox", { name: /Local embedding model/i }),
    "Alibaba-NLP/gte-base-en-v1.5",
  );

  expect(screen.getByText(/Downloaded: 4 KB \/ 8 KB \(50%\)/i)).toBeInTheDocument();
  expect(screen.getByText(/Speed: 2 KB\/s/i)).toBeInTheDocument();
  expect(screen.getByRole("button", { name: /Installing/i })).toBeDisabled();
});

test("shows deleting state without labeling local model deletion as installation", async () => {
  await i18n.changeLanguage("en");

  renderSettings(
    {
      embedding_provider: "local-fastembed",
      embedding_model: "intfloat/multilingual-e5-small",
      embedding_configured: true,
      embedding_base_url: null,
    },
    "en",
    vi.fn(),
    vi.fn(),
    vi.fn(),
    localEmbeddingModels,
    null,
    null,
    { deletingLocalEmbeddingModelId: "intfloat/multilingual-e5-small" },
  );

  expect(screen.getByRole("button", { name: "Install" })).toBeDisabled();
  expect(screen.getByRole("button", { name: "Deleting..." })).toBeDisabled();
  expect(screen.queryByRole("button", { name: /Installing/i })).not.toBeInTheDocument();
});

test("renders runtime-provided local embedding model entries without relying on built-in labels", async () => {
  await i18n.changeLanguage("en");

  renderSettings(
    {
      embedding_provider: "local-fastembed",
      embedding_model: "BAAI/bge-m3",
      embedding_configured: true,
      embedding_base_url: null,
    },
    "en",
    vi.fn(),
    vi.fn(),
    vi.fn(),
    {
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
          total_bytes: 2_284_711_286,
          selected: true,
        },
      ],
    },
  );

  expect(screen.getByText("Runtime Catalog BGE M3")).toBeInTheDocument();
  expect(screen.getByText(/Cache location: C:\/cache\/runtime-fastembed-cache/i)).toBeInTheDocument();
  expect(screen.getByRole("combobox", { name: /Local embedding model/i })).toHaveValue("BAAI/bge-m3");
  expect(screen.getByText(/Install this model before saving/i)).toBeInTheDocument();
  expect(screen.getByRole("button", { name: /Save AI Settings/i })).toBeDisabled();
});

test("preserves an existing supported local embedding model in the local mode selector", async () => {
  await i18n.changeLanguage("en");

  renderSettings(
    {
      embedding_provider: "local-fastembed",
      embedding_model: "Alibaba-NLP/gte-base-en-v1.5",
      embedding_configured: true,
      embedding_base_url: null,
    },
    "en",
    vi.fn(),
    vi.fn(),
    vi.fn(),
    {
      ...localEmbeddingModels,
      selected_model: "Alibaba-NLP/gte-base-en-v1.5",
      models: localEmbeddingModels.models.map((model) => ({
        ...model,
        installed: model.id === "Alibaba-NLP/gte-base-en-v1.5" ? true : model.installed,
        selected: model.id === "Alibaba-NLP/gte-base-en-v1.5",
      })),
    },
  );

  expect(screen.getByText("GTE Base EN v1.5")).toBeInTheDocument();
  expect(screen.getByRole("combobox", { name: /Local embedding model/i })).toHaveValue(
    "Alibaba-NLP/gte-base-en-v1.5",
  );
});

test("recognizes the local_fastembed alias as local mode", async () => {
  await i18n.changeLanguage("en");

  renderSettings(
    {
      embedding_provider: "local_fastembed",
      embedding_model: "intfloat/multilingual-e5-small",
      embedding_configured: true,
      embedding_base_url: null,
    },
    "en",
  );

  expect(screen.getByRole("combobox", { name: /Embedding provider/i })).toHaveValue(
    "local-fastembed",
  );
  expect(screen.queryByRole("textbox", { name: /Embedding base URL/i })).not.toBeInTheDocument();
  expect(screen.queryByLabelText(/Embedding API key/i)).not.toBeInTheDocument();
});

test("switching from remote to local saves a supported local preset instead of the remote model", async () => {
  await i18n.changeLanguage("en");
  const onSaveAiSettings = vi.fn();
  const user = userEvent.setup();

  renderSettings({}, "en", onSaveAiSettings);

  await user.selectOptions(
    screen.getByRole("combobox", { name: /Embedding provider/i }),
    "local-fastembed",
  );
  await user.click(screen.getByRole("button", { name: /Save AI Settings/i }));

  expect(onSaveAiSettings).toHaveBeenCalledWith(
    expect.objectContaining({
      embedding_provider: "local-fastembed",
      embedding_model: "intfloat/multilingual-e5-small",
      embedding_base_url: null,
    }),
  );
  expect(onSaveAiSettings.mock.calls[0][0]).not.toHaveProperty("embedding_api_key");
});

test("saving already-local settings omits untouched remote embedding base url", async () => {
  await i18n.changeLanguage("en");
  const onSaveAiSettings = vi.fn();
  const user = userEvent.setup();

  renderSettings(
    {
      embedding_provider: "local-fastembed",
      embedding_model: "intfloat/multilingual-e5-small",
      embedding_configured: true,
      embedding_base_url: null,
    },
    "en",
    onSaveAiSettings,
  );

  await user.click(screen.getByRole("button", { name: /Save AI Settings/i }));

  expect(onSaveAiSettings).toHaveBeenCalledWith(
    expect.objectContaining({
      embedding_provider: "local-fastembed",
      embedding_model: "intfloat/multilingual-e5-small",
    }),
  );
  expect(onSaveAiSettings.mock.calls[0][0]).not.toHaveProperty("embedding_base_url");
});

test("selecting another local embedding model saves the chosen preset", async () => {
  await i18n.changeLanguage("en");
  const onSaveAiSettings = vi.fn();
  const user = userEvent.setup();

  renderSettings(
    {
      embedding_provider: "local-fastembed",
      embedding_model: "intfloat/multilingual-e5-small",
      embedding_configured: true,
      embedding_base_url: null,
    },
    "en",
    onSaveAiSettings,
    vi.fn(),
    vi.fn(),
    {
      ...localEmbeddingModels,
      models: localEmbeddingModels.models.map((model) => ({
        ...model,
        installed: true,
      })),
    },
  );

  await user.selectOptions(
    screen.getByRole("combobox", { name: /Local embedding model/i }),
    "Alibaba-NLP/gte-base-en-v1.5",
  );
  await user.click(screen.getByRole("button", { name: /Save AI Settings/i }));

  expect(onSaveAiSettings).toHaveBeenCalledWith(
    expect.objectContaining({
      embedding_provider: "local-fastembed",
      embedding_model: "Alibaba-NLP/gte-base-en-v1.5",
    }),
  );
});

test("does not save an uninstalled local embedding model", async () => {
  await i18n.changeLanguage("en");
  const onSaveAiSettings = vi.fn();
  const user = userEvent.setup();

  renderSettings(
    {
      embedding_provider: "local-fastembed",
      embedding_model: "intfloat/multilingual-e5-small",
      embedding_configured: true,
      embedding_base_url: null,
    },
    "en",
    onSaveAiSettings,
  );

  await user.selectOptions(
    screen.getByRole("combobox", { name: /Local embedding model/i }),
    "Alibaba-NLP/gte-base-en-v1.5",
  );

  expect(screen.getByText(/Install this model before saving/i)).toBeInTheDocument();
  expect(screen.getByRole("button", { name: /Save AI Settings/i })).toBeDisabled();
  expect(onSaveAiSettings).not.toHaveBeenCalled();
});

test("switching back to OpenAI-compatible restores the in-session remote embedding fields", async () => {
  await i18n.changeLanguage("en");
  const user = userEvent.setup();

  renderSettings({}, "en");

  const provider = screen.getByRole("combobox", { name: /Embedding provider/i });
  const baseUrl = screen.getByRole("textbox", { name: /Embedding base URL/i });
  const model = screen.getByRole("textbox", { name: /Embedding model/i });
  const apiKey = screen.getByLabelText(/Embedding API key/i);

  await user.clear(baseUrl);
  await user.type(baseUrl, "https://remote.example.test/v1");
  await user.clear(model);
  await user.type(model, "text-embedding-3-large");
  await user.type(apiKey, "remote-secret");
  await user.selectOptions(provider, "local-fastembed");
  await user.selectOptions(provider, "openai-compatible");

  expect(screen.getByRole("textbox", { name: /Embedding base URL/i })).toHaveValue(
    "https://remote.example.test/v1",
  );
  expect(screen.getByRole("textbox", { name: /Embedding model/i })).toHaveValue(
    "text-embedding-3-large",
  );
  expect(screen.getByLabelText(/Embedding API key/i)).toHaveValue("remote-secret");
});

test("switching from persisted local settings to OpenAI-compatible starts with an empty remote model field", async () => {
  await i18n.changeLanguage("en");
  const user = userEvent.setup();

  renderSettings(
    {
      embedding_provider: "local-fastembed",
      embedding_model: "Alibaba-NLP/gte-base-en-v1.5",
      embedding_configured: true,
      embedding_base_url: null,
    },
    "en",
  );

  await user.selectOptions(
    screen.getByRole("combobox", { name: /Embedding provider/i }),
    "openai-compatible",
  );

  expect(screen.getByRole("textbox", { name: /Embedding model/i })).toHaveValue("");
});

test("switching from persisted local settings to OpenAI-compatible clears the old local model on save", async () => {
  await i18n.changeLanguage("en");
  const onSaveAiSettings = vi.fn();
  const user = userEvent.setup();

  renderSettings(
    {
      embedding_provider: "local-fastembed",
      embedding_model: "Alibaba-NLP/gte-base-en-v1.5",
      embedding_configured: true,
      embedding_base_url: null,
    },
    "en",
    onSaveAiSettings,
  );

  await user.selectOptions(
    screen.getByRole("combobox", { name: /Embedding provider/i }),
    "openai-compatible",
  );
  await user.click(screen.getByRole("button", { name: /Save AI Settings/i }));

  expect(onSaveAiSettings).toHaveBeenCalledWith(
    expect.objectContaining({
      embedding_provider: "openai-compatible",
      embedding_model: "",
    }),
  );
});

test("does not send unchanged empty api key fields when saving ai settings", async () => {
  const onSaveAiSettings = vi.fn();
  const user = userEvent.setup();

  renderSettings({}, "zh-CN", onSaveAiSettings);

  await user.click(screen.getByRole("button", { name: /保存 AI 设置/ }));

  expect(onSaveAiSettings).toHaveBeenCalledWith(
    expect.objectContaining({
      chat_provider: "openai-compatible",
      chat_model: "gpt-4o-mini",
      embedding_model: "text-embedding-3-small",
    }),
  );
  expect(onSaveAiSettings.mock.calls[0][0]).not.toHaveProperty("chat_api_key");
  expect(onSaveAiSettings.mock.calls[0][0]).not.toHaveProperty("embedding_api_key");
  expect(onSaveAiSettings.mock.calls[0][0]).not.toHaveProperty("chat_base_url");
  expect(onSaveAiSettings.mock.calls[0][0]).not.toHaveProperty("embedding_base_url");
  expect(onSaveAiSettings.mock.calls[0][0]).not.toHaveProperty("input_price_per_million");
  expect(onSaveAiSettings.mock.calls[0][0]).not.toHaveProperty("output_price_per_million");
});

test("sends null when a configured chat api key is edited and cleared", async () => {
  await i18n.changeLanguage("en");
  const onSaveAiSettings = vi.fn();
  const user = userEvent.setup();

  renderSettings({}, "en", onSaveAiSettings);

  const apiKey = screen.getByLabelText(/Chat API key/i);
  await user.type(apiKey, "replacement-secret");
  await user.clear(apiKey);
  await user.click(screen.getByRole("button", { name: /Save AI Settings/i }));

  expect(onSaveAiSettings.mock.calls[0][0]).toHaveProperty("chat_api_key", null);
});

test("sends null when a remote embedding api key is edited and cleared", async () => {
  await i18n.changeLanguage("en");
  const onSaveAiSettings = vi.fn();
  const user = userEvent.setup();

  renderSettings({}, "en", onSaveAiSettings);

  const apiKey = screen.getByLabelText(/Embedding API key/i);
  await user.type(apiKey, "replacement-secret");
  await user.clear(apiKey);
  await user.click(screen.getByRole("button", { name: /Save AI Settings/i }));

  expect(onSaveAiSettings.mock.calls[0][0]).toHaveProperty("embedding_api_key", null);
});

test("sends null when edited base url and price fields are cleared", async () => {
  await i18n.changeLanguage("en");
  const onSaveAiSettings = vi.fn();
  const user = userEvent.setup();

  renderSettings({}, "en", onSaveAiSettings);

  await user.clear(screen.getByRole("textbox", { name: /Chat base URL/i }));
  await user.clear(screen.getByRole("textbox", { name: /Embedding base URL/i }));
  await user.clear(screen.getByRole("textbox", { name: /Input price/i }));
  await user.clear(screen.getByRole("textbox", { name: /Output price/i }));
  await user.click(screen.getByRole("button", { name: /Save AI Settings/i }));

  expect(onSaveAiSettings.mock.calls[0][0]).toMatchObject({
    chat_base_url: null,
    embedding_base_url: null,
    input_price_per_million: null,
    output_price_per_million: null,
  });
});

test("shows price validation errors and blocks saving invalid values", async () => {
  await i18n.changeLanguage("en");
  const onSaveAiSettings = vi.fn();
  const user = userEvent.setup();

  renderSettings({}, "en", onSaveAiSettings);

  const inputPrice = screen.getByRole("textbox", { name: /Input price/i });
  const outputPrice = screen.getByRole("textbox", { name: /Output price/i });
  await user.clear(inputPrice);
  await user.type(inputPrice, "not-a-number");
  await user.clear(outputPrice);
  await user.type(outputPrice, "-1");
  await user.click(screen.getByRole("button", { name: /Save AI Settings/i }));

  expect(screen.getAllByText("Enter a non-negative number.")).toHaveLength(2);
  expect(inputPrice).toHaveAttribute("aria-invalid", "true");
  expect(outputPrice).toHaveAttribute("aria-invalid", "true");
  expect(onSaveAiSettings).not.toHaveBeenCalled();
});

test("renders a storage usage section with sqlite, vector, and total sizes", async () => {
  await i18n.changeLanguage("en");

  renderSettings({}, "en");

  expect(screen.getByText("Local storage usage")).toBeInTheDocument();
  expect(screen.getByText("SQLite database")).toBeInTheDocument();
  expect(screen.getByText("1.5 KB")).toBeInTheDocument();
  expect(screen.getByText("Vector search index")).toBeInTheDocument();
  expect(screen.getByText("4 KB")).toBeInTheDocument();
  expect(screen.getByText("Total local storage")).toBeInTheDocument();
  expect(screen.getByText("5.5 KB")).toBeInTheDocument();
  expect(
    screen.getByText(`Updated ${expectedLocalTime(configuredSettings.storage_usage.calculated_at)}`),
  ).toBeInTheDocument();
});

test("renders zero-byte storage telemetry without failing", async () => {
  await i18n.changeLanguage("en");

  renderSettings(
    {
      storage_usage: {
        sqlite_bytes: 0,
        vector_bytes: 0,
        total_bytes: 0,
        calculated_at: 1745366400,
      },
    } as Partial<SettingsPayload>,
    "en",
  );

  expect(screen.getAllByText("0 B")).toHaveLength(3);
});

test("expands purge confirmation on first click without purging immediately", async () => {
  await i18n.changeLanguage("en");
  const user = userEvent.setup();
  const onPurgeCurrentAccountAndSignOut = vi.fn();

  renderSettings(
    {},
    "en",
    vi.fn(),
    vi.fn(),
    onPurgeCurrentAccountAndSignOut,
  );

  expect(screen.queryByLabelText('Type "CONFIRM" to continue')).not.toBeInTheDocument();

  await user.click(screen.getByRole("button", { name: "Purge and Sign out" }));

  expect(screen.getByLabelText('Type "CONFIRM" to continue')).toBeInTheDocument();
  expect(onPurgeCurrentAccountAndSignOut).not.toHaveBeenCalled();
});

test("shows feedback instead of ignoring clicks when purge confirmation does not match", async () => {
  await i18n.changeLanguage("en");
  const user = userEvent.setup();
  const onPurgeCurrentAccountAndSignOut = vi.fn();

  renderSettings(
    {},
    "en",
    vi.fn(),
    vi.fn(),
    onPurgeCurrentAccountAndSignOut,
  );

  await user.click(screen.getByRole("button", { name: "Purge and Sign out" }));
  await user.type(screen.getByLabelText('Type "CONFIRM" to continue'), "confirm");
  await user.click(screen.getByRole("button", { name: "Purge and Sign out" }));

  expect(screen.getByText("Confirmation text does not match.")).toBeInTheDocument();
  expect(onPurgeCurrentAccountAndSignOut).not.toHaveBeenCalled();
});

test("calls purge when zh-CN confirmation text matches", async () => {
  const user = userEvent.setup();
  const onPurgeCurrentAccountAndSignOut = vi.fn();

  renderSettings(
    {},
    "zh-CN",
    vi.fn(),
    vi.fn(),
    onPurgeCurrentAccountAndSignOut,
  );

  await user.click(screen.getByRole("button", { name: "清理并退出" }));
  await user.type(screen.getByLabelText('输入“确认”以继续'), "确认");
  await user.click(screen.getByRole("button", { name: "清理并退出" }));

  expect(onPurgeCurrentAccountAndSignOut).toHaveBeenCalledTimes(1);
});

test("shows purge progress and blocks duplicate purge clicks while request is running", async () => {
  const onPurgeCurrentAccountAndSignOut = vi.fn();

  renderSettings(
    {},
    "zh-CN",
    vi.fn(),
    vi.fn(),
    onPurgeCurrentAccountAndSignOut,
    localEmbeddingModels,
    null,
    null,
    { isPurgingCurrentAccount: true },
  );

  const purgeButton = screen.getByRole("button", { name: "正在清理..." });
  expect(purgeButton).toBeDisabled();
  expect(onPurgeCurrentAccountAndSignOut).not.toHaveBeenCalled();
});

test("shows purge command failures next to the purge confirmation controls", async () => {
  const user = userEvent.setup();

  renderSettings(
    {},
    "zh-CN",
    vi.fn(),
    vi.fn(),
    vi.fn(),
    localEmbeddingModels,
    null,
    null,
    { purgeStatusMessage: "Cannot purge account while repository jobs are still running" },
  );

  await user.click(screen.getByRole("button", { name: "清理并退出" }));

  expect(
    screen.getByText("Cannot purge account while repository jobs are still running"),
  ).toBeInTheDocument();
});

test("blocks purge until zh-CN confirmation text matches the trimmed confirmation word", async () => {
  const user = userEvent.setup();

  renderSettings({}, "zh-CN");

  await user.click(screen.getByRole("button", { name: "清理并退出" }));

  const purgeButton = screen.getByRole("button", { name: "清理并退出" });
  const confirmationInput = screen.getByLabelText('输入“确认”以继续');

  expect(screen.getByRole("button", { name: "退出登录" })).toBeInTheDocument();
  expect(purgeButton).toHaveAttribute("aria-disabled", "true");

  await user.type(confirmationInput, "确认中");
  expect(purgeButton).toHaveAttribute("aria-disabled", "true");

  await user.clear(confirmationInput);
  await user.type(confirmationInput, " 确认 ");
  expect(purgeButton).toHaveAttribute("aria-disabled", "false");
});

test("blocks purge until en confirmation text matches the trimmed confirmation word", async () => {
  await i18n.changeLanguage("en");
  const user = userEvent.setup();

  renderSettings({}, "en");

  await user.click(screen.getByRole("button", { name: "Purge and Sign out" }));

  const purgeButton = screen.getByRole("button", { name: "Purge and Sign out" });
  const confirmationInput = screen.getByLabelText('Type "CONFIRM" to continue');

  expect(screen.getByRole("button", { name: "Sign out" })).toBeInTheDocument();
  expect(purgeButton).toHaveAttribute("aria-disabled", "true");

  await user.type(confirmationInput, "confirm");
  expect(purgeButton).toHaveAttribute("aria-disabled", "true");

  await user.clear(confirmationInput);
  await user.type(confirmationInput, " CONFIRM ");
  expect(purgeButton).toHaveAttribute("aria-disabled", "false");
});
