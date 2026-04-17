import { formatTokens, formatUsd } from "../lib/format";
import { useTranslation } from "react-i18next";

export function ProgressPanel({
  currentStage,
  repositoriesCount,
  totalTokens,
  estimatedCostUsd,
  failedTasksCount,
}: {
  currentStage: string;
  repositoriesCount: number;
  totalTokens: number;
  estimatedCostUsd: number;
  failedTasksCount: number;
}) {
  const { t } = useTranslation();

  return (
    <dl className="grid gap-3 rounded-md border p-4 md:grid-cols-5">
      <div>
        <dt className="text-sm text-muted-foreground">{t("progress.stage")}</dt>
        <dd>{currentStage}</dd>
      </div>
      <div>
        <dt className="text-sm text-muted-foreground">{t("progress.starredRepos")}</dt>
        <dd>{repositoriesCount}</dd>
      </div>
      <div>
        <dt className="text-sm text-muted-foreground">{t("progress.tokens")}</dt>
        <dd>{formatTokens(totalTokens)}</dd>
      </div>
      <div>
        <dt className="text-sm text-muted-foreground">{t("progress.estimatedCost")}</dt>
        <dd>{formatUsd(estimatedCostUsd)}</dd>
      </div>
      <div>
        <dt className="text-sm text-muted-foreground">{t("progress.failures")}</dt>
        <dd>{failedTasksCount}</dd>
      </div>
    </dl>
  );
}
