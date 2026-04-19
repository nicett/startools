import {
  AlertTriangle,
  BadgeDollarSign,
  Clock3,
  Github,
  RefreshCw,
  Star,
  Zap,
} from "lucide-react";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";

import type { AppLocale } from "../i18n/locale";
import { formatUsd } from "../lib/format";

interface WorkspaceToolbarStatusProps {
  currentLocale: AppLocale;
  currentStage: string;
  failedTasksCount: number;
  githubConfigured: boolean;
  githubLogin: string | null;
  isSigningIn: boolean;
  isSyncing: boolean;
  lastSyncedAt: string | null;
  onConnectGitHub: () => void;
  onDisconnectGitHub: () => void;
  onSwitchGitHubAccount: () => void;
  onSyncStars: () => void;
  repositoriesCount: number;
  statusMessage: string | null;
  totalTokens: number;
  estimatedCostUsd: number;
}

const actionButtonClassName =
  "inline-flex min-h-9 items-center gap-2 rounded-md border bg-background px-3 text-sm font-medium transition-colors hover:bg-muted/40 disabled:cursor-not-allowed disabled:opacity-60";

const secondaryActionButtonClassName =
  "inline-flex min-h-9 items-center rounded-md px-3 text-sm text-muted-foreground transition-colors hover:bg-background/70 hover:text-foreground disabled:cursor-not-allowed disabled:opacity-60";

export function WorkspaceToolbarStatus({
  currentLocale,
  currentStage,
  failedTasksCount,
  githubConfigured,
  githubLogin,
  isSigningIn,
  isSyncing,
  lastSyncedAt,
  onConnectGitHub,
  onDisconnectGitHub,
  onSwitchGitHubAccount,
  onSyncStars,
  repositoriesCount,
  statusMessage,
  totalTokens,
  estimatedCostUsd,
}: WorkspaceToolbarStatusProps) {
  const { t } = useTranslation();
  const githubValue = githubConfigured
    ? githubLogin ?? t("home.workspace.githubConnected")
    : t("home.workspace.githubDisconnected");
  const primaryActionLabel = githubConfigured
    ? isSyncing
      ? t("settings.syncing")
      : t("settings.syncStars")
    : isSigningIn
      ? t("settings.waitingForBrowser")
      : t("settings.connectGitHub");
  const switchAccountLabel =
    currentLocale === "zh-CN" ? "\u5207\u6362\u8d26\u53f7" : t("settings.switchGitHubAccount");
  const disconnectLabel =
    currentLocale === "zh-CN" ? "\u65ad\u5f00 GitHub" : t("settings.disconnectGitHub");

  return (
    <section
      aria-label="Workspace status"
      className="min-w-0 rounded-md border bg-muted/20 px-3 py-2"
    >
      <div className="grid min-w-0 gap-3 xl:grid-cols-[minmax(0,1fr)_auto] xl:items-center">
        <div className="min-w-0">
          <div className="flex flex-wrap items-center gap-x-3 gap-y-1 text-xs">
            <InlineMetric
              icon={<Github className="h-3.5 w-3.5" />}
              label={t("home.workspace.github", { value: githubValue })}
            />
            <ConnectionBadge
              connected={githubConfigured}
              label={githubConfigured ? t("settings.configured") : t("settings.notConfigured")}
            />
            <InlineMetric
              icon={<Clock3 className="h-3.5 w-3.5" />}
              label={formatSyncSummary(t, currentLocale, lastSyncedAt)}
            />
          </div>
          <p className="mt-1 min-w-0 truncate text-xs">
            <span className="font-medium text-foreground">{currentStage}</span>
            {statusMessage ? (
              <span className="text-muted-foreground"> - {statusMessage}</span>
            ) : null}
          </p>

          <dl className="mt-2 grid shrink-0 grid-cols-2 gap-1.5 sm:grid-cols-4">
            <ToolbarMetric
              icon={<Star className="h-3.5 w-3.5" />}
              label={t("home.workspace.stars")}
              value={formatCompactNumber(repositoriesCount, currentLocale)}
            />
            <ToolbarMetric
              icon={<Zap className="h-3.5 w-3.5" />}
              label={t("home.workspace.tokens")}
              value={formatCompactNumber(totalTokens, currentLocale)}
            />
            <ToolbarMetric
              icon={<BadgeDollarSign className="h-3.5 w-3.5" />}
              label={t("home.workspace.cost")}
              value={formatUsd(estimatedCostUsd)}
            />
            <ToolbarMetric
              icon={<AlertTriangle className="h-3.5 w-3.5" />}
              label={t("home.workspace.failures")}
              value={formatCompactNumber(failedTasksCount, currentLocale)}
            />
          </dl>
        </div>

        <div className="flex flex-wrap items-center gap-2 xl:justify-end">
          <button
            className={actionButtonClassName}
            disabled={githubConfigured ? isSyncing : isSigningIn}
            onClick={githubConfigured ? onSyncStars : onConnectGitHub}
            type="button"
          >
            {githubConfigured && isSyncing ? (
              <RefreshCw className="h-4 w-4 animate-spin" />
            ) : (
              <Github className="h-4 w-4" />
            )}
            <span>{primaryActionLabel}</span>
          </button>

          {githubConfigured ? (
            <>
              <button
                className={secondaryActionButtonClassName}
                disabled={isSigningIn || isSyncing}
                onClick={onSwitchGitHubAccount}
                type="button"
              >
                {switchAccountLabel}
              </button>
              <button
                className={secondaryActionButtonClassName}
                disabled={isSigningIn || isSyncing}
                onClick={onDisconnectGitHub}
                type="button"
              >
                {disconnectLabel}
              </button>
            </>
          ) : null}
        </div>
      </div>
    </section>
  );
}

