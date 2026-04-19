import { Github, RefreshCw, Settings2 } from "lucide-react";
import { useMemo } from "react";
import { useTranslation } from "react-i18next";

import type { AppLocale } from "../i18n/locale";

interface HomeTopBarProps {
  currentLocale: AppLocale;
  githubConfigured: boolean;
  githubLogin: string | null;
  gitHubActionLabel: string;
  isGitHubActionDisabled: boolean;
  isGitHubActionPending: boolean;
  isSettingsOpen: boolean;
  lastSyncedAt: string | null;
  onGitHubAction: () => void;
  onLocaleChange: (locale: AppLocale) => void;
  onOpenSettings: () => void;
}

const buttonClassName =
  "inline-flex min-h-10 items-center justify-center gap-2 rounded-md border px-3 text-sm font-medium transition-colors hover:bg-muted/40 disabled:cursor-not-allowed disabled:opacity-60";

export function HomeTopBar({
  currentLocale,
  githubConfigured,
  githubLogin,
  gitHubActionLabel,
  isGitHubActionDisabled,
  isGitHubActionPending,
  isSettingsOpen,
  lastSyncedAt,
  onGitHubAction,
  onLocaleChange,
  onOpenSettings,
}: HomeTopBarProps) {
  const { t } = useTranslation();
  const syncedSummary = useMemo(
    () => formatSyncSummary(t, currentLocale, lastSyncedAt),
    [currentLocale, lastSyncedAt, t],
  );

  const accountSummary = githubConfigured
    ? githubLogin
      ? t("home.topBar.githubConnected", { login: githubLogin })
      : t("home.topBar.githubConfigured")
    : t("home.topBar.githubDisconnected");

  return (
    <header className="flex flex-col gap-4 rounded-md border px-5 py-4 lg:flex-row lg:items-center lg:justify-between">
      <div className="min-w-0">
        <p className="text-sm text-muted-foreground">{t("app.subtitle")}</p>
        <h1 className="text-3xl font-semibold tracking-normal">{t("app.title")}</h1>
      </div>

      <div className="flex min-w-0 flex-1 flex-col gap-1 lg:max-w-md lg:px-6">
        <p className="truncate text-sm font-medium">{accountSummary}</p>
        <p className="text-sm text-muted-foreground">{syncedSummary}</p>
      </div>

      <div className="flex flex-wrap items-center justify-start gap-2 lg:justify-end">
        <button
          className={buttonClassName}
          disabled={isGitHubActionDisabled}
          onClick={onGitHubAction}
          type="button"
        >
          {isGitHubActionPending ? (
            <RefreshCw className="h-4 w-4 animate-spin" />
          ) : (
            <Github className="h-4 w-4" />
          )}
          <span>{gitHubActionLabel}</span>
        </button>

        <button
          aria-controls="settings-panel"
          aria-expanded={isSettingsOpen}
          className={buttonClassName}
          onClick={onOpenSettings}
          type="button"
        >
          <Settings2 className="h-4 w-4" />
          <span>{t("home.topBar.settings")}</span>
        </button>

        <div className="inline-flex rounded-md border bg-muted/30 p-1">
          <button
            aria-pressed={currentLocale === "zh-CN"}
            className={`min-h-8 rounded-md px-3 text-sm ${
              currentLocale === "zh-CN" ? "bg-background shadow-sm" : "text-muted-foreground"
            }`}
            onClick={() => onLocaleChange("zh-CN")}
            type="button"
          >
            {t("home.topBar.localeZhCn")}
          </button>
          <button
            aria-pressed={currentLocale === "en"}
            className={`min-h-8 rounded-md px-3 text-sm ${
              currentLocale === "en" ? "bg-background shadow-sm" : "text-muted-foreground"
            }`}
            onClick={() => onLocaleChange("en")}
            type="button"
          >
            {t("home.topBar.localeEn")}
          </button>
        </div>
      </div>
    </header>
  );
}

function formatSyncSummary(
  t: (key: string, values?: Record<string, string>) => string,
  locale: AppLocale,
  lastSyncedAt: string | null,
): string {
  if (!lastSyncedAt) {
    return t("home.topBar.neverSynced");
  }

  const date = new Date(lastSyncedAt);
  const formattedDate = Number.isNaN(date.getTime())
    ? lastSyncedAt
    : new Intl.DateTimeFormat(locale === "zh-CN" ? "zh-CN" : "en-US", {
        dateStyle: "medium",
        timeStyle: "short",
      }).format(date);

  return t("home.topBar.lastSynced", { date: formattedDate });
}
