import { Archive, CheckCircle2, CircleDashed, X } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";

import type { RepositoryAnalysisStatus } from "../types";

type AnalysisStatusFilter = RepositoryAnalysisStatus | "all";

interface TopicIntentRecommendation {
  id: string;
  label: string;
  topics: string[];
  selected: boolean;
}

interface RepositoryFiltersProps {
  analysisStatus: AnalysisStatusFilter;
  availableLanguages: string[];
  availableTopics: string[];
  intentRecommendations: TopicIntentRecommendation[];
  selectedLanguages: string[];
  selectedTopics: string[];
  topicCounts: Record<string, number>;
  starredFrom: string;
  starredTo: string;
  pushedAfter: string;
  archivedOnly: boolean;
  topicSearchResetKey: number;
  onAnalysisStatusChange: (status: AnalysisStatusFilter) => void;
  onToggleLanguage: (language: string) => void;
  onToggleTopicIntent: (intentId: string) => void;
  onToggleTopic: (topic: string) => void;
  onStarredFromChange: (value: string) => void;
  onStarredToChange: (value: string) => void;
  onPushedAfterChange: (value: string) => void;
  onArchivedOnlyChange: (archivedOnly: boolean) => void;
}

const chipClassName =
  "inline-flex min-h-8 items-center justify-center rounded-md border px-3 text-xs font-medium transition-colors hover:bg-muted/40";
const activeChipClassName = "border-primary bg-primary text-primary-foreground hover:bg-primary/90";

export function RepositoryFilters({
  analysisStatus,
  availableLanguages,
  availableTopics,
  intentRecommendations,
  selectedLanguages,
  selectedTopics,
  topicCounts,
  starredFrom,
  starredTo,
  pushedAfter,
  archivedOnly,
  topicSearchResetKey,
  onAnalysisStatusChange,
  onToggleLanguage,
  onToggleTopicIntent,
  onToggleTopic,
  onStarredFromChange,
  onStarredToChange,
  onPushedAfterChange,
  onArchivedOnlyChange,
}: RepositoryFiltersProps) {
  const { t } = useTranslation();

  return (
    <section className="grid gap-4 rounded-md border bg-card p-4">
      <div className="grid gap-4 md:grid-cols-[minmax(180px,220px)_minmax(0,1fr)]">
        <label className="grid gap-1 text-sm">
          <span className="text-muted-foreground">{t("browse.filters.analysisStatus")}</span>
          <select
            aria-label={t("browse.filters.analysisStatus")}
            className="min-h-10 rounded-md border bg-background px-3 text-sm"
            onChange={(event) =>
              onAnalysisStatusChange(event.target.value as AnalysisStatusFilter)
            }
            value={analysisStatus}
          >
            <option value="all">{t("browse.analysisStatus.all")}</option>
            <option value="ready">{t("browse.analysisStatus.ready")}</option>
            <option value="pending">{t("browse.analysisStatus.pending")}</option>
          </select>
        </label>

        <label className="flex min-h-10 items-center gap-2 self-end text-sm">
          <input
            checked={archivedOnly}
            className="h-4 w-4"
            onChange={(event) => onArchivedOnlyChange(event.target.checked)}
            type="checkbox"
          />
          <Archive className="h-4 w-4 text-muted-foreground" />
          <span>{t("browse.filters.archivedOnly")}</span>
        </label>
      </div>

      <div className="grid gap-4 md:grid-cols-3">
        <DateFilterField
          label={t("browse.filters.starredFrom")}
          max={starredTo || undefined}
          onChange={onStarredFromChange}
          value={starredFrom}
        />
        <DateFilterField
          label={t("browse.filters.starredTo")}
          min={starredFrom || undefined}
          onChange={onStarredToChange}
          value={starredTo}
        />
        <DateFilterField
          label={t("browse.filters.pushedAfter")}
          onChange={onPushedAfterChange}
          value={pushedAfter}
        />
      </div>

      <FilterChipGroup
        emptyLabel={t("browse.filters.noLanguages")}
        label={t("browse.filters.languages")}
        options={availableLanguages}
        selectedOptions={selectedLanguages}
        onToggle={onToggleLanguage}
      />

      <SearchableTopicFilter
        emptyLabel={t("browse.filters.noTopics")}
        intentRecommendations={intentRecommendations}
        label={t("browse.filters.topics")}
        options={availableTopics}
        selectedOptions={selectedTopics}
        topicCounts={topicCounts}
        resetKey={topicSearchResetKey}
        onToggleIntent={onToggleTopicIntent}
        onToggle={onToggleTopic}
      />
    </section>
  );
}

