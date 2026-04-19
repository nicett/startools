import { useTranslation } from "react-i18next";

import type { RepositoryListItem } from "../types";

interface RepositoryTableProps {
  repositories: RepositoryListItem[];
  onOpenRepository: (repositoryId: number) => void;
}

const headerClassName =
  "border-b px-3 py-2 text-left text-xs font-semibold uppercase text-muted-foreground";
const cellClassName = "border-b px-3 py-2 align-top text-sm";

export function RepositoryTable({ repositories, onOpenRepository }: RepositoryTableProps) {
  const { t, i18n } = useTranslation();

  return (
    <div className="overflow-x-auto rounded-md border">
      <table aria-label={t("browse.results.tableLabel")} className="w-full border-separate border-spacing-0">
        <thead className="bg-muted/30">
          <tr>
            <th className={headerClassName} scope="col">
              {t("browse.columns.repository")}
            </th>
            <th className={headerClassName} scope="col">
              {t("browse.columns.description")}
            </th>
            <th className={headerClassName} scope="col">
              {t("browse.columns.language")}
            </th>
            <th className={headerClassName} scope="col">
              {t("browse.columns.topics")}
            </th>
            <th className={headerClassName} scope="col">
              {t("browse.columns.starredAt")}
            </th>
            <th className={headerClassName} scope="col">
              {t("browse.columns.lastActive")}
            </th>
            <th className={headerClassName} scope="col">
              {t("browse.columns.analysis")}
            </th>
            <th className={headerClassName} scope="col">
              {t("browse.columns.quality")}
            </th>
            <th className={headerClassName} scope="col">
              {t("browse.columns.risk")}
            </th>
          </tr>
        </thead>
        <tbody>
          {repositories.map((repository) => (
            <tr className="hover:bg-muted/20" key={repository.id}>
              <td className={`${cellClassName} min-w-52 font-medium`}>
                <button
                  className="break-all text-left hover:underline"
                  onClick={() => onOpenRepository(repository.id)}
                  type="button"
                >
                  {repository.full_name}
                </button>
                {repository.archived ? (
                  <span className="ml-2 rounded-md border px-1.5 py-0.5 text-xs text-muted-foreground">
                    {t("browse.repository.archived")}
                  </span>
                ) : null}
              </td>
              <td className={`${cellClassName} min-w-64 break-words text-muted-foreground`}>
                {repository.description ?? t("browse.repository.noDescription")}
              </td>
              <td className={cellClassName}>
                {repository.primary_language ?? t("browse.repository.unknown")}
              </td>
              <td className={`${cellClassName} min-w-52`}>
                {repository.topics.length > 0 ? (
                  <div className="flex flex-wrap gap-1">
                    {repository.topics.slice(0, 4).map((topic) => (
                      <span className="rounded-md border px-1.5 py-0.5 text-xs" key={topic}>
                        {topic}
                      </span>
                    ))}
                    {repository.topics.length > 4 ? (
                      <span className="text-xs text-muted-foreground">
                        {t("browse.repository.moreTopics", {
                          count: repository.topics.length - 4,
                        })}
                      </span>
                    ) : null}
                  </div>
                ) : (
                  <span className="text-muted-foreground">{t("browse.repository.none")}</span>
                )}
              </td>
              <td className={cellClassName}>{formatDate(repository.starred_at, i18n.language)}</td>
              <td className={cellClassName}>{formatDate(repository.pushed_at, i18n.language)}</td>
              <td className={cellClassName}>
                {t(`browse.analysisStatus.${repository.analysis_status}`)}
              </td>
              <td className={cellClassName}>{formatScore(repository.quality_score)}</td>
              <td className={cellClassName}>{repository.risk_level ?? t("browse.repository.unknown")}</td>
            </tr>
          ))}
        </tbody>
      </table>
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
