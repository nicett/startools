import {
  AlertTriangle,
  Clock3,
  Github,
  ListTodo,
  RefreshCw,
  Star,
} from "lucide-react";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";

import type { AppLocale } from "../i18n/locale";

interface WorkspaceToolbarStatusProps {
  currentLocale: AppLocale;
  currentStage: string | null;
  failedRepositoriesCount: number;
  githubConfigured: boolean;
  githubLogin: string | null;
  isSigningIn: boolean;
  isSyncing: boolean;
  lastSyncedAt: string | null;
  onOpenFailedTasks: () => void;
  onOpenTaskCenter: () => void;
  onConnectGitHub: () => void;
  onDisconnectGitHub: () => void;
  onSyncStars: () => void;
  pendingRepositoriesCount: number;
  repositoriesCount: number;
  runningRepositoriesCount: number;
  statusMessage: string | null;
}

const actionButtonClassName =
  "inline-flex min-h-9 items-center gap-2 rounded-md border bg-background px-3 text-sm font-medium transition-colors hover:bg-muted/40 disabled:cursor-not-allowed disabled:opacity-60";

const secondaryActionButtonClassName =
  "inline-flex min-h-9 items-center rounded-md px-3 text-sm text-muted-foreground transition-colors hover:bg-background/70 hover:text-foreground disabled:cursor-not-allowed disabled:opacity-60";

export function WorkspaceToolbarStatus({
  currentLocale,
  currentStage,
  failedRepositoriesCount,
  githubConfigured,
  githubLogin,
  isSigningIn,
  isSyncing,
  lastSyncedAt,
  onOpenFailedTasks,
  onOpenTaskCenter,
  onConnectGitHub,
  onDisconnectGitHub,
  onSyncStars,
  pendingRepositoriesCount,
  repositoriesCount,
  runningRepositoriesCount,
  statusMessage,
}: WorkspaceToolbarStatusProps) {
  const { t } = useTranslation();
  const githubIdentityLabel = githubConfigured && githubLogin
    ? t("home.workspace.github", { value: githubLogin })
    : "GitHub";
  const primaryActionLabel = githubConfigured
    ? isSyncing
      ? t("settings.syncing")
      : t("settings.syncStars")
    : isSigningIn
      ? t("settings.waitingForBrowser")
      : t("settings.connectGitHub");
  const openTaskCenterLabel = t("tasks.openCenter");
  const openFailedTasksLabel = currentLocale === "zh-CN" ? "打开失败任务" : "Open failed tasks";
  const signOutLabel = currentLocale === "zh-CN" ? "\u9000\u51fa\u767b\u5f55" : "Sign out";
  const hasStatusLine = Boolean(currentStage || statusMessage);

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
              label={githubIdentityLabel}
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
          {hasStatusLine ? (
            <p className="mt-1 min-w-0 truncate text-xs">
              {currentStage ? (
                <span className="font-medium text-foreground">{currentStage}</span>
              ) : null}
              {statusMessage ? (
                <span className="text-muted-foreground">
                  {currentStage ? " - " : ""}
                  {statusMessage}
                </span>
              ) : null}
            </p>
          ) : null}

          <dl className="mt-2 grid shrink-0 grid-cols-2 gap-1.5 sm:grid-cols-3 lg:grid-cols-5">
            <ToolbarMetric
              icon={<Star className="h-3.5 w-3.5" />}
              label={t("home.workspace.stars")}
              value={formatCompactNumber(repositoriesCount, currentLocale)}
            />
            <ToolbarMetric
              icon={<RefreshCw className="h-3.5 w-3.5" />}
              label={t("tasks.overview.running")}
              value={formatCompactNumber(runningRepositoriesCount, currentLocale)}
            />
            <ToolbarMetric
              icon={<Clock3 className="h-3.5 w-3.5" />}
              label={t("tasks.overview.pending")}
              value={formatCompactNumber(pendingRepositoriesCount, currentLocale)}
            />
            <ToolbarMetricButton
              icon={<AlertTriangle className="h-3.5 w-3.5" />}
              label={t("tasks.overview.failed")}
              value={formatCompactNumber(failedRepositoriesCount, currentLocale)}
              onClick={onOpenFailedTasks}
              ariaLabel={openFailedTasksLabel}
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
            <button
              className={secondaryActionButtonClassName}
              disabled={isSigningIn || isSyncing}
              onClick={onDisconnectGitHub}
              type="button"
            >
              {signOutLabel}
            </button>
          ) : null}

          <button
            className={secondaryActionButtonClassName}
            onClick={onOpenTaskCenter}
            type="button"
          >
            <ListTodo className="h-4 w-4" />
            <span>{openTaskCenterLabel}</span>
          </button>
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

function ToolbarMetricButton({
  icon,
  label,
  value,
  onClick,
  ariaLabel,
}: {
  icon: ReactNode;
  label: string;
  value: string;
  onClick: () => void;
  ariaLabel: string;
}) {
  return (
    <button
      aria-label={ariaLabel}
      className="flex min-w-[5.75rem] flex-col rounded border bg-background/70 px-2 py-1 text-left transition-colors hover:bg-background/90 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2"
      onClick={onClick}
      type="button"
    >
      <span className="flex items-center gap-1.5 text-[0.6875rem] leading-4 text-muted-foreground">
        {icon}
        <span>{label}</span>
      </span>
      {value ? <span className="text-sm font-semibold leading-5">{value}</span> : null}
    </button>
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
