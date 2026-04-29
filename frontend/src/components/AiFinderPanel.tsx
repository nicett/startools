import { ArrowUpRight, Search } from "lucide-react";
import { FormEvent, useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";

import { normalizeLocale } from "../i18n/locale";
import type {
  AiFinderCandidate,
  AiFinderInput,
  AiFinderPayload,
  AiFinderReasonGroup,
  EmbeddingSearchPayload,
  VectorIndexStatus,
} from "../types";

interface AiFinderPanelProps {
  embeddingConfigured: boolean;
  localEmbeddingReady?: boolean;
  localEmbeddingSelected?: boolean;
  activeEmbeddingModel?: string | null;
  embeddingSearch?: EmbeddingSearchPayload;
  vectorIndexStatus?: VectorIndexStatus;
  vectorIndexLabel?: string;
  isRuntimeAvailable: boolean;
  repositoryCount: number;
  onRunFinder: (input: AiFinderInput) => Promise<AiFinderPayload>;
  onSelectCandidate: (repositoryId: number) => void;
}

export function AiFinderPanel({
  embeddingConfigured,
  localEmbeddingReady = false,
  localEmbeddingSelected = false,
  activeEmbeddingModel = null,
  embeddingSearch,
  vectorIndexStatus = "ready",
  vectorIndexLabel,
  isRuntimeAvailable,
  repositoryCount,
  onRunFinder,
  onSelectCandidate,
}: AiFinderPanelProps) {
  const { t, i18n } = useTranslation();
  const [query, setQuery] = useState("");
  const [candidates, setCandidates] = useState<AiFinderCandidate[]>([]);
  const [selectedCandidateId, setSelectedCandidateId] = useState<number | null>(null);
  const [searchMode, setSearchMode] = useState<string | null>(null);
  const [showFallbackExpansionNote, setShowFallbackExpansionNote] = useState(false);
  const [hasSearched, setHasSearched] = useState(false);
  const [isLoading, setIsLoading] = useState(false);
  const [errorMessage, setErrorMessage] = useState<string | null>(null);

  useEffect(() => {
    if (candidates.length === 0) {
      setSelectedCandidateId(null);
      return;
    }

    setSelectedCandidateId((current) =>
      current !== null && candidates.some((candidate) => candidate.id === current)
        ? current
        : candidates[0].id,
    );
  }, [candidates]);

  const selectedCandidate = useMemo(
    () => candidates.find((candidate) => candidate.id === selectedCandidateId) ?? null,
    [candidates, selectedCandidateId],
  );

  const embeddingReady = embeddingConfigured && (!localEmbeddingSelected || localEmbeddingReady);
  const vectorIndexStatusReady = vectorIndexStatus === "ready" || vectorIndexStatus === "completed";
  const hasSearchableVectorIndex = Boolean(activeEmbeddingModel) || vectorIndexStatusReady;
  const legacySemanticReady = embeddingReady && hasSearchableVectorIndex;
  const semanticReady = embeddingSearch?.active_search_available ?? legacySemanticReady;
  const unavailableReason =
    embeddingSearch?.search_unavailable_reason ??
    (embeddingReady && !hasSearchableVectorIndex ? "active_index_unavailable" : null);
  const activeModelLabel = embeddingSearch?.search_model ?? activeEmbeddingModel;
  const shouldShowVectorIndexNotice = isRuntimeAvailable && !semanticReady;
  const searchDisabled = isLoading || !isRuntimeAvailable || !semanticReady;
  const effectiveSearchMode = searchMode ?? (semanticReady ? "semantic" : "basic");
  const shouldShowNoStars =
    isRuntimeAvailable && repositoryCount === 0 && !isLoading && errorMessage === null;
  const shouldShowLocalModelInstallGuidance =
    isRuntimeAvailable &&
    repositoryCount > 0 &&
    localEmbeddingSelected &&
    !localEmbeddingReady &&
    !isLoading &&
    errorMessage === null;

  async function handleQuerySubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const trimmedQuery = query.trim();

    if (!trimmedQuery) {
      setErrorMessage(t("finder.validation.queryRequired"));
      return;
    }

    if (!isRuntimeAvailable) {
      setErrorMessage(t("finder.runtimeUnavailable"));
      return;
    }

    if (!semanticReady) {
      setErrorMessage(
        t(`finder.embeddingUnavailableReason.${unavailableReason ?? "active_index_unavailable"}`),
      );
      return;
    }

    setHasSearched(true);
    setIsLoading(true);
    setErrorMessage(null);
    setShowFallbackExpansionNote(false);

    try {
      const payload = await onRunFinder({
        query: trimmedQuery,
        locale: normalizeLocale(i18n.language),
      });
      setSearchMode(payload.search_mode);
      setShowFallbackExpansionNote(
        Boolean(payload.query_expansion_used) && payload.primary_path_locale === "zh-CN",
      );
      setCandidates(payload.candidates);
    } catch (error) {
      setCandidates([]);
      setErrorMessage(getErrorMessage(error));
    } finally {
      setIsLoading(false);
    }
  }

  return (
    <section className="grid gap-4">
      <div className="rounded-md border bg-card p-4">
        <form className="grid gap-3" onSubmit={handleQuerySubmit}>
          <label className="grid gap-2 text-sm">
            <span className="font-medium">{t("finder.query.label")}</span>
            <textarea
              aria-label={t("finder.query.label")}
              className="min-h-28 resize-y rounded-md border bg-background px-3 py-2 text-sm outline-none focus-visible:ring-2 focus-visible:ring-ring"
              disabled={isLoading}
              onChange={(event) => setQuery(event.target.value)}
              placeholder={t("finder.query.placeholder")}
              value={query}
            />
          </label>

          <div className="flex flex-wrap items-center gap-3">
            <button
              className="inline-flex min-h-10 items-center gap-2 rounded-md bg-primary px-4 text-sm font-medium text-primary-foreground disabled:cursor-not-allowed disabled:opacity-60"
              disabled={searchDisabled}
              type="submit"
            >
              <Search className="h-4 w-4" />
              <span>{isLoading ? t("finder.query.loading") : t("finder.query.submit")}</span>
            </button>
            {!isRuntimeAvailable ? (
              <span className="text-sm text-muted-foreground">{t("finder.runtimeUnavailable")}</span>
            ) : null}
            {shouldShowVectorIndexNotice ? (
              <span className="text-sm text-muted-foreground">
                {embeddingSearch
                  ? t("finder.aiSearchUnavailable", {
                      reason: t(
                        `finder.embeddingUnavailableReason.${unavailableReason ?? "active_index_unavailable"}`,
                      ),
                    })
                  : t("finder.vectorIndexBlocked", {
                      status: t(`finder.vectorIndexStatus.${vectorIndexStatus}`, {
                        defaultValue: vectorIndexStatus,
                      }),
                      progress: vectorIndexLabel ?? "",
                    })}
              </span>
            ) : null}
          </div>
        </form>

        {isRuntimeAvailable && repositoryCount > 0 ? (
          <SearchModeBanner
            mode={effectiveSearchMode}
            showLocalModelInstallGuidance={shouldShowLocalModelInstallGuidance}
            activeModelLabel={activeModelLabel}
          />
        ) : null}
      </div>

      {shouldShowNoStars ? (
        <section className="rounded-md border p-6">
          <h2 className="text-lg font-semibold">{t("finder.empty.noStarsTitle")}</h2>
          <p className="mt-2 text-sm text-muted-foreground">
            {t("finder.empty.noStarsDescription")}
          </p>
        </section>
      ) : null}

      {isLoading ? (
        <p aria-live="polite" className="rounded-md border p-4 text-sm text-muted-foreground">
          {t("finder.results.loading")}
        </p>
      ) : errorMessage ? (
        <p
          aria-live="polite"
          className="break-words rounded-md border border-destructive/50 p-4 text-sm text-muted-foreground"
        >
          {errorMessage}
        </p>
      ) : hasSearched && candidates.length === 0 && !shouldShowNoStars ? (
        <section aria-live="polite" className="rounded-md border p-6">
          <h2 className="text-lg font-semibold">{t("finder.results.emptyTitle")}</h2>
          <p className="mt-2 text-sm text-muted-foreground">
            {t("finder.results.emptyDescription")}
          </p>
          <ul className="mt-3 grid gap-1 text-sm text-muted-foreground">
            <li>{t("finder.results.rewriteHintUseCase")}</li>
            <li>{t("finder.results.rewriteHintStack")}</li>
            <li>{t("finder.results.rewriteHintKeyword")}</li>
          </ul>
        </section>
      ) : selectedCandidate ? (
        <section className="grid gap-4">
          {showFallbackExpansionNote ? (
            <p className="rounded-md border bg-muted/30 px-3 py-2 text-sm text-muted-foreground">
              {t("finder.fallbackExpansionUsed")}
            </p>
          ) : null}
          <div className="grid gap-4 xl:grid-cols-[minmax(0,0.92fr)_minmax(0,1.08fr)]">
          <aside className="rounded-md border bg-card p-4">
            <div className="flex items-end justify-between gap-3">
              <div>
                <p className="text-sm text-muted-foreground">{t("finder.results.totalLabel")}</p>
                <p className="text-2xl font-semibold">
                  {t("finder.results.total", { count: candidates.length })}
                </p>
              </div>
              <span className="rounded-md border px-2 py-1 text-xs font-medium text-muted-foreground">
                {t(`finder.searchMode.${effectiveSearchMode}`, {
                  defaultValue: effectiveSearchMode,
                })}
              </span>
            </div>

            <ul
              aria-label={t("finder.results.listLabel")}
              className="mt-4 grid gap-3"
            >
              {candidates.map((candidate) => (
                <li key={candidate.id}>
                  <button
                    aria-pressed={candidate.id === selectedCandidate.id}
                    className={`grid w-full gap-2 rounded-md border p-3 text-left transition-colors ${
                      candidate.id === selectedCandidate.id
                        ? "border-primary bg-muted/40"
                        : "hover:bg-muted/40"
                    }`}
                    onClick={() => setSelectedCandidateId(candidate.id)}
                    type="button"
                  >
                    <div className="flex items-start justify-between gap-3">
                      <div className="min-w-0">
                        <p className="break-all font-medium">{candidate.full_name}</p>
                        <p className="mt-1 line-clamp-2 text-sm text-muted-foreground">
                          {candidate.description ?? t("browse.repository.noDescription")}
                        </p>
                      </div>
                      <span className="shrink-0 rounded-md border px-2 py-1 text-xs font-medium">
                        {t("finder.candidate.score", { score: formatScore(candidate.score) })}
                      </span>
                    </div>
                    <p className="text-sm font-medium text-foreground/90">
                      {candidate.primary_reason}
                    </p>
                    <div className="flex flex-wrap gap-2 text-xs text-muted-foreground">
                      {candidate.primary_language ? (
                        <span className="rounded-md border px-2 py-1">
                          {candidate.primary_language}
                        </span>
                      ) : null}
                      {candidate.topics.slice(0, 3).map((topic) => (
                        <span className="rounded-md border px-2 py-1" key={topic}>
                          {topic}
                        </span>
                      ))}
                    </div>
                  </button>
                </li>
              ))}
            </ul>
          </aside>

          <EvidencePanel
            candidate={selectedCandidate}
            onSelectCandidate={onSelectCandidate}
          />
          </div>
        </section>
      ) : null}
    </section>
  );
}

