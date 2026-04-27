import { useState } from "react";
import { useTranslation } from "react-i18next";

import { normalizeLocale } from "../i18n/locale";
import { formatUnixTimestamp, formatUnixTimestampWithSeconds } from "../lib/formatters";
import type { SyncCenterPayload, SyncRun } from "../types";

interface SyncCenterProps {
  payload: SyncCenterPayload | null;
  isLoading: boolean;
  errorMessage: string | null;
  onRequestSync: () => void;
}

export function SyncCenter({
  payload,
  isLoading,
  errorMessage,
  onRequestSync,
}: SyncCenterProps) {
  const { i18n, t } = useTranslation();
  const currentLocale = normalizeLocale(i18n.language);
  const currentRun = payload?.current ?? null;
  const latestRun = payload?.latest ?? null;
  const historyRuns = payload?.history ?? [];
  const isSyncDisabled = isLoading || currentRun?.status === "running";

  return (
    <section className="grid gap-4">
      <header className="grid gap-3 rounded-lg border bg-card p-4">
        <div className="flex flex-wrap items-start justify-between gap-3">
          <div className="grid gap-1">
            <h2 className="text-xl font-semibold">{t("sync.title")}</h2>
            <p className="text-sm text-muted-foreground">{t("sync.description")}</p>
          </div>

          <button
            className="inline-flex min-h-9 items-center rounded-md border px-3 text-sm font-medium transition-colors hover:bg-muted disabled:cursor-not-allowed disabled:opacity-50"
            disabled={isSyncDisabled}
            onClick={onRequestSync}
            type="button"
          >
            {isLoading || currentRun?.status === "running"
              ? t("sync.requesting")
              : t("sync.requestSync")}
          </button>
        </div>

        {errorMessage ? <p className="text-sm text-destructive">{errorMessage}</p> : null}

        <div className="grid gap-3 md:grid-cols-2">
          <RunCard title={t("sync.current.title")} run={currentRun} t={t} locale={currentLocale} current />
          <RunDetails title={t("sync.latest.title")} run={latestRun} t={t} locale={currentLocale} />
        </div>
      </header>

      <section className="grid gap-3 rounded-lg border bg-card p-4">
        <div className="flex items-center justify-between gap-3">
          <h3 className="text-sm font-semibold uppercase tracking-wide text-muted-foreground">
            {t("sync.history.title")}
          </h3>
          <span className="text-xs text-muted-foreground">
            {t("sync.history.count", { count: historyRuns.length })}
          </span>
        </div>

        {historyRuns.length > 0 ? (
          <div className="grid gap-2">
            {historyRuns.map((run) => (
              <RunDetails
                key={run.id}
                title={t("sync.history.runLabel", { id: run.id })}
                run={run}
                t={t}
                locale={currentLocale}
              />
            ))}
          </div>
        ) : (
          <p className="text-sm text-muted-foreground">{t("sync.history.empty")}</p>
        )}
      </section>
    </section>
  );
}

function RunCard({
  title,
  run,
  t,
  locale,
  current = false,
}: {
  title: string;
  run: SyncRun | null;
  t: (key: string, values?: Record<string, number | string>) => string;
  locale: ReturnType<typeof normalizeLocale>;
  current?: boolean;
}) {
  return (
    <div className="grid gap-2 rounded-md border bg-background p-3">
      <div className="flex items-center justify-between gap-3">
        <p className="text-sm font-medium">{title}</p>
        {run ? <StatusPill run={run} t={t} current={current} /> : null}
      </div>
      {run ? (
        <dl className="grid gap-2 text-sm">
          <DetailRow label={t("sync.run.stage")} value={t(`sync.stages.${run.stage}`)} />
          <DetailRow
            label={t("sync.run.startedAt")}
            value={formatUnixTimestamp(run.started_at_ts, locale)}
          />
          <DetailRow
            label={t("sync.run.changes")}
            value={t("sync.run.changeCount", { count: run.changes.length })}
          />
          <DetailRow
            label={t("sync.run.repositories")}
            value={t("sync.run.repositorySummary", {
              upserted: run.repositories_upserted,
              removed: run.repositories_unstarred,
            })}
          />
          {run.error_message ? (
            <DetailRow label={t("sync.run.error")} value={run.error_message} danger />
          ) : null}
        </dl>
      ) : (
        <p className="text-sm text-muted-foreground">{t("sync.run.empty")}</p>
      )}
    </div>
  );
}

