import type { SearchResultItem } from "../types";
import { useTranslation } from "react-i18next";

export function SearchResults({ results }: { results: SearchResultItem[] }) {
  const { t } = useTranslation();

  const matchSourceLabels: Record<SearchResultItem["matchSource"], string> = {
    repo_analysis_summary: t("search.matchSource.repoAnalysisSummary"),
    repo_readme_summary: t("search.matchSource.repoReadmeSummary"),
    collection_summary: t("search.matchSource.collectionSummary"),
  };
  const entityTypeLabels: Record<SearchResultItem["entityType"], string> = {
    repository: t("search.entityType.repository"),
    collection: t("search.entityType.collection"),
  };

  if (results.length === 0) {
    return <p className="text-sm text-muted-foreground">{t("search.empty")}</p>;
  }

  return (
    <section className="grid gap-3">
      {results.map((result) => (
        <article key={result.id} className="rounded-md border p-4">
          <div className="flex items-start justify-between gap-4">
            <div>
              <p className="text-xs uppercase text-muted-foreground">{entityTypeLabels[result.entityType]}</p>
              <h3 className="text-lg font-semibold">{result.title}</h3>
            </div>
            <span className="rounded-md border px-2 py-1 text-xs">{matchSourceLabels[result.matchSource]}</span>
          </div>
          <p className="mt-2 text-sm text-muted-foreground">{result.summary}</p>
        </article>
      ))}
    </section>
  );
}
