import {
  Activity,
  ArrowLeft,
  Brain,
  ExternalLink,
  FolderGit2,
  GitFork,
  Star,
  TriangleAlert,
} from "lucide-react";
import { useTranslation } from "react-i18next";

import { normalizeLocale } from "../i18n/locale";
import { formatUnixTimestamp } from "../lib/formatters";
import type { RepositoryDetailPayload } from "../types";

interface RepositoryDetailPageProps {
  repository: RepositoryDetailPayload | null;
  isLoading?: boolean;
  errorMessage?: string | null;
  isAnalyzing: boolean;
  onAnalyze: () => void | Promise<void>;
  onOpenExternalUrl: (url: string) => void | Promise<void>;
  onBack: () => void;
}

export function RepositoryDetailPage({
  repository,
  isLoading = false,
  errorMessage = null,
  isAnalyzing,
  onAnalyze,
  onOpenExternalUrl,
  onBack,
}: RepositoryDetailPageProps) {
  const { t, i18n } = useTranslation();
  const currentLocale = normalizeLocale(i18n.language);

  if (isLoading) {
    return (
      <section className="grid gap-4">
        <BackButton onBack={onBack} />
        <p aria-live="polite" className="rounded-md border p-4 text-sm text-muted-foreground">
          {t("detail.loading")}
        </p>
      </section>
    );
  }

  if (errorMessage) {
    return (
      <section className="grid gap-4">
        <BackButton onBack={onBack} />
        <p
          aria-live="polite"
          className="break-words rounded-md border border-destructive/50 p-4 text-sm text-muted-foreground"
        >
          {errorMessage}
        </p>
      </section>
    );
  }

  if (!repository) {
    return (
      <section className="grid gap-4">
        <BackButton onBack={onBack} />
        <section className="rounded-md border p-6">
          <h2 className="text-lg font-semibold">{t("detail.emptyTitle")}</h2>
          <p className="mt-2 text-sm text-muted-foreground">{t("detail.emptyDescription")}</p>
        </section>
      </section>
    );
  }

  const homepage = repository.homepage?.trim() ?? "";

  return (
    <section className="grid gap-4">
      <BackButton onBack={onBack} />

      <section className="rounded-md border bg-card p-5">
        <div className="flex flex-col gap-4 lg:flex-row lg:items-start lg:justify-between">
          <div className="min-w-0">
            <p className="text-sm text-muted-foreground">{repository.owner_login}</p>
            <h1 className="break-all text-3xl font-semibold">{repository.full_name}</h1>
            <p className="mt-3 max-w-3xl break-words text-sm text-muted-foreground">
              {repository.description ?? t("browse.repository.noDescription")}
            </p>
          </div>

          <div className="flex shrink-0 flex-wrap gap-2">
            <button
              className="inline-flex min-h-10 items-center gap-2 rounded-md border px-3 text-sm font-medium hover:bg-muted"
              onClick={() => void onOpenExternalUrl(repository.html_url)}
              type="button"
            >
              <FolderGit2 className="h-4 w-4" />
              <span>{t("detail.actions.openGithub")}</span>
            </button>
            {homepage ? (
              <button
                className="inline-flex min-h-10 items-center gap-2 rounded-md border px-3 text-sm font-medium hover:bg-muted"
                onClick={() => void onOpenExternalUrl(homepage)}
                type="button"
              >
                <ExternalLink className="h-4 w-4" />
                <span>{t("detail.actions.openHomepage")}</span>
              </button>
            ) : null}
            <button
              className="inline-flex min-h-10 items-center gap-2 rounded-md bg-primary px-3 text-sm font-medium text-primary-foreground disabled:cursor-not-allowed disabled:opacity-60"
              disabled={isAnalyzing}
              onClick={() => void onAnalyze()}
              type="button"
            >
              <Brain className="h-4 w-4" />
              <span>
                {isAnalyzing ? t("detail.actions.analyzing") : t("detail.actions.analyze")}
              </span>
            </button>
          </div>
        </div>
      </section>

      <section className="grid gap-4 xl:grid-cols-[minmax(0,1fr)_minmax(320px,420px)]">
        <div className="grid gap-4">
          <DetailSection title={t("detail.basics.title")}>
            <MetricGrid>
              <Metric label={t("detail.basics.name")} value={repository.name} />
              <Metric label={t("detail.basics.owner")} value={repository.owner_login} />
              <Metric
                label={t("detail.basics.language")}
                value={repository.primary_language ?? t("browse.repository.unknown")}
              />
              <Metric
                label={t("detail.basics.license")}
                value={repository.license ?? t("browse.repository.unknown")}
              />
              <Metric
                label={t("detail.basics.visibility")}
                value={repository.visibility ?? t("browse.repository.unknown")}
              />
              <Metric
                label={t("detail.basics.defaultBranch")}
                value={repository.default_branch ?? t("browse.repository.unknown")}
              />
              <Metric
                label={t("detail.basics.status")}
                value={repository.archived ? t("browse.repository.archived") : t("detail.basics.active")}
              />
              <Metric
                label={t("detail.basics.topics")}
                value={
                  repository.topics.length > 0
                    ? repository.topics.join(", ")
                    : t("browse.repository.none")
                }
              />
            </MetricGrid>
          </DetailSection>

          <DetailSection title={t("detail.analysis.title")}>
            <p className="break-words text-sm text-muted-foreground">
              {repository.ai_summary ?? t("detail.analysis.noSummary")}
            </p>
            <MetricGrid className="mt-4">
              <Metric
                label={t("detail.analysis.status")}
                value={t(`browse.analysisStatus.${repository.analysis_status}`)}
              />
              <Metric
                label={t("detail.analysis.lastAnalyzed")}
                value={formatUnixTimestamp(
                  repository.analysis_updated_at_ts,
                  currentLocale,
                  t("browse.repository.unknown"),
                )}
              />
              <Metric
                label={t("detail.analysis.quality")}
                value={formatOptionalNumber(repository.quality_score)}
              />
              <Metric
                label={t("detail.analysis.activity")}
                value={formatOptionalNumber(repository.activity_score)}
              />
              <Metric
                label={t("detail.analysis.risk")}
                value={repository.risk_level ?? t("browse.repository.unknown")}
              />
            </MetricGrid>
          </DetailSection>
        </div>

        <DetailSection title={t("detail.github.title")}>
          <div className="grid gap-3">
            <IconMetric
              icon={<Star className="h-4 w-4" />}
              label={t("detail.github.stars")}
              value={formatNumber(repository.stars, i18n.language)}
            />
            <IconMetric
              icon={<GitFork className="h-4 w-4" />}
              label={t("detail.github.forks")}
              value={formatNumber(repository.forks, i18n.language)}
            />
            <IconMetric
              icon={<TriangleAlert className="h-4 w-4" />}
              label={t("detail.github.openIssues")}
              value={formatNumber(repository.open_issues_count, i18n.language)}
            />
            <IconMetric
              icon={<Activity className="h-4 w-4" />}
              label={t("detail.github.watchers")}
              value={formatNumber(repository.watchers, i18n.language)}
            />
          </div>

          <MetricGrid className="mt-4">
            <Metric label={t("detail.github.githubId")} value={repository.github_id.toString()} />
            <Metric
              label={t("detail.github.size")}
              value={
                repository.size === null
                  ? t("browse.repository.unknown")
                  : formatNumber(repository.size, i18n.language)
              }
            />
            <Metric
              label={t("detail.github.createdAt")}
              value={formatDate(repository.created_at, i18n.language)}
            />
            <Metric
              label={t("detail.github.updatedAt")}
              value={formatDate(repository.updated_at, i18n.language)}
            />
            <Metric
              label={t("detail.github.pushedAt")}
              value={formatDate(repository.pushed_at, i18n.language)}
            />
            <Metric
              label={t("detail.github.starredAt")}
              value={formatDate(repository.starred_at, i18n.language)}
            />
            <Metric label={t("detail.github.issues")} value={formatBoolean(repository.has_issues, t)} />
            <Metric
              label={t("detail.github.discussions")}
              value={formatBoolean(repository.has_discussions, t)}
            />
            <Metric label={t("detail.github.wiki")} value={formatBoolean(repository.has_wiki, t)} />
            <Metric label={t("detail.github.pages")} value={formatBoolean(repository.has_pages, t)} />
          </MetricGrid>
        </DetailSection>
      </section>
    </section>
  );
}

