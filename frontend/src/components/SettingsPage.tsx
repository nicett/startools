import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";

import type { AppLocale } from "../i18n/locale";
import type { SaveSettingsInput, SettingsPayload } from "../types";

interface SettingsPageProps {
  settings: SettingsPayload;
  currentLocale: AppLocale;
  isSigningIn: boolean;
  isSyncing: boolean;
  isSavingAiSettings: boolean;
  isTestingChat: boolean;
  isAnalyzingFirstStar: boolean;
  statusMessage?: string | null;
  onLocaleChange: (locale: AppLocale) => void;
  onSignInWithGitHub: () => void;
  onSyncStars: () => void;
  onSaveAiSettings: (input: SaveSettingsInput) => void;
  onTestChatConnection: () => void;
  onAnalyzeFirstStar: () => void;
}

const fieldClassName = "rounded-md border bg-background px-3 py-2 text-sm";
const buttonClassName = "rounded-md border px-3 py-2 text-sm disabled:opacity-60";

function numberOrNull(value: string): number | null {
  const trimmed = value.trim();
  if (!trimmed) {
    return null;
  }

  const parsed = Number(trimmed);
  return Number.isFinite(parsed) ? parsed : null;
}

function providerLabel(
  provider: string,
  t: (key: string) => string,
) {
  if (provider === "anthropic") {
    return t("settings.anthropic");
  }

  return t("settings.openAiCompatible");
}