function InlineMetric({ icon, label }: { icon: ReactNode; label: string }) {
  return (
    <span className="inline-flex min-w-0 items-center gap-1.5 text-muted-foreground">
      <span className="shrink-0">{icon}</span>
      <span className="truncate">{label}</span>
    </span>
  );
}

function ConnectionBadge({ connected, label }: { connected: boolean; label: string }) {
  return (
    <span
      className={`inline-flex min-h-6 items-center rounded-full border px-2 text-[0.6875rem] font-medium ${
        connected
          ? "border-emerald-500/30 bg-emerald-500/10 text-emerald-700"
          : "border-muted-foreground/20 bg-background/80 text-muted-foreground"
      }`}
    >
      {label}
    </span>
  );
}

function ToolbarMetric({
  icon,
  label,
  value,
}: {
  icon: ReactNode;
  label: string;
  value: string;
}) {
  return (
    <div className="min-w-[5.75rem] rounded border bg-background/70 px-2 py-1">
      <dt className="flex items-center gap-1.5 text-[0.6875rem] leading-4 text-muted-foreground">
        {icon}
        <span>{label}</span>
      </dt>
      <dd className="text-sm font-semibold leading-5">{value}</dd>
    </div>
  );
}

function formatSyncSummary(
  t: (key: string, values?: Record<string, string>) => string,
  locale: AppLocale,
  lastSyncedAt: string | null,
): string {
  if (!lastSyncedAt) {
    return t("home.workspace.neverSynced");
  }

  const date = new Date(lastSyncedAt);
  const formattedDate = Number.isNaN(date.getTime())
    ? lastSyncedAt
    : new Intl.DateTimeFormat(locale === "zh-CN" ? "zh-CN" : "en-US", {
        dateStyle: "medium",
        timeStyle: "short",
      }).format(date);

  return t("home.workspace.lastSynced", { date: formattedDate });
}

function formatCompactNumber(value: number, locale: AppLocale): string {
  return new Intl.NumberFormat(locale === "zh-CN" ? "zh-CN" : "en-US", {
    notation: "compact",
    maximumFractionDigits: 1,
  }).format(value);
}
