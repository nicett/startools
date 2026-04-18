import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, test, vi } from "vitest";

import { SearchBox } from "../components/SearchBox";
import i18n from "../i18n";

beforeEach(async () => {
  await i18n.changeLanguage("zh-CN");
});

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

  await user.type(screen.getByRole("searchbox", { name: "语义搜索关键词" }), "tauri");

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
  const input = scoped.getByRole("searchbox", { name: "语义搜索关键词" });
  const button = scoped.getByRole("button", { name: "搜索" });

  expect(button).toBeDisabled();
  expect(input).toHaveAttribute("aria-describedby", "search-hint");
  expect(scoped.getByText("语义搜索执行能力将在任务 13 中接入。")).toBeInTheDocument();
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

  await user.type(within(view.container).getByRole("searchbox", { name: "语义搜索关键词" }), "{enter}");

  expect(handleSubmit).not.toHaveBeenCalled();
});