function DateFilterField({
  label,
  max,
  min,
  onChange,
  value,
}: {
  label: string;
  max?: string;
  min?: string;
  onChange: (value: string) => void;
  value: string;
}) {
  return (
    <label className="grid gap-1 text-sm">
      <span className="text-muted-foreground">{label}</span>
      <input
        aria-label={label}
        className="min-h-10 rounded-md border bg-background px-3 text-sm"
        max={max}
        min={min}
        onChange={(event) => onChange(event.target.value)}
        type="date"
        value={value}
      />
    </label>
  );
}

function FilterChipGroup({
  emptyLabel,
  label,
  options,
  selectedOptions,
  onToggle,
}: {
  emptyLabel: string;
  label: string;
  options: string[];
  selectedOptions: string[];
  onToggle: (value: string) => void;
}) {
  return (
    <div className="grid gap-2">
      <p className="text-sm text-muted-foreground">{label}</p>
      {options.length > 0 ? (
        <div className="flex flex-wrap gap-2">
          {options.map((option) => {
            const selected = selectedOptions.includes(option);
            return (
              <button
                aria-pressed={selected}
                className={`${chipClassName} ${selected ? activeChipClassName : ""}`}
                key={option}
                onClick={() => onToggle(option)}
                type="button"
              >
                {selected ? (
                  <CheckCircle2 className="mr-1 h-3.5 w-3.5" />
                ) : (
                  <CircleDashed className="mr-1 h-3.5 w-3.5" />
                )}
                <span>{option}</span>
                {selected ? <X className="ml-1 h-3.5 w-3.5" /> : null}
              </button>
            );
          })}
        </div>
      ) : (
        <p className="text-sm text-muted-foreground">{emptyLabel}</p>
      )}
    </div>
  );
}

