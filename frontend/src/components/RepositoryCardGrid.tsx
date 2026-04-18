import { Archive, CalendarDays, Gauge, ShieldAlert } from "lucide-react";
import { useTranslation } from "react-i18next";

import type { RepositoryListItem } from "../types";

interface RepositoryCardGridProps {
  repositories: RepositoryListItem[];
  onOpenRepository: (repositoryId: number) => void;
}

export function RepositoryCardGrid({ repositories, onOpenRepository }: RepositoryCardGridProps) {
  const { t, i18n } = useTranslation();

  return (
    <ul
      aria-label={t("browse.results.cardsLabel")}
      className="grid gap-3 lg:grid-cols-2"
      data-testid="repository-card-grid"
    >
      {repositories.map((repository) => (
        <li key={repository.id}>
          <article className="h-full rounded-md border bg-card p-4 shadow-sm">
            <div className="flex items-start justify-between gap-3">
              <div className="min-w-0">
                <button
                  className="break-all text-left text-lg font-semibold hover:underline"
                  onClick={() => onOpenRepository(repository.id)}
                  type="button"
                >
                  {repository.full_name}
                </button>
                <p className="mt-1 break-words text-sm text-muted-foreground">
                  {repository.description ?? t("browse.repository.noDescription")}
                </p>
              </div>
              {repository.archived ? (
                <span className="inline-flex items-center gap-1 rounded-md border px-2 py-1 text-xs text-muted-foreground">
                  <Archive className="h-3.5 w-3.5" />
                  {t("browse.repository.archived")}
                </span>
              ) : null}
            </div>

            {repository.ai_summary_snippet ? (
              <p className="mt-3 break-words rounded-md bg-muted/40 px-3 py-2 text-sm">
                {repository.ai_summary_snippet}
              </p>
            ) : null}

            <div className="mt-4 flex flex-wrap gap-2">
              {repository.primary_language ? (
                <span className="rounded-md border px-2 py-1 text-xs">
                  {repository.primary_language}
                </span>
              ) : null}
              {repository.topics.slice(0, 5).map((topic) => (
                <span className="rounded-md border px-2 py-1 text-xs" key={topic}>
                  {topic}
                </span>
              ))}
            </div>

            <dl className="mt-4 grid gap-3 text-sm sm:grid-cols-2">
              <Metric
                icon={<CalendarDays className="h-4 w-4" />}
                label={t("browse.columns.lastActive")}
                value={formatDate(repository.pushed_at, i18n.language)}
              />
              <Metric
                icon={<Gauge className="h-4 w-4" />}
                label={t("browse.columns.quality")}
                value={formatScore(repository.quality_score)}
              />
              <Metric
                icon={<ShieldAlert className="h-4 w-4" />}
                label={t("browse.columns.risk")}
                value={repository.risk_level ?? t("browse.repository.unknown")}
              />
              <Metric
                icon={<CalendarDays className="h-4 w-4" />}
                label={t("browse.columns.starredAt")}
                value={formatDate(repository.starred_at, i18n.language)}
              />
            </dl>
          </article>
        </li>
      ))}
    </ul>
  );
}

function Metric({
  icon,
  label,
  value,
}: {
  icon: React.ReactNode;
  label: string;
  value: string;
}) {
  return (
    <div>
      <dt className="flex items-center gap-1 text-xs text-muted-foreground">
        {icon}
        <span>{label}</span>
      </dt>
      <dd className="mt-1 font-medium">{value}</dd>
    </div>
  );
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

function formatScore(value: number | null): string {
  return value === null ? "-" : value.toString();
}
