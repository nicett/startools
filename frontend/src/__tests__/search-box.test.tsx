import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, test, vi } from "vitest";

import { SearchBox } from "../components/SearchBox";

test("updates the search query as the user types", async () => {
  const user = userEvent.setup();
  const handleQueryChange = vi.fn();

  render(
    <SearchBox
      query=""
      onQueryChange={handleQueryChange}
      onSubmit={vi.fn()}
      isSubmitDisabled
      hintId="search-hint"
    />,
  );

  await user.type(screen.getByRole("searchbox", { name: "Semantic search query" }), "tauri");

  expect(handleQueryChange).toHaveBeenNthCalledWith(1, "t");
  expect(handleQueryChange).toHaveBeenNthCalledWith(5, "i");
});

test("renders a disabled submit button with accessible unavailable hint", () => {
  const view = render(
    <SearchBox
      query=""
      onQueryChange={vi.fn()}
      onSubmit={vi.fn()}
      isSubmitDisabled
      hintId="search-hint"
    />,
  );

  const scoped = within(view.container);
  const input = scoped.getByRole("searchbox", { name: "Semantic search query" });
  const button = scoped.getByRole("button", { name: "Search" });

  expect(button).toBeDisabled();
  expect(input).toHaveAttribute("aria-describedby", "search-hint");
  expect(scoped.getByText("Semantic search execution will be available in Task 13.")).toBeInTheDocument();
});

test("does not call onSubmit when the disabled search form is submitted", async () => {
  const user = userEvent.setup();
  const handleSubmit = vi.fn();

  const view = render(
    <SearchBox
      query="tauri"
      onQueryChange={vi.fn()}
      onSubmit={handleSubmit}
      isSubmitDisabled
      hintId="search-hint"
    />,
  );

  await user.type(within(view.container).getByRole("searchbox", { name: "Semantic search query" }), "{enter}");

  expect(handleSubmit).not.toHaveBeenCalled();
});
