import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";

import type { AppLocale } from "../i18n/locale";
import { formatBytes, formatUnixTimestamp } from "../lib/formatters";
import type {
  LocalEmbeddingModelInstallProgressPayload,
  LocalEmbeddingModelsPayload,
  SaveSettingsInput,
  SettingsPayload,
} from "../types";

interface SettingsPageProps {
  settings: SettingsPayload;
  currentLocale: AppLocale;
  isSigningIn: boolean;
  isSyncing: boolean;
  isSavingAiSettings: boolean;
  isTestingChat: boolean;
  isPurgingCurrentAccount?: boolean;
  statusMessage?: string | null;
  purgeStatusMessage?: string | null;
  localEmbeddingModels?: LocalEmbeddingModelsPayload | null;
  isInstallingLocalEmbeddingModel?: boolean;
  installingLocalEmbeddingModelId?: string | null;
  deletingLocalEmbeddingModelId?: string | null;
  localEmbeddingInstallProgress?: LocalEmbeddingModelInstallProgressPayload | null;
  localEmbeddingInstallSpeedBytesPerSecond?: number | null;
  onLocaleChange: (locale: AppLocale) => void | Promise<void>;
  onSignInWithGitHub: () => void;
  onSyncStars: () => void;
  onSaveAiSettings: (input: SaveSettingsInput) => void;
  onSignOutCurrentAccount: () => void;
  onPurgeCurrentAccountAndSignOut: () => void;
  onInstallLocalEmbeddingModel?: (modelId: string) => void | Promise<void>;
  onDeleteLocalEmbeddingModel?: (modelId: string) => void | Promise<void>;
  onOpenActivityCenter?: () => void;
  onTestChatConnection: () => void;
}

const fieldClassName = "rounded-md border bg-background px-3 py-2 text-sm";
const buttonClassName = "rounded-md border px-3 py-2 text-sm disabled:opacity-60";
const maskedSecretValue = "********";
const LOCAL_EMBEDDING_PROVIDER = "local-fastembed";
const LOCAL_EMBEDDING_PROVIDER_ALIAS = "local_fastembed";
const DEFAULT_LOCAL_EMBEDDING_MODEL = "intfloat/multilingual-e5-small";

function numberPatchValue(value: string): number | null | undefined {
  const trimmed = value.trim();
  if (!trimmed) {
    return null;
  }

  const parsed = Number(trimmed);
  return Number.isFinite(parsed) && parsed >= 0 ? parsed : undefined;
}

function isValidPrice(value: string) {
  const trimmed = value.trim();
  if (!trimmed) {
    return true;
  }
  const parsed = Number(trimmed);
  return Number.isFinite(parsed) && parsed >= 0;
}

