import { FolderGit2, RefreshCw, Settings2 } from "lucide-react";
import { useTranslation } from "react-i18next";

import type { AppLocale } from "../i18n/locale";

interface HomeTopBarProps {
  currentLocale: AppLocale;
  gitHubActionLabel: string;
  isGitHubActionDisabled: boolean;
  isGitHubActionPending: boolean;
  isSettingsOpen: boolean;
  onGitHubAction: () => void;
  onLocaleChange: (locale: AppLocale) => void;
  onOpenSettings: () => void;
}

const buttonClassName =
  "inline-flex min-h-10 items-center justify-center gap-2 rounded-md border px-3 text-sm font-medium transition-colors hover:bg-muted/40 disabled:cursor-not-allowed disabled:opacity-60";

export function HomeTopBar({
  currentLocale,
  gitHubActionLabel,
  isGitHubActionDisabled,
  isGitHubActionPending,
  isSettingsOpen,
  onGitHubAction,
  onLocaleChange,
  onOpenSettings,
}: HomeTopBarProps) {
  const { t } = useTranslation();

  return (
    <header className="flex flex-col gap-4 rounded-md border px-5 py-4 lg:flex-row lg:items-center lg:justify-between">
      <div className="min-w-0">
        <p className="text-sm text-muted-foreground">{t("app.subtitle")}</p>
        <h1 className="text-3xl font-semibold tracking-normal">{t("app.title")}</h1>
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
            <FolderGit2 className="h-4 w-4" />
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
