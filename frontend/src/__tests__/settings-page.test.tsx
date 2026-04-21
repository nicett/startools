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
  locale: "en" | "zh-CN" = "en",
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
  await i18n.changeLanguage("en");
});

afterEach(() => {
  cleanup();
});

test("shows the local semantic search notice and hides remote embedding credentials in local mode", () => {
  renderSettings({
    embedding_provider: null,
    embedding_model: null,
    embedding_configured: false,
    embedding_base_url: null,
  });

  expect(screen.getByText(/first use downloads the model and caches it locally/i)).toBeInTheDocument();
  expect(screen.getByText(/no cloud embedding API, base URL, or embedding API key is required/i)).toBeInTheDocument();
  expect(screen.getByRole("combobox", { name: /Embedding model/i })).toHaveValue(
    "intfloat/multilingual-e5-small",
  );
  expect(screen.queryByRole("textbox", { name: /Embedding base URL/i })).not.toBeInTheDocument();
  expect(screen.queryByLabelText(/Embedding API key/i)).not.toBeInTheDocument();
});

test("switching from remote to local saves a supported local preset instead of the remote model", async () => {
  const onSaveAiSettings = vi.fn();
  const user = userEvent.setup();

  renderSettings({}, "en", onSaveAiSettings);

  await user.selectOptions(screen.getByRole("combobox", { name: /Embedding provider/i }), "local-fastembed");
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

test("switching back to OpenAI-compatible restores the in-session remote embedding fields", async () => {
  const user = userEvent.setup();

  renderSettings();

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

