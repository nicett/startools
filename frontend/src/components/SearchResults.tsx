import type { SearchResultItem } from "../types";

const matchSourceLabels: Record<SearchResultItem["matchSource"], string> = {
  repo_analysis_summary: "AI analysis",
  repo_readme_summary: "README summary",
  collection_summary: "Collection summary",
};

export function SearchResults({ results }: { results: SearchResultItem[] }) {
  if (results.length === 0) {
    return <p className="text-sm text-muted-foreground">No semantic search results yet.</p>;
  }

  return (
    <section className="grid gap-3">
      {results.map((result) => (
        <article key={result.id} className="rounded-md border p-4">
          <div className="flex items-start justify-between gap-4">
            <div>
              <p className="text-xs uppercase text-muted-foreground">{result.entityType}</p>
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