function SearchModeBanner({
  mode,
  showLocalModelInstallGuidance = false,
  activeModelLabel = null,
}: {
  mode: string;
  showLocalModelInstallGuidance?: boolean;
  activeModelLabel?: string | null;
}) {
  const { t } = useTranslation();

  return (
    <div className="mt-4 rounded-md border bg-muted/30 px-3 py-2">
      <p className="text-sm font-medium">
        {t(`finder.searchMode.${mode}`, { defaultValue: mode })}
      </p>
      <p className="mt-1 text-sm text-muted-foreground">
        {t(`finder.searchMode.${mode}Description`, {
          defaultValue: t("finder.searchMode.basicDescription"),
          model: activeModelLabel ?? "",
        })}
      </p>
      {showLocalModelInstallGuidance ? (
        <p className="mt-1 text-sm text-muted-foreground">{t("finder.localModelRequired")}</p>
      ) : null}
    </div>
  );
}

function EvidencePanel({
  candidate,
  onSelectCandidate,
}: {
  candidate: AiFinderCandidate;
  onSelectCandidate: (repositoryId: number) => void;
}) {
  const { t } = useTranslation();

  return (
    <article className="rounded-md border bg-card p-4 shadow-sm">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div className="min-w-0">
          <p className="text-sm text-muted-foreground">{t("finder.evidence.selectedLabel")}</p>
          <h2 className="break-all text-xl font-semibold">{candidate.full_name}</h2>
          <p className="mt-2 break-words text-sm text-muted-foreground">
            {candidate.description ?? t("browse.repository.noDescription")}
          </p>
        </div>
        <button
          className="inline-flex min-h-10 shrink-0 items-center gap-2 rounded-md border px-3 text-sm font-medium hover:bg-muted"
          onClick={() => onSelectCandidate(candidate.id)}
          type="button"
        >
          <ArrowUpRight className="h-4 w-4" />
          <span>{t("finder.candidate.open")}</span>
        </button>
      </div>

      <div className="mt-4 grid gap-3 sm:grid-cols-2">
        <EvidenceField
          label={t("finder.evidence.fields.language")}
          value={candidate.primary_language ?? t("browse.repository.unknown")}
        />
        <EvidenceField
          label={t("finder.evidence.fields.status")}
          value={candidate.analysis_status}
        />
        <EvidenceField
          label={t("finder.evidence.fields.starredAt")}
          value={formatDate(candidate.starred_at, t("browse.repository.unknown"))}
        />
        <EvidenceField
          label={t("finder.evidence.fields.lastActive")}
          value={formatDate(candidate.pushed_at, t("browse.repository.unknown"))}
        />
      </div>

      <section className="mt-4">
        <h3 className="text-sm font-medium">{t("finder.evidence.fields.topics")}</h3>
        <div className="mt-2 flex flex-wrap gap-2">
          {candidate.topics.length > 0 ? (
            candidate.topics.map((topic) => (
              <span className="rounded-md border px-2 py-1 text-xs" key={topic}>
                {topic}
              </span>
            ))
          ) : (
            <span className="text-sm text-muted-foreground">{t("browse.repository.none")}</span>
          )}
        </div>
      </section>

      {candidate.ai_summary_snippet ? (
        <section className="mt-4">
          <h3 className="text-sm font-medium">{t("finder.evidence.fields.summary")}</h3>
          <p className="mt-2 rounded-md bg-muted/40 px-3 py-2 text-sm">
            {candidate.ai_summary_snippet}
          </p>
        </section>
      ) : null}

      <section className="mt-4">
        <h3 className="text-sm font-medium">{t("finder.evidence.title")}</h3>
        <div className="mt-3 grid gap-3">
          {candidate.reason_groups.map((group) => (
            <EvidenceReasonGroup group={group} key={group.kind} />
          ))}
        </div>
      </section>
    </article>
  );
}

