import { Brain, Search } from "lucide-react";
import { FormEvent, useState } from "react";
import { useTranslation } from "react-i18next";

import type { AiFinderCandidate, AiFinderInput, AiFinderPayload } from "../types";

interface AiFinderPanelProps {
  isRuntimeAvailable: boolean;
  onRunFinder: (input: AiFinderInput) => Promise<AiFinderPayload>;
  onSelectCandidate: (repositoryId: number) => void;
}

export function AiFinderPanel({
  isRuntimeAvailable,
  onRunFinder,
  onSelectCandidate,
}: AiFinderPanelProps) {
  const { t } = useTranslation();
  const [query, setQuery] = useState("");
  const [clarificationQuestion, setClarificationQuestion] = useState<string | null>(null);
  const [clarificationAnswer, setClarificationAnswer] = useState("");
  const [candidates, setCandidates] = useState<AiFinderCandidate[]>([]);
  const [hasSearched, setHasSearched] = useState(false);
  const [isLoading, setIsLoading] = useState(false);
  const [errorMessage, setErrorMessage] = useState<string | null>(null);

  async function handleQuerySubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const trimmedQuery = query.trim();

    if (!trimmedQuery) {
      setErrorMessage(t("finder.validation.queryRequired"));
      return;
    }

    await runFinder({ query: trimmedQuery });
  }

  async function handleClarificationSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const trimmedQuery = query.trim();
    const trimmedAnswer = clarificationAnswer.trim();

    if (!trimmedAnswer) {
      setErrorMessage(t("finder.validation.clarificationRequired"));
      return;
    }

    await runFinder({
      query: trimmedQuery,
      clarification_answer: trimmedAnswer,
    });
  }

  async function runFinder(input: AiFinderInput) {
    if (!isRuntimeAvailable) {
      setErrorMessage(t("finder.runtimeUnavailable"));
      return;
    }

    setHasSearched(true);
    setIsLoading(true);
    setErrorMessage(null);

    try {
      const payload = await onRunFinder(input);
      if (payload.needs_clarification && payload.clarification_question) {
        setClarificationQuestion(payload.clarification_question);
        setClarificationAnswer("");
        setCandidates([]);
        return;
      }

      setClarificationQuestion(null);
      setCandidates(payload.candidates);
    } catch (error) {
      setClarificationQuestion(null);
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
              disabled={isLoading || !isRuntimeAvailable}
              type="submit"
            >
              <Search className="h-4 w-4" />
              <span>{isLoading ? t("finder.query.loading") : t("finder.query.submit")}</span>
            </button>
            {!isRuntimeAvailable ? (
              <span className="text-sm text-muted-foreground">{t("finder.runtimeUnavailable")}</span>
            ) : null}
          </div>
        </form>
      </div>

      {clarificationQuestion ? (
        <section className="rounded-md border bg-card p-4">
          <h2 className="text-lg font-semibold">{t("finder.clarification.title")}</h2>
          <p className="mt-2 text-sm text-muted-foreground">{clarificationQuestion}</p>
          <form className="mt-4 grid gap-3" onSubmit={handleClarificationSubmit}>
            <label className="grid gap-2 text-sm">
              <span className="font-medium">{t("finder.clarification.answerLabel")}</span>
              <input
                aria-label={t("finder.clarification.answerLabel")}
                className="min-h-10 rounded-md border bg-background px-3 text-sm outline-none focus-visible:ring-2 focus-visible:ring-ring"
                disabled={isLoading}
                onChange={(event) => setClarificationAnswer(event.target.value)}
                value={clarificationAnswer}
              />
            </label>
            <button
              className="inline-flex min-h-10 w-fit items-center gap-2 rounded-md bg-primary px-4 text-sm font-medium text-primary-foreground disabled:cursor-not-allowed disabled:opacity-60"
              disabled={isLoading}
              type="submit"
            >
              <Brain className="h-4 w-4" />
              <span>{t("finder.clarification.submit")}</span>
            </button>
          </form>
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
      ) : hasSearched && candidates.length === 0 && !clarificationQuestion ? (
        <section aria-live="polite" className="rounded-md border p-6">
          <h2 className="text-lg font-semibold">{t("finder.results.emptyTitle")}</h2>
          <p className="mt-2 text-sm text-muted-foreground">
            {t("finder.results.emptyDescription")}
          </p>
        </section>
      ) : candidates.length > 0 ? (
        <section className="grid gap-3">
          <div className="rounded-md border bg-card p-4">
            <p className="text-sm text-muted-foreground">{t("finder.results.totalLabel")}</p>
            <p className="text-2xl font-semibold">
              {t("finder.results.total", { count: candidates.length })}
            </p>
          </div>
          <ul className="grid gap-3 lg:grid-cols-2" aria-label={t("finder.results.listLabel")}>
            {candidates.map((candidate) => (
              <CandidateCard
                candidate={candidate}
                key={candidate.id}
                onSelectCandidate={onSelectCandidate}
              />
            ))}
          </ul>
        </section>
      ) : null}
    </section>
  );
}

function CandidateCard({
  candidate,
  onSelectCandidate,
}: {
  candidate: AiFinderCandidate;
  onSelectCandidate: (repositoryId: number) => void;
}) {
  const { t } = useTranslation();

  return (
    <li>
      <article className="h-full rounded-md border bg-card p-4 shadow-sm">
        <div className="flex items-start justify-between gap-3">
          <div className="min-w-0">
            <h2 className="break-all text-lg font-semibold">{candidate.full_name}</h2>
            <p className="mt-1 break-words text-sm text-muted-foreground">
              {candidate.description ?? t("browse.repository.noDescription")}
            </p>
          </div>
          <span className="shrink-0 rounded-md border px-2 py-1 text-xs font-medium">
            {t("finder.candidate.score", { score: formatScore(candidate.score) })}
          </span>
        </div>

        {candidate.ai_summary_snippet ? (
          <p className="mt-3 break-words rounded-md bg-muted/40 px-3 py-2 text-sm">
            {candidate.ai_summary_snippet}
          </p>
        ) : null}

        <div className="mt-4 flex flex-wrap gap-2">
          {candidate.primary_language ? (
            <span className="rounded-md border px-2 py-1 text-xs">
              {candidate.primary_language}
            </span>
          ) : null}
          {candidate.topics.slice(0, 5).map((topic) => (
            <span className="rounded-md border px-2 py-1 text-xs" key={topic}>
              {topic}
            </span>
          ))}
        </div>

        <section className="mt-4">
          <h3 className="text-sm font-medium">{t("finder.candidate.matchReasons")}</h3>
          {candidate.match_reasons.length > 0 ? (
            <ul className="mt-2 grid gap-1 text-sm text-muted-foreground">
              {candidate.match_reasons.map((reason) => (
                <li className="break-words" key={reason}>
                  {reason}
                </li>
              ))}
            </ul>
          ) : (
            <p className="mt-2 text-sm text-muted-foreground">
              {t("finder.candidate.noMatchReasons")}
            </p>
          )}
        </section>

        <button
          className="mt-4 inline-flex min-h-10 items-center rounded-md border px-3 text-sm font-medium hover:bg-muted"
          onClick={() => onSelectCandidate(candidate.id)}
          type="button"
        >
          {t("finder.candidate.open", { name: candidate.full_name })}
        </button>
      </article>
    </li>
  );
}

function formatScore(value: number): string {
  const normalized = value <= 1 ? value * 100 : value;
  return `${Math.round(normalized)}%`;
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
