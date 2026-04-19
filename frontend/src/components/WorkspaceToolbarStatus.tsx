import { AlertTriangle, BadgeDollarSign, Clock3, Github, Star, Zap } from "lucide-react";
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
  lastSyncedAt: string | null;
  repositoriesCount: number;
  statusMessage: string | null;
  totalTokens: number;
  estimatedCostUsd: number;
}

export function WorkspaceToolbarStatus({
  currentLocale,
  currentStage,
  failedTasksCount,
  githubConfigured,
  githubLogin,
  lastSyncedAt,
  repositoriesCount,
  statusMessage,
  totalTokens,
  estimatedCostUsd,
}: WorkspaceToolbarStatusProps) {
  const { t } = useTranslation();
  const githubValue = githubConfigured
    ? githubLogin ?? t("home.workspace.githubConnected")
    : t("home.workspace.githubDisconnected");

  return (
    <section
      aria-label="Workspace status"
      className="min-w-0 rounded-md border bg-muted/20 px-3 py-2"
    >
      <div className="grid min-w-0 gap-2 2xl:grid-cols-[minmax(0,1fr)_auto] 2xl:items-center">
        <div className="min-w-0">
          <div className="flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-muted-foreground">
            <InlineMetric
              icon={<Github className="h-3.5 w-3.5" />}
              label={t("home.workspace.github", { value: githubValue })}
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
        </div>

        <dl className="grid shrink-0 grid-cols-2 gap-1.5 sm:grid-cols-4">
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
    </section>
  );
}

function InlineMetric({ icon, label }: { icon: ReactNode; label: string }) {
  return (
    <span className="inline-flex min-w-0 items-center gap-1.5">
      <span className="shrink-0">{icon}</span>
      <span className="truncate">{label}</span>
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
