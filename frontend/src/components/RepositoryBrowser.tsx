import { Search, X } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";

import type {
  RepositoryAnalysisStatus,
  RepositoryListInput,
  RepositoryListItem,
  RepositorySort,
} from "../types";
import { RepositoryFilters } from "./RepositoryFilters";
import { RepositoryResults, type RepositoryResultView } from "./RepositoryResults";

type AnalysisStatusFilter = RepositoryAnalysisStatus | "all";

interface RepositoryBrowserProps {
  repositories: RepositoryListItem[];
  total: number;
  isLoading?: boolean;
  errorMessage?: string | null;
  onInputChange: (input: RepositoryListInput) => void;
  onOpenRepository: (repositoryId: number) => void;
}

const activeChipClassName =
  "inline-flex min-h-8 items-center gap-1 rounded-md border bg-muted/40 px-2.5 text-xs font-medium transition-colors hover:bg-muted";

export function RepositoryBrowser({
  repositories,
  total,
  isLoading = false,
  errorMessage = null,
  onInputChange,
  onOpenRepository,
}: RepositoryBrowserProps) {
  const { t } = useTranslation();
  const [query, setQuery] = useState("");
  const [analysisStatus, setAnalysisStatus] = useState<AnalysisStatusFilter>("all");
  const [selectedLanguages, setSelectedLanguages] = useState<string[]>([]);
  const [selectedTopics, setSelectedTopics] = useState<string[]>([]);
  const [starredFrom, setStarredFrom] = useState("");
  const [starredTo, setStarredTo] = useState("");
  const [pushedAfter, setPushedAfter] = useState("");
  const [archivedOnly, setArchivedOnly] = useState(false);
  const [sort, setSort] = useState<RepositorySort>("default");
  const [view, setView] = useState<RepositoryResultView>("table");
  const [knownLanguages, setKnownLanguages] = useState<string[]>(() =>
    collectLanguages(repositories),
  );
  const [knownTopics, setKnownTopics] = useState<string[]>(() => collectTopics(repositories));

  useEffect(() => {
    setKnownLanguages((previousLanguages) =>
      mergeSortedUnique(previousLanguages, collectLanguages(repositories), selectedLanguages),
    );
    setKnownTopics((previousTopics) =>
      mergeSortedUnique(previousTopics, collectTopics(repositories), selectedTopics),
    );
  }, [repositories, selectedLanguages, selectedTopics]);

  const availableLanguages = useMemo(
    () => mergeSortedUnique(knownLanguages, collectLanguages(repositories), selectedLanguages),
    [knownLanguages, repositories, selectedLanguages],
  );

  const availableTopics = useMemo(
    () => mergeSortedUnique(knownTopics, collectTopics(repositories), selectedTopics),
    [knownTopics, repositories, selectedTopics],
  );

  function emitInput(next: {
    query?: string;
    analysisStatus?: AnalysisStatusFilter;
    selectedLanguages?: string[];
    selectedTopics?: string[];
    starredFrom?: string;
    starredTo?: string;
    pushedAfter?: string;
    archivedOnly?: boolean;
    sort?: RepositorySort;
  }) {
    const nextQuery = next.query ?? query;
    const nextAnalysisStatus = next.analysisStatus ?? analysisStatus;
    const nextSelectedLanguages = next.selectedLanguages ?? selectedLanguages;
    const nextSelectedTopics = next.selectedTopics ?? selectedTopics;
    const nextStarredFrom = next.starredFrom ?? starredFrom;
    const nextStarredTo = next.starredTo ?? starredTo;
    const nextPushedAfter = next.pushedAfter ?? pushedAfter;
    const nextArchivedOnly = next.archivedOnly ?? archivedOnly;
    const nextSort = next.sort ?? sort;

    onInputChange({
      query: nextQuery.trim() || null,
      analysis_status: nextAnalysisStatus,
      languages: nextSelectedLanguages,
      topics: nextSelectedTopics,
      starred_from: startOfDayIso(nextStarredFrom),
      starred_to: endOfDayIso(nextStarredTo),
      pushed_after: startOfDayIso(nextPushedAfter),
      archived: nextArchivedOnly ? true : null,
      sort: nextSort,
    });
  }

  function handleQueryChange(value: string) {
    setQuery(value);
    emitInput({ query: value });
  }

  function handleAnalysisStatusChange(status: AnalysisStatusFilter) {
    setAnalysisStatus(status);
    emitInput({ analysisStatus: status });
  }

  function handleToggleLanguage(language: string) {
    const nextLanguages = selectedLanguages.includes(language)
      ? selectedLanguages.filter((selectedLanguage) => selectedLanguage !== language)
      : [...selectedLanguages, language];
    setSelectedLanguages(nextLanguages);
    emitInput({ selectedLanguages: nextLanguages });
  }

  function handleToggleTopic(topic: string) {
    const nextTopics = selectedTopics.includes(topic)
      ? selectedTopics.filter((selectedTopic) => selectedTopic !== topic)
      : [...selectedTopics, topic];
    setSelectedTopics(nextTopics);
    emitInput({ selectedTopics: nextTopics });
  }

  function handleArchivedOnlyChange(nextArchivedOnly: boolean) {
    setArchivedOnly(nextArchivedOnly);
    emitInput({ archivedOnly: nextArchivedOnly });
  }

  function handleStarredFromChange(value: string) {
    setStarredFrom(value);
    emitInput({ starredFrom: value });
  }

  function handleStarredToChange(value: string) {
    setStarredTo(value);
    emitInput({ starredTo: value });
  }

  function handlePushedAfterChange(value: string) {
    setPushedAfter(value);
    emitInput({ pushedAfter: value });
  }

  function handleSortChange(nextSort: RepositorySort) {
    setSort(nextSort);
    emitInput({ sort: nextSort });
  }

  function handleClearAll() {
    setQuery("");
    setAnalysisStatus("all");
    setSelectedLanguages([]);
    setSelectedTopics([]);
    setStarredFrom("");
    setStarredTo("");
    setPushedAfter("");
    setArchivedOnly(false);
    setSort("default");
    emitInput({
      query: "",
      analysisStatus: "all",
      selectedLanguages: [],
      selectedTopics: [],
      starredFrom: "",
      starredTo: "",
      pushedAfter: "",
      archivedOnly: false,
      sort: "default",
    });
  }

  const hasActiveFilters =
    query.trim().length > 0 ||
    analysisStatus !== "all" ||
    selectedLanguages.length > 0 ||
    selectedTopics.length > 0 ||
    starredFrom.length > 0 ||
    starredTo.length > 0 ||
    pushedAfter.length > 0 ||
    archivedOnly;

  return (
    <section className="grid gap-4">
      <div className="rounded-md border bg-card p-4">
        <label className="grid gap-2 text-sm">
          <span className="font-medium">{t("browse.query.label")}</span>
          <div className="flex min-h-11 items-center gap-2 rounded-md border bg-background px-3">
            <Search className="h-4 w-4 text-muted-foreground" />
            <input
              aria-label={t("browse.query.label")}
              className="min-w-0 flex-1 bg-transparent text-sm outline-none"
              onChange={(event) => handleQueryChange(event.target.value)}
              placeholder={t("browse.query.placeholder")}
              type="search"
              value={query}
            />
          </div>
        </label>
      </div>

      <RepositoryFilters
        analysisStatus={analysisStatus}
        archivedOnly={archivedOnly}
        availableLanguages={availableLanguages}
        availableTopics={availableTopics}
        selectedLanguages={selectedLanguages}
        selectedTopics={selectedTopics}
        starredFrom={starredFrom}
        starredTo={starredTo}
        pushedAfter={pushedAfter}
        onAnalysisStatusChange={handleAnalysisStatusChange}
        onArchivedOnlyChange={handleArchivedOnlyChange}
        onToggleLanguage={handleToggleLanguage}
        onToggleTopic={handleToggleTopic}
        onStarredFromChange={handleStarredFromChange}
        onStarredToChange={handleStarredToChange}
        onPushedAfterChange={handlePushedAfterChange}
      />

      {hasActiveFilters ? (
        <section className="flex flex-wrap items-center gap-2 rounded-md border bg-muted/20 p-3">
          <span className="text-sm font-medium">{t("browse.activeFilters.label")}</span>
          {query.trim() ? (
            <ActiveChip
              label={t("browse.activeFilters.query", { value: query.trim() })}
              removeLabel={t("browse.activeFilters.removeQuery")}
              onRemove={() => handleQueryChange("")}
            />
          ) : null}
          {analysisStatus !== "all" ? (
            <ActiveChip
              label={t("browse.activeFilters.analysis", {
                value: t(`browse.analysisStatus.${analysisStatus}`),
              })}
              removeLabel={t("browse.activeFilters.removeAnalysis")}
              onRemove={() => handleAnalysisStatusChange("all")}
            />
          ) : null}
          {selectedLanguages.map((language) => (
            <ActiveChip
              key={language}
              label={t("browse.activeFilters.language", { value: language })}
              removeLabel={t("browse.activeFilters.removeLanguage", { value: language })}
              onRemove={() => handleToggleLanguage(language)}
            />
          ))}
          {selectedTopics.map((topic) => (
            <ActiveChip
              key={topic}
              label={t("browse.activeFilters.topic", { value: topic })}
              removeLabel={t("browse.activeFilters.removeTopic", { value: topic })}
              onRemove={() => handleToggleTopic(topic)}
            />
          ))}
          {starredFrom ? (
            <ActiveChip
              label={t("browse.activeFilters.starredFrom", { value: starredFrom })}
              removeLabel={t("browse.activeFilters.removeStarredFrom")}
              onRemove={() => handleStarredFromChange("")}
            />
          ) : null}
          {starredTo ? (
            <ActiveChip
              label={t("browse.activeFilters.starredTo", { value: starredTo })}
              removeLabel={t("browse.activeFilters.removeStarredTo")}
              onRemove={() => handleStarredToChange("")}
            />
          ) : null}
          {pushedAfter ? (
            <ActiveChip
              label={t("browse.activeFilters.pushedAfter", { value: pushedAfter })}
              removeLabel={t("browse.activeFilters.removePushedAfter")}
              onRemove={() => handlePushedAfterChange("")}
            />
          ) : null}
          {archivedOnly ? (
            <ActiveChip
              label={t("browse.activeFilters.archived")}
              removeLabel={t("browse.activeFilters.removeArchived")}
              onRemove={() => handleArchivedOnlyChange(false)}
            />
          ) : null}
          <button
            className="ml-auto inline-flex min-h-8 items-center gap-1 rounded-md border px-2.5 text-xs font-medium hover:bg-muted"
            onClick={handleClearAll}
            type="button"
          >
            <X className="h-3.5 w-3.5" />
            <span>{t("browse.activeFilters.clearAll")}</span>
          </button>
        </section>
      ) : null}

      <RepositoryResults
        errorMessage={errorMessage}
        isLoading={isLoading}
        repositories={repositories}
        sort={sort}
        total={total}
        view={view}
        onChangeSort={handleSortChange}
        onChangeView={setView}
        onOpenRepository={onOpenRepository}
      />
    </section>
  );
}

function ActiveChip({
  label,
  removeLabel,
  onRemove,
}: {
  label: string;
  removeLabel: string;
  onRemove: () => void;
}) {
  return (
    <button aria-label={removeLabel} className={activeChipClassName} onClick={onRemove} type="button">
      <span>{label}</span>
      <X className="h-3.5 w-3.5" />
    </button>
  );
}

function collectLanguages(repositories: RepositoryListItem[]): string[] {
  return repositories
    .map((repository) => repository.primary_language)
    .filter((language): language is string => Boolean(language));
}

function collectTopics(repositories: RepositoryListItem[]): string[] {
  return repositories.flatMap((repository) => repository.topics);
}

function mergeSortedUnique(...groups: string[][]): string[] {
  return Array.from(new Set(groups.flat())).sort((left, right) => left.localeCompare(right));
}

function startOfDayIso(value: string): string | null {
  const trimmed = value.trim();
  return trimmed ? `${trimmed}T00:00:00Z` : null;
}

function endOfDayIso(value: string): string | null {
  const trimmed = value.trim();
  return trimmed ? `${trimmed}T23:59:59Z` : null;
}
