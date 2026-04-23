import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { SettingsPage } from "../components/SettingsPage";
import i18n from "../i18n";
import type { SettingsPayload } from "../types";

const configuredSettings: SettingsPayload = {
  github_configured: true,
  chat_provider: "openai-compatible",
  chat_model: "gpt-4o-mini",
  chat_configured: true,
  chat_base_url: "https://api.example.test/v1",
  embedding_provider: "openai-compatible",
  embedding_model: "text-embedding-3-small",
  embedding_configured: true,
  embedding_base_url: "https://api.example.test/v1",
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
};

function renderSettings(
  overrides: Partial<SettingsPayload> = {},
  locale: "en" | "zh-CN" = "zh-CN",
  onSaveAiSettings = vi.fn(),
) {
  return render(
    <SettingsPage
      settings={{
        ...configuredSettings,
        ...overrides,
      }}
      currentLocale={locale}
      isSigningIn={false}
      isSyncing={false}
      isSavingAiSettings={false}
      isTestingChat={false}
      isAnalyzingFirstStar={false}
      onLocaleChange={vi.fn()}
      onSignInWithGitHub={vi.fn()}
      onSyncStars={vi.fn()}
      onSaveAiSettings={onSaveAiSettings}
      onTestChatConnection={vi.fn()}
      onAnalyzeFirstStar={vi.fn()}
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

test("renders configured model values", () => {
  renderSettings();

  expect(screen.getByText("已连接")).toBeInTheDocument();
  expect(screen.getByText("gpt-4o-mini")).toBeInTheDocument();
  expect(screen.getByText("text-embedding-3-small")).toBeInTheDocument();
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
      isAnalyzingFirstStar={false}
      onLocaleChange={onLocaleChange}
      onSignInWithGitHub={vi.fn()}
      onSyncStars={vi.fn()}
      onSaveAiSettings={vi.fn()}
      onTestChatConnection={vi.fn()}
      onAnalyzeFirstStar={vi.fn()}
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
  expect(screen.getByRole("button", { name: /分析第一个 Star/ })).toBeInTheDocument();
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
  expect(screen.getByRole("textbox", { name: /Embedding model/i })).toHaveValue(
    "intfloat/multilingual-e5-small",
  );
  expect(screen.queryByRole("textbox", { name: /Embedding base URL/i })).not.toBeInTheDocument();
  expect(screen.queryByLabelText(/Embedding API key/i)).not.toBeInTheDocument();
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
  );

  expect(screen.getByRole("textbox", { name: /Embedding model/i })).toHaveValue(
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

test("trims the local embedding model before saving", async () => {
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

  const model = screen.getByRole("textbox", { name: /Embedding model/i });
  await user.clear(model);
  await user.type(model, "  Alibaba-NLP/gte-base-en-v1.5  ");
  await user.click(screen.getByRole("button", { name: /Save AI Settings/i }));

  expect(onSaveAiSettings).toHaveBeenCalledWith(
    expect.objectContaining({
      embedding_provider: "local-fastembed",
      embedding_model: "Alibaba-NLP/gte-base-en-v1.5",
    }),
  );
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