function RunDetails({
  title,
  run,
  t,
  locale,
}: {
  title: string;
  run: SyncRun | null;
  t: (key: string, values?: Record<string, number | string>) => string;
  locale: ReturnType<typeof normalizeLocale>;
}) {
  const [isOpen, setIsOpen] = useState(false);

  if (!run) {
    return (
      <div className="grid gap-2 rounded-md border bg-background p-3">
        <p className="text-sm font-medium">{title}</p>
        <p className="text-sm text-muted-foreground">{t("sync.run.empty")}</p>
      </div>
    );
  }

  return (
    <details
      className="group rounded-md border bg-background px-3 py-2"
      onToggle={(event) => setIsOpen(event.currentTarget.open)}
      open={isOpen}
    >
      <summary className="cursor-pointer list-none text-sm font-medium outline-none">
        <span className="flex flex-wrap items-center gap-2">
          <StatusPill run={run} t={t} />
          <span>{title}</span>
          <span className="text-muted-foreground">{t(`sync.stages.${run.stage}`)}</span>
          <span className="text-muted-foreground">{formatRunRange(run, locale, t)}</span>
        </span>
      </summary>

      {isOpen ? (
        <div className="mt-3 grid gap-3">
          <dl className="grid gap-2 text-sm md:grid-cols-3">
            <DetailRow
              label={t("sync.run.startedAt")}
              value={formatUnixTimestampWithSeconds(run.started_at_ts, locale)}
            />
            <DetailRow
              label={t("sync.run.finishedAt")}
              value={formatUnixTimestampWithSeconds(
                run.finished_at_ts,
                locale,
                t("sync.run.open"),
              )}
            />
            <DetailRow
              label={t("sync.run.error")}
              value={run.error_message ?? t("sync.run.noError")}
            />
          </dl>

          <div className="grid gap-2">
            <p className="text-xs font-semibold uppercase tracking-wide text-muted-foreground">
              {t("sync.changes.title")}
            </p>
            {run.changes.length > 0 ? (
              <ul className="grid gap-2">
                {run.changes.map((change) => (
                  <li key={`${run.id}-${change.github_id}`} className="rounded-md border px-3 py-2">
                    <p className="font-medium">{change.repository_full_name}</p>
                    <p className="text-xs text-muted-foreground">
                      {t(`sync.changeKinds.${change.change_kind}`)}
                    </p>
                    <p className="text-sm">{change.change_summary}</p>
                  </li>
                ))}
              </ul>
            ) : (
              <p className="text-sm text-muted-foreground">{t("sync.changes.empty")}</p>
            )}
          </div>
        </div>
      ) : null}
    </details>
  );
}

function formatRunRange(
  run: SyncRun,
  locale: ReturnType<typeof normalizeLocale>,
  t: (key: string, values?: Record<string, number | string>) => string,
) {
  const startedAt = formatUnixTimestampWithSeconds(run.started_at_ts, locale);
  const finishedAt = formatUnixTimestampWithSeconds(
    run.finished_at_ts,
    locale,
    t("sync.run.open"),
  );

  return `${startedAt} --- ${finishedAt}`;
}

function StatusPill({
  run,
  t,
  current = false,
}: {
  run: SyncRun;
  t: (key: string, values?: Record<string, number | string>) => string;
  current?: boolean;
}) {
  const tone =
    run.status === "running"
      ? "border-amber-500/30 bg-amber-500/10 text-amber-700"
      : run.status === "failed"
        ? "border-destructive/30 bg-destructive/10 text-destructive"
        : "border-emerald-500/30 bg-emerald-500/10 text-emerald-700";

  return (
    <span className={`inline-flex rounded-full border px-2 py-0.5 text-xs font-medium ${tone}`}>
      {current ? t("sync.current.badge") : t(`sync.statuses.${run.status}`)}
    </span>
  );
}

function DetailRow({
  label,
  value,
  danger = false,
}: {
  label: string;
  value: string;
  danger?: boolean;
}) {
  return (
    <div className="grid gap-1">
      <dt className="text-xs uppercase tracking-wide text-muted-foreground">{label}</dt>
      <dd className={danger ? "text-destructive" : "text-foreground"}>{value}</dd>
    </div>
  );
}
