import { CollectionCard } from "./CollectionCard";
import type { CollectionSummary } from "../types";

export function CollectionGallery({
  collections,
  isAnalyzing,
}: {
  collections: CollectionSummary[];
  isAnalyzing: boolean;
}) {
  if (collections.length === 0) {
    return (
      <section className="rounded-md border p-6">
        <h2 className="text-xl font-semibold">Generating AI collections</h2>
        <p className="mt-2 text-sm text-muted-foreground">
          StarTools is syncing repositories and preparing AI-generated knowledge groups.
        </p>
      </section>
    );
  }

  return (
    <section>
      <div className="mb-4 flex items-end justify-between gap-4">
        <div>
          <h2 className="text-xl font-semibold">AI Collections</h2>
          <p className="text-sm text-muted-foreground">
            {isAnalyzing
              ? "Collections will update as analysis continues."
              : "Generated from your starred repositories."}
          </p>
        </div>
      </div>
      <div className="grid gap-4 md:grid-cols-2 xl:grid-cols-3">
        {collections.map((collection) => (
          <CollectionCard key={collection.id} collection={collection} />
        ))}
      </div>
    </section>
  );
}
