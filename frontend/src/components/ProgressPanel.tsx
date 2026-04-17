import { formatTokens, formatUsd } from "../lib/format";

export function ProgressPanel({
  currentStage,
  totalTokens,
  estimatedCostUsd,
  failedTasksCount,
}: {
  currentStage: string;
  totalTokens: number;
  estimatedCostUsd: number;
  failedTasksCount: number;
}) {
  return (
    <dl className="grid gap-3 rounded-md border p-4 md:grid-cols-4">
      <div>
        <dt className="text-sm text-muted-foreground">Stage</dt>
        <dd>{currentStage}</dd>
      </div>
      <div>
        <dt className="text-sm text-muted-foreground">Tokens</dt>
        <dd>{formatTokens(totalTokens)}</dd>
      </div>
      <div>
        <dt className="text-sm text-muted-foreground">Estimated cost</dt>
        <dd>{formatUsd(estimatedCostUsd)}</dd>
      </div>
      <div>
        <dt className="text-sm text-muted-foreground">Failures</dt>
        <dd>{failedTasksCount}</dd>
      </div>
    </dl>
  );
}