function providerLabel(provider: string, t: (key: string) => string) {
  if (isLocalEmbeddingProvider(provider)) {
    return t("settings.localEmbeddingProvider");
  }

  if (provider === "anthropic") {
    return t("settings.anthropic");
  }

  if (provider === "ollama") {
    return t("settings.ollama");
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
  isPurgingCurrentAccount = false,
  statusMessage,
  purgeStatusMessage,
  localEmbeddingModels,
  isInstallingLocalEmbeddingModel = false,
  installingLocalEmbeddingModelId = null,
  deletingLocalEmbeddingModelId = null,
  localEmbeddingInstallProgress = null,
  localEmbeddingInstallSpeedBytesPerSecond = null,
  onLocaleChange,
  onSaveAiSettings,
  onSignOutCurrentAccount,
  onPurgeCurrentAccountAndSignOut,
  onInstallLocalEmbeddingModel,
  onDeleteLocalEmbeddingModel,
  onOpenActivityCenter,
  onTestChatConnection,
}: SettingsPageProps) {
  const { t } = useTranslation();
  const [chatProvider, setChatProvider] = useState(settings.chat_provider ?? "openai-compatible");
  const [isChatProviderDirty, setIsChatProviderDirty] = useState(false);
  const [chatBaseUrl, setChatBaseUrl] = useState(settings.chat_base_url ?? "");
  const [isChatBaseUrlDirty, setIsChatBaseUrlDirty] = useState(false);
  const [chatApiKey, setChatApiKey] = useState("");
  const [isChatApiKeyDirty, setIsChatApiKeyDirty] = useState(false);
  const [chatModel, setChatModel] = useState(settings.chat_model ?? "");
  const [isChatModelDirty, setIsChatModelDirty] = useState(false);
  const [embeddingProvider, setEmbeddingProvider] = useState(initialEmbeddingProvider(settings));
  const [isEmbeddingProviderDirty, setIsEmbeddingProviderDirty] = useState(false);
  const [embeddingRemoteBaseUrl, setEmbeddingRemoteBaseUrl] = useState(
    settings.embedding_base_url ?? "",
  );
  const [isEmbeddingRemoteBaseUrlDirty, setIsEmbeddingRemoteBaseUrlDirty] = useState(false);
  const [embeddingRemoteApiKey, setEmbeddingRemoteApiKey] = useState("");
  const [isEmbeddingRemoteApiKeyDirty, setIsEmbeddingRemoteApiKeyDirty] = useState(false);
  const [embeddingRemoteModel, setEmbeddingRemoteModel] = useState(
    initialRemoteEmbeddingModel(settings),
  );
  const [isEmbeddingRemoteModelDirty, setIsEmbeddingRemoteModelDirty] = useState(false);
  const [embeddingLocalModel, setEmbeddingLocalModel] = useState(
    initialLocalEmbeddingModel(settings),
  );
  const [isEmbeddingLocalModelDirty, setIsEmbeddingLocalModelDirty] = useState(false);
  const [inputPrice, setInputPrice] = useState(settings.input_price_per_million?.toString() ?? "");
  const [outputPrice, setOutputPrice] = useState(settings.output_price_per_million?.toString() ?? "");
  const [isInputPriceDirty, setIsInputPriceDirty] = useState(false);
  const [isOutputPriceDirty, setIsOutputPriceDirty] = useState(false);
  const [isPurgeConfirmationOpen, setIsPurgeConfirmationOpen] = useState(false);
  const [purgeInput, setPurgeInput] = useState("");
  const [purgeConfirmationError, setPurgeConfirmationError] = useState<string | null>(null);

  useEffect(() => {
    if (!isChatProviderDirty) {
      setChatProvider(settings.chat_provider ?? "openai-compatible");
    }
    if (!isChatBaseUrlDirty) {
      setChatBaseUrl(settings.chat_base_url ?? "");
    }
    if (!isChatApiKeyDirty) {
      setChatApiKey("");
    }
    if (!isChatModelDirty) {
      setChatModel(settings.chat_model ?? "");
    }
    if (!isEmbeddingProviderDirty) {
      setEmbeddingProvider(initialEmbeddingProvider(settings));
    }
    if (!isEmbeddingRemoteBaseUrlDirty) {
      setEmbeddingRemoteBaseUrl(settings.embedding_base_url ?? "");
    }
    if (!isEmbeddingRemoteApiKeyDirty) {
      setEmbeddingRemoteApiKey("");
    }
    if (!isEmbeddingRemoteModelDirty) {
      setEmbeddingRemoteModel(initialRemoteEmbeddingModel(settings));
    }
    if (!isEmbeddingLocalModelDirty) {
      setEmbeddingLocalModel(initialLocalEmbeddingModel(settings));
    }
    if (!isInputPriceDirty) {
      setInputPrice(settings.input_price_per_million?.toString() ?? "");
    }
    if (!isOutputPriceDirty) {
      setOutputPrice(settings.output_price_per_million?.toString() ?? "");
    }
  }, [
    isChatApiKeyDirty,
    isChatBaseUrlDirty,
    isChatModelDirty,
    isChatProviderDirty,
    isEmbeddingLocalModelDirty,
    isEmbeddingProviderDirty,
    isEmbeddingRemoteApiKeyDirty,
    isEmbeddingRemoteBaseUrlDirty,
    isEmbeddingRemoteModelDirty,
    isInputPriceDirty,
    isOutputPriceDirty,
    settings,
  ]);

  const chatProviderOptions = useMemo(
    () =>
      Array.from(
        new Set(["openai-compatible", "ollama", "anthropic", chatProvider].filter(Boolean)),
      ),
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
  const localModelOptions = localEmbeddingModels?.models ?? [];
  const resolvedLocalEmbeddingModel = useMemo(() => {
    if (!embeddingIsLocal) {
      return "";
    }

    const configuredModelIds = new Set(localModelOptions.map((model) => model.id));
    const localStateModel = embeddingLocalModel.trim();
    if (localStateModel && (!configuredModelIds.size || configuredModelIds.has(localStateModel))) {
      return localStateModel;
    }

    const installedSelectedModel = localEmbeddingModels?.selected_model?.trim();
    if (installedSelectedModel && configuredModelIds.has(installedSelectedModel)) {
      return installedSelectedModel;
    }

    const firstConfiguredModel = localModelOptions[0]?.id;
    if (firstConfiguredModel) {
      return firstConfiguredModel;
    }

    return DEFAULT_LOCAL_EMBEDDING_MODEL;
  }, [
    embeddingIsLocal,
    embeddingLocalModel,
    localEmbeddingModels?.selected_model,
    localModelOptions,
  ]);
  const selectedLocalEmbeddingModel = localModelOptions.find(
    (model) => model.id === resolvedLocalEmbeddingModel,
  );
  const selectedLocalEmbeddingModelIsInstalling =
    Boolean(selectedLocalEmbeddingModel) &&
    selectedLocalEmbeddingModel?.id === installingLocalEmbeddingModelId;
  const selectedLocalEmbeddingModelIsDeleting =
    Boolean(selectedLocalEmbeddingModel) &&
    selectedLocalEmbeddingModel?.id === deletingLocalEmbeddingModelId;
  const localEmbeddingModelActionInProgress =
    isInstallingLocalEmbeddingModel || Boolean(deletingLocalEmbeddingModelId);
  const selectedLocalEmbeddingDownloadedBytes =
    selectedLocalEmbeddingModelIsInstalling &&
    localEmbeddingInstallProgress?.model_id === selectedLocalEmbeddingModel?.id
      ? localEmbeddingInstallProgress.downloaded_bytes
      : selectedLocalEmbeddingModel?.downloaded_bytes;
  const selectedLocalEmbeddingTotalBytes =
    selectedLocalEmbeddingModelIsInstalling &&
    localEmbeddingInstallProgress?.model_id === selectedLocalEmbeddingModel?.id
      ? localEmbeddingInstallProgress.total_bytes
      : selectedLocalEmbeddingModel?.total_bytes;
  const selectedLocalEmbeddingProgressPercent =
    selectedLocalEmbeddingTotalBytes && selectedLocalEmbeddingTotalBytes > 0
      ? Math.min(
          100,
          Math.floor(
            ((selectedLocalEmbeddingDownloadedBytes ?? 0) / selectedLocalEmbeddingTotalBytes) * 100,
          ),
        )
      : null;
  const localEmbeddingSelectionRequiresInstall =
    embeddingIsLocal && Boolean(selectedLocalEmbeddingModel) && !selectedLocalEmbeddingModel?.installed;
  const desiredIndex = settings.embedding_search.desired_index;
  const selectedIndexBuilding =
    desiredIndex.status === "pending" ||
    desiredIndex.status === "running" ||
    desiredIndex.status === "rebuilding";
  const selectedIndexReady = desiredIndex.status === "completed" || desiredIndex.status === "ready";
  const selectedIndexFailed = desiredIndex.status === "failed";
  const selectedIndexMissing = desiredIndex.status === "missing";
  const switchedEmbeddingProviderToLocal =
    embeddingIsLocal && !isLocalEmbeddingProvider(settings.embedding_provider);
  const desiredSearchModel =
    settings.embedding_search.desired_model ?? settings.embedding_model ?? t("settings.notConfigured");
  const actualSearchModel =
    settings.embedding_search.search_model ??
    settings.embedding_search.active_model ??
    settings.active_embedding_model ??
    t("settings.notConfigured");
  const inputPriceError =
    isInputPriceDirty && !isValidPrice(inputPrice) ? t("settings.priceValidationError") : null;
  const outputPriceError =
    isOutputPriceDirty && !isValidPrice(outputPrice) ? t("settings.priceValidationError") : null;
  const canSaveAiSettings =
    !isSavingAiSettings &&
    !inputPriceError &&
    !outputPriceError &&
    (!embeddingIsLocal || !localEmbeddingSelectionRequiresInstall);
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
  const purgeConfirmationText = t("settings.purgeConfirmWord");
  const purgeEnabled = settings.github_configured && purgeInput.trim() === purgeConfirmationText;

  function handleEmbeddingProviderChange(value: string) {
    setIsEmbeddingProviderDirty(true);
    setEmbeddingProvider(value);
    if (value === LOCAL_EMBEDDING_PROVIDER) {
      setIsEmbeddingLocalModelDirty(true);
      setEmbeddingLocalModel((current) => current.trim() || DEFAULT_LOCAL_EMBEDDING_MODEL);
    }
  }

  function handleSelectLocalEmbeddingModel(modelId: string) {
    setIsEmbeddingLocalModelDirty(true);
    setEmbeddingLocalModel(modelId);
  }

  function handleSaveAiSettings() {
    if (
      inputPriceError ||
      outputPriceError ||
      (embeddingIsLocal && localEmbeddingSelectionRequiresInstall)
    ) {
      return;
    }

    const embeddingModelValue = embeddingIsLocal
      ? resolvedLocalEmbeddingModel
      : embeddingRemoteModel.trim();

    const input: SaveSettingsInput = {
      chat_provider: chatProvider,
      chat_model: chatModel.trim() || null,
      embedding_provider: embeddingProvider,
      embedding_model: embeddingModelValue,
    };

    if (isChatBaseUrlDirty) {
      input.chat_base_url = chatBaseUrl.trim() || null;
    }
    if (isChatApiKeyDirty) {
      input.chat_api_key = chatApiKey.trim() || null;
    }
    if (switchedEmbeddingProviderToLocal) {
      input.embedding_base_url = null;
    } else if (isEmbeddingRemoteBaseUrlDirty) {
      input.embedding_base_url = embeddingRemoteBaseUrl.trim() || null;
    }
    if (!embeddingIsLocal && isEmbeddingRemoteApiKeyDirty) {
      input.embedding_api_key = embeddingRemoteApiKey.trim() || null;
    }
    if (isInputPriceDirty) {
      const inputPriceValue = numberPatchValue(inputPrice);
      if (inputPriceValue !== undefined) {
        input.input_price_per_million = inputPriceValue;
      }
    }
    if (isOutputPriceDirty) {
      const outputPriceValue = numberPatchValue(outputPrice);
      if (outputPriceValue !== undefined) {
        input.output_price_per_million = outputPriceValue;
      }
    }

    onSaveAiSettings(input);
  }

  function handlePurgeClick() {
    if (isPurgingCurrentAccount) {
      return;
    }

    if (!purgeEnabled) {
      setPurgeConfirmationError(t("settings.purgeConfirmMismatch"));
      return;
    }

    setPurgeConfirmationError(null);
    onPurgeCurrentAccountAndSignOut();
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

      <dl className="mt-4 grid gap-3 md:grid-cols-4">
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
        <div>
          <dt className="text-sm text-muted-foreground">{t("settings.activeEmbeddingModel")}</dt>
          <dd>{settings.active_embedding_model ?? t("settings.notConfigured")}</dd>
        </div>
      </dl>

      <div className="mt-6 space-y-4">
        <div className="space-y-3 border-t pt-4">
          <h3 className="text-sm font-semibold">{t("settings.aiSection")}</h3>

          <label className="grid gap-1 text-sm">
            <span className="text-muted-foreground">{t("settings.chatProvider")}</span>
            <select
              className={fieldClassName}
              onChange={(event) => {
                setIsChatProviderDirty(true);
                setChatProvider(event.target.value);
              }}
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
              onChange={(event) => {
                setIsChatBaseUrlDirty(true);
                setChatBaseUrl(event.target.value);
              }}
              type="url"
              value={chatBaseUrl}
            />
          </label>

          <div className="grid gap-1 text-sm">
            <label className="text-muted-foreground" htmlFor="chat-api-key-input">
              {t("settings.chatApiKey")}
            </label>
            <div className="flex gap-2">
              <input
                className={`${fieldClassName} min-w-0 flex-1`}
                id="chat-api-key-input"
                onChange={(event) => {
                  setIsChatApiKeyDirty(true);
                  setChatApiKey(event.target.value);
                }}
                placeholder={settings.chat_api_key_set ? maskedSecretValue : undefined}
                type="password"
                value={chatApiKey}
              />
            </div>
            <span className="text-xs text-muted-foreground">
              {settings.chat_api_key_set
                ? t("settings.chatApiKeyConfigured")
                : t("settings.chatApiKeyNotConfigured")}
            </span>
          </div>

          <label className="grid gap-1 text-sm">
            <span className="text-muted-foreground">{t("settings.chatModelName")}</span>
            <input
              className={fieldClassName}
              onChange={(event) => {
                setIsChatModelDirty(true);
                setChatModel(event.target.value);
              }}
              type="text"
              value={chatModel}
            />
          </label>

          <div className="grid gap-2 sm:grid-cols-2">
            <label className="grid gap-1 text-sm">
              <span className="text-muted-foreground">{t("settings.inputPrice")}</span>
              <input
                aria-describedby={inputPriceError ? "input-price-error" : undefined}
                aria-invalid={Boolean(inputPriceError)}
                className={fieldClassName}
                inputMode="decimal"
                onChange={(event) => {
                  setIsInputPriceDirty(true);
                  setInputPrice(event.target.value);
                }}
                type="text"
                value={inputPrice}
              />
              {inputPriceError ? (
                <span className="text-xs text-destructive" id="input-price-error" role="alert">
                  {inputPriceError}
                </span>
              ) : null}
            </label>

            <label className="grid gap-1 text-sm">
              <span className="text-muted-foreground">{t("settings.outputPrice")}</span>
              <input
                aria-describedby={outputPriceError ? "output-price-error" : undefined}
                aria-invalid={Boolean(outputPriceError)}
                className={fieldClassName}
                inputMode="decimal"
                onChange={(event) => {
                  setIsOutputPriceDirty(true);
                  setOutputPrice(event.target.value);
                }}
                type="text"
                value={outputPrice}
              />
              {outputPriceError ? (
                <span className="text-xs text-destructive" id="output-price-error" role="alert">
                  {outputPriceError}
                </span>
              ) : null}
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
              <div className="grid gap-3">
                <p className="text-xs text-muted-foreground">{t("settings.embeddingLocalNotice")}</p>
                {localEmbeddingModels ? (
                  <div className="grid gap-3">
                    <p className="text-xs text-muted-foreground">
                      {t("settings.localEmbeddingCacheLocation")}: {localEmbeddingModels.cache_dir}
                    </p>
                    <label className="grid gap-1 text-sm">
                      <span className="text-muted-foreground">
                        {t("settings.localEmbeddingModel")}
                      </span>
                      <select
                        className={fieldClassName}
                        onChange={(event) => handleSelectLocalEmbeddingModel(event.target.value)}
                        value={resolvedLocalEmbeddingModel}
                      >
                        {localModelOptions.map((model) => (
                          <option key={model.id} value={model.id}>
                            {t("settings.localEmbeddingOptionLabel", {
                              label: model.label,
                              status: model.installed
                                ? t("settings.localEmbeddingInstalled")
                                : t("settings.localEmbeddingNotInstalled"),
                            })}
                          </option>
                        ))}
                      </select>
                    </label>

                    {selectedLocalEmbeddingModel ? (
                      <div className="rounded-md border p-3 text-sm">
                        <div className="flex flex-wrap items-center gap-2">
                          <span className="font-medium">{selectedLocalEmbeddingModel.label}</span>
                          {selectedLocalEmbeddingModel.recommended ? (
                            <span className="rounded-md border px-2 py-0.5 text-xs text-muted-foreground">
                              {t("settings.localEmbeddingRecommended")}
                            </span>
                          ) : null}
                          <span className="rounded-md border px-2 py-0.5 text-xs text-muted-foreground">
                            {selectedLocalEmbeddingModel.installed
                              ? t("settings.localEmbeddingInstalled")
                              : t("settings.localEmbeddingNotInstalled")}
                          </span>
                        </div>
                        <p className="mt-1 break-all text-xs text-muted-foreground">
                          {selectedLocalEmbeddingModel.id}
                        </p>
                        <p className="mt-1 text-xs text-muted-foreground">
                          {t("settings.localEmbeddingDownloadedBytes", {
                            size: formatBytes(
                              selectedLocalEmbeddingDownloadedBytes ?? 0,
                              currentLocale,
                            ),
                            total:
                              selectedLocalEmbeddingTotalBytes && selectedLocalEmbeddingTotalBytes > 0
                                ? formatBytes(selectedLocalEmbeddingTotalBytes, currentLocale)
                                : t("settings.localEmbeddingTotalUnknown"),
                            percent:
                              selectedLocalEmbeddingProgressPercent === null
                                ? t("settings.localEmbeddingPercentUnknown")
                                : selectedLocalEmbeddingProgressPercent.toString(),
                          })}
                        </p>
                        {selectedLocalEmbeddingModelIsInstalling ? (
                          <p className="mt-1 text-xs text-muted-foreground">
                            {t("settings.localEmbeddingDownloadSpeed", {
                              speed:
                                localEmbeddingInstallSpeedBytesPerSecond === null
                                  ? t("settings.localEmbeddingSpeedPending")
                                  : formatBytes(
                                      Math.round(localEmbeddingInstallSpeedBytesPerSecond),
                                      currentLocale,
                                    ),
                            })}
                          </p>
                        ) : null}
                        {localEmbeddingSelectionRequiresInstall ? (
                          <p className="mt-2 text-xs text-destructive">
                            {t("settings.localEmbeddingInstallRequired")}
                          </p>
                        ) : null}
                      </div>
                    ) : null}

                    <div className="flex flex-wrap items-center gap-2">
                      <button
                        className={buttonClassName}
                        disabled={
                          localEmbeddingModelActionInProgress ||
                          !selectedLocalEmbeddingModel ||
                          selectedLocalEmbeddingModel.installed
                        }
                        onClick={() =>
                          selectedLocalEmbeddingModel
                            ? void onInstallLocalEmbeddingModel?.(selectedLocalEmbeddingModel.id)
                            : undefined
                        }
                        type="button"
                      >
                        {isInstallingLocalEmbeddingModel
                          ? selectedLocalEmbeddingModelIsInstalling
                            ? t("settings.installingLocalEmbeddingModel")
                            : t("settings.installLocalEmbeddingModel")
                          : t("settings.installLocalEmbeddingModel")}
                      </button>
                      <button
                        className={buttonClassName}
                        disabled={
                          localEmbeddingModelActionInProgress ||
                          !selectedLocalEmbeddingModel ||
                          !selectedLocalEmbeddingModel.installed
                        }
                        onClick={() =>
                          selectedLocalEmbeddingModel
                            ? void onDeleteLocalEmbeddingModel?.(selectedLocalEmbeddingModel.id)
                            : undefined
                        }
                        type="button"
                      >
                        {selectedLocalEmbeddingModelIsDeleting
                          ? t("settings.deletingLocalEmbeddingModel")
                          : t("settings.deleteLocalEmbeddingModel")}
                      </button>
                    </div>
                  </div>
                ) : null}
              </div>
            ) : null}

            {!embeddingIsLocal ? (
              <label className="grid gap-1 text-sm">
                <span className="text-muted-foreground">{t("settings.embeddingBaseUrl")}</span>
                <input
                  className={fieldClassName}
                  onChange={(event) => {
                    setIsEmbeddingRemoteBaseUrlDirty(true);
                    setEmbeddingRemoteBaseUrl(event.target.value);
                  }}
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
                  onChange={(event) => {
                    setIsEmbeddingRemoteApiKeyDirty(true);
                    setEmbeddingRemoteApiKey(event.target.value);
                  }}
                  type="password"
                  value={embeddingRemoteApiKey}
                />
                <span className="text-xs text-muted-foreground">
                  {settings.embedding_api_key_set
                    ? t("settings.embeddingApiKeyConfigured")
                    : t("settings.embeddingApiKeyNotConfigured")}
                </span>
              </label>
            ) : null}

            {!embeddingIsLocal ? (
              <label className="grid gap-1 text-sm">
                <span className="text-muted-foreground">{t("settings.embeddingModelName")}</span>
                <input
                  className={fieldClassName}
                  onChange={(event) => {
                    setIsEmbeddingRemoteModelDirty(true);
                    setEmbeddingRemoteModel(event.target.value);
                  }}
                  type="text"
                  value={embeddingRemoteModel}
                />
              </label>
            ) : null}
          </div>

          <section className="grid gap-3 rounded-md border bg-muted/30 p-3">
            <h4 className="text-sm font-semibold">{t("settings.embeddingIndexStatusTitle")}</h4>
            <dl className="grid gap-3 sm:grid-cols-3">
              <div>
                <dt className="text-xs text-muted-foreground">
                  {t("settings.selectedEmbeddingModel")}
                </dt>
                <dd className="mt-1 break-all text-sm font-medium">{desiredSearchModel}</dd>
              </div>
              <div>
                <dt className="text-xs text-muted-foreground">{t("settings.actualSearchModel")}</dt>
                <dd className="mt-1 break-all text-sm font-medium">{actualSearchModel}</dd>
              </div>
              <div>
                <dt className="text-xs text-muted-foreground">{t("settings.selectedModelIndex")}</dt>
                <dd className="mt-1 break-all text-sm font-medium">
                  {desiredIndex.status}
                  {desiredIndex.total_repositories > 0
                    ? ` ${desiredIndex.indexed_repositories} / ${desiredIndex.total_repositories}`
                    : ""}
                </dd>
              </div>
            </dl>
            <p className="text-sm text-muted-foreground">
              {t("settings.currentSearchIndex", {
                model: actualSearchModel,
              })}
            </p>
            {selectedIndexBuilding ? (
              <p className="text-sm text-muted-foreground">
                {t("settings.selectedIndexBuilding", {
                  indexed: desiredIndex.indexed_repositories,
                  total: desiredIndex.total_repositories,
                })}
              </p>
            ) : null}
            {selectedIndexReady ? (
              <p className="text-sm text-muted-foreground">
                {t("settings.selectedIndexReady", {
                  indexed: desiredIndex.indexed_repositories,
                  total: desiredIndex.total_repositories,
                })}
              </p>
            ) : null}
            {selectedIndexFailed ? (
              <p className="rounded-md border border-destructive/40 px-3 py-2 text-sm text-destructive">
                {t("settings.vectorIndexFailed", {
                  error: desiredIndex.last_error ?? "",
                })}
              </p>
            ) : null}
            {selectedIndexMissing ? (
              <p className="text-sm text-muted-foreground">
                {t("settings.selectedIndexMissing")}
              </p>
            ) : null}
            {onOpenActivityCenter &&
            (selectedIndexBuilding || selectedIndexMissing || selectedIndexFailed) ? (
              <button className={buttonClassName} onClick={onOpenActivityCenter} type="button">
                {t("settings.openActivityCenter")}
              </button>
            ) : null}
            <button
              className={buttonClassName}
              disabled={!canSaveAiSettings}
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
          </section>
        </div>

        {statusMessage ? <p className="text-sm text-muted-foreground">{statusMessage}</p> : null}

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
          <div className="flex flex-wrap items-center justify-between gap-2">
            <h3 className="text-sm font-semibold">{t("settings.accountStorageSection")}</h3>
            <button
              className={buttonClassName}
              disabled={!settings.github_configured}
              onClick={onSignOutCurrentAccount}
              type="button"
            >
              {t("settings.signOut")}
            </button>
          </div>

          <p className="text-sm text-muted-foreground">{t("settings.accountStorageNotice")}</p>
          {isPurgeConfirmationOpen ? (
            <div className="space-y-3">
              <p className="text-sm text-destructive">{t("settings.purgeWarning")}</p>

              <label className="grid gap-1 text-sm" htmlFor="purge-confirmation-input">
                <span className="text-muted-foreground">
                  {t("settings.purgeConfirmLabel", { text: purgeConfirmationText })}
                </span>
                <input
                  className={fieldClassName}
                  disabled={!settings.github_configured || isPurgingCurrentAccount}
                  id="purge-confirmation-input"
                  onChange={(event) => {
                    setPurgeInput(event.target.value);
                    setPurgeConfirmationError(null);
                  }}
                  type="text"
                  value={purgeInput}
                />
              </label>

              {purgeConfirmationError ? (
                <p className="text-sm text-destructive">{purgeConfirmationError}</p>
              ) : null}
              {purgeStatusMessage ? (
                <p className="text-sm text-destructive">{purgeStatusMessage}</p>
              ) : null}

              <button
                className={`${buttonClassName} border-destructive text-destructive disabled:border-destructive/40 disabled:text-destructive/40`}
                aria-disabled={!purgeEnabled || isPurgingCurrentAccount}
                disabled={!settings.github_configured || isPurgingCurrentAccount}
                onClick={handlePurgeClick}
                type="button"
              >
                {isPurgingCurrentAccount
                  ? t("settings.purgingAndSigningOut")
                  : t("settings.purgeAndSignOut")}
              </button>
            </div>
          ) : (
            <button
              className={`${buttonClassName} border-destructive text-destructive disabled:border-destructive/40 disabled:text-destructive/40`}
              disabled={!settings.github_configured || isPurgingCurrentAccount}
              onClick={() => setIsPurgeConfirmationOpen(true)}
              type="button"
            >
              {isPurgingCurrentAccount
                ? t("settings.purgingAndSigningOut")
                : t("settings.purgeAndSignOut")}
            </button>
          )}
        </div>
      </div>
    </section>
  );
}
