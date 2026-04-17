import type { SettingsPayload } from "../types";
import type { AppLocale } from "../i18n/locale";
import { useTranslation } from "react-i18next";

interface SettingsPageProps {
  settings: SettingsPayload;
  currentLocale: AppLocale;
  isSigningIn: boolean;
  isSyncing: boolean;
  statusMessage?: string | null;
  onLocaleChange: (locale: AppLocale) => void;
  onSignInWithGitHub: () => void;
  onSyncStars: () => void;
}

export function SettingsPage({
  settings,
  currentLocale,
  isSigningIn,
  isSyncing,
  statusMessage,
  onLocaleChange,
  onSignInWithGitHub,
  onSyncStars,
}: SettingsPageProps) {
  const { t } = useTranslation();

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
              className="rounded-md border px-3 py-2 text-sm"
              onClick={() => onLocaleChange("zh-CN")}
              type="button"
            >
              {t("locale.zhCn")}
            </button>
            <button
              aria-pressed={currentLocale === "en"}
              className="rounded-md border px-3 py-2 text-sm"
              onClick={() => onLocaleChange("en")}
              type="button"
            >
              {t("locale.en")}
            </button>
          </div>
        </div>

        <div className="grid gap-2">
          <button
            className="rounded-md border px-3 py-2 text-sm"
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
            className="rounded-md border px-3 py-2 text-sm"
            onClick={onSyncStars}
            disabled={isSyncing}
            type="button"
          >
            {isSyncing ? t("settings.syncing") : t("settings.syncStars")}
          </button>
        </div>

        {statusMessage ? (
          <p className="text-sm text-muted-foreground">{statusMessage}</p>
        ) : null}
      </div>
    </section>
  );
}
