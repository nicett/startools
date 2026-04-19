import { LayoutGrid, ListFilter, Table2 } from "lucide-react";
import { useTranslation } from "react-i18next";

import type { RepositoryListItem, RepositorySort } from "../types";
import { RepositoryCardGrid } from "./RepositoryCardGrid";
import { RepositoryTable } from "./RepositoryTable";

export type RepositoryResultView = "table" | "card";

interface RepositoryResultsProps {
  repositories: RepositoryListItem[];
  total: number;
  view: RepositoryResultView;
  sort: RepositorySort;
  isLoading?: boolean;
  errorMessage?: string | null;
  onChangeView: (view: RepositoryResultView) => void;
  onChangeSort: (sort: RepositorySort) => void;
  onOpenRepository: (repositoryId: number) => void;
}

const viewButtonClassName =
  "inline-flex min-h-9 items-center justify-center gap-2 rounded-md px-3 text-sm font-medium transition-colors";

const sortOptions: RepositorySort[] = [
  "default",
  "recently_starred",
  "recently_active",
  "star_count",
  "name",
  "ai_quality",
  "ai_risk",
];

export function RepositoryResults({
  repositories,
  total,
  view,
  sort,
  isLoading = false,
  errorMessage = null,
  onChangeView,
  onChangeSort,
  onOpenRepository,
}: RepositoryResultsProps) {
  const { t } = useTranslation();

  return (
    <section className="grid gap-4">
      <div className="flex flex-col gap-3 rounded-md border bg-card p-4 lg:flex-row lg:items-center lg:justify-between">
        <div>
          <p className="text-sm text-muted-foreground">{t("browse.results.totalLabel")}</p>
          <p className="text-2xl font-semibold">{t("browse.results.total", { count: total })}</p>
        </div>

        <div className="flex flex-wrap items-center gap-3">
          <label className="flex items-center gap-2 text-sm">
            <ListFilter className="h-4 w-4 text-muted-foreground" />
            <span className="text-muted-foreground">{t("browse.results.sort")}</span>
            <select
              aria-label={t("browse.results.sort")}
              className="min-h-9 rounded-md border bg-background px-3 text-sm"
              onChange={(event) => onChangeSort(event.target.value as RepositorySort)}
              value={sort}
            >
              {sortOptions.map((option) => (
                <option key={option} value={option}>
                  {t(`browse.sort.${sortKey(option)}`)}
                </option>
              ))}
            </select>
          </label>

          <div className="inline-flex rounded-md border bg-muted/30 p-1">
            <button
              aria-pressed={view === "table"}
              className={`${viewButtonClassName} ${
                view === "table" ? "bg-background shadow-sm" : "text-muted-foreground"
              }`}
              onClick={() => onChangeView("table")}
              type="button"
            >
              <Table2 className="h-4 w-4" />
              <span>{t("browse.results.tableView")}</span>
            </button>
            <button
              aria-pressed={view === "card"}
              className={`${viewButtonClassName} ${
                view === "card" ? "bg-background shadow-sm" : "text-muted-foreground"
              }`}
              onClick={() => onChangeView("card")}
              type="button"
            >
              <LayoutGrid className="h-4 w-4" />
              <span>{t("browse.results.cardView")}</span>
            </button>
          </div>
        </div>
      </div>

      {isLoading ? (
        <p aria-live="polite" className="rounded-md border p-4 text-sm text-muted-foreground">
          {t("browse.results.loading")}
        </p>
      ) : errorMessage ? (
        <p
          aria-live="polite"
          className="break-words rounded-md border border-destructive/50 p-4 text-sm text-muted-foreground"
        >
          {errorMessage}
        </p>
      ) : repositories.length === 0 ? (
        <div aria-live="polite" className="rounded-md border p-6">
          <h3 className="text-lg font-semibold">{t("browse.results.emptyTitle")}</h3>
          <p className="mt-2 text-sm text-muted-foreground">
            {t("browse.results.emptyDescription")}
          </p>
        </div>
      ) : view === "table" ? (
        <RepositoryTable repositories={repositories} onOpenRepository={onOpenRepository} />
      ) : (
        <RepositoryCardGrid repositories={repositories} onOpenRepository={onOpenRepository} />
      )}
    </section>
  );
}

function sortKey(sort: RepositorySort): string {
  return sort.replace(/_([a-z])/g, (_, letter: string) => letter.toUpperCase());
}
