import type { CollectionSummary } from "../types";
import { useTranslation } from "react-i18next";

export function CollectionCard({ collection }: { collection: CollectionSummary }) {
  const { t } = useTranslation();

  return (
    <article className="rounded-md border bg-card p-4 shadow-sm">
      <div className="flex items-start justify-between gap-4">
        <div>
          <h3 className="text-lg font-semibold">{collection.title}</h3>
          <p className="mt-1 text-sm text-muted-foreground">{collection.description}</p>
        </div>
        <div className="text-right">
          <span className="block text-sm text-muted-foreground">
            {t("collections.repositoryCount", { count: collection.repositoryCount })}
          </span>
          <span className="mt-1 block text-xs text-muted-foreground">
            {t("collections.updatedAt", { date: collection.updatedAt })}
          </span>
        </div>
      </div>
      <ul aria-label={t("collections.coreTechnologies")} className="mt-4 flex flex-wrap gap-2">
        {collection.coreTechnologies.map((tech) => (
          <li key={tech} className="rounded-md border px-2 py-1 text-xs">
            {tech}
          </li>
        ))}
      </ul>
      <dl className="mt-4 grid grid-cols-2 gap-3 text-sm">
        <div>
          <dt className="text-muted-foreground">{t("collections.bestFor")}</dt>
          <dd>{collection.bestFor}</dd>
        </div>
        <div>
          <dt className="text-muted-foreground">{t("collections.risk")}</dt>
          <dd>{collection.riskSignal}</dd>
        </div>
      </dl>
    </article>
  );
}