function EvidenceReasonGroup({ group }: { group: AiFinderReasonGroup }) {
  const { t } = useTranslation();
  const label = t(`finder.evidence.groups.${group.kind}`, {
    defaultValue: group.kind,
  });

  return (
    <section className="rounded-md border p-3">
      <h4 className="text-sm font-medium">{label}</h4>
      <ul className="mt-2 grid gap-1 text-sm text-muted-foreground">
        {group.reasons.map((reason) => (
          <li className="break-words" key={reason}>
            {reason}
          </li>
        ))}
      </ul>
    </section>
  );
}

function EvidenceField({ label, value }: { label: string; value: string }) {
  return (
    <div className="rounded-md border p-3">
      <p className="text-xs uppercase tracking-wide text-muted-foreground">{label}</p>
      <p className="mt-1 break-words text-sm font-medium">{value}</p>
    </div>
  );
}

function formatScore(value: number): string {
  const normalized = value <= 1 ? value * 100 : value;
  return `${Math.round(normalized)}%`;
}

function formatDate(value: string | null, fallback: string): string {
  if (!value) {
    return fallback;
  }

  return value.slice(0, 10);
}

function getErrorMessage(error: unknown): string {
  if (typeof error === "object" && error !== null && "message" in error) {
    const message = Reflect.get(error, "message");
    if (typeof message === "string" && message.trim().length > 0) {
      return message;
    }
  }

  return "An unexpected error occurred.";
}
