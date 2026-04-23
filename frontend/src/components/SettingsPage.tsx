import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";

import type { AppLocale } from "../i18n/locale";
import { formatBytes, formatUnixTimestamp } from "../lib/formatters";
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
  onLocaleChange: (locale: AppLocale) => void | Promise<void>;
  onSignInWithGitHub: () => void;
  onSyncStars: () => void;
  onSaveAiSettings: (input: SaveSettingsInput) => void;
  onTestChatConnection: () => void;
  onAnalyzeFirstStar: () => void;
}

const fieldClassName = "rounded-md border bg-background px-3 py-2 text-sm";
const buttonClassName = "rounded-md border px-3 py-2 text-sm disabled:opacity-60";
const LOCAL_EMBEDDING_PROVIDER = "local-fastembed";
const LOCAL_EMBEDDING_PROVIDER_ALIAS = "local_fastembed";
const DEFAULT_LOCAL_EMBEDDING_MODEL = "intfloat/multilingual-e5-small";

function numberOrNull(value: string): number | null {
  const trimmed = value.trim();
  if (!trimmed) {
    return null;
  }

  const parsed = Number(trimmed);
  return Number.isFinite(parsed) ? parsed : null;
}

function providerLabel(provider: string, t: (key: string) => string) {
  if (isLocalEmbeddingProvider(provider)) {
    return t("settings.localEmbeddingProvider");
  }

  if (provider === "anthropic") {
    return t("settings.anthropic");
  }

  return t("settings.openAiCompatible");
}

function isLocalEmbeddingProvider(provider: string | null | undefined) {
  return provider === LOCAL_EMBEDDING_PROVIDER || provider === LOCAL_EMBEDDING_PROVIDER_ALIAS;
}

function initialEmbeddingProvider(settings: SettingsPayload) {
  return isLocalEmbeddingProvider(settings.embedding_provider)
    ? LOCAL_EMBEDDING_PROVIDER
    : settings.embedding_provider ?? LOCAL_EMBEDDING_PROVIDER;
}

function initialRemoteEmbeddingModel(settings: SettingsPayload) {
  return isLocalEmbeddingProvider(settings.embedding_provider) ? "" : settings.embedding_model ?? "";
}

function initialLocalEmbeddingModel(settings: SettingsPayload) {
  if (isLocalEmbeddingProvider(settings.embedding_provider) && settings.embedding_model) {
    return settings.embedding_model;
  }

  return DEFAULT_LOCAL_EMBEDDING_MODEL;
}