function SearchableTopicFilter({
  emptyLabel,
  intentRecommendations,
  label,
  options,
  resetKey,
  selectedOptions,
  topicCounts,
  onToggleIntent,
  onToggle,
}: {
  emptyLabel: string;
  intentRecommendations: TopicIntentRecommendation[];
  label: string;
  options: string[];
  resetKey: number;
  selectedOptions: string[];
  topicCounts: Record<string, number>;
  onToggleIntent: (intentId: string) => void;
  onToggle: (value: string) => void;
}) {
  const { t } = useTranslation();
  const [query, setQuery] = useState("");
  const normalizedQuery = query.trim().toLowerCase();

  useEffect(() => {
    setQuery("");
  }, [resetKey]);

  const directMatches = useMemo(() => {
    if (!normalizedQuery) {
      return [];
    }

    return options
      .filter((option) => option.toLowerCase().includes(normalizedQuery))
      .slice(0, 20);
  }, [normalizedQuery, options]);
  const assistedMatches = useMemo(
    () => collectAssistedTopicMatches(normalizedQuery, options),
    [normalizedQuery, options],
  );

  return (
    <div className="grid gap-2">
      <p className="text-sm text-muted-foreground">{label}</p>
      {!normalizedQuery && intentRecommendations.length > 0 ? (
        <div className="grid gap-2">
          <p className="text-xs font-semibold uppercase tracking-wide text-muted-foreground">
            {t("browse.filters.recommendedFilters")}
          </p>
          <div className="flex flex-wrap gap-2">
            {intentRecommendations.map((recommendation) => (
              <button
                aria-pressed={recommendation.selected}
                className={`${chipClassName} ${recommendation.selected ? activeChipClassName : ""}`}
                key={recommendation.id}
                onClick={() => onToggleIntent(recommendation.id)}
                type="button"
              >
                {recommendation.selected ? (
                  <CheckCircle2 className="mr-1 h-3.5 w-3.5" />
                ) : (
                  <CircleDashed className="mr-1 h-3.5 w-3.5" />
                )}
                <span>{recommendation.label}</span>
              </button>
            ))}
          </div>
        </div>
      ) : null}
      <input
        aria-label={t("browse.filters.topicSearch")}
        className="min-h-10 rounded-md border bg-background px-3 text-sm"
        onChange={(event) => setQuery(event.target.value)}
        placeholder={t("browse.filters.topicSearchPlaceholder")}
        type="search"
        value={query}
      />
      {selectedOptions.length > 0 ? (
        <div className="flex flex-wrap gap-2">
          {selectedOptions.map((option) => (
            <button
              aria-label={t("browse.activeFilters.removeTopic", { value: option })}
              aria-pressed="true"
              className={`${chipClassName} ${activeChipClassName}`}
              key={option}
              onClick={() => onToggle(option)}
              type="button"
            >
              <CheckCircle2 className="mr-1 h-3.5 w-3.5" />
              <span>{option}</span>
              <X className="ml-1 h-3.5 w-3.5" />
            </button>
          ))}
        </div>
      ) : null}
      {normalizedQuery ? (
        directMatches.length > 0 || assistedMatches.length > 0 ? (
          <div className="grid gap-2">
            {assistedMatches.length > 0 ? (
              <div className="grid gap-2">
                <p className="text-xs font-semibold uppercase tracking-wide text-muted-foreground">
                  {t("browse.filters.helpfulMatches")}
                </p>
                <div className="flex flex-wrap gap-2">
                  {assistedMatches.map((option) => {
                    const selected = selectedOptions.includes(option);
                    return (
                      <button
                        aria-pressed={selected}
                        className={`${chipClassName} ${selected ? activeChipClassName : ""}`}
                        key={`assisted-${option}`}
                        onClick={() => onToggle(option)}
                        type="button"
                      >
                        {selected ? (
                          <CheckCircle2 className="mr-1 h-3.5 w-3.5" />
                        ) : (
                          <CircleDashed className="mr-1 h-3.5 w-3.5" />
                        )}
                        <span>{option}</span>
                        <TopicCountBadge count={topicCounts[option]} />
                      </button>
                    );
                  })}
                </div>
              </div>
            ) : null}
            {directMatches.length > 0 ? (
              <div aria-label={t("browse.filters.topicMatches")} className="flex flex-wrap gap-2">
                {directMatches.map((option) => {
                  const selected = selectedOptions.includes(option);
                  return (
                    <button
                      aria-pressed={selected}
                      className={`${chipClassName} ${selected ? activeChipClassName : ""}`}
                      key={option}
                      onClick={() => onToggle(option)}
                      type="button"
                    >
                      {selected ? (
                        <CheckCircle2 className="mr-1 h-3.5 w-3.5" />
                      ) : (
                        <CircleDashed className="mr-1 h-3.5 w-3.5" />
                      )}
                      <span>{option}</span>
                      <TopicCountBadge count={topicCounts[option]} />
                    </button>
                  );
                })}
              </div>
            ) : null}
          </div>
        ) : (
          <p className="text-sm text-muted-foreground">{emptyLabel}</p>
        )
      ) : null}
    </div>
  );
}

function TopicCountBadge({ count }: { count?: number }) {
  if (typeof count !== "number") {
    return null;
  }

  return (
    <span
      aria-hidden="true"
      className="ml-1 rounded-full bg-muted px-1.5 py-0.5 text-[10px] leading-none text-muted-foreground"
    >
      {count}
    </span>
  );
}

function collectAssistedTopicMatches(query: string, options: string[]): string[] {
  if (!query) {
    return [];
  }

  const normalizedOptions = new Map(options.map((option) => [option.toLowerCase(), option]));
  const hintMatches = TOPIC_HINTS.flatMap((hint) =>
    hint.inputs.some((input) => query.includes(input)) ? hint.topics : [],
  );

  return Array.from(
    new Set(
      hintMatches
        .map((topic) => normalizedOptions.get(topic))
        .filter((topic): topic is string => Boolean(topic)),
    ),
  );
}

const TOPIC_HINTS: Array<{ inputs: string[]; topics: string[] }> = [
  {
    inputs: ["桌面"],
    topics: ["desktop", "tauri", "gui"],
  },
  {
    inputs: ["组件", "元件"],
    topics: ["ui", "component-library", "design-system"],
  },
];
