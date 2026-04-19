import { AlertTriangle, BadgeDollarSign, Clock3, Github, Star, Zap } from "lucide-react";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";

import type { AppLocale } from "../i18n/locale";
import { formatUsd } from "../lib/format";

interface HomeWorkspaceSummaryProps {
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

export function HomeWorkspaceSummary({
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
}: HomeWorkspaceSummaryProps) {
  const { t } = useTranslation();
  const githubValue = githubConfigured
    ? githubLogin ?? t("home.workspace.githubConnected")
    : t("home.workspace.githubDisconnected");

  return (
    <section
      aria-label={t("home.workspace.label")}
      className="min-w-0 rounded-md border bg-card p-4"
    >
      <div className="flex flex-col gap-3 xl:flex-row xl:items-center xl:justify-between">
        <div className="min-w-0">
          <div className="flex flex-wrap items-center gap-x-4 gap-y-2 text-sm">
            <InlineMetric
              icon={<Github className="h-4 w-4" />}
              label={t("home.workspace.github", { value: githubValue })}
            />
            <InlineMetric
              icon={<Clock3 className="h-4 w-4" />}
              label={formatSyncSummary(t, currentLocale, lastSyncedAt)}
            />
          </div>
          <p className="mt-2 break-words text-sm font-medium">{currentStage}</p>
          {statusMessage ? (
            <p className="mt-1 break-words text-sm text-muted-foreground">{statusMessage}</p>
          ) : null}
        </div>

        <dl className="grid shrink-0 grid-cols-2 gap-2 sm:grid-cols-4">
          <SummaryMetric
            icon={<Star className="h-4 w-4" />}
            label={t("home.workspace.stars")}
            value={formatCompactNumber(repositoriesCount, currentLocale)}
          />
          <SummaryMetric
            icon={<Zap className="h-4 w-4" />}
            label={t("home.workspace.tokens")}
            value={formatCompactNumber(totalTokens, currentLocale)}
          />
          <SummaryMetric
            icon={<BadgeDollarSign className="h-4 w-4" />}
            label={t("home.workspace.cost")}
            value={formatUsd(estimatedCostUsd)}
          />
          <SummaryMetric
            icon={<AlertTriangle className="h-4 w-4" />}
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
    <span className="inline-flex min-w-0 items-center gap-2 text-muted-foreground">
      <span className="shrink-0">{icon}</span>
      <span className="truncate">{label}</span>
    </span>
  );
}

function SummaryMetric({
  icon,
  label,
  value,
}: {
  icon: ReactNode;
  label: string;
  value: string;
}) {
  return (
    <div className="min-w-24 rounded-md border px-3 py-2">
      <dt className="flex items-center gap-2 text-xs text-muted-foreground">
        {icon}
        <span>{label}</span>
      </dt>
      <dd className="mt-1 text-sm font-semibold">{value}</dd>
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
