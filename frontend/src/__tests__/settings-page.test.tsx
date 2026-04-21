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
  render(
    <SettingsPage
      settings={configuredSettings}
      currentLocale="zh-CN"
      isSigningIn={false}
      isSyncing={false}
      isSavingAiSettings={false}
      isTestingChat={false}
      isAnalyzingFirstStar={false}
      onLocaleChange={vi.fn()}
      onSignInWithGitHub={vi.fn()}
      onSyncStars={vi.fn()}
      onSaveAiSettings={vi.fn()}
      onTestChatConnection={vi.fn()}
      onAnalyzeFirstStar={vi.fn()}
    />,
  );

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
  render(
    <SettingsPage
      settings={configuredSettings}
      currentLocale="zh-CN"
      isSigningIn={false}
      isSyncing={false}
      isSavingAiSettings={false}
      isTestingChat={false}
      isAnalyzingFirstStar={false}
      onLocaleChange={vi.fn()}
      onSignInWithGitHub={vi.fn()}
      onSyncStars={vi.fn()}
      onSaveAiSettings={vi.fn()}
      onTestChatConnection={vi.fn()}
      onAnalyzeFirstStar={vi.fn()}
    />,
  );

  expect(screen.getByText(/对话服务/)).toBeInTheDocument();
  expect(screen.getByLabelText(/对话模型/)).toHaveValue("gpt-4o-mini");
  expect(screen.getByText(/对话 API Key 已配置/)).toBeInTheDocument();
  expect(screen.getByRole("button", { name: /保存 AI 设置/ })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: /测试对话连接/ })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: /分析第一个 Star/ })).toBeInTheDocument();
});

test("shows local semantic search notice and hides api credential inputs in local mode", async () => {
  await i18n.changeLanguage("en");

  render(
    <SettingsPage
      settings={{
        ...configuredSettings,
        embedding_provider: null,
        embedding_model: null,
        embedding_configured: false,
        embedding_base_url: null,
      }}
      currentLocale="en"
      isSigningIn={false}
      isSyncing={false}
      isSavingAiSettings={false}
      isTestingChat={false}
      isAnalyzingFirstStar={false}
      onLocaleChange={vi.fn()}
      onSignInWithGitHub={vi.fn()}
      onSyncStars={vi.fn()}
      onSaveAiSettings={vi.fn()}
      onTestChatConnection={vi.fn()}
      onAnalyzeFirstStar={vi.fn()}
    />,
  );

  expect(screen.getByText("Local model")).toBeInTheDocument();
  expect(screen.getByText(/first use downloads the model and caches it locally/i)).toBeInTheDocument();
  expect(screen.queryByText("Embedding base URL")).not.toBeInTheDocument();
  expect(screen.queryByText("Embedding API key")).not.toBeInTheDocument();
  expect(screen.getByRole("textbox", { name: /Embedding model/i })).toHaveValue(
    "intfloat/multilingual-e5-small",
  );
});

test("saves local-fastembed semantic search settings without embedding api credentials", async () => {
  await i18n.changeLanguage("en");
  const onSaveAiSettings = vi.fn();
  const user = userEvent.setup();

  render(
    <SettingsPage
      settings={{
        ...configuredSettings,
        embedding_provider: null,
        embedding_model: null,
        embedding_configured: false,
        embedding_base_url: null,
      }}
      currentLocale="en"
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

test("does not send unchanged empty api key fields when saving ai settings", async () => {
  const onSaveAiSettings = vi.fn();
  const user = userEvent.setup();

  render(
    <SettingsPage
      settings={configuredSettings}
      currentLocale="zh-CN"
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