function BackButton({ onBack }: { onBack: () => void }) {
  const { t } = useTranslation();

  return (
    <button
      className="inline-flex min-h-10 w-fit items-center gap-2 rounded-md border px-3 text-sm font-medium hover:bg-muted"
      onClick={onBack}
      type="button"
    >
      <ArrowLeft className="h-4 w-4" />
      <span>{t("detail.actions.back")}</span>
    </button>
  );
}

function DetailSection({
  children,
  title,
}: {
  children: React.ReactNode;
  title: string;
}) {
  return (
    <section className="rounded-md border bg-card p-5">
      <h2 className="text-xl font-semibold">{title}</h2>
      <div className="mt-4">{children}</div>
    </section>
  );
}

function MetricGrid({
  children,
  className = "",
}: {
  children: React.ReactNode;
  className?: string;
}) {
  return <dl className={`grid gap-3 sm:grid-cols-2 ${className}`}>{children}</dl>;
}

function Metric({ label, value }: { label: string; value: string }) {
  return (
    <div>
      <dt className="text-xs text-muted-foreground">{label}</dt>
      <dd className="mt-1 break-words text-sm font-medium">{value}</dd>
    </div>
  );
}

function IconMetric({
  icon,
  label,
  value,
}: {
  icon: React.ReactNode;
  label: string;
  value: string;
}) {
  return (
    <div className="flex items-center gap-3 rounded-md border px-3 py-2">
      <div className="text-muted-foreground">{icon}</div>
      <div>
        <p className="text-xs text-muted-foreground">{label}</p>
        <p className="text-sm font-semibold">{value}</p>
      </div>
    </div>
  );
}

function formatNumber(value: number, locale: string): string {
  return new Intl.NumberFormat(locale === "zh-CN" ? "zh-CN" : "en-US").format(value);
}

function formatOptionalNumber(value: number | null): string {
  return value === null ? "-" : value.toString();
}

function formatDate(value: string | null, locale: string): string {
  if (!value) {
    return "-";
  }

  const date = new Date(value);
  if (Number.isNaN(date.getTime())) {
    return value;
  }

  return new Intl.DateTimeFormat(locale === "zh-CN" ? "zh-CN" : "en-US", {
    dateStyle: "medium",
  }).format(date);
}

function formatBoolean(
  value: boolean,
  t: (key: string, values?: Record<string, number | string>) => string,
): string {
  return value ? t("detail.boolean.yes") : t("detail.boolean.no");
}
