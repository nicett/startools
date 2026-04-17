import { CollectionCard } from "./CollectionCard";
import type { CollectionSummary } from "../types";
import { useTranslation } from "react-i18next";

export function CollectionGallery({
  collections,
  isAnalyzing,
}: {
  collections: CollectionSummary[];
  isAnalyzing: boolean;
}) {
  const { t } = useTranslation();

  if (collections.length === 0) {
    return (
      <section className="rounded-md border p-6">
        <h2 className="text-xl font-semibold">
          {isAnalyzing ? t("collections.generatingTitle") : t("collections.emptyTitle")}
        </h2>
        <p className="mt-2 text-sm text-muted-foreground">
          {isAnalyzing
            ? t("collections.generatingDescription")
            : t("collections.emptyDescription")}
        </p>
      </section>
    );
  }

  return (
    <section>
      <div className="mb-4 flex items-end justify-between gap-4">
        <div>
          <h2 className="text-xl font-semibold">{t("collections.title")}</h2>
          <p className="text-sm text-muted-foreground">
            {isAnalyzing
              ? t("collections.updatingDescription")
              : t("collections.readyDescription")}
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
