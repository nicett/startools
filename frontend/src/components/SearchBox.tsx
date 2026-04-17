export function SearchBox({
  query,
  onQueryChange,
  onSubmit,
}: {
  query: string;
  onQueryChange: (value: string) => void;
  onSubmit: () => void;
}) {
  return (
    <form
      className="flex gap-2"
      onSubmit={(event) => {
        event.preventDefault();
        onSubmit();
      }}
    >
      <input
        className="min-h-10 flex-1 rounded-md border bg-background px-3 text-sm"
        value={query}
        onChange={(event) => onQueryChange(event.target.value)}
        placeholder="Search your stars semantically"
      />
      <button className="rounded-md border px-4 text-sm" type="submit">
        Search
      </button>
    </form>
  );
}
