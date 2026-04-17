export function SearchBox({
  query,
  onQueryChange,
  onSubmit,
  isSubmitDisabled,
  hintId,
}: {
  query: string;
  onQueryChange: (value: string) => void;
  onSubmit: () => void;
  isSubmitDisabled: boolean;
  hintId: string;
}) {
  return (
    <form
      className="flex flex-col gap-2"
      onSubmit={(event) => {
        event.preventDefault();
        if (!isSubmitDisabled) {
          onSubmit();
        }
      }}
    >
      <div className="flex gap-2">
        <label className="flex-1" htmlFor="semantic-search-query">
          <span className="sr-only">Semantic search query</span>
          <input
            aria-label="Semantic search query"
            aria-describedby={hintId}
            className="min-h-10 w-full rounded-md border bg-background px-3 text-sm"
            id="semantic-search-query"
            onChange={(event) => onQueryChange(event.target.value)}
            placeholder="Search your stars semantically"
            type="search"
            value={query}
          />
        </label>
        <button className="rounded-md border px-4 text-sm disabled:cursor-not-allowed disabled:opacity-60" disabled={isSubmitDisabled} type="submit">
          Search
        </button>
      </div>
      <p className="text-sm text-muted-foreground" id={hintId}>
        Semantic search execution will be available in Task 13.
      </p>
    </form>
  );
}