export function SettingsPage({
  settings,
  currentLocale,
  isSavingAiSettings,
  isTestingChat,
  isAnalyzingFirstStar,
  statusMessage,
  onLocaleChange,
  onSaveAiSettings,
  onTestChatConnection,
  onAnalyzeFirstStar,
}: SettingsPageProps) {
  const { t } = useTranslation();
  const [chatProvider, setChatProvider] = useState(settings.chat_provider ?? "openai-compatible");
  const [chatBaseUrl, setChatBaseUrl] = useState(settings.chat_base_url ?? "");
  const [chatApiKey, setChatApiKey] = useState("");
  const [chatModel, setChatModel] = useState(settings.chat_model ?? "");
  const [embeddingProvider, setEmbeddingProvider] = useState(initialEmbeddingProvider(settings));
  const [embeddingRemoteBaseUrl, setEmbeddingRemoteBaseUrl] = useState(
    settings.embedding_base_url ?? "",
  );
  const [embeddingRemoteApiKey, setEmbeddingRemoteApiKey] = useState("");
  const [embeddingRemoteModel, setEmbeddingRemoteModel] = useState(
    initialRemoteEmbeddingModel(settings),
  );
  const [embeddingLocalModel, setEmbeddingLocalModel] = useState(
    initialLocalEmbeddingModel(settings),
  );
  const [inputPrice, setInputPrice] = useState(settings.input_price_per_million?.toString() ?? "");
  const [outputPrice, setOutputPrice] = useState(settings.output_price_per_million?.toString() ?? "");

  useEffect(() => {
    setChatProvider(settings.chat_provider ?? "openai-compatible");
    setChatBaseUrl(settings.chat_base_url ?? "");
    setChatApiKey("");
    setChatModel(settings.chat_model ?? "");
    setEmbeddingProvider(initialEmbeddingProvider(settings));
    setEmbeddingRemoteBaseUrl(settings.embedding_base_url ?? "");
    setEmbeddingRemoteApiKey("");
    setEmbeddingRemoteModel(initialRemoteEmbeddingModel(settings));
    setEmbeddingLocalModel(initialLocalEmbeddingModel(settings));
    setInputPrice(settings.input_price_per_million?.toString() ?? "");
    setOutputPrice(settings.output_price_per_million?.toString() ?? "");
  }, [settings]);

  const chatProviderOptions = useMemo(
    () => Array.from(new Set(["openai-compatible", "anthropic", chatProvider].filter(Boolean))),
    [chatProvider],
  );
  const embeddingProviderOptions = useMemo(
    () =>
      Array.from(
        new Set([LOCAL_EMBEDDING_PROVIDER, "openai-compatible", embeddingProvider].filter(Boolean)),
      ),
    [embeddingProvider],
  );
  const embeddingIsLocal = isLocalEmbeddingProvider(embeddingProvider);
  const storageUsageItems = useMemo(
    () => [
      {
        label: t("settings.storageSQLite"),
        value: formatBytes(settings.storage_usage.sqlite_bytes, currentLocale),
      },
      {
        label: t("settings.storageVector"),
        value: formatBytes(settings.storage_usage.vector_bytes, currentLocale),
      },
      {
        label: t("settings.storageTotal"),
        value: formatBytes(settings.storage_usage.total_bytes, currentLocale),
      },
    ],
    [currentLocale, settings.storage_usage, t],
  );
  const storageUpdatedLabel = t("settings.storageUpdated", {
    date: formatUnixTimestamp(
      settings.storage_usage.calculated_at,
      currentLocale,
      String(settings.storage_usage.calculated_at),
    ),
  });

  function handleEmbeddingProviderChange(value: string) {
    setEmbeddingProvider(value);
    if (value === LOCAL_EMBEDDING_PROVIDER) {
      setEmbeddingLocalModel((current) => current.trim() || DEFAULT_LOCAL_EMBEDDING_MODEL);
    }
  }

  function handleSaveAiSettings() {
    const embeddingModelValue = embeddingIsLocal
      ? embeddingLocalModel.trim() || DEFAULT_LOCAL_EMBEDDING_MODEL
      : embeddingRemoteModel.trim();

    const input: SaveSettingsInput = {
      chat_provider: chatProvider,
      chat_base_url: chatBaseUrl.trim() || null,
      chat_model: chatModel.trim() || null,
      embedding_provider: embeddingProvider,
      embedding_base_url: embeddingIsLocal ? null : embeddingRemoteBaseUrl.trim() || null,
      embedding_model: embeddingModelValue,
      input_price_per_million: numberOrNull(inputPrice),
      output_price_per_million: numberOrNull(outputPrice),
    };

    if (chatApiKey.trim()) {
      input.chat_api_key = chatApiKey.trim();
    }
    if (!embeddingIsLocal && embeddingRemoteApiKey.trim()) {
      input.embedding_api_key = embeddingRemoteApiKey.trim();
    }

    onSaveAiSettings(input);
  }

  return (
    <section className="rounded-md border p-4">
      <h2 className="text-xl font-semibold">{t("settings.title")}</h2>
      <p className="mt-2 text-sm text-muted-foreground">{t("settings.localCredentialsNotice")}</p>

      <div className="mt-6 border-t pt-4">
        <label className="grid max-w-xs gap-1 text-sm">
          <span className="text-muted-foreground">{t("settings.language")}</span>
          <select
            aria-label={t("settings.language")}
            className={fieldClassName}
            onChange={(event) => {
              void onLocaleChange(event.target.value as AppLocale);
            }}
            value={currentLocale}
          >
            <option value="zh-CN">{"\u4e2d\u6587"}</option>
            <option value="en">EN</option>
          </select>
        </label>
      </div>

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
        <div className="space-y-3 border-t pt-4">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <h3 className="text-sm font-semibold">{t("settings.storageSection")}</h3>
            <p className="text-xs text-muted-foreground">{storageUpdatedLabel}</p>
          </div>

          <dl className="grid gap-3 md:grid-cols-3">
            {storageUsageItems.map((item) => (
              <div key={item.label} className="rounded-md border p-3">
                <dt className="text-sm text-muted-foreground">{item.label}</dt>
                <dd className="mt-1 text-lg font-semibold">{item.value}</dd>
              </div>
            ))}
          </dl>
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

            <label className="grid gap-1 text-sm">
              <span className="text-muted-foreground">{t("settings.embeddingProvider")}</span>
              <select
                className={fieldClassName}
                onChange={(event) => handleEmbeddingProviderChange(event.target.value)}
                value={embeddingProvider}
              >
                {embeddingProviderOptions.map((provider) => (
                  <option key={provider} value={provider}>
                    {providerLabel(provider, t)}
                  </option>
                ))}
              </select>
            </label>

            {embeddingIsLocal ? (
              <p className="text-xs text-muted-foreground">{t("settings.embeddingLocalNotice")}</p>
            ) : null}

            {!embeddingIsLocal ? (
              <label className="grid gap-1 text-sm">
                <span className="text-muted-foreground">{t("settings.embeddingBaseUrl")}</span>
                <input
                  className={fieldClassName}
                  onChange={(event) => setEmbeddingRemoteBaseUrl(event.target.value)}
                  type="url"
                  value={embeddingRemoteBaseUrl}
                />
              </label>
            ) : null}

            {!embeddingIsLocal ? (
              <label className="grid gap-1 text-sm">
                <span className="text-muted-foreground">{t("settings.embeddingApiKey")}</span>
                <input
                  className={fieldClassName}
                  onChange={(event) => setEmbeddingRemoteApiKey(event.target.value)}
                  type="password"
                  value={embeddingRemoteApiKey}
                />
                <span className="text-xs text-muted-foreground">
                  {settings.embedding_configured
                    ? t("settings.embeddingApiKeyConfigured")
                    : t("settings.embeddingApiKeyNotConfigured")}
                </span>
              </label>
            ) : null}

            <label className="grid gap-1 text-sm">
              <span className="text-muted-foreground">{t("settings.embeddingModelName")}</span>
              <input
                className={fieldClassName}
                onChange={(event) =>
                  embeddingIsLocal
                    ? setEmbeddingLocalModel(event.target.value)
                    : setEmbeddingRemoteModel(event.target.value)
                }
                type="text"
                value={embeddingIsLocal ? embeddingLocalModel : embeddingRemoteModel}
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
              {isSavingAiSettings ? t("settings.savingAiSettings") : t("settings.saveAiSettings")}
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

        {statusMessage ? <p className="text-sm text-muted-foreground">{statusMessage}</p> : null}
      </div>
    </section>
  );
}
