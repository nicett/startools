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

beforeEach(async () => {
  await i18n.changeLanguage("zh-CN");
});

afterEach(() => {
  cleanup();
});

test("renders local credentials notice", () => {
  render(
    <SettingsPage
      settings={{
        ...configuredSettings,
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
      }}
      currentLocale="zh-CN"
      isSigningIn={false}
      isSyncing={false}
      isSavingAiSettings={false}
      isTestingChat={false}
      isAnalyzingFirstStar={false}
      onLocaleChange={() => undefined}
      onSignInWithGitHub={() => undefined}
      onSyncStars={() => undefined}
      onSaveAiSettings={() => undefined}
      onTestChatConnection={() => undefined}
      onAnalyzeFirstStar={() => undefined}
    />,
  );

  expect(screen.getByText(/\u5f53\u524d\u8bbe\u5907\u672c\u5730/)).toBeInTheDocument();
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
      onLocaleChange={() => undefined}
      onSignInWithGitHub={() => undefined}
      onSyncStars={() => undefined}
      onSaveAiSettings={() => undefined}
      onTestChatConnection={() => undefined}
      onAnalyzeFirstStar={() => undefined}
    />,
  );

  expect(screen.getByText("\u5df2\u8fde\u63a5")).toBeInTheDocument();
  expect(screen.getByText("gpt-4o-mini")).toBeInTheDocument();
  expect(screen.getByText("text-embedding-3-small")).toBeInTheDocument();
});

test("renders locale switch in settings while keeping GitHub account controls out", () => {
  render(
    <SettingsPage
      settings={{
        ...configuredSettings,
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
      }}
      currentLocale="zh-CN"
      isSigningIn={false}
      isSyncing={false}
      isSavingAiSettings={false}
      isTestingChat={false}
      isAnalyzingFirstStar={false}
      onLocaleChange={vi.fn()}
      onSignInWithGitHub={vi.fn()}
      onSyncStars={vi.fn()}
      onSaveAiSettings={() => undefined}
      onTestChatConnection={() => undefined}
      onAnalyzeFirstStar={() => undefined}
    />,
  );

  expect(screen.getByRole("combobox", { name: /\u8bed\u8a00/ })).toBeInTheDocument();
  expect(screen.getByRole("option", { name: "\u4e2d\u6587" })).toBeInTheDocument();
  expect(screen.getByRole("option", { name: "EN" })).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: /\u8fde\u63a5 GitHub/ })).not.toBeInTheDocument();
  expect(screen.queryByRole("button", { name: /\u540c\u6b65 Star/ })).not.toBeInTheDocument();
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

  expect(screen.getByText(/\u5bf9\u8bdd\u670d\u52a1/)).toBeInTheDocument();
  expect(screen.getByLabelText(/\u5bf9\u8bdd\u6a21\u578b/)).toHaveValue("gpt-4o-mini");
  expect(screen.getByText(/\u5bf9\u8bdd API Key \u5df2\u914d\u7f6e/)).toBeInTheDocument();
  expect(screen.getByRole("button", { name: /\u4fdd\u5b58 AI \u8bbe\u7f6e/ })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: /\u6d4b\u8bd5\u5bf9\u8bdd\u8fde\u63a5/ })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: /\u5206\u6790\u7b2c\u4e00\u4e2a Star/ })).toBeInTheDocument();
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

  await user.click(screen.getByRole("button", { name: /\u4fdd\u5b58 AI \u8bbe\u7f6e/ }));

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