export function SettingsPage({
  settings,
  currentLocale,
  isSigningIn,
  isSyncing,
  isSavingAiSettings,
  isTestingChat,
  isAnalyzingFirstStar,
  statusMessage,
  onLocaleChange,
  onSignInWithGitHub,
  onSyncStars,
  onSaveAiSettings,
  onTestChatConnection,
  onAnalyzeFirstStar,
}: SettingsPageProps) {
  const { t } = useTranslation();
  const [chatProvider, setChatProvider] = useState(settings.chat_provider ?? "openai-compatible");
  const [chatBaseUrl, setChatBaseUrl] = useState(settings.chat_base_url ?? "");
  const [chatApiKey, setChatApiKey] = useState("");
  const [chatModel, setChatModel] = useState(settings.chat_model ?? "");
  const [embeddingProvider, setEmbeddingProvider] = useState(
    settings.embedding_provider ?? "openai-compatible",
  );
  const [embeddingBaseUrl, setEmbeddingBaseUrl] = useState(settings.embedding_base_url ?? "");
  const [embeddingApiKey, setEmbeddingApiKey] = useState("");
  const [embeddingModel, setEmbeddingModel] = useState(settings.embedding_model ?? "");
  const [inputPrice, setInputPrice] = useState(
    settings.input_price_per_million?.toString() ?? "",
  );
  const [outputPrice, setOutputPrice] = useState(
    settings.output_price_per_million?.toString() ?? "",
  );

  useEffect(() => {
    setChatProvider(settings.chat_provider ?? "openai-compatible");
    setChatBaseUrl(settings.chat_base_url ?? "");
    setChatApiKey("");
    setChatModel(settings.chat_model ?? "");
    setEmbeddingProvider(settings.embedding_provider ?? "openai-compatible");
    setEmbeddingBaseUrl(settings.embedding_base_url ?? "");
    setEmbeddingApiKey("");
    setEmbeddingModel(settings.embedding_model ?? "");
    setInputPrice(settings.input_price_per_million?.toString() ?? "");
    setOutputPrice(settings.output_price_per_million?.toString() ?? "");
  }, [settings]);

  const chatProviderOptions = useMemo(
    () => Array.from(new Set(["openai-compatible", "anthropic", chatProvider].filter(Boolean))),
    [chatProvider],
  );
  const embeddingProviderOptions = useMemo(
    () => Array.from(new Set(["openai-compatible", embeddingProvider].filter(Boolean))),
    [embeddingProvider],
  );

  function handleSaveAiSettings() {
    const input: SaveSettingsInput = {
      chat_provider: chatProvider,
      chat_base_url: chatBaseUrl.trim() || null,
      chat_model: chatModel.trim() || null,
      embedding_provider: embeddingProvider,
      embedding_base_url: embeddingBaseUrl.trim() || null,
      embedding_model: embeddingModel.trim() || null,
      input_price_per_million: numberOrNull(inputPrice),
      output_price_per_million: numberOrNull(outputPrice),
    };

    if (chatApiKey.trim()) {
      input.chat_api_key = chatApiKey.trim();
    }
    if (embeddingApiKey.trim()) {
      input.embedding_api_key = embeddingApiKey.trim();
    }

    onSaveAiSettings(input);
  }

  return (
    <section className="rounded-md border p-4">
      <h2 className="text-xl font-semibold">{t("settings.title")}</h2>
      <p className="mt-2 text-sm text-muted-foreground">{t("settings.localCredentialsNotice")}</p>
      <dl className="mt-4 grid gap-3 md:grid-cols-3">
        <div>
          <dt className="text-sm text-muted-foreground">{t("settings.github")}</dt>
          <dd>{settings.github_configured ? t("settings.configured") : t("settings.notConfigured")}</dd>
        </div>
        <div>
          <dt className="text-sm text-muted-foreground">{t("settings.chatModel")}</dt>
          <dd>{settings.chat_model ?? t("settings.notConfigured")}</dd>
        </div>
        <div>
          <dt className="text-sm text-muted-foreground">{t("settings.embeddingModel")}</dt>
          <dd>{settings.embedding_model ?? t("settings.notConfigured")}</dd>
        </div>
      </dl>

      <div className="mt-6 space-y-4">
        <div className="space-y-2">
          <p className="text-sm text-muted-foreground">{t("settings.language")}</p>
          <div className="grid grid-cols-2 gap-2">
            <button
              aria-pressed={currentLocale === "zh-CN"}
              className={buttonClassName}
              onClick={() => onLocaleChange("zh-CN")}
              type="button"
            >
              {t("locale.zhCn")}
            </button>
            <button
              aria-pressed={currentLocale === "en"}
              className={buttonClassName}
              onClick={() => onLocaleChange("en")}
              type="button"
            >
              {t("locale.en")}
            </button>
          </div>
        </div>

        <div className="grid gap-2">
          <button
            className={buttonClassName}
            onClick={onSignInWithGitHub}
            disabled={isSigningIn}
            type="button"
          >
            {isSigningIn
              ? t("settings.waitingForBrowser")
              : settings.github_configured
                ? t("settings.reconnectGitHub")
                : t("settings.connectGitHub")}
          </button>
          <button
            className={buttonClassName}
            onClick={onSyncStars}
            disabled={isSyncing}
            type="button"
          >
            {isSyncing ? t("settings.syncing") : t("settings.syncStars")}
          </button>
        </div>

        <div className="space-y-3 border-t pt-4">
          <h3 className="text-sm font-semibold">{t("settings.aiSection")}</h3>

          <label className="grid gap-1 text-sm">
            <span className="text-muted-foreground">{t("settings.chatProvider")}</span>
            <select
              className={fieldClassName}
              onChange={(event) => setChatProvider(event.target.value)}
              value={chatProvider}
            >
              {chatProviderOptions.map((provider) => (
                <option key={provider} value={provider}>
                  {providerLabel(provider, t)}
                </option>
              ))}
            </select>
          </label>

          <label className="grid gap-1 text-sm">
            <span className="text-muted-foreground">{t("settings.chatBaseUrl")}</span>
            <input
              className={fieldClassName}
              onChange={(event) => setChatBaseUrl(event.target.value)}
              type="url"
              value={chatBaseUrl}
            />
          </label>

          <label className="grid gap-1 text-sm">
            <span className="text-muted-foreground">{t("settings.chatApiKey")}</span>
            <input
              className={fieldClassName}
              onChange={(event) => setChatApiKey(event.target.value)}
              type="password"
              value={chatApiKey}
            />
            <span className="text-xs text-muted-foreground">
              {settings.chat_configured
                ? t("settings.chatApiKeyConfigured")
                : t("settings.chatApiKeyNotConfigured")}
            </span>
          </label>

          <label className="grid gap-1 text-sm">
            <span className="text-muted-foreground">{t("settings.chatModelName")}</span>
            <input
              className={fieldClassName}
              onChange={(event) => setChatModel(event.target.value)}
              type="text"
              value={chatModel}
            />
          </label>

          <div className="grid gap-2 sm:grid-cols-2">
            <label className="grid gap-1 text-sm">
              <span className="text-muted-foreground">{t("settings.inputPrice")}</span>
              <input
                className={fieldClassName}
                inputMode="decimal"
                onChange={(event) => setInputPrice(event.target.value)}
                type="text"
                value={inputPrice}
              />
            </label>

            <label className="grid gap-1 text-sm">
              <span className="text-muted-foreground">{t("settings.outputPrice")}</span>
              <input
                className={fieldClassName}
                inputMode="decimal"
                onChange={(event) => setOutputPrice(event.target.value)}
                type="text"
                value={outputPrice}
              />
            </label>
          </div>

          <div className="space-y-3 border-t pt-4">
            <h3 className="text-sm font-semibold">{t("settings.embeddingSection")}</h3>
            <p className="text-xs text-muted-foreground">{t("settings.embeddingDeferredNotice")}</p>

            <label className="grid gap-1 text-sm">
              <span className="text-muted-foreground">{t("settings.embeddingProvider")}</span>
              <select
                className={fieldClassName}
                onChange={(event) => setEmbeddingProvider(event.target.value)}
                value={embeddingProvider}
              >
                {embeddingProviderOptions.map((provider) => (
                  <option key={provider} value={provider}>
                    {providerLabel(provider, t)}
                  </option>
                ))}
              </select>
            </label>

            <label className="grid gap-1 text-sm">
              <span className="text-muted-foreground">{t("settings.embeddingBaseUrl")}</span>
              <input
                className={fieldClassName}
                onChange={(event) => setEmbeddingBaseUrl(event.target.value)}
                type="url"
                value={embeddingBaseUrl}
              />
            </label>

            <label className="grid gap-1 text-sm">
              <span className="text-muted-foreground">{t("settings.embeddingApiKey")}</span>
              <input
                className={fieldClassName}
                onChange={(event) => setEmbeddingApiKey(event.target.value)}
                type="password"
                value={embeddingApiKey}
              />
              <span className="text-xs text-muted-foreground">
                {settings.embedding_configured
                  ? t("settings.embeddingApiKeyConfigured")
                  : t("settings.embeddingApiKeyNotConfigured")}
              </span>
            </label>

            <label className="grid gap-1 text-sm">
              <span className="text-muted-foreground">{t("settings.embeddingModelName")}</span>
              <input
                className={fieldClassName}
                onChange={(event) => setEmbeddingModel(event.target.value)}
                type="text"
                value={embeddingModel}
              />
            </label>
          </div>

          <div className="grid gap-2">
            <button
              className={buttonClassName}
              disabled={isSavingAiSettings}
              onClick={handleSaveAiSettings}
              type="button"
            >
              {isSavingAiSettings
                ? t("settings.savingAiSettings")
                : t("settings.saveAiSettings")}
            </button>
            <button
              className={buttonClassName}
              disabled={isTestingChat || !settings.chat_configured}
              onClick={onTestChatConnection}
              type="button"
            >
              {isTestingChat
                ? t("settings.testingChatConnection")
                : t("settings.testChatConnection")}
            </button>
            <button
              className={buttonClassName}
              disabled={isAnalyzingFirstStar || !settings.chat_configured}
              onClick={onAnalyzeFirstStar}
              type="button"
            >
              {isAnalyzingFirstStar
                ? t("settings.analyzingFirstStar")
                : t("settings.analyzeFirstStar")}
            </button>
          </div>
        </div>

        {statusMessage ? (
          <p className="text-sm text-muted-foreground">{statusMessage}</p>
        ) : null}
      </div>
    </section>
  );
}
